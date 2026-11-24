package photo.firstproof.camera.core.capture

import android.graphics.Rect
import android.graphics.RectF
import android.hardware.camera2.CameraCharacteristics
import android.hardware.camera2.CameraDevice
import android.hardware.camera2.CaptureRequest
import android.media.Image
import android.media.ImageReader
import android.util.Log
import kotlin.math.roundToInt
import com.google.mlkit.vision.common.InputImage
import com.google.mlkit.vision.face.Face
import photo.firstproof.camera.core.capture.CameraService.*


internal fun CameraService.onAnalysisImageAvailable(reader: ImageReader) {
    val image = try {
        reader.acquireLatestImage()
    } catch (e: Exception) {
        null
    } ?: return

    val state = _uiState.value

    // 1. Ansel Adams Zone System & Highlight Anchor Telemetry Analysis
    var currentTelemetry: photo.firstproof.camera.core.exposure.ZoneSystemTelemetry? = null
    try {
        val yPlane = image.planes[0]
        val spotNormX = state.focusPoint?.normalizedX ?: 0.5f
        val spotNormY = state.focusPoint?.normalizedY ?: 0.5f
        val telemetry = photo.firstproof.camera.core.exposure.ZoneSystemTelemetry.analyzeFrame(
            yBuffer = yPlane.buffer,
            width = image.width,
            height = image.height,
            rowStride = yPlane.rowStride,
            pixelStride = yPlane.pixelStride,
            meteringMode = state.meteringMode,
            spotX = spotNormX,
            spotY = spotNormY
        )
        currentTelemetry = telemetry
        _uiState.value = _uiState.value.copy(zoneSystemTelemetry = telemetry)
    } catch (e: Exception) {
        Log.w("CameraService", "Error computing Zone System telemetry", e)
    }

    // 2. Dynamic semi-automatic exposure feedback (Shutter Priority / ISO Priority / Highlight-Weighted ETTR)
    if (state.exposureMode == ExposureMode.SHUTTER_PRIORITY || state.exposureMode == ExposureMode.ISO_PRIORITY) {
        processDynamicExposure(image, state)
    }

    if (!_uiState.value.isFacePriorityEnabled) {
        image.close()
        if (_uiState.value.detectedFaces.isNotEmpty()) {
            smoothedFaces.clear()
            _uiState.value = _uiState.value.copy(detectedFaces = emptyList())
            clearFaceAfAeRegions()
        }
        return
    }

    // In pitch-black conditions (phone resting face-down on table, in pocket/bag),
    // over 90% of pixels are buried at the Zone 0 noise floor with near-zero dynamic range.
    // Suppress face detection to prevent noise false positives and save power.
    if (currentTelemetry != null && currentTelemetry.shadowFloorFraction > 0.90f && currentTelemetry.dynamicRangeEv < 3.5f) {
        image.close()
        if (_uiState.value.detectedFaces.isNotEmpty()) {
            smoothedFaces.clear()
            _uiState.value = _uiState.value.copy(detectedFaces = emptyList())
            clearFaceAfAeRegions()
        }
        return
    }

    if (!isAnalyzing.compareAndSet(false, true)) {
        image.close()
        return
    }

    try {
        val sensorRot = activeCharacteristics?.get(CameraCharacteristics.SENSOR_ORIENTATION) ?: 90
        val inputImage = InputImage.fromMediaImage(image, sensorRot)
        // ML Kit boundingBox coordinates are in the ROTATED image space.
        // When sensorRot is 90 or 270, the rotated coordinate space swaps width and height.
        val isRotated = (sensorRot == 90 || sensorRot == 270)
        val rotatedW = if (isRotated) image.height else image.width
        val rotatedH = if (isRotated) image.width else image.height
        val isFront = _uiState.value.isFrontFacing

        faceDetector.process(inputImage)
            .addOnSuccessListener { mlFaces ->
                handleMlKitFaces(mlFaces, rotatedW, rotatedH, isFront, image, sensorRot)
            }
            .addOnFailureListener { e ->
                Log.w("CameraService", "ML Kit face detection error", e)
            }
            .addOnCompleteListener {
                try {
                    image.close()
                } catch (e: Exception) { Log.w("CameraService", "Failed closing analysis image: ${e.message}") }
                isAnalyzing.set(false)
            }
    } catch (e: Exception) {
        Log.e("CameraService", "Error dispatching image to ML Kit", e)
        try {
            image.close()
        } catch (closeErr: Exception) { Log.w("CameraService", "Failed closing analysis image after error: ${closeErr.message}") }
        isAnalyzing.set(false)
    }
}


internal fun CameraService.isFaceLumaSufficient(
    image: Image,
    bb: Rect,
    sensorRot: Int
): Boolean {
    return try {
        val yPlane = image.planes[0]
        val buffer = yPlane.buffer
        val rowStride = yPlane.rowStride
        val pixelStride = yPlane.pixelStride
        val imgW = image.width
        val imgH = image.height

        val cxR = bb.centerX()
        val cyR = bb.centerY()
        val hwR = maxOf(4, bb.width() / 4)
        val hhR = maxOf(4, bb.height() / 4)

        // Sample 5 points across the candidate face box (center + 4 inner cardinal points)
        val samplePointsR = listOf(
            Pair(cxR, cyR),
            Pair(cxR - hwR, cyR),
            Pair(cxR + hwR, cyR),
            Pair(cxR, cyR - hhR),
            Pair(cxR, cyR + hhR)
        )

        var sumLuma = 0
        var validSamples = 0

        for ((xr, yr) in samplePointsR) {
            val (x, y) = when (sensorRot) {
                90 -> Pair(yr, imgH - 1 - xr)
                180 -> Pair(imgW - 1 - xr, imgH - 1 - yr)
                270 -> Pair(imgW - 1 - yr, xr)
                else -> Pair(xr, yr)
            }

            if (x in 0 until imgW && y in 0 until imgH) {
                val p = buffer.get(y * rowStride + x * pixelStride).toInt() and 0xFF
                sumLuma += p
                validSamples++
            }
        }

        if (validSamples == 0) return false
        val avgLuma = sumLuma.toFloat() / validSamples.toFloat()
        // In the Ansel Adams Zone System, Zone 0 noise floor is p < 28 (scene radiance < 0.008 relative to middle grey).
        // A visible, photographable human face requires at least Zone II/III illumination (p >= 32).
        avgLuma >= 32.0f
    } catch (_: Exception) {
        true
    }
}

internal fun CameraService.handleMlKitFaces(
    mlFaces: List<Face>,
    imageW: Int,
    imageH: Int,
    isFront: Boolean,
    image: Image,
    sensorRot: Int
) {
    if (!_uiState.value.isFacePriorityEnabled) {
        if (_uiState.value.detectedFaces.isNotEmpty()) {
            smoothedFaces.clear()
            _uiState.value = _uiState.value.copy(detectedFaces = emptyList())
            clearFaceAfAeRegions()
        }
        return
    }

    val validMlFaces = mlFaces.filter { face ->
        isFaceLumaSufficient(image, face.boundingBox, sensorRot)
    }

    val now = System.currentTimeMillis()
    if (validMlFaces.isNotEmpty() && imageW > 0 && imageH > 0) {
        lastFaceTimestamp = now

        val mappedFaces = validMlFaces.take(4).map { face ->
            val bb = face.boundingBox
            val rawLeft = bb.left.toFloat() / imageW.toFloat()
            val rawRight = bb.right.toFloat() / imageW.toFloat()
            val rawTop = bb.top.toFloat() / imageH.toFloat()
            val rawBottom = bb.bottom.toFloat() / imageH.toFloat()

            // Mirror for front camera
            val normLeft = (if (isFront) 1.0f - rawRight else rawLeft).coerceIn(0f, 1f)
            val normRight = (if (isFront) 1.0f - rawLeft else rawRight).coerceIn(0f, 1f)
            val normTop = rawTop.coerceIn(0f, 1f)
            val normBottom = rawBottom.coerceIn(0f, 1f)

            // BlazeFace returns the tight facial feature mask (eyebrows to chin).
            // Apply natural photographic portrait margins so brackets frame the full head:
            // - Forehead / hairline: expand top by 22% of face height
            // - Jaw / chin: expand bottom by 8% of face height
            // - Ears / temples: expand horizontal by 14% of face width
            val fw = normRight - normLeft
            val fh = normBottom - normTop
            val paddedLeft = (normLeft - fw * 0.14f).coerceIn(0f, 1f)
            val paddedRight = (normRight + fw * 0.14f).coerceIn(0f, 1f)
            val paddedTop = (normTop - fh * 0.22f).coerceIn(0f, 1f)
            val paddedBottom = (normBottom + fh * 0.08f).coerceIn(0f, 1f)

            val id = face.trackingId ?: -1
            val prev = smoothedFaces[id]
            val bounds = if (prev != null) {
                val alpha = 0.65f
                RectF(
                    prev.bounds.left * (1f - alpha) + paddedLeft * alpha,
                    prev.bounds.top * (1f - alpha) + paddedTop * alpha,
                    prev.bounds.right * (1f - alpha) + paddedRight * alpha,
                    prev.bounds.bottom * (1f - alpha) + paddedBottom * alpha
                )
            } else {
                RectF(paddedLeft, paddedTop, paddedRight, paddedBottom)
            }
            DetectedFace(bounds = bounds, id = id, score = 100)
        }

        smoothedFaces.clear()
        mappedFaces.forEach { smoothedFaces[it.id] = it }

        Log.i("CameraService", "ML Kit detected ${mlFaces.size} faces (tracking id=${mappedFaces.first().id}, bounds=${mappedFaces.first().bounds})")
        _uiState.value = _uiState.value.copy(detectedFaces = mappedFaces)
        steerAfAeToPrimaryFace(mappedFaces.maxByOrNull { it.bounds.width() * it.bounds.height() } ?: mappedFaces.first())
    } else {
        // 300ms hold persistence to prevent 1-frame dropouts
        if (now - lastFaceTimestamp > 300L && _uiState.value.detectedFaces.isNotEmpty()) {
            smoothedFaces.clear()
            _uiState.value = _uiState.value.copy(detectedFaces = emptyList())
            clearFaceAfAeRegions()
        }
    }
}

internal fun CameraService.steerAfAeToPrimaryFace(face: DetectedFace) {
    if (activeAfRegions != null || _uiState.value.focusPoint != null) {
        // Manual tap overrides face steering
        return
    }

    val isFirstLock = (lastSteeredFaceCenter == null)

    val fw = (face.bounds.right - face.bounds.left).coerceIn(0.10f, 0.90f)
    val fh = (face.bounds.bottom - face.bounds.top).coerceIn(0.10f, 0.90f)
    val cx = (face.bounds.left + face.bounds.right) / 2f

    // Eye-line anchor situated ~42% down from the top of the padded head bounds
    val eyeY = (face.bounds.top + fh * 0.42f).coerceIn(0f, 1f)
    val faceCenterY = (face.bounds.top + face.bounds.bottom) / 2f

    val now = System.currentTimeMillis()
    val last = lastSteeredFaceCenter
    if (last != null && now - lastSteeredTime < 400L) {
        val dx = cx - last.first
        val dy = eyeY - last.second
        if (dx * dx + dy * dy < 0.002f) { // ~4.5% distance threshold to avoid redundant updates
            return
        }
    }

    lastSteeredFaceCenter = Pair(cx, eyeY)
    lastSteeredTime = now

    val crop = getCurrentCropRegion()
    val sensorRot = activeCharacteristics?.get(CameraCharacteristics.SENSOR_ORIENTATION) ?: 90
    val isFront = _uiState.value.isFrontFacing

    // 1. Eye-priority AF: Sized to cover the eye span across the face plane
    val afBoxSize = (fw * 0.60f).coerceIn(0.14f, 0.40f)
    val faceAfRect = FocusMeteringCalculator.calculateMeteringRectangle(
        normalizedX = cx,
        normalizedY = eyeY,
        cropRegion = crop,
        sensorOrientation = sensorRot,
        isFrontFacing = isFront,
        boxSizePercent = afBoxSize,
        weight = 1000
    )

    // 2. Full-face AE: Sized to integrate luminance across the entire face so exposure lifts skin tones
    val aeBoxSize = (maxOf(fw, fh) * 0.85f).coerceIn(0.25f, 0.65f)
    val faceAeRect = FocusMeteringCalculator.calculateMeteringRectangle(
        normalizedX = cx,
        normalizedY = faceCenterY,
        cropRegion = crop,
        sensorOrientation = sensorRot,
        isFrontFacing = isFront,
        boxSizePercent = aeBoxSize,
        weight = 1000
    )

    faceAfRegions = arrayOf(faceAfRect)
    faceAeRegions = arrayOf(faceAeRect)

    backgroundHandler?.post {
        applyRepeatingFaceAfAe(triggerPrecapture = isFirstLock)
    }
}

internal fun CameraService.clearFaceAfAeRegions() {
    if (faceAfRegions == null && faceAeRegions == null) return
    faceAfRegions = null
    faceAeRegions = null
    lastSteeredFaceCenter = null
    backgroundHandler?.post {
        applyRepeatingFaceAfAe()
    }
}

internal fun CameraService.applyRepeatingFaceAfAe(triggerPrecapture: Boolean = false) {
    val device = cameraDevice ?: return
    val session = captureSession ?: return
    val surface = previewSurface ?: return

    try {
        val builder = device.createCaptureRequest(CameraDevice.TEMPLATE_PREVIEW)
        builder.addTarget(surface)
        analysisImageReader?.surface?.let { builder.addTarget(it) }

        PureRawConfig.applyZeroPlasticInvariants(builder)
        PureRawConfig.applyLensCorrection(builder, activeCharacteristics)
        applyExposureSettings(builder)
        applyCropRegion(builder, _uiState.value.activePrime)

        session.setRepeatingRequest(builder.build(), previewCaptureCallback, backgroundHandler)

        // Trigger AE precapture cycle so the Camera2 ISP actively converges exposure on backlit faces
        if (triggerPrecapture) {
            val precaptureBuilder = device.createCaptureRequest(CameraDevice.TEMPLATE_PREVIEW)
            precaptureBuilder.addTarget(surface)
            PureRawConfig.applyZeroPlasticInvariants(precaptureBuilder)
            PureRawConfig.applyLensCorrection(precaptureBuilder, activeCharacteristics)
            applyExposureSettings(precaptureBuilder)
            applyCropRegion(precaptureBuilder, _uiState.value.activePrime)
            precaptureBuilder.set(
                CaptureRequest.CONTROL_AE_PRECAPTURE_TRIGGER,
                CaptureRequest.CONTROL_AE_PRECAPTURE_TRIGGER_START
            )
            session.capture(precaptureBuilder.build(), null, backgroundHandler)
        }
    } catch (e: Exception) {
        Log.w("CameraService", "Error applying face AF/AE repeating request", e)
    }
}


fun CameraService.tapToFocus(normalizedX: Float, normalizedY: Float) {
    val device = cameraDevice ?: return
    val session = captureSession ?: return
    val surface = previewSurface ?: return

    tapResetRunnable?.let { backgroundHandler?.removeCallbacks(it) }
    faceAfRegions = null
    faceAeRegions = null
    lastSteeredFaceCenter = null

    val crop = getCurrentCropRegion()
    val sensorRot = activeCharacteristics?.get(CameraCharacteristics.SENSOR_ORIENTATION) ?: 90
    val isFront = _uiState.value.isFrontFacing

    val maxAf = activeCharacteristics?.get(CameraCharacteristics.CONTROL_MAX_REGIONS_AF) ?: 0
    if (maxAf > 0) {
        activeAfRegions = arrayOf(
            FocusMeteringCalculator.calculateMeteringRectangle(
                normalizedX = normalizedX,
                normalizedY = normalizedY,
                cropRegion = crop,
                sensorOrientation = sensorRot,
                isFrontFacing = isFront,
                boxSizePercent = 0.12f,
                weight = 1000
            )
        )
    }

    val maxAe = activeCharacteristics?.get(CameraCharacteristics.CONTROL_MAX_REGIONS_AE) ?: 0
    if (maxAe > 0) {
        activeAeRegions = arrayOf(
            FocusMeteringCalculator.calculateMeteringRectangle(
                normalizedX = normalizedX,
                normalizedY = normalizedY,
                cropRegion = crop,
                sensorOrientation = sensorRot,
                isFrontFacing = isFront,
                boxSizePercent = 0.20f,
                weight = 800
            )
        )
    }

    _uiState.value = _uiState.value.copy(
        focusPoint = FocusPoint(
            normalizedX = normalizedX,
            normalizedY = normalizedY,
            state = FocusState.SCANNING,
            isManualTap = true
        ),
        isAeLocked = false,
        isAfLocked = false,
        isManualFocus = false
    )

    // 1. Update repeating preview with active AF/AE regions and unlocked AE/AF
    startRepeatingPreview()

    // 2. Trigger active AF scan sweep and AE precapture convergence
    try {
        val triggerBuilder = device.createCaptureRequest(CameraDevice.TEMPLATE_PREVIEW)
        triggerBuilder.addTarget(surface)
        PureRawConfig.applyZeroPlasticInvariants(triggerBuilder)
        PureRawConfig.applyLensCorrection(triggerBuilder, activeCharacteristics)
        applyExposureSettings(triggerBuilder)
        applyCropRegion(triggerBuilder, _uiState.value.activePrime)
        triggerBuilder.set(CaptureRequest.CONTROL_AF_TRIGGER, CaptureRequest.CONTROL_AF_TRIGGER_START)
        if (maxAe > 0) {
            triggerBuilder.set(
                CaptureRequest.CONTROL_AE_PRECAPTURE_TRIGGER,
                CaptureRequest.CONTROL_AE_PRECAPTURE_TRIGGER_START
            )
        }
        session.capture(triggerBuilder.build(), null, backgroundHandler)
    } catch (e: Exception) {
        Log.w("CameraService", "Failed to trigger AF sweep", e)
    }

    // 3. Auto-reset back to continuous AF after 4 seconds of idle
    val reset = Runnable {
        resetFocusAndMetering()
    }
    tapResetRunnable = reset
    backgroundHandler?.postDelayed(reset, 4000L)
}

fun CameraService.resetFocusAndMetering() {
    tapResetRunnable?.let { backgroundHandler?.removeCallbacks(it) }
    tapResetRunnable = null

    activeAfRegions = null
    activeAeRegions = null
    _uiState.value = _uiState.value.copy(focusPoint = null)

    val device = cameraDevice ?: return
    val session = captureSession ?: return
    val surface = previewSurface ?: return

    try {
        val cancelBuilder = device.createCaptureRequest(CameraDevice.TEMPLATE_PREVIEW)
        cancelBuilder.addTarget(surface)
        PureRawConfig.applyZeroPlasticInvariants(cancelBuilder)
        PureRawConfig.applyLensCorrection(cancelBuilder, activeCharacteristics)
        applyExposureSettings(cancelBuilder)
        applyCropRegion(cancelBuilder, _uiState.value.activePrime)
        cancelBuilder.set(CaptureRequest.CONTROL_AF_TRIGGER, CaptureRequest.CONTROL_AF_TRIGGER_CANCEL)
        session.capture(cancelBuilder.build(), null, backgroundHandler)
    } catch (e: Exception) {
        Log.w("CameraService", "Failed to cancel AF trigger", e)
    }

    startRepeatingPreview()
}

fun CameraService.setFacePriorityEnabled(enabled: Boolean) {
    if (_uiState.value.isFacePriorityEnabled == enabled) return
    _uiState.value = _uiState.value.copy(isFacePriorityEnabled = enabled)
    if (!enabled) {
        smoothedFaces.clear()
        _uiState.value = _uiState.value.copy(detectedFaces = emptyList())
        clearFaceAfAeRegions()
    }
    startRepeatingPreview()
}
