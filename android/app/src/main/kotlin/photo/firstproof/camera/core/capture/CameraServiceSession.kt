package photo.firstproof.camera.core.capture

import android.graphics.ImageFormat
import android.graphics.Rect
import android.graphics.SurfaceTexture
import android.hardware.camera2.CameraCaptureSession
import android.hardware.camera2.CameraCharacteristics
import android.hardware.camera2.CameraDevice
import android.hardware.camera2.CameraMetadata
import android.hardware.camera2.CaptureRequest
import android.hardware.camera2.params.OutputConfiguration
import android.hardware.camera2.params.SessionConfiguration
import android.media.ImageReader
import android.util.Log
import android.util.Size
import photo.firstproof.camera.core.capture.CameraService.*

/**
 * Discovers rear and front cameras, strictly gating front selfie mode behind RAW_SENSOR capability.
 */
internal fun CameraService.discoverAvailableCameraDevices() {
    Log.i("CameraService", "--- Discovering Camera Devices ---")
    var primaryRear: String? = null
    var primaryFront: String? = null

    for (id in cameraManager.cameraIdList) {
        val chars = cameraManager.getCameraCharacteristics(id)
        val facing = chars.get(CameraCharacteristics.LENS_FACING)
        val focals = chars.get(CameraCharacteristics.LENS_INFO_AVAILABLE_FOCAL_LENGTHS)?.joinToString()
        val caps = chars.get(CameraCharacteristics.REQUEST_AVAILABLE_CAPABILITIES) ?: intArrayOf()
        val hasRaw = caps.contains(CameraCharacteristics.REQUEST_AVAILABLE_CAPABILITIES_RAW)
        val isMulti = caps.contains(CameraCharacteristics.REQUEST_AVAILABLE_CAPABILITIES_LOGICAL_MULTI_CAMERA)
        val physicals = chars.physicalCameraIds
        val zoom = chars.get(CameraCharacteristics.CONTROL_ZOOM_RATIO_RANGE)

        val rawMap = chars.get(CameraCharacteristics.SCALER_STREAM_CONFIGURATION_MAP)
        val defaultRawSizes = rawMap?.getOutputSizes(ImageFormat.RAW_SENSOR)?.map { "${it.width}x${it.height}" }
        val maxMap = chars.get(CameraCharacteristics.SCALER_STREAM_CONFIGURATION_MAP_MAXIMUM_RESOLUTION)
        val maxRawSizes = maxMap?.getOutputSizes(ImageFormat.RAW_SENSOR)?.map { "${it.width}x${it.height}" }

        Log.i("CameraService", "Camera '$id': facing=$facing, focals=$focals, hasRaw=$hasRaw, isMulti=$isMulti, physicals=$physicals, zoom=$zoom, rawSizes=$defaultRawSizes, maxRawSizes=$maxRawSizes, caps=${caps.toList()}")

        for (pId in physicals) {
            try {
                val pChars = cameraManager.getCameraCharacteristics(pId)
                val pCaps = pChars.get(CameraCharacteristics.REQUEST_AVAILABLE_CAPABILITIES) ?: intArrayOf()
                val pMap = pChars.get(CameraCharacteristics.SCALER_STREAM_CONFIGURATION_MAP)
                val pRaw = pMap?.getOutputSizes(ImageFormat.RAW_SENSOR)?.map { "${it.width}x${it.height}" }
                val pMaxMap = pChars.get(CameraCharacteristics.SCALER_STREAM_CONFIGURATION_MAP_MAXIMUM_RESOLUTION)
                val pMaxRaw = pMaxMap?.getOutputSizes(ImageFormat.RAW_SENSOR)?.map { "${it.width}x${it.height}" }
                Log.i("CameraService", "Physical '$pId': rawSizes=$pRaw, maxRawSizes=$pMaxRaw, caps=${pCaps.toList()}")
            } catch (e: Exception) { Log.w("CameraService", "Failed inspecting physical camera '$pId': ${e.message}") }
        }

        if (facing == CameraCharacteristics.LENS_FACING_BACK && hasRaw && primaryRear == null) {
            primaryRear = id
        }
        if (facing == CameraCharacteristics.LENS_FACING_FRONT && hasRaw && primaryFront == null) {
            primaryFront = id
        }
    }

    rearCameraId = primaryRear ?: cameraManager.cameraIdList.firstOrNull { id ->
        cameraManager.getCameraCharacteristics(id).get(CameraCharacteristics.LENS_FACING) == CameraCharacteristics.LENS_FACING_BACK
    } ?: cameraManager.cameraIdList.firstOrNull()

    frontCameraId = primaryFront
    Log.i("CameraService", "Selected rearCameraId=$rearCameraId, frontCameraId=$frontCameraId (hasFrontRaw=${frontCameraId != null})")

    // Setup initial rear primes
    val activeId = rearCameraId
    val initialPrimes = if (activeId != null) {
        try {
            val chars = cameraManager.getCameraCharacteristics(activeId)
            val lenses = discoverOpticalLenses(activeId, chars)
            PrimeLensCalculator.computePrimes(activeId, lenses, isFrontFacing = false)
        } catch (e: Exception) {
            Log.w("CameraService", "Failed to compute initial primes for rear camera $activeId", e)
            listOf(PrimeLens.DEFAULT_1X)
        }
    } else {
        listOf(PrimeLens.DEFAULT_1X)
    }

    val defaultPrime = initialPrimes.find { it.zoomFactor == 1.0f && it.inSensorCropFactor == 1.0f }
        ?: initialPrimes.firstOrNull()
        ?: PrimeLens.DEFAULT_1X

    lastPreferredPrime = defaultPrime
    activeCameraId = activeId
    currentFacing = CameraCharacteristics.LENS_FACING_BACK

    _uiState.value = CameraUiState(
        availablePrimes = initialPrimes,
        activePrime = defaultPrime,
        hasFrontRawCamera = frontCameraId != null,
        isFrontFacing = false
    )
}

/**
 * Discovers physical optical lenses for a given logical camera.
 */
fun CameraService.discoverOpticalLenses(
    logicalCameraId: String,
    logicalChars: CameraCharacteristics
): List<PrimeLensCalculator.OpticalLens> {
    val physicalIds = logicalChars.physicalCameraIds.toList()

    if (physicalIds.isNotEmpty()) {
        val list = physicalIds.mapNotNull { id ->
            try {
                val pChars = cameraManager.getCameraCharacteristics(id)
                val focals = pChars.get(CameraCharacteristics.LENS_INFO_AVAILABLE_FOCAL_LENGTHS) ?: floatArrayOf(0f)
                val focal = focals.minOrNull() ?: 0f
                val sensorSize = pChars.get(CameraCharacteristics.SENSOR_INFO_PHYSICAL_SIZE)
                val focal35 = DeviceSensorGeometry.resolve35MmEquivalent(
                    focal,
                    sensorSize?.width ?: 0f,
                    sensorSize?.height ?: 0f
                )
                PrimeLensCalculator.OpticalLens(id, focal, focal35)
            } catch (e: Exception) {
                null
            }
        }
        if (list.isNotEmpty()) {
            Log.i("CameraService", "Discovered physical lenses for logical '$logicalCameraId': $list")
            return list
        }
    }

    // Fallback: logical camera has its own optical characteristics
    val focals = logicalChars.get(CameraCharacteristics.LENS_INFO_AVAILABLE_FOCAL_LENGTHS) ?: floatArrayOf(4.5f)
    val focal = focals.minOrNull() ?: 4.5f
    val sensorSize = logicalChars.get(CameraCharacteristics.SENSOR_INFO_PHYSICAL_SIZE)
    val focal35 = DeviceSensorGeometry.resolve35MmEquivalent(
        focal,
        sensorSize?.width ?: 0f,
        sensorSize?.height ?: 0f
    )
    return listOf(PrimeLensCalculator.OpticalLens(null, focal, focal35))
}

/**
 * Opens the camera and sets up the raw reader and preview stream.
 */


internal fun CameraService.createCaptureSession(prime: PrimeLens) {
    val device = cameraDevice ?: return
    val surface = previewSurface ?: return

    val targetPhysicalId = prime.physicalCameraId
    activePhysicalCameraId = targetPhysicalId

    val targetChars = if (targetPhysicalId != null) {
        try {
            cameraManager.getCameraCharacteristics(targetPhysicalId)
        } catch (e: Exception) {
            Log.w("CameraService", "Failed to get characteristics for physical $targetPhysicalId", e)
            logicalCharacteristics ?: cameraManager.getCameraCharacteristics(activeCameraId ?: "0")
        }
    } else {
        logicalCharacteristics ?: cameraManager.getCameraCharacteristics(activeCameraId ?: "0")
    }
    activeCharacteristics = targetChars
    sensorActiveArraySize = targetChars.get(CameraCharacteristics.SENSOR_INFO_ACTIVE_ARRAY_SIZE)
    val minFocusPhys = targetChars.get(CameraCharacteristics.LENS_INFO_MINIMUM_FOCUS_DISTANCE)
    if (minFocusPhys != null && minFocusPhys > 0f) {
        _uiState.value = _uiState.value.copy(minFocusDistanceDiopters = minFocusPhys)
    }

    // 1. Detect binned vs full sensor RAW resolutions dynamically from hardware
    val capabilities = targetChars.get(CameraCharacteristics.REQUEST_AVAILABLE_CAPABILITIES) ?: intArrayOf()
    val supportsUltraHighRes = capabilities.contains(
        CameraCharacteristics.REQUEST_AVAILABLE_CAPABILITIES_ULTRA_HIGH_RESOLUTION_SENSOR
    )

    val map = targetChars.get(CameraCharacteristics.SCALER_STREAM_CONFIGURATION_MAP)
    val defaultRawSizes = map?.getOutputSizes(ImageFormat.RAW_SENSOR)
    val binnedRawSize = defaultRawSizes?.filter { it.width <= 4500 && it.height <= 3500 }?.maxByOrNull { it.width * it.height }
        ?: defaultRawSizes?.maxByOrNull { it.width * it.height }
        ?: Size(4032, 3024)

    val maxResMap = if (supportsUltraHighRes) {
        targetChars.get(CameraCharacteristics.SCALER_STREAM_CONFIGURATION_MAP_MAXIMUM_RESOLUTION)
    } else null
    val maxResRawSizes = maxResMap?.getOutputSizes(ImageFormat.RAW_SENSOR)
    val largestAnyRawSize = (maxResRawSizes?.toList().orEmpty() + defaultRawSizes?.toList().orEmpty()).maxByOrNull { it.width * it.height }

    val fullSensorRawSize = if (largestAnyRawSize != null && (largestAnyRawSize.width * largestAnyRawSize.height > binnedRawSize.width * binnedRawSize.height * 1.5)) {
        largestAnyRawSize
    } else null

    Log.d(
        "CameraService",
        "SensorResolution: physicalId=$targetPhysicalId, binned=${binnedRawSize.width}x${binnedRawSize.height}, fullSensor=${fullSensorRawSize?.let { "${it.width}x${it.height}" } ?: "none"}"
    )

    val resInfo = SensorResolutionInfo(
        binnedWidth = binnedRawSize.width,
        binnedHeight = binnedRawSize.height,
        fullWidth = fullSensorRawSize?.width,
        fullHeight = fullSensorRawSize?.height,
        activePreference = currentRawResolutionPreference
    )
    currentSensorResolutionInfo = resInfo

    val isUsingFullSensor = resInfo.isFullSensorAvailable && currentRawResolutionPreference == RawResolutionPreference.FULL_SENSOR
    val targetRawSize = if (isUsingFullSensor) fullSensorRawSize!! else binnedRawSize

    Log.i("CameraService", "createCaptureSession: prime=${prime.displayLabel}, physicalId=$targetPhysicalId, rawSize=${targetRawSize.width}x${targetRawSize.height}, fullSensorAvailable=${resInfo.isFullSensorAvailable}, usingFullSensor=$isUsingFullSensor")

    // Configure optimal preview buffer size on SurfaceTexture
    val st = previewSurfaceTexture
    if (st != null && map != null) {
        val previewSizes = map.getOutputSizes(SurfaceTexture::class.java)
        if (previewSizes != null && previewSizes.isNotEmpty()) {
            val sensorRatio = targetRawSize.width.toFloat() / targetRawSize.height.toFloat()
            val optimalSize = previewSizes
                .filter { it.width <= 1920 && it.height <= 1440 }
                .filter { kotlin.math.abs((it.width.toFloat() / it.height.toFloat()) - sensorRatio) < 0.08f }
                .maxByOrNull { it.width * it.height }
                ?: previewSizes.filter { it.width <= 1920 }.maxByOrNull { it.width * it.height }
                ?: Size(1920, 1440)
            st.setDefaultBufferSize(optimalSize.width, optimalSize.height)
            Log.i("CameraService", "SurfaceTexture defaultBufferSize set to ${optimalSize.width}x${optimalSize.height}")
        }
    }

    // Recreate rawImageReader for this sensor's dimensions
    val oldReader = rawImageReader
    val reader = ImageReader.newInstance(
        targetRawSize.width,
        targetRawSize.height,
        ImageFormat.RAW_SENSOR,
        3 // Max images for zero-lag pipeline
    )
    rawImageReader = reader
    try {
        oldReader?.close()
    } catch (e: Exception) {
        Log.w("CameraService", "Error closing old rawImageReader", e)
    }

    // Configure YUV analysis reader for ML Kit real-time face tracking
    val oldAnalysisReader = analysisImageReader
    val yuvSizes = map?.getOutputSizes(ImageFormat.YUV_420_888)
    val analysisSize = yuvSizes
        ?.filter { it.width <= 960 && it.height <= 720 && it.width >= 480 }
        ?.minByOrNull { kotlin.math.abs((it.width.toFloat() / it.height.toFloat()) - (4f / 3f)) }
        ?: Size(640, 480)

    val newAnalysisReader = ImageReader.newInstance(
        analysisSize.width,
        analysisSize.height,
        ImageFormat.YUV_420_888,
        4
    )
    newAnalysisReader.setOnImageAvailableListener({ r ->
        onAnalysisImageAvailable(r)
    }, analysisHandler)
    analysisImageReader = newAnalysisReader
    try {
        oldAnalysisReader?.close()
    } catch (e: Exception) {
        Log.w("CameraService", "Error closing old analysisImageReader", e)
    }

    val faceModes = targetChars.get(CameraCharacteristics.STATISTICS_INFO_AVAILABLE_FACE_DETECT_MODES)
    activeFaceDetectMode = when {
        faceModes?.contains(CaptureRequest.STATISTICS_FACE_DETECT_MODE_FULL) == true ->
            CaptureRequest.STATISTICS_FACE_DETECT_MODE_FULL
        faceModes?.contains(CaptureRequest.STATISTICS_FACE_DETECT_MODE_SIMPLE) == true ->
            CaptureRequest.STATISTICS_FACE_DETECT_MODE_SIMPLE
        else -> CaptureRequest.STATISTICS_FACE_DETECT_MODE_OFF
    }

    val stateCallback = object : CameraCaptureSession.StateCallback() {
        override fun onConfigured(session: CameraCaptureSession) {
            captureSession = session
            _uiState.value = _uiState.value.copy(
                isReady = true,
                activePrime = prime,
                sensorResolutionInfo = resInfo,
                rawResolutionPreference = currentRawResolutionPreference,
                isFaceDetectionSupported = true
            )
            startRepeatingPreview()
        }

        override fun onConfigureFailed(session: CameraCaptureSession) {
            Log.e("CameraService", "Capture session configure failed for prime ${prime.displayLabel} (physical $targetPhysicalId)")
            _uiState.value = _uiState.value.copy(isReady = false)
        }
    }

    try {
        val outputConfigs = mutableListOf<OutputConfiguration>()
        val previewConfig = OutputConfiguration(surface).apply {
            if (targetPhysicalId != null) {
                setPhysicalCameraId(targetPhysicalId)
            }
        }
        outputConfigs.add(previewConfig)

        val rawConfig = OutputConfiguration(reader.surface).apply {
            if (targetPhysicalId != null) {
                setPhysicalCameraId(targetPhysicalId)
            }
            if (isUsingFullSensor) {
                addSensorPixelModeUsed(CameraMetadata.SENSOR_PIXEL_MODE_MAXIMUM_RESOLUTION)
            }
        }
        outputConfigs.add(rawConfig)

        val analysisConfig = OutputConfiguration(newAnalysisReader.surface).apply {
            if (targetPhysicalId != null) {
                setPhysicalCameraId(targetPhysicalId)
            }
        }
        outputConfigs.add(analysisConfig)

        val executor = java.util.concurrent.Executor { command -> backgroundHandler?.post(command) }
        val sessionConfig = SessionConfiguration(
            SessionConfiguration.SESSION_REGULAR,
            outputConfigs,
            executor,
            stateCallback
        )
        device.createCaptureSession(sessionConfig)
    } catch (e: Exception) {
        Log.e("CameraService", "Exception creating capture session", e)
    }
}

/**
 * Starts repeating preview with zero-plastic invariants.
 */
fun CameraService.startRepeatingPreview() {
    val device = cameraDevice ?: return
    val session = captureSession ?: return
    val surface = previewSurface ?: return

    try {
        val previewBuilder = device.createCaptureRequest(CameraDevice.TEMPLATE_PREVIEW)
        previewBuilder.addTarget(surface)
        analysisImageReader?.surface?.let {
            previewBuilder.addTarget(it)
        }

        // Apply strict First Proof zero-plastic invariants
        PureRawConfig.applyZeroPlasticInvariants(previewBuilder)
        PureRawConfig.applyLensCorrection(previewBuilder, activeCharacteristics)

        // Apply exposure mode
        applyExposureSettings(previewBuilder)

        // Apply prime / crop
        applyCropRegion(previewBuilder, _uiState.value.activePrime)

        session.setRepeatingRequest(previewBuilder.build(), previewCaptureCallback, backgroundHandler)
    } catch (e: Exception) {
        Log.e("CameraService", "Failed to start repeating preview", e)
    }
}


fun CameraService.getCurrentCropRegion(): Rect {
    val activeArray = sensorActiveArraySize ?: Rect(0, 0, 4000, 3000)
    val chars = activeCharacteristics
    val zoomRange = chars?.get(CameraCharacteristics.CONTROL_ZOOM_RATIO_RANGE)
    val targetZoom = _uiState.value.activePrime.inSensorCropFactor
    val factor = if (zoomRange != null) {
        targetZoom.coerceIn(zoomRange.lower, zoomRange.upper)
    } else {
        targetZoom
    }
    if (factor <= 1.0f) return activeArray
    val cropW = (activeArray.width() / factor).toInt()
    val cropH = (activeArray.height() / factor).toInt()
    val cropX = activeArray.left + (activeArray.width() - cropW) / 2
    val cropY = activeArray.top + (activeArray.height() - cropH) / 2
    return Rect(cropX, cropY, cropX + cropW, cropY + cropH)
}


internal fun CameraService.applyCropRegion(builder: CaptureRequest.Builder, prime: PrimeLens) {
    val chars = activeCharacteristics
    val zoomRange = chars?.get(CameraCharacteristics.CONTROL_ZOOM_RATIO_RANGE)
    val targetZoom = prime.inSensorCropFactor
    Log.i("CameraService", "applyCropRegion: prime=${prime.displayLabel}, targetZoom=$targetZoom, zoomRange=$zoomRange, physicalId=$activePhysicalCameraId")

    if (zoomRange != null) {
        val clampedZoom = targetZoom.coerceIn(zoomRange.lower, zoomRange.upper)
        builder.set(CaptureRequest.CONTROL_ZOOM_RATIO, clampedZoom)
    } else {
        val activeArray = sensorActiveArraySize ?: return
        if (prime.inSensorCropFactor > 1.0f) {
            val factor = prime.inSensorCropFactor
            val cropW = (activeArray.width() / factor).toInt()
            val cropH = (activeArray.height() / factor).toInt()
            val cropX = activeArray.left + (activeArray.width() - cropW) / 2
            val cropY = activeArray.top + (activeArray.height() - cropH) / 2
            builder.set(CaptureRequest.SCALER_CROP_REGION, Rect(cropX, cropY, cropX + cropW, cropY + cropH))
        } else {
            builder.set(CaptureRequest.SCALER_CROP_REGION, activeArray)
        }
    }
}

/**
 * Switches discrete prime focal length.
 *
 * If the target prime uses the same physical camera sensor (e.g. 1x uncropped -> 2x unbinned crop),
 * the zoom crop is updated instantaneously on the repeating preview request without dropping frames.
 * If switching optical glass (e.g. 1x -> 5x), the CameraCaptureSession is gracefully reconfigured.
 */
fun CameraService.setPrimeLens(prime: PrimeLens) {
    lastPreferredPrime = prime
    _uiState.value = _uiState.value.copy(activePrime = prime)
    backgroundHandler?.post {
        val targetPhysicalId = prime.physicalCameraId
        val currentPhysicalId = activePhysicalCameraId

        if (targetPhysicalId != currentPhysicalId) {
            Log.i("CameraService", "Switching physical camera from $currentPhysicalId to $targetPhysicalId for prime ${prime.displayLabel}")
            try {
                captureSession?.stopRepeating()
                captureSession?.close()
            } catch (e: Exception) {
                Log.w("CameraService", "Error stopping session on prime switch", e)
            }
            captureSession = null
            createCaptureSession(prime)
        } else {
            Log.i("CameraService", "Same physical camera ($currentPhysicalId), updating repeating preview for prime ${prime.displayLabel} (crop=${prime.inSensorCropFactor})")
            startRepeatingPreview()
        }
    }
}

/**
 * Toggles between rear-facing and front-facing camera.
 *
 * Invariant: Front selfie mode is strictly available only if the device HAL supports
 * REQUEST_AVAILABLE_CAPABILITIES_RAW on the front camera.
 */
fun CameraService.toggleCameraFacing() {
    val frontId = frontCameraId ?: return
    val rearId = rearCameraId ?: return

    val nextFacing = if (currentFacing == CameraCharacteristics.LENS_FACING_BACK) {
        CameraCharacteristics.LENS_FACING_FRONT
    } else {
        CameraCharacteristics.LENS_FACING_BACK
    }

    setCameraFacing(nextFacing)
}

fun CameraService.setCameraFacing(facing: Int) {
    if (facing == currentFacing && cameraDevice != null) return

    val targetId = if (facing == CameraCharacteristics.LENS_FACING_FRONT) {
        frontCameraId ?: return
    } else {
        rearCameraId ?: return
    }

    currentFacing = facing
    activeCameraId = targetId

    val chars = cameraManager.getCameraCharacteristics(targetId)
    val isFront = (facing == CameraCharacteristics.LENS_FACING_FRONT)
    val lenses = discoverOpticalLenses(targetId, chars)
    val primes = PrimeLensCalculator.computePrimes(targetId, lenses, isFrontFacing = isFront)

    val defaultPrime = primes.find { it.zoomFactor == 1.0f && it.inSensorCropFactor == 1.0f }
        ?: primes.firstOrNull()
        ?: PrimeLens.DEFAULT_1X

    lastPreferredPrime = defaultPrime
    _uiState.value = _uiState.value.copy(
        availablePrimes = primes,
        activePrime = defaultPrime,
        isFrontFacing = isFront
    )

    val surface = previewSurface ?: return
    startCamera(surface, previewSurfaceTexture, defaultPrime)
}

fun CameraService.setRawResolutionPreference(preference: RawResolutionPreference) {
    if (currentRawResolutionPreference == preference) return
    currentRawResolutionPreference = preference
    val resInfo = currentSensorResolutionInfo
    if (resInfo != null && resInfo.isFullSensorAvailable) {
        backgroundHandler?.post {
            createCaptureSession(_uiState.value.activePrime)
        }
    } else {
        _uiState.value = _uiState.value.copy(
            rawResolutionPreference = preference,
            sensorResolutionInfo = resInfo?.copy(activePreference = preference)
        )
    }
}

fun CameraService.toggleRawResolution() {
    val resInfo = currentSensorResolutionInfo ?: return
    if (!resInfo.isFullSensorAvailable) return
    val nextPref = if (currentRawResolutionPreference == RawResolutionPreference.OPTIMIZED_BINNED) {
        RawResolutionPreference.FULL_SENSOR
    } else {
        RawResolutionPreference.OPTIMIZED_BINNED
    }
    setRawResolutionPreference(nextPref)
}

