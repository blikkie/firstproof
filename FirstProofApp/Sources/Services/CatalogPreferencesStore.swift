import Foundation
import FirstProofBridge

public final class CatalogPreferencesStore {
    public let defaults: UserDefaults
    private let ephemeralSuiteName: String?

    public init(defaults: UserDefaults = .standard, ephemeralSuiteName: String? = nil) {
        self.defaults = defaults
        self.ephemeralSuiteName = ephemeralSuiteName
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

    public var customMainLibraryPath: String? {
        get {
            guard let val = defaults.string(forKey: "customMainLibraryPath"), !val.isEmpty else {
                return nil
            }
            return val
        }
        set {
            if let val = newValue, !val.isEmpty {
                defaults.set(val, forKey: "customMainLibraryPath")
            } else {
                defaults.removeObject(forKey: "customMainLibraryPath")
            }
        }
    }

    public var rawOnlyFilter: Bool {
        get { defaults.bool(forKey: "rawOnlyFilter") }
        set { defaults.set(newValue, forKey: "rawOnlyFilter") }
    }

    public var hideDerivativeClones: Bool {
        get { defaults.object(forKey: "hideDerivativeClones") as? Bool ?? true }
        set { defaults.set(newValue, forKey: "hideDerivativeClones") }
    }

    public var gridTileSize: Double {
        get {
            let stored = defaults.object(forKey: "gridTileSize") as? Double ?? 180.0
            return min(max(stored, 100.0), 320.0)
        }
        set {
            defaults.set(min(max(newValue, 100.0), 320.0), forKey: "gridTileSize")
        }
    }

    public var openedFolders: [String] {
        get { defaults.stringArray(forKey: "openedFolders") ?? [] }
        set { defaults.set(newValue, forKey: "openedFolders") }
    }

    public var lastSelectedScope: String? {
        get { defaults.string(forKey: "lastSelectedScope") ?? defaults.string(forKey: "lastOpenedDirectory") }
        set { defaults.set(newValue, forKey: "lastSelectedScope") }
    }

    public var autoDetectMemoryCards: Bool {
        get { defaults.object(forKey: "autoDetectMemoryCards") as? Bool ?? true }
        set { defaults.set(newValue, forKey: "autoDetectMemoryCards") }
    }

    public var defaultAutoDistortion: Bool {
        get { defaults.object(forKey: "defaultAutoDistortion") as? Bool ?? false }
        set { defaults.set(newValue, forKey: "defaultAutoDistortion") }
    }

    public var defaultAutoTca: Bool {
        get { defaults.object(forKey: "defaultAutoTca") as? Bool ?? true }
        set { defaults.set(newValue, forKey: "defaultAutoTca") }
    }

    public var defaultAutoVignetting: Bool {
        get { defaults.object(forKey: "defaultAutoVignetting") as? Bool ?? false }
        set { defaults.set(newValue, forKey: "defaultAutoVignetting") }
    }

    public var defaultLookLutName: String? {
        get {
            guard let val = defaults.string(forKey: "defaultLookLutName"), !val.isEmpty else {
                return nil
            }
            return val
        }
        set {
            if let val = newValue, !val.isEmpty {
                defaults.set(val, forKey: "defaultLookLutName")
            } else {
                defaults.removeObject(forKey: "defaultLookLutName")
            }
        }
    }

    public var defaultLookLutIntensity: Float {
        get { defaults.object(forKey: "defaultLookLutIntensity") as? Float ?? 1.0 }
        set { defaults.set(newValue, forKey: "defaultLookLutIntensity") }
    }

    public var defaultProofProfileId: String {
        get {
            if let val = defaults.string(forKey: "defaultProofProfileId"), !val.isEmpty {
                return val
            }
            return "builtin:srgb"
        }
        set { defaults.set(newValue, forKey: "defaultProofProfileId") }
    }

    public var defaultProofIntent: ProofIntent {
        get {
            switch defaults.string(forKey: "defaultProofIntent") {
            case "perceptual":
                return .perceptual
            case "absoluteColorimetric":
                return .absoluteColorimetric
            default:
                return .relativeColorimetric
            }
        }
        set {
            let raw: String
            switch newValue {
            case .perceptual: raw = "perceptual"
            case .absoluteColorimetric: raw = "absoluteColorimetric"
            case .relativeColorimetric: raw = "relativeColorimetric"
            }
            defaults.set(raw, forKey: "defaultProofIntent")
        }
    }

    public var lastOpenedDirectory: String? {
        get { defaults.string(forKey: "lastOpenedDirectory") }
        set { defaults.set(newValue, forKey: "lastOpenedDirectory") }
    }

    public func isOriginalsOnly(for folderPath: String, fallback: Bool) -> Bool {
        if let val = defaults.object(forKey: "originalsOnly_\(folderPath)") as? Bool {
            return val
        }
        if let val = defaults.object(forKey: "mastersOnly_\(folderPath)") as? Bool {
            return val
        }
        return fallback
    }

    public func setOriginalsOnly(_ value: Bool, for folderPath: String) {
        defaults.set(value, forKey: "originalsOnly_\(folderPath)")
    }

    public func setLastActivePhoto(scopeKey: String, path: String) {
        var map = defaults.dictionary(forKey: "lastActivePhotoPerScope") as? [String: String] ?? [:]
        map[scopeKey] = path
        defaults.set(map, forKey: "lastActivePhotoPerScope")
    }

    public func lastActivePhoto(scopeKey: String) -> String? {
        let map = defaults.dictionary(forKey: "lastActivePhotoPerScope") as? [String: String] ?? [:]
        return map[scopeKey]
    }

    public func setLastActiveAlbum(scopeKey: String, albumName: String?) {
        var map = defaults.dictionary(forKey: "lastActiveAlbumPerScope") as? [String: String] ?? [:]
        if let albumName, !albumName.isEmpty {
            map[scopeKey] = albumName
        } else {
            map.removeValue(forKey: scopeKey)
        }
        defaults.set(map, forKey: "lastActiveAlbumPerScope")
    }

    public func lastActiveAlbum(scopeKey: String) -> String? {
        let map = defaults.dictionary(forKey: "lastActiveAlbumPerScope") as? [String: String] ?? [:]
        return map[scopeKey]
    }

    public func setLastActiveSmartAlbum(scopeKey: String, smartAlbumName: String?) {
        var map = defaults.dictionary(forKey: "lastActiveSmartAlbumPerScope") as? [String: String] ?? [:]
        if let smartAlbumName, !smartAlbumName.isEmpty {
            map[scopeKey] = smartAlbumName
        } else {
            map.removeValue(forKey: scopeKey)
        }
        defaults.set(map, forKey: "lastActiveSmartAlbumPerScope")
    }

    public func lastActiveSmartAlbum(scopeKey: String) -> String? {
        let map = defaults.dictionary(forKey: "lastActiveSmartAlbumPerScope") as? [String: String] ?? [:]
        return map[scopeKey]
    }

    public func applyDefaultDevelopPreferences(to edits: inout EditSettings) {
        edits.lensCorrectionEnabled = defaultAutoDistortion
        edits.tcaCorrectionEnabled = defaultAutoTca
        edits.vignettingCorrectionEnabled = defaultAutoVignetting
        if let defaultLut = defaultLookLutName {
            edits.lutName = defaultLut
            edits.lutIntensity = defaultLookLutIntensity
        }
    }
}
