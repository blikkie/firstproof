package photo.firstproof.camera.ui.edit

import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.calculateCentroid
import androidx.compose.foundation.gestures.calculatePan
import androidx.compose.foundation.gestures.calculateZoom
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.positionChanged
import androidx.compose.ui.unit.IntSize
import photo.firstproof.camera.core.darkroom.CanvasSwipeAction
import photo.firstproof.camera.core.darkroom.DarkroomViewportZoom

/**
 * Unified darkroom canvas gesture recognizer handling pinch-to-zoom, 1-finger panning when zoomed,
 * double-tap zoom toggle, press-and-hold Original Peek, and unzoomed horizontal photo navigation
 * inside a single `pointerInput` pass so competing gesture detectors never drop multi-touch pinches.
 */
internal fun Modifier.darkroomCanvasGestures(
    itemStem: String,
    getIsTextureLoaded: () -> Boolean,
    getScale: () -> Float,
    onTransform: (centroid: Offset, pan: Offset, zoom: Float, size: IntSize) -> Unit,
    onDoubleTap: (tapOffset: Offset, size: IntSize) -> Unit,
    onPeekingOriginalChange: (Boolean) -> Unit,
    onNavigateNext: () -> Unit,
    onNavigatePrevious: () -> Unit,
    onHaptic: (HapticFeedbackType) -> Unit
): Modifier = this.pointerInput(itemStem) {
    var lastTapTimeMs = 0L
    var lastTapPos = Offset.Zero

    awaitEachGesture {
        val firstDown = awaitFirstDown(requireUnconsumed = false)
        val startScale = getScale()
        val downNano = System.nanoTime()
        var moved = false
        var usedMultiTouch = false
        var peeking = false
        var totalDragX = 0f
        var totalDragY = 0f

        try {
            while (true) {
                val event = if (!moved && !usedMultiTouch && !peeking && getIsTextureLoaded()) {
                    val remainingMs = 250L - ((System.nanoTime() - downNano) / 1_000_000L)
                    if (remainingMs <= 0L) {
                        peeking = true
                        onHaptic(HapticFeedbackType.LongPress)
                        onPeekingOriginalChange(true)
                        continue
                    }
                    val awaited = withTimeoutOrNull(remainingMs) {
                        awaitPointerEvent(PointerEventPass.Main)
                    }
                    if (awaited == null) {
                        peeking = true
                        onHaptic(HapticFeedbackType.LongPress)
                        onPeekingOriginalChange(true)
                        continue
                    }
                    awaited
                } else {
                    awaitPointerEvent(PointerEventPass.Main)
                }

                val pressedCount = event.changes.count { it.pressed }
                if (pressedCount == 0) {
                    break
                }

                if (pressedCount >= 2) {
                    if (peeking) {
                        peeking = false
                        onPeekingOriginalChange(false)
                    }
                    usedMultiTouch = true
                    moved = true
                    val zoom = event.calculateZoom()
                    val pan = event.calculatePan()
                    val centroid = event.calculateCentroid(useCurrent = true)
                    if (centroid != Offset.Unspecified && (zoom != 1.0f || pan != Offset.Zero)) {
                        onTransform(centroid, pan, zoom, size)
                    }
                    event.changes.forEach { change ->
                        if (change.positionChanged()) change.consume()
                    }
                } else {
                    if (peeking) {
                        event.changes.forEach { it.consume() }
                    } else {
                        val active = event.changes.first { it.pressed }
                        val pan = event.calculatePan()
                        if (!moved && (active.position - firstDown.position).getDistance() > viewConfiguration.touchSlop) {
                            moved = true
                        }
                        if (moved) {
                            if (getScale() > 1.01f) {
                                if (pan != Offset.Zero) {
                                    onTransform(active.position, pan, 1.0f, size)
                                }
                                active.consume()
                            } else if (!usedMultiTouch) {
                                totalDragX += pan.x
                                totalDragY += pan.y
                                active.consume()
                            }
                        }
                    }
                }
            }

            if (!moved && !usedMultiTouch && !peeking) {
                val nowMs = System.nanoTime() / 1_000_000L
                val withinDoubleTapWindow = (nowMs - lastTapTimeMs) <= viewConfiguration.doubleTapTimeoutMillis
                val nearPreviousTap = (firstDown.position - lastTapPos).getDistance() <= viewConfiguration.touchSlop * 5.0f
                if (withinDoubleTapWindow && nearPreviousTap) {
                    lastTapTimeMs = 0L
                    onHaptic(HapticFeedbackType.LongPress)
                    onDoubleTap(firstDown.position, size)
                } else {
                    lastTapTimeMs = nowMs
                    lastTapPos = firstDown.position
                }
            } else if (!usedMultiTouch && !peeking) {
                when (
                    DarkroomViewportZoom.classifySingleFingerSwipe(
                        totalDragX = totalDragX,
                        totalDragY = totalDragY,
                        startScale = startScale,
                        usedMultiTouch = usedMultiTouch
                    )
                ) {
                    CanvasSwipeAction.NEXT -> {
                        onHaptic(HapticFeedbackType.TextHandleMove)
                        onNavigateNext()
                    }
                    CanvasSwipeAction.PREVIOUS -> {
                        onHaptic(HapticFeedbackType.TextHandleMove)
                        onNavigatePrevious()
                    }
                    CanvasSwipeAction.NONE -> Unit
                }
            }
        } finally {
            if (peeking) {
                onPeekingOriginalChange(false)
            }
        }
    }
}
