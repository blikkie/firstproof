package photo.firstproof.camera.core.viewfinder

import android.content.Context
import android.opengl.GLSurfaceView
import android.util.AttributeSet
import android.view.Surface
import uniffi.firstproof_engine.EmulsionArchetype
import uniffi.firstproof_engine.EnlargerFilterMode
import uniffi.firstproof_engine.PrintMediaMode

/**
 * GLSurfaceView host for First Proof's 60fps real-time AgX filmic viewfinder.
 */
class AgxViewfinderSurfaceView @JvmOverloads constructor(
    context: Context,
    attrs: AttributeSet? = null,
    onSurfaceReady: (Surface, android.graphics.SurfaceTexture) -> Unit = { _, _ -> }
) : GLSurfaceView(context, attrs) {

    val renderer = AgxViewfinderRenderer(context, onSurfaceReady)

    init {
        setEGLContextClientVersion(3)
        renderer.viewCallback = this
        setRenderer(renderer)
        renderMode = RENDERMODE_WHEN_DIRTY
    }

    /**
     * Updates active film emulsion, print substrate, and tone mapping uniforms,
     * triggering a real-time redraw.
     */
    fun updatePipeline(
        exposureEv: Float = 0.0f,
        contrastGain: Float = 1.0f,
        agxMode: Int = 1,
        emulsion: EmulsionArchetype = EmulsionArchetype.NONE,
        pushPullEv: Float = 0.0f,
        printMedia: PrintMediaMode = PrintMediaMode.NONE,
        enlargerFilter: EnlargerFilterMode = EnlargerFilterMode.NEUTRAL_PANCHROMATIC,
        paperGrade: Float = 0.0f,
        processDepth: Float = 100.0f,
        displayRotation: Int = -1,
        lensCorrection: Float = 0.35f,
        focusPeaking: Float = 0.0f,
        loupeZoom: Float = 1.0f
    ) {
        renderer.exposureEv = exposureEv
        renderer.contrastGain = contrastGain
        renderer.agxMode = agxMode
        renderer.emulsion = emulsion.ordinal
        renderer.pushPullEv = pushPullEv
        renderer.printMedia = printMedia.ordinal
        renderer.enlargerFilter = enlargerFilter.ordinal
        renderer.paperGrade = paperGrade
        renderer.processDepth = processDepth
        renderer.lensCorrection = lensCorrection
        renderer.focusPeaking = focusPeaking
        renderer.loupeZoom = loupeZoom
        if (displayRotation != -1) {
            renderer.displayRotation = displayRotation
        }
        requestRender()
    }

    override fun onDetachedFromWindow() {
        super.onDetachedFromWindow()
        renderer.release()
    }
}
