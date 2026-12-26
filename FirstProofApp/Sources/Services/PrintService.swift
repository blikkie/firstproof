// SPDX-License-Identifier: MIT
// Copyright 2026 First Proof Developers

import AppKit
import Foundation
import os
import SwiftUI
import FirstProofBridge

public struct PrintPhotoTarget {
    public let photo: PhotoRecord
    public let edits: EditSettings
    public let lensCoeffs: LensCorrectionCoefficientsRecord?

    public init(photo: PhotoRecord, edits: EditSettings, lensCoeffs: LensCorrectionCoefficientsRecord?) {
        self.photo = photo
        self.edits = edits
        self.lensCoeffs = lensCoeffs
    }
}

struct RenderedPrintPage {
    let tempUrl: URL
    let image: NSImage
    let pixelWidth: UInt32
    let pixelHeight: UInt32
}

@MainActor
@Observable
private final class PrintPreparationModel {
    var completed: Int = 0
    let total: Int
    let heading: String
    var onCancel: (() -> Void)?

    init(total: Int, destination: String, onCancel: @escaping () -> Void) {
        self.total = total
        self.heading = total == 1
            ? "Preparing 1 image for \(destination)…"
            : "Preparing \(total) images for \(destination)…"
        self.onCancel = onCancel
    }
}

private struct PrintPreparationSheetView: View {
    let model: PrintPreparationModel

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            Text(model.heading)
                .font(.headline)

            ProgressView(value: Double(model.completed), total: Double(max(1, model.total)))
                .progressViewStyle(.linear)

            HStack {
                Text("Rendered \(model.completed) of \(model.total)")
                    .font(.caption)
                    .foregroundColor(.secondary)
                    .monospacedDigit()
                Spacer()
                Button("Cancel") {
                    model.onCancel?()
                }
                .keyboardShortcut(.cancelAction)
            }
        }
        .padding(20)
        .frame(width: 340)
    }
}

private final class PhotoPrintView: NSView {
    private let pages: [RenderedPrintPage]
    private let pageSize: NSSize

    init(pages: [RenderedPrintPage], pageSize: NSSize) {
        self.pages = pages
        self.pageSize = pageSize
        let totalRect = NSRect(
            x: 0,
            y: 0,
            width: pageSize.width,
            height: pageSize.height * CGFloat(max(1, pages.count))
        )
        super.init(frame: totalRect)
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) {
        fatalError("init(coder:) has not been implemented")
    }

    override var isFlipped: Bool { true }

    override func knowsPageRange(_ range: NSRangePointer) -> Bool {
        range.pointee = NSRange(location: 1, length: max(1, pages.count))
        return true
    }

    override func rectForPage(_ page: Int) -> NSRect {
        let idx = max(0, page - 1)
        return NSRect(x: 0, y: CGFloat(idx) * pageSize.height, width: pageSize.width, height: pageSize.height)
    }

    override func draw(_ dirtyRect: NSRect) {
        guard !pages.isEmpty else { return }
        let currentPage = NSPrintOperation.current?.currentPage ?? 0
        let pageIndices: [Int]
        if currentPage >= 1 && currentPage <= pages.count {
            pageIndices = [currentPage - 1]
        } else {
            pageIndices = pages.indices.filter { rectForPage($0 + 1).intersects(dirtyRect) }
        }
        for idx in pageIndices {
            let page = pages[idx]
            let pageOriginY = CGFloat(idx) * pageSize.height
            let fit = computePrintFitRect(
                pageW: Double(pageSize.width),
                pageH: Double(pageSize.height),
                imgW: page.pixelWidth,
                imgH: page.pixelHeight
            )
            let destRect = NSRect(
                x: fit.x,
                y: pageOriginY + fit.y,
                width: fit.width,
                height: fit.height
            )
            page.image.draw(
                in: destRect,
                from: .zero,
                operation: .sourceOver,
                fraction: 1.0,
                respectFlipped: true,
                hints: nil
            )
        }
    }
}

private final class PrintCleanupDelegate: NSObject {
    private let tempDir: URL
    private var selfRetain: PrintCleanupDelegate?

    init(tempDir: URL) {
        self.tempDir = tempDir
        super.init()
        self.selfRetain = self
    }

    @objc func printOperationDidRun(
        _ printOperation: NSPrintOperation,
        success: Bool,
        contextInfo: UnsafeMutableRawPointer?
    ) {
        PrintService.cleanupDirectory(tempDir)
        selfRetain = nil
    }
}

@MainActor
public enum PrintService {
    public static func printPhotos(
        targets: [PrintPhotoTarget],
        window: NSWindow? = nil
    ) {
        guard !targets.isEmpty else { return }
        let hostWindow = window ?? NSApp.keyWindow
        let cancelLock = OSAllocatedUnfairLock(initialState: false)
        var dismissSheet: ((@escaping () -> Void) -> Void)?
        let model = PrintPreparationModel(total: targets.count, destination: "print") {
            cancelLock.withLock { $0 = true }
            dismissSheet?({})
        }
        dismissSheet = presentPreparationSheet(hostWindow: hostWindow, model: model)

        Task {
            let (tmpDir, pages) = await renderTargets(
                targets,
                isCancelled: { cancelLock.withLock { $0 } },
                onProgress: { completed, _ in
                    model.completed = completed
                }
            )
            let wasCancelled = cancelLock.withLock { $0 }
            let dismiss = dismissSheet
            dismissSheet = nil
            guard !wasCancelled, !pages.isEmpty, let tmpDir else {
                if let tmpDir { cleanupDirectory(tmpDir) }
                dismiss? {
                    if !wasCancelled {
                        showRenderFailureAlert(
                            message: "Unable to prepare images for print.",
                            window: hostWindow
                        )
                    }
                }
                return
            }

            let printInfo = configuredPrintInfo(for: pages, firstTarget: targets[0])
            let printView = PhotoPrintView(pages: pages, pageSize: printableSize(for: printInfo))
            let op = NSPrintOperation(view: printView, printInfo: printInfo)
            op.showsPrintPanel = true
            op.showsProgressPanel = true

            dismiss? {
                if cancelLock.withLock({ $0 }) {
                    cleanupDirectory(tmpDir)
                    return
                }
                if let hostWindow {
                    let delegate = PrintCleanupDelegate(tempDir: tmpDir)
                    op.runModal(
                        for: hostWindow,
                        delegate: delegate,
                        didRun: #selector(PrintCleanupDelegate.printOperationDidRun(_:success:contextInfo:)),
                        contextInfo: nil
                    )
                } else {
                    defer { cleanupDirectory(tmpDir) }
                    _ = op.run()
                }
            }
        }
    }

    public static func savePhotosAsPdf(
        targets: [PrintPhotoTarget],
        window: NSWindow? = nil
    ) {
        guard !targets.isEmpty else { return }
        let hostWindow = window ?? NSApp.keyWindow
        let suggestedBase = suggestPrintPdfBasename(paths: targets.map { $0.photo.filePath })
        let panel = NSSavePanel()
        panel.title = "Save Print as PDF"
        panel.nameFieldStringValue = "\(suggestedBase).pdf"
        panel.allowedContentTypes = [.pdf]
        panel.canCreateDirectories = true
        panel.directoryURL = FileManager.default.urls(for: .documentDirectory, in: .userDomainMask).first

        let proceed: (URL) -> Void = { chosenUrl in
            let finalPath = ensurePdfExtension(path: chosenUrl.path)
            let cancelLock = OSAllocatedUnfairLock(initialState: false)
            var dismissSheet: ((@escaping () -> Void) -> Void)?
            let model = PrintPreparationModel(total: targets.count, destination: "PDF") {
                cancelLock.withLock { $0 = true }
                dismissSheet?({})
            }
            dismissSheet = presentPreparationSheet(hostWindow: hostWindow, model: model)

            Task {
                let (tmpDir, pages) = await renderTargets(
                    targets,
                    isCancelled: { cancelLock.withLock { $0 } },
                    onProgress: { completed, _ in
                        model.completed = completed
                    }
                )
                defer {
                    if let tmpDir { cleanupDirectory(tmpDir) }
                }
                let wasCancelled = cancelLock.withLock { $0 }
                let dismiss = dismissSheet
                dismissSheet = nil
                guard !wasCancelled, !pages.isEmpty else {
                    dismiss? {
                        if !wasCancelled {
                            showRenderFailureAlert(
                                message: "Unable to prepare images for PDF export.",
                                window: hostWindow
                            )
                        }
                    }
                    return
                }

                let printInfo = configuredPrintInfo(for: pages, firstTarget: targets[0])
                let wrote: Bool
                if cancelLock.withLock({ $0 }) {
                    wrote = true
                } else {
                    wrote = writePdf(pages: pages, to: URL(fileURLWithPath: finalPath), printInfo: printInfo)
                }
                dismiss? {
                    if !wrote {
                        showRenderFailureAlert(
                            message: "Unable to write PDF to the selected destination.",
                            window: hostWindow
                        )
                    }
                }
            }
        }

        if let hostWindow {
            panel.beginSheetModal(for: hostWindow) { response in
                if response == .OK, let url = panel.url {
                    DispatchQueue.main.async {
                        proceed(url)
                    }
                }
            }
        } else if panel.runModal() == .OK, let url = panel.url {
            proceed(url)
        }
    }

    private static func presentPreparationSheet(
        hostWindow: NSWindow?,
        model: PrintPreparationModel
    ) -> (@escaping () -> Void) -> Void {
        let hosting = NSHostingController(rootView: PrintPreparationSheetView(model: model))
        let panel = NSPanel(contentViewController: hosting)
        panel.styleMask = [.titled]
        panel.title = "First Proof"
        panel.isReleasedWhenClosed = false
        panel.setContentSize(NSSize(width: 340, height: 112))

        var didDismiss = false
        var pendingCompletion: (() -> Void)?

        let teardown: () -> Void = {
            panel.contentViewController = nil
            model.onCancel = nil
            let completion = pendingCompletion
            pendingCompletion = nil
            completion?()
        }

        if let hostWindow {
            hostWindow.beginSheet(panel) { _ in
                teardown()
            }
        } else {
            panel.center()
            panel.makeKeyAndOrderFront(nil)
        }

        return { [weak hostWindow] completion in
            guard !didDismiss else {
                completion()
                return
            }
            didDismiss = true
            pendingCompletion = completion
            if let hostWindow {
                hostWindow.endSheet(panel)
            } else {
                panel.close()
                teardown()
            }
        }
    }

    private static func showRenderFailureAlert(message: String, window: NSWindow?) {
        let alert = NSAlert()
        alert.alertStyle = .warning
        alert.messageText = message
        alert.addButton(withTitle: "OK")
        if let window {
            alert.beginSheetModal(for: window)
        } else {
            alert.runModal()
        }
    }

    @discardableResult
    static func writePdf(
        pages: [RenderedPrintPage],
        to destinationUrl: URL,
        printInfo basePrintInfo: NSPrintInfo
    ) -> Bool {
        guard !pages.isEmpty else { return false }
        let printInfo = (basePrintInfo.copy() as? NSPrintInfo) ?? NSPrintInfo()
        printInfo.jobDisposition = .save
        printInfo.dictionary()[NSPrintInfo.AttributeKey.jobSavingURL] = destinationUrl
        let printView = PhotoPrintView(pages: pages, pageSize: printableSize(for: printInfo))
        let op = NSPrintOperation(view: printView, printInfo: printInfo)
        op.showsPrintPanel = false
        op.showsProgressPanel = false
        return op.run()
    }

    private static func configuredPrintInfo(for pages: [RenderedPrintPage], firstTarget: PrintPhotoTarget) -> NSPrintInfo {
        let info = (NSPrintInfo.shared.copy() as? NSPrintInfo) ?? NSPrintInfo()
        info.horizontalPagination = .fit
        info.verticalPagination = .fit
        info.isHorizontallyCentered = true
        info.isVerticallyCentered = true
        let first = pages[0]
        // Rendered TIFF already has crop & rotation applied; fall back to edit-aware check if dimensions absent.
        let landscape = first.pixelWidth > 0 && first.pixelHeight > 0
            ? first.pixelWidth >= first.pixelHeight
            : isLandscapeAfterEdits(width: 1, height: 1, edits: firstTarget.edits)
        info.orientation = landscape ? .landscape : .portrait
        return info
    }

    private static func printableSize(for info: NSPrintInfo) -> NSSize {
        let bounds = info.imageablePageBounds
        if bounds.width > 10 && bounds.height > 10 {
            return bounds.size
        }
        return NSSize(
            width: max(1, info.paperSize.width - info.leftMargin - info.rightMargin),
            height: max(1, info.paperSize.height - info.topMargin - info.bottomMargin)
        )
    }

    private static func renderTargets(
        _ targets: [PrintPhotoTarget],
        isCancelled: @escaping @Sendable () -> Bool,
        onProgress: @escaping @MainActor (Int, Int) -> Void
    ) async -> (URL?, [RenderedPrintPage]) {
        await Task.detached(priority: .userInitiated) {
            let tmpDir = FileManager.default.temporaryDirectory
                .appendingPathComponent("firstproof_print_\(UUID().uuidString)")
            do {
                try FileManager.default.createDirectory(at: tmpDir, withIntermediateDirectories: true)
            } catch {
                return (nil, [])
            }

            var rendered: [RenderedPrintPage] = []
            for (idx, target) in targets.enumerated() {
                if isCancelled() {
                    return (tmpDir, [])
                }
                let outUrl = tmpDir.appendingPathComponent("page_\(idx).tiff")
                let ok = exportPhoto(
                    inputPath: target.photo.filePath,
                    outputPath: outUrl.path,
                    edits: target.edits,
                    lensCoeffs: target.lensCoeffs,
                    quality: 100,
                    maxDimension: 4800,
                    colorSpace: .srgb,
                    renderingIntent: .relativeColorimetric,
                    ultraHdr: false,
                    demosaicQuality: .archival,
                    renderTier: .archivalExport
                )
                if isCancelled() {
                    return (tmpDir, [])
                }
                if ok, let img = NSImage(contentsOf: outUrl) {
                    let rep = img.representations.first
                    let pw: UInt32
                    let ph: UInt32
                    if let rep, rep.pixelsWide > 0, rep.pixelsHigh > 0 {
                        pw = UInt32(rep.pixelsWide)
                        ph = UInt32(rep.pixelsHigh)
                    } else {
                        pw = UInt32(max(1, Int(img.size.width)))
                        ph = UInt32(max(1, Int(img.size.height)))
                    }
                    rendered.append(RenderedPrintPage(tempUrl: outUrl, image: img, pixelWidth: pw, pixelHeight: ph))
                }
                let completed = idx + 1
                let total = targets.count
                await MainActor.run {
                    onProgress(completed, total)
                }
            }
            return (tmpDir, rendered)
        }.value
    }

    nonisolated static func cleanupDirectory(_ dir: URL) {
        do {
            try FileManager.default.removeItem(at: dir)
        } catch {
            print("Failed to clean up print temp directory: \(error)")
        }
    }
}

extension AppViewModel {
    private func resolvePrintTargets() async -> [PrintPhotoTarget] {
        let photos = selectedPhotosList
        guard !photos.isEmpty else { return [] }
        let activePath = currentlyLoadedPhotoPath ?? selectedPhoto?.filePath
        let activeEdits = currentEdits
        let activeLensCoeffs = lensCoefficients
        let lensfun = self.lensfun
        let defaults = BatchExportController.DevelopDefaultsSnapshot(preferences: preferences)

        return await Task.detached(priority: .userInitiated) {
            photos.map { photo in
                let resolved = BatchExportController.resolvePhotoExportParams(
                    photo: photo,
                    activePhotoPath: activePath,
                    activeEdits: activeEdits,
                    activeLensCoeffs: activeLensCoeffs,
                    lensfun: lensfun,
                    defaults: defaults
                )
                return PrintPhotoTarget(photo: photo, edits: resolved.edits, lensCoeffs: resolved.lensCoeffs)
            }
        }.value
    }

    public func printSelectedPhotos() {
        guard !selectedPhotosList.isEmpty else { return }
        Task {
            let targets = await resolvePrintTargets()
            PrintService.printPhotos(targets: targets)
        }
    }

    public func saveSelectedPhotosAsPdf() {
        guard !selectedPhotosList.isEmpty else { return }
        Task {
            let targets = await resolvePrintTargets()
            PrintService.savePhotosAsPdf(targets: targets)
        }
    }
}
