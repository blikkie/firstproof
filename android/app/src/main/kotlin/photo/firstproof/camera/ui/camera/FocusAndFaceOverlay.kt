package photo.firstproof.camera.ui.camera

import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp
import photo.firstproof.camera.core.capture.CameraService
import photo.firstproof.camera.ui.common.CameraReticleAmber

/**
 * Live optical rangefinder reticle overlay:
 * - Corner bracket tracking on detected sitters/faces
 * - Minimalist crosshair target box on manual tap-to-focus coordinates
 */
@Composable
fun FocusAndFaceOverlay(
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
                CameraService.FocusState.FOCUSED -> Pair(CameraReticleAmber, 1.0f)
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
