# Tech Spec: Web Darkroom Mobile Ergonomics & Touch Parity (`web/`)

## Status: Completed (Increments 1–4)
**Scope**: `web/index.html`, `web/src/style.css`, `web/src/controllers/`, `web/src/ToneCurveWidget.ts`, `web/src/HistogramWidget.ts`, `web/src/main.ts`
**Related Docs**:
- [web_architecture.md](../architecture/web_architecture.md)
- [viewport_geometry_and_gestures.md](viewport_geometry_and_gestures.md)
- [mobile_darkroom_parity.md](mobile_darkroom_parity.md)

---

## 1. Executive Summary & Root Causes of Mobile Unusability

Auditing the Web Darkroom (`web/`) on mobile viewports (`<= 768px`) shows why develop slider panels are currently unreachable and scrolling appears locked:

1. **Height-Budget Collapse in the Flex Column**:
   `body.darkroom-body` and `.app-layout` lock the page to `100dvh; overflow: hidden` (`web/src/style.css:32-49`). Under `@media (max-width: 768px)`, `.viewport-main` claims `flex: 1 1 52vh` while `.inspector-sidebar` is capped at `max-height: 48vh; overflow: hidden` (`web/src/style.css:1767-1806`). Inside that ~340–380 px inspector box, four fixed non-scrolling blocks sit permanently above `.inspector-scroll` (`web/index.html:743-765`):
   - `.metadata-header-card` (~92 px)
   - `#histogram-root` (~138 px)
   - `.rating-flag-toolbar` (~44 px)
   - `.workspace-tab-bar` (~46 px)
   Together they consume ~320 px, leaving 0–50 px for `.inspector-scroll`. Dragging on any of the pinned header blocks above `.inspector-scroll` cannot scroll the panel because both `.inspector-sidebar` and `body` set `overflow: hidden`.
2. **Metadata Drawer Displaces the Canvas**:
   `#metadata-sidebar` uses a fixed `width: 320px` flex item (`web/src/style.css:476-485`), pushing `.viewport-main` off narrow mobile screens instead of opening over the workspace.
3. **Top Header Overflow on Narrow Viewports**:
   `#darkroom-header-actions` places 9 controls alongside `.header-brand` and `.header-mode-nav` (`web/index.html:65-121`), overflowing the top bar horizontally.
4. **Mouse-Only Interactive Canvas & Curve Listeners**:
   - `CanvasViewportController.ts` listens to `wheel` (`ctrlKey`), `mousedown`, and `mousemove` instead of multi-touch Pointer Events (`pointerdown` / `pointermove` / `pointerup`).
   - `ToneCurveWidget.ts` listens to `mousedown` / `mousemove`, `HistogramWidget.ts` uses `mousemove`, and `#btn-original-peek` binds `mousedown`.

---

## 2. Architectural Invariants

1. **Pinned, Capped-Height Photo Canvas on Portrait Mobile**:
   The photo canvas must remain visible at the top of the screen while adjusting sliders. Portrait captures letterbox horizontally inside an explicitly capped viewport height (`36dvh`–`42dvh`, `min-height: 200px`, `flex: 0 0 auto`) so they never crowd out controls—matching native Android's `PortraitEditLayout` in `EditView.kt`.
2. **Guaranteed Scrollable Slider Deck**:
   `.inspector-scroll` must receive `flex: 1 1 0; min-height: 0; overflow-y: auto; overscroll-behavior: contain; touch-action: pan-y;` with at most `.workspace-tab-bar` sticky above it.
3. **Pointer Events for Direct-Manipulation Surfaces**:
   Interactive canvases (`#canvas-wrapper`, `#tone-curve-canvas`, histogram scrub, floating `ORIG` pill) must bind Pointer Events with `setPointerCapture` where appropriate and `touch-action: none` so touch gestures never fight browser scrolling. Range sliders use `touch-action: pan-y` so vertical scrolling takes precedence over accidental slider nudges.
4. **Zero Desktop Regression (`> 768px`)**:
   All responsive layout changes must remain scoped cleanly under mobile/coarse-pointer media queries so desktop workstation ergonomics remain intact.
5. **Small, Cleanly Scoped Commits**:
   Each increment below ships as a standalone, tested, independently reviewable commit.

---

## 3. Incremental Execution Plan

### Increment 1 — Mobile Vertical Height Budget, Collapsible Chrome & Slide-Over Metadata Drawer
**Goal**: Unblock reaching and scrolling every develop slider panel while keeping the photo canvas visible above controls on portrait phones.

- **Changes (`web/src/style.css`, `web/index.html`, `web/src/HistogramWidget.ts`, `web/src/main.ts`)**:
  - Under `@media (max-width: 768px)`:
    - Cap `.viewport-main` to `flex: 0 0 auto; height: 38dvh; min-height: 200px; max-height: 42dvh;` so portrait photos letterbox horizontally without consuming the control area.
    - Make `.inspector-sidebar` fill the remaining height (`flex: 1 1 0; min-height: 0; max-height: none;`) and configure `.inspector-scroll` with `flex: 1 1 0; min-height: 0; overflow-y: auto; overscroll-behavior: contain; touch-action: pan-y;`.
    - Hide duplicate `.metadata-header-card` inside `.inspector-sidebar` on `<= 768px` (all EXIF + IPTC fields are available in the `Info` drawer).
    - Slim `.filmstrip-container` to a compact ~52 px horizontal thumbnail rail by hiding `.filmstrip-header` on mobile.
    - Collapse `#histogram-root` by default on `<= 768px` behind a compact 1-line toggle strip (`HISTOGRAM`), matching Android's `DarkroomHistogramBar`.
    - Convert `#metadata-sidebar` into a fixed slide-over overlay drawer (`position: fixed; z-index: 40;`) with close affordance so opening metadata never shoves the canvas off-screen.
- **Verification**:
  - `make lint-web` (`biome check` + `tsc --noEmit`) and `make test-web`.
  - Manual phone/DevTools viewport check at `390×844` confirming a 3:4 portrait frame stays visible at the top while all Tone, Color, Curve, Film/Print, Detail, and Optics sliders scroll smoothly.

### Increment 2 — Compact Mobile Header & Floating Canvas Original-Peek Pill
**Goal**: Eliminate horizontal header clutter on narrow phones and place frequent canvas actions within thumb reach.

- **Changes (`web/index.html`, `web/src/style.css`, `web/src/main.ts`, `web/src/controllers/InspectorSyncController.ts`)**:
  - Under `@media (max-width: 768px)`:
    - Keep high-frequency actions visible in `#darkroom-header-actions` (`Open`, `Crop`, `Export`) and group secondary tools (`Sample Shoot`, `Info`, `Rotate CCW/CW`, `Parity Audit`) into a compact `⋯` overflow menu.
    - Hide `#btn-shortcuts` and desktop-only shortcut keycap hints (`(\)`, `(C)`, `(I)`).
  - Add a floating bottom-right `ORIG` press-and-hold pill over `#canvas-wrapper` bound to Pointer Events (`pointerdown` / `pointerup` / `pointercancel` with `touch-action: none`), matching Android's `DarkroomCanvasBadges.kt`.
- **Verification**:
  - Vitest behavioral test covering `ORIG` pill `pointerdown`/`pointerup`/`pointercancel` state lifecycle and mobile overflow menu toggle.
  - `make lint-web` and `make test-web`.

### Increment 3 — Unified Touch Pointer Events (Canvas Pinch/Pan, Tone Curve, Histogram & Sliders)
**Goal**: Deliver native-feeling touch parity across every interactive darkroom surface.

- **Changes (`web/src/controllers/CanvasViewportController.ts`, `web/src/ToneCurveWidget.ts`, `web/src/HistogramWidget.ts`, `web/src/style.css`)**:
  - Upgrade `CanvasViewportController.ts` from mouse/wheel-only handlers to Pointer Events (`touch-action: none` on `#canvas-wrapper`):
    - Two-finger pinch-to-zoom anchored at pinch centroid up to `Math.max(16.0, target100 * 8.0)`.
    - One-finger pan whenever `zoomScale > 1.01`, clamped symmetrically within viewport bounds.
    - Double-tap toggle between `1.0×` fit and `100%` 1:1 sensor pixel peep, plus clickable `#zoom-badge` reset when zoomed.
    - Single-finger horizontal swipe (`zoomScale <= 1.01`) to step between filmstrip frames cleanly without fighting pinch gestures.
  - Upgrade `ToneCurveWidget.ts` from `mousedown`/`mousemove` to `pointerdown`/`pointermove`/`pointerup`/`pointercancel` with `setPointerCapture` and `touch-action: none`.
  - Upgrade `HistogramWidget.ts` scrubbing to Pointer Events and apply `touch-action: pan-y` on range inputs so scrolling a deck vertically doesn't accidentally alter slider values.
- **Verification**:
  - Vitest behavioral tests for multi-pointer pinch/pan, zoomed single-finger pan clamp, double-tap toggle, and Tone Curve pointer dragging.
  - `make lint-web` and `make test-web`.

### Increment 4 — Landscape Phone / Compact Tablet Split & Safe-Area Polish
**Goal**: Support landscape mobile darkroom editing cleanly without cutout or home-indicator overlap.

- **Changes (`web/index.html`, `web/src/style.css`, `web/src/controllers/CanvasViewportController.ts`)**:
  - Add `@media (max-width: 900px) and (orientation: landscape)` returning `.workspace-container` to a 2-column split (canvas + filmstrip left ~55%, sticky-tab scrollable inspector right ~45%).
  - Update `<meta name="viewport" ...>` with `viewport-fit=cover` and add `env(safe-area-inset-*)` padding for notch/Dynamic Island and home-indicator clearance.
  - Verify `ResizeObserver` triggers WebGL canvas DPR resize and `clampPanOffset()` cleanly across portrait <-> landscape rotation.
- **Verification**:
  - `make lint-web`, `make test-web`, and manual rotation test at `844×390` <-> `390×844`.
