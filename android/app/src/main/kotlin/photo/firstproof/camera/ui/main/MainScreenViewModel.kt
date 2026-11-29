package photo.firstproof.camera.ui.main

import photo.firstproof.camera.core.capture.*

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
import uniffi.firstproof_core.AutoAdjustments
import uniffi.firstproof_core.RawPreviewRecord
import uniffi.firstproof_engine.CropAspectRatioPreset
import uniffi.firstproof_engine.EditSettings
import uniffi.firstproof_engine.EmulsionArchetype
import uniffi.firstproof_engine.RemjetBackingMode
import uniffi.firstproof_engine.ToneCurvesRecord
import uniffi.firstproof_engine.WhiteBalancePreset
import uniffi.firstproof_engine.WhiteBalanceResult

class MainScreenViewModel(application: Application) : AndroidViewModel(application) {

    val locationService = LocationService(application)
    val storageService = ProofStorageService(application)
    val cameraService = CameraService(application, locationService, storageService)
    val cullingRepository = CullingRepository(storageService.getStorageDirectory())
    val shareService = ProofShareService(application)

    internal val _uiState = MutableStateFlow(AppUiState())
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
    private var lastNonCropCategory: EditCategory = EditCategory.TONE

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

    internal var persistEditsJob: Job? = null
    internal var loadDataJob: Job? = null
    internal var autoToneJob: Job? = null
    internal var autoWbJob: Job? = null
    internal var histogramDebounceJob: Job? = null
    internal var activeRawPreview: Pair<String, RawPreviewRecord>? = null

    fun onRawPreviewLoaded(stem: String, record: RawPreviewRecord?) {
        activeRawPreview = if (record != null && stem.isNotEmpty()) stem to record else null
        if (record != null && stem.isNotEmpty()) {
            if (_uiState.value.selectedCullingItem?.stem == stem) {
                _uiState.update {
                    it.copy(
                        activeImageWidth = record.width.toInt(),
                        activeImageHeight = record.height.toInt()
                    )
                }
            }
            if (_uiState.value.selectedCullingItem?.stem == stem && loadedItemStem == stem) {
                scheduleHistogramUpdate(immediate = true)
            }
        } else {
            histogramDebounceJob?.cancel()
            if (_uiState.value.selectedCullingItem?.stem == stem || stem.isEmpty()) {
                _uiState.update {
                    it.copy(
                        histogramRecord = null,
                        activeImageWidth = 0,
                        activeImageHeight = 0
                    )
                }
            }
        }
    }

    fun onImageDimensionsLoaded(stem: String, width: Int, height: Int) {
        if (stem.isNotEmpty() && width > 0 && height > 0 && _uiState.value.selectedCullingItem?.stem == stem) {
            _uiState.update { it.copy(activeImageWidth = width, activeImageHeight = height) }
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

    internal fun scheduleHistogramUpdate(immediate: Boolean = false, debounceMs: Long = 28L) {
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
            val record = DarkroomEditsReducer.computeHistogramForEdits(edits, cached)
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
        _uiState.update { it.copy(activeEdits = DarkroomEditsReducer.resetToneCurveChannelOnEdits(it.activeEdits, channel)) }
        scheduleAutoPersistEdits()
    }

    fun resetAllToneCurves() {
        _uiState.update { it.copy(activeEdits = DarkroomEditsReducer.resetAllToneCurvesOnEdits(it.activeEdits)) }
        scheduleAutoPersistEdits()
    }

    internal fun scheduleAutoPersistEdits() {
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
                } else if (
                    saved.rotation != exifRotation ||
                    saved.flipHorizontal != exifFlipH ||
                    saved.flipVertical != exifFlipV
                ) {
                    true
                } else {
                    val normalized = saved.copy(rotation = 0, flipHorizontal = false, flipVertical = false)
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
                            activeExif = exif,
                            cropAspectPreset = CropAspectRatioPreset.ORIGINAL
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
            val stemChanged = DarkroomEditsReducer.shouldReloadSelection(resolvedSelected?.stem, loadedItemStem)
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
                histogramRecord = if (prevItem?.stem != item.stem) null else it.histogramRecord,
                cropAspectPreset = CropAspectRatioPreset.ORIGINAL,
                activeImageWidth = if (prevItem?.stem != item.stem) 0 else it.activeImageWidth,
                activeImageHeight = if (prevItem?.stem != item.stem) 0 else it.activeImageHeight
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
        val wasCrop = _uiState.value.editCategory == EditCategory.CROP
        if (category != EditCategory.CROP) {
            lastNonCropCategory = category
        }
        _uiState.update { it.copy(editCategory = category) }
        if (wasCrop && category != EditCategory.CROP) {
            scheduleAutoPersistEdits()
            scheduleHistogramUpdate(immediate = true)
        }
    }

    fun exitCropMode() {
        setEditCategory(lastNonCropCategory)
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
                            isComputingAutoWb = false,
                            cropAspectPreset = CropAspectRatioPreset.ORIGINAL
                        )
                    }
                    scheduleHistogramUpdate(immediate = true)
                }
            }
            cullingRepository.updateEdits(item, baselineEdits)
        }
    }


    companion object {
        fun applyAutoAdjustmentsToEdits(edits: EditSettings, adj: AutoAdjustments) =
            DarkroomEditsReducer.applyAutoAdjustmentsToEdits(edits, adj)
        fun applyWhiteBalanceResultToEdits(edits: EditSettings, wb: WhiteBalanceResult) =
            DarkroomEditsReducer.applyWhiteBalanceResultToEdits(edits, wb)
        fun applyWhiteBalancePresetToEdits(edits: EditSettings, preset: WhiteBalancePreset, asShotTemp: Float, asShotTint: Float) =
            DarkroomEditsReducer.applyWhiteBalancePresetToEdits(edits, preset, asShotTemp, asShotTint)
        fun applyEmulsionSelectionToEdits(edits: EditSettings, archetype: EmulsionArchetype, remjet: RemjetBackingMode = RemjetBackingMode.INTACT) =
            DarkroomEditsReducer.applyEmulsionSelectionToEdits(edits, archetype, remjet)
        fun applyGrainToggleToEdits(edits: EditSettings, enabled: Boolean) =
            DarkroomEditsReducer.applyGrainToggleToEdits(edits, enabled)
        fun applySplitToningToEdits(
            edits: EditSettings,
            shadowHue: Float = edits.splitToningShadowHue,
            shadowSat: Float = edits.splitToningShadowSat,
            highlightHue: Float = edits.splitToningHighlightHue,
            highlightSat: Float = edits.splitToningHighlightSat,
            balance: Float = edits.splitToningBalance
        ) = DarkroomEditsReducer.applySplitToningToEdits(edits, shadowHue, shadowSat, highlightHue, highlightSat, balance)
        fun resetSplitToningOnEdits(edits: EditSettings) =
            DarkroomEditsReducer.resetSplitToningOnEdits(edits)
        fun resetToneCurveChannelOnEdits(edits: EditSettings, channel: ToneCurveChannel) =
            DarkroomEditsReducer.resetToneCurveChannelOnEdits(edits, channel)
        fun resetAllToneCurvesOnEdits(edits: EditSettings) =
            DarkroomEditsReducer.resetAllToneCurvesOnEdits(edits)
        fun computeHistogramForEdits(edits: EditSettings, cachedRec: RawPreviewRecord? = null) =
            DarkroomEditsReducer.computeHistogramForEdits(edits, cachedRec)
    }
}
