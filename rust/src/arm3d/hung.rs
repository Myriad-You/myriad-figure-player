//! What a bust gesture's picture of the body keeps of the portrait's hanging sleeve, hung with the modelled arm
//! (`arm3dHung.ts`).

use super::math::{V3, smoothstep};

/// An arm's bones on the canvas: shoulder, elbow, wrist.
pub(crate) type Bones = [V3; 3];

/// `arm3DBoneCarry`: how the bone from `a` to `b` is carried to where that runs from `c` to `d`, as (cos, sin, x, y).
pub(crate) fn bone_carry(a: V3, b: V3, c: V3, d: V3) -> [f64; 4] {
    let (ux, uy) = (b[0] - a[0], b[1] - a[1]);
    let (vx, vy) = (d[0] - c[0], d[1] - c[1]);
    let n = { let n = ux * ux + uy * uy; if n == 0.0 { 1.0 } else { n } };
    let cos = (ux * vx + uy * vy) / n;
    let sin = (ux * vy - uy * vx) / n;
    [cos, sin, c[0] - a[0] * cos + a[1] * sin, c[1] - a[0] * sin - a[1] * cos]
}

/// `arm3DBoneBorne`: a point beside the bone from `a` to `b` where that runs from `c` to `d`: as far along it for its
/// length, and as far off it as before.
pub(crate) fn bone_borne(a: V3, b: V3, c: V3, d: V3, p: [f64; 2]) -> [f64; 2] {
    let (ux, uy) = (b[0] - a[0], b[1] - a[1]);
    let (vx, vy) = (d[0] - c[0], d[1] - c[1]);
    let (px, py) = (p[0] - a[0], p[1] - a[1]);
    let some = |n: f64| if n == 0.0 { 1.0 } else { n };
    let along = (px * ux + py * uy) / some(ux * ux + uy * uy);
    let off = (ux * py - uy * px) / some(((ux * ux + uy * uy) * (vx * vx + vy * vy)).sqrt());
    [c[0] + vx * along - vy * off, c[1] + vy * along + vx * off]
}

/// `arm3DUpperSide`: which side of the elbow's middle a point of the canvas lies, `n·p + c` over 0 on the upper arm's, under
/// on the forearm's, as [nx, ny, c]. Of an arm folded onto itself, neither.
pub(crate) fn upper_side(s: V3, e: V3, w: V3) -> [f64; 3] {
    let long = |to: V3| { let l = (to[0] - e[0]).hypot(to[1] - e[1]); if l == 0.0 { 1.0 } else { l } };
    let (u, f) = (long(s), long(w));
    let x = (s[0] - e[0]) / u - (w[0] - e[0]) / f;
    let y = (s[1] - e[1]) / u - (w[1] - e[1]) / f;
    let n = x.hypot(y);
    if n < 0.01 {
        return [0.0; 3];
    }
    [x / n, y / n, -(x * e[0] + y * e[1]) / n]
}

/// `arm3DHungSleeve`: a point of the layer (`rest`, drawn at `at` before her body's lean) with the arm as it hangs now
/// (`now`, on the canvas), from where the portrait hung it (`was`); the shoulder stays the body's. `share`: how much of
/// the way (the arm hanging, 1; raised, 0). `placed`: where her body's lean puts a point.
pub(crate) fn hung_point(rest: [f64; 2], at: [f64; 2], was: &Bones, now: &Bones, share: f64, placed: &dyn Fn([f64; 2]) -> [f64; 2]) -> [f64; 2] {
    let [s, e, w] = *was;
    let (ux, uy) = (e[0] - s[0], e[1] - s[1]);
    let n = { let n = ux * ux + uy * uy; if n == 0.0 { 1.0 } else { n } };
    let [x, y] = rest;
    let along = ((x - s[0]) * ux + (y - s[1]) * uy) / n;
    let k = share * smoothstep(0.0, 0.25, along);
    if k <= 0.0 {
        return at;
    }
    let low = smoothstep(0.85, 1.15, along);
    let upper = bone_borne(s, e, now[0], now[1], rest);
    let fore = bone_borne(e, w, now[1], now[2], rest);
    let to = [upper[0] + (fore[0] - upper[0]) * low, upper[1] + (fore[1] - upper[1]) * low];
    let mut p = to;
    for _ in 0..5 {
        let q = placed(p);
        p = [p[0] + to[0] - q[0], p[1] + to[1] - q[1]];
    }
    [at[0] + (p[0] - at[0]) * k, at[1] + (p[1] - at[1]) * k]
}
