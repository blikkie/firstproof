package photo.firstproof.camera.ui.main

import android.app.Application
import android.content.Context
import android.graphics.Bitmap
import android.util.Log
import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import photo.firstproof.camera.core.culling.FilmstripThumbnailCache
import photo.firstproof.camera.core.share.ExportShareOptions
import uniffi.firstproof_core.editsCacheSignature
import uniffi.firstproof_engine.CropAspectRatioPreset
import uniffi.firstproof_engine.EditSettings
import java.security.MessageDigest

internal fun MainScreenViewModel.syncActiveItemEditedState(stem: String, edits: EditSettings) {
    val state = _uiState.value
    val currentItem = state.selectedCullingItem
    if (currentItem?.stem != stem) return

    val hasEdits = DarkroomEditsReducer.computeHasEdits(
        edits = edits,
        asShotTemp = state.darkroomAsShotTemperature,
        asShotTint = state.darkroomAsShotTint,
        exifRotation = state.activeExifRotation,
        exifFlipH = state.activeExifFlipH,
        exifFlipV = state.activeExifFlipV
    )
    val sig = if (hasEdits) safeEditsSignature(edits) else null
    if (currentItem.hasEdits == hasEdits && currentItem.editsSignature == sig) return

    _uiState.update { current ->
        val item = current.selectedCullingItem ?: return@update current
        if (item.stem != stem) return@update current
        val updatedItem = item.copy(hasEdits = hasEdits, editsSignature = sig)
        val updatedList = current.cullingItems.map { if (it.stem == stem) updatedItem else it }
        current.copy(
            cullingItems = updatedList,
            selectedCullingItem = updatedItem
        )
    }
}

fun MainScreenViewModel.onThumbnailSnapshotCaptured(stem: String, bitmap: Bitmap) {
    if (stem.isBlank() || bitmap.isRecycled) return
    FilmstripThumbnailCache.putInMemory(stem, bitmap)
    val version = System.nanoTime()
    _uiState.update { current ->
        current.copy(thumbnailVersions = current.thumbnailVersions + (stem to version))
    }
}

internal fun MainScreenViewModel.persistCachedThumbnailToDisk(stem: String, edits: EditSettings) {
    val sig = safeEditsSignature(edits) ?: return
    val bmp = FilmstripThumbnailCache.getInMemory(stem) ?: return
    FilmstripThumbnailCache.saveToDisk(getApplication<Application>().cacheDir, stem, sig, bmp)
}

internal fun MainScreenViewModel.clearThumbnailCacheForStem(stem: String) {
    FilmstripThumbnailCache.removeInMemory(stem)
    FilmstripThumbnailCache.clearDiskForStem(getApplication<Application>().cacheDir, stem)
}

internal fun safeEditsSignature(edits: EditSettings): String? {
    return try {
        val rawJson = editsCacheSignature(edits)
        val digest = MessageDigest.getInstance("SHA-256")
            .digest(rawJson.toByteArray(Charsets.UTF_8))
        digest.take(8).joinToString("") { "%02x".format(it) }
    } catch (e: Exception) {
        Log.w("MainScreenViewModel", "Failed computing editsCacheSignature: ${e.message}")
        null
    }
}

fun MainScreenViewModel.setExportSheetOpen(isOpen: Boolean) {
    _uiState.update { it.copy(isExportSheetOpen = isOpen, exportErrorMessage = null) }
}

fun MainScreenViewModel.updateExportOptions(options: ExportShareOptions) {
    val clamped = options.copy(jpegQuality = options.jpegQuality.coerceIn(50, 100))
    _uiState.update { it.copy(exportOptions = clamped, exportErrorMessage = null) }
}

fun MainScreenViewModel.shareCurrentProof(
    context: Context,
    options: ExportShareOptions = _uiState.value.exportOptions
) {
    val current = _uiState.value.selectedCullingItem ?: return
    if (_uiState.value.isSharingProof) return
    val edits = _uiState.value.activeEdits
    val lensCoeffs = _uiState.value.activeLensCoefficients
    val effectiveOptions = options.copy(jpegQuality = options.jpegQuality.coerceIn(50, 100))

    _uiState.update { it.copy(isSharingProof = true, exportErrorMessage = null) }
    viewModelScope.launch(Dispatchers.IO) {
        try {
            val chooserIntent = shareService.createShareChooserIntent(current, edits, effectiveOptions, lensCoeffs)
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

/**
 * Resets all develop modifications for the active capture back to its as-shot baseline
 * (EXIF orientation, camera as-shot white balance, 0.0 EV, no film/print emulation).
 */
fun MainScreenViewModel.resetAllEdits() {
    val item = _uiState.value.selectedCullingItem ?: return
    persistEditsJob?.cancel()
    autoToneJob?.cancel()
    autoWbJob?.cancel()
    viewModelScope.launch(Dispatchers.IO) {
        val (baselineEdits, asShotWb) = cullingRepository.resolveBaselineEdits(item)
        val (asShotTemp, asShotTint) = asShotWb
        clearThumbnailCacheForStem(item.stem)
        withContext(Dispatchers.Main) {
            if (_uiState.value.selectedCullingItem?.stem == item.stem) {
                val version = System.nanoTime()
                _uiState.update { current ->
                    val updatedSelected = current.selectedCullingItem?.let {
                        if (it.stem == item.stem) it.copy(hasEdits = false, editsSignature = null) else it
                    }
                    val updatedList = current.cullingItems.map {
                        if (it.stem == item.stem) it.copy(hasEdits = false, editsSignature = null) else it
                    }
                    current.copy(
                        cullingItems = updatedList,
                        selectedCullingItem = updatedSelected,
                        activeEdits = baselineEdits,
                        darkroomAsShotTemperature = asShotTemp,
                        darkroomAsShotTint = asShotTint,
                        isComputingAutoTone = false,
                        isComputingAutoWb = false,
                        cropAspectPreset = CropAspectRatioPreset.ORIGINAL,
                        thumbnailVersions = current.thumbnailVersions + (item.stem to version)
                    )
                }
                scheduleHistogramUpdate(immediate = true)
            }
        }
        cullingRepository.updateEdits(item, baselineEdits)
    }
}
