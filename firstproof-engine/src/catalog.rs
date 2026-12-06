use std::collections::{HashMap, HashSet};
use serde::{Deserialize, Serialize};

pub const RAW_SENSOR_EXTENSIONS: &[&str] = &[
    "cr2", "cr3", "nef", "arw", "dng", "orf", "rw2", "raf", "pef", "raw",
];

#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CameraCountRecord {
    pub camera_name: String,
    pub count: u32,
}

#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CollectionMembership {
    pub album_name: String,
    pub position: u32,
}

#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AlbumRecord {
    pub id: i64,
    pub name: String,
    pub description: Option<String>,
    pub photo_count: u32,
    pub created_at: i64,
    pub updated_at: i64,
}

#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CatalogSortOrder {
    DateNewest = 0,
    DateOldest = 1,
    FileName = 2,
    RatingDescending = 3,
    CustomSequence = 4,
}

#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MatchMode {
    All = 0,
    Any = 1,
}

#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NumericOp {
    Eq = 0,
    Gte = 1,
    Lte = 2,
    Unrated = 3,
}

#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EqualityOp {
    Is = 0,
    IsNot = 1,
}

#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StringMatchOp {
    Contains = 0,
    Equals = 1,
    NotContains = 2,
}

#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PredicateRule {
    Rating {
        op: NumericOp,
        value: i32,
    },
    Status {
        op: EqualityOp,
        value: String,
    },
    Camera {
        op: StringMatchOp,
        value: String,
    },
    Lens {
        op: StringMatchOp,
        value: String,
    },
    FocalLength {
        min_mm: Option<f32>,
        max_mm: Option<f32>,
    },
    CaptureDate {
        start_unix: Option<i64>,
        end_unix: Option<i64>,
    },
    HasEdits {
        value: bool,
    },
    RawOnly {
        value: bool,
    },
    Keyword {
        op: StringMatchOp,
        value: String,
    },
    InAlbum {
        album_name: String,
        negate: bool,
    },
}

#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SmartAlbumQuery {
    pub match_mode: MatchMode,
    pub rules: Vec<PredicateRule>,
}

#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SmartAlbumRecord {
    pub id: i64,
    pub name: String,
    pub query: SmartAlbumQuery,
    pub match_count: u32,
    pub created_at: i64,
    pub updated_at: i64,
}

pub struct SmartAlbumPhotoView<'a> {
    pub file_path: &'a str,
    pub camera_make: Option<&'a str>,
    pub camera_model: Option<&'a str>,
    pub lens_model: Option<&'a str>,
    pub focal_length: Option<f32>,
    pub taken_time: Option<i64>,
    pub keywords: Option<&'a str>,
    pub rating: Option<i32>,
    pub status: &'a str,
    pub has_edits: bool,
    pub album_names: &'a [String],
}

pub fn normalize_catalog_status(raw: &str) -> &'static str {
    match raw.trim().to_ascii_lowercase().as_str() {
        "pick" => "pick",
        "reject" => "reject",
        _ => "none",
    }
}

fn evaluate_string_match(haystack: &str, op: StringMatchOp, raw_needle: &str) -> bool {
    let needle = raw_needle.trim();
    if needle.is_empty() {
        return true;
    }
    let haystack_lower = haystack.trim().to_ascii_lowercase();
    let needle_lower = needle.to_ascii_lowercase();
    match op {
        StringMatchOp::Contains => haystack_lower.contains(&needle_lower),
        StringMatchOp::Equals => haystack_lower == needle_lower,
        StringMatchOp::NotContains => !haystack_lower.contains(&needle_lower),
    }
}

/// Evaluates a single `PredicateRule` against an in-memory photo metadata view.
pub fn evaluate_predicate_rule(rule: &PredicateRule, photo: &SmartAlbumPhotoView<'_>) -> bool {
    match rule {
        PredicateRule::Rating { op, value } => {
            let effective = photo.rating.unwrap_or(0);
            match op {
                NumericOp::Unrated => effective == 0,
                NumericOp::Eq => effective == *value,
                NumericOp::Gte => effective >= *value,
                NumericOp::Lte => effective <= *value,
            }
        }
        PredicateRule::Status { op, value } => {
            let actual = normalize_catalog_status(photo.status);
            let target = normalize_catalog_status(value);
            match op {
                EqualityOp::Is => actual == target,
                EqualityOp::IsNot => actual != target,
            }
        }
        PredicateRule::Camera { op, value } => {
            let display = format_camera_display_name(photo.camera_make, photo.camera_model)
                .unwrap_or_default();
            evaluate_string_match(&display, *op, value)
        }
        PredicateRule::Lens { op, value } => {
            evaluate_string_match(photo.lens_model.unwrap_or(""), *op, value)
        }
        PredicateRule::FocalLength { min_mm, max_mm } => {
            if min_mm.is_none() && max_mm.is_none() {
                return true;
            }
            let Some(fl) = photo.focal_length else {
                return false;
            };
            let min_ok = min_mm.is_none_or(|min| fl >= min);
            let max_ok = max_mm.is_none_or(|max| fl <= max);
            min_ok && max_ok
        }
        PredicateRule::CaptureDate {
            start_unix,
            end_unix,
        } => {
            if start_unix.is_none() && end_unix.is_none() {
                return true;
            }
            let Some(ts) = photo.taken_time else {
                return false;
            };
            let start_ok = start_unix.is_none_or(|start| ts >= start);
            let end_ok = end_unix.is_none_or(|end| ts <= end);
            start_ok && end_ok
        }
        PredicateRule::HasEdits { value } => photo.has_edits == *value,
        PredicateRule::RawOnly { value } => is_raw_file_path(photo.file_path) == *value,
        PredicateRule::Keyword { op, value } => {
            let needle = value.trim();
            if needle.is_empty() {
                return true;
            }
            let raw_kw = photo.keywords.unwrap_or("");
            match op {
                StringMatchOp::Contains => raw_kw
                    .to_ascii_lowercase()
                    .contains(&needle.to_ascii_lowercase()),
                StringMatchOp::NotContains => !raw_kw
                    .to_ascii_lowercase()
                    .contains(&needle.to_ascii_lowercase()),
                StringMatchOp::Equals => raw_kw
                    .split(',')
                    .map(str::trim)
                    .filter(|t| !t.is_empty())
                    .any(|token| token.eq_ignore_ascii_case(needle)),
            }
        }
        PredicateRule::InAlbum { album_name, negate } => {
            let target = album_name.trim();
            if target.is_empty() {
                return true;
            }
            let in_album = photo
                .album_names
                .iter()
                .any(|name| name.trim().eq_ignore_ascii_case(target));
            if *negate {
                !in_album
            } else {
                in_album
            }
        }
    }
}

/// Evaluates a full `SmartAlbumQuery` against an in-memory photo metadata view.
pub fn evaluate_smart_album_query(query: &SmartAlbumQuery, photo: &SmartAlbumPhotoView<'_>) -> bool {
    if query.rules.is_empty() {
        return true;
    }
    match query.match_mode {
        MatchMode::All => query
            .rules
            .iter()
            .all(|rule| evaluate_predicate_rule(rule, photo)),
        MatchMode::Any => query
            .rules
            .iter()
            .any(|rule| evaluate_predicate_rule(rule, photo)),
    }
}

/// Returns true if the given file path or filename has a recognized camera RAW extension.
pub fn is_raw_file_path(path: &str) -> bool {
    let filename = path.rsplit(['/', '\\']).next().unwrap_or(path);
    match filename.rsplit_once('.') {
        Some((_, ext)) => {
            let ext_lower = ext.to_ascii_lowercase();
            RAW_SENSOR_EXTENSIONS.contains(&ext_lower.as_str())
        }
        None => false,
    }
}

/// Formats a canonical display name for a camera from its EXIF Make and Model.
/// Avoids duplicating the make prefix when the model already contains it (e.g. "Canon EOS 5D Mark IV").
pub fn format_camera_display_name(make: Option<&str>, model: Option<&str>) -> Option<String> {
    let make = make.map(str::trim).filter(|s| !s.is_empty());
    let model = model.map(str::trim).filter(|s| !s.is_empty());

    match (make, model) {
        (Some(mk), Some(md)) => {
            if md.to_lowercase().contains(&mk.to_lowercase()) {
                Some(md.to_string())
            } else {
                Some(format!("{} {}", mk, md))
            }
        }
        (None, Some(md)) => Some(md.to_string()),
        (Some(mk), None) => Some(mk.to_string()),
        (None, None) => None,
    }
}

/// Aggregates photo counts per formatted camera display name, sorted by descending count then name.
pub fn aggregate_camera_counts<'a>(
    items: impl Iterator<Item = (Option<&'a str>, Option<&'a str>)>,
) -> Vec<CameraCountRecord> {
    let mut counts: HashMap<String, u32> = HashMap::new();
    for (make, model) in items {
        if let Some(name) = format_camera_display_name(make, model) {
            *counts.entry(name).or_insert(0) += 1;
        }
    }

    let mut result: Vec<CameraCountRecord> = counts
        .into_iter()
        .map(|(camera_name, count)| CameraCountRecord { camera_name, count })
        .collect();

    result.sort_by(|a, b| {
        b.count
            .cmp(&a.count)
            .then_with(|| a.camera_name.to_lowercase().cmp(&b.camera_name.to_lowercase()))
            .then_with(|| a.camera_name.cmp(&b.camera_name))
    });

    result
}

fn percent_encode_collection_name(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for ch in name.chars() {
        match ch {
            '%' => out.push_str("%25"),
            '=' => out.push_str("%3D"),
            ';' => out.push_str("%3B"),
            '\r' => out.push_str("%0D"),
            '\n' => out.push_str("%0A"),
            ' ' => out.push_str("%20"),
            _ => out.push(ch),
        }
    }
    out
}

fn percent_decode_collection_name(encoded: &str) -> Option<String> {
    let bytes = encoded.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).ok()?;
            if let Ok(val) = u8::from_str_radix(hex, 16) {
                out.push(val);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    let decoded = String::from_utf8(out).ok()?;
    let trimmed = decoded.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

/// Serializes manual album memberships into canonical `<encoded_name>=<position>;...` format.
pub fn serialize_collections(memberships: &[CollectionMembership]) -> String {
    let mut deduped: HashMap<String, CollectionMembership> = HashMap::new();
    for m in memberships {
        let trimmed = m.album_name.trim();
        if trimmed.is_empty() {
            continue;
        }
        deduped.insert(
            trimmed.to_lowercase(),
            CollectionMembership {
                album_name: trimmed.to_string(),
                position: m.position,
            },
        );
    }

    let mut sorted: Vec<CollectionMembership> = deduped.into_values().collect();
    sorted.sort_by(|a, b| {
        a.album_name
            .to_lowercase()
            .cmp(&b.album_name.to_lowercase())
            .then_with(|| a.album_name.cmp(&b.album_name))
    });

    sorted
        .into_iter()
        .map(|m| format!("{}={}", percent_encode_collection_name(&m.album_name), m.position))
        .collect::<Vec<_>>()
        .join(";")
}

/// Parses `<encoded_name>=<position>;...` collection memberships from an XMP `pm:collections` string.
pub fn parse_collections(raw: &str) -> Vec<CollectionMembership> {
    let mut deduped: HashMap<String, CollectionMembership> = HashMap::new();
    for token in raw.split(';') {
        let token = token.trim();
        if token.is_empty() {
            continue;
        }
        let Some((encoded_name, pos_str)) = token.rsplit_once('=') else {
            continue;
        };
        let Some(album_name) = percent_decode_collection_name(encoded_name) else {
            continue;
        };
        let Ok(position) = pos_str.trim().parse::<u32>() else {
            continue;
        };
        deduped.insert(
            album_name.to_lowercase(),
            CollectionMembership {
                album_name,
                position,
            },
        );
    }

    let mut result: Vec<CollectionMembership> = deduped.into_values().collect();
    result.sort_by(|a, b| {
        a.album_name
            .to_lowercase()
            .cmp(&b.album_name.to_lowercase())
            .then_with(|| a.album_name.cmp(&b.album_name))
    });
    result
}

/// Reorders `moving_paths` within `current_order` to `insertion_index` (0..=len).
pub fn reorder_sequence_paths(
    current_order: &[String],
    moving_paths: &[String],
    insertion_index: usize,
) -> Vec<String> {
    if moving_paths.is_empty() || current_order.is_empty() {
        return current_order.to_vec();
    }
    let moving_set: HashSet<&str> = moving_paths.iter().map(String::as_str).collect();
    let clamped_target = insertion_index.min(current_order.len());

    let mut moved_before = 0usize;
    let mut moved_in_order = Vec::new();
    let mut remaining = Vec::with_capacity(current_order.len());

    for (idx, path) in current_order.iter().enumerate() {
        if moving_set.contains(path.as_str()) {
            if idx < clamped_target {
                moved_before += 1;
            }
            moved_in_order.push(path.clone());
        } else {
            remaining.push(path.clone());
        }
    }

    if moved_in_order.is_empty() {
        return current_order.to_vec();
    }

    let adjusted_index = clamped_target
        .saturating_sub(moved_before)
        .min(remaining.len());

    let mut out = Vec::with_capacity(current_order.len());
    out.extend_from_slice(&remaining[..adjusted_index]);
    out.extend(moved_in_order);
    out.extend_from_slice(&remaining[adjusted_index..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_raw_file_path() {
        assert!(is_raw_file_path("/Volumes/Card/IMG_1001.CR2"));
        assert!(is_raw_file_path("C:\\Photos\\DSC_0001.NEF"));
        assert!(is_raw_file_path("frame.dng"));
        assert!(is_raw_file_path("shot.RAF"));
        assert!(!is_raw_file_path("/Photos/IMG_1001.JPG"));
        assert!(!is_raw_file_path("export.tiff"));
        assert!(!is_raw_file_path("no_extension"));
        assert!(!is_raw_file_path("/folder.cr2/image.jpg"));
    }

    #[test]
    fn test_format_camera_display_name() {
        assert_eq!(
            format_camera_display_name(Some("Canon"), Some("Canon EOS 5D Mark IV")).as_deref(),
            Some("Canon EOS 5D Mark IV")
        );
        assert_eq!(
            format_camera_display_name(Some("Sony"), Some("ILCE-7M4")).as_deref(),
            Some("Sony ILCE-7M4")
        );
        assert_eq!(
            format_camera_display_name(Some("FUJIFILM"), Some("X100V")).as_deref(),
            Some("FUJIFILM X100V")
        );
        assert_eq!(
            format_camera_display_name(None, Some("Pixel 8 Pro")).as_deref(),
            Some("Pixel 8 Pro")
        );
        assert_eq!(
            format_camera_display_name(Some("Leica"), Some("  ")).as_deref(),
            Some("Leica")
        );
        assert_eq!(format_camera_display_name(Some(" "), None), None);
        assert_eq!(format_camera_display_name(None, None), None);
    }

    #[test]
    fn test_aggregate_camera_counts_sorting_and_dedup() {
        let items = vec![
            (Some("Sony"), Some("ILCE-7M4")),
            (Some("Canon"), Some("Canon EOS 5D")),
            (Some("Sony"), Some("ILCE-7M4")),
            (None, Some("Canon EOS 5D")),
            (Some("Fujifilm"), Some("X100V")),
            (Some("Sony"), Some("ILCE-7M4")),
            (None, None),
        ];

        let counts = aggregate_camera_counts(items.into_iter());
        assert_eq!(
            counts,
            vec![
                CameraCountRecord {
                    camera_name: "Sony ILCE-7M4".to_string(),
                    count: 3,
                },
                CameraCountRecord {
                    camera_name: "Canon EOS 5D".to_string(),
                    count: 2,
                },
                CameraCountRecord {
                    camera_name: "Fujifilm X100V".to_string(),
                    count: 1,
                },
            ]
        );
    }

    #[test]
    fn test_collections_serialize_parse_roundtrip_with_special_chars() {
        let input = vec![
            CollectionMembership {
                album_name: "Kyoto Monochrome = 50%; Vol 1".to_string(),
                position: 4,
            },
            CollectionMembership {
                album_name: "東京 Night Walk \"2026\"".to_string(),
                position: 0,
            },
            CollectionMembership {
                album_name: "kyoto monochrome = 50%; vol 1".to_string(),
                position: 9,
            },
        ];

        let encoded = serialize_collections(&input);
        assert!(encoded.contains("%3D"));
        assert!(encoded.contains("%3B"));
        assert!(encoded.contains("%25"));
        assert!(encoded.contains("%20"));

        let parsed = parse_collections(&encoded);
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].album_name, "kyoto monochrome = 50%; vol 1");
        assert_eq!(parsed[0].position, 9);
        assert_eq!(parsed[1].album_name, "東京 Night Walk \"2026\"");
        assert_eq!(parsed[1].position, 0);
    }

    #[test]
    fn test_reorder_sequence_paths_single_and_multi() {
        let base: Vec<String> = vec!["a", "b", "c", "d"]
            .into_iter()
            .map(String::from)
            .collect();

        // Drag upward to start: d to insertion index 0 -> [d, a, b, c]
        assert_eq!(
            reorder_sequence_paths(&base, &["d".to_string()], 0),
            vec!["d", "a", "b", "c"]
        );

        // Drag downward to middle: a to insertion index 2 (after b) -> [b, a, c, d]
        assert_eq!(
            reorder_sequence_paths(&base, &["a".to_string()], 2),
            vec!["b", "a", "c", "d"]
        );

        // Drag downward to end: a to insertion index 4 (past d) -> [b, c, d, a]
        assert_eq!(
            reorder_sequence_paths(&base, &["a".to_string()], 4),
            vec!["b", "c", "d", "a"]
        );

        // Multi-selection drag downward to end: [a, b] to index 4 -> [c, d, a, b]
        assert_eq!(
            reorder_sequence_paths(&base, &["a".to_string(), "b".to_string()], 4),
            vec!["c", "d", "a", "b"]
        );

        // Multi-selection drag to middle: [a, c] before b (index 1) -> [a, c, b, d]
        assert_eq!(
            reorder_sequence_paths(&base, &["a".to_string(), "c".to_string()], 1),
            vec!["a", "c", "b", "d"]
        );

        // Self-edge no-op (dropping b at index 1 or 2)
        assert_eq!(reorder_sequence_paths(&base, &["b".to_string()], 1), base);
        assert_eq!(reorder_sequence_paths(&base, &["b".to_string()], 2), base);
    }

    #[test]
    fn test_smart_album_query_json_roundtrip_and_evaluator() {
        let query = SmartAlbumQuery {
            match_mode: MatchMode::All,
            rules: vec![
                PredicateRule::Rating {
                    op: NumericOp::Gte,
                    value: 4,
                },
                PredicateRule::Status {
                    op: EqualityOp::Is,
                    value: "pick".to_string(),
                },
                PredicateRule::Camera {
                    op: StringMatchOp::Contains,
                    value: "Sony".to_string(),
                },
                PredicateRule::Lens {
                    op: StringMatchOp::Equals,
                    value: "FE 35mm F1.4 GM".to_string(),
                },
                PredicateRule::FocalLength {
                    min_mm: Some(24.0),
                    max_mm: Some(50.0),
                },
                PredicateRule::CaptureDate {
                    start_unix: Some(1_700_000_000),
                    end_unix: Some(1_800_000_000),
                },
                PredicateRule::HasEdits { value: true },
                PredicateRule::RawOnly { value: true },
                PredicateRule::Keyword {
                    op: StringMatchOp::Equals,
                    value: "kyoto".to_string(),
                },
                PredicateRule::InAlbum {
                    album_name: "Print Run".to_string(),
                    negate: false,
                },
            ],
        };

        let json = serde_json::to_string(&query).expect("serialize smart album query");
        assert!(json.contains("\"kind\":\"rating\""));
        assert!(json.contains("\"kind\":\"in_album\""));
        let decoded: SmartAlbumQuery =
            serde_json::from_str(&json).expect("deserialize smart album query");
        assert_eq!(decoded, query);

        let albums = vec!["Print Run".to_string()];
        let matching_photo = SmartAlbumPhotoView {
            file_path: "/Photos/DSC_001.ARW",
            camera_make: Some("Sony"),
            camera_model: Some("ILCE-7M4"),
            lens_model: Some("FE 35mm F1.4 GM"),
            focal_length: Some(35.0),
            taken_time: Some(1_750_000_000),
            keywords: Some("travel, kyoto, winter"),
            rating: Some(5),
            status: "Pick",
            has_edits: true,
            album_names: &albums,
        };
        assert!(evaluate_smart_album_query(&decoded, &matching_photo));

        // Flip any one condition under All -> false; under Any -> true
        let mut wrong_lens = matching_photo;
        wrong_lens.lens_model = Some("FE 85mm F1.8");
        assert!(!evaluate_smart_album_query(&decoded, &wrong_lens));

        let mut any_query = decoded;
        any_query.match_mode = MatchMode::Any;
        assert!(evaluate_smart_album_query(&any_query, &wrong_lens));

        // Unrated + Unset status check
        let unrated_query = SmartAlbumQuery {
            match_mode: MatchMode::All,
            rules: vec![
                PredicateRule::Rating {
                    op: NumericOp::Unrated,
                    value: 0,
                },
                PredicateRule::Status {
                    op: EqualityOp::Is,
                    value: "none".to_string(),
                },
                PredicateRule::InAlbum {
                    album_name: "Print Run".to_string(),
                    negate: true,
                },
            ],
        };
        let blank_photo = SmartAlbumPhotoView {
            file_path: "/Photos/IMG_001.JPG",
            camera_make: None,
            camera_model: None,
            lens_model: None,
            focal_length: None,
            taken_time: None,
            keywords: None,
            rating: None,
            status: "None",
            has_edits: false,
            album_names: &[],
        };
        assert!(evaluate_smart_album_query(&unrated_query, &blank_photo));
    }
}
