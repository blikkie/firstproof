use crate::*;
use scratchpad::with_scratchpad;

pub(crate) fn decode_raw_sensor_frame(slice: &[u8]) -> Option<RawSensorFrame> {
    RawSensorFrame::decode_from_bytes(slice)
}

fn decode_raw_binned_linear(slice: &[u8]) -> Option<(Vec<u16>, u32, u32)> {
    let frame = decode_raw_sensor_frame(slice)?;
    Some(frame.to_binned_linear_f16())
}

#[wasm_bindgen]
pub fn decode_raw_linear_from_scratchpad(input_len: usize) -> Result<JsValue, JsValue> {
    with_scratchpad(|buf| {
        let metadata = {
            let slice = buf
                .slice(0, input_len)
                .ok_or_else(|| JsValue::from_str("Input length exceeds scratchpad buffer capacity"))?;
            firstproof_engine::extract_metadata_from_bytes(slice)
        };

        let (linear_res, as_shot_temp, as_shot_tint) = {
            if let Some(slice) = buf.slice(0, input_len) {
                if let Some(frame) = decode_raw_sensor_frame(slice) {
                    let temp = frame.as_shot_temperature();
                    let tint = frame.as_shot_tint();
                    (Some(frame.to_binned_linear_f16()), Some(temp), Some(tint))
                } else {
                    (None, None, None)
                }
            } else {
                (None, None, None)
            }
        };

        if let Some((u16_pixels, bin_w, bin_h)) = linear_res {
            let bytes_needed = u16_pixels.len() * 2;
            let aligned_offset = (input_len + 15) & !15;
            let scratch_len = buf.len();
            if aligned_offset + bytes_needed > scratch_len {
                buf.resize(aligned_offset + bytes_needed);
            }
            if let Some(target_slice) = buf.slice_mut(aligned_offset, bytes_needed) {
                let u8_view = unsafe {
                    std::slice::from_raw_parts(
                        u16_pixels.as_ptr() as *const u8,
                        bytes_needed,
                    )
                };
                target_slice.copy_from_slice(u8_view);
                let res = RawLinearResultRecord {
                    linear_offset: aligned_offset as u64,
                    linear_len: bytes_needed as u64,
                    width: bin_w,
                    height: bin_h,
                    is_linear: true,
                    metadata,
                    as_shot_temperature: as_shot_temp,
                    as_shot_tint,
                };
                web_sys::console::log_1(&wasm_bindgen::JsValue::from_str(&format!(
                    "⚡ [RAW Linear Rec.2020 Event] Decoded uncompressed 16-bit linear RAW frame: {}x{} pixels ({} MB)",
                    bin_w, bin_h, (bytes_needed as f32 / 1024.0 / 1024.0)
                )));
                return serde_wasm_bindgen::to_value(&res).map_err(|e| JsValue::from_str(&e.to_string()));
            }
        }

        Err(JsValue::from_str("Failed to decode 16-bit linear RAW frame"))
    })
}

#[wasm_bindgen]
pub fn decode_raw_full_linear_from_scratchpad(input_len: usize) -> Result<JsValue, JsValue> {
    with_scratchpad(|buf| {
        let metadata = {
            let slice = buf
                .slice(0, input_len)
                .ok_or_else(|| JsValue::from_str("Input length exceeds scratchpad buffer capacity"))?;
            firstproof_engine::extract_metadata_from_bytes(slice)
        };

        let (linear_res, as_shot_temp, as_shot_tint) = {
            if let Some(slice) = buf.slice(0, input_len) {
                if let Some(frame) = decode_raw_sensor_frame(slice) {
                    let temp = frame.as_shot_temperature();
                    let tint = frame.as_shot_tint();
                    (Some(frame.to_full_demosaiced_linear_f16()), Some(temp), Some(tint))
                } else {
                    (None, None, None)
                }
            } else {
                (None, None, None)
            }
        };

        if let Some((u16_pixels, full_w, full_h)) = linear_res {
            let bytes_needed = u16_pixels.len() * 2;
            let aligned_offset = (input_len + 15) & !15;
            let scratch_len = buf.len();
            if aligned_offset + bytes_needed > scratch_len {
                buf.resize(aligned_offset + bytes_needed);
            }
            if let Some(target_slice) = buf.slice_mut(aligned_offset, bytes_needed) {
                let u8_view = unsafe {
                    std::slice::from_raw_parts(
                        u16_pixels.as_ptr() as *const u8,
                        bytes_needed,
                    )
                };
                target_slice.copy_from_slice(u8_view);
                let res = RawLinearResultRecord {
                    linear_offset: aligned_offset as u64,
                    linear_len: bytes_needed as u64,
                    width: full_w,
                    height: full_h,
                    is_linear: true,
                    metadata,
                    as_shot_temperature: as_shot_temp,
                    as_shot_tint,
                };
                web_sys::console::log_1(&wasm_bindgen::JsValue::from_str(&format!(
                    "⚡ [RAW Full Demosaic Rec.2020 Event] Decoded full-resolution 16-bit linear RAW frame: {}x{} pixels ({} MB)",
                    full_w, full_h, (bytes_needed as f32 / 1024.0 / 1024.0)
                )));
                return serde_wasm_bindgen::to_value(&res).map_err(|e| JsValue::from_str(&e.to_string()));
            }
        }

        Err(JsValue::from_str("Failed to decode full-resolution 16-bit linear RAW frame"))
    })
}


#[wasm_bindgen]
pub fn decode_preview_from_scratchpad(input_len: usize) -> Result<JsValue, JsValue> {
    with_scratchpad(|buf| {
        let metadata = {
            let slice = buf
                .slice(0, input_len)
                .ok_or_else(|| JsValue::from_str("Input length exceeds scratchpad buffer capacity"))?;
            firstproof_engine::extract_metadata_from_bytes(slice)
        };

        // 1. Try extracting high-res embedded preview JPEG
        let mut preview_offset = 0u64;
        let mut preview_len = 0u64;
        let mut width = 0u32;
        let mut height = 0u32;

        {
            if let Some(slice) = buf.slice(0, input_len) {
                if let Some((off, len)) = extract_preview_slice(slice) {
                    let preview_bytes = &slice[off..off + len];
                    if let Some((w, h)) = get_jpeg_dimensions(preview_bytes) {
                        if w >= 320 && h >= 240 {
                            preview_offset = off as u64;
                            preview_len = len as u64;
                            width = w;
                            height = h;
                        }
                    }
                }
            }
        }

        // 2. If embedded preview is missing or low-res (< 1920x1080), decode full RAW Bayer sensor frame via rawler
        if width == 0 || height == 0 {
            let raw_res = {
                if let Some(slice) = buf.slice(0, input_len) {
                    decode_raw_binned_linear(slice)
                } else {
                    None
                }
            };

            if let Some((u16_pixels, bin_w, bin_h)) = raw_res {
                let mut rgb_bytes = vec![0u8; (bin_w * bin_h * 3) as usize];
                for i in 0..(bin_w * bin_h) as usize {
                    let r_lin = f16_to_f32(u16_pixels[i * 4]);
                    let g_lin = f16_to_f32(u16_pixels[i * 4 + 1]);
                    let b_lin = f16_to_f32(u16_pixels[i * 4 + 2]);
                    rgb_bytes[i * 3] = (r_lin.clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0) as u8;
                    rgb_bytes[i * 3 + 1] = (g_lin.clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0) as u8;
                    rgb_bytes[i * 3 + 2] = (b_lin.clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0) as u8;
                }
                let mut jpeg_buf = Vec::new();
                let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg_buf, 90);
                if encoder.encode(&rgb_bytes, bin_w, bin_h, image::ColorType::Rgb8.into()).is_ok() {
                    let raw_len = jpeg_buf.len();
                    let scratch_len = buf.len();
                    if input_len + raw_len > scratch_len {
                        buf.resize(input_len + raw_len);
                    }
                    if let Some(target_slice) = buf.slice_mut(input_len, raw_len) {
                        target_slice.copy_from_slice(&jpeg_buf);
                        preview_offset = input_len as u64;
                        preview_len = raw_len as u64;
                        width = bin_w;
                        height = bin_h;
                    }
                }
            }
        }

        // 3. Fallback to embedded slice if rawler decoding was unavailable for this container format
        if width == 0 || height == 0 {
            if let Some(slice) = buf.slice(0, input_len) {
                if let Some((off, len)) = extract_preview_slice(slice) {
                    let preview_bytes = &slice[off..off + len];
                    if let Some((w, h)) = get_jpeg_dimensions(preview_bytes) {
                        preview_offset = off as u64;
                        preview_len = len as u64;
                        width = w;
                        height = h;
                    }
                }
            }
        }

        // 4. Fallback to image::load_from_memory for standard raster images (PNG, TIFF, standalone JPEG, WebP)
        if width == 0 || height == 0 {
            if let Some(slice) = buf.slice(0, input_len) {
                if let Ok(dyn_img) = image::load_from_memory(slice) {
                    let rgb = dyn_img.to_rgb8();
                    let orig_w = rgb.width();
                    let orig_h = rgb.height();
                    if orig_w > 0 && orig_h > 0 {
                        let max_dim = 1920u32;
                        let (prev_w, prev_h, prev_rgb) = if orig_w > max_dim || orig_h > max_dim {
                            let (target_w, target_h) = if orig_w >= orig_h {
                                (max_dim, ((orig_h as f32 * max_dim as f32) / orig_w as f32).round().max(1.0) as u32)
                            } else {
                                (((orig_w as f32 * max_dim as f32) / orig_h as f32).round().max(1.0) as u32, max_dim)
                            };
                            let resized = image::imageops::resize(&rgb, target_w, target_h, image::imageops::FilterType::Triangle);
                            (target_w, target_h, resized.into_raw())
                        } else {
                            (orig_w, orig_h, rgb.into_raw())
                        };

                        let mut jpeg_buf = Vec::new();
                        let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg_buf, 90);
                        if encoder.encode(&prev_rgb, prev_w, prev_h, image::ColorType::Rgb8.into()).is_ok() {
                            let raw_len = jpeg_buf.len();
                            let scratch_len = buf.len();
                            let aligned_offset = (input_len + 15) & !15;
                            if aligned_offset + raw_len > scratch_len {
                                buf.resize(aligned_offset + raw_len);
                            }
                            if let Some(target_slice) = buf.slice_mut(aligned_offset, raw_len) {
                                target_slice.copy_from_slice(&jpeg_buf);
                                preview_offset = aligned_offset as u64;
                                preview_len = raw_len as u64;
                                width = orig_w;
                                height = orig_h;
                            }
                        }
                    }
                }
            }
        }

        let mut metadata = metadata;
        if metadata.raw_width.is_none() && width > 0 {
            metadata.raw_width = Some(width);
        }
        if metadata.raw_height.is_none() && height > 0 {
            metadata.raw_height = Some(height);
        }
        if metadata.orientation.is_none() {
            metadata.orientation = Some(1);
        }

        let res = PreviewResultRecord {
            preview_offset,
            preview_len,
            width,
            height,
            is_jpeg: true,
            metadata,
        };

        serde_wasm_bindgen::to_value(&res).map_err(|e| JsValue::from_str(&e.to_string()))
    })
}

