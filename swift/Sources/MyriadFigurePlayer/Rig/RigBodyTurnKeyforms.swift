import Foundation

/// bodyTurnKeyforms.ts (aa341cc52, f15121dc1): a standing figure's body turn drawn, not computed. Each
/// body part has the shape it takes with the whole figure turned `keyYaw` either way, its feet where they
/// stood, as a lattice like the head's turn keys (`plus` toward +x); a turn in between mixes rest and key
/// linearly by the torso's yaw. Only the shoes keep their keys on a standing figure (playbackKeys): the legs lean
/// from their soles (fromSole, 512c58b37), the rest turns on the torso's cylinder, and the head keeps its own turn keys
/// (8a73bdb5d).
public enum RigBodyTurnKeyforms {
    /// BODY_KEY_YAW: the turn the keys were drawn at.
    public static let keyYaw = 20 * Double.pi / 180
    /// BODY_TURN_SHARE: the keyed turn shows this share of the torso's yaw. The most a turn is directed
    /// (0.45 rad) draws the body about 13° round, where the full key's 20° already reads as a twist.
    public static let turnShare = 0.5
    /// SHOULDER_SEAM, INNER_SIDE: a sleeve's top and the side it hangs against the torso by go with the
    /// torso, this share of its height and width in, so neither the seam nor the torso behind opens.
    static let shoulderSeam = 0.2, innerSide = 0.35

    /// bodyTurnKeyFamily: which body key a layer turns with; nil for the head (carried whole), what rides a
    /// host (a choker) and loose objects.
    public static func family(_ p: RigTurnKeyforms.Part) -> String? {
        guard p.group == "body" else { return nil }
        let role = p.role, side = p.side.flatMap { $0.isEmpty ? nil : $0 }
        if role == "handwear" { return side.map { "arm:" + $0 } ?? "topwear" }
        if role == "legwear" || role == "footwear", let side { return role + ":" + side }
        if role == "collar-front" || role == "collar-back" { return "topwear" }
        return ["neck","topwear","bottomwear","legwear","footwear"].contains(role) ? role : nil
    }

    /// bindBodyTurnKeyform (`:44`, 512c58b37): a layer's body key per rest point. On a standing figure (`leg`: its hips
    /// and the ground) a leg turns as one from its sole (fromSole), by its thigh's key where one was measured, else by
    /// its own; each shoe turns by its own key where one was measured, else with both; a sleeve is sewn to the torso's key.
    public static func bind(_ keyforms: RigTurnKeyforms.Keyforms?, part p: RigTurnKeyforms.Part, rest: [SIMD2<Float>], leg: StandingLeg? = nil) -> RigTurnKeyforms.Bound? {
        let family = family(p)
        // A piece that follows its own key takes it where one was measured (docs/format.md §5.14.5); each leg and shoe its
        // own, else with both.
        let key = family.flatMap { f in p.ownKey.flatMap { keyforms?[$0] } ?? keyforms?[f] ?? keyforms?[String(f.split(separator: ":",omittingEmptySubsequences: false)[0])] }
        // `(layer.side && keyforms?.[thigh:side]) || key`: an empty side reads no thigh.
        let legKey = p.role == "legwear" ? (p.side.flatMap { $0.isEmpty ? nil : keyforms?["thigh:" + $0] } ?? key) : nil
        if let legKey, let leg { return fromSole(RigTurnKeyforms.bind(legKey,rest: rest),rest: rest,leg: leg) }
        guard let family, let key else { return nil }
        let bound = RigTurnKeyforms.bind(key,rest: rest)
        guard family.hasPrefix("arm:"), let torso = keyforms?["topwear"] else { return bound }
        return sewnToTorso(bound,RigTurnKeyforms.bind(torso,rest: rest),rest: rest,side: String(family.dropFirst(4)))
    }
    /// StandingLeg (`:63`): where a standing figure's legs hang from and stand on.
    public struct StandingLeg: Sendable, Equatable { public let hipY, groundY: Double }
    /// standingLegOf (`:69`): a standing figure's hips and ground, as bindStanding takes them; nil for a bust.
    public static func standingLeg(_ anchors: RigPlaybackDocument.Anchors) -> StandingLeg? {
        anchors.groundY.map { StandingLeg(hipY: anchors.bodyPivot.y,groundY: $0) }
    }
    /// fromSole (`:81`): a standing leg turns as one from its sole: its top goes with the torso's cylinder (it lies inside
    /// the skirt), and the share falls straight down the leg to nothing at the ground, the leg leaning over its planted
    /// foot. Its keys are not used: fitted to turned pictures that redraw the stance, they send the hip one way and the
    /// shin the other, and the knee buckles in (d834dc22a, 512c58b37).
    static func fromSole(_ bound: RigTurnKeyforms.Bound, rest: [SIMD2<Float>], leg: StandingLeg) -> RigTurnKeyforms.Bound {
        var bound = bound
        bound.plus = [Float](repeating: 0,count: bound.plus.count); bound.minus = [Float](repeating: 0,count: bound.minus.count)
        let span = Swift.max(1,leg.groundY - leg.hipY)
        bound.cylinder = rest.map { Float(Swift.max(0,Swift.min(1,(leg.groundY - Double($0.y)) / span))) }
        return bound
    }

    /// Writes a key's per-point offset (x, y) as the source writes into its Float32Array.
    private static func mixed(_ own: [Float], toward other: [Float], weight: (Int) -> Double) -> [Float] {
        var out = own
        for i in stride(from: 0,to: out.count,by: 2) {
            let w = weight(i)
            out[i] = Float(Double(own[i]) + (Double(other[i]) - Double(own[i])) * w)
            out[i + 1] = Float(Double(own[i + 1]) + (Double(other[i + 1]) - Double(own[i + 1])) * w)
        }
        return out
    }
    /// sewnToTorso: an arm's key and the torso's are measured apart and part where they meet: the shoulder
    /// the sleeve is sewn on, and the torso's side it hangs against. There the arm takes the torso's key,
    /// its own further out. Myriad's sides are the picture's: a left arm hangs against the torso by its right.
    static func sewnToTorso(_ arm: RigTurnKeyforms.Bound, _ torso: RigTurnKeyforms.Bound, rest: [SIMD2<Float>], side: String) -> RigTurnKeyforms.Bound {
        var top = Double.infinity, bottom = -Double.infinity, left = Double.infinity, right = -Double.infinity
        for q in rest {
            left = Swift.min(left,Double(q.x)); right = Swift.max(right,Double(q.x))
            top = Swift.min(top,Double(q.y)); bottom = Swift.max(bottom,Double(q.y))
        }
        let seam = Swift.max(1,(bottom - top) * shoulderSeam), inner = Swift.max(1,(right - left) * innerSide), toward = side == "L" ? 1.0 : -1.0
        // own = body + (own − body)·w, i.e. body mixed toward own by w.
        let w = { (i: Int) -> Double in
            let q = rest[i / 2], fromInner = toward > 0 ? right - Double(q.x) : Double(q.x) - left
            return smooth((Double(q.y) - top) / seam) * smooth(fromInner / inner)
        }
        // The source mixes the arm's keys in place and returns the arm, so the rest of its bound carries over.
        var out = arm
        out.plus = mixed(torso.plus,toward: arm.plus,weight: w); out.minus = mixed(torso.minus,toward: arm.minus,weight: w)
        return out
    }
    public static func smooth(_ value: Double) -> Double {
        let t = Swift.max(0,Swift.min(1,value))
        return t * t * (3 - 2 * t)
    }

    /// bodyTurnAmount: how far through the keyed turn the body is (−1…1), from the torso's yaw.
    public static func amount(_ rotation: RigTorso.Rotation, activation: Double, share: Double = turnShare) -> Double {
        guard rotation.active else { return 0 }
        return RigTurnKeyforms.jsMax(-1,RigTurnKeyforms.jsMin(1,atan2(rotation.yawSine,rotation.yawCosine) / keyYaw * share)) * activation
    }
    /// playbackBodyKeys (bodyTurnKeyforms.ts:214, 1196e1684): the body keys a standing figure turns by, its legs' and shoes'
    /// only, which cross as it turns. Its trunk, sleeves, neck and head turn on the torso's cylinder, one field over all of
    /// them by where they are: fitted apart, they part at every seam, and a fit follows a garment's outline, which a turn
    /// barely moves, so the trunk slid sideways instead of turning. A bust keeps all its keys.
    public static func playbackKeys(_ document: RigPlaybackDocument) -> RigTurnKeyforms.Keyforms? {
        playbackKeys(document.bodyTurnKeyforms,groundY: document.anchors.groundY)
    }
    public static func playbackKeys(_ keyforms: RigTurnKeyforms.Keyforms?, groundY: Double?) -> RigTurnKeyforms.Keyforms? {
        guard let keys = keyforms, groundY != nil else { return keyforms }
        return keys.filter { family,_ in
            // /^(thigh|shin|legwear|footwear)\b/: the word ends there (a ':' side or the end; not a longer word).
            ["thigh","shin","legwear","footwear"].contains { prefix in
                guard family.hasPrefix(prefix) else { return false }
                let rest = family.unicodeScalars.dropFirst(prefix.unicodeScalars.count)
                guard let next = rest.first else { return true }
                return !(next.isASCII && (CharacterSet.alphanumerics.contains(next) || next == "_"))
            }
        }
    }
    /// addBodyTurn: moves a vertex by its part's body key at `amount` of the keyed turn.
    public static func add(_ point: inout SIMD2<Double>, _ bound: RigTurnKeyforms.Bound, vertex: Int, amount: Double) {
        if amount == 0 { return }
        point += RigTurnKeyforms.offset(bound,vertex: vertex,amount: amount)
    }
    /// headRidesBody: a directed torso turn (torsoTurn, −1…1) adds as much head turn (angleX, whose full
    /// turn is HEAD_TURN_RADIANS) as the keyed body shows. Only a keyed head goes along: a computed turn
    /// slides the head and the neck's top with it, shearing a choker against the collar. `share` is how much of the
    /// torso's turn the body shows (bodyKeyShare, 13e30083f): a standing figure's head follows all of it.
    public static func headRidesBody(share: Double?, headKeyed: Bool) -> Double {
        if let share, headKeyed { return RigTorso.headYawShare * share / RigHeadTurn.turnRadians }
        return 0
    }
    /// bodyKeyShare (bodyTurnKeyforms.ts:181): how much of the torso's turn a rig's body keys show, all of it on a
    /// standing figure, `turnShare` otherwise; nil without body keys.
    public static func bodyKeyShare(_ document: RigPlaybackDocument) -> Double? {
        guard playbackKeys(document) != nil else { return nil }
        return document.anchors.groundY == nil ? turnShare : 1
    }
}
