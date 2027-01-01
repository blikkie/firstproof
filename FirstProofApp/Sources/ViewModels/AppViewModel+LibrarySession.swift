import Foundation
import FirstProofBridge

extension AppViewModel {
    func makeLibraryPhotoItem(from record: PhotoRecord) -> LibraryPhotoItem {
        LibraryPhotoItem(
            path: record.filePath,
            fileName: URL(fileURLWithPath: record.filePath).lastPathComponent,
            cameraMake: record.cameraMake,
            cameraModel: record.cameraModel,
            lensModel: record.lensModel,
            focalLength: record.focalLength,
            takenTime: record.takenTime,
            keywords: record.keywords,
            rating: record.rating ?? 0,
            status: record.status,
            hasEdits: record.hasXmp,
            albumMemberships: [],
            isRaw: record.isRaw,
            derivativeStem: nil
        )
    }

    func filterAndSortViaLibrarySession(
        records: [PhotoRecord],
        customOrderPaths: [String]
    ) -> [PhotoRecord] {
        let useCustomSequence = sortOrder == .customSequence && !customOrderPaths.isEmpty
        let customAlbumName = "__active_album__"
        var customRank: [String: UInt32] = [:]
        if useCustomSequence {
            customRank.reserveCapacity(customOrderPaths.count)
            for (idx, path) in customOrderPaths.enumerated() {
                customRank[path] = UInt32((idx + 1) * 1000)
            }
        }

        var byPath: [String: PhotoRecord] = [:]
        byPath.reserveCapacity(records.count)
        var items: [LibraryPhotoItem] = []
        items.reserveCapacity(records.count)
        for record in records {
            byPath[record.filePath] = record
            var item = makeLibraryPhotoItem(from: record)
            if let pos = customRank[record.filePath] {
                item.albumMemberships = [CollectionMembership(albumName: customAlbumName, position: pos)]
            }
            items.append(item)
        }

        if !useCustomSequence {
            _ = librarySession.setScope(scope: .allPhotos)
        }
        _ = librarySession.setPhotos(items: items)
        if useCustomSequence {
            _ = librarySession.setScope(scope: .manualAlbum(name: customAlbumName))
        }
        let effectiveSort: CatalogSortOrder = (sortOrder == .customSequence && !useCustomSequence)
            ? .dateNewest
            : sortOrder
        _ = librarySession.setSortOrder(sortOrder: effectiveSort)
        _ = librarySession.setFilter(
            filter: LibraryFilter(
                minRating: 0,
                exactRating: ratingFilter.map(Int32.init),
                cameraFilter: cameraFilter,
                statusFilter: statusFilter,
                rawOnly: rawOnlyFilter,
                searchQuery: searchQuery,
                hideDerivatives: false
            )
        )
        bumpSelectionRevision()
        return librarySession.visiblePaths().compactMap { byPath[$0] }
    }

    func bumpSelectionRevision() {
        selectionRevision += 1
    }

    func applyCatalogUndoOutcome(
        _ outcome: CatalogUndoOutcomeRecord,
        refreshSmartAlbums: Bool = true,
        bumpHistoryRevision: Bool = true
    ) {
        guard let db else { return }
        if !outcome.ratingUpdates.isEmpty {
            var ratingByPath: [String: Int32?] = [:]
            for update in outcome.ratingUpdates {
                let targetRating: Int32? = update.rating > 0 ? update.rating : nil
                _ = db.updateRatingStatusBatch(
                    filePaths: [update.path],
                    rating: targetRating,
                    updateRating: true,
                    status: nil
                )
                ratingByPath[update.path] = targetRating
                if selectedPhoto?.filePath == update.path {
                    selectedPhoto?.rating = targetRating
                }
            }
            updatePhotosInPlace { record in
                if let next = ratingByPath[record.filePath] {
                    record.rating = next
                }
            }
            for update in outcome.ratingUpdates {
                let targetRating: Int32? = update.rating > 0 ? update.rating : nil
                syncXmp(for: update.path, rating: targetRating, status: nil, edits: nil)
            }
        }
        if !outcome.statusUpdates.isEmpty {
            var statusByPath: [String: String] = [:]
            for update in outcome.statusUpdates {
                _ = db.updateRatingStatusBatch(
                    filePaths: [update.path],
                    rating: nil,
                    updateRating: false,
                    status: update.status
                )
                statusByPath[update.path] = update.status
                if selectedPhoto?.filePath == update.path {
                    selectedPhoto?.status = update.status
                }
            }
            updatePhotosInPlace { record in
                if let next = statusByPath[record.filePath] {
                    record.status = next
                }
            }
            for update in outcome.statusUpdates {
                syncXmp(for: update.path, rating: nil, status: update.status, edits: nil)
            }
        }
        if refreshSmartAlbums {
            refreshSmartAlbumsIfPresent()
        }
        if bumpHistoryRevision {
            libraryHistoryRevision += 1
        }
    }

    static func computeBuiltInSmartAlbums(db: FirstProofDatabase) -> [SmartAlbumRecord] {
        getBuiltinSmartAlbums().map { template in
            SmartAlbumRecord(
                id: template.id,
                name: template.name,
                query: template.query,
                matchCount: db.countSmartAlbumMatches(query: template.query, rawOnly: false),
                createdAt: template.createdAt,
                updatedAt: template.updatedAt
            )
        }
    }

    func refreshBuiltInSmartAlbums() {
        guard let db else {
            builtInSmartAlbums = []
            return
        }
        builtInSmartAlbums = Self.computeBuiltInSmartAlbums(db: db)
    }

    var allSmartAlbumsForDisplay: [SmartAlbumRecord] {
        builtInSmartAlbums + smartAlbums
    }
}
