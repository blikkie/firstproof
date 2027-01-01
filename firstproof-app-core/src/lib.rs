#[cfg(feature = "uniffi")]
uniffi::setup_scaffolding!("firstproof_app_core");

pub mod darkroom;
pub mod darkroom_math;
pub mod debug_ipc;
pub mod library;
pub mod platform;
pub mod shortcuts;
pub mod storage;
pub mod viewport;
pub mod workflows;
pub mod workspace;

#[cfg(test)]
mod tests;

pub use darkroom::{DarkroomSession, SliderScrubResult, UndoEntry};
pub use debug_ipc::{
    apply_debug_edit_command_json, build_debug_state_snapshot_json,
    build_debug_state_snapshot_value, compute_reorder_block_reasons, sort_order_display_title,
    sort_order_key, DebugAlbumSummary, DebugEditCommandOutcome, DebugIndexingSummary,
    DebugLensSummary, DebugSmartAlbumSummary, DebugStateSnapshotInput,
};
pub use darkroom_math::{
    compute_print_fit_rect, delete_or_reset_curve_point, ensure_pdf_extension, ev_zone_readout,
    hit_test_curve_point, hue_sat_to_wheel_xy, hue_sat_to_wheel_xy_with_options,
    insert_curve_point, is_landscape_after_edits, move_curve_point, remove_curve_point,
    resolve_soft_proof_toggles, suggest_print_pdf_basename, suggest_print_pdf_path,
    wheel_xy_to_hue_sat, wheel_xy_to_hue_sat_with_options, SplitToningPreset,
    SPLIT_TONING_PRESETS,
};
pub use library::{
    align_tile_top_scroll_y, compute_sidebar_counts, grid_scroll_scope_key,
    resolve_restored_scroll_y, BatchCullOutcome, CatalogUndoEntry, CatalogUndoOutcome,
    CatalogUndoPayload, GridDiff, GridDirection, GridScrollMemory, LibraryFilter, LibraryPhotoItem,
    LibraryScope, LibrarySession, RatingTransition, SavedGridScroll, SequenceBlock, SidebarCounts,
    StatusTransition, MAX_CATALOG_HISTORY,
};
pub use platform::{AlbumPositionEntry, AppEffect, DisplayColorInfo, PlatformHost};
pub use shortcuts::{
    resolve_shortcut_action, resolve_undo_stack_target, ShortcutAction, ShortcutAppMode,
    ShortcutFocusContext, ShortcutKeyInput, ShortcutStatus, UndoStackTarget,
};
pub use storage::{portable_catalog_path, resolve_storage_paths, StorageEnv, StoragePaths, TargetOs};
pub use viewport::{
    effective_display_dimensions, CanvasPoint, CanvasRect, CropHandle, OverlayPrimitives,
    ViewportCameraState, ViewportController, ViewportCursorHint, ViewportTool,
};
pub use workflows::{
    classify_import_phase, format_gps_coordinates, format_import_eta, parse_gps_coordinates,
    DuplicateCandidate, DuplicateClusterSelection, DuplicateSelectionState,
};
pub use workspace::{
    cascade_lut_deletion, cascade_lut_rename, format_display_color_status, lut_matches_reference,
    WorkspacePreferences, WorkspaceScope, GRID_TILE_SIZE_DEFAULT, GRID_TILE_SIZE_MAX,
    GRID_TILE_SIZE_MIN,
};
