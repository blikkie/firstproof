package photo.firstproof.camera.core.culling

import android.util.Log
import photo.firstproof.camera.core.capture.DefaultEditSettings
import photo.firstproof.camera.ui.main.DarkroomEditsReducer
import photo.firstproof.camera.ui.main.safeEditsSignature
import uniffi.firstproof_core.XmpDataRecord
import uniffi.firstproof_core.readXmp
import uniffi.firstproof_core.writeXmp
import java.io.File

/**
 * CullingRepository manages discovery and non-destructive triage of photographic captures.
 *
 * Invariant: Star ratings (`1`..`5`) and pick/reject status flags (`P`/`X`) are written
 * strictly to canonical `.xmp` sidecars next to master `.dng` files, preserving the
 * immutable raw sensor bytes.
 */
class CullingRepository(private val storageDir: File) {

    companion object {
        private const val TAG = "CullingRepository"
    }

    /**
     * Scans [storageDir] for all DNG capture masters, resolves their companion proof JPEGs
     * and XMP sidecars, reads their culling ratings and status, and returns them sorted
     * newest first.
     */
    fun loadCaptures(): List<CullingItem> {
        if (!storageDir.exists() || !storageDir.isDirectory) {
            return emptyList()
        }

        val dngFiles = storageDir.listFiles { file ->
            file.isFile && (file.name.endsWith(".dng", ignoreCase = true))
        } ?: return emptyList()

        return dngFiles
            .map { dngFile -> resolveCullingItem(dngFile) }
            .sortedByDescending { it.timestamp }
    }

    /**
     * Resolves a [CullingItem] from a given master DNG file.
     */
    fun resolveCullingItem(dngFile: File): CullingItem {
        val fileName = dngFile.name
        val stem = when {
            fileName.endsWith(".RAW-02.ORIGINAL.dng", ignoreCase = true) ->
                fileName.substring(0, fileName.length - ".RAW-02.ORIGINAL.dng".length)
            fileName.contains("-02.ORIGINAL.dng", ignoreCase = true) ->
                fileName.substring(0, fileName.indexOf("-02.ORIGINAL.dng", ignoreCase = true))
            fileName.endsWith(".dng", ignoreCase = true) ->
                fileName.substring(0, fileName.length - ".dng".length)
            else -> fileName
        }

        // Companion JPEG resolution (handles standard RAW, Motion Photos, and Top Shot)
        val candidateJpegs = mutableListOf<File>()
        candidateJpegs.add(File(storageDir, "$stem.RAW-01.COVER.jpg"))
        candidateJpegs.add(File(storageDir, "$stem.RAW-01.MP.COVER.jpg"))
        if (fileName.contains("-02.ORIGINAL.dng", ignoreCase = true)) {
            candidateJpegs.add(File(storageDir, fileName.replace("-02.ORIGINAL.dng", "-01.COVER.jpg", ignoreCase = true)))
            candidateJpegs.add(File(storageDir, fileName.replace("-02.ORIGINAL.dng", "-01.MP.COVER.jpg", ignoreCase = true)))
        }
        candidateJpegs.add(File(storageDir, "$stem.jpg"))
        val companionJpeg = candidateJpegs.firstOrNull { it.exists() && it.length() > 0 && it.name.endsWith(".jpg", ignoreCase = true) }

        // Sidecar resolution: prefer <dngFile.name>.xmp, then <stem>.xmp
        val dngXmp = File(storageDir, "${dngFile.name}.xmp")
        val stemXmp = File(storageDir, "$stem.xmp")
        val xmpFile = if (dngXmp.exists()) dngXmp else if (stemXmp.exists()) stemXmp else dngXmp

        var rating = 0
        var status = "NONE"
        var hasEdits = false
        var editsSignature: String? = null

        if (xmpFile.exists()) {
            try {
                val record = readXmp(xmpFile.absolutePath)
                if (record != null) {
                    rating = record.rating ?: 0
                    status = record.status
                    val baselineOrientation = resolveExifOrientationForEditsCheck(dngFile, record.edits)
                    hasEdits = DarkroomEditsReducer.computeHasEdits(
                        edits = record.edits,
                        asShotTemp = record.asShotTemperature ?: 5500.0f,
                        asShotTint = record.asShotTint ?: 0.0f,
                        exifRotation = baselineOrientation.first,
                        exifFlipH = baselineOrientation.second,
                        exifFlipV = baselineOrientation.third
                    )
                    if (hasEdits) {
                        editsSignature = safeEditsSignature(record.edits)
                    }
                }
            } catch (e: Exception) {
                Log.w(TAG, "Failed to read XMP for ${dngFile.name}: ${e.message}")
            }
        }

        return CullingItem(
            stem = stem,
            dngFile = dngFile,
            companionJpegFile = companionJpeg,
            xmpFile = xmpFile,
            rating = rating,
            status = status,
            timestamp = dngFile.lastModified(),
            hasEdits = hasEdits,
            editsSignature = editsSignature
        )
    }

    /**
     * Updates the star rating (`0`..`5`) for [item], serializing it immediately to [item.xmpFile].
     * Passing `0` clears the rating.
     */
    fun updateRating(item: CullingItem, newRating: Int): CullingItem {
        val clampedRating = newRating.coerceIn(0, 5)
        val existingRecord = readOrCreateRecord(item)
        val updatedRecord = existingRecord.copy(rating = if (clampedRating > 0) clampedRating else null)

        writeRecord(item.xmpFile, updatedRecord)
        return item.copy(rating = clampedRating)
    }

    /**
     * Updates the pick/reject triage status for [item], serializing it immediately to [item.xmpFile].
     * Standard status strings: `"PICK"`, `"REJECT"`, `"NONE"`.
     */
    fun updateStatus(item: CullingItem, newStatus: String): CullingItem {
        val canonicalStatus = when (newStatus.uppercase()) {
            "PICK", "P" -> "PICK"
            "REJECT", "X" -> "REJECT"
            else -> "NONE"
        }
        val existingRecord = readOrCreateRecord(item)
        val updatedRecord = existingRecord.copy(status = canonicalStatus)

        writeRecord(item.xmpFile, updatedRecord)
        return item.copy(status = canonicalStatus)
    }

    /**
     * Reads the current canonical XMP data record for [item] if present on disk.
     */
    fun readXmpRecord(item: CullingItem): XmpDataRecord? {
        if (!item.xmpFile.exists()) return null
        return try {
            readXmp(item.xmpFile.absolutePath)
        } catch (e: Exception) {
            Log.w(TAG, "Failed reading XMP for ${item.stem}: ${e.message}")
            null
        }
    }

    /**
     * Extracts optical and sensor capture EXIF metadata from the master DNG file.
     */
    fun readExifMetadata(item: CullingItem): uniffi.firstproof_core.ImageMetadata? {
        if (!item.dngFile.exists()) return null
        return try {
            uniffi.firstproof_core.extractMetadata(item.dngFile.absolutePath)
        } catch (e: Exception) {
            Log.w(TAG, "Failed reading EXIF for ${item.stem}: ${e.message}")
            null
        }
    }

    /**
     * Persists updated develop adjustments to the photo's companion XMP sidecar.
     */
    fun updateEdits(item: CullingItem, newEdits: uniffi.firstproof_engine.EditSettings): Boolean {
        val existingRecord = readOrCreateRecord(item)
        val updatedRecord = existingRecord.copy(edits = newEdits)
        return writeRecord(item.xmpFile, updatedRecord)
    }

    /**
     * Updates IPTC / XMP metadata fields (Title, Description, Creator, Copyright, Keywords)
     * non-destructively to the photo's companion sidecar.
     */
    fun updateMetadata(
        item: CullingItem,
        title: String?,
        description: String?,
        creator: String?,
        copyright: String?,
        keywords: List<String>
    ): Boolean {
        val existingRecord = readOrCreateRecord(item)
        val updatedRecord = existingRecord.copy(
            title = title,
            description = description,
            creator = creator,
            copyright = copyright,
            keywords = keywords
        )
        return writeRecord(item.xmpFile, updatedRecord)
    }

    /**
     * Resolves default edit settings for a capture item, populating camera as-shot
     * white balance and EXIF orientation when available.
     */
    fun resolveBaselineEdits(item: CullingItem): Pair<uniffi.firstproof_engine.EditSettings, Pair<Float, Float>> {
        var asShotTemp = 5500.0f
        var asShotTint = 0.0f
        var exifRot = 0
        var exifFlipH = false
        var exifFlipV = false

        if (item.dngFile.exists()) {
            try {
                val wb = uniffi.firstproof_core.getAsShotWhiteBalance(item.dngFile.absolutePath)
                if (wb != null) {
                    asShotTemp = wb.temperature
                    asShotTint = wb.tint
                }
            } catch (e: Exception) {
                Log.w(TAG, "Error extracting as-shot WB for ${item.stem}: ${e.message}")
            }

            try {
                val exif = readExifMetadata(item)
                if (exif?.orientation != null) {
                    val decoded = uniffi.firstproof_core.decodeExifOrientation(exif.orientation!!)
                    exifRot = decoded.rotation
                    exifFlipH = decoded.flipHorizontal
                    exifFlipV = decoded.flipVertical
                }
            } catch (e: Exception) {
                Log.w(TAG, "Error decoding EXIF orientation for ${item.stem}: ${e.message}")
            }
        }

        val baselineEdits = DefaultEditSettings.create().copy(
            rotation = exifRot,
            flipHorizontal = exifFlipH,
            flipVertical = exifFlipV,
            temperature = asShotTemp,
            tint = asShotTint
        )
        return Pair(baselineEdits, Pair(asShotTemp, asShotTint))
    }

    private fun readOrCreateRecord(item: CullingItem): XmpDataRecord {
        if (item.xmpFile.exists()) {
            try {
                val existing = readXmp(item.xmpFile.absolutePath)
                if (existing != null) return existing
            } catch (e: Exception) {
                Log.w(TAG, "Error reading existing XMP, generating fallback: ${e.message}")
            }
        }

        val (baselineEdits, wb) = resolveBaselineEdits(item)
        val (asShotTemp, asShotTint) = wb

        return XmpDataRecord(
            rating = if (item.rating in 1..5) item.rating else null,
            status = item.status,
            title = null,
            description = "First Proof Archival Master",
            creator = null,
            copyright = null,
            keywords = listOf("FirstProof"),
            latitude = null,
            longitude = null,
            edits = baselineEdits,
            asShotTemperature = asShotTemp,
            asShotTint = asShotTint,
            collections = emptyList()
        )
    }

    private fun resolveExifOrientationForEditsCheck(
        dngFile: File,
        edits: uniffi.firstproof_engine.EditSettings
    ): Triple<Int, Boolean, Boolean> {
        if ((edits.rotation == 0 && !edits.flipHorizontal && !edits.flipVertical) || !dngFile.exists()) {
            return Triple(0, false, false)
        }
        return try {
            val exif = uniffi.firstproof_core.extractMetadata(dngFile.absolutePath)
            val orientation = exif?.orientation
            if (orientation != null) {
                val decoded = uniffi.firstproof_core.decodeExifOrientation(orientation)
                Triple(decoded.rotation, decoded.flipHorizontal, decoded.flipVertical)
            } else {
                Triple(0, false, false)
            }
        } catch (e: Exception) {
            Log.w(TAG, "Failed resolving EXIF orientation for ${dngFile.name}: ${e.message}")
            Triple(0, false, false)
        }
    }

    private fun writeRecord(xmpFile: File, record: XmpDataRecord): Boolean {
        return try {
            writeXmp(xmpFile.absolutePath, record)
        } catch (e: Exception) {
            Log.e(TAG, "Failed writing XMP to ${xmpFile.absolutePath}: ${e.message}", e)
            false
        }
    }
}
