package photo.firstproof.camera.core.focus

import java.util.Locale

/**
 * Optical calculations for lens focus distance diopters and formatting.
 */
object FocusCalculator {

    /**
     * Formats an optical focus distance in diopters (inverse meters, 1/m)
     * into standard photographic notation: infinity ("∞"), meters, or centimeters.
     */
    fun formatFocusDistance(diopters: Float): String {
        return if (diopters <= 0.05f) {
            "∞"
        } else {
            val m = 1.0f / diopters
            if (m >= 1.0f) {
                String.format(Locale.US, "%.1fm", m)
            } else {
                String.format(Locale.US, "%.0fcm", m * 100f)
            }
        }
    }
}
