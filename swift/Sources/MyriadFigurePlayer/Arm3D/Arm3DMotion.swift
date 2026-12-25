import Foundation

/// Where the modelled arm is (`arm3dMotion.ts`; rust/src/arm3d/motion.rs): from hanging (the portrait) up to the gesture
/// along a curve near the drawn poses, held with a wave or a sway, and let go straight down to hanging.
extension Arm3D {
    /// `HAND_TURNS`: pose space over which a figure's drawn hand turns into the gesture's.
    fileprivate static let handTurns = (0.25, 0.7)
    /// `RISE_LEAD`, `RISE_LAG`: a raise, the forearm running ahead of the upper arm (a figure's and a bust's), and the
    /// upper arm behind (a figure's).
    fileprivate static let riseLead = 1.7, riseLag = 1.5
    /// `WAVE_OPEN`, `WAVE_LEAN`: held waving, a figure's elbow stands out from where the picture drew it, the forearm
    /// with it (radians).
    fileprivate static let waveOpen = 0.3, waveLean = 0.12
    /// `BUST_WAVE`, `BUST_WAVE_HZ`: a bust's held wave about the elbow (radians) and its rate (Hz), smaller and slower
    /// than a figure's: seen near, her hand ran out past the picture's edge.
    fileprivate static let bustWave = 0.12, bustWaveHz = 1.15
    /// `LOWER_SECONDS`: let go from the gesture, a bust's arm is lowered over this long, set down, not dropped.
    fileprivate static let lowerSeconds = 1.0
    /// `LOWER_LEAN`: how far a bust's hand leans with its forearm on the way down (radians, at most).
    fileprivate static let lowerLean = 0.65
    /// `FALL_LEAD`, `FIGURE_FALL_LEAD`: how far the forearm leads the upper arm down (an exponent on the forearm's share
    /// of the way), a bust's and a figure's.
    fileprivate static let fallLead = 0.4, figureFallLead = 0.8
    /// `HOLD_DRIFT`, `HOLD_WRIST`: held (not waving), a bust's hand drifts a little, forearm and wrist (radians).
    fileprivate static let holdDrift = 0.018, holdWrist = 0.014
    /// `RISE_WAY`: how far a bust's forearm leans in across her body and toward the viewer on its way up (`way`'s
    /// `[inward, forward]`).
    fileprivate static let riseWay = (0.6, 0.8)
    /// `ARRIVES`: progress from which a rise slows into the gesture.
    fileprivate static let arrives = 0.8
    /// The hand's way is walked in this many steps (`STEPS`).
    fileprivate static let steps = 64

    /// One arm posed (`Arm3DPose`): shoulder, elbow, wrist and its hand's 21 points.
    struct Pose: Equatable, Sendable { var s, e, w: V3; var hand: [V3] }

    /// `handOffsets`: the drawn hand as 3D offsets from its wrist; a finger the drawing hides goes back behind the hand
    /// and runs no longer than a finger beside it.
    static func handOffsets(_ shape: Shape) -> [V3] {
        let h = shape.hand, w = shape.raised.w
        var pts = [V3](repeating: .zero, count: 21)
        pts[0] = V3(h[0].x - w.x, h[0].y - w.y, 0)
        let size = hypot(h[9].x - h[0].x, h[9].y - h[0].y)
        for (ci, chain) in handChains.enumerated() {
            var total = 0.0
            for i in 1..<chain.count { total += hypot(h[chain[i]].x - h[chain[i - 1]].x, h[chain[i]].y - h[chain[i - 1]].y) }
            let hid = shape.hiddenFingers.contains(ci)
            let sc = hid ? Swift.min(size * (ci == 0 ? 0.85 : 1) / Swift.max(total, 1e-6), 1) : 1
            for i in 1..<chain.count {
                let a = h[chain[i - 1]], b = h[chain[i]]
                let l = hypot(b.x - a.x, b.y - a.y)
                let prev = pts[chain[i - 1]]
                let back = hid ? -l * 0.35 * sc : 0
                pts[chain[i]] = V3(prev.x + (b.x - a.x) * sc, prev.y + (b.y - a.y) * sc, prev.z + back)
            }
        }
        return pts
    }

    /// A damped spring, stepped in four (`Spring`).
    struct Spring: Equatable, Sendable {
        var x: Double, v = 0.0
        let omega: Double, zeta: Double
        init(_ x: Double, omega: Double, zeta: Double) { self.x = x; self.omega = omega; self.zeta = zeta }
        mutating func step(_ target: Double, _ dt: Double) {
            let h = dt / 4
            for _ in 0..<4 {
                let pull = -(omega * omega) * (x - target), damp = 2 * zeta * omega * v
                v += (pull - damp) * h
                x += v * h
            }
        }
    }

    /// What it hangs as, when not its own (`hang`): a bust's one arm for all its gestures hangs as the leading one's.
    struct Hang: Equatable, Sendable {
        var rest: Bones, upper: Double, fore: Double
        static func of(_ shape: Shape) -> Hang { Hang(rest: shape.rest, upper: shape.upper, fore: shape.fore) }
    }

    /// `P(i)` of a B-spline through two ends, extended linearly past them.
    static func wayPoint(_ get: (Int) -> V3, _ i: Int) -> V3 {
        if i < 0 { return sub(mul(get(0), 2), get(1)) }
        if i > 1 { return sub(mul(get(1), 2), get(0)) }
        return get(i)
    }
    static func spline(_ get: (Int) -> V3, _ at: Double) -> V3 {
        norm(bspline(wayPoint(get, -1), wayPoint(get, 0), wayPoint(get, 1), wayPoint(get, 2), at))
    }

    /// What `shape` gives: the upper arm's and forearm's directions, the wrist from the shoulder, and the hand from the
    /// wrist.
    struct Shaped { var du, df, w: V3; var hand: [V3] }

    /// `Arm3DMotion`.
    struct Motion: Equatable, Sendable {
        let d: Shape
        let wave: Bool
        let out: Double
        let keepHand: Bool
        let hang: Hang?
        let dirsU: [V3], dirsF: [V3]
        private(set) var hands: [[V3]]
        private(set) var p = Spring(0, omega: tau * 1.25, zeta: 0.72)
        private(set) var flick = Spring(0, omega: tau * 3.6, zeta: 0.38)
        private(set) var held = 0.0, sway = 0.0
        private(set) var last: Double?
        private(set) var direct = 0.0, fall = 0.0
        /// `lowerFrom`, `lowerV`, `lowerT`: where the progress was let go from (none while wanted), how fast it was
        /// going then, and for how long it has been lowered.
        private(set) var lowerFrom: Double?
        private(set) var lowerV = 0.0, lowerT = 0.0
        /// `away`: which way is away from her body (1 the picture's right), the side a lowered forearm swings by.
        let away: Double
        private(set) var walkF = [0.0], walkA = [0.0]
        var wanted = false
        /// The loop its held motion comes round in, seconds; 0 for none.
        var loop = 0.0
        let figure: Bool

        /// `out`: which way is away from her body for a standing figure's arm (1 the picture's right, −1 its left),
        /// raising it elbow first. `keepHand`: a figure's hand hangs as the gesture's own. `hang`: the arm it hangs as.
        /// `away`: which way is away from her body for any arm (`out` for a figure), the side a bust's forearm passes by.
        init(_ d: Shape, wave: Bool, out: Double, keepHand: Bool, hang: Hang?, away: Double) {
            let figure = d.restHand != nil
            let all = [d.rest, d.raised]
            // Every pose hangs from the portrait's shoulder, its elbow where the picture drew it and as deep as the bone
            // needs.
            let s0 = d.rest.s
            func deep(_ e: V3, _ s: V3, _ upper: Double, _ from: V3) -> V3 {
                let x = e.x - from.x, y = e.y - from.y
                let z = Swift.max(upper * upper - x * x - y * y, 0).squareRoot()
                return norm(V3(x, y, e.z - s.z < 0 ? -z : z))
            }
            var dirsU = all.map { deep($0.e, $0.s, d.upper, s0) }
            var dirsF = all.map { norm(sub($0.w, $0.e)) }
            if let hang {
                dirsU[0] = deep(hang.rest.e, hang.rest.s, hang.upper, hang.rest.s)
                dirsF[0] = norm(sub(hang.rest.w, hang.rest.e))
            }
            // A bust's portrait has no hand hanging: it is the gesture's. A figure's hangs as drawn.
            let hand = handOffsets(d)
            var hands = [d.restHand.map { $0.map { V3($0.x - d.rest.w.x, $0.y - d.rest.w.y, 0) } } ?? hand, hand]
            if d.restHand != nil && keepHand {
                // By way of toward you, as a hand on an arm is turned.
                let mid = norm(add(add(dirsF[1], dirsF[0]), V3(0, 0, 0.6)))
                let (f0, f1) = (dirsF[0], dirsF[1])
                hands[0] = hand.map { carry(carry($0, f1, mid), mid, f0) }
            }
            self.d = d; self.wave = wave; self.out = out; self.keepHand = keepHand; self.hang = hang
            self.dirsU = dirsU; self.dirsF = dirsF; self.hands = hands; self.away = away; self.figure = figure
            // Progress runs along the way the hand travels as it is seen, not evenly in pose.
            func points(_ m: Motion, _ f: Double) -> [V3] {
                let q = m.shape(f)
                return [0, 9, 4, 8, 12, 16, 20].map { add(q.w, q.hand[$0]) }
            }
            var prev = points(self, 0)
            for i in 1...steps {
                let f = Double(i) / Double(steps)
                let q = points(self, f)
                var sum = 0.0
                for (p, r) in zip(q, prev) { sum += hypot(p.x - r.x, p.y - r.y) }
                let step = sum / Double(q.count)
                walkF.append(f)
                walkA.append(walkA[i - 1] + step + 1e-3)
                prev = q
            }
            let walked = walkA.last ?? 1
            walkA = walkA.map { $0 / walked }
        }

        /// `keyAt`: pose space (0 hanging, 1 the gesture) at progress `x` along the hand's way, slowed to a stop over
        /// the last stretch.
        func keyAt(_ x: Double) -> Double {
            let u = clamp((x - arrives) / (1 - arrives), 0, 1)
            let t = clamp(x < arrives ? x : arrives + (1 - arrives) * (u + u * u - u * u * u), 0, 1)
            let a = walkA
            var lo = 0, hi = a.count - 1
            while hi - lo > 1 {
                let mid = (lo + hi) >> 1
                if a[mid] <= t { lo = mid } else { hi = mid }
            }
            return walkF[lo] + (walkF[hi] - walkF[lo]) * (t - a[lo]) / Swift.max(a[hi] - a[lo], 1e-9)
        }

        /// `fallLead`.
        var fallLeadNow: Double { figure ? figureFallLead : fallLead }

        /// Between the curve's pose space and the straight way's, as far as the arm follows each.
        func turnedAt() -> Double {
            let along = keyAt(p.x)
            let straight = pow(clamp(p.x, 0, 1), 1 + fallLeadNow * fall)
            return along + (straight - along) * direct
        }

        /// `handRest`: how much a figure's hand still is the portrait's drawn one (1 at rest).
        func handRest() -> Double {
            if !figure || keepHand { return 0 }
            return 1 - smoothstep(handTurns.0 - 0.05, handTurns.1, turnedAt())
        }

        /// `hangHand`: its hand as it hangs, from the wrist.
        var hangHand: [V3] { hands[0] }

        /// `hangIn`: hanging, it has `hand` and turns into its own on the way up.
        mutating func hangIn(_ hand: [V3]) { if keepHand && figure { hands[0] = hand } }

        /// `handTurned`: how far a figure's hand is the gesture's own.
        func handTurned() -> Double { figure ? smoothstep(handTurns.0, handTurns.1, turnedAt()) : 1 }

        /// `hanging`: how near hanging the arm is (1 hanging).
        func hanging() -> Double {
            let t = clamp(p.x / 0.7, 0, 1)
            return 1 - t * t * (3 - 2 * t)
        }

        var progress: Double { p.x }

        /// `down`: back at hanging, if its wrist still settles.
        var down: Bool { !wanted && abs(p.x) < 0.002 && abs(p.v) < 0.01 && sway < 0.01 }
        /// `resting`: back at hanging and still.
        var resting: Bool { down && abs(flick.x) < 1e-3 }

        /// `snap`: put at the gesture, held, or at hanging, at once and still.
        mutating func snap(_ raised: Bool) {
            wanted = raised
            p.x = raised ? 1 : 0; p.v = 0
            flick.x = 0; flick.v = 0
            direct = raised ? 0 : 1
            fall = 0
            lowerFrom = nil
            sway = 0; held = 0
        }

        /// `lower`: let go, down along an eased curve over `LOWER_SECONDS` (less from part of the way up), setting out
        /// at the speed it had.
        mutating func lower(_ dt: Double) {
            let from: Double, v0: Double
            if let f = lowerFrom { from = f; v0 = lowerV } else {
                lowerFrom = p.x; lowerV = p.v; lowerT = 0
                from = p.x; v0 = p.v
            }
            // At hanging and still (an arm never raised): its numbers left exactly as they were.
            if from == 0 && v0 == 0 { return }
            let span = lowerSeconds * clamp(from, 0.4, 1)
            lowerT += dt
            let u = Swift.min(lowerT / span, 1)
            // Hermite from (from, v0) to (0, 0), multiplied left to right as the reference writes it.
            let x0 = 2 * u * u * u - 3 * u * u + 1, x1 = u * u * u - 2 * u * u + u
            p.x = from * x0 + v0 * span * x1
            let v0s = 6 * u * u - 6 * u, v1s = 3 * u * u - 4 * u + 1
            p.v = u < 1 ? from * v0s / span + v0 * v1s : 0
        }

        mutating func step(_ time: Double) {
            let dt = last.map { clamp(time - $0, 0, 1.0 / 30) } ?? 0
            last = time
            let before = p.x
            // (A whole figure's arm keeps the spring both ways.)
            if wanted || figure {
                lowerFrom = nil
                p.step(wanted ? 1 : 0, dt)
            } else {
                lower(dt)
            }
            // Let go, the arm comes straight down from where it is to hanging.
            direct += ((wanted ? 0 : 1) - direct) * Swift.min(dt / 0.08, 1)
            fall += ((!wanted && p.x > 0.05 ? 1 : 0) - fall) * Swift.min(dt / 0.08, 1)
            // The held motion's clock keeps running while it eases out.
            let holding = wanted && p.x > 0.9
            sway += ((holding ? 1 : 0) - sway) * Swift.min(dt / (holding ? 0.35 : 0.12), 1)
            held = holding || sway > 0.01 ? held + dt : 0
            let speed = dt > 0 ? (p.x - before) / dt : 0
            flick.step(clamp(-0.1 * speed, -0.5, 0.5), dt)
        }

        /// `restPose`: the gesture exactly as drawn.
        func restPose(_ anchor: V3) -> Pose { keyPose(1, anchor) }

        /// `foreAt`: the forearm's length at pose space `f`.
        func foreAt(_ f: Double) -> Double {
            let t = clamp(f, 0, 1)
            guard let r = d.restFore ?? hang?.fore else { return d.fore }
            return r + (d.fore - r) * t
        }

        /// `upperAt`: the upper arm's length at pose space `f`.
        func upperAt(_ f: Double) -> Double {
            guard let h = hang else { return d.upper }
            return h.upper + (d.upper - h.upper) * clamp(f, 0, 1)
        }

        /// The upper arm's length as posed now.
        var upper: Double { upperAt(p.x) }

        /// `keyPose`: pose `i` (0 hanging, 1 the gesture) exactly as drawn.
        func keyPose(_ i: Int, _ anchor: V3) -> Pose {
            let e = add(anchor, mul(dirsU[i], upperAt(Double(i))))
            let w = add(e, mul(dirsF[i], foreAt(Double(i))))
            return Pose(s: anchor, e: e, w: w, hand: hands[i].map { add(w, $0) })
        }

        /// `shape`: the arm's directions and the hand (from its wrist) at pose space `f`.
        func shape(_ f: Double) -> Shaped {
            let u = clamp(f, 0, 1)
            // A standing figure bends its elbow first and lifts the upper arm after.
            let elbowFirst = figure && out != 0
            let du = spline({ dirsU[$0] }, elbowFirst ? pow(u, riseLag) : u)
            // A bust's forearm comes up before her body, as it goes down, and ahead of the upper arm.
            let df: V3
            if elbowFirst { df = before(dirsF[0], dirsF[1], 1 - pow(1 - u, riseLead)) }
            else if figure { df = spline({ dirsF[$0] }, u) }
            else { df = wayBy(dirsF[0], dirsF[1], 1 - pow(1 - u, riseLead), riseWay) }
            // A figure's drawn hand first goes up as drawn, carried by the forearm, and turns into the gesture's only
            // on the way.
            let h = figure ? smoothstep(handTurns.0, handTurns.1, u) : u
            let f0 = dirsF[0]
            let hands = figure ? [self.hands[0].map { carry($0, f0, df) }, self.hands[1]] : self.hands
            // The hand by its bones: each bone turns along a smooth curve and keeps its length.
            var hand = [V3](repeating: .zero, count: 21)
            hand[0] = lerp(hands[0][0], hands[1][0], h)
            for chain in handChains {
                for j in 1..<chain.count {
                    let a = chain[j - 1], b = chain[j]
                    func bone(_ q: [V3]) -> V3 { sub(q[b], q[a]) }
                    let dir = spline({ norm(bone(hands[$0])) }, h)
                    let l = len(bone(hands[0])) * (1 - h) + len(bone(hands[1])) * h
                    hand[b] = add(hand[a], mul(dir, l))
                }
            }
            return Shaped(du: du, df: df, w: add(mul(du, upperAt(u)), mul(df, foreAt(u))), hand: hand)
        }

        /// `way`: one end's direction to the other's through in front of her body, the way a hand is lowered.
        func way(_ a: V3, _ b: V3, _ f: Double) -> V3 { wayBy(a, b, f, (0.85, 1)) }

        /// `way` with its `[inward, forward]`: how far a bust's leans in across her body and toward the viewer on the
        /// way.
        func wayBy(_ a: V3, _ b: V3, _ f: Double, _ by: (Double, Double)) -> V3 {
            let (inward, forward) = by
            let far = (1 - (a.x * b.x + a.y * b.y + a.z * b.z)) / 2
            let m = norm(add(add(a, b), mul(V3(figure ? 0 : -away * inward, 0, forward), 1.2 * far)))
            return slerp(slerp(a, m, f), slerp(m, b, f), f)
        }

        /// `before`: a forearm's direction from hanging to raised by way of before her body and out.
        func before(_ a: V3, _ b: V3, _ f: Double) -> V3 {
            let far = (1 - (a.x * b.x + a.y * b.y + a.z * b.z)) / 2
            let m = norm(add(add(a, b), mul(V3(out * 0.25, 0, 0.95), 1.2 * far)))
            return slerp(slerp(a, m, f), slerp(m, b, f), f)
        }

        /// `carried`: pose `i`'s hand carried with the forearm along the straight way, a step at a time.
        func carried(_ i: Int, _ from: Double, _ to: Double) -> [V3] {
            var h = hands[i]
            var at = way(dirsF[0], dirsF[1], from)
            for k in 1...12 {
                let next = way(dirsF[0], dirsF[1], from + (to - from) * Double(k) / 12)
                let was = at
                h = h.map { carry($0, was, next) }
                at = next
            }
            return h
        }

        /// `straight`: let go, the forearm falls ahead of the upper arm.
        func straight(_ f: Double, _ fall: Double) -> (V3, V3, [V3]) {
            let ff = pow(f, 1 + fallLeadNow * fall)
            let du = way(dirsU[0], dirsU[1], f)
            let df = way(dirsF[0], dirsF[1], ff)
            // A bust's hand keeps the side the picture drew toward the viewer, only leaning with the forearm in the
            // picture's plane.
            if !figure {
                let r = dirsF[1]
                let across: Double = r.x * df.y - r.y * df.x
                let lean: Double = lowerLean * across / max(1e-6, hypot(r.x, r.y)) * smoothstep(0.05, 0.3, ff)
                return (du, df, hands[1].map { spin($0, lean) })
            }
            let a = carried(0, 0, ff), b = carried(1, 1, ff)
            return (du, df, blendHands(a, b, smoothstep(handTurns.0, handTurns.1, ff)))
        }

        /// How often a second what it does held at `hz` comes round, in its loop.
        private func rate(_ hz: Double) -> Double { RigLoopRate.rate(hz, loop: loop, turn: 1) }

        /// `pose`: the arm now, from its shoulder at `anchor`.
        func pose(_ anchor: V3) -> Pose {
            let shaped = shape(keyAt(p.x))
            var du = shaped.du, df = shaped.df, hand = shaped.hand
            if direct > 0.001 {
                let (gu, gf, gh) = straight(clamp(p.x, 0, 1), fall)
                let t = direct
                du = slerp(du, gu, t)
                df = slerp(df, gf, t)
                hand = blendHands(hand, gh, t)
            }
            // Past the gesture the forearm runs on a little; held, it waves about the elbow.
            let ramp = sway
            var turn = Swift.max(p.x - 1, 0) * -0.9
            let waveAmp = figure ? 0.2 : bustWave, waveHz = rate(figure ? 1.6 : bustWaveHz)
            if wave {
                turn += ramp * waveAmp * sin(held * tau * waveHz)
            } else {
                let drift = figure ? 0 : holdDrift
                let slow = 0.025 * sin(held * tau * rate(0.4)), drifted = drift * sin(held * tau * rate(0.13))
                turn += ramp * (slow + drifted)
            }
            df = spin(df, turn)
            // Held, a waving figure's elbow comes out from her body, the forearm leaning with it.
            if wave && figure && out != 0 {
                du = spin(du, out * ramp * -waveOpen)
                df = spin(df, out * ramp * waveLean)
            }
            let s = anchor
            let e = add(s, mul(du, upper))
            let w = add(e, mul(df, foreAt(p.x)))
            let waveWrist = figure ? 0.12 : 0.08, holdWristNow = figure ? 0 : holdWrist
            let wrist = wave ? -ramp * waveWrist * sin(held * tau * waveHz - 0.9) : ramp * holdWristNow * sin(held * tau * rate(0.21))
            let wristTurn = turn + flick.x + wrist
            return Pose(s: s, e: e, w: w, hand: hand.map { add(w, spin($0, wristTurn)) })
        }
    }

    /// `blendHands`: two hands bone by bone.
    static func blendHands(_ a: [V3], _ b: [V3], _ t: Double) -> [V3] {
        var hand = [V3](repeating: .zero, count: 21)
        hand[0] = lerp(a[0], b[0], t)
        for chain in handChains {
            for j in 1..<chain.count {
                let p = chain[j - 1], q = chain[j]
                let ba = sub(a[q], a[p]), bb = sub(b[q], b[p])
                hand[q] = add(hand[p], mul(slerp(norm(ba), norm(bb), t), len(ba) * (1 - t) + len(bb) * t))
            }
        }
        return hand
    }

    /// `wristOverUpper`: how far the wrist lies over the upper arm on screen, and the upper arm's radius there:
    /// `(se, t, ru, over)`.
    static func wristOverUpper(_ d: Shape, _ pose: Pose) -> (se: V3, t: Double, ru: Double, over: Double) {
        let se = sub(pose.e, pose.s)
        let l2 = se.x * se.x + se.y * se.y
        let t = clamp(((pose.w.x - pose.s.x) * se.x + (pose.w.y - pose.s.y) * se.y) / Swift.max(l2, 1e-6), 0, 1)
        // (As Rust's `as usize`: NaN, from a pose gone bad, is the first ring, never a trap; past the end is the last.)
        let ring = jsRound(t * (Double(d.radius.count) / 2 - 1))
        let ru = d.radius[ring.isNaN || ring < 0 ? 0 : Int(Swift.min(ring, Double(d.radius.count - 1)))]
        let off = hypot(pose.w.x - (pose.s.x + se.x * t), pose.w.y - (pose.s.y + se.y * t))
        return (se, t, ru, 1 - smoothstep(ru, ru * 1.5, off))
    }

    /// `liftForearm`: folded back over the upper arm, the forearm lies in front of it.
    static func liftForearm(_ d: Shape, _ pose: Pose) -> Pose {
        let (se, t, ru, over) = wristOverUpper(d, pose)
        let lift = over * Swift.max(ru * 1.1 - (pose.w.z - (pose.s.z + se.z * t)), 0)
        if lift <= 0 { return pose }
        return Pose(s: pose.s, e: pose.e, w: V3(pose.w.x, pose.w.y, pose.w.z + lift), hand: pose.hand.map { V3($0.x, $0.y, $0.z + lift) })
    }

    /// `forearmOver`: what a picture of the arm posed so has lying over its upper sleeve: a band `r` either side of
    /// `from`–`to`. A sleeve off its bone (`foreShift`) has the band out to its two sides.
    static func forearmOver(_ radius: [Double], _ foreShift: [Double]?, _ pose: Pose) -> (from: P2, to: P2, r: Double) {
        let r = 1.05 * radius[(radius.count >> 1)...].reduce(-Double.infinity) { Swift.max($0, $1) }
        let way = sub(pose.w, pose.e)
        let start = Swift.min(r / Swift.max(len(way), 1e-6), 1)
        let from = P2(pose.e.x + way.x * start, pose.e.y + way.y * start), to = P2(pose.hand[9].x, pose.hand[9].y)
        let seen = hypot(way.x, way.y)
        guard let shift = foreShift, seen >= 1e-6 else { return (from, to, r) }
        let turned = seen / fmax(len(way), 1e-6)
        let first = radius.count - shift.count
        var near = 1.05 * radius[radius.count - 1]
        var far = near
        for (k, s) in shift.enumerated() {
            let wide: Double = 1.05 * radius[first + k]
            near = fmax(near, wide - s * turned)
            far = fmax(far, wide + s * turned)
        }
        let by = (far - near) / 2 / seen
        let x = -way.y * by, y = way.x * by
        return (P2(from.x + x, from.y + y), P2(to.x + x, to.y + y), (near + far) / 2)
    }
}
