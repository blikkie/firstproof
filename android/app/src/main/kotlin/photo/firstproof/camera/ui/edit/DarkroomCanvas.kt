package photo.firstproof.camera.ui.edit

import android.graphics.Bitmap
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.compose.LocalLifecycleOwner
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.withContext
import photo.firstproof.camera.core.capture.DefaultEditSettings
import photo.firstproof.camera.core.culling.CullingItem
import photo.firstproof.camera.core.darkroom.AgxDarkroomSurfaceView
import photo.firstproof.camera.core.darkroom.DarkroomGeometry
import photo.firstproof.camera.core.darkroom.DarkroomViewportZoom
import photo.firstproof.camera.core.darkroom.NormalizedCropRect
import photo.firstproof.camera.ui.common.AccentNeutral
import photo.firstproof.camera.ui.common.TextSecondary
import uniffi.firstproof_core.LensCorrectionCoefficientsRecord
import uniffi.firstproof_core.clearActiveHistogramRawBuffer
import uniffi.firstproof_core.decodeRawPreview
import uniffi.firstproof_core.decodeRawPreviewBinned
import uniffi.firstproof_core.RawPreviewRecord
import uniffi.firstproof_engine.CropAspectRatioPreset
import uniffi.firstproof_engine.EditSettings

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
    loadedEditsStem: String? = null,
    lensCoefficients: LensCorrectionCoefficientsRecord? = null,
    isClippingOverlayActive: Boolean = false,
    isCropModeActive: Boolean = false,
    cropAspectPreset: CropAspectRatioPreset = CropAspectRatioPreset.ORIGINAL,
    onCropChange: (NormalizedCropRect) -> Unit = {},
    onStraightenChange: (Float) -> Unit = {},
    onCropGestureEnd: () -> Unit = {},
    onNavigateNext: () -> Unit,
    onNavigatePrevious: () -> Unit,
    onRawPreviewLoaded: (stem: String, record: RawPreviewRecord?) -> Unit = { _, _ -> },
    onImageDimensionsLoaded: (stem: String, width: Int, height: Int) -> Unit = { _, _, _ -> },
    onThumbnailCaptured: (stem: String, bitmap: Bitmap) -> Unit = { _, _ -> },
    modifier: Modifier = Modifier
) {
    val haptic = LocalHapticFeedback.current
    val lifecycleOwner = LocalLifecycleOwner.current

    var scale by remember { mutableFloatStateOf(1.0f) }
    var panOffset by remember { mutableStateOf(Offset.Zero) }
    var surfaceView by remember { mutableStateOf<AgxDarkroomSurfaceView?>(null) }
    var currentRecord by remember { mutableStateOf<RawPreviewRecord?>(null) }
    var currentBitmap by remember { mutableStateOf<Bitmap?>(null) }
    var isBinnedRaw by remember { mutableStateOf(false) }
    var fullResLoadedStem by remember { mutableStateOf<String?>(null) }
    var canvasSize by remember { mutableStateOf(IntSize.Zero) }
    var isTextureLoaded by remember { mutableStateOf(false) }
    var isPeekingOriginal by remember { mutableStateOf(false) }

    val isEditsSynced = item != null && loadedEditsStem == item.stem
    val latestEdits by rememberUpdatedState(
        if (isEditsSynced) activeEdits else DefaultEditSettings.create()
    )
    val latestLensCoefficients by rememberUpdatedState(
        if (isEditsSynced) lensCoefficients else null
    )
    val texW = currentRecord?.width?.toInt() ?: currentBitmap?.width ?: 0
    val texH = currentRecord?.height?.toInt() ?: currentBitmap?.height ?: 0
    val fullImgW = if (isBinnedRaw) texW * 2 else texW
    val fullImgH = if (isBinnedRaw) texH * 2 else texH
    val fitScale = DarkroomGeometry.computeFitScale(
        canvasSize.width, canvasSize.height, texW, texH, latestEdits.rotation,
        latestEdits.cropLeft, latestEdits.cropTop, latestEdits.cropRight, latestEdits.cropBottom, isCropModeActive
    )
    val zoomScale100 = DarkroomViewportZoom.computeZoomScale100(
        canvasSize.width, canvasSize.height, fullImgW, fullImgH, latestEdits.rotation,
        latestEdits.cropLeft, latestEdits.cropTop, latestEdits.cropRight, latestEdits.cropBottom, isCropModeActive
    )
    val latestFitScale by rememberUpdatedState(fitScale)
    val latestZoomScale100 by rememberUpdatedState(zoomScale100)
    val latestMaxZoom by rememberUpdatedState(DarkroomViewportZoom.computeMaxZoomScale(zoomScale100))
    val latestScale by rememberUpdatedState(scale)
    val latestIsTextureLoaded by rememberUpdatedState(isTextureLoaded)
    val latestNavigateNext by rememberUpdatedState(onNavigateNext)
    val latestNavigatePrevious by rememberUpdatedState(onNavigatePrevious)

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
        isBinnedRaw = false
        fullResLoadedStem = null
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
                            isBinnedRaw = true
                            currentBitmap = null
                            surfaceView?.loadRawPreview(rawRecord)
                            surfaceView?.setLensCoefficients(latestLensCoefficients)
                            surfaceView?.updateEdits(latestEdits)
                            surfaceView?.setShowOriginal(isPeekingOriginal)
                            surfaceView?.setClippingOverlayActive(isClippingOverlayActive)
                            surfaceView?.setCropModeActive(isCropModeActive)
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
                        surfaceView?.setLensCoefficients(latestLensCoefficients)
                        surfaceView?.updateEdits(latestEdits)
                        surfaceView?.setShowOriginal(isPeekingOriginal)
                        surfaceView?.setClippingOverlayActive(isClippingOverlayActive)
                        surfaceView?.setCropModeActive(isCropModeActive)
                        isTextureLoaded = true
                        onImageDimensionsLoaded(item.stem, bmp.width, bmp.height)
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

    // Ensure texture and edits are synced when surfaceView becomes available
    LaunchedEffect(surfaceView, currentRecord, currentBitmap) {
        val sv = surfaceView
        val rec = currentRecord
        val bmp = currentBitmap
        if (sv != null) {
            if (rec != null) {
                sv.loadRawPreview(rec)
                sv.setLensCoefficients(latestLensCoefficients)
                sv.updateEdits(latestEdits)
                sv.setShowOriginal(isPeekingOriginal)
                sv.setClippingOverlayActive(isClippingOverlayActive)
                sv.setCropModeActive(isCropModeActive)
                sv.updateTransform(scale, panOffset.x, panOffset.y)
                isTextureLoaded = true
            } else if (bmp != null) {
                sv.loadBitmap(bmp)
                sv.setLensCoefficients(latestLensCoefficients)
                sv.updateEdits(latestEdits)
                sv.setShowOriginal(isPeekingOriginal)
                sv.setClippingOverlayActive(isClippingOverlayActive)
                sv.setCropModeActive(isCropModeActive)
                sv.updateTransform(scale, panOffset.x, panOffset.y)
                isTextureLoaded = true
            }
        }
    }

    // Real-time GPU uniform updates on any slider, Lensfun profile, or emulsion archetype change
    LaunchedEffect(activeEdits, lensCoefficients, loadedEditsStem, isTextureLoaded) {
        if (isTextureLoaded && isEditsSynced) {
            surfaceView?.setLensCoefficients(lensCoefficients)
            surfaceView?.updateEdits(activeEdits)
        }
    }

    // Capture a <1ms GPU FBO snapshot for the filmstrip after edits settle
    LaunchedEffect(
        item?.stem,
        activeEdits,
        lensCoefficients,
        loadedEditsStem,
        isTextureLoaded,
        isPeekingOriginal
    ) {
        val sv = surfaceView ?: return@LaunchedEffect
        val currentItem = item ?: return@LaunchedEffect
        if (!isTextureLoaded || isPeekingOriginal || loadedEditsStem != currentItem.stem) {
            return@LaunchedEffect
        }
        delay(180L)
        sv.requestThumbnailSnapshot(currentItem.stem) { stem, bmp ->
            onThumbnailCaptured(stem, bmp)
        }
    }

    // Update GPU geometry transform on pinch/zoom/pan
    LaunchedEffect(scale, panOffset) {
        surfaceView?.updateTransform(scale, panOffset.x, panOffset.y)
    }

    // Lazy full-resolution RAW upgrade when inspecting >= 2.0x without impacting 10-15ms culling
    val wantsFullRes = isTextureLoaded && !isCropModeActive && scale >= DarkroomViewportZoom.FULL_RES_UPGRADE_THRESHOLD
    LaunchedEffect(item?.stem, wantsFullRes) {
        val currentItem = item ?: return@LaunchedEffect
        val binned = currentRecord ?: return@LaunchedEffect
        if (!wantsFullRes || !isBinnedRaw || fullResLoadedStem == currentItem.stem || !currentItem.dngFile.exists()) {
            return@LaunchedEffect
        }
        delay(150L)
        val full = withContext(Dispatchers.IO) {
            decodeRawPreview(currentItem.dngFile.absolutePath, DarkroomViewportZoom.FULL_RES_MAX_DIMENSION)
        } ?: return@LaunchedEffect
        val upgraded = full.copy(
            asShotTemperature = binned.asShotTemperature,
            asShotTint = binned.asShotTint,
            orientation = binned.orientation
        )
        currentRecord = upgraded
        isBinnedRaw = false
        fullResLoadedStem = currentItem.stem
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

    // Sync Crop mode with GPU renderer and reset zoom/pan to 1.0x uncropped fit
    LaunchedEffect(isCropModeActive, isTextureLoaded) {
        if (isCropModeActive) {
            scale = 1.0f
            panOffset = Offset.Zero
            isPeekingOriginal = false
            surfaceView?.setShowOriginal(false)
            surfaceView?.updateTransform(1.0f, 0f, 0f)
        }
        surfaceView?.setCropModeActive(isCropModeActive)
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
            val navigationGestures = if (isCropModeActive) {
                Modifier
            } else {
                Modifier.darkroomCanvasGestures(
                    itemStem = item.stem,
                    getIsTextureLoaded = { latestIsTextureLoaded },
                    getScale = { latestScale },
                    onTransform = { centroid, pan, zoom, size ->
                        val updated = DarkroomViewportZoom.applyPinchTransform(
                            scale, panOffset.x, panOffset.y, centroid.x, centroid.y, pan.x, pan.y,
                            zoom, size.width, size.height, latestFitScale.first, latestFitScale.second, latestMaxZoom
                        )
                        scale = updated.scale
                        panOffset = Offset(updated.panX, updated.panY)
                        surfaceView?.updateTransform(scale, panOffset.x, panOffset.y)
                    },
                    onDoubleTap = { tapOffset, size ->
                        val updated = DarkroomViewportZoom.applyDoubleTapZoom(
                            scale, tapOffset.x, tapOffset.y, size.width, size.height,
                            latestFitScale.first, latestFitScale.second, latestZoomScale100, latestMaxZoom
                        )
                        scale = updated.scale
                        panOffset = Offset(updated.panX, updated.panY)
                        surfaceView?.updateTransform(scale, panOffset.x, panOffset.y)
                    },
                    onPeekingOriginalChange = { isPeekingOriginal = it },
                    onNavigateNext = { latestNavigateNext() },
                    onNavigatePrevious = { latestNavigatePrevious() },
                    onHaptic = { type -> haptic.performHapticFeedback(type) }
                )
            }

            // Interactive gesture + GL canvas layer
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .onSizeChanged { canvasSize = it }
                    .then(navigationGestures),
                contentAlignment = Alignment.Center
            ) {
                // Real-time 60 FPS OpenGL ES 3.0 Canvas
                AndroidView(
                    factory = { ctx ->
                        AgxDarkroomSurfaceView(ctx).also { view ->
                            surfaceView = view
                            currentRecord?.let { rec -> view.loadRawPreview(rec) }
                                ?: currentBitmap?.let { bmp -> view.loadBitmap(bmp) }
                            view.setLensCoefficients(latestLensCoefficients)
                            view.updateEdits(latestEdits)
                            view.setClippingOverlayActive(isClippingOverlayActive)
                            view.setCropModeActive(isCropModeActive)
                            view.updateTransform(scale, panOffset.x, panOffset.y)
                        }
                    },
                    update = { view ->
                        surfaceView = view
                        if (isTextureLoaded && isEditsSynced) {
                            view.setLensCoefficients(lensCoefficients)
                            view.updateEdits(activeEdits)
                            view.setShowOriginal(isPeekingOriginal)
                            view.setClippingOverlayActive(isClippingOverlayActive)
                            view.setCropModeActive(isCropModeActive)
                        }
                        view.updateTransform(scale, panOffset.x, panOffset.y)
                    },
                    modifier = Modifier.fillMaxSize()
                )

                // Stationary Crop & Straighten Overlay
                if (isCropModeActive && isTextureLoaded) {
                    CropOverlay(
                        itemStem = item.stem,
                        activeEdits = activeEdits,
                        aspectPreset = cropAspectPreset,
                        texWidth = texW,
                        texHeight = texH,
                        onCropChange = onCropChange,
                        onStraightenChange = onStraightenChange,
                        onGestureEnd = onCropGestureEnd,
                        modifier = Modifier.fillMaxSize()
                    )
                }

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
                            color = AccentNeutral,
                            fontSize = 11.sp,
                            fontFamily = FontFamily.Monospace,
                            modifier = Modifier.padding(top = 4.dp)
                        )
                    }
                }
            }
        }

        DarkroomCanvasOverlays(
            item = item,
            isTextureLoaded = isTextureLoaded,
            scale = scale,
            isPeekingOriginal = isPeekingOriginal,
            isClippingOverlayActive = isClippingOverlayActive,
            isCropModeActive = isCropModeActive,
            onPeekingOriginalChange = { isPeekingOriginal = it },
            onResetZoom = {
                scale = 1.0f
                panOffset = Offset.Zero
                surfaceView?.updateTransform(1.0f, 0f, 0f)
            }
        )
    }
}

