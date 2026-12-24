import Foundation

public struct TrashBatchResult: Sendable, Equatable {
    public let trashedMasterPaths: [String]
    public let reclaimedBytes: UInt64
    public let failedPaths: [String]
    public let errorMessages: [String]

    public init(
        trashedMasterPaths: [String],
        reclaimedBytes: UInt64,
        failedPaths: [String],
        errorMessages: [String]
    ) {
        self.trashedMasterPaths = trashedMasterPaths
        self.reclaimedBytes = reclaimedBytes
        self.failedPaths = failedPaths
        self.errorMessages = errorMessages
    }
}

public struct TrashTargetInput: Sendable, Equatable {
    public let masterPath: String
    public let extraSidecarPaths: [String]

    public init(masterPath: String, extraSidecarPaths: [String] = []) {
        self.masterPath = masterPath
        self.extraSidecarPaths = extraSidecarPaths
    }
}

public enum DrainedFolderEvaluation: Sendable, Equatable {
    case safeToTrash
    case unsafeProtectedRoot(reason: String)
    case hasRemainingFiles(count: Int, sampleNames: [String])
}

public enum FileTrashService {
    public typealias TrashItemHandler = @Sendable (URL) throws -> Void

    public static let defaultTrashHandler: TrashItemHandler = { url in
        try FileManager.default.trashItem(at: url, resultingItemURL: nil)
    }

    private static let ignoredMetadataFilenames: Set<String> = [
        ".DS_Store",
        "Thumbs.db",
    ]

    public static func companionSidecarPaths(for masterPath: String) -> [String] {
        let normalizedMaster = URL(fileURLWithPath: masterPath).standardizedFileURL.path
        let url = URL(fileURLWithPath: masterPath)
        let fullSidecar = url.appendingPathExtension("xmp").standardizedFileURL.path
        let stemSidecar = URL(fileURLWithPath: (masterPath as NSString).deletingPathExtension)
            .appendingPathExtension("xmp")
            .standardizedFileURL
            .path

        var result: [String] = []
        var seen: Set<String> = [normalizedMaster]
        for candidate in [stemSidecar, fullSidecar] {
            if seen.insert(candidate).inserted {
                result.append(candidate)
            }
        }
        return result
    }

    public static func trashMastersAndSidecars(
        masterPaths: [String],
        fileManager: FileManager = .default,
        trashHandler: TrashItemHandler = defaultTrashHandler
    ) -> TrashBatchResult {
        trashMastersAndSidecars(
            targets: masterPaths.map { TrashTargetInput(masterPath: $0) },
            fileManager: fileManager,
            trashHandler: trashHandler
        )
    }

    public static func trashMastersAndSidecars(
        targets: [TrashTargetInput],
        fileManager: FileManager = .default,
        trashHandler: TrashItemHandler = defaultTrashHandler
    ) -> TrashBatchResult {
        var uniqueTargets: [TrashTargetInput] = []
        var indexByMaster: [String: Int] = [:]
        for target in targets {
            if let idx = indexByMaster[target.masterPath] {
                let merged = uniqueTargets[idx].extraSidecarPaths + target.extraSidecarPaths
                uniqueTargets[idx] = TrashTargetInput(masterPath: target.masterPath, extraSidecarPaths: merged)
            } else {
                indexByMaster[target.masterPath] = uniqueTargets.count
                uniqueTargets.append(target)
            }
        }

        var trashedMasterPaths: [String] = []
        var trashedSidecars: Set<String> = []
        var reclaimedBytes: UInt64 = 0
        var failedPaths: [String] = []
        var errorMessages: [String] = []

        for target in uniqueTargets {
            let path = target.masterPath
            let masterURL = URL(fileURLWithPath: path)
            let masterSize = fileSizeBytes(at: path, fileManager: fileManager)

            do {
                try trashHandler(masterURL)
                trashedMasterPaths.append(path)
                reclaimedBytes += masterSize
            } catch {
                failedPaths.append(path)
                errorMessages.append("\(masterURL.lastPathComponent): \(error.localizedDescription)")
                continue
            }

            let associatedSidecars = companionSidecarPaths(for: path) + target.extraSidecarPaths
            for rawSidecarPath in associatedSidecars {
                let normalizedSidecar = URL(fileURLWithPath: rawSidecarPath).standardizedFileURL.path
                guard !trashedSidecars.contains(normalizedSidecar),
                      fileManager.fileExists(atPath: rawSidecarPath) else { continue }
                let sidecarSize = fileSizeBytes(at: rawSidecarPath, fileManager: fileManager)
                do {
                    try trashHandler(URL(fileURLWithPath: rawSidecarPath))
                    trashedSidecars.insert(normalizedSidecar)
                    reclaimedBytes += sidecarSize
                } catch {
                    // Best-effort sidecar cleanup after master succeeded.
                }
            }
        }

        return TrashBatchResult(
            trashedMasterPaths: trashedMasterPaths,
            reclaimedBytes: reclaimedBytes,
            failedPaths: failedPaths,
            errorMessages: errorMessages
        )
    }

    public static func evaluateFolderForTrashAfterConsolidation(
        folderPath: String,
        destinationFolder: String,
        fileManager: FileManager = .default
    ) -> DrainedFolderEvaluation {
        let canonFolder = canonicalPath(folderPath)
        let canonDest = canonicalPath(destinationFolder)

        var isDir: ObjCBool = false
        guard fileManager.fileExists(atPath: canonFolder, isDirectory: &isDir), isDir.boolValue else {
            return .unsafeProtectedRoot(reason: "Source path is not an existing folder")
        }

        if let violation = protectedRootViolation(canonFolder: canonFolder, canonDest: canonDest) {
            return .unsafeProtectedRoot(reason: violation)
        }

        let rootURL = URL(fileURLWithPath: canonFolder, isDirectory: true)
        guard let enumerator = fileManager.enumerator(
            at: rootURL,
            includingPropertiesForKeys: [.isDirectoryKey, .isSymbolicLinkKey],
            options: []
        ) else {
            return .unsafeProtectedRoot(reason: "Unable to inspect remaining folder contents")
        }

        var remainingCount = 0
        var sampleNames: [String] = []

        for case let entryURL as URL in enumerator {
            let name = entryURL.lastPathComponent
            let values = try? entryURL.resourceValues(forKeys: [.isDirectoryKey, .isSymbolicLinkKey])
            let isEntryDir = values?.isDirectory ?? false
            let isSymlink = values?.isSymbolicLink ?? false

            if name == ".firstproof" && isEntryDir && !isSymlink {
                enumerator.skipDescendants()
                continue
            }

            if isEntryDir && !isSymlink {
                continue
            }

            if ignoredMetadataFilenames.contains(name) {
                continue
            }

            remainingCount += 1
            if sampleNames.count < 3 {
                sampleNames.append(name)
            }
        }

        if remainingCount > 0 {
            return .hasRemainingFiles(count: remainingCount, sampleNames: sampleNames)
        }
        return .safeToTrash
    }

    public static func trashDrainedSourceFolder(
        at folderPath: String,
        destinationFolder: String,
        fileManager: FileManager = .default,
        trashHandler: TrashItemHandler = defaultTrashHandler
    ) -> Result<DrainedFolderEvaluation, Error> {
        let evaluation = evaluateFolderForTrashAfterConsolidation(
            folderPath: folderPath,
            destinationFolder: destinationFolder,
            fileManager: fileManager
        )
        guard evaluation == .safeToTrash else {
            return .success(evaluation)
        }

        do {
            try trashHandler(URL(fileURLWithPath: folderPath, isDirectory: true))
            return .success(.safeToTrash)
        } catch {
            return .failure(error)
        }
    }

    private static func fileSizeBytes(at path: String, fileManager: FileManager) -> UInt64 {
        guard let attrs = try? fileManager.attributesOfItem(atPath: path),
              let size = attrs[.size] as? NSNumber else {
            return 0
        }
        return size.uint64Value
    }

    private static func canonicalPath(_ path: String) -> String {
        URL(fileURLWithPath: path).standardizedFileURL.resolvingSymlinksInPath().path
    }

    private static func protectedRootViolation(canonFolder: String, canonDest: String) -> String? {
        let folderURL = URL(fileURLWithPath: canonFolder)
        let components = folderURL.pathComponents
        if canonFolder == "/" || canonFolder == "/Volumes" {
            return "System root paths cannot be moved to Trash"
        }
        if components.count == 3 && components[0] == "/" && components[1] == "Volumes" {
            return "Mounted volume roots cannot be moved to Trash"
        }

        let homePath = canonicalPath(NSHomeDirectory())
        let protectedUserDirs: [String] = [
            homePath,
            canonicalPath((homePath as NSString).appendingPathComponent("Pictures")),
            canonicalPath((homePath as NSString).appendingPathComponent("Desktop")),
            canonicalPath((homePath as NSString).appendingPathComponent("Documents")),
            canonicalPath((homePath as NSString).appendingPathComponent("Downloads")),
        ]
        if protectedUserDirs.contains(canonFolder) {
            return "Standard user folder cannot be moved to Trash"
        }

        let destPrefix = canonDest.hasSuffix("/") ? canonDest : canonDest + "/"
        let folderPrefix = canonFolder.hasSuffix("/") ? canonFolder : canonFolder + "/"
        if canonFolder == canonDest || canonFolder.hasPrefix(destPrefix) {
            return "Main Library folders cannot be moved to Trash"
        }
        if canonDest.hasPrefix(folderPrefix) {
            return "Folders containing the Main Library cannot be moved to Trash"
        }
        return nil
    }
}
