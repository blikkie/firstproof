package photo.firstproof.camera.core.storage

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.File
import java.io.RandomAccessFile
import java.nio.ByteBuffer
import java.nio.ByteOrder

class DngMetadataPatcherTest {

    @get:Rule
    val tempFolder = TemporaryFolder()

    @Test
    fun testResolveCalibratedBaselineExposure() {
        assertEquals(1.15f, DngMetadataPatcher.resolveCalibratedBaselineExposure("Google", "Pixel 11 Pro"), 0.001f)
        assertEquals(1.15f, DngMetadataPatcher.resolveCalibratedBaselineExposure("google", "pixel 8"), 0.001f)
        assertEquals(0.50f, DngMetadataPatcher.resolveCalibratedBaselineExposure("Sony", "ILCE-7M3"), 0.001f)
        assertEquals(0.72f, DngMetadataPatcher.resolveCalibratedBaselineExposure("Fujifilm", "X-T5"), 0.001f)
        assertEquals(0.85f, DngMetadataPatcher.resolveCalibratedBaselineExposure("Samsung", "Galaxy S24"), 0.001f)
    }

    @Test
    fun testPatchBaselineExposureInPlace() {
        val tiffFile = tempFolder.newFile("test_synthetic.dng")

        // Construct synthetic little-endian TIFF container with Tag 50730
        val payloadOffset = 40
        val buffer = ByteBuffer.allocate(64).order(ByteOrder.LITTLE_ENDIAN)

        // 1. TIFF Header (8 bytes)
        buffer.put('I'.code.toByte())
        buffer.put('I'.code.toByte())
        buffer.putShort(42.toShort()) // Magic
        buffer.putInt(8)              // IFD0 offset

        // 2. IFD0 (2 entries)
        buffer.putShort(2.toShort())  // numEntries = 2

        // Entry 0: ImageWidth (Tag 256, LONG, count=1, value=4096)
        buffer.putShort(256.toShort())
        buffer.putShort(4.toShort())
        buffer.putInt(1)
        buffer.putInt(4096)

        // Entry 1: BaselineExposure (Tag 50730, SRATIONAL, count=1, offset=payloadOffset)
        buffer.putShort(50730.toShort())
        buffer.putShort(10.toShort())
        buffer.putInt(1)
        buffer.putInt(payloadOffset)

        // Next IFD offset: 0
        buffer.putInt(0)

        // 3. Payload at offset 40: 0/100 (0.0 EV)
        buffer.position(payloadOffset)
        buffer.putInt(0)   // numerator = 0
        buffer.putInt(100) // denominator = 100

        tiffFile.writeBytes(buffer.array())

        // Execute patch
        val patched = DngMetadataPatcher.updateBaselineExposure(tiffFile, 1.15f)
        assertTrue("Patching must succeed on valid TIFF with Tag 50730", patched)

        // Verify in-place bytes
        RandomAccessFile(tiffFile, "r").use { raf ->
            raf.seek(payloadOffset.toLong())
            val numBytes = ByteArray(4)
            raf.readFully(numBytes)
            val num = ByteBuffer.wrap(numBytes).order(ByteOrder.LITTLE_ENDIAN).int

            val denBytes = ByteArray(4)
            raf.readFully(denBytes)
            val den = ByteBuffer.wrap(denBytes).order(ByteOrder.LITTLE_ENDIAN).int

            assertEquals(1150, num)
            assertEquals(1000, den)
            assertEquals(1.15f, num.toFloat() / den.toFloat(), 0.0001f)
        }
    }

    @Test
    fun testPatchBaselineExposureMissingTagGraceful() {
        val tiffFile = tempFolder.newFile("test_no_tag.dng")
        val buffer = ByteBuffer.allocate(32).order(ByteOrder.LITTLE_ENDIAN)

        // TIFF Header
        buffer.put('I'.code.toByte())
        buffer.put('I'.code.toByte())
        buffer.putShort(42.toShort())
        buffer.putInt(8)

        // IFD0 with 1 non-matching entry
        buffer.putShort(1.toShort())
        buffer.putShort(256.toShort()) // ImageWidth
        buffer.putShort(4.toShort())
        buffer.putInt(1)
        buffer.putInt(1920)
        buffer.putInt(0)

        tiffFile.writeBytes(buffer.array())

        val patched = DngMetadataPatcher.updateBaselineExposure(tiffFile, 1.15f)
        assertFalse("Patching must return false when Tag 50730 is absent", patched)
    }

    @Test
    fun testPatchBaselineExposureInvalidFileGraceful() {
        val nonExistent = File(tempFolder.root, "does_not_exist.dng")
        assertFalse(DngMetadataPatcher.updateBaselineExposure(nonExistent, 1.15f))

        val emptyFile = tempFolder.newFile("empty.dng")
        assertFalse(DngMetadataPatcher.updateBaselineExposure(emptyFile, 1.15f))
    }
}
