use firstproof_engine::{
    normalize_catalog_status, AlbumRecord, CatalogSortOrder, CollectionMembership, EqualityOp,
    MatchMode, NumericOp, PredicateRule, SmartAlbumQuery, SmartAlbumRecord, StringMatchOp,
    RAW_SENSOR_EXTENSIONS,
};
use rayon::prelude::*;
use rusqlite::types::Value as SqlValue;
use rusqlite::{params, params_from_iter, Connection, OptionalExtension, Result, Row};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::SystemTime;
use walkdir::WalkDir;

use crate::raw;
use crate::raw_decoder::{RawDecoder, RawlerDecoder};
use crate::takeout;
use crate::xmp;

pub const CURRENT_METADATA_VERSION: i32 = 3;
pub const FULL_EXIF_RESCAN_VERSION: i32 = 1;
const INDEX_CHUNK_SIZE: usize = 150;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
struct CollectionsManifest {
    version: u32,
    albums: Vec<AlbumManifestEntry>,
    smart_albums: Vec<SmartAlbumManifestEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct AlbumManifestEntry {
    name: String,
    description: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct SmartAlbumManifestEntry {
    name: String,
    query: SmartAlbumQuery,
}

#[derive(Debug, Clone, Copy)]
struct CachedFileState {
    modified_time: i64,
    file_size: i64,
    xmp_mtime: i64,
    metadata_version: i32,
}

struct IndexedPhotoEntry {
    record: PhotoRecord,
    has_edits: bool,
    xmp_mtime: i64,
    collections: Vec<CollectionMembership>,
}

struct XmpRefreshEntry {
    file_path: String,
    xmp_mtime: i64,
    has_xmp: bool,
    has_edits: bool,
    rating: Option<i32>,
    status: String,
    title: Option<String>,
    description: Option<String>,
    creator: Option<String>,
    copyright: Option<String>,
    keywords: Option<String>,
    latitude: Option<f64>,
    longitude: Option<f64>,
    collections: Vec<CollectionMembership>,
    updated_at: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PhotoRecord {
    pub id: i64,
    pub file_path: String,
    pub file_name: String,
    pub file_size: i64,
    pub modified_time: i64,
    pub camera_make: Option<String>,
    pub camera_model: Option<String>,
    pub lens_model: Option<String>,
    pub iso: Option<u32>,
    pub aperture: Option<f32>,
    pub shutter_speed: Option<String>,
    pub focal_length: Option<f32>,
    pub taken_time: Option<i64>,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
    pub title: Option<String>,
    pub description: Option<String>,
    pub creator: Option<String>,
    pub copyright: Option<String>,
    pub keywords: Option<String>,
    pub rating: Option<i32>,
    pub status: String, // "Pick", "Reject", "None"
    pub has_xmp: bool,
    pub has_takeout: bool,
    pub created_at: i64,
    pub updated_at: i64,
}

pub struct Database {
    conn: Mutex<Connection>,
    db_path: Option<PathBuf>,
}

impl Database {
    /// Opens or creates a SQLite database at the specified path.
    pub fn open<P: AsRef<Path>>(db_path: P) -> Result<Self> {
        let db_path = db_path.as_ref();
        if let Some(parent) = db_path.parent() {
            let _ = fs::create_dir_all(parent);
        }

        let open_result = (|| -> Result<Connection> {
            let conn = Connection::open(db_path)?;
            conn.execute_batch(
                "PRAGMA journal_mode = WAL;
                 PRAGMA synchronous = NORMAL;
                 PRAGMA foreign_keys = ON;",
            )?;
            // Quick integrity check: verify B-tree and page allocation integrity
            {
                let mut stmt = conn.prepare("PRAGMA quick_check(1);")?;
                let status: String = stmt.query_row([], |row| row.get(0))?;
                if status != "ok" {
                    return Err(rusqlite::Error::SqliteFailure(
                        rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_CORRUPT),
                        Some(format!("Database corruption detected: {}", status)),
                    ));
                }
            }
            Ok(conn)
        })();

        let conn = match open_result {
            Ok(c) => c,
            Err(e) => {
                eprintln!("[FirstProof] Database at {} corrupted or unreadable ({:?}). Self-healing with fresh index...", db_path.display(), e);
                // Self-healing: backup corrupt db and recreate clean database
                let corrupt_backup = db_path.with_extension("db.corrupt");
                let _ = fs::rename(db_path, corrupt_backup);
                let _ = fs::remove_file(format!("{}-wal", db_path.display()));
                let _ = fs::remove_file(format!("{}-shm", db_path.display()));

                let conn = Connection::open(db_path)?;
                conn.execute_batch(
                    "PRAGMA journal_mode = WAL;
                     PRAGMA synchronous = NORMAL;
                     PRAGMA foreign_keys = ON;",
                )?;
                conn
            }
        };

        let db = Database {
            conn: Mutex::new(conn),
            db_path: Some(db_path.to_path_buf()),
        };
        db.init_schema()?;
        if let Err(err) = db.restore_from_collections_manifest() {
            eprintln!("Warning: failed to restore collections from manifest: {err}");
        }

        // If a legacy LumenBox catalog exists, migrate records safely using pure SQL ATTACH
        let legacy_db = db_path
            .parent()
            .and_then(|p| p.parent())
            .map(|root| root.join(".lumenbox").join("catalog.db"));
        if let Some(legacy_path) = legacy_db {
            if legacy_path.exists() {
                let conn = db.conn.lock().unwrap_or_else(|e| e.into_inner());
                let legacy_str = legacy_path.to_string_lossy();
                if conn.execute("ATTACH DATABASE ? AS legacy;", [&*legacy_str]).is_ok() {
                    let _ = conn.execute(
                        "INSERT OR IGNORE INTO photos (
                            file_path, file_name, file_size, modified_time,
                            camera_make, camera_model, lens_model, iso, aperture, shutter_speed, focal_length,
                            taken_time, latitude, longitude, title, description, creator, copyright, keywords, rating, status,
                            has_xmp, has_takeout, created_at, updated_at
                        ) SELECT 
                            file_path, file_name, file_size, modified_time,
                            camera_make, camera_model, lens_model, iso, aperture, shutter_speed, focal_length,
                            taken_time, latitude, longitude, title, description, creator, copyright, keywords, rating, status,
                            has_xmp, has_takeout, created_at, updated_at
                        FROM legacy.photos;",
                        [],
                    );
                    let _ = conn.execute("DETACH DATABASE legacy;", []);
                }
                let _ = conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");
                drop(conn);
                if let Some(legacy_dir) = legacy_path.parent() {
                    let _ = fs::remove_dir_all(legacy_dir);
                }
            }
        }

        Ok(db)
    }

    /// Checkpoints all WAL journal pages into the main SQLite database and truncates WAL log.
    pub fn checkpoint_and_close(&self) {
        if let Ok(conn) = self.conn.lock() {
            let _ = conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");
        }
    }

    /// Creates in-memory database for testing
    pub fn open_in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory()?;
        conn.execute_batch("PRAGMA foreign_keys = ON;")?;
        let db = Database {
            conn: Mutex::new(conn),
            db_path: None,
        };
        db.init_schema()?;
        Ok(db)
    }

    fn init_schema(&self) -> Result<()> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS photos (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                file_path TEXT NOT NULL UNIQUE,
                file_name TEXT NOT NULL,
                file_size INTEGER NOT NULL,
                modified_time INTEGER NOT NULL,
                camera_make TEXT,
                camera_model TEXT,
                lens_model TEXT,
                iso INTEGER,
                aperture REAL,
                shutter_speed TEXT,
                focal_length REAL,
                taken_time INTEGER,
                latitude REAL,
                longitude REAL,
                title TEXT,
                description TEXT,
                creator TEXT,
                copyright TEXT,
                keywords TEXT,
                rating INTEGER,
                status TEXT NOT NULL DEFAULT 'None',
                has_xmp INTEGER NOT NULL DEFAULT 0,
                has_takeout INTEGER NOT NULL DEFAULT 0,
                has_edits INTEGER NOT NULL DEFAULT 0,
                xmp_mtime INTEGER NOT NULL DEFAULT 0,
                metadata_version INTEGER NOT NULL DEFAULT 1,
                created_at INTEGER NOT NULL,
                updated_at INTEGER NOT NULL
            );

            CREATE INDEX IF NOT EXISTS idx_photos_taken_time ON photos(taken_time);
            CREATE INDEX IF NOT EXISTS idx_photos_rating ON photos(rating);
            CREATE INDEX IF NOT EXISTS idx_photos_status ON photos(status);
            CREATE INDEX IF NOT EXISTS idx_photos_file_path ON photos(file_path);
            CREATE INDEX IF NOT EXISTS idx_photos_camera_model ON photos(camera_model);
            CREATE INDEX IF NOT EXISTS idx_photos_lens_model ON photos(lens_model);",
        )?;

        // Execute schema migrations if existing catalog database does not have new columns
        let _ = conn.execute("ALTER TABLE photos ADD COLUMN title TEXT;", []);
        let _ = conn.execute("ALTER TABLE photos ADD COLUMN creator TEXT;", []);
        let _ = conn.execute("ALTER TABLE photos ADD COLUMN copyright TEXT;", []);
        let _ = conn.execute("ALTER TABLE photos ADD COLUMN keywords TEXT;", []);
        let _ = conn.execute("ALTER TABLE photos ADD COLUMN has_edits INTEGER NOT NULL DEFAULT 0;", []);
        let _ = conn.execute("ALTER TABLE photos ADD COLUMN xmp_mtime INTEGER NOT NULL DEFAULT 0;", []);
        let _ = conn.execute("ALTER TABLE photos ADD COLUMN metadata_version INTEGER NOT NULL DEFAULT 1;", []);
        conn.execute_batch(
            "CREATE INDEX IF NOT EXISTS idx_photos_has_edits ON photos(has_edits);
             CREATE INDEX IF NOT EXISTS idx_photos_metadata_version ON photos(metadata_version);

             CREATE TABLE IF NOT EXISTS albums (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 name TEXT NOT NULL UNIQUE COLLATE NOCASE,
                 description TEXT,
                 created_at INTEGER NOT NULL,
                 updated_at INTEGER NOT NULL
             );

             CREATE TABLE IF NOT EXISTS album_photos (
                 album_id INTEGER NOT NULL,
                 file_path TEXT NOT NULL,
                 position INTEGER NOT NULL,
                 added_at INTEGER NOT NULL,
                 PRIMARY KEY (album_id, file_path),
                 FOREIGN KEY (album_id) REFERENCES albums(id) ON DELETE CASCADE,
                 FOREIGN KEY (file_path) REFERENCES photos(file_path) ON DELETE CASCADE ON UPDATE CASCADE
             );

             CREATE INDEX IF NOT EXISTS idx_album_photos_order
                 ON album_photos(album_id, position ASC, file_path ASC);
             CREATE INDEX IF NOT EXISTS idx_album_photos_file_path
                 ON album_photos(file_path);

             CREATE TABLE IF NOT EXISTS smart_albums (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 name TEXT NOT NULL UNIQUE COLLATE NOCASE,
                 query_json TEXT NOT NULL,
                 created_at INTEGER NOT NULL,
                 updated_at INTEGER NOT NULL
             );",
        )?;
        let _ = conn.execute("ALTER TABLE albums ADD COLUMN description TEXT;", []);

        Ok(())
    }

    /// Helper to resolve the database path for a catalog.
    /// Every session or library folder has its own isolated, self-contained database at `<folder>/.firstproof/catalog.db`.
    pub fn resolve_catalog_path<P: AsRef<Path>>(folder_path: P, _portable: bool) -> PathBuf {
        let folder = folder_path.as_ref();
        folder.join(".firstproof").join("catalog.db")
    }

    /// Indexes a folder recursively, inserting/updating records in SQLite with parallel CPU processing.
    pub fn index_folder<P: AsRef<Path>>(&self, folder_path: P) -> Result<u32> {
        self.index_folder_with_progress(folder_path, None)
    }

    /// Indexes a folder recursively in resumable WAL chunks with tiered XMP-only vs full-EXIF backfill.
    pub fn index_folder_with_progress<P: AsRef<Path>>(
        &self,
        folder_path: P,
        progress: Option<&(dyn Fn(u32, u32, &str) + Sync)>,
    ) -> Result<u32> {
        let folder_path = folder_path.as_ref();
        let folder_prefix = folder_path.to_string_lossy().to_string();
        let cache_map = self.preload_cache(&folder_prefix);

        if let Some(cb) = progress {
            cb(0, 0, "Scanning folder...");
        }

        // 1. Fast directory walk: collect all RAW and image file paths
        let mut candidates = Vec::new();
        for entry in WalkDir::new(folder_path)
            .follow_links(false)
            .into_iter()
            .filter_map(std::result::Result::ok)
        {
            let path = entry.path();
            if path.is_file() && is_supported_image(path) {
                candidates.push(path.to_path_buf());
            }
        }

        let total_candidates = candidates.len() as u32;
        let now = current_timestamp();

        // 2. Partition into unchanged, XMP-only refresh, or full EXIF+XMP+Takeout extraction
        enum WorkItem {
            XmpOnly {
                file_path: String,
                sidecar: Option<(PathBuf, i64)>,
            },
            FullExtract {
                path: PathBuf,
                file_size: i64,
                modified_time: i64,
                sidecar: Option<(PathBuf, i64)>,
            },
        }

        let mut xmp_refreshes: Vec<WorkItem> = Vec::new();
        let mut full_extracts: Vec<WorkItem> = Vec::new();

        for path in candidates {
            let Ok(metadata) = fs::metadata(&path) else {
                continue;
            };
            let file_path_str = path.to_string_lossy().to_string();
            let file_size = metadata.len() as i64;
            let modified_time = metadata
                .modified()
                .ok()
                .and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok())
                .map(|d| d.as_secs() as i64)
                .unwrap_or(0);
            let sidecar = resolve_sidecar_xmp(&path);
            let xmp_mtime = sidecar.as_ref().map(|(_, t)| *t).unwrap_or(0);

            if let Some(cached) = cache_map.get(&file_path_str) {
                let file_unchanged =
                    cached.modified_time == modified_time && cached.file_size == file_size;
                if file_unchanged {
                    if cached.xmp_mtime == xmp_mtime
                        && cached.metadata_version >= CURRENT_METADATA_VERSION
                    {
                        continue; // Unmodified image + sidecar + up-to-date schema
                    }
                    if cached.metadata_version >= FULL_EXIF_RESCAN_VERSION {
                        xmp_refreshes.push(WorkItem::XmpOnly {
                            file_path: file_path_str,
                            sidecar,
                        });
                        continue;
                    }
                }
            }

            full_extracts.push(WorkItem::FullExtract {
                path,
                file_size,
                modified_time,
                sidecar,
            });
        }

        let total_work = (xmp_refreshes.len() + full_extracts.len()) as u32;
        if total_work == 0 {
            return Ok(total_candidates);
        }

        let mut completed: u32 = 0;

        // 3a. Tiered XMP-only backfill (chunks committed immediately for resumability)
        if !xmp_refreshes.is_empty() {
            if let Some(cb) = progress {
                cb(0, total_work, "Updating metadata");
            }
            for chunk in xmp_refreshes.chunks(INDEX_CHUNK_SIZE) {
                let entries: Vec<XmpRefreshEntry> = chunk
                    .par_iter()
                    .filter_map(|item| match item {
                        WorkItem::XmpOnly { file_path, sidecar } => {
                            if let Some((xmp_path, xmp_mtime)) = sidecar {
                                if let Ok(xmp_data) = xmp::read_xmp_file(xmp_path) {
                                    let has_edits = crate::edits_has_modifications(
                                        &xmp_data.edits,
                                        xmp_data.as_shot_temperature,
                                        xmp_data.as_shot_tint,
                                    );
                                    let keywords = if xmp_data.keywords.is_empty() {
                                        None
                                    } else {
                                        Some(xmp_data.keywords.join(", "))
                                    };
                                    return Some(XmpRefreshEntry {
                                        file_path: file_path.clone(),
                                        xmp_mtime: *xmp_mtime,
                                        has_xmp: true,
                                        has_edits,
                                        rating: xmp_data.rating,
                                        status: xmp_data.status,
                                        title: xmp_data.title,
                                        description: xmp_data.description,
                                        creator: xmp_data.creator,
                                        copyright: xmp_data.copyright,
                                        keywords,
                                        latitude: xmp_data.latitude,
                                        longitude: xmp_data.longitude,
                                        collections: xmp_data.collections,
                                        updated_at: now,
                                    });
                                }
                            }
                            Some(XmpRefreshEntry {
                                file_path: file_path.clone(),
                                xmp_mtime: 0,
                                has_xmp: false,
                                has_edits: false,
                                rating: None,
                                status: "None".to_string(),
                                title: None,
                                description: None,
                                creator: None,
                                copyright: None,
                                keywords: None,
                                latitude: None,
                                longitude: None,
                                collections: Vec::new(),
                                updated_at: now,
                            })
                        }
                        WorkItem::FullExtract { .. } => None,
                    })
                    .collect();
                self.flush_xmp_refresh_batch(&entries)?;
                completed += chunk.len() as u32;
                if let Some(cb) = progress {
                    let phase = if full_extracts.is_empty() {
                        "Updating metadata"
                    } else {
                        "Indexing photos"
                    };
                    cb(completed, total_work, phase);
                }
            }
        }

        // 3b. Full parallel EXIF + XMP + Takeout extraction in resumable WAL chunks
        if !full_extracts.is_empty() {
            if let Some(cb) = progress {
                cb(completed, total_work, "Indexing photos");
            }
            for chunk in full_extracts.chunks(INDEX_CHUNK_SIZE) {
                let entries: Vec<IndexedPhotoEntry> = chunk
                    .par_iter()
                    .filter_map(|item| match item {
                        WorkItem::FullExtract {
                            path,
                            file_size,
                            modified_time,
                            sidecar,
                        } => {
                            let file_path_str = path.to_string_lossy().to_string();
                            let file_name = path
                                .file_name()
                                .and_then(|n| n.to_str())
                                .unwrap_or("")
                                .to_string();

                            // 1. RAW EXIF Extraction
                            let raw_meta = raw::extract_metadata(&file_path_str).ok();
                            let camera_make =
                                raw_meta.as_ref().and_then(|m| m.camera_make.clone());
                            let camera_model =
                                raw_meta.as_ref().and_then(|m| m.camera_model.clone());
                            let lens_model = raw_meta.as_ref().and_then(|m| m.lens_model.clone());
                            let iso = raw_meta.as_ref().and_then(|m| m.iso);
                            let aperture = raw_meta.as_ref().and_then(|m| m.aperture);
                            let shutter_speed =
                                raw_meta.as_ref().and_then(|m| m.shutter_speed.clone());
                            let focal_length =
                                raw_meta.as_ref().and_then(|m| m.focal_length);
                            let mut taken_time = raw_meta.as_ref().and_then(|m| m.taken_time);
                            let mut latitude = raw_meta.as_ref().and_then(|m| m.latitude);
                            let mut longitude = raw_meta.as_ref().and_then(|m| m.longitude);
                            let mut description =
                                raw_meta.as_ref().and_then(|m| m.description.clone());
                            let mut creator = raw_meta.as_ref().and_then(|m| m.creator.clone());
                            let mut copyright =
                                raw_meta.as_ref().and_then(|m| m.copyright.clone());
                            let mut title = None;
                            let mut keywords = None;

                            // 2. XMP Sidecar Integration
                            let mut has_xmp = false;
                            let mut has_edits = false;
                            let mut xmp_mtime = 0;
                            let mut rating = None;
                            let mut status = "None".to_string();
                            let mut collections = Vec::new();

                            if let Some((xmp_path, mtime)) = sidecar {
                                if let Ok(xmp_data) = xmp::read_xmp_file(xmp_path) {
                                    has_xmp = true;
                                    xmp_mtime = *mtime;
                                    has_edits = crate::edits_has_modifications(
                                        &xmp_data.edits,
                                        xmp_data.as_shot_temperature,
                                        xmp_data.as_shot_tint,
                                    );
                                    if xmp_data.rating.is_some() {
                                        rating = xmp_data.rating;
                                    }
                                    status = xmp_data.status;
                                    if xmp_data.latitude.is_some() {
                                        latitude = xmp_data.latitude;
                                    }
                                    if xmp_data.longitude.is_some() {
                                        longitude = xmp_data.longitude;
                                    }
                                    if xmp_data.title.is_some() {
                                        title = xmp_data.title;
                                    }
                                    if xmp_data.description.is_some() {
                                        description = xmp_data.description;
                                    }
                                    if xmp_data.creator.is_some() {
                                        creator = xmp_data.creator;
                                    }
                                    if xmp_data.copyright.is_some() {
                                        copyright = xmp_data.copyright;
                                    }
                                    if !xmp_data.keywords.is_empty() {
                                        keywords = Some(xmp_data.keywords.join(", "));
                                    }
                                    collections = xmp_data.collections;
                                }
                            }

                            // 3. Google Takeout JSON Sidecar Integration
                            let mut has_takeout = false;
                            if let Some(json_path) = takeout::match_takeout_json(path) {
                                if let Ok(takeout_meta) = takeout::parse_takeout_json(&json_path) {
                                    has_takeout = true;
                                    if latitude.is_none() {
                                        latitude = takeout_meta.latitude;
                                    }
                                    if longitude.is_none() {
                                        longitude = takeout_meta.longitude;
                                    }
                                    if taken_time.is_none() {
                                        taken_time = takeout_meta.taken_time;
                                    }
                                    if description.is_none() {
                                        description = takeout_meta.description;
                                    }
                                }
                            }

                            Some(IndexedPhotoEntry {
                                record: PhotoRecord {
                                    id: 0,
                                    file_path: file_path_str,
                                    file_name,
                                    file_size: *file_size,
                                    modified_time: *modified_time,
                                    camera_make,
                                    camera_model,
                                    lens_model,
                                    iso,
                                    aperture,
                                    shutter_speed,
                                    focal_length,
                                    taken_time,
                                    latitude,
                                    longitude,
                                    title,
                                    description,
                                    creator,
                                    copyright,
                                    keywords,
                                    rating,
                                    status,
                                    has_xmp,
                                    has_takeout,
                                    created_at: now,
                                    updated_at: now,
                                },
                                has_edits,
                                xmp_mtime,
                                collections,
                            })
                        }
                        WorkItem::XmpOnly { .. } => None,
                    })
                    .collect();

                self.flush_batch(&entries)?;
                completed += chunk.len() as u32;
                if let Some(cb) = progress {
                    cb(completed, total_work, "Indexing photos");
                }
            }
        }

        if let Err(err) = self.restore_from_collections_manifest() {
            eprintln!("Warning: failed to restore collections from manifest: {err}");
        }

        Ok(total_candidates)
    }

    pub fn get_stale_photo_count(&self) -> Result<u32> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM photos WHERE metadata_version < ?1",
            params![CURRENT_METADATA_VERSION],
            |row| row.get(0),
        )?;
        Ok(count.max(0) as u32)
    }

    fn preload_cache(&self, folder_prefix: &str) -> std::collections::HashMap<String, CachedFileState> {
        let mut map = std::collections::HashMap::new();
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let normalized_prefix = if folder_prefix.ends_with('/') || folder_prefix.ends_with(std::path::MAIN_SEPARATOR) {
            folder_prefix.to_string()
        } else {
            format!("{}{}", folder_prefix, std::path::MAIN_SEPARATOR)
        };
        let query = "SELECT file_path, modified_time, file_size, xmp_mtime, metadata_version FROM photos WHERE file_path LIKE ?1 || '%'";
        if let Ok(mut stmt) = conn.prepare(query) {
            let res = stmt.query_map([&normalized_prefix], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    CachedFileState {
                        modified_time: row.get(1)?,
                        file_size: row.get(2)?,
                        xmp_mtime: row.get(3)?,
                        metadata_version: row.get(4)?,
                    },
                ))
            });
            if let Ok(rows) = res {
                for r in rows.flatten() {
                    map.insert(r.0, r.1);
                }
            }
        }
        map
    }

    fn flush_xmp_refresh_batch(&self, batch: &[XmpRefreshEntry]) -> Result<()> {
        if batch.is_empty() {
            return Ok(());
        }
        let mut conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let tx = conn.transaction()?;
        {
            let mut stmt_with_xmp = tx.prepare_cached(
                "UPDATE photos SET
                    title = COALESCE(?1, title),
                    description = COALESCE(?2, description),
                    creator = COALESCE(?3, creator),
                    copyright = COALESCE(?4, copyright),
                    keywords = ?5,
                    rating = ?6,
                    status = ?7,
                    latitude = COALESCE(?8, latitude),
                    longitude = COALESCE(?9, longitude),
                    has_xmp = 1,
                    has_edits = ?10,
                    xmp_mtime = ?11,
                    metadata_version = ?12,
                    updated_at = ?13
                 WHERE file_path = ?14;",
            )?;
            let mut stmt_no_xmp = tx.prepare_cached(
                "UPDATE photos SET
                    has_xmp = 0,
                    has_edits = 0,
                    xmp_mtime = 0,
                    metadata_version = ?1,
                    updated_at = ?2
                 WHERE file_path = ?3;",
            )?;

            for item in batch {
                if item.has_xmp {
                    stmt_with_xmp.execute(params![
                        item.title,
                        item.description,
                        item.creator,
                        item.copyright,
                        item.keywords,
                        item.rating,
                        item.status,
                        item.latitude,
                        item.longitude,
                        if item.has_edits { 1 } else { 0 },
                        item.xmp_mtime,
                        CURRENT_METADATA_VERSION,
                        item.updated_at,
                        item.file_path,
                    ])?;
                } else {
                    stmt_no_xmp.execute(params![
                        CURRENT_METADATA_VERSION,
                        item.updated_at,
                        item.file_path,
                    ])?;
                }
                Self::reconcile_photo_collections_in_tx(
                    &tx,
                    &item.file_path,
                    &item.collections,
                    item.updated_at,
                )?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    fn flush_batch(&self, batch: &[IndexedPhotoEntry]) -> Result<()> {
        if batch.is_empty() {
            return Ok(());
        }
        let mut conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let tx = conn.transaction()?;
        {
            let mut stmt = tx.prepare_cached(
                "INSERT INTO photos (
                    file_path, file_name, file_size, modified_time,
                    camera_make, camera_model, lens_model, iso, aperture, shutter_speed, focal_length,
                    taken_time, latitude, longitude, title, description, creator, copyright, keywords, rating, status,
                    has_xmp, has_takeout, has_edits, xmp_mtime, metadata_version, created_at, updated_at
                ) VALUES (
                    ?1, ?2, ?3, ?4,
                    ?5, ?6, ?7, ?8, ?9, ?10, ?11,
                    ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21,
                    ?22, ?23, ?24, ?25, ?26, ?27, ?28
                ) ON CONFLICT(file_path) DO UPDATE SET
                    file_name = excluded.file_name,
                    file_size = excluded.file_size,
                    modified_time = excluded.modified_time,
                    camera_make = excluded.camera_make,
                    camera_model = excluded.camera_model,
                    lens_model = excluded.lens_model,
                    iso = excluded.iso,
                    aperture = excluded.aperture,
                    shutter_speed = excluded.shutter_speed,
                    focal_length = excluded.focal_length,
                    taken_time = excluded.taken_time,
                    latitude = excluded.latitude,
                    longitude = excluded.longitude,
                    title = excluded.title,
                    description = excluded.description,
                    creator = excluded.creator,
                    copyright = excluded.copyright,
                    keywords = excluded.keywords,
                    rating = excluded.rating,
                    status = excluded.status,
                    has_xmp = excluded.has_xmp,
                    has_takeout = excluded.has_takeout,
                    has_edits = excluded.has_edits,
                    xmp_mtime = excluded.xmp_mtime,
                    metadata_version = excluded.metadata_version,
                    updated_at = excluded.updated_at;"
            )?;

            for entry in batch {
                let p = &entry.record;
                stmt.execute(rusqlite::params![
                    p.file_path,
                    p.file_name,
                    p.file_size,
                    p.modified_time,
                    p.camera_make,
                    p.camera_model,
                    p.lens_model,
                    p.iso,
                    p.aperture,
                    p.shutter_speed,
                    p.focal_length,
                    p.taken_time,
                    p.latitude,
                    p.longitude,
                    p.title,
                    p.description,
                    p.creator,
                    p.copyright,
                    p.keywords,
                    p.rating,
                    p.status,
                    p.has_xmp,
                    p.has_takeout,
                    if entry.has_edits { 1 } else { 0 },
                    entry.xmp_mtime,
                    CURRENT_METADATA_VERSION,
                    p.created_at,
                    p.updated_at,
                ])?;
                Self::reconcile_photo_collections_in_tx(
                    &tx,
                    &p.file_path,
                    &entry.collections,
                    p.updated_at,
                )?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn upsert_photo(&self, photo: &PhotoRecord) -> Result<()> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let now = current_timestamp();

        conn.execute(
            "INSERT INTO photos (
                file_path, file_name, file_size, modified_time,
                camera_make, camera_model, lens_model, iso, aperture, shutter_speed, focal_length,
                taken_time, latitude, longitude, title, description, creator, copyright, keywords, rating, status,
                has_xmp, has_takeout, has_edits, xmp_mtime, metadata_version, created_at, updated_at
            ) VALUES (
                ?1, ?2, ?3, ?4,
                ?5, ?6, ?7, ?8, ?9, ?10, ?11,
                ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21,
                ?22, ?23, ?24, ?25, ?26, ?27, ?28
            ) ON CONFLICT(file_path) DO UPDATE SET
                file_name = excluded.file_name,
                file_size = excluded.file_size,
                modified_time = excluded.modified_time,
                camera_make = excluded.camera_make,
                camera_model = excluded.camera_model,
                lens_model = excluded.lens_model,
                iso = excluded.iso,
                aperture = excluded.aperture,
                shutter_speed = excluded.shutter_speed,
                focal_length = excluded.focal_length,
                taken_time = excluded.taken_time,
                latitude = excluded.latitude,
                longitude = excluded.longitude,
                title = COALESCE(excluded.title, photos.title),
                description = COALESCE(excluded.description, photos.description),
                creator = COALESCE(excluded.creator, photos.creator),
                copyright = COALESCE(excluded.copyright, photos.copyright),
                keywords = COALESCE(excluded.keywords, photos.keywords),
                rating = COALESCE(excluded.rating, photos.rating),
                status = CASE WHEN excluded.status != 'None' THEN excluded.status ELSE photos.status END,
                has_xmp = excluded.has_xmp,
                has_takeout = excluded.has_takeout,
                metadata_version = excluded.metadata_version,
                updated_at = excluded.updated_at;",
            params![
                photo.file_path,
                photo.file_name,
                photo.file_size,
                photo.modified_time,
                photo.camera_make,
                photo.camera_model,
                photo.lens_model,
                photo.iso,
                photo.aperture,
                photo.shutter_speed,
                photo.focal_length,
                photo.taken_time,
                photo.latitude,
                photo.longitude,
                photo.title,
                photo.description,
                photo.creator,
                photo.copyright,
                photo.keywords,
                photo.rating,
                photo.status,
                if photo.has_xmp { 1 } else { 0 },
                if photo.has_takeout { 1 } else { 0 },
                0,
                0,
                CURRENT_METADATA_VERSION,
                photo.created_at,
                now,
            ],
        )?;

        Ok(())
    }

    pub fn get_photo(&self, file_path: &str) -> Result<Option<PhotoRecord>> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let mut stmt = conn.prepare(
            "SELECT id, file_path, file_name, file_size, modified_time,
                    camera_make, camera_model, lens_model, iso, aperture, shutter_speed, focal_length,
                    taken_time, latitude, longitude, title, description, creator, copyright, keywords, rating, status,
                    has_xmp, has_takeout, created_at, updated_at
             FROM photos WHERE file_path = ?1",
        )?;

        let mut rows = stmt.query(params![file_path])?;
        if let Some(row) = rows.next()? {
            Ok(Some(PhotoRecord {
                id: row.get(0)?,
                file_path: row.get(1)?,
                file_name: row.get(2)?,
                file_size: row.get(3)?,
                modified_time: row.get(4)?,
                camera_make: row.get(5)?,
                camera_model: row.get(6)?,
                lens_model: row.get(7)?,
                iso: row.get(8)?,
                aperture: row.get(9)?,
                shutter_speed: row.get(10)?,
                focal_length: row.get(11)?,
                taken_time: row.get(12)?,
                latitude: row.get(13)?,
                longitude: row.get(14)?,
                title: row.get(15)?,
                description: row.get(16)?,
                creator: row.get(17)?,
                copyright: row.get(18)?,
                keywords: row.get(19)?,
                rating: row.get(20)?,
                status: row.get(21)?,
                has_xmp: row.get::<_, i32>(22)? != 0,
                has_takeout: row.get::<_, i32>(23)? != 0,
                created_at: row.get(24)?,
                updated_at: row.get(25)?,
            }))
        } else {
            Ok(None)
        }
    }

    pub fn get_all_photos(&self) -> Result<Vec<PhotoRecord>> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let mut stmt = conn.prepare(
            "SELECT id, file_path, file_name, file_size, modified_time,
                    camera_make, camera_model, lens_model, iso, aperture, shutter_speed, focal_length,
                    taken_time, latitude, longitude, title, description, creator, copyright, keywords, rating, status,
                    has_xmp, has_takeout, created_at, updated_at
             FROM photos ORDER BY taken_time DESC, file_name ASC",
        )?;

        let photo_iter = stmt.query_map([], photo_record_from_row)?;

        let mut photos = Vec::new();
        for p in photo_iter {
            photos.push(p?);
        }
        Ok(photos)
    }

    pub fn get_camera_counts(&self, raw_only: bool) -> Result<Vec<firstproof_engine::CameraCountRecord>> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let mut stmt = conn.prepare("SELECT camera_make, camera_model, file_path FROM photos")?;
        let rows = stmt.query_map([], |row| {
            Ok((
                row.get::<_, Option<String>>(0)?,
                row.get::<_, Option<String>>(1)?,
                row.get::<_, String>(2)?,
            ))
        })?;

        let mut pairs: Vec<(Option<String>, Option<String>)> = Vec::new();
        for row in rows {
            let (make, model, file_path) = row?;
            if raw_only && !firstproof_engine::is_raw_file_path(&file_path) {
                continue;
            }
            pairs.push((make, model));
        }

        Ok(firstproof_engine::aggregate_camera_counts(
            pairs
                .iter()
                .map(|(mk, md)| (mk.as_deref(), md.as_deref())),
        ))
    }

    fn reconcile_photo_collections_in_tx(
        tx: &rusqlite::Transaction<'_>,
        file_path: &str,
        collections: &[CollectionMembership],
        now: i64,
    ) -> Result<()> {
        tx.execute("DELETE FROM album_photos WHERE file_path = ?1", params![file_path])?;
        if collections.is_empty() {
            return Ok(());
        }
        let mut stmt_album = tx.prepare_cached(
            "INSERT OR IGNORE INTO albums (name, description, created_at, updated_at)
             VALUES (?1, NULL, ?2, ?2)",
        )?;
        let mut stmt_album_id = tx.prepare_cached(
            "SELECT id FROM albums WHERE name = ?1",
        )?;
        let mut stmt_insert = tx.prepare_cached(
            "INSERT OR REPLACE INTO album_photos (album_id, file_path, position, added_at)
             VALUES (?1, ?2, ?3, ?4)",
        )?;
        for membership in collections {
            let trimmed = membership.album_name.trim();
            if trimmed.is_empty() {
                continue;
            }
            stmt_album.execute(params![trimmed, now])?;
            let album_id: i64 = stmt_album_id.query_row(params![trimmed], |row| row.get(0))?;
            stmt_insert.execute(params![album_id, file_path, membership.position as i64, now])?;
        }
        Ok(())
    }

    fn collections_manifest_path(&self) -> Option<PathBuf> {
        self.db_path
            .as_ref()
            .and_then(|p| p.parent().map(|dir| dir.join("collections.json")))
    }

    fn write_collections_manifest(&self) -> std::io::Result<()> {
        let Some(manifest_path) = self.collections_manifest_path() else {
            return Ok(());
        };
        let (albums, smart_albums) = {
            let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
            let mut stmt = conn
                .prepare("SELECT name, description FROM albums ORDER BY LOWER(name) ASC")
                .map_err(std::io::Error::other)?;
            let rows = stmt
                .query_map([], |row| {
                    Ok(AlbumManifestEntry {
                        name: row.get(0)?,
                        description: row.get(1)?,
                    })
                })
                .map_err(std::io::Error::other)?;
            let mut list = Vec::new();
            for row in rows.flatten() {
                list.push(row);
            }
            drop(stmt);

            let mut stmt_smart = conn
                .prepare("SELECT name, query_json FROM smart_albums ORDER BY LOWER(name) ASC")
                .map_err(std::io::Error::other)?;
            let smart_rows = stmt_smart
                .query_map([], |row| {
                    Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
                })
                .map_err(std::io::Error::other)?;
            let mut smart_list = Vec::new();
            for item in smart_rows.flatten() {
                if let Ok(query) = serde_json::from_str::<SmartAlbumQuery>(&item.1) {
                    smart_list.push(SmartAlbumManifestEntry {
                        name: item.0,
                        query,
                    });
                }
            }
            (list, smart_list)
        };

        let manifest = CollectionsManifest {
            version: 2,
            albums,
            smart_albums,
        };
        if let Some(parent) = manifest_path.parent() {
            fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(&manifest).map_err(std::io::Error::other)?;
        let tmp_path = manifest_path.with_extension("json.tmp");
        fs::write(&tmp_path, json)?;
        fs::rename(tmp_path, manifest_path)?;
        Ok(())
    }

    fn restore_from_collections_manifest(&self) -> Result<()> {
        let Some(manifest_path) = self.collections_manifest_path() else {
            return Ok(());
        };
        let Ok(raw) = fs::read_to_string(&manifest_path) else {
            return Ok(());
        };
        let Ok(manifest) = serde_json::from_str::<CollectionsManifest>(&raw) else {
            return Ok(());
        };
        let now = current_timestamp();
        let mut conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let tx = conn.transaction()?;
        {
            let mut stmt_album = tx.prepare_cached(
                "UPDATE albums SET description = ?1 WHERE name = ?2 AND (description IS NULL OR description = '')",
            )?;
            for entry in manifest.albums {
                if let Some(desc) = entry.description {
                    if !desc.trim().is_empty() {
                        stmt_album.execute(params![desc, entry.name])?;
                    }
                }
            }

            let mut stmt_smart = tx.prepare_cached(
                "INSERT OR IGNORE INTO smart_albums (name, query_json, created_at, updated_at) VALUES (?1, ?2, ?3, ?3)",
            )?;
            for entry in manifest.smart_albums {
                let trimmed = entry.name.trim();
                if trimmed.is_empty() {
                    continue;
                }
                if let Ok(query_json) = serde_json::to_string(&entry.query) {
                    stmt_smart.execute(params![trimmed, query_json, now])?;
                }
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn list_albums(&self) -> Result<Vec<AlbumRecord>> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let mut stmt = conn.prepare(
            "SELECT a.id, a.name, a.description, COUNT(ap.file_path) AS photo_count, a.created_at, a.updated_at
             FROM albums a
             LEFT JOIN album_photos ap ON ap.album_id = a.id
             GROUP BY a.id
             ORDER BY LOWER(a.name) ASC, a.name ASC",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(AlbumRecord {
                id: row.get(0)?,
                name: row.get(1)?,
                description: row.get(2)?,
                photo_count: row.get::<_, i64>(3)?.max(0) as u32,
                created_at: row.get(4)?,
                updated_at: row.get(5)?,
            })
        })?;
        let mut albums = Vec::new();
        for row in rows {
            albums.push(row?);
        }
        Ok(albums)
    }

    pub fn create_album(&self, name: &str, description: Option<&str>) -> std::result::Result<AlbumRecord, String> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err("Album name cannot be empty".to_string());
        }
        let normalized_desc = description
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        let now = current_timestamp();

        let id = {
            let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
            conn.execute(
                "INSERT INTO albums (name, description, created_at, updated_at) VALUES (?1, ?2, ?3, ?3)",
                params![trimmed, normalized_desc, now],
            )
            .map_err(|e| format!("Failed to create album '{}': {}", trimmed, e))?;
            conn.last_insert_rowid()
        };

        if let Err(err) = self.write_collections_manifest() {
            eprintln!("Warning: failed to write collections manifest: {err}");
        }
        Ok(AlbumRecord {
            id,
            name: trimmed.to_string(),
            description: normalized_desc,
            photo_count: 0,
            created_at: now,
            updated_at: now,
        })
    }

    pub fn update_album(
        &self,
        album_id: i64,
        name: &str,
        description: Option<&str>,
    ) -> std::result::Result<AlbumRecord, String> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err("Album name cannot be empty".to_string());
        }
        let normalized_desc = description
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        let now = current_timestamp();

        let (old_name, member_paths) = {
            let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
            let old_name: String = conn
                .query_row(
                    "SELECT name FROM albums WHERE id = ?1",
                    params![album_id],
                    |r| r.get(0),
                )
                .map_err(|e| format!("Album {} not found: {}", album_id, e))?;
            conn.execute(
                "UPDATE albums SET name = ?1, description = ?2, updated_at = ?3 WHERE id = ?4",
                params![trimmed, normalized_desc, now, album_id],
            )
            .map_err(|e| format!("Failed to update album '{}': {}", trimmed, e))?;

            let mut paths = Vec::new();
            if old_name != trimmed {
                let mut stmt = conn
                    .prepare("SELECT file_path FROM album_photos WHERE album_id = ?1")
                    .map_err(|e| e.to_string())?;
                let rows = stmt
                    .query_map(params![album_id], |r| r.get::<_, String>(0))
                    .map_err(|e| e.to_string())?;
                for r in rows.flatten() {
                    paths.push(r);
                }
                drop(stmt);

                // Propagate renamed album to any InAlbum Smart Album predicates
                let mut stmt_smart = conn
                    .prepare("SELECT id, query_json FROM smart_albums")
                    .map_err(|e| e.to_string())?;
                let smart_rows = stmt_smart
                    .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))
                    .map_err(|e| e.to_string())?;
                let mut updates: Vec<(i64, String)> = Vec::new();
                for row in smart_rows.flatten() {
                    if let Ok(mut q) = serde_json::from_str::<SmartAlbumQuery>(&row.1) {
                        let mut dirty = false;
                        for rule in &mut q.rules {
                            if let PredicateRule::InAlbum { album_name, .. } = rule {
                                if album_name.trim().eq_ignore_ascii_case(&old_name) {
                                    *album_name = trimmed.to_string();
                                    dirty = true;
                                }
                            }
                        }
                        if dirty {
                            if let Ok(updated_json) = serde_json::to_string(&q) {
                                updates.push((row.0, updated_json));
                            }
                        }
                    }
                }
                drop(stmt_smart);
                for (sa_id, updated_json) in updates {
                    let _ = conn.execute(
                        "UPDATE smart_albums SET query_json = ?1, updated_at = ?2 WHERE id = ?3",
                        params![updated_json, now, sa_id],
                    );
                }
            }
            (old_name, paths)
        };

        if let Err(err) = self.write_collections_manifest() {
            eprintln!("Warning: failed to write collections manifest: {err}");
        }
        if old_name != trimmed && !member_paths.is_empty() {
            if let Err(err) = self.sync_photo_collections_to_xmp(&member_paths) {
                eprintln!("Warning: failed to sync renamed album to XMP: {err}");
            }
        }

        let albums = self.list_albums().map_err(|e| e.to_string())?;
        albums
            .into_iter()
            .find(|a| a.id == album_id)
            .ok_or_else(|| format!("Album {} missing after update", album_id))
    }

    pub fn delete_album(&self, album_id: i64) -> std::result::Result<(), String> {
        let member_paths = {
            let mut conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
            let mut paths = Vec::new();
            {
                let mut stmt = conn
                    .prepare("SELECT file_path FROM album_photos WHERE album_id = ?1")
                    .map_err(|e| e.to_string())?;
                let rows = stmt
                    .query_map(params![album_id], |r| r.get::<_, String>(0))
                    .map_err(|e| e.to_string())?;
                for r in rows.flatten() {
                    paths.push(r);
                }
            }
            let tx = conn.transaction().map_err(|e| e.to_string())?;
            tx.execute("DELETE FROM album_photos WHERE album_id = ?1", params![album_id])
                .map_err(|e| e.to_string())?;
            tx.execute("DELETE FROM albums WHERE id = ?1", params![album_id])
                .map_err(|e| e.to_string())?;
            tx.commit().map_err(|e| e.to_string())?;
            paths
        };

        if let Err(err) = self.write_collections_manifest() {
            eprintln!("Warning: failed to write collections manifest: {err}");
        }
        if !member_paths.is_empty() {
            if let Err(err) = self.sync_photo_collections_to_xmp(&member_paths) {
                eprintln!("Warning: failed to sync deleted album to XMP: {err}");
            }
        }
        Ok(())
    }

    pub fn add_photos_to_album(
        &self,
        album_id: i64,
        file_paths: &[String],
    ) -> std::result::Result<u32, String> {
        if file_paths.is_empty() {
            return Ok(0);
        }
        let now = current_timestamp();
        let added_paths = {
            let mut conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
            let tx = conn.transaction().map_err(|e| e.to_string())?;
            let max_pos: Option<i64> = tx
                .query_row(
                    "SELECT MAX(position) FROM album_photos WHERE album_id = ?1",
                    params![album_id],
                    |r| r.get(0),
                )
                .map_err(|e| e.to_string())?;
            let mut next_pos = max_pos.map(|p| p + 1).unwrap_or(0);
            let mut added = Vec::new();

            {
                let mut check_photo = tx
                    .prepare_cached("SELECT 1 FROM photos WHERE file_path = ?1")
                    .map_err(|e| e.to_string())?;
                let mut check_member = tx
                    .prepare_cached(
                        "SELECT 1 FROM album_photos WHERE album_id = ?1 AND file_path = ?2",
                    )
                    .map_err(|e| e.to_string())?;
                let mut insert = tx
                    .prepare_cached(
                        "INSERT INTO album_photos (album_id, file_path, position, added_at)
                         VALUES (?1, ?2, ?3, ?4)",
                    )
                    .map_err(|e| e.to_string())?;

                for path in file_paths {
                    let exists_in_db: bool = check_photo
                        .query_row(params![path], |_| Ok(true))
                        .optional()
                        .map_err(|e| e.to_string())?
                        .unwrap_or(false);
                    if !exists_in_db {
                        continue;
                    }
                    let already_member: bool = check_member
                        .query_row(params![album_id, path], |_| Ok(true))
                        .optional()
                        .map_err(|e| e.to_string())?
                        .unwrap_or(false);
                    if already_member {
                        continue;
                    }
                    insert
                        .execute(params![album_id, path, next_pos, now])
                        .map_err(|e| e.to_string())?;
                    next_pos += 1;
                    added.push(path.clone());
                }
            }

            if !added.is_empty() {
                tx.execute(
                    "UPDATE albums SET updated_at = ?1 WHERE id = ?2",
                    params![now, album_id],
                )
                .map_err(|e| e.to_string())?;
            }
            tx.commit().map_err(|e| e.to_string())?;
            added
        };

        if !added_paths.is_empty() {
            if let Err(err) = self.sync_photo_collections_to_xmp(&added_paths) {
                eprintln!("Warning: failed to sync added album photos to XMP: {err}");
            }
        }
        Ok(added_paths.len() as u32)
    }

    pub fn remove_photos_from_album(
        &self,
        album_id: i64,
        file_paths: &[String],
    ) -> std::result::Result<u32, String> {
        if file_paths.is_empty() {
            return Ok(0);
        }
        let now = current_timestamp();
        let (removed_count, paths_to_sync) = {
            let mut conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
            let tx = conn.transaction().map_err(|e| e.to_string())?;
            let mut removed = 0u32;
            let mut touched = Vec::new();

            {
                let mut del = tx
                    .prepare_cached(
                        "DELETE FROM album_photos WHERE album_id = ?1 AND file_path = ?2",
                    )
                    .map_err(|e| e.to_string())?;
                for path in file_paths {
                    let changes = del.execute(params![album_id, path]).map_err(|e| e.to_string())?;
                    if changes > 0 {
                        removed += changes as u32;
                        touched.push(path.clone());
                    }
                }
            }

            if removed > 0 {
                let mut remaining: Vec<(String, i64)> = Vec::new();
                {
                    let mut stmt = tx
                        .prepare(
                            "SELECT file_path, position FROM album_photos
                             WHERE album_id = ?1
                             ORDER BY position ASC, file_path ASC",
                        )
                        .map_err(|e| e.to_string())?;
                    let rows = stmt
                        .query_map(params![album_id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))
                        .map_err(|e| e.to_string())?;
                    for r in rows.flatten() {
                        remaining.push(r);
                    }
                }
                {
                    let mut upd = tx
                        .prepare_cached(
                            "UPDATE album_photos SET position = ?1 WHERE album_id = ?2 AND file_path = ?3",
                        )
                        .map_err(|e| e.to_string())?;
                    for (idx, (path, old_pos)) in remaining.into_iter().enumerate() {
                        let new_pos = idx as i64;
                        if new_pos != old_pos {
                            upd.execute(params![new_pos, album_id, path])
                                .map_err(|e| e.to_string())?;
                            touched.push(path);
                        }
                    }
                }
                tx.execute(
                    "UPDATE albums SET updated_at = ?1 WHERE id = ?2",
                    params![now, album_id],
                )
                .map_err(|e| e.to_string())?;
            }

            tx.commit().map_err(|e| e.to_string())?;
            (removed, touched)
        };

        if !paths_to_sync.is_empty() {
            if let Err(err) = self.sync_photo_collections_to_xmp(&paths_to_sync) {
                eprintln!("Warning: failed to sync removed album photos to XMP: {err}");
            }
        }
        Ok(removed_count)
    }

    pub fn reorder_album_photos(
        &self,
        album_id: i64,
        ordered_file_paths: &[String],
    ) -> std::result::Result<(), String> {
        let now = current_timestamp();
        let changed_paths = {
            let mut conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
            let tx = conn.transaction().map_err(|e| e.to_string())?;

            let mut existing_positions: HashMap<String, i64> = HashMap::new();
            let mut existing_order: Vec<String> = Vec::new();
            {
                let mut stmt = tx
                    .prepare(
                        "SELECT file_path, position FROM album_photos
                         WHERE album_id = ?1
                         ORDER BY position ASC, file_path ASC",
                    )
                    .map_err(|e| e.to_string())?;
                let rows = stmt
                    .query_map(params![album_id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))
                    .map_err(|e| e.to_string())?;
                for r in rows.flatten() {
                    existing_positions.insert(r.0.clone(), r.1);
                    existing_order.push(r.0);
                }
            }

            let mut seen: HashSet<String> = HashSet::new();
            let mut final_order: Vec<String> = Vec::with_capacity(existing_order.len());
            for path in ordered_file_paths {
                if existing_positions.contains_key(path) && seen.insert(path.clone()) {
                    final_order.push(path.clone());
                }
            }
            for path in existing_order {
                if seen.insert(path.clone()) {
                    final_order.push(path);
                }
            }

            let mut changed = Vec::new();
            {
                let mut upd = tx
                    .prepare_cached(
                        "UPDATE album_photos SET position = ?1 WHERE album_id = ?2 AND file_path = ?3",
                    )
                    .map_err(|e| e.to_string())?;
                for (idx, path) in final_order.iter().enumerate() {
                    let new_pos = idx as i64;
                    if existing_positions.get(path).copied() != Some(new_pos) {
                        upd.execute(params![new_pos, album_id, path])
                            .map_err(|e| e.to_string())?;
                        changed.push(path.clone());
                    }
                }
            }
            if !changed.is_empty() {
                tx.execute(
                    "UPDATE albums SET updated_at = ?1 WHERE id = ?2",
                    params![now, album_id],
                )
                .map_err(|e| e.to_string())?;
            }
            tx.commit().map_err(|e| e.to_string())?;
            changed
        };

        if !changed_paths.is_empty() {
            if let Err(err) = self.sync_photo_collections_to_xmp(&changed_paths) {
                eprintln!("Warning: failed to sync reordered album photos to XMP: {err}");
            }
        }
        Ok(())
    }

    pub fn get_album_photo_paths(&self, album_id: i64) -> Result<Vec<String>> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let mut stmt = conn.prepare(
            "SELECT file_path FROM album_photos WHERE album_id = ?1 ORDER BY position ASC, file_path ASC",
        )?;
        let rows = stmt.query_map(params![album_id], |r| r.get::<_, String>(0))?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn get_album_photos(&self, album_id: i64) -> Result<Vec<PhotoRecord>> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let mut stmt = conn.prepare(
            "SELECT p.id, p.file_path, p.file_name, p.file_size, p.modified_time,
                    p.camera_make, p.camera_model, p.lens_model, p.iso, p.aperture, p.shutter_speed, p.focal_length,
                    p.taken_time, p.latitude, p.longitude, p.title, p.description, p.creator, p.copyright, p.keywords, p.rating, p.status,
                    p.has_xmp, p.has_takeout, p.created_at, p.updated_at
             FROM photos p
             INNER JOIN album_photos ap ON ap.file_path = p.file_path
             WHERE ap.album_id = ?1
             ORDER BY ap.position ASC, p.file_path ASC",
        )?;

        let photo_iter = stmt.query_map(params![album_id], photo_record_from_row)?;

        let mut photos = Vec::new();
        for p in photo_iter {
            photos.push(p?);
        }
        Ok(photos)
    }

    pub fn get_distinct_lenses(&self) -> Result<Vec<String>> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let mut stmt = conn.prepare(
            "SELECT DISTINCT TRIM(lens_model)
             FROM photos
             WHERE lens_model IS NOT NULL AND TRIM(lens_model) != ''
             ORDER BY LOWER(TRIM(lens_model)) ASC",
        )?;
        let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
        let mut lenses = Vec::new();
        for row in rows {
            lenses.push(row?);
        }
        Ok(lenses)
    }

    pub fn list_smart_albums(&self) -> Result<Vec<SmartAlbumRecord>> {
        let raw_rows: Vec<(i64, String, String, i64, i64)> = {
            let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
            let mut stmt = conn.prepare(
                "SELECT id, name, query_json, created_at, updated_at
                 FROM smart_albums
                 ORDER BY LOWER(name) ASC, name ASC",
            )?;
            let rows = stmt.query_map([], |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                ))
            })?;
            let mut list = Vec::new();
            for row in rows {
                list.push(row?);
            }
            list
        };

        let mut records = Vec::with_capacity(raw_rows.len());
        for (id, name, query_json, created_at, updated_at) in raw_rows {
            let query: SmartAlbumQuery = serde_json::from_str(&query_json).unwrap_or(SmartAlbumQuery {
                match_mode: MatchMode::All,
                rules: Vec::new(),
            });
            let match_count = self.count_smart_album_matches(&query, false).unwrap_or(0);
            records.push(SmartAlbumRecord {
                id,
                name,
                query,
                match_count,
                created_at,
                updated_at,
            });
        }
        Ok(records)
    }

    pub fn save_smart_album(
        &self,
        id: Option<i64>,
        name: &str,
        query: &SmartAlbumQuery,
    ) -> std::result::Result<SmartAlbumRecord, String> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err("Smart album name cannot be empty".to_string());
        }
        let query_json =
            serde_json::to_string(query).map_err(|e| format!("Failed to encode smart album query: {e}"))?;
        let now = current_timestamp();

        let (saved_id, created_at) = {
            let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(existing_id) = id {
                let updated = conn
                    .execute(
                        "UPDATE smart_albums SET name = ?1, query_json = ?2, updated_at = ?3 WHERE id = ?4",
                        params![trimmed, query_json, now, existing_id],
                    )
                    .map_err(|e| format!("Failed to update smart album '{}': {}", trimmed, e))?;
                if updated == 0 {
                    return Err(format!("Smart album {} not found", existing_id));
                }
                let created: i64 = conn
                    .query_row(
                        "SELECT created_at FROM smart_albums WHERE id = ?1",
                        params![existing_id],
                        |r| r.get(0),
                    )
                    .unwrap_or(now);
                (existing_id, created)
            } else {
                conn.execute(
                    "INSERT INTO smart_albums (name, query_json, created_at, updated_at) VALUES (?1, ?2, ?3, ?3)",
                    params![trimmed, query_json, now],
                )
                .map_err(|e| format!("Failed to create smart album '{}': {}", trimmed, e))?;
                (conn.last_insert_rowid(), now)
            }
        };

        if let Err(err) = self.write_collections_manifest() {
            eprintln!("Warning: failed to write collections manifest: {err}");
        }
        let match_count = self.count_smart_album_matches(query, false).unwrap_or(0);
        Ok(SmartAlbumRecord {
            id: saved_id,
            name: trimmed.to_string(),
            query: query.clone(),
            match_count,
            created_at,
            updated_at: now,
        })
    }

    pub fn delete_smart_album(&self, smart_album_id: i64) -> std::result::Result<(), String> {
        {
            let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
            conn.execute(
                "DELETE FROM smart_albums WHERE id = ?1",
                params![smart_album_id],
            )
            .map_err(|e| e.to_string())?;
        }
        if let Err(err) = self.write_collections_manifest() {
            eprintln!("Warning: failed to write collections manifest: {err}");
        }
        Ok(())
    }

    pub fn count_smart_album_matches(&self, query: &SmartAlbumQuery, raw_only: bool) -> Result<u32> {
        let (where_sql, bind_params) = compile_smart_album_where(query, raw_only);
        let sql = format!("SELECT COUNT(*) FROM photos p WHERE {where_sql}");
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let mut stmt = conn.prepare(&sql)?;
        let count: i64 = stmt.query_row(params_from_iter(bind_params), |row| row.get(0))?;
        Ok(count.max(0) as u32)
    }

    pub fn query_smart_album(
        &self,
        query: &SmartAlbumQuery,
        raw_only: bool,
        sort_order: CatalogSortOrder,
    ) -> Result<Vec<PhotoRecord>> {
        let (where_sql, bind_params) = compile_smart_album_where(query, raw_only);
        let sql = format!(
            "SELECT p.id, p.file_path, p.file_name, p.file_size, p.modified_time,
                    p.camera_make, p.camera_model, p.lens_model, p.iso, p.aperture, p.shutter_speed, p.focal_length,
                    p.taken_time, p.latitude, p.longitude, p.title, p.description, p.creator, p.copyright, p.keywords, p.rating, p.status,
                    p.has_xmp, p.has_takeout, p.created_at, p.updated_at
             FROM photos p
             WHERE {where_sql}"
        );
        let mut photos = {
            let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
            let mut stmt = conn.prepare(&sql)?;
            let photo_iter = stmt.query_map(params_from_iter(bind_params), photo_record_from_row)?;
            let mut list = Vec::new();
            for row in photo_iter {
                list.push(row?);
            }
            list
        };
        let resolved_sort = match sort_order {
            CatalogSortOrder::CustomSequence => CatalogSortOrder::DateNewest,
            other => other,
        };
        sort_photo_records(&mut photos, resolved_sort, &[]);
        Ok(photos)
    }

    pub fn reset_album_sequence(
        &self,
        album_id: i64,
        sort_order: CatalogSortOrder,
    ) -> std::result::Result<Vec<PhotoRecord>, String> {
        let mut photos = self.get_album_photos(album_id).map_err(|e| e.to_string())?;
        if sort_order != CatalogSortOrder::CustomSequence {
            sort_photo_records(&mut photos, sort_order, &[]);
        }
        let ordered_paths: Vec<String> = photos.iter().map(|p| p.file_path.clone()).collect();
        self.reorder_album_photos(album_id, &ordered_paths)?;
        Ok(photos)
    }

    pub fn sync_photo_collections_to_xmp(&self, file_paths: &[String]) -> Result<u32> {
        if file_paths.is_empty() {
            return Ok(0);
        }
        struct SyncTarget {
            file_path: String,
            memberships: Vec<CollectionMembership>,
            fallback_photo: Option<PhotoRecord>,
        }

        let unique_paths: Vec<String> = {
            let mut seen = HashSet::new();
            file_paths
                .iter()
                .filter(|p| seen.insert((*p).clone()))
                .cloned()
                .collect()
        };

        let targets: Vec<SyncTarget> = {
            let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
            let mut stmt_cols = conn.prepare(
                "SELECT a.name, ap.position
                 FROM album_photos ap
                 INNER JOIN albums a ON a.id = ap.album_id
                 WHERE ap.file_path = ?1
                 ORDER BY LOWER(a.name) ASC, a.name ASC",
            )?;
            let mut out = Vec::new();
            for path in unique_paths {
                let mut memberships = Vec::new();
                let rows = stmt_cols.query_map(params![path], |row| {
                    Ok(CollectionMembership {
                        album_name: row.get(0)?,
                        position: row.get::<_, i64>(1)?.max(0) as u32,
                    })
                })?;
                for r in rows.flatten() {
                    memberships.push(r);
                }
                // Fetch fallback photo metadata only inside same conn scope if needed
                out.push((path, memberships));
            }
            drop(stmt_cols);
            drop(conn);

            let mut enriched = Vec::with_capacity(out.len());
            for (path, memberships) in out {
                let fallback_photo = if Path::new(&path).exists() {
                    self.get_photo(&path).ok().flatten()
                } else {
                    None
                };
                enriched.push(SyncTarget {
                    file_path: path,
                    memberships,
                    fallback_photo,
                });
            }
            enriched
        };

        let updated: Vec<(String, i64)> = targets
            .into_par_iter()
            .filter_map(|target| {
                let p = Path::new(&target.file_path);
                if !p.exists() {
                    return None;
                }

                let existing = xmp::read_xmp_file(p).ok();
                if existing.is_none() && target.memberships.is_empty() {
                    return None;
                }

                let mut data = match existing {
                    Some(d) => d,
                    None => {
                        let mut d = firstproof_engine::XmpData::default();
                        if let Some(photo) = &target.fallback_photo {
                            d.rating = photo.rating;
                            d.status = photo.status.clone();
                            d.title = photo.title.clone();
                            d.description = photo.description.clone();
                            d.creator = photo.creator.clone();
                            d.copyright = photo.copyright.clone();
                            d.latitude = photo.latitude;
                            d.longitude = photo.longitude;
                            if let Some(kw) = &photo.keywords {
                                d.keywords = kw
                                    .split(',')
                                    .map(str::trim)
                                    .filter(|s| !s.is_empty())
                                    .map(str::to_string)
                                    .collect();
                            }
                        }
                        if firstproof_engine::is_raw_file_path(&target.file_path) {
                            let decoder = RawlerDecoder;
                            if let Ok(frame) = RawDecoder::decode(&decoder, p) {
                                let t = frame.as_shot_temperature();
                                let tint = frame.as_shot_tint();
                                d.as_shot_temperature = Some(t);
                                d.as_shot_tint = Some(tint);
                                d.edits.temperature = t;
                                d.edits.tint = tint;
                            }
                        }
                        if let Ok(meta) = raw::extract_metadata(p) {
                            if let Some(orient) = meta.orientation {
                                let dec = firstproof_engine::decode_exif_orientation(orient);
                                d.edits.rotation = dec.rotation;
                                d.edits.flip_horizontal = dec.flip_horizontal;
                                d.edits.flip_vertical = dec.flip_vertical;
                            }
                        }
                        d
                    }
                };

                data.collections = target.memberships;
                if xmp::write_xmp_file(p, &data).is_ok() {
                    let xmp_mtime = resolve_sidecar_xmp(p).map(|(_, m)| m).unwrap_or(0);
                    Some((target.file_path, xmp_mtime))
                } else {
                    None
                }
            })
            .collect();

        if updated.is_empty() {
            return Ok(0);
        }

        let count = updated.len() as u32;
        let mut conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let tx = conn.transaction()?;
        {
            let mut stmt = tx.prepare_cached(
                "UPDATE photos SET has_xmp = 1, xmp_mtime = ?1 WHERE file_path = ?2",
            )?;
            for (path, mtime) in updated {
                stmt.execute(params![mtime, path])?;
            }
        }
        tx.commit()?;
        Ok(count)
    }

    /// Filters a list of photo records, clustering captures by parent directory and normalized stem.
    /// In any cluster with multiple candidate files (e.g. Lightroom exports like `_edited.jpg`, `-1.dng`),
    /// strictly preserves the single highest-precedence master negative with zero disk I/O.
    pub fn filter_derivative_records(&self, records: Vec<PhotoRecord>) -> Vec<PhotoRecord> {
        Self::filter_derivative_records_in_memory(records)
    }

    pub fn filter_derivative_records_in_memory(records: Vec<PhotoRecord>) -> Vec<PhotoRecord> {
        if records.len() <= 1 {
            return records;
        }

        use std::collections::HashMap;
        // Group indices by normalized_stem to cluster captures across directory subfolders with zero disk I/O
        let mut groups: HashMap<String, Vec<usize>> = HashMap::new();
        for (idx, r) in records.iter().enumerate() {
            let p = Path::new(&r.file_path);
            let stem = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            let norm = normalize_stem(&stem);
            groups.entry(norm).or_default().push(idx);
        }

        let mut winning_indices: std::collections::HashSet<usize> = std::collections::HashSet::new();
        for (_key, group_indices) in groups {
            if group_indices.len() == 1 {
                winning_indices.insert(group_indices[0]);
                continue;
            }

            let mut partitioned: Vec<Vec<usize>> = Vec::new();
            for idx in group_indices {
                let item = &records[idx];
                let mut matched = false;
                for cluster in &mut partitioned {
                    if cluster.iter().any(|&existing_idx| {
                        are_same_capture_records(&records[existing_idx], item)
                    }) {
                        cluster.push(idx);
                        matched = true;
                        break;
                    }
                }
                if !matched {
                    partitioned.push(vec![idx]);
                }
            }

            for mut cluster in partitioned {
                cluster.sort_by_key(|&idx| score_candidate_record(&records[idx]));
                if let Some(&winner_idx) = cluster.first() {
                    winning_indices.insert(winner_idx);
                }
            }
        }

        records
            .into_iter()
            .enumerate()
            .filter_map(|(idx, r)| {
                if winning_indices.contains(&idx) {
                    Some(r)
                } else {
                    None
                }
            })
            .collect()
    }

    /// Identifies all capture groups containing multiple derivative clones, returning clusters
    /// paired with the designated master original and all duplicate clones.
    pub fn find_duplicate_clusters(&self, records: Vec<PhotoRecord>) -> Vec<DuplicateCluster> {
        Self::find_duplicate_clusters_in_memory(records)
    }

    pub fn find_duplicate_clusters_in_memory(records: Vec<PhotoRecord>) -> Vec<DuplicateCluster> {
        if records.len() <= 1 {
            return Vec::new();
        }

        use std::collections::HashMap;
        let mut groups: HashMap<String, Vec<usize>> = HashMap::new();
        for (idx, r) in records.iter().enumerate() {
            let p = Path::new(&r.file_path);
            let stem = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            let norm = normalize_stem(&stem);
            groups.entry(norm).or_default().push(idx);
        }

        let mut clusters: Vec<DuplicateCluster> = Vec::new();
        for (_key, group_indices) in groups {
            if group_indices.len() <= 1 {
                continue;
            }

            let mut partitioned: Vec<Vec<usize>> = Vec::new();
            for idx in group_indices {
                let item = &records[idx];
                let mut matched = false;
                for cluster in &mut partitioned {
                    if cluster.iter().any(|&existing_idx| {
                        are_same_capture_records(&records[existing_idx], item)
                    }) {
                        cluster.push(idx);
                        matched = true;
                        break;
                    }
                }
                if !matched {
                    partitioned.push(vec![idx]);
                }
            }

            for mut cluster in partitioned {
                if cluster.len() > 1 {
                    cluster.sort_by_key(|&idx| score_candidate_record(&records[idx]));
                    let original = records[cluster[0]].clone();
                    let duplicates = cluster[1..].iter().map(|&i| records[i].clone()).collect();
                    clusters.push(DuplicateCluster {
                        original,
                        duplicates,
                    });
                }
            }
        }

        clusters.sort_by(|a, b| a.original.file_path.cmp(&b.original.file_path));
        clusters
    }

    pub fn update_photo_metadata(
        &self,
        file_path: &str,
        title: Option<&str>,
        description: Option<&str>,
        creator: Option<&str>,
        copyright: Option<&str>,
        keywords: Option<&str>,
    ) -> Result<bool> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let now = current_timestamp();
        let updated = conn.execute(
            "UPDATE photos SET title = ?1, description = ?2, creator = ?3, copyright = ?4, keywords = ?5, updated_at = ?6 WHERE file_path = ?7",
            params![title, description, creator, copyright, keywords, now, file_path],
        )?;
        Ok(updated > 0)
    }

    pub fn update_rating_status(
        &self,
        file_path: &str,
        rating: Option<i32>,
        status: &str,
    ) -> Result<bool> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let now = current_timestamp();
        let updated = conn.execute(
            "UPDATE photos SET rating = ?1, status = ?2, updated_at = ?3 WHERE file_path = ?4",
            params![rating, status, now, file_path],
        )?;
        Ok(updated > 0)
    }

    /// Updates rating and/or status for multiple photos in a single fast SQLite transaction.
    pub fn update_rating_status_batch(
        &self,
        file_paths: &[String],
        rating: Option<i32>,
        update_rating: bool,
        status: Option<&str>,
    ) -> Result<u32> {
        let mut conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let tx = conn.transaction()?;
        let now = current_timestamp();
        let mut count = 0u32;
        {
            if update_rating {
                if let Some(st) = status {
                    let mut stmt = tx.prepare_cached(
                        "UPDATE photos SET rating = ?1, status = ?2, updated_at = ?3 WHERE file_path = ?4",
                    )?;
                    for p in file_paths {
                        count += stmt.execute(params![rating, st, now, p])? as u32;
                    }
                } else {
                    let mut stmt = tx.prepare_cached(
                        "UPDATE photos SET rating = ?1, updated_at = ?2 WHERE file_path = ?3",
                    )?;
                    for p in file_paths {
                        count += stmt.execute(params![rating, now, p])? as u32;
                    }
                }
            } else if let Some(st) = status {
                let mut stmt = tx.prepare_cached(
                    "UPDATE photos SET status = ?1, updated_at = ?2 WHERE file_path = ?3",
                )?;
                for p in file_paths {
                    count += stmt.execute(params![st, now, p])? as u32;
                }
            }
        }
        tx.commit()?;
        Ok(count)
    }

    pub fn delete_photo(&self, file_path: &str) -> Result<bool> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let deleted = conn.execute("DELETE FROM photos WHERE file_path = ?1", params![file_path])?;
        Ok(deleted > 0)
    }

    pub fn delete_photos(&self, file_paths: &[String]) -> Result<usize> {
        let mut conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let tx = conn.transaction()?;
        let mut count = 0;
        {
            let mut stmt = tx.prepare("DELETE FROM photos WHERE file_path = ?1")?;
            for path in file_paths {
                count += stmt.execute(params![path])?;
            }
        }
        tx.commit()?;
        Ok(count)
    }

    /// Updates the file path, file name, and file size of a photo record after DNG conversion.
    /// If the destination DNG path already exists in the catalog database, reconciles and merges
    /// metadata, star ratings, and picks, deleting the obsolete source record to prevent UNIQUE constraint failures.
    pub fn update_photo_path(
        &self,
        old_file_path: &str,
        new_file_path: &str,
        new_file_size: i64,
    ) -> Result<bool> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let now = current_timestamp();
        let new_name = Path::new(new_file_path)
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();

        // Check if new_file_path is already indexed in the catalog
        let existing_dng: Option<(i64, Option<i32>, String, Option<String>, Option<String>, Option<String>, Option<String>, Option<String>)> = conn.query_row(
            "SELECT id, rating, status, title, description, creator, copyright, keywords FROM photos WHERE file_path = ?1",
            params![new_file_path],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?, row.get(5)?, row.get(6)?, row.get(7)?)),
        ).optional()?;

        if let Some((dng_id, dng_rating, dng_status, dng_title, dng_desc, dng_creator, dng_copy, dng_kw)) = existing_dng {
            let old_record: Option<(Option<i32>, String, Option<String>, Option<String>, Option<String>, Option<String>, Option<String>)> = conn.query_row(
                "SELECT rating, status, title, description, creator, copyright, keywords FROM photos WHERE file_path = ?1",
                params![old_file_path],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?, row.get(5)?, row.get(6)?)),
            ).optional()?;

            if let Some((old_rating, old_status, old_title, old_desc, old_creator, old_copy, old_kw)) = old_record {
                let merged_rating = match (old_rating, dng_rating) {
                    (Some(r1), Some(_)) if r1 > 0 => Some(r1),
                    (Some(_), Some(r2)) if r2 > 0 => Some(r2),
                    (Some(r1), None) => Some(r1),
                    (None, Some(r2)) => Some(r2),
                    _ => dng_rating,
                };
                let merged_status = if old_status != "None" && !old_status.is_empty() {
                    old_status
                } else {
                    dng_status
                };
                let merged_title = old_title.or(dng_title);
                let merged_desc = old_desc.or(dng_desc);
                let merged_creator = old_creator.or(dng_creator);
                let merged_copy = old_copy.or(dng_copy);
                let merged_kw = match (old_kw, dng_kw) {
                    (Some(k1), Some(k2)) if !k1.is_empty() && !k2.is_empty() => {
                        let mut set: std::collections::BTreeSet<String> = k1.split(',').map(|s| s.trim().to_string()).collect();
                        for item in k2.split(',') {
                            set.insert(item.trim().to_string());
                        }
                        let joined: Vec<String> = set.into_iter().filter(|s| !s.is_empty()).collect();
                        Some(joined.join(", "))
                    }
                    (Some(k1), _) if !k1.is_empty() => Some(k1),
                    (_, Some(k2)) => Some(k2),
                    _ => None,
                };

                conn.execute(
                    "UPDATE photos SET file_size = ?1, rating = ?2, status = ?3, title = ?4, description = ?5, creator = ?6, copyright = ?7, keywords = ?8, updated_at = ?9 WHERE id = ?10",
                    params![new_file_size, merged_rating, merged_status, merged_title, merged_desc, merged_creator, merged_copy, merged_kw, now, dng_id],
                )?;

                let _ = conn.execute("DELETE FROM photos WHERE file_path = ?1", params![old_file_path]);
                return Ok(true);
            }
        }

        let rows = conn.execute(
            "UPDATE photos SET file_path = ?1, file_name = ?2, file_size = ?3, updated_at = ?4 WHERE file_path = ?5",
            params![new_file_path, new_name, new_file_size, now, old_file_path],
        )?;
        Ok(rows > 0)
    }

    /// Inserts a new catalog record for a converted DNG photo based on its source RAW record,
    /// leaving the source RAW record untouched in the catalog (used when delete_original is false).
    pub fn insert_dng_photo_from_source(
        &self,
        source_file_path: &str,
        dng_file_path: &str,
        dng_file_size: i64,
    ) -> Result<bool> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let now = current_timestamp();
        let dng_name = Path::new(dng_file_path)
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();

        let existing_dng: Option<i64> = conn
            .query_row(
                "SELECT id FROM photos WHERE file_path = ?1",
                params![dng_file_path],
                |row| row.get(0),
            )
            .optional()?;

        if let Some(id) = existing_dng {
            conn.execute(
                "UPDATE photos SET file_size = ?1, updated_at = ?2 WHERE id = ?3",
                params![dng_file_size, now, id],
            )?;
            return Ok(true);
        }

        let source_record: Option<PhotoRecord> = {
            let mut stmt = conn.prepare(
                "SELECT id, file_path, file_name, file_size, modified_time,
                        camera_make, camera_model, lens_model, iso, aperture, shutter_speed, focal_length,
                        taken_time, latitude, longitude, title, description, creator, copyright, keywords, rating, status,
                        has_xmp, has_takeout, created_at, updated_at
                 FROM photos WHERE file_path = ?1",
            )?;
            let mut rows = stmt.query(params![source_file_path])?;
            if let Some(row) = rows.next()? {
                Some(PhotoRecord {
                    id: row.get(0)?,
                    file_path: row.get(1)?,
                    file_name: row.get(2)?,
                    file_size: row.get(3)?,
                    modified_time: row.get(4)?,
                    camera_make: row.get(5)?,
                    camera_model: row.get(6)?,
                    lens_model: row.get(7)?,
                    iso: row.get(8)?,
                    aperture: row.get(9)?,
                    shutter_speed: row.get(10)?,
                    focal_length: row.get(11)?,
                    taken_time: row.get(12)?,
                    latitude: row.get(13)?,
                    longitude: row.get(14)?,
                    title: row.get(15)?,
                    description: row.get(16)?,
                    creator: row.get(17)?,
                    copyright: row.get(18)?,
                    keywords: row.get(19)?,
                    rating: row.get(20)?,
                    status: row.get(21)?,
                    has_xmp: row.get::<_, i32>(22)? != 0,
                    has_takeout: row.get::<_, i32>(23)? != 0,
                    created_at: row.get(24)?,
                    updated_at: row.get(25)?,
                })
            } else {
                None
            }
        };

        if let Some(src) = source_record {
            conn.execute(
                "INSERT INTO photos (
                    file_path, file_name, file_size, modified_time,
                    camera_make, camera_model, lens_model, iso, aperture, shutter_speed, focal_length,
                    taken_time, latitude, longitude, title, description, creator, copyright, keywords, rating, status,
                    has_xmp, has_takeout, created_at, updated_at
                ) VALUES (
                    ?1, ?2, ?3, ?4,
                    ?5, ?6, ?7, ?8, ?9, ?10, ?11,
                    ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21,
                    1, ?22, ?23, ?24
                )",
                params![
                    dng_file_path, dng_name, dng_file_size, src.modified_time,
                    src.camera_make, src.camera_model, src.lens_model, src.iso, src.aperture, src.shutter_speed, src.focal_length,
                    src.taken_time, src.latitude, src.longitude, src.title, src.description, src.creator, src.copyright, src.keywords, src.rating, src.status,
                    if src.has_takeout { 1 } else { 0 }, now, now
                ],
            )?;
            Ok(true)
        } else {
            Ok(false)
        }
    }

    /// Batch converts selected catalog photos into Archival DNG containers.
    /// Filters out already-DNG and non-RAW files automatically.
    /// Updates the SQLite catalog records in-place, preserving star ratings, flags, and XMP edits.
    pub fn batch_convert_catalog_to_dng<P: AsRef<Path>>(
        catalog_folder: P,
        photo_paths: &[String],
        delete_original: bool,
        progress: Option<&(dyn Fn(u32, u32, &str) + Sync)>,
    ) -> std::result::Result<DngBatchReport, String> {
        let catalog_path = Self::resolve_catalog_path(catalog_folder.as_ref(), false);
        let db = Self::open(&catalog_path).map_err(|e| e.to_string())?;

        let mut candidates: Vec<PathBuf> = Vec::new();
        let mut skipped_count = 0u32;
        for path_str in photo_paths {
            let p = Path::new(path_str);
            let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
            if ext == "dng" || !is_raw_format(p) {
                skipped_count += 1;
            } else {
                candidates.push(p.to_path_buf());
            }
        }

        let total_candidates = candidates.len() as u32;
        let mut converted_count = 0u32;
        let mut reconciled_existing_count = 0u32;
        let mut failed_count = 0u32;
        let mut total_source_bytes = 0u64;
        let mut total_dng_bytes = 0u64;
        let mut space_reclaimed_bytes = 0u64;
        let mut reports: Vec<crate::dng::DngConvertReport> = Vec::new();
        let mut error_messages: Vec<String> = Vec::new();

        for (idx, src_path) in candidates.iter().enumerate() {
            let file_name = src_path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            if let Some(cb) = progress {
                cb(idx as u32, total_candidates, &file_name);
            }

            if !src_path.exists() {
                failed_count += 1;
                error_messages.push(format!("Source RAW file not found: {}", src_path.display()));
                continue;
            }

            let dng_opts = crate::dng::DngConvertOptions {
                output_path: None, // allows smart collision verification & disambiguation
                delete_original,
                verify: true,
                quiet: true,
            };

            match crate::dng::convert_raw_to_dng(src_path, &dng_opts) {
                Ok(rep) => {
                    let src_str = src_path.to_string_lossy().to_string();
                    let dng_str = rep.dng_path.to_string_lossy().to_string();
                    if delete_original {
                        if let Err(e) = db.update_photo_path(&src_str, &dng_str, rep.dng_size_bytes as i64) {
                            error_messages.push(format!("Failed to update database for {}: {}", dng_str, e));
                        }
                    } else {
                        if let Err(e) = db.insert_dng_photo_from_source(&src_str, &dng_str, rep.dng_size_bytes as i64) {
                            error_messages.push(format!("Failed to insert DNG record in database for {}: {}", dng_str, e));
                        }
                    }
                    if rep.already_existed {
                        reconciled_existing_count += 1;
                    }
                    if rep.deleted_original {
                        if rep.already_existed {
                            // Entire duplicate original RAW was deleted with zero new bytes written to disk
                            space_reclaimed_bytes += rep.source_size_bytes;
                        } else if rep.source_size_bytes > rep.dng_size_bytes {
                            // A newly transcoded DNG was written to disk; net space reclaimed is the size difference
                            space_reclaimed_bytes += rep.source_size_bytes - rep.dng_size_bytes;
                        }
                    }
                    converted_count += 1;
                    total_source_bytes += rep.source_size_bytes;
                    total_dng_bytes += rep.dng_size_bytes;
                    reports.push(rep);
                }
                Err(e) => {
                    failed_count += 1;
                    error_messages.push(format!("Failed to convert {}: {}", src_path.display(), e));
                }
            }
        }

        if let Some(cb) = progress {
            cb(total_candidates, total_candidates, "Batch conversion complete");
        }

        Ok(DngBatchReport {
            total_requested: photo_paths.len() as u32,
            converted_count,
            reconciled_existing_count,
            skipped_count,
            failed_count,
            total_source_bytes,
            total_dng_bytes,
            space_reclaimed_bytes,
            reports,
            error_messages,
        })
    }

    /// Exports a selection of photos to an isolated portable project package.
    /// Copies/moves RAW images, XMP sidecars, and Takeout JSON files, and builds a dedicated .firstproof/catalog.db.
    pub fn export_portable_package<P: AsRef<Path>>(
        &self,
        source_photo_paths: &[String],
        destination_folder: P,
        move_files: bool,
    ) -> std::result::Result<ExportPackageStats, String> {
        let dest_folder = destination_folder.as_ref();
        fs::create_dir_all(dest_folder).map_err(|e| e.to_string())?;

        let dest_catalog_path = Self::resolve_catalog_path(dest_folder, true);
        let dest_db = Self::open(&dest_catalog_path).map_err(|e| e.to_string())?;

        let mut exported_count = 0u32;
        let mut error_count = 0u32;
        let mut error_messages = Vec::new();

        for src_path_str in source_photo_paths {
            let src_path = Path::new(src_path_str);
            if !src_path.exists() {
                error_count += 1;
                error_messages.push(format!("Source file not found: {}", src_path_str));
                continue;
            }

            let file_name = match src_path.file_name() {
                Some(n) => n,
                None => {
                    error_count += 1;
                    error_messages.push(format!("Invalid file name for: {}", src_path_str));
                    continue;
                }
            };

            let dest_file_path = dest_folder.join(file_name);

            // 1. Transfer master image file
            if let Err(e) = transfer_file(src_path, &dest_file_path, move_files) {
                error_count += 1;
                error_messages.push(format!("Failed to transfer {}: {}", src_path_str, e));
                continue;
            }

            // 2. Transfer accompanying sidecars (XMP and Takeout)
            let sidecar_candidates = [
                // standard stem.xmp
                (src_path.with_extension("xmp"), dest_folder.join(format!("{}.xmp", src_path.file_stem().unwrap_or_default().to_string_lossy()))),
                // Lightroom filename.ext.xmp
                (PathBuf::from(format!("{}.xmp", src_path_str)), dest_folder.join(format!("{}.xmp", file_name.to_string_lossy()))),
            ];

            for (src_sidecar, dst_sidecar) in sidecar_candidates {
                if src_sidecar.exists() && src_sidecar != src_path {
                    let _ = transfer_file(&src_sidecar, &dst_sidecar, move_files);
                }
            }

            // Google Takeout sidecar
            if let Some(src_json) = crate::takeout::match_takeout_json(src_path) {
                if let Some(json_name) = src_json.file_name() {
                    let dst_json = dest_folder.join(json_name);
                    let _ = transfer_file(&src_json, &dst_json, move_files);
                }
            }

            // 3. Populate metadata in destination catalog
            if let Ok(Some(mut record)) = self.get_photo(src_path_str) {
                record.file_path = dest_file_path.to_string_lossy().to_string();
                record.file_name = file_name.to_string_lossy().to_string();
                record.updated_at = current_timestamp();
                let _ = dest_db.upsert_photo(&record);
            } else {
                // If not in current DB, index the new file directly
                let _ = dest_db.index_folder(dest_folder);
            }

            // 4. Remove from source DB if move_files requested
            if move_files {
                let _ = self.delete_photo(src_path_str);
            }

            exported_count += 1;
        }

        Ok(ExportPackageStats {
            total_requested: source_photo_paths.len() as u32,
            exported_count,
            error_count,
            destination_catalog_path: dest_catalog_path.to_string_lossy().to_string(),
            error_messages,
        })
    }

    /// Imports photos from source paths (or folders) into a target library folder.
    /// Implements deterministic deduplication (RAW over JPEG, active edits win, DNG preference),
    /// sidecar consolidation into a single First Proof XMP, and bit-level checksum verification before deletion.
    pub fn import_to_library<P: AsRef<Path>>(
        &self,
        source_paths_or_folders: &[String],
        destination_folder: P,
        options: &ImportOptions,
        progress: Option<&(dyn Fn(u32, u32, &str) + Sync)>,
    ) -> std::result::Result<ImportReport, String> {
        let base_dest = destination_folder.as_ref();
        let dest_folder = if let Some(sub) = &options.subfolder_name {
            let trimmed = sub.trim();
            if !trimmed.is_empty() {
                base_dest.join(trimmed)
            } else {
                base_dest.to_path_buf()
            }
        } else {
            base_dest.to_path_buf()
        };
        fs::create_dir_all(&dest_folder).map_err(|e| e.to_string())?;

        let dest_catalog_path = Self::resolve_catalog_path(base_dest, false);
        let dest_db = Self::open(&dest_catalog_path).map_err(|e| e.to_string())?;

        // Preload destination library photos for library-wide duplicate detection
        let dest_existing_photos = dest_db.get_all_photos().unwrap_or_default();
        use std::collections::{HashMap, HashSet};
        let mut dest_by_name_and_size: HashSet<(String, i64)> = HashSet::new();
        let mut dest_by_stem: HashMap<String, Vec<PhotoRecord>> = HashMap::new();
        for r in dest_existing_photos {
            dest_by_name_and_size.insert((r.file_name.to_lowercase(), r.file_size));
            let stem = Path::new(&r.file_path).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            let norm = normalize_stem(&stem);
            dest_by_stem.entry(norm).or_default().push(r);
        }

        // 1. Gather all candidate images
        let mut candidates: Vec<PathBuf> = Vec::new();
        for src_str in source_paths_or_folders {
            let p = Path::new(src_str);
            if p.is_dir() {
                for entry in WalkDir::new(p)
                    .follow_links(false)
                    .into_iter()
                    .filter_map(|e| e.ok())
                {
                    let path = entry.path();
                    if path.is_file() && is_supported_image(path) {
                        candidates.push(path.to_path_buf());
                    }
                }
            } else if p.is_file() && is_supported_image(p) {
                candidates.push(p.to_path_buf());
            }
        }

        let total_found = candidates.len() as u32;
        if let Some(cb) = progress {
            cb(0, total_found, &format!("Found {} files. Resolving masters...", total_found));
        }
        let mut imported_count = 0u32;
        let mut skipped_duplicates = 0u32;
        let mut raw_over_jpeg_suppressed = 0u32;
        let mut duplicate_clones_suppressed = 0u32;
        let mut consolidated_sidecars = 0u32;
        let mut dng_converted_count = 0u32;
        let mut error_count = 0u32;
        let mut error_messages = Vec::new();

        // 2. Group candidates by normalized stem and cluster into distinct captures
        use std::collections::BTreeMap;
        let mut stem_groups: BTreeMap<String, Vec<PathBuf>> = BTreeMap::new();
        for c in candidates {
            let stem = c.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            let norm = normalize_stem(&stem);
            stem_groups.entry(norm).or_default().push(c);
        }

        let mut capture_groups: Vec<Vec<PathBuf>> = Vec::new();
        for (_stem, group) in stem_groups {
            let mut partitioned: Vec<Vec<PathBuf>> = Vec::new();
            for item in group {
                let mut matched = false;
                for cluster in &mut partitioned {
                    if cluster.iter().any(|existing| are_same_capture(existing, &item)) {
                        cluster.push(item.clone());
                        matched = true;
                        break;
                    }
                }
                if !matched {
                    partitioned.push(vec![item]);
                }
            }
            capture_groups.extend(partitioned);
        }

        // 3. Deduplicate within capture groups according to precedence hierarchy
        let mut winning_candidates: Vec<(PathBuf, Vec<PathBuf>)> = Vec::new();
        for group in capture_groups {
            if group.len() == 1 {
                winning_candidates.push((group[0].clone(), Vec::new()));
                continue;
            }

            if options.deduplicate_raw_over_jpeg {
                let mut sorted_group = group.clone();
                sorted_group.sort_by_key(|p| score_candidate(p));
                let winner = sorted_group[0].clone();
                let siblings: Vec<PathBuf> = sorted_group.into_iter().skip(1).collect();

                for sib in &siblings {
                    if !is_raw_format(sib) && is_raw_format(&winner) {
                        raw_over_jpeg_suppressed += 1;
                    } else {
                        duplicate_clones_suppressed += 1;
                    }
                }
                winning_candidates.push((winner, siblings));
            } else {
                // All Copies: preserve every file in the capture cluster as an individual import candidate
                for item in group {
                    winning_candidates.push((item, Vec::new()));
                }
            }
        }

        // 4. Plan each winning candidate sequentially (duplicate suppression & collision-free target paths)
        struct PlannedImportItem {
            src_path: PathBuf,
            siblings: Vec<PathBuf>,
            src_size: i64,
            is_convertible_raw: bool,
            target_dest_path: PathBuf,
            existing_record: Option<PhotoRecord>,
        }

        let mut reserved_dest_paths: HashSet<PathBuf> = HashSet::new();
        let mut planned_items: Vec<PlannedImportItem> = Vec::with_capacity(winning_candidates.len());

        for (src_path, siblings) in winning_candidates {
            let file_name_str = src_path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            let file_name = match src_path.file_name() {
                Some(n) => n,
                None => {
                    error_count += 1;
                    error_messages.push(format!("Invalid file name: {}", src_path.display()));
                    continue;
                }
            };

            let src_path_str = src_path.to_string_lossy().to_string();
            let src_file_name_lower = file_name_str.to_lowercase();
            let src_stem = src_path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            let src_stem_norm = normalize_stem(&src_stem);
            let src_size = fs::metadata(&src_path).map(|m| m.len() as i64).unwrap_or(0);
            let dest_file_path = dest_folder.join(file_name);

            // Check duplicate suppression across entire destination library
            if options.skip_duplicates {
                let mut is_dup = false;
                // 1. Direct match in destination folder
                if dest_file_path.exists() {
                    if let Ok(dst_meta) = fs::metadata(&dest_file_path) {
                        let dst_size = dst_meta.len() as i64;
                        if destination_outranks_source(&dest_file_path, dst_size, &src_path, src_size, &src_stem_norm) {
                            is_dup = true;
                        }
                    }
                }

                // 2. Exact filename + size match anywhere in destination library
                if !is_dup && dest_by_name_and_size.contains(&(src_file_name_lower.clone(), src_size)) && src_size > 0 {
                    is_dup = true;
                }

                // 3. Capture match in destination library across all folders
                if !is_dup {
                    if let Some(existing_records) = dest_by_stem.get(&src_stem_norm) {
                        let src_record = self.get_photo(&src_path_str).ok().flatten();
                        is_dup = existing_records.iter().any(|dest_r| {
                            let dest_p = Path::new(&dest_r.file_path);
                            let is_same_capture = if dest_r.file_size == src_size && src_size > 0 {
                                true
                            } else if let (Some(t_dest), Some(t_src)) = (dest_r.taken_time, src_record.as_ref().and_then(|r| r.taken_time)) {
                                (t_dest - t_src).abs() <= 5
                            } else {
                                are_same_capture(dest_p, &src_path)
                            };

                            if is_same_capture {
                                destination_outranks_source(dest_p, dest_r.file_size, &src_path, src_size, &src_stem_norm)
                            } else {
                                false
                            }
                        });
                    }
                }

                if is_dup {
                    skipped_duplicates += 1;
                    continue;
                }
            }

            let is_convertible_raw = options.convert_to_dng
                && is_raw_format(&src_path)
                && src_path.extension().and_then(|e| e.to_str()).map(|s| s.to_lowercase()) != Some("dng".to_string());

            let candidate_name = if is_convertible_raw {
                format!("{}.dng", src_stem)
            } else {
                file_name_str.clone()
            };
            let mut target_dest_path = dest_folder.join(&candidate_name);
            if target_dest_path.exists() || reserved_dest_paths.contains(&target_dest_path) {
                let mut resolved = resolve_unique_destination_path(&dest_folder, std::ffi::OsStr::new(&candidate_name));
                while reserved_dest_paths.contains(&resolved) {
                    let stem = Path::new(&candidate_name).file_stem().and_then(|s| s.to_str()).unwrap_or("photo");
                    let ext = Path::new(&candidate_name).extension().and_then(|e| e.to_str()).unwrap_or("");
                    let mut counter = 1u32;
                    loop {
                        let next_name = if ext.is_empty() {
                            format!("{}_{}", stem, counter)
                        } else {
                            format!("{}_{}.{}", stem, counter, ext)
                        };
                        let next_path = dest_folder.join(next_name);
                        if !next_path.exists() && !reserved_dest_paths.contains(&next_path) {
                            resolved = next_path;
                            break;
                        }
                        counter += 1;
                    }
                }
                target_dest_path = resolved;
            }
            reserved_dest_paths.insert(target_dest_path.clone());

            let existing_record = self.get_photo(&src_path_str).ok().flatten();

            planned_items.push(PlannedImportItem {
                src_path,
                siblings,
                src_size,
                is_convertible_raw,
                target_dest_path,
                existing_record,
            });
        }

        // 5. Execute I/O + DNG transcoding in parallel across workers
        use rayon::prelude::*;
        use std::sync::atomic::{AtomicU32, Ordering};

        struct ImportWorkerOutcome {
            src_path_str: String,
            record: Option<PhotoRecord>,
            dng_converted: bool,
            consolidated_sidecar: bool,
            errors: Vec<String>,
            failed: bool,
        }

        let total_planned = planned_items.len() as u32;
        let progress_counter = AtomicU32::new(0);

        let outcomes: Vec<ImportWorkerOutcome> = planned_items
            .into_par_iter()
            .map(|item| {
                let src_path = item.src_path;
                let siblings = item.siblings;
                let src_path_str = src_path.to_string_lossy().to_string();
                let file_name_str = src_path
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_default();

                let curr = progress_counter.fetch_add(1, Ordering::Relaxed) + 1;
                if let Some(cb) = progress {
                    cb(curr, total_planned, &file_name_str);
                }

                let mut worker_errors = Vec::new();
                let mut consolidated_sidecar = false;
                let mut dng_converted = false;

                // Read source sidecars before transferring master negative (in case convert_to_dng removes src_path)
                let pre_matched_takeout_json = takeout::match_takeout_json(&src_path);
                let pre_read_consolidated_xmp = if options.consolidate_sidecars {
                    let mut xmp_data = xmp::io::read_xmp_file(&src_path).ok();
                    if xmp_data.is_none() {
                        for sib in &siblings {
                            if let Ok(data) = xmp::io::read_xmp_file(sib) {
                                xmp_data = Some(data);
                                break;
                            }
                        }
                    }
                    if let Some(ref json_path) = pre_matched_takeout_json {
                        if let Ok(takeout_meta) = takeout::parse_takeout_json(json_path) {
                            let mut data = xmp_data.unwrap_or_default();
                            if data.title.is_none() && !takeout_meta.title.is_empty() {
                                data.title = Some(takeout_meta.title);
                            }
                            if data.description.is_none() && takeout_meta.description.is_some() {
                                data.description = takeout_meta.description;
                            }
                            if data.latitude.is_none() && takeout_meta.latitude.is_some() {
                                data.latitude = takeout_meta.latitude;
                            }
                            if data.longitude.is_none() && takeout_meta.longitude.is_some() {
                                data.longitude = takeout_meta.longitude;
                            }
                            xmp_data = Some(data);
                        }
                    }
                    xmp_data
                } else {
                    None
                };

                // Transfer master negative FIRST before writing destination sidecars or deleting source sidecars/siblings
                let (actual_dest_path, actual_dest_size, pre_extracted_meta) = if item.is_convertible_raw {
                    let dng_opts = crate::dng::DngConvertOptions {
                        output_path: Some(item.target_dest_path.clone()),
                        delete_original: options.move_files,
                        verify: true,
                        quiet: true,
                    };

                    match crate::dng::convert_raw_to_dng_with_metadata(&src_path, &dng_opts) {
                        Ok((rep, meta)) => {
                            dng_converted = true;
                            (rep.dng_path, rep.dng_size_bytes as i64, meta)
                        }
                        Err(e) => {
                            worker_errors.push(format!("Failed to convert {} to Archival DNG: {}", src_path.display(), e));
                            return ImportWorkerOutcome {
                                src_path_str,
                                record: None,
                                dng_converted: false,
                                consolidated_sidecar: false,
                                errors: worker_errors,
                                failed: true,
                            };
                        }
                    }
                } else {
                    if options.move_files {
                        if let Err(e) = fs::copy(&src_path, &item.target_dest_path) {
                            worker_errors.push(format!("Failed to copy {}: {}", src_path.display(), e));
                            return ImportWorkerOutcome {
                                src_path_str,
                                record: None,
                                dng_converted: false,
                                consolidated_sidecar: false,
                                errors: worker_errors,
                                failed: true,
                            };
                        }

                        // Bit-level cryptographic verification before source deletion
                        match crate::checksum::verify_files_identical(&src_path, &item.target_dest_path) {
                            Ok(true) => {
                                if let Err(e) = fs::remove_file(&src_path) {
                                    worker_errors.push(format!("Failed to remove source negative {}: {}", src_path.display(), e));
                                }
                            }
                            Ok(false) => {
                                worker_errors.push(format!("Cryptographic checksum verification failed for {}: source negative preserved", src_path.display()));
                                return ImportWorkerOutcome {
                                    src_path_str,
                                    record: None,
                                    dng_converted: false,
                                    consolidated_sidecar: false,
                                    errors: worker_errors,
                                    failed: true,
                                };
                            }
                            Err(e) => {
                                worker_errors.push(format!("Verification I/O error for {}: {}. Source negative preserved", src_path.display(), e));
                                return ImportWorkerOutcome {
                                    src_path_str,
                                    record: None,
                                    dng_converted: false,
                                    consolidated_sidecar: false,
                                    errors: worker_errors,
                                    failed: true,
                                };
                            }
                        }
                    } else if let Err(e) = fs::copy(&src_path, &item.target_dest_path) {
                        worker_errors.push(format!("Failed to copy {}: {}", src_path.display(), e));
                        return ImportWorkerOutcome {
                            src_path_str,
                            record: None,
                            dng_converted: false,
                            consolidated_sidecar: false,
                            errors: worker_errors,
                            failed: true,
                        };
                    }
                    (item.target_dest_path, item.src_size, None)
                };

                // Consolidate or transfer sidecars AFTER master file transfer succeeded
                if options.consolidate_sidecars {
                    if let Some(data) = pre_read_consolidated_xmp {
                        let dst_xmp = actual_dest_path.with_extension("xmp");
                        let xml_str = xmp::generate_xmp(&data);
                        if let Err(e) = fs::write(&dst_xmp, xml_str) {
                            worker_errors.push(format!("Failed to write consolidated XMP for {}: {}", src_path.display(), e));
                        } else {
                            consolidated_sidecar = true;
                        }
                    }

                    // If moving, clean up disparate source sidecars and suppressed siblings now that master transfer succeeded
                    if options.move_files {
                        let sidecars = [
                            src_path.with_extension("xmp"),
                            PathBuf::from(format!("{}.xmp", src_path_str)),
                        ];
                        for s in &sidecars {
                            if s.exists() && s != &src_path {
                                let _ = fs::remove_file(s);
                            }
                        }
                        if let Some(ref json_path) = pre_matched_takeout_json {
                            let _ = fs::remove_file(json_path);
                        }
                        for sib in &siblings {
                            let _ = fs::remove_file(sib);
                            let sib_str = sib.to_string_lossy().to_string();
                            let sib_sidecars = [
                                sib.with_extension("xmp"),
                                PathBuf::from(format!("{}.xmp", sib_str)),
                            ];
                            for s in &sib_sidecars {
                                if s.exists() && s != sib {
                                    let _ = fs::remove_file(s);
                                }
                            }
                            if let Some(json_path) = takeout::match_takeout_json(sib) {
                                let _ = fs::remove_file(json_path);
                            }
                        }
                    }
                } else {
                    let dst_xmp = actual_dest_path.with_extension("xmp");
                    let dst_full_xmp = PathBuf::from(format!("{}.xmp", actual_dest_path.to_string_lossy()));
                    let sidecar_candidates = [
                        (src_path.with_extension("xmp"), dst_xmp),
                        (PathBuf::from(format!("{}.xmp", src_path_str)), dst_full_xmp),
                    ];
                    for (src_s, dst_s) in sidecar_candidates {
                        if src_s.exists() && src_s != src_path {
                            let _ = fs::copy(&src_s, &dst_s);
                            if options.move_files {
                                let _ = fs::remove_file(&src_s);
                            }
                        }
                    }
                    if let Some(src_json) = pre_matched_takeout_json {
                        if let Some(jname) = src_json.file_name() {
                            let dst_json = dest_folder.join(jname);
                            let _ = fs::copy(&src_json, &dst_json);
                            if options.move_files {
                                let _ = fs::remove_file(&src_json);
                            }
                        }
                    }
                }

                let record = if let Some(mut rec) = item.existing_record {
                    rec.file_path = actual_dest_path.to_string_lossy().to_string();
                    rec.file_name = actual_dest_path
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or(file_name_str);
                    rec.file_size = actual_dest_size;
                    rec.updated_at = current_timestamp();
                    rec
                } else {
                    let raw_meta = pre_extracted_meta.or_else(|| raw::extract_metadata(&actual_dest_path).ok());
                    let now = current_timestamp();
                    PhotoRecord {
                        id: 0,
                        file_path: actual_dest_path.to_string_lossy().to_string(),
                        file_name: actual_dest_path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(),
                        file_size: actual_dest_size,
                        modified_time: now,
                        camera_make: raw_meta.as_ref().and_then(|m| m.camera_make.clone()),
                        camera_model: raw_meta.as_ref().and_then(|m| m.camera_model.clone()),
                        lens_model: raw_meta.as_ref().and_then(|m| m.lens_model.clone()),
                        iso: raw_meta.as_ref().and_then(|m| m.iso),
                        aperture: raw_meta.as_ref().and_then(|m| m.aperture),
                        shutter_speed: raw_meta.as_ref().and_then(|m| m.shutter_speed.clone()),
                        focal_length: raw_meta.as_ref().and_then(|m| m.focal_length),
                        taken_time: raw_meta.as_ref().and_then(|m| m.taken_time),
                        latitude: raw_meta.as_ref().and_then(|m| m.latitude),
                        longitude: raw_meta.as_ref().and_then(|m| m.longitude),
                        title: None,
                        description: raw_meta.as_ref().and_then(|m| m.description.clone()),
                        creator: raw_meta.as_ref().and_then(|m| m.creator.clone()),
                        copyright: raw_meta.as_ref().and_then(|m| m.copyright.clone()),
                        keywords: None,
                        rating: None,
                        status: "None".to_string(),
                        has_xmp: actual_dest_path.with_extension("xmp").exists(),
                        has_takeout: false,
                        created_at: now,
                        updated_at: now,
                    }
                };

                ImportWorkerOutcome {
                    src_path_str,
                    record: Some(record),
                    dng_converted,
                    consolidated_sidecar,
                    errors: worker_errors,
                    failed: false,
                }
            })
            .collect();

        let mut records_to_insert: Vec<PhotoRecord> = Vec::with_capacity(outcomes.len());
        for outcome in outcomes {
            error_messages.extend(outcome.errors);
            if outcome.failed {
                error_count += 1;
                continue;
            }
            if outcome.dng_converted {
                dng_converted_count += 1;
            }
            if outcome.consolidated_sidecar {
                consolidated_sidecars += 1;
            }
            if let Some(rec) = outcome.record {
                records_to_insert.push(rec);
            }
            if options.move_files {
                if let Ok(conn) = self.conn.lock() {
                    let _ = conn.execute("DELETE FROM photos WHERE file_path = ?1", [&outcome.src_path_str]);
                }
            }
            imported_count += 1;
        }

        // Atomic SQL transaction insert into destination catalog database
        if !records_to_insert.is_empty() {
            let mut conn = dest_db.conn.lock().unwrap_or_else(|e| e.into_inner());
            let tx = conn.transaction().map_err(|e| e.to_string())?;
            for record in &records_to_insert {
                let mut stmt = tx.prepare_cached(
                    "INSERT INTO photos (
                        file_path, file_name, file_size, modified_time,
                        camera_make, camera_model, lens_model, iso, aperture, shutter_speed, focal_length,
                        taken_time, latitude, longitude, title, description, creator, copyright, keywords, rating, status,
                        has_xmp, has_takeout, created_at, updated_at
                    ) VALUES (
                        ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24, ?25
                    ) ON CONFLICT(file_path) DO UPDATE SET
                        file_name = excluded.file_name,
                        file_size = excluded.file_size,
                        modified_time = excluded.modified_time,
                        camera_make = excluded.camera_make,
                        camera_model = excluded.camera_model,
                        lens_model = excluded.lens_model,
                        iso = excluded.iso,
                        aperture = excluded.aperture,
                        shutter_speed = excluded.shutter_speed,
                        focal_length = excluded.focal_length,
                        taken_time = excluded.taken_time,
                        latitude = excluded.latitude,
                        longitude = excluded.longitude,
                        title = excluded.title,
                        description = excluded.description,
                        creator = excluded.creator,
                        copyright = excluded.copyright,
                        keywords = excluded.keywords,
                        rating = excluded.rating,
                        status = excluded.status,
                        has_xmp = excluded.has_xmp,
                        has_takeout = excluded.has_takeout,
                        updated_at = excluded.updated_at"
                ).map_err(|e| e.to_string())?;

                stmt.execute(rusqlite::params![
                    record.file_path, record.file_name, record.file_size, record.modified_time,
                    record.camera_make, record.camera_model, record.lens_model, record.iso,
                    record.aperture, record.shutter_speed, record.focal_length, record.taken_time,
                    record.latitude, record.longitude, record.title, record.description,
                    record.creator, record.copyright, record.keywords, record.rating, record.status,
                    record.has_xmp as i32, record.has_takeout as i32, record.created_at, record.updated_at
                ]).map_err(|e| e.to_string())?;
            }
            tx.commit().map_err(|e| e.to_string())?;
            let _ = conn.execute_batch("PRAGMA wal_checkpoint(PASSIVE);");
        } else if imported_count > 0 {
            let _ = dest_db.index_folder(&dest_folder);
        }

        Ok(ImportReport {
            total_found,
            imported_count,
            skipped_duplicates,
            raw_over_jpeg_suppressed,
            duplicate_clones_suppressed,
            consolidated_sidecars,
            error_count,
            destination_catalog_path: dest_catalog_path.to_string_lossy().to_string(),
            error_messages,
            dng_converted_count,
        })
    }
}

fn resolve_unique_destination_path(dest_folder: &Path, file_name: &std::ffi::OsStr) -> PathBuf {
    let mut target = dest_folder.join(file_name);
    if !target.exists() {
        return target;
    }
    let p = Path::new(file_name);
    let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("photo");
    let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("");
    let mut counter = 1;
    loop {
        let new_name = if ext.is_empty() {
            format!("{}_{}", stem, counter)
        } else {
            format!("{}_{}.{}", stem, counter, ext)
        };
        target = dest_folder.join(new_name);
        if !target.exists() {
            return target;
        }
        counter += 1;
    }
}

/// Returns true if the destination photo already in the library has equal or higher precedence than the source photo.
/// If the library only has a derivative and the source photo is a true original negative, returns false (allowing original to be imported).
fn destination_outranks_source(
    dest_path: &Path,
    _dest_size: i64,
    src_path: &Path,
    _src_size: i64,
    normalized_stem: &str,
) -> bool {
    let dest_ext = dest_path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let src_ext = src_path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();

    let dest_is_raw = is_raw_format(dest_path);
    let src_is_raw = is_raw_format(src_path);

    // Format tiers: 0 = Camera RAW, 1 = Archival DNG, 2 = Raster/JPEG
    let dest_format_tier = if dest_is_raw { if dest_ext == "dng" { 1 } else { 0 } } else { 2 };
    let src_format_tier = if src_is_raw { if src_ext == "dng" { 1 } else { 0 } } else { 2 };

    // 1. Format Tier Precedence:
    // If Source is a higher format tier (e.g. Camera RAW vs JPEG derivative, or Camera RAW vs DNG),
    // Destination NEVER outranks Source: the original RAW negative must be imported!
    if src_format_tier < dest_format_tier {
        return false;
    }
    // If Destination is already a higher format tier (e.g. RAW master in library, source is JPEG derivative),
    // Destination outranks Source: skip the lower-tier derivative clone.
    if dest_format_tier < src_format_tier {
        return true;
    }

    // 2. Stem Cleanliness Precedence (within the same format tier):
    // A clean un-suffixed stem (e.g. "IMG_1234") represents the original camera file,
    // while suffixed stems (e.g. "IMG_1234_edited", "IMG_1234-1") represent derivative exports.
    let dest_stem = dest_path.file_stem().map(|s| s.to_string_lossy().to_lowercase()).unwrap_or_default();
    let src_stem = src_path.file_stem().map(|s| s.to_string_lossy().to_lowercase()).unwrap_or_default();
    let dest_is_clean = dest_stem == normalized_stem;
    let src_is_clean = src_stem == normalized_stem;

    if !dest_is_clean && src_is_clean {
        // Destination only has an edited/derivative clone, source is the clean original -> import it!
        return false;
    }
    if dest_is_clean && !src_is_clean {
        // Destination already has the clean original, source is an edited clone -> skip source!
        return true;
    }

    // 3. Same format tier and same stem cleanliness:
    // Destination already has an equivalent master/derivative. Destination outranks source.
    true
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ImportOptions {
    pub move_files: bool,
    pub consolidate_sidecars: bool,
    pub deduplicate_raw_over_jpeg: bool,
    pub skip_duplicates: bool,
    pub verify_checksum: bool,
    pub subfolder_name: Option<String>,
    pub convert_to_dng: bool,
}

impl Default for ImportOptions {
    fn default() -> Self {
        Self {
            move_files: false,
            consolidate_sidecars: true,
            deduplicate_raw_over_jpeg: true,
            skip_duplicates: true,
            verify_checksum: true,
            subfolder_name: None,
            convert_to_dng: false,
        }
    }
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ImportReport {
    pub total_found: u32,
    pub imported_count: u32,
    pub skipped_duplicates: u32,
    pub raw_over_jpeg_suppressed: u32,
    pub duplicate_clones_suppressed: u32,
    pub consolidated_sidecars: u32,
    pub error_count: u32,
    pub destination_catalog_path: String,
    pub error_messages: Vec<String>,
    pub dng_converted_count: u32,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct DngBatchReport {
    pub total_requested: u32,
    pub converted_count: u32,
    pub reconciled_existing_count: u32,
    pub skipped_count: u32,
    pub failed_count: u32,
    pub total_source_bytes: u64,
    pub total_dng_bytes: u64,
    pub space_reclaimed_bytes: u64,
    pub reports: Vec<crate::dng::DngConvertReport>,
    pub error_messages: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct ExportPackageStats {
    pub total_requested: u32,
    pub exported_count: u32,
    pub error_count: u32,
    pub destination_catalog_path: String,
    pub error_messages: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct DuplicateCluster {
    pub original: PhotoRecord,
    pub duplicates: Vec<PhotoRecord>,
}

fn is_supported_image(path: &Path) -> bool {
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        let ext_lower = ext.to_lowercase();
        matches!(
            ext_lower.as_str(),
            "cr2"
                | "cr3"
                | "nef"
                | "arw"
                | "dng"
                | "orf"
                | "rw2"
                | "raf"
                | "pef"
                | "raw"
                | "jpg"
                | "jpeg"
                | "png"
                | "heic"
                | "tiff"
                | "tif"
        )
    } else {
        false
    }
}

fn is_raw_format(path: &Path) -> bool {
    firstproof_engine::is_raw_file_path(&path.to_string_lossy())
}

fn resolve_sidecar_xmp(image_path: &Path) -> Option<(PathBuf, i64)> {
    let file_path_str = image_path.to_string_lossy();
    let xmp_path1 = PathBuf::from(format!("{}.xmp", file_path_str));
    let xmp_path2 = image_path.with_extension("xmp");
    let candidate = if xmp_path1.exists() {
        Some(xmp_path1)
    } else if xmp_path2.exists() {
        Some(xmp_path2)
    } else {
        None
    }?;
    let mtime = fs::metadata(&candidate)
        .ok()
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok())
        .map(|d| (d.as_secs() as i64).max(1))
        .unwrap_or(1);
    Some((candidate, mtime))
}

fn strip_derivative_suffix(stem: &str) -> Option<String> {
    let lower = stem.to_lowercase();

    // 1. Explicit keyword suffixes
    let keyword_suffixes = [
        "-edited", "_edited", "-edit", "_edit",
        "-export", "_export", "-exported", "_exported",
        "-proof", "_proof", "-original", "_original",
        "-enhanced", "_enhanced", "-hdr", "_hdr",
        "-panorama", "_panorama", "-pano", "_pano",
    ];
    for s in &keyword_suffixes {
        if lower.ends_with(s) && lower.len() > s.len() {
            return Some(lower[..lower.len() - s.len()].to_string());
        }
    }

    // 2. Parenthesized duplicate counters: " (1)", " (2)", "(1)", etc.
    if let Some(pos) = lower.rfind('(') {
        if lower.ends_with(')') {
            let inner = &lower[pos + 1..lower.len() - 1];
            if !inner.is_empty() && inner.chars().all(|c| c.is_ascii_digit()) {
                let trimmed = lower[..pos].trim_end();
                if !trimmed.is_empty() {
                    return Some(trimmed.to_string());
                }
            }
        }
    }

    // 3. Hyphen collision counters: "-1", "-2", "-99" (Lightroom & macOS collision)
    if let Some(hyphen_idx) = lower.rfind('-') {
        let after_hyphen = &lower[hyphen_idx + 1..];
        if !after_hyphen.is_empty()
            && after_hyphen.len() <= 3
            && after_hyphen.chars().all(|c| c.is_ascii_digit())
            && hyphen_idx >= 3
        {
            return Some(lower[..hyphen_idx].to_string());
        }
    }

    // 4. Version tokens: "_v1", "_v2", "-v1", etc.
    let version_prefixes = ["_v", "-v"];
    for vp in &version_prefixes {
        if let Some(idx) = lower.rfind(vp) {
            let after = &lower[idx + vp.len()..];
            if !after.is_empty() && after.chars().all(|c| c.is_ascii_digit()) && idx >= 3 {
                return Some(lower[..idx].to_string());
            }
        }
    }

    // 5. Underscore collision counter (e.g. "IMG_1234_1" where base "IMG_1234" has at least 5 chars and contains digits)
    if let Some(under_idx) = lower.rfind('_') {
        let after = &lower[under_idx + 1..];
        let before = &lower[..under_idx];
        if !after.is_empty()
            && after.len() <= 2
            && after.chars().all(|c| c.is_ascii_digit())
            && before.len() >= 5
            && before.chars().any(|c| c.is_ascii_digit())
        {
            return Some(before.to_string());
        }
    }

    None
}

pub fn normalize_stem(stem: &str) -> String {
    let mut current = stem.trim().to_lowercase();
    for _ in 0..6 {
        if let Some(stripped) = strip_derivative_suffix(&current) {
            current = stripped;
        } else {
            break;
        }
    }
    current
}

fn score_candidate(p: &Path) -> (u8, u8, bool, usize, String) {
    let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let stem = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let norm = normalize_stem(&stem);
    let is_clean_stem = stem.to_lowercase() == norm;

    // Tier 1: Format Priority
    // 0 = Proprietary Camera RAW (.cr2, .cr3, .arw, .nef, .raf, .orf, .rw2, .pef, etc.)
    // 1 = Archival DNG
    // 2 = Raster / Other (.jpg, .jpeg, .png, .tiff, .heic)
    let format_tier = if is_raw_format(p) {
        if ext == "dng" { 1 } else { 0 }
    } else {
        2
    };

    // Tier 2: Clean un-suffixed stem vs derivative/collision
    // 0 = Clean original (e.g. "IMG_1234.CR2" or "IMG_1234.jpg")
    // 1 = Derivative / collision (e.g. "IMG_1234_edited.jpg" or "IMG_1234-1.dng")
    let stem_tier = if is_clean_stem { 0 } else { 1 };

    // Tier 3: Active custom First Proof XMP adjustments
    let has_edits = if let Ok(data) = xmp::io::read_xmp_file(p) {
        xmp::io::has_custom_adjustments(&data)
    } else {
        false
    };
    let edits_tier = !has_edits; // false (has edits) sorts before true (no edits)

    // Tier 4: Stem length (prefer shorter, less cluttered filename)
    let stem_len = stem.len();

    // Tier 5: Deterministic lexicographical path
    let path_str = p.to_string_lossy().to_string();

    (format_tier, stem_tier, edits_tier, stem_len, path_str)
}

fn are_same_capture(p1: &Path, p2: &Path) -> bool {
    let r1 = is_raw_format(p1);
    let r2 = is_raw_format(p2);

    // 1. If one is RAW and the other is non-raw, within the same import tree
    if r1 != r2 {
        return true;
    }

    // 2. Both RAW or both non-raw in the same directory
    if p1.parent() == p2.parent() {
        return true;
    }
    
    // 3. Export keywords in either path indicate derivative clone
    let p1_str = p1.to_string_lossy().to_lowercase();
    let p2_str = p2.to_string_lossy().to_lowercase();
    let export_keywords = ["export", "output", "darktable", "processed", "web", "jpeg", "jpg", "proof", "lyft"];
    let p1_is_export = export_keywords.iter().any(|k| p1_str.contains(k));
    let p2_is_export = export_keywords.iter().any(|k| p2_str.contains(k));
    if p1_is_export || p2_is_export {
        return true;
    }
    
    // 4. Nested or common parent directory
    if let (Some(parent1), Some(parent2)) = (p1.parent(), p2.parent()) {
        if parent1.starts_with(parent2) || parent2.starts_with(parent1) {
            return true;
        }
    }

    // 5. Check EXIF capture timestamp as last resort if available
    let meta1 = crate::raw::extract_metadata(p1).ok();
    let meta2 = crate::raw::extract_metadata(p2).ok();
    if let (Some(m1), Some(m2)) = (meta1, meta2) {
        if let (Some(t1), Some(t2)) = (m1.taken_time, m2.taken_time) {
            return (t1 - t2).abs() <= 5;
        }
    }

    false
}

fn score_candidate_record(r: &PhotoRecord) -> (u8, u8, bool, usize, String) {
    let p = Path::new(&r.file_path);
    let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let stem = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let norm = normalize_stem(&stem);
    let is_clean_stem = stem.to_lowercase() == norm;

    // Tier 1: Format Priority
    // 0 = Proprietary Camera RAW (.cr2, .cr3, .arw, .nef, .raf, .orf, .rw2, .pef, etc.)
    // 1 = Archival DNG
    // 2 = Raster / Other (.jpg, .jpeg, .png, .tiff, .heic)
    let format_tier = if is_raw_format(p) {
        if ext == "dng" { 1 } else { 0 }
    } else {
        2
    };

    // Tier 2: Clean un-suffixed stem vs derivative/collision
    let stem_tier = if is_clean_stem { 0 } else { 1 };

    // Tier 3: In-memory XMP status (zero disk I/O)
    let edits_tier = !r.has_xmp;

    // Tier 4: Stem length (prefer shorter)
    let stem_len = stem.len();

    // Tier 5: Deterministic lexicographical path
    (format_tier, stem_tier, edits_tier, stem_len, r.file_path.clone())
}

fn are_same_capture_records(r1: &PhotoRecord, r2: &PhotoRecord) -> bool {
    let p1 = Path::new(&r1.file_path);
    let p2 = Path::new(&r2.file_path);
    let is_raw1 = is_raw_format(p1);
    let is_raw2 = is_raw_format(p2);

    // Check in-memory EXIF capture timestamp if available
    if let (Some(t1), Some(t2)) = (r1.taken_time, r2.taken_time) {
        return (t1 - t2).abs() <= 5;
    }

    // Identical file size + same normalized stem indicates identical duplicate file
    if r1.file_size == r2.file_size && r1.file_size > 0 {
        return true;
    }

    // If one is RAW and the other is non-raw, within same candidate cluster
    if is_raw1 != is_raw2 {
        return true;
    }

    // Both RAW or both non-raw:
    if p1.parent() == p2.parent() {
        return true;
    }

    let p1_str = r1.file_path.to_lowercase();
    let p2_str = r2.file_path.to_lowercase();
    let export_keywords = ["export", "output", "darktable", "processed", "web", "jpeg", "jpg", "proof", "lyft"];
    let p1_is_export = export_keywords.iter().any(|k| p1_str.contains(k));
    let p2_is_export = export_keywords.iter().any(|k| p2_str.contains(k));
    if p1_is_export || p2_is_export {
        return true;
    }

    if let (Some(parent1), Some(parent2)) = (p1.parent(), p2.parent()) {
        if parent1.starts_with(parent2) || parent2.starts_with(parent1) {
            return true;
        }
    }

    false
}

fn transfer_file<P: AsRef<Path>, Q: AsRef<Path>>(src: P, dst: Q, move_file: bool) -> std::io::Result<()> {
    let src = src.as_ref();
    let dst = dst.as_ref();
    if move_file {
        if fs::rename(src, dst).is_err() {
            // Cross-device move fallback
            fs::copy(src, dst)?;
            fs::remove_file(src)?;
        }
    } else {
        fs::copy(src, dst)?;
    }
    Ok(())
}

fn current_timestamp() -> i64 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub fn sort_photo_records(
    photos: &mut [PhotoRecord],
    sort_order: CatalogSortOrder,
    custom_order_paths: &[String],
) {
    match sort_order {
        CatalogSortOrder::DateNewest => {
            photos.sort_by(|a, b| {
                b.taken_time
                    .unwrap_or(i64::MIN)
                    .cmp(&a.taken_time.unwrap_or(i64::MIN))
                    .then_with(|| a.file_name.to_lowercase().cmp(&b.file_name.to_lowercase()))
                    .then_with(|| a.file_path.cmp(&b.file_path))
            });
        }
        CatalogSortOrder::DateOldest => {
            photos.sort_by(|a, b| {
                a.taken_time
                    .unwrap_or(i64::MAX)
                    .cmp(&b.taken_time.unwrap_or(i64::MAX))
                    .then_with(|| a.file_name.to_lowercase().cmp(&b.file_name.to_lowercase()))
                    .then_with(|| a.file_path.cmp(&b.file_path))
            });
        }
        CatalogSortOrder::FileName => {
            photos.sort_by(|a, b| {
                a.file_name
                    .to_lowercase()
                    .cmp(&b.file_name.to_lowercase())
                    .then_with(|| a.file_path.cmp(&b.file_path))
            });
        }
        CatalogSortOrder::RatingDescending => {
            photos.sort_by(|a, b| {
                b.rating
                    .unwrap_or(0)
                    .cmp(&a.rating.unwrap_or(0))
                    .then_with(|| {
                        b.taken_time
                            .unwrap_or(i64::MIN)
                            .cmp(&a.taken_time.unwrap_or(i64::MIN))
                    })
                    .then_with(|| a.file_name.to_lowercase().cmp(&b.file_name.to_lowercase()))
            });
        }
        CatalogSortOrder::CustomSequence => {
            let order_map: HashMap<&str, usize> = custom_order_paths
                .iter()
                .enumerate()
                .map(|(i, p)| (p.as_str(), i))
                .collect();
            photos.sort_by(|a, b| {
                let pa = order_map.get(a.file_path.as_str()).copied().unwrap_or(usize::MAX);
                let pb = order_map.get(b.file_path.as_str()).copied().unwrap_or(usize::MAX);
                pa.cmp(&pb)
                    .then_with(|| a.file_name.to_lowercase().cmp(&b.file_name.to_lowercase()))
                    .then_with(|| a.file_path.cmp(&b.file_path))
            });
        }
    }
}

fn photo_record_from_row(row: &Row<'_>) -> Result<PhotoRecord> {
    Ok(PhotoRecord {
        id: row.get(0)?,
        file_path: row.get(1)?,
        file_name: row.get(2)?,
        file_size: row.get(3)?,
        modified_time: row.get(4)?,
        camera_make: row.get(5)?,
        camera_model: row.get(6)?,
        lens_model: row.get(7)?,
        iso: row.get(8)?,
        aperture: row.get(9)?,
        shutter_speed: row.get(10)?,
        focal_length: row.get(11)?,
        taken_time: row.get(12)?,
        latitude: row.get(13)?,
        longitude: row.get(14)?,
        title: row.get(15)?,
        description: row.get(16)?,
        creator: row.get(17)?,
        copyright: row.get(18)?,
        keywords: row.get(19)?,
        rating: row.get(20)?,
        status: row.get(21)?,
        has_xmp: row.get::<_, i32>(22)? != 0,
        has_takeout: row.get::<_, i32>(23)? != 0,
        created_at: row.get(24)?,
        updated_at: row.get(25)?,
    })
}

fn sql_is_raw_expr(file_name_col: &str) -> String {
    let checks: Vec<String> = RAW_SENSOR_EXTENSIONS
        .iter()
        .map(|ext| format!("LOWER(COALESCE({file_name_col}, '')) LIKE '%.{ext}'"))
        .collect();
    format!("({})", checks.join(" OR "))
}

fn compile_string_match_clause(
    trimmed_expr: &str,
    op: StringMatchOp,
    raw_value: &str,
    params: &mut Vec<SqlValue>,
) -> String {
    let needle = raw_value.trim();
    if needle.is_empty() {
        return "1 = 1".to_string();
    }
    params.push(SqlValue::Text(needle.to_ascii_lowercase()));
    match op {
        StringMatchOp::Contains => format!("INSTR(LOWER({trimmed_expr}), ?) > 0"),
        StringMatchOp::Equals => format!("LOWER({trimmed_expr}) = ?"),
        StringMatchOp::NotContains => format!("INSTR(LOWER({trimmed_expr}), ?) = 0"),
    }
}

fn compile_predicate_rule(rule: &PredicateRule, params: &mut Vec<SqlValue>) -> String {
    match rule {
        PredicateRule::Rating { op, value } => match op {
            NumericOp::Unrated => "COALESCE(p.rating, 0) = 0".to_string(),
            NumericOp::Eq => {
                params.push(SqlValue::Integer(*value as i64));
                "COALESCE(p.rating, 0) = ?".to_string()
            }
            NumericOp::Gte => {
                params.push(SqlValue::Integer(*value as i64));
                "COALESCE(p.rating, 0) >= ?".to_string()
            }
            NumericOp::Lte => {
                params.push(SqlValue::Integer(*value as i64));
                "COALESCE(p.rating, 0) <= ?".to_string()
            }
        },
        PredicateRule::Status { op, value } => {
            let target = normalize_catalog_status(value);
            params.push(SqlValue::Text(target.to_string()));
            let normalized_col = "CASE WHEN LOWER(TRIM(COALESCE(p.status, ''))) = 'pick' THEN 'pick' WHEN LOWER(TRIM(COALESCE(p.status, ''))) = 'reject' THEN 'reject' ELSE 'none' END";
            match op {
                EqualityOp::Is => format!("({normalized_col}) = ?"),
                EqualityOp::IsNot => format!("({normalized_col}) != ?"),
            }
        }
        PredicateRule::Camera { op, value } => {
            let camera_expr = "CASE \
                WHEN TRIM(COALESCE(p.camera_make, '')) != '' AND TRIM(COALESCE(p.camera_model, '')) != '' THEN \
                    CASE WHEN INSTR(LOWER(TRIM(p.camera_model)), LOWER(TRIM(p.camera_make))) > 0 \
                         THEN TRIM(p.camera_model) \
                         ELSE TRIM(p.camera_make) || ' ' || TRIM(p.camera_model) \
                    END \
                WHEN TRIM(COALESCE(p.camera_model, '')) != '' THEN TRIM(p.camera_model) \
                WHEN TRIM(COALESCE(p.camera_make, '')) != '' THEN TRIM(p.camera_make) \
                ELSE '' END";
            compile_string_match_clause(&format!("({camera_expr})"), *op, value, params)
        }
        PredicateRule::Lens { op, value } => {
            compile_string_match_clause("TRIM(COALESCE(p.lens_model, ''))", *op, value, params)
        }
        PredicateRule::FocalLength { min_mm, max_mm } => {
            if min_mm.is_none() && max_mm.is_none() {
                return "1 = 1".to_string();
            }
            let mut parts = vec!["p.focal_length IS NOT NULL".to_string()];
            if let Some(min) = min_mm {
                params.push(SqlValue::Real(*min as f64));
                parts.push("p.focal_length >= ?".to_string());
            }
            if let Some(max) = max_mm {
                params.push(SqlValue::Real(*max as f64));
                parts.push("p.focal_length <= ?".to_string());
            }
            format!("({})", parts.join(" AND "))
        }
        PredicateRule::CaptureDate {
            start_unix,
            end_unix,
        } => {
            if start_unix.is_none() && end_unix.is_none() {
                return "1 = 1".to_string();
            }
            let mut parts = vec!["p.taken_time IS NOT NULL".to_string()];
            if let Some(start) = start_unix {
                params.push(SqlValue::Integer(*start));
                parts.push("p.taken_time >= ?".to_string());
            }
            if let Some(end) = end_unix {
                params.push(SqlValue::Integer(*end));
                parts.push("p.taken_time <= ?".to_string());
            }
            format!("({})", parts.join(" AND "))
        }
        PredicateRule::HasEdits { value } => {
            if *value {
                "p.has_edits != 0".to_string()
            } else {
                "p.has_edits = 0".to_string()
            }
        }
        PredicateRule::RawOnly { value } => {
            let expr = sql_is_raw_expr("p.file_name");
            if *value {
                expr
            } else {
                format!("NOT {expr}")
            }
        }
        PredicateRule::Keyword { op, value } => {
            let needle = value.trim();
            if needle.is_empty() {
                return "1 = 1".to_string();
            }
            params.push(SqlValue::Text(needle.to_ascii_lowercase()));
            match op {
                StringMatchOp::Contains => "INSTR(LOWER(COALESCE(p.keywords, '')), ?) > 0".to_string(),
                StringMatchOp::NotContains => "INSTR(LOWER(COALESCE(p.keywords, '')), ?) = 0".to_string(),
                StringMatchOp::Equals => "EXISTS (\
                    WITH RECURSIVE _kw(tok, rest) AS (\
                        SELECT '', COALESCE(p.keywords, '') || ',' \
                        UNION ALL \
                        SELECT TRIM(SUBSTR(rest, 1, INSTR(rest, ',') - 1)), SUBSTR(rest, INSTR(rest, ',') + 1) \
                        FROM _kw \
                        WHERE rest != ''\
                    ) \
                    SELECT 1 FROM _kw WHERE tok != '' AND LOWER(tok) = ?\
                )"
                .to_string(),
            }
        }
        PredicateRule::InAlbum { album_name, negate } => {
            let target = album_name.trim();
            if target.is_empty() {
                return "1 = 1".to_string();
            }
            params.push(SqlValue::Text(target.to_string()));
            let clause = "EXISTS (SELECT 1 FROM album_photos ap INNER JOIN albums a ON a.id = ap.album_id WHERE ap.file_path = p.file_path AND a.name = ? COLLATE NOCASE)";
            if *negate {
                format!("NOT {clause}")
            } else {
                clause.to_string()
            }
        }
    }
}

fn compile_smart_album_where(query: &SmartAlbumQuery, raw_only: bool) -> (String, Vec<SqlValue>) {
    let mut params = Vec::new();
    let base_clause = if query.rules.is_empty() {
        "1 = 1".to_string()
    } else {
        let joiner = match query.match_mode {
            MatchMode::All => " AND ",
            MatchMode::Any => " OR ",
        };
        let clauses: Vec<String> = query
            .rules
            .iter()
            .map(|r| compile_predicate_rule(r, &mut params))
            .collect();
        format!("({})", clauses.join(joiner))
    };

    if raw_only {
        let raw_expr = sql_is_raw_expr("p.file_name");
        (format!("({base_clause}) AND {raw_expr}"), params)
    } else {
        (base_clause, params)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::File;
    use std::io::Write;

    #[test]
    fn test_db_init_and_crud() {
        let db = Database::open_in_memory().expect("Should create in-memory db");

        let record = PhotoRecord {
            id: 0,
            file_path: "/photos/IMG_0001.CR2".to_string(),
            file_name: "IMG_0001.CR2".to_string(),
            file_size: 25000000,
            modified_time: 1600000000,
            camera_make: Some("Canon".to_string()),
            camera_model: Some("Canon EOS 5D Mark IV".to_string()),
            lens_model: Some("EF 24-70mm f/2.8L II USM".to_string()),
            iso: Some(100),
            aperture: Some(2.8),
            shutter_speed: Some("1/200".to_string()),
            focal_length: Some(50.0),
            taken_time: Some(1600000000),
            latitude: Some(37.7749),
            longitude: Some(-122.4194),
            title: Some("Half Dome".to_string()),
            description: Some("Test Photo".to_string()),
            creator: Some("Ansel Adams".to_string()),
            copyright: Some("© 2026".to_string()),
            keywords: Some("nature, mountain".to_string()),
            rating: Some(5),
            status: "Pick".to_string(),
            has_xmp: true,
            has_takeout: false,
            created_at: 1600000000,
            updated_at: 1600000000,
        };

        db.upsert_photo(&record).expect("Should insert photo");

        let fetched = db
            .get_photo("/photos/IMG_0001.CR2")
            .expect("Query should succeed")
            .expect("Photo should exist");

        assert_eq!(fetched.file_name, "IMG_0001.CR2");
        assert_eq!(fetched.rating, Some(5));
        assert_eq!(fetched.status, "Pick");
        assert_eq!(fetched.camera_make.as_deref(), Some("Canon"));
        assert_eq!(fetched.title.as_deref(), Some("Half Dome"));
        assert_eq!(fetched.creator.as_deref(), Some("Ansel Adams"));
        assert_eq!(fetched.keywords.as_deref(), Some("nature, mountain"));

        // Test update metadata
        let meta_updated = db
            .update_photo_metadata(
                "/photos/IMG_0001.CR2",
                Some("El Capitan"),
                Some("Updated Caption"),
                Some("Galen Rowell"),
                Some("© 2026 All Rights Reserved"),
                Some("climbing, yosemite"),
            )
            .expect("Metadata update should succeed");
        assert!(meta_updated);

        let refetched_meta = db.get_photo("/photos/IMG_0001.CR2").unwrap().unwrap();
        assert_eq!(refetched_meta.title.as_deref(), Some("El Capitan"));
        assert_eq!(refetched_meta.creator.as_deref(), Some("Galen Rowell"));
        assert_eq!(refetched_meta.keywords.as_deref(), Some("climbing, yosemite"));

        // Test update rating & status
        let updated = db
            .update_rating_status("/photos/IMG_0001.CR2", Some(3), "Reject")
            .expect("Update should succeed");
        assert!(updated);

        let refetched = db
            .get_photo("/photos/IMG_0001.CR2")
            .unwrap()
            .unwrap();
        assert_eq!(refetched.rating, Some(3));
        assert_eq!(refetched.status, "Reject");

        let all = db.get_all_photos().unwrap();
        assert_eq!(all.len(), 1);
    }

    #[test]
    fn test_catalog_path_resolution() {
        let external = Path::new("/Volumes/ExternalSSD/Photos");
        let path = Database::resolve_catalog_path(external, false);
        assert_eq!(path, external.join(".firstproof").join("catalog.db"));

        let internal = Path::new("/dummy/internal/Pictures");
        let path_portable = Database::resolve_catalog_path(internal, true);
        assert_eq!(path_portable, internal.join(".firstproof").join("catalog.db"));
    }

    #[test]
    fn test_index_folder() {
        let temp_dir = std::env::temp_dir().join("firstproof_test_db_index");
        let _ = fs::create_dir_all(&temp_dir);

        let image_path = temp_dir.join("sample.jpg");
        let json_path = temp_dir.join("sample.jpg.json");

        let mut f = File::create(&image_path).unwrap();
        f.write_all(b"dummy jpeg content").unwrap();

        let json_content = r#"{
            "title": "sample.jpg",
            "description": "Takeout Description",
            "geoData": { "latitude": 40.7128, "longitude": -74.0060, "altitude": 5.0 },
            "photoTakenTime": { "timestamp": "1620000000" }
        }"#;
        fs::write(&json_path, json_content).unwrap();

        let db = Database::open_in_memory().unwrap();
        let indexed = db.index_folder(&temp_dir).unwrap();
        assert_eq!(indexed, 1);

        let photo = db.get_photo(&image_path.to_string_lossy()).unwrap().unwrap();
        assert_eq!(photo.file_name, "sample.jpg");
        assert_eq!(photo.latitude, Some(40.7128));
        assert_eq!(photo.longitude, Some(-74.0060));
        assert_eq!(photo.taken_time, Some(1620000000));
        assert_eq!(photo.description.as_deref(), Some("Takeout Description"));
        assert!(photo.has_takeout);

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_export_portable_package() {
        let src_dir = std::env::temp_dir().join("firstproof_test_src_export");
        let dst_dir = std::env::temp_dir().join("firstproof_test_dst_export");
        let _ = fs::remove_dir_all(&src_dir);
        let _ = fs::remove_dir_all(&dst_dir);
        let _ = fs::create_dir_all(&src_dir);

        let img_path = src_dir.join("photo1.jpg");
        let xmp_path = src_dir.join("photo1.jpg.xmp");
        let _ = fs::write(&img_path, b"dummy img data");
        let _ = fs::write(&xmp_path, b"<x:xmpmeta></x:xmpmeta>");

        let src_catalog = Database::resolve_catalog_path(&src_dir, true);
        let src_db = Database::open(&src_catalog).unwrap();
        src_db.index_folder(&src_dir).unwrap();
        assert_eq!(src_db.get_all_photos().unwrap().len(), 1);

        // Test Copy Mode
        let paths = vec![img_path.to_string_lossy().to_string()];
        let report = src_db.export_portable_package(&paths, &dst_dir, false).unwrap();
        assert_eq!(report.exported_count, 1);
        assert_eq!(report.error_count, 0);

        // Verify destination has photo, xmp sidecar, and catalog
        assert!(dst_dir.join("photo1.jpg").exists());
        assert!(dst_dir.join("photo1.jpg.xmp").exists());
        let dst_catalog = dst_dir.join(".firstproof").join("catalog.db");
        assert!(dst_catalog.exists());

        let dst_db = Database::open(&dst_catalog).unwrap();
        let dst_photos = dst_db.get_all_photos().unwrap();
        assert_eq!(dst_photos.len(), 1);
        assert_eq!(dst_photos[0].file_name, "photo1.jpg");

        // Verify source is still intact (Copy mode)
        assert!(img_path.exists());
        assert!(xmp_path.exists());
        assert_eq!(src_db.get_all_photos().unwrap().len(), 1);

        // Test Move Mode on a second image
        let img2_path = src_dir.join("photo2.jpg");
        let _ = fs::write(&img2_path, b"dummy img data 2");
        src_db.index_folder(&src_dir).unwrap();
        assert_eq!(src_db.get_all_photos().unwrap().len(), 2);

        let paths2 = vec![img2_path.to_string_lossy().to_string()];
        let report2 = src_db.export_portable_package(&paths2, &dst_dir, true).unwrap();
        assert_eq!(report2.exported_count, 1);

        // Verify photo2 is now in destination and REMOVED from source
        assert!(dst_dir.join("photo2.jpg").exists());
        assert!(!img2_path.exists());
        assert_eq!(src_db.get_all_photos().unwrap().len(), 1);

        let _ = fs::remove_dir_all(&src_dir);
        let _ = fs::remove_dir_all(&dst_dir);
    }

    #[test]
    fn test_import_to_library_deduplication_and_consolidation() {
        let src_dir = std::env::temp_dir().join("firstproof_test_src_import");
        let dst_dir = std::env::temp_dir().join("firstproof_test_dst_import");
        let _ = fs::remove_dir_all(&src_dir);
        let _ = fs::remove_dir_all(&dst_dir);
        let _ = fs::create_dir_all(&src_dir);
        let _ = fs::create_dir_all(&dst_dir);

        // 1. Create RAW + JPEG pair: RAW should win over JPEG
        let raw_path = src_dir.join("IMG_0100.CR2");
        let jpg_path = src_dir.join("IMG_0100.JPG");
        fs::write(&raw_path, b"RAW sensor data 1234567890").unwrap();
        fs::write(&jpg_path, b"JPEG compressed 1234").unwrap();

        // Also create a cross-directory exported JPEG duplicate (e.g. Darktable export subfolder)
        let export_dir = src_dir.join("darktable_exported").join("web");
        fs::create_dir_all(&export_dir).unwrap();
        let exported_jpg = export_dir.join("IMG_0100.JPG");
        fs::write(&exported_jpg, b"JPEG export 1234").unwrap();

        // 2. Create third-party Lightroom/Darktable sidecar and Takeout sidecar
        let xmp_path = src_dir.join("IMG_0100.CR2.xmp");
        fs::write(&xmp_path, b"<x:xmpmeta xmlns:x=\"adobe:ns:meta/\"><rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\"><rdf:Description xmlns:dc=\"http://purl.org/dc/elements/1.1/\" xmlns:xmp=\"http://ns.adobe.com/xap/1.0/\"><xmp:Rating>5</xmp:Rating><dc:title><rdf:Alt><rdf:li xml:lang=\"x-default\">Authentic Horizon</rdf:li></rdf:Alt></dc:title></rdf:Description></rdf:RDF></x:xmpmeta>").unwrap();

        let src_catalog = Database::resolve_catalog_path(&src_dir, true);
        let src_db = Database::open(&src_catalog).unwrap();
        src_db.index_folder(&src_dir).unwrap();

        let options = ImportOptions {
            move_files: false,
            consolidate_sidecars: true,
            deduplicate_raw_over_jpeg: true,
            skip_duplicates: true,
            verify_checksum: true,
            subfolder_name: Some("2026-09-13".to_string()),
            convert_to_dng: false,
        };

        let report = src_db.import_to_library(
            &[src_dir.to_string_lossy().to_string()],
            &dst_dir,
            &options,
            None,
        ).unwrap();

        // RAW over JPEG: 1 imported, 2 suppressed (sibling + exported subfolder)
        assert_eq!(report.total_found, 3);
        assert_eq!(report.imported_count, 1);
        assert_eq!(report.raw_over_jpeg_suppressed, 2);
        assert_eq!(report.consolidated_sidecars, 1);
        assert_eq!(report.error_count, 0);

        let target_subfolder = dst_dir.join("2026-09-13");
        assert!(target_subfolder.join("IMG_0100.CR2").exists());
        // JPEG suppressed: not copied
        assert!(!target_subfolder.join("IMG_0100.JPG").exists());
        // Unified single XMP exists
        assert!(target_subfolder.join("IMG_0100.xmp").exists());
        // Third-party .CR2.xmp was NOT copied to destination: consolidated into .xmp!
        assert!(!target_subfolder.join("IMG_0100.CR2.xmp").exists());

        // Verify metadata in consolidated XMP
        let parsed_xmp = xmp::io::read_xmp_file(target_subfolder.join("IMG_0100.xmp")).unwrap();
        assert_eq!(parsed_xmp.rating, Some(5));
        assert_eq!(parsed_xmp.title.as_deref(), Some("Authentic Horizon"));

        // Duplicate suppression test: re-importing should skip
        let report_dup = src_db.import_to_library(
            &[src_dir.to_string_lossy().to_string()],
            &dst_dir,
            &options,
            None,
        ).unwrap();
        assert_eq!(report_dup.skipped_duplicates, 1);
        assert_eq!(report_dup.imported_count, 0);

        let _ = fs::remove_dir_all(&src_dir);
        let _ = fs::remove_dir_all(&dst_dir);
    }

    #[test]
    fn test_import_move_with_checksum_verification() {
        let src_dir = std::env::temp_dir().join("firstproof_test_src_move");
        let dst_dir = std::env::temp_dir().join("firstproof_test_dst_move");
        let _ = fs::remove_dir_all(&src_dir);
        let _ = fs::remove_dir_all(&dst_dir);
        let _ = fs::create_dir_all(&src_dir);
        let _ = fs::create_dir_all(&dst_dir);

        let raw_path = src_dir.join("FRAME_001.ARW");
        fs::write(&raw_path, b"RAW Sony CFA frame 987654321").unwrap();

        let src_catalog = Database::resolve_catalog_path(&src_dir, true);
        let src_db = Database::open(&src_catalog).unwrap();
        src_db.index_folder(&src_dir).unwrap();
        assert_eq!(src_db.get_all_photos().unwrap().len(), 1);

        let options = ImportOptions {
            move_files: true,
            consolidate_sidecars: true,
            deduplicate_raw_over_jpeg: true,
            skip_duplicates: true,
            verify_checksum: true,
            subfolder_name: None,
            convert_to_dng: false,
        };

        let report = src_db.import_to_library(
            &[raw_path.to_string_lossy().to_string()],
            &dst_dir,
            &options,
            None,
        ).unwrap();

        assert_eq!(report.imported_count, 1);
        assert_eq!(report.error_count, 0);

        // Verify destination exists and has exact same byte content
        let dst_file = dst_dir.join("FRAME_001.ARW");
        assert!(dst_file.exists());
        assert_eq!(fs::read(&dst_file).unwrap(), b"RAW Sony CFA frame 987654321");

        // Verify source was safely removed only after verified bit parity
        assert!(!raw_path.exists());
        assert_eq!(src_db.get_all_photos().unwrap().len(), 0);

        let _ = fs::remove_dir_all(&src_dir);
        let _ = fs::remove_dir_all(&dst_dir);
    }

    #[test]
    fn test_supported_raw_extensions_indexing() {
        let temp_dir = std::env::temp_dir().join("firstproof_test_raw_extensions");
        let _ = fs::remove_dir_all(&temp_dir);
        let _ = fs::create_dir_all(&temp_dir);

        let test_files = [
            "canon_5div.cr2",
            "canon_r5.cr3",
            "fuji_xt3.raf",
            "leica_q2.dng",
            "nikon_z6.nef",
            "olympus_em1.orf",
            "panasonic_s5.rw2",
            "sony_a7iii.arw",
            "pentax_k1.pef",
            "panasonic_lx3.raw",
        ];

        for name in &test_files {
            let p = temp_dir.join(name);
            fs::write(&p, b"dummy raw data").unwrap();
            assert!(is_supported_image(&p), "Failed to recognize {}", name);
            assert!(is_raw_format(&p), "Failed to identify as raw format {}", name);
        }

        let db = Database::open_in_memory().unwrap();
        let count = db.index_folder(&temp_dir).unwrap();
        assert_eq!(count as usize, test_files.len());

        let all = db.get_all_photos().unwrap();
        assert_eq!(all.len(), test_files.len());

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_recursive_stem_normalization() {
        assert_eq!(normalize_stem("IMG_1234"), "img_1234");
        assert_eq!(normalize_stem("IMG_1234.CR2"), "img_1234.cr2");
        assert_eq!(normalize_stem("IMG_1234-1"), "img_1234");
        assert_eq!(normalize_stem("IMG_1234-2"), "img_1234");
        assert_eq!(normalize_stem("IMG_1234_edited"), "img_1234");
        assert_eq!(normalize_stem("IMG_1234-edited"), "img_1234");
        assert_eq!(normalize_stem("IMG_1234_edit"), "img_1234");
        assert_eq!(normalize_stem("IMG_1234_export"), "img_1234");
        assert_eq!(normalize_stem("IMG_1234_edited-1"), "img_1234");
        assert_eq!(normalize_stem("IMG_1234_edited-2"), "img_1234");
        assert_eq!(normalize_stem("IMG_1234_edited_1"), "img_1234");
        assert_eq!(normalize_stem("DSC04321-edit-1"), "dsc04321");
        assert_eq!(normalize_stem("PHOTO (1)"), "photo");
        assert_eq!(normalize_stem("PHOTO (2)"), "photo");
        assert_eq!(normalize_stem("_MG_5678-1"), "_mg_5678");
        assert_eq!(normalize_stem("PXL_20241018_123456789"), "pxl_20241018_123456789");
    }

    #[test]
    fn test_lightroom_export_deduplication_and_precedence() {
        let src_dir = std::env::temp_dir().join("firstproof_test_lr_dedup_src");
        let dst_dir = std::env::temp_dir().join("firstproof_test_lr_dedup_dst");
        let _ = fs::remove_dir_all(&src_dir);
        let _ = fs::remove_dir_all(&dst_dir);
        let _ = fs::create_dir_all(&src_dir);
        let _ = fs::create_dir_all(&dst_dir);

        // Capture 1: Camera RAW shoot with Lightroom collision & edited exports
        // True master: IMG_1234.CR2
        fs::write(src_dir.join("IMG_1234.CR2"), b"Canon 14-bit RAW CFA data").unwrap();
        fs::write(src_dir.join("IMG_1234-1.dng"), b"Lightroom DNG collision copy").unwrap();
        fs::write(src_dir.join("IMG_1234_edited.jpg"), b"Baked edited JPEG export").unwrap();
        fs::write(src_dir.join("IMG_1234_edited-1.jpg"), b"Baked edited JPEG collision copy").unwrap();

        // Capture 2: Original camera/phone JPEG shoot with Lightroom derivatives
        // True master: IMG_5678.jpg
        fs::write(src_dir.join("IMG_5678.jpg"), b"Original untouched JPEG master").unwrap();
        fs::write(src_dir.join("IMG_5678_edited.jpg"), b"Lightroom derivative edit").unwrap();
        fs::write(src_dir.join("IMG_5678-1.jpg"), b"Lightroom collision derivative").unwrap();
        fs::write(src_dir.join("IMG_5678_edited-1.jpg"), b"Lightroom compound collision derivative").unwrap();

        let src_catalog = Database::resolve_catalog_path(&src_dir, true);
        let src_db = Database::open(&src_catalog).unwrap();
        src_db.index_folder(&src_dir).unwrap();

        let options = ImportOptions {
            move_files: false,
            consolidate_sidecars: true,
            deduplicate_raw_over_jpeg: true,
            skip_duplicates: true,
            verify_checksum: true,
            subfolder_name: None,
            convert_to_dng: false,
        };

        let report = src_db.import_to_library(
            &[src_dir.to_string_lossy().to_string()],
            &dst_dir,
            &options,
            None,
        ).unwrap();

        // 8 total files found across the 2 captures: exactly 2 masters imported!
        assert_eq!(report.total_found, 8);
        assert_eq!(report.imported_count, 2);
        assert_eq!(report.duplicate_clones_suppressed, 4);
        assert_eq!(report.raw_over_jpeg_suppressed, 2);
        assert_eq!(report.error_count, 0);

        // Verification: Destination folder contains strictly the 2 true masters
        assert!(dst_dir.join("IMG_1234.CR2").exists(), "RAW master must be imported");
        assert!(!dst_dir.join("IMG_1234-1.dng").exists(), "Collision DNG must be suppressed");
        assert!(!dst_dir.join("IMG_1234_edited.jpg").exists(), "Edited JPEG must be suppressed");
        assert!(!dst_dir.join("IMG_1234_edited-1.jpg").exists(), "Compound collision JPEG must be suppressed");

        assert!(dst_dir.join("IMG_5678.jpg").exists(), "Untouched original JPEG master must be imported");
        assert!(!dst_dir.join("IMG_5678_edited.jpg").exists(), "Edited JPEG clone must be suppressed");
        assert!(!dst_dir.join("IMG_5678-1.jpg").exists(), "Collision JPEG clone must be suppressed");
        assert!(!dst_dir.join("IMG_5678_edited-1.jpg").exists(), "Compound collision JPEG clone must be suppressed");

        let _ = fs::remove_dir_all(&src_dir);
        let _ = fs::remove_dir_all(&dst_dir);
    }

    #[test]
    fn test_filter_derivative_records_in_place_browsing() {
        let temp_dir = std::env::temp_dir().join("firstproof_test_filter_derivatives");
        let _ = fs::remove_dir_all(&temp_dir);
        let _ = fs::create_dir_all(&temp_dir);

        // Capture A: RAW with collision DNG and edited JPEG
        fs::write(temp_dir.join("IMG_0001.CR2"), b"Canon RAW").unwrap();
        fs::write(temp_dir.join("IMG_0001-1.dng"), b"Lightroom DNG").unwrap();
        fs::write(temp_dir.join("IMG_0001_edited.jpg"), b"JPEG edit").unwrap();

        // Capture B: Clean phone JPEG with derivative exports
        fs::write(temp_dir.join("IMG_0002.jpg"), b"Phone JPEG master").unwrap();
        fs::write(temp_dir.join("IMG_0002_edited.jpg"), b"Phone JPEG edit").unwrap();

        // Capture C: Standalone photo without duplicates
        fs::write(temp_dir.join("IMG_0003.CR2"), b"Clean RAW").unwrap();

        let db = Database::open_in_memory().unwrap();
        db.index_folder(&temp_dir).unwrap();

        let all_records = db.get_all_photos().unwrap();
        assert_eq!(all_records.len(), 6, "All 6 files exist in database index");

        let filtered = db.filter_derivative_records(all_records);
        assert_eq!(filtered.len(), 3, "Filtered view must retain strictly the 3 master negatives");

        let filtered_names: Vec<String> = filtered.into_iter().map(|r| r.file_name).collect();
        assert!(filtered_names.contains(&"IMG_0001.CR2".to_string()));
        assert!(!filtered_names.contains(&"IMG_0001-1.dng".to_string()));
        assert!(!filtered_names.contains(&"IMG_0001_edited.jpg".to_string()));

        assert!(filtered_names.contains(&"IMG_0002.jpg".to_string()));
        assert!(!filtered_names.contains(&"IMG_0002_edited.jpg".to_string()));

        assert!(filtered_names.contains(&"IMG_0003.CR2".to_string()));

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_import_to_library_skips_when_original_already_in_main_library_subfolder() {
        let src_dir = std::env::temp_dir().join("firstproof_test_cross_subfolder_src");
        let dst_lib = std::env::temp_dir().join("firstproof_test_cross_subfolder_dst");
        let _ = fs::remove_dir_all(&src_dir);
        let _ = fs::remove_dir_all(&dst_lib);
        let _ = fs::create_dir_all(&src_dir);
        let _ = fs::create_dir_all(&dst_lib);

        // Pre-populate destination library with existing shoot in subfolder "2024-05-10"
        let existing_subfolder = dst_lib.join("2024-05-10");
        let _ = fs::create_dir_all(&existing_subfolder);
        let existing_photo = existing_subfolder.join("IMG_9999.CR2");
        fs::write(&existing_photo, b"Canon RAW original in destination library").unwrap();

        let dst_catalog = Database::resolve_catalog_path(&dst_lib, false);
        let dst_db = Database::open(&dst_catalog).unwrap();
        dst_db.index_folder(&dst_lib).unwrap();
        assert_eq!(dst_db.get_all_photos().unwrap().len(), 1, "Existing photo indexed in main library");

        // Source folder has the same photo (e.g. from a Lightroom Export or backup)
        let src_photo = src_dir.join("IMG_9999.CR2");
        fs::write(&src_photo, b"Canon RAW original in destination library").unwrap();

        let src_catalog = Database::resolve_catalog_path(&src_dir, true);
        let src_db = Database::open(&src_catalog).unwrap();
        src_db.index_folder(&src_dir).unwrap();

        let options = ImportOptions {
            move_files: false,
            consolidate_sidecars: true,
            deduplicate_raw_over_jpeg: true,
            skip_duplicates: true,
            verify_checksum: true,
            subfolder_name: Some("2026-10-18 - Lightroom Export".to_string()),
            convert_to_dng: false,
        };

        let report = src_db.import_to_library(
            &[src_dir.to_string_lossy().to_string()],
            &dst_lib,
            &options,
            None,
        ).unwrap();

        // Must be detected as duplicate across subfolders and skipped!
        assert_eq!(report.total_found, 1);
        assert_eq!(report.skipped_duplicates, 1, "Photo must be skipped because original is already in destination library");
        assert_eq!(report.imported_count, 0, "Zero duplicates imported");

        let export_dest_folder = dst_lib.join("2026-10-18 - Lightroom Export");
        assert!(!export_dest_folder.join("IMG_9999.CR2").exists(), "Duplicate file must NOT be created in new subfolder");

        let _ = fs::remove_dir_all(&src_dir);
        let _ = fs::remove_dir_all(&dst_lib);
    }

    #[test]
    fn test_import_to_library_imports_original_when_destination_only_has_derivative() {
        let src_dir = std::env::temp_dir().join("firstproof_test_import_original_src");
        let dst_lib = std::env::temp_dir().join("firstproof_test_import_original_dst");
        let _ = fs::remove_dir_all(&src_dir);
        let _ = fs::remove_dir_all(&dst_lib);
        let _ = fs::create_dir_all(&src_dir);
        let _ = fs::create_dir_all(&dst_lib);

        // Pre-populate destination library with ONLY a derivative (e.g. IMG_8888_edited.jpg)
        let existing_subfolder = dst_lib.join("Previous Export");
        let _ = fs::create_dir_all(&existing_subfolder);
        let derivative_photo = existing_subfolder.join("IMG_8888_edited.jpg");
        fs::write(&derivative_photo, b"Edited JPEG derivative in library").unwrap();

        let dst_catalog = Database::resolve_catalog_path(&dst_lib, false);
        let dst_db = Database::open(&dst_catalog).unwrap();
        dst_db.index_folder(&dst_lib).unwrap();
        assert_eq!(dst_db.get_all_photos().unwrap().len(), 1);

        // Source folder has the TRUE ORIGINAL master RAW: IMG_8888.CR2
        let src_photo = src_dir.join("IMG_8888.CR2");
        fs::write(&src_photo, b"True Camera RAW original negative").unwrap();

        let src_catalog = Database::resolve_catalog_path(&src_dir, true);
        let src_db = Database::open(&src_catalog).unwrap();
        src_db.index_folder(&src_dir).unwrap();

        let options = ImportOptions {
            move_files: false,
            consolidate_sidecars: true,
            deduplicate_raw_over_jpeg: true,
            skip_duplicates: true,
            verify_checksum: true,
            subfolder_name: Some("Masters Ingest".to_string()),
            convert_to_dng: false,
        };

        let report = src_db.import_to_library(
            &[src_dir.to_string_lossy().to_string()],
            &dst_lib,
            &options,
            None,
        ).unwrap();

        assert_eq!(report.total_found, 1);
        assert_eq!(report.imported_count, 1, "Original RAW master must be imported over derivative");
        assert_eq!(report.skipped_duplicates, 0);

        let ingest_folder = dst_lib.join("Masters Ingest");
        assert!(ingest_folder.join("IMG_8888.CR2").exists(), "Original RAW must exist in destination");

        let _ = fs::remove_dir_all(&src_dir);
        let _ = fs::remove_dir_all(&dst_lib);
    }

    #[test]
    fn test_find_duplicate_clusters_and_delete_photos() {
        let temp_dir = std::env::temp_dir().join("firstproof_test_duplicate_clusters");
        let _ = fs::remove_dir_all(&temp_dir);
        let _ = fs::create_dir_all(&temp_dir);

        // Group 1: 1 original RAW + 2 duplicate clones
        fs::write(temp_dir.join("IMG_0100.CR2"), b"Canon RAW Original").unwrap();
        fs::write(temp_dir.join("IMG_0100-1.dng"), b"Lightroom DNG Clone").unwrap();
        fs::write(temp_dir.join("IMG_0100_edited.jpg"), b"Edited JPEG Clone").unwrap();

        // Group 2: 1 clean phone JPEG + 1 edit
        fs::write(temp_dir.join("IMG_0200.jpg"), b"Phone JPEG Master").unwrap();
        fs::write(temp_dir.join("IMG_0200_edited.jpg"), b"Phone JPEG Edit").unwrap();

        // Group 3: Standalone photo (no duplicates)
        fs::write(temp_dir.join("IMG_0300.CR2"), b"Unique RAW").unwrap();

        let db = Database::open_in_memory().unwrap();
        db.index_folder(&temp_dir).unwrap();

        let all_records = db.get_all_photos().unwrap();
        assert_eq!(all_records.len(), 6);

        let clusters = Database::find_duplicate_clusters_in_memory(all_records.clone());
        assert_eq!(clusters.len(), 2, "Only captures with duplicates must be clustered");

        // Verify cluster 1: IMG_0100
        let cluster1 = clusters.iter().find(|c| c.original.file_name == "IMG_0100.CR2").expect("IMG_0100 cluster");
        assert_eq!(cluster1.duplicates.len(), 2);
        let dup_names1: Vec<&str> = cluster1.duplicates.iter().map(|d| d.file_name.as_str()).collect();
        assert!(dup_names1.contains(&"IMG_0100-1.dng"));
        assert!(dup_names1.contains(&"IMG_0100_edited.jpg"));

        // Verify cluster 2: IMG_0200
        let cluster2 = clusters.iter().find(|c| c.original.file_name == "IMG_0200.jpg").expect("IMG_0200 cluster");
        assert_eq!(cluster2.duplicates.len(), 1);
        assert_eq!(cluster2.duplicates[0].file_name, "IMG_0200_edited.jpg");

        // Test delete_photos in database
        let paths_to_delete = vec![
            temp_dir.join("IMG_0100-1.dng").to_string_lossy().to_string(),
            temp_dir.join("IMG_0100_edited.jpg").to_string_lossy().to_string(),
            temp_dir.join("IMG_0200_edited.jpg").to_string_lossy().to_string(),
        ];
        let deleted_count = db.delete_photos(&paths_to_delete).unwrap();
        assert_eq!(deleted_count, 3);

        let remaining = db.get_all_photos().unwrap();
        assert_eq!(remaining.len(), 3, "Only original masters must remain in DB");
        let remaining_names: Vec<&str> = remaining.iter().map(|r| r.file_name.as_str()).collect();
        assert!(remaining_names.contains(&"IMG_0100.CR2"));
        assert!(remaining_names.contains(&"IMG_0200.jpg"));
        assert!(remaining_names.contains(&"IMG_0300.CR2"));

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_get_camera_counts_raw_only_and_dedup() {
        let db = Database::open_in_memory().unwrap();
        let conn = db.conn.lock().unwrap();
        let insert = "INSERT INTO photos (file_path, file_name, file_size, modified_time, camera_make, camera_model, created_at, updated_at)
                      VALUES (?1, ?2, 1000, 1700000000, ?3, ?4, 1700000000, 1700000000)";
        conn.execute(insert, params!["/a/IMG_0001.CR2", "IMG_0001.CR2", Some("Canon"), Some("Canon EOS 5D Mark IV")]).unwrap();
        conn.execute(insert, params!["/a/IMG_0002.JPG", "IMG_0002.JPG", Some("Canon"), Some("Canon EOS 5D Mark IV")]).unwrap();
        conn.execute(insert, params!["/a/DSC_0001.ARW", "DSC_0001.ARW", Some("Sony"), Some("ILCE-7M4")]).unwrap();
        conn.execute(insert, params!["/a/DSC_0002.ARW", "DSC_0002.ARW", Some("Sony"), Some("ILCE-7M4")]).unwrap();
        conn.execute(insert, params!["/a/PXL_0001.JPG", "PXL_0001.JPG", Some("Google"), Some("Pixel 8 Pro")]).unwrap();
        conn.execute(insert, params!["/a/UNKNOWN.DNG", "UNKNOWN.DNG", Option::<String>::None, Option::<String>::None]).unwrap();
        drop(conn);

        let all_counts = db.get_camera_counts(false).unwrap();
        assert_eq!(
            all_counts,
            vec![
                firstproof_engine::CameraCountRecord {
                    camera_name: "Canon EOS 5D Mark IV".to_string(),
                    count: 2,
                },
                firstproof_engine::CameraCountRecord {
                    camera_name: "Sony ILCE-7M4".to_string(),
                    count: 2,
                },
                firstproof_engine::CameraCountRecord {
                    camera_name: "Google Pixel 8 Pro".to_string(),
                    count: 1,
                },
            ]
        );

        let raw_counts = db.get_camera_counts(true).unwrap();
        assert_eq!(
            raw_counts,
            vec![
                firstproof_engine::CameraCountRecord {
                    camera_name: "Sony ILCE-7M4".to_string(),
                    count: 2,
                },
                firstproof_engine::CameraCountRecord {
                    camera_name: "Canon EOS 5D Mark IV".to_string(),
                    count: 1,
                },
            ]
        );
    }

    #[test]
    fn test_index_folder_metadata_version_backfill_and_xmp_mtime() {
        let temp_dir = std::env::temp_dir().join("firstproof_test_metadata_version_backfill");
        let _ = fs::remove_dir_all(&temp_dir);
        let _ = fs::create_dir_all(&temp_dir);

        let img_path = temp_dir.join("IMG_5001.CR2");
        let xmp_path = temp_dir.join("IMG_5001.CR2.xmp");
        fs::write(&img_path, b"Mock RAW").unwrap();

        let mut xmp_data = xmp::XmpData::default();
        xmp_data.rating = Some(3);
        xmp_data.edits.exposure = 0.75;
        xmp::write_xmp_file(&xmp_path, &xmp_data).unwrap();

        let db = Database::open_in_memory().unwrap();
        let initial_events = std::sync::Mutex::new(Vec::<(u32, u32, String)>::new());
        db.index_folder_with_progress(
            &temp_dir,
            Some(&|completed, total, phase| {
                initial_events.lock().unwrap().push((completed, total, phase.to_string()));
            }),
        )
        .unwrap();

        assert_eq!(db.get_stale_photo_count().unwrap(), 0);
        {
            let conn = db.conn.lock().unwrap();
            let (has_edits, ver): (i32, i32) = conn
                .query_row(
                    "SELECT has_edits, metadata_version FROM photos WHERE file_name = 'IMG_5001.CR2'",
                    [],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .unwrap();
            assert_eq!(has_edits, 1);
            assert_eq!(ver, CURRENT_METADATA_VERSION);
        }

        // Simulate an older catalog row needing metadata backfill
        {
            let conn = db.conn.lock().unwrap();
            conn.execute(
                "UPDATE photos SET metadata_version = 1, has_edits = 0 WHERE file_name = 'IMG_5001.CR2'",
                [],
            )
            .unwrap();
        }
        assert_eq!(db.get_stale_photo_count().unwrap(), 1);

        let backfill_events = std::sync::Mutex::new(Vec::<(u32, u32, String)>::new());
        db.index_folder_with_progress(
            &temp_dir,
            Some(&|completed, total, phase| {
                backfill_events.lock().unwrap().push((completed, total, phase.to_string()));
            }),
        )
        .unwrap();

        assert_eq!(db.get_stale_photo_count().unwrap(), 0);
        let events = backfill_events.into_inner().unwrap();
        assert!(events.iter().any(|(c, t, phase)| *c == 1 && *t == 1 && phase == "Updating metadata"));

        // Mutate the XMP sidecar without modifying the RAW image file
        let mut updated_xmp = xmp::XmpData::default();
        updated_xmp.rating = Some(5);
        updated_xmp.status = "Pick".to_string();
        updated_xmp.edits.exposure = 0.0;
        xmp::write_xmp_file(&xmp_path, &updated_xmp).unwrap();
        let future_time = SystemTime::now() + std::time::Duration::from_secs(10);
        fs::File::options()
            .write(true)
            .open(&xmp_path)
            .unwrap()
            .set_modified(future_time)
            .unwrap();

        db.index_folder(&temp_dir).unwrap();
        let refreshed = db.get_photo(&img_path.to_string_lossy()).unwrap().unwrap();
        assert_eq!(refreshed.rating, Some(5));
        assert_eq!(refreshed.status, "Pick");
        {
            let conn = db.conn.lock().unwrap();
            let has_edits: i32 = conn
                .query_row(
                    "SELECT has_edits FROM photos WHERE file_name = 'IMG_5001.CR2'",
                    [],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(has_edits, 0);
        }

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_manual_albums_crud_sequence_reset_and_xmp_reconstruction() {
        let temp_dir = std::env::temp_dir().join("firstproof_test_manual_albums_reconstruction");
        let _ = fs::remove_dir_all(&temp_dir);
        let _ = fs::create_dir_all(&temp_dir);

        let p1 = temp_dir.join("IMG_0001.JPG");
        let p2 = temp_dir.join("IMG_0002.JPG");
        let p3 = temp_dir.join("IMG_0003.JPG");
        fs::write(&p1, b"jpg1").unwrap();
        fs::write(&p2, b"jpg2").unwrap();
        fs::write(&p3, b"jpg3").unwrap();

        let catalog_db = Database::resolve_catalog_path(&temp_dir, false);
        let db = Database::open(&catalog_db).unwrap();
        db.index_folder(&temp_dir).unwrap();

        // Seed deterministic capture timestamps and ratings for reset_album_sequence tests
        {
            let conn = db.conn.lock().unwrap();
            conn.execute(
                "UPDATE photos SET taken_time = 300, rating = 3 WHERE file_name = 'IMG_0001.JPG'",
                [],
            ).unwrap();
            conn.execute(
                "UPDATE photos SET taken_time = 100, rating = 5 WHERE file_name = 'IMG_0002.JPG'",
                [],
            ).unwrap();
            conn.execute(
                "UPDATE photos SET taken_time = 200, rating = 4 WHERE file_name = 'IMG_0003.JPG'",
                [],
            ).unwrap();
        }

        let s1 = p1.to_string_lossy().to_string();
        let s2 = p2.to_string_lossy().to_string();
        let s3 = p3.to_string_lossy().to_string();

        let album = db
            .create_album("Kyoto Print Sequence", Some("Plates for spring monograph"))
            .unwrap();
        assert_eq!(album.name, "Kyoto Print Sequence");
        assert_eq!(
            album.description.as_deref(),
            Some("Plates for spring monograph")
        );

        let added = db
            .add_photos_to_album(album.id, &[s1.clone(), s2.clone(), s3.clone()])
            .unwrap();
        assert_eq!(added, 3);
        assert_eq!(
            db.get_album_photo_paths(album.id).unwrap(),
            vec![s1.clone(), s2.clone(), s3.clone()]
        );

        // Custom reorder: [s3, s1, s2]
        db.reorder_album_photos(album.id, &[s3.clone(), s1.clone(), s2.clone()])
            .unwrap();
        assert_eq!(
            db.get_album_photo_paths(album.id).unwrap(),
            vec![s3.clone(), s1.clone(), s2.clone()]
        );

        // Verify XMP sidecars received pm:collections with updated positions
        let xmp3 = xmp::read_xmp_file(&p3).unwrap();
        assert_eq!(
            xmp3.collections,
            vec![CollectionMembership {
                album_name: "Kyoto Print Sequence".to_string(),
                position: 0,
            }]
        );

        // Reset sequence chronologically (DateOldest -> 100, 200, 300 => s2, s3, s1)
        let reset_photos = db
            .reset_album_sequence(album.id, CatalogSortOrder::DateOldest)
            .unwrap();
        let reset_paths: Vec<String> = reset_photos.into_iter().map(|p| p.file_path).collect();
        assert_eq!(reset_paths, vec![s2.clone(), s3.clone(), s1.clone()]);
        assert_eq!(db.get_album_photo_paths(album.id).unwrap(), reset_paths);

        // Update album name & description -> rewrites XMP pm:collections and collections.json
        let updated = db
            .update_album(album.id, "Kyoto Autumn", Some("Updated essay notes"))
            .unwrap();
        assert_eq!(updated.name, "Kyoto Autumn");
        assert_eq!(updated.description.as_deref(), Some("Updated essay notes"));
        assert_eq!(updated.photo_count, 3);

        // Remove middle photo s3 -> remaining positions compact to [s2:0, s1:1]
        let removed = db
            .remove_photos_from_album(album.id, std::slice::from_ref(&s3))
            .unwrap();
        assert_eq!(removed, 1);
        assert_eq!(
            db.get_album_photo_paths(album.id).unwrap(),
            vec![s2.clone(), s1.clone()]
        );
        assert!(xmp::read_xmp_file(&p3).unwrap().collections.is_empty());

        // Wipe catalog.db completely and re-index from disk (.xmp + collections.json)
        drop(db);
        let _ = fs::remove_file(&catalog_db);
        let _ = fs::remove_file(format!("{}-wal", catalog_db.display()));
        let _ = fs::remove_file(format!("{}-shm", catalog_db.display()));

        let rebuilt = Database::open(&catalog_db).unwrap();
        rebuilt.index_folder(&temp_dir).unwrap();
        let rebuilt_albums = rebuilt.list_albums().unwrap();
        assert_eq!(rebuilt_albums.len(), 1);
        assert_eq!(rebuilt_albums[0].name, "Kyoto Autumn");
        assert_eq!(
            rebuilt_albums[0].description.as_deref(),
            Some("Updated essay notes")
        );
        assert_eq!(rebuilt_albums[0].photo_count, 2);
        assert_eq!(
            rebuilt.get_album_photo_paths(rebuilt_albums[0].id).unwrap(),
            vec![s2, s1]
        );

        // Delete album and verify XMP pm:collections is cleaned
        rebuilt.delete_album(rebuilt_albums[0].id).unwrap();
        assert!(rebuilt.list_albums().unwrap().is_empty());
        assert!(xmp::read_xmp_file(&p1).unwrap().collections.is_empty());
        assert!(xmp::read_xmp_file(&p2).unwrap().collections.is_empty());

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_smart_albums_sql_in_memory_parity_and_manifest_recovery() {
        let temp_dir =
            std::env::temp_dir().join(format!("firstproof_smart_album_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&temp_dir);
        fs::create_dir_all(&temp_dir).unwrap();

        let p1 = temp_dir.join("DSC_0001.ARW");
        let p2 = temp_dir.join("IMG_0002.JPG");
        let p3 = temp_dir.join("DSC_0003.DNG");
        let p4 = temp_dir.join("IMG_0004.RAF");
        for p in [&p1, &p2, &p3, &p4] {
            let mut f = File::create(p).unwrap();
            f.write_all(b"dummy").unwrap();
        }

        let catalog_db = Database::resolve_catalog_path(&temp_dir, false);
        let db = Database::open(&catalog_db).unwrap();
        db.index_folder(&temp_dir).unwrap();

        let s1 = p1.to_string_lossy().to_string();
        let s2 = p2.to_string_lossy().to_string();
        let s3 = p3.to_string_lossy().to_string();
        let s4 = p4.to_string_lossy().to_string();

        // Populate rich fixture metadata across RAW/JPEG, ratings, flags, lenses, keywords, edits
        {
            let conn = db.conn.lock().unwrap();
            conn.execute(
                "UPDATE photos SET camera_make='Sony', camera_model='ILCE-7M4', lens_model='FE 35mm F1.4 GM', focal_length=35.0, taken_time=1750000000, keywords='travel, kyoto, 100%_raw', rating=5, status='Pick', has_edits=1 WHERE file_path=?1",
                params![s1],
            ).unwrap();
            conn.execute(
                "UPDATE photos SET camera_make='Canon', camera_model='Canon EOS R5', lens_model='RF50mm F1.2 L USM', focal_length=50.0, taken_time=1760000000, keywords='portrait, kyoto_night', rating=4, status='None', has_edits=0 WHERE file_path=?1",
                params![s2],
            ).unwrap();
            conn.execute(
                "UPDATE photos SET camera_make='Leica', camera_model='Q2', lens_model='Summilux 28 f/1.7', focal_length=28.0, taken_time=1770000000, keywords='street', rating=NULL, status='Reject', has_edits=1 WHERE file_path=?1",
                params![s3],
            ).unwrap();
            conn.execute(
                "UPDATE photos SET camera_make='FUJIFILM', camera_model='X100V', lens_model='Fujinon 23mm f/2', focal_length=23.0, taken_time=1780000000, keywords=''' ; DROP TABLE photos;--', rating=3, status='Pick', has_edits=0 WHERE file_path=?1",
                params![s4],
            ).unwrap();
        }

        let album = db.create_album("Print Selection", None).unwrap();
        db.add_photos_to_album(album.id, &[s1.clone(), s3.clone()])
            .unwrap();

        let album_map: HashMap<String, Vec<String>> = [
            (s1.clone(), vec!["Print Selection".to_string()]),
            (s2.clone(), vec![]),
            (s3.clone(), vec!["Print Selection".to_string()]),
            (s4.clone(), vec![]),
        ]
        .into_iter()
        .collect();

        let all_photos = db.get_all_photos().unwrap();
        let edited_flags: HashMap<String, bool> = [
            (s1.clone(), true),
            (s2.clone(), false),
            (s3.clone(), true),
            (s4.clone(), false),
        ]
        .into_iter()
        .collect();

        let assert_sql_matches_memory = |query: &SmartAlbumQuery, raw_only: bool| {
            let sql_paths: Vec<String> = db
                .query_smart_album(query, raw_only, CatalogSortOrder::FileName)
                .unwrap()
                .into_iter()
                .map(|p| p.file_path)
                .collect();
            let count = db.count_smart_album_matches(query, raw_only).unwrap();
            assert_eq!(count as usize, sql_paths.len());

            let mut mem_paths: Vec<String> = all_photos
                .iter()
                .filter(|p| {
                    if raw_only && !firstproof_engine::is_raw_file_path(&p.file_path) {
                        return false;
                    }
                    let albums = album_map.get(&p.file_path).map(Vec::as_slice).unwrap_or(&[]);
                    let view = firstproof_engine::SmartAlbumPhotoView {
                        file_path: &p.file_path,
                        camera_make: p.camera_make.as_deref(),
                        camera_model: p.camera_model.as_deref(),
                        lens_model: p.lens_model.as_deref(),
                        focal_length: p.focal_length,
                        taken_time: p.taken_time,
                        keywords: p.keywords.as_deref(),
                        rating: p.rating,
                        status: &p.status,
                        has_edits: *edited_flags.get(&p.file_path).unwrap_or(&false),
                        album_names: albums,
                    };
                    firstproof_engine::evaluate_smart_album_query(query, &view)
                })
                .map(|p| p.file_path.clone())
                .collect();
            mem_paths.sort();
            assert_eq!(sql_paths, mem_paths, "Parity mismatch for query {:?}", query);
            sql_paths
        };

        // 1. Compound AND across Rating, Status, Camera, Lens, FocalLength, Date, Edits, Raw, Keyword::Equals, InAlbum
        let compound = SmartAlbumQuery {
            match_mode: MatchMode::All,
            rules: vec![
                PredicateRule::Rating { op: NumericOp::Gte, value: 4 },
                PredicateRule::Status { op: EqualityOp::Is, value: "pick".to_string() },
                PredicateRule::Camera { op: StringMatchOp::Contains, value: "Sony".to_string() },
                PredicateRule::Lens { op: StringMatchOp::Equals, value: "FE 35mm F1.4 GM".to_string() },
                PredicateRule::FocalLength { min_mm: Some(28.0), max_mm: Some(40.0) },
                PredicateRule::CaptureDate { start_unix: Some(1740000000), end_unix: Some(1760000000) },
                PredicateRule::HasEdits { value: true },
                PredicateRule::RawOnly { value: true },
                PredicateRule::Keyword { op: StringMatchOp::Equals, value: "kyoto".to_string() },
                PredicateRule::InAlbum { album_name: "print selection".to_string(), negate: false },
            ],
        };
        assert_eq!(assert_sql_matches_memory(&compound, false), vec![s1.clone()]);

        // 2. Literal SQL LIKE wildcards & SQL-injection payloads
        let wildcard_query = SmartAlbumQuery {
            match_mode: MatchMode::All,
            rules: vec![PredicateRule::Keyword {
                op: StringMatchOp::Contains,
                value: "100%_raw".to_string(),
            }],
        };
        assert_eq!(assert_sql_matches_memory(&wildcard_query, false), vec![s1.clone()]);

        let injection_query = SmartAlbumQuery {
            match_mode: MatchMode::All,
            rules: vec![PredicateRule::Keyword {
                op: StringMatchOp::Equals,
                value: "' ; DROP TABLE photos;--".to_string(),
            }],
        };
        assert_eq!(assert_sql_matches_memory(&injection_query, false), vec![s4.clone()]);

        // 3. OR composition + Unrated + Not in Album + raw_only=true toggle
        let or_query = SmartAlbumQuery {
            match_mode: MatchMode::Any,
            rules: vec![
                PredicateRule::Rating { op: NumericOp::Unrated, value: 0 },
                PredicateRule::InAlbum { album_name: "Print Selection".to_string(), negate: true },
            ],
        };
        assert_eq!(
            assert_sql_matches_memory(&or_query, false),
            vec![s3.clone(), s2.clone(), s4.clone()]
        );
        assert_eq!(
            assert_sql_matches_memory(&or_query, true),
            vec![s3.clone(), s4.clone()]
        );

        // 4. Persist Smart Album, test distinct lenses helper, rename referenced manual album -> rule auto-updates
        let saved = db.save_smart_album(None, "Edited Print Picks", &compound).unwrap();
        assert_eq!(saved.match_count, 1);
        assert_eq!(db.get_distinct_lenses().unwrap().len(), 4);

        db.update_album(album.id, "Exhibition Run", None).unwrap();
        let reloaded_smart = db.list_smart_albums().unwrap();
        assert_eq!(reloaded_smart.len(), 1);
        assert!(matches!(
            reloaded_smart[0].query.rules.last(),
            Some(PredicateRule::InAlbum { album_name, negate: false }) if album_name == "Exhibition Run"
        ));

        // 5. Wipe catalog.db & re-index -> Smart Album + InAlbum match recovers via collections.json + XMP
        drop(db);
        let _ = fs::remove_file(&catalog_db);
        let _ = fs::remove_file(format!("{}-wal", catalog_db.display()));
        let _ = fs::remove_file(format!("{}-shm", catalog_db.display()));

        let rebuilt = Database::open(&catalog_db).unwrap();
        rebuilt.index_folder(&temp_dir).unwrap();
        let recovered = rebuilt.list_smart_albums().unwrap();
        assert_eq!(recovered.len(), 1);
        assert_eq!(recovered[0].name, "Edited Print Picks");

        // Deleting Smart Album removes it from SQLite & manifest
        rebuilt.delete_smart_album(recovered[0].id).unwrap();
        assert!(rebuilt.list_smart_albums().unwrap().is_empty());

        let _ = fs::remove_dir_all(&temp_dir);
    }
}
