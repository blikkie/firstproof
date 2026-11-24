package photo.firstproof.camera.core.share

import android.content.Context
import android.content.Intent
import android.net.Uri
import android.util.Log
import androidx.core.content.FileProvider
import photo.firstproof.camera.core.capture.DefaultEditSettings
import photo.firstproof.camera.core.culling.CullingItem
import uniffi.firstproof_core.BatchExportItemRecord
import uniffi.firstproof_core.exportBatchPhotos
import uniffi.firstproof_core.readXmp
import uniffi.firstproof_engine.DemosaicQuality
import uniffi.firstproof_engine.EditSettings
import uniffi.firstproof_engine.ExportColorSpace
import uniffi.firstproof_engine.ExportRenderingIntent
import uniffi.firstproof_engine.RenderTier
import java.io.File
import java.security.MessageDigest

/**
 * ProofShareService prepares finished archival proof JPEGs reflecting active
 * darkroom edits and invokes the native Android OS Share Sheet (`Intent.ACTION_SEND`).
 *
 * Invariant: Never alters or mutates master raw sensor DNG bytes during share.
 */
class ProofShareService(private val context: Context) {

    companion object {
        private const val TAG = "ProofShareService"

        /**
         * Computes a deterministic short cache signature for [edits] so cached share JPEGs
         * automatically invalidate whenever any develop adjustment changes.
         */
        fun editsCacheSignature(edits: EditSettings): String {
            val digest = MessageDigest.getInstance("SHA-256")
                .digest(edits.toString().toByteArray(Charsets.UTF_8))
            return digest.take(6).joinToString("") { "%02x".format(it) }
        }
    }

    /**
     * Renders a finished proof JPEG for [item] with [activeEdits] and produces an
     * [Intent] ready for [Context.startActivity] with the Android system chooser.
     */
    fun createShareChooserIntent(item: CullingItem, activeEdits: EditSettings? = null): Intent? {
        val jpegFile = resolveOrRenderProofJpeg(item, activeEdits) ?: return null

        val authority = "${context.packageName}.fileprovider"
        val contentUri: Uri = try {
            FileProvider.getUriForFile(context, authority, jpegFile)
        } catch (e: Exception) {
            Log.e(TAG, "FileProvider failed to generate URI for ${jpegFile.absolutePath}: ${e.message}", e)
            return null
        }

        val sendIntent = Intent(Intent.ACTION_SEND).apply {
            type = "image/jpeg"
            putExtra(Intent.EXTRA_STREAM, contentUri)
            putExtra(Intent.EXTRA_SUBJECT, "First Proof - ${item.stem}")
            addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        }

        return Intent.createChooser(sendIntent, "Share Archival Proof")
    }

    /**
     * Renders a finished proof JPEG from the master DNG reflecting [activeEdits] (or the
     * XMP sidecar if [activeEdits] is null), cached by [editsCacheSignature].
     * Falls back to [CullingItem.companionJpegFile] only when no master DNG exists.
     */
    fun resolveOrRenderProofJpeg(item: CullingItem, activeEdits: EditSettings? = null): File? {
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
                } catch (t: Throwable) {
                    Log.w(TAG, "Failed resolving EXIF orientation for share: ${t.message}")
                }
            }

            val sig = editsCacheSignature(edits)
            val shareDir = File(context.cacheDir, "proof_shares").apply { if (!exists()) mkdirs() }
            val targetJpeg = File(shareDir, "${item.stem}_$sig.proof.jpg")

            if (targetJpeg.exists() && targetJpeg.length() > 0) {
                return targetJpeg
            }

            // Prune stale cached renders for this photo stem before writing the new one
            shareDir.listFiles { f -> f.name.startsWith("${item.stem}_") && f.name.endsWith(".proof.jpg") }
                ?.forEach { it.delete() }

            val exportItem = BatchExportItemRecord(
                inputPath = item.dngFile.absolutePath,
                outputPath = targetJpeg.absolutePath,
                edits = edits,
                lensCoeffs = null,
                quality = 92u,
                maxDimension = null,
                colorSpace = ExportColorSpace.SRGB,
                renderingIntent = ExportRenderingIntent.PERCEPTUAL,
                ultraHdr = false,
                demosaicQuality = DemosaicQuality.STANDARD,
                renderTier = RenderTier.ARCHIVAL_EXPORT
            )

            val results = exportBatchPhotos(listOf(exportItem))
            if (results.firstOrNull()?.success == true && targetJpeg.exists()) {
                targetJpeg
            } else {
                Log.e(TAG, "Fast batch export failed for ${item.stem}")
                null
            }
        } catch (t: Throwable) {
            Log.e(TAG, "Export failed with exception: ${t.message}", t)
            null
        }
    }
}
