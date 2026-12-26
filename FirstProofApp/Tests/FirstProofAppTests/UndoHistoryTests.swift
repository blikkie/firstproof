// SPDX-License-Identifier: MIT
// Copyright 2026 First Proof Developers

import Testing
import Foundation
import FirstProofBridge
@testable import FirstProofApp

@Suite("Undo & Redo History Invariants")
struct UndoHistoryTests {

    @Test("Single edit registration pushes to undo stack and clears redo stack")
    func testSingleEditRegistration() {
        let session = DarkroomSessionHandle()
        let initial = EditSettings.defaultIdentity
        var edited = initial
        edited.exposure = 1.0

        session.loadPhoto(photoId: "/tmp/photo1.cr2", edits: initial, asShotTemperature: 5500, asShotTint: 0)
        #expect(session.recordDiscreteEdit(label: "Exposure +1.00 EV", before: initial, after: edited))
        #expect(session.canUndo())
        #expect(!session.canRedo())
        #expect(session.undoTitle() == "Undo Exposure +1.00 EV")
        #expect(session.undoLabels() == ["Exposure +1.00 EV"])
    }

    @Test("Undo and redo cycle moves edits between stacks and restores values")
    func testUndoRedoLifecycle() {
        let session = DarkroomSessionHandle()
        let e0 = EditSettings.defaultIdentity
        var e1 = e0
        e1.contrast = 20.0

        session.loadPhoto(photoId: "/tmp/photo1.cr2", edits: e0, asShotTemperature: 5500, asShotTint: 0)
        #expect(session.recordDiscreteEdit(label: "Contrast +20", before: e0, after: e1))

        let undone = session.undo()
        #expect(undone?.contrast == 0.0)
        #expect(!session.canUndo())
        #expect(session.canRedo())
        #expect(session.redoTitle() == "Redo Contrast +20")

        let redone = session.redo()
        #expect(redone?.contrast == 20.0)
        #expect(session.canUndo())
        #expect(!session.canRedo())
    }

    @Test("Jumping to history index restores target state including Original (As-Shot)")
    func testJumpToHistoryIndex() {
        let session = DarkroomSessionHandle()
        let e0 = EditSettings.defaultIdentity
        var e1 = e0
        e1.exposure = 0.5
        var e2 = e1
        e2.contrast = 25.0

        session.loadPhoto(photoId: "/tmp/jump.cr2", edits: e0, asShotTemperature: 5500, asShotTint: 0)
        _ = session.recordDiscreteEdit(label: "Exposure +0.50 EV", before: e0, after: e1)
        _ = session.recordDiscreteEdit(label: "Contrast +25", before: e1, after: e2)

        let original = session.jumpToHistoryIndex(targetUndoLen: 0)
        #expect(original?.exposure == 0.0)
        #expect(original?.contrast == 0.0)
        #expect(session.redoLabels() == ["Exposure +0.50 EV", "Contrast +25"])

        let latest = session.jumpToHistoryIndex(targetUndoLen: 2)
        #expect(latest?.exposure == 0.5)
        #expect(latest?.contrast == 25.0)
    }

    @Test("Photo history stack caps at maximum limit (50 entries)")
    func testMaxPhotoHistoryLimit() {
        let session = DarkroomSessionHandle()
        var current = EditSettings.defaultIdentity
        session.loadPhoto(photoId: "/tmp/cap.cr2", edits: current, asShotTemperature: 5500, asShotTint: 0)

        for i in 1...60 {
            var next = current
            next.exposure = Float(i) * 0.1
            _ = session.recordDiscreteEdit(label: "Step \(i)", before: current, after: next)
            current = next
        }

        let labels = session.undoLabels()
        #expect(labels.count == 50)
        #expect(labels.first == "Step 11")
        #expect(labels.last == "Step 60")
    }

    @Test("Per-photo edit histories remain strictly isolated")
    func testPerPhotoStackIsolation() {
        let session = DarkroomSessionHandle()
        let e0 = EditSettings.defaultIdentity
        var eA = e0
        eA.exposure = 0.5
        var eB = e0
        eB.contrast = 15.0

        session.loadPhoto(photoId: "/tmp/photo_a.cr2", edits: e0, asShotTemperature: 5500, asShotTint: 0)
        _ = session.recordDiscreteEdit(label: "Exposure A", before: e0, after: eA)

        session.loadPhoto(photoId: "/tmp/photo_b.cr2", edits: e0, asShotTemperature: 5500, asShotTint: 0)
        #expect(session.undoLabels().isEmpty)
        _ = session.recordDiscreteEdit(label: "Contrast B", before: e0, after: eB)
        #expect(session.undoLabels() == ["Contrast B"])

        session.loadPhoto(photoId: "/tmp/photo_a.cr2", edits: eA, asShotTemperature: 5500, asShotTint: 0)
        #expect(session.undoLabels() == ["Exposure A"])
    }

    @Test("Slider scrub coalescing on AppViewModel commits one atomic undo step and cancels cleanly")
    @MainActor
    func testSliderScrubCoalescingAndCancel() {
        let vm = AppViewModel(startCatalogScan: false, preferences: CatalogPreferencesStore.ephemeral())
        let path = "/tmp/scrub_test.dng"
        let start = EditSettings.defaultIdentity
        vm.currentlyLoadedPhotoPath = path
        vm.applyEdits(start)
        vm.stageDarkroomSession(photoId: path, edits: start, asShotTemp: 5500, asShotTint: 0)

        vm.beginSliderScrub()
        #expect(vm.hasActiveSliderScrub)
        vm.edits.exposure = 0.4
        vm.edits.exposure = 1.1
        vm.endSliderScrub(actionName: "Exposure (+1.10 EV)")

        #expect(!vm.hasActiveSliderScrub)
        #expect(vm.darkroomSession.undoLabels() == ["Exposure (+1.10 EV)"])

        vm.beginSliderScrub()
        vm.edits.contrast = 45.0
        vm.cancelSliderScrub()
        #expect(!vm.hasActiveSliderScrub)
        #expect(vm.edits.contrast == 0.0)
        #expect(vm.darkroomSession.undoLabels().count == 1)
    }
}
