package photo.firstproof.camera.ui.edit

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import photo.firstproof.camera.ui.common.WarningAmber
import photo.firstproof.camera.ui.common.WarningAmberBg
import photo.firstproof.camera.ui.common.AccentNeutral
import photo.firstproof.camera.ui.common.SurfaceDark
import photo.firstproof.camera.ui.common.TextSecondary
import uniffi.firstproof_engine.EvHistogramRecord
import java.util.Locale

data class ZoneReadout(
    val zone: String,
    val evLabel: String,
    val description: String
)

/**
 * Maps a normalized horizontal position `0f..1f` along the `-8 EV..+4 EV` histogram axis
 * to the corresponding Ansel Adams Zone landmark matching macOS HistogramView and Web HistogramWidget.
 */
fun computeZoneReadout(frac: Float): ZoneReadout {
    val clamped = frac.coerceIn(0.0f, 1.0f)
    val ev = -8.0f + clamped * 12.0f
    val evLabel = String.format(Locale.US, "%+.1f EV", ev)
    val (zone, desc) = when {
        ev < -5.5f -> "Zone 0" to "Sub-Floor / Noise"
        ev < -4.5f -> "Zone 0" to "Dmax Maximum Black"
        ev < -3.5f -> "Zone I" to "Deep Shadow"
        ev < -2.5f -> "Zone II" to "First Texture"
        ev < -1.5f -> "Zone III" to "Shadow Detail"
        ev < -0.5f -> "Zone IV" to "Low Midtone"
        ev <= 0.5f -> "Zone V" to "18% Middle Grey"
        ev <= 1.5f -> "Zone VI" to "Skin Midtone"
        ev <= 2.5f -> "Zone VII" to "Textured White"
        ev <= 3.5f -> "Zone VIII" to "High Texture"
        ev <= 4.0f -> "Zone IX" to "Blank White"
        else -> "Zone X" to "Sensor Saturation"
    }
    return ZoneReadout(zone = zone, evLabel = evLabel, description = desc)
}

@Composable
fun DarkroomHistogramBar(
    record: EvHistogramRecord?,
    isExpanded: Boolean,
    isClippingOverlayActive: Boolean,
    onToggleExpanded: () -> Unit,
    onToggleClippingOverlay: () -> Unit,
    modifier: Modifier = Modifier
) {
    var probeFrac by remember { mutableStateOf<Float?>(null) }

    val shadowClip = record?.shadowClipPercent ?: 0.0f
    val rolloff = record?.displayRolloffPercent ?: 0.0f
    val sensorClip = record?.sensorClipPercent ?: 0.0f

    Column(
        modifier = modifier
            .fillMaxWidth()
            .background(SurfaceDark)
            .border(1.dp, Color(0xFF2A2A2A))
            .padding(horizontal = 10.dp, vertical = 6.dp)
    ) {
        // HUD Header: Zone Readout / Title + Telemetry Badges + Collapse Toggle
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically
        ) {
            val activeProbe = probeFrac
            if (activeProbe != null) {
                val info = computeZoneReadout(activeProbe)
                Text(
                    text = "${info.zone} • ${info.evLabel}",
                    color = AccentNeutral,
                    fontSize = 10.sp,
                    fontWeight = FontWeight.Bold,
                    fontFamily = FontFamily.Monospace,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f)
                )
            } else {
                Text(
                    text = "EV HISTOGRAM",
                    color = TextSecondary,
                    fontSize = 10.sp,
                    fontWeight = FontWeight.Bold,
                    fontFamily = FontFamily.Monospace,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis
                )
            }

            Row(
                horizontalArrangement = Arrangement.spacedBy(5.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                // Shadow Floor Clipping Badge (tap to toggle Zebra clipping overlay)
                val shadowActive = shadowClip > 0.05f
                Text(
                    text = String.format(Locale.US, "◀ %.1f%%", shadowClip),
                    color = if (shadowActive) Color(0xFF5999F2) else TextSecondary,
                    fontSize = 9.sp,
                    fontWeight = FontWeight.Bold,
                    fontFamily = FontFamily.Monospace,
                    modifier = Modifier
                        .clip(RoundedCornerShape(4.dp))
                        .background(if (shadowActive) Color(0x305999F2) else Color(0xFF242424))
                        .border(
                            width = 1.dp,
                            color = if (isClippingOverlayActive) Color(0xFF5999F2) else Color.Transparent,
                            shape = RoundedCornerShape(4.dp)
                        )
                        .clickable { onToggleClippingOverlay() }
                        .padding(horizontal = 6.dp, vertical = 2.dp)
                )

                // AgX Film Shoulder Roll-Off Badge
                if (rolloff > 0.05f) {
                    Text(
                        text = String.format(Locale.US, "AgX %.1f%%", rolloff),
                        color = WarningAmber,
                        fontSize = 9.sp,
                        fontWeight = FontWeight.Bold,
                        fontFamily = FontFamily.Monospace,
                        modifier = Modifier
                            .clip(RoundedCornerShape(4.dp))
                            .background(WarningAmberBg)
                            .padding(horizontal = 6.dp, vertical = 2.dp)
                    )
                }

                // Sensor Saturation Clipping Badge (tap to toggle Zebra clipping overlay)
                val sensorActive = sensorClip > 0.05f
                Text(
                    text = String.format(Locale.US, "%.1f%% ▶", sensorClip),
                    color = if (sensorActive) Color(0xFFF24D4D) else TextSecondary,
                    fontSize = 9.sp,
                    fontWeight = FontWeight.Bold,
                    fontFamily = FontFamily.Monospace,
                    modifier = Modifier
                        .clip(RoundedCornerShape(4.dp))
                        .background(if (sensorActive) Color(0x30F24D4D) else Color(0xFF242424))
                        .border(
                            width = 1.dp,
                            color = if (isClippingOverlayActive) Color(0xFFF24D4D) else Color.Transparent,
                            shape = RoundedCornerShape(4.dp)
                        )
                        .clickable { onToggleClippingOverlay() }
                        .padding(horizontal = 6.dp, vertical = 2.dp)
                )

                Text(
                    text = if (isExpanded) "▲" else "▼",
                    color = AccentNeutral,
                    fontSize = 10.sp,
                    fontFamily = FontFamily.Monospace,
                    modifier = Modifier
                        .clip(RoundedCornerShape(4.dp))
                        .clickable { onToggleExpanded() }
                        .padding(horizontal = 5.dp, vertical = 2.dp)
                )
            }
        }

        AnimatedVisibility(visible = isExpanded) {
            Column(modifier = Modifier.padding(top = 6.dp)) {
                Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(52.dp)
                        .clip(RoundedCornerShape(4.dp))
                        .background(Color(0xFF101216))
                        .border(1.dp, Color(0xFF282C36), RoundedCornerShape(4.dp))
                ) {
                    Canvas(
                        modifier = Modifier
                            .fillMaxWidth()
                            .height(52.dp)
                            .pointerInput(Unit) {
                                awaitEachGesture {
                                    val down = awaitFirstDown()
                                    down.consume()
                                    probeFrac = if (size.width > 0) {
                                        (down.position.x / size.width.toFloat()).coerceIn(0.0f, 1.0f)
                                    } else null
                                    try {
                                        while (true) {
                                            val event = awaitPointerEvent()
                                            val change = event.changes.firstOrNull() ?: break
                                            change.consume()
                                            if (!change.pressed) break
                                            if (size.width > 0) {
                                                probeFrac = (change.position.x / size.width.toFloat()).coerceIn(0.0f, 1.0f)
                                            }
                                        }
                                    } finally {
                                        probeFrac = null
                                    }
                                }
                            }
                    ) {
                        drawZoneGrid()
                        if (record != null && record.binsLuminance.size > 1) {
                            drawHistogramTraces(record)
                        }
                        val activeFrac = probeFrac
                        if (activeFrac != null) {
                            val hx = activeFrac * size.width
                            drawLine(
                                color = Color.White.copy(alpha = 0.65f),
                                start = Offset(hx, 0f),
                                end = Offset(hx, size.height),
                                strokeWidth = 1.dp.toPx(),
                                pathEffect = PathEffect.dashPathEffect(floatArrayOf(4f, 4f))
                            )
                        }
                    }
                }

                Spacer(modifier = Modifier.height(3.dp))
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween
                ) {
                    Text("−8 EV (Floor)", color = TextSecondary.copy(alpha = 0.7f), fontSize = 8.5.sp, fontFamily = FontFamily.Monospace)
                    Text("0 EV (Zone V)", color = AccentNeutral.copy(alpha = 0.9f), fontSize = 8.5.sp, fontWeight = FontWeight.Bold, fontFamily = FontFamily.Monospace)
                    Text("+4 EV (Clip)", color = TextSecondary.copy(alpha = 0.7f), fontSize = 8.5.sp, fontFamily = FontFamily.Monospace)
                }
            }
        }
    }
}

private fun DrawScope.drawZoneGrid() {
    val totalStops = 12.0f
    for (stop in 0..12) {
        val x = (stop / totalStops) * size.width
        val ev = -8 + stop
        when (ev) {
            0 -> drawLine(
                color = AccentNeutral.copy(alpha = 0.45f),
                start = Offset(x, 0f),
                end = Offset(x, size.height),
                strokeWidth = 1.dp.toPx(),
                pathEffect = PathEffect.dashPathEffect(floatArrayOf(5f, 4f))
            )
            -5, 3 -> drawLine(
                color = Color.White.copy(alpha = 0.28f),
                start = Offset(x, size.height - 8.dp.toPx()),
                end = Offset(x, size.height),
                strokeWidth = 1.dp.toPx()
            )
            else -> drawLine(
                color = Color.White.copy(alpha = 0.14f),
                start = Offset(x, size.height - 4.dp.toPx()),
                end = Offset(x, size.height),
                strokeWidth = 1.dp.toPx()
            )
        }
    }
}

private fun DrawScope.drawHistogramTraces(record: EvHistogramRecord) {
    val w = size.width
    val h = size.height
    val n = record.binsLuminance.size
    if (n <= 1) return

    fun buildTrace(bins: List<Float>, closeToBottom: Boolean = false): Path {
        val path = Path()
        val firstY = h - bins[0].coerceIn(0f, 1f) * (h - 2f)
        path.moveTo(0f, firstY)
        for (i in 1 until n) {
            val x = (i.toFloat() / (n - 1).toFloat()) * w
            val y = h - bins[i].coerceIn(0f, 1f) * (h - 2f)
            path.lineTo(x, y)
        }
        if (closeToBottom) {
            path.lineTo(w, h)
            path.lineTo(0f, h)
            path.close()
        }
        return path
    }

    drawPath(
        path = buildTrace(record.binsLuminance, closeToBottom = true),
        brush = Brush.verticalGradient(
            colors = listOf(
                Color.White.copy(alpha = 0.28f),
                Color.White.copy(alpha = 0.03f)
            )
        )
    )

    if (record.binsR.size == n) {
        drawPath(buildTrace(record.binsR), color = Color(0xFFE05959).copy(alpha = 0.42f), style = Stroke(width = 1.dp.toPx()))
    }
    if (record.binsG.size == n) {
        drawPath(buildTrace(record.binsG), color = Color(0xFF59BF66).copy(alpha = 0.42f), style = Stroke(width = 1.dp.toPx()))
    }
    if (record.binsB.size == n) {
        drawPath(buildTrace(record.binsB), color = Color(0xFF6194E6).copy(alpha = 0.42f), style = Stroke(width = 1.dp.toPx()))
    }

    drawPath(
        path = buildTrace(record.binsLuminance),
        color = Color.White.copy(alpha = 0.60f),
        style = Stroke(width = 1.1.dp.toPx())
    )
}
