use std::sync::mpsc;

use firstproof_engine::ShaderUniformsRaw;

use crate::{RenderGeometry, RendererError, WgpuDarkroomRenderer};

/// Reusable offscreen render target + 256-byte-aligned staging buffer for CPU readback.
pub struct OffscreenTarget {
    width: u32,
    height: u32,
    format: wgpu::TextureFormat,
    bytes_per_pixel: u32,
    padded_bytes_per_row: u32,
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    staging: wgpu::Buffer,
}

impl OffscreenTarget {
    pub fn new(
        device: &wgpu::Device,
        width: u32,
        height: u32,
        format: wgpu::TextureFormat,
    ) -> Result<Self, RendererError> {
        let w = width.max(1);
        let h = height.max(1);
        let bytes_per_pixel = match format {
            wgpu::TextureFormat::Rgba8Unorm | wgpu::TextureFormat::Bgra8Unorm => 4,
            wgpu::TextureFormat::Rgba16Float => 8,
            other => {
                return Err(RendererError::InvalidResource(format!(
                    "Unsupported offscreen readback format: {other:?}"
                )));
            }
        };
        let unpadded = w * bytes_per_pixel;
        let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let padded_bytes_per_row = unpadded.div_ceil(align) * align;

        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("firstproof-offscreen-target"),
            size: wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let staging = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("firstproof-offscreen-staging"),
            size: (padded_bytes_per_row as u64) * (h as u64),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });

        Ok(Self {
            width: w,
            height: h,
            format,
            bytes_per_pixel,
            padded_bytes_per_row,
            texture,
            view,
            staging,
        })
    }

    pub fn view(&self) -> &wgpu::TextureView {
        &self.view
    }

    pub fn format(&self) -> wgpu::TextureFormat {
        self.format
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    pub fn matches(&self, width: u32, height: u32, format: wgpu::TextureFormat) -> bool {
        self.width == width.max(1) && self.height == height.max(1) && self.format == format
    }

    pub fn encode_copy_to_staging(&self, encoder: &mut wgpu::CommandEncoder) {
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &self.texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &self.staging,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(self.padded_bytes_per_row),
                    rows_per_image: Some(self.height),
                },
            },
            wgpu::Extent3d {
                width: self.width,
                height: self.height,
                depth_or_array_layers: 1,
            },
        );
    }

    pub fn read_packed_bytes(&self, device: &wgpu::Device) -> Result<Vec<u8>, RendererError> {
        let slice = self.staging.slice(..);
        let (tx, rx) = mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |res| {
            let _ = tx.send(res);
        });
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|e| RendererError::Readback(e.to_string()))?;
        rx.recv()
            .map_err(|e| RendererError::Readback(e.to_string()))?
            .map_err(|e| RendererError::Readback(e.to_string()))?;

        let mapped = slice
            .get_mapped_range()
            .map_err(|e| RendererError::Readback(e.to_string()))?;
        let row_bytes = (self.width * self.bytes_per_pixel) as usize;
        let stride = self.padded_bytes_per_row as usize;
        let mut out = vec![0u8; row_bytes * self.height as usize];
        for y in 0..self.height as usize {
            let src = y * stride;
            let dst = y * row_bytes;
            out[dst..dst + row_bytes].copy_from_slice(&mapped[src..src + row_bytes]);
        }
        drop(mapped);
        self.staging.unmap();
        Ok(out)
    }
}

impl WgpuDarkroomRenderer {
    /// Renders one top-down SDR `RGBA8` frame into an offscreen target and reads it back to CPU.
    pub fn render_offscreen_rgba8(
        &mut self,
        width: u32,
        height: u32,
        uniforms: &ShaderUniformsRaw,
        geom: &RenderGeometry,
    ) -> Result<Vec<u8>, RendererError> {
        let target = OffscreenTarget::new(
            self.device(),
            width,
            height,
            wgpu::TextureFormat::Rgba8Unorm,
        )?;
        self.render_into_offscreen(&target, uniforms, geom)
    }

    /// Renders one top-down HDR linear `RGBA16F` frame into an offscreen target and reads back IEEE halfs.
    pub fn render_offscreen_rgba16f(
        &mut self,
        width: u32,
        height: u32,
        uniforms: &ShaderUniformsRaw,
        geom: &RenderGeometry,
    ) -> Result<Vec<u16>, RendererError> {
        let target = OffscreenTarget::new(
            self.device(),
            width,
            height,
            wgpu::TextureFormat::Rgba16Float,
        )?;
        let bytes = self.render_into_offscreen(&target, uniforms, geom)?;
        let halfs = bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&chunk| u16::from_le_bytes(chunk))
            .collect();
        Ok(halfs)
    }

    /// Renders using a caller-owned reusable [`OffscreenTarget`] to avoid per-frame reallocations.
    pub fn render_into_offscreen(
        &mut self,
        target: &OffscreenTarget,
        uniforms: &ShaderUniformsRaw,
        geom: &RenderGeometry,
    ) -> Result<Vec<u8>, RendererError> {
        let mut encoder = self.device().create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("firstproof-offscreen-encoder"),
        });
        self.encode_render_pass(&mut encoder, target.view(), target.format(), uniforms, geom);
        target.encode_copy_to_staging(&mut encoder);
        self.queue().submit(Some(encoder.finish()));
        target.read_packed_bytes(self.device())
    }
}
