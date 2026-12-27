import Foundation
import SwiftUI
import AppKit
import FirstProofBridge

extension AppViewModel {
    // MARK: - Scope Switching
    public func selectScope(_ scope: LibraryScope, preferredPhotoPath: String? = nil, restoreLastAlbum: Bool = false) {
        self.cameraFilter = nil
        let targetRestoreAlbum = restoreLastAlbum ? lastActiveAlbum(for: scope) : nil
        let targetRestoreSmartAlbum = restoreLastAlbum ? lastActiveSmartAlbum(for: scope) : nil
        if !restoreLastAlbum {
            saveLastActiveAlbum(for: scope, albumName: nil)
            saveLastActiveSmartAlbum(for: scope, smartAlbumName: nil)
        }
        if scope == currentScope && db != nil && preferredPhotoPath == nil && !photos.isEmpty && !restoreLastAlbum {
            if self.activeAlbumId != nil {
                self.selectAlbum(nil)
            }
            if self.activeSmartAlbumId != nil {
                self.selectSmartAlbum(nil)
            }
            return
        }
        if self.activeAlbumId != nil {
            self.activeAlbumId = nil
            self.activeAlbumPhotoOrder = []
            self.sortOrder = self.nonAlbumSortOrder
        }
        if self.activeSmartAlbumId != nil {
            self.activeSmartAlbumId = nil
            self.activeSmartAlbumPhotoPaths = []
        }
        self.currentScope = scope
        switch scope {
        case .mainLibrary:
            preferences.lastSelectedScope = "main_library"
            openDirectory(
                at: mainLibraryPath,
                isMain: true,
                preferredPhotoPath: preferredPhotoPath,
                restoreAlbumName: targetRestoreAlbum,
                restoreSmartAlbumName: targetRestoreSmartAlbum
            )
        case .session(let folderPath):
            preferences.lastSelectedScope = folderPath
            openDirectory(
                at: folderPath,
                isMain: false,
                preferredPhotoPath: preferredPhotoPath,
                restoreAlbumName: targetRestoreAlbum,
                restoreSmartAlbumName: targetRestoreSmartAlbum
            )
        }
    }
    
    // MARK: - Multi-Folder Workspace Management
    public func addFolder(at folderPath: String) {
        if !openedFolders.contains(folderPath) {
            openedFolders.append(folderPath)
            preferences.openedFolders = openedFolders
        }
        selectScope(.session(folderPath: folderPath))
    }
    
    @MainActor
    public func promptOpenFolder() {
        let panel = NSOpenPanel()
        panel.allowsMultipleSelection = false
        panel.canChooseDirectories = true
        panel.canChooseFiles = false
        panel.prompt = "Open Session"
        
        if panel.runModal() == .OK, let url = panel.url {
            addFolder(at: url.path)
        }
    }
    
    public func removeFolder(at folderPath: String) {
        openedFolders.removeAll { $0 == folderPath }
        preferences.openedFolders = openedFolders
        
        if case .session(let path) = currentScope, path == folderPath {
            if let next = openedFolders.first(where: { FileManager.default.fileExists(atPath: $0) }) {
                selectScope(.session(folderPath: next))
            } else {
                selectScope(.mainLibrary)
            }
        }
    }
    
    @discardableResult
    public func handleDroppedURLs(_ urls: [URL]) -> Bool {
        guard !urls.isEmpty else { return false }
        
        // Grab application and window focus immediately when receiving a drop from Finder
        DispatchQueue.main.async {
            NSApplication.shared.activate(ignoringOtherApps: true)
            if let window = NSApplication.shared.windows.first(where: { $0.canBecomeKey && $0.isVisible }) {
                window.makeKeyAndOrderFront(nil)
            }
        }
        
        let directories = urls.filter { url in
            var isDir: ObjCBool = false
            return FileManager.default.fileExists(atPath: url.path, isDirectory: &isDir) && isDir.boolValue
        }
        
        if !directories.isEmpty {
            for dir in directories {
                addFolder(at: dir.path)
            }
            return true
        }
        
        let supportedExtensions: Set<String> = [
            "cr2", "cr3", "nef", "arw", "dng", "orf", "rw2", "raf", "pef", "raw",
            "jpg", "jpeg", "png", "heic", "tiff", "tif"
        ]
        let imageFiles = urls.filter { url in
            supportedExtensions.contains(url.pathExtension.lowercased())
        }
        
        if !imageFiles.isEmpty {
            let parentDir = imageFiles.first?.deletingLastPathComponent().path
            promptImport(from: parentDir, selectedPaths: imageFiles.map(\.path))
            return true
        }
        
        return false
    }
    
    // MARK: - Last Active Image Tracking Per Library
    public func saveLastActivePhoto(for scope: LibraryScope, path: String) {
        preferences.setLastActivePhoto(scopeKey: scopeKey(for: scope), path: path)
    }
    
    public func lastActivePhoto(for scope: LibraryScope) -> String? {
        preferences.lastActivePhoto(scopeKey: scopeKey(for: scope))
    }
    
    public func saveLastActiveAlbum(for scope: LibraryScope, albumName: String?) {
        preferences.setLastActiveAlbum(scopeKey: scopeKey(for: scope), albumName: albumName)
    }

    public func lastActiveAlbum(for scope: LibraryScope) -> String? {
        preferences.lastActiveAlbum(scopeKey: scopeKey(for: scope))
    }

    public func saveLastActiveSmartAlbum(for scope: LibraryScope, smartAlbumName: String?) {
        preferences.setLastActiveSmartAlbum(scopeKey: scopeKey(for: scope), smartAlbumName: smartAlbumName)
    }

    public func lastActiveSmartAlbum(for scope: LibraryScope) -> String? {
        preferences.lastActiveSmartAlbum(scopeKey: scopeKey(for: scope))
    }

    func scopeKey(for scope: LibraryScope) -> String {
        switch scope {
        case .mainLibrary:
            return "main_library"
        case .session(let folderPath):
            return folderPath
        }
    }
    
    // MARK: - Directory Indexing & Loading
    public func openDirectory(
        at folderPath: String,
        isMain: Bool = false,
        preferredPhotoPath: String? = nil,
        restoreAlbumName: String? = nil,
        restoreSmartAlbumName: String? = nil
    ) {
        if !isMain {
            preferences.lastOpenedDirectory = folderPath
        }
        self.currentFolderPath = folderPath
        self.isExternalVolume = folderPath.hasPrefix("/Volumes/") && !folderPath.hasPrefix("/Volumes/Macintosh HD")
        self.hideDerivativeClones = isOriginalsOnly(for: folderPath)
        
        // Graceful handling of disconnected/unmounted external drives:
        guard FileManager.default.fileExists(atPath: folderPath) else {
            self.photos = []
            self.selectedPhoto = nil
            self.previewImage = nil
            self.isScanning = false
            self.scanningStatusMessage = "Storage device is not mounted"
            return
        }
        
        self.activeScanGeneration &+= 1
        let scanGeneration = self.activeScanGeneration
        self.isScanning = true
        self.scanningStatusMessage = "Scanning \(isMain ? "Main Library" : URL(fileURLWithPath: folderPath).lastPathComponent)..."
        self.indexingProgressCompleted = 0
        self.indexingProgressTotal = 0
        self.indexingPhase = "Scanning folder..."
        self.lastIncrementalRefreshTime = 0
        self.isIncrementalRefreshRunning = false
        
        // Save any pending edits and cleanly checkpoint current catalog before changing directory
        saveCurrentEdits()
        checkpointDatabase()
        self.currentlyLoadedPhotoPath = nil

        // Reset state for new scope
        LookaheadPreloadService.shared.cancelPendingPreloads()
        PreviewRingBuffer.shared.clear()
        librarySession.clearCatalogUndo()
        libraryHistoryRevision += 1
        self.photos = []
        self.selectedPhoto = nil
        self.previewImage = nil
        self.rawPreviewRecord = nil
        self.binnedRawRecord = nil
        self.isIntermediatePreviewActive = false
        
        let catalogPath = resolveCatalogPath(folderPath: folderPath, portable: self.isExternalVolume)
        let t0 = CFAbsoluteTimeGetCurrent()
        
        activeCatalogTask?.cancel()
        activeCatalogTask = Task { [weak self] in
            guard let self = self else { return }
            do {
                let (database, cachedPhotos, cachedAlbums, cachedSmartAlbums) = try await Task.detached(priority: .userInitiated) { () throws -> (FirstProofDatabase, [PhotoRecord], [AlbumRecord], [SmartAlbumRecord]) in
                    let db = try FirstProofDatabase.open(dbPath: catalogPath)
                    let cached = db.getAllPhotos()
                    let albums = db.listAlbums()
                    let smartAlbums = db.listSmartAlbums()
                    return (db, cached, albums, smartAlbums)
                }.value
                
                guard !Task.isCancelled else { return }
                self.db = database
                self.albums = cachedAlbums
                self.smartAlbums = cachedSmartAlbums
                self.builtInSmartAlbums = Self.computeBuiltInSmartAlbums(db: database)
                let tCached = CFAbsoluteTimeGetCurrent()
                print("⚡ [PERF] Cached photos loaded: \(cachedPhotos.count) photos in \(String(format: "%.1f", (tCached - t0) * 1000.0)) ms")
                
                if !cachedPhotos.isEmpty {
                    self.photos = cachedPhotos
                    if self.activeAlbumId == nil,
                       let targetAlbumName = restoreAlbumName,
                       let matchedAlbum = cachedAlbums.first(where: { $0.name.caseInsensitiveCompare(targetAlbumName) == .orderedSame }) {
                        self.selectAlbum(matchedAlbum.id)
                    } else if self.activeAlbumId == nil && self.activeSmartAlbumId == nil,
                              let targetSmartName = restoreSmartAlbumName,
                              let matchedSmart = self.allSmartAlbumsForDisplay.first(where: { $0.name.caseInsensitiveCompare(targetSmartName) == .orderedSame }) {
                        self.selectSmartAlbum(matchedSmart.id)
                    }
                    let selectionPool = (self.activeAlbumId != nil || self.activeSmartAlbumId != nil) ? self.filteredPhotos : cachedPhotos
                    if let target = preferredPhotoPath,
                       let match = selectionPool.first(where: { $0.filePath == target || URL(fileURLWithPath: $0.filePath).lastPathComponent == target }) {
                        self.selectPhoto(match)
                    } else if self.selectedPhoto == nil {
                        if let savedPath = self.lastActivePhoto(for: self.currentScope),
                           let saved = selectionPool.first(where: { $0.filePath == savedPath }) {
                            self.selectPhoto(saved)
                        } else if let first = selectionPool.first {
                            self.selectPhoto(first)
                        }
                    }
                }
                
                // 2. Background Batched Directory Indexer
                guard !Task.isCancelled else { return }
                let tracker = makeIndexProgressTracker(database: database, scanGeneration: scanGeneration)
                let (count, finalPhotos, finalAlbums, finalSmartAlbums) = await Task.detached(priority: .userInitiated) { () -> (UInt32, [PhotoRecord], [AlbumRecord], [SmartAlbumRecord]) in
                    let indexedCount = database.indexFolderWithProgress(folderPath: folderPath, progress: tracker)
                    let all = database.getAllPhotos()
                    let albums = database.listAlbums()
                    let smartAlbums = database.listSmartAlbums()
                    return (indexedCount, all, albums, smartAlbums)
                }.value
                
                guard !Task.isCancelled else { return }
                let tIndexed = CFAbsoluteTimeGetCurrent()
                print("📦 [PERF] Indexing complete: \(count) files in \(String(format: "%.1f", (tIndexed - tCached) * 1000.0)) ms")
                
                // 3. Publish Final Indexed Photos, Albums & Smart Albums
                self.albums = finalAlbums
                self.smartAlbums = finalSmartAlbums
                self.builtInSmartAlbums = Self.computeBuiltInSmartAlbums(db: database)
                if let activeId = self.activeAlbumId {
                    if let activeExists = finalAlbums.first(where: { $0.id == activeId }) {
                        let order = await Task.detached(priority: .userInitiated) {
                            database.getAlbumPhotoPaths(albumId: activeExists.id)
                        }.value
                        self.activeAlbumPhotoOrder = order
                    } else {
                        self.activeAlbumId = nil
                        self.activeAlbumPhotoOrder = []
                    }
                }
                if let activeSmartId = self.activeSmartAlbumId {
                    if let activeSmart = self.allSmartAlbumsForDisplay.first(where: { $0.id == activeSmartId }) {
                        let matchedPaths = await Task.detached(priority: .userInitiated) {
                            Set(database.querySmartAlbum(query: activeSmart.query, rawOnly: false, sortOrder: .dateNewest).map(\.filePath))
                        }.value
                        self.activeSmartAlbumPhotoPaths = matchedPaths
                    } else {
                        self.activeSmartAlbumId = nil
                        self.activeSmartAlbumPhotoPaths = []
                    }
                }
                self.photos = finalPhotos
                if self.activeAlbumId == nil && self.activeSmartAlbumId == nil {
                    if restoreAlbumName != nil,
                       let targetAlbumName = self.lastActiveAlbum(for: self.currentScope),
                       let matchedAlbum = finalAlbums.first(where: { $0.name.caseInsensitiveCompare(targetAlbumName) == .orderedSame }) {
                        self.selectAlbum(matchedAlbum.id)
                    } else if restoreSmartAlbumName != nil,
                              let targetSmartName = self.lastActiveSmartAlbum(for: self.currentScope),
                              let matchedSmart = self.allSmartAlbumsForDisplay.first(where: { $0.name.caseInsensitiveCompare(targetSmartName) == .orderedSame }) {
                        self.selectSmartAlbum(matchedSmart.id)
                    }
                }
                self.isScanning = false
                self.scanningStatusMessage = nil
                self.indexingProgressCompleted = 0
                self.indexingProgressTotal = 0
                self.indexingPhase = ""
                let finalPool = (self.activeAlbumId != nil || self.activeSmartAlbumId != nil) ? self.filteredPhotos : finalPhotos
                if let target = preferredPhotoPath,
                   let match = finalPool.first(where: { $0.filePath == target || URL(fileURLWithPath: $0.filePath).lastPathComponent == target }) {
                    self.selectPhoto(match)
                } else if self.selectedPhoto == nil || !finalPool.contains(where: { $0.filePath == self.selectedPhoto?.filePath }) {
                    if let savedPath = self.lastActivePhoto(for: self.currentScope),
                       let saved = finalPool.first(where: { $0.filePath == savedPath }) {
                        self.selectPhoto(saved)
                    } else if let first = finalPool.first {
                        self.selectPhoto(first)
                    }
                }
            } catch {
                guard !Task.isCancelled else { return }
                print("Failed to open database at \(catalogPath): \(error)")
                // Self-healing fallback: if opening failed, clean corrupt catalog and retry once
                try? FileManager.default.removeItem(atPath: catalogPath)
                try? FileManager.default.removeItem(atPath: "\(catalogPath)-wal")
                try? FileManager.default.removeItem(atPath: "\(catalogPath)-shm")
                do {
                    let retryDb = try FirstProofDatabase.open(dbPath: catalogPath)
                    self.db = retryDb
                    let retryTracker = makeIndexProgressTracker(database: retryDb, scanGeneration: scanGeneration)
                    let (freshPhotos, freshAlbums) = await Task.detached(priority: .userInitiated) { () -> ([PhotoRecord], [AlbumRecord]) in
                        _ = retryDb.indexFolderWithProgress(folderPath: folderPath, progress: retryTracker)
                        return (retryDb.getAllPhotos(), retryDb.listAlbums())
                    }.value
                    guard !Task.isCancelled else { return }
                    self.albums = freshAlbums
                    self.photos = freshPhotos
                    self.isScanning = false
                    self.scanningStatusMessage = nil
                    self.indexingProgressCompleted = 0
                    self.indexingProgressTotal = 0
                    self.indexingPhase = ""
                    if let first = freshPhotos.first {
                        self.selectPhoto(first)
                    }
                    return
                } catch {
                    print("Failed to recreate database at \(catalogPath): \(error)")
                }
                self.photos = []
                self.isScanning = false
                self.scanningStatusMessage = nil
                self.indexingProgressCompleted = 0
                self.indexingProgressTotal = 0
                self.indexingPhase = ""
            }
        }
    }
    
    // MARK: - Portable Package Export
    public func exportSelectedAsPackage(
        destinationFolder: String,
        moveFiles: Bool,
        openAfter: Bool,
        completion: @escaping (ExportPackageReport?) -> Void
    ) {
        var resolvedTargets = Array(selectedPhotoPaths)
        if resolvedTargets.isEmpty, let single = selectedPhoto?.filePath {
            resolvedTargets = [single]
        }
        guard !resolvedTargets.isEmpty else {
            completion(nil)
            return
        }
        let targets = resolvedTargets
        
        Task { [weak self] in
            guard let self = self else { return }
            do {
                let report = try await Task.detached(priority: .userInitiated) {
                    let thumbSnapshots = ThumbnailCache.shared.snapshotRefinedThumbnails(for: targets)
                    let rep = try exportPortablePackage(
                        sourcePhotoPaths: targets, destinationFolder: destinationFolder, moveFiles: moveFiles
                    )
                    ThumbnailCache.shared.migrateRenderedThumbnails(pairs: rep.transferredPhotos, preCaptured: thumbSnapshots)
                    return rep
                }.value
                if moveFiles {
                    let movedSet = Set(targets)
                    self.photos.removeAll { movedSet.contains($0.filePath) }
                    self.selectedPhotoPaths.subtract(movedSet)
                    if let current = self.selectedPhoto, movedSet.contains(current.filePath) {
                        self.selectedPhoto = self.photos.first
                        if let first = self.photos.first {
                            self.loadPreview(for: first)
                        } else {
                            self.previewImage = nil
                        }
                    }
                }
                if openAfter {
                    self.addFolder(at: destinationFolder)
                }
                completion(report)
            } catch {
                print("Failed to export portable package: \(error)")
                completion(nil)
            }
        }
    }
    
    // MARK: - Filtered Photo List & Cache Management
    public func rebuildOriginalPhotosCache() {
        self.sidebarFilterCounts = SidebarFilterCounts.from(
            computeSidebarCounts(items: photos.map(makeLibraryPhotoItem))
        )
        if hideDerivativeClones {
            self.cachedOriginalPhotos = filterDerivativeClones(photos: photos)
        } else {
            self.cachedOriginalPhotos = photos
        }
        refreshCameraCounts()
        applyDisplayFilters()
    }

    internal func updatePhotosInPlace(_ mutate: (inout PhotoRecord) -> Void) {
        var nextPhotos = photos
        for i in nextPhotos.indices {
            mutate(&nextPhotos[i])
        }
        isMutatingPhotosInPlace = true
        self.photos = nextPhotos
        isMutatingPhotosInPlace = false

        var nextOriginals = cachedOriginalPhotos
        for i in nextOriginals.indices {
            mutate(&nextOriginals[i])
        }
        self.cachedOriginalPhotos = nextOriginals
        self.sidebarFilterCounts = SidebarFilterCounts.from(
            computeSidebarCounts(items: nextPhotos.map(makeLibraryPhotoItem))
        )
        applyDisplayFilters()
    }

    private var scopeBasePhotos: [PhotoRecord] {
        if activeAlbumId != nil {
            let memberSet = Set(activeAlbumPhotoOrder)
            return cachedOriginalPhotos.filter { memberSet.contains($0.filePath) }
        }
        if activeSmartAlbumId != nil {
            return cachedOriginalPhotos.filter { activeSmartAlbumPhotoPaths.contains($0.filePath) }
        }
        return cachedOriginalPhotos
    }

    public func refreshCameraCounts() {
        self.cameraCounts = computeCameraCounts(photos: scopeBasePhotos, rawOnly: rawOnlyFilter)
    }

    public func applyDisplayFilters() {
        self.filteredPhotos = filterAndSortViaLibrarySession(
            records: scopeBasePhotos,
            customOrderPaths: activeAlbumPhotoOrder
        )
    }

    // MARK: - Manual Albums & Custom Print Sequencing (Story 5.3.2)
    public func openAlbum(_ albumId: Int64?) {
        clearAllFilters(reapplyDisplay: false)
        selectAlbum(albumId)
    }

    public func selectAlbum(_ albumId: Int64?) {
        if let albumId {
            activeSmartAlbumId = nil
            activeSmartAlbumPhotoPaths = []
            saveLastActiveSmartAlbum(for: currentScope, smartAlbumName: nil)
            if activeAlbumId == nil && sortOrder != .customSequence {
                nonAlbumSortOrder = sortOrder
            }
            activeAlbumId = albumId
            if let db {
                activeAlbumPhotoOrder = db.getAlbumPhotoPaths(albumId: albumId)
            } else {
                activeAlbumPhotoOrder = []
            }
            sortOrder = .customSequence
            if let album = albums.first(where: { $0.id == albumId }) {
                saveLastActiveAlbum(for: currentScope, albumName: album.name)
            }
        } else {
            activeAlbumId = nil
            activeAlbumPhotoOrder = []
            if sortOrder == .customSequence {
                sortOrder = nonAlbumSortOrder
            }
            saveLastActiveAlbum(for: currentScope, albumName: nil)
        }
        refreshCameraCounts()
        applyDisplayFilters()
        reconcileSelectionAfterFilterChange()
    }

    // MARK: - Dynamic Smart Albums (Story 5.3.3)
    public func openSmartAlbum(_ smartAlbumId: Int64?) {
        clearAllFilters(reapplyDisplay: false)
        selectSmartAlbum(smartAlbumId)
    }

    public func selectSmartAlbum(_ smartAlbumId: Int64?) {
        if let smartAlbumId {
            activeAlbumId = nil
            activeAlbumPhotoOrder = []
            saveLastActiveAlbum(for: currentScope, albumName: nil)
            if sortOrder == .customSequence {
                sortOrder = nonAlbumSortOrder
            }
            activeSmartAlbumId = smartAlbumId
            if let db, let smart = allSmartAlbumsForDisplay.first(where: { $0.id == smartAlbumId }) {
                let matched = db.querySmartAlbum(query: smart.query, rawOnly: false, sortOrder: sortOrder)
                activeSmartAlbumPhotoPaths = Set(matched.map(\.filePath))
                saveLastActiveSmartAlbum(for: currentScope, smartAlbumName: smart.name)
            } else {
                activeSmartAlbumPhotoPaths = []
            }
        } else {
            activeSmartAlbumId = nil
            activeSmartAlbumPhotoPaths = []
            saveLastActiveSmartAlbum(for: currentScope, smartAlbumName: nil)
        }
        refreshCameraCounts()
        applyDisplayFilters()
        reconcileSelectionAfterFilterChange()
    }

    public func presentNewSmartAlbumSheet() {
        editingSmartAlbum = nil
        isSmartAlbumEditorPresented = true
    }

    public func presentEditSmartAlbumSheet(_ smartAlbum: SmartAlbumRecord) {
        guard smartAlbum.id >= 0 else { return }
        editingSmartAlbum = smartAlbum
        isSmartAlbumEditorPresented = true
    }

    @discardableResult
    public func saveSmartAlbum(id: Int64?, name: String, query: SmartAlbumQuery) -> SmartAlbumRecord? {
        guard let db else { return nil }
        do {
            let saved = try db.saveSmartAlbum(id: id, name: name, query: query)
            self.smartAlbums = db.listSmartAlbums()
            if self.activeSmartAlbumId == saved.id {
                let matched = db.querySmartAlbum(query: saved.query, rawOnly: false, sortOrder: sortOrder)
                self.activeSmartAlbumPhotoPaths = Set(matched.map(\.filePath))
                self.saveLastActiveSmartAlbum(for: self.currentScope, smartAlbumName: saved.name)
                self.refreshCameraCounts()
                self.applyDisplayFilters()
                self.reconcileSelectionAfterFilterChange()
            }
            return self.smartAlbums.first(where: { $0.id == saved.id }) ?? saved
        } catch {
            print("Failed to save smart album '\(name)': \(error)")
            return nil
        }
    }

    @discardableResult
    public func duplicateSmartAlbum(_ smartAlbum: SmartAlbumRecord) -> SmartAlbumRecord? {
        guard db != nil else { return nil }
        let existingNames = Set(smartAlbums.map { $0.name.lowercased() })
        var candidate = "\(smartAlbum.name) Copy"
        var suffix = 2
        while existingNames.contains(candidate.lowercased()) {
            candidate = "\(smartAlbum.name) Copy \(suffix)"
            suffix += 1
        }
        return saveSmartAlbum(id: nil, name: candidate, query: smartAlbum.query)
    }

    public func deleteSmartAlbum(id: Int64) {
        guard id >= 0, let db else { return }
        if activeSmartAlbumId == id {
            selectSmartAlbum(nil)
        }
        enqueueAlbumPersistence(errorPrefix: "Failed to delete smart album \(id)") {
            try db.deleteSmartAlbum(smartAlbumId: id)
        } onSuccessMain: { vm, _ in
            vm.smartAlbums = db.listSmartAlbums()
        }
    }

    public func refreshSmartAlbums() {
        guard let db else { return }
        let listed = db.listSmartAlbums()
        self.smartAlbums = listed
        self.builtInSmartAlbums = Self.computeBuiltInSmartAlbums(db: db)
        if let activeId = self.activeSmartAlbumId {
            if let smart = allSmartAlbumsForDisplay.first(where: { $0.id == activeId }) {
                let matched = db.querySmartAlbum(query: smart.query, rawOnly: false, sortOrder: sortOrder)
                self.activeSmartAlbumPhotoPaths = Set(matched.map(\.filePath))
                self.refreshCameraCounts()
                self.applyDisplayFilters()
                self.reconcileSelectionAfterFilterChange()
            } else {
                self.selectSmartAlbum(nil)
            }
        }
    }

    internal func refreshSmartAlbumsIfPresent() {
        guard !smartAlbums.isEmpty || !builtInSmartAlbums.isEmpty || activeSmartAlbumId != nil else { return }
        refreshSmartAlbums()
    }

    public func countSmartAlbumMatches(query: SmartAlbumQuery) -> UInt32 {
        guard let db else { return 0 }
        return db.countSmartAlbumMatches(query: query, rawOnly: false)
    }

    public struct CatalogKeywordSuggestion: Equatable, Hashable, Sendable {
        public let keyword: String
        public let count: Int
    }

    public func availableCameraModels() -> [String] {
        computeCameraCounts(photos: photos, rawOnly: false).map(\.cameraName)
    }

    public func availableLensModels() -> [String] {
        if let db {
            return db.getDistinctLenses()
        }
        let lenses = Set(photos.compactMap { $0.lensModel?.trimmingCharacters(in: .whitespacesAndNewlines) }.filter { !$0.isEmpty })
        return lenses.sorted { $0.localizedCaseInsensitiveCompare($1) == .orderedAscending }
    }

    public func availableKeywordSuggestions(from sourcePhotos: [PhotoRecord]? = nil) -> [CatalogKeywordSuggestion] {
        let records = sourcePhotos ?? photos
        var countsByKey: [String: Int] = [:]
        var displayVariantsByKey: [String: [String: Int]] = [:]

        for photo in records {
            guard let raw = photo.keywords, !raw.isEmpty else { continue }
            var seenInPhoto = Set<String>()
            for segment in raw.split(separator: ",") {
                let trimmed = segment.trimmingCharacters(in: .whitespacesAndNewlines)
                guard !trimmed.isEmpty else { continue }
                let key = trimmed.lowercased()
                displayVariantsByKey[key, default: [:]][trimmed, default: 0] += 1
                if seenInPhoto.insert(key).inserted {
                    countsByKey[key, default: 0] += 1
                }
            }
        }

        return countsByKey.compactMap { key, count in
            guard let variants = displayVariantsByKey[key],
                  let preferred = variants.max(by: { lhs, rhs in
                      if lhs.value != rhs.value {
                          return lhs.value < rhs.value
                      }
                      return lhs.key > rhs.key
                  })?.key
            else {
                return nil
            }
            return CatalogKeywordSuggestion(keyword: preferred, count: count)
        }
        .sorted { lhs, rhs in
            if lhs.count != rhs.count {
                return lhs.count > rhs.count
            }
            return lhs.keyword.localizedCaseInsensitiveCompare(rhs.keyword) == .orderedAscending
        }
    }

    public func availableRuleSuggestions(
        matching query: SmartAlbumQuery
    ) -> (cameras: [String], lenses: [String], keywords: [CatalogKeywordSuggestion]) {
        guard let db, !query.rules.isEmpty else {
            return (availableCameraModels(), availableLensModels(), availableKeywordSuggestions())
        }
        let matched = db.querySmartAlbum(query: query, rawOnly: false, sortOrder: .dateNewest)
        let cameras = computeCameraCounts(photos: matched, rawOnly: false).map(\.cameraName)
        let lenses = Set(
            matched
                .compactMap { $0.lensModel?.trimmingCharacters(in: .whitespacesAndNewlines) }
                .filter { !$0.isEmpty }
        )
        .sorted { $0.localizedCaseInsensitiveCompare($1) == .orderedAscending }
        let keywords = availableKeywordSuggestions(from: matched)
        return (cameras, lenses, keywords)
    }

    public func presentNewAlbumSheet(initialPhotoPaths: [String] = []) {
        editingAlbum = nil
        pendingNewAlbumPhotoPaths = initialPhotoPaths
        isAlbumEditorPresented = true
    }

    public func presentEditAlbumSheet(_ album: AlbumRecord) {
        editingAlbum = album
        pendingNewAlbumPhotoPaths = []
        isAlbumEditorPresented = true
    }

    @discardableResult
    public func createAlbum(
        name: String,
        description: String? = nil,
        initialPhotoPaths: [String] = []
    ) -> AlbumRecord? {
        guard let db else { return nil }
        do {
            let created = try db.createAlbum(name: name, description: description)
            if !initialPhotoPaths.isEmpty {
                _ = try db.addPhotosToAlbum(albumId: created.id, filePaths: initialPhotoPaths)
            }
            self.albums = db.listAlbums()
            return self.albums.first(where: { $0.id == created.id }) ?? created
        } catch {
            print("Failed to create album '\(name)': \(error)")
            return nil
        }
    }

    private func enqueueAlbumPersistence<Result: Sendable>(
        errorPrefix: String,
        priority: TaskPriority = .userInitiated,
        operation: @escaping @Sendable () throws -> Result,
        onSuccessMain: @escaping @MainActor (AppViewModel, Result) -> Void = { _, _ in }
    ) {
        let previousTask = albumPersistenceTask
        albumPersistenceGeneration &+= 1
        let generation = albumPersistenceGeneration
        albumPersistenceTask = Task { [weak self] in
            _ = await previousTask?.value
            guard let self else { return }
            do {
                let result = try await Task.detached(priority: priority) {
                    try operation()
                }.value
                onSuccessMain(self, result)
            } catch {
                print("\(errorPrefix): \(error)")
            }
            if self.albumPersistenceGeneration == generation {
                self.albumPersistenceTask = nil
            }
        }
    }

    public func awaitPendingAlbumPersistence() async {
        while let current = albumPersistenceTask {
            await current.value
        }
    }

    public func updateAlbum(id: Int64, name: String, description: String?) {
        guard let db else { return }
        enqueueAlbumPersistence(errorPrefix: "Failed to update album \(id)") {
            _ = try db.updateAlbum(albumId: id, name: name, description: description)
        } onSuccessMain: { vm, _ in
            vm.albums = db.listAlbums()
            if vm.activeAlbumId == id, let updated = vm.albums.first(where: { $0.id == id }) {
                vm.saveLastActiveAlbum(for: vm.currentScope, albumName: updated.name)
            }
            vm.refreshSmartAlbums()
        }
    }

    public func deleteAlbum(id: Int64) {
        guard let db else { return }
        if activeAlbumId == id {
            selectAlbum(nil)
        }
        enqueueAlbumPersistence(errorPrefix: "Failed to delete album \(id)") {
            try db.deleteAlbum(albumId: id)
        } onSuccessMain: { vm, _ in
            vm.albums = db.listAlbums()
            vm.refreshSmartAlbums()
        }
    }

    public func addPhotosToAlbum(albumId: Int64, filePaths: [String]) {
        guard let db, !filePaths.isEmpty else { return }
        enqueueAlbumPersistence(errorPrefix: "Failed to add photos to album \(albumId)") {
            _ = try db.addPhotosToAlbum(albumId: albumId, filePaths: filePaths)
        } onSuccessMain: { vm, _ in
            vm.albums = db.listAlbums()
            if vm.activeAlbumId == albumId {
                vm.activeAlbumPhotoOrder = db.getAlbumPhotoPaths(albumId: albumId)
                vm.refreshCameraCounts()
                vm.applyDisplayFilters()
            }
            vm.refreshSmartAlbums()
        }
    }

    public func removePhotosFromAlbum(albumId: Int64, filePaths: [String]) {
        guard let db, !filePaths.isEmpty else { return }
        enqueueAlbumPersistence(errorPrefix: "Failed to remove photos from album \(albumId)") {
            _ = try db.removePhotosFromAlbum(albumId: albumId, filePaths: filePaths)
        } onSuccessMain: { vm, _ in
            vm.albums = db.listAlbums()
            if vm.activeAlbumId == albumId {
                vm.activeAlbumPhotoOrder = db.getAlbumPhotoPaths(albumId: albumId)
                vm.refreshCameraCounts()
                vm.applyDisplayFilters()
                vm.reconcileSelectionAfterFilterChange()
            }
            vm.refreshSmartAlbums()
        }
    }

    public func reorderActiveAlbum(movingPaths: [String], toInsertionIndex insertionIndex: Int) {
        guard canReorderActiveAlbum,
              let albumId = activeAlbumId,
              let db,
              !movingPaths.isEmpty else { return }

        let updatedOrder = reorderSequencePaths(
            currentOrder: activeAlbumPhotoOrder,
            movingPaths: movingPaths,
            insertionIndex: UInt32(max(0, insertionIndex))
        )
        guard updatedOrder != activeAlbumPhotoOrder else { return }

        // Optimistic UI update for 60 FPS drop responsiveness
        self.activeAlbumPhotoOrder = updatedOrder
        self.applyDisplayFilters()

        enqueueAlbumPersistence(
            errorPrefix: "Failed to persist album reorder",
            priority: .utility
        ) {
            try db.reorderAlbumPhotos(albumId: albumId, orderedFilePaths: updatedOrder)
        } onSuccessMain: { vm, _ in
            vm.albums = db.listAlbums()
        }
    }

    public func requestResetAlbumSequence(albumId: Int64, albumName: String, to targetSort: CatalogSortOrder) {
        pendingSequenceReset = PendingSequenceReset(
            albumId: albumId,
            albumName: albumName,
            sortOrder: targetSort
        )
    }

    public func resetAlbumSequence(albumId: Int64, to targetSort: CatalogSortOrder) {
        guard let db else { return }
        enqueueAlbumPersistence(errorPrefix: "Failed to reset album sequence") {
            try db.resetAlbumSequence(albumId: albumId, sortOrder: targetSort)
        } onSuccessMain: { vm, reordered in
            vm.albums = db.listAlbums()
            if vm.activeAlbumId == albumId {
                vm.activeAlbumPhotoOrder = reordered.map(\.filePath)
                vm.sortOrder = .customSequence
                vm.applyDisplayFilters()
            }
        }
    }

    public func saveCurrentOrderAsCustomSequence() {
        guard let albumId = activeAlbumId, let db else { return }
        let currentPaths = filteredPhotos.map(\.filePath)
        guard !currentPaths.isEmpty else { return }

        let existingSet = Set(currentPaths)
        let trailing = activeAlbumPhotoOrder.filter { !existingSet.contains($0) }
        let fullOrder = currentPaths + trailing

        self.activeAlbumPhotoOrder = fullOrder
        self.sortOrder = .customSequence

        enqueueAlbumPersistence(
            errorPrefix: "Failed to save custom album sequence",
            priority: .utility
        ) {
            try db.reorderAlbumPhotos(albumId: albumId, orderedFilePaths: fullOrder)
        } onSuccessMain: { vm, _ in
            vm.albums = db.listAlbums()
        }
    }

    public func targetPhotoPaths(for anchorPhoto: PhotoRecord) -> [String] {
        if selectedPhotoPaths.contains(anchorPhoto.filePath) && selectedPhotoPaths.count > 1 {
            return filteredPhotos
                .filter { selectedPhotoPaths.contains($0.filePath) }
                .map(\.filePath)
        }
        return [anchorPhoto.filePath]
    }

    public func clearAllFilters(reapplyDisplay: Bool = true) {
        suppressFilterDidSet = true
        ratingFilter = nil
        statusFilter = nil
        cameraFilter = nil
        searchQuery = ""
        suppressFilterDidSet = false
        if reapplyDisplay {
            applyDisplayFilters()
            reconcileSelectionAfterFilterChange()
        }
    }

    public func reconcileSelectionAfterFilterChange() {
        let visiblePaths = Set(filteredPhotos.map(\.filePath))
        selectedPhotoPaths = selectedPhotoPaths.intersection(visiblePaths)

        guard let current = selectedPhoto else { return }
        if let directMatch = filteredPhotos.first(where: { $0.filePath == current.filePath }) {
            self.selectedPhoto = directMatch
            return
        }

        let targetDir = URL(fileURLWithPath: current.filePath).deletingLastPathComponent().path
        let targetStem = canonicalNormalizedStem(for: current.filePath)
        if let stemMatch = filteredPhotos.first(where: {
            let dir = URL(fileURLWithPath: $0.filePath).deletingLastPathComponent().path
            let stem = canonicalNormalizedStem(for: $0.filePath)
            return dir == targetDir && stem == targetStem
        }) {
            self.selectPhoto(stemMatch)
        } else if let first = filteredPhotos.first {
            self.selectPhoto(first)
        } else {
            self.selectedPhoto = nil
            self.previewImage = nil
            self.rawPreviewRecord = nil
            self.binnedRawRecord = nil
            self.isIntermediatePreviewActive = false
            self.currentGainMapRecord = nil
        }
    }

    private func makeIndexProgressTracker(
        database: FirstProofDatabase,
        scanGeneration: UInt64
    ) -> IndexProgressTracker {
        IndexProgressTracker { [weak self] completed, total, phase in
            DispatchQueue.main.async {
                guard let self = self,
                      self.activeScanGeneration == scanGeneration,
                      self.isScanning else { return }
                self.indexingProgressCompleted = Int(completed)
                self.indexingProgressTotal = Int(total)
                if !phase.isEmpty {
                    self.indexingPhase = phase
                }
                let now = CFAbsoluteTimeGetCurrent()
                if completed > 0 && completed < total,
                   !self.isIncrementalRefreshRunning,
                   now - self.lastIncrementalRefreshTime >= 0.6 {
                    self.lastIncrementalRefreshTime = now
                    self.isIncrementalRefreshRunning = true
                    Task { [weak self] in
                        guard let self = self else { return }
                        let partialPhotos = await Task.detached(priority: .utility) {
                            database.getAllPhotos()
                        }.value
                        self.isIncrementalRefreshRunning = false
                        guard self.activeScanGeneration == scanGeneration,
                              self.isScanning else { return }
                        self.photos = partialPhotos
                    }
                }
            }
        }
    }

    public func updateFilteredPhotos() {
        rebuildOriginalPhotosCache()
    }

    public func toggleHideDerivativeClones() {
        let currentSelected = selectedPhoto
        hideDerivativeClones.toggle()
        if let folder = currentFolderPath {
            preferences.setOriginalsOnly(hideDerivativeClones, for: folder)
        }
        
        // If currentSelected was a derivative clone that is now hidden,
        // re-anchor selectedPhoto on its corresponding master negative
        if let current = currentSelected {
            if let directMatch = filteredPhotos.first(where: { $0.filePath == current.filePath }) {
                self.selectedPhoto = directMatch
            } else {
                let targetDir = URL(fileURLWithPath: current.filePath).deletingLastPathComponent().path
                let targetStem = canonicalNormalizedStem(for: current.filePath)
                if let match = filteredPhotos.first(where: {
                    let dir = URL(fileURLWithPath: $0.filePath).deletingLastPathComponent().path
                    let stem = canonicalNormalizedStem(for: $0.filePath)
                    return dir == targetDir && stem == targetStem
                }) {
                    self.selectPhoto(match)
                }
            }
        }
    }
    
    // MARK: - In-Place Duplicate Culling Action (Trash Integration)
    public func promptCullDuplicates(for folderPath: String? = nil) {
        cullWorkflow.promptCull(for: folderPath, allPhotos: photos)
    }

    public func performCullDuplicates() {
        cullWorkflow.performCull { [weak self] trashedPaths in
            guard let self else { return }
            _ = self.db?.deletePhotos(filePaths: trashedPaths)

            let trashedSet = Set(trashedPaths)
            self.photos.removeAll { trashedSet.contains($0.filePath) }
            self.selectedPhotoPaths.subtract(trashedSet)
            if let current = self.selectedPhoto, trashedSet.contains(current.filePath) {
                self.selectedPhoto = self.photos.first
                if let first = self.photos.first {
                    self.loadPreview(for: first)
                } else {
                    self.previewImage = nil
                }
            }

            for path in trashedPaths {
                ThumbnailCache.shared.removeImage(for: path)
            }

            self.rebuildOriginalPhotosCache()
        }
    }
}

public func canonicalNormalizedStem(for path: String) -> String {
    normalizeStem(stem: URL(fileURLWithPath: path).deletingPathExtension().lastPathComponent)
}

private final class IndexProgressTracker: IndexProgressCallback, @unchecked Sendable {
    let handler: (UInt32, UInt32, String) -> Void
    init(_ handler: @escaping (UInt32, UInt32, String) -> Void) {
        self.handler = handler
    }
    func onProgress(completed: UInt32, total: UInt32, phase: String) {
        handler(completed, total, phase)
    }
}
