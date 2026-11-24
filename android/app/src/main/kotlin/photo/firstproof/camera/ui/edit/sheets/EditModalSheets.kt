package photo.firstproof.camera.ui.edit.sheets

import androidx.compose.foundation.LocalOverscrollFactory
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.nestedscroll.NestedScrollConnection
import androidx.compose.ui.input.nestedscroll.NestedScrollSource
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Velocity
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import photo.firstproof.camera.core.culling.CullingItem
import photo.firstproof.camera.core.share.ExportDimension
import photo.firstproof.camera.core.share.ExportFormat
import photo.firstproof.camera.core.share.ExportShareOptions
import photo.firstproof.camera.ui.common.AccentAmber
import photo.firstproof.camera.ui.common.FilmStockChoices
import photo.firstproof.camera.ui.common.RejectRed
import photo.firstproof.camera.ui.common.SurfaceDark
import photo.firstproof.camera.ui.common.TextSecondary
import photo.firstproof.camera.ui.main.AppMode
import photo.firstproof.camera.ui.common.getPrintMediaDisplayName
import uniffi.firstproof_engine.DemosaicQuality
import uniffi.firstproof_engine.EmulsionArchetype
import uniffi.firstproof_engine.ExportColorSpace
import uniffi.firstproof_engine.PrintMediaMode
import uniffi.firstproof_engine.RemjetBackingMode
import kotlin.math.roundToInt

/**
 * NestedScrollConnection that absorbs unconsumed scroll and fling deltas at the boundaries,
 * preventing Material3 ModalBottomSheet from entering infinite spring oscillation loops.
 */
@Composable
fun rememberNoBounceNestedScrollConnection(): NestedScrollConnection {
    return remember {
        object : NestedScrollConnection {
            override fun onPostScroll(
                consumed: Offset,
                available: Offset,
                source: NestedScrollSource
            ): Offset {
                // Consume all unconsumed delta so it never reaches ModalBottomSheet's drag physics
                return available
            }

            override suspend fun onPostFling(consumed: Velocity, available: Velocity): Velocity {
                // Consume residual fling velocity to prevent spring bounce oscillations
                return available
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun FilmStockBottomSheet(
    currentStock: EmulsionArchetype,
    currentRemjet: RemjetBackingMode,
    onSelectStock: (EmulsionArchetype, RemjetBackingMode) -> Unit,
    onDismiss: () -> Unit
) {
    val noBounceConnection = rememberNoBounceNestedScrollConnection()

    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true),
        containerColor = SurfaceDark
    ) {
        CompositionLocalProvider(LocalOverscrollFactory provides null) {
            LazyColumn(
                modifier = Modifier
                    .fillMaxWidth()
                    .nestedScroll(noBounceConnection),
                contentPadding = PaddingValues(horizontal = 24.dp, vertical = 16.dp)
            ) {
                item {
                    Text(
                        text = "LOADED FILM STOCK",
                        color = AccentAmber,
                        fontSize = 14.sp,
                        fontWeight = FontWeight.Bold,
                        fontFamily = FontFamily.Monospace
                    )
                    Spacer(modifier = Modifier.height(16.dp))
                }

                items(FilmStockChoices) { choice ->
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
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun PrintMediaBottomSheet(
    currentMedia: PrintMediaMode,
    onSelectMedia: (PrintMediaMode) -> Unit,
    onDismiss: () -> Unit
) {
    val noBounceConnection = rememberNoBounceNestedScrollConnection()

    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true),
        containerColor = SurfaceDark
    ) {
        CompositionLocalProvider(LocalOverscrollFactory provides null) {
            LazyColumn(
                modifier = Modifier
                    .fillMaxWidth()
                    .nestedScroll(noBounceConnection),
                contentPadding = PaddingValues(horizontal = 24.dp, vertical = 16.dp)
            ) {
                item {
                    Text(
                        text = "FINE-ART PRINT SUBSTRATE",
                        color = AccentAmber,
                        fontSize = 14.sp,
                        fontWeight = FontWeight.Bold,
                        fontFamily = FontFamily.Monospace
                    )
                    Spacer(modifier = Modifier.height(16.dp))
                }

                items(PrintMediaMode.entries) { media ->
                    val isSelected = media == currentMedia
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(vertical = 2.dp)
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
}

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
                    color = AccentAmber,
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
                        color = AccentAmber,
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
                        color = if (activePrint == PrintMediaMode.NONE) photo.firstproof.camera.ui.common.TextSecondary else AccentAmber,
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
                            color = if (state.cameraState.isFacePriorityEnabled) AccentAmber else photo.firstproof.camera.ui.common.TextSecondary,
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
                        color = if (distortionOn) AccentAmber else photo.firstproof.camera.ui.common.TextSecondary,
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
                        color = if (tcaOn) AccentAmber else photo.firstproof.camera.ui.common.TextSecondary,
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
                        color = if (vignettingOn) AccentAmber else photo.firstproof.camera.ui.common.TextSecondary,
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
                            color = AccentAmber,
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

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ExportShareBottomSheet(
    item: CullingItem,
    options: ExportShareOptions,
    isExporting: Boolean,
    errorMessage: String?,
    onOptionsChange: (ExportShareOptions) -> Unit,
    onExportAndShare: () -> Unit,
    onDismiss: () -> Unit
) {
    val noBounceConnection = rememberNoBounceNestedScrollConnection()
    val currentIsExporting by rememberUpdatedState(isExporting)
    val sheetState = rememberModalBottomSheetState(
        skipPartiallyExpanded = true,
        confirmValueChange = { !currentIsExporting }
    )
    val hasMasterDng = item.dngFile.exists() && item.dngFile.length() > 0L

    ModalBottomSheet(
        onDismissRequest = { if (!isExporting) onDismiss() },
        sheetState = sheetState,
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
                    text = "EXPORT & SHARE",
                    color = AccentAmber,
                    fontSize = 14.sp,
                    fontWeight = FontWeight.Bold,
                    fontFamily = FontFamily.Monospace
                )
                Spacer(modifier = Modifier.height(4.dp))
                Text(
                    text = item.stem,
                    color = TextSecondary,
                    fontSize = 11.sp,
                    fontFamily = FontFamily.Monospace,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis
                )

                if (!hasMasterDng) {
                    Spacer(modifier = Modifier.height(10.dp))
                    Text(
                        text = "Master RAW unavailable — sharing companion JPEG.",
                        color = TextSecondary,
                        fontSize = 11.sp,
                        fontFamily = FontFamily.Monospace
                    )
                }

                Spacer(modifier = Modifier.height(16.dp))

                ExportSegmentedRow(
                    label = "FORMAT",
                    items = ExportFormat.entries.map { it to it.label },
                    selected = options.format,
                    enabled = !isExporting && hasMasterDng,
                    onSelect = { onOptionsChange(options.copy(format = it)) }
                )

                if (options.format == ExportFormat.JPEG) {
                    Spacer(modifier = Modifier.height(14.dp))
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Text(
                            text = "JPEG QUALITY",
                            color = TextSecondary,
                            fontSize = 11.sp,
                            fontFamily = FontFamily.Monospace
                        )
                        Text(
                            text = "${options.jpegQuality}%",
                            color = AccentAmber,
                            fontSize = 11.sp,
                            fontWeight = FontWeight.Bold,
                            fontFamily = FontFamily.Monospace
                        )
                    }
                    Slider(
                        value = options.jpegQuality.toFloat(),
                        onValueChange = { v ->
                            onOptionsChange(options.copy(jpegQuality = v.roundToInt().coerceIn(50, 100)))
                        },
                        valueRange = 50f..100f,
                        enabled = !isExporting && hasMasterDng,
                        colors = SliderDefaults.colors(
                            thumbColor = AccentAmber,
                            activeTrackColor = AccentAmber
                        )
                    )
                } else {
                    Spacer(modifier = Modifier.height(14.dp))
                }

                ExportSegmentedRow(
                    label = "COLOR SPACE",
                    items = listOf(
                        ExportColorSpace.SRGB to "sRGB",
                        ExportColorSpace.DISPLAY_P3 to "Display P3"
                    ),
                    selected = options.colorSpace,
                    enabled = !isExporting && hasMasterDng,
                    onSelect = { onOptionsChange(options.copy(colorSpace = it)) }
                )

                Spacer(modifier = Modifier.height(14.dp))

                ExportSegmentedRow(
                    label = "DIMENSION",
                    items = ExportDimension.entries.map { it to it.label },
                    selected = options.dimension,
                    enabled = !isExporting && hasMasterDng,
                    onSelect = { onOptionsChange(options.copy(dimension = it)) }
                )

                Spacer(modifier = Modifier.height(14.dp))

                ExportSegmentedRow(
                    label = "DEMOSAIC",
                    items = listOf(
                        DemosaicQuality.STANDARD to "Standard",
                        DemosaicQuality.ARCHIVAL to "Archival"
                    ),
                    selected = options.demosaicQuality,
                    enabled = !isExporting && hasMasterDng,
                    onSelect = { onOptionsChange(options.copy(demosaicQuality = it)) }
                )

                if (options.demosaicQuality == DemosaicQuality.ARCHIVAL) {
                    Spacer(modifier = Modifier.height(6.dp))
                    Text(
                        text = "Edge-adaptive RCD demosaicing with 4-pass chromatic refinement.",
                        color = TextSecondary,
                        fontSize = 11.sp,
                        fontFamily = FontFamily.Monospace
                    )
                }

                if (errorMessage != null) {
                    Spacer(modifier = Modifier.height(12.dp))
                    Text(
                        text = errorMessage,
                        color = RejectRed,
                        fontSize = 11.sp,
                        fontFamily = FontFamily.Monospace
                    )
                }

                Spacer(modifier = Modifier.height(20.dp))

                Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(8.dp))
                        .background(if (isExporting) AccentAmber.copy(alpha = 0.7f) else AccentAmber)
                        .clickable(enabled = !isExporting) { onExportAndShare() }
                        .padding(vertical = 14.dp),
                    contentAlignment = Alignment.Center
                ) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.Center
                    ) {
                        if (isExporting) {
                            CircularProgressIndicator(
                                modifier = Modifier.size(14.dp),
                                strokeWidth = 2.dp,
                                color = Color.Black
                            )
                            Spacer(modifier = Modifier.width(8.dp))
                        }
                        Text(
                            text = if (isExporting) "DEVELOPING PROOF..." else "EXPORT & SHARE",
                            color = Color.Black,
                            fontSize = 12.sp,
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

@Composable
private fun <T> ExportSegmentedRow(
    label: String,
    items: List<Pair<T, String>>,
    selected: T,
    enabled: Boolean,
    onSelect: (T) -> Unit
) {
    Column(modifier = Modifier.fillMaxWidth()) {
        Text(
            text = label,
            color = TextSecondary,
            fontSize = 11.sp,
            fontFamily = FontFamily.Monospace
        )
        Spacer(modifier = Modifier.height(6.dp))
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            items.forEach { (value, title) ->
                val isSelected = value == selected
                Box(
                    modifier = Modifier
                        .weight(1f)
                        .clip(RoundedCornerShape(6.dp))
                        .background(if (isSelected) Color(0xFF2C2C2C) else Color(0xFF242424))
                        .border(
                            width = 1.dp,
                            color = if (isSelected) AccentAmber else Color(0xFF333333),
                            shape = RoundedCornerShape(6.dp)
                        )
                        .clickable(enabled = enabled) { onSelect(value) }
                        .padding(vertical = 10.dp),
                    contentAlignment = Alignment.Center
                ) {
                    Text(
                        text = title,
                        color = if (isSelected) AccentAmber else Color.White,
                        fontSize = 11.sp,
                        fontWeight = if (isSelected) FontWeight.Bold else FontWeight.Normal,
                        fontFamily = FontFamily.Monospace,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis
                    )
                }
            }
        }
    }
}

