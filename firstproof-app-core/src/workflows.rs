//! OS-agnostic workflow state and coordinate helpers shared across desktop clients.

/// Parses user-entered WGS-84 GPS coordinates into `(latitude, longitude)`.
///
/// Empty or whitespace-only input returns `Ok(None)` (clear GPS).
/// Accepts `"lat, lon"` or whitespace-separated `"lat lon"`, optional degree symbols (`°`),
/// and optional hemisphere suffixes (`N`/`S`, `E`/`W`).
pub fn parse_gps_coordinates(input: &str) -> Result<Option<(f64, f64)>, String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }

    let parts: Vec<String> = if trimmed.contains(',') {
        let raw_parts: Vec<&str> = trimmed.split(',').map(str::trim).collect();
        if raw_parts.len() != 2 || raw_parts.iter().any(|s| s.is_empty()) {
            return Err("Enter coordinates as \"latitude, longitude\" (e.g. 37.7749, -122.4194).".to_string());
        }
        raw_parts.into_iter().map(str::to_string).collect()
    } else {
        let mut merged: Vec<String> = Vec::new();
        for tok in trimmed.split_whitespace() {
            let is_hemi_only = matches!(tok.to_ascii_uppercase().as_str(), "N" | "S" | "E" | "W");
            if is_hemi_only {
                if let Some(last) = merged.last_mut() {
                    last.push_str(tok);
                    continue;
                }
            }
            merged.push(tok.to_string());
        }
        merged
    };

    if parts.len() != 2 {
        return Err("Enter coordinates as \"latitude, longitude\" (e.g. 37.7749, -122.4194).".to_string());
    }

    let lat = parse_coord_component(&parts[0], true)?;
    let lon = parse_coord_component(&parts[1], false)?;
    Ok(Some((lat, lon)))
}

fn parse_coord_component(raw: &str, is_lat: bool) -> Result<f64, String> {
    let cleaned = raw.trim().replace('°', "");
    let (num_str, neg_hemi) = if let Some(last) = cleaned.chars().last() {
        let upper = last.to_ascii_uppercase();
        let valid_hemi = if is_lat {
            upper == 'N' || upper == 'S'
        } else {
            upper == 'E' || upper == 'W'
        };
        if valid_hemi {
            let prefix = cleaned[..cleaned.len() - last.len_utf8()].trim();
            (prefix, upper == 'S' || upper == 'W')
        } else if last.is_ascii_alphabetic() {
            return Err(if is_lat {
                format!("Invalid latitude hemisphere in '{raw}' (use N or S).")
            } else {
                format!("Invalid longitude hemisphere in '{raw}' (use E or W).")
            });
        } else {
            (cleaned.as_str(), false)
        }
    } else {
        return Err("Coordinate value cannot be empty.".to_string());
    };

    let mut value: f64 = num_str.parse().map_err(|_| {
        if is_lat {
            format!("Invalid latitude '{raw}'.")
        } else {
            format!("Invalid longitude '{raw}'.")
        }
    })?;
    if !value.is_finite() {
        return Err("Coordinates must be finite numbers.".to_string());
    }
    if neg_hemi {
        value = -value.abs();
    }
    let (min_val, max_val, label) = if is_lat {
        (-90.0, 90.0, "Latitude")
    } else {
        (-180.0, 180.0, "Longitude")
    };
    if !(min_val..=max_val).contains(&value) {
        return Err(format!("{label} must be between {min_val:.0} and {max_val:.0}."));
    }
    Ok(value)
}

/// Formats WGS-84 GPS coordinates consistently across desktop metadata panels.
pub fn format_gps_coordinates(lat: f64, lon: f64) -> String {
    format!("{lat:.5}, {lon:.5}")
}

/// Single duplicate candidate within a duplicate-capture cluster.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DuplicateCandidate {
    pub path: String,
    pub size_bytes: u64,
    pub keep: bool,
}

/// Keep/trash selection state for one original photo and its detected duplicates.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DuplicateClusterSelection {
    pub original_path: String,
    pub keep_all: bool,
    pub duplicates: Vec<DuplicateCandidate>,
}

/// Pure selection state machine for per-cluster and per-file duplicate culling.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DuplicateSelectionState {
    pub clusters: Vec<DuplicateClusterSelection>,
}

impl DuplicateSelectionState {
    pub fn new(clusters: Vec<DuplicateClusterSelection>) -> Self {
        Self { clusters }
    }

    /// Marks every duplicate in `cluster_idx` as kept (`true`) or queued for trash (`false`).
    pub fn set_cluster_kept(&mut self, cluster_idx: usize, kept: bool) {
        let Some(cluster) = self.clusters.get_mut(cluster_idx) else {
            return;
        };
        cluster.keep_all = kept;
        for dup in &mut cluster.duplicates {
            dup.keep = kept;
        }
    }

    /// Marks a single duplicate within `cluster_idx` and syncs the parent cluster's `keep_all`.
    pub fn set_duplicate_kept(&mut self, cluster_idx: usize, dup_idx: usize, kept: bool) {
        let Some(cluster) = self.clusters.get_mut(cluster_idx) else {
            return;
        };
        let Some(dup) = cluster.duplicates.get_mut(dup_idx) else {
            return;
        };
        dup.keep = kept;
        cluster.keep_all = !cluster.duplicates.is_empty()
            && cluster.duplicates.iter().all(|d| d.keep);
    }

    /// Returns file paths for every duplicate currently queued for Trash.
    pub fn trash_paths(&self) -> Vec<String> {
        self.clusters
            .iter()
            .flat_map(|c| c.duplicates.iter())
            .filter(|d| !d.keep)
            .map(|d| d.path.clone())
            .collect()
    }

    /// Returns the number of duplicates currently queued for Trash.
    pub fn queued_count(&self) -> usize {
        self.clusters
            .iter()
            .flat_map(|c| c.duplicates.iter())
            .filter(|d| !d.keep)
            .count()
    }

    /// Returns total reclaimable bytes across duplicates currently queued for Trash.
    pub fn reclaimable_bytes(&self) -> u64 {
        self.clusters
            .iter()
            .flat_map(|c| c.duplicates.iter())
            .filter(|d| !d.keep)
            .map(|d| d.size_bytes)
            .sum()
    }
}

/// Formats a quiet throughput and ETA estimate for active batch imports.
/// Returns `None` during initial warm-up so noisy early estimates are suppressed.
pub fn format_import_eta(completed: u32, total: u32, elapsed_secs: f64) -> Option<String> {
    if completed < 5 || total <= completed || !elapsed_secs.is_finite() || elapsed_secs < 1.5 {
        return None;
    }
    let rate = completed as f64 / elapsed_secs;
    if rate <= 0.0 {
        return None;
    }
    let remaining_secs = ((total - completed) as f64 / rate).round() as u64;
    let rate_text = if rate >= 10.0 {
        format!("{rate:.0} files/s")
    } else {
        format!("{rate:.1} files/s")
    };
    let eta = if remaining_secs >= 3600 {
        let h = remaining_secs / 3600;
        let m = (remaining_secs % 3600) / 60;
        format!("~{h}h {m}m remaining")
    } else if remaining_secs >= 60 {
        let m = remaining_secs / 60;
        let s = remaining_secs % 60;
        format!("~{m}m {s}s remaining")
    } else {
        format!("~{remaining_secs}s remaining")
    };
    Some(format!("{rate_text} · {eta}"))
}

/// Parses a structured import phase prefix (`"scan:"`, `"exif:"`, `"masters:"`, `"select:"`,
/// `"dups:"`, `"verify:"`, `"import:"`, `"catalog:"`, `"thumbs:"`) into `(phase_label, detail_text)`.
pub fn classify_import_phase(message: &str) -> (&'static str, String) {
    let prefixes = [
        ("thumbs:", "Preparing thumbnail cache"),
        ("scan:", "Scanning source folder"),
        ("exif:", "Reading timestamps"),
        ("masters:", "Resolving masters"),
        ("select:", "Selecting masters"),
        ("dups:", "Checking duplicates"),
        ("verify:", "Verifying duplicates"),
        ("import:", "Importing photos"),
        ("catalog:", "Updating catalog"),
    ];
    for (prefix, label) in prefixes {
        if let Some(rest) = message.strip_prefix(prefix) {
            return (label, rest.trim().to_string());
        }
    }
    ("Importing", message.trim().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_and_format_gps_coordinates_handles_decimal_and_hemispheres() {
        assert_eq!(parse_gps_coordinates("").unwrap(), None);
        assert_eq!(parse_gps_coordinates("   ").unwrap(), None);

        let (lat, lon) = parse_gps_coordinates("37.7749, -122.4194").unwrap().unwrap();
        assert!((lat - 37.7749).abs() < 1e-6);
        assert!((lon - -122.4194).abs() < 1e-6);
        assert_eq!(format_gps_coordinates(lat, lon), "37.77490, -122.41940");

        let (lat2, lon2) = parse_gps_coordinates("33.8688° S 151.2093° E").unwrap().unwrap();
        assert!((lat2 - -33.8688).abs() < 1e-6);
        assert!((lon2 - 151.2093).abs() < 1e-6);

        let (lat3, lon3) = parse_gps_coordinates("51.5074N, 0.1278W").unwrap().unwrap();
        assert!((lat3 - 51.5074).abs() < 1e-6);
        assert!((lon3 - -0.1278).abs() < 1e-6);

        assert!(parse_gps_coordinates("91.0, 0.0").is_err());
        assert!(parse_gps_coordinates("0.0, -181.0").is_err());
        assert!(parse_gps_coordinates("37.7749").is_err());
        assert!(parse_gps_coordinates("37.7749 E, 10.0 N").is_err());
        assert!(parse_gps_coordinates("NaN, 10.0").is_err());
        assert!(parse_gps_coordinates("abc, def").is_err());
        assert!(parse_gps_coordinates("37.7749, -122.4194,").is_err());
    }

    #[test]
    fn duplicate_selection_state_tracks_cluster_and_item_toggles() {
        let mut state = DuplicateSelectionState::new(vec![
            DuplicateClusterSelection {
                original_path: "/lib/orig1.dng".into(),
                keep_all: false,
                duplicates: vec![
                    DuplicateCandidate { path: "/lib/dup1a.jpg".into(), size_bytes: 100, keep: false },
                    DuplicateCandidate { path: "/lib/dup1b.jpg".into(), size_bytes: 200, keep: false },
                ],
            },
            DuplicateClusterSelection {
                original_path: "/lib/orig2.dng".into(),
                keep_all: false,
                duplicates: vec![
                    DuplicateCandidate { path: "/lib/dup2a.jpg".into(), size_bytes: 400, keep: false },
                ],
            },
        ]);

        assert_eq!(state.queued_count(), 3);
        assert_eq!(state.reclaimable_bytes(), 700);
        assert_eq!(state.trash_paths().len(), 3);

        state.set_duplicate_kept(0, 0, true);
        assert!(!state.clusters[0].keep_all);
        assert_eq!(state.queued_count(), 2);
        assert_eq!(state.reclaimable_bytes(), 600);

        state.set_duplicate_kept(0, 1, true);
        assert!(state.clusters[0].keep_all);
        assert_eq!(state.trash_paths(), vec!["/lib/dup2a.jpg"]);

        state.set_cluster_kept(0, false);
        assert!(!state.clusters[0].keep_all);
        assert_eq!(state.queued_count(), 3);

        state.set_cluster_kept(0, true);
        state.set_cluster_kept(1, true);
        assert_eq!(state.queued_count(), 0);
        assert_eq!(state.reclaimable_bytes(), 0);
        assert!(state.trash_paths().is_empty());
    }

    #[test]
    fn format_import_eta_and_phase_classification() {
        assert_eq!(format_import_eta(4, 100, 10.0), None);
        assert_eq!(format_import_eta(20, 100, 1.0), None);
        assert_eq!(format_import_eta(100, 100, 10.0), None);
        assert_eq!(
            format_import_eta(100, 500, 10.0),
            Some("10 files/s · ~40s remaining".to_string())
        );
        assert_eq!(
            format_import_eta(50, 4050, 5.0),
            Some("10 files/s · ~6m 40s remaining".to_string())
        );
        assert_eq!(
            format_import_eta(10, 100, 4.0),
            Some("2.5 files/s · ~36s remaining".to_string())
        );

        assert_eq!(
            classify_import_phase("exif:Reading timestamps…"),
            ("Reading timestamps", "Reading timestamps…".to_string())
        );
        assert_eq!(
            classify_import_phase("masters:Resolving masters…"),
            ("Resolving masters", "Resolving masters…".to_string())
        );
        assert_eq!(
            classify_import_phase("select:Selecting masters…"),
            ("Selecting masters", "Selecting masters…".to_string())
        );
        assert_eq!(
            classify_import_phase("import:IMG_001.CR3"),
            ("Importing photos", "IMG_001.CR3".to_string())
        );
        assert_eq!(
            classify_import_phase("thumbs:Checking cache"),
            ("Preparing thumbnail cache", "Checking cache".to_string())
        );
        assert_eq!(
            classify_import_phase("Legacy message"),
            ("Importing", "Legacy message".to_string())
        );
    }
}
