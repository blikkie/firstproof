import Foundation
import FirstProofBridge

extension AppViewModel {
    func stageDarkroomSession(
        photoId: String,
        edits: EditSettings,
        asShotTemp: Float,
        asShotTint: Float
    ) {
        darkroomSession.loadPhoto(
            photoId: photoId,
            edits: edits,
            asShotTemperature: asShotTemp,
            asShotTint: asShotTint
        )
        scrubStartEdits = nil
        scrubPhotoPath = nil
        zoomToFit()
        darkroomHistoryRevision += 1
    }

    func syncViewportCameraFromViewModel() {
        let cw = max(Double(lastCanvasLogicalSize.width), 1.0)
        let ch = max(Double(lastCanvasLogicalSize.height), 1.0)
        let cam = viewportController.setCamera(
            zoomScale: Double(zoomScale),
            panX: Double(panOffset.x) * cw * 0.5,
            panY: Double(-panOffset.y) * ch * 0.5,
            canvasW: cw,
            canvasH: ch
        )
        zoomScale = Float(cam.zoomScale)
        panOffset = CGPoint(x: CGFloat((cam.panX / cw) * 2.0), y: CGFloat((-cam.panY / ch) * 2.0))
    }

    // MARK: - Undo/Redo, Coalesced Scrubbing & Copy/Paste Edits
    public var hasActiveSliderScrub: Bool {
        scrubStartEdits != nil
    }

    public func beginSliderScrub() {
        guard let path = currentlyLoadedPhotoPath ?? selectedPhoto?.filePath else { return }
        if scrubStartEdits == nil {
            scrubStartEdits = currentEdits
            scrubPhotoPath = path
        }
    }

    public func cancelSliderScrub() {
        cachedHasCustomEdits = nil
        guard let startEdits = scrubStartEdits else {
            scrubStartEdits = nil
            scrubPhotoPath = nil
            return
        }
        scrubStartEdits = nil
        scrubPhotoPath = nil
        applyEdits(startEdits)
        darkroomSession.setEdits(edits: startEdits)
    }

    public func endSliderScrub(actionName: String) {
        guard let path = currentlyLoadedPhotoPath ?? selectedPhoto?.filePath else { return }
        if let startEdits = scrubStartEdits, scrubPhotoPath == path, startEdits != currentEdits {
            _ = darkroomSession.recordDiscreteEdit(label: actionName, before: startEdits, after: currentEdits)
            darkroomHistoryRevision += 1
        }
        scrubStartEdits = nil
        scrubPhotoPath = nil
        cachedHasCustomEdits = nil
        saveCurrentEdits()
        if canvasMode == .detail && isHistogramVisible {
            scheduleHistogramUpdate()
        }
    }

    public func copyEdits() {
        darkroomSession.setEdits(edits: currentEdits)
        darkroomSession.copyRecipe()
        darkroomHistoryRevision += 1
    }

    public var canPasteEdits: Bool {
        _ = darkroomHistoryRevision
        return darkroomSession.hasCopiedRecipe() && selectedPhoto != nil
    }

    public func pasteEdits() {
        guard selectedPhoto != nil else { return }
        darkroomSession.setEdits(edits: currentEdits)
        guard let next = darkroomSession.pasteRecipe(includeGeometry: false) else { return }
        applyEdits(next)
        darkroomHistoryRevision += 1
        saveCurrentEdits()
        if canvasMode == .detail && isHistogramVisible {
            scheduleHistogramUpdate()
        }
    }

    public func registerDiscreteEdit(title: String, before: EditSettings) {
        guard (currentlyLoadedPhotoPath ?? selectedPhoto?.filePath) != nil else { return }
        let after = currentEdits
        if before != after {
            _ = darkroomSession.recordDiscreteEdit(label: title, before: before, after: after)
            darkroomHistoryRevision += 1
        }
        saveCurrentEdits()
    }

    public func undo() {
        let mode: ShortcutAppMode = canvasMode == .detail ? .detail : .grid
        switch resolveUndoStackTarget(
            mode: mode,
            canDarkroom: darkroomSession.canUndo(),
            canCatalog: librarySession.canUndoCatalog()
        ) {
        case .darkroom:
            if let next = darkroomSession.undo() {
                applyEdits(next)
                darkroomHistoryRevision += 1
                saveCurrentEdits()
            }
        case .catalog:
            if let outcome = librarySession.undoCatalog() {
                applyCatalogUndoOutcome(outcome)
            }
        case .none:
            break
        }
    }

    public func redo() {
        let mode: ShortcutAppMode = canvasMode == .detail ? .detail : .grid
        switch resolveUndoStackTarget(
            mode: mode,
            canDarkroom: darkroomSession.canRedo(),
            canCatalog: librarySession.canRedoCatalog()
        ) {
        case .darkroom:
            if let next = darkroomSession.redo() {
                applyEdits(next)
                darkroomHistoryRevision += 1
                saveCurrentEdits()
            }
        case .catalog:
            if let outcome = librarySession.redoCatalog() {
                applyCatalogUndoOutcome(outcome)
            }
        case .none:
            break
        }
    }

    public func jumpToHistoryIndex(_ targetUndoLen: Int) {
        guard canvasMode == .detail else { return }
        if let next = darkroomSession.jumpToHistoryIndex(targetUndoLen: UInt32(max(0, targetUndoLen))) {
            applyEdits(next)
            darkroomHistoryRevision += 1
            saveCurrentEdits()
        }
    }

    public func jumpToCatalogHistoryIndex(_ targetUndoLen: Int) {
        let currentLen = librarySession.catalogUndoLabels().count
        var didMutate = false
        if targetUndoLen < currentLen {
            for _ in 0..<(currentLen - targetUndoLen) {
                if let outcome = librarySession.undoCatalog() {
                    applyCatalogUndoOutcome(outcome, refreshSmartAlbums: false, bumpHistoryRevision: false)
                    didMutate = true
                }
            }
        } else if targetUndoLen > currentLen {
            for _ in 0..<(targetUndoLen - currentLen) {
                if let outcome = librarySession.redoCatalog() {
                    applyCatalogUndoOutcome(outcome, refreshSmartAlbums: false, bumpHistoryRevision: false)
                    didMutate = true
                }
            }
        }
        if didMutate {
            refreshSmartAlbumsIfPresent()
            libraryHistoryRevision += 1
        }
    }
}
