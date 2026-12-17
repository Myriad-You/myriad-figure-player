//! A cloth cut out of one of her layers and drawn as a piece of its own while the arm under it is
//! away from where it hangs (`Arm3DClothLayer`, `arm3dClothLayer.ts`): the layer wears its picture
//! without the cloth meanwhile. With the arm hanging and the cloth come to rest it is the layer's
//! own picture again, to the pixel.

use std::collections::HashMap;

use super::cloth::{Limb, Sim, cut, mesh, over, pin};
use super::math::{V3, smoothstep};
use super::picture::Tex;

/// The limbs stand this much off the cloth (shares of their thickness): on them, it showed the
/// sleeve's edge through its own.
const OFF: f64 = 1.08;
/// Back where it was drawn, it is the layer's again after this long still (seconds), brought there
/// over the last of it.
const STILL: f64 = 0.6;

/// `Arm3DClothArm`: the hanging arm the cloth lies on (the canvas), its two halves' thickness,
/// and its side of the picture (1 right, −1 left).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ClothArm {
    pub(crate) s: V3,
    pub(crate) e: V3,
    pub(crate) w: V3,
    pub(crate) upper: f64,
    pub(crate) fore: f64,
    pub(crate) side: f64,
}

/// The layer a cloth is cut from: where it lies on the canvas and in the atlas, its pixels as the
/// atlas holds them (premultiplied, `aw` × `ah`), and its mesh at rest (positions, triangles).
pub(crate) struct Host<'a> {
    pub(crate) rect: [f64; 4],
    /// Where in the atlas, in shares of its rows on the GPU (for drawing from it, `Layer::uv_rect`) and in its pixels
    /// (for reading it).
    pub(crate) atlas_rect: [f64; 4],
    pub(crate) atlas_pixels: [f64; 4],
    pub(crate) atlas: &'a [u8],
    pub(crate) aw: usize,
    pub(crate) ah: usize,
    pub(crate) rest: &'a [[f32; 2]],
    pub(crate) indices: &'a [u32],
}

/// The cloth as drawn this frame: its nodes where they are, what of it lies under the forearm and
/// what over it.
#[derive(Debug, Clone, PartialEq)]
pub struct ClothDraw {
    pub host: usize,
    pub(crate) over: std::sync::Arc<Vec<usize>>,
    pub(crate) xy: Vec<[f32; 2]>,
    pub(crate) uv: std::sync::Arc<Vec<[f32; 2]>>,
    pub under: Vec<u32>,
    pub front: Vec<u32>,
    pub piece: Tex,
    /// Where the layer's picture lies in the piece's (`own.uv`: offset and scale).
    pub(crate) piece_uv: [f32; 4],
}

#[derive(Debug, Clone)]
pub(crate) struct ClothLayer {
    pub(crate) awake: bool,
    calm: f64,
    to: Vec<f32>,
    pub(crate) host: usize,
    /// What the figure draws over the layer: over the cloth too.
    pub(crate) over: std::sync::Arc<Vec<usize>>,
    pub(crate) count: usize,
    pub(crate) idx: Vec<u32>,
    sim: Sim,
    rest: Vec<f32>,
    /// Each node on the layer's own mesh: three of its vertices and their shares.
    on_at: Vec<u32>,
    on_share: Vec<f32>,
    uv: std::sync::Arc<Vec<[f32; 2]>>,
    pub(crate) piece: Tex,
    piece_uv: [f32; 4],
    pub(crate) without: Tex,
    arm: ClothArm,
    fore: Option<(V3, V3)>,
    clear: f64,
}

impl Host<'_> {
    /// Its pixels' rectangle in the atlas, `[x, y, w, h]`: its region rounded (`Math.round`), at least a pixel.
    pub(crate) fn crop(&self) -> [usize; 4] {
        let at = |v: f64| (v + 0.5).floor() as usize;
        let a = self.atlas_pixels;
        [at(a[0]), at(a[1]), at(a[2]).max(1), at(a[3]).max(1)]
    }
}

impl ClothLayer {
    /// `bind`: the cloth `host` draws over the arm, if it draws one; none where it draws none (or
    /// none that can be cut here).
    pub(crate) fn bind(layer: usize, src: &Host, over_layers: Vec<usize>, arm: ClothArm) -> Option<ClothLayer> {
        let [x, y, w, h] = src.rect;
        let [sx, sy, sw, sh] = src.crop();
        let (kx, ky) = (sw as f64 / w, sh as f64 / h);
        let at = |q: V3| [(q[0] - x) * kx, (q[1] - y) * ky];
        // (Before the layer's picture is read at all: most layers are nowhere near the arm.)
        let [ax, ay] = at(arm.s);
        let reach = (arm.e[0] - arm.s[0]).hypot(arm.e[1] - arm.s[1]) * kx;
        if ax < -reach || ay < -reach || ax > sw as f64 + reach || ay > sh as f64 + reach {
            return None;
        }
        if sx + sw > src.aw || sy + sh > src.ah {
            return None;
        }
        let mut pixels = vec![0u8; sw * sh * 4];
        for row in 0..sh {
            let from = ((sy + row) * src.aw + sx) * 4;
            pixels[row * sw * 4..(row + 1) * sw * 4].copy_from_slice(&src.atlas[from..from + sw * 4]);
        }
        let cloth = cut(&pixels, sw, sh, at(arm.s), at(arm.e), arm.upper * kx, arm.side)?;
        let grid = mesh(&cloth, sw, (0.3 * arm.upper).max(12.0) * kx)?;
        let count = grid.pos.len() / 2;
        let mut rest = vec![0f32; count * 3];
        let mut pins = vec![0f32; count];
        let mut uv = vec![[0f32; 2]; count];
        let (ux, uy) = (arm.e[0] - arm.s[0], arm.e[1] - arm.s[1]);
        let long = ux * ux + uy * uy;
        let mut fixed = 0;
        for i in 0..count {
            // (As Float32Array holds them.)
            let px = (x + grid.pos[i * 2] as f64 / kx) as f32 as f64;
            let py = (y + grid.pos[i * 2 + 1] as f64 / ky) as f32 as f64;
            rest[i * 3] = px as f32;
            rest[i * 3 + 1] = py as f32;
            rest[i * 3 + 2] = over(from_limb(px, py, arm.s, arm.e), arm.upper * OFF).max(over(from_limb(px, py, arm.e, arm.w), arm.fore * OFF)) as f32;
            uv[i] = [
                (src.atlas_rect[0] + grid.pos[i * 2] as f64 / sw as f64 * src.atlas_rect[2]) as f32,
                (src.atlas_rect[1] + grid.pos[i * 2 + 1] as f64 / sh as f64 * src.atlas_rect[3]) as f32,
            ];
            pins[i] = pin(((px - arm.s[0]) * ux + (py - arm.s[1]) * uy) / long, grid.from_seam[i] as f64) as f32;
            if pins[i] >= 1.0 {
                fixed += 1;
            }
        }
        // Hung from nothing, it is not this arm's cloth to move.
        if fixed < 2 {
            return None;
        }
        let (on_at, on_share) = on_mesh(&rest, count, src.rest, src.indices)?;
        let idx: Vec<u32> = grid.idx.iter().map(|&i| i as u32).collect();
        let sim = Sim::new(&rest, &pins, &grid.links, grid.near, long.sqrt(), &idx);
        // The piece's own picture (a little past its box: beyond it, nothing), and the layer's
        // without it.
        let bx = cloth.x0.saturating_sub(2);
        let by = cloth.y0.saturating_sub(2);
        let bw = (cloth.x1 + 2).min(sw) - bx;
        let bh = (cloth.y1 + 2).min(sh) - by;
        let mut own = vec![0u8; bw * bh * 4];
        let mut left = pixels.clone();
        for yy in cloth.y0..cloth.y1 {
            for xx in cloth.x0..cloth.x1 {
                let p = yy * sw + xx;
                let kind = cloth.piece[p];
                if kind == 0 {
                    continue;
                }
                let q = ((yy - by) * bw + (xx - bx)) * 4;
                own[q..q + 4].copy_from_slice(&pixels[p * 4..p * 4 + 4]);
                if kind != 2 {
                    left[p * 4..p * 4 + 4].fill(0);
                }
            }
        }
        // (Premultiplied as read, sampled as the atlas is.)
        let piece = Tex { premultiplied: true, ..Tex::new(own, bw, bh, true) };
        let without = Tex { premultiplied: true, ..Tex::new(left, sw, sh, true) };
        let piece_uv = [-(bx as f32) / bw as f32, -(by as f32) / bh as f32, sw as f32 / bw as f32, sh as f32 / bh as f32];
        Some(ClothLayer {
            awake: false,
            calm: 0.0,
            to: rest.clone(),
            host: layer,
            over: std::sync::Arc::new(over_layers),
            count,
            idx,
            sim,
            rest,
            on_at,
            on_share,
            uv: std::sync::Arc::new(uv),
            piece,
            piece_uv,
            without,
            arm,
            fore: None,
            clear: 0.0,
        })
    }

    /// `step`: this frame's cloth, `dt` on: the layer's vertices where they now are (`now`, before
    /// her body's lean), the arm's joints as they now lie (`s`, `e`, `w`, likewise), `active` how
    /// far it is from hanging (0 hanging, 1 away). One layer wears one cloth's cut at a time
    /// (`worn`: by layer, the cloth's piece): a second cloth of the same layer stays in it until the
    /// first is back.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn step(&mut self, now: &[[f32; 2]], s: V3, e: V3, w: V3, active: f64, dt: f64, worn: &mut HashMap<usize, u64>) {
        if !self.awake && active <= 0.0 {
            return;
        }
        for i in 0..self.count {
            let [x, y] = on_layer(now, &self.on_at[i * 3..i * 3 + 3], &self.on_share[i * 3..i * 3 + 3]);
            self.to[i * 3] = x;
            self.to[i * 3 + 1] = y;
            self.to[i * 3 + 2] = self.rest[i * 3 + 2];
        }
        if !self.awake {
            // The layer's picture without the cloth, and the cloth where the layer has it now.
            if worn.contains_key(&self.host) {
                return;
            }
            self.sim.reset(&self.to);
            worn.insert(self.host, self.piece.id);
            self.awake = true;
            self.calm = 0.0;
        }
        // (The body lies at the hanging shoulder's depth: the cloth's own are from there.)
        let z = self.arm.s[2];
        let lower = |q: V3| [q[0], q[1], q[2] - z];
        self.fore = Some((lower(e), lower(w)));
        // (Hanging, the forearm's top is drawn under it; away, only what is clear of the whole
        // sleeve is over it.)
        self.clear = self.arm.fore * OFF * active.clamp(0.0, 1.0);
        // (The upper arm alone carries it: the forearm comes out from under it, and what of it
        // hangs past the elbow hangs free.)
        self.sim.step(&self.to, &[Limb { a: lower(s), b: lower(e), r: self.arm.upper * OFF, worn: true }], active, dt);
        if active > 1e-3 {
            self.calm = 0.0;
            return;
        }
        self.calm += dt;
        let still = smoothstep(STILL / 3.0, STILL, self.calm);
        self.sim.settle(&self.to, still);
        if still >= 1.0 {
            self.sleep(worn);
        }
    }

    fn sleep(&mut self, worn: &mut HashMap<usize, u64>) {
        if worn.get(&self.host) == Some(&self.piece.id) {
            worn.remove(&self.host);
        }
        self.awake = false;
    }

    /// `drawn`: the cloth to draw this frame: what of it lies under the forearm (nearer the body
    /// than the forearm's middle there), and what over it.
    pub(crate) fn drawn(&self) -> ClothDraw {
        let x = &self.sim.x;
        let xy: Vec<[f32; 2]> = (0..self.count).map(|i| [x[i * 3], x[i * 3 + 1]]).collect();
        let (mut under, mut front) = (Vec::new(), Vec::new());
        for t in self.idx.chunks(3) {
            let (a, b, c) = (t[0] as usize * 3, t[1] as usize * 3, t[2] as usize * 3);
            let mean = |k: usize| (x[a + k] as f64 + x[b + k] as f64 + x[c + k] as f64) / 3.0;
            let over = match self.fore {
                None => true,
                Some((fa, fb)) => mean(2) >= self.clear + limb_depth(mean(0), mean(1), fa, fb),
            };
            if over { front.extend_from_slice(t) } else { under.extend_from_slice(t) }
        }
        self.folded(xy, under, front)
    }

    /// The cloth lying as given: its nodes, and which of its triangles lie under the forearm and which over it.
    pub(crate) fn folded(&self, xy: Vec<[f32; 2]>, under: Vec<u32>, front: Vec<u32>) -> ClothDraw {
        ClothDraw { host: self.host, over: self.over.clone(), xy, uv: self.uv.clone(), under, front, piece: self.piece.clone(), piece_uv: self.piece_uv }
    }
}

/// `limbDepth`: how deep the limb a–b's middle lies where it passes nearest (x, y).
fn limb_depth(x: f64, y: f64, a: V3, b: V3) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let l = dx * dx + dy * dy;
    let t = if l < 1e-9 { 0.0 } else { (((x - a[0]) * dx + (y - a[1]) * dy) / l).clamp(0.0, 1.0) };
    a[2] + (b[2] - a[2]) * t
}

/// `fromLimb`: how far (x, y) is from the limb a–b on the picture.
fn from_limb(x: f64, y: f64, a: V3, b: V3) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let l = dx * dx + dy * dy;
    let t = if l < 1e-9 { 0.0 } else { (((x - a[0]) * dx + (y - a[1]) * dy) / l).clamp(0.0, 1.0) };
    (x - a[0] - dx * t).hypot(y - a[1] - dy * t)
}

/// A node where the layer's vertices now are (`now`): its three (`at`) by their shares, summed as the web sums them, in
/// doubles, and kept in singles once (`Arm3DClothLayer.step`).
pub(crate) fn on_layer(now: &[[f32; 2]], at: &[u32], share: &[f32]) -> [f32; 2] {
    let (mut x, mut y) = (0f64, 0f64);
    for (&v, &s) in at.iter().zip(share) {
        let v = now.get(v as usize).copied().unwrap_or([0.0; 2]);
        x += v[0] as f64 * s as f64;
        y += v[1] as f64 * s as f64;
    }
    [x as f32, y as f32]
}

/// `onMesh`: each node (`rest`, x y z triples) on a mesh as it rests (`at`): the triangle it lies
/// in, or the one it lies nearest, and its shares of that one's corners.
pub(crate) fn on_mesh(rest: &[f32], count: usize, at: &[[f32; 2]], indices: &[u32]) -> Option<(Vec<u32>, Vec<f32>)> {
    let tris = indices.len() / 3;
    // (Float32Array, as the web keeps them.)
    let mut inv = vec![[0f32; 4]; tris];
    let mut ok = vec![false; tris];
    let p = |i: u32| at.get(i as usize).copied().unwrap_or([0.0; 2]);
    for t in 0..tris {
        let (a, b, c) = (p(indices[t * 3]), p(indices[t * 3 + 1]), p(indices[t * 3 + 2]));
        let (m00, m01) = (b[0] as f64 - a[0] as f64, c[0] as f64 - a[0] as f64);
        let (m10, m11) = (b[1] as f64 - a[1] as f64, c[1] as f64 - a[1] as f64);
        let det = m00 * m11 - m01 * m10;
        if det.abs() < 1e-9 {
            continue;
        }
        ok[t] = true;
        inv[t] = [(m11 / det) as f32, (-m01 / det) as f32, (-m10 / det) as f32, (m00 / det) as f32];
    }
    let mut out_at = vec![0u32; count * 3];
    let mut share = vec![0f32; count * 3];
    for i in 0..count {
        let (x, y) = (rest[i * 3] as f64, rest[i * 3 + 1] as f64);
        let (mut best, mut best_in, mut b1, mut b2) = (None, f64::NEG_INFINITY, 0.0, 0.0);
        for t in 0..tris {
            if !ok[t] {
                continue;
            }
            let a = p(indices[t * 3]);
            let (px, py) = (x - a[0] as f64, y - a[1] as f64);
            let m = inv[t].map(f64::from);
            let u = m[0] * px + m[1] * py;
            let v = m[2] * px + m[3] * py;
            let inside = u.min(v).min(1.0 - u - v);
            if inside <= best_in {
                continue;
            }
            (best_in, best, b1, b2) = (inside, Some(t), u, v);
            if inside >= 0.0 {
                break;
            }
        }
        let t = best?;
        out_at[i * 3..i * 3 + 3].copy_from_slice(&indices[t * 3..t * 3 + 3]);
        share[i * 3..i * 3 + 3].copy_from_slice(&[(1.0 - b1 - b2) as f32, b1 as f32, b2 as f32]);
    }
    Some((out_at, share))
}
