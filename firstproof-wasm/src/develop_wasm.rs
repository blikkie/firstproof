use crate::*;

#[wasm_bindgen]
pub fn evaluate_curves(curves_json: &str) -> Result<JsValue, JsValue> {
    let curves: ToneCurvesRecord = serde_json::from_str(curves_json)
        .map_err(|e| JsValue::from_str(&format!("Invalid curves JSON: {}", e)))?;
    let lut = evaluate_all_curves_lut(&curves);
    serde_wasm_bindgen::to_value(&lut).map_err(|e| JsValue::from_str(&e.to_string()))
}

#[wasm_bindgen]
pub fn parse_xmp(xml: &str) -> Result<JsValue, JsValue> {
    let xmp = parse_xmp_sidecar(xml).map_err(|e| JsValue::from_str(&e))?;
    serde_wasm_bindgen::to_value(&xmp).map_err(|e| JsValue::from_str(&e.to_string()))
}

#[wasm_bindgen]
pub fn generate_xmp(xmp_json: &str) -> Result<String, JsValue> {
    let xmp: XmpData = serde_json::from_str(xmp_json)
        .map_err(|e| JsValue::from_str(&format!("Invalid XMP JSON: {}", e)))?;
    Ok(generate_xmp_sidecar(&xmp))
}

fn is_curve_active(pts: &[CurvePointRecord]) -> bool {
    pts.len() > 2
        || (pts.len() == 2
            && ((pts[0].x - pts[0].y).abs() > 1e-4 || (pts[1].x - pts[1].y).abs() > 1e-4))
}

fn resolve_curves_lut(
    edits: &EditSettings,
    curves_lut_json: Option<String>,
) -> Result<Option<AllCurvesLutRecord>, JsValue> {
    if let Some(s) = curves_lut_json {
        if !s.is_empty() {
            let lut: AllCurvesLutRecord = serde_json::from_str(&s)
                .map_err(|e| JsValue::from_str(&format!("Invalid curves LUT JSON: {}", e)))?;
            return Ok(Some(lut));
        }
    }
    if is_curve_active(&edits.curves.master)
        || is_curve_active(&edits.curves.red)
        || is_curve_active(&edits.curves.green)
        || is_curve_active(&edits.curves.blue)
    {
        Ok(Some(evaluate_all_curves_lut(&edits.curves)))
    } else {
        Ok(None)
    }
}

#[wasm_bindgen]
pub fn evaluate_reference_frame(
    input_data: &[u8],
    is_linear_rec2020: bool,
    width: u32,
    height: u32,
    edits_json: &str,
    curves_lut_json: Option<String>,
) -> Result<Vec<u8>, JsValue> {
    let edits: EditSettings = serde_json::from_str(edits_json)
        .map_err(|e| JsValue::from_str(&format!("Invalid edits JSON: {}", e)))?;
    let curves_lut = resolve_curves_lut(&edits, curves_lut_json)?;
    Ok(firstproof_engine::develop_frame_pipeline(
        input_data,
        is_linear_rec2020,
        width,
        height,
        &edits,
        curves_lut.as_ref(),
    ))
}

#[wasm_bindgen]
pub fn evaluate_reference_pixel(
    r: f32,
    g: f32,
    b: f32,
    is_linear_rec2020: bool,
    edits_json: &str,
    curves_lut_json: Option<String>,
) -> Result<Vec<u8>, JsValue> {
    let edits: EditSettings = serde_json::from_str(edits_json)
        .map_err(|e| JsValue::from_str(&format!("Invalid edits JSON: {}", e)))?;
    let curves_lut = resolve_curves_lut(&edits, curves_lut_json)?;
    let rgb = firstproof_engine::develop_pixel_pipeline(
        r,
        g,
        b,
        is_linear_rec2020,
        &edits,
        curves_lut.as_ref(),
        None,
    );
    Ok(rgb.to_vec())
}

#[wasm_bindgen]
pub fn evaluate_display_luma(
    r: f32,
    g: f32,
    b: f32,
    is_linear_rec2020: bool,
    edits_json: &str,
) -> Result<f32, JsValue> {
    let edits: EditSettings = serde_json::from_str(edits_json)
        .map_err(|e| JsValue::from_str(&format!("Invalid edits JSON: {}", e)))?;
    Ok(firstproof_engine::evaluate_display_luma(
        r,
        g,
        b,
        is_linear_rec2020,
        &edits,
    ))
}

#[wasm_bindgen]
pub fn compute_auto_adjustments_from_u16(data: &js_sys::Uint16Array, width: u32, height: u32) -> JsValue {
    let u16_len = (width * height * 4) as usize;
    let target_len = u16_len.min(data.length() as usize);
    let mut vec = vec![0u16; target_len];
    data.copy_to(&mut vec);
    let adj = firstproof_engine::auto::compute_auto_adjustments_from_u16_slice(width, height, &vec);
    serde_wasm_bindgen::to_value(&adj).unwrap_or(JsValue::NULL)
}

#[wasm_bindgen]
pub fn compute_auto_adjustments_from_luminances(lums: &[f32]) -> JsValue {
    let adj = firstproof_engine::auto::compute_auto_adjustments_from_luminances(lums.to_vec());
    serde_wasm_bindgen::to_value(&adj).unwrap_or(JsValue::NULL)
}

#[wasm_bindgen]
pub fn compute_auto_white_balance_from_u16(data: &js_sys::Uint16Array, width: u32, height: u32) -> JsValue {
    let u16_len = (width * height * 4) as usize;
    let target_len = u16_len.min(data.length() as usize);
    let mut vec = vec![0u16; target_len];
    data.copy_to(&mut vec);
    let wb = firstproof_engine::auto::compute_auto_white_balance_from_u16_slice(width, height, &vec);
    serde_wasm_bindgen::to_value(&wb).unwrap_or(JsValue::NULL)
}

#[wasm_bindgen]
pub fn calculate_white_balance_from_sample(r: f32, g: f32, b: f32) -> JsValue {
    let wb = firstproof_engine::auto::calculate_white_balance_from_sample(r, g, b);
    serde_wasm_bindgen::to_value(&wb).unwrap_or(JsValue::NULL)
}

#[wasm_bindgen]
pub fn decode_exif_orientation(orientation: u32) -> JsValue {
    let rec = firstproof_engine::decode_exif_orientation(orientation);
    serde_wasm_bindgen::to_value(&rec).unwrap_or(JsValue::NULL)
}

#[wasm_bindgen]
pub fn extract_metadata_from_bytes(bytes: &[u8]) -> JsValue {
    let meta = firstproof_engine::extract_metadata_from_bytes(bytes);
    serde_wasm_bindgen::to_value(&meta).unwrap_or(JsValue::NULL)
}

#[wasm_bindgen]
pub fn get_all_adjustments() -> JsValue {
    serde_wasm_bindgen::to_value(&all_adjustments()).unwrap_or(JsValue::NULL)
}

#[wasm_bindgen]
pub fn get_adjustment_descriptor(id: &str) -> JsValue {
    serde_wasm_bindgen::to_value(&get_adjustment(id)).unwrap_or(JsValue::NULL)
}


#[wasm_bindgen]
pub fn compute_ev_histogram_from_bytes(
    data: &[u8],
    width: u32,
    height: u32,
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
) -> Result<JsValue, JsValue> {
    let record = firstproof_engine::histogram::compute_ev_histogram_from_f16_buffer(
        width,
        height,
        data,
        exposure,
        contrast,
        highlights,
        shadows,
        whites,
        blacks,
        crop_left,
        crop_top,
        crop_right,
        crop_bottom,
        lens_correction_enabled,
        tca_correction_enabled,
        vignetting_correction_enabled,
        vignetting_k1,
        vignetting_k2,
        vignetting_k3,
    )
    .ok_or_else(|| JsValue::from_str("Failed to compute EV histogram from buffer"))?;

    serde_wasm_bindgen::to_value(&record).map_err(|e| JsValue::from_str(&e.to_string()))
}

