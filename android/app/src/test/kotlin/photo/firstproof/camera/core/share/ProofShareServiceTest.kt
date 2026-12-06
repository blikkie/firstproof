package photo.firstproof.camera.core.share

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import photo.firstproof.camera.core.capture.DefaultEditSettings
import uniffi.firstproof_core.LensCorrectionCoefficientsRecord
import uniffi.firstproof_engine.DemosaicQuality
import uniffi.firstproof_engine.EmulsionArchetype
import uniffi.firstproof_engine.ExportColorSpace
import uniffi.firstproof_engine.PrintMediaMode
import java.io.File

class ProofShareServiceTest {

    @Test
    fun testEditsCacheSignatureInvalidatesOnAnyDevelopChange() {
        val base = DefaultEditSettings.create()
        val baseSig = ProofShareService.editsCacheSignature(base)

        assertEquals(baseSig, ProofShareService.editsCacheSignature(DefaultEditSettings.create()))
        assertNotEquals(baseSig, ProofShareService.editsCacheSignature(base.copy(exposure = 0.75f)))
        assertNotEquals(baseSig, ProofShareService.editsCacheSignature(base.copy(contrast = 15.0f)))
        assertNotEquals(baseSig, ProofShareService.editsCacheSignature(base.copy(emulsionArchetype = EmulsionArchetype.ROCHESTER_PORTRAIT400)))
        assertNotEquals(baseSig, ProofShareService.editsCacheSignature(base.copy(printMedia = PrintMediaMode.entries.first { it != PrintMediaMode.NONE })))
        assertNotEquals(baseSig, ProofShareService.editsCacheSignature(base.copy(rotation = 90)))
        assertNotEquals(baseSig, ProofShareService.editsCacheSignature(base.copy(temperature = 4200.0f)))
    }

    @Test
    fun testExportCacheSignatureInvalidatesOnExportOptionChanges() {
        val baseEdits = DefaultEditSettings.create()
        val baseOptions = ExportShareOptions()
        val baseSig = ProofShareService.exportCacheSignature(baseEdits, baseOptions)

        assertEquals(baseSig, ProofShareService.exportCacheSignature(baseEdits, ExportShareOptions()))
        assertNotEquals(baseSig, ProofShareService.exportCacheSignature(baseEdits, baseOptions.copy(format = ExportFormat.TIFF)))
        assertNotEquals(baseSig, ProofShareService.exportCacheSignature(baseEdits, baseOptions.copy(jpegQuality = 75)))
        assertNotEquals(baseSig, ProofShareService.exportCacheSignature(baseEdits, baseOptions.copy(colorSpace = ExportColorSpace.DISPLAY_P3)))
        assertNotEquals(baseSig, ProofShareService.exportCacheSignature(baseEdits, baseOptions.copy(dimension = ExportDimension.WEB_2048)))
        assertNotEquals(baseSig, ProofShareService.exportCacheSignature(baseEdits, baseOptions.copy(dimension = ExportDimension.UHD_3840)))
        assertNotEquals(baseSig, ProofShareService.exportCacheSignature(baseEdits, baseOptions.copy(demosaicQuality = DemosaicQuality.ARCHIVAL)))

        val calibratedLens = LensCorrectionCoefficientsRecord(
            matchedModel = "Test 24-70mm f/2.8",
            distortion = listOf(0.01f, -0.02f, 0.0f, 0.0f),
            tca = listOf(1.0f, 1.0f),
            vignetting = listOf(-0.4f, 0.1f, 0.0f),
            distortionModel = "poly3",
            hasDistortion = true,
            hasTca = false,
            hasVignetting = true
        )
        assertNotEquals(
            baseSig,
            ProofShareService.exportCacheSignature(baseEdits, baseOptions, lensCoefficients = calibratedLens)
        )

        // Lossless 16-bit TIFF ignores JPEG quality differences
        val tiff80 = ProofShareService.exportCacheSignature(
            baseEdits,
            baseOptions.copy(format = ExportFormat.TIFF, jpegQuality = 80)
        )
        val tiff95 = ProofShareService.exportCacheSignature(
            baseEdits,
            baseOptions.copy(format = ExportFormat.TIFF, jpegQuality = 95)
        )
        assertEquals(tiff80, tiff95)
    }

    @Test
    fun testBuildOutputFileNameAndMimeType() {
        val edits = DefaultEditSettings.create()
        val jpgName = ProofShareService.buildOutputFileName("FP_test", edits, ExportShareOptions(format = ExportFormat.JPEG))
        val tiffName = ProofShareService.buildOutputFileName("FP_test", edits, ExportShareOptions(format = ExportFormat.TIFF))

        assertTrue(jpgName.startsWith("FP_test_"))
        assertTrue(jpgName.endsWith(".proof.jpg"))
        assertTrue(tiffName.startsWith("FP_test_"))
        assertTrue(tiffName.endsWith(".proof.tiff"))

        assertEquals("image/jpeg", ProofShareService.resolveMimeType(File(jpgName)))
        assertEquals("image/tiff", ProofShareService.resolveMimeType(File(tiffName)))
        assertEquals("image/jpeg", ProofShareService.resolveMimeType(File("FP_test.RAW-01.COVER.jpg")))
    }
}
