package photo.firstproof.camera.ui.main

import android.app.Application
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import photo.firstproof.camera.core.capture.CameraService
import photo.firstproof.camera.core.capture.DefaultEditSettings
import photo.firstproof.camera.core.location.LocationService
import photo.firstproof.camera.core.storage.ProofStorageService
import uniffi.firstproof_engine.EditSettings
import uniffi.firstproof_engine.EmulsionArchetype
import uniffi.firstproof_engine.PrintMediaMode
import uniffi.firstproof_engine.RemjetBackingMode

enum class AppMode {
    CAMERA,
    EDIT
}

enum class EditCategory(val label: String) {
    FILM("Film"),
    PRINT("Print"),
    TONE("Tone"),
    COLOR("Color"),
    OPTICS("Optics"),
    CROP("Crop")
}

enum class ProControlTab {
    EV,
    SHUTTER,
    ISO,
    FOCUS,
    WB
}

data class AppUiState(
    val appMode: AppMode = AppMode.CAMERA,
    val editCategory: EditCategory = EditCategory.FILM,
    val activeProTab: ProControlTab = ProControlTab.EV,
    val activeEdits: EditSettings = DefaultEditSettings.create(),
    val activeEmulsion: EmulsionArchetype = EmulsionArchetype.NONE,
    val remjetBacking: RemjetBackingMode = RemjetBackingMode.INTACT,
    val activePrintMedia: PrintMediaMode = PrintMediaMode.NONE,
    val pushPullEv: Float = 0.0f,
    val captureFormat: ProofStorageService.CaptureFormat = ProofStorageService.CaptureFormat.RAW_AND_PROOF_JPEG,
    val cameraState: CameraService.CameraUiState = CameraService.CameraUiState(),
    val lastCapture: ProofStorageService.SaveResult? = null,
    val statusMessage: String? = null,
    val isFilmDrawerOpen: Boolean = false,
    val isPrintDrawerOpen: Boolean = false,
    val isFocusPeakingEnabled: Boolean = false,
    val isLoupeZoomActive: Boolean = false,
    val isZoneSystemExpanded: Boolean = true,
    val isQuickSettingsOpen: Boolean = false
)

class MainScreenViewModel(application: Application) : AndroidViewModel(application) {

    val locationService = LocationService(application)
    val storageService = ProofStorageService(application)
    val cameraService = CameraService(application, locationService, storageService)

    private val _uiState = MutableStateFlow(AppUiState())
    val uiState: StateFlow<AppUiState> = _uiState.asStateFlow()

    init {
        locationService.startListening()
        viewModelScope.launch {
            cameraService.uiState.collect { camState ->
                _uiState.value = _uiState.value.copy(cameraState = camState)
            }
        }
    }

    override fun onCleared() {
        super.onCleared()
        locationService.stopListening()
        cameraService.closeCamera()
        cameraService.stopBackgroundThread()
    }

    fun isCameraMode(): Boolean = _uiState.value.appMode == AppMode.CAMERA

    fun triggerShutter() {
        if (_uiState.value.cameraState.isCapturing) return
        val currentEdits = _uiState.value.activeEdits
        val currentFormat = _uiState.value.captureFormat

        _uiState.value = _uiState.value.copy(statusMessage = null)
        cameraService.takePhoto(
            activeEdits = currentEdits,
            format = currentFormat,
            onComplete = { result ->
                _uiState.value = _uiState.value.copy(
                    lastCapture = result,
                    statusMessage = null
                )
            }
        )
    }

    fun setAppMode(mode: AppMode) {
        _uiState.value = _uiState.value.copy(appMode = mode)
    }

    fun setEditCategory(category: EditCategory) {
        _uiState.value = _uiState.value.copy(editCategory = category)
    }

    fun setFilmDrawerOpen(isOpen: Boolean) {
        _uiState.value = _uiState.value.copy(isFilmDrawerOpen = isOpen)
    }

    fun setPrintDrawerOpen(isOpen: Boolean) {
        _uiState.value = _uiState.value.copy(isPrintDrawerOpen = isOpen)
    }

    fun setQuickSettingsOpen(isOpen: Boolean) {
        _uiState.value = _uiState.value.copy(isQuickSettingsOpen = isOpen)
    }

    fun toggleZoneSystem() {
        _uiState.value = _uiState.value.copy(isZoneSystemExpanded = !_uiState.value.isZoneSystemExpanded)
    }

    fun setZoneSystemExpanded(expanded: Boolean) {
        _uiState.value = _uiState.value.copy(isZoneSystemExpanded = expanded)
    }

    fun cycleEmulsion(forward: Boolean = true) {
        val currentArchetype = _uiState.value.activeEmulsion
        val currentRemjet = _uiState.value.remjetBacking
        val choices = photo.firstproof.camera.ui.common.FilmStockChoices
        val currentIndex = choices.indexOfFirst {
            it.archetype == currentArchetype && it.remjet == currentRemjet
        }.let { if (it >= 0) it else 0 }

        val nextIndex = if (forward) {
            (currentIndex + 1) % choices.size
        } else {
            (currentIndex - 1 + choices.size) % choices.size
        }
        val nextChoice = choices[nextIndex]
        setEmulsion(nextChoice.archetype, nextChoice.remjet)
    }

    fun onResume() {
        cameraService.resumeCamera()
    }

    fun onPause() {
        cameraService.closeCamera()
    }

    fun setEmulsion(archetype: EmulsionArchetype, remjet: RemjetBackingMode = RemjetBackingMode.INTACT) {
        val newEdits = _uiState.value.activeEdits.copy(
            `emulsionArchetype` = archetype,
            `remjetBacking` = remjet
        )
        _uiState.value = _uiState.value.copy(
            activeEmulsion = archetype,
            remjetBacking = remjet,
            activeEdits = newEdits,
            isFilmDrawerOpen = false
        )
    }

    fun toggleRemjetBacking() {
        val next = if (_uiState.value.remjetBacking == RemjetBackingMode.INTACT) {
            RemjetBackingMode.STRIPPED
        } else {
            RemjetBackingMode.INTACT
        }
        setRemjetBacking(next)
    }

    fun setRemjetBacking(mode: RemjetBackingMode) {
        val newEdits = _uiState.value.activeEdits.copy(`remjetBacking` = mode)
        _uiState.value = _uiState.value.copy(
            remjetBacking = mode,
            activeEdits = newEdits
        )
    }

    fun setPrintMedia(printMedia: PrintMediaMode) {
        val newEdits = _uiState.value.activeEdits.copy(`printMedia` = printMedia)
        _uiState.value = _uiState.value.copy(
            activePrintMedia = printMedia,
            activeEdits = newEdits,
            isPrintDrawerOpen = false
        )
    }

    fun setPushPullEv(ev: Float) {
        val newEdits = _uiState.value.activeEdits.copy(`emulsionExposure` = ev)
        _uiState.value = _uiState.value.copy(
            pushPullEv = ev,
            activeEdits = newEdits
        )
    }

    fun updateExposure(exposure: Float) {
        val newEdits = _uiState.value.activeEdits.copy(`exposure` = exposure)
        _uiState.value = _uiState.value.copy(activeEdits = newEdits)
    }

    fun updateContrast(contrast: Float) {
        val newEdits = _uiState.value.activeEdits.copy(`contrast` = contrast)
        _uiState.value = _uiState.value.copy(activeEdits = newEdits)
    }

    fun updateHighlights(highlights: Float) {
        val newEdits = _uiState.value.activeEdits.copy(`highlights` = highlights)
        _uiState.value = _uiState.value.copy(activeEdits = newEdits)
    }

    fun updateShadows(shadows: Float) {
        val newEdits = _uiState.value.activeEdits.copy(`shadows` = shadows)
        _uiState.value = _uiState.value.copy(activeEdits = newEdits)
    }

    fun updateTemperature(kelvin: Float) {
        val newEdits = _uiState.value.activeEdits.copy(`temperature` = kelvin)
        _uiState.value = _uiState.value.copy(activeEdits = newEdits)
    }

    fun updateTint(tint: Float) {
        val newEdits = _uiState.value.activeEdits.copy(`tint` = tint)
        _uiState.value = _uiState.value.copy(activeEdits = newEdits)
    }

    fun updateWhites(whites: Float) {
        val newEdits = _uiState.value.activeEdits.copy(`whites` = whites)
        _uiState.value = _uiState.value.copy(activeEdits = newEdits)
    }

    fun updateBlacks(blacks: Float) {
        val newEdits = _uiState.value.activeEdits.copy(`blacks` = blacks)
        _uiState.value = _uiState.value.copy(activeEdits = newEdits)
    }

    fun updateVibrance(vibrance: Float) {
        val newEdits = _uiState.value.activeEdits.copy(`vibrance` = vibrance)
        _uiState.value = _uiState.value.copy(activeEdits = newEdits)
    }

    fun updateSaturation(saturation: Float) {
        val newEdits = _uiState.value.activeEdits.copy(`saturation` = saturation)
        _uiState.value = _uiState.value.copy(activeEdits = newEdits)
    }

    fun setPrime(prime: photo.firstproof.camera.core.capture.PrimeLens) {
        cameraService.setPrimeLens(prime)
    }

    fun toggleCameraFacing() {
        cameraService.toggleCameraFacing()
    }

    fun setExposureCompensation(ev: Float) {
        cameraService.setExposureCompensation(ev)
    }

    fun toggleExposureMode() {
        val current = _uiState.value.cameraState.exposureMode
        val next = if (current == CameraService.ExposureMode.AUTO_PROGRAM) {
            CameraService.ExposureMode.MANUAL
        } else {
            CameraService.ExposureMode.AUTO_PROGRAM
        }
        cameraService.setExposureMode(next)
    }

    fun toggleAeLock() {
        cameraService.toggleAeLock()
    }

    fun toggleAfLock() {
        cameraService.toggleAfLock()
    }

    fun toggleAeAfLock() {
        cameraService.toggleAeAfLock()
    }

    fun setProControlTab(tab: ProControlTab) {
        _uiState.value = _uiState.value.copy(activeProTab = tab)
    }

    fun setManualShutterSpeed(nanos: Long) {
        cameraService.setManualShutterSpeed(nanos)
    }

    fun setAutoShutter() {
        cameraService.setAutoShutter()
    }

    fun setManualIso(iso: Int) {
        cameraService.setManualIso(iso)
    }

    fun setAutoIso() {
        cameraService.setAutoIso()
    }

    fun setManualFocus(isManual: Boolean, distanceDiopters: Float = _uiState.value.cameraState.manualFocusDistanceDiopters) {
        cameraService.setManualFocus(isManual, distanceDiopters)
    }

    fun toggleFocusPeaking() {
        _uiState.value = _uiState.value.copy(isFocusPeakingEnabled = !_uiState.value.isFocusPeakingEnabled)
    }

    fun cycleMeteringMode() {
        cameraService.cycleMeteringMode()
    }

    fun setMeteringMode(mode: photo.firstproof.camera.core.exposure.MeteringMode) {
        cameraService.setMeteringMode(mode)
    }

    fun setFocusPeakingEnabled(enabled: Boolean) {
        _uiState.value = _uiState.value.copy(isFocusPeakingEnabled = enabled)
    }

    fun setLoupeZoomActive(active: Boolean) {
        _uiState.value = _uiState.value.copy(isLoupeZoomActive = active)
    }

    fun toggleLoupeZoom() {
        _uiState.value = _uiState.value.copy(isLoupeZoomActive = !_uiState.value.isLoupeZoomActive)
    }

    fun setManualWb(isManual: Boolean, kelvin: Int = _uiState.value.cameraState.manualKelvin) {
        cameraService.setManualWb(isManual, kelvin)
    }

    fun toggleLensCorrection() {
        val current = _uiState.value.activeEdits.lensCorrectionEnabled
        val newEdits = _uiState.value.activeEdits.copy(`lensCorrectionEnabled` = !current)
        _uiState.value = _uiState.value.copy(activeEdits = newEdits)
    }

    fun setCaptureFormat(format: ProofStorageService.CaptureFormat) {
        _uiState.value = _uiState.value.copy(captureFormat = format)
    }

    fun toggleRawResolution() {
        cameraService.toggleRawResolution()
    }

    fun setRawResolutionPreference(preference: CameraService.RawResolutionPreference) {
        cameraService.setRawResolutionPreference(preference)
    }

    fun tapToFocus(normalizedX: Float, normalizedY: Float) {
        cameraService.tapToFocus(normalizedX, normalizedY)
    }

    fun resetFocusAndMetering() {
        cameraService.resetFocusAndMetering()
    }

    fun setFacePriorityEnabled(enabled: Boolean) {
        cameraService.setFacePriorityEnabled(enabled)
    }

    fun toggleFacePriority() {
        val current = _uiState.value.cameraState.isFacePriorityEnabled
        cameraService.setFacePriorityEnabled(!current)
    }
}
