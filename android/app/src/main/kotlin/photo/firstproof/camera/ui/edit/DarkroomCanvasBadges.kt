package photo.firstproof.camera.ui.edit

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.waitForUpOrCancellation
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import photo.firstproof.camera.core.culling.CullingItem
import photo.firstproof.camera.core.darkroom.DarkroomViewportZoom
import photo.firstproof.camera.ui.common.AccentNeutral
import photo.firstproof.camera.ui.common.PickGreen
import photo.firstproof.camera.ui.common.RejectRed
import photo.firstproof.camera.ui.common.TextSecondary

/**
 * Overlay status pills and quick-peek badges rendered above the darkroom GPU canvas.
 * Extracted to keep [DarkroomCanvas] well under the Kotlin modularity ceiling.
 */
@Composable
internal fun BoxScope.DarkroomCanvasOverlays(
    item: CullingItem?,
    isTextureLoaded: Boolean,
    scale: Float,
    isPeekingOriginal: Boolean,
    isClippingOverlayActive: Boolean,
    isCropModeActive: Boolean,
    onPeekingOriginalChange: (Boolean) -> Unit,
    onResetZoom: () -> Unit = {}
) {
    val haptic = LocalHapticFeedback.current

    // Loupe Zoom Indicator Badge
    AnimatedVisibility(
        visible = scale > 1.05f && !isCropModeActive,
        enter = fadeIn(),
        exit = fadeOut(),
        modifier = Modifier
            .align(Alignment.TopStart)
            .padding(12.dp)
    ) {
        Box(
            modifier = Modifier
                .clip(RoundedCornerShape(4.dp))
                .background(Color.Black.copy(alpha = 0.75f))
                .clickable { onResetZoom() }
                .padding(horizontal = 8.dp, vertical = 4.dp)
        ) {
            Text(
                text = DarkroomViewportZoom.formatZoomBadge(scale),
                color = AccentNeutral,
                fontSize = 11.sp,
                fontWeight = FontWeight.Bold,
                fontFamily = FontFamily.Monospace
            )
        }
    }

    // Before / After Original Peek Badge (Top Center)
    AnimatedVisibility(
        visible = isPeekingOriginal && item != null && isTextureLoaded && !isCropModeActive,
        enter = fadeIn(),
        exit = fadeOut(),
        modifier = Modifier
            .align(Alignment.TopCenter)
            .padding(12.dp)
    ) {
        Box(
            modifier = Modifier
                .clip(RoundedCornerShape(4.dp))
                .background(Color.Black.copy(alpha = 0.75f))
                .padding(horizontal = 8.dp, vertical = 4.dp)
        ) {
            Text(
                text = "ORIGINAL",
                color = AccentNeutral,
                fontSize = 11.sp,
                fontWeight = FontWeight.Bold,
                fontFamily = FontFamily.Monospace
            )
        }
    }

    // Clipping Zebra Overlay Indicator Badge (Bottom Start)
    AnimatedVisibility(
        visible = isClippingOverlayActive && !isPeekingOriginal && !isCropModeActive && item != null && isTextureLoaded,
        enter = fadeIn(),
        exit = fadeOut(),
        modifier = Modifier
            .align(Alignment.BottomStart)
            .padding(12.dp)
    ) {
        Box(
            modifier = Modifier
                .clip(RoundedCornerShape(4.dp))
                .background(Color.Black.copy(alpha = 0.75f))
                .border(1.dp, AccentNeutral, RoundedCornerShape(4.dp))
                .padding(horizontal = 8.dp, vertical = 4.dp)
        ) {
            Text(
                text = "ZEBRA",
                color = AccentNeutral,
                fontSize = 10.sp,
                fontWeight = FontWeight.Bold,
                fontFamily = FontFamily.Monospace
            )
        }
    }

    // Instant Press-and-Hold Original Peek Pill (Bottom Right) — hidden in Crop mode to keep corner handle unobstructed
    if (item != null && isTextureLoaded && !isCropModeActive) {
        Box(
            modifier = Modifier
                .align(Alignment.BottomEnd)
                .padding(12.dp)
                .clip(RoundedCornerShape(6.dp))
                .background(Color.Black.copy(alpha = 0.72f))
                .border(
                    width = 1.dp,
                    color = if (isPeekingOriginal) AccentNeutral else Color(0xFF444444),
                    shape = RoundedCornerShape(6.dp)
                )
                .pointerInput(item.stem) {
                    awaitEachGesture {
                        val down = awaitFirstDown()
                        down.consume()
                        haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                        onPeekingOriginalChange(true)
                        try {
                            waitForUpOrCancellation()
                        } finally {
                            onPeekingOriginalChange(false)
                        }
                    }
                }
                .padding(horizontal = 10.dp, vertical = 5.dp)
        ) {
            Text(
                text = "ORIG",
                color = if (isPeekingOriginal) AccentNeutral else TextSecondary,
                fontSize = 10.sp,
                fontWeight = FontWeight.Bold,
                fontFamily = FontFamily.Monospace
            )
        }
    }

    // Triage Status Flash Badge (Top Right)
    if (item != null && !isCropModeActive && (item.isPick || item.isReject)) {
        Box(
            modifier = Modifier
                .align(Alignment.TopEnd)
                .padding(12.dp)
                .clip(RoundedCornerShape(4.dp))
                .background(if (item.isPick) PickGreen.copy(alpha = 0.85f) else RejectRed.copy(alpha = 0.85f))
                .padding(horizontal = 8.dp, vertical = 4.dp)
        ) {
            Text(
                text = if (item.isPick) "PICKED (P)" else "REJECTED (X)",
                color = Color.Black,
                fontSize = 10.sp,
                fontWeight = FontWeight.Bold,
                fontFamily = FontFamily.Monospace
            )
        }
    }
}
