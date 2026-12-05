import SwiftUI
import FirstProofBridge

public struct AlbumEditorSheetView: View {
    @Environment(AppViewModel.self) private var viewModel
    @Environment(\.dismiss) private var dismiss

    @State private var name: String = ""
    @State private var descriptionText: String = ""

    public init() {}

    private var isEditing: Bool {
        viewModel.editingAlbum != nil
    }

    private var trimmedName: String {
        name.trimmingCharacters(in: .whitespacesAndNewlines)
    }

    public var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            Text(isEditing ? "Edit Album" : "New Album")
                .font(.headline)

            VStack(alignment: .leading, spacing: 6) {
                Text("Title")
                    .font(.caption)
                    .foregroundColor(.secondary)
                TextField("e.g. Kyoto Print Run 2026", text: $name)
                    .textFieldStyle(.roundedBorder)
            }

            VStack(alignment: .leading, spacing: 6) {
                Text("Description (Optional)")
                    .font(.caption)
                    .foregroundColor(.secondary)
                TextEditor(text: $descriptionText)
                    .font(.body)
                    .frame(minHeight: 76, maxHeight: 110)
                    .padding(6)
                    .background(Color(NSColor.textBackgroundColor))
                    .cornerRadius(6)
                    .overlay(
                        RoundedRectangle(cornerRadius: 6)
                            .stroke(Color.secondary.opacity(0.25), lineWidth: 1)
                    )
            }

            if !isEditing && !viewModel.pendingNewAlbumPhotoPaths.isEmpty {
                let count = viewModel.pendingNewAlbumPhotoPaths.count
                Text("Includes \(count) selected \(count == 1 ? "photo" : "photos").")
                    .font(.caption)
                    .foregroundColor(.secondary)
            }

            HStack {
                Spacer()
                Button("Cancel") {
                    dismiss()
                }
                .keyboardShortcut(.cancelAction)

                Button(isEditing ? "Save" : "Create Album") {
                    save()
                }
                .keyboardShortcut(.defaultAction)
                .buttonStyle(.borderedProminent)
                .disabled(trimmedName.isEmpty)
            }
        }
        .padding(20)
        .frame(width: 380)
        .onAppear {
            if let existing = viewModel.editingAlbum {
                name = existing.name
                descriptionText = existing.description ?? ""
            } else {
                name = ""
                descriptionText = ""
            }
        }
    }

    private func save() {
        guard !trimmedName.isEmpty else { return }
        let desc = descriptionText.trimmingCharacters(in: .whitespacesAndNewlines)
        let optionalDesc: String? = desc.isEmpty ? nil : desc

        if let existing = viewModel.editingAlbum {
            viewModel.updateAlbum(id: existing.id, name: trimmedName, description: optionalDesc)
        } else {
            let initial = viewModel.pendingNewAlbumPhotoPaths
            if let created = viewModel.createAlbum(
                name: trimmedName,
                description: optionalDesc,
                initialPhotoPaths: initial
            ) {
                viewModel.openAlbum(created.id)
            }
        }
        dismiss()
    }
}
