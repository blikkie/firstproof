package photo.firstproof.camera.core.darkroom

import android.content.Context
import android.graphics.Bitmap
import android.opengl.GLES30
import android.opengl.GLSurfaceView
import android.opengl.GLUtils
import android.util.Log
import uniffi.firstproof_core.RawPreviewRecord
import uniffi.firstproof_engine.EditSettings
import uniffi.firstproof_engine.ToneCurvesRecord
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
 * substrates, and AgX filmic tone mapping in Linear Rec.2020 at sub-millisecond latencies
 * directly over 16-bit half-float RGBA16F textures.
 */
class DarkroomGlRenderer(private val context: Context) : GLSurfaceView.Renderer {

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

    // UBO 368-byte direct memory buffer matching std140 layout
    private val uboBuffer = ByteBuffer.allocateDirect(DarkroomShader.SHADER_UNIFORM_SIZE_BYTES)
        .order(ByteOrder.nativeOrder())

    // Dynamic quad geometry: triangle strip (X, Y, U, V)
    // Vertices order: TL (-1, 1), TR (1, 1), BL (-1, -1), BR (1, -1)
    private val vertexData = floatArrayOf(
        -1.0f,  1.0f, 0.0f, 0.0f,
         1.0f,  1.0f, 1.0f, 0.0f,
        -1.0f, -1.0f, 0.0f, 1.0f,
         1.0f, -1.0f, 1.0f, 1.0f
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
    private var isLinearRaw = false
    private var asShotTemperature = 5500.0f
    private var asShotTint = 0.0f

    @Volatile
    var zoomScale = 1.0f

    @Volatile
    var panX = 0.0f

    @Volatile
    var panY = 0.0f

    @Volatile
    var isShowingOriginal: Boolean = false
        private set

    private sealed class PendingImage {
        data class Raw(val record: RawPreviewRecord) : PendingImage()
        data class Srgb(val bitmap: Bitmap) : PendingImage()
    }

    private val curveMasterBuffer = ByteBuffer.allocateDirect(ToneCurveLutPacker.LUT_SIZE * 4)
        .order(ByteOrder.nativeOrder())
    private val curveRgbBuffer = ByteBuffer.allocateDirect(ToneCurveLutPacker.LUT_SIZE * 4)
        .order(ByteOrder.nativeOrder())

    private val lock = Any()
    private var pendingImage: PendingImage? = null
    private var currentLoadedRecord: RawPreviewRecord? = null
    private var currentLoadedBitmap: Bitmap? = null
    private var hasUploadedTexture = false
    private var currentEdits: EditSettings? = null
    @Volatile
    private var needsUniformUpdate = true
    private var clippingOverlayActive = false
    private var lastEvaluatedCurves: ToneCurvesRecord? = null
    private var currentMasterLutBytes: ByteArray? = null
    private var currentRgbLutBytes: ByteArray? = null
    private var hasMasterCurve = false
    private var hasRgbCurves = false
    private var needsCurveLutUpload = false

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
            val sizeBuf = IntArray(1)
            GLES30.glGetActiveUniformBlockiv(programId, blockIndex, GLES30.GL_UNIFORM_BLOCK_DATA_SIZE, sizeBuf, 0)
            Log.i(tag, "UBO block ${DarkroomShader.SHADER_UNIFORM_BLOCK_NAME} index: $blockIndex, size: ${sizeBuf[0]} bytes (expected ${DarkroomShader.SHADER_UNIFORM_SIZE_BYTES})")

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

        // Reset texture upload tracking so context loss forces re-upload
        synchronized(lock) {
            hasUploadedTexture = false
            if (currentLoadedRecord != null) {
                pendingImage = PendingImage.Raw(currentLoadedRecord!!)
            } else if (currentLoadedBitmap != null) {
                pendingImage = PendingImage.Srgb(currentLoadedBitmap!!)
            }
            if (currentMasterLutBytes != null || currentRgbLutBytes != null) {
                needsCurveLutUpload = true
            }
            needsUniformUpdate = true
        }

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

        // Upload any pending photo texture (Linear Rec.2020 RGBA16F or sRGB Bitmap)
        var imageToUpload: PendingImage? = null
        synchronized(lock) {
            if (pendingImage != null) {
                imageToUpload = pendingImage
                pendingImage = null
            }
        }

        val toUpload = imageToUpload
        if (toUpload != null) {
            when (toUpload) {
                is PendingImage.Raw -> {
                    val record = toUpload.record
                    texWidth = maxOf(record.width.toInt(), 1)
                    texHeight = maxOf(record.height.toInt(), 1)
                    isLinearRaw = true
                    asShotTemperature = record.asShotTemperature ?: 5500.0f
                    asShotTint = record.asShotTint ?: 0.0f

                    val directBuf = ByteBuffer.allocateDirect(record.data.size)
                        .order(ByteOrder.nativeOrder())
                        .apply {
                            put(record.data)
                            position(0)
                        }

                    GLES30.glActiveTexture(GLES30.GL_TEXTURE0)
                    GLES30.glBindTexture(GLES30.GL_TEXTURE_2D, textureId)
                    GLES30.glTexImage2D(
                        GLES30.GL_TEXTURE_2D,
                        0,
                        GLES30.GL_RGBA16F,
                        texWidth,
                        texHeight,
                        0,
                        GLES30.GL_RGBA,
                        GLES30.GL_HALF_FLOAT,
                        directBuf
                    )
                    GLES30.glTexParameteri(GLES30.GL_TEXTURE_2D, GLES30.GL_TEXTURE_MIN_FILTER, GLES30.GL_LINEAR)
                    GLES30.glTexParameteri(GLES30.GL_TEXTURE_2D, GLES30.GL_TEXTURE_MAG_FILTER, GLES30.GL_LINEAR)
                    GLES30.glTexParameteri(GLES30.GL_TEXTURE_2D, GLES30.GL_TEXTURE_WRAP_S, GLES30.GL_CLAMP_TO_EDGE)
                    GLES30.glTexParameteri(GLES30.GL_TEXTURE_2D, GLES30.GL_TEXTURE_WRAP_T, GLES30.GL_CLAMP_TO_EDGE)
                    hasUploadedTexture = true
                    synchronized(lock) {
                        needsUniformUpdate = true
                    }
                }
                is PendingImage.Srgb -> {
                    val bmp = toUpload.bitmap
                    if (!bmp.isRecycled) {
                        texWidth = maxOf(bmp.width, 1)
                        texHeight = maxOf(bmp.height, 1)
                        isLinearRaw = false
                        asShotTemperature = 5500.0f
                        asShotTint = 0.0f

                        GLES30.glActiveTexture(GLES30.GL_TEXTURE0)
                        GLES30.glBindTexture(GLES30.GL_TEXTURE_2D, textureId)
                        GLUtils.texImage2D(GLES30.GL_TEXTURE_2D, 0, bmp, 0)
                        GLES30.glTexParameteri(GLES30.GL_TEXTURE_2D, GLES30.GL_TEXTURE_MIN_FILTER, GLES30.GL_LINEAR)
                        GLES30.glTexParameteri(GLES30.GL_TEXTURE_2D, GLES30.GL_TEXTURE_MAG_FILTER, GLES30.GL_LINEAR)
                        GLES30.glTexParameteri(GLES30.GL_TEXTURE_2D, GLES30.GL_TEXTURE_WRAP_S, GLES30.GL_CLAMP_TO_EDGE)
                        GLES30.glTexParameteri(GLES30.GL_TEXTURE_2D, GLES30.GL_TEXTURE_WRAP_T, GLES30.GL_CLAMP_TO_EDGE)
                        hasUploadedTexture = true
                        synchronized(lock) {
                            needsUniformUpdate = true
                        }
                    }
                }
            }
        }

        if (!hasUploadedTexture) {
            return
        }

        GLES30.glUseProgram(programId)

        // Atomically snapshot edits, curve LUTs, dirty flags, and viewport overlay toggles together
        val edits: EditSettings?
        val shouldUpdateUniforms: Boolean
        val showOriginal: Boolean
        val clippingActive: Boolean
        val masterCurveActive: Boolean
        val rgbCurvesActive: Boolean
        val shouldUploadCurves: Boolean
        val masterBytes: ByteArray?
        val rgbBytes: ByteArray?
        synchronized(lock) {
            edits = currentEdits
            shouldUpdateUniforms = needsUniformUpdate
            showOriginal = isShowingOriginal
            clippingActive = clippingOverlayActive
            masterCurveActive = hasMasterCurve
            rgbCurvesActive = hasRgbCurves
            shouldUploadCurves = needsCurveLutUpload
            masterBytes = if (shouldUploadCurves) currentMasterLutBytes else null
            rgbBytes = if (shouldUploadCurves) currentRgbLutBytes else null
            needsUniformUpdate = false
            needsCurveLutUpload = false
        }

        if (shouldUploadCurves) {
            uploadCurveTextures(masterBytes, rgbBytes)
        }

        if (uboId != 0) {
            GLES30.glBindBuffer(GLES30.GL_UNIFORM_BUFFER, uboId)
            if (shouldUpdateUniforms) {
                val active = edits ?: photo.firstproof.camera.core.capture.DefaultEditSettings.create()
                packUniforms(
                    edits = active,
                    showOriginal = showOriginal,
                    clippingActive = clippingActive,
                    hasMasterCurve = masterCurveActive,
                    hasRgbCurves = rgbCurvesActive
                )
                GLES30.glBufferSubData(GLES30.GL_UNIFORM_BUFFER, 0, DarkroomShader.SHADER_UNIFORM_SIZE_BYTES, uboBuffer)
            }
            GLES30.glBindBufferBase(GLES30.GL_UNIFORM_BUFFER, 0, uboId)
        }

        val rotation = edits?.rotation ?: 0
        val flipH = edits?.flipHorizontal == true
        val flipV = edits?.flipVertical == true

        // Update quad UV coordinates incorporating rotation and flip
        val uvs = DarkroomGeometry.calculateQuadUVs(
            rotationDegrees = rotation,
            flipHorizontal = flipH,
            flipVertical = flipV
        )
        vertexData[0] = -1.0f; vertexData[1] =  1.0f; vertexData[2] = uvs.tlX; vertexData[3] = uvs.tlY
        vertexData[4] =  1.0f; vertexData[5] =  1.0f; vertexData[6] = uvs.trX; vertexData[7] = uvs.trY
        vertexData[8] = -1.0f; vertexData[9] = -1.0f; vertexData[10] = uvs.blX; vertexData[11] = uvs.blY
        vertexData[12] = 1.0f; vertexData[13] = -1.0f; vertexData[14] = uvs.brX; vertexData[15] = uvs.brY
        vertexBuffer.position(0)
        vertexBuffer.put(vertexData)
        vertexBuffer.position(0)

        // Compute aspect-ratio fit scale factors matching Swift and WebGL
        val (fitScaleX, fitScaleY) = DarkroomGeometry.computeFitScale(
            viewWidth = viewWidth,
            viewHeight = viewHeight,
            texWidth = texWidth,
            texHeight = texHeight,
            rotation = rotation,
            cropLeft = edits?.cropLeft ?: 0.0f,
            cropTop = edits?.cropTop ?: 0.0f,
            cropRight = edits?.cropRight ?: 1.0f,
            cropBottom = edits?.cropBottom ?: 1.0f,
            cropModeActive = false
        )

        // Clamp pan offsets so photo quad does not pan completely off-screen in NDC coordinates
        val effW = fitScaleX * zoomScale
        val effH = fitScaleY * zoomScale
        val maxPanX = maxOf(0.0f, effW - 1.0f)
        val maxPanY = maxOf(0.0f, effH - 1.0f)

        val rawNdcPanX = (panX / (viewWidth * 0.5f))
        val rawNdcPanY = (-panY / (viewHeight * 0.5f))
        val ndcPanX = rawNdcPanX.coerceIn(-maxPanX, maxPanX)
        val ndcPanY = rawNdcPanY.coerceIn(-maxPanY, maxPanY)

        // Vertex uniforms
        if (uFitScaleLoc != -1) GLES30.glUniform2f(uFitScaleLoc, fitScaleX, fitScaleY)
        if (uZoomScaleLoc != -1) GLES30.glUniform1f(uZoomScaleLoc, zoomScale)
        if (uPanOffsetLoc != -1) GLES30.glUniform2f(uPanOffsetLoc, ndcPanX, ndcPanY)
        // Flips are already applied in calculateQuadUVs; pass identity to vertex shader
        if (uFlipLoc != -1) GLES30.glUniform2f(uFlipLoc, 0.0f, 0.0f)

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

        // Draw quad with dynamic UVs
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
     * Uploads a Linear Rec.2020 binned RAW preview record (RGBA16F) into the GPU texture cache.
     */
    fun loadRawPreview(record: RawPreviewRecord) {
        synchronized(lock) {
            if (currentLoadedRecord === record && pendingImage == null && hasUploadedTexture) {
                return
            }
            pendingImage = PendingImage.Raw(record)
            currentLoadedRecord = record
            currentLoadedBitmap = null
            hasUploadedTexture = false
        }
        viewCallback?.requestRender()
    }

    /**
     * Uploads a standard sRGB photo bitmap into the GPU texture cache.
     */
    fun loadBitmap(bitmap: Bitmap) {
        synchronized(lock) {
            if (currentLoadedBitmap === bitmap && pendingImage == null && hasUploadedTexture) {
                return
            }
            pendingImage = PendingImage.Srgb(bitmap)
            currentLoadedBitmap = bitmap
            currentLoadedRecord = null
            hasUploadedTexture = false
        }
        viewCallback?.requestRender()
    }

    /**
     * Clears any active or pending photo texture, leaving the viewport cleared to darkroom neutral background.
     */
    fun clearTexture() {
        synchronized(lock) {
            pendingImage = null
            currentLoadedRecord = null
            currentLoadedBitmap = null
            hasUploadedTexture = false
            currentEdits = null
            isShowingOriginal = false
            lastEvaluatedCurves = null
            currentMasterLutBytes = null
            currentRgbLutBytes = null
            hasMasterCurve = false
            hasRgbCurves = false
            needsCurveLutUpload = false
            needsUniformUpdate = true
        }
        viewCallback?.requestRender()
    }

    /**
     * Updates active develop adjustments (Exposure, Contrast, Emulsion, Print Media, Tone Curves, etc.).
     * Evaluates monotone cubic spline LUTs only when [EditSettings.curves] changes and triggers a 60 FPS GPU redraw.
     */
    fun updateEdits(edits: EditSettings) {
        synchronized(lock) {
            currentEdits = edits
            if (edits.curves != lastEvaluatedCurves) {
                val packed = ToneCurveLutPacker.packLuts(edits.curves)
                lastEvaluatedCurves = edits.curves
                currentMasterLutBytes = packed.masterRgba
                currentRgbLutBytes = packed.rgbRgba
                hasMasterCurve = packed.hasMasterCurve
                hasRgbCurves = packed.hasRgbCurves
                needsCurveLutUpload = true
            }
            needsUniformUpdate = true
        }
        viewCallback?.requestRender()
    }

    /**
     * Enables or disables before/after original peek on the canonical darkroom shader.
     */
    fun setShowOriginal(showOriginal: Boolean) {
        synchronized(lock) {
            isShowingOriginal = showOriginal
            needsUniformUpdate = true
        }
        viewCallback?.requestRender()
    }

    /**
     * Enables or disables highlight/shadow clipping zebra overlays on the canonical darkroom shader.
     */
    fun setClippingOverlayActive(active: Boolean) {
        synchronized(lock) {
            if (clippingOverlayActive == active) return
            clippingOverlayActive = active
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

    private fun uploadCurveTextures(masterBytes: ByteArray?, rgbBytes: ByteArray?) {
        if (masterBytes != null && curveMasterTex != 0) {
            curveMasterBuffer.clear()
            curveMasterBuffer.put(masterBytes, 0, minOf(masterBytes.size, curveMasterBuffer.capacity()))
            curveMasterBuffer.position(0)
            GLES30.glActiveTexture(GLES30.GL_TEXTURE2)
            GLES30.glBindTexture(GLES30.GL_TEXTURE_2D, curveMasterTex)
            GLES30.glTexImage2D(
                GLES30.GL_TEXTURE_2D,
                0,
                GLES30.GL_RGBA,
                ToneCurveLutPacker.LUT_SIZE,
                1,
                0,
                GLES30.GL_RGBA,
                GLES30.GL_UNSIGNED_BYTE,
                curveMasterBuffer
            )
            GLES30.glTexParameteri(GLES30.GL_TEXTURE_2D, GLES30.GL_TEXTURE_WRAP_S, GLES30.GL_CLAMP_TO_EDGE)
            GLES30.glTexParameteri(GLES30.GL_TEXTURE_2D, GLES30.GL_TEXTURE_WRAP_T, GLES30.GL_CLAMP_TO_EDGE)
            GLES30.glTexParameteri(GLES30.GL_TEXTURE_2D, GLES30.GL_TEXTURE_MIN_FILTER, GLES30.GL_LINEAR)
            GLES30.glTexParameteri(GLES30.GL_TEXTURE_2D, GLES30.GL_TEXTURE_MAG_FILTER, GLES30.GL_LINEAR)
        }
        if (rgbBytes != null && curveRgbTex != 0) {
            curveRgbBuffer.clear()
            curveRgbBuffer.put(rgbBytes, 0, minOf(rgbBytes.size, curveRgbBuffer.capacity()))
            curveRgbBuffer.position(0)
            GLES30.glActiveTexture(GLES30.GL_TEXTURE3)
            GLES30.glBindTexture(GLES30.GL_TEXTURE_2D, curveRgbTex)
            GLES30.glTexImage2D(
                GLES30.GL_TEXTURE_2D,
                0,
                GLES30.GL_RGBA,
                ToneCurveLutPacker.LUT_SIZE,
                1,
                0,
                GLES30.GL_RGBA,
                GLES30.GL_UNSIGNED_BYTE,
                curveRgbBuffer
            )
            GLES30.glTexParameteri(GLES30.GL_TEXTURE_2D, GLES30.GL_TEXTURE_WRAP_S, GLES30.GL_CLAMP_TO_EDGE)
            GLES30.glTexParameteri(GLES30.GL_TEXTURE_2D, GLES30.GL_TEXTURE_WRAP_T, GLES30.GL_CLAMP_TO_EDGE)
            GLES30.glTexParameteri(GLES30.GL_TEXTURE_2D, GLES30.GL_TEXTURE_MIN_FILTER, GLES30.GL_LINEAR)
            GLES30.glTexParameteri(GLES30.GL_TEXTURE_2D, GLES30.GL_TEXTURE_MAG_FILTER, GLES30.GL_LINEAR)
        }
    }

    /**
     * Packs the 368-byte UBO buffer matching the canonical WGSL ShaderUniforms struct.
     */
    private fun packUniforms(
        edits: EditSettings,
        showOriginal: Boolean,
        clippingActive: Boolean,
        hasMasterCurve: Boolean,
        hasRgbCurves: Boolean
    ) {
        DarkroomUniformPacker.pack(
            buffer = uboBuffer,
            edits = edits,
            texWidth = texWidth,
            texHeight = texHeight,
            isOriginal = showOriginal,
            isLinearRaw = isLinearRaw,
            isIntermediate = false,
            hasMasterCurve = hasMasterCurve,
            hasRgbCurves = hasRgbCurves,
            clippingOverlayActive = clippingActive,
            asShotTemperature = asShotTemperature,
            asShotTint = asShotTint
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
