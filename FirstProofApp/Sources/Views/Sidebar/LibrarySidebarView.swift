import SwiftUI
import AppKit
import FirstProofBridge

@MainActor
public struct LibrarySidebarView: View {
    @Environment(AppViewModel.self) private var viewModel
    @State private var hoveredFolderPath: String? = nil
    @State private var isDropTargeted: Bool = false

    public init() {}

    public var body: some View {
        @Bindable var bindableViewModel = viewModel
        VStack(alignment: .leading, spacing: 0) {
            HStack(spacing: 6) {
                Image(systemName: "magnifyingglass")
                    .font(.caption)
                    .foregroundColor(.secondary)
                TextField("Search photos...", text: $bindableViewModel.searchQuery)
                    .textFieldStyle(.plain)
                    .font(.subheadline)
                if !viewModel.searchQuery.isEmpty {
                    Button {
                        viewModel.searchQuery = ""
                    } label: {
                        Image(systemName: "xmark.circle.fill")
                            .font(.caption)
                            .foregroundColor(.secondary)
                    }
                    .buttonStyle(.plain)
                    .help("Clear search")
                }
            }
            .padding(.horizontal, 8)
            .padding(.vertical, 5)
            .background(RoundedRectangle(cornerRadius: 6).fill(Color.secondary.opacity(0.12)))
            .padding(.horizontal, 10)
            .padding(.top, 10)
            .padding(.bottom, 4)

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
                            SidebarScopeChildrenView()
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
                                            SidebarScopeChildrenView()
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
            if viewModel.importWorkflow.isImporting {
                VStack(alignment: .leading, spacing: 5) {
                    HStack(spacing: 6) {
                        Image(systemName: "square.and.arrow.down.fill")
                            .foregroundColor(.accentColor)
                            .font(.caption2)
                        Text(viewModel.importWorkflow.progressTotal > 0
                             ? "Importing (\(viewModel.importWorkflow.progressCurrent)/\(viewModel.importWorkflow.progressTotal))"
                             : "Analyzing Library...")
                            .font(.caption2)
                            .fontWeight(.medium)
                            .lineLimit(1)
                        Spacer()
                        if viewModel.importWorkflow.progressTotal > 0 && viewModel.importWorkflow.progressCurrent > 0 {
                            let pct = Int((Double(viewModel.importWorkflow.progressCurrent) / Double(max(1, viewModel.importWorkflow.progressTotal))) * 100)
                            Text("\(pct)%")
                                .font(.system(.caption2, design: .monospaced))
                                .foregroundColor(.secondary)
                        }
                    }
                    
                    if viewModel.importWorkflow.progressTotal > 0 {
                        ProgressView(
                            value: Double(viewModel.importWorkflow.progressCurrent),
                            total: Double(max(1, viewModel.importWorkflow.progressTotal))
                        )
                        .progressViewStyle(.linear)
                        .controlSize(.small)
                    } else {
                        ProgressView()
                            .progressViewStyle(.linear)
                            .controlSize(.small)
                    }
                    
                    if !viewModel.importWorkflow.currentFileName.isEmpty {
                        Text(viewModel.importWorkflow.currentFileName)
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

}
