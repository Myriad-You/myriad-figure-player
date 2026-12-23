import Foundation

/// The figure's own eyes and mouth (package/ownFace.ts, docs/format.md §5.15.3; rust/src/package/own_face.rs): the lines a
/// closed, a smiling and a speaking face are drawn along, taken from drawings of this one figure, and which layers are
/// drawn along them. (An object, as the drawing it is of.)
final class RigOwnFace: Sendable {
    /// A line across the canvas: `y` at even steps from `x0` to `x1`.
    struct Curve: Sendable, Equatable { let x0, x1: Double, y: [Double] }
    /// One eye, closed by carrying its own lash down to its own closed line.
    struct Eye: Sendable, Equatable {
        let lash, white: [String]
        /// The closed eye's line at rest, when it has a drawing of its own; without, the smiling one is laid along both.
        let shut: [String]?
        let smile: [String]
        /// The under edge of the upper lash, open as drawn; of the closed line; of the smiling one; and the lower lid, the
        /// white's under edge.
        let open, shutLine, smileLine, lower: Curve
        /// How thick the lash and the two lines are drawn.
        let lashWidth, lineWidth: Double
    }
    /// The mouth opened on one vowel, as drawn: its outline's outer edges between its corners; how far the teeth come down
    /// from the upper lip and the tongue up from the lower one, of the opening's height.
    struct Vowel: Sendable, Equatable { let x0, x1: Double, upper, lower: [Double], teeth, tongue: Double }
    /// How large the mouth speaks: each shape fully open, its width and height.
    struct Talk: Sendable, Equatable { let open, wide, round, narrow: SIMD2<Double> }
    /// The mouth, one drawing in four flats, opened along the lines of two vowels.
    struct Mouth: Sendable, Equatable {
        /// The closed mouth's line, its layers and where it runs.
        let closed: [String], rest: Curve
        /// What is inside, its outline, the tongue and the upper teeth, all drawn on the "ah".
        let fill, line, tongue, teeth: String
        let lineWidth: Double, ah, ee: Vowel, talk: Talk
    }
    /// Which part of the own face a layer draws.
    enum Part: Sendable, Equatable { case eye(Side, EyePart), mouth(MouthPart) }
    enum Side: Int, Sendable { case left, right }
    enum EyePart: Int, Sendable { case lash, white, shut, smile }
    enum MouthPart: Sendable { case closed, fill, line, tongue, teeth }
    /// What is asked of a package's layer (of its `layers`, as it has them).
    typealias Named = (name: String, role: String, fade: String?, side: String?)
    private typealias Name = RigRawJSON.Key

    let left, right: Eye?, mouth: Mouth?
    private let parts: [Name: Part]

    func eye(_ side: Side) -> Eye? { side == .left ? left : right }
    /// The part of the own face the layer `name` draws, if it is one.
    func part(_ name: String) -> Part? { parts[Name(name)] }

    /// Cells the mesh of the layer `name` has at least (`ownFaceCells`), across and down: its lines bend between its cells'
    /// corners.
    func cells(_ name: String) -> (across: Double, down: Double)? {
        switch part(name) {
        case nil: nil
        case .eye(_, .lash)?, .eye(_, .white)?: (32, 12)
        case .eye(_, .shut)?, .eye(_, .smile)?: (32, 8)
        // The inside and the outline, whose rows go with the lips; the tongue and the teeth bend across alone.
        case .mouth(.fill)?, .mouth(.line)?: (32, 12)
        case .mouth(.tongue)?, .mouth(.teeth)?: (32, 6)
        case .mouth(.closed)?: (24, 4)
        }
    }

    /// `said` as the own face of a package's drawing (`isOwnFace`); nil if it is not one. Every layer it names is in the
    /// package and named once, and every line can be run along; its tongue and its teeth are cut to the mouth's inside by
    /// `clips`; and no other drawing is left of what it draws: a second shut eye or open mouth would lie over its own.
    init?(_ said: JSONValue, layers: [Named], clips: [RigDrawing.Clip]) {
        guard let fields = Self.only(said,["version","eyes","mouth"]), fields["version"]?.finiteNumber == 1 else { return nil }
        var taken = Taken(layers: layers), eyes: [Eye?] = [nil, nil], mouth: Mouth?
        if let both = fields["eyes"] {
            guard let both = Self.only(both,["L","R"]) else { return nil }
            for (i, side) in ["L", "R"].enumerated() {
                guard let own = both[side] else { continue }
                guard let own = Self.only(own,Self.eyeFields), let eye = Self.eye(own,side,&taken) else { return nil }
                eyes[i] = eye
            }
        }
        if let own = fields["mouth"] {
            guard let own = Self.only(own,Self.mouthFields), let read = Self.mouth(own,&taken,clips) else { return nil }
            mouth = read
        }
        left = eyes[0]; right = eyes[1]; self.mouth = mouth
        var parts = [Name: Part]()
        for (eye, side) in zip(eyes, [Side.left, .right]) {
            guard let eye else { continue }
            for (names, part) in [(eye.lash, EyePart.lash), (eye.white, .white), (eye.shut ?? [], .shut), (eye.smile, .smile)] { for name in names { parts[Name(name)] = .eye(side,part) } }
        }
        if let mouth {
            for name in mouth.closed { parts[Name(name)] = .mouth(.closed) }
            for (name, part) in [(mouth.fill, MouthPart.fill), (mouth.line, .line), (mouth.tongue, .tongue), (mouth.teeth, .teeth)] { parts[Name(name)] = .mouth(part) }
        }
        self.parts = parts
    }

    private static let eyeFields: Set = ["lash","white","shut","smile","open","shutLine","smileLine","lower","lashWidth","lineWidth"]
    private static let mouthFields: Set = ["closed","rest","fill","line","tongue","teeth","lineWidth","ah","ee","talk"]
    private static let maxSamples = 65, maxLayers = 8, vowelSamples = 3
    /// A stroke thinner than this is none.
    private static let leastWidth = 0.1, maxWidth = 8192.0
    /// The farthest off the canvas's corner a coordinate lies.
    private static let maxCoordinate = 16384.0
    /// What draws a mouth speaking or shut: all of it is the own mouth's, once there is one.
    private static let mouthFades: Set<String> = ["mouthClose","mouthOpen","mouthWide","mouthRound","mouthNarrow"]

    /// Which layers the own face has named, each once.
    private struct Taken {
        let layers: [Named]
        var names = Set<Name>()
        init(layers: [Named]) { self.layers = layers }
        /// `name` as a layer that fades by `fade` on `side`, not named before. (A name stands for every layer that has it.)
        mutating func take(_ name: JSONValue?, _ fade: String, _ side: String? = nil) -> String? {
            guard let name = name?.string else { return nil }
            let key = Name(name), named = layers.filter { Name($0.name) == key }
            guard !named.isEmpty, named.allSatisfy({ $0.fade == fade && (side == nil || $0.side == side) }), names.insert(key).inserted else { return nil }
            return name
        }
        mutating func list(_ names: JSONValue?, _ fade: String, _ side: String? = nil) -> [String]? {
            guard case .array(let list)? = names, !list.isEmpty, list.count <= RigOwnFace.maxLayers else { return nil }
            var found = [String]()
            for name in list { guard let one = take(name,fade,side) else { return nil }; found.append(one) }
            return found
        }
        /// Whether every layer that is one of `others` has been named.
        func alone(_ others: (Named) -> Bool) -> Bool { layers.allSatisfy { names.contains(Name($0.name)) || !others($0) } }
    }

    private static func eye(_ own: [String: JSONValue], _ side: String, _ taken: inout Taken) -> Eye? {
        guard let lash = taken.list(own["lash"],"eyeOpen",side), let white = taken.list(own["white"],"eyeOpen",side) else { return nil }
        var shut: [String]?
        if let names = own["shut"] { guard let list = taken.list(names,"eyeClose",side) else { return nil }; shut = list }
        guard let smile = taken.list(own["smile"],"eyeClose",side), let open = curve(own["open"]), let shutLine = curve(own["shutLine"]), let smileLine = curve(own["smileLine"]),
              let lower = curve(own["lower"]), let lashWidth = width(own["lashWidth"]), let lineWidth = width(own["lineWidth"]) else { return nil }
        let other = side == "L" ? "R" : "L"
        guard taken.alone({ $0.fade == "eyeClose" && $0.side != other }) else { return nil }
        return .init(lash: lash,white: white,shut: shut,smile: smile,open: open,shutLine: shutLine,smileLine: smileLine,lower: lower,lashWidth: lashWidth,lineWidth: lineWidth)
    }
    private static func mouth(_ own: [String: JSONValue], _ taken: inout Taken, _ clips: [RigDrawing.Clip]) -> Mouth? {
        guard let fill = taken.take(own["fill"],"mouthOpen"), let line = taken.take(own["line"],"mouthOpen"), let tongue = taken.take(own["tongue"],"mouthOpen"), let teeth = taken.take(own["teeth"],"mouthOpen"),
              let closed = taken.list(own["closed"],"mouthClose"), let rest = curve(own["rest"]), let lineWidth = width(own["lineWidth"]),
              let ah = vowel(own["ah"]), let ee = vowel(own["ee"]), let talk = talk(own["talk"]) else { return nil }
        func cut(_ name: String) -> Bool {
            clips.contains { $0.layers.contains { Name($0) == Name(name) } && $0.inside?.count == 1 && Name($0.inside![0]) == Name(fill) }
        }
        guard taken.alone({ $0.fade.map(mouthFades.contains) ?? false }), cut(tongue), cut(teeth) else { return nil }
        return .init(closed: closed,rest: rest,fill: fill,line: line,tongue: tongue,teeth: teeth,lineWidth: lineWidth,ah: ah,ee: ee,talk: talk)
    }
    /// `value` as a record with no field but these (`RigDrawing.only`).
    private static func only(_ value: JSONValue?, _ known: Set<String>) -> [String: JSONValue]? {
        guard case .object(let own)? = value, RigDrawing.only(own,known) else { return nil }
        return own
    }
    private static func number(_ value: JSONValue?, _ range: ClosedRange<Double>) -> Double? { value?.finiteNumber.flatMap { range.contains($0) ? $0 : nil } }
    private static func coordinate(_ value: JSONValue?) -> Double? { number(value,-maxCoordinate...maxCoordinate) }
    private static func width(_ value: JSONValue?) -> Double? { number(value,leastWidth...maxWidth) }
    /// The ends of a line, a pixel apart at least.
    private static func span(_ own: [String: JSONValue]) -> (Double, Double)? {
        guard let x0 = coordinate(own["x0"]), let x1 = coordinate(own["x1"]), x1 - x0 >= 1 else { return nil }
        return (x0, x1)
    }
    private static func line(_ value: JSONValue?, _ least: Int) -> [Double]? {
        guard case .array(let y)? = value, (least...maxSamples).contains(y.count) else { return nil }
        let read = y.compactMap(coordinate)
        return read.count == y.count ? read : nil
    }
    private static func curve(_ value: JSONValue?) -> Curve? {
        guard let own = only(value,["x0","x1","y"]), let (x0, x1) = span(own), let y = line(own["y"],2) else { return nil }
        return .init(x0: x0,x1: x1,y: y)
    }
    private static func vowel(_ value: JSONValue?) -> Vowel? {
        guard let own = only(value,["x0","x1","upper","lower","teeth","tongue"]), let (x0, x1) = span(own), let upper = line(own["upper"],vowelSamples), let lower = line(own["lower"],vowelSamples),
              upper.count == lower.count, zip(upper,lower).allSatisfy(<=), let teeth = number(own["teeth"],0...1), let tongue = number(own["tongue"],0...1) else { return nil }
        return .init(x0: x0,x1: x1,upper: upper,lower: lower,teeth: teeth,tongue: tongue)
    }
    private static func talk(_ value: JSONValue?) -> Talk? {
        guard let own = only(value,["open","wide","round","narrow"]) else { return nil }
        func size(_ shape: String) -> SIMD2<Double>? {
            guard case .array(let size)? = own[shape], size.count == 2, let w = number(size[0],1...maxWidth), let h = number(size[1],1...maxWidth) else { return nil }
            return .init(w,h)
        }
        guard let open = size("open"), let wide = size("wide"), let round = size("round"), let narrow = size("narrow") else { return nil }
        return .init(open: open,wide: wide,round: round,narrow: narrow)
    }
}
