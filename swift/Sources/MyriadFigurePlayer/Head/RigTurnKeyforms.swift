import Foundation

/// turnKeyforms.ts: a head turn drawn, not computed. As a 2D rigger keys a warp deformer at
/// AngleX ±30, each part of the head has its shape at the full turn either way, as a lattice over
/// its bounds; a turn in between mixes rest and key linearly. Nod keys, when present, add.
public enum RigTurnKeyforms {
    /// `back`: for each point of the turned drawing, how far back to where it was at rest (x, y per
    /// point, row by row). Each rest vertex finds its place by inverting it.
    public struct Lattice: Codable, Sendable, Equatable {
        public let box: [Double], grid: Int, back: [Double]
        /// The part's colour at the full turn as a multiple of rest's (r, g, b), as a 2D rig keys a multiply
        /// colour. Kept as the raw JSON the source reads loosely: absent decodes to nil, never refuses.
        public var multiply: JSONValue? = nil
        public init(box: [Double], grid: Int, back: [Double], multiply: JSONValue? = nil) { self.box = box; self.grid = grid; self.back = back; self.multiply = multiply }
    }
    /// A part's key at the full turn toward +x and −x; `up`/`down` at the full nod, else the nod is computed.
    public struct Key: Codable, Sendable, Equatable {
        public let plus, minus: Lattice
        public let up, down: Lattice?
        public init(plus: Lattice, minus: Lattice, up: Lattice? = nil, down: Lattice? = nil) { self.plus = plus; self.minus = minus; self.up = up; self.down = down }
    }
    /// Keyed by part family (`family`).
    public typealias Keyforms = [String:Key]

    /// isAnime25DTurnKeyforms: what the playback document accepts. `multiply` and unknown lattice fields are not checked.
    public static func valid(_ value: JSONValue) -> Bool {
        guard case .object(let keys) = value else { return false }
        return keys.values.allSatisfy { key in
            guard case .object(let k) = key, let plus = k["plus"], let minus = k["minus"], lattice(plus), lattice(minus) else { return false }
            return (k["up"].map(lattice) ?? true) && (k["down"].map(lattice) ?? true)
        }
    }
    private static func finite(_ v: JSONValue) -> Bool {
        switch v { case .number(let n): return n.isFinite; case .integer(let s): return Double(s)?.isFinite == true; default: return false }
    }
    private static func lattice(_ v: JSONValue) -> Bool {
        guard case .object(let l) = v, case .array(let box) = l["box"] ?? .null, box.count == 4, box.allSatisfy(finite),
              case .number(let grid) = l["grid"] ?? .null, grid.rounded(.towardZero) == grid, grid >= 2, grid <= 64,
              case .array(let back) = l["back"] ?? .null else { return false }
        return back.count == Int(grid) * Int(grid) * 2 && back.allSatisfy(finite)
    }
    public static func decode(_ value: JSONValue) throws -> Keyforms {
        guard valid(value) else { throw FigureError.invalid(String(localized: "rigAsset.error.turnKeyforms", defaultValue: "转头关键形无效")) }
        return try JSONDecoder().decode(Keyforms.self,from: JSONEncoder().encode(value))
    }

    /// The layer fields a key is chosen by.
    public struct Part: Sendable {
        public let group, role: String, side: String?, name: String?
        /// It follows what it is worn on (RigLayerMount): it takes no key of its own.
        public let mounted: Bool
        /// The key of its own its piece follows (ownPieceKey, docs/format.md §5.14.5), taken where one was measured.
        public let ownKey: String?
        public init(group: String, role: String, side: String?, name: String?, mounted: Bool = false, ownKey: String? = nil) { self.group = group; self.role = role; self.side = side; self.name = name; self.mounted = mounted; self.ownKey = ownKey }
        public init(_ l: RigPlaybackDocument.Layer) { self.init(group: l.group,role: l.role,side: l.side,name: l.name,mounted: l.layerMount != nil,ownKey: l.ownKey) }
        public init(_ s: RigLayerAttachment.Source) { self.init(group: s.group,role: s.role,side: s.side,name: s.name,mounted: s.mount != nil,ownKey: s.ownKey) }
    }
    /// turnKeyformFamily: every drawing of one eye turns with that eye's key.
    public static func family(_ p: Part) -> String? {
        let role = p.role, side = p.side.flatMap { $0.isEmpty ? nil : $0 }
        if role == "neck" || role == "neckwear" { return role }
        guard p.group == "head" else { return nil }
        if ["back-hair","front-hair","headwear","ears","earwear"].contains(role) { return role }
        if role == "nose" { return "nose" }
        if role == "eyebrow" { return side.map { "brow:" + $0 } ?? "face" }
        if let side, ["eye","iris","irides","lovestruck-heart"].contains(where: role.contains) { return "eye:" + side }
        if role.contains("mouth") || role.contains("drool") { return "mouth" }
        return "face"
    }
    /// turnKeyFor: a lock of front hair cut into its own layer ('front-hair-N') turns by its own key
    /// ('front-hair:N') where one was measured, else with the whole front hair. An iris (and what is
    /// drawn in its place) turns by its own key ('iris:L'/'iris:R') where one was measured, moving inside
    /// the white, else with the whole eye (e14bf7b8c). A mouth, nose or brow without a key turns with the
    /// face (c964a0861 `ON_THE_FACE`): a mouth too small to be found in every turned decomposition is not
    /// fitted at all, and turned by the computed head it slides off a keyed face. One keyed across but not
    /// nodding borrows the face's nod keys (19942e025). A piece that follows its own key (docs/format.md §5.14.5) takes it
    /// where one was measured.
    /// A piece that follows what it is worn on takes none: its role's were fitted on other pieces (layerMount.ts).
    public static func key(_ keyforms: Keyforms?, _ p: Part) -> Key? {
        guard let family = family(p), let keyforms, !p.mounted else { return nil }
        let key = measured(keyforms,p,family)
        guard ["mouth","nose","brow:L","brow:R"].contains(family) else { return key }
        guard let key else { return keyforms["face"].map(evenedFace) }
        // 19942e025: one keyed across but not nodding nods with the skin under it (the face's up/down, without the
        // face's colour), else the computed nod leaves it behind while the eyes and the face go down.
        guard key.up == nil || key.down == nil, let face = keyforms["face"], let faceUp = face.up, let faceDown = face.down else { return key }
        var up = evened(faceUp), down = evened(faceDown)
        up.multiply = nil; down.multiply = nil
        return .init(plus: key.plus,minus: key.minus,up: up,down: down)
    }
    /// measuredKey: the key measured on the layer or its family, before what a feature borrows from the face.
    private static func measured(_ keyforms: Keyforms, _ p: Part, _ family: String) -> Key? {
        // A lock, an iris, or a piece that follows its own key has a key of its own; else its family's.
        var own = p.ownKey
        let digits = p.name.flatMap { $0.hasPrefix("front-hair-") ? $0.dropFirst("front-hair-".count) : nil }
        if family == "front-hair", let digits, !digits.isEmpty, digits.allSatisfy({ ("0"..."9").contains($0) }) { own = "front-hair:" + digits }
        else if family.hasPrefix("eye:"), ["iris","irides","lovestruck-heart"].contains(where: p.role.contains) { own = "iris:" + family.dropFirst("eye:".count) }
        if let own, let key = keyforms[own] { return key }
        return family == "face" ? keyforms[family].map(evenedFace) : keyforms[family]
    }
    /// FACE_EVENING: how far the face's key is evened, as a share of its box: the standard deviation of the average it is
    /// taken by.
    static let faceEvening = 0.08
    /// EVENED_FROM, EVENED_BY: where down its box the face's key begins to be evened, and from where it is wholly so: her
    /// jaw, not her temples.
    static let evenedFrom = 0.5, evenedBy = 0.8
    /// CHEEK_ACROSS, CHEEK_DOWN: where her cheek by the near ear keeps to the drawing: from its edge, as shares of the box's
    /// width, whole to the first and gone by the second; and down the box the same.
    static let cheekAcross = (0.25,0.5), cheekDown = (0.7,0.9)
    /// evenedFace: the face's key, evened. It is fitted along the drawn line of her jaw, and the fit leaves small bumps there
    /// from one lattice point to the next, which draw her chin flat or with a corner either side. The skin has no feature of
    /// its own to keep in place, so its key can be averaged over its neighbours; above the jaw it is left as fitted, where it meets
    /// her ears. A mouth, nose or brow that takes the face's key takes it evened too, and stays on the skin.
    /// Turned, the average draws her cheek in from the near ear, the left one of the canvas at a full turn right, and what
    /// is behind shows between the two: there it is kept out where it was fitted.
    static func evenedFace(_ face: Key) -> Key {
        .init(plus: cheekKept(face.plus,side: 1),minus: cheekKept(face.minus,side: -1),up: face.up.map(evened),down: face.down.map(evened))
    }
    /// Eased from 0 at `from` to 1 at `by`.
    private static func eased(_ at: Double, _ from: Double, _ by: Double) -> Double {
        let t: Double = max(0,min(1,(at - from) / (by - from)))
        return t * t * (3 - 2 * t)
    }
    /// cheekKept: a turn's lattice evened, but no further into her face by the near ear than as fitted; `side` 1 has that
    /// ear on the left of the canvas, -1 on the right.
    static func cheekKept(_ lattice: Lattice, side: Double) -> Lattice {
        let grid = lattice.grid, last = Double(lattice.grid - 1)
        let smooth = evened(lattice)
        var back = smooth.back
        for n in stride(from: 0,to: back.count,by: 2) {
            // A lattice point's offset is back to rest: less of it at the left edge draws the edge further right.
            let lost: Double = lattice.back[n] - back[n]
            guard lost * side > 0 else { continue }
            let across = Double(n / 2 % grid) / last, down = Double(n / 2 / grid) / last
            let near: Double = side > 0 ? across : 1 - across
            let byWidth: Double = 1 - eased(near,cheekAcross.0,cheekAcross.1)
            let byHeight: Double = 1 - eased(down,cheekDown.0,cheekDown.1)
            back[n] += lost * (byWidth * byHeight)
        }
        return .init(box: smooth.box,grid: grid,back: back,multiply: smooth.multiply)
    }
    /// evenedLattice: a lattice with its lower part averaged over its neighbours, across and then down. Past an edge the offsets go on as they
    /// came to it (each the edge's twice less the one as far inside), so a key that only moves or stretches the part is left
    /// as it is.
    static func evened(_ lattice: Lattice) -> Lattice {
        let grid = lattice.grid, last = grid - 1
        let deviation: Double = faceEvening * Double(last)
        let reach = Int((3 * deviation).rounded(.up))
        var weights: [Double] = [], total = 0.0
        for n in 0...(2 * reach) {
            let d = Double(n - reach)
            let weight = exp(-0.5 * d * d / (deviation * deviation))
            weights.append(weight); total += weight
        }
        func averaged(_ values: [Double], _ step: Int, _ across: Int) -> [Double] {
            var out = values
            for line in 0..<grid {
                for c in 0..<2 {
                    func at(_ n: Int) -> Double { values[(line * across + n * step) * 2 + c] }
                    for n in 0..<grid {
                        var sum = 0.0
                        for k in -reach...reach {
                            let m = n + k
                            let value: Double = m < 0 ? 2 * at(0) - at(-m) : m > last ? 2 * at(last) - at(2 * last - m) : at(m)
                            sum += weights[k + reach] * value
                        }
                        out[(line * across + n * step) * 2 + c] = sum / total
                    }
                }
            }
            return out
        }
        let even = averaged(averaged(lattice.back,1,grid),grid,1)
        var back = lattice.back
        for n in back.indices {
            let down = Double(n / 2 / grid) / Double(last)
            back[n] += (even[n] - back[n]) * eased(down,evenedFrom,evenedBy)
        }
        return .init(box: lattice.box,grid: grid,back: back,multiply: lattice.multiply)
    }
    /// WHOLE_PARTS: the parts her head is made of, each keyed over its whole outline. Their nod key bends most along that
    /// outline (the jaw, the chin), so read where the turn has taken a point it is read off the line it was fitted to, and
    /// the jaw buckles: at the corners their turn and nod are added.
    static let wholeParts: Set<String> = ["face","front-hair","back-hair","ears","neck","neckwear"]
    /// composesCorners: whether a layer's corner keys are composed (turnedNod) rather than added: a small part's, told by
    /// its family, where its nod was measured on it. One that nods with the face goes as the face does, or it slides over the skin.
    static func composesCorners(_ keyforms: Keyforms?, _ p: Part) -> Bool {
        guard let keyforms, let family = family(p), !wholeParts.contains(family), let key = measured(keyforms,p,family) else { return false }
        return key.up != nil && key.down != nil
    }

    /// Whether a layer's turn and its nod are both drawn: the computed head moves it in neither (`unkeyed`).
    public static func turnsAndNodsByKey(_ keyforms: Keyforms?, _ p: Part) -> Bool {
        guard let key = key(keyforms,p) else { return false }
        return key.up != nil && key.down != nil
    }

    /// Each vertex's offset at the full turn either way (x, y per vertex, Float32 as uploaded).
    public struct Bound: Codable, Sendable, Equatable {
        /// The multiply colour at each full key (r, g, b), when the keys hold one.
        public struct Multiply: Codable, Sendable, Equatable {
            public let plus, minus: [Float]
            public let up, down: [Float]?
        }
        /// At the full turn and the full nod together, per turn side and nod side (turnedNod, 2813540ee, or the two added:
        /// composesCorners). Nil without a
        /// nod key, or where a caller built the turn by hand.
        public struct Corners: Codable, Sendable, Equatable {
            public var plusUp, plusDown, minusUp, minusDown: [Float]
        }
        public var plus, minus: [Float]
        public var up, down: [Float]?
        public var multiply: Multiply? = nil
        /// A body key's share per vertex of the torso's cylinder in place of the key (bodyTurnKeyforms.ts fromSole,
        /// d834dc22a, 512c58b37).
        public var cylinder: [Float]? = nil
        public var corners: Corners? = nil
        public func fits(_ vertexCount: Int) -> Bool { [plus,minus,up ?? plus,down ?? plus].allSatisfy { $0.count == vertexCount * 2 } }
    }
    /// bindTurnKeyform (turnKeyforms.ts:106): where in the turned drawing each rest point went. An accessory lying mostly
    /// outside its key's box takes none (0429e9ba0), and a mouth's key keeps only its move and stretch (4d74327b7), which are
    /// fitted on `fitted` where that is not `rest` itself: a larger drawing's points, which it is one part of.
    public static func bind(_ keyforms: Keyforms?, part: Part, rest: [SIMD2<Float>], fitted: [SIMD2<Float>]? = nil) -> Bound? {
        guard let key = key(keyforms,part) else { return nil }
        let family = family(part)
        if let family, accessoryKeys.contains(family), !holds(key,rest) { return nil }
        let composed = composesCorners(keyforms,part)
        guard family == "mouth" else { return bind(key,rest: rest,composed: composed) }
        let own = fitted ?? rest
        return unsheared(bind(key,rest: own,composed: composed),rest: own,at: rest)
    }
    /// ACCESSORY_KEYS, HELD_SHARE (`:126`–`:127`): an accessory's key is fitted on the pieces of that kind the decomposition
    /// had. A piece lying outside its box is another one (h00: an earring recovered by the import beside the right ear,
    /// under the left ear's tassel key): the lattice, clamped at its edge, would fling it off the head. It rides its host
    /// instead.
    static let accessoryKeys: Set<String> = ["earwear","headwear"], heldShare = 0.5
    /// holds (`:129`): at least HELD_SHARE of the rest points inside the key's box, either way.
    public static func holds(_ key: Key, _ rest: [SIMD2<Float>]) -> Bool {
        if rest.isEmpty { return true }
        var inside = 0
        for q in rest {
            let x = Double(q.x), y = Double(q.y)
            func within(_ box: [Double]) -> Bool { x >= box[0] && x <= box[2] && y >= box[1] && y <= box[3] }
            if within(key.plus.box) || within(key.minus.box) { inside += 1 }
        }
        return Double(inside) >= Double(rest.count) * heldShare
    }
    /// MOUTH_SCALE (`:143`): a mouth's key scales it by at most this much either way: turned 30°, it narrows by cos 30°.
    public static let mouthScale = 0.25
    /// unsheared (`:154`, 4d74327b7): a mouth's key, as a move and a stretch along each axis only. It is fitted on the mouth
    /// the turned drawings drew, often another shape than the one shown: an open mouth over the closed one's fit reaches
    /// lattice cells only the fit's smoothing set, and came out sheared into a hard parallelogram. Per key, the offsets are
    /// fitted over the layer's own points as t + s·(p − centre) per axis, which keeps the mouth's place and its narrowing
    /// and drops the shear. `at`: the points given that fit.
    static func unsheared(_ bound: Bound, rest: [SIMD2<Float>], at: [SIMD2<Float>]) -> Bound {
        let n = Double(rest.count)
        var cx = 0.0, cy = 0.0
        for q in rest { cx += Double(q.x) / n; cy += Double(q.y) / n }
        func fit(_ offsets: [Float]) -> [Float] {
            var out = [Float](repeating: 0,count: at.count * 2)
            for axis in 0..<2 {
                let centre = axis == 0 ? cx : cy
                func p(_ v: Int) -> Double { Double(axis == 0 ? rest[v].x : rest[v].y) }
                var mean = 0.0
                for v in rest.indices { mean += Double(offsets[v * 2 + axis]) / n }
                var covariance = 0.0, variance = 0.0
                for v in rest.indices {
                    let d = p(v) - centre
                    covariance += d * (Double(offsets[v * 2 + axis]) - mean); variance += d * d
                }
                // A mouth drawn as a line has no height to stretch.
                let scale = variance / n < 1 ? 0 : jsMax(-mouthScale,jsMin(mouthScale,covariance / variance))
                for v in at.indices { out[v * 2 + axis] = Float(mean + scale * (Double(axis == 0 ? at[v].x : at[v].y) - centre)) }
            }
            return out
        }
        var out = bound
        out.plus = fit(bound.plus); out.minus = fit(bound.minus); out.up = bound.up.map(fit); out.down = bound.down.map(fit)
        out.corners = bound.corners.map { .init(plusUp: fit($0.plusUp),plusDown: fit($0.plusDown),minusUp: fit($0.minusUp),minusDown: fit($0.minusDown)) }
        return out
    }
    /// bindTurnKey (`:193`, aa341cc52): a key's offsets at each rest point (x, y per point), with the corners composed where
    /// it nods (2813540ee), or its turn and nod added there.
    public static func bind(_ key: Key, rest: [SIMD2<Float>], composed: Bool = true) -> Bound {
        let nod = key.up != nil && key.down != nil
        let tinted = truthy(key.plus.multiply) || truthy(key.minus.multiply) || nod && (truthy(key.up!.multiply) || truthy(key.down!.multiply))
        let plus = invert(key.plus,rest), minus = invert(key.minus,rest)
        let up = nod ? invert(key.up!,rest) : nil, down = nod ? invert(key.down!,rest) : nil
        func added(_ turn: [Float], _ nodded: [Float]) -> [Float] { turn.indices.map { i in Float(Double(turn[i]) + Double(nodded[i])) } }
        var corners: Bound.Corners?
        if let up, let down {
            corners = composed ? turnedNod(key,rest: rest,plus: plus,minus: minus)
                : .init(plusUp: added(plus,up),plusDown: added(plus,down),minusUp: added(minus,up),minusDown: added(minus,down))
        }
        return .init(plus: plus,minus: minus,up: up,down: down,
                     multiply: tinted ? .init(plus: multiply(of: key.plus),minus: multiply(of: key.minus),up: nod ? multiply(of: key.up!) : nil,down: nod ? multiply(of: key.down!) : nil) : nil,
                     corners: corners)
    }
    /// turnedNod (`:223`, 2813540ee): a small part's corner keys, composed rather than summed: each rest point turned, then nodded as
    /// the nod key moves the place it was turned to. Summed, a turn and a nod that each narrow a part along the same line
    /// (the far eye by the turn and its lid by the nod) take its width away twice over, and it folds; composed, the nod
    /// narrows what the turn left. The place is taken less the part's whole move in the turn, so a small part's nod key is
    /// read on the part, not across the face where it was never fitted.
    static func turnedNod(_ key: Key, rest: [SIMD2<Float>], plus: [Float], minus: [Float]) -> Bound.Corners {
        func corner(_ turn: [Float], _ lattice: Lattice, _ nod: Lattice) -> [Float] {
            let (mx,my) = latticeMove(lattice)
            // Stored as the source's Float32Array.
            let turned = rest.indices.map { i in SIMD2(Float(Double(rest[i].x) + Double(turn[i * 2]) - mx),Float(Double(rest[i].y) + Double(turn[i * 2 + 1]) - my)) }
            var nodded = invert(nod,turned)
            for i in nodded.indices { nodded[i] = Float(Double(nodded[i]) + Double(turn[i])) }
            return nodded
        }
        return .init(plusUp: corner(plus,key.plus,key.up!),plusDown: corner(plus,key.plus,key.down!),minusUp: corner(minus,key.minus,key.up!),minusDown: corner(minus,key.minus,key.down!))
    }
    /// latticeMove (`:244`): a key's whole move: its lattice points, turned, less where they were at rest, on average.
    static func latticeMove(_ lattice: Lattice) -> (Double,Double) {
        var x = 0.0, y = 0.0
        for n in stride(from: 0,to: lattice.back.count,by: 2) { x -= lattice.back[n]; y -= lattice.back[n + 1] }
        let count = Double(lattice.back.count / 2)
        return (x / count,y / count)
    }
    /// JavaScript truthiness of a JSON value.
    private static func truthy(_ v: JSONValue?) -> Bool {
        switch v {
        case nil, .null?: return false
        case .bool(let b)?: return b
        case .number(let n)?: return n != 0
        case .string(let s)?: return !s.isEmpty
        case .integer?, .array?, .object?: return true
        }
    }
    /// multiplyOf: a key's multiply colour, white without one; each channel `m[i]` held to 0.5…1.5 when a finite number.
    public static func multiply(of lattice: Lattice) -> [Float] {
        let m = lattice.multiply
        return (0..<3).map { i in
            guard truthy(m) else { return 1 }
            let v: JSONValue?
            switch m { case .array(let a)?: v = i < a.count ? a[i] : nil; case .object(let o)?: v = o[String(i)]; default: v = nil }
            let n: Double? = switch v { case .number(let n)?: n; case .integer(let s)?: Double(s); default: nil }
            guard let n, n.isFinite else { return 1 }
            return Float(Swift.max(0.5,Swift.min(1.5,n)))
        }
    }
    /// turnKeyformMultiply: rest's white, mixed toward each key by its share.
    public static func multiply(_ bound: Bound, amount: Double, nod: Double) -> SIMD3<Float> {
        guard let m = bound.multiply else { return .one }
        let key = amount >= 0 ? m.plus : m.minus, share = jsMin(1,abs(amount))
        let nodKey = nod >= 0 ? m.up : m.down, nodShare = nodKey != nil ? jsMin(1,abs(nod)) : 0
        func channel(_ i: Int) -> Float { Float(1 + (Double(key[i]) - 1) * share + (nodKey.map { (Double($0[i]) - 1) * nodShare } ?? 0)) }
        return .init(channel(0),channel(1),channel(2))
    }
    /// For each rest point q, the turned point t with t + back(t) = q, as t − q (invertLattice, turnKeyforms.ts:291, 2813540ee).
    /// Stepping t ← q − back(t) finds it wherever the key moves its neighbourhood less than it moves itself; where a part is
    /// squeezed hard (the far eye at the full turn) the steps overshoot and swing back and forth for ever, so there t is
    /// solved on the lattice itself (latticeRoot). Points whose steps settle come out as before, bit for bit.
    public static func invert(_ lattice: Lattice, _ rest: [SIMD2<Float>]) -> [Float] {
        var out = [Float](repeating: 0,count: rest.count * 2), cells: Cells?
        for (i,q) in rest.enumerated() {
            let qx = Double(q.x), qy = Double(q.y)
            var tx = qx, ty = qy, settled = false
            for _ in 0..<30 {
                let at = sample(lattice,tx,ty), nx = qx - Double(at.x), ny = qy - Double(at.y)
                let moved = abs(nx - tx) + abs(ny - ty)
                tx = nx; ty = ny
                if moved < 0.01 { settled = true; break }
            }
            if !settled {
                if cells == nil { cells = Cells(lattice) }
                // Written through the source's Float32 scratch.
                if let root = cells!.root(qx,qy) { tx = Double(Float(root.x)); ty = Double(Float(root.y)) }
            }
            out[i * 2] = Float(tx - qx); out[i * 2 + 1] = Float(ty - qy)
        }
        return out
    }
    /// LatticeCells (`:332`, `latticeCells` `:343`): the lattice as cells, each with where its corners land at rest (t + back(t)), ringed by cells
    /// reaching `far` beyond the box that carry the edge's offsets outward, as `sample` holds them past the box. Within a
    /// cell t + back(t) is bilinear, so a rest point's turned point solves a quadratic there.
    public struct Cells {
        public static let far = 1e5
        public let xs, ys: [Double]
        /// Landing point per node of the ringed lattice (x, y per node, row by row).
        public let landed: [Double]
        /// Bounds of each cell's landed corners: x0, y0, x1, y1 per cell.
        public let bounds: [Double]
        public init(_ lattice: Lattice) {
            let x0 = lattice.box[0], y0 = lattice.box[1], x1 = lattice.box[2], y1 = lattice.box[3], grid = lattice.grid, side = grid + 2
            var xs = [Double](repeating: 0,count: side), ys = [Double](repeating: 0,count: side)
            for k in 0..<grid {
                xs[k + 1] = x0 + ((x1 - x0) * Double(k)) / Double(grid - 1)
                ys[k + 1] = y0 + ((y1 - y0) * Double(k)) / Double(grid - 1)
            }
            xs[0] = x0 - Self.far; ys[0] = y0 - Self.far; xs[side - 1] = x1 + Self.far; ys[side - 1] = y1 + Self.far
            var landed = [Double](repeating: 0,count: side * side * 2)
            for j in 0..<side {
                let lj = max(0,min(grid - 1,j - 1))
                for i in 0..<side {
                    let li = max(0,min(grid - 1,i - 1)), n = (j * side + i) * 2
                    landed[n] = xs[i] + lattice.back[(lj * grid + li) * 2]
                    landed[n + 1] = ys[j] + lattice.back[(lj * grid + li) * 2 + 1]
                }
            }
            var bounds = [Double](repeating: 0,count: (side - 1) * (side - 1) * 4)
            for j in 0..<(side - 1) {
                for i in 0..<(side - 1) {
                    let b = (j * (side - 1) + i) * 4
                    bounds[b] = .infinity; bounds[b + 1] = .infinity; bounds[b + 2] = -.infinity; bounds[b + 3] = -.infinity
                    for n in [j * side + i,j * side + i + 1,(j + 1) * side + i,(j + 1) * side + i + 1] {
                        bounds[b] = jsMin(bounds[b],landed[n * 2]); bounds[b + 1] = jsMin(bounds[b + 1],landed[n * 2 + 1])
                        bounds[b + 2] = jsMax(bounds[b + 2],landed[n * 2]); bounds[b + 3] = jsMax(bounds[b + 3],landed[n * 2 + 1])
                    }
                }
            }
            self.xs = xs; self.ys = ys; self.landed = landed; self.bounds = bounds
        }
        /// latticeRoot (`:388`): the turned point landing on (qx, qy), solved cell by cell; where a key folds and several
        /// do, the one nearest the rest point. Nil if none does.
        public func root(_ qx: Double, _ qy: Double) -> SIMD2<Double>? {
            let side = xs.count
            var best = Double.infinity, found = SIMD2<Double>.zero
            for j in 0..<(side - 1) {
                for i in 0..<(side - 1) {
                    let b = (j * (side - 1) + i) * 4
                    let slack = 1e-6 * (1 + bounds[b + 2] - bounds[b] + bounds[b + 3] - bounds[b + 1])
                    if qx < bounds[b] - slack || qy < bounds[b + 1] - slack || qx > bounds[b + 2] + slack || qy > bounds[b + 3] + slack { continue }
                    let a = (j * side + i) * 2, r = a + 2, d = a + side * 2, c = d + 2
                    let ex = landed[r] - landed[a], ey = landed[r + 1] - landed[a + 1]
                    let fx = landed[d] - landed[a], fy = landed[d + 1] - landed[a + 1]
                    let gx = landed[a] - landed[r] + landed[c] - landed[d], gy = landed[a + 1] - landed[r + 1] + landed[c + 1] - landed[d + 1]
                    let hx = qx - landed[a], hy = qy - landed[a + 1]
                    // h = u·e + v·f + u·v·g, crossed with the cell's sides: k2·v² + k1·v + k0 = 0.
                    let k2 = gx * fy - gy * fx, k1 = ex * fy - ey * fx + hx * gy - hy * gx, k0 = hx * ey - hy * ex
                    let scale = abs(k1) + abs(k2) + abs(k0)
                    if scale == 0 { continue }
                    var roots: [Double]
                    if abs(k2) <= 1e-12 * scale {
                        if abs(k1) <= 1e-12 * scale { continue }
                        roots = [-k0 / k1]
                    } else {
                        let disc = k1 * k1 - 4 * k0 * k2
                        if disc < 0 { continue }
                        let w = disc.squareRoot()
                        roots = [(-k1 - w) / (2 * k2),(-k1 + w) / (2 * k2)]
                    }
                    for v in roots {
                        // `!(v >= … && v <= …)`: NaN is out.
                        if !(v >= -1e-9 && v <= 1 + 1e-9) { continue }
                        let sx = ex + gx * v, sy = ey + gy * v, along = sx * sx + sy * sy
                        if along == 0 { continue }
                        let u = ((hx - fx * v) * sx + (hy - fy * v) * sy) / along
                        if !(u >= -1e-9 && u <= 1 + 1e-9) { continue }
                        let tx = xs[i] + (xs[i + 1] - xs[i]) * u, ty = ys[j] + (ys[j + 1] - ys[j]) * v
                        let away = (tx - qx) * (tx - qx) + (ty - qy) * (ty - qy)
                        if away < best { best = away; found = SIMD2(tx,ty) }
                    }
                }
            }
            return best < .infinity ? found : nil
        }
    }
    /// Math.min/max: NaN wins.
    public static func jsMin(_ a: Double, _ b: Double) -> Double { a.isNaN || b.isNaN ? .nan : Swift.min(a,b) }
    public static func jsMax(_ a: Double, _ b: Double) -> Double { a.isNaN || b.isNaN ? .nan : Swift.max(a,b) }
    /// Bilinear backward offset at (x, y), stored as Float32 as the source's scratch array is.
    public static func sample(_ l: Lattice, _ x: Double, _ y: Double) -> SIMD2<Float> {
        let x0 = l.box[0], y0 = l.box[1], x1 = l.box[2], y1 = l.box[3], last = Double(l.grid - 1)
        let gx = jsMax(0,jsMin(last - 1e-6,((x - x0) / jsMax(1e-6,x1 - x0)) * last))
        let gy = jsMax(0,jsMin(last - 1e-6,((y - y0) / jsMax(1e-6,y1 - y0)) * last))
        guard !gx.isNaN, !gy.isNaN else { return .init(.nan,.nan) }
        let i = Int(floor(gx)), j = Int(floor(gy)), tx = gx - Double(i), ty = gy - Double(j)
        func corner(_ ci: Int, _ cj: Int, _ c: Int) -> Double { l.back[(cj * l.grid + ci) * 2 + c] }
        func at(_ c: Int) -> Float {
            Float(corner(i,j,c) * (1 - tx) * (1 - ty) + corner(i + 1,j,c) * tx * (1 - ty) + corner(i,j + 1,c) * (1 - tx) * ty + corner(i + 1,j + 1,c) * tx * ty)
        }
        return .init(at(0),at(1))
    }
    /// turnKeyformOffset (`:453`): at `amount` of the full turn (−1…1) and `nod` of the full nod. Along either axis it is
    /// that key mixed by its share; in between, the four keys around the pose mix bilinearly, as a 2D deformer mixes
    /// its keyforms, the corner composed or added (composesCorners).
    public static func offset(_ bound: Bound, vertex: Int, amount: Double, nod: Double = 0) -> SIMD2<Double> {
        let key = amount >= 0 ? bound.plus : bound.minus, share = jsMin(1,abs(amount))
        // An index past the key reads undefined in the source: NaN.
        func value(_ k: [Float], _ c: Int) -> Double { let n = vertex * 2 + c; return vertex >= 0 && n < k.count ? Double(k[n]) : .nan }
        var out = SIMD2(value(key,0) * share,value(key,1) * share)
        guard let nodKey = nod >= 0 ? bound.up : bound.down, nod != 0 else { return out }
        let nodShare = jsMin(1,abs(nod)), nx = value(nodKey,0), ny = value(nodKey,1)
        out.x += nx * nodShare; out.y += ny * nodShare
        guard let corners = bound.corners, share != 0 else { return out }
        let corner = amount >= 0 ? (nod >= 0 ? corners.plusUp : corners.plusDown) : nod >= 0 ? corners.minusUp : corners.minusDown
        let both = share * nodShare
        out.x += (value(corner,0) - value(key,0) - nx) * both; out.y += (value(corner,1) - value(key,1) - ny) * both
        return out
    }
    /// unkeyedTurn: the computed head a keyed part still takes: nodding only, or held still when the nod is keyed too.
    public static func unkeyed(_ turn: RigHeadTurn.State, _ bound: Bound) -> RigHeadTurn.State { bound.up != nil ? turn.still : turn.nodOnly }

    /// A keyed accessory's turn: its own key per vertex, and its host's at the anchor (and one pixel across).
    public struct AttachmentTurn: Sendable {
        public let own: Bound, host: Bound?, anchor: SIMD2<Double>
        /// Where it takes its turn from the hair under it (RigLayerAttachment `patch`): those points, whose host's key follows
        /// the anchor's two.
        var patch = [SIMD2<Double>]()
        public fileprivate(set) var amount = Double.nan, nod = Double.nan
    }
    /// The host's key at the anchor as a rigid move: how far the anchor went and how far it turned there.
    public struct HostKeyMove: Codable, Sendable, Equatable { public var x = 0.0, y = 0.0, cosine = 1.0, sine = 0.0 }
    public static func bindAttachment(_ keyforms: Keyforms?, part: Part, rest: [SIMD2<Float>], host: Part?, anchor: SIMD2<Double>) -> AttachmentTurn? { bindAttachment(keyforms,part: part,rest: rest,host: host,anchor: anchor,patch: []) }
    static func bindAttachment(_ keyforms: Keyforms?, part: Part, rest: [SIMD2<Float>], host: Part?, anchor: SIMD2<Double>, patch: [SIMD2<Double>]) -> AttachmentTurn? {
        guard let own = bind(keyforms,part: part,rest: rest) else { return nil }
        let at = [SIMD2(Float(anchor.x),Float(anchor.y)),SIMD2(Float(anchor.x + 1),Float(anchor.y))] + patch.map { SIMD2(Float($0.x),Float($0.y)) }
        return .init(own: own,host: host.flatMap { bind(keyforms,part: $0,rest: at) },anchor: anchor,patch: patch)
    }
    public static func hostKeyMove(_ turn: AttachmentTurn, amount: Double, nod: Double) -> HostKeyMove {
        var out = HostKeyMove()
        guard let host = turn.host else { return out }
        let origin = offset(host,vertex: 0,amount: amount,nod: nod)
        out.x = origin.x; out.y = origin.y
        if !turn.patch.isEmpty {
            // Its turn as the ornament reads it, so that taking it off leaves the ornament its own.
            (out.cosine,out.sine) = RigAttachmentMesh.turn(turn.patch.enumerated().map { i,p in
                let o = offset(host,vertex: i + 2,amount: amount,nod: nod)
                return (p,SIMD2(p.x + o.x,p.y + o.y))
            })
            return out
        }
        let across = offset(host,vertex: 1,amount: amount,nod: nod)
        let dx = 1 + across.x - out.x, dy = across.y - out.y, length = hypot(dx,dy)
        if length > 1e-6 { out.cosine = dx / length; out.sine = dy / length }
        return out
    }
    /// The rotation of the host's key at the anchor (radians), which a keyed accessory's vertices take off.
    public static func hostKeyRoll(_ turn: AttachmentTurn, amount: Double, nod: Double) -> Double {
        let move = hostKeyMove(turn,amount: amount,nod: nod)
        return atan2(move.sine,move.cosine)
    }
    /// undoHostKey: the rigid carry brings the host's key at the anchor; a keyed accessory's own key already
    /// holds where it goes, so it is taken back off once.
    public static func undoHostKey(_ turn: AttachmentTurn, _ move: HostKeyMove, x: Double, y: Double) -> SIMD2<Double> {
        let rx = x - turn.anchor.x - move.x, ry = y - turn.anchor.y - move.y
        return .init(turn.anchor.x + rx * move.cosine + ry * move.sine,turn.anchor.y - rx * move.sine + ry * move.cosine)
    }
    /// deformAttachmentTurn: each vertex by its own key, less the host's at the anchor. False when nothing changed.
    public static func deform(_ turn: inout AttachmentTurn, amount: Double, nod: Double, rest: [SIMD2<Float>], deformed: inout [SIMD2<Float>]) -> Bool {
        if amount == turn.amount && nod == turn.nod { return false }
        turn.amount = amount; turn.nod = nod
        let move = hostKeyMove(turn,amount: amount,nod: nod)
        for i in rest.indices {
            let keyed = offset(turn.own,vertex: i,amount: amount,nod: nod)
            let p = undoHostKey(turn,move,x: Double(rest[i].x) + keyed.x,y: Double(rest[i].y) + keyed.y)
            deformed[i] = .init(Float(p.x),Float(p.y))
        }
        return true
    }
}
