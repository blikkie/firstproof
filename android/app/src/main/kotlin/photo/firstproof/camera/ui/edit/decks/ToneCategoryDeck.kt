package photo.firstproof.camera.ui.edit.decks

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import photo.firstproof.camera.ui.common.AccentNeutral
import photo.firstproof.camera.ui.common.SchemaSliderRow
import photo.firstproof.camera.ui.common.SurfaceDark
import photo.firstproof.camera.ui.common.TextSecondary
import photo.firstproof.camera.ui.main.AppUiState
import photo.firstproof.camera.ui.main.*
import uniffi.firstproof_engine.AdjustmentId

@Composable
fun ToneCategoryDeck(viewModel: MainScreenViewModel, state: AppUiState) {
    Column(modifier = Modifier.verticalScroll(rememberScrollState())) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically
        ) {
            Text(
                text = "TONE & EXPOSURE",
                color = TextSecondary,
                fontSize = 11.sp,
                fontFamily = FontFamily.Monospace
            )
            Text(
                text = if (state.isComputingAutoTone) "AUTO..." else "AUTO",
                color = if (state.isComputingAutoTone) TextSecondary else AccentNeutral,
                fontSize = 11.sp,
                fontWeight = FontWeight.Bold,
                fontFamily = FontFamily.Monospace,
                modifier = Modifier
                    .clip(RoundedCornerShape(4.dp))
                    .background(SurfaceDark)
                    .border(1.dp, Color(0xFF333333), RoundedCornerShape(4.dp))
                    .clickable(enabled = state.selectedCullingItem != null && !state.isComputingAutoTone) {
                        viewModel.applyAutoTone()
                    }
                    .padding(horizontal = 10.dp, vertical = 4.dp)
            )
        }
        Spacer(modifier = Modifier.height(8.dp))
        SchemaSliderRow(
            id = AdjustmentId.EXPOSURE,
            value = state.activeEdits.exposure,
            onScrubNorm = { viewModel.onSliderScrubNorm(AdjustmentId.EXPOSURE, it) },
            onScrubFinished = { viewModel.onSliderScrubFinished() },
            onReset = { viewModel.onSliderReset(AdjustmentId.EXPOSURE) }
        )
        SchemaSliderRow(
            id = AdjustmentId.CONTRAST,
            value = state.activeEdits.contrast,
            onScrubNorm = { viewModel.onSliderScrubNorm(AdjustmentId.CONTRAST, it) },
            onScrubFinished = { viewModel.onSliderScrubFinished() },
            onReset = { viewModel.onSliderReset(AdjustmentId.CONTRAST) }
        )
        SchemaSliderRow(
            id = AdjustmentId.HIGHLIGHTS,
            value = state.activeEdits.highlights,
            onScrubNorm = { viewModel.onSliderScrubNorm(AdjustmentId.HIGHLIGHTS, it) },
            onScrubFinished = { viewModel.onSliderScrubFinished() },
            onReset = { viewModel.onSliderReset(AdjustmentId.HIGHLIGHTS) }
        )
        SchemaSliderRow(
            id = AdjustmentId.SHADOWS,
            value = state.activeEdits.shadows,
            onScrubNorm = { viewModel.onSliderScrubNorm(AdjustmentId.SHADOWS, it) },
            onScrubFinished = { viewModel.onSliderScrubFinished() },
            onReset = { viewModel.onSliderReset(AdjustmentId.SHADOWS) }
        )
        SchemaSliderRow(
            id = AdjustmentId.WHITES,
            value = state.activeEdits.whites,
            onScrubNorm = { viewModel.onSliderScrubNorm(AdjustmentId.WHITES, it) },
            onScrubFinished = { viewModel.onSliderScrubFinished() },
            onReset = { viewModel.onSliderReset(AdjustmentId.WHITES) }
        )
        SchemaSliderRow(
            id = AdjustmentId.BLACKS,
            value = state.activeEdits.blacks,
            onScrubNorm = { viewModel.onSliderScrubNorm(AdjustmentId.BLACKS, it) },
            onScrubFinished = { viewModel.onSliderScrubFinished() },
            onReset = { viewModel.onSliderReset(AdjustmentId.BLACKS) }
        )
    }
}

