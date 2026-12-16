use super::*;

pub const CURRENT_METADATA_VERSION: i32 = 3;
pub const FULL_EXIF_RESCAN_VERSION: i32 = 1;
const INDEX_CHUNK_SIZE: usize = 150;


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


impl Database {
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
        {
            let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
            let _ = conn.execute(
                "DELETE FROM photos WHERE LOWER(file_path) LIKE '%.lrdata/%' OR LOWER(file_path) LIKE '%.photoslibrary/%' OR LOWER(file_path) LIKE '%.captureone/%'",
                [],
            );
        }
        let folder_prefix = folder_path.to_string_lossy().to_string();
        let cache_map = self.preload_cache(&folder_prefix);

        if let Some(cb) = progress {
            cb(0, 0, "Scanning folder...");
        }

        // 1. Fast directory walk: skip cache bundles/hidden dirs and collect images + JSON dirs
        let mut candidates = Vec::new();
        let mut json_dirs: HashSet<PathBuf> = HashSet::new();
        for entry in WalkDir::new(folder_path)
            .follow_links(false)
            .into_iter()
            .filter_entry(should_descend_dir)
            .filter_map(std::result::Result::ok)
        {
            let path = entry.path();
            if path.is_file() {
                if is_supported_image(path) {
                    candidates.push(path.to_path_buf());
                } else if path
                    .extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("json"))
                {
                    if let Some(parent) = path.parent() {
                        json_dirs.insert(parent.to_path_buf());
                    }
                }
            }
        }

        let total_candidates = candidates.len() as u32;
        let now = current_timestamp();

        // 2. Partition into unchanged, XMP-only refresh, or full EXIF+XMP+Takeout extraction in parallel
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

        let work_items: Vec<WorkItem> = candidates
            .into_par_iter()
            .filter_map(|path| {
                let metadata = fs::metadata(&path).ok()?;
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
                            return None; // Unmodified image + sidecar + up-to-date schema
                        }
                        if cached.metadata_version >= FULL_EXIF_RESCAN_VERSION {
                            return Some(WorkItem::XmpOnly {
                                file_path: file_path_str,
                                sidecar,
                            });
                        }
                    }
                }

                Some(WorkItem::FullExtract {
                    path,
                    file_size,
                    modified_time,
                    sidecar,
                })
            })
            .collect();

        let (xmp_refreshes, full_extracts): (Vec<WorkItem>, Vec<WorkItem>) = work_items
            .into_iter()
            .partition(|w| matches!(w, WorkItem::XmpOnly { .. }));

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

                            // 1. Streaming EXIF Extraction (rawler fallback only if needed)
                            let raw_meta = raw::extract_metadata_fast(&file_path_str).ok();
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

                            // 3. Google Takeout JSON Sidecar Integration (skip stat probes if no JSONs exist in dir)
                            let mut has_takeout = false;
                            if path.parent().is_some_and(|p| json_dirs.contains(p)) {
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

}

pub(super) fn should_descend_dir(entry: &walkdir::DirEntry) -> bool {
    if entry.depth() == 0 || !entry.file_type().is_dir() {
        return true;
    }
    let Some(name) = entry.file_name().to_str() else {
        return false;
    };
    if name.starts_with('.') {
        return false;
    }
    let lower = name.to_ascii_lowercase();
    !lower.ends_with(".lrdata")
        && !lower.ends_with(".photoslibrary")
        && !lower.ends_with(".captureone")
}

pub(super) fn is_supported_image(path: &Path) -> bool {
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
                | "webp"
        )
    } else {
        false
    }
}

pub(super) fn is_raw_format(path: &Path) -> bool {
    firstproof_engine::is_raw_file_path(&path.to_string_lossy())
}

pub(super) fn resolve_sidecar_xmp(image_path: &Path) -> Option<(PathBuf, i64)> {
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

