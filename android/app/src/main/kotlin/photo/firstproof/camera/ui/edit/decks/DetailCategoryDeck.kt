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
import photo.firstproof.camera.ui.common.SchemaSliderRow
import photo.firstproof.camera.ui.common.TextSecondary
import photo.firstproof.camera.ui.main.AppUiState
import photo.firstproof.camera.ui.main.*
import uniffi.firstproof_engine.AdjustmentId

@Composable
fun DetailCategoryDeck(viewModel: MainScreenViewModel, state: AppUiState) {
    val edits = state.activeEdits
    Column(modifier = Modifier.verticalScroll(rememberScrollState())) {
        Text("SHARPENING", color = TextSecondary, fontSize = 11.sp, fontFamily = FontFamily.Monospace)
        Spacer(modifier = Modifier.height(6.dp))
        SchemaSliderRow(
            id = AdjustmentId.SHARPENING_AMOUNT,
            value = edits.sharpeningAmount,
            onScrubNorm = { viewModel.onSliderScrubNorm(AdjustmentId.SHARPENING_AMOUNT, it) },
            onScrubFinished = { viewModel.onSliderScrubFinished() },
            onReset = { viewModel.onSliderReset(AdjustmentId.SHARPENING_AMOUNT) }
        )
        SchemaSliderRow(
            id = AdjustmentId.SHARPENING_RADIUS,
            value = edits.sharpeningRadius,
            onScrubNorm = { viewModel.onSliderScrubNorm(AdjustmentId.SHARPENING_RADIUS, it) },
            onScrubFinished = { viewModel.onSliderScrubFinished() },
            onReset = { viewModel.onSliderReset(AdjustmentId.SHARPENING_RADIUS) }
        )
        SchemaSliderRow(
            id = AdjustmentId.SHARPENING_MASKING,
            value = edits.sharpeningMasking,
            onScrubNorm = { viewModel.onSliderScrubNorm(AdjustmentId.SHARPENING_MASKING, it) },
            onScrubFinished = { viewModel.onSliderScrubFinished() },
            onReset = { viewModel.onSliderReset(AdjustmentId.SHARPENING_MASKING) }
        )

        Spacer(modifier = Modifier.height(14.dp))
        Text("NOISE REDUCTION", color = TextSecondary, fontSize = 11.sp, fontFamily = FontFamily.Monospace)
        Spacer(modifier = Modifier.height(6.dp))
        SchemaSliderRow(
            id = AdjustmentId.NOISE_REDUCTION,
            value = edits.noiseReduction,
            onScrubNorm = { viewModel.onSliderScrubNorm(AdjustmentId.NOISE_REDUCTION, it) },
            onScrubFinished = { viewModel.onSliderScrubFinished() },
            onReset = { viewModel.onSliderReset(AdjustmentId.NOISE_REDUCTION) }
        )
    }
}

