package photo.firstproof.camera.core.capture

import java.util.Locale
import kotlin.math.abs
import kotlin.math.round

/**
 * PrimeLens represents a discrete focal length affordance in First Proof,
 * either corresponding directly to physical optical glass (1.0x in-sensor crop)
 * or a zero-lag unbinned in-sensor center crop (2.0x crop).
 */
data class PrimeLens(
    val id: String,
    val displayLabel: String,
    val cameraId: String,
    val physicalCameraId: String?,
    val nativeFocalLengthMm: Float,
    val zoomFactor: Float,
    val inSensorCropFactor: Float = 1.0f
) {
    companion object {
        val DEFAULT_1X = PrimeLens(
            id = "DEFAULT_1X",
            displayLabel = "1×",
            cameraId = "0",
            physicalCameraId = null,
            nativeFocalLengthMm = 6.9f,
            zoomFactor = 1.0f,
            inSensorCropFactor = 1.0f
        )
    }
}

/**
 * Calculates available discrete primes across heterogeneous multi-camera hardware
 * while strictly enforcing the First Proof Non-Overlapping 2x Crop Rule:
 *
 * 1. Every distinct optical glass is represented as a 1.0x prime.
 * 2. An in-sensor 2.0x crop prime is offered for a lens if and only if:
 *    - It is the terminal (longest) optical lens in the system (e.g. 5x -> 10x), OR
 *    - Its 2x magnification is strictly less than the magnification of the next
 *      optical lens in the hardware array (Z_crop < Z_next).
 * 3. Ultrawide lenses (e.g. 0.5x, 0.6x) are strictly prevented from offering 2x crops
 *    since their crop meets or exceeds the 1.0x main camera.
 */
object PrimeLensCalculator {

    data class OpticalLens(
        val physicalId: String?,
        val focalMm: Float,
        val focal35Mm: Float
    )

    fun formatZoomLabel(zoom: Float): String {
        return if (zoom >= 0.95f && abs(zoom - round(zoom)) < 0.05f) {
            "${round(zoom).toInt()}×"
        } else {
            String.format(Locale.US, "%.1f×", zoom)
        }
    }

    fun computePrimes(
        logicalCameraId: String,
        lenses: List<OpticalLens>,
        isFrontFacing: Boolean = false
    ): List<PrimeLens> {
        if (lenses.isEmpty()) {
            return listOf(PrimeLens.DEFAULT_1X.copy(cameraId = logicalCameraId))
        }

        // Sort optical lenses by 35mm equivalent focal length ascending
        val sorted = lenses.sortedBy { it.focal35Mm }

        // Filter out near-duplicate optical lenses (e.g. stereo/depth dual sensors with < 15% focal difference)
        val uniqueSorted = mutableListOf<OpticalLens>()
        for (lens in sorted) {
            if (uniqueSorted.isEmpty() || abs(lens.focal35Mm - uniqueSorted.last().focal35Mm) / uniqueSorted.last().focal35Mm > 0.15f) {
                uniqueSorted.add(lens)
            }
        }

        // Find reference "1x" main lens
        val mainLens = if (isFrontFacing) {
            uniqueSorted.first()
        } else {
            // Standard wide main lens is typically >= 20mm equiv.
            uniqueSorted.firstOrNull { it.focal35Mm >= 20.0f } ?: uniqueSorted.last()
        }
        val refFocal35 = mainLens.focal35Mm.coerceAtLeast(1.0f)

        // Calculate optical zoom factors relative to main lens
        val opticalZooms = uniqueSorted.map { lens ->
            val raw = lens.focal35Mm / refFocal35
            when {
                raw < 0.75f -> round(raw * 10f) / 10f
                raw in 0.75f..1.4f -> 1.0f
                raw in 1.8f..2.4f -> 2.0f
                raw in 2.6f..3.4f -> 3.0f
                raw in 4.2f..5.4f -> 5.0f
                abs(raw - round(raw)) < 0.15f -> round(raw)
                else -> round(raw * 10f) / 10f
            }
        }

        val result = mutableListOf<PrimeLens>()
        for (i in uniqueSorted.indices) {
            val optical = uniqueSorted[i]
            val opticalZoom = opticalZooms[i]

            // 1. Always add the optical prime (1.0x uncropped sensor)
            result.add(
                PrimeLens(
                    id = "${logicalCameraId}_${optical.physicalId ?: "opt"}_${opticalZoom}x",
                    displayLabel = formatZoomLabel(opticalZoom),
                    cameraId = logicalCameraId,
                    physicalCameraId = optical.physicalId,
                    nativeFocalLengthMm = optical.focalMm,
                    zoomFactor = opticalZoom,
                    inSensorCropFactor = 1.0f
                )
            )

            // 2. Non-overlapping 2x in-sensor crop rule:
            // Crop factor is 2.0x relative to this lens -> total zoom is opticalZoom * 2.0f.
            // Permitted if this is the terminal (longest) lens, OR if crop zoom is strictly
            // less than the next optical lens in the system (cropZoom + margin < nextOpticalZoom).
            val cropZoom = opticalZoom * 2.0f
            val isTerminal = (i == uniqueSorted.size - 1)
            val nextZoom = if (!isTerminal) opticalZooms[i + 1] else null

            val allowCrop = isTerminal || (nextZoom != null && (cropZoom + 0.05f) < nextZoom)
            if (allowCrop) {
                result.add(
                    PrimeLens(
                        id = "${logicalCameraId}_${optical.physicalId ?: "opt"}_${opticalZoom}x_crop2x",
                        displayLabel = formatZoomLabel(cropZoom),
                        cameraId = logicalCameraId,
                        physicalCameraId = optical.physicalId,
                        nativeFocalLengthMm = optical.focalMm,
                        zoomFactor = cropZoom,
                        inSensorCropFactor = 2.0f
                    )
                )
            }
        }

        return result
    }
}
