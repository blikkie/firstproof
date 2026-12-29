package photo.firstproof.camera.ui.camera

import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import photo.firstproof.camera.core.viewfinder.AgxViewfinderSurfaceView
import photo.firstproof.camera.ui.camera.pro.ProControlDeck
import photo.firstproof.camera.ui.common.AccentNeutral
import photo.firstproof.camera.ui.common.SurfaceDark
import photo.firstproof.camera.ui.common.TextSecondary
import photo.firstproof.camera.ui.main.AppMode
import photo.firstproof.camera.ui.main.AppUiState
import photo.firstproof.camera.ui.main.*
import uniffi.firstproof_engine.EnlargerFilterMode

@Composable
fun CameraView(
    viewModel: MainScreenViewModel,
    state: AppUiState
) {
    BoxWithConstraints(
        modifier = Modifier
            .fillMaxSize()
            .background(Color.Black)
    ) {
        val isLandscape = maxWidth > maxHeight
        if (isLandscape) {
            LandscapeCameraLayout(viewModel, state, maxWidth, maxHeight)
        } else {
            PortraitCameraLayout(viewModel, state, maxWidth, maxHeight)
        }
    }
}

@Composable
fun PortraitCameraLayout(
    viewModel: MainScreenViewModel,
    state: AppUiState,
    maxW: Dp,
    maxH: Dp
) {
    val haptic = LocalHapticFeedback.current
    val uiRotationAngle by animateFloatAsState(
        targetValue = when (state.cameraState.deviceOrientationDegrees) {
            90 -> 90f
            180 -> 180f
            270 -> -90f
            else -> 0f
        },
        animationSpec = spring(stiffness = Spring.StiffnessMediumLow),
        label = "cameraControlsRotation"
    )

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(Color.Black)
    ) {
        // Subtle top system bar spacing
        Spacer(modifier = Modifier.statusBarsPadding())

        // 1. Live Camera AgX Filmic Viewfinder (OpenGL ES 3.0 at 60 fps)
        // Hard Invariant: STRICTLY FULL WIDTH (1080px / 412dp edge-to-edge)
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .aspectRatio(3f / 4f)
                .pointerInput(Unit) {
                    detectTapGestures(
                        onDoubleTap = {
                            haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                            viewModel.toggleLoupeZoom()
                        },
                        onTap = { offset ->
                            val normX = (offset.x / size.width.toFloat()).coerceIn(0f, 1f)
                            val normY = (offset.y / size.height.toFloat()).coerceIn(0f, 1f)
                            haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                            viewModel.tapToFocus(normX, normY)
                        }
                    )
                }
        ) {
            AndroidView(
                modifier = Modifier.fillMaxSize(),
                factory = { ctx ->
                    AgxViewfinderSurfaceView(ctx) { surface, st ->
                        viewModel.cameraService.startCamera(surface, st)
                    }
                },
                update = { viewfinder ->
                    viewfinder.updatePipeline(
                        exposureEv = state.cameraState.exposureCompensationEv,
                        contrastGain = 1.0f,
                        agxMode = 2, // AgX Vivid (Troy Sobotka reference ASC-CDL punchy)
                        emulsion = state.cameraPresets.emulsionArchetype,
                        pushPullEv = 0.0f,
                        printMedia = state.cameraPresets.printMedia,
                        enlargerFilter = EnlargerFilterMode.NEUTRAL_PANCHROMATIC,
                        paperGrade = 0.0f,
                        processDepth = 100.0f,
                        lensCorrection = if (state.cameraPresets.lensCorrectionEnabled) 0.35f else 0.0f,
                        focusPeaking = if (state.cameraState.isManualFocus && state.isFocusPeakingEnabled && !state.isLoupeZoomActive) 1.0f else 0.0f,
                        loupeZoom = if (state.isLoupeZoomActive) 2.0f else 1.0f
                    )
                }
            )

            // Focus & Face Tracking Reticle Overlay
            FocusAndFaceOverlay(
                focusPoint = state.cameraState.focusPoint,
                faces = state.cameraState.detectedFaces,
                modifier = Modifier.fillMaxSize()
            )

            // 100% Loupe Zoom Indicator Badge
            if (state.isLoupeZoomActive) {
                Surface(
                    color = Color.Black.copy(alpha = 0.75f),
                    shape = RoundedCornerShape(4.dp),
                    modifier = Modifier
                        .align(Alignment.TopCenter)
                        .padding(top = 16.dp)
                        .border(1.dp, AccentNeutral.copy(alpha = 0.6f), RoundedCornerShape(4.dp))
                ) {
                    Text(
                        text = "100% LOUPE",
                        color = AccentNeutral,
                        fontSize = 10.sp,
                        fontFamily = FontFamily.Monospace,
                        fontWeight = FontWeight.Bold,
                        modifier = Modifier.padding(horizontal = 8.dp, vertical = 4.dp)
                    )
                }
            }

            // Subtle Framing Reticle (snapped directly to the full 3:4 sensor frame)
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .padding(2.dp)
                    .border(1.dp, Color.White.copy(alpha = 0.15f), RoundedCornerShape(2.dp))
            )

            // Floating Heads-Up Display (HUD) hovering over the top of the viewfinder
            CameraHeaderBar(
                viewModel = viewModel,
                state = state,
                modifier = Modifier.align(Alignment.TopCenter)
            )
        }

        // 2. Bottom Tactile Control Deck (Unbroken Solid Black Chin, ~330 dp)
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .weight(1f)
                .background(Color.Black)
                .navigationBarsPadding()
                .padding(horizontal = 16.dp, vertical = 6.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.SpaceBetween
        ) {
            // Discrete Prime Selector
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(top = 2.dp),
                horizontalArrangement = Arrangement.Center
            ) {
                state.cameraState.availablePrimes.forEach { prime ->
                    val isSelected = state.cameraState.activePrime.id == prime.id
                    Text(
                        text = prime.displayLabel,
                        color = if (isSelected) AccentNeutral else TextSecondary,
                        fontSize = 13.sp,
                        fontWeight = if (isSelected) FontWeight.Bold else FontWeight.Normal,
                        fontFamily = FontFamily.Monospace,
                        modifier = Modifier
                            .padding(horizontal = 6.dp)
                            .clip(RoundedCornerShape(6.dp))
                            .background(if (isSelected) Color(0xFF2A2A2A) else Color.Transparent)
                            .clickable { viewModel.setPrime(prime) }
                            .padding(horizontal = 10.dp, vertical = 6.dp)
                            .rotate(uiRotationAngle)
                    )
                }
            }

            // Pro Control Deck (EV, Shutter, ISO, Manual Focus, White Balance)
            ProControlDeck(
                viewModel = viewModel,
                state = state,
                uiRotationAngle = 0f,
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 8.dp, vertical = 2.dp)
            )

            // Shutter Trigger & Auxiliary Controls Row
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(bottom = 4.dp)
            ) {
                // Left auxiliary: Darkroom Edit & Quick Settings
                Row(
                    modifier = Modifier.align(Alignment.CenterStart),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Box(
                        modifier = Modifier
                            .size(50.dp)
                            .clip(RoundedCornerShape(8.dp))
                            .background(SurfaceDark)
                            .border(1.dp, Color(0xFF333333), RoundedCornerShape(8.dp))
                            .clickable { viewModel.setAppMode(AppMode.EDIT) },
                        contentAlignment = Alignment.Center
                    ) {
                        Text(
                            text = "EDIT",
                            color = TextSecondary,
                            fontSize = 11.sp,
                            fontWeight = FontWeight.Bold,
                            fontFamily = FontFamily.Monospace,
                            modifier = Modifier.rotate(uiRotationAngle)
                        )
                    }

                    Box(
                        modifier = Modifier
                            .size(50.dp)
                            .clip(RoundedCornerShape(8.dp))
                            .background(SurfaceDark)
                            .border(1.dp, Color(0xFF333333), RoundedCornerShape(8.dp))
                            .clickable { viewModel.setQuickSettingsOpen(true) },
                        contentAlignment = Alignment.Center
                    ) {
                        Text(
                            text = "⚙️",
                            fontSize = 16.sp,
                            modifier = Modifier.rotate(uiRotationAngle)
                        )
                    }
                }

                // Center: Tactile Shutter Release Button
                TactileShutterButton(
                    isCapturing = state.cameraState.isCapturing,
                    onClick = { viewModel.triggerShutter() },
                    modifier = Modifier.align(Alignment.Center),
                    size = 76.dp
                )

                // Right auxiliary: AE/AF Lock Button
                Box(
                    modifier = Modifier
                        .align(Alignment.CenterEnd)
                        .size(50.dp)
                        .clip(RoundedCornerShape(8.dp))
                        .background(SurfaceDark)
                        .border(1.dp, Color(0xFF333333), RoundedCornerShape(8.dp))
                        .clickable { viewModel.toggleAeAfLock() },
                    contentAlignment = Alignment.Center
                ) {
                    val isLocked = state.cameraState.isAeLocked || state.cameraState.isAfLocked
                    Text(
                        text = if (isLocked) "LOCKED" else "LOCK",
                        color = if (isLocked) AccentNeutral else TextSecondary,
                        fontSize = 10.sp,
                        fontWeight = FontWeight.Bold,
                        fontFamily = FontFamily.Monospace,
                        modifier = Modifier.rotate(uiRotationAngle)
                    )
                }
            }
        }
    }
}

@Composable
fun LandscapeCameraLayout(
    viewModel: MainScreenViewModel,
    state: AppUiState,
    maxW: Dp,
    maxH: Dp
) {
    val haptic = LocalHapticFeedback.current
    Row(
        modifier = Modifier
            .fillMaxSize()
            .background(Color.Black)
    ) {
        // Left & Center Viewfinder Area
        Box(
            modifier = Modifier
                .weight(1f)
                .fillMaxHeight(),
            contentAlignment = Alignment.Center
        ) {
            // Authentic 4:3 landscape camera sensor framing
            Box(
                modifier = Modifier
                    .fillMaxHeight()
                    .aspectRatio(4f / 3f)
                    .pointerInput(Unit) {
                        detectTapGestures(
                            onDoubleTap = {
                                haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                                viewModel.toggleLoupeZoom()
                            },
                            onTap = { offset ->
                                val normX = (offset.x / size.width.toFloat()).coerceIn(0f, 1f)
                                val normY = (offset.y / size.height.toFloat()).coerceIn(0f, 1f)
                                haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                                viewModel.tapToFocus(normX, normY)
                            }
                        )
                    }
            ) {
                AndroidView(
                    modifier = Modifier.fillMaxSize(),
                    factory = { ctx ->
                        AgxViewfinderSurfaceView(ctx) { surface, st ->
                            viewModel.cameraService.startCamera(surface, st)
                        }
                    },
                    update = { viewfinder ->
                        viewfinder.updatePipeline(
                            exposureEv = state.cameraState.exposureCompensationEv,
                            contrastGain = 1.0f,
                            agxMode = 2, // AgX Vivid (Troy Sobotka reference ASC-CDL punchy)
                            emulsion = state.cameraPresets.emulsionArchetype,
                            pushPullEv = 0.0f,
                            printMedia = state.cameraPresets.printMedia,
                            enlargerFilter = EnlargerFilterMode.NEUTRAL_PANCHROMATIC,
                            paperGrade = 0.0f,
                            processDepth = 100.0f,
                            lensCorrection = if (state.cameraPresets.lensCorrectionEnabled) 0.35f else 0.0f,
                            focusPeaking = if (state.cameraState.isManualFocus && state.isFocusPeakingEnabled && !state.isLoupeZoomActive) 1.0f else 0.0f,
                            loupeZoom = if (state.isLoupeZoomActive) 2.0f else 1.0f
                        )
                    }
                )

                // Focus & Face Tracking Reticle Overlay
                FocusAndFaceOverlay(
                    focusPoint = state.cameraState.focusPoint,
                    faces = state.cameraState.detectedFaces,
                    modifier = Modifier.fillMaxSize()
                )

                // 100% Loupe Zoom Indicator Badge
                if (state.isLoupeZoomActive) {
                    Surface(
                        color = Color.Black.copy(alpha = 0.75f),
                        shape = RoundedCornerShape(4.dp),
                        modifier = Modifier
                            .align(Alignment.TopCenter)
                            .padding(top = 16.dp)
                            .border(1.dp, AccentNeutral.copy(alpha = 0.6f), RoundedCornerShape(4.dp))
                    ) {
                        Text(
                            text = "100% LOUPE",
                            color = AccentNeutral,
                            fontSize = 10.sp,
                            fontFamily = FontFamily.Monospace,
                            fontWeight = FontWeight.Bold,
                            modifier = Modifier.padding(horizontal = 8.dp, vertical = 4.dp)
                        )
                    }
                }

                // 4:3 Reticle Overlay
                Box(
                    modifier = Modifier
                        .fillMaxSize()
                        .padding(4.dp)
                        .border(1.dp, Color.White.copy(alpha = 0.15f), RoundedCornerShape(2.dp))
                )

                // Floating HUD in Landscape
                CameraHeaderBar(
                    viewModel = viewModel,
                    state = state,
                    modifier = Modifier
                        .align(Alignment.TopStart)
                        .fillMaxWidth(0.75f)
                )
            }
        }

        // Right Tactile Rangefinder Grip Deck (Thumb controls)
        Column(
            modifier = Modifier
                .width(180.dp)
                .fillMaxHeight()
                .background(Color.Black.copy(alpha = 0.85f))
                .navigationBarsPadding()
                .padding(horizontal = 12.dp, vertical = 14.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.SpaceBetween
        ) {
            // Dynamic Prime Selector
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween
            ) {
                state.cameraState.availablePrimes.forEach { prime ->
                    val isSelected = state.cameraState.activePrime.id == prime.id
                    Text(
                        text = prime.displayLabel,
                        color = if (isSelected) AccentNeutral else TextSecondary,
                        fontSize = 11.sp,
                        fontWeight = if (isSelected) FontWeight.Bold else FontWeight.Normal,
                        fontFamily = FontFamily.Monospace,
                        modifier = Modifier
                            .clip(RoundedCornerShape(4.dp))
                            .background(if (isSelected) Color(0xFF2A2A2A) else Color.Transparent)
                            .clickable { viewModel.setPrime(prime) }
                            .padding(horizontal = 6.dp, vertical = 6.dp)
                    )
                }
            }

            // Pro Control Deck
            ProControlDeck(
                viewModel = viewModel,
                state = state,
                uiRotationAngle = 0f,
                modifier = Modifier.fillMaxWidth()
            )

            // Shutter release & controls
            Box(
                modifier = Modifier.fillMaxWidth()
            ) {
                Box(
                    modifier = Modifier
                        .align(Alignment.CenterStart)
                        .size(40.dp)
                        .clip(RoundedCornerShape(8.dp))
                        .background(SurfaceDark)
                        .border(1.dp, Color(0xFF333333), RoundedCornerShape(8.dp))
                        .clickable { viewModel.setQuickSettingsOpen(true) },
                    contentAlignment = Alignment.Center
                ) {
                    Text(text = "⚙️", fontSize = 15.sp)
                }

                TactileShutterButton(
                    isCapturing = state.cameraState.isCapturing,
                    onClick = { viewModel.triggerShutter() },
                    modifier = Modifier.align(Alignment.Center),
                    size = 72.dp
                )

                Box(
                    modifier = Modifier
                        .align(Alignment.CenterEnd)
                        .size(40.dp)
                        .clip(RoundedCornerShape(8.dp))
                        .background(SurfaceDark)
                        .border(1.dp, Color(0xFF333333), RoundedCornerShape(8.dp))
                        .clickable { viewModel.toggleAeAfLock() },
                    contentAlignment = Alignment.Center
                ) {
                    val isLocked = state.cameraState.isAeLocked || state.cameraState.isAfLocked
                    Text(
                        text = if (isLocked) "LOCKED" else "LOCK",
                        color = if (isLocked) AccentNeutral else TextSecondary,
                        fontSize = 9.sp,
                        fontWeight = FontWeight.Bold,
                        fontFamily = FontFamily.Monospace
                    )
                }
            }
        }
    }
}
