package photo.firstproof.camera.core.darkroom

import android.graphics.Bitmap
import android.opengl.GLES30
import android.opengl.GLSurfaceView
import android.opengl.GLUtils
import android.util.Log
import uniffi.firstproof_engine.EditSettings
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.nio.FloatBuffer
import javax.microedition.khronos.egl.EGLConfig
import javax.microedition.khronos.opengles.GL10

/**
 * 60 FPS OpenGL ES 3.0 darkroom renderer executing the canonical First Proof WGSL
 * pipeline (transpiled via Naga to GLSL ES 300) directly on mobile GPU.
 *
 * Evaluates exposure, contrast, tone recovery, film emulsion archetypes, print media
 * substrates, and AgX filmic tone mapping in Linear Rec.2020 at sub-millisecond latencies.
 */
class DarkroomGlRenderer : GLSurfaceView.Renderer {

    private val tag = "DarkroomGlRenderer"

    private var programId = 0
    private var textureId = 0
    private var uboId = 0

    // Uniform locations
    private var uFitScaleLoc = -1
    private var uZoomScaleLoc = -1
    private var uPanOffsetLoc = -1
    private var uFlipLoc = -1

    // UBO 48-byte direct memory buffer
    private val uboBuffer = ByteBuffer.allocateDirect(DarkroomShader.SHADER_UNIFORM_SIZE_BYTES)
        .order(ByteOrder.nativeOrder())

    // Quad geometry: full-screen triangle strip (X, Y, U, V)
    // Vertices order: (-1, -1), (1, -1), (-1, 1), (1, 1)
    private val vertexData = floatArrayOf(
        -1.0f, -1.0f, 0.0f, 1.0f,
         1.0f, -1.0f, 1.0f, 1.0f,
        -1.0f,  1.0f, 0.0f, 0.0f,
         1.0f,  1.0f, 1.0f, 0.0f
    )
    private val vertexBuffer: FloatBuffer = ByteBuffer.allocateDirect(vertexData.size * 4)
        .order(ByteOrder.nativeOrder())
        .asFloatBuffer()
        .apply {
            put(vertexData)
            position(0)
        }

    // Canvas state
    private var viewWidth = 1
    private var viewHeight = 1
    private var texWidth = 1
    private var texHeight = 1

    @Volatile var zoomScale = 1.0f
    @Volatile var panX = 0.0f
    @Volatile var panY = 0.0f
    @Volatile var isShowingOriginal = false
        set(value) {
            field = value
            needsUniformUpdate = true
        }

    private val lock = Any()
    private var pendingBitmap: Bitmap? = null
    private var currentLoadedBitmap: Bitmap? = null
    private var currentEdits: EditSettings? = null
    private var needsUniformUpdate = true

    var viewCallback: GLSurfaceView? = null

    override fun onSurfaceCreated(gl: GL10?, config: EGLConfig?) {
        programId = DarkroomShader.createProgram(
            DarkroomShader.VERTEX_SHADER_SOURCE,
            DarkroomShader.FRAGMENT_SHADER_SOURCE
        )

        if (programId == 0) {
            Log.e(tag, "Failed to compile DarkroomShader program")
            return
        }

        uFitScaleLoc = GLES30.glGetUniformLocation(programId, "uFitScale")
        uZoomScaleLoc = GLES30.glGetUniformLocation(programId, "uZoomScale")
        uPanOffsetLoc = GLES30.glGetUniformLocation(programId, "uPanOffset")
        uFlipLoc = GLES30.glGetUniformLocation(programId, "uFlip")

        // Bind UBO block for ShaderUniforms
        val blockIndex = GLES30.glGetUniformBlockIndex(programId, DarkroomShader.SHADER_UNIFORM_BLOCK_NAME)
        if (blockIndex != -1) {
            GLES30.glUniformBlockBinding(programId, blockIndex, 0)
            val ubos = IntArray(1)
            GLES30.glGenBuffers(1, ubos, 0)
            uboId = ubos[0]
            GLES30.glBindBuffer(GLES30.GL_UNIFORM_BUFFER, uboId)
            GLES30.glBufferData(GLES30.GL_UNIFORM_BUFFER, DarkroomShader.SHADER_UNIFORM_SIZE_BYTES, null, GLES30.GL_DYNAMIC_DRAW)
            GLES30.glBindBufferBase(GLES30.GL_UNIFORM_BUFFER, 0, uboId)
        } else {
            Log.w(tag, "Uniform block ${DarkroomShader.SHADER_UNIFORM_BLOCK_NAME} not found")
        }

        // Generate texture handle
        val textures = IntArray(1)
        GLES30.glGenTextures(1, textures, 0)
        textureId = textures[0]

        // Bind sampler uniform to texture unit 0
        GLES30.glUseProgram(programId)
        val uTextureLoc = GLES30.glGetUniformLocation(programId, "uTexture")
        if (uTextureLoc != -1) {
            GLES30.glUniform1i(uTextureLoc, 0)
        } else {
            val fallbackLoc = GLES30.glGetUniformLocation(programId, "_group_0_binding_1_fs")
            if (fallbackLoc != -1) GLES30.glUniform1i(fallbackLoc, 0)
        }
    }

    override fun onSurfaceChanged(gl: GL10?, width: Int, height: Int) {
        viewWidth = maxOf(width, 1)
        viewHeight = maxOf(height, 1)
        GLES30.glViewport(0, 0, viewWidth, viewHeight)
    }

    override fun onDrawFrame(gl: GL10?) {
        if (programId == 0) return

        GLES30.glClearColor(0.05f, 0.06f, 0.08f, 1.0f)
        GLES30.glClear(GLES30.GL_COLOR_BUFFER_BIT)

        // Upload any pending photo bitmap
        var bmpToUpload: Bitmap? = null
        synchronized(lock) {
            if (pendingBitmap != null) {
                bmpToUpload = pendingBitmap
                pendingBitmap = null
            }
        }

        if (bmpToUpload != null && !bmpToUpload.isRecycled) {
            texWidth = bmpToUpload.width
            texHeight = bmpToUpload.height
            GLES30.glActiveTexture(GLES30.GL_TEXTURE0)
            GLES30.glBindTexture(GLES30.GL_TEXTURE_2D, textureId)
            GLUtils.texImage2D(GLES30.GL_TEXTURE_2D, 0, bmpToUpload, 0)
            GLES30.glTexParameteri(GLES30.GL_TEXTURE_2D, GLES30.GL_TEXTURE_MIN_FILTER, GLES30.GL_LINEAR)
            GLES30.glTexParameteri(GLES30.GL_TEXTURE_2D, GLES30.GL_TEXTURE_MAG_FILTER, GLES30.GL_LINEAR)
            GLES30.glTexParameteri(GLES30.GL_TEXTURE_2D, GLES30.GL_TEXTURE_WRAP_S, GLES30.GL_CLAMP_TO_EDGE)
            GLES30.glTexParameteri(GLES30.GL_TEXTURE_2D, GLES30.GL_TEXTURE_WRAP_T, GLES30.GL_CLAMP_TO_EDGE)
            needsUniformUpdate = true
        }

        GLES30.glUseProgram(programId)

        // Update UBO buffer with active develop settings
        var edits: EditSettings? = null
        synchronized(lock) {
            edits = currentEdits
        }

        if (uboId != 0) {
            GLES30.glBindBuffer(GLES30.GL_UNIFORM_BUFFER, uboId)
            if (edits != null && needsUniformUpdate) {
                packUniforms(edits)
                GLES30.glBufferSubData(GLES30.GL_UNIFORM_BUFFER, 0, DarkroomShader.SHADER_UNIFORM_SIZE_BYTES, uboBuffer)
                needsUniformUpdate = false
            }
            GLES30.glBindBufferBase(GLES30.GL_UNIFORM_BUFFER, 0, uboId)
        }

        // Calculate aspect-fit geometry matching native Swift/Metal and WebGL quad fit
        val imageAspect = texWidth.toFloat() / maxOf(texHeight.toFloat(), 1.0f)
        val viewAspect = viewWidth.toFloat() / maxOf(viewHeight.toFloat(), 1.0f)

        val fitScaleX: Float
        val fitScaleY: Float
        if (imageAspect > viewAspect) {
            fitScaleX = 1.0f
            fitScaleY = viewAspect / imageAspect
        } else {
            fitScaleX = imageAspect / viewAspect
            fitScaleY = 1.0f
        }

        // Vertex uniforms
        if (uFitScaleLoc != -1) GLES30.glUniform2f(uFitScaleLoc, fitScaleX, fitScaleY)
        if (uZoomScaleLoc != -1) GLES30.glUniform1f(uZoomScaleLoc, zoomScale)
        // Pan offset normalized to NDC (-1..1) space
        val ndcPanX = (panX / (viewWidth * 0.5f))
        val ndcPanY = (-panY / (viewHeight * 0.5f))
        if (uPanOffsetLoc != -1) GLES30.glUniform2f(uPanOffsetLoc, ndcPanX, ndcPanY)
        if (uFlipLoc != -1) {
            val flipH = if (edits?.flipHorizontal == true) 1.0f else 0.0f
            val flipV = if (edits?.flipVertical == true) 1.0f else 0.0f
            GLES30.glUniform2f(uFlipLoc, flipH, flipV)
        }

        // Bind main texture to unit 0
        GLES30.glActiveTexture(GLES30.GL_TEXTURE0)
        GLES30.glBindTexture(GLES30.GL_TEXTURE_2D, textureId)

        // Draw quad
        GLES30.glEnableVertexAttribArray(0)
        GLES30.glEnableVertexAttribArray(1)
        vertexBuffer.position(0)
        GLES30.glVertexAttribPointer(0, 2, GLES30.GL_FLOAT, false, 16, vertexBuffer)
        vertexBuffer.position(2)
        GLES30.glVertexAttribPointer(1, 2, GLES30.GL_FLOAT, false, 16, vertexBuffer)

        GLES30.glDrawArrays(GLES30.GL_TRIANGLE_STRIP, 0, 4)

        GLES30.glDisableVertexAttribArray(0)
        GLES30.glDisableVertexAttribArray(1)
    }

    /**
     * Updates the active photo bitmap for GPU texture upload.
     */
    fun loadBitmap(bitmap: Bitmap) {
        synchronized(lock) {
            if (currentLoadedBitmap === bitmap && pendingBitmap == null) {
                return
            }
            pendingBitmap = bitmap
            currentLoadedBitmap = bitmap
        }
        viewCallback?.requestRender()
    }

    /**
     * Updates active develop adjustments (Exposure, Contrast, Emulsion, Print Media, etc.).
     * Triggers an immediate 60 FPS GPU redraw.
     */
    fun updateEdits(edits: EditSettings) {
        synchronized(lock) {
            currentEdits = edits
            needsUniformUpdate = true
        }
        viewCallback?.requestRender()
    }

    /**
     * Updates interactive zoom and pan transforms.
     */
    fun updateTransform(zoom: Float, pan: android.opengl.Matrix? = null, offsetX: Float = 0f, offsetY: Float = 0f) {
        zoomScale = zoom
        panX = offsetX
        panY = offsetY
        viewCallback?.requestRender()
    }

    /**
     * Packs the 48-byte UBO buffer matching the canonical WGSL ViewfinderUniforms struct:
     * exposureEv, contrastGain, agxMode, emulsion, pushPullEv, printMedia, enlargerFilter,
     * paperGrade, processDepth, lensCorrection, focusPeaking, loupeZoom.
     */
    private fun packUniforms(edits: EditSettings) {
        uboBuffer.clear()
        if (isShowingOriginal) {
            uboBuffer.putFloat(0.0f)       // exposureEv
            uboBuffer.putFloat(1.0f)       // contrastGain
            uboBuffer.putInt(0)            // agxMode: 0 = unmapped
            uboBuffer.putInt(0)            // emulsion: 0 = None
            uboBuffer.putFloat(0.0f)       // pushPullEv
            uboBuffer.putInt(0)            // printMedia: 0 = None
            uboBuffer.putInt(0)            // enlargerFilter: 0 = None
            uboBuffer.putFloat(0.0f)       // paperGrade
            uboBuffer.putFloat(0.0f)       // processDepth
            uboBuffer.putFloat(0.0f)       // pad0 (lensCorrection)
            uboBuffer.putFloat(0.0f)       // focusPeaking
            uboBuffer.putFloat(zoomScale)  // loupeZoom
        } else {
            val contrastGain = if (edits.contrast >= 0f) {
                1f + edits.contrast / 100f
            } else {
                1f + edits.contrast / 100f * 0.6f
            }
            uboBuffer.putFloat(edits.exposure)                       // exposureEv (offset 0)
            uboBuffer.putFloat(contrastGain)                         // contrastGain (offset 4)
            uboBuffer.putInt(0)                                      // agxMode: 0 = intermediate proof JPEG (offset 8)
            uboBuffer.putInt(edits.emulsionArchetype.ordinal)        // emulsion (offset 12)
            uboBuffer.putFloat(edits.emulsionExposure)               // pushPullEv (offset 16)
            uboBuffer.putInt(edits.printMedia.ordinal)               // printMedia (offset 20)
            uboBuffer.putInt(edits.enlargerFilter.ordinal)           // enlargerFilter (offset 24)
            uboBuffer.putFloat(edits.printPaperGrade)                // paperGrade (offset 28)
            uboBuffer.putFloat(edits.printProcessDepth)              // processDepth (offset 32)
            uboBuffer.putFloat(if (edits.lensCorrectionEnabled) 0.35f else 0.0f) // lensCorrection (offset 36)
            uboBuffer.putFloat(0.0f)                                 // focusPeaking (offset 40)
            uboBuffer.putFloat(zoomScale)                            // loupeZoom (offset 44)
        }
        uboBuffer.flip()
    }

    fun release() {
        if (textureId != 0) {
            GLES30.glDeleteTextures(1, intArrayOf(textureId), 0)
            textureId = 0
        }
        if (uboId != 0) {
            GLES30.glDeleteBuffers(1, intArrayOf(uboId), 0)
            uboId = 0
        }
        if (programId != 0) {
            GLES30.glDeleteProgram(programId)
            programId = 0
        }
    }
}
