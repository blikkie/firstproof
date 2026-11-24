package photo.firstproof.camera.ui.edit.sheets

import androidx.compose.foundation.LocalOverscrollFactory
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
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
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
import androidx.compose.runtime.getValue
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import photo.firstproof.camera.core.culling.CullingItem
import photo.firstproof.camera.core.share.ExportDimension
import photo.firstproof.camera.core.share.ExportFormat
import photo.firstproof.camera.core.share.ExportShareOptions
import photo.firstproof.camera.ui.common.AccentAmber
import photo.firstproof.camera.ui.common.RejectRed
import photo.firstproof.camera.ui.common.SurfaceDark
import photo.firstproof.camera.ui.common.TextSecondary
import uniffi.firstproof_engine.DemosaicQuality
import uniffi.firstproof_engine.ExportColorSpace
import kotlin.math.roundToInt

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

