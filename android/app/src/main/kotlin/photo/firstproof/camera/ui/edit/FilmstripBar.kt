package photo.firstproof.camera.ui.edit

import android.graphics.BitmapFactory
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import photo.firstproof.camera.core.culling.CullingItem
import photo.firstproof.camera.core.culling.FilmstripThumbnailCache
import photo.firstproof.camera.ui.common.AccentNeutral
import photo.firstproof.camera.ui.common.DarkBackground
import photo.firstproof.camera.ui.common.PickGreen
import photo.firstproof.camera.ui.common.RejectRed
import photo.firstproof.camera.ui.common.SurfaceDark
import photo.firstproof.camera.ui.common.TextSecondary
import uniffi.firstproof_core.extractPreview
import java.io.File

/**
 * Mobile contact sheet filmstrip dock for fluid, thumb-scrollable culling review.
 */
@Composable
fun FilmstripBar(
    items: List<CullingItem>,
    selectedItem: CullingItem?,
    thumbnailVersions: Map<String, Long> = emptyMap(),
    onSelectItem: (CullingItem) -> Unit,
    modifier: Modifier = Modifier
) {
    val listState = rememberLazyListState()

    // Keep selected item visible in carousel
    LaunchedEffect(selectedItem) {
        val index = items.indexOfFirst { it.stem == selectedItem?.stem }
        if (index >= 0) {
            listState.animateScrollToItem(index)
        }
    }

    Box(
        modifier = modifier
            .fillMaxWidth()
            .height(72.dp)
            .background(DarkBackground)
    ) {
        if (items.isEmpty()) {
            Box(
                modifier = Modifier.fillMaxSize(),
                contentAlignment = Alignment.Center
            ) {
                Text(
                    text = "NO CAPTURES IN ROLL",
                    color = TextSecondary,
                    fontSize = 11.sp,
                    fontFamily = FontFamily.Monospace
                )
            }
        } else {
            LazyRow(
                state = listState,
                modifier = Modifier.fillMaxSize(),
                contentPadding = PaddingValues(horizontal = 12.dp, vertical = 6.dp),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                itemsIndexed(items, key = { _, item -> item.stem }) { _, item ->
                    val isSelected = item.stem == selectedItem?.stem
                    FilmstripThumbnailCard(
                        item = item,
                        isSelected = isSelected,
                        thumbnailVersion = thumbnailVersions[item.stem] ?: 0L,
                        onClick = { onSelectItem(item) }
                    )
                }
            }
        }
    }
}

@Composable
fun FilmstripThumbnailCard(
    item: CullingItem,
    isSelected: Boolean,
    thumbnailVersion: Long = 0L,
    onClick: () -> Unit
) {
    val context = LocalContext.current
    val thumbnailBitmap by produceState<android.graphics.Bitmap?>(
        initialValue = FilmstripThumbnailCache.getInMemory(item.stem),
        key1 = item.stem,
        key2 = thumbnailVersion,
        key3 = item.editsSignature
    ) {
        val memCached = FilmstripThumbnailCache.getInMemory(item.stem)
        if (memCached != null) {
            value = memCached
            return@produceState
        }
        value = withContext(Dispatchers.IO) {
            val sig = item.editsSignature
            if (sig != null) {
                FilmstripThumbnailCache.loadFromDisk(context.cacheDir, item.stem, sig)
                    ?: loadThumbnailBitmap(item)
            } else {
                loadThumbnailBitmap(item)
            }
        }
    }

    Box(
        modifier = Modifier
            .size(width = 68.dp, height = 54.dp)
            .clip(RoundedCornerShape(4.dp))
            .background(SurfaceDark)
            .border(
                width = if (isSelected) 2.dp else 1.dp,
                color = if (isSelected) AccentNeutral else Color(0xFF2C2C2C),
                shape = RoundedCornerShape(4.dp)
            )
            .clickable(onClick = onClick)
    ) {
        // Thumbnail Image or Monospace Placeholder
        if (thumbnailBitmap != null) {
            Image(
                bitmap = thumbnailBitmap!!.asImageBitmap(),
                contentDescription = item.stem,
                contentScale = ContentScale.Crop,
                modifier = Modifier.fillMaxSize()
            )
        } else {
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .padding(4.dp),
                contentAlignment = Alignment.Center
            ) {
                Text(
                    text = item.stem.takeLast(4),
                    color = TextSecondary,
                    fontSize = 10.sp,
                    fontFamily = FontFamily.Monospace
                )
            }
        }

        // Triage Status Micro-Badge (Top Left)
        if (item.isPick || item.isReject) {
            Box(
                modifier = Modifier
                    .padding(2.dp)
                    .size(14.dp)
                    .clip(CircleShape)
                    .background(if (item.isPick) PickGreen else RejectRed)
                    .align(Alignment.TopStart),
                contentAlignment = Alignment.Center
            ) {
                Text(
                    text = if (item.isPick) "P" else "X",
                    color = Color.Black,
                    fontSize = 9.sp,
                    fontWeight = FontWeight.Bold,
                    fontFamily = FontFamily.Monospace
                )
            }
        }

        // Star Rating Micro-Badge (Top Right)
        if (item.hasRating) {
            Box(
                modifier = Modifier
                    .padding(2.dp)
                    .clip(RoundedCornerShape(3.dp))
                    .background(Color.Black.copy(alpha = 0.75f))
                    .align(Alignment.TopEnd)
                    .padding(horizontal = 3.dp, vertical = 1.dp)
            ) {
                Text(
                    text = "★${item.rating}",
                    color = AccentNeutral,
                    fontSize = 8.sp,
                    fontWeight = FontWeight.Bold,
                    fontFamily = FontFamily.Monospace
                )
            }
        }

        // Edited-State Micro-Badge (Bottom Right)
        if (item.hasEdits) {
            Box(
                modifier = Modifier
                    .padding(2.dp)
                    .clip(RoundedCornerShape(3.dp))
                    .background(Color.Black.copy(alpha = 0.78f))
                    .align(Alignment.BottomEnd)
                    .padding(horizontal = 3.dp, vertical = 1.dp)
            ) {
                Text(
                    text = "±",
                    color = AccentNeutral,
                    fontSize = 8.sp,
                    fontWeight = FontWeight.Bold,
                    fontFamily = FontFamily.Monospace
                )
            }
        }
    }
}

/**
 * Loads a downsampled bitmap for the contact sheet thumbnail.
 * Checks companion proof JPEG first; falls back to embedded preview extraction from DNG.
 * Strictly respects and applies EXIF orientation transforms so thumbnails remain upright.
 */
private fun loadThumbnailBitmap(item: CullingItem): android.graphics.Bitmap? {
    return try {
        val jpegFile = item.companionJpegFile
        var rawBitmap: android.graphics.Bitmap? = null
        var exifOrientation = android.media.ExifInterface.ORIENTATION_NORMAL

        if (jpegFile != null && jpegFile.exists() && jpegFile.length() > 0) {
            rawBitmap = decodeSampledBitmapFromFile(jpegFile, 140, 105)
            exifOrientation = try {
                android.media.ExifInterface(jpegFile.absolutePath)
                    .getAttributeInt(android.media.ExifInterface.TAG_ORIENTATION, android.media.ExifInterface.ORIENTATION_NORMAL)
            } catch (e: Exception) {
                android.util.Log.w("FilmstripBar", "Failed reading JPEG EXIF orientation: ${e.message}")
                android.media.ExifInterface.ORIENTATION_NORMAL
            }
        } else if (item.dngFile.exists()) {
            val previewBytes = extractPreview(item.dngFile.absolutePath)
            if (previewBytes != null && previewBytes.isNotEmpty()) {
                val opts = BitmapFactory.Options().apply { inSampleSize = 8 }
                rawBitmap = BitmapFactory.decodeByteArray(previewBytes, 0, previewBytes.size, opts)
                exifOrientation = try {
                    val stream = java.io.ByteArrayInputStream(previewBytes)
                    android.media.ExifInterface(stream)
                        .getAttributeInt(android.media.ExifInterface.TAG_ORIENTATION, android.media.ExifInterface.ORIENTATION_UNDEFINED)
                } catch (e: Exception) {
                    android.util.Log.w("FilmstripBar", "Failed reading preview EXIF orientation: ${e.message}")
                    android.media.ExifInterface.ORIENTATION_UNDEFINED
                }
                if (exifOrientation == android.media.ExifInterface.ORIENTATION_UNDEFINED ||
                    exifOrientation == android.media.ExifInterface.ORIENTATION_NORMAL) {
                    try {
                        val dngMeta = uniffi.firstproof_core.extractMetadata(item.dngFile.absolutePath)
                        exifOrientation = dngMeta?.orientation?.toInt() ?: android.media.ExifInterface.ORIENTATION_NORMAL
                    } catch (e: Exception) {
                        android.util.Log.w("FilmstripBar", "Failed extracting DNG metadata orientation: ${e.message}")
                        exifOrientation = android.media.ExifInterface.ORIENTATION_NORMAL
                    }
                }
            }
        }

        if (rawBitmap == null) return null

        val rotationDegrees = when (exifOrientation) {
            android.media.ExifInterface.ORIENTATION_ROTATE_90 -> 90
            android.media.ExifInterface.ORIENTATION_ROTATE_180 -> 180
            android.media.ExifInterface.ORIENTATION_ROTATE_270 -> 270
            android.media.ExifInterface.ORIENTATION_TRANSPOSE -> 90
            android.media.ExifInterface.ORIENTATION_TRANSVERSE -> 270
            else -> 0
        }
        val flipH = exifOrientation == android.media.ExifInterface.ORIENTATION_FLIP_HORIZONTAL ||
                    exifOrientation == android.media.ExifInterface.ORIENTATION_TRANSPOSE
        val flipV = exifOrientation == android.media.ExifInterface.ORIENTATION_FLIP_VERTICAL ||
                    exifOrientation == android.media.ExifInterface.ORIENTATION_TRANSVERSE

        if (rotationDegrees != 0 || flipH || flipV) {
            val matrix = android.graphics.Matrix().apply {
                if (flipH) postScale(-1f, 1f)
                if (flipV) postScale(1f, -1f)
                if (rotationDegrees != 0) postRotate(rotationDegrees.toFloat())
            }
            val rotated = android.graphics.Bitmap.createBitmap(
                rawBitmap, 0, 0, rawBitmap.width, rawBitmap.height, matrix, true
            )
            if (rotated !== rawBitmap) {
                rawBitmap.recycle()
            }
            rotated
        } else {
            rawBitmap
        }
    } catch (e: Exception) {
        if (e is kotlinx.coroutines.CancellationException) throw e
        null
    }
}

private fun decodeSampledBitmapFromFile(file: File, reqWidth: Int, reqHeight: Int): android.graphics.Bitmap? {
    val options = BitmapFactory.Options().apply {
        inJustDecodeBounds = true
    }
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
