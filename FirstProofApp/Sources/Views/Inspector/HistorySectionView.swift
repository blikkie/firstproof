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

    private var detailUndoLabels: [String] {
        _ = viewModel.darkroomHistoryRevision
        return viewModel.darkroomSession.undoLabels()
    }

    private var detailRedoLabels: [String] {
        _ = viewModel.darkroomHistoryRevision
        return viewModel.darkroomSession.redoLabels()
    }

    private var catalogUndoStack: [UndoEntry] {
        _ = viewModel.undoHistory.historyRevision
        return viewModel.undoHistory.catalogUndoStack
    }

    private var catalogRedoStack: [UndoEntry] {
        _ = viewModel.undoHistory.historyRevision
        return viewModel.undoHistory.catalogRedoStack
    }

    private var undoCount: Int {
        isDetailMode ? detailUndoLabels.count : catalogUndoStack.count
    }

    private var redoCount: Int {
        isDetailMode ? detailRedoLabels.count : catalogRedoStack.count
    }

    public var body: some View {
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

                    if undoCount > 0 || redoCount > 0 {
                        Text("\(undoCount) step\(undoCount == 1 ? "" : "s")")
                            .font(.system(size: 10, design: .monospaced))
                            .foregroundColor(.secondary)
                    }
                }
                .padding(.bottom, 4)

                VStack(spacing: 2) {
                    historyRow(
                        title: "Original (As-Shot)",
                        icon: "camera.aperture",
                        isActive: undoCount == 0,
                        isFuture: false,
                        action: {
                            if isDetailMode {
                                viewModel.jumpToHistoryIndex(0)
                            } else {
                                while viewModel.canUndo {
                                    viewModel.undo()
                                }
                            }
                        }
                    )

                    if isDetailMode {
                        let uLabels = detailUndoLabels
                        let rLabels = detailRedoLabels
                        ForEach(Array(uLabels.enumerated()), id: \.offset) { index, title in
                            historyRow(
                                title: title,
                                icon: iconForEditTitle(title),
                                isActive: index == uLabels.count - 1,
                                isFuture: false,
                                action: { viewModel.jumpToHistoryIndex(index + 1) }
                            )
                        }
                        ForEach(Array(rLabels.enumerated()), id: \.offset) { index, title in
                            historyRow(
                                title: title,
                                icon: iconForEditTitle(title),
                                isActive: false,
                                isFuture: true,
                                action: { viewModel.jumpToHistoryIndex(uLabels.count + index + 1) }
                            )
                        }
                    } else {
                        ForEach(Array(catalogUndoStack.enumerated()), id: \.element.id) { index, entry in
                            historyRow(
                                title: entry.title,
                                icon: iconForCatalogPayload(entry.payload),
                                isActive: index == catalogUndoStack.count - 1,
                                isFuture: false,
                                action: { viewModel.jumpToHistoryStep(entry) }
                            )
                        }
                        ForEach(catalogRedoStack.reversed(), id: \.id) { entry in
                            historyRow(
                                title: entry.title,
                                icon: iconForCatalogPayload(entry.payload),
                                isActive: false,
                                isFuture: true,
                                action: { viewModel.jumpToHistoryStep(entry) }
                            )
                        }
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
                if undoCount > 0 {
                    Text("\(undoCount)")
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

    private func iconForEditTitle(_ title: String) -> String {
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

    private func iconForCatalogPayload(_ payload: UndoActionPayload) -> String {
        switch payload {
        case .rating: return "star.fill"
        case .status: return "flag.fill"
        }
    }
}
