# Tech Spec: Rust & Swift Architectural Modularization & Legacy Purge (Epic 17)

## Status: Complete (Waves 1–5)
**Scope**: `firstproof-engine`, `firstproof-core`, `firstproof-wasm`, `FirstProofBridge`, `FirstProofApp`, `docs/`
**Related Docs**:
- [ADR-0008: Modular Catalog Subsystems, Canonical EditSettings Store & Legacy Shim Retirement](../adr/0008-modular-catalog-and-observable-domain-stores.md)
- [completed.md](../roadmap/completed.md) (Epic 17)
- [execution_checklist.md](../roadmap/execution_checklist.md) (`25.1`–`25.5`)

---

## 1. Problem Statement & Goals

Rapid feature delivery across Stories 2.x–5.3 concentrated unrelated responsibilities into a handful of oversized monoliths while leaving behind pre-rename migration shims and duplicated state glue:
- **`firstproof-core/src/db.rs` (`5,057` lines)** mixes SQLite schema migrations, filesystem scanning, photo CRUD, manual albums + `.firstproof/collections.json` manifest sync, the Smart Album SQL compiler, duplicate clustering, batch DNG conversion, library import/export, and `1,126` lines of inline tests.
- **`firstproof-core/src/lib.rs` (`1,800` lines)** and **`firstproof-wasm/src/lib.rs` (`1,494` lines)** mix FFI/WASM glue across unrelated domains, duplicate `PhotoRecord` / `ImageMetadata` DTOs, and use inconsistent error handling (`.unwrap_or_default()` vs `Result<_, FirstProofError>`).
- **`AppViewModel` (`4,848` lines across 8 files, `213` `var`s)** unpacks all 52 fields of `EditSettings` into flat stored properties (requiring 3× manual sync boilerplate), embeds 4 modal/batch workflow state machines directly on the root ViewModel, triggers redundant FFI `filterDerivativeClones` calls on single-photo rating/flag updates, and scatters `63` raw `UserDefaults.standard` calls across views and tests.
- **Swift UI views** (`PhotoGridCollectionView.swift` `1,063`L, `CanvasView.swift` `1,030`L, `LibrarySidebarView.swift` `906`L, `SmartAlbumEditorSheetView.swift` `761`L) bundle reusable components and distinct subviews into single files, while `ThumbnailCache.swift` (`606`L) lives under `Views/` instead of `Services/`.
- **Pre-rename migration shims** remain in `db.rs` (legacy catalog `ATTACH` migration), `xmp.rs` (legacy namespace fallback), `ThumbnailCache.swift` (legacy thumbnail cache copy), `.gitignore`, and obsolete bootstrap docs (`docs/roadmap/architecture_notes.md`, `docs/roadmap/implementation_plan.md`).

### Architectural Invariants
1. **Zero Color Science or Shader Behavior Changes**: No math changes to Linear Rec.2020 processing, AgX tone mapping, emulsions, print media, or WGSL shaders.
2. **Zero Pre-Rename Remnants**: Zero pre-rename identifier matches remain anywhere in the repository upon Wave 1 completion.
3. **Post-Public Enum & XMP Schema Stability**: Existing `http://ns.firstproof.photo/pm/1.0/` XMP tags, `.firstproof/collections.json` v2 format, SQLite table schemas, and serialized enum discriminants remain 100% compatible.
4. **Canonical `EditSettings` Value Store**: `FirstProofApp` holds a single canonical `edits: EditSettings` value (initialized via Rust `defaultEditSettings()`), eliminating manual 52-field packing/unpacking.
5. **Manageable Wave Sequencing**: Executed as **5 self-contained waves**, each verified by targeted inner-loop tests before advancing, with full pre-commit verification at commit boundaries.

---

## 2. Target Module Design

### 2.1 Rust Workspace (`firstproof-engine`, `firstproof-core`, `firstproof-wasm`)

#### `firstproof-engine` (Pure Platform-Agnostic Primitives)
- Consolidate pure stem normalization (`normalize_stem`) and derivative/duplicate clustering helpers into `firstproof-engine/src/catalog/` (`mod.rs`, `smart_albums.rs`, `duplicates.rs`) so desktop and future Story 5.7 Web Contact Sheet share one implementation.
- Remove pre-rename XML namespace fallback from `firstproof-engine/src/xmp.rs`.

#### `firstproof-core/src/db/` (Replacing `5,057`-line `db.rs`)
```text
firstproof-core/src/db/
├── mod.rs            # Database struct, open/open_in_memory, pragmas, shared row mappers (~280L)
├── schema.rs         # DDL, schema migrations, index creation (~200L)
├── indexer.rs        # Folder scan, tiered EXIF/RAW/XMP extraction, chunked upserts (~550L)
├── photos.rs         # PhotoRecord CRUD, batch rating/status/metadata updates, camera/lens queries (~420L)
├── manifest.rs       # .firstproof/collections.json v2 read/write & catalog recovery (~220L)
├── albums.rs         # Manual albums CRUD, 1000-step custom sequence, dual pm:collections sync (~480L)
├── smart_albums.rs   # Parameterized SQL predicate compiler & Smart Album CRUD/queries (~380L)
├── duplicates.rs     # Derivative filtering & duplicate cluster orchestration (~220L)
├── workflows.rs      # Batch DNG conversion, portable package export, library import (~850L)
└── tests.rs          # Unit & SQL-vs-in-memory parity tests (~1,100L, #[cfg(test)])
```

#### `firstproof-core/src/` & `ffi/` (Taming `1,800`-line `lib.rs` & Shadow Wrappers)
- Collapse shadow pass-throughs (`lensfun.rs` 4L; deduplicate `AutoAdjustments` in `auto.rs`; unify `db::PhotoRecord` with UniFFI `PhotoRecord` and `ImageMetadata` with `ImageMetadataRecord` where UniFFI scaffolding allows, eliminating 120+ lines of mirror `From` conversions).
- Split `firstproof-core/src/lib.rs` into cohesive submodules (`ffi_catalog.rs`, `ffi_develop.rs`, `ffi_export.rs`) re-exported from `lib.rs` so UniFFI scaffolding symbols remain intact for Swift (`FirstProofBridge`) and Kotlin (`android/`).

#### `firstproof-wasm/src/` (Taming `1,494`-line `lib.rs`)
- Split `firstproof-wasm/src/lib.rs` into `scratchpad.rs`, `raw_wasm.rs`, `export_wasm.rs`, `metadata_wasm.rs`, and `lib.rs` (`#[cfg(test)] mod tests` in `tests.rs`), keeping all exported `#[wasm_bindgen]` JS function signatures 100% unchanged for `web/`.

---

### 2.2 Swift (`FirstProofApp`)

#### 1. Services & Testable Preferences
- Move `Views/ThumbnailCache.swift` → `Services/ThumbnailCache.swift` (and delete pre-rename cache migration).
- Move `SmartAutocompleteTextField` + `SmartAlbumAutocomplete` → `Views/Components/SmartAutocompleteTextField.swift`.
- Add `Services/CatalogPreferencesStore.swift`: typed wrapper around an injectable `UserDefaults` instance (`standard` in production; isolated ephemeral suite in tests), replacing scattered raw string keys and manual `defer` restore blocks in test suites.

#### 2. `AppViewModel` Decomposition & Canonical `edits: EditSettings`
- **Canonical `edits: EditSettings`**:
  - Replace the 52 individual develop slider stored properties on `AppViewModel`, manual `currentEdits` 52-field constructor, manual `applyEdits` 52-field unpacker, hardcoded `EditSettings.defaultIdentity`, and no-op `migratingLegacyProfiles` with a single `public var edits: EditSettings = defaultEditSettings()`.
  - Inspector views bind directly to `$viewModel.edits.<field>` (with lightweight computed bridges only where Swift UI types differ, e.g. `rotationDegrees: Int` ↔ `edits.rotation: Int32`).
  - Fix `PhotoRecord.isRaw` / `isProprietaryRaw` to delegate directly to Rust `isRawFilePath(path:)` (`RAW_SENSOR_EXTENSIONS` parity across all 10 RAW sensor formats).
- **Hot-Path Catalog Mutation Separation**:
  - Replace the blanket `photos.didSet { rebuildOriginalPhotosCache() }` FFI cascade with explicit `replaceCatalogPhotos(_:)` (runs `filterDerivativeClones` on folder load/import/delete) vs `updatePhotosInPlace(_:)` (updates `photos` and `cachedOriginalPhotos` in memory for rating/flag/metadata edits without FFI round-trips).
  - Precompute `sidebarFilterCounts` (`1★..5★`, `Picks`, `Rejects`) once per catalog/rating/status update instead of running 7 linear `.filter` passes inside `LibrarySidebarView.body`.
- **Focused `@Observable` Workflow Controllers**:
  - Extract modal/background state machines off `AppViewModel` into dedicated `@MainActor @Observable` controllers owned by `AppViewModel` (`viewModel.importController`, `viewModel.exportController`, `viewModel.dngController`, `viewModel.cullController`):
    - `ViewModels/ImportWorkflowController.swift`
    - `ViewModels/BatchExportController.swift` (replacing `nonisolated(unsafe) isBatchExportCancelled` with a thread-safe lock-backed cancellation flag)
    - `ViewModels/DngConversionController.swift`
    - `ViewModels/DuplicateCullController.swift`

#### 3. View Decomposition (`< 450` lines per view file)
- Split `PhotoGridCollectionView.swift` (`1,063`L) → `Views/Grid/PhotoGridCollectionView.swift`, `Views/Grid/ResizableCollectionView.swift` (AppKit collection + drag/drop), and `Views/Grid/PhotoGridItemView.swift`.
- Split `CanvasView.swift` (`1,030`L) → `Views/Canvas/CanvasView.swift`, `Views/Canvas/CanvasToolbarView.swift`, and `Views/Canvas/DetailViewportOverlaysView.swift`.
- Split `LibrarySidebarView.swift` (`906`L) → `Views/Sidebar/LibrarySidebarView.swift`, `Views/Sidebar/SidebarScopeChildrenView.swift`, and `Views/Sidebar/SessionItemRowView.swift`.
- Unify duplicated EXIF/file formatting helpers shared by `MetadataSidebarView.swift` and `MetadataWorkspaceView.swift`.

---

## 3. Five-Wave Execution & Verification Sequence

| Wave | Deliverables | Inner-Loop Verification |
| :--- | :--- | :--- |
| **Wave 1: Pre-Rename Shim Purge, Single-Source-of-Truth Fixes & `CatalogPreferencesStore`** | Remove all pre-rename shims/docs/gitignore entries; fix `PhotoRecord.isRaw` → `isRawFilePath`; replace `EditSettings.defaultIdentity` → `defaultEditSettings()` & drop `migratingLegacyProfiles`; move `ThumbnailCache` → `Services/` & `SmartAutocompleteTextField` → `Views/Components/`; introduce `CatalogPreferencesStore` & simplify test suites. | `cargo test -p firstproof-engine -p firstproof-core`, `swift test --package-path FirstProofApp`, `make anti-slop` |
| **Wave 2: `firstproof-core/src/db/` Modularization** | Split `5,057`-line `db.rs` into `db/{mod,schema,indexer,photos,manifest,albums,smart_albums,duplicates,workflows,tests}.rs` and move pure stem/duplicate primitives to `firstproof-engine/src/catalog/`. | `cargo test -p firstproof-engine -p firstproof-core`, `cargo clippy --workspace --all-targets -- -D warnings` |
| **Wave 3: FFI & WASM Facade Modularization & DTO Deduplication** | Split `firstproof-core/src/lib.rs` (`1,800`L) and `firstproof-wasm/src/lib.rs` (`1,494`L) into domain submodules; deduplicate `PhotoRecord` / `AutoAdjustments` wrappers; rebuild `FirstProofBridge` & WASM. | `make build-bridge`, `cargo clippy --workspace --all-targets -- -D warnings`, `npx --prefix web vitest run`, `swift test --package-path FirstProofApp` |
| **Wave 4: `AppViewModel` Taming (`edits: EditSettings`, Workflow Controllers & Hot-Path Cache)** | Collapse 52 unpacked slider `var`s into `edits: EditSettings`; extract `ImportWorkflowController`, `BatchExportController`, `DngConversionController`, `DuplicateCullController`; separate in-place photo updates from FFI `filterDerivativeClones` & precompute sidebar filter counts; update `DebugIPCService`. | `swift test --package-path FirstProofApp`, `make anti-slop` |
| **Wave 5: Swift View Decomposition & Final Pre-Commit Gate** | Split `PhotoGridCollectionView`, `CanvasView`, and `LibrarySidebarView` into focused `<450`L view files; unify metadata formatters; archive Epic 17 in roadmap docs; run `firstproof-code-review` subagent + `./scripts/check.sh`. | Full `./scripts/check.sh` + `firstproof-code-review` subagent |

---

## 4. Open Trade-Offs & Decisions Resolved
1. **Pre-rename compatibility**: **Retired completely** (confirmed zero external users; XMP fallback, DB `ATTACH` migration, thumbnail cache copy, and bootstrap docs removed).
2. **`AppViewModel` slider properties**: **Canonical `edits: EditSettings` value** chosen over keeping 52 unpacked flat properties, eliminating 3× sync boilerplate while preserving native SwiftUI `$viewModel.edits.<field>` bindings.
3. **UniFFI ABI preservation for paused Android target**: In Wave 3, exported UniFFI function/method signatures consumed by `android/` remain source-compatible so Android does not accumulate silent breaking drift while paused.
