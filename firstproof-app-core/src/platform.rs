use crate::storage::StoragePaths;
use serde::{Deserialize, Serialize};

#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AlbumPositionEntry {
    pub photo_id: String,
    pub position: u32,
}

#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AppEffect {
    ScheduleXmpSave {
        photo_id: String,
    },
    InvalidateThumbnail {
        photo_id: String,
    },
    PrefetchRawPreview {
        photo_ids: Vec<String>,
    },
    PersistBatchRating {
        photo_ids: Vec<String>,
        rating: i32,
    },
    PersistBatchStatus {
        photo_ids: Vec<String>,
        status: String,
    },
    PersistAlbumSequence {
        album_name: String,
        ordered_positions: Vec<AlbumPositionEntry>,
    },
    PickFolder,
    ShowNotification {
        title: String,
        body: String,
    },
    RequestPrint {
        photo_id: String,
    },
}

#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DisplayColorInfo {
    pub is_hdr_capable: bool,
    pub edr_headroom: f32,
    pub icc_profile_path: Option<String>,
}

impl Default for DisplayColorInfo {
    fn default() -> Self {
        Self {
            is_hdr_capable: false,
            edr_headroom: 1.0,
            icc_profile_path: None,
        }
    }
}

/// OS side-effect boundary implemented by native platform shells (Linux GTK4, macOS, Windows, Web).
pub trait PlatformHost {
    fn storage_paths(&self) -> StoragePaths;
    fn display_color_info(&self) -> DisplayColorInfo;
    fn handle_effects(&mut self, effects: &[AppEffect]);
}
