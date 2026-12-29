package photo.firstproof.camera.ui.edit.decks

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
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
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import photo.firstproof.camera.ui.common.AccentNeutral
import photo.firstproof.camera.ui.common.DarkroomFilmStocks
import photo.firstproof.camera.ui.common.SchemaSliderRow
import photo.firstproof.camera.ui.common.TextSecondary
import photo.firstproof.camera.ui.common.getEmulsionDisplayName
import photo.firstproof.camera.ui.common.getEmulsionFormatDisplayName
import photo.firstproof.camera.ui.common.getEnlargerFilterDisplayName
import photo.firstproof.camera.ui.common.getPrintMediaDisplayName
import photo.firstproof.camera.ui.common.getSelectableEmulsionFormats
import photo.firstproof.camera.ui.common.isMonochromeMediaActive
import photo.firstproof.camera.ui.main.AppUiState
import photo.firstproof.camera.ui.main.*
import uniffi.firstproof_engine.AdjustmentId
import uniffi.firstproof_engine.EmulsionArchetype
import uniffi.firstproof_engine.EmulsionGrainMode
import uniffi.firstproof_engine.EnlargerFilterMode
import uniffi.firstproof_engine.PrintMediaMode
import uniffi.firstproof_engine.RemjetBackingMode

@Composable
fun MediaCategoryDeck(viewModel: MainScreenViewModel, state: AppUiState) {
    val edits = state.activeEdits
    val currentMedia = state.activePrintMedia
    val isMonochrome = isMonochromeMediaActive(state.activeEmulsion, currentMedia)
    val grainEnabled = edits.emulsionGrainMode != EmulsionGrainMode.OFF
    val formatChoices = getSelectableEmulsionFormats(state.activeEmulsion)

    Column(modifier = Modifier.verticalScroll(rememberScrollState())) {
        Text("EMULSION ARCHETYPE", color = TextSecondary, fontSize = 11.sp, fontFamily = FontFamily.Monospace)
        Spacer(modifier = Modifier.height(8.dp))

        DeckDropdownSelector(
            selectedLabel = getEmulsionDisplayName(state.activeEmulsion),
            isAccentActive = state.activeEmulsion != EmulsionArchetype.NONE,
            items = DarkroomFilmStocks,
            itemLabel = { getEmulsionDisplayName(it) },
            isItemSelected = { state.activeEmulsion == it },
            onSelect = { archetype ->
                if (archetype != state.activeEmulsion) {
                    viewModel.setEmulsion(archetype, RemjetBackingMode.INTACT)
                }
            }
        )

        if (state.activeEmulsion != EmulsionArchetype.NONE) {
            if (state.activeEmulsion == EmulsionArchetype.ROCHESTER_CINEMA500) {
                Spacer(modifier = Modifier.height(14.dp))
                Text("CARBON REM-JET BACKING", color = TextSecondary, fontSize = 11.sp, fontFamily = FontFamily.Monospace)
                Spacer(modifier = Modifier.height(6.dp))
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    listOf(
                        RemjetBackingMode.INTACT to "Intact (ECN-2)",
                        RemjetBackingMode.STRIPPED to "Stripped (Halation)"
                    ).forEach { (mode, label) ->
                        val selected = state.remjetBacking == mode
                        Box(
                            modifier = Modifier
                                .weight(1f)
                                .clip(RoundedCornerShape(6.dp))
                                .background(if (selected) Color(0xFF2C2C2C) else Color(0xFF242424))
                                .border(
                                    width = 1.dp,
                                    color = if (selected) AccentNeutral else Color(0xFF333333),
                                    shape = RoundedCornerShape(6.dp)
                                )
                                .clickable { viewModel.setRemjetBacking(mode) }
                                .padding(vertical = 9.dp),
                            contentAlignment = Alignment.Center
                        ) {
                            Text(
                                text = label,
                                color = if (selected) AccentNeutral else Color.White,
                                fontSize = 11.sp,
                                fontWeight = if (selected) FontWeight.Bold else FontWeight.Normal,
                                fontFamily = FontFamily.Monospace,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis
                            )
                        }
                    }
                }
            }

            Spacer(modifier = Modifier.height(14.dp))
            Text(
                text = if (state.activeEmulsion == EmulsionArchetype.CAMBRIDGE_DIFFUSION100) {
                    "INSTANT PRINT FORMAT"
                } else {
                    "FILM FORMAT GATE"
                },
                color = TextSecondary,
                fontSize = 11.sp,
                fontFamily = FontFamily.Monospace
            )
            Spacer(modifier = Modifier.height(6.dp))
            DeckDropdownSelector(
                selectedLabel = getEmulsionFormatDisplayName(edits.emulsionFormat, state.activeEmulsion),
                isAccentActive = false,
                items = formatChoices,
                itemLabel = { getEmulsionFormatDisplayName(it, state.activeEmulsion) },
                isItemSelected = { edits.emulsionFormat == it },
                onSelect = { viewModel.setEmulsionFormat(it) }
            )

            Spacer(modifier = Modifier.height(10.dp))
            SchemaSliderRow(
                id = AdjustmentId.EMULSION_EXPOSURE,
                value = state.pushPullEv,
                onScrubNorm = { viewModel.onSliderScrubNorm(AdjustmentId.EMULSION_EXPOSURE, it) },
                onScrubFinished = { viewModel.onSliderScrubFinished() },
                onReset = { viewModel.onSliderReset(AdjustmentId.EMULSION_EXPOSURE) }
            )
        } else {
            Spacer(modifier = Modifier.height(10.dp))
            Text(
                text = "Select an emulsion stock above to enable format gate and push/pull development.",
                color = TextSecondary.copy(alpha = 0.6f),
                fontSize = 10.sp,
                fontFamily = FontFamily.Monospace
            )
        }

        Spacer(modifier = Modifier.height(14.dp))
        DeckToggleRow(
            title = "Optical Emulsion Grain",
            subtitle = "Calibrated silver/dye cloud grain simulation",
            checked = grainEnabled,
            onToggle = { viewModel.setEmulsionGrainEnabled(it) }
        )

        if (grainEnabled) {
            Spacer(modifier = Modifier.height(8.dp))
            SchemaSliderRow(
                id = AdjustmentId.GRAIN_SIZE,
                value = edits.grainSize,
                onScrubNorm = { viewModel.onSliderScrubNorm(AdjustmentId.GRAIN_SIZE, it) },
                onScrubFinished = { viewModel.onSliderScrubFinished() },
                onReset = { viewModel.onSliderReset(AdjustmentId.GRAIN_SIZE) }
            )
            SchemaSliderRow(
                id = AdjustmentId.GRAIN_AMOUNT,
                value = edits.grainAmount,
                onScrubNorm = { viewModel.onSliderScrubNorm(AdjustmentId.GRAIN_AMOUNT, it) },
                onScrubFinished = { viewModel.onSliderScrubFinished() },
                onReset = { viewModel.onSliderReset(AdjustmentId.GRAIN_AMOUNT) }
            )
        }

        Spacer(modifier = Modifier.height(20.dp))
        Text("PRINT MEDIA SUBSTRATE", color = TextSecondary, fontSize = 11.sp, fontFamily = FontFamily.Monospace)
        Spacer(modifier = Modifier.height(8.dp))

        DeckDropdownSelector(
            selectedLabel = getPrintMediaDisplayName(currentMedia),
            isAccentActive = currentMedia != PrintMediaMode.NONE,
            items = PrintMediaMode.entries,
            itemLabel = { getPrintMediaDisplayName(it) },
            isItemSelected = { currentMedia == it },
            onSelect = { viewModel.setPrintMedia(it) }
        )

        if (isMonochrome) {
            Spacer(modifier = Modifier.height(14.dp))
            Text("B&W ENLARGER FILTER", color = TextSecondary, fontSize = 11.sp, fontFamily = FontFamily.Monospace)
            Spacer(modifier = Modifier.height(6.dp))
            DeckDropdownSelector(
                selectedLabel = getEnlargerFilterDisplayName(edits.enlargerFilter),
                isAccentActive = edits.enlargerFilter != EnlargerFilterMode.NEUTRAL_PANCHROMATIC,
                items = EnlargerFilterMode.entries,
                itemLabel = { getEnlargerFilterDisplayName(it) },
                isItemSelected = { edits.enlargerFilter == it },
                onSelect = { viewModel.setEnlargerFilter(it) }
            )
        }

        if (currentMedia != PrintMediaMode.NONE) {
            Spacer(modifier = Modifier.height(10.dp))
            SchemaSliderRow(
                id = AdjustmentId.PRINT_PAPER_GRADE,
                value = edits.printPaperGrade,
                onScrubNorm = { viewModel.onSliderScrubNorm(AdjustmentId.PRINT_PAPER_GRADE, it) },
                onScrubFinished = { viewModel.onSliderScrubFinished() },
                onReset = { viewModel.onSliderReset(AdjustmentId.PRINT_PAPER_GRADE) }
            )
            SchemaSliderRow(
                id = AdjustmentId.PRINT_PROCESS_DEPTH,
                value = edits.printProcessDepth,
                onScrubNorm = { viewModel.onSliderScrubNorm(AdjustmentId.PRINT_PROCESS_DEPTH, it) },
                onScrubFinished = { viewModel.onSliderScrubFinished() },
                onReset = { viewModel.onSliderReset(AdjustmentId.PRINT_PROCESS_DEPTH) }
            )
        }
    }
}

