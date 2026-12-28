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
import photo.firstproof.camera.core.darkroom.LensfunCalibrationService
import photo.firstproof.camera.core.darkroom.ToneCurveChannel
import photo.firstproof.camera.core.location.LocationService
import photo.firstproof.camera.core.share.ExportShareOptions
import photo.firstproof.camera.core.share.ProofShareService
import photo.firstproof.camera.core.storage.ProofStorageService
import uniffi.firstproof_core.AutoAdjustments
import uniffi.firstproof_core.DarkroomSessionHandle
import uniffi.firstproof_core.LibrarySessionHandle
import uniffi.firstproof_core.RawPreviewRecord
import uniffi.firstproof_engine.CatalogSortOrder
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
    val lensfunService = LensfunCalibrationService(application)

    internal val darkroomSession = DarkroomSessionHandle()
    internal val librarySession = LibrarySessionHandle().apply {
        setSortOrder(CatalogSortOrder.DATE_NEWEST)
    }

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
    internal var loadedItemStem: String? = null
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
        val lensCoeffs = state.activeLensCoefficients
        histogramDebounceJob = viewModelScope.launch(Dispatchers.Default) {
            if (!immediate) {
                delay(debounceMs)
            }
            val record = DarkroomEditsReducer.computeHistogramForEdits(edits, cached, lensCoeffs)
            withContext(Dispatchers.Main) {
                val currentState = _uiState.value
                if (currentState.selectedCullingItem?.stem == item.stem && currentState.isHistogramExpanded) {
                    _uiState.update { it.copy(histogramRecord = record) }
                }
            }
        }
    }

    fun updateToneCurves(curves: ToneCurvesRecord) {
        commitDiscreteEdits("Tone Curve", _uiState.value.activeEdits.copy(`curves` = curves))
    }

    fun resetToneCurveChannel(channel: ToneCurveChannel) {
        commitDiscreteEdits(
            "Reset Curve",
            DarkroomEditsReducer.resetToneCurveChannelOnEdits(_uiState.value.activeEdits, channel)
        )
    }

    fun resetAllToneCurves() {
        commitDiscreteEdits(
            "Reset All Curves",
            DarkroomEditsReducer.resetAllToneCurvesOnEdits(_uiState.value.activeEdits)
        )
    }

    internal fun scheduleAutoPersistEdits() {
        persistEditsJob?.cancel()
        val item = _uiState.value.selectedCullingItem ?: return
        val edits = _uiState.value.activeEdits
        syncActiveItemEditedState(item.stem, edits)
        persistEditsJob = viewModelScope.launch(Dispatchers.IO) {
            delay(400)
            cullingRepository.updateEdits(item, edits)
            persistCachedThumbnailToDisk(item.stem, edits)
        }
    }

    private fun loadItemData(item: CullingItem) {
        loadDataJob?.cancel()
        autoToneJob?.cancel()
        autoWbJob?.cancel()
        loadDataJob = viewModelScope.launch(Dispatchers.IO) {
            val xmpRecord = cullingRepository.readXmpRecord(item)
            val exif = cullingRepository.readExifMetadata(item)
            val lensCoeffs = lensfunService.resolveCoefficients(exif)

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

            var hasModifications = false
            val edits: EditSettings = if (xmpRecord != null) {
                val saved = xmpRecord.edits
                hasModifications = DarkroomEditsReducer.computeHasEdits(
                    edits = saved,
                    asShotTemp = asShotTemp,
                    asShotTint = asShotTint,
                    exifRotation = exifRotation,
                    exifFlipH = exifFlipH,
                    exifFlipV = exifFlipV
                )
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
            val editSig = if (hasModifications) safeEditsSignature(edits) else null

            withContext(Dispatchers.Main) {
                if (_uiState.value.selectedCullingItem?.stem == item.stem) {
                    loadedItemStem = item.stem
                    darkroomSession.loadPhoto(item.stem, edits, asShotTemp, asShotTint)
                    _uiState.update { current ->
                        val updatedSelected = current.selectedCullingItem?.let {
                            if (it.stem == item.stem) it.copy(hasEdits = hasModifications, editsSignature = editSig) else it
                        }
                        val updatedList = current.cullingItems.map {
                            if (it.stem == item.stem) it.copy(hasEdits = hasModifications, editsSignature = editSig) else it
                        }
                        val updatedVisible = current.visibleCullingItems.map {
                            if (it.stem == item.stem) it.copy(hasEdits = hasModifications, editsSignature = editSig) else it
                        }
                        current.copy(
                            cullingItems = updatedList,
                            visibleCullingItems = updatedVisible,
                            selectedCullingItem = updatedSelected,
                            loadedEditsStem = item.stem,
                            activeEdits = edits,
                            darkroomAsShotTemperature = asShotTemp,
                            darkroomAsShotTint = asShotTint,
                            canUndo = darkroomSession.canUndo(),
                            canRedo = darkroomSession.canRedo(),
                            undoTitle = darkroomSession.undoTitle(),
                            redoTitle = darkroomSession.redoTitle(),
                            isComputingAutoTone = false,
                            isComputingAutoWb = false,
                            activeMetadata = xmpRecord,
                            activeExif = exif,
                            activeLensCoefficients = lensCoeffs,
                            activeExifRotation = exifRotation,
                            activeExifFlipH = exifFlipH,
                            activeExifFlipV = exifFlipV,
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
            withContext(Dispatchers.Main) {
                syncLibrarySnapshot(items)
                val visible = _uiState.value.visibleCullingItems
                val resolvedSelected = if (targetStem != null) {
                    visible.find { it.stem == targetStem } ?: visible.firstOrNull()
                } else {
                    visible.firstOrNull()
                }
                if (resolvedSelected != null) {
                    librarySession.selectSingle(resolvedSelected.dngFile.absolutePath)
                    val stemChanged = DarkroomEditsReducer.shouldReloadSelection(resolvedSelected.stem, loadedItemStem)
                    _uiState.update { current ->
                        current.copy(selectedCullingItem = resolvedSelected)
                    }
                    if (stemChanged) {
                        loadItemData(resolvedSelected)
                    }
                } else {
                    reconcileSelectionWithVisible(visible)
                }
            }
        }
    }

    fun selectCullingItem(item: CullingItem) {
        if (_uiState.value.selectedCullingItem?.stem == item.stem && loadedItemStem == item.stem) return

        persistEditsJob?.cancel()
        autoToneJob?.cancel()
        autoWbJob?.cancel()
        histogramDebounceJob?.cancel()
        val prevItem = _uiState.value.selectedCullingItem
        // Only commit/flush darkroomSession if it actually holds prevItem's loaded edits.
        if (prevItem != null && prevItem.stem != item.stem && loadedItemStem == prevItem.stem) {
            darkroomSession.commitScrub()
            activeRawPreview = null
            val editsToSave = darkroomSession.edits()
            viewModelScope.launch(Dispatchers.IO) {
                cullingRepository.updateEdits(prevItem, editsToSave)
                persistCachedThumbnailToDisk(prevItem.stem, editsToSave)
            }
        } else if (prevItem != null && prevItem.stem != item.stem) {
            activeRawPreview = null
        }
        librarySession.selectSingle(item.dngFile.absolutePath)

        val stemChanged = prevItem?.stem != item.stem
        _uiState.update {
            it.copy(
                selectedCullingItem = item,
                loadedEditsStem = if (stemChanged) null else it.loadedEditsStem,
                activeLensCoefficients = if (stemChanged) null else it.activeLensCoefficients,
                activeExif = if (stemChanged) null else it.activeExif,
                activeMetadata = if (stemChanged) null else it.activeMetadata,
                histogramRecord = if (stemChanged) null else it.histogramRecord,
                canUndo = if (stemChanged) false else it.canUndo,
                canRedo = if (stemChanged) false else it.canRedo,
                undoTitle = if (stemChanged) null else it.undoTitle,
                redoTitle = if (stemChanged) null else it.redoTitle,
                cropAspectPreset = CropAspectRatioPreset.ORIGINAL,
                activeImageWidth = if (stemChanged) 0 else it.activeImageWidth,
                activeImageHeight = if (stemChanged) 0 else it.activeImageHeight
            )
        }
        loadItemData(item)
    }

    fun selectNextCullingItem() {
        val items = _uiState.value.visibleCullingItems
        if (items.isEmpty()) return
        val currentIndex = items.indexOfFirst { it.stem == _uiState.value.selectedCullingItem?.stem }
        if (currentIndex in 0 until items.size - 1) {
            selectCullingItem(items[currentIndex + 1])
        }
    }

    fun selectPreviousCullingItem() {
        val items = _uiState.value.visibleCullingItems
        if (items.isEmpty()) return
        val currentIndex = items.indexOfFirst { it.stem == _uiState.value.selectedCullingItem?.stem }
        if (currentIndex > 0) {
            selectCullingItem(items[currentIndex - 1])
        }
    }

    fun setCullingRating(rating: Int) {
        val current = _uiState.value.selectedCullingItem ?: return
        val newRating = rating.coerceIn(0, 5)
        if (current.rating == newRating) return
        val prevIndex = _uiState.value.visibleCullingItems
            .indexOfFirst { it.stem == current.stem }
            .coerceAtLeast(0)
        val updated = current.copy(rating = newRating)
        val path = current.dngFile.absolutePath
        librarySession.applyBatchRatingToPaths(listOf(path), newRating)
        val updatedList = _uiState.value.cullingItems.map { if (it.stem == current.stem) updated else it }
        val byPath = updatedList.associateBy { it.dngFile.absolutePath }
        val visible = librarySession.visiblePaths().mapNotNull { p -> byPath[p] }
        _uiState.update {
            it.copy(
                cullingItems = updatedList,
                selectedCullingItem = updated,
                sidebarCounts = librarySession.sidebarCounts(),
                visibleCullingItems = visible
            )
        }
        reconcileSelectionWithVisible(visible, prevIndex)

        viewModelScope.launch(Dispatchers.IO) {
            cullingRepository.updateRating(current, newRating)
        }
    }

    fun setCullingStatus(status: String) {
        val current = _uiState.value.selectedCullingItem ?: return
        val prevIndex = _uiState.value.visibleCullingItems
            .indexOfFirst { it.stem == current.stem }
            .coerceAtLeast(0)
        val newStatus = if (current.status.equals(status, ignoreCase = true)) "NONE" else status
        val updated = current.copy(status = newStatus)
        val path = current.dngFile.absolutePath
        librarySession.applyBatchStatusToPaths(listOf(path), newStatus.lowercase())
        val updatedList = _uiState.value.cullingItems.map { if (it.stem == current.stem) updated else it }
        val byPath = updatedList.associateBy { it.dngFile.absolutePath }
        val visible = librarySession.visiblePaths().mapNotNull { p -> byPath[p] }
        _uiState.update {
            it.copy(
                cullingItems = updatedList,
                selectedCullingItem = updated,
                sidebarCounts = librarySession.sidebarCounts(),
                visibleCullingItems = visible
            )
        }
        reconcileSelectionWithVisible(visible, prevIndex)

        viewModelScope.launch(Dispatchers.IO) {
            cullingRepository.updateStatus(current, newStatus)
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
