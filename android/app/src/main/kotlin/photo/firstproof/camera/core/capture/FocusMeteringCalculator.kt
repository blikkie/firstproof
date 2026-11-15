package photo.firstproof.camera.core.capture

import android.graphics.Rect
import android.graphics.RectF
import android.hardware.camera2.params.MeteringRectangle
import kotlin.math.roundToInt

/**
 * FocusMeteringCalculator handles coordinate transformations between the normalized
 * Compose viewfinder space (0.0..1.0, 0.0..1.0) and the Android Camera2 sensor active array
 * pixel space (accounting for sensor orientation, front/back facing, and in-sensor crop).
 */
object FocusMeteringCalculator {

    /**
     * Converts a normalized viewfinder touch coordinate [normalizedX, normalizedY] (each in 0.0..1.0)
     * into a Camera2 [MeteringRectangle] mapped to the sensor's active array and current crop region.
     *
     * @param normalizedX Horizontal touch position in viewfinder (0.0 = left, 1.0 = right).
     * @param normalizedY Vertical touch position in viewfinder (0.0 = top, 1.0 = bottom).
     * @param cropRegion The current [CaptureRequest.SCALER_CROP_REGION] on the sensor active array.
     * @param sensorOrientation The camera sensor orientation in degrees (typically 90 or 270).
     * @param isFrontFacing Whether the camera is front-facing (which requires horizontal mirroring).
     * @param boxSizePercent Fraction of crop dimension for the metering box (e.g. 0.12f for 12%).
     * @param weight Metering weight (1 to 1000).
     */
    fun calculateMeteringBounds(
        normalizedX: Float,
        normalizedY: Float,
        cropRegion: Rect,
        sensorOrientation: Int,
        isFrontFacing: Boolean = false,
        boxSizePercent: Float = 0.12f
    ): Rect {
        val (sensorU, sensorV) = mapNormalizedViewfinderToSensor(
            normalizedX.coerceIn(0f, 1f),
            normalizedY.coerceIn(0f, 1f),
            sensorOrientation,
            isFrontFacing
        )

        val centerX = cropRegion.left + (sensorU * cropRegion.width()).roundToInt()
        val centerY = cropRegion.top + (sensorV * cropRegion.height()).roundToInt()

        val boxWidth = (cropRegion.width() * boxSizePercent).roundToInt().coerceIn(32, cropRegion.width().coerceAtLeast(32))
        val boxHeight = (cropRegion.height() * boxSizePercent).roundToInt().coerceIn(32, cropRegion.height().coerceAtLeast(32))

        val maxLeft = (cropRegion.right - boxWidth).coerceAtLeast(cropRegion.left)
        val maxTop = (cropRegion.bottom - boxHeight).coerceAtLeast(cropRegion.top)

        val left = (centerX - boxWidth / 2).coerceIn(cropRegion.left, maxLeft)
        val top = (centerY - boxHeight / 2).coerceIn(cropRegion.top, maxTop)
        val right = (left + boxWidth).coerceAtMost(cropRegion.right)
        val bottom = (top + boxHeight).coerceAtMost(cropRegion.bottom)

        return Rect(left, top, right, bottom)
    }

    /**
     * Converts a normalized viewfinder touch coordinate [normalizedX, normalizedY] (each in 0.0..1.0)
     * into a Camera2 [MeteringRectangle] mapped to the sensor's active array and current crop region.
     */
    fun calculateMeteringRectangle(
        normalizedX: Float,
        normalizedY: Float,
        cropRegion: Rect,
        sensorOrientation: Int,
        isFrontFacing: Boolean = false,
        boxSizePercent: Float = 0.12f,
        weight: Int = MeteringRectangle.METERING_WEIGHT_MAX
    ): MeteringRectangle {
        val bounds = calculateMeteringBounds(
            normalizedX,
            normalizedY,
            cropRegion,
            sensorOrientation,
            isFrontFacing,
            boxSizePercent
        )
        return MeteringRectangle(bounds, weight.coerceIn(1, 1000))
    }

    /**
     * Maps normalized viewfinder coordinates (0..1, 0..1) to normalized sensor coordinates (0..1, 0..1).
     */
    fun mapNormalizedViewfinderToSensor(
        u: Float,
        v: Float,
        sensorOrientation: Int,
        isFrontFacing: Boolean = false
    ): Pair<Float, Float> {
        val inputU = if (isFrontFacing) 1.0f - u else u
        val inputV = v

        return when (sensorOrientation % 360) {
            90 -> Pair(1.0f - inputV, inputU)
            180 -> Pair(1.0f - inputU, 1.0f - inputV)
            270 -> Pair(inputV, 1.0f - inputU)
            else -> Pair(inputU, inputV) // 0 degrees
        }
    }

    /**
     * Maps normalized sensor coordinates (0..1, 0..1) to normalized viewfinder coordinates (0..1, 0..1).
     * Used for mapping detected face coordinates from Camera2 back to the UI.
     */
    fun mapNormalizedSensorToViewfinder(
        sensorU: Float,
        sensorV: Float,
        sensorOrientation: Int,
        isFrontFacing: Boolean = false
    ): Pair<Float, Float> {
        val (uRotated, vRotated) = when (sensorOrientation % 360) {
            90 -> Pair(sensorV, 1.0f - sensorU)
            180 -> Pair(1.0f - sensorU, 1.0f - sensorV)
            270 -> Pair(1.0f - sensorV, sensorU)
            else -> Pair(sensorU, sensorV)
        }

        val finalU = if (isFrontFacing) 1.0f - uRotated else uRotated
        return Pair(finalU.coerceIn(0f, 1f), vRotated.coerceIn(0f, 1f))
    }

    /**
     * Maps a sensor-space face bounding box [sensorRect] into normalized viewfinder bounds (0..1, 0..1).
     */
    fun mapSensorRectToViewfinder(
        sensorRect: Rect,
        cropRegion: Rect,
        sensorOrientation: Int,
        isFrontFacing: Boolean = false
    ): RectF {
        val normLeft = (sensorRect.left - cropRegion.left).toFloat() / cropRegion.width().toFloat()
        val normTop = (sensorRect.top - cropRegion.top).toFloat() / cropRegion.height().toFloat()
        val normRight = (sensorRect.right - cropRegion.left).toFloat() / cropRegion.width().toFloat()
        val normBottom = (sensorRect.bottom - cropRegion.top).toFloat() / cropRegion.height().toFloat()

        val (p1x, p1y) = mapNormalizedSensorToViewfinder(normLeft, normTop, sensorOrientation, isFrontFacing)
        val (p2x, p2y) = mapNormalizedSensorToViewfinder(normRight, normBottom, sensorOrientation, isFrontFacing)

        val left = minOf(p1x, p2x)
        val top = minOf(p1y, p2y)
        val right = maxOf(p1x, p2x)
        val bottom = maxOf(p1y, p2y)

        return RectF(left, top, right, bottom)
    }
}
