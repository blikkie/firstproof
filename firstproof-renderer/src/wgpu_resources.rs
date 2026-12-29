use firstproof_engine::f32_to_f16;

pub(crate) const CURVE_LUT_WIDTH: u32 = 256;

pub(crate) fn create_bind_group_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    let uniform_entry = |binding, visibility| wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    };
    let tex_entry = |binding, view_dimension| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension,
            multisampled: false,
        },
        count: None,
    };
    let sampler_entry = |binding| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
        count: None,
    };

    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("firstproof-darkroom-bgl"),
        entries: &[
            uniform_entry(0, wgpu::ShaderStages::FRAGMENT),
            tex_entry(1, wgpu::TextureViewDimension::D2),
            sampler_entry(2),
            tex_entry(3, wgpu::TextureViewDimension::D3),
            sampler_entry(4),
            tex_entry(5, wgpu::TextureViewDimension::D1),
            tex_entry(6, wgpu::TextureViewDimension::D1),
            sampler_entry(7),
            tex_entry(8, wgpu::TextureViewDimension::D2),
            sampler_entry(9),
            uniform_entry(10, wgpu::ShaderStages::VERTEX),
            tex_entry(11, wgpu::TextureViewDimension::D3),
            sampler_entry(12),
        ],
    })
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn build_bind_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    uniforms_buf: &wgpu::Buffer,
    quad_buf: &wgpu::Buffer,
    sampler: &wgpu::Sampler,
    image_view: &wgpu::TextureView,
    lut3d_view: &wgpu::TextureView,
    master_curve_view: &wgpu::TextureView,
    rgb_curve_view: &wgpu::TextureView,
    gain_map_view: &wgpu::TextureView,
    proof_lut_view: &wgpu::TextureView,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("firstproof-darkroom-bg"),
        layout,
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: uniforms_buf.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(image_view) },
            wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(sampler) },
            wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(lut3d_view) },
            wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::Sampler(sampler) },
            wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::TextureView(master_curve_view) },
            wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::TextureView(rgb_curve_view) },
            wgpu::BindGroupEntry { binding: 7, resource: wgpu::BindingResource::Sampler(sampler) },
            wgpu::BindGroupEntry { binding: 8, resource: wgpu::BindingResource::TextureView(gain_map_view) },
            wgpu::BindGroupEntry { binding: 9, resource: wgpu::BindingResource::Sampler(sampler) },
            wgpu::BindGroupEntry { binding: 10, resource: quad_buf.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 11, resource: wgpu::BindingResource::TextureView(proof_lut_view) },
            wgpu::BindGroupEntry { binding: 12, resource: wgpu::BindingResource::Sampler(sampler) },
        ],
    })
}

pub(crate) fn create_2d_texture(
    device: &wgpu::Device,
    label: &str,
    width: u32,
    height: u32,
    format: wgpu::TextureFormat,
) -> (wgpu::Texture, wgpu::TextureView) {
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
    (tex, view)
}

pub(crate) fn create_3d_texture(
    device: &wgpu::Device,
    label: &str,
    size: u32,
) -> (wgpu::Texture, wgpu::TextureView) {
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d { width: size, height: size, depth_or_array_layers: size },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D3,
        format: wgpu::TextureFormat::Rgba16Float,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
    (tex, view)
}

pub(crate) fn create_1d_curve_texture(
    device: &wgpu::Device,
    label: &str,
) -> (wgpu::Texture, wgpu::TextureView) {
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d { width: CURVE_LUT_WIDTH, height: 1, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D1,
        format: wgpu::TextureFormat::Rgba16Float,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
    (tex, view)
}

pub(crate) fn write_2d_texture(
    queue: &wgpu::Queue,
    tex: &wgpu::Texture,
    width: u32,
    height: u32,
    bytes_per_pixel: u32,
    bytes: &[u8],
) {
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: tex,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        bytes,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(width * bytes_per_pixel),
            rows_per_image: Some(height),
        },
        wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
    );
}

pub(crate) fn write_3d_texture(queue: &wgpu::Queue, tex: &wgpu::Texture, size: u32, bytes: &[u8]) {
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: tex,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        bytes,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(size * 8),
            rows_per_image: Some(size),
        },
        wgpu::Extent3d { width: size, height: size, depth_or_array_layers: size },
    );
}

pub(crate) fn write_1d_curve_texture(queue: &wgpu::Queue, tex: &wgpu::Texture, bytes: &[u8]) {
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: tex,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        bytes,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(CURVE_LUT_WIDTH * 8),
            rows_per_image: Some(1),
        },
        wgpu::Extent3d { width: CURVE_LUT_WIDTH, height: 1, depth_or_array_layers: 1 },
    );
}

pub(crate) fn identity_3d_lut_f16_bytes() -> Vec<u8> {
    let mut bytes = Vec::with_capacity(8 * 4 * 2);
    for b in 0..2 {
        for g in 0..2 {
            for r in 0..2 {
                for v in [r as f32, g as f32, b as f32, 1.0f32] {
                    bytes.extend_from_slice(&f32_to_f16(v).to_le_bytes());
                }
            }
        }
    }
    bytes
}

pub(crate) fn identity_curve_256_f16_bytes() -> Vec<u8> {
    let mut bytes = Vec::with_capacity(CURVE_LUT_WIDTH as usize * 8);
    let one = f32_to_f16(1.0).to_le_bytes();
    for i in 0..CURVE_LUT_WIDTH {
        let h = f32_to_f16(i as f32 / 255.0).to_le_bytes();
        bytes.extend_from_slice(&h);
        bytes.extend_from_slice(&h);
        bytes.extend_from_slice(&h);
        bytes.extend_from_slice(&one);
    }
    bytes
}
