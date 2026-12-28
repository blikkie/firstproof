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

pub(super) fn score_candidate_cached(
    p: &Path,
    src_records: &HashMap<String, PhotoRecord>,
) -> (u8, u8, bool, usize, String) {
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
    // Skip disk XMP lookup when the source catalog already knows no sidecar exists.
    // Trade-off: avoids tens of thousands of stat() calls on indexed libraries; sidecars
    // added externally after the last catalog index pass are not re-probed here.
    let path_str = p.to_string_lossy().to_string();
    let has_edits = match src_records.get(&path_str) {
        Some(rec) if !rec.has_xmp => false,
        _ => xmp::io::read_xmp_file(p)
            .map(|data| xmp::io::has_custom_adjustments(&data))
            .unwrap_or(false),
    };
    let edits_tier = !has_edits; // false (has edits) sorts before true (no edits)

    // Tier 4: Stem length (prefer shorter, less cluttered filename)
    let stem_len = stem.len();

    (format_tier, stem_tier, edits_tier, stem_len, path_str)
}

struct ClusterCandidate<'a> {
    path: &'a Path,
    parent: Option<&'a Path>,
    is_raw: bool,
    is_export_dir: bool,
    taken_time: Option<i64>,
}

fn could_need_exif(a: &ClusterCandidate<'_>, b: &ClusterCandidate<'_>) -> bool {
    if a.taken_time.is_some() && b.taken_time.is_some() {
        return false;
    }
    if a.is_raw != b.is_raw || a.parent == b.parent || a.is_export_dir || b.is_export_dir {
        return false;
    }
    !matches!(
        (a.parent, b.parent),
        (Some(p1), Some(p2)) if p1.starts_with(p2) || p2.starts_with(p1)
    )
}

fn are_same_capture_candidate(a: &ClusterCandidate<'_>, b: &ClusterCandidate<'_>) -> bool {
    if let (Some(t1), Some(t2)) = (a.taken_time, b.taken_time) {
        return (t1 - t2).abs() <= 5;
    }
    if a.is_raw != b.is_raw || a.parent == b.parent || a.is_export_dir || b.is_export_dir {
        return true;
    }
    matches!(
        (a.parent, b.parent),
        (Some(p1), Some(p2)) if p1.starts_with(p2) || p2.starts_with(p1)
    )
}

/// Clusters normalized-stem groups into distinct captures, prefetching only EXIF timestamps
/// that cannot be resolved by path/format heuristics in parallel via Rayon.
pub(super) fn cluster_capture_groups(
    stem_groups: std::collections::BTreeMap<String, Vec<PathBuf>>,
    taken_times: &mut HashMap<PathBuf, Option<i64>>,
    cancel: Option<&std::sync::atomic::AtomicBool>,
    emit_progress: &(dyn Fn(u32, u32, &str, bool) + Sync),
) -> Vec<Vec<PathBuf>> {
    use std::sync::atomic::{AtomicU32, Ordering};
    let is_cancelled = || cancel.is_some_and(|c| c.load(Ordering::Relaxed));

    let total_groups = stem_groups.len() as u32;
    let mut capture_groups: Vec<Vec<PathBuf>> = Vec::with_capacity(stem_groups.len());
    let mut multi_groups: Vec<Vec<PathBuf>> = Vec::new();
    for (_stem, group) in stem_groups {
        if group.len() <= 1 {
            if !group.is_empty() {
                capture_groups.push(group);
            }
        } else {
            multi_groups.push(group);
        }
    }

    if is_cancelled() {
        return Vec::new();
    }

    // Collect only paths inside multi-item stem groups that actually need EXIF disambiguation.
    let mut exif_needed_set: HashSet<PathBuf> = HashSet::new();
    let mut precomputed_meta: Vec<Vec<(bool, bool)>> = Vec::with_capacity(multi_groups.len());
    for group in &multi_groups {
        let flags: Vec<(bool, bool)> = group
            .iter()
            .map(|p| (is_raw_format(p), path_has_export_dir(p)))
            .collect();
        let cands: Vec<ClusterCandidate<'_>> = group
            .iter()
            .zip(&flags)
            .map(|(p, &(is_raw, is_export_dir))| ClusterCandidate {
                path: p.as_path(),
                parent: p.parent(),
                is_raw,
                is_export_dir,
                taken_time: taken_times.get(p).copied().flatten(),
            })
            .collect();
        for i in 0..cands.len() {
            for j in (i + 1)..cands.len() {
                if could_need_exif(&cands[i], &cands[j]) {
                    if !taken_times.contains_key(cands[i].path) {
                        exif_needed_set.insert(cands[i].path.to_path_buf());
                    }
                    if !taken_times.contains_key(cands[j].path) {
                        exif_needed_set.insert(cands[j].path.to_path_buf());
                    }
                }
            }
        }
        precomputed_meta.push(flags);
    }

    if !exif_needed_set.is_empty() && !is_cancelled() {
        let exif_needed: Vec<PathBuf> = exif_needed_set.into_iter().collect();
        let total_exif = exif_needed.len() as u32;
        let done_exif = AtomicU32::new(0);
        let extracted: Vec<(PathBuf, Option<i64>)> = exif_needed
            .into_par_iter()
            .filter_map(|p| {
                if is_cancelled() {
                    return None;
                }
                let t = crate::raw::extract_metadata(&p).ok().and_then(|m| m.taken_time);
                let done = done_exif.fetch_add(1, Ordering::Relaxed) + 1;
                if done < total_exif {
                    emit_progress(done, total_exif, "exif:Reading timestamps…", done == 1);
                }
                Some((p, t))
            })
            .collect();
        if !is_cancelled() {
            emit_progress(total_exif, total_exif, "exif:Reading timestamps…", true);
        }
        for (p, t) in extracted {
            taken_times.insert(p, t);
        }
    }

    if is_cancelled() {
        return Vec::new();
    }

    let total_multi = multi_groups.len() as u32;
    if total_multi == 0 {
        emit_progress(total_groups, total_groups, "masters:Resolving masters…", true);
        return capture_groups;
    }

    for (m_idx, (group, flags)) in multi_groups.into_iter().zip(precomputed_meta).enumerate() {
        if is_cancelled() {
            return Vec::new();
        }
        let cands: Vec<ClusterCandidate<'_>> = group
            .iter()
            .zip(flags)
            .map(|(p, (is_raw, is_export_dir))| ClusterCandidate {
                path: p.as_path(),
                parent: p.parent(),
                is_raw,
                is_export_dir,
                taken_time: taken_times.get(p).copied().flatten(),
            })
            .collect();
        let mut partitioned: Vec<Vec<usize>> = Vec::new();
        for idx in 0..cands.len() {
            let item = &cands[idx];
            let mut matched = false;
            for cluster in &mut partitioned {
                if cluster
                    .iter()
                    .any(|&existing_idx| are_same_capture_candidate(&cands[existing_idx], item))
                {
                    cluster.push(idx);
                    matched = true;
                    break;
                }
            }
            if !matched {
                partitioned.push(vec![idx]);
            }
        }
        let mut slots: Vec<Option<PathBuf>> = group.into_iter().map(Some).collect();
        for cluster in partitioned {
            let items: Vec<PathBuf> = cluster.into_iter().filter_map(|i| slots[i].take()).collect();
            if !items.is_empty() {
                capture_groups.push(items);
            }
        }
        let done = (m_idx + 1) as u32;
        emit_progress(
            done,
            total_multi,
            "masters:Resolving masters…",
            done == 1 || done == total_multi,
        );
    }

    capture_groups
}

pub(super) struct WinnerSelection {
    pub winning_candidates: Vec<(PathBuf, Vec<PathBuf>)>,
    pub raw_over_jpeg_suppressed: u32,
    pub duplicate_clones_suppressed: u32,
}

/// Selects the highest-precedence master negative for each capture group in parallel via Rayon.
pub(super) fn select_winning_candidates(
    capture_groups: Vec<Vec<PathBuf>>,
    deduplicate_raw_over_jpeg: bool,
    src_records: &HashMap<String, PhotoRecord>,
    cancel: Option<&std::sync::atomic::AtomicBool>,
    emit_progress: &(dyn Fn(u32, u32, &str, bool) + Sync),
) -> WinnerSelection {
    use std::sync::atomic::{AtomicU32, Ordering};
    let is_cancelled = || cancel.is_some_and(|c| c.load(Ordering::Relaxed));

    if is_cancelled() {
        return WinnerSelection {
            winning_candidates: Vec::new(),
            raw_over_jpeg_suppressed: 0,
            duplicate_clones_suppressed: 0,
        };
    }

    if !deduplicate_raw_over_jpeg {
        let winning_candidates = capture_groups
            .into_iter()
            .flatten()
            .map(|item| (item, Vec::new()))
            .collect();
        return WinnerSelection {
            winning_candidates,
            raw_over_jpeg_suppressed: 0,
            duplicate_clones_suppressed: 0,
        };
    }

    let mut singletons: Vec<(PathBuf, Vec<PathBuf>)> = Vec::new();
    let mut multi_groups: Vec<Vec<PathBuf>> = Vec::new();
    for group in capture_groups {
        if group.len() == 1 {
            if let Some(only) = group.into_iter().next() {
                singletons.push((only, Vec::new()));
            }
        } else if !group.is_empty() {
            multi_groups.push(group);
        }
    }

    let total_multi = multi_groups.len() as u32;
    let done_counter = AtomicU32::new(0);
    let scored_results: Vec<(PathBuf, Vec<PathBuf>, u32, u32)> = multi_groups
        .into_par_iter()
        .filter_map(|mut group| {
            if is_cancelled() {
                return None;
            }
            group.sort_by_cached_key(|p| score_candidate_cached(p, src_records));
            let mut iter = group.into_iter();
            let winner = iter.next()?;
            let winner_is_raw = is_raw_format(&winner);
            let siblings: Vec<PathBuf> = iter.collect();
            let mut raw_over_jpeg = 0u32;
            let mut dup_clones = 0u32;
            for sib in &siblings {
                if !is_raw_format(sib) && winner_is_raw {
                    raw_over_jpeg += 1;
                } else {
                    dup_clones += 1;
                }
            }
            let done = done_counter.fetch_add(1, Ordering::Relaxed) + 1;
            if done < total_multi {
                emit_progress(done, total_multi, "select:Selecting masters…", done == 1);
            }
            Some((winner, siblings, raw_over_jpeg, dup_clones))
        })
        .collect();

    if is_cancelled() {
        return WinnerSelection {
            winning_candidates: Vec::new(),
            raw_over_jpeg_suppressed: 0,
            duplicate_clones_suppressed: 0,
        };
    }
    if total_multi > 0 {
        emit_progress(total_multi, total_multi, "select:Selecting masters…", true);
    }

    let mut raw_over_jpeg_suppressed = 0u32;
    let mut duplicate_clones_suppressed = 0u32;
    singletons.reserve(scored_results.len());
    for (winner, siblings, roj, dup) in scored_results {
        raw_over_jpeg_suppressed += roj;
        duplicate_clones_suppressed += dup;
        singletons.push((winner, siblings));
    }
    WinnerSelection {
        winning_candidates: singletons,
        raw_over_jpeg_suppressed,
        duplicate_clones_suppressed,
    }
}

pub(super) fn path_has_export_dir(p: &Path) -> bool {
    const EXPORT_DIRS: &[&str] = &[
        "export", "exports", "output", "outputs", "darktable", "processed", "web", "jpeg",
        "jpegs", "jpg", "jpgs", "proof", "proofs", "lyft",
    ];
    p.parent().is_some_and(|parent| {
        parent.components().any(|c| {
            let s = c.as_os_str().to_string_lossy().to_ascii_lowercase();
            EXPORT_DIRS.contains(&s.as_str())
        })
    })
}

pub(super) fn are_same_capture_cached(
    p1: &Path,
    p2: &Path,
    taken_times: &mut HashMap<PathBuf, Option<i64>>,
) -> bool {
    // 0. If both capture timestamps are already known (e.g. from catalog DB or cache), trust them first.
    if let (Some(&Some(t1)), Some(&Some(t2))) = (taken_times.get(p1), taken_times.get(p2)) {
        return (t1 - t2).abs() <= 5;
    }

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

    // 3. Dedicated export/proof parent folder names indicate derivative clone
    // (never match file extensions like `.jpg` or library root `"First Proof Library"`).
    if path_has_export_dir(p1) || path_has_export_dir(p2) {
        return true;
    }

    // 4. Nested or common parent directory
    if let (Some(parent1), Some(parent2)) = (p1.parent(), p2.parent()) {
        if parent1.starts_with(parent2) || parent2.starts_with(parent1) {
            return true;
        }
    }

    // 5. Memoized EXIF capture timestamp lookup (at most one disk read per unique path).
    let t1 = *taken_times
        .entry(p1.to_path_buf())
        .or_insert_with(|| crate::raw::extract_metadata(p1).ok().and_then(|m| m.taken_time));
    let t2 = *taken_times
        .entry(p2.to_path_buf())
        .or_insert_with(|| crate::raw::extract_metadata(p2).ok().and_then(|m| m.taken_time));
    if let (Some(t1), Some(t2)) = (t1, t2) {
        return (t1 - t2).abs() <= 5;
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

    if path_has_export_dir(p1) || path_has_export_dir(p2) {
        return true;
    }

    if let (Some(parent1), Some(parent2)) = (p1.parent(), p2.parent()) {
        if parent1.starts_with(parent2) || parent2.starts_with(parent1) {
            return true;
        }
    }

    false
}

