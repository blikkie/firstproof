import Foundation
import FirstProofBridge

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

    public static func companionSidecarPaths(for masterPath: String) -> [String] {
        FirstProofBridge.companionSidecarPaths(masterPath: masterPath)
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
        let specs = targets.map {
            TrashTargetSpec(masterPath: $0.masterPath, extraSidecarPaths: $0.extraSidecarPaths)
        }
        let plannedTargets = FirstProofBridge.planTrashTargets(targets: specs)

        var trashedMasterPaths: [String] = []
        var trashedSidecars: Set<String> = []
        var reclaimedBytes: UInt64 = 0
        var failedPaths: [String] = []
        var errorMessages: [String] = []

        for planned in plannedTargets {
            let path = planned.masterPath
            let masterURL = URL(fileURLWithPath: path)

            do {
                try trashHandler(masterURL)
                trashedMasterPaths.append(path)
                reclaimedBytes += planned.masterSizeBytes
            } catch {
                failedPaths.append(path)
                errorMessages.append("\(masterURL.lastPathComponent): \(error.localizedDescription)")
                continue
            }

            for rawSidecarPath in planned.sidecarPaths {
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
        destinationFolder: String
    ) -> DrainedFolderEvaluation {
        switch FirstProofBridge.evaluateFolderForTrashAfterConsolidation(
            folderPath: folderPath,
            destinationFolder: destinationFolder
        ) {
        case .safeToTrash:
            return .safeToTrash
        case .unsafeProtectedRoot(let reason):
            return .unsafeProtectedRoot(reason: reason)
        case .hasRemainingFiles(let count, let sampleNames):
            return .hasRemainingFiles(count: Int(count), sampleNames: sampleNames)
        }
    }

    public static func trashDrainedSourceFolder(
        at folderPath: String,
        destinationFolder: String,
        trashHandler: TrashItemHandler = defaultTrashHandler
    ) -> Result<DrainedFolderEvaluation, Error> {
        let evaluation = evaluateFolderForTrashAfterConsolidation(
            folderPath: folderPath,
            destinationFolder: destinationFolder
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
}
