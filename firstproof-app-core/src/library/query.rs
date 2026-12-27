use crate::platform::AppEffect;
use firstproof_engine::catalog::{
    aggregate_camera_counts, evaluate_smart_album_query, format_camera_display_name,
    is_raw_file_path, normalize_catalog_status, CameraCountRecord, CatalogSortOrder,
    CollectionMembership, SmartAlbumPhotoView, SmartAlbumQuery,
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
    #[serde(default)]
    pub camera_filter: Option<String>,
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
            camera_filter: None,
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

/// Computes aggregate sidebar counts (total, raw, picks, rejects, exact 1..5 stars, cameras).
pub fn compute_sidebar_counts(items: &[LibraryPhotoItem]) -> SidebarCounts {
    let mut counts = SidebarCounts::default();
    counts.total = items.len() as u32;
    for item in items {
        if item.is_raw {
            counts.raw_count += 1;
        }
        match normalize_catalog_status(&item.status) {
            "pick" => counts.picks += 1,
            "reject" => counts.rejects += 1,
            _ => {}
        }
        if (1..=5).contains(&item.rating) {
            counts.rating_1_to_5[(item.rating - 1) as usize] += 1;
        }
    }
    counts.cameras = aggregate_camera_counts(
        items
            .iter()
            .map(|i| (i.camera_make.as_deref(), i.camera_model.as_deref())),
    );
    counts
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
                .is_some_and(|f| f.eq_ignore_ascii_case(camera_name.as_str()))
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

#[cfg(test)]
mod tests {
    use super::{compute_sidebar_counts, LibraryFilter, LibraryPhotoItem, LibraryScope};
    use crate::library::LibrarySession;

    #[test]
    fn camera_filter_and_sidebar_counts_edge_cases() {
        let mut a = LibraryPhotoItem::from_path("/a.dng");
        a.rating = 5;
        a.status = "reject".to_string();
        a.camera_make = Some("Canon".to_string());
        a.camera_model = Some("EOS R5".to_string());

        let mut b = LibraryPhotoItem::from_path("/b.dng");
        b.rating = 3;
        b.status = "pick".to_string();
        b.camera_make = Some("Leica".to_string());
        b.camera_model = Some("M11".to_string());

        let mut c = LibraryPhotoItem::from_path("/c.dng");
        c.rating = 1;
        c.status = "unflagged".to_string();
        let items = vec![a, b, c];

        let counts = compute_sidebar_counts(&items);
        assert_eq!(counts.total, 3);
        assert_eq!(counts.picks, 1);
        assert_eq!(counts.rejects, 1);
        assert_eq!(counts.rating_1_to_5, vec![1, 0, 1, 0, 1]);

        let mut lib = LibrarySession::new();
        lib.set_photos(items);

        // Case-insensitive match and trimming.
        lib.set_filter(LibraryFilter {
            camera_filter: Some("  canon eos r5  ".to_string()),
            ..LibraryFilter::default()
        });
        assert_eq!(lib.visible_paths(), &["/a.dng"]);

        // Empty and whitespace-only camera_filter behave as unset.
        lib.set_filter(LibraryFilter {
            camera_filter: Some("".to_string()),
            ..LibraryFilter::default()
        });
        assert_eq!(lib.visible_paths().len(), 3);

        lib.set_filter(LibraryFilter {
            camera_filter: Some("   ".to_string()),
            ..LibraryFilter::default()
        });
        assert_eq!(lib.visible_paths().len(), 3);

        // Non-matching filter excludes items including those with missing camera metadata.
        lib.set_filter(LibraryFilter {
            camera_filter: Some("Nikon Z8".to_string()),
            ..LibraryFilter::default()
        });
        assert!(lib.visible_paths().is_empty());

        // LibraryScope::Camera matches case-insensitively like camera_filter.
        lib.set_filter(LibraryFilter::default());
        lib.set_scope(LibraryScope::Camera {
            camera_name: "leica m11".to_string(),
        });
        assert_eq!(lib.visible_paths(), &["/b.dng"]);
    }

    #[test]
    fn count_smart_album_matches_ignores_active_display_filters() {
        use firstproof_engine::catalog::{MatchMode, NumericOp, PredicateRule, SmartAlbumQuery};

        let mut a = LibraryPhotoItem::from_path("/a.dng");
        a.rating = 5;
        a.status = "pick".to_string();
        let mut b = LibraryPhotoItem::from_path("/b.jpg");
        b.rating = 5;
        b.has_edits = true;
        let mut c = LibraryPhotoItem::from_path("/c.dng");
        c.rating = 2;

        let mut lib = LibrarySession::new();
        lib.set_photos(vec![a, b, c]);
        lib.set_filter(LibraryFilter {
            raw_only: true,
            status_filter: Some("reject".to_string()),
            ..LibraryFilter::default()
        });
        assert!(lib.visible_paths().is_empty());

        let five_star = SmartAlbumQuery {
            match_mode: MatchMode::All,
            rules: vec![PredicateRule::Rating {
                op: NumericOp::Eq,
                value: 5,
            }],
        };
        assert_eq!(lib.count_smart_album_matches(&five_star), 2);
        let edited = SmartAlbumQuery {
            match_mode: MatchMode::All,
            rules: vec![PredicateRule::HasEdits { value: true }],
        };
        assert_eq!(lib.count_smart_album_matches(&edited), 1);
    }
}
