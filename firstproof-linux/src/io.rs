use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

static LENSFUN_DB: OnceLock<LensfunDatabase> = OnceLock::new();

use firstproof_core::raw;
use firstproof_core::raw_decoder::{RawDecoder, RawlerDecoder};
pub use firstproof_core::sidecar_io::{
    build_histogram_f16_proxy, has_adjacent_xmp_sidecar, is_supported_photo_path,
    load_or_init_xmp_for_photo, mutate_xmp_sidecar, read_xmp_byte_size, save_xmp_sidecar,
    scan_supported_photos_in_dir, write_xmp_atomic_for_photo, PhotoPixels,
};
use firstproof_core::xmp::read_xmp_file;
use firstproof_engine::{
    decode_exif_orientation, f32_to_f16, is_raw_file_path, EditSettings, ImageMetadataRecord,
    LensCorrectionCoefficients, LensfunDatabase,
};

/// Loaded photo payload with hydrated XMP edits and camera metadata.
#[derive(Clone, Debug)]
pub struct LoadedPhoto {
    pub path: PathBuf,
    pub file_name: String,
    pub width: u32,
    pub height: u32,
    pub is_linear_raw: bool,
    pub pixels: Arc<PhotoPixels>,
    pub edits: EditSettings,
    pub as_shot_temperature: f32,
    pub as_shot_tint: f32,
    pub rating: i32,
    pub status: String,
    /// Off-thread extracted EXIF capture metadata (zero main-thread I/O in inspector).
    pub exif: ImageMetadataRecord,
    /// Off-thread resolved Lensfun calibration coefficients for distortion/TCA/vignetting.
    pub lens_coefficients: Option<LensCorrectionCoefficients>,
    /// Precomputed Linear Rec.2020 RGBA16F proxy (`<= 256px` longest edge) for <1ms live histogram updates.
    pub histogram_f16: (u32, u32, Vec<u8>),
    /// Adjacent XMP sidecar byte size read off-thread to avoid main-thread `stat()`.
    pub xmp_byte_size: Option<u64>,
    /// Source file byte size read off-thread via `fs::metadata` (zero main-thread I/O).
    pub file_size: u64,
}

fn lensfun_database() -> &'static LensfunDatabase {
    LENSFUN_DB.get_or_init(|| {
        let mut json_candidates = vec![
            PathBuf::from("assets/lensfun/lensfun.json"),
            PathBuf::from("/app/share/firstproof/lensfun.json"),
            PathBuf::from(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../assets/lensfun/lensfun.json"
            )),
        ];
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                json_candidates.push(dir.join("../share/firstproof/lensfun.json"));
                json_candidates.push(dir.join("lensfun.json"));
            }
        }
        for path in json_candidates {
            if path.is_file() {
                if let Ok(db) = LensfunDatabase::from_json_file(&path) {
                    return db;
                }
            }
        }
        let mut db = LensfunDatabase::new();
        for dir in ["/usr/share/lensfun/version_1", "/usr/share/lensfun"] {
            if Path::new(dir).is_dir() && db.load_directory(dir).unwrap_or(0) > 0 {
                break;
            }
        }
        db
    })
}

fn resolve_lens_coefficients(exif: &ImageMetadataRecord) -> Option<LensCorrectionCoefficients> {
    let lens_model = exif.lens_model.as_deref().unwrap_or("").trim();
    if lens_model.is_empty() {
        return None;
    }
    let camera_make = exif.camera_make.as_deref().unwrap_or("");
    let camera_model = exif.camera_model.as_deref().unwrap_or("");
    let focal_length = exif.focal_length.unwrap_or(50.0);
    let coeffs = lensfun_database().resolve_coefficients(
        camera_make,
        camera_model,
        lens_model,
        focal_length,
        exif.aperture,
    );
    if coeffs.matched_model.is_some()
        || coeffs.has_distortion
        || coeffs.has_tca
        || coeffs.has_vignetting
    {
        Some(coeffs)
    } else {
        None
    }
}

/// Resolves Lensfun calibration coefficients off-thread for archival export / print when any
/// lens correction toggle is enabled on `edits`.
pub fn resolve_lens_coefficients_for_export(
    path: &Path,
    edits: &EditSettings,
) -> Option<firstproof_core::LensCorrectionCoefficientsRecord> {
    if !edits.lens_correction_enabled
        && !edits.tca_correction_enabled
        && !edits.vignetting_correction_enabled
    {
        return None;
    }
    let exif = raw::extract_metadata_fast(path).ok()?;
    resolve_lens_coefficients(&exif).map(Into::into)
}

/// Stage 2B RAW refinement: full-resolution Linear Rec.2020 demosaic, box-downsampled to at most
/// `max_edge` pixels on the longest side so Detail zoom stays sharp without bloating GPU RAM.
pub fn decode_raw_stage2b_f16(path: &Path, max_edge: u32) -> Result<(u32, u32, PhotoPixels), String> {
    let frame = RawlerDecoder.decode(path)?;
    let (full, fw, fh) = frame.to_full_demosaiced_linear_f16();
    let cap = max_edge.max(256);
    if fw.max(fh) <= cap {
        return Ok((fw, fh, PhotoPixels::RawF16(full)));
    }
    let scale = cap as f32 / fw.max(fh) as f32;
    let tw = ((fw as f32 * scale).round() as u32).max(1);
    let th = ((fh as f32 * scale).round() as u32).max(1);
    let out = downsample_rgba16f_linear(&full, fw as usize, fh as usize, tw as usize, th as usize);
    Ok((tw, th, PhotoPixels::RawF16(out)))
}

fn downsample_rgba16f_linear(src: &[u16], sw: usize, sh: usize, dw: usize, dh: usize) -> Vec<u16> {
    let mut dst = vec![0u16; dw * dh * 4];
    for dy in 0..dh {
        let y0 = (dy * sh) / dh;
        let y1 = (((dy + 1) * sh) / dh).max(y0 + 1).min(sh);
        for dx in 0..dw {
            let x0 = (dx * sw) / dw;
            let x1 = (((dx + 1) * sw) / dw).max(x0 + 1).min(sw);
            let mut sum = [0.0f32; 4];
            let mut count = 0.0f32;
            for sy in y0..y1 {
                for sx in x0..x1 {
                    let base = (sy * sw + sx) * 4;
                    if base + 3 < src.len() {
                        sum[0] += firstproof_engine::f16_to_f32(src[base]);
                        sum[1] += firstproof_engine::f16_to_f32(src[base + 1]);
                        sum[2] += firstproof_engine::f16_to_f32(src[base + 2]);
                        sum[3] += firstproof_engine::f16_to_f32(src[base + 3]);
                        count += 1.0;
                    }
                }
            }
            let out_base = (dy * dw + dx) * 4;
            if count > 0.0 {
                let inv = 1.0 / count;
                dst[out_base] = f32_to_f16(sum[0] * inv);
                dst[out_base + 1] = f32_to_f16(sum[1] * inv);
                dst[out_base + 2] = f32_to_f16(sum[2] * inv);
                dst[out_base + 3] = f32_to_f16(sum[3] * inv);
            }
        }
    }
    dst
}

/// Decodes a RAW negative (via fast 2x2 Bayer box binning in Linear Rec.2020) or raster photo,
/// hydrating any adjacent `.xmp` sidecar without flashing embedded camera JPEGs.
pub fn decode_photo_from_path(path: &Path) -> Result<LoadedPhoto, String> {
    let file_name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("photo")
        .to_string();
    let path_str = path.to_string_lossy().to_string();

    let mut edits = EditSettings::default();
    let mut as_shot_temp = 5500.0f32;
    let mut as_shot_tint = 0.0f32;
    let mut exif_orientation: Option<u32> = None;

    let exif = raw::extract_metadata_fast(path).unwrap_or_default();
    let (width, height, is_linear_raw, pixels) = if is_raw_file_path(&path_str) {
        let frame = RawlerDecoder.decode(path)?;
        as_shot_temp = frame.as_shot_temperature();
        as_shot_tint = frame.as_shot_tint();
        edits.temperature = as_shot_temp;
        edits.tint = as_shot_tint;
        exif_orientation = frame.orientation;

        if let Some(orient) = exif_orientation {
            let ex = decode_exif_orientation(orient);
            edits.rotation = ex.rotation;
            edits.flip_horizontal = ex.flip_horizontal;
            edits.flip_vertical = ex.flip_vertical;
        }

        let (f16_buf, w, h) = frame.to_binned_linear_f16();
        (w, h, true, PhotoPixels::RawF16(f16_buf))
    } else {
        let bytes = fs::read(path)
            .map_err(|e| format!("Failed to read '{}': {e}", path.display()))?;
        let img = image::load_from_memory(&bytes)
            .map_err(|e| format!("Image decode failed for '{file_name}': {e}"))?;
        if let Some(orient) = exif.orientation {
            let ex = decode_exif_orientation(orient);
            edits.rotation = ex.rotation;
            edits.flip_horizontal = ex.flip_horizontal;
            edits.flip_vertical = ex.flip_vertical;
        }
        let rgba = img.to_rgba8();
        let (w, h) = rgba.dimensions();
        (w, h, false, PhotoPixels::RasterRgba8(rgba.into_raw()))
    };

    let mut rating = 0i32;
    let mut status = "None".to_string();
    if has_adjacent_xmp_sidecar(path) {
        if let Ok(xmp) = read_xmp_file(path) {
        let mut next_edits = xmp.edits;
        // Preserve camera WB and EXIF orientation if an XMP sidecar was initialized without RAW metadata.
        if is_linear_raw
            && xmp.as_shot_temperature.is_none()
            && (next_edits.temperature - 5500.0).abs() < 1e-2
            && next_edits.tint.abs() < 1e-2
        {
            next_edits.temperature = as_shot_temp;
            next_edits.tint = as_shot_tint;
        }
        if next_edits.rotation == 0 && !next_edits.flip_horizontal && !next_edits.flip_vertical {
            if let Some(orient) = exif_orientation {
                let exif = decode_exif_orientation(orient);
                next_edits.rotation = exif.rotation;
                next_edits.flip_horizontal = exif.flip_horizontal;
                next_edits.flip_vertical = exif.flip_vertical;
            }
        }
        edits = next_edits;
        rating = xmp.rating.unwrap_or(0);
        status = xmp.status;
        }
    }

    let lens_coefficients = resolve_lens_coefficients(&exif);
    let histogram_f16 = build_histogram_f16_proxy(width, height, &pixels);
    let xmp_byte_size = read_xmp_byte_size(path);
    let file_size = fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    Ok(LoadedPhoto {
        path: path.to_path_buf(),
        file_name,
        width,
        height,
        is_linear_raw,
        pixels: Arc::new(pixels),
        edits,
        as_shot_temperature: as_shot_temp,
        as_shot_tint,
        rating,
        status,
        exif,
        lens_coefficients,
        histogram_f16,
        xmp_byte_size,
        file_size,
    })
}
