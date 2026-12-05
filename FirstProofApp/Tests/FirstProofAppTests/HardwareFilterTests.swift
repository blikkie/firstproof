// SPDX-License-Identifier: MIT
// Copyright 2026 First Proof Developers

import Testing
import Foundation
import FirstProofBridge
@testable import FirstProofApp

@Suite("Story 5.3 Hardware Filtering & Grid Format Triage", .serialized)
@MainActor
struct HardwareFilterTests {

    private func withCleanViewModel(_ body: (AppViewModel) -> Void) {
        let defaults = UserDefaults.standard
        let savedRawOnly = defaults.object(forKey: "rawOnlyFilter")
        let savedHideClones = defaults.object(forKey: "hideDerivativeClones")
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
        }

        let vm = AppViewModel()
        vm.hideDerivativeClones = false
        vm.rawOnlyFilter = false
        vm.cameraFilter = nil
        vm.ratingFilter = nil
        vm.statusFilter = nil
        body(vm)
    }

    @Test("Aggregates camera counts sorted descending by count and deduplicates make/model")
    func testCameraCountAggregationAndOrdering() {
        withCleanViewModel { vm in
            vm.photos = [
                PhotoRecord.mock(id: 1, path: "/tmp/s1.arw", cameraMake: "Sony", cameraModel: "ILCE-7M4"),
                PhotoRecord.mock(id: 2, path: "/tmp/s2.arw", cameraMake: "Sony", cameraModel: "ILCE-7M4"),
                PhotoRecord.mock(id: 3, path: "/tmp/s3.jpg", cameraMake: "Sony", cameraModel: "ILCE-7M4"),
                PhotoRecord.mock(id: 4, path: "/tmp/c1.cr2", cameraMake: "Canon", cameraModel: "Canon EOS 5D Mark IV"),
                PhotoRecord.mock(id: 5, path: "/tmp/c2.jpg", cameraMake: nil, cameraModel: "Canon EOS 5D Mark IV"),
                PhotoRecord.mock(id: 6, path: "/tmp/f1.raf", cameraMake: "FUJIFILM", cameraModel: "X100V"),
                PhotoRecord.mock(id: 7, path: "/tmp/unknown.dng", cameraMake: nil, cameraModel: nil)
            ]

            #expect(vm.cameraCounts == [
                CameraCountRecord(cameraName: "Sony ILCE-7M4", count: 3),
                CameraCountRecord(cameraName: "Canon EOS 5D Mark IV", count: 2),
                CameraCountRecord(cameraName: "FUJIFILM X100V", count: 1)
            ])

            vm.rawOnlyFilter = true
            #expect(vm.cameraCounts == [
                CameraCountRecord(cameraName: "Sony ILCE-7M4", count: 2),
                CameraCountRecord(cameraName: "Canon EOS 5D Mark IV", count: 1),
                CameraCountRecord(cameraName: "FUJIFILM X100V", count: 1)
            ])
        }
    }

    @Test("RAW Only toggle hides raster JPEGs while preserving camera RAW negatives")
    func testRawOnlyFilter() {
        withCleanViewModel { vm in
            let raw1 = PhotoRecord.mock(id: 1, path: "/tmp/IMG_1001.CR2")
            let jpg1 = PhotoRecord.mock(id: 2, path: "/tmp/IMG_1002.JPG")
            let dng1 = PhotoRecord.mock(id: 3, path: "/tmp/PXL_1003.dng")
            let png1 = PhotoRecord.mock(id: 4, path: "/tmp/export_1004.png")

            vm.photos = [raw1, jpg1, dng1, png1]
            #expect(vm.filteredPhotos.count == 4)

            vm.rawOnlyFilter = true
            #expect(vm.filteredPhotos.map(\.filePath) == ["/tmp/IMG_1001.CR2", "/tmp/PXL_1003.dng"])

            vm.rawOnlyFilter = false
            #expect(vm.filteredPhotos.count == 4)
        }
    }

    @Test("Composes camera, RAW Only, rating, and status filters together")
    func testCombinedHardwareAndCullingFilters() {
        withCleanViewModel { vm in
            vm.photos = [
                PhotoRecord.mock(id: 1, path: "/tmp/a1.arw", rating: 5, status: "pick", cameraMake: "Sony", cameraModel: "ILCE-7M4"),
                PhotoRecord.mock(id: 2, path: "/tmp/a2.jpg", rating: 5, status: "pick", cameraMake: "Sony", cameraModel: "ILCE-7M4"),
                PhotoRecord.mock(id: 3, path: "/tmp/a3.arw", rating: 3, status: "pick", cameraMake: "Sony", cameraModel: "ILCE-7M4"),
                PhotoRecord.mock(id: 4, path: "/tmp/b1.cr2", rating: 5, status: "pick", cameraMake: "Canon", cameraModel: "Canon EOS R5")
            ]

            vm.cameraFilter = "Sony ILCE-7M4"
            #expect(vm.filteredPhotos.map(\.filePath) == ["/tmp/a1.arw", "/tmp/a2.jpg", "/tmp/a3.arw"])

            vm.rawOnlyFilter = true
            #expect(vm.filteredPhotos.map(\.filePath) == ["/tmp/a1.arw", "/tmp/a3.arw"])

            vm.ratingFilter = 5
            vm.statusFilter = "pick"
            #expect(vm.filteredPhotos.map(\.filePath) == ["/tmp/a1.arw"])

            vm.clearAllFilters()
            #expect(vm.filteredPhotos.map(\.filePath) == ["/tmp/a1.arw", "/tmp/a3.arw", "/tmp/b1.cr2"])
        }
    }

    @Test("Reconciles selectedPhoto and selectedPhotoPaths when active filter hides selection")
    func testSelectionReconciliationOnFilterChange() {
        withCleanViewModel { vm in
            let sonyRaw = PhotoRecord.mock(id: 1, path: "/tmp/sony.arw", cameraMake: "Sony", cameraModel: "ILCE-7M4")
            let canonJpg = PhotoRecord.mock(id: 2, path: "/tmp/canon.jpg", cameraMake: "Canon", cameraModel: "Canon EOS 60D")
            vm.photos = [sonyRaw, canonJpg]
            vm.selectedPhoto = canonJpg
            vm.selectedPhotoPaths = [sonyRaw.filePath, canonJpg.filePath]

            vm.rawOnlyFilter = true
            #expect(vm.selectedPhotoPaths == [sonyRaw.filePath])
            #expect(vm.selectedPhoto?.filePath == sonyRaw.filePath)

            vm.cameraFilter = "Canon EOS 60D"
            #expect(vm.filteredPhotos.isEmpty)
            #expect(vm.selectedPhoto == nil)
            #expect(vm.selectedPhotoPaths.isEmpty)
            #expect(vm.previewImage == nil)
            #expect(vm.rawPreviewRecord == nil)
        }
    }

    @Test("Sidebar camera helper truncates to top 5, pins active selection, and supports Show all")
    func testVisibleSidebarCamerasTruncationAndPinning() {
        let cameras = (1...7).map { idx in
            CameraCountRecord(cameraName: "Camera \(idx)", count: UInt32(100 - idx))
        }

        let topFive = AppViewModel.visibleSidebarCameras(
            from: cameras.prefix(4).map { $0 },
            activeFilter: nil,
            showAll: false,
            limit: 5
        )
        #expect(topFive.displayed.count == 4)
        #expect(topFive.totalCount == 4)
        #expect(!topFive.hasOverflow)

        let truncated = AppViewModel.visibleSidebarCameras(
            from: cameras,
            activeFilter: nil,
            showAll: false,
            limit: 5
        )
        #expect(truncated.displayed.count == 5)
        #expect(truncated.totalCount == 7)
        #expect(truncated.hasOverflow)

        let pinnedOutsideTopFive = AppViewModel.visibleSidebarCameras(
            from: cameras,
            activeFilter: "Camera 7",
            showAll: false,
            limit: 5
        )
        #expect(pinnedOutsideTopFive.displayed.count == 6)
        #expect(pinnedOutsideTopFive.displayed.last?.cameraName == "Camera 7")
        #expect(pinnedOutsideTopFive.hasOverflow)

        let syntheticZero = AppViewModel.visibleSidebarCameras(
            from: cameras,
            activeFilter: "Hidden Camera",
            showAll: false,
            limit: 5
        )
        #expect(syntheticZero.totalCount == 8)
        #expect(syntheticZero.displayed.last == CameraCountRecord(cameraName: "Hidden Camera", count: 0))

        let expandedAll = AppViewModel.visibleSidebarCameras(
            from: cameras,
            activeFilter: nil,
            showAll: true,
            limit: 5
        )
        #expect(expandedAll.displayed.count == 7)
        #expect(expandedAll.hasOverflow)
    }
}
