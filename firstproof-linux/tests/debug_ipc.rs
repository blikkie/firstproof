use std::fs;
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use firstproof_app_core::{LibraryFilter, LibraryPhotoItem, LibraryScope};
use firstproof_engine::catalog::{AlbumRecord, CatalogSortOrder, CollectionMembership};
use firstproof_engine::{EditSettings, ImageMetadataRecord};
use firstproof_linux::debug_ipc::handlers::{capture_canvas_from_photo, sample_viewport_from_photo};
use firstproof_linux::debug_ipc::{
    handle_ipc_command, start_server_at, state_snapshot_json, IpcCommandOutcome,
};
use firstproof_linux::io::{LoadedPhoto, PhotoPixels};
use firstproof_linux::state::{DarkroomAppState, ViewMode};
use serde_json::{json, Value};

fn send_raw(sock: &std::path::Path, msg: &str) -> Value {
    let mut stream = UnixStream::connect(sock).expect("connect debug ipc socket");
    stream.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
    stream.write_all(msg.as_bytes()).unwrap();
    stream.write_all(b"\n").unwrap();
    stream.flush().unwrap();
    let mut out = String::new();
    stream.read_to_string(&mut out).unwrap();
    serde_json::from_str(&out).expect("valid json reply")
}

fn make_synthetic_photo(path: PathBuf) -> LoadedPhoto {
    let w = 16u32;
    let h = 16u32;
    let mut rgba8 = Vec::with_capacity((w * h * 4) as usize);
    let mut hist_f16 = Vec::with_capacity((w * h * 8) as usize);
    for _ in 0..(w * h) {
        rgba8.extend_from_slice(&[180, 120, 60, 255]);
        for c in [0.18f32, 0.18, 0.18, 1.0] {
            hist_f16.extend_from_slice(&firstproof_engine::f32_to_f16(c).to_le_bytes());
        }
    }
    LoadedPhoto {
        file_name: path.file_name().unwrap().to_string_lossy().to_string(),
        path,
        width: w,
        height: h,
        is_linear_raw: false,
        pixels: Arc::new(PhotoPixels::RasterRgba8(rgba8)),
        edits: EditSettings::default(),
        as_shot_temperature: 5500.0,
        as_shot_tint: 0.0,
        rating: 4,
        status: "Pick".to_string(),
        exif: ImageMetadataRecord {
            camera_make: Some("Canon".into()),
            camera_model: Some("EOS R5".into()),
            lens_model: Some("RF 35mm".into()),
            iso: Some(400),
            aperture: Some(2.8),
            shutter_speed: Some("1/250".into()),
            focal_length: Some(35.0),
            ..ImageMetadataRecord::default()
        },
        lens_coefficients: None,
        histogram_f16: (w, h, hist_f16),
        xmp_byte_size: Some(128),
        file_size: 0,
    }
}

#[test]
fn unix_socket_roundtrips_all_core_debug_ipc_commands_and_cleans_up() {
    let base = std::env::temp_dir().join(format!("firstproof_ipc_test_{}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    fs::create_dir_all(&base).unwrap();
    let sock_path = base.join("debug.sock");
    let capture_path = base.join("canvas.png");

    let (server, rx) = start_server_at(sock_path.clone()).expect("start ipc server");
    assert!(sock_path.exists());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(&sock_path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600, "debug ipc socket must have 0o600 permissions");
    }

    let shot_path = base.join("shot.jpg");
    let shot_str = shot_path.to_string_lossy().to_string();
    let worker = thread::spawn(move || {
        let mut st = DarkroomAppState::new();
        st.view_mode = ViewMode::Detail;
        st.library.set_photos(vec![LibraryPhotoItem::from_path(shot_str)]);
        st.active_photo = Some(make_synthetic_photo(shot_path));
        while let Ok(req) = rx.recv() {
            let reply = match req.payload {
                Ok(val) => {
                    let (text, outcome) = handle_ipc_command(&mut st, &val);
                    match outcome {
                        IpcCommandOutcome::CaptureCanvasBg { photo, edits, out_path } => {
                            format!("{}\n", capture_canvas_from_photo(&photo, &edits, &out_path))
                        }
                        IpcCommandOutcome::SampleViewportBg { photo, edits, points } => {
                            format!("{}\n", sample_viewport_from_photo(&photo, &edits, &points))
                        }
                        _ => text,
                    }
                }
                Err(msg) => json!({ "status": "error", "message": msg }).to_string() + "\n",
            };
            let _ = req.reply.send(reply);
        }
    });

    // get_state
    let state = send_raw(&sock_path, r#"{"command":"get_state"}"#);
    assert_eq!(state["status"], "ok");
    assert_eq!(state["canvasMode"], "detail");

    // set_exposure, set_temperature, set_tint, apply_edit_delta
    assert_eq!(send_raw(&sock_path, r#"{"command":"set_exposure","ev":1.25}"#)["status"], "ok");
    assert_eq!(send_raw(&sock_path, r#"{"command":"set_temperature","kelvin":6200}"#)["status"], "ok");
    assert_eq!(send_raw(&sock_path, r#"{"command":"set_tint","tint":5.0}"#)["status"], "ok");
    assert_eq!(
        send_raw(&sock_path, r#"{"command":"apply_edit_delta","delta":{"contrast":20,"rotation":90}}"#)["status"],
        "ok"
    );
    let updated = send_raw(&sock_path, r#"{"command":"get_state"}"#);
    assert!((updated["edits"]["exposure"].as_f64().unwrap() - 1.25).abs() < 1e-4);
    assert!((updated["edits"]["temperature"].as_f64().unwrap() - 6200.0).abs() < 1e-2);
    assert!((updated["edits"]["tint"].as_f64().unwrap() - 5.0).abs() < 1e-4);
    assert!((updated["edits"]["contrast"].as_f64().unwrap() - 20.0).abs() < 1e-4);
    assert_eq!(updated["edits"]["rotation"], 90);

    // set_emulsion (MCP string form + int form) & set_print_media
    assert_eq!(send_raw(&sock_path, r#"{"command":"set_emulsion","archetype":"rochester-portrait-400","format":"120","exposure":0.5}"#)["status"], "ok");
    let em_state = send_raw(&sock_path, r#"{"command":"get_state"}"#);
    assert_eq!(em_state["emulsionArchetype"], "RochesterPortrait400");
    assert_eq!(em_state["emulsionFormat"], "Format120");
    assert!((em_state["emulsionExposure"].as_f64().unwrap() - 0.5).abs() < 1e-4);
    assert_eq!(send_raw(&sock_path, r#"{"command":"set_print_media","media":"baryta","paper_grade":2.0}"#)["status"], "ok");

    // open_detail_view rejects paths outside active library & accepts in-library paths
    assert_eq!(send_raw(&sock_path, r#"{"command":"open_detail_view","photo_path":"/etc/passwd"}"#)["status"], "error");
    let open_ok = send_raw(
        &sock_path,
        &json!({ "command": "open_detail_view", "photo_path": base.join("shot.jpg").to_string_lossy() }).to_string(),
    );
    assert_eq!(open_ok["status"], "ok");

    // clipping overlay toggle / set
    let tog = send_raw(&sock_path, r#"{"command":"toggle_clipping_overlay"}"#);
    assert_eq!(tog["isClippingOverlayActive"], true);
    let set_off = send_raw(&sock_path, r#"{"command":"set_clipping_overlay","active":false}"#);
    assert_eq!(set_off["isClippingOverlayActive"], false);

    // histogram
    let hist = send_raw(&sock_path, r#"{"command":"get_histogram"}"#);
    assert_eq!(hist["status"], "ok");
    assert_eq!(hist["numBins"], 120);
    assert_eq!(hist["binsLuminance"].as_array().unwrap().len(), 120);

    // inspect_metadata
    let meta = send_raw(&sock_path, r#"{"command":"inspect_metadata"}"#);
    assert_eq!(meta["camera_make"], "Canon");
    assert_eq!(meta["iso"], 400);

    // sample_viewport (including out-of-bounds UV clamping) & capture_canvas (extensionless PNG)
    let sample = send_raw(&sock_path, r#"{"command":"sample_viewport","points":[[0.5,0.5],[-0.5,1.5]]}"#);
    assert_eq!(sample["status"], "ok");
    assert_eq!(sample["samples"].as_array().unwrap().len(), 2);
    assert!(sample["samples"][0]["green_red_ratio"].as_f64().is_some());

    let extless_capture = base.join("canvas_raw");
    let cap = send_raw(
        &sock_path,
        &json!({ "command": "capture_canvas", "output_path": extless_capture.to_string_lossy() })
            .to_string(),
    );
    assert_eq!(cap["status"], "ok");
    assert!(extless_capture.is_file());
    assert_eq!(image::guess_format(&fs::read(&extless_capture).unwrap()).unwrap(), image::ImageFormat::Png);
    let _ = capture_path;

    // reset_workspace
    assert_eq!(send_raw(&sock_path, r#"{"command":"reset_workspace","category":"light"}"#)["status"], "ok");
    let reset = send_raw(&sock_path, r#"{"command":"get_state"}"#);
    assert!((reset["edits"]["exposure"].as_f64().unwrap()).abs() < 1e-4);

    // invalid JSON & unknown command
    assert_eq!(send_raw(&sock_path, "{bad json")["status"], "error");
    assert_eq!(send_raw(&sock_path, r#"{"command":"no_such_cmd"}"#)["status"], "error");

    // Dropping the server stops the listener thread and removes the socket file.
    drop(server);
    worker.join().expect("worker exits cleanly");
    assert!(!sock_path.exists());
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn state_snapshot_reports_album_filters_and_reorder_blockers() {
    let mut st = DarkroomAppState::new();
    st.albums = vec![AlbumRecord {
        id: 7,
        name: "Print Book".into(),
        description: Some("Final edit".into()),
        photo_count: 1,
        created_at: 0,
        updated_at: 0,
    }];
    let mut item = LibraryPhotoItem::from_path("/p/01.dng");
    item.album_memberships.push(CollectionMembership {
        album_name: "Print Book".into(),
        position: 1000,
    });
    st.library.set_photos(vec![item]);

    // No active album yet & non-custom sort order.
    let s0 = state_snapshot_json(&st);
    assert_eq!(s0["canReorderActiveAlbum"], false);
    let r0: Vec<&str> = s0["reorderBlockReasons"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert!(r0.contains(&"no_active_album"));
    assert!(r0.iter().any(|r| r.starts_with("sort_order_not_custom_sequence:")));

    // Active album + CustomSequence + no filters -> reorder allowed.
    st.library.set_scope(LibraryScope::ManualAlbum {
        name: "Print Book".into(),
    });
    st.library.set_sort_order(CatalogSortOrder::CustomSequence);
    st.library.set_filter(LibraryFilter::default());
    let s1 = state_snapshot_json(&st);
    assert_eq!(s1["canReorderActiveAlbum"], true);
    assert_eq!(s1["activeAlbumId"], 7);
    assert_eq!(s1["reorderBlockReasons"].as_array().unwrap().len(), 0);

    // Camera scope blocks reordering with camera_filter_active.
    st.library.set_scope(LibraryScope::Camera {
        camera_name: "Canon EOS R5".into(),
    });
    let sc = state_snapshot_json(&st);
    let rc: Vec<&str> = sc["reorderBlockReasons"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert!(rc.contains(&"camera_filter_active:Canon EOS R5"));
    st.library.set_scope(LibraryScope::ManualAlbum {
        name: "Print Book".into(),
    });

    // Active filters block reordering and appear in reorderBlockReasons.
    st.library.set_filter(LibraryFilter {
        min_rating: 4,
        status_filter: Some("Pick".into()),
        raw_only: true,
        ..LibraryFilter::default()
    });
    let s2 = state_snapshot_json(&st);
    assert_eq!(s2["canReorderActiveAlbum"], false);
    let reasons: Vec<&str> = s2["reorderBlockReasons"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert!(reasons.contains(&"rating_filter_active:4"));
    assert!(reasons.contains(&"status_filter_active:Pick"));
    assert!(reasons.contains(&"raw_only_filter_active"));
}

#[test]
fn grid_scroll_ipc_commands_validate_params_and_return_expected_outcomes() {
    use firstproof_engine::catalog::{MatchMode, SmartAlbumQuery, SmartAlbumRecord};

    let mut st = DarkroomAppState::new();
    st.smart_albums = vec![SmartAlbumRecord {
        id: 3,
        name: "Picks".into(),
        query: SmartAlbumQuery {
            match_mode: MatchMode::All,
            rules: Vec::new(),
        },
        match_count: 2,
        created_at: 0,
        updated_at: 0,
    }];

    let (_, o_get) = handle_ipc_command(&mut st, &json!({ "command": "get_grid_scroll" }));
    assert!(matches!(o_get, IpcCommandOutcome::InspectGridScroll));

    let (r_all, o_all) =
        handle_ipc_command(&mut st, &json!({ "command": "set_grid_scope", "scope": "all" }));
    assert_eq!(serde_json::from_str::<Value>(&r_all).unwrap()["status"], "ok");
    assert!(matches!(o_all, IpcCommandOutcome::SetGridScope(LibraryScope::AllPhotos)));

    let (r_alb, o_alb) = handle_ipc_command(
        &mut st,
        &json!({ "command": "set_grid_scope", "scope": "album:Banana" }),
    );
    assert_eq!(serde_json::from_str::<Value>(&r_alb).unwrap()["status"], "ok");
    assert!(matches!(
        o_alb,
        IpcCommandOutcome::SetGridScope(LibraryScope::ManualAlbum { name }) if name == "Banana"
    ));

    let (r_sm, o_sm) =
        handle_ipc_command(&mut st, &json!({ "command": "set_grid_scope", "scope": "smart:3" }));
    assert_eq!(serde_json::from_str::<Value>(&r_sm).unwrap()["status"], "ok");
    assert!(matches!(
        o_sm,
        IpcCommandOutcome::SetGridScope(LibraryScope::SmartAlbum { id: 3, .. })
    ));

    let (r_builtin_sm, o_builtin_sm) =
        handle_ipc_command(&mut st, &json!({ "command": "set_grid_scope", "scope": "smart:-1" }));
    assert_eq!(serde_json::from_str::<Value>(&r_builtin_sm).unwrap()["status"], "ok");
    assert!(matches!(
        o_builtin_sm,
        IpcCommandOutcome::SetGridScope(LibraryScope::SmartAlbum { id: -1, .. })
    ));

    let (r_bad_sm, o_bad_sm) =
        handle_ipc_command(&mut st, &json!({ "command": "set_grid_scope", "scope": "smart:99" }));
    assert_eq!(serde_json::from_str::<Value>(&r_bad_sm).unwrap()["status"], "error");
    assert!(matches!(o_bad_sm, IpcCommandOutcome::None));

    let (r_bad_sc, _) =
        handle_ipc_command(&mut st, &json!({ "command": "set_grid_scope", "scope": "bogus" }));
    assert_eq!(serde_json::from_str::<Value>(&r_bad_sc).unwrap()["status"], "error");

    let (_, o_idx) =
        handle_ipc_command(&mut st, &json!({ "command": "scroll_grid_to", "index": 42 }));
    assert!(matches!(o_idx, IpcCommandOutcome::ScrollGridTo { index: Some(42), y: None }));

    let (_, o_y) =
        handle_ipc_command(&mut st, &json!({ "command": "scroll_grid_to", "y": 1200.5 }));
    assert!(matches!(
        o_y,
        IpcCommandOutcome::ScrollGridTo { index: None, y: Some(v) } if (v - 1200.5).abs() < 1e-6
    ));

    let (r_miss, o_miss) = handle_ipc_command(&mut st, &json!({ "command": "scroll_grid_to" }));
    assert_eq!(serde_json::from_str::<Value>(&r_miss).unwrap()["status"], "error");
    assert!(matches!(o_miss, IpcCommandOutcome::None));
}

#[test]
fn debug_ipc_routes_chromogenic_silver_dye_bleach_and_extended_emulsions() {
    use firstproof_engine::{EmulsionArchetype, EmulsionFormat, PrintMediaMode};

    let mut st = DarkroomAppState::new();
    let (r1, _) = handle_ipc_command(
        &mut st,
        &json!({ "command": "set_print_media", "media": "ChromogenicTypeC", "paper_grade": 1.25 }),
    );
    assert_eq!(serde_json::from_str::<Value>(&r1).unwrap()["status"], "ok");
    assert_eq!(st.session.edits.print_media, PrintMediaMode::ChromogenicTypeC);
    assert_eq!(st.session.edits.print_paper_grade, 1.25);

    let (r2, _) = handle_ipc_command(
        &mut st,
        &json!({ "command": "set_print_media", "media": "SilverDyeBleach" }),
    );
    assert_eq!(serde_json::from_str::<Value>(&r2).unwrap()["status"], "ok");
    assert_eq!(st.session.edits.print_media, PrintMediaMode::SilverDyeBleach);

    for (id, expected) in [
        (8, EmulsionArchetype::LeverkusenPortrait160),
        (9, EmulsionArchetype::AshigaraPortrait400),
        (10, EmulsionArchetype::LiguriaCinema80),
        (11, EmulsionArchetype::BaodingSilver100),
    ] {
        let (resp, _) = handle_ipc_command(
            &mut st,
            &json!({ "command": "set_emulsion", "archetype": id, "format": 4 }),
        );
        assert_eq!(serde_json::from_str::<Value>(&resp).unwrap()["status"], "ok");
        assert_eq!(st.session.edits.emulsion_archetype, expected);
        assert_eq!(st.session.edits.emulsion_format, EmulsionFormat::Format16mm);
    }

    let snap = state_snapshot_json(&st);
    assert_eq!(snap["sortOrderDisplayTitle"], "Date Oldest");
    assert!(snap.get("activeAlbumPhotoOrder").is_some());

    // Invalid reset_workspace category errors and leaves edits intact.
    st.session.edits.exposure = 1.25;
    st.session.as_shot_temperature = 3200.0;
    st.session.as_shot_tint = 12.0;
    let (bad_resp, _) = handle_ipc_command(
        &mut st,
        &json!({ "method": "reset_workspace", "params": { "category": "bogus" } }),
    );
    assert_eq!(serde_json::from_str::<Value>(&bad_resp).unwrap()["status"], "error");
    assert_eq!(st.session.edits.exposure, 1.25);

    // Full reset restores As-Shot WB rather than raw EditSettings::default() (5500K / 0).
    let (full_resp, _) = handle_ipc_command(&mut st, &json!({ "method": "reset_workspace" }));
    assert_eq!(serde_json::from_str::<Value>(&full_resp).unwrap()["status"], "ok");
    assert_eq!(st.session.edits.exposure, 0.0);
    assert_eq!(st.session.edits.temperature, 3200.0);
    assert_eq!(st.session.edits.tint, 12.0);
}
