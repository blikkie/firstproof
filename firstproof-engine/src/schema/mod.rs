use crate::settings::EditSettings;
use serde::{Deserialize, Serialize};

pub mod catalog;
#[cfg(test)]
mod tests;

pub use catalog::{all_adjustments, all_slider_specs, get_adjustment, slider_spec};

#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WorkspaceCategory {
    Light,
    Color,
    Detail,
    Emulsion,
}

#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScaleMode {
    Linear,
    Mired,
}

#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AdjustmentDescriptor {
    pub id: String,
    pub name: String,
    pub category: WorkspaceCategory,
    pub min: f64,
    pub max: f64,
    pub step: f64,
    pub default: f64,
    pub scale_mode: ScaleMode,
    pub unit: String,
    pub precision: u32,
}

#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SliderCategory {
    Light,
    Color,
    Detail,
    Emulsion,
    OpticsGeometry,
}

#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum SliderScale {
    Linear,
    Mired,
    Logarithmic,
    Power { gamma: f64 },
    SymmetricPower { gamma: f64 },
}

#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AdjustmentId {
    Exposure,
    Contrast,
    Highlights,
    Shadows,
    Whites,
    Blacks,
    Temperature,
    Tint,
    Vibrance,
    Saturation,
    DeepBlue,
    Foliage,
    CropAngle,
    PerspectiveVertical,
    PerspectiveHorizontal,
    LutIntensity,
    SharpeningAmount,
    SharpeningRadius,
    SharpeningMasking,
    NoiseReduction,
    GrainScale,
    GrainSize,
    GrainAmount,
    EmulsionExposure,
    SplitToningShadowHue,
    SplitToningShadowSat,
    SplitToningHighlightHue,
    SplitToningHighlightSat,
    SplitToningBalance,
    PrintPaperGrade,
    PrintBaseWarmth,
    PrintProcessDepth,
    DefringeAmount,
}

impl AdjustmentId {
    /// Complete ordered list of every continuous scalar develop adjustment in `EditSettings`.
    pub const ALL: &'static [AdjustmentId] = &[
        Self::Exposure,
        Self::Contrast,
        Self::Highlights,
        Self::Shadows,
        Self::Whites,
        Self::Blacks,
        Self::Temperature,
        Self::Tint,
        Self::Vibrance,
        Self::Saturation,
        Self::DeepBlue,
        Self::Foliage,
        Self::CropAngle,
        Self::PerspectiveVertical,
        Self::PerspectiveHorizontal,
        Self::LutIntensity,
        Self::SharpeningAmount,
        Self::SharpeningRadius,
        Self::SharpeningMasking,
        Self::NoiseReduction,
        Self::GrainScale,
        Self::GrainSize,
        Self::GrainAmount,
        Self::EmulsionExposure,
        Self::SplitToningShadowHue,
        Self::SplitToningShadowSat,
        Self::SplitToningHighlightHue,
        Self::SplitToningHighlightSat,
        Self::SplitToningBalance,
        Self::PrintPaperGrade,
        Self::PrintBaseWarmth,
        Self::PrintProcessDepth,
        Self::DefringeAmount,
    ];

    /// Canonical snake_case key matching `EditSettings` field names.
    pub const fn canonical_key(&self) -> &'static str {
        match self {
            Self::Exposure => "exposure",
            Self::Contrast => "contrast",
            Self::Highlights => "highlights",
            Self::Shadows => "shadows",
            Self::Whites => "whites",
            Self::Blacks => "blacks",
            Self::Temperature => "temperature",
            Self::Tint => "tint",
            Self::Vibrance => "vibrance",
            Self::Saturation => "saturation",
            Self::DeepBlue => "deep_blue",
            Self::Foliage => "foliage",
            Self::CropAngle => "crop_angle",
            Self::PerspectiveVertical => "perspective_vertical",
            Self::PerspectiveHorizontal => "perspective_horizontal",
            Self::LutIntensity => "lut_intensity",
            Self::SharpeningAmount => "sharpening_amount",
            Self::SharpeningRadius => "sharpening_radius",
            Self::SharpeningMasking => "sharpening_masking",
            Self::NoiseReduction => "noise_reduction",
            Self::GrainScale => "grain_scale",
            Self::GrainSize => "grain_size",
            Self::GrainAmount => "grain_amount",
            Self::EmulsionExposure => "emulsion_exposure",
            Self::SplitToningShadowHue => "split_toning_shadow_hue",
            Self::SplitToningShadowSat => "split_toning_shadow_sat",
            Self::SplitToningHighlightHue => "split_toning_highlight_hue",
            Self::SplitToningHighlightSat => "split_toning_highlight_sat",
            Self::SplitToningBalance => "split_toning_balance",
            Self::PrintPaperGrade => "print_paper_grade",
            Self::PrintBaseWarmth => "print_base_warmth",
            Self::PrintProcessDepth => "print_process_depth",
            Self::DefringeAmount => "defringe_amount",
        }
    }

    /// Legacy schema.rs string identifier kept for backwards compatibility with Web/Swift/Android callers.
    pub const fn legacy_alias(&self) -> Option<&'static str> {
        match self {
            Self::SharpeningAmount => Some("sharpen_amount"),
            Self::SharpeningRadius => Some("sharpen_radius"),
            Self::SharpeningMasking => Some("sharpen_masking"),
            Self::EmulsionExposure => Some("emulsion_exp"),
            Self::PrintPaperGrade => Some("paper_grade"),
            Self::PrintProcessDepth => Some("process_depth"),
            _ => None,
        }
    }

    /// Resolves either a canonical key or a legacy alias into an `AdjustmentId`.
    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL
            .iter()
            .copied()
            .find(|id| id.canonical_key() == key || id.legacy_alias() == Some(key))
    }
}

#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SliderSpec {
    pub id: AdjustmentId,
    pub key: String,
    pub name: String,
    pub category: SliderCategory,
    pub min: f64,
    pub max: f64,
    pub hard_min: f64,
    pub hard_max: f64,
    pub step: f64,
    pub default: f64,
    pub scale: SliderScale,
    pub unit: String,
    pub precision: u32,
    pub display_scale: f64,
    pub is_bipolar: bool,
}

/// Non-linear Mired mapping:
/// pos(K) = (500.0 - 10^6 / K) / 450.0
pub fn kelvin_to_mired_norm(kelvin: f64) -> f64 {
    if !kelvin.is_finite() {
        return ((500.0_f64 - 1_000_000.0 / 5500.0) / 450.0).clamp(0.0, 1.0);
    }
    let k = kelvin.clamp(2000.0, 20000.0);
    let m = 1_000_000.0 / k;
    ((500.0 - m) / 450.0).clamp(0.0, 1.0)
}

/// Inverse Mired mapping with discrete step quantization:
/// K(pos) = 10^6 / (500.0 - 450.0 * pos)
/// Below 10,000 K: stepped to nearest 50 K.
/// Above 10,000 K: stepped to nearest 200 K.
pub fn mired_norm_to_kelvin(norm: f64) -> f64 {
    if !norm.is_finite() {
        return 5500.0;
    }
    let t = norm.clamp(0.0, 1.0);
    let m = 500.0 - 450.0 * t;
    if m <= 0.0 {
        return 20000.0;
    }
    let raw_k = 1_000_000.0 / m;
    let rounded = if raw_k <= 10000.0 {
        (raw_k / 50.0).round() * 50.0
    } else {
        (raw_k / 200.0).round() * 200.0
    };
    rounded.clamp(2000.0, 20000.0)
}

fn format_numeric_value(val: f64, unit: &str, precision: u32, display_scale: f64) -> String {
    let mut scaled = val * display_scale;
    let zero_eps = 0.5 * 10f64.powi(-(precision as i32));
    if scaled.abs() < zero_eps {
        scaled = 0.0;
    }
    let prefix = if unit == "EV" && scaled > 0.0 { "+" } else { "" };
    let unit_suffix = match unit {
        "" => String::new(),
        "%" => "%".to_string(),
        "°" => "°".to_string(),
        "x" => "x".to_string(),
        other => format!(" {}", other),
    };
    if precision == 0 {
        format!("{}{:.0}{}", prefix, scaled, unit_suffix)
    } else {
        format!("{}{:.*}{}", prefix, precision as usize, scaled, unit_suffix)
    }
}

impl AdjustmentDescriptor {
    pub fn normalized_to_value(&self, norm: f64) -> f64 {
        match self.scale_mode {
            ScaleMode::Linear => {
                let n = if norm.is_finite() {
                    norm.clamp(0.0, 1.0)
                } else {
                    return self.default;
                };
                let raw = self.min + (self.max - self.min) * n;
                if self.step > 0.0 {
                    ((raw / self.step).round() * self.step).clamp(self.min, self.max)
                } else {
                    raw.clamp(self.min, self.max)
                }
            }
            ScaleMode::Mired => mired_norm_to_kelvin(norm),
        }
    }

    pub fn value_to_normalized(&self, val: f64) -> f64 {
        match self.scale_mode {
            ScaleMode::Linear => {
                if !val.is_finite() {
                    return self.value_to_normalized(self.default);
                }
                if (self.max - self.min).abs() < 1e-9 {
                    0.0
                } else {
                    ((val - self.min) / (self.max - self.min)).clamp(0.0, 1.0)
                }
            }
            ScaleMode::Mired => kelvin_to_mired_norm(val),
        }
    }

    pub fn format_value(&self, val: f64) -> String {
        let v = if val.is_finite() { val } else { self.default };
        match self.scale_mode {
            ScaleMode::Mired => format!("{:.0} K", v),
            ScaleMode::Linear => format_numeric_value(v, &self.unit, self.precision, 1.0),
        }
    }
}

impl SliderSpec {
    /// Sanitizes an arbitrary domain value (e.g. from XMP or direct numeric entry) into canonical hard bounds.
    pub fn clamp_hard(&self, val: f64) -> f64 {
        if !val.is_finite() {
            self.default
        } else {
            val.clamp(self.hard_min, self.hard_max)
        }
    }

    /// Maps normalized UI track position `[0.0, 1.0]` to a quantized, soft-clamped domain value.
    pub fn normalized_to_value(&self, norm: f64) -> f64 {
        if !norm.is_finite() {
            return self.default;
        }
        let t = norm.clamp(0.0, 1.0);
        if t <= 0.0 {
            return self.min;
        }
        if t >= 1.0 {
            return self.max;
        }

        let raw = match self.scale {
            SliderScale::Linear => self.min + (self.max - self.min) * t,
            SliderScale::Mired => return mired_norm_to_kelvin(t),
            SliderScale::Logarithmic => {
                if self.min > 0.0 && self.max > self.min {
                    self.min * (self.max / self.min).powf(t)
                } else {
                    self.min + (self.max - self.min) * t
                }
            }
            SliderScale::Power { gamma } => {
                let g = if gamma.is_finite() && gamma > 0.0 { gamma } else { 1.0 };
                self.min + (self.max - self.min) * t.powf(g)
            }
            SliderScale::SymmetricPower { gamma } => {
                let g = if gamma.is_finite() && gamma > 0.0 { gamma } else { 1.0 };
                if t >= 0.5 {
                    let u = (t - 0.5) * 2.0;
                    self.default + (self.max - self.default) * u.powf(g)
                } else {
                    let u = (0.5 - t) * 2.0;
                    self.default - (self.default - self.min) * u.powf(g)
                }
            }
        };

        let quantized = if self.step > 0.0 {
            self.default + ((raw - self.default) / self.step).round() * self.step
        } else {
            raw
        };
        quantized.clamp(self.min, self.max)
    }

    /// Inverse mapping from domain value into normalized UI track space `[0.0, 1.0]`.
    pub fn value_to_normalized(&self, val: f64) -> f64 {
        if !val.is_finite() {
            return self.default_norm();
        }
        let v = val.clamp(self.min, self.max);
        let span = self.max - self.min;
        if span.abs() < 1e-12 {
            return 0.0;
        }
        match self.scale {
            SliderScale::Linear => ((v - self.min) / span).clamp(0.0, 1.0),
            SliderScale::Mired => kelvin_to_mired_norm(v),
            SliderScale::Logarithmic => {
                if self.min > 0.0 && self.max > self.min {
                    ((v / self.min).ln() / (self.max / self.min).ln()).clamp(0.0, 1.0)
                } else {
                    ((v - self.min) / span).clamp(0.0, 1.0)
                }
            }
            SliderScale::Power { gamma } => {
                let g = if gamma.is_finite() && gamma > 0.0 { gamma } else { 1.0 };
                ((v - self.min) / span).clamp(0.0, 1.0).powf(1.0 / g)
            }
            SliderScale::SymmetricPower { gamma } => {
                let g = if gamma.is_finite() && gamma > 0.0 { gamma } else { 1.0 };
                if v >= self.default {
                    let hi = (self.max - self.default).max(1e-12);
                    (0.5 + 0.5 * ((v - self.default) / hi).clamp(0.0, 1.0).powf(1.0 / g))
                        .clamp(0.0, 1.0)
                } else {
                    let lo = (self.default - self.min).max(1e-12);
                    (0.5 - 0.5 * ((self.default - v) / lo).clamp(0.0, 1.0).powf(1.0 / g))
                        .clamp(0.0, 1.0)
                }
            }
        }
    }

    /// Exact normalized `[0.0, 1.0]` track position for `self.default`.
    pub fn default_norm(&self) -> f64 {
        match self.scale {
            SliderScale::Linear => {
                let span = self.max - self.min;
                if span.abs() < 1e-12 {
                    0.0
                } else {
                    ((self.default - self.min) / span).clamp(0.0, 1.0)
                }
            }
            SliderScale::Mired => kelvin_to_mired_norm(self.default),
            SliderScale::Logarithmic => {
                if self.min > 0.0 && self.max > self.min {
                    ((self.default / self.min).ln() / (self.max / self.min).ln()).clamp(0.0, 1.0)
                } else {
                    0.0
                }
            }
            SliderScale::Power { gamma } => {
                let g = if gamma.is_finite() && gamma > 0.0 { gamma } else { 1.0 };
                let span = (self.max - self.min).max(1e-12);
                ((self.default - self.min) / span).clamp(0.0, 1.0).powf(1.0 / g)
            }
            SliderScale::SymmetricPower { .. } => 0.5,
        }
    }

    /// Formats a domain value with photographic unit precision matching macOS `FirstProofApp`.
    pub fn format_value(&self, val: f64) -> String {
        let v = if val.is_finite() { val } else { self.default };
        match self.scale {
            SliderScale::Mired => format!("{:.0} K", v),
            _ => format_numeric_value(v, &self.unit, self.precision, self.display_scale),
        }
    }
}

impl EditSettings {
    /// Reads any continuous scalar develop adjustment exhaustively by typed `AdjustmentId`.
    pub fn get_scalar(&self, id: AdjustmentId) -> f64 {
        match id {
            AdjustmentId::Exposure => self.exposure as f64,
            AdjustmentId::Contrast => self.contrast as f64,
            AdjustmentId::Highlights => self.highlights as f64,
            AdjustmentId::Shadows => self.shadows as f64,
            AdjustmentId::Whites => self.whites as f64,
            AdjustmentId::Blacks => self.blacks as f64,
            AdjustmentId::Temperature => self.temperature as f64,
            AdjustmentId::Tint => self.tint as f64,
            AdjustmentId::Vibrance => self.vibrance as f64,
            AdjustmentId::Saturation => self.saturation as f64,
            AdjustmentId::DeepBlue => self.deep_blue as f64,
            AdjustmentId::Foliage => self.foliage as f64,
            AdjustmentId::CropAngle => self.crop_angle as f64,
            AdjustmentId::PerspectiveVertical => self.perspective_vertical as f64,
            AdjustmentId::PerspectiveHorizontal => self.perspective_horizontal as f64,
            AdjustmentId::LutIntensity => self.lut_intensity as f64,
            AdjustmentId::SharpeningAmount => self.sharpening_amount as f64,
            AdjustmentId::SharpeningRadius => self.sharpening_radius as f64,
            AdjustmentId::SharpeningMasking => self.sharpening_masking as f64,
            AdjustmentId::NoiseReduction => self.noise_reduction as f64,
            AdjustmentId::GrainScale => self.grain_scale as f64,
            AdjustmentId::GrainSize => self.grain_size as f64,
            AdjustmentId::GrainAmount => self.grain_amount as f64,
            AdjustmentId::EmulsionExposure => self.emulsion_exposure as f64,
            AdjustmentId::SplitToningShadowHue => self.split_toning_shadow_hue as f64,
            AdjustmentId::SplitToningShadowSat => self.split_toning_shadow_sat as f64,
            AdjustmentId::SplitToningHighlightHue => self.split_toning_highlight_hue as f64,
            AdjustmentId::SplitToningHighlightSat => self.split_toning_highlight_sat as f64,
            AdjustmentId::SplitToningBalance => self.split_toning_balance as f64,
            AdjustmentId::PrintPaperGrade => self.print_paper_grade as f64,
            AdjustmentId::PrintBaseWarmth => self.print_base_warmth as f64,
            AdjustmentId::PrintProcessDepth => self.print_process_depth as f64,
            AdjustmentId::DefringeAmount => self.defringe_amount as f64,
        }
    }

    /// Sets any continuous scalar develop adjustment exhaustively, sanitizing against `NaN`/`inf` and hard bounds.
    pub fn set_scalar(&mut self, id: AdjustmentId, val: f64) {
        let clamped = slider_spec(id).clamp_hard(val) as f32;
        match id {
            AdjustmentId::Exposure => self.exposure = clamped,
            AdjustmentId::Contrast => self.contrast = clamped,
            AdjustmentId::Highlights => self.highlights = clamped,
            AdjustmentId::Shadows => self.shadows = clamped,
            AdjustmentId::Whites => self.whites = clamped,
            AdjustmentId::Blacks => self.blacks = clamped,
            AdjustmentId::Temperature => self.temperature = clamped,
            AdjustmentId::Tint => self.tint = clamped,
            AdjustmentId::Vibrance => self.vibrance = clamped,
            AdjustmentId::Saturation => self.saturation = clamped,
            AdjustmentId::DeepBlue => self.deep_blue = clamped,
            AdjustmentId::Foliage => self.foliage = clamped,
            AdjustmentId::CropAngle => self.crop_angle = clamped,
            AdjustmentId::PerspectiveVertical => self.perspective_vertical = clamped,
            AdjustmentId::PerspectiveHorizontal => self.perspective_horizontal = clamped,
            AdjustmentId::LutIntensity => self.lut_intensity = clamped,
            AdjustmentId::SharpeningAmount => self.sharpening_amount = clamped,
            AdjustmentId::SharpeningRadius => self.sharpening_radius = clamped,
            AdjustmentId::SharpeningMasking => self.sharpening_masking = clamped,
            AdjustmentId::NoiseReduction => self.noise_reduction = clamped,
            AdjustmentId::GrainScale => self.grain_scale = clamped,
            AdjustmentId::GrainSize => self.grain_size = clamped,
            AdjustmentId::GrainAmount => self.grain_amount = clamped,
            AdjustmentId::EmulsionExposure => self.emulsion_exposure = clamped,
            AdjustmentId::SplitToningShadowHue => self.split_toning_shadow_hue = clamped,
            AdjustmentId::SplitToningShadowSat => self.split_toning_shadow_sat = clamped,
            AdjustmentId::SplitToningHighlightHue => self.split_toning_highlight_hue = clamped,
            AdjustmentId::SplitToningHighlightSat => self.split_toning_highlight_sat = clamped,
            AdjustmentId::SplitToningBalance => self.split_toning_balance = clamped,
            AdjustmentId::PrintPaperGrade => self.print_paper_grade = clamped,
            AdjustmentId::PrintBaseWarmth => self.print_base_warmth = clamped,
            AdjustmentId::PrintProcessDepth => self.print_process_depth = clamped,
            AdjustmentId::DefringeAmount => self.defringe_amount = clamped,
        }
    }

    /// Reads the normalized `[0.0, 1.0]` UI track position for `id`.
    pub fn get_scalar_norm(&self, id: AdjustmentId) -> f64 {
        slider_spec(id).value_to_normalized(self.get_scalar(id))
    }

    /// Applies a normalized `[0.0, 1.0]` track scrub to `id` and returns the resulting domain value.
    pub fn set_scalar_norm(&mut self, id: AdjustmentId, norm: f64) -> f64 {
        let domain = slider_spec(id).normalized_to_value(norm);
        self.set_scalar(id, domain);
        domain
    }
}
