import Foundation
import FirstProofBridge

extension AppViewModel {
    public func startDngConversionFlow(targetPhoto: PhotoRecord? = nil) {
        if let target = targetPhoto, target.isProprietaryRaw {
            selectedPhoto = target
            _ = librarySession.selectSingle(path: target.filePath)
            bumpSelectionRevision()
        }
        dngWorkflow.present(candidateCount: convertibleRawPhotosSelected.count)
    }

    public func executeBatchDngConversion(deleteOriginal: Bool) {
        let targets = convertibleRawPhotosSelected
        let catalogFolder = currentFolderPath ?? mainLibraryPath
        dngWorkflow.executeBatchConversion(
            targets: targets,
            catalogFolder: catalogFolder,
            deleteOriginal: deleteOriginal
        ) { [weak self] report, deleteOrig in
            self?.reconcileCatalogAfterDngConversion(report: report, deleteOriginal: deleteOrig)
        }
    }

    public func cancelDngBatchConversion() {
        dngWorkflow.cancel()
    }

    private func reconcileCatalogAfterDngConversion(report: DngBatchReportRecord, deleteOriginal: Bool) {
        var pathMapping: [String: String] = [:]
        var sizeBySource: [String: Int64] = [:]
        for item in report.reports {
            pathMapping[item.sourcePath] = item.dngPath
            sizeBySource[item.sourcePath] = Int64(item.dngSizeBytes)
            ThumbnailCache.shared.removeImage(for: item.sourcePath)
            ThumbnailCache.shared.removeImage(for: item.dngPath)
            NotificationCenter.default.post(name: .thumbnailDidChange, object: item.sourcePath)
            NotificationCenter.default.post(name: .thumbnailDidChange, object: item.dngPath)
        }

        let previousSelection = selectedPhotoPaths
        let now = Int64(Date().timeIntervalSince1970)
        if deleteOriginal {
            self.photos = self.photos.map { photo in
                guard let newPath = pathMapping[photo.filePath] else { return photo }
                var updated = photo
                updated.filePath = newPath
                updated.fileName = URL(fileURLWithPath: newPath).lastPathComponent
                updated.fileSize = sizeBySource[photo.filePath] ?? photo.fileSize
                updated.updatedAt = now
                return updated
            }
        } else {
            let existingPaths = Set(self.photos.map(\.filePath))
            var nextPhotos: [PhotoRecord] = []
            nextPhotos.reserveCapacity(self.photos.count + pathMapping.count)
            for photo in self.photos {
                nextPhotos.append(photo)
                if let newPath = pathMapping[photo.filePath], !existingPaths.contains(newPath) {
                    var copy = photo
                    copy.id = 0
                    copy.filePath = newPath
                    copy.fileName = URL(fileURLWithPath: newPath).lastPathComponent
                    copy.fileSize = sizeBySource[photo.filePath] ?? photo.fileSize
                    copy.modifiedTime = now
                    copy.hasXmp = true
                    copy.createdAt = now
                    copy.updatedAt = now
                    nextPhotos.append(copy)
                }
            }
            self.photos = nextPhotos
        }

        if let cur = selectedPhoto,
           let newPath = pathMapping[cur.filePath],
           let updated = photos.first(where: { $0.filePath == newPath }) {
            selectedPhoto = updated
            currentlyLoadedPhotoPath = newPath
        }

        if !previousSelection.isEmpty {
            selectedPhotoPaths = Set(previousSelection.map { pathMapping[$0] ?? $0 })
        } else if let cur = selectedPhoto {
            _ = librarySession.setActivePath(path: cur.filePath)
            bumpSelectionRevision()
        }
    }
}
