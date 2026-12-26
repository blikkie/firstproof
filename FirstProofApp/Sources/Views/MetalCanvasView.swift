import SwiftUI
import AppKit
import MetalKit
import FirstProofBridge

@MainActor
public struct MetalCanvasView: NSViewRepresentable {
    @Environment(AppViewModel.self) private var envViewModel
    private var explicitViewModel: AppViewModel? = nil
    
    var viewModel: AppViewModel {
        explicitViewModel ?? envViewModel
    }
    let edits: EditSettings
    let zoomScale: Float
    let panOffset: CGPoint
    let isShowingOriginal: Bool
    let isCropToolActive: Bool
    let isClippingOverlayActive: Bool
    
    public init(
        viewModel: AppViewModel? = nil,
        edits: EditSettings,
        zoomScale: Float,
        panOffset: CGPoint,
        isShowingOriginal: Bool,
        isCropToolActive: Bool = false,
        isClippingOverlayActive: Bool = false
    ) {
        self.explicitViewModel = viewModel
        self.edits = edits
        self.zoomScale = zoomScale
        self.panOffset = panOffset
        self.isShowingOriginal = isShowingOriginal
        self.isCropToolActive = isCropToolActive
        self.isClippingOverlayActive = isClippingOverlayActive
    }
    
    public func makeCoordinator() -> Coordinator {
        Coordinator()
    }
    
    public func makeNSView(context: Context) -> CanvasMTKView {
        guard let device = MTLCreateSystemDefaultDevice() else {
            return CanvasMTKView()
        }
        
        let mtkView = CanvasMTKView(frame: .zero, device: device)
        mtkView.colorPixelFormat = .rgba16Float
        let neutral = NSColor.underPageBackgroundColor.usingColorSpace(.sRGB) ?? NSColor(srgbRed: 0.14, green: 0.14, blue: 0.14, alpha: 1.0)
        mtkView.clearColor = MTLClearColor(red: Double(neutral.redComponent), green: Double(neutral.greenComponent), blue: Double(neutral.blueComponent), alpha: 1.0)
        mtkView.enableSetNeedsDisplay = true
        mtkView.isPaused = true // Event-driven rendering: only redraws when sliders, gestures, or image change!
        mtkView.coordinator = context.coordinator
        context.coordinator.nsView = mtkView
        context.coordinator.viewModel = viewModel
        viewModel.updateScreenCapabilities(for: mtkView.window)
        
        if let metalLayer = mtkView.layer as? CAMetalLayer {
            metalLayer.wantsExtendedDynamicRangeContent = false
            metalLayer.colorspace = CGColorSpace(name: CGColorSpace.sRGB)
        }
        
        if let renderer = MetalRenderer(device: device) {
            context.coordinator.renderer = renderer
            mtkView.delegate = renderer
            
            renderer.onZoomScale100Changed = { [weak viewModel] newZ100 in
                DispatchQueue.main.async {
                    if let vm = viewModel, abs(vm.zoomScale100 - newZ100) > 0.05 {
                        vm.zoomScale100 = newZ100
                    }
                }
            }
            
            if let rawRecord = viewModel.rawPreviewRecord {
                renderer.updateLinearRawTexture(
                    width: Int(rawRecord.width),
                    height: Int(rawRecord.height),
                    data: rawRecord.data
                )
                context.coordinator.lastRawKey = "\(rawRecord.width)x\(rawRecord.height):\(rawRecord.data.count)"
            } else if let image = viewModel.previewImage {
                renderer.updateTexture(with: image)
            }
            
            if let lutName = edits.lutName {
                let lutRecord = viewModel.resolveLutRecord(for: lutName)
                renderer.updateLutTexture(with: lutRecord)
                context.coordinator.lastLutName = lutName
            }
            
            if let gainMap = viewModel.currentGainMapRecord {
                renderer.updateGainMap(record: gainMap)
                context.coordinator.lastGainMapRecord = gainMap
            }
            
            if let proofLut = viewModel.currentProofLutRecord {
                renderer.updateProofLutTexture(with: proofLut)
                context.coordinator.lastProofLutRecord = proofLut
            }
            
            MetalCanvasView.setupCaptureClosure(for: viewModel, renderer: renderer)
        }
        
        return mtkView
    }
    
    public func updateNSView(_ nsView: CanvasMTKView, context: Context) {
        let wantsEdr = viewModel.isScreenHdrCapable && viewModel.isHdrEnabled && viewModel.edrHeadroom > 1.001
        if let metalLayer = nsView.layer as? CAMetalLayer {
            if metalLayer.wantsExtendedDynamicRangeContent != wantsEdr {
                metalLayer.wantsExtendedDynamicRangeContent = wantsEdr
                metalLayer.colorspace = wantsEdr
                    ? CGColorSpace(name: CGColorSpace.extendedLinearDisplayP3)
                    : CGColorSpace(name: CGColorSpace.sRGB)
            }
        }
        
        guard let renderer = context.coordinator.renderer else { return }
        context.coordinator.viewModel = viewModel
        MetalCanvasView.setupCaptureClosure(for: viewModel, renderer: renderer)
        
        // 1. Update Texture if photo selection, raw record, or preview image changed
        let photoChanged = context.coordinator.lastPhotoPath != viewModel.selectedPhoto?.filePath
        let currentRawKey = viewModel.rawPreviewRecord.map { "\($0.width)x\($0.height):\($0.data.count)" }
        let rawChanged = context.coordinator.lastRawKey != currentRawKey
        let imageChanged = context.coordinator.lastPreviewImage !== viewModel.previewImage
        
        if photoChanged || rawChanged || imageChanged {
            if photoChanged { _ = viewModel.viewportController.zoomToFit() }
            if let rawRecord = viewModel.rawPreviewRecord {
                renderer.updateLinearRawTexture(
                    width: Int(rawRecord.width),
                    height: Int(rawRecord.height),
                    data: rawRecord.data
                )
                renderer.currentPhotoPath = viewModel.selectedPhoto?.filePath
                context.coordinator.lastRawKey = currentRawKey
            } else if let image = viewModel.previewImage {
                renderer.updateTexture(with: image)
                renderer.currentPhotoPath = viewModel.selectedPhoto?.filePath
                context.coordinator.lastRawKey = nil
            } else {
                renderer.currentPhotoPath = nil
                context.coordinator.lastRawKey = nil
            }
            context.coordinator.lastPhotoPath = viewModel.selectedPhoto?.filePath
            context.coordinator.lastPreviewImage = viewModel.previewImage
        }
        
        let neutral = NSColor.underPageBackgroundColor.usingColorSpace(.sRGB) ?? NSColor(srgbRed: 0.14, green: 0.14, blue: 0.14, alpha: 1.0)
        nsView.clearColor = MTLClearColor(red: Double(neutral.redComponent), green: Double(neutral.greenComponent), blue: Double(neutral.blueComponent), alpha: 1.0)
        
        // 2. Transmit Slider & Lensfun Uniforms to GPU
        let dims = viewModel.currentImageDimensions
        let imageW = Float(dims.width)
        let imageH = Float(dims.height)
        let imageAspect = imageW / max(imageH, 1.0)
        
        let isLinearRaw = viewModel.rawPreviewRecord != nil
        let editsForUniforms = viewModel.isIntermediatePreviewActive ? EditSettings.defaultIdentity : edits
        
        renderer.updateUniforms(
            from: editsForUniforms,
            imageAspect: imageAspect,
            isLinearRaw: isLinearRaw,
            isOriginal: isShowingOriginal,
            isCropToolActive: isCropToolActive,
            lensCorrectionEnabled: viewModel.isIntermediatePreviewActive ? false : viewModel.lensCorrectionEnabled,
            tcaCorrectionEnabled: viewModel.isIntermediatePreviewActive ? false : viewModel.tcaCorrectionEnabled,
            vignettingCorrectionEnabled: viewModel.isIntermediatePreviewActive ? false : viewModel.vignettingCorrectionEnabled,
            lensCoefficients: viewModel.isIntermediatePreviewActive ? nil : viewModel.lensCoefficients,
            edrHeadroom: viewModel.isScreenHdrCapable ? viewModel.edrHeadroom : 1.0,
            edrEnabled: viewModel.isScreenHdrCapable && viewModel.isHdrEnabled,
            isIntermediate: viewModel.isIntermediatePreviewActive,
            asShotTemperature: viewModel.asShotTemperature,
            asShotTint: viewModel.asShotTint,
            clippingOverlayActive: viewModel.isClippingOverlayActive,
            softProofEnabled: viewModel.isSoftProofActive,
            gamutWarningEnabled: viewModel.isGamutWarningActive,
            proofIntent: viewModel.proofRenderingIntent
        )
        
        // 3. Update 3D LUT texture if LUT selection changed
        let lutChanged = context.coordinator.lastLutName != edits.lutName
        if lutChanged {
            context.coordinator.lastLutName = edits.lutName
            if let lutName = edits.lutName {
                let lutRecord = viewModel.resolveLutRecord(for: lutName)
                renderer.updateLutTexture(with: lutRecord)
            } else {
                renderer.updateLutTexture(with: nil)
            }
        }
        
        // 4. Update Ultra HDR Gain Map if changed
        let gainMapChanged = context.coordinator.lastGainMapRecord != viewModel.currentGainMapRecord
        if gainMapChanged {
            renderer.updateGainMap(record: viewModel.currentGainMapRecord)
            context.coordinator.lastGainMapRecord = viewModel.currentGainMapRecord
        }
        
        // 4b. Update Soft Proofing 3D LUT if changed
        let proofLutChanged = context.coordinator.lastProofLutRecord != viewModel.currentProofLutRecord
        if proofLutChanged {
            context.coordinator.lastProofLutRecord = viewModel.currentProofLutRecord
            renderer.updateProofLutTexture(with: viewModel.currentProofLutRecord)
        }
        
        // 5. Viewport Zoom & Pan
        if nsView.bounds.width > 1 && nsView.bounds.height > 1 {
            viewModel.lastCanvasLogicalSize = nsView.bounds.size
        }
        if zoomScale <= 1.001 { _ = viewModel.viewportController.zoomToFit() }
        renderer.zoomScale = zoomScale
        renderer.panOffset = SIMD2<Float>(Float(panOffset.x), Float(panOffset.y))
        renderer.updateQuad(viewSize: nsView.drawableSize)
        
        if abs(viewModel.zoomScale100 - renderer.zoomScale100) > 0.05 {
            let z100 = renderer.zoomScale100
            DispatchQueue.main.async {
                if abs(self.viewModel.zoomScale100 - z100) > 0.05 {
                    self.viewModel.zoomScale100 = z100
                }
            }
        }
        
        // Immediately render frame to screen for instantaneous zero-latency slider interaction
        nsView.draw()
    }
    
    @MainActor
    private static func setupCaptureClosure(for viewModel: AppViewModel, renderer: MetalRenderer) {
        viewModel.captureThumbnailSnapshot = { [weak renderer, weak viewModel] in
            guard let renderer = renderer, let vm = viewModel else { return nil }
            guard vm.canvasMode == .detail else { return nil }
            guard let activePath = vm.currentlyLoadedPhotoPath,
                  renderer.currentPhotoPath == activePath else { return nil }
            let dims = vm.currentImageDimensions
            let imageAspect = Float(dims.width / max(dims.height, 1.0))
            
            let savedUniforms = renderer.captureUniformState()
            renderer.updateUniforms(
                from: vm.currentEdits,
                imageAspect: imageAspect,
                isLinearRaw: vm.rawPreviewRecord != nil,
                isOriginal: false,
                isCropToolActive: false,
                lensCorrectionEnabled: vm.lensCorrectionEnabled,
                tcaCorrectionEnabled: vm.tcaCorrectionEnabled,
                vignettingCorrectionEnabled: vm.vignettingCorrectionEnabled,
                lensCoefficients: vm.lensCoefficients,
                asShotTemperature: vm.asShotTemperature,
                asShotTint: vm.asShotTint
            )
            let snapshot = renderer.renderThumbnailSnapshot(maxDimension: 320)
            renderer.restoreUniformState(savedUniforms)
            return snapshot
        }
        
        viewModel.captureIntermediateSnapshot = { [weak renderer, weak viewModel] in
            guard let renderer = renderer, let vm = viewModel else { return nil }
            guard vm.canvasMode == .detail else { return nil }
            guard let activePath = vm.currentlyLoadedPhotoPath,
                  renderer.currentPhotoPath == activePath else { return nil }
            guard vm.rawPreviewRecord != nil else { return nil }
            let dims = vm.currentImageDimensions
            let imageAspect = Float(dims.width / max(dims.height, 1.0))
            
            let savedUniforms = renderer.captureUniformState()
            renderer.updateUniforms(
                from: vm.currentEdits,
                imageAspect: imageAspect,
                isLinearRaw: true,
                isOriginal: false,
                isCropToolActive: false,
                lensCorrectionEnabled: vm.lensCorrectionEnabled,
                tcaCorrectionEnabled: vm.tcaCorrectionEnabled,
                vignettingCorrectionEnabled: vm.vignettingCorrectionEnabled,
                lensCoefficients: vm.lensCoefficients,
                asShotTemperature: vm.asShotTemperature,
                asShotTint: vm.asShotTint
            )
            let snapshot = renderer.renderThumbnailSnapshot(maxDimension: 2560)
            renderer.restoreUniformState(savedUniforms)
            return snapshot
        }
    }
    
    @MainActor
    public class Coordinator {
        var renderer: MetalRenderer?
        weak var nsView: CanvasMTKView?
        var viewModel: AppViewModel?
        var lastPhotoPath: String?
        var lastPreviewImage: NSImage?
        var lastRawKey: String?
        var lastLutName: String?
        var lastGainMapRecord: GainMapRecord?
        var lastProofLutRecord: CubeLutRecord?

        func applyCameraState(_ cam: ViewportCameraState, view: CanvasMTKView) {
            guard let renderer = renderer, let vm = viewModel else { return }
            let cw = max(Double(view.bounds.width), 1.0)
            let ch = max(Double(view.bounds.height), 1.0)
            let ndcX = Float((cam.panX / cw) * 2.0)
            let ndcY = Float((-cam.panY / ch) * 2.0)
            let zoom = Float(cam.zoomScale)
            renderer.zoomScale = zoom
            renderer.panOffset = SIMD2<Float>(ndcX, ndcY)
            vm.zoomScale = zoom
            vm.panOffset = CGPoint(x: CGFloat(ndcX), y: CGFloat(ndcY))
            renderer.updateQuad(viewSize: view.drawableSize)
            view.draw()
        }

        private func logicalAnchor(from viewPoint: CGPoint, in view: CanvasMTKView) -> CanvasPoint {
            CanvasPoint(x: Double(viewPoint.x), y: Double(view.bounds.height - viewPoint.y))
        }

        func handleDoubleTap(at viewPoint: CGPoint) {
            guard let vm = viewModel, let renderer = renderer, let view = nsView else { return }
            let cam: ViewportCameraState
            if vm.isZoomed {
                cam = vm.viewportController.zoomToFit()
            } else {
                let dims = vm.currentImageDimensions
                cam = vm.viewportController.zoomToDoubleClickAtPoint(
                    anchor: logicalAnchor(from: viewPoint, in: view),
                    canvasW: Double(max(view.bounds.width, 1.0)),
                    canvasH: Double(max(view.bounds.height, 1.0)),
                    imgW: Double(max(dims.width, 1.0)),
                    imgH: Double(max(dims.height, 1.0)),
                    rotationDeg: Int32(renderer.rotationDegrees),
                    backingScale: Double(view.window?.backingScaleFactor ?? 2.0)
                )
            }
            applyCameraState(cam, view: view)
        }

        func handlePanDelta(logicalDx: Double, logicalDy: Double) {
            guard let view = nsView, let vm = viewModel else { return }
            applyCameraState(vm.viewportController.panBy(dx: logicalDx, dy: logicalDy, canvasW: Double(max(view.bounds.width, 1.0)), canvasH: Double(max(view.bounds.height, 1.0))), view: view)
        }

        func handlePinch(scaleMultiplier: Float, at viewPoint: CGPoint) {
            guard let view = nsView, let vm = viewModel else { return }
            applyCameraState(vm.viewportController.zoomAtPoint(factor: Double(scaleMultiplier), anchor: logicalAnchor(from: viewPoint, in: view), canvasW: Double(max(view.bounds.width, 1.0)), canvasH: Double(max(view.bounds.height, 1.0))), view: view)
        }
    }
}

// MARK: - Interactive Canvas MTKView Subclass
public final class CanvasMTKView: MTKView {
    public weak var coordinator: MetalCanvasView.Coordinator?
    private var isDragging = false
    private var isSpacePressed = false
    private var lastDragLocation: NSPoint = .zero
    private var trackingArea: NSTrackingArea?
    
    public override var acceptsFirstResponder: Bool { true }
    
    public override func viewDidMoveToWindow() {
        super.viewDidMoveToWindow()
        if let metalLayer = self.layer as? CAMetalLayer {
            metalLayer.colorspace = CGColorSpace(name: CGColorSpace.sRGB)
        }
    }
    
    public override func setFrameSize(_ newSize: NSSize) {
        super.setFrameSize(newSize)
        if let coordinator = coordinator, let renderer = coordinator.renderer {
            if let vm = coordinator.viewModel, newSize.width > 1 && newSize.height > 1 {
                vm.lastCanvasLogicalSize = newSize
                if vm.isZoomed {
                    coordinator.applyCameraState(
                        vm.viewportController.clampPan(canvasW: Double(newSize.width), canvasH: Double(newSize.height)),
                        view: self
                    )
                }
            }
            renderer.updateQuad(viewSize: self.drawableSize)
            self.needsDisplay = true
            let z100 = renderer.zoomScale100
            if let vm = coordinator.viewModel, abs(vm.zoomScale100 - z100) > 0.05 {
                DispatchQueue.main.async {
                    if let vm = coordinator.viewModel, abs(vm.zoomScale100 - z100) > 0.05 {
                        vm.zoomScale100 = z100
                    }
                }
            }
        }
    }
    
    public override func updateTrackingAreas() {
        super.updateTrackingAreas()
        if let trackingArea = trackingArea {
            removeTrackingArea(trackingArea)
        }
        let options: NSTrackingArea.Options = [.activeInKeyWindow, .mouseMoved, .cursorUpdate]
        let area = NSTrackingArea(rect: bounds, options: options, owner: self, userInfo: nil)
        addTrackingArea(area)
        self.trackingArea = area
    }
    
    public override func cursorUpdate(with event: NSEvent) {
        updateCursor()
    }
    
    public override func mouseMoved(with event: NSEvent) {
        updateCursor()
    }
    
    public override func keyDown(with event: NSEvent) {
        if event.keyCode == 53 { // Escape: cancel eyedropper
            if coordinator?.viewModel?.isEyedropperActive == true {
                coordinator?.viewModel?.isEyedropperActive = false
                updateCursor()
                return
            }
        }
        if event.keyCode == 49 { // Spacebar
            isSpacePressed = true
            updateCursor()
        } else if event.keyCode == 42 || event.characters == "\\" { // Backslash: Hold for Original
            coordinator?.viewModel?.isShowingOriginal = true
        } else {
            super.keyDown(with: event)
        }
    }
    
    public override func keyUp(with event: NSEvent) {
        if event.keyCode == 49 { // Spacebar
            isSpacePressed = false
            updateCursor()
        } else if event.keyCode == 42 || event.characters == "\\" { // Backslash: Release Original
            coordinator?.viewModel?.isShowingOriginal = false
        } else {
            super.keyUp(with: event)
        }
    }
    
    private func updateCursor() {
        guard let coordinator = coordinator, let renderer = coordinator.renderer else {
            NSCursor.arrow.set()
            return
        }
        if coordinator.viewModel?.isEyedropperActive == true {
            NSCursor.crosshair.set()
            return
        }
        if isDragging {
            NSCursor.closedHand.set()
        } else if renderer.zoomScale > 1.05 || isSpacePressed {
            NSCursor.openHand.set()
        } else {
            NSCursor.arrow.set()
        }
    }
    
    public override func mouseDown(with event: NSEvent) {
        guard let coordinator = coordinator, let renderer = coordinator.renderer else {
            super.mouseDown(with: event)
            return
        }
        
        if let vm = coordinator.viewModel, vm.isEyedropperActive {
            let loc = convert(event.locationInWindow, from: nil)
            let ndcX = Float((loc.x / max(bounds.width, 1.0)) * 2.0 - 1.0)
            let ndcY = Float((loc.y / max(bounds.height, 1.0)) * 2.0 - 1.0)
            if let uv = renderer.normalizedTextureCoordinates(atNDC: CGPoint(x: CGFloat(ndcX), y: CGFloat(ndcY))) {
                vm.applyEyedropperSample(atNormalizedUV: uv)
                vm.isEyedropperActive = false
                updateCursor()
                return
            }
        }
        
        if event.clickCount == 2 {
            let loc = convert(event.locationInWindow, from: nil)
            coordinator.handleDoubleTap(at: loc)
            updateCursor()
            return
        }
        
        let canPan = renderer.zoomScale > 1.05 || isSpacePressed
        if canPan {
            isDragging = true
            lastDragLocation = convert(event.locationInWindow, from: nil)
            NSCursor.closedHand.set()
        } else {
            super.mouseDown(with: event)
        }
    }
    
    public override func mouseDragged(with event: NSEvent) {
        guard isDragging, let coordinator = coordinator else {
            super.mouseDragged(with: event)
            return
        }
        
        let currentLoc = convert(event.locationInWindow, from: nil)
        let deltaX = currentLoc.x - lastDragLocation.x
        let deltaY = currentLoc.y - lastDragLocation.y
        lastDragLocation = currentLoc

        coordinator.handlePanDelta(logicalDx: Double(deltaX), logicalDy: Double(-deltaY))
    }
    
    public override func mouseUp(with event: NSEvent) {
        if isDragging {
            isDragging = false
            updateCursor()
        } else {
            super.mouseUp(with: event)
        }
    }
    
    public override func scrollWheel(with event: NSEvent) {
        guard let coordinator = coordinator, let renderer = coordinator.renderer else {
            super.scrollWheel(with: event)
            return
        }
        
        if renderer.zoomScale > 1.05 {
            coordinator.handlePanDelta(logicalDx: Double(event.scrollingDeltaX), logicalDy: Double(event.scrollingDeltaY))
        } else {
            super.scrollWheel(with: event)
        }
    }
    
    public override func magnify(with event: NSEvent) {
        guard let coordinator = coordinator else {
            super.magnify(with: event)
            return
        }
        let factor = Float(1.0 + event.magnification)
        let loc = convert(event.locationInWindow, from: nil)
        coordinator.handlePinch(scaleMultiplier: factor, at: loc)
        updateCursor()
    }
}
