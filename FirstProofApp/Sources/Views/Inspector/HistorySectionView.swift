import SwiftUI
import FirstProofBridge

@MainActor
public struct HistorySectionView: View {
    @Environment(AppViewModel.self) private var viewModel
    @State private var isExpanded: Bool = true

    public init() {}

    private var isDetailMode: Bool {
        viewModel.canvasMode == .detail
    }

    private var undoLabels: [String] {
        if isDetailMode {
            _ = viewModel.darkroomHistoryRevision
            return viewModel.darkroomSession.undoLabels()
        }
        _ = viewModel.libraryHistoryRevision
        return viewModel.librarySession.catalogUndoLabels()
    }

    private var redoLabels: [String] {
        if isDetailMode {
            _ = viewModel.darkroomHistoryRevision
            return viewModel.darkroomSession.redoLabels()
        }
        _ = viewModel.libraryHistoryRevision
        return viewModel.librarySession.catalogRedoLabels()
    }

    public var body: some View {
        let uLabels = undoLabels
        let rLabels = redoLabels
        DisclosureGroup(isExpanded: $isExpanded) {
            VStack(alignment: .leading, spacing: 6) {
                HStack(spacing: 8) {
                    Button(action: { viewModel.undo() }) {
                        Label("Undo", systemImage: "arrow.uturn.backward")
                            .font(.caption2)
                    }
                    .buttonStyle(.bordered)
                    .controlSize(.mini)
                    .disabled(!viewModel.canUndo)
                    .help(viewModel.undoActionTitle + " (⌘Z)")

                    Button(action: { viewModel.redo() }) {
                        Label("Redo", systemImage: "arrow.uturn.forward")
                            .font(.caption2)
                    }
                    .buttonStyle(.bordered)
                    .controlSize(.mini)
                    .disabled(!viewModel.canRedo)
                    .help(viewModel.redoActionTitle + " (⇧⌘Z)")

                    Spacer()

                    if !uLabels.isEmpty || !rLabels.isEmpty {
                        Text("\(uLabels.count) step\(uLabels.count == 1 ? "" : "s")")
                            .font(.system(size: 10, design: .monospaced))
                            .foregroundColor(.secondary)
                    }
                }
                .padding(.bottom, 4)

                VStack(spacing: 2) {
                    historyRow(
                        title: isDetailMode ? "Original (As-Shot)" : "Session Start",
                        icon: isDetailMode ? "camera.aperture" : "photo.stack",
                        isActive: uLabels.isEmpty,
                        isFuture: false,
                        action: {
                            if isDetailMode {
                                viewModel.jumpToHistoryIndex(0)
                            } else {
                                viewModel.jumpToCatalogHistoryIndex(0)
                            }
                        }
                    )

                    ForEach(Array(uLabels.enumerated()), id: \.offset) { index, title in
                        historyRow(
                            title: title,
                            icon: iconForTitle(title),
                            isActive: index == uLabels.count - 1,
                            isFuture: false,
                            action: {
                                if isDetailMode {
                                    viewModel.jumpToHistoryIndex(index + 1)
                                } else {
                                    viewModel.jumpToCatalogHistoryIndex(index + 1)
                                }
                            }
                        )
                    }

                    ForEach(Array(rLabels.enumerated()), id: \.offset) { index, title in
                        historyRow(
                            title: title,
                            icon: iconForTitle(title),
                            isActive: false,
                            isFuture: true,
                            action: {
                                if isDetailMode {
                                    viewModel.jumpToHistoryIndex(uLabels.count + index + 1)
                                } else {
                                    viewModel.jumpToCatalogHistoryIndex(uLabels.count + index + 1)
                                }
                            }
                        )
                    }
                }
                .padding(4)
                .background(Color.secondary.opacity(0.06))
                .cornerRadius(6)
            }
            .padding(.top, 4)
        } label: {
            HStack {
                Text("HISTORY")
                    .font(.system(size: 10, weight: .bold))
                    .foregroundColor(.secondary)
                Spacer()
                if !uLabels.isEmpty {
                    Text("\(uLabels.count)")
                        .font(.system(size: 9, weight: .semibold))
                        .padding(.horizontal, 5)
                        .padding(.vertical, 1)
                        .background(Capsule().fill(Color.accentColor.opacity(0.2)))
                        .foregroundColor(.accentColor)
                }
            }
        }
    }

    @ViewBuilder
    private func historyRow(
        title: String,
        icon: String,
        isActive: Bool,
        isFuture: Bool,
        action: @escaping () -> Void
    ) -> some View {
        Button(action: action) {
            HStack(spacing: 6) {
                Image(systemName: isActive ? "checkmark.circle.fill" : icon)
                    .font(.system(size: 10))
                    .foregroundColor(isActive ? .accentColor : (isFuture ? .secondary.opacity(0.4) : .secondary))
                    .frame(width: 14)

                Text(title)
                    .font(.system(size: 11, weight: isActive ? .semibold : .regular))
                    .foregroundColor(isActive ? .primary : (isFuture ? .secondary.opacity(0.5) : .secondary))
                    .lineLimit(1)

                Spacer()
            }
            .padding(.horizontal, 6)
            .padding(.vertical, 4)
            .background(
                RoundedRectangle(cornerRadius: 4)
                    .fill(isActive ? Color.accentColor.opacity(0.12) : Color.clear)
            )
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .help(isFuture ? "Redo to this state" : (isActive ? "Current state" : "Restore to this state"))
    }

    private func iconForTitle(_ title: String) -> String {
        if !isDetailMode {
            if title.contains("Rating") { return "star.fill" }
            return "flag.fill"
        }
        if title.contains("Crop") || title.contains("Aspect Ratio") {
            return "crop"
        } else if title.contains("Straighten") {
            return "rotate.right"
        } else if title.contains("Rotate") || title.contains("Flip") {
            return "arrow.triangle.2.circlepath"
        } else if title.contains("Curve") {
            return "waveform.path.ecg"
        } else if title.contains("Profile") || title.contains("LUT") {
            return "camera.filters"
        } else if title.contains("Grain") {
            return "circle.dotted"
        } else if title.contains("White Balance") {
            return "eyedropper"
        } else if title.contains("Print Media") || title.contains("Paper Grade") || title.contains("Base Warmth") || title.contains("Process Depth") || title.contains("Enlarger Filter") {
            return "film"
        }
        return "slider.horizontal.3"
    }
}
