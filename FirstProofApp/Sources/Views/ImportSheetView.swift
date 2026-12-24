import SwiftUI
import AppKit
import FirstProofBridge

@MainActor
public struct ImportSheetView: View {
    @Environment(AppViewModel.self) private var viewModel
    @Environment(\.dismiss) private var dismiss
    
    @State private var subfolderName: String = ""
    @State private var moveFiles: Bool = false
    @AppStorage("defaultConsolidateSidecars") private var consolidateSidecars: Bool = true
    @State private var deduplicateRawOverJpeg: Bool = true
    @AppStorage("defaultSkipDuplicates") private var skipDuplicates: Bool = true
    @AppStorage("defaultConvertToDng") private var convertToDng: Bool = false
    @State private var deleteFromCard: Bool = false
    @State private var consolidateSession: Bool = false
    
    @State private var isImporting: Bool = false
    @State private var report: ImportReportRecord? = nil
    @State private var duplicateTrashResult: TrashBatchResult? = nil
    @State private var folderOutcome: ConsolidationFolderOutcome? = nil
    @State private var errorMessage: String? = nil
    
    public init() {}
    
    private var sourcePath: String {
        viewModel.importWorkflow.sourcePath ?? viewModel.currentFolderPath ?? ""
    }
    
    private var sourceName: String {
        URL(fileURLWithPath: sourcePath).lastPathComponent
    }
    
    private var isSourceCard: Bool {
        MediaDetectionService.isCameraCardPath(sourcePath)
    }

    private var isSourceInsideMainLibrary: Bool {
        guard !sourcePath.isEmpty else { return false }
        let canonSource = URL(fileURLWithPath: sourcePath).standardizedFileURL.resolvingSymlinksInPath().path
        let canonDest = URL(fileURLWithPath: viewModel.mainLibraryPath).standardizedFileURL.resolvingSymlinksInPath().path
        let destPrefix = canonDest.hasSuffix("/") ? canonDest : canonDest + "/"
        let sourcePrefix = canonSource.hasSuffix("/") ? canonSource : canonSource + "/"
        return canonSource == canonDest || canonSource.hasPrefix(destPrefix) || canonDest.hasPrefix(sourcePrefix)
    }
    
    private var isCurrentFolderActive: Bool {
        viewModel.importWorkflow.sourcePath == nil || viewModel.importWorkflow.sourcePath == viewModel.currentFolderPath
    }
    
    private var targetCount: Int {
        if !viewModel.importWorkflow.selectedPaths.isEmpty {
            return viewModel.importWorkflow.selectedPaths.count
        }
        if isCurrentFolderActive {
            return deduplicateRawOverJpeg ? viewModel.filteredPhotos.count : viewModel.photos.count
        }
        return 0
    }
    
    public var body: some View {
        VStack(spacing: 20) {
            // Header
            HStack(spacing: 12) {
                Image(systemName: isSourceCard ? "externaldrive.fill.badge.plus" : "square.and.arrow.down.fill")
                    .foregroundColor(.accentColor)
                    .font(.system(size: 28))
                
                VStack(alignment: .leading, spacing: 2) {
                    Text("Import into Main Library")
                        .font(.headline)
                    Text("Transfer negatives from \"\(sourceName)\" into your primary library with deterministic deduplication and sidecar consolidation.")
                        .font(.caption)
                        .foregroundColor(.secondary)
                }
                
                Spacer()
                
                if !isImporting && report == nil {
                    Button("Cancel") {
                        dismiss()
                    }
                    .keyboardShortcut(.cancelAction)
                }
            }
            
            Divider()
            
            if let report = report {
                ImportReportSummaryView(
                    report: report,
                    sourceName: sourceName,
                    isSourceCard: isSourceCard,
                    deletedFromCard: deleteFromCard,
                    wasConsolidated: !isSourceCard && consolidateSession,
                    duplicateTrashResult: duplicateTrashResult,
                    folderOutcome: folderOutcome,
                    onDismiss: { dismiss() }
                )
            } else if isImporting {
                importingProgressView
            } else {
                configurationForm
            }
        }
        .padding(24)
        .frame(width: 560)
        .onAppear {
            self.deduplicateRawOverJpeg = viewModel.importWorkflow.originalsOnly
            if subfolderName.isEmpty {
                let formatter = DateFormatter()
                formatter.dateFormat = "yyyy-MM-dd"
                let dateStr = formatter.string(from: Date())
                if !sourceName.isEmpty && sourceName != "DCIM" && !sourceName.hasPrefix("Volumes") {
                    subfolderName = "\(dateStr) - \(sourceName)"
                } else {
                    subfolderName = dateStr
                }
            }
        }
        .onDisappear {
            viewModel.importWorkflow.selectedPaths = []
        }
    }
    
    // MARK: - Configuration Form
    private var configurationForm: some View {
        VStack(alignment: .leading, spacing: 16) {
            // Destination
            VStack(alignment: .leading, spacing: 6) {
                Text("DESTINATION")
                    .font(.caption2)
                    .fontWeight(.bold)
                    .foregroundColor(.secondary)
                
                HStack {
                    Image(systemName: "folder.fill")
                        .foregroundColor(.accentColor)
                    Text(viewModel.mainLibraryPath)
                        .font(.system(.caption, design: .monospaced))
                        .lineLimit(1)
                        .truncationMode(.middle)
                    Spacer()
                }
                .padding(8)
                .background(Color.secondary.opacity(0.08))
                .cornerRadius(6)
                
                HStack {
                    Text("Subfolder:")
                        .font(.caption)
                        .foregroundColor(.secondary)
                    TextField("Optional subfolder (e.g. 2026-09-13)", text: $subfolderName)
                        .textFieldStyle(.roundedBorder)
                        .font(.caption)
                }
            }
            
            // Ingestion Options
            VStack(alignment: .leading, spacing: 8) {
                Text("DEDUPLICATION & PRECEDENCE")
                    .font(.caption2)
                    .fontWeight(.bold)
                    .foregroundColor(.secondary)
                
                Toggle(
                    deduplicateRawOverJpeg
                        ? "Originals Only: Import original RAW/negatives only (excludes export copies like _edited.jpg, -1.dng)"
                        : "All Copies: Import all files including export derivatives and duplicate versions",
                    isOn: $deduplicateRawOverJpeg
                )
                .font(.subheadline)
                
                Toggle("Consolidate Sidecars: Merge .xmp and Takeout .json into single First Proof XMP", isOn: $consolidateSidecars)
                    .font(.subheadline)
                
                Toggle("Skip duplicates already present in library", isOn: $skipDuplicates)
                    .font(.subheadline)
                    .disabled(!isSourceCard && consolidateSession)
                
                Toggle("Convert to Archival DNG on Ingest", isOn: $convertToDng)
                    .font(.subheadline)
                
                if convertToDng {
                    Text("Transcodes proprietary camera RAWs (.CR2, .NEF, .ARW) into open-standard Adobe DNG with independent cryptographic SHA-256 CFA read-back verification.")
                        .font(.caption2)
                        .foregroundColor(.secondary)
                        .padding(.leading, 20)
                }
            }
            
            // Transfer Method / Safety
            VStack(alignment: .leading, spacing: 8) {
                Text("TRANSFER METHOD")
                    .font(.caption2)
                    .fontWeight(.bold)
                    .foregroundColor(.secondary)
                
                if isSourceCard {
                    // Memory Card Safety Box
                    VStack(alignment: .leading, spacing: 6) {
                        HStack(spacing: 8) {
                            Image(systemName: "checkmark.shield.fill")
                                .foregroundColor(deleteFromCard ? .orange : .green)
                            Text("Safe Ingest (Camera Card)")
                                .font(.subheadline)
                                .fontWeight(.medium)
                        }
                        
                        Toggle("Delete negatives from card after import", isOn: $deleteFromCard)
                            .font(.subheadline)
                            .onChange(of: deleteFromCard) { _, newValue in
                                moveFiles = newValue
                            }
                        
                        if deleteFromCard {
                            Text("⚠️ Camera cards should normally be formatted in-camera. Source files will only be removed after cryptographic SHA-256 bit-level verification confirms exact copy.")
                                .font(.caption2)
                                .foregroundColor(.orange)
                        } else {
                            Text("Keeps original negatives on the memory card as your primary field backup.")
                                .font(.caption2)
                                .foregroundColor(.secondary)
                        }
                    }
                    .padding(10)
                    .background(Color.secondary.opacity(0.06))
                    .cornerRadius(6)
                } else {
                    VStack(alignment: .leading, spacing: 8) {
                        Toggle("Consolidate Session into Main Library", isOn: $consolidateSession)
                            .font(.subheadline)
                            .fontWeight(.medium)
                            .disabled(sourcePath.isEmpty || isSourceInsideMainLibrary)
                            .onChange(of: consolidateSession) { _, enabled in
                                if enabled {
                                    skipDuplicates = true
                                }
                            }

                        if consolidateSession {
                            HStack(alignment: .top, spacing: 8) {
                                Image(systemName: "arrow.triangle.merge")
                                    .foregroundColor(.orange)
                                    .font(.title3)
                                VStack(alignment: .leading, spacing: 2) {
                                    Text("Move Unique Originals & Trash Verified Duplicates")
                                        .font(.subheadline)
                                        .fontWeight(.medium)
                                    Text("Moves new originals into Main Library after SHA-256 verification, moves verified duplicates and companion sidecars to the macOS Trash, and trashes \"\(sourceName)\" once empty.")
                                        .font(.caption2)
                                        .foregroundColor(.orange)
                                }
                            }
                        } else if isSourceInsideMainLibrary {
                            HStack(spacing: 8) {
                                Image(systemName: "info.circle.fill")
                                    .foregroundColor(.secondary)
                                    .font(.title3)
                                Text("Consolidation is unavailable because this folder is already inside your Main Library.")
                                    .font(.caption2)
                                    .foregroundColor(.secondary)
                            }
                        } else {
                            HStack(spacing: 8) {
                                Image(systemName: "checkmark.shield.fill")
                                    .foregroundColor(.green)
                                    .font(.title3)
                                VStack(alignment: .leading, spacing: 2) {
                                    Text("Safe Non-Destructive Copy")
                                        .font(.subheadline)
                                        .fontWeight(.medium)
                                    Text("Source negatives in \"\(sourceName)\" remain completely untouched as an intact archive.")
                                        .font(.caption2)
                                        .foregroundColor(.secondary)
                                }
                            }
                        }
                    }
                    .padding(10)
                    .background(Color.secondary.opacity(0.06))
                    .cornerRadius(6)
                }
            }
            
            if let errorMessage = errorMessage {
                Text(errorMessage)
                    .font(.caption)
                    .foregroundColor(.red)
            }
            
            Divider()
            
            // Action Buttons
            HStack {
                Spacer()
                Button("Cancel") {
                    dismiss()
                }
                
                Button(action: startImport) {
                    Text(targetCount > 0
                        ? (deduplicateRawOverJpeg ? "Import \(targetCount) Originals" : "Import \(targetCount) Photos")
                        : "Import All Photos")
                }
                .buttonStyle(.borderedProminent)
            }
        }
    }
    
    // MARK: - Progress View
    private var importingProgressView: some View {
        VStack(spacing: 16) {
            if viewModel.importWorkflow.progressTotal > 0 {
                VStack(spacing: 12) {
                    ProgressView(
                        value: Double(viewModel.importWorkflow.progressCurrent),
                        total: Double(viewModel.importWorkflow.progressTotal)
                    )
                    .progressViewStyle(.linear)
                    .frame(maxWidth: 420)
                    
                    HStack {
                        if viewModel.importWorkflow.progressCurrent > 0 {
                            Text("\(viewModel.importWorkflow.progressCurrent) of \(viewModel.importWorkflow.progressTotal) imported")
                                .font(.system(.subheadline, design: .rounded))
                                .fontWeight(.medium)
                        } else {
                            Text("Preparing \(viewModel.importWorkflow.progressTotal) files...")
                                .font(.system(.subheadline, design: .rounded))
                                .fontWeight(.medium)
                        }
                        
                        Spacer()
                        
                        if viewModel.importWorkflow.progressTotal > 0 && viewModel.importWorkflow.progressCurrent > 0 {
                            let pct = Int((Double(viewModel.importWorkflow.progressCurrent) / Double(max(1, viewModel.importWorkflow.progressTotal))) * 100)
                            Text("\(pct)%")
                                .font(.system(.subheadline, design: .monospaced))
                                .foregroundColor(.secondary)
                        }
                    }
                    .frame(maxWidth: 420)
                    
                    if !viewModel.importWorkflow.currentFileName.isEmpty {
                        Text(viewModel.importWorkflow.currentFileName)
                            .font(.system(.caption2, design: .monospaced))
                            .foregroundColor(.secondary)
                            .lineLimit(1)
                            .truncationMode(.middle)
                            .frame(maxWidth: 420)
                    }
                }
                .padding(.top, 16)
            } else {
                ProgressView()
                    .scaleEffect(1.2)
                    .padding(.top, 12)
                
                Text("Analyzing Library & Resolving Captures...")
                    .font(.headline)
                
                Text("Scanning files, clustering normalized stems, and resolving original precedence...")
                    .font(.caption)
                    .foregroundColor(.secondary)
                    .multilineTextAlignment(.center)
                    .padding(.horizontal, 20)
            }
        }
        .frame(maxWidth: .infinity, minHeight: 180)
    }
    
    private func startImport() {
        self.isImporting = true
        self.viewModel.importWorkflow.isImporting = true
        self.errorMessage = nil
        self.duplicateTrashResult = nil
        self.folderOutcome = nil

        let wasWholeFolder = viewModel.importWorkflow.selectedPaths.isEmpty
        let effectiveConsolidate = !isSourceCard && consolidateSession && !isSourceInsideMainLibrary

        let sources: [String]
        if !wasWholeFolder {
            sources = viewModel.importWorkflow.selectedPaths
        } else if effectiveConsolidate && !sourcePath.isEmpty {
            // Consolidating a whole folder must evaluate every file on disk regardless of active view filters.
            sources = [sourcePath]
        } else if isCurrentFolderActive && !sourcePath.isEmpty {
            sources = deduplicateRawOverJpeg
                ? viewModel.filteredPhotos.map(\.filePath)
                : viewModel.photos.map(\.filePath)
        } else if !sourcePath.isEmpty {
            sources = [sourcePath]
        } else {
            self.errorMessage = "No source files or folder selected."
            self.isImporting = false
            self.viewModel.importWorkflow.isImporting = false
            return
        }

        let effectiveMove = isSourceCard ? (deleteFromCard && moveFiles) : effectiveConsolidate
        let options = ImportOptionsRecord(
            moveFiles: effectiveMove,
            consolidateSidecars: consolidateSidecars,
            deduplicateRawOverJpeg: deduplicateRawOverJpeg,
            skipDuplicates: effectiveConsolidate ? true : skipDuplicates,
            verifyChecksum: true,
            subfolderName: subfolderName.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty ? nil : subfolderName.trimmingCharacters(in: .whitespacesAndNewlines),
            convertToDng: convertToDng,
            consolidateDuplicates: effectiveConsolidate
        )

        let dest = viewModel.mainLibraryPath
        let capturedSourceFolder = sourcePath
        let snapshotCandidates: [String] = !wasWholeFolder
            ? sources
            : (isCurrentFolderActive ? viewModel.photos.map(\.filePath) : [])

        viewModel.importWorkflow.progressCurrent = 0
        viewModel.importWorkflow.progressTotal = 0
        viewModel.importWorkflow.currentFileName = ""

        let tracker = ImportProgressTracker { [weak viewModel] curr, tot, file in
            DispatchQueue.main.async {
                viewModel?.importWorkflow.progressCurrent = curr
                viewModel?.importWorkflow.progressTotal = tot
                viewModel?.importWorkflow.currentFileName = file
            }
        }

        DispatchQueue.global(qos: .userInitiated).async {
            do {
                let thumbSnapshots = ThumbnailCache.shared.snapshotRefinedThumbnails(for: snapshotCandidates)
                let rep = try importToLibrary(
                    sourcePathsOrFolders: sources,
                    destinationFolder: dest,
                    options: options,
                    progress: tracker
                )
                ThumbnailCache.shared.migrateRenderedThumbnails(
                    pairs: rep.transferredPhotos,
                    preCaptured: thumbSnapshots
                )
                let trashTargets = rep.verifiedDuplicateTargets.map {
                    TrashTargetInput(
                        masterPath: $0.masterPath,
                        extraSidecarPaths: $0.extraSidecarPaths
                    )
                }
                let trashRes: TrashBatchResult? = effectiveConsolidate
                    ? FileTrashService.trashMastersAndSidecars(targets: trashTargets)
                    : nil

                DispatchQueue.main.async {
                    Task { @MainActor in
                        if effectiveConsolidate, let trashRes, !capturedSourceFolder.isEmpty {
                            self.folderOutcome = await self.viewModel.finalizeConsolidatedSourceFolder(
                                sourceFolder: capturedSourceFolder,
                                wasWholeFolder: wasWholeFolder,
                                report: rep,
                                duplicateTrashResult: trashRes
                            )
                        }
                        self.duplicateTrashResult = trashRes
                        self.report = rep
                        self.isImporting = false
                        self.viewModel.importWorkflow.isImporting = false
                    }
                }
            } catch {
                DispatchQueue.main.async {
                    self.errorMessage = "Import failed: \(error.localizedDescription)"
                    self.isImporting = false
                    self.viewModel.importWorkflow.isImporting = false
                }
            }
        }
    }
}

final class ImportProgressTracker: ImportProgressCallback, @unchecked Sendable {
    let handler: (UInt32, UInt32, String) -> Void
    init(_ handler: @escaping (UInt32, UInt32, String) -> Void) {
        self.handler = handler
    }
    func onProgress(current: UInt32, total: UInt32, currentFile: String) {
        handler(current, total, currentFile)
    }
}
