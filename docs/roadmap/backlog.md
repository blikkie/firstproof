# First Proof Active Backlog & Roadmap

This document strictly tracks pending and deferred features calibrated against our core philosophy: **"Pure capture. Honest color. Zero digital plastic. Print & web first."**

> **Note**: For completed stories, see [completed.md](completed.md). For color pipeline specifications, see [color_pipeline.md](../architecture/color_pipeline.md). For web architecture, see [web_architecture.md](../architecture/web_architecture.md).

---

## 🚀 Immediate Next Up
1. **Android Camera App: Subsystem Modularization & Architectural Refactoring**:
   - Decompose monolithic god classes ([`MainScreen.kt`](file:///home/remco/src/firstproof/android/app/src/main/kotlin/photo/firstproof/camera/ui/main/MainScreen.kt) 1,934 lines and [`CameraService.kt`](file:///home/remco/src/firstproof/android/app/src/main/kotlin/photo/firstproof/camera/core/capture/CameraService.kt) 2,056 lines) into cohesive, single-responsibility subsystems.
   - Core extraction:
     - `core/exposure/`: `ColorTemperature.kt` (Mired conversions & Planckian gains), `ExposureModeSolver.kt` (AUTO/S/Sv/M priority resolution), `ExposureLadders.kt` (Shutter & ISO sequences).
     - `core/focus/`: `FocusCalculator.kt` (Diopter inverse distance formatting & optics).
     - `core/sensor/`: `PrimeLensCalculator.kt` (Prime crop geometry) & `SensorResolutionInfo.kt`.
     - `core/capture/`: Lean `CameraService.kt` (Camera2 session lifecycle) and `CapturePipeline.kt` (DNG & preview extraction).
   - UI extraction:
     - `ui/common/`: `ThemeColors.kt`, `SliderRow.kt`, `TemperatureSliderRow.kt`.
     - `ui/camera/`: `CameraScreen.kt`, `CameraHeaderBar.kt`, `FocusAndFaceOverlay.kt`, `TactileShutterButton.kt`.
     - `ui/camera/pro/`: `ProControlDeck.kt`, `ProDialComponents.kt`, `EvControlDeck.kt`, `ShutterControlDeck.kt`, `IsoControlDeck.kt`, `FocusControlDeck.kt`, `WbControlDeck.kt`.
     - `ui/edit/`: `EditScreen.kt`, category decks (`ToneCategoryDeck.kt`, `ColorCategoryDeck.kt`, `OpticsCategoryDeck.kt`, `CropCategoryDeck.kt`), and bottom sheets (`FilmStockBottomSheet.kt`, `PrintMediaBottomSheet.kt`).
2. **Milestone 4: Sensitometric Metering & Ansel Adams Zone System Assistant**:
   - Highlight-Weighted ETTR (Expose To The Right) metering curve preventing sensor clipping.
   - Real-time 256-bin Bayer raw luminance histogram with 18% middle grey anchor.
   - Live 11-step Ansel Adams Zone System HUD bar (Zones 0 through X) mapping scene luminance to dynamic range stops.
3. **Physical Evaluation of Delivered Printique 4×6" Luster Proof Matrix** (Dmax, silver grain clumpiness, and print media substrates under D50/D65 gallery illumination).
4. **Story 5.1: First Proof Local Peer-to-Peer Sync Bridge & Cloud Liberation** (Post-v1)

---

## Phase 5: Post-v1 & Long-Term Vision

### 5.1 First Proof Local Peer-to-Peer Sync Bridge & Cloud Liberation (Post-v1)
- **Google Photos Reality & Liberation via Takeout**:
  - Acknowledge Google Photos as a locked, read-restricted walled garden: official APIs forbid background library crawling and remote media deletion/trashing.
  - Liberation relies on the high-fidelity **Google Takeout Ingest Bridge** (Story 5): parsing JSON sidecars, resolving truncated filenames, and consolidating metadata into canonical `.xmp` sidecars on the local disk.
- **Interactive Google Photos Picker Ingest**:
  - On-demand modal import invoking the official Google Photos Picker API (`photospicker.mediaitems.readonly`), allowing the photographer to pull specific shoots, albums, or date ranges into First Proof.
  - Streams original binary assets directly to catalog storage via `baseUrl=d`, ingesting full in-camera embedded EXIF (shutter, aperture, ISO, lens) and native GPS directly into SQLite and canonical `.xmp` sidecars.
  - **Quiet Transcode / Storage-Saver Telemetry**: If Google returns an asset as a lossy JPEG rather than the camera's original RAW format (indicating Google "Storage Saver" downsampling), display a subtle, quiet badge in the import summary and metadata inspector (e.g., `Transcoded JPEG` in muted slate `#888888`), maintaining honest optical transparency without intrusive modal warnings.
- **Serverless Local Peer-to-Peer Mobile Bridge (Future First Proof Mobile Companion)**:
  - **Zero-Cloud, Zero-Hosting Invariant**: No intermediary relay servers, central databases, or cloud accounts. Transfers occur at line speed over the local network (LAN / Wi-Fi).
  - **Cryptographic Device Pairing (Same-User Authentication)**:
    - Desktop app generates an ephemeral QR code encoding a local Ed25519 public key fingerprint and LAN connection parameters.
    - Mobile app scans the QR code to establish mutual TLS (mTLS) with public key pinning saved in the system Keychain.
    - Local network discovery via Bonjour / mDNS (`_firstproof._tcp`); sync only proceeds if both endpoints mutually prove ownership of the paired keypair.
  - **Differential Sync**:
    - Streams new RAW captures from mobile camera roll to desktop catalog storage.
    - Synchronizes non-destructive culling state (star ratings `1`..`5`, pick/reject flags `P`/`X`) bidirectionally directly into catalog records and XMP sidecars without touching cloud storage.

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

### 5.6 Epic: First Proof Android Camera App — Pure Optical Capture & Tactile Darkroom
*Brings the quiet presence, tactile pleasure, and deliberate pace of manual camera craft to mobile devices: "Pure capture. Honest color. Zero digital plastic."*

> **Completed Milestones**: Milestones 1, 2, and 3 (Low-Level Sensor Interop & Pure RAW Capture, Real-Time AgX Filmic Viewfinder & Photochemical Chemistry, and Tactile Rangefinder UI & Pro Controls) have been completed, verified on device, and archived to [completed.md](completed.md#8-android-camera-app--pure-optical-capture--tactile-viewfinder).

#### Active Architectural Milestones & Increments

- **Milestone 4: Sensitometric Metering & Ansel Adams Zone System Assistant**
  - **Precision Metering Modes**: Multi-Zone Evaluative, Center-Weighted, Spot, and **Highlight-Weighted Metering (ETTR)**.
  - **Sensor Highlight Anchor (Highlight-Weighted)**: Analyzes Bayer histogram telemetry in real time in `ImageAnalysis` to anchor the brightest scene highlights directly under the sensor's `LinearResponseLimit` (true ETTR without clipping), allowing AgX shoulder compression to preserve highlight texture.
  - **Zone System Live Telemetry**: Minimalist, non-intrusive live bar display along the viewfinder edge showing scene dynamic range distribution across Ansel Adams Zones 0–X.

- **Milestone 5: Integrated Filmstrip Culling, Instant Archival Share & P2P Sync**
  - **Tactile Review Filmstrip**: Bottom pull-up contact sheet with single-gesture star ratings (`1`..`5`) and pick/reject flags (`P`/`X`), persisting directly into standard `.xmp` sidecars (`photo.dng.xmp`) in shared storage.
  - **Flagship NEON Instant Export**: Renders full-resolution Bayer RAW $\to$ Linear Rec.2020 $\to$ AgX into archival wide-gamut sRGB or Display P3 JPEG in $< 600\text{ms}$ using NEON SIMD routines, popping the native Android OS Share Sheet (`Intent.ACTION_SEND`) in a single tap.
  - **Local P2P Wi-Fi Sync Bridge**: Cryptographic mTLS pairing with First Proof desktop via ephemeral QR code for zero-cloud, line-speed wireless library ingest.

#### Test & Verification Strategy (The Computational Sensor Protocol)
*In accordance with First Proof's Harness Engineering invariant ("Agent = Model + Harness"): quality is enforced by deterministic computational sensors, not prompt self-critique.*

- **Milestone 4 Test Harness (Sensitometric Metering & Ansel Adams Zone System)**:
  - **Highlight Anchor ETTR Sensor**: Ingest synthetic Bayer frames with known highlight distributions (specular sun vs textured clouds):
    - Assert Highlight-Weighted metering anchors the 99.5th percentile of textured highlights within $\pm 0.1\text{ EV}$ of `LinearResponseLimit`.
  - **Zone System Distribution Sensor**: Ingest calibrated 11-step Ansel Adams test patch (Zones 0–X) and assert the real-time histogram telemetry classifies all 11 zones with zero quantization drift.

- **Milestone 5 Test Harness (Filmstrip Culling, Instant Export & P2P Sync)**:
  - **Sidecar Non-Destructive Invariant**: Apply ratings and flags in the review filmstrip:
    - Assert `photo.dng` SHA-256 remains strictly bit-identical (immutable master).
    - Assert `photo.dng.xmp` is updated with valid `xmp:Rating` and `pm:EmulsionArchetype` tags readable by desktop First Proof.
  - **mTLS P2P Handshake Integration Test**: Local loopback test establishing TLS connection between mobile client and mock desktop server using Ed25519 keypinning and verifying bidirectional file sync.
  - **Sidecar Non-Destructive Invariant**: Apply ratings and flags in the review filmstrip:
    - Assert `photo.dng` SHA-256 remains strictly bit-identical (immutable master).
    - Assert `photo.dng.xmp` is updated with valid `xmp:Rating` and `pm:EmulsionArchetype` tags readable by desktop First Proof.
  - **mTLS P2P Handshake Integration Test**: Local loopback test establishing TLS connection between mobile client and mock desktop server using Ed25519 keypinning and verifying bidirectional file sync.

---

## Phase 6: Modern Platform Architecture & macOS 27 Alignment (P2)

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
