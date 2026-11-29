package photo.firstproof.camera.core.culling

import java.io.File

/**
 * Represents an individual photographic capture item for contact sheet review,
 * star rating triage, and non-destructive XMP metadata synchronization.
 */
data class CullingItem(
    val stem: String,
    val dngFile: File,
    val companionJpegFile: File?,
    val xmpFile: File,
    val rating: Int = 0,
    val status: String = "NONE",
    val timestamp: Long = 0L,
    val hasEdits: Boolean = false,
    val editsSignature: String? = null
) {
    val isPick: Boolean get() = status.equals("PICK", ignoreCase = true)
    val isReject: Boolean get() = status.equals("REJECT", ignoreCase = true)
    val hasRating: Boolean get() = rating in 1..5
    val displayName: String get() = dngFile.name

    /**
     * Resolves the primary visual preview file for UI rendering:
     * Prefers the high-speed companion proof JPEG if available and valid;
     * falls back to the master DNG file for embedded preview extraction.
     */
    val previewFile: File
        get() = if (companionJpegFile != null && companionJpegFile.exists() && companionJpegFile.length() > 0) {
            companionJpegFile
        } else {
            dngFile
        }
}
