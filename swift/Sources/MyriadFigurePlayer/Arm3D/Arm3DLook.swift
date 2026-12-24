import Foundation

/// What an arm looks like whatever it does (`arm3dLook.ts`, `arm3dSleeveFit.ts`), and the arm turned in the picture's
/// plane as her drawn arms are (`arm3dSwing.ts`). (rust/src/arm3d/look.rs)
extension Arm3D {
    /// `ARM3D_BUST_LIFTED`: a bust's sleeve, lifted, is the gestures' own drawing of it about the elbow, over this
    /// stretch along the arm (shoulder 0, elbow 0.5, wrist 1).
    static let bustLifted = (0.3, 0.62)

    /// How far along the arm a bust's plain sleeve goes over into its gesture's (the shader's own number).
    private static let liftedOver = 0.04

    /// `arm3DPlainLifted`: whether a bust's sleeve, `bustLifted` its band, goes over into its gesture's there: where the
    /// portrait's is plain cloth past all of the way over. Trimmed there, it is changed over in one row.
    static func plainLifted(_ restEnd: Double) -> Bool { restEnd >= bustLifted.0 + liftedOver }

    /// `arm3DBand`: what the sleeve's shader is told of `restBand`: its place, and 0 for none, 1 for one changed over at
    /// its edge, 2 for one gone over into (`over`).
    static func band(_ restBand: P2?, over: Bool) -> V3 {
        guard let b = restBand else { return .zero }
        return V3(b.x, b.y, over ? 2 : 1)
    }

    /// `Arm3DLook`: what an arm looks like whatever it does.
    struct Look: Equatable, Sendable {
        var radius: [Double]
        var drawnRadius: [Double]?
        var shortSleeve: Double?
        var cuff: Double
        /// `restCuff` with its `cuffFrom`, both or neither.
        var restCuff: (cuff: Double, from: Double)?
        var bare: Double?
        var bareShift: Double
        var foreShift: [Double]?
        var restEnd: Double
        var restBand: P2?
        var restReach: [P2?]
        var fingers: [Double]
        var fingerProfile: [[Double]]
        /// A finger's key widths, none where no picture measured them believably.
        var keyProfile: [[Double]?]
        var palmOutline: [P2]?
        var hiddenFingers: [Int]
        var skin, shade, line: V3

        static func == (a: Look, b: Look) -> Bool {
            a.radius == b.radius && a.drawnRadius == b.drawnRadius && a.shortSleeve == b.shortSleeve && a.cuff == b.cuff
                && a.restCuff?.cuff == b.restCuff?.cuff && a.restCuff?.from == b.restCuff?.from && a.bare == b.bare
                && a.bareShift == b.bareShift && a.foreShift == b.foreShift && a.restEnd == b.restEnd && a.restBand == b.restBand && a.restReach == b.restReach
                && a.fingers == b.fingers && a.fingerProfile == b.fingerProfile && a.keyProfile == b.keyProfile
                && a.palmOutline == b.palmOutline && a.hiddenFingers == b.hiddenFingers && a.skin == b.skin && a.shade == b.shade && a.line == b.line
        }
    }

    /// `arm3DOneLook`: one look for an arm out of its gestures' pictures: a standing figure's (every gesture with its
    /// drawn hanging hand) or a bust's (`bust`); none for any other. Gives the leading gesture's index, the look, and
    /// whether it is a bust's.
    static func oneLook(_ gestures: [(String, ArmModel)]) -> (lead: Int, look: Look, bust: Bool)? {
        if gestures.isEmpty { return nil }
        let bust = gestures.allSatisfy { $0.1.restHand == nil && $0.1.restFore == nil }
        if !bust && gestures.contains(where: { $0.1.restHand == nil }) { return nil }
        // (A bust's, without a wave, the one folded least.)
        let names = bust ? ["wave", "chest", "point"] : ["wave"]
        let lead = names.lazy.compactMap { name in gestures.firstIndex { $0.0 == name } }.first ?? 0
        let first = gestures[lead].1
        let order = [first] + gestures.enumerated().filter { $0.offset != lead }.map(\.element.1)
        var fingers = first.fingers
        var fingerProfile = first.fingerProfile
        var keyProfile: [[Double]?] = first.keyProfile.map { Optional($0) }
        var hiddenFingers: [Int] = []
        for ci in 0..<5 {
            let from = order.first { !$0.hiddenFingers.contains(ci) && (ci < $0.fingers.count ? $0.fingers[ci] : 0) > 0 }
            guard let from else {
                if first.hiddenFingers.contains(ci) { hiddenFingers.append(ci) }
                continue
            }
            set(&fingers, ci, from.fingers[ci], 0)
            set(&fingerProfile, ci, ci < from.fingerProfile.count ? from.fingerProfile[ci] : [], [])
            if ci < from.keyProfile.count {
                set(&keyProfile, ci, from.keyProfile[ci], nil)
            } else if ci < keyProfile.count {
                // (`delete`: a hole where there was one, nothing past the end.)
                keyProfile[ci] = nil
            }
        }
        let look = Look(radius: first.radius, drawnRadius: first.drawnRadius, shortSleeve: first.shortSleeve, cuff: first.cuff,
                        restCuff: first.restCuff.flatMap { c in first.cuffFrom.map { (c, $0) } }, bare: first.bare, bareShift: first.bareShift,
                        foreShift: first.foreShift, restEnd: first.restEnd, restBand: first.restBand, restReach: first.restReach, fingers: fingers, fingerProfile: fingerProfile,
                        keyProfile: keyProfile, palmOutline: first.palmOutline, hiddenFingers: hiddenFingers, skin: first.skin, shade: first.shade,
                        line: first.line)
        return (lead, look, bust)
    }

    /// Sets `list[i]`, growing it with `fill` (a JavaScript array written past its end).
    private static func set<T>(_ list: inout [T], _ i: Int, _ value: T, _ fill: T) {
        if list.count <= i { list += Array(repeating: fill, count: i + 1 - list.count) }
        list[i] = value
    }

    /// `arm3DInLook`: a gesture's arm (its own bones and poses) in the look all its side's gestures share.
    static func inLook(_ shape: Shape, _ look: Look) -> Shape {
        var s = shape
        s.radius = look.radius; s.drawnRadius = look.drawnRadius; s.shortSleeve = look.shortSleeve; s.cuff = look.cuff
        s.restCuff = look.restCuff?.cuff; s.cuffFrom = look.restCuff?.from
        s.bare = look.bare; s.bareShift = look.bareShift; s.foreShift = look.foreShift; s.restEnd = look.restEnd; s.restBand = look.restBand; s.restReach = look.restReach
        s.fingers = look.fingers; s.fingerProfile = look.fingerProfile; s.keyProfile = look.keyProfile; s.palmOutline = look.palmOutline
        s.hiddenFingers = look.hiddenFingers; s.skin = look.skin; s.shade = look.shade; s.line = look.line
        return s
    }

    /// `Arm3DWear`: what of a bust's sleeve turns from one gesture's into another's on the way.
    struct Wear: Equatable, Sendable { var radius: [Double], foreShift: [Double]?, restEnd: Double, ink: Double }

    /// `arm3DTurnWear`: shares a step on toward being all `to`'s, the others giving way in the shares they had.
    static func turnWear(_ shares: [Double], to: Int, step: Double) -> [Double] {
        if to >= shares.count { return shares }
        let was = clamp(shares[to], 0, 1)
        let now = Swift.min(was + Swift.max(step, 0), 1)
        let rest = was < 1 ? (1 - now) / (1 - was) : 0
        return shares.enumerated().map { $0.offset == to ? now : $0.element * rest }
    }

    /// `arm3DMixedWear`: a bust's sleeve this frame, its gestures' own by their shares, and `hung` the leading gesture's.
    static func mixedWear(_ wears: [Wear], shares: [Double], of: Int, lead: Int, hung: Double) -> Wear {
        let main = wears[of]
        func fits(_ w: Wear?) -> Bool { w.map { $0.radius.count == main.radius.count } ?? false }
        var sum = 0.0
        // (None of them off its bone, none given: the sleeve stands as it always did.)
        let off = wears.contains { fits($0) && $0.foreShift != nil }
        var aside = [Double](repeating: 0, count: main.radius.count / 2)
        var mixed = Wear(radius: Array(repeating: 0, count: main.radius.count), foreShift: nil, restEnd: 0, ink: 0)
        for (i, w) in wears.enumerated() {
            let share = fits(w) ? Swift.max(i < shares.count ? shares[i] : 0, 0) : 0
            if share <= 0 { continue }
            sum += share
            for (k, r) in w.radius.enumerated() { mixed.radius[k] += r * share }
            if let shift = w.foreShift { for (k, s) in shift.enumerated() { aside[k] += s * share } }
            mixed.restEnd += w.restEnd * share
            mixed.ink += w.ink * share
        }
        let own = sum > 0 ? Wear(radius: mixed.radius.map { $0 / sum }, foreShift: off ? aside.map { $0 / sum } : nil, restEnd: mixed.restEnd / sum, ink: mixed.ink / sum) : main
        let h = fits(lead < wears.count ? wears[lead] : nil) ? clamp(hung, 0, 1) : 0
        if h <= 0 { return own }
        let to = wears[lead]
        let shift: [Double]? = !off ? nil : aside.indices.map { k in
            let from = own.foreShift?[k] ?? 0, until = to.foreShift?[k] ?? 0
            return from + (until - from) * h
        }
        return Wear(radius: zip(own.radius, to.radius).map { r, t in r + (t - r) * h }, foreShift: shift, restEnd: own.restEnd + (to.restEnd - own.restEnd) * h,
                    ink: own.ink + (to.ink - own.ink) * h)
    }

    /// `arm3DWearDrawn`: whose drawings of the sleeve the arm wears this frame, drawn in gesture `drawn`'s: another
    /// gesture and how much of it, then how much of that is the leading one's.
    static func wearDrawn(_ shares: [Double], drawn: Int, lead: Int?, hung: Double) -> (other: (of: Int, much: Double)?, lead: Double) {
        let order = shares.enumerated().filter { $0.element > 0 }.map { (share: $0.element, at: $0.offset) }
            .sorted { $0.share != $1.share ? $0.share > $1.share : $0.at < $1.at }
        let h = lead != nil ? clamp(hung, 0, 1) : 0
        let led = lead == drawn ? 0 : h
        let less = lead == drawn ? 1 - h : 1
        func other(_ of: Int, _ much: Double) -> (of: Int, much: Double)? { much * less > 0 ? (of, much * less) : nil }
        guard let first = order.first else { return (nil, led) }
        guard order.count > 1 else { return (first.at == drawn ? nil : other(first.at, 1), led) }
        let second = order[1]
        // The pair in a set order, so that nothing turns over as their shares cross.
        let (p, q) = first.at < second.at ? (first, second) : (second, first)
        let t = q.share / (p.share + q.share)
        let ofQ: Double
        if t <= 0.4 { ofQ = 0 } else if t >= 0.6 { ofQ = 1 } else {
            let u = (t - 0.4) / 0.2
            ofQ = u * u * (3 - 2 * u)
        }
        if drawn == p.at { return (other(q.at, ofQ), led) }
        if drawn == q.at { return (other(p.at, 1 - ofQ), led) }
        return (other(ofQ >= 0.5 ? q.at : p.at, 1), led)
    }

    /// `arm3DOneSleeve`: one side's gestures of a bust wear one sleeve, each one's raised forearm no wider than that
    /// sleeve (the second narrowest of them at each place).
    static func oneSleeve(_ models: [ArmModel]) -> [ArmModel] {
        if models.count < 2 { return models }
        let size = models[0].radius.count, half = size >> 1
        let alike = models.filter { $0.radius.count == size }
        func sleeve(_ i: Int) -> Double {
            let all = alike.map { $0.radius[i] }.sorted()
            return all[Swift.min(all.count - 1, 1)]
        }
        return models.map { m in
            guard m.radius.count == size else { return m }
            var out = m
            out.radius = m.radius.enumerated().map { i, r in i < half ? r : Swift.min(r, sleeve(i)) }
            return out
        }
    }

    /// `turned`: `q` turned by `angle` about `c` in the picture's plane, its depth kept.
    static func turned(_ q: V3, about c: V3, _ angle: Double) -> V3 {
        let x = q.x - c.x, y = q.y - c.y, co = cos(angle), si = sin(angle)
        return V3(c.x + x * co - y * si, c.y + x * si + y * co, q.z)
    }

    /// `swung`: the hand turned about the wrist, the forearm about the elbow, the arm about the shoulder.
    static func swung(_ pose: Pose, arm: Double, forearm: Double, hand: Double) -> Pose {
        var pts = pose.hand.map { turned($0, about: pose.w, hand) }
        var w = turned(pose.w, about: pose.e, forearm)
        pts = pts.map { turned($0, about: pose.e, forearm) }
        let e = turned(pose.e, about: pose.s, arm)
        w = turned(w, about: pose.s, arm)
        pts = pts.map { turned($0, about: pose.s, arm) }
        return Pose(s: pose.s, e: e, w: w, hand: pts)
    }

    /// `draped`: the arm turned on about the shoulder by its elbow's share, and its forearm on about the elbow by the
    /// wrist's beyond that.
    static func draped(_ pose: Pose, atElbow: Double, atWrist: Double) -> Pose {
        let e = turned(pose.e, about: pose.s, atElbow)
        let hand = pose.hand.map { turned(turned($0, about: pose.s, atElbow), about: e, atWrist - atElbow) }
        return Pose(s: pose.s, e: e, w: turned(turned(pose.w, about: pose.s, atElbow), about: e, atWrist - atElbow), hand: hand)
    }

    /// `armPoints`: the arm's points (shoulder, elbow, wrist, hand) as x, y pairs.
    static func armPoints(_ pose: Pose) -> [Double] { ([pose.s, pose.e, pose.w] + pose.hand).flatMap { [$0.x, $0.y] } }
}
