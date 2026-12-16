use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Sender};
use std::sync::OnceLock;

use firstproof_app_core::{AlbumPositionEntry, LibraryPhotoItem};
use firstproof_core::db::{Database, PhotoRecord};
use firstproof_core::xmp::read_xmp_file;
use firstproof_engine::catalog::{
    is_raw_file_path, normalize_catalog_status, AlbumRecord, CollectionMembership, EqualityOp,
    MatchMode, NumericOp, PredicateRule, SmartAlbumQuery, SmartAlbumRecord,
};
use firstproof_core::edits_has_modifications;
use firstproof_engine::XmpData;

use crate::io::{mutate_xmp_sidecar, scan_supported_photos_in_dir};
use crate::widgets::MetadataEditPayload;

/// Catalog snapshot returned when indexing a folder or removable volume.
pub struct IndexedCatalog {
    pub folder_root: PathBuf,
    pub db: Option<Database>,
    pub items: Vec<LibraryPhotoItem>,
    pub albums: Vec<AlbumRecord>,
    pub smart_albums: Vec<SmartAlbumRecord>,
}

/// Incremental folder-opening events streamed from the background indexer.
pub enum FolderLoadEvent {
    InitialSnapshot(IndexedCatalog),
    Progress {
        completed: u32,
        total: u32,
        phase: String,
    },
    Finished(IndexedCatalog),
    Error(String),
}

/// Built-in dynamic Smart Albums surfaced before user-saved smart collections.
pub fn builtin_smart_albums() -> Vec<SmartAlbumRecord> {
    vec![
        SmartAlbumRecord {
            id: -1,
            name: "5\u{2605} Selects".to_string(),
            query: SmartAlbumQuery {
                match_mode: MatchMode::All,
                rules: vec![PredicateRule::Rating {
                    op: NumericOp::Gte,
                    value: 5,
                }],
            },
            match_count: 0,
            created_at: 0,
            updated_at: 0,
        },
        SmartAlbumRecord {
            id: -2,
            name: "Picked RAWs".to_string(),
            query: SmartAlbumQuery {
                match_mode: MatchMode::All,
                rules: vec![
                    PredicateRule::Status {
                        op: EqualityOp::Is,
                        value: "Pick".to_string(),
                    },
                    PredicateRule::RawOnly { value: true },
                ],
            },
            match_count: 0,
            created_at: 0,
            updated_at: 0,
        },
        SmartAlbumRecord {
            id: -3,
            name: "Edited Photos".to_string(),
            query: SmartAlbumQuery {
                match_mode: MatchMode::All,
                rules: vec![PredicateRule::HasEdits { value: true }],
            },
            match_count: 0,
            created_at: 0,
            updated_at: 0,
        },
    ]
}

/// Checks whether an `XmpData` sidecar contains non-default develop adjustments
/// (ignoring rating/status/collections/as-shot white balance metadata).
pub fn is_xmp_edited(xmp: &XmpData) -> bool {
    edits_has_modifications(&xmp.edits, xmp.as_shot_temperature, xmp.as_shot_tint)
}

/// Opens `<dir>/.firstproof/catalog.db`, indexes all supported photos incrementally,
/// and hydrates `LibraryPhotoItem` records, manual albums, and smart albums.
/// Falls back gracefully to read-only filesystem scanning if `<dir>` is read-only.
pub fn open_and_index_folder(dir: &Path) -> Result<IndexedCatalog, String> {
    let db_path = Database::resolve_catalog_path(dir, true);
    if let Ok(db) = Database::open(&db_path) {
        if let Err(err) = db.index_folder(dir) {
            eprintln!(
                "firstproof-linux: SQLite index warning for '{}': {err}",
                dir.display()
            );
        } else {
            let (items, albums, smart_albums) = hydrate_catalog_from_db(dir, &db);
            return Ok(IndexedCatalog {
                folder_root: dir.to_path_buf(),
                db: Some(db),
                items,
                albums,
                smart_albums,
            });
        }
    }

    scan_readonly_catalog(dir)
}

/// Opens a folder progressively, immediately emitting cached SQLite rows or a fast filename
/// listing so tiles start rendering while `index_folder_with_progress` extracts EXIF in parallel.
pub fn open_and_index_folder_streaming(
    dir: &Path,
    portable: bool,
    tx: &Sender<FolderLoadEvent>,
) {
    if !dir.is_dir() {
        let _ = tx.send(FolderLoadEvent::Error(format!(
            "Folder unavailable: '{}'",
            dir.display()
        )));
        return;
    }
    let db_path = Database::resolve_catalog_path(dir, portable);
    if let Ok(db) = Database::open(&db_path) {
        let (cached_items, cached_albums, cached_smart) = hydrate_catalog_from_db(dir, &db);
        if !cached_items.is_empty() {
            let _ = tx.send(FolderLoadEvent::InitialSnapshot(IndexedCatalog {
                folder_root: dir.to_path_buf(),
                db: None,
                items: cached_items,
                albums: cached_albums,
                smart_albums: cached_smart,
            }));
        } else if let Ok(paths) = scan_supported_photos_in_dir(dir, true) {
            if !paths.is_empty() {
                let fast_items: Vec<LibraryPhotoItem> = paths
                    .into_iter()
                    .map(|p| LibraryPhotoItem::from_path(p.to_string_lossy().to_string()))
                    .collect();
                let _ = tx.send(FolderLoadEvent::InitialSnapshot(IndexedCatalog {
                    folder_root: dir.to_path_buf(),
                    db: None,
                    items: fast_items,
                    albums: Vec::new(),
                    smart_albums: Vec::new(),
                }));
            }
        }

        let progress_cb = |completed: u32, total: u32, phase: &str| {
            let _ = tx.send(FolderLoadEvent::Progress {
                completed,
                total,
                phase: phase.to_string(),
            });
        };
        match db.index_folder_with_progress(dir, Some(&progress_cb)) {
            Ok(_) => {
                let (items, albums, smart_albums) = hydrate_catalog_from_db(dir, &db);
                let _ = tx.send(FolderLoadEvent::Finished(IndexedCatalog {
                    folder_root: dir.to_path_buf(),
                    db: Some(db),
                    items,
                    albums,
                    smart_albums,
                }));
                return;
            }
            Err(err) => {
                eprintln!(
                    "firstproof-linux: SQLite index warning for '{}': {err}",
                    dir.display()
                );
            }
        }
    }

    match scan_readonly_catalog(dir) {
        Ok(cat) => {
            let _ = tx.send(FolderLoadEvent::Finished(cat));
        }
        Err(err) => {
            let _ = tx.send(FolderLoadEvent::Error(err));
        }
    }
}

fn is_ignored_bundle_path(path: &Path) -> bool {
    path.components().any(|comp| {
        let s = comp.as_os_str().to_string_lossy().to_ascii_lowercase();
        s.ends_with(".lrdata") || s.ends_with(".photoslibrary") || s.ends_with(".captureone")
    })
}

fn hydrate_catalog_from_db(
    dir: &Path,
    db: &Database,
) -> (
    Vec<LibraryPhotoItem>,
    Vec<AlbumRecord>,
    Vec<SmartAlbumRecord>,
) {
    let photos = db.get_all_photos().unwrap_or_default();
    let albums = db.list_albums().unwrap_or_default();
    let smart_albums = db.list_smart_albums().unwrap_or_default();
    let membership_map = build_membership_map(db, &albums);
    let edited_paths = db.get_edited_photo_paths().unwrap_or_default();
    let canonical_dir = std::fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());

    let items: Vec<LibraryPhotoItem> = photos
        .into_iter()
        .filter(|r| {
            let p = Path::new(&r.file_path);
            (p.starts_with(dir) || p.starts_with(&canonical_dir)) && !is_ignored_bundle_path(p)
        })
        .map(|r| {
            let has_edits = edited_paths.contains(&r.file_path);
            let memberships = membership_map
                .get(&r.file_path)
                .cloned()
                .unwrap_or_default();
            photo_record_to_library_item(r, memberships, has_edits)
        })
        .collect();

    (items, albums, smart_albums)
}

fn scan_readonly_catalog(dir: &Path) -> Result<IndexedCatalog, String> {
    let paths = scan_supported_photos_in_dir(dir, true)?;
    let mut items = Vec::with_capacity(paths.len());
    for p in paths {
        let mut item = LibraryPhotoItem::from_path(p.to_string_lossy().to_string());
        if let Ok(xmp) = read_xmp_file(&p) {
            item.rating = xmp.rating.unwrap_or(0);
            item.status = normalize_catalog_status(&xmp.status).to_string();
            item.has_edits = is_xmp_edited(&xmp);
        }
        items.push(item);
    }

    Ok(IndexedCatalog {
        folder_root: dir.to_path_buf(),
        db: None,
        items,
        albums: Vec::new(),
        smart_albums: Vec::new(),
    })
}

fn build_membership_map(
    db: &Database,
    albums: &[AlbumRecord],
) -> HashMap<String, Vec<CollectionMembership>> {
    let mut map: HashMap<String, Vec<CollectionMembership>> = HashMap::new();
    for album in albums {
        if let Ok(paths) = db.get_album_photo_paths(album.id) {
            for (idx, path) in paths.into_iter().enumerate() {
                map.entry(path).or_default().push(CollectionMembership {
                    album_name: album.name.clone(),
                    position: ((idx + 1) * 1000) as u32,
                });
            }
        }
    }
    map
}

fn photo_record_to_library_item(
    r: PhotoRecord,
    album_memberships: Vec<CollectionMembership>,
    has_edits: bool,
) -> LibraryPhotoItem {
    let is_raw = is_raw_file_path(&r.file_path);
    LibraryPhotoItem {
        path: r.file_path,
        file_name: r.file_name,
        camera_make: r.camera_make,
        camera_model: r.camera_model,
        lens_model: r.lens_model,
        focal_length: r.focal_length,
        taken_time: r.taken_time,
        keywords: r.keywords,
        rating: r.rating.unwrap_or(0),
        status: normalize_catalog_status(&r.status).to_string(),
        has_edits,
        album_memberships,
        is_raw,
        derivative_stem: None,
    }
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
        payload: MetadataEditPayload,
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

pub fn create_manual_album(
    db: Option<&Database>,
    name: &str,
) -> Result<AlbumRecord, String> {
    let database = db.ok_or_else(|| "Catalog database unavailable (read-only volume)".to_string())?;
    database.create_album(name, None)
}

pub fn delete_manual_album(db: Option<&Database>, album_id: i64) -> Result<(), String> {
    let database = db.ok_or_else(|| "Catalog database unavailable".to_string())?;
    database.delete_album(album_id)
}

pub fn add_paths_to_album(
    db: Option<&Database>,
    album_id: i64,
    paths: &[String],
) -> Result<u32, String> {
    let database = db.ok_or_else(|| "Catalog database unavailable".to_string())?;
    database.add_photos_to_album(album_id, paths)
}

/// Persists album membership and `.xmp` `pm:collections` once off the UI thread,
/// returning the exact SQLite album list and persisted member paths.
pub fn add_paths_to_album_on_disk(
    folder_root: &Path,
    portable: bool,
    album_id: i64,
    paths: &[String],
) -> Result<(u32, Vec<AlbumRecord>, Vec<String>), String> {
    let db_path = Database::resolve_catalog_path(folder_root, portable);
    let database = Database::open(&db_path).map_err(|e| format!("Failed opening catalog: {e}"))?;
    let added = database.add_photos_to_album(album_id, paths)?;
    let albums = database.list_albums().unwrap_or_default();
    let member_paths = database.get_album_photo_paths(album_id).unwrap_or_default();
    Ok((added, albums, member_paths))
}

pub fn save_smart_album_rule(
    db: Option<&Database>,
    id: Option<i64>,
    name: &str,
    query: &SmartAlbumQuery,
) -> Result<SmartAlbumRecord, String> {
    let database = db.ok_or_else(|| "Catalog database unavailable".to_string())?;
    database.save_smart_album(id, name, query)
}

pub fn delete_smart_album_rule(db: Option<&Database>, smart_album_id: i64) -> Result<(), String> {
    let database = db.ok_or_else(|| "Catalog database unavailable".to_string())?;
    database.delete_smart_album(smart_album_id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use firstproof_app_core::{LibraryScope, LibrarySession};
    use firstproof_engine::catalog::CatalogSortOrder;
    use std::fs;

    #[test]
    fn opens_folder_creates_catalog_and_persists_albums_and_culling() {
        let dir = std::env::temp_dir().join(format!(
            "firstproof_linux_catalog_test_{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let p1 = dir.join("01_one.jpg");
        let p2 = dir.join("02_two.jpg");
        let img = image::RgbImage::from_pixel(4, 4, image::Rgb([128, 128, 128]));
        img.save(&p1).unwrap();
        img.save(&p2).unwrap();

        let indexed = open_and_index_folder(&dir).expect("index temp folder");
        assert!(indexed.db.is_some());
        assert_eq!(indexed.items.len(), 2);

        let mut lib = LibrarySession::new();
        lib.set_photos(indexed.items.clone());

        let paths = vec![p1.to_string_lossy().to_string(), p2.to_string_lossy().to_string()];
        persist_batch_rating(indexed.db.as_ref(), &paths[..1], 5);
        persist_batch_status(indexed.db.as_ref(), &paths[1..], "Pick");

        let album = create_manual_album(indexed.db.as_ref(), "Print Select").expect("create album");
        add_paths_to_album(indexed.db.as_ref(), album.id, &paths).expect("add photos");

        let smart = save_smart_album_rule(
            indexed.db.as_ref(),
            None,
            "Five Stars",
            &SmartAlbumQuery {
                match_mode: MatchMode::All,
                rules: vec![PredicateRule::Rating {
                    op: NumericOp::Gte,
                    value: 5,
                }],
            },
        )
        .expect("save smart album");
        assert_eq!(smart.match_count, 1);

        let reopened = open_and_index_folder(&dir).expect("reopen indexed folder");
        assert_eq!(reopened.albums.len(), 1);
        assert_eq!(reopened.smart_albums.len(), 1);
        // Rating or picking alone does NOT falsify has_edits
        assert!(!reopened.items[0].has_edits);
        assert!(!reopened.items[1].has_edits);

        lib.set_photos(reopened.items);
        lib.set_scope(LibraryScope::ManualAlbum {
            name: "Print Select".to_string(),
        });
        lib.set_sort_order(CatalogSortOrder::CustomSequence);
        assert_eq!(lib.visible_paths().len(), 2);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn rating_only_preserves_existing_camera_wb_and_orientation_in_xmp() {
        use crate::io::write_xmp_atomic_for_photo;
        let dir = std::env::temp_dir().join(format!(
            "firstproof_linux_wb_preserve_test_{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let p = dir.join("DSC0010.ARW");
        fs::write(&p, b"stub").unwrap();
        let mut xmp = XmpData::default();
        xmp.as_shot_temperature = Some(3200.0);
        xmp.as_shot_tint = Some(-6.0);
        xmp.edits.temperature = 3200.0;
        xmp.edits.tint = -6.0;
        write_xmp_atomic_for_photo(&p, &xmp).unwrap();

        let paths = vec![p.to_string_lossy().to_string()];
        persist_batch_rating(None, &paths, 4);

        let reloaded = read_xmp_file(&p).expect("reload xmp");
        assert_eq!(reloaded.rating, Some(4));
        assert_eq!(reloaded.edits.temperature, 3200.0);
        assert_eq!(reloaded.edits.tint, -6.0);
        assert!(!is_xmp_edited(&reloaded));

        // Explicit geometry/tone edits also remain intact across culling updates.
        let mut edited_xmp = reloaded;
        edited_xmp.edits.rotation = 90;
        write_xmp_atomic_for_photo(&p, &edited_xmp).unwrap();
        persist_batch_status(None, &paths, "Pick");
        let after_pick = read_xmp_file(&p).expect("reload picked xmp");
        assert_eq!(after_pick.edits.rotation, 90);
        assert_eq!(after_pick.rating, Some(4));
        assert!(is_xmp_edited(&after_pick));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn streaming_folder_load_emits_initial_progress_and_finished() {
        let dir = std::env::temp_dir().join(format!(
            "firstproof_linux_stream_test_{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let img = image::RgbImage::from_pixel(4, 4, image::Rgb([128, 128, 128]));
        img.save(dir.join("01.jpg")).unwrap();
        img.save(dir.join("02.jpg")).unwrap();

        let (tx, rx) = std::sync::mpsc::channel();
        open_and_index_folder_streaming(&dir, true, &tx);
        drop(tx);

        let events: Vec<FolderLoadEvent> = rx.into_iter().collect();
        assert!(events
            .iter()
            .any(|e| matches!(e, FolderLoadEvent::InitialSnapshot(c) if c.items.len() == 2)));
        assert!(events
            .iter()
            .any(|e| matches!(e, FolderLoadEvent::Progress { .. })));
        let finished = events
            .iter()
            .find_map(|e| match e {
                FolderLoadEvent::Finished(cat) => Some(cat),
                _ => None,
            })
            .expect("Finished event emitted");
        assert_eq!(finished.items.len(), 2);
        assert!(finished.db.is_some());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_folder_emits_error_without_creating_catalog_dir() {
        let missing = std::env::temp_dir().join(format!(
            "firstproof_linux_missing_dir_{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&missing);

        let (tx, rx) = std::sync::mpsc::channel();
        open_and_index_folder_streaming(&missing, true, &tx);
        drop(tx);

        let events: Vec<FolderLoadEvent> = rx.into_iter().collect();
        assert!(events
            .iter()
            .any(|e| matches!(e, FolderLoadEvent::Error(msg) if msg.contains("Folder unavailable"))));
        assert!(!missing.join(".firstproof").exists());
    }
}
