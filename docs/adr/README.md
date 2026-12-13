# Architecture Decision Records (ADRs)

This directory documents the foundational architectural decisions for First Proof. Each record captures the context, considered options, decision rationale, and accepted trade-offs for a non-trivial choice.

---

## ⚡ Agent Token-Defense & Usage Protocol
1. **Never read all ADR files indiscriminately**: Reading every ADR will rapidly deplete your token context.
2. **Read the Index Table first**: When working on an existing subsystem, consult only the table below to check if a relevant ADR exists.
3. **Targeted Reading**: If (and only if) an ADR directly impacts your current task, read that single file (`docs/adr/NNNN-....md`).
4. **When to Record a New ADR**: When proposing or implementing a significant architectural choice (new technology, serialization format, inter-process protocol, or rejecting an obvious convention), author a new ADR using [`template.md`](template.md), assign the next sequential number, and register it in the table below.

---

## ADR Index

| Number | Title | Status | Date | Subsystems / Scope | Summary |
| :--- | :--- | :--- | :--- | :--- | :--- |
| [0001](0001-record-architecture-decisions.md) | Record Architecture Decisions | Accepted | 2026-11-03 | All / Docs / Agents | Establishes lightweight ADR practice with token-defense rules for agents. |
| [0002](0002-linear-rec2020-working-gamut-and-terminal-rgb-encoding.md) | Linear Rec.2020 Gamut & Terminal RGB | Accepted | 2026-03-15 | Color Science, Engine, Shaders | Develop pipeline runs in Linear Rec.2020; display conversion is strictly terminal. |
| [0003](0003-canonical-wgsl-naga-transpilation.md) | Canonical WGSL Naga Transpilation | Accepted | 2026-04-10 | Shaders, macOS Metal, WebGL | Author shaders once in WGSL; transpile to MSL and GLSL via Rust Naga CLI. |
| [0004](0004-dual-domain-performance-asymmetry.md) | Dual-Domain Performance Asymmetry | Accepted | 2026-03-20 | Viewport, Engine, Export | 2×2 Bayer box binning for 60 FPS viewport; full float CPU demosaicing for print export. |
| [0005](0005-xmp-sidecars-archival-truth-sqlite-ephemeral-index.md) | XMP Sidecars as Archival Truth | Accepted | 2026-03-25 | Metadata, Storage, Database | Standard `.xmp` files are durable truth; SQLite / localStorage are ephemeral indexes. |
| [0006](0006-canonical-rec2020-agx-and-subtractive-cusp-brilliance.md) | Canonical Rec.2020 AgX & Cusp Brilliance | Accepted | 2026-11-26 | Color Science, Engine, Shaders | Fixes Rec.2020 AgX inset/outset order and adds monotonic pre-tonescale subtractive cusp brilliance. |
| [0007](0007-manual-collections-xmp-and-smart-album-recipes.md) | Manual Collections in XMP & Manifest | Accepted | 2026-12-05 | Engine, Core, macOS, Web, Metadata | Stores per-photo album membership/order in `pm:collections` and catalog album descriptions/Smart Album recipes in `.firstproof/collections.json`. |
| [0008](0008-modular-catalog-and-observable-domain-stores.md) | Modular Catalog & Observable Domain Stores | Accepted | 2026-12-05 | Engine, Core, WASM, macOS | Splits `db.rs`/FFI monoliths, backs Swift sliders with canonical `edits: EditSettings` + workflow controllers, and retires pre-rename shims. |
| [0009](0009-native-linux-gtk4-and-shared-app-core.md) | Native Linux (GTK 4) & Shared App Core | Accepted | 2026-12-13 | Engine, App Core, Linux, Web, Android, macOS | Adopts GTK 4 + libadwaita (`gtk4-rs`/Blueprint), pure-Rust `firstproof-app-core` (Darkroom + Grid), normalized `schema.rs` sliders, Phase 1 `GtkGLArea` -> Phase 2 `wgpu`, and additive cross-platform rollout. |

