//! The sleeve's one texture, made on the very mesh it is worn on (`Arm3DView.bake`, `BAKE_FS`):
//! the portrait where it lies hanging, then the gesture's picture where it lies raised; first
//! come, first kept. The web draws the mesh in its own (u, v) into a framebuffer and reads it
//! back; here the same triangles are filled on the CPU, at pixel centres, each texel taking its
//! colour from the picture where that picture's pose puts it.

use super::mesh::{AROUND, ELBOW_CHART_PAST, Mesh, RINGS, sleeve_mesh};
use super::model::Shape;
use super::motion::Pose;
use super::prepare::{bare_below_sleeve, cloth_cuff_mouth, ring_fill, spread_fill};

/// `BAKE_W`, `BAKE_H`, `ELBOW_SIZE`.
pub(crate) const BAKE_W: usize = 1024;
pub(crate) const BAKE_H: usize = 2048;
pub(crate) const ELBOW_SIZE: usize = 512;

/// A picture to sample: straight RGBA, `width` × `height`, clamped at its edges.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Source<'a> {
    pub(crate) pixels: &'a [u8],
    pub(crate) width: usize,
    pub(crate) height: usize,
}

impl Source<'_> {
    /// `texture(…, uv)`: bilinear, clamped to the edge.
    pub(crate) fn sample(&self, u: f64, v: f64) -> [f64; 4] {
        let x = (u * self.width as f64 - 0.5).clamp(0.0, (self.width - 1) as f64);
        let y = (v * self.height as f64 - 0.5).clamp(0.0, (self.height - 1) as f64);
        let (x0, y0) = (x.floor() as usize, y.floor() as usize);
        let (x1, y1) = ((x0 + 1).min(self.width - 1), (y0 + 1).min(self.height - 1));
        let (tx, ty) = (x - x0 as f64, y - y0 as f64);
        let at = |x: usize, y: usize, c: usize| self.pixels[(y * self.width + x) * 4 + c] as f64 / 255.0;
        std::array::from_fn(|c| (at(x0, y0, c) * (1.0 - tx) + at(x1, y0, c) * tx) * (1.0 - ty) + (at(x0, y1, c) * (1.0 - tx) + at(x1, y1, c) * tx) * ty)
    }
}

/// `Arm3DBakePass`: one picture laid on the sleeve's texture: where it lies (its rect on the
/// canvas, shares), the pose it shows, how much of the sleeve it may give.
#[derive(Debug, Clone)]
pub(crate) struct Pass<'a> {
    pub(crate) src: Source<'a>,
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
struct Vary {
    src: [f64; 2],
    face: f64,
    v: f64,
}

/// `bake`: the sleeve's texture from `passes` (a sleeve `shape`, `px` a trial pixel, on a canvas
/// `view` wide and tall); with `elbow`, the elbow's own pieces' texture instead.
pub(crate) fn bake(shape: &Shape, px: f64, view: [f64; 2], passes: &[Pass], elbow: bool) -> Baked {
    let (w, h) = if elbow { (ELBOW_SIZE, ELBOW_SIZE) } else { (BAKE_W, BAKE_H) };
    let mut out = vec![0f64; w * h * 4];
    // As wide as the sleeve is drawn where that is wider than it is modelled.
    let drawn = match &shape.drawn_radius {
        Some(r) => Shape { radius: r.clone(), ..shape.clone() },
        None => shape.clone(),
    };
    for pass in passes {
        let m = sleeve_mesh(&drawn, &pass.pose, pass.rest, px, None);
        let n = m.pos.len() / 3;
        let uv: Vec<[f64; 2]> = match (elbow, &m.own) {
            (true, Some(own)) => (0..n).map(|i| [own[i * 2], own[i * 2 + 1]]).collect(),
            (true, None) => vec![[0.0, 0.0]; n],
            _ => (0..n).map(|i| [m.uv[i * 2], m.uv[i * 2 + 1]]).collect(),
        };
        let vary: Vec<Vary> = (0..n).map(|i| Vary { src: [m.pos[i * 3] / view[0], m.pos[i * 3 + 1] / view[1]], face: m.nrm[i * 3 + 2], v: uv[i][1] }).collect();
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
        for t in idx.chunks(3) {
            let corner = |k: usize| {
                let i = t[k] as usize;
                // (Rows as the texture holds them: v = 0 the first.)
                ([uv[i][0] * w as f64, uv[i][1] * h as f64], vary[i])
            };
            fill(&mut out, w, h, [corner(0), corner(1), corner(2)], |at| fragment(at, pass, view, over_rows));
        }
    }
    let mut pixels: Vec<u8> = out.iter().map(|v| (v * 255.0).round().clamp(0.0, 255.0) as u8).collect();
    let written = pixels.chunks(4).filter(|p| p[3] > 0).count();
    // About 11° round the ring in from where a picture saw the sleeve last.
    if elbow {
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

/// `BAKE_FS` at one texel: the picture's colour, or none.
fn fragment(at: Vary, pass: &Pass, view: [f64; 2], over_rows: (f64, f64)) -> Option<[f64; 3]> {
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
    let q = pass.src.sample(s[0], s[1]);
    let mut drew = at.v < pass.mask_from || q[3] >= 0.5;
    if pass.inset > 0.0 {
        let d = [pass.inset / (view[0] * pass.rect[2]), pass.inset / (view[1] * pass.rect[3])];
        for i in 0..8 {
            // (0.7853982, as `BAKE_FS` writes it.)
            let t = i as f64 * std::f64::consts::FRAC_PI_4;
            let (c, sn) = (t.cos(), t.sin());
            drew &= pass.src.sample(s[0] + d[0] * c, s[1] + d[1] * sn)[3] >= 0.5;
            drew &= pass.src.sample(s[0] + 0.5 * d[0] * c, s[1] + 0.5 * d[1] * sn)[3] >= 0.5;
        }
    }
    if at.face < pass.min_face || !drew || !inside || at.v > pass.vmax {
        return None;
    }
    Some([q[0], q[1], q[2]])
}

/// Fills a triangle (pixel positions and varyings) at pixel centres, blending what `shade` gives
/// as `ONE_MINUS_DST_ALPHA, ONE` (what is written first stays).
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
            let w2 = 1.0 - w0 - w1;
            if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 {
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
