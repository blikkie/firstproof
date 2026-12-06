import SwiftUI
import AppKit
import FirstProofBridge

@MainActor
public struct LibrarySidebarView: View {
    @Environment(AppViewModel.self) private var viewModel
    @State private var hoveredFolderPath: String? = nil
    @State private var isDropTargeted: Bool = false
    @State private var dropTargetedAlbumId: Int64? = nil
    @AppStorage("sidebarAlbumsExpanded") private var isAlbumsExpanded: Bool = true
    @AppStorage("sidebarSmartAlbumsExpanded") private var isSmartAlbumsExpanded: Bool = true
    @AppStorage("sidebarCamerasExpanded") private var isCamerasExpanded: Bool = true
    @AppStorage("sidebarFiltersExpanded") private var isFiltersExpanded: Bool = true
    @State private var showAllCameras: Bool = false
    
    public init() {}
    
    public var body: some View {
        @Bindable var bindableViewModel = viewModel
        VStack(alignment: .leading, spacing: 0) {
            ScrollView(.vertical, showsIndicators: false) {
                VStack(alignment: .leading, spacing: 14) {
                    // MARK: - 1. Main Library Section
                    VStack(alignment: .leading, spacing: 6) {
                        Text("MAIN LIBRARY")
                            .font(.caption2)
                            .fontWeight(.bold)
                            .foregroundColor(.secondary)
                            .padding(.horizontal, 12)

                        let isMainScope = viewModel.currentScope == .mainLibrary
                        let hasNoChildSelection = viewModel.activeAlbumId == nil
                            && viewModel.activeSmartAlbumId == nil
                            && viewModel.ratingFilter == nil
                            && viewModel.statusFilter == nil
                            && viewModel.cameraFilter == nil

                        Button(action: {
                            viewModel.clearAllFilters()
                            viewModel.selectScope(.mainLibrary)
                        }) {
                            HStack(spacing: 6) {
                                Image(systemName: isMainScope ? "chevron.down" : "chevron.right")
                                    .font(.system(size: 9, weight: .bold))
                                    .foregroundColor(.secondary)
                                    .frame(width: 10)

                                Image(systemName: "photo.stack.fill")
                                    .foregroundColor(isMainScope ? .accentColor : .secondary)
                                    .font(.subheadline)

                                Text("All Photos")
                                    .font(.subheadline)
                                    .fontWeight(isMainScope ? .semibold : .regular)

                                Spacer()

                                if isMainScope {
                                    Text("\(viewModel.photos.count)")
                                        .font(.caption2)
                                        .foregroundColor(.secondary)
                                }
                            }
                            .padding(.horizontal, 8)
                            .padding(.vertical, 6)
                            .background(
                                isMainScope
                                    ? (hasNoChildSelection ? Color.accentColor.opacity(0.18) : Color.secondary.opacity(0.10))
                                    : Color.clear
                            )
                            .cornerRadius(6)
                        }
                        .buttonStyle(.plain)
                        .padding(.horizontal, 4)
                        .contextMenu {
                            Button("Cull Duplicates in Library...") {
                                viewModel.promptCullDuplicates(for: nil)
                            }
                            Divider()
                            Button("Reveal in Finder") {
                                NSWorkspace.shared.selectFile(nil, inFileViewerRootedAtPath: viewModel.mainLibraryPath)
                            }
                        }

                        if isMainScope {
                            activeScopeChildrenView
                        }
                    }
                    .padding(.top, 10)

                    Divider()
                        .padding(.horizontal, 8)

                    // MARK: - 2. Project Sessions Section
                    VStack(alignment: .leading, spacing: 6) {
                        HStack {
                            Text("PROJECT SESSIONS")
                                .font(.caption2)
                                .fontWeight(.bold)
                                .foregroundColor(.secondary)
                            Spacer()
                            Button(action: { viewModel.promptOpenFolder() }) {
                                Image(systemName: "plus.circle.fill")
                                    .font(.subheadline)
                                    .foregroundColor(.accentColor)
                            }
                            .buttonStyle(.plain)
                            .help("Open Project Folder as Portable Session (Cmd+O)")
                        }
                        .padding(.horizontal, 12)
                        .padding(.vertical, 2)
                        .background(
                            RoundedRectangle(cornerRadius: 6)
                                .strokeBorder(isDropTargeted ? Color.accentColor : Color.clear, style: StrokeStyle(lineWidth: 1.5, dash: [4]))
                                .background(isDropTargeted ? Color.accentColor.opacity(0.08) : Color.clear)
                        )
                        .dropDestination(for: URL.self) { urls, _ in
                            NSApplication.shared.activate(ignoringOtherApps: true)
                            return viewModel.handleDroppedURLs(urls)
                        } isTargeted: { targeted in
                            withAnimation(.easeInOut(duration: 0.15)) {
                                isDropTargeted = targeted
                            }
                        }

                        if viewModel.openedFolders.isEmpty {
                            VStack(spacing: 4) {
                                Button(action: { viewModel.promptOpenFolder() }) {
                                    HStack(spacing: 6) {
                                        Image(systemName: "folder.badge.plus")
                                        Text("Open Session...")
                                    }
                                    .font(.caption)
                                    .frame(maxWidth: .infinity, alignment: .leading)
                                    .padding(.horizontal, 10)
                                    .padding(.vertical, 6)
                                }
                                .buttonStyle(.bordered)

                                Text("or drag folders here")
                                    .font(.caption2)
                                    .foregroundColor(.secondary)
                                    .padding(.top, 2)
                            }
                            .padding(.horizontal, 8)
                            .padding(.vertical, 4)
                            .background(
                                RoundedRectangle(cornerRadius: 8)
                                    .strokeBorder(isDropTargeted ? Color.accentColor : Color.clear, style: StrokeStyle(lineWidth: 1.5, dash: [4]))
                                    .background(isDropTargeted ? Color.accentColor.opacity(0.08) : Color.clear)
                            )
                            .dropDestination(for: URL.self) { urls, _ in
                                NSApplication.shared.activate(ignoringOtherApps: true)
                                return viewModel.handleDroppedURLs(urls)
                            } isTargeted: { targeted in
                                withAnimation(.easeInOut(duration: 0.15)) {
                                    isDropTargeted = targeted
                                }
                            }
                        } else {
                            VStack(alignment: .leading, spacing: 4) {
                                ForEach(viewModel.openedFolders, id: \.self) { folderPath in
                                    VStack(alignment: .leading, spacing: 4) {
                                        SessionItemRowView(
                                            folderPath: folderPath,
                                            hoveredFolderPath: $hoveredFolderPath
                                        )
                                        .padding(.horizontal, 4)
                                        .dropDestination(for: URL.self) { urls, _ in
                                            NSApplication.shared.activate(ignoringOtherApps: true)
                                            return viewModel.handleDroppedURLs(urls)
                                        } isTargeted: { targeted in
                                            withAnimation(.easeInOut(duration: 0.15)) {
                                                isDropTargeted = targeted
                                            }
                                        }

                                        if viewModel.currentScope == .session(folderPath: folderPath) {
                                            activeScopeChildrenView
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                .padding(.bottom, 12)
            }
            
            Spacer(minLength: 0)
            
            // MARK: - Footer Progress Indicators
            if viewModel.isImporting {
                VStack(alignment: .leading, spacing: 5) {
                    HStack(spacing: 6) {
                        Image(systemName: "square.and.arrow.down.fill")
                            .foregroundColor(.accentColor)
                            .font(.caption2)
                        Text(viewModel.importProgressTotal > 0
                             ? "Importing (\(viewModel.importProgressCurrent)/\(viewModel.importProgressTotal))"
                             : "Analyzing Library...")
                            .font(.caption2)
                            .fontWeight(.medium)
                            .lineLimit(1)
                        Spacer()
                        if viewModel.importProgressTotal > 0 && viewModel.importProgressCurrent > 0 {
                            let pct = Int((Double(viewModel.importProgressCurrent) / Double(max(1, viewModel.importProgressTotal))) * 100)
                            Text("\(pct)%")
                                .font(.system(.caption2, design: .monospaced))
                                .foregroundColor(.secondary)
                        }
                    }
                    
                    if viewModel.importProgressTotal > 0 {
                        ProgressView(
                            value: Double(viewModel.importProgressCurrent),
                            total: Double(max(1, viewModel.importProgressTotal))
                        )
                        .progressViewStyle(.linear)
                        .controlSize(.small)
                    } else {
                        ProgressView()
                            .progressViewStyle(.linear)
                            .controlSize(.small)
                    }
                    
                    if !viewModel.importCurrentFileName.isEmpty {
                        Text(viewModel.importCurrentFileName)
                            .font(.system(.caption2, design: .monospaced))
                            .foregroundColor(.secondary)
                            .lineLimit(1)
                            .truncationMode(.middle)
                    }
                }
                .padding(.horizontal, 12)
                .padding(.vertical, 8)
                .background(Color.accentColor.opacity(0.08))
                .cornerRadius(6)
                .padding(.horizontal, 8)
                .padding(.bottom, 8)
            } else if viewModel.isScanning {
                VStack(alignment: .leading, spacing: 5) {
                    HStack(spacing: 6) {
                        Image(systemName: "arrow.triangle.2.circlepath")
                            .foregroundColor(.accentColor)
                            .font(.caption2)
                        Text(viewModel.indexingProgressTotal > 0
                             ? "\(viewModel.indexingPhase) (\(viewModel.indexingProgressCompleted)/\(viewModel.indexingProgressTotal))"
                             : (viewModel.scanningStatusMessage ?? "Scanning..."))
                            .font(.caption2)
                            .fontWeight(.medium)
                            .lineLimit(1)
                        Spacer()
                        if viewModel.indexingProgressTotal > 0 && viewModel.indexingProgressCompleted > 0 {
                            let pct = Int((Double(viewModel.indexingProgressCompleted) / Double(max(1, viewModel.indexingProgressTotal))) * 100)
                            Text("\(pct)%")
                                .font(.system(.caption2, design: .monospaced))
                                .foregroundColor(.secondary)
                        }
                    }

                    if viewModel.indexingProgressTotal > 0 {
                        ProgressView(
                            value: Double(viewModel.indexingProgressCompleted),
                            total: Double(max(1, viewModel.indexingProgressTotal))
                        )
                        .progressViewStyle(.linear)
                        .controlSize(.small)
                    } else {
                        ProgressView()
                            .progressViewStyle(.linear)
                            .controlSize(.small)
                    }
                }
                .padding(.horizontal, 12)
                .padding(.vertical, 8)
                .background(Color.accentColor.opacity(0.08))
                .cornerRadius(6)
                .padding(.horizontal, 8)
                .padding(.bottom, 8)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(Color(NSColor.controlBackgroundColor))
        .sheet(isPresented: $bindableViewModel.isAlbumEditorPresented) {
            AlbumEditorSheetView()
                .environment(viewModel)
        }
        .sheet(isPresented: $bindableViewModel.isSmartAlbumEditorPresented) {
            SmartAlbumEditorSheetView()
                .environment(viewModel)
        }
        .alert(
            "Reset Custom Sequence?",
            isPresented: Binding(
                get: { viewModel.pendingSequenceReset != nil },
                set: { if !$0 { viewModel.pendingSequenceReset = nil } }
            ),
            presenting: viewModel.pendingSequenceReset
        ) { req in
            Button("Reset Sequence", role: .destructive) {
                viewModel.resetAlbumSequence(albumId: req.albumId, to: req.sortOrder)
                viewModel.pendingSequenceReset = nil
            }
            Button("Cancel", role: .cancel) {
                viewModel.pendingSequenceReset = nil
            }
        } message: { req in
            Text("Replace the saved custom print sequence for \"\(req.albumName)\" with \(req.sortOrder.displayTitle)?")
        }
    }

    @ViewBuilder
    private var activeScopeChildrenView: some View {
        HStack(alignment: .top, spacing: 0) {
            Rectangle()
                .fill(Color.secondary.opacity(0.18))
                .frame(width: 1)
                .padding(.leading, 14)
                .padding(.vertical, 2)

            VStack(alignment: .leading, spacing: 10) {
                nestedAlbumsSection
                nestedSmartAlbumsSection
                nestedCamerasSection
                nestedFiltersSection
            }
            .padding(.leading, 6)
            .padding(.trailing, 2)
        }
        .padding(.top, 2)
        .padding(.bottom, 4)
    }

    @ViewBuilder
    private var nestedAlbumsSection: some View {
        VStack(alignment: .leading, spacing: 4) {
            HStack(spacing: 6) {
                Button(action: {
                    withAnimation(.easeInOut(duration: 0.15)) {
                        isAlbumsExpanded.toggle()
                    }
                }) {
                    HStack(spacing: 4) {
                        Image(systemName: isAlbumsExpanded ? "chevron.down" : "chevron.right")
                            .font(.system(size: 8, weight: .bold))
                            .foregroundColor(.secondary)
                            .frame(width: 9)
                        Text("ALBUMS (\(viewModel.albums.count))")
                            .font(.caption2)
                            .fontWeight(.bold)
                            .foregroundColor(.secondary)
                    }
                }
                .buttonStyle(.plain)

                Spacer()

                Button(action: {
                    viewModel.presentNewAlbumSheet()
                }) {
                    Image(systemName: "plus.circle.fill")
                        .font(.caption)
                        .foregroundColor(.accentColor)
                }
                .buttonStyle(.plain)
                .help("Create New Manual Album")
            }
            .padding(.horizontal, 8)

            if isAlbumsExpanded {
                if viewModel.albums.isEmpty {
                    Button(action: {
                        viewModel.presentNewAlbumSheet()
                    }) {
                        HStack(spacing: 6) {
                            Image(systemName: "rectangle.stack.badge.plus")
                            Text("New Album...")
                        }
                        .font(.caption)
                        .foregroundColor(.secondary)
                        .padding(.horizontal, 8)
                        .padding(.vertical, 3)
                    }
                    .buttonStyle(.plain)
                } else {
                    ForEach(viewModel.albums, id: \.id) { album in
                        let isAlbumSelected = viewModel.activeAlbumId == album.id
                        let isAlbumTargeted = dropTargetedAlbumId == album.id
                        Button(action: {
                            viewModel.openAlbum(album.id)
                        }) {
                            HStack(spacing: 7) {
                                Image(systemName: "rectangle.stack.fill")
                                    .foregroundColor(isAlbumSelected ? .accentColor : .secondary)
                                    .font(.caption)
                                Text(album.name)
                                    .font(.subheadline)
                                    .fontWeight(isAlbumSelected ? .semibold : .regular)
                                    .lineLimit(1)
                                    .truncationMode(.tail)
                                Spacer()
                                Text("\(album.photoCount)")
                                    .font(.caption2)
                                    .foregroundColor(.secondary)
                            }
                            .padding(.horizontal, 8)
                            .padding(.vertical, 4)
                            .background(
                                isAlbumSelected
                                    ? Color.accentColor.opacity(0.18)
                                    : (isAlbumTargeted ? Color.accentColor.opacity(0.10) : Color.clear)
                            )
                            .overlay(
                                RoundedRectangle(cornerRadius: 6)
                                    .strokeBorder(isAlbumTargeted ? Color.accentColor : Color.clear, lineWidth: 1.5)
                            )
                            .cornerRadius(6)
                        }
                        .buttonStyle(.plain)
                        .dropDestination(for: String.self) { items, _ in
                            let paths = items.compactMap { PhotoDragPayload.decode($0) }.flatMap { $0 }
                            guard !paths.isEmpty else { return false }
                            viewModel.addPhotosToAlbum(albumId: album.id, filePaths: paths)
                            return true
                        } isTargeted: { targeted in
                            dropTargetedAlbumId = targeted ? album.id : (dropTargetedAlbumId == album.id ? nil : dropTargetedAlbumId)
                        }
                        .contextMenu {
                            Button("Edit Title & Description...") {
                                viewModel.presentEditAlbumSheet(album)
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
                            Divider()
                            Button("Delete Album", role: .destructive) {
                                viewModel.deleteAlbum(id: album.id)
                            }
                        }
                    }
                }
            }
        }
    }

    @ViewBuilder
    private var nestedSmartAlbumsSection: some View {
        VStack(alignment: .leading, spacing: 4) {
            HStack(spacing: 6) {
                Button(action: {
                    withAnimation(.easeInOut(duration: 0.15)) {
                        isSmartAlbumsExpanded.toggle()
                    }
                }) {
                    HStack(spacing: 4) {
                        Image(systemName: isSmartAlbumsExpanded ? "chevron.down" : "chevron.right")
                            .font(.system(size: 8, weight: .bold))
                            .foregroundColor(.secondary)
                            .frame(width: 9)
                        Text("SMART ALBUMS (\(viewModel.smartAlbums.count))")
                            .font(.caption2)
                            .fontWeight(.bold)
                            .foregroundColor(.secondary)
                    }
                }
                .buttonStyle(.plain)

                Spacer()

                Button(action: {
                    viewModel.presentNewSmartAlbumSheet()
                }) {
                    Image(systemName: "plus.circle.fill")
                        .font(.caption)
                        .foregroundColor(.accentColor)
                }
                .buttonStyle(.plain)
                .help("Create New Smart Album")
            }
            .padding(.horizontal, 8)

            if isSmartAlbumsExpanded {
                if viewModel.smartAlbums.isEmpty {
                    Button(action: {
                        viewModel.presentNewSmartAlbumSheet()
                    }) {
                        HStack(spacing: 6) {
                            Image(systemName: "gearshape.2")
                            Text("New Smart Album...")
                        }
                        .font(.caption)
                        .foregroundColor(.secondary)
                        .padding(.horizontal, 8)
                        .padding(.vertical, 3)
                    }
                    .buttonStyle(.plain)
                } else {
                    ForEach(viewModel.smartAlbums, id: \.id) { smartAlbum in
                        let isSmartSelected = viewModel.activeSmartAlbumId == smartAlbum.id
                        Button(action: {
                            viewModel.openSmartAlbum(smartAlbum.id)
                        }) {
                            HStack(spacing: 7) {
                                Image(systemName: "gearshape.2.fill")
                                    .foregroundColor(isSmartSelected ? .accentColor : .secondary)
                                    .font(.caption)
                                Text(smartAlbum.name)
                                    .font(.subheadline)
                                    .fontWeight(isSmartSelected ? .semibold : .regular)
                                    .lineLimit(1)
                                    .truncationMode(.tail)
                                Spacer()
                                Text("\(smartAlbum.matchCount)")
                                    .font(.caption2)
                                    .foregroundColor(.secondary)
                            }
                            .padding(.horizontal, 8)
                            .padding(.vertical, 4)
                            .background(isSmartSelected ? Color.accentColor.opacity(0.18) : Color.clear)
                            .cornerRadius(6)
                        }
                        .buttonStyle(.plain)
                        .contextMenu {
                            Button("Edit Rules...") {
                                viewModel.presentEditSmartAlbumSheet(smartAlbum)
                            }
                            Button("Duplicate Smart Album") {
                                if let copy = viewModel.duplicateSmartAlbum(smartAlbum) {
                                    viewModel.openSmartAlbum(copy.id)
                                }
                            }
                            Divider()
                            Button("Delete Smart Album", role: .destructive) {
                                viewModel.deleteSmartAlbum(id: smartAlbum.id)
                            }
                        }
                    }
                }
            }
        }
    }

    @ViewBuilder
    private var nestedCamerasSection: some View {
        let cameraState = AppViewModel.visibleSidebarCameras(
            from: viewModel.cameraCounts,
            activeFilter: viewModel.cameraFilter,
            showAll: showAllCameras,
            limit: 5
        )
        if cameraState.totalCount > 0 {
            VStack(alignment: .leading, spacing: 4) {
                HStack(spacing: 6) {
                    Button(action: {
                        withAnimation(.easeInOut(duration: 0.15)) {
                            isCamerasExpanded.toggle()
                        }
                    }) {
                        HStack(spacing: 4) {
                            Image(systemName: isCamerasExpanded ? "chevron.down" : "chevron.right")
                                .font(.system(size: 8, weight: .bold))
                                .foregroundColor(.secondary)
                                .frame(width: 9)
                            Text("CAMERAS (\(cameraState.totalCount))")
                                .font(.caption2)
                                .fontWeight(.bold)
                                .foregroundColor(.secondary)
                        }
                    }
                    .buttonStyle(.plain)

                    if viewModel.isScanning {
                        Text("Updating…")
                            .font(.caption2)
                            .foregroundColor(.secondary)
                    }

                    Spacer()
                    if viewModel.cameraFilter != nil {
                        Button("Clear") {
                            viewModel.cameraFilter = nil
                        }
                        .font(.caption2)
                        .foregroundColor(.accentColor)
                        .buttonStyle(.plain)
                    }
                }
                .padding(.horizontal, 8)

                if isCamerasExpanded {
                    ForEach(cameraState.displayed, id: \.cameraName) { entry in
                        let isCameraSelected = viewModel.cameraFilter == entry.cameraName
                        Button(action: {
                            viewModel.cameraFilter = isCameraSelected ? nil : entry.cameraName
                        }) {
                            HStack(spacing: 7) {
                                Image(systemName: "camera.fill")
                                    .foregroundColor(isCameraSelected ? .accentColor : .secondary)
                                    .font(.caption)
                                Text(entry.cameraName)
                                    .font(.subheadline)
                                    .fontWeight(isCameraSelected ? .semibold : .regular)
                                    .lineLimit(1)
                                    .truncationMode(.tail)
                                Spacer()
                                Text("\(entry.count)")
                                    .font(.caption2)
                                    .foregroundColor(.secondary)
                            }
                            .padding(.horizontal, 8)
                            .padding(.vertical, 4)
                            .background(isCameraSelected ? Color.accentColor.opacity(0.18) : Color.clear)
                            .cornerRadius(6)
                        }
                        .buttonStyle(.plain)
                    }

                    if cameraState.hasOverflow {
                        Button(action: {
                            showAllCameras.toggle()
                        }) {
                            Text(showAllCameras ? "Show fewer" : "Show all \(cameraState.totalCount) cameras…")
                                .font(.caption2)
                                .foregroundColor(.secondary)
                                .padding(.horizontal, 8)
                                .padding(.vertical, 2)
                        }
                        .buttonStyle(.plain)
                    }
                } else if let active = viewModel.cameraFilter {
                    let activeCount = viewModel.cameraCounts.first(where: { $0.cameraName == active })?.count ?? 0
                    Button(action: {
                        viewModel.cameraFilter = nil
                    }) {
                        HStack(spacing: 6) {
                            Image(systemName: "camera.fill")
                                .foregroundColor(.accentColor)
                                .font(.caption2)
                            Text(active)
                                .font(.caption)
                                .fontWeight(.semibold)
                                .lineLimit(1)
                            Spacer()
                            Text("\(activeCount)")
                                .font(.caption2)
                                .foregroundColor(.secondary)
                            Image(systemName: "xmark.circle.fill")
                                .font(.caption2)
                                .foregroundColor(.secondary)
                        }
                        .padding(.horizontal, 8)
                        .padding(.vertical, 4)
                        .background(Color.accentColor.opacity(0.16))
                        .cornerRadius(6)
                    }
                    .buttonStyle(.plain)
                }
            }
        }
    }

    @ViewBuilder
    private var nestedFiltersSection: some View {
        VStack(alignment: .leading, spacing: 4) {
            HStack(spacing: 6) {
                Button(action: {
                    withAnimation(.easeInOut(duration: 0.15)) {
                        isFiltersExpanded.toggle()
                    }
                }) {
                    HStack(spacing: 4) {
                        Image(systemName: isFiltersExpanded ? "chevron.down" : "chevron.right")
                            .font(.system(size: 8, weight: .bold))
                            .foregroundColor(.secondary)
                            .frame(width: 9)
                        Text("FILTERS")
                            .font(.caption2)
                            .fontWeight(.bold)
                            .foregroundColor(.secondary)
                    }
                }
                .buttonStyle(.plain)

                Spacer()

                if viewModel.ratingFilter != nil || viewModel.statusFilter != nil {
                    Button("Clear") {
                        viewModel.ratingFilter = nil
                        viewModel.statusFilter = nil
                    }
                    .font(.caption2)
                    .foregroundColor(.accentColor)
                    .buttonStyle(.plain)
                }
            }
            .padding(.horizontal, 8)

            if isFiltersExpanded {
                // 1..5 Star Ratings
                ForEach(1...5, id: \.self) { star in
                    Button(action: {
                        viewModel.ratingFilter = (viewModel.ratingFilter == star) ? nil : star
                    }) {
                        HStack {
                            HStack(spacing: 2) {
                                ForEach(1...star, id: \.self) { _ in
                                    Image(systemName: "star.fill")
                                        .font(.caption2)
                                        .foregroundColor(.yellow)
                                }
                            }
                            Spacer()
                            let count = viewModel.photos.filter { $0.rating == Int32(star) }.count
                            Text("\(count)")
                                .font(.caption2)
                                .foregroundColor(.secondary)
                        }
                        .padding(.horizontal, 8)
                        .padding(.vertical, 4)
                        .background(viewModel.ratingFilter == star ? Color.yellow.opacity(0.15) : Color.clear)
                        .cornerRadius(6)
                    }
                    .buttonStyle(.plain)
                }

                // Pick / Reject Flags
                Button(action: {
                    viewModel.statusFilter = (viewModel.statusFilter == "pick") ? nil : "pick"
                }) {
                    HStack {
                        Image(systemName: "flag.fill")
                            .foregroundColor(.green)
                            .font(.caption)
                        Text("Picks")
                            .font(.subheadline)
                        Spacer()
                        let count = viewModel.photos.filter { $0.status == "pick" }.count
                        Text("\(count)")
                            .font(.caption2)
                            .foregroundColor(.secondary)
                    }
                    .padding(.horizontal, 8)
                    .padding(.vertical, 4)
                    .background(viewModel.statusFilter == "pick" ? Color.green.opacity(0.15) : Color.clear)
                    .cornerRadius(6)
                }
                .buttonStyle(.plain)

                Button(action: {
                    viewModel.statusFilter = (viewModel.statusFilter == "reject") ? nil : "reject"
                }) {
                    HStack {
                        Image(systemName: "xmark.circle.fill")
                            .foregroundColor(.red)
                            .font(.caption)
                        Text("Rejects")
                            .font(.subheadline)
                        Spacer()
                        let count = viewModel.photos.filter { $0.status == "reject" }.count
                        Text("\(count)")
                            .font(.caption2)
                            .foregroundColor(.secondary)
                    }
                    .padding(.horizontal, 8)
                    .padding(.vertical, 4)
                    .background(viewModel.statusFilter == "reject" ? Color.red.opacity(0.15) : Color.clear)
                    .cornerRadius(6)
                }
                .buttonStyle(.plain)
            }
        }
    }
}

@MainActor
private struct SessionItemRowView: View {
    @Environment(AppViewModel.self) private var viewModel
    let folderPath: String
    @Binding var hoveredFolderPath: String?
    
    private var isAvailable: Bool {
        FileManager.default.fileExists(atPath: folderPath)
    }
    
    private var isActiveScope: Bool {
        viewModel.currentScope == .session(folderPath: folderPath)
    }

    private var isRootSelected: Bool {
        isActiveScope
            && viewModel.activeAlbumId == nil
            && viewModel.activeSmartAlbumId == nil
            && viewModel.ratingFilter == nil
            && viewModel.statusFilter == nil
            && viewModel.cameraFilter == nil
    }
    
    private var isExt: Bool {
        folderPath.hasPrefix("/Volumes/") && !folderPath.hasPrefix("/Volumes/Macintosh HD")
    }
    
    private var folderName: String {
        URL(fileURLWithPath: folderPath).lastPathComponent
    }
    
    var body: some View {
        HStack(spacing: 6) {
            Image(systemName: isActiveScope ? "chevron.down" : "chevron.right")
                .font(.system(size: 9, weight: .bold))
                .foregroundColor(.secondary)
                .frame(width: 10)

            if !isAvailable {
                Image(systemName: "externaldrive.badge.xmark")
                    .foregroundColor(.orange)
                    .font(.caption)
            } else {
                Image(systemName: isExt ? "externaldrive.fill" : "folder.fill")
                    .foregroundColor(isActiveScope ? .accentColor : .secondary)
                    .font(.caption)
            }
            
            VStack(alignment: .leading, spacing: 1) {
                Text(folderName)
                    .font(.subheadline)
                    .fontWeight(isActiveScope ? .semibold : .regular)
                    .lineLimit(1)
                
                if !isAvailable {
                    Text("Drive Disconnected")
                        .font(.caption2)
                        .foregroundColor(.orange)
                }
            }
            
            Spacer()

            if isActiveScope && hoveredFolderPath != folderPath {
                Text("\(viewModel.photos.count)")
                    .font(.caption2)
                    .foregroundColor(.secondary)
            }
            
            if hoveredFolderPath == folderPath {
                Button(action: {
                    viewModel.removeFolder(at: folderPath)
                }) {
                    Image(systemName: "xmark.circle")
                        .font(.caption2)
                        .foregroundColor(.secondary)
                }
                .buttonStyle(.plain)
                .help("Remove Session from Sidebar")
            }
        }
        .padding(.horizontal, 8)
        .padding(.vertical, 6)
        .background(
            isActiveScope
                ? (isRootSelected ? Color.accentColor.opacity(0.18) : Color.secondary.opacity(0.10))
                : (hoveredFolderPath == folderPath ? Color.secondary.opacity(0.08) : Color.clear)
        )
        .cornerRadius(6)
        .contentShape(Rectangle())
        .onTapGesture {
            if isAvailable {
                viewModel.clearAllFilters()
                viewModel.selectScope(.session(folderPath: folderPath))
            }
        }
        .onHover { isHovered in
            hoveredFolderPath = isHovered ? folderPath : nil
        }
        .contextMenu {
            Button("Cull Duplicates...") {
                viewModel.promptCullDuplicates(for: folderPath)
            }
            Divider()
            Button("Import into Main Library...") {
                viewModel.promptImport(from: folderPath)
            }
            Divider()
            Button("Reveal in Finder") {
                NSWorkspace.shared.selectFile(nil, inFileViewerRootedAtPath: folderPath)
            }
            Divider()
            Button("Close Session") {
                viewModel.removeFolder(at: folderPath)
            }
        }
    }
}

