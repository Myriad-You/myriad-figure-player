import Foundation

/// A standing figure's limbs in its turn (figureColumns.ts). The trunk turns as one cylinder (RigTorso); an arm or a leg
/// is not a patch of that cylinder but a column of its own beside or below it. Taken as patches of the trunk, the two
/// legs would be one flattened sheet: the far one squeezed thin where the trunk's surface falls away, the near one
/// stretched; and the sleeves would stay where they hung while the trunk's sides drew in from under them.
///
/// So each limb has its own axis (the middle of its drawing at each height) and its own roundness about it. Its axis
/// goes round the body's as the body turns; about its own axis the limb turns as the body does: what is drawn on its
/// front slides across it, its outline staying a column's. A leg stands on its foot: its axis goes round by all of this
/// at the hips and by none of it at the ground, so the feet stay where they stand and turn there.
public enum RigFigureColumns {
    /// LIMB_DEPTH: a limb stands this far out from its axis at its middle, for its half-width: nearly round.
    static let limbDepth = 0.9
    /// EDGE_EASE: what is drawn on a turning column slides most at its middle and not at all at its edges: the round
    /// depth, eased to nothing there by this power of it.
    static let edgeEase = 3.0
    /// TOE_REACH, TOE_HEIGHT: a shoe's toe reaches this many of its half-widths out in front, over this many of its widths
    /// up from its sole (a boot's shaft above that is the leg's, and stands).
    static let toeReach = 0.9, toeHeight = 1.0
    /// LEG_TOP: a leg's top goes with the trunk's cylinder down to the first share of the way from the hips to the ground,
    /// and is its own column from the second share down; under a skirt, by its hem, no sooner than the third share.
    static let legTop = (0.04, 0.36, 0.1)
    /// ROWS: its width is read in this many rows down its drawing.
    static let rows = 48
    /// START_WIDTH: the limb's own drawing starts at the first row at least this share as wide as its widest.
    static let startWidth = 0.35
    /// DRAWN_ALPHA: a pixel at least this opaque is the limb's drawing.
    static let drawnAlpha: UInt8 = 48
    /// HEM_COVER: a leg is under the trunk's garments down to the first row of it that less than this share of is covered.
    static let hemCover = 0.85
    /// JOINED: two legs are joined where the gap between them is no more than this share of one's width.
    static let joinedGap = 0.03
    /// SAME_DRAWING: a trouser leg's drawing is the seat's own where the seat is over it: pixel for pixel no further from
    /// it than the first, of 255, over at least the second share of what is covered of the leg's first (third) rows.
    static let sameDrawing = (4, 0.7, 3)
    /// LIMB_ROLES: the roles of a standing figure's layers that are limbs.
    static let limbRoles: Set<String> = ["legwear","footwear","handwear"]

    /// A layer of a limb, per vertex of its mesh (FigureColumnBinding).
    public struct Binding: Decodable, Sendable, Equatable {
        /// Where its axis is at the vertex's height, canvas x.
        public let axis: [Float]
        /// How far out from the axis its surface stands there, toward the viewer, pixels.
        public let depth: [Float]
        /// How much of its axis' way round the body it goes: all for an arm, falling to none at the ground for a leg.
        public let round: [Float]
        /// An arm drawn behind the body's clothing, which turns over it on the far side (RigTorso.figureSleeveOffsetX).
        public let whole: Bool
        /// The middle of its drawing, canvas x: which side of the body it is on.
        public let middleX: Double
        /// A leg: each vertex's share of the trunk's cylinder in place of its column (LEG_TOP).
        public let trunk: [Float]?
        /// A shoe: how far out in front of its ankle each vertex is (its toe's reach at the bottom, none at the top), pixels.
        public let reach: [Float]?

        func fits(_ count: Int) -> Bool {
            [axis, depth, round, trunk ?? axis, reach ?? axis].allSatisfy { $0.count == count && $0.allSatisfy(\.isFinite) } && middleX.isFinite
        }
        /// Its vertex's share of the trunk's cylinder (none for what is not a leg).
        func trunkShare(_ vertex: Int) -> Double { trunk.map { vertex < $0.count ? Double($0[vertex]) : 0 } ?? 0 }
    }

    /// A leg's hips and the ground it stands on, and the hem it comes out from under (none: its top shows).
    public struct Ground: Sendable {
        public var hipY, groundY: Double, hemY: Double?
        public init(hipY: Double, groundY: Double, hemY: Double? = nil) { self.hipY = hipY; self.groundY = groundY; self.hemY = hemY }
    }
    public struct Box: Sendable {
        public var x, y, w, h: Double
        public init(x: Double, y: Double, w: Double, h: Double) { self.x = x; self.y = y; self.w = w; self.h = h }
    }
    /// A layer as the hems and the drawing order are read from it: `z` its own order, if it has one, else its index.
    public struct Limb: Sendable {
        public var name, role: String
        public var x, y, w, h: Double
        public var z: Double?
        /// Which layer it is, for its pixels.
        public var id: Int?
        public init(name: String, role: String, x: Double, y: Double, w: Double, h: Double, z: Double? = nil, id: Int? = nil) {
            self.name = name; self.role = role; self.x = x; self.y = y; self.w = w; self.h = h; self.z = z; self.id = id
        }
        var box: Box { .init(x: x,y: y,w: w,h: h) }
    }

    /// bindFigureColumn: reads a limb's column off its drawing: in each row its middle and its half-width, smoothed down
    /// its length (`art`: the layer's pixels over its box; without them, its box). `ground`: for a leg, its hips and the
    /// ground it stands on.
    public static func bind(rest: [SIMD2<Float>], box: Box, art: RigContactRaster?, ground: Ground? = nil, whole: Bool = false, shoe: Bool = false) -> Binding? {
        let count = rest.count, top = box.y, height = box.h
        if count < 1 || !(height > 1) || !(box.w > 1) { return nil }
        var left = [Double](repeating: .infinity,count: rows), right = [Double](repeating: -.infinity,count: rows)
        if let art, art.width > 0, art.height > 0, art.pixels.count >= art.width * art.height * 4 {
            let width = art.width, pixels = art.pixels
            // The run of each pixel row that carries on its neighbour's (the widest, where none does): a strap or a forearm
            // folded back beside the limb is not part of its column.
            func run(_ py: Int, _ keptFrom: Int, _ keptTo: Int) -> (Int, Int) {
                var first = -1, last = -1, most = 0, from = -1
                for px in 0...width {
                    let drawn = px < width && pixels[(py * width + px) * 4 + 3] >= drawnAlpha
                    if drawn && from < 0 { from = px }
                    if !drawn && from >= 0 {
                        // (Its overlap with the run kept counts before its width.)
                        let shared = keptFrom < 0 ? 0 : max(0,min(px,keptTo) - max(from,keptFrom))
                        let worth = shared * width + (px - from)
                        if worth > most { most = worth; first = from; last = px }
                        from = -1
                    }
                }
                return (first, last)
            }
            // Followed down from the first row the limb itself is in, and up from there: a strap drawn above its top
            // (thinner than START_WIDTH of its widest) and on down beside it would be followed in its place.
            var widest = 0.0, widths = [Double](repeating: 0,count: art.height)
            for py in 0..<art.height {
                let (first, last) = run(py,-1,-1)
                widths[py] = Double(last - first); widest = max(widest,widths[py])
            }
            var start = 0
            while start < art.height - 1 && widths[start] < widest * startWidth { start += 1 }
            func keep(_ py: Int, _ first: Int, _ last: Int) {
                let row = min(rows - 1,Int(floor(Double(py) / Double(art.height) * Double(rows))))
                left[row] = min(left[row],box.x + Double(first) / Double(width) * box.w)
                right[row] = max(right[row],box.x + Double(last) / Double(width) * box.w)
            }
            for step in [1, -1] {
                var keptFrom = -1, keptTo = -1, py = start
                while py >= 0 && py < art.height {
                    defer { py += step }
                    let (first, last) = run(py,keptFrom,keptTo)
                    if first < 0 { continue }
                    keptFrom = first; keptTo = last
                    if step > 0 || py != start { keep(py,first,last) }
                }
            }
        }
        // A row with nothing drawn in it takes its neighbours'; a layer that cannot be read, its box.
        for row in 1..<rows where left[row] > right[row] { left[row] = left[row - 1]; right[row] = right[row - 1] }
        for row in stride(from: rows - 2,through: 0,by: -1) where left[row] > right[row] { left[row] = left[row + 1]; right[row] = right[row + 1] }
        if left[0] > right[0] { left = .init(repeating: box.x,count: rows); right = .init(repeating: box.x + box.w,count: rows) }
        var middle = [Double](repeating: 0,count: rows), half = [Double](repeating: 0,count: rows)
        for row in 0..<rows {
            // (Over its neighbours, so a ribbon or a cuff standing out of one row does not kink the axis.)
            var l = 0.0, r = 0.0, n = 0.0
            for k in max(0,row - 2)...min(rows - 1,row + 2) { l += left[k]; r += right[k]; n += 1 }
            middle[row] = (l + r) / (2 * n)
            half[row] = max(1,(r - l) / (2 * n))
        }
        var axis = [Float](repeating: 0,count: count), depth = axis, round = axis
        var reach: [Float]? = shoe ? axis : nil, trunk: [Float]? = ground != nil && !shoe ? axis : nil
        let widest = half.max() ?? 0
        let span = ground.map { max(1,$0.groundY - $0.hipY) } ?? 1
        // (Done a row of its mesh above the hem: the cells from that row to the next would carry it on below.)
        let own = ground.flatMap { g in g.hemY.map { max(legTop.2,min(legTop.1,($0 - height / RigLayerMesh.figureLegRows - g.hipY) / span)) } } ?? legTop.1
        for v in 0..<count {
            let x = Double(rest[v].x), y = Double(rest[v].y)
            // Between the rows' middles, so the axis runs smoothly down the limb.
            let at = max(0,min(Double(rows - 1),(y - top) / height * Double(rows) - 0.5))
            let row = min(rows - 2,Int(floor(at))), t = at - Double(row)
            let mid = middle[row] + (middle[row + 1] - middle[row]) * t
            let radius = half[row] + (half[row + 1] - half[row]) * t
            let across = max(-1,min(1,(x - mid) / radius))
            axis[v] = Float(mid)
            depth[v] = Float(pow((1 - across * across).squareRoot(),edgeEase) * radius * limbDepth)
            round[v] = Float(ground.map { max(0,min(1,($0.groundY - y) / span)) } ?? 1)
            if reach != nil {
                let band = min(height,widest * 2 * toeHeight)
                let down = max(0,min(1,(y - (top + height - band)) / band))
                reach![v] = Float(down * down * (3 - 2 * down) * widest * toeReach)
            }
            if trunk != nil, let ground {
                let below = max(0,min(1,((y - ground.hipY) / span - legTop.0) / (own - legTop.0)))
                trunk![v] = Float(1 - below * below * (3 - 2 * below))
            }
        }
        return .init(axis: axis,depth: depth,round: round,whole: whole,middleX: box.x + box.w / 2,trunk: trunk,reach: reach)
    }

    /// figureColumnOffsetX: how far the turn moves a vertex of a limb across, drawn at `restX`: its axis going round the
    /// body's, what is drawn on it sliding across it, and the whole of it a little wider or narrower for being nearer or
    /// further. (Its own width does not draw in as the trunk's does: a column is as wide from any side.)
    public static func offsetX(_ restX: Double, vertex: Int, column: Binding, profile: RigTorsoProfile, rotation: RigTorso.Rotation, blend: Double) -> Double {
        let axis = Double(column.axis[vertex])
        let out = (axis - profile.centerX) * Double(column.round[vertex])
        return RigTorso.turnedOffsetX(out,z: Double(column.depth[vertex]) + Double(column.reach?[vertex] ?? 0),profile: profile,rotation: rotation,blend: blend)
            + (restX - axis) * (RigTorso.turnedScale(out,profile: profile,rotation: rotation) - 1) * blend
    }

    /// Where a leg comes out from under the trunk's garments (legHem): `seat` for a trouser leg under its seat.
    enum Hem: Equatable { case seat, at(y: Double, joined: Bool) }

    /// legHem: the hem a leg comes out from under, canvas y: down to it the garments of the trunk drawn in front of the leg
    /// (a skirt, shorts, a coat's tails, a long top) cover it. Read down the leg's own drawing row by row, so a hem cut on a
    /// slant, slit or scalloped is found where it is on this leg. None for a leg whose top shows. `seat` for a trouser leg
    /// under its seat: the seat was cut out of the leg's drawing, the same pixels. `joined`: just below that hem the leg is
    /// not clear of the other one (thighs together; or trousers, still their seat there).
    static func legHem(_ leg: Limb, layers: [Limb], art: (Limb) -> RigContactRaster?) -> Hem? {
        guard let own = art(leg), own.width > 0, own.height > 0, leg.w > 1, leg.h > 1 else { return nil }
        func valid(_ p: RigContactRaster?) -> RigContactRaster? { p.flatMap { $0.width > 0 && $0.height > 0 && $0.pixels.count >= $0.width * $0.height * 4 ? $0 : nil } }
        guard own.pixels.count >= own.width * own.height * 4 else { return nil }
        let over = layers.filter { ($0.role == "bottomwear" || $0.role == "topwear") && !RigLayerSemantics.isLiningPiece($0.name) && $0.w > 1 && $0.h > 1 && order($0,in: layers) > order(leg,in: layers) }
            .compactMap { layer in valid(art(layer)).map { (layer: layer, pixels: $0) } }
        if over.isEmpty { return nil }
        var hemRow = -1, same = 0, covered = 0, rowsRead = 0
        for row in 0..<rows {
            let py = min(own.height - 1,Int(floor((Double(row) + 0.5) / Double(rows) * Double(own.height))))
            let y = leg.y + (Double(py) + 0.5) / Double(own.height) * leg.h
            var drawn = 0, under = 0, alike = 0
            for px in 0..<own.width {
                let at = (py * own.width + px) * 4
                if own.pixels[at + 3] < drawnAlpha { continue }
                drawn += 1
                let x = leg.x + (Double(px) + 0.5) / Double(own.width) * leg.w
                // (Whichever of them is nearest the leg's own pixel there: a seat is the leg's drawing under a shirt's hem too.)
                var differs = Int.max
                for (layer, pixels) in over {
                    let fx = floor((x - layer.x) / layer.w * Double(pixels.width)), fy = floor((y - layer.y) / layer.h * Double(pixels.height))
                    if fx < 0 || fy < 0 || fx >= Double(pixels.width) || fy >= Double(pixels.height) { continue }
                    let q = (Int(fy) * pixels.width + Int(fx)) * 4, cloth = pixels.pixels
                    if cloth[q + 3] < drawnAlpha { continue }
                    differs = min(differs,max(abs(Int(cloth[q]) - Int(own.pixels[at])),abs(Int(cloth[q + 1]) - Int(own.pixels[at + 1])),abs(Int(cloth[q + 2]) - Int(own.pixels[at + 2]))))
                }
                if differs == Int.max { continue }
                under += 1
                if differs <= sameDrawing.0 { alike += 1 }
            }
            if drawn == 0 { continue }
            if Double(under) < Double(drawn) * hemCover { break }
            hemRow = row
            if rowsRead < sameDrawing.2 { rowsRead += 1; covered += under; same += alike }
        }
        if hemRow < 0 { return nil }
        if Double(same) >= Double(covered) * sameDrawing.1 { return .seat }
        // Whether what shows below the hem stands clear of the other leg there.
        func extent(_ layer: Limb, _ pixels: RigContactRaster, _ y: Double) -> (Double, Double)? {
            let fy = floor((y - layer.y) / layer.h * Double(pixels.height))
            if fy < 0 || fy >= Double(pixels.height) { return nil }
            let py = Int(fy)
            var first = -1, last = -1
            for px in 0..<pixels.width where pixels.pixels[(py * pixels.width + px) * 4 + 3] >= drawnAlpha {
                if first < 0 { first = px }
                last = px + 1
            }
            return first < 0 ? nil : (layer.x + Double(first) / Double(pixels.width) * layer.w, layer.x + Double(last) / Double(pixels.width) * layer.w)
        }
        let others = layers.filter { $0.role == "legwear" && $0.name != leg.name && !RigLayerSemantics.isLiningPiece($0.name) && $0.w > 1 && $0.h > 1 }.map { (layer: $0, pixels: valid(art($0))) }
        var joined = false
        if hemRow + 1 <= min(rows - 1,hemRow + 2) {
            for row in (hemRow + 1)...min(rows - 1,hemRow + 2) {
                let y = leg.y + (Double(row) + 0.5) / Double(rows) * leg.h
                guard let mine = extent(leg,own,y) else { continue }
                for (layer, pixels) in others {
                    if let pixels, let its = extent(layer,pixels,y), max(its.0 - mine.1,mine.0 - its.1) <= (mine.1 - mine.0) * joinedGap { joined = true }
                }
            }
        }
        return .at(y: leg.y + Double(hemRow + 1) / Double(rows) * leg.h,joined: joined)
    }

    /// pairHem: the hem a leg hands its top over by (legHem), settled for the pair of legs as one: trouser legs hand over
    /// slowly, both of them, or the seam between them is sheared where one does and the other does not. Trousers are legs
    /// any of which is under its own seat, or joined to the other where it comes out from under a hem too high for the
    /// handing over to be done under it; and a leg joined to one whose top shows does as that one does.
    static func pairHem(_ leg: Limb, layers: [Limb], art: (Limb) -> RigContactRaster?, ground: RigBodyTurnKeyforms.StandingLeg) -> Double? {
        guard let own = legHem(leg,layers: layers,art: art), case let .at(ownY, ownJoined) = own else { return nil }
        let span = max(1,ground.groundY - ground.hipY)
        func trousers(_ hem: Hem?, _ of: Limb) -> Bool {
            switch hem {
            case .seat: return true
            case let .at(y, joined): return joined && (y - of.h / RigLayerMesh.figureLegRows - ground.hipY) / span < legTop.2
            case nil: return false
            }
        }
        if trousers(own,leg) { return nil }
        for other in layers {
            if other.role != "legwear" || other.name == leg.name || RigLayerSemantics.isLiningPiece(other.name) || !(other.w > 1 && other.h > 1) { continue }
            let its = legHem(other,layers: layers,art: art)
            // (Joined to a leg whose top shows, which hands over slowly, this one does as it does.)
            if trousers(its,other) || (its == nil && ownJoined) { return nil }
        }
        return ownY
    }

    /// bindLimbColumn: a standing figure's layer as a limb's column, for the vertices in `rest` (its own mesh, or an anchor
    /// on it for what rides it); nil for what is not a limb. `art` reads a layer's pixels (this one's with nil): asked for
    /// a limb only.
    public static func bindLimb(rest: [SIMD2<Float>], source: Limb, layers: [Limb], art: (Limb?) -> RigContactRaster?, ground: RigBodyTurnKeyforms.StandingLeg?) -> Binding? {
        guard limbRoles.contains(source.role) else { return nil }
        let arm = source.role == "handwear"
        let hemY = source.role == "legwear" ? ground.flatMap { pairHem(source,layers: layers,art: { art($0) },ground: $0) } : nil
        return bind(rest: rest,box: source.box,art: art(nil),ground: arm ? nil : ground.map { .init(hipY: $0.hipY,groundY: $0.groundY,hemY: hemY) },
                    whole: arm && drawnBehind(layers,source: source,role: "topwear"),shoe: source.role == "footwear")
    }

    /// drawnBehind: whether a layer is drawn behind every layer of `role` (none: not). Not counting a garment's lining
    /// pieces, which are put behind everything and say nothing of where the garment itself is drawn.
    public static func drawnBehind(_ layers: [Limb], source: Limb, role: String) -> Bool {
        let over = layers.filter { $0.role == role && !RigLayerSemantics.isLiningPiece($0.name) }
        let at = order(source,in: layers)
        return !over.isEmpty && over.allSatisfy { order($0,in: layers) > at }
    }

    /// A layer's drawing order: its `z`, else its index among the layers (by name; −1 for none).
    static func order(_ layer: Limb, in layers: [Limb]) -> Double {
        layer.z ?? Double(layers.firstIndex { $0.name == layer.name } ?? -1)
    }
}
