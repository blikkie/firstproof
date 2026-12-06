// SPDX-License-Identifier: MIT
// Copyright 2026 First Proof Developers

import Testing
import Foundation
import SQLite3
import FirstProofBridge
@testable import FirstProofApp

@Suite("Story 5.3 Dynamic Smart Albums", .serialized)
@MainActor
struct SmartAlbumTests {

    private func withTempCatalog(
        _ body: (AppViewModel, FirstProofDatabase, URL, [PhotoRecord]) async throws -> Void
    ) async throws {
        let defaults = UserDefaults.standard
        let savedRawOnly = defaults.object(forKey: "rawOnlyFilter")
        let savedHideClones = defaults.object(forKey: "hideDerivativeClones")
        let savedLastAlbums = defaults.object(forKey: "lastActiveAlbumPerScope")
        let savedLastSmartAlbums = defaults.object(forKey: "lastActiveSmartAlbumPerScope")
        let savedLastPhotos = defaults.object(forKey: "lastActivePhotoPerScope")
        defer {
            if let savedRawOnly {
                defaults.set(savedRawOnly, forKey: "rawOnlyFilter")
            } else {
                defaults.removeObject(forKey: "rawOnlyFilter")
            }
            if let savedHideClones {
                defaults.set(savedHideClones, forKey: "hideDerivativeClones")
            } else {
                defaults.removeObject(forKey: "hideDerivativeClones")
            }
            if let savedLastAlbums {
                defaults.set(savedLastAlbums, forKey: "lastActiveAlbumPerScope")
            } else {
                defaults.removeObject(forKey: "lastActiveAlbumPerScope")
            }
            if let savedLastSmartAlbums {
                defaults.set(savedLastSmartAlbums, forKey: "lastActiveSmartAlbumPerScope")
            } else {
                defaults.removeObject(forKey: "lastActiveSmartAlbumPerScope")
            }
            if let savedLastPhotos {
                defaults.set(savedLastPhotos, forKey: "lastActivePhotoPerScope")
            } else {
                defaults.removeObject(forKey: "lastActivePhotoPerScope")
            }
        }

        let tempDir = FileManager.default.temporaryDirectory
            .appendingPathComponent("firstproof_swift_smart_album_tests_\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: tempDir, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: tempDir) }

        let p1Url = tempDir.appendingPathComponent("DSC_0001.DNG")
        let p2Url = tempDir.appendingPathComponent("IMG_0002.JPG")
        let p3Url = tempDir.appendingPathComponent("DSC_0003.ARW")
        try Data("dng1".utf8).write(to: p1Url)
        try Data("jpg2".utf8).write(to: p2Url)
        try Data("arw3".utf8).write(to: p3Url)

        let dbPath = tempDir.appendingPathComponent(".firstproof/catalog.db").path
        let db = try FirstProofDatabase.open(dbPath: dbPath)
        _ = db.indexFolder(folderPath: tempDir.path)

        _ = db.updateRatingStatus(filePath: p1Url.path, rating: 5, status: "Pick")
        _ = db.updateRatingStatus(filePath: p2Url.path, rating: 4, status: "Pick")
        _ = db.updateRatingStatus(filePath: p3Url.path, rating: 2, status: "None")
        _ = db.updatePhotoMetadata(
            filePath: p1Url.path,
            title: "Morning Bridge",
            description: nil,
            creator: nil,
            copyright: nil,
            keywords: "kyoto, bridge"
        )
        _ = db.updatePhotoMetadata(
            filePath: p2Url.path,
            title: "Evening Street",
            description: nil,
            creator: nil,
            copyright: nil,
            keywords: "kyoto, street"
        )

        let all = db.getAllPhotos()
        let vm = AppViewModel(startCatalogScan: false)
        vm.db = db
        vm.hideDerivativeClones = false
        vm.rawOnlyFilter = false
        vm.cameraFilter = nil
        vm.ratingFilter = nil
        vm.statusFilter = nil
        vm.currentScope = .session(folderPath: tempDir.path)
        vm.currentFolderPath = tempDir.path
        vm.photos = all

        try await body(vm, db, tempDir, all)
    }

    @Test("Creates, edits, duplicates, and deletes smart albums while keeping manual album scope mutually exclusive")
    func testSmartAlbumCrudScopeAndSubFilters() async throws {
        try await withTempCatalog { vm, _, _, records in
            let dngPath = try #require(records.first(where: { $0.fileName == "DSC_0001.DNG" })?.filePath)
            let jpgPath = try #require(records.first(where: { $0.fileName == "IMG_0002.JPG" })?.filePath)
            let arwPath = try #require(records.first(where: { $0.fileName == "DSC_0003.ARW" })?.filePath)

            // Create a manual album first so we can verify InAlbum predicate + mutual exclusion
            let manual = try #require(
                vm.createAlbum(name: "Kyoto Plates", description: nil, initialPhotoPaths: [dngPath, arwPath])
            )

            let query = SmartAlbumQuery(
                matchMode: .all,
                rules: [
                    .rating(op: .gte, value: 4),
                    .keyword(op: .equals, value: "kyoto"),
                    .rawOnly(value: true),
                    .inAlbum(albumName: "Kyoto Plates", negate: false)
                ]
            )
            #expect(vm.countSmartAlbumMatches(query: query) == 1)

            let saved = try #require(vm.saveSmartAlbum(id: nil, name: "Kyoto Selects", query: query))
            #expect(saved.matchCount == 1)

            vm.openSmartAlbum(saved.id)
            #expect(vm.activeSmartAlbumId == saved.id)
            #expect(vm.activeAlbumId == nil)
            #expect(!vm.canReorderActiveAlbum)
            #expect(vm.filteredPhotos.map(\.filePath) == [dngPath])

            // Updating the rules to drop RawOnly & InAlbum expands matches immediately to [dngPath, jpgPath]
            let expandedQuery = SmartAlbumQuery(
                matchMode: .all,
                rules: [
                    .rating(op: .gte, value: 4),
                    .keyword(op: .equals, value: "kyoto")
                ]
            )
            let updated = try #require(vm.saveSmartAlbum(id: saved.id, name: "Kyoto Picks", query: expandedQuery))
            #expect(updated.matchCount == 2)
            #expect(Set(vm.filteredPhotos.map(\.filePath)) == Set([dngPath, jpgPath]))

            // Sidebar sub-filter (RAW Only) composes cleanly on top of active Smart Album
            vm.rawOnlyFilter = true
            #expect(vm.filteredPhotos.map(\.filePath) == [dngPath])
            vm.rawOnlyFilter = false
            #expect(vm.filteredPhotos.count == 2)

            // Live mutation (rating change + undo) updates active Smart Album membership and sidebar match count immediately
            vm.selectedPhotoPaths = [jpgPath]
            vm.setRating(2)
            #expect(vm.filteredPhotos.map(\.filePath) == [dngPath])
            #expect(vm.smartAlbums.first(where: { $0.id == saved.id })?.matchCount == 1)
            vm.undo()
            #expect(Set(vm.filteredPhotos.map(\.filePath)) == Set([dngPath, jpgPath]))
            #expect(vm.smartAlbums.first(where: { $0.id == saved.id })?.matchCount == 2)

            // DebugIPC exposes activeSmartAlbum and smartAlbums
            let snapshot = DebugIPCService.stateSnapshot(for: vm)
            #expect(snapshot["activeSmartAlbumId"] as? Int64 == saved.id)
            let smartDict = snapshot["activeSmartAlbum"] as? [String: Any]
            #expect(smartDict?["name"] as? String == "Kyoto Picks")

            // Duplicate Smart Album
            let copy = try #require(vm.duplicateSmartAlbum(updated))
            #expect(copy.name == "Kyoto Picks Copy")
            #expect(vm.smartAlbums.count == 2)

            // Switching to manual album clears activeSmartAlbumId cleanly
            vm.selectAlbum(manual.id)
            #expect(vm.activeAlbumId == manual.id)
            #expect(vm.activeSmartAlbumId == nil)

            // Delete Smart Album
            vm.openSmartAlbum(saved.id)
            vm.deleteSmartAlbum(id: saved.id)
            await vm.awaitPendingAlbumPersistence()
            #expect(vm.activeSmartAlbumId == nil)
            #expect(vm.smartAlbums.count == 1)
        }
    }

    @Test("Persists active smart album across restart and restores matches automatically")
    func testPersistsAndRestoresSmartAlbumAcrossRestart() async throws {
        try await withTempCatalog { vm, db, tempDir, records in
            let dngPath = try #require(records.first(where: { $0.fileName == "DSC_0001.DNG" })?.filePath)
            let sessionScope = LibraryScope.session(folderPath: tempDir.path)

            let query = SmartAlbumQuery(
                matchMode: .all,
                rules: [
                    .status(op: .is, value: "pick"),
                    .rawOnly(value: true)
                ]
            )
            let smart = try #require(vm.saveSmartAlbum(id: nil, name: "RAW Picks", query: query))
            vm.openSmartAlbum(smart.id)
            #expect(vm.lastActiveSmartAlbum(for: sessionScope) == "RAW Picks")
            #expect(vm.lastActiveAlbum(for: sessionScope) == nil)

            // Relaunch fresh ViewModel with restoreSmartAlbumName
            let relaunched = AppViewModel(startCatalogScan: false)
            relaunched.hideDerivativeClones = false
            relaunched.rawOnlyFilter = false
            relaunched.currentScope = sessionScope
            let savedName = relaunched.lastActiveSmartAlbum(for: sessionScope)
            #expect(savedName == "RAW Picks")

            relaunched.openDirectory(
                at: tempDir.path,
                isMain: false,
                preferredPhotoPath: nil,
                restoreAlbumName: nil,
                restoreSmartAlbumName: savedName
            )
            let deadline = Date().addingTimeInterval(3.0)
            while (relaunched.activeSmartAlbumId == nil || relaunched.isScanning) && Date() < deadline {
                try await Task.sleep(nanoseconds: 20_000_000)
            }
            #expect(relaunched.activeSmartAlbum?.name == "RAW Picks")
            #expect(relaunched.filteredPhotos.map(\.filePath) == [dngPath])

            relaunched.selectSmartAlbum(nil)
            #expect(relaunched.lastActiveSmartAlbum(for: sessionScope) == nil)
            relaunched.activeCatalogTask?.cancel()
            _ = db
        }
    }

    @Test("availableCameraModels exposes full library cameras even while an album or RAW Only filter is active")
    func testAvailableCameraModelsIgnoresActiveScopeAndRawOnly() {
        let vm = AppViewModel(startCatalogScan: false)
        vm.hideDerivativeClones = false
        vm.rawOnlyFilter = true
        vm.photos = [
            PhotoRecord.mock(id: 1, path: "/tmp/cam_a.dng", cameraMake: "Apple", cameraModel: "iPhone 15 Pro"),
            PhotoRecord.mock(id: 2, path: "/tmp/cam_b.jpg", cameraMake: "Google", cameraModel: "Pixel 9 Pro")
        ]
        vm.activeSmartAlbumId = 99
        vm.activeSmartAlbumPhotoPaths = ["/tmp/cam_a.dng"]
        vm.rebuildOriginalPhotosCache()

        #expect(vm.cameraCounts.map(\.cameraName) == ["Apple iPhone 15 Pro"])
        #expect(vm.availableCameraModels() == ["Apple iPhone 15 Pro", "Google Pixel 9 Pro"])
    }

    @Test("availableRuleSuggestions drills down cameras, lenses, and keywords to subset when rules are present and returns full catalog when empty")
    func testAvailableRuleSuggestionsScopesToQuerySubset() throws {
        let tempDir = FileManager.default.temporaryDirectory
            .appendingPathComponent("firstproof_swift_smart_scope_tests_\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: tempDir, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: tempDir) }

        let p1Url = tempDir.appendingPathComponent("PHONE_A.DNG")
        let p2Url = tempDir.appendingPathComponent("PHONE_B.JPG")
        try Data("a".utf8).write(to: p1Url)
        try Data("b".utf8).write(to: p2Url)

        let dbPath = tempDir.appendingPathComponent(".firstproof/catalog.db").path
        let db = try FirstProofDatabase.open(dbPath: dbPath)
        _ = db.indexFolder(folderPath: tempDir.path)
        _ = db.updateRatingStatus(filePath: p1Url.path, rating: 5, status: "Pick")
        _ = db.updateRatingStatus(filePath: p2Url.path, rating: 2, status: "None")
        _ = db.updatePhotoMetadata(
            filePath: p1Url.path,
            title: nil,
            description: nil,
            creator: nil,
            copyright: nil,
            keywords: "kyoto, Street, street"
        )
        _ = db.updatePhotoMetadata(
            filePath: p2Url.path,
            title: nil,
            description: nil,
            creator: nil,
            copyright: nil,
            keywords: "kyoto, night"
        )

        var handle: OpaquePointer?
        #expect(sqlite3_open(dbPath, &handle) == SQLITE_OK)
        defer { sqlite3_close(handle) }
        let sql = """
        UPDATE photos SET camera_make='Apple', camera_model='iPhone 15 Pro', lens_model='iPhone 24mm f/1.78' WHERE file_name='PHONE_A.DNG';
        UPDATE photos SET camera_make='Google', camera_model='Pixel 9 Pro', lens_model='Pixel 6.9mm f/1.68' WHERE file_name='PHONE_B.JPG';
        """
        #expect(sqlite3_exec(handle, sql, nil, nil, nil) == SQLITE_OK)

        let vm = AppViewModel(startCatalogScan: false)
        vm.db = db
        vm.hideDerivativeClones = false
        vm.rawOnlyFilter = false
        vm.photos = db.getAllPhotos()

        // Match Any / no narrowing rules -> full library options, frequency-sorted & per-photo deduped keywords
        let full = vm.availableRuleSuggestions(matching: SmartAlbumQuery(matchMode: .all, rules: []))
        #expect(full.cameras == ["Apple iPhone 15 Pro", "Google Pixel 9 Pro"])
        #expect(full.lenses == ["iPhone 24mm f/1.78", "Pixel 6.9mm f/1.68"])
        #expect(full.keywords == [
            AppViewModel.CatalogKeywordSuggestion(keyword: "kyoto", count: 2),
            AppViewModel.CatalogKeywordSuggestion(keyword: "night", count: 1),
            AppViewModel.CatalogKeywordSuggestion(keyword: "Street", count: 1)
        ])

        // Match All narrowing by Rating >= 4 -> only 5-star camera/lens/keywords remain
        let narrowed = vm.availableRuleSuggestions(
            matching: SmartAlbumQuery(matchMode: .all, rules: [.rating(op: .gte, value: 4)])
        )
        #expect(narrowed.cameras == ["Apple iPhone 15 Pro"])
        #expect(narrowed.lenses == ["iPhone 24mm f/1.78"])
        #expect(narrowed.keywords == [
            AppViewModel.CatalogKeywordSuggestion(keyword: "kyoto", count: 1),
            AppViewModel.CatalogKeywordSuggestion(keyword: "Street", count: 1)
        ])
    }

    @Test("SmartAlbumAutocomplete ranks prefix matches ahead of substring matches and respects limit")
    func testSmartAlbumAutocompleteFiltering() {
        let options = [
            SmartAutocompleteOption(value: "Sony ILCE-7M4", detail: nil),
            SmartAutocompleteOption(value: "Apple iPhone 15 Pro", detail: nil),
            SmartAutocompleteOption(value: "ProRAW", detail: "12"),
            SmartAutocompleteOption(value: "Google Pixel 9 Pro", detail: nil),
            SmartAutocompleteOption(value: "portrait", detail: "5")
        ]

        // Empty query returns prefix up to limit
        let emptyLimited = SmartAlbumAutocomplete.filter(options: options, query: "   ", limit: 3)
        #expect(emptyLimited.map(\.value) == ["Sony ILCE-7M4", "Apple iPhone 15 Pro", "ProRAW"])

        // Prefix matches ("ProRAW") rank ahead of substring matches ("Apple iPhone 15 Pro", "Google Pixel 9 Pro")
        let proMatches = SmartAlbumAutocomplete.filter(options: options, query: "pro", limit: 10)
        #expect(proMatches.map(\.value) == ["ProRAW", "Apple iPhone 15 Pro", "Google Pixel 9 Pro"])

        // Respects explicit limit on ranked results
        let capped = SmartAlbumAutocomplete.filter(options: options, query: "pro", limit: 2)
        #expect(capped.map(\.value) == ["ProRAW", "Apple iPhone 15 Pro"])
    }
}
