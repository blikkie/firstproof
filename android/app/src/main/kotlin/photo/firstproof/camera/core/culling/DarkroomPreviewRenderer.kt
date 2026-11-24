package photo.firstproof.camera.core.culling

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.util.Log
import android.util.LruCache
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import uniffi.firstproof_core.editsCacheSignature
import uniffi.firstproof_core.exportPhoto
import uniffi.firstproof_engine.DemosaicQuality
import uniffi.firstproof_engine.EditSettings
import uniffi.firstproof_engine.ExportColorSpace
import uniffi.firstproof_engine.ExportRenderingIntent
import uniffi.firstproof_engine.RenderTier
import java.io.File

/**
 * High-performance, color-managed preview renderer for the interactive mobile darkroom.
 *
 * Utilizes the canonical First Proof Rust engine export pipeline via UniFFI at Viewport tier,
 * applying scene-referred adjustments, emulsion archetypes, and print media substrates in
 * wide-gamut Linear Rec.2020 space with terminal AgX tone mapping.
 *
 * Dual-layer caching:
 * 1. In-memory LRU cache for immediate frame-to-frame responsiveness.
 * 2. On-disk JPEG cache keyed by photo stem and deterministic edits signature.
 */
object DarkroomPreviewRenderer {
    private const val TAG = "DarkroomPreviewRenderer"

    // In-memory cache holding up to 8 rendered bitmaps (~15-20MB total)
    private val memoryCache = object : LruCache<String, Bitmap>(8) {}

    /**
     * Renders a color-managed preview of [item] with [edits] applied.
     * Returns a decoded [Bitmap] on success, or `null` if rendering failed.
     */
    suspend fun renderPreview(
        cacheDir: File,
        item: CullingItem,
        edits: EditSettings
    ): Bitmap? = withContext(Dispatchers.IO) {
        val signature = try {
            editsCacheSignature(edits)
        } catch (e: Exception) {
            Log.w(TAG, "editsCacheSignature failed, falling back to hashCode: ${e.message}")
            edits.hashCode().toString()
        }

        val cacheKey = "${item.stem}_$signature"

        // 1. Check in-memory LRU cache
        memoryCache.get(cacheKey)?.let { return@withContext it }

        // 2. Check disk cache
        val previewDir = File(cacheDir, "darkroom_previews")
        if (!previewDir.exists()) {
            previewDir.mkdirs()
        }

        val cachedFile = File(previewDir, "$cacheKey.jpg")
        if (cachedFile.exists() && cachedFile.length() > 0) {
            try {
                val bitmap = BitmapFactory.decodeFile(cachedFile.absolutePath)
                if (bitmap != null) {
                    memoryCache.put(cacheKey, bitmap)
                    return@withContext bitmap
                }
            } catch (e: Exception) {
                Log.w(TAG, "Failed decoding cached preview: ${e.message}")
            }
        }

        // 3. Resolve input file: prefer raw DNG, fallback to companion JPEG
        val inputFile = when {
            item.dngFile.exists() -> item.dngFile
            item.companionJpegFile?.exists() == true -> item.companionJpegFile
            else -> return@withContext null
        }

        val tempFile = File(previewDir, "$cacheKey.tmp_${System.currentTimeMillis()}")
        val success = try {
            exportPhoto(
                inputPath = inputFile.absolutePath,
                outputPath = tempFile.absolutePath,
                edits = edits,
                lensCoeffs = null,
                quality = 85u,
                maxDimension = 1280u,
                colorSpace = ExportColorSpace.SRGB,
                renderingIntent = ExportRenderingIntent.RELATIVE_COLORIMETRIC,
                ultraHdr = false,
                demosaicQuality = DemosaicQuality.STANDARD,
                renderTier = RenderTier.VIEWPORT
            )
        } catch (e: Exception) {
            Log.e(TAG, "exportPhoto failed for ${item.stem}: ${e.message}", e)
            false
        }

        if (success && tempFile.exists() && tempFile.length() > 0) {
            if (tempFile.renameTo(cachedFile)) {
                val bitmap = BitmapFactory.decodeFile(cachedFile.absolutePath)
                if (bitmap != null) {
                    memoryCache.put(cacheKey, bitmap)
                    return@withContext bitmap
                }
            } else {
                val bitmap = BitmapFactory.decodeFile(tempFile.absolutePath)
                tempFile.delete()
                if (bitmap != null) {
                    memoryCache.put(cacheKey, bitmap)
                    return@withContext bitmap
                }
            }
        } else {
            if (tempFile.exists()) tempFile.delete()
        }

        null
    }

    /**
     * Clears all in-memory preview bitmaps.
     */
    fun clearMemoryCache() {
        memoryCache.evictAll()
    }
}
