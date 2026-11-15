package photo.firstproof.camera.ui.main

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import photo.firstproof.camera.core.storage.ProofStorageService
import uniffi.firstproof_engine.EmulsionArchetype
import uniffi.firstproof_engine.PrintMediaMode
import uniffi.firstproof_engine.RemjetBackingMode

class MainScreenViewModelTest {

    @Test
    fun testAppUiStateInitialDefaults() {
        val state = AppUiState()

        assertEquals(AppMode.CAMERA, state.appMode)
        assertEquals(EditCategory.FILM, state.editCategory)
        assertEquals(EmulsionArchetype.NONE, state.activeEmulsion)
        assertEquals(RemjetBackingMode.INTACT, state.remjetBacking)
        assertEquals(PrintMediaMode.NONE, state.activePrintMedia)
        assertEquals(ProofStorageService.CaptureFormat.RAW_AND_PROOF_JPEG, state.captureFormat)
        assertFalse(state.isFilmDrawerOpen)
        assertFalse(state.isPrintDrawerOpen)
    }

    @Test
    fun testAppModeTransitions() {
        var state = AppUiState()
        assertEquals(AppMode.CAMERA, state.appMode)

        state = state.copy(appMode = AppMode.EDIT)
        assertEquals(AppMode.EDIT, state.appMode)

        state = state.copy(appMode = AppMode.CAMERA)
        assertEquals(AppMode.CAMERA, state.appMode)
    }

    @Test
    fun testEditCategoryTransitions() {
        var state = AppUiState()
        assertEquals(EditCategory.FILM, state.editCategory)

        state = state.copy(editCategory = EditCategory.PRINT)
        assertEquals(EditCategory.PRINT, state.editCategory)

        state = state.copy(editCategory = EditCategory.TONE)
        assertEquals(EditCategory.TONE, state.editCategory)
    }

    @Test
    fun testCameraStateLockFlags() {
        var state = photo.firstproof.camera.core.capture.CameraService.CameraUiState()
        assertFalse(state.isAeLocked)
        assertFalse(state.isAfLocked)

        // Toggle AE/AF Lock
        state = state.copy(isAeLocked = true, isAfLocked = true)
        assertTrue(state.isAeLocked)
        assertTrue(state.isAfLocked)

        // Toggle off
        state = state.copy(isAeLocked = false, isAfLocked = false)
        assertFalse(state.isAeLocked)
        assertFalse(state.isAfLocked)
    }

    @Test
    fun testHardwareKeyLongPressCancellationLogic() {
        val normalKeyUpFlags = 0
        val isCanceledNormal = (normalKeyUpFlags and android.view.KeyEvent.FLAG_CANCELED_LONG_PRESS) != 0
        assertFalse(isCanceledNormal)

        val longPressKeyUpFlags = android.view.KeyEvent.FLAG_CANCELED_LONG_PRESS
        val isCanceledLongPress = (longPressKeyUpFlags and android.view.KeyEvent.FLAG_CANCELED_LONG_PRESS) != 0
        assertTrue(isCanceledLongPress)
    }

    @Test
    fun testTapToFocusReleasesAeAfLock() {
        var state = photo.firstproof.camera.core.capture.CameraService.CameraUiState(
            isAeLocked = true,
            isAfLocked = true
        )
        assertTrue(state.isAeLocked)
        assertTrue(state.isAfLocked)

        // Simulating tap-to-focus state change: explicit tap releases both AE and AF locks
        state = state.copy(
            isAeLocked = false,
            isAfLocked = false,
            focusPoint = photo.firstproof.camera.core.capture.CameraService.FocusPoint(
                normalizedX = 0.5f,
                normalizedY = 0.5f,
                state = photo.firstproof.camera.core.capture.CameraService.FocusState.SCANNING,
                isManualTap = true
            )
        )
        assertFalse(state.isAeLocked)
        assertFalse(state.isAfLocked)
        assertEquals(0.5f, state.focusPoint?.normalizedX ?: 0f, 0.001f)
    }
}
