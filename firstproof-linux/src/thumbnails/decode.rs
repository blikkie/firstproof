use std::path::Path;

use firstproof_core::raw::extract_metadata_fast;
use firstproof_core::raw_decoder::{RawDecoder, RawlerDecoder};
use firstproof_core::xmp::read_xmp_file;
use firstproof_engine::{
    decode_exif_orientation, develop_pixel_pipeline, evaluate_all_curves_lut, f16_to_f32,
    is_neutral_edits, is_raw_file_path, AllCurvesLutRecord, EditSettings,
};

use crate::io::{LoadedPhoto, PhotoPixels};

/// Decoded RGBA8 thumbnail pixels ready for GDK texture upload.
#[derive(Clone, Debug)]
pub struct ThumbnailRgba {
    pub width: u32,
    pub height: u32,
    pub rgba8: Vec<u8>,
}

/// Converts user-facing `EditSettings` (where neutral WB equals the camera's `as_shot` WB)
/// into the `5500K / 0` relative domain expected by `develop_pixel_pipeline` on pre-balanced
/// `RawSensorFrame::to_binned_linear_f16` buffers.
pub fn normalize_raw_thumbnail_edits(
    edits: &EditSettings,
    as_shot_temperature: f32,
    as_shot_tint: f32,
) -> EditSettings {
    let mut eff = edits.clone();
    eff.temperature = 5500.0 * (edits.temperature / as_shot_temperature.max(100.0));
    eff.tint = edits.tint - as_shot_tint;
    eff
}

/// Decodes a thumbnail directly through `firstproof-engine`'s Linear Rec.2020 + AgX pipeline
/// (using 2x2 Bayer box binning for RAW files — zero camera-JPEG flashing).
pub fn decode_thumbnail_rgba8(path: &Path, max_dim: u32) -> Result<ThumbnailRgba, String> {
    let target = max_dim.max(32);
    let path_str = path.to_string_lossy();
    let xmp_opt = crate::io::has_adjacent_xmp_sidecar(path)
        .then(|| read_xmp_file(path).ok())
        .flatten();

    if is_raw_file_path(&path_str) {
        let frame = RawlerDecoder.decode(path)?;
        let as_shot_temp = frame.as_shot_temperature();
        let as_shot_tint = frame.as_shot_tint();
        let (f16_buf, w, h) = frame.to_binned_linear_f16();

        let mut eff_edits = if let Some(ref xmp) = xmp_opt {
            let mut e = xmp.edits.clone();
            if xmp.as_shot_temperature.is_none()
                && (e.temperature - 5500.0).abs() < 1e-2
                && e.tint.abs() < 1e-2
            {
                e.temperature = as_shot_temp;
                e.tint = as_shot_tint;
            }
            normalize_raw_thumbnail_edits(&e, as_shot_temp, as_shot_tint)
        } else {
            EditSettings::default()
        };

        if let Some(orient) = frame.orientation {
            let ex = decode_exif_orientation(orient);
            if eff_edits.rotation == 0 && !eff_edits.flip_horizontal && !eff_edits.flip_vertical {
                eff_edits.rotation = ex.rotation;
                eff_edits.flip_horizontal = ex.flip_horizontal;
                eff_edits.flip_vertical = ex.flip_vertical;
            }
        }
        return Ok(develop_raw_f16_thumbnail(&f16_buf, w, h, &eff_edits, target));
    }

    let bytes =
        std::fs::read(path).map_err(|e| format!("Failed to read '{}': {e}", path.display()))?;
    let img = image::load_from_memory(&bytes)
        .map_err(|e| format!("Failed to decode thumbnail for '{}': {e}", path.display()))?;
    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    let mut eff_edits = xmp_opt.map(|x| x.edits).unwrap_or_default();
    if eff_edits.rotation == 0 && !eff_edits.flip_horizontal && !eff_edits.flip_vertical {
        if let Ok(meta) = extract_metadata_fast(path) {
            if let Some(orient) = meta.orientation {
                let ex = decode_exif_orientation(orient);
                eff_edits.rotation = ex.rotation;
                eff_edits.flip_horizontal = ex.flip_horizontal;
                eff_edits.flip_vertical = ex.flip_vertical;
            }
        }
    }
    Ok(develop_raster_thumbnail(&rgba, w, h, &eff_edits, target))
}

/// Re-renders a thumbnail directly from an in-memory `LoadedPhoto` and current `EditSettings`
/// without hitting disk when develop sliders commit.
pub fn render_thumbnail_from_loaded_photo(
    photo: &LoadedPhoto,
    edits: &EditSettings,
    max_dim: u32,
) -> ThumbnailRgba {
    let target = max_dim.max(32);
    match &*photo.pixels {
        PhotoPixels::RawF16(buf) => {
            let eff_edits = normalize_raw_thumbnail_edits(
                edits,
                photo.as_shot_temperature,
                photo.as_shot_tint,
            );
            develop_raw_f16_thumbnail(buf, photo.width, photo.height, &eff_edits, target)
        }
        PhotoPixels::RasterRgba8(buf) => {
            develop_raster_thumbnail(buf, photo.width, photo.height, edits, target)
        }
    }
}

/// Downsamples a Linear Rec.2020 `RGBA16F` frame to `<= max_dim` and develops via `develop_pixel_pipeline`.
pub fn develop_raw_f16_thumbnail(
    f16_buf: &[u16],
    src_w: u32,
    src_h: u32,
    edits: &EditSettings,
    max_dim: u32,
) -> ThumbnailRgba {
    let sw = src_w.max(1) as usize;
    let sh = src_h.max(1) as usize;
    let (tw, th) = fit_dimensions(sw, sh, max_dim.max(1) as usize);
    let curve_lut = evaluate_curves_if_active(edits);

    let mut rgba = Vec::with_capacity(tw * th * 4);
    for y in 0..th {
        let sy0 = (y * sh) / th;
        let sy1 = (((y + 1) * sh) / th).max(sy0 + 1).min(sh);
        for x in 0..tw {
            let sx0 = (x * sw) / tw;
            let sx1 = (((x + 1) * sw) / tw).max(sx0 + 1).min(sw);
            let mut r_acc = 0.0_f32;
            let mut g_acc = 0.0_f32;
            let mut b_acc = 0.0_f32;
            let mut count = 0u32;
            for sy in sy0..sy1 {
                for sx in sx0..sx1 {
                    let base = (sy * sw + sx) * 4;
                    if base + 2 < f16_buf.len() {
                        r_acc += f16_to_f32(f16_buf[base]).max(0.0);
                        g_acc += f16_to_f32(f16_buf[base + 1]).max(0.0);
                        b_acc += f16_to_f32(f16_buf[base + 2]).max(0.0);
                        count += 1;
                    }
                }
            }
            let inv = if count > 0 { 1.0 / count as f32 } else { 0.0 };
            let rgb = develop_pixel_pipeline(
                r_acc * inv,
                g_acc * inv,
                b_acc * inv,
                true,
                edits,
                curve_lut.as_ref(),
                None,
            );
            rgba.extend_from_slice(&[rgb[0], rgb[1], rgb[2], 255]);
        }
    }

    apply_geometry_transform(rgba, tw as u32, th as u32, edits)
}

fn develop_raster_thumbnail(
    src_rgba: &[u8],
    src_w: u32,
    src_h: u32,
    edits: &EditSettings,
    max_dim: u32,
) -> ThumbnailRgba {
    let sw = src_w.max(1) as usize;
    let sh = src_h.max(1) as usize;
    let (tw, th) = fit_dimensions(sw, sh, max_dim.max(1) as usize);
    let neutral = is_neutral_edits(edits);
    let curve_lut = if neutral {
        None
    } else {
        evaluate_curves_if_active(edits)
    };

    let mut rgba = Vec::with_capacity(tw * th * 4);
    for y in 0..th {
        let sy = (y * sh) / th;
        for x in 0..tw {
            let sx = (x * sw) / tw;
            let base = (sy * sw + sx) * 4;
            if base + 3 < src_rgba.len() {
                if neutral {
                    rgba.extend_from_slice(&[
                        src_rgba[base],
                        src_rgba[base + 1],
                        src_rgba[base + 2],
                        255,
                    ]);
                } else {
                    let rgb = develop_pixel_pipeline(
                        src_rgba[base] as f32 / 255.0,
                        src_rgba[base + 1] as f32 / 255.0,
                        src_rgba[base + 2] as f32 / 255.0,
                        false,
                        edits,
                        curve_lut.as_ref(),
                        None,
                    );
                    rgba.extend_from_slice(&[rgb[0], rgb[1], rgb[2], 255]);
                }
            } else {
                rgba.extend_from_slice(&[0, 0, 0, 255]);
            }
        }
    }

    apply_geometry_transform(rgba, tw as u32, th as u32, edits)
}

fn evaluate_curves_if_active(edits: &EditSettings) -> Option<AllCurvesLutRecord> {
    Some(evaluate_all_curves_lut(&edits.curves))
}

fn fit_dimensions(w: usize, h: usize, max_dim: usize) -> (usize, usize) {
    if w <= max_dim && h <= max_dim {
        return (w.max(1), h.max(1));
    }
    if w >= h {
        let nh = ((h * max_dim) / w).max(1);
        (max_dim, nh)
    } else {
        let nw = ((w * max_dim) / h).max(1);
        (nw, max_dim)
    }
}

pub(crate) fn apply_geometry_transform(
    rgba: Vec<u8>,
    w: u32,
    h: u32,
    edits: &EditSettings,
) -> ThumbnailRgba {
    let rot = edits.rotation.rem_euclid(360);
    if rot == 0 && !edits.flip_horizontal && !edits.flip_vertical {
        return ThumbnailRgba {
            width: w,
            height: h,
            rgba8: rgba,
        };
    }

    let sw = w as usize;
    let sh = h as usize;
    let (dw, dh) = if rot == 90 || rot == 270 {
        (sh, sw)
    } else {
        (sw, sh)
    };
    let mut out = vec![0u8; dw * dh * 4];
    for sy in 0..sh {
        for sx in 0..sw {
            let fx = if edits.flip_horizontal { sw - 1 - sx } else { sx };
            let fy = if edits.flip_vertical { sh - 1 - sy } else { sy };
            let (dx, dy) = match rot {
                90 => (sh - 1 - fy, fx),
                180 => (sw - 1 - fx, sh - 1 - fy),
                270 => (fy, sw - 1 - fx),
                _ => (fx, fy),
            };
            let src_i = (sy * sw + sx) * 4;
            let dst_i = (dy * dw + dx) * 4;
            out[dst_i..dst_i + 4].copy_from_slice(&rgba[src_i..src_i + 4]);
        }
    }

    ThumbnailRgba {
        width: dw as u32,
        height: dh as u32,
        rgba8: out,
    }
}
