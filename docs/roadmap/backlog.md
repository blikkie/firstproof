# First Proof Active Backlog & Roadmap

This document strictly tracks pending and deferred features calibrated against our core philosophy: **"Pure capture. Honest color. Zero digital plastic. Print & web first."**

> **Note**: For completed stories (including Epic 16 Dependency Modernization), see [completed.md](completed.md). For color pipeline specifications, see [color_pipeline.md](../architecture/color_pipeline.md). For web architecture, see [web_architecture.md](../architecture/web_architecture.md).

---

## Immediate Next Up
*Active focus is on the macOS desktop darkroom, Web darkroom, and shared Rust core/color engine. Android app development and macOS notarization/app-store distribution are intentionally paused (tracked under **Deferred / On Hold** below).*

1. **Story 5.3: Hardware Filtering, Manual Collections & Dynamic Smart Albums** — Per-camera sidebar scoping, grid "RAW Only" toggle, manual print-sequence albums, and SQL-compiled smart albums.
2. **Story 5.2: Light-Touch Video Cataloging & Metadata Ingestion** — Chronological mixed-media indexing, AVKit playback, non-destructive `.xmp` culling sidecars, and external NLE handoff.
3. **Story 5.4: Cross-Platform Offline Search, Geotagging & Face Clustering** — Time-proximity geotagging, offline Rust object search, archival map view, and MWG/IPTC face regions.
4. **Story 5.5: Optical Notch & Spectral Illuminant Modeling** — Virtual didymium/FL-D optical filters and narrow-band hue de-spiking for gas-discharge lighting.
5. **Story 5.1 (Desktop / Cloud Liberation subset): Interactive Google Photos Picker Ingest** — On-demand Picker API import with quiet transcode telemetry (local mobile P2P bridge portion paused with Android).
6. **Story 5.7: Web Darkroom Contact Sheet Grid & Library Drawer** — Dedicated Contact Sheet Grid mode and collapsible Library Drawer on Web Darkroom (desktop + mobile) for albums, print sequencing, and Smart Albums.
7. **Story 5.8: Narrative Photo Essays & Editorial Sequencing** — Album title & description, interleaved text paragraphs between photos, optional `dc:description` photo captions, and future travel route/map blocks.

---

## Active Backlog (Desktop, Web & Core Engine)

### 5.3 Hardware Filtering, Manual Collections & Dynamic Smart Albums (Post-v1)
- **Per-Camera Sidebar Line Items & Grid Format Triage**:
  - **Sidebar Camera List**: Dynamic list of every camera model detected in the current catalog (e.g. `Sony ILCE-7M4 (530)`, `Fujifilm X100V (412)`, `Google Pixel 8 Pro (306)`), allowing instant 1-click scoping by capture device.
  - **Grid-Level "RAWs Only" Toggle**: An unobtrusive toggle/segmented control in the contact sheet grid header (`[ All Formats | RAW Only ]` or `Hide JPEGs`) that filters out raster JPEGs when the photographer is focused purely on sensor darkroom grading, while keeping in-camera JPEGs accessible whenever needed.
- **Manual Albums & Custom Print Sequencing**:
  - Non-destructive album collections (`albums`, `album_photos`) stored in local `.firstproof/catalog.db` with dual XMP collection synchronization.
  - Support for `Sort By: Custom Sequence` with drag-and-drop reordering for photobook pagination, exhibition layouts, and print runs.
- **Dynamic Smart Albums (Tonal & Curation Predicate Engine)**:
  - Fast, SQL-compiled smart queries matching any/all rules: Rating (`>= 4★`), Status (`Pick`), Date Range, Camera Model, Lens, Focal Length, and Edit State (`Has Edits`).
  - Streamlines pre-print proofing (e.g. "All 4★+ picks taken on 50mm between Oct–Dec").
- **Platform Scope**: Shared predicate AST, XMP collection sync, and SQLite indexing live in `firstproof-engine` / `firstproof-core`. Full sidebar, manual album drag-and-drop sequencing, and Smart Album builder UI ship first on macOS Native; Web Darkroom keeps lightweight filmstrip triage (`All Formats | RAW Only` + camera filter) until **Story 5.7** introduces the Web Contact Sheet Grid & Library Drawer.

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

### 5.7 Web Darkroom Contact Sheet Grid & Library Drawer (Post-v1)
- **Dedicated Contact Sheet Grid View Mode**:
  - Add a Grid / Loupe view switcher to the Web Darkroom (desktop & mobile) matching the macOS `CanvasView` workflow, replacing single-frame-only navigation when triaging or sequencing larger shoots.
- **Collapsible Library Drawer**:
  - Surface per-camera browsing, Manual Albums with drag-and-drop custom print sequence ordering, and Dynamic Smart Albums inside a dedicated collapsible drawer without crowding the 28 px filmstrip header.
- **Shared WASM Predicate & Collection Reuse**:
  - Compile the canonical `firstproof-engine` Smart Album predicate AST and `.xmp` collection serialization directly via `firstproof-wasm`, keeping rule semantics and XMP roundtripping identical to macOS Native.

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
