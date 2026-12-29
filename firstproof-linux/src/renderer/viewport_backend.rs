use std::os::fd::AsRawFd;
use std::sync::atomic::Ordering;

use firstproof_engine::EditSettings;
use firstproof_engine::ShaderUniformsRaw;
use firstproof_renderer::linux_dmabuf::LinuxDmabufSwapRing;
use firstproof_renderer::offscreen::OffscreenTarget;
use firstproof_renderer::{
    RenderGeometry, RendererCapabilities, RendererError, SurfaceColorMode, ViewportRenderer,
    WgpuDarkroomRenderer, WgpuRendererOptions,
};
use gtk4::{gdk, glib};

use crate::renderer::GlDarkroomRenderer;

/// Runtime viewport backend selector driven by `FIRSTPROOF_RENDERER=auto|wgpu|gl`.
///
/// Per approved Wave 8 spec §8.2, `Auto` defaults to `wgpu` (Vulkan DMA-BUF → `GdkMemoryTexture`
/// fallback), falling back to Phase 1 `GlDarkroomRenderer` only if `wgpu` initialization fails.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RendererChoice {
    Auto,
    Wgpu,
    Gl,
}

impl RendererChoice {
    pub fn from_env() -> Self {
        match std::env::var("FIRSTPROOF_RENDERER") {
            Ok(val) => Self::from_env_str(&val),
            Err(_) => Self::Auto,
        }
    }

    pub fn from_env_str(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "gl" | "opengl" | "gles" => Self::Gl,
            "wgpu" | "vulkan" => Self::Wgpu,
            _ => Self::Auto,
        }
    }
}

/// Presents `WgpuDarkroomRenderer` frames into GTK 4 via `GdkDmabufTexture` with automatic
/// `GdkMemoryTexture` fallback when DMA-BUF export is unavailable or disabled.
pub struct WgpuLinuxPresenter {
    // Field drop order is significant: drop DMA-BUF ring & offscreen target BEFORE the wgpu device.
    dmabuf_ring: Option<LinuxDmabufSwapRing>,
    offscreen: Option<OffscreenTarget>,
    renderer: WgpuDarkroomRenderer,
    use_dmabuf: bool,
    logged_dmabuf_fallback: bool,
}

impl WgpuLinuxPresenter {
    pub fn new(options: WgpuRendererOptions) -> Result<Self, RendererError> {
        let renderer = WgpuDarkroomRenderer::new(options)?;
        let env_disable_dmabuf = std::env::var("FIRSTPROOF_DMABUF")
            .is_ok_and(|v| v.trim() == "0" || v.trim().eq_ignore_ascii_case("false"));
        let use_dmabuf = !env_disable_dmabuf && renderer.supports_linux_dmabuf();
        let dmabuf_ring = use_dmabuf.then(LinuxDmabufSwapRing::new);
        Ok(Self {
            dmabuf_ring,
            offscreen: None,
            renderer,
            use_dmabuf,
            logged_dmabuf_fallback: false,
        })
    }

    pub fn new_default() -> Result<Self, RendererError> {
        Self::new(WgpuRendererOptions::default())
    }

    #[cfg(test)]
    pub fn new_fallback() -> Result<Self, RendererError> {
        Self::new(WgpuRendererOptions {
            prefer_fallback_adapter: true,
        })
    }

    pub fn backend_badge_label(&self) -> &'static str {
        if self.use_dmabuf {
            "Vulkan DMA-BUF"
        } else {
            "Vulkan"
        }
    }

    pub fn upload_display_icc_lut(&mut self, size: u32, bytes: &[u8]) -> Result<(), RendererError> {
        self.renderer.upload_display_icc_lut(size, bytes)
    }

    /// Renders a frame into a `gdk::Texture` tagged with the matching `gdk::ColorState`.
    pub fn render_to_gdk_texture(
        &mut self,
        display: &gdk::Display,
        phys_w: u32,
        phys_h: u32,
        color_mode: SurfaceColorMode,
        uniforms: &ShaderUniformsRaw,
        geom: &RenderGeometry,
    ) -> Result<gdk::Texture, RendererError> {
        let w = phys_w.max(1);
        let h = phys_h.max(1);

        if self.use_dmabuf {
            let hdr_ok = color_mode == SurfaceColorMode::SdrSrgb
                || self.renderer.supports_linux_hdr_dmabuf();
            if hdr_ok {
                match self.try_render_dmabuf(display, w, h, color_mode, uniforms, geom) {
                    Ok(Some(tex)) => return Ok(tex),
                    // All ring slots are transiently retained by the compositor; fall back for
                    // this frame only while keeping DMA-BUF enabled for subsequent frames.
                    Ok(None) => {}
                    Err(err) => {
                        if !self.logged_dmabuf_fallback {
                            eprintln!(
                                "firstproof-linux: DMA-BUF presentation unavailable ({err}); falling back to GdkMemoryTexture"
                            );
                            self.logged_dmabuf_fallback = true;
                        }
                        self.use_dmabuf = false;
                        if let Some(mut ring) = self.dmabuf_ring.take() {
                            ring.release_all(self.renderer.device());
                        }
                    }
                }
            }
        }

        self.render_memory_texture(w, h, color_mode, uniforms, geom)
    }

    fn try_render_dmabuf(
        &mut self,
        display: &gdk::Display,
        w: u32,
        h: u32,
        color_mode: SurfaceColorMode,
        uniforms: &ShaderUniformsRaw,
        geom: &RenderGeometry,
    ) -> Result<Option<gdk::Texture>, RendererError> {
        let ring = self
            .dmabuf_ring
            .as_mut()
            .ok_or_else(|| RendererError::Surface("DMA-BUF ring not initialized".into()))?;
        let Some(frame) = ring.render_frame(&mut self.renderer, w, h, color_mode, uniforms, geom)?
        else {
            return Ok(None);
        };

        let color_state = gdk_color_state_for(color_mode);
        let builder = gdk::DmabufTextureBuilder::new();
        builder.set_display(display);
        builder.set_width(frame.width);
        builder.set_height(frame.height);
        builder.set_fourcc(frame.fourcc);
        builder.set_modifier(frame.modifier);
        builder.set_n_planes(1);
        builder.set_fd(0, frame.fd.as_raw_fd());
        builder.set_stride(0, frame.stride);
        builder.set_offset(0, frame.offset);
        builder.set_premultiplied(true);
        builder.set_color_state(Some(&color_state));

        let owned_fd = frame.fd;
        let release_flag = frame.release_flag;
        // `gdk4::DmabufTextureBuilder::build_with_release_func` invokes the release closure when
        // the resulting `GdkTexture` is finalized. Clearing `err_flag` on `Err` guarantees the
        // swap ring slot never stays stuck `in_use` if GDK rejects the DMA-BUF parameters.
        let err_flag = release_flag.clone();
        match unsafe {
            builder.build_with_release_func(move || {
                release_flag.store(false, Ordering::Release);
                drop(owned_fd);
            })
        } {
            Ok(tex) => Ok(Some(tex)),
            Err(err) => {
                err_flag.store(false, Ordering::Release);
                Err(RendererError::Surface(format!(
                    "GdkDmabufTextureBuilder failed: {err}"
                )))
            }
        }
    }

    pub fn render_memory_texture(
        &mut self,
        w: u32,
        h: u32,
        color_mode: SurfaceColorMode,
        uniforms: &ShaderUniformsRaw,
        geom: &RenderGeometry,
    ) -> Result<gdk::Texture, RendererError> {
        let format = WgpuDarkroomRenderer::target_format_for(color_mode);
        let needs_alloc = self
            .offscreen
            .as_ref()
            .is_none_or(|t| !t.matches(w, h, format));
        if needs_alloc {
            self.offscreen = Some(OffscreenTarget::new(self.renderer.device(), w, h, format)?);
        }
        let target = self.offscreen.as_ref().expect("offscreen target allocated");
        let packed = self.renderer.render_into_offscreen(target, uniforms, geom)?;

        let (mem_fmt, bytes_per_pixel) = match color_mode {
            SurfaceColorMode::SdrSrgb => (gdk::MemoryFormat::R8g8b8a8, 4usize),
            SurfaceColorMode::HdrLinear => (gdk::MemoryFormat::R16g16b16a16Float, 8usize),
        };
        let color_state = gdk_color_state_for(color_mode);
        let gbytes = glib::Bytes::from_owned(packed);
        let builder = gdk::MemoryTextureBuilder::new();
        builder.set_width(w as i32);
        builder.set_height(h as i32);
        builder.set_stride(w as usize * bytes_per_pixel);
        builder.set_format(mem_fmt);
        builder.set_color_state(Some(&color_state));
        builder.set_bytes(Some(&gbytes));
        Ok(builder.build())
    }

    pub fn destroy(&mut self) {
        if let Some(mut ring) = self.dmabuf_ring.take() {
            ring.release_all(self.renderer.device());
        }
        self.offscreen = None;
    }
}

/// Active viewport renderer stored inside [`crate::state::DarkroomAppState`].
pub enum ActiveViewportRenderer {
    Wgpu(Box<WgpuLinuxPresenter>),
    Gl(Box<GlDarkroomRenderer>),
}

impl ActiveViewportRenderer {
    pub fn capabilities(&self) -> &RendererCapabilities {
        match self {
            Self::Wgpu(p) => p.renderer.capabilities(),
            Self::Gl(r) => r.capabilities(),
        }
    }

    pub fn backend_label(&self) -> &'static str {
        match self {
            Self::Wgpu(p) => p.backend_badge_label(),
            Self::Gl(r) => r.profile().label(),
        }
    }

    pub fn has_display_icc_lut(&self) -> bool {
        match self {
            Self::Wgpu(p) => p.renderer.has_display_icc_lut(),
            Self::Gl(r) => r.has_display_icc_lut(),
        }
    }

    pub fn upload_raw_f16(&mut self, w: u32, h: u32, data: &[u16]) -> Result<(), RendererError> {
        match self {
            Self::Wgpu(p) => p.renderer.upload_raw_f16(w, h, data),
            Self::Gl(r) => ViewportRenderer::upload_raw_f16(r.as_mut(), w, h, data),
        }
    }

    pub fn upload_rgba8(&mut self, w: u32, h: u32, data: &[u8]) -> Result<(), RendererError> {
        match self {
            Self::Wgpu(p) => p.renderer.upload_rgba8(w, h, data),
            Self::Gl(r) => ViewportRenderer::upload_rgba8(r.as_mut(), w, h, data),
        }
    }

    pub fn upload_tone_curves(&mut self, edits: &EditSettings) -> Result<(), RendererError> {
        match self {
            Self::Wgpu(p) => p.renderer.upload_tone_curves(edits),
            Self::Gl(r) => ViewportRenderer::upload_tone_curves(r.as_mut(), edits),
        }
    }

    pub fn upload_lut3d(&mut self, size: u32, data: &[[f32; 3]]) -> Result<(), RendererError> {
        match self {
            Self::Wgpu(p) => p.renderer.upload_lut3d(size, data),
            Self::Gl(r) => ViewportRenderer::upload_lut3d(r.as_mut(), size, data),
        }
    }

    pub fn clear_lut3d(&mut self) -> Result<(), RendererError> {
        match self {
            Self::Wgpu(p) => p.renderer.clear_lut3d(),
            Self::Gl(r) => ViewportRenderer::clear_lut3d(r.as_mut()),
        }
    }

    pub fn upload_display_icc_lut(&mut self, size: u32, bytes: &[u8]) -> Result<(), RendererError> {
        match self {
            Self::Wgpu(p) => p.renderer.upload_display_icc_lut(size, bytes),
            Self::Gl(r) => ViewportRenderer::upload_display_icc_lut(r.as_mut(), size, bytes),
        }
    }

    pub fn clear_display_icc_lut(&mut self) -> Result<(), RendererError> {
        match self {
            Self::Wgpu(p) => p.renderer.clear_display_icc_lut(),
            Self::Gl(r) => ViewportRenderer::clear_display_icc_lut(r.as_mut()),
        }
    }

    pub fn destroy(&mut self) {
        match self {
            Self::Wgpu(p) => p.destroy(),
            Self::Gl(r) => r.destroy(),
        }
    }
}

fn gdk_color_state_for(color_mode: SurfaceColorMode) -> gdk::ColorState {
    match color_mode {
        SurfaceColorMode::SdrSrgb => gdk::ColorState::srgb(),
        // `darkroom.wgsl` converts HDR output (`edrEnabled != 0`) into Linear Display P3
        // (`LINEAR_SRGB_TO_DISPLAY_P3`), which corresponds to CICP primaries 12, linear TF 8,
        // identity matrix 0, full range.
        SurfaceColorMode::HdrLinear => {
            let params = gdk::CicpParams::new();
            params.set_color_primaries(12);
            params.set_transfer_function(8);
            params.set_matrix_coefficients(0);
            params.set_range(gdk::CicpRange::Full);
            params
                .build_color_state()
                .unwrap_or_else(|_| gdk::ColorState::rec2100_linear())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use firstproof_engine::UniformPackContext;
    use gtk4::prelude::TextureExt;

    #[test]
    fn renderer_choice_parses_env_values() {
        assert_eq!(RendererChoice::from_env_str(""), RendererChoice::Auto);
        assert_eq!(RendererChoice::from_env_str("auto"), RendererChoice::Auto);
        assert_eq!(RendererChoice::from_env_str("wgpu"), RendererChoice::Wgpu);
        assert_eq!(RendererChoice::from_env_str("Vulkan"), RendererChoice::Wgpu);
        assert_eq!(RendererChoice::from_env_str("gl"), RendererChoice::Gl);
        assert_eq!(RendererChoice::from_env_str("GLES"), RendererChoice::Gl);
        assert_eq!(RendererChoice::from_env_str("unknown"), RendererChoice::Auto);
    }

    #[test]
    fn wgpu_presenter_renders_sdr_and_hdr_memory_textures() {
        let mut presenter = WgpuLinuxPresenter::new_fallback().expect("fallback wgpu presenter");
        let edits = EditSettings::default();
        let mut ctx = UniformPackContext::with_edits(&edits, 1.0);
        ctx.is_linear_raw = true;
        let sdr_uniforms = ShaderUniformsRaw::pack(&ctx);

        let sdr_tex = presenter
            .render_memory_texture(16, 12, SurfaceColorMode::SdrSrgb, &sdr_uniforms, &RenderGeometry::default())
            .expect("SDR GdkMemoryTexture");
        assert_eq!(sdr_tex.width(), 16);
        assert_eq!(sdr_tex.height(), 12);

        ctx.edr_enabled = true;
        ctx.edr_headroom = 2.0;
        let hdr_uniforms = ShaderUniformsRaw::pack(&ctx);
        let hdr_tex = presenter
            .render_memory_texture(16, 12, SurfaceColorMode::HdrLinear, &hdr_uniforms, &RenderGeometry::default())
            .expect("HDR GdkMemoryTexture");
        assert_eq!(hdr_tex.width(), 16);
        assert_eq!(hdr_tex.height(), 12);

        presenter.destroy();
    }
}
