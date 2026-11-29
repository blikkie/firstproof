package photo.firstproof.camera.core.darkroom

import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.firstproof_core.FirstProofLensfun
import uniffi.firstproof_core.ImageMetadata
import java.io.File

class LensfunCalibrationAndSnapshotTest {

    private fun findRepoLensfunJson(): File {
        val candidates = listOf(
            File("assets/lensfun/lensfun.json"),
            File("../assets/lensfun/lensfun.json"),
            File("../../assets/lensfun/lensfun.json")
        )
        return candidates.firstOrNull { it.exists() && it.length() > 0L }
            ?: error("Could not locate assets/lensfun/lensfun.json from ${File(".").absolutePath}")
    }

    @Test
    fun testLensfunDatabaseResolvesCalibratedAndUncalibratedLenses() {
        val jsonFile = findRepoLensfunJson()
        val db = FirstProofLensfun()
        assertTrue("Expected bundled lensfun.json to load", db.loadJsonFile(jsonFile.absolutePath))

        assertNull(LensfunCalibrationService.resolveFromDatabase(db, null))

        val calibratedExif = ImageMetadata(
            filePath = "/tmp/summicron23.dng",
            cameraMake = "Panasonic",
            cameraModel = "DC-S9",
            lensModel = "Summicron-TL 1:2/23 Asph.",
            iso = 100u,
            aperture = 2.0f,
            shutterSpeed = "1/125s",
            focalLength = 23.0f,
            takenTime = null,
            latitude = null,
            longitude = null,
            description = null,
            creator = null,
            copyright = null,
            orientation = 1u
        )
        val calibrated = LensfunCalibrationService.resolveFromDatabase(db, calibratedExif)
        assertNotNull(calibrated)
        assertTrue("Expected calibrated distortion", calibrated!!.hasDistortion)
        assertTrue("Expected calibrated TCA", calibrated.hasTca)
        assertTrue("Expected calibrated vignetting", calibrated.hasVignetting)

        val unknownExif = calibratedExif.copy(
            cameraMake = "UnknownMaker",
            cameraModel = "Prototype Rangefinder 1",
            lensModel = "Uncalibrated 50mm f/1.4",
            focalLength = 50.0f
        )
        val uncalibrated = LensfunCalibrationService.resolveFromDatabase(db, unknownExif)
        assertNotNull(uncalibrated)
        assertFalse(uncalibrated!!.hasDistortion)
        assertFalse(uncalibrated.hasTca)
        assertFalse(uncalibrated.hasVignetting)
    }

    @Test
    fun testComputeThumbnailDimensionsForLandscapePortraitAndCrop() {
        // Landscape 4:3 (4000x3000) -> 160x120
        val (lw, lh) = DarkroomThumbnailSnapshot.computeThumbnailDimensions(
            texWidth = 4000,
            texHeight = 3000,
            rotation = 0
        )
        assertEquals(160, lw)
        assertEquals(120, lh)

        // Portrait 90 deg rotation (4000x3000 @ 90) -> 120x160
        val (pw, ph) = DarkroomThumbnailSnapshot.computeThumbnailDimensions(
            texWidth = 4000,
            texHeight = 3000,
            rotation = 90
        )
        assertEquals(120, pw)
        assertEquals(160, ph)

        // Square crop (0.25..0.75 horizontal, 0.1667..0.8333 vertical on 4000x3000 -> 2000x2000) -> 160x160
        val (sw, sh) = DarkroomThumbnailSnapshot.computeThumbnailDimensions(
            texWidth = 4000,
            texHeight = 3000,
            rotation = 0,
            cropLeft = 0.25f,
            cropTop = 1f / 6f,
            cropRight = 0.75f,
            cropBottom = 5f / 6f
        )
        assertEquals(160, sw)
        assertEquals(160, sh)
    }

    @Test
    fun testFlipRgbaRowsVerticallyPreservesPixelChannels() {
        // 2x3 RGBA image (row 0 = R, row 1 = G, row 2 = B)
        val row0 = byteArrayOf(10, 20, 30, 255.toByte(), 40, 50, 60, 255.toByte())
        val row1 = byteArrayOf(70, 80, 90, 255.toByte(), 100, 110, 120, 255.toByte())
        val row2 = byteArrayOf(130.toByte(), 140.toByte(), 150.toByte(), 255.toByte(), 160.toByte(), 170.toByte(), 180.toByte(), 255.toByte())
        val src = row0 + row1 + row2

        val flipped = DarkroomThumbnailSnapshot.flipRgbaRowsVertically(src, width = 2, height = 3)
        val expected = row2 + row1 + row0
        assertArrayEquals(expected, flipped)
    }
}
