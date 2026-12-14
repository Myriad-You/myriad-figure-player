//! A drawing's outline, for meshing a garment along it (garmentOutline.ts; `garment_mesh`): how far each pixel is
//! from the drawing, the loops round it, and those loops as a few points evenly spaced. Everything is in the layer's
//! own pixels.
//!
//! Values follow the reference player's arithmetic, operation for operation, so that one drawing gives the same
//! points to the bit on every machine: its `Float32Array`s are `f32` here and the rest `f64`, `Math.hypot` is its own
//! (`js_hypot`), and `Math.atan2` is the reference runtime's (`js_atan2`: fdlibm's, which a platform's `atan2` may
//! part from in the last bit). What is measured is finite (pixels), where `f64::min` and `f64::max` are
//! `Math.min` and `Math.max`.

use std::f64::consts::{PI, SQRT_2};

use crate::glint::js_hypot;

/// A point, `[x, y]` in layer pixels.
pub(crate) type Point = [f64; 2];

/// A turn sharper than this (radians) keeps its point on the outline.
const CORNER: f64 = 0.6;

/// `Math.round`: half rounds toward +∞.
fn js_round(x: f64) -> f64 {
    let r = x.floor();
    if x - r >= 0.5 { r + 1.0 } else { r }
}

/// fdlibm's `atan` (s_atan.c), as the reference runtime computes `Math.atan`.
fn js_atan(x: f64) -> f64 {
    const HI: [u64; 4] = [0x3FDD_AC67_0561_BB4F, 0x3FE9_21FB_5444_2D18, 0x3FEF_730B_D281_F69B, 0x3FF9_21FB_5444_2D18];
    const LO: [u64; 4] = [0x3C7A_2B7F_222F_65E2, 0x3C81_A626_3314_5C07, 0x3C70_0788_7AF0_CBBD, 0x3C91_A626_3314_5C07];
    const T: [u64; 11] = [
        0x3FD5_5555_5555_550D,
        0xBFC9_9999_9998_EBC4,
        0x3FC2_4924_9200_83FF,
        0xBFBC_71C6_FE23_1671,
        0x3FB7_45CD_C54C_206E,
        0xBFB3_B0F2_AF74_9A6D,
        0x3FB1_0D66_A0D0_3D51,
        0xBFAD_DE2D_52DE_FD9A,
        0x3FA9_7B4B_2476_0DEB,
        0xBFA2_B444_2C6A_6C2F,
        0x3F90_AD3A_E322_DA11,
    ];
    let t = |i: usize| f64::from_bits(T[i]);
    let hx = (x.to_bits() >> 32) as i32;
    let ix = hx & 0x7fff_ffff;
    let mut x = x;
    let id = if ix >= 0x4410_0000 {
        // |x| ≥ 2^66
        if x.is_nan() {
            return x + x;
        }
        let quarter = f64::from_bits(HI[3]) + f64::from_bits(LO[3]);
        return if hx > 0 { quarter } else { -quarter };
    } else if ix < 0x3fdc_0000 {
        // |x| < 0.4375
        if ix < 0x3e20_0000 {
            return x;
        }
        None
    } else {
        x = x.abs();
        if ix < 0x3ff3_0000 {
            if ix < 0x3fe6_0000 {
                x = (2.0 * x - 1.0) / (2.0 + x);
                Some(0)
            } else {
                x = (x - 1.0) / (x + 1.0);
                Some(1)
            }
        } else if ix < 0x4003_8000 {
            x = (x - 1.5) / (1.0 + 1.5 * x);
            Some(2)
        } else {
            x = -1.0 / x;
            Some(3)
        }
    };
    let z = x * x;
    let w = z * z;
    let s1 = z * (t(0) + w * (t(2) + w * (t(4) + w * (t(6) + w * (t(8) + w * t(10))))));
    let s2 = w * (t(1) + w * (t(3) + w * (t(5) + w * (t(7) + w * t(9)))));
    match id {
        None => x - x * (s1 + s2),
        Some(id) => {
            let z = f64::from_bits(HI[id]) - ((x * (s1 + s2) - f64::from_bits(LO[id])) - x);
            if hx < 0 { -z } else { z }
        }
    }
}

/// fdlibm's `atan2` (e_atan2.c), as the reference runtime computes `Math.atan2`.
pub(crate) fn js_atan2(y: f64, x: f64) -> f64 {
    const TINY: f64 = 1.0e-300;
    let pi = f64::from_bits(0x4009_21FB_5444_2D18);
    let pi_lo = f64::from_bits(0x3CA1_A626_3314_5C07);
    let pi_o_2 = f64::from_bits(0x3FF9_21FB_5444_2D18);
    let pi_o_4 = f64::from_bits(0x3FE9_21FB_5444_2D18);
    if x.is_nan() || y.is_nan() {
        return x + y;
    }
    if x == 1.0 {
        return js_atan(y);
    }
    let (hx, hy) = ((x.to_bits() >> 32) as i32, (y.to_bits() >> 32) as i32);
    let (ix, iy) = (hx & 0x7fff_ffff, hy & 0x7fff_ffff);
    // 2 · sign(x) + sign(y).
    let mut m = ((hy >> 31) & 1) | ((hx >> 30) & 2);
    if y == 0.0 {
        return match m {
            0 | 1 => y,
            2 => pi + TINY,
            _ => -pi - TINY,
        };
    }
    if x == 0.0 {
        return if hy < 0 { -pi_o_2 - TINY } else { pi_o_2 + TINY };
    }
    if x.is_infinite() {
        return if y.is_infinite() {
            match m {
                0 => pi_o_4 + TINY,
                1 => -pi_o_4 - TINY,
                2 => 3.0 * pi_o_4 + TINY,
                _ => -3.0 * pi_o_4 - TINY,
            }
        } else {
            match m {
                0 => 0.0,
                1 => -0.0,
                2 => pi + TINY,
                _ => -pi - TINY,
            }
        };
    }
    if y.is_infinite() {
        return if hy < 0 { -pi_o_2 - TINY } else { pi_o_2 + TINY };
    }
    let k = (iy - ix) >> 20;
    let z = if k > 60 {
        // |y / x| > 2^60
        m &= 1;
        pi_o_2 + 0.5 * pi_lo
    } else if hx < 0 && k < -60 {
        0.0
    } else {
        js_atan((y / x).abs())
    };
    match m {
        0 => z,
        1 => -z,
        2 => pi - (z - pi_lo),
        _ => (z - pi_lo) - pi,
    }
}

/// Distance (px, 8-neighbour chamfer) from each pixel's centre to the nearest pixel marked in `seed`. With
/// `edge_seeds` the layer's own edge counts as marked too (half a pixel past the outermost centres).
pub(crate) fn chamfer(seed: &[u8], w: usize, h: usize, edge_seeds: bool) -> Vec<f32> {
    const INF: f64 = 1e9;
    let mut d = vec![0f32; w * h];
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            let (fx, fy) = (x as f64, y as f64);
            d[i] = if seed[i] != 0 {
                0.0
            } else if edge_seeds {
                (fx + 0.5).min(fy + 0.5).min(w as f64 - fx - 0.5).min(h as f64 - fy - 0.5) as f32
            } else {
                INF as f32
            };
        }
    }
    // Each step is taken in doubles from the singles kept, and kept as a single again.
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            let mut v = d[i] as f64;
            if x > 0 {
                v = v.min(d[i - 1] as f64 + 1.0);
            }
            if y > 0 {
                v = v.min(d[i - w] as f64 + 1.0);
                if x > 0 {
                    v = v.min(d[i - w - 1] as f64 + SQRT_2);
                }
                if x + 1 < w {
                    v = v.min(d[i - w + 1] as f64 + SQRT_2);
                }
            }
            d[i] = v as f32;
        }
    }
    for y in (0..h).rev() {
        for x in (0..w).rev() {
            let i = y * w + x;
            let mut v = d[i] as f64;
            if x + 1 < w {
                v = v.min(d[i + 1] as f64 + 1.0);
            }
            if y + 1 < h {
                v = v.min(d[i + w] as f64 + 1.0);
                if x + 1 < w {
                    v = v.min(d[i + w + 1] as f64 + SQRT_2);
                }
                if x > 0 {
                    v = v.min(d[i + w - 1] as f64 + SQRT_2);
                }
            }
            d[i] = v as f32;
        }
    }
    d
}

/// The depth at a point: 0 off the layer.
pub(crate) fn sample_depth(depth: &[f32], w: usize, h: usize, x: f64, y: f64) -> f64 {
    let (px, py) = (x.floor(), y.floor());
    if px.is_nan() || py.is_nan() {
        return f64::NAN;
    }
    if px < 0.0 || py < 0.0 || px >= w as f64 || py >= h as f64 {
        return 0.0;
    }
    depth[py as usize * w + px as usize] as f64
}

/// How far a point is from the drawing: a point on the layer's edge (the crop edge) is read from the pixel inside
/// it, one further out is infinitely far.
pub(crate) fn sample_from_solid(from_solid: &[f32], w: usize, h: usize, x: f64, y: f64) -> f64 {
    if x.is_nan() || y.is_nan() {
        return f64::NAN;
    }
    let px = x.floor().max(0.0).min(w as f64 - 1.0);
    let py = y.floor().max(0.0).min(h as f64 - 1.0);
    if x < -0.01 || y < -0.01 || x > w as f64 + 0.01 || y > h as f64 + 0.01 {
        return f64::INFINITY;
    }
    from_solid[py as usize * w + px as usize] as f64
}

/// The mask's outlines as closed loops of pixel corners: each pixel side between the mask and what is not is an
/// edge, walked so the mask is on one side; outlines and holes alike.
pub(crate) fn trace_loops(mask: &[u8], w: usize, h: usize) -> Vec<Vec<Point>> {
    const NONE: usize = usize::MAX;
    let at = |x: isize, y: isize| x >= 0 && y >= 0 && (x as usize) < w && (y as usize) < h && mask[y as usize * w + x as usize] == 1;
    let key = |x: usize, y: usize| y * (w + 1) + x;
    // Each corner has at most two edges leaving it.
    let mut out_a = vec![NONE; (w + 1) * (h + 1)];
    let mut out_b = vec![NONE; (w + 1) * (h + 1)];
    let (mut starts, mut ends): (Vec<usize>, Vec<usize>) = (Vec::new(), Vec::new());
    let mut add = |x0: usize, y0: usize, x1: usize, y1: usize| {
        let e = starts.len();
        let k = key(x0, y0);
        starts.push(k);
        ends.push(key(x1, y1));
        if out_a[k] == NONE {
            out_a[k] = e;
        } else {
            out_b[k] = e;
        }
    };
    for y in 0..h {
        for x in 0..w {
            let (sx, sy) = (x as isize, y as isize);
            if !at(sx, sy) {
                continue;
            }
            if !at(sx, sy - 1) {
                add(x + 1, y, x, y);
            }
            if !at(sx - 1, sy) {
                add(x, y, x, y + 1);
            }
            if !at(sx, sy + 1) {
                add(x, y + 1, x + 1, y + 1);
            }
            if !at(sx + 1, sy) {
                add(x + 1, y + 1, x + 1, y);
            }
        }
    }
    let mut used = vec![false; starts.len()];
    let mut loops = Vec::new();
    for first in 0..starts.len() {
        if used[first] {
            continue;
        }
        let mut points: Vec<Point> = Vec::new();
        let mut e = first;
        while !used[e] {
            used[e] = true;
            let k = starts[e];
            points.push([(k % (w + 1)) as f64, (k / (w + 1)) as f64]);
            let next = ends[e];
            let (a, b) = (out_a[next], out_b[next]);
            e = if a != NONE && !used[a] {
                a
            } else if b != NONE && !used[b] {
                b
            } else {
                first
            };
        }
        if points.len() >= 4 {
            loops.push(points);
        }
    }
    loops
}

/// How far `p` is from the line through `a` along `(dx, dy)`, `length` long; from `a` itself where the line is
/// too short to tell.
fn off_chord([px, py]: Point, [ax, ay]: Point, dx: f64, dy: f64, length: f64) -> f64 {
    if length < 1e-9 { js_hypot(px - ax, py - ay) } else { (dx * (ay - py) - dy * (ax - px)).abs() / length }
}

/// Douglas–Peucker on a closed loop.
pub(crate) fn simplify_closed(points: &[Point], tolerance: f64) -> Vec<Point> {
    let n = points.len();
    if n < 4 {
        return points.to_vec();
    }
    let (mut far, mut best) = (0, -1.0);
    for i in 1..n {
        let (dx, dy) = (points[i][0] - points[0][0], points[i][1] - points[0][1]);
        let d = dx * dx + dy * dy;
        if d > best {
            (best, far) = (d, i);
        }
    }
    let mut keep = vec![false; n];
    keep[0] = true;
    keep[far] = true;
    let mut stack = vec![(0, far), (far, n)];
    while let Some((s, e)) = stack.pop() {
        let a = points[s];
        let b = points[e % n];
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let length = js_hypot(dx, dy);
        let (mut worst, mut index) = (-1.0, None);
        for (i, &p) in points.iter().enumerate().take(e).skip(s + 1) {
            let d = off_chord(p, a, dx, dy, length);
            if d > worst {
                (worst, index) = (d, Some(i));
            }
        }
        if let Some(index) = index.filter(|_| worst > tolerance) {
            keep[index] = true;
            stack.push((s, index));
            stack.push((index, e));
        }
    }
    points.iter().zip(&keep).filter(|(_, keep)| **keep).map(|(p, _)| *p).collect()
}

/// A closed polyline by its length: where each vertex lies along it.
struct Along<'a> {
    polyline: &'a [Point],
    /// Arc length at each vertex, and round to the first again.
    at: Vec<f64>,
    total: f64,
}

impl Along<'_> {
    fn wrap(&self, s: f64) -> f64 {
        ((s % self.total) + self.total) % self.total
    }

    /// The vertex at or before `s`.
    fn index_at(&self, s: f64) -> usize {
        let (mut lo, mut hi) = (0, self.polyline.len());
        while hi - lo > 1 {
            let mid = (lo + hi) >> 1;
            if self.at[mid] <= s {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        lo
    }

    fn point_at(&self, s: f64) -> Point {
        let s = self.wrap(s);
        let lo = self.index_at(s);
        let [ax, ay] = self.polyline[lo];
        let [bx, by] = self.polyline[(lo + 1) % self.polyline.len()];
        let t = (s - self.at[lo]) / (self.at[lo + 1] - self.at[lo]).max(1e-9);
        [ax + (bx - ax) * t, ay + (by - ay) * t]
    }

    /// How far the polyline strays from the chord between arc positions `s0` < `s1` (unwrapped).
    fn stray(&self, s0: f64, s1: f64) -> f64 {
        let a = self.point_at(s0);
        let b = self.point_at(s1);
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let length = js_hypot(dx, dy);
        let mut worst = 0.0f64;
        for (k, &p) in self.polyline.iter().enumerate() {
            // Each vertex once, at its arc position in [s0, s1).
            let mut s = self.at[k];
            while s < s0 {
                s += self.total;
            }
            if s >= s1 {
                continue;
            }
            worst = worst.max(off_chord(p, a, dx, dy, length));
        }
        worst
    }

    /// The arc positions between `s0` and `s1` at which the polyline is cut again, so that no piece strays from its
    /// chord by more than `tolerance`.
    fn refine(&self, s0: f64, s1: f64, depth: usize, tolerance: f64, positions: &mut Vec<f64>) {
        if depth < 12 && s1 - s0 > 2.0 && self.stray(s0, s1) > tolerance {
            let mid = (s0 + s1) / 2.0;
            self.refine(s0, mid, depth + 1, tolerance, positions);
            positions.push(mid);
            self.refine(mid, s1, depth + 1, tolerance, positions);
        }
    }
}

/// Points along a closed polyline: its corners, and between them points no further apart than `spacing`, and closer
/// where the polyline bends away from the straight line between two of them by more than `tolerance`.
pub(crate) fn resample_closed(polyline: &[Point], spacing: f64, tolerance: f64) -> Vec<Point> {
    let n = polyline.len();
    // Arc length at each vertex, so a turn is measured over a stretch of outline (half the spacing either way), not
    // between the near neighbours a pixel staircase leaves.
    let mut at = vec![0.0f64; n + 1];
    for i in 1..=n {
        at[i] = at[i - 1] + js_hypot(polyline[i % n][0] - polyline[i - 1][0], polyline[i % n][1] - polyline[i - 1][1]);
    }
    let total = at[n];
    if total <= 0.0 {
        return Vec::new();
    }
    let along = Along { polyline, at, total };
    let at = &along.at;
    let reach = (spacing / 2.0).min(total / 6.0);
    let turns: Vec<f64> = (0..n)
        .map(|i| {
            let [ax, ay] = along.point_at(at[i] - reach);
            let [bx, by] = polyline[i];
            let [cx, cy] = along.point_at(at[i] + reach);
            let a = js_atan2(by - ay, bx - ax);
            let b = js_atan2(cy - by, cx - bx);
            let turn = (b - a).abs();
            if turn > PI { 2.0 * PI - turn } else { turn }
        })
        .collect();
    // A corner: sharp at that scale, and the sharpest within that stretch.
    let mut corners: Vec<usize> = Vec::new();
    for i in 0..n {
        if turns[i] <= CORNER {
            continue;
        }
        let sharpest = (0..n).filter(|&j| j != i).all(|j| {
            let gap = (at[j] - at[i]).abs().min(total - (at[j] - at[i]).abs());
            !(gap <= reach && (turns[j] > turns[i] || (turns[j] == turns[i] && j < i)))
        });
        if sharpest {
            corners.push(i);
        }
    }
    if corners.is_empty() {
        corners.push(0);
    }
    let mut positions: Vec<f64> = Vec::new();
    for c in 0..corners.len() {
        let from = at[corners[c]];
        let mut to = at[corners[(c + 1) % corners.len()]];
        if to <= from {
            to += total;
        }
        let pieces = js_round((to - from) / spacing).max(1.0);
        let mut k = 0.0;
        while k < pieces {
            let s0 = from + ((to - from) * k) / pieces;
            let s1 = from + ((to - from) * (k + 1.0)) / pieces;
            positions.push(s0);
            along.refine(s0, s1, 0, tolerance, &mut positions);
            k += 1.0;
        }
    }
    positions
        .into_iter()
        .map(|s| {
            let index = along.index_at(along.wrap(s));
            if along.wrap(s) == at[index] { polyline[index] } else { along.point_at(s) }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use serde_json::Value;

    use super::*;
    use crate::tests_support::{garment_oracle as oracle, numbers};

    fn points(v: &Value) -> Vec<Point> {
        v.as_array().unwrap().iter().map(|p| [p[0].as_f64().unwrap(), p[1].as_f64().unwrap()]).collect()
    }

    /// Each number's bits: the same number, not one near it.
    fn bits(points: &[Point]) -> Vec<[u64; 2]> {
        points.iter().map(|p| p.map(f64::to_bits)).collect()
    }

    #[test]
    fn an_angle_is_the_one_the_reference_runtime_measures() {
        let oracle = oracle();
        let cases = oracle["atan2"].as_array().unwrap();
        assert!(cases.len() > 200);
        for case in cases {
            let [y, x, angle] = [0, 1, 2].map(|i| case[i].as_f64().unwrap());
            assert_eq!(js_atan2(y, x).to_bits(), angle.to_bits(), "atan2({y}, {x}): {} for {angle}", js_atan2(y, x));
        }
        // What a number in JSON cannot say: a zero's sign, and what is no number.
        assert_eq!(js_atan2(-0.0, 1.0).to_bits(), (-0.0f64).to_bits());
        assert_eq!(js_atan2(0.0, -1.0), PI);
        assert_eq!(js_atan2(-0.0, -1.0), -PI);
        assert_eq!(js_atan2(1.0, f64::INFINITY), 0.0);
        assert_eq!(js_atan2(f64::INFINITY, f64::NEG_INFINITY), 3.0 * PI / 4.0);
        assert!(js_atan2(f64::NAN, 1.0).is_nan() && js_atan2(1.0, f64::NAN).is_nan());
    }

    #[test]
    fn each_pixel_is_as_far_from_the_drawing_as_the_typescript_player_finds_it() {
        let oracle = oracle();
        let c = &oracle["chamfer"];
        let (w, h) = (c["width"].as_u64().unwrap() as usize, c["height"].as_u64().unwrap() as usize);
        let mask: Vec<u8> = numbers(&c["mask"]).iter().map(|&m| m as u8).collect();
        for (edge_seeds, expected) in [(false, "inside"), (true, "edged")] {
            let expected: Vec<f32> = numbers(&c[expected]).iter().map(|&d| d as f32).collect();
            assert_eq!(chamfer(&mask, w, h, edge_seeds), expected, "{edge_seeds}");
        }
        // Off the layer nothing is deep; past its edge by more than a hair the drawing is infinitely far.
        let depth = chamfer(&mask, w, h, true);
        assert_eq!(sample_depth(&depth, w, h, -0.5, 3.0), 0.0);
        assert_eq!(sample_depth(&depth, w, h, 3.0, h as f64), 0.0);
        assert_eq!(sample_depth(&depth, w, h, 7.9, 8.2), depth[8 * w + 7] as f64);
        let from = chamfer(&mask, w, h, false);
        assert_eq!(sample_from_solid(&from, w, h, w as f64, 3.5), from[3 * w + w - 1] as f64);
        assert_eq!(sample_from_solid(&from, w, h, -0.005, 3.5), from[3 * w] as f64);
        assert_eq!(sample_from_solid(&from, w, h, w as f64 + 0.02, 3.5), f64::INFINITY);
        assert_eq!(sample_from_solid(&from, w, h, 3.5, -0.02), f64::INFINITY);
    }

    #[test]
    fn outlines_are_traced_and_simplified_as_the_typescript_player_does() {
        let oracle = oracle();
        let c = &oracle["chamfer"];
        let (w, h) = (c["width"].as_u64().unwrap() as usize, c["height"].as_u64().unwrap() as usize);
        let mask: Vec<u8> = numbers(&c["mask"]).iter().map(|&m| m as u8).collect();
        let traced = trace_loops(&mask, w, h);
        let expected: Vec<Vec<Point>> = oracle["loops"]["traced"].as_array().unwrap().iter().map(points).collect();
        // Outlines and holes, and pixels that touch only at a corner each walked round on its own.
        assert!(expected.len() > 20 && expected.iter().any(|l| l.len() > 40));
        assert_eq!(traced, expected);
        for simplified in oracle["loops"]["simplified"].as_array().unwrap() {
            let tolerance = simplified["tolerance"].as_f64().unwrap();
            let expected: Vec<Vec<Point>> = simplified["loops"].as_array().unwrap().iter().map(points).collect();
            let ours: Vec<Vec<Point>> = traced.iter().map(|l| simplify_closed(l, tolerance)).collect();
            assert_eq!(ours, expected, "{tolerance}");
        }
        // Fewer than four points are kept as they are.
        assert_eq!(simplify_closed(&[[0.0, 0.0], [4.0, 0.0], [0.0, 3.0]], 10.0).len(), 3);
    }

    #[test]
    fn an_outline_is_resampled_to_the_same_points_to_the_bit() {
        let oracle = oracle();
        let cases = oracle["resampled"].as_array().unwrap();
        let (mut corners, mut cut_closer) = (0, 0);
        for case in cases {
            let polygon = points(&case["polygon"]);
            let spacing = case["spacing"].as_f64().unwrap();
            let tolerance = case["tolerance"].as_f64().unwrap_or(f64::INFINITY);
            let expected = points(&case["points"]);
            let ours = resample_closed(&polygon, spacing, tolerance);
            assert_eq!(bits(&ours), bits(&expected), "{} points every {spacing} within {tolerance}", polygon.len());
            corners += ours.iter().filter(|p| polygon.contains(*p)).count();
            cut_closer += (tolerance.is_finite() && ours.len() > resample_closed(&polygon, spacing, f64::INFINITY).len()) as usize;
        }
        // (Corners kept on the outline, and pieces cut closer where it bends, are among them.)
        assert!(cases.len() >= 20 && corners > 40 && cut_closer >= 3, "{corners} {cut_closer}");
        // Nothing to walk: no points.
        assert!(resample_closed(&[], 5.0, 1.0).is_empty());
        assert!(resample_closed(&[[2.0, 2.0], [2.0, 2.0], [2.0, 2.0]], 5.0, 1.0).is_empty());
    }
}
