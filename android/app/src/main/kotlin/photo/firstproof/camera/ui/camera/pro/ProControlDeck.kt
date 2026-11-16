package photo.firstproof.camera.ui.camera.pro

import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import photo.firstproof.camera.core.capture.CameraService
import photo.firstproof.camera.core.exposure.ColorTemperature
import photo.firstproof.camera.core.exposure.ExposureLadders
import photo.firstproof.camera.core.focus.FocusCalculator
import photo.firstproof.camera.ui.common.AccentAmber
import photo.firstproof.camera.ui.common.TextSecondary
import photo.firstproof.camera.ui.main.AppUiState
import photo.firstproof.camera.ui.main.MainScreenViewModel
import photo.firstproof.camera.ui.main.ProControlTab
import java.util.Locale
import kotlin.math.roundToInt

@Composable
fun ProControlDeck(
    viewModel: MainScreenViewModel,
    state: AppUiState,
    uiRotationAngle: Float = 0f,
    modifier: Modifier = Modifier
) {
    val haptic = LocalHapticFeedback.current
    val cam = state.cameraState

    Column(
        modifier = modifier,
        horizontalAlignment = Alignment.CenterHorizontally
    ) {
        // 1. Pro Tabs Bar
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp, Alignment.CenterHorizontally),
            verticalAlignment = Alignment.CenterVertically
        ) {
            // EV Tab
            ProTabPill(
                title = "EV ${if (cam.exposureCompensationEv >= 0) "+" else ""}${String.format(Locale.US, "%.1f", cam.exposureCompensationEv)}",
                isSelected = state.activeProTab == ProControlTab.EV,
                isManualOverride = cam.exposureCompensationEv != 0f,
                uiRotationAngle = uiRotationAngle
            ) {
                haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                viewModel.setProControlTab(ProControlTab.EV)
            }

            // SEC Tab
            val isManualSec = cam.isManualShutter
            val secLabel = if (isManualSec) {
                ExposureLadders.formatShutterSpeed(cam.manualExposureTimeNanos)
            } else {
                ExposureLadders.formatShutterSpeed(cam.lastMeasuredExposureTimeNanos)
            }
            ProTabPill(
                title = "SEC $secLabel",
                isSelected = state.activeProTab == ProControlTab.SHUTTER,
                isManualOverride = isManualSec,
                uiRotationAngle = uiRotationAngle
            ) {
                haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                viewModel.setProControlTab(ProControlTab.SHUTTER)
            }

            // ISO Tab
            val isManualIso = cam.isManualIso
            val isoLabel = if (isManualIso) "ISO ${cam.manualIso}" else "ISO ${cam.lastMeasuredIso}"
            ProTabPill(
                title = isoLabel,
                isSelected = state.activeProTab == ProControlTab.ISO,
                isManualOverride = isManualIso,
                uiRotationAngle = uiRotationAngle
            ) {
                haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                viewModel.setProControlTab(ProControlTab.ISO)
            }

            // FOCUS Tab
            val focusLabel = if (cam.isManualFocus) {
                "MF ${FocusCalculator.formatFocusDistance(cam.manualFocusDistanceDiopters)}"
            } else {
                "AF"
            }
            ProTabPill(
                title = focusLabel,
                isSelected = state.activeProTab == ProControlTab.FOCUS,
                isManualOverride = cam.isManualFocus,
                uiRotationAngle = uiRotationAngle
            ) {
                haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                viewModel.setProControlTab(ProControlTab.FOCUS)
            }

            // WB Tab
            val wbLabel = if (cam.isManualWb) "${cam.manualKelvin}K" else "AWB"
            ProTabPill(
                title = wbLabel,
                isSelected = state.activeProTab == ProControlTab.WB,
                isManualOverride = cam.isManualWb,
                uiRotationAngle = uiRotationAngle
            ) {
                haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                viewModel.setProControlTab(ProControlTab.WB)
            }
        }

        Spacer(modifier = Modifier.height(4.dp))

        // 2. Active Dial Deck
        val shutterListState = rememberLazyListState()
        val isoListState = rememberLazyListState()

        LaunchedEffect(state.activeProTab) {
            if (state.activeProTab == ProControlTab.SHUTTER) {
                val targetNanos = if (cam.isManualShutter) cam.manualExposureTimeNanos else cam.lastMeasuredExposureTimeNanos
                val closestIdx = ExposureLadders.ShutterSpeeds.indices.minByOrNull {
                    kotlin.math.abs(ExposureLadders.ShutterSpeeds[it].first - targetNanos)
                } ?: 0
                val scrollIndex = maxOf(0, closestIdx + 1 - 2)
                shutterListState.scrollToItem(scrollIndex)
            } else if (state.activeProTab == ProControlTab.ISO) {
                val targetIso = if (cam.isManualIso) cam.manualIso else cam.lastMeasuredIso
                val closestIdx = ExposureLadders.IsoLadder.indices.minByOrNull {
                    kotlin.math.abs(ExposureLadders.IsoLadder[it] - targetIso)
                } ?: 0
                val scrollIndex = maxOf(0, closestIdx + 1 - 2)
                isoListState.scrollToItem(scrollIndex)
            }
        }

        Box(
            modifier = Modifier
                .fillMaxWidth()
                .height(44.dp),
            contentAlignment = Alignment.Center
        ) {
            when (state.activeProTab) {
                ProControlTab.EV -> {
                    Row(
                        modifier = Modifier.fillMaxWidth(0.92f),
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Text(
                            text = "EV ${if (cam.exposureCompensationEv >= 0) "+" else ""}${String.format(Locale.US, "%.1f", cam.exposureCompensationEv)}",
                            color = AccentAmber,
                            fontSize = 11.sp,
                            fontFamily = FontFamily.Monospace,
                            modifier = Modifier.width(56.dp).rotate(uiRotationAngle)
                        )
                        Slider(
                            value = cam.exposureCompensationEv,
                            onValueChange = {
                                val rounded = (it * 10f).roundToInt() / 10f
                                viewModel.setExposureCompensation(rounded)
                            },
                            valueRange = -3.0f..3.0f,
                            colors = SliderDefaults.colors(
                                thumbColor = AccentAmber,
                                activeTrackColor = AccentAmber,
                                inactiveTrackColor = Color.DarkGray
                            ),
                            modifier = Modifier.weight(1f)
                        )
                    }
                }
                ProControlTab.SHUTTER -> {
                    LazyRow(
                        state = shutterListState,
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(6.dp, Alignment.CenterHorizontally),
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        item {
                            ProDialChip(
                                label = "AUTO",
                                isSelected = !cam.isManualShutter,
                                uiRotationAngle = uiRotationAngle
                            ) {
                                haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                                viewModel.setAutoShutter()
                            }
                        }

                        items(ExposureLadders.ShutterSpeeds.size) { idx ->
                            val (nanos, label) = ExposureLadders.ShutterSpeeds[idx]
                            val isSelected = cam.isManualShutter && cam.manualExposureTimeNanos == nanos
                            ProDialChip(
                                label = label,
                                isSelected = isSelected,
                                uiRotationAngle = uiRotationAngle
                            ) {
                                haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                                viewModel.setManualShutterSpeed(nanos)
                            }
                        }
                    }
                }
                ProControlTab.ISO -> {
                    LazyRow(
                        state = isoListState,
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(6.dp, Alignment.CenterHorizontally),
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        item {
                            ProDialChip(
                                label = "AUTO",
                                isSelected = !cam.isManualIso,
                                uiRotationAngle = uiRotationAngle
                            ) {
                                haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                                viewModel.setAutoIso()
                            }
                        }

                        items(ExposureLadders.IsoLadder.size) { idx ->
                            val iso = ExposureLadders.IsoLadder[idx]
                            val isSelected = cam.isManualIso && cam.manualIso == iso
                            ProDialChip(
                                label = "$iso",
                                isSelected = isSelected,
                                uiRotationAngle = uiRotationAngle
                            ) {
                                haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                                viewModel.setManualIso(iso)
                            }
                        }
                    }
                }
                ProControlTab.FOCUS -> {
                    Row(
                        modifier = Modifier.fillMaxWidth(0.92f),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(6.dp)
                    ) {
                        ProDialChip(
                            label = "AF",
                            isSelected = !cam.isManualFocus,
                            uiRotationAngle = uiRotationAngle
                        ) {
                            haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                            viewModel.setManualFocus(false)
                            viewModel.setLoupeZoomActive(false)
                        }

                        if (cam.isManualFocus) {
                            Text(
                                text = FocusCalculator.formatFocusDistance(cam.manualFocusDistanceDiopters),
                                color = AccentAmber,
                                fontSize = 11.sp,
                                fontFamily = FontFamily.Monospace,
                                modifier = Modifier.width(44.dp).rotate(uiRotationAngle)
                            )
                            Slider(
                                value = cam.manualFocusDistanceDiopters,
                                onValueChange = {
                                    viewModel.setLoupeZoomActive(true)
                                    viewModel.setManualFocus(true, it)
                                },
                                onValueChangeFinished = {
                                    viewModel.setLoupeZoomActive(false)
                                },
                                valueRange = 0.0f..cam.minFocusDistanceDiopters.coerceAtLeast(1.0f),
                                colors = SliderDefaults.colors(
                                    thumbColor = AccentAmber,
                                    activeTrackColor = AccentAmber,
                                    inactiveTrackColor = Color.DarkGray
                                ),
                                modifier = Modifier.weight(1f)
                            )

                            ProDialChip(
                                label = "PEAK",
                                isSelected = state.isFocusPeakingEnabled,
                                uiRotationAngle = uiRotationAngle
                            ) {
                                haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                                viewModel.toggleFocusPeaking()
                            }

                            ProDialChip(
                                label = "100%",
                                isSelected = state.isLoupeZoomActive,
                                uiRotationAngle = uiRotationAngle
                            ) {
                                haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                                viewModel.toggleLoupeZoom()
                            }
                        } else {
                            Text(
                                text = "CONTINUOUS AF ACTIVE",
                                color = TextSecondary,
                                fontSize = 10.sp,
                                fontFamily = FontFamily.Monospace,
                                modifier = Modifier.weight(1f).rotate(uiRotationAngle)
                            )
                        }

                        ProDialChip(
                            label = "MF",
                            isSelected = cam.isManualFocus,
                            uiRotationAngle = uiRotationAngle
                        ) {
                            haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                            viewModel.setManualFocus(true)
                        }
                    }
                }
                ProControlTab.WB -> {
                    Row(
                        modifier = Modifier.fillMaxWidth(0.92f),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp)
                    ) {
                        ProDialChip(
                            label = "AWB",
                            isSelected = !cam.isManualWb,
                            uiRotationAngle = uiRotationAngle
                        ) {
                            haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                            viewModel.setManualWb(false)
                        }

                        if (cam.isManualWb) {
                            Text(
                                text = "${cam.manualKelvin}K",
                                color = AccentAmber,
                                fontSize = 11.sp,
                                fontFamily = FontFamily.Monospace,
                                modifier = Modifier.width(62.dp).rotate(uiRotationAngle)
                            )
                            val miredPos = ColorTemperature.kelvinToMiredNorm(cam.manualKelvin.toDouble())
                            Slider(
                                value = miredPos,
                                onValueChange = { norm ->
                                    val kelvin = ColorTemperature.miredNormToKelvin(norm)
                                    viewModel.setManualWb(true, kelvin)
                                },
                                valueRange = 0.0f..1.0f,
                                colors = SliderDefaults.colors(
                                    thumbColor = AccentAmber,
                                    activeTrackColor = AccentAmber,
                                    inactiveTrackColor = Color.DarkGray
                                ),
                                modifier = Modifier.weight(1f)
                            )
                        } else {
                            Text(
                                text = "AUTO WHITE BALANCE (AWB)",
                                color = TextSecondary,
                                fontSize = 10.sp,
                                fontFamily = FontFamily.Monospace,
                                modifier = Modifier.weight(1f).rotate(uiRotationAngle)
                            )
                        }

                        ProDialChip(
                            label = "MANUAL",
                            isSelected = cam.isManualWb,
                            uiRotationAngle = uiRotationAngle
                        ) {
                            haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                            viewModel.setManualWb(true)
                        }
                    }
                }
            }
        }
    }
}
