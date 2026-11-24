package photo.firstproof.camera.ui.main

import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.Surface
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import photo.firstproof.camera.ui.camera.CameraView
import photo.firstproof.camera.ui.common.DarkBackground
import photo.firstproof.camera.ui.common.FilmStockChoice
import photo.firstproof.camera.ui.common.FilmStockChoices
import photo.firstproof.camera.ui.common.getEmulsionDisplayName
import photo.firstproof.camera.ui.common.getPrintMediaDisplayName
import photo.firstproof.camera.ui.edit.EditView
import photo.firstproof.camera.ui.edit.sheets.ExportShareBottomSheet
import photo.firstproof.camera.ui.edit.sheets.FilmStockBottomSheet
import photo.firstproof.camera.ui.edit.sheets.PrintMediaBottomSheet
import photo.firstproof.camera.ui.edit.sheets.QuickSettingsBottomSheet

@Composable
fun MainScreen(
    viewModel: MainScreenViewModel,
    modifier: Modifier = Modifier
) {
    val state by viewModel.uiState.collectAsStateWithLifecycle()
    val context = LocalContext.current

    Surface(
        modifier = modifier.fillMaxSize(),
        color = DarkBackground
    ) {
        when (state.appMode) {
            AppMode.CAMERA -> CameraView(viewModel = viewModel, state = state)
            AppMode.EDIT -> EditView(viewModel = viewModel, state = state)
        }

        if (state.isFilmDrawerOpen) {
            val isCamera = state.appMode == AppMode.CAMERA
            FilmStockBottomSheet(
                currentStock = if (isCamera) state.cameraPresets.emulsionArchetype else state.activeEmulsion,
                currentRemjet = if (isCamera) state.cameraPresets.remjetBacking else state.remjetBacking,
                onSelectStock = { stock, remjet ->
                    if (isCamera) {
                        viewModel.setCameraEmulsion(stock, remjet)
                    } else {
                        viewModel.setEmulsion(stock, remjet)
                    }
                },
                onDismiss = { viewModel.setFilmDrawerOpen(false) }
            )
        }

        if (state.isPrintDrawerOpen) {
            val isCamera = state.appMode == AppMode.CAMERA
            PrintMediaBottomSheet(
                currentMedia = if (isCamera) state.cameraPresets.printMedia else state.activePrintMedia,
                onSelectMedia = {
                    if (isCamera) {
                        viewModel.setCameraPrintMedia(it)
                    } else {
                        viewModel.setPrintMedia(it)
                    }
                },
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

        val selectedItem = state.selectedCullingItem
        if (state.isExportSheetOpen && selectedItem != null) {
            ExportShareBottomSheet(
                item = selectedItem,
                options = state.exportOptions,
                isExporting = state.isSharingProof,
                errorMessage = state.exportErrorMessage,
                onOptionsChange = { viewModel.updateExportOptions(it) },
                onExportAndShare = { viewModel.shareCurrentProof(context, state.exportOptions) },
                onDismiss = { viewModel.setExportSheetOpen(false) }
            )
        }
    }
}
