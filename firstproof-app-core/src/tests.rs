use crate::*;
use firstproof_engine::catalog::{
    CatalogSortOrder, CollectionMembership, MatchMode, NumericOp, PredicateRule, SmartAlbumQuery,
};
use firstproof_engine::{AdjustmentId, CropAspectRatioPreset, EditDelta, EditSettings};

#[test]
fn test_storage_paths_macos_linux_windows_and_portable() {
    let mac = resolve_storage_paths(
        TargetOs::MacOs,
        &StorageEnv {
            home: Some("/Users/remco".into()),
            ..Default::default()
        },
    );
    assert_eq!(
        mac.config_dir,
        "/Users/remco/Library/Application Support/FirstProof"
    );
    assert_eq!(mac.data_dir, mac.config_dir);
    assert_eq!(
        mac.cache_dir,
        "/Users/remco/Library/Caches/photo.firstproof.app"
    );

    let linux_default = resolve_storage_paths(
        TargetOs::Linux,
        &StorageEnv {
            home: Some("/home/remco".into()),
            ..Default::default()
        },
    );
    assert_eq!(linux_default.config_dir, "/home/remco/.config/firstproof");
    assert_eq!(
        linux_default.data_dir,
        "/home/remco/.local/share/firstproof"
    );
    assert_eq!(linux_default.cache_dir, "/home/remco/.cache/firstproof");

    let linux_custom = resolve_storage_paths(
        TargetOs::Linux,
        &StorageEnv {
            home: Some("/home/remco".into()),
            xdg_config_home: Some("/var/xdg/cfg/".into()),
            xdg_data_home: Some("/var/xdg/data".into()),
            xdg_cache_home: Some("/tmp/cache".into()),
            ..Default::default()
        },
    );
    assert_eq!(linux_custom.config_dir, "/var/xdg/cfg/firstproof");
    assert_eq!(linux_custom.data_dir, "/var/xdg/data/firstproof");
    assert_eq!(linux_custom.cache_dir, "/tmp/cache/firstproof");

    let win = resolve_storage_paths(
        TargetOs::Windows,
        &StorageEnv {
            appdata: Some(r"C:\Users\remco\AppData\Roaming".into()),
            local_appdata: Some(r"C:\Users\remco\AppData\Local".into()),
            ..Default::default()
        },
    );
    assert_eq!(win.config_dir, r"C:\Users\remco\AppData\Roaming\FirstProof");
    assert_eq!(win.data_dir, r"C:\Users\remco\AppData\Local\FirstProof");
    assert_eq!(
        win.cache_dir,
        r"C:\Users\remco\AppData\Local\FirstProof\Cache"
    );

    assert_eq!(
        portable_catalog_path("/media/remco/SDCARD/", TargetOs::Linux),
        "/media/remco/SDCARD/.firstproof/catalog.db"
    );
    assert_eq!(
        portable_catalog_path(r"E:\", TargetOs::Windows),
        r"E:\.firstproof\catalog.db"
    );
}

#[test]
fn test_darkroom_session_scrub_coalescing_cancel_undo_and_uniforms() {
    let mut session = DarkroomSession::new();
    let mut initial = EditSettings::default();
    initial.temperature = 6200.0;
    initial.tint = 8.0;
    session.load_photo("/shoot/001.RAF".into(), initial, 6200.0, 8.0);
    assert!(!session.has_modifications());

    // 1. Scrub coalescing collapses multiple updates into a single undo step
    session.begin_scrub(AdjustmentId::Exposure);
    let r1 = session.update_scrub_norm(AdjustmentId::Exposure, 0.75);
    assert!((r1.value - 1.5).abs() < 1e-6);
    assert_eq!(r1.formatted, "+1.50 EV");
    let _r2 = session.update_scrub_norm(AdjustmentId::Exposure, 0.80);
    assert!(!session.can_undo());

    let effects = session.commit_scrub();
    assert_eq!(effects.len(), 2);
    assert!(session.can_undo());
    assert!(session.xmp_dirty);
    assert!(session.thumbnail_dirty);
    assert!(session.has_modifications());

    // 2. No-op scrub produces zero effects and zero undo history
    session.mark_xmp_saved();
    session.mark_thumbnail_captured();
    session.begin_scrub(AdjustmentId::Contrast);
    let effects_noop = session.commit_scrub();
    assert!(effects_noop.is_empty());
    assert!(!session.xmp_dirty);

    // 3. Escape cancels scrub without mutating edits or pushing history;
    //    switching sliders mid-scrub commits the prior adjustment separately.
    let before_cancel = session.edits.exposure;
    session.begin_scrub(AdjustmentId::Exposure);
    session.update_scrub_norm(AdjustmentId::Exposure, 0.1);
    session.cancel_scrub();
    assert_eq!(session.edits.exposure, before_cancel);

    session.begin_scrub(AdjustmentId::Contrast);
    session.update_scrub_norm(AdjustmentId::Contrast, 0.75);
    let _ = session.update_scrub_norm(AdjustmentId::Vibrance, 0.65);
    assert_eq!(session.edits.contrast, 50.0);
    assert_eq!(session.edits.vibrance, 30.0);
    assert!(!session.commit_scrub().is_empty());
    assert!(session.undo().is_some()); // undoes Vibrance only
    assert_eq!(session.edits.vibrance, 0.0);
    assert_eq!(session.edits.contrast, 50.0);
    assert!(session.undo().is_some()); // undoes Contrast
    assert_eq!(session.edits.contrast, 0.0);

    // 4. Undo / redo & '\' original toggle
    let undo_effects = session.undo().expect("undo available");
    assert_eq!(undo_effects.len(), 2);
    assert_eq!(session.edits.exposure, 0.0);
    assert!(session.can_redo());

    session.redo().expect("redo available");
    assert!((session.slider_value(AdjustmentId::Exposure) - 1.8).abs() < 0.05);

    // 4b. History inspection and time-travel jumping
    session.set_scalar_clamped(AdjustmentId::Contrast, 25.0);
    session.set_scalar_clamped(AdjustmentId::Saturation, -15.0);
    assert_eq!(
        session.undo_labels(),
        vec!["Exposure +1.80 EV", "Contrast 25", "Saturation -15"]
    );
    assert!(session.redo_labels().is_empty());

    assert!(session.jump_to_history_index(1).is_some());
    assert_eq!(session.edits.contrast, 0.0);
    assert_eq!(session.edits.saturation, 0.0);
    assert_eq!(session.undo_labels(), vec!["Exposure +1.80 EV"]);
    assert_eq!(
        session.redo_labels(),
        vec!["Contrast 25", "Saturation -15"]
    );

    assert!(session.jump_to_history_index(0).is_some());
    assert_eq!(session.edits.exposure, 0.0);
    assert_eq!(
        session.redo_labels(),
        vec!["Exposure +1.80 EV", "Contrast 25", "Saturation -15"]
    );

    assert!(session.jump_to_history_index(3).is_some());
    assert_eq!(session.edits.contrast, 25.0);
    assert_eq!(session.edits.saturation, -15.0);
    assert!(session.jump_to_history_index(3).is_none());

    assert!(session.toggle_original());
    let uniforms_orig = session.pack_uniforms(1.5, true, false, false, None, 0.0);
    assert_eq!(uniforms_orig.is_original, 1.0);
    assert!(!session.toggle_original());

    // 5. Reset temperature returns to as-shot 6200K; copy/paste preserves geometry when requested
    session.set_scalar_clamped(AdjustmentId::Temperature, 3200.0);
    session.reset_slider(AdjustmentId::Temperature);
    assert_eq!(session.edits.temperature, 6200.0);

    session.copy_recipe();
    session.load_photo("/shoot/002.RAF".into(), EditSettings::default(), 5500.0, 0.0);
    let mut delta = EditDelta::default();
    delta.crop_left = Some(0.2);
    session.apply_delta("Crop", &delta);
    session.paste_recipe(false).expect("recipe present");
    assert_eq!(session.edits.crop_left, 0.2);
    assert!(session.edits.exposure > 1.0);
}

#[test]
fn test_viewport_controller_geometry_hit_testing_and_crop_drag() {
    let mut vp = ViewportController::new();
    vp.tool = ViewportTool::Crop;

    // 90 deg rotation swaps effective aspect (3000x2000 -> 2000x3000 inside 1200x800 canvas)
    let rot_rect = ViewportController::compute_image_rect(1200.0, 800.0, 3000.0, 2000.0, 90);
    assert!((rot_rect.width / rot_rect.height - (2.0 / 3.0)).abs() < 1e-4);

    // 100% zoom & anchored zoom/pan clamping
    vp.zoom_to_100(1200.0, 800.0, 3000.0, 2000.0, 0, 1.0);
    assert!(vp.camera.is_zoomed_100);
    assert!((vp.camera.zoom_scale - 2.5).abs() < 1e-4);
    vp.pan_by(10_000.0, -10_000.0, 1200.0, 800.0);
    assert!(vp.camera.pan_x <= 900.1);
    assert!(vp.camera.pan_y >= -600.1);
    vp.zoom_to_fit();

    let uv = vp
        .canvas_to_image_uv(
            CanvasPoint { x: 600.0, y: 400.0 },
            1200.0,
            800.0,
            3000.0,
            2000.0,
            0,
        )
        .expect("center hits image");
    assert!((uv.x - 0.5).abs() < 1e-6 && (uv.y - 0.5).abs() < 1e-6);

    // Stationary hit-testing across all zones
    let crop = CanvasRect {
        x: 200.0,
        y: 100.0,
        width: 400.0,
        height: 300.0,
    };
    assert_eq!(
        ViewportController::hit_test_crop(CanvasPoint { x: 205.0, y: 105.0 }, crop),
        CropHandle::TopLeft
    );
    assert_eq!(
        ViewportController::hit_test_crop(CanvasPoint { x: 598.0, y: 398.0 }, crop),
        CropHandle::BottomRight
    );
    assert_eq!(
        ViewportController::hit_test_crop(CanvasPoint { x: 400.0, y: 102.0 }, crop),
        CropHandle::Top
    );
    assert_eq!(
        ViewportController::hit_test_crop(CanvasPoint { x: 400.0, y: 250.0 }, crop),
        CropHandle::Inside
    );
    assert_eq!(
        ViewportController::hit_test_crop(CanvasPoint { x: 50.0, y: 50.0 }, crop),
        CropHandle::Rotate
    );

    // Aspect-locked corner drag & Escape cancel
    let mut edits = EditSettings::default();
    let handle = vp.begin_crop_drag(
        CanvasPoint { x: 0.0, y: 0.0 },
        1200.0,
        800.0,
        3000.0,
        2000.0,
        &edits,
        CropAspectRatioPreset::Square,
        false,
    );
    assert_eq!(handle, CropHandle::TopLeft);
    let overlay = vp.update_crop_drag(
        CanvasPoint { x: 300.0, y: 200.0 },
        1200.0,
        800.0,
        3000.0,
        2000.0,
        &mut edits,
    );
    assert!((overlay.crop_rect.width - overlay.crop_rect.height).abs() < 2.0);
    vp.cancel_crop_drag(&mut edits);
    assert_eq!(edits.crop_left, 0.0);
    assert_eq!(edits.crop_top, 0.0);

    // Outside-crop drag initiates straighten rotation
    let rot_handle = vp.begin_crop_drag(
        CanvasPoint { x: 20.0, y: 20.0 },
        1200.0,
        800.0,
        3000.0,
        2000.0,
        &EditSettings {
            crop_left: 0.2,
            crop_top: 0.2,
            crop_right: 0.8,
            crop_bottom: 0.8,
            ..Default::default()
        },
        CropAspectRatioPreset::Freeform,
        false,
    );
    assert_eq!(rot_handle, CropHandle::Rotate);
    let mut rot_edits = EditSettings {
        crop_left: 0.2,
        crop_top: 0.2,
        crop_right: 0.8,
        crop_bottom: 0.8,
        ..Default::default()
    };
    let rot_overlay = vp.update_crop_drag(
        CanvasPoint { x: 20.0, y: 120.0 },
        1200.0,
        800.0,
        3000.0,
        2000.0,
        &mut rot_edits,
    );
    assert!(rot_overlay.is_rotating);
    assert!(vp.end_crop_drag(&rot_edits));

    // Portrait orientation flip ('X')
    let mut x_edits = EditSettings::default();
    vp.toggle_aspect_orientation(&mut x_edits, 1.5, CropAspectRatioPreset::ThreeTwo, false);
    let w_px = (x_edits.crop_right - x_edits.crop_left) * 1.5;
    let h_px = x_edits.crop_bottom - x_edits.crop_top;
    assert!((w_px / h_px - (2.0 / 3.0)).abs() < 1e-4);
}

#[test]
fn test_library_session_grid_selection_culling_prefetch_and_sequencing() {
    let mut p1 = LibraryPhotoItem::from_path("/photos/IMG_0001.RAF");
    p1.camera_make = Some("FUJIFILM".into());
    p1.camera_model = Some("X-T5".into());
    p1.taken_time = Some(100);
    p1.rating = 5;
    p1.status = "pick".into();
    p1.album_memberships.push(CollectionMembership {
        album_name: "Kyoto".into(),
        position: 1000,
    });

    let mut p1_jpg = LibraryPhotoItem::from_path("/photos/IMG_0001.JPG");
    p1_jpg.taken_time = Some(100);

    let mut p2 = LibraryPhotoItem::from_path("/photos/IMG_0002.RAF");
    p2.camera_make = Some("FUJIFILM".into());
    p2.camera_model = Some("X-T5".into());
    p2.taken_time = Some(200);
    p2.rating = 3;
    p2.album_memberships.push(CollectionMembership {
        album_name: "Kyoto".into(),
        position: 2000,
    });

    let mut p3 = LibraryPhotoItem::from_path("/photos/IMG_0003.ARW");
    p3.camera_make = Some("Sony".into());
    p3.camera_model = Some("A7C II".into());
    p3.taken_time = Some(300);
    p3.status = "reject".into();

    let mut lib = LibrarySession::new();
    let diff = lib.set_photos(vec![p1, p1_jpg, p2, p3]);
    assert_eq!(diff.visible_count, 3); // IMG_0001.JPG hidden as derivative of IMG_0001.RAF
    assert_eq!(lib.sidebar_counts().raw_count, 3);
    assert_eq!(lib.sidebar_counts().picks, 1);
    assert_eq!(lib.sidebar_counts().rejects, 1);
    assert_eq!(lib.sidebar_counts().rating_1_to_5[4], 1);
    assert_eq!(lib.sidebar_counts().cameras.len(), 2);

    // Default sort order is DateOldest (chronological left-to-right).
    assert_eq!(lib.sort_order(), CatalogSortOrder::DateOldest);
    assert_eq!(
        lib.visible_paths(),
        &[
            "/photos/IMG_0001.RAF",
            "/photos/IMG_0002.RAF",
            "/photos/IMG_0003.ARW"
        ]
    );

    lib.set_sort_order(CatalogSortOrder::DateNewest);
    // DateNewest order: 0003, 0002, 0001
    assert_eq!(
        lib.visible_paths(),
        &[
            "/photos/IMG_0003.ARW",
            "/photos/IMG_0002.RAF",
            "/photos/IMG_0001.RAF"
        ]
    );

    // Grid selection, range & column-aware arrow navigation
    assert!(lib.select_single("/photos/IMG_0003.ARW"));
    assert_eq!(
        lib.lookahead_prefetch_paths(1),
        vec!["/photos/IMG_0002.RAF".to_string()]
    );
    assert_eq!(
        lib.move_selection(GridDirection::Down, 2, true),
        Some("/photos/IMG_0001.RAF".to_string())
    );
    assert_eq!(lib.selected_paths().len(), 3);

    // Batch culling updates items in-place, sidebar counts, and emits persistence effects
    let outcome = lib.apply_batch_rating(4);
    assert_eq!(outcome.affected_paths.len(), 3);
    assert_eq!(outcome.dirty_indices, vec![0, 1, 2]);
    assert_eq!(lib.sidebar_counts().rating_1_to_5[3], 3);
    assert!(matches!(
        &outcome.effects[0],
        AppEffect::PersistBatchRating { rating: 4, .. }
    ));

    // Smart Album scope
    let smart = SmartAlbumQuery {
        match_mode: MatchMode::All,
        rules: vec![PredicateRule::Rating {
            op: NumericOp::Gte,
            value: 4,
        }],
    };
    let d_smart = lib.set_scope(LibraryScope::SmartAlbum {
        id: 1,
        name: "Selects".into(),
        query: smart,
    });
    assert_eq!(d_smart.visible_count, 3);

    // Manual Album switches automatically to CustomSequence and restores DateNewest on exit.
    lib.set_scope(LibraryScope::ManualAlbum {
        name: "Kyoto".into(),
    });
    assert_eq!(lib.sort_order(), CatalogSortOrder::CustomSequence);
    assert_eq!(
        lib.visible_paths(),
        &["/photos/IMG_0001.RAF", "/photos/IMG_0002.RAF"]
    );
    let (entries, seq_effect) =
        lib.reorder_manual_album_selection("Kyoto", &["/photos/IMG_0002.RAF".into()], 0);
    assert_eq!(entries[0].photo_id, "/photos/IMG_0002.RAF");
    assert_eq!(entries[0].position, 1000);
    assert_eq!(entries[1].position, 2000);
    assert!(matches!(seq_effect, AppEffect::PersistAlbumSequence { .. }));
    assert_eq!(
        lib.visible_paths(),
        &["/photos/IMG_0002.RAF", "/photos/IMG_0001.RAF"]
    );
    lib.set_scope(LibraryScope::AllPhotos);
    assert_eq!(lib.sort_order(), CatalogSortOrder::DateNewest);

    // Story 5.8 interleaved essay blocks
    let blocks = vec![
        SequenceBlock::Photo {
            path: "/photos/IMG_0001.RAF".into(),
        },
        SequenceBlock::TextParagraph {
            id: "p1".into(),
            body: "Morning light in Arashiyama.".into(),
        },
    ];
    let reordered_blocks = LibrarySession::reorder_sequence_blocks(&blocks, 1, 0);
    assert!(matches!(
        reordered_blocks[0],
        SequenceBlock::TextParagraph { .. }
    ));
}

#[test]
fn test_zoom_to_100_at_point_preserves_clicked_image_uv() {
    let mut vp = ViewportController::new();
    let anchor = CanvasPoint { x: 900.0, y: 200.0 };
    let uv_before = vp
        .canvas_to_image_uv(anchor, 1200.0, 800.0, 3000.0, 2000.0, 0)
        .expect("anchor hits image");

    vp.zoom_to_100_at_point(anchor, 1200.0, 800.0, 3000.0, 2000.0, 0, 1.0);
    assert!(vp.camera.is_zoomed_100);
    assert!((vp.camera.zoom_scale - 2.5).abs() < 1e-4);
    assert!((vp.camera.pan_x - (-450.0)).abs() < 1e-4);
    assert!((vp.camera.pan_y - 300.0).abs() < 1e-4);

    let uv_after = vp
        .canvas_to_image_uv(anchor, 1200.0, 800.0, 3000.0, 2000.0, 0)
        .expect("anchor still hits image after zoom");
    assert!((uv_after.x - uv_before.x).abs() < 1e-5);
    assert!((uv_after.y - uv_before.y).abs() < 1e-5);

    vp.zoom_to_fit();
    assert!((vp.camera.zoom_scale - 1.0).abs() < 1e-6);
    assert!((vp.camera.pan_x).abs() < 1e-6);
    assert!((vp.camera.pan_y).abs() < 1e-6);
}

#[test]
fn test_crop_session_presets_flip_reset_and_cancel() {
    let mut vp = ViewportController::new();
    let mut edits = EditSettings::default();
    edits.crop_angle = 2.5;

    vp.enter_crop_mode(&edits, 3000.0, 2000.0);
    assert_eq!(vp.tool, ViewportTool::Crop);
    assert!(!vp.crop_is_portrait);

    // Apply 1:1 square preset on 3:2 landscape image -> width UV = 2/3, height UV = 1.0
    vp.apply_crop_aspect_preset(&mut edits, 3000.0, 2000.0, CropAspectRatioPreset::Square);
    assert_eq!(vp.crop_aspect_preset, CropAspectRatioPreset::Square);
    let w_sq = edits.crop_right - edits.crop_left;
    let h_sq = edits.crop_bottom - edits.crop_top;
    assert!(((w_sq * 1.5) / h_sq - 1.0).abs() < 1e-4);

    // Apply 16:9 and flip landscape -> portrait
    vp.apply_crop_aspect_preset(&mut edits, 3000.0, 2000.0, CropAspectRatioPreset::SixteenNine);
    let w_land = edits.crop_right - edits.crop_left;
    let h_land = edits.crop_bottom - edits.crop_top;
    assert!(((w_land * 1.5) / h_land - (16.0 / 9.0)).abs() < 1e-3);

    vp.flip_crop_orientation(&mut edits, 3000.0, 2000.0);
    assert!(vp.crop_is_portrait);
    let w_port = edits.crop_right - edits.crop_left;
    let h_port = edits.crop_bottom - edits.crop_top;
    assert!(((w_port * 1.5) / h_port - (9.0 / 16.0)).abs() < 1e-3);
    assert!(edits.crop_left >= 0.0 && edits.crop_right <= 1.0);
    assert!(edits.crop_top >= 0.0 && edits.crop_bottom <= 1.0);

    // Reset crop clears rect and angle
    vp.reset_crop(&mut edits, 3000.0, 2000.0);
    assert_eq!(edits.crop_left, 0.0);
    assert_eq!(edits.crop_right, 1.0);
    assert_eq!(edits.crop_angle, 0.0);

    // Cancel restores pre-crop snapshot
    let restored = vp.cancel_crop_mode().expect("snapshot saved on enter");
    assert_eq!(vp.tool, ViewportTool::None);
    assert!((restored.crop_angle - 2.5).abs() < 1e-6);
}

#[test]
fn test_double_click_zoom_uses_200_percent_on_hidpi_and_100_percent_on_non_retina() {
    let mut vp = ViewportController::new();
    let anchor = CanvasPoint { x: 900.0, y: 200.0 };
    let uv_before = vp
        .canvas_to_image_uv(anchor, 1200.0, 800.0, 6000.0, 4000.0, 0)
        .expect("anchor hits image");

    // Non-Retina (backing_scale = 1.0): 6000 / 1200 = 5.0x (100% 1:1)
    vp.zoom_to_double_click_at_point(anchor, 1200.0, 800.0, 6000.0, 4000.0, 0, 1.0);
    assert!((vp.camera.zoom_scale - 5.0).abs() < 1e-4);
    let uv_1x = vp
        .canvas_to_image_uv(anchor, 1200.0, 800.0, 6000.0, 4000.0, 0)
        .expect("anchor hits after 1x zoom");
    assert!((uv_1x.x - uv_before.x).abs() < 1e-5);
    assert!((uv_1x.y - uv_before.y).abs() < 1e-5);

    // Retina / HiDPI (backing_scale = 2.0): base = 6000 / 2400 = 2.5x -> 200% = 5.0x
    vp.zoom_to_fit();
    vp.zoom_to_double_click_at_point(anchor, 1200.0, 800.0, 6000.0, 4000.0, 0, 2.0);
    assert!((vp.camera.zoom_scale - 5.0).abs() < 1e-4);
    let uv_2x = vp
        .canvas_to_image_uv(anchor, 1200.0, 800.0, 6000.0, 4000.0, 0)
        .expect("anchor hits after 2x zoom");
    assert!((uv_2x.x - uv_before.x).abs() < 1e-5);
    assert!((uv_2x.y - uv_before.y).abs() < 1e-5);
}
