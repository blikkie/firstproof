package photo.firstproof.camera.ui.edit

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.detectTransformGestures
import androidx.compose.foundation.gestures.waitForUpOrCancellation
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.compose.LocalLifecycleOwner
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.withContext
import photo.firstproof.camera.core.culling.CullingItem
import photo.firstproof.camera.core.darkroom.AgxDarkroomSurfaceView
import photo.firstproof.camera.ui.common.AccentAmber
import photo.firstproof.camera.ui.common.PickGreen
import photo.firstproof.camera.ui.common.RejectRed
import photo.firstproof.camera.ui.common.TextSecondary
import uniffi.firstproof_core.clearActiveHistogramRawBuffer
import uniffi.firstproof_core.decodeRawPreviewBinned
import uniffi.firstproof_core.extractPreview
import uniffi.firstproof_core.RawPreviewRecord
import uniffi.firstproof_engine.EditSettings
import java.io.File

/**
 * 60 FPS OpenGL ES 3.0 darkroom preview canvas evaluating First Proof's canonical
 * WGSL pipeline directly on the mobile GPU in real time.
 *
 * Parallel implementation of macOS Swift MetalCanvasView (MTKView) and Web Darkroom WebGLRenderer,
 * providing sub-millisecond exposure, contrast, tone recovery, emulsion archetypes, and AgX
 * filmic tone mapping feedback as sliders are scrubbed.
 */
@Composable
fun DarkroomCanvas(
    item: CullingItem?,
    activeEdits: EditSettings,
    isClippingOverlayActive: Boolean = false,
    onNavigateNext: () -> Unit,
    onNavigatePrevious: () -> Unit,
    onQuickPick: () -> Unit,
    onQuickReject: () -> Unit,
    onRawPreviewLoaded: (stem: String, record: RawPreviewRecord?) -> Unit = { _, _ -> },
    modifier: Modifier = Modifier
) {
    val haptic = LocalHapticFeedback.current
    val lifecycleOwner = LocalLifecycleOwner.current

    var scale by remember { mutableFloatStateOf(1.0f) }
    var panOffset by remember { mutableStateOf(Offset.Zero) }
    var surfaceView by remember { mutableStateOf<AgxDarkroomSurfaceView?>(null) }
    var currentRecord by remember { mutableStateOf<RawPreviewRecord?>(null) }
    var currentBitmap by remember { mutableStateOf<Bitmap?>(null) }
    var isTextureLoaded by remember { mutableStateOf(false) }
    var isPeekingOriginal by remember { mutableStateOf(false) }

    // Ensure Original Peek and Rust histogram RAW buffer never leak across composition disposal
    DisposableEffect(Unit) {
        onDispose {
            surfaceView?.setShowOriginal(false)
            clearActiveHistogramRawBuffer()
        }
    }

    // Bind SurfaceView pause/resume directly to the Android lifecycle
    DisposableEffect(lifecycleOwner, surfaceView) {
        val observer = LifecycleEventObserver { _, event ->
            when (event) {
                Lifecycle.Event.ON_RESUME -> surfaceView?.onResume()
                Lifecycle.Event.ON_PAUSE -> surfaceView?.onPause()
                else -> {}
            }
        }
        lifecycleOwner.lifecycle.addObserver(observer)
        onDispose {
            lifecycleOwner.lifecycle.removeObserver(observer)
        }
    }

    // Reset zoom, original peek, and stream 10–15ms 2x2 binned Linear Rec.2020 RAW texture whenever active capture changes
    LaunchedEffect(item?.stem) {
        scale = 1.0f
        panOffset = Offset.Zero
        isTextureLoaded = false
        isPeekingOriginal = false
        currentRecord = null
        currentBitmap = null
        surfaceView?.setShowOriginal(false)
        surfaceView?.clearTexture()
        surfaceView?.updateTransform(1.0f, 0f, 0f)
        onRawPreviewLoaded(item?.stem ?: "", null)

        if (item != null) {
            withContext(Dispatchers.IO) {
                // Primary path: 10–15ms binned Linear Rec.2020 RGBA16F RAW preview
                if (item.dngFile.exists()) {
                    val rawRecord = decodeRawPreviewBinned(item.dngFile.absolutePath)
                    if (rawRecord != null) {
                        withContext(Dispatchers.Main) {
                            currentRecord = rawRecord
                            currentBitmap = null
                            surfaceView?.loadRawPreview(rawRecord)
                            surfaceView?.updateEdits(activeEdits)
                            surfaceView?.setShowOriginal(isPeekingOriginal)
                            surfaceView?.setClippingOverlayActive(isClippingOverlayActive)
                            isTextureLoaded = true
                            onRawPreviewLoaded(item.stem, rawRecord)
                        }
                        return@withContext
                    }
                }

                // Fallback for non-RAW images or if RAW decode fails
                clearActiveHistogramRawBuffer()
                val bmp = loadCanvasBitmap(item)
                withContext(Dispatchers.Main) {
                    currentBitmap = bmp
                    currentRecord = null
                    if (bmp != null) {
                        surfaceView?.loadBitmap(bmp)
                        surfaceView?.updateEdits(activeEdits)
                        surfaceView?.setShowOriginal(isPeekingOriginal)
                        surfaceView?.setClippingOverlayActive(isClippingOverlayActive)
                        isTextureLoaded = true
                    }
                }
            }
        } else {
            withContext(Dispatchers.IO) {
                clearActiveHistogramRawBuffer()
            }
            currentRecord = null
            currentBitmap = null
            surfaceView?.clearTexture()
        }
    }

    val context = LocalContext.current

    // Ensure texture and edits are synced when surfaceView becomes available
    LaunchedEffect(surfaceView, currentRecord, currentBitmap) {
        val sv = surfaceView
        val rec = currentRecord
        val bmp = currentBitmap
        if (sv != null) {
            if (rec != null) {
                sv.loadRawPreview(rec)
                sv.updateEdits(activeEdits)
                sv.setShowOriginal(isPeekingOriginal)
                sv.setClippingOverlayActive(isClippingOverlayActive)
                sv.updateTransform(scale, panOffset.x, panOffset.y)
                isTextureLoaded = true
            } else if (bmp != null) {
                sv.loadBitmap(bmp)
                sv.updateEdits(activeEdits)
                sv.setShowOriginal(isPeekingOriginal)
                sv.setClippingOverlayActive(isClippingOverlayActive)
                sv.updateTransform(scale, panOffset.x, panOffset.y)
                isTextureLoaded = true
            }
        }
    }

    // Real-time GPU uniform updates on any slider or emulsion archetype change
    LaunchedEffect(activeEdits, isTextureLoaded) {
        if (isTextureLoaded) {
            surfaceView?.updateEdits(activeEdits)
        }
    }

    // Update GPU geometry transform on pinch/zoom/pan
    LaunchedEffect(scale, panOffset) {
        surfaceView?.updateTransform(scale, panOffset.x, panOffset.y)
    }

    // Sync press-and-hold Original Peek state with GPU renderer
    LaunchedEffect(isPeekingOriginal, isTextureLoaded) {
        if (isTextureLoaded) {
            surfaceView?.setShowOriginal(isPeekingOriginal)
        }
    }

    // Sync highlight/shadow clipping zebra overlay with GPU renderer
    LaunchedEffect(isClippingOverlayActive, isTextureLoaded) {
        if (isTextureLoaded) {
            surfaceView?.setClippingOverlayActive(isClippingOverlayActive)
        }
    }

    Box(
        modifier = modifier
            .fillMaxSize()
            .background(Color.Black),
        contentAlignment = Alignment.Center
    ) {
        if (item == null) {
            Text(
                text = "NO CAPTURE LOADED",
                color = TextSecondary,
                fontSize = 13.sp,
                fontWeight = FontWeight.Bold,
                fontFamily = FontFamily.Monospace
            )
        } else {
            // Interactive gesture + GL canvas layer (sibling behind overlay badges & ORIG pill)
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .pointerInput(item.stem, isTextureLoaded) {
                        if (!isTextureLoaded) return@pointerInput
                        // Stationary long-press-and-hold Original Peek (>=250ms); aborts on pinch, pan/swipe, or early lift
                        awaitEachGesture {
                            val down = awaitFirstDown(requireUnconsumed = true)
                            val aborted = withTimeoutOrNull(250L) {
                                while (true) {
                                    val event = awaitPointerEvent(PointerEventPass.Main)
                                    val pressedCount = event.changes.count { it.pressed }
                                    if (pressedCount != 1) {
                                        return@withTimeoutOrNull true
                                    }
                                    val moveDist = (event.changes.first().position - down.position).getDistance()
                                    if (moveDist > viewConfiguration.touchSlop) {
                                        return@withTimeoutOrNull true
                                    }
                                }
                                @Suppress("UNREACHABLE_CODE")
                                false
                            } ?: false

                            if (!aborted) {
                                haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                                isPeekingOriginal = true
                                try {
                                    do {
                                        val event = awaitPointerEvent(PointerEventPass.Main)
                                        event.changes.forEach { it.consume() }
                                    } while (event.changes.any { it.pressed })
                                } finally {
                                    isPeekingOriginal = false
                                }
                            } else {
                                while (currentEvent.changes.any { it.pressed }) {
                                    awaitPointerEvent(PointerEventPass.Main)
                                }
                            }
                        }
                    }
                    .pointerInput(item.stem) {
                        detectTransformGestures { _, pan, zoom, _ ->
                            val newScale = (scale * zoom).coerceIn(1.0f, 6.0f)
                            scale = newScale
                            if (newScale > 1.0f) {
                                panOffset = Offset(
                                    x = panOffset.x + pan.x,
                                    y = panOffset.y + pan.y
                                )
                            } else {
                                panOffset = Offset.Zero
                            }
                            surfaceView?.updateTransform(scale, panOffset.x, panOffset.y)
                        }
                    }
                    .pointerInput(item.stem) {
                        detectTapGestures(
                            onDoubleTap = { tapOffset ->
                                haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                                if (scale > 1.2f) {
                                    scale = 1.0f
                                    panOffset = Offset.Zero
                                } else {
                                    scale = 2.5f
                                    // Center zoom on double-tap coordinate relative to center
                                    panOffset = Offset(
                                        x = (size.width / 2f - tapOffset.x) * 1.5f,
                                        y = (size.height / 2f - tapOffset.y) * 1.5f
                                    )
                                }
                                surfaceView?.updateTransform(scale, panOffset.x, panOffset.y)
                            }
                        )
                    }
                    .pointerInput(item.stem) {
                        // Swipe triage detector active when at 1.0x nominal scale
                        var totalDragX = 0f
                        var totalDragY = 0f
                        detectDragGestures(
                            onDragStart = {
                                totalDragX = 0f
                                totalDragY = 0f
                            },
                            onDrag = { change, dragAmount ->
                                if (scale <= 1.05f) {
                                    change.consume()
                                    totalDragX += dragAmount.x
                                    totalDragY += dragAmount.y
                                }
                            },
                            onDragEnd = {
                                if (scale <= 1.05f) {
                                    val threshold = 90f
                                    if (kotlin.math.abs(totalDragX) > kotlin.math.abs(totalDragY)) {
                                        if (totalDragX < -threshold) {
                                            haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                                            onNavigateNext()
                                        } else if (totalDragX > threshold) {
                                            haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                                            onNavigatePrevious()
                                        }
                                    } else {
                                        if (totalDragY < -threshold) {
                                            haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                                            onQuickPick()
                                        } else if (totalDragY > threshold) {
                                            haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                                            onQuickReject()
                                        }
                                    }
                                }
                            }
                        )
                    },
                contentAlignment = Alignment.Center
            ) {
                // Real-time 60 FPS OpenGL ES 3.0 Canvas
                AndroidView(
                    factory = { ctx ->
                        AgxDarkroomSurfaceView(ctx).also { view ->
                            surfaceView = view
                            currentRecord?.let { rec -> view.loadRawPreview(rec) }
                                ?: currentBitmap?.let { bmp -> view.loadBitmap(bmp) }
                            view.updateEdits(activeEdits)
                            view.setClippingOverlayActive(isClippingOverlayActive)
                            view.updateTransform(scale, panOffset.x, panOffset.y)
                        }
                    },
                    update = { view ->
                        surfaceView = view
                        if (isTextureLoaded) {
                            view.updateEdits(activeEdits)
                            view.setShowOriginal(isPeekingOriginal)
                            view.setClippingOverlayActive(isClippingOverlayActive)
                        }
                        view.updateTransform(scale, panOffset.x, panOffset.y)
                    },
                    modifier = Modifier.fillMaxSize()
                )

                // Loading state banner while first texture decodes
                if (!isTextureLoaded) {
                    Column(horizontalAlignment = Alignment.CenterHorizontally) {
                        Text(
                            text = item.displayName,
                            color = Color.White,
                            fontSize = 13.sp,
                            fontWeight = FontWeight.Bold,
                            fontFamily = FontFamily.Monospace
                        )
                        Text(
                            text = "LOADING OPTICAL PREVIEW...",
                            color = AccentAmber,
                            fontSize = 11.sp,
                            fontFamily = FontFamily.Monospace,
                            modifier = Modifier.padding(top = 4.dp)
                        )
                    }
                }
            }
        }

        // Loupe Zoom Indicator Badge
        AnimatedVisibility(
            visible = scale > 1.2f,
            enter = fadeIn(),
            exit = fadeOut(),
            modifier = Modifier
                .align(Alignment.TopStart)
                .padding(12.dp)
        ) {
            Box(
                modifier = Modifier
                    .clip(RoundedCornerShape(4.dp))
                    .background(Color.Black.copy(alpha = 0.75f))
                    .padding(horizontal = 8.dp, vertical = 4.dp)
            ) {
                Text(
                    text = "100% LOUPE",
                    color = AccentAmber,
                    fontSize = 11.sp,
                    fontWeight = FontWeight.Bold,
                    fontFamily = FontFamily.Monospace
                )
            }
        }

        // Before / After Original Peek Badge (Top Center)
        AnimatedVisibility(
            visible = isPeekingOriginal && item != null && isTextureLoaded,
            enter = fadeIn(),
            exit = fadeOut(),
            modifier = Modifier
                .align(Alignment.TopCenter)
                .padding(12.dp)
        ) {
            Box(
                modifier = Modifier
                    .clip(RoundedCornerShape(4.dp))
                    .background(Color.Black.copy(alpha = 0.75f))
                    .padding(horizontal = 8.dp, vertical = 4.dp)
            ) {
                Text(
                    text = "ORIGINAL",
                    color = AccentAmber,
                    fontSize = 11.sp,
                    fontWeight = FontWeight.Bold,
                    fontFamily = FontFamily.Monospace
                )
            }
        }

        // Clipping Zebra Overlay Indicator Badge (Bottom Start)
        AnimatedVisibility(
            visible = isClippingOverlayActive && !isPeekingOriginal && item != null && isTextureLoaded,
            enter = fadeIn(),
            exit = fadeOut(),
            modifier = Modifier
                .align(Alignment.BottomStart)
                .padding(12.dp)
        ) {
            Box(
                modifier = Modifier
                    .clip(RoundedCornerShape(4.dp))
                    .background(Color.Black.copy(alpha = 0.75f))
                    .border(1.dp, AccentAmber, RoundedCornerShape(4.dp))
                    .padding(horizontal = 8.dp, vertical = 4.dp)
            ) {
                Text(
                    text = "ZEBRA",
                    color = AccentAmber,
                    fontSize = 10.sp,
                    fontWeight = FontWeight.Bold,
                    fontFamily = FontFamily.Monospace
                )
            }
        }

        // Instant Press-and-Hold Original Peek Pill (Bottom Right)
        if (item != null && isTextureLoaded) {
            Box(
                modifier = Modifier
                    .align(Alignment.BottomEnd)
                    .padding(12.dp)
                    .clip(RoundedCornerShape(6.dp))
                    .background(Color.Black.copy(alpha = 0.72f))
                    .border(
                        width = 1.dp,
                        color = if (isPeekingOriginal) AccentAmber else Color(0xFF444444),
                        shape = RoundedCornerShape(6.dp)
                    )
                    .pointerInput(item.stem) {
                        awaitEachGesture {
                            val down = awaitFirstDown()
                            down.consume()
                            haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                            isPeekingOriginal = true
                            try {
                                waitForUpOrCancellation()
                            } finally {
                                isPeekingOriginal = false
                            }
                        }
                    }
                    .padding(horizontal = 10.dp, vertical = 5.dp)
            ) {
                Text(
                    text = "ORIG",
                    color = if (isPeekingOriginal) AccentAmber else TextSecondary,
                    fontSize = 10.sp,
                    fontWeight = FontWeight.Bold,
                    fontFamily = FontFamily.Monospace
                )
            }
        }

        // Triage Status Flash Badge (Top Right)
        if (item != null && (item.isPick || item.isReject)) {
            Box(
                modifier = Modifier
                    .align(Alignment.TopEnd)
                    .padding(12.dp)
                    .clip(RoundedCornerShape(4.dp))
                    .background(if (item.isPick) PickGreen.copy(alpha = 0.85f) else RejectRed.copy(alpha = 0.85f))
                    .padding(horizontal = 8.dp, vertical = 4.dp)
            ) {
                Text(
                    text = if (item.isPick) "PICKED (P)" else "REJECTED (X)",
                    color = Color.Black,
                    fontSize = 10.sp,
                    fontWeight = FontWeight.Bold,
                    fontFamily = FontFamily.Monospace
                )
            }
        }
    }
}

/**
 * Loads a texture bitmap from the companion JPEG or embedded RAW preview.
 * Retries for up to 1.5s if companion JPEG is still being finalized by background export.
 */
private suspend fun loadCanvasBitmap(item: CullingItem): Bitmap? {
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
