    use super::*;
    use std::fs::File;
    use std::io::Write;

    #[test]
    fn test_db_init_and_crud() {
        let db = Database::open_in_memory().expect("Should create in-memory db");

        let record = PhotoRecord {
            id: 0,
            file_path: "/photos/IMG_0001.CR2".to_string(),
            file_name: "IMG_0001.CR2".to_string(),
            file_size: 25000000,
            modified_time: 1600000000,
            camera_make: Some("Canon".to_string()),
            camera_model: Some("Canon EOS 5D Mark IV".to_string()),
            lens_model: Some("EF 24-70mm f/2.8L II USM".to_string()),
            iso: Some(100),
            aperture: Some(2.8),
            shutter_speed: Some("1/200".to_string()),
            focal_length: Some(50.0),
            taken_time: Some(1600000000),
            latitude: Some(37.7749),
            longitude: Some(-122.4194),
            title: Some("Half Dome".to_string()),
            description: Some("Test Photo".to_string()),
            creator: Some("Ansel Adams".to_string()),
            copyright: Some("© 2026".to_string()),
            keywords: Some("nature, mountain".to_string()),
            rating: Some(5),
            status: "Pick".to_string(),
            has_xmp: true,
            has_takeout: false,
            created_at: 1600000000,
            updated_at: 1600000000,
        };

        db.upsert_photo(&record).expect("Should insert photo");

        let fetched = db
            .get_photo("/photos/IMG_0001.CR2")
            .expect("Query should succeed")
            .expect("Photo should exist");

        assert_eq!(fetched.file_name, "IMG_0001.CR2");
        assert_eq!(fetched.rating, Some(5));
        assert_eq!(fetched.status, "Pick");
        assert_eq!(fetched.camera_make.as_deref(), Some("Canon"));
        assert_eq!(fetched.title.as_deref(), Some("Half Dome"));
        assert_eq!(fetched.creator.as_deref(), Some("Ansel Adams"));
        assert_eq!(fetched.keywords.as_deref(), Some("nature, mountain"));

        // Test update metadata
        let meta_updated = db
            .update_photo_metadata(
                "/photos/IMG_0001.CR2",
                Some("El Capitan"),
                Some("Updated Caption"),
                Some("Galen Rowell"),
                Some("© 2026 All Rights Reserved"),
                Some("climbing, yosemite"),
            )
            .expect("Metadata update should succeed");
        assert!(meta_updated);

        let refetched_meta = db.get_photo("/photos/IMG_0001.CR2").unwrap().unwrap();
        assert_eq!(refetched_meta.title.as_deref(), Some("El Capitan"));
        assert_eq!(refetched_meta.creator.as_deref(), Some("Galen Rowell"));
        assert_eq!(refetched_meta.keywords.as_deref(), Some("climbing, yosemite"));

        // Test update rating & status
        let updated = db
            .update_rating_status("/photos/IMG_0001.CR2", Some(3), "Reject")
            .expect("Update should succeed");
        assert!(updated);

        let refetched = db
            .get_photo("/photos/IMG_0001.CR2")
            .unwrap()
            .unwrap();
        assert_eq!(refetched.rating, Some(3));
        assert_eq!(refetched.status, "Reject");

        let all = db.get_all_photos().unwrap();
        assert_eq!(all.len(), 1);
    }

    #[test]
    fn test_catalog_path_resolution() {
        let external = Path::new("/Volumes/ExternalSSD/Photos");
        let path = Database::resolve_catalog_path(external, false);
        assert_eq!(path, external.join(".firstproof").join("catalog.db"));

        let internal = Path::new("/dummy/internal/Pictures");
        let path_portable = Database::resolve_catalog_path(internal, true);
        assert_eq!(path_portable, internal.join(".firstproof").join("catalog.db"));
    }

    #[test]
    fn test_index_folder() {
        let temp_dir = std::env::temp_dir().join("firstproof_test_db_index");
        let _ = fs::create_dir_all(&temp_dir);

        let image_path = temp_dir.join("sample.jpg");
        let json_path = temp_dir.join("sample.jpg.json");

        let mut f = File::create(&image_path).unwrap();
        f.write_all(b"dummy jpeg content").unwrap();

        let json_content = r#"{
            "title": "sample.jpg",
            "description": "Takeout Description",
            "geoData": { "latitude": 40.7128, "longitude": -74.0060, "altitude": 5.0 },
            "photoTakenTime": { "timestamp": "1620000000" }
        }"#;
        fs::write(&json_path, json_content).unwrap();

        let db = Database::open_in_memory().unwrap();
        let indexed = db.index_folder(&temp_dir).unwrap();
        assert_eq!(indexed, 1);

        let photo = db.get_photo(&image_path.to_string_lossy()).unwrap().unwrap();
        assert_eq!(photo.file_name, "sample.jpg");
        assert_eq!(photo.latitude, Some(40.7128));
        assert_eq!(photo.longitude, Some(-74.0060));
        assert_eq!(photo.taken_time, Some(1620000000));
        assert_eq!(photo.description.as_deref(), Some("Takeout Description"));
        assert!(photo.has_takeout);

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_index_folder_skips_lightroom_lrdata_bundles() {
        let temp_dir = std::env::temp_dir().join("firstproof_test_lrdata_skip");
        let _ = fs::remove_dir_all(&temp_dir);
        let lrdata = temp_dir.join("Lightroom Catalog Previews.lrdata").join("ABCD");
        fs::create_dir_all(&lrdata).unwrap();
        fs::write(temp_dir.join("real_photo.jpg"), b"dummy").unwrap();
        fs::write(lrdata.join("cached_preview.jpg"), b"dummy").unwrap();

        let db = Database::open_in_memory().unwrap();
        let indexed = db.index_folder(&temp_dir).unwrap();
        assert_eq!(indexed, 1);
        let all = db.get_all_photos().unwrap();
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].file_name, "real_photo.jpg");

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_export_portable_package() {
        let src_dir = std::env::temp_dir().join("firstproof_test_src_export");
        let dst_dir = std::env::temp_dir().join("firstproof_test_dst_export");
        let _ = fs::remove_dir_all(&src_dir);
        let _ = fs::remove_dir_all(&dst_dir);
        let _ = fs::create_dir_all(&src_dir);

        let img_path = src_dir.join("photo1.jpg");
        let xmp_path = src_dir.join("photo1.jpg.xmp");
        let _ = fs::write(&img_path, b"dummy img data");
        let _ = fs::write(&xmp_path, b"<x:xmpmeta></x:xmpmeta>");

        let src_catalog = Database::resolve_catalog_path(&src_dir, true);
        let src_db = Database::open(&src_catalog).unwrap();
        src_db.index_folder(&src_dir).unwrap();
        assert_eq!(src_db.get_all_photos().unwrap().len(), 1);

        // Test Copy Mode
        let paths = vec![img_path.to_string_lossy().to_string()];
        let report = src_db.export_portable_package(&paths, &dst_dir, false).unwrap();
        assert_eq!(report.exported_count, 1);
        assert_eq!(report.error_count, 0);

        // Verify destination has photo, xmp sidecar, and catalog
        assert!(dst_dir.join("photo1.jpg").exists());
        assert!(dst_dir.join("photo1.jpg.xmp").exists());
        let dst_catalog = dst_dir.join(".firstproof").join("catalog.db");
        assert!(dst_catalog.exists());

        let dst_db = Database::open(&dst_catalog).unwrap();
        let dst_photos = dst_db.get_all_photos().unwrap();
        assert_eq!(dst_photos.len(), 1);
        assert_eq!(dst_photos[0].file_name, "photo1.jpg");

        // Verify source is still intact (Copy mode)
        assert!(img_path.exists());
        assert!(xmp_path.exists());
        assert_eq!(src_db.get_all_photos().unwrap().len(), 1);

        // Test Move Mode on a second image
        let img2_path = src_dir.join("photo2.jpg");
        let _ = fs::write(&img2_path, b"dummy img data 2");
        src_db.index_folder(&src_dir).unwrap();
        assert_eq!(src_db.get_all_photos().unwrap().len(), 2);

        let paths2 = vec![img2_path.to_string_lossy().to_string()];
        let report2 = src_db.export_portable_package(&paths2, &dst_dir, true).unwrap();
        assert_eq!(report2.exported_count, 1);

        // Verify photo2 is now in destination and REMOVED from source
        assert!(dst_dir.join("photo2.jpg").exists());
        assert!(!img2_path.exists());
        assert_eq!(src_db.get_all_photos().unwrap().len(), 1);

        let _ = fs::remove_dir_all(&src_dir);
        let _ = fs::remove_dir_all(&dst_dir);
    }

    #[test]
    fn test_import_to_library_deduplication_and_consolidation() {
        let src_dir = std::env::temp_dir().join("firstproof_test_src_import");
        let dst_dir = std::env::temp_dir().join("firstproof_test_dst_import");
        let _ = fs::remove_dir_all(&src_dir);
        let _ = fs::remove_dir_all(&dst_dir);
        let _ = fs::create_dir_all(&src_dir);
        let _ = fs::create_dir_all(&dst_dir);

        // 1. Create RAW + JPEG pair: RAW should win over JPEG
        let raw_path = src_dir.join("IMG_0100.CR2");
        let jpg_path = src_dir.join("IMG_0100.JPG");
        fs::write(&raw_path, b"RAW sensor data 1234567890").unwrap();
        fs::write(&jpg_path, b"JPEG compressed 1234").unwrap();

        // Also create a cross-directory exported JPEG duplicate (e.g. Darktable export subfolder)
        let export_dir = src_dir.join("darktable_exported").join("web");
        fs::create_dir_all(&export_dir).unwrap();
        let exported_jpg = export_dir.join("IMG_0100.JPG");
        fs::write(&exported_jpg, b"JPEG export 1234").unwrap();

        // 2. Create third-party Lightroom/Darktable sidecar and Takeout sidecar
        let xmp_path = src_dir.join("IMG_0100.CR2.xmp");
        fs::write(&xmp_path, b"<x:xmpmeta xmlns:x=\"adobe:ns:meta/\"><rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\"><rdf:Description xmlns:dc=\"http://purl.org/dc/elements/1.1/\" xmlns:xmp=\"http://ns.adobe.com/xap/1.0/\"><xmp:Rating>5</xmp:Rating><dc:title><rdf:Alt><rdf:li xml:lang=\"x-default\">Authentic Horizon</rdf:li></rdf:Alt></dc:title></rdf:Description></rdf:RDF></x:xmpmeta>").unwrap();

        let src_catalog = Database::resolve_catalog_path(&src_dir, true);
        let src_db = Database::open(&src_catalog).unwrap();
        src_db.index_folder(&src_dir).unwrap();

        let options = ImportOptions {
            move_files: false,
            consolidate_sidecars: true,
            deduplicate_raw_over_jpeg: true,
            skip_duplicates: true,
            verify_checksum: true,
            subfolder_name: Some("2026-09-13".to_string()),
            convert_to_dng: false,
            consolidate_duplicates: false,
        };

        let report = src_db.import_to_library(
            &[src_dir.to_string_lossy().to_string()],
            &dst_dir,
            &options,
            None,
        ).unwrap();

        // RAW over JPEG: 1 imported, 2 suppressed (sibling + exported subfolder)
        assert_eq!(report.total_found, 3);
        assert_eq!(report.imported_count, 1);
        assert_eq!(report.raw_over_jpeg_suppressed, 2);
        assert_eq!(report.consolidated_sidecars, 1);
        assert_eq!(report.error_count, 0);

        let target_subfolder = dst_dir.join("2026-09-13");
        assert!(target_subfolder.join("IMG_0100.CR2").exists());
        // JPEG suppressed: not copied
        assert!(!target_subfolder.join("IMG_0100.JPG").exists());
        // Unified single XMP exists
        assert!(target_subfolder.join("IMG_0100.xmp").exists());
        // Third-party .CR2.xmp was NOT copied to destination: consolidated into .xmp!
        assert!(!target_subfolder.join("IMG_0100.CR2.xmp").exists());

        // Verify metadata in consolidated XMP
        let parsed_xmp = xmp::io::read_xmp_file(target_subfolder.join("IMG_0100.xmp")).unwrap();
        assert_eq!(parsed_xmp.rating, Some(5));
        assert_eq!(parsed_xmp.title.as_deref(), Some("Authentic Horizon"));

        // Duplicate suppression test: re-importing should skip
        let report_dup = src_db.import_to_library(
            &[src_dir.to_string_lossy().to_string()],
            &dst_dir,
            &options,
            None,
        ).unwrap();
        assert_eq!(report_dup.skipped_duplicates, 1);
        assert_eq!(report_dup.imported_count, 0);

        let _ = fs::remove_dir_all(&src_dir);
        let _ = fs::remove_dir_all(&dst_dir);
    }

    #[test]
    fn test_import_move_with_checksum_verification() {
        let src_dir = std::env::temp_dir().join("firstproof_test_src_move");
        let dst_dir = std::env::temp_dir().join("firstproof_test_dst_move");
        let _ = fs::remove_dir_all(&src_dir);
        let _ = fs::remove_dir_all(&dst_dir);
        let _ = fs::create_dir_all(&src_dir);
        let _ = fs::create_dir_all(&dst_dir);

        let raw_path = src_dir.join("FRAME_001.ARW");
        fs::write(&raw_path, b"RAW Sony CFA frame 987654321").unwrap();

        let src_catalog = Database::resolve_catalog_path(&src_dir, true);
        let src_db = Database::open(&src_catalog).unwrap();
        src_db.index_folder(&src_dir).unwrap();
        assert_eq!(src_db.get_all_photos().unwrap().len(), 1);

        let options = ImportOptions {
            move_files: true,
            consolidate_sidecars: true,
            deduplicate_raw_over_jpeg: true,
            skip_duplicates: true,
            verify_checksum: true,
            subfolder_name: None,
            convert_to_dng: false,
            consolidate_duplicates: false,
        };

        let report = src_db.import_to_library(
            &[raw_path.to_string_lossy().to_string()],
            &dst_dir,
            &options,
            None,
        ).unwrap();

        assert_eq!(report.imported_count, 1);
        assert_eq!(report.error_count, 0);

        // Verify destination exists and has exact same byte content
        let dst_file = dst_dir.join("FRAME_001.ARW");
        assert!(dst_file.exists());
        assert_eq!(fs::read(&dst_file).unwrap(), b"RAW Sony CFA frame 987654321");

        // Verify source was safely removed only after verified bit parity
        assert!(!raw_path.exists());
        assert_eq!(src_db.get_all_photos().unwrap().len(), 0);

        let _ = fs::remove_dir_all(&src_dir);
        let _ = fs::remove_dir_all(&dst_dir);
    }

    #[test]
    fn test_supported_raw_extensions_indexing() {
        let temp_dir = std::env::temp_dir().join("firstproof_test_raw_extensions");
        let _ = fs::remove_dir_all(&temp_dir);
        let _ = fs::create_dir_all(&temp_dir);

        let test_files = [
            "canon_5div.cr2",
            "canon_r5.cr3",
            "fuji_xt3.raf",
            "leica_q2.dng",
            "nikon_z6.nef",
            "olympus_em1.orf",
            "panasonic_s5.rw2",
            "sony_a7iii.arw",
            "pentax_k1.pef",
            "panasonic_lx3.raw",
        ];

        for name in &test_files {
            let p = temp_dir.join(name);
            fs::write(&p, b"dummy raw data").unwrap();
            assert!(is_supported_image(&p), "Failed to recognize {}", name);
            assert!(is_raw_format(&p), "Failed to identify as raw format {}", name);
        }

        let db = Database::open_in_memory().unwrap();
        let count = db.index_folder(&temp_dir).unwrap();
        assert_eq!(count as usize, test_files.len());

        let all = db.get_all_photos().unwrap();
        assert_eq!(all.len(), test_files.len());

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_recursive_stem_normalization() {
        assert_eq!(normalize_stem("IMG_1234"), "img_1234");
        assert_eq!(normalize_stem("IMG_1234.CR2"), "img_1234.cr2");
        assert_eq!(normalize_stem("IMG_1234-1"), "img_1234");
        assert_eq!(normalize_stem("IMG_1234-2"), "img_1234");
        assert_eq!(normalize_stem("IMG_1234_edited"), "img_1234");
        assert_eq!(normalize_stem("IMG_1234-edited"), "img_1234");
        assert_eq!(normalize_stem("IMG_1234_edit"), "img_1234");
        assert_eq!(normalize_stem("IMG_1234_export"), "img_1234");
        assert_eq!(normalize_stem("IMG_1234_edited-1"), "img_1234");
        assert_eq!(normalize_stem("IMG_1234_edited-2"), "img_1234");
        assert_eq!(normalize_stem("IMG_1234_edited_1"), "img_1234");
        assert_eq!(normalize_stem("DSC04321-edit-1"), "dsc04321");
        assert_eq!(normalize_stem("PHOTO (1)"), "photo");
        assert_eq!(normalize_stem("PHOTO (2)"), "photo");
        assert_eq!(normalize_stem("_MG_5678-1"), "_mg_5678");
        assert_eq!(normalize_stem("PXL_20241018_123456789"), "pxl_20241018_123456789");
    }

    #[test]
    fn test_lightroom_export_deduplication_and_precedence() {
        let src_dir = std::env::temp_dir().join("firstproof_test_lr_dedup_src");
        let dst_dir = std::env::temp_dir().join("firstproof_test_lr_dedup_dst");
        let _ = fs::remove_dir_all(&src_dir);
        let _ = fs::remove_dir_all(&dst_dir);
        let _ = fs::create_dir_all(&src_dir);
        let _ = fs::create_dir_all(&dst_dir);

        // Capture 1: Camera RAW shoot with Lightroom collision & edited exports
        // True master: IMG_1234.CR2
        fs::write(src_dir.join("IMG_1234.CR2"), b"Canon 14-bit RAW CFA data").unwrap();
        fs::write(src_dir.join("IMG_1234-1.dng"), b"Lightroom DNG collision copy").unwrap();
        fs::write(src_dir.join("IMG_1234_edited.jpg"), b"Baked edited JPEG export").unwrap();
        fs::write(src_dir.join("IMG_1234_edited-1.jpg"), b"Baked edited JPEG collision copy").unwrap();

        // Capture 2: Original camera/phone JPEG shoot with Lightroom derivatives
        // True master: IMG_5678.jpg
        fs::write(src_dir.join("IMG_5678.jpg"), b"Original untouched JPEG master").unwrap();
        fs::write(src_dir.join("IMG_5678_edited.jpg"), b"Lightroom derivative edit").unwrap();
        fs::write(src_dir.join("IMG_5678-1.jpg"), b"Lightroom collision derivative").unwrap();
        fs::write(src_dir.join("IMG_5678_edited-1.jpg"), b"Lightroom compound collision derivative").unwrap();

        let src_catalog = Database::resolve_catalog_path(&src_dir, true);
        let src_db = Database::open(&src_catalog).unwrap();
        src_db.index_folder(&src_dir).unwrap();

        let options = ImportOptions {
            move_files: false,
            consolidate_sidecars: true,
            deduplicate_raw_over_jpeg: true,
            skip_duplicates: true,
            verify_checksum: true,
            subfolder_name: None,
            convert_to_dng: false,
            consolidate_duplicates: false,
        };

        let report = src_db.import_to_library(
            &[src_dir.to_string_lossy().to_string()],
            &dst_dir,
            &options,
            None,
        ).unwrap();

        // 8 total files found across the 2 captures: exactly 2 masters imported!
        assert_eq!(report.total_found, 8);
        assert_eq!(report.imported_count, 2);
        assert_eq!(report.duplicate_clones_suppressed, 4);
        assert_eq!(report.raw_over_jpeg_suppressed, 2);
        assert_eq!(report.error_count, 0);

        // Verification: Destination folder contains strictly the 2 true masters
        assert!(dst_dir.join("IMG_1234.CR2").exists(), "RAW master must be imported");
        assert!(!dst_dir.join("IMG_1234-1.dng").exists(), "Collision DNG must be suppressed");
        assert!(!dst_dir.join("IMG_1234_edited.jpg").exists(), "Edited JPEG must be suppressed");
        assert!(!dst_dir.join("IMG_1234_edited-1.jpg").exists(), "Compound collision JPEG must be suppressed");

        assert!(dst_dir.join("IMG_5678.jpg").exists(), "Untouched original JPEG master must be imported");
        assert!(!dst_dir.join("IMG_5678_edited.jpg").exists(), "Edited JPEG clone must be suppressed");
        assert!(!dst_dir.join("IMG_5678-1.jpg").exists(), "Collision JPEG clone must be suppressed");
        assert!(!dst_dir.join("IMG_5678_edited-1.jpg").exists(), "Compound collision JPEG clone must be suppressed");

        let _ = fs::remove_dir_all(&src_dir);
        let _ = fs::remove_dir_all(&dst_dir);
    }

    #[test]
    fn test_filter_derivative_records_in_place_browsing() {
        let temp_dir = std::env::temp_dir().join("firstproof_test_filter_derivatives");
        let _ = fs::remove_dir_all(&temp_dir);
        let _ = fs::create_dir_all(&temp_dir);

        // Capture A: RAW with collision DNG and edited JPEG
        fs::write(temp_dir.join("IMG_0001.CR2"), b"Canon RAW").unwrap();
        fs::write(temp_dir.join("IMG_0001-1.dng"), b"Lightroom DNG").unwrap();
        fs::write(temp_dir.join("IMG_0001_edited.jpg"), b"JPEG edit").unwrap();

        // Capture B: Clean phone JPEG with derivative exports
        fs::write(temp_dir.join("IMG_0002.jpg"), b"Phone JPEG master").unwrap();
        fs::write(temp_dir.join("IMG_0002_edited.jpg"), b"Phone JPEG edit").unwrap();

        // Capture C: Standalone photo without duplicates
        fs::write(temp_dir.join("IMG_0003.CR2"), b"Clean RAW").unwrap();

        let db = Database::open_in_memory().unwrap();
        db.index_folder(&temp_dir).unwrap();

        let all_records = db.get_all_photos().unwrap();
        assert_eq!(all_records.len(), 6, "All 6 files exist in database index");

        let filtered = db.filter_derivative_records(all_records);
        assert_eq!(filtered.len(), 3, "Filtered view must retain strictly the 3 master negatives");

        let filtered_names: Vec<String> = filtered.into_iter().map(|r| r.file_name).collect();
        assert!(filtered_names.contains(&"IMG_0001.CR2".to_string()));
        assert!(!filtered_names.contains(&"IMG_0001-1.dng".to_string()));
        assert!(!filtered_names.contains(&"IMG_0001_edited.jpg".to_string()));

        assert!(filtered_names.contains(&"IMG_0002.jpg".to_string()));
        assert!(!filtered_names.contains(&"IMG_0002_edited.jpg".to_string()));

        assert!(filtered_names.contains(&"IMG_0003.CR2".to_string()));

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_import_to_library_skips_when_original_already_in_main_library_subfolder() {
        let src_dir = std::env::temp_dir().join("firstproof_test_cross_subfolder_src");
        let dst_lib = std::env::temp_dir().join("firstproof_test_cross_subfolder_dst");
        let _ = fs::remove_dir_all(&src_dir);
        let _ = fs::remove_dir_all(&dst_lib);
        let _ = fs::create_dir_all(&src_dir);
        let _ = fs::create_dir_all(&dst_lib);

        // Pre-populate destination library with existing shoot in subfolder "2024-05-10"
        let existing_subfolder = dst_lib.join("2024-05-10");
        let _ = fs::create_dir_all(&existing_subfolder);
        let existing_photo = existing_subfolder.join("IMG_9999.CR2");
        fs::write(&existing_photo, b"Canon RAW original in destination library").unwrap();

        let dst_catalog = Database::resolve_catalog_path(&dst_lib, false);
        let dst_db = Database::open(&dst_catalog).unwrap();
        dst_db.index_folder(&dst_lib).unwrap();
        assert_eq!(dst_db.get_all_photos().unwrap().len(), 1, "Existing photo indexed in main library");

        // Source folder has the same photo (e.g. from a Lightroom Export or backup)
        let src_photo = src_dir.join("IMG_9999.CR2");
        fs::write(&src_photo, b"Canon RAW original in destination library").unwrap();

        let src_catalog = Database::resolve_catalog_path(&src_dir, true);
        let src_db = Database::open(&src_catalog).unwrap();
        src_db.index_folder(&src_dir).unwrap();

        let options = ImportOptions {
            move_files: false,
            consolidate_sidecars: true,
            deduplicate_raw_over_jpeg: true,
            skip_duplicates: true,
            verify_checksum: true,
            subfolder_name: Some("2026-10-18 - Lightroom Export".to_string()),
            convert_to_dng: false,
            consolidate_duplicates: false,
        };

        let report = src_db.import_to_library(
            &[src_dir.to_string_lossy().to_string()],
            &dst_lib,
            &options,
            None,
        ).unwrap();

        // Must be detected as duplicate across subfolders and skipped!
        assert_eq!(report.total_found, 1);
        assert_eq!(report.skipped_duplicates, 1, "Photo must be skipped because original is already in destination library");
        assert_eq!(report.imported_count, 0, "Zero duplicates imported");

        let export_dest_folder = dst_lib.join("2026-10-18 - Lightroom Export");
        assert!(!export_dest_folder.join("IMG_9999.CR2").exists(), "Duplicate file must NOT be created in new subfolder");

        let _ = fs::remove_dir_all(&src_dir);
        let _ = fs::remove_dir_all(&dst_lib);
    }

    #[test]
    fn test_import_to_library_imports_original_when_destination_only_has_derivative() {
        let src_dir = std::env::temp_dir().join("firstproof_test_import_original_src");
        let dst_lib = std::env::temp_dir().join("firstproof_test_import_original_dst");
        let _ = fs::remove_dir_all(&src_dir);
        let _ = fs::remove_dir_all(&dst_lib);
        let _ = fs::create_dir_all(&src_dir);
        let _ = fs::create_dir_all(&dst_lib);

        // Pre-populate destination library with ONLY a derivative (e.g. IMG_8888_edited.jpg)
        let existing_subfolder = dst_lib.join("Previous Export");
        let _ = fs::create_dir_all(&existing_subfolder);
        let derivative_photo = existing_subfolder.join("IMG_8888_edited.jpg");
        fs::write(&derivative_photo, b"Edited JPEG derivative in library").unwrap();

        let dst_catalog = Database::resolve_catalog_path(&dst_lib, false);
        let dst_db = Database::open(&dst_catalog).unwrap();
        dst_db.index_folder(&dst_lib).unwrap();
        assert_eq!(dst_db.get_all_photos().unwrap().len(), 1);

        // Source folder has the TRUE ORIGINAL master RAW: IMG_8888.CR2
        let src_photo = src_dir.join("IMG_8888.CR2");
        fs::write(&src_photo, b"True Camera RAW original negative").unwrap();

        let src_catalog = Database::resolve_catalog_path(&src_dir, true);
        let src_db = Database::open(&src_catalog).unwrap();
        src_db.index_folder(&src_dir).unwrap();

        let options = ImportOptions {
            move_files: false,
            consolidate_sidecars: true,
            deduplicate_raw_over_jpeg: true,
            skip_duplicates: true,
            verify_checksum: true,
            subfolder_name: Some("Masters Ingest".to_string()),
            convert_to_dng: false,
            consolidate_duplicates: false,
        };

        let report = src_db.import_to_library(
            &[src_dir.to_string_lossy().to_string()],
            &dst_lib,
            &options,
            None,
        ).unwrap();

        assert_eq!(report.total_found, 1);
        assert_eq!(report.imported_count, 1, "Original RAW master must be imported over derivative");
        assert_eq!(report.skipped_duplicates, 0);

        let ingest_folder = dst_lib.join("Masters Ingest");
        assert!(ingest_folder.join("IMG_8888.CR2").exists(), "Original RAW must exist in destination");

        let _ = fs::remove_dir_all(&src_dir);
        let _ = fs::remove_dir_all(&dst_lib);
    }

    #[test]
    fn test_find_duplicate_clusters_and_delete_photos() {
        let temp_dir = std::env::temp_dir().join("firstproof_test_duplicate_clusters");
        let _ = fs::remove_dir_all(&temp_dir);
        let _ = fs::create_dir_all(&temp_dir);

        // Group 1: 1 original RAW + 2 duplicate clones
        fs::write(temp_dir.join("IMG_0100.CR2"), b"Canon RAW Original").unwrap();
        fs::write(temp_dir.join("IMG_0100-1.dng"), b"Lightroom DNG Clone").unwrap();
        fs::write(temp_dir.join("IMG_0100_edited.jpg"), b"Edited JPEG Clone").unwrap();

        // Group 2: 1 clean phone JPEG + 1 edit
        fs::write(temp_dir.join("IMG_0200.jpg"), b"Phone JPEG Master").unwrap();
        fs::write(temp_dir.join("IMG_0200_edited.jpg"), b"Phone JPEG Edit").unwrap();

        // Group 3: Standalone photo (no duplicates)
        fs::write(temp_dir.join("IMG_0300.CR2"), b"Unique RAW").unwrap();

        let db = Database::open_in_memory().unwrap();
        db.index_folder(&temp_dir).unwrap();

        let all_records = db.get_all_photos().unwrap();
        assert_eq!(all_records.len(), 6);

        let clusters = Database::find_duplicate_clusters_in_memory(all_records.clone());
        assert_eq!(clusters.len(), 2, "Only captures with duplicates must be clustered");

        // Verify cluster 1: IMG_0100
        let cluster1 = clusters.iter().find(|c| c.original.file_name == "IMG_0100.CR2").expect("IMG_0100 cluster");
        assert_eq!(cluster1.duplicates.len(), 2);
        let dup_names1: Vec<&str> = cluster1.duplicates.iter().map(|d| d.file_name.as_str()).collect();
        assert!(dup_names1.contains(&"IMG_0100-1.dng"));
        assert!(dup_names1.contains(&"IMG_0100_edited.jpg"));

        // Verify cluster 2: IMG_0200
        let cluster2 = clusters.iter().find(|c| c.original.file_name == "IMG_0200.jpg").expect("IMG_0200 cluster");
        assert_eq!(cluster2.duplicates.len(), 1);
        assert_eq!(cluster2.duplicates[0].file_name, "IMG_0200_edited.jpg");

        // Test delete_photos in database
        let paths_to_delete = vec![
            temp_dir.join("IMG_0100-1.dng").to_string_lossy().to_string(),
            temp_dir.join("IMG_0100_edited.jpg").to_string_lossy().to_string(),
            temp_dir.join("IMG_0200_edited.jpg").to_string_lossy().to_string(),
        ];
        let deleted_count = db.delete_photos(&paths_to_delete).unwrap();
        assert_eq!(deleted_count, 3);

        let remaining = db.get_all_photos().unwrap();
        assert_eq!(remaining.len(), 3, "Only original masters must remain in DB");
        let remaining_names: Vec<&str> = remaining.iter().map(|r| r.file_name.as_str()).collect();
        assert!(remaining_names.contains(&"IMG_0100.CR2"));
        assert!(remaining_names.contains(&"IMG_0200.jpg"));
        assert!(remaining_names.contains(&"IMG_0300.CR2"));

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_get_camera_counts_raw_only_and_dedup() {
        let db = Database::open_in_memory().unwrap();
        let conn = db.conn.lock().unwrap();
        let insert = "INSERT INTO photos (file_path, file_name, file_size, modified_time, camera_make, camera_model, created_at, updated_at)
                      VALUES (?1, ?2, 1000, 1700000000, ?3, ?4, 1700000000, 1700000000)";
        conn.execute(insert, params!["/a/IMG_0001.CR2", "IMG_0001.CR2", Some("Canon"), Some("Canon EOS 5D Mark IV")]).unwrap();
        conn.execute(insert, params!["/a/IMG_0002.JPG", "IMG_0002.JPG", Some("Canon"), Some("Canon EOS 5D Mark IV")]).unwrap();
        conn.execute(insert, params!["/a/DSC_0001.ARW", "DSC_0001.ARW", Some("Sony"), Some("ILCE-7M4")]).unwrap();
        conn.execute(insert, params!["/a/DSC_0002.ARW", "DSC_0002.ARW", Some("Sony"), Some("ILCE-7M4")]).unwrap();
        conn.execute(insert, params!["/a/PXL_0001.JPG", "PXL_0001.JPG", Some("Google"), Some("Pixel 8 Pro")]).unwrap();
        conn.execute(insert, params!["/a/UNKNOWN.DNG", "UNKNOWN.DNG", Option::<String>::None, Option::<String>::None]).unwrap();
        drop(conn);

        let all_counts = db.get_camera_counts(false).unwrap();
        assert_eq!(
            all_counts,
            vec![
                firstproof_engine::CameraCountRecord {
                    camera_name: "Canon EOS 5D Mark IV".to_string(),
                    count: 2,
                },
                firstproof_engine::CameraCountRecord {
                    camera_name: "Sony ILCE-7M4".to_string(),
                    count: 2,
                },
                firstproof_engine::CameraCountRecord {
                    camera_name: "Google Pixel 8 Pro".to_string(),
                    count: 1,
                },
            ]
        );

        let raw_counts = db.get_camera_counts(true).unwrap();
        assert_eq!(
            raw_counts,
            vec![
                firstproof_engine::CameraCountRecord {
                    camera_name: "Sony ILCE-7M4".to_string(),
                    count: 2,
                },
                firstproof_engine::CameraCountRecord {
                    camera_name: "Canon EOS 5D Mark IV".to_string(),
                    count: 1,
                },
            ]
        );
    }

    #[test]
    fn test_index_folder_metadata_version_backfill_and_xmp_mtime() {
        let temp_dir = std::env::temp_dir().join("firstproof_test_metadata_version_backfill");
        let _ = fs::remove_dir_all(&temp_dir);
        let _ = fs::create_dir_all(&temp_dir);

        let img_path = temp_dir.join("IMG_5001.CR2");
        let xmp_path = temp_dir.join("IMG_5001.CR2.xmp");
        fs::write(&img_path, b"Mock RAW").unwrap();

        let mut xmp_data = xmp::XmpData::default();
        xmp_data.rating = Some(3);
        xmp_data.edits.exposure = 0.75;
        xmp::write_xmp_file(&xmp_path, &xmp_data).unwrap();

        let db = Database::open_in_memory().unwrap();
        let initial_events = std::sync::Mutex::new(Vec::<(u32, u32, String)>::new());
        db.index_folder_with_progress(
            &temp_dir,
            Some(&|completed, total, phase| {
                initial_events.lock().unwrap().push((completed, total, phase.to_string()));
            }),
        )
        .unwrap();

        assert_eq!(db.get_stale_photo_count().unwrap(), 0);
        {
            let conn = db.conn.lock().unwrap();
            let (has_edits, ver): (i32, i32) = conn
                .query_row(
                    "SELECT has_edits, metadata_version FROM photos WHERE file_name = 'IMG_5001.CR2'",
                    [],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .unwrap();
            assert_eq!(has_edits, 1);
            assert_eq!(ver, CURRENT_METADATA_VERSION);
        }

        // Simulate an older catalog row needing metadata backfill
        {
            let conn = db.conn.lock().unwrap();
            conn.execute(
                "UPDATE photos SET metadata_version = 1, has_edits = 0 WHERE file_name = 'IMG_5001.CR2'",
                [],
            )
            .unwrap();
        }
        assert_eq!(db.get_stale_photo_count().unwrap(), 1);

        let backfill_events = std::sync::Mutex::new(Vec::<(u32, u32, String)>::new());
        db.index_folder_with_progress(
            &temp_dir,
            Some(&|completed, total, phase| {
                backfill_events.lock().unwrap().push((completed, total, phase.to_string()));
            }),
        )
        .unwrap();

        assert_eq!(db.get_stale_photo_count().unwrap(), 0);
        let events = backfill_events.into_inner().unwrap();
        assert!(events.iter().any(|(c, t, phase)| *c == 1 && *t == 1 && phase == "Updating metadata"));

        // Mutate the XMP sidecar without modifying the RAW image file
        let mut updated_xmp = xmp::XmpData::default();
        updated_xmp.rating = Some(5);
        updated_xmp.status = "Pick".to_string();
        updated_xmp.edits.exposure = 0.0;
        xmp::write_xmp_file(&xmp_path, &updated_xmp).unwrap();
        let future_time = SystemTime::now() + std::time::Duration::from_secs(10);
        fs::File::options()
            .write(true)
            .open(&xmp_path)
            .unwrap()
            .set_modified(future_time)
            .unwrap();

        db.index_folder(&temp_dir).unwrap();
        let refreshed = db.get_photo(&img_path.to_string_lossy()).unwrap().unwrap();
        assert_eq!(refreshed.rating, Some(5));
        assert_eq!(refreshed.status, "Pick");
        {
            let conn = db.conn.lock().unwrap();
            let has_edits: i32 = conn
                .query_row(
                    "SELECT has_edits FROM photos WHERE file_name = 'IMG_5001.CR2'",
                    [],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(has_edits, 0);
        }

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_manual_albums_crud_sequence_reset_and_xmp_reconstruction() {
        let temp_dir = std::env::temp_dir().join("firstproof_test_manual_albums_reconstruction");
        let _ = fs::remove_dir_all(&temp_dir);
        let _ = fs::create_dir_all(&temp_dir);

        let p1 = temp_dir.join("IMG_0001.JPG");
        let p2 = temp_dir.join("IMG_0002.JPG");
        let p3 = temp_dir.join("IMG_0003.JPG");
        fs::write(&p1, b"jpg1").unwrap();
        fs::write(&p2, b"jpg2").unwrap();
        fs::write(&p3, b"jpg3").unwrap();

        let catalog_db = Database::resolve_catalog_path(&temp_dir, false);
        let db = Database::open(&catalog_db).unwrap();
        db.index_folder(&temp_dir).unwrap();

        // Seed deterministic capture timestamps and ratings for reset_album_sequence tests
        {
            let conn = db.conn.lock().unwrap();
            conn.execute(
                "UPDATE photos SET taken_time = 300, rating = 3 WHERE file_name = 'IMG_0001.JPG'",
                [],
            ).unwrap();
            conn.execute(
                "UPDATE photos SET taken_time = 100, rating = 5 WHERE file_name = 'IMG_0002.JPG'",
                [],
            ).unwrap();
            conn.execute(
                "UPDATE photos SET taken_time = 200, rating = 4 WHERE file_name = 'IMG_0003.JPG'",
                [],
            ).unwrap();
        }

        let s1 = p1.to_string_lossy().to_string();
        let s2 = p2.to_string_lossy().to_string();
        let s3 = p3.to_string_lossy().to_string();

        let album = db
            .create_album("Kyoto Print Sequence", Some("Plates for spring monograph"))
            .unwrap();
        assert_eq!(album.name, "Kyoto Print Sequence");
        assert_eq!(
            album.description.as_deref(),
            Some("Plates for spring monograph")
        );

        let added = db
            .add_photos_to_album(album.id, &[s1.clone(), s2.clone(), s3.clone()])
            .unwrap();
        assert_eq!(added, 3);
        assert_eq!(
            db.get_album_photo_paths(album.id).unwrap(),
            vec![s1.clone(), s2.clone(), s3.clone()]
        );

        // Custom reorder: [s3, s1, s2]
        db.reorder_album_photos(album.id, &[s3.clone(), s1.clone(), s2.clone()])
            .unwrap();
        assert_eq!(
            db.get_album_photo_paths(album.id).unwrap(),
            vec![s3.clone(), s1.clone(), s2.clone()]
        );

        // Verify XMP sidecars received pm:collections with updated positions
        let xmp3 = xmp::read_xmp_file(&p3).unwrap();
        assert_eq!(
            xmp3.collections,
            vec![CollectionMembership {
                album_name: "Kyoto Print Sequence".to_string(),
                position: 0,
            }]
        );

        // Reset sequence chronologically (DateOldest -> 100, 200, 300 => s2, s3, s1)
        let reset_photos = db
            .reset_album_sequence(album.id, CatalogSortOrder::DateOldest)
            .unwrap();
        let reset_paths: Vec<String> = reset_photos.into_iter().map(|p| p.file_path).collect();
        assert_eq!(reset_paths, vec![s2.clone(), s3.clone(), s1.clone()]);
        assert_eq!(db.get_album_photo_paths(album.id).unwrap(), reset_paths);

        // Update album name & description -> rewrites XMP pm:collections and collections.json
        let updated = db
            .update_album(album.id, "Kyoto Autumn", Some("Updated essay notes"))
            .unwrap();
        assert_eq!(updated.name, "Kyoto Autumn");
        assert_eq!(updated.description.as_deref(), Some("Updated essay notes"));
        assert_eq!(updated.photo_count, 3);

        // Remove middle photo s3 -> remaining positions compact to [s2:0, s1:1]
        let removed = db
            .remove_photos_from_album(album.id, std::slice::from_ref(&s3))
            .unwrap();
        assert_eq!(removed, 1);
        assert_eq!(
            db.get_album_photo_paths(album.id).unwrap(),
            vec![s2.clone(), s1.clone()]
        );
        assert!(xmp::read_xmp_file(&p3).unwrap().collections.is_empty());

        // Wipe catalog.db completely and re-index from disk (.xmp + collections.json)
        drop(db);
        let _ = fs::remove_file(&catalog_db);
        let _ = fs::remove_file(format!("{}-wal", catalog_db.display()));
        let _ = fs::remove_file(format!("{}-shm", catalog_db.display()));

        let rebuilt = Database::open(&catalog_db).unwrap();
        rebuilt.index_folder(&temp_dir).unwrap();
        let rebuilt_albums = rebuilt.list_albums().unwrap();
        assert_eq!(rebuilt_albums.len(), 1);
        assert_eq!(rebuilt_albums[0].name, "Kyoto Autumn");
        assert_eq!(
            rebuilt_albums[0].description.as_deref(),
            Some("Updated essay notes")
        );
        assert_eq!(rebuilt_albums[0].photo_count, 2);
        assert_eq!(
            rebuilt.get_album_photo_paths(rebuilt_albums[0].id).unwrap(),
            vec![s2, s1]
        );

        // Delete album and verify XMP pm:collections is cleaned
        rebuilt.delete_album(rebuilt_albums[0].id).unwrap();
        assert!(rebuilt.list_albums().unwrap().is_empty());
        assert!(xmp::read_xmp_file(&p1).unwrap().collections.is_empty());
        assert!(xmp::read_xmp_file(&p2).unwrap().collections.is_empty());

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_smart_albums_sql_in_memory_parity_and_manifest_recovery() {
        let temp_dir =
            std::env::temp_dir().join(format!("firstproof_smart_album_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&temp_dir);
        fs::create_dir_all(&temp_dir).unwrap();

        let p1 = temp_dir.join("DSC_0001.ARW");
        let p2 = temp_dir.join("IMG_0002.JPG");
        let p3 = temp_dir.join("DSC_0003.DNG");
        let p4 = temp_dir.join("IMG_0004.RAF");
        for p in [&p1, &p2, &p3, &p4] {
            let mut f = File::create(p).unwrap();
            f.write_all(b"dummy").unwrap();
        }

        let catalog_db = Database::resolve_catalog_path(&temp_dir, false);
        let db = Database::open(&catalog_db).unwrap();
        db.index_folder(&temp_dir).unwrap();

        let s1 = p1.to_string_lossy().to_string();
        let s2 = p2.to_string_lossy().to_string();
        let s3 = p3.to_string_lossy().to_string();
        let s4 = p4.to_string_lossy().to_string();

        // Populate rich fixture metadata across RAW/JPEG, ratings, flags, lenses, keywords, edits
        {
            let conn = db.conn.lock().unwrap();
            conn.execute(
                "UPDATE photos SET camera_make='Sony', camera_model='ILCE-7M4', lens_model='FE 35mm F1.4 GM', focal_length=35.0, taken_time=1750000000, keywords='travel, kyoto, 100%_raw', rating=5, status='Pick', has_edits=1 WHERE file_path=?1",
                params![s1],
            ).unwrap();
            conn.execute(
                "UPDATE photos SET camera_make='Canon', camera_model='Canon EOS R5', lens_model='RF50mm F1.2 L USM', focal_length=50.0, taken_time=1760000000, keywords='portrait, kyoto_night', rating=4, status='None', has_edits=0 WHERE file_path=?1",
                params![s2],
            ).unwrap();
            conn.execute(
                "UPDATE photos SET camera_make='Leica', camera_model='Q2', lens_model='Summilux 28 f/1.7', focal_length=28.0, taken_time=1770000000, keywords='street', rating=NULL, status='Reject', has_edits=1 WHERE file_path=?1",
                params![s3],
            ).unwrap();
            conn.execute(
                "UPDATE photos SET camera_make='FUJIFILM', camera_model='X100V', lens_model='Fujinon 23mm f/2', focal_length=23.0, taken_time=1780000000, keywords=''' ; DROP TABLE photos;--', rating=3, status='Pick', has_edits=0 WHERE file_path=?1",
                params![s4],
            ).unwrap();
        }

        let album = db.create_album("Print Selection", None).unwrap();
        db.add_photos_to_album(album.id, &[s1.clone(), s3.clone()])
            .unwrap();

        let album_map: HashMap<String, Vec<String>> = [
            (s1.clone(), vec!["Print Selection".to_string()]),
            (s2.clone(), vec![]),
            (s3.clone(), vec!["Print Selection".to_string()]),
            (s4.clone(), vec![]),
        ]
        .into_iter()
        .collect();

        let all_photos = db.get_all_photos().unwrap();
        let edited_flags: HashMap<String, bool> = [
            (s1.clone(), true),
            (s2.clone(), false),
            (s3.clone(), true),
            (s4.clone(), false),
        ]
        .into_iter()
        .collect();

        let assert_sql_matches_memory = |query: &SmartAlbumQuery, raw_only: bool| {
            let sql_paths: Vec<String> = db
                .query_smart_album(query, raw_only, CatalogSortOrder::FileName)
                .unwrap()
                .into_iter()
                .map(|p| p.file_path)
                .collect();
            let count = db.count_smart_album_matches(query, raw_only).unwrap();
            assert_eq!(count as usize, sql_paths.len());

            let mut mem_paths: Vec<String> = all_photos
                .iter()
                .filter(|p| {
                    if raw_only && !firstproof_engine::is_raw_file_path(&p.file_path) {
                        return false;
                    }
                    let albums = album_map.get(&p.file_path).map(Vec::as_slice).unwrap_or(&[]);
                    let view = firstproof_engine::SmartAlbumPhotoView {
                        file_path: &p.file_path,
                        camera_make: p.camera_make.as_deref(),
                        camera_model: p.camera_model.as_deref(),
                        lens_model: p.lens_model.as_deref(),
                        focal_length: p.focal_length,
                        taken_time: p.taken_time,
                        keywords: p.keywords.as_deref(),
                        rating: p.rating,
                        status: &p.status,
                        has_edits: *edited_flags.get(&p.file_path).unwrap_or(&false),
                        album_names: albums,
                    };
                    firstproof_engine::evaluate_smart_album_query(query, &view)
                })
                .map(|p| p.file_path.clone())
                .collect();
            mem_paths.sort();
            assert_eq!(sql_paths, mem_paths, "Parity mismatch for query {:?}", query);
            sql_paths
        };

        // 1. Compound AND across Rating, Status, Camera, Lens, FocalLength, Date, Edits, Raw, Keyword::Equals, InAlbum
        let compound = SmartAlbumQuery {
            match_mode: MatchMode::All,
            rules: vec![
                PredicateRule::Rating { op: NumericOp::Gte, value: 4 },
                PredicateRule::Status { op: EqualityOp::Is, value: "pick".to_string() },
                PredicateRule::Camera { op: StringMatchOp::Contains, value: "Sony".to_string() },
                PredicateRule::Lens { op: StringMatchOp::Equals, value: "FE 35mm F1.4 GM".to_string() },
                PredicateRule::FocalLength { min_mm: Some(28.0), max_mm: Some(40.0) },
                PredicateRule::CaptureDate { start_unix: Some(1740000000), end_unix: Some(1760000000) },
                PredicateRule::HasEdits { value: true },
                PredicateRule::RawOnly { value: true },
                PredicateRule::Keyword { op: StringMatchOp::Equals, value: "kyoto".to_string() },
                PredicateRule::InAlbum { album_name: "print selection".to_string(), negate: false },
            ],
        };
        assert_eq!(assert_sql_matches_memory(&compound, false), vec![s1.clone()]);

        // 2. Literal SQL LIKE wildcards & SQL-injection payloads
        let wildcard_query = SmartAlbumQuery {
            match_mode: MatchMode::All,
            rules: vec![PredicateRule::Keyword {
                op: StringMatchOp::Contains,
                value: "100%_raw".to_string(),
            }],
        };
        assert_eq!(assert_sql_matches_memory(&wildcard_query, false), vec![s1.clone()]);

        let injection_query = SmartAlbumQuery {
            match_mode: MatchMode::All,
            rules: vec![PredicateRule::Keyword {
                op: StringMatchOp::Equals,
                value: "' ; DROP TABLE photos;--".to_string(),
            }],
        };
        assert_eq!(assert_sql_matches_memory(&injection_query, false), vec![s4.clone()]);

        // 3. OR composition + Unrated + Not in Album + raw_only=true toggle
        let or_query = SmartAlbumQuery {
            match_mode: MatchMode::Any,
            rules: vec![
                PredicateRule::Rating { op: NumericOp::Unrated, value: 0 },
                PredicateRule::InAlbum { album_name: "Print Selection".to_string(), negate: true },
            ],
        };
        assert_eq!(
            assert_sql_matches_memory(&or_query, false),
            vec![s3.clone(), s2.clone(), s4.clone()]
        );
        assert_eq!(
            assert_sql_matches_memory(&or_query, true),
            vec![s3.clone(), s4.clone()]
        );

        // 4. Persist Smart Album, test distinct lenses helper, rename referenced manual album -> rule auto-updates
        let saved = db.save_smart_album(None, "Edited Print Picks", &compound).unwrap();
        assert_eq!(saved.match_count, 1);
        assert_eq!(db.get_distinct_lenses().unwrap().len(), 4);

        db.update_album(album.id, "Exhibition Run", None).unwrap();
        let reloaded_smart = db.list_smart_albums().unwrap();
        assert_eq!(reloaded_smart.len(), 1);
        assert!(matches!(
            reloaded_smart[0].query.rules.last(),
            Some(PredicateRule::InAlbum { album_name, negate: false }) if album_name == "Exhibition Run"
        ));

        // 5. Wipe catalog.db & re-index -> Smart Album + InAlbum match recovers via collections.json + XMP
        drop(db);
        let _ = fs::remove_file(&catalog_db);
        let _ = fs::remove_file(format!("{}-wal", catalog_db.display()));
        let _ = fs::remove_file(format!("{}-shm", catalog_db.display()));

        let rebuilt = Database::open(&catalog_db).unwrap();
        rebuilt.index_folder(&temp_dir).unwrap();
        let recovered = rebuilt.list_smart_albums().unwrap();
        assert_eq!(recovered.len(), 1);
        assert_eq!(recovered[0].name, "Edited Print Picks");

        // Deleting Smart Album removes it from SQLite & manifest
        rebuilt.delete_smart_album(recovered[0].id).unwrap();
        assert!(rebuilt.list_smart_albums().unwrap().is_empty());

        let _ = fs::remove_dir_all(&temp_dir);
    }
