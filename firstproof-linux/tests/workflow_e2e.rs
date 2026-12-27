use std::cell::RefCell;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;

use firstproof_core::db::{Database, ImportOptions};
use firstproof_core::trash::{
    evaluate_folder_for_trash_after_consolidation, DrainedFolderEvaluation, TrashTargetSpec,
};
use firstproof_core::{DemosaicQuality, ExportColorSpace, ExportRenderingIntent};
use firstproof_linux::export_dialog::{execute_export_batch, ExportFormat, ExportRequest};
use firstproof_linux::thumb_disk_cache::{
    migrate_disk_cached_thumbnails, snapshot_disk_cached_thumbnails, thumbnail_cache_file_path,
};
use firstproof_linux::trash_flow::{
    collect_supported_photo_paths_recursive, trash_masters_and_sidecars,
};
use firstproof_linux::widgets::workflow_dialogs::execute_cull_duplicates;

#[test]
fn rayon_batch_export_writes_custom_dimension_jpegs_without_stem_collisions() {
    let base = std::env::temp_dir().join(format!(
        "firstproof_linux_e2e_export_{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&base);
    let src_a = base.join("a");
    let src_b = base.join("b");
    let dest = base.join("out");
    fs::create_dir_all(&src_a).unwrap();
    fs::create_dir_all(&src_b).unwrap();
    fs::create_dir_all(&dest).unwrap();

    let img = image::RgbImage::from_pixel(320, 200, image::Rgb([128, 128, 128]));
    let p1 = src_a.join("frame.jpg");
    let p2 = src_b.join("frame.jpg");
    let p3 = src_a.join("unique.jpg");
    img.save(&p1).unwrap();
    img.save(&p2).unwrap();
    img.save(&p3).unwrap();

    let req = ExportRequest {
        paths: vec![p1, p2, p3],
        dest_dir: dest.clone(),
        format: ExportFormat::Jpeg,
        color_space: ExportColorSpace::Srgb,
        rendering_intent: ExportRenderingIntent::RelativeColorimetric,
        demosaic_quality: DemosaicQuality::Standard,
        max_dimension: Some(128),
        jpeg_quality: 90,
        ultra_hdr: false,
        active_override: None,
    };

    let cancel = AtomicBool::new(false);
    let progress_calls = std::sync::atomic::AtomicUsize::new(0);
    let outcome = execute_export_batch(&req, &cancel, |_done, total, _name| {
        assert_eq!(total, 3);
        progress_calls.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    });

    assert!(!outcome.cancelled);
    assert!(outcome.failed.is_empty(), "unexpected errors: {:?}", outcome.failed);
    assert_eq!(outcome.succeeded, 3);
    assert_eq!(progress_calls.load(std::sync::atomic::Ordering::Relaxed), 3);

    for expected in ["frame.jpg", "frame_1.jpg", "unique.jpg"] {
        let out_path = dest.join(expected);
        assert!(out_path.is_file(), "missing exported file {expected}");
        let decoded = image::open(&out_path).expect("exported jpeg decodes");
        assert!(decoded.width() <= 128 && decoded.height() <= 128);
    }

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn rayon_batch_export_respects_cancellation_flag() {
    let base = std::env::temp_dir().join(format!(
        "firstproof_linux_e2e_export_cancel_{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&base);
    let dest = base.join("out");
    fs::create_dir_all(&dest).unwrap();
    let img = image::RgbImage::from_pixel(16, 16, image::Rgb([100, 100, 100]));
    let p1 = base.join("a.jpg");
    img.save(&p1).unwrap();

    let req = ExportRequest {
        paths: vec![p1],
        dest_dir: dest.clone(),
        format: ExportFormat::Jpeg,
        color_space: ExportColorSpace::Srgb,
        rendering_intent: ExportRenderingIntent::RelativeColorimetric,
        demosaic_quality: DemosaicQuality::Standard,
        max_dimension: None,
        jpeg_quality: 90,
        ultra_hdr: false,
        active_override: None,
    };

    let cancel = AtomicBool::new(true);
    let outcome = execute_export_batch(&req, &cancel, |_, _, _| {});
    assert!(outcome.cancelled);
    assert_eq!(outcome.succeeded, 0);
    assert!(outcome.failed.is_empty());
    assert!(fs::read_dir(&dest).unwrap().next().is_none());

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn cull_duplicates_trashes_duplicates_and_sidecars_and_updates_db() {
    let base = std::env::temp_dir().join(format!(
        "firstproof_linux_e2e_cull_{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&base);
    fs::create_dir_all(&base).unwrap();

    let img = image::RgbImage::from_pixel(8, 8, image::Rgb([128, 128, 128]));
    let master = base.join("IMG_001.jpg");
    let dup = base.join("IMG_001_copy.jpg");
    let dup_xmp_lower = base.join("IMG_001_copy.xmp");
    let dup_xmp_upper = base.join("IMG_001_copy.XMP");
    let dup_xmp_dbl_lower = base.join("IMG_001_copy.jpg.xmp");
    let dup_xmp_dbl_upper = base.join("IMG_001_copy.jpg.XMP");
    let fail_dup = base.join("IMG_001_locked.jpg");
    img.save(&master).unwrap();
    img.save(&dup).unwrap();
    img.save(&fail_dup).unwrap();
    fs::write(&dup_xmp_lower, b"<xmp/>").unwrap();
    fs::write(&dup_xmp_upper, b"<xmp/>").unwrap();
    fs::write(&dup_xmp_dbl_lower, b"<xmp/>").unwrap();
    fs::write(&dup_xmp_dbl_upper, b"<xmp/>").unwrap();

    let db_path = Database::resolve_catalog_path(&base, true);
    let db = Database::open(&db_path).expect("open temp db");
    db.index_folder(&base).expect("index temp folder");
    drop(db);

    let trashed_paths: RefCell<Vec<PathBuf>> = RefCell::new(Vec::new());
    let dup_list = vec![
        dup.to_string_lossy().to_string(),
        fail_dup.to_string_lossy().to_string(),
    ];
    let out = execute_cull_duplicates(&db_path, &dup_list, |p| {
        if p == fail_dup {
            return Err("permission denied".to_string());
        }
        trashed_paths.borrow_mut().push(p.to_path_buf());
        Ok(())
    })
    .expect("cull duplicates executes");

    assert_eq!(out.trashed, 1);
    assert_eq!(out.failed, 1);
    assert_eq!(
        out.first_error.as_deref(),
        Some("IMG_001_locked.jpg: permission denied")
    );

    let trashed = trashed_paths.into_inner();
    assert!(trashed.contains(&dup));
    assert!(trashed.contains(&dup_xmp_lower));
    assert!(trashed.contains(&dup_xmp_upper));
    assert!(trashed.contains(&dup_xmp_dbl_lower));
    assert!(trashed.contains(&dup_xmp_dbl_upper));
    assert!(!trashed.contains(&master));

    let db_after = Database::open(&db_path).expect("reopen db");
    let remaining: Vec<String> = db_after
        .get_all_photos()
        .unwrap()
        .into_iter()
        .map(|r| r.file_path)
        .collect();
    assert!(remaining.contains(&master.to_string_lossy().to_string()));
    assert!(!remaining.contains(&dup.to_string_lossy().to_string()));
    assert!(remaining.contains(&fail_dup.to_string_lossy().to_string()));

    let _ = fs::remove_dir_all(&base);
}

fn collect_rs_files(dir: &std::path::Path, out: &mut Vec<PathBuf>) {
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                collect_rs_files(&path, out);
            } else if path.extension().and_then(|e| e.to_str()) == Some("rs") {
                out.push(path);
            }
        }
    }
}

fn has_unescaped_pango_amp(line: &str) -> bool {
    let mut rest = line;
    while let Some(idx) = rest.find('&') {
        let after = &rest[idx + 1..];
        let valid_entity = after.starts_with("amp;")
            || after.starts_with("lt;")
            || after.starts_with("gt;")
            || after.starts_with("quot;")
            || after.starts_with("apos;")
            || after.starts_with('#');
        if !valid_entity {
            return true;
        }
        rest = after;
    }
    false
}

#[test]
fn blueprint_and_dialogs_have_no_unescaped_pango_ampersands() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut files_to_check = vec![manifest_dir.join("ui/window.blp")];
    collect_rs_files(&manifest_dir.join("src"), &mut files_to_check);

    let mut violations = Vec::new();
    for path in files_to_check {
        let content = fs::read_to_string(&path).expect("read source file");
        let lines: Vec<&str> = content.lines().collect();
        for (idx, line) in lines.iter().enumerate() {
            let trimmed = line.trim();
            let is_prop = trimmed.starts_with(".title(\"")
                || trimmed.starts_with(".subtitle(\"")
                || trimmed.starts_with(".description(\"")
                || trimmed.starts_with("title: \"")
                || trimmed.starts_with("subtitle: \"")
                || trimmed.starts_with("description: \"");
            if is_prop && has_unescaped_pango_amp(trimmed) {
                let ctx_start = idx.saturating_sub(4);
                let ctx_end = (idx + 5).min(lines.len());
                let window_text = lines[ctx_start..ctx_end].join(" ");
                let in_markup_widget = window_text.contains("PreferencesGroup")
                    || window_text.contains("ActionRow")
                    || window_text.contains("SwitchRow")
                    || window_text.contains("ComboRow")
                    || window_text.contains("SpinRow")
                    || window_text.contains("EntryRow")
                    || window_text.contains("ExpanderRow")
                    || window_text.contains("Adw.Banner");
                let disabled_markup = window_text.contains("use_markup(false)")
                    || window_text.contains("use-markup: false");
                if in_markup_widget && !disabled_markup {
                    violations.push(format!("{}:{}: {}", path.display(), idx + 1, trimmed));
                }
            }
        }
    }
    assert!(
        violations.is_empty(),
        "unescaped Pango markup ampersands found:\n{}",
        violations.join("\n")
    );
}

#[test]
fn consolidation_import_migrates_thumbnails_trashes_duplicates_and_evaluates_folder() {
    let base = std::env::temp_dir().join(format!(
        "firstproof_linux_e2e_consolidation_{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&base);
    let main_lib = base.join("main_lib");
    let session = base.join("session");
    let cache_dir = base.join("cache");
    fs::create_dir_all(&main_lib).unwrap();
    fs::create_dir_all(&session).unwrap();
    fs::create_dir_all(&cache_dir).unwrap();

    // Create distinct synthetic JPEGs so IMG_DUP is identical across folders and IMG_UNIQUE is new.
    let dup_img = image::RgbImage::from_pixel(64, 48, image::Rgb([120, 120, 120]));
    let unique_img = image::RgbImage::from_pixel(80, 60, image::Rgb([40, 180, 90]));

    let main_dup = main_lib.join("IMG_DUP.jpg");
    dup_img.save(&main_dup).unwrap();

    let session_dup = session.join("IMG_DUP.jpg");
    fs::copy(&main_dup, &session_dup).unwrap();
    let dup_xmp = session.join("IMG_DUP.xmp");
    fs::write(&dup_xmp, b"<x:xmpmeta/>").unwrap();

    let session_unique = session.join("IMG_UNIQUE.jpg");
    unique_img.save(&session_unique).unwrap();
    let unique_xmp = session.join("IMG_UNIQUE.xmp");
    fs::write(&unique_xmp, b"<x:xmpmeta rating='4'/>").unwrap();

    // Index Main Library (non-portable) and source Session (portable).
    let main_cat = Database::resolve_catalog_path(&main_lib, false);
    let main_db = Database::open(&main_cat).unwrap();
    main_db.index_folder(&main_lib).unwrap();
    drop(main_db);

    let src_cat = Database::resolve_catalog_path(&session, true);
    let src_db = Database::open(&src_cat).unwrap();
    src_db.index_folder(&session).unwrap();

    // Seed disk-cached thumbnail for IMG_UNIQUE before import moves it.
    let sentinel_thumb = vec![0xFF, 0xD8, 0xFF, 0xE0, 0x55, 0x66];
    fs::write(
        thumbnail_cache_file_path(&cache_dir, &session_unique, 360),
        &sentinel_thumb,
    )
    .unwrap();

    // Execute exact Linux Import Sheet consolidation sequence.
    let candidates = collect_supported_photo_paths_recursive(&session);
    let thumb_snapshots = snapshot_disk_cached_thumbnails(&cache_dir, &candidates, 360);

    let options = ImportOptions {
        move_files: true,
        consolidate_sidecars: true,
        deduplicate_raw_over_jpeg: true,
        skip_duplicates: true,
        verify_checksum: true,
        subfolder_name: None,
        convert_to_dng: false,
        consolidate_duplicates: true,
    };
    let report = src_db
        .import_to_library(&[session.to_string_lossy().to_string()], &main_lib, &options, None)
        .expect("consolidating import succeeds");

    assert_eq!(report.imported_count, 1, "report: {report:?}");
    assert_eq!(report.skipped_duplicates, 1, "report: {report:?}");
    assert_eq!(report.error_count, 0, "report: {report:?}");

    let migrated = migrate_disk_cached_thumbnails(
        &cache_dir,
        &report.transferred_photos,
        &thumb_snapshots,
        360,
    );
    assert_eq!(migrated, 1);

    let specs: Vec<TrashTargetSpec> = report
        .verified_duplicate_targets
        .iter()
        .map(|t| TrashTargetSpec {
            master_path: t.master_path.clone(),
            extra_sidecar_paths: t.extra_sidecar_paths.clone(),
        })
        .collect();
    let trash_out = trash_masters_and_sidecars(&specs, |p| {
        fs::remove_file(p).map_err(|e| e.to_string())
    });
    assert_eq!(trash_out.failed_paths, Vec::<String>::new());
    assert_eq!(trash_out.trashed_master_paths.len(), 1);
    assert!(!session_dup.exists());
    assert!(!dup_xmp.exists());

    let dest_unique = main_lib.join("IMG_UNIQUE.jpg");
    assert!(dest_unique.is_file());
    assert_eq!(
        fs::read(thumbnail_cache_file_path(&cache_dir, &dest_unique, 360)).unwrap(),
        sentinel_thumb
    );

    assert_eq!(
        evaluate_folder_for_trash_after_consolidation(&session, &main_lib),
        DrainedFolderEvaluation::SafeToTrash
    );

    // Adding a remaining non-photo file must block drained-folder trashing.
    fs::write(session.join("clip.mov"), b"video").unwrap();
    assert_eq!(
        evaluate_folder_for_trash_after_consolidation(&session, &main_lib),
        DrainedFolderEvaluation::HasRemainingFiles {
            count: 1,
            sample_names: vec!["clip.mov".to_string()],
        }
    );

    let _ = fs::remove_dir_all(&base);
}
