# ADR-0007: Manual Collections in XMP (`pm:collections`) & Portable Catalog Manifest

- **Status**: Accepted
- **Date**: 2026-12-05
- **Deciders**: blikkie, Antigravity
- **Consulted / Impacted Subsystems**: `firstproof-engine`, `firstproof-core`, `firstproof-wasm`, `FirstProofApp`, `web`

## Context & Problem Statement
[ADR-0005](0005-xmp-sidecars-archival-truth-sqlite-ephemeral-index.md) establishes that deleting `catalog.db` must never cause user data loss. Story 5.3 introduces photographer-curated manual albums with custom print-sequence ordering, album descriptions, and named Smart Album recipes. We need an archival storage strategy that preserves album memberships and sequences per photo without polluting IPTC keywords or repeating catalog-level metadata in every photo's sidecar.

## Decision Drivers
- **Zero lock-in / rebuildable index**: Wiping `catalog.db` or opening a folder on another workstation must reconstruct manual albums, print sequences, album descriptions, and Smart Album recipes intact.
- **IPTC cleanliness**: Standard `dc:subject` keywords must remain strictly photographer keywords rather than mixing in internal collection tokens.
- **Minimal sidecar churn**: Renaming an album description or editing a Smart Album query should not rewrite thousands of photo `.xmp` files.

## Considered Options
- **Option 1**: Store albums and Smart Albums exclusively inside SQLite (`catalog.db`).
- **Option 2**: Encode manual albums into `dc:subject` hierarchical keywords and embed Smart Album definitions in every `.xmp` sidecar.
- **Option 3**: Store per-photo manual album memberships and sequence positions in `<pm:collections>` inside each photo's `.xmp` sidecar, and mirror catalog-level metadata (album descriptions and Smart Album recipes) in a portable JSON manifest beside `catalog.db` (`.firstproof/collections.json`), using SQLite as the fast query index.

## Decision Outcome
Chosen option: **Option 3 (Per-photo `pm:collections` + `.firstproof/collections.json` manifest)** because it keeps per-photo membership/order durable and interoperable alongside each negative's `.xmp` (matching ADR-0005) while storing catalog-wide descriptions and predicate recipes once in a human-readable, portable manifest.

- **XMP encoding**: `<pm:collections>Album%20Name=pos;...</pm:collections>` under `https://firstproof.photo/ns/pm/1.0/`, percent-encoding spaces and delimiters (`%`, `=`, `;`, newlines) and omitting the element when empty.
- **Lossless Web & macOS sync**: Both `XmpSyncCoordinator.swift` and `PhotoLoaderService.ts` / `firstproof-wasm` preserve `collections` on unrelated develop or metadata writes.

### Positive Consequences
- Full manual album reconstruction (names, descriptions, and custom sequence order) from `.xmp` + `.firstproof/collections.json` after deleting `catalog.db`.
- Clean separation between IPTC `dc:subject` keywords and First Proof print-run collections.
- Instant XMP-only catalog backfill via `CURRENT_METADATA_VERSION` without re-opening RAW files.

### Negative Consequences & Accepted Trade-offs
- Adding/reordering photos in a manual album updates the `.xmp` sidecars of the affected photos (mitigated by background WAL + async sidecar writes only for changed positions).
- Moving a single photo file between folders preserves its `pm:collections` membership, whereas catalog-level album `description` and Smart Album queries live per catalog in `.firstproof/collections.json`.

## Implementation Links & Code Anchors
- Collection serialization & AST: [firstproof-engine/src/catalog.rs](../../firstproof-engine/src/catalog.rs)
- XMP serialization: [firstproof-engine/src/xmp.rs](../../firstproof-engine/src/xmp.rs)
- SQLite & manifest sync: [firstproof-core/src/db.rs](../../firstproof-core/src/db.rs)
