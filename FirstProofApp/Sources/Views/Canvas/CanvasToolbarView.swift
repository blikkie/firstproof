import SwiftUI
import AppKit
import FirstProofBridge

@MainActor
struct CanvasToolbarView: View {
    @Environment(AppViewModel.self) private var viewModel
    @State private var showHdrUnavailablePopover: Bool = false

    var body: some View {
        @Bindable var viewModel = viewModel
        VStack(spacing: 0) {
            // MARK: - Toolbar Header
            ViewThatFits(in: .horizontal) {
                HStack(spacing: 12) {
                    leadingHeader
                        .fixedSize(horizontal: true, vertical: false)
                    Spacer(minLength: 12)
                    HStack(spacing: 10) {
                        trailingControls
                    }
                    .fixedSize(horizontal: true, vertical: false)
                }

                VStack(alignment: .leading, spacing: 8) {
                    HStack(spacing: 12) {
                        leadingHeader
                        Spacer(minLength: 0)
                    }
                    ToolbarWrapLayout(horizontalSpacing: 8, verticalSpacing: 6) {
                        trailingControls
                    }
                }
            }
            .padding(.horizontal, 16)
            .padding(.vertical, 8)
            .background(Color(NSColor.windowBackgroundColor))
            
            Divider()
            
            if viewModel.canvasMode == .grid,
               let album = viewModel.activeAlbum,
               let description = album.description,
               !description.isEmpty {
                HStack(alignment: .center, spacing: 10) {
                    Text(description)
                        .font(.caption)
                        .foregroundColor(.secondary)
                        .lineLimit(2)
                    Spacer()
                    Button("Edit") {
                        viewModel.presentEditAlbumSheet(album)
                    }
                    .font(.caption2)
                    .buttonStyle(.plain)
                    .foregroundColor(.accentColor)
                }
                .padding(.horizontal, 16)
                .padding(.vertical, 6)
                .background(Color(NSColor.controlBackgroundColor).opacity(0.6))
                Divider()
            }
            
        }
    }

    @ViewBuilder
    private var leadingHeader: some View {
        @Bindable var viewModel = viewModel
        HStack(spacing: 12) {
            Picker("View Mode", selection: $viewModel.canvasMode) {
                Label("Grid", systemImage: "square.grid.3x3.fill").tag(CanvasMode.grid)
                Label("Detail", systemImage: "photo.fill").tag(CanvasMode.detail)
            }
            .pickerStyle(.segmented)
            .frame(width: 150)

            HStack(spacing: 6) {
                if let album = viewModel.activeAlbum {
                    Image(systemName: "rectangle.stack.fill").foregroundColor(.accentColor).font(.caption)
                    Text(album.name).font(.subheadline).fontWeight(.semibold).lineLimit(1).truncationMode(.tail)
                } else if let smartAlbum = viewModel.activeSmartAlbum {
                    Image(systemName: smartAlbum.id < 0 ? "sparkles" : "gearshape.2.fill").foregroundColor(.accentColor).font(.caption)
                    Text(smartAlbum.name).font(.subheadline).fontWeight(.semibold).lineLimit(1).truncationMode(.tail)
                    if smartAlbum.id >= 0 {
                        Button("Edit Rules") { viewModel.presentEditSmartAlbumSheet(smartAlbum) }
                            .font(.caption2).buttonStyle(.plain).foregroundColor(.accentColor).fixedSize()
                    }
                } else {
                    switch viewModel.currentScope {
                    case .mainLibrary:
                        Image(systemName: "photo.stack.fill").foregroundColor(.accentColor).font(.caption)
                        Text("Main Library").font(.subheadline).fontWeight(.semibold).lineLimit(1).truncationMode(.tail)
                    case .session(let folderPath):
                        let isExt = folderPath.hasPrefix("/Volumes/") && !folderPath.hasPrefix("/Volumes/Macintosh HD")
                        Image(systemName: isExt ? "externaldrive.fill" : "folder.fill")
                            .foregroundColor(isExt ? .orange : .accentColor).font(.caption)
                        Text(URL(fileURLWithPath: folderPath).lastPathComponent)
                            .font(.subheadline).fontWeight(.semibold).lineLimit(1).truncationMode(.tail)
                    }
                }

                if viewModel.statusFilter == "pick" {
                    Text("› Picks").font(.caption).fontWeight(.semibold).foregroundColor(.green).fixedSize()
                } else if viewModel.statusFilter == "reject" {
                    Text("› Rejects").font(.caption).fontWeight(.semibold).foregroundColor(.red).fixedSize()
                }

                if viewModel.selectedPhotoPaths.count > 1 {
                    Text("(\(viewModel.filteredPhotos.count) • \(viewModel.selectedPhotoPaths.count) Selected)")
                        .font(.caption).foregroundColor(.accentColor).fontWeight(.medium).fixedSize()
                } else {
                    Text("(\(viewModel.filteredPhotos.count) Photos)")
                        .font(.caption).foregroundColor(.secondary).fixedSize()
                }
            }
        }
    }

    @ViewBuilder
    private var trailingControls: some View {
        if viewModel.canvasMode == .grid {
            gridControls
        } else if viewModel.canvasMode == .detail {
            detailControls
        }
    }

    @ViewBuilder
    private var gridControls: some View {
        @Bindable var viewModel = viewModel
        if let album = viewModel.activeAlbum,
           viewModel.sortOrder == .customSequence,
           !viewModel.canReorderActiveAlbum {
            Text("Clear filters to reorder")
                .font(.system(size: 11, weight: .medium, design: .rounded))
                .foregroundColor(.secondary)
                .padding(.horizontal, 8)
                .padding(.vertical, 4)
                .background(Capsule().fill(Color.secondary.opacity(0.10)))
                .help("Drag-and-drop sequence reordering in \"\(album.name)\" is disabled while sidebar filters hide items.")
        }

        Menu {
            if viewModel.activeAlbumId != nil {
                Button {
                    viewModel.sortOrder = .customSequence
                } label: {
                    Label("Custom Sequence", systemImage: viewModel.sortOrder == .customSequence ? "checkmark" : "")
                }
                Divider()
            }
            ForEach([CatalogSortOrder.dateNewest, .dateOldest, .fileName, .ratingDescending], id: \.self) { order in
                Button {
                    viewModel.sortOrder = order
                } label: {
                    Label(order.displayTitle, systemImage: viewModel.sortOrder == order ? "checkmark" : "")
                }
            }
            if let album = viewModel.activeAlbum {
                Divider()
                if viewModel.sortOrder != .customSequence {
                    Button("Save Current Order as Custom Sequence") {
                        viewModel.saveCurrentOrderAsCustomSequence()
                    }
                }
                Menu("Reset Sequence") {
                    Button("Capture Date (Oldest First)") {
                        viewModel.requestResetAlbumSequence(albumId: album.id, albumName: album.name, to: .dateOldest)
                    }
                    Button("Capture Date (Newest First)") {
                        viewModel.requestResetAlbumSequence(albumId: album.id, albumName: album.name, to: .dateNewest)
                    }
                    Button("File Name") {
                        viewModel.requestResetAlbumSequence(albumId: album.id, albumName: album.name, to: .fileName)
                    }
                    Button("Rating") {
                        viewModel.requestResetAlbumSequence(albumId: album.id, albumName: album.name, to: .ratingDescending)
                    }
                }
            }
        } label: {
            HStack(spacing: 4) {
                Image(systemName: "arrow.up.arrow.down")
                    .font(.system(size: 10, weight: .semibold))
                Text(viewModel.sortOrder.displayTitle)
                    .font(.system(size: 11, weight: .semibold, design: .rounded))
            }
            .padding(.horizontal, 8)
            .padding(.vertical, 4)
            .background(Capsule().fill(Color.secondary.opacity(0.12)))
            .foregroundColor(.secondary)
        }
        .menuStyle(.borderlessButton)
        .fixedSize()
        .help("Sort photos in Grid view")

        HStack(spacing: 2) {
            Button {
                viewModel.rawOnlyFilter = false
            } label: {
                Text("All Formats")
                    .font(.system(size: 11, weight: .semibold, design: .rounded))
                    .padding(.horizontal, 8)
                    .padding(.vertical, 4)
                    .background(Capsule().fill(!viewModel.rawOnlyFilter ? Color.accentColor.opacity(0.22) : Color.clear))
                    .overlay(Capsule().stroke(!viewModel.rawOnlyFilter ? Color.accentColor.opacity(0.4) : Color.clear, lineWidth: 1))
                    .foregroundColor(!viewModel.rawOnlyFilter ? .primary : .secondary)
            }
            .buttonStyle(.plain)

            Button {
                viewModel.rawOnlyFilter = true
            } label: {
                Text("RAW Only")
                    .font(.system(size: 11, weight: .semibold, design: .rounded))
                    .padding(.horizontal, 8)
                    .padding(.vertical, 4)
                    .background(Capsule().fill(viewModel.rawOnlyFilter ? Color.accentColor.opacity(0.22) : Color.clear))
                    .overlay(Capsule().stroke(viewModel.rawOnlyFilter ? Color.accentColor.opacity(0.4) : Color.clear, lineWidth: 1))
                    .foregroundColor(viewModel.rawOnlyFilter ? .primary : .secondary)
            }
            .buttonStyle(.plain)
        }
        .padding(2)
        .background(Capsule().fill(Color.secondary.opacity(0.12)))
        .help("Filter out raster JPEGs/PNGs to focus strictly on camera RAW negatives")

        HStack(spacing: 5) {
            Image(systemName: "square.grid.3x3")
                .font(.system(size: 10))
                .foregroundColor(.secondary)
            Slider(value: $viewModel.gridTileSize, in: 100...320)
                .frame(width: 76)
                .controlSize(.mini)
            Image(systemName: "square.grid.2x2")
                .font(.system(size: 10))
                .foregroundColor(.secondary)
        }
        .help("Adjust contact sheet grid thumbnail size")

        Button {
            viewModel.toggleHideDerivativeClones()
        } label: {
            HStack(spacing: 5) {
                Image(systemName: viewModel.hideDerivativeClones ? "square.stack.3d.down.right.fill" : "square.stack.3d.down.right")
                    .font(.system(size: 11, weight: .semibold))
                Text(viewModel.hideDerivativeClones ? "Originals Only" : "All Copies")
                    .font(.system(size: 11, weight: .semibold, design: .rounded))
            }
            .padding(.horizontal, 8)
            .padding(.vertical, 4)
            .background(Capsule().fill(viewModel.hideDerivativeClones ? Color.accentColor.opacity(0.18) : Color.secondary.opacity(0.12)))
            .overlay(Capsule().stroke(viewModel.hideDerivativeClones ? Color.accentColor.opacity(0.4) : Color.clear, lineWidth: 1))
            .foregroundColor(viewModel.hideDerivativeClones ? .primary : .secondary)
        }
        .buttonStyle(.plain)
        .help(viewModel.hideDerivativeClones
            ? "Originals Only: Showing authentic original captures (excludes export copies like _edited.jpg, -1.dng). Click to show all files."
            : "Showing all files including export copies. Click to show Originals Only.")

        if viewModel.isInRejectsFilter {
            let rejectCount = viewModel.selectedRejectsForTrash.count
            Button {
                viewModel.promptTrashSelectedRejects()
            } label: {
                HStack(spacing: 5) {
                    Image(systemName: "trash")
                        .font(.system(size: 11, weight: .semibold))
                    Text(rejectCount > 0 ? "Move \(rejectCount) to Trash" : "Move to Trash")
                        .font(.system(size: 11, weight: .semibold, design: .rounded))
                }
                .padding(.horizontal, 8)
                .padding(.vertical, 4)
                .background(Capsule().fill(rejectCount > 0 ? Color.red.opacity(0.20) : Color.secondary.opacity(0.10)))
                .overlay(Capsule().stroke(rejectCount > 0 ? Color.red.opacity(0.45) : Color.clear, lineWidth: 1))
                .foregroundColor(rejectCount > 0 ? .red : .secondary)
            }
            .buttonStyle(.plain)
            .disabled(rejectCount == 0)
            .help(rejectCount > 0
                ? "Move \(rejectCount) selected rejected \(rejectCount == 1 ? "photo" : "photos") and companion .xmp sidecars to macOS Trash"
                : "Select rejected photos to move to Trash")
        }
    }

    @ViewBuilder
    private var detailControls: some View {
        // Apple EDR & HDR Radiance Toggle (Story 18.1 - Detail / Loupe View only)
        let isHdrReady = viewModel.isScreenHdrCapable && viewModel.edrHeadroom > 1.0
        let isHdrActive = isHdrReady && viewModel.isHdrEnabled

        Button {
            if isHdrReady {
                withAnimation(.easeInOut(duration: 0.2)) {
                    viewModel.isHdrEnabled.toggle()
                }
            } else {
                showHdrUnavailablePopover = true
                DispatchQueue.main.asyncAfter(deadline: .now() + 4.0) {
                    showHdrUnavailablePopover = false
                }
            }
        } label: {
            HStack(spacing: 5) {
                Image(systemName: isHdrActive ? "sun.max.trianglebadge.exclamationmark.fill" : "sun.max.fill")
                    .font(.system(size: 11, weight: .bold))
                    .foregroundColor(isHdrActive ? .yellow : .secondary)

                if isHdrReady {
                    Text(viewModel.isHdrEnabled ? String(format: "HDR %.1fx", viewModel.edrHeadroom) : "SDR")
                        .font(.system(size: 11, weight: .semibold, design: .rounded))
                        .foregroundColor(viewModel.isHdrEnabled ? .primary : .secondary)
                } else {
                    Text("SDR (1.0x)")
                        .font(.system(size: 11, weight: .semibold, design: .rounded))
                        .foregroundColor(.secondary)
                }
            }
            .padding(.horizontal, 8)
            .padding(.vertical, 4)
            .background(Capsule().fill(isHdrActive ? Color.yellow.opacity(0.18) : Color.secondary.opacity(0.12)))
            .overlay(Capsule().stroke(isHdrActive ? Color.yellow.opacity(0.4) : Color.clear, lineWidth: 1))
        }
        .buttonStyle(.plain)
        .help(isHdrReady
            ? (viewModel.isHdrEnabled ? "HDR Radiance active (\(String(format: "%.1fx", viewModel.edrHeadroom)) headroom). Click for SDR soft-proofing." : "SDR soft-proofing mode. Click for HDR Radiance.")
            : "Current display is SDR (headroom: 1.0x). Click for info on unlocking HDR.")
        .popover(isPresented: $showHdrUnavailablePopover, arrowEdge: .bottom) {
            VStack(alignment: .leading, spacing: 8) {
                HStack(spacing: 6) {
                    Image(systemName: "sun.max.trianglebadge.exclamationmark.fill").foregroundColor(.yellow).font(.headline)
                    Text("HDR Unavailable on This Display").font(.headline)
                }
                Text("Your current display is running in Standard Dynamic Range (1.0× headroom), so highlights cannot physically illuminate beyond standard SDR white.")
                    .font(.caption).foregroundColor(.secondary).fixedSize(horizontal: false, vertical: true)
                Divider()
                VStack(alignment: .leading, spacing: 4) {
                    Text("To experience HDR / EDR:").font(.caption).fontWeight(.semibold)
                    HStack(alignment: .top, spacing: 5) {
                        Text("•").foregroundColor(.secondary)
                        Text("Connect an Apple Liquid Retina XDR (MacBook Pro), Studio Display, or HDR10 monitor.").font(.caption2).foregroundColor(.secondary)
                    }
                    HStack(alignment: .top, spacing: 5) {
                        Text("•").foregroundColor(.secondary)
                        Text("Dimming display brightness in macOS Control Center can unlock EDR headroom relative to SDR white.").font(.caption2).foregroundColor(.secondary)
                    }
                    HStack(alignment: .top, spacing: 5) {
                        Text("•").foregroundColor(.secondary)
                        Text("Export with \"Ultra HDR (ISO 21496-1)\" to view the gain map on iPhone, Android, and HDR browsers.").font(.caption2).foregroundColor(.secondary)
                    }
                }
            }
            .padding(14)
            .frame(width: 320)
        }

        // MARK: - ColorSync Soft Proofing Pill (Story 3.4)
        Menu {
            Section("Soft Proofing") {
                Toggle("Enable Soft Proofing (Cmd+Y)", isOn: Binding(
                    get: { viewModel.isSoftProofActive },
                    set: { _ in viewModel.toggleSoftProof() }
                ))
                Toggle("Gamut Warning (Shift+Cmd+Y)", isOn: Binding(
                    get: { viewModel.isGamutWarningActive },
                    set: { _ in viewModel.toggleGamutWarning() }
                ))
            }

            Section("Proofing Profile") {
                ForEach(viewModel.availableIccProfiles, id: \.id) { profile in
                    Button {
                        viewModel.selectProofProfile(id: profile.id)
                        if !viewModel.isSoftProofActive {
                            viewModel.isSoftProofActive = true
                        }
                    } label: {
                        HStack {
                            Text(profile.description)
                            if viewModel.selectedProofProfileId == profile.id {
                                Image(systemName: "checkmark")
                            }
                        }
                    }
                }
            }

            Section("Rendering Intent") {
                Button("Relative Colorimetric") { viewModel.setProofRenderingIntent(.relativeColorimetric) }
                Button("Perceptual") { viewModel.setProofRenderingIntent(.perceptual) }
                Button("Simulate Paper & Ink (Absolute)") { viewModel.setProofRenderingIntent(.absoluteColorimetric) }
            }
        } label: {
            HStack(spacing: 5) {
                Image(systemName: viewModel.isSoftProofActive ? "printer.fill" : "printer")
                    .font(.system(size: 11, weight: .semibold))
                    .foregroundColor(viewModel.isSoftProofActive ? .accentColor : .secondary)
                Text(viewModel.isSoftProofActive ? "Proof: \(viewModel.selectedProofProfileTitle)" : "Proof: Off")
                    .font(.system(size: 11, weight: .semibold, design: .rounded))
                    .foregroundColor(viewModel.isSoftProofActive ? .primary : .secondary)
                    .lineLimit(1)
                    .truncationMode(.tail)
                if viewModel.isGamutWarningActive {
                    Circle().fill(Color.cyan).frame(width: 6, height: 6)
                }
            }
            .padding(.horizontal, 8)
            .padding(.vertical, 4)
            .background(Capsule().fill(viewModel.isSoftProofActive ? Color.accentColor.opacity(0.18) : Color.secondary.opacity(0.12)))
            .overlay(Capsule().stroke(viewModel.isSoftProofActive ? Color.accentColor.opacity(0.4) : Color.clear, lineWidth: 1))
        }
        .buttonStyle(.plain)
        .help(viewModel.isSoftProofActive
            ? "Soft proofing active with '\(viewModel.selectedProofProfileTitle)'. Click to configure or toggle with Cmd+Y."
            : "Click to enable soft proofing (Cmd+Y) to simulate print or web output.")
    }
}

private struct ToolbarWrapLayout: Layout {
    var horizontalSpacing: CGFloat = 8
    var verticalSpacing: CGFloat = 6

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let maxWidth = proposal.width ?? .infinity
        var x: CGFloat = 0
        var y: CGFloat = 0
        var rowHeight: CGFloat = 0
        var usedWidth: CGFloat = 0
        for subview in subviews {
            let size = subview.sizeThatFits(.unspecified)
            if x > 0 && x + size.width > maxWidth {
                x = 0
                y += rowHeight + verticalSpacing
                rowHeight = 0
            }
            x += size.width + horizontalSpacing
            usedWidth = max(usedWidth, x - horizontalSpacing)
            rowHeight = max(rowHeight, size.height)
        }
        return CGSize(width: usedWidth, height: y + rowHeight)
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        var x = bounds.minX
        var y = bounds.minY
        var rowHeight: CGFloat = 0
        for subview in subviews {
            let size = subview.sizeThatFits(.unspecified)
            if x > bounds.minX && x + size.width > bounds.maxX {
                x = bounds.minX
                y += rowHeight + verticalSpacing
                rowHeight = 0
            }
            subview.place(at: CGPoint(x: x, y: y), anchor: .topLeading, proposal: ProposedViewSize(size))
            x += size.width + horizontalSpacing
            rowHeight = max(rowHeight, size.height)
        }
    }
}
