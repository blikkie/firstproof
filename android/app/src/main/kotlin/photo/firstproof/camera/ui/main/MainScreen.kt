package photo.firstproof.camera.ui.main

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalHapticFeedback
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
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import java.util.Locale
import kotlin.math.roundToInt
import photo.firstproof.camera.core.capture.CameraService
import uniffi.firstproof_engine.EmulsionArchetype
import uniffi.firstproof_engine.PrintMediaMode
import uniffi.firstproof_engine.RemjetBackingMode

private val DarkBackground = Color(0xFF121212)
private val SurfaceDark = Color(0xFF1E1E1E)
private val AccentAmber = Color(0xFFFFB300)
private val TextPrimary = Color(0xFFEDEDED)
private val TextSecondary = Color(0xFFA0A0A0)

data class FilmStockChoice(
    val archetype: EmulsionArchetype,
    val remjet: RemjetBackingMode,
    val displayName: String
)

private val FilmStockChoices = listOf(
    FilmStockChoice(EmulsionArchetype.NONE, RemjetBackingMode.INTACT, "None"),
    FilmStockChoice(EmulsionArchetype.ROCHESTER_PORTRAIT400, RemjetBackingMode.INTACT, "Rochester Portrait 400"),
    FilmStockChoice(EmulsionArchetype.ASHIGARA_CHROME50, RemjetBackingMode.INTACT, "Ashigara Chrome 50"),
    FilmStockChoice(EmulsionArchetype.ROCHESTER_K14_CHROME64, RemjetBackingMode.INTACT, "Rochester K14 Chrome 64"),
    FilmStockChoice(EmulsionArchetype.ROCHESTER_CINEMA500, RemjetBackingMode.INTACT, "Rochester Cinema 500"),
    FilmStockChoice(EmulsionArchetype.ROCHESTER_CINEMA500, RemjetBackingMode.STRIPPED, "Rochester Cinema 500 (with halation)"),
    FilmStockChoice(EmulsionArchetype.ROCHESTER_DAYLIGHT200, RemjetBackingMode.INTACT, "Rochester Daylight 200"),
    FilmStockChoice(EmulsionArchetype.MOBBERLEY_SILVER400, RemjetBackingMode.INTACT, "Mobberley Silver 400"),
    FilmStockChoice(EmulsionArchetype.CAMBRIDGE_DIFFUSION100, RemjetBackingMode.INTACT, "Cambridge Diffusion 100"),
    FilmStockChoice(EmulsionArchetype.LEVERKUSEN_PORTRAIT160, RemjetBackingMode.INTACT, "Leverkusen Portrait 160"),
    FilmStockChoice(EmulsionArchetype.ASHIGARA_PORTRAIT400, RemjetBackingMode.INTACT, "Ashigara Portrait 400"),
    FilmStockChoice(EmulsionArchetype.LIGURIA_CINEMA80, RemjetBackingMode.INTACT, "Liguria Cinema 80"),
    FilmStockChoice(EmulsionArchetype.BAODING_SILVER100, RemjetBackingMode.INTACT, "Baoding Silver 100")
)

@Composable
fun MainScreen(
    viewModel: MainScreenViewModel,
    modifier: Modifier = Modifier
) {
    val state by viewModel.uiState.collectAsStateWithLifecycle()

    Surface(
        modifier = modifier.fillMaxSize(),
        color = DarkBackground
    ) {
        when (state.appMode) {
            AppMode.CAMERA -> CameraView(viewModel = viewModel, state = state)
            AppMode.EDIT -> EditView(viewModel = viewModel, state = state)
        }

        if (state.isFilmDrawerOpen) {
            FilmStockBottomSheet(
                currentStock = state.activeEmulsion,
                currentRemjet = state.remjetBacking,
                onSelectStock = { stock, remjet -> viewModel.setEmulsion(stock, remjet) },
                onDismiss = { viewModel.setFilmDrawerOpen(false) }
            )
        }

        if (state.isPrintDrawerOpen) {
            PrintMediaBottomSheet(
                currentMedia = state.activePrintMedia,
                onSelectMedia = { viewModel.setPrintMedia(it) },
                onDismiss = { viewModel.setPrintDrawerOpen(false) }
            )
        }
    }
}

@Composable
private fun CameraView(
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
private fun CameraHeaderBar(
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

@Composable
private fun FocusAndFaceOverlay(
    focusPoint: CameraService.FocusPoint?,
    faces: List<CameraService.DetectedFace>,
    modifier: Modifier = Modifier
) {
    val infiniteTransition = rememberInfiniteTransition(label = "focusPulseTransition")
    val pulseAlpha by infiniteTransition.animateFloat(
        initialValue = 0.45f,
        targetValue = 0.95f,
        animationSpec = infiniteRepeatable(
            animation = tween(durationMillis = 450, easing = LinearEasing),
            repeatMode = RepeatMode.Reverse
        ),
        label = "pulseAlpha"
    )

    Canvas(modifier = modifier) {
        val w = size.width
        val h = size.height
        if (w <= 0f || h <= 0f) return@Canvas

        // 1. Draw subtle corner brackets around detected faces
        faces.forEach { face ->
            val left = face.bounds.left * w
            val top = face.bounds.top * h
            val right = face.bounds.right * w
            val bottom = face.bounds.bottom * h

            val faceW = right - left
            val faceH = bottom - top
            if (faceW > 10f && faceH > 10f) {
                val armLength = (minOf(faceW, faceH) * 0.22f).coerceIn(8f, 24f)
                val strokeWidth = 1.5.dp.toPx()
                val faceColor = Color.White.copy(alpha = 0.45f)

                // Top-Left corner
                drawLine(faceColor, Offset(left, top), Offset(left + armLength, top), strokeWidth)
                drawLine(faceColor, Offset(left, top), Offset(left, top + armLength), strokeWidth)

                // Top-Right corner
                drawLine(faceColor, Offset(right, top), Offset(right - armLength, top), strokeWidth)
                drawLine(faceColor, Offset(right, top), Offset(right, top + armLength), strokeWidth)

                // Bottom-Left corner
                drawLine(faceColor, Offset(left, bottom), Offset(left + armLength, bottom), strokeWidth)
                drawLine(faceColor, Offset(left, bottom), Offset(left, bottom - armLength), strokeWidth)

                // Bottom-Right corner
                drawLine(faceColor, Offset(right, bottom), Offset(right - armLength, bottom), strokeWidth)
                drawLine(faceColor, Offset(right, bottom), Offset(right, bottom - armLength), strokeWidth)
            }
        }

        // 2. Draw manual Tap-to-Focus reticle
        if (focusPoint != null) {
            val cx = focusPoint.normalizedX * w
            val cy = focusPoint.normalizedY * h

            val boxSize = 56.dp.toPx()
            val halfBox = boxSize / 2f
            val arm = 12.dp.toPx()
            val strokeWidth = 2.dp.toPx()

            val left = (cx - halfBox).coerceIn(4f, (w - boxSize - 4f).coerceAtLeast(4f))
            val right = left + boxSize
            val top = (cy - halfBox).coerceIn(4f, (h - boxSize - 4f).coerceAtLeast(4f))
            val bottom = top + boxSize

            val (reticleColor, reticleAlpha) = when (focusPoint.state) {
                CameraService.FocusState.SCANNING -> Pair(Color.White, pulseAlpha)
                CameraService.FocusState.FOCUSED -> Pair(AccentAmber, 1.0f)
                CameraService.FocusState.UNFOCUSED -> Pair(Color(0xFFE57373), 0.9f)
                CameraService.FocusState.IDLE -> Pair(Color.White, 0.6f)
            }
            val finalColor = reticleColor.copy(alpha = reticleAlpha)

            // Top-Left corner
            drawLine(finalColor, Offset(left, top), Offset(left + arm, top), strokeWidth)
            drawLine(finalColor, Offset(left, top), Offset(left, top + arm), strokeWidth)

            // Top-Right corner
            drawLine(finalColor, Offset(right, top), Offset(right - arm, top), strokeWidth)
            drawLine(finalColor, Offset(right, top), Offset(right, top + arm), strokeWidth)

            // Bottom-Left corner
            drawLine(finalColor, Offset(left, bottom), Offset(left + arm, bottom), strokeWidth)
            drawLine(finalColor, Offset(left, bottom), Offset(left, bottom - arm), strokeWidth)

            // Bottom-Right corner
            drawLine(finalColor, Offset(right, bottom), Offset(right - arm, bottom), strokeWidth)
            drawLine(finalColor, Offset(right, bottom), Offset(right, bottom - arm), strokeWidth)

            // Center crosshair tick marks (minimal rangefinder style)
            val tick = 4.dp.toPx()
            val centerGap = 3.dp.toPx()
            val centerX = (left + right) / 2f
            val centerY = (top + bottom) / 2f
            drawLine(finalColor, Offset(centerX - centerGap - tick, centerY), Offset(centerX - centerGap, centerY), strokeWidth)
            drawLine(finalColor, Offset(centerX + centerGap, centerY), Offset(centerX + centerGap + tick, centerY), strokeWidth)
            drawLine(finalColor, Offset(centerX, centerY - centerGap - tick), Offset(centerX, centerY - centerGap), strokeWidth)
            drawLine(finalColor, Offset(centerX, centerY + centerGap), Offset(centerX, centerY + centerGap + tick), strokeWidth)
        }
    }
}

@Composable
private fun PortraitCameraLayout(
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
                    photo.firstproof.camera.core.viewfinder.AgxViewfinderSurfaceView(ctx) { surface, st ->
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
                        enlargerFilter = uniffi.firstproof_engine.EnlargerFilterMode.NEUTRAL_PANCHROMATIC,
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
                .background(Color.Black.copy(alpha = 0.75f))
                .navigationBarsPadding()
                .padding(horizontal = 16.dp, vertical = 12.dp),
            horizontalAlignment = Alignment.CenterHorizontally
        ) {
            // Discrete Prime Selector
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(bottom = 12.dp),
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
private fun LandscapeCameraLayout(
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
                        photo.firstproof.camera.core.viewfinder.AgxViewfinderSurfaceView(ctx) { surface, st ->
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
                            enlargerFilter = uniffi.firstproof_engine.EnlargerFilterMode.NEUTRAL_PANCHROMATIC,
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

/**
 * Mechanical rangefinder shutter button with an integrated processing ring.
 *
 * In neutral state:
 *   - Pristine white mechanical boundary ring with classic amber release button.
 *
 * In capturing / processing state:
 *   - Subtle spinning progress ring indicator in [AccentAmber] around the inner release core,
 *     giving responsive tactile feedback that exposure capture or sensor DNG pipeline
 *     is processing, without obscuring or cluttering the camera composition.
 */
@Composable
private fun TactileShutterButton(
    isCapturing: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    size: Dp = 80.dp
) {
    Box(
        modifier = modifier
            .size(size)
            .border(3.dp, Color.White, CircleShape)
            .padding(4.dp),
        contentAlignment = Alignment.Center
    ) {
        if (isCapturing) {
            CircularProgressIndicator(
                modifier = Modifier.fillMaxSize(),
                color = AccentAmber,
                strokeWidth = 3.dp,
                trackColor = Color.White.copy(alpha = 0.15f)
            )
        }

        Box(
            modifier = Modifier
                .fillMaxSize(if (isCapturing) 0.72f else 0.88f)
                .clip(CircleShape)
                .background(if (isCapturing) AccentAmber.copy(alpha = 0.5f) else AccentAmber)
                .clickable(enabled = !isCapturing) { onClick() }
        )
    }
}

@Composable
private fun ProControlDeck(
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
                CameraService.formatShutterSpeed(cam.manualExposureTimeNanos)
            } else {
                CameraService.formatShutterSpeed(cam.lastMeasuredExposureTimeNanos)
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
                "MF ${CameraService.formatFocusDistance(cam.manualFocusDistanceDiopters)}"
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
                val closestIdx = CameraService.ShutterSpeeds.indices.minByOrNull {
                    kotlin.math.abs(CameraService.ShutterSpeeds[it].first - targetNanos)
                } ?: 0
                val scrollIndex = maxOf(0, closestIdx + 1 - 2)
                shutterListState.scrollToItem(scrollIndex)
            } else if (state.activeProTab == ProControlTab.ISO) {
                val targetIso = if (cam.isManualIso) cam.manualIso else cam.lastMeasuredIso
                val closestIdx = CameraService.IsoLadder.indices.minByOrNull {
                    kotlin.math.abs(CameraService.IsoLadder[it] - targetIso)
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

                        items(CameraService.ShutterSpeeds.size) { idx ->
                            val (nanos, label) = CameraService.ShutterSpeeds[idx]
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

                        items(CameraService.IsoLadder.size) { idx ->
                            val iso = CameraService.IsoLadder[idx]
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
                                text = CameraService.formatFocusDistance(cam.manualFocusDistanceDiopters),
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
                            val miredPos = CameraService.kelvinToMiredNorm(cam.manualKelvin.toDouble())
                            Slider(
                                value = miredPos,
                                onValueChange = { norm ->
                                    val kelvin = CameraService.miredNormToKelvin(norm)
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

@Composable
private fun ProTabPill(
    title: String,
    isSelected: Boolean,
    isManualOverride: Boolean,
    uiRotationAngle: Float = 0f,
    onClick: () -> Unit
) {
    Box(
        modifier = Modifier
            .clip(RoundedCornerShape(6.dp))
            .background(if (isSelected) Color(0xFF2E2E2E) else SurfaceDark)
            .border(
                width = 1.dp,
                color = if (isSelected) AccentAmber else if (isManualOverride) AccentAmber.copy(alpha = 0.5f) else Color(0xFF333333),
                shape = RoundedCornerShape(6.dp)
            )
            .clickable(onClick = onClick)
            .padding(horizontal = 8.dp, vertical = 5.dp),
        contentAlignment = Alignment.Center
    ) {
        Text(
            text = title,
            color = if (isSelected || isManualOverride) AccentAmber else TextSecondary,
            fontSize = 10.sp,
            fontWeight = if (isSelected || isManualOverride) FontWeight.Bold else FontWeight.Normal,
            fontFamily = FontFamily.Monospace,
            modifier = Modifier.rotate(uiRotationAngle)
        )
    }
}

@Composable
private fun ProDialChip(
    label: String,
    isSelected: Boolean,
    uiRotationAngle: Float = 0f,
    onClick: () -> Unit
) {
    Box(
        modifier = Modifier
            .clip(RoundedCornerShape(6.dp))
            .background(if (isSelected) AccentAmber else Color(0xFF262626))
            .clickable(onClick = onClick)
            .padding(horizontal = 9.dp, vertical = 6.dp),
        contentAlignment = Alignment.Center
    ) {
        Text(
            text = label,
            color = if (isSelected) Color.Black else TextPrimary,
            fontSize = 11.sp,
            fontWeight = if (isSelected) FontWeight.Bold else FontWeight.Normal,
            fontFamily = FontFamily.Monospace,
            modifier = Modifier.rotate(uiRotationAngle)
        )
    }
}

@Composable
private fun EditView(
    viewModel: MainScreenViewModel,
    state: AppUiState
) {
    BoxWithConstraints(modifier = Modifier.fillMaxSize()) {
        val isLandscape = maxWidth > maxHeight
        if (isLandscape) {
            LandscapeEditLayout(viewModel, state)
        } else {
            PortraitEditLayout(viewModel, state)
        }
    }
}

@Composable
private fun PortraitEditLayout(
    viewModel: MainScreenViewModel,
    state: AppUiState
) {
    Column(modifier = Modifier.fillMaxSize()) {
        // Top Inspector Header
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .background(SurfaceDark)
                .statusBarsPadding()
                .padding(horizontal = 16.dp, vertical = 12.dp),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically
        ) {
            Text(
                text = "DARKROOM INSPECTOR",
                color = AccentAmber,
                fontSize = 13.sp,
                fontWeight = FontWeight.Bold,
                fontFamily = FontFamily.Monospace
            )
            TextButton(onClick = { viewModel.setAppMode(AppMode.CAMERA) }) {
                Text("CAMERA", color = Color.White, fontFamily = FontFamily.Monospace)
            }
        }

        // Top 52% Photo Canvas
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .fillMaxHeight(0.52f)
                .background(Color.Black),
            contentAlignment = Alignment.Center
        ) {
            Column(horizontalAlignment = Alignment.CenterHorizontally) {
                Text(
                    text = state.lastCapture?.let { it.dngFile.name } ?: "NO CAPTURE LOADED",
                    color = Color.White,
                    fontSize = 14.sp,
                    fontWeight = FontWeight.Bold,
                    fontFamily = FontFamily.Monospace
                )
                Spacer(modifier = Modifier.height(4.dp))
                Text(
                    text = "Active Emulsion: ${getEmulsionDisplayName(state.activeEmulsion, state.remjetBacking)}",
                    color = AccentAmber,
                    fontSize = 12.sp,
                    fontFamily = FontFamily.Monospace
                )
                Text(
                    text = "Print Substrate: ${getPrintMediaDisplayName(state.activePrintMedia)}",
                    color = TextSecondary,
                    fontSize = 11.sp,
                    fontFamily = FontFamily.Monospace
                )
            }
        }

        // Categorized Tool Ribbon
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .background(SurfaceDark)
                .horizontalScroll(rememberScrollState())
                .padding(horizontal = 8.dp, vertical = 6.dp)
        ) {
            EditCategory.entries.forEach { cat ->
                val isSelected = state.editCategory == cat
                Text(
                    text = cat.label,
                    color = if (isSelected) AccentAmber else TextSecondary,
                    fontSize = 12.sp,
                    fontWeight = if (isSelected) FontWeight.Bold else FontWeight.Normal,
                    fontFamily = FontFamily.Monospace,
                    modifier = Modifier
                        .padding(horizontal = 6.dp)
                        .clip(RoundedCornerShape(6.dp))
                        .background(if (isSelected) Color(0xFF2C2C2C) else Color.Transparent)
                        .clickable { viewModel.setEditCategory(cat) }
                        .padding(horizontal = 14.dp, vertical = 8.dp)
                )
            }
        }

        // Focused Category Control Deck
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .weight(1f)
                .background(DarkBackground)
                .padding(16.dp)
        ) {
            when (state.editCategory) {
                EditCategory.FILM -> FilmCategoryDeck(viewModel = viewModel, state = state)
                EditCategory.PRINT -> PrintCategoryDeck(viewModel = viewModel, state = state)
                EditCategory.TONE -> ToneCategoryDeck(viewModel = viewModel, state = state)
                EditCategory.COLOR -> ColorCategoryDeck(viewModel = viewModel, state = state)
                EditCategory.OPTICS -> OpticsCategoryDeck(viewModel = viewModel, state = state)
                EditCategory.CROP -> CropCategoryDeck(viewModel = viewModel, state = state)
            }
        }
    }
}

@Composable
private fun LandscapeEditLayout(
    viewModel: MainScreenViewModel,
    state: AppUiState
) {
    Row(modifier = Modifier.fillMaxSize()) {
        // Left 50% Photo Canvas
        Column(
            modifier = Modifier
                .weight(1f)
                .fillMaxHeight()
                .background(Color.Black)
        ) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .background(SurfaceDark)
                    .statusBarsPadding()
                    .padding(horizontal = 16.dp, vertical = 8.dp),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Text(
                    text = "DARKROOM INSPECTOR",
                    color = AccentAmber,
                    fontSize = 12.sp,
                    fontWeight = FontWeight.Bold,
                    fontFamily = FontFamily.Monospace
                )
                TextButton(onClick = { viewModel.setAppMode(AppMode.CAMERA) }) {
                    Text("CAMERA", color = Color.White, fontSize = 11.sp, fontFamily = FontFamily.Monospace)
                }
            }

            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .weight(1f),
                contentAlignment = Alignment.Center
            ) {
                Column(horizontalAlignment = Alignment.CenterHorizontally) {
                    Text(
                        text = state.lastCapture?.let { it.dngFile.name } ?: "NO CAPTURE LOADED",
                        color = Color.White,
                        fontSize = 13.sp,
                        fontWeight = FontWeight.Bold,
                        fontFamily = FontFamily.Monospace
                    )
                    Spacer(modifier = Modifier.height(4.dp))
                    Text(
                        text = "Emulsion: ${getEmulsionDisplayName(state.activeEmulsion, state.remjetBacking)}",
                        color = AccentAmber,
                        fontSize = 11.sp,
                        fontFamily = FontFamily.Monospace
                    )
                    Text(
                        text = "Print: ${getPrintMediaDisplayName(state.activePrintMedia)}",
                        color = TextSecondary,
                        fontSize = 10.sp,
                        fontFamily = FontFamily.Monospace
                    )
                }
            }
        }

        // Right 50% Controls
        Column(
            modifier = Modifier
                .weight(1f)
                .fillMaxHeight()
                .background(DarkBackground)
                .navigationBarsPadding()
        ) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .background(SurfaceDark)
                    .horizontalScroll(rememberScrollState())
                    .padding(horizontal = 8.dp, vertical = 6.dp)
            ) {
                EditCategory.entries.forEach { cat ->
                    val isSelected = state.editCategory == cat
                    Text(
                        text = cat.label,
                        color = if (isSelected) AccentAmber else TextSecondary,
                        fontSize = 11.sp,
                        fontWeight = if (isSelected) FontWeight.Bold else FontWeight.Normal,
                        fontFamily = FontFamily.Monospace,
                        modifier = Modifier
                            .padding(horizontal = 4.dp)
                            .clip(RoundedCornerShape(6.dp))
                            .background(if (isSelected) Color(0xFF2C2C2C) else Color.Transparent)
                            .clickable { viewModel.setEditCategory(cat) }
                            .padding(horizontal = 10.dp, vertical = 6.dp)
                    )
                }
            }

            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .weight(1f)
                    .padding(14.dp)
            ) {
                when (state.editCategory) {
                    EditCategory.FILM -> FilmCategoryDeck(viewModel = viewModel, state = state)
                    EditCategory.PRINT -> PrintCategoryDeck(viewModel = viewModel, state = state)
                    EditCategory.TONE -> ToneCategoryDeck(viewModel = viewModel, state = state)
                    EditCategory.COLOR -> ColorCategoryDeck(viewModel = viewModel, state = state)
                    EditCategory.OPTICS -> OpticsCategoryDeck(viewModel = viewModel, state = state)
                    EditCategory.CROP -> CropCategoryDeck(viewModel = viewModel, state = state)
                }
            }
        }
    }
}

@Composable
private fun FilmCategoryDeck(viewModel: MainScreenViewModel, state: AppUiState) {
    Column(modifier = Modifier.verticalScroll(rememberScrollState())) {
        Text("EMULSION ARCHETYPE", color = TextSecondary, fontSize = 11.sp, fontFamily = FontFamily.Monospace)
        Spacer(modifier = Modifier.height(8.dp))
        Row(modifier = Modifier.horizontalScroll(rememberScrollState())) {
            FilmStockChoices.take(8).forEach { choice ->
                val isSelected = state.activeEmulsion == choice.archetype && state.remjetBacking == choice.remjet
                Text(
                    text = choice.displayName,
                    color = if (isSelected) AccentAmber else TextSecondary,
                    fontSize = 11.sp,
                    fontFamily = FontFamily.Monospace,
                    modifier = Modifier
                        .padding(end = 6.dp)
                        .clip(RoundedCornerShape(6.dp))
                        .background(if (isSelected) Color(0xFF333333) else SurfaceDark)
                        .clickable { viewModel.setEmulsion(choice.archetype, choice.remjet) }
                        .padding(horizontal = 10.dp, vertical = 8.dp)
                )
            }
        }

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
    }
}

@Composable
private fun PrintCategoryDeck(viewModel: MainScreenViewModel, state: AppUiState) {
    Column(modifier = Modifier.verticalScroll(rememberScrollState())) {
        Text("PRINT MEDIA SUBSTRATE", color = TextSecondary, fontSize = 11.sp, fontFamily = FontFamily.Monospace)
        Spacer(modifier = Modifier.height(8.dp))
        Row(modifier = Modifier.horizontalScroll(rememberScrollState())) {
            PrintMediaMode.entries.forEach { media ->
                val isSelected = state.activePrintMedia == media
                Text(
                    text = getPrintMediaDisplayName(media),
                    color = if (isSelected) AccentAmber else TextSecondary,
                    fontSize = 11.sp,
                    fontFamily = FontFamily.Monospace,
                    modifier = Modifier
                        .padding(end = 6.dp)
                        .clip(RoundedCornerShape(6.dp))
                        .background(if (isSelected) Color(0xFF333333) else SurfaceDark)
                        .clickable { viewModel.setPrintMedia(media) }
                        .padding(horizontal = 10.dp, vertical = 8.dp)
                )
            }
        }
    }
}

@Composable
private fun ToneCategoryDeck(viewModel: MainScreenViewModel, state: AppUiState) {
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
private fun ColorCategoryDeck(viewModel: MainScreenViewModel, state: AppUiState) {
    Column(modifier = Modifier.verticalScroll(rememberScrollState())) {
        TemperatureSliderRow("TEMPERATURE", state.activeEdits.temperature) { viewModel.updateTemperature(it) }
        SliderRow("TINT", state.activeEdits.tint, -200.0f..200.0f, unit = "", precision = 0) { viewModel.updateTint(it) }
        SliderRow("VIBRANCE", state.activeEdits.vibrance, -100.0f..100.0f, unit = "", precision = 0) { viewModel.updateVibrance(it) }
        SliderRow("SATURATION", state.activeEdits.saturation, -100.0f..100.0f, unit = "", precision = 0) { viewModel.updateSaturation(it) }
    }
}

@Composable
private fun OpticsCategoryDeck(viewModel: MainScreenViewModel, state: AppUiState) {
    Column(modifier = Modifier.verticalScroll(rememberScrollState())) {
        Text("OPTICS & GEOMETRY", color = TextSecondary, fontSize = 11.sp, fontFamily = FontFamily.Monospace)
        Spacer(modifier = Modifier.height(12.dp))

        val isEnabled = state.activeEdits.lensCorrectionEnabled
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(8.dp))
                .background(SurfaceDark)
                .clickable { viewModel.toggleLensCorrection() }
                .padding(horizontal = 14.dp, vertical = 14.dp),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically
        ) {
            Column(modifier = Modifier.weight(1f)) {
                Text(
                    text = "Anamorphic Edge De-Squeeze",
                    color = Color.White,
                    fontSize = 13.sp,
                    fontWeight = FontWeight.Bold,
                    fontFamily = FontFamily.Monospace
                )
                Spacer(modifier = Modifier.height(4.dp))
                Text(
                    text = if (isEnabled) "Active: Compresses perimeter wide-angle elongation so subjects at the edge maintain natural proportions."
                           else "Bypass: Pure rectilinear raw optical projection.",
                    color = TextSecondary,
                    fontSize = 11.sp
                )
            }
            Text(
                text = if (isEnabled) "ON" else "OFF",
                color = if (isEnabled) AccentAmber else Color.Gray,
                fontSize = 12.sp,
                fontWeight = FontWeight.Bold,
                fontFamily = FontFamily.Monospace,
                modifier = Modifier
                    .padding(start = 12.dp)
                    .clip(RoundedCornerShape(4.dp))
                    .background(if (isEnabled) Color(0xFF333333) else Color(0xFF222222))
                    .padding(horizontal = 10.dp, vertical = 6.dp)
            )
        }
    }
}

@Composable
private fun CropCategoryDeck(viewModel: MainScreenViewModel, state: AppUiState) {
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

@Composable
private fun SliderRow(
    label: String,
    value: Float,
    range: ClosedFloatingPointRange<Float>,
    unit: String = "",
    precision: Int = 2,
    onValueChange: (Float) -> Unit
) {
    Column(modifier = Modifier.padding(vertical = 4.dp)) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween
        ) {
            Text(label, color = TextSecondary, fontSize = 11.sp, fontFamily = FontFamily.Monospace)
            val formatted = if (precision == 0) {
                "${if (value > 0f) "+" else ""}${value.roundToInt()}$unit"
            } else {
                "${if (value > 0f && unit == " EV") "+" else ""}${String.format(Locale.US, "%.${precision}f", value)}$unit"
            }
            Text(formatted, color = AccentAmber, fontSize = 11.sp, fontFamily = FontFamily.Monospace)
        }
        Slider(
            value = value,
            onValueChange = {
                val quantized = if (precision == 0) {
                    it.roundToInt().toFloat()
                } else if (precision == 1) {
                    (it * 10f).roundToInt() / 10f
                } else {
                    (it * 20f).roundToInt() / 20f
                }
                onValueChange(quantized)
            },
            valueRange = range,
            colors = SliderDefaults.colors(thumbColor = AccentAmber, activeTrackColor = AccentAmber)
        )
    }
}

@Composable
private fun TemperatureSliderRow(
    label: String,
    kelvin: Float,
    onValueChange: (Float) -> Unit
) {
    val miredPos = CameraService.kelvinToMiredNorm(kelvin.toDouble())
    Column(modifier = Modifier.padding(vertical = 4.dp)) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween
        ) {
            Text(label, color = TextSecondary, fontSize = 11.sp, fontFamily = FontFamily.Monospace)
            Text("${kelvin.toInt()} K", color = AccentAmber, fontSize = 11.sp, fontFamily = FontFamily.Monospace)
        }
        Slider(
            value = miredPos,
            onValueChange = { norm ->
                val newK = CameraService.miredNormToKelvin(norm).toFloat()
                onValueChange(newK)
            },
            valueRange = 0.0f..1.0f,
            colors = SliderDefaults.colors(thumbColor = AccentAmber, activeTrackColor = AccentAmber)
        )
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun FilmStockBottomSheet(
    currentStock: EmulsionArchetype,
    currentRemjet: RemjetBackingMode,
    onSelectStock: (EmulsionArchetype, RemjetBackingMode) -> Unit,
    onDismiss: () -> Unit
) {
    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = rememberModalBottomSheetState(),
        containerColor = SurfaceDark
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 24.dp, vertical = 16.dp)
                .verticalScroll(rememberScrollState())
        ) {
            Text(
                text = "LOADED FILM STOCK",
                color = AccentAmber,
                fontSize = 14.sp,
                fontWeight = FontWeight.Bold,
                fontFamily = FontFamily.Monospace
            )
            Spacer(modifier = Modifier.height(16.dp))

            FilmStockChoices.forEach { choice ->
                val isSelected = choice.archetype == currentStock && choice.remjet == currentRemjet
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(vertical = 2.dp)
                        .clip(RoundedCornerShape(8.dp))
                        .background(if (isSelected) Color(0xFF2C2C2C) else Color.Transparent)
                        .clickable { onSelectStock(choice.archetype, choice.remjet) }
                        .padding(horizontal = 12.dp, vertical = 12.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Text(
                        text = choice.displayName,
                        color = if (isSelected) AccentAmber else Color.White,
                        fontSize = 13.sp,
                        fontWeight = if (isSelected) FontWeight.Bold else FontWeight.Normal,
                        fontFamily = FontFamily.Monospace
                    )
                    if (isSelected) {
                        Text("ACTIVE", color = AccentAmber, fontSize = 10.sp, fontWeight = FontWeight.Bold)
                    }
                }
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun PrintMediaBottomSheet(
    currentMedia: PrintMediaMode,
    onSelectMedia: (PrintMediaMode) -> Unit,
    onDismiss: () -> Unit
) {
    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = rememberModalBottomSheetState(),
        containerColor = SurfaceDark
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 24.dp, vertical = 16.dp)
                .verticalScroll(rememberScrollState())
        ) {
            Text(
                text = "FINE-ART PRINT SUBSTRATE",
                color = AccentAmber,
                fontSize = 14.sp,
                fontWeight = FontWeight.Bold,
                fontFamily = FontFamily.Monospace
            )
            Spacer(modifier = Modifier.height(16.dp))

            PrintMediaMode.entries.forEach { media ->
                val isSelected = media == currentMedia
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(8.dp))
                        .background(if (isSelected) Color(0xFF2C2C2C) else Color.Transparent)
                        .clickable { onSelectMedia(media) }
                        .padding(horizontal = 12.dp, vertical = 12.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Text(
                        text = getPrintMediaDisplayName(media),
                        color = if (isSelected) AccentAmber else Color.White,
                        fontSize = 13.sp,
                        fontWeight = if (isSelected) FontWeight.Bold else FontWeight.Normal,
                        fontFamily = FontFamily.Monospace
                    )
                    if (isSelected) {
                        Text("ACTIVE", color = AccentAmber, fontSize = 10.sp, fontWeight = FontWeight.Bold)
                    }
                }
            }
        }
    }
}

private fun getEmulsionDisplayName(stock: EmulsionArchetype, remjet: RemjetBackingMode = RemjetBackingMode.INTACT): String {
    if (stock == EmulsionArchetype.ROCHESTER_CINEMA500 && remjet == RemjetBackingMode.STRIPPED) {
        return "Rochester Cinema 500 (with halation)"
    }
    return when (stock) {
        EmulsionArchetype.NONE -> "None"
        EmulsionArchetype.ROCHESTER_PORTRAIT400 -> "Rochester Portrait 400"
        EmulsionArchetype.ASHIGARA_CHROME50 -> "Ashigara Chrome 50"
        EmulsionArchetype.ROCHESTER_K14_CHROME64 -> "Rochester K14 Chrome 64"
        EmulsionArchetype.ROCHESTER_CINEMA500 -> "Rochester Cinema 500"
        EmulsionArchetype.ROCHESTER_DAYLIGHT200 -> "Rochester Daylight 200"
        EmulsionArchetype.MOBBERLEY_SILVER400 -> "Mobberley Silver 400"
        EmulsionArchetype.CAMBRIDGE_DIFFUSION100 -> "Cambridge Diffusion 100"
        EmulsionArchetype.LEVERKUSEN_PORTRAIT160 -> "Leverkusen Portrait 160"
        EmulsionArchetype.ASHIGARA_PORTRAIT400 -> "Ashigara Portrait 400"
        EmulsionArchetype.LIGURIA_CINEMA80 -> "Liguria Cinema 80"
        EmulsionArchetype.BAODING_SILVER100 -> "Baoding Silver 100"
    }
}

private fun getPrintMediaDisplayName(media: PrintMediaMode): String = when (media) {
    PrintMediaMode.NONE -> "None"
    PrintMediaMode.CHROMOGENIC_TYPE_C -> "Chromogenic Type-C (RA-4)"
    PrintMediaMode.SILVER_DYE_BLEACH -> "Silver Dye Bleach"
    PrintMediaMode.BARYTA_SILVER_GELATIN -> "Baryta Silver Gelatin"
    PrintMediaMode.WARMTONE_CHLOROBROMIDE -> "Warmtone Chlorobromide"
    PrintMediaMode.PLATINUM_PALLADIUM -> "Platinum / Palladium"
    PrintMediaMode.CYANOTYPE -> "Historic Cyanotype"
    PrintMediaMode.BAMAKO_SILVER_CONTACT -> "Bamako Silver Contact"
}
