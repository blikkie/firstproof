use super::*;
use firstproof_core::dng::DngConvertReport;

fn make_item_report(
    source: &str,
    dng: &str,
    already_existed: bool,
    deleted_original: bool,
) -> DngConvertReport {
    DngConvertReport {
        source_path: PathBuf::from(source),
        dng_path: PathBuf::from(dng),
        source_size_bytes: 20_000_000,
        dng_size_bytes: 16_000_000,
        compression_ratio: 20.0,
        source_cfa_sha256: String::new(),
        disk_cfa_sha256: String::new(),
        verification_passed: true,
        deleted_original,
        already_existed,
        elapsed_ms: 250.0,
        sidecars_migrated: Vec::new(),
    }
}

#[test]
fn pure_transcoding_batch_classifies_all_as_newly_transcoded() {
    let report = DngBatchReport {
        total_requested: 3,
        converted_count: 3,
        reconciled_existing_count: 0,
        skipped_count: 0,
        failed_count: 0,
        total_source_bytes: 60_000_000,
        total_dng_bytes: 48_000_000,
        space_reclaimed_bytes: 0,
        reports: vec![
            make_item_report("/tmp/raw1.cr2", "/tmp/raw1.dng", false, false),
            make_item_report("/tmp/raw2.cr2", "/tmp/raw2.dng", false, false),
            make_item_report("/tmp/raw3.cr2", "/tmp/raw3.dng", false, false),
        ],
        error_messages: Vec::new(),
    };
    let t = summarize_dng_batch(&report);
    assert_eq!(t.newly_transcoded, 3);
    assert_eq!(t.reconciled_existing, 0);
    assert_eq!(t.deleted_originals, 0);
}

#[test]
fn reconciled_existing_dngs_are_never_reported_as_newly_transcoded() {
    let report = DngBatchReport {
        total_requested: 2,
        converted_count: 2,
        reconciled_existing_count: 2,
        skipped_count: 0,
        failed_count: 0,
        total_source_bytes: 40_000_000,
        total_dng_bytes: 32_000_000,
        space_reclaimed_bytes: 40_000_000,
        reports: vec![
            make_item_report("/tmp/raw1.cr2", "/tmp/raw1.dng", true, true),
            make_item_report("/tmp/raw2.cr2", "/tmp/raw2.dng", true, true),
        ],
        error_messages: Vec::new(),
    };
    let t = summarize_dng_batch(&report);
    assert_eq!(t.newly_transcoded, 0);
    assert_eq!(t.reconciled_existing, 2);
    assert_eq!(t.deleted_originals, 2);
}

#[test]
fn mixed_batch_calculates_independent_tallies() {
    let report = DngBatchReport {
        total_requested: 3,
        converted_count: 3,
        reconciled_existing_count: 1,
        skipped_count: 0,
        failed_count: 0,
        total_source_bytes: 60_000_000,
        total_dng_bytes: 48_000_000,
        space_reclaimed_bytes: 40_000_000,
        reports: vec![
            make_item_report("/tmp/raw1.cr2", "/tmp/raw1.dng", false, true),
            make_item_report("/tmp/raw2.cr2", "/tmp/raw2.dng", false, false),
            make_item_report("/tmp/raw3.cr2", "/tmp/raw3.dng", true, true),
        ],
        error_messages: Vec::new(),
    };
    let t = summarize_dng_batch(&report);
    assert_eq!(t.newly_transcoded, 2);
    assert_eq!(t.reconciled_existing, 1);
    assert_eq!(t.deleted_originals, 2);
}

#[test]
fn filters_proprietary_raws_excluding_dng_and_rasters() {
    let inputs = vec![
        "/a/photo1.CR2".to_string(),
        "/a/photo2.dng".to_string(),
        "/a/photo3.DNG".to_string(),
        "/a/photo4.arw".to_string(),
        "/a/photo5.jpg".to_string(),
    ];
    assert_eq!(
        filter_convertible_raw_paths(&inputs),
        vec!["/a/photo1.CR2".to_string(), "/a/photo4.arw".to_string()]
    );
}

#[test]
fn execute_cull_duplicates_uses_shared_trash_planner_and_updates_catalog() {
    let base = std::env::temp_dir().join(format!(
        "fp_linux_cull_dups_test_{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();

    let keep = base.join("KEEP.CR2");
    let dup = base.join("DUP.CR2");
    let dup_stem = base.join("DUP.xmp");
    let dup_full = base.join("DUP.CR2.XMP");
    let fail_dup = base.join("LOCKED.CR2");
    let fail_xmp = base.join("LOCKED.xmp");
    std::fs::write(&keep, b"keep").unwrap();
    std::fs::write(&dup, b"dup").unwrap();
    std::fs::write(&dup_stem, b"stem").unwrap();
    std::fs::write(&dup_full, b"full").unwrap();
    std::fs::write(&fail_dup, b"locked").unwrap();
    std::fs::write(&fail_xmp, b"locked-xmp").unwrap();

    let cat_path = Database::resolve_catalog_path(&base, true);
    let db = Database::open(&cat_path).unwrap();
    db.index_folder(&base).unwrap();

    let dup_str = dup.to_string_lossy().into_owned();
    let fail_str = fail_dup.to_string_lossy().into_owned();
    let out = execute_cull_duplicates(
        &cat_path,
        &[dup_str.clone(), dup_str, fail_str],
        |p| {
            if p.file_name().and_then(|n| n.to_str()) == Some("LOCKED.CR2") {
                return Err("locked".to_string());
            }
            std::fs::remove_file(p).map_err(|e| e.to_string())
        },
    )
    .unwrap();

    assert_eq!(out.trashed, 1);
    assert_eq!(out.failed, 1);
    assert!(!dup.exists());
    assert!(!dup_stem.exists());
    assert!(!dup_full.exists());
    assert!(fail_dup.exists());
    assert!(fail_xmp.exists());

    let remaining: Vec<String> = db
        .get_all_photos()
        .unwrap()
        .into_iter()
        .map(|p| p.file_path)
        .collect();
    assert_eq!(remaining.len(), 2);
    assert!(!remaining.contains(&dup.to_string_lossy().to_string()));

    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn dng_batch_migrates_disk_cached_thumbnails() {
    let base = std::env::temp_dir().join(format!(
        "fp_linux_dng_thumb_mig_{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&base);
    let cache_dir = base.join("cache");
    std::fs::create_dir_all(&cache_dir).unwrap();

    let src = base.join("IMG_1.CR2");
    let dst = base.join("IMG_1.dng");
    std::fs::write(&src, b"raw").unwrap();
    let sentinel = vec![0xFF, 0xD8, 0xFF, 0xE0, 0x33, 0x44];
    std::fs::write(
        crate::thumb_disk_cache::thumbnail_cache_file_path(&cache_dir, &src, 360),
        &sentinel,
    )
    .unwrap();

    let src_str = src.to_string_lossy().into_owned();
    let snapshots = snapshot_disk_cached_thumbnails(&cache_dir, std::slice::from_ref(&src_str), 360);
    std::fs::write(&dst, b"dng").unwrap();
    let report = DngBatchReport {
        total_requested: 1,
        converted_count: 1,
        reconciled_existing_count: 0,
        skipped_count: 0,
        failed_count: 0,
        total_source_bytes: 3,
        total_dng_bytes: 3,
        space_reclaimed_bytes: 0,
        reports: vec![make_item_report(
            &src_str,
            &dst.to_string_lossy(),
            false,
            false,
        )],
        error_messages: Vec::new(),
    };
    let pairs = dng_transferred_records(&report);
    assert_eq!(migrate_disk_cached_thumbnails(&cache_dir, &pairs, &snapshots, 360), 1);
    assert_eq!(
        std::fs::read(crate::thumb_disk_cache::thumbnail_cache_file_path(&cache_dir, &dst, 360))
            .unwrap(),
        sentinel
    );

    let _ = std::fs::remove_dir_all(&base);
}
