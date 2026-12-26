// SPDX-License-Identifier: MIT
// Copyright 2026 First Proof Developers

import Testing
import Foundation
import AppKit
import PDFKit
import FirstProofBridge
@testable import FirstProofApp

@Suite("Print Math & Batch Export Resolution Parity")
struct ArchivalOutputParityTests {

    @Test("UniFFI print fit rect, orientation, PDF basename, and extension helpers match shared math")
    func testPrintMathBridgeHelpers() {
        let fit = computePrintFitRect(pageW: 600.0, pageH: 800.0, imgW: 3000, imgH: 2000)
        #expect(abs(fit.width - 600.0) < 0.001)
        #expect(abs(fit.height - 400.0) < 0.001)
        #expect(abs(fit.x - 0.0) < 0.001)
        #expect(abs(fit.y - 200.0) < 0.001)

        var edits = EditSettings.defaultIdentity
        #expect(isLandscapeAfterEdits(width: 3000, height: 2000, edits: edits))
        edits.rotation = 90
        #expect(!isLandscapeAfterEdits(width: 3000, height: 2000, edits: edits))

        #expect(suggestPrintPdfBasename(paths: []) == "firstproof_print")
        #expect(suggestPrintPdfBasename(paths: ["/photos/DSC01234.ARW"]) == "DSC01234")
        #expect(suggestPrintPdfBasename(paths: ["/photos/DSC01234.ARW", "/photos/DSC01235.ARW"]) == "DSC01234_2_photos")

        #expect(ensurePdfExtension(path: "/tmp/2026.05.shoot") == "/tmp/2026.05.shoot.pdf")
        #expect(ensurePdfExtension(path: "/tmp/out.PDF") == "/tmp/out.PDF")
    }

    @Test("Batch export resolves per-photo As-Shot WB, EXIF orientation, and Lensfun toggles for non-selected photos")
    func testResolvePhotoExportParamsForNonSelectedPhoto() throws {
        let tmpJson = FileManager.default.temporaryDirectory
            .appendingPathComponent("firstproof_test_lensfun_\(UUID().uuidString).json")
        let lensfunJson = """
        {
          "cameras": [{"maker":"Canon","model":"EOS R5","mount":"Canon RF","crop_factor":1.0}],
          "lenses": [{
            "maker":"Canon",
            "model":"RF 35mm F1.8 MACRO IS STM",
            "mounts":["Canon RF"],
            "crop_factor":1.0,
            "min_focal":35.0,
            "max_focal":35.0,
            "min_aperture":1.8,
            "max_aperture":22.0,
            "distortion_calib":[{"model":"ptlens","focal_length":35.0,"coefficients":[0.01,-0.02,0.0,1.01]}],
            "tca_calib":[{"focal_length":35.0,"coefficients":[1.0002,0.9998]}],
            "vignetting_calib":[{"focal_length":35.0,"aperture":2.8,"distance":10.0,"coefficients":[-0.4,0.1,0.0]}]
          }]
        }
        """
        try Data(lensfunJson.utf8).write(to: tmpJson)
        defer { try? FileManager.default.removeItem(at: tmpJson) }

        let lensfun = FirstProofLensfun()
        #expect(lensfun.loadJsonFile(path: tmpJson.path))

        let photo = PhotoRecord(
            id: 2,
            filePath: "/tmp/nonexistent_batch_photo.cr2",
            fileName: "nonexistent_batch_photo.cr2",
            fileSize: 1024,
            modifiedTime: 0,
            cameraMake: "Canon",
            cameraModel: "EOS R5",
            lensModel: "RF 35mm F1.8 MACRO IS STM",
            iso: 400,
            aperture: 2.8,
            shutterSpeed: "1/250",
            focalLength: 35.0,
            takenTime: nil,
            latitude: nil,
            longitude: nil,
            title: nil,
            description: nil,
            creator: nil,
            copyright: nil,
            keywords: nil,
            rating: nil,
            status: "none",
            hasXmp: true,
            hasTakeout: false,
            createdAt: 0,
            updatedAt: 0
        )

        var xmpEdits = EditSettings.defaultIdentity
        xmpEdits.exposure = 0.75
        xmpEdits.lensCorrectionEnabled = true
        xmpEdits.tcaCorrectionEnabled = false
        xmpEdits.vignettingCorrectionEnabled = true
        let xmp = XmpDataRecord(
            rating: nil,
            status: "none",
            title: nil,
            description: nil,
            creator: nil,
            copyright: nil,
            keywords: [],
            latitude: nil,
            longitude: nil,
            edits: xmpEdits,
            asShotTemperature: 6200.0,
            asShotTint: 12.0,
            collections: []
        )

        let defaults = BatchExportController.DevelopDefaultsSnapshot(
            defaultAutoDistortion: false,
            defaultAutoTca: true,
            defaultAutoVignetting: false
        )

        // Non-selected modified photo keeps its own exposure and resolves Lensfun gated by its toggles.
        let resolvedCustom = BatchExportController.resolvePhotoExportParams(
            photo: photo,
            activePhotoPath: "/tmp/some_other_photo.cr2",
            activeEdits: .defaultIdentity,
            activeLensCoeffs: nil,
            lensfun: lensfun,
            defaults: defaults,
            xmpOverride: xmp,
            asShotWbOverride: WhiteBalanceResult(temperature: 6200.0, tint: 12.0),
            metadataOverride: nil
        )
        #expect(resolvedCustom.edits.exposure == 0.75)
        let coeffs = try #require(resolvedCustom.lensCoeffs)
        #expect(coeffs.hasDistortion == true)
        #expect(coeffs.hasTca == false)
        #expect(coeffs.hasVignetting == true)

        // Unmodified photo inherits As-Shot WB, EXIF orientation (6 = 90° CW), and default develop toggles.
        let rawMeta = ImageMetadata(
            filePath: photo.filePath,
            cameraMake: "Canon",
            cameraModel: "EOS R5",
            lensModel: "RF 35mm F1.8 MACRO IS STM",
            iso: 400,
            aperture: 2.8,
            shutterSpeed: "1/250",
            focalLength: 35.0,
            takenTime: nil,
            latitude: nil,
            longitude: nil,
            description: nil,
            creator: nil,
            copyright: nil,
            orientation: 6
        )
        let resolvedUnmodified = BatchExportController.resolvePhotoExportParams(
            photo: photo,
            activePhotoPath: "/tmp/some_other_photo.cr2",
            activeEdits: .defaultIdentity,
            activeLensCoeffs: nil,
            lensfun: lensfun,
            defaults: defaults,
            xmpOverride: nil,
            asShotWbOverride: WhiteBalanceResult(temperature: 4850.0, tint: -8.0),
            metadataOverride: rawMeta
        )
        #expect(resolvedUnmodified.edits.temperature == 4850.0)
        #expect(resolvedUnmodified.edits.tint == -8.0)
        #expect(resolvedUnmodified.edits.rotation == 90)
        let defaultCoeffs = try #require(resolvedUnmodified.lensCoeffs)
        #expect(defaultCoeffs.hasDistortion == false)
        #expect(defaultCoeffs.hasTca == true)
        #expect(defaultCoeffs.hasVignetting == false)
    }

    @Test("PrintService.writePdf emits one upright page per target")
    @MainActor
    func testWritePdfMultiPageAndOrientation() throws {
        func makeTwoToneImage(top: NSColor, bottom: NSColor, width: Int, height: Int) -> NSImage {
            let rep = NSBitmapImageRep(
                bitmapDataPlanes: nil,
                pixelsWide: width,
                pixelsHigh: height,
                bitsPerSample: 8,
                samplesPerPixel: 4,
                hasAlpha: true,
                isPlanar: false,
                colorSpaceName: .deviceRGB,
                bytesPerRow: 0,
                bitsPerPixel: 0
            )!
            NSGraphicsContext.saveGraphicsState()
            NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: rep)
            top.setFill()
            NSRect(x: 0, y: height / 2, width: width, height: height / 2).fill()
            bottom.setFill()
            NSRect(x: 0, y: 0, width: width, height: height / 2).fill()
            NSGraphicsContext.restoreGraphicsState()
            let img = NSImage(size: NSSize(width: width, height: height))
            img.addRepresentation(rep)
            return img
        }

        let pdfUrl = FileManager.default.temporaryDirectory
            .appendingPathComponent("firstproof_test_print_\(UUID().uuidString).pdf")
        defer { try? FileManager.default.removeItem(at: pdfUrl) }

        let pages = [
            RenderedPrintPage(
                tempUrl: pdfUrl,
                image: makeTwoToneImage(top: .red, bottom: .blue, width: 200, height: 100),
                pixelWidth: 200,
                pixelHeight: 100
            ),
            RenderedPrintPage(
                tempUrl: pdfUrl,
                image: makeTwoToneImage(top: .green, bottom: .yellow, width: 200, height: 100),
                pixelWidth: 200,
                pixelHeight: 100
            ),
            RenderedPrintPage(
                tempUrl: pdfUrl,
                image: makeTwoToneImage(top: .cyan, bottom: .magenta, width: 200, height: 100),
                pixelWidth: 200,
                pixelHeight: 100
            )
        ]

        let info = NSPrintInfo()
        info.paperSize = NSSize(width: 612, height: 792)
        info.topMargin = 36
        info.bottomMargin = 36
        info.leftMargin = 36
        info.rightMargin = 36
        info.orientation = .landscape

        #expect(PrintService.writePdf(pages: pages, to: pdfUrl, printInfo: info))
        let pdf = try #require(PDFDocument(url: pdfUrl))
        #expect(pdf.pageCount == 3)

        // Render page 1 upright and verify red stays on top and blue on bottom (respectFlipped: true).
        let page1 = try #require(pdf.page(at: 0))
        let thumb = page1.thumbnail(of: NSSize(width: 200, height: 150), for: .mediaBox)
        let tiff = try #require(thumb.tiffRepresentation)
        let rep = try #require(NSBitmapImageRep(data: tiff))
        let topPx = try #require(rep.colorAt(x: rep.pixelsWide / 2, y: rep.pixelsHigh / 2 - 12))
        let botPx = try #require(rep.colorAt(x: rep.pixelsWide / 2, y: rep.pixelsHigh / 2 + 12))
        #expect(topPx.redComponent > 0.7 && topPx.blueComponent < 0.3)
        #expect(botPx.blueComponent > 0.7 && botPx.redComponent < 0.3)
    }
}
