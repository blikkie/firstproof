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
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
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
import photo.firstproof.camera.ui.common.AccentAmber
import photo.firstproof.camera.ui.common.SurfaceDark
import photo.firstproof.camera.ui.common.TextSecondary
import photo.firstproof.camera.ui.main.AppMode
import photo.firstproof.camera.ui.main.AppUiState
import photo.firstproof.camera.ui.main.MainScreenViewModel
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

    Box(modifier = Modifier.fillMaxSize()) {
        // Enforce authentic 3:4 sensor framing in portrait
        val isHeightConstrained = maxW * (4f / 3f) > maxH
        val viewfinderModifier = if (isHeightConstrained) {
            Modifier
                .fillMaxHeight()
                .aspectRatio(3f / 4f)
                .align(Alignment.Center)
        } else {
            Modifier
                .fillMaxWidth()
                .aspectRatio(3f / 4f)
                .align(Alignment.Center)
        }

        // 1. Live Camera AgX Filmic Viewfinder (OpenGL ES 3.0 at 60 fps)
        Box(
            modifier = viewfinderModifier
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
                        emulsion = state.activeEmulsion,
                        pushPullEv = 0.0f,
                        printMedia = state.activePrintMedia,
                        enlargerFilter = EnlargerFilterMode.NEUTRAL_PANCHROMATIC,
                        paperGrade = 0.0f,
                        processDepth = 100.0f,
                        lensCorrection = if (state.activeEdits.lensCorrectionEnabled) 0.35f else 0.0f,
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
                        .padding(top = 56.dp)
                        .border(1.dp, AccentAmber.copy(alpha = 0.6f), RoundedCornerShape(4.dp))
                ) {
                    Text(
                        text = "100% LOUPE",
                        color = AccentAmber,
                        fontSize = 10.sp,
                        fontFamily = FontFamily.Monospace,
                        fontWeight = FontWeight.Bold,
                        modifier = Modifier.padding(horizontal = 8.dp, vertical = 4.dp)
                    )
                }
            }

            // 2. Framing Reticle Overlay (snapped directly to the 3:4 sensor frame)
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .padding(8.dp)
                    .border(1.dp, Color.White.copy(alpha = 0.18f), RoundedCornerShape(2.dp))
            )
        }

        // 3. Top Status & Film/Print Memo Bar
        CameraHeaderBar(
            viewModel = viewModel,
            state = state,
            modifier = Modifier.align(Alignment.TopCenter)
        )

        // 4. Bottom Tactile Control Deck
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .align(Alignment.BottomCenter)
                .background(Color.Black.copy(alpha = 0.85f))
                .navigationBarsPadding()
                .padding(horizontal = 16.dp, vertical = 8.dp),
            horizontalAlignment = Alignment.CenterHorizontally
        ) {
            // Sensitometric Ansel Adams Zone System Live Bar
            ZoneSystemBar(
                telemetry = state.cameraState.zoneSystemTelemetry,
                meteringMode = state.cameraState.meteringMode,
                onCycleMeteringMode = { viewModel.cycleMeteringMode() },
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(bottom = 8.dp)
            )

            // Discrete Prime Selector
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(bottom = 8.dp),
                horizontalArrangement = Arrangement.Center
            ) {
                state.cameraState.availablePrimes.forEach { prime ->
                    val isSelected = state.cameraState.activePrime.id == prime.id
                    Text(
                        text = prime.displayLabel,
                        color = if (isSelected) AccentAmber else TextSecondary,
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
                uiRotationAngle = uiRotationAngle,
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 8.dp, vertical = 2.dp)
            )

            // Shutter Trigger & Review Row
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceAround,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Box(
                    modifier = Modifier
                        .size(52.dp)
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

                TactileShutterButton(
                    isCapturing = state.cameraState.isCapturing,
                    onClick = { viewModel.triggerShutter() },
                    size = 80.dp
                )

                Box(
                    modifier = Modifier
                        .size(52.dp)
                        .clip(RoundedCornerShape(8.dp))
                        .background(SurfaceDark)
                        .border(1.dp, Color(0xFF333333), RoundedCornerShape(8.dp))
                        .clickable { viewModel.toggleAeAfLock() },
                    contentAlignment = Alignment.Center
                ) {
                    val isLocked = state.cameraState.isAeLocked || state.cameraState.isAfLocked
                    Text(
                        text = if (isLocked) "LOCKED" else "LOCK",
                        color = if (isLocked) AccentAmber else TextSecondary,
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
                            emulsion = state.activeEmulsion,
                            pushPullEv = 0.0f,
                            printMedia = state.activePrintMedia,
                            enlargerFilter = EnlargerFilterMode.NEUTRAL_PANCHROMATIC,
                            paperGrade = 0.0f,
                            processDepth = 100.0f,
                            lensCorrection = if (state.activeEdits.lensCorrectionEnabled) 0.35f else 0.0f,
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
                            .padding(top = 56.dp)
                            .border(1.dp, AccentAmber.copy(alpha = 0.6f), RoundedCornerShape(4.dp))
                    ) {
                        Text(
                            text = "100% LOUPE",
                            color = AccentAmber,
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
                        .padding(8.dp)
                        .border(1.dp, Color.White.copy(alpha = 0.18f), RoundedCornerShape(2.dp))
                )

                // Sensitometric Ansel Adams Zone System Live Bar
                ZoneSystemBar(
                    telemetry = state.cameraState.zoneSystemTelemetry,
                    meteringMode = state.cameraState.meteringMode,
                    onCycleMeteringMode = { viewModel.cycleMeteringMode() },
                    modifier = Modifier
                        .align(Alignment.BottomCenter)
                        .fillMaxWidth(0.92f)
                        .padding(bottom = 10.dp)
                )
            }

            // Top Status Bar Overlay across the viewfinder
            CameraHeaderBar(
                viewModel = viewModel,
                state = state,
                modifier = Modifier.align(Alignment.TopStart)
            )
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
                        color = if (isSelected) AccentAmber else TextSecondary,
                        fontSize = 11.sp,
                        fontWeight = if (isSelected) FontWeight.Bold else FontWeight.Normal,
                        fontFamily = FontFamily.Monospace,
                        modifier = Modifier
                            .clip(RoundedCornerShape(4.dp))
                            .background(if (isSelected) Color(0xFF2A2A2A) else Color.Transparent)
                            .clickable { viewModel.setPrime(prime) }
                            .padding(horizontal = 4.dp, vertical = 6.dp)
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
                    .padding(vertical = 4.dp)
            )

            // Shutter Trigger & Review Section
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceAround,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Box(
                    modifier = Modifier
                        .size(44.dp)
                        .clip(RoundedCornerShape(8.dp))
                        .background(SurfaceDark)
                        .border(1.dp, Color(0xFF333333), RoundedCornerShape(8.dp))
                        .clickable { viewModel.setAppMode(AppMode.EDIT) },
                    contentAlignment = Alignment.Center
                ) {
                    Text(
                        text = "EDIT",
                        color = TextSecondary,
                        fontSize = 10.sp,
                        fontWeight = FontWeight.Bold,
                        fontFamily = FontFamily.Monospace
                    )
                }

                TactileShutterButton(
                    isCapturing = state.cameraState.isCapturing,
                    onClick = { viewModel.triggerShutter() },
                    size = 72.dp
                )

                Box(
                    modifier = Modifier
                        .size(44.dp)
                        .clip(RoundedCornerShape(8.dp))
                        .background(SurfaceDark)
                        .border(1.dp, Color(0xFF333333), RoundedCornerShape(8.dp))
                        .clickable { viewModel.toggleAeAfLock() },
                    contentAlignment = Alignment.Center
                ) {
                    val isLocked = state.cameraState.isAeLocked || state.cameraState.isAfLocked
                    Text(
                        text = if (isLocked) "LOCKED" else "LOCK",
                        color = if (isLocked) AccentAmber else TextSecondary,
                        fontSize = 9.sp,
                        fontWeight = FontWeight.Bold,
                        fontFamily = FontFamily.Monospace
                    )
                }
            }
        }
    }
}
