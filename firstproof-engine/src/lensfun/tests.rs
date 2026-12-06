use super::*;

#[test]
fn test_parse_xml_and_matching() {
    let db = LensfunDatabase::new();

    assert!(db.cameras.len() >= 4);
    assert!(db.lenses.len() >= 3);

    let cam = db.find_camera("Canon", "5D Mark IV").expect("Camera should match");
    assert_eq!(cam.maker, "Canon");

    let lens = db
        .find_lens("Canon", "Canon EOS 5D Mark IV", "EF 24-70mm f/2.8L II USM", Some(24.0))
        .expect("Lens should match");
    assert_eq!(lens.maker, "Canon");

    let coeffs = db.resolve_coefficients("Canon", "5D Mark IV", "EF 24-70mm f/2.8L II USM", 24.0, Some(2.8));
    assert!(coeffs.has_distortion);
    assert_eq!(coeffs.distortion[0], 0.02964);
    assert_eq!(coeffs.distortion_model, "ptlens");
    assert!(coeffs.has_tca);
    assert!((coeffs.tca[0] - 1.0002104).abs() < 1e-6); // vr
    assert!((coeffs.tca[1] - 1.0000529).abs() < 1e-6); // vb
    assert!((coeffs.tca[2] - (-0.0000220)).abs() < 1e-7); // br
    assert!(coeffs.has_vignetting);

    // Test user's Canon EOS 60D + EF28mm f/2.8 setup
    let coeffs_60d = db.resolve_coefficients("Canon", "Canon EOS 60D", "EF28mm f/2.8", 28.0, Some(2.8));
    assert_eq!(coeffs_60d.matched_model.as_deref(), Some("Canon EF 28mm f/2.8"));
    assert!(coeffs_60d.has_distortion);
    assert!((coeffs_60d.distortion[0] - 0.007228).abs() < 1e-4);
    assert_eq!(coeffs_60d.distortion_model, "ptlens");
    assert!(coeffs_60d.has_vignetting);
}

#[test]
fn test_uncalibrated_lens_does_not_fallback_to_unrelated_mount_lens() {
    let db = LensfunDatabase::new();

    // Canon EF 28mm f/2.8 IS USM is absent from the bundled DB; must report uncalibrated
    // instead of substituting an unrelated Canon EF-S lens or the 1987 non-IS EF 28mm f/2.8.
    let uncalibrated = db.resolve_coefficients(
        "Canon",
        "Canon EOS 60D",
        "EF28mm f/2.8 IS USM",
        28.0,
        Some(3.5),
    );
    assert_eq!(uncalibrated.matched_model, None);
    assert!(!uncalibrated.has_distortion);
    assert!(!uncalibrated.has_tca);
    assert!(!uncalibrated.has_vignetting);

    let with_maker = db.resolve_coefficients(
        "Canon",
        "Canon EOS 60D",
        "Canon EF 28mm f/2.8 IS USM",
        28.0,
        Some(3.5),
    );
    assert_eq!(with_maker.matched_model, None);
    assert!(!with_maker.has_distortion);
    assert!(!with_maker.has_tca);
    assert!(!with_maker.has_vignetting);
}

#[test]
fn test_crop_factor_selection_for_duplicate_lens_entries() {
    let db = LensfunDatabase::new();

    // APS-C body (Canon EOS 60D, crop 1.62) selects the APS-C calibration entry (crop 1.613)
    let apsc = db.resolve_coefficients("Canon", "Canon EOS 60D", "EF28mm f/2.8", 28.0, Some(2.8));
    assert_eq!(apsc.matched_model.as_deref(), Some("Canon EF 28mm f/2.8"));
    assert!((apsc.distortion[0] - 0.007228).abs() < 1e-4);
    assert!(apsc.has_vignetting);

    // Full-frame body (Canon EOS 5D Mark IV, crop 1.0) selects the full-frame entry (crop 1.0)
    let ff = db.resolve_coefficients("Canon", "Canon EOS 5D Mark IV", "EF28mm f/2.8", 28.0, Some(2.8));
    assert_eq!(ff.matched_model.as_deref(), Some("Canon EF 28mm f/2.8"));
    assert!((ff.distortion[0] - 0.014).abs() < 1e-4);
}
