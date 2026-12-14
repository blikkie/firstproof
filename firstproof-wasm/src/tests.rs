    use super::*;

    #[test]
    fn test_wasm_compute_ev_histogram() {
        // 10x10 f16 buffer (100 pixels * 8 bytes = 800 bytes)
        let mut buf = vec![0u8; 800];
        let mid_u16 = f32_to_f16(0.18);
        for i in 0..100 {
            let offset = i * 8;
            buf[offset..offset + 2].copy_from_slice(&mid_u16.to_le_bytes());
            buf[offset + 2..offset + 4].copy_from_slice(&mid_u16.to_le_bytes());
            buf[offset + 4..offset + 6].copy_from_slice(&mid_u16.to_le_bytes());
            buf[offset + 6..offset + 8].copy_from_slice(&f32_to_f16(1.0).to_le_bytes());
        }
        let record = firstproof_engine::histogram::compute_ev_histogram_from_f16_buffer(
            10, 10, &buf, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, false, false, false, 0.0, 0.0, 0.0,
        ).unwrap();
        assert_eq!(record.num_bins, 120);
        assert!(record.bins_luminance.iter().sum::<f32>() > 0.0);
    }

    #[test]
    fn test_wasm_execute_darkroom_command() {
        let delta_json = r#"{"command":"apply_edit_delta","delta":{"exposure":1.25,"contrast":10.0}}"#;
        let resp = execute_darkroom_command(delta_json);
        assert!(resp.contains("\"status\":\"ok\""));
        assert!(resp.contains("\"exposure\":1.25"));

        let exp_json = r#"{"command":"set_exposure","ev":-0.5}"#;
        let resp_exp = execute_darkroom_command(exp_json);
        assert!(resp_exp.contains("\"status\":\"ok\""));
        assert!(resp_exp.contains("\"ev\":-0.5"));
    }

    #[test]
    fn test_scratchpad_allocation() {
        with_scratchpad(|buf| {
            assert!(buf.len() >= 64 * 1024 * 1024);
            let ptr = buf.ptr();
            assert!(!ptr.is_null());
            buf.resize(300 * 1024 * 1024);
            assert_eq!(buf.len(), 300 * 1024 * 1024);
        });
    }

    #[test]
    fn test_curve_evaluation_parity() {
        let mut curves = ToneCurvesRecord::default();
        curves.master = vec![
            CurvePointRecord { x: 0.0, y: 0.0 },
            CurvePointRecord { x: 0.25, y: 0.20 },
            CurvePointRecord { x: 0.75, y: 0.80 },
            CurvePointRecord { x: 1.0, y: 1.0 },
        ];
        let lut = evaluate_all_curves_lut(&curves);
        assert_eq!(lut.master.len(), 256);
        assert_eq!(lut.red.len(), 256);
        assert_eq!(lut.green.len(), 256);
        assert_eq!(lut.blue.len(), 256);

        assert!((lut.master[0] - 0.0).abs() < 1e-4);
        assert!((lut.master[255] - 1.0).abs() < 1e-4);
        for i in 1..256 {
            assert!(lut.master[i] >= lut.master[i - 1] - 1e-5);
        }
    }

    #[test]
    fn test_xmp_roundtrip() {
        let mut xmp = XmpData::default();
        xmp.rating = Some(5);
        xmp.status = "Pick".to_string();
        xmp.title = Some("Alpine Sunset".to_string());
        xmp.edits.exposure = 0.65;
        xmp.edits.contrast = 15.0;
        xmp.edits.highlights = -25.0;
        xmp.edits.shadows = 20.0;
        xmp.edits.temperature = 6200.0;
        xmp.edits.tint = -8.0;
        xmp.edits.rotation = 90;
        xmp.edits.flip_horizontal = true;

        let xml = generate_xmp_sidecar(&xmp);
        assert!(xml.contains("<xmp:Rating>5</xmp:Rating>"));
        assert!(xml.contains("<pm:status>Pick</pm:status>"));
        assert!(xml.contains("<pm:exposure>0.6500</pm:exposure>"));

        let parsed = parse_xmp_sidecar(&xml).expect("Failed to parse generated XMP");
        assert_eq!(parsed.rating, Some(5));
        assert_eq!(parsed.status, "Pick");
        assert_eq!(parsed.title, Some("Alpine Sunset".to_string()));
        assert!((parsed.edits.exposure - 0.65).abs() < 1e-3);
        assert!((parsed.edits.contrast - 15.0).abs() < 1e-3);
        assert!((parsed.edits.temperature - 6200.0).abs() < 1e-3);
        assert_eq!(parsed.edits.rotation, 90);
        assert!(parsed.edits.flip_horizontal);
        assert!(!parsed.edits.flip_vertical);
    }

    #[test]
    fn test_wasm_decode_exif_orientation() {
        let r1 = firstproof_engine::decode_exif_orientation(1);
        assert_eq!(r1.rotation, 0);
        assert!(!r1.flip_horizontal);
        assert!(!r1.flip_vertical);

        let r6 = firstproof_engine::decode_exif_orientation(6);
        assert_eq!(r6.rotation, 90);
        assert!(!r6.flip_horizontal);
        assert!(!r6.flip_vertical);

        let r8 = firstproof_engine::decode_exif_orientation(8);
        assert_eq!(r8.rotation, 270);
        assert!(!r8.flip_horizontal);
        assert!(!r8.flip_vertical);
    }

    #[test]
    fn test_wasm_extract_metadata_from_bytes() {
        let mut bytes = vec![0u8; 256];
        bytes[0..4].copy_from_slice(b"II\x2A\x00");
        bytes[4..8].copy_from_slice(&8u32.to_le_bytes());

        let entry_count = 1u16;
        bytes[8..10].copy_from_slice(&entry_count.to_le_bytes());
        bytes[10..12].copy_from_slice(&0x0112u16.to_le_bytes()); // Orientation
        bytes[12..14].copy_from_slice(&3u16.to_le_bytes());      // SHORT
        bytes[14..18].copy_from_slice(&1u32.to_le_bytes());      // Count
        bytes[18..22].copy_from_slice(&8u32.to_le_bytes());      // Value = 8 (270 deg)

        let meta = firstproof_engine::extract_metadata_from_bytes(&bytes);
        assert_eq!(meta.orientation, Some(8));
    }

    #[test]
    fn test_wasm_reference_pipeline_evaluation() {
        let edits = EditSettings::default();
        let edits_json = serde_json::to_string(&edits).unwrap();

        // sRGB through default AgX Vivid (matching 128u8 / 255.0 frame test below):
        let rgb_neutral = evaluate_reference_pixel(128.0 / 255.0, 128.0 / 255.0, 128.0 / 255.0, false, &edits_json, None).unwrap();
        assert_eq!(rgb_neutral[0], rgb_neutral[1]);
        assert_eq!(rgb_neutral[1], rgb_neutral[2]);

        // Linear Rec.2020 AgX Vivid evaluation:
        let rgb_agx = evaluate_reference_pixel(0.18, 0.18, 0.18, true, &edits_json, None).unwrap();
        // 0.18 mid gray through AgX Vivid should be around 125-135 display sRGB
        assert!(rgb_agx[0] >= 120 && rgb_agx[0] <= 140);
        assert_eq!(rgb_agx[0], rgb_agx[1]);
        assert_eq!(rgb_agx[1], rgb_agx[2]);

        // Display luma evaluation:
        let luma = evaluate_display_luma(0.18, 0.18, 0.18, true, &edits_json).unwrap();
        assert!(luma > 0.15 && luma < 0.35);

        // Frame evaluation:
        let input_rgba = vec![128u8, 128u8, 128u8, 255u8];
        let frame_out = evaluate_reference_frame(&input_rgba, false, 1, 1, &edits_json, None).unwrap();
        assert_eq!(frame_out.len(), 4);
        assert_eq!(frame_out[0], rgb_neutral[0]);
        assert_eq!(frame_out[1], rgb_neutral[1]);
        assert_eq!(frame_out[2], rgb_neutral[2]);
        assert_eq!(frame_out[3], 255);
    }

    #[test]
    fn test_schema_adjustments() {
        let adjustments = all_adjustments();
        assert!(!adjustments.is_empty());
        let exp = get_adjustment("exposure").expect("exposure adjustment exists");
        assert_eq!(exp.id, "exposure");
        assert_eq!(exp.category, WorkspaceCategory::Light);
        assert_eq!(exp.unit, "EV");

        assert!((convert_kelvin_to_mired_norm(2000.0) - 0.0).abs() < 1e-4);
        assert_eq!(convert_mired_norm_to_kelvin(0.0), 2000.0);
    }

    #[test]
    fn test_raster_png_preview() {
        let mut img = image::RgbImage::new(2, 2);
        img.put_pixel(0, 0, image::Rgb([255, 0, 0]));
        img.put_pixel(1, 0, image::Rgb([0, 255, 0]));
        img.put_pixel(0, 1, image::Rgb([0, 0, 255]));
        img.put_pixel(1, 1, image::Rgb([255, 255, 255]));
        let mut png_bytes = Vec::new();
        img.write_to(&mut std::io::Cursor::new(&mut png_bytes), image::ImageFormat::Png).unwrap();

        let dyn_img = image::load_from_memory(&png_bytes).expect("load_from_memory png failed");
        assert_eq!(dyn_img.width(), 2);
        assert_eq!(dyn_img.height(), 2);

        let rgb = dyn_img.to_rgb8();
        let mut jpeg_buf = Vec::new();
        let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg_buf, 90);
        let enc_res = encoder.encode(rgb.as_raw(), 2, 2, image::ColorType::Rgb8.into());
        assert!(enc_res.is_ok(), "encoder.encode failed: {:?}", enc_res.err());
    }

    #[test]
    fn test_lensfun_resolution() {
        let minimal_json = r#"{
            "cameras": [
                { "maker": "Canon", "model": "EOS 5D Mark IV", "mount": "Canon EF", "crop_factor": 1.0 }
            ],
            "lenses": [
                {
                    "maker": "Canon",
                    "model": "EF 24-70mm f/2.8L II USM",
                    "mounts": ["Canon EF"],
                    "crop_factor": 1.0,
                    "min_focal": 24.0,
                    "max_focal": 70.0,
                    "min_aperture": 2.8,
                    "max_aperture": 22.0,
                    "distortion_calib": [
                        { "model": "ptlens", "focal_length": 24.0, "coefficients": [0.02964, 0.0, 0.0, 0.0] }
                    ],
                    "tca_calib": [
                        { "focal_length": 24.0, "coefficients": [1.0002104, 1.0000529, -0.0000220, 0.0, 0.0, 0.0] }
                    ],
                    "vignetting_calib": [
                        { "focal_length": 24.0, "aperture": 2.8, "distance": 1000.0, "coefficients": [-0.8, 0.2, 0.0] }
                    ]
                }
            ]
        }"#;

        assert!(load_lensfun_database(minimal_json));
        if let Ok(guard) = LENSFUN_DB.read() {
            let db = guard.as_ref().expect("LENSFUN_DB should be populated");
            let coeffs = db.resolve_coefficients("Canon", "5D Mark IV", "EF 24-70mm f/2.8L II USM", 24.0, Some(2.8));
            assert!(coeffs.has_distortion);
            assert_eq!(coeffs.distortion_model, "ptlens");
            assert_eq!(coeffs.distortion[0], 0.02964);
            assert!(coeffs.has_tca);
            assert!(coeffs.has_vignetting);
            assert_eq!(coeffs.vignetting[0], -0.8);
        }
    }

    #[test]
    fn test_app_core_slider_specs_and_sessions() {
        let specs = firstproof_engine::all_slider_specs();
        assert_eq!(specs.len(), 33);

        // Legacy alias and canonical key resolution
        let exp_spec = slider_spec_by_key("exposure").expect("exposure spec");
        assert_eq!(exp_spec.unit, "EV");
        assert!((default_norm_by_key("exposure").unwrap() - 0.5).abs() < 1e-6);

        let sharp_alias = slider_spec_by_key("sharpen_radius").expect("sharpen_radius alias");
        let sharp_canon = slider_spec_by_key("sharpening_radius").expect("sharpening_radius canonical");
        assert_eq!(sharp_alias.id, sharp_canon.id);
        assert_eq!(sharp_canon.id, firstproof_engine::AdjustmentId::SharpeningRadius);

        // Non-linear Power scale (gamma 2.0) + Mired Temperature round-trip
        let temp_val = norm_to_value_by_key("temperature", 0.5).unwrap();
        let temp_norm = value_to_norm_by_key("temperature", temp_val).unwrap();
        assert!((temp_norm - 0.5).abs() < 0.02);
        assert_eq!(format_value_by_key("exposure", 1.25).unwrap(), "+1.25 EV");

        assert_eq!(parse_grid_direction("Left"), Some(firstproof_app_core::GridDirection::Left));
        assert_eq!(parse_grid_direction("down"), Some(firstproof_app_core::GridDirection::Down));
        assert_eq!(parse_grid_direction("diagonal"), None);

        // Session integration
        let mut darkroom = firstproof_app_core::DarkroomSession::new();
        darkroom.load_photo("p1".to_string(), EditSettings::default(), 5500.0, 0.0);
        let res = darkroom.update_scrub_norm(firstproof_engine::AdjustmentId::Exposure, 0.75);
        assert!((res.value - 1.5).abs() < 1e-6);
        let effects = darkroom.commit_scrub();
        assert_eq!(effects.len(), 2);
        assert!(darkroom.can_undo());

        let mut library = firstproof_app_core::LibrarySession::new();
        let diff = library.set_photos(vec![
            firstproof_app_core::LibraryPhotoItem::from_path("/a/1.RAF"),
            firstproof_app_core::LibraryPhotoItem::from_path("/a/2.RAF"),
        ]);
        assert_eq!(diff.visible_count, 2);
        assert!(library.select_single("/a/1.RAF"));
        assert_eq!(
            library.move_selection(firstproof_app_core::GridDirection::Right, 4, false),
            Some("/a/2.RAF".to_string())
        );
    }
