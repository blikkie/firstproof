package photo.firstproof.camera.core.storage

import android.content.Context
import android.hardware.camera2.CameraCharacteristics
import android.hardware.camera2.CaptureResult
import android.hardware.camera2.DngCreator
import android.location.Location
import android.media.Image
import android.media.MediaScannerConnection
import android.os.Environment
import android.util.Log
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.launch
import uniffi.firstproof_core.XmpDataRecord
import uniffi.firstproof_core.exportPhoto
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

    private val storageDir: File by lazy {
        val dcim = Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DCIM)
        val firstProofDir = File(dcim, "FirstProof")
        if (!firstProofDir.exists()) {
            firstProofDir.mkdirs()
        }
        firstProofDir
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
        val timestamp = SimpleDateFormat("yyyyMMdd_HHmmss", Locale.US).format(Date())
        val shortId = UUID.randomUUID().toString().take(6)
        val stem = "FP_${timestamp}_$shortId"

        val dngFile = File(storageDir, "$stem.dng")
        val jpegFile = if (format == CaptureFormat.RAW_AND_PROOF_JPEG) {
            File(storageDir, "$stem.jpg")
        } else null
        val xmpFile = File(storageDir, "$stem.dng.xmp")

        // 1. Synchronously write master DNG from sensor raw buffer
        DngCreator(characteristics, captureResult).use { creator ->
            creator.setOrientation(orientation)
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

        // 2. Scan DNG into Android MediaStore immediately
        MediaScannerConnection.scanFile(
            context,
            arrayOf(dngFile.absolutePath),
            arrayOf("image/x-adobe-dng"),
            null
        )

        // 3. Asynchronously render companion Proof JPEG & serialize companion XMP sidecar
        scope.launch {
            try {
                // Serialize XMP sidecar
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
                    edits = edits,
                    asShotTemperature = edits.temperature,
                    asShotTint = edits.tint
                )
                writeXmp(xmpFile.absolutePath, xmpRecord)

                // Render Companion Proof JPEG if requested
                if (jpegFile != null) {
                    val renderSuccess = exportPhoto(
                        inputPath = dngFile.absolutePath,
                        outputPath = jpegFile.absolutePath,
                        edits = edits,
                        lensCoeffs = null,
                        quality = 92u,
                        maxDimension = null,
                        colorSpace = ExportColorSpace.DISPLAY_P3,
                        renderingIntent = ExportRenderingIntent.PERCEPTUAL,
                        ultraHdr = false,
                        demosaicQuality = DemosaicQuality.STANDARD,
                        renderTier = RenderTier.ARCHIVAL_EXPORT
                    )
                    if (renderSuccess) {
                        MediaScannerConnection.scanFile(
                            context,
                            arrayOf(jpegFile.absolutePath),
                            arrayOf("image/jpeg"),
                            null
                        )
                    } else {
                        Log.w("ProofStorageService", "exportPhoto returned false for $stem")
                    }
                }

                onComplete?.invoke(initialResult)
            } catch (e: Exception) {
                Log.e("ProofStorageService", "Failed background companion render for $stem", e)
            }
        }

        return initialResult
    }
}
