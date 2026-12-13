use super::uniforms::{
    ShaderUniformsRaw, UniformPackContext, SHADER_UNIFORMS_BYTE_SIZE, SHADER_UNIFORMS_FIELD_COUNT,
};
use super::canonical_wgsl;
use crate::curve::CurvePointRecord;
use crate::lensfun::LensCorrectionCoefficients;
use crate::modes::{EmulsionArchetype, RemjetBackingMode};
use crate::settings::EditSettings;
use naga::front::wgsl;
use naga::valid::{Capabilities, ValidationFlags, Validator};
use std::mem::{offset_of, size_of};

#[test]
fn test_shader_uniforms_raw_matches_naga_wgsl_layout() {
    let source = canonical_wgsl();
    let module = wgsl::parse_str(source).expect("canonical WGSL parses");
    let mut validator = Validator::new(ValidationFlags::all(), Capabilities::all());
    let _info = validator.validate(&module).expect("canonical WGSL validates");

    let (_, ty) = module
        .types
        .iter()
        .find(|(_, ty)| ty.name.as_deref() == Some("ShaderUniforms"))
        .expect("ShaderUniforms struct present in canonical WGSL");

    let naga::TypeInner::Struct { members, span } = &ty.inner else {
        panic!("ShaderUniforms is not a struct");
    };

    assert_eq!(*span as usize, SHADER_UNIFORMS_BYTE_SIZE);
    assert_eq!(size_of::<ShaderUniformsRaw>(), SHADER_UNIFORMS_BYTE_SIZE);
    assert_eq!(members.len(), SHADER_UNIFORMS_FIELD_COUNT);

    let rust_layout: &[(&str, usize)] = &[
        ("exposure", offset_of!(ShaderUniformsRaw, exposure)),
        ("temperature", offset_of!(ShaderUniformsRaw, temperature)),
        ("tint", offset_of!(ShaderUniformsRaw, tint)),
        ("contrast", offset_of!(ShaderUniformsRaw, contrast)),
        ("highlights", offset_of!(ShaderUniformsRaw, highlights)),
        ("shadows", offset_of!(ShaderUniformsRaw, shadows)),
        ("whites", offset_of!(ShaderUniformsRaw, whites)),
        ("blacks", offset_of!(ShaderUniformsRaw, blacks)),
        ("vibrance", offset_of!(ShaderUniformsRaw, vibrance)),
        ("saturation", offset_of!(ShaderUniformsRaw, saturation)),
        ("deepBlue", offset_of!(ShaderUniformsRaw, deep_blue)),
        ("foliage", offset_of!(ShaderUniformsRaw, foliage)),
        ("straightenAngle", offset_of!(ShaderUniformsRaw, straighten_angle)),
        ("aspectRatio", offset_of!(ShaderUniformsRaw, aspect_ratio)),
        ("lensCorrectionEnabled", offset_of!(ShaderUniformsRaw, lens_correction_enabled)),
        ("distortionModel", offset_of!(ShaderUniformsRaw, distortion_model)),
        ("k1", offset_of!(ShaderUniformsRaw, k1)),
        ("k2", offset_of!(ShaderUniformsRaw, k2)),
        ("k3", offset_of!(ShaderUniformsRaw, k3)),
        ("k4", offset_of!(ShaderUniformsRaw, k4)),
        ("isOriginal", offset_of!(ShaderUniformsRaw, is_original)),
        ("isLinearRaw", offset_of!(ShaderUniformsRaw, is_linear_raw)),
        ("lutEnabled", offset_of!(ShaderUniformsRaw, lut_enabled)),
        ("lutIntensity", offset_of!(ShaderUniformsRaw, lut_intensity)),
        ("lutSize", offset_of!(ShaderUniformsRaw, lut_size)),
        ("sharpeningAmount", offset_of!(ShaderUniformsRaw, sharpening_amount)),
        ("sharpeningRadius", offset_of!(ShaderUniformsRaw, sharpening_radius)),
        ("sharpeningMasking", offset_of!(ShaderUniformsRaw, sharpening_masking)),
        ("noiseReduction", offset_of!(ShaderUniformsRaw, noise_reduction)),
        ("baselineSharpness", offset_of!(ShaderUniformsRaw, baseline_sharpness)),
        ("cropLeft", offset_of!(ShaderUniformsRaw, crop_left)),
        ("cropTop", offset_of!(ShaderUniformsRaw, crop_top)),
        ("cropRight", offset_of!(ShaderUniformsRaw, crop_right)),
        ("cropBottom", offset_of!(ShaderUniformsRaw, crop_bottom)),
        ("perspectiveVertical", offset_of!(ShaderUniformsRaw, perspective_vertical)),
        ("perspectiveHorizontal", offset_of!(ShaderUniformsRaw, perspective_horizontal)),
        ("cropConstrain", offset_of!(ShaderUniformsRaw, crop_constrain)),
        ("cropModeActive", offset_of!(ShaderUniformsRaw, crop_mode_active)),
        ("hasCurves", offset_of!(ShaderUniformsRaw, has_curves)),
        ("hasMasterCurve", offset_of!(ShaderUniformsRaw, has_master_curve)),
        ("hasRgbCurves", offset_of!(ShaderUniformsRaw, has_rgb_curves)),
        ("edrHeadroom", offset_of!(ShaderUniformsRaw, edr_headroom)),
        ("edrEnabled", offset_of!(ShaderUniformsRaw, edr_enabled)),
        ("hasGainMap", offset_of!(ShaderUniformsRaw, has_gain_map)),
        ("gainMapMin", offset_of!(ShaderUniformsRaw, gain_map_min)),
        ("gainMapMax", offset_of!(ShaderUniformsRaw, gain_map_max)),
        ("gainMapGamma", offset_of!(ShaderUniformsRaw, gain_map_gamma)),
        ("gainMapCapacityMax", offset_of!(ShaderUniformsRaw, gain_map_capacity_max)),
        ("emulsionArchetype", offset_of!(ShaderUniformsRaw, emulsion_archetype)),
        ("emulsionFormat", offset_of!(ShaderUniformsRaw, emulsion_format)),
        ("emulsionExposure", offset_of!(ShaderUniformsRaw, emulsion_exposure)),
        ("emulsionGrainMode", offset_of!(ShaderUniformsRaw, emulsion_grain_mode)),
        ("grainScale", offset_of!(ShaderUniformsRaw, grain_scale)),
        ("grainSize", offset_of!(ShaderUniformsRaw, grain_size)),
        ("grainAmount", offset_of!(ShaderUniformsRaw, grain_amount)),
        ("isIntermediate", offset_of!(ShaderUniformsRaw, is_intermediate)),
        ("splitToningShadowHue", offset_of!(ShaderUniformsRaw, split_toning_shadow_hue)),
        ("splitToningShadowSat", offset_of!(ShaderUniformsRaw, split_toning_shadow_sat)),
        ("splitToningHighlightHue", offset_of!(ShaderUniformsRaw, split_toning_highlight_hue)),
        ("splitToningHighlightSat", offset_of!(ShaderUniformsRaw, split_toning_highlight_sat)),
        ("splitToningBalance", offset_of!(ShaderUniformsRaw, split_toning_balance)),
        ("printMediaMode", offset_of!(ShaderUniformsRaw, print_media_mode)),
        ("enlargerFilterMode", offset_of!(ShaderUniformsRaw, enlarger_filter_mode)),
        ("printPaperGrade", offset_of!(ShaderUniformsRaw, print_paper_grade)),
        ("printBaseWarmth", offset_of!(ShaderUniformsRaw, print_base_warmth)),
        ("printProcessDepth", offset_of!(ShaderUniformsRaw, print_process_depth)),
        ("halationMode", offset_of!(ShaderUniformsRaw, halation_mode)),
        ("rotation", offset_of!(ShaderUniformsRaw, rotation)),
        ("asShotTemperature", offset_of!(ShaderUniformsRaw, as_shot_temperature)),
        ("asShotTint", offset_of!(ShaderUniformsRaw, as_shot_tint)),
        ("hasTca", offset_of!(ShaderUniformsRaw, has_tca)),
        ("tcaVr", offset_of!(ShaderUniformsRaw, tca_vr)),
        ("tcaVb", offset_of!(ShaderUniformsRaw, tca_vb)),
        ("tcaBr", offset_of!(ShaderUniformsRaw, tca_br)),
        ("tcaBb", offset_of!(ShaderUniformsRaw, tca_bb)),
        ("tcaCr", offset_of!(ShaderUniformsRaw, tca_cr)),
        ("tcaCb", offset_of!(ShaderUniformsRaw, tca_cb)),
        ("defringeAmount", offset_of!(ShaderUniformsRaw, defringe_amount)),
        ("tcaCorrectionEnabled", offset_of!(ShaderUniformsRaw, tca_correction_enabled)),
        ("clippingOverlayActive", offset_of!(ShaderUniformsRaw, clipping_overlay_active)),
        ("vignettingCorrectionEnabled", offset_of!(ShaderUniformsRaw, vignetting_correction_enabled)),
        ("hasVignetting", offset_of!(ShaderUniformsRaw, has_vignetting)),
        ("vignettingK1", offset_of!(ShaderUniformsRaw, vignetting_k1)),
        ("vignettingK2", offset_of!(ShaderUniformsRaw, vignetting_k2)),
        ("vignettingK3", offset_of!(ShaderUniformsRaw, vignetting_k3)),
        ("vignettingK4", offset_of!(ShaderUniformsRaw, vignetting_k4)),
        ("softProofEnabled", offset_of!(ShaderUniformsRaw, soft_proof_enabled)),
        ("gamutWarningEnabled", offset_of!(ShaderUniformsRaw, gamut_warning_enabled)),
        ("proofIntent", offset_of!(ShaderUniformsRaw, proof_intent)),
        ("pad0", offset_of!(ShaderUniformsRaw, pad0)),
        ("pad1", offset_of!(ShaderUniformsRaw, pad1)),
        ("pad2", offset_of!(ShaderUniformsRaw, pad2)),
    ];

    assert_eq!(rust_layout.len(), members.len());
    for (idx, (member, (expected_name, expected_offset))) in
        members.iter().zip(rust_layout.iter()).enumerate()
    {
        assert_eq!(
            member.name.as_deref(),
            Some(*expected_name),
            "field #{idx} name mismatch"
        );
        assert_eq!(
            member.offset as usize, *expected_offset,
            "field #{idx} ({expected_name}) byte offset mismatch"
        );
    }
}

fn read_f32_at(bytes: &[u8], offset: usize) -> f32 {
    f32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap())
}

fn read_i32_at(bytes: &[u8], offset: usize) -> i32 {
    i32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap())
}

#[test]
fn test_shader_uniforms_pack_and_byte_serialization() {
    let mut edits = EditSettings::default();
    edits.exposure = 1.25;
    edits.crop_angle = 15.0;
    edits.noise_reduction = 42.0;
    edits.split_toning_shadow_hue = 240.0;
    edits.emulsion_archetype = EmulsionArchetype::RochesterCinema500;
    edits.remjet_backing = RemjetBackingMode::Stripped;
    edits.lut_name = Some("Kodak2383".into());
    edits.lens_correction_enabled = true;
    edits.curves.master.push(CurvePointRecord { x: 0.5, y: 0.6 });

    let lens = LensCorrectionCoefficients {
        matched_model: Some("Test 35mm".into()),
        distortion: vec![-0.02, 0.01, 0.0, 0.0],
        tca: vec![1.001, 0.999],
        vignetting: vec![0.1, -0.05, 0.0],
        distortion_model: "ptlens".into(),
        has_distortion: true,
        has_tca: true,
        has_vignetting: true,
    };

    let mut ctx = UniformPackContext::with_edits(&edits, 1.5);
    ctx.is_linear_raw = true;
    ctx.lens_coefficients = Some(&lens);
    ctx.lut_size = 33.0;
    ctx.proof_intent = 2;

    let packed = ShaderUniformsRaw::pack(&ctx);
    let bytes = packed.to_bytes();

    assert!((read_f32_at(&bytes, offset_of!(ShaderUniformsRaw, exposure)) - 1.25).abs() < 1e-6);
    assert!(
        (read_f32_at(&bytes, offset_of!(ShaderUniformsRaw, straighten_angle))
            - 15.0_f32.to_radians())
        .abs()
            < 1e-6
    );
    assert_eq!(read_i32_at(&bytes, offset_of!(ShaderUniformsRaw, distortion_model)), 1);
    assert_eq!(read_i32_at(&bytes, offset_of!(ShaderUniformsRaw, lut_enabled)), 1);
    assert_eq!(
        read_f32_at(&bytes, offset_of!(ShaderUniformsRaw, noise_reduction)),
        42.0
    );
    assert_eq!(read_i32_at(&bytes, offset_of!(ShaderUniformsRaw, has_curves)), 1);
    assert_eq!(read_i32_at(&bytes, offset_of!(ShaderUniformsRaw, has_master_curve)), 1);
    assert_eq!(read_i32_at(&bytes, offset_of!(ShaderUniformsRaw, has_rgb_curves)), 0);
    assert_eq!(read_i32_at(&bytes, offset_of!(ShaderUniformsRaw, halation_mode)), 2);
    assert_eq!(
        read_f32_at(&bytes, offset_of!(ShaderUniformsRaw, split_toning_shadow_hue)),
        240.0
    );
    assert_eq!(read_i32_at(&bytes, offset_of!(ShaderUniformsRaw, proof_intent)), 2);
    assert_eq!(read_f32_at(&bytes, offset_of!(ShaderUniformsRaw, pad2)), 0.0);

    // Intermediate bypass resets edits & lens optics while preserving aspect ratio & flag
    ctx.is_intermediate = true;
    let inter = ShaderUniformsRaw::pack(&ctx);
    assert_eq!(inter.is_intermediate, 1);
    assert_eq!(inter.exposure, 0.0);
    assert_eq!(inter.lens_correction_enabled, 0);
    assert_eq!(inter.tca_correction_enabled, 0);
    assert_eq!(inter.has_curves, 0);
    assert_eq!(inter.aspect_ratio, 1.5);
}
