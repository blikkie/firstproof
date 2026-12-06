use super::*;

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


impl Database {
    pub(super) fn reconcile_photo_collections_in_tx(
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

    pub(super) fn collections_manifest_path(&self) -> Option<PathBuf> {
        self.db_path
            .as_ref()
            .and_then(|p| p.parent().map(|dir| dir.join("collections.json")))
    }

    pub(super) fn write_collections_manifest(&self) -> std::io::Result<()> {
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

    pub(super) fn restore_from_collections_manifest(&self) -> Result<()> {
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

}
