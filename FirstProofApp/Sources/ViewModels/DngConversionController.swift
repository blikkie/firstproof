import Foundation
import FirstProofBridge

@MainActor
@Observable
public final class DngConversionController {
    public var isSheetPresented: Bool = false
    public var isConverting: Bool = false
    public var progressCurrent: UInt32 = 0
    public var progressTotal: UInt32 = 0
    public var progressFileName: String = ""
    public var batchReport: DngBatchReportRecord? = nil
    public var errorMessage: String? = nil

    @ObservationIgnored private var activeTask: Task<Void, Never>? = nil

    public init() {}

    public func present(candidateCount: Int) {
        guard candidateCount > 0 else { return }
        batchReport = nil
        errorMessage = nil
        progressCurrent = 0
        progressTotal = UInt32(candidateCount)
        progressFileName = ""
        isSheetPresented = true
    }

    public func executeBatchConversion(
        targets: [PhotoRecord],
        catalogFolder: String,
        deleteOriginal: Bool,
        onCompleted: @escaping @MainActor (DngBatchReportRecord, Bool) -> Void
    ) {
        guard !targets.isEmpty else { return }
        isConverting = true
        errorMessage = nil
        batchReport = nil
        progressCurrent = 0
        progressTotal = UInt32(targets.count)
        progressFileName = targets.first.map { URL(fileURLWithPath: $0.filePath).lastPathComponent } ?? ""

        let paths = targets.map(\.filePath)
        let tracker = DngBatchProgressTracker { [weak self] curr, tot, file in
            DispatchQueue.main.async {
                self?.progressCurrent = curr
                self?.progressTotal = tot
                self?.progressFileName = file
            }
        }

        activeTask = Task { @MainActor [weak self] in
            do {
                let report = try await Task.detached(priority: .userInitiated) {
                    try batchConvertCatalogToDng(
                        catalogFolder: catalogFolder,
                        photoPaths: paths,
                        deleteOriginal: deleteOriginal,
                        progress: tracker
                    )
                }.value
                guard let self, !Task.isCancelled else { return }
                self.batchReport = report
                self.isConverting = false
                onCompleted(report, deleteOriginal)
            } catch {
                guard let self, !Task.isCancelled else { return }
                self.errorMessage = "Conversion failed: \(error.localizedDescription)"
                self.isConverting = false
            }
        }
    }

    public func cancel() {
        activeTask?.cancel()
        activeTask = nil
        isConverting = false
        isSheetPresented = false
    }
}

private final class DngBatchProgressTracker: DngProgressCallback, @unchecked Sendable {
    let handler: (UInt32, UInt32, String) -> Void
    init(_ handler: @escaping (UInt32, UInt32, String) -> Void) {
        self.handler = handler
    }
    func onProgress(current: UInt32, total: UInt32, currentFile: String) {
        handler(current, total, currentFile)
    }
}
