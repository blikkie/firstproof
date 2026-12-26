import SwiftUI
import AppKit
import FirstProofBridge

// MARK: - Pass-Through Views & AppKit Context Menu Helper
final class PassThroughView: NSView {
    override func hitTest(_ point: NSPoint) -> NSView? {
        nil
    }
}

final class PassThroughHostingView<Content: View>: NSHostingView<Content> {
    override func hitTest(_ point: NSPoint) -> NSView? {
        nil
    }
}

final class GridDragSource: NSObject, NSDraggingSource {
    var onEnded: ((NSDragOperation) -> Void)?

    func draggingSession(_ session: NSDraggingSession, sourceOperationMaskFor context: NSDraggingContext) -> NSDragOperation {
        context == .withinApplication ? [.move, .copy] : .copy
    }

    func draggingSession(_ session: NSDraggingSession, endedAt screenPoint: NSPoint, operation: NSDragOperation) {
        onEnded?(operation)
    }
}

final class BlockMenuItem: NSMenuItem {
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
    var targetTileWidth: CGFloat = 180
    private var anchorItemIndex: Int?
    private var lastWidth: CGFloat = 0
    private var lastTileWidth: CGFloat = 180
    private var lastCols: Int = 0
    
    override func prepare() {
        super.prepare()
        guard let cv = collectionView else { return }
        let currentWidth = cv.bounds.width
        guard currentWidth > 50 else { return }
        
        let availableWidth = max(100, currentWidth - 32)
        let targetWidth = max(100, min(320, targetTileWidth))
        let spacing: CGFloat = 12
        let cols = max(1, Int((availableWidth + spacing) / (targetWidth + spacing)))
        
        if lastWidth != currentWidth || abs(lastTileWidth - targetWidth) > 0.5 {
            let shouldAlign = !cv.inLiveResize && lastCols > 0 && lastCols != cols
            if shouldAlign {
                captureAnchor()
            }
            
            lastWidth = currentWidth
            lastTileWidth = targetWidth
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
        let targetWidth = max(100, min(320, targetTileWidth))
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


struct GridThumbnailCell: View, Equatable {
    let photo: PhotoRecord
    let isSelected: Bool
    let isActive: Bool
    let isBulkMode: Bool
    
    static func == (lhs: GridThumbnailCell, rhs: GridThumbnailCell) -> Bool {
        lhs.photo.filePath == rhs.photo.filePath &&
        lhs.photo.rating == rhs.photo.rating &&
        lhs.photo.status.caseInsensitiveCompare(rhs.photo.status) == .orderedSame &&
        lhs.isSelected == rhs.isSelected &&
        lhs.isActive == rhs.isActive &&
        lhs.isBulkMode == rhs.isBulkMode
    }
    
    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            ZStack(alignment: .topLeading) {
                ZStack(alignment: .bottomTrailing) {
                    AsyncThumbnailView(filePath: photo.filePath)
                        .id(photo.filePath)
                        .aspectRatio(3.0 / 2.0, contentMode: .fit)
                        .frame(maxWidth: .infinity)
                        .clipShape(RoundedRectangle(cornerRadius: 6))
                    
                    let status = photo.status.lowercased()
                    if status == "pick" {
                        Image(systemName: "flag.fill")
                            .foregroundColor(.green)
                            .padding(6)
                    } else if status == "reject" {
                        Image(systemName: "xmark.circle.fill")
                            .foregroundColor(.red)
                            .padding(6)
                    }
                }
                
                // Selection indicator badge
                if isSelected {
                    Image(systemName: "checkmark.circle.fill")
                        .symbolRenderingMode(.palette)
                        .foregroundStyle(Color.black, Color.white)
                        .font(.system(size: 16, weight: .semibold))
                        .padding(6)
                        .shadow(color: .black.opacity(0.35), radius: 2, x: 0, y: 1)
                } else if isBulkMode {
                    Image(systemName: "circle")
                        .foregroundColor(.white.opacity(0.7))
                        .background(Circle().fill(Color.black.opacity(0.35)).padding(1))
                        .font(.system(size: 16))
                        .padding(6)
                }
            }
            
            Text(URL(fileURLWithPath: photo.filePath).lastPathComponent)
                .font(.caption)
                .lineLimit(1)
            
            HStack(spacing: 1) {
                if let rating = photo.rating, rating > 0 {
                    ForEach(1...Int(rating), id: \.self) { _ in
                        Image(systemName: "star.fill")
                            .font(.system(size: 8))
                            .foregroundColor(.yellow)
                    }
                } else {
                    // Empty placeholder reserving consistent height so layout never jumps
                    Image(systemName: "star")
                        .font(.system(size: 8))
                        .foregroundColor(.clear)
                }
            }
            .frame(height: 10, alignment: .leading)
        }
        .padding(8)
        .background(isSelected ? Color.accentColor.opacity(0.22) : Color(NSColor.controlBackgroundColor))
        .cornerRadius(8)
        .overlay(
            RoundedRectangle(cornerRadius: 8)
                .stroke(
                    isActive ? (isBulkMode && !isSelected ? Color.white.opacity(0.9) : Color.accentColor) : (isSelected ? Color.accentColor.opacity(0.6) : Color.clear),
                    lineWidth: isActive ? 2.5 : 1.5
                )
        )
    }
}

