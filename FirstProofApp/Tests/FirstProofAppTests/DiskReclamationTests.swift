// SPDX-License-Identifier: MIT
// Copyright 2026 First Proof Developers

import Testing
import Foundation
import FirstProofBridge
@testable import FirstProofApp

private final class TrashedURLRecorder: @unchecked Sendable {
    private let lock = NSLock()
    private var urls: [URL] = []

    func record(_ url: URL) {
        lock.lock()
        urls.append(url)
        lock.unlock()
    }

    var paths: [String] {
        lock.lock()
        defer { lock.unlock() }
        return urls.map(\.path)
    }
}

private enum MockTrashError: Error {
    case permissionDenied
}

@Suite("Story 5.9 Disk Reclamation & Guarded Reject Trashing", .serialized)
@MainActor
struct DiskReclamationTests {

    private func makeTempDir(_ label: String) throws -> URL {
        let dir = FileManager.default.temporaryDirectory
            .appendingPathComponent("firstproof_\(label)_\(UUID().uuidString)", isDirectory: true)
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        return dir
    }

    private func makeIsolatedViewModel(mainLibrary: String) -> AppViewModel {
        let prefs = CatalogPreferencesStore.ephemeral()
        prefs.customMainLibraryPath = mainLibrary
        let vm = AppViewModel(startCatalogScan: false, preferences: prefs)
        vm.hideDerivativeClones = false
        vm.rawOnlyFilter = false
        vm.cameraFilter = nil
        vm.ratingFilter = nil
        vm.statusFilter = nil
        return vm
    }

    @Test("FileTrashService trashes masters, both XMP conventions, and Takeout JSON while skipping sidecars on failure")
    func testTrashMastersAndSidecarsAccountingAndFailureGuard() throws {
        let root = try makeTempDir("trash_service")
        defer { try? FileManager.default.removeItem(at: root) }

        let goodRaw = root.appendingPathComponent("IMG_0001.CR2")
        let stemXmp = root.appendingPathComponent("IMG_0001.xmp")
        let fullXmp = root.appendingPathComponent("IMG_0001.CR2.xmp")
        let takeoutJson = root.appendingPathComponent("IMG_0001.CR2.json")

        let failRaw = root.appendingPathComponent("LOCKED_0002.CR2")
        let failSidecar = root.appendingPathComponent("LOCKED_0002.xmp")
        let failTakeoutJson = root.appendingPathComponent("LOCKED_0002.CR2.json")

        try Data("RAW-DATA-123456".utf8).write(to: goodRaw)
        try Data("XMP-1".utf8).write(to: stemXmp)
        try Data("FULL-XMP-1".utf8).write(to: fullXmp)
        try Data("JSON-1".utf8).write(to: takeoutJson)
        try Data("LOCKED".utf8).write(to: failRaw)
        try Data("LOCKED-XMP".utf8).write(to: failSidecar)
        try Data("LOCKED-JSON".utf8).write(to: failTakeoutJson)

        let recorder = TrashedURLRecorder()
        let result = FileTrashService.trashMastersAndSidecars(
            targets: [
                TrashTargetInput(masterPath: goodRaw.path, extraSidecarPaths: [takeoutJson.path]),
                TrashTargetInput(masterPath: failRaw.path, extraSidecarPaths: [failTakeoutJson.path]),
                TrashTargetInput(masterPath: goodRaw.path),
            ]
        ) { url in
            if url.lastPathComponent == "LOCKED_0002.CR2" {
                throw MockTrashError.permissionDenied
            }
            recorder.record(url)
            try FileManager.default.removeItem(at: url)
        }

        #expect(result.trashedMasterPaths == [goodRaw.path])
        #expect(result.failedPaths == [failRaw.path])
        #expect(result.errorMessages.count == 1)
        #expect(result.reclaimedBytes == UInt64(
            "RAW-DATA-123456".utf8.count
                + "XMP-1".utf8.count
                + "FULL-XMP-1".utf8.count
                + "JSON-1".utf8.count
        ))
        #expect(recorder.paths.contains(goodRaw.path))
        #expect(recorder.paths.contains(stemXmp.path))
        #expect(recorder.paths.contains(fullXmp.path))
        #expect(recorder.paths.contains(takeoutJson.path))
        #expect(FileManager.default.fileExists(atPath: failSidecar.path))
        #expect(FileManager.default.fileExists(atPath: failTakeoutJson.path))

        #expect(!MediaDetectionService.isCameraCardPath("/Volumes/Macintosh HD/Users/test/Photos"))
        #expect(!MediaDetectionService.isCameraCardPath(root.path))
    }

    @Test("evaluateFolderForTrashAfterConsolidation enforces protected roots and non-photo file checks")
    func testFolderEvaluationSafetyInvariants() throws {
        let root = try makeTempDir("eval_folder")
        defer { try? FileManager.default.removeItem(at: root) }

        let mainLib = root.appendingPathComponent("MainLibrary", isDirectory: true)
        try FileManager.default.createDirectory(at: mainLib, withIntermediateDirectories: true)

        // 1. Drained folder with only empty subdirs, .firstproof/, and .DS_Store is safe to trash
        let drainedSession = root.appendingPathComponent("DrainedSession", isDirectory: true)
        let dbDir = drainedSession.appendingPathComponent(".firstproof", isDirectory: true)
        let nestedEmpty = drainedSession.appendingPathComponent("DCIM/100CANON", isDirectory: true)
        try FileManager.default.createDirectory(at: dbDir, withIntermediateDirectories: true)
        try FileManager.default.createDirectory(at: nestedEmpty, withIntermediateDirectories: true)
        try Data("sqlite-index".utf8).write(to: dbDir.appendingPathComponent("catalog.db"))
        try Data("finder".utf8).write(to: drainedSession.appendingPathComponent(".DS_Store"))

        let drainedEval = FileTrashService.evaluateFolderForTrashAfterConsolidation(
            folderPath: drainedSession.path,
            destinationFolder: mainLib.path
        )
        #expect(drainedEval == .safeToTrash)

        // 2. Folder containing a remaining video file stays intact
        let mixedSession = root.appendingPathComponent("MixedSession", isDirectory: true)
        try FileManager.default.createDirectory(at: mixedSession, withIntermediateDirectories: true)
        try Data("video".utf8).write(to: mixedSession.appendingPathComponent("MVI_0100.MOV"))

        let mixedEval = FileTrashService.evaluateFolderForTrashAfterConsolidation(
            folderPath: mixedSession.path,
            destinationFolder: mainLib.path
        )
        #expect(mixedEval == .hasRemainingFiles(count: 1, sampleNames: ["MVI_0100.MOV"]))

        // 3. Protected roots & library overlaps are blocked
        let subInLib = mainLib.appendingPathComponent("2026-09-01", isDirectory: true)
        try FileManager.default.createDirectory(at: subInLib, withIntermediateDirectories: true)

        for protectedPath in [
            "/",
            NSHomeDirectory(),
            (NSHomeDirectory() as NSString).appendingPathComponent("Pictures"),
            mainLib.path,
            subInLib.path,
            root.path,
        ] {
            let eval = FileTrashService.evaluateFolderForTrashAfterConsolidation(
                folderPath: protectedPath,
                destinationFolder: mainLib.path
            )
            if case .unsafeProtectedRoot = eval {
                // Expected
            } else {
                Issue.record("Expected unsafeProtectedRoot for \(protectedPath), got \(eval)")
            }
        }
    }

    @Test("Reject Trash guardrails enforce Rejects filter, fresh selection on filter entry, and minimum 1 selection")
    func testRejectTrashGuardrailsAndMultiSelectFlow() async throws {
        let root = try makeTempDir("reject_trash")
        defer { try? FileManager.default.removeItem(at: root) }

        let mainLib = root.appendingPathComponent("MainLib", isDirectory: true)
        let shootDir = root.appendingPathComponent("Shoot", isDirectory: true)
        try FileManager.default.createDirectory(at: mainLib, withIntermediateDirectories: true)
        try FileManager.default.createDirectory(at: shootDir, withIntermediateDirectories: true)

        let pPick = shootDir.appendingPathComponent("IMG_001.CR2")
        let pReject1 = shootDir.appendingPathComponent("IMG_002.CR2")
        let pReject2 = shootDir.appendingPathComponent("IMG_003.CR2")
        let pReject2Xmp = shootDir.appendingPathComponent("IMG_003.xmp")
        try Data("pick".utf8).write(to: pPick)
        try Data("reject1".utf8).write(to: pReject1)
        try Data("reject2".utf8).write(to: pReject2)
        try Data("<x:xmpmeta/>".utf8).write(to: pReject2Xmp)

        let dbPath = resolveCatalogPath(folderPath: shootDir.path, portable: false)
        let database = try FirstProofDatabase.open(dbPath: dbPath)
        _ = database.indexFolder(folderPath: shootDir.path)

        let vm = makeIsolatedViewModel(mainLibrary: mainLib.path)
        vm.db = database
        vm.photos = [
            PhotoRecord.mock(id: 1, path: pPick.path, status: "pick"),
            PhotoRecord.mock(id: 2, path: pReject1.path, status: "reject"),
            PhotoRecord.mock(id: 3, path: pReject2.path, status: "reject"),
        ]

        // Outside Rejects filter, trashing is strictly blocked even if photos are selected
        vm.selectedPhotoPaths = [pPick.path, pReject1.path]
        #expect(!vm.isInRejectsFilter)
        #expect(!vm.canTrashSelectedRejects)
        let blockedResult = await vm.trashSelectedRejects { _ in
            Issue.record("Trash handler must not run outside Rejects filter")
        }
        #expect(blockedResult.trashedMasterPaths.isEmpty)

        // Switching into Rejects clears prior selection until the user selects inside Rejects
        vm.statusFilter = "reject"
        #expect(vm.isInRejectsFilter)
        #expect(vm.selectedPhotoPaths.isEmpty)
        #expect(!vm.canTrashSelectedRejects)
        #expect(vm.sidebarFilterCounts.picks == 1)
        #expect(vm.sidebarFilterCounts.rejects == 2)

        // Minimum selection is 1: single selection enables Reject Trash
        vm.selectedPhotoPaths = [pReject1.path]
        #expect(vm.canTrashSelectedRejects)
        #expect(vm.selectedRejectsForTrash.map(\.filePath) == [pReject1.path])

        // Multi-select + stale non-reject defense: non-rejects are never included
        vm.selectedPhotoPaths = [pReject1.path, pReject2.path, pPick.path]
        #expect(vm.selectedRejectsForTrash.count == 2)

        let recorder = TrashedURLRecorder()
        let result = await vm.trashSelectedRejects { url in
            recorder.record(url)
            try FileManager.default.removeItem(at: url)
        }

        #expect(result.trashedMasterPaths == [pReject1.path, pReject2.path])
        #expect(recorder.paths.contains(pReject2Xmp.path))
        #expect(!recorder.paths.contains(pPick.path))
        #expect(vm.photos.map(\.filePath) == [pPick.path])
        #expect(vm.selectedPhotoPaths.isEmpty)
        #expect(vm.sidebarFilterCounts.rejects == 0)
        #expect(FileManager.default.fileExists(atPath: pPick.path))

        let dbRemaining = database.getAllPhotos()
        #expect(dbRemaining.map(\.filePath) == [pPick.path])
    }

    @Test("finalizeConsolidatedSourceFolder trashes drained folders and preserves folders with remaining non-photo files")
    func testFinalizeConsolidatedSourceFolderLifecycle() async throws {
        let root = try makeTempDir("finalize_folder")
        defer { try? FileManager.default.removeItem(at: root) }

        let mainLib = root.appendingPathComponent("MainLib", isDirectory: true)
        let drainedDir = root.appendingPathComponent("DrainedShoot", isDirectory: true)
        let mixedDir = root.appendingPathComponent("MixedShoot", isDirectory: true)
        try FileManager.default.createDirectory(at: mainLib, withIntermediateDirectories: true)
        try FileManager.default.createDirectory(at: drainedDir, withIntermediateDirectories: true)
        try FileManager.default.createDirectory(at: mixedDir, withIntermediateDirectories: true)

        let dummyReport = ImportReportRecord(
            totalFound: 1,
            importedCount: 0,
            skippedDuplicates: 1,
            rawOverJpegSuppressed: 0,
            duplicateClonesSuppressed: 0,
            consolidatedSidecars: 0,
            errorCount: 0,
            destinationCatalogPath: mainLib.appendingPathComponent(".firstproof/catalog.db").path,
            errorMessages: [],
            dngConvertedCount: 0,
            reclaimedDuplicateCount: 1,
            reclaimedDuplicateBytes: 100,
            verifiedDuplicateTargets: [],
            transferredPhotos: []
        )

        // 1. Drained whole folder -> trashed and removed from openedFolders
        let vm = makeIsolatedViewModel(mainLibrary: mainLib.path)
        vm.openedFolders = [drainedDir.path, mixedDir.path]
        vm.currentScope = .session(folderPath: drainedDir.path)

        let recorder = TrashedURLRecorder()
        let emptyTrashBatch = TrashBatchResult(
            trashedMasterPaths: [drainedDir.appendingPathComponent("IMG_01.CR2").path],
            reclaimedBytes: 100,
            failedPaths: [],
            errorMessages: []
        )
        let outcome1 = await vm.finalizeConsolidatedSourceFolder(
            sourceFolder: drainedDir.path,
            wasWholeFolder: true,
            report: dummyReport,
            duplicateTrashResult: emptyTrashBatch
        ) { url in
            recorder.record(url)
            try FileManager.default.removeItem(at: url)
        }
        #expect(outcome1 == .trashedFolder)
        #expect(recorder.paths == [drainedDir.path])
        #expect(!vm.openedFolders.contains(drainedDir.path))
        #expect(vm.currentScope == .mainLibrary)

        // 2. Folder with remaining .mov -> stays on disk & in openedFolders, source catalog pruned
        let movFile = mixedDir.appendingPathComponent("clip.mov")
        let dupPhoto = mixedDir.appendingPathComponent("IMG_02.CR2")
        let keepPhoto = mixedDir.appendingPathComponent("IMG_03.CR2")
        try Data("mov".utf8).write(to: movFile)
        try Data("raw2".utf8).write(to: dupPhoto)
        try Data("raw3".utf8).write(to: keepPhoto)
        let mixedDbPath = resolveCatalogPath(folderPath: mixedDir.path, portable: false)
        let mixedDb = try FirstProofDatabase.open(dbPath: mixedDbPath)
        _ = mixedDb.indexFolder(folderPath: mixedDir.path)
        try FileManager.default.removeItem(at: dupPhoto)
        try FileManager.default.removeItem(at: keepPhoto)

        let outcome2 = await vm.finalizeConsolidatedSourceFolder(
            sourceFolder: mixedDir.path,
            wasWholeFolder: true,
            report: dummyReport,
            duplicateTrashResult: TrashBatchResult(
                trashedMasterPaths: [dupPhoto.path],
                reclaimedBytes: 4,
                failedPaths: [],
                errorMessages: []
            )
        ) { url in
            try FileManager.default.removeItem(at: url)
        }
        #expect(outcome2 == .keptWithRemainingFiles(count: 1, sampleNames: ["clip.mov"]))
        #expect(vm.openedFolders.contains(mixedDir.path))
        #expect(FileManager.default.fileExists(atPath: mixedDir.path))
        let rowsAfter = mixedDb.getAllPhotos()
        #expect(rowsAfter.map(\.filePath) == [keepPhoto.path])
    }
}
