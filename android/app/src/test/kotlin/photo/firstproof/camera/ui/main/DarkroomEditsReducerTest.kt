package photo.firstproof.camera.ui.main

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import photo.firstproof.camera.core.capture.DefaultEditSettings
import photo.firstproof.camera.core.darkroom.CropOverlayMath
import photo.firstproof.camera.core.darkroom.NormalizedCropRect
import photo.firstproof.camera.core.darkroom.ToneCurveChannel
import photo.firstproof.camera.core.darkroom.ToneCurveLutPacker
import uniffi.firstproof_core.AutoAdjustments
import uniffi.firstproof_engine.CropAspectRatioPreset
import uniffi.firstproof_engine.EmulsionArchetype
import uniffi.firstproof_engine.EmulsionFormat
import uniffi.firstproof_engine.EmulsionGrainMode
import uniffi.firstproof_engine.PrintMediaMode
import uniffi.firstproof_engine.RemjetBackingMode
import uniffi.firstproof_engine.CurvePointRecord
import uniffi.firstproof_engine.WhiteBalancePreset
import uniffi.firstproof_engine.WhiteBalanceResult

/**
 * Behavioral JVM unit tests directly exercising [DarkroomEditsReducer] and [CameraPresetState]
 * without Android framework dependencies.
 */
class DarkroomEditsReducerTest {

    @Test
    fun testCameraPresetsToCaptureEditsAlwaysResetsOrientation() {
        val presets = CameraPresetState(
            emulsionArchetype = EmulsionArchetype.ROCHESTER_CINEMA500,
            remjetBacking = RemjetBackingMode.STRIPPED,
            printMedia = PrintMediaMode.BARYTA_SILVER_GELATIN,
            distortionCorrectionEnabled = true,
            chromaticAberrationEnabled = true,
            vignettingCorrectionEnabled = false
        )

        val capture1 = presets.toCaptureEdits()
        val capture2 = presets.toCaptureEdits()

        assertEquals(0, capture1.rotation)
        assertEquals(0, capture2.rotation)
        assertFalse(capture1.flipHorizontal)
        assertFalse(capture1.flipVertical)
        assertEquals(EmulsionArchetype.ROCHESTER_CINEMA500, capture1.emulsionArchetype)
        assertEquals(RemjetBackingMode.STRIPPED, capture1.remjetBacking)
        assertEquals(PrintMediaMode.BARYTA_SILVER_GELATIN, capture1.printMedia)
        assertTrue(capture1.lensCorrectionEnabled)
        assertTrue(capture1.tcaCorrectionEnabled)
        assertFalse(capture1.vignettingCorrectionEnabled)
    }

    @Test
    fun testShouldReloadSelectionPreservesUnsavedEditsOnSameStemRefresh() {
        assertFalse(DarkroomEditsReducer.shouldReloadSelection("RAW-01", "RAW-01"))
        assertTrue(DarkroomEditsReducer.shouldReloadSelection("RAW-02", "RAW-01"))
        assertTrue(DarkroomEditsReducer.shouldReloadSelection("RAW-01", null))
        assertFalse(DarkroomEditsReducer.shouldReloadSelection(null, "RAW-01"))
    }

    @Test
    fun testApplyAutoAdjustmentsAndWhiteBalanceResult() {
        val base = DefaultEditSettings.create()
        val toned = DarkroomEditsReducer.applyAutoAdjustmentsToEdits(
            base,
            AutoAdjustments(exposure = 0.75f, contrast = 18.0f, highlights = -22.0f, shadows = 30.0f)
        )
        assertEquals(0.75f, toned.exposure, 0.0001f)
        assertEquals(18.0f, toned.contrast, 0.0001f)
        assertEquals(-22.0f, toned.highlights, 0.0001f)
        assertEquals(30.0f, toned.shadows, 0.0001f)

        val balanced = DarkroomEditsReducer.applyWhiteBalanceResultToEdits(
            toned,
            WhiteBalanceResult(temperature = 6150.0f, tint = -4.5f)
        )
        assertEquals(6150.0f, balanced.temperature, 0.0001f)
        assertEquals(-4.5f, balanced.tint, 0.0001f)

        val asShot = DarkroomEditsReducer.applyWhiteBalancePresetToEdits(
            balanced,
            WhiteBalancePreset.AS_SHOT,
            asShotTemp = 5200.0f,
            asShotTint = 2.0f
        )
        assertEquals(5200.0f, asShot.temperature, 0.0001f)
        assertEquals(2.0f, asShot.tint, 0.0001f)
    }

    @Test
    fun testEmulsionFormatNormalizationAndGrainCalibration() {
        val base = DefaultEditSettings.create().copy(
            emulsionFormat = EmulsionFormat.SUPER8,
            grainSize = 1.0f,
            grainAmount = 1.0f
        )
        val updated = DarkroomEditsReducer.applyEmulsionSelectionToEdits(
            base,
            EmulsionArchetype.CAMBRIDGE_DIFFUSION100
        )
        assertEquals(EmulsionFormat.FORMAT35MM, updated.emulsionFormat)
        assertEquals(EmulsionArchetype.CAMBRIDGE_DIFFUSION100, updated.emulsionArchetype)

        val grainOn = DarkroomEditsReducer.applyGrainToggleToEdits(updated, enabled = true)
        assertEquals(EmulsionGrainMode.SEED_FROM_SENSOR, grainOn.emulsionGrainMode)
        val grainOff = DarkroomEditsReducer.applyGrainToggleToEdits(grainOn, enabled = false)
        assertEquals(EmulsionGrainMode.OFF, grainOff.emulsionGrainMode)
    }

    @Test
    fun testSplitToningClampingAndReset() {
        val base = DefaultEditSettings.create()
        val clamped = DarkroomEditsReducer.applySplitToningToEdits(
            base,
            shadowHue = 450.0f,
            shadowSat = 150.0f,
            highlightHue = -20.0f,
            highlightSat = -5.0f,
            balance = 200.0f
        )
        assertEquals(360.0f, clamped.splitToningShadowHue, 0.0001f)
        assertEquals(100.0f, clamped.splitToningShadowSat, 0.0001f)
        assertEquals(0.0f, clamped.splitToningHighlightHue, 0.0001f)
        assertEquals(0.0f, clamped.splitToningHighlightSat, 0.0001f)
        assertEquals(100.0f, clamped.splitToningBalance, 0.0001f)

        val reset = DarkroomEditsReducer.resetSplitToningOnEdits(clamped)
        assertEquals(0.0f, reset.splitToningShadowSat, 0.0001f)
        assertEquals(0.0f, reset.splitToningHighlightSat, 0.0001f)
        assertEquals(0.0f, reset.splitToningBalance, 0.0001f)
    }

    @Test
    fun testResetToneCurveChannelOnlyResetsTargetChannel() {
        val customPts = listOf(
            CurvePointRecord(0.0f, 0.0f),
            CurvePointRecord(0.5f, 0.65f),
            CurvePointRecord(1.0f, 1.0f)
        )
        val base = DefaultEditSettings.create()
        val withCurves = base.copy(
            curves = ToneCurveLutPacker.withChannelPoints(
                ToneCurveLutPacker.withChannelPoints(base.curves, ToneCurveChannel.MASTER, customPts),
                ToneCurveChannel.RED,
                customPts
            )
        )

        val masterReset = DarkroomEditsReducer.resetToneCurveChannelOnEdits(withCurves, ToneCurveChannel.MASTER)
        assertEquals(2, masterReset.curves.master.size)
        assertEquals(3, masterReset.curves.red.size)

        val allReset = DarkroomEditsReducer.resetAllToneCurvesOnEdits(masterReset)
        assertEquals(2, allReset.curves.red.size)
    }

    @Test
    fun testCropRotateFlipAndAspectReducersPreserveInvariantOrientation() {
        val base = DefaultEditSettings.create()

        // 90-degree CW/CCW rotation wraparound & H/V flip toggles
        val r90 = DarkroomEditsReducer.rotateClockwiseOnEdits(base)
        val r180 = DarkroomEditsReducer.rotateClockwiseOnEdits(r90)
        val r90Again = DarkroomEditsReducer.rotateCounterClockwiseOnEdits(r180)
        val r270 = DarkroomEditsReducer.rotateCounterClockwiseOnEdits(base)
        assertEquals(90, r90.rotation)
        assertEquals(180, r180.rotation)
        assertEquals(90, r90Again.rotation)
        assertEquals(270, r270.rotation)

        val flipped = DarkroomEditsReducer.toggleFlipVerticalOnEdits(
            DarkroomEditsReducer.toggleFlipHorizontalOnEdits(r90)
        )
        assertTrue(flipped.flipHorizontal)
        assertTrue(flipped.flipVertical)

        // Straighten angle clamping & constrain toggle
        val straightened = DarkroomEditsReducer.applyStraightenAngleToEdits(flipped, 60.0f)
        assertEquals(45.0f, straightened.cropAngle, 0.0001f)
        val negStraightened = DarkroomEditsReducer.applyStraightenAngleToEdits(straightened, -80.0f)
        assertEquals(-45.0f, negStraightened.cropAngle, 0.0001f)
        val unconstr = DarkroomEditsReducer.toggleCropConstrainOnEdits(negStraightened)
        assertFalse(unconstr.cropConstrain)

        // Aspect preset on portrait rotated DNG (4080x3072 @ rotation=90 -> portrait display)
        val portrait = DarkroomEditsReducer.applyCropAspectPresetToEdits(
            r90,
            CropAspectRatioPreset.THREE_TWO,
            texWidth = 4080,
            texHeight = 3072
        )
        val displayAspect = CropOverlayMath.displayAspectRatio(4080, 3072, portrait.rotation)
        val displayRect = CropOverlayMath.sensorToDisplay(
            NormalizedCropRect(portrait.cropLeft, portrait.cropTop, portrait.cropRight, portrait.cropBottom),
            portrait.rotation,
            portrait.flipHorizontal,
            portrait.flipVertical
        )
        assertEquals(2.0f / 3.0f, (displayRect.width * displayAspect) / displayRect.height, 0.002f)

        // Flip crop orientation inverts 2:3 -> 3:2 while keeping bounds inside [0, 1]
        val flippedAspect = DarkroomEditsReducer.flipCropOrientationOnEdits(portrait, 4080, 3072)
        val flippedDisplay = CropOverlayMath.sensorToDisplay(
            NormalizedCropRect(flippedAspect.cropLeft, flippedAspect.cropTop, flippedAspect.cropRight, flippedAspect.cropBottom),
            flippedAspect.rotation,
            flippedAspect.flipHorizontal,
            flippedAspect.flipVertical
        )
        assertEquals(3.0f / 2.0f, (flippedDisplay.width * displayAspect) / flippedDisplay.height, 0.002f)

        // Reset crop & geometry restores full-frame crop + 0 straighten + constrain=true while keeping rotation & flips
        val resetGeom = DarkroomEditsReducer.resetCropAndGeometryOnEdits(
            flipped.copy(cropLeft = 0.2f, cropTop = 0.2f, cropRight = 0.8f, cropBottom = 0.8f, cropAngle = 4.5f, cropConstrain = false)
        )
        assertEquals(0.0f, resetGeom.cropLeft, 0.0001f)
        assertEquals(0.0f, resetGeom.cropTop, 0.0001f)
        assertEquals(1.0f, resetGeom.cropRight, 0.0001f)
        assertEquals(1.0f, resetGeom.cropBottom, 0.0001f)
        assertEquals(0.0f, resetGeom.cropAngle, 0.0001f)
        assertTrue(resetGeom.cropConstrain)
        assertEquals(90, resetGeom.rotation)
        assertTrue(resetGeom.flipHorizontal)
        assertTrue(resetGeom.flipVertical)
    }

    @Test
    fun testDefringeClampingAndComputeHasEdits() {
        val base = DefaultEditSettings.create()
        val defringedHigh = DarkroomEditsReducer.applyDefringeAmountToEdits(base, 140.0f)
        val defringedLow = DarkroomEditsReducer.applyDefringeAmountToEdits(base, -10.0f)
        assertEquals(100.0f, defringedHigh.defringeAmount, 0.0001f)
        assertEquals(0.0f, defringedLow.defringeAmount, 0.0001f)

        // Default edits matching EXIF orientation & as-shot WB should not be flagged as edited
        assertFalse(
            DarkroomEditsReducer.computeHasEdits(
                edits = base,
                asShotTemp = 5500.0f,
                asShotTint = 0.0f,
                exifRotation = 0,
                exifFlipH = false,
                exifFlipV = false
            )
        )
        val asShotPortrait = base.copy(rotation = 90, temperature = 4800.0f, tint = -3.0f)
        assertFalse(
            DarkroomEditsReducer.computeHasEdits(
                edits = asShotPortrait,
                asShotTemp = 4800.0f,
                asShotTint = -3.0f,
                exifRotation = 90,
                exifFlipH = false,
                exifFlipV = false
            )
        )

        // Changing develop sliders, defringe, or orientation relative to EXIF marks photo as edited
        assertTrue(
            DarkroomEditsReducer.computeHasEdits(
                edits = asShotPortrait.copy(exposure = 0.35f),
                asShotTemp = 4800.0f,
                asShotTint = -3.0f,
                exifRotation = 90,
                exifFlipH = false,
                exifFlipV = false
            )
        )
        assertTrue(
            DarkroomEditsReducer.computeHasEdits(
                edits = DarkroomEditsReducer.applyDefringeAmountToEdits(asShotPortrait, 25.0f),
                asShotTemp = 4800.0f,
                asShotTint = -3.0f,
                exifRotation = 90,
                exifFlipH = false,
                exifFlipV = false
            )
        )
        assertTrue(
            DarkroomEditsReducer.computeHasEdits(
                edits = asShotPortrait.copy(rotation = 180),
                asShotTemp = 4800.0f,
                asShotTint = -3.0f,
                exifRotation = 90,
                exifFlipH = false,
                exifFlipV = false
            )
        )
    }
}
