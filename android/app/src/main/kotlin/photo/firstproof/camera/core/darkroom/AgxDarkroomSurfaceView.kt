package photo.firstproof.camera.core.darkroom

import android.content.Context
import android.graphics.Bitmap
import android.opengl.GLSurfaceView
import android.util.AttributeSet
import uniffi.firstproof_core.LensCorrectionCoefficientsRecord
import uniffi.firstproof_engine.EditSettings

/**
 * 60 FPS OpenGL ES 3.0 SurfaceView host for First Proof's interactive darkroom canvas.
 *
 * Parallel implementation of macOS Swift MetalCanvasView (MTKView) and Web Darkroom WebGLRenderer,
 * evaluating exposure, contrast, tone curves, emulsion archetypes, print substrates, and AgX
 * filmic tone mapping directly on the GPU in real time.
 */
class AgxDarkroomSurfaceView @JvmOverloads constructor(
    context: Context,
    attrs: AttributeSet? = null
) : GLSurfaceView(context, attrs) {

    val renderer = DarkroomGlRenderer(context)

    init {
        setEGLContextClientVersion(3)
        renderer.viewCallback = this
        setRenderer(renderer)
        renderMode = RENDERMODE_WHEN_DIRTY
    }

    /**
     * Uploads a new photo bitmap into the GPU texture cache.
     */
    fun loadBitmap(bitmap: Bitmap) {
        renderer.loadBitmap(bitmap)
    }

    /**
     * Uploads a 16-bit half-float Linear Rec.2020 RAW buffer into the GPU texture cache.
     */
    fun loadRawPreview(record: uniffi.firstproof_core.RawPreviewRecord) {
        renderer.loadRawPreview(record)
    }

    /**
     * Clears the current GPU texture and development state, rendering a clean background.
     */
    fun clearTexture() {
        renderer.clearTexture()
    }

    /**
     * Updates active develop adjustments (Exposure, Contrast, Highlights, Shadows,
     * Emulsion Archetypes, Print Media, etc.), triggering an immediate sub-millisecond GPU redraw.
     */
    fun updateEdits(edits: EditSettings) {
        renderer.updateEdits(edits)
    }

    /**
     * Updates optical Lensfun calibration coefficients for distortion, TCA, and vignetting.
     */
    fun setLensCoefficients(coeffs: LensCorrectionCoefficientsRecord?) {
        renderer.setLensCoefficients(coeffs)
    }

    /**
     * Queues a one-shot offscreen FBO thumbnail snapshot on the next rendered frame.
     */
    fun requestThumbnailSnapshot(stem: String, onCaptured: (String, Bitmap) -> Unit) {
        renderer.requestThumbnailSnapshot(stem, onCaptured)
    }

    /**
     * Updates interactive pinch-to-zoom and pan offsets in GPU display coordinates.
     */
    fun updateTransform(zoom: Float, offsetX: Float, offsetY: Float) {
        renderer.updateTransform(zoom = zoom, offsetX = offsetX, offsetY = offsetY)
    }

    /**
     * Sets whether the user is holding original peek.
     */
    fun setShowOriginal(showOriginal: Boolean) {
        renderer.setShowOriginal(showOriginal)
    }

    /**
     * Enables or disables highlight/shadow clipping zebra overlays.
     */
    fun setClippingOverlayActive(active: Boolean) {
        renderer.setClippingOverlayActive(active)
    }

    /**
     * Enables or disables interactive crop framing mode on the GPU viewport.
     */
    fun setCropModeActive(active: Boolean) {
        renderer.setCropModeActive(active)
    }

    override fun onDetachedFromWindow() {
        queueEvent {
            renderer.release()
        }
        super.onDetachedFromWindow()
    }
}
