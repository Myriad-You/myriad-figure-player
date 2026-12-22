import Foundation

/// Where a hand is wanted, from its shoulder, in arm lengths (`Anime25DArmAim`; 1 the arm straight): `out` away from her
/// body, `up`, `forward` toward you; `swivel` turns the elbow about the line from shoulder to hand (radians; 0 where an
/// arm's elbow falls of itself); `hand` names the gesture whose drawn hand it wears, unnamed the one drawn nearest where
/// the aim began.
public struct RigArmAim: Equatable, Sendable {
    public var out, up, forward, swivel: Double
    public var hand: String?
    public init(out: Double, up: Double, forward: Double, swivel: Double = 0, hand: String? = nil) {
        self.out = out; self.up = up; self.forward = forward; self.swivel = swivel; self.hand = hand
    }
}

/// Putting a hand where it is wanted, and the way between one stance of the arm and the next (`arm3dReach.ts`;
/// rust/src/arm3d/reach.rs).
extension Arm3D {
    typealias Aim = RigArmAim

    /// An arm without its shoulder (`Arm3DStance`): its bones' directions and lengths, its hand from the wrist, how much
    /// a figure's hand still is her drawn one, and how near hanging it is.
    struct Stance: Equatable, Sendable {
        var du, df: V3
        var upper, fore: Double
        var hand: [V3]
        var handRest, hanging: Double
    }

    /// `POLE`: where an elbow falls of itself, seen from the shoulder: down, a little out and back.
    fileprivate static let pole = V3(0.35, 1, -0.5)

    /// `poleFrame`: across the line to the hand `t`, toward where the elbow falls, and square to that.
    static func poleFrame(_ t: V3, _ side: Double) -> (V3, V3) {
        let down = V3(pole.x * side, pole.y, pole.z)
        var p = sub(down, mul(t, dot(down, t)))
        if len(p) < 1e-4 { p = sub(V3(side, 0, 0), mul(t, t.x * side)) }
        let n = norm(p)
        return (n, cross(t, n))
    }

    /// `arm3DAimBones`: the two bones that put the hand where `aim` wants it, on `side` (1 the picture's right, −1 its
    /// left): `(du, df)`.
    static func aimBones(_ aim: Aim, side: Double, upper: Double, fore: Double) -> (V3, V3) {
        let reach = upper + fore
        let t = V3(aim.out * side * reach, -aim.up * reach, aim.forward * reach)
        let far = len(t)
        let c = Swift.min(reach, Swift.max(abs(upper - fore) + reach * 1e-3, far))
        let dir = far < 1e-6 ? V3(0, 1, 0) : mul(t, 1 / far)
        let (p, q) = poleFrame(dir, side)
        let n = add(mul(p, cos(aim.swivel)), mul(q, sin(aim.swivel)))
        let cosA = clamp((upper * upper + c * c - fore * fore) / (2 * upper * c), -1, 1)
        let sinA = (1 - cosA * cosA).squareRoot()
        let e = add(mul(dir, upper * cosA), mul(n, upper * sinA))
        return (norm(e), norm(sub(mul(dir, c), e)))
    }

    /// `arm3DAimOf`: the aim two bones make (`hand` none).
    static func aimOf(_ du: V3, _ df: V3, side: Double, upper: Double, fore: Double) -> Aim {
        let reach = upper + fore
        let e = mul(du, upper)
        let w = add(e, mul(df, fore))
        let far = len(w)
        let dir = far < 1e-6 ? V3(0, 1, 0) : mul(w, 1 / far)
        let (p, q) = poleFrame(dir, side)
        let n = sub(e, mul(dir, dot(e, dir)))
        let swivel = len(n) < 1e-6 ? 0 : atan2(dot(n, q), dot(n, p))
        return Aim(out: w.x * side / reach, up: -w.y / reach, forward: w.z / reach, swivel: swivel, hand: nil)
    }

    /// `VIEWER`: how far off you stand, in arm lengths: a hand reached toward you grows as if seen from there.
    fileprivate static let viewer = 3.5

    /// `arm3DAimHand`: a drawn hand (from its wrist, forearm along `drawn`) on a forearm along `df`, turned in the
    /// picture's plane as the forearm is seen to turn and larger the nearer it comes; `turned` the turn it had last.
    /// Gives the hand and its turn.
    static func aimHand(_ hand: [V3], drawn: V3, df: V3, depth: Double, turned: Double) -> ([V3], Double) {
        let seen = hypot(df.x, df.y)
        var turn = turned
        if seen > 1e-3 && hypot(drawn.x, drawn.y) > 1e-3 {
            turn = atan2(df.y, df.x) - atan2(drawn.y, drawn.x)
            turn += tau * jsRound((turned - turn) / tau)
        }
        let by = turn * smoothstep(0.2, 0.55, seen)
        let size = clamp(viewer / (viewer - depth), 0.75, 1.6)
        return (hand.map { mul(spin($0, by), size) }, turn)
    }

    /// `arm3DCarryHand`: a modelled hand turned with the forearm as a hand on an arm is, by way of toward you, and larger
    /// the nearer it comes.
    static func carryHand(_ hand: [V3], drawn: V3, df: V3, depth: Double) -> [V3] {
        let mid = norm(add(add(drawn, df), V3(0, 0, 0.6)))
        let size = clamp(viewer / (viewer - depth), 0.75, 1.6)
        return hand.map { mul(carry(carry($0, drawn, mid), mid, df), size) }
    }

    /// `HELD_REACH`, `HELD_SWIVEL`: the furthest a gesture is held off where it is drawn: arm lengths each way, and the
    /// elbow's turn (radians).
    fileprivate static let heldReach = 0.25, heldSwivel = 0.5

    /// `Arm3DHeld`: where a gesture holds the hand off where it is drawn (`armVariant.held`): the arm's bones as drawn and
    /// as held, and the aim that holds it there.
    struct HeldOff: Sendable {
        var drawn, held: (du: V3, df: V3)
        var aim: Aim
    }

    /// `arm3DHeldOff`: `off`, as the package has it, from the bones as drawn; none where there is none, or it is not
    /// numbers. One further than it may be is taken as far as it may.
    static func heldOff(_ off: JSONValue?, drawn: (du: V3, df: V3), side: Double, upper: Double, fore: Double) -> HeldOff? {
        guard case .object(let fields)? = off else { return nil }
        func of(_ key: String, _ missing: Double? = nil) -> Double? {
            guard let value = fields[key] else { return missing }
            return value.finiteNumber
        }
        guard let out = of("out"), let up = of("up"), let forward = of("forward", 0), let swivel = of("swivel", 0) else { return nil }
        if out == 0 && up == 0 && forward == 0 && swivel == 0 { return nil }
        let at = aimOf(drawn.du, drawn.df, side: side, upper: upper, fore: fore)
        let aim = Aim(out: at.out + clamp(out, -heldReach, heldReach), up: at.up + clamp(up, -heldReach, heldReach),
                      forward: at.forward + clamp(forward, -heldReach, heldReach), swivel: at.swivel + clamp(swivel, -heldSwivel, heldSwivel), hand: nil)
        let (du, df) = aimBones(aim, side: side, upper: upper, fore: fore)
        return HeldOff(drawn: drawn, held: (du, df), aim: aim)
    }

    /// `arm3DBared`: how far to a bust's gesture layer is faded out, `dt` on from `before`: what it draws under the arm is
    /// there to be covered, and an arm put elsewhere (`put`: held off its drawing, or aimed) uncovers it. By how far the
    /// elbow (`e`) is, as seen, off the way from where the arm hangs to where it is drawn, of the upper arm; else it only
    /// fades back in.
    static func bared(_ before: Double, elbow e: V3, hangs: V3, drawn: V3, upper: Double, put: Bool, dt: Double) -> Double {
        if !put && before <= 0 { return 0 }
        let ux = drawn.x - hangs.x, uy = drawn.y - hangs.y
        let vx = e.x - hangs.x, vy = e.y - hangs.y
        let along = clamp((vx * ux + vy * uy) / fmax(ux * ux + uy * uy, 1e-9), 0, 1)
        let to: Double = len(V3(vx - ux * along, vy - uy * along, 0)) > upper * (before > 0 ? 0.04 : 0.06) ? 1 : 0
        let step = dt / 0.1
        return fmax(before - step, fmin(put ? before + step : before, to))
    }

    /// `arm3DHeldStance`: a gesture's own motion moved to where it is held, by as much as it is up: each bone turned as
    /// the drawn one is to the held one, and the hand with the forearm as an aim's is (a figure's, `modelled`, turned as
    /// a hand on an arm; a bust's in the picture's plane).
    static func heldStance(_ stance: Stance, _ at: HeldOff, modelled: Bool) -> Stance {
        let by = 1 - stance.hanging
        if by <= 0 { return stance }
        func turned(_ v: V3, _ a: V3, _ b: V3) -> V3 { norm(carry(v, a, norm(add(mul(a, 1 - by), mul(b, by))))) }
        var now = stance
        now.du = turned(stance.du, at.drawn.du, at.held.du)
        now.df = turned(stance.df, at.drawn.df, at.held.df)
        let rise = (now.du.z - stance.du.z) * stance.upper, reach = (now.df.z - stance.df.z) * stance.fore
        let depth = (rise + reach) / (stance.upper + stance.fore)
        now.hand = modelled ? carryHand(stance.hand, drawn: stance.df, df: now.df, depth: depth)
            : aimHand(stance.hand, drawn: stance.df, df: now.df, depth: depth, turned: 0).0
        return now
    }

    static func rotate(_ v: V3, _ r: V3) -> V3 {
        let a = len(r)
        if a < 1e-12 { return v }
        let k = mul(r, 1 / a), c = cos(a)
        return add(add(mul(v, c), mul(cross(k, v), sin(a))), mul(k, dot(k, v) * (1 - c)))
    }

    /// `turnBetween`: the turn (its axis, as long as its angle) taking direction `a` to `b`: the least, but near half a
    /// turn the way round that passes toward you.
    static func turnBetween(_ a: V3, _ b: V3) -> V3 {
        let ax = cross(a, b), sn = len(ax), co = dot(a, b)
        if sn < 1e-6 {
            if co > 0 { return .zero }
            let k = cross(a, V3(0, 0, 1))
            return mul(len(k) < 1e-6 ? V3(1, 0, 0) : norm(k), .pi)
        }
        let k = mul(ax, 1 / sn)
        let angle = atan2(sn, co)
        if angle > 2.2 && rotate(a, mul(k, angle / 2)).z < 0 { return mul(k, angle - tau) }
        return mul(k, angle)
    }

    /// `FORWARD`: how far a half turn swings out toward you on its way. `STILL`: a turn is over within this. `FASTEST`:
    /// the fastest a bone is taken to be turning as it is caught.
    fileprivate static let forward = 0.9, still = 2e-4, fastest = 14.0

    /// One bone's turn off where it is wanted, dying away like a sprung weight (`Turn`).
    struct Turn: Equatable, Sendable {
        private(set) var r = V3.zero, v = V3.zero, from = 0.0, lift = 0.0
        let omega: Double, zeta: Double
        init(omega: Double, zeta: Double) { self.omega = omega; self.zeta = zeta }

        mutating func set(_ wanted: V3, _ now: V3, _ turning: V3) {
            r = turnBetween(wanted, now)
            let speed = len(turning)
            v = speed > fastest ? mul(turning, fastest / speed) : turning
            from = len(r)
            let half = (1 - cos(Swift.min(from, .pi))) / 2
            lift = forward * (half * half)
        }

        mutating func step(_ dt: Double) {
            let h = dt / 4
            for _ in 0..<4 {
                let pull = mul(r, -(omega * omega)), damp = mul(v, -2 * zeta * omega)
                v = add(v, mul(add(pull, damp), h))
                r = add(r, mul(v, h))
            }
        }

        func on(_ wanted: V3) -> V3 {
            let a = len(r)
            if a < 1e-12 { return wanted }
            let d = rotate(wanted, r)
            if lift < 1e-4 { return d }
            let s = sin(.pi * Swift.min(a / from, 1))
            return norm(add(d, V3(0, 0, lift * s * s)))
        }

        func left() -> Double { from < 0.02 ? 0 : Swift.min(len(r) / from, 1) }

        var isStill: Bool { len(r) < still && len(v) < still * 10 }

        mutating func clear() { r = .zero; v = .zero; from = 0; lift = 0 }
    }

    /// `LEAST`: the least a change takes. `HAND`: what a hand takes to turn into the next in its own time.
    fileprivate static let least = 0.15, handTime = 0.3

    /// `Arm3DTransit`: takes the arm from wherever it is to wherever it is next wanted, with no stop between, each bone a
    /// sprung weight, the hand turning from the one into the other meanwhile.
    struct Transit: Equatable, Sendable {
        private(set) var upper = Turn(omega: tau * 1.35, zeta: 0.85)
        private(set) var fore = Turn(omega: tau * 1.1, zeta: 0.68)
        private(set) var from: Stance?
        private(set) var since = 0.0
        private(set) var now: Stance?
        private(set) var turning = (V3.zero, V3.zero)
        /// The hand turns into the next one in its own time, not the bones' (`handInTime`).
        var handInTime = false

        static func == (a: Transit, b: Transit) -> Bool {
            a.upper == b.upper && a.fore == b.fore && a.from == b.from && a.since == b.since && a.now == b.now
                && a.turning == b.turning && a.handInTime == b.handInTime
        }

        /// Nothing of an earlier stance left in the arm.
        var idle: Bool { from == nil }

        var leastNow: Double { handInTime ? handTime : least }

        /// How much of what it left is still in the arm (1 just left, 0 arrived).
        func left() -> Double {
            if from == nil { return 0 }
            return Swift.min(Swift.max(Swift.max(upper.left(), fore.left()), 1 - since / leastNow), 1)
        }

        /// `retarget`: from now the arm is wanted as `wanted`, from where it last was.
        mutating func retarget(_ wanted: Stance) {
            guard let now else { return }
            upper.set(wanted.du, now.du, turning.0)
            fore.set(wanted.df, now.df, turning.1)
            from = now
            since = 0
        }

        /// `pose`: the arm this frame, `dt` on, wanted as `wanted`.
        mutating func pose(_ wanted: Stance, _ dt: Double) -> Stance {
            var out = wanted
            if let from {
                upper.step(dt)
                fore.step(dt)
                since += dt
                if upper.isStill && fore.isStill && since >= leastNow {
                    self.from = nil
                    upper.clear()
                    fore.clear()
                } else {
                    let m = smoothstep(0, 1, left())
                    // In its own time the hand is the next one, but onto her own drawn hand it turns with the bones;
                    // its fingers in their own time either way.
                    let own = smoothstep(0, 1, Swift.max(1 - since / handTime, 0))
                    let h = handInTime && wanted.handRest <= from.handRest ? own : m
                    let g = handInTime ? own : h
                    let df = fore.on(wanted.df)
                    let next = handInTime ? wanted.hand.map { carry($0, wanted.df, df) } : wanted.hand
                    let last = from.hand.map { carry($0, from.df, df) }
                    out = Stance(du: upper.on(wanted.du), df: df, upper: wanted.upper + (from.upper - wanted.upper) * m,
                                 fore: wanted.fore + (from.fore - wanted.fore) * m, hand: blendHands(next, last, g),
                                 handRest: wanted.handRest + (from.handRest - wanted.handRest) * h,
                                 hanging: wanted.hanging + (from.hanging - wanted.hanging) * m)
                }
            }
            if let last = now, dt > 0 {
                turning = (mul(cross(last.du, out.du), 1 / dt), mul(cross(last.df, out.df), 1 / dt))
            }
            now = out
            return out
        }
    }
}
