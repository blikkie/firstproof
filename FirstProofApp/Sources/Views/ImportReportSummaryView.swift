import SwiftUI
import FirstProofBridge

@MainActor
struct ImportReportSummaryView: View {
    @Environment(AppViewModel.self) private var viewModel

    let report: ImportReportRecord
    let sourceName: String
    let isSourceCard: Bool
    let deletedFromCard: Bool
    let wasConsolidated: Bool
    let duplicateTrashResult: TrashBatchResult?
    let folderOutcome: ConsolidationFolderOutcome?
    let onDismiss: () -> Void

    private var combinedErrors: [String] {
        var list = report.errorMessages
        if let trashErrors = duplicateTrashResult?.errorMessages {
            list.append(contentsOf: trashErrors)
        }
        return list
    }

    private var wasSourceFolderTrashed: Bool {
        folderOutcome == .trashedFolder
    }

    private var trashedDuplicateCount: Int {
        duplicateTrashResult?.trashedMasterPaths.count ?? 0
    }

    private var formattedReclaimedSpace: String {
        let bytes = duplicateTrashResult?.reclaimedBytes ?? report.reclaimedDuplicateBytes
        return ByteCountFormatter.string(fromByteCount: Int64(bytes), countStyle: .file)
    }

    var body: some View {
        VStack(spacing: 16) {
            Image(systemName: combinedErrors.isEmpty ? "checkmark.circle.fill" : "exclamationmark.triangle.fill")
                .foregroundColor(combinedErrors.isEmpty ? .green : .orange)
                .font(.system(size: 44))

            Text(combinedErrors.isEmpty ? "Import Completed Successfully!" : "Import Finished with Warnings")
                .font(.headline)

            LazyVGrid(columns: [GridItem(.flexible()), GridItem(.flexible())], spacing: 12) {
                statTile(title: "Imported Originals", value: "\(report.importedCount)", icon: "photo.fill", color: .green)
                statTile(title: "Consolidated Sidecars", value: "\(report.consolidatedSidecars)", icon: "doc.text.fill", color: .blue)
                if report.duplicateClonesSuppressed > 0 {
                    statTile(title: "Duplicated Originals Skipped", value: "\(report.duplicateClonesSuppressed)", icon: "doc.on.doc.fill", color: .orange)
                }
                if report.rawOverJpegSuppressed > 0 {
                    statTile(title: "Suppressed JPEGs", value: "\(report.rawOverJpegSuppressed)", icon: "sparkles", color: .purple)
                }
                if report.dngConvertedCount > 0 {
                    statTile(title: "Converted to Archival DNG", value: "\(report.dngConvertedCount)", icon: "archivebox.fill", color: .indigo)
                }
                if wasConsolidated {
                    statTile(title: "Duplicates Moved to Trash", value: "\(trashedDuplicateCount)", icon: "trash.fill", color: .orange)
                    statTile(title: "Space Reclaimed", value: formattedReclaimedSpace, icon: "externaldrive.badge.minus", color: .teal)
                } else {
                    statTile(title: "Already in Library", value: "\(report.skippedDuplicates)", icon: "arrow.triangle.merge", color: .secondary)
                }
            }
            .padding(.horizontal, 12)

            if !combinedErrors.isEmpty {
                ScrollView {
                    VStack(alignment: .leading, spacing: 4) {
                        ForEach(combinedErrors, id: \.self) { msg in
                            Text("• \(msg)")
                                .font(.caption2)
                                .foregroundColor(.red)
                        }
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                }
                .frame(maxHeight: 70)
                .padding(6)
                .background(Color.red.opacity(0.08))
                .cornerRadius(6)
            }

            footerNotice

            Divider()

            HStack {
                Button(wasSourceFolderTrashed ? "Done" : "Stay in \"\(sourceName)\"") {
                    onDismiss()
                }

                Spacer()

                Button("Show in Main Library") {
                    let firstImportedName = viewModel.importWorkflow.selectedPaths.first.map {
                        URL(fileURLWithPath: $0).lastPathComponent
                    }
                    onDismiss()
                    viewModel.ratingFilter = nil
                    viewModel.statusFilter = nil
                    viewModel.enterGridMode()
                    if viewModel.currentScope == .mainLibrary {
                        viewModel.openDirectory(
                            at: viewModel.mainLibraryPath,
                            isMain: true,
                            preferredPhotoPath: firstImportedName
                        )
                    } else {
                        viewModel.selectScope(.mainLibrary, preferredPhotoPath: firstImportedName)
                    }
                }
                .buttonStyle(.borderedProminent)
                .keyboardShortcut(.defaultAction)
            }
        }
    }

    @ViewBuilder
    private var footerNotice: some View {
        if isSourceCard && deletedFromCard {
            Text("Import finished. Source card negatives removed after SHA-256 verification.")
                .font(.caption)
                .foregroundColor(.secondary)
        } else if wasConsolidated {
            switch folderOutcome {
            case .trashedFolder:
                Text("Source folder \"\(sourceName)\" was moved to the Trash after full consolidation.")
                    .font(.caption)
                    .foregroundColor(.secondary)
            case .keptWithRemainingFiles(let count, let sampleNames):
                let sampleSuffix = sampleNames.isEmpty ? "" : " (\(sampleNames.joined(separator: ", ")))"
                Text("Source folder kept intact because \(count) other file\(count == 1 ? "" : "s") remain\(sampleSuffix).")
                    .font(.caption)
                    .foregroundColor(.secondary)
            case .keptProtectedRoot(let reason):
                Text("Duplicates moved to Trash; source folder kept intact (\(reason)).")
                    .font(.caption)
                    .foregroundColor(.secondary)
            case .trashFailed(let message):
                Text("Duplicates moved to Trash, but moving folder failed: \(message)")
                    .font(.caption)
                    .foregroundColor(.orange)
            case .keptPartialOrErrors, .none:
                Text("Unique photos moved after SHA-256 verification; source folder kept intact.")
                    .font(.caption)
                    .foregroundColor(.secondary)
            }
        } else {
            Text("Source negatives in \"\(sourceName)\" remain intact in their original folder.")
                .font(.caption)
                .foregroundColor(.secondary)
        }
    }

    private func statTile(title: String, value: String, icon: String, color: Color) -> some View {
        HStack(spacing: 8) {
            Image(systemName: icon)
                .foregroundColor(color)
                .font(.title3)
            VStack(alignment: .leading, spacing: 1) {
                Text(value)
                    .font(.headline)
                Text(title)
                    .font(.caption2)
                    .foregroundColor(.secondary)
            }
            Spacer()
        }
        .padding(8)
        .background(Color.secondary.opacity(0.06))
        .cornerRadius(6)
    }
}
