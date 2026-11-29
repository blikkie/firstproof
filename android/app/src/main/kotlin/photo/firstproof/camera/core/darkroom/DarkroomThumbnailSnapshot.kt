package photo.firstproof.camera.core.darkroom

import android.graphics.Bitmap
import android.opengl.GLES30
import android.util.Log
import uniffi.firstproof_core.LensCorrectionCoefficientsRecord
import uniffi.firstproof_engine.EditSettings
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.nio.FloatBuffer
import kotlin.math.roundToInt

/**
 * Reusable OpenGL ES 3.0 offscreen framebuffer helper capturing edited, cropped,
 * and oriented filmstrip thumbnails directly on the GL thread in <1 ms.
 */
internal class DarkroomThumbnailSnapshot {

    private var fboId = 0
    private var colorTexId = 0
    private var allocatedW = 0
    private var allocatedH = 0
    private var pixelBuffer: ByteBuffer? = null
    private var pixelBytes: ByteArray = ByteArray(0)

    private val thumbUboBuffer = ByteBuffer.allocateDirect(DarkroomShader.SHADER_UNIFORM_SIZE_BYTES)
        .order(ByteOrder.nativeOrder())

    private val quadData = FloatArray(16)
    private val quadBuffer: FloatBuffer = ByteBuffer.allocateDirect(16 * 4)
        .order(ByteOrder.nativeOrder())
        .asFloatBuffer()

    fun capture(
        renderer: DarkroomGlRenderer,
        edits: EditSettings,
        lensCoefficients: LensCorrectionCoefficientsRecord?,
        hasMasterCurve: Boolean,
        hasRgbCurves: Boolean,
        maxSide: Int = DEFAULT_MAX_SIDE
    ): Bitmap? {
        if (renderer.programId == 0 || renderer.uboId == 0) return null

        val (thumbW, thumbH) = computeThumbnailDimensions(
            texWidth = renderer.texWidth,
            texHeight = renderer.texHeight,
            rotation = edits.rotation,
            cropLeft = edits.cropLeft,
            cropTop = edits.cropTop,
            cropRight = edits.cropRight,
            cropBottom = edits.cropBottom,
            maxSide = maxSide
        )

        if (!ensureFramebuffer(thumbW, thumbH)) {
            return null
        }

        // Pack clean thumbnail UBO without interactive overlays, scrims, or original peek
        DarkroomUniformPacker.pack(
            buffer = thumbUboBuffer,
            edits = edits,
            texWidth = renderer.texWidth,
            texHeight = renderer.texHeight,
            isOriginal = false,
            isLinearRaw = renderer.isLinearRaw,
            isIntermediate = false,
            cropModeActive = false,
            hasMasterCurve = hasMasterCurve,
            hasRgbCurves = hasRgbCurves,
            clippingOverlayActive = false,
            asShotTemperature = renderer.asShotTemperature,
            asShotTint = renderer.asShotTint,
            lensCoefficients = lensCoefficients
        )

        GLES30.glBindFramebuffer(GLES30.GL_FRAMEBUFFER, fboId)
        GLES30.glViewport(0, 0, thumbW, thumbH)
        GLES30.glClearColor(0.05f, 0.06f, 0.08f, 1.0f)
        GLES30.glClear(GLES30.GL_COLOR_BUFFER_BIT)

        GLES30.glUseProgram(renderer.programId)
        GLES30.glBindBuffer(GLES30.GL_UNIFORM_BUFFER, renderer.uboId)
        GLES30.glBufferSubData(GLES30.GL_UNIFORM_BUFFER, 0, DarkroomShader.SHADER_UNIFORM_SIZE_BYTES, thumbUboBuffer)
        GLES30.glBindBufferBase(GLES30.GL_UNIFORM_BUFFER, 0, renderer.uboId)

        val uvs = DarkroomGeometry.calculateQuadUVs(
            rotationDegrees = edits.rotation,
            flipHorizontal = edits.flipHorizontal,
            flipVertical = edits.flipVertical
        )
        quadData[0] = -1.0f; quadData[1] = 1.0f; quadData[2] = uvs.tlX; quadData[3] = uvs.tlY
        quadData[4] = 1.0f; quadData[5] = 1.0f; quadData[6] = uvs.trX; quadData[7] = uvs.trY
        quadData[8] = -1.0f; quadData[9] = -1.0f; quadData[10] = uvs.blX; quadData[11] = uvs.blY
        quadData[12] = 1.0f; quadData[13] = -1.0f; quadData[14] = uvs.brX; quadData[15] = uvs.brY
        quadBuffer.position(0)
        quadBuffer.put(quadData)
        quadBuffer.position(0)

        if (renderer.uFitScaleLoc != -1) GLES30.glUniform2f(renderer.uFitScaleLoc, 1.0f, 1.0f)
        if (renderer.uZoomScaleLoc != -1) GLES30.glUniform1f(renderer.uZoomScaleLoc, 1.0f)
        if (renderer.uPanOffsetLoc != -1) GLES30.glUniform2f(renderer.uPanOffsetLoc, 0.0f, 0.0f)
        if (renderer.uFlipLoc != -1) GLES30.glUniform2f(renderer.uFlipLoc, 0.0f, 0.0f)

        bindPipelineTextures(renderer)

        GLES30.glEnableVertexAttribArray(0)
        GLES30.glEnableVertexAttribArray(1)
        quadBuffer.position(0)
        GLES30.glVertexAttribPointer(0, 2, GLES30.GL_FLOAT, false, 16, quadBuffer)
        quadBuffer.position(2)
        GLES30.glVertexAttribPointer(1, 2, GLES30.GL_FLOAT, false, 16, quadBuffer)

        GLES30.glDrawArrays(GLES30.GL_TRIANGLE_STRIP, 0, 4)

        GLES30.glDisableVertexAttribArray(0)
        GLES30.glDisableVertexAttribArray(1)

        val byteCount = thumbW * thumbH * 4
        val buf = ensureReadBuffer(byteCount)
        GLES30.glPixelStorei(GLES30.GL_PACK_ALIGNMENT, 1)
        GLES30.glReadPixels(0, 0, thumbW, thumbH, GLES30.GL_RGBA, GLES30.GL_UNSIGNED_BYTE, buf)

        GLES30.glBindFramebuffer(GLES30.GL_FRAMEBUFFER, 0)
        GLES30.glViewport(0, 0, renderer.viewWidth, renderer.viewHeight)

        buf.position(0)
        if (pixelBytes.size != byteCount) {
            pixelBytes = ByteArray(byteCount)
        }
        buf.get(pixelBytes)
        val topDownBytes = flipRgbaRowsVertically(pixelBytes, thumbW, thumbH)

        return Bitmap.createBitmap(thumbW, thumbH, Bitmap.Config.ARGB_8888).apply {
            copyPixelsFromBuffer(ByteBuffer.wrap(topDownBytes))
        }
    }

    private fun bindPipelineTextures(renderer: DarkroomGlRenderer) {
        GLES30.glActiveTexture(GLES30.GL_TEXTURE0)
        GLES30.glBindTexture(GLES30.GL_TEXTURE_2D, renderer.textureId)
        GLES30.glActiveTexture(GLES30.GL_TEXTURE1)
        GLES30.glBindTexture(GLES30.GL_TEXTURE_3D, renderer.lut3dTex)
        GLES30.glActiveTexture(GLES30.GL_TEXTURE2)
        GLES30.glBindTexture(GLES30.GL_TEXTURE_2D, renderer.curveMasterTex)
        GLES30.glActiveTexture(GLES30.GL_TEXTURE3)
        GLES30.glBindTexture(GLES30.GL_TEXTURE_2D, renderer.curveRgbTex)
        GLES30.glActiveTexture(GLES30.GL_TEXTURE4)
        GLES30.glBindTexture(GLES30.GL_TEXTURE_2D, renderer.gainMapTex)
        GLES30.glActiveTexture(GLES30.GL_TEXTURE5)
        GLES30.glBindTexture(GLES30.GL_TEXTURE_3D, renderer.proofLutTex)
    }

    private fun ensureFramebuffer(width: Int, height: Int): Boolean {
        if (fboId != 0 && colorTexId != 0 && allocatedW == width && allocatedH == height) {
            return true
        }
        if (fboId == 0) {
            val fbos = IntArray(1)
            GLES30.glGenFramebuffers(1, fbos, 0)
            fboId = fbos[0]
        }
        if (colorTexId == 0) {
            val texs = IntArray(1)
            GLES30.glGenTextures(1, texs, 0)
            colorTexId = texs[0]
        }
        if (fboId == 0 || colorTexId == 0) return false

        GLES30.glBindTexture(GLES30.GL_TEXTURE_2D, colorTexId)
        GLES30.glTexImage2D(
            GLES30.GL_TEXTURE_2D,
            0,
            GLES30.GL_RGBA8,
            width,
            height,
            0,
            GLES30.GL_RGBA,
            GLES30.GL_UNSIGNED_BYTE,
            null
        )
        GLES30.glTexParameteri(GLES30.GL_TEXTURE_2D, GLES30.GL_TEXTURE_MIN_FILTER, GLES30.GL_LINEAR)
        GLES30.glTexParameteri(GLES30.GL_TEXTURE_2D, GLES30.GL_TEXTURE_MAG_FILTER, GLES30.GL_LINEAR)
        GLES30.glTexParameteri(GLES30.GL_TEXTURE_2D, GLES30.GL_TEXTURE_WRAP_S, GLES30.GL_CLAMP_TO_EDGE)
        GLES30.glTexParameteri(GLES30.GL_TEXTURE_2D, GLES30.GL_TEXTURE_WRAP_T, GLES30.GL_CLAMP_TO_EDGE)

        GLES30.glBindFramebuffer(GLES30.GL_FRAMEBUFFER, fboId)
        GLES30.glFramebufferTexture2D(
            GLES30.GL_FRAMEBUFFER,
            GLES30.GL_COLOR_ATTACHMENT0,
            GLES30.GL_TEXTURE_2D,
            colorTexId,
            0
        )
        val status = GLES30.glCheckFramebufferStatus(GLES30.GL_FRAMEBUFFER)
        GLES30.glBindFramebuffer(GLES30.GL_FRAMEBUFFER, 0)
        if (status != GLES30.GL_FRAMEBUFFER_COMPLETE) {
            Log.w(TAG, "Thumbnail FBO incomplete: 0x${Integer.toHexString(status)}")
            return false
        }
        allocatedW = width
        allocatedH = height
        return true
    }

    private fun ensureReadBuffer(byteCount: Int): ByteBuffer {
        val existing = pixelBuffer
        if (existing != null && existing.capacity() >= byteCount) {
            existing.clear()
            existing.limit(byteCount)
            return existing
        }
        val created = ByteBuffer.allocateDirect(byteCount).order(ByteOrder.nativeOrder())
        pixelBuffer = created
        return created
    }

    fun resetForNewContext() {
        fboId = 0
        colorTexId = 0
        allocatedW = 0
        allocatedH = 0
    }

    fun release() {
        if (colorTexId != 0) {
            GLES30.glDeleteTextures(1, intArrayOf(colorTexId), 0)
            colorTexId = 0
        }
        if (fboId != 0) {
            GLES30.glDeleteFramebuffers(1, intArrayOf(fboId), 0)
            fboId = 0
        }
        allocatedW = 0
        allocatedH = 0
    }

    companion object {
        private const val TAG = "DarkroomThumbSnapshot"
        const val DEFAULT_MAX_SIDE = 160

        fun computeThumbnailDimensions(
            texWidth: Int,
            texHeight: Int,
            rotation: Int,
            cropLeft: Float = 0.0f,
            cropTop: Float = 0.0f,
            cropRight: Float = 1.0f,
            cropBottom: Float = 1.0f,
            maxSide: Int = DEFAULT_MAX_SIDE
        ): Pair<Int, Int> {
            val cw = (cropRight - cropLeft).coerceAtLeast(0.01f)
            val ch = (cropBottom - cropTop).coerceAtLeast(0.01f)
            val rot = ((rotation % 360) + 360) % 360
            val baseW = maxOf(texWidth, 1) * cw
            val baseH = maxOf(texHeight, 1) * ch
            val dispW = if (rot == 90 || rot == 270) baseH else baseW
            val dispH = if (rot == 90 || rot == 270) baseW else baseH
            val targetMax = maxOf(maxSide, 16)
            return if (dispW >= dispH) {
                val w = targetMax
                val h = maxOf(1, (targetMax * (dispH / dispW)).roundToInt())
                w to h
            } else {
                val h = targetMax
                val w = maxOf(1, (targetMax * (dispW / dispH)).roundToInt())
                w to h
            }
        }

        fun flipRgbaRowsVertically(src: ByteArray, width: Int, height: Int): ByteArray {
            if (width <= 0 || height <= 1) return src
            val rowStride = width * 4
            if (src.size < rowStride * height) return src
            val out = ByteArray(rowStride * height)
            for (y in 0 until height) {
                val srcOffset = y * rowStride
                val dstOffset = (height - 1 - y) * rowStride
                System.arraycopy(src, srcOffset, out, dstOffset, rowStride)
            }
            return out
        }
    }
}
