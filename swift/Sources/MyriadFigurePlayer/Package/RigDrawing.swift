import Foundation

/// How a figure's layers are drawn beyond their array order (drawing.ts, docs/format.md §5.15; rust/src/package/drawing.rs),
/// from version 10 on: layers that change places as the head turns, layers cut to others, and her own eyes and mouth. A package names a layer as
/// `layers` names it, and a name stands for every layer that has it; what is made of one at load (a piece cut out of it, a
/// half of a pair) goes with it. (An object, so that a document, copied often, carries one word of it.)
final class RigDrawing: Sendable {
    enum Axis: String, Sendable { case headYaw, headPitch }
    /// Layers drawn in another place in the stack while her head is turned past an angle, by name.
    struct Switch: Sendable, Equatable {
        let layers: [String], axis: Axis, past, back: Double
        /// What they are moved to, drawn just under the lowest layer of that name or just over its uppermost.
        let to: String, over: Bool, seconds: Double
    }
    /// Layers drawn only where others are (`inside`), only where others are not (`outside`), or both, by name.
    struct Clip: Sendable, Equatable { let layers: [String], inside: [String]?, outside: [String] }
    let switches: [Switch], clips: [Clip]
    /// Her own eyes and mouth, by the package's names for their layers.
    let ownFace: RigOwnFace?

    /// How long a move is faded over when its switch does not say (`DRAW_SWITCH_SECONDS`), and at the most.
    private static let seconds = 0.3, mostSeconds = 2.0
    /// The least a switch's `past` and `back` lie apart (`DRAW_SWITCH_MARGIN`).
    private static let margin = 0.02
    /// The most switches, clips, and names in each of their lists (`MAX_DRAWING`).
    private static let most = 128

    /// Whether it has no field but these: one that says more than is read here would be drawn wrong.
    static func only(_ item: [String: JSONValue], _ known: Set<String>) -> Bool { item.keys.allSatisfy(known.contains) }
    /// A version 10 package's `drawing`, naming only `layers` (as the package has them); nil if it is not one (`isDrawing`).
    init?(_ said: JSONValue, layers: [RigOwnFace.Named]) {
        guard case .object(let fields) = said, fields["version"]?.finiteNumber == 1, Self.only(fields,["version", "switches", "clips", "ownFace"]) else { return nil }
        // (Names are told apart by their bytes, as the other players tell them, not as Swift compares texts.)
        typealias Name = RigRawJSON.Key
        let names = Set(layers.map { Name($0.name) })
        func named(_ value: JSONValue?) -> String? { value?.string.flatMap { names.contains(Name($0)) ? $0 : nil } }
        func among(_ list: [String], _ name: String) -> Bool { list.contains { Name($0) == Name(name) } }
        func listed(_ value: JSONValue?) -> [String]? {
            guard case .array(let list)? = value, !list.isEmpty, list.count <= Self.most else { return nil }
            let found = list.compactMap(named)
            return found.count == list.count ? found : nil
        }
        func turn(_ value: JSONValue?) -> Double? { value?.finiteNumber.flatMap { (-1...1).contains($0) ? $0 : nil } }
        /// The list under `key`, each of it as `read` reads it; empty without one, nil if it is no such list.
        func items<T>(_ key: String, _ read: ([String: JSONValue]) -> T?) -> [T]? {
            guard let value = fields[key] else { return [] }
            guard case .array(let list) = value, list.count <= Self.most else { return nil }
            var found = [T]()
            for item in list {
                guard case .object(let item) = item, let one = read(item) else { return nil }
                found.append(one)
            }
            return found
        }
        let switches = items("switches") { item -> Switch? in
            guard Self.only(item,["layers", "axis", "past", "back", "under", "over", "seconds"]),
                  let layers = listed(item["layers"]), let axis = item["axis"]?.string.flatMap(Axis.init), let past = turn(item["past"]), let back = turn(item["back"]),
                  abs(past - back) >= Self.margin - 1e-9, (item["under"] == nil) != (item["over"] == nil),
                  let to = named(item["under"] ?? item["over"]), !among(layers,to) else { return nil }
            var seconds = Self.seconds
            if let given = item["seconds"] {
                guard let given = given.finiteNumber, (0...Self.mostSeconds).contains(given) else { return nil }
                seconds = given
            }
            return Switch(layers: layers, axis: axis, past: past, back: back, to: to, over: item["over"] != nil, seconds: seconds)
        }
        // One mask a layer; and an iris is cut to its eye white already (§5.3.1).
        var clipped = Set(layers.filter { $0.name.hasPrefix("irides") || $0.role == "iris-silly" || $0.role == "lovestruck-heart" }.map { Name($0.name) })
        let clips = items("clips") { item -> Clip? in
            guard Self.only(item,["layers", "inside", "outside"]), let layers = listed(item["layers"]), item["inside"] != nil || item["outside"] != nil else { return nil }
            var cut: [[String]?] = [nil, nil]
            for (i, key) in ["inside", "outside"].enumerated() where item[key] != nil {
                guard let list = listed(item[key]), !list.contains(where: { among(layers,$0) }) else { return nil }
                cut[i] = list
            }
            for name in layers where !clipped.insert(Name(name)).inserted { return nil }
            return Clip(layers: layers, inside: cut[0], outside: cut[1] ?? [])
        }
        guard let switches, let clips else { return nil }
        self.switches = switches; self.clips = clips
        if let own = fields["ownFace"] { guard let read = RigOwnFace(own,layers: layers,clips: clips) else { return nil }; ownFace = read } else { ownFace = nil }
    }

    /// By which of a scene's layers it names, `layers` each one's id and its package's name for it.
    struct Bound: Sendable {
        struct Switch: Sendable { let layers: Set<Int>, to: Set<Int>, over: Bool }
        struct Clip: Sendable { let layers: Set<Int>, inside: Set<Int>?, outside: Set<Int> }
        let switches: [Switch], clips: [Clip]
        /// What each clipped layer is cut to: which of `clips`.
        let clipOf: [Int: Int]

        /// `order` with what the switches have moved in its place, each layer with how much of its opacity it is drawn at
        /// there (drawSwitches.ts `switchedStack`). Part way, a moving layer is there twice: first its other place fades
        /// in with its own still whole, then its own fades out.
        ///
        /// With `among` (what of the stack is drawn again over a raised arm), only what is in it: a layer in its own place
        /// when it is one of them, a moved one when the layer it is moved to is.
        func stack(_ order: [Int], shares: [Double], among: [Int]? = nil) -> [(id: Int, share: Double)] {
            guard shares.contains(where: { $0 > 0 }) else { return (among ?? order).map { ($0, 1) } }
            var left = [Double](repeating: 1, count: order.count)
            // What is drawn just before and just after each place of the stack.
            var before = [Int: [(id: Int, share: Double)]](), after = before
            for (own, share) in zip(switches, shares) where share > 0 {
                guard let place = own.over ? order.lastIndex(where: own.to.contains) : order.firstIndex(where: own.to.contains) else { continue }
                for (at, id) in order.enumerated() where own.layers.contains(id) {
                    let moved = (id: id, share: min(1, share * 2))
                    if own.over { after[place, default: []].append(moved) } else { before[place, default: []].append(moved) }
                    left[at] = min(left[at], min(1, 2 - share * 2))
                }
            }
            var stack = [(id: Int, share: Double)]()
            for (at, id) in order.enumerated() where among?.contains(id) ?? true {
                stack += before[at] ?? []
                if left[at] > 0 { stack.append((id, left[at])) }
                stack += after[at] ?? []
            }
            return stack
        }
    }

    func bound(to layers: [(id: Int, name: String)]) -> Bound {
        let named = layers.map { (id: $0.id, name: RigRawJSON.Key($0.name)) }
        func ids(_ names: [String]) -> Set<Int> { let names = Set(names.map(RigRawJSON.Key.init)); return Set(named.filter { names.contains($0.name) }.map(\.id)) }
        let clips = clips.map { Bound.Clip(layers: ids($0.layers), inside: $0.inside.map(ids), outside: ids($0.outside)) }
        var of = [Int: Int]()
        for (k, clip) in clips.enumerated() { for id in clip.layers { of[id] = k } }
        return Bound(switches: switches.map { .init(layers: ids($0.layers), to: ids([$0.to]), over: $0.over) }, clips: clips, clipOf: of)
    }
}

extension RigSceneGeometry {
    /// The package's drawing by these layers; nil without one.
    var drawing: RigDrawing.Bound? { artwork.document.drawing?.bound(to: layers.map { ($0.id, $0.entry.source.packageName) }) }
}

/// How far each of a package's switches has moved its layers (drawSwitches.ts `DrawSwitches`, rust/src/stage/draw_switches.rs):
/// a share, 0 in the layers' own place … 1 moved, that runs from one to the other over the switch's seconds once her head has
/// passed its angle.
struct RigDrawSwitches: Sendable {
    private var held: [(moved: Bool, share: Double)] = []

    /// Moves on by `dt` seconds (infinite: to where her head, `yaw` and `pitch`, has them); seen for the first time they
    /// are where her head has them, at once.
    mutating func step(_ switches: [RigDrawing.Switch], yaw: Double, pitch: Double, dt: Double) {
        let first = held.count != switches.count
        if first { held = Array(repeating: (false, 0), count: switches.count) }
        for (i, own) in switches.enumerated() {
            let further = own.past > own.back ? 1.0 : -1.0, value = (own.axis == .headYaw ? yaw : pitch) * further
            if value >= own.past * further { held[i].moved = true } else if value <= own.back * further { held[i].moved = false }
            let most = first || own.seconds <= 0 ? 1 : max(0, dt) / own.seconds, left = (held[i].moved ? 1 : 0) - held[i].share
            // (Landing on 0 or 1 exactly: only there is the layer drawn once.)
            held[i].share = abs(left) <= most ? held[i].share + left : held[i].share + (left < 0 ? -most : most)
        }
    }

    /// Each switch's share now; empty for a package without any.
    var shares: [Double] { held.map(\.share) }
}
