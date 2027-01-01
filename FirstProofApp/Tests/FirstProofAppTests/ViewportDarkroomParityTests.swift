// SPDX-License-Identifier: MIT
// Copyright 2026 First Proof Developers

import Testing
import Foundation
import FirstProofBridge
@testable import FirstProofApp

@Suite("Viewport Camera, Copy/Paste Edits & Ghost Tone Curves")
struct ViewportDarkroomParityTests {

    @Test("Double-click zoom targets 200% on Retina and 100% on non-Retina displays")
    func testDoubleClickZoomDisplayScale() {
        let retinaCtrl = ViewportControllerHandle()
        let anchor = CanvasPoint(x: 600, y: 400)
        let retinaCam = retinaCtrl.zoomToDoubleClickAtPoint(
            anchor: anchor,
            canvasW: 1200,
            canvasH: 800,
            imgW: 6000,
            imgH: 4000,
            rotationDeg: 0,
            backingScale: 2.0
        )

        let stdCtrl = ViewportControllerHandle()
        let stdCam = stdCtrl.zoomToDoubleClickAtPoint(
            anchor: anchor,
            canvasW: 1200,
            canvasH: 800,
            imgW: 6000,
            imgH: 4000,
            rotationDeg: 0,
            backingScale: 1.0
        )

        let retina100 = ViewportControllerHandle().zoomTo100(
            canvasW: 1200, canvasH: 800, imgW: 6000, imgH: 4000, rotationDeg: 0, backingScale: 2.0
        ).zoomScale
        let std100 = ViewportControllerHandle().zoomTo100(
            canvasW: 1200, canvasH: 800, imgW: 6000, imgH: 4000, rotationDeg: 0, backingScale: 1.0
        ).zoomScale

        #expect(abs(retinaCam.zoomScale - retina100 * 2.0) < 1e-4)
        #expect(abs(stdCam.zoomScale - std100) < 1e-4)
    }

    @Test("Anchored pinch zoom preserves focal offset and pan stays clamped")
    func testAnchoredPinchAndClampedPan() {
        let ctrl = ViewportControllerHandle()
        let anchor = CanvasPoint(x: 900, y: 200)
        let zoomed = ctrl.zoomAtPoint(factor: 2.5, anchor: anchor, canvasW: 1200, canvasH: 800)
        #expect(abs(zoomed.zoomScale - 2.5) < 1e-4)
        #expect(zoomed.panX < 0)
        #expect(zoomed.panY > 0)

        let clamped = ctrl.panBy(dx: 50_000, dy: -50_000, canvasW: 1200, canvasH: 800)
        #expect(clamped.panX <= 900.1)
        #expect(clamped.panY >= -600.1)

        let fit = ctrl.zoomToFit()
        #expect(fit.zoomScale == 1.0)
        #expect(fit.panX == 0.0)
        #expect(fit.panY == 0.0)
    }

    @Test("Copy/Paste Edits preserves target crop, straighten, rotation, flips, and perspective")
    func testCopyPasteEditsPreservesGeometry() {
        let session = DarkroomSessionHandle()
        var src = EditSettings.defaultIdentity
        src.exposure = 1.15
        src.contrast = 18.0
        src.cropLeft = 0.15
        src.cropRight = 0.85
        src.cropAngle = 3.5
        src.rotation = 90
        src.flipHorizontal = true
        src.perspectiveVertical = 20.0

        session.loadPhoto(photoId: "/tmp/src.cr2", edits: src, asShotTemperature: 5500, asShotTint: 0)
        session.copyRecipe()
        #expect(session.hasCopiedRecipe())

        var dst = EditSettings.defaultIdentity
        dst.cropLeft = 0.05
        dst.cropRight = 0.95
        dst.cropAngle = -1.5
        dst.rotation = 0
        dst.flipHorizontal = false
        dst.perspectiveVertical = -10.0

        session.loadPhoto(photoId: "/tmp/dst.cr2", edits: dst, asShotTemperature: 5500, asShotTint: 0)
        let pasted = session.pasteRecipe(includeGeometry: false)
        #expect(pasted != nil)
        #expect(abs((pasted?.exposure ?? 0) - 1.15) < 1e-4)
        #expect(abs((pasted?.contrast ?? 0) - 18.0) < 1e-4)
        #expect(abs((pasted?.cropLeft ?? 0) - 0.05) < 1e-4)
        #expect(abs((pasted?.cropRight ?? 0) - 0.95) < 1e-4)
        #expect(abs((pasted?.cropAngle ?? 0) - (-1.5)) < 1e-4)
        #expect(pasted?.rotation == 0)
        #expect(pasted?.flipHorizontal == false)
        #expect(abs((pasted?.perspectiveVertical ?? 0) - (-10.0)) < 1e-4)

        // Repeating paste when target already matches recipe is a no-op (returns nil).
        #expect(session.pasteRecipe(includeGeometry: false) == nil)
    }

    @Test("ToneCurveView.isIdentityCurve identifies neutral vs modified curves accurately")
    @MainActor
    func testToneCurveIdentityCheck() {
        let identity = [CurvePointRecord(x: 0.0, y: 0.0), CurvePointRecord(x: 1.0, y: 1.0)]
        #expect(ToneCurveView.isIdentityCurve(identity))

        let modifiedEnd = [CurvePointRecord(x: 0.0, y: 0.08), CurvePointRecord(x: 1.0, y: 1.0)]
        #expect(!ToneCurveView.isIdentityCurve(modifiedEnd))

        let threePoint = [
            CurvePointRecord(x: 0.0, y: 0.0),
            CurvePointRecord(x: 0.5, y: 0.58),
            CurvePointRecord(x: 1.0, y: 1.0),
        ]
        #expect(!ToneCurveView.isIdentityCurve(threePoint))
    }

    @Test("Switching photos via stageDarkroomSession resets zoomScale and panOffset to fit")
    @MainActor
    func testPhotoSwitchResetsZoomAndPan() {
        let vm = AppViewModel(startCatalogScan: false, preferences: CatalogPreferencesStore.ephemeral())
        vm.zoomScale = 3.5
        vm.panOffset = CGPoint(x: 0.4, y: -0.25)

        vm.stageDarkroomSession(
            photoId: "/tmp/next_photo.cr2",
            edits: EditSettings.defaultIdentity,
            asShotTemp: 5500,
            asShotTint: 0
        )

        #expect(vm.zoomScale == 1.0)
        #expect(vm.panOffset == .zero)
    }

    @Test("Keyboard/menu zoom keeps AppViewModel.viewportController synchronized for subsequent pan")
    @MainActor
    func testKeyboardZoomKeepsViewportControllerInSync() {
        let vm = AppViewModel(startCatalogScan: false, preferences: CatalogPreferencesStore.ephemeral())
        vm.lastCanvasLogicalSize = CGSize(width: 1200, height: 800)
        vm.zoomScale100 = 2.5

        vm.zoomTo100()
        #expect(abs(vm.viewportController.camera().zoomScale - 2.5) < 1e-4)

        let panned = vm.viewportController.panBy(dx: 120, dy: -80, canvasW: 1200, canvasH: 800)
        #expect(abs(panned.zoomScale - 2.5) < 1e-4)
        #expect(abs(panned.panX - 120.0) < 1e-4)
        #expect(abs(panned.panY - (-80.0)) < 1e-4)

        vm.zoomIn()
        #expect(vm.viewportController.camera().zoomScale > 2.5)

        vm.zoomToFit()
        #expect(vm.viewportController.camera().zoomScale == 1.0)
        #expect(vm.viewportController.camera().panX == 0.0)
    }

    @Test("Shared darkroom_math helpers cover clockwise color wheel, tone curve editing, and EV zone readout")
    func testSharedDarkroomMathFfiParity() {
        let pt = hueSatToWheelXy(hue: 90, saturation: 50, width: 120, height: 120, insetPx: 6.0, clockwise: true)
        #expect(pt.y > 60.0)
        let polar = wheelXyToHueSat(x: pt.x, y: pt.y, width: 120, height: 120, insetPx: 6.0, clockwise: true)
        #expect(abs(polar.hue - 90.0) < 0.25)
        #expect(abs(polar.saturation - 50.0) < 0.25)

        let base = [CurvePointRecord(x: 0.0, y: 0.0), CurvePointRecord(x: 1.0, y: 1.0)]
        let inserted = insertCurvePoint(points: base, x: 0.5, y: 0.35)
        #expect(inserted.points.count == 3)
        #expect(inserted.insertedIndex == 1)

        let hit = hitTestCurvePoint(points: inserted.points, px: 100, py: 130, width: 200, height: 200, radiusPx: 20)
        #expect(hit == 1)

        let moved = moveCurvePoint(points: inserted.points, index: 1, nx: 0.6, ny: 0.7)
        #expect(abs(moved[1].x - 0.6) < 1e-4)
        #expect(abs(moved[1].y - 0.7) < 1e-4)

        let deleted = deleteOrResetCurvePoint(points: moved, index: 1)
        #expect(deleted.count == 2)

        let resetStart = deleteOrResetCurvePoint(
            points: [CurvePointRecord(x: 0.0, y: 0.2), CurvePointRecord(x: 1.0, y: 1.0)],
            index: 0
        )
        #expect(resetStart[0].y == 0.0)

        let zoneMid = evZoneReadout(frac: 8.0 / 12.0)
        #expect(zoneMid.zone == "Zone V")
        #expect(zoneMid.ev == "+0.0 EV")
    }
}
