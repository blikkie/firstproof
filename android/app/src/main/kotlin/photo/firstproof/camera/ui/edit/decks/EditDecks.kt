package photo.firstproof.camera.ui.edit.decks

import androidx.compose.animation.AnimatedVisibility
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
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import photo.firstproof.camera.ui.common.AccentAmber
import photo.firstproof.camera.ui.common.DarkroomFilmStocks
import photo.firstproof.camera.ui.common.SelectableWhiteBalancePresets
import photo.firstproof.camera.ui.common.SliderRow
import photo.firstproof.camera.ui.common.SurfaceDark
import photo.firstproof.camera.ui.common.TemperatureSliderRow
import photo.firstproof.camera.ui.common.TextSecondary
import photo.firstproof.camera.ui.common.getEmulsionDisplayName
import photo.firstproof.camera.ui.common.getEmulsionFormatDisplayName
import photo.firstproof.camera.ui.common.getEnlargerFilterDisplayName
import photo.firstproof.camera.ui.common.getPrintMediaDisplayName
import photo.firstproof.camera.ui.common.getSelectableEmulsionFormats
import photo.firstproof.camera.ui.common.getWhiteBalancePresetDisplayName
import photo.firstproof.camera.ui.common.isMonochromeMediaActive
import photo.firstproof.camera.ui.main.AppUiState
import photo.firstproof.camera.ui.main.MainScreenViewModel
import uniffi.firstproof_core.detectWhiteBalancePreset
import uniffi.firstproof_engine.EmulsionArchetype
import uniffi.firstproof_engine.EmulsionGrainMode
import uniffi.firstproof_engine.EnlargerFilterMode
import uniffi.firstproof_engine.PrintMediaMode
import uniffi.firstproof_engine.RemjetBackingMode
import uniffi.firstproof_engine.WhiteBalancePreset

@Composable
private fun <T> DeckDropdownSelector(
    selectedLabel: String,
    isAccentActive: Boolean,
    items: List<T>,
    itemLabel: (T) -> String,
    isItemSelected: (T) -> Boolean,
    onSelect: (T) -> Unit
) {
    var expanded by remember { mutableStateOf(false) }

    Box(modifier = Modifier.fillMaxWidth()) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(8.dp))
                .background(SurfaceDark)
                .border(1.dp, Color(0xFF333333), RoundedCornerShape(8.dp))
                .clickable { expanded = true }
                .padding(horizontal = 14.dp, vertical = 12.dp),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically
        ) {
            Text(
                text = selectedLabel,
                color = if (isAccentActive) AccentAmber else Color.White,
                fontSize = 12.sp,
                fontWeight = FontWeight.Bold,
                fontFamily = FontFamily.Monospace,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f)
            )
            Text(
                text = if (expanded) "▲" else "▼",
                color = AccentAmber,
                fontSize = 12.sp,
                fontFamily = FontFamily.Monospace,
                modifier = Modifier.padding(start = 8.dp)
            )
        }

        DropdownMenu(
            expanded = expanded,
            onDismissRequest = { expanded = false },
            modifier = Modifier
                .background(SurfaceDark)
                .border(1.dp, Color(0xFF383838), RoundedCornerShape(8.dp))
        ) {
            items.forEach { item ->
                val selected = isItemSelected(item)
                DropdownMenuItem(
                    text = {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically
                        ) {
                            Text(
                                text = itemLabel(item),
                                color = if (selected) AccentAmber else Color.White,
                                fontSize = 12.sp,
                                fontWeight = if (selected) FontWeight.Bold else FontWeight.Normal,
                                fontFamily = FontFamily.Monospace
                            )
                            if (selected) {
                                Text(
                                    text = "✓",
                                    color = AccentAmber,
                                    fontSize = 12.sp,
                                    fontWeight = FontWeight.Bold,
                                    modifier = Modifier.padding(start = 12.dp)
                                )
                            }
                        }
                    },
                    onClick = {
                        onSelect(item)
                        expanded = false
                    },
                    modifier = Modifier.background(if (selected) Color(0xFF2C2C2C) else Color.Transparent)
                )
            }
        }
    }
}

@Composable
private fun DeckToggleRow(
    title: String,
    subtitle: String,
    checked: Boolean,
    onToggle: (Boolean) -> Unit
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(8.dp))
            .background(SurfaceDark)
            .clickable { onToggle(!checked) }
            .padding(horizontal = 14.dp, vertical = 12.dp),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically
    ) {
        Column(modifier = Modifier.weight(1f)) {
            Text(
                text = title,
                color = Color.White,
                fontSize = 12.sp,
                fontWeight = FontWeight.Bold,
                fontFamily = FontFamily.Monospace
            )
            Spacer(modifier = Modifier.height(3.dp))
            Text(
                text = subtitle,
                color = TextSecondary,
                fontSize = 10.sp
            )
        }
        Text(
            text = if (checked) "ON" else "OFF",
            color = if (checked) AccentAmber else Color.Gray,
            fontSize = 11.sp,
            fontWeight = FontWeight.Bold,
            fontFamily = FontFamily.Monospace,
            modifier = Modifier
                .padding(start = 12.dp)
                .clip(RoundedCornerShape(4.dp))
                .background(if (checked) Color(0xFF333333) else Color(0xFF222222))
                .padding(horizontal = 10.dp, vertical = 6.dp)
        )
    }
}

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
                                    color = if (selected) AccentAmber else Color(0xFF333333),
                                    shape = RoundedCornerShape(6.dp)
                                )
                                .clickable { viewModel.setRemjetBacking(mode) }
                                .padding(vertical = 9.dp),
                            contentAlignment = Alignment.Center
                        ) {
                            Text(
                                text = label,
                                color = if (selected) AccentAmber else Color.White,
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
            SliderRow(
                label = "PUSH / PULL EV",
                value = state.pushPullEv,
                range = -2.0f..2.0f,
                unit = " EV",
                precision = 1
            ) { viewModel.setPushPullEv(it) }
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
            SliderRow(
                label = "GRAIN SIZE",
                value = edits.grainSize,
                range = 0.2f..3.0f,
                unit = "x",
                precision = 2,
                showPlusSign = false
            ) { viewModel.updateGrainSize(it) }
            SliderRow(
                label = "GRAIN AMOUNT",
                value = edits.grainAmount,
                range = 0.0f..2.0f,
                unit = "x",
                precision = 2,
                showPlusSign = false
            ) { viewModel.updateGrainAmount(it) }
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
            SliderRow(
                label = "PAPER GRADE",
                value = edits.printPaperGrade,
                range = -2.0f..2.0f,
                unit = "",
                precision = 1
            ) { viewModel.updatePrintPaperGrade(it) }
            SliderRow(
                label = "PROCESS DEPTH",
                value = edits.printProcessDepth,
                range = 0.0f..100.0f,
                unit = "%",
                precision = 0,
                showPlusSign = false
            ) { viewModel.updatePrintProcessDepth(it) }
        }
    }
}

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
                color = if (state.isComputingAutoTone) TextSecondary else AccentAmber,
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
        SliderRow("EXPOSURE", state.activeEdits.exposure, -3.0f..3.0f, unit = " EV", precision = 2) { viewModel.updateExposure(it) }
        SliderRow("CONTRAST", state.activeEdits.contrast, -100.0f..100.0f, unit = "", precision = 0) { viewModel.updateContrast(it) }
        SliderRow("HIGHLIGHTS", state.activeEdits.highlights, -100.0f..100.0f, unit = "", precision = 0) { viewModel.updateHighlights(it) }
        SliderRow("SHADOWS", state.activeEdits.shadows, -100.0f..100.0f, unit = "", precision = 0) { viewModel.updateShadows(it) }
        SliderRow("WHITES", state.activeEdits.whites, -100.0f..100.0f, unit = "", precision = 0) { viewModel.updateWhites(it) }
        SliderRow("BLACKS", state.activeEdits.blacks, -100.0f..100.0f, unit = "", precision = 0) { viewModel.updateBlacks(it) }
    }
}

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
                color = if (state.isComputingAutoWb) TextSecondary else AccentAmber,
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
        TemperatureSliderRow("TEMPERATURE", edits.temperature) { viewModel.updateTemperature(it) }
        SliderRow("TINT", edits.tint, -200.0f..200.0f, unit = "", precision = 0) { viewModel.updateTint(it) }

        Spacer(modifier = Modifier.height(14.dp))
        Text("COLOR CALIBRATION", color = TextSecondary, fontSize = 11.sp, fontFamily = FontFamily.Monospace)
        Spacer(modifier = Modifier.height(4.dp))
        SliderRow("VIBRANCE", edits.vibrance, -100.0f..100.0f, unit = "", precision = 0) { viewModel.updateVibrance(it) }
        SliderRow("SATURATION", edits.saturation, -100.0f..100.0f, unit = "", precision = 0) { viewModel.updateSaturation(it) }
        SliderRow("DEEP BLUE", edits.deepBlue, -100.0f..100.0f, unit = "", precision = 0) { viewModel.updateDeepBlue(it) }
        SliderRow("FOLIAGE GREEN", edits.foliage, -100.0f..100.0f, unit = "", precision = 0) { viewModel.updateFoliage(it) }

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
                    color = if (hasSplitToning) AccentAmber else TextSecondary,
                    fontSize = 10.sp,
                    fontFamily = FontFamily.Monospace,
                    modifier = Modifier.padding(start = 8.dp)
                )
            }
            Row(verticalAlignment = Alignment.CenterVertically) {
                if (hasSplitToning) {
                    Text(
                        text = "RESET",
                        color = AccentAmber,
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
                    color = AccentAmber,
                    fontSize = 11.sp,
                    fontFamily = FontFamily.Monospace
                )
            }
        }

        AnimatedVisibility(visible = splitToningExpanded) {
            Column(modifier = Modifier.padding(top = 8.dp)) {
                SliderRow(
                    label = "SHADOW HUE",
                    value = edits.splitToningShadowHue,
                    range = 0.0f..360.0f,
                    unit = "°",
                    precision = 0,
                    showPlusSign = false
                ) { viewModel.updateSplitToningShadowHue(it) }
                SliderRow(
                    label = "SHADOW SATURATION",
                    value = edits.splitToningShadowSat,
                    range = 0.0f..100.0f,
                    unit = "",
                    precision = 0,
                    showPlusSign = false
                ) { viewModel.updateSplitToningShadowSat(it) }
                SliderRow(
                    label = "HIGHLIGHT HUE",
                    value = edits.splitToningHighlightHue,
                    range = 0.0f..360.0f,
                    unit = "°",
                    precision = 0,
                    showPlusSign = false
                ) { viewModel.updateSplitToningHighlightHue(it) }
                SliderRow(
                    label = "HIGHLIGHT SATURATION",
                    value = edits.splitToningHighlightSat,
                    range = 0.0f..100.0f,
                    unit = "",
                    precision = 0,
                    showPlusSign = false
                ) { viewModel.updateSplitToningHighlightSat(it) }
                SliderRow(
                    label = "BALANCE",
                    value = edits.splitToningBalance,
                    range = -100.0f..100.0f,
                    unit = "",
                    precision = 0
                ) { viewModel.updateSplitToningBalance(it) }
            }
        }
    }
}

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

@Composable
fun OpticsCategoryDeck(viewModel: MainScreenViewModel, state: AppUiState) {
    Column(modifier = Modifier.verticalScroll(rememberScrollState())) {
        Text("LENS CORRECTIONS", color = TextSecondary, fontSize = 11.sp, fontFamily = FontFamily.Monospace)
        Spacer(modifier = Modifier.height(12.dp))

        // 1. Geometric Distortion (Off by default)
        val distortionOn = state.activeEdits.lensCorrectionEnabled
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(8.dp))
                .background(SurfaceDark)
                .clickable { viewModel.toggleDistortionCorrection() }
                .padding(horizontal = 14.dp, vertical = 14.dp),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically
        ) {
            Column(modifier = Modifier.weight(1f)) {
                Text(
                    text = "Geometric Distortion",
                    color = Color.White,
                    fontSize = 13.sp,
                    fontWeight = FontWeight.Bold,
                    fontFamily = FontFamily.Monospace
                )
                Spacer(modifier = Modifier.height(4.dp))
                Text(
                    text = if (distortionOn) "Active: Brown-Conrady rectilinear calibration."
                           else "Bypass: Unaltered optical projection.",
                    color = TextSecondary,
                    fontSize = 11.sp
                )
            }
            Text(
                text = if (distortionOn) "ON" else "OFF",
                color = if (distortionOn) AccentAmber else Color.Gray,
                fontSize = 12.sp,
                fontWeight = FontWeight.Bold,
                fontFamily = FontFamily.Monospace,
                modifier = Modifier
                    .padding(start = 12.dp)
                    .clip(RoundedCornerShape(4.dp))
                    .background(if (distortionOn) Color(0xFF333333) else Color(0xFF222222))
                    .padding(horizontal = 10.dp, vertical = 6.dp)
            )
        }

        Spacer(modifier = Modifier.height(10.dp))

        // 2. Color Fringe / Lateral Chromatic Aberration (On by default)
        val tcaOn = state.activeEdits.tcaCorrectionEnabled
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(8.dp))
                .background(SurfaceDark)
                .clickable { viewModel.toggleChromaticAberration() }
                .padding(horizontal = 14.dp, vertical = 14.dp),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically
        ) {
            Column(modifier = Modifier.weight(1f)) {
                Text(
                    text = "Color Fringe Correction",
                    color = Color.White,
                    fontSize = 13.sp,
                    fontWeight = FontWeight.Bold,
                    fontFamily = FontFamily.Monospace
                )
                Spacer(modifier = Modifier.height(4.dp))
                Text(
                    text = if (tcaOn) "Active: Lateral chromatic aberration suppression."
                           else "Bypass: Natural optical dispersion.",
                    color = TextSecondary,
                    fontSize = 11.sp
                )
            }
            Text(
                text = if (tcaOn) "ON" else "OFF",
                color = if (tcaOn) AccentAmber else Color.Gray,
                fontSize = 12.sp,
                fontWeight = FontWeight.Bold,
                fontFamily = FontFamily.Monospace,
                modifier = Modifier
                    .padding(start = 12.dp)
                    .clip(RoundedCornerShape(4.dp))
                    .background(if (tcaOn) Color(0xFF333333) else Color(0xFF222222))
                    .padding(horizontal = 10.dp, vertical = 6.dp)
            )
        }

        Spacer(modifier = Modifier.height(10.dp))

        // 3. Optical Vignetting (Off by default)
        val vignettingOn = state.activeEdits.vignettingCorrectionEnabled
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(8.dp))
                .background(SurfaceDark)
                .clickable { viewModel.toggleVignettingCorrection() }
                .padding(horizontal = 14.dp, vertical = 14.dp),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically
        ) {
            Column(modifier = Modifier.weight(1f)) {
                Text(
                    text = "Optical Vignetting",
                    color = Color.White,
                    fontSize = 13.sp,
                    fontWeight = FontWeight.Bold,
                    fontFamily = FontFamily.Monospace
                )
                Spacer(modifier = Modifier.height(4.dp))
                Text(
                    text = if (vignettingOn) "Active: Peripheral light falloff compensation."
                           else "Bypass: Natural optical barrel falloff.",
                    color = TextSecondary,
                    fontSize = 11.sp
                )
            }
            Text(
                text = if (vignettingOn) "ON" else "OFF",
                color = if (vignettingOn) AccentAmber else Color.Gray,
                fontSize = 12.sp,
                fontWeight = FontWeight.Bold,
                fontFamily = FontFamily.Monospace,
                modifier = Modifier
                    .padding(start = 12.dp)
                    .clip(RoundedCornerShape(4.dp))
                    .background(if (vignettingOn) Color(0xFF333333) else Color(0xFF222222))
                    .padding(horizontal = 10.dp, vertical = 6.dp)
            )
        }
    }
}

@Composable
fun CropCategoryDeck(viewModel: MainScreenViewModel, state: AppUiState) {
    Column {
        Text("ASPECT RATIO PRESETS", color = TextSecondary, fontSize = 11.sp, fontFamily = FontFamily.Monospace)
        Spacer(modifier = Modifier.height(8.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            listOf("3:2 (Original)", "1:1 Square", "4:5 Portrait", "16:9 Cinema").forEach { ratio ->
                Text(
                    text = ratio,
                    color = AccentAmber,
                    fontSize = 11.sp,
                    fontFamily = FontFamily.Monospace,
                    modifier = Modifier
                        .clip(RoundedCornerShape(6.dp))
                        .background(SurfaceDark)
                        .padding(horizontal = 10.dp, vertical = 6.dp)
                )
            }
        }
    }
}
