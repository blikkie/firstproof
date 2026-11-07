# First Proof Active Backlog & Roadmap

This document strictly tracks pending and deferred features calibrated against our core philosophy: **"Pure capture. Honest color. Zero digital plastic. Print & web first."**

> **Note**: For completed stories, see [completed.md](completed.md). For color pipeline specifications, see [color_pipeline.md](../architecture/color_pipeline.md). For web architecture, see [web_architecture.md](../architecture/web_architecture.md).

---

## 🚀 Immediate Next Up
1. **Physical Evaluation of Delivered Printique 4×6" Luster Proof Matrix** (Dmax, silver grain clumpiness, and print media substrates under D50/D65 gallery illumination).
2. **Story 5.1: First Proof Local Peer-to-Peer Sync Bridge & Cloud Liberation** (Post-v1)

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

#### Core Rationale & Anti-Plastic Invariant
Modern smartphone photography has devolved into aggressive computational homogeny: multi-frame HDR stacking flattens spatial depth, high-frequency micro-texture is scrubbed away by temporal denoising (`NOISE_REDUCTION_MODE`), harsh uncalibrated edge sharpening creates haloing (`EDGE_MODE`), and synthetic scene-AI artificially saturates skies and smooths skin into digital plastic.
First Proof Android Camera bypasses vendor ISP computational processing entirely, streaming directly from hardware sensor silicon into an authentic AgX filmic viewfinder and saving archival, unmanipulated DNG masters.

#### Architectural Milestones & Increments

- **Milestone 1: Low-Level Sensor Interop & Pure RAW Capture Pipeline**
  - **Single-Frame Sensor Stream**: Direct integration with Android `Camera2` / NDK camera APIs targeting `ImageFormat.RAW_SENSOR` (`RAW16` uncompressed Bayer).
  - **Explicit Zero-Plastic Configuration**:
    - `NOISE_REDUCTION_MODE = OFF` (honors native sensor photon noise floor and grain structure).
    - `EDGE_MODE = OFF` (zero synthetic haloing or micro-contrast sharpening).
    - `TONEMAP_MODE = CONTRAST_CURVE` / linear identity (strictly bypasses vendor tone curves).
    - `HOT_PIXEL_MODE = FAST` / `OFF`.
    - Complete exclusion of computational multi-frame stacking (HDR+, Night Sight, burst averaging).
  - **Shared Rust Archival DNG Writer**:
    - Compile `firstproof-core` for Android targets (`aarch64-linux-android`, `x86_64-linux-android`) via `cargo-ndk` and UniFFI Kotlin bindings.
    - 4-stage atomic DNG 1.4+ writer serializing SubIFD0 raw Bayer pixels, camera calibration matrices (`ColorMatrix1`/`2`, `AsShotNeutral`, `BaselineExposure`), and embedded Linear Rec.2020 $\to$ AgX preview in SubIFD1.
  - **Zero-Latency Location & GPS Ingestion**:
    - Optional, privacy-conscious GPS tagging via Android's `FusedLocationProviderClient` / `LocationManager`.
    - **Zero Shutter Lag Invariant**: The camera never stalls the shutter waiting for a fresh GPS fix; it attaches the latest cached coordinates asynchronously.
    - Serializes standard EXIF GPS tags into the DNG and standard `exif:GPSLatitude` / `exif:GPSLongitude` into `.xmp` via `firstproof-engine/src/xmp.rs` for instant map indexing on desktop First Proof.
  - **Immediate Finished Companion JPEG (RAW + Proof JPEG)**:
    - Writes a finished companion JPEG (`photo.jpg`) alongside the master DNG (`photo.dng`) directly into `DCIM/FirstProof/`.
    - Rendered asynchronously in a background worker via the shared Rust engine in $\sim 200\text{–}400\text{ms}$ (shutter lag remains strictly zero for subsequent shots).
    - Baked with the active **Emulsion Archetype + AgX Tone Curve + Print Media** in wide-gamut sRGB/Display P3 with embedded ICC profile.
    - Instantly visible to other apps (messaging, Signal, WhatsApp, email) for effortless attaching without requiring manual darkroom export.
    - User-selectable capture format toggle: `[ RAW + Proof JPEG | RAW Only ]`.

- **Milestone 2: Real-Time AgX Filmic Viewfinder & Photochemical Chemistry (Linear Rec.2020 at 60fps) [COMPLETED]**
  - **GPU Viewfinder Pipeline**: Custom `AgxViewfinderSurfaceView` backed by OpenGL ES 3.0 shader pipeline (`GL_TEXTURE_EXTERNAL_OES` texture stream).
  - **Wide-Gamut Color Transform**: Live conversion of camera sensor preview streams into Linear Rec.2020 working space, applying Troy Sobotka's open-domain AgX filmic tone mapper in real-time.
  - **Organic Photopic Highlight Roll-off**: Highlights desaturate naturally toward white, eliminating electric cyan skies and clipped digital knees directly in the live viewfinder.
  - **First-Class Photochemical Emulsion & Print Medium Pipeline (Live in Viewfinder)**:
    - Grounded directly in `firstproof-engine`'s sensitometric D-log H curves, active DIR chemical crosstalk couplers, and manufacturer data sheets.
    - **Recording Emulsion Archetypes**: Live 60fps evaluation of authentic film stocks—Rochester Portrait 400 (Portra 400 C-41), Ashigara Chrome 50 (Velvia 50 E-6), Rochester K-14 Chrome 64 (Kodachrome), Rochester Cinema 500T (ECN-2 5219), Mobberley Silver 400 (HP5 Plus B&W), Cambridge Diffusion 100 (Instant SX-70), Leverkusen Portrait 160 (Agfa Portrait), Liguria Cinema 80 (Ferrania P30), and Baoding Silver 100.
    - **Historic Print Media Substrates**: Live darkroom print proofing on Baryta Silver Gelatin (fiber-base), Warmtone Chlorobromide, Platinum/Palladium noble metal contact, Cyanotype, and Bamako Silver Contact prints.
    - **Optical Enlarger Contrast Filters**: For monochrome stocks, live selection of physical optical contrast filters (Yellow K2, Orange 16, Red 25A, Green X1, Orthochromatic).
    - **Non-Destructive Invariant**: The live viewfinder renders the chosen film stock/print medium in real time, but the saved master DNG remains 100% pure, unbaked Bayer RAW. The active emulsion, format, push/pull EV, and print media persist in the companion `.xmp` sidecar for full cross-platform parity on desktop and web.
  - **Verified Dual-Engine Parity**: Automated test harnesses in Kotlin (`AgxShaderParityTest`) and Rust (`android_shader_parity`) enforcing bit-level dual-engine parity ($\Delta E_{00} < 0.5$), boundary anchoring $f(0.0) \equiv 0.0, f(1.0) \equiv 1.0$, and strict monotonicity $f'(x) > 0$ across the 21-step photometric grey wedge.

- **Milestone 3: Tactile Mechanical Control Deck & Ergonomics (Leica/Hasselblad Craft)**
  - **Jetpack Compose Material 3 Surface**: Quiet, matte dark slate palette (`#121212` / `#181818`) with zero distracting animations or saturated UI chrome.
  - **First-Class "Loaded Film" Box Tab & Tactile Stock Selector**:
    - Modeled after the classic analog camera back door (where photographers slide the cardboard box top of their loaded film stock).
    - Unobtrusive, tactile badge/dial displaying the active emulsion (e.g. `PORTRA 400`, `HP5+ 400`, `BARYTA GELATIN`).
    - Quick swipe or tap opens an authentic film cassette carousel with mechanical haptic detents to swap stocks on the fly.
    - Push/Pull exposure index dial ($\pm 2\text{ EV}$) adjusting chemical development potential.
  - **First-Class Intelligent Optical Auto Mode (Frictionless Spontaneous Shooting)**:
    - Dedicated, seamless **Auto / Program (P)** mode as the fast default for quick street and documentary shooting.
    - **Optical Auto Invariant**: Auto controls mechanical shutter speed and analog ISO gain, but **strictly never enables computational slop**. It captures a single, pure optical RAW frame with `NOISE_REDUCTION_MODE = OFF`, `EDGE_MODE = OFF`, and linear response.
    - **Decoupled Sensor ISO & Pure Manual ISO Control**:
      - Hardware sensor ISO is strictly decoupled from the loaded film stock's historical box speed. The film emulsion represents photochemical colorimetry, D-log H tone curves, and physical grain, while sensor ISO controls physical hardware analog gain.
      - In Auto mode, Auto-ISO floats freely across the hardware sensor's native gain range to maximize real-world shooting utility.
      - In Manual mode (or manual override), the photographer has direct, independent manual control over the hardware ISO ladder (e.g. ISO 50 to 6400+) regardless of whether Portra 400, Velvia 50, or HP5+ is loaded.
    - **Intelligent Handheld Shutter Floor**: In Auto, shutter speed is anchored to a minimum handheld floor ($1/125\text{s}$ or $1/\text{focal length}$) to eliminate camera shake and motion blur before analog sensor gain floats.
    - **Thumb Exposure Compensation in Auto**: Quick thumb-flick $\pm 3.0\text{ EV}$ dial remains prominently active in Auto mode, letting the photographer dial in mood or protect deep shadows/highlights instantly without dropping into full manual.
    - **Fast Tap-to-Focus / Tap-to-Meter**: Instant point-of-interest focus and metering with quiet, tactile haptic confirmation.
  - **Tactile Manual Overrides (When Intent Demands Precision)**:
    - Shutter speed dial ($1/32,000\text{s}$ to $30\text{s}$) with rotary acceleration and discrete tick haptics.
    - Native analog ISO gain ladder (anchored to sensor base ISO; strictly marks where digital gain begins).
    - Smooth manual focus ring with live high-contrast focus peaking overlay and double-tap 100% split-prism zoom assist.
    - Kelvin white balance wheel with live tint lock ($2,000\text{K}$–$10,000\text{K}$).
  - **Discrete Optical Prime Focal Lengths & In-Sensor 2× Crop**:
    - Strictly rejects continuous pinch-to-zoom digital interpolation (which smears sensor pixels into digital artifacts).
    - Presents tactile, discrete optical focal lengths based on device hardware: Ultra-Wide (e.g., $14\text{mm}$ / $0.5\times$), Main Wide ($24\text{mm}$ / $1\times$), 2× In-Sensor Center Crop ($48\text{mm}$ / $2\times$ reading the unbinned center 12MP of the 50MP Quad-Bayer sensor without digital upscaling), and Telephoto ($120\text{mm}$ / $5\times$).
  - **Priority Exposure Modes**: Full Auto / Program (P), Shutter Priority (Tv), Aperture Priority (Av, on devices with physical variable apertures), and Full Manual (M).
  - **Physical Hardware Shutter Release**: Hardware volume rocker (Volume Up or Down) triggers immediate photo capture by default in Camera Mode. Long-press engages continuous focus/meter lock.
  - **Strict Architectural Separation: Camera Mode vs. Edit / Darkroom Mode**:
    - **Camera Mode (The Uncluttered Rangefinder)**:
      - The canvas is strictly reserved for live framing and observation; **zero darkroom editing sliders** appear here.
      - Screen chrome is reduced to essential optical controls: shutter trigger, discrete prime selector, active film memo tab, and the thumb-reachable Exposure Compensation dial.
      - Tapping the bottom review badge or swiping up smoothly transitions into Edit Mode.
    - **Edit Mode (The Mobile Darkroom Inspector)**:
      - Top 55–60% of screen is dedicated to the photo canvas with 100% pixel inspection and press-and-hold split proofing against the neutral sensor raw.
      - **Categorized Bottom Control Ribbon**: Avoids the "150-slider vertical scroll" trap by providing focused, thumb-accessible tool tabs: `[ Film | Print | Tone | Color | Optics | Crop ]`.
      - Selecting a tab reveals a single, focused horizontal/compact control deck (e.g. Tone Curve uses `SquareAspectLayout` to prevent scroll jitter; Emulsion tab displays the cassette picker and push/pull dial).
      - Quick swipe-down dismisses back to the live viewfinder instantly.
  - **Zero-Config Native Storage (Anti-Settings Bloat)**:
    - Avoids unnecessary configuration menus: writes master `.dng` and `.xmp` pairs directly to `DCIM/FirstProof/` via standard Android `MediaStore`.
    - 100% interoperable with system galleries, Google Photos (for optional viewing), and desktop USB-C transfers with zero user setup.

- **Milestone 4: Sensitometric Metering & Ansel Adams Zone System Assistant**
  - **Precision Metering Modes**: Multi-Zone Evaluative, Center-Weighted, Spot, and **Highlight-Weighted Metering**.
  - **Sensor Highlight Anchor (Highlight-Weighted)**: Analyzes Bayer histogram telemetry in real time to anchor the brightest scene highlights directly under the sensor's `LinearResponseLimit` (true ETTR without clipping), allowing AgX shoulder compression to preserve highlight texture.
  - **Zone System Live Telemetry**: Minimalist, non-intrusive live bar display along the viewfinder edge showing scene dynamic range distribution across Ansel Adams Zones 0–X.

- **Milestone 5: Integrated Filmstrip Culling, Instant Archival Share & P2P Sync**
  - **Tactile Review Filmstrip**: Bottom pull-up contact sheet with single-gesture star ratings (`1`..`5`) and pick/reject flags (`P`/`X`), persisting directly into standard `.xmp` sidecars (`photo.dng.xmp`) in shared storage.
  - **Flagship NEON Instant Export**: Renders full-resolution Bayer RAW $\to$ Linear Rec.2020 $\to$ AgX into archival wide-gamut sRGB or Display P3 JPEG in $< 600\text{ms}$ using NEON SIMD routines, popping the native Android OS Share Sheet (`Intent.ACTION_SEND`) in a single tap.
  - **Local P2P Wi-Fi Sync Bridge**: Cryptographic mTLS pairing with First Proof desktop via ephemeral QR code for zero-cloud, line-speed wireless library ingest.

#### Test & Verification Strategy (The Computational Sensor Protocol)
*In accordance with First Proof's Harness Engineering invariant ("Agent = Model + Harness"): quality is enforced by deterministic computational sensors, not prompt self-critique.*

- **Milestone 1 Test Harness (Sensor Interop, DNG & Proof JPEG)**:
  - **Capture Request Invariant Unit Tests**: Test suite verifying that every `CaptureRequest.Builder` emitted by the pipeline contains `NOISE_REDUCTION_MODE == OFF`, `EDGE_MODE == OFF`, and `TONEMAP_MODE == CONTRAST_CURVE` (linear identity).
  - **DNG Structural Sensor**: Feed a synthetic 16-bit Bayer test matrix (21-step wedge + Macbeth chart) into the Rust UniFFI DNG writer:
    - Assert SubIFD0 has valid CFA Bayer pattern, unclipped dynamic range (`BlackLevel` to `WhiteLevel`), and correct color matrix tags (`ColorMatrix1`/`2`, `AsShotNeutral`).
    - Verify written DNG opens without error in `rawler` / `firstproof-core` and ExifTool.
  - **Proof JPEG Parity Sensor**: Assert written companion JPEG contains valid embedded Display P3/sRGB ICC profile and matches the DNG's optical metadata.
  - **Performance Assertion**: Background JPEG render completes in $< 500\text{ms}$ on mobile CPU test runners without blocking the main capture thread.

- **Milestone 2 Test Harness (Real-Time AgX Viewfinder & Photochemical Color)**:
  - **21-Step Grey Wedge Shader Parity Test**: Pass a 21-step synthetic linear grey wedge ($0.0 \to 1.0$) through both the GPU fragment shader and the reference Rust `firstproof-engine` AgX pipeline:
    - Assert $\Delta E_{00} < 0.5$ across all 21 patches (bit-level dual-engine parity).
    - Assert strict monotonicity: $f'(x) > 0$ (zero solarization or tone inversions).
    - Assert boundary anchoring: $f(0.0) \equiv 0.0$ and $f(1.0) \equiv 1.0$ (no digital black lift).
  - **Emulsion & Print Media Checksum Sensors**: Automated regression suite comparing shader output of all 11 emulsion archetypes and 7 print media against pre-rendered reference buffers.
  - **Viewfinder Frame Budget**: Choreographer frame timing sensor asserting $\le 16.6\text{ms}$ render time per frame (locked 60fps).

- **Milestone 3 Test Harness (Compose M3 UI, Optical Auto & Discrete Primes)**:
  - **Compose UI Semantics Suite**: Headless UI tests (`compose-test-rule` / Robolectric) verifying state transitions between Auto and manual dials.
  - **Auto-ISO Shutter Floor Invariant**: Simulate decreasing scene light levels from $EV_{100} = 15$ to $EV_{100} = 2$:
    - Assert shutter speed never drops below the handheld floor ($1/125\text{s}$) before analog ISO reaches sensor base ceiling.
  - **Discrete Prime Switching Test**: Verify focal length controls switch physical camera IDs or execute exact 2× in-sensor center crops without continuous digital floating zoom factors.
  - **Two-Stage Hardware Key Sensor**: Verify simulated `KeyEvent.KEYCODE_VOLUME_DOWN` half-press engages focus/meter lock and full-press triggers capture without adjusting system audio volume.

- **Milestone 4 Test Harness (Sensitometric Metering & Ansel Adams Zone System)**:
  - **Highlight Anchor ETTR Sensor**: Ingest synthetic Bayer frames with known highlight distributions (specular sun vs textured clouds):
    - Assert Highlight-Weighted metering anchors the 99.5th percentile of textured highlights within $\pm 0.1\text{ EV}$ of `LinearResponseLimit`.
  - **Zone System Distribution Sensor**: Ingest calibrated 11-step Ansel Adams test patch (Zones 0–X) and assert the real-time histogram telemetry classifies all 11 zones with zero quantization drift.

- **Milestone 5 Test Harness (Filmstrip Culling, Instant Export & P2P Sync)**:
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
