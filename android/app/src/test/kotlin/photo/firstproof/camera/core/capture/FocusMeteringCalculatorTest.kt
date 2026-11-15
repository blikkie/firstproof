package photo.firstproof.camera.core.capture

import android.graphics.Rect
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class FocusMeteringCalculatorTest {

    @Test
    fun testCenterViewfinderToSensorMapping90Deg() {
        val (sensorU, sensorV) = FocusMeteringCalculator.mapNormalizedViewfinderToSensor(
            u = 0.5f,
            v = 0.5f,
            sensorOrientation = 90,
            isFrontFacing = false
        )
        assertEquals(0.5f, sensorU, 0.001f)
        assertEquals(0.5f, sensorV, 0.001f)

        val (vfU, vfV) = FocusMeteringCalculator.mapNormalizedSensorToViewfinder(
            sensorU = sensorU,
            sensorV = sensorV,
            sensorOrientation = 90,
            isFrontFacing = false
        )
        assertEquals(0.5f, vfU, 0.001f)
        assertEquals(0.5f, vfV, 0.001f)
    }

    @Test
    fun testViewfinderCorners90Deg() {
        // Top-left (0, 0) in viewfinder
        val (tlU, tlV) = FocusMeteringCalculator.mapNormalizedViewfinderToSensor(0f, 0f, 90, false)
        assertEquals(1.0f, tlU, 0.001f)
        assertEquals(0.0f, tlV, 0.001f)

        // Bottom-right (1, 1) in viewfinder
        val (brU, brV) = FocusMeteringCalculator.mapNormalizedViewfinderToSensor(1f, 1f, 90, false)
        assertEquals(0.0f, brU, 0.001f)
        assertEquals(1.0f, brV, 0.001f)

        // Roundtrip checks
        val (rTlU, rTlV) = FocusMeteringCalculator.mapNormalizedSensorToViewfinder(tlU, tlV, 90, false)
        assertEquals(0.0f, rTlU, 0.001f)
        assertEquals(0.0f, rTlV, 0.001f)

        val (rBrU, rBrV) = FocusMeteringCalculator.mapNormalizedSensorToViewfinder(brU, brV, 90, false)
        assertEquals(1.0f, rBrU, 0.001f)
        assertEquals(1.0f, rBrV, 0.001f)
    }

    @Test
    fun testFrontCameraMirroring270Deg() {
        val (sensorU, sensorV) = FocusMeteringCalculator.mapNormalizedViewfinderToSensor(
            u = 0.25f,
            v = 0.75f,
            sensorOrientation = 270,
            isFrontFacing = true
        )

        val (vfU, vfV) = FocusMeteringCalculator.mapNormalizedSensorToViewfinder(
            sensorU = sensorU,
            sensorV = sensorV,
            sensorOrientation = 270,
            isFrontFacing = true
        )

        assertEquals(0.25f, vfU, 0.001f)
        assertEquals(0.75f, vfV, 0.001f)
    }

    @Test
    fun testCalculateMeteringRectangleWithinCropBounds() {
        val crop = Rect(100, 100, 3900, 2900)

        // Test center tap
        val centerBounds = FocusMeteringCalculator.calculateMeteringBounds(
            normalizedX = 0.5f,
            normalizedY = 0.5f,
            cropRegion = crop,
            sensorOrientation = 90,
            isFrontFacing = false,
            boxSizePercent = 0.10f
        )

        assertTrue(centerBounds.left >= crop.left)
        assertTrue(centerBounds.top >= crop.top)
        assertTrue(centerBounds.right <= crop.right)
        assertTrue(centerBounds.bottom <= crop.bottom)

        // Test extreme corner tap (should clamp within crop bounds)
        val cornerBounds = FocusMeteringCalculator.calculateMeteringBounds(
            normalizedX = 0.0f,
            normalizedY = 0.0f,
            cropRegion = crop,
            sensorOrientation = 90,
            isFrontFacing = false,
            boxSizePercent = 0.15f
        )

        assertTrue(cornerBounds.left >= crop.left)
        assertTrue(cornerBounds.top >= crop.top)
        assertTrue(cornerBounds.right <= crop.right)
        assertTrue(cornerBounds.bottom <= crop.bottom)
    }

    @Test
    fun testMapSensorRectToViewfinderFaceBounds() {
        val crop = Rect(0, 0, 4000, 3000)
        // Center face on sensor
        val faceSensor = Rect(1500, 1000, 2500, 2000)

        val vfBounds = FocusMeteringCalculator.mapSensorRectToViewfinder(
            sensorRect = faceSensor,
            cropRegion = crop,
            sensorOrientation = 90,
            isFrontFacing = false
        )

        assertTrue(vfBounds.left in 0.0f..1.0f)
        assertTrue(vfBounds.top in 0.0f..1.0f)
        assertTrue(vfBounds.right in vfBounds.left..1.0f)
        assertTrue(vfBounds.bottom in vfBounds.top..1.0f)
    }
}
