use crate::platform::AppEffect;
use firstproof_engine::catalog::{
    evaluate_smart_album_query, format_camera_display_name, is_raw_file_path, CameraCountRecord,
    CatalogSortOrder, CollectionMembership, SmartAlbumPhotoView, SmartAlbumQuery,
};
use serde::{Deserialize, Serialize};

#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LibraryPhotoItem {
    pub path: String,
    pub file_name: String,
    pub camera_make: Option<String>,
    pub camera_model: Option<String>,
    pub lens_model: Option<String>,
    pub focal_length: Option<f32>,
    pub taken_time: Option<i64>,
    pub keywords: Option<String>,
    pub rating: i32,
    pub status: String,
    pub has_edits: bool,
    pub album_memberships: Vec<CollectionMembership>,
    pub is_raw: bool,
    pub derivative_stem: Option<String>,
}

impl LibraryPhotoItem {
    pub fn from_path(path: impl Into<String>) -> Self {
        let path = path.into();
        let file_name = path
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or(&path)
            .to_string();
        let is_raw = is_raw_file_path(&path);
        Self {
            path,
            file_name,
            camera_make: None,
            camera_model: None,
            lens_model: None,
            focal_length: None,
            taken_time: None,
            keywords: None,
            rating: 0,
            status: "none".to_string(),
            has_edits: false,
            album_memberships: Vec::new(),
            is_raw,
            derivative_stem: None,
        }
    }
}

#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum LibraryScope {
    AllPhotos,
    Folder { path: String },
    ManualAlbum { name: String },
    SmartAlbum { id: i64, name: String, query: SmartAlbumQuery },
    Camera { camera_name: String },
}

#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LibraryFilter {
    pub min_rating: i32,
    #[serde(default)]
    pub exact_rating: Option<i32>,
    pub status_filter: Option<String>,
    pub raw_only: bool,
    pub search_query: String,
    pub hide_derivatives: bool,
}

impl Default for LibraryFilter {
    fn default() -> Self {
        Self {
            min_rating: 0,
            exact_rating: None,
            status_filter: None,
            raw_only: false,
            search_query: String::new(),
            hide_derivatives: true,
        }
    }
}

#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SidebarCounts {
    pub total: u32,
    pub raw_count: u32,
    pub picks: u32,
    pub rejects: u32,
    pub rating_1_to_5: Vec<u32>,
    pub cameras: Vec<CameraCountRecord>,
}

impl Default for SidebarCounts {
    fn default() -> Self {
        Self {
            total: 0,
            raw_count: 0,
            picks: 0,
            rejects: 0,
            rating_1_to_5: vec![0; 5],
            cameras: Vec::new(),
        }
    }
}

#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum GridDirection {
    Left,
    Right,
    Up,
    Down,
}

#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GridDiff {
    pub visible_count: u32,
    pub dirty_indices: Vec<u32>,
    pub full_reset: bool,
}

#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BatchCullOutcome {
    pub affected_paths: Vec<String>,
    pub dirty_indices: Vec<u32>,
    pub effects: Vec<AppEffect>,
}

#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SequenceBlock {
    Photo { path: String },
    TextParagraph { id: String, body: String },
}

pub(crate) fn parent_folder(path: &str) -> &str {
    match path.rfind(['/', '\\']) {
        Some(idx) => &path[..idx],
        None => "",
    }
}

pub(crate) fn file_stem(file_name: &str) -> &str {
    match file_name.rfind('.') {
        Some(idx) if idx > 0 => &file_name[..idx],
        _ => file_name,
    }
}

pub(crate) fn matches_scope(scope: &LibraryScope, item: &LibraryPhotoItem) -> bool {
    match scope {
        LibraryScope::AllPhotos => true,
        LibraryScope::Folder { path } => {
            let norm = path.trim_end_matches(['/', '\\']);
            parent_folder(&item.path) == norm
                || item.path.starts_with(&format!("{}/", norm))
                || item.path.starts_with(&format!("{}\\", norm))
        }
        LibraryScope::ManualAlbum { name } => item
            .album_memberships
            .iter()
            .any(|m| m.album_name == *name),
        LibraryScope::Camera { camera_name } => {
            format_camera_display_name(item.camera_make.as_deref(), item.camera_model.as_deref())
                .as_deref()
                == Some(camera_name.as_str())
        }
        LibraryScope::SmartAlbum { query, .. } => {
            let album_names: Vec<String> = item
                .album_memberships
                .iter()
                .map(|m| m.album_name.clone())
                .collect();
            let view = SmartAlbumPhotoView {
                file_path: &item.path,
                camera_make: item.camera_make.as_deref(),
                camera_model: item.camera_model.as_deref(),
                lens_model: item.lens_model.as_deref(),
                focal_length: item.focal_length,
                taken_time: item.taken_time,
                keywords: item.keywords.as_deref(),
                rating: Some(item.rating),
                status: &item.status,
                has_edits: item.has_edits,
                album_names: &album_names,
            };
            evaluate_smart_album_query(query, &view)
        }
    }
}

pub(crate) fn matches_search(item: &LibraryPhotoItem, search_lower: &str) -> bool {
    let contains =
        |opt: Option<&str>| opt.is_some_and(|s| s.to_ascii_lowercase().contains(search_lower));
    item.file_name.to_ascii_lowercase().contains(search_lower)
        || contains(item.camera_make.as_deref())
        || contains(item.camera_model.as_deref())
        || contains(item.lens_model.as_deref())
        || contains(item.keywords.as_deref())
}

pub(crate) fn sort_items(
    items: &mut Vec<&LibraryPhotoItem>,
    scope: &LibraryScope,
    sort_order: CatalogSortOrder,
) {
    match sort_order {
        CatalogSortOrder::DateNewest => items.sort_by(|a, b| {
            b.taken_time
                .cmp(&a.taken_time)
                .then_with(|| a.file_name.cmp(&b.file_name))
        }),
        CatalogSortOrder::DateOldest => items.sort_by(|a, b| {
            a.taken_time
                .cmp(&b.taken_time)
                .then_with(|| a.file_name.cmp(&b.file_name))
        }),
        CatalogSortOrder::FileName => items.sort_by(|a, b| a.file_name.cmp(&b.file_name)),
        CatalogSortOrder::RatingDescending => items.sort_by(|a, b| {
            b.rating
                .cmp(&a.rating)
                .then_with(|| b.taken_time.cmp(&a.taken_time))
                .then_with(|| a.file_name.cmp(&b.file_name))
        }),
        CatalogSortOrder::CustomSequence => {
            if let LibraryScope::ManualAlbum { name } = scope {
                let pos = |item: &LibraryPhotoItem| {
                    item.album_memberships
                        .iter()
                        .find(|m| m.album_name == *name)
                        .map_or(u32::MAX, |m| m.position)
                };
                items.sort_by(|a, b| pos(a).cmp(&pos(b)).then_with(|| a.path.cmp(&b.path)));
            } else {
                items.sort_by(|a, b| a.file_name.cmp(&b.file_name));
            }
        }
    }
}
