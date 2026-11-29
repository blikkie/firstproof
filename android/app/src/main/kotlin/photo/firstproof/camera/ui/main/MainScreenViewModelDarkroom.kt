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
    _uiState.update {
        it.copy(
            activeEdits = DarkroomEditsReducer.applyEmulsionSelectionToEdits(it.activeEdits, archetype, remjet),
            isFilmDrawerOpen = false
        )
    }
    scheduleAutoPersistEdits()
}

fun MainScreenViewModel.setEmulsionFormat(format: EmulsionFormat) {
    _uiState.update { it.copy(activeEdits = it.activeEdits.copy(`emulsionFormat` = format)) }
    scheduleAutoPersistEdits()
}

fun MainScreenViewModel.setEmulsionGrainEnabled(enabled: Boolean) {
    _uiState.update { it.copy(activeEdits = DarkroomEditsReducer.applyGrainToggleToEdits(it.activeEdits, enabled)) }
    scheduleAutoPersistEdits()
}

fun MainScreenViewModel.updateGrainSize(size: Float) {
    val clamped = size.coerceIn(0.2f, 3.0f)
    _uiState.update { it.copy(activeEdits = it.activeEdits.copy(`grainSize` = clamped)) }
    scheduleAutoPersistEdits()
}

fun MainScreenViewModel.updateGrainAmount(amount: Float) {
    val clamped = amount.coerceIn(0.0f, 2.0f)
    _uiState.update { it.copy(activeEdits = it.activeEdits.copy(`grainAmount` = clamped)) }
    scheduleAutoPersistEdits()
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
    val newEdits = _uiState.value.activeEdits.copy(`remjetBacking` = mode)
    _uiState.update {
        it.copy(activeEdits = newEdits)
    }
    scheduleAutoPersistEdits()
}

fun MainScreenViewModel.setPrintMedia(printMedia: PrintMediaMode) {
    val newEdits = _uiState.value.activeEdits.copy(`printMedia` = printMedia)
    _uiState.update {
        it.copy(
            activeEdits = newEdits,
            isPrintDrawerOpen = false
        )
    }
    scheduleAutoPersistEdits()
}

fun MainScreenViewModel.setEnlargerFilter(filter: EnlargerFilterMode) {
    _uiState.update { it.copy(activeEdits = it.activeEdits.copy(`enlargerFilter` = filter)) }
    scheduleAutoPersistEdits()
}

fun MainScreenViewModel.updatePrintPaperGrade(grade: Float) {
    val clamped = grade.coerceIn(-2.0f, 2.0f)
    _uiState.update { it.copy(activeEdits = it.activeEdits.copy(`printPaperGrade` = clamped)) }
    scheduleAutoPersistEdits()
}

fun MainScreenViewModel.updatePrintProcessDepth(depth: Float) {
    val clamped = depth.coerceIn(0.0f, 100.0f)
    _uiState.update { it.copy(activeEdits = it.activeEdits.copy(`printProcessDepth` = clamped)) }
    scheduleAutoPersistEdits()
}

fun MainScreenViewModel.setPushPullEv(ev: Float) {
    val newEdits = _uiState.value.activeEdits.copy(`emulsionExposure` = ev)
    _uiState.update {
        it.copy(activeEdits = newEdits)
    }
    scheduleAutoPersistEdits()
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
                    _uiState.update { current ->
                        current.copy(
                            activeEdits = DarkroomEditsReducer.applyAutoAdjustmentsToEdits(current.activeEdits, adj),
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
                    _uiState.update { current ->
                        current.copy(
                            activeEdits = DarkroomEditsReducer.applyWhiteBalanceResultToEdits(current.activeEdits, wb),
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
    _uiState.update { it.copy(activeEdits = updated) }
    scheduleAutoPersistEdits()
}

fun MainScreenViewModel.updateDeepBlue(value: Float) {
    _uiState.update { it.copy(activeEdits = it.activeEdits.copy(`deepBlue` = value.coerceIn(-100.0f, 100.0f))) }
    scheduleAutoPersistEdits()
}

fun MainScreenViewModel.updateFoliage(value: Float) {
    _uiState.update { it.copy(activeEdits = it.activeEdits.copy(`foliage` = value.coerceIn(-100.0f, 100.0f))) }
    scheduleAutoPersistEdits()
}

fun MainScreenViewModel.updateSplitToningShadowHue(hue: Float) {
    _uiState.update { it.copy(activeEdits = DarkroomEditsReducer.applySplitToningToEdits(it.activeEdits, shadowHue = hue)) }
    scheduleAutoPersistEdits()
}

fun MainScreenViewModel.updateSplitToningShadowSat(sat: Float) {
    _uiState.update { it.copy(activeEdits = DarkroomEditsReducer.applySplitToningToEdits(it.activeEdits, shadowSat = sat)) }
    scheduleAutoPersistEdits()
}

fun MainScreenViewModel.updateSplitToningHighlightHue(hue: Float) {
    _uiState.update { it.copy(activeEdits = DarkroomEditsReducer.applySplitToningToEdits(it.activeEdits, highlightHue = hue)) }
    scheduleAutoPersistEdits()
}

fun MainScreenViewModel.updateSplitToningHighlightSat(sat: Float) {
    _uiState.update { it.copy(activeEdits = DarkroomEditsReducer.applySplitToningToEdits(it.activeEdits, highlightSat = sat)) }
    scheduleAutoPersistEdits()
}

fun MainScreenViewModel.updateSplitToningBalance(balance: Float) {
    _uiState.update { it.copy(activeEdits = DarkroomEditsReducer.applySplitToningToEdits(it.activeEdits, balance = balance)) }
    scheduleAutoPersistEdits()
}

fun MainScreenViewModel.resetSplitToning() {
    _uiState.update { it.copy(activeEdits = DarkroomEditsReducer.resetSplitToningOnEdits(it.activeEdits)) }
    scheduleAutoPersistEdits()
}

fun MainScreenViewModel.updateSharpeningAmount(amount: Float) {
    _uiState.update { it.copy(activeEdits = it.activeEdits.copy(`sharpeningAmount` = amount.coerceIn(0.0f, 100.0f))) }
    scheduleAutoPersistEdits()
}

fun MainScreenViewModel.updateSharpeningRadius(radius: Float) {
    _uiState.update { it.copy(activeEdits = it.activeEdits.copy(`sharpeningRadius` = radius.coerceIn(0.5f, 3.0f))) }
    scheduleAutoPersistEdits()
}

fun MainScreenViewModel.updateSharpeningMasking(masking: Float) {
    _uiState.update { it.copy(activeEdits = it.activeEdits.copy(`sharpeningMasking` = masking.coerceIn(0.0f, 100.0f))) }
    scheduleAutoPersistEdits()
}

fun MainScreenViewModel.updateNoiseReduction(amount: Float) {
    _uiState.update { it.copy(activeEdits = it.activeEdits.copy(`noiseReduction` = amount.coerceIn(0.0f, 100.0f))) }
    scheduleAutoPersistEdits()
}

fun MainScreenViewModel.updateExposure(exposure: Float) {
    val newEdits = _uiState.value.activeEdits.copy(`exposure` = exposure)
    _uiState.value = _uiState.value.copy(activeEdits = newEdits)
    scheduleAutoPersistEdits()
    scheduleHistogramUpdate()
}

fun MainScreenViewModel.updateContrast(contrast: Float) {
    val newEdits = _uiState.value.activeEdits.copy(`contrast` = contrast)
    _uiState.value = _uiState.value.copy(activeEdits = newEdits)
    scheduleAutoPersistEdits()
    scheduleHistogramUpdate()
}

fun MainScreenViewModel.updateHighlights(highlights: Float) {
    val newEdits = _uiState.value.activeEdits.copy(`highlights` = highlights)
    _uiState.value = _uiState.value.copy(activeEdits = newEdits)
    scheduleAutoPersistEdits()
    scheduleHistogramUpdate()
}

fun MainScreenViewModel.updateShadows(shadows: Float) {
    val newEdits = _uiState.value.activeEdits.copy(`shadows` = shadows)
    _uiState.value = _uiState.value.copy(activeEdits = newEdits)
    scheduleAutoPersistEdits()
    scheduleHistogramUpdate()
}

fun MainScreenViewModel.updateTemperature(kelvin: Float) {
    val newEdits = _uiState.value.activeEdits.copy(`temperature` = kelvin)
    _uiState.value = _uiState.value.copy(activeEdits = newEdits)
    scheduleAutoPersistEdits()
}

fun MainScreenViewModel.updateTint(tint: Float) {
    val newEdits = _uiState.value.activeEdits.copy(`tint` = tint)
    _uiState.value = _uiState.value.copy(activeEdits = newEdits)
    scheduleAutoPersistEdits()
}

fun MainScreenViewModel.updateWhites(whites: Float) {
    val newEdits = _uiState.value.activeEdits.copy(`whites` = whites)
    _uiState.value = _uiState.value.copy(activeEdits = newEdits)
    scheduleAutoPersistEdits()
    scheduleHistogramUpdate()
}

fun MainScreenViewModel.updateBlacks(blacks: Float) {
    val newEdits = _uiState.value.activeEdits.copy(`blacks` = blacks)
    _uiState.value = _uiState.value.copy(activeEdits = newEdits)
    scheduleAutoPersistEdits()
    scheduleHistogramUpdate()
}

fun MainScreenViewModel.updateVibrance(vibrance: Float) {
    val newEdits = _uiState.value.activeEdits.copy(`vibrance` = vibrance)
    _uiState.value = _uiState.value.copy(activeEdits = newEdits)
    scheduleAutoPersistEdits()
}

fun MainScreenViewModel.updateSaturation(saturation: Float) {
    val newEdits = _uiState.value.activeEdits.copy(`saturation` = saturation)
    _uiState.value = _uiState.value.copy(activeEdits = newEdits)
    scheduleAutoPersistEdits()
}


fun MainScreenViewModel.toggleDistortionCorrection() {
    val current = _uiState.value.activeEdits.lensCorrectionEnabled
    val newEdits = _uiState.value.activeEdits.copy(`lensCorrectionEnabled` = !current)
    _uiState.value = _uiState.value.copy(activeEdits = newEdits)
    scheduleAutoPersistEdits()
    scheduleHistogramUpdate()
}

fun MainScreenViewModel.toggleChromaticAberration() {
    val current = _uiState.value.activeEdits.tcaCorrectionEnabled
    val newEdits = _uiState.value.activeEdits.copy(`tcaCorrectionEnabled` = !current)
    _uiState.value = _uiState.value.copy(activeEdits = newEdits)
    scheduleAutoPersistEdits()
    scheduleHistogramUpdate()
}

fun MainScreenViewModel.toggleVignettingCorrection() {
    val current = _uiState.value.activeEdits.vignettingCorrectionEnabled
    val newEdits = _uiState.value.activeEdits.copy(`vignettingCorrectionEnabled` = !current)
    _uiState.value = _uiState.value.copy(activeEdits = newEdits)
    scheduleAutoPersistEdits()
    scheduleHistogramUpdate()
}

fun MainScreenViewModel.toggleLensCorrection() = toggleDistortionCorrection()

fun MainScreenViewModel.updateDefringeAmount(amount: Float) {
    _uiState.update { it.copy(activeEdits = DarkroomEditsReducer.applyDefringeAmountToEdits(it.activeEdits, amount)) }
    scheduleAutoPersistEdits()
}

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
    _uiState.update {
        it.copy(activeEdits = DarkroomEditsReducer.applyCropRectToEdits(it.activeEdits, sensorCrop))
    }
    if (persistImmediately) {
        scheduleAutoPersistEdits()
        scheduleHistogramUpdate()
    }
}

fun MainScreenViewModel.updateStraightenAngle(angleDegrees: Float, persistImmediately: Boolean = true) {
    _uiState.update {
        it.copy(activeEdits = DarkroomEditsReducer.applyStraightenAngleToEdits(it.activeEdits, angleDegrees))
    }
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
    _uiState.update { current ->
        current.copy(
            cropAspectPreset = preset,
            activeEdits = DarkroomEditsReducer.applyCropAspectPresetToEdits(current.activeEdits, preset, texW, texH)
        )
    }
    scheduleAutoPersistEdits()
    scheduleHistogramUpdate()
}

fun MainScreenViewModel.flipCropOrientation() {
    val (texW, texH) = resolveActiveImageDimensions()
    _uiState.update { current ->
        current.copy(
            activeEdits = DarkroomEditsReducer.flipCropOrientationOnEdits(current.activeEdits, texW, texH)
        )
    }
    scheduleAutoPersistEdits()
    scheduleHistogramUpdate()
}

fun MainScreenViewModel.toggleCropConstrain() {
    _uiState.update {
        it.copy(activeEdits = DarkroomEditsReducer.toggleCropConstrainOnEdits(it.activeEdits))
    }
    scheduleAutoPersistEdits()
}

fun MainScreenViewModel.rotateClockwise() {
    _uiState.update {
        it.copy(activeEdits = DarkroomEditsReducer.rotateClockwiseOnEdits(it.activeEdits))
    }
    scheduleAutoPersistEdits()
}

fun MainScreenViewModel.rotateCounterClockwise() {
    _uiState.update {
        it.copy(activeEdits = DarkroomEditsReducer.rotateCounterClockwiseOnEdits(it.activeEdits))
    }
    scheduleAutoPersistEdits()
}

fun MainScreenViewModel.toggleFlipHorizontal() {
    _uiState.update {
        it.copy(activeEdits = DarkroomEditsReducer.toggleFlipHorizontalOnEdits(it.activeEdits))
    }
    scheduleAutoPersistEdits()
}

fun MainScreenViewModel.toggleFlipVertical() {
    _uiState.update {
        it.copy(activeEdits = DarkroomEditsReducer.toggleFlipVerticalOnEdits(it.activeEdits))
    }
    scheduleAutoPersistEdits()
}

fun MainScreenViewModel.resetCropAndGeometry() {
    _uiState.update { current ->
        current.copy(
            cropAspectPreset = CropAspectRatioPreset.ORIGINAL,
            activeEdits = DarkroomEditsReducer.resetCropAndGeometryOnEdits(current.activeEdits)
        )
    }
    scheduleAutoPersistEdits()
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

