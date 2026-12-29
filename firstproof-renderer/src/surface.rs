//! Windowed `wgpu::Surface` presenter for native desktop hosts (Vulkan, Direct3D 12, Metal).
//!
//! Enforces linear render-target formats because `darkroom.wgsl` performs terminal sRGB
//! encoding when SDR is active, and keeps SDR as the default until a host explicitly opts
//! into HDR with verified display headroom.

use firstproof_engine::ShaderUniformsRaw;

use crate::{
    RenderGeometry, RendererError, SurfaceColorMode, WgpuDarkroomRenderer, WgpuRendererOptions,
};

/// Platform-neutral parameters describing a windowed swapchain configuration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SurfaceConfigSpec {
    pub width: u32,
    pub height: u32,
    pub color_mode: SurfaceColorMode,
    pub vsync: bool,
}

impl SurfaceConfigSpec {
    pub fn sdr(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            color_mode: SurfaceColorMode::SdrSrgb,
            vsync: true,
        }
    }
}

/// Pure swapchain configuration resolver shared by Linux Vulkan and Windows Direct3D 12 hosts.
///
/// - SDR prefers linear `Bgra8Unorm`, then `Rgba8Unorm`, and rejects `-Srgb`-only capabilities
///   so terminal encoding in `darkroom.wgsl` is never double-gamma encoded.
/// - HDR requires `Rgba16Float`.
/// - Zero width or height is rejected explicitly rather than silently clamped.
pub fn resolve_surface_configuration(
    caps: &wgpu::SurfaceCapabilities,
    spec: SurfaceConfigSpec,
) -> Result<wgpu::SurfaceConfiguration, RendererError> {
    if spec.width == 0 || spec.height == 0 {
        return Err(RendererError::Surface(format!(
            "Surface dimensions must be non-zero, got {}x{}",
            spec.width, spec.height
        )));
    }

    let format = match spec.color_mode {
        SurfaceColorMode::SdrSrgb => [
            wgpu::TextureFormat::Bgra8Unorm,
            wgpu::TextureFormat::Rgba8Unorm,
        ]
        .into_iter()
        .find(|f| caps.formats.contains(f))
        .ok_or_else(|| {
            RendererError::Surface(format!(
                "Surface exposes no linear 8-bit SDR format (got {:?}); refusing *-Srgb to avoid double gamma",
                caps.formats
            ))
        })?,
        SurfaceColorMode::HdrLinear => {
            if caps.formats.contains(&wgpu::TextureFormat::Rgba16Float) {
                wgpu::TextureFormat::Rgba16Float
            } else {
                return Err(RendererError::Surface(format!(
                    "Surface does not support HDR Rgba16Float (got {:?})",
                    caps.formats
                )));
            }
        }
    };

    let preferred_present_modes: &[wgpu::PresentMode] = if spec.vsync {
        &[wgpu::PresentMode::Fifo, wgpu::PresentMode::AutoVsync]
    } else {
        &[
            wgpu::PresentMode::Mailbox,
            wgpu::PresentMode::Immediate,
            wgpu::PresentMode::Fifo,
        ]
    };
    let present_mode = preferred_present_modes
        .iter()
        .copied()
        .find(|m| caps.present_modes.contains(m))
        .or_else(|| caps.present_modes.first().copied())
        .ok_or_else(|| RendererError::Surface("Surface reports no present modes".into()))?;

    let alpha_mode = [
        wgpu::CompositeAlphaMode::Opaque,
        wgpu::CompositeAlphaMode::Auto,
    ]
    .into_iter()
    .find(|m| caps.alpha_modes.contains(m))
    .or_else(|| caps.alpha_modes.first().copied())
    .ok_or_else(|| RendererError::Surface("Surface reports no composite alpha modes".into()))?;

    let color_space = match spec.color_mode {
        SurfaceColorMode::SdrSrgb => wgpu::SurfaceColorSpace::Srgb,
        // Note: `darkroom.wgsl` currently emits Linear Display P3 primaries when `edrEnabled != 0`;
        // callers targeting an `ExtendedSrgbLinear` (BT.709/scRGB) surface must convert primaries
        // from Display P3 to linear Rec.709 before presenting.
        SurfaceColorMode::HdrLinear => wgpu::SurfaceColorSpace::ExtendedSrgbLinear,
    };
    if let Some(required_flag) = color_space.to_color_spaces() {
        let supported = caps.color_spaces(format);
        if !supported.contains(required_flag) {
            return Err(RendererError::Surface(format!(
                "Surface format {format:?} does not support {color_space:?} (supported: {supported:?})"
            )));
        }
    }

    Ok(wgpu::SurfaceConfiguration {
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        format,
        width: spec.width,
        height: spec.height,
        present_mode,
        desired_maximum_frame_latency: 2,
        alpha_mode,
        view_formats: vec![],
        color_space,
    })
}

/// Presenter that owns a `wgpu::Surface` paired with a compatible [`WgpuDarkroomRenderer`].
pub struct WindowSurfacePresenter<'window> {
    surface: wgpu::Surface<'window>,
    config: wgpu::SurfaceConfiguration,
    color_mode: SurfaceColorMode,
    renderer: WgpuDarkroomRenderer,
}

impl<'window> WindowSurfacePresenter<'window> {
    /// Initializes a surface-compatible [`WgpuDarkroomRenderer`] and configures the swapchain.
    pub fn new(
        instance: &wgpu::Instance,
        surface: wgpu::Surface<'window>,
        spec: SurfaceConfigSpec,
        options: WgpuRendererOptions,
    ) -> Result<Self, RendererError> {
        let renderer = WgpuDarkroomRenderer::new_for_surface(instance, &surface, options)?;
        let caps = surface.get_capabilities(renderer.adapter());
        let config = resolve_surface_configuration(&caps, spec)?;
        surface.configure(renderer.device(), &config);

        Ok(Self {
            surface,
            config,
            color_mode: spec.color_mode,
            renderer,
        })
    }

    pub fn color_mode(&self) -> SurfaceColorMode {
        self.color_mode
    }

    pub fn config(&self) -> &wgpu::SurfaceConfiguration {
        &self.config
    }

    pub fn renderer(&self) -> &WgpuDarkroomRenderer {
        &self.renderer
    }

    pub fn renderer_mut(&mut self) -> &mut WgpuDarkroomRenderer {
        &mut self.renderer
    }

    /// Reconfigures the swapchain for new physical pixel dimensions.
    pub fn resize(&mut self, width: u32, height: u32) -> Result<(), RendererError> {
        let spec = SurfaceConfigSpec {
            width,
            height,
            color_mode: self.color_mode,
            vsync: self.config.present_mode == wgpu::PresentMode::Fifo
                || self.config.present_mode == wgpu::PresentMode::AutoVsync,
        };
        let caps = self.surface.get_capabilities(self.renderer.adapter());
        let config = resolve_surface_configuration(&caps, spec)?;
        self.surface.configure(self.renderer.device(), &config);
        self.config = config;
        Ok(())
    }

    /// Switches output color mode (e.g. SDR default to explicit HDR opt-in) and reconfigures.
    pub fn set_color_mode(&mut self, color_mode: SurfaceColorMode) -> Result<(), RendererError> {
        let spec = SurfaceConfigSpec {
            width: self.config.width,
            height: self.config.height,
            color_mode,
            vsync: self.config.present_mode == wgpu::PresentMode::Fifo
                || self.config.present_mode == wgpu::PresentMode::AutoVsync,
        };
        let caps = self.surface.get_capabilities(self.renderer.adapter());
        let config = resolve_surface_configuration(&caps, spec)?;
        self.surface.configure(self.renderer.device(), &config);
        self.config = config;
        self.color_mode = color_mode;
        Ok(())
    }

    /// Acquires the next swapchain frame, runs the canonical darkroom pass, and presents it.
    ///
    /// Callers must ensure `uniforms.edr_enabled` matches `self.color_mode()` so linear HDR
    /// output is never written into an 8-bit SDR surface without terminal sRGB encoding.
    pub fn render_frame(
        &mut self,
        uniforms: &ShaderUniformsRaw,
        geom: &RenderGeometry,
    ) -> Result<(), RendererError> {
        let (output, suboptimal) = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(tex) => (tex, false),
            wgpu::CurrentSurfaceTexture::Suboptimal(tex) => (tex, true),
            wgpu::CurrentSurfaceTexture::Outdated => {
                self.surface.configure(self.renderer.device(), &self.config);
                return Err(RendererError::Surface("Surface outdated; reconfigured".into()));
            }
            wgpu::CurrentSurfaceTexture::Lost => {
                self.surface.configure(self.renderer.device(), &self.config);
                return Err(RendererError::Surface("Surface lost; reconfigured".into()));
            }
            wgpu::CurrentSurfaceTexture::Timeout => {
                return Err(RendererError::Surface("Surface acquire timed out".into()));
            }
            wgpu::CurrentSurfaceTexture::Occluded => {
                return Ok(());
            }
            wgpu::CurrentSurfaceTexture::Validation => {
                return Err(RendererError::Surface("Surface validation error".into()));
            }
        };

        let view = output
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        self.renderer
            .render_to_view(&view, self.config.format, uniforms, geom);
        self.renderer.queue().present(output);
        if suboptimal {
            self.surface.configure(self.renderer.device(), &self.config);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn caps_with(formats: Vec<wgpu::TextureFormat>) -> wgpu::SurfaceCapabilities {
        let format_capabilities = formats
            .iter()
            .map(|&format| {
                let color_spaces = if format == wgpu::TextureFormat::Rgba16Float {
                    wgpu::SurfaceColorSpaces::EXTENDED_SRGB_LINEAR
                } else {
                    wgpu::SurfaceColorSpaces::SRGB
                };
                wgpu::SurfaceFormatCapabilities {
                    format,
                    color_spaces,
                }
            })
            .collect();
        wgpu::SurfaceCapabilities {
            formats,
            format_capabilities,
            present_modes: vec![
                wgpu::PresentMode::Fifo,
                wgpu::PresentMode::Mailbox,
                wgpu::PresentMode::Immediate,
            ],
            alpha_modes: vec![
                wgpu::CompositeAlphaMode::Opaque,
                wgpu::CompositeAlphaMode::PreMultiplied,
            ],
            usages: wgpu::TextureUsages::RENDER_ATTACHMENT,
        }
    }

    #[test]
    fn sdr_prefers_linear_bgra_then_rgba() {
        let caps = caps_with(vec![
            wgpu::TextureFormat::Bgra8UnormSrgb,
            wgpu::TextureFormat::Rgba8Unorm,
            wgpu::TextureFormat::Bgra8Unorm,
        ]);
        let cfg = resolve_surface_configuration(&caps, SurfaceConfigSpec::sdr(1920, 1080))
            .expect("SDR config should resolve");
        assert_eq!(cfg.format, wgpu::TextureFormat::Bgra8Unorm);
        assert_eq!(cfg.color_space, wgpu::SurfaceColorSpace::Srgb);
        assert_eq!(cfg.present_mode, wgpu::PresentMode::Fifo);
        assert_eq!(cfg.alpha_mode, wgpu::CompositeAlphaMode::Opaque);

        let rgba_only = caps_with(vec![
            wgpu::TextureFormat::Rgba8UnormSrgb,
            wgpu::TextureFormat::Rgba8Unorm,
        ]);
        let cfg = resolve_surface_configuration(&rgba_only, SurfaceConfigSpec::sdr(800, 600))
            .expect("RGBA8 SDR config should resolve");
        assert_eq!(cfg.format, wgpu::TextureFormat::Rgba8Unorm);
    }

    #[test]
    fn sdr_rejects_srgb_only_surface() {
        let caps = caps_with(vec![
            wgpu::TextureFormat::Bgra8UnormSrgb,
            wgpu::TextureFormat::Rgba8UnormSrgb,
        ]);
        let err = resolve_surface_configuration(&caps, SurfaceConfigSpec::sdr(1280, 720))
            .expect_err("must refuse *-Srgb-only surface");
        assert!(err.to_string().contains("double gamma"));
    }

    #[test]
    fn hdr_requires_rgba16float() {
        let sdr_only = caps_with(vec![wgpu::TextureFormat::Bgra8Unorm]);
        let hdr_spec = SurfaceConfigSpec {
            width: 1280,
            height: 720,
            color_mode: SurfaceColorMode::HdrLinear,
            vsync: false,
        };
        assert!(resolve_surface_configuration(&sdr_only, hdr_spec).is_err());

        let hdr_caps = caps_with(vec![
            wgpu::TextureFormat::Bgra8Unorm,
            wgpu::TextureFormat::Rgba16Float,
        ]);
        let cfg = resolve_surface_configuration(&hdr_caps, hdr_spec)
            .expect("HDR config should resolve");
        assert_eq!(cfg.format, wgpu::TextureFormat::Rgba16Float);
        assert_eq!(cfg.color_space, wgpu::SurfaceColorSpace::ExtendedSrgbLinear);
        assert_eq!(cfg.present_mode, wgpu::PresentMode::Mailbox);
    }

    #[test]
    fn rejects_zero_dimensions() {
        let caps = caps_with(vec![wgpu::TextureFormat::Bgra8Unorm]);
        assert!(resolve_surface_configuration(&caps, SurfaceConfigSpec::sdr(0, 720)).is_err());
        assert!(resolve_surface_configuration(&caps, SurfaceConfigSpec::sdr(1280, 0)).is_err());
    }

    #[test]
    fn rejects_unsupported_color_space_for_format() {
        let caps = wgpu::SurfaceCapabilities {
            formats: vec![wgpu::TextureFormat::Rgba16Float],
            format_capabilities: vec![wgpu::SurfaceFormatCapabilities {
                format: wgpu::TextureFormat::Rgba16Float,
                color_spaces: wgpu::SurfaceColorSpaces::SRGB,
            }],
            present_modes: vec![wgpu::PresentMode::Fifo],
            alpha_modes: vec![wgpu::CompositeAlphaMode::Opaque],
            usages: wgpu::TextureUsages::RENDER_ATTACHMENT,
        };
        let hdr_spec = SurfaceConfigSpec {
            width: 1280,
            height: 720,
            color_mode: SurfaceColorMode::HdrLinear,
            vsync: true,
        };
        let err = resolve_surface_configuration(&caps, hdr_spec)
            .expect_err("must reject format lacking ExtendedSrgbLinear capability");
        assert!(err.to_string().contains("ExtendedSrgbLinear"));
    }
}
