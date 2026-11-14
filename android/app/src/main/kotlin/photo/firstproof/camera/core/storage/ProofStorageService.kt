package photo.firstproof.camera.core.storage

import android.content.ContentValues
import android.content.Context
import android.hardware.camera2.CameraCharacteristics
import android.hardware.camera2.CaptureResult
import android.hardware.camera2.DngCreator
import android.location.Location
import android.media.Image
import android.media.MediaScannerConnection
import android.os.Environment
import android.os.PowerManager
import android.provider.MediaStore
import android.util.Log
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.launch
import uniffi.firstproof_core.BatchExportItemRecord
import uniffi.firstproof_core.XmpDataRecord
import uniffi.firstproof_core.computeAutoAdjustments
import uniffi.firstproof_core.exportBatchPhotos
import uniffi.firstproof_core.writeXmp
import uniffi.firstproof_engine.DemosaicQuality
import uniffi.firstproof_engine.EditSettings
import uniffi.firstproof_engine.ExportColorSpace
import uniffi.firstproof_engine.ExportRenderingIntent
import uniffi.firstproof_engine.RenderTier
import java.io.File
import java.io.FileOutputStream
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import java.util.UUID

/**
 * ProofStorageService handles saving archival master DNG files and rendering
 * companion proof JPEGs into standard DCIM/FirstProof/ storage.
 */
class ProofStorageService(
    private val context: Context,
    private val scope: CoroutineScope = CoroutineScope(Dispatchers.Default + SupervisorJob())
) {

    enum class CaptureFormat {
        RAW_AND_PROOF_JPEG,
        RAW_ONLY
    }

    data class SaveResult(
        val stem: String,
        val dngFile: File,
        val companionJpegFile: File?,
        val xmpFile: File
    )

    private val powerManager: PowerManager? by lazy {
        context.getSystemService(Context.POWER_SERVICE) as? PowerManager
    }

    private val wakeLock: PowerManager.WakeLock? by lazy {
        powerManager?.newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "FirstProof:ProofExport")?.apply {
            setReferenceCounted(true)
        }
    }

    private val storageDir: File by lazy {
        val dcim = Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DCIM)
        val cameraDir = File(dcim, "Camera")
        if (!cameraDir.exists()) {
            cameraDir.mkdirs()
        }
        cameraDir
    }

    /**
     * Saves a captured RAW_SENSOR image as a pure archival DNG 1.4 master,
     * serializes a companion XMP sidecar, and asynchronously renders a finished
     * companion proof JPEG baked with the active film emulsion and print media.
     *
     * Invariant: Shutter lag remains strictly zero for subsequent captures.
     */
    fun processCapture(
        rawImage: Image,
        characteristics: CameraCharacteristics,
        captureResult: CaptureResult,
        location: Location?,
        edits: EditSettings,
        format: CaptureFormat = CaptureFormat.RAW_AND_PROOF_JPEG,
        orientation: Int = 0,
        onDngSaved: ((SaveResult) -> Unit)? = null,
        onComplete: ((SaveResult) -> Unit)? = null
    ): SaveResult {
        val now = Date()
        val timestamp = SimpleDateFormat("yyyyMMdd_HHmmss", Locale.US).format(now)
        val exifDateStr = SimpleDateFormat("yyyy:MM:dd HH:mm:ss", Locale.US).format(now)
        val epochMillis = now.time
        val shortId = UUID.randomUUID().toString().take(6)
        val stem = "FP_${timestamp}_$shortId"

        val dngFile = if (format == CaptureFormat.RAW_AND_PROOF_JPEG) {
            File(storageDir, "$stem.RAW-02.ORIGINAL.dng")
        } else {
            File(storageDir, "$stem.dng")
        }
        val jpegFile = if (format == CaptureFormat.RAW_AND_PROOF_JPEG) {
            File(storageDir, "$stem.RAW-01.COVER.jpg")
        } else null
        val xmpFile = File(storageDir, "${dngFile.name}.xmp")

        val exifOrientation = orientation
        val rotationDegrees = photo.firstproof.camera.core.capture.DeviceSensorGeometry.exifOrientationToDegrees(exifOrientation)
        val companionEdits = edits.copy(rotation = (edits.rotation + rotationDegrees) % 360)

        // 1. Synchronously write master DNG from sensor raw buffer
        DngCreator(characteristics, captureResult).use { creator ->
            creator.setOrientation(exifOrientation)
            creator.setDescription("First Proof Pure RAW - Unmanipulated Sensor Data")
            if (location != null) {
                creator.setLocation(location)
            }
            FileOutputStream(dngFile).use { fos ->
                creator.writeImage(fos, rawImage)
                fos.flush()
            }
        }
        rawImage.close()

        val initialResult = SaveResult(
            stem = stem,
            dngFile = dngFile,
            companionJpegFile = jpegFile,
            xmpFile = xmpFile
        )
        onDngSaved?.invoke(initialResult)

        // 2. Scan DNG immediately ONLY if RAW_ONLY.
        // For RAW_AND_PROOF_JPEG, we scan both together once the companion JPEG finishes
        // so Google Photos stacks them as a RAW+JPEG pair with the companion JPEG as hero.
        if (format == CaptureFormat.RAW_ONLY) {
            scanAndTag(arrayOf(dngFile.absolutePath), arrayOf("image/x-adobe-dng"), epochMillis)
        } else {
            try {
                wakeLock?.acquire(15_000L)
            } catch (e: Exception) {
                Log.w("ProofStorageService", "Failed to acquire wake lock: ${e.message}")
            }
        }

        // 3. Asynchronously render companion Proof JPEG & serialize companion XMP sidecar
        scope.launch {
            var mediaScanned = false
            try {
                // Serialize XMP sidecar
                try {
                    val xmpRecord = XmpDataRecord(
                        rating = 0,
                        status = "NONE",
                        title = null,
                        description = "First Proof Archival Master",
                        creator = null,
                        copyright = null,
                        keywords = listOf("FirstProof", edits.emulsionArchetype.name, edits.printMedia.name),
                        latitude = location?.latitude,
                        longitude = location?.longitude,
                        edits = companionEdits,
                        asShotTemperature = edits.temperature,
                        asShotTint = edits.tint
                    )
                    writeXmp(xmpFile.absolutePath, xmpRecord)
                } catch (t: Throwable) {
                    Log.w("ProofStorageService", "writeXmp fallback: ${t.message}")
                    writeXmlSidecarFallback(xmpFile, companionEdits, location)
                }

                // Render Companion Proof JPEG if requested
                if (jpegFile != null) {
                    try {
                        val postRawBoost = captureResult.get(CaptureResult.CONTROL_POST_RAW_SENSITIVITY_BOOST)
                        val boostEv = if (postRawBoost != null && postRawBoost > 100) {
                            (Math.log(postRawBoost.toDouble() / 100.0) / Math.log(2.0)).toFloat()
                        } else 0.0f

                        val autoAdj = try {
                            computeAutoAdjustments(dngFile.absolutePath)
                        } catch (_: Throwable) {
                            null
                        }
                        val autoExposure = autoAdj?.exposure ?: 0.0f
                        val autoShadows = autoAdj?.shadows ?: 0.0f
                        val autoHighlights = autoAdj?.highlights ?: 0.0f
                        val autoContrast = autoAdj?.contrast ?: 0.0f

                        val exposureGain = if (boostEv >= 0.25f) {
                            boostEv
                        } else {
                            (autoExposure + 0.85f).coerceIn(0.5f, 2.0f)
                        }

                        // When temperature is at untouched default (5500K) or non-positive, pass 0.0f to preserve camera native as-shot AWB
                        val companionTemp = if (edits.temperature == 5500.0f || edits.temperature <= 0.0f) 0.0f else edits.temperature
                        val proofEdits = companionEdits.copy(
                            temperature = companionTemp,
                            exposure = edits.exposure + exposureGain,
                            shadows = if (companionEdits.shadows == 0.0f) autoShadows else companionEdits.shadows,
                            highlights = if (companionEdits.highlights == 0.0f) autoHighlights else companionEdits.highlights,
                            contrast = if (companionEdits.contrast == 0.0f) autoContrast else companionEdits.contrast,
                        )

                        val item = BatchExportItemRecord(
                            inputPath = dngFile.absolutePath,
                            outputPath = jpegFile.absolutePath,
                            edits = proofEdits,
                            lensCoeffs = null,
                            quality = 92u,
                            maxDimension = null,
                            colorSpace = ExportColorSpace.SRGB,
                            renderingIntent = ExportRenderingIntent.PERCEPTUAL,
                            ultraHdr = false,
                            demosaicQuality = DemosaicQuality.STANDARD,
                            renderTier = RenderTier.ARCHIVAL_EXPORT
                        )
                        val results = exportBatchPhotos(listOf(item))
                        val success = results.firstOrNull()?.success == true
                        if (success) {
                            try {
                                val dngExif = android.media.ExifInterface(dngFile.absolutePath)
                                val jpegExif = android.media.ExifInterface(jpegFile.absolutePath)
                                val tagsToCopy = listOf(
                                    android.media.ExifInterface.TAG_DATETIME,
                                    android.media.ExifInterface.TAG_DATETIME_ORIGINAL,
                                    android.media.ExifInterface.TAG_DATETIME_DIGITIZED,
                                    android.media.ExifInterface.TAG_MAKE,
                                    android.media.ExifInterface.TAG_MODEL,
                                    android.media.ExifInterface.TAG_FOCAL_LENGTH,
                                    android.media.ExifInterface.TAG_F_NUMBER,
                                    android.media.ExifInterface.TAG_EXPOSURE_TIME,
                                    android.media.ExifInterface.TAG_ISO_SPEED_RATINGS,
                                    android.media.ExifInterface.TAG_WHITE_BALANCE,
                                    android.media.ExifInterface.TAG_GPS_LATITUDE,
                                    android.media.ExifInterface.TAG_GPS_LATITUDE_REF,
                                    android.media.ExifInterface.TAG_GPS_LONGITUDE,
                                    android.media.ExifInterface.TAG_GPS_LONGITUDE_REF,
                                    android.media.ExifInterface.TAG_GPS_ALTITUDE,
                                    android.media.ExifInterface.TAG_GPS_ALTITUDE_REF,
                                    android.media.ExifInterface.TAG_GPS_TIMESTAMP,
                                    android.media.ExifInterface.TAG_GPS_DATESTAMP
                                )
                                for (tag in tagsToCopy) {
                                    val v = dngExif.getAttribute(tag)
                                    if (v != null) {
                                        jpegExif.setAttribute(tag, v)
                                    }
                                }
                                // Ensure matching capture timestamps in companion JPEG
                                jpegExif.setAttribute(android.media.ExifInterface.TAG_DATETIME, exifDateStr)
                                jpegExif.setAttribute(android.media.ExifInterface.TAG_DATETIME_ORIGINAL, exifDateStr)
                                jpegExif.setAttribute(android.media.ExifInterface.TAG_DATETIME_DIGITIZED, exifDateStr)
                                // In the companion JPEG, pixels are already physically rotated to upright orientation
                                jpegExif.setAttribute(
                                    android.media.ExifInterface.TAG_ORIENTATION,
                                    android.media.ExifInterface.ORIENTATION_NORMAL.toString()
                                )
                                jpegExif.setAttribute(android.media.ExifInterface.TAG_SOFTWARE, "First Proof")
                                jpegExif.saveAttributes()
                            } catch (e: Exception) {
                                Log.w("ProofStorageService", "Failed copying EXIF to JPEG: ${e.message}")
                            }

                            // Scan companion JPEG and master DNG together into MediaStore with identical DATE_TAKEN
                            scanAndTag(
                                arrayOf(jpegFile.absolutePath, dngFile.absolutePath),
                                arrayOf("image/jpeg", "image/x-adobe-dng"),
                                epochMillis
                            )
                            mediaScanned = true
                        } else {
                            val err = results.firstOrNull()?.errorMessage ?: "unknown"
                            Log.w("ProofStorageService", "exportBatchPhotos failed for $stem: $err")
                        }
                    } catch (t: Throwable) {
                        Log.w("ProofStorageService", "export companion JPEG error: ${t.message}", t)
                    }
                }
            } catch (t: Throwable) {
                Log.e("ProofStorageService", "Failed background companion render for $stem", t)
            } finally {
                if (!mediaScanned && format == CaptureFormat.RAW_AND_PROOF_JPEG) {
                    try {
                        scanAndTag(
                            arrayOf(dngFile.absolutePath),
                            arrayOf("image/x-adobe-dng"),
                            epochMillis
                        )
                    } catch (e: Exception) {
                        Log.w("ProofStorageService", "Fallback DNG scan error: ${e.message}")
                    }
                }
                if (format == CaptureFormat.RAW_AND_PROOF_JPEG) {
                    try {
                        if (wakeLock?.isHeld == true) {
                            wakeLock?.release()
                        }
                    } catch (e: RuntimeException) {
                        Log.w("ProofStorageService", "Wake lock release error: ${e.message}")
                    }
                }
                onComplete?.invoke(initialResult)
            }
        }

        return initialResult
    }

    private fun writeXmlSidecarFallback(file: File, edits: EditSettings, location: Location?) {
        try {
            val xml = """<?xml version="1.0" encoding="UTF-8"?>
<x:xmpmeta xmlns:x="adobe:ns:meta/" x:xmptk="FirstProof Pure RAW">
 <rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
  <rdf:Description rdf:about=""
    xmlns:fp="http://firstproof.photo/schema/1.0/"
    xmlns:crs="http://ns.adobe.com/camera-raw-settings/1.0/"
    fp:emulsion="${edits.emulsionArchetype.name}"
    fp:remjetBacking="${edits.remjetBacking.name}"
    fp:printMedia="${edits.printMedia.name}"
    crs:Temperature="${edits.temperature}"
    crs:Tint="${edits.tint}"
    crs:Exposure2012="${edits.exposure}">
  </rdf:Description>
 </rdf:RDF>
</x:xmpmeta>"""
            file.writeText(xml)
        } catch (_: Exception) {}
    }

    private fun scanAndTag(paths: Array<String>, mimeTypes: Array<String>, dateTakenMillis: Long) {
        MediaScannerConnection.scanFile(context, paths, mimeTypes) { path, uri ->
            if (uri != null) {
                try {
                    val values = ContentValues().apply {
                        put(MediaStore.Images.Media.DATE_TAKEN, dateTakenMillis)
                    }
                    context.contentResolver.update(uri, values, null, null)
                } catch (e: Exception) {
                    Log.w("ProofStorageService", "Failed setting DATE_TAKEN for $path: ${e.message}")
                }
            }
        }
    }
}
