import Foundation
import ImageIO
import CoreGraphics

/// Consumes only the fields needed for a neutral preview, read from a package of version 7, 8 or 9 in version 8's form
/// (RigPackageFormat). The original document is retained verbatim.
public struct RigPreviewDocument: Sendable {
    // Keep document-space bounds at JSON precision through validation; convert at the GPU boundary.
    public struct Size: Decodable, Sendable { public let width: Double; public let height: Double }
    public struct Rect: Decodable, Sendable { public let x: Float; public let y: Float; public let w: Float; public let h: Float }
    public struct Layer: Decodable, Sendable {
        public let name: String
        public let role: String
        public let group: String
        public let phys: String?
        public let fade: String?
        public let side: String?
        public let x: Float; public let y: Float; public let w: Float; public let h: Float
        public let atlas: Rect
        public var isWhite: Bool { name.hasPrefix("eyewhite") || role == "eye-silly-white" }
        public var isIris: Bool { name.hasPrefix("irides") || role == "iris-silly" || role == "lovestruck-heart" }
        public var neutralOpacity: Float { fade == nil || fade == "eyeOpen" || fade == "mouthClose" ? 1 : 0 }
        public var retainedWhite: Bool { name.hasPrefix("eyewhite") }
    }
    /// The version the package is written in; every field here is read in version 8's form.
    public let version: RigPackageFormat.Version
    /// The package in version 8's form, as the typed readers decode it (a version 8 or 9 package's own bytes).
    public let currentData: Data
    public let pixelCanvas: Size
    public let layers: [Layer]
    public let anchors: RigBodyAnchors?
    public let shellProfile: RigShellProfile?
    public let chestProfile: RigChestProfile?
    public let mouthProfile: RigMouthProfile?
    private struct Content: Decodable {
        public let pixelCanvas: Size, layers: [Layer], anchors: RigBodyAnchors?
        public let shellProfile: RigShellProfile?, chestProfile: RigChestProfile?, mouthProfile: RigMouthProfile?
    }

    public init(data: Data) throws {
        guard data.count <= 4 * 1024 * 1024 else { throw FigureError.invalid(String(localized: "rigAsset.error.playbackTooLarge", defaultValue: "播放数据不能超过 4 MiB")) }
        // The version, and the identity it asks for, before anything is read in version 8's form.
        let read = try RigPackageFormat.read(data: data)
        let content = try JSONDecoder().decode(Content.self, from: read.current)
        version = read.version; currentData = read.current
        pixelCanvas = content.pixelCanvas; layers = content.layers; anchors = content.anchors
        shellProfile = content.shellProfile; chestProfile = content.chestProfile; mouthProfile = content.mouthProfile
        guard [pixelCanvas.width, pixelCanvas.height].allSatisfy({ $0 >= 1 && $0 <= 8192 }),
              !layers.isEmpty, layers.count <= 512 else { throw FigureError.invalid(String(localized: "rigAsset.error.canvasLayerCount", defaultValue: "画布或图层数量无效")) }
        try anchors?.validate()
        try shellProfile?.validate(canvasWidth: Double(pixelCanvas.width), canvasHeight: Double(pixelCanvas.height))
        try chestProfile?.validate(canvasWidth: Double(pixelCanvas.width), canvasHeight: Double(pixelCanvas.height))
        try mouthProfile?.validate(canvasWidth: Double(pixelCanvas.width), canvasHeight: Double(pixelCanvas.height))
        let fades: Set<String> = ["accentNotes","accentQuestion","accentSleep","accentSparkle","accentBlush","eyeOpen", "eyeClose", "eyeDizzy", "eyeSqueeze", "eyeCry", "eyeSilly", "lovestruckHeart", "lovestruckFace", "lovestruckDrool", "maniacEyeShadow", "maniacMouthShadow", "angerMark", "speechlessSweat", "mouthOpen", "mouthWide", "mouthRound", "mouthNarrow", "mouthClose", "mouthCry", "mouthManiac", "mouthSilly",
                                   // Gesture arm layers (types.ts), shown by RigGestureArms.
                                   "armVariant"]
        let bound = Float(max(pixelCanvas.width, pixelCanvas.height) * 16)
        for layer in layers {
            let r = layer.atlas
            guard [layer.x, layer.y, layer.w, layer.h].allSatisfy({ $0.isFinite && abs($0) <= bound }),
                  layer.w > 0, layer.h > 0, [r.x, r.y, r.w, r.h].allSatisfy(\.isFinite),
                  r.x >= 0, r.y >= 0, r.w > 0, r.h > 0, r.x + r.w <= 1.000001, r.y + r.h <= 1.000001,
                  layer.group == "head" || layer.group == "body", layer.side == nil || layer.side == "L" || layer.side == "R",
                  layer.fade == nil || fades.contains(layer.fade!) else { throw FigureError.invalid(String(localized: "rigAsset.error.playbackLayerGeometry", defaultValue: "播放图层的几何、图集或标记无效")) }
        }
    }
}

/// A package's two files, read as the web's player reads them: of a manifest only the playback has to be sound. Whether
/// the rest of it is a whole package is the host's to ask (`RigManifestDocument(data:)`, as `isRigManifest` on the web).
public struct RigPreviewAsset: Sendable {
    public let document: RigPreviewDocument
    /// The manifest as a validated whole package; nil when a playback alone was given, or a manifest that is not a whole
    /// package (`unvalidatedManifestData`), which is played all the same.
    public let manifest: RigManifestDocument?
    /// The manifest's bytes as they came, NOT validated beyond the playback in them: fields of a whole package may be
    /// missing or wrong. Nil when a playback alone was given.
    public let unvalidatedManifestData: Data?
    /// How far her clothes let her twist and swing her arms: the manifest's `outfitProfile` as the web's player reads it,
    /// a whole package or not (a scale that is no number is as if not there; the motion's envelope keeps them in range).
    public let outfit: RigMotionEnvelope.Outfit?
    /// What her chest is weighted by: the manifest's fields, not validated but in a whole package.
    let manifestFields: JSONValue?
    public let playbackData: Data
    public let atlasData: Data
    public let width: Int
    public let height: Int
    /// RGBA8 premultiplied, top row first; matches the premultiplied upstream atlas pipeline.
    public let pixels: Data

    public init(playbackData: Data, atlasData: Data) throws {
        guard playbackData.count <= RigManifestDocument.maximumBytes else { throw FigureError.invalid(String(localized: "rigAsset.error.assetTooLarge", defaultValue: "2.5D 资源超过大小限制")) }
        let input = try JSONDecoder().decode(JSONValue.self, from: playbackData)
        let actualPlayback: Data
        if input.object["schemaVersion"] != nil || input.object["anime25dPlayback"] != nil {
            let playback: Data?
            if let package = try? RigManifestDocument(data: playbackData) {
                manifest = package; outfit = package.outfit; manifestFields = package.value; playback = package.playbackData
            } else {
                let raw = try RigRawJSON.parse(playbackData, maximumDepth: 512), fields = try RigHostJSON.convert(raw, as: .raw, check: {})
                manifest = nil; manifestFields = fields
                outfit = fields.object["outfitProfile"].map { .init(torsoTwistScale: $0["torsoTwistScale"].finiteNumber, secondaryMotionScale: $0["secondaryMotionScale"].finiteNumber) }
                playback = try RigRetainedFields(raw, shape: RigHostJSON.manifest).playbackData()
                // The playback is held to all a whole package's is (`RigManifestDocument`), and says what is wrong with it.
                if let playback { _ = try RigPlaybackDocument(data: playback) }
            }
            guard let playback else { throw FigureError.invalid(String(localized: "rigAsset.error.manifestNoPlayback", defaultValue: "角色 manifest 缺少播放数据")) }
            unvalidatedManifestData = playbackData; actualPlayback = playback
        } else { manifest = nil; unvalidatedManifestData = nil; outfit = nil; manifestFields = nil; actualPlayback = playbackData }
        document = try RigPreviewDocument(data: actualPlayback)
        guard atlasData.count <= 128 * 1024 * 1024,
              let source = CGImageSourceCreateWithData(atlasData as CFData, [kCGImageSourceShouldCache: false] as CFDictionary),
              CGImageSourceGetCount(source) == 1,
              let properties = CGImageSourceCopyPropertiesAtIndex(source, 0, nil) as? [CFString: Any],
              let w = properties[kCGImagePropertyPixelWidth] as? Int,
              let h = properties[kCGImagePropertyPixelHeight] as? Int,
              w > 0, h > 0, w <= 8192, h <= 8192,
              let image = CGImageSourceCreateImageAtIndex(source, 0, [kCGImageSourceShouldCacheImmediately: true] as CFDictionary)
        else { throw FigureError.invalid(String(localized: "rigAsset.error.atlasLimits", defaultValue: "图集须为单张图片，最大 8192 × 8192、128 MiB")) }
        var bytes = Data(count: w * h * 4)
        let converted = bytes.withUnsafeMutableBytes { buffer -> Bool in
            guard let context = CGContext(data: buffer.baseAddress, width: w, height: h, bitsPerComponent: 8, bytesPerRow: w * 4,
                                          space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue | CGBitmapInfo.byteOrder32Big.rawValue) else { return false }
            context.draw(image, in: CGRect(x: 0, y: 0, width: w, height: h))
            return true
        }
        guard converted else { throw FigureError.invalid(String(localized: "rigAsset.error.atlasDecode", defaultValue: "无法解码图集")) }
        self.playbackData = actualPlayback; self.atlasData = atlasData
        width = w; height = h; pixels = bytes
    }

    public static func load(directory: URL) throws -> Self {
        let manifestURL = directory.appendingPathComponent("manifest.json")
        // The preserved manifest is authoritative; never fall back to a stale extracted playback after corruption.
        let hasManifest = FileManager.default.fileExists(atPath: manifestURL.path)
        return try Self(playbackData: read(hasManifest ? manifestURL : directory.appendingPathComponent("playback.json"), limit: hasManifest ? RigManifestDocument.maximumBytes : 4 * 1024 * 1024),
                        atlasData: read(directory.appendingPathComponent("atlas.image"), limit: 128 * 1024 * 1024))
    }

    /// A native-owned package, not a claim about the upstream export container format. A manifest is kept byte for byte,
    /// a whole package or not.
    public static func importFiles(playback: URL, atlas: URL, root: URL) throws -> URL {
        let asset = try Self(playbackData: read(playback, limit: RigManifestDocument.maximumBytes), atlasData: read(atlas, limit: 128 * 1024 * 1024))
        let directory = root.appendingPathComponent(UUID().uuidString, isDirectory: true)
        do {
            try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
            try asset.playbackData.write(to: directory.appendingPathComponent("playback.json"), options: .atomic)
            if let manifest = asset.unvalidatedManifestData { try manifest.write(to: directory.appendingPathComponent("manifest.json"), options: .atomic) }
            try asset.atlasData.write(to: directory.appendingPathComponent("atlas.image"), options: .atomic)
            return directory
        } catch { try? FileManager.default.removeItem(at: directory); throw error }
    }

    private static func read(_ url: URL, limit: Int) throws -> Data {
        let handle = try FileHandle(forReadingFrom: url); defer { try? handle.close() }
        let bytes = try handle.read(upToCount: limit + 1) ?? Data()
        guard bytes.count <= limit else { throw FigureError.invalid(String(localized: "rigAsset.error.assetTooLarge", defaultValue: "2.5D 资源超过大小限制")) }
        return bytes
    }
}
