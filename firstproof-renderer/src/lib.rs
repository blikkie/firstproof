//! Shared pure-Rust darkroom GPU renderer built on `wgpu`.
//!
//! Consumes canonical WGSL (`firstproof_engine::shader::canonical_wgsl()`) directly
//! behind the UI-toolkit-independent [`ViewportRenderer`] boundary.

pub mod geometry;
#[cfg(target_os = "linux")]
pub mod linux_dmabuf;
pub mod offscreen;
pub mod surface;
pub mod traits;
pub mod wgpu_renderer;
mod wgpu_resources;
pub mod windows_d3d12;

pub use geometry::{build_vertex_quad, VertexInputRaw, VertexQuadRaw};
pub use surface::{resolve_surface_configuration, SurfaceConfigSpec, WindowSurfacePresenter};
pub use traits::{
    RenderGeometry, RendererCapabilities, SurfaceColorMode, ViewportRenderer,
};
pub use wgpu_renderer::{WgpuDarkroomRenderer, WgpuRendererOptions};
pub use windows_d3d12::{
    build_windows_swapchain_spec, WindowsSwapChainSpec, DXGI_COLOR_SPACE_RGB_FULL_G10_NONE_P709,
    DXGI_COLOR_SPACE_RGB_FULL_G22_NONE_P709,
};

/// Error returned by darkroom GPU renderer initialization, resource uploads, or presentation.
#[derive(Debug, Clone)]
pub enum RendererError {
    NoAdapter(String),
    DeviceInit(String),
    InvalidResource(String),
    Surface(String),
    Readback(String),
}

impl std::fmt::Display for RendererError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoAdapter(msg) => write!(f, "No compatible GPU adapter: {msg}"),
            Self::DeviceInit(msg) => write!(f, "GPU device initialization failed: {msg}"),
            Self::InvalidResource(msg) => write!(f, "Invalid renderer resource: {msg}"),
            Self::Surface(msg) => write!(f, "GPU surface error: {msg}"),
            Self::Readback(msg) => write!(f, "GPU readback failed: {msg}"),
        }
    }
}

impl std::error::Error for RendererError {}
