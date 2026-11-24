package photo.firstproof.camera.core.viewfinder

import android.content.Context
import android.opengl.GLES30
import android.util.Log

/**
 * OpenGL ES 3.0 shader program evaluating AgX Filmic Tone Mapping,
 * Photochemical Emulsion Archetypes, and Curated Fine-Art Print Media
 * in real-time Linear Rec.2020 at 60 fps.
 *
 * Loads the canonical Naga-transpiled GLSL ES 300 fragment shader from
 * `assets/shaders/viewfinder.frag.glsl`.
 */
object ViewfinderShader {

    private const val TAG = "ViewfinderShader"

    const val SHADER_ASSET_PATH = "shaders/viewfinder.frag.glsl"
    const val SHADER_UNIFORM_BLOCK_NAME = "ViewfinderUniforms_block_0Fragment"
    const val SHADER_UNIFORM_SIZE_BYTES = 48

    const val VERTEX_SHADER_SOURCE = """#version 300 es
layout(location = 0) in vec4 aPosition;
layout(location = 1) in vec4 aTexCoord;

uniform mat4 uTexMatrix;
smooth out vec2 _vs2fs_location0;

void main() {
    gl_Position = aPosition;
    _vs2fs_location0 = (uTexMatrix * aTexCoord).xy;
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
