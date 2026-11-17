package photo.firstproof.camera.ui.camera

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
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
import photo.firstproof.camera.core.capture.CameraService
import photo.firstproof.camera.ui.common.AccentAmber
import photo.firstproof.camera.ui.common.TextSecondary
import photo.firstproof.camera.ui.common.getEmulsionDisplayName
import photo.firstproof.camera.ui.common.getPrintMediaDisplayName
import photo.firstproof.camera.ui.main.AppUiState
import photo.firstproof.camera.ui.main.MainScreenViewModel
import uniffi.firstproof_engine.EmulsionArchetype
import uniffi.firstproof_engine.PrintMediaMode

@Composable
fun CameraHeaderBar(
    viewModel: MainScreenViewModel,
    state: AppUiState,
    modifier: Modifier = Modifier
) {
    Column(
        modifier = modifier
            .fillMaxWidth()
            .statusBarsPadding()
            .padding(top = 8.dp)
    ) {
        // Tier 1: Technical Camera Status & Quick Toggles
        // Pushes resolution badge to left, camera controls to right, leaving center open (no punch-hole conflict)
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 16.dp, vertical = 4.dp),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically
        ) {
            // Resolution Badge (interactive toggle when full-sensor available, static telemetry otherwise)
            val resInfo = state.cameraState.sensorResolutionInfo
            if (resInfo != null) {
                val isFullSensorActive = resInfo.activePreference == CameraService.RawResolutionPreference.FULL_SENSOR && resInfo.isFullSensorAvailable
                Text(
                    text = if (resInfo.isFullSensorAvailable) "${resInfo.activeLabel} ⇄" else resInfo.activeLabel,
                    color = if (isFullSensorActive) AccentAmber else if (resInfo.isFullSensorAvailable) Color.White else TextSecondary,
                    fontSize = 11.sp,
                    fontWeight = FontWeight.Bold,
                    fontFamily = FontFamily.Monospace,
                    modifier = Modifier
                        .clip(RoundedCornerShape(4.dp))
                        .background(if (isFullSensorActive) AccentAmber.copy(alpha = 0.25f) else Color.Black.copy(alpha = 0.6f))
                        .then(
                            if (resInfo.isFullSensorAvailable) {
                                Modifier.clickable { viewModel.toggleRawResolution() }
                            } else Modifier
                        )
                        .padding(horizontal = 8.dp, vertical = 4.dp)
                )
            } else {
                Spacer(modifier = Modifier.width(1.dp))
            }

            // Quick Camera Controls
            Row(
                horizontalArrangement = Arrangement.spacedBy(6.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                if (state.cameraState.isFaceDetectionSupported) {
                    val isFaceOn = state.cameraState.isFacePriorityEnabled
                    Text(
                        text = if (isFaceOn) "👤 FACE" else "👤 OFF",
                        color = if (isFaceOn) AccentAmber else TextSecondary,
                        fontSize = 11.sp,
                        fontWeight = FontWeight.Bold,
                        fontFamily = FontFamily.Monospace,
                        modifier = Modifier
                            .clip(RoundedCornerShape(4.dp))
                            .background(if (isFaceOn) AccentAmber.copy(alpha = 0.2f) else Color.Black.copy(alpha = 0.6f))
                            .clickable { viewModel.toggleFacePriority() }
                            .padding(horizontal = 8.dp, vertical = 4.dp)
                    )
                }

                if (state.cameraState.hasFrontRawCamera) {
                    Text(
                        text = if (state.cameraState.isFrontFacing) "🤳 FRONT" else "📷 REAR",
                        color = AccentAmber,
                        fontSize = 11.sp,
                        fontWeight = FontWeight.Bold,
                        fontFamily = FontFamily.Monospace,
                        modifier = Modifier
                            .clip(RoundedCornerShape(4.dp))
                            .background(Color.Black.copy(alpha = 0.6f))
                            .clickable { viewModel.toggleCameraFacing() }
                            .padding(horizontal = 8.dp, vertical = 4.dp)
                    )
                }

                Text(
                    text = state.cameraState.exposureMode.label,
                    color = if (state.cameraState.exposureMode == CameraService.ExposureMode.AUTO_PROGRAM) AccentAmber else Color.White,
                    fontSize = 11.sp,
                    fontWeight = FontWeight.Bold,
                    fontFamily = FontFamily.Monospace,
                    modifier = Modifier
                        .clip(RoundedCornerShape(4.dp))
                        .background(Color.Black.copy(alpha = 0.6f))
                        .clickable { viewModel.toggleExposureMode() }
                        .padding(horizontal = 8.dp, vertical = 4.dp)
                )

                Text(
                    text = state.cameraState.meteringMode.shortLabel,
                    color = AccentAmber,
                    fontSize = 11.sp,
                    fontWeight = FontWeight.Bold,
                    fontFamily = FontFamily.Monospace,
                    modifier = Modifier
                        .clip(RoundedCornerShape(4.dp))
                        .background(Color.Black.copy(alpha = 0.6f))
                        .clickable { viewModel.cycleMeteringMode() }
                        .padding(horizontal = 8.dp, vertical = 4.dp)
                )

                if (state.cameraState.isAeLocked || state.cameraState.isAfLocked) {
                    val label = when {
                        state.cameraState.isAeLocked && state.cameraState.isAfLocked -> "AE/AF-L"
                        state.cameraState.isAeLocked -> "AE-L"
                        else -> "AF-L"
                    }
                    Text(
                        text = label,
                        color = Color.Yellow,
                        fontSize = 10.sp,
                        fontWeight = FontWeight.Bold,
                        fontFamily = FontFamily.Monospace,
                        modifier = Modifier
                            .clip(RoundedCornerShape(4.dp))
                            .background(Color.Black.copy(alpha = 0.6f))
                            .clickable { viewModel.toggleAeAfLock() }
                            .padding(horizontal = 6.dp, vertical = 4.dp)
                    )
                }
            }
        }

        // Tier 2: Dedicated Film & Print Memo Row (full-width scrollable)
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 16.dp, vertical = 4.dp)
                .horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            // Film Stock Badge (includes halation variant)
            Row(
                modifier = Modifier
                    .clip(RoundedCornerShape(8.dp))
                    .background(Color(0xFF2B2B2B).copy(alpha = 0.85f))
                    .clickable { viewModel.setFilmDrawerOpen(true) }
                    .padding(horizontal = 10.dp, vertical = 6.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                val emulsionText = if (state.activeEmulsion == EmulsionArchetype.NONE) {
                    "emulsion: none"
                } else {
                    getEmulsionDisplayName(state.activeEmulsion, state.remjetBacking)
                }
                Text(
                    text = "🎞️ $emulsionText",
                    color = AccentAmber,
                    fontSize = 11.sp,
                    fontWeight = FontWeight.Bold,
                    fontFamily = FontFamily.Monospace
                )
            }

            // Print Media Substrate Badge
            Row(
                modifier = Modifier
                    .clip(RoundedCornerShape(8.dp))
                    .background(Color(0xFF2B2B2B).copy(alpha = 0.85f))
                    .clickable { viewModel.setPrintDrawerOpen(true) }
                    .padding(horizontal = 10.dp, vertical = 6.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                val printText = if (state.activePrintMedia == PrintMediaMode.NONE) {
                    "print media: none"
                } else {
                    getPrintMediaDisplayName(state.activePrintMedia)
                }
                Text(
                    text = "📄 $printText",
                    color = if (state.activePrintMedia == PrintMediaMode.NONE) TextSecondary else AccentAmber,
                    fontSize = 11.sp,
                    fontWeight = if (state.activePrintMedia == PrintMediaMode.NONE) FontWeight.Normal else FontWeight.Bold,
                    fontFamily = FontFamily.Monospace
                )
            }
        }
    }
}
