#[cfg(feature = "uniffi")]
uniffi::setup_scaffolding!("firstproof_app_core");

pub mod darkroom;
pub mod library;
pub mod platform;
pub mod storage;
pub mod viewport;
pub mod workspace;

#[cfg(test)]
mod tests;

pub use darkroom::{DarkroomSession, SliderScrubResult, UndoEntry};
pub use library::{
    BatchCullOutcome, GridDirection, GridDiff, LibraryFilter, LibraryPhotoItem, LibraryScope,
    LibrarySession, SequenceBlock, SidebarCounts,
};
pub use platform::{AlbumPositionEntry, AppEffect, DisplayColorInfo, PlatformHost};
pub use storage::{portable_catalog_path, resolve_storage_paths, StorageEnv, StoragePaths, TargetOs};
pub use viewport::{
    CanvasPoint, CanvasRect, CropHandle, OverlayPrimitives, ViewportCameraState,
    ViewportController, ViewportCursorHint, ViewportTool,
};
pub use workspace::{WorkspacePreferences, WorkspaceScope};
