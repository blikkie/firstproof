import Foundation
import FirstProofBridge

@MainActor
public enum PhotoMetadataFormatting {
    private static let fileSizeFormatter: ByteCountFormatter = {
        let bcf = ByteCountFormatter()
        bcf.allowedUnits = [.useAll]
        bcf.countStyle = .file
        return bcf
    }()

    private static let mediumDateFormatter: DateFormatter = {
        let formatter = DateFormatter()
        formatter.dateStyle = .medium
        formatter.timeStyle = .short
        return formatter
    }()

    public static func formatFileSize(_ bytes: Int64) -> String {
        guard bytes > 0 else { return "—" }
        return fileSizeFormatter.string(fromByteCount: bytes)
    }

    public static func formatByteCount(_ bytes: Int64) -> String {
        fileSizeFormatter.string(fromByteCount: bytes)
    }

    public static func formatDate(_ date: Date) -> String {
        mediumDateFormatter.string(from: date)
    }

    public static func formatTimestamp(_ timestamp: Int64) -> String {
        formatDate(Date(timeIntervalSince1970: TimeInterval(timestamp)))
    }

    public static func xmpSidecarStatus(for photo: PhotoRecord) -> String {
        let basePath = photo.filePath
        let stemXmp = URL(fileURLWithPath: basePath).deletingPathExtension().appendingPathExtension("xmp")
        let extXmp = URL(fileURLWithPath: basePath.appending(".xmp"))

        let fm = FileManager.default
        let checkPath: URL? = fm.fileExists(atPath: extXmp.path)
            ? extXmp
            : (fm.fileExists(atPath: stemXmp.path) ? stemXmp : nil)

        if let path = checkPath,
           let attrs = try? fm.attributesOfItem(atPath: path.path),
           let size = attrs[.size] as? Int64 {
            return "Synchronized (\(fileSizeFormatter.string(fromByteCount: size)))"
        }

        return photo.hasXmp ? "Synchronized (.xmp)" : "Embedded / Pending"
    }
}
