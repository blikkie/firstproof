//! Automatic Photographic Exposure, Contrast & White Balance Solvers
//!
//! Analyzes scene-referred linear Rec.2020 image luminance distributions to compute
//! conservative, aesthetically pleasing exposure compensation (EV) and contrast adjustments.
//!
//! Shared across native macOS desktop (firstproof-core) and web darkroom (firstproof-wasm).

/// Middle grey reflectance anchor (Zone V): 16.0% (ISO 12232 / standard photographic exposure).
pub const ZONE_V_MIDDLE_GREY: f32 = 0.16;

/// Diffuse textured white highlight ceiling (Zone VIII): 55.0% scene reflectance.
/// Textured white surfaces (snow, wedding dresses, white paper) must remain below this to avoid clipping.
pub const ZONE_VIII_DIFFUSE_WHITE: f32 = 0.55;

/// Specular highlight shoulder threshold (Zone IX/X): 85.0% scene reflectance.
/// Direct light sources or glints (chrome, sun glare) transition into the filmic shoulder above this.
pub const ZONE_IX_SPECULAR_SHOULDER: f32 = 0.85;

/// Bilateral tone recovery dynamic range limit: ±2.25 EV maximum boost/cut at ±100 slider deflection.
/// Formulated in `applyBilateralToneRecovery`: `delta_ev = (slider / 100.0) * 2.25 * w_zone`.
pub const BILATERAL_MAX_EV: f32 = 2.25;

/// Standard photographic scene dynamic range between P10 and P90 (in stops / EV).
pub const STANDARD_SCENE_DR_STOPS: f32 = 5.0;

/// Conservative photographic damping factor applied to automated tone adjustments (40%).
/// Prevents automated solvers from over-reacting or fighting filmic tone mappers.
pub const AUTO_TONE_DAMPING: f32 = 0.40;

/// Conversion factor from target EV delta to bilateral slider deflection percentage.
/// Derived analytically: slider = (target_ev * AUTO_TONE_DAMPING / BILATERAL_MAX_EV) * 100.0
pub const EV_TO_BILATERAL_SLIDER: f32 = (AUTO_TONE_DAMPING / BILATERAL_MAX_EV) * 100.0;

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct AutoAdjustments {
    pub exposure: f32,   // -1.0 .. +1.75 EV
    pub contrast: f32,   // -15.0 .. +20.0
    pub highlights: f32, // -50.0 .. 0.0
    pub shadows: f32,    // 0.0 .. +75.0
}

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct AutoWhiteBalanceResult {
    pub temperature: f32, // 2000.0 .. 20000.0 K
    pub tint: f32,        // -200.0 .. +200.0
}

pub use crate::raw::f16_to_f32;

/// Computes conservative auto adjustments from an array of linear Rec.2020 luminance samples.
pub fn compute_auto_adjustments_from_luminances(mut lums: Vec<f32>) -> AutoAdjustments {
    if lums.is_empty() {
        return AutoAdjustments {
            exposure: 0.0,
            contrast: 0.0,
            highlights: 0.0,
            shadows: 0.0,
        };
    }

    // Sort to compute statistical percentiles
    lums.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let n = lums.len();

    let p = |pct: f32| -> f32 {
        let idx = ((pct / 100.0) * (n - 1) as f32).round() as usize;
        lums[idx.min(n - 1)]
    };

    let p10 = p(10.0); // Shadow floor (Zone II threshold)
    let p50 = p(50.0); // Median scene midtone (Zone V candidate)
    let p70 = p(70.0); // Upper midtones / key illuminated subject (Zone VI)
    let p90 = p(90.0); // Highlight boundary
    let p95 = p(95.0); // Diffuse highlight anchor (Zone VII/VIII)
    let p98 = p(98.0); // Specular highlight shoulder (Zone IX/X)

    // Dynamic range spread between 10th and 90th percentile (core subject distribution)
    let spread = (p90.max(0.01) / p10.max(0.001)).log2();
    // Full scene dynamic range between 10th percentile shadow floor and 98th percentile specular shoulder
    let scene_dr = (p98.max(0.01) / p10.max(0.001)).log2();

    // 1. Exposure Calculation (Zone System Evaluative Key Anchoring):
    // Compute log-geometric mean luminance L_g across all samples (Reinhard et al. 2002)
    let log_sum: f32 = lums.iter().map(|&l| l.max(1e-5).ln()).sum();
    let log_mean_lum = (log_sum / (n as f32)).exp();

    // In high-contrast scenes (spread > 4.5 EV), dark backgrounds (foliage, dark rooms, night)
    // would artificially pull the geometric mean down. Weight the illuminated key midtone (P70)
    // to prevent blowing out illuminated subjects against dark surroundings.
    let key_midtone = if spread > 4.5 {
        0.35 * p50 + 0.65 * p70
    } else {
        0.50 * log_mean_lum + 0.50 * p50
    };

    let midtone_ev = (ZONE_V_MIDDLE_GREY / key_midtone.max(0.01)).log2();

    // Highlight ceiling safety check (Zone VII/VIII diffuse highlight anchor):
    // Diffuse white highlights (P95) should never be pushed past ~0.55 linear scene radiance,
    // and near-specular highlights (P98) should remain capped at 0.85.
    let diffuse_headroom_ev = (ZONE_VIII_DIFFUSE_WHITE / p95.max(0.05)).log2();
    let specular_headroom_ev = (ZONE_IX_SPECULAR_SHOULDER / p98.max(0.05)).log2();
    let max_headroom_ev = diffuse_headroom_ev.min(specular_headroom_ev);

    let target_ev = midtone_ev.min(max_headroom_ev);

    // Apply conservative photographic damping (40% factor) and clamp to [-0.85, +1.00]
    // Ensures Auto Tone acts as a subtle refinement without blowing out open-domain filmic tone mappers.
    let damped_ev = target_ev * AUTO_TONE_DAMPING;
    let clamped_ev = damped_ev.clamp(-0.85, 1.00);
    // Round to 0.05 EV steps (e.g. 0.15 EV)
    let final_exposure = (clamped_ev * 20.0).round() / 20.0;

    // 2. Contrast Calculation:
    // Standard photographic scene has around 5.0 stops between P10 and P90.
    // Normalized slope variation: contrast slider ±20 units corresponds to ±1.0 gamma slope variation.
    // Flat scenes (< 4.5 stops and scene_dr < 5.5) benefit from gentle contrast.
    // Extreme dynamic range / backlit scenes (> 7.0 stops) benefit from contrast easing to avoid shadow crushing.
    let contrast_scale = 20.0 / STANDARD_SCENE_DR_STOPS; // 4.0 units per stop deviation
    let raw_contrast = if scene_dr > 7.0 {
        ((7.0 - scene_dr) * contrast_scale * 0.60).clamp(-12.0, 0.0)
    } else if spread < 4.5 && scene_dr < 5.5 {
        ((STANDARD_SCENE_DR_STOPS - spread) * contrast_scale).clamp(0.0, 15.0)
    } else if spread > 6.5 {
        ((STANDARD_SCENE_DR_STOPS - spread) * contrast_scale).clamp(-10.0, 0.0)
    } else {
        0.0
    };

    let clamped_contrast = raw_contrast.clamp(-15.0, 20.0).round();

    // 3. Dual-Anchor Dynamic Range Recovery (Highlights & Shadows):
    // In backlit or high dynamic range scenes (scene_dr > 5.0 EV or spread > 4.5 EV), global exposure cannot
    // simultaneously expose shadow subjects and protect highlights from clipping.

    // Shadows: When key midtones are starved because global exposure was constrained by highlights,
    // compute the exact EV deficit: Delta_EV_deficit = midtone_ev - final_exposure.
    // The required bilateral slider deflection is obtained by analytical inversion of applyBilateralToneRecovery:
    // slider = (Delta_EV_deficit * AUTO_TONE_DAMPING / BILATERAL_MAX_EV) * 100.0
    let shadow_deficit = (midtone_ev - final_exposure).max(0.0);
    let raw_shadows = if shadow_deficit > 0.5 && (scene_dr > STANDARD_SCENE_DR_STOPS || spread > 4.5) {
        (shadow_deficit * EV_TO_BILATERAL_SLIDER).clamp(0.0, 75.0)
    } else if (scene_dr > 6.5 || spread > 6.0) && p10 < 0.015 {
        let shadow_depth_deficit = (0.015 / p10.max(0.001)).log2();
        (shadow_depth_deficit * EV_TO_BILATERAL_SLIDER).clamp(0.0, 50.0)
    } else {
        0.0
    };
    let clamped_shadows = (raw_shadows / 5.0).round() * 5.0;

    // Highlights: If specular/diffuse highlights after exposure exceed Zone VIII (0.55),
    // calculate the exact exposure reduction required to bring them back within range:
    // Delta_EV_excess = log2(ZONE_VIII_DIFFUSE_WHITE / P_eff).
    // Inverting the bilateral response yields the exact highlight slider deflection.
    let effective_p98 = p98 * 2.0f32.powf(final_exposure);
    let raw_highlights = if effective_p98 > ZONE_VIII_DIFFUSE_WHITE {
        let highlight_excess_ev = (ZONE_VIII_DIFFUSE_WHITE / effective_p98).log2(); // negative value
        (highlight_excess_ev * EV_TO_BILATERAL_SLIDER).clamp(-50.0, 0.0)
    } else {
        0.0
    };
    let clamped_highlights = (raw_highlights / 5.0).round() * 5.0;

    AutoAdjustments {
        exposure: final_exposure,
        contrast: clamped_contrast,
        highlights: clamped_highlights,
        shadows: clamped_shadows,
    }
}

/// Computes auto tone adjustments (exposure, contrast) from a 16-bit half-float RGBA buffer in Linear Rec.2020 space.
pub fn compute_auto_adjustments_from_f16_buffer(
    width: u32,
    height: u32,
    data: &[u8],
) -> AutoAdjustments {
    let pixel_count = (width * height) as usize;
    if pixel_count == 0 || data.len() < pixel_count * 8 {
        return AutoAdjustments {
            exposure: 0.0,
            contrast: 0.0,
            highlights: 0.0,
            shadows: 0.0,
        };
    }

    // Stride to sample ~10,000 pixels across the image for sub-millisecond execution
    let step = (pixel_count / 10_000).max(1);
    let mut lums = Vec::with_capacity(pixel_count / step + 1);

    for i in (0..pixel_count).step_by(step) {
        let offset = i * 8;
        if offset + 6 > data.len() {
            break;
        }
        let r_u16 = u16::from_le_bytes([data[offset], data[offset + 1]]);
        let g_u16 = u16::from_le_bytes([data[offset + 2], data[offset + 3]]);
        let b_u16 = u16::from_le_bytes([data[offset + 4], data[offset + 5]]);

        let r = f16_to_f32(r_u16);
        let g = f16_to_f32(g_u16);
        let b = f16_to_f32(b_u16);

        let y = 0.2627 * r + 0.6780 * g + 0.0593 * b;
        lums.push(y.max(0.0));
    }

    compute_auto_adjustments_from_luminances(lums)
}

/// Computes auto tone adjustments from a slice of u16 half-floats (RGBA layout: 4 u16s per pixel).
pub fn compute_auto_adjustments_from_u16_slice(
    width: u32,
    height: u32,
    data: &[u16],
) -> AutoAdjustments {
    let pixel_count = (width * height) as usize;
    if pixel_count == 0 || data.len() < pixel_count * 4 {
        return AutoAdjustments {
            exposure: 0.0,
            contrast: 0.0,
            highlights: 0.0,
            shadows: 0.0,
        };
    }

    let step = (pixel_count / 10_000).max(1);
    let mut lums = Vec::with_capacity(pixel_count / step + 1);

    for i in (0..pixel_count).step_by(step) {
        let offset = i * 4;
        if offset + 3 > data.len() {
            break;
        }
        let r = f16_to_f32(data[offset]);
        let g = f16_to_f32(data[offset + 1]);
        let b = f16_to_f32(data[offset + 2]);

        let y = 0.2627 * r + 0.6780 * g + 0.0593 * b;
        lums.push(y.max(0.0));
    }

    compute_auto_adjustments_from_luminances(lums)
}

/// Computes standalone Gray-World white balance from a 16-bit half-float RGBA slice in Linear Rec.2020 space.
pub fn compute_auto_white_balance_from_u16_slice(
    width: u32,
    height: u32,
    data: &[u16],
) -> AutoWhiteBalanceResult {
    let pixel_count = (width * height) as usize;
    if pixel_count == 0 || data.len() < pixel_count * 4 {
        return AutoWhiteBalanceResult {
            temperature: 5500.0,
            tint: 0.0,
        };
    }

    let step = (pixel_count / 10_000).max(1);
    let mut r_sum = 0.0f64;
    let mut g_sum = 0.0f64;
    let mut b_sum = 0.0f64;
    let mut count = 0usize;

    for i in (0..pixel_count).step_by(step) {
        let offset = i * 4;
        if offset + 3 > data.len() {
            break;
        }
        let r = f16_to_f32(data[offset]);
        let g = f16_to_f32(data[offset + 1]);
        let b = f16_to_f32(data[offset + 2]);

        let y = 0.2627 * r + 0.6780 * g + 0.0593 * b;
        // Filter out extreme highlights (>0.85) and deep shadow noise (<0.02)
        if (0.02..=0.85).contains(&y) && r > 0.0 && g > 0.0 && b > 0.0 {
            r_sum += r as f64;
            g_sum += g as f64;
            b_sum += b as f64;
            count += 1;
        }
    }

    if count > 50 {
        let mean_r = (r_sum / count as f64) as f32;
        let mean_g = (g_sum / count as f64) as f32;
        let mean_b = (b_sum / count as f64) as f32;
        calculate_white_balance_from_sample(mean_r, mean_g, mean_b)
    } else {
        AutoWhiteBalanceResult {
            temperature: 5500.0,
            tint: 0.0,
        }
    }
}

/// Computes standalone Gray-World white balance from a 16-bit half-float RGBA byte buffer in Linear Rec.2020 space.
pub fn compute_auto_white_balance_from_f16_buffer(
    width: u32,
    height: u32,
    data: &[u8],
) -> AutoWhiteBalanceResult {
    let pixel_count = (width * height) as usize;
    if pixel_count == 0 || data.len() < pixel_count * 8 {
        return AutoWhiteBalanceResult {
            temperature: 5500.0,
            tint: 0.0,
        };
    }

    let step = (pixel_count / 10_000).max(1);
    let mut r_sum = 0.0f64;
    let mut g_sum = 0.0f64;
    let mut b_sum = 0.0f64;
    let mut wb_count = 0usize;

    for i in (0..pixel_count).step_by(step) {
        let offset = i * 8;
        if offset + 6 > data.len() {
            break;
        }
        let r_u16 = u16::from_le_bytes([data[offset], data[offset + 1]]);
        let g_u16 = u16::from_le_bytes([data[offset + 2], data[offset + 3]]);
        let b_u16 = u16::from_le_bytes([data[offset + 4], data[offset + 5]]);

        let r = f16_to_f32(r_u16);
        let g = f16_to_f32(g_u16);
        let b = f16_to_f32(b_u16);

        let y = 0.2627 * r + 0.6780 * g + 0.0593 * b;

        if (0.02..=0.85).contains(&y) && r > 0.0 && g > 0.0 && b > 0.0 {
            r_sum += r as f64;
            g_sum += g as f64;
            b_sum += b as f64;
            wb_count += 1;
        }
    }

    if wb_count > 0 {
        calculate_white_balance_from_sample(
            (r_sum / wb_count as f64) as f32,
            (g_sum / wb_count as f64) as f32,
            (b_sum / wb_count as f64) as f32,
        )
    } else {
        AutoWhiteBalanceResult {
            temperature: 5500.0,
            tint: 0.0,
        }
    }
}

/// Computes White Balance (Kelvin & Tint) from an averaged RGB reflectance sample in Linear Rec.2020.
pub fn calculate_white_balance_from_sample(r: f32, g: f32, b: f32) -> AutoWhiteBalanceResult {
    if r <= 1e-5 || g <= 1e-5 || b <= 1e-5 {
        return AutoWhiteBalanceResult {
            temperature: 5500.0,
            tint: 0.0,
        };
    }

    let temp_ratio = (b / r).max(1e-4);
    let temp_norm = temp_ratio.powf(2.0 / 3.0);
    let target_temp = (5500.0 * temp_norm).clamp(2000.0, 20000.0);

    let r_scaled = r * temp_norm.powf(0.75);
    let b_scaled = b * (1.0 / temp_norm).powf(0.75);
    let rb_avg = (r_scaled + b_scaled) * 0.5;

    let tint_factor = 1.0 - (rb_avg / g.max(1e-4));
    let target_tint = (tint_factor / 0.002).clamp(-200.0, 200.0);

    AutoWhiteBalanceResult {
        temperature: (target_temp / 50.0).round() * 50.0,
        tint: target_tint.round(),
    }
}
