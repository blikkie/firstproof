package photo.firstproof.camera.core.culling

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.File

class CullingItemTest {

    @get:Rule
    val tempFolder = TemporaryFolder()

    @Test
    fun testTriageStateFlags() {
        val root = tempFolder.root
        val dng = File(root, "FP_test.dng")
        val xmp = File(root, "FP_test.dng.xmp")

        val unflagged = CullingItem(
            stem = "FP_test",
            dngFile = dng,
            companionJpegFile = null,
            xmpFile = xmp,
            rating = 0,
            status = "NONE"
        )
        assertFalse(unflagged.isPick)
        assertFalse(unflagged.isReject)
        assertFalse(unflagged.hasRating)

        val pick = unflagged.copy(status = "PICK", rating = 4)
        assertTrue(pick.isPick)
        assertFalse(pick.isReject)
        assertTrue(pick.hasRating)
        assertEquals(4, pick.rating)

        val reject = unflagged.copy(status = "REJECT", rating = 1)
        assertFalse(reject.isPick)
        assertTrue(reject.isReject)
        assertTrue(reject.hasRating)
    }

    @Test
    fun testPreviewFileResolution() {
        val root = tempFolder.root
        val dng = File(root, "FP_test.RAW-02.ORIGINAL.dng").apply { writeBytes(byteArrayOf(1, 2, 3)) }
        val jpeg = File(root, "FP_test.RAW-01.COVER.jpg").apply { writeBytes(byteArrayOf(4, 5, 6)) }
        val xmp = File(root, "FP_test.RAW-02.ORIGINAL.dng.xmp")

        val itemWithJpeg = CullingItem(
            stem = "FP_test",
            dngFile = dng,
            companionJpegFile = jpeg,
            xmpFile = xmp
        )
        assertEquals(jpeg, itemWithJpeg.previewFile)

        val itemWithoutJpeg = CullingItem(
            stem = "FP_test",
            dngFile = dng,
            companionJpegFile = null,
            xmpFile = xmp
        )
        assertEquals(dng, itemWithoutJpeg.previewFile)
    }
}
