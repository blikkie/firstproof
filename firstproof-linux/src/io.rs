use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

static XMP_IO_LOCK: Mutex<()> = Mutex::new(());
static XMP_TMP_SEQ: AtomicU64 = AtomicU64::new(1);
static LENSFUN_DB: OnceLock<LensfunDatabase> = OnceLock::new();

use firstproof_core::raw;
use firstproof_core::raw_decoder::{RawDecoder, RawlerDecoder};
use firstproof_core::xmp::{read_xmp_file, resolve_xmp_write_path};
use firstproof_engine::color::{Color3, LINEAR_SRGB_TO_REC2020};
use firstproof_engine::{
    decode_exif_orientation, f32_to_f16, generate_xmp_sidecar, is_raw_file_path,
    parse_xmp_sidecar, srgb_gamma_to_linear, EditSettings, ImageMetadataRecord,
    LensCorrectionCoefficients, LensfunDatabase, XmpData,
};

/// Decoded image buffer ready for upload into `GlDarkroomRenderer`.
#[derive(Clone, Debug)]
pub enum PhotoPixels {
    RawF16(Vec<u16>),
    RasterRgba8(Vec<u8>),
}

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

/// Downsamples an active `PhotoPixels` buffer into a Linear Rec.2020 RGBA16F byte buffer
/// (`<= 256px` longest edge) compatible with `compute_ev_histogram_from_f16_buffer`.
pub fn build_histogram_f16_proxy(
    width: u32,
    height: u32,
    pixels: &PhotoPixels,
) -> (u32, u32, Vec<u8>) {
    let w = width.max(1) as usize;
    let h = height.max(1) as usize;
    let step = w.max(h).div_ceil(256).max(1);
    let tw = w.div_ceil(step);
    let th = h.div_ceil(step);
    let mut out = Vec::with_capacity(tw * th * 8);
    let one_f16 = f32_to_f16(1.0).to_le_bytes();

    match pixels {
        PhotoPixels::RawF16(buf) => {
            for y in (0..h).step_by(step) {
                for x in (0..w).step_by(step) {
                    let base = (y * w + x) * 4;
                    if base + 3 < buf.len() {
                        out.extend_from_slice(&buf[base].to_le_bytes());
                        out.extend_from_slice(&buf[base + 1].to_le_bytes());
                        out.extend_from_slice(&buf[base + 2].to_le_bytes());
                        out.extend_from_slice(&buf[base + 3].to_le_bytes());
                    } else {
                        out.extend_from_slice(&[0u8; 8]);
                    }
                }
            }
        }
        PhotoPixels::RasterRgba8(buf) => {
            for y in (0..h).step_by(step) {
                for x in (0..w).step_by(step) {
                    let base = (y * w + x) * 4;
                    if base + 2 < buf.len() {
                        let lr = srgb_gamma_to_linear(buf[base] as f32 / 255.0);
                        let lg = srgb_gamma_to_linear(buf[base + 1] as f32 / 255.0);
                        let lb = srgb_gamma_to_linear(buf[base + 2] as f32 / 255.0);
                        let rec = LINEAR_SRGB_TO_REC2020.multiply_vector(Color3::new(lr, lg, lb));
                        out.extend_from_slice(&f32_to_f16(rec.r()).to_le_bytes());
                        out.extend_from_slice(&f32_to_f16(rec.g()).to_le_bytes());
                        out.extend_from_slice(&f32_to_f16(rec.b()).to_le_bytes());
                        out.extend_from_slice(&one_f16);
                    } else {
                        out.extend_from_slice(&[0u8; 8]);
                    }
                }
            }
        }
    }

    (tw as u32, th as u32, out)
}

const SUPPORTED_RASTER_EXTS: &[&str] = &["jpg", "jpeg", "png", "tif", "tiff", "webp", "heic"];

pub fn is_supported_photo_path(path: &Path) -> bool {
    let s = path.to_string_lossy();
    if is_raw_file_path(&s) {
        return true;
    }
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    SUPPORTED_RASTER_EXTS.contains(&ext.as_str())
}

const IGNORED_BUNDLE_SUFFIXES: &[&str] = &[".lrdata", ".photoslibrary", ".captureone"];

fn should_skip_subdir(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return true;
    };
    if name.starts_with('.') {
        return true;
    }
    let lower = name.to_lowercase();
    IGNORED_BUNDLE_SUFFIXES
        .iter()
        .any(|suffix| lower.ends_with(suffix))
}

/// Scans a folder for supported RAW and raster photo files, optionally descending recursively
/// into subdirectories while skipping hidden folders, cache bundles, and symlink cycles.
pub fn scan_supported_photos_in_dir(dir: &Path, recursive: bool) -> Result<Vec<PathBuf>, String> {
    let root_entries = fs::read_dir(dir)
        .map_err(|e| format!("Failed to read folder '{}': {e}", dir.display()))?;

    let mut photos = Vec::new();
    let mut pending_dirs = Vec::new();
    let mut visited_dirs = HashSet::new();
    if let Ok(canon_root) = fs::canonicalize(dir) {
        visited_dirs.insert(canon_root);
    }

    for entry in root_entries.flatten() {
        let p = entry.path();
        if p.is_file() && is_supported_photo_path(&p) {
            photos.push(p);
        } else if recursive && p.is_dir() && !should_skip_subdir(&p) {
            if let Ok(canon) = fs::canonicalize(&p) {
                if visited_dirs.insert(canon) {
                    pending_dirs.push(p);
                }
            }
        }
    }

    while let Some(subdir) = pending_dirs.pop() {
        let Ok(entries) = fs::read_dir(&subdir) else {
            continue;
        };
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_file() && is_supported_photo_path(&p) {
                photos.push(p);
            } else if p.is_dir() && !should_skip_subdir(&p) {
                if let Ok(canon) = fs::canonicalize(&p) {
                    if visited_dirs.insert(canon) {
                        pending_dirs.push(p);
                    }
                }
            }
        }
    }

    photos.sort_by(|a, b| {
        let al = a.to_string_lossy().to_lowercase();
        let bl = b.to_string_lossy().to_lowercase();
        al.cmp(&bl).then_with(|| a.cmp(b))
    });
    Ok(photos)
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
    })
}

fn read_xmp_byte_size(path: &Path) -> Option<u64> {
    let appended = PathBuf::from(format!("{}.xmp", path.to_string_lossy()));
    fs::metadata(&appended)
        .or_else(|_| fs::metadata(path.with_extension("xmp")))
        .ok()
        .map(|m| m.len())
}

pub(crate) fn has_adjacent_xmp_sidecar(path: &Path) -> bool {
    let sidecar = PathBuf::from(format!("{}.xmp", path.to_string_lossy()));
    sidecar.exists() || path.with_extension("xmp").exists()
}

/// Reads an existing XMP sidecar (`.xmp` / `ext.xmp`) without triggering full-file embedded XMP
/// scans, or constructs a header-initialized `XmpData` preserving EXIF orientation.
pub fn load_or_init_xmp_for_photo(path: &Path) -> XmpData {
    if has_adjacent_xmp_sidecar(path) {
        if let Ok(existing) = read_xmp_file(path) {
            return existing;
        }
    }

    let mut data = XmpData::default();
    if let Ok(meta) = raw::extract_metadata_fast(path) {
        if let Some(orient) = meta.orientation {
            let exif = decode_exif_orientation(orient);
            data.edits.rotation = exif.rotation;
            data.edits.flip_horizontal = exif.flip_horizontal;
            data.edits.flip_vertical = exif.flip_vertical;
        }
    }
    data
}

/// Serializes read-modify-write XMP sidecar updates with an atomic temp-file commit.
pub fn mutate_xmp_sidecar<F: FnOnce(&mut XmpData)>(
    photo_path: &Path,
    mutate: F,
) -> Result<(), String> {
    let _guard = XMP_IO_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut data = load_or_init_xmp_for_photo(photo_path);
    mutate(&mut data);
    let target = resolve_xmp_write_path(photo_path);
    write_xmp_atomic(&target, &data)
}

/// Atomically writes or updates the `.xmp` sidecar adjacent to `photo_path`, preserving existing tags.
pub fn save_xmp_sidecar(
    photo_path: &Path,
    edits: &EditSettings,
    rating: i32,
    status: &str,
    as_shot: Option<(f32, f32)>,
) -> Result<(), String> {
    let _guard = XMP_IO_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let target_xmp = resolve_xmp_write_path(photo_path);
    let mut data = if has_adjacent_xmp_sidecar(photo_path) {
        read_xmp_file(photo_path).unwrap_or_default()
    } else if target_xmp.exists() {
        fs::read_to_string(&target_xmp)
            .ok()
            .and_then(|xml| parse_xmp_sidecar(&xml).ok())
            .unwrap_or_default()
    } else {
        XmpData::default()
    };

    data.edits = edits.clone();
    data.rating = (rating > 0).then_some(rating);
    data.status = status.to_string();
    if let Some((t, ti)) = as_shot {
        data.as_shot_temperature = Some(t);
        data.as_shot_tint = Some(ti);
    }

    write_xmp_atomic(&target_xmp, &data)
}

/// Writes an `XmpData` record atomically to the resolved sidecar path.
pub fn write_xmp_atomic_for_photo(photo_path: &Path, data: &XmpData) -> Result<(), String> {
    let _guard = XMP_IO_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let target = resolve_xmp_write_path(photo_path);
    write_xmp_atomic(&target, data)
}

fn write_xmp_atomic(target_xmp: &Path, data: &XmpData) -> Result<(), String> {
    let xml = generate_xmp_sidecar(data);
    let seq = XMP_TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp_path = target_xmp.with_extension(format!("xmp.{}.{}.tmp", std::process::id(), seq));
    fs::write(&tmp_path, xml.as_bytes())
        .map_err(|e| format!("Failed to write '{}': {e}", tmp_path.display()))?;
    if let Err(e) = fs::rename(&tmp_path, target_xmp) {
        let _ = fs::remove_file(&tmp_path);
        return Err(format!("Failed to commit '{}': {e}", target_xmp.display()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xmp_sidecar_roundtrip_preserves_edits_rating_and_status() {
        let dir = std::env::temp_dir().join(format!(
            "firstproof_linux_xmp_test_{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let photo_path = dir.join("DSC0001.ARW");
        fs::write(&photo_path, b"stub").unwrap();

        let mut edits = EditSettings::default();
        edits.exposure = 1.25;
        edits.contrast = 0.3;
        edits.crop_left = 0.1;
        edits.crop_right = 0.9;

        save_xmp_sidecar(&photo_path, &edits, 4, "Pick", Some((4800.0, 4.0)))
            .expect("write sidecar");
        let parsed = read_xmp_file(&photo_path).expect("parse sidecar");

        assert!((parsed.edits.exposure - 1.25).abs() < 1e-4);
        assert!((parsed.edits.contrast - 0.3).abs() < 1e-4);
        assert!((parsed.edits.crop_left - 0.1).abs() < 1e-4);
        assert_eq!(parsed.rating, Some(4));
        assert_eq!(parsed.status, "Pick");
        assert_eq!(parsed.as_shot_temperature, Some(4800.0));
        assert_eq!(parsed.as_shot_tint, Some(4.0));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn scans_and_sorts_supported_photos_only() {
        let dir = std::env::temp_dir().join(format!(
            "firstproof_linux_scan_test_{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("B_photo.dng"), b"a").unwrap();
        fs::write(dir.join("a_photo.RAF"), b"b").unwrap();
        fs::write(dir.join("c_photo.jpg"), b"c").unwrap();
        fs::write(dir.join("notes.txt"), b"ignore").unwrap();
        fs::write(dir.join("B_photo.xmp"), b"<xmp/>").unwrap();

        let found = scan_supported_photos_in_dir(&dir, false).unwrap();
        let names: Vec<_> = found
            .iter()
            .filter_map(|p| p.file_name().and_then(|s| s.to_str()))
            .collect();
        assert_eq!(names, vec!["a_photo.RAF", "B_photo.dng", "c_photo.jpg"]);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn scans_nested_folders_recursively_skipping_bundles() {
        let dir = std::env::temp_dir().join(format!(
            "firstproof_linux_nested_scan_test_{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("day1/sub")).unwrap();
        fs::create_dir_all(dir.join(".firstproof")).unwrap();
        fs::create_dir_all(dir.join("Catalog Smart Previews.lrdata/previews")).unwrap();

        fs::write(dir.join("day1/b.dng"), b"b").unwrap();
        fs::write(dir.join("day1/sub/a.RAF"), b"a").unwrap();
        fs::write(dir.join(".firstproof/hidden.dng"), b"h").unwrap();
        fs::write(dir.join("Catalog Smart Previews.lrdata/previews/skip.dng"), b"s").unwrap();

        let found = scan_supported_photos_in_dir(&dir, true).unwrap();
        let names: Vec<_> = found
            .iter()
            .filter_map(|p| p.file_name().and_then(|s| s.to_str()))
            .collect();
        assert_eq!(names, vec!["b.dng", "a.RAF"]);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn builds_histogram_f16_proxy_for_raw_and_raster() {
        use firstproof_engine::compute_ev_histogram_from_f16_buffer;
        let mid = f32_to_f16(0.18);
        let one = f32_to_f16(1.0);
        let raw_px = PhotoPixels::RawF16([mid, mid, mid, one].repeat(600 * 400));
        let (rw, rh, rbytes) = build_histogram_f16_proxy(600, 400, &raw_px);
        assert!(rw <= 256 && rh <= 256);
        assert_eq!(rbytes.len(), (rw * rh * 8) as usize);
        let rhist = compute_ev_histogram_from_f16_buffer(
            rw, rh, &rbytes, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, false, false, false,
            0.0, 0.0, 0.0,
        )
        .expect("raw proxy histogram");
        assert_eq!(rhist.bins_luminance.len(), 120);

        let raster_px = PhotoPixels::RasterRgba8([119, 119, 119, 255].repeat(512 * 256));
        let (gw, gh, gbytes) = build_histogram_f16_proxy(512, 256, &raster_px);
        assert_eq!((gw, gh), (256, 128));
        assert_eq!(gbytes.len(), (gw * gh * 8) as usize);
        let ghist = compute_ev_histogram_from_f16_buffer(
            gw, gh, &gbytes, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, false, false, false,
            0.0, 0.0, 0.0,
        )
        .expect("raster proxy histogram");
        assert_eq!(ghist.bins_luminance.len(), 120);
    }
}
