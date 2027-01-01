// SPDX-License-Identifier: MIT
// Copyright 2026 First Proof Developers

import Testing
import Foundation
import FirstProofBridge
@testable import FirstProofApp

@Suite("Library Session Undo, Search, Tile Size & Built-In Smart Albums")
struct LibrarySessionParityTests {

    private func makeItem(
        _ path: String,
        cameraMake: String? = nil,
        cameraModel: String? = nil,
        lens: String? = nil,
        keywords: String? = nil,
        rating: Int32 = 0,
        status: String = "none"
    ) -> LibraryPhotoItem {
        LibraryPhotoItem(
            path: path,
            fileName: URL(fileURLWithPath: path).lastPathComponent,
            cameraMake: cameraMake,
            cameraModel: cameraModel,
            lensModel: lens,
            focalLength: 50,
            takenTime: nil,
            keywords: keywords,
            rating: rating,
            status: status,
            hasEdits: false,
            albumMemberships: [],
            isRaw: true,
            derivativeStem: nil
        )
    }

    @Test("LibrarySessionHandle batch rating and status undo/redo restore heterogeneous prior values")
    func testBatchRatingAndStatusUndoRedo() {
        let session = LibrarySessionHandle()
        _ = session.setPhotos(items: [
            makeItem("/tmp/a.cr2", rating: 1, status: "none"),
            makeItem("/tmp/b.cr2", rating: 4, status: "pick"),
        ])

        let rated = session.applyBatchRatingToPaths(paths: ["/tmp/a.cr2", "/tmp/b.cr2"], rating: 5)
        #expect(rated != nil)
        #expect(session.canUndoCatalog())
        #expect(!session.canRedoCatalog())
        #expect(session.catalogUndoLabels().count == 1)

        let undone = session.undoCatalog()
        #expect(undone?.ratingUpdates.first(where: { $0.path == "/tmp/a.cr2" })?.rating == 1)
        #expect(undone?.ratingUpdates.first(where: { $0.path == "/tmp/b.cr2" })?.rating == 4)
        #expect(session.canRedoCatalog())

        // A new mutation clears the redo stack.
        _ = session.applyBatchStatusToPaths(paths: ["/tmp/a.cr2"], status: "reject")
        #expect(!session.canRedoCatalog())
        let undoneStatus = session.undoCatalog()
        #expect(undoneStatus?.statusUpdates.first?.status == "none")
    }

    @Test("Live search query filters across filename, camera, lens, and keywords")
    func testLiveSearchFiltering() {
        let session = LibrarySessionHandle()
        _ = session.setPhotos(items: [
            makeItem("/tmp/alpine_01.dng", cameraMake: "Leica", cameraModel: "M11", lens: "Summilux 50mm", keywords: "mountains,snow"),
            makeItem("/tmp/harbor_02.cr2", cameraMake: "Canon", cameraModel: "R5", lens: "RF 35mm", keywords: "coast,fog"),
        ])

        _ = session.setFilter(filter: LibraryFilter(minRating: 0, exactRating: nil, cameraFilter: nil, statusFilter: nil, rawOnly: false, searchQuery: "summilux", hideDerivatives: false))
        #expect(session.visiblePaths() == ["/tmp/alpine_01.dng"])

        _ = session.setFilter(filter: LibraryFilter(minRating: 0, exactRating: nil, cameraFilter: nil, statusFilter: nil, rawOnly: false, searchQuery: "coast", hideDerivatives: false))
        #expect(session.visiblePaths() == ["/tmp/harbor_02.cr2"])

        _ = session.setFilter(filter: LibraryFilter(minRating: 0, exactRating: nil, cameraFilter: nil, statusFilter: nil, rawOnly: false, searchQuery: "harbor_02", hideDerivatives: false))
        #expect(session.visiblePaths() == ["/tmp/harbor_02.cr2"])
    }

    @Test("Built-in smart albums use negative immutable IDs and evaluate cleanly")
    func testBuiltInSmartAlbums() {
        let builtins = getBuiltinSmartAlbums()
        #expect(!builtins.isEmpty)
        #expect(builtins.allSatisfy { $0.id < 0 })
        #expect(builtins.allSatisfy { !$0.name.isEmpty })
    }

    @Test("CatalogPreferencesStore persists and clamps gridTileSize to [100, 320]")
    func testGridTileSizePersistenceAndClamping() {
        let prefs = CatalogPreferencesStore.ephemeral()
        #expect(prefs.gridTileSize == 180.0)

        prefs.gridTileSize = 240.0
        #expect(prefs.gridTileSize == 240.0)

        prefs.gridTileSize = 50.0
        #expect(prefs.gridTileSize == 100.0)

        prefs.gridTileSize = 500.0
        #expect(prefs.gridTileSize == 320.0)
    }

    @Test("LibrarySessionHandle enforces Rejects trash guardrails and removes trashed paths")
    func testLibrarySessionRejectsGuardrails() {
        let session = LibrarySessionHandle()
        _ = session.setPhotos(items: [
            makeItem("/tmp/r1.cr2", status: "reject"),
            makeItem("/tmp/r2.cr2", status: "reject"),
            makeItem("/tmp/p1.cr2", status: "pick"),
        ])

        _ = session.selectSingle(path: "/tmp/r1.cr2")
        #expect(!session.isInRejectsFilter())
        #expect(!session.canTrashSelectedRejects())

        _ = session.setFilter(filter: LibraryFilter(minRating: 0, exactRating: nil, cameraFilter: nil, statusFilter: "reject", rawOnly: false, searchQuery: "", hideDerivatives: false))
        #expect(session.isInRejectsFilter())
        #expect(session.selectedPaths().isEmpty)
        #expect(!session.canTrashSelectedRejects())

        _ = session.selectSingle(path: "/tmp/r1.cr2")
        #expect(session.canTrashSelectedRejects())

        _ = session.removeTrashedPaths(paths: ["/tmp/r1.cr2"])
        #expect(session.visiblePaths() == ["/tmp/r2.cr2"])
        #expect(session.sidebarCounts().rejects == 1)
        #expect(!session.canTrashSelectedRejects())
    }

    @Test("Exact star filter excludes higher ratings and matches sidebar badge counts")
    @MainActor
    func testExactStarFilterMatchesSidebarCounts() async throws {
        let prefs = CatalogPreferencesStore.ephemeral()
        let tempDir = FileManager.default.temporaryDirectory
            .appendingPathComponent("firstproof_exact_star_\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: tempDir, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: tempDir) }

        let p3 = tempDir.appendingPathComponent("p3.dng")
        let p4 = tempDir.appendingPathComponent("p4.dng")
        let p5 = tempDir.appendingPathComponent("p5.dng")
        for url in [p3, p4, p5] { try Data("dng".utf8).write(to: url) }

        let db = try FirstProofDatabase.open(dbPath: tempDir.appendingPathComponent(".firstproof/catalog.db").path)
        _ = db.indexFolder(folderPath: tempDir.path)
        _ = db.updateRatingStatus(filePath: p3.path, rating: 3, status: "None")
        _ = db.updateRatingStatus(filePath: p4.path, rating: 4, status: "None")
        _ = db.updateRatingStatus(filePath: p5.path, rating: 5, status: "None")

        let vm = AppViewModel(startCatalogScan: false, preferences: prefs)
        vm.db = db
        vm.hideDerivativeClones = false
        vm.currentScope = .session(folderPath: tempDir.path)
        vm.currentFolderPath = tempDir.path
        vm.photos = db.getAllPhotos()

        vm.ratingFilter = 3
        #expect(vm.sidebarFilterCounts.ratingCount(3) == 1)
        #expect(vm.filteredPhotos.map(\.filePath) == [p3.path])
    }

    @Test("Built-in smart album counts refresh without user smart albums, guard edits/deletes, and restore across launch")
    @MainActor
    func testBuiltInSmartAlbumRefreshGuardsAndRestore() async throws {
        let prefs = CatalogPreferencesStore.ephemeral()
        let tempDir = FileManager.default.temporaryDirectory
            .appendingPathComponent("firstproof_builtin_smart_\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: tempDir, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: tempDir) }

        let p1 = tempDir.appendingPathComponent("one.dng")
        try Data("dng".utf8).write(to: p1)

        let db = try FirstProofDatabase.open(dbPath: tempDir.appendingPathComponent(".firstproof/catalog.db").path)
        _ = db.indexFolder(folderPath: tempDir.path)

        let scope = LibraryScope.session(folderPath: tempDir.path)
        let vm = AppViewModel(startCatalogScan: false, preferences: prefs)
        vm.db = db
        vm.hideDerivativeClones = false
        vm.currentScope = scope
        vm.currentFolderPath = tempDir.path
        vm.builtInSmartAlbums = AppViewModel.computeBuiltInSmartAlbums(db: db)
        vm.photos = db.getAllPhotos()
        #expect(vm.smartAlbums.isEmpty)

        let fiveStar = try #require(vm.builtInSmartAlbums.first(where: { $0.name.contains("5") }))
        #expect(fiveStar.id < 0)
        #expect(fiveStar.matchCount == 0)

        vm.selectedPhotoPaths = [p1.path]
        vm.setRating(5)
        let updatedFiveStar = try #require(vm.builtInSmartAlbums.first(where: { $0.id == fiveStar.id }))
        #expect(updatedFiveStar.matchCount == 1)

        // Programmatic edit and delete guards ignore negative built-in IDs.
        vm.openSmartAlbum(fiveStar.id)
        vm.presentEditSmartAlbumSheet(updatedFiveStar)
        #expect(!vm.isSmartAlbumEditorPresented)
        vm.deleteSmartAlbum(id: fiveStar.id)
        #expect(vm.activeSmartAlbumId == fiveStar.id)

        // Launch restore resolves saved built-in smart album name via allSmartAlbumsForDisplay.
        let vm2 = AppViewModel(startCatalogScan: false, preferences: prefs)
        vm2.hideDerivativeClones = false
        vm2.rawOnlyFilter = false
        vm2.currentScope = scope
        let savedName = vm2.lastActiveSmartAlbum(for: scope)
        #expect(savedName == fiveStar.name)
        vm2.openDirectory(
            at: tempDir.path,
            isMain: false,
            preferredPhotoPath: nil,
            restoreAlbumName: nil,
            restoreSmartAlbumName: savedName
        )
        let deadline = Date().addingTimeInterval(3.0)
        while (vm2.activeSmartAlbumId == nil || vm2.isScanning) && Date() < deadline {
            try await Task.sleep(nanoseconds: 20_000_000)
        }
        #expect(vm2.activeSmartAlbumId == fiveStar.id)
        vm2.activeCatalogTask?.cancel()
    }

    @Test("canReorderActiveAlbum returns false while searchQuery is non-empty")
    @MainActor
    func testSearchQueryBlocksCustomSequenceReorder() async throws {
        let prefs = CatalogPreferencesStore.ephemeral()
        let tempDir = FileManager.default.temporaryDirectory
            .appendingPathComponent("firstproof_search_reorder_\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: tempDir, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: tempDir) }

        let p1 = tempDir.appendingPathComponent("a.dng")
        try Data("dng".utf8).write(to: p1)
        let db = try FirstProofDatabase.open(dbPath: tempDir.appendingPathComponent(".firstproof/catalog.db").path)
        _ = db.indexFolder(folderPath: tempDir.path)
        let album = try db.createAlbum(name: "Print Sequence", description: nil)

        let vm = AppViewModel(startCatalogScan: false, preferences: prefs)
        vm.db = db
        vm.currentScope = .session(folderPath: tempDir.path)
        vm.currentFolderPath = tempDir.path
        vm.albums = [album]
        vm.photos = db.getAllPhotos()
        vm.selectAlbum(album.id)
        vm.sortOrder = .customSequence
        #expect(vm.canReorderActiveAlbum)

        vm.searchQuery = "  alpha  "
        #expect(!vm.canReorderActiveAlbum)

        vm.searchQuery = "   "
        #expect(vm.canReorderActiveAlbum)
    }

    @Test("setRating is idempotent on repeat values and clears only on explicit 0 or nil")
    @MainActor
    func testSetRatingIsIdempotent() async throws {
        let prefs = CatalogPreferencesStore.ephemeral()
        let tempDir = FileManager.default.temporaryDirectory
            .appendingPathComponent("firstproof_idempotent_rating_\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: tempDir, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: tempDir) }

        let p1 = tempDir.appendingPathComponent("a.dng")
        try Data("dng".utf8).write(to: p1)
        let db = try FirstProofDatabase.open(dbPath: tempDir.appendingPathComponent(".firstproof/catalog.db").path)
        _ = db.indexFolder(folderPath: tempDir.path)

        let vm = AppViewModel(startCatalogScan: false, preferences: prefs)
        vm.db = db
        vm.hideDerivativeClones = false
        vm.currentScope = .session(folderPath: tempDir.path)
        vm.currentFolderPath = tempDir.path
        vm.photos = db.getAllPhotos()
        vm.selectedPhotoPaths = [p1.path]

        vm.setRating(4)
        #expect(vm.photos.first?.rating == 4)
        #expect(vm.librarySession.catalogUndoLabels().count == 1)

        // Repeating the same rating is a no-op (does not clear or push another undo entry).
        vm.setRating(4)
        #expect(vm.photos.first?.rating == 4)
        #expect(vm.librarySession.catalogUndoLabels().count == 1)

        // Explicit 0 and nil clear the rating.
        vm.setRating(0)
        #expect(vm.photos.first?.rating == nil)
        #expect(vm.librarySession.catalogUndoLabels().count == 2)

        vm.setRating(3)
        #expect(vm.photos.first?.rating == 3)
        vm.setRating(nil)
        #expect(vm.photos.first?.rating == nil)
        #expect(vm.librarySession.catalogUndoLabels().count == 4)
    }

    @Test("resolvedScrollY restores fitting offsets and falls back to top when absent or out of bounds")
    @MainActor
    func testResolvedGridScrollY() {
        let resolve = PhotoGridCollectionView.Coordinator.resolvedScrollY
        #expect(resolve(nil, 2400, 600) == 0)
        #expect(resolve(0, 2400, 600) == 0)
        #expect(resolve(450, 2400, 600) == 450)
        #expect(resolve(1800, 2400, 600) == 1800)
        // Saved offset exceeds maxScrollY (e.g. album shrank) -> fall back to top.
        #expect(resolve(1801, 2400, 600) == 0)
        // Content fits within viewport -> always top.
        #expect(resolve(200, 400, 600) == 0)
        #expect(resolve(100, 600, 600) == 0)
    }

    @Test("CatalogPreferencesStore persists expanded WorkspacePreferences fields across instances")
    func testWorkspacePreferencesRoundtripPersistence() {
        let suiteName = "photo.firstproof.tests.prefs.\(UUID().uuidString)"
        let defaults = UserDefaults(suiteName: suiteName)!
        defer { defaults.removePersistentDomain(forName: suiteName) }

        let store1 = CatalogPreferencesStore(defaults: defaults)
        store1.autoDetectMemoryCards = false
        store1.setLastActiveAlbum(scopeKey: "main", albumName: "Selects")
        store1.setLastActiveSmartAlbum(scopeKey: "main", smartAlbumName: "Five Stars")
        store1.setOriginalsOnly(false, for: "/session/a")
        store1.defaultAutoDistortion = true
        store1.defaultAutoTca = false
        store1.defaultAutoVignetting = true
        store1.defaultLookLutName = "Kodak 2383"
        store1.defaultLookLutIntensity = 0.75
        store1.defaultProofIntent = .absoluteColorimetric

        let store2 = CatalogPreferencesStore(defaults: defaults)
        #expect(store2.autoDetectMemoryCards == false)
        #expect(store2.lastActiveAlbum(scopeKey: "main") == "Selects")
        #expect(store2.lastActiveSmartAlbum(scopeKey: "main") == "Five Stars")
        #expect(store2.isOriginalsOnly(for: "/session/a", fallback: true) == false)
        #expect(store2.defaultProofIntent == .absoluteColorimetric)

        var edits = EditSettings.defaultIdentity
        store2.applyDefaultDevelopPreferences(to: &edits)
        #expect(edits.lensCorrectionEnabled == true)
        #expect(edits.tcaCorrectionEnabled == false)
        #expect(edits.vignettingCorrectionEnabled == true)
        #expect(edits.lutName == "Kodak 2383")
        #expect(abs(edits.lutIntensity - 0.75) < 1e-5)
    }

    @Test("LibrarySessionHandle moveSelection and setActivePath support grid and bulk navigation")
    func testLibrarySessionMoveSelectionAndSetActivePath() {
        let session = LibrarySessionHandle()
        _ = session.setPhotos(items: [
            makeItem("/tmp/0.dng"),
            makeItem("/tmp/1.dng"),
            makeItem("/tmp/2.dng"),
            makeItem("/tmp/3.dng"),
        ])
        #expect(session.selectSingle(path: "/tmp/0.dng"))
        #expect(session.moveSelection(dir: .right, columns: 2, extend: false) == "/tmp/1.dng")
        #expect(session.moveSelection(dir: .down, columns: 2, extend: false) == "/tmp/3.dng")
        #expect(session.moveSelection(dir: .left, columns: 2, extend: false) == "/tmp/2.dng")
        #expect(session.moveSelection(dir: .up, columns: 2, extend: false) == "/tmp/0.dng")

        #expect(session.handleSpacebarInGrid())
        #expect(session.setActivePath(path: "/tmp/2.dng"))
        #expect(session.activePath() == "/tmp/2.dng")
        #expect(session.selectedPaths() == ["/tmp/0.dng"])
        #expect(!session.setActivePath(path: "/tmp/missing.dng"))
    }

    @Test("Leaving customSequence manual album preserves selection when resetting scope before setPhotos")
    @MainActor
    func testLeavingCustomSequencePreservesSelection() {
        let vm = AppViewModel(startCatalogScan: false, preferences: CatalogPreferencesStore.ephemeral())
        let p0 = PhotoRecord.mock(id: 1, path: "/tmp/a.dng")
        let p1 = PhotoRecord.mock(id: 2, path: "/tmp/b.dng")
        vm.photos = [p0, p1]
        vm.sortOrder = .customSequence
        vm.activeAlbumPhotoOrder = [p1.filePath, p0.filePath]
        vm.applyDisplayFilters()
        #expect(vm.filteredPhotos.map(\.filePath) == [p1.filePath, p0.filePath])

        vm.selectPhoto(p1)
        #expect(vm.selectedPhotoPaths == [p1.filePath])

        // Transition out of manual album custom sequence back to all-photos dateNewest
        vm.sortOrder = .dateNewest
        vm.activeAlbumPhotoOrder = []
        vm.applyDisplayFilters()
        #expect(vm.selectedPhotoPaths == [p1.filePath])
        #expect(vm.librarySession.activePath() == p1.filePath)
    }
}
