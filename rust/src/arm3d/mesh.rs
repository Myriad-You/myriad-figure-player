//! The modelled arm's meshes (`arm3dMesh.ts`): the sleeve as two tubes turned round the elbow, a
//! standing figure's shoulder cap or what it wears there, the cuff's end, the wrist, and the hand
//! as fingers on a palm plate.

use super::math::{HAND_CHAINS, V3, add, catmull, cross, dot, js_max, js_min, len, lerp, mul, norm, smoothstep, sub};
use super::model::Shape;
use super::motion::{Pose, js_round};

/// `ARM3D_RINGS`, `ARM3D_AROUND`: rings along the sleeve (half to each bone) and texels round it.
pub(crate) const RINGS: usize = 56;
pub(crate) const AROUND: usize = 36;
/// `ARM3D_ELBOW_U`: added to the u of the elbow's own pieces, marking them for the shader.
pub(crate) const ELBOW_U: f64 = 2.0;
/// `ARM3D_ELBOW_CHART`: the elbow's own pieces in a texture of their own, rows (v from, to) of the
/// swept ring, the short tube past a bent elbow, and the ball ending that.
pub(crate) const ELBOW_CHART_SWEEP: [f64; 2] = [0.02, 0.46];
pub(crate) const ELBOW_CHART_PAST: [f64; 2] = [0.52, 0.6];
pub(crate) const ELBOW_CHART_END: [f64; 2] = [0.66, 0.98];
/// `WRIST`: a wrist's half-width against the hand's length.
pub(crate) const WRIST: f64 = 0.24;
/// `ELBOW_SWEEP`: strips of the elbow's swept ring.
const ELBOW_SWEEP: usize = 12;
/// `SHORT_SLEEVE_FLARE`: how much of a short sleeve's drawn width past the arm's it has raised.
const SHORT_SLEEVE_FLARE: f64 = 0.6;
/// `ARM3D_CAP_V`: a shoulder cap's rows are marked by this v.
pub(crate) const CAP_V: f64 = -1.0;
/// `CAP_REACH`, `CAP_RINGS`.
const CAP_REACH: f64 = 1.6;
const CAP_RINGS: usize = 8;
/// `ARM3D_WORN_REACH`: how far either side of the arm a worn piece's picture is taken.
pub(crate) const WORN_REACH: f64 = 2.5;

/// `Arm3DMesh`.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Mesh {
    pub(crate) pos: Vec<f64>,
    pub(crate) nrm: Vec<f64>,
    pub(crate) uv: Vec<f64>,
    pub(crate) idx: Vec<u32>,
    /// Hand only: how far along its finger, how much of its rounded tip, which finger (palm 5),
    /// how squarely it points at you.
    pub(crate) along: Option<Vec<f64>>,
    pub(crate) tip: Option<Vec<f64>>,
    pub(crate) part: Option<Vec<f64>>,
    pub(crate) face: Option<Vec<f64>>,
    /// Sleeve only: where what it gains past a bent elbow starts in `idx`.
    pub(crate) gained: Option<usize>,
    /// Sleeve only: how far round its elbow's rings turn (`near` for the next frame).
    pub(crate) twist: Option<f64>,
    /// Where its two tubes' triangles start in `idx`.
    pub(crate) tubes: Option<usize>,
    /// Sleeve only: where the elbow's own pieces start in `idx`, and each vertex's place in their
    /// own texture.
    pub(crate) elbow: Option<usize>,
    pub(crate) own: Option<Vec<f64>>,
}

impl Mesh {
    fn count(&self) -> usize {
        self.pos.len() / 3
    }

    fn push(&mut self, p: V3, n: V3, u: f64, v: f64) {
        self.pos.extend_from_slice(&p);
        self.nrm.extend_from_slice(&n);
        self.uv.extend_from_slice(&[u, v]);
    }

    fn quad(&mut self, a: usize, b: usize) {
        let (a, b) = (a as u32, b as u32);
        self.idx.extend_from_slice(&[a, b, a + 1, a + 1, b, b + 1]);
    }

    fn at(&self, i: usize) -> V3 {
        [self.pos[i * 3], self.pos[i * 3 + 1], self.pos[i * 3 + 2]]
    }
}

/// `tube`: a tube through `points`, v per ring, u round it; a round tip at the end if `close_end`,
/// its v by how far round the tip (`tip_v`) or the last ring's.
fn tube(m: &mut Mesh, points: &[V3], radii: &[f64], vs: &[f64], around: usize, close_end: bool, tip_v: Option<&dyn Fn(f64) -> f64>) {
    let base = m.count();
    let mut prev_side: Option<V3> = None;
    let frame = |d: V3, prev: Option<V3>| -> (V3, V3) {
        let mut front = sub([0.0, 0.0, 1.0], mul(d, d[2]));
        if len(front) < 0.2
            && let Some(prev) = prev
        {
            front = cross(prev, d);
        }
        let front = norm(front);
        (front, norm(cross(d, front)))
    };
    for i in 0..points.len() {
        let d = norm(sub(points[(points.len() - 1).min(i + 1)], points[i.saturating_sub(1)]));
        let (front, side) = frame(d, prev_side);
        prev_side = Some(side);
        for j in 0..=around {
            let th = (j as f64 / around as f64) * std::f64::consts::TAU;
            let n = add(mul(front, th.cos()), mul(side, th.sin()));
            m.push(add(points[i], mul(n, radii[i])), n, j as f64 / around as f64, vs[i]);
        }
    }
    for i in 0..points.len() - 1 {
        for j in 0..around {
            let a = base + i * (around + 1) + j;
            m.quad(a, a + around + 1);
        }
    }
    if !close_end {
        return;
    }
    // A round tip: rings shrinking along a quarter circle.
    let end = points[points.len() - 1];
    let d = norm(sub(end, points[points.len() - 2]));
    let r = radii[radii.len() - 1];
    let (front, side) = frame(d, prev_side);
    let mut ring = base + (points.len() - 1) * (around + 1);
    const CAP: usize = 4;
    for k in 1..=CAP {
        let a = (k as f64 / CAP as f64) * std::f64::consts::FRAC_PI_2;
        let next = m.count();
        for j in 0..=around {
            let th = (j as f64 / around as f64) * std::f64::consts::TAU;
            let radial = add(mul(front, th.cos()), mul(side, th.sin()));
            let v = tip_v.map_or(vs[vs.len() - 1], |f| f(a));
            m.push(add(end, add(mul(radial, r * a.cos()), mul(d, r * a.sin()))), norm(add(mul(radial, a.cos()), mul(d, a.sin()))), j as f64 / around as f64, v);
        }
        for j in 0..around {
            let (a0, b0) = (ring + j, next + j);
            let (a0, b0) = (a0 as u32, b0 as u32);
            m.idx.extend_from_slice(&[a0, b0, a0 + 1, a0 + 1, b0, b0 + 1]);
        }
        ring = next;
    }
}

/// `sleeveRadius`: the sleeve's radius at `v` (shoulder 0, elbow 0.5, cuff 1), gathered at the cuff.
pub(crate) fn sleeve_radius(d: &Shape, v: f64) -> f64 {
    radius_of(&d.radius, d, v)
}

/// `sleeveRadius` of `d` with its radii `r` (a shape with `drawnRadius` for them).
fn radius_of(r: &[f64], d: &Shape, v: f64) -> f64 {
    let x = v.clamp(0.0, 1.0) * (r.len() - 1) as f64;
    let i = (r.len() - 2).min(x.floor() as usize);
    let gathered = if d.rest_cuff.is_none() && d.rest_fore.is_none() { 1.0 - 0.32 * ((v - 0.94) / 0.06).max(0.0) } else { 1.0 };
    (r[i] + (r[i + 1] - r[i]) * (x - i as f64)) * gathered
}

/// `sleeveAside`: how far the forearm's sleeve stands off its bone at `v` (elbow 0.5, cuff 1), across it on screen;
/// hanging not at all, nor, as the forearm comes to point at the viewer, with no way across it to go by.
pub(crate) fn sleeve_aside(d: &Shape, e: V3, w: V3, v: f64, rest: f64) -> V3 {
    let Some(s) = d.fore_shift.as_ref().filter(|_| v > 0.5) else { return [0.0; 3] };
    let fore = sub(w, e);
    let seen = fore[0].hypot(fore[1]);
    if seen < 1e-6 {
        return [0.0; 3];
    }
    // (`radius`'s own places, the elbow half way between the last of the upper arm's and the first of the forearm's.)
    let x = (v.clamp(0.0, 1.0) * (d.radius.len() - 1) as f64 - (d.radius.len() - s.len()) as f64).max(0.0);
    let i = (s.len() - 2).min(x.floor() as usize);
    let by = (s[i] + (s[i + 1] - s[i]) * (x - i as f64)) * (1.0 - rest) * (seen / len(fore).max(1e-6));
    [-fore[1] / seen * by, fore[0] / seen * by, 0.0]
}

/// `sleeveEnd`: where the sleeve ends along the forearm (elbow 0, wrist 1).
pub(crate) fn sleeve_end(d: &Shape, rest: f64) -> f64 {
    match d.rest_cuff {
        None => {
            if d.rest_fore.is_none() {
                d.cuff
            } else {
                1.0
            }
        }
        Some(rest_cuff) => d.cuff + (rest_cuff - d.cuff) * rest,
    }
}

/// `forearmRow`: the sleeve's row a share `s` down a forearm's sleeve `length` long, the cuff
/// keeping the length it was drawn hanging.
fn forearm_row(d: &Shape, s: f64, length: f64) -> f64 {
    let (Some(rest_cuff), Some(cuff_from), Some(rest_fore)) = (d.rest_cuff, d.cuff_from, d.rest_fore) else { return s };
    let vc = cuff_from / rest_cuff;
    let plain = (length - (rest_cuff - cuff_from) * rest_fore).max(0.5 * length);
    let x = s * length;
    if x <= plain { x / plain.max(1e-6) * vc } else { vc + (x - plain) / (length - plain).max(1e-6) * (1.0 - vc) }
}

/// `reachOut`: hanging, each point out (or in) across the bone to where the drawn arm reaches.
#[allow(clippy::too_many_arguments)]
fn reach_out(d: &Shape, m: &mut Mesh, from: usize, to: usize, centre: &dyn Fn(usize) -> V3, r: &dyn Fn(usize) -> f64, at: &dyn Fn(usize) -> f64, axis: V3, rest: f64) {
    let rr = &d.rest_reach;
    let d2 = norm([axis[0], axis[1], 0.0]);
    let n2 = [-d2[1], d2[0]];
    for i in from..to {
        let x = at(i) * (rr.len() - 1) as f64;
        let k = (rr.len() - 2).min(x.floor().max(0.0) as usize);
        let (Some(lo), Some(hi)) = (rr[k], rr[k + 1]) else { continue };
        let q = i * 3;
        let c0 = centre(i);
        let c = (m.pos[q] - c0[0]) * n2[0] + (m.pos[q + 1] - c0[1]) * n2[1];
        let side = if c >= 0.0 { 0 } else { 1 };
        let reach = lo[side] + (hi[side] - lo[side]) * (x - k as f64);
        let nc = c * (1.0 + rest * (reach / r(i).max(1e-6) - 1.0));
        m.pos[q] += n2[0] * (nc - c);
        m.pos[q + 1] += n2[1] * (nc - c);
    }
}

/// `arm3DCapReach`: how far a standing figure's shoulder cap reaches from the joint.
pub(crate) fn cap_reach(d: &Shape) -> f64 {
    CAP_REACH * sleeve_radius(d, 0.0)
}

/// `arm3DKeepWhole`: a picture's drawn pixels (alpha 255) kept only in pieces of a `share` of the
/// largest one or more.
pub(crate) fn keep_whole(pixels: &mut [u8], width: usize, height: usize, share: f64) {
    let mut piece = vec![-1i32; width * height];
    let mut sizes: Vec<usize> = Vec::new();
    let mut stack = Vec::new();
    for start in 0..width * height {
        if piece[start] >= 0 || pixels[start * 4 + 3] < 255 {
            continue;
        }
        let id = sizes.len() as i32;
        let mut n = 0;
        piece[start] = id;
        stack.push(start);
        while let Some(at) = stack.pop() {
            n += 1;
            let x = at % width;
            let next = [(x > 0).then(|| at - 1), (x < width - 1).then(|| at + 1), at.checked_sub(width), Some(at + width)];
            for next in next.into_iter().flatten() {
                if next >= width * height || piece[next] >= 0 || pixels[next * 4 + 3] < 255 {
                    continue;
                }
                piece[next] = id;
                stack.push(next);
            }
        }
        sizes.push(n);
    }
    let least = share * sizes.iter().copied().max().unwrap_or(0) as f64;
    for at in 0..width * height {
        if piece[at] >= 0 && (sizes[piece[at] as usize] as f64) < least {
            pixels[at * 4 + 3] = 0;
        }
    }
}

/// `arm3DShoulderIsBare`: whether what a picture draws about a shoulder at (`cx`, `cy`) ends
/// within `reach`.
pub(crate) fn shoulder_is_bare(pixels: &[u8], width: usize, height: usize, cx: f64, cy: f64, reach: f64) -> bool {
    let (mut rim, mut drawn) = (0, 0);
    let y0 = (cy - reach).floor().max(0.0) as usize;
    let y1 = (height as f64).min(cy).max(0.0).ceil() as usize;
    let x0 = (cx - reach).floor().max(0.0) as usize;
    let x1 = (width as f64).min(cx + reach).max(0.0).ceil() as usize;
    for y in y0..y1 {
        if (y as f64) >= cy {
            break;
        }
        for x in x0..x1 {
            if (x as f64) >= cx + reach {
                break;
            }
            let r = (x as f64 + 0.5 - cx).hypot(y as f64 + 0.5 - cy);
            if r < 0.8 * reach || r > reach {
                continue;
            }
            rim += 1;
            if pixels[(y * width + x) * 4 + 3] >= 128 {
                drawn += 1;
            }
        }
    }
    rim == 0 || (drawn as f64) < 0.15 * rim as f64
}

/// `shoulderCap`: a standing figure's shoulder above her arm, a flat round of the picture about
/// the joint, its rim drawn in below the joint to the arm's own width; its u how much shows.
fn shoulder_cap(d: &Shape, m: &mut Mesh, s: V3) {
    let reach = cap_reach(d);
    let ball = sleeve_radius(d, 0.0);
    let base = m.count();
    for i in 0..=CAP_RINGS {
        let r = reach * (i as f64 / CAP_RINGS as f64);
        for j in 0..=AROUND {
            let th = (j as f64 / AROUND as f64) * std::f64::consts::TAU;
            let (x, y) = (th.cos() * r, th.sin() * r);
            let rim = reach + (ball - reach) * smoothstep(0.0, 0.85, if r < 1e-9 { 0.0 } else { y.max(0.0) / r });
            m.push([s[0] + x, s[1] + y, s[2]], [0.0, 0.0, 1.0], 1.0 - smoothstep(0.8 * rim, rim, r), CAP_V);
        }
    }
    for i in 0..CAP_RINGS {
        for j in 0..AROUND {
            let a = base + i * (AROUND + 1) + j;
            m.quad(a, a + AROUND + 1);
        }
    }
}

/// The largest of `f(i / 16)` for `i` in 0..9.
fn widest(f: impl Fn(f64) -> f64) -> f64 {
    (0..9).map(|i| f(i as f64 / 16.0)).fold(f64::NEG_INFINITY, f64::max)
}

/// `wornPiece`: what a standing figure wears on her shoulder and upper arm, carried as drawn: one
/// quad turned about the joint with the upper arm.
fn worn_piece(d: &Shape, m: &mut Mesh, p: &Pose, rest: f64) {
    let hung = sub(d.rest.e, d.rest.s);
    let l0 = hung[0].hypot(hung[1]);
    let now = norm(sub(p.e, p.s));
    let l = now[0].hypot(now[1]);
    let Some(short) = d.short_sleeve else { return };
    if l0 < 1e-6 {
        return;
    }
    let a0 = [hung[0] / l0, hung[1] / l0];
    let a1 = if l < 1e-6 { a0 } else { [now[0] / l, now[1] / l] };
    let along = l / (l0 / len(hung)).max(1e-6);
    let drawn_r = d.drawn_radius.as_deref().unwrap_or(&d.radius);
    let wide = WORN_REACH * widest(|v| radius_of(drawn_r, d, v));
    let end = l0 * 2.0 * worn_end(short);
    let front = 1.1 * widest(|v| sleeve_radius(d, v));
    let hem = worn_inside(rest);
    let base = m.count();
    for [a, c] in [[-wide, -wide], [-wide, wide], [end, -wide], [end, wide]] {
        let t = (a / l0).clamp(0.0, 1.0);
        let out = if a > 0.0 { 1.0 - (1.0 - hem) * a / end } else { 1.0 };
        m.push([p.s[0] + a1[0] * a * along - a1[1] * c, p.s[1] + a1[1] * a * along + a1[0] * c, p.s[2] + (p.e[2] - p.s[2]) * t + front * out], [0.0, 0.0, 1.0], 1.0, CAP_V);
    }
    let b = base as u32;
    m.idx.extend_from_slice(&[b, b + 2, b + 1, b + 1, b + 2, b + 3]);
}

/// `wornEnd`: where a worn piece ends down the sleeve, just short of the short sleeve's end.
fn worn_end(short_sleeve: f64) -> f64 {
    0.5f64.min(short_sleeve - 0.015)
}

/// `arm3DWornInside`: how far out a worn piece's hem, and the raised upper sleeve under it, stand.
pub(crate) fn worn_inside(rest: f64) -> f64 {
    1.0 - 0.7 * (1.0 - rest)
}

/// `arm3DBareElbowRow`.
pub(crate) fn bare_elbow_row(short_sleeve: f64) -> f64 {
    0.5f64.max(short_sleeve) + 0.05
}

/// `arm3DBareFromElbow`: the forearm drawn bare all the way from the elbow.
pub(crate) fn bare_from_elbow(d: &Shape) -> bool {
    d.bare.is_some() && d.cuff < 0.2
}

/// `arm3DSleeveMesh`: the sleeve, upper arm and forearm each straight, the elbow the sleeve's ring
/// turned round the bend, the cuff's end face. `rest` (1 hanging) draws its outline to where her
/// drawn arm reaches; `px` is a trial pixel on this canvas; `near` the last frame's `twist`.
pub(crate) fn sleeve_mesh(d: &Shape, p: &Pose, rest: f64, px: f64, near: Option<f64>) -> Mesh {
    let mut m = Mesh::default();
    let half = RINGS / 2;
    if d.rest_fore.is_some() {
        if d.worn {
            worn_piece(d, &mut m, p, rest);
        } else {
            shoulder_cap(d, &mut m, p.s);
        }
    }
    m.tubes = Some(m.idx.len());
    let sleeved = len(sub(p.w, p.e)) * sleeve_end(d, rest);
    // Under a short sleeve the elbow of the arm raised is skin.
    let bare_row = d.short_sleeve.map(bare_elbow_row);
    let folded = ((1.0 - dot(norm(sub(p.e, p.s)), norm(sub(p.w, p.e)))) / 2.0 / 0.1).clamp(0.0, 1.0);
    let back = rest + (rest.powi(4) - rest) * folded;
    let worn = |v: f64| bare_row.map_or(v, |row| row + (v - row) * back);
    let mut ends = [0.0; 3];
    for (a, b, v0) in [(p.s, p.e, 0.0), (p.e, lerp(p.e, p.w, sleeve_end(d, rest)), 0.5)] {
        let (mut pts, mut radii, mut vs) = (Vec::new(), Vec::new(), Vec::new());
        // A forearm bare from the elbow is the wrist's to draw from there.
        let tuck = v0 > 0.0 && bare_from_elbow(d);
        for i in 0..=half {
            let s = i as f64 / half as f64;
            let v = v0 + if v0 > 0.0 { forearm_row(d, s, sleeved) } else { s } * 0.5;
            pts.push(if d.fore_shift.is_some() && v0 > 0.0 { add(lerp(a, b, s), sleeve_aside(d, p.e, p.w, v, rest)) } else { lerp(a, b, s) });
            let flare = match (&d.drawn_radius, d.short_sleeve) {
                (Some(drawn), Some(_)) if v0 == 0.0 && !d.worn => SHORT_SLEEVE_FLARE * (1.0 - rest) * (1.0 - smoothstep(0.42, 0.5, v)) * (radius_of(drawn, d, v) - sleeve_radius(d, v)).max(0.0),
                _ => 0.0,
            };
            let under = match d.short_sleeve {
                Some(short) if v0 == 0.0 && d.worn => 1.0 - (1.0 - worn_inside(rest)) * (1.0 - smoothstep(worn_end(short), worn_end(short) + 0.03, v)),
                _ => 1.0,
            };
            radii.push(sleeve_radius(d, v) * if tuck { 1.0 - 0.45 * smoothstep(0.5, 0.56, v) } else { 1.0 } * under + flare);
            vs.push(if v0 > 0.0 && bare_row.is_some_and(|row| v < row) { worn(v) } else { v });
        }
        ends = sub(pts[half], pts[half - 1]);
        let from = m.count();
        tube(&mut m, &pts, &radii, &vs, AROUND, false, None);
        // Kept inside, out to the hanging drawing only once all but down.
        let reach = if tuck { rest.powi(4) } else { rest };
        if reach > 0.0 {
            let ring = |i: usize| (i - from) / (AROUND + 1);
            let to = m.count();
            reach_out(d, &mut m, from, to, &|i| pts[ring(i)], &|i| radii[ring(i)], &|i| vs[ring(i)], sub(b, a), reach);
        }
        // Bent a little, each tube ends at the plane half way between the two.
        let mid = add(norm(sub(p.e, p.s)), norm(sub(p.w, p.e)));
        let slight = smoothstep(1.0, 1.5, len(mid)) * (1.0 - rest.powi(4));
        if slight > 0.0 {
            let n = norm(mid);
            let way = norm(sub(b, a));
            let along = dot(way, n) / slight;
            let most = len(sub(b, a));
            let sign = if v0 > 0.0 { -1.0 } else { 1.0 };
            for i in from..m.count() {
                let q = i * 3;
                let past = ((m.pos[q] - p.e[0]) * n[0] + (m.pos[q + 1] - p.e[1]) * n[1] + (m.pos[q + 2] - p.e[2]) * n[2]) * sign;
                if past <= 0.0 {
                    continue;
                }
                let back = most.min(past / along) * if v0 > 0.0 { 1.0 } else { -1.0 };
                for (at, w) in m.pos[q..q + 3].iter_mut().zip(way) {
                    *at += w * back;
                }
            }
        }
    }
    // A forearm drawn bare from the elbow has no cuff on it to show the end of.
    if !bare_from_elbow(d) {
        cuff_face(d, &mut m, p, rest, sleeve_radius(d, 1.0), 1.6 * px, ends);
    }
    let du = norm(sub(p.e, p.s));
    let df = norm(sub(p.w, p.e));
    let axis = if len(add(du, df)) > 1e-3 { norm(add(du, df)) } else { du };
    let front = sub([0.0, 0.0, 1.0], mul(axis, axis[2]));
    let front = if len(front) < 0.2 { norm(cross(axis, [1.0, 0.0, 0.0])) } else { norm(front) };
    let side = norm(cross(axis, front));
    let tucked = if bare_from_elbow(d) { 0.55 + 0.45 * rest.powi(4) } else { 1.0 };
    let sleeve_r = (sleeve_radius(d, 0.5) + rest * (sleeve_radius(d, 0.46) - sleeve_radius(d, 0.5)).min(0.0)) * tucked;
    let r = bare_row.map_or(sleeve_r, |row| sleeve_r + (1.0 - rest) * (sleeve_radius(d, row + 0.04) - sleeve_r).min(0.0));
    let v_up = 0.04 + rest * (0.5 * r / len(sub(p.e, p.s)).max(1e-6) - 0.04);
    let v_down = if d.rest_cuff.is_none() {
        0.04 + rest * (0.5 * r / (len(sub(p.w, p.e)) * d.cuff).max(1e-6) - 0.04)
    } else {
        0.04 + rest * (0.5 * forearm_row(d, (r / sleeved.max(1e-6)).min(1.0), sleeved) - 0.04)
    };
    let v_past = 0.5 * r / len(sub(p.e, p.s)).max(1e-6);
    let past_from: f64 = if d.rest_fore.is_none() { 0.45 } else { 0.28 };
    let ball = |m: &mut Mesh, c: V3, past: f64| {
        let base = m.count();
        const LAT: usize = 12;
        for i in 0..=LAT {
            let ph = -std::f64::consts::FRAC_PI_2 + (i as f64 / LAT as f64) * std::f64::consts::PI;
            for j in 0..=AROUND {
                let th = (j as f64 / AROUND as f64) * std::f64::consts::TAU;
                let n = add(mul(add(mul(front, th.cos()), mul(side, th.sin())), ph.cos()), mul(axis, ph.sin()));
                let own = ph.sin() * if ph < 0.0 { v_up } else { v_down };
                let v = if past < 0.0 { 0.5 + own } else { worn(past_from.max(0.5 - past + rest * own - (1.0 - rest) * dot(n, du) * v_past)) };
                m.push(add(c, mul(n, r)), n, j as f64 / AROUND as f64, v);
            }
        }
        for i in 0..LAT {
            for j in 0..AROUND {
                let a = base + i * (AROUND + 1) + j;
                m.quad(a, a + AROUND + 1);
            }
        }
    };
    let c = p.e;
    let ball_from = m.count();
    m.elbow = Some(m.idx.len());
    // The elbow itself: the sleeve's ring turned about the hinge from the upper arm's way to the
    // forearm's, its front carried round the hinge and the rest of the way spread over the rings.
    {
        let sweep = ELBOW_SWEEP;
        let mut hinge = cross(du, df);
        if len(hinge) < 1e-3 {
            hinge = cross(du, if du[2].abs() < 0.9 { [0.0, 0.0, 1.0] } else { [1.0, 0.0, 0.0] });
        }
        let hinge = norm(hinge);
        let across = cross(hinge, du);
        let angle = dot(du, df).clamp(-1.0, 1.0).acos();
        let tube_front = |d: V3| {
            let f = sub([0.0, 0.0, 1.0], mul(d, d[2]));
            if len(f) < 1e-6 { norm(cross(d, [1.0, 0.0, 0.0])) } else { norm(f) }
        };
        let turn = |v: V3, k: V3, t: f64| add(add(mul(v, t.cos()), mul(cross(k, v), t.sin())), mul(k, dot(k, v) * (1.0 - t.cos())));
        let front0 = tube_front(du);
        let carried = turn(front0, hinge, angle);
        let wanted = tube_front(df);
        let direct = dot(cross(carried, wanted), df).atan2(dot(carried, wanted));
        // The way round nearer the last frame's, while within a sixth of a turn past the half.
        let kept = match near.filter(|n| n.is_finite()) {
            Some(near) => direct + std::f64::consts::TAU * js_round((near - direct) / std::f64::consts::TAU),
            None => direct,
        };
        let twist = if kept.abs() <= std::f64::consts::PI * (1.0 + 1.0 / 3.0) { kept } else { direct };
        m.twist = Some(twist);
        let mut inner_at = Vec::new();
        for i in 0..=sweep {
            let a = angle * (i as f64 / sweep as f64);
            let way = norm(add(mul(du, a.cos()), mul(across, a.sin())));
            let ring_front = norm(turn(turn(front0, hinge, a), way, twist * (i as f64 / sweep as f64)));
            let ring_side = norm(cross(way, ring_front));
            let outer = cross(way, hinge);
            let ph = -std::f64::consts::FRAC_PI_2 + (i as f64 / sweep as f64) * std::f64::consts::PI;
            let v = worn(0.5 + ph.sin() * if ph < 0.0 { v_up } else { v_down });
            for j in 0..=AROUND {
                let th = (j as f64 / AROUND as f64) * std::f64::consts::TAU;
                let round = add(mul(ring_front, th.cos()), mul(ring_side, th.sin()));
                let inner = dot(round, outer) < 0.2;
                let swept = if inner { mul(hinge, if dot(round, hinge) < 0.0 { -1.0 } else { 1.0 }) } else { round };
                let on_ball = add(mul(add(mul(front, th.cos()), mul(side, th.sin())), ph.cos()), mul(axis, ph.sin()));
                let mixed = lerp(swept, on_ball, rest);
                let n = if len(mixed) < 1e-3 { on_ball } else { norm(mixed) };
                m.push(add(c, mul(if inner { mixed } else { n }, r)), n, j as f64 / AROUND as f64, v);
                inner_at.push(inner);
            }
        }
        for i in 0..sweep {
            for j in 0..AROUND {
                let a = i * (AROUND + 1) + j;
                let b = a + AROUND + 1;
                // Raised, nothing drawn of the half drawn in.
                if rest < 1e-3 && (inner_at[a] || inner_at[a + 1] || inner_at[b] || inner_at[b + 1]) {
                    continue;
                }
                m.quad(ball_from + a, ball_from + b);
            }
        }
    }
    // Hanging, the elbow's ball takes the tubes' outline either side of it.
    if rest > 0.0 {
        let to = m.count();
        reach_out(d, &mut m, ball_from, to, &|_| c, &|_| r, &|_| 0.5, du, rest);
    }
    // The elbow's own pieces set back a little in depth, each vertex placed in their own texture.
    let settle = |mut m: Mesh| -> Mesh {
        let back = 0.08 * r * (1.0 - rest.powi(4));
        let n = m.count();
        let mut own = vec![0.0; n * 2];
        let per_ring = AROUND + 1;
        let sweep_rings = ELBOW_SWEEP + 1;
        let past_rings = 3;
        let end_rings = ((n - ball_from) / per_ring).saturating_sub(sweep_rings + past_rings);
        for i in ball_from..n {
            m.pos[i * 3 + 2] -= back;
            let ring = (i - ball_from) / per_ring;
            let (chart, t) = if ring < sweep_rings {
                (ELBOW_CHART_SWEEP, ring as f64 / ELBOW_SWEEP as f64)
            } else if ring < sweep_rings + past_rings {
                (ELBOW_CHART_PAST, (ring - sweep_rings) as f64 / (past_rings - 1) as f64)
            } else {
                (ELBOW_CHART_END, (ring - sweep_rings - past_rings) as f64 / (end_rings.max(2) - 1) as f64)
            };
            own[i * 2] = m.uv[i * 2];
            own[i * 2 + 1] = chart[0] + (chart[1] - chart[0]) * t;
            m.uv[i * 2] += ELBOW_U;
        }
        m.own = Some(own);
        m
    };
    // Bent, the sleeve goes on past the elbow's middle.
    let bend = ((1.0 - dot(du, df)) / 2.0 / 0.5).clamp(0.0, 1.0);
    if bend > 0.05 && !bare_from_elbow(d) {
        let end = add(c, mul(du, r * 0.9 * bend * if bare_row.is_none() { 1.0 } else { rest }));
        let past = v_past * 0.9 * bend * (1.0 - rest);
        m.gained = Some(m.idx.len());
        let rows = [0.5, past_from.max(0.5 - past / 2.0), past_from.max(0.5 - past)].map(worn);
        if d.rest_fore.is_some() {
            let tip = |turned: f64| worn(past_from.max(0.5 - past - (1.0 - rest) * turned.sin() * v_past));
            tube(&mut m, &[c, lerp(c, end, 0.5), end], &[r, r, r], &rows, AROUND, true, Some(&tip));
            return settle(m);
        }
        tube(&mut m, &[c, lerp(c, end, 0.5), end], &[r, r, r], &rows, AROUND, false, None);
        ball(&mut m, end, past);
    }
    settle(m)
}

/// `wristFit`: the forearm's bare skin past the cuff, or the wrist in it.
struct WristFit {
    h: Vec<V3>,
    size: f64,
    cuff_at: V3,
    cuff: f64,
    bare: bool,
    arm: f64,
    full: f64,
    fore: V3,
    off: V3,
}

fn wrist_fit(d: &Shape, p: &Pose, rest: f64) -> WristFit {
    let h = p.hand.clone();
    let size = len(sub(h[9], h[0]));
    let cuff_at = lerp(p.e, p.w, sleeve_end(d, rest));
    let cuff = d.radius[d.radius.len() - 1] * if d.rest_cuff.is_none() && d.rest_fore.is_none() { 1.0 - 0.32 } else { 1.0 } * 0.92;
    let bare = if d.rest_cuff.is_none() { len(sub(h[0], cuff_at)) > size * 0.15 } else { dot(sub(h[0], cuff_at), norm(sub(p.w, p.e))) > size * 0.15 };
    let full = d.bare.unwrap_or((size * 0.34).min(cuff));
    let arm = match d.bare {
        None => full,
        Some(b) => b.min(d.radius[d.radius.len() - 1] * 0.92),
    };
    let fore = norm(sub(p.w, p.e));
    let off = mul(norm([-fore[1], fore[0], 0.0]), d.bare_shift);
    WristFit { h, size, cuff_at, cuff, bare, arm, full, fore, off }
}

/// `cuffFace`: the cuff's end, from its rim in to just round the wrist; its v past the sleeve's 1.
#[allow(clippy::too_many_arguments)]
fn cuff_face(d: &Shape, m: &mut Mesh, p: &Pose, rest: f64, rim: f64, outline: f64, ends: V3) {
    let WristFit { h, size, cuff_at: on_bone, cuff, bare, arm, fore, off, .. } = wrist_fit(d, p, rest);
    // (A sleeve off its bone ends the way it last went, `ends`, as the tube's last ring is turned.)
    let dir = norm(if d.fore_shift.is_some() { ends } else { sub(on_bone, p.e) });
    // The end goes with the sleeve, the hole in it stays round the wrist.
    let cuff_at = if d.fore_shift.is_some() { add(on_bone, sleeve_aside(d, p.e, p.w, 1.0, rest)) } else { on_bone };
    let r = if bare { arm } else { (size * WRIST * 1.15).min(cuff) };
    let thin = if bare { arm * 0.85 } else { r };
    let dh = norm(sub(h[9], h[0]));
    let across = norm(cross(norm(cross(sub(h[5], h[0]), sub(h[17], h[0]))), dh));
    let c = if bare { add(on_bone, off) } else { add(h[0], mul(fore, dot(sub(on_bone, h[0]), fore))) };
    let c = sub(c, mul(dir, dot(sub(c, cuff_at), dir)));
    let hole_a = (rim * 0.97).min(r * 0.9);
    let hole_b = (rim * 0.97).min(thin * 0.9);
    let front = sub(across, mul(dir, dot(across, dir)));
    let front = if len(front) < 0.2 { norm(cross(dir, [1.0, 0.0, 0.0])) } else { norm(front) };
    let side = norm(cross(dir, front));
    // A bust's goes round as the sleeve's own rings do (from toward the viewer on, `turned` short of the hand's way), point
    // on point with its last: its u is the sleeve's there, for the end to wear what that wears beside it, and no crack
    // opens between the two.
    let own = sub([0.0, 0.0, 1.0], mul(dir, dir[2]));
    let l = len(own);
    let turned = if d.rest_fore.is_none() && l > 1e-3 { [dot(own, front) / l, dot(cross(own, front), dir) / l] } else { [1.0, 0.0] };
    let k = smoothstep(0.7, 0.9, dir[2]);
    let lined = d.rest_cuff.is_some();
    let mut rings: Vec<[f64; 4]> = vec![[0.0, rim + outline * k, rim + outline * k, 1.01], [0.0, rim, rim, 1.02]];
    if lined {
        rings.push([0.0, rim, rim, 1.06]);
    }
    for i in 1..=3 {
        let t = (i as f64 / 3.0) * if lined { 1.0 } else { k };
        rings.push([t, rim * (1.0 - t) + hole_a * t, rim * (1.0 - t) + hole_b * t, if lined { 1.06 + 0.04 * (i as f64 / 3.0) } else { 1.02 + 0.03 * (i as f64 / 3.0) }]);
    }
    let back = lined.then(|| mul(dir, -0.45 * rim));
    let base = m.count();
    for [t, ra, rb, v] in &rings {
        let at = match back {
            Some(back) => add(lerp(cuff_at, c, *t), mul(back, *t)),
            None => lerp(cuff_at, c, *t),
        };
        for j in 0..=AROUND {
            let th = (j as f64 / AROUND as f64) * std::f64::consts::TAU;
            let ca = (th.cos() * turned[0] + th.sin() * turned[1]) * ra;
            let sb = (th.sin() * turned[0] - th.cos() * turned[1]) * rb;
            m.push(add(at, add(mul(front, ca), mul(side, sb))), dir, j as f64 / AROUND as f64, *v);
        }
    }
    for i in 0..rings.len() - 1 {
        for j in 0..AROUND {
            let a = base + i * (AROUND + 1) + j;
            m.quad(a, a + AROUND + 1);
        }
    }
}

/// `arm3DWristMesh`: the wrist, from inside the cuff to the hand, run on into the heel of the palm
/// and closed there; its v (−2 at the cuff to −3 at the end), its u how deep in the cuff's shadow.
pub(crate) fn wrist_mesh(d: &Shape, p: &Pose, rest: f64) -> Mesh {
    wrist_mesh_as(d, p, rest, wrist_bare(d, p, rest))
}

/// `arm3DWristBare`: whether the arm at `p` has some of its forearm bare past the cuff: its wrist has a ring more then.
pub(crate) fn wrist_bare(d: &Shape, p: &Pose, rest: f64) -> bool {
    wrist_fit(d, p, rest).bare
}

/// `wrist_mesh`, `bare` or not as told.
pub(crate) fn wrist_mesh_as(d: &Shape, p: &Pose, rest: f64, bare: bool) -> Mesh {
    let mut m = Mesh::default();
    let WristFit { h, size, cuff_at, cuff, arm, full, fore, off, .. } = wrist_fit(d, p, rest);
    let rw = (size * WRIST).min(cuff);
    let rin = (size * WRIST * 1.15).min(cuff);
    let dh = norm(sub(h[9], h[0]));
    let n = norm(cross(sub(h[5], h[0]), sub(h[17], h[0])));
    let across = norm(cross(n, dh));
    let palm = size * 0.075;
    let aside = if d.rest_fore.is_none() { [0.0; 3] } else { sub(sub(h[0], p.e), mul(fore, dot(sub(h[0], p.e), fore))) };
    // What of it is inside a sleeve standing off its bone goes with the sleeve, else it would come out through its side.
    let held = sleeve_aside(d, p.e, p.w, 1.0, rest);
    let skin_to = d.rest_fore.is_some() && d.rest_cuff.is_none();
    let pts: Vec<V3> = if bare {
        vec![
            if bare_from_elbow(d) { add(p.e, off) } else { add(sub(cuff_at, mul(fore, size * 0.5)), if d.fore_shift.is_some() { held } else { off }) },
            add(cuff_at, off),
            add(lerp(cuff_at, h[0], 0.5), mul(off, 0.6)),
            h[0],
            add(h[0], mul(dh, size * 0.12)),
            add(h[0], mul(dh, size * 0.2)),
        ]
    } else {
        vec![
            add(sub(sub(h[0], mul(fore, size * if skin_to { 0.15 } else { 0.9 })), aside), held),
            add(sub(sub(h[0], mul(fore, size * if skin_to { 0.06 } else { 0.3 })), mul(aside, 0.7)), mul(held, 0.7)),
            h[0],
            add(h[0], mul(dh, size * 0.12)),
            add(h[0], mul(dh, size * 0.2)),
        ]
    };
    let k = 0.5 + 0.5 * smoothstep(0.25, 0.7, len(sub(h[0], cuff_at)) / 2.0 / size);
    let wide: Vec<f64> = if bare { vec![arm, arm, rw + (full - rw) * k, rw, rw * 0.95, rw * 0.7] } else { vec![rin, rw * 1.04, rw, rw * 0.95, rw * 0.7] };
    let thick: Vec<f64> = if bare { vec![arm * 0.85, arm * 0.85, rw * 0.7 + (full * 0.85 - rw * 0.7) * k, rw * 0.7, palm * 1.3, palm * 0.8] } else { vec![rin, rw, rw * 0.7, palm * 1.3, palm * 0.8] };
    const AR: usize = 16;
    let occ: Vec<f64> = if bare_from_elbow(d) {
        vec![0.0; 6]
    } else if bare {
        vec![1.0, 0.45, 0.0, 0.0, 0.0, 0.0]
    } else if skin_to {
        vec![0.0; 5]
    } else {
        vec![1.0, 0.4, 0.0, 0.0, 0.0]
    };
    struct Ring {
        at: V3,
        wide: f64,
        thick: f64,
        occ: f64,
        v: f64,
        tilt: f64,
    }
    let mut rings: Vec<Ring> = pts.iter().enumerate().map(|(i, at)| Ring { at: *at, wide: wide[i], thick: thick[i], occ: occ[i], v: -2.0 - i as f64 / (pts.len() - 1) as f64, tilt: 0.0 }).collect();
    // Bare from the elbow, it ends there round, as the drawn elbow is.
    if bare_from_elbow(d) {
        let back = norm(sub(pts[0], pts[1]));
        for k in 1..=4 {
            let t = (k as f64 / 4.0) * std::f64::consts::FRAC_PI_2 * 0.97;
            rings.insert(0, Ring { at: add(pts[0], mul(back, arm * 0.8 * t.sin())), wide: wide[0] * t.cos(), thick: thick[0] * t.cos(), occ: 0.0, v: -2.0, tilt: t });
        }
    }
    for i in 0..rings.len() {
        let r = &rings[i];
        let dd = norm(sub(rings[(rings.len() - 1).min(i + 1)].at, rings[i.saturating_sub(1)].at));
        let a = norm(sub(across, mul(dd, dot(across, dd))));
        let b = norm(cross(dd, a));
        for j in 0..=AR {
            let th = (j as f64 / AR as f64) * std::f64::consts::TAU;
            let (c, sn) = (th.cos(), th.sin());
            let out = norm(add(mul(a, c / r.wide), mul(b, sn / r.thick)));
            m.push(add(r.at, add(mul(a, c * r.wide), mul(b, sn * r.thick))), norm(sub(mul(out, r.tilt.cos()), mul(dd, r.tilt.sin()))), r.occ, r.v);
        }
    }
    for i in 0..rings.len() - 1 {
        for j in 0..AR {
            let a = i * (AR + 1) + j;
            m.quad(a, a + AR + 1);
        }
    }
    let centre = m.count() as u32;
    let last = ((rings.len() - 1) * (AR + 1)) as u32;
    m.push(add(pts[pts.len() - 1], mul(dh, palm * 0.5)), dh, 0.0, -3.0);
    for j in 0..AR as u32 {
        m.idx.extend_from_slice(&[last + j, centre, last + j + 1]);
    }
    m
}

/// `arm3DPalmAsModelled`: the drawn palm outline in the modelled palm's own terms at the drawn pose.
pub(crate) fn palm_as_modelled(h: &[V3], palm: Option<&[[f64; 2]]>) -> Option<Vec<[f64; 2]>> {
    let palm = palm?;
    let u = sub(h[9], h[0]);
    let lu = len(u);
    let lu2 = u[0].hypot(u[1]);
    let vh = norm(cross(norm(cross(u, sub(h[17], h[5]))), u));
    let sgn = if dot(vh, sub(h[17], h[5])) < 0.0 { -1.0 } else { 1.0 };
    let (mut px, mut py) = (-u[1] / lu2.max(1e-6), u[0] / lu2.max(1e-6));
    if px * (h[17][0] - h[5][0]) + py * (h[17][1] - h[5][1]) < 0.0 {
        (px, py) = (-px, -py);
    }
    let c = sgn * (vh[0] * px + vh[1] * py);
    let along = sgn * (vh[0] * u[0] + vh[1] * u[1]) / (lu2 * lu2).max(1e-6);
    if lu2 < 1e-6 || c < 0.25 {
        return Some(palm.to_vec());
    }
    Some(
        palm.iter()
            .map(|[a, b]| {
                let beta = ((b * lu2) / (c * lu)).clamp(-0.75, 0.75);
                [a - beta * lu * along, beta]
            })
            .collect(),
    )
}

/// `finger`: one finger as a tube along a smooth curve through its joints, as wide as drawn.
/// `between` (0–1, how far the hand is between gestures) narrows its root into the palm.
fn finger(d: &Shape, m: &mut Mesh, h: &[V3], ci: usize, chain: &[usize; 5], r: f64, between: f64) {
    let hid = d.hidden_fingers.contains(&ci);
    let drawn = if hid { 0.0 } else { d.fingers.get(ci).copied().unwrap_or(0.0) };
    let from = if chain[0] == 0 { 1 } else { 0 };
    let fr = if drawn > r * 0.5 && drawn < r * 1.6 { drawn } else { r };
    let own = d.key_profile.get(ci).cloned().flatten();
    let prof: Option<Vec<f64>> = if hid {
        None
    } else {
        match own {
            Some(own) => (own.len() >= 2).then_some(own),
            None => d.finger_profile.get(ci).cloned(),
        }
    };
    let width = |x: f64| match prof.as_ref().filter(|p| p.len() >= 2) {
        None => fr * (1.05 - 0.5 * x.powf(1.2)),
        Some(prof) => {
            let k = ((x - 0.06) / 0.88 * (prof.len() - 1) as f64).clamp(0.0, (prof.len() - 1) as f64);
            let i = (prof.len() - 2).min(k.floor() as usize);
            // (Not `clamp`, which panics where a pose's far-off joints leave `r` no number.)
            (prof[i] + (prof[i + 1] - prof[i]) * (k - i as f64)).max(r * 0.4).min(r * 1.7)
        }
    };
    let tipped = |x: f64| width(x) * (1.0 - 0.4 * ((x - 0.72) / 0.28).clamp(0.0, 1.0).powf(1.5));
    let (mut pts, mut radii, mut vs): (Vec<V3>, Vec<f64>, Vec<f64>) = (Vec::new(), Vec::new(), Vec::new());
    let at = |i: i64| h[chain[(i.max(from as i64) as usize).min(chain.len() - 1)]];
    const SUB: usize = 6;
    let inner = if ci > 0 { 1 } else { 0 };
    if inner == 1 {
        // Between gestures, deeper and narrowed into the palm: passing edge on, the root's open
        // end stood past the plate as a square stub.
        pts.push(add(h[chain[1]], mul(sub(h[0], h[chain[1]]), 0.15 + 0.2 * between)));
        radii.push(width(0.0) * (1.0 - 0.6 * between));
        vs.push(0.0);
    }
    for i in from..chain.len() - 1 {
        for s in 0..SUB {
            let i = i as i64;
            pts.push(catmull(at(i - 1), at(i), at(i + 1), at(i + 2), s as f64 / SUB as f64));
            radii.push(tipped((i as f64 - from as f64 + s as f64 / SUB as f64) / (chain.len() - 1 - from) as f64));
            vs.push(0.0);
        }
    }
    let tip_r = tipped(1.0);
    let tip = h[chain[chain.len() - 1]];
    let last = pts[pts.len() - 1];
    let tip_dir = norm(sub(tip, last));
    pts.push(sub(tip, mul(tip_dir, tip_r.min(len(sub(tip, last)) * 0.8))));
    radii.push(tip_r);
    vs.push(0.0);
    let first = m.count();
    tube(m, &pts, &radii, &vs, 14, true, None);
    let rings = (m.count() - first) / 15;
    for v in first..m.count() {
        let f = (((v - first) / 15) as f64 - inner as f64).max(0.0) / ((rings - 1 - inner) as f64).max(1.0);
        m.tip.get_or_insert_default().push(((f - 0.86) / 0.14).clamp(0.0, 1.0));
        m.along.get_or_insert_default().push(f);
        m.part.get_or_insert_default().push(ci as f64);
        let i = (v - first) / 15;
        let dir = if i < pts.len() - 1 { norm(sub(pts[(pts.len() - 1).min(i + 1)], pts[i.saturating_sub(1)])) } else { tip_dir };
        m.face.get_or_insert_default().push(dir[2].abs());
    }
}

/// `arm3DSameFace`: whether two hands show the same face (palm or back) to the viewer, their
/// knuckle lines turning the same way about the wrist.
pub(crate) fn same_face(a: &[V3], b: &[V3]) -> bool {
    let z = |h: &[V3]| (h[5][0] - h[0][0]) * (h[17][1] - h[0][1]) - (h[5][1] - h[0][1]) * (h[17][0] - h[0][0]);
    z(a) * z(b) > 0.0
}

/// `knucklesAcross`: the knuckles' extent across the palm (least, most), in the palm's own
/// measure (as `palm_ring` lays the outline).
fn knuckles_across(h: &[V3]) -> [f64; 2] {
    let u = sub(h[9], h[0]);
    let mut v = mul(norm(cross(norm(cross(u, sub(h[17], h[5]))), u)), len(u));
    if dot(v, sub(h[17], h[5])) < 0.0 {
        v = mul(v, -1.0);
    }
    let uu = dot(u, u);
    let bs = [5, 9, 13, 17].map(|j| dot(sub(h[j], h[0]), v) / uu);
    [bs.iter().fold(f64::INFINITY, |m, &x| js_min(m, x)), bs.iter().fold(f64::NEG_INFINITY, |m, &x| js_max(m, x))]
}

/// `narrowedPalm`: the drawn palm narrowed to the knuckles as `h` has them, where they lie closer
/// together than on `drawn` (the hand the outline was drawn on): between two gestures a hand
/// turning from one face to the other draws its knuckle line in to nothing and out again.
fn narrowed_palm(h: &[V3], palm: &[[f64; 2]], drawn: &[V3], amount: f64) -> Vec<[f64; 2]> {
    let [l0, h0] = knuckles_across(drawn);
    let [l1, h1] = knuckles_across(h);
    let k = (h1 - l1) / js_max(1e-6, h0 - l0);
    // (`!(k < 0.97) || !(amount > 0)`: NaN leaves it as drawn.)
    if k.is_nan() || k >= 0.97 || amount.is_nan() || amount <= 0.0 {
        return palm.to_vec();
    }
    let c0 = (l0 + h0) / 2.0;
    let c1 = (l1 + h1) / 2.0;
    let by = (k / 0.97).sqrt();
    // Comes on as the knuckles draw in past 0.97 (and as `amount` does).
    let g = ((0.97 - k) / 0.1).min(1.0) * amount.min(1.0);
    palm.iter().map(|&[a, b]| [a, b + (c1 + (b - c0) * by - b) * g]).collect()
}

/// `arm3DHandMesh`: the fingers, and the palm as a thick plate in the drawn palm's shape, set
/// back a little so a finger is over it wherever the two meet. With `drawn` (the hand the palm was
/// drawn on and how far between gestures it is, given only between them), the palm narrowed to
/// the knuckles where they have drawn in, by that much, and the joins between palm and fingers
/// closed up by as much.
pub(crate) fn hand_mesh(d: &Shape, p: &Pose, palm: Option<&[[f64; 2]]>, drawn: Option<(&[V3], f64)>) -> Mesh {
    let mut m = Mesh { along: Some(Vec::new()), tip: Some(Vec::new()), part: Some(Vec::new()), face: Some(Vec::new()), ..Mesh::default() };
    let h = &p.hand;
    let size = len(sub(h[9], h[0]));
    let r = size * 0.085;
    let between = drawn.map_or(0.0, |(_, amount)| amount.clamp(0.0, 1.0));
    for (ci, chain) in HAND_CHAINS.iter().enumerate() {
        finger(d, &mut m, h, ci, chain, r, between);
    }
    let thick = 1.0 + 0.6 * between;
    let n = norm(cross(sub(h[5], h[0]), sub(h[17], h[0])));
    let mut across = norm(cross(n, sub(h[9], h[0])));
    if dot(across, sub(h[1], h[0])) < 0.0 {
        across = mul(across, -1.0);
    }
    let heel = (size * WRIST - r * 0.82).max(0.0);
    let (ring, rims) = match palm.filter(|p| p.len() >= 6) {
        Some(palm) => match drawn {
            Some((drawn, amount)) => palm_ring(h, n, &narrowed_palm(h, palm, drawn, amount), r, between),
            None => palm_ring(h, n, palm, r, between),
        },
        None => {
            let ring: Vec<V3> = std::iter::once(add(h[0], mul(across, heel))).chain([1, 5, 9, 13, 17].iter().map(|&i| h[i])).chain(std::iter::once(sub(h[0], mul(across, heel)))).collect();
            let rims = vec![r * 0.82; ring.len()];
            (ring, rims)
        }
    };
    let c = mul(ring.iter().fold([0.0; 3], |acc, q| add(acc, *q)), 1.0 / ring.len() as f64);
    let palm_from = m.count();
    for sgn in [1.0, -1.0] {
        let b = m.count();
        // Between gestures thicker, nearer the fingers' roots.
        let off = mul(n, sgn * r * 0.8 * thick);
        m.push(add(c, off), mul(n, sgn), 0.0, 0.0);
        for q in &ring {
            m.push(add(*q, off), norm(add(mul(n, sgn), mul(norm(sub(*q, c)), 0.6))), 0.0, 0.0);
        }
        // Wound so the plate's outer side is its front.
        let want = mul(n, sgn);
        for i in 0..ring.len() {
            let i1 = (b + 1 + i) as u32;
            let i2 = (b + 1 + (i + 1) % ring.len()) as u32;
            let g = cross(sub(ring[i], c), sub(ring[(i + 1) % ring.len()], c));
            if dot(g, want) < 0.0 {
                m.idx.extend_from_slice(&[b as u32, i1, i2]);
            } else {
                m.idx.extend_from_slice(&[b as u32, i2, i1]);
            }
        }
    }
    // The palm's edge, joining the two plates: as much thicker as they are apart.
    let closed: Vec<V3> = ring.iter().copied().chain(std::iter::once(ring[0])).collect();
    let closed_rims: Vec<f64> = rims.iter().copied().chain(std::iter::once(rims[0])).map(|x| x * thick).collect();
    tube(&mut m, &closed, &closed_rims, &vec![0.0; ring.len() + 1], 12, false, None);
    while m.part.as_ref().unwrap().len() < m.count() {
        m.part.as_mut().unwrap().push(5.0);
        m.along.as_mut().unwrap().push(0.0);
        m.tip.as_mut().unwrap().push(0.0);
        m.face.as_mut().unwrap().push(0.0);
    }
    for i in palm_from..m.count() {
        m.pos[i * 3 + 2] -= r * 1.2;
    }
    m
}

/// `palmRing`: the drawn palm's outline in the palm's plane, taken in by the rim's thickness.
/// `between` (0–1, between gestures) keeps a little past the knuckle line whatever the fingers do.
pub(crate) fn palm_ring(h: &[V3], n: V3, outline: &[[f64; 2]], r: f64, between: f64) -> (Vec<V3>, Vec<f64>) {
    let u = sub(h[9], h[0]);
    let mut v = mul(norm(cross(norm(cross(u, sub(h[17], h[5]))), u)), len(u));
    if dot(v, sub(h[17], h[5])) < 0.0 {
        v = mul(v, -1.0);
    }
    let uu = dot(u, u);
    #[derive(Clone, Copy)]
    struct Knuckle {
        a: f64,
        b: f64,
        keep: f64,
    }
    let mut kn: Vec<Knuckle> = [5, 9, 13, 17]
        .iter()
        .map(|&j| {
            let k = sub(h[j], h[0]);
            let bone = norm(sub(h[j + 1], h[j]));
            Knuckle { a: dot(k, u) / uu, b: dot(k, v) / uu, keep: 1.0 - smoothstep(0.2, 0.7, dot(bone, n).abs()) }
        })
        .collect();
    kn.sort_by(|p, q| p.b.total_cmp(&q.b));
    let kn_at = |b: f64| -> Knuckle {
        if b <= kn[0].b {
            return kn[0];
        }
        for i in 0..kn.len() - 1 {
            let (p, q) = (kn[i], kn[i + 1]);
            if b <= q.b {
                let t = (b - p.b) / (q.b - p.b).max(1e-6);
                return Knuckle { a: p.a + (q.a - p.a) * t, b, keep: p.keep + (q.keep - p.keep) * t };
            }
        }
        kn[kn.len() - 1]
    };
    let (lo, hi) = (kn[0], kn[kn.len() - 1]);
    let on_plane = |j: usize| [dot(sub(h[j], h[0]), u) / uu, dot(sub(h[j], h[0]), v) / uu];
    let (t0, t1) = (on_plane(2), on_plane(5));
    let ca = outline.iter().map(|q| q[0]).sum::<f64>() / outline.len() as f64;
    let cb = outline.iter().map(|q| q[1]).sum::<f64>() / outline.len() as f64;
    let filled: Vec<[f64; 2]> = outline
        .iter()
        .map(|&[a, b]| {
            let (da, db) = (a - ca, b - cb);
            let (ea, eb) = (t1[0] - t0[0], t1[1] - t0[1]);
            let den = da * eb - db * ea;
            if den.abs() < 1e-9 {
                return [a, b];
            }
            let s = ((t0[0] - ca) * eb - (t0[1] - cb) * ea) / den;
            let t = ((t0[0] - ca) * db - (t0[1] - cb) * da) / den;
            if (0.0..=1.0).contains(&t) && s > 1.0 { [ca + da * s, cb + db * s] } else { [a, b] }
        })
        .collect();
    let rims: Vec<f64> = filled.iter().map(|&[a, b]| r * 0.82 * (1.0 - 0.6 * smoothstep(0.0, 0.08, a - kn_at(b).a))).collect();
    let pts: Vec<V3> = filled
        .iter()
        .map(|&[a, b]| {
            let k = kn_at(b);
            let past = a > k.a;
            let a2 = if past { k.a + js_max((a - k.a) * k.keep, js_min(a - k.a, between * 0.9 * r / uu.sqrt())) } else { a };
            let b2 = if !past {
                b
            } else if b > hi.b {
                hi.b + (b - hi.b) * hi.keep
            } else if b < lo.b {
                lo.b + (b - lo.b) * lo.keep
            } else {
                b
            };
            add(h[0], add(mul(u, a2), mul(v, b2)))
        })
        .collect();
    let mid = mul(pts.iter().fold([0.0; 3], |acc, q| add(acc, *q)), 1.0 / pts.len() as f64);
    let ring = pts
        .iter()
        .enumerate()
        .map(|(i, q)| {
            let dq = len(sub(*q, mid));
            add(mid, mul(sub(*q, mid), (1.0 - rims[i] / dq.max(1e-6)).max(0.3)))
        })
        .collect();
    (ring, rims)
}

#[cfg(test)]
impl Mesh {
    /// Its vertex `i`, for tests.
    pub(crate) fn vertex(&self, i: usize) -> V3 {
        self.at(i)
    }
}
