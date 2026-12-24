/// givenChains.ts (docs/format.md §5.10 `chains`): the chains of joints a package gives a part, in place of those the
/// player would work out for it: which layers take them, and how their vertices follow them. The swing itself is
/// RigPieceSwing's.
enum RigGivenChains {
    /// MAX_PART_CHAINS, MAX_CHAIN_JOINTS: the most chains a part has, and joints a chain; and the furthest a joint is off
    /// the canvas's corner, each way.
    static let maxChains = 8, maxJoints = 16, farthest = 16_384.0
    /// CHAIN_CELLS: what is worn is meshed for its chains with at least this many cells along its longer side.
    static let chainCells = 16.0
    /// BEND_REACH: across a chain's bend a vertex follows every segment about as near as the nearest: this share further
    /// off, and a pixel.
    static let bendReach = 0.5
    /// FAR_SHARE: a chain over about three times as far off as the nearest has no say in a vertex.
    static let farShare = 0.1
    /// LEAST_STEP: a joint is told apart from the one before it as if at least this share of its chain's length further
    /// along.
    static let leastStep = 0.02

    typealias Joint = SIMD2<Double>
    typealias Layer = RigPlaybackDocument.Layer

    /// isGarmentPiece: a piece of a split garment. (By code points, as the reference runtime reads a string.)
    static func garmentPiece(_ layer: Layer) -> Bool {
        RigGarmentMesh.roles.contains(layer.role) && layer.piece?.unicodeScalars.contains(":") == true
    }
    /// isWorn: worn or held whole.
    static func worn(_ layer: Layer) -> Bool { layer.rigidAttachment && (layer.fade ?? "").isEmpty && layer.cutFrom == nil }

    private static func part(of layer: Layer, _ profile: RigPlaybackDocument.PartProfile?) -> RigPlaybackDocument.Part? {
        guard garmentPiece(layer) || worn(layer) else { return nil }
        return profile?.parts.first { $0.layer == layer.packageName && $0.separate && $0.chains != nil }
    }

    /// givenChainsOf: the part whose chains `layer` swings by, and those of them that are its own; nil for a layer that
    /// takes none or is given none. Of a pair in one layer drawn as two halves, each takes the chains on its side of where
    /// they part.
    static func of(_ layer: Layer, _ profile: RigPlaybackDocument.PartProfile?) -> (part: RigPlaybackDocument.Part, chains: [[Joint]])? {
        guard let part = part(of: layer,profile) else { return nil }
        var chains = part.chains!.map { $0.joints.map { Joint($0[0],$0[1]) } }
        if layer.wholeWidth != nil {
            chains = chains.filter { joints in
                let middle = joints.reduce(0) { $0 + $1.x } / Double(joints.count)
                return layer.side == "L" ? middle < layer.x + layer.w : middle >= layer.x
            }
        }
        return chains.isEmpty ? nil : (part,chains)
    }

    /// chainedCells: the least cells each way the mesh of a worn layer given chains needs to bend by them; a pair's halves
    /// each as many as the whole.
    static func cells(_ layer: Layer, _ profile: RigPlaybackDocument.PartProfile?) -> SIMD2<Double>? {
        guard worn(layer), part(of: layer,profile) != nil else { return nil }
        let w = layer.wholeWidth ?? layer.w, cell = max(w,layer.h,1) / chainCells
        return SIMD2(max(2,(w / cell).rounded(.up)),max(2,(layer.h / cell).rounded(.up)))
    }

    /// alongChain: how far along a chain each joint is, from 0 at its root to 1 at its tip, and its length: along its own
    /// line, however it winds. Joints drawn on one another still come one after the other.
    static func along(_ joints: [Joint]) -> (along: [Double], length: Double) {
        let steps = zip(joints,joints.dropFirst()).map { distance($1.x - $0.x,$1.y - $0.y) }
        let length = steps.reduce(0,+), least = max(1e-3,leastStep * length)
        var at = [0.0]
        for step in steps { at.append(at[at.count - 1] + max(least,step)) }
        let whole = at[at.count - 1]
        return (at.map { $0 / whole },length)
    }

    /// ChainWeights: how each vertex follows the joints: each joint, numbered through the chains, and how much, for vertex
    /// `v` those from `start[v]` to `start[v + 1]`.
    struct Weights: Sendable { var start = [0], joints = [(joint: Int, share: Float)]() }

    /// chainWeights: each vertex goes as its nearest place on the nearest chain does: what is past a root, or beside it, is
    /// held with it. Where another segment is about as near (inside a bend) or another chain (between two tails), it goes
    /// partly with that too, by how near each is, so nothing parts or folds from one to the next.
    static func weights(_ chains: [[Joint]], rest: [SIMD2<Float>]) -> Weights {
        var first = [Int](), total = 0
        for joints in chains { first.append(total); total += joints.count }
        let roots = Set(first)
        var out = Weights()
        for p in rest {
            var shares = [Double](repeating: 0,count: total)
            let reached = chains.map { near($0,Double(p.x),Double(p.y)) }
            let nearest = reached.reduce(Double.infinity) { min($0,$1.distance) }
            let says = reached.map { at -> Double in let ratio = (nearest + 1) / (at.distance + 1); return max(0,ratio * ratio - farShare) }
            let said = says.reduce(0,+)
            for (c, at) in reached.enumerated() {
                for one in at.segments {
                    let own = one.weight * says[c] / said, joint = first[c] + one.segment
                    shares[joint] += own * (1 - one.t)
                    shares[joint + 1] += own * one.t
                }
            }
            // (A root does not swing: its share says only that the vertex is held.)
            for (joint, share) in shares.enumerated() where share > 0 && !roots.contains(joint) { out.joints.append((joint,Float(share))) }
            out.start.append(out.joints.count)
        }
        return out
    }

    /// nearSegments: how far a point is from a chain, and the segments it is about nearest to, with how much each has of it
    /// (together 1).
    private static func near(_ joints: [Joint], _ x: Double, _ y: Double) -> (distance: Double, segments: [(segment: Int, t: Double, weight: Double)]) {
        let reached = zip(joints,joints.dropFirst()).map { from, to -> (t: Double, distance: Double) in
            let ex = to.x - from.x, ey = to.y - from.y, length = ex * ex + ey * ey
            let along = ((x - from.x) * ex + (y - from.y) * ey) / (length == 0 ? 1 : length), t = max(0,min(1,along))
            return (t,distance(x - from.x - t * ex,y - from.y - t * ey))
        }
        let nearest = reached.reduce(Double.infinity) { min($0,$1.distance) }, band = bendReach * nearest + 1
        let segments = reached.enumerated().map { index, at -> (segment: Int, t: Double, weight: Double) in
            let share = max(0,1 - (at.distance - nearest) / band)
            return (index,at.t,share * share)
        }
        let sum = segments.reduce(0) { $0 + $1.weight }
        return (nearest,segments.filter { $0.weight > 0 }.map { ($0.segment,$0.t,$0.weight / sum) })
    }

    /// (Rooted, not `hypot`: the reference runtime's differs in its last bit.)
    static func distance(_ x: Double, _ y: Double) -> Double { (x * x + y * y).squareRoot() }
}
