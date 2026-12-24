import SwiftUI
import AppKit
import FirstProofBridge

public struct AsyncThumbnailView: View {
    let filePath: String
    @State private var image: NSImage?
    @State private var fastOperation: Operation? = nil

    public init(filePath: String) {
        self.filePath = filePath
        self._image = State(initialValue: ThumbnailCache.shared.fastCachedImage(for: filePath))
    }

    public var body: some View {
        ZStack {
            Color.black.opacity(0.2) // Neutral letterbox/pillarbox background

            if let image = image {
                Image(nsImage: image)
                    .resizable()
                    .aspectRatio(contentMode: .fit)
            } else {
                ProgressView()
                    .controlSize(.small)
            }
        }
        .clipped()
        .onAppear {
            loadThumbnail()
        }
        .onDisappear {
            // Cancel fast decode if scrolled out; Stage 2 refinement runs deduplicated in ThumbnailCache.
            fastOperation?.cancel()
            fastOperation = nil
        }
        .onReceive(NotificationCenter.default.publisher(for: .thumbnailDidChange)) { note in
            if let targetPath = note.object as? String, targetPath == filePath {
                if let updated = ThumbnailCache.shared.fastCachedImage(for: filePath) {
                    withAnimation(.easeInOut(duration: 0.15)) {
                        self.image = updated
                    }
                } else {
                    loadThumbnail()
                }
            }
        }
        .onChange(of: filePath) { _, newPath in
            fastOperation?.cancel()
            fastOperation = nil
            self.image = ThumbnailCache.shared.fastCachedImage(for: newPath)
            if self.image == nil || !ThumbnailCache.shared.isRefinedThumbnail(for: newPath) {
                loadThumbnail()
            }
        }
    }

    private func loadThumbnail() {
        let targetPath = filePath

        // Fast-path 1: Instant RAM cache hit (0ms, 0 disk I/O)
        if let fastCached = ThumbnailCache.shared.fastCachedImage(for: targetPath) {
            self.image = fastCached
            if ThumbnailCache.shared.isRefinedThumbnail(for: targetPath) {
                return
            }
        }

        fastOperation?.cancel()
        fastOperation = nil

        // STAGE 1: Fully asynchronous background disk & preview extraction
        let fastOp = BlockOperation()
        fastOp.queuePriority = .veryHigh
        fastOp.addExecutionBlock { [weak fastOp] in
            guard let fastOp = fastOp, !fastOp.isCancelled else { return }

            if let fastCached = ThumbnailCache.shared.fastCachedImage(for: targetPath) {
                DispatchQueue.main.async {
                    guard !fastOp.isCancelled else { return }
                    if self.image == nil || ThumbnailCache.shared.isRefinedThumbnail(for: targetPath) {
                        self.image = fastCached
                    }
                }
                if ThumbnailCache.shared.isRefinedThumbnail(for: targetPath) {
                    return
                }
            }

            guard !fastOp.isCancelled else { return }

            // Background check: On-disk rendered thumbnail available (implies refined AgX preview)
            if let diskCached = ThumbnailCache.shared.image(for: targetPath) {
                guard !fastOp.isCancelled else { return }
                DispatchQueue.main.async {
                    guard !fastOp.isCancelled else { return }
                    self.image = diskCached
                }
                return
            }

            guard !fastOp.isCancelled else { return }

            let xmp = readXmp(path: targetPath)

            guard !fastOp.isCancelled else { return }

            // Extract embedded camera JPEG only if no refined thumbnail exists yet
            if self.image == nil,
               let fastImg = ThumbnailCache.extractFastPreview(
                   filePath: targetPath,
                   xmp: xmp,
                   isCancelled: { fastOp.isCancelled }
               ) {
                guard !fastOp.isCancelled else { return }
                ThumbnailCache.shared.setFastCachedImage(fastImg, for: targetPath)
                DispatchQueue.main.async {
                    guard !fastOp.isCancelled else { return }
                    self.image = fastImg
                }
            }

            guard !fastOp.isCancelled else { return }

            // STAGE 2: If photo has custom develop edits, enqueue deduplicated AgX refinement render
            if let xmp = xmp {
                let asShot = getAsShotWhiteBalance(path: targetPath)
                guard !fastOp.isCancelled else { return }

                let hasEdits = editsHasModifications(
                    edits: xmp.edits,
                    asShotTemp: asShot?.temperature ?? 5500.0,
                    asShotTint: asShot?.tint ?? 0.0
                )

                if hasEdits {
                    ThumbnailCache.shared.enqueueRefinementIfNeeded(for: targetPath, edits: xmp.edits)
                }
            }
        }

        self.fastOperation = fastOp
        ThumbnailCache.shared.fastQueue.addOperation(fastOp)
    }
}
