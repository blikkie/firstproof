use super::*;

impl Database {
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
}
