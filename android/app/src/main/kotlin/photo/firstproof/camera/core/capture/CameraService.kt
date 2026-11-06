package photo.firstproof.camera.core.capture

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.ImageFormat
import android.graphics.Rect
import android.hardware.camera2.CameraCaptureSession
import android.hardware.camera2.CameraCharacteristics
import android.hardware.camera2.CameraDevice
import android.hardware.camera2.CameraManager
import android.hardware.camera2.CaptureRequest
import android.hardware.camera2.CaptureResult
import android.hardware.camera2.TotalCaptureResult
import android.media.Image
import android.media.ImageReader
import android.os.Handler
import android.os.HandlerThread
import android.util.Log
import android.util.Size
import android.view.Surface
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import photo.firstproof.camera.core.location.LocationService
import photo.firstproof.camera.core.storage.ProofStorageService
import uniffi.firstproof_engine.EditSettings
import java.util.concurrent.atomic.AtomicBoolean

/**
 * CameraService manages low-level Camera2 device lifecycle, streaming,
 * discrete prime switching, and pure 16-bit uncompressed Bayer RAW capture.
 */
class CameraService(
    private val context: Context,
    private val locationService: LocationService,
    private val storageService: ProofStorageService
) {

    private val cameraManager = context.getSystemService(Context.CAMERA_SERVICE) as CameraManager

    // Background thread for camera callbacks
    private var backgroundThread: HandlerThread? = null
    private var backgroundHandler: Handler? = null

    // Camera state
    private var cameraDevice: CameraDevice? = null
    private var captureSession: CameraCaptureSession? = null
    private var rawImageReader: ImageReader? = null
    private var previewSurface: Surface? = null

    // Active sensor metadata
    private var activeCameraId: String? = null
    private var activeCharacteristics: CameraCharacteristics? = null
    private var sensorActiveArraySize: Rect? = null

    // Exposure modes
    enum class ExposureMode {
        AUTO_PROGRAM, // Intelligent Optical Auto with handheld shutter floor
        MANUAL        // Tactile precision manual dials
    }

    // Focal length prime modes
    enum class PrimeMode(val displayLabel: String, val zoomFactor: Float) {
        ULTRA_WIDE_0_5X("0.5×", 0.5f),
        MAIN_1X("1×", 1.0f),
        IN_SENSOR_CROP_2X("2×", 2.0f),
        TELEPHOTO_5X("5×", 5.0f)
    }

    data class CameraUiState(
        val isReady: Boolean = false,
        val isCapturing: Boolean = false,
        val exposureMode: ExposureMode = ExposureMode.AUTO_PROGRAM,
        val activePrime: PrimeMode = PrimeMode.MAIN_1X,
        val exposureCompensationEv: Float = 0.0f,
        val manualIso: Int = 100,
        val manualExposureTimeNanos: Long = 1_000_000_000L / 250L, // 1/250s
        val isAeLocked: Boolean = false,
        val isAfLocked: Boolean = false,
        val lastCapturedStem: String? = null
    )

    private val _uiState = MutableStateFlow(CameraUiState())
    val uiState: StateFlow<CameraUiState> = _uiState.asStateFlow()

    private val isCapturing = AtomicBoolean(false)

    init {
        startBackgroundThread()
    }

    private fun startBackgroundThread() {
        val thread = HandlerThread("CameraBackgroundThread")
        thread.start()
        backgroundThread = thread
        backgroundHandler = Handler(thread.looper)
    }

    fun stopBackgroundThread() {
        backgroundThread?.quitSafely()
        try {
            backgroundThread?.join()
            backgroundThread = null
            backgroundHandler = null
        } catch (_: InterruptedException) {}
    }

    /**
     * Finds the primary rear camera supporting RAW_SENSOR.
     */
    fun findPrimaryRawCameraId(): String? {
        for (id in cameraManager.cameraIdList) {
            val chars = cameraManager.getCameraCharacteristics(id)
            val facing = chars.get(CameraCharacteristics.LENS_FACING)
            if (facing == CameraCharacteristics.LENS_FACING_BACK) {
                val caps = chars.get(CameraCharacteristics.REQUEST_AVAILABLE_CAPABILITIES) ?: intArrayOf()
                if (caps.contains(CameraCharacteristics.REQUEST_AVAILABLE_CAPABILITIES_RAW)) {
                    return id
                }
            }
        }
        return cameraManager.cameraIdList.firstOrNull()
    }

    /**
     * Opens the camera and sets up the raw reader and preview stream.
     */
    @SuppressLint("MissingPermission")
    fun startCamera(previewSurface: Surface, preferredPrime: PrimeMode = PrimeMode.MAIN_1X) {
        this.previewSurface = previewSurface
        val cameraId = findPrimaryRawCameraId() ?: return
        activeCameraId = cameraId

        val chars = cameraManager.getCameraCharacteristics(cameraId)
        activeCharacteristics = chars
        sensorActiveArraySize = chars.get(CameraCharacteristics.SENSOR_INFO_ACTIVE_ARRAY_SIZE)

        // Find largest RAW_SENSOR resolution supported
        val map = chars.get(CameraCharacteristics.SCALER_STREAM_CONFIGURATION_MAP)
        val rawSizes = map?.getOutputSizes(ImageFormat.RAW_SENSOR)
        val largestRawSize = rawSizes?.maxByOrNull { it.width * it.height } ?: Size(4032, 3024)

        // ImageReader for uncompressed 16-bit Bayer RAW
        val reader = ImageReader.newInstance(
            largestRawSize.width,
            largestRawSize.height,
            ImageFormat.RAW_SENSOR,
            3 // Max images for zero-lag pipeline
        )
        rawImageReader = reader

        cameraManager.openCamera(cameraId, object : CameraDevice.StateCallback() {
            override fun onOpened(camera: CameraDevice) {
                cameraDevice = camera
                createCaptureSession(preferredPrime)
            }

            override fun onDisconnected(camera: CameraDevice) {
                camera.close()
                cameraDevice = null
            }

            override fun onError(camera: CameraDevice, error: Int) {
                camera.close()
                cameraDevice = null
                Log.e("CameraService", "Camera open error: $error")
            }
        }, backgroundHandler)
    }

    private fun createCaptureSession(primeMode: PrimeMode) {
        val device = cameraDevice ?: return
        val reader = rawImageReader ?: return
        val surface = previewSurface ?: return

        device.createCaptureSession(
            listOf(surface, reader.surface),
            object : CameraCaptureSession.StateCallback() {
                override fun onConfigured(session: CameraCaptureSession) {
                    captureSession = session
                    _uiState.value = _uiState.value.copy(isReady = true, activePrime = primeMode)
                    startRepeatingPreview()
                }

                override fun onConfigureFailed(session: CameraCaptureSession) {
                    Log.e("CameraService", "Capture session configure failed")
                }
            },
            backgroundHandler
        )
    }

    /**
     * Starts repeating preview with zero-plastic invariants.
     */
    fun startRepeatingPreview() {
        val device = cameraDevice ?: return
        val session = captureSession ?: return
        val surface = previewSurface ?: return

        try {
            val previewBuilder = device.createCaptureRequest(CameraDevice.TEMPLATE_PREVIEW)
            previewBuilder.addTarget(surface)

            // Apply strict First Proof zero-plastic invariants
            PureRawConfig.applyZeroPlasticInvariants(previewBuilder)

            // Apply exposure mode
            applyExposureSettings(previewBuilder)

            // Apply prime / crop
            applyCropRegion(previewBuilder, _uiState.value.activePrime)

            session.setRepeatingRequest(previewBuilder.build(), null, backgroundHandler)
        } catch (e: Exception) {
            Log.e("CameraService", "Failed to start repeating preview", e)
        }
    }

    private fun applyExposureSettings(builder: CaptureRequest.Builder) {
        val state = _uiState.value
        when (state.exposureMode) {
            ExposureMode.AUTO_PROGRAM -> {
                builder.set(CaptureRequest.CONTROL_MODE, CaptureRequest.CONTROL_MODE_AUTO)
                builder.set(CaptureRequest.CONTROL_AE_MODE, CaptureRequest.CONTROL_AE_MODE_ON)
                builder.set(CaptureRequest.CONTROL_AE_LOCK, state.isAeLocked)

                // Exposure compensation (in steps)
                val chars = activeCharacteristics
                val range = chars?.get(CameraCharacteristics.CONTROL_AE_COMPENSATION_RANGE)
                val step = chars?.get(CameraCharacteristics.CONTROL_AE_COMPENSATION_STEP)
                if (range != null && step != null && step.toFloat() > 0f) {
                    val steps = (state.exposureCompensationEv / step.toFloat()).toInt()
                        .coerceIn(range.lower, range.upper)
                    builder.set(CaptureRequest.CONTROL_AE_EXPOSURE_COMPENSATION, steps)
                }
            }
            ExposureMode.MANUAL -> {
                builder.set(CaptureRequest.CONTROL_MODE, CaptureRequest.CONTROL_MODE_AUTO)
                builder.set(CaptureRequest.CONTROL_AE_MODE, CaptureRequest.CONTROL_AE_MODE_OFF)
                builder.set(CaptureRequest.SENSOR_SENSITIVITY, state.manualIso)
                builder.set(CaptureRequest.SENSOR_EXPOSURE_TIME, state.manualExposureTimeNanos)
            }
        }

        if (state.isAfLocked) {
            builder.set(CaptureRequest.CONTROL_AF_MODE, CaptureRequest.CONTROL_AF_MODE_AUTO)
            builder.set(CaptureRequest.CONTROL_AF_TRIGGER, CaptureRequest.CONTROL_AF_TRIGGER_IDLE)
        } else {
            builder.set(CaptureRequest.CONTROL_AF_MODE, CaptureRequest.CONTROL_AF_MODE_CONTINUOUS_PICTURE)
        }
    }

    private fun applyCropRegion(builder: CaptureRequest.Builder, prime: PrimeMode) {
        val activeArray = sensorActiveArraySize ?: return
        if (prime == PrimeMode.IN_SENSOR_CROP_2X) {
            // Unbinned center crop (2x optical in-sensor center crop)
            val cropW = activeArray.width() / 2
            val cropH = activeArray.height() / 2
            val cropX = activeArray.left + (activeArray.width() - cropW) / 2
            val cropY = activeArray.top + (activeArray.height() - cropH) / 2
            builder.set(CaptureRequest.SCALER_CROP_REGION, Rect(cropX, cropY, cropX + cropW, cropY + cropH))
        } else {
            // Full sensor active array
            builder.set(CaptureRequest.SCALER_CROP_REGION, activeArray)
        }
    }

    /**
     * Switches discrete prime focal length.
     */
    fun setPrimeMode(prime: PrimeMode) {
        _uiState.value = _uiState.value.copy(activePrime = prime)
        startRepeatingPreview()
    }

    /**
     * Sets exposure compensation in EV (-3.0 to +3.0 EV).
     */
    fun setExposureCompensation(ev: Float) {
        val clamped = ev.coerceIn(-3.0f, 3.0f)
        _uiState.value = _uiState.value.copy(exposureCompensationEv = clamped)
        startRepeatingPreview()
    }

    /**
     * Toggles between Auto Program and Manual exposure modes.
     */
    fun setExposureMode(mode: ExposureMode) {
        _uiState.value = _uiState.value.copy(exposureMode = mode)
        startRepeatingPreview()
    }

    /**
     * Sets manual ISO and shutter speed.
     */
    fun setManualExposure(iso: Int, exposureTimeNanos: Long) {
        _uiState.value = _uiState.value.copy(
            manualIso = iso,
            manualExposureTimeNanos = exposureTimeNanos
        )
        if (_uiState.value.exposureMode == ExposureMode.MANUAL) {
            startRepeatingPreview()
        }
    }

    /**
     * Toggles AE Lock.
     */
    fun toggleAeLock() {
        val newLocked = !_uiState.value.isAeLocked
        _uiState.value = _uiState.value.copy(isAeLocked = newLocked)
        startRepeatingPreview()
    }

    /**
     * Toggles AF Lock.
     */
    fun toggleAfLock() {
        val newLocked = !_uiState.value.isAfLocked
        _uiState.value = _uiState.value.copy(isAfLocked = newLocked)
        startRepeatingPreview()
    }

    /**
     * Captures a single, pure uncompressed 16-bit Bayer RAW frame.
     *
     * Invariant: Zero synthetic multi-frame stacking, edge sharpening, or denoising.
     */
    fun takePhoto(
        activeEdits: EditSettings,
        format: ProofStorageService.CaptureFormat = ProofStorageService.CaptureFormat.RAW_AND_PROOF_JPEG,
        onComplete: ((ProofStorageService.SaveResult) -> Unit)? = null
    ) {
        val device = cameraDevice ?: return
        val session = captureSession ?: return
        val reader = rawImageReader ?: return
        val chars = activeCharacteristics ?: return

        if (!isCapturing.compareAndSet(false, true)) {
            Log.w("CameraService", "Capture already in progress")
            return
        }

        _uiState.value = _uiState.value.copy(isCapturing = true)

        try {
            val captureBuilder = device.createCaptureRequest(CameraDevice.TEMPLATE_STILL_CAPTURE)
            captureBuilder.addTarget(reader.surface)

            // 1. Mandatory zero-plastic invariants
            PureRawConfig.applyZeroPlasticInvariants(captureBuilder)

            // 2. Exposure settings
            applyExposureSettings(captureBuilder)

            // 3. Focal crop
            applyCropRegion(captureBuilder, _uiState.value.activePrime)

            // Setup single-frame reader listener
            reader.setOnImageAvailableListener({ imgReader ->
                val image = imgReader.acquireNextImage()
                if (image != null) {
                    val location = locationService.getInstantLocation()
                    // Dispatched to storage service
                    storageService.processCapture(
                        rawImage = image,
                        characteristics = chars,
                        captureResult = lastTotalCaptureResult ?: return@setOnImageAvailableListener,
                        location = location,
                        edits = activeEdits,
                        format = format,
                        onComplete = { result ->
                            _uiState.value = _uiState.value.copy(
                                isCapturing = false,
                                lastCapturedStem = result.stem
                            )
                            isCapturing.set(false)
                            onComplete?.invoke(result)
                        }
                    )
                }
            }, backgroundHandler)

            // Submit single-frame capture request
            session.capture(captureBuilder.build(), object : CameraCaptureSession.CaptureCallback() {
                override fun onCaptureCompleted(
                    session: CameraCaptureSession,
                    request: CaptureRequest,
                    result: TotalCaptureResult
                ) {
                    lastTotalCaptureResult = result
                }

                override fun onCaptureFailed(
                    session: CameraCaptureSession,
                    request: CaptureRequest,
                    failure: android.hardware.camera2.CaptureFailure
                ) {
                    Log.e("CameraService", "Still capture failed: ${failure.reason}")
                    _uiState.value = _uiState.value.copy(isCapturing = false)
                    isCapturing.set(false)
                }
            }, backgroundHandler)

        } catch (e: Exception) {
            Log.e("CameraService", "Failed to execute still capture", e)
            _uiState.value = _uiState.value.copy(isCapturing = false)
            isCapturing.set(false)
        }
    }

    @Volatile
    private var lastTotalCaptureResult: TotalCaptureResult? = null

    fun closeCamera() {
        try {
            captureSession?.close()
            captureSession = null
            cameraDevice?.close()
            cameraDevice = null
            rawImageReader?.close()
            rawImageReader = null
            _uiState.value = _uiState.value.copy(isReady = false)
        } catch (e: Exception) {
            Log.e("CameraService", "Error closing camera", e)
        }
    }
}
