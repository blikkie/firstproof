# Tech Spec: Wave 7 — Incremental macOS Adoption of Shared Core & Linux UX Backports

- **Status**: Approved — Slice 7A In Progress
- **Tracking**: GitHub Issue [`#5`](https://github.com/blikkie/firstproof/issues/5) (Parent: Epic 18 [`#1`](https://github.com/blikkie/firstproof/issues/1))
- **Related ADRs**: [ADR-0002](../adr/0002-linear-rec2020-working-gamut-and-terminal-rgb-encoding.md), [ADR-0003](../adr/0003-canonical-wgsl-naga-transpilation.md), [ADR-0005](../adr/0005-xmp-sidecars-archival-truth-sqlite-ephemeral-index.md), [ADR-0008](../adr/0008-modular-catalog-and-observable-domain-stores.md), [ADR-0009](../adr/0009-native-linux-gtk4-and-shared-app-core.md)
- **Related Spec**: [`docs/specs/native_linux_and_cross_desktop_architecture.md`](native_linux_and_cross_desktop_architecture.md)

---

## 1. Scope & Non-Goals

### In Scope
1. Incrementally migrate `FirstProofApp` (macOS SwiftUI / Metal) onto shared Rust primitives already adopted by `firstproof-linux`:
   - Canonical 368-byte `ShaderUniformsRaw` packing (`pack_edit_uniforms_bytes`)
   - Normalized `[0.0, 1.0]` develop slider descriptors from `firstproof-engine/src/schema.rs`
   - `firstproof-app-core` controllers: `ViewportController`, `DarkroomSession`, `LibrarySession`, and `darkroom_math`
2. Backport the 10 Linux-first UX improvements listed in Issue `#5`:
   - Clean flat matte sliders (replacing the beveled aluminum knob)
   - Anchored pinch-to-zoom & clamped pan
   - Display-scale double-click zoom (`200%` Retina / `100%` non-Retina)
   - All-channel ghost tone curves
   - Copy/Paste Edits
   - Live sidebar search
   - Grid tile-size slider
   - Built-in Smart Albums
   - Native Print & `Save as PDF...`
   - Batch export Lensfun & As-Shot WB resolution
3. Retire redundant legacy FFI wrappers once `FirstProofApp` no longer calls them.
4. Close with a **post-migration centralization & Linux parity scan** to identify any remaining OS-agnostic macOS logic that should move into `firstproof-core` / `firstproof-app-core` (and file tracked follow-up issues under `#1` for any Linux gaps).

### Non-Goals
- Changing color science formulas, AgX tone mapping, or canonical WGSL shader math.
- Reworking `firstproof-linux` UI during macOS slices (deferred until the post-migration scan identifies concrete follow-ups).
- Android adoption of `firstproof-app-core` (tracked separately under Wave 6 `#4`).

---

## 2. Architectural Invariants & Key Decisions

### 2.1 Single-Library UniFFI Packaging (`firstproof-core` re-export)
`FirstProofBridge/Package.swift` currently links a single static archive (`libfirstproof_core.a`). Rather than shipping a second `firstproof_app_core` staticlib and duplicating `firstproof-engine` symbols:
- Add `firstproof-app-core = { path = "../firstproof-app-core", features = ["uniffi"] }` to `firstproof-core/Cargo.toml`.
- Expose thin `#[derive(uniffi::Object)]` stateful handles (`ViewportControllerHandle`, `DarkroomSessionHandle`, `LibrarySessionHandle`, each wrapping `Mutex<T>`) plus pure `darkroom_math` exports in a new `firstproof-core/src/ffi/app_core.rs` module.
- `firstproof-app-core` remains zero-SQLite, zero-`std::fs`, and WASM-clean; `FirstProofBridge/Package.swift`, `Makefile`, and Android JNI packaging require zero structural linker changes.

### 2.2 File-Size Ratchets & Clean Ownership Cutover
Key legacy Swift files currently sit at or near `scripts/anti_slop_sensor.py` shrink-only ceilings:
- `AppViewModel.swift` (`1087` lines)
- `AppViewModel+Catalog.swift` (`1064` lines)
- `AppViewModel+Editor.swift` (`1125` lines)
- `AppViewModel+Selection.swift` (`705` lines)

Every slice must **shrink or hold flat** each touched legacy file by deleting superseded Swift state/logic in the same commit rather than carrying dual implementations. New focused components (such as print orchestration) live in small standalone files (`<= 550` lines).

### 2.3 Zero-Shim & Platform Invariants
- Statically invoke `FirstProofBridge` directly; never add fallback shims or swallow UniFFI errors with `try?`.
- Preserve **Linear Rec.2020** working gamut, terminal RGB display conversion, and **SDR default** (`isHdrEnabled = false`).
- Keep `ShaderUniforms` strictly aligned at `92 × 4 = 368` bytes (`23 × 16`, std140/WGSL).
- Maintain stationary full-canvas gesture containers (no `DragGesture` on moving child views) and keyboard first-responder shielding for single-key shortcuts.

### 2.4 Hard-Cutover Rules (Anti-Lava-Layer Invariants)
To avoid carrying parallel Swift and Rust abstractions across slices, every slice must delete the superseded Swift layer in the same commit:
1. **No `EditSliderType` or `TemperatureSliderRow` (7A)**: Delete `EditSliderType`, `AdjustmentDescriptor.formatValue`, and `TemperatureSliderRow`; drive `AppViewModel`, `SliderRow`, and Inspector workspaces directly from `FirstProofBridge.AdjustmentId` and `schema.rs` (including mired Kelvin scaling).
2. **No Swift `ShaderUniforms` Copy (7A)**: Delete `ShaderUniforms.defaultUniforms` (which carried a stale `edrEnabled = 1` default) and `var uniforms = ShaderUniforms()`; upload the canonical 368-byte `[UInt8]` buffer from `packEditUniformsBytes` directly to Metal.
3. **Retire `UndoHistoryManager.swift` Instead of Wrapping It (7B–7C)**: Delete `PhotoEditHistory` in 7B (read directly from `DarkroomSessionHandle`) and delete catalog undo / remove `UndoHistoryManager.swift` completely in 7C (read directly from `LibrarySessionHandle`).
4. **No Dual Catalog/Selection Truth (7C)**: Make `LibrarySessionHandle` the sole owner of visible paths, selection, filters, sidebar counts, and `Rejects` guardrails, with `AppViewModel` keeping only a thin `[String: PhotoRecord]` lookup map and `@Observable` revision trigger.

---

## 3. Data Model, Serialization & Cutover Map

No XMP schema, SQLite schema, or serialized enum discriminants change during Wave 7.

| Subsystem | Current macOS Owner | Target Shared Owner | Swift Code Removed / Shrunk |
| :--- | :--- | :--- | :--- |
| Shader Uniform Packing | `MetalRenderer+Uniforms.swift` (269L) | `firstproof_core::pack_edit_uniforms_bytes` (`ShaderUniformsRaw`) | Manual field-by-field packing and enum switches (~200L) |
| Slider Ranges & Formatting | Hardcoded ranges in `SliderRow.swift` / Inspector views | `firstproof_engine::schema` (`get_all_slider_specs`, `slider_norm_to_value`, `slider_value_to_norm`, `slider_format_value`) | Hardcoded slider bounds, custom curve math, bevel knob styling |
| Viewport Zoom / Pan / Crop | `MetalCanvasView.swift` (530L) & `CropOverlayView.swift` (601L) | `ViewportControllerHandle` (`firstproof-app-core`) | Duplicated zoom/pan clamping and crop hit-testing math |
| Scrub / Undo / Edit Recipes | `AppViewModel+Editor.swift` (1125L) & `UndoHistoryManager.swift` | `DarkroomSessionHandle` (`firstproof-app-core`) | Duplicate scrub coalescing, undo stack bounds, recipe copy/paste logic |
| Library Filtering & Selection | `AppViewModel+Catalog.swift` (1064L), `+Selection.swift` (705L), `+Trash.swift` | `LibrarySessionHandle` (`firstproof-app-core`) | In-Swift filter predicates, sidebar badge scans, selection/reject guardrails |
| Print Fit & PDF Naming | None on macOS | `firstproof_app_core::darkroom_math` (`compute_print_fit_rect`, `suggest_print_pdf_basename`, `ensure_pdf_extension`) | New thin `PrintService.swift` over `NSPrintOperation` |

---

## 4. Phased Slice Sequencing (Small Isolated Commits)

Each slice lands as its own verified, reviewable commit gated by `ci-macos.yml`, local `uniffi-bindgen`, `./scripts/check.sh`, and `firstproof-code-review`.

### Slice 7A — Canonical `ShaderUniformsRaw` + Schema-Driven Flat Matte Sliders
*Zero new Rust FFI required — all functions are already exported in `firstproof-core/src/ffi/develop.rs`.*
1. Replace manual uniform packing in `FirstProofApp/Sources/Metal/MetalRenderer+Uniforms.swift` (target `~70` lines) with `FirstProofBridge.packEditUniformsBytes(edits:params:)` copied directly into `uniforms` (guarded by a unit test asserting `MemoryLayout<ShaderUniforms>.size == 368` and `bytes.count == 368`).
2. Update `FirstProofApp/Sources/Views/Components/SliderRow.swift` and Inspector workspaces (`DevelopWorkspaceView`, `EmulsionWorkspaceView`, `DetailWorkspaceView`, `OpticsGeometryWorkspaceView`) to drive slider bounds, normalized `[0.0, 1.0]` positions, reset values, and formatted readouts from `getAllSliderSpecs()` / `sliderNormToValue` / `sliderValueToNorm` / `sliderFormatValue`.
3. Backport the Linux flat matte slider aesthetic (matching `firstproof-linux/ui/style.css`):
   - `3px` recessed flat trough (`#323232`) with no border/drop shadow
   - Flat active fill (`#8c8c8c`) from origin (left or center detent for bipolar sliders)
   - `12×12px` flat matte thumb (`#dcdcdc`) with `1px` `#181818` border and zero drop shadow or specular bevel.
   - Preserve double-click reset and `Esc` drag cancellation.

### Slice 7B — `firstproof-app-core` UniFFI Bridge, Viewport & Darkroom Instruments
1. Add `firstproof-app-core` (`features = ["uniffi"]`) to `firstproof-core/Cargo.toml` and create `firstproof-core/src/ffi/app_core.rs` exposing `ViewportControllerHandle`, `DarkroomSessionHandle`, and `darkroom_math` helpers. Regenerate Swift/Kotlin bridges.
2. Adopt `ViewportControllerHandle` in `MetalCanvasView.swift` / `CropOverlayView.swift`:
   - Backport **anchored pinch-to-zoom & clamped pan** (keeping the focal pixel under the cursor/gesture).
   - Backport **display-scale double-click zoom** (`200%` on Retina `backingScaleFactor == 2`, `100%` on non-Retina).
3. Adopt `DarkroomSessionHandle` in `UndoHistoryManager.swift` / `AppViewModel+Editor.swift`:
   - Backport **Copy/Paste Edits** (`Cmd+Shift+C` / `Cmd+Shift+V`) preserving target crop/geometry per `copy_paste_recipe_preserves_target_geometry`.
4. Backport **all-channel ghost tone curves** in `ToneCurveView.swift` (render inactive Master / R / G / B curves as subtle muted reference paths behind the active channel).

### Slice 7C — Library, Grid & Sidebar (`LibrarySession` + UX Backports)
1. Add `LibrarySessionHandle` to `firstproof-core/src/ffi/app_core.rs` and regenerate bridges.
2. Route filtering, sorting, sidebar badge counts, selection/bulk-selection, and `Rejects` trash guardrails in `AppViewModel+Catalog.swift`, `AppViewModel+Selection.swift`, and `AppViewModel+Trash.swift` through `LibrarySessionHandle`, removing duplicated Swift state transitions.
3. Backport **live sidebar search** (filtering scopes/photos incrementally while shielding single-key shortcuts inside the search field).
4. Backport **Grid tile-size slider** in the contact sheet toolbar (persisted via `CatalogPreferencesStore`).
5. Backport **Built-in Smart Albums** using `firstproof_engine::catalog::builtin_smart_albums`.

### Slice 7D — Archival Output Parity (Print & Batch Export)
1. Add a focused `PrintService.swift` (`File -> Print...`, `Cmd+P`) backed by `NSPrintOperation` and `firstproof_app_core::darkroom_math` (`compute_print_fit_rect`, `suggest_print_pdf_basename`, `ensure_pdf_extension`), supporting native print and **Save as PDF...**.
2. Backport **Batch Export Lensfun & As-Shot WB resolution** in `BatchExportController.swift` / `ExportSheetView.swift` so batch-exported photos resolve per-photo lens correction coefficients and native As-Shot WB identically to single-photo export and Linux batch export.

### Slice 7E — Legacy FFI Retirement
1. Audit `firstproof-core/src/ffi/` for functions superseded by Slices 7A–7D that are no longer referenced by `FirstProofApp`, `android/`, or `firstproof-linux/`.
2. Remove redundant wrappers, regenerate Swift and Kotlin bindings, and confirm green CI across macOS, Rust, and anti-slop sensors.

### Slice 7F — Post-Migration Centralization & Linux Parity Scan
1. After Wave 7 lands on macOS, perform a systematic audit comparing `FirstProofApp/Sources/` against `firstproof-linux/src/`, `firstproof-core/src/`, and `firstproof-app-core/src/` covering:
   - Services (trash orchestration, import workflows, media detection, lookahead preload, thumbnail migration, DNG conversion, duplicate culling)
   - ViewModel workflows and edge-case invariants
   - Missing Linux UI wiring (e.g., Story 5.9 `consolidate_duplicates` toggle, `gio::File::trash`, guarded `Rejects` trashing)
2. Produce a concise gap report and file tracked GitHub sub-issues under Epic 18 (`#1`) before starting Wave 8 (`#6`) or further Linux feature work.

---

## 5. Verification Plan

### Automated Sensors (Every Slice)
- **Fast Inner Loop**:
  - `cargo test -p firstproof-core --lib` (and targeted `--test` suites)
  - `cargo test -p firstproof-app-core`
  - `swift build --package-path FirstProofApp && swift test --package-path FirstProofApp`
  - `make anti-slop` (enforces file-size ratchets and zero-shim invariants)
- **Pre-Commit Outer Loop (Once per Slice)**:
  - `./scripts/check.sh`
  - Fresh `firstproof-code-review` subagent evaluating all 7 pillars
  - Confirm CI tracks (`ci-macos.yml`, `ci-linux.yml`) after push.

### Targeted Automated Parity Tests to Add
- **7A**: `ShaderUniforms` 368-byte layout & `packEditUniformsBytes` parity test in `FirstProofAppTests`; normalized slider round-trip test against `getAllSliderSpecs()`.
- **7B**: Retina vs. non-Retina double-click zoom target test, anchored pinch/pan clamping test, Copy/Paste Edits geometry-preservation test.
- **7C**: Built-in Smart Albums population test, live sidebar search shielding test, and `LibrarySessionHandle` parity assertions mirroring `DiskReclamationTests.swift` / `SmartAlbumTests`.
- **7D**: Batch export per-photo Lensfun & As-Shot WB resolution test; print fit-rect orientation & PDF basename test.

### Manual Perceptual Checks
- **7A**: Compare Develop/Emulsion/Detail/Optics rendering before and after `packEditUniformsBytes` (especially exposure, curves, crop, lens/TCA/vignetting, grain, soft proof); verify flat matte slider feel, bipolar center ticks, double-click reset, and `Esc` cancel.
- **7B**: Test pinch-to-zoom anchoring over a high-contrast detail edge, pan bounds at fit/100%/200%, double-click zoom on Retina & external non-Retina displays, ghost curves across Master/R/G/B, and `Cmd+Shift+C`/`V`.
- **7C**: Verify live sidebar search does not fire single-key culling shortcuts, Grid tile-size slider smoothly resizes thumbnails and persists across relaunch, and Built-in Smart Albums appear cleanly per scope.
- **7D**: Verify `Cmd+P` prints and saves a properly fitted PDF with suggested filename, and batch export matches single-photo export for mixed-camera RAWs.

---

## 6. Approved Architecture Decisions

1. **Single-library UniFFI packaging**: Expose `firstproof-app-core` handles through `firstproof-core/src/ffi/app_core.rs` rather than creating a second `firstproof_app_core` staticlib (zero linker/packaging churn, single `FirstProofBridge` module).
2. **Hard-cutover retirement of `UndoHistoryManager.swift`**: Delete `PhotoEditHistory` in 7B (moving directly to `DarkroomSessionHandle`) and retire the remaining catalog undo + `UndoHistoryManager.swift` in 7C (moving directly to `LibrarySessionHandle`) rather than maintaining a wrapper layer.
3. **Slice sequence (`7A → 7B → 7C → 7D → 7E → 7F`)**: Start with `7A` (lowest risk, zero new FFI, immediately validates the canonical uniform buffer and flat matte sliders) and run the centralization/Linux parity scan (`7F`) right after macOS completes migration.
