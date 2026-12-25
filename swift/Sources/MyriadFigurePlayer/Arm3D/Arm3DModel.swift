import FigureJSONValue
import Foundation

/// A gesture arm as measured at import (`Anime25DArmModel`, the reference's `rig/armModel.ts`), in its layer's own
/// pixels from its top-left corner, and as moved onto her canvas (`Arm3DShape`). (rust/src/arm3d/model.rs)
extension Arm3D {
    /// An arm's three joints: x right, y down, z toward you (`Anime25DArmJoints`).
    struct Joints: Equatable, Sendable { var shoulder, elbow, wrist: V3 }

    /// `Anime25DArmModel`; see the reference's `types.ts` for what each measure is.
    struct ArmModel: Equatable, Sendable {
        var trialPixel: Double?
        var restHand: [P2]?
        var drawnRadius: [Double]?
        var shortSleeve: Double?
        var restFore: Double?
        var restCuff: Double?
        var cuffFrom: Double?
        var upper: Double
        var fore: Double
        var radius: [Double]
        var cuff: Double
        var bare: Double?
        var bareShift: Double
        var foreShift: [Double]?
        var restEnd: Double
        var restBand: P2?
        var restReach: [P2?]
        var rest: Joints
        var raised: Joints
        var hand: [P2]
        var fingers: [Double]
        var fingerProfile: [[Double]]
        var keyProfile: [[Double]]
        var palmOutline: [P2]?
        var hiddenFingers: [Int]
        var skin: V3
        var shade: V3
        var line: V3
        var handOutline: [[P2]]
        var armOutline: [[P2]]
        var ground: [[P2]]?

        /// The model a layer's `armVariant` carries, if it reads whole: 21 points to each hand drawn.
        static func read(_ value: JSONValue) -> ArmModel? {
            guard let model = try? ArmModel(reading: value) else { return nil }
            let whole = model.hand.count == 21 && (model.restHand.map { $0.count == 21 } ?? true) && model.radius.count >= 4
                && model.radius.count % 2 == 0 && model.restReach.count == model.radius.count
                && (model.drawnRadius.map { $0.count == model.radius.count } ?? true) && model.upper > 0 && model.fore > 0
            guard whole else { return nil }
            let aside = model.foreShift.map { $0.count == model.radius.count / 2 && $0[0] == 0 } ?? true
            return aside ? model : nil
        }

        /// Every field as the reference writes it: one missing that must be there, or any of the wrong kind, reads as
        /// none (an optional one may be missing or null).
        private init(reading v: JSONValue) throws {
            guard case .object = v else { throw Unread() }
            let r = Reader(v)
            trialPixel = try r.optional("trialPixel", Reader.number)
            restHand = try r.optional("restHand") { try Reader.list($0, Reader.pair) }
            drawnRadius = try r.optional("drawnRadius") { try Reader.list($0, Reader.number) }
            shortSleeve = try r.optional("shortSleeve", Reader.number)
            restFore = try r.optional("restFore", Reader.number)
            restCuff = try r.optional("restCuff", Reader.number)
            cuffFrom = try r.optional("cuffFrom", Reader.number)
            upper = try r.required("upper", Reader.number)
            fore = try r.required("fore", Reader.number)
            radius = try r.required("radius") { try Reader.list($0, Reader.number) }
            cuff = try r.required("cuff", Reader.number)
            bare = try r.optional("bare", Reader.number)
            bareShift = try r.required("bareShift", Reader.number)
            foreShift = try r.given("foreShift") { try Reader.list($0, Reader.number) }
            restEnd = try r.required("restEnd", Reader.number)
            restBand = try r.optional("restBand", Reader.pair)
            restReach = try r.required("restReach") { try Reader.list($0) { $0 == .null ? nil : try Reader.pair($0) } }
            rest = try r.required("rest", Reader.joints)
            raised = try r.required("raised", Reader.joints)
            hand = try r.required("hand") { try Reader.list($0, Reader.pair) }
            fingers = try r.required("fingers") { try Reader.list($0, Reader.number) }
            fingerProfile = try r.required("fingerProfile") { try Reader.list($0) { try Reader.list($0, Reader.number) } }
            keyProfile = try r.required("keyProfile") { try Reader.list($0) { try Reader.list($0, Reader.number) } }
            palmOutline = try r.optional("palmOutline") { try Reader.list($0, Reader.pair) }
            hiddenFingers = try r.required("hiddenFingers") { try Reader.list($0, Reader.index) }
            skin = try r.required("skin", Reader.triple)
            shade = try r.required("shade", Reader.triple)
            line = try r.required("line", Reader.triple)
            handOutline = try r.required("handOutline") { try Reader.list($0) { try Reader.list($0, Reader.pair) } }
            armOutline = try r.required("armOutline") { try Reader.list($0) { try Reader.list($0, Reader.pair) } }
            ground = try r.optional("ground") { try Reader.list($0) { try Reader.list($0, Reader.pair) } }
        }
    }

    private struct Unread: Error {}

    /// Reads a record's fields, each of one kind.
    private struct Reader {
        let fields: [String: JSONValue]
        init(_ v: JSONValue) { fields = v.object }
        func required<T>(_ key: String, _ read: (JSONValue) throws -> T) throws -> T {
            guard let v = fields[key] else { throw Unread() }
            return try read(v)
        }
        func optional<T>(_ key: String, _ read: (JSONValue) throws -> T) throws -> T? {
            guard let v = fields[key], v != .null else { return nil }
            return try read(v)
        }
        /// One that may be left out, but where the key is given is what it is: null is refused (format §2.6).
        func given<T>(_ key: String, _ read: (JSONValue) throws -> T) throws -> T? { try fields[key].map(read) }
        static func number(_ v: JSONValue) throws -> Double {
            guard let n = v.finiteNumber else { throw Unread() }
            return n
        }
        /// A non-negative whole number (an index).
        static func index(_ v: JSONValue) throws -> Int {
            let n = try number(v)
            guard n >= 0, n == n.rounded(), n < 1e15 else { throw Unread() }
            return Int(n)
        }
        static func list<T>(_ v: JSONValue, _ read: (JSONValue) throws -> T) throws -> [T] {
            guard case .array(let a) = v else { throw Unread() }
            return try a.map(read)
        }
        static func numbers(_ v: JSONValue, _ count: Int) throws -> [Double] {
            let a = try list(v, number)
            guard a.count == count else { throw Unread() }
            return a
        }
        static func pair(_ v: JSONValue) throws -> P2 { let a = try numbers(v, 2); return P2(a[0], a[1]) }
        static func triple(_ v: JSONValue) throws -> V3 { let a = try numbers(v, 3); return V3(a[0], a[1], a[2]) }
        static func joints(_ v: JSONValue) throws -> Joints {
            guard case .object = v else { throw Unread() }
            let r = Reader(v)
            return Joints(shoulder: try r.required("shoulder", triple), elbow: try r.required("elbow", triple), wrist: try r.required("wrist", triple))
        }
    }

    /// The joints at one end of the arm's way, on her canvas (`{ s, e, w }`).
    struct Bones: Equatable, Sendable { var s, e, w: V3 }

    /// A gesture arm's model on her canvas, moved from its layer's corner (`Arm3DShape`): the model's measures but for
    /// its outlines, its joints and hands placed.
    struct Shape: Equatable, Sendable {
        var trialPixel: Double?
        var drawnRadius: [Double]?
        var shortSleeve: Double?
        var restFore: Double?
        var restCuff: Double?
        var cuffFrom: Double?
        var upper: Double
        var fore: Double
        var radius: [Double]
        var cuff: Double
        var bare: Double?
        var bareShift: Double
        /// How far the forearm's sleeve lies off its bone at each of `radius`'s places from the elbow to the cuff, across
        /// it on screen as `bareShift` is; none lies on it.
        var foreShift: [Double]?
        var restEnd: Double
        var restBand: P2?
        var restReach: [P2?]
        var fingers: [Double]
        var fingerProfile: [[Double]]
        /// Each finger's key widths; none where no picture measured them believably (a hole in the reference's array,
        /// which reads as nothing where an empty one would not).
        var keyProfile: [[Double]?]
        var palmOutline: [P2]?
        var hiddenFingers: [Int]
        var skin: V3
        var shade: V3
        var line: V3
        var rest: Bones
        var raised: Bones
        /// The gesture's drawn hand, 21 points.
        var hand: [P2]
        /// A standing figure's drawn hanging hand; none on a bust.
        var restHand: [P2]?
        /// A standing figure's short sleeve with something worn on its shoulder, set once its picture is read.
        var worn = false
        /// A bust's sleeve goes over into its gesture's from where `restBand` begins (`plainLifted`; set as it is bound).
        var restOver = false

        /// `arm3DFlatHand`: its hand is its flat drawing wherever it is held (a bust's), not one modelled whole (a
        /// standing figure's).
        var flatHand: Bool { restFore == nil }

        /// `arm3DShape`: `model` moved from its layer's corner at (`x`, `y`).
        static func of(_ m: ArmModel, x: Double, y: Double) -> Shape {
            func at(_ p: V3) -> V3 { V3(p.x + x, p.y + y, p.z) }
            func joints(_ j: Joints) -> Bones { Bones(s: at(j.shoulder), e: at(j.elbow), w: at(j.wrist)) }
            func place(_ h: [P2]) -> [P2] { h.map { P2($0.x + x, $0.y + y) } }
            return Shape(trialPixel: m.trialPixel, drawnRadius: m.drawnRadius, shortSleeve: m.shortSleeve, restFore: m.restFore, restCuff: m.restCuff,
                         cuffFrom: m.cuffFrom, upper: m.upper, fore: m.fore, radius: m.radius, cuff: m.cuff, bare: m.bare, bareShift: m.bareShift,
                         foreShift: m.foreShift, restEnd: m.restEnd, restBand: m.restBand, restReach: m.restReach, fingers: m.fingers, fingerProfile: m.fingerProfile,
                         keyProfile: m.keyProfile.map { Optional($0) }, palmOutline: m.palmOutline, hiddenFingers: m.hiddenFingers, skin: m.skin,
                         shade: m.shade, line: m.line, rest: joints(m.rest), raised: joints(m.raised), hand: place(m.hand),
                         restHand: m.restHand.map(place))
        }
    }
}
