use super::*;

impl Database {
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

    pub fn get_edited_photo_paths(&self) -> Result<HashSet<String>> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let mut stmt = conn.prepare("SELECT file_path FROM photos WHERE has_edits = 1")?;
        let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
        let mut edited = HashSet::new();
        for r in rows {
            edited.insert(r?);
        }
        Ok(edited)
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

    /// Persists updated or cleared WGS-84 GPS coordinates for a catalog photo row.
    pub fn update_photo_gps(
        &self,
        file_path: &str,
        latitude: Option<f64>,
        longitude: Option<f64>,
    ) -> Result<bool> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let now = current_timestamp();
        let updated = conn.execute(
            "UPDATE photos SET latitude = ?1, longitude = ?2, updated_at = ?3 WHERE file_path = ?4",
            params![latitude, longitude, now, file_path],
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

    pub fn mark_photo_edited_state(&self, file_path: &str, has_edits: bool) -> Result<()> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let now = current_timestamp();
        conn.execute(
            "UPDATE photos SET has_edits = ?1, has_xmp = 1, updated_at = ?2 WHERE file_path = ?3",
            params![if has_edits { 1 } else { 0 }, now, file_path],
        )?;
        Ok(())
    }

}
