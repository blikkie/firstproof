#!/usr/bin/env bash
set -euo pipefail

# First Proof Unified Pre-Flight Sensor & Linter Suite
# Harness Engineering: Agent = Model + Harness (Martin Fowler)
# Enforces tests, linters, and typecheckers before handing off changes.

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

if [[ -d "$HOME/.cargo/bin" ]]; then
    export PATH="$HOME/.cargo/bin:$PATH"
fi
if [[ -d "$HOME/.local/bin" ]]; then
    export PATH="$HOME/.local/bin:$PATH"
fi
if [[ -x "$HOME/.local/share/fnm/fnm" ]]; then
    export PATH="$HOME/.local/share/fnm:$PATH"
fi
if command -v fnm >/dev/null 2>&1; then
    eval "$(fnm --fnm-dir "${FNM_DIR:-$HOME/.local/share/fnm}" env --shell bash 2>/dev/null || true)"
fi
if ! command -v npm >/dev/null 2>&1; then
    for fnm_bin in "${FNM_DIR:-$HOME/.local/share/fnm}/aliases/default/bin" "$HOME/Library/Application Support/fnm/aliases/default/bin"; do
        if [[ -x "$fnm_bin/npm" ]]; then
            export PATH="$fnm_bin:$PATH"
            break
        fi
    done
fi

PYTHON="python3"
if [[ -f "$ROOT_DIR/.venv/bin/python3" ]]; then
    PYTHON="$ROOT_DIR/.venv/bin/python3"
fi

MODE_ALL=0
VERBOSE=0
WASM_BUILD_FLAG="--dev"

for arg in "$@"; do
    case "$arg" in
        -a|--all|--full)
            MODE_ALL=1
            ;;
        -v|--verbose)
            VERBOSE=1
            ;;
        --release)
            WASM_BUILD_FLAG=""
            ;;
        -h|--help)
            echo "Usage: ./scripts/check.sh [OPTIONS]"
            echo ""
            echo "Options:"
            echo "  -a, --all, --full   Run exhaustive sensor verification across all tracks"
            echo "  -v, --verbose       Print full logs even for passing tracks"
            echo "  --release           Run wasm-pack in release mode with wasm-opt (slower)"
            echo "  -h, --help          Show this help message"
            exit 0
            ;;
    esac
done

echo "========================================================"
echo "  First Proof Pre-Flight Sensor & Linter Suite"
echo "========================================================"

# Step 1: Architectural Anti-Slop & Invariant Sensor
echo "==> [1/4] Running Architectural Anti-Slop & Invariant Sensor..."
"$PYTHON" scripts/anti_slop_sensor.py

# Path-aware track selection
RUN_RUST=0
RUN_WASM=0
RUN_WASM_WEB=0
RUN_UNIFFI=0
RUN_WEB=0
RUN_SWIFT=0
RUN_ANDROID=0
RUN_LINUX=0
RUN_BUILD=0

if [[ "$MODE_ALL" -eq 1 ]]; then
    echo "ℹ️  Mode: Full exhaustive verification across all tracks (--all)"
    RUN_RUST=1
    RUN_WASM=1
    RUN_WASM_WEB=1
    RUN_UNIFFI=1
    RUN_WEB=1
    RUN_SWIFT=1
    RUN_ANDROID=1
    RUN_LINUX=1
    RUN_BUILD=1
else
    # Scope to pending working tree when dirty so unpushed commits don't pollute selective runs
    WORKING_CHANGES=$( {
        git diff --name-only HEAD 2>/dev/null || true
        git ls-files --others --exclude-standard 2>/dev/null || true
    } | sort -u | grep -v '^$' || true )

    if [[ -n "$WORKING_CHANGES" ]]; then
        CHANGED_FILES="$WORKING_CHANGES"
    else
        CHANGED_FILES=$( {
            git diff --name-only '@{upstream}...HEAD' 2>/dev/null || git diff --name-only 'HEAD~1..HEAD' 2>/dev/null || true
        } | sort -u | grep -v '^$' || true )
    fi

    if [[ -z "$CHANGED_FILES" ]]; then
        echo "ℹ️  No changes detected; running full sensor suite across all tracks."
        RUN_RUST=1; RUN_WASM=1; RUN_WASM_WEB=1; RUN_UNIFFI=1; RUN_WEB=1; RUN_SWIFT=1; RUN_ANDROID=1; RUN_LINUX=1; RUN_BUILD=1
    else
        HAS_UNRECOGNIZED=0

        while IFS= read -r file; do
            [[ -z "$file" ]] && continue
            MATCHED=0

            # Root scripts, CI, or Makefile trigger all tracks
            if [[ "$file" =~ ^scripts/ || "$file" =~ ^\.github/ || "$file" == "Makefile" || "$file" == ".pre-commit-config.yaml" ]]; then
                RUN_RUST=1; RUN_WASM=1; RUN_WASM_WEB=1; RUN_UNIFFI=1; RUN_WEB=1; RUN_SWIFT=1; RUN_ANDROID=1; RUN_LINUX=1; RUN_BUILD=1
                MATCHED=1
            fi
            # Shared shaders trigger all rendering and WASM tracks
            if [[ "$file" =~ shaders/ || "$file" =~ \.metal$ ]]; then
                RUN_RUST=1; RUN_WASM=1; RUN_WASM_WEB=1; RUN_WEB=1; RUN_SWIFT=1; RUN_ANDROID=1; RUN_LINUX=1; RUN_BUILD=1
                MATCHED=1
            fi
            # Rust core, app-core, engine, CLI, or workspace configs (UniFFI/settings affect Swift & Android)
            if [[ "$file" =~ ^firstproof-core/ || "$file" =~ ^firstproof-app-core/ || "$file" =~ ^firstproof-engine/ || "$file" =~ ^firstproof-cli/ || "$file" =~ ^Cargo\.(toml|lock)$ || "$file" == "deny.toml" ]]; then
                RUN_RUST=1
                RUN_LINUX=1
                MATCHED=1
                if [[ "$file" =~ ^firstproof-engine/ || "$file" =~ ^firstproof-app-core/ ]]; then
                    RUN_WASM=1
                fi
                if [[ "$file" =~ ^firstproof-core/src/(ffi/|uniffi/|lib\.rs) || "$file" =~ ^firstproof-app-core/src/ || "$file" =~ ^firstproof-engine/src/(schema/|settings\.rs|modes\.rs|lensfun/|catalog/|lib\.rs) ]]; then
                    RUN_UNIFFI=1
                fi
                if [[ "$file" =~ ^firstproof-core/src/(ffi/|uniffi/|db/mod\.rs|lib\.rs) || "$file" =~ ^firstproof-engine/src/(settings\.rs|catalog/|modes\.rs|lensfun/) ]]; then
                    RUN_SWIFT=1
                    RUN_ANDROID=1
                fi
            fi
            # Shared wgpu renderer and Linux native GTK4 client
            if [[ "$file" =~ ^firstproof-linux/ || "$file" =~ ^firstproof-renderer/ ]]; then
                RUN_LINUX=1
                MATCHED=1
            fi
            # WASM spans Rust, Node, Web WASM bundle, and Web tracks
            if [[ "$file" =~ ^firstproof-wasm/ ]]; then
                RUN_RUST=1; RUN_WASM=1; RUN_WASM_WEB=1; RUN_WEB=1; RUN_BUILD=1
                MATCHED=1
            fi
            # Web, TypeScript, and web UI
            if [[ "$file" =~ ^web/ ]]; then
                RUN_WEB=1; RUN_BUILD=1
                MATCHED=1
            fi
            # Swift, AppKit, macOS views, and UniFFI Swift bridge
            if [[ "$file" =~ ^FirstProofApp/ || "$file" =~ ^FirstProofBridge/ || "$file" == "Package.swift" ]]; then
                RUN_SWIFT=1
                MATCHED=1
            fi
            # Android camera app, GLSL shaders, and Jetpack Compose UI
            if [[ "$file" =~ ^android/ ]]; then
                RUN_ANDROID=1
                MATCHED=1
            fi
            # MCP tools
            if [[ "$file" =~ ^tools/mcp/ ]]; then
                RUN_RUST=1
                MATCHED=1
            fi
            # Documentation and agent metadata (anti-slop only)
            if [[ "$file" =~ ^docs/ || "$file" =~ ^\.agents/ || "$file" =~ \.md$ || "$file" == "LICENSE" ]]; then
                MATCHED=1
            fi

            if [[ "$MATCHED" -eq 0 ]]; then
                HAS_UNRECOGNIZED=1
            fi
        done <<< "$CHANGED_FILES"

        # Safety fallback: unrecognized code/config files outside known rules trigger everything
        if [[ "$HAS_UNRECOGNIZED" -eq 1 ]]; then
            RUN_RUST=1; RUN_WASM=1; RUN_WASM_WEB=1; RUN_UNIFFI=1; RUN_WEB=1; RUN_SWIFT=1; RUN_ANDROID=1; RUN_LINUX=1; RUN_BUILD=1
        fi

        if [[ "$RUN_RUST" -eq 0 && "$RUN_WEB" -eq 0 && "$RUN_SWIFT" -eq 0 && "$RUN_ANDROID" -eq 0 && "$RUN_LINUX" -eq 0 ]]; then
            echo "ℹ️  Docs/metadata-only change detected; skipping toolchain tracks."
        else
            echo "ℹ️  Path-aware selective verification:"
            [[ "$RUN_RUST" -eq 1 ]]    && echo "    • Rust Track:    Active" || echo "    • Rust Track:    Skipped (no changes)"
            [[ "$RUN_WEB" -eq 1 ]]     && echo "    • Web Track:     Active" || echo "    • Web Track:     Skipped (no changes)"
            [[ "$RUN_SWIFT" -eq 1 ]]   && echo "    • Swift Track:   Active" || echo "    • Swift Track:   Skipped (no changes)"
            [[ "$RUN_ANDROID" -eq 1 ]] && echo "    • Android Track: Active" || echo "    • Android Track: Skipped (no changes)"
            [[ "$RUN_LINUX" -eq 1 ]]   && echo "    • Linux Track:   Active" || echo "    • Linux Track:   Skipped (no changes)"
        fi
    fi
fi

# Step 2: Concurrent Multi-Toolchain Execution (Rust, Web, Swift, Android, Linux)
PID_RUST=""
PID_WEB=""
PID_SWIFT=""
PID_ANDROID=""
PID_LINUX=""

if [[ "$RUN_RUST" -eq 1 || "$RUN_WEB" -eq 1 || "$RUN_SWIFT" -eq 1 || "$RUN_ANDROID" -eq 1 || "$RUN_LINUX" -eq 1 ]]; then
    echo "==> [2/4] Running Concurrent Verification Tracks..."

    TMP_DIR="$(mktemp -d /tmp/firstproof_check_XXXXXX)"
    trap 'rm -rf "$TMP_DIR"' EXIT

    # Build Web WASM bundle before running concurrent Web typecheck to avoid racing pkg/.d.ts writes
    if [[ "$RUN_WASM_WEB" -eq 1 && "$RUN_WEB" -eq 1 ]]; then
        echo "    [Pre-Flight] Building Web WASM bundle before Web typecheck..."
        (cd firstproof-wasm && wasm-pack build ${WASM_BUILD_FLAG} --target web --out-dir pkg >/dev/null 2>&1)
        RUN_WASM_WEB=0
    fi

    # --- Track A: Rust Core & Engine ---
    if [[ "$RUN_RUST" -eq 1 ]]; then
        (
            T_START=$(date +%s)
            # Ensure XDG_DATA_HOME is writable in isolated or sandbox environments
            if [[ ! -w "${XDG_DATA_HOME:-$HOME/.local/share}" ]]; then
                export XDG_DATA_HOME="${TMP_DIR}/xdg_data"
                mkdir -p "$XDG_DATA_HOME"
            fi
            if cargo deny --version >/dev/null 2>&1; then
                echo "    [Rust] Running license compliance gate..."
                cargo deny check licenses
            fi
            echo "    [Rust] Running default-member tests..."
            cargo test --quiet
            echo "    [Rust] Verifying canonical shader sync across Metal, WebGL, and WebGPU..."
            cargo run -p firstproof-core --bin firstproof-cli -- shaders --check
            echo "    [MCP] Running Model Context Protocol integration test..."
            "$PYTHON" tools/mcp/test_mcp.py
            echo "    [Rust] Running Clippy linter..."
            cargo clippy --all-targets -- -D warnings
            if [[ "$RUN_UNIFFI" -eq 1 ]]; then
                echo "    [Rust] Verifying UniFFI scaffolding & Swift binding generation..."
                cargo check -p firstproof-app-core --features uniffi --quiet
                if [[ "$(uname)" == "Darwin" ]]; then
                    HOST_DYLIB_EXT="dylib"
                else
                    HOST_DYLIB_EXT="so"
                fi
                cargo build -p firstproof-core --lib --quiet
                cargo run --manifest-path firstproof-core/Cargo.toml --features uniffi-cli --bin uniffi-bindgen -- generate \
                    --library "target/debug/libfirstproof_core.${HOST_DYLIB_EXT}" \
                    --language swift \
                    --out-dir "$TMP_DIR/uniffi_swift" \
                    --no-format \
                    --metadata-no-deps >/dev/null
            fi
            if [[ "$RUN_WASM" -eq 1 ]]; then
                echo "    [Rust] Verifying firstproof-app-core WASM & Node WASM..."
                cargo check -p firstproof-app-core --target wasm32-unknown-unknown --quiet
                (cd firstproof-wasm && wasm-pack build ${WASM_BUILD_FLAG} --target nodejs --out-dir pkg-node >/dev/null 2>&1)
                if command -v node >/dev/null 2>&1; then
                    node firstproof-wasm/test_wasm.js >/dev/null
                fi
            fi
            if [[ "$RUN_WASM_WEB" -eq 1 ]]; then
                echo "    [Rust] Building Web WASM bundle..."
                (cd firstproof-wasm && wasm-pack build ${WASM_BUILD_FLAG} --target web --out-dir pkg >/dev/null 2>&1)
            fi
            echo "    ✅ [Rust Track] Passed cleanly"
            echo $(( $(date +%s) - T_START )) > "$TMP_DIR/rust.time"
        ) > "$TMP_DIR/rust.log" 2>&1 &
        PID_RUST=$!
    fi

    # --- Track B: Web & TypeScript ---
    if [[ "$RUN_WEB" -eq 1 ]]; then
        if ! command -v npm >/dev/null 2>&1; then
            echo "⚠️  [Web Track] npm not found on this host; skipping Web track."
        else
            (
                T_START=$(date +%s)
                echo "    [Web] Running Biome linter..."
                npm --prefix web run lint
                echo "    [Web] Running TypeScript typecheck..."
                npm --prefix web run typecheck
                echo "    [Web] Running Vitest behavioral tests..."
                npm --prefix web run test
                echo "    ✅ [Web Track] Passed cleanly"
                echo $(( $(date +%s) - T_START )) > "$TMP_DIR/web.time"
            ) > "$TMP_DIR/web.log" 2>&1 &
            PID_WEB=$!
        fi
    fi

    # --- Track C: Darwin / macOS Swift Verification ---
    if [[ "$RUN_SWIFT" -eq 1 && "$(uname)" == "Darwin" ]]; then
        (
            T_START=$(date +%s)
            echo "    [Swift] Building executable target and running Swift Testing suite..."
            swift build --package-path FirstProofApp >/dev/null
            swift test --package-path FirstProofApp >/dev/null
            echo "    ✅ [Swift Track] Passed cleanly"
            echo $(( $(date +%s) - T_START )) > "$TMP_DIR/swift.time"
        ) > "$TMP_DIR/swift.log" 2>&1 &
        PID_SWIFT=$!
    fi

    # --- Track D: Android Camera & Viewfinder ---
    if [[ "$RUN_ANDROID" -eq 1 ]]; then
        if [[ -x "android/gradlew" ]]; then
            (
                T_START=$(date +%s)
                # Resolve working JAVA_HOME if unset or pointing to invalid directory without bin/java
                if [[ -z "${JAVA_HOME:-}" || ! -x "${JAVA_HOME:-}/bin/java" ]]; then
                    for jdk in "$HOME/.gradle/jdks"/* /usr/lib/jvm/*; do
                        if [[ -x "$jdk/bin/java" ]]; then
                            export JAVA_HOME="$jdk"
                            break
                        fi
                    done
                fi
                echo "    [Android] Running Gradle unit tests..."
                (cd android && ./gradlew testDebugUnitTest --quiet)
                echo "    ✅ [Android Track] Passed cleanly"
                echo $(( $(date +%s) - T_START )) > "$TMP_DIR/android.time"
            ) > "$TMP_DIR/android.log" 2>&1 &
            PID_ANDROID=$!
        else
            echo "⚠️  [Android Track] android/gradlew not found; skipping Android track."
        fi
    fi

    # --- Track E: Linux GTK4 Native Darkroom & Mesa llvmpipe Parity ---
    if [[ "$RUN_LINUX" -eq 1 && "$(uname)" == "Linux" ]]; then
        if pkg-config --exists gtk4 libadwaita-1 && command -v blueprint-compiler >/dev/null 2>&1; then
            (
                T_START=$(date +%s)
                echo "    [Linux] Running shared wgpu renderer tests & clippy..."
                cargo test -p firstproof-renderer --quiet
                cargo clippy -p firstproof-renderer --all-targets -- -D warnings
                echo "    [Linux] Running GTK4 & Mesa llvmpipe EGL parity tests..."
                LIBGL_ALWAYS_SOFTWARE=1 cargo test -p firstproof-linux --quiet
                echo "    [Linux] Running Clippy linter..."
                cargo clippy -p firstproof-linux --all-targets -- -D warnings
                echo "    [Linux] Validating desktop metadata & Flatpak manifest..."
                if command -v desktop-file-validate >/dev/null 2>&1; then
                    desktop-file-validate firstproof-linux/data/photo.firstproof.App.desktop
                fi
                if command -v appstreamcli >/dev/null 2>&1; then
                    appstreamcli validate --no-net firstproof-linux/data/photo.firstproof.App.metainfo.xml >/dev/null
                fi
                "$PYTHON" -c "import json, struct, xml.etree.ElementTree as ET; m = json.load(open('firstproof-linux/packaging/flatpak/photo.firstproof.App.json')); assert m['id'] == 'photo.firstproof.App'; ET.parse('firstproof-linux/data/icons/hicolor/symbolic/apps/photo.firstproof.App-symbolic.svg'); [assert_ok for s in (64, 128, 256, 512) for hdr in [open(f'firstproof-linux/data/icons/hicolor/{s}x{s}/apps/photo.firstproof.App.png', 'rb').read(24)] for assert_ok in [True] if (hdr[:8] == b'\x89PNG\r\n\x1a\n' and struct.unpack('>II', hdr[16:24]) == (s, s)) or (_ for _ in ()).throw(AssertionError(s))]"
                echo "    ✅ [Linux Track] Passed cleanly"
                echo $(( $(date +%s) - T_START )) > "$TMP_DIR/linux.time"
            ) > "$TMP_DIR/linux.log" 2>&1 &
            PID_LINUX=$!
        else
            echo "⚠️  [Linux Track] GTK4/libadwaita/blueprint-compiler not found; skipping Linux track."
        fi
    fi

    FAILED=0

    collect_track() {
        local pid="${1:-}"
        local label="$2"
        local log_file="$3"
        local time_file="$4"
        [[ -z "$pid" ]] && return 0

        if ! wait "$pid"; then
            echo "❌ [$label] Failed! Log output:"
            cat "$log_file"
            FAILED=1
        elif [[ "$VERBOSE" -eq 1 ]]; then
            cat "$log_file"
        else
            local elapsed="0"
            if [[ -f "$time_file" ]]; then
                elapsed="$(cat "$time_file")"
            fi
            echo "    ✅ [$label] Passed (${elapsed}s)"
        fi
    }

    collect_track "${PID_RUST:-}"    "Rust Track"    "$TMP_DIR/rust.log"    "$TMP_DIR/rust.time"
    collect_track "${PID_WEB:-}"     "Web Track"     "$TMP_DIR/web.log"     "$TMP_DIR/web.time"
    collect_track "${PID_SWIFT:-}"   "Swift Track"   "$TMP_DIR/swift.log"   "$TMP_DIR/swift.time"
    collect_track "${PID_ANDROID:-}" "Android Track" "$TMP_DIR/android.log" "$TMP_DIR/android.time"
    collect_track "${PID_LINUX:-}"   "Linux Track"   "$TMP_DIR/linux.log"   "$TMP_DIR/linux.time"

    if [[ "$FAILED" -ne 0 ]]; then
        echo "========================================================"
        echo "  ❌ Pre-Flight Verification Failed!"
        echo "========================================================"
        exit 1
    fi
else
    echo "==> [2/4] Skipping toolchain tracks (no code changes)"
fi

# Step 3: Web Production Assets Build (reserved for exhaustive --all mode)
if [[ "$MODE_ALL" -eq 1 && "$RUN_BUILD" -eq 1 ]]; then
    if command -v npm >/dev/null 2>&1; then
        echo "==> [3/4] Building web production assets (--all mode)..."
        npm --prefix web run build >/dev/null
    else
        echo "⚠️  [3/4] npm not found; skipping web production assets build"
    fi
else
    echo "==> [3/4] Skipping web production assets build"
fi

if [[ -d target ]]; then
    TARGET_KB=$(du -sk target 2>/dev/null | head -n1 | cut -f1 || true)
    if [[ "${TARGET_KB:-0}" =~ ^[0-9]+$ && "${TARGET_KB:-0}" -gt 10485760 ]]; then
        TARGET_SIZE=$(du -sh target 2>/dev/null | head -n1 | cut -f1 || echo ">10G")
        echo "ℹ️  Disk tip: target/ is ${TARGET_SIZE}. Run 'make prune' to remove stale workspace artifacts while keeping compiled dependencies."
    fi
fi

echo "========================================================"
echo "  ✅ All Pre-Flight Sensors & Linters Passed Cleanly!"
echo "========================================================"
