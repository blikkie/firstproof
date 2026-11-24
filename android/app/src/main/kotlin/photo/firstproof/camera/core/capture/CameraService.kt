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
    private var previewSurfaceTexture: SurfaceTexture? = null

    // Facing & Hardware Prime Discovery
    private var rearCameraId: String? = null
    private var frontCameraId: String? = null
    private var currentFacing: Int = CameraCharacteristics.LENS_FACING_BACK
    private var activeCameraId: String? = null
    private var lastPreferredPrime: PrimeLens = PrimeLens.DEFAULT_1X

    // Active sensor metadata
    private var logicalCharacteristics: CameraCharacteristics? = null
    private var activeCharacteristics: CameraCharacteristics? = null
    private var sensorActiveArraySize: Rect? = null
    private var activePhysicalCameraId: String? = null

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

    private val _uiState = MutableStateFlow(CameraUiState())
    val uiState: StateFlow<CameraUiState> = _uiState.asStateFlow()

    private var currentRawResolutionPreference = RawResolutionPreference.OPTIMIZED_BINNED
    private var currentSensorResolutionInfo: SensorResolutionInfo? = null

    private var activeAfRegions: Array<MeteringRectangle>? = null
    private var activeAeRegions: Array<MeteringRectangle>? = null
    private var activeFaceDetectMode: Int = CaptureRequest.STATISTICS_FACE_DETECT_MODE_OFF
    private var tapResetRunnable: Runnable? = null

    // ML Kit Face Detection & Analysis Pipeline
    private var analysisImageReader: ImageReader? = null
    private val isAnalyzing = AtomicBoolean(false)
    private var analysisHandlerThread: HandlerThread? = null
    private var analysisHandler: Handler? = null

    private var faceAfRegions: Array<MeteringRectangle>? = null
    private var faceAeRegions: Array<MeteringRectangle>? = null
    private var lastSteeredFaceCenter: Pair<Float, Float>? = null
    private var lastSteeredTime = 0L

    private val faceDetector: FaceDetector by lazy {
        val options = FaceDetectorOptions.Builder()
            .setPerformanceMode(FaceDetectorOptions.PERFORMANCE_MODE_ACCURATE)
            .setLandmarkMode(FaceDetectorOptions.LANDMARK_MODE_NONE)
            .setClassificationMode(FaceDetectorOptions.CLASSIFICATION_MODE_NONE)
            .setMinFaceSize(0.15f)
            .enableTracking()
            .build()
        FaceDetection.getClient(options)
    }

    private val smoothedFaces = mutableMapOf<Int, DetectedFace>()
    private var lastFaceTimestamp = 0L

    @Volatile
    private var lastColorTransform: ColorSpaceTransform? = null
    @Volatile
    private var lastAwbGains: RggbChannelVector? = null

    // Dynamic exposure state for Shutter Priority (Tv) and ISO Priority (Sv)
    @Volatile
    private var dynamicIso: Int = 100
    @Volatile
    private var dynamicExposureTimeNanos: Long = 1_000_000_000L / 250L
    private var lastDynamicExposureUpdateTime = 0L

    private val previewCaptureCallback = object : CameraCaptureSession.CaptureCallback() {
        private var logCount = 0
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

    private val isCapturing = AtomicBoolean(false)

    // Physical orientation tracking (independent of system auto-rotate lock)
    private var physicalOrientationDegrees = run {
        val dm = context.getSystemService(DisplayManager::class.java)
        val rot = dm?.getDisplay(Display.DEFAULT_DISPLAY)?.rotation ?: Surface.ROTATION_0
        DeviceSensorGeometry.displayRotationToDegrees(rot)
    }

    private var orientationEventListener: OrientationEventListener? = null

    private fun startOrientationListener() {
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

    private fun stopOrientationListener() {
        orientationEventListener?.disable()
    }

    init {
        startBackgroundThread()
        discoverAvailableCameraDevices()
        startOrientationListener()
    }

    private fun startBackgroundThread() {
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

    /**
     * Discovers rear and front cameras, strictly gating front selfie mode behind RAW_SENSOR capability.
     */
    private fun discoverAvailableCameraDevices() {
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
    fun discoverOpticalLenses(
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

    private fun createCaptureSession(prime: PrimeLens) {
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
    fun startRepeatingPreview() {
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
            ExposureMode.SHUTTER_PRIORITY -> {
                builder.set(CaptureRequest.CONTROL_MODE, CaptureRequest.CONTROL_MODE_AUTO)
                builder.set(CaptureRequest.CONTROL_AE_MODE, CaptureRequest.CONTROL_AE_MODE_OFF)
                builder.set(CaptureRequest.SENSOR_EXPOSURE_TIME, state.manualExposureTimeNanos)
                builder.set(CaptureRequest.SENSOR_SENSITIVITY, dynamicIso)
            }
            ExposureMode.ISO_PRIORITY -> {
                builder.set(CaptureRequest.CONTROL_MODE, CaptureRequest.CONTROL_MODE_AUTO)
                builder.set(CaptureRequest.CONTROL_AE_MODE, CaptureRequest.CONTROL_AE_MODE_OFF)
                builder.set(CaptureRequest.SENSOR_EXPOSURE_TIME, dynamicExposureTimeNanos)
                builder.set(CaptureRequest.SENSOR_SENSITIVITY, state.manualIso)
            }
            ExposureMode.MANUAL -> {
                builder.set(CaptureRequest.CONTROL_MODE, CaptureRequest.CONTROL_MODE_AUTO)
                builder.set(CaptureRequest.CONTROL_AE_MODE, CaptureRequest.CONTROL_AE_MODE_OFF)
                builder.set(CaptureRequest.SENSOR_SENSITIVITY, state.manualIso)
                builder.set(CaptureRequest.SENSOR_EXPOSURE_TIME, state.manualExposureTimeNanos)
            }
        }

        // 3A AF & AE Metering Regions & Manual Focus
        val maxAf = activeCharacteristics?.get(CameraCharacteristics.CONTROL_MAX_REGIONS_AF) ?: 0
        val maxAe = activeCharacteristics?.get(CameraCharacteristics.CONTROL_MAX_REGIONS_AE) ?: 0

        val regionsAf = activeAfRegions ?: (if (state.isFacePriorityEnabled) faceAfRegions else null)
        val regionsAe = activeAeRegions ?: (if (state.isFacePriorityEnabled) faceAeRegions else null)

        if (state.isManualFocus) {
            builder.set(CaptureRequest.CONTROL_AF_MODE, CaptureRequest.CONTROL_AF_MODE_OFF)
            builder.set(CaptureRequest.LENS_FOCUS_DISTANCE, state.manualFocusDistanceDiopters)
        } else if (activeAfRegions != null && maxAf > 0) {
            builder.set(CaptureRequest.CONTROL_AF_REGIONS, activeAfRegions)
            builder.set(CaptureRequest.CONTROL_AF_MODE, CaptureRequest.CONTROL_AF_MODE_AUTO)
        } else if (state.isAfLocked) {
            builder.set(CaptureRequest.CONTROL_AF_MODE, CaptureRequest.CONTROL_AF_MODE_AUTO)
            builder.set(CaptureRequest.CONTROL_AF_TRIGGER, CaptureRequest.CONTROL_AF_TRIGGER_IDLE)
        } else if (regionsAf != null && maxAf > 0) {
            builder.set(CaptureRequest.CONTROL_AF_REGIONS, regionsAf)
            builder.set(CaptureRequest.CONTROL_AF_MODE, CaptureRequest.CONTROL_AF_MODE_CONTINUOUS_PICTURE)
        } else {
            builder.set(CaptureRequest.CONTROL_AF_MODE, CaptureRequest.CONTROL_AF_MODE_CONTINUOUS_PICTURE)
        }

        // Apply AE regions based on metering mode and face priority:
        if (state.meteringMode == photo.firstproof.camera.core.exposure.MeteringMode.SPOT && maxAe > 0) {
            val crop = getCurrentCropRegion()
            val sensorRot = activeCharacteristics?.get(CameraCharacteristics.SENSOR_ORIENTATION) ?: 90
            val isFront = state.isFrontFacing
            val spotX = state.focusPoint?.normalizedX ?: 0.5f
            val spotY = state.focusPoint?.normalizedY ?: 0.5f
            val spotRect = FocusMeteringCalculator.calculateMeteringRectangle(
                normalizedX = spotX,
                normalizedY = spotY,
                cropRegion = crop,
                sensorOrientation = sensorRot,
                isFrontFacing = isFront,
                boxSizePercent = 0.08f,
                weight = 1000
            )
            builder.set(CaptureRequest.CONTROL_AE_REGIONS, arrayOf(spotRect))
        } else if (state.meteringMode == photo.firstproof.camera.core.exposure.MeteringMode.CENTER_WEIGHTED && maxAe > 0) {
            val crop = getCurrentCropRegion()
            val sensorRot = activeCharacteristics?.get(CameraCharacteristics.SENSOR_ORIENTATION) ?: 90
            val isFront = state.isFrontFacing
            val centerRect = FocusMeteringCalculator.calculateMeteringRectangle(
                normalizedX = 0.5f,
                normalizedY = 0.5f,
                cropRegion = crop,
                sensorOrientation = sensorRot,
                isFrontFacing = isFront,
                boxSizePercent = 0.35f,
                weight = 1000
            )
            builder.set(CaptureRequest.CONTROL_AE_REGIONS, arrayOf(centerRect))
        } else if (regionsAe != null && maxAe > 0) {
            builder.set(CaptureRequest.CONTROL_AE_REGIONS, regionsAe)
        }

        // White Balance Mode & Manual Kelvin
        if (state.isManualWb) {
            builder.set(CaptureRequest.CONTROL_AWB_MODE, CaptureRequest.CONTROL_AWB_MODE_OFF)
            builder.set(CaptureRequest.COLOR_CORRECTION_MODE, CaptureRequest.COLOR_CORRECTION_MODE_TRANSFORM_MATRIX)
            val gains = kelvinToRggbGains(state.manualKelvin, lastAwbGains)
            builder.set(CaptureRequest.COLOR_CORRECTION_GAINS, gains)
            val transform = lastColorTransform
                ?: activeCharacteristics?.get(CameraCharacteristics.SENSOR_COLOR_TRANSFORM1)
                ?: defaultIdentityColorTransform
            builder.set(CaptureRequest.COLOR_CORRECTION_TRANSFORM, transform)
        } else {
            builder.set(CaptureRequest.CONTROL_AWB_MODE, CaptureRequest.CONTROL_AWB_MODE_AUTO)
        }

        // Hardware face hints:
        // When STATISTICS_FACE_DETECT_MODE is active, Android Camera2 HALs may override or ignore
        // CONTROL_AE_REGIONS and CONTROL_AF_REGIONS in favor of the driver's internal face detector.
        // Because we use ML Kit for stable on-device tracking, keeping this OFF ensures the ISP
        // strictly honors faceAeRegions and faceAfRegions.
        builder.set(CaptureRequest.STATISTICS_FACE_DETECT_MODE, CaptureRequest.STATISTICS_FACE_DETECT_MODE_OFF)
    }

    private fun onAnalysisImageAvailable(reader: ImageReader) {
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

    private fun processDynamicExposure(image: Image, state: CameraUiState) {
        val now = System.currentTimeMillis()
        if (now - lastDynamicExposureUpdateTime < 150L) return

        val yPlane = try {
            image.planes[0]
        } catch (e: Exception) {
            null
        } ?: return

        val buffer = yPlane.buffer
        val rowStride = yPlane.rowStride
        val pixelStride = yPlane.pixelStride
        val w = image.width
        val h = image.height

        val startX = (w * 0.20).toInt()
        val endX = (w * 0.80).toInt()
        val startY = (h * 0.20).toInt()
        val endY = (h * 0.80).toInt()
        val stepX = maxOf(1, (endX - startX) / 20)
        val stepY = maxOf(1, (endY - startY) / 20)

        var sum = 0L
        var count = 0
        for (y in startY until endY step stepY) {
            val rowOffset = y * rowStride
            for (x in startX until endX step stepX) {
                val p = buffer.get(rowOffset + x * pixelStride).toInt() and 0xFF
                sum += p
                count++
            }
        }
        if (count == 0) return
        val currentLuma = sum.toFloat() / count.toFloat()

        // 18% standard middle grey in perceptual sRGB is ~118/255.
        val evFactor = Math.pow(2.0, state.exposureCompensationEv.toDouble() / 2.5).toFloat()
        val targetLuma = (118f * evFactor).coerceIn(30f, 220f)

        // Deadband threshold: if within ~8% of target luminance, hold steady
        val diff = currentLuma - targetLuma
        if (kotlin.math.abs(diff) < 9.0f) {
            return
        }

        val ratio = (targetLuma / maxOf(1.0f, currentLuma)).coerceIn(0.5f, 2.0f)
        val damping = 0.35f
        var dampedRatio = 1.0f + (ratio - 1.0f) * damping

        // If Highlight-Weighted ETTR is active, modulate dampedRatio by the ETTR adjustment ratio
        // to strictly anchor the 99.5th percentile highlights below sensor non-linearity ceiling
        if (state.meteringMode == photo.firstproof.camera.core.exposure.MeteringMode.HIGHLIGHT_WEIGHTED) {
            val ettrRatio = state.zoneSystemTelemetry?.ettrAdjustmentRatio ?: 1.0f
            dampedRatio *= ettrRatio
        }

        when (state.exposureMode) {
            ExposureMode.SHUTTER_PRIORITY -> {
                val isoRange = activeCharacteristics?.get(CameraCharacteristics.SENSOR_INFO_SENSITIVITY_RANGE)
                val minIso = isoRange?.lower ?: 50
                val maxIso = isoRange?.upper ?: 12800
                val newIso = (dynamicIso * dampedRatio).roundToInt().coerceIn(minIso, maxIso)
                if (newIso != dynamicIso) {
                    dynamicIso = newIso
                    lastDynamicExposureUpdateTime = now
                    _uiState.value = _uiState.value.copy(lastMeasuredIso = newIso)
                    backgroundHandler?.post { startRepeatingPreview() }
                }
            }
            ExposureMode.ISO_PRIORITY -> {
                val expRange = activeCharacteristics?.get(CameraCharacteristics.SENSOR_INFO_EXPOSURE_TIME_RANGE)
                val minExp = expRange?.lower ?: (1_000_000_000L / 32000L)
                val maxExp = expRange?.upper ?: 30_000_000_000L
                val newExp = (dynamicExposureTimeNanos * dampedRatio).toLong().coerceIn(minExp, maxExp)
                if (newExp != dynamicExposureTimeNanos) {
                    dynamicExposureTimeNanos = newExp
                    lastDynamicExposureUpdateTime = now
                    _uiState.value = _uiState.value.copy(lastMeasuredExposureTimeNanos = newExp)
                    backgroundHandler?.post { startRepeatingPreview() }
                }
            }
            else -> {}
        }
    }

    private fun isFaceLumaSufficient(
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

    private fun handleMlKitFaces(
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

    private fun steerAfAeToPrimaryFace(face: DetectedFace) {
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

    private fun clearFaceAfAeRegions() {
        if (faceAfRegions == null && faceAeRegions == null) return
        faceAfRegions = null
        faceAeRegions = null
        lastSteeredFaceCenter = null
        backgroundHandler?.post {
            applyRepeatingFaceAfAe()
        }
    }

    private fun applyRepeatingFaceAfAe(triggerPrecapture: Boolean = false) {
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

    fun getCurrentCropRegion(): Rect {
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

    fun tapToFocus(normalizedX: Float, normalizedY: Float) {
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

    fun resetFocusAndMetering() {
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

    fun setFacePriorityEnabled(enabled: Boolean) {
        if (_uiState.value.isFacePriorityEnabled == enabled) return
        _uiState.value = _uiState.value.copy(isFacePriorityEnabled = enabled)
        if (!enabled) {
            smoothedFaces.clear()
            _uiState.value = _uiState.value.copy(detectedFaces = emptyList())
            clearFaceAfAeRegions()
        }
        startRepeatingPreview()
    }

    private fun applyCropRegion(builder: CaptureRequest.Builder, prime: PrimeLens) {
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
    fun setPrimeLens(prime: PrimeLens) {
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
    fun toggleCameraFacing() {
        val frontId = frontCameraId ?: return
        val rearId = rearCameraId ?: return

        val nextFacing = if (currentFacing == CameraCharacteristics.LENS_FACING_BACK) {
            CameraCharacteristics.LENS_FACING_FRONT
        } else {
            CameraCharacteristics.LENS_FACING_BACK
        }

        setCameraFacing(nextFacing)
    }

    fun setCameraFacing(facing: Int) {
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

    /**
     * Sets exposure compensation in EV (-3.0 to +3.0 EV).
     */
    fun setExposureCompensation(ev: Float) {
        val clamped = ev.coerceIn(-3.0f, 3.0f)
        _uiState.value = _uiState.value.copy(exposureCompensationEv = clamped)
        startRepeatingPreview()
    }

    /**
     * Toggles exposure modes or applies a target mode.
     */
    fun setExposureMode(mode: ExposureMode) {
        when (mode) {
            ExposureMode.AUTO_PROGRAM -> {
                _uiState.value = _uiState.value.copy(
                    isManualShutter = false,
                    isManualIso = false,
                    exposureMode = ExposureMode.AUTO_PROGRAM
                )
            }
            ExposureMode.SHUTTER_PRIORITY -> {
                _uiState.value = _uiState.value.copy(
                    isManualShutter = true,
                    isManualIso = false,
                    exposureMode = ExposureMode.SHUTTER_PRIORITY
                )
            }
            ExposureMode.ISO_PRIORITY -> {
                _uiState.value = _uiState.value.copy(
                    isManualShutter = false,
                    isManualIso = true,
                    exposureMode = ExposureMode.ISO_PRIORITY
                )
            }
            ExposureMode.MANUAL -> {
                _uiState.value = _uiState.value.copy(
                    isManualShutter = true,
                    isManualIso = true,
                    manualExposureTimeNanos = _uiState.value.lastMeasuredExposureTimeNanos,
                    manualIso = _uiState.value.lastMeasuredIso,
                    exposureMode = ExposureMode.MANUAL
                )
            }
        }
        startRepeatingPreview()
    }

    /**
     * Sets manual ISO and shutter speed (Full Manual).
     */
    fun setManualExposure(iso: Int, exposureTimeNanos: Long) {
        _uiState.value = _uiState.value.copy(
            isManualShutter = true,
            isManualIso = true,
            manualIso = iso,
            manualExposureTimeNanos = exposureTimeNanos,
            exposureMode = ExposureMode.MANUAL
        )
        startRepeatingPreview()
    }

    /**
     * Sets manual shutter speed. If ISO is currently auto, preserves dynamic auto ISO (Shutter Priority).
     */
    fun setManualShutterSpeed(nanos: Long) {
        val lastExp = _uiState.value.lastMeasuredExposureTimeNanos.coerceAtLeast(1_000_000L)
        val lastIso = _uiState.value.lastMeasuredIso.coerceIn(50, 12800)
        if (!_uiState.value.isManualIso) {
            val targetIso = ((lastIso.toDouble() * lastExp.toDouble()) / nanos.toDouble()).roundToInt()
            val isoRange = activeCharacteristics?.get(CameraCharacteristics.SENSOR_INFO_SENSITIVITY_RANGE)
            val minIso = isoRange?.lower ?: 50
            val maxIso = isoRange?.upper ?: 12800
            dynamicIso = targetIso.coerceIn(minIso, maxIso)
            _uiState.value = _uiState.value.copy(
                isManualShutter = true,
                manualExposureTimeNanos = nanos,
                lastMeasuredIso = dynamicIso,
                exposureMode = determineExposureMode(true, false)
            )
        } else {
            _uiState.value = _uiState.value.copy(
                isManualShutter = true,
                manualExposureTimeNanos = nanos,
                exposureMode = determineExposureMode(true, true)
            )
        }
        startRepeatingPreview()
    }

    /**
     * Restores automatic shutter speed.
     */
    fun setAutoShutter() {
        _uiState.value = _uiState.value.copy(
            isManualShutter = false,
            exposureMode = determineExposureMode(false, _uiState.value.isManualIso)
        )
        startRepeatingPreview()
    }

    /**
     * Sets manual ISO. If shutter is currently auto, preserves dynamic auto shutter speed (ISO Priority).
     */
    fun setManualIso(iso: Int) {
        val lastExp = _uiState.value.lastMeasuredExposureTimeNanos.coerceAtLeast(1_000_000L)
        val lastIso = _uiState.value.lastMeasuredIso.coerceIn(50, 12800)
        if (!_uiState.value.isManualShutter) {
            val targetExp = ((lastExp.toDouble() * lastIso.toDouble()) / iso.toDouble()).toLong()
            val expRange = activeCharacteristics?.get(CameraCharacteristics.SENSOR_INFO_EXPOSURE_TIME_RANGE)
            val minExp = expRange?.lower ?: (1_000_000_000L / 32000L)
            val maxExp = expRange?.upper ?: 30_000_000_000L
            dynamicExposureTimeNanos = targetExp.coerceIn(minExp, maxExp)
            _uiState.value = _uiState.value.copy(
                isManualIso = true,
                manualIso = iso,
                lastMeasuredExposureTimeNanos = dynamicExposureTimeNanos,
                exposureMode = determineExposureMode(false, true)
            )
        } else {
            _uiState.value = _uiState.value.copy(
                isManualIso = true,
                manualIso = iso,
                exposureMode = determineExposureMode(true, true)
            )
        }
        startRepeatingPreview()
    }

    /**
     * Restores automatic ISO sensitivity.
     */
    fun setAutoIso() {
        _uiState.value = _uiState.value.copy(
            isManualIso = false,
            exposureMode = determineExposureMode(_uiState.value.isManualShutter, false)
        )
        startRepeatingPreview()
    }

    /**
     * Sets manual focus distance (in diopters, 0.0f = infinity).
     */
    fun setManualFocus(isManual: Boolean, distanceDiopters: Float = _uiState.value.manualFocusDistanceDiopters) {
        val clamped = distanceDiopters.coerceIn(0.0f, _uiState.value.minFocusDistanceDiopters)
        _uiState.value = _uiState.value.copy(
            isManualFocus = isManual,
            manualFocusDistanceDiopters = clamped,
            focusPoint = if (isManual) null else _uiState.value.focusPoint
        )
        if (isManual) {
            tapResetRunnable?.let { backgroundHandler?.removeCallbacks(it) }
            tapResetRunnable = null
            activeAfRegions = null
        }
        startRepeatingPreview()
    }

    /**
     * Sets manual White Balance in Kelvin (2000K to 20000K on Perceptual Mired scale).
     */
    fun setManualWb(isManual: Boolean, kelvin: Int = _uiState.value.manualKelvin) {
        val clamped = kelvin.coerceIn(2000, 20000)
        _uiState.value = _uiState.value.copy(
            isManualWb = isManual,
            manualKelvin = clamped
        )
        startRepeatingPreview()
    }

    /**
     * Cycles through the available [MeteringMode]s (MULTI_ZONE -> CENTER_WEIGHTED -> SPOT -> HIGHLIGHT_WEIGHTED).
     */
    fun cycleMeteringMode() {
        val current = _uiState.value.meteringMode
        val values = photo.firstproof.camera.core.exposure.MeteringMode.entries
        val next = values[(current.ordinal + 1) % values.size]
        setMeteringMode(next)
    }

    /**
     * Sets the active [MeteringMode].
     */
    fun setMeteringMode(mode: photo.firstproof.camera.core.exposure.MeteringMode) {
        if (_uiState.value.meteringMode == mode) return
        _uiState.value = _uiState.value.copy(meteringMode = mode)
        startRepeatingPreview()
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
     * Toggles both continuous AE and AF Lock together (typical camera half-press / AE-L/AF-L lock).
     */
    fun toggleAeAfLock() {
        val currentlyLocked = _uiState.value.isAeLocked || _uiState.value.isAfLocked
        val newLocked = !currentlyLocked
        _uiState.value = _uiState.value.copy(
            isAeLocked = newLocked,
            isAfLocked = newLocked
        )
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
    private var lastTotalCaptureResult: TotalCaptureResult? = null

    fun setRawResolutionPreference(preference: RawResolutionPreference) {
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

    fun toggleRawResolution() {
        val resInfo = currentSensorResolutionInfo ?: return
        if (!resInfo.isFullSensorAvailable) return
        val nextPref = if (currentRawResolutionPreference == RawResolutionPreference.OPTIMIZED_BINNED) {
            RawResolutionPreference.FULL_SENSOR
        } else {
            RawResolutionPreference.OPTIMIZED_BINNED
        }
        setRawResolutionPreference(nextPref)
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
