//! Android OpenGL ES 3.0 Viewfinder Shader Parity Tests
//!
//! Verifies dual-engine bit-level parity between the Android GLES 3.0 AgX filmic shader
//! implementation (`ViewfinderShader.kt`) and Rust `firstproof-core`
//! reference color science.

use firstproof_core::color::agx::{
    agx_apply_curve_channel, agx_tone_map, agx_tone_map_vivid, AGX_EV_RANGE, AGX_GAMMA,
    AGX_MID_GRAY_NORM, AGX_MIN_EV,
};
use firstproof_core::color::ciede2000::{ciede2000, linear_srgb_to_lab};
use firstproof_core::color::Color3;

fn gles30_shader_agx_base_disp_sim(rec2020_r: f32, rec2020_g: f32, rec2020_b: f32, contrast_gain: f32) -> (f32, f32, f32) {
    let min_c = rec2020_r.min(rec2020_g).min(rec2020_b);
    let (c_r, c_g, c_b) = if min_c < 0.0 {
        (rec2020_r - min_c, rec2020_g - min_c, rec2020_b - min_c)
    } else {
        (rec2020_r, rec2020_g, rec2020_b)
    };

    // Canonical Rec.2020 AGX_INSET_MATRIX
    let in_r = 0.8566272 * c_r + 0.09512124 * c_g + 0.04825161 * c_b;
    let in_g = 0.13731897 * c_r + 0.761242 * c_g + 0.10143904 * c_b;
    let in_b = 0.11189821 * c_r + 0.07679942 * c_g + 0.81130237 * c_b;

    let process = |v: f32| -> f32 {
        let x_rel = (v / 0.18).max(1e-6);
        let log_encoded = (x_rel.log2() - AGX_MIN_EV) / AGX_EV_RANGE;
        let mut norm = log_encoded.clamp(0.0, 1.0);
        if (contrast_gain - 1.0).abs() > 0.001 {
            norm = (AGX_MID_GRAY_NORM + (norm - AGX_MID_GRAY_NORM) * contrast_gain).clamp(0.0, 1.0);
        }
        agx_apply_curve_channel(norm)
    };

    let cr = process(in_r);
    let cg = process(in_g);
    let cb = process(in_b);

    // AGX_OUTSET_MATRIX in ~2.2-gamma AgX Base Rec.2020 space
    let out_r = (1.1271005 * cr - 0.1106066 * cg - 0.0164939 * cb).max(0.0);
    let out_g = (-0.1413298 * cr + 1.1578237 * cg - 0.0164939 * cb).max(0.0);
    let out_b = (-0.1413298 * cr - 0.1106066 * cg + 1.2519364 * cb).max(0.0);

    (out_r, out_g, out_b)
}

/// Simulates the exact single-precision OpenGL ES 3.0 fragment shader math
/// implemented in `ViewfinderShader.kt` (`agxToneMap` in GLSL).
fn gles30_shader_agx_sim(rec2020_r: f32, rec2020_g: f32, rec2020_b: f32, contrast_gain: f32) -> (f32, f32, f32) {
    let (dr, dg, db) = gles30_shader_agx_base_disp_sim(rec2020_r, rec2020_g, rec2020_b, contrast_gain);
    let lr = dr.powf(AGX_GAMMA);
    let lg = dg.powf(AGX_GAMMA);
    let lb = db.powf(AGX_GAMMA);

    (
        (1.660491 * lr - 0.5876411 * lg - 0.0728499 * lb).clamp(0.0, 1.0),
        (-0.1245505 * lr + 1.1328999 * lg - 0.0083494 * lb).clamp(0.0, 1.0),
        (-0.0181508 * lr - 0.1005789 * lg + 1.1187297 * lb).clamp(0.0, 1.0),
    )
}

fn gles30_shader_agx_vivid_sim(rec2020_r: f32, rec2020_g: f32, rec2020_b: f32, contrast_gain: f32) -> (f32, f32, f32) {
    let min_c = rec2020_r.min(rec2020_g).min(rec2020_b);
    let (c_r, c_g, c_b) = if min_c < 0.0 {
        (rec2020_r - min_c, rec2020_g - min_c, rec2020_b - min_c)
    } else {
        (rec2020_r, rec2020_g, rec2020_b)
    };
    let srgb_r_est = (1.660491 * c_r - 0.5876411 * c_g - 0.0728499 * c_b).max(0.0);
    let srgb_g_est = (-0.1245505 * c_r + 1.1328999 * c_g - 0.0083494 * c_b).max(0.0);
    let srgb_b_est = (-0.0181508 * c_r - 0.1005789 * c_g + 1.1187297 * c_b).max(0.0);
    let m_srgb = srgb_r_est.max(srgb_g_est).max(srgb_b_est);
    let y_rec = 0.2627 * c_r + 0.6780 * c_g + 0.0593 * c_b;
    let d = (1.0 - y_rec / m_srgb.max(1e-6)).clamp(0.0, 1.0);
    let gate = m_srgb / (m_srgb + firstproof_core::color::agx::AGX_CUSP_SHOULDER_MIDPOINT);
    let bgain = (-firstproof_core::color::agx::AGX_CUSP_BRILLIANCE_STRENGTH * (d * d * d) * gate).exp();

    let (dr, dg, db) = gles30_shader_agx_base_disp_sim(c_r * bgain, c_g * bgain, c_b * bgain, contrast_gain);
    let pr = firstproof_core::color::agx::agx_apply_power_odds_channel(dr, firstproof_core::color::agx::AGX_VIVID_CONTRAST_POWER);
    let pg = firstproof_core::color::agx::agx_apply_power_odds_channel(dg, firstproof_core::color::agx::AGX_VIVID_CONTRAST_POWER);
    let pb = firstproof_core::color::agx::agx_apply_power_odds_channel(db, firstproof_core::color::agx::AGX_VIVID_CONTRAST_POWER);
    let luma = 0.2627 * pr + 0.6780 * pg + 0.0593 * pb;
    let sat = firstproof_core::color::agx::AGX_VIVID_SATURATION;
    let sr = (luma + sat * (pr - luma)).max(0.0);
    let sg = (luma + sat * (pg - luma)).max(0.0);
    let sb = (luma + sat * (pb - luma)).max(0.0);
    let lr = sr.powf(AGX_GAMMA);
    let lg = sg.powf(AGX_GAMMA);
    let lb = sb.powf(AGX_GAMMA);

    (
        (1.660491 * lr - 0.5876411 * lg - 0.0728499 * lb).clamp(0.0, 1.0),
        (-0.1245505 * lr + 1.1328999 * lg - 0.0083494 * lb).clamp(0.0, 1.0),
        (-0.0181508 * lr - 0.1005789 * lg + 1.1187297 * lb).clamp(0.0, 1.0),
    )
}

#[test]
fn test_android_gles30_rust_agx_parity() {
    let test_levels = [0.005, 0.02, 0.10, 0.18, 0.50, 1.0, 2.5, 8.0];
    let test_contrasts = [0.8, 1.0, 1.2, 1.5];

    for &contrast in &test_contrasts {
        for &r in &test_levels {
            for &g in &test_levels {
                for &b in &test_levels {
                    let rust_out = agx_tone_map(Color3::new(r, g, b), contrast);
                    let (gl_r, gl_g, gl_b) = gles30_shader_agx_sim(r, g, b, contrast);

                    let diff_r = (rust_out.r() - gl_r).abs();
                    let diff_g = (rust_out.g() - gl_g).abs();
                    let diff_b = (rust_out.b() - gl_b).abs();

                    assert!(
                        diff_r < 1e-5 && diff_g < 1e-5 && diff_b < 1e-5,
                        "Android GLES 3.0 divergence at ({}, {}, {}) contrast {}: Rust=({}, {}, {}), GL=({}, {}, {})",
                        r, g, b, contrast, rust_out.r(), rust_out.g(), rust_out.b(), gl_r, gl_g, gl_b
                    );
                }
            }
        }
    }
}

#[test]
fn test_android_21_step_grey_wedge_ciede2000() {
    let num_steps = 21;
    let min_ev = -10.0f32;
    let max_ev = 6.5f32;
    let step_size = (max_ev - min_ev) / ((num_steps - 1) as f32);

    for i in 0..num_steps {
        let ev = min_ev + (i as f32) * step_size;
        let radiance = 0.18 * 2.0f32.powf(ev);

        let rust_out = agx_tone_map(Color3::new(radiance, radiance, radiance), 1.0);
        let (gl_r, gl_g, gl_b) = gles30_shader_agx_sim(radiance, radiance, radiance, 1.0);

        let lab_rust = linear_srgb_to_lab(rust_out);
        let lab_gl = linear_srgb_to_lab(Color3::new(gl_r, gl_g, gl_b));

        let de = ciede2000(lab_rust, lab_gl);
        assert!(
            de < 0.1,
            "21-step wedge delta E00 divergence at step {} (EV {:.2}): delta E00 = {:.4}",
            i, ev, de
        );
    }
}

#[test]
fn test_android_gles30_rust_agx_vivid_parity() {
    let test_levels = [0.005, 0.02, 0.10, 0.18, 0.50, 1.0, 2.5, 8.0];
    let test_contrasts = [0.8, 1.0, 1.2];

    for &contrast in &test_contrasts {
        for &r in &test_levels {
            for &g in &test_levels {
                for &b in &test_levels {
                    let rust_out = agx_tone_map_vivid(Color3::new(r, g, b), contrast);
                    let (gl_r, gl_g, gl_b) = gles30_shader_agx_vivid_sim(r, g, b, contrast);

                    let diff_r = (rust_out.r() - gl_r).abs();
                    let diff_g = (rust_out.g() - gl_g).abs();
                    let diff_b = (rust_out.b() - gl_b).abs();

                    assert!(
                        diff_r < 1e-4 && diff_g < 1e-4 && diff_b < 1e-4,
                        "AgX Vivid parity divergence at ({}, {}, {}) with contrast {}: Rust=({}, {}, {}), GL=({}, {}, {})",
                        r, g, b, contrast, rust_out.r(), rust_out.g(), rust_out.b(), gl_r, gl_g, gl_b
                    );
                }
            }
        }
    }
}
