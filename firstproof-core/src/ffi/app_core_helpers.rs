use firstproof_app_core::SidebarCounts;
use firstproof_engine::EditSettings;

#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct PrintFitRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[uniffi::export]
pub fn compute_print_fit_rect(page_w: f64, page_h: f64, img_w: u32, img_h: u32) -> PrintFitRect {
    let (x, y, width, height) =
        firstproof_app_core::compute_print_fit_rect(page_w, page_h, img_w, img_h);
    PrintFitRect {
        x,
        y,
        width,
        height,
    }
}

#[uniffi::export]
pub fn is_landscape_after_edits(width: u32, height: u32, edits: EditSettings) -> bool {
    firstproof_app_core::is_landscape_after_edits(width, height, &edits)
}

#[uniffi::export]
pub fn suggest_print_pdf_basename(paths: Vec<String>) -> String {
    let path_bufs: Vec<std::path::PathBuf> =
        paths.into_iter().map(std::path::PathBuf::from).collect();
    firstproof_app_core::suggest_print_pdf_basename(&path_bufs)
}

#[uniffi::export]
pub fn ensure_pdf_extension(path: String) -> String {
    firstproof_app_core::ensure_pdf_extension(std::path::PathBuf::from(path))
        .to_string_lossy()
        .into_owned()
}

#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct SplitToningPresetRecord {
    pub id: String,
    pub name: String,
    pub subtitle: String,
    pub shadow_hue: f32,
    pub shadow_sat: f32,
    pub highlight_hue: f32,
    pub highlight_sat: f32,
    pub balance: f32,
}

#[uniffi::export]
pub fn get_split_toning_presets() -> Vec<SplitToningPresetRecord> {
    firstproof_app_core::SPLIT_TONING_PRESETS
        .iter()
        .map(|p| SplitToningPresetRecord {
            id: p.id.to_string(),
            name: p.name.to_string(),
            subtitle: p.subtitle.to_string(),
            shadow_hue: p.shadow_hue,
            shadow_sat: p.shadow_sat,
            highlight_hue: p.highlight_hue,
            highlight_sat: p.highlight_sat,
            balance: p.balance,
        })
        .collect()
}

#[derive(uniffi::Record, Clone, Copy, Debug, PartialEq, Eq)]
pub struct SoftProofToggleState {
    pub is_soft_proof_active: bool,
    pub is_gamut_warning_active: bool,
}

#[uniffi::export]
pub fn resolve_soft_proof_toggles(
    current_proof: bool,
    current_gamut: bool,
    next_value: bool,
    is_gamut_toggle: bool,
) -> SoftProofToggleState {
    let (is_soft_proof_active, is_gamut_warning_active) =
        firstproof_app_core::resolve_soft_proof_toggles(
            current_proof,
            current_gamut,
            next_value,
            is_gamut_toggle,
        );
    SoftProofToggleState {
        is_soft_proof_active,
        is_gamut_warning_active,
    }
}

#[uniffi::export]
pub fn read_xmp_byte_size(image_path: String) -> Option<u64> {
    crate::sidecar_io::read_xmp_byte_size(std::path::Path::new(&image_path))
}

#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct DevelopDefaultsRecord {
    pub default_auto_distortion: bool,
    pub default_auto_tca: bool,
    pub default_auto_vignetting: bool,
    pub default_look_lut_name: Option<String>,
    pub default_look_lut_intensity: f32,
}

impl From<DevelopDefaultsRecord> for crate::sidecar_io::DevelopDefaults {
    fn from(d: DevelopDefaultsRecord) -> Self {
        Self {
            default_auto_distortion: d.default_auto_distortion,
            default_auto_tca: d.default_auto_tca,
            default_auto_vignetting: d.default_auto_vignetting,
            default_look_lut_name: d.default_look_lut_name,
            default_look_lut_intensity: d.default_look_lut_intensity,
        }
    }
}

#[uniffi::export]
pub fn resolve_initial_edits_with_defaults(
    xmp_edits: Option<EditSettings>,
    as_shot_temp: f32,
    as_shot_tint: f32,
    exif_rotation: i32,
    exif_flip_h: bool,
    exif_flip_v: bool,
    defaults: DevelopDefaultsRecord,
) -> EditSettings {
    crate::sidecar_io::resolve_initial_edits(
        xmp_edits,
        as_shot_temp,
        as_shot_tint,
        exif_rotation,
        exif_flip_h,
        exif_flip_v,
        &defaults.into(),
    )
}

#[uniffi::export]
pub fn compute_sidebar_counts(items: Vec<firstproof_app_core::LibraryPhotoItem>) -> SidebarCounts {
    firstproof_app_core::compute_sidebar_counts(&items)
}

#[uniffi::export]
pub fn gate_lens_coefficients(
    coeffs: Option<crate::LensCorrectionCoefficientsRecord>,
    edits: EditSettings,
) -> Option<crate::LensCorrectionCoefficientsRecord> {
    let c = coeffs?;
    let (has_distortion, has_tca, has_vignetting) = crate::sidecar_io::gate_lens_flags(
        c.has_distortion,
        c.has_tca,
        c.has_vignetting,
        &edits,
    )?;
    Some(crate::LensCorrectionCoefficientsRecord {
        has_distortion,
        has_tca,
        has_vignetting,
        ..c
    })
}
