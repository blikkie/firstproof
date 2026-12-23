use firstproof_app_core::{
    GridDirection, LibraryFilter, LibraryPhotoItem, LibraryScope, LibrarySession,
};
use firstproof_engine::catalog::{
    CatalogSortOrder, CollectionMembership, EqualityOp, MatchMode, PredicateRule, SmartAlbumQuery,
};

fn make_item(
    path: &str,
    make: Option<&str>,
    model: Option<&str>,
    is_raw: bool,
    rating: i32,
    status: &str,
    taken_time: Option<i64>,
) -> LibraryPhotoItem {
    let mut item = LibraryPhotoItem::from_path(path);
    item.camera_make = make.map(String::from);
    item.camera_model = model.map(String::from);
    item.is_raw = is_raw;
    item.rating = rating;
    item.status = status.to_string();
    item.taken_time = taken_time;
    item
}

// --- SelectionNavigationTests.swift parity ---

#[test]
fn empty_catalog_navigation_does_not_panic_or_select() {
    let mut lib = LibrarySession::new();
    assert_eq!(lib.move_selection(GridDirection::Right, 4, false), None);
    assert_eq!(lib.move_selection(GridDirection::Left, 4, false), None);
    assert_eq!(lib.move_selection(GridDirection::Down, 4, false), None);
    assert_eq!(lib.move_selection(GridDirection::Up, 4, false), None);
    assert_eq!(lib.active_path(), None);
    assert!(lib.selected_paths().is_empty());
}

#[test]
fn single_photo_navigation_clamps_strictly() {
    let mut lib = LibrarySession::new();
    lib.set_photos(vec![make_item("/p/only.dng", None, None, true, 0, "none", Some(1))]);
    assert!(lib.select_single("/p/only.dng"));

    assert_eq!(
        lib.move_selection(GridDirection::Right, 4, false).as_deref(),
        Some("/p/only.dng")
    );
    assert_eq!(
        lib.move_selection(GridDirection::Left, 4, false).as_deref(),
        Some("/p/only.dng")
    );
    assert_eq!(
        lib.move_selection(GridDirection::Down, 4, false).as_deref(),
        Some("/p/only.dng")
    );
    assert_eq!(
        lib.move_selection(GridDirection::Up, 4, false).as_deref(),
        Some("/p/only.dng")
    );
    assert_eq!(lib.selected_paths(), vec!["/p/only.dng"]);
}

#[test]
fn forward_and_backward_navigation_clamp_at_boundaries() {
    let mut lib = LibrarySession::new();
    lib.set_sort_order(CatalogSortOrder::FileName);
    lib.set_photos(vec![
        make_item("/p/01.dng", None, None, true, 0, "none", Some(1)),
        make_item("/p/02.dng", None, None, true, 0, "none", Some(2)),
        make_item("/p/03.dng", None, None, true, 0, "none", Some(3)),
    ]);
    lib.select_single("/p/01.dng");
    assert_eq!(
        lib.move_selection(GridDirection::Left, 3, false).as_deref(),
        Some("/p/01.dng")
    );
    assert_eq!(
        lib.move_selection(GridDirection::Right, 3, false).as_deref(),
        Some("/p/02.dng")
    );
    assert_eq!(
        lib.move_selection(GridDirection::Right, 3, false).as_deref(),
        Some("/p/03.dng")
    );
    assert_eq!(
        lib.move_selection(GridDirection::Right, 3, false).as_deref(),
        Some("/p/03.dng")
    );
    assert_eq!(
        lib.move_selection(GridDirection::Left, 3, false).as_deref(),
        Some("/p/02.dng")
    );
}

#[test]
fn contiguous_range_selection_forward_and_backward() {
    let mut lib = LibrarySession::new();
    lib.set_sort_order(CatalogSortOrder::FileName);
    lib.set_photos(vec![
        make_item("/p/01.dng", None, None, true, 0, "none", Some(1)),
        make_item("/p/02.dng", None, None, true, 0, "none", Some(2)),
        make_item("/p/03.dng", None, None, true, 0, "none", Some(3)),
        make_item("/p/04.dng", None, None, true, 0, "none", Some(4)),
    ]);

    assert!(lib.select_single("/p/02.dng"));
    assert!(lib.select_range_to("/p/04.dng"));
    assert_eq!(
        lib.selected_paths(),
        vec!["/p/02.dng", "/p/03.dng", "/p/04.dng"]
    );

    // Reverse direction keeps anchor at 02 and selects 01..=02.
    assert!(lib.select_range_to("/p/01.dng"));
    assert_eq!(lib.selected_paths(), vec!["/p/01.dng", "/p/02.dng"]);
    assert_eq!(lib.active_path(), Some("/p/01.dng"));
}

// --- HardwareFilterTests.swift parity ---

#[test]
fn camera_count_aggregation_sorted_descending_and_deduplicated() {
    let mut lib = LibrarySession::new();
    lib.set_photos(vec![
        make_item("/p/1.cr2", Some("Canon"), Some("EOS R5"), true, 0, "none", Some(1)),
        make_item("/p/2.cr2", Some("Canon"), Some("Canon EOS R5"), true, 0, "none", Some(2)),
        make_item("/p/3.cr2", Some("Canon"), Some("EOS R5"), true, 0, "none", Some(3)),
        make_item("/p/4.arw", Some("Sony"), Some("ILCE-7M4"), true, 0, "none", Some(4)),
        make_item("/p/5.jpg", Some("Leica"), Some("Q3"), false, 0, "none", Some(5)),
        make_item("/p/6.jpg", Some("Leica"), Some("Q3"), false, 0, "none", Some(6)),
    ]);

    let cams = &lib.sidebar_counts().cameras;
    assert_eq!(cams[0].camera_name, "Canon EOS R5");
    assert_eq!(cams[0].count, 3);
    assert_eq!(cams[1].camera_name, "Leica Q3");
    assert_eq!(cams[1].count, 2);
    assert_eq!(cams[2].camera_name, "Sony ILCE-7M4");
    assert_eq!(cams[2].count, 1);
}

#[test]
fn raw_only_hides_rasters_and_preserves_raw_negatives() {
    let mut lib = LibrarySession::new();
    lib.set_photos(vec![
        make_item("/p/a.dng", Some("Leica"), Some("M11"), true, 0, "none", Some(1)),
        make_item("/p/b.cr2", Some("Canon"), Some("R5"), true, 0, "none", Some(2)),
        make_item("/p/c.jpg", Some("Sony"), Some("A7"), false, 0, "none", Some(3)),
        make_item("/p/d.png", Some("Apple"), Some("iPhone"), false, 0, "none", Some(4)),
    ]);

    lib.set_filter(LibraryFilter {
        raw_only: true,
        hide_derivatives: false,
        ..LibraryFilter::default()
    });
    let visible = lib.visible_paths();
    assert_eq!(visible.len(), 2);
    assert!(visible.contains(&"/p/a.dng".to_string()));
    assert!(visible.contains(&"/p/b.cr2".to_string()));
}

#[test]
fn composes_camera_raw_rating_and_status_filters() {
    let mut lib = LibrarySession::new();
    lib.set_photos(vec![
        make_item("/p/match.cr2", Some("Canon"), Some("R5"), true, 5, "Pick", Some(1)),
        make_item("/p/low_rating.cr2", Some("Canon"), Some("R5"), true, 3, "Pick", Some(2)),
        make_item("/p/wrong_flag.cr2", Some("Canon"), Some("R5"), true, 5, "Reject", Some(3)),
        make_item("/p/jpeg.jpg", Some("Canon"), Some("R5"), false, 5, "Pick", Some(4)),
        make_item("/p/other_cam.arw", Some("Sony"), Some("A7"), true, 5, "Pick", Some(5)),
    ]);

    lib.set_scope(LibraryScope::Camera {
        camera_name: "Canon R5".to_string(),
    });
    lib.set_filter(LibraryFilter {
        raw_only: true,
        min_rating: 4,
        status_filter: Some("Pick".to_string()),
        hide_derivatives: false,
        ..LibraryFilter::default()
    });
    assert_eq!(lib.visible_paths(), &["/p/match.cr2"]);
}

#[test]
fn reconciles_selection_when_active_filter_hides_selected_photo() {
    let mut lib = LibrarySession::new();
    lib.set_sort_order(CatalogSortOrder::FileName);
    lib.set_photos(vec![
        make_item("/p/01.jpg", None, None, false, 0, "none", Some(1)),
        make_item("/p/02.dng", None, None, true, 0, "none", Some(2)),
    ]);
    assert!(lib.select_single("/p/01.jpg"));
    assert_eq!(lib.active_path(), Some("/p/01.jpg"));

    lib.set_filter(LibraryFilter {
        raw_only: true,
        hide_derivatives: false,
        ..LibraryFilter::default()
    });
    assert_eq!(lib.visible_paths(), &["/p/02.dng"]);
    assert!(!lib.is_selected("/p/01.jpg"));
    assert_ne!(lib.active_path(), Some("/p/01.jpg"));
}

// --- AlbumCollectionTests.swift & SmartAlbumTests.swift parity ---

#[test]
fn manual_album_preserves_custom_sequence_across_temporary_sorts() {
    let mut lib = LibrarySession::new();
    let mut a = make_item("/p/a.dng", None, None, true, 5, "none", Some(100));
    a.album_memberships.push(CollectionMembership {
        album_name: "Selects".into(),
        position: 2,
    });
    let mut b = make_item("/p/b.dng", None, None, true, 1, "none", Some(200));
    b.album_memberships.push(CollectionMembership {
        album_name: "Selects".into(),
        position: 0,
    });
    let mut c = make_item("/p/c.dng", None, None, true, 3, "none", Some(300));
    c.album_memberships.push(CollectionMembership {
        album_name: "Selects".into(),
        position: 1,
    });
    lib.set_photos(vec![a, b, c]);

    lib.set_scope(LibraryScope::ManualAlbum {
        name: "Selects".into(),
    });
    lib.set_sort_order(CatalogSortOrder::CustomSequence);
    assert_eq!(
        lib.visible_paths(),
        &["/p/b.dng", "/p/c.dng", "/p/a.dng"]
    );

    // Temporarily sort by rating descending, then switch back to custom sequence.
    lib.set_sort_order(CatalogSortOrder::RatingDescending);
    assert_eq!(
        lib.visible_paths(),
        &["/p/a.dng", "/p/c.dng", "/p/b.dng"]
    );
    lib.set_sort_order(CatalogSortOrder::CustomSequence);
    assert_eq!(
        lib.visible_paths(),
        &["/p/b.dng", "/p/c.dng", "/p/a.dng"]
    );
}

#[test]
fn manual_album_reorder_start_middle_end_and_noop() {
    let mut lib = LibrarySession::new();
    let photos: Vec<LibraryPhotoItem> = ["/p/1.dng", "/p/2.dng", "/p/3.dng", "/p/4.dng"]
        .into_iter()
        .enumerate()
        .map(|(idx, p)| {
            let mut it = make_item(p, None, None, true, 0, "none", Some(idx as i64));
            it.album_memberships.push(CollectionMembership {
                album_name: "Book".into(),
                position: ((idx + 1) * 1000) as u32,
            });
            it
        })
        .collect();
    lib.set_photos(photos);
    lib.set_scope(LibraryScope::ManualAlbum {
        name: "Book".into(),
    });
    lib.set_sort_order(CatalogSortOrder::CustomSequence);

    // Move item 3 to start (insertion index 0).
    let (entries_start, _) =
        lib.reorder_manual_album_selection("Book", &["/p/3.dng".into()], 0);
    assert_eq!(entries_start.len(), 4);
    assert_eq!(
        lib.visible_paths(),
        &["/p/3.dng", "/p/1.dng", "/p/2.dng", "/p/4.dng"]
    );

    // Move item 3 to end (insertion index 4).
    let _ = lib.reorder_manual_album_selection("Book", &["/p/3.dng".into()], 4);
    assert_eq!(
        lib.visible_paths(),
        &["/p/1.dng", "/p/2.dng", "/p/4.dng", "/p/3.dng"]
    );

    // Moving item 2 to its own slot (index 1) leaves sequence unchanged.
    let _ = lib.reorder_manual_album_selection("Book", &["/p/2.dng".into()], 1);
    assert_eq!(
        lib.visible_paths(),
        &["/p/1.dng", "/p/2.dng", "/p/4.dng", "/p/3.dng"]
    );
}

#[test]
fn manual_and_smart_album_scopes_are_mutually_exclusive() {
    let mut lib = LibrarySession::new();
    let mut p1 = make_item("/p/in_manual.dng", None, None, true, 1, "none", Some(1));
    p1.album_memberships.push(CollectionMembership {
        album_name: "Trip".into(),
        position: 0,
    });
    let p2 = make_item("/p/picked.dng", None, None, true, 5, "Pick", Some(2));
    lib.set_photos(vec![p1, p2]);

    lib.set_scope(LibraryScope::ManualAlbum {
        name: "Trip".into(),
    });
    assert_eq!(lib.visible_paths(), &["/p/in_manual.dng"]);

    lib.set_scope(LibraryScope::SmartAlbum {
        id: 1,
        name: "Picked".into(),
        query: SmartAlbumQuery {
            match_mode: MatchMode::All,
            rules: vec![PredicateRule::Status {
                op: EqualityOp::Is,
                value: "Pick".into(),
            }],
        },
    });
    assert_eq!(lib.visible_paths(), &["/p/picked.dng"]);
}
