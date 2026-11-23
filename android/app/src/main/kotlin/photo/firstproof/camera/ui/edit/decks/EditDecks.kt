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
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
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
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import photo.firstproof.camera.ui.common.AccentAmber
import photo.firstproof.camera.ui.common.FilmStockChoices
import photo.firstproof.camera.ui.common.SliderRow
import photo.firstproof.camera.ui.common.SurfaceDark
import photo.firstproof.camera.ui.common.TemperatureSliderRow
import photo.firstproof.camera.ui.common.TextSecondary
import photo.firstproof.camera.ui.common.getPrintMediaDisplayName
import photo.firstproof.camera.ui.main.AppUiState
import photo.firstproof.camera.ui.main.MainScreenViewModel
import uniffi.firstproof_engine.EmulsionArchetype
import uniffi.firstproof_engine.PrintMediaMode

@Composable
fun FilmCategoryDeck(viewModel: MainScreenViewModel, state: AppUiState) {
    var expanded by remember { mutableStateOf(false) }

    val currentChoice = FilmStockChoices.find {
        it.archetype == state.activeEmulsion && it.remjet == state.remjetBacking
    } ?: FilmStockChoices.first()

    Column(modifier = Modifier.verticalScroll(rememberScrollState())) {
        Text("EMULSION ARCHETYPE", color = TextSecondary, fontSize = 11.sp, fontFamily = FontFamily.Monospace)
        Spacer(modifier = Modifier.height(8.dp))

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
                    text = currentChoice.displayName,
                    color = if (currentChoice.archetype != EmulsionArchetype.NONE) AccentAmber else Color.White,
                    fontSize = 12.sp,
                    fontWeight = FontWeight.Bold,
                    fontFamily = FontFamily.Monospace
                )
                Text(
                    text = if (expanded) "▲" else "▼",
                    color = AccentAmber,
                    fontSize = 12.sp,
                    fontFamily = FontFamily.Monospace
                )
            }

            DropdownMenu(
                expanded = expanded,
                onDismissRequest = { expanded = false },
                modifier = Modifier
                    .background(SurfaceDark)
                    .border(1.dp, Color(0xFF383838), RoundedCornerShape(8.dp))
            ) {
                FilmStockChoices.forEach { choice ->
                    val isSelected = state.activeEmulsion == choice.archetype && state.remjetBacking == choice.remjet
                    DropdownMenuItem(
                        text = {
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                horizontalArrangement = Arrangement.SpaceBetween,
                                verticalAlignment = Alignment.CenterVertically
                            ) {
                                Text(
                                    text = choice.displayName,
                                    color = if (isSelected) AccentAmber else Color.White,
                                    fontSize = 12.sp,
                                    fontWeight = if (isSelected) FontWeight.Bold else FontWeight.Normal,
                                    fontFamily = FontFamily.Monospace
                                )
                                if (isSelected) {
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
                            viewModel.setEmulsion(choice.archetype, choice.remjet)
                            expanded = false
                        },
                        modifier = Modifier.background(if (isSelected) Color(0xFF2C2C2C) else Color.Transparent)
                    )
                }
            }
        }

        if (state.activeEmulsion != uniffi.firstproof_engine.EmulsionArchetype.NONE) {
            Spacer(modifier = Modifier.height(16.dp))
            Text(
                text = "PUSH / PULL EXPOSURE: ${if (state.pushPullEv >= 0) "+" else ""}${String.format("%.1f", state.pushPullEv)} EV",
                color = TextSecondary,
                fontSize = 11.sp,
                fontFamily = FontFamily.Monospace
            )
            Slider(
                value = state.pushPullEv,
                onValueChange = { viewModel.setPushPullEv(it) },
                valueRange = -2.0f..2.0f,
                steps = 7,
                colors = SliderDefaults.colors(thumbColor = AccentAmber, activeTrackColor = AccentAmber)
            )
        } else {
            Spacer(modifier = Modifier.height(12.dp))
            Text(
                text = "Select an emulsion stock above to enable push/pull development.",
                color = TextSecondary.copy(alpha = 0.6f),
                fontSize = 10.sp,
                fontFamily = FontFamily.Monospace
            )
        }
    }
}

@Composable
fun PrintCategoryDeck(viewModel: MainScreenViewModel, state: AppUiState) {
    var expanded by remember { mutableStateOf(false) }
    val currentMedia = state.activePrintMedia

    Column(modifier = Modifier.verticalScroll(rememberScrollState())) {
        Text("PRINT MEDIA SUBSTRATE", color = TextSecondary, fontSize = 11.sp, fontFamily = FontFamily.Monospace)
        Spacer(modifier = Modifier.height(8.dp))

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
                    text = getPrintMediaDisplayName(currentMedia),
                    color = if (currentMedia != PrintMediaMode.NONE) AccentAmber else Color.White,
                    fontSize = 12.sp,
                    fontWeight = FontWeight.Bold,
                    fontFamily = FontFamily.Monospace
                )
                Text(
                    text = if (expanded) "▲" else "▼",
                    color = AccentAmber,
                    fontSize = 12.sp,
                    fontFamily = FontFamily.Monospace
                )
            }

            DropdownMenu(
                expanded = expanded,
                onDismissRequest = { expanded = false },
                modifier = Modifier
                    .background(SurfaceDark)
                    .border(1.dp, Color(0xFF383838), RoundedCornerShape(8.dp))
            ) {
                PrintMediaMode.entries.forEach { media ->
                    val isSelected = currentMedia == media
                    DropdownMenuItem(
                        text = {
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                horizontalArrangement = Arrangement.SpaceBetween,
                                verticalAlignment = Alignment.CenterVertically
                            ) {
                                Text(
                                    text = getPrintMediaDisplayName(media),
                                    color = if (isSelected) AccentAmber else Color.White,
                                    fontSize = 12.sp,
                                    fontWeight = if (isSelected) FontWeight.Bold else FontWeight.Normal,
                                    fontFamily = FontFamily.Monospace
                                )
                                if (isSelected) {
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
                            viewModel.setPrintMedia(media)
                            expanded = false
                        },
                        modifier = Modifier.background(if (isSelected) Color(0xFF2C2C2C) else Color.Transparent)
                    )
                }
            }
        }
    }
}

@Composable
fun ToneCategoryDeck(viewModel: MainScreenViewModel, state: AppUiState) {
    Column(modifier = Modifier.verticalScroll(rememberScrollState())) {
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
    Column(modifier = Modifier.verticalScroll(rememberScrollState())) {
        TemperatureSliderRow("TEMPERATURE", state.activeEdits.temperature) { viewModel.updateTemperature(it) }
        SliderRow("TINT", state.activeEdits.tint, -200.0f..200.0f, unit = "", precision = 0) { viewModel.updateTint(it) }
        SliderRow("VIBRANCE", state.activeEdits.vibrance, -100.0f..100.0f, unit = "", precision = 0) { viewModel.updateVibrance(it) }
        SliderRow("SATURATION", state.activeEdits.saturation, -100.0f..100.0f, unit = "", precision = 0) { viewModel.updateSaturation(it) }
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
