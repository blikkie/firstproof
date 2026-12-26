import Foundation
import SwiftUI
import FirstProofBridge

/// Payload holding the exact state transitions for a catalog-level undoable action.
/// Per-photo darkroom edit history lives canonically in `firstproof_app_core::DarkroomSession`.
public enum UndoActionPayload: Equatable {
    case rating(targets: [RatingTransition])
    case status(targets: [StatusTransition])
}

public struct RatingTransition: Equatable {
    public let path: String
    public let oldRating: Int32?
    public let newRating: Int32?

    public init(path: String, oldRating: Int32?, newRating: Int32?) {
        self.path = path
        self.oldRating = oldRating
        self.newRating = newRating
    }
}

public struct StatusTransition: Equatable {
    public let path: String
    public let oldStatus: String
    public let newStatus: String

    public init(path: String, oldStatus: String, newStatus: String) {
        self.path = path
        self.oldStatus = oldStatus
        self.newStatus = newStatus
    }
}

/// A discrete, human-readable catalog-level undoable history step.
public struct UndoEntry: Identifiable, Equatable {
    public let id: UUID
    public let title: String
    public let timestamp: Date
    public let primaryPhotoPath: String
    public let payload: UndoActionPayload

    public init(
        title: String,
        primaryPhotoPath: String,
        payload: UndoActionPayload,
        timestamp: Date = Date(),
        id: UUID = UUID()
    ) {
        self.id = id
        self.title = title
        self.timestamp = timestamp
        self.primaryPhotoPath = primaryPhotoPath
        self.payload = payload
    }

    public static func == (lhs: UndoEntry, rhs: UndoEntry) -> Bool {
        lhs.id == rhs.id
    }
}

/// Observable catalog session history for batch culling (ratings and flags).
/// Scheduled for full retirement once Slice 7C moves catalog undo to `LibrarySessionHandle`.
@Observable
public final class UndoHistoryManager {
    public static let maxCatalogHistoryCount = 100

    /// Observable revision ticker to keep HistorySectionView synchronized.
    public private(set) var historyRevision: Int = 0

    public private(set) var catalogUndoStack: [UndoEntry] = []
    public private(set) var catalogRedoStack: [UndoEntry] = []

    public init() {}

    public func canUndo() -> Bool {
        !catalogUndoStack.isEmpty
    }

    public func canRedo() -> Bool {
        !catalogRedoStack.isEmpty
    }

    public func undoTitle() -> String {
        if let last = catalogUndoStack.last {
            return "Undo \(last.title)"
        }
        return "Undo"
    }

    public func redoTitle() -> String {
        if let last = catalogRedoStack.last {
            return "Redo \(last.title)"
        }
        return "Redo"
    }

    public func popUndo() -> UndoEntry? {
        guard let entry = catalogUndoStack.popLast() else { return nil }
        catalogRedoStack.append(entry)
        historyRevision += 1
        return entry
    }

    public func popRedo() -> UndoEntry? {
        guard let entry = catalogRedoStack.popLast() else { return nil }
        catalogUndoStack.append(entry)
        historyRevision += 1
        return entry
    }

    public func registerAction(title: String, photoPath: String, payload: UndoActionPayload) {
        let entry = UndoEntry(title: title, primaryPhotoPath: photoPath, payload: payload)
        catalogUndoStack.append(entry)
        if catalogUndoStack.count > Self.maxCatalogHistoryCount {
            catalogUndoStack.removeFirst()
        }
        catalogRedoStack.removeAll()
        historyRevision += 1
    }

    public func clearAll() {
        catalogUndoStack.removeAll()
        catalogRedoStack.removeAll()
        historyRevision += 1
    }
}
