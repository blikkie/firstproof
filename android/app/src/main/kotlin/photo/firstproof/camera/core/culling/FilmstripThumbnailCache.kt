package photo.firstproof.camera.core.culling

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.util.Log
import android.util.LruCache
import java.io.File
import java.io.FileOutputStream
import java.io.IOException

/**
 * Dual-tier thumbnail cache (in-memory LRU + signature-keyed disk cache) for the darkroom
 * contact-sheet filmstrip, updated in real time from GPU FBO snapshots.
 */
object FilmstripThumbnailCache {

    private const val TAG = "FilmstripThumbCache"
    private const val CACHE_DIR_NAME = "filmstrip_thumbs"
    private const val MAX_MEMORY_ENTRIES = 48
    private const val JPEG_QUALITY = 82

    private val lock = Any()
    private val memoryCache = LruCache<String, Bitmap>(MAX_MEMORY_ENTRIES)

    fun putInMemory(stem: String, bitmap: Bitmap) {
        if (stem.isBlank() || bitmap.isRecycled) return
        synchronized(lock) {
            memoryCache.put(stem, bitmap)
        }
    }

    fun getInMemory(stem: String): Bitmap? {
        if (stem.isBlank()) return null
        synchronized(lock) {
            val bmp = memoryCache.get(stem) ?: return null
            if (bmp.isRecycled) {
                memoryCache.remove(stem)
                return null
            }
            return bmp
        }
    }

    fun removeInMemory(stem: String) {
        if (stem.isBlank()) return
        synchronized(lock) {
            memoryCache.remove(stem)
        }
    }

    internal fun buildCacheFileName(stem: String, editsSignature: String): String {
        return "${stem}_${editsSignature}.jpg"
    }

    fun saveToDisk(cacheDir: File, stem: String, editsSignature: String, bitmap: Bitmap) {
        if (stem.isBlank() || editsSignature.isBlank() || bitmap.isRecycled) return
        val dir = File(cacheDir, CACHE_DIR_NAME)
        if (!dir.exists() && !dir.mkdirs()) return

        val fileName = buildCacheFileName(stem, editsSignature)
        val target = File(dir, fileName)
        if (target.exists() && target.length() > 0L) return

        // Remove outdated signatures for this stem before writing the current thumbnail
        dir.listFiles { f -> f.isFile && f.name.startsWith("${stem}_") && f.name.endsWith(".jpg") }
            ?.forEach { if (it.name != target.name) it.delete() }

        val tmp = File(dir, "$fileName.tmp")
        try {
            FileOutputStream(tmp).use { out ->
                bitmap.compress(Bitmap.CompressFormat.JPEG, JPEG_QUALITY, out)
            }
            if (!tmp.renameTo(target)) {
                tmp.copyTo(target, overwrite = true)
                tmp.delete()
            }
        } catch (e: IOException) {
            Log.w(TAG, "Failed persisting filmstrip thumbnail for $stem: ${e.message}")
            if (tmp.exists()) tmp.delete()
        }
    }

    fun loadFromDisk(cacheDir: File, stem: String, editsSignature: String): Bitmap? {
        if (stem.isBlank() || editsSignature.isBlank()) return null
        val target = File(File(cacheDir, CACHE_DIR_NAME), buildCacheFileName(stem, editsSignature))
        if (!target.exists() || target.length() <= 0L) return null
        val decoded = try {
            BitmapFactory.decodeFile(target.absolutePath)
        } catch (e: Exception) {
            Log.w(TAG, "Failed decoding disk filmstrip thumbnail for $stem: ${e.message}")
            null
        }
        if (decoded != null) {
            putInMemory(stem, decoded)
        }
        return decoded
    }

    fun clearDiskForStem(cacheDir: File, stem: String) {
        if (stem.isBlank()) return
        val dir = File(cacheDir, CACHE_DIR_NAME)
        if (!dir.exists()) return
        dir.listFiles { f -> f.isFile && f.name.startsWith("${stem}_") && f.name.endsWith(".jpg") }
            ?.forEach { it.delete() }
    }
}
