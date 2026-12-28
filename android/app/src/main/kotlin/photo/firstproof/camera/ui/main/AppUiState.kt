package photo.firstproof.camera.ui.main

import photo.firstproof.camera.core.capture.CameraService
import photo.firstproof.camera.core.capture.DefaultEditSettings
import photo.firstproof.camera.core.culling.CullingItem
import photo.firstproof.camera.core.share.ExportShareOptions
import photo.firstproof.camera.core.storage.ProofStorageService
import uniffi.firstproof_app_core.LibraryFilter
import uniffi.firstproof_app_core.SidebarCounts
import uniffi.firstproof_core.ImageMetadata
import uniffi.firstproof_core.LensCorrectionCoefficientsRecord
import uniffi.firstproof_core.XmpDataRecord
import uniffi.firstproof_engine.CropAspectRatioPreset
import uniffi.firstproof_engine.EditSettings
import uniffi.firstproof_engine.EmulsionArchetype
import uniffi.firstproof_engine.EvHistogramRecord
import uniffi.firstproof_engine.PrintMediaMode
import uniffi.firstproof_engine.RemjetBackingMode

enum class AppMode {
    CAMERA,
    EDIT
}

enum class EditCategory(val label: String) {
    TONE("Tone"),
    CURVE("Curve"),
    COLOR("Color"),
    MEDIA("Media"),
    DETAIL("Detail"),
    OPTICS("Optics"),
    CROP("Crop"),
    META("Meta")
}

enum class FilmstripFilterPreset(val label: String) {
    ALL("All"),
    PICKS("Picks"),
    RATED("Rated"),
    REJECTS("Rejects");

    fun toLibraryFilter(): LibraryFilter = when (this) {
        ALL -> LibraryFilter(
            minRating = 0,
            exactRating = null,
            cameraFilter = null,
            statusFilter = null,
            rawOnly = false,
            searchQuery = "",
            hideDerivatives = true
        )
        PICKS -> LibraryFilter(
            minRating = 0,
            exactRating = null,
            cameraFilter = null,
            statusFilter = "pick",
            rawOnly = false,
            searchQuery = "",
            hideDerivatives = true
        )
        RATED -> LibraryFilter(
            minRating = 1,
            exactRating = null,
            cameraFilter = null,
            statusFilter = null,
            rawOnly = false,
            searchQuery = "",
            hideDerivatives = true
        )
        REJECTS -> LibraryFilter(
            minRating = 0,
            exactRating = null,
            cameraFilter = null,
            statusFilter = "reject",
            rawOnly = false,
            searchQuery = "",
            hideDerivatives = true
        )
    }
}

enum class ProControlTab {
    EV,
    SHUTTER,
    ISO,
    FOCUS,
    WB
}

data class CameraPresetState(
    val emulsionArchetype: EmulsionArchetype = EmulsionArchetype.NONE,
    val remjetBacking: RemjetBackingMode = RemjetBackingMode.INTACT,
    val printMedia: PrintMediaMode = PrintMediaMode.NONE,
    val distortionCorrectionEnabled: Boolean = false,
    val chromaticAberrationEnabled: Boolean = true,
    val vignettingCorrectionEnabled: Boolean = false
) {
    val lensCorrectionEnabled: Boolean get() = distortionCorrectionEnabled

    fun toCaptureEdits(): EditSettings {
        val base = DefaultEditSettings.create(
            emulsionArchetype = emulsionArchetype,
            printMedia = printMedia
        )
        return base.copy(
            `remjetBacking` = remjetBacking,
            `lensCorrectionEnabled` = distortionCorrectionEnabled,
            `tcaCorrectionEnabled` = chromaticAberrationEnabled,
            `vignettingCorrectionEnabled` = vignettingCorrectionEnabled,
            `rotation` = 0,
            `flipHorizontal` = false,
            `flipVertical` = false
        )
    }
}

data class AppUiState(
    val appMode: AppMode = AppMode.CAMERA,
    val editCategory: EditCategory = EditCategory.TONE,
    val activeProTab: ProControlTab = ProControlTab.EV,
    val cameraPresets: CameraPresetState = CameraPresetState(),
    val activeEdits: EditSettings = DefaultEditSettings.create(),
    val darkroomAsShotTemperature: Float = 5500.0f,
    val darkroomAsShotTint: Float = 0.0f,
    val isComputingAutoTone: Boolean = false,
    val isComputingAutoWb: Boolean = false,
    val captureFormat: ProofStorageService.CaptureFormat = ProofStorageService.CaptureFormat.RAW_AND_PROOF_JPEG,
    val cameraState: CameraService.CameraUiState = CameraService.CameraUiState(),
    val lastCapture: ProofStorageService.SaveResult? = null,
    val cullingItems: List<CullingItem> = emptyList(),
    val selectedCullingItem: CullingItem? = null,
    val loadedEditsStem: String? = null,
    val activeMetadata: XmpDataRecord? = null,
    val activeExif: ImageMetadata? = null,
    val activeLensCoefficients: LensCorrectionCoefficientsRecord? = null,
    val activeExifRotation: Int = 0,
    val activeExifFlipH: Boolean = false,
    val activeExifFlipV: Boolean = false,
    val thumbnailVersions: Map<String, Long> = emptyMap(),
    val statusMessage: String? = null,
    val isFilmDrawerOpen: Boolean = false,
    val isPrintDrawerOpen: Boolean = false,
    val isFocusPeakingEnabled: Boolean = false,
    val isLoupeZoomActive: Boolean = false,
    val isZoneSystemExpanded: Boolean = true,
    val isQuickSettingsOpen: Boolean = false,
    val isExportSheetOpen: Boolean = false,
    val exportOptions: ExportShareOptions = ExportShareOptions(),
    val exportErrorMessage: String? = null,
    val isSharingProof: Boolean = false,
    val histogramRecord: EvHistogramRecord? = null,
    val isHistogramExpanded: Boolean = true,
    val isClippingOverlayActive: Boolean = false,
    val cropAspectPreset: CropAspectRatioPreset = CropAspectRatioPreset.ORIGINAL,
    val activeImageWidth: Int = 0,
    val activeImageHeight: Int = 0,
    val canUndo: Boolean = false,
    val canRedo: Boolean = false,
    val undoTitle: String? = null,
    val redoTitle: String? = null,
    val libraryFilter: FilmstripFilterPreset = FilmstripFilterPreset.ALL,
    val sidebarCounts: SidebarCounts = SidebarCounts(
        total = 0u,
        rawCount = 0u,
        picks = 0u,
        rejects = 0u,
        rating1To5 = listOf(0u, 0u, 0u, 0u, 0u),
        cameras = emptyList()
    ),
    val visibleCullingItems: List<CullingItem> = emptyList()
) {
    val activeEmulsion: EmulsionArchetype get() = activeEdits.emulsionArchetype
    val remjetBacking: RemjetBackingMode get() = activeEdits.remjetBacking
    val activePrintMedia: PrintMediaMode get() = activeEdits.printMedia
    val pushPullEv: Float get() = activeEdits.emulsionExposure
    val isCropModeActive: Boolean get() = editCategory == EditCategory.CROP
}
