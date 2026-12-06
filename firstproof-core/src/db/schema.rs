use super::*;

impl Database {
    pub(super) fn init_schema(&self) -> Result<()> {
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

}
