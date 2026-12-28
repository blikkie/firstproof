package photo.firstproof.camera.ui.main

import kotlinx.coroutines.flow.update
import photo.firstproof.camera.core.culling.CullingItem
import uniffi.firstproof_app_core.LibraryPhotoItem
import uniffi.firstproof_engine.AdjustmentId
import uniffi.firstproof_engine.EditSettings

internal fun MainScreenViewModel.syncUndoStateFromSession() {
    _uiState.update {
        it.copy(
            canUndo = darkroomSession.canUndo(),
            canRedo = darkroomSession.canRedo(),
            undoTitle = darkroomSession.undoTitle(),
            redoTitle = darkroomSession.redoTitle()
        )
    }
}

internal fun MainScreenViewModel.commitDiscreteEdits(
    label: String,
    next: EditSettings,
    updateHistogram: Boolean = true
) {
    darkroomSession.commitEdits(label, next)
    _uiState.update {
        it.copy(
            activeEdits = darkroomSession.edits(),
            canUndo = darkroomSession.canUndo(),
            canRedo = darkroomSession.canRedo(),
            undoTitle = darkroomSession.undoTitle(),
            redoTitle = darkroomSession.redoTitle()
        )
    }
    scheduleAutoPersistEdits()
    if (updateHistogram) {
        scheduleHistogramUpdate()
    }
}

fun MainScreenViewModel.onSliderScrubNorm(id: AdjustmentId, norm: Double) {
    val outcome = darkroomSession.updateScrubNorm(id, norm)
    _uiState.update { it.copy(activeEdits = outcome.edits) }
    scheduleAutoPersistEdits()
    when (id) {
        AdjustmentId.EXPOSURE,
        AdjustmentId.CONTRAST,
        AdjustmentId.HIGHLIGHTS,
        AdjustmentId.SHADOWS,
        AdjustmentId.WHITES,
        AdjustmentId.BLACKS,
        AdjustmentId.CROP_ANGLE -> scheduleHistogramUpdate()
        else -> {}
    }
}

fun MainScreenViewModel.onSliderScrubFinished() {
    darkroomSession.commitScrub()
    syncUndoStateFromSession()
    scheduleAutoPersistEdits()
    scheduleHistogramUpdate()
}

fun MainScreenViewModel.onSliderReset(id: AdjustmentId) {
    val updated = darkroomSession.resetSlider(id) ?: return
    _uiState.update {
        it.copy(
            activeEdits = updated,
            canUndo = darkroomSession.canUndo(),
            canRedo = darkroomSession.canRedo(),
            undoTitle = darkroomSession.undoTitle(),
            redoTitle = darkroomSession.redoTitle()
        )
    }
    scheduleAutoPersistEdits()
    scheduleHistogramUpdate()
}

fun MainScreenViewModel.undoEdit() {
    val updated = darkroomSession.undo() ?: return
    _uiState.update {
        it.copy(
            activeEdits = updated,
            canUndo = darkroomSession.canUndo(),
            canRedo = darkroomSession.canRedo(),
            undoTitle = darkroomSession.undoTitle(),
            redoTitle = darkroomSession.redoTitle()
        )
    }
    scheduleAutoPersistEdits()
    scheduleHistogramUpdate(immediate = true)
}

fun MainScreenViewModel.redoEdit() {
    val updated = darkroomSession.redo() ?: return
    _uiState.update {
        it.copy(
            activeEdits = updated,
            canUndo = darkroomSession.canUndo(),
            canRedo = darkroomSession.canRedo(),
            undoTitle = darkroomSession.undoTitle(),
            redoTitle = darkroomSession.redoTitle()
        )
    }
    scheduleAutoPersistEdits()
    scheduleHistogramUpdate(immediate = true)
}

internal fun MainScreenViewModel.toLibraryPhotoItem(item: CullingItem): LibraryPhotoItem = LibraryPhotoItem(
    path = item.dngFile.absolutePath,
    fileName = item.displayName,
    cameraMake = null,
    cameraModel = null,
    lensModel = null,
    focalLength = null,
    takenTime = item.timestamp / 1000L,
    keywords = null,
    rating = item.rating,
    status = item.status.lowercase(),
    hasEdits = item.hasEdits,
    albumMemberships = emptyList(),
    isRaw = true,
    derivativeStem = null
)

internal fun MainScreenViewModel.syncLibrarySnapshot(items: List<CullingItem>, selectPath: String? = null) {
    val byPath = items.associateBy { it.dngFile.absolutePath }
    librarySession.setPhotos(items.map(::toLibraryPhotoItem))
    if (selectPath != null) {
        librarySession.selectSingle(selectPath)
    }
    val counts = librarySession.sidebarCounts()
    val visible = librarySession.visiblePaths().mapNotNull { byPath[it] }
    _uiState.update { current ->
        current.copy(
            cullingItems = items,
            sidebarCounts = counts,
            visibleCullingItems = visible
        )
    }
}

internal fun MainScreenViewModel.reconcileSelectionWithVisible(
    visible: List<CullingItem>,
    preferredIndex: Int = 0
) {
    val current = _uiState.value.selectedCullingItem
    val stillVisible = current?.let { c -> visible.find { it.stem == c.stem } }
    if (stillVisible != null) {
        if (stillVisible != current) {
            _uiState.update { it.copy(selectedCullingItem = stillVisible) }
        }
        return
    }
    if (visible.isNotEmpty()) {
        val target = visible[preferredIndex.coerceIn(0, visible.lastIndex)]
        selectCullingItem(target)
        return
    }
    loadDataJob?.cancel()
    autoToneJob?.cancel()
    autoWbJob?.cancel()
    histogramDebounceJob?.cancel()
    activeRawPreview = null
    loadedItemStem = null
    _uiState.update {
        it.copy(
            selectedCullingItem = null,
            loadedEditsStem = null,
            histogramRecord = null,
            activeMetadata = null,
            activeExif = null,
            activeLensCoefficients = null,
            canUndo = false,
            canRedo = false,
            undoTitle = null,
            redoTitle = null,
            activeImageWidth = 0,
            activeImageHeight = 0
        )
    }
}

fun MainScreenViewModel.setFilmstripFilter(preset: FilmstripFilterPreset) {
    val current = _uiState.value.selectedCullingItem
    val prevIndex = if (current != null) {
        _uiState.value.visibleCullingItems.indexOfFirst { it.stem == current.stem }.coerceAtLeast(0)
    } else {
        0
    }
    librarySession.setFilter(preset.toLibraryFilter())
    val byPath = _uiState.value.cullingItems.associateBy { it.dngFile.absolutePath }
    val visible = librarySession.visiblePaths().mapNotNull { byPath[it] }
    _uiState.update {
        it.copy(
            libraryFilter = preset,
            sidebarCounts = librarySession.sidebarCounts(),
            visibleCullingItems = visible
        )
    }
    reconcileSelectionWithVisible(visible, prevIndex)
}
