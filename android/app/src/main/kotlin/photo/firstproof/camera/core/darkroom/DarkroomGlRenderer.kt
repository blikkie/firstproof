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
class DarkroomGlRenderer(private val context: android.content.Context) : GLSurfaceView.Renderer {

    private val tag = "DarkroomGlRenderer"

    private var programId = 0
    private var textureId = 0
    private var lut3dTex = 0
    private var curveMasterTex = 0
    private var curveRgbTex = 0
    private var gainMapTex = 0
    private var proofLutTex = 0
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
        -1.0f, 1.0f, 0.0f, 0.0f,
        1.0f, 1.0f, 1.0f, 0.0f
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

    @Volatile
    var zoomScale = 1.0f

    @Volatile
    var panX = 0.0f

    @Volatile
    var panY = 0.0f

    @Volatile
    var isShowingOriginal = false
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
        programId = DarkroomShader.createProgram(context)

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
            GLES30.glBufferData(
                GLES30.GL_UNIFORM_BUFFER,
                DarkroomShader.SHADER_UNIFORM_SIZE_BYTES,
                null,
                GLES30.GL_DYNAMIC_DRAW
            )
            GLES30.glBindBufferBase(GLES30.GL_UNIFORM_BUFFER, 0, uboId)
        } else {
            Log.w(tag, "Uniform block ${DarkroomShader.SHADER_UNIFORM_BLOCK_NAME} not found")
        }

        // Generate texture handles for all 6 pipeline bindings
        val textures = IntArray(6)
        GLES30.glGenTextures(6, textures, 0)
        textureId = textures[0]
        lut3dTex = textures[1]
        curveMasterTex = textures[2]
        curveRgbTex = textures[3]
        gainMapTex = textures[4]
        proofLutTex = textures[5]

        GLES30.glUseProgram(programId)

        // Bind all 6 canonical samplers to their respective texture units
        val samplers = listOf(
            DarkroomShader.SAMPLER_TEXTURE to 0,
            DarkroomShader.SAMPLER_LUT3D to 1,
            DarkroomShader.SAMPLER_CURVE_MASTER to 2,
            DarkroomShader.SAMPLER_CURVE_RGB to 3,
            DarkroomShader.SAMPLER_GAIN_MAP to 4,
            DarkroomShader.SAMPLER_PROOF_LUT to 5
        )
        for ((name, unit) in samplers) {
            val loc = GLES30.glGetUniformLocation(programId, name)
            if (loc != -1) {
                GLES30.glUniform1i(loc, unit)
            } else {
                Log.w(tag, "Sampler uniform $name not found in program")
            }
        }

        // Initialize Unit 0: Main Image (1x1 neutral dark placeholder)
        val defaultPixel = ByteBuffer.allocateDirect(4).apply {
            put(13.toByte()); put(15.toByte()); put(20.toByte()); put(255.toByte())
            position(0)
        }
        GLES30.glActiveTexture(GLES30.GL_TEXTURE0)
        GLES30.glBindTexture(GLES30.GL_TEXTURE_2D, textureId)
        GLES30.glTexImage2D(GLES30.GL_TEXTURE_2D, 0, GLES30.GL_RGBA, 1, 1, 0, GLES30.GL_RGBA, GLES30.GL_UNSIGNED_BYTE, defaultPixel)
        GLES30.glTexParameteri(GLES30.GL_TEXTURE_2D, GLES30.GL_TEXTURE_MIN_FILTER, GLES30.GL_LINEAR)
        GLES30.glTexParameteri(GLES30.GL_TEXTURE_2D, GLES30.GL_TEXTURE_MAG_FILTER, GLES30.GL_LINEAR)
        GLES30.glTexParameteri(GLES30.GL_TEXTURE_2D, GLES30.GL_TEXTURE_WRAP_S, GLES30.GL_CLAMP_TO_EDGE)
        GLES30.glTexParameteri(GLES30.GL_TEXTURE_2D, GLES30.GL_TEXTURE_WRAP_T, GLES30.GL_CLAMP_TO_EDGE)

        // Initialize Unit 1: 3D Color LUT (2x2x2 identity LUT)
        val lut3dData = ByteBuffer.allocateDirect(2 * 2 * 2 * 4).apply {
            for (z in 0..1) {
                for (y in 0..1) {
                    for (x in 0..1) {
                        put((x * 255).toByte())
                        put((y * 255).toByte())
                        put((z * 255).toByte())
                        put(255.toByte())
                    }
                }
            }
            position(0)
        }
        GLES30.glActiveTexture(GLES30.GL_TEXTURE1)
        GLES30.glBindTexture(GLES30.GL_TEXTURE_3D, lut3dTex)
        GLES30.glTexImage3D(GLES30.GL_TEXTURE_3D, 0, GLES30.GL_RGBA, 2, 2, 2, 0, GLES30.GL_RGBA, GLES30.GL_UNSIGNED_BYTE, lut3dData)
        GLES30.glTexParameteri(GLES30.GL_TEXTURE_3D, GLES30.GL_TEXTURE_WRAP_S, GLES30.GL_CLAMP_TO_EDGE)
        GLES30.glTexParameteri(GLES30.GL_TEXTURE_3D, GLES30.GL_TEXTURE_WRAP_T, GLES30.GL_CLAMP_TO_EDGE)
        GLES30.glTexParameteri(GLES30.GL_TEXTURE_3D, GLES30.GL_TEXTURE_WRAP_R, GLES30.GL_CLAMP_TO_EDGE)
        GLES30.glTexParameteri(GLES30.GL_TEXTURE_3D, GLES30.GL_TEXTURE_MIN_FILTER, GLES30.GL_LINEAR)
        GLES30.glTexParameteri(GLES30.GL_TEXTURE_3D, GLES30.GL_TEXTURE_MAG_FILTER, GLES30.GL_LINEAR)

        // Initialize Unit 2 & 3: Master & RGB Tone Curves (256x1 identity ramps)
        val identityRamp = ByteBuffer.allocateDirect(256 * 4).apply {
            for (i in 0..255) {
                put(i.toByte())
                put(i.toByte())
                put(i.toByte())
                put(255.toByte())
            }
            position(0)
        }
        GLES30.glActiveTexture(GLES30.GL_TEXTURE2)
        GLES30.glBindTexture(GLES30.GL_TEXTURE_2D, curveMasterTex)
        GLES30.glTexImage2D(GLES30.GL_TEXTURE_2D, 0, GLES30.GL_RGBA, 256, 1, 0, GLES30.GL_RGBA, GLES30.GL_UNSIGNED_BYTE, identityRamp)
        GLES30.glTexParameteri(GLES30.GL_TEXTURE_2D, GLES30.GL_TEXTURE_WRAP_S, GLES30.GL_CLAMP_TO_EDGE)
        GLES30.glTexParameteri(GLES30.GL_TEXTURE_2D, GLES30.GL_TEXTURE_WRAP_T, GLES30.GL_CLAMP_TO_EDGE)
        GLES30.glTexParameteri(GLES30.GL_TEXTURE_2D, GLES30.GL_TEXTURE_MIN_FILTER, GLES30.GL_LINEAR)
        GLES30.glTexParameteri(GLES30.GL_TEXTURE_2D, GLES30.GL_TEXTURE_MAG_FILTER, GLES30.GL_LINEAR)

        identityRamp.position(0)
        GLES30.glActiveTexture(GLES30.GL_TEXTURE3)
        GLES30.glBindTexture(GLES30.GL_TEXTURE_2D, curveRgbTex)
        GLES30.glTexImage2D(GLES30.GL_TEXTURE_2D, 0, GLES30.GL_RGBA, 256, 1, 0, GLES30.GL_RGBA, GLES30.GL_UNSIGNED_BYTE, identityRamp)
        GLES30.glTexParameteri(GLES30.GL_TEXTURE_2D, GLES30.GL_TEXTURE_WRAP_S, GLES30.GL_CLAMP_TO_EDGE)
        GLES30.glTexParameteri(GLES30.GL_TEXTURE_2D, GLES30.GL_TEXTURE_WRAP_T, GLES30.GL_CLAMP_TO_EDGE)
        GLES30.glTexParameteri(GLES30.GL_TEXTURE_2D, GLES30.GL_TEXTURE_MIN_FILTER, GLES30.GL_LINEAR)
        GLES30.glTexParameteri(GLES30.GL_TEXTURE_2D, GLES30.GL_TEXTURE_MAG_FILTER, GLES30.GL_LINEAR)

        // Initialize Unit 4: Gain Map (1x1 black)
        val blackPixel = ByteBuffer.allocateDirect(4).apply {
            put(0.toByte()); put(0.toByte()); put(0.toByte()); put(255.toByte())
            position(0)
        }
        GLES30.glActiveTexture(GLES30.GL_TEXTURE4)
        GLES30.glBindTexture(GLES30.GL_TEXTURE_2D, gainMapTex)
        GLES30.glTexImage2D(GLES30.GL_TEXTURE_2D, 0, GLES30.GL_RGBA, 1, 1, 0, GLES30.GL_RGBA, GLES30.GL_UNSIGNED_BYTE, blackPixel)
        GLES30.glTexParameteri(GLES30.GL_TEXTURE_2D, GLES30.GL_TEXTURE_WRAP_S, GLES30.GL_CLAMP_TO_EDGE)
        GLES30.glTexParameteri(GLES30.GL_TEXTURE_2D, GLES30.GL_TEXTURE_WRAP_T, GLES30.GL_CLAMP_TO_EDGE)
        GLES30.glTexParameteri(GLES30.GL_TEXTURE_2D, GLES30.GL_TEXTURE_MIN_FILTER, GLES30.GL_NEAREST)
        GLES30.glTexParameteri(GLES30.GL_TEXTURE_2D, GLES30.GL_TEXTURE_MAG_FILTER, GLES30.GL_NEAREST)

        // Initialize Unit 5: Soft Proof LUT (2x2x2 identity 3D LUT)
        val proofLutData = ByteBuffer.allocateDirect(2 * 2 * 2 * 4).apply {
            val bytes = byteArrayOf(
                0, 0, 0, 255.toByte(),
                255.toByte(), 0, 0, 255.toByte(),
                0, 255.toByte(), 0, 255.toByte(),
                255.toByte(), 255.toByte(), 0, 255.toByte(),
                0, 0, 255.toByte(), 255.toByte(),
                255.toByte(), 0, 255.toByte(), 255.toByte(),
                0, 255.toByte(), 255.toByte(), 255.toByte(),
                255.toByte(), 255.toByte(), 255.toByte(), 255.toByte()
            )
            put(bytes)
            position(0)
        }
        GLES30.glActiveTexture(GLES30.GL_TEXTURE5)
        GLES30.glBindTexture(GLES30.GL_TEXTURE_3D, proofLutTex)
        GLES30.glTexImage3D(GLES30.GL_TEXTURE_3D, 0, GLES30.GL_RGBA, 2, 2, 2, 0, GLES30.GL_RGBA, GLES30.GL_UNSIGNED_BYTE, proofLutData)
        GLES30.glTexParameteri(GLES30.GL_TEXTURE_3D, GLES30.GL_TEXTURE_WRAP_S, GLES30.GL_CLAMP_TO_EDGE)
        GLES30.glTexParameteri(GLES30.GL_TEXTURE_3D, GLES30.GL_TEXTURE_WRAP_T, GLES30.GL_CLAMP_TO_EDGE)
        GLES30.glTexParameteri(GLES30.GL_TEXTURE_3D, GLES30.GL_TEXTURE_WRAP_R, GLES30.GL_CLAMP_TO_EDGE)
        GLES30.glTexParameteri(GLES30.GL_TEXTURE_3D, GLES30.GL_TEXTURE_MIN_FILTER, GLES30.GL_LINEAR)
        GLES30.glTexParameteri(GLES30.GL_TEXTURE_3D, GLES30.GL_TEXTURE_MAG_FILTER, GLES30.GL_LINEAR)

        checkGlError("onSurfaceCreated")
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
            if (needsUniformUpdate) {
                val active = edits ?: photo.firstproof.camera.core.capture.DefaultEditSettings.create()
                packUniforms(active)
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

        // Bind all 6 canonical textures to their units before drawing
        GLES30.glActiveTexture(GLES30.GL_TEXTURE0)
        GLES30.glBindTexture(GLES30.GL_TEXTURE_2D, textureId)

        GLES30.glActiveTexture(GLES30.GL_TEXTURE1)
        GLES30.glBindTexture(GLES30.GL_TEXTURE_3D, lut3dTex)

        GLES30.glActiveTexture(GLES30.GL_TEXTURE2)
        GLES30.glBindTexture(GLES30.GL_TEXTURE_2D, curveMasterTex)

        GLES30.glActiveTexture(GLES30.GL_TEXTURE3)
        GLES30.glBindTexture(GLES30.GL_TEXTURE_2D, curveRgbTex)

        GLES30.glActiveTexture(GLES30.GL_TEXTURE4)
        GLES30.glBindTexture(GLES30.GL_TEXTURE_2D, gainMapTex)

        GLES30.glActiveTexture(GLES30.GL_TEXTURE5)
        GLES30.glBindTexture(GLES30.GL_TEXTURE_3D, proofLutTex)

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

        checkGlError("glDrawArrays")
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
        DarkroomUniformPacker.pack(
            buffer = uboBuffer,
            edits = edits,
            texWidth = texWidth,
            texHeight = texHeight,
            isOriginal = isShowingOriginal,
            isLinearRaw = false,
            isIntermediate = false
        )
    }

    private fun checkGlError(op: String) {
        val error = GLES30.glGetError()
        if (error != GLES30.GL_NO_ERROR) {
            Log.e(tag, "GLES Error after $op: 0x${Integer.toHexString(error)} ($error)")
        }
    }

    fun release() {
        val textures = intArrayOf(textureId, lut3dTex, curveMasterTex, curveRgbTex, gainMapTex, proofLutTex)
        GLES30.glDeleteTextures(textures.size, textures, 0)
        textureId = 0
        lut3dTex = 0
        curveMasterTex = 0
        curveRgbTex = 0
        gainMapTex = 0
        proofLutTex = 0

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
