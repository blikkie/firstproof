# Tech Spec: Android AI Harness, Token Defense & Modularity

## Status: Completed (Increments 1–4)
**Scope**: `.agents/`, `scripts/`, `Makefile`, `android/`, `firstproof-engine/src/shader/`, `firstproof-core/src/bin/cli.rs`
**Related Specs**:
- [mobile_darkroom_parity.md](mobile_darkroom_parity.md) (Mobile Darkroom Feature Parity — Increments 0–7)
**Related ADRs**:
- [ADR-0001](../adr/0001-record-architecture-decisions.md) (Record Architecture Decisions & Agent Token Defense)
- [ADR-0003](../adr/0003-canonical-wgsl-naga-transpilation.md) (Canonical WGSL Naga Transpilation)

---

## 1. Problem Statement & Measured Root Causes

AI-assisted development in `android/` has been measurably slower and more context-heavy than in `firstproof-core/`, `FirstProofApp/`, and `web/`. Auditing the repository identified four structural causes:

1. **Unguarded Generated Code (45% of `android/` tracked lines)**:
   - [pre_tool_view_file.py](../../.agents/hooks/pre_tool_view_file.py) blocks `firstproof_core.swift` and `firstproof_engine.swift`, but leaves 13,268 lines of generated Android files unprotected:
     - `android/app/src/main/java/uniffi/firstproof_core/firstproof_core.kt` (6,505 lines)
     - `android/app/src/main/java/uniffi/firstproof_engine/firstproof_engine.kt` (2,967 lines)
     - `android/app/src/main/assets/shaders/darkroom.frag.glsl` (2,669 lines)
     - `android/app/src/main/kotlin/photo/firstproof/camera/core/viewfinder/ViewfinderShader.kt` (1,127 lines of embedded GLSL string literal inside `src/main/kotlin/`)
   - Unscoped searches in `android/` also match `android/app/build/intermediates/`, duplicating `darkroom.frag.glsl` and merged resource XMLs.
2. **Monolithic God-Files Colliding with the 80–120 Line Slice Rule**:
   - `CameraService.kt` (2,088 lines, 53 methods), `MainScreenViewModel.kt` (1,328 lines, 114 methods), `EditModalSheets.kt` (786 lines), `EditDecks.kt` (785 lines), and `DarkroomGlRenderer.kt` (726 lines) force 8–20 sliced reads per turn and pull unrelated Camera and Darkroom state into every edit.
   - `EditView.kt` (372 lines) duplicates the entire darkroom layout wiring across `PortraitEditLayout` and `LandscapeEditLayout`.
3. **High-Friction Build, Sandbox & FFI Feedback Loop**:
   - `JAVA_HOME` (`/home/remco/android-studio/jbr`), `sdk.dir` (`/home/remco/Android/Sdk`), and `~/.gradle` live outside the default workspace sandbox, causing first-attempt Gradle failures on every fresh session because `AGENTS.md` omits Android build/sandbox guidance.
   - `(cd android && ./gradlew ...)` in `Makefile` and skills uses a subshell + `&&` chain, which defeats binary prefix-matching for command approvals.
   - `Makefile` hardcodes `*-apple-darwin` and has no target to regenerate Kotlin UniFFI bindings (`--language kotlin`).
   - `android/app/build.gradle.kts` loads `libfirstproof_core.so` from `../target/debug:../target/release` with no staleness check against Rust sources.
4. **False-Green Tests & Silent Error Masking**:
   - `MainScreenViewModel` subclasses `AndroidViewModel` and hard-instantiates five Android services in property initializers, making it untestable on the JVM. Consequently, `MainScreenViewModelTest.kt` (654 lines) never instantiates `MainScreenViewModel` and largely asserts Kotlin `data class .copy()` behavior.
   - `scripts/anti_slop_sensor.py` enforces FFI error propagation on Swift (`try? FirstProof...`) and zero shims on Web, but has no Kotlin check—allowing 30+ `catch (t: Throwable)` blocks that silently swallow JNA `UnsatisfiedLinkError`.

---

## 2. Architectural Invariants

1. **Zero Unguarded Generated Files**:
   Every generated file (UniFFI Swift/Kotlin bindings, Naga GLSL/TS shaders) must be blocked from direct agent reads in `.agents/hooks/pre_tool_view_file.py` and documented in `.agents/AGENTS.md`. Agents inspect `firstproof-core/src/lib.rs`, `firstproof-engine/src/lib.rs`, or `firstproof-engine/shaders/*.wgsl` instead.
2. **Shader Assets Over Embedded Kotlin Strings**:
   All Naga-transpiled Android shaders (`darkroom.frag.glsl`, `viewfinder.frag.glsl`) live in `android/app/src/main/assets/shaders/` and are loaded by thin (<150-line) Kotlin wrappers. Never embed multi-hundred-line GLSL literals in `.kt` source files.
3. **550-Line Modularity Ceiling**:
   Hand-written Kotlin files under `android/app/src/main/kotlin/` stay under 550 lines. Legacy oversized files are pinned by a downward-only ratchet in `scripts/anti_slop_sensor.py` until decomposed.
4. **Fail-Fast FFI Boundary**:
   Never catch `Throwable` or leave empty `catch` blocks around UniFFI/JNA calls. Catch only specific recoverable exceptions (`FirstProofException`, `IOException`), allowing `UnsatisfiedLinkError` and contract mismatches to fail loudly.
5. **Fresh Native `.so` Before JVM Tests**:
   Android JVM unit tests must verify that `target/debug/libfirstproof_core.so` (or `target/release/libfirstproof_core.so`) is present and newer than `firstproof-core/src` and `firstproof-engine/src`, failing immediately with the exact `cargo build -p firstproof-core` command if stale.
6. **Prefix-Matchable Inner-Loop Commands**:
   Always invoke Gradle directly as `android/gradlew -p android testDebugUnitTest --tests "<TestClass>"` (no `cd &&` or subshell wrappers).
7. **Testable Pure State Over `AndroidViewModel` Monoliths**:
   Business logic and state transitions for Darkroom editing and Camera presets live in pure Kotlin state controllers/reducers with injectable interfaces (zero `android.app.Application` dependency) so JVM tests exercise real logic rather than `.copy()` assertions.

---

## 3. Deterministic Sensors (Preventing Regression)

All sensors run in under 200 ms total inside `scripts/anti_slop_sensor.py` (invoked by `./scripts/check.sh`) or as a ~5 ms Gradle `doFirst` check:

| Sensor | Location | What It Enforces | Failure Mode Prevented |
| :--- | :--- | :--- | :--- |
| **Token-Defense Coverage** | `scripts/anti_slop_sensor.py` | Every generated UniFFI (`.swift`, `.kt`) and Naga shader (`.glsl`, `GeneratedGLSL.ts`, `CanonicalWGSL.ts`, `*Shader.kt` >300 lines) is listed in `.agents/hooks/pre_tool_view_file.py` | New generated files silently blowing up context windows |
| **Kotlin File-Size Ratchet** | `scripts/anti_slop_sensor.py` | Hand-written `.kt` files in `android/app/src/main/kotlin/` must be `<= 550` lines; existing oversized files are pinned to their current line count and may only shrink | Gradual regrowth of 1,000–2,000 line god-files |
| **Kotlin FFI Error-Swallowing** | `scripts/anti_slop_sensor.py` | Forbids `catch (...: Throwable)` and empty `catch (...) {}` blocks in `android/app/src/main/kotlin/` (unless explicitly marked `// allow-throwable: <reason>`) | JNA `UnsatisfiedLinkError` silently masked as fallback defaults |
| **Android Uniform Parity** | `scripts/anti_slop_sensor.py` | Extends `check_edit_settings_parity()` to verify `DarkroomUniformPacker.kt` packs every `EditSettings` uniform field present in `WebGLRenderer.ts` | New sliders wired on Web/macOS but silently no-op on Android GPU |
| **Host `.so` Freshness Gate** | `android/app/build.gradle.kts` | `testDebugUnitTest` `doFirst` checks that `target/debug/libfirstproof_core.so` exists and is newer than `firstproof-core/src` & `firstproof-engine/src` | Debugging stale Rust binaries during Android JVM test runs |
| **ViewModel Test Reality Check** | `scripts/anti_slop_sensor.py` | Enforces that `*ViewModelTest.kt` / `*StoreTest.kt` files instantiate or call the controller under test (activated in Increment 4) | 600+ lines of `.copy()` theater tests giving false-green CI |

---

## 4. Incremental Execution Tracker

- `[x]` **Increment 1**: Harness, Token Defense, Build Targets & Regression Sensors *(Zero runtime risk; immediate AI speedup)*
- `[x]` **Increment 2**: `ViewfinderShader` Asset Extraction & `EditView` / Deck Decomposition *(Cuts per-turn context reads 50–70%)*
- `[x]` **Increment 3**: Narrow Kotlin FFI Error Handling *(Eliminate 30+ `catch (t: Throwable)` masks)*
- `[x]` **Increment 4**: `MainScreenViewModel` & `CameraService` Decomposition + Real JVM Behavioral Tests *(Run after or alongside remaining `mobile_darkroom_parity.md` Increments 6–7)*

---

## 5. Increment Details & Verification Gates

### Increment 1 — Harness, Token Defense, Build Targets & Regression Sensors
- **Goal**: Immediately stop context bloat, eliminate sandbox/build guesswork, and install deterministic sensors before touching Android runtime code.
- **Files**:
  - `.agents/hooks/pre_tool_view_file.py`
  - `.agents/AGENTS.md`
  - `.agents/skills/firstproof-add-develop-adjustment/SKILL.md`
  - `.agents/skills/firstproof-build-and-bundle/SKILL.md`
  - `.agents/skills/firstproof-subsystem-parity/SKILL.md`
  - `.agents/skills/firstproof-code-review/SKILL.md`
  - `.agents/skills/firstproof-version-bump/SKILL.md`
  - `scripts/anti_slop_sensor.py`
  - `Makefile`
  - `android/gradle.properties`
  - `android/app/build.gradle.kts`
- **Changes**:
  - Block `firstproof_core.kt`, `firstproof_engine.kt`, `darkroom.frag.glsl`, `ViewfinderShader.kt`, `GeneratedGLSL.ts`, and `CanonicalWGSL.ts` in `pre_tool_view_file.py`.
  - Document Android in `AGENTS.md` (Section 3 Fast Inner Loop using `android/gradlew -p android testDebugUnitTest --tests ...`, Section 4 Universal Parity, Section 6 Token Defense) and update the 5 skills with accurate Android file paths (`darkroom.frag.glsl`, `DarkroomGlRenderer.kt`, `DarkroomUniformPacker.kt`, `EditDecks`).
  - Make `Makefile` host-aware for Linux/macOS `RUST_TARGET` and add `build-android-bridge` (`cargo build -p firstproof-core` + `uniffi-bindgen --language kotlin --no-format`).
  - Enable `org.gradle.parallel=true` in `android/gradle.properties` and add the `.so` freshness `doFirst` check in `android/app/build.gradle.kts`.
  - Add Token-Defense Coverage, Kotlin File-Size Ratchet, and Android Uniform Parity sensors to `scripts/anti_slop_sensor.py`. (Register the Kotlin `catch (Throwable)` sensor in warning/ratchet mode initially, then enforce strictly in Increment 3.)
- **Verification**:
  - `python3 scripts/anti_slop_sensor.py` passes cleanly.
  - `pre_tool_view_file.py` returns `decision: "deny"` when tested against `firstproof_core.kt` and `darkroom.frag.glsl`.
  - `android/gradlew -p android testDebugUnitTest --tests "photo.firstproof.camera.core.darkroom.DarkroomGlUniformPackerTest"` passes cleanly.

### Increment 2 — `ViewfinderShader` Asset Extraction & UI Deck Decomposition
- **Goal**: Remove the last 1,127-line generated `.kt` shader from `src/main/kotlin/` and break up the 785-line UI deck/sheet monoliths and duplicated `EditView` layouts.
- **Files**:
  - `firstproof-engine/src/shader/mod.rs`
  - `firstproof-core/src/bin/cli.rs`
  - `android/app/src/main/assets/shaders/viewfinder.frag.glsl` *(generated)*
  - `android/app/src/main/kotlin/photo/firstproof/camera/core/viewfinder/ViewfinderShader.kt` *(slimmed to ~100 lines)*
  - `android/app/src/main/kotlin/photo/firstproof/camera/ui/edit/decks/` *(split `EditDecks.kt` into `ToneCategoryDeck.kt`, `ColorCategoryDeck.kt`, `MediaCategoryDeck.kt`, `DetailCategoryDeck.kt`, `OpticsCategoryDeck.kt`, `CropCategoryDeck.kt`, `DeckComponents.kt`)*
  - `android/app/src/main/kotlin/photo/firstproof/camera/ui/edit/sheets/` *(split `EditModalSheets.kt` into one file per sheet)*
  - `android/app/src/main/kotlin/photo/firstproof/camera/ui/edit/EditView.kt` *(extract shared header, canvas wrapper, category ribbon, and deck dispatcher)*
- **Verification**:
  - `cargo run -p firstproof-core --bin firstproof-cli -- shaders --check` passes.
  - Remove `ViewfinderShader.kt`, `EditDecks.kt`, and `EditModalSheets.kt` from the file-size ratchet in `scripts/anti_slop_sensor.py`.
  - `android/gradlew -p android testDebugUnitTest` and `assembleDebug` pass.

### Increment 3 — Narrow Kotlin FFI Error Handling
- **Goal**: Replace broad `catch (t: Throwable)` and empty `catch` blocks with targeted `FirstProofException` / `IOException` handling and explicit logging so JNA `UnsatisfiedLinkError` and contract bugs fail loudly.
- **Files**:
  - `MainScreenViewModel.kt`, `CullingRepository.kt`, `FilmstripBar.kt`, `DarkroomPreviewRenderer.kt`, `ProofStorageService.kt`, `ProofShareService.kt`, `CameraService.kt`
  - `scripts/anti_slop_sensor.py` *(flip Kotlin FFI `Throwable` sensor to strict enforcement)*
- **Verification**:
  - `python3 scripts/anti_slop_sensor.py` passes with strict Kotlin `Throwable` enforcement enabled.
  - `android/gradlew -p android testDebugUnitTest` passes.

### Increment 4 — `MainScreenViewModel` & `CameraService` Decomposition + Real JVM Tests
- **Goal**: Separate Camera and Darkroom state management, break up the 2,088-line `CameraService.kt` and 1,328-line `MainScreenViewModel.kt`, and replace `.copy()` tests with real behavioral tests against injectable state controllers.
- **Files**:
  - Extract pure Kotlin `DarkroomStateController` (injectable repository/FFI boundaries, zero `Application` dependency) and split Camera vs. Darkroom ViewModel responsibilities.
  - Extract ML Kit face detection (`FaceDetectionHelper.kt`) and Camera2 session/capture plumbing out of `CameraService.kt`.
  - Rewrite `MainScreenViewModelTest.kt` into focused behavioral tests (`DarkroomStateControllerTest.kt`, `CameraPresetStateTest.kt`) exercising real transitions (`triggerShutter`, `loadItemData`, `refreshCullingItems`, `resetAllEdits`).
  - Remove remaining entries from the Kotlin file-size ratchet and enable the ViewModel Test Reality Check in `scripts/anti_slop_sensor.py`.
- **Verification**:
  - `python3 scripts/anti_slop_sensor.py` passes with zero ratchet exemptions remaining.
  - `./scripts/check.sh` passes all tracks.
