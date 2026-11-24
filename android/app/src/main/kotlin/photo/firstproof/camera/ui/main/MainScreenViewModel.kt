package photo.firstproof.camera.ui.main

import android.app.Application
import android.content.Context
import android.util.Log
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
import photo.firstproof.camera.core.share.ExportShareOptions
import photo.firstproof.camera.core.share.ProofShareService
import photo.firstproof.camera.core.storage.ProofStorageService
import photo.firstproof.camera.core.darkroom.ToneCurveChannel
import photo.firstproof.camera.core.darkroom.ToneCurveLutPacker
import photo.firstproof.camera.ui.common.getCalibratedGrainDefaults
import uniffi.firstproof_core.AutoAdjustments
import uniffi.firstproof_core.ImageMetadata
import uniffi.firstproof_core.RawPreviewRecord
import uniffi.firstproof_core.XmpDataRecord
import uniffi.firstproof_core.computeAutoAdjustments
import uniffi.firstproof_core.computeAutoAdjustmentsFromBuffer
import uniffi.firstproof_core.computeAutoWhiteBalance
import uniffi.firstproof_core.computeAutoWhiteBalanceFromBuffer
import uniffi.firstproof_core.computeEvHistogram
import uniffi.firstproof_core.computeEvHistogramActive
import uniffi.firstproof_core.getWhiteBalancePresetValues
import uniffi.firstproof_engine.EditSettings
import uniffi.firstproof_engine.EmulsionArchetype
import uniffi.firstproof_engine.EmulsionFormat
import uniffi.firstproof_engine.EmulsionGrainMode
import uniffi.firstproof_engine.EnlargerFilterMode
import uniffi.firstproof_engine.EvHistogramRecord
import uniffi.firstproof_engine.PrintMediaMode
import uniffi.firstproof_engine.RemjetBackingMode
import uniffi.firstproof_engine.ToneCurvesRecord
import uniffi.firstproof_engine.WhiteBalancePreset
import uniffi.firstproof_engine.WhiteBalanceResult

enum class AppMode {
    CAMERA,
    EDIT
}

enum class EditCategory(val label: String) {
    TONE("Tone"),
    CURVE("Curve"),
    COLOR("Color"),
    MEDIA("Media"),
    DETAIL("Detail"),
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
    val editCategory: EditCategory = EditCategory.TONE,
    val activeProTab: ProControlTab = ProControlTab.EV,
    val cameraPresets: CameraPresetState = CameraPresetState(),
    val activeEdits: EditSettings = DefaultEditSettings.create(),
    val darkroomAsShotTemperature: Float = 5500.0f,
    val darkroomAsShotTint: Float = 0.0f,
    val isComputingAutoTone: Boolean = false,
    val isComputingAutoWb: Boolean = false,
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
    val isQuickSettingsOpen: Boolean = false,
    val isExportSheetOpen: Boolean = false,
    val exportOptions: ExportShareOptions = ExportShareOptions(),
    val exportErrorMessage: String? = null,
    val isSharingProof: Boolean = false,
    val histogramRecord: EvHistogramRecord? = null,
    val isHistogramExpanded: Boolean = true,
    val isClippingOverlayActive: Boolean = false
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
    private var loadDataJob: Job? = null
    private var autoToneJob: Job? = null
    private var autoWbJob: Job? = null
    private var histogramDebounceJob: Job? = null
    private var activeRawPreview: Pair<String, RawPreviewRecord>? = null

    fun onRawPreviewLoaded(stem: String, record: RawPreviewRecord?) {
        activeRawPreview = if (record != null && stem.isNotEmpty()) stem to record else null
        if (record != null && stem.isNotEmpty()) {
            if (_uiState.value.selectedCullingItem?.stem == stem && loadedItemStem == stem) {
                scheduleHistogramUpdate(immediate = true)
            }
        } else {
            histogramDebounceJob?.cancel()
            if (_uiState.value.selectedCullingItem?.stem == stem || stem.isEmpty()) {
                _uiState.update { it.copy(histogramRecord = null) }
            }
        }
    }

    fun toggleHistogramExpanded() {
        val expanded = !_uiState.value.isHistogramExpanded
        _uiState.update { it.copy(isHistogramExpanded = expanded) }
        if (expanded) {
            scheduleHistogramUpdate(immediate = true)
        } else {
            histogramDebounceJob?.cancel()
        }
    }

    fun toggleClippingOverlay() {
        _uiState.update { it.copy(isClippingOverlayActive = !it.isClippingOverlayActive) }
    }

    private fun scheduleHistogramUpdate(immediate: Boolean = false, debounceMs: Long = 28L) {
        histogramDebounceJob?.cancel()
        val state = _uiState.value
        if (!state.isHistogramExpanded) return
        val item = state.selectedCullingItem ?: return
        if (loadedItemStem != item.stem) return
        val cached = activeRawPreview?.takeIf { it.first == item.stem }?.second
        val edits = state.activeEdits
        histogramDebounceJob = viewModelScope.launch(Dispatchers.Default) {
            if (!immediate) {
                delay(debounceMs)
            }
            val record = computeHistogramForEdits(edits, cached)
            withContext(Dispatchers.Main) {
                val currentState = _uiState.value
                if (currentState.selectedCullingItem?.stem == item.stem && currentState.isHistogramExpanded) {
                    _uiState.update { it.copy(histogramRecord = record) }
                }
            }
        }
    }

    fun updateToneCurves(curves: ToneCurvesRecord) {
        _uiState.update { it.copy(activeEdits = it.activeEdits.copy(`curves` = curves)) }
        scheduleAutoPersistEdits()
    }

    fun resetToneCurveChannel(channel: ToneCurveChannel) {
        _uiState.update { it.copy(activeEdits = resetToneCurveChannelOnEdits(it.activeEdits, channel)) }
        scheduleAutoPersistEdits()
    }

    fun resetAllToneCurves() {
        _uiState.update { it.copy(activeEdits = resetAllToneCurvesOnEdits(it.activeEdits)) }
        scheduleAutoPersistEdits()
    }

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
        loadDataJob?.cancel()
        autoToneJob?.cancel()
        autoWbJob?.cancel()
        loadDataJob = viewModelScope.launch(Dispatchers.IO) {
            val xmpRecord = cullingRepository.readXmpRecord(item)
            val exif = cullingRepository.readExifMetadata(item)

            val orientationDecoded = exif?.orientation?.let {
                try { uniffi.firstproof_core.decodeExifOrientation(it) } catch (e: Exception) {
                    Log.w("MainScreenViewModel", "Failed decoding EXIF orientation for ${item.stem}: ${e.message}"); null
                }
            }
            val exifRotation = orientationDecoded?.rotation ?: 0
            val exifFlipH = orientationDecoded?.flipHorizontal ?: false
            val exifFlipV = orientationDecoded?.flipVertical ?: false

            val asShotWb = if (item.dngFile.exists()) {
                try { uniffi.firstproof_core.getAsShotWhiteBalance(item.dngFile.absolutePath) } catch (e: Exception) {
                    Log.w("MainScreenViewModel", "Failed extracting as-shot WB for ${item.stem}: ${e.message}"); null
                }
            } else null

            val asShotTemp = asShotWb?.temperature ?: (xmpRecord?.asShotTemperature ?: 5500.0f)
            val asShotTint = asShotWb?.tint ?: (xmpRecord?.asShotTint ?: 0.0f)

            val edits: EditSettings = if (xmpRecord != null) {
                val saved = xmpRecord.edits
                // Check whether sidecar contains untouched default develop settings
                val isPristineDefault = saved == DefaultEditSettings.create()
                val hasModifications = if (isPristineDefault) {
                    false
                } else if (saved.rotation != exifRotation) {
                    true
                } else {
                    val normalized = saved.copy(rotation = 0)
                    try { uniffi.firstproof_core.editsHasModifications(normalized, asShotTemp, asShotTint) } catch (e: Exception) {
                        Log.w("MainScreenViewModel", "Failed checking editsHasModifications for ${item.stem}: ${e.message}"); true
                    }
                }

                if (!hasModifications) {
                    // Sidecar has no custom develop modifications: adopt camera as-shot WB and EXIF orientation
                    saved.copy(
                        rotation = exifRotation,
                        flipHorizontal = exifFlipH,
                        flipVertical = exifFlipV,
                        temperature = asShotTemp,
                        tint = asShotTint
                    )
                } else {
                    saved
                }
            } else {
                DefaultEditSettings.create().copy(
                    rotation = exifRotation,
                    flipHorizontal = exifFlipH,
                    flipVertical = exifFlipV,
                    temperature = asShotTemp,
                    tint = asShotTint
                )
            }

            withContext(Dispatchers.Main) {
                if (_uiState.value.selectedCullingItem?.stem == item.stem) {
                    loadedItemStem = item.stem
                    _uiState.update { current ->
                        current.copy(
                            activeEdits = edits,
                            darkroomAsShotTemperature = asShotTemp,
                            darkroomAsShotTint = asShotTint,
                            isComputingAutoTone = false,
                            isComputingAutoWb = false,
                            activeMetadata = xmpRecord,
                            activeExif = exif
                        )
                    }
                    if (activeRawPreview?.first == item.stem) {
                        scheduleHistogramUpdate(immediate = true)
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

        // Flush any debounced edits for the previously selected item immediately
        persistEditsJob?.cancel()
        autoToneJob?.cancel()
        autoWbJob?.cancel()
        histogramDebounceJob?.cancel()
        val prevItem = _uiState.value.selectedCullingItem
        if (prevItem != null && prevItem.stem != item.stem) {
            activeRawPreview = null
            val editsToSave = _uiState.value.activeEdits
            viewModelScope.launch(Dispatchers.IO) {
                cullingRepository.updateEdits(prevItem, editsToSave)
            }
        }

        _uiState.update {
            it.copy(
                selectedCullingItem = item,
                histogramRecord = if (prevItem?.stem != item.stem) null else it.histogramRecord
            )
        }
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

    fun setExportSheetOpen(isOpen: Boolean) {
        _uiState.update { it.copy(isExportSheetOpen = isOpen, exportErrorMessage = null) }
    }

    fun updateExportOptions(options: ExportShareOptions) {
        val clamped = options.copy(jpegQuality = options.jpegQuality.coerceIn(50, 100))
        _uiState.update { it.copy(exportOptions = clamped, exportErrorMessage = null) }
    }

    fun shareCurrentProof(
        context: Context,
        options: ExportShareOptions = _uiState.value.exportOptions
    ) {
        val current = _uiState.value.selectedCullingItem ?: return
        if (_uiState.value.isSharingProof) return
        val edits = _uiState.value.activeEdits
        val effectiveOptions = options.copy(jpegQuality = options.jpegQuality.coerceIn(50, 100))

        _uiState.update { it.copy(isSharingProof = true, exportErrorMessage = null) }
        viewModelScope.launch(Dispatchers.IO) {
            try {
                val chooserIntent = shareService.createShareChooserIntent(current, edits, effectiveOptions)
                withContext(Dispatchers.Main) {
                    if (chooserIntent != null) {
                        _uiState.update {
                            it.copy(
                                isSharingProof = false,
                                isExportSheetOpen = false,
                                exportErrorMessage = null
                            )
                        }
                        chooserIntent.addFlags(android.content.Intent.FLAG_ACTIVITY_NEW_TASK)
                        context.startActivity(chooserIntent)
                    } else {
                        _uiState.update {
                            it.copy(
                                isSharingProof = false,
                                exportErrorMessage = "Could not render archival proof for sharing."
                            )
                        }
                    }
                }
            } catch (e: Exception) {
                Log.e("MainScreenViewModel", "Share proof failed: ${e.message}", e)
                withContext(Dispatchers.Main) {
                    _uiState.update {
                        it.copy(
                            isSharingProof = false,
                            exportErrorMessage = e.message ?: "Export failed."
                        )
                    }
                }
            }
        }
    }

    fun setEditCategory(category: EditCategory) {
        _uiState.value = _uiState.value.copy(editCategory = category)
    }

    /**
     * Resets all develop modifications for the active capture back to its as-shot baseline
     * (EXIF orientation, camera as-shot white balance, 0.0 EV, no film/print emulation).
     */
    fun resetAllEdits() {
        val item = _uiState.value.selectedCullingItem ?: return
        persistEditsJob?.cancel()
        autoToneJob?.cancel()
        autoWbJob?.cancel()
        viewModelScope.launch(Dispatchers.IO) {
            val (baselineEdits, asShotWb) = cullingRepository.resolveBaselineEdits(item)
            val (asShotTemp, asShotTint) = asShotWb
            withContext(Dispatchers.Main) {
                if (_uiState.value.selectedCullingItem?.stem == item.stem) {
                    _uiState.update { current ->
                        current.copy(
                            activeEdits = baselineEdits,
                            darkroomAsShotTemperature = asShotTemp,
                            darkroomAsShotTint = asShotTint,
                            isComputingAutoTone = false,
                            isComputingAutoWb = false
                        )
                    }
                    scheduleHistogramUpdate(immediate = true)
                }
            }
            cullingRepository.updateEdits(item, baselineEdits)
        }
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
        _uiState.update {
            it.copy(
                activeEdits = applyEmulsionSelectionToEdits(it.activeEdits, archetype, remjet),
                isFilmDrawerOpen = false
            )
        }
        scheduleAutoPersistEdits()
    }

    fun setEmulsionFormat(format: EmulsionFormat) {
        _uiState.update { it.copy(activeEdits = it.activeEdits.copy(`emulsionFormat` = format)) }
        scheduleAutoPersistEdits()
    }

    fun setEmulsionGrainEnabled(enabled: Boolean) {
        _uiState.update { it.copy(activeEdits = applyGrainToggleToEdits(it.activeEdits, enabled)) }
        scheduleAutoPersistEdits()
    }

    fun updateGrainSize(size: Float) {
        val clamped = size.coerceIn(0.2f, 3.0f)
        _uiState.update { it.copy(activeEdits = it.activeEdits.copy(`grainSize` = clamped)) }
        scheduleAutoPersistEdits()
    }

    fun updateGrainAmount(amount: Float) {
        val clamped = amount.coerceIn(0.0f, 2.0f)
        _uiState.update { it.copy(activeEdits = it.activeEdits.copy(`grainAmount` = clamped)) }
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

    fun setEnlargerFilter(filter: EnlargerFilterMode) {
        _uiState.update { it.copy(activeEdits = it.activeEdits.copy(`enlargerFilter` = filter)) }
        scheduleAutoPersistEdits()
    }

    fun updatePrintPaperGrade(grade: Float) {
        val clamped = grade.coerceIn(-2.0f, 2.0f)
        _uiState.update { it.copy(activeEdits = it.activeEdits.copy(`printPaperGrade` = clamped)) }
        scheduleAutoPersistEdits()
    }

    fun updatePrintProcessDepth(depth: Float) {
        val clamped = depth.coerceIn(0.0f, 100.0f)
        _uiState.update { it.copy(activeEdits = it.activeEdits.copy(`printProcessDepth` = clamped)) }
        scheduleAutoPersistEdits()
    }

    fun setPushPullEv(ev: Float) {
        val newEdits = _uiState.value.activeEdits.copy(`emulsionExposure` = ev)
        _uiState.update {
            it.copy(activeEdits = newEdits)
        }
        scheduleAutoPersistEdits()
    }

    fun applyAutoTone() {
        val item = _uiState.value.selectedCullingItem ?: return
        if (_uiState.value.isComputingAutoTone) return
        val cachedRec = activeRawPreview?.takeIf { it.first == item.stem }?.second

        autoToneJob?.cancel()
        _uiState.update { it.copy(isComputingAutoTone = true) }
        autoToneJob = viewModelScope.launch(Dispatchers.Default) {
            val adj = try {
                if (cachedRec != null) {
                    computeAutoAdjustmentsFromBuffer(cachedRec.width, cachedRec.height, cachedRec.data)
                } else {
                    withContext(Dispatchers.IO) {
                        if (item.dngFile.exists()) computeAutoAdjustments(item.dngFile.absolutePath) else null
                    }
                }
            } catch (e: kotlinx.coroutines.CancellationException) {
                throw e
            } catch (e: Exception) {
                Log.w("MainScreenViewModel", "Auto Tone failed for ${item.stem}: ${e.message}")
                null
            }
            withContext(Dispatchers.Main) {
                if (_uiState.value.selectedCullingItem?.stem == item.stem) {
                    if (adj != null) {
                        _uiState.update { current ->
                            current.copy(
                                activeEdits = applyAutoAdjustmentsToEdits(current.activeEdits, adj),
                                isComputingAutoTone = false
                            )
                        }
                        scheduleAutoPersistEdits()
                        scheduleHistogramUpdate(immediate = true)
                    } else {
                        _uiState.update { it.copy(isComputingAutoTone = false) }
                    }
                }
            }
        }
    }

    fun applyAutoWhiteBalance() {
        val item = _uiState.value.selectedCullingItem ?: return
        if (_uiState.value.isComputingAutoWb) return
        val cachedRec = activeRawPreview?.takeIf { it.first == item.stem }?.second

        autoWbJob?.cancel()
        _uiState.update { it.copy(isComputingAutoWb = true) }
        autoWbJob = viewModelScope.launch(Dispatchers.Default) {
            val wb = try {
                if (cachedRec != null) {
                    computeAutoWhiteBalanceFromBuffer(cachedRec.width, cachedRec.height, cachedRec.data)
                } else {
                    withContext(Dispatchers.IO) {
                        if (item.dngFile.exists()) computeAutoWhiteBalance(item.dngFile.absolutePath) else null
                    }
                }
            } catch (e: kotlinx.coroutines.CancellationException) {
                throw e
            } catch (e: Exception) {
                Log.w("MainScreenViewModel", "Auto WB failed for ${item.stem}: ${e.message}")
                null
            }
            withContext(Dispatchers.Main) {
                if (_uiState.value.selectedCullingItem?.stem == item.stem) {
                    if (wb != null) {
                        _uiState.update { current ->
                            current.copy(
                                activeEdits = applyWhiteBalanceResultToEdits(current.activeEdits, wb),
                                isComputingAutoWb = false
                            )
                        }
                        scheduleAutoPersistEdits()
                    } else {
                        _uiState.update { it.copy(isComputingAutoWb = false) }
                    }
                }
            }
        }
    }

    fun applyWhiteBalancePreset(preset: WhiteBalancePreset) {
        if (preset == WhiteBalancePreset.AUTO) {
            applyAutoWhiteBalance()
            return
        }
        val state = _uiState.value
        val updated = applyWhiteBalancePresetToEdits(
            edits = state.activeEdits,
            preset = preset,
            asShotTemp = state.darkroomAsShotTemperature,
            asShotTint = state.darkroomAsShotTint
        )
        _uiState.update { it.copy(activeEdits = updated) }
        scheduleAutoPersistEdits()
    }

    fun updateDeepBlue(value: Float) {
        _uiState.update { it.copy(activeEdits = it.activeEdits.copy(`deepBlue` = value.coerceIn(-100.0f, 100.0f))) }
        scheduleAutoPersistEdits()
    }

    fun updateFoliage(value: Float) {
        _uiState.update { it.copy(activeEdits = it.activeEdits.copy(`foliage` = value.coerceIn(-100.0f, 100.0f))) }
        scheduleAutoPersistEdits()
    }

    fun updateSplitToningShadowHue(hue: Float) {
        _uiState.update { it.copy(activeEdits = applySplitToningToEdits(it.activeEdits, shadowHue = hue)) }
        scheduleAutoPersistEdits()
    }

    fun updateSplitToningShadowSat(sat: Float) {
        _uiState.update { it.copy(activeEdits = applySplitToningToEdits(it.activeEdits, shadowSat = sat)) }
        scheduleAutoPersistEdits()
    }

    fun updateSplitToningHighlightHue(hue: Float) {
        _uiState.update { it.copy(activeEdits = applySplitToningToEdits(it.activeEdits, highlightHue = hue)) }
        scheduleAutoPersistEdits()
    }

    fun updateSplitToningHighlightSat(sat: Float) {
        _uiState.update { it.copy(activeEdits = applySplitToningToEdits(it.activeEdits, highlightSat = sat)) }
        scheduleAutoPersistEdits()
    }

    fun updateSplitToningBalance(balance: Float) {
        _uiState.update { it.copy(activeEdits = applySplitToningToEdits(it.activeEdits, balance = balance)) }
        scheduleAutoPersistEdits()
    }

    fun resetSplitToning() {
        _uiState.update { it.copy(activeEdits = resetSplitToningOnEdits(it.activeEdits)) }
        scheduleAutoPersistEdits()
    }

    fun updateSharpeningAmount(amount: Float) {
        _uiState.update { it.copy(activeEdits = it.activeEdits.copy(`sharpeningAmount` = amount.coerceIn(0.0f, 100.0f))) }
        scheduleAutoPersistEdits()
    }

    fun updateSharpeningRadius(radius: Float) {
        _uiState.update { it.copy(activeEdits = it.activeEdits.copy(`sharpeningRadius` = radius.coerceIn(0.5f, 3.0f))) }
        scheduleAutoPersistEdits()
    }

    fun updateSharpeningMasking(masking: Float) {
        _uiState.update { it.copy(activeEdits = it.activeEdits.copy(`sharpeningMasking` = masking.coerceIn(0.0f, 100.0f))) }
        scheduleAutoPersistEdits()
    }

    fun updateNoiseReduction(amount: Float) {
        _uiState.update { it.copy(activeEdits = it.activeEdits.copy(`noiseReduction` = amount.coerceIn(0.0f, 100.0f))) }
        scheduleAutoPersistEdits()
    }

    fun updateExposure(exposure: Float) {
        val newEdits = _uiState.value.activeEdits.copy(`exposure` = exposure)
        _uiState.value = _uiState.value.copy(activeEdits = newEdits)
        scheduleAutoPersistEdits()
        scheduleHistogramUpdate()
    }

    fun updateContrast(contrast: Float) {
        val newEdits = _uiState.value.activeEdits.copy(`contrast` = contrast)
        _uiState.value = _uiState.value.copy(activeEdits = newEdits)
        scheduleAutoPersistEdits()
        scheduleHistogramUpdate()
    }

    fun updateHighlights(highlights: Float) {
        val newEdits = _uiState.value.activeEdits.copy(`highlights` = highlights)
        _uiState.value = _uiState.value.copy(activeEdits = newEdits)
        scheduleAutoPersistEdits()
        scheduleHistogramUpdate()
    }

    fun updateShadows(shadows: Float) {
        val newEdits = _uiState.value.activeEdits.copy(`shadows` = shadows)
        _uiState.value = _uiState.value.copy(activeEdits = newEdits)
        scheduleAutoPersistEdits()
        scheduleHistogramUpdate()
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
        scheduleHistogramUpdate()
    }

    fun updateBlacks(blacks: Float) {
        val newEdits = _uiState.value.activeEdits.copy(`blacks` = blacks)
        _uiState.value = _uiState.value.copy(activeEdits = newEdits)
        scheduleAutoPersistEdits()
        scheduleHistogramUpdate()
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
        scheduleHistogramUpdate()
    }

    fun toggleChromaticAberration() {
        val current = _uiState.value.activeEdits.tcaCorrectionEnabled
        val newEdits = _uiState.value.activeEdits.copy(`tcaCorrectionEnabled` = !current)
        _uiState.value = _uiState.value.copy(activeEdits = newEdits)
        scheduleAutoPersistEdits()
        scheduleHistogramUpdate()
    }

    fun toggleVignettingCorrection() {
        val current = _uiState.value.activeEdits.vignettingCorrectionEnabled
        val newEdits = _uiState.value.activeEdits.copy(`vignettingCorrectionEnabled` = !current)
        _uiState.value = _uiState.value.copy(activeEdits = newEdits)
        scheduleAutoPersistEdits()
        scheduleHistogramUpdate()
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

    companion object {
        fun applyAutoAdjustmentsToEdits(edits: EditSettings, adj: AutoAdjustments): EditSettings {
            return edits.copy(
                `exposure` = adj.exposure,
                `contrast` = adj.contrast,
                `highlights` = adj.highlights,
                `shadows` = adj.shadows
            )
        }

        fun applyWhiteBalanceResultToEdits(edits: EditSettings, wb: WhiteBalanceResult): EditSettings {
            return edits.copy(
                `temperature` = wb.temperature,
                `tint` = wb.tint
            )
        }

        fun applyWhiteBalancePresetToEdits(
            edits: EditSettings,
            preset: WhiteBalancePreset,
            asShotTemp: Float,
            asShotTint: Float
        ): EditSettings {
            if (preset == WhiteBalancePreset.AS_SHOT) {
                return edits.copy(
                    `temperature` = asShotTemp,
                    `tint` = asShotTint
                )
            }
            val values = getWhiteBalancePresetValues(preset) ?: return edits
            return edits.copy(
                `temperature` = values.temperature.toFloat(),
                `tint` = values.tint.toFloat()
            )
        }

        fun applyEmulsionSelectionToEdits(
            edits: EditSettings,
            archetype: EmulsionArchetype,
            remjet: RemjetBackingMode = RemjetBackingMode.INTACT
        ): EditSettings {
            val stockChanged = edits.emulsionArchetype != archetype
            val (grainSize, grainAmount) = if (stockChanged && archetype != EmulsionArchetype.NONE) {
                getCalibratedGrainDefaults(archetype)
            } else {
                edits.grainSize to edits.grainAmount
            }
            val normalizedFormat = if (
                archetype == EmulsionArchetype.CAMBRIDGE_DIFFUSION100 &&
                (edits.emulsionFormat == EmulsionFormat.SUPER8 || edits.emulsionFormat == EmulsionFormat.FORMAT16MM)
            ) {
                EmulsionFormat.FORMAT35MM
            } else {
                edits.emulsionFormat
            }
            return edits.copy(
                `emulsionArchetype` = archetype,
                `remjetBacking` = remjet,
                `emulsionFormat` = normalizedFormat,
                `grainSize` = grainSize,
                `grainAmount` = grainAmount
            )
        }

        fun applyGrainToggleToEdits(edits: EditSettings, enabled: Boolean): EditSettings {
            val mode = if (enabled) EmulsionGrainMode.SEED_FROM_SENSOR else EmulsionGrainMode.OFF
            if (enabled &&
                edits.emulsionArchetype != EmulsionArchetype.NONE &&
                edits.grainSize == 1.0f &&
                edits.grainAmount == 1.0f
            ) {
                val (defaultSize, defaultAmount) = getCalibratedGrainDefaults(edits.emulsionArchetype)
                return edits.copy(
                    `emulsionGrainMode` = mode,
                    `grainSize` = defaultSize,
                    `grainAmount` = defaultAmount
                )
            }
            return edits.copy(`emulsionGrainMode` = mode)
        }

        fun applySplitToningToEdits(
            edits: EditSettings,
            shadowHue: Float = edits.splitToningShadowHue,
            shadowSat: Float = edits.splitToningShadowSat,
            highlightHue: Float = edits.splitToningHighlightHue,
            highlightSat: Float = edits.splitToningHighlightSat,
            balance: Float = edits.splitToningBalance
        ): EditSettings {
            return edits.copy(
                `splitToningShadowHue` = shadowHue.coerceIn(0.0f, 360.0f),
                `splitToningShadowSat` = shadowSat.coerceIn(0.0f, 100.0f),
                `splitToningHighlightHue` = highlightHue.coerceIn(0.0f, 360.0f),
                `splitToningHighlightSat` = highlightSat.coerceIn(0.0f, 100.0f),
                `splitToningBalance` = balance.coerceIn(-100.0f, 100.0f)
            )
        }

        fun resetSplitToningOnEdits(edits: EditSettings): EditSettings {
            val defaults = DefaultEditSettings.create()
            return edits.copy(
                `splitToningShadowHue` = defaults.splitToningShadowHue,
                `splitToningShadowSat` = defaults.splitToningShadowSat,
                `splitToningHighlightHue` = defaults.splitToningHighlightHue,
                `splitToningHighlightSat` = defaults.splitToningHighlightSat,
                `splitToningBalance` = defaults.splitToningBalance
            )
        }

        fun resetToneCurveChannelOnEdits(
            edits: EditSettings,
            channel: ToneCurveChannel
        ): EditSettings {
            val linear = ToneCurveLutPacker.linearChannel()
            return edits.copy(
                `curves` = ToneCurveLutPacker.withChannelPoints(edits.curves, channel, linear)
            )
        }

        fun resetAllToneCurvesOnEdits(edits: EditSettings): EditSettings {
            return edits.copy(`curves` = DefaultEditSettings.createDefaultToneCurves())
        }

        fun computeHistogramForEdits(
            edits: EditSettings,
            cachedRec: RawPreviewRecord? = null
        ): EvHistogramRecord? {
            return computeEvHistogramActive(
                exposure = edits.exposure,
                contrast = edits.contrast,
                highlights = edits.highlights,
                shadows = edits.shadows,
                whites = edits.whites,
                blacks = edits.blacks,
                cropLeft = edits.cropLeft,
                cropTop = edits.cropTop,
                cropRight = edits.cropRight,
                cropBottom = edits.cropBottom,
                lensCorrectionEnabled = edits.lensCorrectionEnabled,
                tcaCorrectionEnabled = edits.tcaCorrectionEnabled,
                vignettingCorrectionEnabled = edits.vignettingCorrectionEnabled,
                vignettingK1 = 0.0f,
                vignettingK2 = 0.0f,
                vignettingK3 = 0.0f
            ) ?: cachedRec?.let { rec ->
                computeEvHistogram(
                    width = rec.width,
                    height = rec.height,
                    data = rec.data,
                    exposure = edits.exposure,
                    contrast = edits.contrast,
                    highlights = edits.highlights,
                    shadows = edits.shadows,
                    whites = edits.whites,
                    blacks = edits.blacks,
                    cropLeft = edits.cropLeft,
                    cropTop = edits.cropTop,
                    cropRight = edits.cropRight,
                    cropBottom = edits.cropBottom,
                    lensCorrectionEnabled = edits.lensCorrectionEnabled,
                    tcaCorrectionEnabled = edits.tcaCorrectionEnabled,
                    vignettingCorrectionEnabled = edits.vignettingCorrectionEnabled,
                    vignettingK1 = 0.0f,
                    vignettingK2 = 0.0f,
                    vignettingK3 = 0.0f
                )
            }
        }
    }
}
