package photo.firstproof.camera.core.capture

import android.hardware.camera2.CameraCharacteristics
import android.hardware.camera2.CaptureRequest
import android.hardware.camera2.params.TonemapCurve

/**
 * PureRawConfig enforces First Proof's foundational invariant:
 * "Pure capture. Honest color. Zero digital plastic. Print & web first."
 *
 * It explicitly configures Android Camera2 capture requests to bypass vendor ISP
 * computational multi-frame stacking, edge sharpening halos, spatial/temporal
 * denoising, and vendor tone curves.
 */
object PureRawConfig {

    /**
     * Handheld shutter floor (1/125s in nanoseconds) below which the optical auto
     * engine will float analog sensor ISO before allowing motion blur / camera shake.
     */
    const val HANDHELD_SHUTTER_FLOOR_NANOS: Long = 1_000_000_000L / 125L // 8,000,000 ns

    /**
     * Standard Linear Identity Tonemap Curve: [(0.0, 0.0), (1.0, 1.0)].
     * Strictly forces the hardware ISP to bypass proprietary vendor S-curves
     * and maintain true linear sensor photon response.
     */
    val LINEAR_IDENTITY_TONEMAP_CURVE: TonemapCurve by lazy {
        val linearPoints = floatArrayOf(0.0f, 0.0f, 1.0f, 1.0f)
        TonemapCurve(linearPoints, linearPoints, linearPoints)
    }

    /**
     * Applies zero-plastic invariants to any Camera2 [CaptureRequest.Builder].
     *
     * Ensures that every captured frame is unmolested sensor silicon data:
     * - NOISE_REDUCTION_MODE = OFF
     * - EDGE_MODE = OFF
     * - TONEMAP_MODE = FAST for viewfinder (sRGB preview gamma) / CONTRAST_CURVE for RAW capture
     * - HOT_PIXEL_MODE = FAST or OFF
     */
    fun applyZeroPlasticInvariants(builder: CaptureRequest.Builder, isRawCapture: Boolean = false) {
        // 1. Denoising: Turn completely OFF to preserve authentic photon grain structure
        builder.set(CaptureRequest.NOISE_REDUCTION_MODE, CaptureRequest.NOISE_REDUCTION_MODE_OFF)

        // 2. Sharpening: Turn completely OFF to eliminate digital haloing and edge smearing
        builder.set(CaptureRequest.EDGE_MODE, CaptureRequest.EDGE_MODE_OFF)

        // 3. Tone curve:
        // For RAW still capture, force CONTRAST_CURVE with a strict linear identity curve.
        // For preview streams, use FAST ISP tonemap so that the hardware produces
        // standard perceptual sRGB gamma which the AgX shader cleanly linearizes into linear Rec.2020.
        if (isRawCapture) {
            builder.set(CaptureRequest.TONEMAP_MODE, CaptureRequest.TONEMAP_MODE_CONTRAST_CURVE)
            try {
                builder.set(CaptureRequest.TONEMAP_CURVE, LINEAR_IDENTITY_TONEMAP_CURVE)
            } catch (_: Exception) {
                // Some virtual test environments or legacy camera HALs may not mock TonemapCurve
            }
        } else {
            builder.set(CaptureRequest.TONEMAP_MODE, CaptureRequest.TONEMAP_MODE_FAST)
        }

        // 4. Hot pixels: Fast hardware pixel map without spatial blurring
        builder.set(CaptureRequest.HOT_PIXEL_MODE, CaptureRequest.HOT_PIXEL_MODE_FAST)
    }

    /**
     * Applies optical lens distortion correction to [CaptureRequest.Builder] when supported
     * by the camera sensor characteristics.
     *
     * Ensures both the live preview stream and captured DNG metadata include geometric
     * lens correction opcodes/coefficients without applying synthetic spatial sharpening or denoising.
     */
    fun applyLensCorrection(builder: CaptureRequest.Builder, characteristics: CameraCharacteristics?) {
        val modes = characteristics?.get(CameraCharacteristics.DISTORTION_CORRECTION_AVAILABLE_MODES)
        if (modes != null) {
            if (modes.contains(CaptureRequest.DISTORTION_CORRECTION_MODE_HIGH_QUALITY)) {
                builder.set(CaptureRequest.DISTORTION_CORRECTION_MODE, CaptureRequest.DISTORTION_CORRECTION_MODE_HIGH_QUALITY)
            } else if (modes.contains(CaptureRequest.DISTORTION_CORRECTION_MODE_FAST)) {
                builder.set(CaptureRequest.DISTORTION_CORRECTION_MODE, CaptureRequest.DISTORTION_CORRECTION_MODE_FAST)
            }
        }
    }

    /**
     * Validation report produced by [verifyZeroPlasticInvariants].
     */
    data class InvariantReport(
        val isCompliant: Boolean,
        val violations: List<String>
    )

    /**
     * Deterministic Computational Sensor:
     * Inspects a built [CaptureRequest] and verifies all zero-plastic invariants.
     * Returns an [InvariantReport] indicating whether any violations occurred.
     */
    fun verifyZeroPlasticInvariants(request: CaptureRequest): InvariantReport {
        val violations = mutableListOf<String>()

        val noiseMode = request.get(CaptureRequest.NOISE_REDUCTION_MODE)
        if (noiseMode != null && noiseMode != CaptureRequest.NOISE_REDUCTION_MODE_OFF) {
            violations.add("NOISE_REDUCTION_MODE violation: expected OFF (0), got $noiseMode")
        }

        val edgeMode = request.get(CaptureRequest.EDGE_MODE)
        if (edgeMode != null && edgeMode != CaptureRequest.EDGE_MODE_OFF) {
            violations.add("EDGE_MODE violation: expected OFF (0), got $edgeMode")
        }

        val tonemapMode = request.get(CaptureRequest.TONEMAP_MODE)
        if (tonemapMode != null && tonemapMode != CaptureRequest.TONEMAP_MODE_CONTRAST_CURVE) {
            violations.add("TONEMAP_MODE violation: expected CONTRAST_CURVE (0), got $tonemapMode")
        }

        return InvariantReport(
            isCompliant = violations.isEmpty(),
            violations = violations
        )
    }
}
