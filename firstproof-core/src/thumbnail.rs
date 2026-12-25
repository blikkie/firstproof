use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::UNIX_EPOCH;

use firstproof_engine::{
    decode_exif_orientation, develop_pixel_pipeline, evaluate_all_curves_lut, f16_to_f32,
    is_neutral_edits, is_raw_file_path, EditSettings,
};

use crate::raw::extract_metadata_fast;
use crate::raw_decoder::{RawDecoder, RawlerDecoder};
use crate::sidecar_io::has_adjacent_xmp_sidecar;
use crate::xmp::read_xmp_file;

/// Decoded RGBA8 thumbnail pixels ready for platform texture upload.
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
    let xmp_opt = has_adjacent_xmp_sidecar(path)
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

/// Sanitizes linear IEEE 754 `f16` samples by clamping `NaN`/negative values to `0.0`
/// and `+Inf` to the maximum finite `f16` value (`65504.0`).
fn sanitize_linear_f16(bits: u16) -> f32 {
    let v = f16_to_f32(bits);
    if v.is_nan() || v <= 0.0 {
        0.0
    } else if v.is_infinite() {
        65504.0
    } else {
        v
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
    let curve_lut = Some(evaluate_all_curves_lut(&edits.curves));

    let out_len = tw.checked_mul(th).and_then(|n| n.checked_mul(4)).unwrap_or(0);
    let mut rgba = Vec::with_capacity(out_len);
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
                    let Some(base) = sy
                        .checked_mul(sw)
                        .and_then(|r| r.checked_add(sx))
                        .and_then(|i| i.checked_mul(4))
                    else {
                        continue;
                    };
                    if base.checked_add(2).is_some_and(|end| end < f16_buf.len()) {
                        r_acc += sanitize_linear_f16(f16_buf[base]);
                        g_acc += sanitize_linear_f16(f16_buf[base + 1]);
                        b_acc += sanitize_linear_f16(f16_buf[base + 2]);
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

/// Downsamples an sRGB `RGBA8` frame to `<= max_dim` and develops via `develop_pixel_pipeline` (bypassing when neutral).
pub fn develop_raster_thumbnail(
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
    let curve_lut = (!neutral).then(|| evaluate_all_curves_lut(&edits.curves));

    let out_len = tw.checked_mul(th).and_then(|n| n.checked_mul(4)).unwrap_or(0);
    let mut rgba = Vec::with_capacity(out_len);
    for y in 0..th {
        let sy = (y * sh) / th;
        for x in 0..tw {
            let sx = (x * sw) / tw;
            let base = sy
                .checked_mul(sw)
                .and_then(|r| r.checked_add(sx))
                .and_then(|i| i.checked_mul(4));
            if let Some(base) = base.filter(|b| b.checked_add(3).is_some_and(|e| e < src_rgba.len()))
            {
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

fn fit_dimensions(w: usize, h: usize, max_dim: usize) -> (usize, usize) {
    if w <= max_dim && h <= max_dim {
        return (w.max(1), h.max(1));
    }
    if w >= h {
        let nh = ((h as u64 * max_dim as u64) / w as u64).max(1) as usize;
        (max_dim, nh)
    } else {
        let nw = ((w as u64 * max_dim as u64) / h as u64).max(1) as usize;
        (nw, max_dim)
    }
}

pub fn apply_geometry_transform(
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
    let expected_len = sw.checked_mul(sh).and_then(|n| n.checked_mul(4)).unwrap_or(0);
    if expected_len == 0 || rgba.len() < expected_len {
        return ThumbnailRgba {
            width: w,
            height: h,
            rgba8: rgba,
        };
    }
    let (dw, dh) = if rot == 90 || rot == 270 {
        (sh, sw)
    } else {
        (sw, sh)
    };
    let mut out = vec![0u8; expected_len];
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

static THUMB_TMP_SEQ: AtomicU64 = AtomicU64::new(1);

fn file_stamp(path: &Path) -> (u64, u128) {
    match fs::metadata(path) {
        Ok(m) => {
            let size = m.len();
            let nanos = m
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            (size, nanos)
        }
        Err(_) => (0, 0),
    }
}

fn fnv1a_128_mix(hash: &mut u128, bytes: &[u8]) {
    const PRIME: u128 = 0x0000_0000_0100_0000_0000_0000_0000_013b;
    for &b in bytes {
        *hash ^= u128::from(b);
        *hash = hash.wrapping_mul(PRIME);
    }
    *hash ^= 0xff;
    *hash = hash.wrapping_mul(PRIME);
}

fn mix_existing_xmp_stamps(hash: &mut u128, photo_path: &Path) {
    let ext_sidecar = PathBuf::from(format!("{}.xmp", photo_path.to_string_lossy()));
    let (ext_size, ext_ns) = file_stamp(&ext_sidecar);
    fnv1a_128_mix(hash, b"ext");
    fnv1a_128_mix(hash, &ext_size.to_le_bytes());
    fnv1a_128_mix(hash, &ext_ns.to_le_bytes());

    let stem_sidecar = photo_path.with_extension("xmp");
    if stem_sidecar != ext_sidecar {
        let (stem_size, stem_ns) = file_stamp(&stem_sidecar);
        fnv1a_128_mix(hash, b"stem");
        fnv1a_128_mix(hash, &stem_size.to_le_bytes());
        fnv1a_128_mix(hash, &stem_ns.to_le_bytes());
    }
}

/// Computes a deterministic 128-bit cache key incorporating canonical path, source mtime/size,
/// both possible XMP sidecar stamps (`<file>.<ext>.xmp` and `<stem>.xmp`), and `max_dim`.
pub fn thumbnail_cache_key(photo_path: &Path, max_dim: u32) -> String {
    let mut hash: u128 = 0x6c62_272e_07bb_0142_62b8_2175_6295_c58d;
    fnv1a_128_mix(&mut hash, b"v2");
    let canonical = fs::canonicalize(photo_path).unwrap_or_else(|_| photo_path.to_path_buf());
    fnv1a_128_mix(&mut hash, canonical.to_string_lossy().as_bytes());
    let (src_size, src_ns) = file_stamp(photo_path);
    fnv1a_128_mix(&mut hash, &src_size.to_le_bytes());
    fnv1a_128_mix(&mut hash, &src_ns.to_le_bytes());
    mix_existing_xmp_stamps(&mut hash, photo_path);
    fnv1a_128_mix(&mut hash, &max_dim.to_le_bytes());
    format!("{hash:032x}")
}

/// Returns the on-disk `.jpg` path inside `cache_dir` for `photo_path` and `max_dim`.
pub fn thumbnail_cache_file_path(cache_dir: &Path, photo_path: &Path, max_dim: u32) -> PathBuf {
    cache_dir.join(format!("{}.jpg", thumbnail_cache_key(photo_path, max_dim)))
}

/// Reads existing encoded disk-cache thumbnails for `source_paths` before files move or vanish.
pub fn snapshot_disk_cached_thumbnails(
    cache_dir: &Path,
    source_paths: &[String],
    max_dim: u32,
) -> HashMap<String, Vec<u8>> {
    let mut snapshots = HashMap::new();
    for source in source_paths {
        let key_path = thumbnail_cache_file_path(cache_dir, Path::new(source), max_dim);
        if let Ok(bytes) = fs::read(key_path) {
            snapshots.insert(source.clone(), bytes);
        }
    }
    snapshots
}

/// Atomically writes rendered disk-cache thumbnails under each transferred destination path's
/// cache key so imported or exported photos retain their developed appearance without falling
/// back to embedded camera JPEGs.
pub fn migrate_disk_cached_thumbnails(
    cache_dir: &Path,
    pairs: &[crate::db::TransferredPhotoRecord],
    pre_captured: &HashMap<String, Vec<u8>>,
    max_dim: u32,
) -> usize {
    if pairs.is_empty() || fs::create_dir_all(cache_dir).is_err() {
        return 0;
    }

    let mut migrated = 0usize;
    for pair in pairs {
        let dest = Path::new(&pair.dest_path);
        if !dest.exists() {
            continue;
        }
        let bytes = if let Some(buf) = pre_captured.get(&pair.source_path) {
            buf.clone()
        } else {
            let src_cache = thumbnail_cache_file_path(cache_dir, Path::new(&pair.source_path), max_dim);
            match fs::read(src_cache) {
                Ok(buf) => buf,
                Err(_) => continue,
            }
        };

        let final_path = thumbnail_cache_file_path(cache_dir, dest, max_dim);
        let seq = THUMB_TMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let tmp_path = cache_dir.join(format!(".migrate.{}.{}.jpg.tmp", std::process::id(), seq));
        if fs::write(&tmp_path, &bytes).is_ok() {
            if fs::rename(&tmp_path, &final_path).is_ok() {
                migrated += 1;
            } else {
                let _ = fs::remove_file(&tmp_path);
            }
        }
    }
    migrated
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fit_dimensions_preserves_aspect_and_handles_large_values() {
        assert_eq!(fit_dimensions(4000, 2000, 256), (256, 128));
        assert_eq!(fit_dimensions(2000, 4000, 256), (128, 256));
        assert_eq!(fit_dimensions(100, 80, 256), (100, 80));
        assert_eq!(fit_dimensions(100_000, 50_000, 1024), (1024, 512));
    }

    #[test]
    fn apply_geometry_transform_rotates_flips_and_handles_short_buffer_safely() {
        let pixels = vec![
            10, 0, 0, 255, // (0, 0)
            20, 0, 0, 255, // (1, 0)
            30, 0, 0, 255, // (0, 1)
            40, 0, 0, 255, // (1, 1)
        ];
        let mut edits = EditSettings::default();
        edits.rotation = 90;
        let rot = apply_geometry_transform(pixels.clone(), 2, 2, &edits);
        assert_eq!((rot.width, rot.height), (2, 2));
        assert_eq!(rot.rgba8[0], 30);
        assert_eq!(rot.rgba8[4], 10);

        edits.rotation = 0;
        edits.flip_horizontal = true;
        let flip = apply_geometry_transform(pixels, 2, 2, &edits);
        assert_eq!(flip.rgba8[0], 20);
        assert_eq!(flip.rgba8[4], 10);

        edits.rotation = 90;
        let short = vec![1, 2, 3, 4];
        let safe = apply_geometry_transform(short.clone(), 2, 2, &edits);
        assert_eq!(safe.rgba8, short);
    }

    #[test]
    fn develop_raw_f16_thumbnail_sanitizes_non_finite_inputs() {
        let nan_bits = 0x7E00_u16;
        let neg_inf_bits = 0xFC00_u16;
        let pos_inf_bits = 0x7C00_u16;
        let one_bits = 0x3C00_u16;

        let buf = [
            nan_bits, nan_bits, nan_bits, one_bits,
            neg_inf_bits, neg_inf_bits, neg_inf_bits, one_bits,
            pos_inf_bits, pos_inf_bits, pos_inf_bits, one_bits,
            pos_inf_bits, pos_inf_bits, pos_inf_bits, one_bits,
        ];
        let thumb = develop_raw_f16_thumbnail(&buf, 4, 1, &EditSettings::default(), 4);
        assert_eq!((thumb.width, thumb.height), (4, 1));
        assert_eq!(thumb.rgba8[0], 0);
        assert_eq!(thumb.rgba8[4], 0);
        assert!(thumb.rgba8[8] > 200);
        assert!(thumb.rgba8[12] > 200);
    }

    #[test]
    fn disk_cache_key_invalidates_on_source_and_both_xmp_sidecars() {
        let base = std::env::temp_dir().join(format!("fp_core_thumb_key_{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).unwrap();
        let photo = base.join("DSC0001.ARW");
        fs::write(&photo, b"raw-bytes").unwrap();

        let k0 = thumbnail_cache_key(&photo, 360);
        fs::write(base.join("DSC0001.ARW.xmp"), b"<x:xmpmeta/>").unwrap();
        let k1 = thumbnail_cache_key(&photo, 360);
        assert_ne!(k0, k1);

        fs::write(base.join("DSC0001.xmp"), b"<x:xmpmeta rating='5'/>").unwrap();
        let k2 = thumbnail_cache_key(&photo, 360);
        assert_ne!(k1, k2);

        fs::write(&photo, b"raw-bytes-updated-longer").unwrap();
        let k3 = thumbnail_cache_key(&photo, 360);
        assert_ne!(k2, k3);
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn snapshot_and_migrate_disk_cached_thumbnails_across_move() {
        let base = std::env::temp_dir().join(format!("fp_core_thumb_mig_{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let cache_dir = base.join("cache");
        let src_dir = base.join("src");
        let dst_dir = base.join("dst");
        fs::create_dir_all(&cache_dir).unwrap();
        fs::create_dir_all(&src_dir).unwrap();
        fs::create_dir_all(&dst_dir).unwrap();

        let src_photo = src_dir.join("IMG_0100.CR2");
        let dst_photo = dst_dir.join("IMG_0100.CR2");
        fs::write(&src_photo, b"raw-payload").unwrap();

        let sentinel = vec![0xFF, 0xD8, 0xFF, 0xE0, 0x42, 0x42];
        let src_cache = thumbnail_cache_file_path(&cache_dir, &src_photo, 360);
        fs::write(&src_cache, &sentinel).unwrap();

        let src_str = src_photo.to_string_lossy().into_owned();
        let dst_str = dst_photo.to_string_lossy().into_owned();
        let snapshots = snapshot_disk_cached_thumbnails(&cache_dir, std::slice::from_ref(&src_str), 360);
        assert_eq!(snapshots.get(&src_str), Some(&sentinel));

        // Simulate move: source disappears, destination appears with same bytes.
        fs::rename(&src_photo, &dst_photo).unwrap();
        let migrated = migrate_disk_cached_thumbnails(
            &cache_dir,
            &[crate::db::TransferredPhotoRecord {
                source_path: src_str,
                dest_path: dst_str,
            }],
            &snapshots,
            360,
        );
        assert_eq!(migrated, 1);

        let dst_cache = thumbnail_cache_file_path(&cache_dir, &dst_photo, 360);
        assert_eq!(fs::read(dst_cache).unwrap(), sentinel);
        let _ = fs::remove_dir_all(&base);
    }
}
