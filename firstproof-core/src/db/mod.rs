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

mod albums;
mod consolidate;
mod duplicates;
mod indexer;
mod manifest;
mod photos;
mod schema;
mod smart_albums;
mod workflow_ops;
mod workflows;
#[cfg(test)]
mod tests;

pub use consolidate::TransferredPhotoRecord;
pub use duplicates::DuplicateCluster;
pub use firstproof_engine::normalize_stem;
pub use indexer::{CURRENT_METADATA_VERSION, FULL_EXIF_RESCAN_VERSION};
pub use workflows::{
    DngBatchReport, ExportPackageStats, ImportOptions, ImportReport, VerifiedDuplicateTarget,
};

use duplicates::{are_same_capture, score_candidate};
use indexer::{is_raw_format, is_supported_image, resolve_sidecar_xmp};

#[derive(uniffi::Record, Debug, Clone, PartialEq)]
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
    pub(super) conn: Mutex<Connection>,
    pub(super) db_path: Option<PathBuf>,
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
                 PRAGMA foreign_keys = ON;
                 PRAGMA busy_timeout = 5000;",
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

}

impl Database {
    /// Helper to resolve the database path for a catalog.
    /// Every session or library folder has its own isolated, self-contained database at `<folder>/.firstproof/catalog.db`.
    pub fn resolve_catalog_path<P: AsRef<Path>>(folder_path: P, _portable: bool) -> PathBuf {
        let folder = folder_path.as_ref();
        folder.join(".firstproof").join("catalog.db")
    }

}

pub(super) fn current_timestamp() -> i64 {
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

pub(super) fn photo_record_from_row(row: &Row<'_>) -> Result<PhotoRecord> {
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

pub(super) fn sql_is_raw_expr(file_name_col: &str) -> String {
    let checks: Vec<String> = RAW_SENSOR_EXTENSIONS
        .iter()
        .map(|ext| format!("LOWER(COALESCE({file_name_col}, '')) LIKE '%.{ext}'"))
        .collect();
    format!("({})", checks.join(" OR "))
}

