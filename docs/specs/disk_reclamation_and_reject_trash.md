# Tech Spec: Disk Reclamation — Library Consolidation & Guarded Reject Trashing (Story 5.9)

## Status: Implemented
**Scope**: `firstproof-core`, `FirstProofApp`, `android/` (UniFFI binding parity only), `web/` (explicit non-goal documentation)  
**Related Docs**:
- [ADR-0005: XMP Sidecars as Archival Truth, SQLite as Ephemeral Index](../adr/0005-xmp-sidecars-archival-truth-sqlite-ephemeral-index.md)
- [ADR-0008: Modular Catalog & Observable Domain Stores](../adr/0008-modular-catalog-and-observable-domain-stores.md)
- [backlog.md](../roadmap/backlog.md) (Story 5.9)

---

## 1. Executive Summary & Platform Scope

Photographers migrating existing shoot folders or culling large bursts need safe, verifiable ways to reclaim disk space without risking accidental data loss. Story 5.9 adds two complementary disk-reclamation workflows anchored around existing First Proof primitives:

1. **Part A — Library Consolidation on Import (`consolidate_duplicates`)**:
   - Currently (`FirstProofApp/Sources/Views/ImportSheetView.swift`), importing a local or external session folder into the Main Library hardcodes `moveFiles = false` for non-card folders, and `import_to_library_with_progress` (`firstproof-core/src/db/workflows.rs`) skips `skip_duplicates` matches while leaving source duplicate files and suppressed derivatives behind on disk.
   - Adding a **Consolidate Session into Main Library** workflow allows importing a session folder (or selected photos) so that unique originals are SHA-256-verified and moved into the Main Library, **and** verified source duplicates already present in the Main Library—along with suppressed derivative siblings and companion sidecars—are reclaimed (moved to macOS Trash on desktop; safely pruned from any source `.firstproof/catalog.db`).
   - Re-running Import with **Consolidate** on a previously copied external or separate session folder is a first-class workflow: it detects and SHA-256-moves any newly added photos, cryptographically verifies and trashes all previously imported duplicates, and moves the source folder itself to macOS System Trash once fully drained (when no unrelated non-photo files remain).

2. **Part B — Guarded "Move to Trash" for Culled Rejects**:
   - Every library and shoot folder already exposes dynamic **Picks** and **Rejects** filters in `SidebarScopeChildrenView.swift` (`statusFilter == "pick"` / `"reject"`).
   - Add a **Move to Trash** action **exclusively** inside the `Rejects` view, requiring the photographer to explicitly select (including multi-select) the rejected frames to trash—never providing a one-click "Empty All Rejects" action and never exposing Trash in `All Photos`, `Picks`, `Cameras`, `Manual Albums`, or `Smart Albums`.

### Platform Scope
- **Rust Core (`firstproof-core`)**: Consolidation verification, duplicate match tracking, source-catalog pruning, self-import containment checks, and UniFFI record/API updates (`ImportOptionsRecord`, `ImportReportRecord`, `delete_photos`).
- **macOS Native (`FirstProofApp`)**: Consolidation toggle & reclaimed-space summary in `ImportSheetView`, shared `FileTrashService`, `Rejects`-only toolbar button & context menu item with multi-select support, and confirmation sheet showing count + reclaimable bytes.
- **Web Darkroom (`web/`)**: Browser File System Access APIs do not provide OS Trash integration or a managed library copy-and-prune workflow; Web culling remains non-destructive (`flag = "reject"` in `.xmp`). No synthetic web trash shim will be added.
- **Android (`android/`)**: Paused per [backlog.md](../roadmap/backlog.md); regenerate UniFFI Kotlin bindings (`make build-android-bridge`) so FFI signatures stay synchronized.

---

## 2. Architectural & Safety Invariants

1. **Zero-Data-Loss Duplicate Verification Before Source Removal**:
   - Never trash or remove a skipped source duplicate based solely on a cached SQLite `photos` record or filename match.
   - During import planning (`firstproof-core/src/db/workflows.rs`), every duplicate match must retain the concrete `matched_dest_path` and match classification:
     - **`ExactCopy`**: The live `matched_dest_path` must exist on disk with non-zero size **and** pass byte-level cryptographic verification (`crate::checksum::verify_files_identical(&src_path, &matched_dest_path)`) before the source copy is eligible for reclamation.
     - **`CfaEquivalentRawDng`**: When a proprietary RAW (`.cr2`, `.nef`, `.arw`, etc.) and a clean `.dng` share a normalized stem (in either direction—DNG already in library + CR2 incoming, or RAW already in library + clean DNG incoming), perform live-disk CFA Bayer mosaic SHA-256 comparison (`crate::dng::verify_dng_file`) rather than trusting filename heuristics or cached SQLite checksums (per ADR-0005, protecting against silent bit-rot or colliding camera filenames). Only bit-exact sensor matches qualify as duplicates; non-matching RAW/DNG pairs are preserved safely.
     - **`DestinationOutranksSource`** (e.g., destination already holds the RAW/DNG master and the source folder holds a companion JPEG or suffixed derivative clone): The live `matched_dest_path` must exist on disk, be readable (`len > 0`), and still satisfy `destination_outranks_source(...)`.
   - If the destination file is missing, unreadable, or fails SHA-256 verification, keep the source file intact and record a clear warning in `ImportReport.error_messages`.

2. **Self-Import & Path Containment Guard**:
   - Re-importing a separate session folder whose contents were previously copied into Main Library is explicitly supported and encouraged.
   - Canonicalize source paths and `destination_folder` (`fs::canonicalize`).
   - Block `move_files` / `consolidate_duplicates` **only** when:
     - `canonical(source)` equals or resides inside `canonical(destination_folder)` (or `canonical(destination_folder)` resides inside `canonical(source)`), preventing a library from trashing itself when re-importing a subfolder or ancestor tree, OR
     - Per-file safety assertion fails (`canonical(src_path) == canonical(matched_dest_path)`), guaranteeing the destination master file itself can never be treated as a source duplicate.

3. **Reversible macOS System Trash Over Permanent Unlink**:
   - For both consolidated source duplicates (Part A) and culled rejects (Part B), macOS moves files and companion sidecars to the System Trash (`FileManager.default.trashItem(at:resultingItemURL:)`) rather than calling permanent `unlink`.
   - Companion sidecars trashed alongside a master file:
     - `<dir>/<stem>.xmp` (First Proof canonical XMP)
     - `<dir>/<filename>.<ext>.xmp` (Darktable-style full-name XMP)
     - Matched Takeout JSON (`takeout::match_takeout_json` during import consolidation when `consolidate_sidecars` is enabled).
   - Note: Never accidentally trash `<photo_path>` itself if it has an `.xmp` extension; check `sidecarPath != masterPath`.

4. **Strict `Rejects`-Only & Explicit-Selection Guardrail (Part B)**:
   - UI entry points (toolbar button + right-click context menu) are rendered **only** when `viewModel.statusFilter == "reject"`.
   - Actions remain disabled/hidden until at least one photo is explicitly selected in `viewModel.selectedPhotoPaths`. (Supports single selection as well as multi-select via click, `Cmd+click`, `Shift+click`, and `Cmd+A`—see Open Trade-Off 2.)
   - **No "Empty All Rejects" shortcut**: The photographer must actively select items in the `Rejects` view.
   - **Pre-flight Runtime Verification**: Immediately before moving files to Trash, filter/verify that `viewModel.statusFilter == "reject"` and every target path corresponds to a loaded photo whose current `flag == "reject"`, guarding against stale selection state or background flag changes.

5. **Full-Folder Source Reclamation & Archive Integrity**:
   - When a **whole-folder** consolidation finishes cleanly (`error_count == 0` and zero failed trash operations), inspect the remaining contents of the source folder tree.
   - Treat only empty subdirectories, `.firstproof/` catalog metadata, `.DS_Store`, and `Thumbs.db` as ephemeral clutter.
   - Guard against protected roots (`/`, `/Volumes/*` mount roots, `$HOME`, `~/Pictures`, `~/Desktop`, `~/Documents`, `destination_folder` and its ancestors).
   - If **zero** real files remain inside the source folder, move the source folder itself to **macOS System Trash** via `FileManager.default.trashItem`, remove it from the sidebar / `recentFolders` (switching to `.mainLibrary` if it was active), and hide `"Stay in <folder>"` in `ImportSheetView` (offering `"Done"` and `"Show in Main Library"`).
   - If non-photo user files remain (e.g., `.mov` clips, notes) or any verification/trash error occurred, keep the source folder intact on disk, prune moved/trashed rows from its `.firstproof/catalog.db` (if present), and show a quiet notice in the import report explaining how many remaining files kept the folder on disk.

---

## 3. Data Model & FFI Surface

### 3.1 Rust Core (`firstproof-core/src/db/workflows.rs` & `firstproof-core/src/ffi/workflows.rs`)

Extend `ImportOptions` / `ImportOptionsRecord` (append-only, preserving existing fields):

```rust
pub struct ImportOptions {
    pub move_files: bool,
    pub consolidate_sidecars: bool,
    pub deduplicate_raw_over_jpeg: bool,
    pub skip_duplicates: bool,
    pub verify_checksum: bool,
    pub subfolder_name: Option<String>,
    pub convert_to_dng: bool,
    pub consolidate_duplicates: bool, // NEW: defaults to false
}
```

Extend `ImportReport` / `ImportReportRecord` (append-only):

```rust
pub struct VerifiedDuplicateTarget {
    pub master_path: String,
    pub extra_sidecar_paths: Vec<String>,
}

pub struct ImportReport {
    // ... existing fields ...
    pub reclaimed_duplicate_count: u32,
    pub reclaimed_duplicate_bytes: u64,
    pub verified_duplicate_targets: Vec<VerifiedDuplicateTarget>,
}
```

- **Why paired `verified_duplicate_targets` on `ImportReport`**:
  - Keeps Rust purely responsible for deterministic capture clustering, destination precedence matching, SHA-256 verification, and paired Takeout sidecar discovery.
  - Allows the macOS layer (`FirstProofApp`) to move each verified duplicate master together with its associated `.xmp` and Takeout `.json` sidecars to macOS System Trash via `FileManager.default.trashItem` only when the master transfer/trash succeeds **before** finalizing source-catalog pruning.
- To prevent source catalog pruning from racing ahead of macOS Trash, add a small FFI helper (or post-trash cleanup call): `prune_catalog_paths(folder_path: String, file_paths: Vec<String>) -> Result<u32, FirstProofError>` so macOS only prunes paths from the source `.firstproof/catalog.db` **after** `FileTrashService` confirms `trashItem` succeeded.

### 3.2 Shared macOS Trash Service (`FirstProofApp/Sources/Services/FileTrashService.swift`)

Consolidate existing duplicate-culling trash logic from `DuplicateCullController.swift` into a single testable service `@Sendable` / protocol-injectable for tests:

- Input: list of master file paths (plus optional extra sidecar paths such as matched Takeout `.json`).
- Behavior:
  1. Deduplicate normalized paths.
  2. Skip missing master files or paths that cannot be resolved safely; move master to System Trash via `FileManager.default.trashItem(at:resultingItemURL:)`.
  3. Only when master trashing succeeds, also move companion `<stem>.xmp`, `<filename>.<ext>.xmp`, and any supplied extra sidecar files (if they exist and are distinct paths) to System Trash.
  4. Return `{ trashedMasterPaths: [String], reclaimedBytes: UInt64, failedPaths: [(String, Error)] }`.
- Also provide `isFolderSafeToTrashAfterConsolidation(folderPath:destinationFolder:)` and `trashDrainedSourceFolder(at:destinationFolder:)` on `FileTrashService`:
  1. Confirm `folderPath` was imported as a whole folder (not a partial file selection), `error_count == 0`, and zero duplicate trash failures occurred.
  2. Verify `folderPath` is not a protected root (`/`, `/Volumes/*` mount root, `$HOME`, `~/Pictures`, `~/Desktop`, `~/Documents`, or `destinationFolder` / an ancestor of `destinationFolder`).
  3. Walk the subtree; allow trashing only if every remaining entry is an empty directory, `.firstproof/` catalog data, `.DS_Store`, or `Thumbs.db`.
  4. On pass, trash the folder via `FileManager.default.trashItem(at:resultingItemURL:)`. Otherwise return the remaining user-file count so the UI leaves the folder intact and shows a quiet notice.
- Consumers: `DuplicateCullController`, `ImportWorkflowController` (for consolidated duplicates and drained source folder reclamation), and `RejectTrashController` (Part B).

---

## 4. Cross-Layer Design

### 4.1 Rust Core (`firstproof-core/src/db/workflows.rs`)
1. **Path Containment Check**: Canonicalize destination root and every source path before planning. Return an error if moving/consolidating from inside the destination tree.
2. **Duplicate Match Recording**:
   - In `find_duplicate_match` (`firstproof-core/src/db/consolidate.rs`), retain `DuplicateMatch { dest_path, kind, cfa_verified }`:
     1. Direct match in target destination folder (`ExactCopy`, `CfaEquivalentRawDng` against sibling clean `.dng`, or `DestinationOutranksSource`).
     2. Exact `(lowercase_filename, file_size)` match in destination library (`ExactCopy`).
     3. Normalized-stem capture match across destination folders (`CfaEquivalentRawDng` via live `verify_dng_file` for RAW ↔ clean DNG pairs, `ExactCopy`, or `DestinationOutranksSource`).
- **Verification Pass**:
  - When `options.consolidate_duplicates && options.skip_duplicates && options.move_files`:
    - Verify `matched.dest_path.exists()` and `len > 0`.
    - For `ExactCopy`, run `crate::checksum::verify_files_identical(&src_path, &matched.dest_path)`.
    - For `CfaEquivalentRawDng`, rely on live `verify_dng_file` parity (verified during match or re-verified on live paths).
    - For `DestinationOutranksSource`, re-verify `is_strict_rank_upgrade` + `destination_outranks_source(...)`.
    - Checksums are evaluated live against disk files rather than trusted from SQLite caches, avoiding stale-hash false deletions.
    - On verification success, queue `src_path`, any suppressed `siblings` from its capture group, and paired Takeout `.json` sidecars into `verified_duplicate_targets`, summing master + sibling byte sizes into `reclaimed_duplicate_bytes`.
  - Newly imported unique masters with `options.move_files && options.consolidate_duplicates` also queue suppressed RAW+JPEG `siblings` into `verified_duplicate_targets` cleanly regardless of `options.consolidate_sidecars`, so companion JPEGs are never orphaned on disk.

### 4.2 macOS UI & ViewModels (`FirstProofApp`)
1. **`ImportSheetView.swift`, `ImportReportSummaryView.swift`, & `MediaDetectionService.swift`**:
   - Use `MediaDetectionService.isCameraCardPath(_:)` (`DCIM` directory or removable volume resource key) rather than raw `/Volumes/` prefix checks so external SSD/HDD session folders can also use **"Consolidate Session into Main Library"** cleanly.
   - Enable `moveFiles` when consolidation is toggled on.
   - Update Transfer Method banner copy dynamically: when consolidation is active, explain plainly that unique originals are SHA-256 verified before removal and verified source duplicates are moved to the System Trash alongside companion sidecars.
   - On completion, run `FileTrashService.trashMastersAndSidecars(targets:)` in the background over `report.verifiedDuplicateTargets`.
   - Then invoke `await viewModel.finalizeConsolidatedSourceFolder(...)`:
     - If whole-folder consolidation succeeded (`errorCount == 0`, zero duplicate trash failures, and not a partial selection) and `evaluateFolderForTrashAfterConsolidation` finds zero remaining non-photo files, release any active source DB handle, move the drained source folder to macOS Trash, remove it from `openedFolders`, and switch to `.mainLibrary`.
     - Otherwise prune trashed paths from any existing portable or local catalog DB (`pruneCatalogPaths`).
   - In `ImportReportSummaryView`, display tiles for duplicates trashed and bytes reclaimed (`ByteCountFormatter`), whether the drained source folder was moved to Trash (or why it was kept with remaining file count), and reload Main Library cleanly when clicking `"Show in Main Library"`.
2. **`SidebarScopeChildrenView.swift`**:
   - Existing **Picks** (`flag == "pick"`) and **Rejects** (`flag == "reject"`) dynamic filters remain per-scope (both Main Library and any opened shoot folder already render these dynamically under each expanded scope).
   - Keep `Picks` completely free of any destructive action.
   - Ensure count badge (`viewModel.sidebarFilterCounts.rejects`) and active grid/filter state refresh immediately after rejects are trashed.
3. **`CanvasToolbarView.swift`, `PhotoGridCollectionView.swift`, and Confirmation UI**:
   - In `CanvasToolbarView.swift`, when `viewModel.statusFilter == "reject"`:
     - Show a clear contextual button: **"Move \(count) to Trash"** (or **"Move to Trash"** disabled with helper tooltip `"Select rejected photos to move to Trash"` when `selectedPhotoPaths` is empty).
     - Clicking opens a confirmation sheet/dialog showing the exact photo count, total file size on disk (`ByteCountFormatter`), note that `.xmp` sidecars will also move to Trash, and **"Cancel"** / destructive **"Move to Trash"** buttons.
   - In `PhotoGridCollectionView.swift` right-click context menu:
     - Only append **"Move \(selection.count) Selected Rejects to Trash…"** when `viewModel.statusFilter == "reject"` and `!selection.isEmpty`.
   - `AppViewModel+Trash.swift` (`trashSelectedRejects()`):
     - Enforces `statusFilter == "reject"`, verifies every selected path currently exists in `photos` with `flag == "reject"`, executes `FileTrashService` off `@MainActor`, deletes trashed paths from `db?.deletePhotos(filePaths:)`, updates `photos`, `filteredPhotos`, `selectedPhotoPaths`, clears residual `rawPreviewRecord`/`binnedRawRecord`/`isIntermediatePreviewActive`/`currentGainMapRecord` when empty, evicts `ThumbnailCache`, and recomputes `sidebarFilterCounts`.

---

## 5. UX Flows

### Flow A: Consolidating a Shoot Folder into Main Library
1. Photographer opens a shoot folder (e.g., an old SD backup or secondary drive) and clicks **Import into Main Library**.
2. In `ImportSheetView`, **Consolidate Session into Main Library** is off by default. Photographer toggles it **On**; the Transfer Method panel updates to state that unique photos move after SHA-256 verification and confirmed duplicates already in Main Library move to System Trash.
3. Photographer clicks **Import**. Rust scans, clusters, moves unique files with SHA-256 readback, and cryptographically verifies each duplicate against its match in Main Library.
4. App moves verified duplicates and companion sidecars to macOS System Trash, checks whether any non-photo files remain in the source folder, and if zero real files remain moves the drained source folder itself to macOS Trash and removes it from the sidebar.
5. Completion summary reports imported count, duplicates moved to Trash, and disk space reclaimed (e.g. `14.2 GB`). If the source folder was trashed, the sheet removes it from the sidebar and offers **"Done"** / **"Show in Main Library"**. If unrelated non-photo files remain, the folder stays intact on disk with a quiet notice of the remaining file count and the grid refreshes cleanly if the user stays.

### Flow B: Trashing Culled Rejects
1. Photographer finishes flagging bursts (`P` / `X`) and clicks **Rejects** under the active library or shoot folder in the sidebar.
2. Grid displays only rejected frames. Toolbar shows **"Move to Trash"** disabled until photos are selected.
3. Photographer selects multiple rejected photos (`Click`, `Shift+click`, `Cmd+click`, or `Cmd+A` for all rejects in view). Toolbar button updates to **"Move 42 to Trash"** (and right-click context menu offers the same action).
4. Photographer clicks **Move 42 to Trash** -> confirmation dialog displays `"Move 42 rejected photos (1.84 GB) and their XMP sidecars to the Trash?"`.
5. Confirming moves masters + sidecars to macOS Trash (reversible via Finder), removes records from `catalog.db`, updates sidebar counts (`Rejects: 0`), and clears grid selection cleanly.

---

## 6. Verification Plan

1. **Rust Integration Tests (`firstproof-core`)**:
   - **Re-import + consolidate previously copied separate session**: Source folder outside Main Library holds 2 already-imported photos (previously copied without moving) plus 1 newly added photo -> running consolidate moves the 1 new photo with SHA-256 verification and returns the 2 previously copied duplicates in `verified_duplicate_targets`.
   - **Consolidate exact duplicates & sibling cleanup**: Source has 1 unique RAW+JPEG pair (`consolidate_sidecars: false`) or 1 byte-identical duplicate + `.xmp` + `.CR2.xmp` + Takeout `.json` + non-photo `.txt` -> unique file moves with SHA-256 check, duplicate/siblings + paired Takeout sidecars returned in `verified_duplicate_targets`, `.txt` untouched, reclaimed bytes exact.
   - **Consolidate RAW-over-JPEG upgrade**: Main Library holds `IMG_0001.CR2`; source holds `IMG_0001.JPG` -> destination RAW outranks source JPEG, JPEG returned for reclamation, destination RAW preserved untouched.
   - **Bidirectional CFA RAW ↔ DNG parity (`_MG_2651.CR2` / `_MG_2651.dng`)**: Verifies both directions (DNG in Main Library + identical CR2 incoming, and CR2 in Main Library + identical clean DNG incoming) match via live `verify_dng_file` CFA SHA-256 and queue the duplicate, while non-matching/corrupt DNG or CR2 collisions preserve and import both files safely.
   - **Negative safety test (missing/corrupted destination)**: Destination SQLite index claims a match, but destination file on disk is missing or has different bytes (mismatching SHA-256) -> source file is **not** marked for deletion, warning emitted.
   - **Self-import containment guard**: Importing Main Library or a subfolder of Main Library with `consolidate_duplicates = true` returns an explicit error and touches zero files.
   - **Source DB pruning**: `prune_catalog_paths` deletes moved/trashed rows from source `.firstproof/catalog.db` while leaving untouched rows intact.
2. **Swift Unit Tests (`FirstProofApp/Tests/`)**:
   - **Reject Trash Guardrails**: Verify `trashSelectedRejects` refuses / no-ops when `statusFilter == nil`, `statusFilter == "pick"`, `selectedPhotoPaths.isEmpty`, or any selected item has `flag != "reject"`.
   - **Reject Trash Happy Path**: Multi-select 2+ rejected photos -> verify master + `.xmp` + `<file>.<ext>.xmp` passed to injected trash handler, SQLite `deletePhotos` removes them, `selectedPhoto` advances or clears, `ThumbnailCache` evicts, and `sidebarFilterCounts.rejects` drops to 0.
   - **FileTrashService**: Verify sidecars are only trashed when master trashing succeeds, and missing sidecars do not abort the batch.
   - **`isFolderSafeToTrashAfterConsolidation` / Drained Folder Reclamation**:
     - Returns safe (`true`) and trashes folder when only empty subdirs, `.firstproof/`, and `.DS_Store` remain.
     - Refuses (`false`) when a non-photo file (`.mov`, `.txt`) or un-moved photo remains, when import targeted a partial selection instead of the whole folder, or when path is a protected root (`$HOME`, `~/Pictures`, `/Volumes/Card`, or inside/equal to `destinationFolder`).
     - Trashed source folder is removed from `openedFolders` / `recentFolders` and resets active scope to `.mainLibrary`.
3. **Harness & Review**:
   - Incremental Rust + Swift tests during development; `./scripts/check.sh` + UniFFI Swift & Android binding rebuild + `firstproof-code-review` subagent before commit.

---

## 7. Trade-Off Decisions

1. **Consolidation Duplicate Removal Method — Decided**:
   - Move verified source duplicates (and suppressed derivatives/sidecars) to **macOS System Trash** via `FileTrashService` (reversible until Finder Trash is emptied). Unique moved originals are removed only after cryptographic SHA-256 verification against the destination copy.

2. **Minimum Selection Requirement inside `Rejects` — Decided**:
   - Require **1 or more** explicitly selected photos (`!selectedPhotoPaths.isEmpty`), supporting single selection as well as multi-select (`Click`, `Shift+click`, `Cmd+click`, `Cmd+A`) while clearing stale selection when entering `Rejects` and keeping zero "Empty All Rejects" shortcuts.

3. **Drained Source Folder Handling After Full Consolidation — Decided**:
   - Move the drained source folder itself to **macOS System Trash** automatically after a clean whole-folder consolidation when zero real files remain (ignoring only empty subdirectories, `.firstproof/`, `.DS_Store`, and `Thumbs.db`, and protecting root/volume/home/library folders). If non-photo user files remain, keep the folder intact and report the remaining count quietly.
