use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex};

use firstproof_engine::EditSettings;

use crate::io::{decode_photo_from_path, LoadedPhoto};

const DEFAULT_MAX_CACHED_PHOTOS: usize = 6;
const MAX_PENDING_PREFETCH: usize = 8;

struct SharedPhotoQueue {
    generation: u64,
    pending: VecDeque<(u64, u64, PathBuf)>,
}

struct CompletedPhoto {
    generation: u64,
    job_seq: u64,
    path: String,
    photo: Option<LoadedPhoto>,
}

#[derive(Default, Clone)]
struct PendingMetadataPatch {
    min_job_seq: u64,
    rating: Option<i32>,
    status: Option<String>,
    edits: Option<EditSettings>,
}

/// Bounded off-thread LRU cache of decoded `LoadedPhoto` frames for instant Detail arrow navigation.
///
/// Cloning out of this cache is O(1) because pixel buffers live behind `Arc<PhotoPixels>`.
pub struct PhotoPreloadCache {
    cached: HashMap<String, LoadedPhoto>,
    lru_order: VecDeque<String>,
    max_cached: usize,
    in_flight: HashMap<String, u64>,
    invalidated_before_seq: HashMap<String, u64>,
    pending_patches: HashMap<String, PendingMetadataPatch>,
    next_job_seq: u64,
    generation: u64,
    queue: Arc<(Mutex<SharedPhotoQueue>, Condvar)>,
    completed_rx: std::sync::mpsc::Receiver<CompletedPhoto>,
}

impl Default for PhotoPreloadCache {
    fn default() -> Self {
        Self::new(DEFAULT_MAX_CACHED_PHOTOS)
    }
}

impl PhotoPreloadCache {
    pub fn new(max_cached: usize) -> Self {
        Self::with_workers(max_cached, 2)
    }

    fn with_workers(max_cached: usize, worker_count: usize) -> Self {
        let queue = Arc::new((
            Mutex::new(SharedPhotoQueue {
                generation: 1,
                pending: VecDeque::new(),
            }),
            Condvar::new(),
        ));
        let (tx, rx) = std::sync::mpsc::sync_channel::<CompletedPhoto>(16);

        for _ in 0..worker_count.max(1) {
            let q = Arc::clone(&queue);
            let sender = tx.clone();
            std::thread::spawn(move || loop {
                let job = {
                    let (lock, cvar) = &*q;
                    let mut guard = lock.lock().unwrap_or_else(|e| e.into_inner());
                    while guard.pending.is_empty() {
                        guard = cvar.wait(guard).unwrap_or_else(|e| e.into_inner());
                    }
                    let gen_now = guard.generation;
                    guard
                        .pending
                        .pop_back()
                        .map(|(g, seq, p)| (g, gen_now, seq, p))
                };
                let Some((req_gen, gen_now, job_seq, path)) = job else {
                    continue;
                };
                if req_gen != gen_now {
                    continue;
                }
                let photo = decode_photo_from_path(&path).ok();
                let _ = sender.send(CompletedPhoto {
                    generation: req_gen,
                    job_seq,
                    path: path.to_string_lossy().to_string(),
                    photo,
                });
            });
        }

        Self {
            cached: HashMap::new(),
            lru_order: VecDeque::new(),
            max_cached: max_cached.max(2),
            in_flight: HashMap::new(),
            invalidated_before_seq: HashMap::new(),
            pending_patches: HashMap::new(),
            next_job_seq: 1,
            generation: 1,
            queue,
            completed_rx: rx,
        }
    }

    pub fn cached_count(&self) -> usize {
        self.cached.len()
    }

    pub fn contains(&self, path: &str) -> bool {
        self.cached.contains_key(path)
    }

    pub fn is_in_flight(&self, path: &str) -> bool {
        self.in_flight.contains_key(path)
    }

    /// Returns a cloned `LoadedPhoto` (O(1) pixel Arc bump) and promotes its LRU recency.
    pub fn get(&mut self, path: &str) -> Option<LoadedPhoto> {
        let photo = self.cached.get(path)?.clone();
        self.lru_order.retain(|p| p != path);
        self.lru_order.push_back(path.to_string());
        Some(photo)
    }

    /// Inserts or refreshes a decoded photo in the bounded LRU cache.
    pub fn put(&mut self, photo: LoadedPhoto) {
        let key = photo.path.to_string_lossy().to_string();
        self.in_flight.remove(&key);
        self.pending_patches.remove(&key);
        if self.cached.contains_key(&key) {
            self.lru_order.retain(|p| p != &key);
        }
        self.lru_order.push_back(key.clone());
        self.cached.insert(key, photo);
        while self.cached.len() > self.max_cached {
            if let Some(evicted) = self.lru_order.pop_front() {
                self.cached.remove(&evicted);
            } else {
                break;
            }
        }
    }

    /// Queues surrounding photo paths cleanly in priority order (earlier entries decoded first).
    pub fn prefetch_paths(&mut self, paths: &[String]) {
        let mut to_queue = Vec::new();
        let mut seen = HashSet::new();
        for p in paths {
            if !p.is_empty()
                && !self.cached.contains_key(p)
                && !self.in_flight.contains_key(p)
                && seen.insert(p.clone())
            {
                let seq = self.next_job_seq;
                self.next_job_seq = self.next_job_seq.wrapping_add(1);
                to_queue.push((seq, p.clone()));
            }
        }
        if to_queue.is_empty() {
            return;
        }
        let evicted = {
            let (lock, cvar) = &*self.queue;
            let mut guard = lock.lock().unwrap_or_else(|e| e.into_inner());
            let mut evicted_paths = Vec::new();
            // Push in reverse order so `to_queue[0]` is at the back (popped next).
            for (seq, path_str) in to_queue.iter().rev() {
                if guard.pending.len() >= MAX_PENDING_PREFETCH {
                    if let Some((_, _, old)) = guard.pending.pop_front() {
                        evicted_paths.push(old);
                    }
                }
                self.in_flight.insert(path_str.clone(), *seq);
                guard
                    .pending
                    .push_back((self.generation, *seq, PathBuf::from(path_str)));
            }
            cvar.notify_all();
            evicted_paths
        };
        for ev in evicted {
            let s = ev.to_string_lossy();
            self.in_flight.remove(s.as_ref());
        }
    }

    /// Drains finished background decodes into the LRU cache, applying any metadata updates
    /// that occurred while the decode was in flight and dropping invalidated stale jobs.
    pub fn drain_ready(&mut self) -> usize {
        let mut count = 0;
        while count < 4 {
            let Ok(item) = self.completed_rx.try_recv() else {
                break;
            };
            if item.generation == self.generation {
                self.in_flight.remove(&item.path);
                let is_stale_invalidated = self
                    .invalidated_before_seq
                    .get(&item.path)
                    .is_some_and(|&min_seq| item.job_seq < min_seq);
                if is_stale_invalidated {
                    self.pending_patches.remove(&item.path);
                    continue;
                }
                if let Some(mut photo) = item.photo {
                    if let Some(patch) = self.pending_patches.remove(&item.path) {
                        if item.job_seq <= patch.min_job_seq {
                            if let Some(r) = patch.rating {
                                photo.rating = r;
                            }
                            if let Some(s) = patch.status {
                                photo.status = s;
                            }
                            if let Some(e) = patch.edits {
                                photo.edits = e;
                            }
                        }
                    }
                    self.put(photo);
                    count += 1;
                } else {
                    self.pending_patches.remove(&item.path);
                }
            }
        }
        count
    }

    /// Keeps cached AND in-flight entries synchronized when edits, ratings, or flags change.
    pub fn update_cached_metadata(
        &mut self,
        path: &str,
        rating: Option<i32>,
        status: Option<&str>,
        edits: Option<&EditSettings>,
    ) {
        if let Some(photo) = self.cached.get_mut(path) {
            if let Some(r) = rating {
                photo.rating = r;
            }
            if let Some(s) = status {
                photo.status = s.to_string();
            }
            if let Some(e) = edits {
                photo.edits = e.clone();
            }
        }
        if let Some(&inflight_seq) = self.in_flight.get(path) {
            let entry = self.pending_patches.entry(path.to_string()).or_default();
            entry.min_job_seq = entry.min_job_seq.max(inflight_seq);
            if let Some(r) = rating {
                entry.rating = Some(r);
            }
            if let Some(s) = status {
                entry.status = Some(s.to_string());
            }
            if let Some(e) = edits {
                entry.edits = Some(e.clone());
            }
        }
    }

    pub fn invalidate(&mut self, path: &str) {
        self.cached.remove(path);
        self.lru_order.retain(|p| p != path);
        let active_cutoff = self
            .in_flight
            .remove(path)
            .map_or(0, |s| s.wrapping_add(1));
        self.pending_patches.remove(path);
        let cutoff = self.next_job_seq.max(active_cutoff);
        self.next_job_seq = cutoff.wrapping_add(1);
        self.invalidated_before_seq.insert(path.to_string(), cutoff);
    }

    pub fn clear(&mut self) {
        self.cached.clear();
        self.lru_order.clear();
        self.in_flight.clear();
        self.invalidated_before_seq.clear();
        self.pending_patches.clear();
        self.generation = self.generation.wrapping_add(1);
        let (lock, _) = &*self.queue;
        let mut guard = lock.lock().unwrap_or_else(|e| e.into_inner());
        guard.generation = self.generation;
        guard.pending.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::io::{build_histogram_f16_proxy, PhotoPixels};
    use firstproof_engine::f32_to_f16;

    fn synthetic_photo(name: &str) -> LoadedPhoto {
        let pixels = Arc::new(PhotoPixels::RawF16(vec![
            f32_to_f16(0.18),
            f32_to_f16(0.18),
            f32_to_f16(0.18),
            f32_to_f16(1.0),
        ]));
        let histogram_f16 = build_histogram_f16_proxy(1, 1, &pixels);
        LoadedPhoto {
            path: PathBuf::from(format!("/tmp/{name}")),
            file_name: name.to_string(),
            width: 1,
            height: 1,
            is_linear_raw: true,
            pixels,
            edits: EditSettings::default(),
            as_shot_temperature: 5500.0,
            as_shot_tint: 0.0,
            rating: 0,
            status: "None".to_string(),
            exif: Default::default(),
            lens_coefficients: None,
            histogram_f16,
            xmp_byte_size: None,
            file_size: 0,
        }
    }

    #[test]
    fn photo_cache_enforces_lru_capacity_and_metadata_updates() {
        let mut cache = PhotoPreloadCache::with_workers(4, 1);
        for i in 0..6 {
            cache.put(synthetic_photo(&format!("img_{i}.dng")));
        }
        assert_eq!(cache.cached_count(), 4);
        assert!(!cache.contains("/tmp/img_0.dng"));
        assert!(!cache.contains("/tmp/img_1.dng"));
        assert!(cache.contains("/tmp/img_2.dng"));

        // Touch img_2 to promote it ahead of img_3.
        assert!(cache.get("/tmp/img_2.dng").is_some());
        cache.put(synthetic_photo("img_6.dng"));
        assert!(cache.contains("/tmp/img_2.dng"));
        assert!(!cache.contains("/tmp/img_3.dng"));

        cache.update_cached_metadata("/tmp/img_2.dng", Some(5), Some("Pick"), None);
        let updated = cache.get("/tmp/img_2.dng").unwrap();
        assert_eq!(updated.rating, 5);
        assert_eq!(updated.status, "Pick");
    }

    #[test]
    fn photo_cache_clears_inflight_on_missing_file_and_clear() {
        let mut cache = PhotoPreloadCache::with_workers(4, 1);
        let missing = "/tmp/nonexistent_firstproof_photo_preload_test.arw".to_string();
        cache.prefetch_paths(std::slice::from_ref(&missing));
        assert!(cache.is_in_flight(&missing));

        for _ in 0..100 {
            let _ = cache.drain_ready();
            if !cache.is_in_flight(&missing) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(!cache.is_in_flight(&missing));

        cache.put(synthetic_photo("keep.dng"));
        cache.clear();
        assert_eq!(cache.cached_count(), 0);
    }

    #[test]
    fn photo_cache_applies_inflight_metadata_patches_and_drops_invalidated_completions() {
        let mut cache = PhotoPreloadCache::with_workers(4, 1);
        let path = "/tmp/inflight_race.dng".to_string();
        let seq = cache.next_job_seq;
        cache.next_job_seq += 1;
        cache.in_flight.insert(path.clone(), seq);
        cache.update_cached_metadata(&path, Some(4), Some("Pick"), None);
        let (tx, rx) = std::sync::mpsc::sync_channel::<CompletedPhoto>(4);
        cache.completed_rx = rx;
        let mut photo = synthetic_photo("inflight_race.dng");
        photo.path = PathBuf::from(&path);
        tx.send(CompletedPhoto {
            generation: cache.generation,
            job_seq: seq,
            path: path.clone(),
            photo: Some(photo.clone()),
        })
        .unwrap();
        assert_eq!(cache.drain_ready(), 1);
        let hydrated = cache.get(&path).unwrap();
        assert_eq!(hydrated.rating, 4);
        assert_eq!(hydrated.status, "Pick");

        // Verify invalidate while a job is in flight drops its later completion cleanly.
        let stale_seq = cache.next_job_seq;
        cache.next_job_seq += 1;
        cache.in_flight.insert(path.clone(), stale_seq);
        cache.invalidate(&path);
        tx.send(CompletedPhoto {
            generation: cache.generation,
            job_seq: stale_seq,
            path: path.clone(),
            photo: Some(photo),
        })
        .unwrap();
        assert_eq!(cache.drain_ready(), 0);
        assert!(!cache.contains(&path));
    }
}
