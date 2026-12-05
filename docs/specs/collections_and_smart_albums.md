# Tech Spec: Manual Albums, Custom Print Sequencing & Dynamic Smart Albums (Story 5.3 Increments 2–3)

## Status: Approved — Increment 2 Complete; Increment 3 Pending
**Scope**: `firstproof-engine`, `firstproof-core`, `firstproof-wasm`, `FirstProofApp`, `web/` (XMP preservation), `docs/adr/`
**Related Docs**:
- [ADR-0005: XMP Sidecars as Archival Truth, SQLite as Ephemeral Index](../adr/0005-xmp-sidecars-archival-truth-sqlite-ephemeral-index.md)
- [backlog.md](../roadmap/backlog.md) (Story 5.3, Story 5.7, Story 5.8)
- [execution_checklist.md](../roadmap/execution_checklist.md) (`24.2`, `24.3`)

---

## 1. Executive Summary & Platform Scope

Following Increment 1 (per-camera sidebar filtering, `RAW Only` format triage, and versioned/chunked SQLite indexing), Story 5.3 completes two remaining capabilities:

1. **Increment 2 — Manual Albums, Custom Print Sequencing & Dual XMP Collection Sync**:
   - Photographer-curated manual albums (`albums`, `album_photos`) with optional title + album description for photobook pagination, exhibition edits, and print runs.
   - Explicit `Custom Sequence` ordering with `NSCollectionView` drag-and-drop reordering, non-destructive temporary sort viewing, and explicit `Reset Sequence` / `Save Current Order as Custom Sequence` recovery.
   - Bidirectional synchronization with canonical `.xmp` sidecars (`pm:collections`) and a portable album metadata manifest so album membership, descriptions, and sequence survive wiping `catalog.db` or moving external drives.
   - Accompanying **ADR-0007** documenting the dual XMP collection format and portable catalog recipe mirror.
2. **Increment 3 — Dynamic Smart Albums & 5.4-Ready Composable Predicate Engine**:
   - Named, SQL-compiled Smart Albums supporting `Match All` / `Match Any` rule trees across rating, flag status, camera, lens, focal length, capture date, edit state (`has_edits`), RAW-only format, keywords, and album membership.
   - Designed up front with `EXISTS (...)` and range-predicate structures so Story 5.4 (`photo_classifications`, `photo_face_regions`, spatial bounding boxes) plugs in without schema migration churn.

### Platform Scope
- **Shared Core (`firstproof-engine` + `firstproof-core`)**: Domain models, `pm:collections` serialization/parsing, Smart Album AST, parameterized SQL compiler, in-memory evaluator, SQLite tables/migrations, and UniFFI bindings.
- **macOS Native (`FirstProofApp`)**: Full sidebar (`ALBUMS`, `SMART ALBUMS`), Grid sort selector (`Custom Sequence` + `Reset Sequence`), `NSCollectionView` drag-and-drop reordering, context menus, and `SmartAlbumEditorSheet`.
- **Web Darkroom (`firstproof-wasm` + `web/`)**: Lossless roundtrip preservation of `pm:collections` in `XmpData` / `PhotoLoaderService.ts` so Web edits never strip album memberships created on desktop. Full Web Contact Sheet Grid & Library Drawer UI is tracked separately in **Story 5.7**.
- **Android Native (`android/`)**: Paused per [backlog.md](../roadmap/backlog.md); no Android changes in these increments.

---

## 2. Architectural Invariants

1. **XMP Sidecars Remain Archival Truth (ADR-0005)**:
   - Manual album memberships and per-album sequence positions live in each photo's `.xmp` sidecar (`pm:collections`) as well as SQLite (`albums`, `album_photos`). Re-indexing a folder with a deleted or fresh `catalog.db` reconstructs all manual albums and their exact print sequences from `.xmp` sidecars.
2. **Zero RAW Re-Reads on Schema Upgrades**:
   - Bump `CURRENT_METADATA_VERSION` (`2` → `3`) while keeping `FULL_EXIF_RESCAN_VERSION = 1` in `firstproof-core/src/db.rs`. Existing catalogs backfill `pm:collections` via the tiered `XmpOnlyRefresh` path, reading only ~2 KB `.xmp` files in 150-item WAL chunks.
3. **Post-Public Enum Immutability**:
   - `CatalogSortOrder` and `PredicateRule` variants use stable, append-only discriminants and string-tagged serde identifiers (`#[serde(tag = "kind", rename_all = "snake_case")]`). Existing variants are never renumbered or deleted.
4. **Deterministic SQL-vs-In-Memory Parity**:
   - Every `SmartAlbumQuery` executes identically whether compiled to parameterized SQLite (`query_smart_album`) or evaluated in Rust memory (`evaluate_smart_album_query`), enforced by parity tests in `firstproof-core`.
5. **Non-Blocking I/O & First-Responder Shielding**:
   - Batch XMP sidecar writes run asynchronously on background utility tasks/queues (`XmpSyncCoordinator` / Rust batch sync), never stalling drag-and-drop UI frames.
   - All text inputs (album creation/edit sheets, Smart Album rule inputs) remain shielded from single-key shortcuts (`1`..`5`, `P`, `X`, `U`, `C`, `Z`).

---

## 3. Data Model & Serialization

### 3.1 XMP Sidecar Encoding (`pm:collections`)
Inside the existing First Proof namespace (`pm`, `https://firstproof.photo/ns/pm/1.0/`) in `firstproof-engine/src/xmp.rs`:

- **Element**: `<pm:collections>...</pm:collections>` (omitted cleanly when `collections` is empty).
- **Format**: Semicolon-delimited entries of `<percent-encoded-album-name>=<position>`, where:
  - Album names are UTF-8 percent-encoded (preserving spaces as `%20`, `=`, `;`, `%`, and non-ASCII characters losslessly).
  - `<position>` is a 0-based `u32` integer ordering index within that album.
  - Example: `<pm:collections>Kyoto%20Monochrome=0;Print%20Run%202026=12</pm:collections>`
- **Why this format**: Mirrors `curveMaster` (`serialize_curve_points`) as a single compact property under `pm:`, avoids complex nested `rdf:Bag`/`rdf:Seq` merge issues, roundtrips cleanly through `roxmltree` + `xmp-writer`, and prevents album name punctuation from corrupting parsing.

### 3.2 Lossless Preservation in Existing Sync Paths
- **`XmpData` (`firstproof-engine/src/xmp.rs`)**: Add `pub collections: Vec<CollectionMembership>` (`#[serde(default)]`).
- **`XmpDataRecord` (`firstproof-core/src/lib.rs`)**: Add `pub collections: Vec<CollectionMembership>`.
- **`XmpSyncCoordinator.swift` (`FirstProofApp`)**: Preserve `existingXmp?.collections ?? []` when syncing develop edits, ratings, flags, or IPTC metadata—mirroring how `asShotTemperature` / `keywords` are preserved today.
- **Web (`firstproof-wasm/src/lib.rs`, `PhotoLoaderService.ts`)**: Expose optional `collections?: CollectionMembership[]` on `XmpData` / `XmpPayload`; preserve `existingXmp.collections` when `autoSaveSidecar` or `saveEditsAndMetadata` writes `.xmp` back to disk so Web sessions never strip desktop album tags.

### 3.3 SQLite Schema (`firstproof-core/src/db.rs`)
```sql
CREATE TABLE IF NOT EXISTS albums (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL UNIQUE COLLATE NOCASE,
    description TEXT,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS album_photos (
    album_id INTEGER NOT NULL,
    file_path TEXT NOT NULL,
    position INTEGER NOT NULL,
    added_at INTEGER NOT NULL,
    PRIMARY KEY (album_id, file_path),
    FOREIGN KEY (album_id) REFERENCES albums(id) ON DELETE CASCADE,
    FOREIGN KEY (file_path) REFERENCES photos(file_path) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_album_photos_order
    ON album_photos(album_id, position ASC, file_path ASC);

CREATE TABLE IF NOT EXISTS smart_albums (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL UNIQUE COLLATE NOCASE,
    query_json TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);
```

- **Migrations**: Execute `ALTER TABLE albums ADD COLUMN description TEXT;` safely on `init_schema` for any pre-existing schema.
- **Catalog Path Note**: Because `photos.file_path` uses `ON DELETE CASCADE`, removing a missing/trashed photo automatically cleans `album_photos`. Renaming/moving files via `export_portable_package` or `import_to_library` preserves `pm:collections` in `.xmp` sidecars.

### 3.4 Portable Catalog Manifest (`.firstproof/collections.json`)
- Album descriptions (`albums.description`) and Smart Album recipes (`smart_albums`) are catalog-level rather than per-photo properties, so repeating long album descriptions inside every photo's `.xmp` would be wasteful and prone to drift.
- Whenever a manual album's metadata (`name`, `description`) or a Smart Album recipe is created, updated, or deleted, `firstproof-core` writes a lightweight JSON manifest alongside `catalog.db` at `<catalog_dir>/.firstproof/collections.json`.
- On `Database::open(...)` / `index_folder(...)`, if `collections.json` exists next to `catalog.db`, missing Smart Album recipes and album `description` strings are restored automatically—honoring ADR-0005's *"deleting `catalog.db` never causes user data loss"* guarantee on both Main Library and external drives.

---

## 4. Shared Rust Engine & Core API

### 4.1 `firstproof-engine/src/catalog.rs` Extensions
- **Manual Collections**:
  - `CollectionMembership { pub album_name: String, pub position: u32 }` (`uniffi::Record`, `Serialize`, `Deserialize`).
  - `AlbumRecord { pub id: i64, pub name: String, pub description: Option<String>, pub photo_count: u32, pub created_at: i64, pub updated_at: i64 }`.
  - `CatalogSortOrder` (`uniffi::Enum`, append-only): `DateNewest`, `DateOldest`, `FileName`, `RatingDescending`, `CustomSequence`.
  - `serialize_collections(&[CollectionMembership]) -> String` and `parse_collections(&str) -> Vec<CollectionMembership>`.
  - `sort_photos_in_memory(...)` supporting `CatalogSortOrder`.

- **Smart Albums AST (`#[serde(tag = "kind", rename_all = "snake_case")]`)**:
  - `MatchMode`: `All` (`AND`) | `Any` (`OR`).
  - `SmartAlbumQuery { pub match_mode: MatchMode, pub rules: Vec<PredicateRule> }`.
  - `SmartAlbumRecord { pub id: i64, pub name: String, pub query: SmartAlbumQuery, pub match_count: u32, pub created_at: i64, pub updated_at: i64 }`.
  - Initial `PredicateRule` variants (string-tagged JSON for forward compatibility):
    - `Rating { op: NumericOp, value: i32 }` (`Eq`, `Gte`, `Lte`, `Unrated`)
    - `Status { op: EqualityOp, value: String }` (`"pick"`, `"reject"`, `"none"`)
    - `Camera { op: StringMatchOp, value: String }` (matches canonical `format_camera_display_name`)
    - `Lens { op: StringMatchOp, value: String }`
    - `FocalLength { min_mm: Option<f32>, max_mm: Option<f32> }`
    - `CaptureDate { start_unix: Option<i64>, end_unix: Option<i64> }`
    - `HasEdits { value: bool }`
    - `RawOnly { value: bool }`
    - `Keyword { op: StringMatchOp, value: String }` (case-insensitive substring / token check)
    - `InAlbum { album_name: String, negate: bool }` (compiled via `EXISTS (SELECT 1 FROM album_photos ...)` — establishing the exact many-to-many SQL pattern for Story 5.4's `Classification`, `Person`, and `GeoBounds` rules).

### 4.2 `firstproof-core/src/db.rs` & `lib.rs` (UniFFI)
- **Album Operations**:
  - `list_albums() -> Vec<AlbumRecord>`
  - `create_album(name: String, description: Option<String>) -> Result<AlbumRecord, FirstProofError>`
  - `update_album(album_id: i64, name: String, description: Option<String>) -> Result<AlbumRecord, FirstProofError>` (if `name` changed, updates SQLite + `.firstproof/collections.json` and batch-rewrites affected photos' `.xmp` `pm:collections`)
  - `delete_album(album_id: i64) -> Result<(), FirstProofError>` (deletes SQLite album, updates `.firstproof/collections.json`, and strips membership from affected `.xmp` files)
  - `add_photos_to_album(album_id: i64, file_paths: Vec<String>) -> Result<u32, FirstProofError>` (appends at `max(position) + 1`, syncs `.xmp`)
  - `remove_photos_from_album(album_id: i64, file_paths: Vec<String>) -> Result<u32, FirstProofError>` (compacts positions `0..N-1`, syncs `.xmp`)
  - `reorder_album_photos(album_id: i64, ordered_file_paths: Vec<String>) -> Result<(), FirstProofError>` (updates `position = 0..N-1` in one WAL transaction and syncs `.xmp` for moved items)
  - `reset_album_sequence(album_id: i64, sort_order: CatalogSortOrder) -> Result<Vec<PhotoRecord>, FirstProofError>` (sorts the album's photos by `sort_order`, persists `position = 0..N-1` in one WAL transaction, syncs `.xmp` `pm:collections`, and returns the re-baselined list)
  - `get_album_photos(album_id: i64) -> Vec<PhotoRecord>` (ordered by `position ASC, file_path ASC`)
- **Smart Album Operations**:
  - `list_smart_albums() -> Vec<SmartAlbumRecord>` (computes live `match_count` per recipe)
  - `save_smart_album(id: Option<i64>, name: String, query: SmartAlbumQuery) -> Result<SmartAlbumRecord, FirstProofError>`
  - `delete_smart_album(id: i64) -> Result<(), FirstProofError>`
  - `query_smart_album(query: SmartAlbumQuery, raw_only: bool, sort_order: CatalogSortOrder) -> Vec<PhotoRecord>` (strictly parameterized rusqlite bindings—never string-interpolated user values)
  - `count_smart_album_matches(query: SmartAlbumQuery, raw_only: bool) -> u32` (for live rule preview in `SmartAlbumEditorSheet`)
- **Indexer Integration (`db.rs`)**:
  - During `FullExtract` and `XmpOnlyRefresh` (`CURRENT_METADATA_VERSION = 3`), parse `xmp_data.collections`:
    - Auto-create missing `albums` rows (`INSERT OR IGNORE INTO albums ...`), attach any `description` from `.firstproof/collections.json`, and sync `album_photos` memberships/positions to match the photo's `.xmp` sidecar.

---

## 5. macOS Native UX & Interaction Design (`FirstProofApp`)

### 5.1 Sidebar Scope & Sections (`LibrarySidebarView.swift`)
Extend `LibraryScope` in `AppViewModel.swift`:
- `.mainLibrary`
- `.session(folderPath: String)`
- `.album(id: Int64, name: String)` *(scoped to the currently open catalog's DB)*
- `.smartAlbum(id: Int64, name: String)`

Sidebar layout inside the existing vertical `ScrollView`:
1. `MAIN LIBRARY` (`All Photos`)
2. `PROJECT SESSIONS`
3. `ALBUMS` (collapsible, `+` button to create album with Title + optional Description; right-click `Edit Details...`, `Reset Sequence ▸`, `Delete Album...`; accepts photo drops from Grid to add photos into that album)
4. `SMART ALBUMS` (collapsible, `+` button to open `SmartAlbumEditorSheet`; right-click `Edit Rules...` / `Duplicate` / `Delete Smart Album...`)
5. `CAMERAS` (existing collapsible top-5 list)
6. `FILTERS` (stars & pick/reject flags — compose cleanly on top of any active scope, including Albums & Smart Albums)

When an Album with a non-empty `description` is selected, display a quiet, understated description strip beneath the Grid toolbar header (`lineLimit(2)` with popover/edit affordance).

### 5.2 Grid Sort Bar, Temporary Sorting, `Reset Sequence` & Drag-and-Drop (`CanvasView.swift`, `PhotoGridCollectionView.swift`)
- **Sort Picker in Grid Toolbar**: Compact menu/picker (`Custom Sequence`, `Date Newest`, `Date Oldest`, `File Name`, `Rating`).
  - `Custom Sequence` is shown/enabled when viewing a Manual Album and automatically selected when clicking a Manual Album (restoring the previous non-album sort order when returning to `All Photos`, `Session`, or `Smart Album`).
- **Non-Destructive Temporary Sorting vs. Explicit Sequence Reset**:
  - Switching the Sort Picker inside a Manual Album from `Custom Sequence` to `Date Oldest`, `Date Newest`, `File Name`, or `Rating` **temporarily views** the album in that order without mutating persisted `position` values. Switching back to `Custom Sequence` restores the curated order intact.
  - Both the Album's sidebar context menu and the Grid Sort menu (when inside a Manual Album) expose:
    - **`Reset Sequence ▸`**: `Capture Date (Oldest First)`, `Capture Date (Newest First)`, `File Name`, `Rating` — calls `resetAlbumSequence(albumId, sortOrder)` (with a brief confirmation alert if photos already have a custom sequence) and switches back to `Custom Sequence`.
    - **`Save Current Order as Custom Sequence`** (shown when currently viewing a Manual Album under a non-custom sort) — persists the visible order as `position = 0..N-1` and switches back to `Custom Sequence` so the photographer can drag-refine from there.
- **Drag-and-Drop Reordering (`NSCollectionViewDelegate`)**:
  - Enabled strictly when `currentScope` is `.album(...)` AND `sortOrder == .customSequence` AND no sidebar sub-filters (`cameraFilter`, `ratingFilter`, `statusFilter`, `rawOnlyFilter`) are hiding sequence items (if a sub-filter is active, show a quiet tooltip/banner `"Clear filters to reorder print sequence"` so hidden positions are never scrambled).
  - Supports single-item or multi-selection drag within `PhotoGridCollectionView` via `NSCollectionView`'s native `canDragItemsAt`, `pasteboardWriterForItemAt`, `validateDrop`, and `acceptDrop` (registering internal UTI `photo.firstproof.grid-item` alongside existing URL drops).
  - Updates `viewModel.photos` / `filteredPhotos` optimistically for zero-lag 60 FPS drop feedback, then persists `reorderAlbumPhotos` + `.xmp` `pm:collections` sync asynchronously in the background.

### 5.3 Grid/Filmstrip Context Menus & Smart Album Sheet
- **Context Menu**: Add `Add to Album ▸` submenu (listing existing albums + `"New Album from Selection..."`) and, when inside an album, `Remove from "<Album>"`.
- **`SmartAlbumEditorSheet.swift`**:
  - Name field + `Match [All | Any] of the following rules` picker.
  - Dynamic rule rows (`+` / `−`), each adapting its operator and value control to the chosen field (star picker for Rating, segmented status for Pick/Reject/Unflagged, dropdown/suggestions from catalog values for Camera & Lens, numeric range for Focal Length, date pickers for Capture Date, toggles for `Has Edits` / `RAW Only`, text field for Keyword, album picker for `In Album`).
  - Live `"Matching Photos: N"` footer pill powered by `countSmartAlbumMatches`.

### 5.4 Forward Compatibility: Narrative Photo Essays (Story 5.8)
Story 5.3 intentionally models Manual Albums with `name` (Title), `description`, and ordered `album_photos` so the upcoming **Story 5.8 (Narrative Photo Essays & Editorial Sequencing)** builds directly on top without reworking core storage:
- **What Story 5.3 stores**: Album title, album description, and photo sequence positions (`pm:collections` + `album_photos`).
- **What Story 5.8 adds later**: An editorial sequence/block layer (interleaved narrative text paragraphs between photos, an optional `"Show Photo Captions"` toggle rendering each photo's `dc:description` underneath, and future GPS route/map blocks) stored in a portable album-level manifest alongside `.firstproof/` rather than duplicating multi-paragraph essay prose inside every photo's `.xmp`.

---

## 6. Incremental Delivery & Verification Plan

### Increment 2 — Manual Albums, Custom Print Sequencing & Dual XMP Sync
1. Author `docs/adr/0007-manual-collections-xmp-and-smart-album-recipes.md` and register in `docs/adr/README.md`.
2. Implement `CollectionMembership`, `AlbumRecord`, `CatalogSortOrder`, `serialize_collections` / `parse_collections`, and XMP roundtrip in `firstproof-engine` + `firstproof-wasm` + `PhotoLoaderService.ts`.
3. Implement SQLite `albums` / `album_photos` (with `description`), `.firstproof/collections.json` album-description mirror, `CURRENT_METADATA_VERSION = 3` XMP collection backfill, and UniFFI CRUD/reorder/`reset_album_sequence` methods in `firstproof-core`; rebuild bridge (`make build-bridge`).
4. Implement macOS sidebar `ALBUMS`, Sort Picker (`Custom Sequence` + `Reset Sequence`), context menus, `XmpSyncCoordinator` collection preservation, and `NSCollectionView` drag-and-drop sequence reordering.
5. **Tests**:
   - Rust: `serialize_collections` / `parse_collections` edge cases (spaces, `=`, `;`, `%`, Unicode); XMP roundtrip; SQLite album CRUD, `reorder_album_photos`, `reset_album_sequence`, cascade delete, and full `catalog.db` wipe + re-index reconstruction from `.xmp` sidecars + `collections.json`.
   - Web: `PhotoLoaderService` preserves `pm:collections` on sidecar save (`vitest`).
   - Swift: `AlbumCollectionTests.swift` covering album creation/description, adding/removing photos, temporary sorting vs `Custom Sequence`, `resetAlbumSequence`, reorder persistence, and filter-guard checks.

### Increment 3 — Dynamic Smart Albums & 5.4-Ready Predicate Engine
1. Implement `SmartAlbumQuery` AST, parameterized SQL compiler, in-memory evaluator, `smart_albums` table, and `.firstproof/collections.json` Smart Album recipe mirror in `firstproof-engine` + `firstproof-core`; rebuild bridge.
2. Implement macOS `SMART ALBUMS` sidebar section, `SmartAlbumEditorSheet.swift`, and live match counts.
3. **Tests**:
   - Rust: SQL-vs-in-memory parity suite covering every `PredicateRule` variant, `All` vs `Any` composition, `InAlbum` (`EXISTS`), `HasEdits`, `RawOnly`, date/focal-length ranges, SQL injection/special-character safety, and `collections.json` recovery after deleting `catalog.db`.
   - Swift: `SmartAlbumTests.swift` covering CRUD, live count evaluation, and scope switching + sidebar sub-filter composition.

---

## 7. Open Decisions for Approval

Before starting Increment 2 implementation, please confirm these four design choices:

1. **XMP Collection Property (`pm:collections`)**: Store manual album memberships and sequence positions in `<pm:collections>Album%20Name=pos;...</pm:collections>` under the First Proof `pm:` namespace (keeping `dc:subject` strictly for IPTC keywords, with lossless preservation in `XmpSyncCoordinator.swift` and Web `PhotoLoaderService.ts`). *(Recommended.)*
2. **Portable Catalog Manifest (`.firstproof/collections.json`)**: Mirror album descriptions and Smart Album recipes into a small JSON file beside `catalog.db` so wiping `catalog.db` or moving external drives preserves album descriptions and Smart Albums without bloating per-photo `.xmp` sidecars. *(Recommended.)*
3. **Auto-Sort, Temporary Sort & `Reset Sequence`**: Selecting a Manual Album defaults the Grid sort picker to `Custom Sequence`; switching to `Date Oldest` / `Date Newest` / `File Name` / `Rating` is a non-destructive temporary view, while `Reset Sequence ▸` (and `Save Current Order as Custom Sequence`) explicitly overwrites saved positions and syncs `.xmp`. Drag-reordering stays disabled while sidebar filters hide sequence items. *(Recommended.)*
4. **Album `description` + Narrative Essays Split**: Include optional album `description` in Story 5.3 Increment 2, and defer interleaved text paragraphs, toggleable `dc:description` photo captions, and future travel route/map blocks to **Story 5.8 (Narrative Photo Essays)**. *(Recommended.)*
