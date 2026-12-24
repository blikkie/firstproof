use serde::{Deserialize, Serialize};
use super::{format_camera_display_name, is_raw_file_path};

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

/// Built-in dynamic Smart Albums surfaced before user-saved smart collections.
pub fn builtin_smart_albums() -> Vec<SmartAlbumRecord> {
    vec![
        SmartAlbumRecord {
            id: -1,
            name: "5\u{2605} Selects".to_string(),
            query: SmartAlbumQuery {
                match_mode: MatchMode::All,
                rules: vec![PredicateRule::Rating {
                    op: NumericOp::Gte,
                    value: 5,
                }],
            },
            match_count: 0,
            created_at: 0,
            updated_at: 0,
        },
        SmartAlbumRecord {
            id: -2,
            name: "Picked RAWs".to_string(),
            query: SmartAlbumQuery {
                match_mode: MatchMode::All,
                rules: vec![
                    PredicateRule::Status {
                        op: EqualityOp::Is,
                        value: "Pick".to_string(),
                    },
                    PredicateRule::RawOnly { value: true },
                ],
            },
            match_count: 0,
            created_at: 0,
            updated_at: 0,
        },
        SmartAlbumRecord {
            id: -3,
            name: "Edited Photos".to_string(),
            query: SmartAlbumQuery {
                match_mode: MatchMode::All,
                rules: vec![PredicateRule::HasEdits { value: true }],
            },
            match_count: 0,
            created_at: 0,
            updated_at: 0,
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_smart_albums_have_negative_ids_and_valid_queries() {
        let builtins = builtin_smart_albums();
        assert_eq!(builtins.len(), 3);
        assert!(builtins.iter().all(|a| a.id < 0 && !a.query.rules.is_empty()));
        assert_eq!(builtins[0].name, "5\u{2605} Selects");
        assert_eq!(builtins[1].name, "Picked RAWs");
        assert_eq!(builtins[2].name, "Edited Photos");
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
