use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::UNIX_EPOCH;

use firstproof_core::raw::{extract_metadata_fast, extract_preview_jpeg};
use firstproof_core::xmp::read_xmp_file;
use firstproof_engine::{decode_exif_orientation, is_raw_file_path, EditSettings};
use image::codecs::jpeg::JpegEncoder;
use image::{ColorType, ImageEncoder};

use crate::thumbnails::{apply_geometry_transform, ThumbnailRgba};

static TMP_SEQ: AtomicU64 = AtomicU64::new(1);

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

fn fnv1a_128_mix(hash: &mut u128, bytes: &[u8]) {
    const PRIME: u128 = 0x0000_0000_0100_0000_0000_0000_0000_013b;
    for &b in bytes {
        *hash ^= u128::from(b);
        *hash = hash.wrapping_mul(PRIME);
    }
    *hash ^= 0xff;
    *hash = hash.wrapping_mul(PRIME);
}

/// Computes a deterministic 128-bit cache key incorporating path, source mtime/size, both possible
/// XMP sidecar stamps (`<file>.<ext>.xmp` and `<stem>.xmp`), and `max_dim`.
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

fn cache_file_path(cache_dir: &Path, photo_path: &Path, max_dim: u32) -> PathBuf {
    cache_dir.join(format!("{}.jpg", thumbnail_cache_key(photo_path, max_dim)))
}

/// Loads a cached JPEG thumbnail if present and still matching source + XMP stamps.
pub fn load_cached_thumbnail(
    cache_dir: &Path,
    photo_path: &Path,
    max_dim: u32,
) -> Option<ThumbnailRgba> {
    if !photo_path.exists() {
        return None;
    }
    let path = cache_file_path(cache_dir, photo_path, max_dim);
    let bytes = fs::read(path).ok()?;
    let img = image::load_from_memory(&bytes).ok()?;
    let rgba = img.to_rgba8();
    let (width, height) = rgba.dimensions();
    Some(ThumbnailRgba {
        width,
        height,
        rgba8: rgba.into_raw(),
    })
}

/// Persists a decoded `ThumbnailRgba` atomically as an encoded JPEG under `cache_dir`.
pub fn store_cached_thumbnail(
    cache_dir: &Path,
    photo_path: &Path,
    max_dim: u32,
    thumb: &ThumbnailRgba,
) -> Result<(), String> {
    if thumb.width == 0 || thumb.height == 0 {
        return Ok(());
    }
    fs::create_dir_all(cache_dir)
        .map_err(|e| format!("Failed to create thumbnail cache dir '{}': {e}", cache_dir.display()))?;

    let mut rgb = Vec::with_capacity((thumb.width * thumb.height * 3) as usize);
    for px in thumb.rgba8.as_chunks::<4>().0 {
        rgb.extend_from_slice(&px[0..3]);
    }
    let mut encoded = Vec::new();
    let mut cursor = Cursor::new(&mut encoded);
    let encoder = JpegEncoder::new_with_quality(&mut cursor, 86);
    encoder
        .write_image(&rgb, thumb.width, thumb.height, ColorType::Rgb8.into())
        .map_err(|e| format!("Thumbnail JPEG encode failed: {e}"))?;

    let final_path = cache_file_path(cache_dir, photo_path, max_dim);
    let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp_path = cache_dir.join(format!(".tmp.{}.{}.jpg", std::process::id(), seq));
    fs::write(&tmp_path, &encoded)
        .map_err(|e| format!("Failed to write thumbnail cache temp file: {e}"))?;
    if let Err(e) = fs::rename(&tmp_path, &final_path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(format!("Failed to commit cached thumbnail: {e}"));
    }
    if seq.is_multiple_of(64) {
        prune_disk_cache_if_needed(cache_dir, DEFAULT_MAX_DISK_CACHE_BYTES);
    }
    Ok(())
}

/// Default 500 MB on-disk thumbnail cache cap (matching macOS `ThumbnailCache`).
pub const DEFAULT_MAX_DISK_CACHE_BYTES: u64 = 500 * 1024 * 1024;

/// Prunes the oldest 20% of cached `.jpg` thumbnails by mtime when `cache_dir` exceeds `max_bytes`.
pub fn prune_disk_cache_if_needed(cache_dir: &Path, max_bytes: u64) -> usize {
    let Ok(entries) = fs::read_dir(cache_dir) else {
        return 0;
    };
    let mut files: Vec<(PathBuf, u64, std::time::SystemTime)> = Vec::new();
    let mut total_bytes: u64 = 0;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("jpg") {
            continue;
        }
        if let Ok(meta) = entry.metadata() {
            if !meta.is_file() {
                continue;
            }
            let len = meta.len();
            let mtime = meta.modified().unwrap_or(std::time::UNIX_EPOCH);
            total_bytes = total_bytes.saturating_add(len);
            files.push((path, len, mtime));
        }
    }
    if total_bytes <= max_bytes || files.is_empty() {
        return 0;
    }
    files.sort_by_key(|(_, _, mtime)| *mtime);
    let target_bytes = (max_bytes as f64 * 0.8) as u64;
    let mut removed = 0usize;
    for (path, len, _) in files {
        if total_bytes <= target_bytes {
            break;
        }
        if fs::remove_file(&path).is_ok() {
            total_bytes = total_bytes.saturating_sub(len);
            removed += 1;
        }
    }
    removed
}

/// Fast Stage 1 Contact Sheet preview decoder (2–5ms via embedded camera JPEG for RAWs
/// or fast downscale for rasters), respecting EXIF / XMP orientation & flip.
/// Strictly for Grid/Filmstrip tiles (Detail viewport always decodes linear Bayer RAW).
pub fn decode_fast_preview_rgba8(path: &Path, max_dim: u32) -> Option<ThumbnailRgba> {
    let target = max_dim.max(32);
    let path_str = path.to_string_lossy();
    let img = if is_raw_file_path(&path_str) {
        let jpeg_bytes = extract_preview_jpeg(path).ok()?;
        image::load_from_memory(&jpeg_bytes).ok()?
    } else {
        let bytes = fs::read(path).ok()?;
        image::load_from_memory(&bytes).ok()?
    };
    let scaled = img.thumbnail(target, target).to_rgba8();
    let (w, h) = scaled.dimensions();

    let mut edits = EditSettings::default();
    if crate::io::has_adjacent_xmp_sidecar(path) {
        if let Ok(xmp) = read_xmp_file(path) {
            edits.rotation = xmp.edits.rotation;
            edits.flip_horizontal = xmp.edits.flip_horizontal;
            edits.flip_vertical = xmp.edits.flip_vertical;
        }
    }
    if edits.rotation == 0 && !edits.flip_horizontal && !edits.flip_vertical {
        if let Ok(meta) = extract_metadata_fast(path) {
            if let Some(orient) = meta.orientation {
                let ex = decode_exif_orientation(orient);
                edits.rotation = ex.rotation;
                edits.flip_horizontal = ex.flip_horizontal;
                edits.flip_vertical = ex.flip_vertical;
            }
        }
    }

    Some(apply_geometry_transform(scaled.into_raw(), w, h, &edits))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disk_cache_roundtrip_and_xmp_invalidation() {
        let base = std::env::temp_dir().join(format!("fp_thumb_disk_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).unwrap();
        let cache_dir = base.join("cache");
        let photo = base.join("DSC0001.ARW");
        fs::write(&photo, b"raw-bytes").unwrap();

        let thumb = ThumbnailRgba {
            width: 4,
            height: 4,
            rgba8: [120, 128, 136, 255].repeat(16),
        };
        store_cached_thumbnail(&cache_dir, &photo, 360, &thumb).unwrap();
        let loaded = load_cached_thumbnail(&cache_dir, &photo, 360).expect("cache hit");
        assert_eq!(loaded.width, 4);
        assert_eq!(loaded.height, 4);

        let key_before = thumbnail_cache_key(&photo, 360);
        let xmp = base.join("DSC0001.ARW.xmp");
        fs::write(&xmp, b"<x:xmpmeta/>").unwrap();
        let key_after_ext_xmp = thumbnail_cache_key(&photo, 360);
        assert_ne!(key_before, key_after_ext_xmp);
        assert!(load_cached_thumbnail(&cache_dir, &photo, 360).is_none());

        // Creating/updating `<stem>.xmp` alongside `<file>.<ext>.xmp` must also invalidate the key.
        let stem_xmp = base.join("DSC0001.xmp");
        fs::write(&stem_xmp, b"<x:xmpmeta rating='5'/>").unwrap();
        let key_after_stem_xmp = thumbnail_cache_key(&photo, 360);
        assert_ne!(key_after_ext_xmp, key_after_stem_xmp);

        fs::write(&photo, b"raw-bytes-updated-longer").unwrap();
        assert_ne!(key_after_stem_xmp, thumbnail_cache_key(&photo, 360));
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn disk_cache_prunes_oldest_entries_above_byte_cap() {
        let dir = std::env::temp_dir().join(format!(
            "firstproof_thumb_prune_test_{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        for idx in 0..5 {
            let p = dir.join(format!("t_{idx}.jpg"));
            fs::write(&p, vec![0xAAu8; 1024]).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(5));
        }

        let removed = prune_disk_cache_if_needed(&dir, 3000);
        assert!(removed >= 3, "expected oldest entries pruned to <=80% of cap");
        let remaining = fs::read_dir(&dir).unwrap().count();
        assert!(remaining <= 2);

        let _ = fs::remove_dir_all(&dir);
    }
}
