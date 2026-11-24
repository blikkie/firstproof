package photo.firstproof.camera.ui.edit.decks

import android.os.SystemClock
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.min
import androidx.compose.ui.unit.sp
import photo.firstproof.camera.core.darkroom.ToneCurveChannel
import photo.firstproof.camera.core.darkroom.ToneCurveLutPacker
import photo.firstproof.camera.ui.common.AccentAmber
import photo.firstproof.camera.ui.common.SurfaceDark
import photo.firstproof.camera.ui.common.TextSecondary
import photo.firstproof.camera.ui.main.AppUiState
import photo.firstproof.camera.ui.main.MainScreenViewModel
import uniffi.firstproof_core.evaluateCurveLut
import uniffi.firstproof_engine.CurvePointRecord
import kotlin.math.roundToInt

private fun ToneCurveChannel.displayColor(): Color {
    return when (this) {
        ToneCurveChannel.MASTER -> Color.White
        ToneCurveChannel.RED -> Color(0xFFEF4444)
        ToneCurveChannel.GREEN -> Color(0xFF22C55E)
        ToneCurveChannel.BLUE -> Color(0xFF3B82F6)
    }
}

@Composable
fun ToneCurveDeck(viewModel: MainScreenViewModel, state: AppUiState) {
    val haptic = LocalHapticFeedback.current
    val curves = state.activeEdits.curves
    val currentCurves by rememberUpdatedState(curves)

    var selectedChannel by remember { mutableStateOf(ToneCurveChannel.MASTER) }
    var draggingPointIndex by remember { mutableStateOf<Int?>(null) }
    var selectedPointIndex by remember { mutableStateOf<Int?>(null) }
    var activeCoords by remember { mutableStateOf<Pair<Int, Int>?>(null) }
    var lastTapTimeMs by remember { mutableLongStateOf(0L) }
    var lastTapIndex by remember { mutableStateOf<Int?>(null) }

    val channelPoints = ToneCurveLutPacker.getChannelPoints(curves, selectedChannel)
    val channelActive = ToneCurveLutPacker.isChannelActive(channelPoints)
    val anyCurveActive = ToneCurveLutPacker.hasAnyActiveCurve(curves)

    LaunchedEffect(selectedChannel) {
        draggingPointIndex = null
        selectedPointIndex = null
        activeCoords = null
        lastTapIndex = null
    }

    LaunchedEffect(channelPoints.size) {
        val sel = selectedPointIndex
        if (sel != null && sel !in channelPoints.indices) {
            selectedPointIndex = null
        }
    }

    // Evaluate splines via shared Rust monotone cubic spline solver, memoized per channel point list
    val masterSamples = remember(curves.master) { evaluateCurveLut(curves.master) }
    val redSamples = remember(curves.red) { evaluateCurveLut(curves.red) }
    val greenSamples = remember(curves.green) { evaluateCurveLut(curves.green) }
    val blueSamples = remember(curves.blue) { evaluateCurveLut(curves.blue) }

    val activeSamples = when (selectedChannel) {
        ToneCurveChannel.MASTER -> masterSamples
        ToneCurveChannel.RED -> redSamples
        ToneCurveChannel.GREEN -> greenSamples
        ToneCurveChannel.BLUE -> blueSamples
    }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .verticalScroll(rememberScrollState()),
        horizontalAlignment = Alignment.CenterHorizontally
    ) {
        // Header + Coordinate Telemetry + Point / Channel / Global Resets
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(
                    text = "TONE CURVE",
                    color = TextSecondary,
                    fontSize = 11.sp,
                    fontFamily = FontFamily.Monospace
                )
                val coords = activeCoords ?: selectedPointIndex?.let { idx ->
                    channelPoints.getOrNull(idx)?.let { pt ->
                        (pt.x * 255f).roundToInt() to (pt.y * 255f).roundToInt()
                    }
                }
                if (coords != null) {
                    Text(
                        text = " In:${coords.first} Out:${coords.second}",
                        color = AccentAmber,
                        fontSize = 10.sp,
                        fontFamily = FontFamily.Monospace
                    )
                }
            }

            Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                val selIdx = selectedPointIndex
                if (selIdx != null && selIdx in 1 until channelPoints.lastIndex) {
                    Text(
                        text = "DEL PT",
                        color = Color(0xFFEF4444),
                        fontSize = 10.sp,
                        fontWeight = FontWeight.Bold,
                        fontFamily = FontFamily.Monospace,
                        modifier = Modifier
                            .clip(RoundedCornerShape(4.dp))
                            .background(SurfaceDark)
                            .border(1.dp, Color(0xFF3A2A2A), RoundedCornerShape(4.dp))
                            .clickable {
                                val updated = ToneCurveLutPacker.deleteOrResetPoint(channelPoints, selIdx)
                                viewModel.updateToneCurves(
                                    ToneCurveLutPacker.withChannelPoints(curves, selectedChannel, updated)
                                )
                                selectedPointIndex = null
                                activeCoords = null
                            }
                            .padding(horizontal = 7.dp, vertical = 3.dp)
                    )
                }
                if (channelActive) {
                    Text(
                        text = "RESET CH",
                        color = AccentAmber,
                        fontSize = 10.sp,
                        fontWeight = FontWeight.Bold,
                        fontFamily = FontFamily.Monospace,
                        modifier = Modifier
                            .clip(RoundedCornerShape(4.dp))
                            .background(SurfaceDark)
                            .border(1.dp, Color(0xFF333333), RoundedCornerShape(4.dp))
                            .clickable {
                                viewModel.resetToneCurveChannel(selectedChannel)
                                selectedPointIndex = null
                                activeCoords = null
                            }
                            .padding(horizontal = 7.dp, vertical = 3.dp)
                    )
                }
                if (anyCurveActive) {
                    Text(
                        text = "RESET ALL",
                        color = Color.White,
                        fontSize = 10.sp,
                        fontWeight = FontWeight.Bold,
                        fontFamily = FontFamily.Monospace,
                        modifier = Modifier
                            .clip(RoundedCornerShape(4.dp))
                            .background(SurfaceDark)
                            .border(1.dp, Color(0xFF333333), RoundedCornerShape(4.dp))
                            .clickable {
                                viewModel.resetAllToneCurves()
                                selectedPointIndex = null
                                activeCoords = null
                            }
                            .padding(horizontal = 7.dp, vertical = 3.dp)
                    )
                }
            }
        }

        Spacer(modifier = Modifier.height(8.dp))

        // Channel Selector Pills (Master, R, G, B)
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            ToneCurveChannel.entries.forEach { channel ->
                val isSelected = selectedChannel == channel
                val isModified = ToneCurveLutPacker.isChannelActive(
                    ToneCurveLutPacker.getChannelPoints(curves, channel)
                )
                val accent = channel.displayColor()
                Row(
                    modifier = Modifier
                        .weight(1f)
                        .clip(RoundedCornerShape(6.dp))
                        .background(if (isSelected) Color(0xFF2C2C2C) else SurfaceDark)
                        .border(
                            width = 1.dp,
                            color = if (isSelected) accent.copy(alpha = 0.75f) else Color(0xFF333333),
                            shape = RoundedCornerShape(6.dp)
                        )
                        .clickable { selectedChannel = channel }
                        .padding(vertical = 7.dp),
                    horizontalArrangement = Arrangement.Center,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Box(
                        modifier = Modifier
                            .size(7.dp)
                            .clip(CircleShape)
                            .background(accent)
                    )
                    Spacer(modifier = Modifier.width(5.dp))
                    Text(
                        text = channel.label,
                        color = if (isSelected) Color.White else TextSecondary,
                        fontSize = 11.sp,
                        fontWeight = if (isSelected) FontWeight.Bold else FontWeight.Normal,
                        fontFamily = FontFamily.Monospace
                    )
                    if (isModified) {
                        Spacer(modifier = Modifier.width(4.dp))
                        Box(
                            modifier = Modifier
                                .size(4.dp)
                                .clip(CircleShape)
                                .background(AccentAmber)
                        )
                    }
                }
            }
        }

        Spacer(modifier = Modifier.height(10.dp))

        // Strictly Square 1:1 Interactive Curve Graph (prevents layout jitter inside vertical scroll)
        BoxWithConstraints(
            modifier = Modifier.fillMaxWidth(),
            contentAlignment = Alignment.Center
        ) {
            val graphSide = min(maxWidth, 232.dp)
            Box(
                modifier = Modifier
                    .size(graphSide)
                    .aspectRatio(1.0f)
                    .clip(RoundedCornerShape(8.dp))
                    .background(Color(0xFF15171C))
                    .border(1.dp, Color(0xFF323640), RoundedCornerShape(8.dp))
            ) {
                Canvas(
                    modifier = Modifier
                        .size(graphSide)
                        .pointerInput(selectedChannel) {
                            awaitEachGesture {
                                val down = awaitFirstDown()
                                down.consume()

                                val w = size.width.toFloat().coerceAtLeast(1f)
                                val h = size.height.toFloat().coerceAtLeast(1f)
                                val normX = (down.position.x / w).coerceIn(0.0f, 1.0f)
                                val normY = (1.0f - down.position.y / h).coerceIn(0.0f, 1.0f)
                                val hitRadiusNorm = (28.dp.toPx() / w).coerceIn(0.08f, 0.22f)

                                val curvesAtDown = currentCurves
                                val ptsAtDown = ToneCurveLutPacker.getChannelPoints(curvesAtDown, selectedChannel)
                                val hitIdx = ToneCurveLutPacker.findClosestPointIndex(
                                    points = ptsAtDown,
                                    normX = normX,
                                    normY = normY,
                                    hitRadiusNorm = hitRadiusNorm
                                )

                                val now = SystemClock.uptimeMillis()
                                val doubleTapIdx = hitIdx?.takeIf {
                                    lastTapIndex == it && (now - lastTapTimeMs) < 300L
                                }

                                if (doubleTapIdx != null) {
                                    lastTapTimeMs = 0L
                                    lastTapIndex = null
                                    haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                                    val updated = ToneCurveLutPacker.deleteOrResetPoint(ptsAtDown, doubleTapIdx)
                                    viewModel.updateToneCurves(
                                        ToneCurveLutPacker.withChannelPoints(curvesAtDown, selectedChannel, updated)
                                    )
                                    draggingPointIndex = null
                                    selectedPointIndex = null
                                    activeCoords = null
                                    do {
                                        val event = awaitPointerEvent()
                                        event.changes.forEach { it.consume() }
                                    } while (event.changes.any { it.pressed })
                                    return@awaitEachGesture
                                }

                                lastTapTimeMs = now
                                lastTapIndex = hitIdx

                                var workingCurves = curvesAtDown
                                var activeIdx: Int? = hitIdx
                                var downCoords: Pair<Int, Int>? = null
                                if (activeIdx != null) {
                                    haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                                    val moved = ToneCurveLutPacker.movePoint(ptsAtDown, activeIdx, normX, normY)
                                    workingCurves = ToneCurveLutPacker.withChannelPoints(workingCurves, selectedChannel, moved)
                                    viewModel.updateToneCurves(workingCurves)
                                    downCoords = moved.getOrNull(activeIdx)?.let { pt ->
                                        (pt.x * 255f).roundToInt() to (pt.y * 255f).roundToInt()
                                    }
                                } else {
                                    val (added, insertedIdx) = ToneCurveLutPacker.addPoint(ptsAtDown, normX, normY)
                                    if (insertedIdx != null) {
                                        haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                                        activeIdx = insertedIdx
                                        workingCurves = ToneCurveLutPacker.withChannelPoints(workingCurves, selectedChannel, added)
                                        viewModel.updateToneCurves(workingCurves)
                                        downCoords = added.getOrNull(insertedIdx)?.let { pt ->
                                            (pt.x * 255f).roundToInt() to (pt.y * 255f).roundToInt()
                                        }
                                    }
                                }

                                draggingPointIndex = activeIdx
                                selectedPointIndex = activeIdx
                                activeCoords = downCoords

                                try {
                                    while (true) {
                                        val event = awaitPointerEvent()
                                        val change = event.changes.firstOrNull() ?: break
                                        change.consume()
                                        if (!change.pressed) break

                                        val idx = activeIdx ?: continue
                                        val moveX = (change.position.x / w).coerceIn(0.0f, 1.0f)
                                        val moveY = (1.0f - change.position.y / h).coerceIn(0.0f, 1.0f)
                                        val latestPts = ToneCurveLutPacker.getChannelPoints(workingCurves, selectedChannel)
                                        val updatedPts = ToneCurveLutPacker.movePoint(latestPts, idx, moveX, moveY)
                                        workingCurves = ToneCurveLutPacker.withChannelPoints(workingCurves, selectedChannel, updatedPts)
                                        viewModel.updateToneCurves(workingCurves)
                                        updatedPts.getOrNull(idx)?.let { pt ->
                                            activeCoords = (pt.x * 255f).roundToInt() to (pt.y * 255f).roundToInt()
                                        }
                                    }
                                } finally {
                                    draggingPointIndex = null
                                    activeCoords = null
                                }
                            }
                        }
                ) {
                    drawToneCurveGrid()

                    // Ghost curves for non-active channels
                    if (selectedChannel != ToneCurveChannel.MASTER &&
                        ToneCurveLutPacker.isChannelActive(curves.master)
                    ) {
                        drawSplineStroke(masterSamples, Color.White.copy(alpha = 0.22f), 1.4.dp.toPx())
                    } else if (selectedChannel == ToneCurveChannel.MASTER) {
                        if (ToneCurveLutPacker.isChannelActive(curves.red)) {
                            drawSplineStroke(redSamples, ToneCurveChannel.RED.displayColor().copy(alpha = 0.22f), 1.2.dp.toPx())
                        }
                        if (ToneCurveLutPacker.isChannelActive(curves.green)) {
                            drawSplineStroke(greenSamples, ToneCurveChannel.GREEN.displayColor().copy(alpha = 0.22f), 1.2.dp.toPx())
                        }
                        if (ToneCurveLutPacker.isChannelActive(curves.blue)) {
                            drawSplineStroke(blueSamples, ToneCurveChannel.BLUE.displayColor().copy(alpha = 0.22f), 1.2.dp.toPx())
                        }
                    }

                    // Active channel fill + spline stroke
                    val strokeColor = selectedChannel.displayColor()
                    drawSplineFill(activeSamples, strokeColor)
                    drawSplineStroke(activeSamples, strokeColor, 2.dp.toPx())

                    // Control points
                    drawControlPoints(
                        points = channelPoints,
                        channelColor = strokeColor,
                        selectedIndex = selectedPointIndex,
                        draggingIndex = draggingPointIndex
                    )
                }
            }
        }

        Spacer(modifier = Modifier.height(6.dp))
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween
        ) {
            Text("Blacks", color = TextSecondary.copy(alpha = 0.7f), fontSize = 9.sp, fontFamily = FontFamily.Monospace)
            Text("Shadows", color = TextSecondary.copy(alpha = 0.7f), fontSize = 9.sp, fontFamily = FontFamily.Monospace)
            Text("Midtones", color = TextSecondary.copy(alpha = 0.7f), fontSize = 9.sp, fontFamily = FontFamily.Monospace)
            Text("Highlights", color = TextSecondary.copy(alpha = 0.7f), fontSize = 9.sp, fontFamily = FontFamily.Monospace)
        }
    }
}

private fun DrawScope.drawToneCurveGrid() {
    val gridColor = Color.White.copy(alpha = 0.08f)
    val dash = PathEffect.dashPathEffect(floatArrayOf(5f, 5f))
    for (frac in listOf(0.25f, 0.50f, 0.75f)) {
        val x = size.width * frac
        val y = size.height * frac
        drawLine(gridColor, Offset(x, 0f), Offset(x, size.height), strokeWidth = 1.dp.toPx(), pathEffect = dash)
        drawLine(gridColor, Offset(0f, y), Offset(size.width, y), strokeWidth = 1.dp.toPx(), pathEffect = dash)
    }
    // Linear diagonal baseline
    drawLine(
        color = Color.White.copy(alpha = 0.16f),
        start = Offset(0f, size.height),
        end = Offset(size.width, 0f),
        strokeWidth = 1.dp.toPx(),
        pathEffect = dash
    )
}

private fun DrawScope.buildSplinePath(samples: List<Float>, closeToBottom: Boolean): Path {
    val path = Path()
    if (samples.size < 2) return path
    val w = size.width
    val h = size.height
    path.moveTo(0f, (1.0f - samples[0].coerceIn(0f, 1f)) * h)
    for (i in 1 until samples.size) {
        val x = (i.toFloat() / (samples.size - 1).toFloat()) * w
        val y = (1.0f - samples[i].coerceIn(0f, 1f)) * h
        path.lineTo(x, y)
    }
    if (closeToBottom) {
        path.lineTo(w, h)
        path.lineTo(0f, h)
        path.close()
    }
    return path
}

private fun DrawScope.drawSplineFill(samples: List<Float>, color: Color) {
    if (samples.size < 2) return
    drawPath(
        path = buildSplinePath(samples, closeToBottom = true),
        brush = Brush.verticalGradient(
            colors = listOf(color.copy(alpha = 0.18f), color.copy(alpha = 0.01f))
        )
    )
}

private fun DrawScope.drawSplineStroke(samples: List<Float>, color: Color, strokeWidthPx: Float) {
    if (samples.size < 2) return
    drawPath(
        path = buildSplinePath(samples, closeToBottom = false),
        color = color,
        style = Stroke(width = strokeWidthPx, cap = StrokeCap.Round, join = StrokeJoin.Round)
    )
}

private fun DrawScope.drawControlPoints(
    points: List<CurvePointRecord>,
    channelColor: Color,
    selectedIndex: Int?,
    draggingIndex: Int?
) {
    points.forEachIndexed { index, pt ->
        val px = pt.x.coerceIn(0f, 1f) * size.width
        val py = (1.0f - pt.y.coerceIn(0f, 1f)) * size.height
        val center = Offset(px, py)
        val isDragging = draggingIndex == index
        val isSelected = selectedIndex == index

        if (isDragging || isSelected) {
            drawCircle(
                color = channelColor.copy(alpha = if (isDragging) 0.35f else 0.22f),
                radius = 12.dp.toPx(),
                center = center
            )
        }
        val radius = if (isDragging) 6.5.dp.toPx() else 5.dp.toPx()
        drawCircle(color = channelColor, radius = radius, center = center)
        drawCircle(
            color = Color.Black.copy(alpha = 0.85f),
            radius = radius,
            center = center,
            style = Stroke(width = 1.6.dp.toPx())
        )
    }
}
