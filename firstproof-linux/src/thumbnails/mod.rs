pub mod decode;

pub use decode::*;

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};

use gtk4::gdk;
use gtk4::glib;

use crate::thumb_disk_cache::{
    decode_fast_preview_rgba8, load_cached_thumbnail, store_cached_thumbnail,
};

const DEFAULT_MAX_CACHED_TEXTURES: usize = 480;
const MAX_PENDING_THUMBS: usize = 96;

struct SharedQueue {
    generation: u64,
    fast_pending: VecDeque<(u64, PathBuf)>,
    fast_active: HashSet<String>,
    refine_pending: VecDeque<(u64, PathBuf)>,
    refine_active: HashSet<String>,
    max_dim: u32,
    cache_dir: Option<PathBuf>,
}

struct SyncHub {
    queue: Mutex<SharedQueue>,
    fast_cvar: Condvar,
    refine_cvar: Condvar,
}

struct CompletedThumb {
    generation: u64,
    path: String,
    thumb: Option<ThumbnailRgba>,
    is_refined: bool,
}

/// Two-stage bounded asynchronous thumbnail cache for Grid and Filmstrip views:
/// 1. Fast pass (`fast_pending`): disk-cache hit or 2–5ms embedded preview decode for instant visual response.
/// 2. Refinement pass (`refine_pending`): background Linear Rec.2020 + AgX render persisted atomically to disk.
pub struct ThumbnailManager {
    textures: HashMap<String, gdk::MemoryTexture>,
    refined: HashSet<String>,
    lru_order: VecDeque<String>,
    max_cached: usize,
    in_flight: HashSet<String>,
    generation: u64,
    max_dim: u32,
    cache_dir: Option<PathBuf>,
    hub: Arc<SyncHub>,
    completed_rx: std::sync::mpsc::Receiver<CompletedThumb>,
}

impl Default for ThumbnailManager {
    fn default() -> Self {
        Self::new(360)
    }
}

impl ThumbnailManager {
    pub fn new(max_dim: u32) -> Self {
        Self::with_capacity_and_cache(max_dim, DEFAULT_MAX_CACHED_TEXTURES, None)
    }

    pub fn with_disk_cache(max_dim: u32, cache_dir: PathBuf) -> Self {
        Self::with_capacity_and_cache(max_dim, DEFAULT_MAX_CACHED_TEXTURES, Some(cache_dir))
    }

    pub fn with_capacity(max_dim: u32, max_cached: usize) -> Self {
        Self::with_capacity_and_cache(max_dim, max_cached, None)
    }

    pub fn with_capacity_and_cache(
        max_dim: u32,
        max_cached: usize,
        cache_dir: Option<PathBuf>,
    ) -> Self {
        let cores = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(4);
        let fast_workers = (cores / 2).clamp(2, 3);
        let refine_workers = (cores / 3).clamp(1, 2);
        Self::with_workers(max_dim, max_cached, cache_dir, fast_workers, refine_workers)
    }

    fn with_workers(
        max_dim: u32,
        max_cached: usize,
        cache_dir: Option<PathBuf>,
        fast_workers: usize,
        refine_workers: usize,
    ) -> Self {
        let hub = Arc::new(SyncHub {
            queue: Mutex::new(SharedQueue {
                generation: 1,
                fast_pending: VecDeque::new(),
                fast_active: HashSet::new(),
                refine_pending: VecDeque::new(),
                refine_active: HashSet::new(),
                max_dim,
                cache_dir: cache_dir.clone(),
            }),
            fast_cvar: Condvar::new(),
            refine_cvar: Condvar::new(),
        });
        let (tx, rx) = std::sync::mpsc::sync_channel::<CompletedThumb>(160);

        for _ in 0..fast_workers {
            spawn_worker(&hub, &tx, true);
        }
        for _ in 0..refine_workers {
            spawn_worker(&hub, &tx, false);
        }

        Self {
            textures: HashMap::new(),
            refined: HashSet::new(),
            lru_order: VecDeque::new(),
            max_cached: max_cached.max(16),
            in_flight: HashSet::new(),
            generation: 1,
            max_dim,
            cache_dir,
            hub,
            completed_rx: rx,
        }
    }

    pub fn clear(&mut self) {
        self.textures.clear();
        self.refined.clear();
        self.lru_order.clear();
        self.in_flight.clear();
        self.generation = self.generation.wrapping_add(1);
        let mut guard = self.hub.queue.lock().unwrap_or_else(|e| e.into_inner());
        guard.generation = self.generation;
        guard.fast_pending.clear();
        guard.fast_active.clear();
        guard.refine_pending.clear();
        guard.refine_active.clear();
    }

    pub fn cache_dir(&self) -> Option<&Path> {
        self.cache_dir.as_deref()
    }

    pub fn max_dim(&self) -> u32 {
        self.max_dim
    }

    pub fn cached_count(&self) -> usize {
        self.textures.len()
    }

    pub fn is_in_flight(&self, path: &str) -> bool {
        self.in_flight.contains(path)
    }

    pub fn has_texture(&self, path: &str) -> bool {
        self.textures.contains_key(path)
    }

    pub fn is_refined(&self, path: &str) -> bool {
        self.refined.contains(path)
    }

    pub fn get_texture(&self, path: &str) -> Option<&gdk::MemoryTexture> {
        self.textures.get(path)
    }

    pub fn invalidate_path(&mut self, path: &str) {
        self.textures.remove(path);
        self.refined.remove(path);
        self.lru_order.retain(|p| p != path);
        self.in_flight.remove(path);
    }

    pub fn insert_live_thumbnail(&mut self, path: &str, thumb: ThumbnailRgba) {
        if let Some(dir) = self.cache_dir.as_deref() {
            let _ = store_cached_thumbnail(dir, Path::new(path), self.max_dim, &thumb);
        }
        self.refined.insert(path.to_string());
        self.insert_cached_texture(path.to_string(), rgba_to_memory_texture(thumb));
    }

    fn insert_cached_texture(&mut self, path: String, tex: gdk::MemoryTexture) {
        if self.textures.contains_key(&path) {
            self.lru_order.retain(|p| p != &path);
        }
        self.lru_order.push_back(path.clone());
        self.textures.insert(path, tex);
        while self.textures.len() > self.max_cached {
            if let Some(evicted) = self.lru_order.pop_front() {
                self.textures.remove(&evicted);
                self.refined.remove(&evicted);
            } else {
                break;
            }
        }
    }

    /// Replaces both Stage 1 (fast preview) and Stage 2 (honest AgX refine) pending queues
    /// authoritatively so center-of-viewport items decode first and stale off-screen work drops.
    pub fn set_viewport_queue(&mut self, on_screen: &[String], prefetch: &[String]) {
        let fast_order = dedupe_capped(
            on_screen.iter().chain(prefetch.iter()),
            |p| !self.textures.contains_key(p),
        );
        let refine_order = dedupe_capped(on_screen.iter(), |p| !self.refined.contains(p));

        let next_in_flight = {
            let mut guard = self.hub.queue.lock().unwrap_or_else(|e| e.into_inner());
            guard.fast_pending.clear();
            let mut next_inflight: HashSet<String> = guard.fast_active.iter().cloned().collect();
            for p in fast_order.iter().rev() {
                if !guard.fast_active.contains(p) {
                    next_inflight.insert(p.clone());
                    guard.fast_pending.push_back((self.generation, PathBuf::from(p)));
                }
            }
            guard.refine_pending.clear();
            for p in refine_order.iter().rev() {
                if !guard.refine_active.contains(p) {
                    guard
                        .refine_pending
                        .push_back((self.generation, PathBuf::from(p)));
                }
            }
            if !guard.fast_pending.is_empty() {
                self.hub.fast_cvar.notify_all();
            }
            if !guard.refine_pending.is_empty() {
                self.hub.refine_cvar.notify_all();
            }
            next_inflight
        };
        self.in_flight = next_in_flight;
    }

    /// Drains finished Stage 1 previews and Stage 2 AgX refinements into `gdk::MemoryTexture` objects.
    pub fn drain_ready(&mut self) -> Vec<String> {
        let mut updated = Vec::new();
        while updated.len() < 16 {
            let Ok(item) = self.completed_rx.try_recv() else {
                break;
            };
            if item.generation == self.generation {
                self.in_flight.remove(&item.path);
                if let Some(thumb) = item.thumb {
                    if item.is_refined {
                        self.refined.insert(item.path.clone());
                        self.insert_cached_texture(
                            item.path.clone(),
                            rgba_to_memory_texture(thumb),
                        );
                        updated.push(item.path);
                    } else if !self.refined.contains(&item.path) {
                        self.insert_cached_texture(
                            item.path.clone(),
                            rgba_to_memory_texture(thumb),
                        );
                        updated.push(item.path);
                    }
                }
            }
        }
        updated
    }
}

fn dedupe_capped<'a>(
    iter: impl Iterator<Item = &'a String>,
    mut predicate: impl FnMut(&str) -> bool,
) -> Vec<String> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for p in iter {
        if !p.is_empty() && predicate(p) && seen.insert(p.clone()) {
            out.push(p.clone());
            if out.len() >= MAX_PENDING_THUMBS {
                break;
            }
        }
    }
    out
}

fn spawn_worker(
    hub: &Arc<SyncHub>,
    tx: &std::sync::mpsc::SyncSender<CompletedThumb>,
    is_fast: bool,
) {
    let h = Arc::clone(hub);
    let sender = tx.clone();
    std::thread::spawn(move || loop {
        let job = {
            let mut guard = h.queue.lock().unwrap_or_else(|e| e.into_inner());
            loop {
                let empty = if is_fast {
                    guard.fast_pending.is_empty()
                } else {
                    guard.refine_pending.is_empty()
                };
                if !empty {
                    break;
                }
                guard = if is_fast {
                    h.fast_cvar.wait(guard)
                } else {
                    h.refine_cvar.wait(guard)
                }
                .unwrap_or_else(|e| e.into_inner());
            }
            let gen_now = guard.generation;
            let dim = guard.max_dim;
            let cdir = guard.cache_dir.clone();
            let popped = if is_fast {
                guard.fast_pending.pop_back()
            } else {
                guard.refine_pending.pop_back()
            };
            popped.map(|(g, p)| {
                let s = p.to_string_lossy().to_string();
                if g == gen_now {
                    if is_fast {
                        guard.fast_active.insert(s.clone());
                    } else {
                        guard.refine_active.insert(s.clone());
                    }
                }
                (g, gen_now, dim, cdir, p, s)
            })
        };
        let Some((req_gen, gen_now, dim, cdir, path, path_str)) = job else {
            continue;
        };
        if req_gen != gen_now {
            continue;
        }
        let (thumb, is_refined) = decode_stage(&path, dim, cdir.as_deref(), is_fast);
        {
            let mut guard = h.queue.lock().unwrap_or_else(|e| e.into_inner());
            if is_fast {
                guard.fast_active.remove(&path_str);
            } else {
                guard.refine_active.remove(&path_str);
            }
        }
        let _ = sender.send(CompletedThumb {
            generation: req_gen,
            path: path_str,
            thumb,
            is_refined,
        });
    });
}

fn decode_stage(
    path: &Path,
    dim: u32,
    cache_dir: Option<&Path>,
    is_fast: bool,
) -> (Option<ThumbnailRgba>, bool) {
    if let Some(cached) = cache_dir.and_then(|dir| load_cached_thumbnail(dir, path, dim)) {
        return (Some(cached), true);
    }
    if is_fast {
        if let Some(preview) = decode_fast_preview_rgba8(path, dim) {
            return (Some(preview), false);
        }
    }
    match decode_thumbnail_rgba8(path, dim) {
        Ok(agx) => {
            if let Some(dir) = cache_dir {
                let _ = store_cached_thumbnail(dir, path, dim, &agx);
            }
            (Some(agx), true)
        }
        Err(_) => (None, is_fast),
    }
}

fn rgba_to_memory_texture(thumb: ThumbnailRgba) -> gdk::MemoryTexture {
    let stride = thumb.width as usize * 4;
    let bytes = glib::Bytes::from_owned(thumb.rgba8);
    gdk::MemoryTexture::new(
        thumb.width as i32,
        thumb.height as i32,
        gdk::MemoryFormat::R8g8b8a8,
        &bytes,
        stride,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use firstproof_engine::{f32_to_f16, EditSettings};

    #[test]
    fn raw_f16_thumbnail_preserves_boundary_anchoring_and_rotation() {
        let mut buf = Vec::with_capacity(4 * 2 * 4);
        for y in 0..2 {
            for x in 0..4 {
                let v = if x < 2 && y == 0 { 0.0 } else { 0.18 };
                let h = f32_to_f16(v);
                buf.extend_from_slice(&[h, h, h, f32_to_f16(1.0)]);
            }
        }

        let edits = EditSettings::default();
        let thumb = develop_raw_f16_thumbnail(&buf, 4, 2, &edits, 4);
        assert_eq!(thumb.width, 4);
        assert_eq!(thumb.height, 2);
        assert_eq!(&thumb.rgba8[0..4], &[0, 0, 0, 255]);

        let mut rot_edits = EditSettings::default();
        rot_edits.rotation = 90;
        let rotated = develop_raw_f16_thumbnail(&buf, 4, 2, &rot_edits, 4);
        assert_eq!(rotated.width, 2);
        assert_eq!(rotated.height, 4);
    }

    #[test]
    fn raw_f16_thumbnail_normalizes_as_shot_wb_without_double_shift() {
        let mid = f32_to_f16(0.18);
        let one = f32_to_f16(1.0);
        let pixels = crate::io::PhotoPixels::RawF16(vec![
            mid, mid, mid, one, mid, mid, mid, one, mid, mid, mid, one, mid, mid, mid, one,
        ]);
        let histogram_f16 = crate::io::build_histogram_f16_proxy(2, 2, &pixels);
        let photo = crate::io::LoadedPhoto {
            path: PathBuf::from("/tmp/tungsten.arw"),
            file_name: "tungsten.arw".to_string(),
            width: 2,
            height: 2,
            is_linear_raw: true,
            pixels: Arc::new(pixels),
            edits: EditSettings {
                temperature: 3200.0,
                tint: -8.0,
                ..EditSettings::default()
            },
            as_shot_temperature: 3200.0,
            as_shot_tint: -8.0,
            rating: 0,
            status: "None".to_string(),
            exif: Default::default(),
            lens_coefficients: None,
            histogram_f16,
            xmp_byte_size: None,
            file_size: 0,
        };

        let thumb = render_thumbnail_from_loaded_photo(&photo, &photo.edits, 64);
        let r = thumb.rgba8[0] as i32;
        let g = thumb.rgba8[1] as i32;
        let b = thumb.rgba8[2] as i32;
        assert!(
            (r - b).abs() <= 1 && (g - b).abs() <= 1,
            "As-shot 3200K RAW should render neutral achromatic without blue/amber double shift: [{r}, {g}, {b}]"
        );
    }

    #[test]
    fn thumbnail_manager_bounds_lru_cache_and_clears_inflight_on_error() {
        let mut mgr = ThumbnailManager::with_capacity(64, 16);
        for i in 0..24 {
            let thumb = ThumbnailRgba {
                width: 2,
                height: 2,
                rgba8: vec![128; 16],
            };
            mgr.insert_live_thumbnail(&format!("/tmp/photo_{i}.jpg"), thumb);
        }
        assert_eq!(mgr.cached_count(), 16);
        assert!(mgr.get_texture("/tmp/photo_0.jpg").is_none());
        assert!(mgr.get_texture("/tmp/photo_23.jpg").is_some());

        let missing = "/tmp/nonexistent_firstproof_thumb_test_file.arw".to_string();
        mgr.set_viewport_queue(std::slice::from_ref(&missing), &[]);
        assert!(mgr.is_in_flight(&missing));

        for _ in 0..100 {
            let _ = mgr.drain_ready();
            if !mgr.is_in_flight(&missing) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(
            !mgr.is_in_flight(&missing),
            "Failed thumbnail decode must clear in_flight state"
        );
    }

    #[test]
    fn set_viewport_queue_prioritizes_on_screen_and_drops_stale_pending() {
        let mut mgr = ThumbnailManager::with_workers(64, 16, None, 0, 0);
        mgr.set_viewport_queue(
            &[
                "/tmp/offscreen_old_1.dng".to_string(),
                "/tmp/offscreen_old_2.dng".to_string(),
            ],
            &[],
        );
        assert!(mgr.is_in_flight("/tmp/offscreen_old_1.dng"));

        mgr.set_viewport_queue(
            &["/tmp/vis_0.dng".to_string(), "/tmp/vis_1.dng".to_string()],
            &["/tmp/near_0.dng".to_string()],
        );
        assert!(!mgr.is_in_flight("/tmp/offscreen_old_1.dng"));
        assert!(!mgr.is_in_flight("/tmp/offscreen_old_2.dng"));
        assert!(mgr.is_in_flight("/tmp/vis_0.dng"));
        assert!(mgr.is_in_flight("/tmp/near_0.dng"));

        let (fast_order, refine_order) = {
            let mut guard = mgr.hub.queue.lock().unwrap();
            let mut f_out = Vec::new();
            while let Some((_, p)) = guard.fast_pending.pop_back() {
                f_out.push(p.to_string_lossy().to_string());
            }
            let mut r_out = Vec::new();
            while let Some((_, p)) = guard.refine_pending.pop_back() {
                r_out.push(p.to_string_lossy().to_string());
            }
            (f_out, r_out)
        };
        assert_eq!(
            fast_order,
            vec!["/tmp/vis_0.dng", "/tmp/vis_1.dng", "/tmp/near_0.dng"]
        );
        // Refinement stage processes on-screen tiles only (not off-screen prefetch).
        assert_eq!(refine_order, vec!["/tmp/vis_0.dng", "/tmp/vis_1.dng"]);
    }

    #[test]
    fn fast_preview_never_downgrades_already_refined_thumbnail() {
        let mut mgr = ThumbnailManager::with_workers(64, 16, None, 0, 0);
        let path = "/tmp/refined_vs_fast.dng".to_string();
        let (tx, rx) = std::sync::mpsc::sync_channel::<CompletedThumb>(4);
        mgr.completed_rx = rx;

        mgr.insert_live_thumbnail(
            &path,
            ThumbnailRgba {
                width: 2,
                height: 2,
                rgba8: vec![200; 16],
            },
        );
        assert!(mgr.is_refined(&path));

        tx.send(CompletedThumb {
            generation: mgr.generation,
            path: path.clone(),
            thumb: Some(ThumbnailRgba {
                width: 2,
                height: 2,
                rgba8: vec![50; 16],
            }),
            is_refined: false,
        })
        .unwrap();
        let updated = mgr.drain_ready();
        assert!(updated.is_empty());
        assert!(mgr.is_refined(&path));
    }
}
