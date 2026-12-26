import SwiftUI
import AppKit
import FirstProofBridge

struct CanvasView: View {
    @Environment(AppViewModel.self) private var viewModel
    @State private var isDropTargeted: Bool = false

    private var gridScrollScopeKey: String {
        let root = viewModel.currentFolderPath ?? "library"
        if let albumId = viewModel.activeAlbumId {
            return "\(root)|album:\(albumId)"
        }
        if let smartAlbumId = viewModel.activeSmartAlbumId {
            return "\(root)|smart:\(smartAlbumId)"
        }
        return "\(root)|all"
    }

    var body: some View {
        @Bindable var cullWorkflow = viewModel.cullWorkflow
        VStack(spacing: 0) {
            CanvasToolbarView()

            // MARK: - Main Canvas Content
            if viewModel.photos.isEmpty {
                withExternalFileDrop(
                    VStack(spacing: 12) {
                        Image(systemName: "photo.on.rectangle.angled")
                            .font(.system(size: 48))
                            .foregroundColor(.secondary)
                        Text("No Photos in Library")
                            .font(.title2)
                            .fontWeight(.semibold)
                        Text("Drag and drop a folder or RAW files here, or open a session from the sidebar.")
                            .font(.subheadline)
                            .foregroundColor(.secondary)
                    }
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
                    .background(Color(NSColor.underPageBackgroundColor))
                )
            } else if viewModel.canvasMode == .grid && viewModel.filteredPhotos.isEmpty {
                withExternalFileDrop(
                    VStack(spacing: 12) {
                        Image(systemName: "line.3.horizontal.decrease.circle")
                            .font(.system(size: 44))
                            .foregroundColor(.secondary)
                        Text("No Matching Photos")
                            .font(.title2)
                            .fontWeight(.semibold)
                        Text("No photos in this scope match the active filters.")
                            .font(.subheadline)
                            .foregroundColor(.secondary)
                        Button("Clear Filters") {
                            viewModel.clearAllFilters()
                            viewModel.rawOnlyFilter = false
                        }
                        .buttonStyle(.bordered)
                    }
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
                    .background(Color(NSColor.underPageBackgroundColor))
                )
            } else {
                ZStack {
                    PhotoGridCollectionView(
                        photos: viewModel.filteredPhotos,
                        selectedPhoto: viewModel.selectedPhoto,
                        selectedPhotoPaths: viewModel.selectedPhotoPaths,
                        isBulkMode: viewModel.isBulkSelectionMode,
                        currentFolderPath: viewModel.currentFolderPath,
                        canvasMode: viewModel.canvasMode,
                        albums: viewModel.albums,
                        activeAlbum: viewModel.activeAlbum,
                        isReorderEnabled: viewModel.canReorderActiveAlbum,
                        isRejectsFilterActive: viewModel.isInRejectsFilter,
                        scrollScopeKey: gridScrollScopeKey,
                        savedScrollYProvider: { viewModel.savedGridScrollYByScope[$0] },
                        onSaveScrollY: { viewModel.savedGridScrollYByScope[$0] = $1 },
                        tileSize: CGFloat(viewModel.gridTileSize),
                        dragPathsProvider: { photo in
                            viewModel.targetPhotoPaths(for: photo)
                        },
                        onCellClick: { photo, flags in
                            handleCellClick(for: photo, modifierFlags: flags)
                        },
                        onToggleBulk: { photo in
                            viewModel.toggleBulkSelection(for: photo)
                        },
                        onDoubleClick: { photo in
                            viewModel.setActivePhoto(photo)
                            viewModel.enterDetailMode()
                        },
                        onExportPackage: { photo in
                            if !viewModel.selectedPhotoPaths.contains(photo.filePath) {
                                viewModel.selectPhoto(photo)
                            }
                            viewModel.exportWorkflow.isExportPackageSheetPresented = true
                        },
                        onExportRendered: { photo in
                            viewModel.selectPhoto(photo)
                            viewModel.exportWorkflow.isExportSheetPresented = true
                        },
                        onSetStatus: { photo, status in
                            if !viewModel.selectedPhotoPaths.contains(photo.filePath) && viewModel.selectedPhoto?.filePath != photo.filePath {
                                viewModel.selectPhoto(photo)
                            }
                            viewModel.setStatus(status)
                        },
                        onConvertToDng: { photo in
                            viewModel.startDngConversionFlow(targetPhoto: photo)
                        },
                        onAddToAlbum: { photo, albumId in
                            viewModel.addPhotosToAlbum(albumId: albumId, filePaths: viewModel.targetPhotoPaths(for: photo))
                        },
                        onNewAlbumFromSelection: { photo in
                            viewModel.presentNewAlbumSheet(initialPhotoPaths: viewModel.targetPhotoPaths(for: photo))
                        },
                        onRemoveFromActiveAlbum: { photo in
                            if let albumId = viewModel.activeAlbumId {
                                viewModel.removePhotosFromAlbum(albumId: albumId, filePaths: viewModel.targetPhotoPaths(for: photo))
                            }
                        },
                        onTrashSelectedRejects: {
                            viewModel.promptTrashSelectedRejects()
                        },
                        onReorderDropAtIndex: { movingPaths, insertionIndex in
                            viewModel.reorderActiveAlbum(movingPaths: movingPaths, toInsertionIndex: insertionIndex)
                        },
                        onColumnsChanged: { cols in
                            DispatchQueue.main.async {
                                if viewModel.gridColumnCount != cols {
                                    viewModel.gridColumnCount = cols
                                }
                            }
                        },
                        onExternalFileDropTargeted: { targeted in
                            withAnimation(.easeInOut(duration: 0.15)) {
                                isDropTargeted = targeted
                            }
                        },
                        onExternalFileDrop: { urls in
                            handleExternalFileDrop(urls)
                        }
                    )
                    .background(Color(NSColor.underPageBackgroundColor))
                    .opacity(viewModel.canvasMode == .grid ? 1 : 0)
                    .allowsHitTesting(viewModel.canvasMode == .grid)
                    
                    // 2. Detail View (Metal GPU Canvas & Docked Control Bar)
                    if viewModel.canvasMode == .detail {
                        withExternalFileDrop(
                            VStack(spacing: 0) {
                                ZStack {
                                    Color(NSColor.underPageBackgroundColor)
                                        .edgesIgnoringSafeArea(.all)
                                    
                                    if viewModel.previewImage != nil || viewModel.rawPreviewRecord != nil {
                                        DetailMetalCanvasContainer(isShowingOriginal: viewModel.isShowingOriginal)
                                            .padding(16)
                                            .shadow(color: .black.opacity(0.3), radius: 12, x: 0, y: 6)
                                            .overlay(
                                                viewModel.isShowingOriginal ?
                                                VStack {
                                                    Text("ORIGINAL RAW (AS SHOT)")
                                                        .font(.caption)
                                                        .fontWeight(.bold)
                                                        .padding(.horizontal, 12)
                                                        .padding(.vertical, 6)
                                                        .background(Color.black.opacity(0.8))
                                                        .foregroundColor(.white)
                                                        .cornerRadius(4)
                                                    Spacer()
                                                }
                                                .padding(.top, 24) : nil
                                            )
                                            .overlay(alignment: .bottom) {
                                                if viewModel.isDemosaicing && viewModel.rawPreviewRecord == nil {
                                                    HStack(spacing: 8) {
                                                        ProgressView()
                                                            .controlSize(.small)
                                                        Text(viewModel.selectedPhotoIsRaw ? "Developing 14-bit RAW..." : "Loading...")
                                                            .font(.system(size: 11, weight: .semibold))
                                                            .foregroundColor(.white)
                                                    }
                                                    .padding(.horizontal, 14)
                                                    .padding(.vertical, 8)
                                                    .background(Color(red: 0.11, green: 0.11, blue: 0.12).opacity(0.92))
                                                    .cornerRadius(20)
                                                    .overlay(
                                                        RoundedRectangle(cornerRadius: 20)
                                                            .stroke(Color.white.opacity(0.2), lineWidth: 1)
                                                    )
                                                    .shadow(color: .black.opacity(0.35), radius: 8, x: 0, y: 2)
                                                    .padding(.bottom, 16)
                                                    .transition(.opacity.animation(.easeInOut(duration: 0.15)))
                                                }
                                            }
                                    } else {
                                        VStack(spacing: 12) {
                                            ProgressView()
                                                .controlSize(.regular)
                                            Text(viewModel.selectedPhotoIsRaw ? "Developing 14-bit RAW..." : "Loading...")
                                                .font(.caption)
                                                .foregroundColor(.secondary)
                                        }
                                    }
                                }
                                .frame(maxWidth: .infinity, maxHeight: .infinity)
                                
                                // Docked Control Bar (Never occludes the photo canvas)
                                DetailDockedControlBarView()
                            }
                            .frame(maxWidth: .infinity, maxHeight: .infinity)
                            .transition(.opacity)
                        )
                    }
                    
                    // 3. Floating Bulk Selection Status HUD
                    if viewModel.isBulkSelectionMode && viewModel.canvasMode == .grid {
                        VStack {
                            Spacer()
                            HStack(spacing: 10) {
                                Image(systemName: "checkmark.circle.fill")
                                    .symbolRenderingMode(.palette)
                                    .foregroundStyle(Color.black, Color.white)
                                    .font(.system(size: 14, weight: .semibold))
                                Text("\(viewModel.selectedPhotoPaths.count) Selected")
                                    .font(.system(size: 12, weight: .semibold))
                                    .foregroundColor(.white)
                                
                                Divider()
                                    .frame(height: 12)
                                
                                Text("Space: toggle • Return: detail • Esc: exit")
                                    .font(.system(size: 11))
                                    .foregroundColor(.white.opacity(0.7))
                                
                                Button("Done") {
                                    viewModel.exitBulkSelectionMode()
                                }
                                .buttonStyle(.borderedProminent)
                                .controlSize(.mini)
                            }
                            .padding(.horizontal, 14)
                            .padding(.vertical, 7)
                            .background(Color(red: 0.11, green: 0.11, blue: 0.12).opacity(0.92))
                            .cornerRadius(20)
                            .overlay(
                                RoundedRectangle(cornerRadius: 20)
                                    .stroke(Color.white.opacity(0.2), lineWidth: 1)
                            )
                            .shadow(color: .black.opacity(0.35), radius: 8, x: 0, y: 2)
                            .padding(.bottom, 20)
                            .transition(.opacity.animation(.easeInOut(duration: 0.15)))
                        }
                        .allowsHitTesting(true)
                    }
                    
                    // 4. Docked Background Batch Export Progress Indicator
                    if viewModel.exportWorkflow.isBatchExporting {
                        VStack {
                            Spacer()
                            HStack(spacing: 14) {
                                ProgressView(value: viewModel.exportWorkflow.progress)
                                    .progressViewStyle(.linear)
                                    .frame(width: 120)
                                
                                VStack(alignment: .leading, spacing: 1) {
                                    Text(viewModel.exportWorkflow.statusText)
                                        .font(.system(size: 11, weight: .semibold))
                                        .foregroundColor(.white)
                                    Text("\(viewModel.exportWorkflow.completedCount) of \(viewModel.exportWorkflow.totalCount) completed")
                                        .font(.system(size: 10))
                                        .foregroundColor(.white.opacity(0.7))
                                }
                                
                                Button {
                                    viewModel.cancelBatchExport()
                                } label: {
                                    Image(systemName: "xmark.circle.fill")
                                        .font(.system(size: 14))
                                        .foregroundColor(.white.opacity(0.7))
                                }
                                .buttonStyle(.plain)
                                .help("Cancel Batch Export")
                            }
                            .padding(.horizontal, 16)
                            .padding(.vertical, 10)
                            .background(Color(red: 0.11, green: 0.11, blue: 0.12).opacity(0.95))
                            .cornerRadius(16)
                            .overlay(
                                RoundedRectangle(cornerRadius: 16)
                                    .stroke(Color.white.opacity(0.2), lineWidth: 1)
                            )
                            .shadow(color: .black.opacity(0.4), radius: 10, x: 0, y: 4)
                            .padding(.bottom, viewModel.isBulkSelectionMode ? 64 : 20)
                            .transition(.move(edge: .bottom).combined(with: .opacity))
                        }
                        .allowsHitTesting(true)
                    }
                }
            }
        }
        .overlay {
            if isDropTargeted {
                ZStack {
                    Color.black.opacity(0.45)
                    RoundedRectangle(cornerRadius: 12)
                        .strokeBorder(Color.accentColor, style: StrokeStyle(lineWidth: 3, dash: [8]))
                        .padding(16)
                    
                    VStack(spacing: 12) {
                        Image(systemName: "arrow.down.doc.fill")
                            .font(.system(size: 44))
                            .foregroundColor(.accentColor)
                        Text("Drop to Open Session or Import")
                            .font(.headline)
                            .foregroundColor(.white)
                        Text("Drop folders to open as a session, or RAW files to import")
                            .font(.subheadline)
                            .foregroundColor(.white.opacity(0.8))
                    }
                    .padding(24)
                    .background(Color(red: 0.11, green: 0.11, blue: 0.12).opacity(0.95))
                    .cornerRadius(16)
                    .shadow(radius: 20)
                }
                .allowsHitTesting(false)
                .transition(.opacity.animation(.easeInOut(duration: 0.15)))
            }
        }
        .alert(
            rejectTrashAlertTitle,
            isPresented: $cullWorkflow.isRejectTrashConfirmationPresented
        ) {
            Button("Cancel", role: .cancel) {}
            Button("Move to Trash", role: .destructive) {
                Task {
                    await viewModel.trashSelectedRejects()
                }
            }
        } message: {
            Text(rejectTrashAlertMessage)
        }
    }

    private var rejectTrashAlertTitle: String {
        let count = viewModel.selectedRejectsForTrash.count
        return "Move \(count) Rejected \(count == 1 ? "Photo" : "Photos") to Trash?"
    }

    private var rejectTrashAlertMessage: String {
        let count = viewModel.selectedRejectsForTrash.count
        let sizeText = ByteCountFormatter.string(
            fromByteCount: Int64(viewModel.selectedRejectsTotalBytes),
            countStyle: .file
        )
        return "Moves \(count) \(count == 1 ? "file" : "files") (\(sizeText)) and any companion .xmp sidecars to the macOS Trash and removes them from the catalog."
    }

    private func withExternalFileDrop<Content: View>(_ content: Content) -> some View {
        content.dropDestination(for: URL.self) { urls, _ in
            handleExternalFileDrop(urls)
        } isTargeted: { targeted in
            withAnimation(.easeInOut(duration: 0.15)) {
                isDropTargeted = targeted
            }
        }
    }

    private func handleExternalFileDrop(_ urls: [URL]) -> Bool {
        NSApplication.shared.activate(ignoringOtherApps: true)
        return viewModel.handleDroppedURLs(urls)
    }
    
    private func handleCellClick(for photo: PhotoRecord, modifierFlags: NSEvent.ModifierFlags) {
        if modifierFlags.contains(.command) {
            viewModel.togglePhotoSelection(photo)
        } else if modifierFlags.contains(.shift) {
            viewModel.selectPhotoRange(to: photo)
        } else {
            if viewModel.isBulkSelectionMode {
                viewModel.setActivePhoto(photo)
            } else {
                viewModel.selectPhoto(photo)
            }
        }
    }
    
}
