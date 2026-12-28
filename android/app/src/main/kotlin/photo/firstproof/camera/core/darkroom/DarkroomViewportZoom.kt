package photo.firstproof.camera.core.darkroom

import uniffi.firstproof_app_core.CanvasPoint
import uniffi.firstproof_core.ViewportControllerHandle
import java.util.Locale
import kotlin.math.abs

/**
 * Single-finger swipe action triggered on the unzoomed darkroom canvas.
 */
enum class CanvasSwipeAction {
    NONE,
    NEXT,
    PREVIOUS
}

/**
 * Result of an interactive viewport zoom/pan gesture in Compose canvas pixel coordinates.
 */
data class ViewportTransform(
    val scale: Float,
    val panX: Float,
    val panY: Float
)

/**
 * Pure darkroom viewport zoom and pan mathematics maintaining 1:1 sensor pixel fidelity
 * and parity with macOS (`MetalCanvasView.swift`) and Web (`CanvasViewportController.ts`).
 */
object DarkroomViewportZoom {
    const val MIN_ZOOM_SCALE = 1.0f
    const val MIN_MAX_ZOOM_SCALE = 16.0f
    const val MAX_ZOOM_CAP = 40.0f
    const val MAX_PIXEL_MAGNIFICATION = 8.0f
    const val DOUBLE_TAP_FALLBACK_SCALE = 2.5f
    const val FULL_RES_UPGRADE_THRESHOLD = 2.0f
    const val FULL_RES_MAX_DIMENSION: UInt = 4096u
    const val SWIPE_NAV_THRESHOLD_PX = 90.0f

    private val viewportLock = Any()
    private val sharedController = ViewportControllerHandle()

    /**
     * Computes the zoom multiplier where 1 sensor/image pixel maps 1:1 to 1 viewport pixel.
     */
    fun computeZoomScale100(
        viewWidth: Int,
        viewHeight: Int,
        fullImageWidth: Int,
        fullImageHeight: Int,
        rotation: Int = 0,
        cropLeft: Float = 0.0f,
        cropTop: Float = 0.0f,
        cropRight: Float = 1.0f,
        cropBottom: Float = 1.0f,
        cropModeActive: Boolean = false
    ): Float {
        if (viewWidth <= 0 || viewHeight <= 0 || fullImageWidth <= 0 || fullImageHeight <= 0) {
            return MIN_ZOOM_SCALE
        }
        val (fitScaleX, _) = DarkroomGeometry.computeFitScale(
            viewWidth = viewWidth,
            viewHeight = viewHeight,
            texWidth = fullImageWidth,
            texHeight = fullImageHeight,
            rotation = rotation,
            cropLeft = cropLeft,
            cropTop = cropTop,
            cropRight = cropRight,
            cropBottom = cropBottom,
            cropModeActive = cropModeActive
        )
        val origW = fullImageWidth.toFloat()
        val origH = fullImageHeight.toFloat()
        val cropWFrac = if (cropModeActive) 1.0f else maxOf(0.01f, cropRight - cropLeft)
        val cropHFrac = if (cropModeActive) 1.0f else maxOf(0.01f, cropBottom - cropTop)
        val rot = ((rotation % 360) + 360) % 360
        val isOrthogonal = (rot == 90 || rot == 270)
        val dispW = maxOf(
            1.0f,
            if (isOrthogonal) origH * cropHFrac else origW * cropWFrac
        )
        return (dispW / maxOf(fitScaleX * viewWidth.toFloat(), 1.0f)).coerceAtLeast(MIN_ZOOM_SCALE)
    }

    /**
     * Computes the maximum pinch/loupe zoom ceiling (`max(16.0, zoomScale100 * 8.0)`, capped at 40x).
     */
    fun computeMaxZoomScale(zoomScale100: Float): Float {
        return maxOf(MIN_MAX_ZOOM_SCALE, zoomScale100 * MAX_PIXEL_MAGNIFICATION)
            .coerceAtMost(MAX_ZOOM_CAP)
    }

    /**
     * Clamps pixel pan offsets symmetrically via shared `firstproof-app-core`
     * `ViewportController::clamp_pan_with_fit`.
     */
    fun clampPanOffsetPx(
        panX: Float,
        panY: Float,
        scale: Float,
        viewWidth: Int,
        viewHeight: Int,
        fitScaleX: Float,
        fitScaleY: Float
    ): Pair<Float, Float> {
        if (scale <= 1.01f || viewWidth <= 0 || viewHeight <= 0) {
            return 0.0f to 0.0f
        }
        val cam = synchronized(viewportLock) {
            sharedController.setCameraWithFit(
                zoomScale = scale.toDouble(),
                panX = panX.toDouble(),
                panY = panY.toDouble(),
                canvasW = viewWidth.toDouble(),
                canvasH = viewHeight.toDouble(),
                fitScaleX = fitScaleX.toDouble(),
                fitScaleY = fitScaleY.toDouble(),
                maxZoom = maxOf(scale, MIN_ZOOM_SCALE).toDouble()
            )
        }
        return cam.panX.toFloat() to cam.panY.toFloat()
    }

    /**
     * Applies incremental pinch zoom and two-finger pan anchored at `(centroidX, centroidY)`
     * via shared `firstproof-app-core` `ViewportController::apply_pinch_with_fit`.
     */
    fun applyPinchTransform(
        currentScale: Float,
        currentPanX: Float,
        currentPanY: Float,
        centroidX: Float,
        centroidY: Float,
        panDx: Float,
        panDy: Float,
        zoomFactor: Float,
        viewWidth: Int,
        viewHeight: Int,
        fitScaleX: Float,
        fitScaleY: Float,
        maxZoom: Float
    ): ViewportTransform {
        val safeMax = maxOf(MIN_ZOOM_SCALE, maxZoom)
        val safeZoom = if (zoomFactor.isFinite() && zoomFactor > 0.0f) zoomFactor else 1.0f
        val cam = synchronized(viewportLock) {
            sharedController.setCameraWithFit(
                zoomScale = currentScale.toDouble(),
                panX = currentPanX.toDouble(),
                panY = currentPanY.toDouble(),
                canvasW = viewWidth.toDouble(),
                canvasH = viewHeight.toDouble(),
                fitScaleX = fitScaleX.toDouble(),
                fitScaleY = fitScaleY.toDouble(),
                maxZoom = safeMax.toDouble()
            )
            sharedController.applyPinchWithFit(
                zoomFactor = safeZoom.toDouble(),
                panDx = panDx.toDouble(),
                panDy = panDy.toDouble(),
                anchor = CanvasPoint(centroidX.toDouble(), centroidY.toDouble()),
                canvasW = viewWidth.toDouble(),
                canvasH = viewHeight.toDouble(),
                fitScaleX = fitScaleX.toDouble(),
                fitScaleY = fitScaleY.toDouble(),
                maxZoom = safeMax.toDouble()
            )
        }
        if (cam.zoomScale <= 1.01) {
            return ViewportTransform(MIN_ZOOM_SCALE, 0.0f, 0.0f)
        }
        return ViewportTransform(cam.zoomScale.toFloat(), cam.panX.toFloat(), cam.panY.toFloat())
    }

    /**
     * Toggles between 1.0x fit and 100% 1:1 pixel-peep zoom anchored around `(tapX, tapY)`.
     */
    fun applyDoubleTapZoom(
        currentScale: Float,
        tapX: Float,
        tapY: Float,
        viewWidth: Int,
        viewHeight: Int,
        fitScaleX: Float,
        fitScaleY: Float,
        zoomScale100: Float,
        maxZoom: Float
    ): ViewportTransform {
        if (currentScale > 1.2f) {
            return ViewportTransform(MIN_ZOOM_SCALE, 0.0f, 0.0f)
        }
        val safeMax = maxOf(DOUBLE_TAP_FALLBACK_SCALE, maxZoom)
        val targetScale = zoomScale100.coerceIn(DOUBLE_TAP_FALLBACK_SCALE, safeMax)
        val focalX = tapX - viewWidth * 0.5f
        val focalY = tapY - viewHeight * 0.5f
        val rawPanX = focalX * (1.0f - targetScale)
        val rawPanY = focalY * (1.0f - targetScale)
        val (clampedX, clampedY) = clampPanOffsetPx(
            panX = rawPanX,
            panY = rawPanY,
            scale = targetScale,
            viewWidth = viewWidth,
            viewHeight = viewHeight,
            fitScaleX = fitScaleX,
            fitScaleY = fitScaleY
        )
        return ViewportTransform(targetScale, clampedX, clampedY)
    }

    /**
     * Classifies a completed single-finger drag gesture on the darkroom canvas.
     * Zoomed drags, multi-touch pinches, and vertical swipes never trigger photo navigation.
     */
    fun classifySingleFingerSwipe(
        totalDragX: Float,
        totalDragY: Float,
        startScale: Float,
        usedMultiTouch: Boolean,
        thresholdPx: Float = SWIPE_NAV_THRESHOLD_PX
    ): CanvasSwipeAction {
        if (usedMultiTouch || startScale > 1.01f) return CanvasSwipeAction.NONE
        if (abs(totalDragX) <= abs(totalDragY)) return CanvasSwipeAction.NONE
        return when {
            totalDragX < -thresholdPx -> CanvasSwipeAction.NEXT
            totalDragX > thresholdPx -> CanvasSwipeAction.PREVIOUS
            else -> CanvasSwipeAction.NONE
        }
    }

    /**
     * Formats the live viewport zoom factor for the canvas loupe badge.
     */
    fun formatZoomBadge(scale: Float): String = String.format(Locale.US, "%.1f\u00D7", scale)
}
