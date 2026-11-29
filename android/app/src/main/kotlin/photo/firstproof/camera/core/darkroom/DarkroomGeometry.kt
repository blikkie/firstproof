package photo.firstproof.camera.core.darkroom

/**
 * Data class representing the 4 UV coordinates (TL, TR, BL, BR) for quad geometry mapping.
 */
data class QuadUVs(
    val tlX: Float, val tlY: Float,
    val trX: Float, val trY: Float,
    val blX: Float, val blY: Float,
    val brX: Float, val brY: Float
)

/**
 * Viewport geometry and UV transform math maintaining 100% architectural and mathematical
 * parity with native Swift/Metal (MetalRenderer.swift) and Web Darkroom (WebGLRenderer.ts).
 */
object DarkroomGeometry {

    /**
     * Scales down the uncropped preview inside Crop mode so edge/corner handles never clip
     * against the viewport border and stay clear of system edge-back gestures.
     */
    const val CROP_MODE_FIT_MARGIN_SCALE = 0.90f

    /**
     * Calculates UV texture coordinates for the 4 quad vertices
     * (Top-Left, Top-Right, Bottom-Left, Bottom-Right) matching
     * Swift MetalRenderer.calculateQuadUVs and WebGLRenderer.
     */
    fun calculateQuadUVs(
        rotationDegrees: Int,
        flipHorizontal: Boolean = false,
        flipVertical: Boolean = false
    ): QuadUVs {
        val rot = ((rotationDegrees % 360) + 360) % 360
        var tlX: Float
        var tlY: Float
        var trX: Float
        var trY: Float
        var blX: Float
        var blY: Float
        var brX: Float
        var brY: Float

        when (rot) {
            90 -> {
                tlX = 0.0f; tlY = 1.0f
                trX = 0.0f; trY = 0.0f
                blX = 1.0f; blY = 1.0f
                brX = 1.0f; brY = 0.0f
            }
            180 -> {
                tlX = 1.0f; tlY = 1.0f
                trX = 0.0f; trY = 1.0f
                blX = 1.0f; blY = 0.0f
                brX = 0.0f; brY = 0.0f
            }
            270 -> {
                tlX = 1.0f; tlY = 0.0f
                trX = 1.0f; trY = 1.0f
                blX = 0.0f; blY = 0.0f
                brX = 0.0f; brY = 1.0f
            }
            else -> { // 0
                tlX = 0.0f; tlY = 0.0f
                trX = 1.0f; trY = 0.0f
                blX = 0.0f; blY = 1.0f
                brX = 1.0f; brY = 1.0f
            }
        }

        if (flipHorizontal) {
            val tmpTlX = tlX; val tmpTlY = tlY
            tlX = trX; tlY = trY
            trX = tmpTlX; trY = tmpTlY

            val tmpBlX = blX; val tmpBlY = blY
            blX = brX; blY = brY
            brX = tmpBlX; brY = tmpBlY
        }
        if (flipVertical) {
            val tmpTlX = tlX; val tmpTlY = tlY
            tlX = blX; tlY = blY
            blX = tmpTlX; blY = tmpTlY

            val tmpTrX = trX; val tmpTrY = trY
            trX = brX; trY = brY
            brX = tmpTrX; brY = tmpTrY
        }

        return QuadUVs(tlX, tlY, trX, trY, blX, blY, brX, brY)
    }

    /**
     * Computes aspect-ratio fit scale factors (fitScaleX, fitScaleY)
     * matching Swift MetalRenderer.computeFitScale and WebGLRenderer.ts.
     */
    fun computeFitScale(
        viewWidth: Int,
        viewHeight: Int,
        texWidth: Int,
        texHeight: Int,
        rotation: Int = 0,
        cropLeft: Float = 0.0f,
        cropTop: Float = 0.0f,
        cropRight: Float = 1.0f,
        cropBottom: Float = 1.0f,
        cropModeActive: Boolean = false
    ): Pair<Float, Float> {
        val origW = maxOf(texWidth, 1).toFloat()
        val origH = maxOf(texHeight, 1).toFloat()

        val cropWFrac = if (cropModeActive) 1.0f else maxOf(0.01f, cropRight - cropLeft)
        val cropHFrac = if (cropModeActive) 1.0f else maxOf(0.01f, cropBottom - cropTop)
        val effectiveOrigW = origW * cropWFrac
        val effectiveOrigH = origH * cropHFrac

        val rot = ((rotation % 360) + 360) % 360
        val isOrthogonal = (rot == 90 || rot == 270)
        val dispW = maxOf(1.0f, if (isOrthogonal) effectiveOrigH else effectiveOrigW)
        val dispH = maxOf(1.0f, if (isOrthogonal) effectiveOrigW else effectiveOrigH)
        val imgAspect = dispW / dispH

        val viewW = maxOf(viewWidth, 1).toFloat()
        val viewH = maxOf(viewHeight, 1).toFloat()
        val viewAspect = viewW / viewH

        val fitScaleX: Float
        val fitScaleY: Float
        if (viewAspect > imgAspect) {
            fitScaleY = 1.0f
            fitScaleX = (viewH * imgAspect) / viewW
        } else {
            fitScaleX = 1.0f
            fitScaleY = (viewW / imgAspect) / viewH
        }
        val marginScale = if (cropModeActive) CROP_MODE_FIT_MARGIN_SCALE else 1.0f
        return Pair(fitScaleX * marginScale, fitScaleY * marginScale)
    }
}
