# Technical Specification: Shared `firstproof-renderer` on `wgpu` (Wave 8)

- **Status**: Implemented (Stages 1–3)
- **Tracking**: GitHub Issue `#6` (`Part of #1` — *Epic 18: Native Linux Darkroom (GTK 4) & Shared Cross-Desktop App Core*)
- **Related Records**: [ADR-0002](../adr/0002-linear-rec2020-working-gamut-and-terminal-rgb-encoding.md), [ADR-0003](../adr/0003-canonical-wgsl-naga-transpilation.md), [ADR-0004](../adr/0004-dual-domain-performance-asymmetry.md), [ADR-0009](../adr/0009-native-linux-gtk4-and-shared-app-core.md)
- **Prior Art**: [`native_linux_and_cross_desktop_architecture.md`](native_linux_and_cross_desktop_architecture.md) (Phase 1 `GtkGLArea` → Phase 2 `wgpu`)

---

## 1. Scope & Motivation

Phase 1 of the native Linux darkroom renders inside `Gtk.GLArea` using `GlDarkroomRenderer` ([`gl_renderer.rs`](../../firstproof-linux/src/renderer/gl_renderer.rs)), which compiles canonical WGSL through Naga to OpenGL ES 3.0 / Desktop GL 3.3 and maintains custom GLSL vertex glue and `glow` resource management.

Wave 8 extracts a pure-Rust, UI-toolkit-independent **`firstproof-renderer`** workspace crate built on `wgpu` that consumes [`firstproof-engine/shaders/darkroom.wgsl`](../../firstproof-engine/shaders/darkroom.wgsl) directly without an intermediate GLSL transpile step:

- **Linux (`firstproof-linux`)**: Vulkan backend presenting to GTK 4 via `GdkDmabufTexture` (explicit sync, zero-copy when supported by the Vulkan driver and Wayland compositor) with automatic `GdkMemoryTexture` readback fallback and optional 10/16-bit Wayland HDR opt-in (Linear Display P3 via `gdk::CicpParams`, matching `darkroom.wgsl`). Phase 1 `GlDarkroomRenderer` remains available as an explicit escape hatch (`FIRSTPROOF_RENDERER=gl`).
- **Windows Groundwork**: Direct3D 12 adapter/surface seam compatible with WinUI 3 `SwapChainPanel` (`raw-window-handle`) and Windows Advanced Color (`DXGI_COLOR_SPACE_RGB_FULL_G10_NONE_P709`) so a future native Windows shell mounts directly onto the same renderer without rewriting pipeline logic.
- **Out of Scope**:
  - Migrating macOS (`FirstProofApp` stays on Metal via Naga MSL).
  - Migrating Web (`web/` stays on WebGL 2 via Naga GLSL ES 3.0) or Android (stays on GLES 3.0 via Naga GLSL ES 3.0).
  - Changing any color science, tone curve math, or `ShaderUniforms` field layout.
  - Camera / Capture Mode (remains mobile-only).

---

## 2. Architectural Invariants

1. **Linear Rec.2020 Working Gamut & Terminal RGB Conversion** (ADR-0002): `firstproof-renderer` supplies untouched Linear Rec.2020 `Rgba16Float` image buffers and `Rgba16Float` display-ICC / soft-proof LUTs; display encoding stays strictly the final step inside `darkroom.wgsl`.
2. **Canonical WGSL Single Source of Truth** (ADR-0003): `WgpuDarkroomRenderer` compiles `firstproof_engine::shader::canonical_wgsl()` directly via `wgpu::Device::create_shader_module`. No forked WGSL, SPIR-V, or HLSL copies are checked into the repo.
3. **SDR Default & Explicit HDR Opt-In**: Surface presentation defaults to SDR (`edr_enabled = false`, `sRGB`). 10/16-bit float presentation (`Rgba16Float`) activates only when the user opts into HDR *and* the active display reports headroom `> 1.0`.
4. **Thin Pure-Rust Renderer Boundary**: `firstproof-renderer` depends only on `firstproof-engine`, `wgpu`, and target-gated low-level interop (`ash`/`libc` on Linux for Vulkan DMA-BUF; `raw-window-handle` for surface creation). It has **zero** dependency on `gtk4`, `libadwaita`, `firstproof-core` (SQLite/EXIF), or `std::fs`.
5. **Physical Pixel Backing**: Offscreen render targets and swapchains are sized in exact physical display pixels (`wp_fractional_scale_v1` / GDK scale factor), avoiding compositor upscaling blur.
6. **Intermediate Bypass & Idempotence**: When `uniforms.is_intermediate != 0`, `render()` overrides geometry to `RenderGeometry::default()` (identity quad) so baked viewport intermediates are never transformed twice.
7. **Zero Silent Fallbacks / Explicit Error Propagation**: Adapter/device loss, shader validation errors, and DMA-BUF export failures propagate as typed `RendererError` values. Runtime fallback from DMA-BUF to `GdkMemoryTexture` or from `wgpu` to GL occurs only on explicit capability checks or logged `RendererError::DmabufUnavailable` / `RendererError::NoVulkanAdapter`, never via swallowed exceptions.
8. **Explicit Teardown**: GPU images, buffers, bind groups, imported/exported DMA-BUF file descriptors, and sync-file FDs are explicitly closed/dropped on widget `unrealize` and renderer drop. Double-buffered frame slots wait on their fence before reuse.

---

## 3. Data Model, Bindings & Shader Interface

### 3.1 `ViewportRenderer` Trait & Shared Geometry

`firstproof-renderer` exposes a small backend-agnostic trait and value types (re-exported by `firstproof-linux` so `GlDarkroomRenderer` implements the same contract):

```rust
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RenderGeometry {
    pub fit_scale: [f32; 2],
    pub zoom_scale: f32,
    pub pan_offset: [f32; 2],
    pub flip: [f32; 2],
    pub rotation_deg: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SurfaceColorMode {
    /// Default 8-bit SDR sRGB (`Rgba8Unorm` / `Bgra8Unorm`, DRM `AB24`).
    SdrSrgb,
    /// Opt-in linear wide-gamut HDR (`Rgba16Float`, DRM `AB4H`).
    HdrLinear,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RendererCapabilities {
    pub backend_name: String,       // e.g. "Vulkan", "Direct3D 12", "GLES 3.0"
    pub adapter_name: String,
    pub supports_dmabuf: bool,
    pub supports_hdr_surface: bool,
    pub max_texture_dim: u32,
}

pub trait ViewportRenderer {
    fn capabilities(&self) -> &RendererCapabilities;
    fn has_display_icc_lut(&self) -> bool;

    fn upload_raw_f16(&mut self, width: u32, height: u32, rgba16f: &[u16]) -> Result<(), RendererError>;
    fn upload_rgba8(&mut self, width: u32, height: u32, rgba8: &[u8]) -> Result<(), RendererError>;
    fn upload_tone_curves(&mut self, edits: &EditSettings) -> Result<(), RendererError>;
    fn upload_lut3d(&mut self, size: u32, data: &[[f32; 3]]) -> Result<(), RendererError>;
    fn clear_lut3d(&mut self) -> Result<(), RendererError>;
    fn upload_display_icc_lut(&mut self, size: u32, rgba32f_bytes: &[u8]) -> Result<(), RendererError>;
    fn clear_display_icc_lut(&mut self) -> Result<(), RendererError>;
    fn upload_gain_map(&mut self, width: u32, height: u32, rgba8: &[u8]) -> Result<(), RendererError>;
    fn clear_gain_map(&mut self) -> Result<(), RendererError>;
}
```

*(Rendering outputs are target-specific methods on `WgpuDarkroomRenderer`: `render_to_view(...)`, `render_offscreen_rgba8(...)`, and `#[cfg(target_os = "linux")] render_to_dmabuf_slot(...)`.)*

### 3.2 Canonical Vertex Quad (`@group(0) @binding(10)`)

`darkroom.wgsl` already declares a vertex-bufferless quad uniform:

```wgsl
struct VertexInput { position: vec2<f32>, texCoord: vec2<f32> };
struct VertexQuad  { vertices: array<VertexInput, 4> };
@group(0) @binding(10) var<uniform> quad: VertexQuad;
```

`geometry::build_vertex_quad(geom: &RenderGeometry, is_intermediate: bool) -> [f32; 16]` produces the 64-byte quad on CPU matching Phase 1 `VERTEX_BODY` in [`gl_renderer.rs`](../../firstproof-linux/src/renderer/gl_renderer.rs):

- When `is_intermediate == true`, uses `RenderGeometry::default()`.
- Positions transform `(-1, -1), (1, -1), (-1, 1), (1, 1)` by `pos * fit_scale * zoom_scale + pan_offset`.
- Texture coordinates start top-down `(0, 1), (1, 1), (0, 0), (1, 0)` (verified against `wgpu` NDC `y`-up coordinates so image orientation matches `GlDarkroomRenderer` identically), apply `flip.x` / `flip.y`, then apply `rotation_deg` (`90`, `180`, `270`).
- Drawn with `PrimitiveTopology::TriangleStrip`, `draw(0..4, 0..1)`, no vertex buffer layout required.

### 3.3 Exact `@group(0)` Binding Layout

Matches [`firstproof-engine/shaders/darkroom.wgsl`](../../firstproof-engine/shaders/darkroom.wgsl) verbatim:

| Binding | WGSL Declaration | `wgpu` Resource | Format / Dimensions | Notes |
| :---: | :--- | :--- | :--- | :--- |
| `0` | `var<uniform> uniforms: ShaderUniforms` | `Buffer` (`UNIFORM \| COPY_DST`) | `368` bytes (`SHADER_UNIFORMS_BYTE_SIZE`) | Canonical `ShaderUniformsRaw::to_bytes()` |
| `1` | `var u_texture: texture_2d<f32>` | `TextureDimension::D2` | `Rgba16Float` (RAW) or `Rgba8Unorm` (raster) | Recreated only when size/format changes |
| `2` | `var u_sampler: sampler` | `Sampler` | `Linear`, `ClampToEdge` | Image sampler |
| `3` | `var u_lut_3d: texture_3d<f32>` | `TextureDimension::D3` | `Rgba16Float`, `N×N×N` (identity `2³`) | Creative `.cube` LUT |
| `4` | `var u_lut_sampler: sampler` | `Sampler` | `Linear`, `ClampToEdge` | Trilinear LUT sampling |
| `5` | `var u_curve_master_lut: texture_1d<f32>` | `TextureDimension::D1` | `Rgba16Float`, `width = 256` | Native 1D (unlike GLSL's lowered `256×1` 2D) |
| `6` | `var u_curve_rgb_lut: texture_1d<f32>` | `TextureDimension::D1` | `Rgba16Float`, `width = 256` | Native 1D R/G/B curves |
| `7` | `var u_curve_sampler: sampler` | `Sampler` | `Linear`, `ClampToEdge` | Curve LUT sampler |
| `8` | `var u_gain_map: texture_2d<f32>` | `TextureDimension::D2` | `Rgba8Unorm` (placeholder `1×1`) | UltraHDR/ISO gain map |
| `9` | `var u_gain_map_sampler: sampler` | `Sampler` | `Linear`, `ClampToEdge` | Gain map sampler |
| `10` | `var<uniform> quad: VertexQuad` | `Buffer` (`UNIFORM \| COPY_DST`) | `64` bytes (`[VertexInput; 4]`) | Recomputed via `build_vertex_quad` |
| `11` | `var u_proof_lut: texture_3d<f32>` | `TextureDimension::D3` | `Rgba16Float`, `N×N×N` (identity `2³`) | Soft-proof or display ICC LUT |
| `12` | `var u_proof_sampler: sampler` | `Sampler` | `Linear`, `ClampToEdge` | Trilinear proof sampler |

*(Bind group is rebuilt only when a texture object is reallocated; slider scrubs update bindings `0` and `10` via `queue.write_buffer` with zero bind-group churn.)*

### 3.4 Target Surface Formats & Color States

| Mode | `wgpu::TextureFormat` | Linux DRM FourCC | Linux `GdkColorState` | Windows DXGI Color Space |
| :--- | :--- | :--- | :--- | :--- |
| **SDR Default** | `Rgba8Unorm` (offscreen/DMA-BUF) or `Bgra8Unorm` (swapchain) | `AB24` (`DRM_FORMAT_ABGR8888`) | `GdkColorState::srgb()` | `DXGI_COLOR_SPACE_RGB_FULL_G22_NONE_P709` |
| **HDR Opt-In** | `Rgba16Float` | `AB4H` (`DRM_FORMAT_ABGR16161616F`) | `gdk::CicpParams` (Linear Display P3: `12/8/0/Full`) | `DXGI_COLOR_SPACE_RGB_FULL_G10_NONE_P709` (requires Display P3 → Rec.709 gamut step) |

`darkroom.wgsl` already emits final display-encoded sRGB values when `edrEnabled == 0`, so the render target **must** use a linear/non-`-Srgb` view format (`Rgba8Unorm` / `Bgra8Unorm`, **not** `Rgba8UnormSrgb`) to avoid double gamma encoding.

---

## 4. Cross-Layer Design

### 4.1 Crate Layout (`firstproof-renderer/`)

```text
firstproof-renderer/
├── Cargo.toml                  # wgpu, firstproof-engine; target-gated ash/libc on Linux
├── src/
│   ├── lib.rs                  # Public exports & RendererError
│   ├── traits.rs               # ViewportRenderer, RenderGeometry, SurfaceColorMode, RendererCapabilities
│   ├── geometry.rs             # build_vertex_quad() + pure unit tests
│   ├── wgpu_renderer.rs        # Device/pipeline/textures/bind-group cache, render_to_view()
│   ├── offscreen.rs            # render_offscreen_rgba8() for headless parity tests & thumbnails
│   ├── surface.rs              # Windowed wgpu::Surface wrapper (DX12 / Vulkan swapchain)
│   ├── linux_dmabuf.rs         # #[cfg(target_os = "linux")] Vulkan DMA-BUF + sync-file export
│   └── windows_d3d12.rs        # Swapchain spec builder (cross-platform) + #[cfg(target_os = "windows")] surface helpers
└── tests/
    └── parity_offscreen.rs     # Grey wedge, LUT, curve, crop/rotation/flip, intermediate bypass
```

### 4.2 Linux Integration (`firstproof-linux`)

Current Blueprint hierarchy in [`firstproof-linux/ui/window.blp`](../../firstproof-linux/ui/window.blp):

```text
Gtk.Overlay canvas_overlay
├── child: Gtk.GLArea gl_area          (Phase 1; gestures currently attached here)
├── [overlay] Gtk.DrawingArea crop_overlay (can-target: false)
└── [overlay] Gtk.Label original_banner    (can-target: false)
```

Wave 8 upgrades this cleanly:

1. Move viewport gesture controllers (`EventControllerMotion`, `EventControllerScroll`, `GestureDrag`, `GestureZoom`, click/double-click) onto `canvas_overlay` so hit-testing and coordinate frames are identical across backends (keeping `crop_overlay` and `original_banner` with `can-target: false`).
2. Introduce a thin `ViewportBackend` enum in `firstproof-linux/src/renderer/`:
   - `ViewportBackend::WgpuDmabuf`: Renders into a triple-buffered swap ring (`[DmabufSlot; 3]`) exported via Vulkan (`VK_KHR_external_memory_fd` + `VK_EXT_external_memory_dma_buf`). Each slot wraps its `dma_buf_fd`, plane offset/stride, DRM fourcc, and modifier into a `gdk4::DmabufTextureBuilder` (attaching `GdkColorState::srgb()` or Linear Display P3 via `gdk::CicpParams` `12/8/0/Full`). Explicit synchronization waits on the Vulkan export fence / `sync_file` before presenting to `gtk4::Picture` (via `picture.set_paintable(Some(&texture))`).
   - `ViewportBackend::WgpuMemory`: Uses the exact same `WgpuDarkroomRenderer` on Vulkan when DMA-BUF export is unavailable (e.g. headless `lavapipe`, older proprietary drivers, or restricted sandboxes), presenting via `gdk4::MemoryTexture` (`R8g8b8a8` unpremultiplied/premultiplied matching output alpha `1.0`).
   - `ViewportBackend::Gl`: Preserves Phase 1 `Gtk.GLArea` + `GlDarkroomRenderer` unchanged.
3. Backend selection via `FIRSTPROOF_RENDERER=auto|wgpu|gl` (see Open Trade-offs #2 for default rollout posture).
4. `unrealize` on the active viewport widget waits for the GPU queue to finish any in-flight frame, drops textures/buffers/FDs, and releases the renderer cleanly.

### 4.3 Linux HDR Detection (`color_mgmt.rs`)

- When running under GTK 4.16+ on Wayland with `wp-color-management-v1`, query the surface's active `GdkColorState` / compositor headroom (when exposed by GDK 4.22+/4.24).
- Populate `DisplayColorInfo { is_hdr_capable, edr_headroom, icc_profile_path }` in `LinuxPlatformHost`.
- Keep `edr_enabled = false` by default even on HDR-capable displays; enable `SurfaceColorMode::HdrLinear` (`AB4H` + Linear Display P3 via `gdk::CicpParams` `12/8/0/Full`) only when the user explicitly turns on HDR in Preferences / viewport controls.

### 4.4 Windows D3D12 Groundwork (`windows_d3d12.rs`)

- Configure `wgpu::Instance` with `Backends::DX12` on `#[cfg(target_os = "windows")]`.
- Provide a surface creation helper accepting any `raw_window_handle::{HasWindowHandle, HasDisplayHandle}` target (covers WinUI 3 `SwapChainPanel`, HWND, and test windows) without adding WinRT crate dependencies to Linux/macOS/Web/Android builds.
- Provide `configure_swapchain(width, height, color_mode)` mapping `SurfaceColorMode::SdrSrgb` → `Bgra8Unorm` and `HdrLinear` → `Rgba16Float`, plus a pure config helper unit-testable on non-Windows hosts.
- Keep `firstproof-app-core` DTOs and `DisplayColorInfo` unchanged so Windows Advanced Color headroom feeds directly into `uniforms.edr_headroom`.

---

## 5. UX Flow & User-Visible Behavior

- **SDR Default Unchanged**: Opening a photo looks color-for-color identical to Phase 1 `GtkGLArea` under default SDR settings.
- **Fractional Scaling Crispness**: Canvas Backing matches exact physical pixels reported by Wayland/GTK; no blurry bilinear scaling at 125%/150%/175% display scales.
- **Quiet Diagnostics**: Preferences and the display color status tooltip quietly report the active backend (e.g. `Vulkan DMA-BUF · sRGB`, `Vulkan · sRGB`, or `GLES 3.0 · sRGB`). No marketing labels or modal warnings on fallback.
- **HDR Opt-In**: HDR toggle remains disabled/neutral when `is_hdr_capable == false` and only activates `AB4H` float output when explicitly enabled by the user.

---

## 6. Verification Plan

1. **Pure Geometry Unit Tests** (`firstproof-renderer/src/geometry.rs`):
   - Identity quad, aspect fit scaling, zoom/pan offset sign convention, horizontal/vertical flip, `90`/`180`/`270` rotation, and `is_intermediate = true` identity override.
2. **Offscreen GPU Parity Suite** (`firstproof-renderer/tests/parity_offscreen.rs`):
   - Run `WgpuDarkroomRenderer::render_offscreen_rgba8` (on Vulkan / Mesa `lavapipe` in CI) against synthetic fixtures:
     - 21-step Linear Rec.2020 grey wedge (verifies boundary anchoring `0.0 -> 0`, `1.0 -> 255`, strict monotonicity, and no double-gamma error).
     - Creative 3D `.cube` LUT + non-linear master & RGB 1D curves.
     - Crop, straighten, flip, and `90°` rotation vs `GlDarkroomRenderer` reference.
     - `is_intermediate = 1` pixel-exact passthrough (within `±1/255`).
   - Cross-check max channel error `<= 2/255` against Phase 1 `GlDarkroomRenderer` on identical uniforms.
3. **Linux DMA-BUF Integration Test** (`firstproof-linux`):
   - Verify `DmabufTextureBuilder` constructs a valid `gdk4::Texture` with `srgb()` and Linear Display P3 `gdk::CicpParams` color states and cleanly closes exported FDs on drop.
   - Skip cleanly with an explicit printed reason if the headless CI adapter (`lavapipe`) lacks `VK_EXT_external_memory_dma_buf`, while still running `WgpuMemory` presentation end-to-end.
4. **Harness & CI Updates** (same commit(s) as code per `.agents/AGENTS.md`):
   - Update `scripts/check.sh` with a targeted `firstproof-renderer` check/test track (guarded so default non-Vulkan hosts don't stall).
   - Update `scripts/anti_slop_sensor.py` to scan `firstproof-renderer/src/` for line caps and anti-shim rules.
   - Confirm `.github/workflows/ci-linux.yml` installs `mesa-vulkan-drivers` (`lavapipe`) so Vulkan offscreen parity tests execute on every push.
5. **Manual Perceptual Checks (Linux Desktop)**:
   - Open CR2/DNG/RW2 and JPEG fixtures on KDE Plasma/Kubuntu Wayland at 100% and 125%/150% scaling.
   - Toggle `FIRSTPROOF_RENDERER=wgpu` vs `FIRSTPROOF_RENDERER=gl` and compare AgX tonemap, grain, halation, soft-proof gamut warning, and clipping overlay side by side.
   - Rapidly pan, zoom, scrub sliders, and flip through 20+ photos while confirming smooth 60 FPS presentation and zero FD/VRAM leaks (`ls /proc/<pid>/fd | wc -l`).

---

## 7. Staged Delivery Plan

- **Stage 1 (`firstproof-renderer` Core + Offscreen Parity)**: Create `firstproof-renderer/` (`traits.rs`, `geometry.rs`, `wgpu_renderer.rs`, `offscreen.rs`), consume canonical `darkroom.wgsl` directly, pass pure geometry tests and offscreen Vulkan (`lavapipe`) parity tests vs `GlDarkroomRenderer`, and wire into `scripts/check.sh` and `scripts/anti_slop_sensor.py`.
- **Stage 2 (Linux GTK 4 Presentation: DMA-BUF + Memory Fallback + HDR Plumbing)**: Move gestures to `canvas_overlay`, add `ViewportBackend` (`WgpuDmabuf`, `WgpuMemory`, `Gl`), implement `linux_dmabuf.rs` with explicit fence/FD lifecycle and Linear Display P3 `gdk::CicpParams` opt-in HDR, and verify on real Wayland GPU + headless `lavapipe`.
- **Stage 3 (Windows D3D12 Groundwork & Docs)**: Add `surface.rs` and `#[cfg(target_os = "windows")] windows_d3d12.rs` (`raw-window-handle` seam, DX12 color-space config helper), update ADR/CI as agreed below, and close `#6` (completing Epic `#1`).

---

## 8. Approved Trade-offs & Decisions

1. **Cargo Workspace `default-members` Isolation** — **Approved (Option A)**: Exclude `firstproof-renderer` from root `Cargo.toml` `default-members` (just like `firstproof-linux` in ADR-0009) so macOS/Android/Web/CLI builds never pull `wgpu`/`ash` compile time, while Linux CI and `scripts/check.sh` test it explicitly.
2. **Default Linux Renderer on Rollout** — **Approved (Option B)**: Default `auto` directly to `wgpu` in Stage 2 (keeping `FIRSTPROOF_RENDERER=gl` as an explicit escape hatch).
3. **Linux DMA-BUF Tiling Modifiers** — **Approved (Option A)**: Start simple with `DRM_FORMAT_MOD_LINEAR` for broad Mesa/driver reliability; add `VK_EXT_image_drm_format_modifier` optimal tiling only if profiling justifies it.
4. **Windows D3D12 CI Coverage** — **Approved (Option A — Deferred)**: Defer a dedicated `windows-latest` CI workflow until the WinUI 3 client epic starts.
