use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use firstproof_core::db::{DngBatchReport, TransferredPhotoRecord};
use firstproof_core::trash::{
    evaluate_folder_for_trash_after_consolidation, plan_trash_targets, DrainedFolderEvaluation,
    TrashTargetSpec,
};
use gtk4::gio;
use gtk4::gio::prelude::FileExt;

use crate::devices::DetectedDevice;
use crate::io::is_supported_photo_path;

/// Summary of a batch OS Trash operation over master photos and companion sidecars.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TrashBatchOutcome {
    pub trashed_master_paths: Vec<String>,
    pub reclaimed_bytes: u64,
    pub failed_paths: Vec<String>,
    pub error_messages: Vec<String>,
}

/// Moves a single file or directory to the FreeDesktop Trash via GIO.
pub fn gio_trash_path(path: &Path) -> Result<(), String> {
    gio::File::for_path(path)
        .trash(gio::Cancellable::NONE)
        .map_err(|e| e.to_string())
}

/// Moves planned master files and companion sidecars (stem/full `.xmp`/`.XMP` plus extra
/// sidecars such as Takeout JSON) via `trash_fn`. Sidecars are never trashed if their master fails.
pub fn trash_masters_and_sidecars<F>(
    targets: &[TrashTargetSpec],
    trash_fn: F,
) -> TrashBatchOutcome
where
    F: Fn(&Path) -> Result<(), String>,
{
    let planned_targets = plan_trash_targets(targets);
    let mut outcome = TrashBatchOutcome::default();
    let mut trashed_sidecars: HashSet<PathBuf> = HashSet::new();

    for planned in planned_targets {
        let master_path = Path::new(&planned.master_path);
        match trash_fn(master_path) {
            Ok(()) => {
                outcome.trashed_master_paths.push(planned.master_path.clone());
                outcome.reclaimed_bytes = outcome
                    .reclaimed_bytes
                    .saturating_add(planned.master_size_bytes);
            }
            Err(err) => {
                let name = master_path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| planned.master_path.clone());
                outcome.failed_paths.push(planned.master_path);
                outcome.error_messages.push(format!("{name}: {err}"));
                continue;
            }
        }

        for raw_sidecar in planned.sidecar_paths {
            let sidecar_path = PathBuf::from(&raw_sidecar);
            let canonical = fs::canonicalize(&sidecar_path).unwrap_or_else(|_| sidecar_path.clone());
            if trashed_sidecars.contains(&canonical) || !sidecar_path.is_file() {
                continue;
            }
            let sidecar_size = fs::metadata(&sidecar_path).map(|m| m.len()).unwrap_or(0);
            match trash_fn(&sidecar_path) {
                Ok(()) => {
                    trashed_sidecars.insert(canonical);
                    outcome.reclaimed_bytes = outcome.reclaimed_bytes.saturating_add(sidecar_size);
                }
                Err(err) => {
                    eprintln!(
                        "firstproof-linux: failed trashing sidecar '{}': {err}",
                        sidecar_path.display()
                    );
                }
            }
        }
    }

    outcome
}

/// Evaluates a consolidated source folder and moves it to OS Trash strictly when safe and drained.
pub fn trash_drained_source_folder<F>(
    folder_path: &Path,
    destination_folder: &Path,
    trash_fn: F,
) -> Result<DrainedFolderEvaluation, String>
where
    F: Fn(&Path) -> Result<(), String>,
{
    let evaluation = evaluate_folder_for_trash_after_consolidation(folder_path, destination_folder);
    if evaluation != DrainedFolderEvaluation::SafeToTrash {
        return Ok(evaluation);
    }
    trash_fn(folder_path)?;
    Ok(DrainedFolderEvaluation::SafeToTrash)
}

/// Returns true when `source` equals, is inside, or contains `main_library`.
pub fn is_source_overlapping_main_library(source: &Path, main_library: &Path) -> bool {
    let canon_src = fs::canonicalize(source).unwrap_or_else(|_| source.to_path_buf());
    let canon_dst = fs::canonicalize(main_library).unwrap_or_else(|_| main_library.to_path_buf());
    canon_src == canon_dst || canon_src.starts_with(&canon_dst) || canon_dst.starts_with(&canon_src)
}

/// Returns true when `source` resides on a mounted DCIM camera card or directly contains `DCIM/`.
pub fn is_camera_card_source(source: &Path, devices: &[DetectedDevice]) -> bool {
    if source.join("DCIM").is_dir() {
        return true;
    }
    let canon_src = fs::canonicalize(source).unwrap_or_else(|_| source.to_path_buf());
    devices.iter().filter(|d| d.has_dcim).any(|dev| {
        let mount = fs::canonicalize(&dev.mount_path).unwrap_or_else(|_| dev.mount_path.clone());
        let target = fs::canonicalize(&dev.open_target).unwrap_or_else(|_| dev.open_target.clone());
        canon_src == mount
            || canon_src.starts_with(&mount)
            || canon_src == target
            || canon_src.starts_with(&target)
    })
}

/// Returns true when a source folder is eligible for Story 5.9 session consolidation.
pub fn can_consolidate_source(
    source: Option<&Path>,
    main_library: &Path,
    devices: &[DetectedDevice],
) -> bool {
    let Some(src) = source else {
        return false;
    };
    if !src.is_dir() {
        return false;
    }
    !is_source_overlapping_main_library(src, main_library) && !is_camera_card_source(src, devices)
}

/// Recursively collects supported photo file paths under `dir`, skipping symlinks and hidden dirs.
pub fn collect_supported_photo_paths_recursive(dir: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(current) = stack.pop() {
        let Ok(entries) = fs::read_dir(&current) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(ft) = entry.file_type() else {
                continue;
            };
            if ft.is_symlink() {
                continue;
            }
            let path = entry.path();
            if ft.is_dir() {
                let hidden = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.starts_with('.'));
                if !hidden {
                    stack.push(path);
                }
            } else if ft.is_file() && is_supported_photo_path(&path) {
                out.push(path.to_string_lossy().into_owned());
            }
        }
    }
    out.sort();
    out
}

/// Formats a byte count in concise human-readable units (B, KB, MB, GB).
pub fn format_reclaimed_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.2} GB", b / GB)
    } else if b >= MB {
        format!("{:.1} MB", b / MB)
    } else if b >= KB {
        format!("{:.1} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}

/// Builds thumbnail-migration pairs for every converted/reconciled file in a DNG batch report.
pub fn dng_transferred_records(report: &DngBatchReport) -> Vec<TransferredPhotoRecord> {
    report
        .reports
        .iter()
        .map(|r| TransferredPhotoRecord {
            source_path: r.source_path.to_string_lossy().into_owned(),
            dest_path: r.dng_path.to_string_lossy().into_owned(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::sync::atomic::{AtomicU64, Ordering};

    use firstproof_app_core::{LibraryFilter, LibraryPhotoItem, LibrarySession};
    use firstproof_core::db::Database;

    use crate::thumb_disk_cache::{
        migrate_disk_cached_thumbnails, snapshot_disk_cached_thumbnails, thumbnail_cache_file_path,
    };

    static TEST_SEQ: AtomicU64 = AtomicU64::new(1);

    fn temp_dir(prefix: &str) -> PathBuf {
        let seq = TEST_SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "fp_linux_59_{prefix}_{}_{}",
            std::process::id(),
            seq
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn trash_masters_and_sidecars_accounting_and_failure_guard() {
        let root = temp_dir("trash_service");
        let good_raw = root.join("IMG_0001.CR2");
        let stem_xmp = root.join("IMG_0001.xmp");
        let stem_upper_xmp = root.join("IMG_0001.XMP");
        let full_xmp = root.join("IMG_0001.CR2.xmp");
        let full_upper_xmp = root.join("IMG_0001.CR2.XMP");
        let takeout_json = root.join("IMG_0001.CR2.json");

        let fail_raw = root.join("LOCKED_0002.CR2");
        let fail_sidecar = root.join("LOCKED_0002.xmp");
        let fail_json = root.join("LOCKED_0002.CR2.json");

        fs::write(&good_raw, b"RAW-DATA-123456").unwrap();
        fs::write(&stem_xmp, b"XMP-1").unwrap();
        fs::write(&stem_upper_xmp, b"XMP-2").unwrap();
        fs::write(&full_xmp, b"FULL-XMP-1").unwrap();
        fs::write(&full_upper_xmp, b"FULL-XMP-2").unwrap();
        fs::write(&takeout_json, b"JSON-1").unwrap();
        fs::write(&fail_raw, b"LOCKED").unwrap();
        fs::write(&fail_sidecar, b"LOCKED-XMP").unwrap();
        fs::write(&fail_json, b"LOCKED-JSON").unwrap();

        let good_str = good_raw.to_string_lossy().into_owned();
        let fail_str = fail_raw.to_string_lossy().into_owned();
        let trashed: RefCell<Vec<PathBuf>> = RefCell::new(Vec::new());
        let outcome = trash_masters_and_sidecars(
            &[
                TrashTargetSpec {
                    master_path: good_str.clone(),
                    extra_sidecar_paths: vec![takeout_json.to_string_lossy().into_owned()],
                },
                TrashTargetSpec {
                    master_path: fail_str.clone(),
                    extra_sidecar_paths: vec![fail_json.to_string_lossy().into_owned()],
                },
                TrashTargetSpec {
                    master_path: good_str.clone(),
                    extra_sidecar_paths: Vec::new(),
                },
            ],
            |p| {
                if p.file_name().and_then(|n| n.to_str()) == Some("LOCKED_0002.CR2") {
                    return Err("permission denied".to_string());
                }
                trashed.borrow_mut().push(p.to_path_buf());
                fs::remove_file(p).map_err(|e| e.to_string())
            },
        );

        let expected_bytes = (b"RAW-DATA-123456".len()
            + b"XMP-1".len()
            + b"XMP-2".len()
            + b"FULL-XMP-1".len()
            + b"FULL-XMP-2".len()
            + b"JSON-1".len()) as u64;
        assert_eq!(outcome.trashed_master_paths, vec![good_str]);
        assert_eq!(outcome.failed_paths, vec![fail_str]);
        assert_eq!(outcome.error_messages.len(), 1);
        assert_eq!(outcome.reclaimed_bytes, expected_bytes);
        let paths = trashed.into_inner();
        assert!(paths.contains(&good_raw));
        assert!(paths.contains(&stem_xmp));
        assert!(paths.contains(&stem_upper_xmp));
        assert!(paths.contains(&full_xmp));
        assert!(paths.contains(&full_upper_xmp));
        assert!(paths.contains(&takeout_json));
        assert!(fail_sidecar.exists());
        assert!(fail_json.exists());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn consolidation_eligibility_blocks_library_overlap_and_camera_cards() {
        let root = temp_dir("consolidate_elig");
        let main_lib = root.join("MainLibrary");
        let sub_in_lib = main_lib.join("2026-09");
        let session = root.join("Shoot");
        let card_root = root.join("SD_CARD");
        let card_dcim = card_root.join("DCIM/100CANON");
        fs::create_dir_all(&sub_in_lib).unwrap();
        fs::create_dir_all(&session).unwrap();
        fs::create_dir_all(&card_dcim).unwrap();

        let devices = vec![DetectedDevice {
            name: "SD_CARD".to_string(),
            mount_path: card_root.clone(),
            open_target: card_root.join("DCIM"),
            has_dcim: true,
            has_portable_catalog: false,
        }];

        assert!(!can_consolidate_source(None, &main_lib, &devices));
        assert!(!can_consolidate_source(Some(&main_lib), &main_lib, &devices));
        assert!(!can_consolidate_source(Some(&sub_in_lib), &main_lib, &devices));
        assert!(!can_consolidate_source(Some(&root), &main_lib, &devices));
        assert!(!can_consolidate_source(Some(&card_root), &main_lib, &devices));
        assert!(!can_consolidate_source(Some(&card_dcim), &main_lib, &devices));
        assert!(can_consolidate_source(Some(&session), &main_lib, &devices));

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn reject_trash_guardrails_and_catalog_removal() {
        let root = temp_dir("reject_guardrails");
        let shoot = root.join("Shoot");
        fs::create_dir_all(&shoot).unwrap();

        let pick = shoot.join("IMG_001.CR2");
        let rej1 = shoot.join("IMG_002.CR2");
        let rej2 = shoot.join("IMG_003.CR2");
        let rej2_xmp = shoot.join("IMG_003.xmp");
        fs::write(&pick, b"pick").unwrap();
        fs::write(&rej1, b"reject1").unwrap();
        fs::write(&rej2, b"reject2").unwrap();
        fs::write(&rej2_xmp, b"<x:xmpmeta/>").unwrap();

        let db_path = Database::resolve_catalog_path(&shoot, false);
        let db = Database::open(&db_path).unwrap();
        db.index_folder(&shoot).unwrap();

        let mut pick_item = LibraryPhotoItem::from_path(pick.to_string_lossy().into_owned());
        pick_item.status = "pick".to_string();
        let mut rej1_item = LibraryPhotoItem::from_path(rej1.to_string_lossy().into_owned());
        rej1_item.status = "reject".to_string();
        let mut rej2_item = LibraryPhotoItem::from_path(rej2.to_string_lossy().into_owned());
        rej2_item.status = "reject".to_string();

        let mut lib = LibrarySession::new();
        lib.set_photos(vec![pick_item, rej1_item, rej2_item]);

        // Outside Rejects filter, trashing is strictly blocked.
        lib.select_single(&rej1.to_string_lossy());
        assert!(!lib.is_in_rejects_filter());
        assert!(!lib.can_trash_selected_rejects());
        assert!(lib.selected_reject_paths().is_empty());

        // Switching into Rejects clears prior selection until explicit selection inside Rejects.
        lib.set_filter(LibraryFilter {
            status_filter: Some("Reject".to_string()),
            ..LibraryFilter::default()
        });
        assert!(lib.is_in_rejects_filter());
        assert!(lib.selected_paths().is_empty());
        assert!(!lib.can_trash_selected_rejects());
        assert_eq!(lib.sidebar_counts().picks, 1);
        assert_eq!(lib.sidebar_counts().rejects, 2);

        // Single selection enables trash.
        let r1 = rej1.to_string_lossy().into_owned();
        let r2 = rej2.to_string_lossy().into_owned();
        let pk = pick.to_string_lossy().into_owned();
        lib.select_single(&r1);
        assert!(lib.can_trash_selected_rejects());
        assert_eq!(lib.selected_reject_paths(), vec![r1.clone()]);

        // Multi-select + stale non-reject defense.
        lib.sync_selected_paths(&[r1.clone(), r2.clone(), pk.clone()]);
        assert_eq!(lib.selected_reject_paths(), vec![r1.clone(), r2.clone()]);

        let specs: Vec<TrashTargetSpec> = lib
            .selected_reject_paths()
            .into_iter()
            .map(|master_path| TrashTargetSpec {
                master_path,
                extra_sidecar_paths: Vec::new(),
            })
            .collect();
        let outcome = trash_masters_and_sidecars(&specs, |p| {
            fs::remove_file(p).map_err(|e| e.to_string())
        });
        assert_eq!(outcome.trashed_master_paths, vec![r1, r2]);
        assert!(!rej2_xmp.exists());
        assert!(pick.exists());

        db.delete_photos(&outcome.trashed_master_paths).unwrap();
        lib.remove_trashed_paths(&outcome.trashed_master_paths);
        assert_eq!(lib.sidebar_counts().rejects, 0);
        assert!(lib.selected_paths().is_empty());
        assert!(!lib.can_trash_selected_rejects());
        assert_eq!(
            db.get_all_photos()
                .unwrap()
                .into_iter()
                .map(|p| p.file_path)
                .collect::<Vec<_>>(),
            vec![pk]
        );

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn drained_folder_trash_and_catalog_prune_lifecycle() {
        let root = temp_dir("drained_lifecycle");
        let main_lib = root.join("MainLib");
        let drained = root.join("DrainedShoot");
        let mixed = root.join("MixedShoot");
        fs::create_dir_all(&main_lib).unwrap();
        fs::create_dir_all(drained.join(".firstproof")).unwrap();
        fs::write(drained.join(".firstproof/catalog.db"), b"sqlite").unwrap();
        fs::create_dir_all(&mixed).unwrap();

        let eval1 = trash_drained_source_folder(&drained, &main_lib, |p| {
            fs::remove_dir_all(p).map_err(|e| e.to_string())
        })
        .unwrap();
        assert_eq!(eval1, DrainedFolderEvaluation::SafeToTrash);
        assert!(!drained.exists());

        let mov = mixed.join("clip.mov");
        let dup = mixed.join("IMG_02.CR2");
        let keep = mixed.join("IMG_03.CR2");
        fs::write(&mov, b"mov").unwrap();
        fs::write(&dup, b"dup").unwrap();
        fs::write(&keep, b"keep").unwrap();
        let db_path = Database::resolve_catalog_path(&mixed, true);
        let db = Database::open(&db_path).unwrap();
        db.index_folder(&mixed).unwrap();
        fs::remove_file(&dup).unwrap();

        let eval2 = trash_drained_source_folder(&mixed, &main_lib, |p| {
            fs::remove_dir_all(p).map_err(|e| e.to_string())
        })
        .unwrap();
        assert_eq!(
            eval2,
            DrainedFolderEvaluation::HasRemainingFiles {
                count: 2,
                sample_names: vec!["IMG_03.CR2".to_string(), "clip.mov".to_string()],
            }
        );
        assert!(mixed.exists());

        let pruned = Database::prune_catalog_paths(&mixed, &[dup.to_string_lossy().into_owned()])
            .unwrap();
        assert_eq!(pruned, 1);
        assert_eq!(
            db.get_all_photos()
                .unwrap()
                .into_iter()
                .map(|p| p.file_path)
                .collect::<Vec<_>>(),
            vec![keep.to_string_lossy().into_owned()]
        );

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn collect_and_migrate_disk_cached_thumbnails_across_transfer() {
        let root = temp_dir("thumb_migrate");
        let cache_dir = root.join("cache");
        let src_dir = root.join("src");
        let dst_dir = root.join("dst");
        fs::create_dir_all(src_dir.join("sub")).unwrap();
        fs::create_dir_all(src_dir.join(".firstproof")).unwrap();
        fs::create_dir_all(&dst_dir).unwrap();
        fs::create_dir_all(&cache_dir).unwrap();

        let src_photo = src_dir.join("sub/IMG_0100.CR2");
        let hidden_photo = src_dir.join(".firstproof/ignored.jpg");
        let dst_photo = dst_dir.join("IMG_0100.CR2");
        fs::write(&src_photo, b"raw-bytes").unwrap();
        fs::write(&hidden_photo, b"ignored").unwrap();

        let collected = collect_supported_photo_paths_recursive(&src_dir);
        let src_str = src_photo.to_string_lossy().into_owned();
        assert_eq!(collected, vec![src_str.clone()]);

        let sentinel = vec![0xFF, 0xD8, 0xFF, 0xE0, 0x11, 0x22];
        fs::write(thumbnail_cache_file_path(&cache_dir, &src_photo, 360), &sentinel).unwrap();
        let snapshots = snapshot_disk_cached_thumbnails(&cache_dir, &collected, 360);

        fs::rename(&src_photo, &dst_photo).unwrap();
        let migrated = migrate_disk_cached_thumbnails(
            &cache_dir,
            &[TransferredPhotoRecord {
                source_path: src_str,
                dest_path: dst_photo.to_string_lossy().into_owned(),
            }],
            &snapshots,
            360,
        );
        assert_eq!(migrated, 1);
        assert_eq!(
            fs::read(thumbnail_cache_file_path(&cache_dir, &dst_photo, 360)).unwrap(),
            sentinel
        );

        let _ = fs::remove_dir_all(&root);
    }
}
