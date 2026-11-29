package photo.firstproof.camera.core.darkroom

import uniffi.firstproof_core.calculateTargetCropRatio
import uniffi.firstproof_engine.CropAspectRatioPreset
import kotlin.math.abs
import kotlin.math.atan2
import kotlin.math.hypot

/**
 * Axis-aligned normalized rectangle in `[0.0, 1.0]` coordinates.
 * Used both in unrotated Sensor UV space (`EditSettings.cropLeft..Bottom`) and Display Space.
 */
data class NormalizedCropRect(
    val left: Float,
    val top: Float,
    val right: Float,
    val bottom: Float
) {
    val width: Float get() = right - left
    val height: Float get() = bottom - top
    val centerX: Float get() = (left + right) * 0.5f
    val centerY: Float get() = (top + bottom) * 0.5f
    val isFullFrame: Boolean
        get() = left <= 0.001f && top <= 0.001f && right >= 0.999f && bottom >= 0.999f

    companion object {
        val FULL = NormalizedCropRect(0.0f, 0.0f, 1.0f, 1.0f)
    }
}

/**
 * Pixel-space rectangle inside the stationary viewport container.
 */
data class PixelRect(
    val left: Float,
    val top: Float,
    val right: Float,
    val bottom: Float
) {
    val width: Float get() = right - left
    val height: Float get() = bottom - top
    val centerX: Float get() = (left + right) * 0.5f
    val centerY: Float get() = (top + bottom) * 0.5f

    fun contains(px: Float, py: Float): Boolean =
        px >= left && px <= right && py >= top && py <= bottom
}

enum class CropDragHandle {
    TOP_LEFT,
    TOP_RIGHT,
    BOTTOM_LEFT,
    BOTTOM_RIGHT,
    TOP,
    BOTTOM,
    LEFT,
    RIGHT,
    INSIDE,
    ROTATE
}

/**
 * Pure JVM-testable geometry, hit-testing, aspect-constraint, and sensor/display projection math
 * for interactive crop and straighten editing, matching macOS `CropOverlayView.swift` and Web `CropController.ts`.
 */
object CropOverlayMath {

    const val MIN_CROP_SIZE = 0.05f

    fun displayAspectRatio(texWidth: Int, texHeight: Int, rotationDegrees: Int): Float {
        val rot = ((rotationDegrees % 360) + 360) % 360
        val isOrthogonal = rot == 90 || rot == 270
        val dispW = maxOf(1, if (isOrthogonal) texHeight else texWidth).toFloat()
        val dispH = maxOf(1, if (isOrthogonal) texWidth else texHeight).toFloat()
        return dispW / dispH
    }

    fun computeImageRect(
        viewWidth: Float,
        viewHeight: Float,
        texWidth: Int,
        texHeight: Int,
        rotationDegrees: Int
    ): PixelRect {
        val imgAspect = displayAspectRatio(texWidth, texHeight, rotationDegrees)
        val viewW = maxOf(1.0f, viewWidth)
        val viewH = maxOf(1.0f, viewHeight)
        val viewAspect = viewW / viewH

        val baseRenderW: Float
        val baseRenderH: Float
        if (viewAspect > imgAspect) {
            baseRenderH = viewH
            baseRenderW = viewH * imgAspect
        } else {
            baseRenderW = viewW
            baseRenderH = viewW / maxOf(imgAspect, 0.001f)
        }
        val renderW = baseRenderW * DarkroomGeometry.CROP_MODE_FIT_MARGIN_SCALE
        val renderH = baseRenderH * DarkroomGeometry.CROP_MODE_FIT_MARGIN_SCALE
        val left = (viewW - renderW) * 0.5f
        val top = (viewH - renderH) * 0.5f
        return PixelRect(left, top, left + renderW, top + renderH)
    }

    /**
     * Projects an unrotated sensor-space crop rectangle (`EditSettings.cropLeft..Bottom`)
     * into upright screen-display coordinates `[0.0, 1.0]` using `DarkroomGeometry.calculateQuadUVs`.
     */
    fun sensorToDisplay(
        sensorRect: NormalizedCropRect,
        rotationDegrees: Int,
        flipHorizontal: Boolean,
        flipVertical: Boolean
    ): NormalizedCropRect {
        val uvs = DarkroomGeometry.calculateQuadUVs(rotationDegrees, flipHorizontal, flipVertical)
        val dXx = uvs.trX - uvs.tlX
        val dXy = uvs.trY - uvs.tlY
        val dYx = uvs.blX - uvs.tlX
        val dYy = uvs.blY - uvs.tlY

        val x1 = (sensorRect.left - uvs.tlX) * dXx + (sensorRect.top - uvs.tlY) * dXy
        val y1 = (sensorRect.left - uvs.tlX) * dYx + (sensorRect.top - uvs.tlY) * dYy
        val x2 = (sensorRect.right - uvs.tlX) * dXx + (sensorRect.bottom - uvs.tlY) * dXy
        val y2 = (sensorRect.right - uvs.tlX) * dYx + (sensorRect.bottom - uvs.tlY) * dYy

        return NormalizedCropRect(
            left = minOf(x1, x2).coerceIn(0.0f, 1.0f),
            top = minOf(y1, y2).coerceIn(0.0f, 1.0f),
            right = maxOf(x1, x2).coerceIn(0.0f, 1.0f),
            bottom = maxOf(y1, y2).coerceIn(0.0f, 1.0f)
        )
    }

    /**
     * Converts an upright screen-display crop rectangle back into unrotated sensor UV coordinates
     * (`EditSettings.cropLeft..Bottom`).
     */
    fun displayToSensor(
        displayRect: NormalizedCropRect,
        rotationDegrees: Int,
        flipHorizontal: Boolean,
        flipVertical: Boolean
    ): NormalizedCropRect {
        val uvs = DarkroomGeometry.calculateQuadUVs(rotationDegrees, flipHorizontal, flipVertical)
        val dXx = uvs.trX - uvs.tlX
        val dXy = uvs.trY - uvs.tlY
        val dYx = uvs.blX - uvs.tlX
        val dYy = uvs.blY - uvs.tlY

        val u1 = uvs.tlX + displayRect.left * dXx + displayRect.top * dYx
        val v1 = uvs.tlY + displayRect.left * dXy + displayRect.top * dYy
        val u2 = uvs.tlX + displayRect.right * dXx + displayRect.bottom * dYx
        val v2 = uvs.tlY + displayRect.right * dXy + displayRect.bottom * dYy

        return NormalizedCropRect(
            left = minOf(u1, u2).coerceIn(0.0f, 1.0f),
            top = minOf(v1, v2).coerceIn(0.0f, 1.0f),
            right = maxOf(u1, u2).coerceIn(0.0f, 1.0f),
            bottom = maxOf(v1, v2).coerceIn(0.0f, 1.0f)
        )
    }

    /**
     * Returns `-1f` when an odd number of mirrors (H or V) invert screen-to-sensor rotation parity,
     * otherwise `+1f`. Pure rotations have determinant `+1f`.
     */
    fun straightenHandedness(
        rotationDegrees: Int,
        flipHorizontal: Boolean,
        flipVertical: Boolean
    ): Float {
        val uvs = DarkroomGeometry.calculateQuadUVs(rotationDegrees, flipHorizontal, flipVertical)
        val dXx = uvs.trX - uvs.tlX
        val dXy = uvs.trY - uvs.tlY
        val dYx = uvs.blX - uvs.tlX
        val dYy = uvs.blY - uvs.tlY
        val det = dXx * dYy - dXy * dYx
        return if (det < 0.0f) -1.0f else 1.0f
    }

    fun cropPixelRect(imageRect: PixelRect, displayCrop: NormalizedCropRect): PixelRect = PixelRect(
        left = imageRect.left + displayCrop.left * imageRect.width,
        top = imageRect.top + displayCrop.top * imageRect.height,
        right = imageRect.left + displayCrop.right * imageRect.width,
        bottom = imageRect.top + displayCrop.bottom * imageRect.height
    )

    fun resolveHitHandle(
        px: Float,
        py: Float,
        cropPx: PixelRect,
        cornerRadiusPx: Float,
        edgeRadiusPx: Float
    ): CropDragHandle {
        val corners = listOf(
            CropDragHandle.TOP_LEFT to hypot(px - cropPx.left, py - cropPx.top),
            CropDragHandle.TOP_RIGHT to hypot(px - cropPx.right, py - cropPx.top),
            CropDragHandle.BOTTOM_LEFT to hypot(px - cropPx.left, py - cropPx.bottom),
            CropDragHandle.BOTTOM_RIGHT to hypot(px - cropPx.right, py - cropPx.bottom)
        )
        val nearestCorner = corners.minByOrNull { it.second }
        if (nearestCorner != null && nearestCorner.second <= cornerRadiusPx) {
            return nearestCorner.first
        }

        val edges = listOfNotNull(
            CropDragHandle.TOP.takeIf {
                abs(py - cropPx.top) <= edgeRadiusPx && px >= cropPx.left && px <= cropPx.right
            }?.let { it to abs(py - cropPx.top) },
            CropDragHandle.BOTTOM.takeIf {
                abs(py - cropPx.bottom) <= edgeRadiusPx && px >= cropPx.left && px <= cropPx.right
            }?.let { it to abs(py - cropPx.bottom) },
            CropDragHandle.LEFT.takeIf {
                abs(px - cropPx.left) <= edgeRadiusPx && py >= cropPx.top && py <= cropPx.bottom
            }?.let { it to abs(px - cropPx.left) },
            CropDragHandle.RIGHT.takeIf {
                abs(px - cropPx.right) <= edgeRadiusPx && py >= cropPx.top && py <= cropPx.bottom
            }?.let { it to abs(px - cropPx.right) }
        )
        val nearestEdge = edges.minByOrNull { it.second }
        if (nearestEdge != null) {
            return nearestEdge.first
        }

        return if (cropPx.contains(px, py)) CropDragHandle.INSIDE else CropDragHandle.ROTATE
    }

    fun isCropPortrait(displayCrop: NormalizedCropRect, displayAspect: Float): Boolean {
        if (displayCrop.isFullFrame) {
            return displayAspect < 1.0f
        }
        return (displayCrop.width * displayAspect) < displayCrop.height
    }

    fun resolveTargetDisplayRatio(
        preset: CropAspectRatioPreset,
        displayCrop: NormalizedCropRect,
        displayAspect: Float
    ): Float? {
        if (preset == CropAspectRatioPreset.FREEFORM) return null
        val isPortrait = isCropPortrait(displayCrop, displayAspect)
        return calculateTargetCropRatio(preset, displayAspect, isPortrait)
    }

    fun presetDisplayLabel(preset: CropAspectRatioPreset, isPortrait: Boolean): String = when (preset) {
        CropAspectRatioPreset.ORIGINAL -> "Orig"
        CropAspectRatioPreset.FREEFORM -> "Free"
        CropAspectRatioPreset.SQUARE -> "1:1"
        CropAspectRatioPreset.FOUR_THREE -> if (isPortrait) "3:4" else "4:3"
        CropAspectRatioPreset.THREE_TWO -> if (isPortrait) "2:3" else "3:2"
        CropAspectRatioPreset.SIXTEEN_NINE -> if (isPortrait) "9:16" else "16:9"
    }

    fun applyDrag(
        handle: CropDragHandle,
        start: NormalizedCropRect,
        deltaU: Float,
        deltaV: Float,
        displayAspect: Float,
        targetDisplayRatio: Float?
    ): NormalizedCropRect {
        if (handle == CropDragHandle.ROTATE) return start
        if (handle == CropDragHandle.INSIDE) {
            val w = start.width
            val h = start.height
            val newLeft = (start.left + deltaU).coerceIn(0.0f, maxOf(0.0f, 1.0f - w))
            val newTop = (start.top + deltaV).coerceIn(0.0f, maxOf(0.0f, 1.0f - h))
            return NormalizedCropRect(newLeft, newTop, newLeft + w, newTop + h)
        }

        return if (targetDisplayRatio != null) {
            applyAspectLockedDrag(handle, start, deltaU, deltaV, displayAspect, targetDisplayRatio)
        } else {
            applyFreeformDrag(handle, start, deltaU, deltaV)
        }
    }

    private fun applyAspectLockedDrag(
        handle: CropDragHandle,
        start: NormalizedCropRect,
        deltaU: Float,
        deltaV: Float,
        displayAspect: Float,
        targetDisplayRatio: Float
    ): NormalizedCropRect {
        val normRatio = maxOf(targetDisplayRatio / maxOf(displayAspect, 0.001f), 0.001f)
        val w0 = start.width
        val h0 = start.height
        val xCenter = start.centerX
        val yCenter = start.centerY

        return when (handle) {
            CropDragHandle.RIGHT -> {
                val maxW = maxOf(0.01f, minOf(1.0f - start.left, 2.0f * minOf(yCenter, 1.0f - yCenter) * normRatio))
                val newW = (w0 + deltaU).coerceIn(minOf(MIN_CROP_SIZE, maxW), maxW)
                val newH = newW / normRatio
                NormalizedCropRect(
                    left = start.left,
                    top = (yCenter - newH * 0.5f).coerceIn(0.0f, 1.0f),
                    right = (start.left + newW).coerceIn(0.0f, 1.0f),
                    bottom = (yCenter + newH * 0.5f).coerceIn(0.0f, 1.0f)
                )
            }

            CropDragHandle.LEFT -> {
                val maxW = maxOf(0.01f, minOf(start.right, 2.0f * minOf(yCenter, 1.0f - yCenter) * normRatio))
                val newW = (w0 - deltaU).coerceIn(minOf(MIN_CROP_SIZE, maxW), maxW)
                val newH = newW / normRatio
                NormalizedCropRect(
                    left = (start.right - newW).coerceIn(0.0f, 1.0f),
                    top = (yCenter - newH * 0.5f).coerceIn(0.0f, 1.0f),
                    right = start.right,
                    bottom = (yCenter + newH * 0.5f).coerceIn(0.0f, 1.0f)
                )
            }

            CropDragHandle.BOTTOM -> {
                val maxH = maxOf(0.01f, minOf(1.0f - start.top, 2.0f * minOf(xCenter, 1.0f - xCenter) / normRatio))
                val newH = (h0 + deltaV).coerceIn(minOf(MIN_CROP_SIZE, maxH), maxH)
                val newW = newH * normRatio
                NormalizedCropRect(
                    left = (xCenter - newW * 0.5f).coerceIn(0.0f, 1.0f),
                    top = start.top,
                    right = (xCenter + newW * 0.5f).coerceIn(0.0f, 1.0f),
                    bottom = (start.top + newH).coerceIn(0.0f, 1.0f)
                )
            }

            CropDragHandle.TOP -> {
                val maxH = maxOf(0.01f, minOf(start.bottom, 2.0f * minOf(xCenter, 1.0f - xCenter) / normRatio))
                val newH = (h0 - deltaV).coerceIn(minOf(MIN_CROP_SIZE, maxH), maxH)
                val newW = newH * normRatio
                NormalizedCropRect(
                    left = (xCenter - newW * 0.5f).coerceIn(0.0f, 1.0f),
                    top = (start.bottom - newH).coerceIn(0.0f, 1.0f),
                    right = (xCenter + newW * 0.5f).coerceIn(0.0f, 1.0f),
                    bottom = start.bottom
                )
            }

            CropDragHandle.BOTTOM_RIGHT -> {
                val delta = (deltaU + deltaV * normRatio) * 0.5f
                val maxW = maxOf(0.01f, minOf(1.0f - start.left, (1.0f - start.top) * normRatio))
                val newW = (w0 + delta).coerceIn(minOf(MIN_CROP_SIZE, maxW), maxW)
                val newH = newW / normRatio
                NormalizedCropRect(
                    left = start.left,
                    top = start.top,
                    right = (start.left + newW).coerceIn(0.0f, 1.0f),
                    bottom = (start.top + newH).coerceIn(0.0f, 1.0f)
                )
            }

            CropDragHandle.TOP_RIGHT -> {
                val delta = (deltaU - deltaV * normRatio) * 0.5f
                val maxW = maxOf(0.01f, minOf(1.0f - start.left, start.bottom * normRatio))
                val newW = (w0 + delta).coerceIn(minOf(MIN_CROP_SIZE, maxW), maxW)
                val newH = newW / normRatio
                NormalizedCropRect(
                    left = start.left,
                    top = (start.bottom - newH).coerceIn(0.0f, 1.0f),
                    right = (start.left + newW).coerceIn(0.0f, 1.0f),
                    bottom = start.bottom
                )
            }

            CropDragHandle.BOTTOM_LEFT -> {
                val delta = (-deltaU + deltaV * normRatio) * 0.5f
                val maxW = maxOf(0.01f, minOf(start.right, (1.0f - start.top) * normRatio))
                val newW = (w0 + delta).coerceIn(minOf(MIN_CROP_SIZE, maxW), maxW)
                val newH = newW / normRatio
                NormalizedCropRect(
                    left = (start.right - newW).coerceIn(0.0f, 1.0f),
                    top = start.top,
                    right = start.right,
                    bottom = (start.top + newH).coerceIn(0.0f, 1.0f)
                )
            }

            CropDragHandle.TOP_LEFT -> {
                val delta = (-deltaU - deltaV * normRatio) * 0.5f
                val maxW = maxOf(0.01f, minOf(start.right, start.bottom * normRatio))
                val newW = (w0 + delta).coerceIn(minOf(MIN_CROP_SIZE, maxW), maxW)
                val newH = newW / normRatio
                NormalizedCropRect(
                    left = (start.right - newW).coerceIn(0.0f, 1.0f),
                    top = (start.bottom - newH).coerceIn(0.0f, 1.0f),
                    right = start.right,
                    bottom = start.bottom
                )
            }

            else -> start
        }
    }

    private fun applyFreeformDrag(
        handle: CropDragHandle,
        start: NormalizedCropRect,
        deltaU: Float,
        deltaV: Float
    ): NormalizedCropRect = when (handle) {
        CropDragHandle.TOP -> start.copy(
            top = (start.top + deltaV).coerceIn(0.0f, start.bottom - MIN_CROP_SIZE)
        )

        CropDragHandle.BOTTOM -> start.copy(
            bottom = (start.bottom + deltaV).coerceIn(start.top + MIN_CROP_SIZE, 1.0f)
        )

        CropDragHandle.LEFT -> start.copy(
            left = (start.left + deltaU).coerceIn(0.0f, start.right - MIN_CROP_SIZE)
        )

        CropDragHandle.RIGHT -> start.copy(
            right = (start.right + deltaU).coerceIn(start.left + MIN_CROP_SIZE, 1.0f)
        )

        CropDragHandle.TOP_LEFT -> start.copy(
            left = (start.left + deltaU).coerceIn(0.0f, start.right - MIN_CROP_SIZE),
            top = (start.top + deltaV).coerceIn(0.0f, start.bottom - MIN_CROP_SIZE)
        )

        CropDragHandle.TOP_RIGHT -> start.copy(
            right = (start.right + deltaU).coerceIn(start.left + MIN_CROP_SIZE, 1.0f),
            top = (start.top + deltaV).coerceIn(0.0f, start.bottom - MIN_CROP_SIZE)
        )

        CropDragHandle.BOTTOM_LEFT -> start.copy(
            left = (start.left + deltaU).coerceIn(0.0f, start.right - MIN_CROP_SIZE),
            bottom = (start.bottom + deltaV).coerceIn(start.top + MIN_CROP_SIZE, 1.0f)
        )

        CropDragHandle.BOTTOM_RIGHT -> start.copy(
            right = (start.right + deltaU).coerceIn(start.left + MIN_CROP_SIZE, 1.0f),
            bottom = (start.bottom + deltaV).coerceIn(start.top + MIN_CROP_SIZE, 1.0f)
        )

        else -> start
    }

    fun computeStraightenDegrees(
        startX: Float,
        startY: Float,
        currentX: Float,
        currentY: Float,
        centerX: Float,
        centerY: Float,
        startStraightenDegrees: Float,
        handedness: Float = 1.0f
    ): Float {
        val startAngle = atan2(startY - centerY, startX - centerX)
        val currentAngle = atan2(currentY - centerY, currentX - centerX)
        var deltaDeg = ((currentAngle - startAngle) * 180.0 / Math.PI).toFloat()
        if (deltaDeg > 180.0f) deltaDeg -= 360.0f
        if (deltaDeg < -180.0f) deltaDeg += 360.0f
        return (startStraightenDegrees + deltaDeg * handedness).coerceIn(-45.0f, 45.0f)
    }

    fun fitDisplayCropToAspect(
        current: NormalizedCropRect,
        targetDisplayAspect: Float,
        displayAspect: Float
    ): NormalizedCropRect {
        val safeDispAspect = maxOf(displayAspect, 0.001f)
        val currentPhotoAspect = (current.width / maxOf(current.height, 0.001f)) * safeDispAspect
        val rCurr = currentPhotoAspect / safeDispAspect
        val maxWCurr = if (rCurr >= 1.0f) 1.0f else rCurr
        val maxHCurr = if (rCurr >= 1.0f) 1.0f / maxOf(rCurr, 0.001f) else 1.0f
        val rawScale = minOf(current.width / maxOf(maxWCurr, 0.001f), current.height / maxOf(maxHCurr, 0.001f), 1.0f)
        val scale = if (rawScale > 0.995f) 1.0f else rawScale

        val rTarget = targetDisplayAspect / safeDispAspect
        val maxWTarget = if (rTarget >= 1.0f) 1.0f else rTarget
        val maxHTarget = if (rTarget >= 1.0f) 1.0f / maxOf(rTarget, 0.001f) else 1.0f

        val newW = minOf(scale * maxWTarget, 1.0f).coerceAtLeast(MIN_CROP_SIZE)
        val newH = minOf(scale * maxHTarget, 1.0f).coerceAtLeast(MIN_CROP_SIZE)

        val newLeft = maxOf(current.centerX - newW * 0.5f, 0.0f)
        val newRight = minOf(newLeft + newW, 1.0f)
        val finalLeft = maxOf(newRight - newW, 0.0f)

        val newTop = maxOf(current.centerY - newH * 0.5f, 0.0f)
        val newBottom = minOf(newTop + newH, 1.0f)
        val finalTop = maxOf(newBottom - newH, 0.0f)

        return NormalizedCropRect(finalLeft, finalTop, newRight, newBottom)
    }

    fun flipDisplayCropOrientation(
        current: NormalizedCropRect,
        displayAspect: Float
    ): NormalizedCropRect {
        val safeDispAspect = maxOf(displayAspect, 0.001f)
        val currentPhotoAspect = (current.width / maxOf(current.height, 0.001f)) * safeDispAspect
        val targetPhotoAspect = 1.0f / maxOf(currentPhotoAspect, 0.001f)
        return fitDisplayCropToAspect(current, targetPhotoAspect, safeDispAspect)
    }
}
