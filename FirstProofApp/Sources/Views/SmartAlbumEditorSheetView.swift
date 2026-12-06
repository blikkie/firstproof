import SwiftUI
import FirstProofBridge

private enum SmartRuleFieldKind: String, CaseIterable, Identifiable {
    case rating = "Rating"
    case status = "Flag Status"
    case camera = "Camera"
    case lens = "Lens"
    case focalLength = "Focal Length (mm)"
    case captureDate = "Capture Date"
    case hasEdits = "Develop Edits"
    case rawOnly = "File Format"
    case keyword = "Keyword"
    case inAlbum = "Manual Album"

    var id: String { rawValue }
}

private struct EditableSmartRuleRow: Identifiable, Equatable {
    let id: UUID
    var field: SmartRuleFieldKind
    var numericOp: NumericOp
    var ratingValue: Int
    var equalityOp: EqualityOp
    var statusValue: String
    var stringOp: StringMatchOp
    var textValue: String
    var minFocalMm: String
    var maxFocalMm: String
    var useStartDate: Bool
    var startDate: Date
    var useEndDate: Bool
    var endDate: Date
    var boolValue: Bool
    var albumNegate: Bool

    static func emptyDefault() -> EditableSmartRuleRow {
        EditableSmartRuleRow(
            id: UUID(),
            field: .rating,
            numericOp: .gte,
            ratingValue: 4,
            equalityOp: .is,
            statusValue: "pick",
            stringOp: .contains,
            textValue: "",
            minFocalMm: "24",
            maxFocalMm: "70",
            useStartDate: false,
            startDate: Calendar.current.date(byAdding: .month, value: -1, to: Date()) ?? Date(),
            useEndDate: false,
            endDate: Date(),
            boolValue: true,
            albumNegate: false
        )
    }

    static func from(_ rule: PredicateRule) -> EditableSmartRuleRow {
        var row = EditableSmartRuleRow.emptyDefault()
        switch rule {
        case .rating(let op, let value):
            row.field = .rating
            row.numericOp = op
            row.ratingValue = max(0, min(5, Int(value)))
        case .status(let op, let value):
            row.field = .status
            row.equalityOp = op
            let lowered = value.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
            row.statusValue = (lowered == "pick" || lowered == "reject") ? lowered : "none"
        case .camera(let op, let value):
            row.field = .camera
            row.stringOp = op
            row.textValue = value
        case .lens(let op, let value):
            row.field = .lens
            row.stringOp = op
            row.textValue = value
        case .focalLength(let minMm, let maxMm):
            row.field = .focalLength
            row.minFocalMm = minMm.map { Self.formatFocal($0) } ?? ""
            row.maxFocalMm = maxMm.map { Self.formatFocal($0) } ?? ""
        case .captureDate(let startUnix, let endUnix):
            row.field = .captureDate
            if let s = startUnix {
                row.useStartDate = true
                row.startDate = Date(timeIntervalSince1970: TimeInterval(s))
            } else {
                row.useStartDate = false
            }
            if let e = endUnix {
                row.useEndDate = true
                row.endDate = Date(timeIntervalSince1970: TimeInterval(e))
            } else {
                row.useEndDate = false
            }
        case .hasEdits(let value):
            row.field = .hasEdits
            row.boolValue = value
        case .rawOnly(let value):
            row.field = .rawOnly
            row.boolValue = value
        case .keyword(let op, let value):
            row.field = .keyword
            row.stringOp = op
            row.textValue = value
        case .inAlbum(let albumName, let negate):
            row.field = .inAlbum
            row.textValue = albumName
            row.albumNegate = negate
        }
        return row
    }

    func toPredicateRule() -> PredicateRule {
        switch field {
        case .rating:
            return .rating(op: numericOp, value: Int32(numericOp == .unrated ? 0 : ratingValue))
        case .status:
            return .status(op: equalityOp, value: statusValue)
        case .camera:
            return .camera(op: stringOp, value: textValue)
        case .lens:
            return .lens(op: stringOp, value: textValue)
        case .focalLength:
            let minVal = Float(minFocalMm.trimmingCharacters(in: .whitespaces))
            let maxVal = Float(maxFocalMm.trimmingCharacters(in: .whitespaces))
            return .focalLength(minMm: minVal, maxMm: maxVal)
        case .captureDate:
            let startUnix = useStartDate ? Int64(Calendar.current.startOfDay(for: startDate).timeIntervalSince1970) : nil
            let endUnix: Int64?
            if useEndDate {
                let startOfDay = Calendar.current.startOfDay(for: endDate)
                endUnix = Int64(startOfDay.timeIntervalSince1970) + 86399
            } else {
                endUnix = nil
            }
            return .captureDate(startUnix: startUnix, endUnix: endUnix)
        case .hasEdits:
            return .hasEdits(value: boolValue)
        case .rawOnly:
            return .rawOnly(value: boolValue)
        case .keyword:
            return .keyword(op: stringOp, value: textValue)
        case .inAlbum:
            return .inAlbum(albumName: textValue, negate: albumNegate)
        }
    }

    private static func formatFocal(_ val: Float) -> String {
        if val.rounded() == val {
            return String(Int(val))
        }
        return String(format: "%.1f", val)
    }
}

internal struct SmartAutocompleteOption: Equatable, Hashable, Identifiable {
    let value: String
    let detail: String?

    var id: String { value }
}

internal enum SmartAlbumAutocomplete {
    static func filter(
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

public struct SmartAlbumEditorSheetView: View {
    @Environment(AppViewModel.self) private var viewModel
    @Environment(\.dismiss) private var dismiss

    @State private var name: String = ""
    @State private var matchMode: MatchMode = .all
    @State private var rows: [EditableSmartRuleRow] = []
    @State private var liveMatchCount: UInt32 = 0
    @State private var allCameraOptions: [String] = []
    @State private var allLensOptions: [String] = []
    @State private var allKeywordOptions: [AppViewModel.CatalogKeywordSuggestion] = []
    @State private var rowCameraOptions: [UUID: [String]] = [:]
    @State private var rowLensOptions: [UUID: [String]] = [:]
    @State private var rowKeywordOptions: [UUID: [AppViewModel.CatalogKeywordSuggestion]] = [:]

    public init() {}

    private var isEditing: Bool {
        viewModel.editingSmartAlbum != nil
    }

    private var trimmedName: String {
        name.trimmingCharacters(in: .whitespacesAndNewlines)
    }

    private var currentQuery: SmartAlbumQuery {
        SmartAlbumQuery(matchMode: matchMode, rules: rows.map { $0.toPredicateRule() })
    }

    public var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            Text(isEditing ? "Edit Smart Album" : "New Smart Album")
                .font(.headline)

            VStack(alignment: .leading, spacing: 6) {
                Text("Name")
                    .font(.caption)
                    .foregroundColor(.secondary)
                TextField("e.g. Rated RAW Selects", text: $name)
                    .textFieldStyle(.roundedBorder)
            }

            HStack(spacing: 8) {
                Text("Match")
                    .font(.subheadline)
                Picker("Match Mode", selection: $matchMode) {
                    Text("All").tag(MatchMode.all)
                    Text("Any").tag(MatchMode.any)
                }
                .labelsHidden()
                .frame(width: 80)
                Text("of the following rules:")
                    .font(.subheadline)
                Spacer()
                Button {
                    rows.append(EditableSmartRuleRow.emptyDefault())
                } label: {
                    Label("Add Rule", systemImage: "plus.circle")
                        .font(.caption)
                }
                .buttonStyle(.bordered)
                .controlSize(.small)
            }

            ScrollView {
                VStack(spacing: 8) {
                    ForEach($rows) { $row in
                        SmartAlbumRuleRowView(
                            row: $row,
                            canRemove: rows.count > 1,
                            cameras: matchMode == .all ? (rowCameraOptions[row.id] ?? allCameraOptions) : allCameraOptions,
                            lenses: matchMode == .all ? (rowLensOptions[row.id] ?? allLensOptions) : allLensOptions,
                            keywords: matchMode == .all ? (rowKeywordOptions[row.id] ?? allKeywordOptions) : allKeywordOptions,
                            albums: viewModel.albums.map(\.name),
                            onRemove: {
                                rows.removeAll { $0.id == row.id }
                            }
                        )
                    }
                }
                .padding(.vertical, 2)
            }
            .frame(minHeight: 160, maxHeight: 320)

            HStack {
                HStack(spacing: 6) {
                    Image(systemName: "photo.on.rectangle")
                        .font(.caption)
                        .foregroundColor(.secondary)
                    Text("Matching Photos: \(liveMatchCount)")
                        .font(.caption)
                        .foregroundColor(.secondary)
                }
                .padding(.horizontal, 10)
                .padding(.vertical, 4)
                .background(Capsule().fill(Color.secondary.opacity(0.12)))

                Spacer()

                Button("Cancel") {
                    dismiss()
                }
                .keyboardShortcut(.cancelAction)

                Button(isEditing ? "Save" : "Create Smart Album") {
                    save()
                }
                .keyboardShortcut(.defaultAction)
                .buttonStyle(.borderedProminent)
                .disabled(trimmedName.isEmpty || rows.isEmpty)
            }
        }
        .padding(20)
        .frame(width: 580)
        .onAppear {
            allCameraOptions = viewModel.availableCameraModels()
            allLensOptions = viewModel.availableLensModels()
            allKeywordOptions = viewModel.availableKeywordSuggestions()
            if let existing = viewModel.editingSmartAlbum {
                name = existing.name
                matchMode = existing.query.matchMode
                let mapped = existing.query.rules.map { EditableSmartRuleRow.from($0) }
                rows = mapped.isEmpty ? [EditableSmartRuleRow.emptyDefault()] : mapped
            } else {
                name = ""
                matchMode = .all
                rows = [EditableSmartRuleRow.emptyDefault()]
            }
            refreshSuggestionsAndLiveCount()
        }
        .onChange(of: matchMode) { _, _ in
            refreshSuggestionsAndLiveCount()
        }
        .onChange(of: rows) { _, _ in
            refreshSuggestionsAndLiveCount()
        }
    }

    private func refreshSuggestionsAndLiveCount() {
        liveMatchCount = viewModel.countSmartAlbumMatches(query: currentQuery)
        guard matchMode == .all, rows.count > 1 else {
            rowCameraOptions = [:]
            rowLensOptions = [:]
            rowKeywordOptions = [:]
            return
        }
        var nextCameras: [UUID: [String]] = [:]
        var nextLenses: [UUID: [String]] = [:]
        var nextKeywords: [UUID: [AppViewModel.CatalogKeywordSuggestion]] = [:]
        for row in rows where row.field == .camera || row.field == .lens || row.field == .keyword {
            let otherRules = rows.filter { $0.id != row.id }.map { $0.toPredicateRule() }
            let scoped = viewModel.availableRuleSuggestions(
                matching: SmartAlbumQuery(matchMode: .all, rules: otherRules)
            )
            nextCameras[row.id] = scoped.cameras
            nextLenses[row.id] = scoped.lenses
            nextKeywords[row.id] = scoped.keywords
        }
        rowCameraOptions = nextCameras
        rowLensOptions = nextLenses
        rowKeywordOptions = nextKeywords
    }

    private func save() {
        guard !trimmedName.isEmpty, !rows.isEmpty else { return }
        if let saved = viewModel.saveSmartAlbum(
            id: viewModel.editingSmartAlbum?.id,
            name: trimmedName,
            query: currentQuery
        ) {
            if !isEditing {
                viewModel.openSmartAlbum(saved.id)
            }
        }
        dismiss()
    }
}

private struct SmartAlbumRuleRowView: View {
    @Binding var row: EditableSmartRuleRow
    let canRemove: Bool
    let cameras: [String]
    let lenses: [String]
    let keywords: [AppViewModel.CatalogKeywordSuggestion]
    let albums: [String]
    let onRemove: () -> Void

    var body: some View {
        HStack(alignment: .top, spacing: 8) {
            Picker("Field", selection: $row.field) {
                ForEach(SmartRuleFieldKind.allCases) { kind in
                    Text(kind.rawValue).tag(kind)
                }
            }
            .labelsHidden()
            .frame(width: 145)
            .onChange(of: row.field) { _, newField in
                if newField == .inAlbum && !albums.contains(row.textValue) {
                    row.textValue = albums.first ?? ""
                } else if (newField == .camera || newField == .lens || newField == .keyword) && albums.contains(row.textValue) {
                    row.textValue = ""
                }
            }

            ruleControls
                .frame(maxWidth: .infinity, alignment: .leading)

            Button(action: onRemove) {
                Image(systemName: "minus.circle")
                    .foregroundColor(canRemove ? .secondary : .secondary.opacity(0.35))
            }
            .buttonStyle(.plain)
            .disabled(!canRemove)
        }
        .padding(.horizontal, 10)
        .padding(.vertical, 8)
        .background(Color(NSColor.controlBackgroundColor))
        .cornerRadius(6)
    }

    @ViewBuilder
    private var ruleControls: some View {
        switch row.field {
        case .rating:
            HStack(spacing: 8) {
                Picker("Op", selection: $row.numericOp) {
                    Text("Is").tag(NumericOp.eq)
                    Text("At least").tag(NumericOp.gte)
                    Text("At most").tag(NumericOp.lte)
                    Text("Unrated").tag(NumericOp.unrated)
                }
                .labelsHidden()
                .frame(width: 110)

                if row.numericOp != .unrated {
                    Picker("Stars", selection: $row.ratingValue) {
                        ForEach(1...5, id: \.self) { star in
                            Text("\(star) ★").tag(star)
                        }
                    }
                    .labelsHidden()
                    .frame(width: 78)
                }
            }

        case .status:
            HStack(spacing: 8) {
                Picker("Op", selection: $row.equalityOp) {
                    Text("Is").tag(EqualityOp.is)
                    Text("Is Not").tag(EqualityOp.isNot)
                }
                .labelsHidden()
                .frame(width: 95)

                Picker("Status", selection: $row.statusValue) {
                    Text("Pick").tag("pick")
                    Text("Reject").tag("reject")
                    Text("Unflagged").tag("none")
                }
                .labelsHidden()
                .frame(width: 120)
            }

        case .camera:
            stringRuleRow(
                placeholder: "Camera make or model",
                exactLabel: "Equals",
                options: cameras.map { SmartAutocompleteOption(value: $0, detail: nil) },
                menuHelp: "Choose from catalog cameras"
            )

        case .lens:
            stringRuleRow(
                placeholder: "Lens model",
                exactLabel: "Equals",
                options: lenses.map { SmartAutocompleteOption(value: $0, detail: nil) },
                menuHelp: "Choose from catalog lenses"
            )

        case .keyword:
            stringRuleRow(
                placeholder: "Keyword",
                exactLabel: "Exact Tag",
                options: keywords.map { SmartAutocompleteOption(value: $0.keyword, detail: "\($0.count)") },
                menuHelp: "Choose from top catalog keywords"
            )

        case .focalLength:
            HStack(spacing: 6) {
                Text("Min")
                    .font(.caption)
                    .foregroundColor(.secondary)
                TextField("Any", text: $row.minFocalMm)
                    .textFieldStyle(.roundedBorder)
                    .frame(width: 72)
                Text("Max")
                    .font(.caption)
                    .foregroundColor(.secondary)
                TextField("Any", text: $row.maxFocalMm)
                    .textFieldStyle(.roundedBorder)
                    .frame(width: 72)
                Text("mm")
                    .font(.caption)
                    .foregroundColor(.secondary)
            }

        case .captureDate:
            VStack(alignment: .leading, spacing: 4) {
                HStack(spacing: 6) {
                    Toggle("From", isOn: $row.useStartDate)
                        .toggleStyle(.checkbox)
                        .font(.caption)
                    if row.useStartDate {
                        DatePicker("", selection: $row.startDate, displayedComponents: .date)
                            .labelsHidden()
                    }
                    Toggle("To", isOn: $row.useEndDate)
                        .toggleStyle(.checkbox)
                        .font(.caption)
                    if row.useEndDate {
                        DatePicker("", selection: $row.endDate, displayedComponents: .date)
                            .labelsHidden()
                    }
                }
            }

        case .hasEdits:
            Picker("Edits", selection: $row.boolValue) {
                Text("Has Develop Edits").tag(true)
                Text("Unedited (As-Shot)").tag(false)
            }
            .labelsHidden()
            .frame(width: 190)

        case .rawOnly:
            Picker("Format", selection: $row.boolValue) {
                Text("RAW Captures Only").tag(true)
                Text("JPEG / TIFF Raster Only").tag(false)
            }
            .labelsHidden()
            .frame(width: 190)

        case .inAlbum:
            HStack(spacing: 8) {
                Picker("Membership", selection: $row.albumNegate) {
                    Text("Is In Album").tag(false)
                    Text("Not In Album").tag(true)
                }
                .labelsHidden()
                .frame(width: 120)

                if !albums.isEmpty {
                    Picker("Album", selection: $row.textValue) {
                        ForEach(albums, id: \.self) { albumName in
                            Text(albumName).tag(albumName)
                        }
                    }
                    .labelsHidden()
                } else {
                    TextField("Album name", text: $row.textValue)
                        .textFieldStyle(.roundedBorder)
                }
            }
        }
    }

    @ViewBuilder
    private func stringRuleRow(
        placeholder: String,
        exactLabel: String,
        options: [SmartAutocompleteOption],
        menuHelp: String
    ) -> some View {
        HStack(alignment: .top, spacing: 8) {
            Picker("Op", selection: $row.stringOp) {
                Text("Contains").tag(StringMatchOp.contains)
                Text(exactLabel).tag(StringMatchOp.equals)
                Text("Does Not Contain").tag(StringMatchOp.notContains)
            }
            .labelsHidden()
            .frame(width: 140)

            SmartAutocompleteTextField(
                placeholder: placeholder,
                text: $row.textValue,
                options: options,
                menuHelp: menuHelp
            )
        }
    }
}

private struct SmartAutocompleteTextField: View {
    let placeholder: String
    @Binding var text: String
    let options: [SmartAutocompleteOption]
    let menuHelp: String

    @FocusState private var isFocused: Bool
    @State private var isShowingInlineList = false
    @State private var dismissedByEscape = false
    @State private var suppressNextTextOpen = false
    @State private var highlightedIndex = 0
    @State private var blurHideTask: Task<Void, Never>?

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

    var body: some View {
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
