package photo.firstproof.camera.core.share

import android.content.ClipData
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.util.Log
import androidx.core.content.FileProvider
import photo.firstproof.camera.core.capture.DefaultEditSettings
import photo.firstproof.camera.core.culling.CullingItem
import uniffi.firstproof_core.BatchExportItemRecord
import uniffi.firstproof_core.LensCorrectionCoefficientsRecord
import uniffi.firstproof_core.exportBatchPhotos
import uniffi.firstproof_core.readXmp
import uniffi.firstproof_engine.DemosaicQuality
import uniffi.firstproof_engine.EditSettings
import uniffi.firstproof_engine.ExportColorSpace
import uniffi.firstproof_engine.ExportRenderingIntent
import uniffi.firstproof_engine.RenderTier
import java.io.File
import java.security.MessageDigest

enum class ExportFormat(val label: String, val extension: String, val mimeType: String) {
    JPEG("JPEG (.jpg)", "jpg", "image/jpeg"),
    TIFF("16-bit TIFF", "tiff", "image/tiff")
}

enum class ExportDimension(val label: String, val maxPixels: UInt?) {
    ORIGINAL("Original", null),
    WEB_2048("2048px", 2048u),
    UHD_3840("3840px", 3840u)
}

data class ExportShareOptions(
    val format: ExportFormat = ExportFormat.JPEG,
    val jpegQuality: Int = 90,
    val colorSpace: ExportColorSpace = ExportColorSpace.SRGB,
    val dimension: ExportDimension = ExportDimension.ORIGINAL,
    val demosaicQuality: DemosaicQuality = DemosaicQuality.STANDARD
)

/**
 * ProofShareService prepares finished archival proof JPEGs or 16-bit TIFFs reflecting active
 * darkroom edits and invokes the native Android OS Share Sheet (`Intent.ACTION_SEND`).
 *
 * Invariant: Never alters or mutates master raw sensor DNG bytes during share.
 */
class ProofShareService(private val context: Context) {

    companion object {
        private const val TAG = "ProofShareService"

        /**
         * Computes a deterministic short cache signature for [edits] so cached share renders
         * automatically invalidate whenever any develop adjustment changes.
         */
        fun editsCacheSignature(edits: EditSettings): String {
            val digest = MessageDigest.getInstance("SHA-256")
                .digest(edits.toString().toByteArray(Charsets.UTF_8))
            return digest.take(6).joinToString("") { "%02x".format(it) }
        }

        /**
         * Computes a deterministic short cache signature combining [edits] and [options].
         * Ignores JPEG quality differences when exporting lossless 16-bit TIFF.
         */
        fun exportCacheSignature(
            edits: EditSettings,
            options: ExportShareOptions,
            lensCoefficients: LensCorrectionCoefficientsRecord? = null
        ): String {
            val effectiveQuality = if (options.format == ExportFormat.JPEG) {
                options.jpegQuality.coerceIn(50, 100)
            } else {
                0
            }
            val payload = listOf(
                edits.toString(),
                options.format.name,
                effectiveQuality.toString(),
                options.colorSpace.name,
                options.dimension.maxPixels?.toString() ?: "orig",
                options.demosaicQuality.name,
                lensCoefficients?.toString() ?: "none"
            ).joinToString("|")
            val digest = MessageDigest.getInstance("SHA-256")
                .digest(payload.toByteArray(Charsets.UTF_8))
            return digest.take(6).joinToString("") { "%02x".format(it) }
        }

        fun buildOutputFileName(
            stem: String,
            edits: EditSettings,
            options: ExportShareOptions,
            lensCoefficients: LensCorrectionCoefficientsRecord? = null
        ): String {
            val sig = exportCacheSignature(edits, options, lensCoefficients)
            return "${stem}_$sig.proof.${options.format.extension}"
        }

        fun resolveMimeType(file: File): String {
            return when (file.extension.lowercase()) {
                "tiff", "tif" -> ExportFormat.TIFF.mimeType
                else -> ExportFormat.JPEG.mimeType
            }
        }
    }

    /**
     * Renders a finished proof for [item] with [activeEdits] and [options], returning an
     * [Intent] ready for [Context.startActivity] with the Android system chooser.
     */
    fun createShareChooserIntent(
        item: CullingItem,
        activeEdits: EditSettings? = null,
        options: ExportShareOptions = ExportShareOptions(),
        lensCoefficients: LensCorrectionCoefficientsRecord? = null
    ): Intent? {
        val proofFile = resolveOrRenderProof(item, activeEdits, options, lensCoefficients) ?: return null

        val authority = "${context.packageName}.fileprovider"
        val contentUri: Uri = try {
            FileProvider.getUriForFile(context, authority, proofFile)
        } catch (e: Exception) {
            Log.e(TAG, "FileProvider failed to generate URI for ${proofFile.absolutePath}: ${e.message}", e)
            return null
        }

        val mimeType = resolveMimeType(proofFile)
        val sendIntent = Intent(Intent.ACTION_SEND).apply {
            type = mimeType
            putExtra(Intent.EXTRA_STREAM, contentUri)
            putExtra(Intent.EXTRA_SUBJECT, "First Proof - ${item.stem}")
            clipData = ClipData.newUri(context.contentResolver, proofFile.name, contentUri)
            addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        }

        return Intent.createChooser(sendIntent, "Share Archival Proof")
    }

    /**
     * Renders a finished proof JPEG or 16-bit TIFF from the master DNG reflecting [activeEdits]
     * (or the XMP sidecar if [activeEdits] is null) and [options], cached by [exportCacheSignature].
     * Falls back to [CullingItem.companionJpegFile] only when no master DNG exists.
     */
    fun resolveOrRenderProof(
        item: CullingItem,
        activeEdits: EditSettings? = null,
        options: ExportShareOptions = ExportShareOptions(),
        lensCoefficients: LensCorrectionCoefficientsRecord? = null
    ): File? {
        if (!item.dngFile.exists() || item.dngFile.length() == 0L) {
            val existingJpeg = item.companionJpegFile
            if (existingJpeg != null && existingJpeg.exists() && existingJpeg.length() > 0) {
                return existingJpeg
            }
            Log.w(TAG, "Master DNG does not exist: ${item.dngFile.absolutePath}")
            return null
        }

        return try {
            var edits = activeEdits ?: if (item.xmpFile.exists()) {
                readXmp(item.xmpFile.absolutePath)?.edits ?: DefaultEditSettings.create()
            } else {
                DefaultEditSettings.create()
            }

            // If temperature is untouched default (5500K), set to 0.0f so Rust export pipeline uses as-shot AWB
            if (edits.temperature == 5500.0f) {
                edits = edits.copy(temperature = 0.0f)
            }
            // If rotation is 0 and DNG has EXIF orientation, apply it for upright export
            if (edits.rotation == 0) {
                try {
                    val exif = uniffi.firstproof_core.extractMetadata(item.dngFile.absolutePath)
                    if (exif?.orientation != null) {
                        val decoded = uniffi.firstproof_core.decodeExifOrientation(exif.orientation!!)
                        edits = edits.copy(
                            rotation = decoded.rotation,
                            flipHorizontal = decoded.flipHorizontal,
                            flipVertical = decoded.flipVertical
                        )
                    }
                } catch (e: Exception) {
                    Log.w(TAG, "Failed resolving EXIF orientation for share: ${e.message}")
                }
            }

            val shareDir = File(context.cacheDir, "proof_shares").apply { if (!exists()) mkdirs() }
            val targetFile = File(shareDir, buildOutputFileName(item.stem, edits, options, lensCoefficients))

            if (targetFile.exists() && targetFile.length() > 0L) {
                return targetFile
            }

            // Prune stale cached renders for this photo stem before writing the new one
            shareDir.listFiles { f ->
                f.name.startsWith("${item.stem}_") &&
                    (f.name.endsWith(".proof.jpg") || f.name.endsWith(".proof.tiff"))
            }?.forEach { it.delete() }

            val exportItem = BatchExportItemRecord(
                inputPath = item.dngFile.absolutePath,
                outputPath = targetFile.absolutePath,
                edits = edits,
                lensCoeffs = lensCoefficients,
                quality = options.jpegQuality.coerceIn(50, 100).toUInt(),
                maxDimension = options.dimension.maxPixels,
                colorSpace = options.colorSpace,
                renderingIntent = ExportRenderingIntent.RELATIVE_COLORIMETRIC,
                ultraHdr = false,
                demosaicQuality = options.demosaicQuality,
                renderTier = RenderTier.ARCHIVAL_EXPORT
            )

            // Do not mutate output via ExifInterface.saveAttributes so embedded ICC profiles remain intact
            val results = exportBatchPhotos(listOf(exportItem))
            val firstResult = results.firstOrNull()
            if (firstResult?.success == true && targetFile.exists() && targetFile.length() > 0L) {
                targetFile
            } else {
                Log.e(TAG, "Archival proof export failed for ${item.stem}: ${firstResult?.errorMessage ?: "unknown error"}")
                null
            }
        } catch (e: Exception) {
            Log.e(TAG, "Export failed with exception: ${e.message}", e)
            null
        }
    }
}
