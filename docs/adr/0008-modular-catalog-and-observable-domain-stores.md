# ADR-0008: Modular Catalog Subsystems, Canonical EditSettings Store & Legacy Shim Retirement

- **Status**: Accepted
- **Date**: 2026-12-05
- **Deciders**: blikkie, Antigravity
- **Consulted / Impacted Subsystems**: `firstproof-engine`, `firstproof-core`, `firstproof-wasm`, `FirstProofApp`

## Context & Problem Statement
Iterative feature work across catalog indexing, manual/smart albums, batch workflows, and darkroom controls concentrated unrelated responsibilities into monolith files (`firstproof-core/src/db.rs` at `5,057` lines; `firstproof-core/src/lib.rs` at `1,800` lines; `firstproof-wasm/src/lib.rs` at `1,494` lines; `AppViewModel` at `4,848` lines and `213` properties). In Swift, unpacking all 52 `EditSettings` fields onto `AppViewModel` required triple maintenance on every new adjustment, while a blanket `photos.didSet` observer triggered redundant FFI clone-filtering passes on single-photo rating and flag updates. Pre-rename migration shims also remained active across XMP parsing, SQLite opening, and thumbnail cache startup despite having zero external users.

## Decision Drivers
- Keep individual Rust and Swift modules focused and readable (`~200–500` lines) so humans and agents can reason about one subsystem at a time without loading multi-thousand-line files.
- Eliminate 3× state synchronization boilerplate (`AppViewModel` properties ↔ `currentEdits` ↔ `applyEdits`) and prevent Swift/Rust drift on domain defaults and RAW format detection.
- Preserve 10–15 ms zero-friction culling by ensuring single-photo rating/flag mutations never trigger full-catalog FFI `filterDerivativeClones` copies or repeated linear scans inside SwiftUI `body`.
- Purge dead pre-rename compatibility paths cleanly rather than carrying permanent startup I/O checks and legacy XML namespace branches.

## Considered Options
- **Option 1**: Leave `db.rs` and `AppViewModel` structurally unchanged and only split large files into more `extension` files.
- **Option 2**: Incremental 5-wave modularization: split `db.rs`, `firstproof-core/src/lib.rs`, and `firstproof-wasm/src/lib.rs` into domain submodules; collapse the 52 unpacked slider fields on `AppViewModel` into a single canonical `edits: EditSettings` property; extract modal/batch workflows (`Import`, `Export`, `DNG`, `Cull`) and `CatalogPreferencesStore` into dedicated `@Observable` controllers/services; decompose 1,000-line Swift views; and remove all pre-rename migration shims.
- **Option 3**: Rewrite `FirstProofApp` around a Redux-like message reducer passing JSON commands for every UI state transition.

## Decision Outcome
Chosen option: **Option 2** because splitting files solely via Swift `extension`s (Option 1) leaves the `@Observable` invalidation blast radius, 213-property namespace, and 52-field copy boilerplate intact, while a full Redux rewrite (Option 3) would churn working Metal viewport bindings unnecessarily. Native Swift 5.9 `@Observable` keypath bindings (`$viewModel.edits.exposure`) directly over Rust's `EditSettings` struct, paired with focused `@Observable` workflow controllers and domain-split Rust `db/` submodules, achieves clean modularity with low migration risk.

### Positive Consequences
- Adding a future develop adjustment touches `EditSettings` in Rust + Inspector UI without duplicating stored properties, `defaultIdentity`, `currentEdits`, and `applyEdits` in Swift.
- `firstproof-core/src/db/` separates schema, indexing, manual albums, Smart Album SQL compilation, duplicate clustering, and filesystem batch workflows into independent, unit-testable files.
- Injectable `CatalogPreferencesStore` isolates `UserDefaults` state in unit tests without mutating `UserDefaults.standard`.
- Startup and XMP parsing shed all pre-rename startup I/O checks and XML namespace branches.

### Negative Consequences & Accepted Trade-offs
- Touching `$viewModel.<slider>` bindings across Inspector views produces a mechanical multi-file diff in Wave 4, mitigated by landing it as an isolated, compiler-checked wave with zero behavioral changes.
- Pre-rename local catalogs or test sidecars are no longer auto-migrated (accepted: zero external users exist).

## Implementation Links & Code Anchors
- Tech specification: [`docs/specs/architectural_modularization.md`](../specs/architectural_modularization.md)
- Core catalog & DB directory: `firstproof-core/src/db/`
- macOS ViewModels & workflow controllers: `FirstProofApp/Sources/ViewModels/`
