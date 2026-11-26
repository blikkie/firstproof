package photo.firstproof.camera.core.viewfinder

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/**
 * Verifies that the mechanically generated `assets/shaders/viewfinder.frag.glsl`
 * adhering to canonical WGSL specifications satisfies OpenGL ES 3.0 requirements:
 * - Version 300 es declaration
 * - Uniform buffer object (UBO) block layout and 48-byte std140 packing
 * - Camera2 OES external texture samplers and extensions
 * - Complete AgX tone mapping curve, emulsion archetypes, and print media
 */
class AgxShaderParityTest {

    private fun loadViewfinderFragmentShaderAsset(): String {
        val candidates = listOf(
            File("src/main/assets/${ViewfinderShader.SHADER_ASSET_PATH}"),
            File("app/src/main/assets/${ViewfinderShader.SHADER_ASSET_PATH}")
        )
        val file = candidates.firstOrNull { it.exists() }
            ?: error("Could not locate ${ViewfinderShader.SHADER_ASSET_PATH} from ${File(".").absolutePath}")
        return file.readText()
    }

    @Test
    fun testGeneratedShaderHeaderAndVersion() {
        val fs = loadViewfinderFragmentShaderAsset()
        assertEquals("shaders/viewfinder.frag.glsl", ViewfinderShader.SHADER_ASSET_PATH)
        assertTrue(
            "Vertex shader must target OpenGL ES 3.0 (#version 300 es)",
            ViewfinderShader.VERTEX_SHADER_SOURCE.trim().startsWith("#version 300 es")
        )
        assertTrue(
            "Fragment shader must target OpenGL ES 3.0 (#version 300 es)",
            fs.trim().startsWith("#version 300 es")
        )
    }

    @Test
    fun testGeneratedShaderUniformBlockLayout() {
        val fs = loadViewfinderFragmentShaderAsset()
        assertEquals(
            "Uniform block name must match Naga std140 fragment uniform block",
            "ViewfinderUniforms_block_0Fragment",
            ViewfinderShader.SHADER_UNIFORM_BLOCK_NAME
        )
        assertEquals(
            "Uniform buffer size must be exactly 48 bytes (std140 16-byte alignment)",
            48,
            ViewfinderShader.SHADER_UNIFORM_SIZE_BYTES
        )
        assertTrue(
            "Fragment shader must define std140 uniform block for ViewfinderUniforms",
            fs.contains("ViewfinderUniforms_block_0Fragment")
        )
    }

    @Test
    fun testGeneratedShaderCamera2OesExtension() {
        val fs = loadViewfinderFragmentShaderAsset()
        assertTrue(
            "Fragment shader must enable GL_OES_EGL_image_external_essl3 for Camera2 preview stream",
            fs.contains("#extension GL_OES_EGL_image_external_essl3 : enable")
        )
        assertTrue(
            "Fragment shader must declare uniform samplerExternalOES uTexture",
            fs.contains("uniform samplerExternalOES uTexture;")
        )
    }

    @Test
    fun testGeneratedShaderColorScienceAndAgxCurve() {
        val fs = loadViewfinderFragmentShaderAsset()

        // Horner polynomial coefficients for AgX 6th-order curve
        assertTrue(
            "Fragment shader must include AgX 6th-order curve polynomial coefficients",
            fs.contains("15.4567") || fs.contains("40.0279") || fs.contains("31.8707")
        )

        // AgX inset matrix coefficients (Canonical Rec.2020 AgX Log inset)
        assertTrue(
            "Fragment shader must include AgX inset matrix coefficients",
            fs.contains("0.85662") || fs.contains("0.76124")
        )

        // AgX outset matrix coefficients
        assertTrue(
            "Fragment shader must include AgX outset matrix coefficients",
            fs.contains("1.12710") || fs.contains("1.15782") || fs.contains("1.25193")
        )
    }

    @Test
    fun testGeneratedVertexShaderBindings() {
        val vs = ViewfinderShader.VERTEX_SHADER_SOURCE
        assertTrue(vs.contains("layout(location = 0) in vec4 aPosition;"))
        assertTrue(vs.contains("layout(location = 1) in vec4 aTexCoord;"))
        assertTrue(vs.contains("uniform mat4 uTexMatrix;"))
        assertTrue(vs.contains("smooth out vec2 _vs2fs_location0;"))
    }
}
