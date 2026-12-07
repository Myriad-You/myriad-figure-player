import Foundation

// The package's own records and the checks a package must pass, shared by the reader here and an app's
// compiler (which extends these namespaces with what makes a package). merope_rig.rs:628, rig.rs:787–837.

/// Typed serde-equivalent options for merope_rig.rs:628 and rig.rs:787–832.
public enum RigSourceOptions {
    public typealias Point = RigSourceSkinning.Point
    public typealias Bone = RigSourcePackageCompiler.Bone
    public typealias Part = RigSourceSkinning.Part
    public struct Breath: Codable { public var minFrequencyHz, maxFrequencyHz, amplitude: Float }
    public struct Blink: Codable { public var minIntervalSeconds, maxIntervalSeconds, durationSeconds, doubleChance: Float }
    public struct Secondary: Codable { public var enabled: Bool; public var frequencyHz, dampingRatio, response: Float }
    public struct Motion: Codable { public var seed: UInt32, breath: Breath, blink: Blink, secondary: Secondary }
    public struct Outfit: Codable {
        public var topologies, secondaryPartIds: [String]
        public var torsoTwistScale, secondaryMotionScale: Float
        public enum CodingKeys: String, CodingKey { case topologies, secondaryPartIds, torsoTwistScale, secondaryMotionScale }
        public init(from decoder: Decoder) throws {
            let c = try decoder.container(keyedBy: CodingKeys.self)
            topologies = try c.decode([String].self,forKey: .topologies); secondaryPartIds = try c.decode([String].self,forKey: .secondaryPartIds)
            torsoTwistScale = try c.contains(.torsoTwistScale) ? c.decode(Float.self,forKey: .torsoTwistScale) : 1
            secondaryMotionScale = try c.contains(.secondaryMotionScale) ? c.decode(Float.self,forKey: .secondaryMotionScale) : 1
        }
    }
    public struct Semantics: Codable {
        public var bones: [String:String], chains: [String:[String]], secondaryBoneIds: [String]
        public enum CodingKeys: String, CodingKey { case bones, chains, secondaryBoneIds }
        public init(from decoder: Decoder) throws {
            let c = try decoder.container(keyedBy: CodingKeys.self)
            bones = try c.contains(.bones) ? c.decode([String:String].self,forKey: .bones) : [:]
            chains = try c.contains(.chains) ? c.decode([String:[String]].self,forKey: .chains) : [:]
            secondaryBoneIds = try c.contains(.secondaryBoneIds) ? c.decode([String].self,forKey: .secondaryBoneIds) : []
        }
    }
    public struct Anchor: Codable { public var boneId: String, offset: Point
        public init(boneId: String, offset: Point) { self.boneId = boneId; self.offset = offset }
    }
    public struct Volume: Codable {
        public var id, boneId: String, offset, radius: Point, padding: Float
        public enum CodingKeys: String, CodingKey { case id, boneId, offset, radius, padding }
        public init(from decoder: Decoder) throws {
            let c = try decoder.container(keyedBy: CodingKeys.self)
            id = try c.decode(String.self,forKey: .id); boneId = try c.decode(String.self,forKey: .boneId)
            offset = try c.decode(Point.self,forKey: .offset); radius = try c.decode(Point.self,forKey: .radius)
            padding = try c.contains(.padding) ? c.decode(Float.self,forKey: .padding) : 0
        }
    }
    public struct Spatial: Codable {
        public var collisionVolumes: [Volume]
        public enum CodingKeys: String, CodingKey { case collisionVolumes }
        public init(from decoder: Decoder) throws {
            let c = try decoder.container(keyedBy: CodingKeys.self)
            collisionVolumes = try c.contains(.collisionVolumes) ? c.decode([Volume].self,forKey: .collisionVolumes) : []
        }
    }

    public static func validateMotion(_ m: Motion) throws {
        guard inRange(m.breath.minFrequencyHz,0.05,2), inRange(m.breath.maxFrequencyHz,m.breath.minFrequencyHz,2), inRange(m.breath.amplitude,0,0.05),
              inRange(m.blink.minIntervalSeconds,0.5,30), inRange(m.blink.maxIntervalSeconds,m.blink.minIntervalSeconds,30), inRange(m.blink.durationSeconds,0.05,1), inRange(m.blink.doubleChance,0,1),
              inRange(m.secondary.frequencyHz,0.1,12), inRange(m.secondary.dampingRatio,0.05,3), inRange(m.secondary.response,0,2) else { throw Failure.motion }
    }
    public static func validateOutfit(_ outfit: Outfit, parts: [Part], contract: JSONValue) throws {
        let allowed = Set(["fitted","short-skirt","long-skirt","long-coat","wide-sleeve","cape","armor"]), partIDs = Set(parts.map { bytes($0.id) })
        guard !outfit.topologies.isEmpty, outfit.topologies.count <= 7, Set(outfit.topologies).count == outfit.topologies.count, outfit.topologies.allSatisfy(allowed.contains),
              uniqueReferences(outfit.secondaryPartIds,ids: partIDs,maximum: Int(RigSourcePackageCompiler.number(contract["limits"]["maxParts"]))),
              outfit.secondaryPartIds.allSatisfy({ !RigSourcePackageCompiler.rustTrim($0).isEmpty }), inRange(outfit.torsoTwistScale,0.25,1), inRange(outfit.secondaryMotionScale,0.2,1) else { throw Failure.outfit }
    }
    public static func validateSemantics(_ semantics: Semantics, bones: [Bone], contract: JSONValue) throws {
        let roles = Set(contract["semanticBoneRoles"].array.compactMap(\.string)), chains = Set(contract["semanticChainRoles"].array.compactMap(\.string)), boneIDs = Set(bones.map { bytes($0.id) })
        var parents: [[UInt8]:[UInt8]] = [:]
        for bone in bones { if let parent = bone.parent { parents[bytes(bone.id)] = bytes(parent) } }
        guard semantics.bones.allSatisfy({ roles.contains($0.key) && boneIDs.contains(bytes($0.value)) }),
              uniqueReferences(semantics.secondaryBoneIds,ids: boneIDs,maximum: bones.count) else { throw Failure.semantics }
        for (role,chain) in semantics.chains {
            guard chains.contains(role), chain.count >= 2, uniqueReferences(chain,ids: boneIDs,maximum: bones.count),
                  (1..<chain.count).allSatisfy({ i in let a = bytes(chain[i - 1]), b = bytes(chain[i]); return parents[a] == b || parents[b] == a }) else { throw Failure.semantics }
        }
    }
    public static func validateAnchors(_ anchors: [String:Anchor], bones: [Bone], width: Float, height: Float) throws {
        let boneIDs = Set(bones.map { bytes($0.id) })
        guard anchors.allSatisfy({ name,a in !RigSourcePackageCompiler.rustTrim(name).isEmpty && name.utf8.count <= 64 && boneIDs.contains(bytes(a.boneId)) && bounded(a.offset,width * 2,height * 2) }) else { throw Failure.anchors }
    }
    public static func validateSpatial(_ spatial: Spatial, bones: [Bone], width: Float, height: Float, contract: JSONValue) throws {
        let volumes = spatial.collisionVolumes, boneIDs = Set(bones.map { bytes($0.id) })
        guard volumes.count <= Int(RigSourcePackageCompiler.number(contract["limits"]["maxCollisionVolumes"])), Set(volumes.map { bytes($0.id) }).count == volumes.count,
              volumes.allSatisfy({ v in !RigSourcePackageCompiler.rustTrim(v.id).isEmpty && v.id.utf8.count <= 64 && boneIDs.contains(bytes(v.boneId)) && bounded(v.offset,width * 2,height * 2) && inRange(v.radius.x,0,width) && v.radius.x > 0 && inRange(v.radius.y,0,height) && v.radius.y > 0 && inRange(v.padding,0,max(width,height)) }) else { throw Failure.spatial }
    }
    public enum Failure: Error, Equatable { case motion, outfit, semantics, anchors, spatial }
    public static func bytes(_ s: String) -> [UInt8] { Array(s.utf8) }
    public static func inRange(_ value: Float, _ lower: Float, _ upper: Float) -> Bool { value.isFinite && value >= lower && value <= upper }
    public static func bounded(_ point: Point, _ x: Float, _ y: Float) -> Bool { point.x.isFinite && point.y.isFinite && abs(point.x) <= x && abs(point.y) <= y }
    public static func uniqueReferences(_ values: [String], ids: Set<[UInt8]>, maximum: Int) -> Bool { values.count <= maximum && Set(values.map(bytes)).count == values.count && values.allSatisfy { ids.contains(bytes($0)) } }
}

public enum RigSourcePackageCompiler {
    public typealias Point = RigSourceSkinning.Point
    public struct Bone: Codable { public var id: String, parent: String?, pivot: Point
        public enum CodingKeys: String, CodingKey { case id, parent, pivot }
        public init(id: String, parent: String?, pivot: Point) { self.id = id; self.parent = parent; self.pivot = pivot }
        public func encode(to encoder: Encoder) throws { var c = encoder.container(keyedBy: CodingKeys.self); try c.encode(id,forKey: .id); try c.encode(parent,forKey: .parent); try c.encode(pivot,forKey: .pivot) }
    }
    public enum Failure: Error, Equatable { case assetContract, boneHierarchy, identifier, invalidPackage }
    public static func decode<T: Decodable>(_ type: T.Type, _ v: JSONValue) throws -> T { try JSONDecoder().decode(type,from: JSONEncoder().encode(v)) }
    public static func number(_ v: JSONValue) -> Float { if case .number(let n) = v { return Float(n) }; return .nan }
    public static func rustTrim(_ s: String) -> String { s.trimmingCharacters(in: CharacterSet(charactersIn: "\u{9}\u{a}\u{b}\u{c}\u{d}\u{20}\u{85}\u{a0}\u{1680}\u{2000}\u{2001}\u{2002}\u{2003}\u{2004}\u{2005}\u{2006}\u{2007}\u{2008}\u{2009}\u{200a}\u{2028}\u{2029}\u{202f}\u{205f}\u{3000}")) }
}

/// rig.rs:837. Float32 bounded weights, with the original ordered mesh adjacency.
public enum RigSourceSkinning {
    public struct Point: Codable, Sendable { public var x, y: Float
        public init(x: Float, y: Float) { self.x = x; self.y = y }
    }
    public struct Vertex: Codable, Sendable { public var position, uv: Point, joints: [UInt8], weights: [Float]
        public init(position: Point, uv: Point, joints: [UInt8], weights: [Float]) { self.position = position; self.uv = uv; self.joints = joints; self.weights = weights }
    }
    public struct Part: Codable, Sendable {
        public var id, textureId: String, zIndex: Int16, opacity: Float, slot, variant: String?
        public var vertices: [Vertex], indices: [UInt16]
        public init(id: String, textureId: String, zIndex: Int16, opacity: Float, slot: String?, variant: String?, vertices: [Vertex], indices: [UInt16]) {
            self.id = id; self.textureId = textureId; self.zIndex = zIndex; self.opacity = opacity; self.slot = slot; self.variant = variant; self.vertices = vertices; self.indices = indices
        }
    }
    public static func finite(_ p: Point) -> Bool { p.x.isFinite && p.y.isFinite }
}

extension RigHostJSON {
    /// A record as the package's JSON, every number as written (the general Codable decoder tries integer types
    /// first and loses the sign of -0.0).
    public static func json<T: Encodable>(_ value: T) throws -> JSONValue {
        try convert(RigRawJSON.parse(JSONEncoder().encode(value), maximumDepth: 512), as: .raw, check: {})
    }
}
