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
