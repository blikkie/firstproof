package photo.firstproof.camera.core.capture

import android.media.ExifInterface
import android.view.Surface
import kotlin.math.sqrt

/**
 * Centralized sensor geometry, orientation, and optical FOV calculations across
 * Camera2 device lifecycle, viewfinder rendering, and archival storage pipelines.
 */
object DeviceSensorGeometry {

    /**
     * Resolves the 35mm full-frame equivalent focal length from physical sensor dimensions and focal length.
     * Uses diagonal ratio: f_35 = f * (43.2666 / sensor_diagonal).
     */
    fun resolve35MmEquivalent(focalMm: Float, sensorWidthMm: Float, sensorHeightMm: Float): Float {
        if (sensorWidthMm <= 0f || sensorHeightMm <= 0f || focalMm <= 0f) {
            return 26.0f
        }
        val diag = sqrt(sensorWidthMm * sensorWidthMm + sensorHeightMm * sensorHeightMm)
        return focalMm * (43.2666f / diag)
    }

    /**
     * Converts WindowManager display rotation enum into degrees (0, 90, 180, 270).
     */
    fun displayRotationToDegrees(rotation: Int): Int {
        return when (rotation) {
            Surface.ROTATION_90 -> 90
            Surface.ROTATION_180 -> 180
            Surface.ROTATION_270 -> 270
            else -> 0
        }
    }

    /**
     * Quantizes physical orientation angle from OrientationEventListener (0..359 degrees)
     * into cardinal device degrees (0, 90, 180, 270) independently of system display rotation lock.
     *
     * Maps to canonical Surface rotation equivalents:
     * - [45, 135)  -> 270 (Surface.ROTATION_270, landscape right / clockwise)
     * - [135, 225) -> 180 (Surface.ROTATION_180, reverse portrait / upside down)
     * - [225, 315) -> 90 (Surface.ROTATION_90, landscape left / counter-clockwise)
     * - else       -> 0 (Surface.ROTATION_0, portrait)
     */
    fun orientationSensorToDegrees(orientation: Int, fallbackDegrees: Int = 0): Int {
        if (orientation < 0) return fallbackDegrees
        return when (orientation) {
            in 45 until 135 -> 270
            in 135 until 225 -> 180
            in 225 until 315 -> 90
            else -> 0
        }
    }

    /**
     * Computes the canonical Exif orientation tag considering sensor orientation,
     * device rotation, and camera facing (front vs rear).
     *
     * Invariant: Front-facing sensors are mirrored relative to rear sensors:
     * - Front: (sensorOrientation + deviceDegrees) % 360
     * - Rear:  (sensorOrientation - deviceDegrees + 360) % 360
     */
    fun computeExifOrientation(
        sensorOrientation: Int,
        isFrontFacing: Boolean,
        deviceDegrees: Int
    ): Int {
        val degrees = if (isFrontFacing) {
            (sensorOrientation + deviceDegrees) % 360
        } else {
            (sensorOrientation - deviceDegrees + 360) % 360
        }
        return when (degrees) {
            90 -> ExifInterface.ORIENTATION_ROTATE_90
            180 -> ExifInterface.ORIENTATION_ROTATE_180
            270 -> ExifInterface.ORIENTATION_ROTATE_270
            else -> ExifInterface.ORIENTATION_NORMAL
        }
    }

    /**
     * Converts Exif orientation into clockwise rotation degrees for non-destructive edit pipelines.
     */
    fun exifOrientationToDegrees(exifOrientation: Int): Int {
        return when (exifOrientation) {
            ExifInterface.ORIENTATION_ROTATE_90 -> 90
            ExifInterface.ORIENTATION_ROTATE_180 -> 180
            ExifInterface.ORIENTATION_ROTATE_270 -> 270
            else -> 0
        }
    }

    /**
     * Computes the normalized centered crop inset for a given in-sensor zoom crop factor.
     * For 1.0x (uncropped): inset = 0.0f
     * For 2.0x (unbinned center crop): inset = (1 - 1/2) / 2 = 0.25f (bounds [0.25, 0.75])
     */
    fun computeCropInset(cropFactor: Float): Float {
        if (cropFactor <= 1.0f) return 0.0f
        return (1.0f - (1.0f / cropFactor)) / 2.0f
    }
}
