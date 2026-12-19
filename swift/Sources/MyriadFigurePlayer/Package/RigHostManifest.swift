import Foundation

/// rig.rs:266. The typed host contract is separate from the JavaScript manifest reader.
/// Compile results pass this gate before the stricter native executable-playback boundary.
public enum RigHostManifest {
    public typealias Bone = RigSourcePackageCompiler.Bone
    public typealias Part = RigSourceSkinning.Part
    public typealias Key = [UInt8]
    public struct Size: Codable { public let width, height: Float }
    public struct Texture: Codable { public let id, url: String, width, height: UInt32 }
    public enum Quality: String, Codable { case layered2d = "layered-2d" }
    public struct Document: Codable {
        public let schemaVersion: UInt8, characterAssetContractVersion: UInt16?
        public var rigIrVersion: UInt16?
        public let profile: RigAssetProfile
        public let sourceMasterAssetId, sourceGenerationFingerprint: String?
        public let quality: Quality, canvas: Size, textures: [Texture], bones: [Bone], parts: [Part]
        public var motionProfile: RigSourceOptions.Motion?, outfitProfile: RigSourceOptions.Outfit?
        public var semantics: RigSourceOptions.Semantics?, spatialProfile: RigSourceOptions.Spatial?
        public let anime25dPlayback: JSONValue?
        // serde(default) applies only to an absent map; an explicit null is a decode error.
        public var semanticAnchors: [String:RigSourceOptions.Anchor]
        public enum CodingKeys: String, CodingKey {
            case schemaVersion, rigIrVersion, characterAssetContractVersion, profile, sourceMasterAssetId, sourceGenerationFingerprint, quality, canvas, textures, bones, parts, motionProfile, outfitProfile, semantics, spatialProfile, anime25dPlayback, semanticAnchors
        }
        public init(from decoder: Decoder) throws {
            let c = try decoder.container(keyedBy: CodingKeys.self)
            schemaVersion = try c.decode(UInt8.self,forKey: .schemaVersion)
            rigIrVersion = try c.decodeIfPresent(UInt16.self,forKey: .rigIrVersion)
            characterAssetContractVersion = try c.decodeIfPresent(UInt16.self,forKey: .characterAssetContractVersion)
            profile = try c.contains(.profile) ? c.decode(RigAssetProfile.self,forKey: .profile) : .bust
            sourceMasterAssetId = try c.decodeIfPresent(String.self,forKey: .sourceMasterAssetId)
            sourceGenerationFingerprint = try c.decodeIfPresent(String.self,forKey: .sourceGenerationFingerprint)
            quality = try c.decode(Quality.self,forKey: .quality); canvas = try c.decode(Size.self,forKey: .canvas)
            textures = try c.decode([Texture].self,forKey: .textures); bones = try c.decode([Bone].self,forKey: .bones); parts = try c.decode([Part].self,forKey: .parts)
            motionProfile = try c.decodeIfPresent(RigSourceOptions.Motion.self,forKey: .motionProfile)
            outfitProfile = try c.decodeIfPresent(RigSourceOptions.Outfit.self,forKey: .outfitProfile)
            semantics = try c.decodeIfPresent(RigSourceOptions.Semantics.self,forKey: .semantics)
            spatialProfile = try c.decodeIfPresent(RigSourceOptions.Spatial.self,forKey: .spatialProfile)
            anime25dPlayback = try c.decodeIfPresent(JSONValue.self,forKey: .anime25dPlayback)
            semanticAnchors = try c.contains(.semanticAnchors) ? c.decode([String:RigSourceOptions.Anchor].self,forKey: .semanticAnchors) : [:]
        }
        public func encode(to encoder: Encoder) throws {
            var c = encoder.container(keyedBy: CodingKeys.self)
            try c.encode(schemaVersion,forKey: .schemaVersion); try c.encodeIfPresent(rigIrVersion,forKey: .rigIrVersion)
            try c.encodeIfPresent(characterAssetContractVersion,forKey: .characterAssetContractVersion)
            if profile != .bust { try c.encode(profile,forKey: .profile) }
            try c.encodeIfPresent(sourceMasterAssetId,forKey: .sourceMasterAssetId); try c.encodeIfPresent(sourceGenerationFingerprint,forKey: .sourceGenerationFingerprint)
            try c.encode(quality,forKey: .quality); try c.encode(canvas,forKey: .canvas); try c.encode(textures,forKey: .textures); try c.encode(bones,forKey: .bones); try c.encode(parts,forKey: .parts)
            try c.encodeIfPresent(motionProfile,forKey: .motionProfile); try c.encodeIfPresent(outfitProfile,forKey: .outfitProfile)
            if !semanticAnchors.isEmpty { try c.encode(semanticAnchors,forKey: .semanticAnchors) }
            try c.encodeIfPresent(semantics,forKey: .semantics); try c.encodeIfPresent(spatialProfile,forKey: .spatialProfile); try c.encodeIfPresent(anime25dPlayback,forKey: .anime25dPlayback)
        }

    }
    public enum Failure: Error, Equatable { case schemaVersion, canvas, assetContract, bones, identifier, hierarchy, mesh, weights, semantics, playback }
    public static func validate(_ value: JSONValue, check: () throws -> Void = {}) throws {
        try check()
        try validate(decode(value),check: check)
    }
    public static func decode(_ value: JSONValue) throws -> Document {
        try RigSourcePackageCompiler.decode(Document.self,RigHostJSON.normalize(value,as: RigHostJSON.manifest))
    }
    public static func validate(_ d: Document, check: () throws -> Void = {}) throws {
        try check()
        let c = try RigContract.read()
        func limit(_ key: String) -> Int { Int(RigSourcePackageCompiler.number(c["limits"][key])) }
        guard Int(d.schemaVersion) == Int(RigSourcePackageCompiler.number(c["schemaVersion"])) else { throw Failure.schemaVersion }
        if let version = d.rigIrVersion {
            guard version >= UInt16(RigSourcePackageCompiler.number(c["minSupportedRigIrVersion"])), version <= UInt16(RigSourcePackageCompiler.number(c["rigIrVersion"])) else { throw Failure.semantics }
        }
        if let version = d.characterAssetContractVersion, version != UInt16(RigSourcePackageCompiler.number(d.profile.contract(in: c)["contractVersion"])) { throw Failure.assetContract }
        if let id = d.sourceMasterAssetId, RigSourcePackageCompiler.rustTrim(id).isEmpty || id.utf8.count > 512 { throw Failure.assetContract }
        if let id = d.sourceGenerationFingerprint, id.utf8.count != 64 || !id.utf8.allSatisfy({ (48...57).contains($0) || (65...70).contains($0) || (97...102).contains($0) }) { throw Failure.assetContract }
        let w = d.canvas.width, h = d.canvas.height
        guard w.isFinite, h.isFinite, w > 0, h > 0 else { throw Failure.canvas }
        if let playback = d.anime25dPlayback, !RigHostPlaybackValidation.validate(playback) { throw Failure.playback }
        guard !d.bones.isEmpty, d.bones.count <= limit("maxBones") else { throw Failure.bones }
        guard !d.textures.isEmpty, d.textures.count <= limit("maxTextures"), !d.parts.isEmpty, d.parts.count <= limit("maxParts"), d.parts.reduce(0, { $0 + $1.vertices.count }) <= limit("maxTotalVertices") else { throw Failure.mesh }
        let textures = try unique(d.textures.map(\.id)), bones = try unique(d.bones.map(\.id)); _ = try unique(d.parts.map(\.id))
        guard d.textures.allSatisfy({ !RigSourcePackageCompiler.rustTrim($0.url).isEmpty && $0.width > 0 && $0.height > 0 && $0.width <= 16384 && $0.height <= 16384 }) else { throw Failure.mesh }
        var parents: [Key:Key] = [:]
        for b in d.bones {
            try check()
            guard RigSourceSkinning.finite(b.pivot) else { throw Failure.hierarchy }
            if let p = b.parent { guard key(p) != key(b.id), bones.contains(key(p)) else { throw Failure.hierarchy }; parents[key(b.id)] = key(p) }
        }
        for bone in bones {
            var seen = Set<Key>(), cursor: Key? = bone
            while let current = cursor { guard seen.insert(current).inserted else { throw Failure.hierarchy }; cursor = parents[current] }
        }
        for p in d.parts {
            try check()
            guard textures.contains(key(p.textureId)), p.vertices.count >= 3, p.vertices.count <= limit("maxVerticesPerPart"), p.indices.count >= 3, p.indices.count % 3 == 0,
                  p.opacity.isFinite, (0...1).contains(p.opacity), (p.slot == nil) == (p.variant == nil),
                  [p.slot,p.variant].compactMap({ $0 }).allSatisfy({ !RigSourcePackageCompiler.rustTrim($0).isEmpty && $0.utf8.count <= 64 }),
                  p.indices.allSatisfy({ Int($0) < p.vertices.count }) else { throw Failure.mesh }
            for (i,v) in p.vertices.enumerated() {
                if i % 256 == 0 { try check() }
                guard RigSourceSkinning.finite(v.position), RigSourceSkinning.finite(v.uv), v.joints.count == 4, v.weights.count == 4,
                      v.joints.allSatisfy({ Int($0) < d.bones.count }), v.weights.allSatisfy({ $0.isFinite && (0...1).contains($0) }), abs(v.weights.reduce(Float(0),+) - 1) <= 0.002 else { throw Failure.weights }
            }
        }
        if (d.rigIrVersion ?? 0) >= 3 { try presentation(d.parts,contract: c) }
        if let p = d.motionProfile { try RigSourceOptions.validateMotion(p) }
        if let p = d.outfitProfile { try RigSourceOptions.validateOutfit(p,parts: d.parts,contract: c) }
        try RigSourceOptions.validateAnchors(d.semanticAnchors,bones: d.bones,width: w,height: h)
        if let p = d.semantics { try RigSourceOptions.validateSemantics(p,bones: d.bones,contract: c) }
        guard d.rigIrVersion == nil || (d.semantics != nil && d.spatialProfile != nil) else { throw Failure.semantics }
        if let p = d.spatialProfile { try RigSourceOptions.validateSpatial(p,bones: d.bones,width: w,height: h,contract: c) }
        try check()
    }
    public static func key(_ s: String) -> Key { Array(s.utf8) }
    public static func unique(_ values: [String]) throws -> Set<Key> {
        var ids = Set<Key>()
        for id in values { guard !RigSourcePackageCompiler.rustTrim(id).isEmpty, ids.insert(key(id)).inserted else { throw Failure.identifier } }
        return ids
    }
    public static func presentation(_ parts: [Part], contract: JSONValue) throws {
        var variants: [String:Set<String>] = [:]
        for p in parts {
            if let slot = p.slot, let variant = p.variant {
                guard contract["presentationSlots"][slot]["variants"].array.contains(.string(variant)) else { throw Failure.mesh }
                variants[slot,default: []].insert(variant)
            }
        }
        for (slot,values) in variants { guard let fallback = contract["presentationSlots"][slot]["fallback"].string, values.contains(fallback) else { throw Failure.mesh } }
    }
}
