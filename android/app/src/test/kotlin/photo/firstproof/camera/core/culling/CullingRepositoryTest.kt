package photo.firstproof.camera.core.culling

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import photo.firstproof.camera.core.capture.DefaultEditSettings
import uniffi.firstproof_core.readXmp
import java.io.File

class CullingRepositoryTest {

    @get:Rule
    val tempFolder = TemporaryFolder()

    @Test
    fun testLoadCapturesDiscoveryAndSorting() {
        val root = tempFolder.root
        val repo = CullingRepository(root)

        // Empty folder should return empty list
        assertEquals(0, repo.loadCaptures().size)

        // Create older capture
        val dng1 = File(root, "FP_20261119_100000_aaa.RAW-02.ORIGINAL.dng").apply {
            writeBytes(byteArrayOf(1, 2, 3))
            setLastModified(1000000L)
        }
        val jpg1 = File(root, "FP_20261119_100000_aaa.RAW-01.COVER.jpg").apply {
            writeBytes(byteArrayOf(4, 5, 6))
        }

        // Create newer capture
        val dng2 = File(root, "FP_20261119_120000_bbb.dng").apply {
            writeBytes(byteArrayOf(7, 8, 9))
            setLastModified(2000000L)
        }

        val items = repo.loadCaptures()
        assertEquals(2, items.size)

        // Newest capture must appear first
        assertEquals("FP_20261119_120000_bbb", items[0].stem)
        assertEquals(dng2, items[0].dngFile)
        assertEquals(null, items[0].companionJpegFile)

        // Older capture second
        assertEquals("FP_20261119_100000_aaa", items[1].stem)
        assertEquals(dng1, items[1].dngFile)
        assertEquals(jpg1, items[1].companionJpegFile)
    }

    @Test
    fun testUpdateRatingAndStatusXmpRoundtrip() {
        val root = tempFolder.root
        val repo = CullingRepository(root)

        val dng = File(root, "FP_test_roundtrip.dng").apply {
            writeBytes(byteArrayOf(1, 2, 3))
        }

        val initialItem = repo.resolveCullingItem(dng)
        assertEquals(0, initialItem.rating)
        assertEquals("NONE", initialItem.status)

        // 1. Rate with 5 stars
        val ratedItem = repo.updateRating(initialItem, 5)
        assertEquals(5, ratedItem.rating)
        assertTrue(initialItem.xmpFile.exists())

        // Verify with UniFFI readXmp
        val xmpRecord = readXmp(initialItem.xmpFile.absolutePath)
        assertNotNull(xmpRecord)
        assertEquals(5, xmpRecord!!.rating)

        // 2. Mark as Pick
        val pickedItem = repo.updateStatus(ratedItem, "PICK")
        assertEquals("PICK", pickedItem.status)
        assertTrue(pickedItem.isPick)

        val xmpRecordPicked = readXmp(initialItem.xmpFile.absolutePath)
        assertNotNull(xmpRecordPicked)
        assertEquals("PICK", xmpRecordPicked!!.status)
        assertEquals(5, xmpRecordPicked.rating)

        // 3. Mark as Reject
        val rejectedItem = repo.updateStatus(pickedItem, "REJECT")
        assertEquals("REJECT", rejectedItem.status)
        assertTrue(rejectedItem.isReject)

        // 4. Clear rating (0 stars)
        val clearedItem = repo.updateRating(rejectedItem, 0)
        assertEquals(0, clearedItem.rating)
        val xmpRecordCleared = readXmp(initialItem.xmpFile.absolutePath)
        assertEquals(0, xmpRecordCleared?.rating ?: 0)

        // Verify resolving back from disk produces 0 rating and preserved status
        val resolved = repo.resolveCullingItem(dng)
        assertEquals(0, resolved.rating)
        assertEquals("REJECT", resolved.status)
    }

    @Test
    fun testResolveBaselineEditsDefaults() {
        val root = tempFolder.root
        val repo = CullingRepository(root)

        val dng = File(root, "FP_test_baseline.dng").apply {
            writeBytes(byteArrayOf(1, 2, 3))
        }
        val item = repo.resolveCullingItem(dng)
        val (edits, wb) = repo.resolveBaselineEdits(item)

        assertEquals(5500.0f, edits.temperature, 0.01f)
        assertEquals(0.0f, edits.tint, 0.01f)
        assertEquals(0, edits.rotation)
        assertEquals(false, edits.flipHorizontal)
        assertEquals(false, edits.flipVertical)
        assertEquals(5500.0f, wb.first, 0.01f)
        assertEquals(0.0f, wb.second, 0.01f)
    }

    @Test
    fun testHasEditsAndSignatureReflectXmpDevelopState() {
        val root = tempFolder.root
        val repo = CullingRepository(root)
        val dng = File(root, "FP_test_edited_flag.dng").apply {
            writeBytes(byteArrayOf(1, 2, 3))
        }

        // Unedited (no XMP yet)
        val initial = repo.resolveCullingItem(dng)
        assertFalse(initial.hasEdits)
        assertNull(initial.editsSignature)

        // Writing triage-only metadata keeps baseline develop settings -> hasEdits remains false
        repo.updateRating(initial, 4)
        val ratedOnly = repo.resolveCullingItem(dng)
        assertFalse(ratedOnly.hasEdits)
        assertNull(ratedOnly.editsSignature)

        // Writing custom develop edits sets hasEdits = true and populates compact filename-safe editsSignature
        val editedSettings = DefaultEditSettings.create().copy(exposure = 0.65f, defringeAmount = 30.0f)
        assertTrue(repo.updateEdits(ratedOnly, editedSettings))
        val edited = repo.resolveCullingItem(dng)
        assertTrue(edited.hasEdits)
        assertNotNull(edited.editsSignature)
        assertEquals(16, edited.editsSignature!!.length)
        assertTrue(edited.editsSignature!!.all { it in '0'..'9' || it in 'a'..'f' })
        val cacheName = FilmstripThumbnailCache.buildCacheFileName(edited.stem, edited.editsSignature!!)
        assertTrue("Cache filename must fit well under POSIX 255-byte limit", cacheName.length < 128)
    }
}
