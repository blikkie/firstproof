package photo.firstproof.camera.core.darkroom

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import photo.firstproof.camera.core.capture.DefaultEditSettings
import uniffi.firstproof_engine.EmulsionArchetype
import uniffi.firstproof_engine.PrintMediaMode
import java.nio.ByteBuffer
import java.nio.ByteOrder

/**
 * Unit tests verifying std140 uniform buffer packing, as-shot white balance calibration,
 * and quad UV / fit scale viewport geometry math matching Swift and Web darkroom pipelines.
 */
class DarkroomGlUniformPackerTest {

    @Test
    fun testStd140BufferPackingAndFieldOffsets() {
        val buffer = ByteBuffer.allocateDirect(DarkroomShader.SHADER_UNIFORM_SIZE_BYTES)
            .order(ByteOrder.LITTLE_ENDIAN)

        val edits = DefaultEditSettings.create(
            emulsionArchetype = EmulsionArchetype.ROCHESTER_PORTRAIT400,
            printMedia = PrintMediaMode.BARYTA_SILVER_GELATIN,
            emulsionExposure = 0.75f
        ).copy(
            exposure = 0.8f,
            temperature = 6200.0f,
            tint = 4.0f,
            contrast = 20.0f,
            highlights = -15.0f,
            shadows = 10.0f,
            whites = 5.0f,
            blacks = -8.0f,
            vibrance = 12.0f,
            saturation = -5.0f,
            rotation = 90,
            lensCorrectionEnabled = true,
            tcaCorrectionEnabled = true,
            vignettingCorrectionEnabled = false
        )

        DarkroomUniformPacker.pack(
            buffer = buffer,
            edits = edits,
            texWidth = 4000,
            texHeight = 3000,
            isLinearRaw = true,
            asShotTemperature = 5600.0f,
            asShotTint = 2.5f
        )

        assertEquals("Buffer position after flip must be 0", 0, buffer.position())
        assertEquals("Buffer limit must equal exact 368 bytes", 368, buffer.limit())

        // Verify key std140 offsets
        assertEquals(0.8f, buffer.getFloat(0), 0.0001f) // offset 0: exposure
        assertEquals(6200.0f, buffer.getFloat(4), 0.0001f) // offset 4: temperature
        assertEquals(4.0f, buffer.getFloat(8), 0.0001f) // offset 8: tint
        assertEquals(20.0f, buffer.getFloat(12), 0.0001f) // offset 12: contrast
        assertEquals(1, buffer.getInt(56)) // offset 56: lensCorrectionEnabled (field 14 * 4) -> 1
        assertEquals(1, buffer.getInt(84)) // offset 84: isLinearRaw (field 21 * 4) -> 1 (true)
        assertEquals(EmulsionArchetype.ROCHESTER_PORTRAIT400.ordinal, buffer.getInt(192)) // offset 192: emulsionArchetype
        assertEquals(0.75f, buffer.getFloat(200), 0.0001f) // offset 200: emulsionExposure
        assertEquals(0, buffer.getInt(220)) // offset 220: isIntermediate -> 0 (always evaluate pipeline)
        assertEquals(PrintMediaMode.BARYTA_SILVER_GELATIN.ordinal, buffer.getInt(244)) // offset 244: printMedia
        assertEquals(90, buffer.getInt(268)) // offset 268: rotation (field 67 * 4)
        assertEquals(5600.0f, buffer.getFloat(272), 0.0001f) // offset 272: asShotTemperature (field 68 * 4)
        assertEquals(2.5f, buffer.getFloat(276), 0.0001f) // offset 276: asShotTint (field 69 * 4)
        assertEquals(1, buffer.getInt(312)) // offset 312: tcaCorrectionEnabled (field 78 * 4)
        assertEquals(0, buffer.getInt(320)) // offset 320: vignettingCorrectionEnabled (field 80 * 4)
    }

    @Test
    fun testCalculateQuadUVsRotations() {
        // 0 deg rotation (identity)
        val uvs0 = DarkroomGeometry.calculateQuadUVs(0)
        assertEquals(0.0f, uvs0.tlX, 0.0001f)
        assertEquals(0.0f, uvs0.tlY, 0.0001f)
        assertEquals(1.0f, uvs0.trX, 0.0001f)
        assertEquals(0.0f, uvs0.trY, 0.0001f)
        assertEquals(0.0f, uvs0.blX, 0.0001f)
        assertEquals(1.0f, uvs0.blY, 0.0001f)
        assertEquals(1.0f, uvs0.brX, 0.0001f)
        assertEquals(1.0f, uvs0.brY, 0.0001f)

        // 90 deg rotation (clockwise)
        val uvs90 = DarkroomGeometry.calculateQuadUVs(90)
        assertEquals(0.0f, uvs90.tlX, 0.0001f)
        assertEquals(1.0f, uvs90.tlY, 0.0001f)
        assertEquals(0.0f, uvs90.trX, 0.0001f)
        assertEquals(0.0f, uvs90.trY, 0.0001f)
        assertEquals(1.0f, uvs90.blX, 0.0001f)
        assertEquals(1.0f, uvs90.blY, 0.0001f)
        assertEquals(1.0f, uvs90.brX, 0.0001f)
        assertEquals(0.0f, uvs90.brY, 0.0001f)

        // 180 deg rotation
        val uvs180 = DarkroomGeometry.calculateQuadUVs(180)
        assertEquals(1.0f, uvs180.tlX, 0.0001f)
        assertEquals(1.0f, uvs180.tlY, 0.0001f)
        assertEquals(0.0f, uvs180.trX, 0.0001f)
        assertEquals(1.0f, uvs180.trY, 0.0001f)
        assertEquals(1.0f, uvs180.blX, 0.0001f)
        assertEquals(0.0f, uvs180.blY, 0.0001f)
        assertEquals(0.0f, uvs180.brX, 0.0001f)
        assertEquals(0.0f, uvs180.brY, 0.0001f)

        // 270 deg rotation
        val uvs270 = DarkroomGeometry.calculateQuadUVs(270)
        assertEquals(1.0f, uvs270.tlX, 0.0001f)
        assertEquals(0.0f, uvs270.tlY, 0.0001f)
        assertEquals(1.0f, uvs270.trX, 0.0001f)
        assertEquals(1.0f, uvs270.trY, 0.0001f)
        assertEquals(0.0f, uvs270.blX, 0.0001f)
        assertEquals(0.0f, uvs270.blY, 0.0001f)
        assertEquals(0.0f, uvs270.brX, 0.0001f)
        assertEquals(1.0f, uvs270.brY, 0.0001f)
    }

    @Test
    fun testCalculateQuadUVsFlips() {
        // Horizontal flip at 0 deg: swap left and right
        val uvsH = DarkroomGeometry.calculateQuadUVs(0, flipHorizontal = true, flipVertical = false)
        assertEquals(1.0f, uvsH.tlX, 0.0001f)
        assertEquals(0.0f, uvsH.tlY, 0.0001f)
        assertEquals(0.0f, uvsH.trX, 0.0001f)
        assertEquals(0.0f, uvsH.trY, 0.0001f)
        assertEquals(1.0f, uvsH.blX, 0.0001f)
        assertEquals(1.0f, uvsH.blY, 0.0001f)
        assertEquals(0.0f, uvsH.brX, 0.0001f)
        assertEquals(1.0f, uvsH.brY, 0.0001f)

        // Vertical flip at 0 deg: swap top and bottom
        val uvsV = DarkroomGeometry.calculateQuadUVs(0, flipHorizontal = false, flipVertical = true)
        assertEquals(0.0f, uvsV.tlX, 0.0001f)
        assertEquals(1.0f, uvsV.tlY, 0.0001f)
        assertEquals(1.0f, uvsV.trX, 0.0001f)
        assertEquals(1.0f, uvsV.trY, 0.0001f)
        assertEquals(0.0f, uvsV.blX, 0.0001f)
        assertEquals(0.0f, uvsV.blY, 0.0001f)
        assertEquals(1.0f, uvsV.brX, 0.0001f)
        assertEquals(0.0f, uvsV.brY, 0.0001f)
    }

    @Test
    fun testComputeFitScaleParity() {
        // Landscape photo (4000x3000, aspect 1.333) in portrait phone viewport (1080x2400, aspect 0.45)
        // Image is wider than viewport -> fitScaleX = 1.0, fitScaleY < 1.0
        val (scaleX1, scaleY1) = DarkroomGeometry.computeFitScale(
            viewWidth = 1080,
            viewHeight = 2400,
            texWidth = 4000,
            texHeight = 3000,
            rotation = 0
        )
        assertEquals(1.0f, scaleX1, 0.0001f)
        val expectedScaleY1 = (1080f / (4000f / 3000f)) / 2400f // 810 / 2400 = 0.3375
        assertEquals(expectedScaleY1, scaleY1, 0.0001f)

        // When rotated 90 deg: display aspect becomes 3000/4000 = 0.75
        // Viewport aspect is 1080/2400 = 0.45.
        // Image aspect (0.75) is still wider than viewport (0.45), so fitScaleX = 1.0
        val (scaleXRot, scaleYRot) = DarkroomGeometry.computeFitScale(
            viewWidth = 1080,
            viewHeight = 2400,
            texWidth = 4000,
            texHeight = 3000,
            rotation = 90
        )
        assertEquals(1.0f, scaleXRot, 0.0001f)
        val expectedScaleYRot = (1080f / (3000f / 4000f)) / 2400f // 1440 / 2400 = 0.6
        assertEquals(expectedScaleYRot, scaleYRot, 0.0001f)

        // In a wide landscape monitor (2560x1440, aspect 1.777) with landscape photo (4000x3000, aspect 1.333)
        // Viewport is wider than image (1.777 > 1.333) -> fitScaleY = 1.0, fitScaleX < 1.0
        val (scaleXWide, scaleYWide) = DarkroomGeometry.computeFitScale(
            viewWidth = 2560,
            viewHeight = 1440,
            texWidth = 4000,
            texHeight = 3000,
            rotation = 0
        )
        assertEquals(1.0f, scaleYWide, 0.0001f)
        val expectedScaleXWide = (1440f * (4000f / 3000f)) / 2560f // 1920 / 2560 = 0.75
        assertEquals(expectedScaleXWide, scaleXWide, 0.0001f)
    }

    @Test
    fun testCropModeUniformPackingAndFitScale() {
        val buffer = ByteBuffer.allocateDirect(DarkroomShader.SHADER_UNIFORM_SIZE_BYTES)
            .order(ByteOrder.LITTLE_ENDIAN)

        val edits = DefaultEditSettings.create().copy(
            cropLeft = 0.2f,
            cropTop = 0.1f,
            cropRight = 0.7f,
            cropBottom = 0.9f,
            cropAngle = 5.0f,
            cropConstrain = false,
            rotation = 90
        )

        DarkroomUniformPacker.pack(
            buffer = buffer,
            edits = edits,
            texWidth = 4080,
            texHeight = 3072,
            cropModeActive = true
        )

        assertEquals((5.0 * Math.PI / 180.0).toFloat(), buffer.getFloat(48), 0.0001f)   // field 12: straightenAngle
        assertEquals(0.2f, buffer.getFloat(120), 0.0001f)                               // field 30: cropLeft
        assertEquals(0.1f, buffer.getFloat(124), 0.0001f)                               // field 31: cropTop
        assertEquals(0.7f, buffer.getFloat(128), 0.0001f)                               // field 32: cropRight
        assertEquals(0.9f, buffer.getFloat(132), 0.0001f)                               // field 33: cropBottom
        assertEquals(0, buffer.getInt(144))                                             // field 36: cropConstrain
        assertEquals(1, buffer.getInt(148))                                             // field 37: cropModeActive

        // When cropModeActive = true, fit scale reflects full uncropped rotated frame (3072x4080 -> 0.7529 aspect)
        val (cropModeScaleX, cropModeScaleY) = DarkroomGeometry.computeFitScale(
            viewWidth = 1080,
            viewHeight = 1200,
            texWidth = 4080,
            texHeight = 3072,
            rotation = 90,
            cropLeft = 0.2f,
            cropTop = 0.1f,
            cropRight = 0.7f,
            cropBottom = 0.9f,
            cropModeActive = true
        )
        assertEquals(DarkroomGeometry.CROP_MODE_FIT_MARGIN_SCALE, cropModeScaleY, 0.0001f)
        assertTrue("Full uncropped rotated image fits vertically within crop margin", cropModeScaleX < DarkroomGeometry.CROP_MODE_FIT_MARGIN_SCALE)

        // When cropModeActive = false, fit scale adapts to the cropped box (effectiveW = 2040, effectiveH = 2457.6 -> rot90 display 2457.6x2040 landscape)
        val (finalScaleX, finalScaleY) = DarkroomGeometry.computeFitScale(
            viewWidth = 1080,
            viewHeight = 1200,
            texWidth = 4080,
            texHeight = 3072,
            rotation = 90,
            cropLeft = 0.2f,
            cropTop = 0.1f,
            cropRight = 0.7f,
            cropBottom = 0.9f,
            cropModeActive = false
        )
        assertEquals(1.0f, finalScaleX, 0.0001f)
        assertTrue("Cropped landscape frame fits horizontally in 1080x1200", finalScaleY < 1.0f)
    }
}
