use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Component, Path, PathBuf};

use walkdir::WalkDir;

const IGNORED_METADATA_FILENAMES: &[&str] = &[".DS_Store", "Thumbs.db"];

/// Result of inspecting a consolidated source folder before moving it to OS Trash.
#[derive(uniffi::Enum, Clone, Debug, PartialEq, Eq)]
pub enum DrainedFolderEvaluation {
    SafeToTrash,
    UnsafeProtectedRoot { reason: String },
    HasRemainingFiles { count: u32, sample_names: Vec<String> },
}

/// Input specification describing a master file and any extra paired sidecars (e.g. Takeout JSON).
#[derive(uniffi::Record, Clone, Debug, PartialEq, Eq)]
pub struct TrashTargetSpec {
    pub master_path: String,
    pub extra_sidecar_paths: Vec<String>,
}

/// Resolved trash batch entry with master size and deduplicated companion sidecar paths.
#[derive(uniffi::Record, Clone, Debug, PartialEq, Eq)]
pub struct PlannedTrashTarget {
    pub master_path: String,
    pub master_size_bytes: u64,
    pub sidecar_paths: Vec<String>,
}

/// Normalizes a path lexically (collapsing `.` and `..` without touching the filesystem).
fn lexical_normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                if matches!(out.components().next_back(), Some(Component::Normal(_))) {
                    out.pop();
                } else if !out.has_root() {
                    out.push(component.as_os_str());
                }
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// Resolves symlinks on the deepest existing ancestor, then appends any normalized
/// non-existent suffix so symlinked parents (e.g. macOS `/var` -> `/private/var`) stay consistent.
fn canonical_or_lexical(path: &Path) -> PathBuf {
    let normalized = lexical_normalize(path);
    if let Ok(canon) = fs::canonicalize(&normalized) {
        return canon;
    }

    let mut suffix: Vec<std::ffi::OsString> = Vec::new();
    let mut cursor = normalized.as_path();
    while let Some(name) = cursor.file_name() {
        suffix.push(name.to_os_string());
        let Some(parent) = cursor.parent() else {
            break;
        };
        if let Ok(canon_parent) = fs::canonicalize(parent) {
            let mut resolved = canon_parent;
            for part in suffix.into_iter().rev() {
                resolved.push(part);
            }
            return resolved;
        }
        cursor = parent;
    }
    normalized
}

/// Returns deduplicated companion XMP sidecar paths (`<stem>.xmp`, `<stem>.XMP`,
/// `<file>.<ext>.xmp`, and `<file>.<ext>.XMP`) for a master photo path, excluding the master itself.
pub fn companion_sidecar_paths(master_path: &Path) -> Vec<PathBuf> {
    let normalized_master = lexical_normalize(master_path);
    let stem_lower = lexical_normalize(&master_path.with_extension("xmp"));
    let stem_upper = lexical_normalize(&master_path.with_extension("XMP"));
    let full_lower = lexical_normalize(&PathBuf::from(format!("{}.xmp", master_path.to_string_lossy())));
    let full_upper = lexical_normalize(&PathBuf::from(format!("{}.XMP", master_path.to_string_lossy())));

    let mut result = Vec::with_capacity(4);
    let mut seen: HashSet<PathBuf> = HashSet::new();
    seen.insert(normalized_master);

    for candidate in [stem_lower, stem_upper, full_lower, full_upper] {
        if seen.insert(candidate.clone()) {
            result.push(candidate);
        }
    }
    result
}

/// Deduplicates trash targets by `master_path`, merges extra sidecars, looks up master file size,
/// and resolves deduplicated companion XMP + extra sidecar paths per master.
pub fn plan_trash_targets(targets: &[TrashTargetSpec]) -> Vec<PlannedTrashTarget> {
    let mut merged: Vec<(String, Vec<String>)> = Vec::new();
    let mut index_by_master: HashMap<String, usize> = HashMap::new();

    for target in targets {
        if let Some(&idx) = index_by_master.get(&target.master_path) {
            merged[idx].1.extend(target.extra_sidecar_paths.iter().cloned());
        } else {
            index_by_master.insert(target.master_path.clone(), merged.len());
            merged.push((target.master_path.clone(), target.extra_sidecar_paths.clone()));
        }
    }

    merged
        .into_iter()
        .map(|(master_path, extra_sidecars)| {
            let master = Path::new(&master_path);
            let master_size_bytes = fs::metadata(master).map(|m| m.len()).unwrap_or(0);
            let mut sidecar_paths = Vec::new();
            let mut seen: HashSet<PathBuf> = HashSet::new();

            for candidate in companion_sidecar_paths(master) {
                if seen.insert(candidate.clone()) {
                    sidecar_paths.push(candidate.to_string_lossy().into_owned());
                }
            }
            for raw in extra_sidecars {
                let norm = lexical_normalize(Path::new(&raw));
                if seen.insert(norm.clone()) {
                    sidecar_paths.push(norm.to_string_lossy().into_owned());
                }
            }

            PlannedTrashTarget {
                master_path,
                master_size_bytes,
                sidecar_paths,
            }
        })
        .collect()
}

fn is_mounted_volume_root(components: &[String]) -> bool {
    // Expect leading "/" at components[0]
    if components.first().map(String::as_str) != Some("/") {
        return false;
    }
    match components.get(1).map(String::as_str) {
        // macOS: /Volumes, /Volumes/<vol>
        Some("Volumes") => components.len() <= 3,
        // Linux: /mnt, /mnt/<vol>
        Some("mnt") => components.len() <= 3,
        // Linux: /media, /media/<user>, /media/<user>/<vol>
        Some("media") => components.len() <= 4,
        // Linux: /run/media, /run/media/<user>, /run/media/<user>/<vol>
        Some("run") if components.get(2).map(String::as_str) == Some("media") => {
            components.len() <= 5
        }
        _ => false,
    }
}

fn protected_root_violation(canon_folder: &Path, canon_dest: &Path) -> Option<String> {
    let components: Vec<String> = canon_folder
        .components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect();

    if canon_folder == Path::new("/")
        || components.as_slice() == ["/", "Volumes"]
        || components.as_slice() == ["/", "Users"]
        || components.as_slice() == ["/", "home"]
        || components.as_slice() == ["/", "mnt"]
        || components.as_slice() == ["/", "media"]
        || components.as_slice() == ["/", "run", "media"]
    {
        return Some("System root paths cannot be moved to Trash".to_string());
    }

    if is_mounted_volume_root(&components) {
        return Some("Mounted volume roots cannot be moved to Trash".to_string());
    }

    let mut protected_user_dirs: Vec<PathBuf> = Vec::new();
    if let Ok(home) = std::env::var("HOME") {
        if !home.is_empty() {
            let home_path = PathBuf::from(&home);
            protected_user_dirs.push(canonical_or_lexical(&home_path));
            for sub in ["Pictures", "Desktop", "Documents", "Downloads"] {
                protected_user_dirs.push(canonical_or_lexical(&home_path.join(sub)));
            }
        }
    }
    if let Ok(xdg_pics) = std::env::var("XDG_PICTURES_DIR") {
        if !xdg_pics.is_empty() {
            protected_user_dirs.push(canonical_or_lexical(Path::new(&xdg_pics)));
        }
    }
    if protected_user_dirs.iter().any(|dir| dir == canon_folder) {
        return Some("Standard user folder cannot be moved to Trash".to_string());
    }

    if canon_folder == canon_dest || canon_folder.starts_with(canon_dest) {
        return Some("Main Library folders cannot be moved to Trash".to_string());
    }
    if canon_dest.starts_with(canon_folder) {
        return Some("Folders containing the Main Library cannot be moved to Trash".to_string());
    }

    None
}

/// Evaluates whether a source session folder is safe to move to OS Trash after consolidation.
/// Only empty directories, `.firstproof/` catalog directories, and `.DS_Store` / `Thumbs.db`
/// metadata files may remain.
pub fn evaluate_folder_for_trash_after_consolidation(
    folder_path: &Path,
    destination_folder: &Path,
) -> DrainedFolderEvaluation {
    let canon_folder = canonical_or_lexical(folder_path);
    let canon_dest = canonical_or_lexical(destination_folder);

    let meta = match fs::metadata(&canon_folder) {
        Ok(m) => m,
        Err(_) => {
            return DrainedFolderEvaluation::UnsafeProtectedRoot {
                reason: "Source path is not an existing folder".to_string(),
            };
        }
    };
    if !meta.is_dir() {
        return DrainedFolderEvaluation::UnsafeProtectedRoot {
            reason: "Source path is not an existing folder".to_string(),
        };
    }

    if let Some(reason) = protected_root_violation(&canon_folder, &canon_dest) {
        return DrainedFolderEvaluation::UnsafeProtectedRoot { reason };
    }

    let mut remaining_count: u32 = 0;
    let mut sample_names: Vec<String> = Vec::new();

    let walker = WalkDir::new(&canon_folder)
        .follow_links(false)
        .sort_by_file_name()
        .into_iter()
        .filter_entry(|entry| {
            !(entry.depth() > 0
                && entry.file_type().is_dir()
                && !entry.path_is_symlink()
                && entry.file_name() == ".firstproof")
        });

    for entry_res in walker {
        let entry = match entry_res {
            Ok(e) => e,
            Err(_) => {
                return DrainedFolderEvaluation::UnsafeProtectedRoot {
                    reason: "Unable to inspect remaining folder contents".to_string(),
                };
            }
        };
        if entry.depth() == 0 {
            continue;
        }
        if entry.file_type().is_dir() && !entry.path_is_symlink() {
            continue;
        }
        let name = entry.file_name().to_string_lossy();
        if IGNORED_METADATA_FILENAMES.contains(&name.as_ref()) {
            continue;
        }
        remaining_count = remaining_count.saturating_add(1);
        if sample_names.len() < 3 {
            sample_names.push(name.into_owned());
        }
    }

    if remaining_count > 0 {
        DrainedFolderEvaluation::HasRemainingFiles {
            count: remaining_count,
            sample_names,
        }
    } else {
        DrainedFolderEvaluation::SafeToTrash
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEST_SEQ: AtomicU64 = AtomicU64::new(1);

    fn temp_dir(prefix: &str) -> PathBuf {
        let seq = TEST_SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("{prefix}_{}_{}", std::process::id(), seq));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn lexical_normalize_preserves_root_on_leading_parent_segments() {
        assert_eq!(lexical_normalize(Path::new("/..")), PathBuf::from("/"));
        assert_eq!(
            lexical_normalize(Path::new("/photos/../../x")),
            PathBuf::from("/x")
        );
        assert_eq!(
            lexical_normalize(Path::new("a/b/../c")),
            PathBuf::from("a/c")
        );
    }

    #[test]
    fn companion_sidecar_paths_returns_stem_and_full_xmp_case_variants() {
        let paths = companion_sidecar_paths(Path::new("/photos/DSC_0001.CR2"));
        assert_eq!(
            paths,
            vec![
                PathBuf::from("/photos/DSC_0001.xmp"),
                PathBuf::from("/photos/DSC_0001.XMP"),
                PathBuf::from("/photos/DSC_0001.CR2.xmp"),
                PathBuf::from("/photos/DSC_0001.CR2.XMP"),
            ]
        );
    }

    #[test]
    fn plan_trash_targets_dedups_masters_merges_sidecars_and_reads_size() {
        let dir = temp_dir("fp_trash_plan");
        let master = dir.join("IMG_0001.CR2");
        fs::write(&master, b"1234567890").unwrap();
        let master_str = master.to_string_lossy().into_owned();

        let planned = plan_trash_targets(&[
            TrashTargetSpec {
                master_path: master_str.clone(),
                extra_sidecar_paths: vec![dir.join("IMG_0001.CR2.json").to_string_lossy().into_owned()],
            },
            TrashTargetSpec {
                master_path: master_str.clone(),
                extra_sidecar_paths: vec![
                    dir.join("IMG_0001.CR2.json").to_string_lossy().into_owned(),
                    dir.join("IMG_0001.xmp").to_string_lossy().into_owned(),
                ],
            },
        ]);

        assert_eq!(planned.len(), 1);
        assert_eq!(planned[0].master_size_bytes, 10);
        assert_eq!(planned[0].sidecar_paths.len(), 5);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn evaluate_drained_folder_ignores_firstproof_and_metadata_files() {
        let root = temp_dir("fp_trash_drained");
        let source = root.join("session");
        let dest = root.join("library");
        fs::create_dir_all(source.join(".firstproof")).unwrap();
        fs::create_dir_all(source.join("empty_sub")).unwrap();
        fs::create_dir_all(&dest).unwrap();
        fs::write(source.join(".firstproof").join("catalog.db"), b"db").unwrap();
        fs::write(source.join(".DS_Store"), b"ds").unwrap();
        fs::write(source.join("Thumbs.db"), b"tb").unwrap();

        assert_eq!(
            evaluate_folder_for_trash_after_consolidation(&source, &dest),
            DrainedFolderEvaluation::SafeToTrash
        );

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn evaluate_drained_folder_reports_remaining_non_photo_files() {
        let root = temp_dir("fp_trash_remaining");
        let source = root.join("session");
        let dest = root.join("library");
        fs::create_dir_all(&source).unwrap();
        fs::create_dir_all(&dest).unwrap();
        fs::write(source.join("clip.mov"), b"vid").unwrap();
        fs::write(source.join("notes.txt"), b"txt").unwrap();

        assert_eq!(
            evaluate_folder_for_trash_after_consolidation(&source, &dest),
            DrainedFolderEvaluation::HasRemainingFiles {
                count: 2,
                sample_names: vec!["clip.mov".to_string(), "notes.txt".to_string()],
            }
        );

        let _ = fs::remove_dir_all(&root);
    }

    #[cfg(unix)]
    #[test]
    fn evaluate_drained_folder_blocks_nonexistent_dest_under_symlinked_parent() {
        let root = temp_dir("fp_trash_symlink");
        let real_parent = root.join("real");
        let link_parent = root.join("link");
        let source = real_parent.join("session");
        fs::create_dir_all(&source).unwrap();
        std::os::unix::fs::symlink(&real_parent, &link_parent).unwrap();

        let nonexistent_dest = link_parent.join("session");
        assert!(matches!(
            evaluate_folder_for_trash_after_consolidation(&source, &nonexistent_dest),
            DrainedFolderEvaluation::UnsafeProtectedRoot { .. }
        ));

        let nonexistent_child_dest = link_parent.join("session").join("sub_lib");
        assert!(matches!(
            evaluate_folder_for_trash_after_consolidation(&source, &nonexistent_child_dest),
            DrainedFolderEvaluation::UnsafeProtectedRoot { .. }
        ));

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn protected_root_violation_blocks_os_and_library_roots() {
        let dest = Path::new("/tmp/main_library");
        assert!(protected_root_violation(Path::new("/"), dest).is_some());
        assert!(protected_root_violation(Path::new("/Volumes"), dest).is_some());
        assert!(protected_root_violation(Path::new("/Users"), dest).is_some());
        assert!(protected_root_violation(Path::new("/home"), dest).is_some());
        assert!(protected_root_violation(Path::new("/Volumes/SD_CARD"), dest).is_some());
        assert!(protected_root_violation(Path::new("/mnt/usb"), dest).is_some());
        assert!(protected_root_violation(Path::new("/media/alice/camera"), dest).is_some());
        assert!(protected_root_violation(Path::new("/run/media/alice/camera"), dest).is_some());
        assert!(protected_root_violation(dest, dest).is_some());
        assert!(protected_root_violation(&dest.join("2026"), dest).is_some());
        assert!(protected_root_violation(Path::new("/tmp"), dest).is_some());
        if let Ok(home) = std::env::var("HOME") {
            let pics = PathBuf::from(&home).join("Pictures");
            assert!(protected_root_violation(&canonical_or_lexical(&pics), dest).is_some());
        }
        assert!(protected_root_violation(Path::new("/tmp/other_session"), dest).is_none());
    }
}
