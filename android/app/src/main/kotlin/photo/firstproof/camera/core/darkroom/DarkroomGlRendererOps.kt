package photo.firstproof.camera.core.darkroom

import photo.firstproof.camera.core.darkroom.DarkroomGlRenderer.PendingImage

import android.graphics.Bitmap
import android.opengl.GLES30
import android.util.Log
import uniffi.firstproof_core.LensCorrectionCoefficientsRecord
import uniffi.firstproof_core.RawPreviewRecord
import uniffi.firstproof_engine.EditSettings

/**
 * Uploads a Linear Rec.2020 binned RAW preview record (RGBA16F) into the GPU texture cache.
 */
fun DarkroomGlRenderer.loadRawPreview(record: RawPreviewRecord) {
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
fun DarkroomGlRenderer.loadBitmap(bitmap: Bitmap) {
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
fun DarkroomGlRenderer.clearTexture() {
    synchronized(lock) {
        pendingImage = null
        currentLoadedRecord = null
        currentLoadedBitmap = null
        hasUploadedTexture = false
        currentEdits = null
        currentLensCoefficients = null
        pendingThumbnailRequest = null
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
 * Updates optical Lensfun calibration coefficients for distortion, TCA, and vignetting uniforms.
 */
fun DarkroomGlRenderer.setLensCoefficients(coeffs: LensCorrectionCoefficientsRecord?) {
    synchronized(lock) {
        if (currentLensCoefficients == coeffs) return
        currentLensCoefficients = coeffs
        needsUniformUpdate = true
    }
    viewCallback?.requestRender()
}

/**
 * Updates active develop adjustments (Exposure, Contrast, Emulsion, Print Media, Tone Curves, etc.).
 * Evaluates monotone cubic spline LUTs only when [EditSettings.curves] changes and triggers a 60 FPS GPU redraw.
 */
fun DarkroomGlRenderer.updateEdits(edits: EditSettings) {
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
fun DarkroomGlRenderer.setShowOriginal(showOriginal: Boolean) {
    synchronized(lock) {
        isShowingOriginal = showOriginal
        needsUniformUpdate = true
    }
    viewCallback?.requestRender()
}

/**
 * Enables or disables highlight/shadow clipping zebra overlays on the canonical darkroom shader.
 */
fun DarkroomGlRenderer.setClippingOverlayActive(active: Boolean) {
    synchronized(lock) {
        if (clippingOverlayActive == active) return
        clippingOverlayActive = active
        needsUniformUpdate = true
    }
    viewCallback?.requestRender()
}

/**
 * Enables or disables interactive full-frame crop preview mode (`cropModeActive`),
 * keeping the uncropped photo visible inside the viewport while crop bounds are edited.
 */
fun DarkroomGlRenderer.setCropModeActive(active: Boolean) {
    synchronized(lock) {
        if (cropModeActive == active) return
        cropModeActive = active
        needsUniformUpdate = true
    }
    viewCallback?.requestRender()
}

/**
 * Updates interactive zoom and pan transforms.
 */
fun DarkroomGlRenderer.updateTransform(zoom: Float, pan: android.opengl.Matrix? = null, offsetX: Float = 0f, offsetY: Float = 0f) {
    zoomScale = zoom
    panX = offsetX
    panY = offsetY
    viewCallback?.requestRender()
}

internal fun DarkroomGlRenderer.uploadCurveTextures(masterBytes: ByteArray?, rgbBytes: ByteArray?) {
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
internal fun DarkroomGlRenderer.packUniforms(
    edits: EditSettings,
    showOriginal: Boolean,
    clippingActive: Boolean,
    cropModeActive: Boolean,
    hasMasterCurve: Boolean,
    hasRgbCurves: Boolean,
    lensCoefficients: LensCorrectionCoefficientsRecord? = null
) {
    DarkroomUniformPacker.pack(
        buffer = uboBuffer,
        edits = edits,
        texWidth = texWidth,
        texHeight = texHeight,
        isOriginal = showOriginal,
        isLinearRaw = isLinearRaw,
        isIntermediate = false,
        cropModeActive = cropModeActive,
        hasMasterCurve = hasMasterCurve,
        hasRgbCurves = hasRgbCurves,
        clippingOverlayActive = clippingActive,
        asShotTemperature = asShotTemperature,
        asShotTint = asShotTint,
        lensCoefficients = lensCoefficients
    )
}

internal fun DarkroomGlRenderer.checkGlError(op: String) {
    val error = GLES30.glGetError()
    if (error != GLES30.GL_NO_ERROR) {
        Log.e(tag, "GLES Error after $op: 0x${Integer.toHexString(error)} ($error)")
    }
}

fun DarkroomGlRenderer.release() {
    thumbnailSnapshotter.release()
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

/**
 * Queues a one-shot offscreen FBO thumbnail capture on the next rendered frame.
 */
fun DarkroomGlRenderer.requestThumbnailSnapshot(stem: String, onCaptured: (String, Bitmap) -> Unit) {
    if (stem.isBlank()) return
    synchronized(lock) {
        pendingThumbnailRequest = stem to onCaptured
    }
    viewCallback?.requestRender()
}

internal fun DarkroomGlRenderer.capturePendingThumbnailIfRequested(
    edits: EditSettings,
    lensCoefficients: LensCorrectionCoefficientsRecord?,
    hasMasterCurve: Boolean,
    hasRgbCurves: Boolean
) {
    val request = synchronized(lock) {
        val pending = pendingThumbnailRequest
        pendingThumbnailRequest = null
        pending
    } ?: return

    val bitmap = thumbnailSnapshotter.capture(
        renderer = this,
        edits = edits,
        lensCoefficients = lensCoefficients,
        hasMasterCurve = hasMasterCurve,
        hasRgbCurves = hasRgbCurves
    )
    synchronized(lock) {
        needsUniformUpdate = true
    }
    if (bitmap != null) {
        request.second.invoke(request.first, bitmap)
    }
}
