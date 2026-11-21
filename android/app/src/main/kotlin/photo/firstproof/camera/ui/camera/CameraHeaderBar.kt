package photo.firstproof.camera.ui.camera

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.expandVertically
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.shrinkVertically
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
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
import photo.firstproof.camera.core.capture.CameraService
import photo.firstproof.camera.ui.common.AccentAmber
import photo.firstproof.camera.ui.common.TextSecondary
import photo.firstproof.camera.ui.common.getEmulsionShortDisplayName
import photo.firstproof.camera.ui.main.AppUiState
import photo.firstproof.camera.ui.main.MainScreenViewModel
import uniffi.firstproof_engine.EmulsionArchetype
import uniffi.firstproof_engine.RemjetBackingMode

/**
 * Floating Heads-Up Display (HUD) hovering over the top of the full-width viewfinder.
 *
 * Features:
 * - Film Stock Memo Tab: Tap to open drawer, with compact naming and ellipsis truncation.
 * - Collapsible Ansel Adams Zone System Live Bar: Can be collapsed/expanded via the ZONES toggle pill.
 * - Exposure Mode & Lock Telemetry.
 */
@Composable
fun CameraHeaderBar(
    viewModel: MainScreenViewModel,
    state: AppUiState,
    modifier: Modifier = Modifier
) {
    Column(
        modifier = modifier
            .fillMaxWidth()
            .padding(horizontal = 12.dp, vertical = 6.dp)
    ) {
        // Floating Controls Row
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically
        ) {
            // Film Stock Memo Tab (analog camera memo back tab)
            FilmStockMemoPill(
                activeEmulsion = state.cameraPresets.emulsionArchetype,
                remjetBacking = state.cameraPresets.remjetBacking,
                onTap = { viewModel.setFilmDrawerOpen(true) },
                modifier = Modifier
                    .weight(1f, fill = false)
                    .padding(end = 8.dp)
            )

            // Quick Status & HUD Collapse Toggles
            Row(
                horizontalArrangement = Arrangement.spacedBy(6.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                // Exposure Mode Toggle (AUTO / S / M)
                Text(
                    text = state.cameraState.exposureMode.label,
                    color = if (state.cameraState.exposureMode == CameraService.ExposureMode.AUTO_PROGRAM) AccentAmber else Color.White,
                    fontSize = 11.sp,
                    fontWeight = FontWeight.Bold,
                    fontFamily = FontFamily.Monospace,
                    modifier = Modifier
                        .clip(RoundedCornerShape(4.dp))
                        .background(Color.Black.copy(alpha = 0.65f))
                        .clickable { viewModel.toggleExposureMode() }
                        .padding(horizontal = 8.dp, vertical = 5.dp)
                )

                // Metering Mode Pill
                Text(
                    text = state.cameraState.meteringMode.shortLabel,
                    color = AccentAmber,
                    fontSize = 11.sp,
                    fontWeight = FontWeight.Bold,
                    fontFamily = FontFamily.Monospace,
                    modifier = Modifier
                        .clip(RoundedCornerShape(4.dp))
                        .background(Color.Black.copy(alpha = 0.65f))
                        .clickable { viewModel.cycleMeteringMode() }
                        .padding(horizontal = 8.dp, vertical = 5.dp)
                )

                // Collapsible Zone System HUD Toggle
                Text(
                    text = if (state.isZoneSystemExpanded) "ZONES ▲" else "ZONES ▼",
                    color = if (state.isZoneSystemExpanded) AccentAmber else TextSecondary,
                    fontSize = 10.sp,
                    fontWeight = FontWeight.Bold,
                    fontFamily = FontFamily.Monospace,
                    modifier = Modifier
                        .clip(RoundedCornerShape(4.dp))
                        .background(Color.Black.copy(alpha = 0.65f))
                        .clickable { viewModel.toggleZoneSystem() }
                        .padding(horizontal = 6.dp, vertical = 5.dp)
                )

                // AE/AF Lock Indicator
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
                            .background(Color.Black.copy(alpha = 0.65f))
                            .clickable { viewModel.toggleAeAfLock() }
                            .padding(horizontal = 6.dp, vertical = 5.dp)
                    )
                }
            }
        }

        // Collapsible Sensitometric Ansel Adams Zone System Live Bar
        AnimatedVisibility(
            visible = state.isZoneSystemExpanded,
            enter = fadeIn() + expandVertically(),
            exit = fadeOut() + shrinkVertically()
        ) {
            ZoneSystemBar(
                telemetry = state.cameraState.zoneSystemTelemetry,
                meteringMode = state.cameraState.meteringMode,
                onCycleMeteringMode = { viewModel.cycleMeteringMode() },
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(top = 6.dp)
            )
        }
    }
}

@Composable
fun FilmStockMemoPill(
    activeEmulsion: EmulsionArchetype,
    remjetBacking: RemjetBackingMode,
    onTap: () -> Unit,
    modifier: Modifier = Modifier
) {
    val emulsionText = if (activeEmulsion == EmulsionArchetype.NONE) {
        "Film: None"
    } else {
        getEmulsionShortDisplayName(activeEmulsion, remjetBacking)
    }

    Row(
        modifier = modifier
            .clip(RoundedCornerShape(8.dp))
            .background(Color.Black.copy(alpha = 0.65f))
            .border(1.dp, Color(0xFF383838), RoundedCornerShape(8.dp))
            .clickable { onTap() }
            .padding(horizontal = 10.dp, vertical = 6.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        Text(
            text = "🎞️ $emulsionText",
            color = AccentAmber,
            fontSize = 11.sp,
            fontWeight = FontWeight.Bold,
            fontFamily = FontFamily.Monospace,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis
        )
    }
}
