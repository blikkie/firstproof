import Foundation
import SwiftUI
import AppKit
import CoreGraphics
import FirstProofBridge

extension AppViewModel {
    // MARK: - Current Edits Snapshot
    public var currentEdits: EditSettings {
        edits
    }
}

extension EditSettings {
    public static var defaultIdentity: EditSettings {
        defaultEditSettings()
    }

    internal func affectsHistogram(comparedTo other: EditSettings) -> Bool {
        exposure != other.exposure
            || contrast != other.contrast
            || highlights != other.highlights
            || shadows != other.shadows
            || whites != other.whites
            || blacks != other.blacks
            || cropAngle != other.cropAngle
            || cropLeft != other.cropLeft
            || cropTop != other.cropTop
            || cropRight != other.cropRight
            || cropBottom != other.cropBottom
            || lensCorrectionEnabled != other.lensCorrectionEnabled
            || tcaCorrectionEnabled != other.tcaCorrectionEnabled
            || vignettingCorrectionEnabled != other.vignettingCorrectionEnabled
    }
}

extension AppViewModel {
    public func applyEdits(_ incoming: EditSettings) {
        var normalized = incoming
        if normalized.emulsionArchetype == .cambridgeDiffusion100
            && (normalized.emulsionFormat == .super8 || normalized.emulsionFormat == .format16mm) {
            normalized.emulsionFormat = .format35mm
        }
        self.edits = normalized
        self.cachedHasCustomEdits = nil
    }
    
    public func saveCurrentEdits() {
        guard let path = currentlyLoadedPhotoPath ?? selectedPhoto?.filePath else { return }
        let editsSnapshot = currentEdits
        
        // Real-time sub-millisecond GPU thumbnail capture for active viewport
        if let snapshot = captureThumbnailSnapshot?() {
            ThumbnailCache.shared.saveEditedThumbnail(snapshot, for: path, edits: editsSnapshot)
        }
        
        syncXmp(for: path, rating: nil, status: nil, edits: editsSnapshot)
    }
    
    public var hasCustomEdits: Bool {
        if hasActiveSliderScrub, let cached = cachedHasCustomEdits {
            return cached
        }
        let result = editsHasModifications(
            edits: currentEdits,
            asShotTemp: asShotTemperature,
            asShotTint: asShotTint,
            exifRotation: defaultExifRotation
        )
        cachedHasCustomEdits = result
        return result
    }
    
    // MARK: - Undo/Redo & Coalesced Scrubbing
    public var hasActiveSliderScrub: Bool {
        undoHistory.scrubStartEdits != nil
    }
    
    public func beginSliderScrub() {
        guard let path = currentlyLoadedPhotoPath ?? selectedPhoto?.filePath else { return }
        undoHistory.beginScrub(photoPath: path, currentEdits: currentEdits)
    }
    
    public func cancelSliderScrub() {
        cachedHasCustomEdits = nil
        guard (currentlyLoadedPhotoPath ?? selectedPhoto?.filePath) != nil,
              let startEdits = undoHistory.scrubStartEdits else {
            undoHistory.cancelScrub()
            return
        }
        undoHistory.cancelScrub()
        applyEdits(startEdits)
    }
    
    public func endSliderScrub(actionName: String) {
        guard let path = currentlyLoadedPhotoPath ?? selectedPhoto?.filePath else { return }
        undoHistory.endScrub(photoPath: path, currentEdits: currentEdits, title: actionName)
        cachedHasCustomEdits = nil
        saveCurrentEdits()
        if canvasMode == .detail && isHistogramVisible {
            scheduleHistogramUpdate()
        }
    }
    
    public func handleSliderEditing(_ isEditing: Bool, slider: EditSliderType) {
        if isEditing {
            beginSliderScrub()
        } else {
            let title: String
            switch slider {
            case .exposure:
                title = "Exposure (\(String(format: "%.2f EV", edits.exposure)))"
            case .contrast:
                title = "Contrast (\(edits.contrast >= 0 ? "+" : "")\(Int(edits.contrast)))"
            case .highlights:
                title = "Highlights (\(edits.highlights >= 0 ? "+" : "")\(Int(edits.highlights)))"
            case .shadows:
                title = "Shadows (\(edits.shadows >= 0 ? "+" : "")\(Int(edits.shadows)))"
            case .whites:
                title = "Whites (\(edits.whites >= 0 ? "+" : "")\(Int(edits.whites)))"
            case .blacks:
                title = "Blacks (\(edits.blacks >= 0 ? "+" : "")\(Int(edits.blacks)))"
            case .vibrance:
                title = "Vibrance (\(edits.vibrance >= 0 ? "+" : "")\(Int(edits.vibrance)))"
            case .saturation:
                title = "Saturation (\(edits.saturation >= 0 ? "+" : "")\(Int(edits.saturation)))"
            case .deepBlue:
                title = "Deep Blue (\(edits.deepBlue >= 0 ? "+" : "")\(Int(edits.deepBlue)))"
            case .foliage:
                title = "Foliage (\(edits.foliage >= 0 ? "+" : "")\(Int(edits.foliage)))"
            case .temperature:
                title = "Temperature (\(Int(edits.temperature)) K)"
            case .tint:
                title = "Tint (\(edits.tint >= 0 ? "+" : "")\(Int(edits.tint)))"
            case .straighten:
                title = "Straighten (\(String(format: "%.1f°", straightenAngle)))"
            case .perspectiveVertical:
                title = "Perspective V (\(Int(edits.perspectiveVertical)))"
            case .perspectiveHorizontal:
                title = "Perspective H (\(Int(edits.perspectiveHorizontal)))"
            case .sharpeningAmount:
                title = "Sharpening (\(Int(edits.sharpeningAmount)))"
            case .sharpeningRadius:
                title = "Sharpening Radius (\(String(format: "%.1f px", edits.sharpeningRadius)))"
            case .sharpeningMasking:
                title = "Sharpening Masking (\(Int(edits.sharpeningMasking)))"
            case .noiseReduction:
                title = "Noise Reduction (\(Int(edits.noiseReduction)))"
            case .grainScale:
                title = "Grain Scale (\(String(format: "%.1fx", edits.grainScale)))"
            case .grainSize:
                title = "Grain Size (\(String(format: "%.2fx", edits.grainSize)))"
            case .grainAmount:
                title = "Grain Amount (\(String(format: "%.2fx", edits.grainAmount)))"
            case .lutIntensity:
                title = "LUT Intensity (\(Int(edits.lutIntensity * 100))%)"
            case .splitToningShadowHue:
                title = "Shadow Hue (\(Int(edits.splitToningShadowHue))°)"
            case .splitToningShadowSat:
                title = "Shadow Saturation (\(Int(edits.splitToningShadowSat)))"
            case .splitToningHighlightHue:
                title = "Highlight Hue (\(Int(edits.splitToningHighlightHue))°)"
            case .splitToningHighlightSat:
                title = "Highlight Saturation (\(Int(edits.splitToningHighlightSat)))"
            case .splitToningBalance:
                title = "Split Balance (\(edits.splitToningBalance >= 0 ? "+" : "")\(Int(edits.splitToningBalance)))"
            case .printPaperGrade:
                title = "Paper Grade (\(String(format: "%+.1f", edits.printPaperGrade)))"
            case .printProcessDepth:
                title = "Process Depth (\(Int(edits.printProcessDepth))%)"
            case .defringeAmount:
                title = "Defringe (\(Int(edits.defringeAmount)))"
            case .emulsionExposure:
                title = "Push / Pull EV (\(edits.emulsionExposure >= 0 ? "+" : "")\(String(format: "%.2f", edits.emulsionExposure)) EV)"
            }
            endSliderScrub(actionName: title)
        }
    }
    
    public func registerDiscreteEdit(title: String, before: EditSettings) {
        guard let path = currentlyLoadedPhotoPath ?? selectedPhoto?.filePath else { return }
        let after = currentEdits
        if before != after {
            undoHistory.registerEdit(title: title, photoPath: path, before: before, after: after)
        }
        saveCurrentEdits()
    }
    
    public func undo() {
        let activePath = currentlyLoadedPhotoPath ?? selectedPhoto?.filePath
        guard let entry = undoHistory.popUndo(isDetailMode: canvasMode == .detail, activePhotoPath: activePath) else { return }
        executeUndoPayload(entry.payload, isUndo: true, primaryPath: entry.primaryPhotoPath)
    }
    
    public func redo() {
        let activePath = currentlyLoadedPhotoPath ?? selectedPhoto?.filePath
        guard let entry = undoHistory.popRedo(isDetailMode: canvasMode == .detail, activePhotoPath: activePath) else { return }
        executeUndoPayload(entry.payload, isUndo: false, primaryPath: entry.primaryPhotoPath)
    }
    
    public func jumpToHistoryStep(_ targetEntry: UndoEntry) {
        let isDetail = (canvasMode == .detail)
        let activePath = currentlyLoadedPhotoPath ?? selectedPhoto?.filePath
        let uStack = undoHistory.undoStack(for: isDetail ? activePath : nil)
        let rStack = undoHistory.redoStack(for: isDetail ? activePath : nil)
        
        if let targetIdx = uStack.firstIndex(where: { $0.id == targetEntry.id }) {
            let stepsToUndo = uStack.count - 1 - targetIdx
            for _ in 0..<stepsToUndo {
                undo()
            }
        } else if let targetIdx = rStack.firstIndex(where: { $0.id == targetEntry.id }) {
            let stepsToRedo = rStack.count - targetIdx
            for _ in 0..<stepsToRedo {
                redo()
            }
        }
    }
    
    private func executeUndoPayload(_ payload: UndoActionPayload, isUndo: Bool, primaryPath: String) {
        if canvasMode == .grid {
            if let currentPath = currentlyLoadedPhotoPath ?? selectedPhoto?.filePath, currentPath != primaryPath {
                if let matching = photos.first(where: { $0.filePath == primaryPath }) {
                    selectPhoto(matching)
                }
            }
        }
        
        switch payload {
        case .edits(let before, let after):
            let targetEdits = isUndo ? before : after
            applyEdits(targetEdits)
            saveCurrentEdits()
            
        case .rating(let targets):
            guard let db = db else { return }
            var ratingByPath: [String: Int32?] = [:]
            for target in targets {
                let targetRating = isUndo ? target.oldRating : target.newRating
                _ = db.updateRatingStatusBatch(filePaths: [target.path], rating: targetRating, updateRating: true, status: nil)
                ratingByPath[target.path] = targetRating
                if selectedPhoto?.filePath == target.path {
                    selectedPhoto?.rating = targetRating
                }
                syncXmp(for: target.path, rating: targetRating, status: nil, edits: nil)
            }
            updatePhotosInPlace { record in
                if let next = ratingByPath[record.filePath] {
                    record.rating = next
                }
            }
            refreshSmartAlbumsIfPresent()
            
        case .status(let targets):
            guard let db = db else { return }
            var statusByPath: [String: String] = [:]
            for target in targets {
                let targetStatus = isUndo ? target.oldStatus : target.newStatus
                _ = db.updateRatingStatusBatch(filePaths: [target.path], rating: nil, updateRating: false, status: targetStatus)
                statusByPath[target.path] = targetStatus
                if selectedPhoto?.filePath == target.path {
                    selectedPhoto?.status = targetStatus
                }
                syncXmp(for: target.path, rating: nil, status: targetStatus, edits: nil)
            }
            updatePhotosInPlace { record in
                if let next = statusByPath[record.filePath] {
                    record.status = next
                }
            }
            refreshSmartAlbumsIfPresent()
        }
    }
    
    // MARK: - Crop & Composition Controls
    
    /// Transient snapshot capturing pre-crop darkroom state so users can cancel via Escape.
    public struct CropSessionSnapshot {
        public let edits: EditSettings
        public let preset: CropAspectRatioPreset
        public let photoPath: String?
        public let undoStack: [UndoEntry]
        public let redoStack: [UndoEntry]
        
        public init(
            edits: EditSettings,
            preset: CropAspectRatioPreset,
            photoPath: String?,
            undoStack: [UndoEntry],
            redoStack: [UndoEntry]
        ) {
            self.edits = edits
            self.preset = preset
            self.photoPath = photoPath
            self.undoStack = undoStack
            self.redoStack = redoStack
        }
    }
    public func enterCropMode() {
        guard !isCropToolActive else { return }
        let currentPhotoPath = selectedPhoto?.filePath
        let currentUndoStack = undoHistory.undoStack(for: currentPhotoPath)
        let currentRedoStack = undoHistory.redoStack(for: currentPhotoPath)
        
        cropSessionSnapshot = CropSessionSnapshot(
            edits: currentEdits,
            preset: cropAspectRatioPreset,
            photoPath: currentPhotoPath,
            undoStack: currentUndoStack,
            redoStack: currentRedoStack
        )
        isCropToolActive = true
    }
    
    public func commitCrop() {
        guard isCropToolActive else { return }
        if undoHistory.scrubStartEdits != nil {
            endSliderScrub(actionName: "Crop Box")
        }
        isCropToolActive = false
        cropSessionSnapshot = nil
        saveCurrentEdits()
    }
    
    public func cancelCrop() {
        guard isCropToolActive else { return }
        
        // Discard any active gesture scrub without recording undo
        undoHistory.scrubStartEdits = nil
        undoHistory.scrubPhotoPath = nil
        
        if let snapshot = cropSessionSnapshot {
            applyEdits(snapshot.edits)
            cropAspectRatioPreset = snapshot.preset
            if let path = snapshot.photoPath {
                undoHistory.restorePhotoHistory(
                    for: path,
                    undoStack: snapshot.undoStack,
                    redoStack: snapshot.redoStack
                )
            }
            cropSessionSnapshot = nil
        }
        
        isCropToolActive = false
        saveCurrentEdits()
    }
    
    public func toggleCropTool() {
        if isCropToolActive {
            commitCrop()
        } else {
            enterCropMode()
        }
    }
    
    public func setCropAspectRatioPreset(_ preset: CropAspectRatioPreset) {
        let before = currentEdits
        self.cropAspectRatioPreset = preset
        guard preset != .freeform else { return }
        
        let isOrthogonal = (rotationDegrees == 90 || rotationDegrees == 270)
        let dims = currentImageDimensions
        let origW: CGFloat = isOrthogonal ? dims.height : dims.width
        let origH: CGFloat = isOrthogonal ? dims.width : dims.height
        let originalAspect: CGFloat = origW / max(origH, 1.0)
        
        let currentW: CGFloat = CGFloat(edits.cropRight - edits.cropLeft)
        let currentH: CGFloat = CGFloat(edits.cropBottom - edits.cropTop)
        let center = CGPoint(x: CGFloat(edits.cropLeft + edits.cropRight) / 2.0, y: CGFloat(edits.cropTop + edits.cropBottom) / 2.0)
        
        let currentPhotoAspect: CGFloat = (currentW / max(currentH, 0.001)) * originalAspect
        let isPortrait = (currentW >= 0.99 && currentH >= 0.99) ? (origW < origH) : (currentPhotoAspect < 1.0)
        
        guard let targetRatio = calculateTargetCropRatio(
            preset: preset,
            imageAspect: Float(originalAspect),
            isPortrait: isPortrait
        ) else { return }
        let targetAspect = CGFloat(targetRatio)
        
        let rCurr: CGFloat = currentPhotoAspect / originalAspect
        let maxWCurr: CGFloat = (rCurr >= 1.0) ? 1.0 : rCurr
        let maxHCurr: CGFloat = (rCurr >= 1.0) ? (1.0 / max(rCurr, 0.001)) : 1.0
        let rawScale: CGFloat = min(currentW / max(maxWCurr, 0.001), currentH / max(maxHCurr, 0.001), 1.0)
        let scale: CGFloat = (rawScale > 0.995) ? 1.0 : rawScale
        
        let box = fitCropBox(center: center, scale: scale, targetAspect: targetAspect, originalAspect: originalAspect)
        self.cropLeft = box.left
        self.cropTop = box.top
        self.cropRight = box.right
        self.cropBottom = box.bottom
        registerDiscreteEdit(title: "Aspect Ratio (\(preset.rawValue))", before: before)
        notifyThumbnailChanged()
    }
    
    public func flipCropOrientation() {
        let before = currentEdits
        let currentW: CGFloat = CGFloat(edits.cropRight - edits.cropLeft)
        let currentH: CGFloat = CGFloat(edits.cropBottom - edits.cropTop)
        let center = CGPoint(x: CGFloat(edits.cropLeft + edits.cropRight) / 2.0, y: CGFloat(edits.cropTop + edits.cropBottom) / 2.0)
        
        let isOrthogonal = (rotationDegrees == 90 || rotationDegrees == 270)
        let dims = currentImageDimensions
        let origW: CGFloat = isOrthogonal ? dims.height : dims.width
        let origH: CGFloat = isOrthogonal ? dims.width : dims.height
        let originalAspect: CGFloat = origW / max(origH, 1.0)
        
        let currentPhotoAspect: CGFloat = (currentW / max(currentH, 0.001)) * originalAspect
        let rCurr: CGFloat = currentPhotoAspect / originalAspect
        let maxWCurr: CGFloat = (rCurr >= 1.0) ? 1.0 : rCurr
        let maxHCurr: CGFloat = (rCurr >= 1.0) ? (1.0 / max(rCurr, 0.001)) : 1.0
        let rawScale: CGFloat = min(currentW / max(maxWCurr, 0.001), currentH / max(maxHCurr, 0.001), 1.0)
        let scale: CGFloat = (rawScale > 0.995) ? 1.0 : rawScale
        
        let targetPhotoAspect: CGFloat = 1.0 / max(currentPhotoAspect, 0.001)
        let box = fitCropBox(center: center, scale: scale, targetAspect: targetPhotoAspect, originalAspect: originalAspect)
        self.cropLeft = box.left
        self.cropTop = box.top
        self.cropRight = box.right
        self.cropBottom = box.bottom
        registerDiscreteEdit(title: "Flip Aspect Ratio", before: before)
        notifyThumbnailChanged()
    }
    
    private func fitCropBox(
        center: CGPoint,
        scale: CGFloat,
        targetAspect: CGFloat,
        originalAspect: CGFloat
    ) -> (left: Float, top: Float, right: Float, bottom: Float) {
        let rTarget: CGFloat = targetAspect / originalAspect
        let maxWTarget: CGFloat = (rTarget >= 1.0) ? 1.0 : rTarget
        let maxHTarget: CGFloat = (rTarget >= 1.0) ? (1.0 / max(rTarget, 0.001)) : 1.0
        
        let newW: CGFloat = min(scale * maxWTarget, 1.0)
        let newH: CGFloat = min(scale * maxHTarget, 1.0)
        
        let newLeft = max(center.x - newW / 2.0, 0.0)
        let newRight = min(newLeft + newW, 1.0)
        let finalLeft = max(newRight - newW, 0.0)
        
        let newTop = max(center.y - newH / 2.0, 0.0)
        let newBottom = min(newTop + newH, 1.0)
        let finalTop = max(newBottom - newH, 0.0)
        
        return (Float(finalLeft), Float(finalTop), Float(newRight), Float(newBottom))
    }
    
    public func resetCrop() {
        let before = currentEdits
        edits.cropLeft = 0.0
        edits.cropTop = 0.0
        edits.cropRight = 1.0
        edits.cropBottom = 1.0
        cropAspectRatioPreset = .original
        registerDiscreteEdit(title: "Reset Crop", before: before)
        notifyThumbnailChanged()
    }
    
    public func resetGeometry() {
        let before = currentEdits
        edits.cropLeft = 0.0
        edits.cropTop = 0.0
        edits.cropRight = 1.0
        edits.cropBottom = 1.0
        straightenAngle = 0.0
        edits.perspectiveVertical = 0.0
        edits.perspectiveHorizontal = 0.0
        edits.cropConstrain = true
        cropAspectRatioPreset = .original
        registerDiscreteEdit(title: "Reset Geometry", before: before)
        notifyThumbnailChanged()
    }
    
    public func rotateClockwise() {
        let before = currentEdits
        rotationDegrees = (rotationDegrees + 90) % 360
        registerDiscreteEdit(title: "Rotate 90° Clockwise", before: before)
        notifyThumbnailChanged()
    }
    
    public func rotateCounterClockwise() {
        let before = currentEdits
        rotationDegrees = (rotationDegrees + 270) % 360
        registerDiscreteEdit(title: "Rotate 90° Counter-Clockwise", before: before)
        notifyThumbnailChanged()
    }
    
    public func toggleFlipHorizontal() {
        let before = currentEdits
        edits.flipHorizontal.toggle()
        registerDiscreteEdit(title: "Flip Horizontal", before: before)
        notifyThumbnailChanged()
    }
    
    public func toggleFlipVertical() {
        let before = currentEdits
        edits.flipVertical.toggle()
        registerDiscreteEdit(title: "Flip Vertical", before: before)
        notifyThumbnailChanged()
    }
    
    public func notifyThumbnailChanged() {
        saveCurrentEdits()
    }
    
    public var allLutTitles: [String] {
        var titles = availableLutTitles
        for lut in availableGlobalLuts {
            if !titles.contains(lut.title) {
                titles.append(lut.title)
            }
        }
        for custom in customLuts {
            if !titles.contains(custom.title) {
                titles.append(custom.title)
            }
        }
        return titles
    }
    
    public func resolveLutRecord(for title: String?) -> CubeLutRecord? {
        guard let title = title, !title.isEmpty else { return nil }
        if let custom = customLuts.first(where: { $0.title == title }) {
            return custom
        }
        if let resolved = resolveCubeLut(nameOrPath: title) {
            self.customLuts.append(resolved)
            return resolved
        }
        return getBuiltinCubeLut(title: title, size: 33)
    }
    
    // MARK: - Auto Development Adjustments
    public func applyAutoAdjustments() {
        guard let photo = selectedPhoto else { return }
        let before = currentEdits
        
        // 1. Fast-path: Calculate from already decoded half-float preview buffer
        if let rawRecord = rawPreviewRecord {
            if let adj = computeAutoAdjustmentsFromBuffer(width: rawRecord.width, height: rawRecord.height, data: rawRecord.data) {
                withAnimation(.easeInOut(duration: 0.15)) {
                    self.exposure = adj.exposure
                    self.contrast = adj.contrast
                    self.highlights = adj.highlights
                    self.shadows = adj.shadows
                }
                registerDiscreteEdit(title: "Auto Tone", before: before)
                return
            }
        }
        
        // 2. Background path: Decode from file
        let path = photo.filePath
        Task { [weak self] in
            let adj = await Task.detached(priority: .userInitiated) {
                computeAutoAdjustments(path: path)
            }.value
            guard let self = self, self.selectedPhoto?.filePath == path, let adj = adj else { return }
            withAnimation(.easeInOut(duration: 0.15)) {
                self.exposure = adj.exposure
                self.contrast = adj.contrast
                self.highlights = adj.highlights
                self.shadows = adj.shadows
            }
            self.registerDiscreteEdit(title: "Auto Tone", before: before)
        }
    }
    
    // MARK: - Auto White Balance & Presets
    public func applyAutoWhiteBalance() {
        guard let photo = selectedPhoto else { return }
        let before = currentEdits
        
        // 1. Fast-path: Calculate from already decoded half-float preview buffer
        if let rawRecord = rawPreviewRecord {
            if let wb = computeAutoWhiteBalanceFromBuffer(width: rawRecord.width, height: rawRecord.height, data: rawRecord.data) {
                withAnimation(.easeInOut(duration: 0.15)) {
                    self.temperature = wb.temperature
                    self.tint = wb.tint
                }
                registerDiscreteEdit(title: "Auto White Balance", before: before)
                return
            }
        }
        
        // 2. Background path: Decode from file
        let path = photo.filePath
        Task { [weak self] in
            let wb = await Task.detached(priority: .userInitiated) {
                computeAutoWhiteBalance(path: path)
            }.value
            guard let self = self, self.selectedPhoto?.filePath == path, let wb = wb else { return }
            withAnimation(.easeInOut(duration: 0.15)) {
                self.temperature = wb.temperature
                self.tint = wb.tint
            }
            self.registerDiscreteEdit(title: "Auto White Balance", before: before)
        }
    }
    
    public func applyWhiteBalancePreset(_ preset: WhiteBalancePreset) {
        let before = currentEdits
        if preset == .asShot {
            withAnimation(.easeInOut(duration: 0.15)) {
                self.temperature = self.asShotTemperature
                self.tint = self.asShotTint
            }
            registerDiscreteEdit(title: "White Balance: As Shot", before: before)
        } else if preset == .auto {
            applyAutoWhiteBalance()
        } else if let values = getWhiteBalancePresetValues(preset: preset) {
            withAnimation(.easeInOut(duration: 0.15)) {
                self.temperature = Float(values.temperature)
                self.tint = Float(values.tint)
            }
            registerDiscreteEdit(title: "White Balance: \(preset.displayName)", before: before)
        }
    }
    
    // MARK: - Slider Reset Helpers
    public func resetSlider(_ type: EditSliderType) {
        let before = currentEdits
        switch type {
        case .exposure:
            edits.exposure = 0.0
        case .contrast:
            edits.contrast = 0.0
        case .highlights:
            edits.highlights = 0.0
        case .shadows:
            edits.shadows = 0.0
        case .whites:
            edits.whites = 0.0
        case .blacks:
            edits.blacks = 0.0
        case .vibrance:
            edits.vibrance = 0.0
        case .saturation:
            edits.saturation = 0.0
        case .deepBlue:
            edits.deepBlue = 0.0
        case .foliage:
            edits.foliage = 0.0
        case .sharpeningAmount:
            edits.sharpeningAmount = defaultSharpeningAmount
        case .sharpeningRadius:
            edits.sharpeningRadius = defaultSharpeningRadius
        case .sharpeningMasking:
            edits.sharpeningMasking = defaultSharpeningMasking
        case .noiseReduction:
            edits.noiseReduction = defaultNoiseReduction
        case .grainScale:
            edits.grainScale = defaultGrainScale
        case .grainSize:
            edits.grainSize = edits.emulsionArchetype != .none ? edits.emulsionArchetype.calibratedGrainDefaults.size : defaultGrainSize
        case .grainAmount:
            edits.grainAmount = edits.emulsionArchetype != .none ? edits.emulsionArchetype.calibratedGrainDefaults.amount : defaultGrainAmount
        case .temperature:
            edits.temperature = asShotTemperature
        case .tint:
            edits.tint = asShotTint
        case .straighten:
            straightenAngle = 0.0
        case .perspectiveVertical:
            edits.perspectiveVertical = 0.0
        case .perspectiveHorizontal:
            edits.perspectiveHorizontal = 0.0
        case .lutIntensity:
            edits.lutIntensity = defaultLookLutIntensity
        case .splitToningShadowHue, .splitToningShadowSat:
            edits.splitToningShadowHue = 215.0
            edits.splitToningShadowSat = 0.0
            selectedSplitToningPresetId = nil
        case .splitToningHighlightHue, .splitToningHighlightSat:
            edits.splitToningHighlightHue = 45.0
            edits.splitToningHighlightSat = 0.0
            selectedSplitToningPresetId = nil
        case .splitToningBalance:
            edits.splitToningBalance = 0.0
            selectedSplitToningPresetId = nil
        case .printPaperGrade:
            edits.printPaperGrade = 0.0
        case .printProcessDepth:
            edits.printProcessDepth = 100.0
        case .defringeAmount:
            edits.defringeAmount = 0.0
        case .emulsionExposure:
            edits.emulsionExposure = 0.0
        }
        registerDiscreteEdit(title: "Reset \(type.displayName)", before: before)
    }
    
    public func resetSplitToningShadows() {
        let before = currentEdits
        edits.splitToningShadowHue = 215.0
        edits.splitToningShadowSat = 0.0
        selectedSplitToningPresetId = nil
        registerDiscreteEdit(title: "Reset Shadow Tone", before: before)
    }
    
    public func resetSplitToningHighlights() {
        let before = currentEdits
        edits.splitToningHighlightHue = 45.0
        edits.splitToningHighlightSat = 0.0
        selectedSplitToningPresetId = nil
        registerDiscreteEdit(title: "Reset Highlight Tone", before: before)
    }
    
    public func applySplitToningPreset(_ preset: SplitToningPreset?) {
        let before = currentEdits
        guard let p = preset else {
            selectedSplitToningPresetId = nil
            edits.splitToningShadowSat = 0.0
            edits.splitToningHighlightSat = 0.0
            edits.splitToningBalance = 0.0
            registerDiscreteEdit(title: "Split Toning (Off)", before: before)
            return
        }
        selectedSplitToningPresetId = p.id
        edits.splitToningShadowHue = p.shadowHue
        edits.splitToningShadowSat = p.shadowSat
        edits.splitToningHighlightHue = p.highlightHue
        edits.splitToningHighlightSat = p.highlightSat
        edits.splitToningBalance = p.balance
        registerDiscreteEdit(title: "Split Toning: \(p.name)", before: before)
    }
    
    public func resetAllSliders() {
        let before = currentEdits
        var reset = defaultEditSettings()
        reset.temperature = asShotTemperature
        reset.tint = asShotTint
        reset.rotation = Int32(defaultExifRotation)
        reset.flipHorizontal = defaultExifFlipH
        reset.flipVertical = defaultExifFlipV
        preferences.applyDefaultDevelopPreferences(to: &reset)
        if let defaultLut = defaultLookLutName, !defaultLut.isEmpty {
            reset.lutName = defaultLut
        } else {
            reset.lutName = nil
        }
        reset.lutIntensity = defaultLookLutIntensity

        isCropToolActive = false
        cropSessionSnapshot = nil
        cropAspectRatioPreset = .original
        selectedSplitToningPresetId = nil
        applyEdits(reset)
        cachedHasCustomEdits = false
        registerDiscreteEdit(title: "Reset All Edits", before: before)
        notifyThumbnailChanged()
    }
    
    // MARK: - White Balance Eyedropper Sampling
    public func applyEyedropperSample(atNormalizedUV uv: CGPoint) {
        let before = currentEdits
        if let rawRecord = rawPreviewRecord, rawRecord.width > 0, rawRecord.height > 0 {
            let width = Int(rawRecord.width)
            let height = Int(rawRecord.height)
            let cx = min(max(Int(uv.x * CGFloat(width)), 0), width - 1)
            let cy = min(max(Int(uv.y * CGFloat(height)), 0), height - 1)
            
            var sumR: Float = 0.0
            var sumG: Float = 0.0
            var sumB: Float = 0.0
            var count: Float = 0.0
            
            rawRecord.data.withUnsafeBytes { rawBuffer in
                guard let basePtr = rawBuffer.baseAddress else { return }
                for dy in -1...1 {
                    let y = min(max(cy + dy, 0), height - 1)
                    for dx in -1...1 {
                        let x = min(max(cx + dx, 0), width - 1)
                        let offset = (y * width + x) * 8
                        let r16 = basePtr.load(fromByteOffset: offset, as: UInt16.self)
                        let g16 = basePtr.load(fromByteOffset: offset + 2, as: UInt16.self)
                        let b16 = basePtr.load(fromByteOffset: offset + 4, as: UInt16.self)
                        sumR += Float(Float16(bitPattern: r16))
                        sumG += Float(Float16(bitPattern: g16))
                        sumB += Float(Float16(bitPattern: b16))
                        count += 1.0
                    }
                }
            }
            
            if count > 0 {
                let wb = calculateWhiteBalanceFromSample(r: sumR / count, g: sumG / count, b: sumB / count)
                withAnimation(.easeInOut(duration: 0.15)) {
                    self.temperature = wb.temperature
                    self.tint = wb.tint
                }
                registerDiscreteEdit(title: "White Balance Pick", before: before)
            }
        } else if let preview = previewImage, let cgImage = preview.cgImage(forProposedRect: nil, context: nil, hints: nil) {
            let width = cgImage.width
            let height = cgImage.height
            guard width > 0, height > 0 else { return }
            let cx = min(max(Int(uv.x * CGFloat(width)), 0), width - 1)
            let cy = min(max(Int(uv.y * CGFloat(height)), 0), height - 1)
            
            guard let colorSpace = CGColorSpace(name: CGColorSpace.sRGB) else { return }
            var pixel = [UInt8](repeating: 0, count: 4)
            guard let context = CGContext(
                data: &pixel,
                width: 1,
                height: 1,
                bitsPerComponent: 8,
                bytesPerRow: 4,
                space: colorSpace,
                bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue
            ) else { return }
            
            context.draw(cgImage, in: CGRect(x: -cx, y: -(height - 1 - cy), width: width, height: height))
            
            let srgbToLinear: (Float) -> Float = { c in
                let cf = min(max(c, 0.0), 1.0)
                return cf <= 0.04045 ? (cf / 12.92) : pow((cf + 0.055) / 1.055, 2.4)
            }
            
            let linR = srgbToLinear(Float(pixel[0]) / 255.0)
            let linG = srgbToLinear(Float(pixel[1]) / 255.0)
            let linB = srgbToLinear(Float(pixel[2]) / 255.0)
            
            let wb = calculateWhiteBalanceFromSample(r: linR, g: linG, b: linB)
            withAnimation(.easeInOut(duration: 0.15)) {
                self.temperature = wb.temperature
                self.tint = wb.tint
            }
            registerDiscreteEdit(title: "White Balance Pick", before: before)
        }
    }
    
    // MARK: - Custom 3D LUT Import
    public func importCustomLut(from sourceUrl: URL? = nil) {
        let url: URL
        if let sourceUrl = sourceUrl {
            url = sourceUrl
        } else {
            let panel = NSOpenPanel()
            panel.allowedContentTypes = [.init(filenameExtension: "cube")].compactMap { $0 }
            panel.allowsMultipleSelection = false
            panel.canChooseDirectories = false
            panel.canChooseFiles = true
            panel.title = "Import 3D LUT (.cube)"
            
            guard panel.runModal() == .OK, let selectedUrl = panel.url else { return }
            url = selectedUrl
        }
        
        do {
            let record = try importGlobalLut(sourcePath: url.path)
            refreshGlobalLuts()
            if let customLut = resolveCubeLut(nameOrPath: record.filePath) {
                if !self.customLuts.contains(where: { $0.title == customLut.title }) {
                    self.customLuts.append(customLut)
                }
                let before = currentEdits
                self.selectedLutName = customLut.title
                self.lutIntensity = defaultLookLutIntensity
                registerDiscreteEdit(title: "3D LUT: \(customLut.title)", before: before)
                notifyThumbnailChanged()
            }
        } catch {
            print("Failed to import 3D LUT: \(error)")
        }
    }
    
    public func setSelectedLutName(_ name: String?) {
        guard self.selectedLutName != name else { return }
        let before = currentEdits
        let wasBypassed = self.selectedLutName == nil
        self.selectedLutName = name
        if wasBypassed && name != nil {
            if self.lutIntensity == 1.0 || self.lutIntensity == 0.0 {
                self.lutIntensity = defaultLookLutIntensity
            }
        }
        let title = name != nil ? "LUT: \(name!)" : "LUT: None"
        registerDiscreteEdit(title: title, before: before)
        notifyThumbnailChanged()
    }
    
    public func toggleCropConstrain() {
        let before = currentEdits
        edits.cropConstrain.toggle()
        registerDiscreteEdit(title: edits.cropConstrain ? "Enable Constrain Crop" : "Disable Constrain Crop", before: before)
    }
    
    public func toggleLensCorrection() {
        let before = currentEdits
        edits.lensCorrectionEnabled.toggle()
        registerDiscreteEdit(title: edits.lensCorrectionEnabled ? "Enable Distortion Correction" : "Disable Distortion Correction", before: before)
        notifyThumbnailChanged()
    }
    
    public func toggleTcaCorrection() {
        let before = currentEdits
        edits.tcaCorrectionEnabled.toggle()
        registerDiscreteEdit(title: edits.tcaCorrectionEnabled ? "Enable CA Correction" : "Disable CA Correction", before: before)
        notifyThumbnailChanged()
    }
    
    public func toggleVignettingCorrection() {
        let before = currentEdits
        edits.vignettingCorrectionEnabled.toggle()
        registerDiscreteEdit(title: edits.vignettingCorrectionEnabled ? "Enable Vignetting Correction" : "Disable Vignetting Correction", before: before)
        notifyThumbnailChanged()
    }
    
    /// Universal undo-aware binding generator for any boolean darkroom toggle.
    /// Captures the pre-edit snapshot, mutates state, and records the discrete history step.
    public func editToggleBinding(
        titleOn: String,
        titleOff: String,
        keyPath: ReferenceWritableKeyPath<AppViewModel, Bool>
    ) -> Binding<Bool> {
        Binding<Bool>(
            get: { self[keyPath: keyPath] },
            set: { newValue in
                guard self[keyPath: keyPath] != newValue else { return }
                let before = self.currentEdits
                self[keyPath: keyPath] = newValue
                self.registerDiscreteEdit(title: newValue ? titleOn : titleOff, before: before)
                self.notifyThumbnailChanged()
            }
        )
    }
    
    // MARK: - Curated Fine-Art Print Media
    public func setPrintMedia(_ media: PrintMediaMode) {
        guard self.printMedia != media else { return }
        let before = currentEdits
        self.printMedia = media
        let title: String
        switch media {
        case .none: title = "Print Media: None (Display)"
        case .chromogenicTypeC: title = "Print Media: Chromogenic Type-C"
        case .silverDyeBleach: title = "Print Media: Silver Dye-Bleach"
        case .barytaSilverGelatin: title = "Print Media: Baryta Silver Gelatin"
        case .warmtoneChlorobromide: title = "Print Media: Warmtone Chlorobromide"
        case .platinumPalladium: title = "Print Media: Platinum/Palladium"
        case .cyanotype: title = "Print Media: Historic Cyanotype"
        case .bamakoSilverContact: title = "Print Media: Bamako Silver Contact"
        }
        registerDiscreteEdit(title: title, before: before)
        notifyThumbnailChanged()
    }
    
    public func setEnlargerFilter(_ filter: EnlargerFilterMode) {
        guard self.enlargerFilter != filter else { return }
        let before = currentEdits
        self.enlargerFilter = filter
        let title: String
        switch filter {
        case .neutralPanchromatic: title = "Enlarger Filter: Neutral"
        case .yellowK2: title = "Enlarger Filter: Yellow (K2)"
        case .orange16: title = "Enlarger Filter: Orange (16)"
        case .red25A: title = "Enlarger Filter: Red (25A)"
        case .greenX1: title = "Enlarger Filter: Green (X1)"
        case .orthochromatic: title = "Enlarger Filter: Orthochromatic"
        }
        registerDiscreteEdit(title: title, before: before)
        notifyThumbnailChanged()
    }
    
    public func resetPrintMedia() {
        let before = currentEdits
        self.printMedia = .none
        self.enlargerFilter = .neutralPanchromatic
        self.printPaperGrade = 0.0
        self.printBaseWarmth = 0.0
        self.printProcessDepth = 100.0
        registerDiscreteEdit(title: "Reset Print Media", before: before)
        notifyThumbnailChanged()
    }
    
    // MARK: - Upstream Recording Emulsions & Photochemical Grain
    public func setEmulsionArchetype(_ archetype: EmulsionArchetype) {
        guard self.emulsionArchetype != archetype else { return }
        let before = currentEdits
        self.emulsionArchetype = archetype
        if archetype != .none {
            let defaults = archetype.calibratedGrainDefaults
            self.grainSize = defaults.size
            self.grainAmount = defaults.amount
        }
        if archetype == .cambridgeDiffusion100 && (self.emulsionFormat == .super8 || self.emulsionFormat == .format16mm) {
            self.emulsionFormat = .format35mm
        }
        let title: String
        switch archetype {
        case .none: title = "Emulsion: Clean Sensor"
        case .rochesterPortrait400: title = "Emulsion: Rochester Portrait 400"
        case .ashigaraChrome50: title = "Emulsion: Ashigara Chrome 50"
        case .rochesterK14Chrome64: title = "Emulsion: Rochester K-14 Chrome 64"
        case .rochesterCinema500: title = "Emulsion: Rochester Cinema 500"
        case .rochesterDaylight200: title = "Emulsion: Rochester Daylight 200"
        case .mobberleySilver400: title = "Emulsion: Mobberley Silver 400"
        case .cambridgeDiffusion100: title = "Emulsion: Cambridge Diffusion 100"
        case .leverkusenPortrait160: title = "Emulsion: Leverkusen Portrait 160"
        case .ashigaraPortrait400: title = "Emulsion: Ashigara Portrait 400"
        case .liguriaCinema80: title = "Emulsion: Liguria Cinema 80"
        case .baodingSilver100: title = "Emulsion: Baoding Silver 100"
        }
        registerDiscreteEdit(title: title, before: before)
        notifyThumbnailChanged()
    }
    
    public func setEmulsionFormat(_ format: EmulsionFormat) {
        guard self.emulsionFormat != format else { return }
        let before = currentEdits
        self.emulsionFormat = format
        let title: String
        switch format {
        case .super8:
            title = "Film Format: Super 8 (7.3x Magnification)"
        case .format16mm:
            title = "Film Format: 16mm Cinema (3.4x Magnification)"
        case .format35mm:
            title = self.emulsionArchetype == .cambridgeDiffusion100
                ? "Print Format: Standard Frame (SX-70 / 600 / Packfilm)"
                : "Film Format: 35mm (1.0x Baseline)"
        case .format120:
            title = self.emulsionArchetype == .cambridgeDiffusion100
                ? "Print Format: 4x5 Large Format Sheet (Type 59)"
                : "Film Format: 120 (0.48x)"
        case .format4x5:
            title = self.emulsionArchetype == .cambridgeDiffusion100
                ? "Print Format: 8x10 Studio Sheet (Type 809)"
                : "Film Format: 4x5 (0.28x)"
        }
        registerDiscreteEdit(title: title, before: before)
        notifyThumbnailChanged()
    }
    
    public func setEmulsionGrainEnabled(_ enabled: Bool) {
        setEmulsionGrainMode(enabled ? .seedFromSensor : .off)
    }
    
    public func setEmulsionGrainMode(_ mode: EmulsionGrainMode) {
        guard self.emulsionGrainMode != mode else { return }
        let before = currentEdits
        self.emulsionGrainMode = mode
        let title = mode == .off ? "Emulsion Grain: Off" : "Emulsion Grain: Enabled"
        registerDiscreteEdit(title: title, before: before)
        notifyThumbnailChanged()
    }
    
    public func setGrainScale(_ scale: Float) {
        self.grainScale = scale
        saveCurrentEdits()
    }
    
    public func setRemjetBacking(_ mode: RemjetBackingMode) {
        guard self.remjetBacking != mode else { return }
        let before = currentEdits
        self.remjetBacking = mode
        let title: String
        switch mode {
        case .intact: title = "Rem-Jet: Intact (Studio ECN-2)"
        case .stripped: title = "Rem-Jet: Stripped (Halation)"
        }
        registerDiscreteEdit(title: title, before: before)
        notifyThumbnailChanged()
    }
    
    public func resetEmulsion() {
        let before = currentEdits
        self.emulsionArchetype = .none
        self.emulsionFormat = .format35mm
        self.emulsionExposure = 0.0
        self.remjetBacking = .intact
        self.emulsionGrainMode = .off
        self.grainScale = 1.0
        self.grainSize = 1.0
        self.grainAmount = 1.0
        registerDiscreteEdit(title: "Reset Film Emulsion", before: before)
        notifyThumbnailChanged()
    }
}

// MARK: - Emulsion Archetype Grain Defaults
extension EmulsionArchetype {
    /// Returns the science-calibrated default `(edits.grainSize, edits.grainAmount)` for this emulsion archetype,
    /// derived from published ANSI/ISO 10505 diffuse RMS granularity measurements at D = 1.0.
    public var calibratedGrainDefaults: (size: Float, amount: Float) {
        switch self {
        case .ashigaraChrome50: return (0.55, 0.45)
        case .rochesterK14Chrome64: return (0.70, 0.60)
        case .liguriaCinema80: return (0.75, 0.65)
        case .leverkusenPortrait160: return (0.80, 0.70)
        case .cambridgeDiffusion100: return (0.85, 0.50)
        case .rochesterDaylight200: return (0.90, 0.75)
        case .ashigaraPortrait400: return (0.95, 0.75)
        case .rochesterPortrait400: return (1.00, 0.80)
        case .baodingSilver100: return (1.05, 1.00)
        case .rochesterCinema500: return (1.25, 1.10)
        case .mobberleySilver400: return (1.35, 1.20)
        default: return (1.00, 1.00)
        }
    }
}

/// Checks whether an EditSettings instance differs from default/as-shot settings,
/// taking baseline EXIF orientation into account so user rotation to 0° on portrait
/// photos is correctly detected as a custom modification.
public func editsHasModifications(
    edits: EditSettings,
    asShotTemp: Float?,
    asShotTint: Float?,
    exifRotation: Int = 0
) -> Bool {
    if edits.rotation != Int32(exifRotation) {
        return true
    }
    var normalized = edits
    normalized.rotation = 0
    return FirstProofBridge.editsHasModifications(
        edits: normalized,
        asShotTemp: asShotTemp,
        asShotTint: asShotTint
    )
}
