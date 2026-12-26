import Foundation
import simd

/// What a bust gesture's picture of the body keeps of the portrait's hanging sleeve, hung with the modelled arm
/// (`arm3dHung.ts`).
extension Arm3D {
    /// `arm3DBoneCarry`: how the bone from `a` to `b` is carried to where that runs from `c` to `d`, as (cos, sin, x, y).
    static func boneCarry(_ a: V3, _ b: V3, _ c: V3, _ d: V3) -> SIMD4<Double> {
        let ux = b.x - a.x, uy = b.y - a.y
        let vx = d.x - c.x, vy = d.y - c.y
        let n0 = ux * ux + uy * uy, n = n0 == 0 ? 1 : n0
        let cos = (ux * vx + uy * vy) / n
        let sin = (ux * vy - uy * vx) / n
        return SIMD4(cos, sin, c.x - a.x * cos + a.y * sin, c.y - a.x * sin - a.y * cos)
    }

    /// `arm3DBoneBorne`: a point beside the bone from `a` to `b` where that runs from `c` to `d`: as far along it for its
    /// length, and as far off it as before.
    static func boneBorne(_ a: V3, _ b: V3, _ c: V3, _ d: V3, _ p: P2) -> P2 {
        let ux = b.x - a.x, uy = b.y - a.y
        let vx = d.x - c.x, vy = d.y - c.y
        let px = p.x - a.x, py = p.y - a.y
        let uu: Double = ux * ux + uy * uy, vv: Double = vx * vx + vy * vy
        let both = (uu * vv).squareRoot()
        let along: Double = (px * ux + py * uy) / (uu == 0 ? 1 : uu)
        let off: Double = (ux * py - uy * px) / (both == 0 ? 1 : both)
        return P2(c.x + vx * along - vy * off, c.y + vy * along + vx * off)
    }

    /// `arm3DUpperSide`: which side of the elbow's middle a point of the canvas lies, `n·p + c` over 0 on the upper arm's,
    /// under on the forearm's, as (nx, ny, c). Of an arm folded onto itself, neither.
    static func upperSide(_ s: V3, _ e: V3, _ w: V3) -> V3 {
        func long(_ to: V3) -> Double { let l = hypot(to.x - e.x, to.y - e.y); return l == 0 ? 1 : l }
        let u = long(s), f = long(w)
        let x = (s.x - e.x) / u - (w.x - e.x) / f
        let y = (s.y - e.y) / u - (w.y - e.y) / f
        let n = hypot(x, y)
        if n < 0.01 { return .zero }
        return V3(x / n, y / n, -(x * e.x + y * e.y) / n)
    }

    /// `arm3DAway`: how far a bust's arm at `pose` is from its gesture's drawing: its hand from where that is (there it is
    /// laid on with all the drawing has about it, elsewhere alone); and its forearm from the way it goes from the hand there,
    /// whatever way the hand is turned in the picture (as drawn, the wrist is the drawn one). `exact`: how
    /// near the drawing it is held; `hanging`: how far it hangs, where it is neither. None of a figure's.
    static func away(_ shape: Shape, drawn: [V3], _ pose: Pose, exact: Double, hanging: Double) -> P2 {
        guard shape.flatHand else { return .zero }
        // (Let down, a forearm's angle to its hand passes the drawn one by chance: its picture stays off, once off.)
        let up = smoothstep(0, 0.1, 1 - hanging)
        let a = sub(drawn[9], drawn[0]), b = sub(pose.hand[9], pose.hand[0])
        let turn = atan2(a.x * b.y - a.y * b.x, a.x * b.x + a.y * b.y)
        let c = cos(turn), s = sin(turn)
        let was = norm(sub(shape.raised.w, shape.raised.e))
        let there = V3(c * was.x - s * was.y, s * was.x + c * was.y, was.z)
        let off = len(sub(norm(sub(pose.w, pose.e)), there))
        return P2(up * (1 - smoothstep(0, 0.5, exact)), up * max(smoothstep(0.5, 0.75, off), smoothstep(0, 0.1, hanging)))
    }

    /// `arm3DHungSleeve`: a point of the layer (`rest`, drawn at `at` before her body's lean) with the arm as it hangs now
    /// (`now`, on the canvas), from where the portrait hung it (`was`); the shoulder stays the body's. `share`: how much of
    /// the way (the arm hanging, 1; raised, 0). `placed`: where her body's lean puts a point. None where it stays.
    static func hungPoint(_ rest: P2, at: P2, was: Bones, now: Bones, share: Double, placed: (V3) -> V3) -> P2? {
        let ux = was.e.x - was.s.x, uy = was.e.y - was.s.y
        let n0 = ux * ux + uy * uy, n = n0 == 0 ? 1 : n0
        let dx: Double = rest.x - was.s.x, dy: Double = rest.y - was.s.y
        let along: Double = (dx * ux + dy * uy) / n
        let k = share * smoothstep(0, 0.25, along)
        if k <= 0 { return nil }
        let low = smoothstep(0.85, 1.15, along)
        let upper = boneBorne(was.s, was.e, now.s, now.e, rest)
        let fore = boneBorne(was.e, was.w, now.e, now.w, rest)
        let to = P2(upper.x + (fore.x - upper.x) * low, upper.y + (fore.y - upper.y) * low)
        var p = to
        for _ in 0..<5 {
            let q = placed(V3(p.x, p.y, 0))
            p = P2(p.x + to.x - q.x, p.y + to.y - q.y)
        }
        return P2(at.x + (p.x - at.x) * k, at.y + (p.y - at.y) * k)
    }
}
