package photo.firstproof.camera.core.darkroom

import android.content.Context
import android.util.Log
import uniffi.firstproof_core.FirstProofLensfun
import uniffi.firstproof_core.ImageMetadata
import uniffi.firstproof_core.LensCorrectionCoefficientsRecord
import java.io.File
import java.io.IOException

/**
 * Lazy, thread-safe resolver for Lensfun optical distortion, lateral chromatic aberration (TCA),
 * and vignetting calibration coefficients backed by the bundled `lensfun.json` asset.
 */
class LensfunCalibrationService(private val context: Context) {

    private val lock = Any()

    @Volatile
    private var cachedDb: FirstProofLensfun? = null

    fun resolveCoefficients(exif: ImageMetadata?): LensCorrectionCoefficientsRecord? {
        if (exif == null) return null
        val db = getOrLoadDatabase() ?: return null
        return resolveFromDatabase(db, exif)
    }

    private fun getOrLoadDatabase(): FirstProofLensfun? {
        cachedDb?.let { return it }
        synchronized(lock) {
            cachedDb?.let { return it }
            val jsonFile = ensureBundledJsonFile() ?: return null
            val instance = try {
                FirstProofLensfun()
            } catch (e: Exception) {
                Log.w(TAG, "Failed constructing FirstProofLensfun: ${e.message}")
                return null
            }
            val loaded = try {
                instance.loadJsonFile(jsonFile.absolutePath)
            } catch (e: Exception) {
                Log.w(TAG, "Failed loading Lensfun JSON database: ${e.message}")
                false
            }
            if (!loaded) {
                Log.w(TAG, "Lensfun JSON database failed to parse at ${jsonFile.absolutePath}")
                return null
            }
            cachedDb = instance
            return instance
        }
    }

    private fun ensureBundledJsonFile(): File? {
        val baseDir = context.noBackupFilesDir ?: context.cacheDir
        val targetFile = File(baseDir, LENSFUN_ASSET_NAME)
        if (targetFile.exists() && targetFile.length() > 0L) {
            return targetFile
        }
        val tmpFile = File(baseDir, "$LENSFUN_ASSET_NAME.tmp")
        return try {
            context.assets.open(LENSFUN_ASSET_NAME).use { input ->
                tmpFile.outputStream().use { output ->
                    input.copyTo(output)
                }
            }
            if (targetFile.exists()) {
                targetFile.delete()
            }
            if (!tmpFile.renameTo(targetFile)) {
                tmpFile.copyTo(targetFile, overwrite = true)
                tmpFile.delete()
            }
            targetFile
        } catch (e: IOException) {
            Log.w(TAG, "Failed extracting bundled $LENSFUN_ASSET_NAME: ${e.message}")
            if (tmpFile.exists()) tmpFile.delete()
            null
        }
    }

    companion object {
        private const val TAG = "LensfunCalibration"
        private const val LENSFUN_ASSET_NAME = "lensfun.json"

        internal fun resolveFromDatabase(
            db: FirstProofLensfun,
            exif: ImageMetadata?
        ): LensCorrectionCoefficientsRecord? {
            if (exif == null) return null
            val make = exif.cameraMake?.trim().orEmpty()
            val model = exif.cameraModel?.trim().orEmpty()
            val lens = exif.lensModel?.trim().orEmpty()
            if (make.isEmpty() && model.isEmpty() && lens.isEmpty()) {
                return null
            }
            val focalLength = exif.focalLength ?: 0.0f
            return try {
                db.resolveCoefficients(
                    cameraMake = make,
                    cameraModel = model,
                    lensModel = lens,
                    focalLength = focalLength,
                    aperture = exif.aperture
                )
            } catch (e: Exception) {
                Log.w(TAG, "Lensfun lookup failed for '$make $model / $lens': ${e.message}")
                null
            }
        }
    }
}
