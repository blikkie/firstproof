import Foundation
import FirstProofBridge

@MainActor
@Observable
public final class DuplicateCullController {
    public var isSheetPresented: Bool = false
    public var scopeName: String = "Main Library"
    public var scopeFolderPath: String? = nil
    public var clusters: [DuplicateRowModel] = []
    public var isScanning: Bool = false
    public var isRejectTrashConfirmationPresented: Bool = false

    public init() {}

    public func promptCull(for folderPath: String?, allPhotos: [PhotoRecord]) {
        scopeFolderPath = folderPath
        if let folder = folderPath {
            scopeName = URL(fileURLWithPath: folder).lastPathComponent
        } else {
            scopeName = "Main Library"
        }
        isScanning = true
        clusters = []
        isSheetPresented = true

        let targetPhotos = folderPath.map { prefix in
            let dirPrefix = prefix.hasSuffix("/") ? prefix : prefix + "/"
            return allPhotos.filter { $0.filePath == prefix || $0.filePath.hasPrefix(dirPrefix) }
        } ?? allPhotos

        Task { @MainActor [weak self] in
            let detected = await Task.detached(priority: .userInitiated) {
                findDuplicateClusters(photos: targetPhotos)
            }.value
            guard let self else { return }
            self.clusters = detected.map { DuplicateRowModel(cluster: $0) }
            self.isScanning = false
        }
    }

    public func performCull(onTrashedPaths: ([String]) -> Void) {
        var pathsToTrash: [String] = []
        for cluster in clusters where !cluster.isKept {
            for dup in cluster.duplicates where !dup.isKept {
                pathsToTrash.append(dup.photo.filePath)
            }
        }

        guard !pathsToTrash.isEmpty else {
            isSheetPresented = false
            return
        }

        let result = FileTrashService.trashMastersAndSidecars(masterPaths: pathsToTrash)
        for msg in result.errorMessages {
            print("Failed to trash file: \(msg)")
        }

        if !result.trashedMasterPaths.isEmpty {
            onTrashedPaths(result.trashedMasterPaths)
        }
        isSheetPresented = false
    }
}
