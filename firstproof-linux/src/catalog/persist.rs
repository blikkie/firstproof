use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Sender};
use std::sync::OnceLock;

use firstproof_app_core::AlbumPositionEntry;
use firstproof_core::db::Database;
use firstproof_engine::catalog::{normalize_catalog_status, AlbumRecord};

use crate::io::mutate_xmp_sidecar;
use crate::widgets::MetadataEditPayload;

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
        payload: MetadataEditPayload,
    },
    EditXmpSave {
        path: PathBuf,
        edits: Box<firstproof_engine::EditSettings>,
        rating: i32,
        status: String,
        as_shot_wb: Option<(f32, f32)>,
    },
}

fn enqueue_bg_persist(job: BgPersistJob) {
    static BG_PERSIST_TX: OnceLock<Sender<BgPersistJob>> = OnceLock::new();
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
                        if let Ok(db) = Database::open(&db_path) {
                            if let Err(err) = db.reorder_album_photos(album_id, &ordered_paths) {
                                eprintln!("firstproof-linux: SQLite album reorder failed: {err}");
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
                            eprintln!("firstproof-linux: XMP metadata save failed for '{path}': {err}");
                        }
                    }
                    BgPersistJob::EditXmpSave {
                        path,
                        edits,
                        rating,
                        status,
                        as_shot_wb,
                    } => {
                        if let Err(err) = crate::io::save_xmp_sidecar(
                            &path,
                            &edits,
                            rating,
                            &status,
                            as_shot_wb,
                        ) {
                            eprintln!("XMP sidecar save failed: {err}");
                        }
                    }
                }
            }
        });
        tx
    });
    let _ = tx.send(job);
}

/// Enqueues an ordered IPTC metadata update to the adjacent `.xmp` sidecar.
pub fn spawn_metadata_edit_xmp(path: String, payload: MetadataEditPayload) {
    enqueue_bg_persist(BgPersistJob::MetadataEdit { path, payload });
}

/// Persists Detail develop edits to the photo's `.xmp` sidecar off-thread on the ordered FIFO queue.
pub fn spawn_xmp_edits_save(
    path: PathBuf,
    edits: firstproof_engine::EditSettings,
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
            eprintln!("firstproof-linux: SQLite batch rating failed: {err}");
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
            eprintln!("firstproof-linux: XMP rating save failed for '{path_str}': {err}");
        }
    }
}

/// Enqueues background XMP rating writes in strict FIFO keypress order.
pub fn spawn_batch_rating_xmp_writes(paths: Vec<String>, rating: i32) {
    enqueue_bg_persist(BgPersistJob::BatchRating { paths, rating });
}

/// Persists batch star ratings (`0..=5`) to SQLite (when available) and initialized `.xmp` sidecars.
pub fn persist_batch_rating(db: Option<&Database>, paths: &[String], rating: i32) {
    persist_batch_rating_db(db, paths, rating);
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
            eprintln!("firstproof-linux: SQLite batch status failed: {err}");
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
            eprintln!("firstproof-linux: XMP status save failed for '{path_str}': {err}");
        }
    }
}

/// Enqueues background XMP cull-flag writes in strict FIFO keypress order.
pub fn spawn_batch_status_xmp_writes(paths: Vec<String>, status: String) {
    enqueue_bg_persist(BgPersistJob::BatchStatus { paths, status });
}

/// Persists batch cull flags (`"Pick"`, `"Reject"`, `"None"`) to SQLite and initialized `.xmp` sidecars.
pub fn persist_batch_status(db: Option<&Database>, paths: &[String], status: &str) {
    persist_batch_status_db(db, paths, status);
    write_batch_status_xmp_files(paths, status);
}

pub fn spawn_persist_album_sequence(
    folder_root: PathBuf,
    portable: bool,
    albums: Vec<AlbumRecord>,
    album_name: String,
    ordered_entries: Vec<AlbumPositionEntry>,
) {
    let Some(album_id) = albums.iter().find(|a| a.name == album_name).map(|a| a.id) else {
        return;
    };
    let ordered_paths: Vec<String> = ordered_entries
        .into_iter()
        .map(|e| e.photo_id)
        .collect();
    enqueue_bg_persist(BgPersistJob::AlbumSequence {
        folder_root,
        portable,
        album_id,
        ordered_paths,
    });
}
