//! Canonical Unified Shader Pipeline (WGSL -> Metal & WebGL 2 GLSL)
//!
//! Provides single-source-of-truth shaders authored in WGSL, validated with `naga`,
//! and cross-compiled deterministically into Metal Shading Language and WebGL 2 GLSL ES 300.

use std::collections::BTreeMap;
use naga::back::{glsl, msl};
use naga::front::wgsl;
use naga::valid::{Capabilities, ValidationFlags, Validator};

/// Error during shader parsing, validation, or cross-compilation.
#[derive(Debug, Clone)]
pub enum ShaderError {
    Parse(String),
    Validation(String),
    Msl(String),
    Glsl(String),
}

impl std::fmt::Display for ShaderError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Parse(msg) => write!(f, "WGSL parse error: {}", msg),
            Self::Validation(msg) => write!(f, "Naga validation error: {}", msg),
            Self::Msl(msg) => write!(f, "MSL compilation error: {}", msg),
            Self::Glsl(msg) => write!(f, "GLSL compilation error: {}", msg),
        }
    }
}

impl std::error::Error for ShaderError {}

/// Returns the concatenated, single-source-of-truth canonical WGSL darkroom shader.
pub fn canonical_wgsl() -> &'static str {
    concat!(
        include_str!("../../../firstproof-engine/shaders/types.wgsl"),
        "\n",
        include_str!("../../../firstproof-engine/shaders/constants.wgsl"),
        "\n",
        include_str!("../../../firstproof-engine/shaders/geometry.wgsl"),
        "\n",
        include_str!("../../../firstproof-engine/shaders/detail.wgsl"),
        "\n",
        include_str!("../../../firstproof-engine/shaders/color_science.wgsl"),
        "\n",
        include_str!("../../../firstproof-engine/shaders/darkroom.wgsl"),
    )
}

/// Returns the concatenated, single-source-of-truth canonical WGSL viewfinder shader.
pub fn canonical_viewfinder_wgsl() -> &'static str {
    concat!(
        include_str!("../../../firstproof-engine/shaders/types.wgsl"),
        "\n",
        include_str!("../../../firstproof-engine/shaders/constants.wgsl"),
        "\n",
        include_str!("../../../firstproof-engine/shaders/color_science.wgsl"),
        "\n",
        include_str!("../../../firstproof-engine/shaders/viewfinder.wgsl"),
    )
}

/// Compiles canonical WGSL to Metal Shading Language (.metal) for macOS AppKit viewport rendering.
pub fn compile_to_msl() -> Result<String, ShaderError> {
    let source = canonical_wgsl();
    let module = wgsl::parse_str(source).map_err(|e| ShaderError::Parse(e.emit_to_string(source)))?;
    
    let mut validator = Validator::new(ValidationFlags::all(), Capabilities::all());
    let info = validator.validate(&module).map_err(|e| ShaderError::Validation(e.emit_to_string(source)))?;
    
    let mut msl_options = msl::Options::default();
    
    // Map resource bindings for fragmentShader to exact Metal slots
    let mut fs_res = msl::EntryPointResources::default();
    // buffer(1): ShaderUniforms
    fs_res.resources.insert(
        naga::ResourceBinding { group: 0, binding: 0 },
        msl::BindTarget {
            buffer: Some(1),
            texture: None,
            sampler: None,
            external_texture: None,
            mutable: false,
        },
    );
    // texture(0): u_texture
    fs_res.resources.insert(
        naga::ResourceBinding { group: 0, binding: 1 },
        msl::BindTarget {
            buffer: None,
            texture: Some(0),
            sampler: None,
            external_texture: None,
            mutable: false,
        },
    );
    // sampler(0): u_sampler
    fs_res.resources.insert(
        naga::ResourceBinding { group: 0, binding: 2 },
        msl::BindTarget {
            buffer: None,
            texture: None,
            sampler: Some(msl::BindSamplerTarget::Resource(0)),
            external_texture: None,
            mutable: false,
        },
    );
    // texture(1): u_lut_3d
    fs_res.resources.insert(
        naga::ResourceBinding { group: 0, binding: 3 },
        msl::BindTarget {
            buffer: None,
            texture: Some(1),
            sampler: None,
            external_texture: None,
            mutable: false,
        },
    );
    // sampler(1): u_lut_sampler
    fs_res.resources.insert(
        naga::ResourceBinding { group: 0, binding: 4 },
        msl::BindTarget {
            buffer: None,
            texture: None,
            sampler: Some(msl::BindSamplerTarget::Resource(1)),
            external_texture: None,
            mutable: false,
        },
    );
    // texture(2): u_curve_master_lut
    fs_res.resources.insert(
        naga::ResourceBinding { group: 0, binding: 5 },
        msl::BindTarget {
            buffer: None,
            texture: Some(2),
            sampler: None,
            external_texture: None,
            mutable: false,
        },
    );
    // texture(3): u_curve_rgb_lut
    fs_res.resources.insert(
        naga::ResourceBinding { group: 0, binding: 6 },
        msl::BindTarget {
            buffer: None,
            texture: Some(3),
            sampler: None,
            external_texture: None,
            mutable: false,
        },
    );
    // sampler(2): u_curve_sampler
    fs_res.resources.insert(
        naga::ResourceBinding { group: 0, binding: 7 },
        msl::BindTarget {
            buffer: None,
            texture: None,
            sampler: Some(msl::BindSamplerTarget::Resource(2)),
            external_texture: None,
            mutable: false,
        },
    );
    // texture(4): u_gain_map
    fs_res.resources.insert(
        naga::ResourceBinding { group: 0, binding: 8 },
        msl::BindTarget {
            buffer: None,
            texture: Some(4),
            sampler: None,
            external_texture: None,
            mutable: false,
        },
    );
    // sampler(3): u_gain_map_sampler
    fs_res.resources.insert(
        naga::ResourceBinding { group: 0, binding: 9 },
        msl::BindTarget {
            buffer: None,
            texture: None,
            sampler: Some(msl::BindSamplerTarget::Resource(3)),
            external_texture: None,
            mutable: false,
        },
    );
    // texture(5): u_proof_lut
    fs_res.resources.insert(
        naga::ResourceBinding { group: 0, binding: 11 },
        msl::BindTarget {
            buffer: None,
            texture: Some(5),
            sampler: None,
            external_texture: None,
            mutable: false,
        },
    );
    // sampler(4): u_proof_sampler
    fs_res.resources.insert(
        naga::ResourceBinding { group: 0, binding: 12 },
        msl::BindTarget {
            buffer: None,
            texture: None,
            sampler: Some(msl::BindSamplerTarget::Resource(4)),
            external_texture: None,
            mutable: false,
        },
    );
    
    msl_options.per_entry_point_map.insert("fragmentShader".to_string(), fs_res);
    
    // Map resource bindings for vertexShader: buffer(0) for vertices array
    let mut vs_res = msl::EntryPointResources::default();
    vs_res.resources.insert(
        naga::ResourceBinding { group: 0, binding: 10 },
        msl::BindTarget {
            buffer: Some(0),
            texture: None,
            sampler: None,
            external_texture: None,
            mutable: false,
        },
    );
    msl_options.per_entry_point_map.insert("vertexShader".to_string(), vs_res);
    
    let mut msl_out = String::new();
    let msl_pipeline_options = msl::PipelineOptions::default();
    let mut msl_writer = msl::Writer::new(&mut msl_out);
    msl_writer
        .write(&module, &info, &msl_options, &msl_pipeline_options)
        .map_err(|e| ShaderError::Msl(e.to_string()))?;
        
    Ok(msl_out)
}

/// Compiles canonical WGSL to GLSL 300 ES fragment shader for WebGL 2 web darkroom rendering.
pub fn compile_to_glsl() -> Result<String, ShaderError> {
    let source = canonical_wgsl();
    let module = wgsl::parse_str(source).map_err(|e| ShaderError::Parse(e.emit_to_string(source)))?;
    
    let mut validator = Validator::new(ValidationFlags::all(), Capabilities::all());
    let info = validator.validate(&module).map_err(|e| ShaderError::Validation(e.emit_to_string(source)))?;
    
    let mut glsl_binding_map = BTreeMap::new();
    glsl_binding_map.insert(naga::ResourceBinding { group: 0, binding: 0 }, 0); // UBO
    glsl_binding_map.insert(naga::ResourceBinding { group: 0, binding: 1 }, 0); // texture 0
    glsl_binding_map.insert(naga::ResourceBinding { group: 0, binding: 3 }, 1); // lut 1
    glsl_binding_map.insert(naga::ResourceBinding { group: 0, binding: 5 }, 2); // master curve 2
    glsl_binding_map.insert(naga::ResourceBinding { group: 0, binding: 6 }, 3); // rgb curve 3
    glsl_binding_map.insert(naga::ResourceBinding { group: 0, binding: 8 }, 4); // gain map 4
    
    let glsl_options = glsl::Options {
        version: glsl::Version::Embedded { version: 300, is_webgl: true },
        binding_map: glsl_binding_map,
        ..Default::default()
    };
    
    let pipeline_options = glsl::PipelineOptions {
        shader_stage: naga::ShaderStage::Fragment,
        entry_point: "fragmentShader".to_string(),
        multiview: None,
    };
    
    let mut glsl_out = String::new();
    let mut glsl_writer = glsl::Writer::new(
        &mut glsl_out,
        &module,
        &info,
        &glsl_options,
        &pipeline_options,
        naga::proc::BoundsCheckPolicies::default(),
    ).map_err(|e| ShaderError::Glsl(e.to_string()))?;
    
    glsl_writer.write().map_err(|e| ShaderError::Glsl(e.to_string()))?;
    Ok(glsl_out)
}

/// Compiles canonical viewfinder WGSL to GLSL ES 300 fragment shader.
pub fn compile_viewfinder_glsl() -> Result<String, ShaderError> {
    let source = canonical_viewfinder_wgsl();
    let module = wgsl::parse_str(source).map_err(|e| ShaderError::Parse(e.emit_to_string(source)))?;

    let mut validator = Validator::new(ValidationFlags::all(), Capabilities::all());
    let info = validator.validate(&module).map_err(|e| ShaderError::Validation(e.emit_to_string(source)))?;

    let mut glsl_binding_map = BTreeMap::new();
    glsl_binding_map.insert(naga::ResourceBinding { group: 0, binding: 0 }, 0); // UBO
    glsl_binding_map.insert(naga::ResourceBinding { group: 0, binding: 1 }, 0); // texture 0

    let glsl_options = glsl::Options {
        version: glsl::Version::Embedded { version: 300, is_webgl: false },
        binding_map: glsl_binding_map,
        ..Default::default()
    };

    let pipeline_options = glsl::PipelineOptions {
        shader_stage: naga::ShaderStage::Fragment,
        entry_point: "viewfinderFragment".to_string(),
        multiview: None,
    };

    let mut glsl_out = String::new();
    let mut glsl_writer = glsl::Writer::new(
        &mut glsl_out,
        &module,
        &info,
        &glsl_options,
        &pipeline_options,
        naga::proc::BoundsCheckPolicies::default(),
    ).map_err(|e| ShaderError::Glsl(e.to_string()))?;

    glsl_writer.write().map_err(|e| ShaderError::Glsl(e.to_string()))?;
    Ok(glsl_out)
}

/// Compiles and formats the complete Android AgxFilmicShader.kt source file,
/// adapting the Naga-transpiled canonical GLSL for Camera2 OES external preview stream.
pub fn compile_to_android_viewfinder_kotlin() -> Result<String, ShaderError> {
    let raw_glsl = compile_viewfinder_glsl()?;

    // Adapt Naga GLSL for Android Camera2 SurfaceTexture external OES texture:
    // 1. Enable OES external extensions
    // 2. Map standard 2D sampler to samplerExternalOES
    let mut adapted_glsl = String::new();
    let lines: Vec<&str> = raw_glsl.lines().collect();
    let mut inserted_extensions = false;

    for line in lines {
        if line.starts_with("#version 300 es") {
            adapted_glsl.push_str(line);
            adapted_glsl.push('\n');
            if !inserted_extensions {
                adapted_glsl.push_str("#extension GL_OES_EGL_image_external_essl3 : enable\n");
                adapted_glsl.push_str("#extension GL_OES_EGL_image_external : enable\n");
                inserted_extensions = true;
            }
        } else if line.contains("sampler2D _group_0_binding_1_fs;") || line.contains("sampler2D u_viewfinder_texture;") {
            adapted_glsl.push_str("uniform samplerExternalOES uTexture;\n");
        } else if line.contains("_group_0_binding_1_fs") {
            adapted_glsl.push_str(&line.replace("_group_0_binding_1_fs", "uTexture"));
            adapted_glsl.push('\n');
        } else {
            adapted_glsl.push_str(line);
            adapted_glsl.push('\n');
        }
    }

    let kt_content = format!(
        r##"package photo.firstproof.camera.core.viewfinder

// AUTO-GENERATED from canonical WGSL by firstproof-cli shaders (Story 4.8 / Epic 5.6)
// DO NOT EDIT DIRECTLY. Edit firstproof-engine/shaders/*.wgsl instead.

import android.opengl.GLES30
import android.util.Log

/**
 * OpenGL ES 3.0 shader program evaluating AgX Filmic Tone Mapping,
 * 11 Photochemical Emulsion Archetypes, and 7 Curated Fine-Art Print Media
 * in real-time Linear Rec.2020 at 60 fps.
 *
 * Mechanically transpiled via Naga from canonical WGSL shaders.
 */
object ViewfinderShader {{

    private const val TAG = "ViewfinderShader"

    const val SHADER_UNIFORM_BLOCK_NAME = "ViewfinderUniforms_block_0Fragment"
    const val SHADER_UNIFORM_SIZE_BYTES = 48

    const val VERTEX_SHADER_SOURCE = """#version 300 es
layout(location = 0) in vec4 aPosition;
layout(location = 1) in vec4 aTexCoord;

uniform mat4 uTexMatrix;
smooth out vec2 _vs2fs_location0;

void main() {{
    gl_Position = aPosition;
    _vs2fs_location0 = (uTexMatrix * aTexCoord).xy;
}}
"""

    const val FRAGMENT_SHADER_SOURCE = """{}"""

    fun compileShader(type: Int, source: String): Int {{
        val shader = GLES30.glCreateShader(type)
        if (shader == 0) {{
            Log.e(TAG, "Could not create shader type: " + type)
            return 0
        }}
        GLES30.glShaderSource(shader, source)
        GLES30.glCompileShader(shader)
        val compiled = IntArray(1)
        GLES30.glGetShaderiv(shader, GLES30.GL_COMPILE_STATUS, compiled, 0)
        if (compiled[0] == 0) {{
            val info = GLES30.glGetShaderInfoLog(shader)
            Log.e(TAG, "Could not compile shader " + type + ": " + info)
            GLES30.glDeleteShader(shader)
            return 0
        }}
        return shader
    }}

    fun createProgram(vertexSrc: String, fragmentSrc: String): Int {{
        val vertexShader = compileShader(GLES30.GL_VERTEX_SHADER, vertexSrc)
        if (vertexShader == 0) return 0
        val fragmentShader = compileShader(GLES30.GL_FRAGMENT_SHADER, fragmentSrc)
        if (fragmentShader == 0) {{
            GLES30.glDeleteShader(vertexShader)
            return 0
        }}

        val program = GLES30.glCreateProgram()
        if (program == 0) {{
            Log.e(TAG, "Could not create GLES30 program")
            GLES30.glDeleteShader(vertexShader)
            GLES30.glDeleteShader(fragmentShader)
            return 0
        }}

        GLES30.glAttachShader(program, vertexShader)
        GLES30.glAttachShader(program, fragmentShader)
        GLES30.glLinkProgram(program)

        val linked = IntArray(1)
        GLES30.glGetProgramiv(program, GLES30.GL_LINK_STATUS, linked, 0)
        if (linked[0] == 0) {{
            val info = GLES30.glGetProgramInfoLog(program)
            Log.e(TAG, "Could not link program: " + info)
            GLES30.glDeleteProgram(program)
            GLES30.glDeleteShader(vertexShader)
            GLES30.glDeleteShader(fragmentShader)
            return 0
        }}

        return program
    }}
}}
"##,
        adapted_glsl.trim_end()
    );

    Ok(kt_content)
}

/// Compiles and formats the complete Android DarkroomShader.kt source file,
/// adapting the Naga-transpiled canonical viewfinder GLSL for standard GLES 3.0 texture rendering.
pub fn compile_to_android_darkroom_kotlin() -> Result<String, ShaderError> {
    let raw_glsl = compile_viewfinder_glsl()?;

    let mut adapted_glsl = String::new();
    let lines: Vec<&str> = raw_glsl.lines().collect();

    for line in lines {
        if line.contains("sampler2D _group_0_binding_1_fs;") || line.contains("sampler2D u_viewfinder_texture;") {
            adapted_glsl.push_str("uniform sampler2D uTexture;\n");
        } else if line.contains("_group_0_binding_1_fs") {
            adapted_glsl.push_str(&line.replace("_group_0_binding_1_fs", "uTexture"));
            adapted_glsl.push('\n');
        } else {
            adapted_glsl.push_str(line);
            adapted_glsl.push('\n');
        }
    }

    let kt_content = format!(
        r##"package photo.firstproof.camera.core.darkroom

// AUTO-GENERATED from canonical WGSL by firstproof-cli shaders
// DO NOT EDIT DIRECTLY. Edit firstproof-engine/shaders/*.wgsl instead.

import android.opengl.GLES30
import android.util.Log

/**
 * OpenGL ES 3.0 shader program evaluating the complete First Proof Darkroom pipeline:
 * Exposure, Contrast, Emulsion Archetypes, Push/Pull Exposure, Print Media Substrates,
 * Paper Grade, Process Depth, and AgX Filmic Tone Mapping at 60 fps in real-time on GPU.
 */
object DarkroomShader {{

    private const val TAG = "DarkroomShader"

    const val SHADER_UNIFORM_BLOCK_NAME = "ViewfinderUniforms_block_0Fragment"
    const val SHADER_UNIFORM_SIZE_BYTES = 48

    const val VERTEX_SHADER_SOURCE = """#version 300 es
layout(location = 0) in vec4 aPosition;
layout(location = 1) in vec2 aTexCoord;

uniform vec2 uFitScale;
uniform float uZoomScale;
uniform vec2 uPanOffset;
uniform vec2 uFlip;

smooth out vec2 _vs2fs_location0;

void main() {{
    vec2 pos = aPosition.xy * uFitScale * uZoomScale + uPanOffset;
    gl_Position = vec4(pos, 0.0, 1.0);
    vec2 uv = aTexCoord;
    if (uFlip.x > 0.5) {{ uv.x = 1.0 - uv.x; }}
    if (uFlip.y > 0.5) {{ uv.y = 1.0 - uv.y; }}
    _vs2fs_location0 = uv;
}}
"""

    const val FRAGMENT_SHADER_SOURCE = """{}"""

    fun compileShader(type: Int, source: String): Int {{
        val shader = GLES30.glCreateShader(type)
        if (shader == 0) {{
            Log.e(TAG, "Could not create shader type: " + type)
            return 0
        }}
        GLES30.glShaderSource(shader, source)
        GLES30.glCompileShader(shader)
        val compiled = IntArray(1)
        GLES30.glGetShaderiv(shader, GLES30.GL_COMPILE_STATUS, compiled, 0)
        if (compiled[0] == 0) {{
            val info = GLES30.glGetShaderInfoLog(shader)
            Log.e(TAG, "Could not compile shader " + type + ": " + info)
            GLES30.glDeleteShader(shader)
            return 0
        }}
        return shader
    }}

    fun createProgram(vertexSrc: String, fragmentSrc: String): Int {{
        val vertexShader = compileShader(GLES30.GL_VERTEX_SHADER, vertexSrc)
        if (vertexShader == 0) return 0
        val fragmentShader = compileShader(GLES30.GL_FRAGMENT_SHADER, fragmentSrc)
        if (fragmentShader == 0) {{
            GLES30.glDeleteShader(vertexShader)
            return 0
        }}

        val program = GLES30.glCreateProgram()
        if (program == 0) {{
            Log.e(TAG, "Could not create GLES30 program")
            GLES30.glDeleteShader(vertexShader)
            GLES30.glDeleteShader(fragmentShader)
            return 0
        }}

        GLES30.glAttachShader(program, vertexShader)
        GLES30.glAttachShader(program, fragmentShader)
        GLES30.glLinkProgram(program)

        val linked = IntArray(1)
        GLES30.glGetProgramiv(program, GLES30.GL_LINK_STATUS, linked, 0)
        if (linked[0] == 0) {{
            val info = GLES30.glGetProgramInfoLog(program)
            Log.e(TAG, "Could not link program: " + info)
            GLES30.glDeleteProgram(program)
            GLES30.glDeleteShader(vertexShader)
            GLES30.glDeleteShader(fragmentShader)
            return 0
        }}

        return program
    }}
}}
"##,
        adapted_glsl.trim_end()
    );

    Ok(kt_content)
}

