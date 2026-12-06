// SPDX-License-Identifier: MIT
// Copyright 2026 First Proof Developers

import Testing
import Foundation
import AppKit
import FirstProofBridge
@testable import FirstProofApp

@Suite("Story 5.3 Manual Albums & Custom Print Sequencing", .serialized)
@MainActor
struct AlbumCollectionTests {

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
            .appendingPathComponent("firstproof_swift_album_tests_\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: tempDir, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: tempDir) }

        let p1Url = tempDir.appendingPathComponent("IMG_0001.JPG")
        let p2Url = tempDir.appendingPathComponent("IMG_0002.JPG")
        let p3Url = tempDir.appendingPathComponent("IMG_0003.JPG")
        try Data("jpg1".utf8).write(to: p1Url)
        try Data("jpg2".utf8).write(to: p2Url)
        try Data("jpg3".utf8).write(to: p3Url)

        let dbPath = tempDir.appendingPathComponent(".firstproof/catalog.db").path
        let db = try FirstProofDatabase.open(dbPath: dbPath)
        _ = db.indexFolder(folderPath: tempDir.path)

        let p1 = PhotoRecord.mock(id: 1, path: p1Url.path, rating: 3, status: "pick", cameraMake: "Sony", cameraModel: "ILCE-7M4")
        let p2 = PhotoRecord.mock(id: 2, path: p2Url.path, rating: 5, status: "pick", cameraMake: "Canon", cameraModel: "Canon EOS R5")
        let p3 = PhotoRecord.mock(id: 3, path: p3Url.path, rating: 4, status: "unset", cameraMake: "Sony", cameraModel: "ILCE-7M4")

        // Ensure deterministic takenTime ordering on mock records
        let r1 = PhotoRecord(
            id: p1.id, filePath: p1.filePath, fileName: p1.fileName, fileSize: p1.fileSize,
            modifiedTime: p1.modifiedTime, cameraMake: p1.cameraMake, cameraModel: p1.cameraModel,
            lensModel: p1.lensModel, iso: p1.iso, aperture: p1.aperture, shutterSpeed: p1.shutterSpeed,
            focalLength: p1.focalLength, takenTime: 300, latitude: nil, longitude: nil,
            title: nil, description: nil, creator: nil, copyright: nil, keywords: nil,
            rating: p1.rating, status: p1.status, hasXmp: false, hasTakeout: false,
            createdAt: p1.createdAt, updatedAt: p1.updatedAt
        )
        let r2 = PhotoRecord(
            id: p2.id, filePath: p2.filePath, fileName: p2.fileName, fileSize: p2.fileSize,
            modifiedTime: p2.modifiedTime, cameraMake: p2.cameraMake, cameraModel: p2.cameraModel,
            lensModel: p2.lensModel, iso: p2.iso, aperture: p2.aperture, shutterSpeed: p2.shutterSpeed,
            focalLength: p2.focalLength, takenTime: 100, latitude: nil, longitude: nil,
            title: nil, description: nil, creator: nil, copyright: nil, keywords: nil,
            rating: p2.rating, status: p2.status, hasXmp: false, hasTakeout: false,
            createdAt: p2.createdAt, updatedAt: p2.updatedAt
        )
        let r3 = PhotoRecord(
            id: p3.id, filePath: p3.filePath, fileName: p3.fileName, fileSize: p3.fileSize,
            modifiedTime: p3.modifiedTime, cameraMake: p3.cameraMake, cameraModel: p3.cameraModel,
            lensModel: p3.lensModel, iso: p3.iso, aperture: p3.aperture, shutterSpeed: p3.shutterSpeed,
            focalLength: p3.focalLength, takenTime: 200, latitude: nil, longitude: nil,
            title: nil, description: nil, creator: nil, copyright: nil, keywords: nil,
            rating: p3.rating, status: p3.status, hasXmp: false, hasTakeout: false,
            createdAt: p3.createdAt, updatedAt: p3.updatedAt
        )

        let vm = AppViewModel(startCatalogScan: false)
        vm.db = db
        vm.hideDerivativeClones = false
        vm.rawOnlyFilter = false
        vm.cameraFilter = nil
        vm.ratingFilter = nil
        vm.statusFilter = nil
        vm.photos = [r1, r2, r3]

        try await body(vm, db, tempDir, [r1, r2, r3])
    }

    @Test("Creates manual album with description, scopes view, and preserves custom sequence across temporary sorts")
    func testAlbumScopeAndNonDestructiveTemporarySorting() async throws {
        try await withTempCatalog { vm, _, _, records in
            let p1 = records[0].filePath
            let p2 = records[1].filePath
            let p3 = records[2].filePath

            let created = vm.createAlbum(
                name: "Monograph Plates",
                description: "Sequenced for matte baryta prints",
                initialPhotoPaths: [p1, p2, p3]
            )
            let album = try #require(created)
            #expect(album.description == "Sequenced for matte baryta prints")
            #expect(album.photoCount == 3)

            vm.selectAlbum(album.id)
            #expect(vm.sortOrder == .customSequence)
            #expect(vm.canReorderActiveAlbum)
            #expect(vm.filteredPhotos.map(\.filePath) == [p1, p2, p3])

            // Temporary sort by RatingDescending views p2(5★), p3(4★), p1(3★) without overwriting sequence
            vm.sortOrder = .ratingDescending
            #expect(!vm.canReorderActiveAlbum)
            #expect(vm.filteredPhotos.map(\.filePath) == [p2, p3, p1])

            // Returning to Custom Sequence restores [p1, p2, p3]
            vm.sortOrder = .customSequence
            #expect(vm.canReorderActiveAlbum)
            #expect(vm.filteredPhotos.map(\.filePath) == [p1, p2, p3])

            // Clearing album restores previous non-album sort order
            vm.selectAlbum(nil)
            #expect(vm.activeAlbumId == nil)
            #expect(vm.sortOrder == .dateNewest)
        }
    }

    @Test("Reorders custom sequence, guards against active sub-filters, and saves temporary sort order")
    func testAlbumReorderFilterGuardAndResetSequence() async throws {
        try await withTempCatalog { vm, db, _, records in
            let p1 = records[0].filePath
            let p2 = records[1].filePath
            let p3 = records[2].filePath

            let album = try #require(
                vm.createAlbum(name: "Print Run", description: nil, initialPhotoPaths: [p1, p2, p3])
            )
            vm.selectAlbum(album.id)

            // Drag p3 upward to index 0 -> [p3, p1, p2], drag p2 to index 0 -> [p2, p3, p1], drag p3 to index 0 -> [p3, p2, p1]
            vm.reorderActiveAlbum(movingPaths: [p3], toInsertionIndex: 0)
            vm.reorderActiveAlbum(movingPaths: [p2], toInsertionIndex: 0)
            vm.reorderActiveAlbum(movingPaths: [p3], toInsertionIndex: 0)
            #expect(vm.filteredPhotos.map(\.filePath) == [p3, p2, p1])

            // Wait deterministically for serialized background Tasks to persist to SQLite + XMP
            await vm.awaitPendingAlbumPersistence()
            #expect(db.getAlbumPhotoPaths(albumId: album.id) == [p3, p2, p1])
            let xmp3 = readXmp(path: p3)
            #expect(xmp3?.collections.first(where: { $0.albumName == "Print Run" })?.position == 0)

            // Sub-filter disables drag-reordering safely
            vm.cameraFilter = "Sony ILCE-7M4"
            #expect(!vm.canReorderActiveAlbum)
            vm.cameraFilter = nil
            #expect(vm.canReorderActiveAlbum)

            // View temporarily sorted by DateOldest (100, 200, 300 -> p2, p3, p1) then save as custom sequence
            vm.sortOrder = .dateOldest
            #expect(vm.filteredPhotos.map(\.filePath) == [p2, p3, p1])
            vm.saveCurrentOrderAsCustomSequence()
            #expect(vm.sortOrder == .customSequence)
            #expect(vm.filteredPhotos.map(\.filePath) == [p2, p3, p1])

            await vm.awaitPendingAlbumPersistence()
            #expect(db.getAlbumPhotoPaths(albumId: album.id) == [p2, p3, p1])
        }
    }

    @Test("PhotoDragPayload encodes and decodes paths while rejecting arbitrary strings")
    func testPhotoDragPayloadCodec() {
        let paths = ["/Volumes/Drive/IMG_001.CR2", "/Volumes/Drive/IMG 002.DNG"]
        let encoded = PhotoDragPayload.encode(paths)
        #expect(PhotoDragPayload.decode(encoded) == paths)
        #expect(PhotoDragPayload.decode("plain text string") == nil)
    }

    @Test("DebugIPCService stateSnapshot exposes active album, sort order, filters, and reorder blockers")
    func testDebugIpcStateSnapshotReportsAlbumFiltersAndReorderBlockers() async throws {
        try await withTempCatalog { vm, _, _, records in
            let p1 = records[0].filePath
            let p2 = records[1].filePath

            let initial = DebugIPCService.stateSnapshot(for: vm)
            #expect(initial["canReorderActiveAlbum"] as? Bool == false)
            let initialReasons = initial["reorderBlockReasons"] as? [String] ?? []
            #expect(initialReasons.contains("no_active_album"))

            let album = try #require(
                vm.createAlbum(name: "Sequencing Audit", description: "Audit deck", initialPhotoPaths: [p1, p2])
            )
            vm.selectAlbum(album.id)

            let ready = DebugIPCService.stateSnapshot(for: vm)
            #expect(ready["activeAlbumId"] as? Int64 == album.id)
            let activeDict = ready["activeAlbum"] as? [String: Any]
            #expect(activeDict?["name"] as? String == "Sequencing Audit")
            #expect(ready["sortOrder"] as? String == "customSequence")
            #expect(ready["canReorderActiveAlbum"] as? Bool == true)
            #expect((ready["reorderBlockReasons"] as? [String])?.isEmpty == true)

            vm.rawOnlyFilter = true
            vm.sortOrder = .dateOldest
            let blocked = DebugIPCService.stateSnapshot(for: vm)
            #expect(blocked["canReorderActiveAlbum"] as? Bool == false)
            let blockedReasons = blocked["reorderBlockReasons"] as? [String] ?? []
            #expect(blockedReasons.contains("sort_order_not_custom_sequence:dateOldest"))
            #expect(blockedReasons.contains("raw_only_filter_active"))
        }
    }

    @Test("Reorders custom sequence by exact insertion index including start, middle, end, multi-select, and no-op edges")
    func testReorderActiveAlbumByInsertionIndex() async throws {
        try await withTempCatalog { vm, db, _, records in
            let p1 = records[0].filePath
            let p2 = records[1].filePath
            let p3 = records[2].filePath

            let album = try #require(
                vm.createAlbum(name: "Insertion Sequence", description: nil, initialPhotoPaths: [p1, p2, p3])
            )
            vm.selectAlbum(album.id)

            // Dropping p1 onto its own left edge (0) or right edge (1) is a no-op
            vm.reorderActiveAlbum(movingPaths: [p1], toInsertionIndex: 0)
            #expect(vm.filteredPhotos.map(\.filePath) == [p1, p2, p3])
            vm.reorderActiveAlbum(movingPaths: [p1], toInsertionIndex: 1)
            #expect(vm.filteredPhotos.map(\.filePath) == [p1, p2, p3])

            // Move first item [p1] between p2 and p3 (insertionIndex = 2) -> [p2, p1, p3]
            vm.reorderActiveAlbum(movingPaths: [p1], toInsertionIndex: 2)
            #expect(vm.filteredPhotos.map(\.filePath) == [p2, p1, p3])

            // Move first item [p2] after final item (insertionIndex = 3) -> [p1, p3, p2]
            vm.reorderActiveAlbum(movingPaths: [p2], toInsertionIndex: 3)
            #expect(vm.filteredPhotos.map(\.filePath) == [p1, p3, p2])

            // Move last item [p2] to start (insertionIndex = 0) -> [p2, p1, p3]
            vm.reorderActiveAlbum(movingPaths: [p2], toInsertionIndex: 0)
            #expect(vm.filteredPhotos.map(\.filePath) == [p2, p1, p3])

            // Multi-select move [p2, p3] after final item (insertionIndex = 3) -> [p1, p2, p3]
            vm.reorderActiveAlbum(movingPaths: [p2, p3], toInsertionIndex: 3)
            #expect(vm.filteredPhotos.map(\.filePath) == [p1, p2, p3])

            // Multi-select move [p1, p3] before p2 (insertionIndex = 1) -> [p1, p3, p2]
            vm.reorderActiveAlbum(movingPaths: [p1, p3], toInsertionIndex: 1)
            #expect(vm.filteredPhotos.map(\.filePath) == [p1, p3, p2])

            await vm.awaitPendingAlbumPersistence()
            #expect(db.getAlbumPhotoPaths(albumId: album.id) == [p1, p3, p2])
            let xmp3 = readXmp(path: p3)
            #expect(xmp3?.collections.first(where: { $0.albumName == "Insertion Sequence" })?.position == 1)
        }
    }

    @Test("AppKit ResizableCollectionView accepts reorder drops end-to-end via draggingEntered, prepareForDragOperation, and performDragOperation")
    func testAppKitCollectionViewDragDropLifecycle() throws {
        let item = PhotoGridItemView()
        #expect(item.view.hitTest(.zero) == nil)

        final class MockDataSource: NSObject, NSCollectionViewDataSource {
            let count: Int
            init(count: Int) { self.count = count }
            func collectionView(_ collectionView: NSCollectionView, numberOfItemsInSection section: Int) -> Int { count }
            func collectionView(_ collectionView: NSCollectionView, itemForRepresentedObjectAt indexPath: IndexPath) -> NSCollectionViewItem {
                collectionView.makeItem(withIdentifier: PhotoGridItemView.reuseIdentifier, for: indexPath)
            }
        }

        final class MockDraggingInfo: NSObject, NSDraggingInfo {
            let pasteboard: NSPasteboard
            var location: NSPoint
            init(pasteboard: NSPasteboard, location: NSPoint) {
                self.pasteboard = pasteboard
                self.location = location
            }
            var draggingDestinationWindow: NSWindow? { nil }
            var draggingSourceOperationMask: NSDragOperation { [.move, .copy] }
            var draggingLocation: NSPoint { location }
            var draggedImageLocation: NSPoint { location }
            var draggedImage: NSImage? { nil }
            var draggingPasteboard: NSPasteboard { pasteboard }
            var draggingSource: Any? { nil }
            var draggingSequenceNumber: Int { 1 }
            func slideDraggedImage(to screenPoint: NSPoint) {}
            override func namesOfPromisedFilesDropped(atDestination dropDestination: URL) -> [String]? { nil }
            var draggingFormation: NSDraggingFormation {
                get { .default }
                set {}
            }
            var animatesToDestination: Bool {
                get { false }
                set {}
            }
            var numberOfValidItemsForDrop: Int {
                get { 1 }
                set {}
            }
            func enumerateDraggingItems(
                options enumOpts: NSDraggingItemEnumerationOptions,
                for view: NSView?,
                classes classArray: [AnyClass],
                searchOptions: [NSPasteboard.ReadingOptionKey: Any],
                using block: @escaping (NSDraggingItem, Int, UnsafeMutablePointer<ObjCBool>) -> Void
            ) {}
            var springLoadingHighlight: NSSpringLoadingHighlight { .none }
            func resetSpringLoading() {}
        }

        let window = NSWindow(
            contentRect: NSRect(x: 0, y: 0, width: 640, height: 320),
            styleMask: [.borderless],
            backing: .buffered,
            defer: false
        )
        let scrollView = NSScrollView(frame: NSRect(x: 0, y: 0, width: 640, height: 320))
        let layout = AnchoredGridLayout()
        layout.updateItemSize(for: 640)
        let dataSource = MockDataSource(count: 3)
        let collectionView = ResizableCollectionView(frame: NSRect(x: 0, y: 0, width: 640, height: 320))
        collectionView.collectionViewLayout = layout
        collectionView.dataSource = dataSource
        collectionView.register(PhotoGridItemView.self, forItemWithIdentifier: PhotoGridItemView.reuseIdentifier)
        collectionView.registerForDraggedTypes([.string])
        scrollView.documentView = collectionView
        window.contentView = scrollView
        collectionView.reloadData()
        window.layoutIfNeeded()

        var isReorderEnabled = false
        var droppedPaths: [String] = []
        var droppedIndex: Int?
        collectionView.isReorderEnabledProvider = { isReorderEnabled }
        collectionView.onReorderDropAtIndex = { paths, idx in
            droppedPaths = paths
            droppedIndex = idx
        }

        let pb = NSPasteboard(name: .init("firstproof.dragtest.\(UUID().uuidString)"))
        pb.clearContents()
        let encoded = PhotoDragPayload.encode(["/tmp/p1.dng"])
        pb.setString(encoded, forType: .string)

        let secondItemAttr = try #require(layout.layoutAttributesForItem(at: IndexPath(item: 1, section: 0)))
        let itemCenterInCollection = NSPoint(x: secondItemAttr.frame.midX, y: secondItemAttr.frame.midY)
        #expect(collectionView.itemIndexPath(at: itemCenterInCollection) == IndexPath(item: 1, section: 0))

        var recordedClicks: [(index: Int, flags: NSEvent.ModifierFlags)] = []
        collectionView.onItemClick = { index, flags in
            recordedClicks.append((index, flags))
        }
        let itemCenterInWindow = collectionView.convert(itemCenterInCollection, to: nil)

        // Plain click fires on mouseUp
        let plainDown = try #require(NSEvent.mouseEvent(
            with: .leftMouseDown,
            location: itemCenterInWindow,
            modifierFlags: [],
            timestamp: ProcessInfo.processInfo.systemUptime,
            windowNumber: window.windowNumber,
            context: nil,
            eventNumber: 1,
            clickCount: 1,
            pressure: 1.0
        ))
        let plainUp = try #require(NSEvent.mouseEvent(
            with: .leftMouseUp,
            location: itemCenterInWindow,
            modifierFlags: [],
            timestamp: ProcessInfo.processInfo.systemUptime,
            windowNumber: window.windowNumber,
            context: nil,
            eventNumber: 2,
            clickCount: 1,
            pressure: 0.0
        ))
        collectionView.mouseDown(with: plainDown)
        #expect(recordedClicks.isEmpty)
        collectionView.mouseUp(with: plainUp)
        #expect(recordedClicks.count == 1)
        #expect(recordedClicks.last?.index == 1)
        #expect(recordedClicks.last?.flags == [])

        // Cmd-click and Shift-click fire immediately on mouseDown
        let cmdDown = try #require(NSEvent.mouseEvent(
            with: .leftMouseDown,
            location: itemCenterInWindow,
            modifierFlags: [.command],
            timestamp: ProcessInfo.processInfo.systemUptime,
            windowNumber: window.windowNumber,
            context: nil,
            eventNumber: 3,
            clickCount: 1,
            pressure: 1.0
        ))
        collectionView.mouseDown(with: cmdDown)
        #expect(recordedClicks.count == 2)
        #expect(recordedClicks.last?.index == 1)
        #expect(recordedClicks.last?.flags.contains(.command) == true)

        let shiftDown = try #require(NSEvent.mouseEvent(
            with: .leftMouseDown,
            location: itemCenterInWindow,
            modifierFlags: [.shift],
            timestamp: ProcessInfo.processInfo.systemUptime,
            windowNumber: window.windowNumber,
            context: nil,
            eventNumber: 4,
            clickCount: 1,
            pressure: 1.0
        ))
        collectionView.mouseDown(with: shiftDown)
        #expect(recordedClicks.count == 3)
        #expect(recordedClicks.last?.index == 1)
        #expect(recordedClicks.last?.flags.contains(.shift) == true)

        let dropPointInCollection = NSPoint(x: secondItemAttr.frame.maxX - 4, y: secondItemAttr.frame.midY)
        let info = MockDraggingInfo(pasteboard: pb, location: collectionView.convert(dropPointInCollection, to: nil))

        #expect(collectionView.draggingEntered(info) == [])
        #expect(!collectionView.prepareForDragOperation(info))

        isReorderEnabled = true
        #expect(collectionView.draggingEntered(info) == .move)
        #expect(collectionView.prepareForDragOperation(info))
        #expect(collectionView.performDragOperation(info))
        #expect(droppedPaths == ["/tmp/p1.dng"])
        #expect(droppedIndex == 2)

        // Finder file URL drops work through ResizableCollectionView even when album reorder is disabled
        isReorderEnabled = false
        var externalUrls: [URL] = []
        var externalTargets: [Bool] = []
        collectionView.onExternalFileDropTargeted = { externalTargets.append($0) }
        collectionView.onExternalFileDrop = { urls in
            externalUrls = urls
            return true
        }
        let urlPb = NSPasteboard(name: .init("firstproof.urltest.\(UUID().uuidString)"))
        urlPb.clearContents()
        let testUrl = URL(fileURLWithPath: "/tmp/finder_drop.dng")
        urlPb.writeObjects([testUrl as NSURL])
        let urlInfo = MockDraggingInfo(pasteboard: urlPb, location: collectionView.convert(dropPointInCollection, to: nil))
        #expect(collectionView.draggingEntered(urlInfo) == .copy)
        #expect(externalTargets.last == true)
        #expect(collectionView.prepareForDragOperation(urlInfo))
        #expect(collectionView.performDragOperation(urlInfo))
        #expect(externalUrls == [testUrl])
        #expect(externalTargets.last == false)
    }

    @Test("Persists active album across restart and restores custom sequence automatically")
    func testPersistsAndRestoresActiveAlbumAcrossRestart() async throws {
        try await withTempCatalog { vm, db, tempDir, records in
            let p1 = records[0].filePath
            let p2 = records[1].filePath
            let p3 = records[2].filePath

            let sessionScope = LibraryScope.session(folderPath: tempDir.path)
            vm.currentScope = sessionScope
            vm.currentFolderPath = tempDir.path
            vm.selectAlbum(nil)
            #expect(vm.lastActiveAlbum(for: sessionScope) == nil)

            let created = try #require(
                vm.createAlbum(name: "Summer Selects", description: nil, initialPhotoPaths: [p3, p1])
            )
            vm.selectAlbum(created.id)
            #expect(vm.lastActiveAlbum(for: sessionScope) == "Summer Selects")

            vm.updateAlbum(id: created.id, name: "NH Summer 2026", description: "Renamed")
            await vm.awaitPendingAlbumPersistence()
            #expect(vm.lastActiveAlbum(for: sessionScope) == "NH Summer 2026")

            // Simulate closing and relaunching a fresh AppViewModel restoring the session folder + last active album
            let relaunched = AppViewModel(startCatalogScan: false)
            relaunched.hideDerivativeClones = false
            relaunched.rawOnlyFilter = false
            relaunched.currentScope = sessionScope
            let savedAlbumName = relaunched.lastActiveAlbum(for: sessionScope)
            #expect(savedAlbumName == "NH Summer 2026")

            relaunched.openDirectory(
                at: tempDir.path,
                isMain: false,
                preferredPhotoPath: nil,
                restoreAlbumName: savedAlbumName
            )
            let deadline = Date().addingTimeInterval(3.0)
            while (relaunched.activeAlbumId == nil || relaunched.isScanning) && Date() < deadline {
                try await Task.sleep(nanoseconds: 20_000_000)
            }
            #expect(relaunched.activeAlbum?.name == "NH Summer 2026")
            #expect(relaunched.sortOrder == .customSequence)
            #expect(relaunched.filteredPhotos.map(\.filePath) == [p3, p1])
            #expect(!relaunched.filteredPhotos.contains(where: { $0.filePath == p2 }))

            // Returning to All Photos clears the persisted active album
            relaunched.selectAlbum(nil)
            #expect(relaunched.lastActiveAlbum(for: sessionScope) == nil)
            relaunched.activeCatalogTask?.cancel()
            _ = db
        }
    }
}
