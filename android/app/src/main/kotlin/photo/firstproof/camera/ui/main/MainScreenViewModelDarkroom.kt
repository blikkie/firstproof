package photo.firstproof.camera.ui.main

import android.util.Log
import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import photo.firstproof.camera.core.darkroom.NormalizedCropRect
import uniffi.firstproof_core.computeAutoAdjustments
import uniffi.firstproof_core.computeAutoAdjustmentsFromBuffer
import uniffi.firstproof_core.computeAutoWhiteBalance
import uniffi.firstproof_core.computeAutoWhiteBalanceFromBuffer
import uniffi.firstproof_engine.CropAspectRatioPreset
import uniffi.firstproof_engine.EmulsionArchetype
import uniffi.firstproof_engine.EmulsionFormat
import uniffi.firstproof_engine.EnlargerFilterMode
import uniffi.firstproof_engine.PrintMediaMode
import uniffi.firstproof_engine.RemjetBackingMode
import uniffi.firstproof_engine.WhiteBalancePreset

fun MainScreenViewModel.setEmulsion(archetype: EmulsionArchetype, remjet: RemjetBackingMode = RemjetBackingMode.INTACT) {
    val next = DarkroomEditsReducer.applyEmulsionSelectionToEdits(_uiState.value.activeEdits, archetype, remjet)
    _uiState.update { it.copy(isFilmDrawerOpen = false) }
    commitDiscreteEdits("Emulsion", next)
}

fun MainScreenViewModel.setEmulsionFormat(format: EmulsionFormat) {
    commitDiscreteEdits("Film Format", _uiState.value.activeEdits.copy(`emulsionFormat` = format), updateHistogram = false)
}

fun MainScreenViewModel.setEmulsionGrainEnabled(enabled: Boolean) {
    commitDiscreteEdits(
        "Emulsion Grain",
        DarkroomEditsReducer.applyGrainToggleToEdits(_uiState.value.activeEdits, enabled),
        updateHistogram = false
    )
}

fun MainScreenViewModel.toggleRemjetBacking() {
    val next = if (_uiState.value.activeEdits.remjetBacking == RemjetBackingMode.INTACT) {
        RemjetBackingMode.STRIPPED
    } else {
        RemjetBackingMode.INTACT
    }
    setRemjetBacking(next)
}

fun MainScreenViewModel.setRemjetBacking(mode: RemjetBackingMode) {
    commitDiscreteEdits("Rem-Jet Backing", _uiState.value.activeEdits.copy(`remjetBacking` = mode), updateHistogram = false)
}

fun MainScreenViewModel.setPrintMedia(printMedia: PrintMediaMode) {
    _uiState.update { it.copy(isPrintDrawerOpen = false) }
    commitDiscreteEdits("Print Media", _uiState.value.activeEdits.copy(`printMedia` = printMedia))
}

fun MainScreenViewModel.setEnlargerFilter(filter: EnlargerFilterMode) {
    commitDiscreteEdits("Enlarger Filter", _uiState.value.activeEdits.copy(`enlargerFilter` = filter), updateHistogram = false)
}

fun MainScreenViewModel.applyAutoTone() {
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
                    val next = DarkroomEditsReducer.applyAutoAdjustmentsToEdits(_uiState.value.activeEdits, adj)
                    _uiState.update { it.copy(isComputingAutoTone = false) }
                    commitDiscreteEdits("Auto Tone", next)
                    scheduleHistogramUpdate(immediate = true)
                } else {
                    _uiState.update { it.copy(isComputingAutoTone = false) }
                }
            }
        }
    }
}

fun MainScreenViewModel.applyAutoWhiteBalance() {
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
                    val next = DarkroomEditsReducer.applyWhiteBalanceResultToEdits(_uiState.value.activeEdits, wb)
                    _uiState.update { it.copy(isComputingAutoWb = false) }
                    commitDiscreteEdits("Auto White Balance", next, updateHistogram = false)
                } else {
                    _uiState.update { it.copy(isComputingAutoWb = false) }
                }
            }
        }
    }
}

fun MainScreenViewModel.applyWhiteBalancePreset(preset: WhiteBalancePreset) {
    if (preset == WhiteBalancePreset.AUTO) {
        applyAutoWhiteBalance()
        return
    }
    val state = _uiState.value
    val updated = DarkroomEditsReducer.applyWhiteBalancePresetToEdits(
        edits = state.activeEdits,
        preset = preset,
        asShotTemp = state.darkroomAsShotTemperature,
        asShotTint = state.darkroomAsShotTint
    )
    commitDiscreteEdits("White Balance", updated, updateHistogram = false)
}

fun MainScreenViewModel.resetSplitToning() {
    commitDiscreteEdits("Reset Split Toning", DarkroomEditsReducer.resetSplitToningOnEdits(_uiState.value.activeEdits), updateHistogram = false)
}

fun MainScreenViewModel.toggleDistortionCorrection() {
    val current = _uiState.value.activeEdits
    commitDiscreteEdits("Lens Distortion", current.copy(`lensCorrectionEnabled` = !current.lensCorrectionEnabled))
}

fun MainScreenViewModel.toggleChromaticAberration() {
    val current = _uiState.value.activeEdits
    commitDiscreteEdits("Chromatic Aberration", current.copy(`tcaCorrectionEnabled` = !current.tcaCorrectionEnabled))
}

fun MainScreenViewModel.toggleVignettingCorrection() {
    val current = _uiState.value.activeEdits
    commitDiscreteEdits("Optical Vignetting", current.copy(`vignettingCorrectionEnabled` = !current.vignettingCorrectionEnabled))
}

fun MainScreenViewModel.toggleLensCorrection() = toggleDistortionCorrection()

private fun MainScreenViewModel.resolveActiveImageDimensions(): Pair<Int, Int> {
    val state = _uiState.value
    if (state.activeImageWidth > 0 && state.activeImageHeight > 0) {
        return state.activeImageWidth to state.activeImageHeight
    }
    val raw = activeRawPreview?.takeIf { it.first == state.selectedCullingItem?.stem }?.second
    if (raw != null && raw.width > 0u && raw.height > 0u) {
        return raw.width.toInt() to raw.height.toInt()
    }
    return 4000 to 3000
}

fun MainScreenViewModel.updateCropRect(sensorCrop: NormalizedCropRect, persistImmediately: Boolean = false) {
    val next = DarkroomEditsReducer.applyCropRectToEdits(_uiState.value.activeEdits, sensorCrop)
    darkroomSession.setEdits(next)
    _uiState.update { it.copy(activeEdits = next) }
    if (persistImmediately) {
        scheduleAutoPersistEdits()
        scheduleHistogramUpdate()
    }
}

fun MainScreenViewModel.updateStraightenAngle(angleDegrees: Float, persistImmediately: Boolean = true) {
    val next = DarkroomEditsReducer.applyStraightenAngleToEdits(_uiState.value.activeEdits, angleDegrees)
    darkroomSession.setEdits(next)
    _uiState.update { it.copy(activeEdits = next) }
    if (persistImmediately) {
        scheduleAutoPersistEdits()
    }
}

fun MainScreenViewModel.commitCropGesture() {
    scheduleAutoPersistEdits()
    scheduleHistogramUpdate()
}

fun MainScreenViewModel.selectCropAspectPreset(preset: CropAspectRatioPreset) {
    val (texW, texH) = resolveActiveImageDimensions()
    val next = DarkroomEditsReducer.applyCropAspectPresetToEdits(_uiState.value.activeEdits, preset, texW, texH)
    _uiState.update { it.copy(cropAspectPreset = preset) }
    commitDiscreteEdits("Crop Aspect", next)
}

fun MainScreenViewModel.flipCropOrientation() {
    val (texW, texH) = resolveActiveImageDimensions()
    val next = DarkroomEditsReducer.flipCropOrientationOnEdits(_uiState.value.activeEdits, texW, texH)
    commitDiscreteEdits("Flip Crop Aspect", next)
}

fun MainScreenViewModel.toggleCropConstrain() {
    commitDiscreteEdits("Constrain Crop", DarkroomEditsReducer.toggleCropConstrainOnEdits(_uiState.value.activeEdits), updateHistogram = false)
}

fun MainScreenViewModel.rotateClockwise() {
    commitDiscreteEdits("Rotate 90° CW", DarkroomEditsReducer.rotateClockwiseOnEdits(_uiState.value.activeEdits), updateHistogram = false)
}

fun MainScreenViewModel.rotateCounterClockwise() {
    commitDiscreteEdits("Rotate 90° CCW", DarkroomEditsReducer.rotateCounterClockwiseOnEdits(_uiState.value.activeEdits), updateHistogram = false)
}

fun MainScreenViewModel.toggleFlipHorizontal() {
    commitDiscreteEdits("Flip Horizontal", DarkroomEditsReducer.toggleFlipHorizontalOnEdits(_uiState.value.activeEdits), updateHistogram = false)
}

fun MainScreenViewModel.toggleFlipVertical() {
    commitDiscreteEdits("Flip Vertical", DarkroomEditsReducer.toggleFlipVerticalOnEdits(_uiState.value.activeEdits), updateHistogram = false)
}

fun MainScreenViewModel.resetCropAndGeometry() {
    val next = DarkroomEditsReducer.resetCropAndGeometryOnEdits(_uiState.value.activeEdits)
    _uiState.update { it.copy(cropAspectPreset = CropAspectRatioPreset.ORIGINAL) }
    commitDiscreteEdits("Reset Crop", next)
    scheduleHistogramUpdate(immediate = true)
}

fun MainScreenViewModel.updateMetadata(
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

