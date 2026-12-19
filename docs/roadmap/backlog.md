# First Proof Active Backlog & Roadmap

This document strictly tracks pending and deferred features calibrated against our core philosophy: **"Pure capture. Honest color. Zero digital plastic. Print & web first."**

> **Note**: For completed stories (including Epic 16 Dependency Modernization and Epic 17 Architectural Modularization), see [completed.md](completed.md). For color pipeline specifications, see [color_pipeline.md](../architecture/color_pipeline.md). For web architecture, see [web_architecture.md](../architecture/web_architecture.md).

---

## Immediate Next Up

*Active focus is on the shared Rust app core (`firstproof-app-core`), the native Linux desktop darkroom (`firstproof-linux`), the Web darkroom, and the macOS desktop darkroom (with Android darkroom/grid adoption sequenced immediately after the Linux vertical slice; Android Camera Mode Milestone 6 / Foldables and macOS notarization remain paused under **Deferred / On Hold** below).*

1. **Epic 18: Native Linux Darkroom (GTK 4) & Shared Cross-Desktop App Core (Waves 5–8)** — Virtualized Linux Contact Sheet Grid & Flatpak packaging (Wave 5), post-Linux Android darkroom/grid parity (Wave 6), incremental macOS adoption (Wave 7), and Phase 2 `wgpu` renderer (Wave 8) (see [native_linux_and_cross_desktop_architecture.md](../specs/native_linux_and_cross_desktop_architecture.md) and [ADR-0009](../adr/0009-native-linux-gtk4-and-shared-app-core.md)).
2. **Story 5.2: Light-Touch Video Cataloging & Metadata Ingestion** — Chronological mixed-media indexing, AVKit playback, non-destructive `.xmp` culling sidecars, and external NLE handoff.
3. **Story 5.4: Cross-Platform Offline Search, Geotagging & Face Clustering** — Time-proximity geotagging, offline Rust object search, archival map view, and MWG/IPTC face regions.
4. **Story 5.5: Optical Notch & Spectral Illuminant Modeling** — Virtual didymium/FL-D optical filters and narrow-band hue de-spiking for gas-discharge lighting.
5. **Story 5.1 (Desktop / Cloud Liberation subset): Interactive Google Photos Picker Ingest** — On-demand Picker API import with quiet transcode telemetry (local mobile P2P bridge portion paused with Android).
6. **Story 5.8: Narrative Photo Essays & Editorial Sequencing** — Album title & description, interleaved text paragraphs between photos, optional `dc:description` photo captions, and future travel route/map blocks.
7. **Story 5.9: Linear DNG (`Photometric = LinearRaw`) Decoding & Cache Bundle Exclusions** — Proper 3-channel `LinearRgb` DNG support (Apple ProRAW, Enhance/Linear DNGs) and ignoring `*.lrdata` / third-party preview bundles during folder intake.

---

## Active Backlog (Desktop, Web & Core Engine)

### 5.2 Light-Touch Video Cataloging & Metadata Ingestion (Post-v2)

- **Unified Mixed-Media Chronology**:
  - Index camera video clips (`.mov`, `.mp4`, `.m4v`) into the catalog database so hybrid photo/video shoots appear in exact chronological sequence alongside RAW frames.
- **Hardware-Accelerated In-Canvas Playback (AVKit / AVFoundation)**:
  - Spacebar playback, J/K/L shuttle scrubbing, video duration/frame-rate overlays, and sub-millisecond poster-frame thumbnail caching.
- **Culling & XMP Metadata Support**:
  - Full support for single-key star ratings (`1`..`5`), pick/reject flags (`P`/`X`), keywords, captions, and title metadata stored in adjacent `.xmp` sidecars (`clip.mp4.xmp`) without touching immutable master video files.
- **Strict Anti-Bloat Invariant (Zero Video Editing)**:
  - Explicit non-goal: No video grading, color adjustments, cutting, or re-encoding. Master video files remain completely read-only.
  - Dedicated "Open in External NLE / Player" shortcut (`Cmd+Return`) to hand off clips directly to QuickTime, DaVinci Resolve, or Final Cut Pro.

### 5.4 Cross-Platform Offline Search, Geotagging & Face Clustering (Post-v1 / Post-v2)

- **Time-Proximity Geotagging ("Borrow GPS from Mobile")**:
  - Correlate GPS coordinates from companion mobile photos within an adjustable time window (e.g. $\pm 30$–$60$ min) for camera RAWs lacking onboard GPS hardware.
  - Linear spatial trajectory interpolation when a RAW shot is bracketed between two mobile GPS locations.
  - Camera clock drift calibration slider (`±MM:SS`) with reference photo alignment.
  - Transparent metadata auditing: Distinguish exact hardware coordinates from approximate inferred locations (`FIRSTPROOF_TIME_PROXIMITY_INFERRED` in XMP sidecars and muted pin badge in inspector).
- **Platform-Agnostic Offline Concrete Object Search**:
  - Primary engine written in cross-platform Rust (`firstproof-core`), evaluating lightweight on-device vision models (e.g. MobileNet / ONNX runtime or pure Rust inference) that run identically across Linux, macOS, and WebAssembly.
  - Sub-millisecond background classification during folder indexing; categorizes 1,000+ concrete objects into SQLite `photo_classifications`.
  - Zero UI clutter: no bounding boxes or tags drawn on the artist's canvas; full-text search bar returns matching photos instantly.
  - **Optional Apple Intelligence / Vision Accelerator Plugin**: On macOS, users can optionally opt-in to Apple Neural Engine acceleration (`VNClassifyImageRequest`). Deduplication logic merges overlapping labels cleanly based on confidence scores.
- **Restrained Archival Map View Bounding Box Search**:
  - Muted, dark-slate map canvas matching First Proof's `#1E1E1E` darkroom palette (Leaflet / MapKit depending on platform).
  - Dynamic viewport bounding-box synchronization: panning/zooming the map instantly updates the contact sheet grid.
- **Cross-Platform Archival Portrait Clustering (MWG/IPTC Standard Regions)**:
  - 100% offline, on-device portrait face detection and embedding clustering in Rust (e.g. lightweight UltraFace / YuNet ONNX or pure Rust).
  - Optional macOS opt-in: Apple `Vision` face observation can be enabled as an alternative hardware accelerator.
  - Unidentified sitter triage deck: *"Found X photos of this person. Who is this sitter?"*
  - Serializes coordinates directly into open-standard [MWG (Metadata Working Group) / IPTC XMP Face Regions](../values.md#L43) (`mwg-rs:Regions`), avoiding proprietary database lock-in across all platforms.

### 5.5 Optical Notch & Spectral Illuminant Modeling (Deep Backlog / Exploratory R&D)

- **Physical Context & The Multi-Source Problem**:
  - Gas-discharge lighting (low/high-pressure sodium streetlamps, industrial mercury/fluorescent tubes) produces discrete atomic line emission spikes (e.g., $589\,\text{nm}$ sodium doublet, $546\,\text{nm}$ mercury green) rather than continuous thermal Planckian radiation.
  - In real-world mixed-source captures (e.g., subway platforms combining tungsten, fluorescent tubes, and ambient exterior light), automatic illuminant deconvolution is mathematically ill-posed and prone to false color artifacts.
- **Exploratory Darkroom & Optical Emulations (Preserving Anti-Slop Invariants)**:
  - **Virtual Optical Notch Filtering**: Emulate physical chemical glass filters (such as didymium/neodymium glass that sharply absorbs the $580\text{–}590\,\text{nm}$ sodium doublet, or analog FL-D/FL-W magenta glass) to selectively suppress line-emission spikes without distorting continuous adjacent spectral channels.
  - **Targeted Hue-Band De-Spiking**: Parametric narrow-band chromaticity qualifiers in the color engine that can gently attenuate saturated line-emission spikes toward natural warm amber/tungsten, anchored to known physical emission wavelengths.

### 5.1 Cloud Liberation & Google Photos Ingest (Post-v1)

- **Google Photos Reality & Liberation via Takeout**:
  - Acknowledge Google Photos as a locked, read-restricted walled garden: official APIs forbid background library crawling and remote media deletion/trashing.
  - Liberation relies on the high-fidelity **Google Takeout Ingest Bridge** (Story 5): parsing JSON sidecars, resolving truncated filenames, and consolidating metadata into canonical `.xmp` sidecars on the local disk.
- **Interactive Google Photos Picker Ingest**:
  - On-demand modal import invoking the official Google Photos Picker API (`photospicker.mediaitems.readonly`), allowing the photographer to pull specific shoots, albums, or date ranges into First Proof.
  - Streams original binary assets directly to catalog storage via `baseUrl=d`, ingesting full in-camera embedded EXIF (shutter, aperture, ISO, lens) and native GPS directly into SQLite and canonical `.xmp` sidecars.
  - **Quiet Transcode / Storage-Saver Telemetry**: If Google returns an asset as a lossy JPEG rather than the camera's original RAW format (indicating Google "Storage Saver" downsampling), display a subtle, quiet badge in the import summary and metadata inspector (e.g., `Transcoded JPEG` in muted slate `#888888`), maintaining honest optical transparency without intrusive modal warnings.
- **Serverless Local Peer-to-Peer Mobile Bridge**: Parked under **Deferred / On Hold** below alongside Android camera companion work.

### 5.8 Narrative Photo Essays & Editorial Sequencing (Post-v1)

- **Album Title & Description**:
  - Builds directly on Story 5.3 Manual Albums (`name`, `description`), presenting the essay header cleanly above the sequence.
- **Interleaved Narrative Blocks**:
  - Ordered editorial flow combining curated photos with paragraphs of text placed between shoots, chapters, or trips (e.g. travelogues, photobook sequences, exhibition notes).
- **Optional Photo Captions**:
  - Toggleable display option rendering each photo's existing IPTC `dc:description` metadata as understated caption text directly beneath the frame.
- **Future Route & Map Blocks**:
  - Extensible block model designed to incorporate GPS travel paths and map blocks once Story 5.4's Map View lands (explicitly out of scope for v1 of Story 5.8).
- **Archival Portability**:
  - Store essay text blocks and display options in a portable, human-readable album manifest alongside the catalog (`.firstproof/essays/` or open Markdown/JSON), keeping per-photo `.xmp` sidecars clean.

### 5.9 Linear DNG (`LinearRaw`) Decoding & Third-Party Cache Bundle Exclusions (Post-v1)

- **3-Channel Linear DNG Decoding (`firstproof-engine::raw`)**:
  - Detect `SamplesPerPixel = 3` (`raw.cpp == 3`) and `PhotometricInterpretation = 34892` (`LinearRaw`) in `RawSensorFrame::decode_from_raw_image`, routing to `CfaPattern::LinearRgb` instead of falling back to Bayer `Rggb`.
  - Implement `CfaPattern::LinearRgb` support in `to_binned_linear_f16` and `to_full_demosaiced_linear_f16` (supporting 3-channel ProRAW, Pixel computational DNGs, Lightroom Enhance DNGs, and standalone Linear DNGs with accurate WB/ColorMatrix handling).
- **Third-Party Catalog & Cache Bundle Filtering (`FolderIntake.ts` & `firstproof-core`)**:
  - Skip proprietary preview/smart-preview bundles (e.g., `*.lrdata`, `*.photoslibrary` internal caches) during recursive directory scans so proxy files are not imported alongside camera RAW negatives.

### Epic 18: Native Linux Darkroom (GTK 4) & Shared Cross-Desktop App Core

*Architecture & decisions governed by [native_linux_and_cross_desktop_architecture.md](../specs/native_linux_and_cross_desktop_architecture.md) and [ADR-0009](../adr/0009-native-linux-gtk4-and-shared-app-core.md).*

> **Completed Waves**: Waves 1–5E-3 (Ergonomic Slider Audit, Typed `schema.rs`, `ShaderUniformsRaw`, macOS/UniFFI CI Gates, `firstproof-app-core` Shared Crate, Wave 3 Early Web Adopter / Story 5.7, Wave 4 Native GTK 4 Darkroom Vertical Slice, Wave 5A Grid/Filmstrip/Library/`udisks2`, Wave 5B Main Library/Project Sessions & Context-Sensitive Culling Inspector, Wave 5C Tone Curve/Color Wheels/EV Histogram/Archival Export/`GtkPrintOperation`, Wave 5D `.desktop` RAW MIME Associations/AppStream/Flatpak Packaging, Wave 5E-1 Fast Two-Stage Thumbnail Pipeline/Pre-Cache/Centered Filmstrip/Shortcuts, Wave 5E-2 Persistent EXIF Header Card/4-Tab Loupe Inspector/History Time-Travel/`Auto Tone` & `Auto WB`, and Wave 5E-3 Floating Crop HUD & Optics Lens Calibration Parity) have been archived to [completed.md](completed.md#13-epic-18-native-linux-darkroom-gtk-4--shared-cross-desktop-app-core-in-progress--waves-15f-1-complete).

- **Wave 5E — Targeted Linux/macOS UX Alignment** (4 increments; global search unified later in Story 5.4):
  - **Wave 5E-4 (`26.5.5d` — Sidebar, Albums, Smart Albums, Context Menus & Grid/Filmstrip Parity)**: Expandable `"Show all N cameras…"`, composable Camera/Pick/Reject filters, `"Originals Only / All Copies"` toggle, collapsible sidebar sections, `"Drive Disconnected"` indicator, footer progress bars, full 10-field multi-rule Smart Album editor (`All`/`Any`, edit/duplicate, live match count, autocomplete), album rename/description/remove-photo/Reset Sequence/drag-to-album, right-click context menus across Grid/Filmstrip/Sidebar (including Reveal in File Manager), Bulk Selection Mode (`Space`), Grid drag-reorder insertion bar + scroll anchoring, Filmstrip multi-select + scroll-pause, and external file/folder drag-and-drop.
- **Wave 5F — Full macOS-to-Linux Parity Closure (Chunked from 6-Domain Audit)** *(Wave 5F-1 archived in [completed.md](completed.md#13-epic-18-native-linux-darkroom-gtk-4--shared-cross-desktop-app-core-in-progress--waves-15f-1-complete))*:
  - **Wave 5F-2 (`26.5.6b` — Emulsion, Darkroom Print Media & 3D `.cube` LUTs)**: Add all 6 Emulsion/Print Media mode pickers (`EmulsionArchetype` + ISO 10505 grain defaults, `EmulsionFormat`, `RemjetBackingMode`, `EmulsionGrainMode`, `PrintMediaMode`, `EnlargerFilterMode`), descriptions, conditional sliders, section resets, plus 3D `.cube` LUT texture upload (`gl_renderer.rs` unit 1), LUT picker, `.cube` import, and conditional `LUT Strength`.
  - **Wave 5F-3 (`26.5.6c` — Full-Res Demosaic, Soft Proofing, WB Presets/Eyedropper, Clipping & Slider Ergonomics)**: Stage 2B full-res RAW demosaic upgrade + 2560px intermediate snapshot cache; Soft Proofing (`Ctrl+Y`, ICC picker/import, rendering intents, Gamut Warning `Ctrl+Shift+Y`, async 33³ LUT separated from X11 display ICC); WB illuminant presets + viewport WB Eyedropper; Clipping Overlay (`J`) + interactive Histogram Floor/Clip badges, hover hairline, and Zone captions; slider `Shift` fine-scrub, `Esc` scrub cancel, track double-click reset, bipolar center detent/fill, Tone Curve `In/Out` readout & endpoint reset, Detail `1:1 Loupe`, and Optics `Interactive Crop` / `Reset Crop` / `Reset Geometry`.
  - **Wave 5F-4 (`26.5.6d` — Loupe Metadata Sidebar, Debounced IPTC Auto-Save & History/Undo Persistence)**: Swap left sidebar to `MetadataSidebarView` in Loupe mode (collapsible sections, 400ms debounced IPTC auto-save + flush on photo switch, multiline Description, Date Taken, XMP byte size, GPS map launch, HeaderCard context menu); per-photo Undo/Redo persistence (50 steps/photo), catalog rating/flag Undo, value-annotated titles, expanded `HistoryPanel`, and Copy/Paste Edits (`Ctrl+Shift+C`/`V`).
  - **Wave 5F-5 (`26.5.6e` — Pro Workflows, Preferences, Primary App Menu & Lifecycle)**: Full `ImportSheet` (`Ctrl+Shift+I` + `"Camera Card Detected"` banner), **Export as Portable Package** (`Ctrl+Shift+E`), **Batch Convert to Archival DNG**, **Cull Duplicates** (Trash integration), non-blocking Rayon Batch Export HUD + Custom dimension, `Adw.PreferencesDialog` (`Ctrl+,`), primary `Gtk.MenuButton` + `Adw.AboutDialog` + `F11` fullscreen, window geometry persistence, graceful shutdown flush/SQLite checkpoint, and corrupt-SQLite self-healing.
  - **Wave 5F-6 (`26.5.6f` — Linux Debug IPC & MCP Support)**: Unix domain socket Debug IPC server (`--enable-debug-ipc` / `FIRSTPROOF_DEBUG_IPC`, honoring `FIRSTPROOF_SOCKET` / `/tmp/firstproof-debug.sock`) implementing the `DebugIPCService.swift` JSON contract so `tools/mcp/firstproof_mcp.py` and `firstproof-cli --socket` drive live Linux darkroom sessions.
- **Next Release (`v0.11.0+`) — GitHub Releases `.flatpak` Bundle & Website Download Card**:
  - Add a `build-linux-flatpak` job in `.github/workflows/release.yml` building `firstproof-linux/packaging/flatpak/photo.firstproof.App.json` against `org.gnome.Platform//48` and publishing a single-file `FirstProof-<version>-linux-x86_64.flatpak` bundle (`flatpak build-bundle`) directly on GitHub Releases.
  - Add the **First Proof for Linux** download card and updated platform copy in `web/index.html`, and extend `scripts/bump_version.py` so the Linux `.flatpak` release URL bumps in lockstep with `.dmg`.
- **Pre-Wave-6 Shared Core Extraction**:
  - Lift zero-GTK primitives accumulated in `firstproof-linux` into `firstproof-app-core` / `firstproof-engine` / `firstproof-core` before Android/macOS/Windows adoption: Split Toning chemical presets & wheel math, Tone Curve point editing, EV Zone readouts & `f16` histogram proxy, `ViewportController::effective_display_dimensions`, built-in Smart Albums, print fit/naming helpers, AgX thumbnail pipeline, atomic XMP/scan helpers, and the streaming catalog/FIFO persistence queue.
- **Wave 6 — Post-Linux Android Adoption (`android/`)**:
  - Expose `firstproof-app-core` via UniFFI to Kotlin, migrating Jetpack Compose develop/crop decks (`CropCategoryDeck.kt`) and the gallery grid onto normalized `[0.0, 1.0]` sliders, `DarkroomSession`, `ViewportController`, `LibrarySession`, and 368-byte `ShaderUniformsRaw` on GLES 3.0 (keeping Camera / Capture Mode strictly mobile-only; also clearing the deferred `uniffi 0.33` upgrade alongside Gradle verification).
  - **UX & Palette Standardization**: Replace excessive yellow chrome across Android UI (and align Web darkroom UI) with `firstproof-linux`'s understated neutral slate palette and clean flat sliders.
- **Wave 7 — Incremental macOS Adoption & UX Backports (`FirstProofApp`)**:
  - Incrementally migrate `FirstProofApp` onto `ShaderUniformsRaw`, normalized `[0.0, 1.0]` `schema.rs` descriptors, `ViewportController`, and `LibrarySession` / `GridController` while backporting the agreed Linux-first advantages (native Print & `Save as PDF...`, clean flat matte sliders replacing macOS's beveled knob, live sidebar search, Grid tile-size slider, built-in Smart Albums, batch export Lensfun & As-Shot WB resolution, all-channel ghost tone curves, anchored pinch-to-zoom & clamped pan, display-scale double-click zoom `200%` Retina / `100%` non-Retina, and Copy/Paste Edits) in small isolated commits gated by `.github/workflows/ci-macos.yml` (`macos-15`) and local `uniffi-bindgen`, retiring redundant legacy FFI wrappers once complete.
- **Wave 8 — Phase 2 `wgpu` Renderer (Linux Vulkan/DMA-BUF & Windows Direct3D 12 Readiness)**:
  - Build shared `firstproof-renderer` on `wgpu` consuming canonical WGSL directly behind `ViewportRenderer`: Linux Vulkan + `GdkDmabufTexture` (explicit sync + 10/16-bit Wayland HDR opt-in) and Windows Direct3D 12 + `SwapChainPanel` / Windows Advanced Color groundwork for a future native WinUI 3 client.

---

## Phase 6: Modern Platform Architecture & macOS 27 Alignment (Gated on macOS 27 GA)

### 6.1 Minimum Deployment Target Bump (N-2 Window on macOS 27 Launch)

- **Target Bump & Toolchain Modernization**:
  - Upon general availability of macOS 27, bump minimum deployment target in `Package.swift` from `.macOS(.v14)` to `.macOS(.v25)`.
  - Preserves the standard "N-2" pro-photographer workstation support window (supporting macOS 25, 26, and 27).
  - Resolves Darwin linker skew warnings (`built for newer 'macOS' version than being linked`).
  - Enables strict Swift 6 concurrency runtime isolation checks across the bridge and view models without false positives.
- **Layout & Render Work Unlocked**:
  - **Adopt `.onGeometryChange(for:of:action:)`**: Completely eliminate `GeometryReader` across `ToneCurveView`, `ColorWheelView`, and crop interaction layers in favor of direct render-tree size observation, eliminating layout recursion and frame jitter.
  - **Native `.windowDraggable()`**: Clean canvas window movement without AppKit window tracking overrides.
- **Anti-Slop Guardrail (Rejection of "Liquid Glass" Translucency)**:
  - Proactively reject refractive translucent materials ("liquid glass") in inspector sidebars or canvas chrome.
  - Maintain First Proof's strict opaque, matte dark slate palette (`#181818` / `#1E1E1E`). Desktop wallpaper or background window radiance must never bleed into the photographer's peripheral vision and distort neutral chromatic adaptation.

---

## Deferred / On Hold (Android & Notarization / App Store Pause)

*These initiatives are intentionally deprioritized to avoid app-store review and notarization friction while focusing on desktop, web, and core engine capabilities.*

### Epic 13: macOS Desktop Release Packaging & Notarization

- Compile `libfirstproof_core.a` static archive with release optimization flags.
- Generate Swift bridge bindings via `uniffi-bindgen`.
- Build release `.app` bundle via Xcode / `xcodebuild`.
- Apple Developer ID Application codesigning (`codesign --deep --strict`).
- Apple `notarytool` submission and ticket stapling (`xcrun stapler staple`).
- Compressed `.dmg` disk image and `.zip` distribution archive generation.

### Linux Storefront & Distro Distribution (Flathub, AUR, Native Packages — On Hold)

- **Flathub Submission** *(deferred until Waves 5E–5F settle the Linux UI)*:
  - Maintain Flathub manifest repo, generate offline `cargo-sources.json` crate lockfile manifests (`flatpak-cargo-generator.py`) on dependency updates, host live AppStream screenshots referenced from `firstproof-linux/data/photo.firstproof.App.metainfo.xml`, and complete Flathub permission review for `--filesystem=xdg-pictures` and `--talk-name=org.freedesktop.UDisks2`.
- **Distribution Packages** *(optional later)*:
  - AUR (`PKGBUILD`), `.deb`, and Nix derivations backed directly by `make install-linux DESTDIR=... PREFIX=/usr`.

### Epic 14 (Remaining): Android Camera App — Milestone 6 & Foldable Ergonomics

*Brings the quiet presence, tactile pleasure, and deliberate pace of manual camera craft to mobile devices: "Pure capture. Honest color. Zero digital plastic."*

> **Completed Milestones**: Milestones 1–5 (Low-Level Sensor Interop & Pure RAW Capture, Real-Time AgX Filmic Viewfinder & Photochemical Chemistry, Tactile Rangefinder UI & Pro Controls, Sensitometric Metering & Ansel Adams Zone System Assistant, and Integrated Mobile Darkroom Parity Increments 0–7) have been archived to [completed.md](completed.md#8-android-camera-app--pure-optical-capture--tactile-viewfinder).

- **Milestone 6: Local Peer-to-Peer Wi-Fi Sync Bridge & Desktop Companion (On Hold)**
  - **Zero-Cloud, Zero-Hosting Invariant**: No intermediary relay servers, central databases, or cloud accounts. Transfers occur at line speed over the local network (LAN / Wi-Fi).
  - **Cryptographic Device Pairing (Same-User Authentication)**:
    - Desktop app generates an ephemeral QR code encoding a local Ed25519 public key fingerprint and LAN connection parameters.
    - Mobile app scans the QR code to establish mutual TLS (mTLS) with public key pinning saved in the system Keychain.
    - Local network discovery via Bonjour / mDNS / NSD (`_firstproof._tcp`); sync only proceeds if both endpoints mutually prove ownership of the paired keypair.
  - **Bidirectional Differential Sync**:
    - Streams new master RAW captures (`.dng`) from mobile camera roll to desktop catalog storage.
    - Synchronizes non-destructive culling state (star ratings `1`..`5`, pick/reject flags `P`/`X`) bidirectionally directly into catalog records and `.xmp` sidecars without touching cloud storage.
  - **Test Harness (`mTLS P2P Handshake & Differential Sync`)**:
    - Local loopback integration test establishing a TLS connection between mobile client and mock desktop server using Ed25519 keypinning and verifying bidirectional file sync.

- **Foldable Ergonomics & Waist-Level "TLR" Flex Mode (On Hold / Exploratory)**
  - **Waist-Level "Twin-Lens Reflex" (TLR) Flex Mode (Clamshells & Book Foldables Bent ~90°)**:
    - **Physical Hip/Waist Ergonomics**: Emulates the shooting stance of a classic Rolleiflex 2.8F or Hasselblad 500C for candid street and environmental portraiture without lifting the camera to eye level.
    - **Bottom Horizontal Display (Looking Down)**: Acts as the dedicated optical ground-glass viewfinder. The photographer looks directly downward from the hip into an edge-to-edge 3:4 / 1:1 preview with zero control clutter.
    - **Top Vertical Display (Facing Upward / Towards Photographer)**: Houses the pro manual controls, Ansel Adams Zone System telemetry, exposure ladder, and tactile shutter/lock deck, perfectly positioned for thumb adjustment while resting stably in the hands.
  - **Unfolded Inner Display (~6:5) Side-by-Side Rangefinder Layout**:
    - Automatically routes to an expanded dual-pane layout when unfolded: 3:4 viewfinder on the left, tactile darkroom deck and film memo card on the right, reminiscent of digital medium format backs.
  - **Pragmatic YAGNI Gate**:
    - Deferred until real-world user adoption warrants it. Rely strictly on standard Android `WindowSizeClass` and Jetpack WindowManager posture abstractions (`FoldingFeature`) when building, avoiding vendor-specific SDK bloat.

### Deferred Dependency Follow-Ups (from Epic 16)

- Upgrade `uniffi` (`0.32` -> `0.33.0`) on Linux alongside Android Gradle Kotlin verification when Android work resumes.
- Drop transitive `chrono` (`RUSTSEC-2026-0543`) once upstream `rawler` removes it.
