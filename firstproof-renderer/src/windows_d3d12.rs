//! Windows Direct3D 12 / WinUI 3 `SwapChainPanel` groundwork.
//!
//! The spec types and color-space policy compile on all platforms so unit tests verify SDR
//! defaulting and Windows Advanced Color activation continuously without requiring a Windows host.

use crate::surface::SurfaceConfigSpec;
use crate::SurfaceColorMode;

/// `DXGI_COLOR_SPACE_TYPE::DXGI_COLOR_SPACE_RGB_FULL_G22_NONE_P709` (8-bit SDR sRGB).
pub const DXGI_COLOR_SPACE_RGB_FULL_G22_NONE_P709: u32 = 0;

/// `DXGI_COLOR_SPACE_TYPE::DXGI_COLOR_SPACE_RGB_FULL_G10_NONE_P709` (linear scRGB HDR float).
///
/// Note: `darkroom.wgsl` currently emits Linear Display P3 primaries when `edrEnabled != 0`.
/// When wiring a live WinUI 3 HDR swapchain, convert Linear Display P3 -> linear Rec.709 (scRGB)
/// prior to presenting to a `G10_NONE_P709` surface.
pub const DXGI_COLOR_SPACE_RGB_FULL_G10_NONE_P709: u32 = 1;

/// Minimum display headroom ratio required before honoring an HDR opt-in request.
const MIN_HDR_HEADROOM: f32 = 1.001;

/// Paired `wgpu` surface spec and DXGI color space tag for Windows swapchain configuration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WindowsSwapChainSpec {
    pub surface: SurfaceConfigSpec,
    pub dxgi_color_space: u32,
}

/// Computes the Windows DX12 swapchain specification for the active display.
///
/// Always defaults to SDR (`G22_NONE_P709`) unless the user explicitly enables HDR *and* the
/// display reports meaningful Advanced Color headroom above `1.0`.
pub fn build_windows_swapchain_spec(
    width: u32,
    height: u32,
    hdr_enabled: bool,
    display_headroom: f32,
) -> WindowsSwapChainSpec {
    let use_hdr = hdr_enabled && display_headroom.is_finite() && display_headroom > MIN_HDR_HEADROOM;
    if use_hdr {
        WindowsSwapChainSpec {
            surface: SurfaceConfigSpec {
                width,
                height,
                color_mode: SurfaceColorMode::HdrLinear,
                vsync: true,
            },
            dxgi_color_space: DXGI_COLOR_SPACE_RGB_FULL_G10_NONE_P709,
        }
    } else {
        WindowsSwapChainSpec {
            surface: SurfaceConfigSpec::sdr(width, height),
            dxgi_color_space: DXGI_COLOR_SPACE_RGB_FULL_G22_NONE_P709,
        }
    }
}

/// Creates a Direct3D 12 `wgpu::Instance` and surface bound to a Win32 window handle (`HWND`).
///
/// # Safety
/// The caller must guarantee that the underlying OS window handle returned by
/// `target.window_handle()` remains valid and undestroyed until after the returned
/// [`wgpu::Surface`] is dropped.
#[cfg(target_os = "windows")]
pub unsafe fn create_hwnd_surface<'window, T>(
    target: &'window T,
) -> Result<(wgpu::Instance, wgpu::Surface<'window>), crate::RendererError>
where
    T: raw_window_handle::HasWindowHandle,
{
    let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
    desc.backends = wgpu::Backends::DX12;
    let instance = wgpu::Instance::new(desc);
    let raw_target = unsafe { wgpu::SurfaceTargetUnsafe::from_window(target) }
        .map_err(|e| crate::RendererError::Surface(format!("Invalid Windows surface handle: {e}")))?;
    let surface = unsafe { instance.create_surface_unsafe(raw_target) }
        .map_err(|e| crate::RendererError::Surface(format!("DX12 surface creation failed: {e}")))?;
    Ok((instance, surface))
}

/// Creates a Direct3D 12 `wgpu::Instance` and surface bound to a WinUI 3 `SwapChainPanel`.
///
/// # Safety
/// `swap_chain_panel` must be a valid `SwapChainPanel` COM pointer. Its refcount is incremented
/// internally by `wgpu` and kept live until the returned [`wgpu::Surface`] is dropped.
#[cfg(target_os = "windows")]
pub unsafe fn create_swapchain_panel_surface<'window>(
    swap_chain_panel: *mut core::ffi::c_void,
) -> Result<(wgpu::Instance, wgpu::Surface<'window>), crate::RendererError> {
    let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
    desc.backends = wgpu::Backends::DX12;
    let instance = wgpu::Instance::new(desc);
    let surface = unsafe {
        instance.create_surface_unsafe(wgpu::SurfaceTargetUnsafe::SwapChainPanel(swap_chain_panel))
    }
    .map_err(|e| {
        crate::RendererError::Surface(format!("DX12 SwapChainPanel surface creation failed: {e}"))
    })?;
    Ok((instance, surface))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dxgi_color_space_constants_match_windows_sdk() {
        assert_eq!(DXGI_COLOR_SPACE_RGB_FULL_G22_NONE_P709, 0);
        assert_eq!(DXGI_COLOR_SPACE_RGB_FULL_G10_NONE_P709, 1);
    }

    #[test]
    fn defaults_to_sdr_even_on_hdr_display() {
        let spec = build_windows_swapchain_spec(2560, 1440, false, 3.0);
        assert_eq!(spec.surface.color_mode, SurfaceColorMode::SdrSrgb);
        assert_eq!(spec.dxgi_color_space, DXGI_COLOR_SPACE_RGB_FULL_G22_NONE_P709);
        assert_eq!(spec.surface.width, 2560);
        assert_eq!(spec.surface.height, 1440);
        assert!(spec.surface.vsync);
    }

    #[test]
    fn requires_headroom_above_one_for_hdr() {
        let sdr_clamped = build_windows_swapchain_spec(1920, 1080, true, 1.0);
        assert_eq!(sdr_clamped.surface.color_mode, SurfaceColorMode::SdrSrgb);
        assert_eq!(
            sdr_clamped.dxgi_color_space,
            DXGI_COLOR_SPACE_RGB_FULL_G22_NONE_P709
        );

        let nan_clamped = build_windows_swapchain_spec(1920, 1080, true, f32::NAN);
        assert_eq!(nan_clamped.surface.color_mode, SurfaceColorMode::SdrSrgb);

        let hdr = build_windows_swapchain_spec(3840, 2160, true, 2.5);
        assert_eq!(hdr.surface.color_mode, SurfaceColorMode::HdrLinear);
        assert_eq!(hdr.dxgi_color_space, DXGI_COLOR_SPACE_RGB_FULL_G10_NONE_P709);
    }
}
