import Foundation
import FigureOrderedJSON
import enum FigureJSONValue.JSONValue

extension RigHostJSON {
    enum AdmissionFailure: Error, Equatable {
        case duplicateField(String), missingField(String), typeRequired(String), unknownField(String), invalidEnum, unsupportedShape
    }

    /// The backend's direct typed serde entry, before object members are coalesced.
    /// This deliberately does not replace the external JavaScript/raw package reader.
    public static func admit(_ data: Data, as shape: Shape, check: () throws -> Void) throws -> RigRawJSON {
        try check()
        guard data.count <= RigManifestDocument.maximumBytes else { throw RigSourcePackageCompiler.Failure.invalidPackage }
        return try withoutActuallyEscaping(check) { cancellation in
            try data.withUnsafeBytes { buffer in
                var reader = AdmissionReader(bytes: buffer.bindMemory(to: UInt8.self),check: cancellation)
                let value = try reader.read(AdmissionRule.forShape(shape),depth: 0)
                try reader.whitespace()
                guard reader.index == reader.bytes.count else { throw RigRawJSON.Failure.invalidJSON }
                try cancellation(); return value
            }
        }
    }
}

private extension RigHostJSON {
    enum AdmissionInteger: Sendable {
        case variant, unsigned(UInt64), signed(Int64,Int64)
        public func validate(_ token: String) throws {
            // The numeric bridge already checks the serde number variant. These are exact
            // destination-width checks, never a floating-point approximation of an integer.
            switch self {
            case .variant: break
            case .unsigned(let maximum):
                guard let value = UInt64(token), value <= maximum else { throw NumberFailure.outOfRange }
            case .signed(let minimum,let maximum):
                guard let value = Int64(token), value >= minimum, value <= maximum else { throw NumberFailure.outOfRange }
            }
        }
    }
    indirect enum AdmissionRule: Sendable {
        case value, string, boolean, number(Shape,AdmissionInteger?), optional(AdmissionRule)
        case list(AdmissionRule,Int?), dictionary(AdmissionRule), structure(AdmissionStructure), unitEnum([String]?)
        static func forShape(_ shape: Shape) throws -> Self {
            switch shape {
            case .raw, .record: return .value
            case .string: return .string
            case .boolean: return .boolean
            case .integer: return .number(.integer,.variant)
            case .float32: return .number(.float32,nil)
            case .unitEnum: return .unitEnum(nil)
            case .array(let value): return .list(try forShape(value),nil)
            case .dictionary(let value): return .dictionary(try forShape(value))
            case .structure(let names,_):
                guard let schema = AdmissionStructure.catalog.first(where: { $0.names == names || $0.legacyNames == names }) else { throw AdmissionFailure.unsupportedShape }
                return .structure(schema)
            }
        }
    }
    struct AdmissionField: Sendable {
        public let name: String, rule: AdmissionRule, allowsMissing: Bool
        public init(_ name: String, _ rule: AdmissionRule, defaulted: Bool = false) {
            self.name = name; self.rule = rule
            if case .optional = rule { allowsMissing = true } else { allowsMissing = defaulted }
        }
    }
    struct AdmissionStructure: Sendable {
        public let fields: [AdmissionField], legacyNames: [String]?, denyUnknownFields: Bool
        public init(_ fields: [AdmissionField], legacyNames: [String]? = nil, denyUnknownFields: Bool = false) { self.fields = fields; self.legacyNames = legacyNames; self.denyUnknownFields = denyUnknownFields }
        public var names: [String] { fields.map(\.name) }
        public var byKey: [RigRawJSON.Key:AdmissionField] { Dictionary(uniqueKeysWithValues: fields.map { (.init($0.name),$0) }) }
        var byName: [String:AdmissionField] { Dictionary(uniqueKeysWithValues: fields.map { ($0.name,$0) }) }

        // Exact field order, type and missing/null distinction from the current source:
        // backend/src/api/merope_rig/import.rs:139–174;
        // crates/myriad-merope/src/rig.rs:19–194, rig_outfit.rs:18–47,
        // rig_semantics.rs:10–19, rig_spatial.rs:11–27, rig_contract.rs:26–34.
        // Rust uses serde_json 1.0.151 with float_roundtrip/raw_value/std in the backend.
        private static let f: AdmissionRule = .number(.float32,nil)
        private static let u8: AdmissionRule = .number(.integer,.unsigned(UInt64(UInt8.max)))
        private static let u16: AdmissionRule = .number(.integer,.unsigned(UInt64(UInt16.max)))
        private static let u32: AdmissionRule = .number(.integer,.unsigned(UInt64(UInt32.max)))
        private static let i16: AdmissionRule = .number(.integer,.signed(Int64(Int16.min),Int64(Int16.max)))
        private static func list(_ rule: AdmissionRule) -> AdmissionRule { .list(rule,nil) }
        private static func s(_ schema: AdmissionStructure) -> AdmissionRule { .structure(schema) }
        private static func opt(_ rule: AdmissionRule) -> AdmissionRule { .optional(rule) }
        private static let profile: AdmissionRule = .unitEnum(["bust","fullBody"])
        private static let quality: AdmissionRule = .unitEnum(["layered-2d"])
        private static let topology: AdmissionRule = .unitEnum(["fitted","short-skirt","long-skirt","long-coat","wide-sleeve","cape","armor"])
        public static let point = Self([.init("x",f),.init("y",f)])
        public static let size = Self([.init("width",f),.init("height",f)])
        public static let rect = Self([.init("x",f),.init("y",f),.init("width",f),.init("height",f)])
        public static let atlas = Self([.init("id",.string),.init("width",u32),.init("height",u32)])
        public static let texture = Self([.init("id",.string),.init("url",.string),.init("width",u32),.init("height",u32)])
        public static let bone = Self([.init("id",.string),.init("parent",opt(.string)),.init("pivot",s(point))])
        public static let vertex = Self([.init("position",s(point)),.init("uv",s(point)),.init("joints",.list(u8,4)),.init("weights",.list(f,4))])
        public static let part = Self([.init("id",.string),.init("textureId",.string),.init("zIndex",i16),.init("opacity",f),.init("slot",opt(.string)),.init("variant",opt(.string)),.init("vertices",list(s(vertex))),.init("indices",list(u16))])
        public static let handle = Self([.init("boneId",.string),.init("start",s(point)),.init("end",s(point)),.init("falloff",f)])
        public static let mesh = Self([.init("vertices",list(s(point))),.init("indices",list(u16))])
        public static let layer = Self([.init("id",.string),.init("textureId",.string),.init("textureBounds",s(rect)),.init("zIndex",i16),.init("opacity",f),.init("slot",opt(.string)),.init("variant",opt(.string)),.init("contours",list(list(s(point))),defaulted: true),.init("mesh",opt(s(mesh))),.init("boneHandles",list(s(handle)))])
        public static let breath = Self([.init("minFrequencyHz",f),.init("maxFrequencyHz",f),.init("amplitude",f)])
        public static let blink = Self([.init("minIntervalSeconds",f),.init("maxIntervalSeconds",f),.init("durationSeconds",f),.init("doubleChance",f)])
        public static let secondary = Self([.init("enabled",.boolean),.init("frequencyHz",f),.init("dampingRatio",f),.init("response",f)])
        public static let motion = Self([.init("seed",u32),.init("breath",s(breath)),.init("blink",s(blink)),.init("secondary",s(secondary))])
        public static let outfit = Self([.init("topologies",list(topology)),.init("secondaryPartIds",list(.string)),.init("torsoTwistScale",f,defaulted: true),.init("secondaryMotionScale",f,defaulted: true)])
        public static let semantics = Self([.init("bones",.dictionary(.string),defaulted: true),.init("chains",.dictionary(list(.string)),defaulted: true),.init("secondaryBoneIds",list(.string),defaulted: true)])
        public static let anchor = Self([.init("boneId",.string),.init("offset",s(point))])
        public static let volume = Self([.init("id",.string),.init("boneId",.string),.init("offset",s(point)),.init("radius",s(point)),.init("padding",f,defaulted: true)])
        public static let spatial = Self([.init("collisionVolumes",list(s(volume)),defaulted: true)])
        public static let source = Self([
            .init("rigIrVersion",opt(u16)),.init("characterAssetContractVersion",u16),.init("profile",profile,defaulted: true),.init("sourceMasterAssetId",.string),.init("sourceGenerationFingerprint",opt(.string)),.init("canvas",s(size)),.init("atlas",s(atlas)),.init("bones",list(s(bone))),.init("layers",list(s(layer))),.init("motionProfile",opt(s(motion))),.init("outfitProfile",opt(s(outfit))),.init("semanticAnchors",.dictionary(s(anchor)),defaulted: true),.init("semantics",opt(s(semantics))),.init("spatialProfile",opt(s(spatial))),.init("anime25dPlayback",opt(.value))
        ],legacyNames: ["rigIrVersion","characterAssetContractVersion","sourceMasterAssetId","sourceGenerationFingerprint","canvas","atlas","bones","layers","motionProfile","outfitProfile","semanticAnchors","semantics","spatialProfile","anime25dPlayback"])
        public static let manifest = Self([
            .init("schemaVersion",u8),.init("rigIrVersion",opt(u16)),.init("characterAssetContractVersion",opt(u16)),.init("profile",profile,defaulted: true),.init("sourceMasterAssetId",opt(.string)),.init("sourceGenerationFingerprint",opt(.string)),.init("quality",quality),.init("canvas",s(size)),.init("textures",list(s(texture))),.init("bones",list(s(bone))),.init("parts",list(s(part))),.init("motionProfile",opt(s(motion))),.init("outfitProfile",opt(s(outfit))),.init("semanticAnchors",.dictionary(s(anchor)),defaulted: true),.init("semantics",opt(s(semantics))),.init("spatialProfile",opt(s(spatial))),.init("anime25dPlayback",opt(.value))
        ],legacyNames: ["schemaVersion","rigIrVersion","characterAssetContractVersion","sourceMasterAssetId","sourceGenerationFingerprint","quality","canvas","textures","bones","parts","motionProfile","outfitProfile","semanticAnchors","semantics","spatialProfile","anime25dPlayback"])
        // Separate direct Rust performance.rs shapes. serde_json's typed f32 parser
        // rejects overflow before business sanitization, invalidating the whole RawPlan
        // even when another cue is valid. Keep each numeric token until that check.
        private static let motionFloat: AdmissionRule = .number(.float32,nil)
        static let motionPose = Self([.init("targets",.dictionary(motionFloat)),.init("transitionMs",u32,defaulted: true),.init("holdMs",u32,defaulted: true)],denyUnknownFields: true)
        static let motionBaseline = Self([.init("expression",.string),.init("posture",.string),.init("motionEnergy",motionFloat,defaulted: true),.init("attention",motionFloat,defaulted: true),.init("pose",opt(s(motionPose))),.init("face",opt(.string))])
        static let motionCue = Self([.init("intent",.string),.init("atMs",u32,defaulted: true),.init("intensity",motionFloat,defaulted: true),.init("tempo",motionFloat,defaulted: true),.init("fadeInMs",u32,defaulted: true),.init("fadeOutMs",u32,defaulted: true),.init("interrupt",.string,defaulted: true)])
        static let motionPlan = Self([.init("baseline",opt(s(motionBaseline))),.init("cues",list(s(motionCue)),defaulted: true)])
        public static let catalog: [Self] = [point,size,rect,atlas,texture,bone,vertex,part,handle,mesh,layer,breath,blink,secondary,motion,outfit,semantics,anchor,volume,spatial,source,manifest,motionPose,motionBaseline,motionCue,motionPlan]
    }

    struct AdmissionReader {
        public let bytes: UnsafeBufferPointer<UInt8>, check: () throws -> Void
        public var index = 0, nextCheck = 4096
        private let maximumDepth = 127
        public init(bytes: UnsafeBufferPointer<UInt8>, check: @escaping () throws -> Void) {
            self.bytes = bytes; self.check = check
        }
        public mutating func checkpoint() throws {
            if index >= nextCheck { try check(); nextCheck = index + 4096 }
        }
        public mutating func whitespace() throws {
            while index < bytes.count, Self.isWhitespace(bytes[index]) { index += 1; try checkpoint() }
        }
        private static func isWhitespace(_ b: UInt8) -> Bool { b == 9 || b == 10 || b == 13 || b == 32 }
        private static func isDigit(_ b: UInt8) -> Bool { b >= 48 && b <= 57 }
        private static func isHex(_ b: UInt8) -> Bool { isDigit(b) || b >= 65 && b <= 70 || b >= 97 && b <= 102 }
        private static func isTerminator(_ b: UInt8) -> Bool { isWhitespace(b) || b == 44 || b == 93 || b == 125 }
        public mutating func take(_ byte: UInt8) throws -> Bool {
            try whitespace()
            guard index < bytes.count, bytes[index] == byte else { return false }
            index += 1; try checkpoint(); return true
        }
        public mutating func require(_ byte: UInt8) throws {
            guard try take(byte) else { throw RigRawJSON.Failure.invalidJSON }
        }
        public mutating func literal(_ text: String) throws {
            for byte in text.utf8 {
                guard index < bytes.count, bytes[index] == byte else { throw RigRawJSON.Failure.invalidJSON }
                index += 1
            }
            guard index == bytes.count || Self.isTerminator(bytes[index]) else { throw RigRawJSON.Failure.invalidJSON }
            try checkpoint()
        }
        public mutating func enter(_ depth: Int) throws {
            guard depth < maximumDepth else { throw RigRawJSON.Failure.nestingLimit }
            try checkpoint()
        }

        /// serde_json::Read::ignore_str validates escapes/control bytes without interpreting
        /// Unicode. Ignored strings may contain lone surrogate escapes or raw non-UTF8 bytes.
        public mutating func scanString() throws -> Range<Int> {
            guard index < bytes.count, bytes[index] == 34 else { throw RigRawJSON.Failure.invalidJSON }
            let start = index; index += 1
            while index < bytes.count {
                let byte = bytes[index]; index += 1; try checkpoint()
                if byte == 34 { return start..<index }
                if byte < 32 { throw RigRawJSON.Failure.invalidJSON }
                if byte == 92 {
                    guard index < bytes.count else { throw RigRawJSON.Failure.invalidJSON }
                    let escape = bytes[index]; index += 1
                    switch escape {
                    case 34,92,47,98,102,110,114,116: break
                    case 117:
                        for _ in 0..<4 {
                            guard index < bytes.count, Self.isHex(bytes[index]) else { throw RigRawJSON.Failure.invalidJSON }
                            index += 1
                        }
                    default: throw RigRawJSON.Failure.invalidJSON
                    }
                }
            }
            throw RigRawJSON.Failure.invalidJSON
        }
        public mutating func string() throws -> String {
            let range = try scanString(), data = Data(bytes[range])
            guard String(data: data,encoding: .utf8) != nil else { throw RigSourcePackageCompiler.Failure.invalidPackage }
            guard case .string(let value) = try FigureOrderedJSON.JSONValue.parse(data) else { throw RigRawJSON.Failure.invalidJSON }
            return value
        }
        /// JSON grammar only. Unknown values never call the destination numeric bridge.
        mutating func scanNumber() throws -> Range<Int> {
            let start = index
            if index < bytes.count, bytes[index] == 45 { index += 1 }
            guard index < bytes.count else { throw RigRawJSON.Failure.invalidJSON }
            if bytes[index] == 48 {
                index += 1
                if index < bytes.count, Self.isDigit(bytes[index]) { throw RigRawJSON.Failure.invalidJSON }
            } else {
                guard bytes[index] >= 49, bytes[index] <= 57 else { throw RigRawJSON.Failure.invalidJSON }
                repeat { index += 1; try checkpoint() } while index < bytes.count && Self.isDigit(bytes[index])
            }
            if index < bytes.count, bytes[index] == 46 {
                index += 1
                let first = index
                while index < bytes.count, Self.isDigit(bytes[index]) { index += 1; try checkpoint() }
                guard index > first else { throw RigRawJSON.Failure.invalidJSON }
            }
            if index < bytes.count, bytes[index] == 101 || bytes[index] == 69 {
                index += 1
                if index < bytes.count, bytes[index] == 43 || bytes[index] == 45 { index += 1 }
                let first = index
                while index < bytes.count, Self.isDigit(bytes[index]) { index += 1; try checkpoint() }
                guard index > first else { throw RigRawJSON.Failure.invalidJSON }
            }
            guard index == bytes.count || Self.isTerminator(bytes[index]) else { throw RigRawJSON.Failure.invalidJSON }
            return start..<index
        }
        public mutating func number(_ shape: Shape, bounds: AdmissionInteger?) throws -> RigRawJSON {
            let range = try scanNumber(), token = String(decoding: bytes[range],as: UTF8.self)
            let literal = try JSONNumberLiteral(token)
            // Validate the destination numeric type before retaining its original literal.
            _ = try RigHostJSON.numberValue(literal,as: shape)
            try bounds?.validate(token)
            return .numberLiteral(literal)
        }

        public mutating func read(_ rule: AdmissionRule, depth: Int) throws -> RigRawJSON {
            try whitespace(); try checkpoint()
            guard index < bytes.count else { throw RigRawJSON.Failure.invalidJSON }
            if case .optional(let value) = rule {
                if bytes[index] == 110 { try literal("null"); return .null }
                return try read(value,depth: depth)
            }
            switch rule {
            case .optional: preconditionFailure("optional handled above")
            case .string:
                guard bytes[index] == 34 else { throw AdmissionFailure.typeRequired("string") }
                return .string(try string())
            case .boolean:
                if bytes[index] == 116 { try literal("true"); return .boolean(true) }
                if bytes[index] == 102 { try literal("false"); return .boolean(false) }
                throw AdmissionFailure.typeRequired("boolean")
            case .number(let shape,let bounds):
                guard bytes[index] == 45 || Self.isDigit(bytes[index]) else { throw AdmissionFailure.typeRequired("number") }
                return try number(shape,bounds: bounds)
            case .unitEnum(let names): return try readEnum(names,depth: depth)
            case .list(let element,let count): return try readList(element,count: count,depth: depth)
            case .dictionary(let element): return try readDictionary(element,depth: depth)
            case .structure(let schema): return try readStructure(schema,depth: depth)
            case .value:
                switch bytes[index] {
                case 110: try literal("null"); return .null
                case 116: try literal("true"); return .boolean(true)
                case 102: try literal("false"); return .boolean(false)
                case 34: return .string(try string())
                case 91: return try readList(.value,count: nil,depth: depth)
                case 123: return try readDictionary(.value,depth: depth)
                case 45,48...57: return try number(.raw,bounds: nil)
                default: throw RigRawJSON.Failure.invalidJSON
                }
            }
        }
        mutating func readList(_ element: AdmissionRule, count: Int?, depth: Int) throws -> RigRawJSON {
            guard try take(91) else { throw AdmissionFailure.typeRequired("array") }
            try enter(depth); var items = [RigRawJSON]()
            if try take(93) {
                guard count == nil || count == 0 else { throw AdmissionFailure.typeRequired("fixed-size array") }
                return .array(items)
            }
            while true {
                if let count, items.count >= count { throw AdmissionFailure.typeRequired("fixed-size array") }
                items.append(try read(element,depth: depth + 1))
                if try take(93) { break }
                try require(44)
            }
            guard count == nil || count == items.count else { throw AdmissionFailure.typeRequired("fixed-size array") }
            return .array(items)
        }
        mutating func readDictionary(_ element: AdmissionRule, depth: Int) throws -> RigRawJSON {
            guard try take(123) else { throw AdmissionFailure.typeRequired("object") }
            try enter(depth); var fields = [RigRawJSON.Key:RigRawJSON]()
            if try take(125) { return .object(fields) }
            while true {
                try whitespace(); let key = RigRawJSON.Key(try string())
                try require(58)
                // Decode every entry first. An earlier malformed typed value cannot be hidden
                // by a subsequent valid same-key entry; business validity is checked later.
                let value = try read(element,depth: depth + 1)
                fields[key] = value
                if try take(125) { return .object(fields) }
                try require(44)
            }
        }
        mutating func readStructure(_ schema: AdmissionStructure, depth: Int) throws -> RigRawJSON {
            if bytes[index] == 91 { return try readSequence(schema,depth: depth) }
            guard try take(123) else { throw AdmissionFailure.typeRequired("struct") }
            try enter(depth)
            let declared = schema.byKey
            var fields = [RigRawJSON.Key:RigRawJSON](), seen = Set<RigRawJSON.Key>()
            if !(try take(125)) {
                while true {
                    try whitespace(); let key = RigRawJSON.Key(try string())
                    try require(58)
                    if let field = declared[key] {
                        guard seen.insert(key).inserted else { throw AdmissionFailure.duplicateField(field.name) }
                        fields[key] = try read(field.rule,depth: depth + 1)
                    } else {
                        if schema.denyUnknownFields { throw AdmissionFailure.unknownField(key.string) }
                        try ignoreValue()
                    }
                    if try take(125) { break }
                    try require(44)
                }
            }
            for field in schema.fields where !field.allowsMissing && !seen.contains(.init(field.name)) { throw AdmissionFailure.missingField(field.name) }
            return .object(fields)
        }
        mutating func readSequence(_ schema: AdmissionStructure, depth: Int) throws -> RigRawJSON {
            try require(91); try enter(depth)
            let names = try sequenceNames(schema), fields = schema.byName
            var items = [RigRawJSON]()
            if !(try take(93)) {
                while true {
                    guard items.count < names.count else { throw Failure.excessStructFields }
                    items.append(try read(fields[names[items.count]]!.rule,depth: depth + 1))
                    if try take(93) { break }
                    try require(44)
                }
            }
            for name in names.dropFirst(items.count) where !fields[name]!.allowsMissing { throw AdmissionFailure.missingField(name) }
            return .array(items)
        }
        mutating func readEnum(_ names: [String]?, depth: Int) throws -> RigRawJSON {
            let key: String, result: RigRawJSON
            if bytes[index] == 34 { key = try string(); result = .string(key) }
            else {
                guard try take(123) else { throw AdmissionFailure.typeRequired("enum") }
                try enter(depth); try whitespace()
                key = try string(); try require(58); try whitespace()
                guard index < bytes.count, bytes[index] == 110 else { throw AdmissionFailure.typeRequired("unit") }
                try literal("null")
                guard try take(125) else { throw AdmissionFailure.invalidEnum }
                result = .object([.init(key):.null])
            }
            if let names, !names.map(RigRawJSON.Key.init).contains(.init(key)) { throw AdmissionFailure.invalidEnum }
            return result
        }

        /// Preserve the explicitly supported old bust root sequences. Look ahead only through
        /// the small identity/canvas prefix, never materialize layers or an ignored subtree.
        /// This extension is separate from parity with the current Rust root sequence order.
        mutating func sequenceNames(_ schema: AdmissionStructure) throws -> [String] {
            guard let old = schema.legacyNames, let identity = old.firstIndex(of: "sourceMasterAssetId"),
                  let canvas = old.firstIndex(of: "canvas") else { return schema.names }
            var probe = self, ranges = [Range<Int>]()
            if try probe.take(93) { return old }
            while ranges.count <= canvas + 1 {
                try probe.whitespace(); let start = probe.index
                try probe.ignoreValue(); ranges.append(start..<probe.index)
                if try probe.take(93) { break }
                try probe.require(44)
            }
            guard ranges.indices.contains(identity), ranges.indices.contains(canvas + 1) else { return old }
            probe = self; probe.index = ranges[identity].lowerBound
            guard try probe.profileCandidate(), probe.index == ranges[identity].upperBound else { return old }
            probe = self; probe.index = ranges[canvas].lowerBound
            // The preceding current slot has a distinct type from an old canvas. Unknown
            // fields inside a current RigSize, including "id", cannot select the old form.
            if schema.names.contains("quality") {
                guard try probe.unitCandidate(["layered-2d"]) else { return old }
            } else {
                try probe.whitespace()
                if probe.index < probe.bytes.count, probe.bytes[probe.index] == 110 { try probe.literal("null") }
                else if probe.index < probe.bytes.count, probe.bytes[probe.index] == 34 { _ = try probe.string() }
                else { return old }
            }
            guard probe.index == ranges[canvas].upperBound else { return old }
            probe = self; probe.index = ranges[canvas + 1].lowerBound
            return try probe.canvasCandidate() && probe.index == ranges[canvas + 1].upperBound ? schema.names : old
        }
        mutating func profileCandidate() throws -> Bool { try unitCandidate(["bust","fullBody"]) }
        mutating func unitCandidate(_ names: [String]) throws -> Bool {
            try whitespace()
            guard index < bytes.count else { return false }
            if bytes[index] == 34 { let value = try string(); return names.contains(value) }
            if try take(123) {
                try whitespace(); guard index < bytes.count, bytes[index] == 34 else { return false }
                let key = try string(); try require(58); try whitespace()
                guard index < bytes.count, bytes[index] == 110 else { return false }
                try literal("null")
                return try take(125) && names.contains(key)
            }
            return false
        }
        mutating func canvasCandidate() throws -> Bool {
            try whitespace()
            if try take(123) {
                var keys = Set<RigRawJSON.Key>()
                if try take(125) { return false }
                while true {
                    try whitespace(); keys.insert(.init(try string())); try require(58); try ignoreValue()
                    if try take(125) { break }; try require(44)
                }
                return keys.contains(.init("width")) && keys.contains(.init("height"))
            }
            if try take(91) {
                for n in 0..<2 {
                    try whitespace()
                    guard index < bytes.count, bytes[index] == 45 || Self.isDigit(bytes[index]) else { return false }
                    _ = try scanNumber()
                    if n == 0 { try require(44) }
                }
                return try take(93)
            }
            return false
        }

        private enum IgnoredState { case value, arrayFirst, arrayNext, arrayEnd, objectFirst, objectKey, objectEnd }
        /// serde_json::de::ignore_value is iterative and does not spend the typed recursion
        /// budget. Its strings use ignore_str and its numbers use lexical ignore_* routines.
        mutating func ignoreValue() throws {
            var stack: [IgnoredState] = [.value]
            while let state = stack.popLast() {
                try whitespace(); try checkpoint()
                guard index < bytes.count else { throw RigRawJSON.Failure.invalidJSON }
                switch state {
                case .value:
                    switch bytes[index] {
                    case 110: try literal("null")
                    case 116: try literal("true")
                    case 102: try literal("false")
                    case 34: _ = try scanString()
                    case 45,48...57: _ = try scanNumber()
                    case 91: index += 1; stack.append(.arrayFirst)
                    case 123: index += 1; stack.append(.objectFirst)
                    default: throw RigRawJSON.Failure.invalidJSON
                    }
                case .arrayFirst:
                    if try take(93) { continue }
                    stack.append(.arrayEnd); stack.append(.value)
                case .arrayNext: stack.append(.arrayEnd); stack.append(.value)
                case .arrayEnd:
                    if try take(93) { continue }
                    try require(44); stack.append(.arrayNext)
                case .objectFirst:
                    if try take(125) { continue }
                    _ = try scanString(); try require(58); stack.append(.objectEnd); stack.append(.value)
                case .objectKey:
                    _ = try scanString(); try require(58); stack.append(.objectEnd); stack.append(.value)
                case .objectEnd:
                    if try take(125) { continue }
                    try require(44); stack.append(.objectKey)
                }
            }
        }
    }
}
