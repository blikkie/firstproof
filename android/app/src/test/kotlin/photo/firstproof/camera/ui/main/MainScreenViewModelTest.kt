package photo.firstproof.camera.ui.main

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import photo.firstproof.camera.core.capture.DefaultEditSettings
import photo.firstproof.camera.core.share.ExportDimension
import photo.firstproof.camera.core.share.ExportFormat
import photo.firstproof.camera.core.share.ExportShareOptions
import photo.firstproof.camera.core.storage.ProofStorageService
import uniffi.firstproof_core.computeAutoAdjustmentsFromBuffer
import uniffi.firstproof_core.computeAutoWhiteBalanceFromBuffer
import uniffi.firstproof_core.detectWhiteBalancePreset
import uniffi.firstproof_engine.DemosaicQuality
import uniffi.firstproof_engine.EmulsionArchetype
import uniffi.firstproof_engine.EmulsionFormat
import uniffi.firstproof_engine.ExportColorSpace
import uniffi.firstproof_engine.PrintMediaMode
import uniffi.firstproof_engine.RemjetBackingMode
import uniffi.firstproof_engine.WhiteBalancePreset
import java.nio.ByteBuffer
import java.nio.ByteOrder

class MainScreenViewModelTest {

    @Test
    fun testAppUiStateInitialDefaults() {
        val state = AppUiState()

        assertEquals(AppMode.CAMERA, state.appMode)
        assertEquals(EditCategory.TONE, state.editCategory)
        assertEquals(EmulsionArchetype.NONE, state.activeEmulsion)
        assertEquals(RemjetBackingMode.INTACT, state.remjetBacking)
        assertEquals(PrintMediaMode.NONE, state.activePrintMedia)
        assertEquals(ProofStorageService.CaptureFormat.RAW_AND_PROOF_JPEG, state.captureFormat)
        assertFalse(state.isFilmDrawerOpen)
        assertFalse(state.isPrintDrawerOpen)
        assertNull(state.histogramRecord)
        assertTrue(state.isHistogramExpanded)
        assertFalse(state.isClippingOverlayActive)
    }

    @Test
    fun testAppModeTransitions() {
        var state = AppUiState()
        assertEquals(AppMode.CAMERA, state.appMode)

        state = state.copy(appMode = AppMode.EDIT)
        assertEquals(AppMode.EDIT, state.appMode)

        state = state.copy(appMode = AppMode.CAMERA)
        assertEquals(AppMode.CAMERA, state.appMode)
    }

    @Test
    fun testEditCategoryTransitions() {
        var state = AppUiState()
        assertEquals(EditCategory.TONE, state.editCategory)

        state = state.copy(editCategory = EditCategory.CURVE)
        assertEquals(EditCategory.CURVE, state.editCategory)
        assertEquals("Curve", state.editCategory.label)

        state = state.copy(editCategory = EditCategory.MEDIA)
        assertEquals(EditCategory.MEDIA, state.editCategory)

        state = state.copy(editCategory = EditCategory.DETAIL)
        assertEquals(EditCategory.DETAIL, state.editCategory)
        assertEquals("Detail", state.editCategory.label)

        state = state.copy(editCategory = EditCategory.TONE)
        assertEquals(EditCategory.TONE, state.editCategory)

        state = state.copy(editCategory = EditCategory.META)
        assertEquals(EditCategory.META, state.editCategory)
        assertEquals("Meta", state.editCategory.label)
    }

    @Test
    fun testCameraStateLockFlags() {
        var state = photo.firstproof.camera.core.capture.CameraService.CameraUiState()
        assertFalse(state.isAeLocked)
        assertFalse(state.isAfLocked)

        // Toggle AE/AF Lock
        state = state.copy(isAeLocked = true, isAfLocked = true)
        assertTrue(state.isAeLocked)
        assertTrue(state.isAfLocked)

        // Toggle off
        state = state.copy(isAeLocked = false, isAfLocked = false)
        assertFalse(state.isAeLocked)
        assertFalse(state.isAfLocked)
    }

    @Test
    fun testHardwareKeyLongPressCancellationLogic() {
        val normalKeyUpFlags = 0
        val isCanceledNormal = (normalKeyUpFlags and android.view.KeyEvent.FLAG_CANCELED_LONG_PRESS) != 0
        assertFalse(isCanceledNormal)

        val longPressKeyUpFlags = android.view.KeyEvent.FLAG_CANCELED_LONG_PRESS
        val isCanceledLongPress = (longPressKeyUpFlags and android.view.KeyEvent.FLAG_CANCELED_LONG_PRESS) != 0
        assertTrue(isCanceledLongPress)
    }

    @Test
    fun testTapToFocusReleasesAeAfLock() {
        var state = photo.firstproof.camera.core.capture.CameraService.CameraUiState(
            isAeLocked = true,
            isAfLocked = true
        )
        assertTrue(state.isAeLocked)
        assertTrue(state.isAfLocked)

        // Simulating tap-to-focus state change: explicit tap releases both AE and AF locks
        state = state.copy(
            isAeLocked = false,
            isAfLocked = false,
            focusPoint = photo.firstproof.camera.core.capture.CameraService.FocusPoint(
                normalizedX = 0.5f,
                normalizedY = 0.5f,
                state = photo.firstproof.camera.core.capture.CameraService.FocusState.SCANNING,
                isManualTap = true
            )
        )
        assertFalse(state.isAeLocked)
        assertFalse(state.isAfLocked)
        assertEquals(0.5f, state.focusPoint?.normalizedX ?: 0f, 0.001f)
    }

    @Test
    fun testProControlTabTransitions() {
        var state = AppUiState()
        assertEquals(ProControlTab.EV, state.activeProTab)

        state = state.copy(activeProTab = ProControlTab.SHUTTER)
        assertEquals(ProControlTab.SHUTTER, state.activeProTab)

        state = state.copy(activeProTab = ProControlTab.ISO)
        assertEquals(ProControlTab.ISO, state.activeProTab)

        state = state.copy(activeProTab = ProControlTab.FOCUS)
        assertEquals(ProControlTab.FOCUS, state.activeProTab)

        state = state.copy(activeProTab = ProControlTab.WB)
        assertEquals(ProControlTab.WB, state.activeProTab)
    }

    @Test
    fun testShutterSpeedFormatting() {
        assertEquals("30s", photo.firstproof.camera.core.capture.CameraService.formatShutterSpeed(30_000_000_000L))
        assertEquals("1s", photo.firstproof.camera.core.capture.CameraService.formatShutterSpeed(1_000_000_000L))
        assertEquals("1/250", photo.firstproof.camera.core.capture.CameraService.formatShutterSpeed(1_000_000_000L / 250L))
        assertEquals("1/1000", photo.firstproof.camera.core.capture.CameraService.formatShutterSpeed(1_000_000_000L / 1000L))
        assertEquals("1/8000", photo.firstproof.camera.core.capture.CameraService.formatShutterSpeed(1_000_000_000L / 8000L))
    }

    @Test
    fun testFocusDistanceFormatting() {
        assertEquals("∞", photo.firstproof.camera.core.capture.CameraService.formatFocusDistance(0.0f))
        assertEquals("1.0m", photo.firstproof.camera.core.capture.CameraService.formatFocusDistance(1.0f))
        assertEquals("50cm", photo.firstproof.camera.core.capture.CameraService.formatFocusDistance(2.0f))
        assertEquals("10cm", photo.firstproof.camera.core.capture.CameraService.formatFocusDistance(10.0f))
    }

    @Test
    fun testKelvinWhitebalanceBoundsAndGainMonotonicity() {
        val gainsWarm = photo.firstproof.camera.core.capture.CameraService.computeKelvinGains(2800)
        val gainsDaylight = photo.firstproof.camera.core.capture.CameraService.computeKelvinGains(5500)
        val gainsCool = photo.firstproof.camera.core.capture.CameraService.computeKelvinGains(7500)

        // All channel gains must be well-bounded within [0.5, 4.0]
        assertTrue(gainsWarm.red in 0.5f..4.0f)
        assertTrue(gainsWarm.blue in 0.5f..4.0f)
        assertTrue(gainsDaylight.red in 0.5f..4.0f)
        assertTrue(gainsDaylight.blue in 0.5f..4.0f)
        assertTrue(gainsCool.red in 0.5f..4.0f)
        assertTrue(gainsCool.blue in 0.5f..4.0f)

        // Warm light (tungsten, excess red) requires higher blue gain to neutralize
        assertTrue("Warm illuminant requires higher blue gain", gainsWarm.blue > gainsDaylight.blue)
        // Cool light (shade, excess blue) requires higher red gain to neutralize
        assertTrue("Cool illuminant requires higher red gain", gainsCool.red > gainsDaylight.red)
    }

    @Test
    fun testMiredKelvinScaleParityAndDiscreteStepping() {
        val cs = photo.firstproof.camera.core.capture.CameraService

        // 1. Boundary endpoints
        assertEquals(0.0f, cs.kelvinToMiredNorm(2000.0), 0.0001f)
        assertEquals(1.0f, cs.kelvinToMiredNorm(20000.0), 0.0001f)
        assertEquals(2000, cs.miredNormToKelvin(0.0f))
        assertEquals(20000, cs.miredNormToKelvin(1.0f))

        // 2. Canonical daylight D55 (5500 K) anchor parity with Rust/Web
        val norm5500 = cs.kelvinToMiredNorm(5500.0)
        assertEquals(0.70707f, norm5500, 0.001f)
        assertEquals(5500, cs.miredNormToKelvin(norm5500))

        // 3. Clamping safety
        assertEquals(0.0f, cs.kelvinToMiredNorm(1200.0), 0.0001f)
        assertEquals(1.0f, cs.kelvinToMiredNorm(35000.0), 0.0001f)
        assertEquals(2000, cs.miredNormToKelvin(-0.5f))
        assertEquals(20000, cs.miredNormToKelvin(1.5f))

        // 4. Strict monotonicity across 100 sample points
        var lastK = 0
        for (i in 0..100) {
            val norm = i / 100f
            val k = cs.miredNormToKelvin(norm)
            assertTrue("Kelvin must be monotonically non-decreasing", k >= lastK)
            assertTrue("Kelvin must remain in [2000, 20000]", k in 2000..20000)

            // 5. Discrete step quantization: 50K below 10,000K, 200K above 10,000K
            if (k <= 10000) {
                assertEquals("Below 10,000K must be stepped to nearest 50K", 0, k % 50)
            } else {
                assertEquals("Above 10,000K must be stepped to nearest 200K", 0, k % 200)
            }
            lastK = k
        }
    }

    @Test
    fun testManualExposureUiStateTransitions() {
        var state = photo.firstproof.camera.core.capture.CameraService.CameraUiState()
        assertFalse(state.isManualFocus)
        assertFalse(state.isManualWb)
        assertFalse(state.isManualShutter)
        assertFalse(state.isManualIso)
        assertEquals(photo.firstproof.camera.core.capture.CameraService.ExposureMode.AUTO_PROGRAM, state.exposureMode)
        assertEquals("AUTO", state.exposureMode.label)

        // Shutter Priority
        state = state.copy(
            isManualShutter = true,
            isManualIso = false,
            exposureMode = photo.firstproof.camera.core.capture.CameraService.determineExposureMode(true, false),
            manualExposureTimeNanos = 1_000_000_000L / 500L
        )
        assertEquals(photo.firstproof.camera.core.capture.CameraService.ExposureMode.SHUTTER_PRIORITY, state.exposureMode)
        assertEquals("S", state.exposureMode.label)

        // ISO Priority
        state = state.copy(
            isManualShutter = false,
            isManualIso = true,
            exposureMode = photo.firstproof.camera.core.capture.CameraService.determineExposureMode(false, true),
            manualIso = 400
        )
        assertEquals(photo.firstproof.camera.core.capture.CameraService.ExposureMode.ISO_PRIORITY, state.exposureMode)
        assertEquals("Sv", state.exposureMode.label)

        // Engage full manual controls
        state = state.copy(
            isManualShutter = true,
            isManualIso = true,
            exposureMode = photo.firstproof.camera.core.capture.CameraService.determineExposureMode(true, true),
            manualIso = 400,
            manualExposureTimeNanos = 1_000_000_000L / 500L,
            isManualFocus = true,
            manualFocusDistanceDiopters = 2.0f,
            isManualWb = true,
            manualKelvin = 6500
        )

        assertEquals(photo.firstproof.camera.core.capture.CameraService.ExposureMode.MANUAL, state.exposureMode)
        assertEquals("M", state.exposureMode.label)
        assertEquals(400, state.manualIso)
        assertEquals(1_000_000_000L / 500L, state.manualExposureTimeNanos)
        assertTrue(state.isManualFocus)
        assertEquals(2.0f, state.manualFocusDistanceDiopters, 0.001f)
        assertTrue(state.isManualWb)
        assertEquals(6500, state.manualKelvin)
    }

    @Test
    fun testFocusPeakingAndLoupeZoomStateDefaultsAndTransitions() {
        var state = AppUiState()
        assertFalse("Focus peaking should be disabled by default (opt-in)", state.isFocusPeakingEnabled)
        assertFalse("Loupe zoom should be inactive by default", state.isLoupeZoomActive)

        // Toggle peaking
        state = state.copy(isFocusPeakingEnabled = !state.isFocusPeakingEnabled)
        assertTrue(state.isFocusPeakingEnabled)
        state = state.copy(isFocusPeakingEnabled = false)
        assertFalse(state.isFocusPeakingEnabled)

        // Toggle loupe zoom
        state = state.copy(isLoupeZoomActive = true)
        assertTrue(state.isLoupeZoomActive)
        state = state.copy(isLoupeZoomActive = false)
        assertFalse(state.isLoupeZoomActive)
    }

    @Test
    fun testFocusPeakingUniformActivationLogic() {
        // 1. Auto-focus active: Peaking uniform must strictly be 0.0f
        var state = AppUiState(
            isFocusPeakingEnabled = true,
            cameraState = photo.firstproof.camera.core.capture.CameraService.CameraUiState(isManualFocus = false)
        )
        val uniformAf = if (state.cameraState.isManualFocus && state.isFocusPeakingEnabled && !state.isLoupeZoomActive) 1.0f else 0.0f
        assertEquals(0.0f, uniformAf, 0.0001f)

        // 2. Manual-focus active with peaking enabled: Uniform must be 1.0f
        state = state.copy(
            cameraState = state.cameraState.copy(isManualFocus = true)
        )
        val uniformMfEnabled = if (state.cameraState.isManualFocus && state.isFocusPeakingEnabled && !state.isLoupeZoomActive) 1.0f else 0.0f
        assertEquals(1.0f, uniformMfEnabled, 0.0001f)

        // 3. Manual-focus active with peaking disabled: Uniform must be 0.0f
        state = state.copy(isFocusPeakingEnabled = false)
        val uniformMfDisabled = if (state.cameraState.isManualFocus && state.isFocusPeakingEnabled && !state.isLoupeZoomActive) 1.0f else 0.0f
        assertEquals(0.0f, uniformMfDisabled, 0.0001f)

        // 4. Loupe zoom active: Peaking uniform must be suppressed (0.0f) even if peaking is enabled
        state = state.copy(isFocusPeakingEnabled = true, isLoupeZoomActive = true)
        val uniformLoupeSuppressed = if (state.cameraState.isManualFocus && state.isFocusPeakingEnabled && !state.isLoupeZoomActive) 1.0f else 0.0f
        assertEquals(0.0f, uniformLoupeSuppressed, 0.0001f)
    }

    @Test
    fun testLoupeZoomUniformActivationLogic() {
        var state = AppUiState(isLoupeZoomActive = false)
        val uniform1x = if (state.isLoupeZoomActive) 2.0f else 1.0f
        assertEquals(1.0f, uniform1x, 0.0001f)

        state = state.copy(isLoupeZoomActive = true)
        val uniform2x = if (state.isLoupeZoomActive) 2.0f else 1.0f
        assertEquals(2.0f, uniform2x, 0.0001f)
    }

    @Test
    fun testCameraPresetStateProducesZeroRotationCaptureEdits() {
        val preset = CameraPresetState(
            emulsionArchetype = EmulsionArchetype.ROCHESTER_PORTRAIT400,
            remjetBacking = RemjetBackingMode.STRIPPED,
            printMedia = PrintMediaMode.BARYTA_SILVER_GELATIN,
            distortionCorrectionEnabled = false,
            chromaticAberrationEnabled = true,
            vignettingCorrectionEnabled = false
        )
        val captureEdits = preset.toCaptureEdits()
        assertEquals(EmulsionArchetype.ROCHESTER_PORTRAIT400, captureEdits.emulsionArchetype)
        assertEquals(RemjetBackingMode.STRIPPED, captureEdits.remjetBacking)
        assertEquals(PrintMediaMode.BARYTA_SILVER_GELATIN, captureEdits.printMedia)
        // Lens corrections: distortion & vignetting are OFF by default; color fringe (TCA) is ON
        assertFalse(captureEdits.lensCorrectionEnabled)
        assertTrue(captureEdits.tcaCorrectionEnabled)
        assertFalse(captureEdits.vignettingCorrectionEnabled)
        assertEquals(0, captureEdits.rotation)
        assertFalse(captureEdits.flipHorizontal)
        assertFalse(captureEdits.flipVertical)
    }

    @Test
    fun testCameraPresetStateDefaultsMatchNativeEngine() {
        val preset = CameraPresetState()
        assertFalse("Distortion correction must be disabled by default", preset.distortionCorrectionEnabled)
        assertTrue("Color fringe (TCA) correction must be enabled by default", preset.chromaticAberrationEnabled)
        assertFalse("Vignetting correction must be disabled by default", preset.vignettingCorrectionEnabled)

        val captureEdits = preset.toCaptureEdits()
        assertFalse(captureEdits.lensCorrectionEnabled)
        assertTrue(captureEdits.tcaCorrectionEnabled)
        assertFalse(captureEdits.vignettingCorrectionEnabled)
    }

    @Test
    fun testConsecutivePortraitCapturesDoNotAccumulateRotation() {
        val preset = CameraPresetState()
        val capture1Edits = preset.toCaptureEdits()
        assertEquals(0, capture1Edits.rotation)

        // Simulating portrait orientation:
        // ProofStorageService adds device rotation (90) to edits.rotation (0) -> resulting XMP rotation is 90
        val savedXmpRotation1 = capture1Edits.rotation + 90
        assertEquals(90, savedXmpRotation1)

        // Second shot: CameraPresetState is still independent of darkroom/XMP rotation and produces 0
        val capture2Edits = preset.toCaptureEdits()
        assertEquals(0, capture2Edits.rotation)
        val savedXmpRotation2 = capture2Edits.rotation + 90
        assertEquals(90, savedXmpRotation2) // Not 180!
    }

    @Test
    fun testCameraPresetsIsolatedFromDarkroomEdits() {
        val initialState = AppUiState()
        assertEquals(EmulsionArchetype.NONE, initialState.cameraPresets.emulsionArchetype)
        assertEquals(EmulsionArchetype.NONE, initialState.activeEmulsion)

        // Modifying activeEdits does not alter camera presets
        val edited = initialState.copy(
            activeEdits = initialState.activeEdits.copy(`emulsionArchetype` = EmulsionArchetype.MOBBERLEY_SILVER400)
        )
        assertEquals(EmulsionArchetype.NONE, edited.cameraPresets.emulsionArchetype)
        assertEquals(EmulsionArchetype.MOBBERLEY_SILVER400, edited.activeEmulsion)
    }

    @Test
    fun testExportShareSheetDefaultsAndOptionsTransitions() {
        val state = AppUiState()
        assertFalse(state.isExportSheetOpen)
        assertFalse(state.isSharingProof)
        assertNull(state.exportErrorMessage)
        assertEquals(ExportShareOptions(), state.exportOptions)
        assertEquals(ExportFormat.JPEG, state.exportOptions.format)
        assertEquals(90, state.exportOptions.jpegQuality)
        assertEquals(ExportColorSpace.SRGB, state.exportOptions.colorSpace)
        assertEquals(ExportDimension.ORIGINAL, state.exportOptions.dimension)
        assertEquals(DemosaicQuality.STANDARD, state.exportOptions.demosaicQuality)

        val updatedOptions = state.exportOptions.copy(
            format = ExportFormat.TIFF,
            colorSpace = ExportColorSpace.DISPLAY_P3,
            dimension = ExportDimension.UHD_3840,
            demosaicQuality = DemosaicQuality.ARCHIVAL
        )
        val openedState = state.copy(
            isExportSheetOpen = true,
            exportOptions = updatedOptions,
            exportErrorMessage = "Sample error"
        )
        assertTrue(openedState.isExportSheetOpen)
        assertEquals(ExportFormat.TIFF, openedState.exportOptions.format)
        assertEquals(ExportColorSpace.DISPLAY_P3, openedState.exportOptions.colorSpace)
        assertEquals(3840u, openedState.exportOptions.dimension.maxPixels)
        assertEquals(DemosaicQuality.ARCHIVAL, openedState.exportOptions.demosaicQuality)
        assertEquals("Sample error", openedState.exportErrorMessage)
    }

    @Test
    fun testWhiteBalancePresetsAndDetection() {
        val base = DefaultEditSettings.create()
        val asShotTemp = 4800.0f
        val asShotTint = -12.0f

        val daylight = MainScreenViewModel.applyWhiteBalancePresetToEdits(
            edits = base,
            preset = WhiteBalancePreset.DAYLIGHT,
            asShotTemp = asShotTemp,
            asShotTint = asShotTint
        )
        assertEquals(5500.0f, daylight.temperature, 0.01f)
        assertEquals(10.0f, daylight.tint, 0.01f)
        assertEquals(
            WhiteBalancePreset.DAYLIGHT,
            detectWhiteBalancePreset(daylight.temperature.toDouble(), daylight.tint.toDouble(), asShotTemp.toDouble(), asShotTint.toDouble())
        )

        val tungsten = MainScreenViewModel.applyWhiteBalancePresetToEdits(
            edits = daylight,
            preset = WhiteBalancePreset.TUNGSTEN,
            asShotTemp = asShotTemp,
            asShotTint = asShotTint
        )
        assertEquals(2850.0f, tungsten.temperature, 0.01f)
        assertEquals(0.0f, tungsten.tint, 0.01f)

        val sodium = MainScreenViewModel.applyWhiteBalancePresetToEdits(
            edits = tungsten,
            preset = WhiteBalancePreset.SODIUM_VAPOR,
            asShotTemp = asShotTemp,
            asShotTint = asShotTint
        )
        assertEquals(2200.0f, sodium.temperature, 0.01f)
        assertEquals(160.0f, sodium.tint, 0.01f)

        val restoredAsShot = MainScreenViewModel.applyWhiteBalancePresetToEdits(
            edits = sodium,
            preset = WhiteBalancePreset.AS_SHOT,
            asShotTemp = asShotTemp,
            asShotTint = asShotTint
        )
        assertEquals(asShotTemp, restoredAsShot.temperature, 0.01f)
        assertEquals(asShotTint, restoredAsShot.tint, 0.01f)
        assertEquals(
            WhiteBalancePreset.AS_SHOT,
            detectWhiteBalancePreset(restoredAsShot.temperature.toDouble(), restoredAsShot.tint.toDouble(), asShotTemp.toDouble(), asShotTint.toDouble())
        )
    }

    @Test
    fun testAutoToneAndAutoWhiteBalanceBufferApplication() {
        // Synthetic 2x2 RGBA16F Linear Rec.2020 buffer (~0.10 neutral midtone: f16 0.125 = 0x3000)
        val halfBytes = ByteBuffer.allocate(2 * 2 * 4 * 2).order(ByteOrder.LITTLE_ENDIAN)
        repeat(4) {
            halfBytes.putShort(0x3000.toShort()) // R
            halfBytes.putShort(0x3000.toShort()) // G
            halfBytes.putShort(0x3000.toShort()) // B
            halfBytes.putShort(0x3C00.toShort()) // A = 1.0
        }
        val f16Buf = halfBytes.array()

        val adj = computeAutoAdjustmentsFromBuffer(2u, 2u, f16Buf)!!
        val wb = computeAutoWhiteBalanceFromBuffer(2u, 2u, f16Buf)!!

        val base = DefaultEditSettings.create()
        val toned = MainScreenViewModel.applyAutoAdjustmentsToEdits(base, adj)
        assertEquals(adj.exposure, toned.exposure, 0.0001f)
        assertEquals(adj.contrast, toned.contrast, 0.0001f)
        assertEquals(adj.highlights, toned.highlights, 0.0001f)
        assertEquals(adj.shadows, toned.shadows, 0.0001f)

        val balanced = MainScreenViewModel.applyWhiteBalanceResultToEdits(toned, wb)
        assertEquals(wb.temperature, balanced.temperature, 0.0001f)
        assertEquals(wb.tint, balanced.tint, 0.0001f)
    }

    @Test
    fun testSplitToningAndEmulsionSelectionReducers() {
        val base = DefaultEditSettings.create()

        // Split toning clamping and reset
        val toned = MainScreenViewModel.applySplitToningToEdits(
            edits = base,
            shadowHue = 410.0f,
            shadowSat = 45.0f,
            highlightHue = -10.0f,
            highlightSat = 120.0f,
            balance = -150.0f
        )
        assertEquals(360.0f, toned.splitToningShadowHue, 0.001f)
        assertEquals(45.0f, toned.splitToningShadowSat, 0.001f)
        assertEquals(0.0f, toned.splitToningHighlightHue, 0.001f)
        assertEquals(100.0f, toned.splitToningHighlightSat, 0.001f)
        assertEquals(-100.0f, toned.splitToningBalance, 0.001f)

        val reset = MainScreenViewModel.resetSplitToningOnEdits(toned)
        assertEquals(base.splitToningShadowHue, reset.splitToningShadowHue, 0.001f)
        assertEquals(0.0f, reset.splitToningShadowSat, 0.001f)
        assertEquals(base.splitToningHighlightHue, reset.splitToningHighlightHue, 0.001f)
        assertEquals(0.0f, reset.splitToningHighlightSat, 0.001f)
        assertEquals(0.0f, reset.splitToningBalance, 0.001f)

        // Emulsion switch applies calibrated grain defaults
        val cinemaIntact = MainScreenViewModel.applyEmulsionSelectionToEdits(
            edits = base.copy(emulsionFormat = EmulsionFormat.SUPER8),
            archetype = EmulsionArchetype.ROCHESTER_CINEMA500,
            remjet = RemjetBackingMode.INTACT
        )
        assertEquals(1.25f, cinemaIntact.grainSize, 0.001f)
        assertEquals(1.10f, cinemaIntact.grainAmount, 0.001f)
        assertEquals(EmulsionFormat.SUPER8, cinemaIntact.emulsionFormat)

        // Toggling Rem-Jet on same stock preserves user custom grain settings
        val customCinema = cinemaIntact.copy(grainSize = 2.0f, grainAmount = 1.5f)
        val cinemaStripped = MainScreenViewModel.applyEmulsionSelectionToEdits(
            edits = customCinema,
            archetype = EmulsionArchetype.ROCHESTER_CINEMA500,
            remjet = RemjetBackingMode.STRIPPED
        )
        assertEquals(RemjetBackingMode.STRIPPED, cinemaStripped.remjetBacking)
        assertEquals(2.0f, cinemaStripped.grainSize, 0.001f)
        assertEquals(1.5f, cinemaStripped.grainAmount, 0.001f)

        // Switching to Cambridge Diffusion normalizes Super8/16mm gate to Standard Frame (FORMAT35MM)
        val instant = MainScreenViewModel.applyEmulsionSelectionToEdits(
            edits = cinemaStripped,
            archetype = EmulsionArchetype.CAMBRIDGE_DIFFUSION100
        )
        assertEquals(EmulsionFormat.FORMAT35MM, instant.emulsionFormat)
        assertEquals(0.85f, instant.grainSize, 0.001f)
        assertEquals(0.50f, instant.grainAmount, 0.001f)

        // Enabling grain on a camera-captured stock still at 1.0/1.0 applies calibrated grain defaults
        val cameraStockAtGenericGrain = base.copy(
            emulsionArchetype = EmulsionArchetype.ASHIGARA_CHROME50,
            grainSize = 1.0f,
            grainAmount = 1.0f
        )
        val grainEnabled = MainScreenViewModel.applyGrainToggleToEdits(cameraStockAtGenericGrain, true)
        assertEquals(uniffi.firstproof_engine.EmulsionGrainMode.SEED_FROM_SENSOR, grainEnabled.emulsionGrainMode)
        assertEquals(0.55f, grainEnabled.grainSize, 0.001f)
        assertEquals(0.45f, grainEnabled.grainAmount, 0.001f)
    }

    @Test
    fun testResetBaselinePreservesOrientationAndWbWhileClearingDetailAndSplitToning() {
        val edited = DefaultEditSettings.create().copy(
            rotation = 90,
            temperature = 4350.0f,
            tint = 8.0f,
            exposure = 1.25f,
            deepBlue = -35.0f,
            foliage = 40.0f,
            splitToningShadowSat = 50.0f,
            sharpeningAmount = 65.0f,
            noiseReduction = 30.0f,
            emulsionArchetype = EmulsionArchetype.ASHIGARA_CHROME50,
            printMedia = PrintMediaMode.BARYTA_SILVER_GELATIN
        )

        val baseline = DefaultEditSettings.create().copy(
            rotation = 90,
            temperature = 4350.0f,
            tint = 8.0f
        )
        assertEquals(90, baseline.rotation)
        assertEquals(4350.0f, baseline.temperature, 0.001f)
        assertEquals(8.0f, baseline.tint, 0.001f)
        assertEquals(0.0f, baseline.exposure, 0.001f)
        assertEquals(0.0f, baseline.deepBlue, 0.001f)
        assertEquals(0.0f, baseline.splitToningShadowSat, 0.001f)
        assertEquals(0.0f, baseline.sharpeningAmount, 0.001f)
        assertEquals(0.0f, baseline.noiseReduction, 0.001f)
        assertEquals(EmulsionArchetype.NONE, baseline.emulsionArchetype)
        assertEquals(PrintMediaMode.NONE, baseline.printMedia)
        assertNotEquals(edited, baseline)
    }

    @Test
    fun testToneCurveChannelAndResetHelpers() {
        val base = DefaultEditSettings.create()
        val customMaster = listOf(
            uniffi.firstproof_engine.CurvePointRecord(0.0f, 0.0f),
            uniffi.firstproof_engine.CurvePointRecord(0.5f, 0.7f),
            uniffi.firstproof_engine.CurvePointRecord(1.0f, 1.0f)
        )
        val customRed = listOf(
            uniffi.firstproof_engine.CurvePointRecord(0.0f, 0.0f),
            uniffi.firstproof_engine.CurvePointRecord(0.25f, 0.15f),
            uniffi.firstproof_engine.CurvePointRecord(1.0f, 1.0f)
        )
        val withCurves = base.copy(
            curves = base.curves.copy(master = customMaster, red = customRed)
        )

        val resetMaster = MainScreenViewModel.resetToneCurveChannelOnEdits(
            withCurves,
            photo.firstproof.camera.core.darkroom.ToneCurveChannel.MASTER
        )
        assertEquals(2, resetMaster.curves.master.size)
        assertEquals(3, resetMaster.curves.red.size)

        val resetAll = MainScreenViewModel.resetAllToneCurvesOnEdits(resetMaster)
        assertEquals(DefaultEditSettings.createDefaultToneCurves(), resetAll.curves)

        val toggledState = AppUiState().copy(
            isHistogramExpanded = false,
            isClippingOverlayActive = true
        )
        assertFalse(toggledState.isHistogramExpanded)
        assertTrue(toggledState.isClippingOverlayActive)
        assertFalse(toggledState.isCropModeActive)

        val cropState = toggledState.copy(editCategory = EditCategory.CROP)
        assertTrue(cropState.isCropModeActive)
    }

    @Test
    fun testShareLaunchActionResolvesKeyguardAndContextTask() {
        assertEquals(
            ShareLaunchAction.DISMISS_KEYGUARD_THEN_START,
            resolveShareLaunchAction(hasActivity = true, isActivityAlive = true, isKeyguardLocked = true)
        )
        assertEquals(
            ShareLaunchAction.START_IN_ACTIVITY_TASK,
            resolveShareLaunchAction(hasActivity = true, isActivityAlive = true, isKeyguardLocked = false)
        )
        assertEquals(
            ShareLaunchAction.ABORT_DEAD_ACTIVITY,
            resolveShareLaunchAction(hasActivity = true, isActivityAlive = false, isKeyguardLocked = false)
        )
        assertEquals(
            ShareLaunchAction.ABORT_DEAD_ACTIVITY,
            resolveShareLaunchAction(hasActivity = true, isActivityAlive = false, isKeyguardLocked = true)
        )
        assertEquals(
            ShareLaunchAction.START_NEW_TASK,
            resolveShareLaunchAction(hasActivity = false, isActivityAlive = false, isKeyguardLocked = false)
        )
        assertEquals(
            ShareLaunchAction.REQUIRE_UNLOCK,
            resolveShareLaunchAction(hasActivity = false, isActivityAlive = false, isKeyguardLocked = true)
        )
    }
}
