import Foundation
import os
import FirstProofBridge

@MainActor
@Observable
public final class BatchExportController {
    public var isExportSheetPresented: Bool = false
    public var isExportPackageSheetPresented: Bool = false
    public var isBatchExporting: Bool = false
    public var totalCount: Int = 0
    public var completedCount: Int = 0
    public var statusText: String = ""
    public var progress: Double = 0.0
    public var lastResults: [BatchExportResultRecord] = []

    @ObservationIgnored private let cancellationState = OSAllocatedUnfairLock(initialState: false)
    @ObservationIgnored private var exportGeneration: UInt64 = 0

    public init() {}

    public struct DevelopDefaultsSnapshot: Sendable {
        public let defaultAutoDistortion: Bool
        public let defaultAutoTca: Bool
        public let defaultAutoVignetting: Bool
        public let defaultLookLutName: String?
        public let defaultLookLutIntensity: Float

        public init(
            defaultAutoDistortion: Bool = false,
            defaultAutoTca: Bool = true,
            defaultAutoVignetting: Bool = false,
            defaultLookLutName: String? = nil,
            defaultLookLutIntensity: Float = 1.0
        ) {
            self.defaultAutoDistortion = defaultAutoDistortion
            self.defaultAutoTca = defaultAutoTca
            self.defaultAutoVignetting = defaultAutoVignetting
            self.defaultLookLutName = defaultLookLutName
            self.defaultLookLutIntensity = defaultLookLutIntensity
        }

        @MainActor
        public init(preferences: CatalogPreferencesStore) {
            self.init(
                defaultAutoDistortion: preferences.defaultAutoDistortion,
                defaultAutoTca: preferences.defaultAutoTca,
                defaultAutoVignetting: preferences.defaultAutoVignetting,
                defaultLookLutName: preferences.defaultLookLutName,
                defaultLookLutIntensity: preferences.defaultLookLutIntensity
            )
        }

        public func apply(to edits: inout EditSettings) {
            edits.lensCorrectionEnabled = defaultAutoDistortion
            edits.tcaCorrectionEnabled = defaultAutoTca
            edits.vignettingCorrectionEnabled = defaultAutoVignetting
            if let defaultLut = defaultLookLutName {
                edits.lutName = defaultLut
                edits.lutIntensity = defaultLookLutIntensity
            }
        }
    }

    public struct ResolvedPhotoExportParams {
        public let edits: EditSettings
        public let lensCoeffs: LensCorrectionCoefficientsRecord?
    }

    /// Resolves per-photo edits (with XMP, As-Shot WB, EXIF orientation, and default develop preferences)
    /// and per-photo Lensfun coefficients gated by the photo's resolved toggle flags.
    nonisolated public static func resolvePhotoExportParams(
        photo: PhotoRecord,
        activePhotoPath: String?,
        activeEdits: EditSettings?,
        activeLensCoeffs: LensCorrectionCoefficientsRecord?,
        lensfun: FirstProofLensfun?,
        defaults: DevelopDefaultsSnapshot,
        xmpOverride: XmpDataRecord? = nil,
        asShotWbOverride: WhiteBalanceResult? = nil,
        metadataOverride: ImageMetadata? = nil
    ) -> ResolvedPhotoExportParams {
        let resolvedEdits: EditSettings
        if let activeEdits, photo.filePath == activePhotoPath {
            resolvedEdits = activeEdits
        } else {
            let xmp = xmpOverride ?? readXmp(path: photo.filePath)
            let wb: WhiteBalanceResult? = asShotWbOverride ?? {
                if let t = xmp?.asShotTemperature, let tint = xmp?.asShotTint {
                    return WhiteBalanceResult(temperature: t, tint: tint)
                }
                return getAsShotWhiteBalance(path: photo.filePath)
            }()
            let meta = metadataOverride ?? extractMetadata(path: photo.filePath)
            let asShotTemp = wb?.temperature ?? 5500.0
            let asShotTint = wb?.tint ?? 0.0
            var exifRotation = 0
            var exifFlipH = false
            var exifFlipV = false
            if let orient = meta?.orientation {
                let dec = decodeExifOrientation(orientation: orient)
                exifRotation = Int(dec.rotation)
                exifFlipH = dec.flipHorizontal
                exifFlipV = dec.flipVertical
            }
            if let xmp {
                var edits = xmp.edits
                if !editsHasModifications(
                    edits: edits,
                    asShotTemp: asShotTemp,
                    asShotTint: asShotTint,
                    exifRotation: exifRotation
                ) {
                    edits.temperature = asShotTemp
                    edits.tint = asShotTint
                    edits.flipHorizontal = exifFlipH
                    edits.flipVertical = exifFlipV
                    defaults.apply(to: &edits)
                }
                resolvedEdits = edits
            } else {
                var edits = EditSettings.defaultIdentity
                edits.rotation = Int32(exifRotation)
                edits.flipHorizontal = exifFlipH
                edits.flipVertical = exifFlipV
                edits.temperature = asShotTemp
                edits.tint = asShotTint
                defaults.apply(to: &edits)
                resolvedEdits = edits
            }
        }

        let baseCoeffs: LensCorrectionCoefficientsRecord?
        if photo.filePath == activePhotoPath, let activeLensCoeffs {
            baseCoeffs = activeLensCoeffs
        } else if let make = photo.cameraMake,
                  let model = photo.cameraModel,
                  let lens = photo.lensModel,
                  let focal = photo.focalLength {
            baseCoeffs = lensfun?.resolveCoefficients(
                cameraMake: make,
                cameraModel: model,
                lensModel: lens,
                focalLength: focal,
                aperture: photo.aperture
            )
        } else {
            baseCoeffs = nil
        }

        let gatedCoeffs: LensCorrectionCoefficientsRecord?
        if let c = baseCoeffs {
            let distOn = resolvedEdits.lensCorrectionEnabled && c.hasDistortion
            let tcaOn = resolvedEdits.tcaCorrectionEnabled && c.hasTca
            let vigOn = resolvedEdits.vignettingCorrectionEnabled && c.hasVignetting
            if distOn || tcaOn || vigOn {
                gatedCoeffs = LensCorrectionCoefficientsRecord(
                    matchedModel: c.matchedModel,
                    distortion: c.distortion,
                    tca: c.tca,
                    vignetting: c.vignetting,
                    distortionModel: c.distortionModel,
                    hasDistortion: distOn,
                    hasTca: tcaOn,
                    hasVignetting: vigOn
                )
            } else {
                gatedCoeffs = nil
            }
        } else {
            gatedCoeffs = nil
        }

        return ResolvedPhotoExportParams(edits: resolvedEdits, lensCoeffs: gatedCoeffs)
    }

    public var isCancelled: Bool {
        cancellationState.withLock { $0 }
    }

    public func cancelBatchExport() {
        exportGeneration &+= 1
        cancellationState.withLock { $0 = true }
        isBatchExporting = false
        statusText = "Export cancelled"
    }

    public func startBatchExport(items: [BatchExportItemRecord], destination: String) {
        guard !items.isEmpty else { return }
        exportGeneration &+= 1
        let generation = exportGeneration
        cancellationState.withLock { $0 = false }
        isBatchExporting = true
        totalCount = items.count
        completedCount = 0
        progress = 0.0
        statusText = "Exporting \(items.count) photos in parallel..."

        let cancelLock = cancellationState
        Task { @MainActor [weak self] in
            let chunkSize = 4
            var allResults: [BatchExportResultRecord] = []
            let total = items.count
            var completed = 0

            for i in stride(from: 0, to: items.count, by: chunkSize) {
                if cancelLock.withLock({ $0 }) || self?.exportGeneration != generation {
                    return
                }
                let chunk = Array(items[i..<min(i + chunkSize, items.count)])
                let chunkResults = await Task.detached(priority: .userInitiated) {
                    exportBatchPhotos(items: chunk)
                }.value
                guard let current = self,
                      current.exportGeneration == generation,
                      !cancelLock.withLock({ $0 }) else {
                    return
                }
                allResults.append(contentsOf: chunkResults)
                completed += chunk.count

                current.completedCount = completed
                current.progress = Double(completed) / Double(total)
                current.statusText = "Exporting \(completed) of \(total)..."
            }

            if let current = self,
               current.exportGeneration == generation,
               !cancelLock.withLock({ $0 }) {
                let finalResults = allResults
                let successCount = finalResults.filter(\.success).count
                current.lastResults = finalResults
                current.statusText = "Finished exporting \(successCount) of \(total) photos"
                NotificationService.shared.postBatchExportCompletedNotification(
                    count: successCount,
                    destination: destination
                )
            } else {
                return
            }

            try? await Task.sleep(nanoseconds: 3_000_000_000)
            if let current = self,
               current.exportGeneration == generation,
               !current.isCancelled {
                current.isBatchExporting = false
            }
        }
    }
}
