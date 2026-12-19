import Foundation

/// `isRigManifest` (src/package/manifest/manifestValidation.ts; its type is types.ts beside it): a whole package, every
/// field held to its rule. Retains the whole package, including fields unused by the native player.
/// Embedded playback additionally passes the native executable-document boundary.
public struct RigManifestDocument: Sendable {
    public struct SemanticAnchor: Sendable {
        public let name, boneId: String
        public let offsetX, offsetY: Double
    }
    public static let maximumBytes = 32 * 1024 * 1024
    /// `value` is a convenience projection. Use originalData for whole-package serialization,
    /// and semanticAnchors when names may be canonically equivalent Unicode strings.
    public let originalData: Data, value: JSONValue, playbackData: Data?
    public let semanticAnchors: [SemanticAnchor]
    public let capabilityLayers: [RigAssetCapabilities.Layer]
    public let outfit: RigMotionEnvelope.Outfit?

    public init(data: Data) throws {
        guard data.count <= Self.maximumBytes else { throw FigureError.invalid(String(localized: "rigAsset.error.manifestTooLarge", defaultValue: "角色 manifest 不能超过 32 MiB")) }
        let raw = try RigRawJSON.parse(data,maximumDepth: 512)
        let value = try RigHostJSON.convert(raw,as: .raw,check: {})
        let contract = try RigContract.read()
        guard ManifestValidation.validate(value, contract: contract) else { throw FigureError.invalid(String(localized: "rigAsset.error.manifestContents", defaultValue: "角色 manifest 的版本、骨骼、网格、槽位或配置无效")) }
        let retained = RigRetainedFields(raw,shape: RigHostJSON.manifest)
        let boneIDs = Set(value["bones"].array.compactMap { $0["id"].string }.map(ManifestValidation.key))
        guard try ManifestValidation.anchors(retained.anchorValues(host: false),boneIDs: boneIDs) else { throw FigureError.invalid(String(localized: "rigAsset.error.semanticAnchors", defaultValue: "角色语义锚点无效")) }
        try self.init(data: data,validatedValue: value,retained: retained)
    }
    /// Generated source packages use the Rust host contract, not the frontend reader's coercions.
    public init(compiledHostData data: Data, check: () throws -> Void) throws {
        guard data.count <= Self.maximumBytes else { throw RigSourcePackageCompiler.Failure.invalidPackage }
        let input = try RigHostJSON.Input(data: data,shape: RigHostJSON.manifest,check: check)
        try RigHostManifest.validate(input.value,check: check)
        try self.init(data: data,validatedValue: input.value,retained: input.retained,hostOptionNull: true)
    }
    private init(data: Data, validatedValue value: JSONValue, retained: RigRetainedFields, hostOptionNull: Bool = false) throws {
        if let playback = value.object["anime25dPlayback"], !hostOptionNull || playback != .null {
            let bytes = try retained.playbackData() ?? JSONEncoder().encode(playback)
            _ = try RigPlaybackDocument(data: bytes)
            playbackData = bytes
        } else { playbackData = nil }
        originalData = data; self.value = value
        semanticAnchors = try retained.anchorValues(host: hostOptionNull).map { name,a in
            .init(name: name,boneId: a["boneId"].string!,offsetX: ManifestValidation.number(a["offset"]["x"])!,offsetY: ManifestValidation.number(a["offset"]["y"])!)
        }
        capabilityLayers = value["parts"].array.map { .init(id: $0["id"].string!, slot: $0["slot"].string, variant: $0["variant"].string) }
            + value["anime25dPlayback"]["layers"].array.map {
                .init(id: $0["name"].string ?? "", role: $0["role"].string, side: $0["side"].string == "L" ? "left" : $0["side"].string == "R" ? "right" : nil)
            }
        outfit = value.object["outfitProfile"].map { .init(torsoTwistScale: ManifestValidation.number($0["torsoTwistScale"]), secondaryMotionScale: ManifestValidation.number($0["secondaryMotionScale"])) }
    }
}

private enum ManifestValidation {
    // JavaScript identifiers use code-unit equality, not Swift's canonical Unicode equivalence.
    public typealias Key = [UInt16]
    public static func key(_ s: String) -> Key { Array(s.utf16) }
    public static func number(_ v: JSONValue) -> Double? {
        switch v { case .number(let n): return n.isFinite ? n : nil; case .integer(let s): return Double(s); default: return nil }
    }
    public static func record(_ v: JSONValue) -> Bool { if case .object = v { true } else { false } }
    public static func array(_ v: JSONValue) -> [JSONValue]? { if case .array(let a) = v { a } else { nil } }
    public static func bool(_ v: JSONValue) -> Bool { if case .bool = v { true } else { false } }
    public static func range(_ v: JSONValue, _ lo: Double, _ hi: Double) -> Bool { number(v).map { $0 >= lo && $0 <= hi } ?? false }
    public static func positive(_ v: JSONValue) -> Bool { number(v).map { $0 > 0 } ?? false }
    public static func integer(_ v: JSONValue, _ lo: Double, _ hi: Double) -> Bool { range(v,lo,hi) && number(v)!.rounded(.towardZero) == number(v)! }
    public static func point(_ v: JSONValue) -> Bool { record(v) && number(v["x"]) != nil && number(v["y"]) != nil }
    public static func anchors(_ values: [(String,JSONValue)], boneIDs: Set<Key>) -> Bool {
        values.allSatisfy { name,a in !name.isEmpty && name.utf16.count <= 64 && record(a) && a["boneId"].string.map { boneIDs.contains(key($0)) } == true && point(a["offset"]) }
    }
    public static func identifier(_ v: JSONValue, _ ids: inout Set<Key>) -> Bool {
        guard let s = v.string, !RigJS.trim(s).isEmpty else { return false }
        return ids.insert(key(s)).inserted
    }
    public static func references(_ v: JSONValue, _ ids: Set<Key>, maximum: Int) -> [String]? {
        guard let values = array(v), values.count <= maximum else { return nil }
        let strings = values.compactMap(\.string)
        guard strings.count == values.count, Set(strings.map(key)).count == strings.count, strings.allSatisfy({ ids.contains(key($0)) }) else { return nil }
        return strings
    }
    public static func validate(_ v: JSONValue, contract c: JSONValue) -> Bool {
        let limits = c["limits"]
        func limit(_ name: String) -> Int { Int(number(limits[name]) ?? 0) }
        guard record(v), v["schemaVersion"] == c["schemaVersion"], v["quality"].string == "layered-2d",
              positive(v["canvas"]["width"]), positive(v["canvas"]["height"]),
              let textures = array(v["textures"]), let bones = array(v["bones"]), let parts = array(v["parts"]),
              !textures.isEmpty, textures.count <= limit("maxTextures"), !bones.isEmpty, bones.count <= limit("maxBones"), !parts.isEmpty, parts.count <= limit("maxParts"),
              ["clips", "defaultClip", "standardClipLibraryVersion"].allSatisfy({ v[$0] == .null }) else { return false }
        if let ir = v.object["rigIrVersion"], !integer(ir,number(c["minSupportedRigIrVersion"])!,number(c["rigIrVersion"])!) { return false }
        guard let profile = try? RigAssetProfile.read(v) else { return false }
        if let version = v.object["characterAssetContractVersion"], version != profile.contract(in: c)["contractVersion"] { return false }
        if let id = v.object["sourceMasterAssetId"] {
            guard let s = id.string, !RigJS.trim(s).isEmpty, s.utf16.count <= 512 else { return false }
        }
        if let fingerprint = v.object["sourceGenerationFingerprint"] {
            guard let s = fingerprint.string, s.utf8.count == 64, s.utf8.allSatisfy({ (48...57).contains($0) || (65...70).contains($0) || (97...102).contains($0) }) else { return false }
        }
        if let motion = v.object["motionProfile"], !motionProfile(motion) { return false }
        var textureIDs = Set<Key>(), boneIDs = Set<Key>(), partIDs = Set<Key>(), parents: [Key: Key] = [:]
        for t in textures {
            guard record(t), identifier(t["id"], &textureIDs), let url = t["url"].string, !RigJS.trim(url).isEmpty,
                  positive(t["width"]), positive(t["height"]), range(t["width"],0,16384), range(t["height"],0,16384) else { return false }
        }
        for b in bones {
            guard record(b), identifier(b["id"], &boneIDs), b.object["parent"] == .null || b["parent"].string != nil, point(b["pivot"]) else { return false }
            if let parent = b["parent"].string { parents[key(b["id"].string!)] = key(parent) }
        }
        guard parents.values.allSatisfy({ boneIDs.contains($0) }) else { return false }
        for id in boneIDs {
            var visited = Set<Key>(), current: Key? = id
            while let next = current { guard visited.insert(next).inserted else { return false }; current = parents[next] }
        }
        if let anchors = v.object["semanticAnchors"] {
            guard record(anchors), Self.anchors(anchors.object.map { ($0.key,$0.value) },boneIDs: boneIDs) else { return false }
        }
        if let semantics = v.object["semantics"] {
            let roles = Set(c["semanticBoneRoles"].array.compactMap(\.string)), chains = Set(c["semanticChainRoles"].array.compactMap(\.string))
            guard record(semantics), record(semantics["bones"]), record(semantics["chains"]),
                  semantics["bones"].object.allSatisfy({ role, id in roles.contains(role) && id.string.map { boneIDs.contains(key($0)) } == true }),
                  references(semantics["secondaryBoneIds"],boneIDs,maximum: bones.count) != nil else { return false }
            for (role, chain) in semantics["chains"].object {
                guard chains.contains(role), let ids = references(chain,boneIDs,maximum: bones.count), ids.count >= 2 else { return false }
                for i in 1..<ids.count {
                    let a = key(ids[i - 1]), b = key(ids[i])
                    guard parents[a] == b || parents[b] == a else { return false }
                }
            }
        }
        if let spatial = v.object["spatialProfile"] {
            guard record(spatial), let volumes = array(spatial["collisionVolumes"]), volumes.count <= limit("maxCollisionVolumes") else { return false }
            let width = number(v["canvas"]["width"])!, height = number(v["canvas"]["height"])!
            var ids = Set<Key>()
            for volume in volumes {
                guard record(volume), identifier(volume["id"], &ids), volume["boneId"].string.map({ boneIDs.contains(key($0)) }) == true,
                      point(volume["offset"]), point(volume["radius"]), positive(volume["radius"]["x"]), positive(volume["radius"]["y"]),
                      range(volume["radius"]["x"],0,width), range(volume["radius"]["y"],0,height),
                      range(volume["offset"]["x"],-width * 2,width * 2), range(volume["offset"]["y"],-height * 2,height * 2), range(volume["padding"],0,max(width,height)) else { return false }
            }
        }
        if v.object["rigIrVersion"] != nil && (v.object["semantics"] == nil || v.object["spatialProfile"] == nil) { return false }
        var total = 0, variants: [String: Set<String>] = [:]
        for p in parts {
            // Upstream String(textureId) admits numeric IDs too. Preserve that conversion here.
            let texture = p.object["textureId"].map(javascriptString) ?? "undefined"
            guard record(p), identifier(p["id"], &partIDs), textureIDs.contains(key(texture)), number(p["zIndex"]) != nil, range(p["opacity"],0,1),
                  let vertices = array(p["vertices"]), let indices = array(p["indices"]), vertices.count >= 3, vertices.count <= limit("maxVerticesPerPart"),
                  indices.count >= 3, indices.count % 3 == 0 else { return false }
            if p.object["slot"] != nil || p.object["variant"] != nil {
                guard let slot = p["slot"].string, !slot.isEmpty, let variant = p["variant"].string, !variant.isEmpty else { return false }
                if v["rigIrVersion"] == c["rigIrVersion"] {
                    guard c["presentationSlots"][slot]["variants"].array.contains(.string(variant)) else { return false }
                    variants[slot, default: []].insert(variant)
                }
            }
            total += vertices.count
            guard total <= limit("maxTotalVertices"), vertices.allSatisfy({ vertex($0,bones: bones.count) }), indices.allSatisfy({ integer($0,0,Double(vertices.count - 1)) }) else { return false }
        }
        for (slot, values) in variants { guard let fallback = c["presentationSlots"][slot]["fallback"].string, values.contains(fallback) else { return false } }
        if let outfit = v.object["outfitProfile"] {
            let allowed: Set<String> = ["fitted","short-skirt","long-skirt","long-coat","wide-sleeve","cape","armor"]
            guard record(outfit), let topologies = array(outfit["topologies"]), !topologies.isEmpty, topologies.count <= allowed.count else { return false }
            let names = topologies.compactMap(\.string)
            guard names.count == topologies.count, Set(names).count == names.count, names.allSatisfy(allowed.contains),
                  references(outfit["secondaryPartIds"],partIDs,maximum: limit("maxParts")) != nil else { return false }
            if let scale = outfit.object["torsoTwistScale"], !range(scale,0.25,1) { return false }
            if let scale = outfit.object["secondaryMotionScale"], !range(scale,0.2,1) { return false }
        }
        return true
    }
    public static func vertex(_ v: JSONValue, bones: Int) -> Bool {
        guard record(v), point(v["position"]), point(v["uv"]), let joints = array(v["joints"]), joints.count == 4, let weights = array(v["weights"]), weights.count == 4,
              joints.allSatisfy({ integer($0,0,Double(bones - 1)) }), weights.allSatisfy({ range($0,0,1) }) else { return false }
        return abs(weights.reduce(0) { $0 + number($1)! } - 1) <= 0.002
    }
    public static func motionProfile(_ v: JSONValue) -> Bool {
        let b = v["breath"], k = v["blink"], s = v["secondary"]
        return record(v) && integer(v["seed"],0,4294967295) && record(b) && record(k) && record(s)
            && range(b["minFrequencyHz"],0.05,2) && range(b["maxFrequencyHz"],number(b["minFrequencyHz"]) ?? .infinity,2) && range(b["amplitude"],0,0.05)
            && range(k["minIntervalSeconds"],0.5,30) && range(k["maxIntervalSeconds"],number(k["minIntervalSeconds"]) ?? .infinity,30)
            && range(k["durationSeconds"],0.05,1) && range(k["doubleChance"],0,1) && bool(s["enabled"])
            && range(s["frequencyHz"],0.1,12) && range(s["dampingRatio"],0.05,3) && range(s["response"],0,2)
    }
    static func javascriptString(_ v: JSONValue) -> String {
        switch v {
        case .string(let s): return s
        case .null: return "null"
        case .bool(let b): return b ? "true" : "false"
        case .number(let n): return RigJS.number(n)
        case .integer(let s): return RigJS.number(Double(s) ?? .nan)
        case .object: return "[object Object]"
        case .array(let a): return a.map { $0 == .null ? "" : javascriptString($0) }.joined(separator: ",")
        }
    }
}
