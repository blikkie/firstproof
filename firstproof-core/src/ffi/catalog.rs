use crate::*;

#[uniffi::export(callback_interface)]
pub trait IndexProgressCallback: Send + Sync + std::fmt::Debug {
    fn on_progress(&self, completed: u32, total: u32, phase: String);
}

use std::sync::Arc;

#[derive(Debug, uniffi::Error)]
pub enum FirstProofError {
    DatabaseError { reason: String },
    DngError { reason: String },
    ColorSyncError { reason: String },
    LutError { reason: String },
}

impl std::fmt::Display for FirstProofError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FirstProofError::DatabaseError { reason } => write!(f, "Database error: {}", reason),
            FirstProofError::DngError { reason } => write!(f, "DNG conversion error: {}", reason),
            FirstProofError::ColorSyncError { reason } => write!(f, "ColorSync error: {}", reason),
            FirstProofError::LutError { reason } => write!(f, "LUT error: {}", reason),
        }
    }
}

#[derive(uniffi::Object)]
pub struct FirstProofDatabase {
    inner: db::Database,
}

#[uniffi::export]
impl FirstProofDatabase {
    #[uniffi::constructor]
    pub fn open(db_path: String) -> Result<Arc<Self>, FirstProofError> {
        db::Database::open(db_path)
            .map(|inner| Arc::new(Self { inner }))
            .map_err(|e| FirstProofError::DatabaseError {
                reason: e.to_string(),
            })
    }

    pub fn index_folder(&self, folder_path: String) -> u32 {
        self.inner.index_folder(folder_path).unwrap_or(0)
    }

    pub fn index_folder_with_progress(
        &self,
        folder_path: String,
        progress: Option<Box<dyn IndexProgressCallback>>,
    ) -> u32 {
        let progress_fn = progress.as_ref().map(|cb| {
            move |completed: u32, total: u32, phase: &str| {
                cb.on_progress(completed, total, phase.to_string());
            }
        });
        let progress_ref: Option<&(dyn Fn(u32, u32, &str) + Sync)> = match &progress_fn {
            Some(f) => Some(f),
            None => None,
        };
        self.inner
            .index_folder_with_progress(folder_path, progress_ref)
            .unwrap_or(0)
    }

    pub fn get_stale_photo_count(&self) -> u32 {
        self.inner.get_stale_photo_count().unwrap_or(0)
    }

    pub fn get_photo(&self, file_path: String) -> Option<PhotoRecord> {
        self.inner.get_photo(&file_path).ok().flatten()
    }

    pub fn get_all_photos(&self) -> Vec<PhotoRecord> {
        self.inner.get_all_photos().unwrap_or_default()
    }

    pub fn get_master_photos(&self) -> Vec<PhotoRecord> {
        let photos = self.inner.get_all_photos().unwrap_or_default();
        self.inner.filter_derivative_records(photos)
    }

    pub fn get_camera_counts(&self, raw_only: bool) -> Vec<CameraCountRecord> {
        self.inner.get_camera_counts(raw_only).unwrap_or_default()
    }

    pub fn list_albums(&self) -> Vec<AlbumRecord> {
        self.inner.list_albums().unwrap_or_default()
    }

    pub fn create_album(&self, name: String, description: Option<String>) -> Result<AlbumRecord, FirstProofError> {
        self.inner
            .create_album(&name, description.as_deref())
            .map_err(|reason| FirstProofError::DatabaseError { reason })
    }

    pub fn update_album(
        &self,
        album_id: i64,
        name: String,
        description: Option<String>,
    ) -> Result<AlbumRecord, FirstProofError> {
        self.inner
            .update_album(album_id, &name, description.as_deref())
            .map_err(|reason| FirstProofError::DatabaseError { reason })
    }

    pub fn delete_album(&self, album_id: i64) -> Result<(), FirstProofError> {
        self.inner
            .delete_album(album_id)
            .map_err(|reason| FirstProofError::DatabaseError { reason })
    }

    pub fn add_photos_to_album(&self, album_id: i64, file_paths: Vec<String>) -> Result<u32, FirstProofError> {
        self.inner
            .add_photos_to_album(album_id, &file_paths)
            .map_err(|reason| FirstProofError::DatabaseError { reason })
    }

    pub fn remove_photos_from_album(&self, album_id: i64, file_paths: Vec<String>) -> Result<u32, FirstProofError> {
        self.inner
            .remove_photos_from_album(album_id, &file_paths)
            .map_err(|reason| FirstProofError::DatabaseError { reason })
    }

    pub fn reorder_album_photos(&self, album_id: i64, ordered_file_paths: Vec<String>) -> Result<(), FirstProofError> {
        self.inner
            .reorder_album_photos(album_id, &ordered_file_paths)
            .map_err(|reason| FirstProofError::DatabaseError { reason })
    }

    pub fn reset_album_sequence(
        &self,
        album_id: i64,
        sort_order: CatalogSortOrder,
    ) -> Result<Vec<PhotoRecord>, FirstProofError> {
        self.inner
            .reset_album_sequence(album_id, sort_order)
            .map_err(|reason| FirstProofError::DatabaseError { reason })
    }

    pub fn get_album_photos(&self, album_id: i64) -> Vec<PhotoRecord> {
        self.inner.get_album_photos(album_id).unwrap_or_default()
    }

    pub fn get_album_photo_paths(&self, album_id: i64) -> Vec<String> {
        self.inner.get_album_photo_paths(album_id).unwrap_or_default()
    }

    pub fn get_distinct_lenses(&self) -> Vec<String> {
        self.inner.get_distinct_lenses().unwrap_or_default()
    }

    pub fn list_smart_albums(&self) -> Vec<SmartAlbumRecord> {
        self.inner.list_smart_albums().unwrap_or_default()
    }

    pub fn save_smart_album(
        &self,
        id: Option<i64>,
        name: String,
        query: SmartAlbumQuery,
    ) -> Result<SmartAlbumRecord, FirstProofError> {
        self.inner
            .save_smart_album(id, &name, &query)
            .map_err(|reason| FirstProofError::DatabaseError { reason })
    }

    pub fn delete_smart_album(&self, smart_album_id: i64) -> Result<(), FirstProofError> {
        self.inner
            .delete_smart_album(smart_album_id)
            .map_err(|reason| FirstProofError::DatabaseError { reason })
    }

    pub fn count_smart_album_matches(&self, query: SmartAlbumQuery, raw_only: bool) -> u32 {
        self.inner
            .count_smart_album_matches(&query, raw_only)
            .unwrap_or(0)
    }

    pub fn query_smart_album(
        &self,
        query: SmartAlbumQuery,
        raw_only: bool,
        sort_order: CatalogSortOrder,
    ) -> Vec<PhotoRecord> {
        self.inner
            .query_smart_album(&query, raw_only, sort_order)
            .unwrap_or_default()
    }

    pub fn update_rating_status(&self, file_path: String, rating: Option<i32>, status: String) -> bool {
        self.inner
            .update_rating_status(&file_path, rating, &status)
            .unwrap_or(false)
    }

    pub fn update_photo_metadata(
        &self,
        file_path: String,
        title: Option<String>,
        description: Option<String>,
        creator: Option<String>,
        copyright: Option<String>,
        keywords: Option<String>,
    ) -> bool {
        self.inner
            .update_photo_metadata(
                &file_path,
                title.as_deref(),
                description.as_deref(),
                creator.as_deref(),
                copyright.as_deref(),
                keywords.as_deref(),
            )
            .unwrap_or(false)
    }

    pub fn update_rating_status_batch(
        &self,
        file_paths: Vec<String>,
        rating: Option<i32>,
        update_rating: bool,
        status: Option<String>,
    ) -> u32 {
        self.inner
            .update_rating_status_batch(&file_paths, rating, update_rating, status.as_deref())
            .unwrap_or(0)
    }

    pub fn export_portable_package(
        &self,
        source_photo_paths: Vec<String>,
        destination_folder: String,
        move_files: bool,
    ) -> Result<ExportPackageReport, FirstProofError> {
        self.inner
            .export_portable_package(&source_photo_paths, &destination_folder, move_files)
            .map(Into::into)
            .map_err(|e| FirstProofError::DatabaseError { reason: e })
    }

    pub fn import_to_library(
        &self,
        source_paths_or_folders: Vec<String>,
        destination_folder: String,
        options: ImportOptionsRecord,
        progress: Option<Box<dyn ImportProgressCallback>>,
    ) -> Result<ImportReportRecord, FirstProofError> {
        let opts: db::ImportOptions = options.into();
        let progress_fn = progress.as_ref().map(|cb| {
            move |curr: u32, tot: u32, file: &str| {
                cb.on_progress(curr, tot, file.to_string());
            }
        });
        let progress_ref: Option<&(dyn Fn(u32, u32, &str) + Sync)> = match &progress_fn {
            Some(f) => Some(f),
            None => None,
        };
        self.inner
            .import_to_library(&source_paths_or_folders, &destination_folder, &opts, progress_ref)
            .map(Into::into)
            .map_err(|e| FirstProofError::DatabaseError { reason: e })
    }

    pub fn delete_photos(&self, file_paths: Vec<String>) -> u32 {
        self.inner.delete_photos(&file_paths).unwrap_or(0) as u32
    }

    pub fn find_duplicate_clusters(&self) -> Vec<DuplicateClusterRecord> {
        let photos = self.inner.get_all_photos().unwrap_or_default();
        db::Database::find_duplicate_clusters_in_memory(photos)
            .into_iter()
            .map(|c| DuplicateClusterRecord {
                original: c.original,
                duplicates: c.duplicates,
            })
            .collect()
    }

    pub fn close(&self) {
        self.inner.checkpoint_and_close();
    }
}


#[uniffi::export]
pub fn filter_derivative_clones(photos: Vec<PhotoRecord>) -> Vec<PhotoRecord> {
    if photos.len() <= 1 {
        return photos;
    }
    db::Database::filter_derivative_records_in_memory(photos)
}

#[uniffi::export]
pub fn is_raw_file_path(path: String) -> bool {
    firstproof_engine::is_raw_file_path(&path)
}

#[uniffi::export]
pub fn format_camera_display_name(make: Option<String>, model: Option<String>) -> Option<String> {
    firstproof_engine::format_camera_display_name(make.as_deref(), model.as_deref())
}

#[uniffi::export]
pub fn compute_camera_counts(photos: Vec<PhotoRecord>, raw_only: bool) -> Vec<CameraCountRecord> {
    firstproof_engine::aggregate_camera_counts(
        photos
            .iter()
            .filter(|p| !raw_only || firstproof_engine::is_raw_file_path(&p.file_path))
            .map(|p| (p.camera_make.as_deref(), p.camera_model.as_deref())),
    )
}

#[uniffi::export]
pub fn filter_catalog_photos(
    photos: Vec<PhotoRecord>,
    rating_filter: Option<i32>,
    status_filter: Option<String>,
    camera_filter: Option<String>,
    raw_only: bool,
) -> Vec<PhotoRecord> {
    photos
        .into_iter()
        .filter(|photo| {
            if raw_only && !firstproof_engine::is_raw_file_path(&photo.file_path) {
                return false;
            }
            if let Some(rating) = rating_filter {
                if photo.rating != Some(rating) {
                    return false;
                }
            }
            if let Some(ref status) = status_filter {
                if &photo.status != status {
                    return false;
                }
            }
            if let Some(ref camera) = camera_filter {
                let formatted = firstproof_engine::format_camera_display_name(
                    photo.camera_make.as_deref(),
                    photo.camera_model.as_deref(),
                );
                if formatted.as_deref() != Some(camera.as_str()) {
                    return false;
                }
            }
            true
        })
        .collect()
}

#[uniffi::export]
pub fn sort_catalog_photos(
    photos: Vec<PhotoRecord>,
    sort_order: CatalogSortOrder,
    custom_order_paths: Vec<String>,
) -> Vec<PhotoRecord> {
    let mut records = photos;
    db::sort_photo_records(&mut records, sort_order, &custom_order_paths);
    records
}

#[uniffi::export]
pub fn reorder_sequence_paths(
    current_order: Vec<String>,
    moving_paths: Vec<String>,
    insertion_index: u32,
) -> Vec<String> {
    firstproof_engine::reorder_sequence_paths(&current_order, &moving_paths, insertion_index as usize)
}

#[derive(uniffi::Record, Clone, Debug)]
pub struct DuplicateClusterRecord {
    pub original: PhotoRecord,
    pub duplicates: Vec<PhotoRecord>,
}

#[uniffi::export]
pub fn find_duplicate_clusters(photos: Vec<PhotoRecord>) -> Vec<DuplicateClusterRecord> {
    if photos.len() <= 1 {
        return Vec::new();
    }
    db::Database::find_duplicate_clusters_in_memory(photos)
        .into_iter()
        .map(|c| DuplicateClusterRecord {
            original: c.original,
            duplicates: c.duplicates,
        })
        .collect()
}

#[uniffi::export]
pub fn normalize_stem(stem: String) -> String {
    db::normalize_stem(&stem)
}

