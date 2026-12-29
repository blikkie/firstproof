use std::collections::HashMap;
use std::path::PathBuf;

use firstproof_app_core::{
    DarkroomSession, LibraryFilter, LibrarySession, ViewportController, WorkspacePreferences,
    WorkspaceScope,
};
use firstproof_core::db::Database;
use firstproof_core::proof::ProofIntent;
use firstproof_engine::catalog::{AlbumRecord, SmartAlbumRecord};
use firstproof_engine::EditSettings;

use crate::color_mgmt::LinuxColorProfileState;
use crate::devices::DetectedDevice;
use crate::io::{LoadedPhoto, PhotoPixels};
use std::sync::Arc;
use crate::photo_cache::PhotoPreloadCache;
use crate::platform::LinuxPlatformHost;
use crate::renderer::ActiveViewportRenderer;
use crate::thumbnails::ThumbnailManager;
use crate::widgets::MetadataEditPayload;
use crate::workspace::{load_workspace_preferences, resolve_main_library_dir};
use firstproof_app_core::PlatformHost;

/// Primary workspace view mode inside `stage_stack`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewMode {
    Empty,
    Grid,
    Detail,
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
    pub renderer: Option<ActiveViewportRenderer>,
    pub hdr_enabled: bool,
    pub last_uploaded_curves: Option<EditSettings>,
    pub last_uploaded_lut: Option<(String, f32)>,
    pub last_uploaded_proof_key: Option<String>,
    pub soft_proof_enabled: bool,
    pub gamut_warning_enabled: bool,
    pub soft_proof_profile_id: String,
    pub soft_proof_intent: ProofIntent,
    pub soft_proof_lut: Option<(String, ProofIntent, u32, Vec<u8>)>,
    pub soft_proof_request_id: u64,
    pub stage2b_request_id: u64,
    pub stage2b_active_key: Option<String>,
    pub stage2b_cache: Vec<(String, u32, u32, Arc<PhotoPixels>)>,
    pub pending_gpu_upload: bool,
    pub phys_width: i32,
    pub phys_height: i32,
    pub thumbnails: ThumbnailManager,
    pub photo_cache: PhotoPreloadCache,
    pub workspace_prefs: WorkspacePreferences,
    pub workspace_scope: WorkspaceScope,
    pub main_library_path: PathBuf,
    pub import_in_progress: bool,
    pub print_in_progress: bool,
    pub clipping_overlay_active: bool,
    pub ignore_scrub_until_release: bool,
    pub iptc_overrides: HashMap<String, MetadataEditPayload>,
}

impl DarkroomAppState {
    pub fn new() -> Self {
        let host = LinuxPlatformHost::from_env();
        let workspace_prefs = load_workspace_preferences(&host);
        let main_library_path = resolve_main_library_dir(&workspace_prefs);
        let workspace_scope = workspace_prefs.startup_scope();
        let mut library = LibrarySession::new();
        library.set_sort_order(workspace_prefs.sort_order);
        library.set_filter(LibraryFilter {
            raw_only: workspace_prefs.raw_only,
            hide_derivatives: workspace_prefs.hide_derivatives,
            ..LibraryFilter::default()
        });
        let thumb_cache_dir = PathBuf::from(&host.storage_paths().cache_dir).join("thumbnails");
        let default_proof_profile_id = if workspace_prefs.default_proof_profile_id.trim().is_empty() {
            "builtin:srgb".to_string()
        } else {
            workspace_prefs.default_proof_profile_id.clone()
        };
        let default_proof_intent = match workspace_prefs.default_proof_intent.as_str() {
            "perceptual" => ProofIntent::Perceptual,
            "absolute_colorimetric" => ProofIntent::AbsoluteColorimetric,
            _ => ProofIntent::RelativeColorimetric,
        };
        Self {
            session: DarkroomSession::new(),
            viewport: ViewportController::new(),
            library,
            host,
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
            hdr_enabled: false,
            last_uploaded_curves: None,
            last_uploaded_lut: None,
            last_uploaded_proof_key: None,
            soft_proof_enabled: false,
            gamut_warning_enabled: false,
            soft_proof_profile_id: default_proof_profile_id,
            soft_proof_intent: default_proof_intent,
            soft_proof_lut: None,
            soft_proof_request_id: 0,
            stage2b_request_id: 0,
            stage2b_active_key: None,
            stage2b_cache: Vec::new(),
            pending_gpu_upload: false,
            phys_width: 1,
            phys_height: 1,
            thumbnails: ThumbnailManager::with_disk_cache(360, thumb_cache_dir),
            photo_cache: PhotoPreloadCache::default(),
            workspace_prefs,
            workspace_scope,
            main_library_path,
            import_in_progress: false,
            print_in_progress: false,
            clipping_overlay_active: false,
            ignore_scrub_until_release: false,
            iptc_overrides: HashMap::new(),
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
