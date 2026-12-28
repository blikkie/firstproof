use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use super::workflows::transfer_file;
use super::{
    current_timestamp, is_raw_format, Database, DngBatchReport, ExportPackageStats,
    TransferredPhotoRecord,
};

impl Database {
    /// Batch converts selected catalog photos into Archival DNG containers.
    /// Filters out already-DNG and non-RAW files automatically.
    /// Updates the SQLite catalog records in-place, preserving star ratings, flags, and XMP edits.
    pub fn batch_convert_catalog_to_dng<P: AsRef<Path>>(
        catalog_folder: P,
        photo_paths: &[String],
        delete_original: bool,
        progress: Option<&(dyn Fn(u32, u32, &str) + Sync)>,
    ) -> std::result::Result<DngBatchReport, String> {
        Self::batch_convert_catalog_to_dng_cancellable(
            catalog_folder,
            photo_paths,
            delete_original,
            progress,
            None,
        )
    }

    /// Same as `batch_convert_catalog_to_dng`, honoring `cancel` between files so completed
    /// conversions remain intact when the user cancels mid-batch.
    pub fn batch_convert_catalog_to_dng_cancellable<P: AsRef<Path>>(
        catalog_folder: P,
        photo_paths: &[String],
        delete_original: bool,
        progress: Option<&(dyn Fn(u32, u32, &str) + Sync)>,
        cancel: Option<&AtomicBool>,
    ) -> std::result::Result<DngBatchReport, String> {
        let catalog_path = Self::resolve_catalog_path(catalog_folder.as_ref(), false);
        let db = Self::open(&catalog_path).map_err(|e| e.to_string())?;

        let mut candidates: Vec<PathBuf> = Vec::new();
        let mut skipped_count = 0u32;
        for path_str in photo_paths {
            let p = Path::new(path_str);
            let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
            if ext == "dng" || !is_raw_format(p) {
                skipped_count += 1;
            } else {
                candidates.push(p.to_path_buf());
            }
        }

        let total_candidates = candidates.len() as u32;
        let mut converted_count = 0u32;
        let mut reconciled_existing_count = 0u32;
        let mut failed_count = 0u32;
        let mut total_source_bytes = 0u64;
        let mut total_dng_bytes = 0u64;
        let mut space_reclaimed_bytes = 0u64;
        let mut reports: Vec<crate::dng::DngConvertReport> = Vec::new();
        let mut error_messages: Vec<String> = Vec::new();

        for (idx, src_path) in candidates.iter().enumerate() {
            if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
                break;
            }
            let file_name = src_path
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default();
            if let Some(cb) = progress {
                cb(idx as u32, total_candidates, &file_name);
            }

            if !src_path.exists() {
                failed_count += 1;
                error_messages.push(format!("Source RAW file not found: {}", src_path.display()));
                continue;
            }

            let dng_opts = crate::dng::DngConvertOptions {
                output_path: None, // allows smart collision verification & disambiguation
                delete_original,
                verify: true,
                quiet: true,
            };

            match crate::dng::convert_raw_to_dng(src_path, &dng_opts) {
                Ok(rep) => {
                    let src_str = src_path.to_string_lossy().to_string();
                    let dng_str = rep.dng_path.to_string_lossy().to_string();
                    if delete_original {
                        if let Err(e) =
                            db.update_photo_path(&src_str, &dng_str, rep.dng_size_bytes as i64)
                        {
                            error_messages
                                .push(format!("Failed to update database for {}: {}", dng_str, e));
                        }
                    } else if let Err(e) = db.insert_dng_photo_from_source(
                        &src_str,
                        &dng_str,
                        rep.dng_size_bytes as i64,
                    ) {
                        error_messages.push(format!(
                            "Failed to insert DNG record in database for {}: {}",
                            dng_str, e
                        ));
                    }
                    if rep.already_existed {
                        reconciled_existing_count += 1;
                    }
                    if rep.deleted_original {
                        if rep.already_existed {
                            space_reclaimed_bytes += rep.source_size_bytes;
                        } else if rep.source_size_bytes > rep.dng_size_bytes {
                            space_reclaimed_bytes += rep.source_size_bytes - rep.dng_size_bytes;
                        }
                    }
                    converted_count += 1;
                    total_source_bytes += rep.source_size_bytes;
                    total_dng_bytes += rep.dng_size_bytes;
                    reports.push(rep);
                }
                Err(e) => {
                    failed_count += 1;
                    error_messages
                        .push(format!("Failed to convert {}: {}", src_path.display(), e));
                }
            }
        }

        if let Some(cb) = progress {
            let label = if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
                "Batch conversion cancelled"
            } else {
                "Batch conversion complete"
            };
            cb(total_candidates, total_candidates, label);
        }

        Ok(DngBatchReport {
            total_requested: photo_paths.len() as u32,
            converted_count,
            reconciled_existing_count,
            skipped_count,
            failed_count,
            total_source_bytes,
            total_dng_bytes,
            space_reclaimed_bytes,
            reports,
            error_messages,
        })
    }

    /// Exports a selection of photos to an isolated portable project package.
    /// Copies/moves RAW images, XMP sidecars, and Takeout JSON files, and builds a dedicated `.firstproof/catalog.db`.
    pub fn export_portable_package<P: AsRef<Path>>(
        &self,
        source_photo_paths: &[String],
        destination_folder: P,
        move_files: bool,
    ) -> std::result::Result<ExportPackageStats, String> {
        self.export_portable_package_with_progress(
            source_photo_paths,
            destination_folder,
            move_files,
            None,
            None,
        )
    }

    /// Same as `export_portable_package`, emitting `(completed, total, file_name)` progress and
    /// honoring `cancel` between files.
    pub fn export_portable_package_with_progress<P: AsRef<Path>>(
        &self,
        source_photo_paths: &[String],
        destination_folder: P,
        move_files: bool,
        progress: Option<&(dyn Fn(u32, u32, &str) + Sync)>,
        cancel: Option<&AtomicBool>,
    ) -> std::result::Result<ExportPackageStats, String> {
        let dest_folder = destination_folder.as_ref();
        std::fs::create_dir_all(dest_folder).map_err(|e| e.to_string())?;

        let dest_catalog_path = Self::resolve_catalog_path(dest_folder, true);
        let dest_db = Self::open(&dest_catalog_path).map_err(|e| e.to_string())?;

        let total = source_photo_paths.len() as u32;
        let mut exported_count = 0u32;
        let mut error_count = 0u32;
        let mut error_messages = Vec::new();
        let mut transferred_photos = Vec::new();

        for (idx, src_path_str) in source_photo_paths.iter().enumerate() {
            if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
                break;
            }
            let src_path = Path::new(src_path_str);
            let display_name = src_path
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| src_path_str.clone());
            if let Some(cb) = progress {
                cb(idx as u32, total, &display_name);
            }

            if !src_path.exists() {
                error_count += 1;
                error_messages.push(format!("Source file not found: {}", src_path_str));
                continue;
            }

            let file_name = match src_path.file_name() {
                Some(n) => n,
                None => {
                    error_count += 1;
                    error_messages.push(format!("Invalid file name for: {}", src_path_str));
                    continue;
                }
            };

            let dest_file_path = dest_folder.join(file_name);

            if let Err(e) = transfer_file(src_path, &dest_file_path, move_files) {
                error_count += 1;
                error_messages.push(format!("Failed to transfer {}: {}", src_path_str, e));
                continue;
            }

            let sidecar_candidates = [
                (
                    src_path.with_extension("xmp"),
                    dest_folder.join(format!(
                        "{}.xmp",
                        src_path.file_stem().unwrap_or_default().to_string_lossy()
                    )),
                ),
                (
                    PathBuf::from(format!("{}.xmp", src_path_str)),
                    dest_folder.join(format!("{}.xmp", file_name.to_string_lossy())),
                ),
            ];
            for (src_sidecar, dst_sidecar) in sidecar_candidates {
                if src_sidecar.exists() && src_sidecar != src_path {
                    let _ = transfer_file(&src_sidecar, &dst_sidecar, move_files);
                }
            }

            if let Some(src_json) = crate::takeout::match_takeout_json(src_path) {
                if let Some(json_name) = src_json.file_name() {
                    let dst_json = dest_folder.join(json_name);
                    let _ = transfer_file(&src_json, &dst_json, move_files);
                }
            }

            if let Ok(Some(mut record)) = self.get_photo(src_path_str) {
                record.file_path = dest_file_path.to_string_lossy().to_string();
                record.file_name = file_name.to_string_lossy().to_string();
                record.updated_at = current_timestamp();
                if let Err(e) = dest_db.upsert_photo(&record) {
                    error_messages.push(format!(
                        "Failed to record {display_name} in package catalog: {e}"
                    ));
                }
            } else if let Err(e) = dest_db.index_folder(dest_folder) {
                error_messages.push(format!("Failed to index package catalog: {e}"));
            }

            if move_files {
                if let Err(e) = self.delete_photo(src_path_str) {
                    error_count += 1;
                    error_messages.push(format!(
                        "Moved {display_name} but failed removing source catalog row: {e}"
                    ));
                }
            }

            exported_count += 1;
            transferred_photos.push(TransferredPhotoRecord {
                source_path: src_path_str.clone(),
                dest_path: dest_file_path.to_string_lossy().to_string(),
            });
        }

        if let Some(cb) = progress {
            let label = if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
                "Cancelled"
            } else {
                "Complete"
            };
            cb(total, total, label);
        }

        Ok(ExportPackageStats {
            total_requested: total,
            exported_count,
            error_count,
            destination_catalog_path: dest_catalog_path.to_string_lossy().to_string(),
            error_messages,
            transferred_photos,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[test]
    fn update_photo_gps_sets_and_clears_coordinates() {
        let db = Database::open_in_memory().unwrap();
        let rec = super::super::PhotoRecord {
            id: 0,
            file_path: "/p/gps.dng".into(),
            file_name: "gps.dng".into(),
            file_size: 100,
            modified_time: 10,
            camera_make: None,
            camera_model: None,
            lens_model: None,
            iso: None,
            aperture: None,
            shutter_speed: None,
            focal_length: None,
            taken_time: None,
            latitude: None,
            longitude: None,
            title: None,
            description: None,
            creator: None,
            copyright: None,
            keywords: None,
            rating: None,
            status: "None".into(),
            has_xmp: false,
            has_takeout: false,
            created_at: 10,
            updated_at: 10,
        };
        db.upsert_photo(&rec).unwrap();
        assert!(db.update_photo_gps("/p/gps.dng", Some(37.7749), Some(-122.4194)).unwrap());
        let saved = db.get_photo("/p/gps.dng").unwrap().unwrap();
        assert_eq!(saved.latitude, Some(37.7749));
        assert_eq!(saved.longitude, Some(-122.4194));

        assert!(db.update_photo_gps("/p/gps.dng", None, None).unwrap());
        let cleared = db.get_photo("/p/gps.dng").unwrap().unwrap();
        assert_eq!(cleared.latitude, None);
        assert_eq!(cleared.longitude, None);
    }

    #[test]
    fn batch_convert_cancellable_stops_immediately_when_flag_is_set() {
        let base = std::env::temp_dir().join(format!("fp_dng_cancel_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let p1 = base.join("a.cr2");
        let p2 = base.join("b.cr2");
        std::fs::write(&p1, b"raw").unwrap();
        std::fs::write(&p2, b"raw").unwrap();

        let cancel = AtomicBool::new(true);
        let report = Database::batch_convert_catalog_to_dng_cancellable(
            &base,
            &[p1.to_string_lossy().into(), p2.to_string_lossy().into()],
            false,
            None,
            Some(&cancel),
        )
        .unwrap();
        assert_eq!(report.converted_count, 0);
        assert_eq!(report.failed_count, 0);
        assert_eq!(report.total_requested, 2);
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn export_portable_package_with_progress_reports_and_moves_files() {
        let base = std::env::temp_dir().join(format!("fp_pkg_prog_{}", std::process::id()));
        let src = base.join("src");
        let dst = base.join("dst");
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&src).unwrap();

        let f1 = src.join("one.jpg");
        let f2 = src.join("two.jpg");
        std::fs::write(&f1, b"1").unwrap();
        std::fs::write(&f2, b"2").unwrap();

        let src_db = Database::open(Database::resolve_catalog_path(&src, true)).unwrap();
        src_db.index_folder(&src).unwrap();

        let events: Mutex<Vec<(u32, u32, String)>> = Mutex::new(Vec::new());
        let cb = |done: u32, total: u32, name: &str| {
            events.lock().unwrap().push((done, total, name.to_string()));
        };
        let stats = src_db
            .export_portable_package_with_progress(
                &[f1.to_string_lossy().into(), f2.to_string_lossy().into()],
                &dst,
                true,
                Some(&cb),
                None,
            )
            .unwrap();
        assert_eq!(stats.exported_count, 2);
        assert!(!f1.exists() && !f2.exists());
        assert!(dst.join("one.jpg").exists() && dst.join("two.jpg").exists());
        assert!(src_db.get_photo(&f1.to_string_lossy()).unwrap().is_none());
        let evs = events.lock().unwrap();
        assert_eq!(evs.len(), 3);
        assert_eq!(evs[0].0, 0);
        assert_eq!(evs[1].0, 1);
        assert_eq!(evs[2].0, 2);
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn import_to_library_cancellable_emits_phases_and_stops_when_cancelled() {
        let base = std::env::temp_dir().join(format!("fp_imp_cancel_{}", std::process::id()));
        let src = base.join("src");
        let dst = base.join("dst");
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(src.join("one.jpg"), b"1").unwrap();
        std::fs::write(src.join("two.jpg"), b"2").unwrap();

        let src_db = Database::open_in_memory().unwrap();
        let opts = super::super::ImportOptions::default();

        // Pre-set cancel stops before importing anything.
        let cancel = AtomicBool::new(true);
        let cancelled_rep = src_db
            .import_to_library_cancellable(&[src.to_string_lossy().into()], &dst, &opts, None, Some(&cancel))
            .unwrap();
        assert_eq!(cancelled_rep.imported_count, 0);

        // Normal run emits structured phase prefixes.
        let phases: Mutex<Vec<String>> = Mutex::new(Vec::new());
        let cb = |_done: u32, _total: u32, msg: &str| {
            phases.lock().unwrap().push(msg.to_string());
        };
        let rep = src_db
            .import_to_library_cancellable(&[src.to_string_lossy().into()], &dst, &opts, Some(&cb), None)
            .unwrap();
        assert_eq!(rep.imported_count, 2);
        let seen = phases.lock().unwrap();
        assert!(seen.iter().any(|m| m.starts_with("masters:")));
        assert!(seen.iter().any(|m| m.starts_with("dups:")));
        assert!(seen.iter().any(|m| m.starts_with("import:")));
        assert!(seen.iter().any(|m| m.starts_with("catalog:")));

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn are_same_capture_cached_reuses_memoized_taken_times() {
        let mut cache = std::collections::HashMap::new();
        let p1 = PathBuf::from("/dir_a/IMG_0001.JPG");
        let p2 = PathBuf::from("/dir_b/IMG_0001.JPG");
        cache.insert(p1.clone(), Some(1_700_000_000));
        cache.insert(p2.clone(), Some(1_700_000_002));
        assert!(super::super::are_same_capture_cached(&p1, &p2, &mut cache));

        cache.insert(p2.clone(), Some(1_700_001_000));
        assert!(!super::super::are_same_capture_cached(&p1, &p2, &mut cache));

        // Ensure path_has_export_dir ignores file extensions and "First Proof Library" root.
        assert!(!super::super::duplicates::path_has_export_dir(Path::new("/Users/a/First Proof Library/2024/IMG_0001.JPG")));
        assert!(!super::super::duplicates::path_has_export_dir(Path::new("/tmp/shoot/export.jpg")));
        assert!(super::super::duplicates::path_has_export_dir(Path::new("/tmp/shoot/exports/IMG_0001.JPG")));
        assert!(super::super::duplicates::path_has_export_dir(Path::new("/tmp/shoot/JPEG/IMG_0001.JPG")));
    }

    #[test]
    fn import_to_library_strips_phase_prefixes_for_existing_callers() {
        let base = std::env::temp_dir().join(format!("fp_imp_strip_{}", std::process::id()));
        let src = base.join("src");
        let dst = base.join("dst");
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(src.join("one.jpg"), b"1").unwrap();

        let src_db = Database::open_in_memory().unwrap();
        let opts = super::super::ImportOptions::default();
        let msgs: Mutex<Vec<String>> = Mutex::new(Vec::new());
        let cb = |_done: u32, _total: u32, msg: &str| {
            msgs.lock().unwrap().push(msg.to_string());
        };
        let rep = src_db
            .import_to_library(&[src.to_string_lossy().into()], &dst, &opts, Some(&cb))
            .unwrap();
        assert_eq!(rep.imported_count, 1);
        let seen = msgs.lock().unwrap();
        assert!(seen.iter().any(|m| m == "one.jpg"));
        for prefix in ["thumbs:", "scan:", "exif:", "masters:", "select:", "dups:", "verify:", "import:", "catalog:"] {
            assert!(!seen.iter().any(|m| m.starts_with(prefix)));
        }
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn score_candidate_cached_skips_xmp_disk_read_when_catalog_says_no_xmp() {
        let base = std::env::temp_dir().join(format!("fp_score_xmp_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let photo = base.join("IMG_0100.jpg");
        let xmp_path = base.join("IMG_0100.xmp");
        std::fs::write(&photo, b"jpg").unwrap();
        let xmp_data = firstproof_engine::xmp::XmpData {
            rating: Some(5),
            ..Default::default()
        };
        std::fs::write(&xmp_path, crate::xmp::generate_xmp(&xmp_data)).unwrap();

        let photo_str = photo.to_string_lossy().to_string();
        let mut src_records = std::collections::HashMap::new();
        let mut rec = super::super::PhotoRecord {
            id: 1,
            file_path: photo_str.clone(),
            file_name: "IMG_0100.jpg".into(),
            file_size: 3,
            modified_time: 10,
            camera_make: None,
            camera_model: None,
            lens_model: None,
            iso: None,
            aperture: None,
            shutter_speed: None,
            focal_length: None,
            taken_time: None,
            latitude: None,
            longitude: None,
            title: None,
            description: None,
            creator: None,
            copyright: None,
            keywords: None,
            rating: None,
            status: "None".into(),
            has_xmp: false,
            has_takeout: false,
            created_at: 10,
            updated_at: 10,
        };
        src_records.insert(photo_str.clone(), rec.clone());

        // When catalog says has_xmp == false, disk XMP is skipped (edits_tier == true).
        let (_, _, edits_tier_skipped, _, _) =
            super::super::duplicates::score_candidate_cached(&photo, &src_records);
        assert!(edits_tier_skipped);

        // When catalog says has_xmp == true (or path is absent), disk XMP is read (edits_tier == false).
        rec.has_xmp = true;
        src_records.insert(photo_str, rec);
        let (_, _, edits_tier_read, _, _) =
            super::super::duplicates::score_candidate_cached(&photo, &src_records);
        assert!(!edits_tier_read);

        let empty_records = std::collections::HashMap::new();
        let (_, _, edits_tier_unindexed, _, _) =
            super::super::duplicates::score_candidate_cached(&photo, &empty_records);
        assert!(!edits_tier_unindexed);

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn phase_two_and_three_cluster_and_select_masters_across_duplicate_trees() {
        let mut stem_groups = std::collections::BTreeMap::new();
        let raw_a = PathBuf::from("/lib/tree_a/IMG_0001.RW2");
        let jpg_a = PathBuf::from("/lib/tree_a/IMG_0001.JPG");
        let jpg_b = PathBuf::from("/lib/tree_b/IMG_0001.JPG");
        let jpg_distinct = PathBuf::from("/lib/tree_c/IMG_0001.JPG");

        stem_groups.insert(
            "img_0001".to_string(),
            vec![jpg_a.clone(), raw_a.clone(), jpg_b.clone(), jpg_distinct.clone()],
        );

        let mut taken_times = std::collections::HashMap::new();
        taken_times.insert(raw_a.clone(), Some(1_700_000_000));
        taken_times.insert(jpg_a.clone(), Some(1_700_000_001));
        taken_times.insert(jpg_b.clone(), Some(1_700_000_000));
        taken_times.insert(jpg_distinct.clone(), Some(1_700_050_000));

        let events: Mutex<Vec<(u32, u32, String)>> = Mutex::new(Vec::new());
        let emit = |done: u32, total: u32, msg: &str, force: bool| {
            if force {
                events.lock().unwrap().push((done, total, msg.to_string()));
            }
        };

        let capture_groups =
            super::super::duplicates::cluster_capture_groups(stem_groups, &mut taken_times, None, &emit);
        assert_eq!(capture_groups.len(), 2);

        let src_records = std::collections::HashMap::new();
        let selection = super::super::duplicates::select_winning_candidates(
            capture_groups,
            true,
            &src_records,
            None,
            &emit,
        );
        assert_eq!(selection.winning_candidates.len(), 2);
        assert_eq!(selection.raw_over_jpeg_suppressed, 2);
        assert_eq!(selection.duplicate_clones_suppressed, 0);
        let winners: std::collections::HashSet<PathBuf> =
            selection.winning_candidates.into_iter().map(|(w, _)| w).collect();
        assert!(winners.contains(&raw_a));
        assert!(winners.contains(&jpg_distinct));

        let seen = events.lock().unwrap();
        assert!(seen.iter().any(|(_, _, m)| m == "masters:Resolving masters…"));
        assert!(seen.iter().any(|(_, _, m)| m == "select:Selecting masters…"));
    }
}
