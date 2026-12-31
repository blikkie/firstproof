use crate::*;
use std::path::Path;

#[derive(uniffi::Record, Clone, Debug)]
pub struct CubeLutRecord {
    pub title: String,
    pub size: u32,
    pub data_rgba32f: Vec<u8>,
}



/// Returns a deterministic signature of all edit settings for cache keying and invalidation.
/// Automatically serializes all current and future fields without manual tracking.
#[uniffi::export]
pub fn edits_cache_signature(edits: &EditSettings) -> String {
    serde_json::to_string(edits).unwrap_or_else(|_| format!("{:?}", edits))
}

/// Checks whether an EditSettings instance differs from default/as-shot settings.
#[uniffi::export]
pub fn edits_has_modifications(
    edits: &EditSettings,
    as_shot_temp: Option<f32>,
    as_shot_tint: Option<f32>,
) -> bool {
    let mut default = EditSettings::default();
    if let Some(temp) = as_shot_temp {
        default.temperature = temp;
    }
    if let Some(tint) = as_shot_tint {
        default.tint = tint;
    }
    edits != &default
}

/// Returns the canonical default EditSettings instance matching native First Proof defaults.
#[uniffi::export]
pub fn default_edit_settings() -> EditSettings {
    EditSettings::default()
}

/// Returns the full display name for an emulsion archetype and remjet backing mode.
#[uniffi::export]
pub fn get_emulsion_display_name(stock: EmulsionArchetype, remjet: RemjetBackingMode) -> String {
    stock.full_display_name(remjet).to_string()
}

/// Returns the abbreviated short display name for an emulsion archetype and remjet backing mode.
#[uniffi::export]
pub fn get_emulsion_short_display_name(stock: EmulsionArchetype, remjet: RemjetBackingMode) -> String {
    stock.short_display_name(remjet).to_string()
}

/// Returns the display name for a print media substrate mode.
#[uniffi::export]
pub fn get_print_media_display_name(media: PrintMediaMode) -> String {
    media.display_name().to_string()
}

/// Calculates photographic Kelvin temperature and tint from an unadjusted neutral pixel sample.
#[uniffi::export]
pub fn calculate_white_balance_from_sample(r: f32, g: f32, b: f32) -> WhiteBalanceResult {
    let res = firstproof_engine::auto::calculate_white_balance_from_sample(r, g, b);
    WhiteBalanceResult {
        temperature: res.temperature,
        tint: res.tint,
    }
}

/// Maps a relative Linear Rec.2020 white-balance result into the photo's camera Kelvin/Tint domain.
#[uniffi::export]
pub fn map_wb_to_camera_domain(
    wb: WhiteBalanceResult,
    is_linear_raw: bool,
    as_shot_temp: f32,
    as_shot_tint: f32,
) -> WhiteBalanceResult {
    let res = firstproof_engine::auto::map_wb_to_camera_domain(
        firstproof_engine::AutoWhiteBalanceResult {
            temperature: wb.temperature,
            tint: wb.tint,
        },
        is_linear_raw,
        as_shot_temp,
        as_shot_tint,
    );
    WhiteBalanceResult {
        temperature: res.temperature,
        tint: res.tint,
    }
}

/// Samples a clamped 3x3 patch from little-endian Linear Rec.2020 `RGBA16F` bytes and maps the
/// result relative to the RAW camera As-Shot temperature/tint domain.
#[uniffi::export]
pub fn sample_wb_from_f16_bytes_uv(
    width: u32,
    height: u32,
    data: Vec<u8>,
    u: f64,
    v: f64,
    as_shot_temp: f32,
    as_shot_tint: f32,
) -> Option<WhiteBalanceResult> {
    let raw = firstproof_engine::auto::sample_wb_from_f16_bytes_uv(width, height, &data, u, v)?;
    let mapped =
        firstproof_engine::auto::map_wb_to_camera_domain(raw, true, as_shot_temp, as_shot_tint);
    Some(WhiteBalanceResult {
        temperature: mapped.temperature,
        tint: mapped.tint,
    })
}

/// Samples a clamped 3x3 patch from gamma-encoded sRGB `RGBA8` bytes (converted to Linear
/// Rec.2020 to match `darkroom.wgsl`) and returns calibrated Kelvin temperature and tint.
#[uniffi::export]
pub fn sample_wb_from_srgb8_uv(
    width: u32,
    height: u32,
    data: Vec<u8>,
    u: f64,
    v: f64,
) -> Option<WhiteBalanceResult> {
    let raw = firstproof_engine::auto::sample_wb_from_srgb8_uv(width, height, &data, u, v)?;
    let mapped = firstproof_engine::auto::map_wb_to_camera_domain(raw, false, 5500.0, 0.0);
    Some(WhiteBalanceResult {
        temperature: mapped.temperature,
        tint: mapped.tint,
    })
}


#[uniffi::export]
pub fn decode_exif_orientation(orientation: u32) -> ExifOrientationRecord {
    firstproof_engine::decode_exif_orientation(orientation)
}

#[uniffi::export]
pub fn get_all_slider_specs() -> Vec<SliderSpec> {
    all_slider_specs()
}

#[uniffi::export]
pub fn get_slider_spec(id: AdjustmentId) -> SliderSpec {
    slider_spec(id)
}

#[uniffi::export]
pub fn slider_norm_to_value(id: AdjustmentId, norm: f64) -> f64 {
    slider_spec(id).normalized_to_value(norm)
}

#[uniffi::export]
pub fn slider_value_to_norm(id: AdjustmentId, value: f64) -> f64 {
    slider_spec(id).value_to_normalized(value)
}

#[uniffi::export]
pub fn slider_format_value(id: AdjustmentId, value: f64) -> String {
    slider_spec(id).format_value(value)
}

#[derive(uniffi::Record, Clone, Debug)]
pub struct UniformPackParamsRecord {
    pub image_aspect: f32,
    pub is_linear_raw: bool,
    pub is_original: bool,
    pub is_crop_tool_active: bool,
    pub is_intermediate: bool,
    pub lens_coefficients: Option<LensCorrectionCoefficients>,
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
    pub proof_intent: ProofIntent,
}

#[uniffi::export]
pub fn pack_edit_uniforms_bytes(edits: &EditSettings, params: UniformPackParamsRecord) -> Vec<u8> {
    let mut ctx = UniformPackContext::with_edits(edits, params.image_aspect);
    ctx.is_linear_raw = params.is_linear_raw;
    ctx.is_original = params.is_original;
    ctx.is_crop_tool_active = params.is_crop_tool_active;
    ctx.is_intermediate = params.is_intermediate;
    ctx.lens_coefficients = params.lens_coefficients.as_ref();
    ctx.lut_size = params.lut_size;
    ctx.baseline_sharpness = params.baseline_sharpness;
    ctx.edr_headroom = params.edr_headroom;
    ctx.edr_enabled = params.edr_enabled;
    ctx.has_gain_map = params.has_gain_map;
    ctx.gain_map_min = params.gain_map_min;
    ctx.gain_map_max = params.gain_map_max;
    ctx.gain_map_gamma = params.gain_map_gamma;
    ctx.gain_map_capacity_max = params.gain_map_capacity_max;
    ctx.as_shot_temperature = params.as_shot_temperature;
    ctx.as_shot_tint = params.as_shot_tint;
    ctx.clipping_overlay_active = params.clipping_overlay_active;
    ctx.soft_proof_enabled = params.soft_proof_enabled;
    ctx.gamut_warning_enabled = params.gamut_warning_enabled;
    ctx.proof_intent = match params.proof_intent {
        ProofIntent::RelativeColorimetric => 0,
        ProofIntent::Perceptual => 1,
        ProofIntent::AbsoluteColorimetric => 2,
    };
    ShaderUniformsRaw::pack(&ctx).to_bytes().to_vec()
}

#[uniffi::export]
pub fn convert_kelvin_to_mired_norm(kelvin: f64) -> f64 {
    kelvin_to_mired_norm(kelvin)
}

#[uniffi::export]
pub fn convert_mired_norm_to_kelvin(norm: f64) -> f64 {
    mired_norm_to_kelvin(norm)
}

#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct WhiteBalancePresetValuesRecord {
    pub temperature: f64,
    pub tint: f64,
}

#[uniffi::export]
pub fn calculate_target_crop_ratio(
    preset: CropAspectRatioPreset,
    image_aspect: f32,
    is_portrait: bool,
) -> Option<f32> {
    preset.target_ratio(image_aspect, is_portrait)
}

#[uniffi::export]
pub fn get_white_balance_preset_values(preset: WhiteBalancePreset) -> Option<WhiteBalancePresetValuesRecord> {
    preset.kelvin_and_tint().map(|(temperature, tint)| WhiteBalancePresetValuesRecord {
        temperature,
        tint,
    })
}

#[uniffi::export]
pub fn detect_white_balance_preset(
    temperature: f64,
    tint: f64,
    as_shot_temp: f64,
    as_shot_tint: f64,
) -> WhiteBalancePreset {
    WhiteBalancePreset::detect(temperature, tint, as_shot_temp, as_shot_tint)
}


#[derive(uniffi::Record)]
pub struct RawPreviewRecord {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
    pub is_linear_float: bool,
    pub as_shot_temperature: Option<f32>,
    pub as_shot_tint: Option<f32>,
    pub orientation: Option<u32>,
}

#[uniffi::export]
pub fn decode_raw_preview(path: String, max_dimension: Option<u32>) -> Option<RawPreviewRecord> {
    match export::decode_raw_preview_buffer(&path, max_dimension) {
        Ok((width, height, data)) => Some(RawPreviewRecord {
            width,
            height,
            data,
            is_linear_float: true,
            as_shot_temperature: None,
            as_shot_tint: None,
            orientation: None,
        }),
        Err(e) => {
            eprintln!("Failed to decode RAW preview for {}: {}", path, e);
            None
        }
    }
}

struct ActiveHistogramBuffer {
    width: u32,
    height: u32,
    data: Vec<u8>,
}

static ACTIVE_HISTOGRAM_BUFFER: std::sync::RwLock<Option<ActiveHistogramBuffer>> = std::sync::RwLock::new(None);

#[uniffi::export]
pub fn set_active_histogram_raw_buffer(width: u32, height: u32, data: Vec<u8>) {
    if let Ok(mut lock) = ACTIVE_HISTOGRAM_BUFFER.write() {
        *lock = Some(ActiveHistogramBuffer { width, height, data });
    }
}

#[uniffi::export]
pub fn clear_active_histogram_raw_buffer() {
    if let Ok(mut lock) = ACTIVE_HISTOGRAM_BUFFER.write() {
        *lock = None;
    }
}

#[uniffi::export]
pub fn compute_ev_histogram_active(
    exposure: f32,
    contrast: f32,
    highlights: f32,
    shadows: f32,
    whites: f32,
    blacks: f32,
    crop_left: f32,
    crop_top: f32,
    crop_right: f32,
    crop_bottom: f32,
    lens_correction_enabled: bool,
    tca_correction_enabled: bool,
    vignetting_correction_enabled: bool,
    vignetting_k1: f32,
    vignetting_k2: f32,
    vignetting_k3: f32,
) -> Option<EvHistogramRecord> {
    let lock = ACTIVE_HISTOGRAM_BUFFER.read().ok()?;
    let buf = lock.as_ref()?;
    firstproof_engine::histogram::compute_ev_histogram_from_f16_buffer(
        buf.width, buf.height, &buf.data,
        exposure, contrast, highlights, shadows, whites, blacks,
        crop_left, crop_top, crop_right, crop_bottom,
        lens_correction_enabled, tca_correction_enabled,
        vignetting_correction_enabled, vignetting_k1, vignetting_k2, vignetting_k3,
    )
}

#[uniffi::export]
pub fn decode_raw_preview_binned(path: String) -> Option<RawPreviewRecord> {
    match export::decode_raw_preview_binned_with_details(&path) {
        Ok((width, height, data, as_shot_temp, as_shot_tint, orientation)) => {
            if let Ok(mut lock) = ACTIVE_HISTOGRAM_BUFFER.write() {
                *lock = Some(ActiveHistogramBuffer {
                    width,
                    height,
                    data: data.clone(),
                });
            }
            Some(RawPreviewRecord {
                width,
                height,
                data,
                is_linear_float: true,
                as_shot_temperature: as_shot_temp,
                as_shot_tint,
                orientation,
            })
        }
        Err(e) => {
            eprintln!("Failed to decode binned RAW preview for {}: {}", path, e);
            None
        }
    }
}

#[uniffi::export]
pub fn compute_auto_adjustments(path: String) -> Option<auto::AutoAdjustments> {
    auto::compute_auto_adjustments_from_path(&path)
}

#[uniffi::export]
pub fn compute_auto_adjustments_from_buffer(width: u32, height: u32, data: Vec<u8>) -> Option<auto::AutoAdjustments> {
    Some(auto::compute_auto_adjustments_from_f16_buffer(width, height, &data))
}

#[uniffi::export]
pub fn compute_auto_white_balance(path: String) -> Option<WhiteBalanceResult> {
    auto::compute_auto_white_balance_from_path(&path)
}

#[uniffi::export]
pub fn compute_auto_white_balance_from_buffer(width: u32, height: u32, data: Vec<u8>) -> Option<WhiteBalanceResult> {
    Some(auto::compute_auto_white_balance_from_f16_buffer(width, height, &data))
}

#[uniffi::export]
pub fn compute_ev_histogram(
    width: u32,
    height: u32,
    data: Vec<u8>,
    exposure: f32,
    contrast: f32,
    highlights: f32,
    shadows: f32,
    whites: f32,
    blacks: f32,
    crop_left: f32,
    crop_top: f32,
    crop_right: f32,
    crop_bottom: f32,
    lens_correction_enabled: bool,
    tca_correction_enabled: bool,
    vignetting_correction_enabled: bool,
    vignetting_k1: f32,
    vignetting_k2: f32,
    vignetting_k3: f32,
) -> Option<EvHistogramRecord> {
    firstproof_engine::histogram::compute_ev_histogram_from_f16_buffer(
        width, height, &data, exposure, contrast, highlights, shadows, whites, blacks,
        crop_left, crop_top, crop_right, crop_bottom,
        lens_correction_enabled, tca_correction_enabled,
        vignetting_correction_enabled, vignetting_k1, vignetting_k2, vignetting_k3,
    )
}

#[uniffi::export]
pub fn get_as_shot_white_balance(path: String) -> Option<WhiteBalanceResult> {
    let decoder = crate::raw_decoder::RawlerDecoder;
    if let Ok(frame) = crate::raw_decoder::RawDecoder::decode(&decoder, Path::new(&path)) {
        Some(WhiteBalanceResult {
            temperature: frame.as_shot_temperature(),
            tint: frame.as_shot_tint(),
        })
    } else {
        None
    }
}


/// Executes a canonical [`DarkroomCommand`] in headless mode and returns a structured JSON response.
#[uniffi::export]
pub fn execute_darkroom_command_headless(json_str: String) -> String {
    let cmd = match DarkroomCommand::from_json(&json_str) {
        Ok(c) => c,
        Err(e) => return CommandResponse::error(e).to_json(),
    };

    match cmd {
        DarkroomCommand::InspectMetadata { path } => {
            let p = match path {
                Some(p) => p,
                None => return CommandResponse::error("Missing photo path for metadata inspection").to_json(),
            };
            match raw::extract_metadata(&p) {
                Ok(meta) => CommandResponse::ok(serde_json::json!({
                    "metadata": {
                        "camera_make": meta.camera_make,
                        "camera_model": meta.camera_model,
                        "lens_model": meta.lens_model,
                        "iso": meta.iso,
                        "aperture": meta.aperture,
                        "shutter_speed": meta.shutter_speed,
                        "focal_length": meta.focal_length,
                        "orientation": meta.orientation,
                        "raw_width": meta.raw_width,
                        "raw_height": meta.raw_height,
                    }
                })).to_json(),
                Err(e) => CommandResponse::error(format!("Failed to extract metadata: {:?}", e)).to_json(),
            }
        }
        DarkroomCommand::DevelopPhoto { input, output, settings, fast } => {
            let in_path = std::path::PathBuf::from(&input);
            if !in_path.exists() {
                return CommandResponse::error(format!("Input file not found: {}", input)).to_json();
            }
            let out_path = output.unwrap_or_else(|| {
                let stem = in_path.file_stem().and_then(|s| s.to_str()).unwrap_or("output");
                format!("{}_developed.tiff", stem)
            });
            let edits = settings.unwrap_or_default();
            let (demosaic_quality, render_tier) = if fast.unwrap_or(false) {
                (DemosaicQuality::Standard, RenderTier::Viewport)
            } else {
                (DemosaicQuality::Archival, RenderTier::ArchivalExport)
            };
            
            match export::export_photo_file_advanced(
                &input,
                &out_path,
                &edits,
                None,
                95,
                None,
                ExportColorSpace::Srgb,
                ExportRenderingIntent::Perceptual,
                false,
                demosaic_quality,
                render_tier,
            ) {
                Ok(_) => CommandResponse::ok(serde_json::json!({
                    "input": input,
                    "output_path": out_path,
                    "render_tier": format!("{:?}", render_tier),
                })).to_json(),
                Err(e) => CommandResponse::error(format!("Develop failed: {:?}", e)).to_json(),
            }
        }
        DarkroomCommand::ConvertToDng { input, output } => {
            let in_path = std::path::PathBuf::from(&input);
            if !in_path.exists() {
                return CommandResponse::error(format!("Input file not found: {}", input)).to_json();
            }
            let options = dng::DngConvertOptions {
                output_path: output.map(std::path::PathBuf::from),
                verify: true,
                ..Default::default()
            };
            match dng::convert_raw_to_dng(&input, &options) {
                Ok(report) => CommandResponse::ok(serde_json::json!({
                    "input": input,
                    "dng_path": report.dng_path.to_string_lossy().to_string(),
                    "source_size_bytes": report.source_size_bytes,
                    "dng_size_bytes": report.dng_size_bytes,
                    "compression_ratio": report.compression_ratio,
                    "verification_passed": report.verification_passed,
                })).to_json(),
                Err(e) => CommandResponse::error(format!("DNG conversion failed: {:?}", e)).to_json(),
            }
        }
        DarkroomCommand::ApplyEditDelta { delta } => {
            let mut settings = EditSettings::default();
            delta.apply_to(&mut settings);
            match serde_json::to_value(&settings) {
                Ok(val) => CommandResponse::ok(serde_json::json!({
                    "settings": val
                })).to_json(),
                Err(e) => CommandResponse::error(format!("Serialization failed: {}", e)).to_json(),
            }
        }
        DarkroomCommand::SetExposure { ev } => {
            let mut settings = EditSettings::default();
            settings.exposure = ev;
            match serde_json::to_value(&settings) {
                Ok(val) => CommandResponse::ok(serde_json::json!({
                    "exposure": ev,
                    "settings": val
                })).to_json(),
                Err(e) => CommandResponse::error(e.to_string()).to_json(),
            }
        }
        DarkroomCommand::SetTemperature { kelvin } => {
            let mut settings = EditSettings::default();
            settings.temperature = kelvin as f32;
            match serde_json::to_value(&settings) {
                Ok(val) => CommandResponse::ok(serde_json::json!({
                    "temperature": kelvin,
                    "settings": val
                })).to_json(),
                Err(e) => CommandResponse::error(e.to_string()).to_json(),
            }
        }
        DarkroomCommand::SetTint { tint } => {
            let mut settings = EditSettings::default();
            settings.tint = tint;
            match serde_json::to_value(&settings) {
                Ok(val) => CommandResponse::ok(serde_json::json!({
                    "tint": tint,
                    "settings": val
                })).to_json(),
                Err(e) => CommandResponse::error(e.to_string()).to_json(),
            }
        }
        DarkroomCommand::SetEmulsion { archetype, format, exposure } => {
            let mut settings = EditSettings::default();
            settings.emulsion_archetype = archetype;
            if let Some(f) = format { settings.emulsion_format = f; }
            if let Some(e) = exposure { settings.emulsion_exposure = e; }
            match serde_json::to_value(&settings) {
                Ok(val) => CommandResponse::ok(serde_json::json!({
                    "archetype": archetype,
                    "format": settings.emulsion_format,
                    "exposure": settings.emulsion_exposure,
                    "settings": val
                })).to_json(),
                Err(e) => CommandResponse::error(e.to_string()).to_json(),
            }
        }
        DarkroomCommand::SetPrintMedia { media, paper_grade, base_warmth, process_depth } => {
            let mut settings = EditSettings::default();
            settings.print_media = media;
            if let Some(g) = paper_grade { settings.print_paper_grade = g; }
            if let Some(w) = base_warmth { settings.print_base_warmth = w; }
            if let Some(d) = process_depth { settings.print_process_depth = d; }
            match serde_json::to_value(&settings) {
                Ok(val) => CommandResponse::ok(serde_json::json!({
                    "media": media,
                    "paper_grade": settings.print_paper_grade,
                    "base_warmth": settings.print_base_warmth,
                    "process_depth": settings.print_process_depth,
                    "settings": val
                })).to_json(),
                Err(e) => CommandResponse::error(e.to_string()).to_json(),
            }
        }
        other => {
            CommandResponse::error(format!(
                "Command '{:?}' requires an interactive darkroom session (connect via AppKit debug socket /tmp/firstproof-debug.sock)",
                other
            )).to_json()
        }
    }
}

