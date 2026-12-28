package photo.firstproof.camera.ui.main

import android.app.Activity
import android.app.Application
import android.app.KeyguardManager
import android.content.ActivityNotFoundException
import android.content.Context
import android.content.ContextWrapper
import android.content.Intent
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
        val updatedVisible = current.visibleCullingItems.map { if (it.stem == stem) updatedItem else it }
        current.copy(
            cullingItems = updatedList,
            visibleCullingItems = updatedVisible,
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
        val chooserIntent = shareService.createShareChooserIntent(current, edits, effectiveOptions, lensCoeffs)
        withContext(Dispatchers.Main) {
            if (chooserIntent != null) {
                launchShareChooser(context, chooserIntent)
            } else {
                _uiState.update {
                    it.copy(
                        isSharingProof = false,
                        exportErrorMessage = "Could not render archival proof for sharing."
                    )
                }
            }
        }
    }
}

internal enum class ShareLaunchAction {
    DISMISS_KEYGUARD_THEN_START,
    START_IN_ACTIVITY_TASK,
    START_NEW_TASK,
    REQUIRE_UNLOCK,
    ABORT_DEAD_ACTIVITY
}

internal fun resolveShareLaunchAction(
    hasActivity: Boolean,
    isActivityAlive: Boolean,
    isKeyguardLocked: Boolean
): ShareLaunchAction {
    return when {
        hasActivity && !isActivityAlive -> ShareLaunchAction.ABORT_DEAD_ACTIVITY
        hasActivity && isKeyguardLocked -> ShareLaunchAction.DISMISS_KEYGUARD_THEN_START
        hasActivity -> ShareLaunchAction.START_IN_ACTIVITY_TASK
        isKeyguardLocked -> ShareLaunchAction.REQUIRE_UNLOCK
        else -> ShareLaunchAction.START_NEW_TASK
    }
}

private tailrec fun Context.findActivity(): Activity? = when (this) {
    is Activity -> this
    is ContextWrapper -> {
        val base = baseContext
        if (base == null || base === this) null else base.findActivity()
    }
    else -> null
}

private fun MainScreenViewModel.launchShareChooser(context: Context, chooserIntent: Intent) {
    val activity = context.findActivity()
    val hasActivity = activity != null
    val isActivityAlive = activity != null && !activity.isFinishing && !activity.isDestroyed
    val keyguardManager = context.getSystemService(KeyguardManager::class.java)
    val isLocked = keyguardManager?.isKeyguardLocked == true

    fun startChooserNow(starter: () -> Unit) {
        try {
            starter()
            _uiState.update {
                it.copy(
                    isSharingProof = false,
                    isExportSheetOpen = false,
                    exportErrorMessage = null
                )
            }
        } catch (e: ActivityNotFoundException) {
            Log.e("MainScreenViewModel", "No activity found to handle share chooser: ${e.message}", e)
            _uiState.update {
                it.copy(
                    isSharingProof = false,
                    exportErrorMessage = "No share handler available on this device."
                )
            }
        }
    }

    when (resolveShareLaunchAction(hasActivity = hasActivity, isActivityAlive = isActivityAlive, isKeyguardLocked = isLocked)) {
        ShareLaunchAction.ABORT_DEAD_ACTIVITY -> {
            _uiState.update { it.copy(isSharingProof = false) }
        }
        ShareLaunchAction.REQUIRE_UNLOCK -> {
            _uiState.update {
                it.copy(
                    isSharingProof = false,
                    exportErrorMessage = "Unlock device to share archival proof."
                )
            }
        }
        ShareLaunchAction.START_IN_ACTIVITY_TASK -> {
            startChooserNow { activity!!.startActivity(chooserIntent) }
        }
        ShareLaunchAction.START_NEW_TASK -> {
            chooserIntent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            startChooserNow { context.applicationContext.startActivity(chooserIntent) }
        }
        ShareLaunchAction.DISMISS_KEYGUARD_THEN_START -> {
            val activeActivity = activity!!
            keyguardManager!!.requestDismissKeyguard(
                activeActivity,
                object : KeyguardManager.KeyguardDismissCallback() {
                    override fun onDismissSucceeded() {
                        if (activeActivity.isFinishing || activeActivity.isDestroyed) {
                            _uiState.update { it.copy(isSharingProof = false) }
                            return
                        }
                        startChooserNow { activeActivity.startActivity(chooserIntent) }
                    }

                    override fun onDismissCancelled() {
                        _uiState.update {
                            it.copy(
                                isSharingProof = false,
                                exportErrorMessage = "Unlock device to share archival proof."
                            )
                        }
                    }

                    override fun onDismissError() {
                        _uiState.update {
                            it.copy(
                                isSharingProof = false,
                                exportErrorMessage = "Could not unlock device to open share sheet."
                            )
                        }
                    }
                }
            )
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
                darkroomSession.commitEdits("Reset All", baselineEdits)
                val version = System.nanoTime()
                _uiState.update { current ->
                    val updatedSelected = current.selectedCullingItem?.let {
                        if (it.stem == item.stem) it.copy(hasEdits = false, editsSignature = null) else it
                    }
                    val updatedList = current.cullingItems.map {
                        if (it.stem == item.stem) it.copy(hasEdits = false, editsSignature = null) else it
                    }
                    val updatedVisible = current.visibleCullingItems.map {
                        if (it.stem == item.stem) it.copy(hasEdits = false, editsSignature = null) else it
                    }
                    current.copy(
                        cullingItems = updatedList,
                        visibleCullingItems = updatedVisible,
                        selectedCullingItem = updatedSelected,
                        activeEdits = baselineEdits,
                        darkroomAsShotTemperature = asShotTemp,
                        darkroomAsShotTint = asShotTint,
                        canUndo = darkroomSession.canUndo(),
                        canRedo = darkroomSession.canRedo(),
                        undoTitle = darkroomSession.undoTitle(),
                        redoTitle = darkroomSession.redoTitle(),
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
