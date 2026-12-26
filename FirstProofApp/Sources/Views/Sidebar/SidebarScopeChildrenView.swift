import SwiftUI
import AppKit
import FirstProofBridge

@MainActor
struct SidebarScopeChildrenView: View {
    @Environment(AppViewModel.self) private var viewModel
    @State private var dropTargetedAlbumId: Int64? = nil
    @AppStorage("sidebarAlbumsExpanded") private var isAlbumsExpanded: Bool = true
    @AppStorage("sidebarSmartAlbumsExpanded") private var isSmartAlbumsExpanded: Bool = true
    @AppStorage("sidebarCamerasExpanded") private var isCamerasExpanded: Bool = true
    @AppStorage("sidebarFiltersExpanded") private var isFiltersExpanded: Bool = true
    @State private var showAllCameras: Bool = false

    var body: some View {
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
                        Text("SMART ALBUMS (\(viewModel.allSmartAlbumsForDisplay.count))")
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
                let displayedSmartAlbums = viewModel.allSmartAlbumsForDisplay
                if displayedSmartAlbums.isEmpty {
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
                    ForEach(displayedSmartAlbums, id: \.id) { smartAlbum in
                        let isSmartSelected = viewModel.activeSmartAlbumId == smartAlbum.id
                        let isBuiltIn = smartAlbum.id < 0
                        Button(action: {
                            viewModel.openSmartAlbum(smartAlbum.id)
                        }) {
                            HStack(spacing: 7) {
                                Image(systemName: isBuiltIn ? "sparkles" : "gearshape.2.fill")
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
                            if !isBuiltIn {
                                Button("Edit Rules...") {
                                    viewModel.presentEditSmartAlbumSheet(smartAlbum)
                                }
                            }
                            Button("Duplicate Smart Album") {
                                if let copy = viewModel.duplicateSmartAlbum(smartAlbum) {
                                    viewModel.openSmartAlbum(copy.id)
                                }
                            }
                            if !isBuiltIn {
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
                            Text("\(viewModel.sidebarFilterCounts.ratingCount(star))")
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
                        Text("\(viewModel.sidebarFilterCounts.picks)")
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
                        Text("\(viewModel.sidebarFilterCounts.rejects)")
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
