import SwiftUI
import AppKit
import FirstProofBridge

@MainActor
struct DetailDockedControlBarView: View {
    @Environment(AppViewModel.self) private var viewModel

    var body: some View {
        HStack(spacing: 12) {
            // 1. Zoom Mode Segment (Fit / 1:1 Loupe)
            HStack(spacing: 6) {
                Button(action: {
                    viewModel.zoomToFit()
                }) {
                    Text("Fit")
                        .font(.caption)
                        .fontWeight(.medium)
                }
                .buttonStyle(.bordered)
                .tint(viewModel.zoomScale <= 1.05 ? .accentColor : nil)
                .controlSize(.small)
                .help("Fit Photo to Viewport (Cmd+0)")
                
                Button(action: {
                    viewModel.zoomTo100()
                }) {
                    Text("100%")
                        .font(.caption)
                        .fontWeight(.medium)
                }
                .buttonStyle(.bordered)
                .tint(abs(viewModel.zoomScale - viewModel.zoomScale100) < 0.1 && viewModel.isZoomed ? .accentColor : nil)
                .controlSize(.small)
                .help("Zoom to 100% Physical Pixels (Opt+Cmd+0)")
                
                Button(action: {
                    viewModel.zoomTo200()
                }) {
                    Text("200%")
                        .font(.caption)
                        .fontWeight(.medium)
                }
                .buttonStyle(.bordered)
                .tint(abs(viewModel.zoomScale - (viewModel.zoomScale100 * 2.0)) < 0.25 && viewModel.isZoomed ? .accentColor : nil)
                .controlSize(.small)
                .help("Zoom to 200% Retina Loupe (Double Click Canvas)")
                
                Text(viewModel.zoomReadoutText)
                    .font(.system(size: 11, design: .monospaced))
                    .foregroundColor(.secondary)
                    .frame(minWidth: 54, alignment: .leading)
            }
            
            Divider()
                .frame(height: 16)
            
            // 2. Quick 90-degree Rotate & Flip
            HStack(spacing: 4) {
                Button(action: {
                    viewModel.rotateCounterClockwise()
                }) {
                    Image(systemName: "rotate.left")
                        .font(.caption)
                }
                .buttonStyle(.bordered)
                .controlSize(.small)
                .help("Rotate 90° Counter-Clockwise (Cmd+[)")
                
                Button(action: {
                    viewModel.rotateClockwise()
                }) {
                    Image(systemName: "rotate.right")
                        .font(.caption)
                }
                .buttonStyle(.bordered)
                .controlSize(.small)
                .help("Rotate 90° Clockwise (Cmd+])")
                
                Button(action: {
                    viewModel.toggleFlipHorizontal()
                }) {
                    Image(systemName: "flip.horizontal")
                        .font(.caption)
                }
                .buttonStyle(.bordered)
                .controlSize(.small)
                .tint(viewModel.flipHorizontal ? .accentColor : nil)
                .help("Flip Horizontal")
                
                Button(action: {
                    viewModel.toggleFlipVertical()
                }) {
                    Image(systemName: "arrow.up.and.down.righttriangle.up.righttriangle.down")
                        .font(.caption)
                }
                .buttonStyle(.bordered)
                .controlSize(.small)
                .tint(viewModel.flipVertical ? .accentColor : nil)
                .help("Flip Vertical")
            }
            
            Divider()
                .frame(height: 16)
            
            // Quick Crop Tool Toggle
            Button(action: {
                viewModel.toggleCropTool()
            }) {
                Label(viewModel.isCropToolActive ? "Done Crop (Return)" : "Crop (C)", systemImage: "crop")
                    .font(.caption)
            }
            .buttonStyle(.bordered)
            .tint(viewModel.isCropToolActive ? .accentColor : nil)
            .controlSize(.small)
            .help("Toggle Crop & Straighten Tool (C)")
            
            Divider()
                .frame(height: 16)
            
            // 3. Before / After Comparison Peek
            Button(action: {}) {
                Label("Hold for Original (\\)", systemImage: "eye.fill")
                    .font(.caption)
            }
            .buttonStyle(.bordered)
            .controlSize(.small)
            .simultaneousGesture(
                DragGesture(minimumDistance: 0)
                    .onChanged { _ in viewModel.isShowingOriginal = true }
                    .onEnded { _ in viewModel.isShowingOriginal = false }
            )
            
            // 4. Quick Reset All Edits
            Button(action: {
                viewModel.resetAllSliders()
            }) {
                Label("Reset", systemImage: "arrow.counterclockwise")
                    .font(.caption)
            }
            .buttonStyle(.bordered)
            .controlSize(.small)
            .disabled(!viewModel.hasCustomEdits)
            .help("Reset All Edits to As-Shot (Cmd+Shift+R)")
            
            Spacer()
            
            // 5. Image Format & Dimension Readout
            if let photo = viewModel.selectedPhoto {
                if let raw = viewModel.rawPreviewRecord {
                    Text("\(raw.width) × \(raw.height) • 14-bit RAW")
                        .font(.system(size: 11, design: .monospaced))
                        .foregroundColor(.secondary)
                } else if let img = viewModel.previewImage {
                    let w = Int(img.size.width)
                    let h = Int(img.size.height)
                    let ext = URL(fileURLWithPath: photo.filePath).pathExtension.uppercased()
                    Text("\(w) × \(h) • \(ext)")
                        .font(.system(size: 11, design: .monospaced))
                        .foregroundColor(.secondary)
                }
            }
        }
        .padding(.horizontal, 14)
        .padding(.vertical, 6)
        .background(Color(NSColor.windowBackgroundColor))
        .overlay(
            Rectangle()
                .frame(height: 1)
                .foregroundColor(Color(NSColor.separatorColor)),
            alignment: .top
        )
    }
}

// MARK: - Dedicated Detail Canvas Container
// Evaluated independently by SwiftUI to track live slider and orientation changes at 120 FPS
// without invalidating the parent CanvasView or the background LazyVGrid hierarchy.
struct DetailMetalCanvasContainer: View {
    @Environment(AppViewModel.self) private var viewModel
    let isShowingOriginal: Bool
    
    var body: some View {
        ZStack {
            MetalCanvasView(
                viewModel: viewModel,
                edits: viewModel.currentEdits,
                zoomScale: viewModel.zoomScale,
                panOffset: viewModel.panOffset,
                isShowingOriginal: isShowingOriginal,
                isCropToolActive: viewModel.isCropToolActive,
                isClippingOverlayActive: viewModel.isClippingOverlayActive
            )
            
            if viewModel.isCropToolActive && !isShowingOriginal {
                CropOverlayView()
            }
        }
    }
}

