use wasm_bindgen::prelude::*;

pub mod scratchpad;

pub use firstproof_engine::{
    all_adjustments, develop_raster_image_archival, evaluate_all_curves_lut, evaluate_curve_lut,
    extract_preview_slice, generate_xmp_sidecar, get_adjustment, get_jpeg_dimensions,
    kelvin_to_mired_norm, mired_norm_to_kelvin, parse_xmp_sidecar, AdjustmentDescriptor,
    AllCurvesLutRecord, AutoAdjustments, AutoWhiteBalanceResult, CfaPattern,
    CropAspectRatioPreset, CurvePointRecord, DemosaicQuality, EditSettings, EmulsionArchetype,
    EmulsionFormat, EnlargerFilterMode, EvHistogramRecord, ExifOrientationRecord, ExportColorSpace,
    ExportRenderingIntent, f16_to_f32, f32_to_f16, ImageMetadataRecord, LensCorrectionCoefficients,
    LensfunDatabase, PreviewResultRecord, PrintMediaMode, RawLinearResultRecord, RawSensorFrame,
    RemjetBackingMode, RenderTier, ScaleMode, ToneCurvesRecord, WhiteBalancePreset,
    WorkspaceCategory, XmpData,
};
use scratchpad::with_scratchpad;

#[wasm_bindgen]
pub fn init_scratchpad(capacity_mb: u32) -> *mut u8 {
    let bytes = (capacity_mb as usize) * 1024 * 1024;
    with_scratchpad(|buf| {
        buf.resize(bytes);
        buf.ptr()
    })
}

#[wasm_bindgen]
pub fn get_scratchpad_ptr() -> *mut u8 {
    with_scratchpad(|buf| buf.ptr())
}

#[wasm_bindgen]
pub fn get_scratchpad_len() -> usize {
    with_scratchpad(|buf| buf.len())
}

#[wasm_bindgen]
pub fn get_scratchpad_u16_slice(offset: usize, u16_len: usize) -> js_sys::Uint16Array {
    with_scratchpad(|buf| {
        let byte_len = u16_len * 2;
        if let Some(slice) = buf.slice(offset, byte_len) {
            let u16_slice = unsafe {
                std::slice::from_raw_parts(slice.as_ptr() as *const u16, u16_len)
            };
            js_sys::Uint16Array::from(u16_slice)
        } else {
            js_sys::Uint16Array::new_with_length(0)
        }
    })
}

#[wasm_bindgen]
pub fn get_scratchpad_u8_slice(offset: usize, len: usize) -> js_sys::Uint8Array {
    with_scratchpad(|buf| {
        if let Some(slice) = buf.slice(offset, len) {
            js_sys::Uint8Array::from(slice)
        } else {
            js_sys::Uint8Array::new_with_length(0)
        }
    })
}

#[wasm_bindgen]
pub fn copy_into_scratchpad(offset: usize, bytes: &js_sys::Uint8Array) -> usize {
    with_scratchpad(|buf| {
        let len = bytes.byte_length() as usize;
        if offset + len > buf.len() {
            buf.resize(offset + len);
        }
        if let Some(slice) = buf.slice_mut(offset, len) {
            bytes.copy_to(slice);
            len
        } else {
            0
        }
    })
}

pub fn copy_into_scratchpad_bytes(offset: usize, bytes: &[u8]) -> usize {
    with_scratchpad(|buf| {
        let len = bytes.len();
        if offset + len > buf.len() {
            buf.resize(offset + len);
        }
        if let Some(slice) = buf.slice_mut(offset, len) {
            slice.copy_from_slice(bytes);
            len
        } else {
            0
        }
    })
}


mod app_core_wasm;
mod develop_wasm;
mod export_wasm;
mod lens_preset_wasm;
mod raw_wasm;
#[cfg(test)]
mod tests;

pub use app_core_wasm::*;
pub use develop_wasm::*;
pub use export_wasm::*;
pub use lens_preset_wasm::*;
pub use raw_wasm::*;
