package photo.firstproof.camera.ui.main

import android.view.SurfaceHolder
import android.view.SurfaceView
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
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
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import photo.firstproof.camera.core.capture.CameraService
import uniffi.firstproof_engine.EmulsionArchetype
import uniffi.firstproof_engine.PrintMediaMode

private val DarkBackground = Color(0xFF121212)
private val SurfaceDark = Color(0xFF1E1E1E)
private val AccentAmber = Color(0xFFFFB300)
private val TextPrimary = Color(0xFFEDEDED)
private val TextSecondary = Color(0xFFA0A0A0)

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
                onSelectStock = { viewModel.setEmulsion(it) },
                onDismiss = { viewModel.setFilmDrawerOpen(false) }
            )
        }
    }
}

@Composable
private fun CameraView(
    viewModel: MainScreenViewModel,
    state: AppUiState
) {
    Box(modifier = Modifier.fillMaxSize()) {
        // 1. Live Camera SurfaceView
        AndroidView(
            modifier = Modifier.fillMaxSize(),
            factory = { ctx ->
                SurfaceView(ctx).apply {
                    holder.addCallback(object : SurfaceHolder.Callback {
                        override fun surfaceCreated(holder: SurfaceHolder) {
                            viewModel.cameraService.startCamera(holder.surface)
                        }
                        override fun surfaceChanged(holder: SurfaceHolder, format: Int, w: Int, h: Int) {}
                        override fun surfaceDestroyed(holder: SurfaceHolder) {
                            viewModel.cameraService.closeCamera()
                        }
                    })
                }
            }
        )

        // 2. Framing Reticle Overlay
        Box(
            modifier = Modifier
                .fillMaxSize()
                .padding(24.dp)
                .border(1.dp, Color.White.copy(alpha = 0.15f), RoundedCornerShape(4.dp))
        )

        // 3. Top Status & Film Memo Bar
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 16.dp, vertical = 40.dp)
                .align(Alignment.TopCenter),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically
        ) {
            // Tactile Film Box Top Memo Badge
            Row(
                modifier = Modifier
                    .clip(RoundedCornerShape(8.dp))
                    .background(Color(0xFF2B2B2B).copy(alpha = 0.85f))
                    .clickable { viewModel.setFilmDrawerOpen(true) }
                    .padding(horizontal = 10.dp, vertical = 6.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                Text(
                    text = "🎞️ ${getEmulsionDisplayName(state.activeEmulsion)}",
                    color = AccentAmber,
                    fontSize = 12.sp,
                    fontWeight = FontWeight.Bold,
                    fontFamily = FontFamily.Monospace
                )
                Text(
                    text = "  |  ${getPrintMediaDisplayName(state.activePrintMedia)}",
                    color = TextSecondary,
                    fontSize = 11.sp,
                    fontFamily = FontFamily.Monospace
                )
            }

            // Status badges: Mode, AE-L, GPS
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                // Exposure Mode (Auto / M)
                Text(
                    text = if (state.cameraState.exposureMode == CameraService.ExposureMode.AUTO_PROGRAM) "AUTO" else "M",
                    color = if (state.cameraState.exposureMode == CameraService.ExposureMode.AUTO_PROGRAM) AccentAmber else Color.White,
                    fontSize = 11.sp,
                    fontWeight = FontWeight.Bold,
                    fontFamily = FontFamily.Monospace,
                    modifier = Modifier
                        .clip(RoundedCornerShape(4.dp))
                        .background(Color.Black.copy(alpha = 0.6f))
                        .clickable { viewModel.toggleExposureMode() }
                        .padding(horizontal = 6.dp, vertical = 4.dp)
                )

                // AE Lock badge
                if (state.cameraState.isAeLocked) {
                    Text(
                        text = "AE-L",
                        color = Color.Yellow,
                        fontSize = 10.sp,
                        fontWeight = FontWeight.Bold,
                        fontFamily = FontFamily.Monospace,
                        modifier = Modifier
                            .clip(RoundedCornerShape(4.dp))
                            .background(Color.Black.copy(alpha = 0.6f))
                            .clickable { viewModel.toggleAeLock() }
                            .padding(horizontal = 6.dp, vertical = 4.dp)
                    )
                }
            }
        }

        // Status banner if present
        AnimatedVisibility(
            visible = state.statusMessage != null,
            enter = fadeIn(),
            exit = fadeOut(),
            modifier = Modifier
                .align(Alignment.TopCenter)
                .padding(top = 85.dp)
        ) {
            state.statusMessage?.let { msg ->
                Text(
                    text = msg,
                    color = Color.White,
                    fontSize = 11.sp,
                    fontFamily = FontFamily.Monospace,
                    modifier = Modifier
                        .clip(RoundedCornerShape(6.dp))
                        .background(Color.Black.copy(alpha = 0.75f))
                        .padding(horizontal = 12.dp, vertical = 4.dp)
                )
            }
        }

        // 4. Bottom Tactile Control Deck
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .align(Alignment.BottomCenter)
                .background(Color.Black.copy(alpha = 0.7f))
                .padding(horizontal = 16.dp, vertical = 20.dp),
            horizontalAlignment = Alignment.CenterHorizontally
        ) {
            // Discrete Prime Selector
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(bottom = 12.dp),
                horizontalArrangement = Arrangement.Center
            ) {
                CameraService.PrimeMode.entries.forEach { prime ->
                    val isSelected = state.cameraState.activePrime == prime
                    Text(
                        text = prime.displayLabel,
                        color = if (isSelected) AccentAmber else TextSecondary,
                        fontSize = 13.sp,
                        fontWeight = if (isSelected) FontWeight.Bold else FontWeight.Normal,
                        fontFamily = FontFamily.Monospace,
                        modifier = Modifier
                            .padding(horizontal = 8.dp)
                            .clip(RoundedCornerShape(6.dp))
                            .background(if (isSelected) Color(0xFF2A2A2A) else Color.Transparent)
                            .clickable { viewModel.setPrime(prime) }
                            .padding(horizontal = 12.dp, vertical = 6.dp)
                    )
                }
            }

            // Exposure Compensation Thumb Slider (-3.0 to +3.0 EV)
            Row(
                modifier = Modifier
                    .fillMaxWidth(0.85f)
                    .padding(bottom = 8.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                Text(
                    text = "EV ${if (state.cameraState.exposureCompensationEv >= 0) "+" else ""}${String.format("%.1f", state.cameraState.exposureCompensationEv)}",
                    color = AccentAmber,
                    fontSize = 11.sp,
                    fontFamily = FontFamily.Monospace,
                    modifier = Modifier.width(60.dp)
                )
                Slider(
                    value = state.cameraState.exposureCompensationEv,
                    onValueChange = { viewModel.setExposureCompensation(it) },
                    valueRange = -3.0f..3.0f,
                    steps = 11,
                    colors = SliderDefaults.colors(
                        thumbColor = AccentAmber,
                        activeTrackColor = AccentAmber,
                        inactiveTrackColor = Color.DarkGray
                    ),
                    modifier = Modifier.weight(1f)
                )
            }

            // Shutter Trigger & Review Row
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceAround,
                verticalAlignment = Alignment.CenterVertically
            ) {
                // Review badge / Edit mode entry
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
                        fontFamily = FontFamily.Monospace
                    )
                }

                // Mechanical Shutter Release Button
                Box(
                    modifier = Modifier
                        .size(80.dp)
                        .border(3.dp, Color.White, CircleShape)
                        .padding(5.dp)
                        .clip(CircleShape)
                        .background(if (state.cameraState.isCapturing) Color.Red else AccentAmber)
                        .clickable { viewModel.triggerShutter() }
                )

                // Lock toggle
                Box(
                    modifier = Modifier
                        .size(52.dp)
                        .clip(RoundedCornerShape(8.dp))
                        .background(SurfaceDark)
                        .border(1.dp, Color(0xFF333333), RoundedCornerShape(8.dp))
                        .clickable { viewModel.toggleAeLock() },
                    contentAlignment = Alignment.Center
                ) {
                    Text(
                        text = if (state.cameraState.isAeLocked) "LOCKED" else "LOCK",
                        color = if (state.cameraState.isAeLocked) AccentAmber else TextSecondary,
                        fontSize = 10.sp,
                        fontWeight = FontWeight.Bold,
                        fontFamily = FontFamily.Monospace
                    )
                }
            }
        }
    }
}

@Composable
private fun EditView(
    viewModel: MainScreenViewModel,
    state: AppUiState
) {
    Column(modifier = Modifier.fillMaxSize()) {
        // Top Inspector Header
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .background(SurfaceDark)
                .padding(horizontal = 16.dp, vertical = 36.dp),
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

        // Top 55% Photo Canvas
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .fillMaxHeight(0.52f)
                .background(Color.Black),
            contentAlignment = Alignment.Center
        ) {
            Column(horizontalAlignment = Alignment.CenterHorizontally) {
                Text(
                    text = state.lastCapture?.let { "${it.stem}.dng" } ?: "NO CAPTURE LOADED",
                    color = Color.White,
                    fontSize = 14.sp,
                    fontWeight = FontWeight.Bold,
                    fontFamily = FontFamily.Monospace
                )
                Spacer(modifier = Modifier.height(4.dp))
                Text(
                    text = "Active Emulsion: ${getEmulsionDisplayName(state.activeEmulsion)}",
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

        // Bottom Categorized Tool Ribbon: [ Film | Print | Tone | Color | Optics | Crop ]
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
private fun FilmCategoryDeck(viewModel: MainScreenViewModel, state: AppUiState) {
    Column(modifier = Modifier.verticalScroll(rememberScrollState())) {
        Text("EMULSION ARCHETYPE", color = TextSecondary, fontSize = 11.sp, fontFamily = FontFamily.Monospace)
        Spacer(modifier = Modifier.height(8.dp))
        Row(modifier = Modifier.horizontalScroll(rememberScrollState())) {
            EmulsionArchetype.entries.take(8).forEach { stock ->
                val isSelected = state.activeEmulsion == stock
                Text(
                    text = getEmulsionDisplayName(stock),
                    color = if (isSelected) AccentAmber else TextSecondary,
                    fontSize = 11.sp,
                    fontFamily = FontFamily.Monospace,
                    modifier = Modifier
                        .padding(end = 6.dp)
                        .clip(RoundedCornerShape(6.dp))
                        .background(if (isSelected) Color(0xFF333333) else SurfaceDark)
                        .clickable { viewModel.setEmulsion(stock) }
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
        SliderRow("EXPOSURE", state.activeEdits.exposure, -3.0f..3.0f) { viewModel.updateExposure(it) }
        SliderRow("CONTRAST", state.activeEdits.contrast, -1.0f..1.0f) { viewModel.updateContrast(it) }
        SliderRow("HIGHLIGHTS", state.activeEdits.highlights, -1.0f..1.0f) { viewModel.updateHighlights(it) }
        SliderRow("SHADOWS", state.activeEdits.shadows, -1.0f..1.0f) { viewModel.updateShadows(it) }
    }
}

@Composable
private fun ColorCategoryDeck(viewModel: MainScreenViewModel, state: AppUiState) {
    Column(modifier = Modifier.verticalScroll(rememberScrollState())) {
        SliderRow("TEMPERATURE (K)", state.activeEdits.temperature, 2000.0f..10000.0f) { viewModel.updateTemperature(it) }
        SliderRow("TINT", state.activeEdits.tint, -100.0f..100.0f) { viewModel.updateTint(it) }
    }
}

@Composable
private fun OpticsCategoryDeck(viewModel: MainScreenViewModel, state: AppUiState) {
    Column {
        Text("OPTICS & CORRECTIONS", color = TextSecondary, fontSize = 11.sp, fontFamily = FontFamily.Monospace)
        Spacer(modifier = Modifier.height(8.dp))
        Text("Zero-plastic invariant: Lens corrections remain non-destructive in XMP.", color = Color.Gray, fontSize = 11.sp)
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
    onValueChange: (Float) -> Unit
) {
    Column(modifier = Modifier.padding(vertical = 4.dp)) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween
        ) {
            Text(label, color = TextSecondary, fontSize = 11.sp, fontFamily = FontFamily.Monospace)
            Text(String.format("%.2f", value), color = AccentAmber, fontSize = 11.sp, fontFamily = FontFamily.Monospace)
        }
        Slider(
            value = value,
            onValueChange = onValueChange,
            valueRange = range,
            colors = SliderDefaults.colors(thumbColor = AccentAmber, activeTrackColor = AccentAmber)
        )
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun FilmStockBottomSheet(
    currentStock: EmulsionArchetype,
    onSelectStock: (EmulsionArchetype) -> Unit,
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
                .padding(24.dp)
        ) {
            Text(
                text = "LOADED FILM STOCK",
                color = AccentAmber,
                fontSize = 14.sp,
                fontWeight = FontWeight.Bold,
                fontFamily = FontFamily.Monospace
            )
            Spacer(modifier = Modifier.height(16.dp))

            EmulsionArchetype.entries.forEach { stock ->
                val isSelected = stock == currentStock
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(8.dp))
                        .background(if (isSelected) Color(0xFF2C2C2C) else Color.Transparent)
                        .clickable { onSelectStock(stock) }
                        .padding(horizontal = 12.dp, vertical = 12.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Text(
                        text = getEmulsionDisplayName(stock),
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

private fun getEmulsionDisplayName(stock: EmulsionArchetype): String = when (stock) {
    EmulsionArchetype.ROCHESTER_PORTRAIT400 -> "Portra 400"
    EmulsionArchetype.ASHIGARA_CHROME50 -> "Velvia 50"
    EmulsionArchetype.MOBBERLEY_SILVER400 -> "HP5 Plus 400"
    EmulsionArchetype.ROCHESTER_K14_CHROME64 -> "Kodachrome 64"
    EmulsionArchetype.ROCHESTER_CINEMA500 -> "Vision3 500T"
    EmulsionArchetype.CAMBRIDGE_DIFFUSION100 -> "Polaroid SX-70"
    EmulsionArchetype.LEVERKUSEN_PORTRAIT160 -> "Agfacolor 160"
    EmulsionArchetype.LIGURIA_CINEMA80 -> "Ferrania P30"
    EmulsionArchetype.BAODING_SILVER100 -> "Lucky SHD 100"
    EmulsionArchetype.NONE -> "Linear Sensor Neutral"
    else -> stock.name
}

private fun getPrintMediaDisplayName(media: PrintMediaMode): String = when (media) {
    PrintMediaMode.BARYTA_SILVER_GELATIN -> "Baryta Gelatin"
    PrintMediaMode.WARMTONE_CHLOROBROMIDE -> "Chlorobromide"
    PrintMediaMode.PLATINUM_PALLADIUM -> "Platinum/Palladium"
    PrintMediaMode.CYANOTYPE -> "Cyanotype"
    PrintMediaMode.BAMAKO_SILVER_CONTACT -> "Bamako Contact"
    PrintMediaMode.NONE -> "Direct Print"
    else -> media.name
}
