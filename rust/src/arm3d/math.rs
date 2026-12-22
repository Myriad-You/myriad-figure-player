//! Small 3D vector helpers for the modelled gesture arm, x right, y down, z toward you
//! (`arm3dMath.ts`).

pub(crate) type V3 = [f64; 3];

pub(crate) fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

pub(crate) fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub(crate) fn mul(a: V3, k: f64) -> V3 {
    [a[0] * k, a[1] * k, a[2] * k]
}

pub(crate) fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub(crate) fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

/// `Math.hypot` of three: as JavaScript's, which scales to avoid overflow.
pub(crate) fn len(a: V3) -> f64 {
    hypot3(a[0], a[1], a[2])
}

/// `Math.hypot(x, y, z)` as V8 computes it (largest component scaled out, Kahan-summed), so the
/// last bits agree with the web's.
pub(crate) fn hypot3(x: f64, y: f64, z: f64) -> f64 {
    let (x, y, z) = (x.abs(), y.abs(), z.abs());
    let max = x.max(y).max(z);
    if max == f64::INFINITY {
        return f64::INFINITY;
    }
    if max == 0.0 || max.is_nan() {
        return if x.is_nan() || y.is_nan() || z.is_nan() { f64::NAN } else { 0.0 };
    }
    let (mut sum, mut compensation) = (0.0f64, 0.0f64);
    for v in [x, y, z] {
        let r = v / max;
        let summand = r * r - compensation;
        let preliminary = sum + summand;
        compensation = (preliminary - sum) - summand;
        sum = preliminary;
    }
    sum.sqrt() * max
}

pub(crate) fn norm(a: V3) -> V3 {
    let l = len(a);
    mul(a, 1.0 / if l == 0.0 { 1.0 } else { l })
}

pub(crate) fn lerp(a: V3, b: V3, t: f64) -> V3 {
    add(a, mul(sub(b, a), t))
}

/// `Math.min`, `Math.max`: NaN if either is (Rust's `min`/`max` drop it).
pub(crate) fn js_min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() { f64::NAN } else { a.min(b) }
}

pub(crate) fn js_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() { f64::NAN } else { a.max(b) }
}

pub(crate) fn smoothstep(e0: f64, e1: f64, x: f64) -> f64 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Between two unit directions along the great circle.
pub(crate) fn slerp(a: V3, b: V3, t: f64) -> V3 {
    let c = dot(a, b).clamp(-1.0, 1.0);
    if c > 0.9995 {
        return norm(lerp(a, b, t));
    }
    let th = c.acos();
    let s = th.sin();
    add(mul(a, ((1.0 - t) * th).sin() / s), mul(b, (t * th).sin() / s))
}

/// `v` turned by the least turn that takes direction `a` to direction `b`.
pub(crate) fn carry(v: V3, a: V3, b: V3) -> V3 {
    let ax = cross(a, b);
    let sn = len(ax);
    let co = dot(a, b);
    if sn < 1e-9 {
        return v;
    }
    let k = mul(ax, 1.0 / sn);
    add(add(mul(v, co), mul(cross(k, v), sn)), mul(k, dot(k, v) * (1.0 - co)))
}

/// `v` turned about the view axis (z) by `a`, in the picture's plane.
pub(crate) fn spin(v: V3, a: f64) -> V3 {
    [v[0] * a.cos() - v[1] * a.sin(), v[0] * a.sin() + v[1] * a.cos(), v[2]]
}

/// A cubic B-spline: near the points, not through them.
pub(crate) fn bspline(p0: V3, p1: V3, p2: V3, p3: V3, u: f64) -> V3 {
    let a = (1.0 - u).powi(3);
    let b = 3.0 * u.powi(3) - 6.0 * u.powi(2) + 4.0;
    let c = -3.0 * u.powi(3) + 3.0 * u.powi(2) + 3.0 * u + 1.0;
    let d = u.powi(3);
    std::array::from_fn(|i| (p0[i] * a + p1[i] * b + p2[i] * c + p3[i] * d) / 6.0)
}

/// Catmull–Rom: through the points.
pub(crate) fn catmull(p0: V3, p1: V3, p2: V3, p3: V3, t: f64) -> V3 {
    let (t2, t3) = (t * t, t * t * t);
    let f = |a: f64, b: f64, c: f64, d: f64| 0.5 * (2.0 * b + (-a + c) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t2 + (-a + 3.0 * b - 3.0 * c + d) * t3);
    std::array::from_fn(|i| f(p0[i], p1[i], p2[i], p3[i]))
}

/// `similarity2D`: the turn, scale and shift taking points `from` nearest to `to` in x, y (least
/// squares), as its two rows; none for points all in one place.
pub(crate) fn similarity2d(from: &[V3], to: &[V3]) -> Option<[V3; 2]> {
    let n = from.len().min(to.len());
    if n == 0 {
        return None;
    }
    let nf = n as f64;
    let (mut fx, mut fy, mut tx, mut ty) = (0.0, 0.0, 0.0, 0.0);
    for i in 0..n {
        fx += from[i][0] / nf;
        fy += from[i][1] / nf;
        tx += to[i][0] / nf;
        ty += to[i][1] / nf;
    }
    let (mut along, mut across, mut spread) = (0.0, 0.0, 0.0);
    for i in 0..n {
        let (ax, ay, bx, by) = (from[i][0] - fx, from[i][1] - fy, to[i][0] - tx, to[i][1] - ty);
        along += ax * bx + ay * by;
        across += ax * by - ay * bx;
        spread += ax * ax + ay * ay;
    }
    if spread <= 0.0 {
        return None;
    }
    let (a, b) = (along / spread, across / spread);
    Some([[a, -b, tx - a * fx + b * fy], [b, a, ty - b * fx - a * fy]])
}

/// `handExactness`: how nearly the hand is in the drawn shape on screen, turned whole in the
/// picture's plane (1 within `full` trial pixels, 0 from `none`); `flat`, larger or smaller too, as far as a drawn hand
/// is made so (`aim_hand`).
pub(crate) fn hand_exactness(drawn: &[V3], hand: &[V3], px: f64, full: f64, none: f64, flat: bool) -> f64 {
    let rel = |h: &[V3], i: usize| [h[i][0] - h[0][0], h[i][1] - h[0][1]];
    let (mut sx, mut sc, mut own) = (0.0f64, 0.0f64, 0.0f64);
    for i in 1..drawn.len() {
        let ([ax, ay], [bx, by]) = (rel(drawn, i), rel(hand, i));
        sc += ax * bx + ay * by;
        sx += ax * by - ay * bx;
        own += ax * ax + ay * ay;
    }
    let th = sx.atan2(sc);
    let size = if flat { (sx.hypot(sc) / own.max(1e-6)).clamp(0.75, 1.6) } else { 1.0 };
    let (co, si) = (th.cos() * size, th.sin() * size);
    let mut worst: f64 = 0.0;
    for i in 1..drawn.len() {
        let ([ax, ay], [bx, by]) = (rel(drawn, i), rel(hand, i));
        worst = worst.max((bx - (co * ax - si * ay)).hypot(by - (si * ax + co * ay)) / px);
    }
    1.0 - ((worst - full) / (none - full)).clamp(0.0, 1.0)
}

/// `HAND_CHAINS`: COCO-WholeBody's hand, the thumb and four fingers each from the wrist (0) to its tip.
pub(crate) const HAND_CHAINS: [[usize; 5]; 5] = [[0, 1, 2, 3, 4], [0, 5, 6, 7, 8], [0, 9, 10, 11, 12], [0, 13, 14, 15, 16], [0, 17, 18, 19, 20]];
