package photo.firstproof.camera.core.capture

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.ImageFormat
import android.graphics.Rect
import android.graphics.RectF
import android.graphics.SurfaceTexture
import android.hardware.camera2.params.MeteringRectangle
import android.hardware.SensorManager
import android.hardware.display.DisplayManager
import android.hardware.camera2.CameraCaptureSession
import android.hardware.camera2.CameraCharacteristics
import android.hardware.camera2.CameraDevice
import android.hardware.camera2.CameraManager
import android.hardware.camera2.CameraMetadata
import android.hardware.camera2.CaptureRequest
import android.hardware.camera2.CaptureResult
import android.hardware.camera2.TotalCaptureResult
import android.hardware.camera2.params.ColorSpaceTransform
import android.hardware.camera2.params.OutputConfiguration
import android.hardware.camera2.params.RggbChannelVector
import android.hardware.camera2.params.SessionConfiguration
import android.media.ExifInterface
import android.media.Image
import android.media.ImageReader
import android.os.Handler
import android.os.HandlerThread
import android.util.Log
import android.util.Size
import android.view.OrientationEventListener
import java.util.Locale
import kotlin.math.roundToInt
import android.view.Display
import android.view.Surface
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import photo.firstproof.camera.core.location.LocationService
import photo.firstproof.camera.core.storage.ProofStorageService
import uniffi.firstproof_engine.EditSettings
import java.util.concurrent.atomic.AtomicBoolean
import com.google.mlkit.vision.common.InputImage
import com.google.mlkit.vision.face.Face
import com.google.mlkit.vision.face.FaceDetection
import com.google.mlkit.vision.face.FaceDetector
import com.google.mlkit.vision.face.FaceDetectorOptions

/**
 * CameraService manages low-level Camera2 device lifecycle, multi-camera physical routing,
 * dynamic prime discovery across fragmented Android devices, and pure 16-bit uncompressed
 * Bayer RAW capture with First Proof zero-plastic invariants.
 */
class CameraService(
    internal val context: Context,
    internal val locationService: LocationService,
    internal val storageService: ProofStorageService
) {

    internal val cameraManager = context.getSystemService(Context.CAMERA_SERVICE) as CameraManager

    // Background thread for camera callbacks
    internal var backgroundThread: HandlerThread? = null
    internal var backgroundHandler: Handler? = null

    // Camera state
    internal var cameraDevice: CameraDevice? = null
    internal var captureSession: CameraCaptureSession? = null
    internal var rawImageReader: ImageReader? = null
    internal var previewSurface: Surface? = null
    internal var previewSurfaceTexture: SurfaceTexture? = null

    // Facing & Hardware Prime Discovery
    internal var rearCameraId: String? = null
    internal var frontCameraId: String? = null
    internal var currentFacing: Int = CameraCharacteristics.LENS_FACING_BACK
    internal var activeCameraId: String? = null
    internal var lastPreferredPrime: PrimeLens = PrimeLens.DEFAULT_1X

    // Active sensor metadata
    internal var logicalCharacteristics: CameraCharacteristics? = null
    internal var activeCharacteristics: CameraCharacteristics? = null
    internal var sensorActiveArraySize: Rect? = null
    internal var activePhysicalCameraId: String? = null

    // Exposure modes
    enum class ExposureMode(val label: String) {
        AUTO_PROGRAM("AUTO"),      // Intelligent Optical Auto with handheld shutter floor
        SHUTTER_PRIORITY("S"),     // Manual shutter speed, dynamic floating ISO
        ISO_PRIORITY("Sv"),        // Manual ISO sensitivity, dynamic floating shutter
        MANUAL("M")                // Fully manual shutter and ISO
    }

    enum class RawResolutionPreference {
        OPTIMIZED_BINNED, // Authentic hardware-binned pure Bayer negative (lowest noise, authentic Bayer color)
        FULL_SENSOR       // Full unbinned sensor resolution (maximum spatial detail)
    }

    data class SensorResolutionInfo(
        val binnedWidth: Int,
        val binnedHeight: Int,
        val fullWidth: Int? = null,
        val fullHeight: Int? = null,
        val activePreference: RawResolutionPreference = RawResolutionPreference.OPTIMIZED_BINNED
    ) {
        val binnedSize: Size
            get() = Size(binnedWidth, binnedHeight)

        val fullSensorSize: Size?
            get() = if (fullWidth != null && fullHeight != null) Size(fullWidth, fullHeight) else null

        val isFullSensorAvailable: Boolean
            get() = fullWidth != null && fullHeight != null && (fullWidth.toLong() * fullHeight.toLong() > binnedWidth.toLong() * binnedHeight.toLong() * 1.5)

        val activeWidth: Int
            get() = if (activePreference == RawResolutionPreference.FULL_SENSOR && fullWidth != null) fullWidth else binnedWidth

        val activeHeight: Int
            get() = if (activePreference == RawResolutionPreference.FULL_SENSOR && fullHeight != null) fullHeight else binnedHeight

        val activeSize: Size
            get() = Size(activeWidth, activeHeight)

        val activeMegapixels: Float
            get() = (activeWidth.toDouble() * activeHeight.toDouble() / 1_000_000.0).toFloat()

        val binnedMegapixels: Float
            get() = (binnedWidth.toDouble() * binnedHeight.toDouble() / 1_000_000.0).toFloat()

        val fullMegapixels: Float?
            get() = if (fullWidth != null && fullHeight != null) {
                (fullWidth.toDouble() * fullHeight.toDouble() / 1_000_000.0).toFloat()
            } else null

        fun formatMegapixels(mp: Float): String {
            val rounded10th = (mp * 10f).roundToInt() / 10f
            return if (rounded10th % 1.0f == 0.0f) {
                "${rounded10th.toInt()} MP"
            } else {
                String.format(Locale.US, "%.1f MP", rounded10th)
            }
        }

        val activeLabel: String
            get() = formatMegapixels(activeMegapixels)

        val binnedLabel: String
            get() = formatMegapixels(binnedMegapixels)

        val fullLabel: String?
            get() = fullMegapixels?.let { formatMegapixels(it) }
    }

    enum class FocusState {
        IDLE,
        SCANNING,
        FOCUSED,
        UNFOCUSED
    }

    data class FocusPoint(
        val normalizedX: Float,
        val normalizedY: Float,
        val state: FocusState = FocusState.SCANNING,
        val isManualTap: Boolean = true,
        val timestamp: Long = System.currentTimeMillis()
    )

    data class DetectedFace(
        val bounds: RectF,
        val id: Int = -1,
        val score: Int = 0
    )

    data class CameraUiState(
        val isReady: Boolean = false,
        val isCapturing: Boolean = false,
        val exposureMode: ExposureMode = ExposureMode.AUTO_PROGRAM,
        val availablePrimes: List<PrimeLens> = listOf(PrimeLens.DEFAULT_1X),
        val activePrime: PrimeLens = PrimeLens.DEFAULT_1X,
        val hasFrontRawCamera: Boolean = false,
        val isFrontFacing: Boolean = false,
        val exposureCompensationEv: Float = 0.0f,
        val isManualShutter: Boolean = false,
        val manualExposureTimeNanos: Long = 1_000_000_000L / 250L, // 1/250s
        val isManualIso: Boolean = false,
        val manualIso: Int = 100,
        val isAeLocked: Boolean = false,
        val isAfLocked: Boolean = false,
        val lastCapturedStem: String? = null,
        val deviceOrientationDegrees: Int = 0,
        val sensorResolutionInfo: SensorResolutionInfo? = null,
        val rawResolutionPreference: RawResolutionPreference = RawResolutionPreference.OPTIMIZED_BINNED,
        val focusPoint: FocusPoint? = null,
        val detectedFaces: List<DetectedFace> = emptyList(),
        val isFaceDetectionSupported: Boolean = true,
        val isFacePriorityEnabled: Boolean = true,
        val isManualFocus: Boolean = false,
        val manualFocusDistanceDiopters: Float = 0.0f, // 0.0f = infinity
        val minFocusDistanceDiopters: Float = 10.0f,
        val isManualWb: Boolean = false,
        val manualKelvin: Int = 5500, // 2000K to 20000K (Perceptual Mired scale)
        val lastMeasuredIso: Int = 100,
        val lastMeasuredExposureTimeNanos: Long = 1_000_000_000L / 250L,
        val meteringMode: photo.firstproof.camera.core.exposure.MeteringMode = photo.firstproof.camera.core.exposure.MeteringMode.MULTI_ZONE,
        val zoneSystemTelemetry: photo.firstproof.camera.core.exposure.ZoneSystemTelemetry? = null
    )

    internal val _uiState = MutableStateFlow(CameraUiState())
    val uiState: StateFlow<CameraUiState> = _uiState.asStateFlow()

    internal var currentRawResolutionPreference = RawResolutionPreference.OPTIMIZED_BINNED
    internal var currentSensorResolutionInfo: SensorResolutionInfo? = null

    internal var activeAfRegions: Array<MeteringRectangle>? = null
    internal var activeAeRegions: Array<MeteringRectangle>? = null
    internal var activeFaceDetectMode: Int = CaptureRequest.STATISTICS_FACE_DETECT_MODE_OFF
    internal var tapResetRunnable: Runnable? = null

    // ML Kit Face Detection & Analysis Pipeline
    internal var analysisImageReader: ImageReader? = null
    internal val isAnalyzing = AtomicBoolean(false)
    internal var analysisHandlerThread: HandlerThread? = null
    internal var analysisHandler: Handler? = null

    internal var faceAfRegions: Array<MeteringRectangle>? = null
    internal var faceAeRegions: Array<MeteringRectangle>? = null
    internal var lastSteeredFaceCenter: Pair<Float, Float>? = null
    internal var lastSteeredTime = 0L

    internal val faceDetector: FaceDetector by lazy {
        val options = FaceDetectorOptions.Builder()
            .setPerformanceMode(FaceDetectorOptions.PERFORMANCE_MODE_ACCURATE)
            .setLandmarkMode(FaceDetectorOptions.LANDMARK_MODE_NONE)
            .setClassificationMode(FaceDetectorOptions.CLASSIFICATION_MODE_NONE)
            .setMinFaceSize(0.15f)
            .enableTracking()
            .build()
        FaceDetection.getClient(options)
    }

    internal val smoothedFaces = mutableMapOf<Int, DetectedFace>()
    internal var lastFaceTimestamp = 0L

    @Volatile
    internal var lastColorTransform: ColorSpaceTransform? = null
    @Volatile
    internal var lastAwbGains: RggbChannelVector? = null

    // Dynamic exposure state for Shutter Priority (Tv) and ISO Priority (Sv)
    @Volatile
    internal var dynamicIso: Int = 100
    @Volatile
    internal var dynamicExposureTimeNanos: Long = 1_000_000_000L / 250L
    internal var lastDynamicExposureUpdateTime = 0L

    internal val previewCaptureCallback = object : CameraCaptureSession.CaptureCallback() {
        internal var logCount = 0
        override fun onCaptureCompleted(
            session: CameraCaptureSession,
            request: CaptureRequest,
            result: TotalCaptureResult
        ) {
            lastTotalCaptureResult = result

            // Cache ISP color transform and AWB gains to support manual white balance
            val currentTransform = result.get(CaptureResult.COLOR_CORRECTION_TRANSFORM)
            if (currentTransform != null) {
                lastColorTransform = currentTransform
            }
            val currentGains = result.get(CaptureResult.COLOR_CORRECTION_GAINS)
            if (currentGains != null && !_uiState.value.isManualWb) {
                lastAwbGains = currentGains
            }

            // AF state tracking for active manual focus point
            val afState = result.get(CaptureResult.CONTROL_AF_STATE)
            val currentPoint = _uiState.value.focusPoint
            if (currentPoint != null && currentPoint.isManualTap && afState != null) {
                val newFocusState = when (afState) {
                    CaptureResult.CONTROL_AF_STATE_FOCUSED_LOCKED -> FocusState.FOCUSED
                    CaptureResult.CONTROL_AF_STATE_NOT_FOCUSED_LOCKED -> FocusState.UNFOCUSED
                    CaptureResult.CONTROL_AF_STATE_ACTIVE_SCAN,
                    CaptureResult.CONTROL_AF_STATE_PASSIVE_SCAN -> FocusState.SCANNING
                    else -> currentPoint.state
                }
                if (newFocusState != currentPoint.state) {
                    _uiState.value = _uiState.value.copy(
                        focusPoint = currentPoint.copy(state = newFocusState)
                    )
                }
            }

            // Real-time sensor exposure telemetry
            val measuredIso = result.get(CaptureResult.SENSOR_SENSITIVITY)
            val measuredExp = result.get(CaptureResult.SENSOR_EXPOSURE_TIME)
            if (measuredIso != null && measuredExp != null) {
                if (_uiState.value.exposureMode == ExposureMode.AUTO_PROGRAM) {
                    dynamicIso = measuredIso
                    dynamicExposureTimeNanos = measuredExp
                }
                val currentReportedIso = when (_uiState.value.exposureMode) {
                    ExposureMode.SHUTTER_PRIORITY -> dynamicIso
                    ExposureMode.MANUAL -> _uiState.value.manualIso
                    else -> measuredIso
                }
                val currentReportedExp = when (_uiState.value.exposureMode) {
                    ExposureMode.ISO_PRIORITY -> dynamicExposureTimeNanos
                    ExposureMode.MANUAL -> _uiState.value.manualExposureTimeNanos
                    else -> measuredExp
                }
                if (currentReportedIso != _uiState.value.lastMeasuredIso || currentReportedExp != _uiState.value.lastMeasuredExposureTimeNanos) {
                    _uiState.value = _uiState.value.copy(
                        lastMeasuredIso = currentReportedIso,
                        lastMeasuredExposureTimeNanos = currentReportedExp
                    )
                }
            }

            if (logCount++ % 30 == 0) {
                val activePhysicalId = result.get(CaptureResult.LOGICAL_MULTI_CAMERA_ACTIVE_PHYSICAL_ID)
                val zoom = result.get(CaptureResult.CONTROL_ZOOM_RATIO)
                val focal = result.get(CaptureResult.LENS_FOCAL_LENGTH)
                val crop = result.get(CaptureResult.SCALER_CROP_REGION)
                Log.i("CameraService", "Preview Frame: activePhysical=$activePhysicalId, zoom=$zoom, focal=$focal, crop=$crop, afState=$afState, faces=${_uiState.value.detectedFaces.size}")
            }
        }
    }

    internal val isCapturing = AtomicBoolean(false)

    // Physical orientation tracking (independent of system auto-rotate lock)
    internal var physicalOrientationDegrees = run {
        val dm = context.getSystemService(DisplayManager::class.java)
        val rot = dm?.getDisplay(Display.DEFAULT_DISPLAY)?.rotation ?: Surface.ROTATION_0
        DeviceSensorGeometry.displayRotationToDegrees(rot)
    }

    internal var orientationEventListener: OrientationEventListener? = null

    internal fun startOrientationListener() {
        if (orientationEventListener == null) {
            orientationEventListener = object : OrientationEventListener(context, SensorManager.SENSOR_DELAY_UI) {
                override fun onOrientationChanged(orientation: Int) {
                    if (orientation == ORIENTATION_UNKNOWN) return
                    val degrees = DeviceSensorGeometry.orientationSensorToDegrees(
                        orientation = orientation,
                        fallbackDegrees = physicalOrientationDegrees
                    )
                    if (degrees != physicalOrientationDegrees) {
                        physicalOrientationDegrees = degrees
                        _uiState.value = _uiState.value.copy(deviceOrientationDegrees = degrees)
                    }
                }
            }
        }
        if (orientationEventListener?.canDetectOrientation() == true) {
            orientationEventListener?.enable()
        }
    }

    internal fun stopOrientationListener() {
        orientationEventListener?.disable()
    }

    init {
        startBackgroundThread()
        discoverAvailableCameraDevices()
        startOrientationListener()
    }

    internal fun startBackgroundThread() {
        val thread = HandlerThread("CameraBackgroundThread")
        thread.start()
        backgroundThread = thread
        backgroundHandler = Handler(thread.looper)

        val analysisThread = HandlerThread("CameraAnalysisThread")
        analysisThread.start()
        analysisHandlerThread = analysisThread
        analysisHandler = Handler(analysisThread.looper)
    }

    fun stopBackgroundThread() {
        stopOrientationListener()
        backgroundThread?.quitSafely()
        try {
            backgroundThread?.join()
            backgroundThread = null
            backgroundHandler = null
        } catch (e: InterruptedException) { Thread.currentThread().interrupt(); Log.w("CameraService", "Interrupted joining camera thread: ${e.message}") }

        analysisHandlerThread?.quitSafely()
        try {
            analysisHandlerThread?.join()
            analysisHandlerThread = null
            analysisHandler = null
        } catch (e: InterruptedException) { Thread.currentThread().interrupt(); Log.w("CameraService", "Interrupted joining analysis thread: ${e.message}") }
    }


    @SuppressLint("MissingPermission")
    fun startCamera(
        previewSurface: Surface,
        surfaceTexture: SurfaceTexture? = null,
        preferredPrime: PrimeLens = lastPreferredPrime
    ) {
        if (cameraDevice != null) {
            closeCamera()
        }

        this.previewSurface = previewSurface
        if (surfaceTexture != null) {
            this.previewSurfaceTexture = surfaceTexture
        }
        this.lastPreferredPrime = preferredPrime

        val cameraId = activeCameraId ?: (if (currentFacing == CameraCharacteristics.LENS_FACING_FRONT) frontCameraId else rearCameraId) ?: return
        activeCameraId = cameraId

        val chars = cameraManager.getCameraCharacteristics(cameraId)
        logicalCharacteristics = chars
        activeCharacteristics = chars
        sensorActiveArraySize = chars.get(CameraCharacteristics.SENSOR_INFO_ACTIVE_ARRAY_SIZE)

        // Compute available primes for this active camera
        val isFront = (currentFacing == CameraCharacteristics.LENS_FACING_FRONT)
        val lenses = discoverOpticalLenses(cameraId, chars)
        val primes = PrimeLensCalculator.computePrimes(cameraId, lenses, isFrontFacing = isFront)

        // Match preferred prime or pick 1x default
        val selectedPrime = primes.find { it.id == preferredPrime.id }
            ?: primes.find { it.zoomFactor == 1.0f && it.inSensorCropFactor == 1.0f }
            ?: primes.firstOrNull()
            ?: PrimeLens.DEFAULT_1X

        lastPreferredPrime = selectedPrime
        val minFocus = chars.get(CameraCharacteristics.LENS_INFO_MINIMUM_FOCUS_DISTANCE)
        _uiState.value = _uiState.value.copy(
            availablePrimes = primes,
            activePrime = selectedPrime,
            hasFrontRawCamera = frontCameraId != null,
            isFrontFacing = isFront,
            minFocusDistanceDiopters = if (minFocus != null && minFocus > 0f) minFocus else 10.0f
        )

        Log.i("CameraService", "Opening camera '$cameraId' (facing=$currentFacing) with activePrime=${selectedPrime.displayLabel} (id=${selectedPrime.id})")

        cameraManager.openCamera(cameraId, object : CameraDevice.StateCallback() {
            override fun onOpened(camera: CameraDevice) {
                cameraDevice = camera
                createCaptureSession(selectedPrime)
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

    /**
     * Resumes camera preview on activity resume after sleep or backgrounding.
     */
    fun resumeCamera() {
        startOrientationListener()
        val surface = previewSurface ?: return
        startCamera(surface, previewSurfaceTexture, lastPreferredPrime)
    }


    fun closeCamera() {
        stopOrientationListener()
        try {
            captureSession?.close()
            captureSession = null
            cameraDevice?.close()
            cameraDevice = null
            rawImageReader?.close()
            rawImageReader = null
            analysisImageReader?.close()
            analysisImageReader = null
            _uiState.value = _uiState.value.copy(isReady = false)
        } catch (e: Exception) {
            Log.e("CameraService", "Error closing camera", e)
        }
    }

    companion object {
        typealias WhiteBalanceGains = photo.firstproof.camera.core.exposure.ColorTemperature.WhiteBalanceGains

        val ShutterSpeeds get() = photo.firstproof.camera.core.exposure.ExposureLadders.ShutterSpeeds
        val IsoLadder get() = photo.firstproof.camera.core.exposure.ExposureLadders.IsoLadder
        val defaultIdentityColorTransform get() = photo.firstproof.camera.core.exposure.ColorTemperature.defaultIdentityColorTransform

        fun computeKelvinGains(kelvin: Int) = photo.firstproof.camera.core.exposure.ColorTemperature.computeKelvinGains(kelvin)
        fun kelvinToRggbGains(kelvin: Int, baselineGains: android.hardware.camera2.params.RggbChannelVector? = null) =
            photo.firstproof.camera.core.exposure.ColorTemperature.kelvinToRggbGains(kelvin, baselineGains)
        fun kelvinToMiredNorm(kelvin: Double) = photo.firstproof.camera.core.exposure.ColorTemperature.kelvinToMiredNorm(kelvin)
        fun miredNormToKelvin(norm: Float) = photo.firstproof.camera.core.exposure.ColorTemperature.miredNormToKelvin(norm)
        fun formatShutterSpeed(nanos: Long) = photo.firstproof.camera.core.exposure.ExposureLadders.formatShutterSpeed(nanos)
        fun determineExposureMode(isManualShutter: Boolean, isManualIso: Boolean) =
            photo.firstproof.camera.core.exposure.ExposureModeSolver.determineExposureMode(isManualShutter, isManualIso)
        fun formatFocusDistance(diopters: Float) = photo.firstproof.camera.core.focus.FocusCalculator.formatFocusDistance(diopters)
    }
}
