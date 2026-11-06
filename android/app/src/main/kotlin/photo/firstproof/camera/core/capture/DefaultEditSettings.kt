package photo.firstproof.camera.core.capture

import uniffi.firstproof_engine.CurvePointRecord
import uniffi.firstproof_engine.CropAspectRatioPreset
import uniffi.firstproof_engine.DemosaicQuality
import uniffi.firstproof_engine.EditSettings
import uniffi.firstproof_engine.EmulsionArchetype
import uniffi.firstproof_engine.EmulsionFormat
import uniffi.firstproof_engine.EmulsionGrainMode
import uniffi.firstproof_engine.EnlargerFilterMode
import uniffi.firstproof_engine.PrintMediaMode
import uniffi.firstproof_engine.RemjetBackingMode
import uniffi.firstproof_engine.ToneCurvesRecord

/**
 * Factory for creating default [EditSettings] matching First Proof's native defaults.
 */
object DefaultEditSettings {

    fun createLinearCurve(): List<CurvePointRecord> = listOf(
        CurvePointRecord(0.0f, 0.0f),
        CurvePointRecord(1.0f, 1.0f)
    )

    fun createDefaultToneCurves(): ToneCurvesRecord = ToneCurvesRecord(
        master = createLinearCurve(),
        red = createLinearCurve(),
        green = createLinearCurve(),
        blue = createLinearCurve()
    )

    fun create(
        emulsionArchetype: EmulsionArchetype = EmulsionArchetype.ROCHESTER_PORTRAIT400,
        printMedia: PrintMediaMode = PrintMediaMode.BARYTA_SILVER_GELATIN,
        emulsionExposure: Float = 0.0f,
        temperature: Float = 5500.0f,
        tint: Float = 0.0f
    ): EditSettings {
        return EditSettings(
            exposure = 0.0f,
            contrast = 0.0f,
            highlights = 0.0f,
            shadows = 0.0f,
            whites = 0.0f,
            blacks = 0.0f,
            vibrance = 0.0f,
            saturation = 0.0f,
            deepBlue = 0.0f,
            foliage = 0.0f,
            temperature = temperature,
            tint = tint,
            cropLeft = 0.0f,
            cropTop = 0.0f,
            cropRight = 1.0f,
            cropBottom = 1.0f,
            cropAngle = 0.0f,
            perspectiveVertical = 0.0f,
            perspectiveHorizontal = 0.0f,
            cropConstrain = true,
            rotation = 0,
            flipHorizontal = false,
            flipVertical = false,
            lutName = null,
            lutIntensity = 1.0f,
            sharpeningAmount = 0.0f,
            sharpeningRadius = 1.0f,
            sharpeningMasking = 0.0f,
            noiseReduction = 0.0f,
            emulsionGrainMode = EmulsionGrainMode.OFF,
            grainScale = 1.0f,
            grainSize = 1.0f,
            grainAmount = 1.0f,
            emulsionArchetype = emulsionArchetype,
            emulsionFormat = EmulsionFormat.FORMAT35MM,
            emulsionExposure = emulsionExposure,
            remjetBacking = RemjetBackingMode.INTACT,
            curves = createDefaultToneCurves(),
            splitToningShadowHue = 215.0f,
            splitToningShadowSat = 0.0f,
            splitToningHighlightHue = 45.0f,
            splitToningHighlightSat = 0.0f,
            splitToningBalance = 0.0f,
            printMedia = printMedia,
            enlargerFilter = EnlargerFilterMode.NEUTRAL_PANCHROMATIC,
            printPaperGrade = 2.0f,
            printBaseWarmth = 0.0f,
            printProcessDepth = 1.0f,
            defringeAmount = 0.0f,
            lensCorrectionEnabled = false,
            tcaCorrectionEnabled = false,
            vignettingCorrectionEnabled = false
        )
    }
}
