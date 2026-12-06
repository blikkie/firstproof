import SwiftUI
import AppKit
import FirstProofBridge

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

