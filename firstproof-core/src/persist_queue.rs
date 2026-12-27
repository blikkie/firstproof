use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Sender, SyncSender};
use std::sync::OnceLock;
use std::time::Duration;

use firstproof_engine::catalog::normalize_catalog_status;
use firstproof_engine::EditSettings;

use crate::db::Database;
use crate::sidecar_io::{mutate_xmp_sidecar, save_xmp_sidecar};

/// OS-agnostic IPTC metadata edit payload queued onto the ordered FIFO XMP writer.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct IptcUpdatePayload {
    pub title: Option<String>,
    pub description: Option<String>,
    pub creator: Option<String>,
    pub copyright: Option<String>,
    pub keywords: Option<String>,
}

enum BgPersistJob {
    BatchRating {
        paths: Vec<String>,
        rating: i32,
    },
    BatchStatus {
        paths: Vec<String>,
        status: String,
    },
    AlbumSequence {
        folder_root: PathBuf,
        portable: bool,
        album_id: i64,
        ordered_paths: Vec<String>,
    },
    MetadataEdit {
        path: String,
        payload: IptcUpdatePayload,
    },
    GpsEdit {
        path: String,
        gps: Option<(f64, f64)>,
    },
    EditXmpSave {
        path: PathBuf,
        edits: Box<EditSettings>,
        rating: i32,
        status: String,
        as_shot_wb: Option<(f32, f32)>,
    },
    Flush(SyncSender<()>),
}

static BG_PERSIST_TX: OnceLock<Sender<BgPersistJob>> = OnceLock::new();

fn enqueue_bg_persist(job: BgPersistJob) {
    let tx = BG_PERSIST_TX.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<BgPersistJob>();
        std::thread::spawn(move || {
            for job in rx {
                match job {
                    BgPersistJob::BatchRating { paths, rating } => {
                        write_batch_rating_xmp_files(&paths, rating);
                    }
                    BgPersistJob::BatchStatus { paths, status } => {
                        write_batch_status_xmp_files(&paths, &status);
                    }
                    BgPersistJob::AlbumSequence {
                        folder_root,
                        portable,
                        album_id,
                        ordered_paths,
                    } => {
                        let db_path = Database::resolve_catalog_path(&folder_root, portable);
                        match Database::open(&db_path) {
                            Ok(db) => {
                                if let Err(err) = db.reorder_album_photos(album_id, &ordered_paths) {
                                    eprintln!("firstproof-core: SQLite album reorder failed: {err}");
                                }
                            }
                            Err(err) => {
                                eprintln!(
                                    "firstproof-core: failed opening catalog '{}' for album reorder: {err}",
                                    db_path.display()
                                );
                            }
                        }
                    }
                    BgPersistJob::MetadataEdit { path, payload } => {
                        if let Err(err) = mutate_xmp_sidecar(Path::new(&path), |data| {
                            data.title = payload.title;
                            data.description = payload.description;
                            data.creator = payload.creator;
                            data.copyright = payload.copyright;
                            data.keywords = payload
                                .keywords
                                .map(|s| {
                                    s.split(',')
                                        .map(|k| k.trim().to_string())
                                        .filter(|k| !k.is_empty())
                                        .collect()
                                })
                                .unwrap_or_default();
                        }) {
                            eprintln!("firstproof-core: XMP metadata save failed for '{path}': {err}");
                        }
                    }
                    BgPersistJob::GpsEdit { path, gps } => {
                        if let Err(err) = mutate_xmp_sidecar(Path::new(&path), |data| {
                            data.latitude = gps.map(|(lat, _)| lat);
                            data.longitude = gps.map(|(_, lon)| lon);
                        }) {
                            eprintln!("firstproof-core: XMP GPS save failed for '{path}': {err}");
                        }
                    }
                    BgPersistJob::EditXmpSave {
                        path,
                        edits,
                        rating,
                        status,
                        as_shot_wb,
                    } => {
                        if let Err(err) =
                            save_xmp_sidecar(&path, &edits, rating, &status, as_shot_wb)
                        {
                            eprintln!("firstproof-core: XMP sidecar save failed: {err}");
                        }
                    }
                    BgPersistJob::Flush(ack) => {
                        let _ = ack.send(());
                    }
                }
            }
        });
        tx
    });
    if let Err(err) = tx.send(job) {
        eprintln!("firstproof-core: background persistence queue closed: {err}");
    }
}

/// Waits for all previously enqueued FIFO persistence jobs to complete, up to `timeout`.
/// Returns `true` immediately if the worker thread was never started.
pub fn flush_persist_queue(timeout: Duration) -> bool {
    let Some(tx) = BG_PERSIST_TX.get() else {
        return true;
    };
    let (ack_tx, ack_rx) = mpsc::sync_channel(1);
    if let Err(err) = tx.send(BgPersistJob::Flush(ack_tx)) {
        eprintln!("firstproof-core: background persistence queue closed during flush: {err}");
        return false;
    }
    ack_rx.recv_timeout(timeout).is_ok()
}

/// Enqueues an ordered IPTC metadata update to the adjacent `.xmp` sidecar.
pub fn enqueue_metadata_edit_xmp(path: String, payload: IptcUpdatePayload) {
    enqueue_bg_persist(BgPersistJob::MetadataEdit { path, payload });
}

/// Enqueues an ordered GPS coordinate update (or removal when `None`) to the adjacent `.xmp` sidecar.
pub fn enqueue_gps_edit_xmp(path: String, gps: Option<(f64, f64)>) {
    enqueue_bg_persist(BgPersistJob::GpsEdit { path, gps });
}

/// Persists develop edits to the photo's `.xmp` sidecar off-thread on the ordered FIFO queue.
pub fn enqueue_xmp_edits_save(
    path: PathBuf,
    edits: EditSettings,
    rating: i32,
    status: String,
    as_shot_wb: Option<(f32, f32)>,
) {
    enqueue_bg_persist(BgPersistJob::EditXmpSave {
        path,
        edits: Box::new(edits),
        rating,
        status,
        as_shot_wb,
    });
}

/// Updates star ratings (`0..=5`) in SQLite immediately without blocking on XMP disk writes.
pub fn persist_batch_rating_db(db: Option<&Database>, paths: &[String], rating: i32) {
    let clamped = rating.clamp(0, 5);
    let db_rating = (clamped > 0).then_some(clamped);
    if let Some(database) = db {
        if let Err(err) = database.update_rating_status_batch(paths, db_rating, true, None) {
            eprintln!("firstproof-core: SQLite batch rating failed: {err}");
        }
    }
}

fn write_batch_rating_xmp_files(paths: &[String], rating: i32) {
    let clamped = rating.clamp(0, 5);
    let db_rating = (clamped > 0).then_some(clamped);
    for path_str in paths {
        let p = Path::new(path_str);
        if let Err(err) = mutate_xmp_sidecar(p, |data| {
            data.rating = db_rating;
        }) {
            eprintln!("firstproof-core: XMP rating save failed for '{path_str}': {err}");
        }
    }
}

/// Enqueues background XMP rating writes in strict FIFO keypress order.
pub fn enqueue_batch_rating_xmp(paths: Vec<String>, rating: i32) {
    enqueue_bg_persist(BgPersistJob::BatchRating { paths, rating });
}

/// Persists batch star ratings (`0..=5`) to SQLite (when available) and initialized `.xmp` sidecars.
pub fn persist_batch_rating(db: Option<&Database>, paths: &[String], rating: i32) {
    persist_batch_rating_db(db, paths, rating);
    if !flush_persist_queue(Duration::from_secs(5)) {
        eprintln!("firstproof-core: persist queue did not drain before synchronous rating write");
    }
    write_batch_rating_xmp_files(paths, rating);
}

fn canonical_cull_status(status: &str) -> &'static str {
    match normalize_catalog_status(status) {
        "pick" => "Pick",
        "reject" => "Reject",
        _ => "None",
    }
}

/// Updates cull flags (`"Pick"`, `"Reject"`, `"None"`) in SQLite immediately without blocking on XMP writes.
pub fn persist_batch_status_db(db: Option<&Database>, paths: &[String], status: &str) {
    let xmp_status = canonical_cull_status(status);
    if let Some(database) = db {
        if let Err(err) = database.update_rating_status_batch(paths, None, false, Some(xmp_status))
        {
            eprintln!("firstproof-core: SQLite batch status failed: {err}");
        }
    }
}

fn write_batch_status_xmp_files(paths: &[String], status: &str) {
    let xmp_status = canonical_cull_status(status);
    for path_str in paths {
        let p = Path::new(path_str);
        if let Err(err) = mutate_xmp_sidecar(p, |data| {
            data.status = xmp_status.to_string();
        }) {
            eprintln!("firstproof-core: XMP status save failed for '{path_str}': {err}");
        }
    }
}

/// Enqueues background XMP cull-flag writes in strict FIFO keypress order.
pub fn enqueue_batch_status_xmp(paths: Vec<String>, status: String) {
    enqueue_bg_persist(BgPersistJob::BatchStatus { paths, status });
}

/// Persists batch cull flags (`"Pick"`, `"Reject"`, `"None"`) to SQLite and initialized `.xmp` sidecars.
pub fn persist_batch_status(db: Option<&Database>, paths: &[String], status: &str) {
    persist_batch_status_db(db, paths, status);
    if !flush_persist_queue(Duration::from_secs(5)) {
        eprintln!("firstproof-core: persist queue did not drain before synchronous status write");
    }
    write_batch_status_xmp_files(paths, status);
}

/// Enqueues an ordered SQLite album sequence update off the UI thread.
pub fn enqueue_album_sequence_db(
    folder_root: PathBuf,
    portable: bool,
    album_id: i64,
    ordered_paths: Vec<String>,
) {
    enqueue_bg_persist(BgPersistJob::AlbumSequence {
        folder_root,
        portable,
        album_id,
        ordered_paths,
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::xmp::read_xmp_file;
    use std::fs;

    #[test]
    fn flush_persist_queue_drains_ordered_fifo_jobs() {
        let dir = std::env::temp_dir().join(format!(
            "firstproof-core-persist-fifo-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let photo = dir.join("frame.jpg");
        fs::write(&photo, b"placeholder").unwrap();
        let photo_str = photo.to_string_lossy().to_string();

        enqueue_batch_rating_xmp(vec![photo_str.clone()], 2);
        enqueue_batch_rating_xmp(vec![photo_str.clone()], 5);
        enqueue_metadata_edit_xmp(
            photo_str,
            IptcUpdatePayload {
                title: Some("Final".to_string()),
                ..Default::default()
            },
        );

        assert!(flush_persist_queue(Duration::from_secs(5)));

        let xmp = read_xmp_file(&photo).expect("sidecar should exist after flush");
        assert_eq!(xmp.rating, Some(5));
        assert_eq!(xmp.title.as_deref(), Some("Final"));

        let _ = fs::remove_dir_all(&dir);
    }
}
