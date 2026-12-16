# Tech Spec: Native Linux Darkroom & Cross-Desktop Shared Architecture

## Status: Approved — Governed by ADR-0009
**Scope**: `firstproof-engine`, `firstproof-core`, proposed shared headless controller / renderer boundary, proposed `firstproof-linux` (GTK 4 + libadwaita), and forward-compatibility contract for a future native Windows client (WinUI 3).  
**Related Docs**:
- [ADR-0002: Linear Rec.2020 Gamut & Terminal RGB](../adr/0002-linear-rec2020-working-gamut-and-terminal-rgb-encoding.md)
- [ADR-0003: Canonical WGSL Naga Transpilation](../adr/0003-canonical-wgsl-naga-transpilation.md)
- [ADR-0004: Dual-Domain Performance Asymmetry](../adr/0004-dual-domain-performance-asymmetry.md)
- [ADR-0005: XMP Sidecars as Archival Truth](../adr/0005-xmp-sidecars-archival-truth-sqlite-ephemeral-index.md)
- [ADR-0008: Modular Catalog Subsystems, Canonical EditSettings Store & Legacy Shim Retirement](../adr/0008-modular-catalog-and-observable-domain-stores.md)
- [ADR-0009: Native Linux Darkroom (GTK 4 + libadwaita) & Shared Cross-Desktop App Core](../adr/0009-native-linux-gtk4-and-shared-app-core.md)
- [Tech Spec: Architectural Modularization](architectural_modularization.md)
- [Mini Spec: Viewport Geometry, Gestures & Texture Lifecycle](viewport_geometry_and_gestures.md)

---

## 1. Problem Statement, Goals & Non-Goals

First Proof currently maintains three client surfaces—macOS (`FirstProofApp`, SwiftUI/Metal), Web (`web/`, TypeScript/WebGL 2 over WASM), and Android (`android/`, Jetpack Compose/OpenGL ES 3.0)—backed by shared Rust crates (`firstproof-engine`, `firstproof-core`, `firstproof-wasm`) and canonical WGSL shaders (`firstproof-engine/shaders/`).

Adding a fourth UI target (native Linux) while keeping a viable path open to a fifth (native Windows) introduces an $O(N)$ UI and state maintenance risk if each platform continues to reimplement its own darkroom ViewModel state machines, scrub/undo coalescing, viewport/crop gesture hit-testing, GPU uniform packing, develop inspector slider wiring, and **library/grid management logic**. On macOS, `AppViewModel+Catalog.swift` (~45 KB) and `AppViewModel+Selection.swift` (~29 KB) already carry substantial OS-agnostic filtering, multi-selection, and sequencing logic, while Web Story 5.7 (*Web Darkroom Contact Sheet Grid & Library Drawer*) and Story 5.8 (*Narrative Photo Essays & Editorial Sequencing*) have felt the cost of lacking a shared grid and library controller.

Accordingly, this architecture treats **Library / Contact Sheet Grid** and **Darkroom Loupe** as the two universal cross-platform workspaces shared across desktop and web clients, while **Camera / Capture Mode remains strictly mobile-only**.

First Proof already holds a structural advantage for desktop platforms:
- All RAW decoding, 2×2 Bayer box binning, Linear Rec.2020 color science, XMP sidecar persistence, SQLite catalog indexing, Lensfun optics, soft-proofing, and archival CPU export already execute in Rust.
- Canonical WGSL shaders cross-compile deterministically via Naga (`firstproof-engine/src/shader/mod.rs`) to Metal, GLSL ES 300, and WebGPU/Vulkan/DX12.
- A Rust-hosted Linux desktop client links `firstproof-core` and `firstproof-engine` directly with zero FFI or WASM serialization overhead, and hoisting headless darkroom and library/grid controllers into Rust reduces duplication across *all* platforms over time.

### Goals
1. **Deeply Native Linux Citizenship Without DE Lock-In**: Build a Linux client that respects Wayland, XDG Base Directories, `xdg-desktop-portal`, `udisks2` removable volumes, display color management, and compositor norms across KDE Plasma (including Kubuntu), GNOME, COSMIC, and tiling window managers (Hyprland/Sway).
2. **Sustainable Rapid Development**: Eliminate per-frontend duplication of standard inspector controls, GPU uniform packing, undo/scrub coalescing, and viewport/crop geometry math by placing them in OS-agnostic Rust layers.
3. **Low-Cost Forward Path to Native Windows**: Establish clean trait, data, and GPU boundaries now so a future Windows client (WinUI 3 + Direct3D 12 + Windows Advanced Color) can be built as a thin native shell with zero engine rewrite.

### Non-Goals
- **No Electron, Tauri, or WebView wrappers**: Desktop shells must use native platform toolkits, native input/accessibility/IME pipelines, and native GPU presentation.
- **No custom-drawn cross-platform widget toolkit**: Do not adopt an immediate-mode or custom-painted UI framework that reimplements scrollbars, text editing, IME, screen readers, or native file dialogs poorly.
- **No changes to core formats or color math**: Linear Rec.2020 color science, XMP schema, `.firstproof/collections.json` v2, and SQLite catalog schemas remain unchanged.
- **No production code or roadmap edits in this phase**: This specification exists strictly to inform ADR-0009 and align architectural choices prior to roadmap authoring and implementation.

---

## 2. Architectural Invariants

### Inherited First Proof Invariants
All Linux and future Windows code must uphold existing project invariants:
- **Linear Rec.2020 Working Gamut & Terminal RGB Conversion** ([ADR-0002](../adr/0002-linear-rec2020-working-gamut-and-terminal-rgb-encoding.md)): All develop math executes in Linear Rec.2020; display/gamut/gamma encoding is strictly the final pipeline step.
- **Canonical WGSL via Naga** ([ADR-0003](../adr/0003-canonical-wgsl-naga-transpilation.md)): Shaders are authored once in `firstproof-engine/shaders/*.wgsl` and transpiled or consumed via Naga/`wgpu`; never fork per-OS color shader logic.
- **Dual-Domain Performance Asymmetry** ([ADR-0004](../adr/0004-dual-domain-performance-asymmetry.md)): Viewport culling transitions target 10–15 ms via 2×2 Bayer box binning and 60 FPS GPU responsiveness; archival export uses full-precision CPU demosaicing.
- **XMP Sidecars as Archival Truth** ([ADR-0005](../adr/0005-xmp-sidecars-archival-truth-sqlite-ephemeral-index.md)): `.xmp` sidecars are the durable source of truth; SQLite catalogs and thumbnail caches remain rebuildable ephemeral indexes.
- **SDR Viewport Default**: Canvas defaults to SDR (`isHdrEnabled = false`); EDR/HDR output is an explicit user opt-in.
- **Zero Camera-JPEG Viewport Flashing**: RAW selection streams directly into 2×2 Bayer box binning; never flash embedded camera JPEGs.
- **Stationary Full-Canvas Gesture Container**: Capture pointer/drag gestures on a stationary full-viewport container; render crop/straighten handles declaratively without hit-testing on moving child views.
- **Post-Public Enum Immutability & Zero-Shim Discipline**: Never renumber serialized enum discriminants; never introduce defensive shims or swallow Rust errors across platform boundaries.

### New Cross-Desktop Invariants
1. **Thin Native Shell, Thick OS-Agnostic Rust Core**: Shared Rust domain and controller modules must contain zero `glib`, `gio`, GTK, POSIX-only, or Win32/WinRT types. OS integration passes strictly through explicit platform trait interfaces or typed `Effect` commands.
2. **Canonical Rust Uniform Packing**: `ShaderUniforms` (`firstproof-engine/shaders/types.wgsl`, currently 92 × 4-byte fields = 368 bytes, 16-byte std140/WGSL aligned) is packed in one canonical Rust module and verified by unit tests against parsed Naga IR layout metadata.
3. **Schema-Driven Standard Develop Controls**: Standard develop sliders render dynamically from `firstproof-engine/src/schema.rs` (`AdjustmentDescriptor`, `WorkspaceCategory`, `ScaleMode`) and apply edits through `EditDelta` (`firstproof-engine/src/command.rs`) onto canonical `EditSettings`. Bespoke UI is reserved for darkroom instruments (viewport canvas, tone curve, color wheels, histogram/waveform, crop overlay, filmstrip).
4. **Build Isolation of Native GUI Dependencies**: Desktop GUI system dependencies (such as `libgtk-4-dev` and `libadwaita-1-dev`) must never be required to run default `cargo test`, macOS, Android, WASM, or headless CLI builds.

---

## 3. Cross-Desktop Layered Architecture

```text
┌───────────────────────────────────────────────────────────────────────────┐
│                         Native Platform Shells                            │
│  ┌─────────────────────────────────┐  ┌────────────────────────────────┐  │
│  │       firstproof-linux          │  │    Future: FirstProofWindows   │  │
│  │  GTK 4 + libadwaita (gtk4-rs)   │  │  WinUI 3 + Windows App SDK     │  │
│  │  XDG Portals · udisks2 · Wayland│  │  WinRT Pickers · WCS · MSIX    │  │
│  └───────────────┬─────────────────┘  └───────────────┬────────────────┘  │
└──────────────────┼────────────────────────────────────┼───────────────────┘
                   │ Direct Rust Calls                  │ Direct or UniFFI
┌──────────────────▼────────────────────────────────────▼───────────────────┐
│              GPU Presentation Boundary (ViewportRenderer)                 │
│  • Linux Phase 1: GtkGLArea (OpenGL 3.3 / GLES 3.0) + Naga GLSL           │
│  • Linux Phase 2 / Windows: shared wgpu renderer (Vulkan / DX12)          │
│  • Consumes canonical Rust-packed 368-byte ShaderUniformsRaw              │
└──────────────────────────────────┬────────────────────────────────────────┘
                                   │
┌──────────────────────────────────▼────────────────────────────────────────┐
│           Shared Headless App Core (Proposed Controller Layer)            │
│  • DarkroomSession: canonical EditSettings, scrub-coalesced undo/redo,    │
│    '\' before/after toggle, copy/paste edits                              │
│  • ViewportController: zoom/pan/fit/100%, stationary full-canvas hit-test │
│    for crop/straighten/perspective -> normalized overlay draw primitives  │
│  • LibrarySession & GridController: scope/filters, sidebar counts, multi- │
│    selection & arrow nav, batch culling, 1000-step album sequencing,      │
│    virtualized row/index diffs, 2x2 binned RAW lookahead prefetching      │
│  • PlatformHost / Effect contract: pickers, volumes, ICC, notifications   │
└──────────────────────────────────┬────────────────────────────────────────┘
                                   │
┌──────────────────────────────────▼────────────────────────────────────────┐
│                firstproof-core & firstproof-engine (Existing)             │
│  • firstproof-engine: color science, WGSL shaders, Naga transpiler,       │
│    EditSettings, schema.rs, command.rs, smart_albums.rs, xmp.rs           │
│  • firstproof-core: db/ (SQLite), RAW decode/binning, lensfun, lut/proof, │
│    archival CPU export                                                    │
└───────────────────────────────────────────────────────────────────────────┘
```

### Key Layer Responsibilities

1. **`firstproof-engine` (Pure Primitives & Shader Source)**
   - Owns `EditSettings` (`settings.rs`), `AdjustmentDescriptor` / `ScaleMode` (`schema.rs`), `EditDelta` / `DarkroomCommand` (`command.rs`), canonical WGSL (`shaders/*.wgsl`), and Naga compilation (`shader/mod.rs`).
   - Gains two pure additions:
     - `ShaderUniformsRaw`: `#[repr(C)]` 368-byte struct matching `types.wgsl` field-for-field, constructed deterministically from `EditSettings`, optics/lensfun state, LUT/gain-map/soft-proof flags, and viewport flags.
     - Pure viewport & crop geometry math (coordinate conversions across Sensor RAW, Normalized UV, Viewport Canvas Points, and GPU Clip Space, plus stationary pointer hit-testing).

2. **`firstproof-core` (Storage, Decoding & Archival Export)**
   - Continues to own `db/` SQLite catalog management, XMP reading/writing, RAW decoding and 2×2 Bayer binning, ICC soft-proofing, and full-float CPU export.
   - Remains free of windowing or toolkit dependencies.

3. **Shared Headless App Core (Proposed `firstproof-app-core` or `firstproof-core` module)**
   - **`DarkroomSession`**: Holds canonical `EditSettings`, tracks dirty/XMP-flush state, coalesces high-frequency slider drags (`BeginScrub` → `UpdateScrub` → `CommitScrub`) into single undo/redo transactions, manages `\` original/edited toggling, and records copy/paste edit recipes.
   - **`ViewportController`**: Maintains `zoom_level`, `pan_offset`, fit/100% modes, and active tool state (`None`, `Crop`, `WhiteBalanceSampler`). Accepts normalized or canvas-space pointer events `(x, y, phase, modifiers)` from a stationary full-canvas gesture container and returns declarative overlay geometry (crop box rectangle, rule-of-thirds grid lines, corner/edge handles, angle readout, active cursor hint) for native 2D drawing (`GSK`/Cairo on Linux, Win2D/Composition on Windows).
   - **`LibrarySession` & `GridController`**: Shared first-class library and Contact Sheet Grid state powering Linux (`GtkGridView` / `GListModel`), Web Story 5.7 (via `firstproof-wasm`), macOS (`NSCollectionView`), and future Windows (`ItemsRepeater`):
     - *Active Scope & Filtering*: Manages Folder, Manual Album, Smart Album, Camera/Lens, Rating, Flag, and Search state, plus precomputed sidebar badge counts (`1★`–`5★`, Picks, Rejects) without UI-side linear scans.
     - *Multi-Selection & Column-Aware Keyboard Navigation*: Handles single click, `Shift+Click` range selection, `Ctrl`/`Cmd+Click` toggle, select-all, and column-aware arrow navigation (`move_selection(dir, columns, extend)`).
     - *Batch Culling & Mutations*: Coordinates `1`–`5` and `P`/`X`/`U` culling transitions, batch rating/flag updates, batch copy/paste edits, batch album add/remove, duplicate/derivative stack collapse state, asynchronous lookahead 2×2 binned RAW prefetching, and thumbnail invalidation notifications (`thumbnail_dirty`).
     - *Custom Sequencing*: Computes 1000-step manual album drag-reorder math and provides forward support for Story 5.8 interleaved narrative essay text/photo blocks.
     - *Virtualized Grid Projections*: Emits lightweight row/index snapshots and targeted dirty-item diffs so native virtualized grids maintain 60 FPS scrolling over 10,000+ photos without copying full catalog arrays.
   - **`PlatformHost` & UniFFI Compatibility**: OS side-effects (folder/file pickers, removable media mount events, display ICC/color profile lookup, desktop notifications, print handoff) are expressed via a Rust trait or typed `Effect` commands. Keeping controller DTOs UniFFI-compatible ensures Linux links directly in Rust while macOS, Android, and a potential C# WinUI 3 shell can adopt the same controllers incrementally without friction.

4. **GPU Presentation Boundary (`ViewportRenderer` Trait)**
   - Abstracts texture upload (linear binned RAW / RGBA16F / 3D LUT / curve LUTs), uniform buffer upload (`ShaderUniformsRaw`), intermediate high-resolution snapshot capture (`isIntermediate = 1`, identity geometry), and terminal display encoding.
   - **Phase 1 (Linux)**: `GtkGLArea` using OpenGL 3.3 Core / GLES 3.0 and Naga-compiled GLSL (`firstproof-engine/src/shader/mod.rs`), ensuring broad compatibility across AMD, Intel, NVIDIA, Wayland, X11, and software Mesa (`llvmpipe`) in CI.
   - **Phase 2 (Linux & Windows)**: `firstproof-renderer` backed by `wgpu` consuming canonical WGSL directly—targeting Vulkan + `GdkDmabufTexture` (explicit sync + 10/16-bit surface output) on Linux and Direct3D 12 + WinUI 3 `SwapChainPanel` on Windows.

---

## 4. Data Model, Serialization & OS Storage Contract

### Format & Schema Compatibility
All desktop and mobile targets share identical archival and index formats:
- **XMP Sidecars**: `http://ns.firstproof.photo/pm/1.0/` tags, including `pm:collections` ([ADR-0007](../adr/0007-manual-collections-xmp-and-smart-album-recipes.md)).
- **Collection Manifests**: `.firstproof/collections.json` v2.
- **SQLite Catalogs**: Identical schema, Smart Album SQL predicate compilation, and stem normalization (`firstproof-engine/src/catalog/`).

### Platform Storage & Path Resolution
A small pure-Rust `StoragePaths` resolver maps logical storage buckets to OS-native locations:

| Bucket | macOS | Linux (Strict XDG) | Future Windows |
| :--- | :--- | :--- | :--- |
| **Config / Preferences** | `UserDefaults` / `~/Library/Application Support/FirstProof/` | `$XDG_CONFIG_HOME/firstproof/` | `%APPDATA%\FirstProof\` |
| **Local Catalog / State** | `~/Library/Application Support/FirstProof/` | `$XDG_DATA_HOME/firstproof/` | `%LOCALAPPDATA%\FirstProof\` |
| **Thumbnails & Previews** | `~/Library/Caches/photo.firstproof.app/` | `$XDG_CACHE_HOME/firstproof/` | `%LOCALAPPDATA%\FirstProof\Cache\` |
| **Portable Volume Catalog** | `<volume>/.firstproof/catalog.db` | `<mount>/.firstproof/catalog.db` | `<Drive>:\.firstproof\catalog.db` |

### Cross-OS Path Hygiene
- Relative stem keys and UTF-8 comparison keys inside catalogs/XMP remain separator-normalized so a portable catalog created on an SD card or external SSD on macOS opens seamlessly on Linux and Windows.
- Canonical filesystem paths stored in OS-local SQLite rows use platform-native path handling without assuming `/` roots or POSIX-only volume mount layouts.

### Canonical Uniform Layout Contract
- `ShaderUniformsRaw` in Rust must match `ShaderUniforms` in `firstproof-engine/shaders/types.wgsl` (`92` 4-byte fields = `368` bytes, 16-byte std140/WebGPU alignment).
- A compile/unit-test guard parses `canonical_wgsl()` via `naga::front::wgsl` and asserts matching struct byte size, field count, and member byte offsets so shader edits can never silently drift from Rust packing.

### Canonical Normalized-Track Slider Contract (`schema.rs`)
Previously, per-platform slider ranges and non-linear curves drifted because `firstproof-engine/src/schema.rs` only covered 19 scalar adjustments with untyped string IDs (e.g., `"sharpen_amount"` vs. `EditSettings::sharpening_amount`, `"emulsion_exp"` vs. `emulsion_exposure`, `"paper_grade"` vs. `print_paper_grade`) and only `Linear` / `Mired` scales, while frontends hardcoded their own `min`/`max`/`step` bounds and sent raw domain values back to Rust. To make slider drift structurally impossible:

1. **`FirstProofApp` (macOS) as Ergonomic Source of Truth**: Before locking canonical descriptor limits, steps, defaults, and non-linear response curves into `schema.rs`, audit `FirstProofApp`—the most field-tested editing surface—so its battle-tested slider throw and tactile feel become the single canonical baseline across all platforms.
2. **Typed `AdjustmentId` Enum & Exhaustive `EditSettings` Accessors**: Replace `id: String` in `AdjustmentDescriptor` with a strongly typed `AdjustmentId` enum covering every continuous scalar adjustment in `EditSettings`, backed by exhaustive `EditSettings::get_scalar(id)` / `set_scalar(id, val)` matches. Adding a scalar field to `EditSettings` without a descriptor or matching default fails `cargo test` immediately.
3. **Normalized Track Space `[0.0, 1.0]` Only**: Client slider widgets (GTK 4, Web, Jetpack Compose, SwiftUI, WinUI) never store `min`, `max`, `step`, or scale curve math; every UI track operates strictly in `[0.0, 1.0]`:
   - Thumb position reads `slider_norm(id) -> f64` (`[0.0, 1.0]`).
   - Neutral/default detent ticks read `descriptor.default_norm()` (`value_to_normalized(default)`), placing asymmetric or Mired midpoints (`5500 K`, `1.0 px` in `0.5..3.0`) at their exact track position rather than blindly at `0.5`.
   - Scrubbing calls `update_scrub_norm(id, track_0_to_1)` → Rust maps `normalized_to_value(t)`, quantizes/clamps, updates `EditSettings`, and returns the canonical formatted readout string (e.g., `"+0.50 EV"`, `"5500 K"`).
   - Separate **UI soft throw** (`min..max`) from **canonical hard clamp** (`hard_min..hard_max`) so direct numeric entry or imported XMP sidecars slightly beyond a slider's soft range are sanitized against `NaN`/`inf`/shader overflow without destructively clipping valid archival edits.
4. **Expressive `ScaleMode` Variants & Property Invariants**: Extend `ScaleMode` beyond `Linear` and `Mired` with `Logarithmic` / `Power { gamma }` and `SymmetricPower { gamma }` (for fine tactile resolution near `0` and wider throw at extremes), verified automatically across every descriptor for boundary anchoring (`0.0 -> min`, `1.0 -> max`), strict monotonicity, default round-trip identity, and `NaN`/bounds sanitization.

---

## 5. Deeply Native Linux Design (Cross-DE Citizenship)

### Toolkit & Neutral Darkroom Visual Language
- **Toolkit**: GTK 4 + libadwaita via `gtk4-rs`, leveraging adaptive shell primitives (`AdwNavigationSplitView`, `AdwOverlaySplitView`, `AdwToastOverlay`, `AdwPreferencesDialog`, `AdwAlertDialog`).
- **DE-Agnostic Darkroom Palette**: Chrome uses First Proof's quiet, low-chroma neutral darkroom surfaces so surrounding UI never biases photographic color judgment—feeling visually cohesive on KDE Plasma Breeze Dark (Kubuntu), GNOME Adwaita Dark, COSMIC, and tiling compositors (Hyprland/Sway) alike.
- **Window Chrome Respect**: Do not force custom titlebar hacks that conflict with user window-button layouts (`gtk-decoration-layout`) or tiling window manager decoration rules.

### Portal-First OS Integration
- **File & Folder Dialogs**: Use `GtkFileDialog` / `ashpd` (`xdg-desktop-portal`). On Kubuntu/KDE Plasma this opens the native KDE Dolphin file dialog via `xdg-desktop-portal-kde`; on GNOME it opens GNOME Files; inside Flatpak it works seamlessly across sandboxes.
- **Desktop Settings**: Read font scaling, reduced motion, and subtle accent hints via `org.freedesktop.portal.Settings` where appropriate without overriding neutral darkroom canvas tones.
- **Removable Media**: Monitor camera cards and external drives via `gio::VolumeMonitor` (`udisks2`/GVfs), offering one-click import or opening `<mount>/.firstproof/catalog.db` directly.
- **Printing & Notifications**: Hand off archival print jobs through `GtkPrintOperation` (backed by the print portal) and report completed batch exports via Freedesktop notifications.

### Display Color Management & HiDPI
- **Physical Pixel Viewport Backing**: Scale the `GtkGLArea` (Phase 1) or `wgpu` surface (Phase 2) by the exact fractional scale factor (`wp_fractional_scale_v1` / GDK scale) so images render 1:1 in physical display pixels without compositor upscaling blur.
- **Wayland Color Management (Primary)**: Use GTK 4's `GdkColorState` / `wp-color-management-v1` (supported on KWin 6 / Plasma 6, Mutter 47+, and Hyprland) to declare the surface's linear/sRGB/Display P3 state to the compositor, maintaining SDR as default (`isHdrEnabled = false`) and exposing EDR/HDR as an explicit opt-in.
- **X11 / Legacy Compositor Fallback**: When `wp-color-management-v1` is unavailable (X11 sessions, Plasma 5), query the active monitor ICC profile via `_ICC_PROFILE` atom / `colord` D-Bus and apply the terminal display transform at the end of the pipeline in accordance with [ADR-0002](../adr/0002-linear-rec2020-working-gamut-and-terminal-rgb-encoding.md).

### Input, Gestures & First-Responder Shielding
- **Trackpad & Touch Gestures**: Wire `GtkEventControllerScroll` (discrete wheel + smooth `libinput` pixel scroll) and `GtkGestureZoom` directly to `ViewportController`.
- **Stationary Crop/Straighten Container**: Attach a single `GtkGestureDrag` + `GtkEventControllerMotion` to the stationary viewport wrapper; draw crop scrims, rule-of-thirds lines, and corner handles in an overlay `GtkDrawingArea` / snapshot layer with `can_target = false`.
- **Shortcut Architecture & Focus Shielding**: Support standard Linux accelerators (`Ctrl+,`, `F11`, `Ctrl+Q`, `Ctrl+Z` / `Ctrl+Shift+Z`) alongside First Proof's single-key darkroom shortcuts (`1`–`5`, `P`/`X`/`U`, `C`, `Z`, `[`/`]`, `\`). Intercept single-key shortcuts only after verifying the window's active focus widget is not a `GtkEditable` (such as `GtkEntry`, `GtkSearchEntry`, `GtkSpinButton`, or `GtkTextView`).

### Workspace Persistence & Context-Sensitive Chrome
- **Main Library & Project Sessions**: Persist a configurable Main (Home) Library root alongside a multi-folder list of pinned Project Sessions in `$XDG_CONFIG_HOME/firstproof/workspace.json`, restoring the active scope on launch and supporting one-click non-destructive import from sessions or removable camera cards (`udisks2`) into the Main Library.
- **Context-Sensitive Right Inspector**: Match macOS ergonomics by adapting the right inspector to view mode—showing Culling (Star Rating, Pick/Reject flags) and EXIF/IPTC Metadata controls in Grid mode, and keeping Develop/Tone/Detail/Emulsion sliders scoped exclusively to Loupe mode.

### Desktop Integration & Packaging
- **Single-Instance & MIME Activation**: Register `GtkApplication` D-Bus activation and ship a `.desktop` + AppStream metainfo file associating camera RAW MIME types (`image/x-sony-arw`, `image/x-canon-cr2`, `image/x-canon-cr3`, `image/x-fuji-raf`, `image/x-nikon-nef`, `image/x-adobe-dng`, etc.) so opening a RAW file from Dolphin or Nautilus focuses or launches the darkroom cleanly.
- **Packaging Strategy**: Target **Flatpak (Flathub)** as the primary universal Linux artifact (pinned GNOME/GTK4 runtime, full portal sandboxing, zero distro library skew across Kubuntu/Ubuntu/Fedora/Arch/NixOS), backed by standard Meson/Cargo install targets so native `.deb`, Arch AUR, and Nix packaging remain straightforward.

---

## 6. UX Flows & Feature Parity Tiers

### Tiered Parity Contract
- **Tier 1 (Automatic Core & Schema Parity)**: Color science, WGSL shaders, RAW decoding/binning, XMP sidecars, SQLite catalog, Smart Albums, LUT/emulsion/print-media modes, `schema.rs` standard sliders, `LibrarySession` / `GridController` (filtering, multi-selection, batch culling, custom album sequencing), and archival CPU export. Every new slider added to `schema.rs` and `EditSettings` appears automatically in the Linux inspector without manual view-code wiring, and grid/library behavior stays identical across desktop and Web Story 5.7/5.8.
- **Tier 2 (Platform-Idiomatic Shell Workflows)**: Native file/folder pickers, volume mount handling, window split/panel layout, printing dialogs, drag-and-drop, and packaging. (Camera / Capture Mode remains mobile-only and out of desktop scope.)

### Core End-to-End Flows
1. **Folder Open / SD Card Mount & 10–15 ms RAW Culling**:
   User opens a folder via `GtkFileDialog` (or mounts an SD card via `VolumeMonitor`) → `firstproof-core` opens/creates SQLite catalog and reads XMP sidecars → `LibrarySession` / `GridController` populates the virtualized `GtkGridView` and precomputes sidebar counts while streaming 2×2 Bayer-binned linear previews for immediate loupe selection (`1`–`5`, `P`/`X`/`U`) and asynchronously prefetching adjacent frames.
2. **Contact Sheet Grid Multi-Selection, Batch Culling & Drag-Reorder**:
   User navigates the `GtkGridView` via pointer or arrow keys (`Shift+Click`, `Ctrl+Click`, `move_selection`) → `GridController` updates canonical selection and emits targeted dirty-item diffs → pressing `1`–`5`, `P`/`X`/`U`, or pasting edits applies a single batch mutation across selected items → dragging photos inside a manual album calls Rust's 1000-step sequencing math and persists order atomically to SQLite and `pm:collections`.
3. **Schema-Driven Develop Scrubbing & Deferred XMP Persistence**:
   Linux inspector builds grouped `Light`/`Color`/`Detail`/`Emulsion` rows from `firstproof-engine/src/schema.rs` → pointer scrub sends `BeginScrub`/`UpdateScrub`/`CommitScrub` to `DarkroomSession` → `ShaderUniformsRaw` updates GPU state at 60 FPS → `CommitScrub` records a single coalesced undo step, captures a GPU thumbnail snapshot (`isIntermediate = 1`) for the filmstrip/grid, and schedules deferred `.xmp` sidecar persistence.
4. **Stationary-Canvas Crop, Straighten & Perspective Editing**:
   Pressing `C` activates crop mode in `ViewportController` → full-canvas stationary `GtkGestureDrag` forwards pointer coordinates to Rust hit-testing → Rust updates normalized `[crop_left, crop_top, crop_right, crop_bottom, crop_angle]` and returns overlay primitives → GTK draws handles with `can_target = false` and commits one undo step on drag release.
5. **Archival CPU Export & Print Portal**:
   User triggers export/print → `firstproof-core` runs full-precision CPU demosaicing, Linear Rec.2020 color pipeline, and ICC/gain-map encoding off the UI thread with lock-based cancellation → completion posts a `Gio::Notification` / `AdwToast` (or hands off rendered output to `GtkPrintOperation`).

---

## 7. Cross-Platform Adoption Sequence & macOS Safety Strategy

### Phased Rollout Sequence
Rather than migrating every platform simultaneously, adoption follows a deliberate risk-ordered sequence that keeps the most battle-tested editing surface (`FirstProofApp` macOS) stable while Linux, Web, and Android validate the shared Rust controllers:

1. **Stage 1 — Shared Core & Ergonomic Baseline Audit**: Audit `FirstProofApp`'s tuned slider ranges, steps, and curves into typed `schema.rs`; implement `ShaderUniformsRaw`, `DarkroomSession`, `ViewportController`, and `LibrarySession` / `GridController` additively in Rust without breaking any existing `firstproof-core/src/ffi/` UniFFI entrypoints.
2. **Stage 2 — Early Adopters: Linux Native & Web Darkroom (`web/`)**:
   - Both build and test directly on Linux. `firstproof-linux` validates the native desktop shell, while `web/` (via `firstproof-wasm`) adopts normalized `[0.0, 1.0]` develop sliders and `LibrarySession` / `GridController` early—directly unlocking Story 5.7 (*Contact Sheet Grid & Library Drawer*) and Story 5.8 (*Narrative Photo Essays*).
3. **Stage 3 — Immediate Follow-On: Android (`android/`)**:
   - Immediately after the Linux vertical slice works, migrate Jetpack Compose develop/crop decks (such as `CropCategoryDeck.kt`) and the gallery grid onto the UniFFI-bound Rust controllers, normalized `[0.0, 1.0]` sliders, and 368-byte `ShaderUniformsRaw`—reusing the exact same Naga GLSL / GLES uniform target as Linux Phase 1 while keeping Camera / Capture Mode mobile-only.
4. **Stage 4 — Incremental macOS Adoption (`FirstProofApp`)**:
   - Because macOS has been used most extensively for real photo editing and remains the tuned source of truth, keep it on stable existing FFI entrypoints until Linux, Web, and Android have proven the shared controllers; then migrate incrementally (pure data/math boundaries first, deeper `AppViewModel` slices in isolated commits).
5. **Stage 5 — Future Windows (`FirstProofWindows`)**:
   - Lands directly on the already-proven UniFFI-ready Rust controllers and `wgpu`/DX12 presentation boundary.

### Additive-First Swift Discipline & Safety Nets Without a Local Mac
Because active development frequently happens on Linux without local access to macOS hardware/Xcode, `FirstProofApp` stays protected by three rules:
- **Additive-First FFI**: Existing `firstproof-core/src/ffi/` signatures remain untouched while new controllers stabilize on Linux, Web, and Android.
- **Local `uniffi-bindgen` Signature Verification on Linux**: Run `uniffi-bindgen generate --language swift` locally on Linux in seconds to catch FFI signature, enum, or record mismatches before touching `.swift` files.
- **GitHub Actions macOS Compile & Test Gate (`.github/workflows/ci-macos.yml`)** + **Small Isolated Commits**: Add a lightweight `macos-15` workflow triggered on changes to `FirstProofApp/`, `FirstProofBridge/`, `firstproof-core/`, or `firstproof-engine/` running `swift build` + `swift test`, and scope macOS callsite migrations to small, self-contained commits so any Swift compiler break stays isolated and trivial to resolve.

---

## 8. Verification Plan

1. **Fast Inner-Loop Pure Rust Tests (`cargo test`)**:
   - `ShaderUniformsRaw` vs. Naga-parsed `types.wgsl` byte size (`368` bytes), field count (`92`), and member offset assertions.
   - `DarkroomSession` scrub coalescing, undo/redo symmetry, and `\` before/after toggle invariants.
   - `ViewportController` coordinate round-trips and stationary crop corner/edge/interior hit-testing edge cases.
   - `GridController` & `LibrarySession` range selection (`Shift+Click`, `Ctrl+Click`), column-aware arrow navigation (`move_selection`), precomputed sidebar filter counts, batch culling, and 1000-step album drag-reorder math.
   - `schema.rs` property & completeness suite:
     - Every continuous scalar field in `EditSettings` maps to a typed `AdjustmentId`, `AdjustmentDescriptor`, and `EditDelta`, with `descriptor.default == EditSettings::default().get_scalar(id)`.
     - Property tests across *every* descriptor verifying boundary anchoring (`0.0 -> min`, `1.0 -> max`), strict monotonicity across `ScaleMode` variants (`Linear`, `Mired`, `Logarithmic`/`Power`, `SymmetricPower`), default round-trip identity (`normalized_to_value(value_to_normalized(default)) == default`), and soft-range vs. hard-clamp `NaN`/`inf` sanitization.
   - `StoragePaths` XDG/Windows path resolution tests and client audit checks confirming migrated Linux/Web/Android views contain zero hardcoded slider `min`/`max`/`step` constants for schema-managed adjustments.
2. **WASM & UniFFI Boundary Checks (Linux Local + CI)**:
   - `firstproof-wasm` exposure tests verifying `GridController` / `LibrarySession` bindings needed for Web Story 5.7.
   - Local `uniffi-bindgen generate --language swift` smoke check ensuring UniFFI scaffolding compiles cleanly.
   - GitHub Actions `macos-15` (`ci-macos.yml`) `swift build` + `swift test` verification when Swift/FFI surfaces change.
3. **Headless Linux GPU Parity Harness (CI)**:
   - Run an EGL surfaceless / Mesa `llvmpipe` test binary rendering the 21-step grey wedge and synthetic RAW targets through the Naga-compiled GLSL darkroom shader and asserting colorimetric parity against `firstproof-core` CPU export within established tolerances.
4. **Cross-DE & Portal Manual Verification Matrix**:
   - **Kubuntu / KDE Plasma (X11 & Plasma 6 Wayland)**: Verify Dolphin portal file dialogs, window button layout, `_ICC_PROFILE` X11 fallback, and `wp-color-management-v1` Wayland color state.
   - **GNOME Wayland**: Verify 125%/150% fractional scaling crispness, `GdkColorState`, `libinput` pinch-to-zoom, and single-key shortcut focus shielding inside search/metadata text fields.
   - **Flatpak Sandbox Smoke Test**: Verify `.desktop` RAW MIME open, portal-only filesystem access, and removable SD card detection.

---

## 9. Finalized Architectural Decisions (Locked in ADR-0009)

All six architectural recommendations below were accepted and locked in [ADR-0009](../adr/0009-native-linux-gtk4-and-shared-app-core.md):

| # | Decision Area | Recommended Option | Alternatives | Trade-Offs to Weigh |
| :--- | :--- | :--- | :--- | :--- |
| **1** | **Linux UI Toolkit** | **GTK 4 + libadwaita (`gtk4-rs`)** | Qt 6 / Kirigami (`cxx-qt`); pure-Rust UI (`iced`/`libcosmic`, `GPUI`) | Direct Rust linking, mature Wayland `GdkColorState`, portals, and AT-SPI accessibility vs. Qt's C++ FFI overhead or custom Rust toolkits' immature IME/accessibility/color management. |
| **2** | **GTK Rust Ergonomics** | **Direct `gtk4-rs` + Blueprint (`.blp`) + `glib::Object` subclasses** | `relm4` (Elm-style actor wrapper) | Direct `gtk4-rs` avoids an extra abstraction layer and pairs cleanly with Rust `DarkroomSession`/`LibrarySession` controllers; `relm4` reduces `glib` boilerplate at the cost of framework indirection. |
| **3** | **Shared Controller Location** | **New `firstproof-app-core` workspace crate** | Submodules inside `firstproof-engine` or `firstproof-core` | A dedicated `firstproof-app-core` crate keeps pure color/shader math (`firstproof-engine`) and storage/export (`firstproof-core`) clean while giving macOS/Android/Windows an optional UniFFI target; submodules avoid one extra crate. |
| **4** | **Initial GPU Backend** | **Phase 1 `GtkGLArea` (Naga GLSL) → Phase 2 `wgpu` (Vulkan/DMA-BUF)** | `wgpu` + Vulkan DMA-BUF from day one | `GtkGLArea` ships quickly with immediate Naga GLSL parity and reliable Mesa CI; `wgpu` from day one avoids two Linux backends but risks early Wayland DMA-BUF/explicit-sync driver friction. |
| **5** | **Cargo Workspace Isolation** | **`default-members` excluding `firstproof-linux`** | Separate Cargo workspace under `linux/` | `default-members` keeps one `Cargo.lock` and unified workspace tooling while shielding macOS/Android/CI from GTK system headers; a separate workspace maximizes isolation at the cost of lockfile sync. |
| **6** | **Future Windows UI Path** | **Keep controller boundary UniFFI-ready (supports C# WinUI 3 or `windows-rs`)** | Commit exclusively to Rust `windows-rs` or exclusively to C# | Preserving UniFFI value-type compatibility on the shared controller boundary costs almost nothing now and leaves both C# WinUI 3 (mature XAML/Windows App SDK tooling) and pure Rust WinUI 3 viable later. |
