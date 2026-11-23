package photo.firstproof.camera.core.darkroom

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import photo.firstproof.camera.core.capture.DefaultEditSettings
import uniffi.firstproof_engine.EmulsionArchetype
import uniffi.firstproof_engine.PrintMediaMode
import java.nio.ByteBuffer
import java.nio.ByteOrder

class DarkroomShaderTest {

    @Test
    fun testDarkroomShaderConstants() {
        assertEquals("ShaderUniforms_block_0Fragment", DarkroomShader.SHADER_UNIFORM_BLOCK_NAME)
        assertEquals(368, DarkroomShader.SHADER_UNIFORM_SIZE_BYTES)
        assertEquals("shaders/darkroom.frag.glsl", DarkroomShader.SHADER_ASSET_PATH)

        // Parity with WebGLRenderer.ts and Naga bindings
        assertEquals("_group_0_binding_1_fs", DarkroomShader.SAMPLER_TEXTURE)
        assertEquals("_group_0_binding_3_fs", DarkroomShader.SAMPLER_LUT3D)
        assertEquals("_group_0_binding_5_fs", DarkroomShader.SAMPLER_CURVE_MASTER)
        assertEquals("_group_0_binding_6_fs", DarkroomShader.SAMPLER_CURVE_RGB)
        assertEquals("_group_0_binding_8_fs", DarkroomShader.SAMPLER_GAIN_MAP)
        assertEquals("_group_0_binding_11_fs", DarkroomShader.SAMPLER_PROOF_LUT)
    }

    @Test
    fun testUniformPackerStd140AlignmentAndFieldOffsets() {
        val buffer = ByteBuffer.allocateDirect(DarkroomShader.SHADER_UNIFORM_SIZE_BYTES)
            .order(ByteOrder.LITTLE_ENDIAN)

        val edits = DefaultEditSettings.create(
            emulsionArchetype = EmulsionArchetype.ROCHESTER_PORTRAIT400,
            printMedia = PrintMediaMode.BARYTA_SILVER_GELATIN,
            emulsionExposure = 1.0f
        ).copy(
            exposure = 0.5f,
            contrast = 15.0f,
            lensCorrectionEnabled = false,
            tcaCorrectionEnabled = true,
            vignettingCorrectionEnabled = false
        )

        DarkroomUniformPacker.pack(
            buffer = buffer,
            edits = edits,
            texWidth = 4000,
            texHeight = 3000,
            isLinearRaw = true
        )

        assertEquals("Buffer position after flip must be 0", 0, buffer.position())
        assertEquals("Buffer limit must equal exact 368 bytes", 368, buffer.limit())

        // Verify key std140 offsets
        assertEquals(0.5f, buffer.getFloat(0), 0.0001f) // offset 0: exposure
        assertEquals(15.0f, buffer.getFloat(12), 0.0001f) // offset 12: contrast (field 3 * 4)
        assertEquals(0, buffer.getInt(56)) // offset 56: lensCorrectionEnabled (field 14 * 4) -> 0 (false)
        assertEquals(1, buffer.getInt(84)) // offset 84: isLinearRaw (field 21 * 4) -> 1 (true)
        assertEquals(EmulsionArchetype.ROCHESTER_PORTRAIT400.ordinal, buffer.getInt(192)) // offset 192: emulsionArchetype (field 48 * 4)
        assertEquals(1.0f, buffer.getFloat(200), 0.0001f) // offset 200: emulsionExposure (field 50 * 4)
        assertEquals(0, buffer.getInt(220)) // offset 220: isIntermediate (field 55 * 4) -> 0 (default: evaluate develop pipeline)
        assertEquals(PrintMediaMode.BARYTA_SILVER_GELATIN.ordinal, buffer.getInt(244)) // offset 244: printMedia (field 61 * 4)
        assertEquals(1, buffer.getInt(312)) // offset 312: tcaCorrectionEnabled (field 78 * 4) -> 1 (true)
        assertEquals(0, buffer.getInt(320)) // offset 320: vignettingCorrectionEnabled (field 80 * 4) -> 0 (false)
    }
}
