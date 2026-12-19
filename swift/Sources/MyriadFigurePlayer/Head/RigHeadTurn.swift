import Foundation

/// headTurn.ts: the computed head ball. Points on the face turn in depth and are seen in perspective;
/// features ride the skin as one piece; the top of the neck follows the chin.
public enum RigHeadTurn {
    /// Full angleX, radians, for a rig with turn keys: about 30°, the range of a 2D model's head-turn parameter
    /// the keys were fitted to (headTurn.ts HEAD_TURN_RADIANS, 74ddf755f).
    public static let turnRadians = 0.52, nodRadians = 0.2
    /// Without turn keys the whole turn is worked out from the front drawing: 11°, where the face
    /// middle moves as far as the old outline slide did at 15° (PLAIN_HEAD_TURN_RADIANS, b19c0ef44).
    public static let plainTurnRadians = 11 * Double.pi / 180
    /// The full turn of a rig, by whether its turn is keyed (headTurnRadians).
    public static func turnRadians(keyed: Bool) -> Double { keyed ? turnRadians : plainTurnRadians }
    static let sphere = 1.25, faceDepth = 1.15, chinDepth = 0.5, mouthAt = 0.77, hingeWidth = 0.9
    static let rimFade = 0.35, earDepth = 0.6, hairGap = 0.05, nearPinFrom = -0.4, crownSpan = 0.8
    static let nodSlide = 0.17, nodHairScale = 1.12, nodPeak = -0.3, nodNearRim = 1.1
    static let featureScaleMin = 0.86, featureScaleMax = 1.08, featureTurnMin = 0.45, featureTurnMax = 1.08
    static let belowChinFade = 0.4, viewDistance = 8.0
    static let sliceRound = 0.8, sliceEdgeSlope = 2.0
    static let roundEnd = sqrt(1 - sliceRound * sliceRound), roundSlope = -sliceRound / roundEnd
    public static let ease = (-sliceEdgeSlope - roundSlope) / (2 * (1 - sliceRound))
    static func featureLift(kind: String) -> Double { kind == "nose" ? 0.24 : kind == "brow" ? 0.03 : 0 }
    public struct Silhouette: Codable, Equatable, Sendable {
        public let top: Double, centerX, halfWidth: [Float]
        public let widestY, chinY, crownY, radius, centerAtWidest, hingeY, mouthY: Double
        public init?(layer: RigLayerBounds, image: RigContactRaster?) {
            guard let image, image.width >= 4, image.height >= 8, image.valid,
                  [layer.x,layer.y,layer.w,layer.h].allSatisfy(\.isFinite), layer.w > 0, layer.h > 0,
                  layer.h <= 32768 else { return nil }
            let scaleX = layer.w / Double(image.width), scaleY = layer.h / Double(image.height)
            let top = ceil(layer.y), rows = max(1,Int(floor(layer.y + layer.h) - top))
            var left = [Float](repeating: .nan,count: rows), right = left
            for row in 0..<rows {
                let y = min(image.height - 1,max(0,Int(floor((top + Double(row) + 0.5 - layer.y) / scaleY))))
                var first = -1, last = -1
                for x in 0..<image.width where image.pixels[(y * image.width + x) * 4 + 3] >= 128 {
                    if first < 0 { first = x }; last = x
                }
                if first < 0 { continue }
                left[row] = Float(layer.x + Double(first) * scaleX)
                right[row] = Float(layer.x + Double(last + 1) * scaleX)
            }
            var firstRow = 0, lastRow = rows - 1
            while firstRow < rows && left[firstRow].isNaN { firstRow += 1 }
            while lastRow > firstRow && left[lastRow].isNaN { lastRow -= 1 }
            let count = lastRow - firstRow + 1
            guard count >= 8 else { return nil }
            var centers = [Float](repeating: 0,count: count), widths = centers
            for row in 0..<count {
                let index = firstRow + row
                if left[index].isNaN { left[index] = left[index - 1]; right[index] = right[index - 1] }
                centers[row] = Float((Double(left[index]) + Double(right[index])) / 2)
                widths[row] = Float((Double(right[index]) - Double(left[index])) / 2)
            }
            let window = max(1,Int(floor(Double(count) * 0.05 + 0.5)))
            let centerX = Self.smooth(centers,window: window), halfWidth = Self.smooth(widths,window: window)
            var widest = 0
            for row in 1..<Int(floor(Double(count) * 0.75 + 0.5)) where halfWidth[row] > halfWidth[widest] { widest = row }
            let radius = Double(halfWidth[widest])
            guard radius > 2 else { return nil }
            var hinge = widest
            while hinge < count - 1 && Double(halfWidth[hinge]) >= radius * RigHeadTurn.hingeWidth { hinge += 1 }
            let topY = top + Double(firstRow), widestY = topY + Double(widest), chinY = topY + Double(count - 1)
            self.top = topY; self.centerX = centerX; self.halfWidth = halfWidth
            self.widestY = widestY; self.chinY = chinY
            crownY = min(topY,widestY - radius * 1.25); self.radius = radius; centerAtWidest = Double(centerX[widest])
            hingeY = topY + Double(hinge); mouthY = widestY + (chinY - widestY) * RigHeadTurn.mouthAt
        }
        public var valid: Bool {
            centerX.count >= 8 && centerX.count == halfWidth.count && centerX.count <= 32768 &&
            centerX.allSatisfy(\.isFinite) && halfWidth.allSatisfy({ $0.isFinite && $0 > 0 }) &&
            [top,widestY,chinY,crownY,radius,centerAtWidest,hingeY,mouthY].allSatisfy(\.isFinite) && radius > 2 && chinY >= widestY && widestY >= crownY
        }
        private static func smooth(_ values: [Float], window: Int) -> [Float] {
            values.indices.map { index in
                var total = 0.0, count = 0
                for at in max(0,index - window)...min(values.count - 1,index + window) { total += Double(values[at]); count += 1 }
                return Float(total / Double(count))
            }
        }
        public func row(at y: Double) -> Row {
            if y <= widestY {
                let t = (widestY - y) / max(1,widestY - crownY)
                return .init(centerX: centerAtWidest,halfWidth: radius * sqrt(max(0.04,1 - t * t)),weight: 1)
            }
            let last = halfWidth.count - 1, row = min(Double(last),max(0,y - top)), index = Int(floor(row)), next = min(last,index + 1), t = row - Double(index)
            return .init(centerX: Double(centerX[index]) + (Double(centerX[next]) - Double(centerX[index])) * t,
                         halfWidth: max(radius * 0.15,Double(halfWidth[index]) + (Double(halfWidth[next]) - Double(halfWidth[index])) * t),
                         weight: y > chinY ? 1 - RigShell.smooth((y - chinY) / (max(1,chinY - crownY) * RigHeadTurn.belowChinFade)) : 1)
        }
        /// How far forward the face's front stands at row y: round to the crown, falling back below the mouth.
        func frontShare(_ y: Double) -> Double {
            if y < widestY {
                let up = (widestY - y) / max(1,widestY - crownY)
                return sqrt(max(0,1 - up * up))
            }
            return 1 - (1 - RigHeadTurn.chinDepth) * RigShell.smooth((y - mouthY) / max(1,chinY - mouthY))
        }
        /// How far forward the drawn outline stands: none down to the hinge, the chin's at the chin.
        func rimShare(_ y: Double) -> Double { frontShare(y) * RigShell.smooth((y - hingeY) / max(1,chinY - hingeY)) }
        /// The skin's slice: above the widest row, the skull's full width.
        func skinSlice(_ y: Double) -> Row {
            let row = row(at: y)
            return y < widestY ? .init(centerX: centerAtWidest,halfWidth: radius,weight: row.weight) : row
        }
        func ballDepth(_ x: Double) -> Double {
            let r = radius * RigHeadTurn.sphere, across = (x - centerAtWidest) / r
            return r * sqrt(max(0,1 - across * across))
        }
    }
    public struct Row: Codable, Equatable, Sendable { public let centerX, halfWidth, weight: Double }
    public struct Feature: Codable, Hashable, Sendable {
        public let identity: String
        /// eye, brow, mouth or nose.
        public let kind: String
        public let centerX, centerY, halfWidth, halfHeight: Double
        public init(identity: String = "", kind: String? = nil, centerX: Double, centerY: Double, halfWidth: Double, halfHeight: Double) {
            self.identity = identity; self.kind = kind ?? Self.kind(of: identity)
            self.centerX = centerX; self.centerY = centerY; self.halfWidth = halfWidth; self.halfHeight = halfHeight
        }
        private enum CodingKeys: String, CodingKey { case identity, kind, centerX, centerY, halfWidth, halfHeight }
        public init(from decoder: Decoder) throws {
            let c = try decoder.container(keyedBy: CodingKeys.self)
            identity = try c.decodeIfPresent(String.self,forKey: .identity) ?? ""
            kind = try c.decodeIfPresent(String.self,forKey: .kind) ?? Self.kind(of: identity)
            centerX = try c.decode(Double.self,forKey: .centerX); centerY = try c.decode(Double.self,forKey: .centerY)
            halfWidth = try c.decode(Double.self,forKey: .halfWidth); halfHeight = try c.decode(Double.self,forKey: .halfHeight)
        }
        private static func kind(of identity: String) -> String { String(identity.split(separator: ":",omittingEmptySubsequences: false).first ?? "") }
        public var valid: Bool { [centerX,centerY,halfWidth,halfHeight].allSatisfy(\.isFinite) && halfWidth >= 1 && halfHeight >= 1 }
    }
    public struct Request: Codable, Sendable {
        public let feature: Feature, depth: Double, facialSurface: Bool
        public init(feature: Feature, depth: Double, facialSurface: Bool) { self.feature = feature; self.depth = depth; self.facialSurface = facialSurface }
    }
    public struct Move: Codable, Equatable, Sendable { public let x, y, scaleX, scaleY: Double }
    /// edgeOnRows: one turn version's edge-on points by whole canvas row. The first row asked
    /// fills the entry. Every update replaces the box, so copies never share a version's rows.
    private final class EdgeRows: @unchecked Sendable {
        private let lock = NSLock(); private var rows = [Int:Double]()
        public func value(_ key: Int, _ compute: () -> Double) -> Double {
            lock.lock(); defer { lock.unlock() }
            if let known = rows[key] { return known }
            let value = compute(); rows[key] = value; return value
        }
    }
    /// A value owner makes scene-copy transactions independent. A snapshot precomputes all
    /// production feature/lift pairs once per version; the vertex loop only reads it.
    public struct State: Codable, Sendable {
        public let silhouette: Silhouette?
        public private(set) var active = false, cosine = 1.0, sine = 0.0, nodSlide = 0.0, nodSine = 0.0, version = 0
        /// Shares of the full turn and of the full nod (raised positive), −1…1, for keyed parts (turnKeyforms).
        public private(set) var amount = 0.0, nodAmount = 0.0
        /// The full turn, radians (turnRadians(keyed:)).
        public let radians: Double
        private var nodActive = false
        /// The nod-only and still heads of this version, made once per update for keyed parts.
        private final class Unkeyed: Sendable {
            let nodOnly, still: State
            init(nodOnly: State, still: State) { self.nodOnly = nodOnly; self.still = still }
        }
        private var unkeyed: Unkeyed? = nil
        private let requests: [Request]
        private struct Key: Hashable, Sendable { let feature: Feature, lift: Double }
        private struct CachedMove: Sendable { let version: Int, lift: Double, move: Move }
        private var moves: [Key:CachedMove] = [:]
        private var edges = EdgeRows()
        public var precomputedMovesCount: Int { moves.count }
        public init(silhouette: Silhouette?, radians: Double = RigHeadTurn.turnRadians, requests: [Request] = []) {
            self.silhouette = silhouette?.valid == true ? silhouette : nil; self.radians = radians.isFinite ? radians : RigHeadTurn.turnRadians; self.requests = requests
        }
        /// The same head nodding only, for parts whose turn is keyed.
        public var nodOnly: State { unkeyed?.nodOnly ?? makeNodOnly() }
        /// The same head held still, for parts whose turn and nod are both keyed: never updated, as in the source.
        public var still: State { unkeyed?.still ?? State(silhouette: silhouette,radians: radians) }
        private func makeNodOnly() -> State {
            var still = State(silhouette: silhouette,radians: radians)
            still.active = nodActive; still.nodSlide = nodSlide; still.nodSine = nodSine; still.version = version
            return still
        }
        private enum CodingKeys: String, CodingKey { case silhouette, active, cosine, sine, nodSlide, nodSine, version, amount, radians, nodAmount, requests }
        public init(from decoder: Decoder) throws {
            let c = try decoder.container(keyedBy: CodingKeys.self)
            let silhouette = try c.decodeIfPresent(Silhouette.self,forKey: .silhouette)
            self.silhouette = silhouette?.valid == true ? silhouette : nil
            active = try c.decode(Bool.self,forKey: .active); cosine = try c.decode(Double.self,forKey: .cosine); sine = try c.decode(Double.self,forKey: .sine)
            nodSlide = try c.decode(Double.self,forKey: .nodSlide); nodSine = try c.decode(Double.self,forKey: .nodSine); version = try c.decode(Int.self,forKey: .version)
            amount = try c.decodeIfPresent(Double.self,forKey: .amount) ?? 0; radians = try c.decodeIfPresent(Double.self,forKey: .radians) ?? RigHeadTurn.turnRadians; nodAmount = try c.decodeIfPresent(Double.self,forKey: .nodAmount) ?? 0; nodActive = nodSlide != 0
            requests = try c.decodeIfPresent([Request].self,forKey: .requests) ?? []
            guard [cosine,sine,nodSlide,nodSine,amount,radians,nodAmount].allSatisfy(\.isFinite), version >= 0, requests.allSatisfy({ $0.feature.valid && $0.depth.isFinite }) else { throw FigureError.invalid(String(localized: "rigAsset.error.headTurnFrame", defaultValue: "头部转动帧无效")) }
        }
        /// `angleX` turns toward +x; `angleY` raises the face.
        public mutating func update(angleX: Double, angleY: Double, profile: RigShellProfile? = nil, shellActivation: Double = 1) {
            let x = silhouette != nil && angleX.isFinite ? RigShell.clamp(angleX,-1,1) : 0
            let y = silhouette != nil && angleY.isFinite ? RigShell.clamp(angleY,-1,1) : 0
            active = x != 0 || y != 0; cosine = cos(x * radians); sine = sin(x * radians)
            nodSlide = y * RigHeadTurn.nodSlide; nodSine = sin(y * RigHeadTurn.nodRadians); amount = x; nodAmount = y; nodActive = y != 0; version &+= 1
            moves.removeAll(keepingCapacity: true); edges = EdgeRows()
            unkeyed = .init(nodOnly: makeNodOnly(),still: State(silhouette: silhouette,radians: radians))
            guard let profile, silhouette != nil else { return }
            for request in requests {
                let shared = request.facialSurface && profile.enabled && profile.blend > 0 && profile.faceProfile.enabled
                let depth = shared ? request.depth + (1 - request.depth) * shellActivation : request.depth
                let lift = RigShell.featureLift(request.feature,profile: profile,depth: depth), key = Key(feature: request.feature,lift: lift)
                if moves[key] == nil { moves[key] = .init(version: version,lift: lift,move: Self.computeMove(self,feature: request.feature,lift: lift)) }
            }
        }
        public func featureMove(_ feature: Feature, lift: Double) -> Move {
            if let cached = moves[.init(feature: feature,lift: lift)], cached.version == version, cached.lift == lift { return cached.move }
            // Unregistered features are useful to the source-kernel API; scene bindings register
            // every production feature and its depth before the first primary frame.
            return Self.computeMove(self,feature: feature,lift: lift)
        }
        /// moveHeadFeature: the middle goes where the face under it goes, standing off by the feature's
        /// own height, and the feature narrows as that face does (the far eye to about half).
        public func move(_ point: SIMD2<Double>, feature: Feature, lift: Double) -> SIMD2<Double> {
            guard active, silhouette != nil else { return point }
            let move = featureMove(feature,lift: lift)
            return point + SIMD2(move.x + (point.x - feature.centerX) * (move.scaleX - 1),move.y + (point.y - feature.centerY) * (move.scaleY - 1))
        }
        private static func computeMove(_ turn: Self, feature f: Feature, lift: Double) -> Move {
            guard turn.active, let silhouette = turn.silhouette else { return .init(x: 0,y: 0,scaleX: 1,scaleY: 1) }
            let center = RigHeadTurn.offset(turn,point: SIMD2(f.centerX,f.centerY),surface: .skin,lift: lift,crown: 0)
            let left = RigHeadTurn.offset(turn,point: SIMD2(f.centerX - f.halfWidth,f.centerY),surface: .skin,lift: lift,crown: 0)
            let right = RigHeadTurn.offset(turn,point: SIMD2(f.centerX + f.halfWidth,f.centerY),surface: .skin,lift: lift,crown: 0)
            let scaleX = RigShell.clamp(1 + (right.x - left.x) / (2 * f.halfWidth),RigHeadTurn.featureTurnMin,RigHeadTurn.featureTurnMax)
            let top = RigHeadTurn.offset(turn,point: SIMD2(f.centerX,f.centerY - f.halfHeight),surface: .skin,lift: lift,crown: 0)
            let bottom = RigHeadTurn.offset(turn,point: SIMD2(f.centerX,f.centerY + f.halfHeight),surface: .skin,lift: lift,crown: 0)
            let scaleY = RigShell.clamp(1 + (bottom.y - top.y) / (2 * f.halfHeight),RigHeadTurn.featureScaleMin,RigHeadTurn.featureScaleMax)
            let standOff = RigHeadTurn.featureLift(kind: f.kind) * silhouette.radius * turn.sine * silhouette.row(at: f.centerY).weight
            return .init(x: center.x + standOff,y: center.y,scaleX: scaleX,scaleY: scaleY)
        }
        fileprivate func edgeOn(_ y: Double, compute: () -> Double) -> Double {
            edges.value(y.isFinite ? RigHeadTurn.jsRound(y) : .min,compute)
        }
    }
    /// `side`: the side of the head, where the ears are, behind the cheek.
    public enum Surface: String, Codable, Sendable { case skin, side, frontHair = "front-hair", backHair = "back-hair" }
    /// A nod's slide across a column (−1 near rim … 1 far rim), as a share of its peak.
    public static func nodSlideShape(_ v: Double) -> Double {
        if v >= 1 { return 0 }; if v <= -1 { return nodNearRim }
        if v >= nodPeak { return 1 - pow((v - nodPeak) / (1 - nodPeak),1.5) }
        return 1 - (1 - nodNearRim) * pow((nodPeak - v) / (1 + nodPeak),1.5)
    }
    private static func nodAt(_ amount: Double, _ v: Double) -> Double { amount == 0 ? 0 : amount * nodSlideShape(amount > 0 ? v : -v) }
    /// Math.round: half rounds toward +∞.
    public static func jsRound(_ x: Double) -> Int { let r = x.rounded(.down); return Int(x - r >= 0.5 ? r + 1 : r) }
    /// Where a point of depth z (pixels ahead of the ball's middle) at x lands across.
    private static func turned(_ t: State, _ s: Silhouette, _ x: Double, _ z: Double) -> Double { x + (x - s.centerAtWidest) * (t.cosine - 1) + z * t.sine }
    /// How much a point grows as the turn brings it nearer (below 1: further).
    private static func nearer(_ t: State, _ s: Silhouette, _ x: Double, _ z: Double) -> Double {
        let forward = -(x - s.centerAtWidest) * t.sine + z * (t.cosine - 1), distance = viewDistance * s.radius
        return distance / max(distance * 0.5,distance - forward)
    }
    /// The face's slice, front 1: round over the face, easing to a finite slope at the outline.
    private static func slice(_ u: Double) -> Double {
        let a = min(1,abs(u))
        if a <= sliceRound { return sqrt(1 - a * a) }
        let t = a - sliceRound
        return roundEnd + roundSlope * t + ease * t * t
    }
    private static func skinDepth(_ front: Double, _ rim: Double, _ depth: Double, _ u: Double, _ side: Double) -> Double {
        let onFace = depth * (rim + (front - rim) * slice(u))
        if abs(u) <= 1 { return onFace }
        return onFace + (side - onFace) * RigShell.smooth((abs(u) - 1) / rimFade)
    }
    /// Where the skin at u across a slice lands, in perspective, and its scale.
    private static func skinLanding(_ t: State, _ s: Silhouette, _ centerX: Double, _ halfWidth: Double, _ front: Double, _ rim: Double, _ u: Double) -> (x: Double, scale: Double) {
        let at = centerX + u * halfWidth, z = skinDepth(front,rim,faceDepth * s.radius,u,earDepth * s.ballDepth(at)), scale = nearer(t,s,at,z)
        return (s.centerAtWidest + (turned(t,s,at,z) - s.centerAtWidest) * scale,scale)
    }
    /// Where the skin at x, row y, lands; what would turn past the far outline stays on it.
    private static func skinTurned(_ t: State, _ s: Silhouette, _ x: Double, _ y: Double) -> (x: Double, scale: Double) {
        let slice = s.skinSlice(y), centerX = slice.centerX, halfWidth = max(1,slice.halfWidth)
        let front = s.frontShare(y), rim = s.rimShare(y), side = t.sine >= 0 ? 1.0 : -1
        var u = (x - centerX) / halfWidth
        if side * u > 0 && side * u <= 1 {
            let edgeOn = t.edgeOn(y) { edgeOnAt(t,s,centerX,halfWidth,front,rim) }
            if side * u > edgeOn { u = side * edgeOn }
        }
        return skinLanding(t,s,centerX,halfWidth,front,rim,u)
    }
    /// Golden-section search for where the slice's landing stops moving further across (0…1).
    private static func edgeOnAt(_ t: State, _ s: Silhouette, _ centerX: Double, _ halfWidth: Double, _ front: Double, _ rim: Double) -> Double {
        let side = t.sine >= 0 ? 1.0 : -1
        func landing(_ v: Double) -> Double { side * skinLanding(t,s,centerX,halfWidth,front,rim,side * v).x }
        var a = 0.0, b = 1.0
        let r = (sqrt(5.0) - 1) / 2
        var c = b - r * (b - a), d = a + r * (b - a)
        for _ in 0..<24 {
            if landing(c) > landing(d) { b = d } else { a = c }
            c = b - r * (b - a); d = a + r * (b - a)
        }
        return landing(1) >= landing((a + b) / 2) ? 1 : (a + b) / 2
    }
    /// Hair on the ball, a little off it: past the far outline it stays on it; on the near side it is pinned to the outline.
    private static func hairTurned(_ t: State, _ s: Silhouette, _ x: Double, _ y: Double) -> (x: Double, scale: Double) {
        let axisX = s.centerAtWidest, radius = s.radius * sphere, depth = radius * s.frontShare(y), gap = hairGap * s.radius
        let side = t.sine >= 0 ? 1.0 : -1
        func at(_ m: Double) -> Double {
            let u = max(-1,min(1,m))
            return side * (turned(t,s,axisX + side * m * radius,depth * sqrt(1 - u * u) + gap) - axisX)
        }
        let m = side * (x - axisX) / radius, a = depth * abs(t.sine) / radius, ratio = t.cosine / a
        let edgeOn = a > 1e-6 ? ratio / sqrt(1 + ratio * ratio) : 1
        let landed: Double
        if m > edgeOn { landed = at(edgeOn) + max(0,m - 1) * radius }
        else if m < nearPinFrom {
            if m >= -1 {
                let pin = RigShell.smooth((nearPinFrom - m) / (nearPinFrom + 1))
                landed = at(m) + (-radius - at(-1)) * pin
            } else { landed = -radius + (m + 1) * radius }
        } else { landed = at(m) }
        let u = max(-1,min(1,m)), scale = nearer(t,s,x,depth * sqrt(1 - u * u) + gap)
        return (axisX + side * landed * scale,scale)
    }
    /// Across as it turns, and up or down as it comes nearer or goes further, weighted below the chin.
    private static func turnAcross(_ t: State, _ s: Silhouette, _ surface: Surface, _ x: Double, _ y: Double) -> SIMD2<Double> {
        let weight = s.row(at: y).weight
        guard weight > 0 else { return .zero }
        let share = surface == .backHair ? RigShell.smooth((s.widestY - y) / (crownSpan * s.radius)) : 1
        let landed: (x: Double, scale: Double)
        switch surface {
        case .skin: landed = skinTurned(t,s,x,y)
        case .side:
            let z = earDepth * s.ballDepth(x), scale = nearer(t,s,x,z)
            landed = (s.centerAtWidest + (turned(t,s,x,z) - s.centerAtWidest) * scale,scale)
        case .frontHair, .backHair: landed = hairTurned(t,s,x,y)
        }
        let middleY = (s.crownY + s.chinY) / 2
        return SIMD2((landed.x - x) * weight * share,(y - middleY) * (landed.scale - 1) * weight * share)
    }
    /// headTurnOffset: `lift` is the nod's stand-off; `crown` is the visible top of a back-hair drawing, for the nod.
    public static func offset(_ turn: State, point: SIMD2<Double>, surface: Surface, lift: Double, crown: Double) -> SIMD2<Double> {
        guard turn.active, let s = turn.silhouette else { return .zero }
        let weight = s.row(at: point.y).weight
        guard weight > 0 else { return .zero }
        var dx = 0.0, perspectiveY = 0.0
        if turn.sine != 0 { let move = turnAcross(turn,s,surface,point.x,point.y); dx = move.x; perspectiveY = move.y }
        let scale = surface == .skin ? 1.0 : nodHairScale
        let halfHeight = (s.chinY - s.crownY) / 2 * scale, middleY = (s.chinY + s.crownY) / 2
        let across = (point.x - s.centerAtWidest) / (s.radius * scale), column = halfHeight * sqrt(max(0.04,1 - across * across)), v = (middleY - point.y) / column
        var dy = -(column * nodAt(turn.nodSlide,v) + lift * turn.nodSine * sqrt(max(0,1 - v * v)))
        if surface == .backHair {
            let rearY = -column * nodAt(-turn.nodSlide,v)
            dy = rearY + (dy - rearY) * crown
        }
        return SIMD2(dx,dy * weight + perspectiveY)
    }
    /// headTurnNeckMove: the top of the neck goes as the skin at the chin's row does; the caller fades it down the neck.
    public static func neckMove(_ turn: State, x: Double, y: Double) -> SIMD2<Double> {
        guard turn.active, let s = turn.silhouette else { return .zero }
        return offset(turn,point: SIMD2(x,min(y,s.chinY)),surface: .skin,lift: 0,crown: 0)
    }
    public static func featureKey(group: String, role: String, side: String?) -> String? {
        guard group == "head" else { return nil }
        let side = side.flatMap { $0.isEmpty ? nil : $0 }
        if role == "nose" { return "nose" }
        if role == "eyebrow" { return side.map { "brow:" + $0 } ?? "brow" }
        if let side, ["eye","iris","irides","lovestruck-heart"].contains(where: role.contains) { return "eye:" + side }
        if (role.contains("mouth") || role.contains("drool")) && !role.contains("shadow") { return "mouth" }
        return nil
    }
    public struct Layer: Codable, Sendable { public let group, role: String; public let side: String?; public let x, y, w, h: Double }
    public static func features(layers: [RigPlaybackDocument.Layer]) -> [Int:Feature] {
        features(layers: layers.map { Layer(group: $0.group,role: $0.role,side: $0.side,x: $0.x,y: $0.y,w: $0.w,h: $0.h) })
    }
    public static func features(layers: [Layer]) -> [Int:Feature] {
        var members = [String:[Int]](), keys = [String]()
        for (index,layer) in layers.enumerated() {
            guard let key = featureKey(group: layer.group,role: layer.role,side: layer.side), layer.w > 0, layer.h > 0 else { continue }
            if members[key] == nil { keys.append(key) }; members[key,default: []].append(index)
        }
        let everyday: [String:Set<String>] = ["eye":["eyewhite","irides","eyelash","eye-close"],"brow":["eyebrow"],"mouth":["mouth","mouth-close"],"nose":["nose"]]
        var result = [Int:Feature]()
        for key in keys {
            let group = members[key]!, kind = String(key.split(separator: ":")[0]), parts = everyday[kind] ?? []
            let ordinary = group.filter { parts.contains(layers[$0].role) }, bounds = ordinary.isEmpty ? group : ordinary
            let left = bounds.map { layers[$0].x }.min()!, right = bounds.map { layers[$0].x + layers[$0].w }.max()!
            let top = bounds.map { layers[$0].y }.min()!, bottom = bounds.map { layers[$0].y + layers[$0].h }.max()!
            let feature = Feature(identity: key,kind: kind,centerX: (left + right) / 2,centerY: (top + bottom) / 2,halfWidth: max(1,(right - left) / 2),halfHeight: max(1,(bottom - top) / 2))
            for index in group { result[index] = feature }
        }
        return result
    }
}
