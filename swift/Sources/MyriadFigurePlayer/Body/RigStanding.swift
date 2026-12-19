import Foundation

/// standing.ts:60/132/203/283. Full figures plant their soles while the hips,
/// relaxed knee, heel and skirt respond independently. Busts have no stance.
public struct RigStanding: Codable, Sendable {
    public static let stanceShift = 0.06
    /// SKIRT_MAX_SWING (standing.ts:27, 93e99c462): the hem trails at most this share of the skirt's length (about 17°
    /// from the waist), easing into it: a hard sway leaves it swept, not flung out like a flag.
    public static let skirtMaxSwing = 0.3
    /// heldSwing (standing.ts:30): the hem's trail, eased into its limit.
    static func heldSwing(_ swing: Double, length: Double) -> Double { let most = skirtMaxSwing * length; return most * tanh(swing / most) }
    /// SKIRT_MAX_LIFT (standing.ts:28): left up over hips that dropped, the hem rises at most this share of the skirt's length.
    public static let skirtMaxLift = 0.08
    /// SKIRT_BELL (standing.ts:29): as it is left up, the hem bells out this much more, about the skirt's middle, than it rises.
    public static let skirtBell = 1.5
    /// heldLift (standing.ts:32): the hem's lift, eased into its limit.
    static func heldLift(_ lift: Double, length: Double) -> Double { let most = skirtMaxLift * length; return most * tanh(lift / most) }
    /// STANDING_HEAD_ROLL (standing.ts:79, 336400b39): a standing figure's head tips with its weight shift, this much
    /// `angleZ` at a full lean, the way the body leans.
    public static let headRoll = 0.7
    /// STANDING_IDLE_SHARE (standing.ts:88, 373980dce): a figure's `body` = ±1 is its rig's full range; what idles it
    /// (its weight shift, its breath, the torso a look recruits) takes this share of it. Directed and pointer-driven
    /// motion keep the whole range.
    public static let idleShare = 0.25
    /// STANDING_IDLE_ROLL_SHARE (standing.ts:92, 512c58b37): ...and the head roll its looks and random actions bring takes
    /// this share: a bust's idle tilt, seen on a whole standing figure, tips the figure off its upright and reads as
    /// slouching from side to side.
    public static let idleRollShare = 0.35
    public struct Frame: Codable, Sendable, Equatable {
        public var skirtSwing = 0.0, pelvisTilt = 0.0, bendL = 0.0, bendR = 0.0
        /// How far the hem is still up over hips that dropped under it, in pixels (below them, negative) (standing.ts:151).
        public var skirtLift = 0.0
        public init(skirtSwing: Double = 0, skirtLift: Double = 0, pelvisTilt: Double = 0, bendL: Double = 0, bendR: Double = 0) {
            self.skirtSwing = skirtSwing; self.skirtLift = skirtLift; self.pelvisTilt = pelvisTilt; self.bendL = bendL; self.bendR = bendR
        }
    }
    public struct Skirt: Codable, Sendable, Equatable { public let topY, bottomY, centerX: Double }
    public struct Leg: Codable, Sendable, Equatable {
        public let side: String
        public let inward, hipY, groundY, hipX, centerX, hipAt, kneeAt, ankleAt: Double
    }
    public enum Binding: Codable, Sendable, Equatable {
        case skirt(Skirt), leg(Leg)
        private enum CodingKeys: String, CodingKey { case kind }
        public init(from decoder: Decoder) throws {
            let c = try decoder.container(keyedBy: CodingKeys.self)
            switch try c.decode(String.self,forKey: .kind) {
            case "skirt": self = .skirt(try Skirt(from: decoder))
            case "leg": self = .leg(try Leg(from: decoder))
            default: throw FigureError.invalid(String(localized: "rigAsset.error.standingLayerKind", defaultValue: "站姿图层类型无效"))
            }
        }
        public func encode(to encoder: Encoder) throws {
            var c = encoder.container(keyedBy: CodingKeys.self)
            switch self {
            case .skirt(let s): try c.encode("skirt",forKey: .kind); try s.encode(to: encoder)
            case .leg(let l): try c.encode("leg",forKey: .kind); try l.encode(to: encoder)
            }
        }
        public var isLeg: Bool { if case .leg = self { true } else { false } }
        public var valid: Bool {
            switch self {
            case .skirt(let s): return [s.topY,s.bottomY,s.centerX].allSatisfy(\.isFinite)
            case .leg(let l): return [l.inward,l.hipY,l.groundY,l.hipX,l.centerX,l.hipAt,l.kneeAt,l.ankleAt].allSatisfy(\.isFinite)
                && ["L","R"].contains(l.side) && l.inward == (l.side == "L" ? 1 : -1)
                && l.hipAt >= 0 && l.hipAt <= l.kneeAt * 0.6 && l.kneeAt >= 0.25 && l.kneeAt <= 0.65 && l.ankleAt >= 0.7 && l.ankleAt <= 0.97
            }
        }
    }
    private struct Spring: Codable, Sendable {
        public var value = 0.0, velocity = 0.0
        public mutating func settle(_ target: Double) { value = target; velocity = 0 }
        public mutating func step(target: Double, elapsed: Double, frequency: Double, damping: Double) {
            let omega = 2 * Double.pi * frequency
            velocity += (-omega * omega * (value - target) - 2 * damping * omega * velocity) * elapsed
            value += velocity * elapsed
        }
    }
    public let groundY, hipsY: Double
    /// standing.ts:141 (e235667a5): the hips go with the lean, the figure swaying from its feet as one (a figure with
    /// bones), rather than against it.
    public let withLean: Bool
    /// standing.ts:147 (318ecb73b): the skirt's trail as its material sets it (partPhysics.ts skirtTuning).
    public let skirtFrequency, skirtDamping: Double
    /// standing.ts:153 (8632852fd): the hip shift at a full lean, as a share of the leg span; a figure's bones say it
    /// (FigureBody.hipShift), else STANCE_SHIFT.
    public let shiftShare: Double
    public private(set) var frame = Frame()
    private var skirt = Spring(), kneeL = Spring(), kneeR = Spring()
    /// How far down the hem has got to, falling after hips that dropped (standing.ts:180).
    private var fall = Spring()
    /// Steps left that find it as it would be held there, not at rest (standing.ts `settling`: a package taken in place
    /// of another). Optional, so that a stance stored before it reads as none.
    private(set) var settling: Int?
    public init(groundY: Double, hipsY: Double, withLean: Bool = false, skirt: (frequency: Double, damping: Double)? = nil, shiftShare: Double? = nil) {
        self.groundY = groundY; self.hipsY = hipsY; self.withLean = withLean
        skirtFrequency = skirt?.frequency ?? 1.3; skirtDamping = skirt?.damping ?? 0.35; self.shiftShare = shiftShare ?? Self.stanceShift
    }
    public init?(anchors: RigPlaybackDocument.Anchors, withLean: Bool = false, skirt: (frequency: Double, damping: Double)? = nil, shiftShare: Double? = nil) {
        guard let ground = anchors.groundY else { return nil }
        self.init(groundY: ground,hipsY: anchors.bodyPivot.y,withLean: withLean,skirt: skirt,shiftShare: shiftShare)
    }
    /// settleNext (standing.ts): taken for a package in place of another, her lean held, its next two steps settle where
    /// that lean holds it, as the stance of a figure that had been standing so, not from straight up.
    public mutating func settleNext() { settling = 2 }
    public func shift(body: Double) -> Double { (withLean ? body : -body) * shiftShare * (groundY - hipsY) }
    /// standing.ts:170: which leg the hips are over at a lean of `body`, +1 the one on the right of the picture.
    public func weight(body: Double) -> Double { max(-1,min(1,withLean ? body : -body)) }
    /// standing.ts:224. `across`, `down`: how far a standing figure's lean has her hips across the picture and down, in
    /// pixels (`RigFigurePitch.hipsAcross`, `hipsDown`): her hem trails the one and is left up over the other, then falls after.
    @discardableResult public mutating func step(elapsed: Double, body: Double, physics: Bool, across: Double = 0, down: Double = 0) -> Frame {
        let hips = shift(body: body) + across, weight = weight(body: body), left = max(0,weight), right = max(0,-weight)
        frame.pelvisTilt = weight * 0.045
        let settling = (self.settling ?? 0) > 0
        if settling { self.settling! -= 1 }
        if physics && !settling {
            fall.step(target: down,elapsed: elapsed,frequency: skirtFrequency,damping: skirtDamping)
            skirt.step(target: hips,elapsed: elapsed,frequency: skirtFrequency,damping: skirtDamping)
            kneeL.step(target: left,elapsed: elapsed,frequency: 1.8,damping: 0.75)
            kneeR.step(target: right,elapsed: elapsed,frequency: 1.8,damping: 0.75)
        } else { fall.settle(down); skirt.settle(hips); kneeL.settle(left); kneeR.settle(right) }
        frame.skirtSwing = skirt.value - hips; frame.skirtLift = down - fall.value; frame.bendL = max(0,kneeL.value); frame.bendR = max(0,kneeR.value)
        return frame
    }
    /// standingWeightShift (standing.ts:92; 8632852fd, 336400b39, 373980dce): holds a lean for seconds at a time, moving
    /// off it over 1.4 s; a held lean is not parked but glides 12% further over the hold (WEIGHT_GLIDE); the very first
    /// move starts from standing straight, not mid-lean.
    public static func weightShift(time: Double) -> Double {
        let holds = [7.5,5.5,9.0,6.5,8.0,6.0], leans = [0.55,0.5,0.45,0.6,0.42,0.52], move = 1.4, glide = 0.12
        let cycle = holds.reduce(0,+), t = time.isFinite ? (time.truncatingRemainder(dividingBy: cycle) + cycle).truncatingRemainder(dividingBy: cycle) : 0
        func lean(_ i: Int) -> Double { let n = (i % holds.count + holds.count) % holds.count; return (n % 2 == 0 ? 1 : -1) * leans[n] }
        var start = 0.0
        for i in holds.indices {
            let end = start + holds[i]
            if t < end || i == holds.count - 1 {
                let u = clamp((t - start) / move), eased = u * u * (3 - 2 * u)
                let from = time < holds[0] ? 0 : lean(i - 1) * (1 + glide)
                let hold = clamp((t - start - move) / max(0.1,holds[i] - move)), glided = lean(i) * glide * hold * hold * (3 - 2 * hold)
                return from + (lean(i) - from) * eased + glided
            }
            start = end
        }
        return 0
    }
    public static func bind(baseRole: String, layer: RigPlaybackDocument.Layer, anchors: RigPlaybackDocument.Anchors) -> Binding? {
        bind(baseRole: baseRole,x: layer.x,y: layer.y,width: layer.w,height: layer.h,side: layer.side,group: layer.group,anchors: anchors)
    }
    public static func bind(baseRole: String, x: Double, y: Double, width: Double, height: Double, side: String?, group: String?, anchors: RigPlaybackDocument.Anchors) -> Binding? {
        guard let ground = anchors.groundY else { return nil }
        let center = anchors.bodyPivot.x
        if baseRole == "bottomwear" { return .skirt(.init(topY: y,bottomY: y + height,centerX: center)) }
        let hip = anchors.bodyPivot.y, middle = x + width / 2, limb = baseRole == "legwear" || baseRole == "footwear"
        let lower = !limb && group == "body" && !["handwear","topwear","bottomwear","neckwear","hair"].contains(baseRole) && (y + height / 2 - hip) / max(1,ground - hip) > 0.45
        // A leg or a shoe its package gives no side is on the side it is drawn on, as its bones carry it (bindFigureSkin).
        let resolved = limb && (side == "L" || side == "R") ? side : limb || lower ? (middle < center ? "L" : "R") : nil
        guard let resolved else { return nil }
        var hipAt = 0.0, kneeAt = 0.45, ankleAt = 0.85
        if let knee = anchors.skeleton?.joints["knee" + resolved], let ankle = anchors.skeleton?.joints["ankle" + resolved] {
            let span = max(1,ground - hip), k = (knee.y - hip) / span, a = (ankle.y - hip) / span
            if k >= 0.25 && k <= 0.65 && a >= 0.7 && a <= 0.97 {
                kneeAt = k; ankleAt = a
                if let h = anchors.skeleton?.joints["hip" + resolved] { hipAt = max(0,min(k * 0.6,(h.y - hip) / span)) }
            }
        }
        return .leg(.init(side: resolved,inward: resolved == "L" ? 1 : -1,hipY: hip,groundY: ground,hipX: middle,centerX: center,hipAt: hipAt,kneeAt: kneeAt,ankleAt: ankleAt))
    }
    /// applySkirtTrail (standing.ts:343; e235667a5, b44616d3d, 93e99c462): a skirt's own trail behind the hips, without the
    /// pelvis tilt: on a figure with bones the pelvis carries the rest. It hangs from the waist and swings about it: the
    /// hem goes aside and tips with it, the side it swings to rising, rather than sliding level as if pushed; held short
    /// of a third of its length.
    public static func applySkirtTrail(_ input: SIMD2<Double>, binding: Binding, restX: Double, restY: Double, frame: Frame) -> SIMD2<Double> {
        guard case .skirt(let s) = binding else { return input }
        let length = max(1,s.bottomY - s.topY), along = clamp((restY - s.topY) / length), swing = heldSwing(frame.skirtSwing,length: length)
        var p = SIMD2(input.x + swing * along * along,input.y - (restX - s.centerX) * (swing / length) * along)
        // Left up over hips that dropped, the hem is lifted and belled out by the air under it; as they come up it hangs
        // straighter (standing.ts:355).
        if frame.skirtLift != 0 && !frame.skirtLift.isNaN {
            let lift = heldLift(frame.skirtLift,length: length)
            p.y -= lift * along * along
            p.x += (restX - s.centerX) * (lift / length) * Self.skirtBell * along * along
        }
        return p
    }
    private static func clamp(_ v: Double) -> Double { max(0,min(1,v)) }
}
