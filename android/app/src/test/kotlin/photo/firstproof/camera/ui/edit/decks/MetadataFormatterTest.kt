package photo.firstproof.camera.ui.edit.decks

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Test
import uniffi.firstproof_core.ImageMetadata

class MetadataFormatterTest {

    @Test
    fun testNullAndBlankExifUseNeutralFallbacks() {
        val nullCam = formatCameraDisplay(null)
        val nullLens = formatLensDisplay(null)
        val nullRecipe = formatRecipeDisplay(null)

        assertEquals("Unknown Camera", nullCam)
        assertEquals("—", nullLens)
        assertEquals("— · — · — · —", nullRecipe)

        val blankExif = ImageMetadata(
            filePath = "/tmp/test.dng",
            cameraMake = "  ",
            cameraModel = "",
            lensModel = "   ",
            iso = null,
            aperture = null,
            shutterSpeed = "",
            focalLength = null,
            takenTime = null,
            latitude = null,
            longitude = null,
            description = null,
            creator = null,
            copyright = null,
            orientation = null
        )
        assertEquals("Unknown Camera", formatCameraDisplay(blankExif))
        assertEquals("—", formatLensDisplay(blankExif))
        assertEquals("— · — · — · —", formatRecipeDisplay(blankExif))

        assertFalse(nullCam.contains("Pixel"))
        assertFalse(nullLens.contains("6.9mm"))
        assertFalse(nullRecipe.contains("6.9mm"))
    }

    @Test
    fun testPopulatedExifFormatsAccurately() {
        val exif = ImageMetadata(
            filePath = "/tmp/test.dng",
            cameraMake = "Leica",
            cameraModel = "Leica M11",
            lensModel = "Summilux-M 1:1.4/35 ASPH.",
            iso = 64u,
            aperture = 2.0f,
            shutterSpeed = "1/500s",
            focalLength = 35.0f,
            takenTime = null,
            latitude = null,
            longitude = null,
            description = null,
            creator = null,
            copyright = null,
            orientation = 1u
        )
        assertEquals("Leica M11", formatCameraDisplay(exif))
        assertEquals("Summilux-M 1:1.4/35 ASPH.", formatLensDisplay(exif))
        assertEquals("1/500s · f/2.0 · ISO 64 · 35.0mm", formatRecipeDisplay(exif))
    }
}
