# Technical Specification: Thin-Shell Client Consolidation (Epic `#28`)

- **Status**: Approved — Phase 1 (`#30`) Complete, Phase 2 (`#31`) In Progress
- **Tracking**: GitHub Epic [`#28`](https://github.com/blikkie/firstproof/issues/28) — Sub-Issues [`#30`](https://github.com/blikkie/firstproof/issues/30), [`#31`](https://github.com/blikkie/firstproof/issues/31), [`#32`](https://github.com/blikkie/firstproof/issues/32), [`#27`](https://github.com/blikkie/firstproof/issues/27), [`#29`](https://github.com/blikkie/firstproof/issues/29)
- **Related ADRs**: [ADR-0002](../adr/0002-linear-rec2020-working-gamut-and-terminal-rgb-encoding.md), [ADR-0005](../adr/0005-xmp-sidecars-archival-truth-sqlite-ephemeral-index.md), [ADR-0008](../adr/0008-modular-catalog-and-observable-domain-stores.md), [ADR-0009](../adr/0009-native-linux-gtk4-and-shared-app-core.md)
- **Prior Art**: [`macos_wave7_shared_core_adoption.md`](macos_wave7_shared_core_adoption.md), [`native_linux_and_cross_desktop_architecture.md`](native_linux_and_cross_desktop_architecture.md)

*(Note: Epic `#28`'s body currently swaps the descriptions of `#29` and `#32`; this spec follows the actual issue titles and bodies on GitHub: `#32` covers `ViewportController` / `LibrarySession` / `darkroom_math` adoption on macOS, and `#29` covers shared workflow orchestration.)*

---

## 1. Scope & Motivation

Wave 7 (`#5`) established `firstproof-app-core` and moved macOS onto `ShaderUniformsRaw`, `schema.rs` sliders, `DarkroomSession`, and parts of `LibrarySession`. Significant OS-agnostic logic and two active behavioral drifts remain between `FirstProofApp` (macOS SwiftUI / Metal) and `firstproof-linux` (GTK 4):

1. **White Balance Eyedropper & Auto-WB Drift** (`#30`):
   - `darkroom.wgsl:138-159` computes RAW white-balance deltas relative to `asShotTemperature` / `asShotTint` (`tempNorm = editTemp / baseTemp`, `tintFactor = (editTint - baseTint) * 0.002`).
   - Linux (`firstproof-linux/src/widgets/inspector/controls.rs:34-120`) maps both `compute_auto_wb_for_photo` and `sample_photo_wb_at_uv` relative to camera As-Shot on RAW frames.
   - macOS (`FirstProofApp/Sources/ViewModels/AppViewModel+Editor.swift:407-436, 595-668`) writes `wb.temperature` / `wb.tint` directly without mapping relative to As-Shot, causing divergent WB results on pre-balanced RAW captures.
   - On non-RAW raster previews, macOS samples a single `1×1` sRGB pixel (vs Linux's `3×3` patch average).
2. **Debug IPC Duplication & Drift** (`#30`):
   - Both `FirstProofApp/Sources/Services/DebugIPCService.swift` (758 lines) and `firstproof-linux/src/debug_ipc/{handlers,params}.rs` hand-roll command parsing and state snapshots instead of routing through `firstproof-engine/src/command.rs`.
   - `firstproof-linux/src/debug_ipc/params.rs` omits `ChromogenicTypeC` and `SilverDyeBleach`, and duplicates `apply_edit_delta`, `apply_emulsion_params`, and `apply_print_media_params`.
   - `DebugIPCService.swift` duplicates print-media string parsing and state snapshot assembly independently from Linux.
3. **macOS Shadow-Mirroring** (`#32`, `#27`):
   - `FirstProofApp` still carries ~1,800+ LOC of Swift crop/viewport, grid selection, tone-curve, color-wheel, EV zone, scroll-memory, and autocomplete code duplicating primitives that already live in `firstproof-app-core` and `firstproof-engine`.
4. **Remaining Duplicated Reducers, Catalog Metadata & Workflows** (`#31`, `#29`):
   - Keyboard shortcut dispatch and escape/undo precedence, emulsion/print media metadata and format clamping, batch export planning, trash/reclamation, lookahead ordering, linear `RGBA16F` downsampling, disk thumbnail pruning, EXIF formatting, smart-album rule drafts, and histogram-dirty checks are still maintained separately across clients.

### Non-Goals
- Changing color science formulas, AgX tone mapping, or canonical WGSL math (`darkroom.wgsl`).
- Changing XMP sidecar schema, SQLite schema, or serialized enum discriminants (post-public enum immutability applies).
- Reworking Android or Web UI beyond exposing/reusing shared Rust crate functions where applicable.
- Moving OS-native UI bindings (AppKit/SwiftUI views, GTK widgets, Unix socket transport, `NSPrintOperation`, `GtkPrintOperation`, trash portals) into Rust.

---

## 2. Architectural Invariants

1. **Thin-Shell `firstproof-app-core` Boundary** (ADR-0009): `firstproof-app-core` stays pure Rust with **zero** SQLite, **zero** `std::fs`, and WASM compatibility. File I/O, Rayon export execution, and trash/cache filesystem operations live in `firstproof-core`; pure state machines, reducers, and formatting live in `firstproof-app-core` / `firstproof-engine`.
2. **Single-Archive UniFFI Packaging**: All new Swift-visible handles and DTOs are re-exported through `firstproof-core/src/ffi/` so `FirstProofBridge/Package.swift`, `Makefile`, and Android JNI keep linking a single `libfirstproof_core` archive.
3. **Hard-Cutover / Anti-Lava-Layer Rule**: Whenever a client adopts a shared Rust primitive, the superseded client logic (e.g., `params.rs` manual enum parsing, `syncViewportCameraFromViewModel()`, `syncSelectionToLibrarySession()`) is deleted in the same commit—no parallel shadow copies.
4. **Shrink-Only File-Size Ratchets**: All `.rs` files remain `<= 700` lines (enforced by `scripts/anti_slop_sensor.py`), and touched legacy Swift files (`AppViewModel*.swift`, `DebugIPCService.swift`) must shrink or hold flat.
5. **Zero Defensive Shims or Swallowed Errors**: Statically invoke `FirstProofBridge` directly; never add fallback shims or swallow UniFFI errors with `try?`.
6. **Cross-Platform Test Parity**: Every extracted reducer, math helper, or state transition gets pure Rust unit tests plus matching client integration tests where behavior crosses the shell boundary.

---

## 3. Phased Sub-Issue Design & Ownership Map

Ordered highest-leverage / active-drift first:

### Phase 1 — Active Drift Elimination: WB Eyedropper & Unified Debug IPC (`#30`)

#### 1A. Shared WB Eyedropper & Auto-WB (`firstproof-engine/src/auto.rs`)
- Add pure shared helpers:
  - `map_wb_to_camera_domain(wb: AutoWhiteBalanceResult, is_linear_raw: bool, as_shot_temp: f32, as_shot_tint: f32) -> AutoWhiteBalanceResult`: applies relative ratio/offset on pre-balanced RAWs (`as_shot_temp * (wb.temperature / 5500.0)`, `as_shot_tint + wb.tint`) and clamps to `schema.rs` bounds (`AdjustmentId::Temperature`, `AdjustmentId::Tint`); returns `wb` clamped directly for non-RAW rasters.
  - `sample_wb_from_f16_uv(width: u32, height: u32, rgba16f: &[u16], u: f64, v: f64) -> Option<AutoWhiteBalanceResult>`: 3×3 clamped patch average in Linear Rec.2020 (bytes wrapper or `u16` slice helper for FFI).
  - `sample_wb_from_srgb8_uv(width: u32, height: u32, rgba8: &[u8], u: f64, v: f64) -> Option<AutoWhiteBalanceResult>`: 3×3 clamped patch average with `srgb_gamma_to_linear` (and optional `LINEAR_SRGB_TO_REC2020` conversion per §6 Trade-off #2).
- Expose via `firstproof-core/src/ffi/develop.rs`.
- **Cutover**:
  - Linux `controls.rs`: `sample_photo_wb_at_uv` and `compute_auto_wb_for_photo` delegate directly to `firstproof-engine`.
  - macOS `AppViewModel+Editor.swift`: `sampleWhiteBalance` (both RAW `Float16` and raster preview paths) and `applyAutoWhiteBalance` (per §6 Trade-off #3) delegate to `FirstProofBridge`.

#### 1B. Unified Debug IPC Routing & Snapshot Schema (`firstproof-engine/src/command.rs` + `firstproof-app-core/src/debug_ipc.rs`)
- Extend `firstproof-engine/src/command.rs`:
  - Confirm `parse_emulsion_archetype_str`, `parse_emulsion_format_str`, and `parse_print_media_str` handle every active enum variant (including `ChromogenicTypeC` and `SilverDyeBleach`) and hyphen/underscore aliases.
  - Add a pure `apply_emulsion_json` / `apply_print_media_json` / `apply_edit_delta_json` or route via `DarkroomCommand::from_json` + `EditDelta::apply_to`, handling numeric IDs consistently with `enum` discriminants.
  - Add `reset_workspace_category(edits: &mut EditSettings, category: WorkspaceCategory)` so category resets match identically on both platforms.
- Add pure `firstproof-app-core/src/debug_ipc.rs`:
  - Canonical `DebugStateSnapshot` struct + `to_json_value()` builder (covering active mode, selected/visible counts, current path/edits, `can_reorder_active_album`, and `reorder_block_reasons`) so both clients emit one schema while keeping socket I/O and UI actions thin.
- **Cutover**:
  - Linux: delete duplicated enum/delta parsers in `firstproof-linux/src/debug_ipc/params.rs` and delegate `handlers.rs` to `command.rs` and `DebugStateSnapshot`.
  - macOS: shrink `DebugIPCService.swift` to socket transport, canvas capture, and ViewModel dispatch calling `FirstProofBridge`.

### Phase 2 — Keyboard Shortcut Reducer & Emulsion/Print Catalog (`#31`)

#### 2A. Shortcut Dispatch Reducer (`firstproof-app-core/src/shortcuts.rs`)
- Define pure types: `KeyInput` (key name, modifiers), `FocusContext` (text input active, dialog open, crop mode, WB eyedropper active, bulk selection active), `AppMode` (Grid, Detail), and `ShortcutAction` enum.
- Encode exact escape precedence (`crop -> wb_eyedropper -> bulk_selection -> detail -> grid`), focus shielding (never fire single-key shortcuts while typing), and darkroom-vs-catalog undo/redo routing.
- **Cutover**: adopt in `firstproof-linux/src/{shortcuts.rs,app/shortcut_dispatch.rs}` and macOS key event handlers in `FirstProofApp`.

#### 2B. Emulsion, Print Media & Enlarger Catalog (`firstproof-engine/src/{modes.rs,settings.rs}`)
- Centralize display names, chemical descriptions, valid formats per archetype (`CambridgeDiffusion100` format clamping), `is_monochrome_active`, `has_active_emulsion_edits`, `has_active_print_edits`, and `EmulsionArchetype::calibrated_grain_defaults()`.
- Expose through `firstproof-core/src/ffi/develop.rs`.
- **Cutover**: replace duplicate Swift/Linux metadata tables, format guards, and `calibratedGrainDefaults`.

### Phase 3 — macOS Adoption of Existing `firstproof-app-core` State Machines (`#32`)
- **Viewport & Crop**: expose remaining `ViewportController` crop hit-testing, aspect-locked corner/edge drag, rotation, and flip methods via `firstproof-core/src/ffi/app_core.rs`; replace Swift crop/zoom/pan math in `CropOverlayView.swift` and `AppViewModel+Editor.swift`; delete `syncViewportCameraFromViewModel()`.
- **Grid Selection**: delegate `handleSpacebarInGrid`, `toggleBulkSelection`, `selectPhotoRange`, `selectAllPhotos`, `clearSelection`, and `moveGridSelection` in `AppViewModel+Selection.swift` directly to `LibrarySessionHandle`; delete `syncSelectionToLibrarySession()`.
- **Darkroom Math**: expose `firstproof-app-core/src/darkroom_math.rs` tone-curve hit-test/insert/move/remove, color-wheel polar/XY conversions, and `ev_zone_readout` to `ToneCurveView.swift`, `ColorWheelView.swift`, and `HistogramView.swift`.
- **Workspace Preferences Schema**: expand `firstproof-app-core/src/workspace.rs` with `last_active_album_per_scope`, `last_active_smart_album_per_scope`, `auto_detect_memory_cards`, and `originals_only_per_folder`, backing `CatalogPreferencesStore.swift`.

### Phase 4 — macOS Scroll/Sort Persistence & Smart-Album Autocomplete (`#27`)
- Adopt `GridScrollMemory` (preserving scroll through `Grid -> Detail -> switch scope -> Grid`) and persist `lastScrollAnchorPerScope` and non-album `sortOrder` (defaulting to `.dateOldest`, ignoring album-local `.customSequence`) in `CatalogPreferencesStore.swift`.
- Expose and adopt `firstproof-engine`'s `split_keyword_tokens`, `aggregate_keyword_counts`, and `rank_autocomplete_options` in `SmartAutocompleteTextField.swift`.
- Delegate smart-album sidebar match counts to `LibrarySessionHandle::count_smart_album_matches`.

### Phase 5 — Shared Workflow Orchestration & Helpers (`#29`)
- **Batch Export Planning** (`firstproof-app-core` + `firstproof-core/src/export/`): dimension presets, collision-free path reservation, per-photo XMP + default-prefs + gated Lensfun resolution, cancellable Rayon batch runner.
- **Trash & Consolidation Reclamation** (`firstproof-app-core` + `firstproof-core/src/trash.rs`): generic `trash_masters_and_sidecars`, `is_source_overlapping_main_library`, post-consolidation decision state machine, catalog/selection cleanup.
- **Lookahead, Downsampling & Disk Pruning** (`firstproof-app-core` + `firstproof-engine` + `firstproof-core`): directional lookahead ordering, linear `RGBA16F` box downsampler (moved out of `firstproof-linux/src/io.rs`), 500 MB mtime-based thumbnail disk cache pruning.
- **Formatting, Rule Drafts & Histogram Diff** (`firstproof-engine` + `firstproof-app-core`): `STANDARD_FSTOPS`, aperture/shutter/focal/ISO formatters, `format_camera_display_name` on macOS, canonical 10-field `SmartRuleDraft` descriptor table, `DngTelemetrySummary` / `DuplicateCullSession`, `EditSettings::affects_histogram`, and EXIF-aware `edits_has_modifications`.

---

## 4. Data Model & UniFFI Boundary Summary

No persisted XMP/SQLite formats change. New UniFFI exports are added strictly in `firstproof-core/src/ffi/` alongside each phase:

| Phase | Crate | New UniFFI Exports (`firstproof-core/src/ffi/`) |
| :--- | :--- | :--- |
| **Phase 1 (`#30`)** | `firstproof-engine`, `firstproof-app-core` | `map_wb_to_camera_domain`, `sample_wb_from_f16_uv`, `sample_wb_from_srgb8_uv`, `apply_debug_ipc_command`, `reset_workspace_category`, `build_debug_state_snapshot_json` |
| **Phase 2 (`#31`)** | `firstproof-app-core`, `firstproof-engine` | `resolve_shortcut_action`, `emulsion_catalog_metadata`, `print_media_catalog_metadata`, `calibrated_grain_defaults`, `clamp_emulsion_format`, `is_monochrome_active` |
| **Phase 3 (`#32`)** | `firstproof-app-core` | `ViewportControllerHandle` crop/rotate/flip methods, `LibrarySessionHandle` keyboard move/selection helpers, `darkroom_math` curve/wheel/EV functions, expanded `WorkspacePreferences` |
| **Phase 4 (`#27`)** | `firstproof-app-core`, `firstproof-engine` | `GridScrollMemory` / `SavedGridScroll`, `LibrarySessionHandle::count_smart_album_matches`, `split_keyword_tokens`, `aggregate_keyword_counts`, `rank_autocomplete_options` |
| **Phase 5 (`#29`)** | `firstproof-core`, `firstproof-app-core`, `firstproof-engine` | Batch export planner/runner, trash/reclamation helpers, lookahead/pruning helpers, EXIF formatters, `SmartRuleDraft` descriptors, `affects_histogram` |

---

## 5. Verification Plan

1. **Targeted Inner Loop (per phase)**:
   - `cargo test -p firstproof-engine`
   - `cargo test -p firstproof-app-core`
   - `cargo test -p firstproof-core` (with `XDG_DATA_HOME=/tmp/firstproof-test-xdg`)
   - `LIBGL_ALWAYS_SOFTWARE=1 cargo test -p firstproof-linux`
   - Local Swift binding check for any FFI change: `uniffi-bindgen generate --language swift` against the built `libfirstproof_core.so` (verifies exported names/types without requiring macOS).
2. **macOS Verification (for Swift cutover commits)**:
   - Full `swift test` and `swift build` verified via `.github/workflows/ci-macos.yml` (`macos-15`) after push (or locally when on macOS).
3. **Outer Loop & Review (before each commit tour)**:
   - `./scripts/check.sh` once per slice (plus `android/gradlew -p android testDebugUnitTest` when `firstproof-core` / `firstproof-engine` FFI changes).
   - Independent `firstproof-code-review` subagent evaluating all 7 pillars, including shrink-only file-size checks and cross-platform parity.
4. **Behavioral Tests**:
   - WB parity test confirming RAW eyedropper & Auto-WB map relative to `as_shot_temperature`/`as_shot_tint` identically across Rust, Linux, and macOS callers.
   - Debug IPC parity test covering `ChromogenicTypeC`, `SilverDyeBleach`, `EditDelta`, numeric IDs, category resets, and `DebugStateSnapshot` JSON shape.
   - Shortcut reducer truth-table tests covering focus shielding, escape precedence, and undo-stack routing.

---

## 6. Approved Decisions

1. **macOS Swift Edit Posture (Option A)**: Execute each phase end-to-end (Rust + Linux + macOS Swift in the same slice), gating Swift changes locally with `uniffi-bindgen generate --language swift` and verifying compilation/tests on GitHub Actions `ci-macos.yml` (`macos-15`).
2. **Raster `RGBA8` WB Eyedropper Gamut Conversion (Option A)**: Linearize sRGB *and* multiply by `LINEAR_SRGB_TO_REC2020` in `sample_wb_from_srgb8_uv`, matching `darkroom.wgsl:133-135` so raster WB math executes in the same Linear Rec.2020 working space as RAW frames.
3. **macOS `applyAutoWhiteBalance` Alignment (Option A)**: Map **both** `applyAutoWhiteBalance` and `sampleWhiteBalance` through `map_wb_to_camera_domain`, matching Linux `compute_auto_wb_for_photo` and `darkroom.wgsl`'s as-shot-relative RAW WB math.
