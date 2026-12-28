package photo.firstproof.camera.core.darkroom

import uniffi.firstproof_core.LensCorrectionCoefficientsRecord
import uniffi.firstproof_core.ProofIntent
import uniffi.firstproof_core.UniformPackParamsRecord
import uniffi.firstproof_core.packEditUniformsBytes
import uniffi.firstproof_engine.EditSettings
import uniffi.firstproof_engine.LensCorrectionCoefficients
import java.nio.ByteBuffer

/**
 * Packs [EditSettings] into the canonical 368-byte std140 uniform buffer object by delegating
 * directly to `firstproof-core` (`packEditUniformsBytes` -> `ShaderUniformsRaw::pack`).
 */
object DarkroomUniformPacker {

    fun pack(
        buffer: ByteBuffer,
        edits: EditSettings,
        texWidth: Int = 1920,
        texHeight: Int = 1080,
        isOriginal: Boolean = false,
        isLinearRaw: Boolean = false,
        isIntermediate: Boolean = false,
        cropModeActive: Boolean = false,
        @Suppress("UNUSED_PARAMETER") hasMasterCurve: Boolean = false,
        @Suppress("UNUSED_PARAMETER") hasRgbCurves: Boolean = false,
        clippingOverlayActive: Boolean = false,
        softProofEnabled: Boolean = false,
        gamutWarningEnabled: Boolean = false,
        proofIntent: Int = 0,
        asShotTemperature: Float = 5500.0f,
        asShotTint: Float = 0.0f,
        lensCoefficients: LensCorrectionCoefficientsRecord? = null
    ) {
        val intent = when (proofIntent) {
            1 -> ProofIntent.PERCEPTUAL
            2 -> ProofIntent.ABSOLUTE_COLORIMETRIC
            else -> ProofIntent.RELATIVE_COLORIMETRIC
        }
        val params = UniformPackParamsRecord(
            imageAspect = texWidth.toFloat() / maxOf(texHeight, 1).toFloat(),
            isLinearRaw = isLinearRaw,
            isOriginal = isOriginal,
            isCropToolActive = cropModeActive,
            isIntermediate = isIntermediate,
            lensCoefficients = lensCoefficients?.toEngineCoefficients(),
            lutSize = 0.0f,
            baselineSharpness = 1.0f,
            edrHeadroom = 1.0f,
            edrEnabled = false,
            hasGainMap = false,
            gainMapMin = 0.0f,
            gainMapMax = 1.0f,
            gainMapGamma = 1.0f,
            gainMapCapacityMax = 1.0f,
            asShotTemperature = asShotTemperature,
            asShotTint = asShotTint,
            clippingOverlayActive = clippingOverlayActive,
            softProofEnabled = softProofEnabled,
            gamutWarningEnabled = gamutWarningEnabled,
            proofIntent = intent
        )
        val bytes = packEditUniformsBytes(edits, params)
        buffer.clear()
        buffer.put(bytes)
        buffer.flip()
    }

    private fun LensCorrectionCoefficientsRecord.toEngineCoefficients(): LensCorrectionCoefficients {
        return LensCorrectionCoefficients(
            matchedModel = matchedModel,
            distortion = distortion,
            tca = tca,
            vignetting = vignetting,
            distortionModel = distortionModel,
            hasDistortion = hasDistortion,
            hasTca = hasTca,
            hasVignetting = hasVignetting
        )
    }
}
