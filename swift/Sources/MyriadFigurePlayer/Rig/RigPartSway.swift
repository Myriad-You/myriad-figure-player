import Foundation

/// partPhysics.ts (upstream 318ecb73b, 340aaf38e): how a part swings, from what it is made of. A rigger sets these
/// by eye per part; here the import's vision inventory (`partProfile`) says how stiff and heavy each part is.
public enum RigPartPhysics {
    public struct PendulumTuning: Codable, Sendable, Equatable {
        /// Scales the pendulum's spring (ω²); damping as a share of √(ω²); scales how far it may swing.
        public let stiffness, damping, reach: Double
    }
    /// An earring's tuning when nothing else is known (PENDULUM_DEFAULT).
    public static let pendulumDefault = PendulumTuning(stiffness: 1,damping: 0.65,reach: 1)
    /// movingPartIn (`:27`): the part drawn alone in `layer` (or cut out to it, partSplit), if the inventory named one that moves.
    public static func movingPart(_ profile: RigPlaybackDocument.PartProfile?, layer: String) -> RigPlaybackDocument.Part? {
        let cut = RigPartSplit.cutIndex(layer) != nil ? RigPartSplit.partOfLayer(profile,name: layer) : nil
        let part = cut ?? profile?.parts.first { $0.layer == layer && $0.motion != .rigid }
        return part.flatMap { $0.motion != .rigid ? $0 : nil }
    }
    /// pendulumTuning (`:34`): limp, light things swing slow and wide; stiff ones quick and short.
    public static func pendulumTuning(_ part: RigPlaybackDocument.Part) -> PendulumTuning {
        let flutter = part.motion == .flutter
        return .init(stiffness: (0.55 + 0.9 * part.stiffness) * (flutter ? 0.7 : 1),damping: (flutter ? 0.3 : 0.4) + 0.35 * part.stiffness + 0.15 * part.weight,reach: (1.25 - 0.5 * part.stiffness) * (flutter ? 1.3 : 1))
    }
    /// skirtTuning (`:44`): a skirt's trail, its spring's frequency (Hz) and damping.
    public static func skirtTuning(_ part: RigPlaybackDocument.Part?) -> (frequency: Double, damping: Double)? {
        guard let part, part.motion != .rigid else { return nil }
        return (1.3 * (0.8 + 0.45 * part.stiffness) * (part.motion == .flutter ? 0.85 : 1),0.22 + 0.3 * part.stiffness + 0.12 * (1 - part.weight))
    }
}

/// partSway.ts (upstream d321f5e28, 5cf8774b5): cloth that hangs free inside a layer it shares with other drawing
/// (an open cardigan's front, a peplum, a coat's tail). A rigger hangs a warp deformer on that patch rather than
/// cut it out; here the part's region trails its bone on a spring tuned by its material, none at the anchor and all
/// of it at the far end, done at rest before the bones carry the layer.
public enum RigPartSway {
    /// One region of a layer that sways, and the spring it takes its lag from (PartSwayBinding).
    public struct Binding: Codable, Sendable, Equatable {
        public let spring: Int
        public let x0, y0, x1, y1, anchorY, gain: Double
    }
    public struct Spring: Codable, Sendable {
        public let bone: RigFigureSkeleton.BoneName
        let anchorX, anchorY, frequency, damping, reach: Double
        public var x = 0.0, y = 0.0, vx = 0.0, vy = 0.0, settled = false
    }
    /// A region's lag gives out softly at this share of its length (LAG_REACH, 5cf8774b5).
    static let lagReach = 0.02
    /// bindPartSways (`:44`): the regions of a layer that sway, from the parts drawn in it with other drawing.
    public static func bind(_ profile: RigPlaybackDocument.PartProfile?, layer: String, canvas: RigPlaybackDocument.Size) -> [Binding]? {
        var sways = [Binding]()
        for (spring,part) in (profile?.parts ?? []).enumerated() {
            // A hanging piece is cut out to a layer of its own and swings there (partSplit).
            guard part.layer == layer, !part.separate, part.motion != .rigid, !RigPartSplit.cutsOut(part,canvas: canvas) else { continue }
            let b = part.box
            guard b[2] > b[0], b[3] > b[1] else { continue }
            sways.append(.init(spring: spring,x0: b[0],y0: b[1],x1: b[2],y1: b[3],anchorY: max(b[1],min(part.anchor[1],b[3])),gain: gain(part)))
        }
        return sways.isEmpty ? nil : sways
    }
    /// swayGain: a hem's far end swings further than its bone moves, more for a ribbon, less as it gets heavier.
    public static func gain(_ part: RigPlaybackDocument.Part) -> Double {
        (part.motion == .flutter ? 2.6 : part.motion == .dangle ? 2.2 : 1.8) * (1.2 - 0.4 * part.weight)
    }
    /// boneOf: the bone a part's anchor rides on a figure; the head, neck and arms hang from the chest.
    public static func bone(_ part: RigPlaybackDocument.Part) -> RigFigureSkeleton.BoneName {
        switch part.bone {
        case "hips": .pelvis
        case "waist": .abdomen
        case "thighL": .thighL
        case "thighR": .thighR
        case "shinL": .shinL
        case "shinR": .shinR
        case "footL": .footL
        case "footR": .footR
        default: .chest
        }
    }
    /// The lag of each moving part's region behind its bone, for a figure (PartSways).
    public struct State: Codable, Sendable {
        /// x, y of each part's lag by its index in the profile, in Float32 storage (zero for parts that do not sway).
        public private(set) var lags: [Float]
        public var springs: [Spring?]
        /// Steps left that settle each spring where the bones are (partSway.ts `settling`): a package just taken has them
        /// posed only after its first. Optional, so that a state stored before it reads as none.
        private(set) var settling: Int?
        public init(_ profile: RigPlaybackDocument.PartProfile?) {
            let parts = profile?.parts ?? []
            lags = .init(repeating: 0,count: parts.count * 2)
            springs = parts.map { part in
                guard part.motion != .rigid, !part.separate else { return nil }
                let flutter = part.motion == .flutter
                return .init(bone: RigPartSway.bone(part),anchorX: part.anchor[0],anchorY: part.anchor[1],frequency: (0.9 + 1.1 * part.stiffness) * (flutter ? 0.8 : 1),damping: (flutter ? 0.18 : 0.28) + 0.3 * part.stiffness + 0.12 * part.weight,reach: max(1,lagReach * (part.box[3] - part.anchor[1])))
            }
        }
        /// takeUnposed (partSway.ts): made for a package taken in place of another, her lean held, each part hangs where
        /// her bones hold it, not where the first step finds them, not yet posed.
        public mutating func takeUnposed() { settling = 2 }
        /// Steps each spring towards where the bones carry its anchor now, and then `lean`, a figure's lean toward the
        /// viewer or away (figurePitch), which moves a point the bones have carried, drawn at (`restX`, `restY`).
        public mutating func step(elapsed dt: Double, pose: RigFigureSkeleton.Pose, dynamic: Bool, lean: ((SIMD2<Double>, Double, Double) -> SIMD2<Double>)? = nil) {
            let settling = (self.settling ?? 0) > 0
            if settling { self.settling! -= 1 }
            for index in springs.indices {
                guard var s = springs[index] else { continue }
                // (Settled on bones not yet posed, it is settled again on them posed.)
                if settling { s.settled = false }
                let bone = pose[s.bone]
                var tx = bone.a * s.anchorX + bone.c * s.anchorY + bone.tx, ty = bone.b * s.anchorX + bone.d * s.anchorY + bone.ty
                if let lean { let p = lean(SIMD2(tx,ty),s.anchorX,s.anchorY); tx = p.x; ty = p.y }
                if !dynamic || !s.settled || !(dt > 0) { s.x = tx; s.y = ty; s.vx = 0; s.vy = 0; s.settled = true }
                else {
                    let omega = 2 * Double.pi * s.frequency
                    s.vx += (-omega * omega * (s.x - tx) - 2 * s.damping * omega * s.vx) * dt
                    s.vy += (-omega * omega * (s.y - ty) - 2 * s.damping * omega * s.vy) * dt
                    s.x += s.vx * dt; s.y += s.vy * dt
                }
                let lagX = s.x - tx, lagY = s.y - ty, lag = RigJS.hypot(lagX,lagY)
                let keep = lag > 0 ? (s.reach * tanh(lag / s.reach)) / lag : 1
                lags[index * 2] = Float(lagX * keep); lags[index * 2 + 1] = Float(lagY * keep)
                springs[index] = s
            }
        }
    }
    private static func smoothstep(_ value: Double) -> Double { let t = max(0,min(1,value)); return t * t * (3 - 2 * t) }
    /// swayShare (`:153`): none at the anchor, all at the far end, fading out at its sides.
    public static func share(_ sway: Binding, x: Double, y: Double) -> Double {
        if y <= sway.anchorY { return 0 }
        let feather = max(1,(sway.x1 - sway.x0) * 0.12)
        let across = min(smoothstep((x - sway.x0 + feather) / (2 * feather)),smoothstep((sway.x1 + feather - x) / (2 * feather)))
        if !(across > 0) { return 0 }
        let along = min(1,(y - sway.anchorY) / max(1,sway.y1 - sway.anchorY))
        let below = y > sway.y1 ? smoothstep(1 - (y - sway.y1) / feather) : 1
        return across * pow(along,1.5) * below
    }
    /// applyPartSways (`:163`): a rest point of a layer moved by the lag of the regions it lies in.
    public static func apply(_ input: SIMD2<Double>, rest: SIMD2<Double>, sways: [Binding], lags: [Float]) -> SIMD2<Double> {
        var p = input
        for sway in sways {
            let s = share(sway,x: rest.x,y: rest.y)
            if !(s > 0) { continue }
            p.x += Double(lags[sway.spring * 2]) * s * sway.gain
            p.y += Double(lags[sway.spring * 2 + 1]) * s * sway.gain
        }
        return p
    }
}
