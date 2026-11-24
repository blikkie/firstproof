package photo.firstproof.camera.ui.edit.decks

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import photo.firstproof.camera.ui.common.SliderRow
import photo.firstproof.camera.ui.common.TextSecondary
import photo.firstproof.camera.ui.main.AppUiState
import photo.firstproof.camera.ui.main.MainScreenViewModel

@Composable
fun DetailCategoryDeck(viewModel: MainScreenViewModel, state: AppUiState) {
    val edits = state.activeEdits
    Column(modifier = Modifier.verticalScroll(rememberScrollState())) {
        Text("SHARPENING", color = TextSecondary, fontSize = 11.sp, fontFamily = FontFamily.Monospace)
        Spacer(modifier = Modifier.height(6.dp))
        SliderRow(
            label = "AMOUNT",
            value = edits.sharpeningAmount,
            range = 0.0f..100.0f,
            unit = "",
            precision = 0,
            showPlusSign = false
        ) { viewModel.updateSharpeningAmount(it) }
        SliderRow(
            label = "RADIUS",
            value = edits.sharpeningRadius,
            range = 0.5f..3.0f,
            unit = " px",
            precision = 1,
            showPlusSign = false
        ) { viewModel.updateSharpeningRadius(it) }
        SliderRow(
            label = "MASKING",
            value = edits.sharpeningMasking,
            range = 0.0f..100.0f,
            unit = "",
            precision = 0,
            showPlusSign = false
        ) { viewModel.updateSharpeningMasking(it) }

        Spacer(modifier = Modifier.height(14.dp))
        Text("NOISE REDUCTION", color = TextSecondary, fontSize = 11.sp, fontFamily = FontFamily.Monospace)
        Spacer(modifier = Modifier.height(6.dp))
        SliderRow(
            label = "LUMINANCE NOISE",
            value = edits.noiseReduction,
            range = 0.0f..100.0f,
            unit = "",
            precision = 0,
            showPlusSign = false
        ) { viewModel.updateNoiseReduction(it) }
    }
}

