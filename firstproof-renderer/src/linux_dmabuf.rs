//! Linux Vulkan DMA-BUF (`DRM_FORMAT_MOD_LINEAR`) export ring for zero-copy GTK 4 presentation.
//!
//! Renders into an optimal-tiled `wgpu::Texture`, copies into a triple-buffered linear `VkImage`
//! backed by exported `DMA_BUF_EXT` memory, waits for GPU completion, and returns a duplicated
//! [`OwnedFd`] ready for `gdk4::DmabufTextureBuilder`.

use std::os::fd::{FromRawFd, OwnedFd};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use ash::vk;
use firstproof_engine::ShaderUniformsRaw;

use crate::{RenderGeometry, RendererError, SurfaceColorMode, WgpuDarkroomRenderer};

pub const DRM_FORMAT_ABGR8888: u32 = u32::from_le_bytes(*b"AB24");
pub const DRM_FORMAT_ABGR16161616F: u32 = u32::from_le_bytes(*b"AB4H");
pub const DRM_FORMAT_MOD_LINEAR: u64 = 0;

const MAX_SLOTS: usize = 3;

/// Exported single-plane DMA-BUF frame handed to GTK 4 (`DmabufTextureBuilder`).
pub struct DmabufFrame {
    pub fd: OwnedFd,
    pub width: u32,
    pub height: u32,
    pub fourcc: u32,
    pub modifier: u64,
    pub stride: u32,
    pub offset: u32,
    pub color_mode: SurfaceColorMode,
    /// Cleared inside `DmabufTextureBuilder::build_with_release_func` when the compositor finishes.
    pub release_flag: Arc<AtomicBool>,
}

struct DmabufSlot {
    wgpu_texture: Option<wgpu::Texture>,
    vk_image: vk::Image,
    vk_memory: vk::DeviceMemory,
    ash_device: ash::Device,
    exported_fd: OwnedFd,
    stride: u32,
    offset: u32,
    in_use: Arc<AtomicBool>,
}

impl Drop for DmabufSlot {
    fn drop(&mut self) {
        // Drop wgpu wrapper first so no HAL references outlive the raw Vulkan handles.
        drop(self.wgpu_texture.take());
        unsafe {
            self.ash_device.destroy_image(self.vk_image, None);
            self.ash_device.free_memory(self.vk_memory, None);
        }
    }
}

/// Triple-buffered linear DMA-BUF export ring paired with one optimal render target.
///
/// **Drop invariant**: always drop `LinuxDmabufSwapRing` before the owning [`WgpuDarkroomRenderer`].
pub struct LinuxDmabufSwapRing {
    width: u32,
    height: u32,
    color_mode: SurfaceColorMode,
    render_target: Option<wgpu::Texture>,
    render_view: Option<wgpu::TextureView>,
    slots: Vec<DmabufSlot>,
}

impl LinuxDmabufSwapRing {
    pub fn new() -> Self {
        Self {
            width: 0,
            height: 0,
            color_mode: SurfaceColorMode::SdrSrgb,
            render_target: None,
            render_view: None,
            slots: Vec::with_capacity(MAX_SLOTS),
        }
    }

    pub fn release_all(&mut self, device: &wgpu::Device) {
        if !self.slots.is_empty() || self.render_target.is_some() {
            let _ = device.poll(wgpu::PollType::wait_indefinitely());
        }
        self.slots.clear();
        self.render_view = None;
        self.render_target = None;
        self.width = 0;
        self.height = 0;
    }

    /// Renders `uniforms`/`geom` and copies into a free linear DMA-BUF slot, waiting for GPU completion.
    ///
    /// Returns `Ok(None)` transiently when all ring slots are currently retained by the compositor;
    /// callers should fall back to CPU readback for that frame without disabling DMA-BUF permanently.
    pub fn render_frame(
        &mut self,
        renderer: &mut WgpuDarkroomRenderer,
        width: u32,
        height: u32,
        color_mode: SurfaceColorMode,
        uniforms: &ShaderUniformsRaw,
        geom: &RenderGeometry,
    ) -> Result<Option<DmabufFrame>, RendererError> {
        let w = width.max(1);
        let h = height.max(1);
        let (wgpu_fmt, vk_fmt, fourcc) = formats_for(color_mode);

        if self.width != w || self.height != h || self.color_mode != color_mode {
            self.release_all(renderer.device());
            let target = renderer.device().create_texture(&wgpu::TextureDescriptor {
                label: Some("firstproof-dmabuf-render-target"),
                size: wgpu::Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu_fmt,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
                texture_binding_view_dimension: None,
            });
            let view = target.create_view(&wgpu::TextureViewDescriptor::default());
            self.render_target = Some(target);
            self.render_view = Some(view);
            self.width = w;
            self.height = h;
            self.color_mode = color_mode;
        }

        let slot_idx = match self
            .slots
            .iter()
            .position(|s| !s.in_use.load(Ordering::Acquire))
        {
            Some(idx) => idx,
            None if self.slots.len() < MAX_SLOTS => {
                let slot = create_dmabuf_slot(renderer.device(), w, h, wgpu_fmt, vk_fmt)?;
                self.slots.push(slot);
                self.slots.len() - 1
            }
            None => {
                return Ok(None);
            }
        };

        let render_target = self
            .render_target
            .as_ref()
            .expect("render_target initialized")
            .clone();
        let render_view = self
            .render_view
            .as_ref()
            .expect("render_view initialized")
            .clone();
        let slot_tex = self.slots[slot_idx]
            .wgpu_texture
            .as_ref()
            .expect("slot wgpu texture initialized")
            .clone();

        let mut encoder = renderer
            .device()
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("firstproof-dmabuf-encoder"),
            });
        renderer.encode_render_pass(&mut encoder, &render_view, wgpu_fmt, uniforms, geom);
        encoder.copy_texture_to_texture(
            render_target.as_image_copy(),
            slot_tex.as_image_copy(),
            wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
        );
        let sub_idx = renderer.queue().submit(Some(encoder.finish()));
        renderer
            .device()
            .poll(wgpu::PollType::Wait {
                submission_index: sub_idx,
                timeout: None,
            })
            .map_err(|e| RendererError::Surface(format!("Vulkan wait failed: {e}")))?;

        let slot = &self.slots[slot_idx];
        let dup_fd = slot
            .exported_fd
            .try_clone()
            .map_err(|e| RendererError::Surface(format!("DMA-BUF fd dup failed: {e}")))?;
        slot.in_use.store(true, Ordering::Release);

        Ok(Some(DmabufFrame {
            fd: dup_fd,
            width: w,
            height: h,
            fourcc,
            modifier: DRM_FORMAT_MOD_LINEAR,
            stride: slot.stride,
            offset: slot.offset,
            color_mode,
            release_flag: Arc::clone(&slot.in_use),
        }))
    }
}

impl Default for LinuxDmabufSwapRing {
    fn default() -> Self {
        Self::new()
    }
}

impl WgpuDarkroomRenderer {
    /// Returns `true` when the active Vulkan device supports linear `DMA_BUF_EXT` export.
    pub fn supports_linux_dmabuf(&self) -> bool {
        self.supports_dmabuf_format(vk::Format::R8G8B8A8_UNORM)
    }

    /// Returns `true` when linear `RGBA16F` (`AB4H`) DMA-BUF export is supported.
    pub fn supports_linux_hdr_dmabuf(&self) -> bool {
        self.supports_dmabuf_format(vk::Format::R16G16B16A16_SFLOAT)
    }

    fn supports_dmabuf_format(&self, vk_fmt: vk::Format) -> bool {
        // Software adapters (e.g. Mesa lavapipe) rely on `/dev/udmabuf`, which is frequently
        // unavailable in headless containers; use GdkMemoryTexture instead.
        if self.adapter_info().device_type == wgpu::DeviceType::Cpu {
            return false;
        }
        let Some(hal_dev) = (unsafe { self.device().as_hal::<wgpu::hal::api::Vulkan>() }) else {
            return false;
        };
        if hal_dev.shared_instance().instance_api_version() < vk::API_VERSION_1_1 {
            return false;
        }
        let exts = hal_dev.enabled_device_extensions();
        if !exts.contains(&ash::khr::external_memory_fd::NAME)
            || !exts.contains(&ash::ext::external_memory_dma_buf::NAME)
        {
            return false;
        }
        let instance = hal_dev.shared_instance().raw_instance();
        let phys_dev = hal_dev.raw_physical_device();
        let props =
            unsafe { instance.get_physical_device_format_properties(phys_dev, vk_fmt) };
        if !props
            .linear_tiling_features
            .contains(vk::FormatFeatureFlags::TRANSFER_DST)
        {
            return false;
        }

        let mut ext_info = vk::PhysicalDeviceExternalImageFormatInfo::default()
            .handle_type(vk::ExternalMemoryHandleTypeFlags::DMA_BUF_EXT);
        let format_info = vk::PhysicalDeviceImageFormatInfo2::default()
            .push_next(&mut ext_info)
            .format(vk_fmt)
            .ty(vk::ImageType::TYPE_2D)
            .tiling(vk::ImageTiling::LINEAR)
            .usage(vk::ImageUsageFlags::TRANSFER_DST);
        let mut ext_props = vk::ExternalImageFormatProperties::default();
        let mut image_format_props = vk::ImageFormatProperties2::default().push_next(&mut ext_props);

        let res = unsafe {
            instance.get_physical_device_image_format_properties2(
                phys_dev,
                &format_info,
                &mut image_format_props,
            )
        };
        res.is_ok()
            && ext_props
                .external_memory_properties
                .external_memory_features
                .contains(vk::ExternalMemoryFeatureFlags::EXPORTABLE)
    }
}

fn formats_for(mode: SurfaceColorMode) -> (wgpu::TextureFormat, vk::Format, u32) {
    match mode {
        SurfaceColorMode::SdrSrgb => (
            wgpu::TextureFormat::Rgba8Unorm,
            vk::Format::R8G8B8A8_UNORM,
            DRM_FORMAT_ABGR8888,
        ),
        SurfaceColorMode::HdrLinear => (
            wgpu::TextureFormat::Rgba16Float,
            vk::Format::R16G16B16A16_SFLOAT,
            DRM_FORMAT_ABGR16161616F,
        ),
    }
}

fn create_dmabuf_slot(
    device: &wgpu::Device,
    width: u32,
    height: u32,
    wgpu_fmt: wgpu::TextureFormat,
    vk_fmt: vk::Format,
) -> Result<DmabufSlot, RendererError> {
    let hal_dev = unsafe { device.as_hal::<wgpu::hal::api::Vulkan>() }
        .ok_or_else(|| RendererError::Surface("Active backend is not Vulkan".to_string()))?;

    let exts = hal_dev.enabled_device_extensions();
    if !exts.contains(&ash::khr::external_memory_fd::NAME)
        || !exts.contains(&ash::ext::external_memory_dma_buf::NAME)
    {
        return Err(RendererError::Surface(
            "Vulkan device missing VK_KHR_external_memory_fd or VK_EXT_external_memory_dma_buf"
                .to_string(),
        ));
    }

    let raw_instance = hal_dev.shared_instance().raw_instance().clone();
    let phys_dev = hal_dev.raw_physical_device();
    let ash_device = hal_dev.raw_device().clone();

    let mut ext_image_info = vk::ExternalMemoryImageCreateInfo::default()
        .handle_types(vk::ExternalMemoryHandleTypeFlags::DMA_BUF_EXT);
    let image_info = vk::ImageCreateInfo::default()
        .push_next(&mut ext_image_info)
        .image_type(vk::ImageType::TYPE_2D)
        .format(vk_fmt)
        .extent(vk::Extent3D {
            width,
            height,
            depth: 1,
        })
        .mip_levels(1)
        .array_layers(1)
        .samples(vk::SampleCountFlags::TYPE_1)
        .tiling(vk::ImageTiling::LINEAR)
        .usage(vk::ImageUsageFlags::TRANSFER_DST)
        .sharing_mode(vk::SharingMode::EXCLUSIVE)
        .initial_layout(vk::ImageLayout::UNDEFINED);

    let vk_image = unsafe { ash_device.create_image(&image_info, None) }
        .map_err(|e| RendererError::Surface(format!("vkCreateImage(linear DMA-BUF) failed: {e}")))?;

    let reqs = unsafe { ash_device.get_image_memory_requirements(vk_image) };
    let mem_props = unsafe { raw_instance.get_physical_device_memory_properties(phys_dev) };
    let Some(mem_type_idx) = pick_memory_type(&mem_props, reqs.memory_type_bits) else {
        unsafe { ash_device.destroy_image(vk_image, None) };
        return Err(RendererError::Surface(
            "No compatible Vulkan memory type for DMA-BUF image".to_string(),
        ));
    };

    let mut export_info = vk::ExportMemoryAllocateInfo::default()
        .handle_types(vk::ExternalMemoryHandleTypeFlags::DMA_BUF_EXT);
    let mut dedicated_info = vk::MemoryDedicatedAllocateInfo::default().image(vk_image);
    let alloc_info = vk::MemoryAllocateInfo::default()
        .push_next(&mut export_info)
        .push_next(&mut dedicated_info)
        .allocation_size(reqs.size)
        .memory_type_index(mem_type_idx);

    let vk_memory = match unsafe { ash_device.allocate_memory(&alloc_info, None) } {
        Ok(mem) => mem,
        Err(e) => {
            unsafe { ash_device.destroy_image(vk_image, None) };
            return Err(RendererError::Surface(format!(
                "vkAllocateMemory(DMA-BUF) failed: {e}"
            )));
        }
    };

    if let Err(e) = unsafe { ash_device.bind_image_memory(vk_image, vk_memory, 0) } {
        unsafe {
            ash_device.free_memory(vk_memory, None);
            ash_device.destroy_image(vk_image, None);
        }
        return Err(RendererError::Surface(format!(
            "vkBindImageMemory(DMA-BUF) failed: {e}"
        )));
    }

    let subresource = vk::ImageSubresource {
        aspect_mask: vk::ImageAspectFlags::COLOR,
        mip_level: 0,
        array_layer: 0,
    };
    let layout = unsafe { ash_device.get_image_subresource_layout(vk_image, subresource) };
    let (stride, offset) = match (u32::try_from(layout.row_pitch), u32::try_from(layout.offset)) {
        (Ok(s), Ok(o)) => (s, o),
        (Err(_), _) => {
            unsafe {
                ash_device.free_memory(vk_memory, None);
                ash_device.destroy_image(vk_image, None);
            }
            return Err(RendererError::Surface(format!(
                "DMA-BUF row_pitch overflows u32: {}",
                layout.row_pitch
            )));
        }
        (_, Err(_)) => {
            unsafe {
                ash_device.free_memory(vk_memory, None);
                ash_device.destroy_image(vk_image, None);
            }
            return Err(RendererError::Surface(format!(
                "DMA-BUF offset overflows u32: {}",
                layout.offset
            )));
        }
    };

    let ext_mem_fd = ash::khr::external_memory_fd::Device::new(&raw_instance, &ash_device);
    let fd_info = vk::MemoryGetFdInfoKHR::default()
        .memory(vk_memory)
        .handle_type(vk::ExternalMemoryHandleTypeFlags::DMA_BUF_EXT);
    let raw_fd = match unsafe { ext_mem_fd.get_memory_fd(&fd_info) } {
        Ok(fd) => fd,
        Err(e) => {
            unsafe {
                ash_device.free_memory(vk_memory, None);
                ash_device.destroy_image(vk_image, None);
            }
            return Err(RendererError::Surface(format!(
                "vkGetMemoryFdKHR(DMA-BUF) failed: {e}"
            )));
        }
    };
    let exported_fd = unsafe { OwnedFd::from_raw_fd(raw_fd) };

    let hal_desc = wgpu::hal::TextureDescriptor {
        label: Some("firstproof-dmabuf-slot"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu_fmt,
        usage: wgpu::TextureUses::COPY_DST,
        memory_flags: wgpu::hal::MemoryFlags::empty(),
        texture_binding_view_dimension: None,
        view_formats: vec![],
    };
    let hal_tex = unsafe {
        hal_dev.texture_from_raw(
            vk_image,
            &hal_desc,
            Some(Box::new(|| {})),
            wgpu::hal::vulkan::TextureMemory::External,
        )
    };
    let wgpu_desc = wgpu::TextureDescriptor {
        label: Some("firstproof-dmabuf-slot"),
        size: hal_desc.size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu_fmt,
        usage: wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    };
    let wgpu_texture = unsafe {
        device.create_texture_from_hal::<wgpu::hal::api::Vulkan>(
            hal_tex,
            &wgpu_desc,
            wgpu::TextureUses::empty(),
            false,
        )
    };

    Ok(DmabufSlot {
        wgpu_texture: Some(wgpu_texture),
        vk_image,
        vk_memory,
        ash_device,
        exported_fd,
        stride,
        offset,
        in_use: Arc::new(AtomicBool::new(false)),
    })
}

fn pick_memory_type(props: &vk::PhysicalDeviceMemoryProperties, type_bits: u32) -> Option<u32> {
    let mut fallback = None;
    for i in 0..props.memory_type_count {
        if (type_bits & (1 << i)) == 0 {
            continue;
        }
        let flags = props.memory_types[i as usize].property_flags;
        if flags.contains(vk::MemoryPropertyFlags::DEVICE_LOCAL) {
            return Some(i);
        }
        if fallback.is_none() {
            fallback = Some(i);
        }
    }
    fallback
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ViewportRenderer, WgpuRendererOptions};
    use firstproof_engine::{EditSettings, UniformPackContext};

    #[test]
    fn drm_fourcc_and_linear_modifier_constants() {
        assert_eq!(DRM_FORMAT_ABGR8888, 0x3432_4241); // "AB24"
        assert_eq!(DRM_FORMAT_ABGR16161616F, 0x4834_4241); // "AB4H"
        assert_eq!(DRM_FORMAT_MOD_LINEAR, 0);
    }

    #[test]
    fn cpu_fallback_adapter_reports_dmabuf_unsupported() {
        let renderer = WgpuDarkroomRenderer::new(WgpuRendererOptions {
            prefer_fallback_adapter: true,
        })
        .expect("fallback Vulkan renderer initializes");
        if renderer.adapter_info().device_type != wgpu::DeviceType::Cpu {
            eprintln!(
                "Skipping CPU DMA-BUF exclusion check: fallback adapter '{}' has type {:?}",
                renderer.adapter_info().name,
                renderer.adapter_info().device_type
            );
            return;
        }
        assert!(!renderer.supports_linux_dmabuf());
        assert!(!renderer.supports_linux_hdr_dmabuf());
        assert!(!renderer.capabilities().supports_dmabuf);
    }

    #[test]
    fn vulkan_dmabuf_export_smoke_when_supported() {
        let mut renderer = WgpuDarkroomRenderer::new(WgpuRendererOptions::default())
            .expect("Vulkan renderer initializes");
        if !renderer.supports_linux_dmabuf() {
            eprintln!(
                "Skipping DMA-BUF export smoke test: adapter '{}' lacks DMA-BUF linear support",
                renderer.adapter_info().name
            );
            return;
        }

        let edits = EditSettings::default();
        let ctx = UniformPackContext::with_edits(&edits, 1.0);
        let uniforms = ShaderUniformsRaw::pack(&ctx);
        let mut ring = LinuxDmabufSwapRing::new();
        let frame = ring
            .render_frame(
                &mut renderer,
                32,
                24,
                SurfaceColorMode::SdrSrgb,
                &uniforms,
                &RenderGeometry::default(),
            )
            .expect("linear DMA-BUF frame exports cleanly")
            .expect("fresh swap ring has a free slot");
        assert_eq!(frame.width, 32);
        assert_eq!(frame.height, 24);
        assert_eq!(frame.fourcc, DRM_FORMAT_ABGR8888);
        assert_eq!(frame.modifier, DRM_FORMAT_MOD_LINEAR);
        assert!(frame.stride >= 32 * 4);
        frame.release_flag.store(false, Ordering::Release);
        drop(frame);
        ring.release_all(renderer.device());
    }
}
