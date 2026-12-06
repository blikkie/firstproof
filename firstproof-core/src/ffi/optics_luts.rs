use crate::*;
use std::sync::Arc;

#[derive(uniffi::Record, Clone, Debug)]
pub struct LensCorrectionCoefficientsRecord {
    pub matched_model: Option<String>,
    pub distortion: Vec<f32>,
    pub tca: Vec<f32>,
    pub vignetting: Vec<f32>,
    pub distortion_model: String,
    pub has_distortion: bool,
    pub has_tca: bool,
    pub has_vignetting: bool,
}

impl From<lensfun::LensCorrectionCoefficients> for LensCorrectionCoefficientsRecord {
    fn from(c: lensfun::LensCorrectionCoefficients) -> Self {
        Self {
            matched_model: c.matched_model,
            distortion: c.distortion.to_vec(),
            tca: c.tca.to_vec(),
            vignetting: c.vignetting.to_vec(),
            distortion_model: c.distortion_model,
            has_distortion: c.has_distortion,
            has_tca: c.has_tca,
            has_vignetting: c.has_vignetting,
        }
    }
}

#[derive(uniffi::Object)]
pub struct FirstProofLensfun {
    inner: std::sync::Mutex<lensfun::LensfunDatabase>,
}

#[uniffi::export]
impl FirstProofLensfun {
    #[uniffi::constructor]
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            inner: std::sync::Mutex::new(lensfun::LensfunDatabase::new()),
        })
    }

    pub fn load_directory(&self, dir_path: String) -> u32 {
        self.inner
            .lock()
            .unwrap()
            .load_directory(&dir_path)
            .unwrap_or(0)
    }

    pub fn load_json_file(&self, path: String) -> bool {
        if let Ok(loaded) = lensfun::LensfunDatabase::from_json_file(&path) {
            let mut guard = self.inner.lock().unwrap();
            *guard = loaded;
            true
        } else {
            false
        }
    }

    pub fn load_xml_string(&self, xml_content: String) -> bool {
        self.inner
            .lock()
            .unwrap()
            .load_xml_string(&xml_content)
            .is_ok()
    }

    pub fn resolve_coefficients(
        &self,
        camera_make: String,
        camera_model: String,
        lens_model: String,
        focal_length: f32,
        aperture: Option<f32>,
    ) -> LensCorrectionCoefficientsRecord {
        self.inner
            .lock()
            .unwrap()
            .resolve_coefficients(&camera_make, &camera_model, &lens_model, focal_length, aperture)
            .into()
    }
}

#[uniffi::export]
pub fn check_connection() -> String {
    "First Proof Rust Core Connected!".to_string()
}

#[uniffi::export]
pub fn get_builtin_cube_lut_titles() -> Vec<String> {
    Vec::new()
}

#[uniffi::export]
pub fn get_builtin_cube_lut(_title: String, _size: u32) -> Option<CubeLutRecord> {
    None
}

#[uniffi::export]
pub fn get_global_lut_dir_path() -> String {
    lut::get_global_lut_dir().to_string_lossy().to_string()
}

#[uniffi::export]
pub fn discover_global_luts() -> Vec<LutRecord> {
    lut::discover_global_luts()
}

#[uniffi::export]
pub fn import_global_lut(source_path: String) -> Result<LutRecord, FirstProofError> {
    lut::import_global_lut(&source_path).map_err(|reason| FirstProofError::LutError { reason })
}

#[uniffi::export]
pub fn delete_global_lut(id_or_path: String) -> Result<bool, FirstProofError> {
    lut::delete_global_lut(&id_or_path).map_err(|reason| FirstProofError::LutError { reason })
}

#[uniffi::export]
pub fn rename_global_lut(id_or_path: String, new_title: String) -> Result<LutRecord, FirstProofError> {
    lut::rename_global_lut(&id_or_path, &new_title).map_err(|reason| FirstProofError::LutError { reason })
}

#[uniffi::export]
pub fn resolve_cube_lut(name_or_path: String) -> Option<CubeLutRecord> {
    lut::load_global_or_cube_lut(&name_or_path).ok().map(|l| {
        let data_rgba32f = l.to_rgba32f_bytes();
        CubeLutRecord {
            title: l.title,
            size: l.size as u32,
            data_rgba32f,
        }
    })
}

#[uniffi::export]
pub fn load_cube_lut(path: String) -> Option<CubeLutRecord> {
    resolve_cube_lut(path)
}


// MARK: - ColorSync Soft Proofing UniFFI Exports

#[uniffi::export]
pub fn discover_color_sync_profiles() -> Vec<IccProfileRecord> {
    proof::discover_icc_profiles()
}

#[uniffi::export]
pub fn import_color_sync_profile(source_path: String) -> Result<IccProfileRecord, FirstProofError> {
    proof::import_icc_profile(&source_path)
        .map_err(|e| FirstProofError::ColorSyncError { reason: e })
}

#[uniffi::export]
pub fn generate_soft_proof_3d_lut(
    profile_id_or_path: String,
    intent: ProofIntent,
    source_is_p3: bool,
    display_is_p3: bool,
    size: u32,
) -> Result<CubeLutRecord, FirstProofError> {
    proof::generate_soft_proof_lut(&profile_id_or_path, intent, source_is_p3, display_is_p3, size)
        .map_err(|e| FirstProofError::ColorSyncError { reason: e })
}

