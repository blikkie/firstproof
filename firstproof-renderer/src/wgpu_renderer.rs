use std::collections::HashMap;

use firstproof_engine::shader::{canonical_wgsl, SHADER_UNIFORMS_BYTE_SIZE};
use firstproof_engine::{
    evaluate_all_curves_lut, f32_to_f16, EditSettings, ShaderUniformsRaw,
};

use crate::geometry::build_vertex_quad;
use crate::wgpu_resources::{
    build_bind_group, create_1d_curve_texture, create_2d_texture, create_3d_texture,
    create_bind_group_layout, identity_3d_lut_f16_bytes, identity_curve_256_f16_bytes,
    write_1d_curve_texture, write_2d_texture, write_3d_texture, CURVE_LUT_WIDTH,
};
use crate::{
    RenderGeometry, RendererCapabilities, RendererError, SurfaceColorMode, ViewportRenderer,
};

/// Configuration options for creating a [`WgpuDarkroomRenderer`].
#[derive(Clone, Copy, Debug, Default)]
pub struct WgpuRendererOptions {
    /// When `true`, requests a software/fallback adapter (e.g. Mesa `llvmpipe`/`lavapipe`).
    pub prefer_fallback_adapter: bool,
}

/// Phase 2 darkroom renderer consuming canonical WGSL directly on `wgpu`.
///
/// Targets Vulkan (Linux), Direct3D 12 (Windows), and Metal (macOS) with zero UI-toolkit
/// dependencies. Pipelines are cached per target [`wgpu::TextureFormat`].
pub struct WgpuDarkroomRenderer {
    adapter: wgpu::Adapter,
    device: wgpu::Device,
    queue: wgpu::Queue,
    adapter_info: wgpu::AdapterInfo,
    capabilities: RendererCapabilities,
    shader_module: wgpu::ShaderModule,
    bind_group_layout: wgpu::BindGroupLayout,
    pipeline_layout: wgpu::PipelineLayout,
    pipelines: HashMap<wgpu::TextureFormat, wgpu::RenderPipeline>,
    uniforms_buf: wgpu::Buffer,
    quad_buf: wgpu::Buffer,
    linear_sampler: wgpu::Sampler,
    image_tex: wgpu::Texture,
    image_view: wgpu::TextureView,
    image_size: (u32, u32),
    image_format: wgpu::TextureFormat,
    lut3d_tex: wgpu::Texture,
    lut3d_view: wgpu::TextureView,
    lut3d_size: u32,
    master_curve_tex: wgpu::Texture,
    master_curve_view: wgpu::TextureView,
    rgb_curve_tex: wgpu::Texture,
    rgb_curve_view: wgpu::TextureView,
    gain_map_tex: wgpu::Texture,
    gain_map_view: wgpu::TextureView,
    gain_map_size: (u32, u32),
    proof_lut_tex: wgpu::Texture,
    proof_lut_view: wgpu::TextureView,
    proof_lut_size: u32,
    has_display_icc_lut: bool,
    bind_group: wgpu::BindGroup,
    bind_group_dirty: bool,
}

impl WgpuDarkroomRenderer {
    /// Initializes a headless `wgpu` device and canonical darkroom pipeline.
    pub fn new(options: WgpuRendererOptions) -> Result<Self, RendererError> {
        let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
        desc.backends = preferred_backends();
        let instance = wgpu::Instance::new(desc);
        Self::from_instance(&instance, None, options)
    }

    /// Initializes a `wgpu` device compatible with `surface` and the canonical darkroom pipeline.
    pub fn new_for_surface(
        instance: &wgpu::Instance,
        surface: &wgpu::Surface<'_>,
        options: WgpuRendererOptions,
    ) -> Result<Self, RendererError> {
        Self::from_instance(instance, Some(surface), options)
    }

    fn from_instance(
        instance: &wgpu::Instance,
        compatible_surface: Option<&wgpu::Surface<'_>>,
        options: WgpuRendererOptions,
    ) -> Result<Self, RendererError> {
        let adapter =
            request_best_adapter(instance, compatible_surface, options.prefer_fallback_adapter)?;
        let adapter_info = adapter.get_info();
        let limits = adapter.limits();

        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("firstproof-darkroom-device"),
            required_features: wgpu::Features::empty(),
            required_limits: wgpu::Limits::downlevel_defaults()
                .using_resolution(limits.clone())
                .using_alignment(limits.clone()),
            memory_hints: wgpu::MemoryHints::Performance,
            ..Default::default()
        }))
        .map_err(|e| RendererError::DeviceInit(e.to_string()))?;

        let supports_hdr_surface = matches!(
            adapter_info.backend,
            wgpu::Backend::Vulkan | wgpu::Backend::Dx12 | wgpu::Backend::Metal
        );
        let capabilities = RendererCapabilities {
            backend_name: format!("{:?}", adapter_info.backend),
            adapter_name: adapter_info.name.clone(),
            supports_dmabuf: false,
            supports_hdr_surface,
            max_texture_dim: limits.max_texture_dimension_2d,
        };

        let shader_module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("firstproof-darkroom-wgsl"),
            source: wgpu::ShaderSource::Wgsl(canonical_wgsl().into()),
        });

        let bind_group_layout = create_bind_group_layout(&device);
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("firstproof-darkroom-pipeline-layout"),
            bind_group_layouts: &[Some(&bind_group_layout)],
            immediate_size: 0,
        });

        let uniforms_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("firstproof-darkroom-uniforms"),
            size: SHADER_UNIFORMS_BYTE_SIZE as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let quad_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("firstproof-darkroom-quad"),
            size: std::mem::size_of::<crate::VertexQuadRaw>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let linear_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("firstproof-linear-clamp-sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..Default::default()
        });

        let (image_tex, image_view) =
            create_2d_texture(&device, "firstproof-image", 1, 1, wgpu::TextureFormat::Rgba8Unorm);
        write_2d_texture(&queue, &image_tex, 1, 1, 4, &[0, 0, 0, 255]);

        let (gain_map_tex, gain_map_view) =
            create_2d_texture(&device, "firstproof-gain-map", 1, 1, wgpu::TextureFormat::Rgba8Unorm);
        write_2d_texture(&queue, &gain_map_tex, 1, 1, 4, &[0, 0, 0, 255]);

        let identity_lut = identity_3d_lut_f16_bytes();
        let (lut3d_tex, lut3d_view) = create_3d_texture(&device, "firstproof-lut3d", 2);
        write_3d_texture(&queue, &lut3d_tex, 2, &identity_lut);

        let (proof_lut_tex, proof_lut_view) = create_3d_texture(&device, "firstproof-proof-lut", 2);
        write_3d_texture(&queue, &proof_lut_tex, 2, &identity_lut);

        let identity_curve = identity_curve_256_f16_bytes();
        let (master_curve_tex, master_curve_view) =
            create_1d_curve_texture(&device, "firstproof-curve-master");
        write_1d_curve_texture(&queue, &master_curve_tex, &identity_curve);

        let (rgb_curve_tex, rgb_curve_view) =
            create_1d_curve_texture(&device, "firstproof-curve-rgb");
        write_1d_curve_texture(&queue, &rgb_curve_tex, &identity_curve);

        let bind_group = build_bind_group(
            &device,
            &bind_group_layout,
            &uniforms_buf,
            &quad_buf,
            &linear_sampler,
            &image_view,
            &lut3d_view,
            &master_curve_view,
            &rgb_curve_view,
            &gain_map_view,
            &proof_lut_view,
        );

        let mut renderer = Self {
            adapter,
            device,
            queue,
            adapter_info,
            capabilities,
            shader_module,
            bind_group_layout,
            pipeline_layout,
            pipelines: HashMap::new(),
            uniforms_buf,
            quad_buf,
            linear_sampler,
            image_tex,
            image_view,
            image_size: (1, 1),
            image_format: wgpu::TextureFormat::Rgba8Unorm,
            lut3d_tex,
            lut3d_view,
            lut3d_size: 2,
            master_curve_tex,
            master_curve_view,
            rgb_curve_tex,
            rgb_curve_view,
            gain_map_tex,
            gain_map_view,
            gain_map_size: (1, 1),
            proof_lut_tex,
            proof_lut_view,
            proof_lut_size: 2,
            has_display_icc_lut: false,
            bind_group,
            bind_group_dirty: false,
        };

        #[cfg(target_os = "linux")]
        {
            renderer.capabilities.supports_dmabuf = renderer.supports_linux_dmabuf();
        }

        // Pre-compile the default SDR pipeline so first frame has zero shader-compile stall.
        let _ = renderer.ensure_pipeline(default_sdr_format());
        Ok(renderer)
    }

    pub fn adapter(&self) -> &wgpu::Adapter {
        &self.adapter
    }

    pub fn device(&self) -> &wgpu::Device {
        &self.device
    }

    pub fn queue(&self) -> &wgpu::Queue {
        &self.queue
    }

    pub fn adapter_info(&self) -> &wgpu::AdapterInfo {
        &self.adapter_info
    }

    /// Preferred texture format for the requested output color mode.
    pub fn target_format_for(color_mode: SurfaceColorMode) -> wgpu::TextureFormat {
        match color_mode {
            SurfaceColorMode::SdrSrgb => default_sdr_format(),
            SurfaceColorMode::HdrLinear => wgpu::TextureFormat::Rgba16Float,
        }
    }

    /// Encodes and submits one darkroom render pass into `target_view`.
    ///
    /// `target_format` must be linear (e.g. `Rgba8Unorm`, `Bgra8Unorm`, or `Rgba16Float`), never
    /// `*-Srgb`, because `darkroom.wgsl` performs terminal sRGB encoding itself when SDR is active.
    pub fn render_to_view(
        &mut self,
        target_view: &wgpu::TextureView,
        target_format: wgpu::TextureFormat,
        uniforms: &ShaderUniformsRaw,
        geom: &RenderGeometry,
    ) {
        let mut encoder = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("firstproof-darkroom-encoder"),
        });
        self.encode_render_pass(&mut encoder, target_view, target_format, uniforms, geom);
        self.queue.submit(Some(encoder.finish()));
    }

    pub(crate) fn encode_render_pass(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        target_view: &wgpu::TextureView,
        target_format: wgpu::TextureFormat,
        uniforms: &ShaderUniformsRaw,
        geom: &RenderGeometry,
    ) {
        debug_assert!(
            matches!(
                target_format,
                wgpu::TextureFormat::Rgba8Unorm
                    | wgpu::TextureFormat::Bgra8Unorm
                    | wgpu::TextureFormat::Rgba16Float
            ),
            "target_format must be linear (Rgba8Unorm, Bgra8Unorm, or Rgba16Float), got {target_format:?}"
        );
        self.ensure_pipeline(target_format);
        self.refresh_bind_group_if_dirty();

        let uniform_bytes = uniforms.to_bytes();
        self.queue.write_buffer(&self.uniforms_buf, 0, &uniform_bytes);

        let quad = build_vertex_quad(geom, uniforms.is_intermediate != 0);
        self.queue
            .write_buffer(&self.quad_buf, 0, bytemuck::bytes_of(&quad));

        let pipeline = self
            .pipelines
            .get(&target_format)
            .expect("pipeline cached for target_format");

        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("firstproof-darkroom-pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target_view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color {
                        r: 0.094,
                        g: 0.094,
                        b: 0.094,
                        a: 1.0,
                    }),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &self.bind_group, &[]);
        pass.draw(0..4, 0..1);
    }

    fn ensure_pipeline(&mut self, format: wgpu::TextureFormat) -> &wgpu::RenderPipeline {
        if !self.pipelines.contains_key(&format) {
            let pipeline = self
                .device
                .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some("firstproof-darkroom-pipeline"),
                    layout: Some(&self.pipeline_layout),
                    vertex: wgpu::VertexState {
                        module: &self.shader_module,
                        entry_point: Some("vertexShader"),
                        buffers: &[],
                        compilation_options: Default::default(),
                    },
                    fragment: Some(wgpu::FragmentState {
                        module: &self.shader_module,
                        entry_point: Some("fragmentShader"),
                        targets: &[Some(wgpu::ColorTargetState {
                            format,
                            blend: None,
                            write_mask: wgpu::ColorWrites::ALL,
                        })],
                        compilation_options: Default::default(),
                    }),
                    primitive: wgpu::PrimitiveState {
                        topology: wgpu::PrimitiveTopology::TriangleStrip,
                        strip_index_format: None,
                        front_face: wgpu::FrontFace::Ccw,
                        cull_mode: None,
                        ..Default::default()
                    },
                    depth_stencil: None,
                    multisample: wgpu::MultisampleState::default(),
                    multiview_mask: None,
                    cache: None,
                });
            self.pipelines.insert(format, pipeline);
        }
        self.pipelines.get(&format).expect("pipeline inserted")
    }

    fn refresh_bind_group_if_dirty(&mut self) {
        if !self.bind_group_dirty {
            return;
        }
        self.bind_group = build_bind_group(
            &self.device,
            &self.bind_group_layout,
            &self.uniforms_buf,
            &self.quad_buf,
            &self.linear_sampler,
            &self.image_view,
            &self.lut3d_view,
            &self.master_curve_view,
            &self.rgb_curve_view,
            &self.gain_map_view,
            &self.proof_lut_view,
        );
        self.bind_group_dirty = false;
    }

    fn ensure_image_texture(&mut self, width: u32, height: u32, format: wgpu::TextureFormat) {
        if self.image_size == (width, height) && self.image_format == format {
            return;
        }
        let (tex, view) = create_2d_texture(&self.device, "firstproof-image", width, height, format);
        self.image_tex = tex;
        self.image_view = view;
        self.image_size = (width, height);
        self.image_format = format;
        self.bind_group_dirty = true;
    }

    fn ensure_lut3d_texture(&mut self, size: u32) {
        if self.lut3d_size == size {
            return;
        }
        let (tex, view) = create_3d_texture(&self.device, "firstproof-lut3d", size);
        self.lut3d_tex = tex;
        self.lut3d_view = view;
        self.lut3d_size = size;
        self.bind_group_dirty = true;
    }

    fn ensure_proof_lut_texture(&mut self, size: u32) {
        if self.proof_lut_size == size {
            return;
        }
        let (tex, view) = create_3d_texture(&self.device, "firstproof-proof-lut", size);
        self.proof_lut_tex = tex;
        self.proof_lut_view = view;
        self.proof_lut_size = size;
        self.bind_group_dirty = true;
    }
}

impl ViewportRenderer for WgpuDarkroomRenderer {
    fn capabilities(&self) -> &RendererCapabilities {
        &self.capabilities
    }

    fn has_display_icc_lut(&self) -> bool {
        self.has_display_icc_lut
    }

    fn upload_raw_f16(
        &mut self,
        width: u32,
        height: u32,
        rgba16f: &[u16],
    ) -> Result<(), RendererError> {
        let expected = (width as usize)
            .checked_mul(height as usize)
            .and_then(|p| p.checked_mul(4))
            .ok_or_else(|| RendererError::InvalidResource("RAW dimensions overflow".into()))?;
        if width == 0 || height == 0 || rgba16f.len() != expected {
            return Err(RendererError::InvalidResource(format!(
                "RAW RGBA16F buffer length {} does not match {width}x{height}x4",
                rgba16f.len()
            )));
        }
        self.ensure_image_texture(width, height, wgpu::TextureFormat::Rgba16Float);
        write_2d_texture(
            &self.queue,
            &self.image_tex,
            width,
            height,
            8,
            bytemuck::cast_slice(rgba16f),
        );
        Ok(())
    }

    fn upload_rgba8(
        &mut self,
        width: u32,
        height: u32,
        rgba8: &[u8],
    ) -> Result<(), RendererError> {
        let expected = (width as usize)
            .checked_mul(height as usize)
            .and_then(|p| p.checked_mul(4))
            .ok_or_else(|| RendererError::InvalidResource("Image dimensions overflow".into()))?;
        if width == 0 || height == 0 || rgba8.len() != expected {
            return Err(RendererError::InvalidResource(format!(
                "RGBA8 buffer length {} does not match {width}x{height}x4",
                rgba8.len()
            )));
        }
        self.ensure_image_texture(width, height, wgpu::TextureFormat::Rgba8Unorm);
        write_2d_texture(&self.queue, &self.image_tex, width, height, 4, rgba8);
        Ok(())
    }

    fn upload_tone_curves(&mut self, edits: &EditSettings) -> Result<(), RendererError> {
        let lut = evaluate_all_curves_lut(&edits.curves);
        let push_f16 = |dst: &mut Vec<u8>, v: f32| {
            dst.extend_from_slice(&f32_to_f16(v.clamp(0.0, 1.0)).to_le_bytes());
        };
        let mut master_f16 = Vec::with_capacity(CURVE_LUT_WIDTH as usize * 8);
        let mut rgb_f16 = Vec::with_capacity(CURVE_LUT_WIDTH as usize * 8);
        let one_f16 = f32_to_f16(1.0).to_le_bytes();
        for i in 0..CURVE_LUT_WIDTH as usize {
            let fallback = i as f32 / 255.0;
            let m = *lut.master.get(i).unwrap_or(&fallback);
            let r = *lut.red.get(i).unwrap_or(&fallback);
            let g = *lut.green.get(i).unwrap_or(&fallback);
            let b = *lut.blue.get(i).unwrap_or(&fallback);
            for c in [m, m, m] {
                push_f16(&mut master_f16, c);
            }
            master_f16.extend_from_slice(&one_f16);
            for c in [r, g, b] {
                push_f16(&mut rgb_f16, c);
            }
            rgb_f16.extend_from_slice(&one_f16);
        }
        write_1d_curve_texture(&self.queue, &self.master_curve_tex, &master_f16);
        write_1d_curve_texture(&self.queue, &self.rgb_curve_tex, &rgb_f16);
        Ok(())
    }

    fn upload_lut3d(&mut self, size: u32, data: &[[f32; 3]]) -> Result<(), RendererError> {
        let expected = (size as usize).checked_pow(3).ok_or_else(|| {
            RendererError::InvalidResource("3D LUT dimensions overflow".into())
        })?;
        if size < 2 || data.len() != expected {
            return Err(RendererError::InvalidResource(format!(
                "3D LUT data length {} does not match {size}^3",
                data.len()
            )));
        }
        let mut f16_bytes = Vec::with_capacity(expected * 8);
        let one_f16 = f32_to_f16(1.0).to_le_bytes();
        for &[r, g, b] in data {
            f16_bytes.extend_from_slice(&f32_to_f16(r).to_le_bytes());
            f16_bytes.extend_from_slice(&f32_to_f16(g).to_le_bytes());
            f16_bytes.extend_from_slice(&f32_to_f16(b).to_le_bytes());
            f16_bytes.extend_from_slice(&one_f16);
        }
        self.ensure_lut3d_texture(size);
        write_3d_texture(&self.queue, &self.lut3d_tex, size, &f16_bytes);
        Ok(())
    }

    fn clear_lut3d(&mut self) -> Result<(), RendererError> {
        self.ensure_lut3d_texture(2);
        write_3d_texture(&self.queue, &self.lut3d_tex, 2, &identity_3d_lut_f16_bytes());
        Ok(())
    }

    fn upload_display_icc_lut(
        &mut self,
        size: u32,
        rgba32f_bytes: &[u8],
    ) -> Result<(), RendererError> {
        let expected_floats = (size as usize)
            .checked_pow(3)
            .and_then(|v| v.checked_mul(4))
            .ok_or_else(|| RendererError::InvalidResource("Proof LUT dimensions overflow".into()))?;
        if size < 2 || rgba32f_bytes.len() != expected_floats * 4 {
            return Err(RendererError::InvalidResource(format!(
                "Proof LUT byte length {} does not match {size}^3 * 16",
                rgba32f_bytes.len()
            )));
        }
        let mut f16_bytes = Vec::with_capacity(expected_floats * 2);
        for &chunk in rgba32f_bytes.as_chunks::<4>().0 {
            let val = f32::from_le_bytes(chunk);
            f16_bytes.extend_from_slice(&f32_to_f16(val).to_le_bytes());
        }
        self.ensure_proof_lut_texture(size);
        write_3d_texture(&self.queue, &self.proof_lut_tex, size, &f16_bytes);
        self.has_display_icc_lut = true;
        Ok(())
    }

    fn clear_display_icc_lut(&mut self) -> Result<(), RendererError> {
        self.ensure_proof_lut_texture(2);
        write_3d_texture(&self.queue, &self.proof_lut_tex, 2, &identity_3d_lut_f16_bytes());
        self.has_display_icc_lut = false;
        Ok(())
    }

    fn upload_gain_map(
        &mut self,
        width: u32,
        height: u32,
        rgba8: &[u8],
    ) -> Result<(), RendererError> {
        let expected = (width as usize)
            .checked_mul(height as usize)
            .and_then(|p| p.checked_mul(4))
            .ok_or_else(|| RendererError::InvalidResource("Gain map dimensions overflow".into()))?;
        if width == 0 || height == 0 || rgba8.len() != expected {
            return Err(RendererError::InvalidResource(format!(
                "Gain map RGBA8 buffer length {} does not match {width}x{height}x4",
                rgba8.len()
            )));
        }
        if self.gain_map_size != (width, height) {
            let (tex, view) = create_2d_texture(
                &self.device,
                "firstproof-gain-map",
                width,
                height,
                wgpu::TextureFormat::Rgba8Unorm,
            );
            self.gain_map_tex = tex;
            self.gain_map_view = view;
            self.gain_map_size = (width, height);
            self.bind_group_dirty = true;
        }
        write_2d_texture(&self.queue, &self.gain_map_tex, width, height, 4, rgba8);
        Ok(())
    }

    fn clear_gain_map(&mut self) -> Result<(), RendererError> {
        self.upload_gain_map(1, 1, &[0, 0, 0, 255])
    }
}

fn default_sdr_format() -> wgpu::TextureFormat {
    wgpu::TextureFormat::Rgba8Unorm
}

fn preferred_backends() -> wgpu::Backends {
    if cfg!(target_os = "linux") {
        wgpu::Backends::VULKAN
    } else if cfg!(target_os = "windows") {
        wgpu::Backends::DX12
    } else if cfg!(target_os = "macos") {
        wgpu::Backends::METAL
    } else {
        wgpu::Backends::PRIMARY
    }
}

fn request_best_adapter(
    instance: &wgpu::Instance,
    compatible_surface: Option<&wgpu::Surface<'_>>,
    prefer_fallback_adapter: bool,
) -> Result<wgpu::Adapter, RendererError> {
    if prefer_fallback_adapter {
        return pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::None,
            force_fallback_adapter: true,
            compatible_surface,
            apply_limit_buckets: false,
        }))
        .map_err(|e| RendererError::NoAdapter(format!("fallback adapter unavailable: {e}")));
    }

    match pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        force_fallback_adapter: false,
        compatible_surface,
        apply_limit_buckets: false,
    })) {
        Ok(adapter) => Ok(adapter),
        Err(hw_err) => pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::None,
            force_fallback_adapter: true,
            compatible_surface,
            apply_limit_buckets: false,
        }))
        .map_err(|sw_err| {
            RendererError::NoAdapter(format!("hardware: {hw_err}; fallback: {sw_err}"))
        }),
    }
}
