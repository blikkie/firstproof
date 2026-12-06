import Foundation
import SwiftUI
import AppKit
import ImageIO
@_exported import FirstProofBridge

extension PhotoRecord {
    public var isRaw: Bool {
        let ext = URL(fileURLWithPath: filePath).pathExtension.lowercased()
        return ["cr2", "cr3", "nef", "arw", "dng", "orf", "rw2", "raf", "pef", "raw"].contains(ext)
    }
    
    public var isProprietaryRaw: Bool {
        let ext = URL(fileURLWithPath: filePath).pathExtension.lowercased()
        return isRaw && ext != "dng"
    }
}

extension ToneCurvesRecord {
    public static var defaultIdentity: ToneCurvesRecord {
        ToneCurvesRecord(
            master: [CurvePointRecord(x: 0.0, y: 0.0), CurvePointRecord(x: 1.0, y: 1.0)],
            red: [CurvePointRecord(x: 0.0, y: 0.0), CurvePointRecord(x: 1.0, y: 1.0)],
            green: [CurvePointRecord(x: 0.0, y: 0.0), CurvePointRecord(x: 1.0, y: 1.0)],
            blue: [CurvePointRecord(x: 0.0, y: 0.0), CurvePointRecord(x: 1.0, y: 1.0)]
        )
    }
}

public enum EditSliderType {
    case exposure
    case contrast
    case highlights
    case shadows
    case whites
    case blacks
    case vibrance
    case saturation
    case deepBlue
    case foliage
    case sharpeningAmount
    case sharpeningRadius
    case sharpeningMasking
    case noiseReduction
    case temperature
    case tint
    case straighten
    case perspectiveVertical
    case perspectiveHorizontal
    case lutIntensity
    case grainScale
    case grainSize
    case grainAmount
    case splitToningShadowHue
    case splitToningShadowSat
    case splitToningHighlightHue
    case splitToningHighlightSat
    case splitToningBalance
    case printPaperGrade
    case printProcessDepth
    case defringeAmount
    case emulsionExposure
    
    public var displayName: String {
        switch self {
        case .exposure: return "Exposure"
        case .contrast: return "Contrast"
        case .highlights: return "Highlights"
        case .shadows: return "Shadows"
        case .whites: return "Whites"
        case .blacks: return "Blacks"
        case .vibrance: return "Vibrance"
        case .saturation: return "Saturation"
        case .deepBlue: return "Deep Blue"
        case .foliage: return "Foliage"
        case .sharpeningAmount: return "Sharpening"
        case .sharpeningRadius: return "Sharpening Radius"
        case .sharpeningMasking: return "Sharpening Masking"
        case .noiseReduction: return "Noise Reduction"
        case .temperature: return "Temperature"
        case .tint: return "Tint"
        case .straighten: return "Straighten"
        case .perspectiveVertical: return "Perspective Vertical"
        case .perspectiveHorizontal: return "Perspective Horizontal"
        case .lutIntensity: return "LUT Strength"
        case .grainScale: return "Grain Scale"
        case .grainSize: return "Grain Size"
        case .grainAmount: return "Grain Amount"
        case .splitToningShadowHue: return "Shadow Hue"
        case .splitToningShadowSat: return "Shadow Saturation"
        case .splitToningHighlightHue: return "Highlight Hue"
        case .splitToningHighlightSat: return "Highlight Saturation"
        case .splitToningBalance: return "Split Toning Balance"
        case .printPaperGrade: return "Paper Grade"
        case .printProcessDepth: return "Process Depth"
        case .defringeAmount: return "Defringe"
        case .emulsionExposure: return "Push / Pull EV"
        }
    }
    
    public var descriptorId: String? {
        switch self {
        case .exposure: return "exposure"
        case .contrast: return "contrast"
        case .highlights: return "highlights"
        case .shadows: return "shadows"
        case .whites: return "whites"
        case .blacks: return "blacks"
        case .temperature: return "temperature"
        case .tint: return "tint"
        case .vibrance: return "vibrance"
        case .saturation: return "saturation"
        case .deepBlue: return "deep_blue"
        case .foliage: return "foliage"
        case .sharpeningAmount: return "sharpen_amount"
        case .sharpeningRadius: return "sharpen_radius"
        case .sharpeningMasking: return "sharpen_masking"
        case .noiseReduction: return "noise_reduction"
        case .printPaperGrade: return "paper_grade"
        case .printProcessDepth: return "process_depth"
        case .defringeAmount: return "defringe_amount"
        case .emulsionExposure: return "emulsion_exposure"
        default: return nil
        }
    }
    
    public var descriptor: AdjustmentDescriptor? {
        guard let id = descriptorId else { return nil }
        return getAdjustmentDescriptor(id: id)
    }
    
    public var defaultRange: ClosedRange<Float> {
        if let desc = descriptor {
            return Float(desc.min)...Float(desc.max)
        }
        switch self {
        case .straighten: return -45.0...45.0
        case .perspectiveVertical, .perspectiveHorizontal: return -100.0...100.0
        case .lutIntensity: return 0.0...100.0
        case .grainScale: return 0.5...2.0
        case .grainSize: return 0.5...2.5
        case .grainAmount: return 0.0...2.0
        case .splitToningShadowHue, .splitToningHighlightHue: return 0.0...360.0
        case .splitToningShadowSat, .splitToningHighlightSat: return 0.0...100.0
        case .splitToningBalance: return -100.0...100.0
        case .emulsionExposure: return -2.0...2.0
        default: return -100.0...100.0
        }
    }
    
    public var formatString: String {
        switch self {
        case .straighten: return "%.1f°"
        case .grainScale: return "%.1fx"
        case .grainSize, .grainAmount: return "%.2fx"
        case .lutIntensity: return "%.0f%%"
        case .splitToningShadowHue, .splitToningHighlightHue: return "%.0f°"
        case .emulsionExposure: return "%+.2f EV"
        default: return "%.0f"
        }
    }
}

extension AdjustmentDescriptor {
    public func formatValue(_ val: Double) -> String {
        switch scaleMode {
        case .mired:
            return String(format: "%.0f K", val)
        case .linear:
            let prefix = (unit == "EV" && val > 0.0) ? "+" : ""
            let unitSuffix = unit.isEmpty ? "" : (unit == "%" ? "%" : " \(unit)")
            if precision == 0 {
                return String(format: "%@%.0f%@", prefix, val, unitSuffix)
            } else {
                return String(format: "%@%.*f%@", prefix, Int(precision), val, unitSuffix)
            }
        }
    }
}

extension CropAspectRatioPreset: @retroactive CaseIterable, @retroactive Identifiable {
    public static var allCases: [CropAspectRatioPreset] {
        [.original, .square, .fourThree, .threeTwo, .sixteenNine, .freeform]
    }
    public var id: String { rawValue }
    public var rawValue: String {
        switch self {
        case .original: return "Original"
        case .square: return "1:1"
        case .fourThree: return "4:3"
        case .threeTwo: return "3:2"
        case .sixteenNine: return "16:9"
        case .freeform: return "Free"
        }
    }
}

extension WhiteBalancePreset: @retroactive CaseIterable, @retroactive Identifiable {
    public static var allCases: [WhiteBalancePreset] {
        [.asShot, .auto, .daylight, .cloudy, .shade, .tungsten, .fluorescent, .sodiumVapor, .flash, .custom]
    }
    public var id: String { displayName }
    public var displayName: String {
        switch self {
        case .asShot: return "As Shot"
        case .auto: return "Auto"
        case .daylight: return "Daylight"
        case .cloudy: return "Cloudy"
        case .shade: return "Shade"
        case .tungsten: return "Tungsten"
        case .fluorescent: return "Fluorescent"
        case .sodiumVapor: return "Sodium Vapor"
        case .flash: return "Flash"
        case .custom: return "Custom"
        }
    }
}

public enum CanvasMode: Hashable {
    case grid
    case detail
}

public enum LibraryScope: Hashable, Equatable {
    case mainLibrary
    case session(folderPath: String)
}

public struct PendingSequenceReset: Equatable {
    public let albumId: Int64
    public let albumName: String
    public let sortOrder: CatalogSortOrder
}

public enum PhotoDragPayload {
    private static let prefix = "firstproof-photos:"

    public static func encode(_ paths: [String]) -> String {
        guard let data = try? JSONEncoder().encode(paths),
              let json = String(data: data, encoding: .utf8) else {
            return ""
        }
        return prefix + json
    }

    public static func decode(_ raw: String) -> [String]? {
        guard raw.hasPrefix(prefix) else { return nil }
        let jsonStr = String(raw.dropFirst(prefix.count))
        guard let data = jsonStr.data(using: .utf8),
              let decoded = try? JSONDecoder().decode([String].self, from: data),
              !decoded.isEmpty else {
            return nil
        }
        return decoded
    }
}

extension CatalogSortOrder {
    public var displayTitle: String {
        switch self {
        case .dateNewest: return "Date Newest"
        case .dateOldest: return "Date Oldest"
        case .fileName: return "File Name"
        case .ratingDescending: return "Rating"
        case .customSequence: return "Custom Sequence"
        }
    }
}

public enum InspectorTab: String, CaseIterable, Identifiable {
    case develop = "Develop"
    case optics = "Optics"
    case emulsion = "Emulsion"
    case detail = "Detail"
    
    public var id: String { rawValue }
    
    public var iconName: String {
        switch self {
        case .develop: return "slider.horizontal.3"
        case .optics: return "crop.rotate"
        case .emulsion: return "film"
        case .detail: return "slider.horizontal.2.square"
        }
    }
}

@MainActor
@Observable
public final class AppViewModel {
    // MARK: - Navigation & Directory State
    public var currentScope: LibraryScope = .mainLibrary
    public var canvasMode: CanvasMode = .grid
    public var currentFolderPath: String? = nil
    public var openedFolders: [String] = []
    public var isExternalVolume: Bool = false
    public var isScanning: Bool = false
    public var scanningStatusMessage: String? = nil
    public var indexingProgressCompleted: Int = 0
    public var indexingProgressTotal: Int = 0
    public var indexingPhase: String = ""
    
    // Main Library Path (~/Pictures/First Proof Library)
    public var mainLibraryPath: String {
        if let custom = UserDefaults.standard.string(forKey: "customMainLibraryPath"), !custom.isEmpty {
            return custom
        }
        let pictures = FileManager.default.urls(for: .picturesDirectory, in: .userDomainMask).first ?? URL(fileURLWithPath: NSHomeDirectory()).appendingPathComponent("Pictures")
        let firstProofLib = pictures.appendingPathComponent("First Proof Library")
        try? FileManager.default.createDirectory(at: firstProofLib, withIntermediateDirectories: true)
        return firstProofLib.path
    }
    
    // MARK: - Photos & Selection
    public var photos: [PhotoRecord] = [] {
        didSet {
            rebuildOriginalPhotosCache()
        }
    }
    public internal(set) var filteredPhotos: [PhotoRecord] = []
    public internal(set) var cachedOriginalPhotos: [PhotoRecord] = []
    public var selectedPhoto: PhotoRecord? = nil
    public var selectedPhotoPaths: Set<String> = []
    public var isBulkSelectionMode: Bool = false
    public var previewImage: NSImage? = nil
    public var rawPreviewRecord: RawPreviewRecord? = nil
    public var binnedRawRecord: RawPreviewRecord? = nil
    public var isIntermediatePreviewActive: Bool = false
    public var currentGainMapRecord: GainMapRecord? = nil
    public var isDemosaicing: Bool = false
    
    /// Canonical uncropped sensor/image dimensions in pixels/points.
    public var currentImageDimensions: (width: CGFloat, height: CGFloat) {
        if let raw = rawPreviewRecord, raw.width > 0, raw.height > 0 {
            return (CGFloat(raw.width), CGFloat(raw.height))
        }
        if let img = previewImage, img.size.width > 0, img.size.height > 0 {
            return (img.size.width, img.size.height)
        }
        return (4000.0, 3000.0)
    }
    
    @ObservationIgnored var activeDecodeToken: UUID = UUID()
    @ObservationIgnored var activeDecodeTask: Task<Void, Never>? = nil
    @ObservationIgnored var activeCatalogTask: Task<Void, Never>? = nil
    @ObservationIgnored var activeScanGeneration: UInt64 = 0
    @ObservationIgnored var lastIncrementalRefreshTime: CFAbsoluteTime = 0
    @ObservationIgnored var isIncrementalRefreshRunning: Bool = false
    @ObservationIgnored public var captureThumbnailSnapshot: (() -> NSImage?)? = nil
    @ObservationIgnored public var captureIntermediateSnapshot: (() -> NSImage?)? = nil
    @ObservationIgnored public var cachedHasCustomEdits: Bool? = nil
    public var isExportSheetPresented: Bool = false
    public var isExportPackageSheetPresented: Bool = false
    
    // MARK: - In-Place Duplicate Culling State
    public var isCullDuplicatesSheetPresented: Bool = false
    public var cullScopeName: String = "Main Library"
    public var cullScopeFolderPath: String? = nil
    public var cullClusters: [DuplicateRowModel] = []
    public var isScanningDuplicates: Bool = false
    
    // MARK: - Ingestion & Import State (Story 2.3)
    public var isImportSheetPresented: Bool = false
    public var importSourcePath: String? = nil
    public var importSelectedPaths: [String] = []
    public var importOriginalsOnly: Bool = true
    public var isImporting: Bool = false
    public var importProgressStatus: String = ""
    public var importProgressCurrent: UInt32 = 0
    public var importProgressTotal: UInt32 = 0
    public var importCurrentFileName: String = ""
    public var isCameraCardBannerPresented: Bool = false
    public var detectedCameraCard: CameraCardInfo? = nil
    
    public var isFilmstripFollowingSelection: Bool = true
    public var filmstripScrollTrigger: UUID = UUID()
    public var gridColumnCount: Int = 4
    
    // MARK: - Archival DNG Conversion State (Story 4.7)
    public var isDngConversionSheetPresented: Bool = false
    public var isConvertingDng: Bool = false
    public var dngProgressCurrent: UInt32 = 0
    public var dngProgressTotal: UInt32 = 0
    public var dngProgressFileName: String = ""
    public var dngBatchReport: DngBatchReportRecord? = nil
    public var dngBatchErrorMessage: String? = nil
    @ObservationIgnored public var activeDngConversionTask: Task<Void, Never>? = nil
    
    public var convertibleRawPhotosSelected: [PhotoRecord] {
        if !selectedPhotoPaths.isEmpty {
            return photos.filter { selectedPhotoPaths.contains($0.filePath) && $0.isProprietaryRaw }
        } else if let sel = selectedPhoto, sel.isProprietaryRaw {
            return [sel]
        }
        return []
    }
    
    // MARK: - Navigation & Inspector State (macOS 14 Modernization)
    public var isInspectorPresented: Bool = true
    public var columnVisibility: NavigationSplitViewVisibility = .all
    
    public func toggleInspector() {
        isInspectorPresented.toggle()
    }
    
    // MARK: - Sensitometric EV Zone Histogram & Sensor Clipping HUD (Story 3.25)
    public var histogramRecord: EvHistogramRecord? = nil
    public var isHistogramVisible: Bool = true
    public var isClippingOverlayActive: Bool = false
    @ObservationIgnored public var histogramDebounceTask: Task<Void, Never>? = nil
    
    // MARK: - ColorSync Soft Proofing & Lab ICC Management (Story 3.4)
    public var isSoftProofActive: Bool = false
    public var isGamutWarningActive: Bool = false
    public var selectedProofProfileId: String = "builtin:srgb"
    public var proofRenderingIntent: ProofIntent = .relativeColorimetric
    public var availableIccProfiles: [IccProfileRecord] = []
    public var currentProofLutRecord: CubeLutRecord? = nil
    public var isProofLutGenerating: Bool = false
    @ObservationIgnored public var proofLutTask: Task<Void, Never>? = nil
    
    var currentlyLoadedPhotoPath: String? = nil
    @ObservationIgnored public var lastNavDirection: NavigationDirection = .neutral
    
    // MARK: - Editable Metadata Properties
    public var metadataTitle: String = ""
    public var metadataDescription: String = ""
    public var metadataCreator: String = ""
    public var metadataCopyright: String = ""
    public var metadataKeywords: String = ""
    @ObservationIgnored private var metadataSaveTask: Task<Void, Never>? = nil
    @ObservationIgnored private var pendingMetadataSaveBlock: (() -> Void)? = nil
    
    // MARK: - Batch Export Engine State
    public var isBatchExporting: Bool = false
    public var batchExportTotalCount: Int = 0
    public var batchExportCompletedCount: Int = 0
    public var batchExportStatusText: String = ""
    public var batchExportProgress: Double = 0.0
    public var lastBatchExportResults: [BatchExportResultRecord] = []
    @ObservationIgnored nonisolated(unsafe) public var isBatchExportCancelled: Bool = false
    
    public var selectedPhotosList: [PhotoRecord] {
        if !selectedPhotoPaths.isEmpty {
            let set = selectedPhotoPaths
            return photos.filter { set.contains($0.filePath) }
        } else if let current = selectedPhoto {
            return [current]
        }
        return []
    }
    
    // MARK: - EDR & HDR Display State (Story 18.1)
    public var isHdrEnabled: Bool = false
    public var edrHeadroom: Float = 1.0
    public var isScreenHdrCapable: Bool = false
    @ObservationIgnored private var screenChangeObserver: NSObjectProtocol?
    @ObservationIgnored private var windowChangeObserver: NSObjectProtocol?
    @ObservationIgnored private var appTerminationObserver: NSObjectProtocol?
    
    public func cancelBatchExport() {
        self.isBatchExportCancelled = true
        self.isBatchExporting = false
        self.batchExportStatusText = "Export cancelled"
    }
    
    public func resetFilmstripFollow() {
        self.isFilmstripFollowingSelection = true
        self.filmstripScrollTrigger = UUID()
    }
    
    public var selectedPhotoIsRaw: Bool {
        guard let path = selectedPhoto?.filePath else { return false }
        return isRawFilePath(path: path)
    }
    
    // MARK: - Filters & Collections (Story 5.3)
    public internal(set) var cameraCounts: [CameraCountRecord] = []
    public internal(set) var albums: [AlbumRecord] = []
    public var activeAlbumId: Int64? = nil
    public internal(set) var activeAlbumPhotoOrder: [String] = []
    public internal(set) var smartAlbums: [SmartAlbumRecord] = []
    public var activeSmartAlbumId: Int64? = nil
    public internal(set) var activeSmartAlbumPhotoPaths: Set<String> = []
    public var sortOrder: CatalogSortOrder = .dateNewest {
        didSet {
            if activeAlbumId == nil && sortOrder != .customSequence {
                nonAlbumSortOrder = sortOrder
            }
            applyDisplayFilters()
        }
    }
    @ObservationIgnored var nonAlbumSortOrder: CatalogSortOrder = .dateNewest
    @ObservationIgnored var albumPersistenceTask: Task<Void, Never>? = nil
    @ObservationIgnored var albumPersistenceGeneration: UInt64 = 0
    @ObservationIgnored var suppressFilterDidSet: Bool = false

    public var isAlbumEditorPresented: Bool = false
    public var editingAlbum: AlbumRecord? = nil
    public var pendingNewAlbumPhotoPaths: [String] = []
    public var pendingSequenceReset: PendingSequenceReset? = nil
    public var isSmartAlbumEditorPresented: Bool = false
    public var editingSmartAlbum: SmartAlbumRecord? = nil

    public var activeAlbum: AlbumRecord? {
        guard let id = activeAlbumId else { return nil }
        return albums.first(where: { $0.id == id })
    }

    public var activeSmartAlbum: SmartAlbumRecord? {
        guard let id = activeSmartAlbumId else { return nil }
        return smartAlbums.first(where: { $0.id == id })
    }

    public var canReorderActiveAlbum: Bool {
        activeAlbumId != nil
            && sortOrder == .customSequence
            && cameraFilter == nil
            && ratingFilter == nil
            && statusFilter == nil
            && !rawOnlyFilter
    }

    public var ratingFilter: Int? = nil {
        didSet {
            guard !suppressFilterDidSet else { return }
            applyDisplayFilters()
        }
    }
    public var statusFilter: String? = nil {
        didSet {
            guard !suppressFilterDidSet else { return }
            applyDisplayFilters()
        }
    }
    public var cameraFilter: String? = nil {
        didSet {
            guard !suppressFilterDidSet else { return }
            applyDisplayFilters()
            reconcileSelectionAfterFilterChange()
        }
    }
    public var rawOnlyFilter: Bool = UserDefaults.standard.bool(forKey: "rawOnlyFilter") {
        didSet {
            UserDefaults.standard.set(rawOnlyFilter, forKey: "rawOnlyFilter")
            refreshCameraCounts()
            applyDisplayFilters()
            reconcileSelectionAfterFilterChange()
        }
    }

    public static func visibleSidebarCameras(
        from cameraCounts: [CameraCountRecord],
        activeFilter: String?,
        showAll: Bool,
        limit: Int = 5
    ) -> (displayed: [CameraCountRecord], totalCount: Int, hasOverflow: Bool) {
        var all = cameraCounts
        if let active = activeFilter,
           !all.contains(where: { $0.cameraName == active }) {
            all.append(CameraCountRecord(cameraName: active, count: 0))
        }

        let totalCount = all.count
        if showAll || totalCount <= limit {
            return (all, totalCount, totalCount > limit)
        }

        var displayed = Array(all.prefix(limit))
        if let active = activeFilter,
           !displayed.contains(where: { $0.cameraName == active }),
           let match = all.first(where: { $0.cameraName == active }) {
            displayed.append(match)
        }
        return (displayed, totalCount, true)
    }
    public var hideDerivativeClones: Bool = UserDefaults.standard.object(forKey: "hideDerivativeClones") as? Bool ?? true {
        didSet {
            UserDefaults.standard.set(hideDerivativeClones, forKey: "hideDerivativeClones")
            rebuildOriginalPhotosCache()
        }
    }
    
    // MARK: - Edit Sliders (P0 + Lens Corrections)
    public var exposure: Float = 0.0 {      // -3.0 .. +3.0 EV
        didSet {
            scheduleHistogramUpdate()
        }
    }
    public var contrast: Float = 0.0 {      // -100 .. +100
        didSet {
            scheduleHistogramUpdate()
        }
    }
    public var highlights: Float = 0.0 {    // -100 .. +100
        didSet {
            scheduleHistogramUpdate()
        }
    }
    public var shadows: Float = 0.0 {       // -100 .. +100
        didSet {
            scheduleHistogramUpdate()
        }
    }
    public var whites: Float = 0.0 {        // -100 .. +100
        didSet {
            scheduleHistogramUpdate()
        }
    }
    public var blacks: Float = 0.0 {        // -100 .. +100
        didSet {
            scheduleHistogramUpdate()
        }
    }
    public var vibrance: Float = 0.0      // -100 .. +100
    public var saturation: Float = 0.0    // -100 .. +100
    public var deepBlue: Float = 0.0      // -100 .. +100
    public var foliage: Float = 0.0       // -100 .. +100
    public var sharpeningAmount: Float = 0.0     // 0 .. 100
    public var sharpeningRadius: Float = 1.0     // 0.5 .. 3.0 px
    public var sharpeningMasking: Float = 0.0    // 0 .. 100
    public var noiseReduction: Float = 0.0       // 0 .. 100

    // MARK: - Upstream Recording Emulsions & Photochemical Grain
    public var emulsionArchetype: EmulsionArchetype = .none
    public var emulsionFormat: EmulsionFormat = .format35mm
    public var emulsionExposure: Float = 0.0          // -2.0 .. +2.0 EV
    public var remjetBacking: RemjetBackingMode = .intact
    public var defaultEmulsionExposure: Float { 0.0 }
    public var emulsionGrainMode: EmulsionGrainMode = .off
    public var grainScale: Float = 1.0                // 0.5 .. 2.0
    public var defaultGrainScale: Float { 1.0 }
    public var grainSize: Float = 1.0                 // 0.2 .. 3.0
    public var defaultGrainSize: Float { 1.0 }
    public var grainAmount: Float = 1.0               // 0.0 .. 2.0
    public var defaultGrainAmount: Float { 1.0 }
    
    public var splitToningShadowHue: Float = 215.0      // 0 .. 360
    public var splitToningShadowSat: Float = 0.0        // 0 .. 100
    public var splitToningHighlightHue: Float = 45.0    // 0 .. 360
    public var splitToningHighlightSat: Float = 0.0     // 0 .. 100
    public var splitToningBalance: Float = 0.0          // -100 .. +100
    public var selectedSplitToningPresetId: String? = nil
    
    // MARK: - Curated Fine-Art Print Media Archetypes & Optical Filtration
    public var printMedia: PrintMediaMode = .none
    public var enlargerFilter: EnlargerFilterMode = .neutralPanchromatic
    public var printPaperGrade: Float = 0.0     // -2.0 .. +2.0
    public var printBaseWarmth: Float = 0.0     // -100 .. +100
    public var printProcessDepth: Float = 100.0 // 0 .. 100
    public var defringeAmount: Float = 0.0      // 0 .. 100 (Axial Purple Defringe)

    public var defaultSharpeningAmount: Float { 0.0 }
    public var defaultSharpeningRadius: Float { 1.0 }
    public var defaultSharpeningMasking: Float { 0.0 }
    public var defaultNoiseReduction: Float { 0.0 }

    public var isEyedropperActive: Bool = false
    public var temperature: Float = 5500.0 // 2000K .. 20000K
    public var tint: Float = 0.0          // -200 .. +200
    
    public var activeWhiteBalancePreset: WhiteBalancePreset {
        detectWhiteBalancePreset(
            temperature: Double(temperature),
            tint: Double(tint),
            asShotTemp: Double(asShotTemperature),
            asShotTint: Double(asShotTint)
        )
    }
    public var straightenAngle: Float = 0.0 { // -45 .. +45 deg
        didSet {
            scheduleHistogramUpdate()
        }
    }
    public var cropLeft: Float = 0.0 {
        didSet {
            scheduleHistogramUpdate()
        }
    }
    public var cropTop: Float = 0.0 {
        didSet {
            scheduleHistogramUpdate()
        }
    }
    public var cropRight: Float = 1.0 {
        didSet {
            scheduleHistogramUpdate()
        }
    }
    public var cropBottom: Float = 1.0 {
        didSet {
            scheduleHistogramUpdate()
        }
    }
    public var perspectiveVertical: Float = 0.0 // -100 .. +100
    public var perspectiveHorizontal: Float = 0.0 // -100 .. +100
    public var cropConstrain: Bool = true
    public var isCropToolActive: Bool = false
    public var cropAspectRatioPreset: CropAspectRatioPreset = .original
    @ObservationIgnored public var cropSessionSnapshot: CropSessionSnapshot? = nil
    public var lensCorrectionEnabled: Bool = UserDefaults.standard.object(forKey: "defaultAutoDistortion") as? Bool ?? false {
        didSet {
            scheduleHistogramUpdate()
        }
    }
    public var tcaCorrectionEnabled: Bool = UserDefaults.standard.object(forKey: "defaultAutoTca") as? Bool ?? true {
        didSet {
            scheduleHistogramUpdate()
        }
    }
    public var vignettingCorrectionEnabled: Bool = UserDefaults.standard.object(forKey: "defaultAutoVignetting") as? Bool ?? false {
        didSet {
            scheduleHistogramUpdate()
        }
    }
    public var selectedLutName: String? = nil
    public var lutIntensity: Float = 1.0
    public var availableLutTitles: [String] = []
    public var customLuts: [CubeLutRecord] = []
    public var availableGlobalLuts: [LutRecord] = []
    
    public var defaultLookLutName: String? = nil {
        didSet {
            if let val = defaultLookLutName, !val.isEmpty {
                UserDefaults.standard.set(val, forKey: "defaultLookLutName")
            } else {
                UserDefaults.standard.removeObject(forKey: "defaultLookLutName")
            }
        }
    }
    
    public var defaultLookLutIntensity: Float = 1.0 {
        didSet {
            UserDefaults.standard.set(defaultLookLutIntensity, forKey: "defaultLookLutIntensity")
        }
    }
    
    public var curves: ToneCurvesRecord = .defaultIdentity
    
    // MARK: - Workspace Navigation & Tabs
    public var selectedInspectorTab: InspectorTab = .develop
    public var rotationDegrees: Int = 0 // 0, 90, 180, 270
    public var flipHorizontal: Bool = false
    public var flipVertical: Bool = false
    public var defaultExifRotation: Int = 0
    public var defaultExifFlipH: Bool = false
    public var defaultExifFlipV: Bool = false
    public var isShowingOriginal: Bool = false
    
    // MARK: - Undo/Redo & Session History
    public var undoHistory = UndoHistoryManager()
    
    public var canUndo: Bool {
        let activePath = currentlyLoadedPhotoPath ?? selectedPhoto?.filePath
        return undoHistory.canUndo(isDetailMode: canvasMode == .detail, activePhotoPath: activePath)
    }
    public var canRedo: Bool {
        let activePath = currentlyLoadedPhotoPath ?? selectedPhoto?.filePath
        return undoHistory.canRedo(isDetailMode: canvasMode == .detail, activePhotoPath: activePath)
    }
    public var undoActionTitle: String {
        let activePath = currentlyLoadedPhotoPath ?? selectedPhoto?.filePath
        return undoHistory.undoTitle(isDetailMode: canvasMode == .detail, activePhotoPath: activePath)
    }
    public var redoActionTitle: String {
        let activePath = currentlyLoadedPhotoPath ?? selectedPhoto?.filePath
        return undoHistory.redoTitle(isDetailMode: canvasMode == .detail, activePhotoPath: activePath)
    }
    
    // MARK: - Viewport Zoom & Pan
    public var zoomScale: Float = 1.0
    public var panOffset: CGPoint = .zero
    public var zoomScale100: Float = 1.0
    
    public var isZoomed: Bool {
        zoomScale > 1.05
    }
    
    public var zoomPercentage: Int {
        if zoomScale <= 1.02 {
            let fitRatio = (1.0 / max(1.0, zoomScale100)) * 100.0
            return max(1, Int(round(fitRatio)))
        } else {
            let actualRatio = (zoomScale / max(1.0, zoomScale100)) * 100.0
            return max(1, Int(round(actualRatio)))
        }
    }
    
    public var zoomReadoutText: String {
        if zoomScale <= 1.02 {
            return "Fit (\(zoomPercentage)%)"
        } else {
            return "\(zoomPercentage)%"
        }
    }
    
    // MARK: - Takeout & Metadata
    public var takeoutMatches: [TakeoutMatchRecord] = []
    public var lensCoefficients: LensCorrectionCoefficientsRecord? = nil
    
    // MARK: - As-Shot Baselines
    public var asShotTemperature: Float = 5500.0
    public var asShotTint: Float = 0.0
    
    // MARK: - Rust Core Objects
    var db: FirstProofDatabase? = nil
    var lensfun: FirstProofLensfun? = nil
    
    public init(startCatalogScan: Bool = true) {
        self.lensfun = FirstProofLensfun()
        if let bundlePath = Bundle.main.path(forResource: "lensfun", ofType: "json") {
            _ = self.lensfun?.loadJsonFile(path: bundlePath)
        }
        self.availableLutTitles = getBuiltinCubeLutTitles()
        self.refreshGlobalLuts()
        self.defaultLookLutName = UserDefaults.standard.string(forKey: "defaultLookLutName")
        self.defaultLookLutIntensity = UserDefaults.standard.object(forKey: "defaultLookLutIntensity") as? Float ?? 1.0
        
        // Restore multi-project opened folder list (preserves disconnected external drive sessions)
        self.openedFolders = UserDefaults.standard.stringArray(forKey: "openedFolders") ?? []
        
        if startCatalogScan {
            let lastScope = UserDefaults.standard.string(forKey: "lastSelectedScope") ?? UserDefaults.standard.string(forKey: "lastOpenedDirectory")
            if lastScope == "main_library" {
                selectScope(.mainLibrary, restoreLastAlbum: true)
            } else if let target = lastScope, FileManager.default.fileExists(atPath: target) {
                if !self.openedFolders.contains(target) {
                    self.openedFolders.append(target)
                }
                selectScope(.session(folderPath: target), restoreLastAlbum: true)
            } else if let firstAvailable = self.openedFolders.first(where: { FileManager.default.fileExists(atPath: $0) }) {
                selectScope(.session(folderPath: firstAvailable), restoreLastAlbum: true)
            } else {
                selectScope(.mainLibrary, restoreLastAlbum: true)
            }
            
            setupScreenObservers()
            setupMediaDetection()
            setupTerminationObserver()
        }
        loadDefaultProofSettings()
        refreshAvailableProofProfiles()
    }
    
    private func setupTerminationObserver() {
        appTerminationObserver = NotificationCenter.default.addObserver(
            forName: NSApplication.willTerminateNotification,
            object: nil,
            queue: .main
        ) { [weak self] _ in
            MainActor.assumeIsolated {
                if let path = self?.currentlyLoadedPhotoPath, let intermediate = self?.captureIntermediateSnapshot?() {
                    ThumbnailCache.shared.saveIntermediate(intermediate, for: path, edits: self?.currentEdits)
                }
                self?.saveCurrentEdits()
                self?.checkpointDatabase()
            }
        }
    }
    
    // MARK: - Ingestion & Camera Card Detection (Story 2.3)
    private func setupMediaDetection() {
        let detector = MediaDetectionService.shared
        detector.onCameraCardDetected = { [weak self] card in
            guard let self = self else { return }
            let autoPrompt = UserDefaults.standard.object(forKey: "autoDetectMemoryCards") as? Bool ?? true
            if autoPrompt {
                self.detectedCameraCard = card
                self.isCameraCardBannerPresented = true
            }
        }
        detector.onVolumeUnmounted = { [weak self] path in
            guard let self = self else { return }
            if self.detectedCameraCard?.path == path {
                self.isCameraCardBannerPresented = false
                self.detectedCameraCard = nil
            }
        }
        detector.start()
    }
    
    public func isOriginalsOnly(for folderPath: String?) -> Bool {
        guard let path = folderPath else { return hideDerivativeClones }
        let key = "originalsOnly_\(path)"
        if let val = UserDefaults.standard.object(forKey: key) as? Bool {
            return val
        }
        let legacyKey = "mastersOnly_\(path)"
        if let val = UserDefaults.standard.object(forKey: legacyKey) as? Bool {
            return val
        }
        return hideDerivativeClones
    }
    
    public func promptImport(from sourcePath: String? = nil, selectedPaths: [String] = []) {
        let src = sourcePath ?? currentFolderPath
        self.importSourcePath = src
        self.importSelectedPaths = selectedPaths
        self.importOriginalsOnly = isOriginalsOnly(for: src)
        self.isImportSheetPresented = true
    }
    
    // MARK: - Safe Database Checkpoint & Close
    public func checkpointDatabase() {
        db?.close()
    }
    
    deinit {
        if let observer = screenChangeObserver {
            NotificationCenter.default.removeObserver(observer)
        }
        if let observer = windowChangeObserver {
            NotificationCenter.default.removeObserver(observer)
        }
        if let observer = appTerminationObserver {
            NotificationCenter.default.removeObserver(observer)
        }
    }
    
    // MARK: - Display & EDR Headroom Detection
    public func updateScreenCapabilities(for window: NSWindow? = nil) {
        let screen = window?.screen ?? NSScreen.main ?? NSScreen.screens.first
        guard let screen = screen else {
            if self.isScreenHdrCapable != false || self.edrHeadroom != 1.0 {
                self.isScreenHdrCapable = false
                self.edrHeadroom = 1.0
            }
            return
        }
        
        let potentialHeadroom = screen.maximumPotentialExtendedDynamicRangeColorComponentValue
        let referenceHeadroom = screen.maximumReferenceExtendedDynamicRangeColorComponentValue
        let currentHeadroom = screen.maximumExtendedDynamicRangeColorComponentValue
        
        // True HDR displays on macOS:
        // 1. Apple Reference displays (Liquid Retina XDR on MacBook Pro 14"/16", Pro Display XDR): reference > 1.0.
        // 2. External HDR monitors with HDR active in macOS Display Settings: potential > 2.05 (typically 3.0 to 16.0).
        // Standard SDR displays (like MacBook Air or SDR monitors) report potential <= 2.0 even when dimmed.
        let isTrueHdr = referenceHeadroom > 1.0 || potentialHeadroom > 2.05
        let headroom: Float
        if isTrueHdr && currentHeadroom > 1.05 {
            headroom = Float(currentHeadroom)
        } else {
            headroom = 1.0
        }
        
        if self.isScreenHdrCapable != isTrueHdr || abs(self.edrHeadroom - headroom) > 0.01 {
            self.isScreenHdrCapable = isTrueHdr
            self.edrHeadroom = headroom
            if !isTrueHdr {
                self.isHdrEnabled = false
            }
        }
    }
    
    private func setupScreenObservers() {
        updateScreenCapabilities()
        
        screenChangeObserver = NotificationCenter.default.addObserver(
            forName: NSApplication.didChangeScreenParametersNotification,
            object: nil,
            queue: .main
        ) { [weak self] _ in
            MainActor.assumeIsolated {
                self?.updateScreenCapabilities()
            }
        }
        
        windowChangeObserver = NotificationCenter.default.addObserver(
            forName: NSWindow.didChangeScreenNotification,
            object: nil,
            queue: .main
        ) { [weak self] note in
            let win = note.object as? NSWindow
            MainActor.assumeIsolated {
                self?.updateScreenCapabilities(for: win)
            }
        }
    }
    
    // MARK: - Metadata Persistence & Sync
    public func loadMetadataForSelectedPhoto() {
        guard let photo = selectedPhoto else {
            metadataTitle = ""
            metadataDescription = ""
            metadataCreator = ""
            metadataCopyright = ""
            metadataKeywords = ""
            return
        }
        metadataTitle = photo.title ?? ""
        metadataDescription = photo.description ?? ""
        metadataCreator = photo.creator ?? ""
        metadataCopyright = photo.copyright ?? ""
        metadataKeywords = photo.keywords ?? ""
    }

    public func scheduleMetadataSave() {
        guard let path = selectedPhoto?.filePath else { return }
        metadataSaveTask?.cancel()

        let title = metadataTitle.trimmingCharacters(in: .whitespacesAndNewlines)
        let description = metadataDescription.trimmingCharacters(in: .whitespacesAndNewlines)
        let creator = metadataCreator.trimmingCharacters(in: .whitespacesAndNewlines)
        let copyright = metadataCopyright.trimmingCharacters(in: .whitespacesAndNewlines)
        let keywords = metadataKeywords.trimmingCharacters(in: .whitespacesAndNewlines)

        let saveAction: () -> Void = { [weak self] in
            self?.saveMetadata(
                for: path,
                title: title.isEmpty ? nil : title,
                description: description.isEmpty ? nil : description,
                creator: creator.isEmpty ? nil : creator,
                copyright: copyright.isEmpty ? nil : copyright,
                keywords: keywords.isEmpty ? nil : keywords
            )
        }
        self.pendingMetadataSaveBlock = saveAction

        metadataSaveTask = Task { [weak self] in
            try? await Task.sleep(nanoseconds: 400_000_000)
            guard !Task.isCancelled else { return }
            self?.pendingMetadataSaveBlock = nil
            saveAction()
        }
    }

    public func flushPendingMetadataSave() {
        metadataSaveTask?.cancel()
        metadataSaveTask = nil
        if let action = pendingMetadataSaveBlock {
            pendingMetadataSaveBlock = nil
            action()
        }
    }

    public func saveMetadata(
        for path: String,
        title: String?,
        description: String?,
        creator: String?,
        copyright: String?,
        keywords: String?
    ) {
        guard let db = db else { return }
        _ = db.updatePhotoMetadata(
            filePath: path,
            title: title,
            description: description,
            creator: creator,
            copyright: copyright,
            keywords: keywords
        )

        // Update in-memory records
        if let idx = photos.firstIndex(where: { $0.filePath == path }) {
            photos[idx].title = title
            photos[idx].description = description
            photos[idx].creator = creator
            photos[idx].copyright = copyright
            photos[idx].keywords = keywords
        }
        if selectedPhoto?.filePath == path {
            selectedPhoto?.title = title
            selectedPhoto?.description = description
            selectedPhoto?.creator = creator
            selectedPhoto?.copyright = copyright
            selectedPhoto?.keywords = keywords
        }
        refreshSmartAlbumsIfPresent()

        // Parse keywords array (or empty if cleared)
        let splitKeywords: [String] = keywords?
            .split(separator: ",")
            .map { $0.trimmingCharacters(in: .whitespacesAndNewlines) }
            .filter { !$0.isEmpty } ?? []

        let metaUpdate = MetadataUpdate(
            title: title,
            description: description,
            creator: creator,
            copyright: copyright,
            keywords: splitKeywords
        )

        // Sync to XMP sidecar via serialized coordinator
        let activeSnapshot = (path == currentlyLoadedPhotoPath) ? currentEdits : nil
        let currentRating = photos.first(where: { $0.filePath == path })?.rating
        let currentStatus = photos.first(where: { $0.filePath == path })?.status ?? "None"
        let currentLat = photos.first(where: { $0.filePath == path })?.latitude
        let currentLon = photos.first(where: { $0.filePath == path })?.longitude

        let activeAsShotTemp = (path == currentlyLoadedPhotoPath) ? asShotTemperature : nil
        let activeAsShotTint = (path == currentlyLoadedPhotoPath) ? asShotTint : nil

        Task.detached(priority: .utility) {
            await XmpSyncCoordinator.shared.sync(
                filePath: path,
                rating: nil,
                status: nil,
                edits: activeSnapshot,
                metadata: metaUpdate,
                inMemoryRating: currentRating,
                inMemoryStatus: currentStatus,
                inMemoryLat: currentLat,
                inMemoryLon: currentLon,
                asShotTemperature: activeAsShotTemp,
                asShotTint: activeAsShotTint
            )
        }
    }
}

// MARK: - In-Place Duplicate Culling Models
@Observable
public final class DuplicateRowModel: Identifiable {
    public let id: String
    /// When checked ("Keep"), all duplicates in this row are exempted from deletion.
    /// Defaults to empty (`false`) so duplicates are queued for deletion unless explicitly kept.
    public var isKept: Bool = false
    public var original: PhotoRecord
    public var duplicates: [DuplicateItemModel]
    
    public init(cluster: DuplicateClusterRecord) {
        self.id = cluster.original.filePath
        self.isKept = false
        self.original = cluster.original
        self.duplicates = cluster.duplicates.map { DuplicateItemModel(photo: $0) }
    }
    
    /// Duplicates in this row that are NOT exempted from deletion
    public var duplicatesToTrash: [DuplicateItemModel] {
        guard !isKept else { return [] }
        return duplicates.filter { !$0.isKept }
    }
    
    public var markedDuplicatesCount: Int {
        duplicatesToTrash.count
    }
    
    public var markedDuplicatesBytes: Int64 {
        duplicatesToTrash.reduce(0) { $0 + $1.photo.fileSize }
    }
    
    public func swapOriginal(with duplicate: DuplicateItemModel) {
        let oldOriginal = self.original
        self.original = duplicate.photo
        duplicate.photo = oldOriginal
        duplicate.isKept = false
    }
}

@Observable
public final class DuplicateItemModel: Identifiable {
    public let id: String
    public var photo: PhotoRecord
    /// When checked ("Keep"), this specific duplicate is exempted from deletion.
    /// Defaults to empty (`false`) so it is queued for deletion unless explicitly kept.
    public var isKept: Bool = false
    
    public init(photo: PhotoRecord) {
        self.id = photo.filePath
        self.photo = photo
        self.isKept = false
    }
}
