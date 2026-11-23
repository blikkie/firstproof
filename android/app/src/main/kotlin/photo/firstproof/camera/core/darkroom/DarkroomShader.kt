package photo.firstproof.camera.core.darkroom

import android.content.Context
import android.opengl.GLES30
import android.util.Log

/**
 * OpenGL ES 3.0 shader program evaluating the canonical First Proof Darkroom pipeline
 * transpiled from canonical WGSL by firstproof-cli shaders into assets/shaders/darkroom.frag.glsl.
 */
object DarkroomShader {

    private const val TAG = "DarkroomShader"

    const val SHADER_ASSET_PATH = "shaders/darkroom.frag.glsl"
    const val SHADER_UNIFORM_BLOCK_NAME = "ShaderUniforms_block_0Fragment"
    const val SHADER_UNIFORM_SIZE_BYTES = 368

    // Canonical samplers matching WebGLRenderer.ts and Naga bindings
    const val SAMPLER_TEXTURE = "_group_0_binding_1_fs"      // Unit 0: Main Image (Linear Rec.2020 RGBA16F or Proof JPEG)
    const val SAMPLER_LUT3D = "_group_0_binding_3_fs"        // Unit 1: 3D Color LUT (33x33x33)
    const val SAMPLER_CURVE_MASTER = "_group_0_binding_5_fs" // Unit 2: Master Tone Curve (256x1 R32F/RGBA)
    const val SAMPLER_CURVE_RGB = "_group_0_binding_6_fs"    // Unit 3: RGB Channels Tone Curve (256x1 R32F/RGBA)
    const val SAMPLER_GAIN_MAP = "_group_0_binding_8_fs"     // Unit 4: Apple/Ultra HDR Gain Map
    const val SAMPLER_PROOF_LUT = "_group_0_binding_11_fs"   // Unit 5: Soft Proof ICC 3D LUT

    const val VERTEX_SHADER_SOURCE = """#version 300 es
layout(location = 0) in vec4 aPosition;
layout(location = 1) in vec2 aTexCoord;

uniform vec2 uFitScale;
uniform float uZoomScale;
uniform vec2 uPanOffset;
uniform vec2 uFlip;

smooth out vec2 _vs2fs_location0;

void main() {
    vec2 pos = aPosition.xy * uFitScale * uZoomScale + uPanOffset;
    gl_Position = vec4(pos, 0.0, 1.0);
    vec2 uv = aTexCoord;
    if (uFlip.x > 0.5) { uv.x = 1.0 - uv.x; }
    if (uFlip.y > 0.5) { uv.y = 1.0 - uv.y; }
    _vs2fs_location0 = uv;
}
"""

    fun loadFragmentShaderSource(context: Context): String {
        return context.assets.open(SHADER_ASSET_PATH).bufferedReader().use { it.readText() }
    }

    fun compileShader(type: Int, source: String): Int {
        val shader = GLES30.glCreateShader(type)
        if (shader == 0) {
            Log.e(TAG, "Could not create shader type: $type")
            return 0
        }
        GLES30.glShaderSource(shader, source)
        GLES30.glCompileShader(shader)
        val compiled = IntArray(1)
        GLES30.glGetShaderiv(shader, GLES30.GL_COMPILE_STATUS, compiled, 0)
        if (compiled[0] == 0) {
            val info = GLES30.glGetShaderInfoLog(shader)
            Log.e(TAG, "Could not compile shader $type: $info")
            GLES30.glDeleteShader(shader)
            return 0
        }
        return shader
    }

    fun createProgram(context: Context): Int {
        val fragmentSrc = loadFragmentShaderSource(context)
        return createProgram(VERTEX_SHADER_SOURCE, fragmentSrc)
    }

    fun createProgram(vertexSrc: String, fragmentSrc: String): Int {
        val vertexShader = compileShader(GLES30.GL_VERTEX_SHADER, vertexSrc)
        if (vertexShader == 0) return 0
        val fragmentShader = compileShader(GLES30.GL_FRAGMENT_SHADER, fragmentSrc)
        if (fragmentShader == 0) {
            GLES30.glDeleteShader(vertexShader)
            return 0
        }

        val program = GLES30.glCreateProgram()
        if (program == 0) {
            Log.e(TAG, "Could not create GLES30 program")
            GLES30.glDeleteShader(vertexShader)
            GLES30.glDeleteShader(fragmentShader)
            return 0
        }

        GLES30.glAttachShader(program, vertexShader)
        GLES30.glAttachShader(program, fragmentShader)
        GLES30.glLinkProgram(program)

        val linked = IntArray(1)
        GLES30.glGetProgramiv(program, GLES30.GL_LINK_STATUS, linked, 0)
        if (linked[0] == 0) {
            val info = GLES30.glGetProgramInfoLog(program)
            Log.e(TAG, "Could not link program: $info")
            GLES30.glDeleteProgram(program)
            GLES30.glDeleteShader(vertexShader)
            GLES30.glDeleteShader(fragmentShader)
            return 0
        }

        return program
    }
}
