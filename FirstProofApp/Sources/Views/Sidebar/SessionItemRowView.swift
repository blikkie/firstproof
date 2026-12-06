import SwiftUI
import AppKit
import FirstProofBridge

@MainActor
struct SessionItemRowView: View {
    @Environment(AppViewModel.self) private var viewModel
    let folderPath: String
    @Binding var hoveredFolderPath: String?
    
    private var isAvailable: Bool {
        FileManager.default.fileExists(atPath: folderPath)
    }
    
    private var isActiveScope: Bool {
        viewModel.currentScope == .session(folderPath: folderPath)
    }

    private var isRootSelected: Bool {
        isActiveScope
            && viewModel.activeAlbumId == nil
            && viewModel.activeSmartAlbumId == nil
            && viewModel.ratingFilter == nil
            && viewModel.statusFilter == nil
            && viewModel.cameraFilter == nil
    }
    
    private var isExt: Bool {
        folderPath.hasPrefix("/Volumes/") && !folderPath.hasPrefix("/Volumes/Macintosh HD")
    }
    
    private var folderName: String {
        URL(fileURLWithPath: folderPath).lastPathComponent
    }
    
    var body: some View {
        HStack(spacing: 6) {
            Image(systemName: isActiveScope ? "chevron.down" : "chevron.right")
                .font(.system(size: 9, weight: .bold))
                .foregroundColor(.secondary)
                .frame(width: 10)

            if !isAvailable {
                Image(systemName: "externaldrive.badge.xmark")
                    .foregroundColor(.orange)
                    .font(.caption)
            } else {
                Image(systemName: isExt ? "externaldrive.fill" : "folder.fill")
                    .foregroundColor(isActiveScope ? .accentColor : .secondary)
                    .font(.caption)
            }
            
            VStack(alignment: .leading, spacing: 1) {
                Text(folderName)
                    .font(.subheadline)
                    .fontWeight(isActiveScope ? .semibold : .regular)
                    .lineLimit(1)
                
                if !isAvailable {
                    Text("Drive Disconnected")
                        .font(.caption2)
                        .foregroundColor(.orange)
                }
            }
            
            Spacer()

            if isActiveScope && hoveredFolderPath != folderPath {
                Text("\(viewModel.photos.count)")
                    .font(.caption2)
                    .foregroundColor(.secondary)
            }
            
            if hoveredFolderPath == folderPath {
                Button(action: {
                    viewModel.removeFolder(at: folderPath)
                }) {
                    Image(systemName: "xmark.circle")
                        .font(.caption2)
                        .foregroundColor(.secondary)
                }
                .buttonStyle(.plain)
                .help("Remove Session from Sidebar")
            }
        }
        .padding(.horizontal, 8)
        .padding(.vertical, 6)
        .background(
            isActiveScope
                ? (isRootSelected ? Color.accentColor.opacity(0.18) : Color.secondary.opacity(0.10))
                : (hoveredFolderPath == folderPath ? Color.secondary.opacity(0.08) : Color.clear)
        )
        .cornerRadius(6)
        .contentShape(Rectangle())
        .onTapGesture {
            if isAvailable {
                viewModel.clearAllFilters()
                viewModel.selectScope(.session(folderPath: folderPath))
            }
        }
        .onHover { isHovered in
            hoveredFolderPath = isHovered ? folderPath : nil
        }
        .contextMenu {
            Button("Cull Duplicates...") {
                viewModel.promptCullDuplicates(for: folderPath)
            }
            Divider()
            Button("Import into Main Library...") {
                viewModel.promptImport(from: folderPath)
            }
            Divider()
            Button("Reveal in Finder") {
                NSWorkspace.shared.selectFile(nil, inFileViewerRootedAtPath: folderPath)
            }
            Divider()
            Button("Close Session") {
                viewModel.removeFolder(at: folderPath)
            }
        }
    }
}

