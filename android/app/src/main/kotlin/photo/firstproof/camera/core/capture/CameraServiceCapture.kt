package photo.firstproof.camera.core.capture

import android.hardware.display.DisplayManager
import android.hardware.camera2.CameraCaptureSession
import android.hardware.camera2.CameraCharacteristics
import android.hardware.camera2.CameraDevice
import android.hardware.camera2.CameraMetadata
import android.hardware.camera2.CaptureRequest
import android.hardware.camera2.TotalCaptureResult
import android.media.Image
import android.util.Log
import android.view.Display
import android.view.Surface
import photo.firstproof.camera.core.storage.ProofStorageService
import uniffi.firstproof_engine.EditSettings
import photo.firstproof.camera.core.capture.CameraService.*

fun CameraService.takePhoto(
    activeEdits: EditSettings,
    format: ProofStorageService.CaptureFormat = ProofStorageService.CaptureFormat.RAW_AND_PROOF_JPEG,
    onComplete: ((ProofStorageService.SaveResult) -> Unit)? = null
) {
    val device = cameraDevice ?: return
    val session = captureSession ?: return
    val reader = rawImageReader ?: return
    val activePhysicalId = activePhysicalCameraId
    val chars = if (activePhysicalId != null) {
        try {
            cameraManager.getCameraCharacteristics(activePhysicalId)
        } catch (e: Exception) {
            activeCharacteristics ?: return
        }
    } else {
        activeCharacteristics ?: return
    }

    if (!isCapturing.compareAndSet(false, true)) {
        Log.w("CameraService", "Capture already in progress")
        return
    }

    _uiState.value = _uiState.value.copy(isCapturing = true)

    try {
        val captureBuilder = device.createCaptureRequest(CameraDevice.TEMPLATE_STILL_CAPTURE)
        captureBuilder.addTarget(reader.surface)

        // 1. Mandatory zero-plastic invariants (linear tonemap curve for raw capture)
        PureRawConfig.applyZeroPlasticInvariants(captureBuilder, isRawCapture = true)
        PureRawConfig.applyLensCorrection(captureBuilder, chars)

        val isUsingFullSensor = currentSensorResolutionInfo?.isFullSensorAvailable == true &&
            currentRawResolutionPreference == RawResolutionPreference.FULL_SENSOR
        if (isUsingFullSensor) {
            captureBuilder.set(
                CaptureRequest.SENSOR_PIXEL_MODE,
                CameraMetadata.SENSOR_PIXEL_MODE_MAXIMUM_RESOLUTION
            )
        }

        // 2. Exposure settings
        applyExposureSettings(captureBuilder)

        // 3. Focal crop
        val prime = _uiState.value.activePrime
        applyCropRegion(captureBuilder, prime)

        val companionEdits = if (prime.inSensorCropFactor > 1.0f) {
            val inset = DeviceSensorGeometry.computeCropInset(prime.inSensorCropFactor)
            activeEdits.copy(
                cropLeft = inset,
                cropTop = inset,
                cropRight = 1.0f - inset,
                cropBottom = 1.0f - inset
            )
        } else {
            activeEdits
        }

        var pendingImage: Image? = null
        var pendingResult: TotalCaptureResult? = null

        fun tryProcess() {
            val img = pendingImage
            val res = pendingResult
            Log.i("CameraService", "tryProcess: img=$img, res=$res")
            if (img != null && res != null) {
                pendingImage = null
                pendingResult = null
                val location = locationService.getInstantLocation()

                val activeRes = if (activePhysicalId != null) {
                    res.physicalCameraTotalResults[activePhysicalId] ?: res
                } else {
                    res
                }

                // Compute canonical Exif orientation via centralized DeviceSensorGeometry.
                // Prioritizes hardware accelerometer orientation listener so capture orientation
                // respects physical device orientation even when system display rotation lock is active.
                val sensorOrientation = chars.get(CameraCharacteristics.SENSOR_ORIENTATION) ?: 90
                val isFront = (chars.get(CameraCharacteristics.LENS_FACING) == CameraCharacteristics.LENS_FACING_FRONT)
                val deviceDegrees = if (orientationEventListener?.canDetectOrientation() == true) {
                    physicalOrientationDegrees
                } else {
                    val dm = context.getSystemService(DisplayManager::class.java)
                    val displayRot = dm?.getDisplay(Display.DEFAULT_DISPLAY)?.rotation ?: Surface.ROTATION_0
                    DeviceSensorGeometry.displayRotationToDegrees(displayRot)
                }
                val exifOrientation = DeviceSensorGeometry.computeExifOrientation(
                    sensorOrientation = sensorOrientation,
                    isFrontFacing = isFront,
                    deviceDegrees = deviceDegrees
                )

                storageService.processCapture(
                    rawImage = img,
                    characteristics = chars,
                    captureResult = activeRes,
                    location = location,
                    edits = companionEdits,
                    format = format,
                    orientation = exifOrientation,
                    onDngSaved = { result ->
                        _uiState.value = _uiState.value.copy(
                            isCapturing = false,
                            lastCapturedStem = result.stem
                        )
                        isCapturing.set(false)
                    },
                    onComplete = { result ->
                        _uiState.value = _uiState.value.copy(
                            lastCapturedStem = result.stem
                        )
                        onComplete?.invoke(result)
                    }
                )
            }
        }

        // Setup single-frame reader listener
        reader.setOnImageAvailableListener({ imgReader ->
            val image = imgReader.acquireNextImage() ?: return@setOnImageAvailableListener
            Log.i("CameraService", "Image available from reader: ${image.width}x${image.height}")
            pendingImage = image
            tryProcess()
        }, backgroundHandler)

        // Submit single-frame capture request
        Log.i("CameraService", "Submitting still capture request for prime ${prime.displayLabel}, physicalId $activePhysicalId")
        session.capture(captureBuilder.build(), object : CameraCaptureSession.CaptureCallback() {
            override fun onCaptureCompleted(
                session: CameraCaptureSession,
                request: CaptureRequest,
                result: TotalCaptureResult
            ) {
                Log.i("CameraService", "onCaptureCompleted: frameNumber=${result.frameNumber}")
                lastTotalCaptureResult = result
                pendingResult = result
                tryProcess()
            }

            override fun onCaptureFailed(
                session: CameraCaptureSession,
                request: CaptureRequest,
                failure: android.hardware.camera2.CaptureFailure
            ) {
                Log.e("CameraService", "Still capture failed: reason=${failure.reason}, frameNumber=${failure.frameNumber}")
                pendingImage?.close()
                pendingImage = null
                pendingResult = null
                _uiState.value = _uiState.value.copy(isCapturing = false)
                isCapturing.set(false)
            }
        }, backgroundHandler)

        // 4-second safety watchdog: if anything hung in camera HAL, release capturing lock
        backgroundHandler?.postDelayed({
            if (isCapturing.compareAndSet(true, false)) {
                Log.w("CameraService", "Still capture watchdog timed out, restoring neutral UI state")
                pendingImage?.close()
                pendingImage = null
                pendingResult = null
                _uiState.value = _uiState.value.copy(isCapturing = false)
            }
        }, 4000L)
    } catch (e: Exception) {
        Log.e("CameraService", "Failed to execute still capture", e)
        _uiState.value = _uiState.value.copy(isCapturing = false)
        isCapturing.set(false)
    }
}

@Volatile
internal var lastTotalCaptureResult: TotalCaptureResult? = null

