import SwiftUI
import AppKit
import ImageIO
import CryptoKit
import FirstProofBridge

public final class ThumbnailCache {
    public static let shared = ThumbnailCache()
    private let cache = NSCache<NSString, NSImage>()
    public let fastQueue: OperationQueue
    public let renderQueue: OperationQueue
    public let queue: OperationQueue
    public let diskCacheURL: URL
    private let maxDiskCacheBytes: Int64 = 500 * 1024 * 1024 // 500 MB capacity limit
    private let refinedLock = NSLock()
    private var refinedPaths = Set<String>()
    
    public func isRefinedThumbnail(for filePath: String) -> Bool {
        refinedLock.lock()
        defer { refinedLock.unlock() }
        return refinedPaths.contains(filePath)
    }
    
    public func markRefinedThumbnail(for filePath: String) {
        refinedLock.lock()
        defer { refinedLock.unlock() }
        refinedPaths.insert(filePath)
    }
    
    public func clearRefinedThumbnail(for filePath: String) {
        refinedLock.lock()
        defer { refinedLock.unlock() }
        refinedPaths.remove(filePath)
    }
    
    private init() {
        cache.countLimit = 1200
        
        let ioQ = OperationQueue()
        ioQ.name = "photo.firstproof.ioThumbnailQueue"
        ioQ.maxConcurrentOperationCount = 2
        ioQ.qualityOfService = .utility
        self.queue = ioQ
        
        let fastQ = OperationQueue()
        fastQ.name = "photo.firstproof.fastThumbnailQueue"
        fastQ.maxConcurrentOperationCount = 3
        fastQ.qualityOfService = .userInitiated
        self.fastQueue = fastQ
        
        let renderQ = OperationQueue()
        renderQ.name = "photo.firstproof.renderThumbnailQueue"
        renderQ.maxConcurrentOperationCount = 2
        renderQ.qualityOfService = .utility
        self.renderQueue = renderQ
        
        let cachesDir = FileManager.default.urls(for: .cachesDirectory, in: .userDomainMask).first
            ?? URL(fileURLWithPath: NSTemporaryDirectory())
        let thumbDir = cachesDir.appendingPathComponent("photo.firstproof.app/thumbnails", isDirectory: true)
        try? FileManager.default.createDirectory(at: thumbDir, withIntermediateDirectories: true, attributes: nil)
        
        // Migrate legacy LumenBox thumbnail cache if present
        let legacyThumbDir = cachesDir.appendingPathComponent("com.lumenbox.app/thumbnails", isDirectory: true)
        if FileManager.default.fileExists(atPath: legacyThumbDir.path) {
            if let files = try? FileManager.default.contentsOfDirectory(atPath: legacyThumbDir.path) {
                for file in files {
                    let src = legacyThumbDir.appendingPathComponent(file)
                    let dst = thumbDir.appendingPathComponent(file)
                    if !FileManager.default.fileExists(atPath: dst.path) {
                        try? FileManager.default.copyItem(at: src, to: dst)
                    }
                }
            }
        }
        
        self.diskCacheURL = thumbDir
    }
    
    // MARK: - Deterministic Cache Key (SHA-256)
    public static func cacheKey(filePath: String, edits: EditSettings? = nil) -> String {
        var signature = filePath
        if let attrs = try? FileManager.default.attributesOfItem(atPath: filePath),
           let modDate = attrs[.modificationDate] as? Date {
            signature += "_\(modDate.timeIntervalSince1970)"
        }
        if let e = edits {
            signature += "_" + editsCacheSignature(edits: e)
        }
        let digest = SHA256.hash(data: Data(signature.utf8))
        return digest.compactMap { String(format: "%02x", $0) }.joined()
    }
    
    // MARK: - Two-Tier Lookup (RAM -> Disk)
    public func image(for filePath: String, edits: EditSettings? = nil) -> NSImage? {
        let key = ThumbnailCache.cacheKey(filePath: filePath, edits: edits)
        
        // Tier 1: In-memory NSCache
        if let mem = cache.object(forKey: key as NSString) {
            return mem
        }
        if edits == nil, let mem = cache.object(forKey: filePath as NSString) {
            return mem
        }
        
        // Tier 2: Persistent On-Disk Cache
        let fileURL = diskCacheURL.appendingPathComponent("\(key).jpg")
        if FileManager.default.fileExists(atPath: fileURL.path),
           let diskImg = NSImage(contentsOf: fileURL) {
            cache.setObject(diskImg, forKey: key as NSString)
            cache.setObject(diskImg, forKey: filePath as NSString)
            cache.setObject(diskImg, forKey: "fast_\(filePath)" as NSString)
            if edits != nil {
                markRefinedThumbnail(for: filePath)
            }
            
            // Touch modification date asynchronously for LRU tracking
            queue.addOperation {
                try? FileManager.default.setAttributes([.modificationDate: Date()], ofItemAtPath: fileURL.path)
            }
            return diskImg
        }
        
        return nil
    }
    
    public func setImage(_ image: NSImage, for path: String) {
        cache.setObject(image, forKey: path as NSString)
    }
    
    // MARK: - High-Resolution Rendered Intermediate Cache (2560px)
    public func intermediateImage(for filePath: String, edits: EditSettings? = nil) -> NSImage? {
        let key = "inter_" + ThumbnailCache.cacheKey(filePath: filePath, edits: edits)
        
        // Tier 1: In-memory NSCache
        if let mem = cache.object(forKey: key as NSString) {
            return mem
        }
        if edits == nil, let mem = cache.object(forKey: ("inter_" + filePath) as NSString) {
            return mem
        }
        
        // Tier 2: Persistent On-Disk Cache
        let fileURL = diskCacheURL.appendingPathComponent("\(key).jpg")
        if FileManager.default.fileExists(atPath: fileURL.path),
           let diskImg = NSImage(contentsOf: fileURL) {
            cache.setObject(diskImg, forKey: key as NSString)
            if edits == nil {
                cache.setObject(diskImg, forKey: ("inter_" + filePath) as NSString)
            }
            queue.addOperation {
                try? FileManager.default.setAttributes([.modificationDate: Date()], ofItemAtPath: fileURL.path)
            }
            return diskImg
        }
        
        return nil
    }
    
    public func saveIntermediate(_ image: NSImage, for filePath: String, edits: EditSettings? = nil) {
        let key = "inter_" + ThumbnailCache.cacheKey(filePath: filePath, edits: edits)
        cache.setObject(image, forKey: key as NSString)
        if edits == nil {
            cache.setObject(image, forKey: ("inter_" + filePath) as NSString)
        }
        
        let targetURL = diskCacheURL.appendingPathComponent("\(key).jpg")
        let cgImage = image.cgImage(forProposedRect: nil, context: nil, hints: nil)
        
        queue.addOperation { [weak self] in
            guard let self = self else { return }
            if let cgImage {
                let rep = NSBitmapImageRep(cgImage: cgImage)
                if let jpegData = rep.representation(using: .jpeg, properties: [.compressionFactor: 0.90]) {
                    try? jpegData.write(to: targetURL, options: .atomic)
                }
            }
            self.enforceDiskCacheLimitIfNeeded()
        }
    }
    
    // MARK: - Save Edited Thumbnail & Invalidate Views
    public func saveEditedThumbnail(_ image: NSImage, for filePath: String, edits: EditSettings, broadcast: Bool = true) {
        let key = ThumbnailCache.cacheKey(filePath: filePath, edits: edits)
        let baseKey = ThumbnailCache.cacheKey(filePath: filePath, edits: nil)
        let fastKey = "fast_\(filePath)"
        
        // 1. Update in-memory cache across all lookups
        cache.setObject(image, forKey: key as NSString)
        cache.setObject(image, forKey: baseKey as NSString)
        cache.setObject(image, forKey: filePath as NSString)
        cache.setObject(image, forKey: fastKey as NSString)
        markRefinedThumbnail(for: filePath)
        
        // 2. Persist to disk on background queue
        let targetURL = diskCacheURL.appendingPathComponent("\(key).jpg")
        let baseURL = diskCacheURL.appendingPathComponent("\(baseKey).jpg")
        let cgImage = image.cgImage(forProposedRect: nil, context: nil, hints: nil)
        queue.addOperation { [weak self] in
            guard let self = self else { return }
            if let cgImage {
                let rep = NSBitmapImageRep(cgImage: cgImage)
                if let jpegData = rep.representation(using: .jpeg, properties: [.compressionFactor: 0.85]) {
                    try? jpegData.write(to: targetURL, options: .atomic)
                    if targetURL != baseURL {
                        try? jpegData.write(to: baseURL, options: .atomic)
                    }
                }
            }
            self.enforceDiskCacheLimitIfNeeded()
        }
        
        // 3. Post notification on Main Actor if requested
        if broadcast {
            DispatchQueue.main.async {
                NotificationCenter.default.post(name: .thumbnailDidChange, object: filePath)
            }
        }
    }
    
    public func fastCachedImage(for filePath: String) -> NSImage? {
        let fastKey = "fast_\(filePath)"
        if let mem = cache.object(forKey: fastKey as NSString) {
            return mem
        }
        if let mem = cache.object(forKey: filePath as NSString) {
            return mem
        }
        return nil
    }
    
    public func setFastCachedImage(_ image: NSImage, for filePath: String) {
        let fastKey = "fast_\(filePath)"
        cache.setObject(image, forKey: fastKey as NSString)
        cache.setObject(image, forKey: filePath as NSString)
        clearRefinedThumbnail(for: filePath)
    }
    
    public func removeImage(for path: String) {
        let key = ThumbnailCache.cacheKey(filePath: path)
        let interKey = "inter_" + key
        cache.removeObject(forKey: key as NSString)
        cache.removeObject(forKey: path as NSString)
        cache.removeObject(forKey: "fast_\(path)" as NSString)
        cache.removeObject(forKey: interKey as NSString)
        cache.removeObject(forKey: ("inter_" + path) as NSString)
        clearRefinedThumbnail(for: path)
        
        let fileURL = diskCacheURL.appendingPathComponent("\(key).jpg")
        let interURL = diskCacheURL.appendingPathComponent("\(interKey).jpg")
        try? FileManager.default.removeItem(at: fileURL)
        try? FileManager.default.removeItem(at: interURL)
    }
    
    // MARK: - Fast Embedded Preview Extraction (2-5 ms)
    public static func extractFastPreview(
        filePath: String,
        xmp: XmpDataRecord? = nil,
        isCancelled: (() -> Bool)? = nil
    ) -> NSImage? {
        if isCancelled?() == true { return nil }
        var loaded: NSImage? = nil
        var alreadyAppliedExif = false
        
        // 1. Fast-path for RAW photos: Extract embedded camera JPEG preview
        if let data = extractPreview(path: filePath) {
            if isCancelled?() == true { return nil }
            if let src = CGImageSourceCreateWithData(data as CFData, nil) {
                if isCancelled?() == true { return nil }
                if let props = CGImageSourceCopyPropertiesAtIndex(src, 0, nil) as? [String: Any],
                   let orient = props[kCGImagePropertyOrientation as String] as? UInt32,
                   orient > 1 {
                    alreadyAppliedExif = true
                }
                
                let options: [CFString: Any] = [
                    kCGImageSourceCreateThumbnailFromImageAlways: true,
                    kCGImageSourceCreateThumbnailWithTransform: true,
                    kCGImageSourceThumbnailMaxPixelSize: 320,
                    kCGImageSourceShouldCacheImmediately: true
                ]
                if let cgThumb = CGImageSourceCreateThumbnailAtIndex(src, 0, options as CFDictionary) {
                    loaded = NSImage(cgImage: cgThumb, size: NSSize(width: cgThumb.width, height: cgThumb.height))
                }
            }
        }
        
        if isCancelled?() == true { return nil }
        
        // 2. Fallback for non-RAW images (JPEGs, PNGs)
        if loaded == nil {
            let url = URL(fileURLWithPath: filePath) as CFURL
            if let src = CGImageSourceCreateWithURL(url, nil) {
                if isCancelled?() == true { return nil }
                let options: [CFString: Any] = [
                    kCGImageSourceCreateThumbnailFromImageAlways: true,
                    kCGImageSourceCreateThumbnailWithTransform: true,
                    kCGImageSourceThumbnailMaxPixelSize: 320,
                    kCGImageSourceShouldCacheImmediately: true
                ]
                if let cgThumb = CGImageSourceCreateThumbnailAtIndex(src, 0, options as CFDictionary) {
                    loaded = NSImage(cgImage: cgThumb, size: NSSize(width: cgThumb.width, height: cgThumb.height))
                    alreadyAppliedExif = true
                }
            }
        }
        
        if isCancelled?() == true { return nil }
        
        // 3. Apply rotation / flips from XMP or EXIF
        if var base = loaded {
            let meta = extractMetadata(path: filePath)
            let exifDec = meta?.orientation.map { decodeExifOrientation(orientation: $0) }
            let exifRot = Int(exifDec?.rotation ?? 0)
            let exifFlipH = exifDec?.flipHorizontal ?? false
            let exifFlipV = exifDec?.flipVertical ?? false
            
            let hasUserOverride = (xmp?.edits.rotation != nil && xmp!.edits.rotation != 0) ||
                                  (xmp?.edits.flipHorizontal == true) ||
                                  (xmp?.edits.flipVertical == true)
            
            let targetRot = hasUserOverride ? Int(xmp?.edits.rotation ?? 0) : exifRot
            let targetFlipH = hasUserOverride ? (xmp?.edits.flipHorizontal ?? false) : exifFlipH
            let targetFlipV = hasUserOverride ? (xmp?.edits.flipVertical ?? false) : exifFlipV
            
            let currentRot = alreadyAppliedExif ? exifRot : 0
            let currentFlipH = alreadyAppliedExif ? exifFlipH : false
            let currentFlipV = alreadyAppliedExif ? exifFlipV : false
            
            let deltaRot = (targetRot - currentRot + 360) % 360
            let deltaFlipH = targetFlipH != currentFlipH
            let deltaFlipV = targetFlipV != currentFlipV
            
            if deltaRot != 0 || deltaFlipH || deltaFlipV {
                if isCancelled?() == true { return nil }
                base = base.transformed(rotationDegrees: CGFloat(deltaRot), flipH: deltaFlipH, flipV: deltaFlipV)
                loaded = base
            }
        }
        
        return loaded
    }
    
    // MARK: - LRU Cache Eviction
    private func enforceDiskCacheLimitIfNeeded() {
        let fm = FileManager.default
        guard let enumerator = fm.enumerator(
            at: diskCacheURL,
            includingPropertiesForKeys: [.fileSizeKey, .contentModificationDateKey],
            options: [.skipsHiddenFiles]
        ) else { return }
        
        var files: [(url: URL, size: Int64, date: Date)] = []
        var totalBytes: Int64 = 0
        
        for case let fileURL as URL in enumerator {
            if let res = try? fileURL.resourceValues(forKeys: [.fileSizeKey, .contentModificationDateKey]),
               let size = res.fileSize,
               let date = res.contentModificationDate {
                let s = Int64(size)
                totalBytes += s
                files.append((fileURL, s, date))
            }
        }
        
        if totalBytes > maxDiskCacheBytes {
            files.sort { $0.date < $1.date } // Oldest first
            let targetBytes = Int64(Double(maxDiskCacheBytes) * 0.8) // Prune oldest 20%
            var currentBytes = totalBytes
            for f in files {
                if currentBytes <= targetBytes { break }
                try? fm.removeItem(at: f.url)
                currentBytes -= f.size
            }
        }
    }
}

public struct AsyncThumbnailView: View {
    let filePath: String
    @State private var image: NSImage?
    @State private var fastOperation: Operation? = nil
    @State private var renderOperation: Operation? = nil
    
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
            // Cancel background decode if scrolled out of viewport
            fastOperation?.cancel()
            fastOperation = nil
            renderOperation?.cancel()
            renderOperation = nil
        }
        .onReceive(NotificationCenter.default.publisher(for: .thumbnailDidChange)) { note in
            if let targetPath = note.object as? String, targetPath == filePath {
                if let updated = ThumbnailCache.shared.fastCachedImage(for: filePath) {
                    self.image = updated
                } else {
                    loadThumbnail()
                }
            }
        }
        .onChange(of: filePath) { _, newPath in
            fastOperation?.cancel()
            fastOperation = nil
            renderOperation?.cancel()
            renderOperation = nil
            self.image = ThumbnailCache.shared.fastCachedImage(for: newPath)
            if self.image == nil {
                loadThumbnail()
            }
        }
    }
    
    private func loadThumbnail() {
        // Fast-path 1: Instant RAM cache hit (0ms, 0 disk I/O, completely non-blocking)
        if let fastCached = ThumbnailCache.shared.fastCachedImage(for: filePath) {
            self.image = fastCached
            if ThumbnailCache.shared.isRefinedThumbnail(for: filePath) {
                return
            }
        }
        
        // Cancel any pending operations before scheduling new one
        fastOperation?.cancel()
        fastOperation = nil
        renderOperation?.cancel()
        renderOperation = nil
        
        // STAGE 1: Fully asynchronous background disk & preview extraction
        let fastOp = BlockOperation()
        fastOp.queuePriority = .veryHigh
        fastOp.addExecutionBlock { [weak fastOp] in
            guard let fastOp = fastOp, !fastOp.isCancelled else { return }
            
            // Check memory cache again in case another background operation just populated it
            if let fastCached = ThumbnailCache.shared.fastCachedImage(for: filePath) {
                DispatchQueue.main.async {
                    guard !fastOp.isCancelled else { return }
                    if self.image == nil {
                        self.image = fastCached
                    }
                }
                if ThumbnailCache.shared.isRefinedThumbnail(for: filePath) {
                    return
                }
            }
            
            guard !fastOp.isCancelled else { return }
            
            // Background check: Is on-disk cached thumbnail available?
            if let diskCached = ThumbnailCache.shared.image(for: filePath) {
                guard !fastOp.isCancelled else { return }
                DispatchQueue.main.async {
                    guard !fastOp.isCancelled else { return }
                    self.image = diskCached
                }
                return
            }
            
            guard !fastOp.isCancelled else { return }
            
            // Background check: read XMP sidecar if present
            let xmp = readXmp(path: filePath)
            
            guard !fastOp.isCancelled else { return }
            
            // Background extract: embedded camera JPEG preview (with cooperative cancellation)
            if let fastImg = ThumbnailCache.extractFastPreview(
                filePath: filePath,
                xmp: xmp,
                isCancelled: { fastOp.isCancelled }
            ) {
                guard !fastOp.isCancelled else { return }
                ThumbnailCache.shared.setFastCachedImage(fastImg, for: filePath)
                DispatchQueue.main.async {
                    guard !fastOp.isCancelled else { return }
                    self.image = fastImg
                }
            }
            
            guard !fastOp.isCancelled else { return }
            
            // STAGE 2: If photo has custom develop edits, enqueue refinement render
            if let xmp = xmp {
                let asShot = getAsShotWhiteBalance(path: filePath)
                guard !fastOp.isCancelled else { return }
                
                let hasEdits = editsHasModifications(
                    edits: xmp.edits,
                    asShotTemp: asShot?.temperature ?? 5500.0,
                    asShotTint: asShot?.tint ?? 0.0
                )
                
                if hasEdits {
                    DispatchQueue.main.async {
                        guard !fastOp.isCancelled else { return }
                        self.enqueueRefinementRender(edits: xmp.edits)
                    }
                }
            }
        }
        
        self.fastOperation = fastOp
        ThumbnailCache.shared.fastQueue.addOperation(fastOp)
    }
    
    private func enqueueRefinementRender(edits: EditSettings) {
        dispatchPrecondition(condition: .onQueue(.main))
        let renderOp = BlockOperation()
        renderOp.queuePriority = .normal
        renderOp.addExecutionBlock { [weak renderOp] in
            guard let renderOp = renderOp, !renderOp.isCancelled else { return }
            
            // Check if already on disk
            if let cached = ThumbnailCache.shared.image(for: filePath, edits: edits) {
                DispatchQueue.main.async {
                    guard !renderOp.isCancelled else { return }
                    self.image = cached
                }
                return
            }
            
            let key = ThumbnailCache.cacheKey(filePath: filePath, edits: edits)
            let tempThumbPath = ThumbnailCache.shared.diskCacheURL.appendingPathComponent("\(key).jpg").path
            
            guard !renderOp.isCancelled else { return }
            
            let success = exportPhoto(
                inputPath: filePath,
                outputPath: tempThumbPath,
                edits: edits,
                lensCoeffs: nil,
                quality: 80,
                maxDimension: 320,
                colorSpace: nil,
                renderingIntent: nil,
                ultraHdr: false,
                demosaicQuality: nil,
                renderTier: nil
            )
            
            guard !renderOp.isCancelled else { return }
            
            if success, let thumbImg = NSImage(contentsOfFile: tempThumbPath) {
                ThumbnailCache.shared.saveEditedThumbnail(thumbImg, for: filePath, edits: edits, broadcast: false)
                DispatchQueue.main.async {
                    guard !renderOp.isCancelled else { return }
                    withAnimation(.easeInOut(duration: 0.15)) {
                        self.image = thumbImg
                    }
                }
            }
        }
        self.renderOperation = renderOp
        ThumbnailCache.shared.renderQueue.addOperation(renderOp)
    }
}

extension NSImage {
    public func transformed(rotationDegrees: CGFloat, flipH: Bool, flipV: Bool) -> NSImage {
        guard rotationDegrees != 0 || flipH || flipV else { return self }
        
        let rot = Int(rotationDegrees.rounded()) % 360
        let is90or270 = rot == 90 || rot == 270
        let newSize = is90or270 ? NSSize(width: size.height, height: size.width) : size
        
        let newImage = NSImage(size: newSize)
        newImage.lockFocus()
        
        let transform = NSAffineTransform()
        transform.translateX(by: newSize.width / 2.0, yBy: newSize.height / 2.0)
        transform.rotate(byDegrees: -CGFloat(rot))
        transform.scaleX(by: flipH ? -1.0 : 1.0, yBy: flipV ? -1.0 : 1.0)
        transform.translateX(by: -size.width / 2.0, yBy: -size.height / 2.0)
        transform.concat()
        
        draw(at: .zero, from: NSRect(origin: .zero, size: size), operation: .copy, fraction: 1.0)
        
        newImage.unlockFocus()
        return newImage
    }
}

extension Notification.Name {
    public static let thumbnailDidChange = Notification.Name("photo.firstproof.thumbnailDidChange")
}
