use super::*;

impl Database {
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

