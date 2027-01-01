import Foundation
import FirstProofBridge

public final class CatalogPreferencesStore {
    private static let storageKey = "workspacePreferencesV1"

    public let defaults: UserDefaults
    private let ephemeralSuiteName: String?
    private var state: WorkspacePreferences

    public init(defaults: UserDefaults = .standard, ephemeralSuiteName: String? = nil) {
        self.defaults = defaults
        self.ephemeralSuiteName = ephemeralSuiteName
        if let json = defaults.string(forKey: Self.storageKey),
           let decoded = decodeWorkspacePreferencesJson(json: json) {
            self.state = decoded
        } else {
            self.state = Self.migrateLegacyDefaults(defaults)
        }
    }

    public static func ephemeral() -> CatalogPreferencesStore {
        let suiteName = "photo.firstproof.tests.\(UUID().uuidString)"
        let suite = UserDefaults(suiteName: suiteName) ?? .standard
        suite.removePersistentDomain(forName: suiteName)
        return CatalogPreferencesStore(defaults: suite, ephemeralSuiteName: suiteName)
    }

    deinit {
        if let suiteName = ephemeralSuiteName {
            defaults.removePersistentDomain(forName: suiteName)
        }
    }

    private func persist() {
        let json = encodeWorkspacePreferencesJson(prefs: state)
        defaults.set(json, forKey: Self.storageKey)
    }

    private static func migrateLegacyDefaults(_ defaults: UserDefaults) -> WorkspacePreferences {
        var prefs = defaultWorkspacePreferences()
        if let custom = defaults.string(forKey: "customMainLibraryPath"), !custom.isEmpty {
            prefs.customMainLibraryPath = custom
        }
        if defaults.object(forKey: "rawOnlyFilter") != nil {
            prefs.rawOnly = defaults.bool(forKey: "rawOnlyFilter")
        }
        if let hide = defaults.object(forKey: "hideDerivativeClones") as? Bool {
            prefs.hideDerivatives = hide
        }
        if let tileSize = defaults.object(forKey: "gridTileSize") as? Double {
            prefs.gridTileSize = clampWorkspaceGridTileSize(size: tileSize)
        }
        if let folders = defaults.stringArray(forKey: "openedFolders") {
            prefs.openedSessions = folders
        }
        if let scope = defaults.string(forKey: "lastSelectedScope") ?? defaults.string(forKey: "lastOpenedDirectory") {
            prefs.lastSelectedScope = scope
        }
        if let autoDetect = defaults.object(forKey: "autoDetectMemoryCards") as? Bool {
            prefs.autoDetectMemoryCards = autoDetect
        }
        if let dist = defaults.object(forKey: "defaultAutoDistortion") as? Bool {
            prefs.defaultAutoDistortion = dist
        }
        if let tca = defaults.object(forKey: "defaultAutoTca") as? Bool {
            prefs.defaultAutoTca = tca
        }
        if let vig = defaults.object(forKey: "defaultAutoVignetting") as? Bool {
            prefs.defaultAutoVignetting = vig
        }
        let lutName = defaults.string(forKey: "defaultLookLutName")
        let lutIntensity = (defaults.object(forKey: "defaultLookLutIntensity") as? NSNumber)?.floatValue ?? 1.0
        prefs = workspacePrefsSetDefaultLookLut(prefs: prefs, name: lutName, intensity: lutIntensity)
        let profileId = defaults.string(forKey: "defaultProofProfileId") ?? "builtin:srgb"
        let intent = defaults.string(forKey: "defaultProofIntent") ?? "relative_colorimetric"
        prefs = workspacePrefsSetDefaultProof(prefs: prefs, profileId: profileId, intent: intent)
        if let photos = defaults.dictionary(forKey: "lastActivePhotoPerScope") as? [String: String] {
            prefs.lastActivePhotoPerScope = photos
        }
        if let albums = defaults.dictionary(forKey: "lastActiveAlbumPerScope") as? [String: String] {
            prefs.lastActiveAlbumPerScope = albums
        }
        if let smarts = defaults.dictionary(forKey: "lastActiveSmartAlbumPerScope") as? [String: String] {
            prefs.lastActiveSmartAlbumPerScope = smarts
        }
        return prefs
    }

    public var customMainLibraryPath: String? {
        get {
            guard let val = state.customMainLibraryPath, !val.isEmpty else { return nil }
            return val
        }
        set {
            state.customMainLibraryPath = (newValue?.isEmpty == false) ? newValue : nil
            persist()
        }
    }

    public var rawOnlyFilter: Bool {
        get { state.rawOnly }
        set {
            state.rawOnly = newValue
            persist()
        }
    }

    public var hideDerivativeClones: Bool {
        get { state.hideDerivatives }
        set {
            state.hideDerivatives = newValue
            persist()
        }
    }

    public var gridTileSize: Double {
        get { clampWorkspaceGridTileSize(size: state.gridTileSize) }
        set {
            state.gridTileSize = clampWorkspaceGridTileSize(size: newValue)
            persist()
        }
    }

    public var openedFolders: [String] {
        get { state.openedSessions }
        set {
            state.openedSessions = newValue
            persist()
        }
    }

    public var lastSelectedScope: String? {
        get { state.lastSelectedScope ?? defaults.string(forKey: "lastOpenedDirectory") }
        set {
            state.lastSelectedScope = newValue
            persist()
        }
    }

    public var autoDetectMemoryCards: Bool {
        get { state.autoDetectMemoryCards }
        set {
            state.autoDetectMemoryCards = newValue
            persist()
        }
    }

    public var defaultAutoDistortion: Bool {
        get { state.defaultAutoDistortion }
        set {
            state.defaultAutoDistortion = newValue
            persist()
        }
    }

    public var defaultAutoTca: Bool {
        get { state.defaultAutoTca }
        set {
            state.defaultAutoTca = newValue
            persist()
        }
    }

    public var defaultAutoVignetting: Bool {
        get { state.defaultAutoVignetting }
        set {
            state.defaultAutoVignetting = newValue
            persist()
        }
    }

    public var defaultLookLutName: String? {
        get { state.defaultLookLutName }
        set {
            state = workspacePrefsSetDefaultLookLut(
                prefs: state,
                name: newValue,
                intensity: state.defaultLookLutIntensity
            )
            persist()
        }
    }

    public var defaultLookLutIntensity: Float {
        get { state.defaultLookLutIntensity }
        set {
            state = workspacePrefsSetDefaultLookLut(
                prefs: state,
                name: state.defaultLookLutName,
                intensity: newValue
            )
            persist()
        }
    }

    public var defaultProofProfileId: String {
        get { state.defaultProofProfileId }
        set {
            state = workspacePrefsSetDefaultProof(
                prefs: state,
                profileId: newValue,
                intent: state.defaultProofIntent
            )
            persist()
        }
    }

    public var defaultProofIntent: ProofIntent {
        get {
            switch state.defaultProofIntent.lowercased() {
            case "perceptual":
                return .perceptual
            case "absolute_colorimetric", "absolutecolorimetric":
                return .absoluteColorimetric
            default:
                return .relativeColorimetric
            }
        }
        set {
            let raw: String
            switch newValue {
            case .perceptual: raw = "perceptual"
            case .absoluteColorimetric: raw = "absolute_colorimetric"
            case .relativeColorimetric: raw = "relative_colorimetric"
            }
            state = workspacePrefsSetDefaultProof(
                prefs: state,
                profileId: state.defaultProofProfileId,
                intent: raw
            )
            persist()
        }
    }

    public var lastOpenedDirectory: String? {
        get { defaults.string(forKey: "lastOpenedDirectory") }
        set { defaults.set(newValue, forKey: "lastOpenedDirectory") }
    }

    public func isOriginalsOnly(for folderPath: String, fallback: Bool) -> Bool {
        if state.originalsOnlyPerFolder[folderPath] != nil {
            return workspacePrefsIsOriginalsOnly(prefs: state, folderPath: folderPath, fallback: fallback)
        }
        if let val = defaults.object(forKey: "originalsOnly_\(folderPath)") as? Bool {
            return val
        }
        if let val = defaults.object(forKey: "mastersOnly_\(folderPath)") as? Bool {
            return val
        }
        return fallback
    }

    public func setOriginalsOnly(_ value: Bool, for folderPath: String) {
        state = workspacePrefsSetOriginalsOnly(prefs: state, folderPath: folderPath, value: value)
        persist()
    }

    public func setLastActivePhoto(scopeKey: String, path: String) {
        guard !scopeKey.isEmpty, !path.isEmpty else { return }
        state.lastActivePhotoPerScope[scopeKey] = path
        persist()
    }

    public func lastActivePhoto(scopeKey: String) -> String? {
        state.lastActivePhotoPerScope[scopeKey]
    }

    public func setLastActiveAlbum(scopeKey: String, albumName: String?) {
        state = workspacePrefsSetLastActiveAlbum(prefs: state, scopeKey: scopeKey, albumName: albumName)
        persist()
    }

    public func lastActiveAlbum(scopeKey: String) -> String? {
        state.lastActiveAlbumPerScope[scopeKey]
    }

    public func setLastActiveSmartAlbum(scopeKey: String, smartAlbumName: String?) {
        state = workspacePrefsSetLastActiveSmartAlbum(prefs: state, scopeKey: scopeKey, smartAlbumName: smartAlbumName)
        persist()
    }

    public func lastActiveSmartAlbum(scopeKey: String) -> String? {
        state.lastActiveSmartAlbumPerScope[scopeKey]
    }

    public func applyDefaultDevelopPreferences(to edits: inout EditSettings) {
        edits = workspacePrefsApplyDefaultDevelop(prefs: state, edits: edits)
    }
}
