package photo.firstproof.camera.ui.main

import photo.firstproof.camera.core.capture.*

import kotlinx.coroutines.flow.update
import photo.firstproof.camera.core.capture.CameraService
import photo.firstproof.camera.core.storage.ProofStorageService
import uniffi.firstproof_engine.EmulsionArchetype
import uniffi.firstproof_engine.PrintMediaMode
import uniffi.firstproof_engine.RemjetBackingMode

fun MainScreenViewModel.setFilmDrawerOpen(isOpen: Boolean) {
    _uiState.value = _uiState.value.copy(isFilmDrawerOpen = isOpen)
}

fun MainScreenViewModel.setPrintDrawerOpen(isOpen: Boolean) {
    _uiState.value = _uiState.value.copy(isPrintDrawerOpen = isOpen)
}

fun MainScreenViewModel.setQuickSettingsOpen(isOpen: Boolean) {
    _uiState.value = _uiState.value.copy(isQuickSettingsOpen = isOpen)
}

fun MainScreenViewModel.toggleZoneSystem() {
    _uiState.value = _uiState.value.copy(isZoneSystemExpanded = !_uiState.value.isZoneSystemExpanded)
}

fun MainScreenViewModel.setZoneSystemExpanded(expanded: Boolean) {
    _uiState.value = _uiState.value.copy(isZoneSystemExpanded = expanded)
}

fun MainScreenViewModel.cycleEmulsion(forward: Boolean = true) {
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

fun MainScreenViewModel.setCameraEmulsion(archetype: EmulsionArchetype, remjet: RemjetBackingMode = RemjetBackingMode.INTACT) {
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

fun MainScreenViewModel.setCameraPrintMedia(printMedia: PrintMediaMode) {
    _uiState.update { current ->
        current.copy(
            cameraPresets = current.cameraPresets.copy(printMedia = printMedia),
            isPrintDrawerOpen = false
        )
    }
}

fun MainScreenViewModel.toggleCameraDistortionCorrection() {
    _uiState.update { current ->
        current.copy(
            cameraPresets = current.cameraPresets.copy(
                distortionCorrectionEnabled = !current.cameraPresets.distortionCorrectionEnabled
            )
        )
    }
}

fun MainScreenViewModel.toggleCameraChromaticAberration() {
    _uiState.update { current ->
        current.copy(
            cameraPresets = current.cameraPresets.copy(
                chromaticAberrationEnabled = !current.cameraPresets.chromaticAberrationEnabled
            )
        )
    }
}

fun MainScreenViewModel.toggleCameraVignettingCorrection() {
    _uiState.update { current ->
        current.copy(
            cameraPresets = current.cameraPresets.copy(
                vignettingCorrectionEnabled = !current.cameraPresets.vignettingCorrectionEnabled
            )
        )
    }
}

fun MainScreenViewModel.toggleCameraLensCorrection() = toggleCameraDistortionCorrection()

fun MainScreenViewModel.onResume() {
    cameraService.resumeCamera()
}

fun MainScreenViewModel.onPause() {
    cameraService.closeCamera()
}


fun MainScreenViewModel.setPrime(prime: photo.firstproof.camera.core.capture.PrimeLens) {
    cameraService.setPrimeLens(prime)
}

fun MainScreenViewModel.toggleCameraFacing() {
    cameraService.toggleCameraFacing()
}

fun MainScreenViewModel.setExposureCompensation(ev: Float) {
    cameraService.setExposureCompensation(ev)
}

fun MainScreenViewModel.toggleExposureMode() {
    val current = _uiState.value.cameraState.exposureMode
    val next = if (current == CameraService.ExposureMode.AUTO_PROGRAM) {
        CameraService.ExposureMode.MANUAL
    } else {
        CameraService.ExposureMode.AUTO_PROGRAM
    }
    cameraService.setExposureMode(next)
}

fun MainScreenViewModel.toggleAeLock() {
    cameraService.toggleAeLock()
}

fun MainScreenViewModel.toggleAfLock() {
    cameraService.toggleAfLock()
}

fun MainScreenViewModel.toggleAeAfLock() {
    cameraService.toggleAeAfLock()
}

fun MainScreenViewModel.setProControlTab(tab: ProControlTab) {
    _uiState.value = _uiState.value.copy(activeProTab = tab)
}

fun MainScreenViewModel.setManualShutterSpeed(nanos: Long) {
    cameraService.setManualShutterSpeed(nanos)
}

fun MainScreenViewModel.setAutoShutter() {
    cameraService.setAutoShutter()
}

fun MainScreenViewModel.setManualIso(iso: Int) {
    cameraService.setManualIso(iso)
}

fun MainScreenViewModel.setAutoIso() {
    cameraService.setAutoIso()
}

fun MainScreenViewModel.setManualFocus(
    isManual: Boolean,
    distanceDiopters: Float = _uiState.value.cameraState.manualFocusDistanceDiopters
) {
    cameraService.setManualFocus(isManual, distanceDiopters)
}

fun MainScreenViewModel.toggleFocusPeaking() {
    _uiState.value = _uiState.value.copy(isFocusPeakingEnabled = !_uiState.value.isFocusPeakingEnabled)
}

fun MainScreenViewModel.cycleMeteringMode() {
    cameraService.cycleMeteringMode()
}

fun MainScreenViewModel.setMeteringMode(mode: photo.firstproof.camera.core.exposure.MeteringMode) {
    cameraService.setMeteringMode(mode)
}

fun MainScreenViewModel.setFocusPeakingEnabled(enabled: Boolean) {
    _uiState.value = _uiState.value.copy(isFocusPeakingEnabled = enabled)
}

fun MainScreenViewModel.setLoupeZoomActive(active: Boolean) {
    _uiState.value = _uiState.value.copy(isLoupeZoomActive = active)
}

fun MainScreenViewModel.toggleLoupeZoom() {
    _uiState.value = _uiState.value.copy(isLoupeZoomActive = !_uiState.value.isLoupeZoomActive)
}

fun MainScreenViewModel.setManualWb(isManual: Boolean, kelvin: Int = _uiState.value.cameraState.manualKelvin) {
    cameraService.setManualWb(isManual, kelvin)
}


fun MainScreenViewModel.setCaptureFormat(format: ProofStorageService.CaptureFormat) {
    _uiState.value = _uiState.value.copy(captureFormat = format)
}

fun MainScreenViewModel.toggleRawResolution() {
    cameraService.toggleRawResolution()
}

fun MainScreenViewModel.setRawResolutionPreference(preference: CameraService.RawResolutionPreference) {
    cameraService.setRawResolutionPreference(preference)
}

fun MainScreenViewModel.tapToFocus(normalizedX: Float, normalizedY: Float) {
    cameraService.tapToFocus(normalizedX, normalizedY)
}

fun MainScreenViewModel.resetFocusAndMetering() {
    cameraService.resetFocusAndMetering()
}

fun MainScreenViewModel.setFacePriorityEnabled(enabled: Boolean) {
    cameraService.setFacePriorityEnabled(enabled)
}

fun MainScreenViewModel.toggleFacePriority() {
    val current = _uiState.value.cameraState.isFacePriorityEnabled
    cameraService.setFacePriorityEnabled(!current)
}

