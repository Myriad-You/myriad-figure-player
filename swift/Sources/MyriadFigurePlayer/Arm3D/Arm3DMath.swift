import Foundation

/// Her gesture arms as a 3D model (`arm3d*.ts`; rust/src/arm3d): measured at import from the gesture's picture and the
/// portrait (`Anime25DArmModel`), each side's arm is a tube of sleeve with a hand of bones, posed between hanging and the
/// gesture, the drawings only its textures. Ported file for file from the reference player's `src/anime25drig` by way of
/// the Rust port, each checked against that runtime (rust/fixtures/arm3d-oracle.json, written by
/// rust/scripts/arm3d-oracle.ts). Built up bottom first; nothing here draws yet.
enum Arm3D {}

/// Small 3D vector helpers for the modelled gesture arm, x right, y down, z toward you (`arm3dMath.ts`). Each written
/// out component by component in the reference's order, so the last bits agree with it.
extension Arm3D {
    typealias V3 = SIMD3<Double>
    typealias P2 = SIMD2<Double>
    /// `Math.PI * 2`.
    static let tau = 2 * Double.pi

    static func add(_ a: V3, _ b: V3) -> V3 { V3(a.x + b.x, a.y + b.y, a.z + b.z) }
    static func sub(_ a: V3, _ b: V3) -> V3 { V3(a.x - b.x, a.y - b.y, a.z - b.z) }
    static func mul(_ a: V3, _ k: Double) -> V3 { V3(a.x * k, a.y * k, a.z * k) }
    static func dot(_ a: V3, _ b: V3) -> Double { a.x * b.x + a.y * b.y + a.z * b.z }
    static func cross(_ a: V3, _ b: V3) -> V3 {
        let x = a.y * b.z - a.z * b.y, y = a.z * b.x - a.x * b.z, z = a.x * b.y - a.y * b.x
        return V3(x, y, z)
    }
    /// `Math.hypot` of three: as JavaScript's, which scales to avoid overflow.
    static func len(_ a: V3) -> Double { hypot3(a.x, a.y, a.z) }

    /// `Math.hypot(x, y, z)` as V8 computes it (largest component scaled out, Kahan-summed), so the last bits agree
    /// with the reference's.
    static func hypot3(_ x: Double, _ y: Double, _ z: Double) -> Double {
        let x = abs(x), y = abs(y), z = abs(z)
        // (f64::max as Rust has it, a NaN giving way to the other: an infinity anywhere wins, as in V8.)
        func most(_ a: Double, _ b: Double) -> Double { a.isNaN ? b : b.isNaN ? a : Swift.max(a, b) }
        let most = most(most(x, y), z)
        if most == .infinity { return .infinity }
        if most == 0 || most.isNaN { return x.isNaN || y.isNaN || z.isNaN ? .nan : 0 }
        var sum = 0.0, compensation = 0.0
        func add(_ v: Double) {
            let r = v / most
            let summand = r * r - compensation
            let preliminary = sum + summand
            compensation = (preliminary - sum) - summand
            sum = preliminary
        }
        add(x); add(y); add(z)
        return sum.squareRoot() * most
    }

    static func norm(_ a: V3) -> V3 {
        let l = len(a)
        return mul(a, 1 / (l == 0 ? 1 : l))
    }
    static func lerp(_ a: V3, _ b: V3, _ t: Double) -> V3 { add(a, mul(sub(b, a), t)) }

    /// `clamp` as the reference's `Math.min(Math.max(x, lo), hi)` (and Rust's `f64::clamp`): NaN stays NaN.
    static func clamp(_ x: Double, _ lo: Double, _ hi: Double) -> Double { x < lo ? lo : x > hi ? hi : x }

    static func smoothstep(_ e0: Double, _ e1: Double, _ x: Double) -> Double {
        let t = clamp((x - e0) / (e1 - e0), 0, 1)
        return t * t * (3 - 2 * t)
    }

    /// Between two unit directions along the great circle.
    static func slerp(_ a: V3, _ b: V3, _ t: Double) -> V3 {
        let c = clamp(dot(a, b), -1, 1)
        if c > 0.9995 { return norm(lerp(a, b, t)) }
        let th = acos(c), s = sin(th)
        return add(mul(a, sin((1 - t) * th) / s), mul(b, sin(t * th) / s))
    }

    /// `v` turned by the least turn that takes direction `a` to direction `b`.
    static func carry(_ v: V3, _ a: V3, _ b: V3) -> V3 {
        let ax = cross(a, b), sn = len(ax), co = dot(a, b)
        if sn < 1e-9 { return v }
        let k = mul(ax, 1 / sn)
        return add(add(mul(v, co), mul(cross(k, v), sn)), mul(k, dot(k, v) * (1 - co)))
    }

    /// `v` turned about the view axis (z) by `a`, in the picture's plane.
    static func spin(_ v: V3, _ a: Double) -> V3 {
        let c = cos(a), s = sin(a)
        return V3(v.x * c - v.y * s, v.x * s + v.y * c, v.z)
    }

    /// A cubic B-spline: near the points, not through them.
    static func bspline(_ p0: V3, _ p1: V3, _ p2: V3, _ p3: V3, _ u: Double) -> V3 {
        let u2 = u * u, u3 = u * u * u
        let a = (1 - u) * (1 - u) * (1 - u)
        let b = 3 * u3 - 6 * u2 + 4
        let c = -3 * u3 + 3 * u2 + 3 * u + 1
        let d = u3
        func at(_ i: Int) -> Double { (p0[i] * a + p1[i] * b + p2[i] * c + p3[i] * d) / 6 }
        return V3(at(0), at(1), at(2))
    }

    /// Catmull–Rom: through the points.
    static func catmull(_ p0: V3, _ p1: V3, _ p2: V3, _ p3: V3, _ t: Double) -> V3 {
        let t2 = t * t, t3 = t * t * t
        func f(_ a: Double, _ b: Double, _ c: Double, _ d: Double) -> Double {
            let one = 2 * b + (-a + c) * t
            let two = (2 * a - 5 * b + 4 * c - d) * t2
            let three = (-a + 3 * b - 3 * c + d) * t3
            return 0.5 * (one + two + three)
        }
        return V3(f(p0.x, p1.x, p2.x, p3.x), f(p0.y, p1.y, p2.y, p3.y), f(p0.z, p1.z, p2.z, p3.z))
    }

    /// `similarity2D`: the turn, scale and shift taking points `from` nearest to `to` in x, y (least squares), as its
    /// two rows; none for points all in one place.
    static func similarity2D(_ from: [V3], _ to: [V3]) -> (V3, V3)? {
        let n = Swift.min(from.count, to.count)
        if n == 0 { return nil }
        let nf = Double(n)
        var fx = 0.0, fy = 0.0, tx = 0.0, ty = 0.0
        for i in 0..<n {
            fx += from[i].x / nf; fy += from[i].y / nf
            tx += to[i].x / nf; ty += to[i].y / nf
        }
        var along = 0.0, across = 0.0, spread = 0.0
        for i in 0..<n {
            let ax = from[i].x - fx, ay = from[i].y - fy, bx = to[i].x - tx, by = to[i].y - ty
            along += ax * bx + ay * by
            across += ax * by - ay * bx
            spread += ax * ax + ay * ay
        }
        if spread <= 0 { return nil }
        let a = along / spread, b = across / spread
        return (V3(a, -b, tx - a * fx + b * fy), V3(b, a, ty - b * fx - a * fy))
    }

    /// `handExactness`: how nearly the hand is in the drawn shape on screen, turned whole in the picture's plane (1
    /// within `full` trial pixels, 0 from `none`); `flat`, larger or smaller too, as far as a drawn hand is made so
    /// (`aimHand`).
    static func handExactness(_ drawn: [V3], _ hand: [V3], px: Double, full: Double, none: Double, flat: Bool = false) -> Double {
        func rel(_ h: [V3], _ i: Int) -> P2 { P2(h[i].x - h[0].x, h[i].y - h[0].y) }
        var sx = 0.0, sc = 0.0, own = 0.0
        for i in 1..<Swift.max(1, drawn.count) {
            let a = rel(drawn, i), b = rel(hand, i)
            sc += a.x * b.x + a.y * b.y
            sx += a.x * b.y - a.y * b.x
            own += a.x * a.x + a.y * a.y
        }
        let th = atan2(sx, sc)
        let size = flat ? clamp(hypot(sx, sc) / Swift.max(1e-6, own), 0.75, 1.6) : 1
        let co = cos(th) * size, si = sin(th) * size
        var worst = 0.0
        for i in 1..<Swift.max(1, drawn.count) {
            let a = rel(drawn, i), b = rel(hand, i)
            worst = Swift.max(worst, hypot(b.x - (co * a.x - si * a.y), b.y - (si * a.x + co * a.y)) / px)
        }
        return 1 - clamp((worst - full) / (none - full), 0, 1)
    }

    /// `HAND_CHAINS`: COCO-WholeBody's hand, the thumb and four fingers each from the wrist (0) to its tip.
    static let handChains: [[Int]] = [[0, 1, 2, 3, 4], [0, 5, 6, 7, 8], [0, 9, 10, 11, 12], [0, 13, 14, 15, 16], [0, 17, 18, 19, 20]]

    /// `Math.round`: half up.
    static func jsRound(_ x: Double) -> Double { (x + 0.5).rounded(.down) }
}
