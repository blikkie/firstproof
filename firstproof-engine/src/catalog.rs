use std::collections::HashMap;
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
}
