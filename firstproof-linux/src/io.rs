use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use firstproof_core::raw_decoder::{RawDecoder, RawlerDecoder};
use firstproof_engine::{
    decode_exif_orientation, generate_xmp_sidecar, is_raw_file_path, parse_xmp_sidecar,
    EditSettings, XmpData,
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
    pub pixels: PhotoPixels,
    pub edits: EditSettings,
    pub as_shot_temperature: f32,
    pub as_shot_tint: f32,
    pub rating: i32,
    pub status: String,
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

    let (width, height, is_linear_raw, pixels) = if is_raw_file_path(&path_str) {
        let frame = RawlerDecoder.decode(path)?;
        as_shot_temp = frame.as_shot_temperature();
        as_shot_tint = frame.as_shot_tint();
        edits.temperature = as_shot_temp;
        edits.tint = as_shot_tint;

        if let Some(orient) = frame.orientation {
            let exif = decode_exif_orientation(orient);
            if exif.rotation != 0 {
                edits.rotation = exif.rotation;
            }
            if exif.flip_horizontal {
                edits.flip_horizontal = true;
            }
            if exif.flip_vertical {
                edits.flip_vertical = true;
            }
        }

        let (f16_buf, w, h) = frame.to_binned_linear_f16();
        (w, h, true, PhotoPixels::RawF16(f16_buf))
    } else {
        let bytes = fs::read(path)
            .map_err(|e| format!("Failed to read '{}': {e}", path.display()))?;
        let img = image::load_from_memory(&bytes)
            .map_err(|e| format!("Image decode failed for '{file_name}': {e}"))?;
        let rgba = img.to_rgba8();
        let (w, h) = rgba.dimensions();
        (w, h, false, PhotoPixels::RasterRgba8(rgba.into_raw()))
    };

    let mut rating = 0i32;
    let mut status = "None".to_string();
    let xmp_path = path.with_extension("xmp");
    if xmp_path.exists() {
        if let Ok(xml) = fs::read_to_string(&xmp_path) {
            if let Ok(xmp) = parse_xmp_sidecar(&xml) {
                edits = xmp.edits;
                rating = xmp.rating.unwrap_or(0);
                status = xmp.status;
            }
        }
    }

    Ok(LoadedPhoto {
        path: path.to_path_buf(),
        file_name,
        width,
        height,
        is_linear_raw,
        pixels,
        edits,
        as_shot_temperature: as_shot_temp,
        as_shot_tint,
        rating,
        status,
    })
}

/// Atomically writes or updates the `.xmp` sidecar adjacent to `photo_path`, preserving existing tags.
pub fn save_xmp_sidecar(
    photo_path: &Path,
    edits: &EditSettings,
    rating: i32,
    status: &str,
) -> Result<(), String> {
    let xmp_path = photo_path.with_extension("xmp");
    let mut data = if xmp_path.exists() {
        fs::read_to_string(&xmp_path)
            .ok()
            .and_then(|xml| parse_xmp_sidecar(&xml).ok())
            .unwrap_or_default()
    } else {
        XmpData::default()
    };

    data.edits = edits.clone();
    data.rating = (rating > 0).then_some(rating);
    data.status = status.to_string();

    let xml = generate_xmp_sidecar(&data);
    let tmp_path = photo_path.with_extension("xmp.tmp");
    fs::write(&tmp_path, xml.as_bytes())
        .map_err(|e| format!("Failed to write '{}': {e}", tmp_path.display()))?;
    if let Err(e) = fs::rename(&tmp_path, &xmp_path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(format!("Failed to commit '{}': {e}", xmp_path.display()));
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

        save_xmp_sidecar(&photo_path, &edits, 4, "Pick").expect("write sidecar");
        let parsed = parse_xmp_sidecar(&fs::read_to_string(photo_path.with_extension("xmp")).unwrap())
            .expect("parse sidecar");

        assert!((parsed.edits.exposure - 1.25).abs() < 1e-4);
        assert!((parsed.edits.contrast - 0.3).abs() < 1e-4);
        assert!((parsed.edits.crop_left - 0.1).abs() < 1e-4);
        assert_eq!(parsed.rating, Some(4));
        assert_eq!(parsed.status, "Pick");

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
}
