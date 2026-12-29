use firstproof_engine::EditSettings;

use crate::RendererError;

/// Vertex transform parameters uploaded alongside the 368-byte canonical fragment UBO.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RenderGeometry {
    pub fit_scale: [f32; 2],
    pub zoom_scale: f32,
    pub pan_offset: [f32; 2],
    pub flip: [f32; 2],
    pub rotation_deg: i32,
}

impl Default for RenderGeometry {
    fn default() -> Self {
        Self {
            fit_scale: [1.0, 1.0],
            zoom_scale: 1.0,
            pan_offset: [0.0, 0.0],
            flip: [0.0, 0.0],
            rotation_deg: 0,
        }
    }
}

/// Output encoding mode for viewport surfaces and offscreen targets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SurfaceColorMode {
    /// Default 8-bit SDR sRGB output (linear view format; WGSL performs terminal encoding).
    SdrSrgb,
    /// Opt-in linear wide-gamut HDR float output (`Rgba16Float`).
    HdrLinear,
}

/// Static capabilities reported by an initialized [`ViewportRenderer`] backend.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RendererCapabilities {
    pub backend_name: String,
    pub adapter_name: String,
    pub supports_dmabuf: bool,
    pub supports_hdr_surface: bool,
    pub max_texture_dim: u32,
}

/// UI-toolkit-independent interface shared by Phase 1 GL and Phase 2 `wgpu` darkroom renderers.
pub trait ViewportRenderer {
    fn capabilities(&self) -> &RendererCapabilities;
    fn has_display_icc_lut(&self) -> bool;

    /// Uploads a Linear Rec.2020 `RGBA16F` frame (`rgba16f` contains `width * height * 4` IEEE halfs).
    fn upload_raw_f16(
        &mut self,
        width: u32,
        height: u32,
        rgba16f: &[u16],
    ) -> Result<(), RendererError>;

    /// Uploads an SDR 8-bit `RGBA8` frame (`rgba8` contains `width * height * 4` bytes).
    fn upload_rgba8(
        &mut self,
        width: u32,
        height: u32,
        rgba8: &[u8],
    ) -> Result<(), RendererError>;

    /// Evaluates master and per-channel RGB tone curve LUTs via `firstproof-engine` and uploads them.
    fn upload_tone_curves(&mut self, edits: &EditSettings) -> Result<(), RendererError>;

    /// Uploads a creative 3D `.cube` LUT (`data` in red-fastest order).
    fn upload_lut3d(&mut self, size: u32, data: &[[f32; 3]]) -> Result<(), RendererError>;

    /// Resets the creative 3D LUT slot to an identity `2x2x2` cube.
    fn clear_lut3d(&mut self) -> Result<(), RendererError>;

    /// Uploads a LittleCMS2 3D display-calibration or soft-proof LUT (`rgba32f_bytes` in red-fastest order).
    fn upload_display_icc_lut(
        &mut self,
        size: u32,
        rgba32f_bytes: &[u8],
    ) -> Result<(), RendererError>;

    /// Resets the display-calibration / soft-proof 3D LUT slot to an identity `2x2x2` cube.
    fn clear_display_icc_lut(&mut self) -> Result<(), RendererError>;

    /// Uploads an auxiliary gain map (`RGBA8`, e.g. ISO 21496-1 / UltraHDR).
    fn upload_gain_map(
        &mut self,
        width: u32,
        height: u32,
        rgba8: &[u8],
    ) -> Result<(), RendererError>;

    /// Resets the gain map slot to a neutral `1x1` placeholder.
    fn clear_gain_map(&mut self) -> Result<(), RendererError>;
}
