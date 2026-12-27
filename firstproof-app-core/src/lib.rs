#[cfg(feature = "uniffi")]
uniffi::setup_scaffolding!("firstproof_app_core");

pub mod darkroom;
pub mod darkroom_math;
pub mod library;
pub mod platform;
pub mod storage;
pub mod viewport;
pub mod workspace;

#[cfg(test)]
mod tests;

pub use darkroom::{DarkroomSession, SliderScrubResult, UndoEntry};
pub use darkroom_math::{
    compute_print_fit_rect, ensure_pdf_extension, ev_zone_readout, hit_test_curve_point,
    hue_sat_to_wheel_xy, insert_curve_point, is_landscape_after_edits, move_curve_point,
    remove_curve_point, resolve_soft_proof_toggles, suggest_print_pdf_basename,
    suggest_print_pdf_path, wheel_xy_to_hue_sat, SplitToningPreset, SPLIT_TONING_PRESETS,
};
pub use library::{
    compute_sidebar_counts, BatchCullOutcome, CatalogUndoEntry, CatalogUndoOutcome,
    CatalogUndoPayload, GridDiff, GridDirection, LibraryFilter, LibraryPhotoItem, LibraryScope,
    LibrarySession, RatingTransition, SequenceBlock, SidebarCounts, StatusTransition,
    MAX_CATALOG_HISTORY,
};
pub use platform::{AlbumPositionEntry, AppEffect, DisplayColorInfo, PlatformHost};
pub use storage::{portable_catalog_path, resolve_storage_paths, StorageEnv, StoragePaths, TargetOs};
pub use viewport::{
    effective_display_dimensions, CanvasPoint, CanvasRect, CropHandle, OverlayPrimitives,
    ViewportCameraState, ViewportController, ViewportCursorHint, ViewportTool,
};
pub use workspace::{WorkspacePreferences, WorkspaceScope};
