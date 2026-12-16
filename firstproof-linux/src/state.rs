use std::path::PathBuf;

use firstproof_app_core::{DarkroomSession, LibrarySession, ViewportController};
use firstproof_core::db::Database;
use firstproof_engine::catalog::{AlbumRecord, SmartAlbumRecord};
use firstproof_engine::EditSettings;

use crate::color_mgmt::LinuxColorProfileState;
use crate::devices::DetectedDevice;
use crate::io::LoadedPhoto;
use crate::platform::LinuxPlatformHost;
use crate::renderer::GlDarkroomRenderer;
use crate::thumbnails::ThumbnailManager;

/// Primary workspace view mode inside `stage_stack`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewMode {
    Empty,
    Grid,
    Loupe,
}

/// Shared mutable darkroom + library state owned on the main GTK thread.
pub struct DarkroomAppState {
    pub session: DarkroomSession,
    pub viewport: ViewportController,
    pub library: LibrarySession,
    pub host: LinuxPlatformHost,
    pub color_state: LinuxColorProfileState,
    pub db: Option<Database>,
    pub folder_root: Option<PathBuf>,
    pub albums: Vec<AlbumRecord>,
    pub smart_albums: Vec<SmartAlbumRecord>,
    pub devices: Vec<DetectedDevice>,
    pub view_mode: ViewMode,
    pub active_photo: Option<LoadedPhoto>,
    pub load_request_id: u64,
    pub folder_request_id: u64,
    pub renderer: Option<GlDarkroomRenderer>,
    pub last_uploaded_curves: Option<EditSettings>,
    pub pending_gpu_upload: bool,
    pub phys_width: i32,
    pub phys_height: i32,
    pub thumbnails: ThumbnailManager,
}

impl DarkroomAppState {
    pub fn new() -> Self {
        Self {
            session: DarkroomSession::new(),
            viewport: ViewportController::new(),
            library: LibrarySession::new(),
            host: LinuxPlatformHost::from_env(),
            color_state: LinuxColorProfileState::default(),
            db: None,
            folder_root: None,
            albums: Vec::new(),
            smart_albums: Vec::new(),
            devices: Vec::new(),
            view_mode: ViewMode::Empty,
            active_photo: None,
            load_request_id: 0,
            folder_request_id: 0,
            renderer: None,
            last_uploaded_curves: None,
            pending_gpu_upload: false,
            phys_width: 1,
            phys_height: 1,
            thumbnails: ThumbnailManager::new(360),
        }
    }

    pub fn image_dimensions(&self) -> (f64, f64) {
        match &self.active_photo {
            Some(p) => (p.width.max(1) as f64, p.height.max(1) as f64),
            None => (1.0, 1.0),
        }
    }
}

impl Default for DarkroomAppState {
    fn default() -> Self {
        Self::new()
    }
}
