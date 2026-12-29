package photo.firstproof.camera.ui.edit

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.systemGestureExclusion
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import photo.firstproof.camera.core.darkroom.CropDragHandle
import photo.firstproof.camera.core.darkroom.CropOverlayMath
import photo.firstproof.camera.core.darkroom.NormalizedCropRect
import photo.firstproof.camera.core.darkroom.PixelRect
import photo.firstproof.camera.ui.common.AccentNeutral
import uniffi.firstproof_engine.CropAspectRatioPreset
import uniffi.firstproof_engine.EditSettings
import java.util.Locale
import kotlin.math.abs

/**
 * Interactive crop, straighten, and rule-of-thirds overlay rendered over the darkroom GPU canvas.
 *
 * Uses a single stationary full-canvas `pointerInput` surface keyed strictly on `itemStem` so drags
 * never lose pointer tracking when crop handles move, matching `CropOverlayView.swift` and Web `CropController.ts`.
 */
@Composable
fun CropOverlay(
    itemStem: String,
    activeEdits: EditSettings,
    aspectPreset: CropAspectRatioPreset,
    texWidth: Int,
    texHeight: Int,
    onCropChange: (NormalizedCropRect) -> Unit,
    onStraightenChange: (Float) -> Unit,
    onGestureEnd: () -> Unit,
    modifier: Modifier = Modifier
) {
    val latestEdits by rememberUpdatedState(activeEdits)
    val latestPreset by rememberUpdatedState(aspectPreset)
    val latestTexWidth by rememberUpdatedState(texWidth)
    val latestTexHeight by rememberUpdatedState(texHeight)
    val latestOnCropChange by rememberUpdatedState(onCropChange)
    val latestOnStraightenChange by rememberUpdatedState(onStraightenChange)
    val latestOnGestureEnd by rememberUpdatedState(onGestureEnd)

    var activeHandle by remember(itemStem) { mutableStateOf<CropDragHandle?>(null) }
    var isRotating by remember(itemStem) { mutableStateOf(false) }

    DisposableEffect(itemStem) {
        onDispose {
            if (activeHandle != null) {
                activeHandle = null
                isRotating = false
                latestOnGestureEnd()
            }
        }
    }

    Box(
        modifier = modifier
            .fillMaxSize()
            .systemGestureExclusion()
            .pointerInput(itemStem) {
                val cornerRadiusPx = 32.dp.toPx()
                val edgeRadiusPx = 22.dp.toPx()

                awaitEachGesture {
                    val down = awaitFirstDown(requireUnconsumed = false)
                    val viewW = size.width.toFloat()
                    val viewH = size.height.toFloat()
                    val tW = latestTexWidth
                    val tH = latestTexHeight
                    if (viewW <= 0f || viewH <= 0f || tW <= 0 || tH <= 0) {
                        return@awaitEachGesture
                    }

                    val startEdits = latestEdits
                    val imageRect = CropOverlayMath.computeImageRect(viewW, viewH, tW, tH, startEdits.rotation)
                    val startSensorCrop = NormalizedCropRect(
                        startEdits.cropLeft,
                        startEdits.cropTop,
                        startEdits.cropRight,
                        startEdits.cropBottom
                    )
                    val startDisplayCrop = CropOverlayMath.sensorToDisplay(
                        startSensorCrop,
                        startEdits.rotation,
                        startEdits.flipHorizontal,
                        startEdits.flipVertical
                    )
                    val cropPx = CropOverlayMath.cropPixelRect(imageRect, startDisplayCrop)
                    val handle = CropOverlayMath.resolveHitHandle(
                        down.position.x,
                        down.position.y,
                        cropPx,
                        cornerRadiusPx,
                        edgeRadiusPx
                    )
                    down.consume()

                    activeHandle = handle
                    isRotating = (handle == CropDragHandle.ROTATE)

                    val startPos = down.position
                    val startStraighten = startEdits.cropAngle
                    val displayAspect = CropOverlayMath.displayAspectRatio(tW, tH, startEdits.rotation)
                    val targetRatio = CropOverlayMath.resolveTargetDisplayRatio(
                        latestPreset,
                        startDisplayCrop,
                        displayAspect
                    )
                    val handedness = CropOverlayMath.straightenHandedness(
                        startEdits.rotation,
                        startEdits.flipHorizontal,
                        startEdits.flipVertical
                    )
                    var moved = false

                    try {
                        while (true) {
                            val event = awaitPointerEvent(PointerEventPass.Main)
                            val change = event.changes.firstOrNull { it.id == down.id }
                                ?: break
                            if (!change.pressed) {
                                break
                            }
                            change.consume()

                            val pos = change.position
                            if ((pos - startPos).getDistance() > 0.5f) {
                                moved = true
                            }

                            if (handle == CropDragHandle.ROTATE) {
                                val newAngle = CropOverlayMath.computeStraightenDegrees(
                                    startX = startPos.x,
                                    startY = startPos.y,
                                    currentX = pos.x,
                                    currentY = pos.y,
                                    centerX = imageRect.centerX,
                                    centerY = imageRect.centerY,
                                    startStraightenDegrees = startStraighten,
                                    handedness = handedness
                                )
                                latestOnStraightenChange(newAngle)
                            } else {
                                val deltaU = (pos.x - startPos.x) / maxOf(imageRect.width, 1.0f)
                                val deltaV = (pos.y - startPos.y) / maxOf(imageRect.height, 1.0f)
                                val updatedDisplay = CropOverlayMath.applyDrag(
                                    handle = handle,
                                    start = startDisplayCrop,
                                    deltaU = deltaU,
                                    deltaV = deltaV,
                                    displayAspect = displayAspect,
                                    targetDisplayRatio = targetRatio
                                )
                                val updatedSensor = CropOverlayMath.displayToSensor(
                                    updatedDisplay,
                                    startEdits.rotation,
                                    startEdits.flipHorizontal,
                                    startEdits.flipVertical
                                )
                                latestOnCropChange(updatedSensor)
                            }
                        }
                    } finally {
                        activeHandle = null
                        isRotating = false
                        if (moved) {
                            latestOnGestureEnd()
                        }
                    }
                }
            }
    ) {
        Canvas(modifier = Modifier.fillMaxSize()) {
            if (texWidth <= 0 || texHeight <= 0 || size.width <= 0f || size.height <= 0f) {
                return@Canvas
            }
            val imageRect = CropOverlayMath.computeImageRect(
                viewWidth = size.width,
                viewHeight = size.height,
                texWidth = texWidth,
                texHeight = texHeight,
                rotationDegrees = activeEdits.rotation
            )
            val sensorCrop = NormalizedCropRect(
                activeEdits.cropLeft,
                activeEdits.cropTop,
                activeEdits.cropRight,
                activeEdits.cropBottom
            )
            val displayCrop = CropOverlayMath.sensorToDisplay(
                sensorCrop,
                activeEdits.rotation,
                activeEdits.flipHorizontal,
                activeEdits.flipVertical
            )
            val cropPx = CropOverlayMath.cropPixelRect(imageRect, displayCrop)

            drawCropScrim(imageRect, cropPx)
            drawCropGrid(cropPx, showFineRotationGrid = isRotating)
            drawCropFrameAndHandles(cropPx)
        }

        if (isRotating) {
            val cleanAngle = if (abs(activeEdits.cropAngle) < 0.05f) 0.0f else activeEdits.cropAngle
            val formatted = String.format(Locale.US, "%+.1f°", cleanAngle)
            Box(
                modifier = Modifier
                    .align(Alignment.TopCenter)
                    .padding(top = 12.dp)
                    .clip(RoundedCornerShape(20.dp))
                    .background(Color(0xEB1C1C1E))
                    .border(1.dp, Color.White.copy(alpha = 0.18f), RoundedCornerShape(20.dp))
                    .padding(horizontal = 14.dp, vertical = 6.dp)
            ) {
                Text(
                    text = "STRAIGHTEN $formatted",
                    color = AccentNeutral,
                    fontSize = 11.sp,
                    fontWeight = FontWeight.Bold,
                    fontFamily = FontFamily.Monospace
                )
            }
        }
    }
}

private fun DrawScope.drawCropScrim(imageRect: PixelRect, cropPx: PixelRect) {
    val scrimColor = Color.Black.copy(alpha = 0.55f)
    val topH = (cropPx.top - imageRect.top).coerceAtLeast(0f)
    if (topH > 0f) {
        drawRect(scrimColor, Offset(imageRect.left, imageRect.top), Size(imageRect.width, topH))
    }
    val bottomH = (imageRect.bottom - cropPx.bottom).coerceAtLeast(0f)
    if (bottomH > 0f) {
        drawRect(scrimColor, Offset(imageRect.left, cropPx.bottom), Size(imageRect.width, bottomH))
    }
    val leftW = (cropPx.left - imageRect.left).coerceAtLeast(0f)
    if (leftW > 0f) {
        drawRect(scrimColor, Offset(imageRect.left, cropPx.top), Size(leftW, cropPx.height))
    }
    val rightW = (imageRect.right - cropPx.right).coerceAtLeast(0f)
    if (rightW > 0f) {
        drawRect(scrimColor, Offset(cropPx.right, cropPx.top), Size(rightW, cropPx.height))
    }
}

private fun DrawScope.drawCropGrid(cropPx: PixelRect, showFineRotationGrid: Boolean) {
    val dash = PathEffect.dashPathEffect(floatArrayOf(4.dp.toPx(), 4.dp.toPx()), 0f)
    val thirdsColor = Color.White.copy(alpha = 0.65f)
    val thirdsStroke = 0.75.dp.toPx()

    for (i in 1..2) {
        val x = cropPx.left + cropPx.width * (i / 3f)
        drawLine(thirdsColor, Offset(x, cropPx.top), Offset(x, cropPx.bottom), thirdsStroke, pathEffect = dash)
        val y = cropPx.top + cropPx.height * (i / 3f)
        drawLine(thirdsColor, Offset(cropPx.left, y), Offset(cropPx.right, y), thirdsStroke, pathEffect = dash)
    }

    if (showFineRotationGrid) {
        val fineColor = Color.White.copy(alpha = 0.30f)
        val fineStroke = 0.5.dp.toPx()
        for (i in 1..5) {
            if (i == 2 || i == 4) continue
            val x = cropPx.left + cropPx.width * (i / 6f)
            drawLine(fineColor, Offset(x, cropPx.top), Offset(x, cropPx.bottom), fineStroke)
            val y = cropPx.top + cropPx.height * (i / 6f)
            drawLine(fineColor, Offset(cropPx.left, y), Offset(cropPx.right, y), fineStroke)
        }
    }
}

private fun DrawScope.drawCropFrameAndHandles(cropPx: PixelRect) {
    val boxTopLeft = Offset(cropPx.left, cropPx.top)
    val boxSize = Size(cropPx.width, cropPx.height)
    val haloColor = Color.Black.copy(alpha = 0.55f)

    // Border + subtle shadow halo
    drawRect(haloColor, boxTopLeft, boxSize, style = Stroke(width = 2.5.dp.toPx()))
    drawRect(Color.White, boxTopLeft, boxSize, style = Stroke(width = 1.5.dp.toPx()))

    // 4 Edge Capsules
    val capsuleLen = minOf(26.dp.toPx(), cropPx.width * 0.45f, cropPx.height * 0.45f)
    val capsuleThick = 4.5.dp.toPx()
    val cornerRadius = CornerRadius(capsuleThick * 0.5f, capsuleThick * 0.5f)
    val midX = cropPx.centerX
    val midY = cropPx.centerY

    val capsules = listOf(
        Offset(midX - capsuleLen * 0.5f, cropPx.top - capsuleThick * 0.5f) to Size(capsuleLen, capsuleThick),
        Offset(midX - capsuleLen * 0.5f, cropPx.bottom - capsuleThick * 0.5f) to Size(capsuleLen, capsuleThick),
        Offset(cropPx.left - capsuleThick * 0.5f, midY - capsuleLen * 0.5f) to Size(capsuleThick, capsuleLen),
        Offset(cropPx.right - capsuleThick * 0.5f, midY - capsuleLen * 0.5f) to Size(capsuleThick, capsuleLen)
    )
    for ((pos, capSize) in capsules) {
        drawRoundRect(haloColor, pos, capSize, cornerRadius, style = Stroke(width = 1.5.dp.toPx()))
        drawRoundRect(Color.White, pos, capSize, cornerRadius)
    }

    // 4 Corner L-Brackets
    val arm = minOf(20.dp.toPx(), cropPx.width * 0.35f, cropPx.height * 0.35f)
    val bracketPath = Path().apply {
        moveTo(cropPx.left, cropPx.top + arm)
        lineTo(cropPx.left, cropPx.top)
        lineTo(cropPx.left + arm, cropPx.top)

        moveTo(cropPx.right - arm, cropPx.top)
        lineTo(cropPx.right, cropPx.top)
        lineTo(cropPx.right, cropPx.top + arm)

        moveTo(cropPx.left, cropPx.bottom - arm)
        lineTo(cropPx.left, cropPx.bottom)
        lineTo(cropPx.left + arm, cropPx.bottom)

        moveTo(cropPx.right - arm, cropPx.bottom)
        lineTo(cropPx.right, cropPx.bottom)
        lineTo(cropPx.right, cropPx.bottom - arm)
    }
    drawPath(bracketPath, haloColor, style = Stroke(width = 5.dp.toPx(), cap = StrokeCap.Square))
    drawPath(bracketPath, Color.White, style = Stroke(width = 3.5.dp.toPx(), cap = StrokeCap.Square))
}
