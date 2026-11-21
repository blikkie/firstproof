package photo.firstproof.camera.ui.main

import android.app.Application
import android.content.Context
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import photo.firstproof.camera.core.capture.CameraService
import photo.firstproof.camera.core.capture.DefaultEditSettings
import photo.firstproof.camera.core.culling.CullingItem
import photo.firstproof.camera.core.culling.CullingRepository
import photo.firstproof.camera.core.location.LocationService
import photo.firstproof.camera.core.share.ProofShareService
import photo.firstproof.camera.core.storage.ProofStorageService
import uniffi.firstproof_core.ImageMetadata
import uniffi.firstproof_core.XmpDataRecord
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
    CROP("Crop"),
    META("Meta")
}

enum class ProControlTab {
    EV,
    SHUTTER,
    ISO,
    FOCUS,
    WB
}

data class CameraPresetState(
    val emulsionArchetype: EmulsionArchetype = EmulsionArchetype.NONE,
    val remjetBacking: RemjetBackingMode = RemjetBackingMode.INTACT,
    val printMedia: PrintMediaMode = PrintMediaMode.NONE,
    val distortionCorrectionEnabled: Boolean = false,
    val chromaticAberrationEnabled: Boolean = true,
    val vignettingCorrectionEnabled: Boolean = false
) {
    val lensCorrectionEnabled: Boolean get() = distortionCorrectionEnabled

    fun toCaptureEdits(): EditSettings {
        val base = DefaultEditSettings.create(
            emulsionArchetype = emulsionArchetype,
            printMedia = printMedia
        )
        return base.copy(
            `remjetBacking` = remjetBacking,
            `lensCorrectionEnabled` = distortionCorrectionEnabled,
            `tcaCorrectionEnabled` = chromaticAberrationEnabled,
            `vignettingCorrectionEnabled` = vignettingCorrectionEnabled,
            `rotation` = 0,
            `flipHorizontal` = false,
            `flipVertical` = false
        )
    }
}

data class AppUiState(
    val appMode: AppMode = AppMode.CAMERA,
    val editCategory: EditCategory = EditCategory.FILM,
    val activeProTab: ProControlTab = ProControlTab.EV,
    val cameraPresets: CameraPresetState = CameraPresetState(),
    val activeEdits: EditSettings = DefaultEditSettings.create(),
    val captureFormat: ProofStorageService.CaptureFormat = ProofStorageService.CaptureFormat.RAW_AND_PROOF_JPEG,
    val cameraState: CameraService.CameraUiState = CameraService.CameraUiState(),
    val lastCapture: ProofStorageService.SaveResult? = null,
    val cullingItems: List<CullingItem> = emptyList(),
    val selectedCullingItem: CullingItem? = null,
    val activeMetadata: XmpDataRecord? = null,
    val activeExif: ImageMetadata? = null,
    val statusMessage: String? = null,
    val isFilmDrawerOpen: Boolean = false,
    val isPrintDrawerOpen: Boolean = false,
    val isFocusPeakingEnabled: Boolean = false,
    val isLoupeZoomActive: Boolean = false,
    val isZoneSystemExpanded: Boolean = true,
    val isQuickSettingsOpen: Boolean = false
) {
    val activeEmulsion: EmulsionArchetype get() = activeEdits.emulsionArchetype
    val remjetBacking: RemjetBackingMode get() = activeEdits.remjetBacking
    val activePrintMedia: PrintMediaMode get() = activeEdits.printMedia
    val pushPullEv: Float get() = activeEdits.emulsionExposure
}

class MainScreenViewModel(application: Application) : AndroidViewModel(application) {

    val locationService = LocationService(application)
    val storageService = ProofStorageService(application)
    val cameraService = CameraService(application, locationService, storageService)
    val cullingRepository = CullingRepository(storageService.getStorageDirectory())
    val shareService = ProofShareService(application)

    private val _uiState = MutableStateFlow(AppUiState())
    val uiState: StateFlow<AppUiState> = _uiState.asStateFlow()

    init {
        locationService.startListening()
        viewModelScope.launch {
            cameraService.uiState.collect { camState ->
                _uiState.value = _uiState.value.copy(cameraState = camState)
            }
        }
        refreshCullingItems()
    }

    override fun onCleared() {
        super.onCleared()
        locationService.stopListening()
        cameraService.closeCamera()
        cameraService.stopBackgroundThread()
    }

    private var pendingCaptureStem: String? = null
    private var loadedItemStem: String? = null

    fun isCameraMode(): Boolean = _uiState.value.appMode == AppMode.CAMERA

    fun triggerShutter() {
        if (_uiState.value.cameraState.isCapturing) return
        val currentEdits = _uiState.value.cameraPresets.toCaptureEdits()
        val currentFormat = _uiState.value.captureFormat

        _uiState.update { it.copy(statusMessage = null) }
        cameraService.takePhoto(
            activeEdits = currentEdits,
            format = currentFormat,
            onComplete = { result ->
                pendingCaptureStem = result.stem
                _uiState.update {
                    it.copy(
                        lastCapture = result,
                        statusMessage = null
                    )
                }
                refreshCullingItems(selectStem = result.stem)
            }
        )
    }

    fun setAppMode(mode: AppMode) {
        _uiState.update { it.copy(appMode = mode) }
        if (mode == AppMode.EDIT) {
            val targetStem =
                pendingCaptureStem ?: _uiState.value.lastCapture?.stem ?: _uiState.value.selectedCullingItem?.stem
            refreshCullingItems(selectStem = targetStem)
        }
    }

    private var persistEditsJob: Job? = null

    private fun scheduleAutoPersistEdits() {
        persistEditsJob?.cancel()
        val item = _uiState.value.selectedCullingItem ?: return
        val edits = _uiState.value.activeEdits
        persistEditsJob = viewModelScope.launch(Dispatchers.IO) {
            delay(400)
            cullingRepository.updateEdits(item, edits)
        }
    }

    private fun loadItemData(item: CullingItem) {
        viewModelScope.launch(Dispatchers.IO) {
            val xmpRecord = cullingRepository.readXmpRecord(item)
            val exif = cullingRepository.readExifMetadata(item)
            val edits = xmpRecord?.edits ?: DefaultEditSettings.create()

            withContext(Dispatchers.Main) {
                if (_uiState.value.selectedCullingItem?.stem == item.stem) {
                    loadedItemStem = item.stem
                    _uiState.update { current ->
                        current.copy(
                            activeEdits = edits,
                            activeMetadata = xmpRecord,
                            activeExif = exif
                        )
                    }
                }
            }
        }
    }

    fun refreshCullingItems(selectStem: String? = null) {
        viewModelScope.launch(Dispatchers.IO) {
            val items = cullingRepository.loadCaptures()
            val targetStem = selectStem ?: _uiState.value.selectedCullingItem?.stem
            val resolvedSelected = if (targetStem != null) {
                items.find { it.stem == targetStem } ?: items.firstOrNull()
            } else {
                items.firstOrNull()
            }
            val stemChanged = resolvedSelected?.stem != loadedItemStem
            _uiState.update { current ->
                current.copy(
                    cullingItems = items,
                    selectedCullingItem = resolvedSelected
                )
            }
            if (resolvedSelected != null && stemChanged) {
                loadItemData(resolvedSelected)
            }
        }
    }

    fun selectCullingItem(item: CullingItem) {
        if (_uiState.value.selectedCullingItem?.stem == item.stem && loadedItemStem == item.stem) return
        _uiState.update { it.copy(selectedCullingItem = item) }
        loadItemData(item)
    }

    fun selectNextCullingItem() {
        val items = _uiState.value.cullingItems
        if (items.isEmpty()) return
        val currentIndex = items.indexOfFirst { it.stem == _uiState.value.selectedCullingItem?.stem }
        if (currentIndex in 0 until items.size - 1) {
            selectCullingItem(items[currentIndex + 1])
        }
    }

    fun selectPreviousCullingItem() {
        val items = _uiState.value.cullingItems
        if (items.isEmpty()) return
        val currentIndex = items.indexOfFirst { it.stem == _uiState.value.selectedCullingItem?.stem }
        if (currentIndex > 0) {
            selectCullingItem(items[currentIndex - 1])
        }
    }

    fun setCullingRating(rating: Int) {
        val current = _uiState.value.selectedCullingItem ?: return
        val newRating = if (current.rating == rating) 0 else rating
        val updated = current.copy(rating = newRating)

        // Optimistic UI update
        val updatedList = _uiState.value.cullingItems.map { if (it.stem == current.stem) updated else it }
        _uiState.value = _uiState.value.copy(
            cullingItems = updatedList,
            selectedCullingItem = updated
        )

        viewModelScope.launch(Dispatchers.IO) {
            cullingRepository.updateRating(current, newRating)
        }
    }

    fun setCullingStatus(status: String) {
        val current = _uiState.value.selectedCullingItem ?: return
        val newStatus = if (current.status.equals(status, ignoreCase = true)) "NONE" else status
        val updated = current.copy(status = newStatus)

        // Optimistic UI update
        val updatedList = _uiState.value.cullingItems.map { if (it.stem == current.stem) updated else it }
        _uiState.value = _uiState.value.copy(
            cullingItems = updatedList,
            selectedCullingItem = updated
        )

        viewModelScope.launch(Dispatchers.IO) {
            cullingRepository.updateStatus(current, newStatus)
        }
    }

    fun shareCurrentProof(context: Context) {
        val current = _uiState.value.selectedCullingItem ?: return
        viewModelScope.launch(Dispatchers.IO) {
            val chooserIntent = shareService.createShareChooserIntent(current)
            if (chooserIntent != null) {
                chooserIntent.addFlags(android.content.Intent.FLAG_ACTIVITY_NEW_TASK)
                context.startActivity(chooserIntent)
            }
        }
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
        val isCamera = _uiState.value.appMode == AppMode.CAMERA
        val currentArchetype = if (isCamera) {
            _uiState.value.cameraPresets.emulsionArchetype
        } else {
            _uiState.value.activeEdits.emulsionArchetype
        }
        val currentRemjet = if (isCamera) {
            _uiState.value.cameraPresets.remjetBacking
        } else {
            _uiState.value.activeEdits.remjetBacking
        }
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
        if (isCamera) {
            setCameraEmulsion(nextChoice.archetype, nextChoice.remjet)
        } else {
            setEmulsion(nextChoice.archetype, nextChoice.remjet)
        }
    }

    fun setCameraEmulsion(archetype: EmulsionArchetype, remjet: RemjetBackingMode = RemjetBackingMode.INTACT) {
        _uiState.update { current ->
            current.copy(
                cameraPresets = current.cameraPresets.copy(
                    emulsionArchetype = archetype,
                    remjetBacking = remjet
                ),
                isFilmDrawerOpen = false
            )
        }
    }

    fun setCameraPrintMedia(printMedia: PrintMediaMode) {
        _uiState.update { current ->
            current.copy(
                cameraPresets = current.cameraPresets.copy(printMedia = printMedia),
                isPrintDrawerOpen = false
            )
        }
    }

    fun toggleCameraDistortionCorrection() {
        _uiState.update { current ->
            current.copy(
                cameraPresets = current.cameraPresets.copy(
                    distortionCorrectionEnabled = !current.cameraPresets.distortionCorrectionEnabled
                )
            )
        }
    }

    fun toggleCameraChromaticAberration() {
        _uiState.update { current ->
            current.copy(
                cameraPresets = current.cameraPresets.copy(
                    chromaticAberrationEnabled = !current.cameraPresets.chromaticAberrationEnabled
                )
            )
        }
    }

    fun toggleCameraVignettingCorrection() {
        _uiState.update { current ->
            current.copy(
                cameraPresets = current.cameraPresets.copy(
                    vignettingCorrectionEnabled = !current.cameraPresets.vignettingCorrectionEnabled
                )
            )
        }
    }

    fun toggleCameraLensCorrection() = toggleCameraDistortionCorrection()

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
        _uiState.update {
            it.copy(
                activeEdits = newEdits,
                isFilmDrawerOpen = false
            )
        }
        scheduleAutoPersistEdits()
    }

    fun toggleRemjetBacking() {
        val next = if (_uiState.value.activeEdits.remjetBacking == RemjetBackingMode.INTACT) {
            RemjetBackingMode.STRIPPED
        } else {
            RemjetBackingMode.INTACT
        }
        setRemjetBacking(next)
    }

    fun setRemjetBacking(mode: RemjetBackingMode) {
        val newEdits = _uiState.value.activeEdits.copy(`remjetBacking` = mode)
        _uiState.update {
            it.copy(activeEdits = newEdits)
        }
        scheduleAutoPersistEdits()
    }

    fun setPrintMedia(printMedia: PrintMediaMode) {
        val newEdits = _uiState.value.activeEdits.copy(`printMedia` = printMedia)
        _uiState.update {
            it.copy(
                activeEdits = newEdits,
                isPrintDrawerOpen = false
            )
        }
        scheduleAutoPersistEdits()
    }

    fun setPushPullEv(ev: Float) {
        val newEdits = _uiState.value.activeEdits.copy(`emulsionExposure` = ev)
        _uiState.update {
            it.copy(activeEdits = newEdits)
        }
        scheduleAutoPersistEdits()
    }

    fun updateExposure(exposure: Float) {
        val newEdits = _uiState.value.activeEdits.copy(`exposure` = exposure)
        _uiState.value = _uiState.value.copy(activeEdits = newEdits)
        scheduleAutoPersistEdits()
    }

    fun updateContrast(contrast: Float) {
        val newEdits = _uiState.value.activeEdits.copy(`contrast` = contrast)
        _uiState.value = _uiState.value.copy(activeEdits = newEdits)
        scheduleAutoPersistEdits()
    }

    fun updateHighlights(highlights: Float) {
        val newEdits = _uiState.value.activeEdits.copy(`highlights` = highlights)
        _uiState.value = _uiState.value.copy(activeEdits = newEdits)
        scheduleAutoPersistEdits()
    }

    fun updateShadows(shadows: Float) {
        val newEdits = _uiState.value.activeEdits.copy(`shadows` = shadows)
        _uiState.value = _uiState.value.copy(activeEdits = newEdits)
        scheduleAutoPersistEdits()
    }

    fun updateTemperature(kelvin: Float) {
        val newEdits = _uiState.value.activeEdits.copy(`temperature` = kelvin)
        _uiState.value = _uiState.value.copy(activeEdits = newEdits)
        scheduleAutoPersistEdits()
    }

    fun updateTint(tint: Float) {
        val newEdits = _uiState.value.activeEdits.copy(`tint` = tint)
        _uiState.value = _uiState.value.copy(activeEdits = newEdits)
        scheduleAutoPersistEdits()
    }

    fun updateWhites(whites: Float) {
        val newEdits = _uiState.value.activeEdits.copy(`whites` = whites)
        _uiState.value = _uiState.value.copy(activeEdits = newEdits)
        scheduleAutoPersistEdits()
    }

    fun updateBlacks(blacks: Float) {
        val newEdits = _uiState.value.activeEdits.copy(`blacks` = blacks)
        _uiState.value = _uiState.value.copy(activeEdits = newEdits)
        scheduleAutoPersistEdits()
    }

    fun updateVibrance(vibrance: Float) {
        val newEdits = _uiState.value.activeEdits.copy(`vibrance` = vibrance)
        _uiState.value = _uiState.value.copy(activeEdits = newEdits)
        scheduleAutoPersistEdits()
    }

    fun updateSaturation(saturation: Float) {
        val newEdits = _uiState.value.activeEdits.copy(`saturation` = saturation)
        _uiState.value = _uiState.value.copy(activeEdits = newEdits)
        scheduleAutoPersistEdits()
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

    fun setManualFocus(
        isManual: Boolean,
        distanceDiopters: Float = _uiState.value.cameraState.manualFocusDistanceDiopters
    ) {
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

    fun toggleDistortionCorrection() {
        val current = _uiState.value.activeEdits.lensCorrectionEnabled
        val newEdits = _uiState.value.activeEdits.copy(`lensCorrectionEnabled` = !current)
        _uiState.value = _uiState.value.copy(activeEdits = newEdits)
        scheduleAutoPersistEdits()
    }

    fun toggleChromaticAberration() {
        val current = _uiState.value.activeEdits.tcaCorrectionEnabled
        val newEdits = _uiState.value.activeEdits.copy(`tcaCorrectionEnabled` = !current)
        _uiState.value = _uiState.value.copy(activeEdits = newEdits)
        scheduleAutoPersistEdits()
    }

    fun toggleVignettingCorrection() {
        val current = _uiState.value.activeEdits.vignettingCorrectionEnabled
        val newEdits = _uiState.value.activeEdits.copy(`vignettingCorrectionEnabled` = !current)
        _uiState.value = _uiState.value.copy(activeEdits = newEdits)
        scheduleAutoPersistEdits()
    }

    fun toggleLensCorrection() = toggleDistortionCorrection()

    fun updateMetadata(
        title: String?,
        description: String?,
        creator: String?,
        copyright: String?,
        keywords: List<String>
    ) {
        val current = _uiState.value.selectedCullingItem ?: return
        viewModelScope.launch(Dispatchers.IO) {
            val success = cullingRepository.updateMetadata(
                item = current,
                title = title,
                description = description,
                creator = creator,
                copyright = copyright,
                keywords = keywords
            )
            if (success) {
                val updated = cullingRepository.readXmpRecord(current)
                withContext(Dispatchers.Main) {
                    _uiState.value = _uiState.value.copy(
                        activeMetadata = updated,
                        statusMessage = "Metadata saved"
                    )
                }
            }
        }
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
