package photo.firstproof.camera.core.exposure

import android.hardware.camera2.params.ColorSpaceTransform
import android.hardware.camera2.params.RggbChannelVector

/**
 * Optical and mathematical white balance calculations, Planckian blackbody locus
 * spectral modeling, and Perceptual Mired non-linear scaling.
 */
object ColorTemperature {

    data class WhiteBalanceGains(
        val red: Float,
        val green: Float,
        val blue: Float
    ) {
        fun toRggbChannelVector(): RggbChannelVector =
            RggbChannelVector(red, green, green, blue)
    }

    val defaultIdentityColorTransform: ColorSpaceTransform by lazy {
        ColorSpaceTransform(
            intArrayOf(
                1, 1, 0, 1, 0, 1,
                0, 1, 1, 1, 0, 1,
                0, 1, 0, 1, 1, 1
            )
        )
    }

    /**
     * Approximates Planckian blackbody locus color balance factors across 2000K to 20000K
     * using Tanner Helland's empirical curve equations.
     */
    fun computeKelvinGains(kelvin: Int): WhiteBalanceGains {
        val t = kelvin.coerceIn(2000, 20000).toDouble() / 100.0
        val r: Double = if (t <= 66.0) 255.0 else 329.698727446 * Math.pow(t - 60.0, -0.1332047592)
        val g: Double = if (t <= 66.0) 99.4708025861 * Math.log(t) - 161.1195681661 else 288.1221695283 * Math.pow(t - 60.0, -0.0755148492)
        val b: Double = if (t >= 66.0) 255.0 else if (t <= 19.0) 0.0 else 138.5177312231 * Math.log(t - 10.0) - 305.0447927307

        val clampedR = r.coerceIn(1.0, 255.0)
        val clampedG = g.coerceIn(1.0, 255.0)
        val clampedB = b.coerceIn(1.0, 255.0)

        val rGain = (clampedG / clampedR).toFloat().coerceIn(0.5f, 4.0f)
        val bGain = (clampedG / clampedB).toFloat().coerceIn(0.5f, 4.0f)
        return WhiteBalanceGains(rGain, 1.0f, bGain)
    }

    /**
     * Translates a correlated color temperature in Kelvin into Camera2 sensor Bayer RGGB gains,
     * normalized against daylight D55 (5500 K) and optionally scaled by device baseline calibration.
     */
    fun kelvinToRggbGains(kelvin: Int, baselineGains: RggbChannelVector? = null): RggbChannelVector {
        val kelvinFactors = computeKelvinGains(kelvin)
        val daylightFactors = computeKelvinGains(5500)
        val rMult = kelvinFactors.red / daylightFactors.red
        val bMult = kelvinFactors.blue / daylightFactors.blue

        return if (baselineGains != null) {
            val r = (baselineGains.red * rMult).coerceIn(0.5f, 4.0f)
            val b = (baselineGains.blue * bMult).coerceIn(0.5f, 4.0f)
            RggbChannelVector(r, baselineGains.greenEven, baselineGains.greenOdd, b)
        } else {
            val r = (2.0f * rMult).coerceIn(0.5f, 4.0f)
            val b = (1.8f * bMult).coerceIn(0.5f, 4.0f)
            RggbChannelVector(r, 1.0f, 1.0f, b)
        }
    }

    /**
     * Converts color temperature in Kelvin (2000K .. 20000K) to normalized [0.0, 1.0]
     * position on the perceptual Mired (Micro Reciprocal Degrees, 10^6 / K) scale.
     *
     * Mathematical formula:
     *   norm = (500.0 - 10^6 / K) / 450.0
     *
     * Parity guaranteed with Rust `firstproof-engine/src/schema.rs:kelvin_to_mired_norm`.
     */
    fun kelvinToMiredNorm(kelvin: Double): Float {
        val k = kelvin.coerceIn(2000.0, 20000.0)
        val m = 1_000_000.0 / k
        return (((500.0 - m) / 450.0).coerceIn(0.0, 1.0)).toFloat()
    }

    /**
     * Inverse Mired mapping with discrete step quantization:
     *   K(norm) = 10^6 / (500.0 - 450.0 * norm)
     *
     * Below 10,000 K: stepped to nearest 50 K.
     * Above 10,000 K: stepped to nearest 200 K.
     *
     * Parity guaranteed with Rust `firstproof-engine/src/schema.rs:mired_norm_to_kelvin`.
     */
    fun miredNormToKelvin(norm: Float): Int {
        val t = norm.coerceIn(0.0f, 1.0f).toDouble()
        val m = 500.0 - 450.0 * t
        if (m <= 0.0) return 20000
        val rawK = 1_000_000.0 / m
        val rounded = if (rawK <= 10000.0) {
            Math.round(rawK / 50.0) * 50L
        } else {
            Math.round(rawK / 200.0) * 200L
        }
        return rounded.toInt().coerceIn(2000, 20000)
    }
}
