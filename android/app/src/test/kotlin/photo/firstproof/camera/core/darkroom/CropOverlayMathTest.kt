package photo.firstproof.camera.core.darkroom

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.firstproof_engine.CropAspectRatioPreset

/**
 * JVM unit tests verifying [CropOverlayMath]:
 * - Sensor UV <-> Display Space round-trips across all rotations (0/90/180/270) and H/V flips
 * - Pixel portrait DNG crop projection (top display handle -> sensor left UV)
 * - Portrait aspect ratio inversion (`3:2 -> 2:3`, `4:3 -> 3:4`, `16:9 -> 9:16`) via UniFFI `calculateTargetCropRatio`
 * - Aspect-locked corner/edge resizing clamping, freeform bounds, inside pan, and outside straighten wraparound
 */
class CropOverlayMathTest {

    @Test
    fun testSensorDisplayRoundTripAllRotationsAndFlips() {
        val originalSensor = NormalizedCropRect(0.10f, 0.20f, 0.70f, 0.85f)
        val rotations = listOf(0, 90, 180, 270)
        val bools = listOf(false, true)

        for (rot in rotations) {
            for (flipH in bools) {
                for (flipV in bools) {
                    val display = CropOverlayMath.sensorToDisplay(originalSensor, rot, flipH, flipV)
                    assertTrue("Display width positive for rot=$rot h=$flipH v=$flipV", display.width > 0.01f)
                    assertTrue("Display height positive for rot=$rot h=$flipH v=$flipV", display.height > 0.01f)

                    val roundTrip = CropOverlayMath.displayToSensor(display, rot, flipH, flipV)
                    assertEquals("left rot=$rot h=$flipH v=$flipV", originalSensor.left, roundTrip.left, 0.0001f)
                    assertEquals("top rot=$rot h=$flipH v=$flipV", originalSensor.top, roundTrip.top, 0.0001f)
                    assertEquals("right rot=$rot h=$flipH v=$flipV", originalSensor.right, roundTrip.right, 0.0001f)
                    assertEquals("bottom rot=$rot h=$flipH v=$flipV", originalSensor.bottom, roundTrip.bottom, 0.0001f)
                }
            }
        }
    }

    @Test
    fun testPortraitRotation90TopDisplayCropMapsToSensorLeft() {
        // Landscape sensor (4080x3072) displayed upright at rotation = 90 (portrait).
        // Cropping off the top 20% of the portrait screen corresponds to [0.2, 1.0] along sensor X (left -> right).
        val displayTopTrimmed = NormalizedCropRect(left = 0.0f, top = 0.2f, right = 1.0f, bottom = 1.0f)
        val sensor = CropOverlayMath.displayToSensor(
            displayTopTrimmed,
            rotationDegrees = 90,
            flipHorizontal = false,
            flipVertical = false
        )
        assertEquals(0.2f, sensor.left, 0.0001f)
        assertEquals(0.0f, sensor.top, 0.0001f)
        assertEquals(1.0f, sensor.right, 0.0001f)
        assertEquals(1.0f, sensor.bottom, 0.0001f)

        val backToDisplay = CropOverlayMath.sensorToDisplay(
            sensor,
            rotationDegrees = 90,
            flipHorizontal = false,
            flipVertical = false
        )
        assertEquals(0.0f, backToDisplay.left, 0.0001f)
        assertEquals(0.2f, backToDisplay.top, 0.0001f)
        assertEquals(1.0f, backToDisplay.right, 0.0001f)
        assertEquals(1.0f, backToDisplay.bottom, 0.0001f)
    }

    @Test
    fun testPortraitAspectInversionViaUniFFI() {
        val full = NormalizedCropRect.FULL

        // Landscape 3:2 frame (displayAspect = 1.5)
        assertEquals(1.5f, CropOverlayMath.resolveTargetDisplayRatio(CropAspectRatioPreset.THREE_TWO, full, 1.5f)!!, 0.0005f)
        assertEquals(4f / 3f, CropOverlayMath.resolveTargetDisplayRatio(CropAspectRatioPreset.FOUR_THREE, full, 1.5f)!!, 0.0005f)
        assertEquals(16f / 9f, CropOverlayMath.resolveTargetDisplayRatio(CropAspectRatioPreset.SIXTEEN_NINE, full, 1.5f)!!, 0.0005f)
        assertEquals(1.0f, CropOverlayMath.resolveTargetDisplayRatio(CropAspectRatioPreset.SQUARE, full, 1.5f)!!, 0.0005f)
        assertNull(CropOverlayMath.resolveTargetDisplayRatio(CropAspectRatioPreset.FREEFORM, full, 1.5f))

        // Portrait frame (displayAspect = 0.75, e.g. 3072x4080 after 90-deg EXIF rotation)
        assertFalse(CropOverlayMath.isCropPortrait(full, 1.5f))
        assertTrue(CropOverlayMath.isCropPortrait(full, 0.75f))

        assertEquals(2f / 3f, CropOverlayMath.resolveTargetDisplayRatio(CropAspectRatioPreset.THREE_TWO, full, 0.75f)!!, 0.0005f)
        assertEquals(3f / 4f, CropOverlayMath.resolveTargetDisplayRatio(CropAspectRatioPreset.FOUR_THREE, full, 0.75f)!!, 0.0005f)
        assertEquals(9f / 16f, CropOverlayMath.resolveTargetDisplayRatio(CropAspectRatioPreset.SIXTEEN_NINE, full, 0.75f)!!, 0.0005f)
        assertEquals(1.0f, CropOverlayMath.resolveTargetDisplayRatio(CropAspectRatioPreset.SQUARE, full, 0.75f)!!, 0.0005f)

        // Preset display labels invert automatically when portrait
        assertEquals("3:2", CropOverlayMath.presetDisplayLabel(CropAspectRatioPreset.THREE_TWO, isPortrait = false))
        assertEquals("2:3", CropOverlayMath.presetDisplayLabel(CropAspectRatioPreset.THREE_TWO, isPortrait = true))
        assertEquals("4:3", CropOverlayMath.presetDisplayLabel(CropAspectRatioPreset.FOUR_THREE, isPortrait = false))
        assertEquals("3:4", CropOverlayMath.presetDisplayLabel(CropAspectRatioPreset.FOUR_THREE, isPortrait = true))
        assertEquals("16:9", CropOverlayMath.presetDisplayLabel(CropAspectRatioPreset.SIXTEEN_NINE, isPortrait = false))
        assertEquals("9:16", CropOverlayMath.presetDisplayLabel(CropAspectRatioPreset.SIXTEEN_NINE, isPortrait = true))
    }

    @Test
    fun testDisplaySpaceAspectClampingCornerAndEdgeDrags() {
        val displayAspect = 0.75f // Portrait 3:4 display
        val targetRatio = 2f / 3f  // Locked 2:3 portrait crop
        val startCrop = CropOverlayMath.fitDisplayCropToAspect(
            NormalizedCropRect.FULL,
            targetDisplayAspect = targetRatio,
            displayAspect = displayAspect
        )

        // Shrink from bottom-right corner and verify exact 2:3 ratio is maintained
        val resizedCorner = CropOverlayMath.applyDrag(
            handle = CropDragHandle.BOTTOM_RIGHT,
            start = startCrop,
            deltaU = -0.25f,
            deltaV = -0.25f,
            displayAspect = displayAspect,
            targetDisplayRatio = targetRatio
        )
        assertEquals(startCrop.left, resizedCorner.left, 0.0001f)
        assertEquals(startCrop.top, resizedCorner.top, 0.0001f)
        val actualCornerRatio = (resizedCorner.width * displayAspect) / resizedCorner.height
        assertEquals(targetRatio, actualCornerRatio, 0.001f)
        assertTrue(resizedCorner.width >= CropOverlayMath.MIN_CROP_SIZE)

        // Over-drag top-left corner past right/bottom: must clamp safely and never invert or collapse to zero
        val overdragCorner = CropOverlayMath.applyDrag(
            handle = CropDragHandle.TOP_LEFT,
            start = NormalizedCropRect(0.2f, 0.2f, 0.7f, 0.7f * (displayAspect / targetRatio) * 0.5f + 0.2f).let {
                CropOverlayMath.fitDisplayCropToAspect(it, targetRatio, displayAspect)
            },
            deltaU = 2.0f,
            deltaV = 2.0f,
            displayAspect = displayAspect,
            targetDisplayRatio = targetRatio
        )
        assertTrue(overdragCorner.width >= CropOverlayMath.MIN_CROP_SIZE * 0.99f)
        assertTrue(overdragCorner.height >= CropOverlayMath.MIN_CROP_SIZE * 0.99f)
        assertTrue(overdragCorner.left >= 0f && overdragCorner.right <= 1f)
        assertTrue(overdragCorner.top >= 0f && overdragCorner.bottom <= 1f)

        // Edge drag (RIGHT) maintains aspect ratio centered on Y
        val centeredStart = NormalizedCropRect(0.25f, 0.25f, 0.75f, 0.75f).let {
            CropOverlayMath.fitDisplayCropToAspect(it, targetRatio, displayAspect)
        }
        val resizedEdge = CropOverlayMath.applyDrag(
            handle = CropDragHandle.RIGHT,
            start = centeredStart,
            deltaU = -0.15f,
            deltaV = 0.0f,
            displayAspect = displayAspect,
            targetDisplayRatio = targetRatio
        )
        assertEquals(centeredStart.left, resizedEdge.left, 0.0001f)
        assertEquals(centeredStart.centerY, resizedEdge.centerY, 0.0005f)
        val actualEdgeRatio = (resizedEdge.width * displayAspect) / resizedEdge.height
        assertEquals(targetRatio, actualEdgeRatio, 0.001f)
    }

    @Test
    fun testFreeformDragAndInsideTranslationClamping() {
        val start = NormalizedCropRect(0.2f, 0.2f, 0.7f, 0.8f)

        // Freeform TOP pushed past bottom -> clamped at bottom - MIN_CROP_SIZE
        val pushedTop = CropOverlayMath.applyDrag(
            handle = CropDragHandle.TOP,
            start = start,
            deltaU = 0.0f,
            deltaV = 0.9f,
            displayAspect = 1.5f,
            targetDisplayRatio = null
        )
        assertEquals(start.bottom - CropOverlayMath.MIN_CROP_SIZE, pushedTop.top, 0.0001f)
        assertEquals(start.bottom, pushedTop.bottom, 0.0001f)

        // Inside pan beyond bounds -> keeps exact box dimensions clamped inside [0, 1]
        val panned = CropOverlayMath.applyDrag(
            handle = CropDragHandle.INSIDE,
            start = start,
            deltaU = 0.8f,
            deltaV = -0.5f,
            displayAspect = 1.5f,
            targetDisplayRatio = null
        )
        assertEquals(0.5f, panned.left, 0.0001f)
        assertEquals(1.0f, panned.right, 0.0001f)
        assertEquals(0.0f, panned.top, 0.0001f)
        assertEquals(0.6f, panned.bottom, 0.0001f)
    }

    @Test
    fun testFlipOrientationAndFitToAspectInvertsCropBoxAspect() {
        val portraitAspect = 0.75f
        val landscape32 = CropOverlayMath.fitDisplayCropToAspect(
            NormalizedCropRect.FULL,
            targetDisplayAspect = 3f / 2f,
            displayAspect = portraitAspect
        )
        val landscapeRatio = (landscape32.width * portraitAspect) / landscape32.height
        assertEquals(1.5f, landscapeRatio, 0.001f)

        val flippedPortrait = CropOverlayMath.flipDisplayCropOrientation(landscape32, portraitAspect)
        val flippedRatio = (flippedPortrait.width * portraitAspect) / flippedPortrait.height
        assertEquals(2f / 3f, flippedRatio, 0.001f)
        assertTrue(flippedPortrait.left >= 0f && flippedPortrait.right <= 1f)
        assertTrue(flippedPortrait.top >= 0f && flippedPortrait.bottom <= 1f)
    }

    @Test
    fun testResolveHitHandlePriorityAndStraightenWraparound() {
        val cropPx = PixelRect(left = 100f, top = 200f, right = 500f, bottom = 600f)

        // Corner beats overlapping edge
        assertEquals(
            CropDragHandle.TOP_LEFT,
            CropOverlayMath.resolveHitHandle(px = 105f, py = 203f, cropPx = cropPx, cornerRadiusPx = 32f, edgeRadiusPx = 22f)
        )
        // Edge midpoint
        assertEquals(
            CropDragHandle.BOTTOM,
            CropOverlayMath.resolveHitHandle(px = 300f, py = 610f, cropPx = cropPx, cornerRadiusPx = 32f, edgeRadiusPx = 22f)
        )
        // Inside crop box
        assertEquals(
            CropDragHandle.INSIDE,
            CropOverlayMath.resolveHitHandle(px = 300f, py = 400f, cropPx = cropPx, cornerRadiusPx = 32f, edgeRadiusPx = 22f)
        )
        // Outside crop box (outside corner margin) -> rotate
        assertEquals(
            CropDragHandle.ROTATE,
            CropOverlayMath.resolveHitHandle(px = 40f, py = 120f, cropPx = cropPx, cornerRadiusPx = 32f, edgeRadiusPx = 22f)
        )

        // Straighten angle wraparound across +/-180 branch cut (-175 deg to +175 deg = -10 deg delta)
        val angleWrap = CropOverlayMath.computeStraightenDegrees(
            startX = 0f,
            startY = -10f, // angle ~ -pi/2 or test (-100, -5) vs (-100, +5) around origin
            currentX = 5f,
            currentY = -10f,
            centerX = 0f,
            centerY = 0f,
            startStraightenDegrees = 0f,
            handedness = 1.0f
        )
        assertTrue(angleWrap > 0f && angleWrap < 30f)

        val acrossBranchCut = CropOverlayMath.computeStraightenDegrees(
            startX = -100f,
            startY = -5f,
            currentX = -100f,
            currentY = 5f,
            centerX = 0f,
            centerY = 0f,
            startStraightenDegrees = 0f,
            handedness = 1.0f
        )
        // Moving down on the left side is CCW -> small negative delta (~ -5.7 deg), NOT +354 deg!
        assertTrue("Expected small negative angle across pi branch cut, got $acrossBranchCut", acrossBranchCut in -10f..-1f)

        // Clamping to +/-45 degrees
        assertEquals(
            45.0f,
            CropOverlayMath.computeStraightenDegrees(100f, 0f, 0f, 100f, 0f, 0f, 20f, 1.0f),
            0.0001f
        )

        // Crop-mode computeImageRect applies CROP_MODE_FIT_MARGIN_SCALE cleanly
        val imageRect = CropOverlayMath.computeImageRect(
            viewWidth = 1080f,
            viewHeight = 828f,
            texWidth = 4080,
            texHeight = 3072,
            rotationDegrees = 0
        )
        assertEquals(1080f * DarkroomGeometry.CROP_MODE_FIT_MARGIN_SCALE, imageRect.width, 0.01f)
        assertEquals(1080f * (1f - DarkroomGeometry.CROP_MODE_FIT_MARGIN_SCALE) * 0.5f, imageRect.left, 0.01f)
    }
}
