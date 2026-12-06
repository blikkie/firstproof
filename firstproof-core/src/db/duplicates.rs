use super::*;

#[derive(Debug, Clone)]
pub struct DuplicateCluster {
    pub original: PhotoRecord,
    pub duplicates: Vec<PhotoRecord>,
}


impl Database {
    /// In any cluster with multiple candidate files (e.g. Lightroom exports like `_edited.jpg`, `-1.dng`),
    /// strictly preserves the single highest-precedence master negative with zero disk I/O.
    pub fn filter_derivative_records(&self, records: Vec<PhotoRecord>) -> Vec<PhotoRecord> {
        Self::filter_derivative_records_in_memory(records)
    }

    pub fn filter_derivative_records_in_memory(records: Vec<PhotoRecord>) -> Vec<PhotoRecord> {
        if records.len() <= 1 {
            return records;
        }

        use std::collections::HashMap;
        // Group indices by normalized_stem to cluster captures across directory subfolders with zero disk I/O
        let mut groups: HashMap<String, Vec<usize>> = HashMap::new();
        for (idx, r) in records.iter().enumerate() {
            let p = Path::new(&r.file_path);
            let stem = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            let norm = normalize_stem(&stem);
            groups.entry(norm).or_default().push(idx);
        }

        let mut winning_indices: std::collections::HashSet<usize> = std::collections::HashSet::new();
        for (_key, group_indices) in groups {
            if group_indices.len() == 1 {
                winning_indices.insert(group_indices[0]);
                continue;
            }

            let mut partitioned: Vec<Vec<usize>> = Vec::new();
            for idx in group_indices {
                let item = &records[idx];
                let mut matched = false;
                for cluster in &mut partitioned {
                    if cluster.iter().any(|&existing_idx| {
                        are_same_capture_records(&records[existing_idx], item)
                    }) {
                        cluster.push(idx);
                        matched = true;
                        break;
                    }
                }
                if !matched {
                    partitioned.push(vec![idx]);
                }
            }

            for mut cluster in partitioned {
                cluster.sort_by_key(|&idx| score_candidate_record(&records[idx]));
                if let Some(&winner_idx) = cluster.first() {
                    winning_indices.insert(winner_idx);
                }
            }
        }

        records
            .into_iter()
            .enumerate()
            .filter_map(|(idx, r)| {
                if winning_indices.contains(&idx) {
                    Some(r)
                } else {
                    None
                }
            })
            .collect()
    }

    /// Identifies all capture groups containing multiple derivative clones, returning clusters
    /// paired with the designated master original and all duplicate clones.
    pub fn find_duplicate_clusters(&self, records: Vec<PhotoRecord>) -> Vec<DuplicateCluster> {
        Self::find_duplicate_clusters_in_memory(records)
    }

    pub fn find_duplicate_clusters_in_memory(records: Vec<PhotoRecord>) -> Vec<DuplicateCluster> {
        if records.len() <= 1 {
            return Vec::new();
        }

        use std::collections::HashMap;
        let mut groups: HashMap<String, Vec<usize>> = HashMap::new();
        for (idx, r) in records.iter().enumerate() {
            let p = Path::new(&r.file_path);
            let stem = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            let norm = normalize_stem(&stem);
            groups.entry(norm).or_default().push(idx);
        }

        let mut clusters: Vec<DuplicateCluster> = Vec::new();
        for (_key, group_indices) in groups {
            if group_indices.len() <= 1 {
                continue;
            }

            let mut partitioned: Vec<Vec<usize>> = Vec::new();
            for idx in group_indices {
                let item = &records[idx];
                let mut matched = false;
                for cluster in &mut partitioned {
                    if cluster.iter().any(|&existing_idx| {
                        are_same_capture_records(&records[existing_idx], item)
                    }) {
                        cluster.push(idx);
                        matched = true;
                        break;
                    }
                }
                if !matched {
                    partitioned.push(vec![idx]);
                }
            }

            for mut cluster in partitioned {
                if cluster.len() > 1 {
                    cluster.sort_by_key(|&idx| score_candidate_record(&records[idx]));
                    let original = records[cluster[0]].clone();
                    let duplicates = cluster[1..].iter().map(|&i| records[i].clone()).collect();
                    clusters.push(DuplicateCluster {
                        original,
                        duplicates,
                    });
                }
            }
        }

        clusters.sort_by(|a, b| a.original.file_path.cmp(&b.original.file_path));
        clusters
    }

}

pub(super) fn score_candidate(p: &Path) -> (u8, u8, bool, usize, String) {
    let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let stem = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let norm = normalize_stem(&stem);
    let is_clean_stem = stem.to_lowercase() == norm;

    // Tier 1: Format Priority
    // 0 = Proprietary Camera RAW (.cr2, .cr3, .arw, .nef, .raf, .orf, .rw2, .pef, etc.)
    // 1 = Archival DNG
    // 2 = Raster / Other (.jpg, .jpeg, .png, .tiff, .heic)
    let format_tier = if is_raw_format(p) {
        if ext == "dng" { 1 } else { 0 }
    } else {
        2
    };

    // Tier 2: Clean un-suffixed stem vs derivative/collision
    // 0 = Clean original (e.g. "IMG_1234.CR2" or "IMG_1234.jpg")
    // 1 = Derivative / collision (e.g. "IMG_1234_edited.jpg" or "IMG_1234-1.dng")
    let stem_tier = if is_clean_stem { 0 } else { 1 };

    // Tier 3: Active custom First Proof XMP adjustments
    let has_edits = if let Ok(data) = xmp::io::read_xmp_file(p) {
        xmp::io::has_custom_adjustments(&data)
    } else {
        false
    };
    let edits_tier = !has_edits; // false (has edits) sorts before true (no edits)

    // Tier 4: Stem length (prefer shorter, less cluttered filename)
    let stem_len = stem.len();

    // Tier 5: Deterministic lexicographical path
    let path_str = p.to_string_lossy().to_string();

    (format_tier, stem_tier, edits_tier, stem_len, path_str)
}

pub(super) fn are_same_capture(p1: &Path, p2: &Path) -> bool {
    let r1 = is_raw_format(p1);
    let r2 = is_raw_format(p2);

    // 1. If one is RAW and the other is non-raw, within the same import tree
    if r1 != r2 {
        return true;
    }

    // 2. Both RAW or both non-raw in the same directory
    if p1.parent() == p2.parent() {
        return true;
    }
    
    // 3. Export keywords in either path indicate derivative clone
    let p1_str = p1.to_string_lossy().to_lowercase();
    let p2_str = p2.to_string_lossy().to_lowercase();
    let export_keywords = ["export", "output", "darktable", "processed", "web", "jpeg", "jpg", "proof", "lyft"];
    let p1_is_export = export_keywords.iter().any(|k| p1_str.contains(k));
    let p2_is_export = export_keywords.iter().any(|k| p2_str.contains(k));
    if p1_is_export || p2_is_export {
        return true;
    }
    
    // 4. Nested or common parent directory
    if let (Some(parent1), Some(parent2)) = (p1.parent(), p2.parent()) {
        if parent1.starts_with(parent2) || parent2.starts_with(parent1) {
            return true;
        }
    }

    // 5. Check EXIF capture timestamp as last resort if available
    let meta1 = crate::raw::extract_metadata(p1).ok();
    let meta2 = crate::raw::extract_metadata(p2).ok();
    if let (Some(m1), Some(m2)) = (meta1, meta2) {
        if let (Some(t1), Some(t2)) = (m1.taken_time, m2.taken_time) {
            return (t1 - t2).abs() <= 5;
        }
    }

    false
}

pub(super) fn score_candidate_record(r: &PhotoRecord) -> (u8, u8, bool, usize, String) {
    let p = Path::new(&r.file_path);
    let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let stem = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let norm = normalize_stem(&stem);
    let is_clean_stem = stem.to_lowercase() == norm;

    // Tier 1: Format Priority
    // 0 = Proprietary Camera RAW (.cr2, .cr3, .arw, .nef, .raf, .orf, .rw2, .pef, etc.)
    // 1 = Archival DNG
    // 2 = Raster / Other (.jpg, .jpeg, .png, .tiff, .heic)
    let format_tier = if is_raw_format(p) {
        if ext == "dng" { 1 } else { 0 }
    } else {
        2
    };

    // Tier 2: Clean un-suffixed stem vs derivative/collision
    let stem_tier = if is_clean_stem { 0 } else { 1 };

    // Tier 3: In-memory XMP status (zero disk I/O)
    let edits_tier = !r.has_xmp;

    // Tier 4: Stem length (prefer shorter)
    let stem_len = stem.len();

    // Tier 5: Deterministic lexicographical path
    (format_tier, stem_tier, edits_tier, stem_len, r.file_path.clone())
}

pub(super) fn are_same_capture_records(r1: &PhotoRecord, r2: &PhotoRecord) -> bool {
    let p1 = Path::new(&r1.file_path);
    let p2 = Path::new(&r2.file_path);
    let is_raw1 = is_raw_format(p1);
    let is_raw2 = is_raw_format(p2);

    // Check in-memory EXIF capture timestamp if available
    if let (Some(t1), Some(t2)) = (r1.taken_time, r2.taken_time) {
        return (t1 - t2).abs() <= 5;
    }

    // Identical file size + same normalized stem indicates identical duplicate file
    if r1.file_size == r2.file_size && r1.file_size > 0 {
        return true;
    }

    // If one is RAW and the other is non-raw, within same candidate cluster
    if is_raw1 != is_raw2 {
        return true;
    }

    // Both RAW or both non-raw:
    if p1.parent() == p2.parent() {
        return true;
    }

    let p1_str = r1.file_path.to_lowercase();
    let p2_str = r2.file_path.to_lowercase();
    let export_keywords = ["export", "output", "darktable", "processed", "web", "jpeg", "jpg", "proof", "lyft"];
    let p1_is_export = export_keywords.iter().any(|k| p1_str.contains(k));
    let p2_is_export = export_keywords.iter().any(|k| p2_str.contains(k));
    if p1_is_export || p2_is_export {
        return true;
    }

    if let (Some(parent1), Some(parent2)) = (p1.parent(), p2.parent()) {
        if parent1.starts_with(parent2) || parent2.starts_with(parent1) {
            return true;
        }
    }

    false
}

