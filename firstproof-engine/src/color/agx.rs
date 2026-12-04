//! AgX Filmic Tone Mapping Engine
//!
//! Implements Troy Sobotka's AgX color science architecture for scene-referred
//! Wide-Gamut (Linear Rec.2020) color rendering.
//!
//! AgX replaces naive per-channel digital clipping with photographic color reproduction:
//! 1. **Gamut Inset Matrix**: Pre-conditions Linear Rec.2020 primaries into the AgX inset
//!    working gamut to prevent out-of-gamut clipping and Abney effect hue shifts.
//! 2. **Log2 Exposure Normalization**: Normalizes dynamic range across 16.5 stops
//!    (-10.0 EV to +6.5 EV relative to 18% middle gray).
//! 3. **Sigmoidal Contrast Curve**: Smooth 6th-order polynomial S-curve with
//!    midtone pivot contrast adjustment.
//! 4. **Gamut Outset Matrix**: Restores chromaticity in ~2.2-gamma AgX Base Rec.2020 space
//!    (with optional ASC-CDL Punchy power/saturation look for `AgxVivid`).
//! 5. **Linearization & Terminal Gamut Mapping**: Applies 2.2 power decoding in Rec.2020
//!    followed by `REC2020_TO_LINEAR_SRGB` so downstream stages receive calibrated Linear sRGB.

use super::{Color3, Matrix3x3, REC2020_TO_LINEAR_SRGB};

/// Canonical AgX Inset Matrix for Wide-Gamut Linear Rec.2020 scene-referred colors
/// (Troy Sobotka / Blender 4.0 OpenColorIO `AgX Log` specification, row-major order).
pub const AGX_INSET_REC2020_MATRIX: Matrix3x3 = Matrix3x3([
    [0.8566272,  0.09512124, 0.04825161],
    [0.13731897, 0.761242,   0.10143904],
    [0.11189821, 0.07679942, 0.81130237],
]);

/// Default AgX Inset Matrix mapping Wide-Gamut Linear Rec.2020 into AgX Inset space.
pub const AGX_INSET_MATRIX: Matrix3x3 = AGX_INSET_REC2020_MATRIX;

/// Canonical AgX Outset Matrix (transforms curved ~2.2-gamma AgX space -> AgX Base Rec.2020, row-major order).
pub const AGX_OUTSET_MATRIX: Matrix3x3 = Matrix3x3([
    [ 1.1271005, -0.1106066, -0.0164939],
    [-0.1413298,  1.1578237, -0.0164939],
    [-0.1413298, -0.1106066,  1.2519364],
]);

/// Minimum log2 exposure value (-10.0 stops relative to 0.18 middle gray)
pub const AGX_MIN_EV: f32 = -10.0;

/// Maximum log2 exposure value (+6.5 stops relative to 0.18 middle gray)
pub const AGX_MAX_EV: f32 = 6.5;

/// Total dynamic range in EV stops (16.5 stops: 6.5 - (-10.0))
pub const AGX_EV_RANGE: f32 = 16.5;

/// Gamma linearization exponent for AgX display calibration
pub const AGX_GAMMA: f32 = 2.2;

/// Middle gray normalized point in log2 space: (log2(1.0) - AGX_MIN_EV) / AGX_EV_RANGE = 10.0 / 16.5
pub const AGX_MID_GRAY_NORM: f32 = 0.6060606;

/// Subtractive cusp brilliance optical density strength (`k < 4.0` guarantees strict radial monotonicity).
pub const AGX_CUSP_BRILLIANCE_STRENGTH: f32 = 0.8;

/// Michaelis-Menten sRGB highlight shoulder onset midpoint for cusp brilliance.
pub const AGX_CUSP_SHOULDER_MIDPOINT: f32 = 1.0;

/// Zone-V-anchored power-odds S-contrast exponent in ~2.2 display sRGB space (`f(0)=0, f(0.5)=0.5, f(1)=1`).
pub const AGX_VIVID_CONTRAST_POWER: f32 = 1.20;

/// Subtle display sRGB chroma restoration factor for `AgxVivid`.
pub const AGX_VIVID_SATURATION: f32 = 1.15;

/// Compresses out-of-gamut scene values to prevent negative numbers before log-encoding.
#[inline(always)]
pub fn agx_compress_gamut(c: Color3) -> Color3 {
    let min_c = c.r().min(c.g()).min(c.b());
    if min_c < 0.0 {
        Color3::new(c.r() - min_c, c.g() - min_c, c.b() - min_c)
    } else {
        c
    }
}

/// AgX reference analytical contrast curve (derived from Troy Sobotka reference AgX OCIO LUT).
/// Smooth continuous 6th-order polynomial with boundary anchoring:
/// P(0.0) = 0.0, P(1.0) = 1.0, and strict monotonicity (P'(x) > 0 for all x in [0, 1]).
#[inline(always)]
pub fn agx_apply_curve_channel(x: f32) -> f32 {
    let xc = x.clamp(0.0, 1.0);
    // Horner evaluation: (((((c6 * x + c5) * x + c4) * x + c3) * x + c2) * x + c1) * x
    let curved = (((((15.45672 * xc - 40.02792) * xc + 31.87076) * xc - 6.84882) * xc + 0.42860) * xc + 0.12066) * xc;
    curved.clamp(0.0, 1.0)
}

/// Compatibility alias for analytical contrast curve
#[inline(always)]
pub fn agx_contrast_approx(x: f32) -> f32 {
    agx_apply_curve_channel(x)
}

/// Evaluates canonical AgX Base in ~2.2-gamma display-encoded Rec.2020 space
/// (Inset -> Log2 -> Contrast Pivot -> 6th-order Sigmoid -> Outset).
#[inline(always)]
fn agx_base_rec2020_display(c: Color3, contrast_gain: f32) -> Color3 {
    let compressed = agx_compress_gamut(c);
    let inset = AGX_INSET_MATRIX.multiply_vector(compressed);

    let process_channel = |v: f32| -> f32 {
        let x_rel = (v / 0.18).max(1e-6);
        let log_encoded = (x_rel.log2() - AGX_MIN_EV) / AGX_EV_RANGE;
        let mut norm = log_encoded.clamp(0.0, 1.0);

        if (contrast_gain - 1.0).abs() > 0.001 {
            norm = (AGX_MID_GRAY_NORM + (norm - AGX_MID_GRAY_NORM) * contrast_gain).clamp(0.0, 1.0);
        }

        agx_apply_curve_channel(norm)
    };

    let curved = Color3::new(
        process_channel(inset.r()),
        process_channel(inset.g()),
        process_channel(inset.b()),
    );

    let outset = AGX_OUTSET_MATRIX.multiply_vector(curved);
    Color3::new(
        outset.r().max(0.0),
        outset.g().max(0.0),
        outset.b().max(0.0),
    )
}

/// Applies the canonical AgX Base filmic tone mapping operator to a Linear Rec.2020 color vector.
///
/// Returns a Linear sRGB color vector (values in range [0.0, 1.0]), ready for
/// downstream display encoding or 8-bit quantization upon export.
pub fn agx_tone_map(c: Color3, contrast_gain: f32) -> Color3 {
    let base_disp = agx_base_rec2020_display(c, contrast_gain);
    let rec2020_lin = Color3::new(
        base_disp.r().powf(AGX_GAMMA),
        base_disp.g().powf(AGX_GAMMA),
        base_disp.b().powf(AGX_GAMMA),
    );
    REC2020_TO_LINEAR_SRGB
        .multiply_vector(rec2020_lin)
        .clamp(0.0, 1.0)
}

#[inline(always)]
pub fn agx_apply_power_odds_channel(x: f32, power: f32) -> f32 {
    let xc = x.clamp(0.0, 1.0);
    let xp = xc.powf(power);
    let omp = (1.0 - xc).powf(power);
    xp / (xp + omp).max(1e-12)
}

/// Applies the First Proof AgX Vivid (Light-Touch Photographic Filmic Baseline) tone mapping operator.
///
/// Combines two first-principles color-science stages:
/// 1. **Pre-Tonescale Subtractive Cusp Brilliance** (Jed Smith `OpenDRT` / Beer-Lambert dye density):
///    Measures each color's display gamut cusp deficit `d = 1 - Y / M_srgb` purely from ITU-R
///    photopic luminance weights, applying a strictly monotonic (`f'(M) > 0` for all `k < 4`)
///    Michaelis-Menten highlight shoulder `exp(-0.8 * d^3 * M_srgb / (M_srgb + 1.00))` so
///    over-cusp sunlit reds retain natural vermilion warmth while midtones, yellows, foliage,
///    skies, and skin tones remain virtually untouched.
/// 2. **Canonical AgX Base + Gamut-Safe Zone-V Punchy Look**: Converts cleanly via canonical
///    `agx_tone_map` into Linear sRGB first (eliminating asymmetric Rec.2020->sRGB green clipping
///    that shifts vermilion toward magenta), then applies a gentle $C^\infty$ power-odds S-contrast
///    (`x^p / (x^p + (1 - x)^p)`, `p = 1.20`) and Rec.709 chroma (`sat = 1.15`) in ~2.2 display sRGB.
pub fn agx_tone_map_vivid(c: Color3, contrast_gain: f32) -> Color3 {
    let c_comp = agx_compress_gamut(c);
    let srgb_est = REC2020_TO_LINEAR_SRGB.multiply_vector(c_comp);
    let m_srgb = srgb_est.r().max(srgb_est.g()).max(srgb_est.b()).max(0.0);
    let y_rec = 0.2627 * c_comp.r() + 0.6780 * c_comp.g() + 0.0593 * c_comp.b();
    let d = (1.0 - y_rec / m_srgb.max(1e-6)).clamp(0.0, 1.0);
    let gate = m_srgb / (m_srgb + AGX_CUSP_SHOULDER_MIDPOINT);
    let brilliance_gain = (-AGX_CUSP_BRILLIANCE_STRENGTH * (d * d * d) * gate).exp();
    let c_sub = c_comp.scale(brilliance_gain);

    let srgb_lin = agx_tone_map(c_sub, contrast_gain);
    let inv_gamma = 1.0 / AGX_GAMMA;
    let disp_r = srgb_lin.r().max(0.0).powf(inv_gamma);
    let disp_g = srgb_lin.g().max(0.0).powf(inv_gamma);
    let disp_b = srgb_lin.b().max(0.0).powf(inv_gamma);

    let pr = agx_apply_power_odds_channel(disp_r, AGX_VIVID_CONTRAST_POWER);
    let pg = agx_apply_power_odds_channel(disp_g, AGX_VIVID_CONTRAST_POWER);
    let pb = agx_apply_power_odds_channel(disp_b, AGX_VIVID_CONTRAST_POWER);

    let luma = 0.2126 * pr + 0.7152 * pg + 0.0722 * pb;
    let sr = (luma + AGX_VIVID_SATURATION * (pr - luma)).clamp(0.0, 1.0);
    let sg = (luma + AGX_VIVID_SATURATION * (pg - luma)).clamp(0.0, 1.0);
    let sb = (luma + AGX_VIVID_SATURATION * (pb - luma)).clamp(0.0, 1.0);

    Color3::new(
        sr.powf(AGX_GAMMA),
        sg.powf(AGX_GAMMA),
        sb.powf(AGX_GAMMA),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_agx_neutral_gray_preservation() {
        // Neutral gray inputs must remain strictly neutral (R = G = B)
        for &gray in &[0.01, 0.05, 0.18, 0.5, 1.0, 4.0, 16.0] {
            let input = Color3::new(gray, gray, gray);
            let output = agx_tone_map(input, 1.0);
            
            assert!(
                (output.r() - output.g()).abs() < 1e-4,
                "R and G diverge on neutral input {}: R={}, G={}",
                gray, output.r(), output.g()
            );
            assert!(
                (output.g() - output.b()).abs() < 1e-4,
                "G and B diverge on neutral input {}: G={}, B={}",
                gray, output.g(), output.b()
            );
        }
    }

    #[test]
    fn test_agx_middle_gray_level() {
        // 0.18 linear mid-gray lands at normalized 10.0 / 16.5 = 0.60606, curve ~0.4988,
        // linearized with gamma 2.2 to ~0.2165 linear sRGB (display sRGB ~127/255).
        let mid_gray = Color3::new(0.18, 0.18, 0.18);
        let out = agx_tone_map(mid_gray, 1.0);
        assert!((out.r() - 0.2165).abs() < 0.005, "Mid gray unexpected value: {}", out.r());
    }

    #[test]
    fn test_agx_highlight_roll_off() {
        // High dynamic range values up to 16.0 should compress smoothly without NaN/overflow
        let specular = Color3::new(16.0, 16.0, 16.0);
        let out = agx_tone_map(specular, 1.0);
        assert!(out.r() <= 1.0 && out.r() >= 0.99, "Specular highlight didn't roll off near 1.0: {}", out.r());
    }

    #[test]
    fn test_agx_vivid_punchy_and_neutral_purity() {
        // 1. Neutral gray purity & Zone V calibration (~0.216 linear -> 128/255 sRGB)
        let gray = Color3::new(0.18, 0.18, 0.18);
        let out_vivid = agx_tone_map_vivid(gray, 1.0);
        assert!((out_vivid.r() - out_vivid.g()).abs() < 1e-4);
        assert!((out_vivid.g() - out_vivid.b()).abs() < 1e-4);
        assert!((out_vivid.r() - 0.2162).abs() < 0.005, "AgX Vivid broke Zone V mid-gray level: {}", out_vivid.r());

        // 2. Specular highlight roll-off
        let specular = Color3::new(16.0, 16.0, 16.0);
        let out_spec = agx_tone_map_vivid(specular, 1.0);
        assert!(out_spec.r() <= 1.0 && out_spec.r() >= 0.99);

        // 3. Sky blue azure shift
        let sky = Color3::new(0.20, 0.35, 0.70);
        let out_sky = agx_tone_map_vivid(sky, 1.0);
        let (h_sky, _, _) = crate::color::rgb_to_hsv(out_sky.r(), out_sky.g(), out_sky.b());
        assert!((200.0..=225.0).contains(&h_sky), "AgX Vivid sky blue hue did not shift to azure: {}", h_sky);

        // 4. Sunlit vermilion red (+2.5 EV above 0.18 mid-gray) rolls off gracefully without neon clip or chalky pink wash
        let vermilion_srgb = Color3::new(1.0, 0.08, 0.04);
        let vermilion_rec = crate::color::LINEAR_SRGB_TO_REC2020.multiply_vector(vermilion_srgb);
        let y_rec = 0.2627 * vermilion_rec.r() + 0.6780 * vermilion_rec.g() + 0.0593 * vermilion_rec.b();
        let sunlit_scale = (0.18 * 2.0f32.powf(2.5)) / y_rec;
        let sunlit_vermilion = vermilion_rec.scale(sunlit_scale);
        let out_red = agx_tone_map_vivid(sunlit_vermilion, 1.0);
        assert!(out_red.r() > 0.95, "Sunlit vermilion red channel too dark: {}", out_red.r());
        assert!(out_red.g() < 0.50 && out_red.b() < 0.35, "Sunlit vermilion washed out to chalky pink: {:?}", out_red);
        assert!(out_red.g() > out_red.b(), "Sunlit vermilion shifted magenta (G <= B): {:?}", out_red);

        // 5. Mid-exposure vermilion (0 EV) anti-magenta gamut-clip regression guard
        let mid_vermilion = vermilion_rec.scale(0.18 / y_rec);
        let out_mid_red = agx_tone_map_vivid(mid_vermilion, 1.0);
        assert!(out_mid_red.g() > out_mid_red.b(), "Mid-exposure vermilion shifted magenta (G <= B): {:?}", out_mid_red);
        assert!(out_mid_red.g() > 0.05, "Mid-exposure vermilion clipped green channel near zero: {:?}", out_mid_red);
    }
}
