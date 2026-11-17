package photo.firstproof.camera.core.exposure

import java.nio.ByteBuffer
import kotlin.math.ln
import kotlin.math.log2
import kotlin.math.roundToInt

/**
 * Ansel Adams Zone System Telemetry & Highlight Anchor Solver.
 *
 * Evaluates scene dynamic range in real time across the 11 classic Ansel Adams zones:
 * - Zone 0: Complete pitch black, maximum paper D-max / sensor noise floor (<= -5.0 EV from Zone V)
 * - Zone I: Near pitch black, slight tonality, no texture (-4.0 EV)
 * - Zone II: First perceptible texture in deep shadows (-3.0 EV)
 * - Zone III: Textured shadow, dark clothing, dark hair (-2.0 EV)
 * - Zone IV: Medium dark skin, dark foliage, landscape shadows (-1.0 EV)
 * - Zone V: 18% Middle Grey, neutral grey card, sunlit dark skin (0.0 EV)
 * - Zone VI: Average Caucasian skin, sunlit stone, concrete (+1.0 EV)
 * - Zone VII: Very light skin, textured snow, white clothing (+2.0 EV)
 * - Zone VIII: Near pure white, faint delicate texture, bright clouds (+3.0 EV)
 * - Zone IX: Pure specular white, specular chrome glints (+4.0 EV)
 * - Zone X: Complete sensor saturation / blown paper base white (>= +5.0 EV)
 *
 * Highlight-Weighted ETTR Anchor:
 * - Evaluates histogram cumulative distribution function (CDF) to locate 99.5th percentile
 *   of textured scene radiance.
 * - Compares against [linearResponseLimit] (sensor non-linearity ceiling, typically 0.96)
 *   to solve the optimal ETTR exposure ratio that anchors bright clouds and high-key textures
 *   directly below sensor saturation.
 */
data class ZoneSystemTelemetry(
    /**
     * Normalized population percentage (0.0..1.0) in each of the 11 Ansel Adams zones (0..10).
     */
    val zoneDistribution: FloatArray,

    /**
     * Estimated scene dynamic range in EV stops (from 1st percentile shadow to 99th percentile highlight).
     */
    val dynamicRangeEv: Float,

    /**
     * Estimated EV position of the 99.5th percentile highlight relative to Zone V (0.0 EV).
     */
    val highlightAnchorEv: Float,

    /**
     * Fraction of sampled pixels currently clipping the sensor ceiling (Zone X).
     */
    val sensorClipFraction: Float,

    /**
     * Fraction of sampled pixels currently buried at or below the shadow noise floor (Zone 0).
     */
    val shadowFloorFraction: Float,

    /**
     * Recommended exposure adjustment ratio for Highlight-Weighted ETTR.
     * 1.0 means perfectly anchored; > 1.0 means headroom exists to expose to the right;
     * < 1.0 means pull back exposure to prevent sensor well clipping.
     */
    val ettrAdjustmentRatio: Float
) {
    override fun equals(other: Any?): Boolean {
        if (this === other) return true
        if (javaClass != other?.javaClass) return false
        other as ZoneSystemTelemetry
        return zoneDistribution.contentEquals(other.zoneDistribution) &&
                dynamicRangeEv == other.dynamicRangeEv &&
                highlightAnchorEv == other.highlightAnchorEv &&
                sensorClipFraction == other.sensorClipFraction &&
                shadowFloorFraction == other.shadowFloorFraction &&
                ettrAdjustmentRatio == other.ettrAdjustmentRatio
    }

    override fun hashCode(): Int {
        var result = zoneDistribution.contentHashCode()
        result = 31 * result + dynamicRangeEv.hashCode()
        result = 31 * result + highlightAnchorEv.hashCode()
        result = 31 * result + sensorClipFraction.hashCode()
        result = 31 * result + shadowFloorFraction.hashCode()
        result = 31 * result + ettrAdjustmentRatio.hashCode()
        return result
    }

    companion object {
        const val NUM_ZONES = 11 // Zones 0..10 (0..X)
        const val MIDDLE_GREY_LUMA_BYTE = 118.0f // 18% middle grey in sRGB preview gamma
        const val DEFAULT_LINEAR_RESPONSE_LIMIT = 0.96f

        /**
         * Analyzes a camera preview Y-plane (luma buffer) or grayscale frame and calculates
         * the live Ansel Adams Zone System distribution and ETTR anchor.
         *
         * @param yBuffer Direct byte buffer containing Y (luminance) channel data.
         * @param width Image width in pixels.
         * @param height Image height in pixels.
         * @param rowStride Row stride in bytes.
         * @param pixelStride Pixel stride in bytes.
         * @param spotX Optional normalized center X for Spot metering (0.0..1.0).
         * @param spotY Optional normalized center Y for Spot metering (0.0..1.0).
         * @param meteringMode The active [MeteringMode].
         * @param linearResponseLimit Sensor non-linearity limit (default 0.96).
         */
        fun analyzeFrame(
            yBuffer: ByteBuffer,
            width: Int,
            height: Int,
            rowStride: Int,
            pixelStride: Int,
            meteringMode: MeteringMode = MeteringMode.MULTI_ZONE,
            spotX: Float = 0.5f,
            spotY: Float = 0.5f,
            linearResponseLimit: Float = DEFAULT_LINEAR_RESPONSE_LIMIT
        ): ZoneSystemTelemetry {
            val histogram = IntArray(256)
            var totalSamples = 0

            // Subsampling configuration for zero-lag 60fps analysis: ~4000-8000 samples per frame
            val stepX: Int
            val stepY: Int
            val startX: Int
            val endX: Int
            val startY: Int
            val endY: Int

            when (meteringMode) {
                MeteringMode.SPOT -> {
                    // Tight spot region: 6% of frame centered on spotX, spotY
                    val boxW = (width * 0.08f).roundToInt().coerceAtLeast(16)
                    val boxH = (height * 0.08f).roundToInt().coerceAtLeast(16)
                    val cx = (spotX.coerceIn(0.05f, 0.95f) * width).roundToInt()
                    val cy = (spotY.coerceIn(0.05f, 0.95f) * height).roundToInt()
                    startX = (cx - boxW / 2).coerceIn(0, width - boxW)
                    endX = (startX + boxW).coerceAtMost(width)
                    startY = (cy - boxH / 2).coerceIn(0, height - boxH)
                    endY = (startY + boxH).coerceAtMost(height)
                    stepX = maxOf(1, (endX - startX) / 24)
                    stepY = maxOf(1, (endY - startY) / 24)
                }
                MeteringMode.CENTER_WEIGHTED -> {
                    // Center 50% box with optical falloff integration
                    startX = (width * 0.15f).roundToInt()
                    endX = (width * 0.85f).roundToInt()
                    startY = (height * 0.15f).roundToInt()
                    endY = (height * 0.85f).roundToInt()
                    stepX = maxOf(1, (endX - startX) / 48)
                    stepY = maxOf(1, (endY - startY) / 48)
                }
                else -> {
                    // Full frame evaluative / ETTR
                    startX = (width * 0.04f).roundToInt()
                    endX = (width * 0.96f).roundToInt()
                    startY = (height * 0.04f).roundToInt()
                    endY = (height * 0.96f).roundToInt()
                    stepX = maxOf(1, (endX - startX) / 64)
                    stepY = maxOf(1, (endY - startY) / 64)
                }
            }

            for (y in startY until endY step stepY) {
                val rowOffset = y * rowStride
                for (x in startX until endX step stepX) {
                    val p = yBuffer.get(rowOffset + x * pixelStride).toInt() and 0xFF
                    histogram[p]++
                    totalSamples++
                }
            }

            if (totalSamples == 0) {
                return ZoneSystemTelemetry(
                    zoneDistribution = FloatArray(NUM_ZONES),
                    dynamicRangeEv = 0f,
                    highlightAnchorEv = 0f,
                    sensorClipFraction = 0f,
                    shadowFloorFraction = 0f,
                    ettrAdjustmentRatio = 1.0f
                )
            }

            // Map histogram bins into 11 Ansel Adams Zones.
            // In standard sRGB gamma (approximately 2.22 gamma), luminance L = (p / 255)^2.22.
            // Zone V is 18% middle grey: L_v = 0.18, giving p_v = 255 * (0.18)^(1/2.22) ~ 118.
            // Each zone step corresponds to 1.0 EV stop (factor of 2 in scene radiance):
            // L_zone = 0.18 * 2^(zone - 5).
            // Pixel value boundary for Zone Z (where Z is center):
            // lower threshold: 0.18 * 2^(Z - 5.5), upper threshold: 0.18 * 2^(Z - 4.5).
            val zonePopulations = FloatArray(NUM_ZONES)
            val invTotal = 1.0f / totalSamples.toFloat()

            // Precomputed luma thresholds for 11 zones:
            // Zone 0: < -4.5 EV (L < 0.18 * 2^-4.5 = 0.00795 => p < 28)
            // Zone I: [-4.5, -3.5 EV) => p in [28, 39)
            // Zone II: [-3.5, -2.5 EV) => p in [39, 54)
            // Zone III: [-2.5, -1.5 EV) => p in [54, 73)
            // Zone IV: [-1.5, -0.5 EV) => p in [73, 97)
            // Zone V: [-0.5, +0.5 EV) => p in [97, 131)  (Middle Grey)
            // Zone VI: [+0.5, +1.5 EV) => p in [131, 168)
            // Zone VII: [+1.5, +2.5 EV) => p in [168, 207)
            // Zone VIII: [+2.5, +3.5 EV) => p in [207, 241)
            // Zone IX: [+3.5, +4.5 EV) => p in [241, 253)
            // Zone X: >= +4.5 EV (p >= 253)
            val zoneThresholds = intArrayOf(28, 39, 54, 73, 97, 131, 168, 207, 241, 253)

            for (p in 0..255) {
                val count = histogram[p]
                if (count == 0) continue

                val zone = when {
                    p < zoneThresholds[0] -> 0
                    p < zoneThresholds[1] -> 1
                    p < zoneThresholds[2] -> 2
                    p < zoneThresholds[3] -> 3
                    p < zoneThresholds[4] -> 4
                    p < zoneThresholds[5] -> 5
                    p < zoneThresholds[6] -> 6
                    p < zoneThresholds[7] -> 7
                    p < zoneThresholds[8] -> 8
                    p < zoneThresholds[9] -> 9
                    else -> 10
                }
                zonePopulations[zone] += count * invTotal
            }

            // CDF calculation for percentiles (1st percentile shadow, 99th percentile, 99.5th percentile highlight)
            var accum = 0
            val p01Target = (totalSamples * 0.01f).roundToInt()
            val p99Target = (totalSamples * 0.99f).roundToInt()
            val p995Target = (totalSamples * 0.995f).roundToInt()

            var valP01 = 0
            var valP99 = 255
            var valP995 = 255
            var foundP01 = false
            var foundP99 = false
            var foundP995 = false

            for (p in 0..255) {
                accum += histogram[p]
                if (!foundP01 && accum >= p01Target) {
                    valP01 = p
                    foundP01 = true
                }
                if (!foundP99 && accum >= p99Target) {
                    valP99 = p
                    foundP99 = true
                }
                if (!foundP995 && accum >= p995Target) {
                    valP995 = p
                    foundP995 = true
                }
            }

            // Scene dynamic range in EV stops
            val linP01 = Math.pow(maxOf(1, valP01) / 255.0, 2.22).toFloat()
            val linP99 = Math.pow(maxOf(1, valP99) / 255.0, 2.22).toFloat()
            val linP995 = Math.pow(maxOf(1, valP995) / 255.0, 2.22).toFloat()

            val drEv = (log2(maxOf(1e-5f, linP99)) - log2(maxOf(1e-5f, linP01))).coerceIn(0f, 15f)
            val highlightAnchorEv = (log2(maxOf(1e-5f, linP995)) - log2(0.18f)).coerceIn(-5f, 6f)

            val sensorClipFraction = zonePopulations[10] // Zone X
            val shadowFloorFraction = zonePopulations[0] // Zone 0

            // Highlight-Weighted ETTR calculation:
            // The goal is to anchor the 99.5th percentile of textured highlights directly under linearResponseLimit.
            // In linear space: target highlight radiance = linearResponseLimit (e.g. 0.96).
            // Current 99.5th percentile linear radiance is linP995.
            // Ratio = linearResponseLimit / linP995.
            val ettrRatio = if (linP995 > 0.001f) {
                (linearResponseLimit / linP995).coerceIn(0.25f, 4.0f)
            } else {
                1.0f
            }

            return ZoneSystemTelemetry(
                zoneDistribution = zonePopulations,
                dynamicRangeEv = drEv,
                highlightAnchorEv = highlightAnchorEv,
                sensorClipFraction = sensorClipFraction,
                shadowFloorFraction = shadowFloorFraction,
                ettrAdjustmentRatio = ettrRatio
            )
        }
    }
}
