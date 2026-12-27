import Foundation
import SwiftUI
import FirstProofBridge

public enum ConsolidationFolderOutcome: Equatable, Sendable {
    case trashedFolder
    case keptWithRemainingFiles(count: Int, sampleNames: [String])
    case keptProtectedRoot(reason: String)
    case keptPartialOrErrors
    case trashFailed(String)
}

extension AppViewModel {
    func handleStatusFilterChanged(from oldValue: String?) {
        if statusFilter == "reject" && oldValue != "reject" {
            // Entering Rejects requires fresh explicit selection before Trash is enabled.
            selectedPhotoPaths.removeAll()
            isBulkSelectionMode = false
        }
        applyDisplayFilters()
    }

    public var isInRejectsFilter: Bool {
        librarySession.isInRejectsFilter()
    }

    public var selectedRejectsForTrash: [PhotoRecord] {
        guard isInRejectsFilter else { return [] }
        let byPath = Dictionary(uniqueKeysWithValues: filteredPhotos.map { ($0.filePath, $0) })
        return librarySession.selectedRejectPaths().compactMap { byPath[$0] }
    }

    public var canTrashSelectedRejects: Bool {
        librarySession.canTrashSelectedRejects()
    }

    public var selectedRejectsTotalBytes: UInt64 {
        selectedRejectsForTrash.reduce(0) { sum, photo in
            sum &+ UInt64(max(0, photo.fileSize))
        }
    }

    public func promptTrashSelectedRejects() {
        guard canTrashSelectedRejects else { return }
        cullWorkflow.isRejectTrashConfirmationPresented = true
    }

    @discardableResult
    public func trashSelectedRejects(
        trashHandler: @escaping FileTrashService.TrashItemHandler = FileTrashService.defaultTrashHandler
    ) async -> TrashBatchResult {
        let targets = selectedRejectsForTrash
        guard isInRejectsFilter, !targets.isEmpty else {
            return TrashBatchResult(
                trashedMasterPaths: [],
                reclaimedBytes: 0,
                failedPaths: [],
                errorMessages: []
            )
        }

        let targetPaths = targets.map(\.filePath)
        let result = await Task.detached(priority: .userInitiated) {
            FileTrashService.trashMastersAndSidecars(
                masterPaths: targetPaths,
                trashHandler: trashHandler
            )
        }.value

        if !result.trashedMasterPaths.isEmpty {
            applyTrashedPhotosRemoval(trashedPaths: result.trashedMasterPaths)
        }
        cullWorkflow.isRejectTrashConfirmationPresented = false
        return result
    }

    func applyTrashedPhotosRemoval(trashedPaths: [String]) {
        guard !trashedPaths.isEmpty else { return }
        _ = db?.deletePhotos(filePaths: trashedPaths)

        let trashedSet = Set(trashedPaths)
        _ = librarySession.removeTrashedPaths(paths: trashedPaths)
        photos.removeAll { trashedSet.contains($0.filePath) }
        let visiblePaths = Set(filteredPhotos.map(\.filePath))
        selectedPhotoPaths.subtract(trashedSet)
        selectedPhotoPaths.formIntersection(visiblePaths)
        if selectedPhotoPaths.isEmpty {
            isBulkSelectionMode = false
        }

        for path in trashedPaths {
            ThumbnailCache.shared.removeImage(for: path)
        }

        if let current = selectedPhoto, trashedSet.contains(current.filePath) {
            if let next = filteredPhotos.first {
                selectedPhoto = next
                if !isInRejectsFilter && selectedPhotoPaths.isEmpty && !isBulkSelectionMode {
                    selectedPhotoPaths = [next.filePath]
                }
                loadPreview(for: next)
            } else {
                selectedPhoto = nil
                previewImage = nil
                rawPreviewRecord = nil
                binnedRawRecord = nil
                isIntermediatePreviewActive = false
                currentGainMapRecord = nil
            }
        }
    }

    public func finalizeConsolidatedSourceFolder(
        sourceFolder: String,
        wasWholeFolder: Bool,
        report: ImportReportRecord,
        duplicateTrashResult: TrashBatchResult,
        trashHandler: @escaping FileTrashService.TrashItemHandler = FileTrashService.defaultTrashHandler
    ) async -> ConsolidationFolderOutcome {
        let isActiveSession = currentScope == .session(folderPath: sourceFolder)

        if isActiveSession && !duplicateTrashResult.trashedMasterPaths.isEmpty {
            applyTrashedPhotosRemoval(trashedPaths: duplicateTrashResult.trashedMasterPaths)
        }

        let destinationLib = mainLibraryPath
        let cleanImport = wasWholeFolder && report.errorCount == 0 && duplicateTrashResult.failedPaths.isEmpty
        let trashedPaths = duplicateTrashResult.trashedMasterPaths

        if cleanImport {
            let evaluation = await Task.detached(priority: .userInitiated) {
                FileTrashService.evaluateFolderForTrashAfterConsolidation(
                    folderPath: sourceFolder,
                    destinationFolder: destinationLib
                )
            }.value

            switch evaluation {
            case .safeToTrash:
                if isActiveSession {
                    saveCurrentEdits()
                    checkpointDatabase()
                    activeCatalogTask?.cancel()
                    self.db = nil
                }
                let result = await Task.detached(priority: .userInitiated) {
                    FileTrashService.trashDrainedSourceFolder(
                        at: sourceFolder,
                        destinationFolder: destinationLib,
                        trashHandler: trashHandler
                    )
                }.value
                switch result {
                case .success(.safeToTrash):
                    openedFolders.removeAll { $0 == sourceFolder }
                    preferences.openedFolders = openedFolders
                    if isActiveSession {
                        selectScope(.mainLibrary)
                    }
                    return .trashedFolder
                case .success(let unexpected):
                    await pruneSourceCatalogInBackground(folderPath: sourceFolder, filePaths: trashedPaths)
                    if isActiveSession {
                        openDirectory(at: sourceFolder, isMain: false)
                    }
                    if case .hasRemainingFiles(let count, let sampleNames) = unexpected {
                        return .keptWithRemainingFiles(count: count, sampleNames: sampleNames)
                    }
                    return .keptPartialOrErrors
                case .failure(let error):
                    await pruneSourceCatalogInBackground(folderPath: sourceFolder, filePaths: trashedPaths)
                    if isActiveSession {
                        openDirectory(at: sourceFolder, isMain: false)
                    }
                    return .trashFailed(error.localizedDescription)
                }

            case .hasRemainingFiles(let count, let sampleNames):
                await pruneSourceCatalogInBackground(folderPath: sourceFolder, filePaths: trashedPaths)
                if isActiveSession {
                    openDirectory(at: sourceFolder, isMain: false)
                }
                return .keptWithRemainingFiles(count: count, sampleNames: sampleNames)

            case .unsafeProtectedRoot(let reason):
                await pruneSourceCatalogInBackground(folderPath: sourceFolder, filePaths: trashedPaths)
                if isActiveSession {
                    openDirectory(at: sourceFolder, isMain: false)
                }
                return .keptProtectedRoot(reason: reason)
            }
        } else {
            await pruneSourceCatalogInBackground(folderPath: sourceFolder, filePaths: trashedPaths)
            if isActiveSession {
                openDirectory(at: sourceFolder, isMain: false)
            }
            return .keptPartialOrErrors
        }
    }

    private func pruneSourceCatalogInBackground(folderPath: String, filePaths: [String]) async {
        guard !filePaths.isEmpty else { return }
        await Task.detached(priority: .userInitiated) {
            do {
                _ = try pruneCatalogPaths(folderPath: folderPath, filePaths: filePaths)
            } catch {
                print("Failed to prune consolidated catalog paths in \(folderPath): \(error)")
            }
        }.value
    }
}
