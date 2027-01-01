import SwiftUI
import AppKit
import FirstProofBridge

@MainActor
struct MainView: View {
    @Environment(AppViewModel.self) private var viewModel
    
    @State private var keyMonitor: Any? = nil
    
    var body: some View {
        @Bindable var viewModel = viewModel
        NavigationSplitView(columnVisibility: $viewModel.columnVisibility) {
            SidebarView()
                .navigationSplitViewColumnWidth(min: 200, ideal: 220, max: 280)
        } detail: {
            VStack(spacing: 0) {
                // Camera Card Detection Banner
                if viewModel.importWorkflow.isCameraCardBannerPresented, let card = viewModel.importWorkflow.detectedCameraCard {
                    HStack(spacing: 12) {
                        Image(systemName: "externaldrive.fill.badge.plus")
                            .foregroundColor(.accentColor)
                            .font(.title3)
                        
                        VStack(alignment: .leading, spacing: 2) {
                            Text("Camera Card Detected: \(card.name)")
                                .font(.subheadline)
                                .fontWeight(.semibold)
                            Text("Import original negatives into your Primary Library with sidecar consolidation and duplicate suppression.")
                                .font(.caption)
                                .foregroundColor(.secondary)
                        }
                        
                        Spacer()
                        
                        Button("Import Photos...") {
                            viewModel.importWorkflow.isCameraCardBannerPresented = false
                            viewModel.promptImport(from: card.path)
                        }
                        .buttonStyle(.borderedProminent)
                        .controlSize(.small)
                        
                        Button("Open as Session") {
                            viewModel.importWorkflow.isCameraCardBannerPresented = false
                            viewModel.addFolder(at: card.path)
                        }
                        .buttonStyle(.bordered)
                        .controlSize(.small)
                        
                        Button(action: {
                            viewModel.importWorkflow.isCameraCardBannerPresented = false
                        }) {
                            Image(systemName: "xmark")
                                .foregroundColor(.secondary)
                                .font(.caption)
                        }
                        .buttonStyle(.plain)
                        .padding(.leading, 4)
                    }
                    .padding(.horizontal, 16)
                    .padding(.vertical, 8)
                    .background(Color.accentColor.opacity(0.12))
                    .overlay(Divider(), alignment: .bottom)
                    .transition(.move(edge: .top).combined(with: .opacity))
                }
                
                CanvasView()
                    .frame(minWidth: 400, idealWidth: 600, maxWidth: .infinity)
                
                // MARK: - Bottom Filmstrip Carousel Pane (Only in Detail View)
                if viewModel.canvasMode == .detail {
                    FilmstripView()
                        .transition(.move(edge: .bottom).combined(with: .opacity))
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .inspector(isPresented: $viewModel.isInspectorPresented) {
                InspectorView()
                    .inspectorColumnWidth(min: 240, ideal: 270, max: 320)
            }
        }
        .frame(minWidth: 900, minHeight: 600)
        .toolbar {
            ToolbarItem(placement: .primaryAction) {
                Button(action: {
                    viewModel.promptImport()
                }) {
                    Label("Import", systemImage: "square.and.arrow.down")
                }
                .help("Import photos into Main Library (Cmd+Shift+I)")
            }
            
            ToolbarItem(placement: .primaryAction) {
                Menu {
                    Button(action: {
                        viewModel.exportWorkflow.isExportSheetPresented = true
                    }) {
                        Label("Export Rendered Photo...", systemImage: "photo")
                    }
                    .keyboardShortcut("e", modifiers: .command)
                    .disabled(viewModel.selectedPhoto == nil)
                    
                    Button(action: {
                        viewModel.exportWorkflow.isExportPackageSheetPresented = true
                    }) {
                        let count = viewModel.selectedPhotoPaths.count
                        Label(count > 1 ? "Export as Portable Package (\(count))..." : "Export as Portable Package...", systemImage: "shippingbox.fill")
                    }
                    .keyboardShortcut("e", modifiers: [.command, .shift])
                    .disabled(viewModel.selectedPhoto == nil && viewModel.selectedPhotoPaths.isEmpty)
                } label: {
                    Label("Export", systemImage: "square.and.arrow.up")
                }
                .disabled(viewModel.selectedPhoto == nil && viewModel.selectedPhotoPaths.isEmpty)
                .help("Export Rendered Photo (Cmd+E) or Portable Package (Cmd+Shift+E)")
            }
            
            ToolbarItem(placement: .primaryAction) {
                Button(action: {
                    viewModel.toggleInspector()
                }) {
                    Label("Toggle Inspector", systemImage: "sidebar.trailing")
                }
                .help("Toggle Inspector (Cmd+Option+I)")
            }
        }
        .sheet(isPresented: Binding(
            get: { viewModel.importWorkflow.isSheetPresented },
            set: { viewModel.importWorkflow.isSheetPresented = $0 }
        )) {
            ImportSheetView()
        }
        .sheet(isPresented: Binding(
            get: { viewModel.exportWorkflow.isExportSheetPresented },
            set: { viewModel.exportWorkflow.isExportSheetPresented = $0 }
        )) {
            ExportSheetView()
        }
        .sheet(isPresented: Binding(
            get: { viewModel.exportWorkflow.isExportPackageSheetPresented },
            set: { viewModel.exportWorkflow.isExportPackageSheetPresented = $0 }
        )) {
            ExportPackageSheetView()
        }
        .sheet(isPresented: Binding(
            get: { viewModel.cullWorkflow.isSheetPresented },
            set: { viewModel.cullWorkflow.isSheetPresented = $0 }
        )) {
            CullDuplicatesSheetView()
        }
        .sheet(isPresented: Binding(
            get: { viewModel.dngWorkflow.isSheetPresented },
            set: { viewModel.dngWorkflow.isSheetPresented = $0 }
        )) {
            DngConversionSheetView()
        }
        .onAppear {
            setupKeyboardMonitor()
        }
        .onDisappear {
            if let monitor = keyMonitor {
                NSEvent.removeMonitor(monitor)
                keyMonitor = nil
            }
        }
        .background(
            WindowAccessor { window in
                window.setFrameAutosaveName("FirstProofMainWindow")
            }
            .allowsHitTesting(false)
        )
    }
    
    private func setupKeyboardMonitor() {
        guard keyMonitor == nil else { return }
        keyMonitor = NSEvent.addLocalMonitorForEvents(matching: [.keyDown, .keyUp]) { event in
            // Skip hotkeys if user is editing in a text field, search box, or any text editor
            if KeyboardShielding.shouldShieldKeyboardEvent(responder: NSApp.keyWindow?.firstResponder) {
                return event
            }
            
            // If the Settings window is active, Escape dismisses it and canvas hotkeys are shielded
            if let keyWindow = NSApp.keyWindow, isSettingsWindow(keyWindow) {
                if event.keyCode == 53 && event.type == .keyDown {
                    if keyWindow.attachedSheet == nil {
                        keyWindow.close()
                        return nil
                    }
                }
                return event
            }
            
            // If an export sheet is presented, let Escape dismiss it and don't trigger canvas hotkeys
            if viewModel.exportWorkflow.isExportSheetPresented {
                if event.keyCode == 53 && event.type == .keyDown {
                    viewModel.exportWorkflow.isExportSheetPresented = false
                    return nil
                }
                return event
            }
            if viewModel.exportWorkflow.isExportPackageSheetPresented {
                if event.keyCode == 53 && event.type == .keyDown {
                    viewModel.exportWorkflow.isExportPackageSheetPresented = false
                    return nil
                }
                return event
            }
            if viewModel.cullWorkflow.isSheetPresented {
                if event.keyCode == 53 && event.type == .keyDown {
                    viewModel.cullWorkflow.isSheetPresented = false
                    return nil
                }
                return event
            }
            if viewModel.importWorkflow.isSheetPresented {
                if event.keyCode == 53 && event.type == .keyDown {
                    viewModel.importWorkflow.isSheetPresented = false
                    return nil
                }
                return event
            }
            if viewModel.dngWorkflow.isSheetPresented {
                if event.keyCode == 53 && event.type == .keyDown {
                    viewModel.dngWorkflow.isSheetPresented = false
                    return nil
                }
                return event
            }
            if NSApp.keyWindow?.sheetParent != nil || NSApp.keyWindow?.attachedSheet != nil {
                return event
            }
            
            // Allow system commands (Cmd+A, Cmd+E, Cmd+W, etc.) to pass through
            if event.modifierFlags.contains(.command) {
                return event
            }
            
            // Backslash (\): Hold for Original in Detail mode (keyUp release)
            if event.type == .keyUp {
                if (event.keyCode == 42 || event.characters == "\\") && viewModel.canvasMode == .detail {
                    viewModel.isShowingOriginal = false
                    return nil
                }
                return event
            }
            
            // Spacebar in Detail mode is silently consumed so AppKit does not beep
            if event.keyCode == 49 && viewModel.canvasMode == .detail {
                return nil
            }
            
            let keyName: String
            switch event.keyCode {
            case 36: keyName = "return"
            case 53: keyName = "escape"
            case 49: keyName = "space"
            case 42: keyName = "\\"
            case 123: keyName = "left"
            case 124: keyName = "right"
            case 125: keyName = "down"
            case 126: keyName = "up"
            default: keyName = event.charactersIgnoringModifiers ?? ""
            }
            guard !keyName.isEmpty else { return event }
            
            let mode: ShortcutAppMode = viewModel.canvasMode == .detail ? .detail : .grid
            let focus = ShortcutFocusContext(
                textInput: false,
                popoverOpen: false,
                interactiveControl: false,
                activeSliderScrub: viewModel.hasActiveSliderScrub,
                cropActive: viewModel.isCropToolActive,
                wbEyedropperActive: viewModel.isEyedropperActive,
                bulkSelectionActive: viewModel.isBulkSelectionMode,
                hasSelectedPhotos: !viewModel.selectedPhotoPaths.isEmpty
            )
            let input = ShortcutKeyInput(
                key: keyName,
                primaryMod: false,
                shift: event.modifierFlags.contains(.shift),
                alt: event.modifierFlags.contains(.option),
                superMod: event.modifierFlags.contains(.command)
            )
            guard let action = resolveShortcutAction(input: input, focus: focus, mode: mode) else {
                return event
            }
            
            switch action {
            case .toggleOriginal:
                if !event.isARepeat {
                    viewModel.isShowingOriginal = true
                }
                return nil
            case .commitCrop:
                viewModel.commitCrop()
                return nil
            case .cancelSliderScrub:
                viewModel.cancelSliderScrub()
                return nil
            case .cancelWbEyedropper:
                viewModel.isEyedropperActive = false
                return nil
            case .cancelCrop:
                viewModel.cancelCrop()
                return nil
            case .exitBulkSelection:
                viewModel.exitBulkSelectionMode()
                return nil
            case .clearSelection:
                viewModel.clearSelection()
                return nil
            case .toggleBulkSelect:
                viewModel.handleSpacebarInGrid()
                return nil
            case .prevPhoto:
                if viewModel.canvasMode == .detail {
                    viewModel.resetFilmstripFollow()
                    viewModel.selectPreviousPhoto()
                } else {
                    viewModel.moveGridSelection(deltaX: -1, deltaY: 0)
                }
                return nil
            case .nextPhoto:
                if viewModel.canvasMode == .detail {
                    viewModel.resetFilmstripFollow()
                    viewModel.selectNextPhoto()
                } else {
                    viewModel.moveGridSelection(deltaX: 1, deltaY: 0)
                }
                return nil
            case .moveDown:
                if viewModel.canvasMode == .grid {
                    viewModel.moveGridSelection(deltaX: 0, deltaY: 1)
                } else {
                    viewModel.resetFilmstripFollow()
                }
                return nil
            case .moveUp:
                if viewModel.canvasMode == .grid {
                    viewModel.moveGridSelection(deltaX: 0, deltaY: -1)
                } else {
                    viewModel.resetFilmstripFollow()
                }
                return nil
            case .viewGrid:
                viewModel.enterGridMode()
                return nil
            case .viewDetail:
                viewModel.enterDetailMode()
                return nil
            case .toggleZoom100:
                viewModel.toggleZoom()
                return nil
            case .toggleCrop:
                viewModel.toggleCropTool()
                return nil
            case .toggleHistogram:
                viewModel.toggleHistogram()
                return nil
            case .toggleClippingOverlay:
                viewModel.toggleClippingOverlay()
                return nil
            case .setRating(let rating):
                viewModel.setRating(rating == 0 ? nil : Int(rating))
                return nil
            case .flipCropOrientation:
                viewModel.flipCropOrientation()
                return nil
            case .setStatus(let status):
                switch status {
                case .pick: viewModel.setStatus("pick")
                case .reject: viewModel.setStatus("reject")
                case .none: viewModel.setStatus("none")
                }
                return nil
            case .rotateCcw:
                viewModel.rotateCounterClockwise()
                return nil
            case .rotateCw:
                viewModel.rotateClockwise()
                return nil
            default:
                return event
            }
        }
    }
    
    private func isSettingsWindow(_ window: NSWindow) -> Bool {
        let title = window.title.lowercased()
        let identifier = window.identifier?.rawValue.lowercased() ?? ""
        return title.contains("settings") || title.contains("preferences") || identifier.contains("settings")
    }
}

struct WindowAccessor: NSViewRepresentable {
    let callback: (NSWindow) -> Void
    
    func makeNSView(context: Context) -> NSView {
        let view = NSView()
        DispatchQueue.main.async {
            if let window = view.window {
                callback(window)
            }
        }
        return view
    }
    
    func updateNSView(_ nsView: NSView, context: Context) {}
}
