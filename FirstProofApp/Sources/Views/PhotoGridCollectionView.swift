import SwiftUI
import AppKit
import FirstProofBridge

// MARK: - Pass-Through Views & AppKit Context Menu Helper
private final class PassThroughView: NSView {
    override func hitTest(_ point: NSPoint) -> NSView? {
        nil
    }
}

private final class PassThroughHostingView<Content: View>: NSHostingView<Content> {
    override func hitTest(_ point: NSPoint) -> NSView? {
        nil
    }
}

private final class GridDragSource: NSObject, NSDraggingSource {
    var onEnded: ((NSDragOperation) -> Void)?

    func draggingSession(_ session: NSDraggingSession, sourceOperationMaskFor context: NSDraggingContext) -> NSDragOperation {
        context == .withinApplication ? [.move, .copy] : .copy
    }

    func draggingSession(_ session: NSDraggingSession, endedAt screenPoint: NSPoint, operation: NSDragOperation) {
        onEnded?(operation)
    }
}

private final class BlockMenuItem: NSMenuItem {
    private let handler: () -> Void

    init(title: String, handler: @escaping () -> Void) {
        self.handler = handler
        super.init(title: title, action: #selector(invoke), keyEquivalent: "")
        self.target = self
    }

    @available(*, unavailable)
    required init(coder: NSCoder) {
        fatalError("init(coder:) has not been implemented")
    }

    @objc private func invoke() {
        handler()
    }
}

// MARK: - Photo Collection View Item
final class PhotoGridItemView: NSCollectionViewItem {
    static let reuseIdentifier = NSUserInterfaceItemIdentifier("PhotoGridItemView")
    
    private var hostingView: PassThroughHostingView<AnyView>?

    override func loadView() {
        self.view = PassThroughView()
    }
    
    func configure(with view: AnyView) {
        if let hv = hostingView {
            hv.rootView = view
        } else {
            let hv = PassThroughHostingView(rootView: view)
            hv.translatesAutoresizingMaskIntoConstraints = false
            self.view.addSubview(hv)
            NSLayoutConstraint.activate([
                hv.leadingAnchor.constraint(equalTo: self.view.leadingAnchor),
                hv.trailingAnchor.constraint(equalTo: self.view.trailingAnchor),
                hv.topAnchor.constraint(equalTo: self.view.topAnchor),
                hv.bottomAnchor.constraint(equalTo: self.view.bottomAnchor)
            ])
            self.hostingView = hv
        }
    }
}

// MARK: - Anchored Collection View Layout
final class AnchoredGridLayout: NSCollectionViewFlowLayout {
    var onColumnsChanged: ((Int) -> Void)?
    private var anchorItemIndex: Int?
    private var lastWidth: CGFloat = 0
    private var lastCols: Int = 0
    
    override func prepare() {
        super.prepare()
        guard let cv = collectionView else { return }
        let currentWidth = cv.bounds.width
        guard currentWidth > 50 else { return }
        
        let availableWidth = max(100, currentWidth - 32)
        let targetWidth: CGFloat = 180
        let spacing: CGFloat = 12
        let cols = max(1, Int((availableWidth + spacing) / (targetWidth + spacing)))
        
        if lastWidth != currentWidth {
            let shouldAlign = !cv.inLiveResize && lastCols > 0 && lastCols != cols
            if shouldAlign {
                captureAnchor()
            }
            
            lastWidth = currentWidth
            let colsChanged = (lastCols != cols)
            lastCols = cols
            updateItemSize(for: currentWidth)
            
            if colsChanged {
                onColumnsChanged?(cols)
            }
            
            if shouldAlign {
                restoreAnchor()
            }
        }
    }
    
    func updateItemSize(for width: CGFloat) {
        let availableWidth = max(100, width - 32)
        let targetWidth: CGFloat = 180
        let spacing: CGFloat = 12
        let cols = max(1, Int((availableWidth + spacing) / (targetWidth + spacing)))
        let totalSpacing = CGFloat(cols - 1) * spacing
        let itemW = floor((availableWidth - totalSpacing) / CGFloat(cols))
        let itemH = round(itemW / 1.5 + 38)
        
        self.minimumInteritemSpacing = spacing
        self.minimumLineSpacing = spacing
        self.sectionInset = NSEdgeInsets(top: 16, left: 16, bottom: 16, right: 16)
        self.itemSize = NSSize(width: max(100, itemW), height: max(100, itemH))
    }
    
    func captureAnchor() {
        guard let cv = collectionView, let sv = cv.enclosingScrollView else { return }
        let scrollY = sv.contentView.bounds.origin.y
        if scrollY <= 24 {
            anchorItemIndex = 0
            return
        }
        
        let probePoint = NSPoint(x: sectionInset.left + 24, y: scrollY + sectionInset.top + 24)
        let resolvedIp = (cv as? ResizableCollectionView)?.itemIndexPath(at: probePoint) ?? cv.indexPathForItem(at: probePoint)
        if let ip = resolvedIp {
            anchorItemIndex = ip.item
        } else {
            let visible = cv.indexPathsForVisibleItems()
            anchorItemIndex = visible.map(\.item).min()
        }
    }
    
    func restoreAnchor() {
        guard let index = anchorItemIndex else { return }
        anchorItemIndex = nil
        
        DispatchQueue.main.async { [weak self] in
            guard let self = self, let cv = self.collectionView, let sv = cv.enclosingScrollView else { return }
            guard index < cv.numberOfItems(inSection: 0) else { return }
            
            if index == 0 {
                sv.contentView.scroll(to: NSPoint(x: 0, y: 0))
                sv.reflectScrolledClipView(sv.contentView)
                return
            }
            
            cv.scrollToItems(at: [IndexPath(item: index, section: 0)], scrollPosition: .top)
            if let attr = cv.layoutAttributesForItem(at: IndexPath(item: index, section: 0)) {
                let targetY = max(0, attr.frame.origin.y - self.sectionInset.top)
                sv.contentView.scroll(to: NSPoint(x: 0, y: targetY))
                sv.reflectScrolledClipView(sv.contentView)
            }
        }
    }
}

// MARK: - Custom Collection View with Native Resize, Drag-and-Drop, & Context Menus
final class ResizableCollectionView: NSCollectionView {
    var onResizeStart: (() -> Void)?
    var onResizeEnd: (() -> Void)?

    var isReorderEnabledProvider: (() -> Bool)?
    var onItemClick: ((Int, NSEvent.ModifierFlags) -> Void)?
    var onItemDoubleClick: ((Int) -> Void)?
    var onItemToggleBulk: ((Int) -> Void)?
    var isBulkBadgeVisible: ((Int) -> Bool)?
    var onDragPayload: ((Int) -> (payload: String, count: Int)?)?
    var onReorderDropAtIndex: (([String], Int) -> Void)?
    var onBuildContextMenu: ((Int) -> NSMenu?)?
    var onExternalFileDropTargeted: ((Bool) -> Void)?
    var onExternalFileDrop: (([URL]) -> Bool)?

    private var mouseDownEvent: NSEvent?
    private var mouseDownPoint: NSPoint = .zero
    private var mouseDownIndexPath: IndexPath?
    private var mouseDownModifierFlags: NSEvent.ModifierFlags = []
    private var didStartDrag: Bool = false
    private var activeDragSource: GridDragSource?

    private lazy var dropIndicatorView: NSView = {
        let view = NSView()
        view.wantsLayer = true
        view.layer?.backgroundColor = NSColor.controlAccentColor.cgColor
        view.layer?.cornerRadius = 1.5
        view.isHidden = true
        return view
    }()
    
    override func viewWillStartLiveResize() {
        super.viewWillStartLiveResize()
        onResizeStart?()
    }
    
    override func viewDidEndLiveResize() {
        super.viewDidEndLiveResize()
        onResizeEnd?()
    }

    private func resetPendingMouseState() {
        mouseDownEvent = nil
        mouseDownIndexPath = nil
        mouseDownPoint = .zero
        mouseDownModifierFlags = []
        didStartDrag = false
    }

    func itemIndexPath(at point: NSPoint) -> IndexPath? {
        let count = numberOfItems(inSection: 0)
        guard count > 0 else { return nil }
        if let layout = collectionViewLayout {
            let attrs = layout.layoutAttributesForElements(in: NSRect(x: point.x, y: point.y, width: 1, height: 1))
            for attr in attrs where attr.representedElementCategory == .item {
                if let ip = attr.indexPath, ip.item < count, attr.frame.contains(point) {
                    return ip
                }
            }
        }
        for ip in indexPathsForVisibleItems() where ip.item < count {
            if let attr = layoutAttributesForItem(at: ip), attr.frame.contains(point) {
                return ip
            }
        }
        return nil
    }

    override func mouseDown(with event: NSEvent) {
        if event.modifierFlags.contains(.control), let menu = menu(for: event) {
            resetPendingMouseState()
            NSMenu.popUpContextMenu(menu, with: event, for: self)
            return
        }

        let point = convert(event.locationInWindow, from: nil)
        guard let ip = itemIndexPath(at: point) else {
            resetPendingMouseState()
            super.mouseDown(with: event)
            return
        }

        window?.makeFirstResponder(self)

        if event.clickCount >= 2 {
            resetPendingMouseState()
            onItemDoubleClick?(ip.item)
            return
        }

        if event.modifierFlags.contains(.command) || event.modifierFlags.contains(.shift) {
            resetPendingMouseState()
            onItemClick?(ip.item, event.modifierFlags)
            return
        }

        if isBulkBadgeVisible?(ip.item) == true,
           let itemFrame = layoutAttributesForItem(at: ip)?.frame,
           point.x - itemFrame.minX <= 36,
           point.y - itemFrame.minY <= 36 {
            resetPendingMouseState()
            onItemToggleBulk?(ip.item)
            return
        }

        mouseDownEvent = event
        mouseDownPoint = point
        mouseDownIndexPath = ip
        mouseDownModifierFlags = event.modifierFlags
        didStartDrag = false
    }

    override func mouseDragged(with event: NSEvent) {
        guard let ip = mouseDownIndexPath, !didStartDrag else {
            return
        }
        let point = convert(event.locationInWindow, from: nil)
        let dist = hypot(point.x - mouseDownPoint.x, point.y - mouseDownPoint.y)
        guard dist >= 6.0 else { return }

        guard let dragInfo = onDragPayload?(ip.item), !dragInfo.payload.isEmpty else {
            return
        }
        didStartDrag = true

        let pbItem = NSPasteboardItem()
        pbItem.setString(dragInfo.payload, forType: .string)

        let draggingItem = NSDraggingItem(pasteboardWriter: pbItem)
        let dragImage = makeDragPreviewImage(for: ip, badgeCount: dragInfo.count)
        let frameInCollection: NSRect
        if let itemView = item(at: ip)?.view,
           itemView.bounds.width > 1,
           itemView.bounds.height > 1 {
            frameInCollection = itemView.convert(itemView.bounds, to: self)
        } else if let attr = layoutAttributesForItem(at: ip) {
            frameInCollection = attr.frame
        } else {
            frameInCollection = NSRect(origin: point, size: NSSize(width: 140, height: 110))
        }
        draggingItem.setDraggingFrame(frameInCollection, contents: dragImage)

        let dragSource = GridDragSource()
        dragSource.onEnded = { [weak self] _ in
            self?.hideDropIndicator()
            self?.onExternalFileDropTargeted?(false)
            self?.resetPendingMouseState()
            self?.activeDragSource = nil
        }
        activeDragSource = dragSource

        beginDraggingSession(with: [draggingItem], event: mouseDownEvent ?? event, source: dragSource)
    }

    override func mouseUp(with event: NSEvent) {
        defer { resetPendingMouseState() }
        guard !didStartDrag, let ip = mouseDownIndexPath else { return }
        onItemClick?(ip.item, mouseDownModifierFlags)
    }

    override func menu(for event: NSEvent) -> NSMenu? {
        let point = convert(event.locationInWindow, from: nil)
        guard let ip = itemIndexPath(at: point) else {
            return super.menu(for: event)
        }
        return onBuildContextMenu?(ip.item)
    }

    private func makeDragPreviewImage(for indexPath: IndexPath, badgeCount: Int) -> NSImage {
        let snapshot: NSImage
        if let itemView = item(at: indexPath)?.view,
           itemView.bounds.width > 1,
           itemView.bounds.height > 1,
           let rep = itemView.bitmapImageRepForCachingDisplay(in: itemView.bounds) {
            itemView.cacheDisplay(in: itemView.bounds, to: rep)
            let img = NSImage(size: itemView.bounds.size)
            img.addRepresentation(rep)
            snapshot = img
        } else {
            snapshot = NSImage(size: NSSize(width: 140, height: 110))
        }

        guard badgeCount > 1 else { return snapshot }

        let badged = NSImage(size: snapshot.size)
        badged.lockFocus()
        snapshot.draw(in: NSRect(origin: .zero, size: snapshot.size), from: .zero, operation: .sourceOver, fraction: 0.9)

        let label = "\(badgeCount)" as NSString
        let attrs: [NSAttributedString.Key: Any] = [
            .font: NSFont.systemFont(ofSize: 12, weight: .bold),
            .foregroundColor: NSColor.white,
        ]
        let textSize = label.size(withAttributes: attrs)
        let pillWidth = max(24, textSize.width + 14)
        let pillHeight: CGFloat = 22
        let pillRect = NSRect(
            x: snapshot.size.width - pillWidth - 8,
            y: snapshot.size.height - pillHeight - 8,
            width: pillWidth,
            height: pillHeight
        )
        NSColor.controlAccentColor.setFill()
        NSBezierPath(roundedRect: pillRect, xRadius: pillHeight / 2, yRadius: pillHeight / 2).fill()
        let textOrigin = NSPoint(
            x: pillRect.midX - textSize.width / 2,
            y: pillRect.midY - textSize.height / 2
        )
        label.draw(at: textOrigin, withAttributes: attrs)
        badged.unlockFocus()
        return badged
    }

    override func viewDidMoveToWindow() {
        super.viewDidMoveToWindow()
        wantsLayer = true
        if window != nil {
            registerForDraggedTypes([.string, .fileURL])
        }
    }

    // MARK: - NSDraggingDestination
    override func wantsPeriodicDraggingUpdates() -> Bool {
        true
    }

    override func draggingEntered(_ sender: NSDraggingInfo) -> NSDragOperation {
        updateDropSession(sender)
    }

    override func draggingUpdated(_ sender: NSDraggingInfo) -> NSDragOperation {
        updateDropSession(sender)
    }

    override func draggingExited(_ sender: NSDraggingInfo?) {
        hideDropIndicator()
        onExternalFileDropTargeted?(false)
    }

    override func draggingEnded(_ sender: NSDraggingInfo) {
        hideDropIndicator()
        onExternalFileDropTargeted?(false)
    }

    override func prepareForDragOperation(_ sender: NSDraggingInfo) -> Bool {
        if let paths = extractDraggedPhotoPaths(from: sender), !paths.isEmpty {
            return isReorderEnabledProvider?() == true
        }
        if let urls = extractDraggedFileURLs(from: sender), !urls.isEmpty {
            return true
        }
        return false
    }

    override func performDragOperation(_ sender: NSDraggingInfo) -> Bool {
        defer {
            hideDropIndicator()
            onExternalFileDropTargeted?(false)
        }
        if let paths = extractDraggedPhotoPaths(from: sender), !paths.isEmpty {
            guard isReorderEnabledProvider?() == true else {
                return false
            }
            let point = convert(sender.draggingLocation, from: nil)
            guard let target = resolveDropTarget(at: point) else {
                return false
            }
            onReorderDropAtIndex?(paths, target.insertionIndex)
            return true
        }
        if let urls = extractDraggedFileURLs(from: sender), !urls.isEmpty {
            return onExternalFileDrop?(urls) ?? false
        }
        return false
    }

    override func concludeDragOperation(_ sender: NSDraggingInfo?) {
        hideDropIndicator()
        onExternalFileDropTargeted?(false)
    }

    private func updateDropSession(_ sender: NSDraggingInfo) -> NSDragOperation {
        if let paths = extractDraggedPhotoPaths(from: sender), !paths.isEmpty {
            onExternalFileDropTargeted?(false)
            guard isReorderEnabledProvider?() == true else {
                hideDropIndicator()
                return []
            }
            let point = convert(sender.draggingLocation, from: nil)
            autoScrollIfNeeded(at: point)

            guard let target = resolveDropTarget(at: point) else {
                hideDropIndicator()
                return []
            }

            showDropIndicator(at: target.indicatorFrame)
            return .move
        }

        if let urls = extractDraggedFileURLs(from: sender), !urls.isEmpty {
            hideDropIndicator()
            onExternalFileDropTargeted?(true)
            return .copy
        }

        hideDropIndicator()
        onExternalFileDropTargeted?(false)
        return []
    }

    private func extractDraggedPhotoPaths(from sender: NSDraggingInfo) -> [String]? {
        guard let str = sender.draggingPasteboard.string(forType: .string) else {
            return nil
        }
        return PhotoDragPayload.decode(str)
    }

    private func extractDraggedFileURLs(from sender: NSDraggingInfo) -> [URL]? {
        let urls = sender.draggingPasteboard.readObjects(
            forClasses: [NSURL.self],
            options: [.urlReadingFileURLsOnly: true]
        ) as? [URL]
        return (urls?.isEmpty == false) ? urls : nil
    }

    private func showDropIndicator(at frame: NSRect) {
        addSubview(dropIndicatorView, positioned: .above, relativeTo: nil)
        dropIndicatorView.layer?.backgroundColor = NSColor.controlAccentColor.cgColor
        dropIndicatorView.frame = frame
        dropIndicatorView.isHidden = false
    }

    private func hideDropIndicator() {
        dropIndicatorView.isHidden = true
    }

    private func autoScrollIfNeeded(at pointInCollection: NSPoint) {
        guard let sv = enclosingScrollView else { return }
        let visible = sv.contentView.bounds
        let edgeMargin: CGFloat = 36
        let step: CGFloat = 14
        let contentHeight = max(frame.height, collectionViewLayout?.collectionViewContentSize.height ?? frame.height)
        let maxY = max(0, contentHeight - visible.height)

        if pointInCollection.y < visible.minY + edgeMargin && visible.minY > 0 {
            sv.contentView.scroll(to: NSPoint(x: visible.origin.x, y: max(0, visible.minY - step)))
            sv.reflectScrolledClipView(sv.contentView)
        } else if pointInCollection.y > visible.maxY - edgeMargin && visible.minY < maxY {
            sv.contentView.scroll(to: NSPoint(x: visible.origin.x, y: min(maxY, visible.minY + step)))
            sv.reflectScrolledClipView(sv.contentView)
        }
    }

    private func resolveDropTarget(at point: NSPoint) -> (insertionIndex: Int, indicatorFrame: NSRect)? {
        let count = numberOfItems(inSection: 0)
        guard count > 0 else { return nil }

        func indicatorRect(leftOf frame: NSRect) -> NSRect {
            NSRect(x: frame.minX - 7.5, y: frame.minY + 4, width: 3, height: max(20, frame.height - 8))
        }

        func indicatorRect(rightOf frame: NSRect) -> NSRect {
            NSRect(x: frame.maxX + 4.5, y: frame.minY + 4, width: 3, height: max(20, frame.height - 8))
        }

        if let ip = itemIndexPath(at: point),
           let attr = layoutAttributesForItem(at: ip) {
            if point.x < attr.frame.midX {
                return (ip.item, indicatorRect(leftOf: attr.frame))
            } else {
                return (ip.item + 1, indicatorRect(rightOf: attr.frame))
            }
        }

        var candidateAttrs: [(index: Int, frame: NSRect)] = indexPathsForVisibleItems().compactMap { ip in
            guard ip.item < count, let attr = layoutAttributesForItem(at: ip) else { return nil }
            return (ip.item, attr.frame)
        }
        if candidateAttrs.isEmpty {
            candidateAttrs = (0..<count).compactMap { idx in
                let ip = IndexPath(item: idx, section: 0)
                guard let attr = layoutAttributesForItem(at: ip) else { return nil }
                return (idx, attr.frame)
            }
        }
        guard !candidateAttrs.isEmpty else { return nil }

        if let lastAttr = layoutAttributesForItem(at: IndexPath(item: count - 1, section: 0)),
           point.y > lastAttr.frame.maxY + 8 {
            return (count, indicatorRect(rightOf: lastAttr.frame))
        }

        let sameRow = candidateAttrs.filter { point.y >= $0.frame.minY - 8 && point.y <= $0.frame.maxY + 8 }
        let rowItems: [(index: Int, frame: NSRect)]
        if !sameRow.isEmpty {
            rowItems = sameRow
        } else if let closestMidY = candidateAttrs.min(by: { abs($0.frame.midY - point.y) < abs($1.frame.midY - point.y) })?.frame.midY {
            rowItems = candidateAttrs.filter { abs($0.frame.midY - closestMidY) < 4 }
        } else {
            rowItems = candidateAttrs
        }

        guard let nearest = rowItems.min(by: { a, b in
            let distA = point.x < a.frame.minX ? (a.frame.minX - point.x) : (point.x > a.frame.maxX ? (point.x - a.frame.maxX) : 0)
            let distB = point.x < b.frame.minX ? (b.frame.minX - point.x) : (point.x > b.frame.maxX ? (point.x - b.frame.maxX) : 0)
            return distA < distB
        }) else {
            return nil
        }

        if point.x < nearest.frame.midX {
            return (nearest.index, indicatorRect(leftOf: nearest.frame))
        } else {
            return (nearest.index + 1, indicatorRect(rightOf: nearest.frame))
        }
    }
}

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
        context.coordinator.reloadDataIfNeeded()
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
        private var currentPhotos: [PhotoRecord] = []
        
        private var hasScrolledInitial: Bool = false
        var isUserDirectClick: Bool = false
        
        init(_ parent: PhotoGridCollectionView) {
            self.parent = parent
            self.lastPhotoCount = parent.photos.count
            self.lastSelectedPath = parent.selectedPhoto?.filePath
            self.lastSelectedPaths = parent.selectedPhotoPaths
            self.lastBulkMode = parent.isBulkMode
            self.lastFolderPath = parent.currentFolderPath
            self.lastCanvasMode = parent.canvasMode
            self.lastActiveAlbumId = parent.activeAlbum?.id
            self.currentPhotos = parent.photos
        }
        
        func reloadDataIfNeeded() {
            let count = parent.photos.count
            let path = parent.selectedPhoto?.filePath
            let bulk = parent.isBulkMode
            let folder = parent.currentFolderPath
            let mode = parent.canvasMode
            
            let folderChanged = folder != lastFolderPath
            if folderChanged {
                lastFolderPath = folder
                hasScrolledInitial = false
            }
            
            let countChanged = count != lastPhotoCount
            let selectionChanged = path != lastSelectedPath
            let selPathsChanged = parent.selectedPhotoPaths != lastSelectedPaths
            let bulkChanged = bulk != lastBulkMode
            let modeChanged = mode != lastCanvasMode
            let activeAlbumChanged = lastActiveAlbumId != parent.activeAlbum?.id
            let photosChanged = currentPhotos != parent.photos
            
            let structuralChanged = countChanged || bulkChanged || photosChanged || folderChanged || activeAlbumChanged
            let selectionOnlyChanged = !structuralChanged && (selectionChanged || selPathsChanged)
            
            if structuralChanged {
                // If the photo count changed (e.g. toggling Originals Only / All Copies),
                // capture the top visible original in the viewport so the user remains
                // anchored in the exact same visual ballpark.
                let anchorPhoto = countChanged ? findTopVisiblePhoto(in: currentPhotos) : nil
                
                lastPhotoCount = count
                lastSelectedPath = path
                lastSelectedPaths = parent.selectedPhotoPaths
                lastBulkMode = bulk
                lastActiveAlbumId = parent.activeAlbum?.id
                currentPhotos = parent.photos
                collectionView?.reloadData()
                
                if let anchor = anchorPhoto, countChanged {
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
            
            // 1. Initial scroll on startup / restart or folder change
            if !hasScrolledInitial && count > 0 && parent.selectedPhoto != nil {
                hasScrolledInitial = true
                DispatchQueue.main.async { [weak self] in
                    self?.scrollToSelected(centered: true)
                }
            } else if switchedToGrid && parent.selectedPhoto != nil {
                // 2. Returning from detail mode back to grid mode
                DispatchQueue.main.async { [weak self] in
                    self?.scrollToSelected(centered: true)
                }
            } else if !countChanged && selectionChanged && !isUserDirectClick && parent.selectedPhoto != nil {
                // 3. Selection change via keyboard navigation (arrow keys)
                DispatchQueue.main.async { [weak self] in
                    self?.scrollToSelected(centered: false)
                }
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

            return menu
        }
    }
}
