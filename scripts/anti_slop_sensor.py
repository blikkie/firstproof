#!/usr/bin/env python3
"""
First Proof Architectural Anti-Slop & Invariant Sensor
Harness Engineering: Agent = Model + Harness (Martin Fowler)

Deterministically enforces core architectural, color science, and typing invariants:
1. Anti-Hedge Invariant: No speculative 'typeof wasm.* === function' or shims on first-party WASM exports.
2. Boundary Anchoring Invariant: No additive floor lifts (+ 0.016, + 0.035) in develop/tone recovery shaders.
3. Strict Typing Gate: web/biome.json must maintain "noExplicitAny": "error".
4. Swift FFI Error Swallowing: No 'try? FirstProofCore' or 'try? FirstProofDatabase' silently dropping Rust errors.
"""

import sys
import re
import os
import subprocess
from pathlib import Path

ROOT_DIR = Path(__file__).resolve().parent.parent

def check_wasm_hedges():
    """Ensure web/src does not contain speculative 'typeof wasm.* === function' guards."""
    web_src = ROOT_DIR / "web" / "src"
    if not web_src.exists():
        return []
    
    violations = []
    pattern = re.compile(r"typeof\s+(wasm|wasmExt)\.[a-zA-Z0-9_]+\s*===?\s*['\"]function['\"]")
    pattern_ext = re.compile(r"wasmExt\.")
    
    for path in web_src.rglob("*.ts"):
        # Allow test mocks if any
        if "__tests__" in str(path):
            continue
        try:
            content = path.read_text(encoding="utf-8")
            for idx, line in enumerate(content.splitlines(), start=1):
                if pattern.search(line):
                    violations.append(f"{path.relative_to(ROOT_DIR)}:{idx} -> Speculative first-party WASM function check: {line.strip()}")
                elif pattern_ext.search(line):
                    violations.append(f"{path.relative_to(ROOT_DIR)}:{idx} -> Forbidden wasmExt shim usage: {line.strip()}")
        except Exception as e:
            violations.append(f"Could not read {path}: {e}")
            
    return violations

def check_boundary_anchoring():
    """Ensure no additive floor lifts (+ 0.016, + 0.035) in tone shaders."""
    violations = []
    targets = [
        ROOT_DIR / "FirstProofApp" / "Sources" / "Shaders",
        ROOT_DIR / "web" / "src" / "shaders",
        ROOT_DIR / "firstproof-engine" / "src",
        ROOT_DIR / "firstproof-engine" / "shaders",
        ROOT_DIR / "firstproof-renderer" / "src",
        ROOT_DIR / "firstproof-linux" / "src" / "renderer",
        ROOT_DIR / "android" / "app" / "src",
    ]
    pattern = re.compile(r"\+\s*0\.016|\+\s*0\.035|\bbase_?refl\b", re.IGNORECASE)
    
    for target in targets:
        if not target.exists():
            continue
        for path in target.rglob("*"):
            if path.suffix in [".metal", ".ts", ".rs", ".wgsl", ".kt", ".glsl"]:

                try:
                    content = path.read_text(encoding="utf-8")
                    for idx, line in enumerate(content.splitlines(), start=1):
                        if pattern.search(line) and not "// allow-floor-lift" in line:
                            violations.append(f"{path.relative_to(ROOT_DIR)}:{idx} -> Additive floor lift violates f(0.0) == 0.0 boundary invariant: {line.strip()}")
                except Exception as e:
                    violations.append(f"Could not read {path}: {e}")
                    
    return violations

def check_biome_strictness():
    """Ensure web/biome.json strictly configures noExplicitAny: error."""
    biome_path = ROOT_DIR / "web" / "biome.json"
    if not biome_path.exists():
        return []
    
    try:
        content = biome_path.read_text(encoding="utf-8")
        if '"noExplicitAny": "error"' not in content:
            return [f"web/biome.json must maintain 'noExplicitAny': 'error'"]
    except Exception as e:
        return [f"Could not read {biome_path}: {e}"]
        
    return []

def check_swift_ffi_swallowing():
    """Ensure Swift callers do not silently drop Rust UniFFI errors via 'try? FirstProof'."""
    swift_src = ROOT_DIR / "FirstProofApp" / "Sources"
    if not swift_src.exists():
        return []
        
    violations = []
    pattern = re.compile(r"try\?\s+FirstProof(Database|Core)")
    
    for path in swift_src.rglob("*.swift"):
        try:
            content = path.read_text(encoding="utf-8")
            for idx, line in enumerate(content.splitlines(), start=1):
                if pattern.search(line):
                    violations.append(f"{path.relative_to(ROOT_DIR)}:{idx} -> Swift swallows Rust FFI error via try?: {line.strip()}")
        except Exception as e:
            violations.append(f"Could not read {path}: {e}")
            
    return violations

def check_no_liquid_glass():
    """Ensure views do not use translucent liquid glass / refractive materials that bleed background radiance."""
    violations = []
    
    # 1. Swift Views: No ultraThinMaterial / thinMaterial
    swift_views = ROOT_DIR / "FirstProofApp" / "Sources" / "Views"
    if swift_views.exists():
        pattern_swift = re.compile(r"(\.ultraThinMaterial|Material\.ultraThinMaterial|\.thinMaterial|Material\.thinMaterial)")
        for path in swift_views.rglob("*.swift"):
            try:
                content = path.read_text(encoding="utf-8")
                for idx, line in enumerate(content.splitlines(), start=1):
                    if pattern_swift.search(line):
                        violations.append(f"{path.relative_to(ROOT_DIR)}:{idx} -> Translucent liquid glass violates neutral chromatic adaptation: {line.strip()}")
            except Exception as e:
                violations.append(f"Could not read {path}: {e}")
                
    # 2. Web & Linux CSS: No backdrop-filter blur
    for css_dir in (ROOT_DIR / "web" / "src", ROOT_DIR / "firstproof-linux" / "ui"):
        if css_dir.exists():
            pattern_web = re.compile(r"backdrop-filter:\s*blur")
            for path in css_dir.rglob("*.css"):
                try:
                    content = path.read_text(encoding="utf-8")
                    for idx, line in enumerate(content.splitlines(), start=1):
                        if pattern_web.search(line):
                            rel = path.relative_to(ROOT_DIR)
                            violations.append(f"{rel}:{idx} -> backdrop-filter blur violates darkroom matte slate standard: {line.strip()}")
                except Exception as e:
                    violations.append(f"Could not read {path}: {e}")
                
    return violations

def check_inspector_undo_handling():
    """Ensure Inspector views do not bind directly to '$viewModel.<property>' without undo handling."""
    inspector_dir = ROOT_DIR / "FirstProofApp" / "Sources" / "Views" / "Inspector"
    if not inspector_dir.exists():
        return []
        
    violations = []
    pattern = re.compile(r"Toggle\([^,]+,\s*isOn:\s*\$viewModel\.[a-zA-Z0-9_]+")
    
    for path in inspector_dir.rglob("*.swift"):
        try:
            content = path.read_text(encoding="utf-8")
            for idx, line in enumerate(content.splitlines(), start=1):
                if pattern.search(line):
                    violations.append(
                        f"{path.relative_to(ROOT_DIR)}:{idx} -> Direct $viewModel toggle binding bypasses darkroom Undo/Redo history! Use viewModel.editToggleBinding(...) or a dedicated viewModel.toggle...() action: {line.strip()}"
                    )
        except Exception as e:
            violations.append(f"Could not read {path}: {e}")
            
    return violations

def check_edit_settings_parity():
    """Ensure AppViewModel uses canonical edits: EditSettings storage (no unpacked field drift) and EditDelta / Web types stay in 1:1 parity."""
    settings_rs = ROOT_DIR / "firstproof-engine" / "src" / "settings.rs"
    vm_swift = ROOT_DIR / "FirstProofApp" / "Sources" / "ViewModels" / "AppViewModel.swift"
    editor_swift = ROOT_DIR / "FirstProofApp" / "Sources" / "ViewModels" / "AppViewModel+Editor.swift"
    if not settings_rs.exists() or not editor_swift.exists() or not vm_swift.exists():
        return []

    violations = []
    try:
        content_rs = settings_rs.read_text(encoding="utf-8")
        match = re.search(r"pub\s+struct\s+EditSettings\s*\{([^}]+)\}", content_rs)
        if not match:
            return ["Could not find EditSettings struct in settings.rs"]
            
        rust_fields = []
        for line in match.group(1).splitlines():
            line = line.strip()
            if line.startswith("pub ") and ":" in line:
                field_name = line.split()[1].rstrip(":")
                rust_fields.append(field_name)

        def to_camel(s):
            parts = s.split("_")
            return parts[0] + "".join(p.capitalize() for p in parts[1:])

        content_vm = vm_swift.read_text(encoding="utf-8")
        if "public var edits: EditSettings = defaultEditSettings()" not in content_vm:
            violations.append(
                "AppViewModel.swift must store canonical `public var edits: EditSettings = defaultEditSettings()` instead of unpacking slider properties"
            )

        for r_field in rust_fields:
            c_field = to_camel(r_field)
            if re.search(rf"^\s*public\s+var\s+{re.escape(c_field)}\s*:\s*[^\{{\n]+=", content_vm, re.MULTILINE):
                violations.append(
                    f"AppViewModel.swift re-declares stored slider property `{c_field}`; bind through canonical `edits: EditSettings` instead"
                )

        content_swift = editor_swift.read_text(encoding="utf-8")
        if "public var currentEdits: EditSettings" not in content_swift:
            violations.append("Could not find currentEdits in AppViewModel+Editor.swift")
        if "public func applyEdits(" not in content_swift or "self.edits =" not in content_swift:
            violations.append("AppViewModel.applyEdits in AppViewModel+Editor.swift must assign canonical `self.edits =`")

        # 1. EditDelta in firstproof-engine/src/command.rs
        command_rs = ROOT_DIR / "firstproof-engine" / "src" / "command.rs"
        if command_rs.exists():
            content_command = command_rs.read_text(encoding="utf-8")
            delta_match = re.search(r"pub\s+struct\s+EditDelta\s*\{([^}]+)\}", content_command)
            if delta_match:
                delta_body = delta_match.group(1)
                delta_fields = set()
                for line in delta_body.splitlines():
                    line = line.strip()
                    if line.startswith("pub ") and ":" in line:
                        delta_fields.add(line.split()[1].rstrip(":"))
                for r_field in rust_fields:
                    if r_field not in delta_fields:
                        violations.append(f"EditSettings.{r_field} is missing from EditDelta in command.rs")
            else:
                violations.append("Could not find EditDelta struct in command.rs")

        # 2. EditSettingsPayload in web/src/types.ts
        web_types_ts = ROOT_DIR / "web" / "src" / "types.ts"
        if web_types_ts.exists():
            content_web_types = web_types_ts.read_text(encoding="utf-8")
            types_match = re.search(r"export\s+interface\s+EditSettingsPayload\s*\{([^}]+)\}", content_web_types)
            if types_match:
                types_body = types_match.group(1)
                payload_fields = set()
                for line in types_body.splitlines():
                    line = line.strip()
                    if ":" in line:
                        field_name = line.split(":")[0].rstrip("?").strip()
                        payload_fields.add(field_name)
                for r_field in rust_fields:
                    if r_field not in payload_fields:
                        violations.append(f"EditSettings.{r_field} is missing from EditSettingsPayload in web/src/types.ts")
            else:
                violations.append("Could not find EditSettingsPayload interface in web/src/types.ts")

        # 3. getDefaultEdits in web/src/utils/edits.ts
        web_edits_ts = ROOT_DIR / "web" / "src" / "utils" / "edits.ts"
        if web_edits_ts.exists():
            content_web_edits = web_edits_ts.read_text(encoding="utf-8")
            gde_idx = content_web_edits.find("export function getDefaultEdits(")
            if gde_idx != -1:
                brace_start = content_web_edits.find("{", gde_idx)
                brace_count = 1
                i = brace_start + 1
                while i < len(content_web_edits) and brace_count > 0:
                    if content_web_edits[i] == "{":
                        brace_count += 1
                    elif content_web_edits[i] == "}":
                        brace_count -= 1
                    i += 1
                gde_body = content_web_edits[brace_start:i]
                for r_field in rust_fields:
                    if not re.search(rf"\b{re.escape(r_field)}\s*:", gde_body):
                        violations.append(f"EditSettings.{r_field} is missing from getDefaultEdits in web/src/utils/edits.ts")
            else:
                violations.append("Could not find getDefaultEdits in web/src/utils/edits.ts")

        # 4. DefaultEditSettings in android/app/src/main/kotlin/photo/firstproof/camera/core/capture/DefaultEditSettings.kt
        android_defaults_kt = (
            ROOT_DIR
            / "android"
            / "app"
            / "src"
            / "main"
            / "kotlin"
            / "photo"
            / "firstproof"
            / "camera"
            / "core"
            / "capture"
            / "DefaultEditSettings.kt"
        )
        if android_defaults_kt.exists():
            content_android = android_defaults_kt.read_text(encoding="utf-8")
            # If android delegates to Rust UniFFI defaultEditSettings(), all fields are canonically inherited
            if "defaultEditSettings()" not in content_android:
                for r_field in rust_fields:
                    c_field = to_camel(r_field)
                    if (
                        f"{c_field} =" not in content_android
                        and f"{c_field}=" not in content_android
                        and f"`{c_field}`" not in content_android
                    ):
                        violations.append(
                            f"EditSettings.{r_field} ({c_field}) is missing from DefaultEditSettings.kt in android"
                        )

        # 5. DarkroomUniformPacker.kt parity against WebGLRenderer.ts GPU uniform fields
        web_renderer_ts = ROOT_DIR / "web" / "src" / "WebGLRenderer.ts"
        android_packer_kt = (
            ROOT_DIR
            / "android"
            / "app"
            / "src"
            / "main"
            / "kotlin"
            / "photo"
            / "firstproof"
            / "camera"
            / "core"
            / "darkroom"
            / "DarkroomUniformPacker.kt"
        )
        if web_renderer_ts.exists() and android_packer_kt.exists():
            web_renderer_content = web_renderer_ts.read_text(encoding="utf-8")
            packer_content = android_packer_kt.read_text(encoding="utf-8")
            web_edit_fields = set(re.findall(r"\bedits\.([a-z0-9_]+)\b", web_renderer_content))
            # Curves are uploaded via LUT textures (hasMasterCurve/hasRgbCurves), not packed directly in UBO
            web_edit_fields.discard("curves")
            # When Android delegates directly to Rust UniFFI packEditUniformsBytes(), verify the canonical Rust packer.
            if "packEditUniformsBytes(" in packer_content:
                rust_uniforms_rs = ROOT_DIR / "firstproof-engine" / "src" / "shader" / "uniforms.rs"
                rust_uniforms_content = rust_uniforms_rs.read_text(encoding="utf-8")
                for w_field in sorted(web_edit_fields):
                    if f"edits.{w_field}" not in rust_uniforms_content:
                        violations.append(
                            f"WebGLRenderer uniform field edits.{w_field} is missing from firstproof-engine/src/shader/uniforms.rs"
                        )
            else:
                for w_field in sorted(web_edit_fields):
                    c_field = to_camel(w_field)
                    if f"edits.{c_field}" not in packer_content:
                        violations.append(
                            f"WebGLRenderer uniform field edits.{w_field} (edits.{c_field}) is missing from DarkroomUniformPacker.kt"
                        )

    except Exception as e:
        violations.append(f"Failed to check EditSettings parity: {e}")

    return violations


def check_token_defense_coverage():
    """Ensure every generated UniFFI binding and Naga shader is blocked in .agents/hooks/pre_tool_view_file.py."""
    hook_path = ROOT_DIR / ".agents" / "hooks" / "pre_tool_view_file.py"
    if not hook_path.exists():
        return ["Missing .agents/hooks/pre_tool_view_file.py token-defense hook"]

    hook_content = hook_path.read_text(encoding="utf-8")
    violations = []

    required_generated = [
        ROOT_DIR / "FirstProofBridge" / "Sources" / "FirstProofBridge" / "firstproof_core.swift",
        ROOT_DIR / "FirstProofBridge" / "Sources" / "FirstProofBridge" / "firstproof_engine.swift",
        ROOT_DIR / "android" / "app" / "src" / "main" / "java" / "uniffi" / "firstproof_core" / "firstproof_core.kt",
        ROOT_DIR / "android" / "app" / "src" / "main" / "java" / "uniffi" / "firstproof_engine" / "firstproof_engine.kt",
        ROOT_DIR / "android" / "app" / "src" / "main" / "assets" / "shaders" / "darkroom.frag.glsl",
        ROOT_DIR / "android" / "app" / "src" / "main" / "assets" / "shaders" / "viewfinder.frag.glsl",
        ROOT_DIR / "android" / "app" / "src" / "main" / "kotlin" / "photo" / "firstproof" / "camera" / "core" / "viewfinder" / "ViewfinderShader.kt",
        ROOT_DIR / "web" / "src" / "shaders" / "GeneratedGLSL.ts",
        ROOT_DIR / "web" / "src" / "shaders" / "CanonicalWGSL.ts",
    ]
    for path in required_generated:
        if path.exists():
            # Only require ViewfinderShader.kt to be blocked while it still embeds >300 lines of generated GLSL
            if path.name == "ViewfinderShader.kt" and len(path.read_text(encoding="utf-8").splitlines()) <= 300:
                continue
            if f'"{path.name}"' not in hook_content and f"'{path.name}'" not in hook_content:
                violations.append(
                    f"Generated file {path.relative_to(ROOT_DIR)} is NOT blocked in .agents/hooks/pre_tool_view_file.py"
                )

    return violations


def check_kotlin_file_size_budget():
    """Enforce 550-line modularity ceiling on all hand-written Android Kotlin files (zero exemptions)."""
    kotlin_root = ROOT_DIR / "android" / "app" / "src" / "main" / "kotlin"
    if not kotlin_root.exists():
        return []

    max_lines = 550
    violations = []
    for path in kotlin_root.rglob("*.kt"):
        text = path.read_text(encoding="utf-8")
        if "AUTO-GENERATED" in text[:400]:
            continue
        line_count = len(text.splitlines())
        if line_count > max_lines:
            violations.append(
                f"{path.relative_to(ROOT_DIR)} has {line_count} lines (limit: {max_lines}). Split into focused modules."
            )

    return violations


def check_android_viewmodel_test_reality():
    """Ensure Android *ViewModelTest.kt and *ReducerTest.kt files actually invoke production logic, not only .copy()."""
    test_root = ROOT_DIR / "android" / "app" / "src" / "test" / "kotlin"
    if not test_root.exists():
        return []

    violations = []
    for path in test_root.rglob("*Test.kt"):
        if not (path.name.endswith("ViewModelTest.kt") or path.name.endswith("ReducerTest.kt")):
            continue
        text = path.read_text(encoding="utf-8")
        subject = path.name.removesuffix("Test.kt")
        if f"{subject}." not in text and f"{subject}(" not in text:
            violations.append(
                f"{path.relative_to(ROOT_DIR)} never references {subject} directly (avoid pure data-class .copy() theater tests)."
            )

    return violations


def check_kotlin_ffi_swallowing():
    """Forbid broad catch (Throwable) or empty catch blocks in Android Kotlin code."""
    kotlin_root = ROOT_DIR / "android" / "app" / "src" / "main" / "kotlin"
    if not kotlin_root.exists():
        return []

    throwable_pat = re.compile(r"catch\s*\([^)]*:\s*Throwable\s*\)")
    empty_catch_pat = re.compile(r"catch\s*\([^)]*\)\s*\{\s*\}")

    violations = []
    for path in kotlin_root.rglob("*.kt"):
        text = path.read_text(encoding="utf-8")
        if "AUTO-GENERATED" in text[:400]:
            continue
        for idx, line in enumerate(text.splitlines(), start=1):
            if "// allow-throwable" in line:
                continue
            if throwable_pat.search(line) or empty_catch_pat.search(line):
                violations.append(
                    f"{path.relative_to(ROOT_DIR)}:{idx} -> Broad catch(Throwable) or empty catch masks JNA/FFI errors: {line.strip()}"
                )

    return violations

def check_xmp_sidecar_parity():
    """Ensure every EditSettings field in Rust is serialized and deserialized in XMP sidecars."""
    settings_rs = ROOT_DIR / "firstproof-engine" / "src" / "settings.rs"
    xmp_rs = ROOT_DIR / "firstproof-engine" / "src" / "xmp.rs"
    if not settings_rs.exists() or not xmp_rs.exists():
        return []

    violations = []
    try:
        content_settings = settings_rs.read_text(encoding="utf-8")
        match = re.search(r"pub\s+struct\s+EditSettings\s*\{([^}]+)\}", content_settings)
        if not match:
            return ["Could not find EditSettings struct in settings.rs"]

        rust_fields = []
        for line in match.group(1).splitlines():
            line = line.strip()
            if line.startswith("pub ") and ":" in line:
                field_name = line.split()[1].rstrip(":")
                rust_fields.append(field_name)

        content_xmp = xmp_rs.read_text(encoding="utf-8")

        # Extract generate_xmp_sidecar body
        gen_match = re.search(r"pub fn generate_xmp_sidecar\([^)]*\)\s*->\s*String\s*\{", content_xmp)
        if not gen_match:
            return ["Could not find generate_xmp_sidecar in xmp.rs"]
        brace_start = gen_match.end() - 1
        brace_count = 1
        i = brace_start + 1
        while i < len(content_xmp) and brace_count > 0:
            if content_xmp[i] == "{":
                brace_count += 1
            elif content_xmp[i] == "}":
                brace_count -= 1
            i += 1
        gen_text = content_xmp[brace_start:i]

        # Extract parse_xmp_sidecar body
        parse_match = re.search(r"pub fn parse_xmp_sidecar\([^)]*\)\s*->\s*Result<XmpData,\s*String>\s*\{", content_xmp)
        if not parse_match:
            return ["Could not find parse_xmp_sidecar in xmp.rs"]
        brace_start = parse_match.end() - 1
        brace_count = 1
        i = brace_start + 1
        while i < len(content_xmp) and brace_count > 0:
            if content_xmp[i] == "{":
                brace_count += 1
            elif content_xmp[i] == "}":
                brace_count -= 1
            i += 1
        parse_text = content_xmp[brace_start:i]

        for r_field in rust_fields:
            # Check serialization
            if f"data.edits.{r_field}" not in gen_text:
                violations.append(f"EditSettings.{r_field} is NOT serialized into XMP in firstproof-engine/src/xmp.rs generate_xmp_sidecar")
            # Check deserialization
            if f"data.edits.{r_field} =" not in parse_text and f"data.edits.{r_field}." not in parse_text:
                violations.append(f"EditSettings.{r_field} is NOT deserialized from XMP in firstproof-engine/src/xmp.rs parse_xmp_sidecar")

    except Exception as e:
        violations.append(f"Failed to check XMP sidecar parity: {e}")

    return violations

def check_swift_duplicate_filenames():
    """Prevent SwiftPM 'multiple producers' build failures from duplicate .swift basenames."""
    swift_root = ROOT_DIR / "FirstProofApp" / "Sources"
    if not swift_root.exists():
        return []

    seen = {}
    violations = []
    for path in sorted(swift_root.rglob("*.swift")):
        rel = str(path.relative_to(ROOT_DIR))
        if path.name in seen:
            violations.append(
                f"Duplicate Swift basename '{path.name}': {seen[path.name]} and {rel} "
                "(causes SwiftPM 'multiple producers' executable build error)"
            )
        else:
            seen[path.name] = rel
    return violations

def check_swift_and_rust_file_size_budgets():
    """Enforce modularity ceilings on Swift & Rust production files (with shrink-only ratchets for legacy large files)."""
    violations = []

    swift_root = ROOT_DIR / "FirstProofApp" / "Sources"
    swift_max = 550
    swift_ratchet = {
        "FirstProofApp/Sources/ViewModels/AppViewModel+Editor.swift": 1125,
        "FirstProofApp/Sources/ViewModels/AppViewModel.swift": 1087,
        "FirstProofApp/Sources/ViewModels/AppViewModel+Catalog.swift": 1066,
        "FirstProofApp/Sources/Services/DebugIPCService.swift": 758,
        "FirstProofApp/Sources/ViewModels/AppViewModel+Selection.swift": 705,
        "FirstProofApp/Sources/Views/CropOverlayView.swift": 601,
        "FirstProofApp/Sources/Services/ThumbnailCache.swift": 591,
    }
    if swift_root.exists():
        for path in sorted(swift_root.rglob("*.swift")):
            rel = str(path.relative_to(ROOT_DIR))
            limit = swift_ratchet.get(rel, swift_max)
            line_count = len(path.read_text(encoding="utf-8").splitlines())
            if line_count > limit:
                violations.append(
                    f"{rel} has {line_count} lines (limit: {limit}). Split into focused modules."
                )

    rust_max = 700
    rust_ratchet = {
        "firstproof-engine/src/color/pipeline.rs": 1785,
        "firstproof-engine/src/raw.rs": 1334,
        "firstproof-engine/src/xmp.rs": 1167,
        "firstproof-engine/src/container/opcodes.rs": 1036,
        "firstproof-core/src/db/workflows.rs": 984,
        "firstproof-core/src/export/mod.rs": 853,
        "firstproof-core/src/color/dcp.rs": 835,
        "firstproof-core/src/lut.rs": 719,
    }
    for crate in ("firstproof-engine", "firstproof-app-core", "firstproof-core", "firstproof-wasm", "firstproof-renderer", "firstproof-linux"):
        src_root = ROOT_DIR / crate / "src"
        if not src_root.exists():
            continue
        for path in sorted(src_root.rglob("*.rs")):
            rel = str(path.relative_to(ROOT_DIR))
            if path.name == "tests.rs" or "/bin/" in rel or "/shaders/" in rel:
                continue
            limit = rust_ratchet.get(rel, rust_max)
            line_count = len(path.read_text(encoding="utf-8").splitlines())
            if line_count > limit:
                violations.append(
                    f"{rel} has {line_count} lines (limit: {limit}). Split into focused modules."
                )

    return violations

def check_no_legacy_remnants():
    """Enforce zero occurrences of retired pre-rename identifiers across source and documentation."""
    retired = re.compile(r"lumen" + r"box", re.IGNORECASE)
    skip_dirs = {".git", ".build", "target", "node_modules", ".venv", "dist", "pkg", "pkg-web", "build"}
    scan_exts = {".rs", ".swift", ".ts", ".js", ".kt", ".py", ".sh", ".md", ".html", ".css", ".toml", ".json", ".yml", ".yaml", ".wgsl", ".metal"}
    violations = []

    for root, dirs, files in os.walk(ROOT_DIR):
        dirs[:] = [d for d in dirs if d not in skip_dirs]
        for fname in files:
            fpath = Path(root) / fname
            if fpath.suffix.lower() not in scan_exts and fname != ".gitignore":
                continue
            try:
                content = fpath.read_text(encoding="utf-8")
            except UnicodeDecodeError:
                continue
            for idx, line in enumerate(content.splitlines(), start=1):
                if retired.search(line):
                    violations.append(f"{fpath.relative_to(ROOT_DIR)}:{idx} -> Retired pre-rename identifier found")
                    break

    return violations

def check_linux_inspector_schema_compliance():
    """Enforce ADR-0009: Linux Develop Inspector must stay schema-driven on normalized [0.0, 1.0] ranges."""
    inspector_rs = ROOT_DIR / "firstproof-linux" / "src" / "widgets" / "inspector.rs"
    if not inspector_rs.exists():
        return []

    violations = []
    content = inspector_rs.read_text(encoding="utf-8")
    stripped = re.sub(r"//.*", "", content)

    if "all_slider_specs" not in stripped:
        violations.append(
            "firstproof-linux/src/widgets/inspector.rs must drive scalar sliders from firstproof_engine::all_slider_specs()"
        )

    if "Scale::with_range(" in stripped:
        for idx, line in enumerate(content.splitlines(), start=1):
            if "Scale::with_range(" in line and not line.lstrip().startswith("//"):
                violations.append(
                    f"firstproof-linux/src/widgets/inspector.rs:{idx} -> Forbidden gtk4::Scale::with_range (use normalized [0.0, 1.0] Adjustment driven by schema.rs)"
                )

    for match in re.finditer(r"Adjustment::new\s*\(", stripped):
        line_num = stripped[:match.start()].count("\n") + 1
        pos = match.end()
        depth = 1
        while pos < len(stripped) and depth > 0:
            ch = stripped[pos]
            if ch == "(":
                depth += 1
            elif ch == ")":
                depth -= 1
            pos += 1
        args_str = stripped[match.end():pos - 1]
        args = [a.strip() for a in args_str.split(",")]
        if len(args) < 3 or args[1] != "0.0" or args[2] != "1.0":
            violations.append(
                f"firstproof-linux/src/widgets/inspector.rs:{line_num} -> Adjustment::new must use normalized bounds (0.0, 1.0), found ({args_str})"
            )

    return violations

def main():
    all_violations = []
    
    wasm_violations = check_wasm_hedges()
    if wasm_violations:
        all_violations.extend(["[Anti-Hedge Wasm Violations]", *wasm_violations])
        
    boundary_violations = check_boundary_anchoring()
    if boundary_violations:
        all_violations.extend(["[Boundary Anchoring Violations]", *boundary_violations])
        
    biome_violations = check_biome_strictness()
    if biome_violations:
        all_violations.extend(["[Biome Strictness Violations]", *biome_violations])
        
    ffi_violations = check_swift_ffi_swallowing()
    if ffi_violations:
        all_violations.extend(["[Swift Rust-FFI Error Swallowing Violations]", *ffi_violations])

    glass_violations = check_no_liquid_glass()
    if glass_violations:
        all_violations.extend(["[Liquid Glass & Translucency Violations]", *glass_violations])

    inspector_violations = check_inspector_undo_handling()
    if inspector_violations:
        all_violations.extend(["[Inspector Undo/Redo Missing Handling Violations]", *inspector_violations])

    parity_violations = check_edit_settings_parity()
    if parity_violations:
        all_violations.extend(["[EditSettings Darkroom History Parity Violations]", *parity_violations])

    xmp_violations = check_xmp_sidecar_parity()
    if xmp_violations:
        all_violations.extend(["[XMP Sidecar EditSettings Parity Violations]", *xmp_violations])

    token_defense_violations = check_token_defense_coverage()
    if token_defense_violations:
        all_violations.extend(["[Token-Defense Coverage Violations]", *token_defense_violations])

    kotlin_size_violations = check_kotlin_file_size_budget()
    if kotlin_size_violations:
        all_violations.extend(["[Kotlin File-Size Modularity Violations]", *kotlin_size_violations])

    kotlin_ffi_violations = check_kotlin_ffi_swallowing()
    if kotlin_ffi_violations:
        all_violations.extend(["[Kotlin FFI Error-Swallowing Violations]", *kotlin_ffi_violations])

    vm_test_violations = check_android_viewmodel_test_reality()
    if vm_test_violations:
        all_violations.extend(["[Android ViewModel/Reducer Test Reality Violations]", *vm_test_violations])

    dup_swift_violations = check_swift_duplicate_filenames()
    if dup_swift_violations:
        all_violations.extend(["[Duplicate Swift Filename Violations]", *dup_swift_violations])

    size_violations = check_swift_and_rust_file_size_budgets()
    if size_violations:
        all_violations.extend(["[Swift/Rust File-Size Modularity Violations]", *size_violations])

    legacy_violations = check_no_legacy_remnants()
    if legacy_violations:
        all_violations.extend(["[Retired Pre-Rename Identifier Violations]", *legacy_violations])

    linux_schema_violations = check_linux_inspector_schema_compliance()
    if linux_schema_violations:
        all_violations.extend(["[Linux Inspector Schema Compliance Violations]", *linux_schema_violations])

    if all_violations:
        print("❌ Architectural Anti-Slop & Invariant Sensor FAILED:")
        for v in all_violations:
            print(f"  {v}")
        return 1
    else:
        print("✅ Architectural Anti-Slop & Invariant Sensor: ALL INVARIANTS PASSED")
        return 0

if __name__ == "__main__":
    sys.exit(main())
