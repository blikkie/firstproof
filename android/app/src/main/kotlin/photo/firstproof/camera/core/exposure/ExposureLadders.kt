package photo.firstproof.camera.core.exposure

import java.util.Locale

/**
 * Standard photographic exposure ladders for manual shutter speed and sensor ISO sensitivity.
 */
object ExposureLadders {

    /**
     * Standard discrete shutter speeds from 30 seconds to 1/32000 second in 1-stop intervals.
     */
    val ShutterSpeeds: List<Pair<Long, String>> = listOf(
        30_000_000_000L to "30s",
        15_000_000_000L to "15s",
        8_000_000_000L to "8s",
        4_000_000_000L to "4s",
        2_000_000_000L to "2s",
        1_000_000_000L to "1s",
        1_000_000_000L / 2L to "1/2",
        1_000_000_000L / 4L to "1/4",
        1_000_000_000L / 8L to "1/8",
        1_000_000_000L / 15L to "1/15",
        1_000_000_000L / 30L to "1/30",
        1_000_000_000L / 60L to "1/60",
        1_000_000_000L / 125L to "1/125",
        1_000_000_000L / 250L to "1/250",
        1_000_000_000L / 500L to "1/500",
        1_000_000_000L / 1000L to "1/1000",
        1_000_000_000L / 2000L to "1/2000",
        1_000_000_000L / 4000L to "1/4000",
        1_000_000_000L / 8000L to "1/8000",
        1_000_000_000L / 16000L to "1/16000",
        1_000_000_000L / 32000L to "1/32000"
    )

    /**
     * Standard 1-stop ISO sensitivity ladder from ISO 50 to ISO 12800.
     */
    val IsoLadder: List<Int> = listOf(50, 100, 200, 400, 800, 1600, 3200, 6400, 12800)

    /**
     * Formats an exposure time in nanoseconds to standard photographic fractional or second strings.
     */
    fun formatShutterSpeed(nanos: Long): String {
        return if (nanos >= 1_000_000_000L) {
            val sec = (nanos.toDouble() / 1_000_000_000.0)
            if (sec % 1.0 == 0.0) "${sec.toInt()}s" else String.format(Locale.US, "%.1fs", sec)
        } else {
            val denom = Math.round(1_000_000_000.0 / nanos)
            "1/$denom"
        }
    }
}
