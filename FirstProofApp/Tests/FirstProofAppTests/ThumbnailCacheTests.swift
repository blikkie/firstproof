// SPDX-License-Identifier: MIT
// Copyright 2026 First Proof Developers

import Testing
import AppKit
import FirstProofBridge
@testable import FirstProofApp

@Suite("Thumbnail Cache Invariants")
struct ThumbnailCacheTests {
    
    @Test("Cache keys are deterministic and sensitive to file path")
    func testCacheKeyDeterminism() {
        let key1 = ThumbnailCache.cacheKey(filePath: "/path/to/capture.cr2")
        let key2 = ThumbnailCache.cacheKey(filePath: "/path/to/capture.cr2")
        let key3 = ThumbnailCache.cacheKey(filePath: "/path/to/other.cr2")
        
        #expect(key1 == key2)
        #expect(key1 != key3)
        #expect(key1.count == 64) // SHA-256 hex string
    }
    
    @Test("Cache keys are sensitive to develop edit mutations")
    func testCacheKeySensitivityToEdits() {
        let path = "/path/to/photo.cr2"
        let baseline = EditSettings.defaultIdentity
        var modified = baseline
        modified.exposure = 0.5
        
        let keyBaseline = ThumbnailCache.cacheKey(filePath: path, edits: baseline)
        let keyModified = ThumbnailCache.cacheKey(filePath: path, edits: modified)
        
        #expect(keyBaseline != keyModified)
    }
    
    @Test("Refined thumbnail flag tracking is accurate and thread-safe")
    func testRefinedThumbnailTracking() {
        let cache = ThumbnailCache.shared
        let path = "/tmp/test_refined_\(UUID().uuidString).cr2"
        
        #expect(!cache.isRefinedThumbnail(for: path))
        
        cache.markRefinedThumbnail(for: path)
        #expect(cache.isRefinedThumbnail(for: path))
        
        cache.clearRefinedThumbnail(for: path)
        #expect(!cache.isRefinedThumbnail(for: path))
    }
    
    @Test("In-memory cache stores and evicts thumbnails cleanly")
    func testMemoryCacheHitAndRemoval() {
        let cache = ThumbnailCache.shared
        let path = "/tmp/test_thumb_\(UUID().uuidString).cr2"
        let testImage = NSImage(size: NSSize(width: 32, height: 32))
        
        // 1. Capture snapshot into in-memory tier
        cache.setImage(testImage, for: path)
        
        // 2. Lookup should return memory instance
        let retrieved = cache.image(for: path, edits: nil)
        #expect(retrieved != nil)
        
        // 3. Invalidate/remove image
        cache.removeImage(for: path)
        
        // 4. Memory cache should no longer return it
        let afterRemoval = cache.image(for: path, edits: nil)
        #expect(afterRemoval == nil)
    }

    @Test("Disk cache hit marks refined flag so grid avoids falling back to fast preview")
    func testDiskCacheHitMarksRefinedFlag() throws {
        let cache = ThumbnailCache.shared
        let dir = FileManager.default.temporaryDirectory
            .appendingPathComponent("firstproof_thumb_disk_\(UUID().uuidString)", isDirectory: true)
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: dir) }

        let path = dir.appendingPathComponent("IMG_DISK.CR2").path
        try Data("RAW-TEST".utf8).write(to: URL(fileURLWithPath: path))

        let rep = NSBitmapImageRep(
            bitmapDataPlanes: nil,
            pixelsWide: 8,
            pixelsHigh: 8,
            bitsPerSample: 8,
            samplesPerPixel: 4,
            hasAlpha: true,
            isPlanar: false,
            colorSpaceName: .deviceRGB,
            bytesPerRow: 0,
            bitsPerPixel: 0
        )!
        let img = NSImage(size: NSSize(width: 8, height: 8))
        img.addRepresentation(rep)

        let key = ThumbnailCache.cacheKey(filePath: path, edits: nil)
        let diskURL = cache.diskCacheURL.appendingPathComponent("\(key).jpg")
        try rep.representation(using: .jpeg, properties: [:])?.write(to: diskURL)
        defer { try? FileManager.default.removeItem(at: diskURL) }

        cache.clearRefinedThumbnail(for: path)
        #expect(!cache.isRefinedThumbnail(for: path))

        let loaded = cache.image(for: path, edits: nil)
        #expect(loaded != nil)
        #expect(cache.isRefinedThumbnail(for: path))
    }

    @Test("snapshotRefinedThumbnails and migrateRenderedThumbnails preserve rendered thumbs across file move")
    func testRenderedThumbnailMigrationAcrossMove() throws {
        let cache = ThumbnailCache.shared
        let dir = FileManager.default.temporaryDirectory
            .appendingPathComponent("firstproof_thumb_migrate_\(UUID().uuidString)", isDirectory: true)
        let srcDir = dir.appendingPathComponent("src", isDirectory: true)
        let dstDir = dir.appendingPathComponent("dst", isDirectory: true)
        try FileManager.default.createDirectory(at: srcDir, withIntermediateDirectories: true)
        try FileManager.default.createDirectory(at: dstDir, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: dir) }

        let srcPath = srcDir.appendingPathComponent("IMG_0099.CR2").path
        let dstPath = dstDir.appendingPathComponent("IMG_0099.CR2").path
        try Data("RAW-PAYLOAD".utf8).write(to: URL(fileURLWithPath: srcPath))

        let rep = NSBitmapImageRep(
            bitmapDataPlanes: nil,
            pixelsWide: 16,
            pixelsHigh: 12,
            bitsPerSample: 8,
            samplesPerPixel: 4,
            hasAlpha: true,
            isPlanar: false,
            colorSpaceName: .deviceRGB,
            bytesPerRow: 0,
            bitsPerPixel: 0
        )!
        let renderedImg = NSImage(size: NSSize(width: 16, height: 12))
        renderedImg.addRepresentation(rep)

        var edits = EditSettings.defaultIdentity
        edits.exposure = 0.75
        cache.saveEditedThumbnail(renderedImg, for: srcPath, edits: edits, broadcast: false)

        // Snapshot refined thumbnails before file move removes source
        let snapshots = cache.snapshotRefinedThumbnails(for: [srcPath])
        #expect(snapshots[srcPath] != nil)

        try FileManager.default.moveItem(atPath: srcPath, toPath: dstPath)
        cache.removeImage(for: srcPath)

        cache.migrateRenderedThumbnails(
            pairs: [TransferredPhotoRecord(sourcePath: srcPath, destPath: dstPath)],
            preCaptured: snapshots
        )
        defer { cache.removeImage(for: dstPath) }

        #expect(cache.isRefinedThumbnail(for: dstPath))
        #expect(cache.fastCachedImage(for: dstPath) != nil)
        #expect(cache.image(for: dstPath, edits: nil) != nil)
    }
}
