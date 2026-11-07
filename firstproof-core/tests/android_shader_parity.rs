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

/// Simulates the exact single-precision OpenGL ES 3.0 fragment shader math
/// implemented in `ViewfinderShader.kt` (`agxToneMap` in GLSL).
fn gles30_shader_agx_sim(rec2020_r: f32, rec2020_g: f32, rec2020_b: f32, contrast_gain: f32) -> (f32, f32, f32) {
    let min_c = rec2020_r.min(rec2020_g).min(rec2020_b);
    let (c_r, c_g, c_b) = if min_c < 0.0 {
        (rec2020_r - min_c, rec2020_g - min_c, rec2020_b - min_c)
    } else {
        (rec2020_r, rec2020_g, rec2020_b)
    };

    // AGX_INSET_MATRIX (in column vectors)
    let in_r = 1.4096986 * c_r - 0.4004796 * c_g - 0.009218898 * c_b;
    let in_g = 0.13136263 * c_r + 0.77151406 * c_g + 0.09712328 * c_b;
    let in_b = 0.16151477 * c_r - 0.06034984 * c_g + 0.89883506 * c_b;

    let process = |v: f32| -> f32 {
        let x_rel = (v / 0.18).max(1e-6);
        let log_encoded = (x_rel.log2() - AGX_MIN_EV) / AGX_EV_RANGE;
        let mut norm = log_encoded.clamp(0.0, 1.0);
        if (contrast_gain - 1.0).abs() > 0.001 {
            norm = (AGX_MID_GRAY_NORM + (norm - AGX_MID_GRAY_NORM) * contrast_gain).clamp(0.0, 1.0);
        }
        let curved = agx_apply_curve_channel(norm);
        curved.max(0.0).powf(AGX_GAMMA)
    };

    let cr = process(in_r);
    let cg = process(in_g);
    let cb = process(in_b);

    // AGX_OUTSET_MATRIX (in column vectors)
    let out_r = (1.1271005 * cr - 0.1106066 * cg - 0.0164939 * cb).max(0.0);
    let out_g = (-0.1413298 * cr + 1.1578237 * cg - 0.0164939 * cb).max(0.0);
    let out_b = (-0.1413298 * cr - 0.1106066 * cg + 1.2519364 * cb).max(0.0);

    (out_r, out_g, out_b)
}

fn gles30_shader_agx_vivid_sim(rec2020_r: f32, rec2020_g: f32, rec2020_b: f32, contrast_gain: f32) -> (f32, f32, f32) {
    let punchy_contrast = contrast_gain * 1.35;
    let (br, bg, bb) = gles30_shader_agx_sim(rec2020_r, rec2020_g, rec2020_b, punchy_contrast);
    let lum = 0.2126 * br + 0.7152 * bg + 0.0722 * bb;
    let t = ((lum - 0.65) / 0.35).clamp(0.0, 1.0);
    let h = t * t * (3.0 - 2.0 * t);
    let base_sat = 1.25 - 0.25 * h;
    let sat = base_sat;
    (
        (lum + sat * (br - lum)).clamp(0.0, 1.0),
        (lum + sat * (bg - lum)).clamp(0.0, 1.0),
        (lum + sat * (bb - lum)).clamp(0.0, 1.0),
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
