---
name: firstproof-add-develop-adjustment
description: >-
  Guide for adding or modifying a develop adjustment (sliders, curves, toggles) across the 6-layer First Proof architecture: Rust core EditSettings, UniFFI bridge, Metal shader uniforms, AppViewModel state, Inspector UI, and export pipeline parity.
---

# Adding a Develop Adjustment across the 6 Layers of First Proof

Whenever adding a new image adjustment (e.g., Tone Curves, Color Grading, Optics, Grain) or modifying existing adjustment parameters, follow this systematic 6-layer workflow.

---

## Layer 1: Rust Core `EditSettings` Record

1. In `firstproof-core/src/lib.rs`:
   Add the new field to `pub struct EditSettings`:

   ```rust
   pub struct EditSettings {
       // ... existing fields ...
       pub my_parameter: f32,
   }
   ```

2. Update default factory:

   ```rust
   impl Default for EditSettings { ... }
   ```

3. Update `export.rs` CPU processing pipeline so offline full-resolution JPEG export applies the exact same math as the GPU viewport preview.

---

## Layer 2: Metal Shaders & Uniform Layout

1. In `FirstProofApp/Sources/Shaders/ShaderTypes.h`:
   Add the matching member to `struct Uniforms`:

   ```objc
   struct Uniforms {
       // ... existing uniforms ...
       float myParameter;
   };
   ```

   *(Ensure 4-byte / 16-byte SIMD alignment rules in Metal C headers)*.
2. In `FirstProofApp/Sources/Shaders/Shaders.metal`:
   Implement the color or tone transformation in the fragment shader:

   ```metal
   half3 processed = applyMyAdjustment(color, uniforms.myParameter);
   ```

3. In `FirstProofApp/Sources/Metal/MetalRenderer.swift`:
   Populate `uniforms.myParameter = edits.myParameter`.

---

## Layer 3: Regenerate UniFFI Bridges (macOS Swift & Android Kotlin)

For macOS Swift bindings:

```bash
make build-bridge
```

For Android Kotlin bindings (and host `.so` for JVM JNA tests):

```bash
make build-android-bridge
```

*(Never read the generated `firstproof_core.swift`, `firstproof_engine.swift`, `firstproof_core.kt`, or `firstproof_engine.kt` files—inspect `firstproof-core/src/lib.rs` and `firstproof-engine/src/lib.rs` directly.)*

## Layer 3b: Android Uniform Packer, ViewModel & Compose Decks

1. In `android/app/src/main/kotlin/photo/firstproof/camera/core/darkroom/DarkroomUniformPacker.kt`:
   Pack `edits.myParameter` at the exact `std140` byte offset matching `firstproof-engine/shaders/types.wgsl` and `web/src/WebGLRenderer.ts`.
2. Regenerate canonical shaders (`make shaders`) so `android/app/src/main/assets/shaders/darkroom.frag.glsl` stays bit-for-bit synchronized.
3. In `android/app/src/main/kotlin/photo/firstproof/camera/core/capture/DefaultEditSettings.kt`:
   Ensure defaults remain delegated to `defaultEditSettings()` (or include the new field).
4. Wire the Compose control in `android/app/src/main/kotlin/photo/firstproof/camera/ui/edit/decks/` and `MainScreenViewModel.kt`.
5. Run targeted Android verification (with `BypassSandbox: true`):

   ```bash
   android/gradlew -p android testDebugUnitTest --tests "photo.firstproof.camera.core.darkroom.DarkroomGlUniformPackerTest"
   ```

---

## Layer 3c: Shared Slider Schema (`schema.rs`), `firstproof-app-core` & Linux (`firstproof-linux`)

1. In `firstproof-engine/src/schema.rs`:
   Register scalar adjustments in `AdjustmentId` and `SliderSpec` on normalized `[0.0, 1.0]` track space, and pack the uniform in `firstproof-engine/src/shader/uniforms.rs` (`ShaderUniformsRaw::pack`).
2. In `firstproof-app-core/src/darkroom.rs`:
   Expose state, scrub coalescing, and undo/reset actions on `DarkroomSession` so Linux (and Web/future frontends) consume one source of truth.
3. In `firstproof-linux`:
   `firstproof-linux/src/widgets/inspector.rs` automatically renders every scalar slider registered in `all_slider_specs()` on `[0.0, 1.0]` bounds (never hardcode slider ranges in GTK code; only custom interactive widgets such as curves or color wheels live in `firstproof-linux/src/widgets/`).

---

## Layer 4: `AppViewModel` State & Value Semantics

1. In `FirstProofApp/Sources/ViewModels/AppViewModel.swift`:
   Add published property:

   ```swift
   public var myParameter: Float = 0.0
   ```

2. In `FirstProofApp/Sources/ViewModels/AppViewModel+Editor.swift`:
   - Update `currentEdits`: pass `self.myParameter`.
   - Update `applyEdits(_:)`: assign `self.myParameter = edits.myParameter`.
   - Update `EditSettings.defaultIdentity`.
   - Update `handleSliderEditing(_:slider:)`: add human-readable action label (e.g. `"My Param (\(Int(myParameter)))"`).
   - Update `resetSlider(_:)`: reset to default value.

---

## Layer 5: Inspector Sidebar UI Component

1. In the relevant workspace view (e.g. `LightWorkspaceView.swift`, `ColorWorkspaceView.swift`, or `DetailWorkspaceView.swift`):

   ```swift
   SliderRow(
       label: "My Param",
       value: $viewModel.myParameter,
       range: -100.0...100.0,
       format: "%.0f",
       onReset: { viewModel.resetSlider(.myParameter) },
       onEditingChanged: { viewModel.handleSliderEditing($0, slider: .myParameter) }
   )
   ```

---

## Layer 6: Verification & Dual-Engine Parity

1. Add a test in `firstproof-core/tests/integration/camera_profiles_parity.rs` or `agx_shader_parity.rs` comparing the output of the Rust CPU function against known benchmark values.
2. Run:

   ```bash
   cargo test --manifest-path firstproof-core/Cargo.toml
   cargo test -p firstproof-app-core
   LIBGL_ALWAYS_SOFTWARE=1 cargo test -p firstproof-linux
   swift build --package-path FirstProofApp
   ```
