use crate::curve::is_curve_active;
use crate::lensfun::LensCorrectionCoefficients;
use crate::modes::{EmulsionArchetype, RemjetBackingMode};
use crate::settings::EditSettings;

pub const SHADER_UNIFORMS_BYTE_SIZE: usize = 368;
pub const SHADER_UNIFORMS_FIELD_COUNT: usize = 92;

/// Canonical GPU uniform buffer matching `ShaderUniforms` in `firstproof-engine/shaders/types.wgsl`.
/// Guaranteed 368-byte (`23 * 16`) std140/WGSL layout verified by Naga IR tests.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShaderUniformsRaw {
    pub exposure: f32,
    pub temperature: f32,
    pub tint: f32,
    pub contrast: f32,
    pub highlights: f32,
    pub shadows: f32,
    pub whites: f32,
    pub blacks: f32,
    pub vibrance: f32,
    pub saturation: f32,
    pub deep_blue: f32,
    pub foliage: f32,
    pub straighten_angle: f32,
    pub aspect_ratio: f32,
    pub lens_correction_enabled: i32,
    pub distortion_model: i32,
    pub k1: f32,
    pub k2: f32,
    pub k3: f32,
    pub k4: f32,
    pub is_original: f32,
    pub is_linear_raw: i32,
    pub lut_enabled: i32,
    pub lut_intensity: f32,
    pub lut_size: f32,
    pub sharpening_amount: f32,
    pub sharpening_radius: f32,
    pub sharpening_masking: f32,
    pub noise_reduction: f32,
    pub baseline_sharpness: f32,
    pub crop_left: f32,
    pub crop_top: f32,
    pub crop_right: f32,
    pub crop_bottom: f32,
    pub perspective_vertical: f32,
    pub perspective_horizontal: f32,
    pub crop_constrain: i32,
    pub crop_mode_active: i32,
    pub has_curves: i32,
    pub has_master_curve: i32,
    pub has_rgb_curves: i32,
    pub edr_headroom: f32,
    pub edr_enabled: i32,
    pub has_gain_map: i32,
    pub gain_map_min: f32,
    pub gain_map_max: f32,
    pub gain_map_gamma: f32,
    pub gain_map_capacity_max: f32,
    pub emulsion_archetype: i32,
    pub emulsion_format: i32,
    pub emulsion_exposure: f32,
    pub emulsion_grain_mode: i32,
    pub grain_scale: f32,
    pub grain_size: f32,
    pub grain_amount: f32,
    pub is_intermediate: i32,
    pub split_toning_shadow_hue: f32,
    pub split_toning_shadow_sat: f32,
    pub split_toning_highlight_hue: f32,
    pub split_toning_highlight_sat: f32,
    pub split_toning_balance: f32,
    pub print_media_mode: i32,
    pub enlarger_filter_mode: i32,
    pub print_paper_grade: f32,
    pub print_base_warmth: f32,
    pub print_process_depth: f32,
    pub halation_mode: i32,
    pub rotation: i32,
    pub as_shot_temperature: f32,
    pub as_shot_tint: f32,
    pub has_tca: i32,
    pub tca_vr: f32,
    pub tca_vb: f32,
    pub tca_br: f32,
    pub tca_bb: f32,
    pub tca_cr: f32,
    pub tca_cb: f32,
    pub defringe_amount: f32,
    pub tca_correction_enabled: i32,
    pub clipping_overlay_active: i32,
    pub vignetting_correction_enabled: i32,
    pub has_vignetting: i32,
    pub vignetting_k1: f32,
    pub vignetting_k2: f32,
    pub vignetting_k3: f32,
    pub vignetting_k4: f32,
    pub soft_proof_enabled: i32,
    pub gamut_warning_enabled: i32,
    pub proof_intent: i32,
    pub pad0: f32,
    pub pad1: f32,
    pub pad2: f32,
}

/// Complete host-agnostic inputs required to pack `ShaderUniformsRaw`.
#[derive(Clone, Debug)]
pub struct UniformPackContext<'a> {
    pub edits: &'a EditSettings,
    pub image_aspect: f32,
    pub is_linear_raw: bool,
    pub is_original: bool,
    pub is_crop_tool_active: bool,
    pub is_intermediate: bool,
    pub lens_coefficients: Option<&'a LensCorrectionCoefficients>,
    pub lut_size: f32,
    pub baseline_sharpness: f32,
    pub edr_headroom: f32,
    pub edr_enabled: bool,
    pub has_gain_map: bool,
    pub gain_map_min: f32,
    pub gain_map_max: f32,
    pub gain_map_gamma: f32,
    pub gain_map_capacity_max: f32,
    pub as_shot_temperature: f32,
    pub as_shot_tint: f32,
    pub clipping_overlay_active: bool,
    pub soft_proof_enabled: bool,
    pub gamut_warning_enabled: bool,
    pub proof_intent: i32,
}

impl<'a> UniformPackContext<'a> {
    pub fn with_edits(edits: &'a EditSettings, image_aspect: f32) -> Self {
        Self {
            edits,
            image_aspect,
            is_linear_raw: false,
            is_original: false,
            is_crop_tool_active: false,
            is_intermediate: false,
            lens_coefficients: None,
            lut_size: 0.0,
            baseline_sharpness: 1.0,
            edr_headroom: 1.0,
            edr_enabled: false,
            has_gain_map: false,
            gain_map_min: 0.0,
            gain_map_max: 0.0,
            gain_map_gamma: 1.0,
            gain_map_capacity_max: 0.0,
            as_shot_temperature: 5500.0,
            as_shot_tint: 0.0,
            clipping_overlay_active: false,
            soft_proof_enabled: false,
            gamut_warning_enabled: false,
            proof_intent: 0,
        }
    }
}

impl ShaderUniformsRaw {
    /// Packs `EditSettings` and viewport state into the canonical 368-byte GPU uniform struct.
    pub fn pack(ctx: &UniformPackContext<'_>) -> Self {
        let identity = EditSettings::default();
        let edits = if ctx.is_intermediate {
            &identity
        } else {
            ctx.edits
        };

        let active_lens = if ctx.is_intermediate {
            None
        } else {
            ctx.lens_coefficients
        };

        let (distortion_model, k1, k2, k3, k4) = match active_lens {
            Some(coeff) if coeff.has_distortion => (
                if coeff.distortion_model == "ptlens" { 1 } else { 0 },
                coeff.distortion.first().copied().unwrap_or(0.0),
                coeff.distortion.get(1).copied().unwrap_or(0.0),
                coeff.distortion.get(2).copied().unwrap_or(0.0),
                coeff.distortion.get(3).copied().unwrap_or(0.0),
            ),
            _ => (0, 0.0, 0.0, 0.0, 0.0),
        };

        let (has_tca, tca_vr, tca_vb, tca_br, tca_bb, tca_cr, tca_cb) = match active_lens {
            Some(coeff) if coeff.has_tca => (
                1,
                coeff.tca.first().copied().unwrap_or(1.0),
                coeff.tca.get(1).copied().unwrap_or(1.0),
                coeff.tca.get(2).copied().unwrap_or(0.0),
                coeff.tca.get(3).copied().unwrap_or(0.0),
                coeff.tca.get(4).copied().unwrap_or(0.0),
                coeff.tca.get(5).copied().unwrap_or(0.0),
            ),
            _ => (0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0),
        };

        let (has_vignetting, vignetting_k1, vignetting_k2, vignetting_k3, vignetting_k4) =
            match active_lens {
                Some(coeff) if coeff.has_vignetting => (
                    1,
                    coeff.vignetting.first().copied().unwrap_or(0.0),
                    coeff.vignetting.get(1).copied().unwrap_or(0.0),
                    coeff.vignetting.get(2).copied().unwrap_or(0.0),
                    coeff.vignetting.get(3).copied().unwrap_or(0.0),
                ),
                _ => (0, 0.0, 0.0, 0.0, 0.0),
            };

        let halation_mode = if edits.emulsion_archetype == EmulsionArchetype::BaodingSilver100 {
            1
        } else if edits.emulsion_archetype == EmulsionArchetype::RochesterCinema500
            && edits.remjet_backing == RemjetBackingMode::Stripped
        {
            2
        } else {
            0
        };

        let has_master = is_curve_active(&edits.curves.master);
        let has_rgb = is_curve_active(&edits.curves.red)
            || is_curve_active(&edits.curves.green)
            || is_curve_active(&edits.curves.blue);
        let has_curves = has_master || has_rgb;

        let lut_enabled = i32::from(edits.lut_name.is_some() && ctx.lut_size > 0.0);

        Self {
            exposure: edits.exposure,
            temperature: edits.temperature,
            tint: edits.tint,
            contrast: edits.contrast,
            highlights: edits.highlights,
            shadows: edits.shadows,
            whites: edits.whites,
            blacks: edits.blacks,
            vibrance: edits.vibrance,
            saturation: edits.saturation,
            deep_blue: edits.deep_blue,
            foliage: edits.foliage,
            straighten_angle: edits.crop_angle.to_radians(),
            aspect_ratio: ctx.image_aspect,
            lens_correction_enabled: i32::from(!ctx.is_intermediate && edits.lens_correction_enabled),
            distortion_model,
            k1,
            k2,
            k3,
            k4,
            is_original: if ctx.is_original { 1.0 } else { 0.0 },
            is_linear_raw: i32::from(ctx.is_linear_raw),
            lut_enabled,
            lut_intensity: edits.lut_intensity,
            lut_size: ctx.lut_size,
            sharpening_amount: edits.sharpening_amount,
            sharpening_radius: edits.sharpening_radius,
            sharpening_masking: edits.sharpening_masking,
            noise_reduction: edits.noise_reduction,
            baseline_sharpness: ctx.baseline_sharpness,
            crop_left: edits.crop_left,
            crop_top: edits.crop_top,
            crop_right: edits.crop_right,
            crop_bottom: edits.crop_bottom,
            perspective_vertical: edits.perspective_vertical,
            perspective_horizontal: edits.perspective_horizontal,
            crop_constrain: i32::from(edits.crop_constrain),
            crop_mode_active: i32::from(ctx.is_crop_tool_active),
            has_curves: i32::from(has_curves),
            has_master_curve: i32::from(has_master),
            has_rgb_curves: i32::from(has_rgb),
            edr_headroom: ctx.edr_headroom,
            edr_enabled: i32::from(ctx.edr_enabled),
            has_gain_map: i32::from(ctx.has_gain_map),
            gain_map_min: ctx.gain_map_min,
            gain_map_max: ctx.gain_map_max,
            gain_map_gamma: ctx.gain_map_gamma,
            gain_map_capacity_max: ctx.gain_map_capacity_max,
            emulsion_archetype: edits.emulsion_archetype.id_number(),
            emulsion_format: edits.emulsion_format.id_number(),
            emulsion_exposure: edits.emulsion_exposure,
            emulsion_grain_mode: edits.emulsion_grain_mode.id_number(),
            grain_scale: edits.grain_scale,
            grain_size: edits.grain_size,
            grain_amount: edits.grain_amount,
            is_intermediate: i32::from(ctx.is_intermediate),
            split_toning_shadow_hue: edits.split_toning_shadow_hue,
            split_toning_shadow_sat: edits.split_toning_shadow_sat,
            split_toning_highlight_hue: edits.split_toning_highlight_hue,
            split_toning_highlight_sat: edits.split_toning_highlight_sat,
            split_toning_balance: edits.split_toning_balance,
            print_media_mode: edits.print_media.id_number(),
            enlarger_filter_mode: edits.enlarger_filter.id_number(),
            print_paper_grade: edits.print_paper_grade,
            print_base_warmth: edits.print_base_warmth,
            print_process_depth: edits.print_process_depth,
            halation_mode,
            rotation: edits.rotation,
            as_shot_temperature: ctx.as_shot_temperature,
            as_shot_tint: ctx.as_shot_tint,
            has_tca,
            tca_vr,
            tca_vb,
            tca_br,
            tca_bb,
            tca_cr,
            tca_cb,
            defringe_amount: edits.defringe_amount,
            tca_correction_enabled: i32::from(!ctx.is_intermediate && edits.tca_correction_enabled),
            clipping_overlay_active: i32::from(ctx.clipping_overlay_active),
            vignetting_correction_enabled: i32::from(
                !ctx.is_intermediate && edits.vignetting_correction_enabled,
            ),
            has_vignetting,
            vignetting_k1,
            vignetting_k2,
            vignetting_k3,
            vignetting_k4,
            soft_proof_enabled: i32::from(ctx.soft_proof_enabled),
            gamut_warning_enabled: i32::from(ctx.gamut_warning_enabled),
            proof_intent: ctx.proof_intent,
            pad0: 0.0,
            pad1: 0.0,
            pad2: 0.0,
        }
    }

    /// Serializes all 92 fields into a deterministic 368-byte little-endian buffer without `unsafe`.
    pub fn to_bytes(&self) -> [u8; SHADER_UNIFORMS_BYTE_SIZE] {
        struct Writer {
            buf: [u8; SHADER_UNIFORMS_BYTE_SIZE],
            cursor: usize,
        }
        impl Writer {
            #[inline]
            fn f(&mut self, v: f32) {
                self.buf[self.cursor..self.cursor + 4].copy_from_slice(&v.to_le_bytes());
                self.cursor += 4;
            }
            #[inline]
            fn i(&mut self, v: i32) {
                self.buf[self.cursor..self.cursor + 4].copy_from_slice(&v.to_le_bytes());
                self.cursor += 4;
            }
        }

        let mut w = Writer {
            buf: [0u8; SHADER_UNIFORMS_BYTE_SIZE],
            cursor: 0,
        };

        w.f(self.exposure);
        w.f(self.temperature);
        w.f(self.tint);
        w.f(self.contrast);
        w.f(self.highlights);
        w.f(self.shadows);
        w.f(self.whites);
        w.f(self.blacks);
        w.f(self.vibrance);
        w.f(self.saturation);
        w.f(self.deep_blue);
        w.f(self.foliage);
        w.f(self.straighten_angle);
        w.f(self.aspect_ratio);
        w.i(self.lens_correction_enabled);
        w.i(self.distortion_model);
        w.f(self.k1);
        w.f(self.k2);
        w.f(self.k3);
        w.f(self.k4);
        w.f(self.is_original);
        w.i(self.is_linear_raw);
        w.i(self.lut_enabled);
        w.f(self.lut_intensity);
        w.f(self.lut_size);
        w.f(self.sharpening_amount);
        w.f(self.sharpening_radius);
        w.f(self.sharpening_masking);
        w.f(self.noise_reduction);
        w.f(self.baseline_sharpness);
        w.f(self.crop_left);
        w.f(self.crop_top);
        w.f(self.crop_right);
        w.f(self.crop_bottom);
        w.f(self.perspective_vertical);
        w.f(self.perspective_horizontal);
        w.i(self.crop_constrain);
        w.i(self.crop_mode_active);
        w.i(self.has_curves);
        w.i(self.has_master_curve);
        w.i(self.has_rgb_curves);
        w.f(self.edr_headroom);
        w.i(self.edr_enabled);
        w.i(self.has_gain_map);
        w.f(self.gain_map_min);
        w.f(self.gain_map_max);
        w.f(self.gain_map_gamma);
        w.f(self.gain_map_capacity_max);
        w.i(self.emulsion_archetype);
        w.i(self.emulsion_format);
        w.f(self.emulsion_exposure);
        w.i(self.emulsion_grain_mode);
        w.f(self.grain_scale);
        w.f(self.grain_size);
        w.f(self.grain_amount);
        w.i(self.is_intermediate);
        w.f(self.split_toning_shadow_hue);
        w.f(self.split_toning_shadow_sat);
        w.f(self.split_toning_highlight_hue);
        w.f(self.split_toning_highlight_sat);
        w.f(self.split_toning_balance);
        w.i(self.print_media_mode);
        w.i(self.enlarger_filter_mode);
        w.f(self.print_paper_grade);
        w.f(self.print_base_warmth);
        w.f(self.print_process_depth);
        w.i(self.halation_mode);
        w.i(self.rotation);
        w.f(self.as_shot_temperature);
        w.f(self.as_shot_tint);
        w.i(self.has_tca);
        w.f(self.tca_vr);
        w.f(self.tca_vb);
        w.f(self.tca_br);
        w.f(self.tca_bb);
        w.f(self.tca_cr);
        w.f(self.tca_cb);
        w.f(self.defringe_amount);
        w.i(self.tca_correction_enabled);
        w.i(self.clipping_overlay_active);
        w.i(self.vignetting_correction_enabled);
        w.i(self.has_vignetting);
        w.f(self.vignetting_k1);
        w.f(self.vignetting_k2);
        w.f(self.vignetting_k3);
        w.f(self.vignetting_k4);
        w.i(self.soft_proof_enabled);
        w.i(self.gamut_warning_enabled);
        w.i(self.proof_intent);
        w.f(self.pad0);
        w.f(self.pad1);
        w.f(self.pad2);

        debug_assert_eq!(w.cursor, SHADER_UNIFORMS_BYTE_SIZE);
        w.buf
    }
}
