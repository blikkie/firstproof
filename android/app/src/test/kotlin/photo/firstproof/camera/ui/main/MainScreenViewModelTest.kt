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
}
