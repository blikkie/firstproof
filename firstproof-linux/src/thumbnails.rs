use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};

use firstproof_core::raw::extract_metadata_fast;
use firstproof_core::raw_decoder::{RawDecoder, RawlerDecoder};
use firstproof_core::xmp::read_xmp_file;
use firstproof_engine::{
    decode_exif_orientation, develop_pixel_pipeline, evaluate_all_curves_lut, f16_to_f32,
    is_neutral_edits, is_raw_file_path, AllCurvesLutRecord, EditSettings,
};
use gtk4::gdk;
use gtk4::glib;

use crate::io::{LoadedPhoto, PhotoPixels};

const DEFAULT_MAX_CACHED_TEXTURES: usize = 480;
const MAX_PENDING_THUMBS: usize = 64;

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
    match &photo.pixels {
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

fn apply_geometry_transform(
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

struct SharedQueue {
    generation: u64,
    pending: VecDeque<(u64, PathBuf)>,
    max_dim: u32,
}

struct CompletedThumb {
    generation: u64,
    path: String,
    thumb: Option<ThumbnailRgba>,
}

/// Bounded asynchronous thumbnail cache producing `gdk::MemoryTexture` objects on the GTK loop.
pub struct ThumbnailManager {
    textures: HashMap<String, gdk::MemoryTexture>,
    lru_order: VecDeque<String>,
    max_cached: usize,
    in_flight: HashSet<String>,
    generation: u64,
    queue: Arc<(Mutex<SharedQueue>, Condvar)>,
    completed_rx: std::sync::mpsc::Receiver<CompletedThumb>,
}

impl Default for ThumbnailManager {
    fn default() -> Self {
        Self::new(360)
    }
}

impl ThumbnailManager {
    pub fn new(max_dim: u32) -> Self {
        Self::with_capacity(max_dim, DEFAULT_MAX_CACHED_TEXTURES)
    }

    pub fn with_capacity(max_dim: u32, max_cached: usize) -> Self {
        let queue = Arc::new((
            Mutex::new(SharedQueue {
                generation: 1,
                pending: VecDeque::new(),
                max_dim,
            }),
            Condvar::new(),
        ));
        let (tx, rx) = std::sync::mpsc::sync_channel::<CompletedThumb>(64);

        let workers = std::thread::available_parallelism()
            .map(|n| (n.get() / 2).clamp(2, 4))
            .unwrap_or(2);
        for _ in 0..workers {
            let q = Arc::clone(&queue);
            let sender = tx.clone();
            std::thread::spawn(move || loop {
                let job = {
                    let (lock, cvar) = &*q;
                    let mut guard = lock.lock().unwrap_or_else(|e| e.into_inner());
                    while guard.pending.is_empty() {
                        guard = cvar.wait(guard).unwrap_or_else(|e| e.into_inner());
                    }
                    let gen_now = guard.generation;
                    let dim = guard.max_dim;
                    guard.pending.pop_back().map(|(g, p)| (g, gen_now, dim, p))
                };
                let Some((req_gen, gen_now, dim, path)) = job else {
                    continue;
                };
                if req_gen != gen_now {
                    continue;
                }
                let thumb = decode_thumbnail_rgba8(&path, dim).ok();
                let _ = sender.send(CompletedThumb {
                    generation: req_gen,
                    path: path.to_string_lossy().to_string(),
                    thumb,
                });
            });
        }

        Self {
            textures: HashMap::new(),
            lru_order: VecDeque::new(),
            max_cached: max_cached.max(16),
            in_flight: HashSet::new(),
            generation: 1,
            queue,
            completed_rx: rx,
        }
    }

    pub fn clear(&mut self) {
        self.textures.clear();
        self.lru_order.clear();
        self.in_flight.clear();
        self.generation = self.generation.wrapping_add(1);
        let (lock, _) = &*self.queue;
        let mut guard = lock.lock().unwrap_or_else(|e| e.into_inner());
        guard.generation = self.generation;
        guard.pending.clear();
    }

    pub fn cached_count(&self) -> usize {
        self.textures.len()
    }

    pub fn is_in_flight(&self, path: &str) -> bool {
        self.in_flight.contains(path)
    }

    pub fn get_texture(&self, path: &str) -> Option<&gdk::MemoryTexture> {
        self.textures.get(path)
    }

    pub fn insert_live_thumbnail(&mut self, path: &str, thumb: ThumbnailRgba) {
        self.insert_cached_texture(path.to_string(), rgba_to_memory_texture(thumb));
    }

    fn insert_cached_texture(&mut self, path: String, tex: gdk::MemoryTexture) {
        if self.textures.contains_key(&path) {
            self.lru_order.retain(|p| p != &path);
        }
        self.lru_order.push_back(path.clone());
        self.textures.insert(path, tex);
        while self.textures.len() > self.max_cached {
            if let Some(evicted) = self.lru_order.pop_front() {
                self.textures.remove(&evicted);
            } else {
                break;
            }
        }
    }

    pub fn request_thumbnail(&mut self, path: &str) {
        if self.textures.contains_key(path) || self.in_flight.contains(path) {
            return;
        }
        self.in_flight.insert(path.to_string());
        let evicted_path = {
            let (lock, cvar) = &*self.queue;
            let mut guard = lock.lock().unwrap_or_else(|e| e.into_inner());
            let evicted = if guard.pending.len() >= MAX_PENDING_THUMBS {
                guard.pending.pop_front().map(|(_, p)| p)
            } else {
                None
            };
            guard
                .pending
                .push_back((self.generation, PathBuf::from(path)));
            cvar.notify_one();
            evicted
        };
        if let Some(evicted) = evicted_path {
            self.in_flight.remove(evicted.to_string_lossy().as_ref());
        }
    }

    /// Drains any finished background thumbnails into `gdk::MemoryTexture` objects (bounded per tick
    /// to keep the GTK loop responsive) and returns updated photo paths.
    pub fn drain_ready(&mut self) -> Vec<String> {
        let mut updated = Vec::new();
        while updated.len() < 12 {
            let Ok(item) = self.completed_rx.try_recv() else {
                break;
            };
            if item.generation == self.generation {
                self.in_flight.remove(&item.path);
                if let Some(thumb) = item.thumb {
                    self.insert_cached_texture(item.path.clone(), rgba_to_memory_texture(thumb));
                    updated.push(item.path);
                }
            }
        }
        updated
    }
}

fn rgba_to_memory_texture(thumb: ThumbnailRgba) -> gdk::MemoryTexture {
    let stride = thumb.width as usize * 4;
    let bytes = glib::Bytes::from_owned(thumb.rgba8);
    gdk::MemoryTexture::new(
        thumb.width as i32,
        thumb.height as i32,
        gdk::MemoryFormat::R8g8b8a8,
        &bytes,
        stride,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use firstproof_engine::f32_to_f16;

    #[test]
    fn raw_f16_thumbnail_preserves_boundary_anchoring_and_rotation() {
        let mut buf = Vec::with_capacity(4 * 2 * 4);
        for y in 0..2 {
            for x in 0..4 {
                let v = if x < 2 && y == 0 { 0.0 } else { 0.18 };
                let h = f32_to_f16(v);
                buf.extend_from_slice(&[h, h, h, f32_to_f16(1.0)]);
            }
        }

        let edits = EditSettings::default();
        let thumb = develop_raw_f16_thumbnail(&buf, 4, 2, &edits, 4);
        assert_eq!(thumb.width, 4);
        assert_eq!(thumb.height, 2);
        assert_eq!(&thumb.rgba8[0..4], &[0, 0, 0, 255]);

        let mut rot_edits = EditSettings::default();
        rot_edits.rotation = 90;
        let rotated = develop_raw_f16_thumbnail(&buf, 4, 2, &rot_edits, 4);
        assert_eq!(rotated.width, 2);
        assert_eq!(rotated.height, 4);
    }

    #[test]
    fn raw_f16_thumbnail_normalizes_as_shot_wb_without_double_shift() {
        // Synthetic tungsten-balanced grey frame already balanced in `to_binned_linear_f16`.
        let mid = f32_to_f16(0.18);
        let one = f32_to_f16(1.0);
        let pixels = PhotoPixels::RawF16(vec![
            mid, mid, mid, one, mid, mid, mid, one, mid, mid, mid, one, mid, mid, mid, one,
        ]);
        let histogram_f16 = crate::io::build_histogram_f16_proxy(2, 2, &pixels);
        let photo = LoadedPhoto {
            path: PathBuf::from("/tmp/tungsten.arw"),
            file_name: "tungsten.arw".to_string(),
            width: 2,
            height: 2,
            is_linear_raw: true,
            pixels,
            edits: EditSettings {
                temperature: 3200.0,
                tint: -8.0,
                ..EditSettings::default()
            },
            as_shot_temperature: 3200.0,
            as_shot_tint: -8.0,
            rating: 0,
            status: "None".to_string(),
            histogram_f16,
        };

        let thumb = render_thumbnail_from_loaded_photo(&photo, &photo.edits, 64);
        let r = thumb.rgba8[0] as i32;
        let g = thumb.rgba8[1] as i32;
        let b = thumb.rgba8[2] as i32;
        assert!(
            (r - b).abs() <= 1 && (g - b).abs() <= 1,
            "As-shot 3200K RAW should render neutral achromatic without blue/amber double shift: [{r}, {g}, {b}]"
        );
    }

    #[test]
    fn thumbnail_manager_bounds_lru_cache_and_clears_inflight_on_error() {
        let mut mgr = ThumbnailManager::with_capacity(64, 16);
        for i in 0..24 {
            let thumb = ThumbnailRgba {
                width: 2,
                height: 2,
                rgba8: vec![128; 16],
            };
            mgr.insert_live_thumbnail(&format!("/tmp/photo_{i}.jpg"), thumb);
        }
        assert_eq!(mgr.cached_count(), 16);
        assert!(mgr.get_texture("/tmp/photo_0.jpg").is_none());
        assert!(mgr.get_texture("/tmp/photo_23.jpg").is_some());

        let missing = "/tmp/nonexistent_firstproof_thumb_test_file.arw";
        mgr.request_thumbnail(missing);
        assert!(mgr.is_in_flight(missing));

        for _ in 0..100 {
            let _ = mgr.drain_ready();
            if !mgr.is_in_flight(missing) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(
            !mgr.is_in_flight(missing),
            "Failed thumbnail decode must clear in_flight state"
        );
    }
}
