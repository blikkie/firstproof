// SPDX-License-Identifier: MIT
// Copyright 2026 First Proof Developers

use firstproof_core::db::{Database, ImportOptions};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempDirGuard {
    path: PathBuf,
}

impl TempDirGuard {
    fn new(prefix: &str) -> Self {
        let id = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "firstproof_{}_{}_{}",
            prefix,
            std::process::id(),
            id
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Self { path: dir }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn consolidate_options(subfolder_name: Option<&str>) -> ImportOptions {
    ImportOptions {
        move_files: true,
        consolidate_sidecars: true,
        deduplicate_raw_over_jpeg: true,
        skip_duplicates: true,
        verify_checksum: true,
        subfolder_name: subfolder_name.map(|s| s.to_string()),
        convert_to_dng: false,
        consolidate_duplicates: true,
    }
}

#[test]
fn test_reimport_with_consolidate_moves_new_and_verifies_existing_duplicates() {
    let root = TempDirGuard::new("reimport_consolidate");
    let src_dir = root.path().join("Session_2026_05");
    let dst_dir = root.path().join("MainLibrary");
    fs::create_dir_all(&src_dir).unwrap();
    fs::create_dir_all(&dst_dir).unwrap();

    let a_bytes = b"RAW-FRAME-ALPHA-BYTES-0001";
    let b_bytes = b"RAW-FRAME-BETA-BYTES-0002";
    let src_a = src_dir.join("IMG_0001.CR2");
    let src_b = src_dir.join("IMG_0002.CR2");
    fs::write(&src_a, a_bytes).unwrap();
    fs::write(&src_b, b_bytes).unwrap();

    let src_cat = Database::resolve_catalog_path(&src_dir, true);
    let src_db = Database::open(&src_cat).unwrap();
    src_db.index_folder(&src_dir).unwrap();

    // First import: copy without moving into an earlier subfolder.
    let copy_opts = ImportOptions {
        move_files: false,
        subfolder_name: Some("2026-05-01 - Session".to_string()),
        ..Default::default()
    };
    let copy_report = src_db
        .import_to_library(
            &[src_dir.to_string_lossy().to_string()],
            &dst_dir,
            &copy_opts,
            None,
        )
        .unwrap();
    assert_eq!(copy_report.imported_count, 2);
    assert!(src_a.exists() && src_b.exists());

    // User adds one more new capture to the separate session folder, then consolidates later.
    let c_bytes = b"RAW-FRAME-GAMMA-BYTES-0003";
    let src_c = src_dir.join("IMG_0003.CR2");
    fs::write(&src_c, c_bytes).unwrap();
    src_db.index_folder(&src_dir).unwrap();

    let consolidate_opts = consolidate_options(Some("2026-12-11 - Session_2026_05"));
    let rep = src_db
        .import_to_library(
            &[src_dir.to_string_lossy().to_string()],
            &dst_dir,
            &consolidate_opts,
            None,
        )
        .unwrap();

    assert_eq!(rep.error_count, 0, "errors: {:?}", rep.error_messages);
    assert_eq!(rep.imported_count, 1);
    assert_eq!(rep.transferred_photos.len(), 1);
    assert_eq!(rep.transferred_photos[0].source_path, src_c.to_string_lossy());
    assert_eq!(
        rep.transferred_photos[0].dest_path,
        dst_dir
            .join("2026-12-11 - Session_2026_05/IMG_0003.CR2")
            .to_string_lossy()
    );
    assert_eq!(rep.skipped_duplicates, 2);
    assert_eq!(rep.reclaimed_duplicate_count, 2);
    assert_eq!(
        rep.reclaimed_duplicate_bytes,
        (a_bytes.len() + b_bytes.len()) as u64
    );
    assert!(!src_c.exists(), "New unique file must have moved to Main Library");
    assert!(dst_dir.join("2026-12-11 - Session_2026_05/IMG_0003.CR2").exists());
    let dup_masters: Vec<&str> = rep
        .verified_duplicate_targets
        .iter()
        .map(|t| t.master_path.as_str())
        .collect();
    assert_eq!(dup_masters.len(), 2);
    assert!(dup_masters.contains(&src_a.to_string_lossy().as_ref()));
    assert!(dup_masters.contains(&src_b.to_string_lossy().as_ref()));

    // Running consolidate a second time with only duplicates remaining must not create an empty subfolder.
    let rep2 = src_db
        .import_to_library(
            &[src_dir.to_string_lossy().to_string()],
            &dst_dir,
            &consolidate_options(Some("ShouldNotBeCreated")),
            None,
        )
        .unwrap();
    assert_eq!(rep2.imported_count, 0);
    assert_eq!(rep2.skipped_duplicates, 2);
    assert!(!dst_dir.join("ShouldNotBeCreated").exists());
}

#[test]
fn test_consolidate_collects_takeout_sidecars_and_leaves_non_photos_intact() {
    let root = TempDirGuard::new("consolidate_sidecars");
    let src_dir = root.path().join("GoogleTakeoutShoot");
    let dst_dir = root.path().join("MainLibrary");
    fs::create_dir_all(&src_dir).unwrap();
    fs::create_dir_all(&dst_dir).unwrap();

    let raw_bytes = b"IDENTICAL-CANON-RAW-DATA";
    fs::write(dst_dir.join("IMG_100.CR2"), raw_bytes).unwrap();
    let dst_cat = Database::resolve_catalog_path(&dst_dir, false);
    let dst_db = Database::open(&dst_cat).unwrap();
    dst_db.index_folder(&dst_dir).unwrap();
    drop(dst_db);

    let src_raw = src_dir.join("IMG_100.CR2");
    let src_xmp = src_dir.join("IMG_100.xmp");
    let src_alt_xmp = src_dir.join("IMG_100.CR2.xmp");
    let src_json = src_dir.join("IMG_100.CR2.json");
    let non_photo_note = src_dir.join("shoot_notes.txt");
    fs::write(&src_raw, raw_bytes).unwrap();
    fs::write(&src_xmp, b"<x:xmpmeta/>").unwrap();
    fs::write(&src_alt_xmp, b"<x:xmpmeta/>").unwrap();
    fs::write(&src_json, br#"{"title":"IMG_100"}"#).unwrap();
    fs::write(&non_photo_note, b"Keep field notes intact").unwrap();

    let src_db = Database::open_in_memory().unwrap();
    let rep = src_db
        .import_to_library(
            &[src_dir.to_string_lossy().to_string()],
            &dst_dir,
            &consolidate_options(None),
            None,
        )
        .unwrap();

    assert_eq!(rep.error_count, 0);
    assert_eq!(rep.reclaimed_duplicate_count, 1);
    assert_eq!(rep.verified_duplicate_targets.len(), 1);
    assert_eq!(
        rep.verified_duplicate_targets[0].master_path,
        src_raw.to_string_lossy().to_string()
    );
    assert_eq!(
        rep.verified_duplicate_targets[0].extra_sidecar_paths,
        vec![src_json.to_string_lossy().to_string()]
    );
    assert!(non_photo_note.exists());
}

#[test]
fn test_consolidate_queues_suppressed_raw_jpeg_siblings_even_when_consolidate_sidecars_false() {
    let root = TempDirGuard::new("consolidate_siblings_no_sidecar_merge");
    let src_dir = root.path().join("BurstPairSession");
    let dst_dir = root.path().join("MainLibrary");
    fs::create_dir_all(&src_dir).unwrap();
    fs::create_dir_all(&dst_dir).unwrap();

    let src_cr2 = src_dir.join("IMG_2020.CR2");
    let src_jpg = src_dir.join("IMG_2020.JPG");
    fs::write(&src_cr2, b"RAW-MASTER-SAME-CAPTURE").unwrap();
    fs::write(&src_jpg, b"JPG-SIBLING-SAME-CAPTURE").unwrap();

    let mut opts = consolidate_options(None);
    opts.consolidate_sidecars = false;

    let src_db = Database::open_in_memory().unwrap();
    let rep = src_db
        .import_to_library(
            &[src_dir.to_string_lossy().to_string()],
            &dst_dir,
            &opts,
            None,
        )
        .unwrap();

    assert_eq!(rep.error_count, 0);
    assert_eq!(rep.imported_count, 1);
    assert_eq!(rep.raw_over_jpeg_suppressed, 1);
    assert!(!src_cr2.exists());
    assert!(dst_dir.join("IMG_2020.CR2").exists());
    assert_eq!(rep.verified_duplicate_targets.len(), 1);
    assert_eq!(
        rep.verified_duplicate_targets[0].master_path,
        src_jpg.to_string_lossy().to_string()
    );
}

#[test]
fn test_consolidate_destination_raw_outranks_source_jpeg() {
    let root = TempDirGuard::new("consolidate_outrank");
    let src_dir = root.path().join("JpegExportBackup");
    let dst_dir = root.path().join("MainLibrary");
    fs::create_dir_all(&src_dir).unwrap();
    fs::create_dir_all(&dst_dir).unwrap();

    let dst_dng = dst_dir.join("DSC_0420.dng");
    fs::write(&dst_dng, b"DNG-SENSOR-PAYLOAD-999999").unwrap();
    let dst_cat = Database::resolve_catalog_path(&dst_dir, false);
    let dst_db = Database::open(&dst_cat).unwrap();
    dst_db.index_folder(&dst_dir).unwrap();
    drop(dst_db);

    let src_jpg = src_dir.join("DSC_0420.jpg");
    let jpg_bytes = b"SMALL-JPEG-DERIVATIVE";
    fs::write(&src_jpg, jpg_bytes).unwrap();

    let src_db = Database::open_in_memory().unwrap();
    let rep = src_db
        .import_to_library(
            &[src_dir.to_string_lossy().to_string()],
            &dst_dir,
            &consolidate_options(None),
            None,
        )
        .unwrap();

    assert_eq!(rep.error_count, 0, "errors: {:?}", rep.error_messages);
    assert_eq!(rep.imported_count, 0);
    assert_eq!(rep.skipped_duplicates, 1);
    assert_eq!(rep.reclaimed_duplicate_count, 1);
    assert_eq!(rep.reclaimed_duplicate_bytes, jpg_bytes.len() as u64);
    assert_eq!(rep.verified_duplicate_targets.len(), 1);
    assert_eq!(
        rep.verified_duplicate_targets[0].master_path,
        src_jpg.to_string_lossy().to_string()
    );
    assert!(dst_dng.exists());
}

#[test]
fn test_consolidate_refuses_reclamation_when_destination_missing_or_corrupted() {
    let root = TempDirGuard::new("consolidate_negative");
    let src_dir = root.path().join("Session");
    let dst_dir = root.path().join("MainLibrary");
    fs::create_dir_all(&src_dir).unwrap();
    fs::create_dir_all(&dst_dir).unwrap();

    let missing_in_dst = dst_dir.join("IMG_MISSING.CR2");
    let mismatch_in_dst = dst_dir.join("IMG_MISMATCH.CR2");
    fs::write(&missing_in_dst, b"DEST-WILL-DISAPPEAR").unwrap();
    fs::write(&mismatch_in_dst, b"DEST-BYTES-AAAAAAAA").unwrap();

    let dst_cat = Database::resolve_catalog_path(&dst_dir, false);
    let dst_db = Database::open(&dst_cat).unwrap();
    dst_db.index_folder(&dst_dir).unwrap();
    drop(dst_db);

    // Delete one destination file after indexing, and write same-length different bytes on source for the second.
    fs::remove_file(&missing_in_dst).unwrap();

    let src_missing = src_dir.join("IMG_MISSING.CR2");
    let src_mismatch = src_dir.join("IMG_MISMATCH.CR2");
    fs::write(&src_missing, b"DEST-WILL-DISAPPEAR").unwrap();
    fs::write(&src_mismatch, b"SRC!-BYTES-BBBBBBBB").unwrap();

    let src_db = Database::open_in_memory().unwrap();
    let rep = src_db
        .import_to_library(
            &[src_dir.to_string_lossy().to_string()],
            &dst_dir,
            &consolidate_options(None),
            None,
        )
        .unwrap();

    assert_eq!(rep.skipped_duplicates, 2);
    assert_eq!(rep.reclaimed_duplicate_count, 0);
    assert!(rep.verified_duplicate_targets.is_empty());
    assert_eq!(rep.error_count, 2);
    assert_eq!(rep.error_messages.len(), 2);
    assert!(src_missing.exists());
    assert!(src_mismatch.exists());
}

#[test]
fn test_consolidate_blocks_self_overlap_but_allows_external_reimport() {
    let root = TempDirGuard::new("self_overlap");
    let main_lib = root.path().join("MainLibrary");
    let sub_inside_lib = main_lib.join("2026-10-01 - Shoot");
    fs::create_dir_all(&sub_inside_lib).unwrap();
    let raw_inside = sub_inside_lib.join("IMG_777.CR2");
    fs::write(&raw_inside, b"DO-NOT-SELF-DELETE").unwrap();

    let db = Database::open_in_memory().unwrap();
    let opts = consolidate_options(None);

    // Source == Destination
    let err1 = db
        .import_to_library(
            &[main_lib.to_string_lossy().to_string()],
            &main_lib,
            &opts,
            None,
        )
        .unwrap_err();
    assert!(err1.contains("itself"), "unexpected err1: {}", err1);

    // Source inside Destination
    let err2 = db
        .import_to_library(
            &[sub_inside_lib.to_string_lossy().to_string()],
            &main_lib,
            &opts,
            None,
        )
        .unwrap_err();
    assert!(err2.contains("inside"), "unexpected err2: {}", err2);

    // Source is ancestor containing Destination
    let err3 = db
        .import_to_library(
            &[root.path().to_string_lossy().to_string()],
            &main_lib,
            &opts,
            None,
        )
        .unwrap_err();
    assert!(err3.contains("contains"), "unexpected err3: {}", err3);
    assert!(raw_inside.exists());
}

#[test]
fn test_prune_catalog_paths_only_removes_requested_rows_and_skips_missing_db() {
    let root = TempDirGuard::new("prune_catalog");
    let empty_dir = root.path().join("NoCatalogFolder");
    fs::create_dir_all(&empty_dir).unwrap();
    assert_eq!(
        Database::prune_catalog_paths(&empty_dir, &["/tmp/a.cr2".to_string()]).unwrap(),
        0
    );
    assert!(!Database::resolve_catalog_path(&empty_dir, true).exists());

    let shoot_dir = root.path().join("ShootWithCatalog");
    fs::create_dir_all(&shoot_dir).unwrap();
    let p1 = shoot_dir.join("A.CR2");
    let p2 = shoot_dir.join("B.CR2");
    fs::write(&p1, b"RAW-A").unwrap();
    fs::write(&p2, b"RAW-B").unwrap();

    let cat_path = Database::resolve_catalog_path(&shoot_dir, true);
    let db = Database::open(&cat_path).unwrap();
    db.index_folder(&shoot_dir).unwrap();
    drop(db);

    let removed = Database::prune_catalog_paths(
        &shoot_dir,
        &[p1.to_string_lossy().to_string()],
    )
    .unwrap();
    assert_eq!(removed, 1);

    let db_after = Database::open(&cat_path).unwrap();
    let remaining = db_after.get_all_photos().unwrap();
    assert_eq!(remaining.len(), 1);
    assert_eq!(remaining[0].file_path, p2.to_string_lossy());

    // Also verify non-portable (Application Support) catalog pruning when present.
    let local_dir = root.path().join("LocalCatalogShoot");
    fs::create_dir_all(&local_dir).unwrap();
    let lp1 = local_dir.join("L1.CR2");
    let lp2 = local_dir.join("L2.CR2");
    fs::write(&lp1, b"LOCAL-A").unwrap();
    fs::write(&lp2, b"LOCAL-B").unwrap();
    let local_cat_path = Database::resolve_catalog_path(&local_dir, false);
    let local_db = Database::open(&local_cat_path).unwrap();
    local_db.index_folder(&local_dir).unwrap();
    drop(local_db);

    let local_removed =
        Database::prune_catalog_paths(&local_dir, &[lp1.to_string_lossy().to_string()]).unwrap();
    assert_eq!(local_removed, 1);
    let local_after = Database::open(&local_cat_path).unwrap();
    let local_remaining = local_after.get_all_photos().unwrap();
    assert_eq!(local_remaining.len(), 1);
    assert_eq!(local_remaining[0].file_path, lp2.to_string_lossy());
    let _ = fs::remove_file(&local_cat_path);
}

#[test]
fn test_consolidate_cfa_verifies_raw_and_dng_pairs_bidirectionally() {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let fixture_cr2 = manifest_dir.join("tests/fixtures/_MG_2651.CR2");
    let fixture_dng = manifest_dir.join("tests/fixtures/_MG_2651.dng");
    if !fixture_cr2.exists() || !fixture_dng.exists() {
        return;
    }

    let root = TempDirGuard::new("cfa_raw_dng");

    // Direction A: Dest holds Archival DNG, Source holds identical proprietary CR2 -> recognize duplicate & queue CR2
    let src_a = root.path().join("SrcA");
    let dst_a = root.path().join("MainLibA");
    fs::create_dir_all(&src_a).unwrap();
    fs::create_dir_all(&dst_a).unwrap();
    fs::copy(&fixture_dng, dst_a.join("_MG_2651.dng")).unwrap();
    let dst_db_a = Database::open(Database::resolve_catalog_path(&dst_a, false)).unwrap();
    dst_db_a.index_folder(&dst_a).unwrap();
    drop(dst_db_a);

    let src_cr2_a = src_a.join("_MG_2651.CR2");
    fs::copy(&fixture_cr2, &src_cr2_a).unwrap();
    let src_db = Database::open_in_memory().unwrap();
    let rep_a = src_db
        .import_to_library(
            &[src_a.to_string_lossy().to_string()],
            &dst_a,
            &consolidate_options(None),
            None,
        )
        .unwrap();
    assert_eq!(rep_a.error_count, 0, "errors: {:?}", rep_a.error_messages);
    assert_eq!(rep_a.imported_count, 0);
    assert_eq!(rep_a.skipped_duplicates, 1);
    assert_eq!(
        rep_a.verified_duplicate_targets.len(),
        1,
        "CR2 matching Main Library DNG CFA must be queued for reclamation"
    );
    assert_eq!(
        rep_a.verified_duplicate_targets[0].master_path,
        src_cr2_a.to_string_lossy()
    );

    // Direction B: Dest holds proprietary CR2, Source holds identical clean DNG -> recognize duplicate & queue DNG
    let src_b = root.path().join("SrcB");
    let dst_b = root.path().join("MainLibB");
    fs::create_dir_all(&src_b).unwrap();
    fs::create_dir_all(&dst_b).unwrap();
    fs::copy(&fixture_cr2, dst_b.join("_MG_2651.CR2")).unwrap();
    let dst_db_b = Database::open(Database::resolve_catalog_path(&dst_b, false)).unwrap();
    dst_db_b.index_folder(&dst_b).unwrap();
    drop(dst_db_b);

    let src_dng_b = src_b.join("_MG_2651.dng");
    fs::copy(&fixture_dng, &src_dng_b).unwrap();
    let rep_b = src_db
        .import_to_library(
            &[src_b.to_string_lossy().to_string()],
            &dst_b,
            &consolidate_options(None),
            None,
        )
        .unwrap();
    assert_eq!(rep_b.error_count, 0, "errors: {:?}", rep_b.error_messages);
    assert_eq!(rep_b.imported_count, 0);
    assert_eq!(rep_b.skipped_duplicates, 1);
    assert_eq!(
        rep_b.verified_duplicate_targets[0].master_path,
        src_dng_b.to_string_lossy()
    );

    // Negative C: Dest holds fake/corrupt DNG sharing stem with real CR2 -> CR2 must be imported, NOT queued for trash
    let src_c = root.path().join("SrcC");
    let dst_c = root.path().join("MainLibC");
    fs::create_dir_all(&src_c).unwrap();
    fs::create_dir_all(&dst_c).unwrap();
    fs::write(dst_c.join("_MG_2651.dng"), b"CORRUPT-OR-DIFFERENT-DNG").unwrap();
    let dst_db_c = Database::open(Database::resolve_catalog_path(&dst_c, false)).unwrap();
    dst_db_c.index_folder(&dst_c).unwrap();
    drop(dst_db_c);

    let src_cr2_c = src_c.join("_MG_2651.CR2");
    fs::copy(&fixture_cr2, &src_cr2_c).unwrap();
    let rep_c = src_db
        .import_to_library(
            &[src_c.to_string_lossy().to_string()],
            &dst_c,
            &consolidate_options(None),
            None,
        )
        .unwrap();
    assert_eq!(rep_c.error_count, 0);
    assert_eq!(rep_c.imported_count, 1, "CR2 must be preserved/imported when dest DNG CFA does not match");
    assert_eq!(rep_c.skipped_duplicates, 0);
    assert!(rep_c.verified_duplicate_targets.is_empty());
    assert!(dst_c.join("_MG_2651.CR2").exists());

    // Negative D: Dest holds real CR2, Source holds non-matching clean DNG -> DNG must NOT be skipped/trashed
    let src_d = root.path().join("SrcD");
    let dst_d = root.path().join("MainLibD");
    fs::create_dir_all(&src_d).unwrap();
    fs::create_dir_all(&dst_d).unwrap();
    fs::copy(&fixture_cr2, dst_d.join("_MG_2651.CR2")).unwrap();
    let dst_db_d = Database::open(Database::resolve_catalog_path(&dst_d, false)).unwrap();
    dst_db_d.index_folder(&dst_d).unwrap();
    drop(dst_db_d);

    let src_fake_dng = src_d.join("_MG_2651.dng");
    fs::write(&src_fake_dng, b"DIFFERENT-DNG-PAYLOAD").unwrap();
    let rep_d = src_db
        .import_to_library(
            &[src_d.to_string_lossy().to_string()],
            &dst_d,
            &consolidate_options(None),
            None,
        )
        .unwrap();
    assert_eq!(rep_d.imported_count, 1, "Distinct clean DNG must not be discarded without CFA parity");
    assert_eq!(rep_d.skipped_duplicates, 0);
    assert!(rep_d.verified_duplicate_targets.is_empty());
    assert!(dst_d.join("_MG_2651.dng").exists());
}

#[test]
fn test_step1_filename_collision_with_different_content_imports_uniquely() {
    let root = TempDirGuard::new("step1_collision_unique");
    let src_dir = root.path().join("Src");
    let dst_dir = root.path().join("MainLibrary");
    fs::create_dir_all(&src_dir).unwrap();
    fs::create_dir_all(&dst_dir).unwrap();

    let dst_jpg = dst_dir.join("IMG_1726.jpg");
    fs::write(&dst_jpg, b"EXISTING-LIBRARY-JPEG-DATA").unwrap();
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let fixture_dng = manifest_dir.join("tests/fixtures/_MG_2651.dng");
    let has_dng_fixture = fixture_dng.exists();
    if has_dng_fixture {
        fs::copy(&fixture_dng, dst_dir.join("_MG_2651.dng")).unwrap();
    }

    let dst_db = Database::open(Database::resolve_catalog_path(&dst_dir, false)).unwrap();
    dst_db.index_folder(&dst_dir).unwrap();
    drop(dst_db);

    let src_jpg = src_dir.join("IMG_1726.jpg");
    fs::write(&src_jpg, b"NEW-ROLLOVER-JPEG-DIFFERENT-LENGTH-PAYLOAD").unwrap();
    if has_dng_fixture {
        fs::write(src_dir.join("_MG_2651.dng"), b"DIFFERENT-DNG-COUNTER-ROLLOVER").unwrap();
    }

    let src_db = Database::open_in_memory().unwrap();
    let rep = src_db
        .import_to_library(
            &[src_dir.to_string_lossy().to_string()],
            &dst_dir,
            &consolidate_options(None),
            None,
        )
        .unwrap();

    let expected_count = if has_dng_fixture { 2 } else { 1 };
    assert_eq!(rep.error_count, 0, "errors: {:?}", rep.error_messages);
    assert_eq!(rep.skipped_duplicates, 0);
    assert_eq!(rep.imported_count, expected_count);
    assert_eq!(fs::read(&dst_jpg).unwrap(), b"EXISTING-LIBRARY-JPEG-DATA");
    assert!(dst_dir.join("IMG_1726_1.jpg").exists());
    assert_eq!(
        fs::read(dst_dir.join("IMG_1726_1.jpg")).unwrap(),
        b"NEW-ROLLOVER-JPEG-DIFFERENT-LENGTH-PAYLOAD"
    );
    if has_dng_fixture {
        assert!(dst_dir.join("_MG_2651_1.dng").exists());
        assert_eq!(
            fs::read(dst_dir.join("_MG_2651_1.dng")).unwrap(),
            b"DIFFERENT-DNG-COUNTER-ROLLOVER"
        );
    }
}

#[test]
fn test_consolidate_dng_to_dng_cfa_and_xmp_edit_guard() {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let fixture_cr2 = manifest_dir.join("tests/fixtures/_MG_2651.CR2");
    let fixture_dng = manifest_dir.join("tests/fixtures/_MG_2651.dng");
    if !fixture_cr2.exists() || !fixture_dng.exists() {
        return;
    }

    let root = TempDirGuard::new("cfa_dng_to_dng_xmp");
    let fp_dng_dir = root.path().join("FpDng");
    fs::create_dir_all(&fp_dng_dir).unwrap();
    let fp_dng = fp_dng_dir.join("_MG_2651.dng");
    let dng_opts = firstproof_core::dng::DngConvertOptions {
        output_path: Some(fp_dng.clone()),
        delete_original: false,
        verify: true,
        quiet: true,
    };
    firstproof_core::dng::convert_raw_to_dng(&fixture_cr2, &dng_opts)
        .expect("Convert fixture CR2 to First Proof DNG");

    // Confirm our two DNGs truly differ in container byte size (First Proof vs Adobe DNG writer)
    assert_ne!(
        fs::metadata(&fp_dng).unwrap().len(),
        fs::metadata(&fixture_dng).unwrap().len(),
        "Test requires two DNGs of the same capture with different byte sizes"
    );

    let src_db = Database::open_in_memory().unwrap();

    // Case A1: Unedited DNG <-> DNG (flat Step 1 match)
    let src_a1 = root.path().join("SrcA1");
    let dst_a1 = root.path().join("MainLibA1");
    fs::create_dir_all(&src_a1).unwrap();
    fs::create_dir_all(&dst_a1).unwrap();
    fs::copy(&fp_dng, dst_a1.join("_MG_2651.dng")).unwrap();
    let dst_db_a1 = Database::open(Database::resolve_catalog_path(&dst_a1, false)).unwrap();
    dst_db_a1.index_folder(&dst_a1).unwrap();
    drop(dst_db_a1);

    let src_dng_a1 = src_a1.join("_MG_2651.dng");
    fs::copy(&fixture_dng, &src_dng_a1).unwrap();
    let rep_a1 = src_db
        .import_to_library(
            &[src_a1.to_string_lossy().to_string()],
            &dst_a1,
            &consolidate_options(None),
            None,
        )
        .unwrap();
    assert_eq!(rep_a1.error_count, 0, "errors: {:?}", rep_a1.error_messages);
    assert_eq!(rep_a1.skipped_duplicates, 1);
    assert_eq!(rep_a1.reclaimed_duplicate_count, 1);
    assert_eq!(rep_a1.verified_duplicate_targets.len(), 1);
    assert_eq!(
        rep_a1.verified_duplicate_targets[0].master_path,
        src_dng_a1.to_string_lossy()
    );

    // Case A2: Unedited DNG <-> DNG (cross-subfolder Step 3 match)
    let src_a2 = root.path().join("SrcA2");
    let dst_a2 = root.path().join("MainLibA2");
    let dst_a2_sub = dst_a2.join("2014-11-22");
    fs::create_dir_all(&src_a2).unwrap();
    fs::create_dir_all(&dst_a2_sub).unwrap();
    fs::copy(&fp_dng, dst_a2_sub.join("_MG_2651.dng")).unwrap();
    let dst_db_a2 = Database::open(Database::resolve_catalog_path(&dst_a2, false)).unwrap();
    dst_db_a2.index_folder(&dst_a2).unwrap();
    drop(dst_db_a2);

    let src_dng_a2 = src_a2.join("_MG_2651.dng");
    fs::copy(&fixture_dng, &src_dng_a2).unwrap();
    let rep_a2 = src_db
        .import_to_library(
            &[src_a2.to_string_lossy().to_string()],
            &dst_a2,
            &consolidate_options(Some("2026-12-28")),
            None,
        )
        .unwrap();
    assert_eq!(rep_a2.error_count, 0, "errors: {:?}", rep_a2.error_messages);
    assert_eq!(rep_a2.skipped_duplicates, 1);
    assert_eq!(rep_a2.reclaimed_duplicate_count, 1);
    assert_eq!(rep_a2.verified_duplicate_targets.len(), 1);
    assert_eq!(
        rep_a2.verified_duplicate_targets[0].master_path,
        src_dng_a2.to_string_lossy()
    );

    // Case B: Source DNG carries custom XMP edits, library DNG is unedited -> source preserved
    let mut edited_xmp = firstproof_core::xmp::XmpData::default();
    edited_xmp.edits.exposure = -1.65;
    edited_xmp.rating = Some(4);
    firstproof_core::xmp::write_xmp_file(&src_dng_a1, &edited_xmp).unwrap();

    let rep_b = src_db
        .import_to_library(
            &[src_a1.to_string_lossy().to_string()],
            &dst_a1,
            &consolidate_options(None),
            None,
        )
        .unwrap();
    assert_eq!(rep_b.skipped_duplicates, 1);
    assert_eq!(rep_b.reclaimed_duplicate_count, 0);
    assert!(rep_b.verified_duplicate_targets.is_empty());
    assert_eq!(rep_b.error_count, 1);
    assert!(
        rep_b.error_messages[0]
            .contains("carries custom XMP edits/metadata that the library copy lacks"),
        "unexpected error message: {}",
        rep_b.error_messages[0]
    );
    assert!(src_dng_a1.exists());

    // Case C: Both source and library DNG carry identical custom XMP edits -> reclaimed cleanly
    firstproof_core::xmp::write_xmp_file(dst_a1.join("_MG_2651.dng"), &edited_xmp).unwrap();
    let rep_c = src_db
        .import_to_library(
            &[src_a1.to_string_lossy().to_string()],
            &dst_a1,
            &consolidate_options(None),
            None,
        )
        .unwrap();
    assert_eq!(rep_c.error_count, 0, "errors: {:?}", rep_c.error_messages);
    assert_eq!(rep_c.skipped_duplicates, 1);
    assert_eq!(rep_c.reclaimed_duplicate_count, 1);
    assert_eq!(rep_c.verified_duplicate_targets.len(), 1);

    // Case D: Source and library DNG carry conflicting custom XMP edits -> source preserved
    let mut conflicting_xmp = edited_xmp.clone();
    conflicting_xmp.rating = Some(2);
    conflicting_xmp.edits.exposure = 0.5;
    firstproof_core::xmp::write_xmp_file(dst_a1.join("_MG_2651.dng"), &conflicting_xmp).unwrap();
    let rep_d = src_db
        .import_to_library(
            &[src_a1.to_string_lossy().to_string()],
            &dst_a1,
            &consolidate_options(None),
            None,
        )
        .unwrap();
    assert_eq!(rep_d.skipped_duplicates, 1);
    assert_eq!(rep_d.reclaimed_duplicate_count, 0);
    assert!(rep_d.verified_duplicate_targets.is_empty());
    assert_eq!(rep_d.error_count, 1);
    assert!(
        rep_d.error_messages[0]
            .contains("carry different XMP edits/metadata"),
        "unexpected error message: {}",
        rep_d.error_messages[0]
    );
    assert!(src_dng_a1.exists());

    // Case E: Source DNG has corrupt/unreadable XMP sidecar -> source preserved
    fs::write(src_dng_a1.with_extension("xmp"), [0xFF, 0xFE, 0x00]).unwrap();
    let rep_e_utf8 = src_db
        .import_to_library(
            &[src_a1.to_string_lossy().to_string()],
            &dst_a1,
            &consolidate_options(None),
            None,
        )
        .unwrap();
    assert_eq!(rep_e_utf8.skipped_duplicates, 1);
    assert_eq!(rep_e_utf8.reclaimed_duplicate_count, 0);
    assert!(rep_e_utf8.verified_duplicate_targets.is_empty());
    assert_eq!(rep_e_utf8.error_count, 1);
    assert!(
        rep_e_utf8.error_messages[0].contains("could not be read or parsed"),
        "unexpected error message: {}",
        rep_e_utf8.error_messages[0]
    );
    assert!(src_dng_a1.exists());

    fs::write(src_dng_a1.with_extension("xmp"), b"<x:xmpmeta><unclosed>").unwrap();
    let rep_e_xml = src_db
        .import_to_library(
            &[src_a1.to_string_lossy().to_string()],
            &dst_a1,
            &consolidate_options(None),
            None,
        )
        .unwrap();
    assert_eq!(rep_e_xml.skipped_duplicates, 1);
    assert_eq!(rep_e_xml.reclaimed_duplicate_count, 0);
    assert!(rep_e_xml.verified_duplicate_targets.is_empty());
    assert_eq!(rep_e_xml.error_count, 1);
    assert!(
        rep_e_xml.error_messages[0].contains("could not be read or parsed"),
        "unexpected error message: {}",
        rep_e_xml.error_messages[0]
    );
    assert!(src_dng_a1.exists());
}
