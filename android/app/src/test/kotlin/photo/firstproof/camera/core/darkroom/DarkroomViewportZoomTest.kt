package photo.firstproof.camera.core.darkroom

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class DarkroomViewportZoomTest {

    @Test
    fun testComputeZoomScale100AndMaxZoomForLandscape12Mp() {
        // 4080x3072 landscape photo inside 1080x828 viewport: fitScaleX == 1.0 -> 100% at 4080/1080 = 3.7778x
        val z100 = DarkroomViewportZoom.computeZoomScale100(
            viewWidth = 1080,
            viewHeight = 828,
            fullImageWidth = 4080,
            fullImageHeight = 3072
        )
        assertEquals(4080f / 1080f, z100, 0.01f)

        // 800% pixel inspection on 12 MP exceeds 6x and reaches ~30.22x
        val maxZoom = DarkroomViewportZoom.computeMaxZoomScale(z100)
        assertEquals(z100 * 8.0f, maxZoom, 0.05f)
        assertTrue(maxZoom > 25.0f)
    }

    @Test
    fun testComputeZoomScale100AndCapForPortraitAndLargeSensors() {
        // 3072x4080 portrait photo inside 1080x828 viewport -> fitScaleY = 1.0, fitScaleX < 1.0
        val portraitZ100 = DarkroomViewportZoom.computeZoomScale100(
            viewWidth = 1080,
            viewHeight = 828,
            fullImageWidth = 3072,
            fullImageHeight = 4080
        )
        assertEquals(4080f / 828f, portraitZ100, 0.01f)
        assertEquals(portraitZ100 * 8.0f, DarkroomViewportZoom.computeMaxZoomScale(portraitZ100), 0.05f)

        // Small image falls back to 16.0f minimum deep zoom ceiling
        assertEquals(16.0f, DarkroomViewportZoom.computeMaxZoomScale(1.2f), 0.001f)

        // Very high-res sensor caps cleanly at MAX_ZOOM_CAP (40.0f)
        assertEquals(40.0f, DarkroomViewportZoom.computeMaxZoomScale(7.5f), 0.001f)
    }

    @Test
    fun testPinchTransformReachesDeepZoomAnchorsCentroidAndClampsPan() {
        val fit = DarkroomGeometry.computeFitScale(1080, 828, 4080, 3072)
        val z100 = DarkroomViewportZoom.computeZoomScale100(1080, 828, 4080, 3072)
        val maxZoom = DarkroomViewportZoom.computeMaxZoomScale(z100)

        // Pinch centered at top-left quadrant (270, 207) zooming from 1.0x to 2.0x
        val step1 = DarkroomViewportZoom.applyPinchTransform(
            currentScale = 1.0f,
            currentPanX = 0f,
            currentPanY = 0f,
            centroidX = 270f,
            centroidY = 207f,
            panDx = 0f,
            panDy = 0f,
            zoomFactor = 2.0f,
            viewWidth = 1080,
            viewHeight = 828,
            fitScaleX = fit.first,
            fitScaleY = fit.second,
            maxZoom = maxZoom
        )
        assertEquals(2.0f, step1.scale, 0.001f)
        // Focal point was top-left (-270, -207); zooming 2x shifts quad center down-right (+270, +207)
        assertEquals(270f, step1.panX, 0.5f)
        assertEquals(207f, step1.panY, 0.5f)

        // Deep pinch reaches maxZoom (> 25x), well beyond previous 6.0x limit
        val deep = DarkroomViewportZoom.applyPinchTransform(
            currentScale = 12.0f,
            currentPanX = 0f,
            currentPanY = 0f,
            centroidX = 540f,
            centroidY = 414f,
            panDx = 50000f,
            panDy = -50000f,
            zoomFactor = 4.0f,
            viewWidth = 1080,
            viewHeight = 828,
            fitScaleX = fit.first,
            fitScaleY = fit.second,
            maxZoom = maxZoom
        )
        assertEquals(maxZoom, deep.scale, 0.001f)
        val expectedMaxPanX = (fit.first * maxZoom - 1.0f) * 540f
        val expectedMaxPanY = (fit.second * maxZoom - 1.0f) * 414f
        assertEquals(expectedMaxPanX, deep.panX, 0.5f)
        assertEquals(-expectedMaxPanY, deep.panY, 0.5f)

        // Pinching back below 1.01x snaps cleanly to 1.0x centered
        val reset = DarkroomViewportZoom.applyPinchTransform(
            currentScale = 1.1f,
            currentPanX = 120f,
            currentPanY = -80f,
            centroidX = 540f,
            centroidY = 414f,
            panDx = 0f,
            panDy = 0f,
            zoomFactor = 0.8f,
            viewWidth = 1080,
            viewHeight = 828,
            fitScaleX = fit.first,
            fitScaleY = fit.second,
            maxZoom = maxZoom
        )
        assertEquals(1.0f, reset.scale, 0.0001f)
        assertEquals(0f, reset.panX, 0.0001f)
        assertEquals(0f, reset.panY, 0.0001f)
    }

    @Test
    fun testDoubleTapToggleAndBadgeFormatting() {
        val fit = DarkroomGeometry.computeFitScale(1080, 828, 4080, 3072)
        val z100 = DarkroomViewportZoom.computeZoomScale100(1080, 828, 4080, 3072)
        val maxZoom = DarkroomViewportZoom.computeMaxZoomScale(z100)

        val zoomedIn = DarkroomViewportZoom.applyDoubleTapZoom(
            currentScale = 1.0f,
            tapX = 540f,
            tapY = 414f,
            viewWidth = 1080,
            viewHeight = 828,
            fitScaleX = fit.first,
            fitScaleY = fit.second,
            zoomScale100 = z100,
            maxZoom = maxZoom
        )
        assertEquals(z100, zoomedIn.scale, 0.01f)

        val zoomedOut = DarkroomViewportZoom.applyDoubleTapZoom(
            currentScale = zoomedIn.scale,
            tapX = 540f,
            tapY = 414f,
            viewWidth = 1080,
            viewHeight = 828,
            fitScaleX = fit.first,
            fitScaleY = fit.second,
            zoomScale100 = z100,
            maxZoom = maxZoom
        )
        assertEquals(1.0f, zoomedOut.scale, 0.0001f)
        assertEquals(0f, zoomedOut.panX, 0.0001f)
        assertEquals(0f, zoomedOut.panY, 0.0001f)

        assertEquals("1.0\u00D7", DarkroomViewportZoom.formatZoomBadge(1.0f))
        assertEquals("18.5\u00D7", DarkroomViewportZoom.formatZoomBadge(18.5f))
    }

    @Test
    fun testClassifySingleFingerSwipeNavigationAndZoomOrVerticalGuards() {
        // Unzoomed horizontal swipes past threshold navigate prev/next
        assertEquals(
            CanvasSwipeAction.NEXT,
            DarkroomViewportZoom.classifySingleFingerSwipe(
                totalDragX = -120f,
                totalDragY = 15f,
                startScale = 1.0f,
                usedMultiTouch = false
            )
        )
        assertEquals(
            CanvasSwipeAction.PREVIOUS,
            DarkroomViewportZoom.classifySingleFingerSwipe(
                totalDragX = 120f,
                totalDragY = -10f,
                startScale = 1.0f,
                usedMultiTouch = false
            )
        )

        // Vertical swipes never trigger navigation or Pick/Reject
        assertEquals(
            CanvasSwipeAction.NONE,
            DarkroomViewportZoom.classifySingleFingerSwipe(
                totalDragX = 10f,
                totalDragY = -200f,
                startScale = 1.0f,
                usedMultiTouch = false
            )
        )
        assertEquals(
            CanvasSwipeAction.NONE,
            DarkroomViewportZoom.classifySingleFingerSwipe(
                totalDragX = 10f,
                totalDragY = 200f,
                startScale = 1.0f,
                usedMultiTouch = false
            )
        )

        // Zoomed drags pan smoothly instead of triggering navigation
        assertEquals(
            CanvasSwipeAction.NONE,
            DarkroomViewportZoom.classifySingleFingerSwipe(
                totalDragX = -300f,
                totalDragY = 0f,
                startScale = 1.5f,
                usedMultiTouch = false
            )
        )

        // Multi-touch pinches never trigger navigation on lift
        assertEquals(
            CanvasSwipeAction.NONE,
            DarkroomViewportZoom.classifySingleFingerSwipe(
                totalDragX = -300f,
                totalDragY = 0f,
                startScale = 1.0f,
                usedMultiTouch = true
            )
        )
    }
}
