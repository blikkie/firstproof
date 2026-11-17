package photo.firstproof.camera.core.capture

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.firstproof_engine.EmulsionArchetype
import uniffi.firstproof_engine.PrintMediaMode

class PureRawConfigTest {

    @Test
    fun testHandheldShutterFloorIs125thOfASecond() {
        // Handheld shutter floor invariant: 1/125s (8,000,000 ns)
        val expectedNanos = 1_000_000_000L / 125L
        assertEquals(expectedNanos, PureRawConfig.HANDHELD_SHUTTER_FLOOR_NANOS)
        assertEquals(8_000_000L, PureRawConfig.HANDHELD_SHUTTER_FLOOR_NANOS)
    }

    @Test
    fun testDefaultEditSettingsMatchesNonDestructiveColorPipeline() {
        val edits = DefaultEditSettings.create(
            emulsionArchetype = EmulsionArchetype.ROCHESTER_PORTRAIT400,
            printMedia = PrintMediaMode.BARYTA_SILVER_GELATIN,
            emulsionExposure = 0.5f
        )

        // Verifies zero synthetic tone curve adjustments on baseline
        assertEquals(0.0f, edits.exposure, 0.0001f)
        assertEquals(0.0f, edits.contrast, 0.0001f)
        assertEquals(0.0f, edits.highlights, 0.0001f)
        assertEquals(0.0f, edits.shadows, 0.0001f)
        assertEquals(5500.0f, edits.temperature, 0.0001f)
        assertEquals(0.0f, edits.tint, 0.0001f)

        // Verifies selected photochemical emulsion and print substrate
        assertEquals(EmulsionArchetype.ROCHESTER_PORTRAIT400, edits.emulsionArchetype)
        assertEquals(PrintMediaMode.BARYTA_SILVER_GELATIN, edits.printMedia)
        assertEquals(0.5f, edits.emulsionExposure, 0.0001f)

        // Verifies rectilinear lens projection (lens correction off preserves straight lines)
        assertFalse(edits.lensCorrectionEnabled)
        assertFalse(edits.vignettingCorrectionEnabled)
        assertEquals(0.0f, edits.sharpeningAmount, 0.0001f)
        assertEquals(0.0f, edits.noiseReduction, 0.0001f)

        // Verifies tone curve is linear identity (2 control points: (0,0) and (1,1))
        assertEquals(2, edits.curves.master.size)
        assertEquals(0.0f, edits.curves.master[0].x, 0.0001f)
        assertEquals(0.0f, edits.curves.master[0].y, 0.0001f)
        assertEquals(1.0f, edits.curves.master[1].x, 0.0001f)
        assertEquals(1.0f, edits.curves.master[1].y, 0.0001f)
    }
}
