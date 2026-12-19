import Foundation

/// serde derive also accepts structs as ordered JSON sequences. Normalize only typed host fields;
/// arbitrary playback JSON and map keys retain their own contract.
public enum RigHostJSON {
    public indirect enum Shape: Sendable {
        case raw, string, boolean, integer, float32, unitEnum, array(Shape), dictionary(Shape), structure([String],[String:Shape]), record([String:Shape])
    }
    public enum Failure: Error { case excessStructFields }
    public static func normalize(_ value: JSONValue, as shape: Shape) throws -> JSONValue {
        switch shape {
        case .raw, .string, .boolean, .integer, .float32, .record: return value
        case .unitEnum:
            if case .object(let fields) = value, fields.count == 1, let field = fields.first, field.value == .null { return .string(field.key) }
            return value
        case .array(let element):
            guard case .array(let items) = value else { return value }
            return .array(try items.map { try normalize($0,as: element) })
        case .dictionary(let element):
            guard case .object(let fields) = value else { return value }
            return .object(try fields.mapValues { try normalize($0,as: element) })
        case .structure(let names,let nested):
            var fields: [String:JSONValue]
            switch value {
            case .object(let object): fields = object
            case .array(let values):
                let names = sequenceNames(names,values: values)
                guard values.count <= names.count else { throw Failure.excessStructFields }
                fields = Dictionary(uniqueKeysWithValues: zip(names,values))
            default: return value
            }
            for (key,shape) in nested { if let value = fields[key] { fields[key] = try normalize(value,as: shape) } }
            return .object(fields)
        }
    }
    // Accept the pre-profile ordered form as well as the current serde form.
    static func profileIndex(_ names: [String]) -> Int? {
        guard names.contains("characterAssetContractVersion"), names.contains("sourceMasterAssetId") else { return nil }
        return names.firstIndex(of: "sourceMasterAssetId")
    }
    static func sequenceNames(_ names: [String], values: [JSONValue]) -> [String] {
        guard let index = profileIndex(names), values.indices.contains(index),
              let value = try? normalize(values[index],as: .unitEnum), value.string.flatMap(RigAssetProfile.init(rawValue:)) != nil,
              let canvasIndex = names.firstIndex(of: "canvas"), values.indices.contains(canvasIndex + 1) else { return names }
        // Old source IDs can also be "bust". Check the preceding typed slot, since a
        // current canvas may legally contain unknown fields such as an atlas-like "id".
        if names.contains("quality") {
            guard let quality = try? normalize(values[canvasIndex],as: .unitEnum), quality.string == "layered-2d" else { return names }
        } else {
            switch values[canvasIndex] { case .null, .string: break; default: return names }
        }
        let canvas = values[canvasIndex + 1], isSize: Bool
        switch canvas {
        case .object(let fields): isSize = fields["width"] != nil && fields["height"] != nil
        case .array(let fields): isSize = fields.count == 2 && fields.allSatisfy { if case .number = $0 { return true }; if case .integer = $0 { return true }; return false }
        default: isSize = false
        }
        guard isSize else { return names }
        var result = names; result.insert("profile",at: index); return result
    }
    static func sequenceNames(_ names: [String], rawItems: [RigRawJSON]) -> [String] {
        guard let index = profileIndex(names), let canvasIndex = names.firstIndex(of: "canvas"),
              rawItems.indices.contains(index), rawItems.indices.contains(canvasIndex + 1) else { return names }
        let profile: JSONValue
        switch rawItems[index] {
        case .string(let name): profile = .string(name)
        case .object(let fields):
            guard fields.count == 1, let field = fields.first, field.value.isNull else { return names }
            profile = .string(field.key.string)
        default: return names
        }
        let canvas: JSONValue
        switch rawItems[canvasIndex + 1] {
        case .object(let fields):
            guard fields[RigRawJSON.Key("width")] != nil, fields[RigRawJSON.Key("height")] != nil else { return names }
            canvas = .object(["width":.number(1),"height":.number(1)])
        case .array(let fields):
            guard fields.count == 2, fields.allSatisfy({ if case .numberLiteral = $0 { return true }; return false }) else { return names }
            canvas = .array([.number(1),.number(1)])
        default: return names
        }
        var values = [JSONValue](repeating: .null,count: canvasIndex + 2)
        values[index] = profile; values[canvasIndex + 1] = canvas
        switch rawItems[canvasIndex] {
        case .null: values[canvasIndex] = .null
        case .string(let value): values[canvasIndex] = .string(value)
        case .object(let fields):
            guard names.contains("quality"), fields.count == 1, let field = fields.first, field.value.isNull else { return names }
            values[canvasIndex] = .string(field.key.string)
        default: return names
        }
        return sequenceNames(names,values: values)
    }
    public static let point = Shape.structure(["x","y"],["x":.float32,"y":.float32])
    public static let size = Shape.structure(["width","height"],["width":.float32,"height":.float32])
    public static let rect = Shape.structure(["x","y","width","height"],["x":.float32,"y":.float32,"width":.float32,"height":.float32])
    public static let texture = Shape.structure(["id","url","width","height"],["width":.integer,"height":.integer])
    public static let bone = Shape.structure(["id","parent","pivot"],["pivot":point])
    public static let vertex = Shape.structure(["position","uv","joints","weights"],["position":point,"uv":point,"joints":.array(.integer),"weights":.array(.float32)])
    public static let part = Shape.structure(["id","textureId","zIndex","opacity","slot","variant","vertices","indices"],["vertices":.array(vertex),"opacity":.float32,"zIndex":.integer,"indices":.array(.integer)])
    public static let handle = Shape.structure(["boneId","start","end","falloff"],["start":point,"end":point,"falloff":.float32])
    public static let mesh = Shape.structure(["vertices","indices"],["vertices":.array(point),"indices":.array(.integer)])
    public static let layer = Shape.structure(["id","textureId","textureBounds","zIndex","opacity","slot","variant","contours","mesh","boneHandles"],["textureBounds":rect,"contours":.array(.array(point)),"mesh":mesh,"boneHandles":.array(handle),"zIndex":.integer,"opacity":.float32])
    public static let breath = Shape.structure(["minFrequencyHz","maxFrequencyHz","amplitude"],["minFrequencyHz":.float32,"maxFrequencyHz":.float32,"amplitude":.float32])
    public static let blink = Shape.structure(["minIntervalSeconds","maxIntervalSeconds","durationSeconds","doubleChance"],["minIntervalSeconds":.float32,"maxIntervalSeconds":.float32,"durationSeconds":.float32,"doubleChance":.float32])
    public static let secondary = Shape.structure(["enabled","frequencyHz","dampingRatio","response"],["frequencyHz":.float32,"dampingRatio":.float32,"response":.float32])
    public static let motion = Shape.structure(["seed","breath","blink","secondary"],["seed":.integer,"breath":breath,"blink":blink,"secondary":secondary])
    public static let outfit = Shape.structure(["topologies","secondaryPartIds","torsoTwistScale","secondaryMotionScale"],["topologies":.array(.unitEnum),"torsoTwistScale":.float32,"secondaryMotionScale":.float32])
    public static let semantics = Shape.structure(["bones","chains","secondaryBoneIds"],["bones":.dictionary(.string),"chains":.dictionary(.array(.string)),"secondaryBoneIds":.array(.string)])
    public static let anchor = Shape.structure(["boneId","offset"],["offset":point])
    public static let volume = Shape.structure(["id","boneId","offset","radius","padding"],["offset":point,"radius":point,"padding":.float32])
    public static let spatial = Shape.structure(["collisionVolumes"],["collisionVolumes":.array(volume)])
    // Source and manifest declare playback as Option<Value>. Its version gates
    // belong to body policy/final playback validation, after typed admission.
    public static let playback = Shape.raw
    public static let profiles: [String:Shape] = ["schemaVersion":.integer,"rigIrVersion":.integer,"characterAssetContractVersion":.integer,"profile":.unitEnum,"canvas":size,"bones":.array(bone),"motionProfile":motion,"outfitProfile":outfit,"semanticAnchors":.dictionary(anchor),"semantics":semantics,"spatialProfile":spatial,"anime25dPlayback":playback]
    public static let manifest = Shape.structure(["schemaVersion","rigIrVersion","characterAssetContractVersion","sourceMasterAssetId","sourceGenerationFingerprint","quality","canvas","textures","bones","parts","motionProfile","outfitProfile","semanticAnchors","semantics","spatialProfile","anime25dPlayback"],profiles.merging(["quality":.unitEnum,"textures":.array(texture),"parts":.array(part)]) { _,new in new })
    public static let source = Shape.structure(["rigIrVersion","characterAssetContractVersion","sourceMasterAssetId","sourceGenerationFingerprint","canvas","atlas","bones","layers","motionProfile","outfitProfile","semanticAnchors","semantics","spatialProfile","anime25dPlayback"],profiles.filter { $0.key != "schemaVersion" }.merging(["atlas":.structure(["id","width","height"],["width":.integer,"height":.integer]),"layers":.array(layer)]) { _,new in new })
}
