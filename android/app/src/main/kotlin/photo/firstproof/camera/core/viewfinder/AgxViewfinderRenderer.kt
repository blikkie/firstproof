package photo.firstproof.camera.core.viewfinder

import android.graphics.SurfaceTexture
import android.opengl.GLES11Ext
import android.opengl.GLES30
import android.opengl.GLSurfaceView
import android.opengl.Matrix
import android.util.Log
import android.view.Surface
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.nio.FloatBuffer
import javax.microedition.khronos.egl.EGLConfig
import javax.microedition.khronos.opengles.GL10

/**
 * High-performance OpenGL ES 3.0 renderer managing camera preview frame delivery
 * and real-time photochemical film stock / AgX filmic tone mapping evaluation.
 */
class AgxViewfinderRenderer(
    private val onSurfaceReady: (Surface, SurfaceTexture) -> Unit
) : GLSurfaceView.Renderer, SurfaceTexture.OnFrameAvailableListener {

    private val tag = "AgxViewfinderRenderer"

    private var programId = 0
    private var textureId = 0
    private var surfaceTexture: SurfaceTexture? = null
    private var cameraSurface: Surface? = null

    // Uniform locations & UBO
    private var uTexMatrixLoc = -1
    private var uTextureLoc = -1
    private var uboId = 0
    private val uboBuffer = ByteBuffer.allocateDirect(ViewfinderShader.SHADER_UNIFORM_SIZE_BYTES)
        .order(ByteOrder.nativeOrder())

    // Quad vertex geometry (Full-screen triangle strip)
    private val vertexData = floatArrayOf(
        // X,     Y,    U,    V
        -1.0f, -1.0f, 0.0f, 0.0f,
         1.0f, -1.0f, 1.0f, 0.0f,
        -1.0f,  1.0f, 0.0f, 1.0f,
         1.0f,  1.0f, 1.0f, 1.0f,
    )
    private val vertexBuffer: FloatBuffer = ByteBuffer.allocateDirect(vertexData.size * 4)
        .order(ByteOrder.nativeOrder())
        .asFloatBuffer()
        .apply {
            put(vertexData)
            position(0)
        }

    private val texMatrix = FloatArray(16).apply { Matrix.setIdentityM(this, 0) }
    private val finalTexMatrix = FloatArray(16).apply { Matrix.setIdentityM(this, 0) }
    private val rotMatrix = FloatArray(16).apply { Matrix.setIdentityM(this, 0) }
    private val frameLock = Any()
    private var updateSurface = false

    // Current pipeline parameters (thread-safe copy)
    @Volatile var displayRotation = -1
    @Volatile var exposureEv = 0.0f
    @Volatile var contrastGain = 1.0f
    @Volatile var agxMode = 1 // 1 = AgxFilmic, 2 = AgxVivid
    @Volatile var emulsion = 0 // 0 = None (AgX Clean Sensor)
    @Volatile var pushPullEv = 0.0f
    @Volatile var printMedia = 0 // 0 = None (Pure AgX Direct)
    @Volatile var enlargerFilter = 0 // 0 = Neutral
    @Volatile var paperGrade = 0.0f
    @Volatile var processDepth = 100.0f
    @Volatile var lensCorrection = 0.35f
    @Volatile var focusPeaking = 0.0f // 0.0f = off, 1.0f = on
    @Volatile var loupeZoom = 1.0f    // 1.0f = 1x (normal), 2.0f = 2x split-prism loupe

    var viewCallback: GLSurfaceView? = null

    override fun onSurfaceCreated(gl: GL10?, config: EGLConfig?) {
        programId = ViewfinderShader.createProgram(
            ViewfinderShader.VERTEX_SHADER_SOURCE,
            ViewfinderShader.FRAGMENT_SHADER_SOURCE
        )

        if (programId == 0) {
            Log.e(tag, "Failed to compile ViewfinderShader program")
            return
        }

        uTexMatrixLoc = GLES30.glGetUniformLocation(programId, "uTexMatrix")
        uTextureLoc = GLES30.glGetUniformLocation(programId, "uTexture")

        // Bind Uniform Buffer Object (UBO) for ViewfinderUniforms
        val blockIndex = GLES30.glGetUniformBlockIndex(programId, ViewfinderShader.SHADER_UNIFORM_BLOCK_NAME)
        if (blockIndex != -1) {
            GLES30.glUniformBlockBinding(programId, blockIndex, 0)
            val ubos = IntArray(1)
            GLES30.glGenBuffers(1, ubos, 0)
            uboId = ubos[0]
            GLES30.glBindBuffer(GLES30.GL_UNIFORM_BUFFER, uboId)
            GLES30.glBufferData(GLES30.GL_UNIFORM_BUFFER, ViewfinderShader.SHADER_UNIFORM_SIZE_BYTES, null, GLES30.GL_DYNAMIC_DRAW)
            GLES30.glBindBufferBase(GLES30.GL_UNIFORM_BUFFER, 0, uboId)
        }

        // Allocate OES external texture
        val textures = IntArray(1)
        GLES30.glGenTextures(1, textures, 0)
        textureId = textures[0]

        GLES30.glBindTexture(GLES11Ext.GL_TEXTURE_EXTERNAL_OES, textureId)
        GLES30.glTexParameteri(GLES11Ext.GL_TEXTURE_EXTERNAL_OES, GLES30.GL_TEXTURE_MIN_FILTER, GLES30.GL_LINEAR)
        GLES30.glTexParameteri(GLES11Ext.GL_TEXTURE_EXTERNAL_OES, GLES30.GL_TEXTURE_MAG_FILTER, GLES30.GL_LINEAR)
        GLES30.glTexParameteri(GLES11Ext.GL_TEXTURE_EXTERNAL_OES, GLES30.GL_TEXTURE_WRAP_S, GLES30.GL_CLAMP_TO_EDGE)
        GLES30.glTexParameteri(GLES11Ext.GL_TEXTURE_EXTERNAL_OES, GLES30.GL_TEXTURE_WRAP_T, GLES30.GL_CLAMP_TO_EDGE)

        // Create SurfaceTexture and pass surface to CameraService
        val st = SurfaceTexture(textureId)
        st.setOnFrameAvailableListener(this)
        surfaceTexture = st

        val surface = Surface(st)
        cameraSurface = surface
        onSurfaceReady(surface, st)
    }

    override fun onSurfaceChanged(gl: GL10?, width: Int, height: Int) {
        GLES30.glViewport(0, 0, width, height)
    }

    override fun onFrameAvailable(st: SurfaceTexture?) {
        synchronized(frameLock) {
            updateSurface = true
        }
        viewCallback?.requestRender()
    }

    override fun onDrawFrame(gl: GL10?) {
        synchronized(frameLock) {
            if (updateSurface) {
                surfaceTexture?.updateTexImage()
                surfaceTexture?.getTransformMatrix(texMatrix)
                updateSurface = false
            }
        }

        GLES30.glClearColor(0.07f, 0.07f, 0.07f, 1.0f)
        GLES30.glClear(GLES30.GL_COLOR_BUFFER_BIT)

        if (programId == 0) return

        GLES30.glUseProgram(programId)

        // Bind OES texture unit 0
        GLES30.glActiveTexture(GLES30.GL_TEXTURE0)
        GLES30.glBindTexture(GLES11Ext.GL_TEXTURE_EXTERNAL_OES, textureId)
        GLES30.glUniform1i(uTextureLoc, 0)

        // Compensate for display rotation so the 4:3 viewfinder stays upright in both landscape & portrait
        val currentDisplayRot = if (displayRotation != -1) {
            displayRotation
        } else {
            viewCallback?.display?.rotation ?: Surface.ROTATION_0
        }
        val rotDegrees = when (currentDisplayRot) {
            Surface.ROTATION_90 -> 270f
            Surface.ROTATION_180 -> 180f
            Surface.ROTATION_270 -> 90f
            else -> 0f
        }

        if (rotDegrees != 0f) {
            Matrix.setIdentityM(rotMatrix, 0)
            Matrix.translateM(rotMatrix, 0, 0.5f, 0.5f, 0.0f)
            Matrix.rotateM(rotMatrix, 0, rotDegrees, 0.0f, 0.0f, 1.0f)
            Matrix.translateM(rotMatrix, 0, -0.5f, -0.5f, 0.0f)
            Matrix.multiplyMM(finalTexMatrix, 0, texMatrix, 0, rotMatrix, 0)
        } else {
            System.arraycopy(texMatrix, 0, finalTexMatrix, 0, 16)
        }

        // Pass transform matrix
        GLES30.glUniformMatrix4fv(uTexMatrixLoc, 1, false, finalTexMatrix, 0)

        // Update Uniform Buffer Object (UBO)
        if (uboId != 0) {
            uboBuffer.clear()
            uboBuffer.putFloat(exposureEv)       // offset 0
            uboBuffer.putFloat(contrastGain)     // offset 4
            uboBuffer.putInt(agxMode)            // offset 8
            uboBuffer.putInt(emulsion)           // offset 12
            uboBuffer.putFloat(pushPullEv)       // offset 16
            uboBuffer.putInt(printMedia)         // offset 20
            uboBuffer.putInt(enlargerFilter)     // offset 24
            uboBuffer.putFloat(paperGrade)       // offset 28
            uboBuffer.putFloat(processDepth)     // offset 32
            uboBuffer.putFloat(lensCorrection)   // offset 36 (pad0: anamorphic de-squeeze)
            uboBuffer.putFloat(focusPeaking)     // offset 40 (focusPeaking)
            uboBuffer.putFloat(loupeZoom)        // offset 44 (loupeZoom)
            uboBuffer.flip()

            GLES30.glBindBuffer(GLES30.GL_UNIFORM_BUFFER, uboId)
            GLES30.glBufferSubData(GLES30.GL_UNIFORM_BUFFER, 0, ViewfinderShader.SHADER_UNIFORM_SIZE_BYTES, uboBuffer)
        }

        // Setup vertex attributes
        vertexBuffer.position(0)
        GLES30.glEnableVertexAttribArray(0)
        GLES30.glVertexAttribPointer(0, 2, GLES30.GL_FLOAT, false, 4 * 4, vertexBuffer)

        vertexBuffer.position(2)
        GLES30.glEnableVertexAttribArray(1)
        GLES30.glVertexAttribPointer(1, 2, GLES30.GL_FLOAT, false, 4 * 4, vertexBuffer)

        // Draw quad
        GLES30.glDrawArrays(GLES30.GL_TRIANGLE_STRIP, 0, 4)

        GLES30.glDisableVertexAttribArray(0)
        GLES30.glDisableVertexAttribArray(1)
    }

    fun release() {
        cameraSurface?.release()
        cameraSurface = null
        surfaceTexture?.release()
        surfaceTexture = null
        if (textureId != 0) {
            val textures = intArrayOf(textureId)
            GLES30.glDeleteTextures(1, textures, 0)
            textureId = 0
        }
        if (programId != 0) {
            GLES30.glDeleteProgram(programId)
            programId = 0
        }
    }
}
