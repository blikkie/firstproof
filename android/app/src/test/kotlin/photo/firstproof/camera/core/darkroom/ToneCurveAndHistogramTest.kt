package photo.firstproof.camera.core.darkroom

import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.advanceTimeBy
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import photo.firstproof.camera.core.capture.DefaultEditSettings
import photo.firstproof.camera.ui.edit.computeZoneReadout
import uniffi.firstproof_core.clearActiveHistogramRawBuffer
import uniffi.firstproof_core.computeEvHistogramActive
import uniffi.firstproof_core.setActiveHistogramRawBuffer
import uniffi.firstproof_engine.CurvePointRecord
import uniffi.firstproof_engine.ToneCurvesRecord
import java.nio.ByteBuffer
import java.nio.ByteOrder

class ToneCurveAndHistogramTest {

    @Test
    fun testToneCurveLutPackingAndChannelActivity() {
        val defaultCurves = DefaultEditSettings.createDefaultToneCurves()
        assertFalse(ToneCurveLutPacker.hasAnyActiveCurve(defaultCurves))

        val identityLuts = ToneCurveLutPacker.packLuts(defaultCurves)
        assertEquals(256 * 4, identityLuts.masterRgba.size)
        assertEquals(256 * 4, identityLuts.rgbRgba.size)
        assertFalse(identityLuts.hasMasterCurve)
        assertFalse(identityLuts.hasRgbCurves)
        assertEquals(0, identityLuts.masterRgba[0].toInt() and 0xFF)
        assertEquals(255, identityLuts.masterRgba[255 * 4].toInt() and 0xFF)
        assertEquals(255, identityLuts.rgbRgba[255 * 4 + 3].toInt() and 0xFF)

        // Master S-curve + Red channel lift
        val modifiedCurves = ToneCurvesRecord(
            master = listOf(
                CurvePointRecord(0.0f, 0.0f),
                CurvePointRecord(0.25f, 0.18f),
                CurvePointRecord(0.75f, 0.85f),
                CurvePointRecord(1.0f, 1.0f)
            ),
            red = listOf(
                CurvePointRecord(0.0f, 0.08f),
                CurvePointRecord(1.0f, 1.0f)
            ),
            green = ToneCurveLutPacker.linearChannel(),
            blue = ToneCurveLutPacker.linearChannel()
        )
        assertTrue(ToneCurveLutPacker.hasAnyActiveCurve(modifiedCurves))

        val packed = ToneCurveLutPacker.packLuts(modifiedCurves)
        assertTrue(packed.hasMasterCurve)
        assertTrue(packed.hasRgbCurves)
        // Verify strict boundary anchoring on Master S-curve and monotonic rise
        assertEquals(0, packed.masterRgba[0].toInt() and 0xFF)
        assertEquals(255, packed.masterRgba[255 * 4].toInt() and 0xFF)
        var prev = 0
        for (i in 0 until 256) {
            val v = packed.masterRgba[i * 4].toInt() and 0xFF
            assertTrue("Master LUT must stay monotonic", v >= prev)
            prev = v
        }
        // Verify Red shadow lift at index 0 (~0.08 * 255 ≈ 20) while G/B remain 0
        val r0 = packed.rgbRgba[0].toInt() and 0xFF
        val g0 = packed.rgbRgba[1].toInt() and 0xFF
        val b0 = packed.rgbRgba[2].toInt() and 0xFF
        assertTrue("Red black lift should be ~20", r0 in 18..23)
        assertEquals(0, g0)
        assertEquals(0, b0)

        // Verify UBO flags pack at std140 fields 38, 39, 40, and 79
        val ubo = ByteBuffer.allocateDirect(DarkroomShader.SHADER_UNIFORM_SIZE_BYTES)
            .order(ByteOrder.LITTLE_ENDIAN)
        DarkroomUniformPacker.pack(
            buffer = ubo,
            edits = DefaultEditSettings.create().copy(curves = modifiedCurves),
            hasMasterCurve = packed.hasMasterCurve,
            hasRgbCurves = packed.hasRgbCurves,
            clippingOverlayActive = true
        )
        assertEquals(1, ubo.getInt(38 * 4)) // hasCurves
        assertEquals(1, ubo.getInt(39 * 4)) // hasMasterCurve
        assertEquals(1, ubo.getInt(40 * 4)) // hasRgbCurves
        assertEquals(1, ubo.getInt(79 * 4)) // clippingOverlayActive
    }

    @Test
    fun testToneCurvePointEditingConstraints() {
        val base = ToneCurveLutPacker.linearChannel()

        // Add interior point in X order
        val (added, idx) = ToneCurveLutPacker.addPoint(base, 0.5f, 0.65f)
        assertEquals(3, added.size)
        assertEquals(1, idx)
        assertEquals(0.5f, added[1].x, 0.0001f)

        // Reject adding point too close in X to neighbor
        val (rejected, rejectedIdx) = ToneCurveLutPacker.addPoint(added, 0.52f, 0.7f)
        assertEquals(3, rejected.size)
        assertNull(rejectedIdx)

        // Endpoint X stays pinned at 0.0 / 1.0 even if dragged sideways
        val movedEndpoint = ToneCurveLutPacker.movePoint(added, 0, 0.25f, 0.15f)
        assertEquals(0.0f, movedEndpoint[0].x, 0.0001f)
        assertEquals(0.15f, movedEndpoint[0].y, 0.0001f)

        // Deleting endpoint resets to (0, 0) instead of removing; deleting interior removes it
        val resetEndpoint = ToneCurveLutPacker.deleteOrResetPoint(movedEndpoint, 0)
        assertEquals(3, resetEndpoint.size)
        assertEquals(0.0f, resetEndpoint[0].y, 0.0001f)

        val removedInterior = ToneCurveLutPacker.deleteOrResetPoint(resetEndpoint, 1)
        assertEquals(2, removedInterior.size)
    }

    @Test
    fun testComputeEvHistogramActiveWithSyntheticBuffer() {
        try {
            // 2x2 Linear Rec.2020 buffer at 18% middle grey (f16 ~0.18 -> ~0x3233, or 0.125 -> 0x3000)
            val halfBytes = ByteBuffer.allocate(2 * 2 * 4 * 2).order(ByteOrder.LITTLE_ENDIAN)
            repeat(4) {
                halfBytes.putShort(0x3000.toShort()) // 0.125 linear
                halfBytes.putShort(0x3000.toShort())
                halfBytes.putShort(0x3000.toShort())
                halfBytes.putShort(0x3C00.toShort()) // alpha 1.0
            }
            setActiveHistogramRawBuffer(2u, 2u, halfBytes.array())

            val baseHist = computeEvHistogramActive(
                exposure = 0.0f, contrast = 0.0f, highlights = 0.0f,
                shadows = 0.0f, whites = 0.0f, blacks = 0.0f,
                cropLeft = 0.0f, cropTop = 0.0f, cropRight = 1.0f, cropBottom = 1.0f,
                lensCorrectionEnabled = false, tcaCorrectionEnabled = false,
                vignettingCorrectionEnabled = false, vignettingK1 = 0.0f, vignettingK2 = 0.0f, vignettingK3 = 0.0f
            )
            assertNotNull(baseHist)
            assertTrue(baseHist!!.binsLuminance.size > 1)
            assertTrue(baseHist.sensorClipPercent < 0.01f)

            // Pushing +5 EV drives 0.125 * 32 = 4.0 > 1.0 saturation -> sensor clip / AgX rolloff
            val clippedHist = computeEvHistogramActive(
                exposure = 5.0f, contrast = 0.0f, highlights = 0.0f,
                shadows = 0.0f, whites = 0.0f, blacks = 0.0f,
                cropLeft = 0.0f, cropTop = 0.0f, cropRight = 1.0f, cropBottom = 1.0f,
                lensCorrectionEnabled = false, tcaCorrectionEnabled = false,
                vignettingCorrectionEnabled = false, vignettingK1 = 0.0f, vignettingK2 = 0.0f, vignettingK3 = 0.0f
            )
            assertNotNull(clippedHist)
            assertTrue(
                "High +EV shift must increase AgX rolloff or sensor clip",
                clippedHist!!.displayRolloffPercent > 0.0f || clippedHist.sensorClipPercent > 0.0f
            )

            clearActiveHistogramRawBuffer()
            val cleared = computeEvHistogramActive(
                exposure = 0.0f, contrast = 0.0f, highlights = 0.0f,
                shadows = 0.0f, whites = 0.0f, blacks = 0.0f,
                cropLeft = 0.0f, cropTop = 0.0f, cropRight = 1.0f, cropBottom = 1.0f,
                lensCorrectionEnabled = false, tcaCorrectionEnabled = false,
                vignettingCorrectionEnabled = false, vignettingK1 = 0.0f, vignettingK2 = 0.0f, vignettingK3 = 0.0f
            )
            assertNull(cleared)
        } finally {
            clearActiveHistogramRawBuffer()
        }
    }

    @OptIn(kotlinx.coroutines.ExperimentalCoroutinesApi::class)
    @Test
    fun testHistogramDebounceCoalescingAndZoneReadout() = runTest {
        val dispatcher = StandardTestDispatcher(testScheduler)
        val scope = CoroutineScope(dispatcher)
        var computeCount = 0
        var lastAppliedExposure = 0f
        var job: Job? = null

        fun triggerDebounced(ev: Float) {
            job?.cancel()
            job = scope.launch {
                delay(28L)
                computeCount++
                lastAppliedExposure = ev
            }
        }

        triggerDebounced(0.25f)
        advanceTimeBy(15L)
        triggerDebounced(0.50f)
        advanceTimeBy(15L)
        triggerDebounced(1.00f)
        advanceTimeBy(30L)

        assertEquals(1, computeCount)
        assertEquals(1.00f, lastAppliedExposure, 0.0001f)

        // Verify Zone System EV mapping across -8..+4 EV
        assertEquals("Zone 0", computeZoneReadout(0.0f).zone)
        assertEquals("Zone V", computeZoneReadout(8.0f / 12.0f).zone)
        assertEquals("+0.0 EV", computeZoneReadout(8.0f / 12.0f).evLabel)
        assertEquals("Zone IX", computeZoneReadout(1.0f).zone)
    }
}
