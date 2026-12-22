import FigureJSONValue
import Foundation

/// Her drawn gesture arms (armVariantPresenter.ts, armVariants.ts; rust/src/arms/gesture.rs). The site has the image model
/// draw her with one arm changed: waving, a finger up, a hand on her chest or at her chin, on each side of the picture.
/// The import cuts the raised arm out as a layer of its own (`arm-variant`), hidden until she raises it. Each side shows
/// one gesture at a time, and another waits for this one to go down. A side whose gesture arms carry a 3D model plays
/// them as that model (`Arm3D.Arms`); one whose model cannot be bound raises them flat, and so does a modelled side those it
/// has no model of, once its modelled arm hangs and has left her drawn one in its place (`Arm3D.Arms.makeWay`).
///
/// Raised flat over `riseSeconds`, the gesture arm is opaque from the first frame. It eases up out of `riseShare` of the
/// drop from its top to the canvas floor. Her drawn arm stays under it until halfway, then fades out by the end. Lowering
/// plays the rise backwards. An arm across her body (`shoulder` lift) stays on its shoulder and lifts most at the hand.
/// A hand raised clear of her body moves whole.
public struct RigGestureArms: Sendable {
    /// ARM_VARIANT_GESTURES.
    public static let gestures = ["wave", "point", "chest", "chin"]
    /// ARM_VARIANT_DRIVERS: the driver that raises each gesture, each side ([L, R]).
    static let drivers: [[RigDriver.Key]] = [[.handWaveL, .handPointL, .handChestL, .handChinL], [.handWaveR, .handPointR, .handChestR, .handChinR]]
    /// RAISED_AT: a gesture's driver past this raises it; the strongest one on a side wins.
    static let raisedAt = 0.5
    /// ARM_VARIANT_RISE_SECONDS, RISE_SHARE.
    public static let riseSeconds = 0.3
    static let riseShare = 0.35
    /// SHOULDER_REACH: a `shoulder` lift reaches its full shift at this share of the arm's length from the shoulder.
    /// SHOULDER_ROWS: the shoulder is the top of her drawn arm, over these rows.
    static let shoulderReach = 0.6, shoulderRows = 20.0

    /// A gesture arm's `armVariant` as the package has it (docs/format.md §5.3.5).
    public struct Variant: Sendable, Equatable {
        public let gesture: String
        public let lift: String?
        /// Its 3D model (§5.3.6), kept as it came.
        public let model: JSONValue?
        /// Where the gesture holds the hand off where it is drawn (`held`), kept as it came.
        public let held: JSONValue?
        /// One read as it came: anything not a record with a string `gesture` (and, if any, a string `lift`) is none.
        public struct Raw: Decodable, Sendable, Equatable {
            public let value: Variant?
            public init(_ value: Variant?) { self.value = value }
            private enum Keys: String, CodingKey { case gesture, lift, model, held }
            public init(from decoder: Decoder) throws {
                value = try? {
                    let c = try decoder.container(keyedBy: Keys.self)
                    return Variant(gesture: try c.decode(String.self, forKey: .gesture), lift: try c.decodeIfPresent(String.self, forKey: .lift),
                                   model: try c.decodeIfPresent(JSONValue.self, forKey: .model), held: try c.decodeIfPresent(JSONValue.self, forKey: .held))
                }()
            }
        }
    }
    enum Phase: Sendable { case rising, held, lowering }
    /// One gesture arm, bound (BoundVariant): its layer, its gesture, its drop, and each vertex's share of the shift (a
    /// `shoulder` lift; none moves it whole).
    struct Bound: Sendable { let id: Int, gesture: String, rise: Double, weights: [Double]? }
    /// One side of the picture (SideState).
    struct Side: Sendable {
        /// Her drawn arm on this side.
        var bases: [Int] = [], variants: [Bound] = []
        /// What it wears that is a layer of its own: it goes as that arm does (carriedPieces).
        var carried: [Int] = []
        var shown: Int?, phase: Phase?, since = 0.0, wanted: String?
        /// The shift last written, so an arm is marked moved once more as it comes to rest, held or hidden.
        var written = 0.0
        /// The layer of an arm put down this frame with a shift still written: back to unshifted.
        var settled: Int?
    }
    /// A gesture arm's shift this frame: down by `shift` canvas pixels, times each vertex's weight.
    public struct Lift: Sendable { public let shift: Double, weights: [Double]? }
    var sides = [Side(), Side()]

    /// Her gesture arms and her drawn arms from her package's layers, in its order, each with its mesh's rest vertices,
    /// on a canvas `canvasHeight` tall. `modelled`: the gestures each side ([L, R]) plays as a 3D model, if it has any.
    public init(layers: [(id: Int, source: RigPlaybackDocument.Layer, rest: [SIMD2<Float>])], canvasHeight: Double, modelled: [[String]?] = [nil, nil]) {
        let carried = RigCarriedPiece.of(layers.map(\.source))
        for (i, code) in ["L", "R"].enumerated() {
            let on = layers.filter { $0.source.side == code }
            let bases = on.filter { $0.source.role == "handwear" }
            let variants: [Bound] = on.compactMap { layer in
                guard layer.source.role == "arm-variant", let variant = layer.source.armVariant?.value,
                      modelled[i]?.contains(variant.gesture) != true else { return nil }
                let top = layer.rest.reduce(Double.infinity) { min($0, Double($1.y)) }
                return Bound(id: layer.id, gesture: variant.gesture, rise: Self.riseShare * max(0, canvasHeight - (top.isFinite ? top : 0)),
                             weights: variant.lift == "shoulder" ? Self.liftWeights(layer.rest, bases: bases.map(\.rest)) : nil)
            }
            if modelled[i] != nil && variants.isEmpty { continue }
            sides[i] = Side(bases: bases.map(\.id), variants: variants, carried: carried[i].map { layers[$0.layer].id })
        }
    }

    /// The gestures each side ([L, R]) raises flat.
    public var raisable: [[String]] { sides.map { $0.variants.map(\.gesture) } }
    /// Whether the layer `id` is an arm raised flat, so its vertices are its own.
    func raises(_ id: Int) -> Bool { sides.contains { $0.variants.contains { $0.id == id } } }
    /// What each side ([L, R]) shows or is raising now; none while down or going down.
    public var raised: [String?] {
        sides.map { s in s.phase == .rising || s.phase == .held ? s.shown.map { s.variants[$0].gesture } : nil }
    }

    /// The gesture whose driver is strongest past `raisedAt` on side `side` (0 left, 1 right) among `gestures`.
    static func strongest(_ d: RigDriver, side: Int, among gestures: [String]) -> String? {
        var best: String?, most = raisedAt
        for g in gestures {
            guard let at = Self.gestures.firstIndex(of: g) else { continue }
            let value = d[drivers[side][at]]
            if value >= most { most = value; best = g }
        }
        return best
    }
    /// follow: raises on each side the gesture whose driver is strongest past `raisedAt`, among those it raises flat and those
    /// it plays as a model (`modelled`), or puts it down. What each is asked for, of either.
    @discardableResult public mutating func follow(_ d: RigDriver, modelled: [[String]?] = [nil, nil]) -> [String?] {
        sides.indices.map { i in
            let flat = sides[i].variants.map(\.gesture), best = Self.strongest(d, side: i, among: (modelled[i] ?? []) + flat)
            sides[i].wanted = best.flatMap { flat.contains($0) ? $0 : nil }
            return best
        }
    }
    /// Each side: whether a gesture arm is not down, and whether one is asked for (`Arm3D.Arms.makeWay`).
    var calls: [(up: Bool, asked: Bool)] { sides.map { ($0.phase != nil, $0.wanted != nil) } }
    /// request: asks side `side` (0 left, 1 right) for `gesture`, or nothing.
    public mutating func request(side: Int, _ gesture: String?) { sides[side].wanted = gesture }

    /// applyOpacity: steps each side to `time` and writes this frame's opacity into `opacities` (by layer id): the
    /// gesture arm shown, the others hidden, her drawn arm faded under it. After every layer's own opacity is written. `free`: the
    /// sides whose gesture arm may be up now (`Arm3D.Arms.leaves`).
    public mutating func applyOpacity(time t: Double, _ opacities: inout [Int: Double], free: [Bool] = [true, true]) {
        for i in sides.indices where !sides[i].variants.isEmpty {
            sides[i].step(t, sides[i].wanted.flatMap { free[i] ? $0 : nil })
            let side = sides[i], x = side.progress(t)
            for (j, variant) in side.variants.enumerated() where opacities[variant.id] != nil {
                opacities[variant.id] = side.shown == j && side.phase != nil ? 1 : 0
            }
            let base: Double = switch side.phase {
            case .rising: x < 0.5 ? 1 : max(0, 1 - (x - 0.5) / 0.5)
            case .held: 0
            case .lowering: min(1, x / 0.5)
            case nil: 1
            }
            if base < 1 { for b in side.bases + side.carried where opacities[b] != nil { opacities[b]! *= base } }
        }
    }

    /// applyLift: each shown gesture arm's shift down at `time`, by layer id, once her layers are deformed. An arm whose
    /// shift has just changed is listed (its vertices moved), so one coming to rest, held or put down, is listed once
    /// more, unshifted.
    public mutating func lifts(time t: Double) -> [Int: Lift] {
        var out: [Int: Lift] = [:]
        for i in sides.indices {
            if let id = sides[i].settled { out[id] = Lift(shift: 0, weights: nil); sides[i].settled = nil }
            let side = sides[i]
            guard let shown = side.shown, let phase = side.phase else { continue }
            let variant = side.variants[shown], x = side.progress(t)
            let shift = switch phase {
            case .rising: (1 - Self.easeOutCubic(x)) * variant.rise
            case .lowering: x * x * x * variant.rise
            case .held: 0.0
            }
            let changed = shift != side.written
            sides[i].written = shift
            if shift != 0 || changed { out[variant.id] = Lift(shift: shift, weights: variant.weights) }
        }
        return out
    }
    /// A layer's deformed vertices moved down by `lift` (writeShift).
    public static func lifted(_ positions: [SIMD2<Float>], by lift: Lift) -> [SIMD2<Float>] {
        guard lift.shift != 0 else { return positions }
        return positions.enumerated().map { v, p in SIMD2(p.x, Float(Double(p.y) + lift.shift * (lift.weights?[v] ?? 1))) }
    }

    /// (`(1 - x) ** 3` as the reference has it, as a pow; its engine's pow and this library's may differ in the last
    /// bit, which the Float vertices then nearly always round away.)
    static func easeOutCubic(_ x: Double) -> Double { 1 - pow(1 - x, 3) }

    /// liftWeights: none at the shoulder, all of it `shoulderReach` of the arm's length away. The shoulder is the top of
    /// her drawn arm; without one, the top of this one.
    static func liftWeights(_ rest: [SIMD2<Float>], bases: [[SIMD2<Float>]]) -> [Double] {
        func span(_ points: [SIMD2<Float>]) -> (top: Double, bottom: Double) {
            points.reduce((Double.infinity, -Double.infinity)) { (min($0.0, Double($1.y)), max($0.1, Double($1.y))) }
        }
        let arm = bases.first { $0.count >= 3 && span($0).bottom - span($0).top > 8 } ?? rest
        let (top, bottom) = span(arm)
        let near = arm.filter { Double($0.y) < top + shoulderRows }.map { Double($0.x) }
        let shoulderX = near.isEmpty ? 0 : near.reduce(0, +) / Double(near.count)
        let reach = max(1, shoulderReach * (bottom - top))
        return rest.map { p in
            let x = min(1, hypot(Double(p.x) - shoulderX, Double(p.y) - top) / reach)
            // (Kept as Float, as the reference keeps them.)
            return Double(Float(x * x * (3 - 2 * x)))
        }
    }
}

extension RigGestureArms.Side {
    func progress(_ t: Double) -> Double { min(1, max(0, (t - since) / RigGestureArms.riseSeconds)) }

    /// step: `wanted`, what of `self.wanted` may be up now.
    mutating func step(_ t: Double, _ wanted: String?) {
        let x = progress(t)
        if phase == .rising && x >= 1 { phase = .held }
        // Back to rest, hidden, for the next time it comes up.
        if phase == .lowering && x >= 1 {
            if let shown, written != 0 { settled = variants[shown].id }
            phase = nil; shown = nil; written = 0
        }
        if phase == .rising || phase == .held, shown.map({ variants[$0].gesture }) != wanted {
            // Down from wherever it is now, so the arm never jumps.
            let at = phase == .rising ? 1 - RigGestureArms.easeOutCubic(x) : 0
            phase = .lowering
            since = t - cbrt(at) * RigGestureArms.riseSeconds
        }
        if phase == nil, let wanted, let at = variants.firstIndex(where: { $0.gesture == wanted }) {
            shown = at; phase = .rising; since = t
        }
    }
}
