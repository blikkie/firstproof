package photo.firstproof.camera.ui.main

import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.Surface
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import photo.firstproof.camera.ui.camera.CameraView
import photo.firstproof.camera.ui.common.DarkBackground
import photo.firstproof.camera.ui.common.FilmStockChoice
import photo.firstproof.camera.ui.common.FilmStockChoices
import photo.firstproof.camera.ui.common.getEmulsionDisplayName
import photo.firstproof.camera.ui.common.getPrintMediaDisplayName
import photo.firstproof.camera.ui.edit.EditView
import photo.firstproof.camera.ui.edit.sheets.FilmStockBottomSheet
import photo.firstproof.camera.ui.edit.sheets.PrintMediaBottomSheet
import photo.firstproof.camera.ui.edit.sheets.QuickSettingsBottomSheet

@Composable
fun MainScreen(
    viewModel: MainScreenViewModel,
    modifier: Modifier = Modifier
) {
    val state by viewModel.uiState.collectAsStateWithLifecycle()

    Surface(
        modifier = modifier.fillMaxSize(),
        color = DarkBackground
    ) {
        when (state.appMode) {
            AppMode.CAMERA -> CameraView(viewModel = viewModel, state = state)
            AppMode.EDIT -> EditView(viewModel = viewModel, state = state)
        }

        if (state.isFilmDrawerOpen) {
            FilmStockBottomSheet(
                currentStock = state.activeEmulsion,
                currentRemjet = state.remjetBacking,
                onSelectStock = { stock, remjet -> viewModel.setEmulsion(stock, remjet) },
                onDismiss = { viewModel.setFilmDrawerOpen(false) }
            )
        }

        if (state.isPrintDrawerOpen) {
            PrintMediaBottomSheet(
                currentMedia = state.activePrintMedia,
                onSelectMedia = { viewModel.setPrintMedia(it) },
                onDismiss = { viewModel.setPrintDrawerOpen(false) }
            )
        }

        if (state.isQuickSettingsOpen) {
            QuickSettingsBottomSheet(
                viewModel = viewModel,
                state = state,
                onDismiss = { viewModel.setQuickSettingsOpen(false) }
            )
        }
    }
}
