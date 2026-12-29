package photo.firstproof.camera.ui.edit.sheets

import androidx.compose.foundation.LocalOverscrollFactory
import androidx.compose.foundation.background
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
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Text
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import photo.firstproof.camera.ui.common.AccentNeutral
import photo.firstproof.camera.ui.common.SurfaceDark
import photo.firstproof.camera.ui.common.TextSecondary
import photo.firstproof.camera.ui.main.*
import photo.firstproof.camera.ui.common.getPrintMediaDisplayName
import uniffi.firstproof_engine.PrintMediaMode

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun QuickSettingsBottomSheet(
    viewModel: photo.firstproof.camera.ui.main.MainScreenViewModel,
    state: photo.firstproof.camera.ui.main.AppUiState,
    onDismiss: () -> Unit
) {
    val noBounceConnection = rememberNoBounceNestedScrollConnection()

    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true),
        containerColor = SurfaceDark
    ) {
        CompositionLocalProvider(LocalOverscrollFactory provides null) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .nestedScroll(noBounceConnection)
                    .padding(horizontal = 24.dp, vertical = 16.dp)
                    .verticalScroll(rememberScrollState())
            ) {
                Text(
                    text = "CAMERA & SENSOR SETTINGS",
                    color = AccentNeutral,
                    fontSize = 14.sp,
                    fontWeight = FontWeight.Bold,
                    fontFamily = FontFamily.Monospace
                )
                Spacer(modifier = Modifier.height(16.dp))

                // 1. RAW Sensor Resolution
                val resInfo = state.cameraState.sensorResolutionInfo
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(8.dp))
                        .background(Color(0xFF242424))
                        .then(
                            if (resInfo != null && resInfo.isFullSensorAvailable) {
                                Modifier.clickable { viewModel.toggleRawResolution() }
                            } else Modifier
                        )
                        .padding(horizontal = 14.dp, vertical = 14.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Column {
                        Text(
                            text = "Sensor Resolution",
                            color = Color.White,
                            fontSize = 13.sp,
                            fontWeight = FontWeight.Bold,
                            fontFamily = FontFamily.Monospace
                        )
                        Text(
                            text = if (resInfo?.isFullSensorAvailable == true) "Tap to toggle binned vs full-sensor" else "Fixed native resolution",
                            color = photo.firstproof.camera.ui.common.TextSecondary,
                            fontSize = 11.sp,
                            fontFamily = FontFamily.Monospace
                        )
                    }
                    Text(
                        text = resInfo?.activeLabel ?: "12.5 MP",
                        color = AccentNeutral,
                        fontSize = 13.sp,
                        fontWeight = FontWeight.Bold,
                        fontFamily = FontFamily.Monospace
                    )
                }

                Spacer(modifier = Modifier.height(10.dp))

                // 2. Fine-Art Print Media
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(8.dp))
                        .background(Color(0xFF242424))
                        .clickable {
                            onDismiss()
                            viewModel.setPrintDrawerOpen(true)
                        }
                        .padding(horizontal = 14.dp, vertical = 14.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Column {
                        Text(
                            text = "Print Media Substrate",
                            color = Color.White,
                            fontSize = 13.sp,
                            fontWeight = FontWeight.Bold,
                            fontFamily = FontFamily.Monospace
                        )
                        Text(
                            text = "Archival darkroom paper simulation",
                            color = photo.firstproof.camera.ui.common.TextSecondary,
                            fontSize = 11.sp,
                            fontFamily = FontFamily.Monospace
                        )
                    }
                    val isCamera = state.appMode == AppMode.CAMERA
                    val activePrint = if (isCamera) state.cameraPresets.printMedia else state.activePrintMedia
                    Text(
                        text = getPrintMediaDisplayName(activePrint),
                        color = if (activePrint == PrintMediaMode.NONE) photo.firstproof.camera.ui.common.TextSecondary else AccentNeutral,
                        fontSize = 12.sp,
                        fontWeight = FontWeight.Bold,
                        fontFamily = FontFamily.Monospace
                    )
                }

                Spacer(modifier = Modifier.height(10.dp))

                // 3. Face Priority AF/AE
                if (state.cameraState.isFaceDetectionSupported) {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(8.dp))
                            .background(Color(0xFF242424))
                            .clickable { viewModel.toggleFacePriority() }
                            .padding(horizontal = 14.dp, vertical = 14.dp),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Column {
                            Text(
                                text = "Face Priority Tracking",
                                color = Color.White,
                                fontSize = 13.sp,
                                fontWeight = FontWeight.Bold,
                                fontFamily = FontFamily.Monospace
                            )
                            Text(
                                text = "Prioritize human subjects for AF/AE",
                                color = photo.firstproof.camera.ui.common.TextSecondary,
                                fontSize = 11.sp,
                                fontFamily = FontFamily.Monospace
                            )
                        }
                        Text(
                            text = if (state.cameraState.isFacePriorityEnabled) "ON" else "OFF",
                            color = if (state.cameraState.isFacePriorityEnabled) AccentNeutral else photo.firstproof.camera.ui.common.TextSecondary,
                            fontSize = 13.sp,
                            fontWeight = FontWeight.Bold,
                            fontFamily = FontFamily.Monospace
                        )
                    }
                    Spacer(modifier = Modifier.height(10.dp))
                }

                // 4. Lens Corrections (Split into Distortion, Color Fringe / TCA, and Vignetting)
                val isCamera = state.appMode == AppMode.CAMERA
                val distortionOn = if (isCamera) state.cameraPresets.distortionCorrectionEnabled else state.activeEdits.lensCorrectionEnabled
                val tcaOn = if (isCamera) state.cameraPresets.chromaticAberrationEnabled else state.activeEdits.tcaCorrectionEnabled
                val vignettingOn = if (isCamera) state.cameraPresets.vignettingCorrectionEnabled else state.activeEdits.vignettingCorrectionEnabled

                // Distortion Correction (Off by default)
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(8.dp))
                        .background(Color(0xFF242424))
                        .clickable {
                            if (isCamera) {
                                viewModel.toggleCameraDistortionCorrection()
                            } else {
                                viewModel.toggleDistortionCorrection()
                            }
                        }
                        .padding(horizontal = 14.dp, vertical = 14.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Column {
                        Text(
                            text = "Geometric Distortion",
                            color = Color.White,
                            fontSize = 13.sp,
                            fontWeight = FontWeight.Bold,
                            fontFamily = FontFamily.Monospace
                        )
                        Text(
                            text = "Rectilinear & anamorphic profile",
                            color = photo.firstproof.camera.ui.common.TextSecondary,
                            fontSize = 11.sp,
                            fontFamily = FontFamily.Monospace
                        )
                    }
                    Text(
                        text = if (distortionOn) "ON" else "OFF",
                        color = if (distortionOn) AccentNeutral else photo.firstproof.camera.ui.common.TextSecondary,
                        fontSize = 13.sp,
                        fontWeight = FontWeight.Bold,
                        fontFamily = FontFamily.Monospace
                    )
                }

                Spacer(modifier = Modifier.height(10.dp))

                // Color Fringe / Lateral TCA Correction (On by default)
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(8.dp))
                        .background(Color(0xFF242424))
                        .clickable {
                            if (isCamera) {
                                viewModel.toggleCameraChromaticAberration()
                            } else {
                                viewModel.toggleChromaticAberration()
                            }
                        }
                        .padding(horizontal = 14.dp, vertical = 14.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Column {
                        Text(
                            text = "Color Fringe Correction",
                            color = Color.White,
                            fontSize = 13.sp,
                            fontWeight = FontWeight.Bold,
                            fontFamily = FontFamily.Monospace
                        )
                        Text(
                            text = "Lateral chromatic aberration suppression",
                            color = photo.firstproof.camera.ui.common.TextSecondary,
                            fontSize = 11.sp,
                            fontFamily = FontFamily.Monospace
                        )
                    }
                    Text(
                        text = if (tcaOn) "ON" else "OFF",
                        color = if (tcaOn) AccentNeutral else photo.firstproof.camera.ui.common.TextSecondary,
                        fontSize = 13.sp,
                        fontWeight = FontWeight.Bold,
                        fontFamily = FontFamily.Monospace
                    )
                }

                Spacer(modifier = Modifier.height(10.dp))

                // Optical Vignetting Correction (Off by default)
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(8.dp))
                        .background(Color(0xFF242424))
                        .clickable {
                            if (isCamera) {
                                viewModel.toggleCameraVignettingCorrection()
                            } else {
                                viewModel.toggleVignettingCorrection()
                            }
                        }
                        .padding(horizontal = 14.dp, vertical = 14.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Column {
                        Text(
                            text = "Optical Vignetting",
                            color = Color.White,
                            fontSize = 13.sp,
                            fontWeight = FontWeight.Bold,
                            fontFamily = FontFamily.Monospace
                        )
                        Text(
                            text = "Peripheral light falloff compensation",
                            color = photo.firstproof.camera.ui.common.TextSecondary,
                            fontSize = 11.sp,
                            fontFamily = FontFamily.Monospace
                        )
                    }
                    Text(
                        text = if (vignettingOn) "ON" else "OFF",
                        color = if (vignettingOn) AccentNeutral else photo.firstproof.camera.ui.common.TextSecondary,
                        fontSize = 13.sp,
                        fontWeight = FontWeight.Bold,
                        fontFamily = FontFamily.Monospace
                    )
                }

                if (state.cameraState.hasFrontRawCamera) {
                    Spacer(modifier = Modifier.height(10.dp))
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(8.dp))
                            .background(Color(0xFF242424))
                            .clickable { viewModel.toggleCameraFacing() }
                            .padding(horizontal = 14.dp, vertical = 14.dp),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Text(
                            text = "Camera Sensor",
                            color = Color.White,
                            fontSize = 13.sp,
                            fontWeight = FontWeight.Bold,
                            fontFamily = FontFamily.Monospace
                        )
                        Text(
                            text = if (state.cameraState.isFrontFacing) "FRONT" else "REAR",
                            color = AccentNeutral,
                            fontSize = 13.sp,
                            fontWeight = FontWeight.Bold,
                            fontFamily = FontFamily.Monospace
                        )
                    }
                }
                Spacer(modifier = Modifier.height(24.dp))
            }
        }
    }
}

