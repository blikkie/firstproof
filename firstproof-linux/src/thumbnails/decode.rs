pub use firstproof_core::thumbnail::{
    apply_geometry_transform, decode_thumbnail_rgba8, develop_raster_thumbnail,
    develop_raw_f16_thumbnail, normalize_raw_thumbnail_edits, ThumbnailRgba,
};
use firstproof_engine::EditSettings;

use crate::io::{LoadedPhoto, PhotoPixels};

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
