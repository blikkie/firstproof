package photo.firstproof.camera.ui.edit.decks

import androidx.compose.animation.AnimatedVisibility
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
import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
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
import photo.firstproof.camera.ui.common.SelectableWhiteBalancePresets
import photo.firstproof.camera.ui.common.SurfaceDark
import photo.firstproof.camera.ui.common.TextSecondary
import photo.firstproof.camera.ui.common.getWhiteBalancePresetDisplayName
import photo.firstproof.camera.ui.main.AppUiState
import photo.firstproof.camera.ui.main.*
import uniffi.firstproof_core.detectWhiteBalancePreset
import uniffi.firstproof_engine.AdjustmentId
import uniffi.firstproof_engine.WhiteBalancePreset

@Composable
fun ColorCategoryDeck(viewModel: MainScreenViewModel, state: AppUiState) {
    val edits = state.activeEdits
    var splitToningExpanded by remember { mutableStateOf(false) }
    val hasSplitToning = edits.splitToningShadowSat > 0.0f || edits.splitToningHighlightSat > 0.0f

    val detectedPreset = remember(
        edits.temperature,
        edits.tint,
        state.darkroomAsShotTemperature,
        state.darkroomAsShotTint
    ) {
        detectWhiteBalancePreset(
            temperature = edits.temperature.toDouble(),
            tint = edits.tint.toDouble(),
            asShotTemp = state.darkroomAsShotTemperature.toDouble(),
            asShotTint = state.darkroomAsShotTint.toDouble()
        )
    }

    Column(modifier = Modifier.verticalScroll(rememberScrollState())) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically
        ) {
            Text(
                text = "WHITE BALANCE",
                color = TextSecondary,
                fontSize = 11.sp,
                fontFamily = FontFamily.Monospace
            )
            Text(
                text = if (state.isComputingAutoWb) "AUTO WB..." else "AUTO WB",
                color = if (state.isComputingAutoWb) TextSecondary else AccentNeutral,
                fontSize = 11.sp,
                fontWeight = FontWeight.Bold,
                fontFamily = FontFamily.Monospace,
                modifier = Modifier
                    .clip(RoundedCornerShape(4.dp))
                    .background(SurfaceDark)
                    .border(1.dp, Color(0xFF333333), RoundedCornerShape(4.dp))
                    .clickable(enabled = state.selectedCullingItem != null && !state.isComputingAutoWb) {
                        viewModel.applyAutoWhiteBalance()
                    }
                    .padding(horizontal = 10.dp, vertical = 4.dp)
            )
        }
        Spacer(modifier = Modifier.height(8.dp))

        DeckDropdownSelector(
            selectedLabel = getWhiteBalancePresetDisplayName(detectedPreset),
            isAccentActive = detectedPreset != WhiteBalancePreset.AS_SHOT,
            items = SelectableWhiteBalancePresets,
            itemLabel = { getWhiteBalancePresetDisplayName(it) },
            isItemSelected = { it == detectedPreset },
            onSelect = { preset -> viewModel.applyWhiteBalancePreset(preset) }
        )

        Spacer(modifier = Modifier.height(8.dp))
        SchemaSliderRow(
            id = AdjustmentId.TEMPERATURE,
            value = edits.temperature,
            onScrubNorm = { viewModel.onSliderScrubNorm(AdjustmentId.TEMPERATURE, it) },
            onScrubFinished = { viewModel.onSliderScrubFinished() },
            onReset = { viewModel.onSliderReset(AdjustmentId.TEMPERATURE) }
        )
        SchemaSliderRow(
            id = AdjustmentId.TINT,
            value = edits.tint,
            onScrubNorm = { viewModel.onSliderScrubNorm(AdjustmentId.TINT, it) },
            onScrubFinished = { viewModel.onSliderScrubFinished() },
            onReset = { viewModel.onSliderReset(AdjustmentId.TINT) }
        )

        Spacer(modifier = Modifier.height(14.dp))
        Text("COLOR CALIBRATION", color = TextSecondary, fontSize = 11.sp, fontFamily = FontFamily.Monospace)
        Spacer(modifier = Modifier.height(4.dp))
        SchemaSliderRow(
            id = AdjustmentId.VIBRANCE,
            value = edits.vibrance,
            onScrubNorm = { viewModel.onSliderScrubNorm(AdjustmentId.VIBRANCE, it) },
            onScrubFinished = { viewModel.onSliderScrubFinished() },
            onReset = { viewModel.onSliderReset(AdjustmentId.VIBRANCE) }
        )
        SchemaSliderRow(
            id = AdjustmentId.SATURATION,
            value = edits.saturation,
            onScrubNorm = { viewModel.onSliderScrubNorm(AdjustmentId.SATURATION, it) },
            onScrubFinished = { viewModel.onSliderScrubFinished() },
            onReset = { viewModel.onSliderReset(AdjustmentId.SATURATION) }
        )
        SchemaSliderRow(
            id = AdjustmentId.DEEP_BLUE,
            value = edits.deepBlue,
            onScrubNorm = { viewModel.onSliderScrubNorm(AdjustmentId.DEEP_BLUE, it) },
            onScrubFinished = { viewModel.onSliderScrubFinished() },
            onReset = { viewModel.onSliderReset(AdjustmentId.DEEP_BLUE) }
        )
        SchemaSliderRow(
            id = AdjustmentId.FOLIAGE,
            value = edits.foliage,
            onScrubNorm = { viewModel.onSliderScrubNorm(AdjustmentId.FOLIAGE, it) },
            onScrubFinished = { viewModel.onSliderScrubFinished() },
            onReset = { viewModel.onSliderReset(AdjustmentId.FOLIAGE) }
        )

        Spacer(modifier = Modifier.height(14.dp))
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(8.dp))
                .background(SurfaceDark)
                .border(1.dp, Color(0xFF333333), RoundedCornerShape(8.dp))
                .clickable { splitToningExpanded = !splitToningExpanded }
                .padding(horizontal = 12.dp, vertical = 10.dp),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(
                    text = "SPLIT TONING",
                    color = Color.White,
                    fontSize = 11.sp,
                    fontWeight = FontWeight.Bold,
                    fontFamily = FontFamily.Monospace
                )
                Text(
                    text = if (hasSplitToning) "ACTIVE" else "OFF",
                    color = if (hasSplitToning) AccentNeutral else TextSecondary,
                    fontSize = 10.sp,
                    fontFamily = FontFamily.Monospace,
                    modifier = Modifier.padding(start = 8.dp)
                )
            }
            Row(verticalAlignment = Alignment.CenterVertically) {
                if (hasSplitToning) {
                    Text(
                        text = "RESET",
                        color = AccentNeutral,
                        fontSize = 10.sp,
                        fontWeight = FontWeight.Bold,
                        fontFamily = FontFamily.Monospace,
                        modifier = Modifier
                            .padding(end = 10.dp)
                            .clickable { viewModel.resetSplitToning() }
                    )
                }
                Text(
                    text = if (splitToningExpanded) "▲" else "▼",
                    color = AccentNeutral,
                    fontSize = 11.sp,
                    fontFamily = FontFamily.Monospace
                )
            }
        }

        AnimatedVisibility(visible = splitToningExpanded) {
            Column(modifier = Modifier.padding(top = 8.dp)) {
                SchemaSliderRow(
                    id = AdjustmentId.SPLIT_TONING_SHADOW_HUE,
                    value = edits.splitToningShadowHue,
                    onScrubNorm = { viewModel.onSliderScrubNorm(AdjustmentId.SPLIT_TONING_SHADOW_HUE, it) },
                    onScrubFinished = { viewModel.onSliderScrubFinished() },
                    onReset = { viewModel.onSliderReset(AdjustmentId.SPLIT_TONING_SHADOW_HUE) }
                )
                SchemaSliderRow(
                    id = AdjustmentId.SPLIT_TONING_SHADOW_SAT,
                    value = edits.splitToningShadowSat,
                    onScrubNorm = { viewModel.onSliderScrubNorm(AdjustmentId.SPLIT_TONING_SHADOW_SAT, it) },
                    onScrubFinished = { viewModel.onSliderScrubFinished() },
                    onReset = { viewModel.onSliderReset(AdjustmentId.SPLIT_TONING_SHADOW_SAT) }
                )
                SchemaSliderRow(
                    id = AdjustmentId.SPLIT_TONING_HIGHLIGHT_HUE,
                    value = edits.splitToningHighlightHue,
                    onScrubNorm = { viewModel.onSliderScrubNorm(AdjustmentId.SPLIT_TONING_HIGHLIGHT_HUE, it) },
                    onScrubFinished = { viewModel.onSliderScrubFinished() },
                    onReset = { viewModel.onSliderReset(AdjustmentId.SPLIT_TONING_HIGHLIGHT_HUE) }
                )
                SchemaSliderRow(
                    id = AdjustmentId.SPLIT_TONING_HIGHLIGHT_SAT,
                    value = edits.splitToningHighlightSat,
                    onScrubNorm = { viewModel.onSliderScrubNorm(AdjustmentId.SPLIT_TONING_HIGHLIGHT_SAT, it) },
                    onScrubFinished = { viewModel.onSliderScrubFinished() },
                    onReset = { viewModel.onSliderReset(AdjustmentId.SPLIT_TONING_HIGHLIGHT_SAT) }
                )
                SchemaSliderRow(
                    id = AdjustmentId.SPLIT_TONING_BALANCE,
                    value = edits.splitToningBalance,
                    onScrubNorm = { viewModel.onSliderScrubNorm(AdjustmentId.SPLIT_TONING_BALANCE, it) },
                    onScrubFinished = { viewModel.onSliderScrubFinished() },
                    onReset = { viewModel.onSliderReset(AdjustmentId.SPLIT_TONING_BALANCE) }
                )
            }
        }
    }
}

