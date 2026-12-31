//! Automatic White Balance Estimation & Eyedropper Inversion
//!
//! Uses convex-hull-preserving joint luminance weighting (`w_i = Y_i^2`) in Linear Rec.2020 so
//! mixed-lighting scenes cannot synthesize phantom off-locus illuminants, combined with CIE
//! partial chromatic adaptation strictly for Auto-WB. Eyedropper sampling remains undamped.

use super::{f16_to_f32, AutoWhiteBalanceResult};

/// Partial chromatic adaptation factor `D` along the Planckian mired axis (CIECAT02/CAM16).
pub const AUTO_WB_TEMP_ADAPTATION: f64 = 0.65;

/// Conservative damping factor for off-locus green/magenta tint shifts in Auto-WB.
/// Natural illuminants sit near the Planckian locus (`D_uv ≈ 0`); colored surfaces bias tint.
pub const AUTO_WB_TINT_ADAPTATION: f64 = 0.35;

/// Applies partial chromatic adaptation damping strictly to Auto-WB outputs.
/// Smooth and strictly monotonic in mired / tint space while preserving `(5500 K, 0)` exactly.
fn damp_auto_white_balance(raw: AutoWhiteBalanceResult) -> AutoWhiteBalanceResult {
    const REF_MIRED: f64 = 1_000_000.0 / 5500.0;
    let raw_mired = 1_000_000.0 / (raw.temperature as f64).clamp(2000.0, 20000.0);
    let damped_mired = REF_MIRED + AUTO_WB_TEMP_ADAPTATION * (raw_mired - REF_MIRED);
    let damped_temp = ((1_000_000.0 / damped_mired).clamp(2000.0, 20000.0) / 50.0).round() * 50.0;
    let damped_tint = ((raw.tint as f64) * AUTO_WB_TINT_ADAPTATION)
        .clamp(-200.0, 200.0)
        .round();
    AutoWhiteBalanceResult {
        temperature: damped_temp as f32,
        tint: damped_tint as f32,
    }
}

struct LuminanceWeightedWbAcc {
    r_sum: f64,
    g_sum: f64,
    b_sum: f64,
    w_sum: f64,
    count: usize,
}

impl LuminanceWeightedWbAcc {
    fn new() -> Self {
        Self {
            r_sum: 0.0,
            g_sum: 0.0,
            b_sum: 0.0,
            w_sum: 0.0,
            count: 0,
        }
    }

    #[inline]
    fn push(&mut self, r: f32, g: f32, b: f32, max_channel: f32) {
        if !r.is_finite() || !g.is_finite() || !b.is_finite() {
            return;
        }
        let y = 0.2627 * r + 0.6780 * g + 0.0593 * b;
        if (0.02..=0.85).contains(&y)
            && r > 0.0
            && g > 0.0
            && b > 0.0
            && r <= max_channel
            && g <= max_channel
            && b <= max_channel
        {
            // Joint scalar weight keeps the estimated illuminant inside the convex hull of
            // observed scene pixels, preventing mixed warm/cool scenes from inventing magenta.
            let wt = (y as f64) * (y as f64);
            self.r_sum += wt * r as f64;
            self.g_sum += wt * g as f64;
            self.b_sum += wt * b as f64;
            self.w_sum += wt;
            self.count += 1;
        }
    }

    fn finish(self) -> AutoWhiteBalanceResult {
        if self.count == 0 || self.w_sum <= 1e-12 {
            return AutoWhiteBalanceResult {
                temperature: 5500.0,
                tint: 0.0,
            };
        }
        let er = (self.r_sum / self.w_sum) as f32;
        let eg = (self.g_sum / self.w_sum) as f32;
        let eb = (self.b_sum / self.w_sum) as f32;
        let raw = calculate_white_balance_from_sample(er, eg, eb);
        damp_auto_white_balance(raw)
    }
}

fn estimate_auto_white_balance<F>(pixel_count: usize, mut read_rgb: F) -> AutoWhiteBalanceResult
where
    F: FnMut(usize) -> (f32, f32, f32),
{
    if pixel_count == 0 {
        return AutoWhiteBalanceResult {
            temperature: 5500.0,
            tint: 0.0,
        };
    }
    let step = (pixel_count / 10_000).max(1);
    let mut primary = LuminanceWeightedWbAcc::new();
    for i in (0..pixel_count).step_by(step) {
        let (r, g, b) = read_rgb(i);
        primary.push(r, g, b, 0.90);
    }
    if primary.count > 50 {
        return primary.finish();
    }
    let mut fallback = LuminanceWeightedWbAcc::new();
    for i in (0..pixel_count).step_by(step) {
        let (r, g, b) = read_rgb(i);
        fallback.push(r, g, b, f32::INFINITY);
    }
    fallback.finish()
}

/// Computes joint luminance-weighted Auto-WB with partial chromatic adaptation from a 16-bit
/// half-float RGBA slice in Linear Rec.2020 space.
pub fn compute_auto_white_balance_from_u16_slice(
    width: u32,
    height: u32,
    data: &[u16],
) -> AutoWhiteBalanceResult {
    let pixel_count = (width as usize).saturating_mul(height as usize);
    if pixel_count == 0 || data.len() < pixel_count.saturating_mul(4) {
        return AutoWhiteBalanceResult {
            temperature: 5500.0,
            tint: 0.0,
        };
    }
    estimate_auto_white_balance(pixel_count, |i| {
        let off = i * 4;
        (
            f16_to_f32(data[off]),
            f16_to_f32(data[off + 1]),
            f16_to_f32(data[off + 2]),
        )
    })
}

/// Computes joint luminance-weighted Auto-WB with partial chromatic adaptation from a
/// little-endian 16-bit half-float RGBA byte buffer in Linear Rec.2020 space.
pub fn compute_auto_white_balance_from_f16_buffer(
    width: u32,
    height: u32,
    data: &[u8],
) -> AutoWhiteBalanceResult {
    let pixel_count = (width as usize).saturating_mul(height as usize);
    if pixel_count == 0 || data.len() < pixel_count.saturating_mul(8) {
        return AutoWhiteBalanceResult {
            temperature: 5500.0,
            tint: 0.0,
        };
    }
    estimate_auto_white_balance(pixel_count, |i| {
        let off = i * 8;
        let r = f16_to_f32(u16::from_le_bytes([data[off], data[off + 1]]));
        let g = f16_to_f32(u16::from_le_bytes([data[off + 2], data[off + 3]]));
        let b = f16_to_f32(u16::from_le_bytes([data[off + 4], data[off + 5]]));
        (r, g, b)
    })
}

/// Computes joint luminance-weighted Auto-WB with partial chromatic adaptation from a packed
/// `f32` RGB slice in Linear Rec.2020 space.
pub fn compute_auto_white_balance_from_rgb_f32_slice(
    width: u32,
    height: u32,
    data: &[f32],
) -> AutoWhiteBalanceResult {
    let pixel_count = (width as usize).saturating_mul(height as usize);
    if pixel_count == 0 || data.len() < pixel_count.saturating_mul(3) {
        return AutoWhiteBalanceResult {
            temperature: 5500.0,
            tint: 0.0,
        };
    }
    estimate_auto_white_balance(pixel_count, |i| {
        let off = i * 3;
        (data[off], data[off + 1], data[off + 2])
    })
}

/// Computes White Balance (Kelvin & Tint) from an averaged RGB reflectance sample in Linear
/// Rec.2020 by solving the exact coupled inverse of `darkroom.wgsl`:
/// `rScale = s + 0.5*t`, `gScale = 1 - t`, `bScale = 1/s + 0.5*t`
/// where `s = (temp / 5500)^0.75` and `t = tint * 0.002`.
pub fn calculate_white_balance_from_sample(r: f32, g: f32, b: f32) -> AutoWhiteBalanceResult {
    if r <= 1e-5 || g <= 1e-5 || b <= 1e-5 || !r.is_finite() || !g.is_finite() || !b.is_finite() {
        return AutoWhiteBalanceResult {
            temperature: 5500.0,
            tint: 0.0,
        };
    }

    let rf = r as f64;
    let gf = g as f64;
    let bf = b as f64;

    // r*(g + 0.5*b)*s^2 + 0.5*g*(r - b)*s - b*(g + 0.5*r) = 0
    let a = rf * (gf + 0.5 * bf);
    let b_coeff = 0.5 * gf * (rf - bf);
    let c = -bf * (gf + 0.5 * rf);
    let disc = (b_coeff * b_coeff - 4.0 * a * c).max(0.0);
    let s = ((-b_coeff + disc.sqrt()) / (2.0 * a)).max(1e-4);

    let temp_norm = s.powf(4.0 / 3.0);
    let target_temp = ((5500.0 * temp_norm).clamp(2000.0, 20000.0) / 50.0).round() * 50.0;

    // Solve tint using the clamped/rounded scale factor that darkroom.wgsl actually applies.
    let s_clamped = (target_temp / 5500.0).powf(0.75);
    let tint_factor = (gf - 0.5 * (rf * s_clamped + bf / s_clamped)) / (gf + 0.25 * (rf + bf));
    let target_tint = (tint_factor / 0.002).clamp(-200.0, 200.0).round();

    AutoWhiteBalanceResult {
        temperature: target_temp as f32,
        tint: target_tint as f32,
    }
}

/// Maps a relative Linear Rec.2020 white-balance result into the photo's camera Kelvin/Tint domain.
///
/// Pre-balanced RAW frames apply WB relative to `as_shot_temperature` / `as_shot_tint` in
/// `darkroom.wgsl`, so relative shifts must be composed against As-Shot rather than replacing it.
pub fn map_wb_to_camera_domain(
    wb: AutoWhiteBalanceResult,
    is_linear_raw: bool,
    as_shot_temp: f32,
    as_shot_tint: f32,
) -> AutoWhiteBalanceResult {
    let temp_spec = crate::schema::slider_spec(crate::schema::AdjustmentId::Temperature);
    let tint_spec = crate::schema::slider_spec(crate::schema::AdjustmentId::Tint);
    let (temp, tint) = if is_linear_raw && as_shot_temp > 1000.0 {
        (as_shot_temp * (wb.temperature / 5500.0), as_shot_tint + wb.tint)
    } else {
        (wb.temperature, wb.tint)
    };
    AutoWhiteBalanceResult {
        temperature: temp.clamp(temp_spec.min as f32, temp_spec.max as f32),
        tint: tint.clamp(tint_spec.min as f32, tint_spec.max as f32),
    }
}

fn patch_center_xy(width: u32, height: u32, u: f64, v: f64) -> Option<(isize, isize)> {
    if width == 0 || height == 0 {
        return None;
    }
    let w = width as isize;
    let h = height as isize;
    let cx = (u.clamp(0.0, 1.0) * (w - 1) as f64).round() as isize;
    let cy = (v.clamp(0.0, 1.0) * (h - 1) as f64).round() as isize;
    Some((cx, cy))
}

/// Samples a clamped 3x3 pixel patch at normalized UV `[0.0, 1.0]` from Linear Rec.2020 `RGBA16F`
/// half-floats and returns the relative white-balance estimate.
pub fn sample_wb_from_f16_uv(
    width: u32,
    height: u32,
    rgba16f: &[u16],
    u: f64,
    v: f64,
) -> Option<AutoWhiteBalanceResult> {
    let (cx, cy) = patch_center_xy(width, height, u, v)?;
    let w = width as isize;
    let h = height as isize;
    let mut sum_r = 0.0f32;
    let mut sum_g = 0.0f32;
    let mut sum_b = 0.0f32;
    let mut count = 0.0f32;
    for dy in -1..=1 {
        for dx in -1..=1 {
            let x = (cx + dx).clamp(0, w - 1) as usize;
            let y = (cy + dy).clamp(0, h - 1) as usize;
            let off = (y * width as usize + x) * 4;
            if off + 2 < rgba16f.len() {
                sum_r += f16_to_f32(rgba16f[off]);
                sum_g += f16_to_f32(rgba16f[off + 1]);
                sum_b += f16_to_f32(rgba16f[off + 2]);
                count += 1.0;
            }
        }
    }
    (count > 0.0)
        .then(|| calculate_white_balance_from_sample(sum_r / count, sum_g / count, sum_b / count))
}

/// Samples a clamped 3x3 pixel patch at normalized UV `[0.0, 1.0]` from little-endian
/// Linear Rec.2020 `RGBA16F` bytes (`width * height * 8`).
pub fn sample_wb_from_f16_bytes_uv(
    width: u32,
    height: u32,
    rgba16f_bytes: &[u8],
    u: f64,
    v: f64,
) -> Option<AutoWhiteBalanceResult> {
    let (cx, cy) = patch_center_xy(width, height, u, v)?;
    let w = width as isize;
    let h = height as isize;
    let mut sum_r = 0.0f32;
    let mut sum_g = 0.0f32;
    let mut sum_b = 0.0f32;
    let mut count = 0.0f32;
    for dy in -1..=1 {
        for dx in -1..=1 {
            let x = (cx + dx).clamp(0, w - 1) as usize;
            let y = (cy + dy).clamp(0, h - 1) as usize;
            let off = (y * width as usize + x) * 8;
            if off + 6 <= rgba16f_bytes.len() {
                let r16 = u16::from_le_bytes([rgba16f_bytes[off], rgba16f_bytes[off + 1]]);
                let g16 = u16::from_le_bytes([rgba16f_bytes[off + 2], rgba16f_bytes[off + 3]]);
                let b16 = u16::from_le_bytes([rgba16f_bytes[off + 4], rgba16f_bytes[off + 5]]);
                sum_r += f16_to_f32(r16);
                sum_g += f16_to_f32(g16);
                sum_b += f16_to_f32(b16);
                count += 1.0;
            }
        }
    }
    (count > 0.0)
        .then(|| calculate_white_balance_from_sample(sum_r / count, sum_g / count, sum_b / count))
}

/// Samples a clamped 3x3 pixel patch at normalized UV `[0.0, 1.0]` from gamma-encoded sRGB
/// `RGBA8` bytes, linearizes and converts to Linear Rec.2020 (matching `darkroom.wgsl`), and
/// returns the white-balance estimate.
pub fn sample_wb_from_srgb8_uv(
    width: u32,
    height: u32,
    rgba8: &[u8],
    u: f64,
    v: f64,
) -> Option<AutoWhiteBalanceResult> {
    let (cx, cy) = patch_center_xy(width, height, u, v)?;
    let w = width as isize;
    let h = height as isize;
    let mut sum_r = 0.0f32;
    let mut sum_g = 0.0f32;
    let mut sum_b = 0.0f32;
    let mut count = 0.0f32;
    for dy in -1..=1 {
        for dx in -1..=1 {
            let x = (cx + dx).clamp(0, w - 1) as usize;
            let y = (cy + dy).clamp(0, h - 1) as usize;
            let off = (y * width as usize + x) * 4;
            if off + 2 < rgba8.len() {
                let srgb_lin = crate::color::Color3::new(
                    crate::color::srgb_gamma_to_linear(rgba8[off] as f32 / 255.0),
                    crate::color::srgb_gamma_to_linear(rgba8[off + 1] as f32 / 255.0),
                    crate::color::srgb_gamma_to_linear(rgba8[off + 2] as f32 / 255.0),
                );
                let rec2020 = crate::color::LINEAR_SRGB_TO_REC2020.multiply_vector(srgb_lin);
                sum_r += rec2020.r();
                sum_g += rec2020.g();
                sum_b += rec2020.b();
                count += 1.0;
            }
        }
    }
    (count > 0.0)
        .then(|| calculate_white_balance_from_sample(sum_r / count, sum_g / count, sum_b / count))
}

#[cfg(test)]
mod wb_tests {
    use super::*;
    use crate::raw::f32_to_f16;

    #[test]
    fn map_wb_preserves_tungsten_raw_as_shot_neutral_and_composes_shifts() {
        let neutral = AutoWhiteBalanceResult {
            temperature: 5500.0,
            tint: 0.0,
        };
        let mapped = map_wb_to_camera_domain(neutral, true, 3200.0, 10.0);
        assert!((mapped.temperature - 3200.0).abs() < 1e-3);
        assert!((mapped.tint - 10.0).abs() < 1e-3);

        let warm_shift = AutoWhiteBalanceResult {
            temperature: 6600.0,
            tint: -15.0,
        };
        let mapped_shift = map_wb_to_camera_domain(warm_shift, true, 3200.0, 10.0);
        assert!((mapped_shift.temperature - 3200.0 * (6600.0 / 5500.0)).abs() < 1e-2);
        assert!((mapped_shift.tint - (-5.0)).abs() < 1e-3);

        // Non-RAW ignores as-shot offset
        let raster = map_wb_to_camera_domain(warm_shift, false, 3200.0, 10.0);
        assert_eq!(raster.temperature, 6600.0);
        assert_eq!(raster.tint, -15.0);

        // Clamps to schema.rs slider bounds
        let extreme = AutoWhiteBalanceResult {
            temperature: 20_000.0,
            tint: 200.0,
        };
        let clamped = map_wb_to_camera_domain(extreme, true, 12_000.0, 80.0);
        let temp_spec = crate::schema::slider_spec(crate::schema::AdjustmentId::Temperature);
        let tint_spec = crate::schema::slider_spec(crate::schema::AdjustmentId::Tint);
        assert_eq!(clamped.temperature, temp_spec.max as f32);
        assert_eq!(clamped.tint, tint_spec.max as f32);
    }

    #[test]
    fn sample_wb_f16_and_bytes_match_and_clamp_edges() {
        let mut f16_buf = Vec::with_capacity(4 * 4 * 4);
        let mut bytes_buf = Vec::with_capacity(4 * 4 * 8);
        for _ in 0..16 {
            for v in [0.25f32, 0.25, 0.35, 1.0] {
                let h = f32_to_f16(v);
                f16_buf.push(h);
                bytes_buf.extend_from_slice(&h.to_le_bytes());
            }
        }
        for uv in [(0.0, 0.0), (0.5, 0.5), (1.0, 1.0)] {
            let a = sample_wb_from_f16_uv(4, 4, &f16_buf, uv.0, uv.1).expect("f16 sample");
            let b = sample_wb_from_f16_bytes_uv(4, 4, &bytes_buf, uv.0, uv.1).expect("bytes sample");
            assert_eq!(a, b);
            assert!(a.temperature > 5500.0);
        }
        assert!(sample_wb_from_f16_uv(0, 4, &f16_buf, 0.5, 0.5).is_none());
    }

    #[test]
    fn sample_wb_srgb8_converts_to_rec2020_and_handles_neutral_and_casts() {
        let neutral = [128u8, 128, 128, 255].repeat(9);
        let wb_n = sample_wb_from_srgb8_uv(3, 3, &neutral, 0.5, 0.5).expect("neutral srgb8");
        assert!((wb_n.temperature - 5500.0).abs() <= 50.0);
        assert!(wb_n.tint.abs() <= 2.0);

        let cool = [100u8, 120, 180, 255].repeat(9);
        let wb_c = sample_wb_from_srgb8_uv(3, 3, &cool, 0.0, 1.0).expect("cool srgb8");
        assert!(wb_c.temperature > 5500.0);
    }

    #[test]
    fn calculate_white_balance_inverts_darkroom_wgsl_exactly() {
        let cases = [
            ("neutral", (0.5, 0.5, 0.5)),
            ("tungsten_a", (1.10, 0.89, 0.45)),
            ("cool_shade", (0.35, 0.50, 0.85)),
            ("fluorescent_green", (0.40, 0.65, 0.38)),
        ];
        for (name, (r, g, b)) in cases {
            let wb = calculate_white_balance_from_sample(r, g, b);
            let temp_norm = (wb.temperature / 5500.0).clamp(0.25, 4.0);
            let tint_factor = wb.tint * 0.002;
            let r_out = r * (temp_norm.powf(0.75) + tint_factor * 0.5).max(0.01);
            let g_out = g * (1.0 - tint_factor).max(0.01);
            let b_out = b * ((1.0 / temp_norm).powf(0.75) + tint_factor * 0.5).max(0.01);
            let mean = (r_out + g_out + b_out) / 3.0;
            let spread = r_out.max(g_out).max(b_out) - r_out.min(g_out).min(b_out);
            assert!(
                spread / mean < 0.02,
                "{name}: expected neutral output after darkroom.wgsl WB, got ({r_out:.4}, {g_out:.4}, {b_out:.4}) from wb={wb:?}"
            );
        }
    }

    #[test]
    fn auto_wb_resists_warm_wood_dominant_tungsten_scene() {
        let mut buf = Vec::with_capacity(100 * 4);
        // 80% dark warm wood + 20% bright tungsten-lit white trim/wall
        for i in 0..100 {
            let px = if i < 80 {
                [0.22f32, 0.11, 0.03, 1.0]
            } else {
                [0.72f32, 0.54, 0.28, 1.0]
            };
            for v in px {
                buf.push(f32_to_f16(v));
            }
        }
        let wb = compute_auto_white_balance_from_u16_slice(10, 10, &buf);
        assert!(
            wb.temperature > 2800.0,
            "Luminance-weighted Auto-WB must not slam into 2000K floor on warm-wood scene: got {wb:?}"
        );
        assert!(
            wb.tint < 45.0,
            "Luminance-weighted Auto-WB must avoid severe magenta overshoot on warm tungsten scene: got {wb:?}"
        );
    }

    #[test]
    fn auto_wb_resists_mixed_warm_tungsten_and_blue_window_phantom_magenta() {
        let mut buf = Vec::with_capacity(100 * 4);
        // 60% warm tungsten wood/wall, 25% bright tungsten highlight, 15% bright blue twilight window
        for i in 0..100 {
            let px = if i < 60 {
                [0.25f32, 0.14, 0.04, 1.0]
            } else if i < 85 {
                [0.68f32, 0.45, 0.18, 1.0]
            } else {
                [0.18f32, 0.30, 0.72, 1.0]
            };
            for v in px {
                buf.push(f32_to_f16(v));
            }
        }
        let wb = compute_auto_white_balance_from_u16_slice(10, 10, &buf);
        assert!(
            wb.temperature > 2800.0 && wb.temperature < 5200.0,
            "Mixed tungsten + twilight scene must land in natural warm-corrected range: got {wb:?}"
        );
        assert!(
            wb.tint > -15.0 && wb.tint < 45.0,
            "Joint luminance weighting must not synthesize phantom magenta/green tint: got {wb:?}"
        );
    }
}
