use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

use firstproof_engine::color::{Color3, LINEAR_SRGB_TO_REC2020};
use firstproof_engine::lensfun::LensCorrectionCoefficients;
use firstproof_engine::{
    decode_exif_orientation, f32_to_f16, generate_xmp_sidecar, is_raw_file_path,
    parse_xmp_sidecar, srgb_gamma_to_linear, EditSettings, XmpData,
};

use crate::raw;
use crate::xmp::{read_xmp_file, resolve_xmp_write_path};

static XMP_IO_LOCK: Mutex<()> = Mutex::new(());
static XMP_TMP_SEQ: AtomicU64 = AtomicU64::new(1);

const SUPPORTED_RASTER_EXTS: &[&str] = &["jpg", "jpeg", "png", "tif", "tiff", "webp", "heic"];
const IGNORED_BUNDLE_SUFFIXES: &[&str] = &[".lrdata", ".photoslibrary", ".captureone"];

/// Decoded image buffer ready for GPU viewport upload or histogram proxy construction.
#[derive(Clone, Debug)]
pub enum PhotoPixels {
    RawF16(Vec<u16>),
    RasterRgba8(Vec<u8>),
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

pub fn read_xmp_byte_size(path: &Path) -> Option<u64> {
    let appended = PathBuf::from(format!("{}.xmp", path.to_string_lossy()));
    fs::metadata(&appended)
        .or_else(|_| fs::metadata(path.with_extension("xmp")))
        .ok()
        .map(|m| m.len())
}

pub fn has_adjacent_xmp_sidecar(path: &Path) -> bool {
    let sidecar = PathBuf::from(format!("{}.xmp", path.to_string_lossy()));
    sidecar.exists() || path.with_extension("xmp").exists()
}

/// User-configured default develop settings applied to unmodified photos across platforms.
#[derive(Clone, Debug, PartialEq)]
pub struct DevelopDefaults {
    pub default_auto_distortion: bool,
    pub default_auto_tca: bool,
    pub default_auto_vignetting: bool,
    pub default_look_lut_name: Option<String>,
    pub default_look_lut_intensity: f32,
}

impl Default for DevelopDefaults {
    fn default() -> Self {
        Self {
            default_auto_distortion: false,
            default_auto_tca: true,
            default_auto_vignetting: false,
            default_look_lut_name: None,
            default_look_lut_intensity: 1.0,
        }
    }
}

pub fn apply_develop_defaults(edits: &mut EditSettings, defaults: &DevelopDefaults) {
    edits.lens_correction_enabled = defaults.default_auto_distortion;
    edits.tca_correction_enabled = defaults.default_auto_tca;
    edits.vignetting_correction_enabled = defaults.default_auto_vignetting;
    if let Some(ref lut_name) = defaults.default_look_lut_name {
        edits.lut_name = Some(lut_name.clone());
        edits.lut_intensity = defaults.default_look_lut_intensity;
    }
}

fn edits_differ_from_baseline(
    edits: &EditSettings,
    as_shot_temp: f32,
    as_shot_tint: f32,
    exif_rotation: i32,
) -> bool {
    if edits.rotation != exif_rotation {
        return true;
    }
    let mut normalized = edits.clone();
    normalized.rotation = 0;
    let mut baseline = EditSettings::default();
    baseline.temperature = as_shot_temp;
    baseline.tint = as_shot_tint;
    normalized != baseline
}

/// Canonical edit resolution shared by viewport staging, XMP sync, print, and batch export.
pub fn resolve_initial_edits(
    xmp_edits: Option<EditSettings>,
    as_shot_temp: f32,
    as_shot_tint: f32,
    exif_rotation: i32,
    exif_flip_h: bool,
    exif_flip_v: bool,
    defaults: &DevelopDefaults,
) -> EditSettings {
    if let Some(mut edits) = xmp_edits {
        if !edits_differ_from_baseline(&edits, as_shot_temp, as_shot_tint, exif_rotation) {
            edits.temperature = as_shot_temp;
            edits.tint = as_shot_tint;
            edits.flip_horizontal = exif_flip_h;
            edits.flip_vertical = exif_flip_v;
            apply_develop_defaults(&mut edits, defaults);
        }
        return edits;
    }
    let mut edits = EditSettings::default();
    edits.rotation = exif_rotation;
    edits.flip_horizontal = exif_flip_h;
    edits.flip_vertical = exif_flip_v;
    edits.temperature = as_shot_temp;
    edits.tint = as_shot_tint;
    apply_develop_defaults(&mut edits, defaults);
    edits
}

/// Gates Lensfun capability flags against a photo's resolved develop toggle settings.
pub fn gate_lens_flags(
    has_distortion: bool,
    has_tca: bool,
    has_vignetting: bool,
    edits: &EditSettings,
) -> Option<(bool, bool, bool)> {
    let dist_on = edits.lens_correction_enabled && has_distortion;
    let tca_on = edits.tca_correction_enabled && has_tca;
    let vig_on = edits.vignetting_correction_enabled && has_vignetting;
    if dist_on || tca_on || vig_on {
        Some((dist_on, tca_on, vig_on))
    } else {
        None
    }
}

pub fn gate_lens_coefficients(
    coeffs: Option<LensCorrectionCoefficients>,
    edits: &EditSettings,
) -> Option<LensCorrectionCoefficients> {
    let mut c = coeffs?;
    let (dist_on, tca_on, vig_on) =
        gate_lens_flags(c.has_distortion, c.has_tca, c.has_vignetting, edits)?;
    c.has_distortion = dist_on;
    c.has_tca = tca_on;
    c.has_vignetting = vig_on;
    Some(c)
}

/// Resolves `EditSettings` for archival export or printing without double-decoding RAW negatives.
pub fn resolve_edits_for_io(
    path: &Path,
    active_override: Option<&(String, EditSettings)>,
    defaults: Option<&DevelopDefaults>,
) -> EditSettings {
    let path_str = path.to_string_lossy();
    if let Some((active_path, edits)) = active_override {
        if active_path == path_str.as_ref() {
            return edits.clone();
        }
    }

    let is_raw = is_raw_file_path(&path_str);
    if has_adjacent_xmp_sidecar(path) {
        if let Ok(xmp) = read_xmp_file(path) {
            let mut edits = xmp.edits;
            if is_raw
                && xmp.as_shot_temperature.is_none()
                && (edits.temperature - 5500.0).abs() < 1e-2
                && edits.tint.abs() < 1e-2
            {
                // Tell `apply_scene_referred_edits_with_tier` to preserve the camera's As-Shot WB.
                edits.temperature = 0.0;
            }
            return edits;
        }
    }

    let mut edits = EditSettings::default();
    if is_raw {
        edits.temperature = 0.0;
    }
    if let Ok(meta) = raw::extract_metadata_fast(path) {
        if let Some(orient) = meta.orientation {
            let ex = decode_exif_orientation(orient);
            edits.rotation = ex.rotation;
            edits.flip_horizontal = ex.flip_horizontal;
            edits.flip_vertical = ex.flip_vertical;
        }
    }
    if let Some(defs) = defaults {
        apply_develop_defaults(&mut edits, defs);
    }
    edits
}

fn read_existing_sidecar_strict(path: &Path) -> Result<XmpData, String> {
    let xml = fs::read_to_string(path)
        .map_err(|e| format!("Failed reading existing XMP sidecar '{}': {e}", path.display()))?;
    parse_xmp_sidecar(&xml)
        .map_err(|e| format!("Failed parsing existing XMP sidecar '{}': {e}", path.display()))
}

fn load_existing_for_write(photo_path: &Path, target_xmp: &Path) -> Result<Option<XmpData>, String> {
    if !target_xmp.exists() {
        return Ok(None);
    }
    let strict_target = read_existing_sidecar_strict(target_xmp)?;
    let appended = PathBuf::from(format!("{}.xmp", photo_path.to_string_lossy()));
    let stem = photo_path.with_extension("xmp");
    let has_dual_sidecars = appended != stem && appended.exists() && stem.exists();
    if has_dual_sidecars {
        let other = if target_xmp == stem {
            &appended
        } else {
            &stem
        };
        let _ = read_existing_sidecar_strict(other)?;
        return read_xmp_file(photo_path).map(Some).map_err(|e| {
            format!(
                "Failed merging existing XMP sidecars for '{}': {e}",
                photo_path.display()
            )
        });
    }
    Ok(Some(strict_target))
}

fn try_load_or_init_xmp_for_photo(path: &Path) -> Result<XmpData, String> {
    let target = resolve_xmp_write_path(path);
    if let Some(existing) = load_existing_for_write(path, &target)? {
        return Ok(existing);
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
    Ok(data)
}

/// Reads an existing XMP sidecar (`.xmp` / `ext.xmp`) without triggering full-file embedded XMP
/// scans, or constructs a header-initialized `XmpData` preserving EXIF orientation.
pub fn load_or_init_xmp_for_photo(path: &Path) -> XmpData {
    try_load_or_init_xmp_for_photo(path).unwrap_or_default()
}

/// Serializes read-modify-write XMP sidecar updates with an atomic temp-file commit.
pub fn mutate_xmp_sidecar<F: FnOnce(&mut XmpData)>(
    photo_path: &Path,
    mutate: F,
) -> Result<(), String> {
    let _guard = XMP_IO_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut data = try_load_or_init_xmp_for_photo(photo_path)?;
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
    let mut data = load_existing_for_write(photo_path, &target_xmp)?.unwrap_or_default();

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
    if let Err(e) = fs::write(&tmp_path, xml.as_bytes()) {
        let _ = fs::remove_file(&tmp_path);
        return Err(format!("Failed to write '{}': {e}", tmp_path.display()));
    }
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
            "firstproof_core_xmp_test_{}",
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
            "firstproof_core_scan_test_{}",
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
            "firstproof_core_nested_scan_test_{}",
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

    #[test]
    fn mutate_and_save_refuse_to_overwrite_corrupt_existing_sidecar() {
        let dir = std::env::temp_dir().join(format!(
            "firstproof_core_corrupt_xmp_test_{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let photo_path = dir.join("DSC0002.ARW");
        let xmp_path = dir.join("DSC0002.ARW.xmp");
        let corrupt = b"<<<not valid xmp>>>";
        fs::write(&photo_path, b"stub").unwrap();
        fs::write(&xmp_path, corrupt).unwrap();

        let mutate_res = mutate_xmp_sidecar(&photo_path, |d| {
            d.rating = Some(5);
        });
        assert!(mutate_res.is_err());
        assert_eq!(fs::read(&xmp_path).unwrap(), corrupt);

        let save_res = save_xmp_sidecar(&photo_path, &EditSettings::default(), 3, "Pick", None);
        assert!(save_res.is_err());
        assert_eq!(fs::read(&xmp_path).unwrap(), corrupt);

        // Dual-sidecar bypass guard: corrupt stem `DSC0002.xmp` alongside valid `DSC0002.ARW.xmp`.
        let valid_xml = generate_xmp_sidecar(&XmpData::default());
        fs::write(&xmp_path, &valid_xml).unwrap();
        let stem_xmp = dir.join("DSC0002.xmp");
        fs::write(&stem_xmp, corrupt).unwrap();

        assert!(mutate_xmp_sidecar(&photo_path, |d| {
            d.rating = Some(4);
        })
        .is_err());
        assert_eq!(fs::read(&stem_xmp).unwrap(), corrupt);
        assert!(save_xmp_sidecar(&photo_path, &EditSettings::default(), 2, "Reject", None).is_err());
        assert_eq!(fs::read(&stem_xmp).unwrap(), corrupt);

        // Valid sibling `DSC0002.CR2.xmp` alongside corrupt `DSC0002.ARW.xmp`.
        let _ = fs::remove_file(&stem_xmp);
        fs::write(&xmp_path, corrupt).unwrap();
        fs::write(dir.join("DSC0002.CR2.xmp"), &valid_xml).unwrap();

        assert!(mutate_xmp_sidecar(&photo_path, |d| {
            d.rating = Some(1);
        })
        .is_err());
        assert_eq!(fs::read(&xmp_path).unwrap(), corrupt);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn resolve_initial_edits_and_lens_gating_rules() {
        let defs = DevelopDefaults {
            default_auto_distortion: false,
            default_auto_tca: true,
            default_auto_vignetting: false,
            default_look_lut_name: Some("Kodak 2383".to_string()),
            default_look_lut_intensity: 0.65,
        };

        // Missing XMP applies EXIF rotation/flips, As-Shot WB, and defaults.
        let fresh = resolve_initial_edits(None, 4900.0, -6.0, 90, true, false, &defs);
        assert_eq!(fresh.temperature, 4900.0);
        assert_eq!(fresh.tint, -6.0);
        assert_eq!(fresh.rotation, 90);
        assert!(fresh.flip_horizontal);
        assert!(!fresh.flip_vertical);
        assert!(!fresh.lens_correction_enabled);
        assert!(fresh.tca_correction_enabled);
        assert!(!fresh.vignetting_correction_enabled);
        assert_eq!(fresh.lut_name.as_deref(), Some("Kodak 2383"));
        assert_eq!(fresh.lut_intensity, 0.65);

        // Modified XMP is preserved as-is without overwriting with defaults.
        let mut custom = EditSettings::default();
        custom.exposure = 1.25;
        custom.lens_correction_enabled = true;
        custom.tca_correction_enabled = false;
        let kept = resolve_initial_edits(Some(custom), 4900.0, -6.0, 0, false, false, &defs);
        assert_eq!(kept.exposure, 1.25);
        assert!(kept.lens_correction_enabled);
        assert!(!kept.tca_correction_enabled);
        assert_eq!(kept.lut_name, None);

        // Unmodified XMP picks up As-Shot WB, flips, and defaults.
        let mut neutral = EditSettings::default();
        neutral.temperature = 4900.0;
        neutral.tint = -6.0;
        neutral.rotation = 90;
        let filled = resolve_initial_edits(Some(neutral), 4900.0, -6.0, 90, false, true, &defs);
        assert!(filled.flip_vertical);
        assert!(filled.tca_correction_enabled);
        assert_eq!(filled.lut_name.as_deref(), Some("Kodak 2383"));

        // Lens gating masks flags and returns None when all effective flags are off.
        assert_eq!(
            gate_lens_flags(true, true, true, &kept),
            Some((true, false, false))
        );
        let mut all_off = EditSettings::default();
        all_off.lens_correction_enabled = false;
        all_off.tca_correction_enabled = false;
        all_off.vignetting_correction_enabled = false;
        assert_eq!(gate_lens_flags(true, true, true, &all_off), None);
    }
}
