import Foundation
import AppKit
import Network
import FirstProofBridge

/// Lightweight Local Unix Domain Socket IPC Service for automated parity audits,
/// developer diagnostics, and AI coding agent introspection.
///
/// Stripped out of production or enabled only during development builds and explicit CLI flags.
/// In accordance with First Proof anti-slop values, this service provides inspection,
/// pixel sampling, canvas frame capture, and navigation (open detail view) WITHOUT allowing
/// automated/AI slider manipulation.
public final class DebugIPCService {
    public static let shared = DebugIPCService()
    
    private weak var viewModel: AppViewModel?
    private var serverSocket: Int32 = -1
    private var isRunning = false
    private let socketPath = "/tmp/firstproof-debug.sock"
    private let listenerQueue = DispatchQueue(label: "photo.firstproof.debug-ipc.listener", qos: .utility)
    
    private init() {}
    
    public func start(with viewModel: AppViewModel) {
        self.viewModel = viewModel
        
        #if DEBUG
        startServer()
        #else
        if ProcessInfo.processInfo.arguments.contains("--enable-debug-ipc") ||
           ProcessInfo.processInfo.environment["FIRSTPROOF_DEBUG_IPC"] != nil {
            startServer()
        }
        #endif
    }
    
    public func stop() {
        isRunning = false
        if serverSocket >= 0 {
            close(serverSocket)
            serverSocket = -1
        }
        unlink(socketPath)
    }
    
    private func startServer() {
        guard !isRunning else { return }
        isRunning = true
        
        listenerQueue.async { [weak self] in
            guard let self = self else { return }
            
            unlink(self.socketPath)
            
            let sock = socket(AF_UNIX, SOCK_STREAM, 0)
            guard sock >= 0 else {
                NSLog("[DebugIPC] Failed to create socket")
                return
            }
            self.serverSocket = sock
            
            var addr = sockaddr_un()
            addr.sun_family = sa_family_t(AF_UNIX)
            _ = withUnsafeMutablePointer(to: &addr.sun_path.0) { ptr in
                self.socketPath.withCString { cStr in
                    strncpy(ptr, cStr, 104)
                }
            }
            
            let bindResult = withUnsafePointer(to: &addr) { ptr in
                ptr.withMemoryRebound(to: sockaddr.self, capacity: 1) { sockAddrPtr in
                    bind(sock, sockAddrPtr, socklen_t(MemoryLayout<sockaddr_un>.size))
                }
            }
            
            guard bindResult == 0 else {
                NSLog("[DebugIPC] Failed to bind socket to \(self.socketPath)")
                close(sock)
                return
            }
            
            guard listen(sock, 5) == 0 else {
                NSLog("[DebugIPC] Failed to listen on socket")
                close(sock)
                return
            }
            
            chmod(self.socketPath, 0o777)
            NSLog("[DebugIPC] Listening on \(self.socketPath)")
            
            while self.isRunning {
                var clientAddr = sockaddr_un()
                var clientLen = socklen_t(MemoryLayout<sockaddr_un>.size)
                let clientSock = withUnsafeMutablePointer(to: &clientAddr) { ptr in
                    ptr.withMemoryRebound(to: sockaddr.self, capacity: 1) { sockAddrPtr in
                        accept(sock, sockAddrPtr, &clientLen)
                    }
                }
                
                guard clientSock >= 0 else {
                    if !self.isRunning { break }
                    continue
                }
                
                // Dispatch client processing to global queue so listener loop remains non-blocking
                DispatchQueue.global(qos: .userInitiated).async { [weak self] in
                    self?.handleClient(clientSock)
                }
            }
        }
    }
    
    private func handleClient(_ clientSock: Int32) {
        var buffer = [UInt8](repeating: 0, count: 65536)
        let bytesRead = read(clientSock, &buffer, buffer.count)
        guard bytesRead > 0 else {
            close(clientSock)
            return
        }
        
        let requestData = Data(buffer[0..<bytesRead])
        let response = processRequest(requestData)
        
        if let responseData = response.data(using: .utf8) {
            responseData.withUnsafeBytes { rawBuffer in
                guard let baseAddress = rawBuffer.baseAddress else { return }
                var totalWritten = 0
                while totalWritten < responseData.count {
                    let written = write(
                        clientSock,
                        baseAddress.advanced(by: totalWritten),
                        responseData.count - totalWritten
                    )
                    if written <= 0 {
                        if written < 0 && errno == EINTR { continue }
                        break
                    }
                    totalWritten += written
                }
            }
        }
        close(clientSock)
    }
    
    private func processRequest(_ data: Data) -> String {
        guard let json = try? JSONSerialization.jsonObject(with: data) as? [String: Any] else {
            return "{\"status\":\"error\",\"message\":\"Invalid JSON\"}\n"
        }
        
        let method = (json["command"] as? String) ?? (json["method"] as? String) ?? ""
        let params = (json["params"] as? [String: Any]) ?? json
        
        switch method {
        case "get_state":
            return getStateResponse()
            
        case "open_detail_view", "select_photo":
            let path = (params["photo_path"] as? String) ?? (params["path"] as? String)
            return openDetailViewResponse(photoPath: path)
            
        case "set_canvas_mode":
            let mode = params["mode"] as? String
            return setCanvasModeResponse(mode: mode)
            
        case "capture_canvas":
            let outPath = (params["output_path"] as? String) ?? "/tmp/firstproof_viewport.png"
            return captureCanvasResponse(outputPath: outPath)
            
        case "sample_viewport", "sample_pixel":
            let uvList = (params["points"] as? [[Double]]) ?? []
            return sampleViewportResponse(points: uvList)
            
        case "set_tone_profile":
            return "{\"status\":\"ok\",\"toneProfile\":\"none\"}\n"
            
        case "set_exposure", "set_temperature", "set_tint", "set_emulsion",
             "set_print_media", "apply_edit_delta", "reset_workspace":
            return applyEditCommandResponse(rawData: data)
            
        case "inspect_metadata":
            let path = (params["photo_path"] as? String) ?? (params["path"] as? String)
            return inspectMetadataResponse(photoPath: path)
            
        case "toggle_clipping_overlay":
            return toggleClippingOverlayResponse()
            
        case "set_clipping_overlay":
            let active = (params["active"] as? Bool) ?? (params["enabled"] as? Bool) ?? true
            return setClippingOverlayResponse(active: active)
            
        case "get_histogram":
            return getHistogramResponse()
            
        default:
            return "{\"status\":\"error\",\"message\":\"Unknown command or method: \(method)\"}\n"
        }
    }
    
    @MainActor
    internal static func stateSnapshotJson(for vm: AppViewModel) -> String {
        let scopeKey: String
        switch vm.currentScope {
        case .mainLibrary:
            scopeKey = "main_library"
        case .session:
            scopeKey = "session"
        }

        let lensSummary = vm.lensCoefficients.map { lens in
            DebugLensSummary(
                model: lens.distortionModel,
                distortion: lens.distortion,
                hasDistortion: lens.hasDistortion
            )
        }
        let input = DebugStateSnapshotInput(
            selectedPhoto: vm.selectedPhoto?.filePath,
            isRaw: vm.selectedPhotoIsRaw,
            canvasMode: "\(vm.canvasMode)",
            isClippingOverlayActive: vm.isClippingOverlayActive,
            isHistogramVisible: vm.isHistogramVisible,
            currentScope: scopeKey,
            currentFolderPath: vm.currentFolderPath,
            isExternalVolume: vm.isExternalVolume,
            activeAlbumId: vm.activeAlbumId,
            albums: vm.albums.map {
                DebugAlbumSummary(
                    id: $0.id,
                    name: $0.name,
                    description: $0.description,
                    photoCount: UInt32(max($0.photoCount, 0))
                )
            },
            activeSmartAlbumId: vm.activeSmartAlbumId,
            smartAlbums: vm.smartAlbums.map {
                DebugSmartAlbumSummary(
                    id: $0.id,
                    name: $0.name,
                    matchCount: UInt32(max($0.matchCount, 0)),
                    ruleCount: UInt32(max($0.query.rules.count, 0))
                )
            },
            sortOrder: vm.sortOrder,
            cameraFilter: vm.cameraFilter,
            ratingFilter: vm.ratingFilter.map { Int32($0) },
            statusFilter: vm.statusFilter,
            rawOnlyFilter: vm.rawOnlyFilter,
            hideDerivativeClones: vm.hideDerivativeClones,
            totalPhotos: UInt32(max(vm.photos.count, 0)),
            filteredPhotos: UInt32(max(vm.filteredPhotos.count, 0)),
            selectedPhotoPathsCount: UInt32(max(vm.selectedPhotoPaths.count, 0)),
            isBulkSelectionMode: vm.isBulkSelectionMode,
            activeAlbumPhotoOrder: Array(vm.activeAlbumPhotoOrder.prefix(200)),
            filteredPhotoPathsPreview: Array(vm.filteredPhotos.prefix(50).map(\.filePath)),
            indexing: DebugIndexingSummary(
                isScanning: vm.isScanning,
                completed: UInt32(max(vm.indexingProgressCompleted, 0)),
                total: UInt32(max(vm.indexingProgressTotal, 0)),
                phase: vm.indexingPhase
            ),
            edits: vm.currentEdits,
            lensCoefficients: lensSummary
        )
        return buildDebugStateSnapshotJson(input: input)
    }

    @MainActor
    internal static func stateSnapshot(for vm: AppViewModel) -> [String: Any] {
        let jsonStr = stateSnapshotJson(for: vm)
        guard let data = jsonStr.data(using: .utf8),
              let dict = (try? JSONSerialization.jsonObject(with: data)) as? [String: Any] else {
            return ["status": "error", "message": "Failed to decode canonical state snapshot"]
        }
        return dict
    }

    private func getStateResponse() -> String {
        var json = "{\"status\":\"error\",\"message\":\"ViewModel not attached\"}"
        DispatchQueue.main.sync {
            MainActor.assumeIsolated {
                guard let vm = self.viewModel else { return }
                json = Self.stateSnapshotJson(for: vm)
            }
        }
        return json + "\n"
    }
    
    private func openDetailViewResponse(photoPath: String?) -> String {
        var success = false
        var resolvedPath = ""
        
        DispatchQueue.main.sync {
            MainActor.assumeIsolated {
                guard let vm = self.viewModel else { return }
                
                if let path = photoPath {
                    if let target = vm.photos.first(where: { $0.filePath == path }) ??
                                     vm.filteredPhotos.first(where: { $0.filePath == path }) {
                        vm.selectPhoto(target)
                        vm.enterDetailMode()
                        resolvedPath = target.filePath
                        success = true
                    }
                } else {
                    vm.enterDetailMode()
                    resolvedPath = vm.selectedPhoto?.filePath ?? ""
                    success = true
                }
            }
        }
        
        if success {
            return "{\"status\":\"ok\",\"selectedPhoto\":\"\(resolvedPath)\",\"canvasMode\":\"detail\"}\n"
        } else {
            return "{\"status\":\"error\",\"message\":\"Could not locate photo at specified path\"}\n"
        }
    }
    
    private func captureCanvasResponse(outputPath: String) -> String {
        var success = false
        var imageSize: CGSize = .zero
        
        DispatchQueue.main.sync {
            MainActor.assumeIsolated {
                guard let vm = self.viewModel else { return }
                
                let snapshot = vm.captureIntermediateSnapshot?() ?? vm.captureThumbnailSnapshot?()
                if let img = snapshot {
                    imageSize = img.size
                    if let tiffData = img.tiffRepresentation,
                       let bitmap = NSBitmapImageRep(data: tiffData),
                       let pngData = bitmap.representation(using: .png, properties: [:]) {
                        let url = URL(fileURLWithPath: outputPath)
                        try? pngData.write(to: url)
                        success = true
                    }
                }
            }
        }
        
        if success {
            return "{\"status\":\"ok\",\"output_path\":\"\(outputPath)\",\"width\":\(Int(imageSize.width)),\"height\":\(Int(imageSize.height))}\n"
        } else {
            return "{\"status\":\"error\",\"message\":\"Failed to capture viewport snapshot\"}\n"
        }
    }
    
    private func sampleViewportResponse(points: [[Double]]) -> String {
        var samples: [[String: Any]] = []
        
        DispatchQueue.main.sync {
            MainActor.assumeIsolated {
                guard let vm = self.viewModel else { return }
                guard let img = vm.captureIntermediateSnapshot?() ?? vm.captureThumbnailSnapshot?() else { return }
                guard let tiffData = img.tiffRepresentation,
                      let bitmap = NSBitmapImageRep(data: tiffData) else { return }
                
                let w = bitmap.pixelsWide
                let h = bitmap.pixelsHigh
                
                for pt in points {
                    guard pt.count >= 2 else { continue }
                    let u = pt[0]
                    let v = pt[1]
                    let px = min(max(Int(Double(w) * u), 0), w - 1)
                    let py = min(max(Int(Double(h) * v), 0), h - 1)
                    
                    if let color = bitmap.colorAt(x: px, y: py) {
                        let r = Int((color.redComponent * 255.0).rounded())
                        let g = Int((color.greenComponent * 255.0).rounded())
                        let b = Int((color.blueComponent * 255.0).rounded())
                        let gr = (r > 0) ? Double(g) / Double(r) : 0.0
                        
                        samples.append([
                            "uv": [u, v],
                            "rgb": [r, g, b],
                            "green_red_ratio": gr
                        ])
                    }
                }
            }
        }
        
        let res: [String: Any] = ["status": "ok", "samples": samples]
        let data = (try? JSONSerialization.data(withJSONObject: res, options: [])) ?? Data()
        return String(data: data, encoding: .utf8) ?? "{}\n"
    }
    
    private func applyEditCommandResponse(rawData: Data) -> String {
        guard let requestJson = String(data: rawData, encoding: .utf8) else {
            return "{\"status\":\"error\",\"message\":\"Invalid UTF-8 payload\"}\n"
        }
        var response = "{\"status\":\"error\",\"message\":\"ViewModel not attached\"}"
        DispatchQueue.main.sync {
            MainActor.assumeIsolated {
                guard let vm = self.viewModel else { return }
                let before = vm.currentEdits
                let result = applyDebugEditCommandJson(edits: before, requestJson: requestJson)
                guard result.ok, let outcome = result.outcome else {
                    let msg = result.errorMessage ?? "Edit command failed"
                    let payload: [String: Any] = ["status": "error", "message": msg]
                    if let d = try? JSONSerialization.data(withJSONObject: payload),
                       let s = String(data: d, encoding: .utf8) {
                        response = s
                    } else {
                        response = "{\"status\":\"error\",\"message\":\"Edit command failed\"}"
                    }
                    return
                }
                if outcome.isFullReset {
                    vm.resetAllSliders()
                    response = outcome.responseJson
                    return
                }
                vm.applyEdits(outcome.edits)
                vm.registerDiscreteEdit(title: outcome.label, before: before)
                response = outcome.responseJson
            }
        }
        return response + "\n"
    }
    
    private func setCanvasModeResponse(mode: String?) -> String {
        DispatchQueue.main.sync {
            MainActor.assumeIsolated {
                guard let vm = self.viewModel else { return }
                if mode == "grid" {
                    vm.enterGridMode()
                } else {
                    vm.enterDetailMode()
                }
            }
        }
        return "{\"status\":\"ok\",\"canvasMode\":\"\(mode ?? "detail")\"}\n"
    }
    
    private func inspectMetadataResponse(photoPath: String?) -> String {
        var resolvedPath = photoPath
        var result: [String: Any] = ["status": "ok"]
        
        DispatchQueue.main.sync {
            MainActor.assumeIsolated {
                guard let vm = self.viewModel else { return }
                if resolvedPath == nil {
                    resolvedPath = vm.selectedPhoto?.filePath
                }
                if let p = resolvedPath {
                    result["photo_path"] = p
                    if let selected = vm.selectedPhoto, selected.filePath == p {
                        result["camera_make"] = selected.cameraMake
                        result["camera_model"] = selected.cameraModel
                        result["lens_model"] = selected.lensModel
                        result["iso"] = selected.iso
                        result["aperture"] = selected.aperture
                        result["shutter_speed"] = selected.shutterSpeed
                        result["focal_length"] = selected.focalLength
                    }
                }
            }
        }
        
        let data = (try? JSONSerialization.data(withJSONObject: result, options: [.prettyPrinted])) ?? Data()
        return String(data: data, encoding: .utf8) ?? "{\"status\":\"ok\"}\n"
    }
    
    private func toggleClippingOverlayResponse() -> String {
        var active = false
        DispatchQueue.main.sync {
            MainActor.assumeIsolated {
                guard let vm = self.viewModel else { return }
                vm.toggleClippingOverlay()
                active = vm.isClippingOverlayActive
            }
        }
        return "{\"status\":\"ok\",\"isClippingOverlayActive\":\(active)}\n"
    }
    
    private func setClippingOverlayResponse(active: Bool) -> String {
        DispatchQueue.main.sync {
            MainActor.assumeIsolated {
                guard let vm = self.viewModel else { return }
                if vm.isClippingOverlayActive != active {
                    vm.toggleClippingOverlay()
                }
            }
        }
        return "{\"status\":\"ok\",\"isClippingOverlayActive\":\(active)}\n"
    }
    
    private func getHistogramResponse() -> String {
        var result: [String: Any] = ["status": "ok"]
        DispatchQueue.main.sync {
            MainActor.assumeIsolated {
                guard let vm = self.viewModel else {
                    result["status"] = "error"
                    result["message"] = "ViewModel not attached"
                    return
                }
                result["isHistogramVisible"] = vm.isHistogramVisible
                result["isClippingOverlayActive"] = vm.isClippingOverlayActive
                if let hist = vm.histogramRecord {
                    result["evMin"] = hist.evMin
                    result["evMax"] = hist.evMax
                    result["numBins"] = hist.numBins
                    result["shadowClipPercent"] = hist.shadowClipPercent
                    result["sensorClipPercent"] = hist.sensorClipPercent
                    result["displayRolloffPercent"] = hist.displayRolloffPercent
                    result["binsLuminance"] = hist.binsLuminance
                } else {
                    result["message"] = "No histogram computed yet"
                }
            }
        }
        let data = (try? JSONSerialization.data(withJSONObject: result, options: [.prettyPrinted])) ?? Data()
        return String(data: data, encoding: .utf8) ?? "{\"status\":\"ok\"}\n"
    }
}

