import SwiftUI
import AppKit
import FirstProofBridge

// MARK: - PhotoGridCollectionView (NSViewRepresentable)
struct PhotoGridCollectionView: NSViewRepresentable {
    let photos: [PhotoRecord]
    let selectedPhoto: PhotoRecord?
    let selectedPhotoPaths: Set<String>
    let isBulkMode: Bool
    let currentFolderPath: String?
    let canvasMode: CanvasMode
    let albums: [AlbumRecord]
    let activeAlbum: AlbumRecord?
    let isReorderEnabled: Bool
    let isRejectsFilterActive: Bool
    let scrollScopeKey: String
    let savedScrollYProvider: (String) -> CGFloat?
    let onSaveScrollY: (String, CGFloat) -> Void
    var tileSize: CGFloat = 180
    let dragPathsProvider: (PhotoRecord) -> [String]
    
    let onCellClick: (PhotoRecord, NSEvent.ModifierFlags) -> Void
    let onToggleBulk: (PhotoRecord) -> Void
    let onDoubleClick: (PhotoRecord) -> Void
    let onExportPackage: (PhotoRecord) -> Void
    let onExportRendered: (PhotoRecord) -> Void
    let onSetStatus: (PhotoRecord, String) -> Void
    var onConvertToDng: ((PhotoRecord) -> Void)? = nil
    var onAddToAlbum: ((PhotoRecord, Int64) -> Void)? = nil
    var onNewAlbumFromSelection: ((PhotoRecord) -> Void)? = nil
    var onRemoveFromActiveAlbum: ((PhotoRecord) -> Void)? = nil
    var onTrashSelectedRejects: (() -> Void)? = nil
    var onReorderDropAtIndex: (([String], Int) -> Void)? = nil
    var onColumnsChanged: ((Int) -> Void)? = nil
    var onExternalFileDropTargeted: ((Bool) -> Void)? = nil
    var onExternalFileDrop: (([URL]) -> Bool)? = nil
    
    func makeCoordinator() -> Coordinator {
        Coordinator(self)
    }
    
    func makeNSView(context: Context) -> NSScrollView {
        let scrollView = NSScrollView()
        scrollView.hasVerticalScroller = true
        scrollView.hasHorizontalScroller = false
        scrollView.autohidesScrollers = true
        scrollView.drawsBackground = false
        
        let layout = AnchoredGridLayout()
        layout.updateItemSize(for: 800)
        layout.onColumnsChanged = { [weak coordinator = context.coordinator] cols in
            coordinator?.parent.onColumnsChanged?(cols)
        }
        
        let collectionView = ResizableCollectionView()
        collectionView.collectionViewLayout = layout
        collectionView.dataSource = context.coordinator
        collectionView.delegate = context.coordinator
        collectionView.isSelectable = false
        collectionView.backgroundColors = [.clear]
        collectionView.wantsLayer = true
        collectionView.registerForDraggedTypes([.string, .fileURL])
        
        collectionView.register(PhotoGridItemView.self, forItemWithIdentifier: PhotoGridItemView.reuseIdentifier)
        
        collectionView.onResizeStart = { [weak layout] in
            layout?.captureAnchor()
        }
        collectionView.onResizeEnd = { [weak layout] in
            layout?.restoreAnchor()
        }

        let coordinator = context.coordinator
        collectionView.isReorderEnabledProvider = { [weak coordinator] in
            coordinator?.parent.isReorderEnabled ?? false
        }
        collectionView.onItemClick = { [weak coordinator] idx, modifiers in
            guard let coordinator, idx >= 0, idx < coordinator.parent.photos.count else { return }
            let photo = coordinator.parent.photos[idx]
            coordinator.isUserDirectClick = true
            coordinator.parent.onCellClick(photo, modifiers)
        }
        collectionView.onItemDoubleClick = { [weak coordinator] idx in
            guard let coordinator, idx >= 0, idx < coordinator.parent.photos.count else { return }
            let photo = coordinator.parent.photos[idx]
            coordinator.isUserDirectClick = true
            coordinator.parent.onDoubleClick(photo)
        }
        collectionView.onItemToggleBulk = { [weak coordinator] idx in
            guard let coordinator, idx >= 0, idx < coordinator.parent.photos.count else { return }
            let photo = coordinator.parent.photos[idx]
            coordinator.isUserDirectClick = true
            coordinator.parent.onToggleBulk(photo)
        }
        collectionView.isBulkBadgeVisible = { [weak coordinator] idx in
            guard let coordinator, idx >= 0, idx < coordinator.parent.photos.count else { return false }
            let photo = coordinator.parent.photos[idx]
            return coordinator.parent.isBulkMode || coordinator.parent.selectedPhotoPaths.contains(photo.filePath) || coordinator.parent.selectedPhoto?.filePath == photo.filePath
        }
        collectionView.onDragPayload = { [weak coordinator] idx in
            guard let coordinator, idx >= 0, idx < coordinator.parent.photos.count else { return nil }
            let photo = coordinator.parent.photos[idx]
            let paths = coordinator.parent.dragPathsProvider(photo)
            return (PhotoDragPayload.encode(paths), paths.count)
        }
        collectionView.onReorderDropAtIndex = { [weak coordinator] movingPaths, insertionIndex in
            coordinator?.parent.onReorderDropAtIndex?(movingPaths, insertionIndex)
        }
        collectionView.onBuildContextMenu = { [weak coordinator] idx in
            guard let coordinator else { return nil }
            return coordinator.buildContextMenu(forItemAt: idx)
        }
        collectionView.onExternalFileDropTargeted = { [weak coordinator] targeted in
            coordinator?.parent.onExternalFileDropTargeted?(targeted)
        }
        collectionView.onExternalFileDrop = { [weak coordinator] urls in
            coordinator?.parent.onExternalFileDrop?(urls) ?? false
        }
        
        scrollView.documentView = collectionView
        context.coordinator.collectionView = collectionView
        context.coordinator.layout = layout
        context.coordinator.scrollView = scrollView
        
        return scrollView
    }
    
    func updateNSView(_ nsView: NSScrollView, context: Context) {
        context.coordinator.parent = self
        if let layout = context.coordinator.layout, abs(layout.targetTileWidth - tileSize) > 0.5 {
            layout.targetTileWidth = tileSize
            if let cv = context.coordinator.collectionView, cv.bounds.width > 50 {
                layout.updateItemSize(for: cv.bounds.width)
            }
            layout.invalidateLayout()
        }
        context.coordinator.reloadDataIfNeeded()
    }

    static func dismantleNSView(_ nsView: NSScrollView, coordinator: Coordinator) {
        coordinator.saveCurrentScrollPositionIfSettled()
    }
    
    // MARK: - Coordinator
    @MainActor
    final class Coordinator: NSObject, NSCollectionViewDataSource, NSCollectionViewDelegateFlowLayout {
        var parent: PhotoGridCollectionView
        weak var collectionView: NSCollectionView?
        weak var layout: AnchoredGridLayout?
        weak var scrollView: NSScrollView?
        
        private var lastPhotoCount: Int = 0
        private var lastSelectedPath: String? = nil
        private var lastSelectedPaths: Set<String> = []
        private var lastBulkMode: Bool = false
        private var lastFolderPath: String? = nil
        private var lastCanvasMode: CanvasMode = .grid
        private var lastActiveAlbumId: Int64? = nil
        private var lastScrollScopeKey: String
        private var pendingScrollRestoreScopeKey: String? = nil
        private var currentPhotos: [PhotoRecord] = []
        
        private var hasScrolledInitial: Bool = false
        var isUserDirectClick: Bool = false
        
        static func resolvedScrollY(savedY: CGFloat?, contentHeight: CGFloat, viewportHeight: CGFloat) -> CGFloat {
            let maxScrollY = max(0, contentHeight - viewportHeight)
            guard let savedY, savedY > 0, savedY <= maxScrollY else { return 0 }
            return savedY
        }

        func saveCurrentScrollPositionIfSettled() {
            guard pendingScrollRestoreScopeKey != lastScrollScopeKey, let sv = scrollView else { return }
            parent.onSaveScrollY(lastScrollScopeKey, max(0, sv.contentView.bounds.origin.y))
        }

        func scheduleScrollRestore(for targetScopeKey: String) {
            pendingScrollRestoreScopeKey = targetScopeKey
            let savedY = parent.savedScrollYProvider(targetScopeKey)
            DispatchQueue.main.async { [weak self] in
                guard let self, self.lastScrollScopeKey == targetScopeKey,
                      let cv = self.collectionView, let sv = self.scrollView else { return }
                self.pendingScrollRestoreScopeKey = nil
                if cv.bounds.width > 50 { self.layout?.updateItemSize(for: cv.bounds.width) }
                cv.layoutSubtreeIfNeeded()
                let contentHeight = self.layout?.collectionViewContentSize.height ?? cv.bounds.height
                let targetY = Self.resolvedScrollY(savedY: savedY, contentHeight: contentHeight, viewportHeight: sv.contentView.bounds.height)
                sv.contentView.scroll(to: NSPoint(x: 0, y: targetY))
                sv.reflectScrolledClipView(sv.contentView)
            }
        }

        init(_ parent: PhotoGridCollectionView) {
            self.parent = parent
            self.lastPhotoCount = parent.photos.count
            self.lastSelectedPath = parent.selectedPhoto?.filePath
            self.lastSelectedPaths = parent.selectedPhotoPaths
            self.lastBulkMode = parent.isBulkMode
            self.lastFolderPath = parent.currentFolderPath
            self.lastCanvasMode = parent.canvasMode
            self.lastActiveAlbumId = parent.activeAlbum?.id
            self.lastScrollScopeKey = parent.scrollScopeKey
            self.currentPhotos = parent.photos
        }
        
        func reloadDataIfNeeded() {
            let count = parent.photos.count
            let path = parent.selectedPhoto?.filePath
            let bulk = parent.isBulkMode
            let folder = parent.currentFolderPath
            let mode = parent.canvasMode
            
            let scopeKeyChanged = parent.scrollScopeKey != lastScrollScopeKey
            if scopeKeyChanged {
                saveCurrentScrollPositionIfSettled()
                lastScrollScopeKey = parent.scrollScopeKey
                hasScrolledInitial = true
            }
            let folderChanged = folder != lastFolderPath
            if folderChanged {
                lastFolderPath = folder
                if !scopeKeyChanged {
                    hasScrolledInitial = parent.savedScrollYProvider(parent.scrollScopeKey) != nil
                }
            }
            
            let countChanged = count != lastPhotoCount
            let selectionChanged = path != lastSelectedPath
            let selPathsChanged = parent.selectedPhotoPaths != lastSelectedPaths
            let bulkChanged = bulk != lastBulkMode
            let modeChanged = mode != lastCanvasMode
            let activeAlbumChanged = lastActiveAlbumId != parent.activeAlbum?.id
            let photosChanged = currentPhotos != parent.photos
            
            let structuralChanged = countChanged || bulkChanged || photosChanged || folderChanged || activeAlbumChanged || scopeKeyChanged
            let selectionOnlyChanged = !structuralChanged && (selectionChanged || selPathsChanged)
            
            if structuralChanged {
                // Anchor to top visible photo only for in-scope count changes (e.g. Originals Only),
                // never across album/scope switches where saved per-scope scroll (or top) applies.
                let anchorPhoto = (!scopeKeyChanged && countChanged) ? findTopVisiblePhoto(in: currentPhotos) : nil
                
                lastPhotoCount = count
                lastSelectedPath = path
                lastSelectedPaths = parent.selectedPhotoPaths
                lastBulkMode = bulk
                lastActiveAlbumId = parent.activeAlbum?.id
                currentPhotos = parent.photos
                collectionView?.reloadData()
                
                if scopeKeyChanged {
                    scheduleScrollRestore(for: parent.scrollScopeKey)
                } else if let anchor = anchorPhoto, countChanged {
                    let newPhotos = parent.photos
                    DispatchQueue.main.async { [weak self] in
                        guard let self = self, let cv = self.collectionView, let sv = self.scrollView else { return }
                        if let targetIndex = self.findBestMatchIndex(for: anchor, in: newPhotos),
                           targetIndex < cv.numberOfItems(inSection: 0) {
                            if targetIndex == 0 {
                                sv.contentView.scroll(to: NSPoint(x: 0, y: 0))
                                sv.reflectScrolledClipView(sv.contentView)
                            } else {
                                cv.scrollToItems(at: [IndexPath(item: targetIndex, section: 0)], scrollPosition: .top)
                                if let attr = cv.layoutAttributesForItem(at: IndexPath(item: targetIndex, section: 0)) {
                                    let targetY = max(0, attr.frame.origin.y - (self.layout?.sectionInset.top ?? 16))
                                    sv.contentView.scroll(to: NSPoint(x: 0, y: targetY))
                                    sv.reflectScrolledClipView(sv.contentView)
                                }
                            }
                        }
                    }
                }
            } else if selectionOnlyChanged {
                // Pinpointed in-place selection refresh: reload ONLY items whose selection state changed!
                // Prevents recycling NSCollectionViewItems across untouched cells which causes previews to flash.
                var changedPaths = lastSelectedPaths.symmetricDifference(parent.selectedPhotoPaths)
                if let oldPath = lastSelectedPath, oldPath != path {
                    changedPaths.insert(oldPath)
                }
                if let newPath = path, newPath != lastSelectedPath {
                    changedPaths.insert(newPath)
                }
                
                lastSelectedPath = path
                lastSelectedPaths = parent.selectedPhotoPaths
                
                if !changedPaths.isEmpty, let cv = collectionView {
                    let changedIndexPaths = Set(changedPaths.compactMap { p -> IndexPath? in
                        guard let idx = parent.photos.firstIndex(where: { $0.filePath == p }) else { return nil }
                        return IndexPath(item: idx, section: 0)
                    })
                    if !changedIndexPaths.isEmpty {
                        NSAnimationContext.beginGrouping()
                        NSAnimationContext.current.duration = 0
                        cv.reloadItems(at: changedIndexPaths)
                        NSAnimationContext.endGrouping()
                    }
                }
            }
            
            let switchedToGrid = modeChanged && mode == .grid
            lastCanvasMode = mode
            
            // 1. Initial scroll on startup / mount or folder change
            if !scopeKeyChanged && !hasScrolledInitial && count > 0 {
                if parent.savedScrollYProvider(parent.scrollScopeKey) != nil {
                    hasScrolledInitial = true
                    scheduleScrollRestore(for: parent.scrollScopeKey)
                } else if parent.selectedPhoto != nil {
                    hasScrolledInitial = true
                    DispatchQueue.main.async { [weak self] in self?.scrollToSelected(centered: true) }
                }
            } else if !scopeKeyChanged && switchedToGrid && parent.selectedPhoto != nil {
                // 2. Returning from detail mode back to grid mode
                DispatchQueue.main.async { [weak self] in self?.scrollToSelected(centered: true) }
            } else if !scopeKeyChanged && !countChanged && selectionChanged && !isUserDirectClick && parent.selectedPhoto != nil {
                // 3. Selection change via keyboard navigation (arrow keys)
                DispatchQueue.main.async { [weak self] in self?.scrollToSelected(centered: false) }
            }
            
            isUserDirectClick = false
        }
        
        func findTopVisiblePhoto(in photos: [PhotoRecord]) -> PhotoRecord? {
            guard let cv = collectionView, let sv = scrollView, !photos.isEmpty else { return nil }
            let scrollY = sv.contentView.bounds.origin.y
            if scrollY <= 24 {
                return photos.first
            }
            let probePoint = NSPoint(x: (layout?.sectionInset.left ?? 16) + 24, y: scrollY + (layout?.sectionInset.top ?? 16) + 24)
            let resolvedIp = (cv as? ResizableCollectionView)?.itemIndexPath(at: probePoint) ?? cv.indexPathForItem(at: probePoint)
            if let ip = resolvedIp, ip.item < photos.count {
                return photos[ip.item]
            }
            let visible = cv.indexPathsForVisibleItems()
            if let minItem = visible.map(\.item).min(), minItem < photos.count {
                return photos[minItem]
            }
            return photos.first
        }
        
        func findBestMatchIndex(for anchor: PhotoRecord, in newPhotos: [PhotoRecord]) -> Int? {
            // 1. Direct path match
            if let idx = newPhotos.firstIndex(where: { $0.filePath == anchor.filePath }) {
                return idx
            }
            
            // 2. Directory + normalized stem match (maps derivatives <-> original negatives)
            let anchorDir = URL(fileURLWithPath: anchor.filePath).deletingLastPathComponent().path
            let anchorStem = canonicalNormalizedStem(for: anchor.filePath)
            if let idx = newPhotos.firstIndex(where: {
                let dir = URL(fileURLWithPath: $0.filePath).deletingLastPathComponent().path
                let stem = canonicalNormalizedStem(for: $0.filePath)
                return dir == anchorDir && stem == anchorStem
            }) {
                return idx
            }
            
            // 3. Fallback: closest EXIF capture timestamp
            if let t = anchor.takenTime {
                let candidates = newPhotos.enumerated().filter { $0.element.takenTime != nil }
                if let closest = candidates.min(by: { abs($0.element.takenTime! - t) < abs($1.element.takenTime! - t) }) {
                    return closest.offset
                }
            }
            
            return nil
        }
        
        func scrollToSelected(centered: Bool) {
            guard let cv = collectionView, let sv = scrollView else { return }
            guard let selected = parent.selectedPhoto else { return }
            guard let index = parent.photos.firstIndex(where: { $0.filePath == selected.filePath }) else { return }
            
            // If view bounds are not yet ready (window layout still initializing), retry on next runloop cycle
            if cv.bounds.width <= 100 || sv.contentView.bounds.height <= 100 {
                DispatchQueue.main.asyncAfter(deadline: .now() + 0.05) { [weak self] in
                    self?.scrollToSelected(centered: centered)
                }
                return
            }
            
            // Ensure layout attributes match current width
            layout?.updateItemSize(for: cv.bounds.width)
            
            // If collection view item count hasn't caught up with parent.photos, reload and retry
            if cv.numberOfItems(inSection: 0) < parent.photos.count {
                cv.reloadData()
                DispatchQueue.main.async { [weak self] in
                    self?.scrollToSelected(centered: centered)
                }
                return
            }
            
            guard index < cv.numberOfItems(inSection: 0) else { return }
            
            guard let attr = cv.layoutAttributesForItem(at: IndexPath(item: index, section: 0)) else {
                cv.scrollToItems(at: [IndexPath(item: index, section: 0)], scrollPosition: centered ? .centeredVertically : .bottom)
                return
            }
            
            let itemFrame = attr.frame
            let itemTop = itemFrame.origin.y
            let itemBottom = itemFrame.origin.y + itemFrame.size.height
            let visibleRect = sv.contentView.bounds
            let padding: CGFloat = 16
            
            if centered {
                if index == 0 {
                    sv.contentView.scroll(to: NSPoint(x: 0, y: 0))
                } else {
                    let targetY = max(0, itemTop - (visibleRect.size.height - itemFrame.size.height) / 2.0)
                    sv.contentView.scroll(to: NSPoint(x: 0, y: targetY))
                }
                sv.reflectScrolledClipView(sv.contentView)
            } else {
                // Follow focus: ensure item is comfortably within the visible viewport with breathing room
                if itemTop - padding < visibleRect.origin.y {
                    // Item is off the top: scroll up to reveal
                    let targetY = max(0, itemTop - padding)
                    sv.contentView.scroll(to: NSPoint(x: 0, y: targetY))
                    sv.reflectScrolledClipView(sv.contentView)
                } else if itemBottom + padding > visibleRect.origin.y + visibleRect.size.height {
                    // Item is off the bottom: scroll down to reveal
                    let contentH = max(cv.frame.height, layout?.collectionViewContentSize.height ?? cv.bounds.height)
                    let maxScrollY = max(0, contentH - visibleRect.size.height)
                    let targetY = min(maxScrollY, itemBottom + padding - visibleRect.size.height)
                    sv.contentView.scroll(to: NSPoint(x: 0, y: targetY))
                    sv.reflectScrolledClipView(sv.contentView)
                }
            }
        }
        
        // MARK: - NSCollectionViewDataSource
        func numberOfSections(in collectionView: NSCollectionView) -> Int {
            1
        }
        
        func collectionView(_ collectionView: NSCollectionView, numberOfItemsInSection section: Int) -> Int {
            parent.photos.count
        }
        
        func collectionView(_ collectionView: NSCollectionView, itemForRepresentedObjectAt indexPath: IndexPath) -> NSCollectionViewItem {
            let item = collectionView.makeItem(withIdentifier: PhotoGridItemView.reuseIdentifier, for: indexPath) as! PhotoGridItemView
            guard indexPath.item < parent.photos.count else { return item }
            let photo = parent.photos[indexPath.item]
            
            let isChecked = parent.selectedPhotoPaths.contains(photo.filePath)
            let isActive = parent.selectedPhoto?.filePath == photo.filePath
            let isSelected = parent.isBulkMode ? isChecked : (isActive || isChecked)
            
            let cellView = GridThumbnailCell(
                photo: photo,
                isSelected: isSelected,
                isActive: isActive,
                isBulkMode: parent.isBulkMode
            )
            .id(photo.filePath)
            
            item.configure(with: AnyView(cellView))
            return item
        }

        func buildContextMenu(forItemAt index: Int) -> NSMenu? {
            guard index >= 0, index < parent.photos.count else { return nil }
            let photo = parent.photos[index]
            let menu = NSMenu()

            let addMenuItem = NSMenuItem(title: "Add to Album", action: nil, keyEquivalent: "")
            let addSubmenu = NSMenu()
            for album in parent.albums {
                let item = BlockMenuItem(title: album.name) { [weak self] in
                    self?.parent.onAddToAlbum?(photo, album.id)
                }
                addSubmenu.addItem(item)
            }
            if !parent.albums.isEmpty {
                addSubmenu.addItem(.separator())
            }
            addSubmenu.addItem(BlockMenuItem(title: "New Album from Selection...") { [weak self] in
                self?.parent.onNewAlbumFromSelection?(photo)
            })
            addMenuItem.submenu = addSubmenu
            menu.addItem(addMenuItem)

            if let activeAlbum = parent.activeAlbum {
                menu.addItem(BlockMenuItem(title: "Remove from \"\(activeAlbum.name)\"") { [weak self] in
                    self?.parent.onRemoveFromActiveAlbum?(photo)
                })
            }

            menu.addItem(.separator())

            if photo.isProprietaryRaw {
                menu.addItem(BlockMenuItem(title: "Convert to Archival DNG...") { [weak self] in
                    self?.parent.onConvertToDng?(photo)
                })
                menu.addItem(.separator())
            }

            menu.addItem(BlockMenuItem(title: "Export Selection as Portable Library...") { [weak self] in
                self?.parent.onExportPackage(photo)
            })
            menu.addItem(BlockMenuItem(title: "Export Rendered JPEG/TIFF...") { [weak self] in
                self?.parent.onExportRendered(photo)
            })

            menu.addItem(.separator())

            menu.addItem(BlockMenuItem(title: "Mark as Pick (P)") { [weak self] in
                self?.parent.onSetStatus(photo, "pick")
            })
            menu.addItem(BlockMenuItem(title: "Mark as Reject (X)") { [weak self] in
                self?.parent.onSetStatus(photo, "reject")
            })
            menu.addItem(BlockMenuItem(title: "Clear Flag") { [weak self] in
                self?.parent.onSetStatus(photo, "none")
            })

            menu.addItem(.separator())

            menu.addItem(BlockMenuItem(title: "Reveal in Finder") {
                NSWorkspace.shared.selectFile(photo.filePath, inFileViewerRootedAtPath: "")
            })

            if parent.isRejectsFilterActive && parent.selectedPhotoPaths.contains(photo.filePath) {
                let rejectCount = parent.photos.filter {
                    parent.selectedPhotoPaths.contains($0.filePath) && $0.status.lowercased() == "reject"
                }.count
                if rejectCount > 0 {
                    menu.addItem(.separator())
                    menu.addItem(BlockMenuItem(
                        title: "Move \(rejectCount) Selected \(rejectCount == 1 ? "Reject" : "Rejects") to Trash…"
                    ) { [weak self] in
                        self?.parent.onTrashSelectedRejects?()
                    })
                }
            }

            return menu
        }
    }
}
