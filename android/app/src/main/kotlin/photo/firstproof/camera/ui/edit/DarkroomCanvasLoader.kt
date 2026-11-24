package photo.firstproof.camera.ui.edit

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import androidx.compose.foundation.background
import kotlinx.coroutines.delay
import photo.firstproof.camera.core.culling.CullingItem
import uniffi.firstproof_core.extractPreview
import java.io.File

/**
 * Loads a texture bitmap from the companion JPEG or embedded RAW preview.
 * Retries for up to 1.5s if companion JPEG is still being finalized by background export.
 */
internal suspend fun loadCanvasBitmap(item: CullingItem): Bitmap? {
    return try {
        for (retry in 0..10) {
            val jpegFile = item.companionJpegFile
            if (jpegFile != null && jpegFile.exists() && jpegFile.length() > 0) {
                val bmp = decodeSampledBitmapFromFile(jpegFile, 2048, 2048)
                if (bmp != null) return bmp
            } else if (item.dngFile.exists()) {
                val previewBytes = extractPreview(item.dngFile.absolutePath)
                if (previewBytes != null && previewBytes.isNotEmpty()) {
                    val opts = BitmapFactory.Options().apply { inSampleSize = 2 }
                    val bmp = BitmapFactory.decodeByteArray(previewBytes, 0, previewBytes.size, opts)
                    if (bmp != null) return bmp
                }
            }
            if (retry < 10) {
                delay(150)
            }
        }
        null
    } catch (e: Exception) {
        if (e is kotlinx.coroutines.CancellationException) throw e
        null
    }
}

private fun decodeSampledBitmapFromFile(file: File, reqWidth: Int, reqHeight: Int): Bitmap? {
    val options = BitmapFactory.Options().apply { inJustDecodeBounds = true }
    BitmapFactory.decodeFile(file.absolutePath, options)

    var inSampleSize = 1
    val height = options.outHeight
    val width = options.outWidth

    if (height > reqHeight || width > reqWidth) {
        val halfHeight = height / 2
        val halfWidth = width / 2
        while ((halfHeight / inSampleSize) >= reqHeight && (halfWidth / inSampleSize) >= reqWidth) {
            inSampleSize *= 2
        }
    }

    val decodeOpts = BitmapFactory.Options().apply {
        this.inSampleSize = inSampleSize
    }
    return BitmapFactory.decodeFile(file.absolutePath, decodeOpts)
}
