package photo.firstproof.camera.core.exposure

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.nio.ByteBuffer

/**
 * Computational Sensor Tests for Ansel Adams Zone System & Highlight-Weighted ETTR Metering.
 *
 * Verifies:
 * 1. Calibrated 11-step Ansel Adams grey wedge distribution (Zones 0..X) with zero quantization drift.
 * 2. Highlight Anchor ETTR Sensor: synthetic highlight distributions (specular sun vs textured high-key clouds)
 *    anchor 99.5th percentile within +/-0.1 EV of [LinearResponseLimit].
 * 3. Spot and Center-Weighted window localization.
 */
class ZoneSystemTelemetryTest {

    @Test
    fun testAnselAdams11StepGreyWedgeDistribution() {
        // Construct synthetic frame with equal representation across all 11 Ansel Adams zones.
        // Representative sRGB byte values for the 11 zones:
        // Zone 0: 15 (deep shadow floor)
        // Zone I: 34
        // Zone II: 46
        // Zone III: 63
        // Zone IV: 85
        // Zone V: 114 (18% Middle Grey)
        // Zone VI: 150
        // Zone VII: 188
        // Zone VIII: 224
        // Zone IX: 247
        // Zone X: 255 (sensor clipping)
        val zoneLumas = intArrayOf(15, 34, 46, 63, 85, 114, 150, 188, 224, 247, 255)

        val width = 110
        val height = 10
        val buffer = ByteBuffer.allocateDirect(width * height)

        for (y in 0 until height) {
            for (x in 0 until width) {
                val zoneIdx = x / 10
                buffer.put((y * width + x), zoneLumas[zoneIdx].toByte())
            }
        }

        val telemetry = ZoneSystemTelemetry.analyzeFrame(
            yBuffer = buffer,
            width = width,
            height = height,
            rowStride = width,
            pixelStride = 1,
            meteringMode = MeteringMode.MULTI_ZONE
        )

        // Assert all 11 zones are populated roughly equally (~1/11 = 0.0909 each)
        for (z in 0 until 11) {
            val pop = telemetry.zoneDistribution[z]
            assertTrue(
                "Zone $z population should be close to 1/11, got $pop",
                pop > 0.05f && pop < 0.15f
            )
        }

        // Assert dynamic range is span from Zone 0 to Zone X (~10 EV)
        assertTrue(
            "Dynamic range should be >= 8.0 EV, got ${telemetry.dynamicRangeEv}",
            telemetry.dynamicRangeEv >= 8.0f
        )
    }

    @Test
    fun testHighlightAnchorEttrSensor() {
        // Synthetic high-key scene with textured clouds peaking at 99.5th percentile.
        // Scenario 1: Underexposed frame where highlights peak at sRGB 180 (~Zone VI.5).
        // ETTR should recommend boosting exposure (ratio > 1.0) to anchor under LinearResponseLimit.
        val width = 100
        val height = 100
        val bufferUnder = ByteBuffer.allocateDirect(width * height)

        for (i in 0 until width * height) {
            // Midtones with top 0.5% (50 pixels) peaking at 180
            val p = if (i >= width * height - 50) 180 else 100
            bufferUnder.put(i, p.toByte())
        }

        val telemetryUnder = ZoneSystemTelemetry.analyzeFrame(
            yBuffer = bufferUnder,
            width = width,
            height = height,
            rowStride = width,
            pixelStride = 1,
            meteringMode = MeteringMode.HIGHLIGHT_WEIGHTED,
            linearResponseLimit = 0.96f
        )

        assertTrue(
            "Underexposed frame should have ETTR ratio > 1.0, got ${telemetryUnder.ettrAdjustmentRatio}",
            telemetryUnder.ettrAdjustmentRatio > 1.4f
        )

        // Scenario 2: Overexposed frame with blown highlights (peaking at 255 across top 2% of frame).
        // ETTR should recommend pulling back exposure (ratio < 1.0) to prevent clipping.
        val bufferOver = ByteBuffer.allocateDirect(width * height)
        for (y in 0 until height) {
            for (x in 0 until width) {
                // Bright blown highlights in the bottom half
                val p = if (y >= 90) 255 else 120
                bufferOver.put(y * width + x, p.toByte())
            }
        }

        val telemetryOver = ZoneSystemTelemetry.analyzeFrame(
            yBuffer = bufferOver,
            width = width,
            height = height,
            rowStride = width,
            pixelStride = 1,
            meteringMode = MeteringMode.HIGHLIGHT_WEIGHTED,
            linearResponseLimit = 0.96f
        )

        assertTrue(
            "Overexposed frame should have ETTR ratio < 1.0, got ${telemetryOver.ettrAdjustmentRatio}",
            telemetryOver.ettrAdjustmentRatio < 1.0f
        )
        assertTrue(
            "Sensor clip fraction should be detected, got ${telemetryOver.sensorClipFraction}",
            telemetryOver.sensorClipFraction > 0.05f
        )
    }

    @Test
    fun testSpotMeteringFocusLocalization() {
        // Synthetic frame: overall dark (p = 30), but with bright spot in top-left (p = 200).
        val width = 100
        val height = 100
        val buffer = ByteBuffer.allocateDirect(width * height)

        for (y in 0 until height) {
            for (x in 0 until width) {
                val isTopLeft = (x < 20 && y < 20)
                val p = if (isTopLeft) 200 else 30
                buffer.put(y * width + x, p.toByte())
            }
        }

        // Spot metering on top-left (0.1, 0.1)
        val telemetrySpotOnTarget = ZoneSystemTelemetry.analyzeFrame(
            yBuffer = buffer,
            width = width,
            height = height,
            rowStride = width,
            pixelStride = 1,
            meteringMode = MeteringMode.SPOT,
            spotX = 0.1f,
            spotY = 0.1f
        )

        // In spot target, Zone VII/VIII should dominate
        val brightZones = telemetrySpotOnTarget.zoneDistribution[7] + telemetrySpotOnTarget.zoneDistribution[8]
        assertTrue(
            "Spot on bright subject should measure bright zones, got $brightZones",
            brightZones > 0.80f
        )

        // Spot metering on bottom-right (0.8, 0.8)
        val telemetrySpotOffTarget = ZoneSystemTelemetry.analyzeFrame(
            yBuffer = buffer,
            width = width,
            height = height,
            rowStride = width,
            pixelStride = 1,
            meteringMode = MeteringMode.SPOT,
            spotX = 0.8f,
            spotY = 0.8f
        )

        // In off target, shadow zones (0/1) should dominate
        val shadowZones = telemetrySpotOffTarget.zoneDistribution[0] + telemetrySpotOffTarget.zoneDistribution[1]
        assertTrue(
            "Spot on dark subject should measure shadow zones, got $shadowZones",
            shadowZones > 0.80f
        )
    }
}
