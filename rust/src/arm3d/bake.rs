//! The sleeve's one texture, made on the very mesh it is worn on (`arm3DBake`, `BAKE_FS`):
//! the portrait where it lies hanging, then the gesture's picture where it lies raised; first
//! come, first kept. The web draws the mesh in its own (u, v) into a framebuffer and reads it
//! back; here the same triangles are filled on the CPU, at pixel centres, each texel taking its
//! colour from the picture where that picture's pose puts it, as the parity runs' GPU (Metal) draws
//! and samples them: corners on a 256th of a texel, weights between texels of 8 bits, what is sampled
//! to a 16th of a byte, a picture with mipmaps read from the levels its triangle asks for (one a
//! triangle; in a sliver a GPU may choose texel by texel).

use std::sync::Arc;

use super::mesh::{AROUND, ELBOW_CHART_PAST, Mesh, RINGS, sleeve_mesh};
use super::model::Shape;
use super::motion::Pose;
use super::prepare::{bare_below_sleeve, cloth_cuff_mouth, cloth_fill, ring_fill, spread_fill};

/// `BAKE_W`, `BAKE_H`, `ELBOW_SIZE`.
pub(crate) const BAKE_W: usize = 1024;
pub(crate) const BAKE_H: usize = 2048;
pub(crate) const ELBOW_SIZE: usize = 512;
/// How far up the forearm (elbow 0, wrist 1) the elbow's undrawn cloth is taken from, first to last.
pub(crate) const ELBOW_FROM: [f64; 3] = [0.45, 0.3, 0.6];
/// How far past what is drawn of the elbow (its texels) that cloth comes in.
const ELBOW_REACH: usize = 24;

/// A picture to sample: straight RGBA, clamped at its edges, with its mipmaps where the web's
/// texture has them.
#[derive(Debug, Clone)]
pub(crate) struct Source(Arc<Vec<Level>>);

/// What a shader reads of a sampled value, `v` in bytes: 0–1 as a float, to a 16th of a byte. (So a value half way
/// between two bytes is written as the one its float lies nearer.)
fn read(v: f64) -> f64 {
    ((v * 16.0 + 0.5).floor() / 16.0 / 255.0) as f32 as f64
}

/// The byte a value 0–1 is written as.
fn byte(v: f64) -> u8 {
    (v * 255.0).round().clamp(0.0, 255.0) as u8
}

/// One of a picture's levels: RGBA, `width` × `height`.
#[derive(Debug)]
struct Level {
    pixels: Vec<u8>,
    width: usize,
    height: usize,
}

impl Level {
    /// The four texels about (`u`, `v`) (their first bytes) and how far across them it is, in 256ths.
    fn corners(&self, u: f64, v: f64) -> ([usize; 4], f64, f64) {
        let x = (u * self.width as f64 - 0.5).clamp(0.0, (self.width - 1) as f64);
        let y = (v * self.height as f64 - 0.5).clamp(0.0, (self.height - 1) as f64);
        let (x0, y0) = (x.floor() as usize, y.floor() as usize);
        let (x1, y1) = ((x0 + 1).min(self.width - 1), (y0 + 1).min(self.height - 1));
        let at = |x: usize, y: usize| (y * self.width + x) * 4;
        ([at(x0, y0), at(x1, y0), at(x0, y1), at(x1, y1)], ((x - x0 as f64) * 256.0).round() / 256.0, ((y - y0 as f64) * 256.0).round() / 256.0)
    }

    /// `texture(…, uv)` of this level alone, in bytes: bilinear, clamped to the edge.
    fn sample(&self, u: f64, v: f64) -> [f64; 4] {
        let ([a, b, c, d], tx, ty) = self.corners(u, v);
        let at = |i: usize, k: usize| self.pixels[i + k] as f64;
        std::array::from_fn(|k| (at(a, k) * (1.0 - tx) + at(b, k) * tx) * (1.0 - ty) + (at(c, k) * (1.0 - tx) + at(d, k) * tx) * ty)
    }

    /// The level under it as `generateMipmap` makes it there: this one sampled at its texels'
    /// middles (not a 2 × 2 mean where this one is odd across).
    fn under(&self) -> Level {
        let (width, height) = ((self.width / 2).max(1), (self.height / 2).max(1));
        let pixels = (0..width * height)
            .flat_map(|i| self.sample(((i % width) as f64 + 0.5) / width as f64, ((i / width) as f64 + 0.5) / height as f64).map(|v| byte(read(v))))
            .collect();
        Level { pixels, width, height }
    }
}

impl Source {
    /// `picture(…, false)`: its pixels alone (`LINEAR`).
    pub(crate) fn new(pixels: Vec<u8>, width: usize, height: usize) -> Source {
        Source(Arc::new(vec![Level { pixels, width, height }]))
    }

    /// `picture(…, true)`: with every level under them (`LINEAR_MIPMAP_LINEAR`).
    pub(crate) fn mipmapped(pixels: Vec<u8>, width: usize, height: usize) -> Source {
        let mut levels = vec![Level { pixels, width, height }];
        while let Some(last) = levels.last().filter(|l| l.width > 1 || l.height > 1) {
            let under = last.under();
            levels.push(under);
        }
        Source(Arc::new(levels))
    }

    /// Its levels' RGBA, its own pixels first.
    #[cfg(test)]
    pub(crate) fn levels(&self) -> Vec<&[u8]> {
        self.0.iter().map(|l| &l.pixels[..]).collect()
    }

    /// `texture(…, uv)` at the level of detail `lod`, 0–1: between the two levels about it.
    fn sample(&self, u: f64, v: f64, lod: f64) -> [f64; 4] {
        let lod = if lod > 0.0 { lod.min((self.0.len() - 1) as f64) } else { 0.0 };
        let (k, t) = (lod.floor() as usize, lod - lod.floor());
        let near = self.0[k].sample(u, v);
        if t == 0.0 {
            return near.map(read);
        }
        let far = self.0[k + 1].sample(u, v);
        std::array::from_fn(|c| read(near[c] * (1.0 - t) + far[c] * t))
    }
}

/// The pictures a portrait's arm is baked from (`tex.whole`, `tex.armMask`, `tex.key` in arm3dArm.ts), each with
/// mipmaps or without as the web's texture of it is.
pub(crate) struct Pictures {
    /// The portrait's arm and all about it.
    pub(crate) whole: Source,
    /// The portrait's arm alone.
    pub(crate) arm: Source,
    /// The gesture's drawing.
    pub(crate) key: Source,
}

impl Pictures {
    /// The portrait's two, of one size, and the gesture's.
    pub(crate) fn new((whole, arm, [w, h]): (Vec<u8>, Vec<u8>, [usize; 2]), (key, [kw, kh]): (Vec<u8>, [usize; 2])) -> Pictures {
        Pictures { whole: Source::new(whole, w, h), arm: Source::mipmapped(arm, w, h), key: Source::new(key, kw, kh) }
    }
}

/// `Arm3DBakePass`: one picture laid on the sleeve's texture: where it lies (its rect on the
/// canvas, shares), the pose it shows, how much of the sleeve it may give.
#[derive(Debug, Clone)]
pub(crate) struct Pass {
    pub(crate) src: Source,
    pub(crate) rect: [f64; 4],
    pub(crate) pose: Pose,
    pub(crate) rest: f64,
    pub(crate) min_face: f64,
    pub(crate) mask_from: f64,
    pub(crate) vmax: f64,
    /// What lies over the upper sleeve in this picture: from, to and how wide (its pixels).
    pub(crate) over: Option<([f64; 2], [f64; 2], f64)>,
    /// Only this far inside what the picture draws of the arm (its pixels).
    pub(crate) inset: f64,
    /// The elbow's own pieces': what the others leave undrawn is worn from this one, read this far
    /// off where the sleeve lies in the picture (its pixels).
    pub(crate) shift: Option<[f64; 2]>,
}

/// One baked texture: straight RGBA, and how many texels a picture wrote.
pub(crate) struct Baked {
    pub(crate) pixels: Vec<u8>,
    pub(crate) width: usize,
    pub(crate) height: usize,
    pub(crate) written: usize,
}

/// The varyings `BAKE_VS` hands on: where in the picture, how far it faces you, its row.
#[derive(Clone, Copy)]
pub(crate) struct Vary {
    pub(crate) src: [f64; 2],
    pub(crate) face: f64,
    pub(crate) v: f64,
}

/// `bake`: the sleeve's texture from `passes` (a sleeve `shape`, `px` a trial pixel, on a canvas
/// `view` wide and tall); with `elbow`, the elbow's own pieces' texture instead.
pub(crate) fn bake(shape: &Shape, px: f64, view: [f64; 2], passes: &[Pass], elbow: bool) -> Baked {
    let (w, h) = if elbow { (ELBOW_SIZE, ELBOW_SIZE) } else { (BAKE_W, BAKE_H) };
    // As wide as the sleeve is drawn where that is wider than it is modelled.
    let drawn = match &shape.drawn_radius {
        Some(r) => Shape { radius: r.clone(), ..shape.clone() },
        None => shape.clone(),
    };
    let mut out = vec![0f64; w * h * 4];
    let mut cloth = passes.iter().any(|p| p.shift.is_some()).then(|| out.clone());
    for pass in passes {
        let m = sleeve_mesh(&drawn, &pass.pose, pass.rest, px, None);
        let shift = pass.shift.unwrap_or_default();
        let n = m.pos.len() / 3;
        let uv: Vec<[f64; 2]> = match (elbow, &m.own) {
            (true, Some(own)) => (0..n).map(|i| [own[i * 2], own[i * 2 + 1]]).collect(),
            (true, None) => vec![[0.0, 0.0]; n],
            _ => (0..n).map(|i| [m.uv[i * 2], m.uv[i * 2 + 1]]).collect(),
        };
        let vary: Vec<Vary> = (0..n).map(|i| Vary { src: [(m.pos[i * 3] + shift[0]) / view[0], (m.pos[i * 3 + 1] + shift[1]) / view[1]], face: m.nrm[i * 3 + 2], v: uv[i][1] }).collect();
        // The two tubes only (the elbow's balls and the cuff's end have their own v); or the
        // elbow's pieces by their own.
        let idx: &[u32] = if elbow {
            &m.idx[m.elbow.unwrap_or(m.idx.len())..]
        } else {
            let from = m.tubes.unwrap_or(0);
            &m.idx[from..(from + 2 * (RINGS / 2) * AROUND * 6).min(m.idx.len())]
        };
        // Under the forearm: the upper sleeve; of the elbow's pieces, what goes on past the elbow.
        let over_rows = if elbow { (ELBOW_CHART_PAST[0] - 0.01, 10.0) } else { (-10.0, 0.5) };
        let on = match (&mut cloth, pass.shift) {
            (Some(cloth), Some(_)) => cloth,
            _ => &mut out,
        };
        lay(on, w, h, &uv, &vary, idx, pass, view, over_rows);
    }
    let bytes = |out: &[f64]| -> Vec<u8> { out.iter().map(|&v| byte(v)).collect() };
    let mut pixels = bytes(&out);
    let written = pixels.chunks(4).filter(|p| p[3] > 0).count();
    // About 11° round the ring in from where a picture saw the sleeve last.
    if let Some(cloth) = &cloth {
        cloth_fill(&mut pixels, &mut bytes(cloth), w, h, ELBOW_REACH);
    } else if elbow {
        spread_fill(&mut pixels, w, h);
    } else {
        ring_fill(&mut pixels, w, h, w >> 5);
    }
    if !elbow && shape.rest_cuff.is_some() {
        cloth_cuff_mouth(&mut pixels, w, h);
    }
    if let (false, Some(short)) = (elbow, shape.short_sleeve) {
        bare_below_sleeve(&mut pixels, w, h, short, super::mesh::bare_elbow_row(short), &shape.skin, &shape.shade);
    }
    Baked { pixels, width: w, height: h, written }
}

/// One pass: the triangles `idx` drawn at their own (u, v) on `out`, `w` × `h`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn lay(out: &mut [f64], w: usize, h: usize, uv: &[[f64; 2]], vary: &[Vary], idx: &[u32], pass: &Pass, view: [f64; 2], over_rows: (f64, f64)) {
    let (pw, ph) = (pass.src.0[0].width as f64, pass.src.0[0].height as f64);
    for t in idx.chunks(3) {
        // (Rows as the texture holds them: v = 0 the first.) On a 256th of a texel, as a GPU puts a
        // corner: then which side of an edge a texel's middle lies on is exact, and two triangles
        // that share an edge leave no texel of it to neither.
        let snap = |v: f64| (v * 256.0).round() / 256.0;
        let corner = |k: usize| {
            let i = t[k] as usize;
            ([snap(uv[i][0] * w as f64), snap(uv[i][1] * h as f64)], vary[i])
        };
        let tri = [corner(0), corner(1), corner(2)];
        // How many of the picture's pixels a texel steps over, along the row and down: its level.
        let [x, y] = slopes(&tri).map(|d| (d[0] / pass.rect[2] * pw).hypot(d[1] / pass.rect[3] * ph));
        let lod = x.max(y).log2();
        fill(out, w, h, tri, |at| fragment(at, pass, view, over_rows, lod));
    }
}

/// `dFdx` and `dFdy` of where in the picture a triangle's texels are.
fn slopes([(a, va), (b, vb), (c, vc)]: &[([f64; 2], Vary); 3]) -> [[f64; 2]; 2] {
    let area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
    let (p, q) = ([0, 1].map(|k| vb.src[k] - va.src[k]), [0, 1].map(|k| vc.src[k] - va.src[k]));
    [
        [0, 1].map(|k| (p[k] * (c[1] - a[1]) - q[k] * (b[1] - a[1])) / area),
        [0, 1].map(|k| (q[k] * (b[0] - a[0]) - p[k] * (c[0] - a[0])) / area),
    ]
}

/// `BAKE_FS` at one texel: the picture's colour at the level of detail `lod`, or none.
fn fragment(at: Vary, pass: &Pass, view: [f64; 2], over_rows: (f64, f64), lod: f64) -> Option<[f64; 3]> {
    if let Some((from, to, r)) = pass.over
        && r > 0.0
        && at.v >= over_rows.0
        && at.v < over_rows.1
    {
        let p = [at.src[0] * view[0] - from[0], at.src[1] * view[1] - from[1]];
        let d = [to[0] - from[0], to[1] - from[1]];
        let t = ((p[0] * d[0] + p[1] * d[1]) / (d[0] * d[0] + d[1] * d[1]).max(1e-6)).clamp(0.0, 1.0);
        if (p[0] - d[0] * t).hypot(p[1] - d[1] * t) < r {
            return None;
        }
    }
    let s = [(at.src[0] - pass.rect[0]) / pass.rect[2], (at.src[1] - pass.rect[1]) / pass.rect[3]];
    let inside = (0.0..=1.0).contains(&s[0]) && (0.0..=1.0).contains(&s[1]) && (0.0..=1.0).contains(&at.src[0]) && (0.0..=1.0).contains(&at.src[1]);
    let q = pass.src.sample(s[0], s[1], lod);
    let mut drew = at.v < pass.mask_from || q[3] >= 0.5;
    if pass.inset > 0.0 {
        let d = [pass.inset / (view[0] * pass.rect[2]), pass.inset / (view[1] * pass.rect[3])];
        for i in 0..8 {
            // (0.7853982, as `BAKE_FS` writes it.)
            let t = i as f64 * std::f64::consts::FRAC_PI_4;
            let (c, sn) = (t.cos(), t.sin());
            drew &= pass.src.sample(s[0] + d[0] * c, s[1] + d[1] * sn, lod)[3] >= 0.5;
            drew &= pass.src.sample(s[0] + 0.5 * d[0] * c, s[1] + 0.5 * d[1] * sn, lod)[3] >= 0.5;
        }
    }
    if at.face < pass.min_face || !drew || !inside || at.v > pass.vmax {
        return None;
    }
    Some([q[0], q[1], q[2]])
}

/// Fills a triangle (pixel positions and varyings) at pixel centres, as a GPU covers one, blending
/// what `shade` gives as `ONE_MINUS_DST_ALPHA, ONE` (what is written first stays).
fn fill(out: &mut [f64], w: usize, h: usize, tri: [([f64; 2], Vary); 3], shade: impl Fn(Vary) -> Option<[f64; 3]>) {
    let [(a, va), (b, vb), (c, vc)] = tri;
    let area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
    if area.abs() < 1e-12 {
        return;
    }
    let x0 = a[0].min(b[0]).min(c[0]).floor().max(0.0) as usize;
    let x1 = (a[0].max(b[0]).max(c[0]).ceil().max(0.0) as usize).min(w);
    let y0 = a[1].min(b[1]).min(c[1]).floor().max(0.0) as usize;
    let y1 = (a[1].max(b[1]).max(c[1]).ceil().max(0.0) as usize).min(h);
    for y in y0..y1 {
        for x in x0..x1 {
            let p = [x as f64 + 0.5, y as f64 + 0.5];
            let w0 = ((b[0] - p[0]) * (c[1] - p[1]) - (b[1] - p[1]) * (c[0] - p[0])) / area;
            let w1 = ((c[0] - p[0]) * (a[1] - p[1]) - (c[1] - p[1]) * (a[0] - p[0])) / area;
            let w2 = ((a[0] - p[0]) * (b[1] - p[1]) - (a[1] - p[1]) * (b[0] - p[0])) / area;
            if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 {
                continue;
            }
            // Its middle on an edge, a texel is the triangle's whose top or left edge that is.
            let owns = |from: [f64; 2], to: [f64; 2]| {
                let d = [(to[0] - from[0]) * area, (to[1] - from[1]) * area];
                d[1] < 0.0 || (d[1] == 0.0 && d[0] > 0.0)
            };
            if (w0 == 0.0 && !owns(b, c)) || (w1 == 0.0 && !owns(c, a)) || (w2 == 0.0 && !owns(a, b)) {
                continue;
            }
            let at = Vary {
                src: [va.src[0] * w0 + vb.src[0] * w1 + vc.src[0] * w2, va.src[1] * w0 + vb.src[1] * w1 + vc.src[1] * w2],
                face: va.face * w0 + vb.face * w1 + vc.face * w2,
                v: va.v * w0 + vb.v * w1 + vc.v * w2,
            };
            let Some(colour) = shade(at) else { continue };
            let i = (y * w + x) * 4;
            let keep = 1.0 - out[i + 3];
            for k in 0..3 {
                out[i + k] += colour[k] * keep;
            }
            out[i + 3] += keep;
        }
    }
}

/// The two tubes' triangles of a sleeve `m`, for what is drawn of them alone.
pub(crate) fn tubes(m: &Mesh) -> &[u32] {
    let from = m.tubes.unwrap_or(0);
    &m.idx[from..(from + 2 * (RINGS / 2) * AROUND * 6).min(m.idx.len())]
}
