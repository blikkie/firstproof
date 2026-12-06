import Foundation
import SwiftUI
import FirstProofBridge

@MainActor
@Observable
public final class ImportWorkflowController {
    public var isSheetPresented: Bool = false
    public var sourcePath: String? = nil
    public var selectedPaths: [String] = []
    public var originalsOnly: Bool = true
    public var isImporting: Bool = false
    public var progressStatus: String = ""
    public var progressCurrent: UInt32 = 0
    public var progressTotal: UInt32 = 0
    public var currentFileName: String = ""
    public var isCameraCardBannerPresented: Bool = false
    public var detectedCameraCard: CameraCardInfo? = nil

    public init() {}

    public func presentImport(
        sourcePath: String?,
        selectedPaths: [String] = [],
        originalsOnly: Bool
    ) {
        self.sourcePath = sourcePath
        self.selectedPaths = selectedPaths
        self.originalsOnly = originalsOnly
        self.isSheetPresented = true
    }

    public func handleCameraCardDetected(_ card: CameraCardInfo, autoPrompt: Bool) {
        guard autoPrompt else { return }
        self.detectedCameraCard = card
        self.isCameraCardBannerPresented = true
    }

    public func handleVolumeUnmounted(at path: String) {
        if self.detectedCameraCard?.path == path {
            self.isCameraCardBannerPresented = false
            self.detectedCameraCard = nil
        }
    }
}
