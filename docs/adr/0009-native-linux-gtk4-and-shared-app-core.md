# ADR-0009: Native Linux Darkroom (GTK 4 + libadwaita) & Shared Cross-Desktop App Core

- **Status**: Accepted
- **Date**: 2026-12-13
- **Deciders**: blikkie, Antigravity
- **Consulted / Impacted Subsystems**: `firstproof-engine`, `firstproof-app-core` (new), `firstproof-core`, `firstproof-wasm`, `firstproof-linux` (new), `web`, `android`, `FirstProofApp`

## Context & Problem Statement
Adding a deeply native Linux client—while keeping a low-cost forward path to Windows—risks multiplying UI, ViewModel, gesture, uniform-packing, and library/grid state maintenance across four or five frontends ($O(N)$ duplication). Drift has already appeared in non-uniform slider bounds and non-linear scales outside `firstproof-engine/src/schema.rs` (which currently covers only 19 scalar fields with untyped string IDs), as well as duplicated Contact Sheet Grid / Library selection and sequencing logic across macOS (`AppViewModel+Catalog.swift`, `AppViewModel+Selection.swift`) and queued Web work (Stories 5.7 and 5.8). While Camera / Capture Mode remains strictly mobile-only, Darkroom Loupe and Library / Contact Sheet Grid management must share one OS-agnostic Rust core without forcing GUI system dependencies onto macOS, Android, Web, or headless CI builds.

## Decision Drivers
- **Deeply Native Linux Citizenship Across DEs**: Respect Wayland, XDG Base Directories, `xdg-desktop-portal` (native KDE Dolphin / GNOME Files pickers), `udisks2` removable volumes, accessibility, IME, and display color management (`GdkColorState` / `wp-color-management-v1` + X11 `_ICC_PROFILE` fallback) across KDE Plasma/Kubuntu, GNOME, COSMIC, and tiling window managers.
- **Eliminate Cross-Platform Logic & Slider Drift**: Share standard develop slider ranges/curves (calibrated from `FirstProofApp` macOS as the ergonomic source of truth), 368-byte `ShaderUniformsRaw` packing, stationary viewport/crop hit-testing, and Contact Sheet Grid / Library state across Linux, Web (WASM), Android, macOS, and future Windows.
- **Protect macOS Stability During Linux-First Development**: Keep `FirstProofApp` (macOS) green on existing UniFFI entrypoints while validating shared controllers first on Linux and Web, then Android, backed by local `uniffi-bindgen` signature checks and a macOS CI gate.
- **Build Isolation**: Default Rust builds (`cargo test`, macOS, Android, WASM, CLI) must never require `libgtk-4-dev` or `libadwaita-1-dev`.

## Considered Options
- **Option 1**: Per-platform native ViewModels using Qt 6 / Kirigami (`cxx-qt`) on Linux.
- **Option 2**: Custom-drawn cross-platform GPU UI toolkit (`iced`/`libcosmic`, `GPUI`) or WebView/Electron wrapper.
- **Option 3 (Chosen)**: Thin native GTK 4 + libadwaita shell (`gtk4-rs` + Blueprint `.blp`) on Linux, backed by a dedicated pure-Rust, WASM- and UniFFI-ready `firstproof-app-core` crate, typed normalized `[0.0, 1.0]` `schema.rs` sliders calibrated from macOS, canonical `ShaderUniformsRaw` packing, a two-phase GPU `ViewportRenderer` boundary (`GtkGLArea` Naga GLSL → `wgpu` Vulkan/DMA-BUF & Windows DX12), and `default-members` Cargo workspace isolation.

## Decision Outcome
Chosen option: **Option 3** because it combines zero-FFI Rust integration and mature Linux desktop citizenship (native portals, Wayland `GdkColorState`, virtualized `GtkGridView`) with a single OS-agnostic Rust app core that compiles to WASM for Web and UniFFI for Android, macOS, and Windows—without Qt's C++ build tax or custom toolkits' IME/accessibility/color-management gaps.

Specifically, ADR-0009 locks in six architectural decisions:
1. **Linux UI Toolkit**: Use **GTK 4 + libadwaita (`gtk4-rs`)** with quiet, low-chroma neutral darkroom chrome, `xdg-desktop-portal` (`GtkFileDialog` / `ashpd` / `GtkPrintOperation`), `gio::VolumeMonitor` (`udisks2`), and `wp-color-management-v1` (`GdkColorState`) with an X11 `_ICC_PROFILE` / `colord` terminal-transform fallback.
2. **GTK Rust Ergonomics**: Use **direct `gtk4-rs` + Blueprint (`.blp`) templates + `glib::Object` subclasses**, avoiding `relm4` indirection so UI templates bind transparently to Rust controllers.
3. **Shared Controller Packaging**: Introduce a new pure-Rust workspace crate **`firstproof-app-core`** (zero SQLite / zero `std::fs`, depending only on `firstproof-engine`) housing `DarkroomSession`, `ViewportController`, `LibrarySession` / `GridController`, and `PlatformHost` / `Effect` boundaries—making it directly consumable by `firstproof-wasm` (Web Story 5.7/5.8), Linux, Android, macOS, and future Windows.
4. **Two-Phase GPU Backend**: Place rendering behind a Rust `ViewportRenderer` trait consuming canonical 368-byte `ShaderUniformsRaw`. **Phase 1** uses `GtkGLArea` (OpenGL 3.3 Core / GLES 3.0) with existing Naga-transpiled GLSL for immediate Linux + Mesa `llvmpipe` CI parity; **Phase 2** upgrades cleanly to `wgpu` consuming canonical WGSL directly (Vulkan + `GdkDmabufTexture` on Linux; Direct3D 12 + WinUI 3 `SwapChainPanel` on Windows).
5. **Cargo Workspace Isolation**: Exclude `firstproof-linux` from root `Cargo.toml` `default-members` so a single `Cargo.lock` serves all targets while default builds and non-Linux CI never pull GTK system headers.
6. **Future Windows Path & Phased Adoption**: Keep `firstproof-app-core` DTOs UniFFI-compatible (preserving both C# WinUI 3 and Rust `windows-rs` options) and execute an additive-first rollout:
   - **Stage 1**: Audit `FirstProofApp` slider ergonomics into typed `AdjustmentId` / `[0.0, 1.0]` normalized `schema.rs`; build `firstproof-app-core` + `ShaderUniformsRaw` additively without breaking existing `firstproof-core/src/ffi/` APIs.
   - **Stage 2**: Early adopters **Linux (`firstproof-linux`)** and **Web (`web/` via `firstproof-wasm`, Story 5.7/5.8)**.
   - **Stage 3**: **Android (`android/`)** immediately following the Linux vertical slice (migrating develop/crop decks and grid while keeping Camera Mode mobile-only, sharing the Phase 1 Naga GLSL uniform target).
   - **Stage 4**: Incremental **macOS (`FirstProofApp`)** migration in small isolated commits gated by local `uniffi-bindgen generate --language swift` checks and `.github/workflows/ci-macos.yml` (`macos-15`).
   - **Stage 5**: Future **Windows (`FirstProofWindows`)** on the proven controllers + `wgpu`/DX12 boundary.

### Positive Consequences
- Eliminates per-frontend slider range/curve drift by restricting all UI slider widgets strictly to normalized `[0.0, 1.0]` track space driven by `schema.rs` property tests.
- Unifies both Darkroom Loupe and Contact Sheet Grid / Library selection, filtering, batch culling, and 1000-step album sequencing across Linux, Web, Android, macOS, and future Windows.
- Keeps macOS `FirstProofApp` undisturbed while new Rust controllers stabilize on Linux, Web, and Android.
- Preserves a low-cost, thin-shell path to native Windows (WinUI 3 + DX12).

### Negative Consequences & Accepted Trade-offs
- Phase 1 `GtkGLArea` introduces temporary OpenGL/GLSL upload glue on Linux prior to the Phase 2 `wgpu` Vulkan/DMA-BUF backend, mitigated by isolating it behind `ViewportRenderer`.
- Root CI and `./scripts/check.sh` must avoid indiscriminate `cargo test --workspace` invocations that pull `firstproof-linux` where GTK headers are absent (use `default-members` or `--exclude firstproof-linux`).
- Existing `firstproof-core/src/ffi/` entrypoints and new `firstproof-app-core` controllers coexist temporarily until Stage 4 macOS migration completes.

## Implementation Links & Code Anchors
- Tech specifications: [`docs/specs/native_linux_and_cross_desktop_architecture.md`](../specs/native_linux_and_cross_desktop_architecture.md), [`docs/specs/shared_wgpu_renderer.md`](../specs/shared_wgpu_renderer.md)
- Existing schema & shader anchors: [`firstproof-engine/src/schema.rs`](../../firstproof-engine/src/schema.rs), [`firstproof-engine/shaders/types.wgsl`](../../firstproof-engine/shaders/types.wgsl), [`firstproof-engine/src/shader/mod.rs`](../../firstproof-engine/src/shader/mod.rs)
- Workspace crates: `firstproof-app-core/`, `firstproof-renderer/`, `firstproof-linux/`
