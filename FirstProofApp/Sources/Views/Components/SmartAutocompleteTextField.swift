import SwiftUI
import AppKit

public struct SmartAutocompleteOption: Equatable, Hashable, Identifiable, Sendable {
    public let value: String
    public let detail: String?

    public var id: String { value }

    public init(value: String, detail: String? = nil) {
        self.value = value
        self.detail = detail
    }
}

public enum SmartAlbumAutocomplete {
    public static func filter(
        options: [SmartAutocompleteOption],
        query: String,
        limit: Int = 20
    ) -> [SmartAutocompleteOption] {
        guard limit > 0 else { return [] }
        let trimmed = query.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else {
            return Array(options.prefix(limit))
        }
        let lowered = trimmed.lowercased()
        var prefixMatches: [SmartAutocompleteOption] = []
        var substringMatches: [SmartAutocompleteOption] = []

        for option in options {
            let candidate = option.value.lowercased()
            if candidate.hasPrefix(lowered) {
                prefixMatches.append(option)
            } else if candidate.contains(lowered) {
                substringMatches.append(option)
            }
        }
        return Array((prefixMatches + substringMatches).prefix(limit))
    }
}

public struct SmartAutocompleteTextField: View {
    public let placeholder: String
    @Binding public var text: String
    public let options: [SmartAutocompleteOption]
    public let menuHelp: String

    @FocusState private var isFocused: Bool
    @State private var isShowingInlineList = false
    @State private var dismissedByEscape = false
    @State private var suppressNextTextOpen = false
    @State private var highlightedIndex = 0
    @State private var blurHideTask: Task<Void, Never>?

    public init(
        placeholder: String,
        text: Binding<String>,
        options: [SmartAutocompleteOption],
        menuHelp: String
    ) {
        self.placeholder = placeholder
        self._text = text
        self.options = options
        self.menuHelp = menuHelp
    }

    private var inlineMatches: [SmartAutocompleteOption] {
        SmartAlbumAutocomplete.filter(options: options, query: text, limit: 12)
    }

    private var menuOptions: [SmartAutocompleteOption] {
        let filtered = SmartAlbumAutocomplete.filter(options: options, query: text, limit: 50)
        return filtered.isEmpty ? Array(options.prefix(50)) : filtered
    }

    private var shouldShowInlineList: Bool {
        guard isShowingInlineList, !dismissedByEscape, !inlineMatches.isEmpty else {
            return false
        }
        let trimmed = text.trimmingCharacters(in: .whitespacesAndNewlines)
        if inlineMatches.count == 1,
           inlineMatches[0].value.caseInsensitiveCompare(trimmed) == .orderedSame {
            return false
        }
        return true
    }

    private var safeHighlightedIndex: Int {
        min(max(0, highlightedIndex), max(0, inlineMatches.count - 1))
    }

    public var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            HStack(spacing: 8) {
                TextField(placeholder, text: $text)
                    .textFieldStyle(.roundedBorder)
                    .focused($isFocused)
                    .onKeyPress(.downArrow) {
                        guard shouldShowInlineList else { return .ignored }
                        highlightedIndex = min(safeHighlightedIndex + 1, inlineMatches.count - 1)
                        return .handled
                    }
                    .onKeyPress(.upArrow) {
                        guard shouldShowInlineList else { return .ignored }
                        highlightedIndex = max(safeHighlightedIndex - 1, 0)
                        return .handled
                    }
                    .onKeyPress(.return) {
                        guard shouldShowInlineList, !inlineMatches.isEmpty else { return .ignored }
                        selectOption(inlineMatches[safeHighlightedIndex].value)
                        return .handled
                    }
                    .onKeyPress(.tab) {
                        let trimmed = text.trimmingCharacters(in: .whitespacesAndNewlines)
                        guard shouldShowInlineList, !trimmed.isEmpty, !inlineMatches.isEmpty else { return .ignored }
                        selectOption(inlineMatches[safeHighlightedIndex].value)
                        return .handled
                    }
                    .onKeyPress(.escape) {
                        guard shouldShowInlineList else { return .ignored }
                        dismissedByEscape = true
                        return .handled
                    }

                if !menuOptions.isEmpty {
                    Menu {
                        ForEach(menuOptions) { item in
                            Button(menuTitle(for: item)) {
                                selectOption(item.value)
                            }
                        }
                    } label: {
                        Image(systemName: "chevron.down.circle")
                            .foregroundColor(.secondary)
                    }
                    .menuStyle(.borderlessButton)
                    .fixedSize()
                    .help(menuHelp)
                }
            }

            if shouldShowInlineList {
                ScrollView {
                    VStack(alignment: .leading, spacing: 1) {
                        ForEach(Array(inlineMatches.enumerated()), id: \.element.id) { index, item in
                            Button {
                                selectOption(item.value)
                            } label: {
                                HStack(spacing: 6) {
                                    Text(item.value)
                                        .font(.caption)
                                        .lineLimit(1)
                                    Spacer()
                                    if let detail = item.detail {
                                        Text(detail)
                                            .font(.caption2)
                                            .foregroundColor(.secondary)
                                    }
                                }
                                .padding(.horizontal, 8)
                                .padding(.vertical, 4)
                                .frame(maxWidth: .infinity, alignment: .leading)
                                .background(
                                    RoundedRectangle(cornerRadius: 4)
                                        .fill(index == safeHighlightedIndex ? Color.accentColor.opacity(0.2) : Color.clear)
                                )
                            }
                            .buttonStyle(.plain)
                            .onHover { hovering in
                                if hovering {
                                    highlightedIndex = index
                                }
                            }
                        }
                    }
                    .padding(3)
                }
                .frame(maxHeight: 132)
                .background(
                    RoundedRectangle(cornerRadius: 6)
                        .fill(Color(NSColor.textBackgroundColor))
                )
                .overlay(
                    RoundedRectangle(cornerRadius: 6)
                        .stroke(Color.secondary.opacity(0.25), lineWidth: 1)
                )
            }
        }
        .onChange(of: isFocused) { _, focused in
            blurHideTask?.cancel()
            if focused {
                dismissedByEscape = false
                highlightedIndex = 0
                isShowingInlineList = true
            } else {
                blurHideTask = Task { @MainActor in
                    try? await Task.sleep(nanoseconds: 150_000_000)
                    guard !Task.isCancelled else { return }
                    isShowingInlineList = false
                }
            }
        }
        .onChange(of: text) { _, _ in
            highlightedIndex = 0
            if suppressNextTextOpen {
                suppressNextTextOpen = false
            } else if isFocused {
                dismissedByEscape = false
                isShowingInlineList = true
            }
        }
        .onDisappear {
            blurHideTask?.cancel()
        }
    }

    private func menuTitle(for item: SmartAutocompleteOption) -> String {
        if let detail = item.detail {
            return "\(item.value) (\(detail))"
        }
        return item.value
    }

    private func selectOption(_ value: String) {
        blurHideTask?.cancel()
        suppressNextTextOpen = true
        text = value
        highlightedIndex = 0
        isShowingInlineList = false
        dismissedByEscape = true
    }
}
