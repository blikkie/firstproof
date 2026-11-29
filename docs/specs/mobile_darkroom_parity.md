# Tech Spec: Mobile Darkroom Feature Parity (Android <-> Web / macOS)

## Status: Completed (Increments 0–7)
**Scope**: `android/`, `firstproof-engine/shaders/`, `firstproof-core/src/bin/cli.rs`
**Related ADRs**:
- [ADR-0002](../adr/0002-linear-rec2020-working-gamut-and-terminal-rgb-encoding.md) (Linear Rec.2020 Gamut & Terminal RGB)
- [ADR-0003](../adr/0003-canonical-wgsl-naga-transpilation.md) (Canonical WGSL Naga Transpilation)
- [ADR-0004](../adr/0004-dual-domain-performance-asymmetry.md) (Dual-Domain Performance Asymmetry)
- [ADR-0005](../adr/0005-xmp-sidecars-archival-truth-sqlite-ephemeral-index.md) (XMP Sidecars as Archival Truth)

---

## 1. Executive Summary & Root Causes of Current Divergence

The initial Android Milestone 5 mobile darkroom landed filmstrip culling, `.xmp` sidecar sync, metadata editing, Android `FileProvider` share plumbing, and a first OpenGL ES 3.0 canvas. However, auditing the Android darkroom against the Web (`web/`) and macOS (`FirstProofApp/`) darkrooms alongside live captures on the Pixel 11 Pro identified structural divergences:

1. **Shared Camera & Darkroom State (Portrait Rotation Accumulation)**:
   `MainScreenViewModel.kt` stores both Camera shooting presets and Darkroom photo edits inside a single `AppUiState.activeEdits`. Loading a portrait photo (`rotation = 90`) into the Darkroom leaves `activeEdits.rotation == 90`; returning to Camera and taking a new portrait photo adds another `+90` in `ProofStorageService.kt` (`0 -> 90 -> 180 -> 270`), turning subsequent portrait captures upside down and leaking darkroom slider/stock changes into new camera captures.
2. **Wrong Shader Pipeline (`viewfinder.wgsl` vs. Canonical `darkroom.wgsl`)**:
   To bypass the JVM 65,535-byte UTF-8 string-constant limit on Kotlin `const val` literals, `compile_to_android_darkroom_kotlin()` reused `viewfinder.wgsl` (`ViewfinderUniforms`, 48 bytes) instead of `darkroom.wgsl` (`ShaderUniforms`, 368 bytes, 92 fields). Under `agxMode == 0`, only `exposureEv` and `contrastGain` execute on GPU; Temperature, Tint, Highlights, Shadows, Whites, Blacks, Vibrance, Saturation, Deep Blue, Foliage, Split Toning, Tone Curves, Detail, and Lensfun Optical Corrections do nothing on GPU.
3. **Film Category Tab & `emulsionExposure` Trap**:
   The Darkroom opens on `EditCategory.FILM`, whose primary slider is Push/Pull Exposure (`emulsionExposure`), not `exposure`. Under `agxMode == 0`, `viewfinder.wgsl` skips `applyRecordingEmulsion()` entirely, and `DarkroomCanvas.kt` only re-renders via CPU on `emulsionArchetype` or `printMedia` changes—leaving the user's first visible slider unresponsive.
4. **Baked 8-Bit sRGB Texture Input Instead of Binned Linear Rec.2020 RAW**:
   `DarkroomCanvas.kt` decodes the already tone-mapped `RAW-01.COVER.jpg` and triggers heavy CPU `exportPhoto()` re-renders on stock/media changes, violating ADR-0002 and ADR-0004. Meanwhile, `firstproof-core` already exposes `decodeRawPreviewBinned(path)` over UniFFI, returning a 10–15 ms 2x2 Bayer binned Linear Rec.2020 half-float (`RGBA16F`) buffer.
5. **GLES 3.0 PowerVR & Compose Lifecycle Hazards**:
   On PowerVR (`ro.hardware.egl = powervr`), `DarkroomGlRenderer.kt` lacks UBO size/error verification, omits `GLSurfaceView.onResume()` / `onPause()` lifecycle bindings, retains stale `currentLoadedBitmap` identity across EGL context recreation, and applies zoom twice (`uZoomScale` in vertex + `loupeZoom` in fragment). Additionally, background `COVER.jpg` completion calls `refreshCullingItems`, which reloads XMP from disk and can overwrite active edits.
6. **Stale Share Output**:
   `ProofShareService.resolveOrRenderProofJpeg()` returns the original `RAW-01.COVER.jpg` whenever present, ignoring all darkroom edits made after capture.

---

## 2. Architectural Invariants

1. **Camera vs. Darkroom State Isolation**:
   Camera shooting presets (`cameraEmulsion`, `cameraRemjet`, `cameraPrintMedia`, `cameraLensCorrection`) live separately from the active Darkroom photo's `EditSettings` and as-shot metadata (`darkroomAsShotTemp`, `darkroomAsShotTint`). Capture always constructs fresh `EditSettings` with `rotation = 0` so EXIF sensor orientation is applied once.
2. **Canonical `darkroom.wgsl` Delivered via Android Assets (ADR-0003)**:
   Transpile `canonical_wgsl()` (368-byte `ShaderUniforms`, 92 fields, 6 samplers) via `firstproof-cli shaders` directly into `android/app/src/main/assets/shaders/darkroom.frag.glsl` and verify it under `--check`. Keep `viewfinder.wgsl` scoped strictly to live Camera2 OES preview (remove the temporary `agxMode == 0` darkroom branch).
3. **Linear Rec.2020 `RGBA16F` Binned RAW Intake (ADR-0002 & ADR-0004)**:
   RAW frames stream into UniFFI `decodeRawPreviewBinned(dngPath)` (10–15 ms) and upload to OpenGL ES 3.0 via `GLES30.glTexImage2D(..., GL_RGBA16F, w, h, 0, GL_RGBA, GL_HALF_FLOAT, buf)` with `isLinearRaw = 1`. Non-RAW images fall back cleanly to sRGB `Bitmap` (`isLinearRaw = 0`). CPU `exportPhoto()` is never called for interactive viewport scrubbing.
4. **Honest Share & Export Parity**:
   `ProofShareService` renders the active `EditSettings` from the master DNG using `exportPhoto()` / `exportBatchPhotos()`, keyed in cache by `editsCacheSignature(edits)` so re-sharing identical edits is instant while any edit change invalidates the cached JPEG.
5. **Shared Rust Core Reuse Over Reimplementation**:
   Delegate math, schemas, LUTs, and optical lookups to functions already exported via UniFFI in `firstproof-core/src/lib.rs`: `decodeRawPreviewBinned`, `computeEvHistogramActive`, `evaluateAllCurvesLut`, `computeAutoAdjustments`, `computeAutoWhiteBalance`, `calculateWhiteBalanceFromSample`, `getWhiteBalancePresetValues`, `calculateTargetCropRatio`, `decodeExifOrientation`, `editsHasModifications`, `editsCacheSignature`, `FirstProofLensfun`, and `exportPhoto`.

---

## 3. Porting Contract Matrix (1:1 Reference Mapping)

| Subsystem | Reference (`WebGLRenderer.ts` / `MetalRenderer.swift` / `firstproof-core`) | Android Darkroom Equivalent | Behavioral Parity Guarantee |
| :--- | :--- | :--- | :--- |
| **Fragment Shader** | `canonical_wgsl()` -> `GeneratedGLSL.ts` (368 B UBO, 6 samplers) | `canonical_wgsl()` -> `android/app/src/main/assets/shaders/darkroom.frag.glsl` loaded by `DarkroomShader.kt` | Exact bit-level shader parity across macOS, Web, and Android without JVM 64 KB string limits |
| **Texture Intake** | `WasmBridge.decodeRawLinear()` -> `gl.texImage2D(GL_RGBA16F, GL_HALF_FLOAT)` (`isLinearRaw = 1`) | UniFFI `decodeRawPreviewBinned()` -> `GLES30.glTexImage2D(GL_RGBA16F, GL_HALF_FLOAT)` (`isLinearRaw = 1`) | 10–15 ms Linear Rec.2020 wide-gamut input; zero baked camera-JPEG flashing |
| **Uniform Packing** | 92-field `std140` buffer in `WebGLRenderer.render()` (368 B) | Pure Kotlin `DarkroomUniformPacker` (368 B `ByteBuffer`, little-endian `std140`) | Identical field offsets for Exposure, WB, Tone, Color, Emulsion, Print Media, Curves, Grain, Optics |
| **Quad Rotation & Fit** | `MetalRenderer.calculateQuadUVs()` & `computeFitScale(rotation, crop, cropModeActive)` | Ported pure helper in `DarkroomGlRenderer.kt` (`calculateQuadUVs`, `computeFitScale`) | Portrait DNGs display upright directly from `EditSettings.rotation` with zero double-rotation |
| **LUT / Curve Units** | Units `2` (`u_curve_master_lut`), `3` (`u_curve_rgb_lut`), `1`/`4`/`5` identity textures | Bound identity textures on units `1..5`; live 256-entry uploads to `TEXTURE2` / `TEXTURE3` | Prevents uninitialized sampler reads on PowerVR GPUs |
| **EV Histogram** | `WasmBridge` EV histogram -> `HistogramWidget` (`-8`..`+4 EV`, Floor/AgX/Clip) | UniFFI `computeEvHistogramActive(...)` -> `DarkroomHistogramBar.kt` + Zebra toggle | Reads same binned `ACTIVE_HISTOGRAM_BUFFER` populated by `decodeRawPreviewBinned` |
| **Crop & Straighten** | `CropController.ts` + `calculate_target_crop_ratio` (stationary gesture surface) | `CropOverlay.kt` + UniFFI `calculateTargetCropRatio()` (full-canvas Compose pointer surface) | Corner L-brackets, edge capsules, rule-of-thirds, portrait aspect flip, `-45..+45 deg` straighten |
| **Lens Corrections** | `lensfun.json` -> `WasmBridge.resolveLensCoefficients` -> UBO fields | Bundled `assets/lensfun.json` -> UniFFI `FirstProofLensfun` -> UBO fields | Identical Brown-Conrady / PTLens distortion, TCA, and radial vignetting math |
| **Export & Share** | `ExportModal.ts` -> `exportRaw` (JPEG/TIFF, sRGB/P3, size, Standard/Archival) | `ProofShareService.kt` + Export bottom sheet (`editsCacheSignature` keyed) | Shared files always match current darkroom edits at full optical quality |

### PowerVR (`ro.hardware.egl = powervr`) & Lifecycle Constraints
- On `onSurfaceCreated`, check and log `glGetError()`, verify `glGetUniformBlockIndex(programId, "ShaderUniforms_block_0Fragment") != GL_INVALID_INDEX`, and verify `GL_UNIFORM_BLOCK_DATA_SIZE == 368`.
- Reset `currentLoadedBitmap` and cached raw buffer upload tracking in `onSurfaceCreated` so EGL context loss never leaves stale references that skip re-upload.
- Bind `AgxDarkroomSurfaceView.onResume()` / `onPause()` to Android lifecycle events via `DisposableEffect(LocalLifecycleOwner.current)`.
- Fix double-zoom: apply viewport zoom/pan strictly through vertex uniforms `uFitScale`, `uZoomScale`, and `uPanOffset` (matching `WebGLRenderer.ts`).

---

## 4. Incremental Execution Tracker

- `[x]` **Increment 0**: Decouple Camera Shooting Presets from Darkroom Photo Edits *(Fixes upside-down portrait captures & edit leakage)*
- `[x]` **Increment 1**: Canonical `darkroom.wgsl` Asset Pipeline for Android *(Restores ADR-0003)*
- `[x]` **Increment 2**: Linear Rec.2020 `RGBA16F` GPU Renderer & Binned RAW Intake *(Fixes Exposure, Push/Pull, Tone, Color, Emulsion, and Print sliders at 60 FPS)*
- `[x]` **Increment 3**: Honest Export & Instant Share Sheet Parity *(Fixes stale `COVER.jpg` shares; adds format/quality sheet)*
- `[x]` **Increment 4**: Develop, Emulsion, Print & Detail Inspector Controls Parity *(WB presets, Auto WB/Tone, Split Toning, Original Peek, Reset, 12 stocks, Grain, Enlarger Filters, Detail)*
- `[x]` **Increment 5**: Interactive Tone Curves & Live Sensitometric EV Histogram *(4-channel curve LUTs & EV histogram with Clipping Zebra overlay)*
- `[x]` **Increment 6**: Interactive Crop, Straighten & Rotate/Flip Overlay *(90 deg CCW/CW, H/V flip, stationary display-space crop overlay)*
- `[x]` **Increment 7**: Optical Lens Corrections (Lensfun) & Filmstrip/Metadata Polish *(Bundled Lensfun, thumbnail invalidation/badges, remove Pixel fallback strings)*

---

## 5. Increment Details & Verification Gates

### Increment 0 — Decouple Camera Shooting Presets from Darkroom Photo Edits
- **Goal**: Guarantee Camera shooting presets never mutate from Darkroom state, eliminating `+90 deg` portrait rotation accumulation and background export edit overwrites.
- **Files**:
  - `android/app/src/main/kotlin/photo/firstproof/camera/ui/main/MainScreenViewModel.kt`
  - `android/app/src/main/kotlin/photo/firstproof/camera/ui/camera/CameraView.kt`
  - `android/app/src/main/kotlin/photo/firstproof/camera/ui/edit/EditView.kt`
  - `android/app/src/test/kotlin/photo/firstproof/camera/ui/main/MainScreenViewModelTest.kt`
- **Changes**:
  - Separate `AppUiState` camera preset fields (`cameraEmulsion`, `cameraRemjet`, `cameraPrintMedia`, `cameraLensCorrection`) from active darkroom state (`darkroomEdits`, `darkroomAsShotTemp`, `darkroomAsShotTint`).
  - Update `triggerShutter()` to construct fresh `DefaultEditSettings.create(...)` from camera presets with `rotation = 0`, so `ProofStorageService` applies device EXIF orientation exactly once.
  - Ensure background companion export completion (`refreshCullingItems`) updates `CullingItem` file references without overwriting unsaved `darkroomEdits` when editing the same `stem`.
- **Verification**:
  - `./gradlew testDebugUnitTest` asserting 3 consecutive portrait captures all persist `rotation = 90` and darkroom edits never alter camera presets.
  - Live test on Pixel 11 Pro: take 3 portrait captures in a row and confirm all 3 `.xmp` sidecars record `<pm:rotation>90</pm:rotation>` and render upright.

### Increment 1 — Canonical `darkroom.wgsl` Asset Pipeline for Android *(Completed)*
- **Goal**: Restore canonical `darkroom.wgsl` as single source of truth on Android via generated GLSL asset file, removing the `viewfinder.wgsl` darkroom overload.
- **Files**:
  - `firstproof-engine/src/shader/mod.rs`
  - `firstproof-core/src/bin/cli.rs`
  - `firstproof-engine/shaders/viewfinder.wgsl`
  - `android/app/src/main/assets/shaders/darkroom.frag.glsl` *(generated)*
  - `android/app/src/main/kotlin/photo/firstproof/camera/core/darkroom/DarkroomShader.kt`
  - `android/app/src/main/kotlin/photo/firstproof/camera/core/viewfinder/ViewfinderShader.kt` *(regenerated)*
- **Changes**:
  - Transpile `canonical_wgsl()` to desktop/mobile GLSL ES 300 in `android/app/src/main/assets/shaders/darkroom.frag.glsl` inside `firstproof-cli shaders` and validate in `--check` mode.
  - Slim `DarkroomShader.kt` into a thin asset loader paired with `SHADER_UNIFORM_BLOCK_NAME = "ShaderUniforms_block_0Fragment"`, `SHADER_UNIFORM_SIZE_BYTES = 368`, and the 6 sampler names matching `WebGLRenderer.ts`.
  - Remove the temporary `agxMode == 0` darkroom branch from `viewfinder.wgsl` and regenerate `ViewfinderShader.kt`.
- **Verification**:
  - `cargo test -p firstproof-engine` and `cargo run -p firstproof-core --bin firstproof-cli -- shaders --check`.
  - Android debug build succeeds with `assets/shaders/darkroom.frag.glsl` packaged in the APK.

### Increment 2 — Linear Rec.2020 `RGBA16F` GPU Renderer & Binned RAW Intake *(Completed)*
- **Goal**: Run the full 92-uniform canonical darkroom shader at 60 FPS over 2x2 binned Linear Rec.2020 RAW textures on the mobile GPU.
- **Files**:
  - `android/app/src/main/kotlin/photo/firstproof/camera/core/darkroom/DarkroomGlRenderer.kt`
  - `android/app/src/main/kotlin/photo/firstproof/camera/core/darkroom/AgxDarkroomSurfaceView.kt`
  - `android/app/src/main/kotlin/photo/firstproof/camera/ui/edit/DarkroomCanvas.kt`
  - `android/app/src/test/kotlin/photo/firstproof/camera/core/darkroom/DarkroomGlUniformPackerTest.kt` *(new)*
- **Changes**:
  - Stream RAW files in `DarkroomCanvas.kt` through UniFFI `decodeRawPreviewBinned(dngPath)` (10–15 ms), propagating `asShotTemperature`, `asShotTint`, and `orientation`; fall back to sRGB `Bitmap` (`isLinearRaw = 0`) for non-RAW images.
  - Upload `RawPreviewRecord.data` via `GLES30.glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA16F, w, h, 0, GL_RGBA, GL_HALF_FLOAT, buf)` with `isLinearRaw = 1`.
  - Extract a pure `DarkroomUniformPacker` packing all 92 fields (368 bytes) matching `WebGLRenderer.ts`, and bind 1D/3D identity LUT textures on units `1..5` during surface initialization.
  - Port `calculateQuadUVs(rotation, flipH, flipV)` and `computeFitScale(rotation, crop, cropModeActive)` from `MetalRenderer.swift` so rotated DNGs display upright directly from sensor orientation.
  - Eliminate double-zoom, wire `GLSurfaceView.onResume()` / `onPause()` lifecycle hooks, reset texture upload tracking on `onSurfaceCreated`, log PowerVR GL/UBO diagnostics, and remove the CPU `DarkroomPreviewRenderer` canvas re-render path.
- **Verification**:
  - Unit tests verifying 368-byte UBO offsets/packing and `calculateQuadUVs` across 0/90/180/270 deg + H/V flips.
  - Live test on Pixel 11 Pro confirming real-time 60 FPS GPU updates across **Exposure, Push/Pull Exposure, Contrast, Highlights, Shadows, Whites, Blacks, Temperature, Tint, Vibrance, Saturation, Film Stocks, and Print Media**.

### Increment 3 — Honest Export & Instant Share Sheet Parity *(Completed)*
- **Goal**: Guarantee exported and shared JPEGs/TIFFs faithfully reflect active darkroom edits and support Web Darkroom export controls.
- **Files**:
  - `android/app/src/main/kotlin/photo/firstproof/camera/core/share/ProofShareService.kt`
  - `android/app/src/main/kotlin/photo/firstproof/camera/ui/edit/sheets/EditModalSheets.kt`
  - `android/app/src/main/kotlin/photo/firstproof/camera/ui/edit/EditView.kt`
- **Changes**:
  - Update `ProofShareService` to always render active `EditSettings` from the master DNG using `exportPhoto` / `exportBatchPhotos`, keyed in cache by `editsCacheSignature(edits)`.
  - Add an Export / Share bottom sheet offering Format (`JPEG` / `16-bit TIFF`), JPEG Quality (`50..100`), Color Space (`sRGB` / `Display P3`), Dimension (`Original` / `2048` / `3840`), and Demosaic (`Standard` / `Archival`).
  - Surface a subtle progress state while export executes before launching `Intent.ACTION_SEND`.
- **Verification**:
  - Unit test verifying `ProofShareService` cache keys invalidate whenever `EditSettings` change.
  - Live share test on Pixel 11 Pro verifying shared output includes active Exposure, Monochrome/Emulsion, Print Media, and Crop/Rotation edits.

### Increment 4 — Develop, Emulsion, Print & Detail Inspector Controls Parity *(Completed)*
- **Goal**: Expose all remaining shader-backed Develop, Emulsion, Print, and Detail controls already evaluated by `darkroom.wgsl`.
- **Files**:
  - `android/app/src/main/kotlin/photo/firstproof/camera/ui/edit/decks/EditDecks.kt`
  - `android/app/src/main/kotlin/photo/firstproof/camera/ui/main/MainScreenViewModel.kt`
  - `android/app/src/main/kotlin/photo/firstproof/camera/ui/edit/EditView.kt`
- **Changes**:
  - **Develop (Tone & Color)**: Add WB Light Source Presets (`getWhiteBalancePresetValues`) + Auto WB (`computeAutoWhiteBalance`), Auto Tone (`computeAutoAdjustments`), Deep Blue & Foliage Green sliders, collapsible Split Toning (5 sliders), Reset All Edits, and press-and-hold Original Peek (`isOriginal = 1.0`).
  - **Film & Print**: Show all 12 film stocks (remove `.take(8)`), conditional Rem-Jet Backing toggle for Cinema 500T, Film Format Gate selector, Optical Grain toggle + Size/Amount sliders, B&W Enlarger Filters selector, Paper Grade & Process Depth sliders.
  - **Detail Tab**: Add `EditCategory.DETAIL` with Sharpening (Amount, Radius, Masking) and Luminance Noise Reduction sliders.
- **Verification**:
  - ViewModel unit tests for Auto WB, Auto Tone, Reset All, and Split Toning state updates.
  - Live verification of every control in the Pixel 11 Pro darkroom inspector.

### Increment 5 — Interactive Tone Curves & Live Sensitometric EV Histogram *(Completed)*
- **Goal**: Bring interactive 4-channel Tone Curves and EV Zone Histogram with Clipping Zebra telemetry to the mobile darkroom.
- **Files**:
  - `android/app/src/main/kotlin/photo/firstproof/camera/core/darkroom/ToneCurveLutPacker.kt` *(new)*
  - `android/app/src/main/kotlin/photo/firstproof/camera/ui/edit/decks/ToneCurveDeck.kt` *(new)*
  - `android/app/src/main/kotlin/photo/firstproof/camera/ui/edit/DarkroomHistogramBar.kt` *(new)*
  - `android/app/src/main/kotlin/photo/firstproof/camera/core/darkroom/DarkroomGlRenderer.kt`
  - `android/app/src/main/kotlin/photo/firstproof/camera/ui/edit/DarkroomCanvas.kt`
  - `android/app/src/main/kotlin/photo/firstproof/camera/ui/edit/EditView.kt`
  - `android/app/src/main/kotlin/photo/firstproof/camera/ui/main/MainScreenViewModel.kt`
  - `android/app/src/test/kotlin/photo/firstproof/camera/core/darkroom/ToneCurveAndHistogramTest.kt` *(new)*
- **Changes**:
  - Build a touch-friendly 4-channel (`Master` / `R` / `G` / `B`) Tone Curve control with locked square aspect ratio calling UniFFI `evaluateAllCurvesLut(curves)` and uploading 256x1 RGBA LUTs to `GL_TEXTURE2` and `GL_TEXTURE3`.
  - Add a collapsible EV Histogram strip (`-8 EV` to `+4 EV`, luminance + RGB, Floor/AgX/Clip badges, tap badge to toggle Clipping Zebra overlay `clippingOverlayActive`) powered by UniFFI `computeEvHistogramActive(...)`.
- **Verification**:
  - Unit tests verifying curve LUT packing and histogram debounce updates.
  - Live test on Pixel 11 Pro verifying smooth touch curve point add/drag/reset and highlight/shadow clipping zebras.

### Increment 6 — Interactive Crop, Straighten & Rotate/Flip Overlay *(Completed)*
- **Goal**: Match desktop and Web geometric framing controls on touchscreens using stationary full-canvas hit testing.
- **Files**:
  - `android/app/src/main/kotlin/photo/firstproof/camera/core/darkroom/CropOverlayMath.kt` *(new)*
  - `android/app/src/main/kotlin/photo/firstproof/camera/core/darkroom/DarkroomGeometry.kt`
  - `android/app/src/main/kotlin/photo/firstproof/camera/core/darkroom/AgxDarkroomSurfaceView.kt`
  - `android/app/src/main/kotlin/photo/firstproof/camera/core/darkroom/DarkroomGlRenderer.kt`
  - `android/app/src/main/kotlin/photo/firstproof/camera/core/darkroom/DarkroomGlRendererOps.kt`
  - `android/app/src/main/kotlin/photo/firstproof/camera/ui/edit/CropOverlay.kt` *(new)*
  - `android/app/src/main/kotlin/photo/firstproof/camera/ui/edit/DarkroomCanvasBadges.kt` *(new)*
  - `android/app/src/main/kotlin/photo/firstproof/camera/ui/edit/DarkroomCanvas.kt`
  - `android/app/src/main/kotlin/photo/firstproof/camera/ui/edit/EditView.kt`
  - `android/app/src/main/kotlin/photo/firstproof/camera/ui/edit/decks/CropCategoryDeck.kt`
  - `android/app/src/main/kotlin/photo/firstproof/camera/ui/main/AppUiState.kt`
  - `android/app/src/main/kotlin/photo/firstproof/camera/ui/main/DarkroomEditsReducer.kt`
  - `android/app/src/main/kotlin/photo/firstproof/camera/ui/main/MainScreenViewModel.kt`
  - `android/app/src/main/kotlin/photo/firstproof/camera/ui/main/MainScreenViewModelDarkroom.kt`
  - `android/app/src/test/kotlin/photo/firstproof/camera/core/darkroom/CropOverlayMathTest.kt` *(new)*
  - `android/app/src/test/kotlin/photo/firstproof/camera/core/darkroom/DarkroomGlUniformPackerTest.kt`
  - `android/app/src/test/kotlin/photo/firstproof/camera/ui/main/DarkroomEditsReducerTest.kt`
  - `android/app/src/test/kotlin/photo/firstproof/camera/ui/main/MainScreenViewModelTest.kt`
- **Changes**:
  - Implement 90° CCW/CW rotate buttons, Horizontal/Vertical flip toggles, aspect ratio presets (`Orig`, `Free`, `1:1`, `4:3`/`3:4`, `3:2`/`2:3`, `16:9`/`9:16`) with automatic portrait inversion via UniFFI `calculateTargetCropRatio()`, `Flip Aspect`, `-45°..+45°` straighten slider, Constrain Crop toggle, `RESET`, and `DONE`.
  - Build `CropOverlay.kt` + `CropOverlayMath.kt` following [viewport_geometry_and_gestures.md](viewport_geometry_and_gestures.md) and `.agents/skills/firstproof-subsystem-parity/SKILL.md`: stationary full-canvas touch container with `systemGestureExclusion`, 0.90x crop-mode viewport fit inset, sensor↔display UV transform across all rotations/flips, decorative corner L-brackets & edge capsules, 55% dark scrim, rule-of-thirds dashed grid, outside-crop straighten rotation with floating angle HUD, and `cropModeActive` GPU uniform propagation.
- **Verification**:
  - Unit tests for display-space aspect clamping, sensor↔display projection across all 16 rotation/flip combinations, and portrait inversion (`3:2 -> 2:3`).
  - Live touch-drag verification on both portrait (`rotation = 90`) and landscape (`rotation = 0`) DNG captures on Pixel 11 Pro (`66270DLKX005FF`).

### Increment 7 — Optical Lens Corrections (Lensfun) & Filmstrip/Metadata Polish *(Completed)*
- **Goal**: Wire hardware-accurate Lensfun calibration and resolve remaining filmstrip/metadata parity gaps.
- **Files**:
  - `android/app/build.gradle.kts` *(packages `assets/lensfun/` including `lensfun.json` into APK assets)*
  - `android/app/src/main/kotlin/photo/firstproof/camera/core/darkroom/LensfunCalibrationService.kt` *(new)*
  - `android/app/src/main/kotlin/photo/firstproof/camera/core/darkroom/DarkroomUniformPacker.kt`
  - `android/app/src/main/kotlin/photo/firstproof/camera/core/darkroom/DarkroomGlRenderer.kt`
  - `android/app/src/main/kotlin/photo/firstproof/camera/core/darkroom/DarkroomGlRendererOps.kt`
  - `android/app/src/main/kotlin/photo/firstproof/camera/core/darkroom/DarkroomThumbnailSnapshot.kt` *(new)*
  - `android/app/src/main/kotlin/photo/firstproof/camera/core/darkroom/AgxDarkroomSurfaceView.kt`
  - `android/app/src/main/kotlin/photo/firstproof/camera/core/culling/CullingItem.kt`
  - `android/app/src/main/kotlin/photo/firstproof/camera/core/culling/CullingRepository.kt`
  - `android/app/src/main/kotlin/photo/firstproof/camera/core/culling/FilmstripThumbnailCache.kt` *(new)*
  - `android/app/src/main/kotlin/photo/firstproof/camera/core/share/ProofShareService.kt`
  - `android/app/src/main/kotlin/photo/firstproof/camera/ui/main/AppUiState.kt`
  - `android/app/src/main/kotlin/photo/firstproof/camera/ui/main/DarkroomEditsReducer.kt`
  - `android/app/src/main/kotlin/photo/firstproof/camera/ui/main/MainScreenViewModel.kt`
  - `android/app/src/main/kotlin/photo/firstproof/camera/ui/main/MainScreenViewModelDarkroom.kt`
  - `android/app/src/main/kotlin/photo/firstproof/camera/ui/main/MainScreenViewModelPolish.kt` *(new)*
  - `android/app/src/main/kotlin/photo/firstproof/camera/ui/edit/DarkroomCanvas.kt`
  - `android/app/src/main/kotlin/photo/firstproof/camera/ui/edit/EditView.kt`
  - `android/app/src/main/kotlin/photo/firstproof/camera/ui/edit/FilmstripBar.kt`
  - `android/app/src/main/kotlin/photo/firstproof/camera/ui/edit/decks/OpticsCategoryDeck.kt`
  - `android/app/src/main/kotlin/photo/firstproof/camera/ui/edit/decks/MetadataCategoryDeck.kt`
  - `android/app/src/test/kotlin/photo/firstproof/camera/core/darkroom/DarkroomGlUniformPackerTest.kt`
  - `android/app/src/test/kotlin/photo/firstproof/camera/core/darkroom/LensfunCalibrationAndSnapshotTest.kt` *(new)*
  - `android/app/src/test/kotlin/photo/firstproof/camera/ui/main/DarkroomEditsReducerTest.kt`
  - `android/app/src/test/kotlin/photo/firstproof/camera/ui/edit/decks/MetadataFormatterTest.kt` *(new)*
  - `android/app/src/test/kotlin/photo/firstproof/camera/core/culling/CullingRepositoryTest.kt`
  - `android/app/src/test/kotlin/photo/firstproof/camera/core/share/ProofShareServiceTest.kt`
- **Changes**:
  - Packaged `assets/lensfun/lensfun.json` via Gradle `sourceSets`, implemented `LensfunCalibrationService` backed by UniFFI `FirstProofLensfun`, and packed Distortion (`distortionModel`, `k1..k4`), TCA (`hasTca`, `tca*`), and Vignetting (`hasVignetting`, `vignettingK1..K4`) uniforms into GPU shaders, EV histogram telemetry, and archival shares.
  - Updated `OpticsCategoryDeck.kt` to dim/disable uncalibrated Lensfun toggles cleanly (`N/A`), display Lensfun calibration telemetry, expose the Longitudinal Defringe (`0..100`) slider, and include Lensfun CC-BY-SA 3.0 attribution.
  - Added offscreen GLES 3.0 FBO snapshotter (`DarkroomThumbnailSnapshot.kt`) and dual-tier `FilmstripThumbnailCache.kt` to update filmstrip thumbnails cleanly after edits settle, plus an edited-state indicator badge (`±`) derived from UniFFI `editsHasModifications`.
  - Replaced hardcoded `"Pixel 11 Pro"` / `"6.9mm f/1.7"` fallback strings in `MetadataCategoryDeck.kt` with neutral `"Unknown Camera"` / `"—"` placeholders.
- **Verification**:
  - Full `./scripts/check.sh`, `firstproof-code-review` subagent pass, and end-to-end live walkthrough on Pixel 11 Pro.
