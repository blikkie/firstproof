use std::ffi::OsString;
use std::path::{Path, PathBuf};

use firstproof_engine::{CurvePointRecord, EditSettings};

/// Chemical split-toning preset shared across desktop, web, and mobile clients.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SplitToningPreset {
    pub id: &'static str,
    pub name: &'static str,
    pub subtitle: &'static str,
    pub shadow_hue: f32,
    pub shadow_sat: f32,
    pub highlight_hue: f32,
    pub highlight_sat: f32,
    pub balance: f32,
}

pub const SPLIT_TONING_PRESETS: &[SplitToningPreset] = &[
    SplitToningPreset {
        id: "off",
        name: "Off",
        subtitle: "Neutral un-toned black and white or color print",
        shadow_hue: 215.0,
        shadow_sat: 0.0,
        highlight_hue: 45.0,
        highlight_sat: 0.0,
        balance: 0.0,
    },
    SplitToningPreset {
        id: "selenium_silver",
        name: "Selenium & Warm Silver",
        subtitle: "Cool plum-black shadow D-max with warm paper base highlights",
        shadow_hue: 235.0,
        shadow_sat: 28.0,
        highlight_hue: 45.0,
        highlight_sat: 16.0,
        balance: 10.0,
    },
    SplitToningPreset {
        id: "sulfide_sepia",
        name: "Sulfide Sepia",
        subtitle: "Traditional chemical sulfur toner with warm umber shadows",
        shadow_hue: 35.0,
        shadow_sat: 32.0,
        highlight_hue: 48.0,
        highlight_sat: 18.0,
        balance: -15.0,
    },
    SplitToningPreset {
        id: "cyanotype_gold",
        name: "Cyanotype & Gold",
        subtitle: "Historic Prussian blue shadows with pale protective gold highlights",
        shadow_hue: 210.0,
        shadow_sat: 36.0,
        highlight_hue: 50.0,
        highlight_sat: 14.0,
        balance: 20.0,
    },
    SplitToningPreset {
        id: "platinum_palladium",
        name: "Platinum / Palladium",
        subtitle: "Subtle cool shadow depth with luminous platinum highlight warmth",
        shadow_hue: 220.0,
        shadow_sat: 16.0,
        highlight_hue: 40.0,
        highlight_sat: 22.0,
        balance: 5.0,
    },
    SplitToningPreset {
        id: "photographic_print",
        name: "Photographic Print Stock",
        subtitle: "Classic photochemical print stock with teal-cyan shadow bias and amber sun",
        shadow_hue: 195.0,
        shadow_sat: 22.0,
        highlight_hue: 42.0,
        highlight_sat: 16.0,
        balance: 0.0,
    },
];

/// Cascading toggle state rule: disabling soft proof clears gamut warning;
/// enabling gamut warning enables soft proof.
pub fn resolve_soft_proof_toggles(
    current_proof: bool,
    current_gamut: bool,
    next_value: bool,
    is_gamut_toggle: bool,
) -> (bool, bool) {
    if is_gamut_toggle {
        (if next_value { true } else { current_proof }, next_value)
    } else {
        (next_value, if next_value { current_gamut } else { false })
    }
}

/// Converts pointer coordinates inside a `w × h` color wheel into `(hue_deg, sat_pct)`.
///
/// `clockwise == false` matches Cairo's counter-clockwise math (`dy = cy - y`);
/// `clockwise == true` matches SwiftUI's `AngularGradient` (`dy = y - cy`).
pub fn wheel_xy_to_hue_sat_with_options(
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    inset_px: f64,
    clockwise: bool,
) -> (f32, f32) {
    let cx = w * 0.5;
    let cy = h * 0.5;
    let radius = (w.min(h) * 0.5 - inset_px).max(1.0);
    let dx = x - cx;
    let dy = if clockwise { y - cy } else { cy - y };
    let dist = (dx * dx + dy * dy).sqrt().min(radius);
    let sat = ((dist / radius) * 100.0).clamp(0.0, 100.0) as f32;
    let mut deg = dy.atan2(dx).to_degrees();
    if deg < 0.0 {
        deg += 360.0;
    }
    (deg as f32, sat)
}

/// Converts pointer coordinates inside a `w × h` color wheel into `(hue_deg, sat_pct)`.
pub fn wheel_xy_to_hue_sat(x: f64, y: f64, w: f64, h: f64) -> (f32, f32) {
    wheel_xy_to_hue_sat_with_options(x, y, w, h, 5.0, false)
}

/// Converts `(hue_deg, sat_pct)` into canvas `(x, y)` coordinates inside a `w × h` color wheel.
///
/// `clockwise == false` matches Cairo's counter-clockwise math (`cy - r * sin`);
/// `clockwise == true` matches SwiftUI's `AngularGradient` (`cy + r * sin`).
pub fn hue_sat_to_wheel_xy_with_options(
    hue: f32,
    sat: f32,
    w: f64,
    h: f64,
    inset_px: f64,
    clockwise: bool,
) -> (f64, f64) {
    let cx = w * 0.5;
    let cy = h * 0.5;
    let radius = (w.min(h) * 0.5 - inset_px).max(1.0);
    let r = (sat.clamp(0.0, 100.0) as f64 / 100.0) * radius;
    let rad = (hue as f64).to_radians();
    let py = if clockwise {
        cy + r * rad.sin()
    } else {
        cy - r * rad.sin()
    };
    (cx + r * rad.cos(), py)
}

/// Converts `(hue_deg, sat_pct)` into canvas `(x, y)` coordinates inside a `w × h` color wheel.
pub fn hue_sat_to_wheel_xy(hue: f32, sat: f32, w: f64, h: f64) -> (f64, f64) {
    hue_sat_to_wheel_xy_with_options(hue, sat, w, h, 5.0, false)
}

/// Finds the closest tone-curve control point within `radius_px` of `(px, py)`.
pub fn hit_test_curve_point(
    pts: &[CurvePointRecord],
    px: f64,
    py: f64,
    w: f64,
    h: f64,
    radius_px: f64,
) -> Option<usize> {
    let mut best: Option<(usize, f64)> = None;
    let max_d2 = radius_px * radius_px;
    for (idx, pt) in pts.iter().enumerate() {
        let cx = pt.x as f64 * w;
        let cy = (1.0 - pt.y as f64) * h;
        let dx = px - cx;
        let dy = py - cy;
        let d2 = dx * dx + dy * dy;
        if d2 <= max_d2 && best.is_none_or(|(_, bd2)| d2 < bd2) {
            best = Some((idx, d2));
        }
    }
    best.map(|(i, _)| i)
}

/// Inserts an interior tone-curve control point sorted by `x`, returning its inserted index.
pub fn insert_curve_point(pts: &mut Vec<CurvePointRecord>, pt: CurvePointRecord) -> usize {
    let clamped = CurvePointRecord {
        x: pt.x.clamp(0.01, 0.99),
        y: pt.y.clamp(0.0, 1.0),
    };
    let idx = pts.partition_point(|p| p.x < clamped.x);
    let safe_idx = idx.clamp(1, pts.len().saturating_sub(1).max(1));
    if safe_idx >= pts.len() {
        pts.push(clamped);
        pts.len() - 1
    } else {
        pts.insert(safe_idx, clamped);
        safe_idx
    }
}

/// Moves a tone-curve point while keeping endpoints pinned in `x` and interior points strictly ordered.
pub fn move_curve_point(pts: &mut [CurvePointRecord], idx: usize, nx: f32, ny: f32) {
    if idx >= pts.len() {
        return;
    }
    let y = ny.clamp(0.0, 1.0);
    if idx == 0 {
        pts[0].x = 0.0;
        pts[0].y = y;
    } else if idx + 1 == pts.len() {
        pts[idx].x = 1.0;
        pts[idx].y = y;
    } else {
        let min_x = pts[idx - 1].x + 0.01;
        let max_x = pts[idx + 1].x - 0.01;
        pts[idx].x = nx.clamp(min_x, max_x.max(min_x));
        pts[idx].y = y;
    }
}

/// Removes an interior tone-curve point; refuses to remove the black or white endpoint.
pub fn remove_curve_point(pts: &mut Vec<CurvePointRecord>, idx: usize) -> bool {
    if idx == 0 || idx + 1 >= pts.len() {
        return false;
    }
    pts.remove(idx);
    true
}

/// Deletes an interior tone-curve point or resets the black/white endpoint back to `(0, 0)` / `(1, 1)`.
pub fn delete_or_reset_curve_point(pts: &mut Vec<CurvePointRecord>, idx: usize) -> bool {
    if idx >= pts.len() {
        return false;
    }
    if idx == 0 {
        pts[0] = CurvePointRecord { x: 0.0, y: 0.0 };
    } else if idx + 1 == pts.len() {
        let last = pts.len() - 1;
        pts[last] = CurvePointRecord { x: 1.0, y: 1.0 };
    } else {
        pts.remove(idx);
    }
    true
}

/// Maps normalized horizontal fraction `[0.0, 1.0]` across `-8.0 EV`..`+4.0 EV` into an Ansel Adams Zone readout.
pub fn ev_zone_readout(frac: f64) -> (&'static str, String, &'static str) {
    let ev = -8.0 + frac.clamp(0.0, 1.0) * 12.0;
    let ev_str = if ev >= 0.0 {
        format!("+{ev:.1} EV")
    } else {
        format!("{ev:.1} EV")
    };
    let (zone, desc) = if ev < -4.5 {
        ("Zone 0", "Shadow Floor")
    } else if ev < -3.5 {
        ("Zone I", "Near Black")
    } else if ev < -2.5 {
        ("Zone II", "Deep Shadow")
    } else if ev < -1.5 {
        ("Zone III", "Textured Shadow")
    } else if ev < -0.5 {
        ("Zone IV", "Open Shadow")
    } else if ev < 0.5 {
        ("Zone V", "18% Middle Grey")
    } else if ev < 1.5 {
        ("Zone VI", "Average Skin")
    } else if ev < 2.5 {
        ("Zone VII", "Textured Highlight")
    } else if ev < 3.5 {
        ("Zone VIII", "AgX Shoulder")
    } else {
        ("Zone IX+", "Specular Peak")
    };
    (zone, ev_str, desc)
}

/// Computes centered aspect-preserving `(x, y, draw_w, draw_h)` inside `(page_w, page_h)`.
pub fn compute_print_fit_rect(
    page_w: f64,
    page_h: f64,
    img_w: u32,
    img_h: u32,
) -> (f64, f64, f64, f64) {
    let pw = page_w.max(1.0);
    let ph = page_h.max(1.0);
    let iw = img_w.max(1) as f64;
    let ih = img_h.max(1) as f64;
    let scale = (pw / iw).min(ph / ih);
    let draw_w = iw * scale;
    let draw_h = ih * scale;
    let x = (pw - draw_w) * 0.5;
    let y = (ph - draw_h) * 0.5;
    (x, y, draw_w, draw_h)
}

/// Determines effective print orientation after applying active crop fractions and 90°/270° rotation.
pub fn is_landscape_after_edits(width: u32, height: u32, edits: &EditSettings) -> bool {
    let cw = (edits.crop_right - edits.crop_left).clamp(0.01, 1.0) as f64;
    let ch = (edits.crop_bottom - edits.crop_top).clamp(0.01, 1.0) as f64;
    let mut eff_w = (width.max(1) as f64) * cw;
    let mut eff_h = (height.max(1) as f64) * ch;
    if edits.rotation.rem_euclid(180) == 90 {
        std::mem::swap(&mut eff_w, &mut eff_h);
    }
    eff_w >= eff_h
}

/// Suggests a stem-based PDF output basename (without `.pdf` extension) for single or batch prints.
pub fn suggest_print_pdf_basename(paths: &[PathBuf]) -> String {
    let raw_stem = paths
        .first()
        .and_then(|p| p.file_stem())
        .and_then(|s| s.to_str())
        .map(|s| s.trim().replace(['/', '\\'], "_"))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "firstproof_print".to_string());
    if paths.len() <= 1 {
        raw_stem
    } else {
        format!("{raw_stem}_{}_photos", paths.len())
    }
}

/// Builds the full suggested `.pdf` output path inside `default_dir` for single or batch prints.
pub fn suggest_print_pdf_path(default_dir: &Path, paths: &[PathBuf]) -> PathBuf {
    default_dir.join(format!("{}.pdf", suggest_print_pdf_basename(paths)))
}

/// Ensures `path` ends with `.pdf` without clobbering dotted photo stems like `2026.05.shoot`.
pub fn ensure_pdf_extension(path: PathBuf) -> PathBuf {
    let has_pdf = path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("pdf"));
    if has_pdf {
        return path;
    }
    let mut raw: OsString = path.into_os_string();
    raw.push(".pdf");
    PathBuf::from(raw)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wheel_xy_and_hue_sat_roundtrip() {
        let (x, y) = hue_sat_to_wheel_xy(135.0, 60.0, 120.0, 120.0);
        let (h, s) = wheel_xy_to_hue_sat(x, y, 120.0, 120.0);
        assert!((h - 135.0).abs() < 0.25);
        assert!((s - 60.0).abs() < 0.25);

        let (_h_clamped, s_clamped) = wheel_xy_to_hue_sat(400.0, 400.0, 120.0, 120.0);
        assert!((s_clamped - 100.0).abs() < 1e-4);
        assert_eq!(SPLIT_TONING_PRESETS.len(), 6);

        // SwiftUI clockwise coordinate system (inset 6px)
        let (cx, cy) = hue_sat_to_wheel_xy_with_options(90.0, 50.0, 120.0, 120.0, 6.0, true);
        assert!(cy > 60.0, "90° clockwise sits below center in screen coordinates");
        let (ch, cs) = wheel_xy_to_hue_sat_with_options(cx, cy, 120.0, 120.0, 6.0, true);
        assert!((ch - 90.0).abs() < 0.25);
        assert!((cs - 50.0).abs() < 0.25);
    }

    #[test]
    fn curve_point_insert_move_and_remove_invariants() {
        let mut pts = vec![
            CurvePointRecord { x: 0.0, y: 0.0 },
            CurvePointRecord { x: 1.0, y: 1.0 },
        ];
        let idx = insert_curve_point(&mut pts, CurvePointRecord { x: 0.4, y: 0.3 });
        assert_eq!(idx, 1);
        assert_eq!(pts.len(), 3);

        move_curve_point(&mut pts, 0, 0.3, 0.12);
        assert_eq!(pts[0].x, 0.0);
        assert!((pts[0].y - 0.12).abs() < 1e-5);

        move_curve_point(&mut pts, 1, 1.5, 0.8);
        assert!(pts[1].x <= 0.99 + 1e-5);
        assert!((pts[1].y - 0.8).abs() < 1e-5);

        assert_eq!(hit_test_curve_point(&pts, 200.0, 0.0, 200.0, 200.0, 12.0), Some(2));
        assert!(!remove_curve_point(&mut pts, 0));
        assert!(!remove_curve_point(&mut pts, 2));
        assert!(remove_curve_point(&mut pts, 1));
        assert_eq!(pts.len(), 2);

        // delete_or_reset resets endpoints and removes interior points
        pts = vec![
            CurvePointRecord { x: 0.0, y: 0.2 },
            CurvePointRecord { x: 0.5, y: 0.6 },
            CurvePointRecord { x: 1.0, y: 0.85 },
        ];
        assert!(!delete_or_reset_curve_point(&mut pts, 5));
        assert!(delete_or_reset_curve_point(&mut pts, 0));
        assert_eq!(pts[0], CurvePointRecord { x: 0.0, y: 0.0 });
        assert!(delete_or_reset_curve_point(&mut pts, 2));
        assert_eq!(pts[2], CurvePointRecord { x: 1.0, y: 1.0 });
        assert!(delete_or_reset_curve_point(&mut pts, 1));
        assert_eq!(pts.len(), 2);
    }

    #[test]
    fn ev_zone_readout_maps_extremes_and_middle_grey() {
        let (z_low, ev_low, _) = ev_zone_readout(0.0);
        assert_eq!(z_low, "Zone 0");
        assert_eq!(ev_low, "-8.0 EV");

        let (z_mid, ev_mid, desc_mid) = ev_zone_readout(8.0 / 12.0);
        assert_eq!(z_mid, "Zone V");
        assert_eq!(ev_mid, "+0.0 EV");
        assert_eq!(desc_mid, "18% Middle Grey");

        let (z_hi, ev_hi, _) = ev_zone_readout(1.0);
        assert_eq!(z_hi, "Zone IX+");
        assert_eq!(ev_hi, "+4.0 EV");
    }

    #[test]
    fn print_fit_orientation_and_pdf_naming() {
        let (x, y, w, h) = compute_print_fit_rect(600.0, 800.0, 3000, 2000);
        assert!((w - 600.0).abs() < 1e-6);
        assert!((h - 400.0).abs() < 1e-6);
        assert!((x - 0.0).abs() < 1e-6);
        assert!((y - 200.0).abs() < 1e-6);

        let mut rotated = EditSettings::default();
        assert!(is_landscape_after_edits(6000, 4000, &rotated));
        rotated.rotation = 90;
        assert!(!is_landscape_after_edits(6000, 4000, &rotated));

        let mut cropped = EditSettings::default();
        cropped.crop_left = 0.25;
        cropped.crop_right = 0.65;
        assert!(!is_landscape_after_edits(6000, 4000, &cropped));

        assert_eq!(suggest_print_pdf_basename(&[]), "firstproof_print");
        assert_eq!(
            suggest_print_pdf_basename(&[PathBuf::from("/photos/DSC01234.ARW")]),
            "DSC01234"
        );
        assert_eq!(
            suggest_print_pdf_basename(&[
                PathBuf::from("/photos/DSC01234.ARW"),
                PathBuf::from("/photos/DSC01235.ARW"),
            ]),
            "DSC01234_2_photos"
        );
        assert_eq!(
            suggest_print_pdf_path(Path::new("/tmp"), &[PathBuf::from("/photos/My Shot.DNG")]),
            PathBuf::from("/tmp/My Shot.pdf")
        );
        assert_eq!(
            ensure_pdf_extension(PathBuf::from("/tmp/2026.05.shoot")),
            PathBuf::from("/tmp/2026.05.shoot.pdf")
        );
        assert_eq!(
            ensure_pdf_extension(PathBuf::from("/tmp/OUT.PDF")),
            PathBuf::from("/tmp/OUT.PDF")
        );
    }

    #[test]
    fn split_toning_presets_and_soft_proof_toggles() {
        assert_eq!(SPLIT_TONING_PRESETS.len(), 6);
        assert_eq!(SPLIT_TONING_PRESETS[0].id, "off");
        let mut seen = std::collections::HashSet::new();
        for preset in SPLIT_TONING_PRESETS {
            assert!(!preset.id.is_empty());
            assert!(!preset.name.is_empty());
            assert!(!preset.subtitle.is_empty());
            assert!(seen.insert(preset.id), "duplicate preset id {}", preset.id);
        }

        // Turning soft proof off clears gamut warning; turning it on preserves gamut warning.
        assert_eq!(resolve_soft_proof_toggles(true, true, false, false), (false, false));
        assert_eq!(resolve_soft_proof_toggles(false, false, true, false), (true, false));
        // Turning gamut warning on enables soft proof; turning it off keeps soft proof as-is.
        assert_eq!(resolve_soft_proof_toggles(false, false, true, true), (true, true));
        assert_eq!(resolve_soft_proof_toggles(true, true, false, true), (true, false));
    }
}
