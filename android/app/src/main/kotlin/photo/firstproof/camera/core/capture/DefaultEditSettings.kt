package photo.firstproof.camera.core.capture

import uniffi.firstproof_core.defaultEditSettings
import uniffi.firstproof_engine.CurvePointRecord
import uniffi.firstproof_engine.EditSettings
import uniffi.firstproof_engine.EmulsionArchetype
import uniffi.firstproof_engine.PrintMediaMode
import uniffi.firstproof_engine.ToneCurvesRecord

/**
 * Factory for creating default [EditSettings] matching First Proof's native defaults.
 * Delegates canonical defaults to the shared Rust core via UniFFI.
 */
object DefaultEditSettings {

    fun createLinearCurve(): List<CurvePointRecord> = listOf(
        CurvePointRecord(0.0f, 0.0f),
        CurvePointRecord(1.0f, 1.0f)
    )

    fun createDefaultToneCurves(): ToneCurvesRecord = defaultEditSettings().curves

    fun create(
        emulsionArchetype: EmulsionArchetype = EmulsionArchetype.NONE,
        printMedia: PrintMediaMode = PrintMediaMode.NONE,
        emulsionExposure: Float = 0.0f,
        temperature: Float = 5500.0f,
        tint: Float = 0.0f
    ): EditSettings {
        return defaultEditSettings().copy(
            emulsionArchetype = emulsionArchetype,
            printMedia = printMedia,
            emulsionExposure = emulsionExposure,
            temperature = temperature,
            tint = tint
        )
    }
}
