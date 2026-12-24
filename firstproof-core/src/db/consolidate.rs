use super::*;
use std::path::{Path, PathBuf};

#[derive(uniffi::Record, Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TransferredPhotoRecord {
    pub source_path: String,
    pub dest_path: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum DuplicateMatchKind {
    ExactCopy,
    DestinationOutranksSource,
    CfaEquivalentRawDng,
}

#[derive(Debug, Clone)]
pub(super) struct DuplicateMatch {
    pub dest_path: PathBuf,
    pub kind: DuplicateMatchKind,
    pub cfa_verified: bool,
}

/// Validates that no source path overlaps with `base_dest` (either inside it or containing it)
/// when destructive/move consolidation is active. Re-importing a separate session folder whose
/// contents were previously copied into `base_dest` is explicitly allowed.
pub(super) fn validate_no_self_overlap(
    source_paths: &[String],
    base_dest: &Path,
) -> std::result::Result<(), String> {
    let canon_dest = fs::canonicalize(base_dest)
        .map_err(|e| format!("Failed to resolve destination library path: {}", e))?;

    for src_str in source_paths {
        let src_path = Path::new(src_str);
        if !src_path.exists() {
            continue;
        }
        let canon_src = fs::canonicalize(src_path)
            .map_err(|e| format!("Failed to resolve source path {}: {}", src_path.display(), e))?;

        if canon_src == canon_dest {
            return Err(
                "Cannot consolidate a library folder into itself. Choose an external or separate session folder."
                    .to_string(),
            );
        }
        if canon_src.starts_with(&canon_dest) {
            return Err(format!(
                "Cannot consolidate \"{}\": it already lives inside the destination Main Library.",
                src_path.display()
            ));
        }
        if canon_dest.starts_with(&canon_src) {
            return Err(format!(
                "Cannot consolidate \"{}\": it contains the destination Main Library.",
                src_path.display()
            ));
        }
    }

    Ok(())
}

/// Verifies on live disk state (never SQLite alone) that a skipped source duplicate
/// is genuinely redundant against `matched.dest_path` before marking it safe to reclaim.
pub(super) fn verify_duplicate_for_reclamation(
    src_path: &Path,
    matched: &DuplicateMatch,
    src_size: i64,
    src_stem_norm: &str,
) -> std::result::Result<(), String> {
    if !src_path.exists() {
        return Err("source file is missing".to_string());
    }
    let dst_meta = fs::metadata(&matched.dest_path).map_err(|_| {
        format!(
            "matched library file is missing on disk ({})",
            matched.dest_path.display()
        )
    })?;
    if !dst_meta.is_file() || dst_meta.len() == 0 {
        return Err(format!(
            "matched library file is empty or invalid ({})",
            matched.dest_path.display()
        ));
    }

    let canon_src = fs::canonicalize(src_path)
        .map_err(|e| format!("could not canonicalize source ({})", e))?;
    let canon_dst = fs::canonicalize(&matched.dest_path)
        .map_err(|e| format!("could not canonicalize destination ({})", e))?;
    if canon_src == canon_dst {
        return Err("source and destination resolve to the exact same file".to_string());
    }

    match matched.kind {
        DuplicateMatchKind::ExactCopy => {
            match crate::checksum::verify_files_identical(src_path, &matched.dest_path) {
                Ok(true) => Ok(()),
                Ok(false) => Err(format!(
                    "SHA-256 content differs from {}",
                    matched.dest_path.display()
                )),
                Err(e) => Err(format!("SHA-256 verification I/O error: {}", e)),
            }
        }
        DuplicateMatchKind::DestinationOutranksSource => {
            let dst_size = dst_meta.len() as i64;
            if is_strict_rank_upgrade(&matched.dest_path, src_path, src_stem_norm)
                && destination_outranks_source(
                    &matched.dest_path,
                    dst_size,
                    src_path,
                    src_size,
                    src_stem_norm,
                )
            {
                Ok(())
            } else {
                Err(format!(
                    "matched file {} does not strictly outrank source and sizes differ ({} vs {})",
                    matched.dest_path.display(),
                    dst_size,
                    src_size
                ))
            }
        }
        DuplicateMatchKind::CfaEquivalentRawDng => {
            if matched.cfa_verified {
                return Ok(());
            }
            let raw_dng_ok = if is_proprietary_raw(src_path) && is_dng(&matched.dest_path) {
                crate::dng::verify_dng_file(src_path, &matched.dest_path)
            } else if is_proprietary_raw(&matched.dest_path) && is_dng(src_path) {
                crate::dng::verify_dng_file(&matched.dest_path, src_path)
            } else {
                return Err("not a proprietary RAW / DNG pair".to_string());
            };
            match raw_dng_ok {
                Ok(true) => Ok(()),
                Ok(false) => Err(format!(
                    "RAW CFA sensor data differs from {}",
                    matched.dest_path.display()
                )),
                Err(e) => Err(format!("CFA verification error: {}", e)),
            }
        }
    }
}

pub(super) fn find_duplicate_match(
    src_db: &Database,
    src_path: &Path,
    src_size: i64,
    src_stem_norm: &str,
    src_file_name_lower: &str,
    dest_file_path: &Path,
    dest_by_name_and_size: &HashMap<(String, i64), Vec<PathBuf>>,
    dest_by_stem: &HashMap<String, Vec<PhotoRecord>>,
) -> Option<DuplicateMatch> {
    let src_ext_lower = src_path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();

    // 1. Direct match in destination folder
    if dest_file_path.exists() {
        if let Ok(dst_meta) = fs::metadata(dest_file_path) {
            let dst_size = dst_meta.len() as i64;
            if destination_outranks_source(dest_file_path, dst_size, src_path, src_size, src_stem_norm)
            {
                let dest_ext_lower = dest_file_path
                    .extension()
                    .map(|e| e.to_string_lossy().to_lowercase())
                    .unwrap_or_default();
                let kind = if dst_size == src_size && src_size > 0 && dest_ext_lower == src_ext_lower {
                    DuplicateMatchKind::ExactCopy
                } else {
                    DuplicateMatchKind::DestinationOutranksSource
                };
                return Some(DuplicateMatch {
                    dest_path: dest_file_path.to_path_buf(),
                    kind,
                    cfa_verified: false,
                });
            }
        }
    }

    // 1b. Sibling clean Archival DNG in destination subfolder matching incoming proprietary RAW via live CFA SHA-256
    if is_proprietary_raw(src_path) {
        let sibling_dng = dest_file_path.with_extension("dng");
        if sibling_dng.exists()
            && is_clean_stem(&sibling_dng, src_stem_norm)
            && crate::dng::verify_dng_file(src_path, &sibling_dng).unwrap_or(false)
        {
            return Some(DuplicateMatch {
                dest_path: sibling_dng,
                kind: DuplicateMatchKind::CfaEquivalentRawDng,
                cfa_verified: true,
            });
        }
    }

    // 2. Exact filename + size match anywhere in destination library
    if src_size > 0 {
        if let Some(paths) = dest_by_name_and_size.get(&(src_file_name_lower.to_string(), src_size)) {
            if let Some(dest_p) = paths.iter().find(|p| p.exists()).or_else(|| paths.first()) {
                return Some(DuplicateMatch {
                    dest_path: dest_p.clone(),
                    kind: DuplicateMatchKind::ExactCopy,
                    cfa_verified: false,
                });
            }
        }
    }

    // 3. Capture match in destination library across all folders
    if let Some(existing_records) = dest_by_stem.get(src_stem_norm) {
        let src_path_str = src_path.to_string_lossy().to_string();
        let src_record = src_db.get_photo(&src_path_str).ok().flatten();
        for dest_r in existing_records {
            let dest_p = Path::new(&dest_r.file_path);

            // RAW <-> clean Archival DNG pairs require live CFA SHA-256 identity rather than filename heuristics.
            if is_dng(dest_p) && is_proprietary_raw(src_path) && is_clean_stem(dest_p, src_stem_norm) {
                if dest_p.exists() && crate::dng::verify_dng_file(src_path, dest_p).unwrap_or(false) {
                    return Some(DuplicateMatch {
                        dest_path: dest_p.to_path_buf(),
                        kind: DuplicateMatchKind::CfaEquivalentRawDng,
                        cfa_verified: true,
                    });
                }
                continue;
            }
            if is_proprietary_raw(dest_p) && is_dng(src_path) && is_clean_stem(src_path, src_stem_norm) {
                if dest_p.exists() && crate::dng::verify_dng_file(dest_p, src_path).unwrap_or(false) {
                    return Some(DuplicateMatch {
                        dest_path: dest_p.to_path_buf(),
                        kind: DuplicateMatchKind::CfaEquivalentRawDng,
                        cfa_verified: true,
                    });
                }
                continue;
            }

            let is_same_capture = if dest_r.file_size == src_size && src_size > 0 {
                true
            } else if let (Some(t_dest), Some(t_src)) = (
                dest_r.taken_time,
                src_record.as_ref().and_then(|r| r.taken_time),
            ) {
                (t_dest - t_src).abs() <= 5
            } else {
                are_same_capture(dest_p, src_path)
            };

            if is_same_capture
                && destination_outranks_source(dest_p, dest_r.file_size, src_path, src_size, src_stem_norm)
            {
                let dest_ext_lower = dest_p
                    .extension()
                    .map(|e| e.to_string_lossy().to_lowercase())
                    .unwrap_or_default();
                let kind = if dest_r.file_size == src_size && src_size > 0 && dest_ext_lower == src_ext_lower
                {
                    DuplicateMatchKind::ExactCopy
                } else {
                    DuplicateMatchKind::DestinationOutranksSource
                };
                return Some(DuplicateMatch {
                    dest_path: dest_p.to_path_buf(),
                    kind,
                    cfa_verified: false,
                });
            }
        }
    }

    None
}

pub(super) fn resolve_unique_destination_path(
    dest_folder: &Path,
    file_name: &std::ffi::OsStr,
) -> PathBuf {
    let mut target = dest_folder.join(file_name);
    if !target.exists() {
        return target;
    }
    let p = Path::new(file_name);
    let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("photo");
    let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("");
    let mut counter = 1;
    loop {
        let new_name = if ext.is_empty() {
            format!("{}_{}", stem, counter)
        } else {
            format!("{}_{}.{}", stem, counter, ext)
        };
        target = dest_folder.join(new_name);
        if !target.exists() {
            return target;
        }
        counter += 1;
    }
}

fn is_proprietary_raw(path: &Path) -> bool {
    format_tier(path) == 0
}

fn is_dng(path: &Path) -> bool {
    format_tier(path) == 1
}

fn is_clean_stem(path: &Path, normalized_stem: &str) -> bool {
    path.file_stem()
        .map(|s| s.to_string_lossy().to_lowercase() == normalized_stem)
        .unwrap_or(false)
}

fn format_tier(path: &Path) -> u8 {
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    if is_raw_format(path) {
        if ext == "dng" {
            1
        } else {
            0
        }
    } else {
        2
    }
}

/// Returns true only if `dest_path` is strictly higher quality/precedence than `src_path`
/// (higher sensor format tier, or clean original stem vs edited/derivative clone).
pub(super) fn is_strict_rank_upgrade(
    dest_path: &Path,
    src_path: &Path,
    normalized_stem: &str,
) -> bool {
    let dest_tier = format_tier(dest_path);
    let src_tier = format_tier(src_path);
    if dest_tier < src_tier {
        return true;
    }
    if src_tier < dest_tier {
        return false;
    }
    let dest_stem = dest_path
        .file_stem()
        .map(|s| s.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let src_stem = src_path
        .file_stem()
        .map(|s| s.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    dest_stem == normalized_stem && src_stem != normalized_stem
}

/// Returns true if the destination photo already in the library has equal or higher precedence than the source photo.
/// If the library only has a derivative and the source photo is a true original negative, returns false (allowing original to be imported).
pub(super) fn destination_outranks_source(
    dest_path: &Path,
    _dest_size: i64,
    src_path: &Path,
    _src_size: i64,
    normalized_stem: &str,
) -> bool {
    let dest_format_tier = format_tier(dest_path);
    let src_format_tier = format_tier(src_path);

    if src_format_tier < dest_format_tier {
        return false;
    }
    if dest_format_tier < src_format_tier {
        return true;
    }

    let dest_stem = dest_path
        .file_stem()
        .map(|s| s.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let src_stem = src_path
        .file_stem()
        .map(|s| s.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let dest_is_clean = dest_stem == normalized_stem;
    let src_is_clean = src_stem == normalized_stem;

    if !dest_is_clean && src_is_clean {
        return false;
    }
    if dest_is_clean && !src_is_clean {
        return true;
    }

    true
}

pub(super) fn build_verified_duplicate_target(
    master_path: &Path,
    collect_takeout_sidecars: bool,
) -> super::VerifiedDuplicateTarget {
    let mut extra_sidecar_paths = Vec::new();
    if collect_takeout_sidecars {
        if let Some(json_path) = takeout::match_takeout_json(master_path) {
            if json_path.exists() {
                extra_sidecar_paths.push(json_path.to_string_lossy().to_string());
            }
        }
    }
    super::VerifiedDuplicateTarget {
        master_path: master_path.to_string_lossy().to_string(),
        extra_sidecar_paths,
    }
}

pub(super) fn dedup_verified_targets(
    targets: Vec<super::VerifiedDuplicateTarget>,
) -> Vec<super::VerifiedDuplicateTarget> {
    let mut index_by_master: HashMap<String, usize> = HashMap::with_capacity(targets.len());
    let mut out: Vec<super::VerifiedDuplicateTarget> = Vec::with_capacity(targets.len());
    for target in targets {
        if let Some(&idx) = index_by_master.get(&target.master_path) {
            for extra in target.extra_sidecar_paths {
                if !out[idx].extra_sidecar_paths.contains(&extra) {
                    out[idx].extra_sidecar_paths.push(extra);
                }
            }
        } else {
            index_by_master.insert(target.master_path.clone(), out.len());
            out.push(target);
        }
    }
    out
}

impl Database {
    /// Removes specific `file_paths` from any existing catalog DB associated with `folder`
    /// (both portable `<folder>/.firstproof/catalog.db` and Application Support index)
    /// without creating a catalog file if one does not already exist.
    pub fn prune_catalog_paths<P: AsRef<Path>>(
        folder: P,
        file_paths: &[String],
    ) -> std::result::Result<u32, String> {
        if file_paths.is_empty() {
            return Ok(0);
        }

        let mut total_deleted = 0u32;
        let mut seen_catalog_paths: HashSet<PathBuf> = HashSet::new();

        for portable in [true, false] {
            let catalog_path = Self::resolve_catalog_path(folder.as_ref(), portable);
            if !catalog_path.exists() || !seen_catalog_paths.insert(catalog_path.clone()) {
                continue;
            }

            let db = Self::open(&catalog_path).map_err(|e| e.to_string())?;
            let deleted = {
                let mut conn = db.conn.lock().unwrap_or_else(|e| e.into_inner());
                let tx = conn.transaction().map_err(|e| e.to_string())?;
                let mut count = 0u32;
                {
                    let mut stmt = tx
                        .prepare_cached("DELETE FROM photos WHERE file_path = ?1")
                        .map_err(|e| e.to_string())?;
                    for path in file_paths {
                        let changed = stmt.execute([path]).map_err(|e| e.to_string())?;
                        count += changed as u32;
                    }
                }
                tx.commit().map_err(|e| e.to_string())?;
                let _ = conn.execute_batch("PRAGMA wal_checkpoint(PASSIVE);");
                count
            };
            total_deleted += deleted;
        }

        Ok(total_deleted)
    }
}
