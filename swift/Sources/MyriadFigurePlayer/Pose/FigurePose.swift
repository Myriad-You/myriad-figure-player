import Foundation

/// A value of a pose: JSON's, and its exact numbers (`Float32Array`, `Uint16Array`).
enum PoseValue: Sendable {
    case null, bool(Bool), number(Double), text(String), f32([Float]), u16([UInt16]), list([PoseValue])
    /// (By its keys' own bytes: two texts Swift holds equal are two keys of JSON's.)
    case record([RigRawJSON.Key: PoseValue])

    static func record(_ fields: KeyValuePairs<String, PoseValue>) -> Self {
        .record(Dictionary(uniqueKeysWithValues: fields.map { (RigRawJSON.Key($0.key), $0.value) }))
    }
    /// `value` as `told`, or null for none.
    static func of<T>(_ value: T?, _ told: (T) -> PoseValue) -> PoseValue { if let value { told(value) } else { .null } }
    static func numberOrNull(_ value: Double?) -> PoseValue { if let value { .number(value) } else { .null } }
    static func numbers(_ values: some Sequence<Double>) -> Self { .list(values.map { .number($0) }) }
    /// Points as the GPU has them: x, y one after the other.
    static func places(_ points: [SIMD2<Float>]) -> Self { .f32(points.flatMap { [$0.x, $0.y] }) }

    /// The field `key` of a record; none of anything else, as of one without it.
    subscript(_ key: String) -> PoseValue? { if case .record(let fields) = self { fields[RigRawJSON.Key(key)] } else { nil } }
    var isNull: Bool { if case .null = self { true } else { false } }
    var number: Double? { if case .number(let v) = self { v } else { nil } }
    var text: String? { if case .text(let v) = self { v } else { nil } }
    var list: [PoseValue]? { if case .list(let v) = self { v } else { nil } }
    /// A finite number.
    var finite: Double? { number.flatMap { $0.isFinite ? $0 : nil } }
    /// A list of `count` finite numbers.
    func numbers(_ count: Int) -> [Double]? {
        guard let list, list.count == count else { return nil }
        let out = list.compactMap(\.finite)
        return out.count == count ? out : nil
    }
    /// `count` finite singles, kept as such.
    func floats(_ count: Int) -> [Float]? {
        guard case .f32(let v) = self, v.count == count, v.allSatisfy(\.isFinite) else { return nil }
        return v
    }
    /// `count` points of finite singles.
    func places(_ count: Int) -> [SIMD2<Float>]? {
        floats(count * 2).map { v in (0..<count).map { SIMD2(v[2 * $0], v[2 * $0 + 1]) } }
    }
}

/// Why a pose's JSON is not read (`poseFromJSON`).
public enum FigurePoseError: Error, Sendable, Equatable {
    /// Nothing a player writes: no JSON, or numbers that are not base64.
    case unreadable
    /// A version this player does not read (`anime25dPoseVersion`), as the JSON has it.
    case version(String)
    public var text: String {
        switch self {
        case .unreadable: "This is not a pose's JSON."
        case .version(let v): "This pose is of version \(v); this player reads versions 1, \(FigurePose.version)."
        }
    }
}
extension FigurePoseError: LocalizedError {
    public var errorDescription: String? { text }
}

/// One drawn frame of her as plain data (`Anime25DPose`, pose.ts; docs/format.md §9): everything its drawing reads that
/// changes from frame to frame. Written as JSON and read back it is the same to the bit, and any of the three players
/// draws a pose another wrote of the same package. Taken with `RigFigurePlayer.getPose`, drawn with
/// `RigFigurePlayer.poseFrame`; between two, `FigurePose.blend`.
///
/// Held as the TypeScript player holds one, whatever it says: a pose read from a file may be of anything, which
/// `poseFrame` tells.
public struct FigurePose: Sendable {
    /// The version of a pose and of its JSON (`POSE_VERSION`); version 1 is read too.
    public static let version = 2
    var value: PoseValue

    /// The package it was taken of (`figure`): the same text whichever player took it. Empty if it says none.
    public var figure: String { value["figure"]?.text ?? "" }
    /// The seconds she had moved through (`time`); 0 if it says none.
    public var time: Double { value["time"]?.number ?? 0 }
    /// A number of her driver as it stood, by its `docs/driver.json` name: the pose's meaning, not read to draw it.
    public func driver(_ name: String) -> Double? { value["driver"]?[name]?.number }
    /// A switch of her driver as it stood, by its `docs/driver.json` name.
    public func driverSwitch(_ name: String) -> Bool? { if case .bool(let on) = value["driver"]?[name] { on } else { nil } }

    /// The pose as JSON of `version`: exact to the bit, its vertices as base64, its driver under the driver's own names
    /// (`poseToJSON`).
    public func json() -> String {
        var out = "", whole = value
        if case .record(var fields) = whole {
            fields[RigRawJSON.Key("version")] = .number(Double(Self.version))
            whole = .record(fields)
        }
        Self.write(whole, &out)
        return out
    }

    /// What any of the players wrote (`json()`, `poseToJSON`, `to_json`), of this version or version 1, back as a pose
    /// (`poseFromJSON`); throws `FigurePoseError`. Whether it is of her, `RigFigurePlayer.poseFrame` says.
    public init(json: String) throws {
        // (Where each key of its `driver`, the last one said, first is in the text: `RigRawJSON` keeps no order.)
        var order: [RigRawJSON.Key: Int] = [:], within = RigRawJSON.Key("")
        let driver = RigRawJSON.Key("driver")
        let raw = try? RigRawJSON.parse(Data(json.utf8)) { depth, key in
            if depth == 0 { within = key; if key == driver { order = [:] } }
            if depth == 1, within == driver, order[key] == nil { order[key] = order.count }
        }
        guard let raw else { throw FigurePoseError.unreadable }
        value = try Self.read(raw)
        switch value["version"] {
        case .number(2): break
        case .number(1):
            guard case .record(var fields) = value else { break }
            fields[driver] = fields[driver].map { Self.fromV1($0, order: order) }
            fields[RigRawJSON.Key("version")] = .number(Double(Self.version))
            value = .record(fields)
        case let other: throw FigurePoseError.version(other.map(Self.said) ?? "undefined")
        }
    }
    init(_ value: PoseValue) { self.value = value }

    /// Between two poses of one package, `share` of the way from `a` to `b`: for frames between two neighbouring ones
    /// (slow motion, another frame rate). What cannot be between (the order, whether an arm is there, a layer hidden in
    /// one of them) is the nearer one's; so are two poses of different packages (`blendPoses`).
    public static func blend(_ a: FigurePose, _ b: FigurePose, _ share: Double) -> FigurePose {
        if share <= 0 { return a }
        if !same(a.value["figure"], b.value["figure"]) { return share < 0.5 ? a : b }
        return share >= 1 ? b : FigurePose(blend(a.value, b.value, share))
    }

    // MARK: Version 1

    /// The key a pose's JSON of version 1 keeps each of these driver fields under (`DRIVER_V1_KEYS`); every other field is
    /// kept under its own name.
    private static let driverV1Keys: [(name: String, old: String)] = [
        ("headYaw", "angleX"), ("headPitch", "angleY"), ("headRoll", "angleZ"), ("lidL", "eyeOpenL"), ("lidR", "eyeOpenR"),
        ("gazeX", "eyeX"), ("gazeY", "eyeY"), ("jaw", "mouthOpen"), ("lipCurve", "mouthForm"), ("browLift", "brow"),
        ("browTiltL", "browAngL"), ("browTiltR", "browAngR"), ("browTilt", "browAngSym"), ("bodyLean", "body"),
        ("torsoFollow", "bodyYaw"), ("rearHairSway", "physAmp"), ("torsoBreath", "idle"), ("physics", "phys"),
        ("idleSway", "rand"), ("autoBlink", "blink"), ("followPointer", "mouse"), ("talking", "talk"),
    ]
    /// A driver field's own name, of the key this player (as version 1) has it under.
    static func driverName(_ key: String) -> String { driverV1Keys.first { $0.old == key }?.name ?? key }

    /// A driver of version 1 under the driver's own names, with what version 1 had no switch for: `hairWind` (its `idle`
    /// switched the wind as well) and `breathing` (she always breathed) (`renameKeys`, `completeDriver`). `order`: where
    /// the text has each of its keys; of a field under both its names the later is kept.
    private static func fromV1(_ driver: PoseValue, order: [RigRawJSON.Key: Int]) -> PoseValue {
        guard case .record(let fields) = driver else { return driver }
        var named = [RigRawJSON.Key: PoseValue]()
        for key in fields.keys.sorted(by: { order[$0, default: 0] < order[$1, default: 0] }) { named[RigRawJSON.Key(driverName(key.string))] = fields[key] }
        let wind = RigRawJSON.Key("hairWind"), breathing = RigRawJSON.Key("breathing")
        if named[wind] == nil, case .bool(let on) = named[RigRawJSON.Key("torsoBreath")] { named[wind] = .bool(on) }
        if named[breathing] == nil { named[breathing] = .bool(true) }
        return .record(named)
    }

    // MARK: JSON

    /// JSON's value as a pose's: an object of one key `f32`, `u16` or `number` holding a text is the exact numbers it
    /// codes, wherever it is.
    private static func read(_ raw: RigRawJSON) throws -> PoseValue {
        switch raw {
        case .null: return .null
        case .boolean(let v): return .bool(v)
        case .numberLiteral(let v): return .number(Double(v.rawValue) ?? .nan)
        case .string(let v): return .text(v)
        case .array(let v): return .list(try v.map(read))
        case .object(let v):
            if v.count == 1, let (key, held) = v.first, case .string(let coded) = held {
                switch key.string {
                case "f32":
                    let b = try bytes(coded, 4)
                    return .f32(stride(from: 0, to: b.count, by: 4).map { (i: Int) -> Float in
                        let low = UInt32(b[i]) | (UInt32(b[i + 1]) << 8), high = UInt32(b[i + 2]) | (UInt32(b[i + 3]) << 8)
                        return Float(bitPattern: low | (high << 16))
                    })
                case "u16":
                    let b = try bytes(coded, 2)
                    return .u16(stride(from: 0, to: b.count, by: 2).map { (i: Int) -> UInt16 in UInt16(b[i]) | (UInt16(b[i + 1]) << 8) })
                case "number": return .number(jsNumber(coded))
                default: break
                }
            }
            return .record(try v.mapValues(read))
        }
    }

    /// The bytes a base64 text codes, as `atob` reads it, a whole number of `size`s.
    private static func bytes(_ text: String, _ size: Int) throws -> [UInt8] {
        var digits = text.utf8.filter { ![9, 10, 12, 13, 32].contains($0) }
        if digits.count % 4 == 0 { for _ in 0..<2 where digits.last == UInt8(ascii: "=") { digits.removeLast() } }
        guard digits.count % 4 != 1 else { throw FigurePoseError.unreadable }
        var out = [UInt8]()
        out.reserveCapacity(digits.count * 3 / 4)
        for start in stride(from: 0, to: digits.count, by: 4) {
            let chunk = digits[start..<min(start + 4, digits.count)]
            var n: UInt32 = 0
            for c in chunk {
                let digit: UInt8
                switch c {
                case UInt8(ascii: "A")...UInt8(ascii: "Z"): digit = c - UInt8(ascii: "A")
                case UInt8(ascii: "a")...UInt8(ascii: "z"): digit = c - UInt8(ascii: "a") + 26
                case UInt8(ascii: "0")...UInt8(ascii: "9"): digit = c - UInt8(ascii: "0") + 52
                case UInt8(ascii: "+"): digit = 62
                case UInt8(ascii: "/"): digit = 63
                default: throw FigurePoseError.unreadable
                }
                n = n << 6 | UInt32(digit)
            }
            n <<= 6 * UInt32(4 - chunk.count)
            for k in 0..<chunk.count - 1 { out.append(UInt8(truncatingIfNeeded: n >> (16 - 8 * UInt32(k)))) }
        }
        guard out.count % size == 0 else { throw FigurePoseError.unreadable }
        return out
    }

    /// `Number(text)`: what a text is as a number, NaN for one that is none.
    private static func jsNumber(_ text: String) -> Double {
        let t = RigJS.trim(text)
        switch t {
        case "": return 0
        case "Infinity", "+Infinity": return .infinity
        case "-Infinity": return -.infinity
        default: break
        }
        for (mark, radix) in [("x", 16), ("o", 8), ("b", 2)] where t.lowercased().hasPrefix("0" + mark) {
            let digits = t.dropFirst(2).map { $0.isASCII ? $0.hexDigitValue ?? 99 : 99 }
            guard !digits.isEmpty, digits.allSatisfy({ $0 < radix }) else { return .nan }
            return digits.reduce(0) { $0 * Double(radix) + Double($1) }
        }
        // (Swift reads "inf", "nan" and hexadecimal fractions as numbers too.)
        guard t.utf8.allSatisfy({ (48...57).contains($0) || [43, 45, 46, 69, 101].contains($0) }) else { return .nan }
        return Double(t) ?? (t.hasSuffix(".") ? Double(t.dropLast()) : nil) ?? .nan
    }

    /// `String(value)` of a pose's version, as its error names it.
    private static func said(_ v: PoseValue) -> String {
        switch v {
        case .null: "null"
        case .bool(let v): v ? "true" : "false"
        case .number(let v): RigJS.number(v)
        case .text(let v): v
        case .f32(let v): v.map { RigJS.number(Double($0)) }.joined(separator: ",")
        case .u16(let v): v.map(String.init).joined(separator: ",")
        case .list(let v): v.map { $0.isNull ? "" : said($0) }.joined(separator: ",")
        case .record: "[object Object]"
        }
    }

    private static func write(_ v: PoseValue, _ out: inout String) {
        switch v {
        case .null: out += "null"
        case .bool(let v): out += v ? "true" : "false"
        // (What JSON has no word for.)
        case .number(let v) where v == 0 && v.sign == .minus: out += "{\"number\":\"-0\"}"
        case .number(let v): out += v.isFinite ? RigJS.number(v) : "{\"number\":\"\(RigJS.number(v))\"}"
        case .text(let v): out += quoted(v)
        case .f32(let v): out += "{\"f32\":\"" + v.map(\.bitPattern.littleEndian).withUnsafeBytes { Data($0) }.base64EncodedString() + "\"}"
        case .u16(let v): out += "{\"u16\":\"" + v.map(\.littleEndian).withUnsafeBytes { Data($0) }.base64EncodedString() + "\"}"
        case .list(let v):
            out += "["
            for (i, v) in v.enumerated() { if i > 0 { out += "," }; write(v, &out) }
            out += "]"
        case .record(let v):
            out += "{"
            for (i, key) in v.keys.sorted(by: { $0.bytes.lexicographicallyPrecedes($1.bytes) }).enumerated() {
                if i > 0 { out += "," }
                out += quoted(key.string) + ":"
                write(v[key]!, &out)
            }
            out += "}"
        }
    }

    /// A text as `JSON.stringify` writes it.
    static func quoted(_ text: String) -> String {
        var out = "\""
        for c in text.unicodeScalars {
            switch c {
            case "\"": out += "\\\""
            case "\\": out += "\\\\"
            case "\u{8}": out += "\\b"
            case "\u{C}": out += "\\f"
            case "\n": out += "\\n"
            case "\r": out += "\\r"
            case "\t": out += "\\t"
            case _ where c.value < 0x20: out += "\\u" + String(repeating: "0", count: c.value < 16 ? 3 : 2) + String(c.value, radix: 16)
            default: out.unicodeScalars.append(c)
            }
        }
        return out + "\""
    }

    // MARK: Between

    private static func blend(_ a: PoseValue, _ b: PoseValue, _ share: Double) -> PoseValue {
        let nearer = share < 0.5 ? a : b
        switch (a, b) {
        case (.number(let from), .number(let to)): return from == to ? a : between(from, to, share).map { .number($0) } ?? nearer
        case (.f32(let from), .f32(let to)) where from.count == to.count:
            return .f32(zip(from, to).map { a, b in between(Double(a), Double(b), share).map { Float($0) } ?? (share < 0.5 ? a : b) })
        case (.list(let from), .list(let to)) where from.count == to.count: return .list(zip(from, to).map { blend($0, $1, share) })
        case (.record(let from), .record(let to)):
            // A hidden layer is wherever it was when last seen.
            if let opacity = a["opacity"], a["vertices"] != nil, hidden(opacity) != hidden(b["opacity"]) { return nearer }
            // An arm on its way between two gestures is in one picture or the other.
            if a["gesture"] != nil, !same(a["gesture"], b["gesture"]) { return nearer }
            guard case .record(let keys) = nearer else { return nearer }
            return .record(Dictionary(uniqueKeysWithValues: keys.map { key, value in
                if let a = from[key], let b = to[key] { (key, blend(a, b, share)) } else { (key, value) }
            }))
        default: return nearer
        }
    }
    /// `share` of the way between two finite numbers.
    private static func between(_ a: Double, _ b: Double, _ share: Double) -> Double? { a.isFinite && b.isFinite ? a + (b - a) * share : nil }
    private static func hidden(_ opacity: PoseValue?) -> Bool {
        switch opacity {
        case .number(let v): v < 0.004
        case .null, .bool(false): true
        default: false
        }
    }
    /// `===` of two texts (what a figure or a gesture is named by), and of nothing.
    private static func same(_ a: PoseValue?, _ b: PoseValue?) -> Bool {
        switch (a, b) {
        case (nil, nil), (.null, .null): true
        case (.text(let a), .text(let b)): a.utf8.elementsEqual(b.utf8)
        case (.number(let a), .number(let b)): a == b
        case (.bool(let a), .bool(let b)): a == b
        default: false
        }
    }
}
