use crate::*;
use std::path::Path;

#[derive(uniffi::Record, Clone, Debug)]
pub struct BatchExportItemRecord {
    pub input_path: String,
    pub output_path: String,
    pub edits: EditSettings,
    pub lens_coeffs: Option<LensCorrectionCoefficientsRecord>,
    pub quality: u32,
    pub max_dimension: Option<u32>,
    pub color_space: ExportColorSpace,
    pub rendering_intent: ExportRenderingIntent,
    pub ultra_hdr: bool,
    pub demosaic_quality: Option<DemosaicQuality>,
    pub render_tier: Option<RenderTier>,
}

#[derive(uniffi::Record, Clone, Debug)]
pub struct BatchExportResultRecord {
    pub input_path: String,
    pub output_path: String,
    pub success: bool,
    pub error_message: Option<String>,
}


#[uniffi::export]
pub fn export_photo(
    input_path: String,
    output_path: String,
    edits: EditSettings,
    lens_coeffs: Option<LensCorrectionCoefficientsRecord>,
    quality: u32,
    max_dimension: Option<u32>,
    color_space: Option<ExportColorSpace>,
    rendering_intent: Option<ExportRenderingIntent>,
    ultra_hdr: Option<bool>,
    demosaic_quality: Option<DemosaicQuality>,
    render_tier: Option<RenderTier>,
) -> bool {
    let cs = color_space.unwrap_or_default();
    let ri = rendering_intent.unwrap_or_default();
    let uhdr = ultra_hdr.unwrap_or(false);
    let dq = demosaic_quality.unwrap_or_default();
    let rt = render_tier.unwrap_or(RenderTier::ArchivalExport);
    
    match export::export_photo_file_advanced(
        &input_path,
        &output_path,
        &edits,
        lens_coeffs.as_ref(),
        quality as u8,
        max_dimension,
        cs,
        ri,
        uhdr,
        dq,
        rt,
    ) {
        Ok(_) => true,
        Err(e) => {
            eprintln!("Export error for {}: {}", input_path, e);
            false
        }
    }
}

#[uniffi::export]
pub fn export_batch_photos(
    items: Vec<BatchExportItemRecord>,
) -> Vec<BatchExportResultRecord> {
    export::export_batch_photos(items)
}


#[derive(uniffi::Record, Clone, Debug)]
pub struct ImportOptionsRecord {
    pub move_files: bool,
    pub consolidate_sidecars: bool,
    pub deduplicate_raw_over_jpeg: bool,
    pub skip_duplicates: bool,
    pub verify_checksum: bool,
    pub subfolder_name: Option<String>,
    pub convert_to_dng: bool,
    pub consolidate_duplicates: bool,
}

impl From<ImportOptionsRecord> for db::ImportOptions {
    fn from(r: ImportOptionsRecord) -> Self {
        Self {
            move_files: r.move_files,
            consolidate_sidecars: r.consolidate_sidecars,
            deduplicate_raw_over_jpeg: r.deduplicate_raw_over_jpeg,
            skip_duplicates: r.skip_duplicates,
            verify_checksum: r.verify_checksum,
            subfolder_name: r.subfolder_name,
            convert_to_dng: r.convert_to_dng,
            consolidate_duplicates: r.consolidate_duplicates,
        }
    }
}

#[derive(uniffi::Record, Clone, Debug)]
pub struct ImportReportRecord {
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
    pub reclaimed_duplicate_count: u32,
    pub reclaimed_duplicate_bytes: u64,
    pub verified_duplicate_targets: Vec<db::VerifiedDuplicateTarget>,
    pub transferred_photos: Vec<db::TransferredPhotoRecord>,
}

impl From<db::ImportReport> for ImportReportRecord {
    fn from(r: db::ImportReport) -> Self {
        Self {
            total_found: r.total_found,
            imported_count: r.imported_count,
            skipped_duplicates: r.skipped_duplicates,
            raw_over_jpeg_suppressed: r.raw_over_jpeg_suppressed,
            duplicate_clones_suppressed: r.duplicate_clones_suppressed,
            consolidated_sidecars: r.consolidated_sidecars,
            error_count: r.error_count,
            destination_catalog_path: r.destination_catalog_path,
            error_messages: r.error_messages,
            dng_converted_count: r.dng_converted_count,
            reclaimed_duplicate_count: r.reclaimed_duplicate_count,
            reclaimed_duplicate_bytes: r.reclaimed_duplicate_bytes,
            verified_duplicate_targets: r.verified_duplicate_targets,
            transferred_photos: r.transferred_photos,
        }
    }
}

#[derive(uniffi::Record, Clone, Debug)]
pub struct ExportPackageReport {
    pub total_requested: u32,
    pub exported_count: u32,
    pub error_count: u32,
    pub destination_catalog_path: String,
    pub error_messages: Vec<String>,
    pub transferred_photos: Vec<db::TransferredPhotoRecord>,
}

impl From<db::ExportPackageStats> for ExportPackageReport {
    fn from(s: db::ExportPackageStats) -> Self {
        Self {
            total_requested: s.total_requested,
            exported_count: s.exported_count,
            error_count: s.error_count,
            destination_catalog_path: s.destination_catalog_path,
            error_messages: s.error_messages,
            transferred_photos: s.transferred_photos,
        }
    }
}


#[uniffi::export(callback_interface)]
pub trait ImportProgressCallback: Send + Sync + std::fmt::Debug {
    fn on_progress(&self, current: u32, total: u32, current_file: String);
}

#[uniffi::export]
pub fn import_to_library(
    source_paths_or_folders: Vec<String>,
    destination_folder: String,
    options: ImportOptionsRecord,
    progress: Option<Box<dyn ImportProgressCallback>>,
) -> Result<ImportReportRecord, FirstProofError> {
    let progress_fn = progress.as_ref().map(|cb| {
        move |curr: u32, tot: u32, file: &str| {
            cb.on_progress(curr, tot, file.to_string());
        }
    });
    let progress_ref: Option<&(dyn Fn(u32, u32, &str) + Sync)> = match &progress_fn {
        Some(f) => Some(f),
        None => None,
    };
    if let Some(first_path) = source_paths_or_folders.first() {
        let p = Path::new(first_path);
        let parent = if p.is_dir() { Some(p) } else { p.parent() };
        if let Some(parent_dir) = parent {
            let cat_path = db::Database::resolve_catalog_path(parent_dir, true);
            if let Ok(db) = db::Database::open(&cat_path) {
                let opts: db::ImportOptions = options.into();
                return db
                    .import_to_library(&source_paths_or_folders, &destination_folder, &opts, progress_ref)
                    .map(Into::into)
                    .map_err(|e| FirstProofError::DatabaseError { reason: e });
            }
        }
    }
    let temp_db = db::Database::open_in_memory()
        .map_err(|e| FirstProofError::DatabaseError { reason: e.to_string() })?;
    let opts: db::ImportOptions = options.into();
    temp_db
        .import_to_library(&source_paths_or_folders, &destination_folder, &opts, progress_ref)
        .map(Into::into)
        .map_err(|e| FirstProofError::DatabaseError { reason: e })
}

#[derive(uniffi::Record, Clone, Debug)]
pub struct DngConvertOptionsRecord {
    pub output_path: Option<String>,
    pub delete_original: bool,
    pub verify: bool,
}

#[derive(uniffi::Record, Clone, Debug)]
pub struct DngConvertReportRecord {
    pub source_path: String,
    pub dng_path: String,
    pub source_size_bytes: u64,
    pub dng_size_bytes: u64,
    pub compression_ratio: f32,
    pub verification_passed: bool,
    pub deleted_original: bool,
    pub already_existed: bool,
    pub elapsed_ms: f64,
}

impl From<crate::dng::DngConvertReport> for DngConvertReportRecord {
    fn from(r: crate::dng::DngConvertReport) -> Self {
        Self {
            source_path: r.source_path.to_string_lossy().to_string(),
            dng_path: r.dng_path.to_string_lossy().to_string(),
            source_size_bytes: r.source_size_bytes,
            dng_size_bytes: r.dng_size_bytes,
            compression_ratio: r.compression_ratio,
            verification_passed: r.verification_passed,
            deleted_original: r.deleted_original,
            already_existed: r.already_existed,
            elapsed_ms: r.elapsed_ms,
        }
    }
}

#[derive(uniffi::Record, Clone, Debug)]
pub struct DngBatchReportRecord {
    pub total_requested: u32,
    pub converted_count: u32,
    pub reconciled_existing_count: u32,
    pub skipped_count: u32,
    pub failed_count: u32,
    pub total_source_bytes: u64,
    pub total_dng_bytes: u64,
    pub space_reclaimed_bytes: u64,
    pub reports: Vec<DngConvertReportRecord>,
    pub error_messages: Vec<String>,
}

impl From<db::DngBatchReport> for DngBatchReportRecord {
    fn from(r: db::DngBatchReport) -> Self {
        Self {
            total_requested: r.total_requested,
            converted_count: r.converted_count,
            reconciled_existing_count: r.reconciled_existing_count,
            skipped_count: r.skipped_count,
            failed_count: r.failed_count,
            total_source_bytes: r.total_source_bytes,
            total_dng_bytes: r.total_dng_bytes,
            space_reclaimed_bytes: r.space_reclaimed_bytes,
            reports: r.reports.into_iter().map(Into::into).collect(),
            error_messages: r.error_messages,
        }
    }
}

#[uniffi::export(callback_interface)]
pub trait DngProgressCallback: Send + Sync + std::fmt::Debug {
    fn on_progress(&self, current: u32, total: u32, current_file: String);
}

#[uniffi::export]
pub fn convert_raw_to_dng(
    input_path: String,
    options: DngConvertOptionsRecord,
) -> Result<DngConvertReportRecord, FirstProofError> {
    let opts = crate::dng::DngConvertOptions {
        output_path: options.output_path.map(std::path::PathBuf::from),
        delete_original: options.delete_original,
        verify: options.verify,
        quiet: true,
    };
    crate::dng::convert_raw_to_dng(input_path, &opts)
        .map(Into::into)
        .map_err(|e| FirstProofError::DngError { reason: e })
}

#[uniffi::export]
pub fn batch_convert_catalog_to_dng(
    catalog_folder: String,
    photo_paths: Vec<String>,
    delete_original: bool,
    progress: Option<Box<dyn DngProgressCallback>>,
) -> Result<DngBatchReportRecord, FirstProofError> {
    let progress_fn = progress.as_ref().map(|cb| {
        move |curr: u32, tot: u32, file: &str| {
            cb.on_progress(curr, tot, file.to_string());
        }
    });
    let progress_ref: Option<&(dyn Fn(u32, u32, &str) + Sync)> = match &progress_fn {
        Some(f) => Some(f),
        None => None,
    };
    db::Database::batch_convert_catalog_to_dng(
        catalog_folder,
        &photo_paths,
        delete_original,
        progress_ref,
    )
    .map(Into::into)
    .map_err(|e| FirstProofError::DngError { reason: e })
}

#[uniffi::export]
pub fn export_portable_package(
    source_photo_paths: Vec<String>,
    destination_folder: String,
    move_files: bool,
) -> Result<ExportPackageReport, FirstProofError> {
    if let Some(first_path) = source_photo_paths.first() {
        if let Some(parent) = Path::new(first_path).parent() {
            let cat_path = db::Database::resolve_catalog_path(parent, true);
            if let Ok(db) = db::Database::open(&cat_path) {
                return db
                    .export_portable_package(&source_photo_paths, &destination_folder, move_files)
                    .map(Into::into)
                    .map_err(|e| FirstProofError::DatabaseError { reason: e });
            }
        }
    }
    let temp_db = db::Database::open_in_memory()
        .map_err(|e| FirstProofError::DatabaseError { reason: e.to_string() })?;
    temp_db
        .export_portable_package(&source_photo_paths, &destination_folder, move_files)
        .map(Into::into)
        .map_err(|e| FirstProofError::DatabaseError { reason: e })
}

#[uniffi::export]
pub fn resolve_catalog_path(folder_path: String, portable: bool) -> String {
    db::Database::resolve_catalog_path(folder_path, portable)
        .to_string_lossy()
        .into_owned()
}

#[uniffi::export]
pub fn prune_catalog_paths(
    folder_path: String,
    file_paths: Vec<String>,
) -> Result<u32, FirstProofError> {
    db::Database::prune_catalog_paths(&folder_path, &file_paths)
        .map_err(|reason| FirstProofError::DatabaseError { reason })
}

pub use crate::trash::{DrainedFolderEvaluation, PlannedTrashTarget, TrashTargetSpec};

#[uniffi::export]
pub fn companion_sidecar_paths(master_path: String) -> Vec<String> {
    crate::trash::companion_sidecar_paths(Path::new(&master_path))
        .into_iter()
        .map(|p| p.to_string_lossy().into_owned())
        .collect()
}

#[uniffi::export]
pub fn plan_trash_targets(targets: Vec<TrashTargetSpec>) -> Vec<PlannedTrashTarget> {
    crate::trash::plan_trash_targets(&targets)
}

#[uniffi::export]
pub fn evaluate_folder_for_trash_after_consolidation(
    folder_path: String,
    destination_folder: String,
) -> DrainedFolderEvaluation {
    crate::trash::evaluate_folder_for_trash_after_consolidation(
        Path::new(&folder_path),
        Path::new(&destination_folder),
    )
}

