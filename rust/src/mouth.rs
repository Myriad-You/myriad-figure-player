//! Her speaking mouth painted as it moves (`RigContinuousMouth`, `RigContinuousMouthBitmap`,
//! `RigSourceLipMouth`, `RigSourceMouthPalette`): when the speaking mouths of her rig were all
//! made up at import rather than drawn, one mouth is painted from the colours of her shut mouth
//! (and from its lips, when it has painted lips), reshaped to every wide, round and narrow she
//! says, and drawn in place of the made-up ones.

use std::f64::consts::PI;
use std::sync::Arc;

use crate::package::{ATLAS_MAX_SIDE, Playback, Region};
use crate::split::{Art, PAD, Pixels};

type Color = [f64; 3];

/// What is read of her rig once to paint her mouth.
#[derive(Debug, Clone, PartialEq)]
pub struct MouthSetup {
    /// The open mouth's layer, which draws the painted mouth.
    pub(crate) layer: usize,
    /// The painted mouth's size, and its block in the atlas with a clear edge of 2 around it,
    /// `[x, y, width, height]` in atlas pixels (all multiples of 4).
    pub(crate) width: usize,
    pub(crate) height: usize,
    pub(crate) block: [usize; 4],
    roll: f64,
    lips: Option<Painted>,
    palette: Palette,
}

/// The painted mouth as it is now, for the renderer: its block of the atlas, premultiplied, and
/// how many times it has been painted.
#[derive(Debug, Clone, PartialEq)]
pub struct MouthTexture {
    pub block: [u32; 4],
    pub pixels: Arc<Vec<u8>>,
    pub revision: u64,
}

/// Reads whether her mouth is to be painted and, if so, keeps a block for it on a strip added
/// below the atlas (`pixels`), moving every layer's region to the taller atlas and the open
/// mouth's to the block (`RigContinuousMouth.Setup.prepare`).
pub(crate) fn reserve(playback: &mut Playback, pixels: &mut Pixels) {
    let (width, height) = (pixels.width, pixels.height);
    let layers = &playback.layers;
    let first = |fade: &str| layers.iter().position(|l| l.fade.as_deref() == Some(fade));
    let speaking: Vec<Option<usize>> = ["mouthOpen", "mouthWide", "mouthRound", "mouthNarrow"].iter().map(|f| first(f)).collect();
    let Some(open) = speaking[0] else { return };
    if speaking.iter().flatten().any(|&i| layers[i].synthetic != Some(true)) {
        return;
    }
    let Some(closed) = first("mouthClose").and_then(|i| pixels.layer(&layers[i])) else { return };
    let a = layers[open].atlas;
    let (w, h) = ((a.w as f64 * width as f64 + 0.5).floor() as usize, (a.h as f64 * height as f64 + 0.5).floor() as usize);
    if w < 4 || h < 4 {
        return;
    }
    let lips = detect(&closed);
    let palette = Palette::sample(&closed);
    let roll = face_roll(playback);
    let scale = if lips.is_none() { 2 } else { 1 };
    let (w, h) = (w * scale, h * scale);
    let (bw, bh) = ((w + 4).next_multiple_of(4), (h + 4).next_multiple_of(4));
    let (bx, by) = (PAD.next_multiple_of(4), (height + PAD).next_multiple_of(4));
    let grown = (by + bh + PAD).next_multiple_of(4);
    if bx + bw + PAD > width || grown > ATLAS_MAX_SIDE as usize || w * h > 32 * 1024 * 1024 {
        return;
    }
    pixels.grow(grown);
    let scale = height as f32 / grown as f32;
    for layer in &mut playback.layers {
        layer.atlas.y *= scale;
        layer.atlas.h *= scale;
    }
    playback.layers[open].atlas = Region {
        x: (bx + 2) as f32 / width as f32,
        y: (by + 2) as f32 / grown as f32,
        w: w as f32 / width as f32,
        h: h as f32 / grown as f32,
    };
    let setup = MouthSetup { layer: open, width: w, height: h, block: [bx, by, bw, bh], roll, lips, palette };
    // Shut until she first opens it.
    let mouth = ContinuousMouth::new(setup.clone());
    pixels.draw(&straight(&mouth.texture), setup.block);
    playback.continuous_mouth = Some(setup);
}

/// The block's pixels back to straight alpha, for the atlas before it is premultiplied.
fn straight(texture: &MouthTexture) -> Art {
    let [_, _, w, h] = texture.block;
    let mut pixels = texture.pixels.as_ref().clone();
    for p in pixels.as_chunks_mut::<4>().0 {
        let a = p[3] as u32;
        if let Some(half) = (a > 0).then_some(a / 2) {
            for c in &mut p[..3] {
                *c = ((*c as u32 * 255 + half) / a).min(255) as u8;
            }
        }
    }
    Art { width: w as usize, height: h as usize, pixels }
}

/// The drawn face's roll, from the line through her irises (`RigFaceFrame`): none under half a
/// degree, at most 20°.
fn face_roll(playback: &Playback) -> f64 {
    let a = &playback.anchors;
    match (&a.eye_l, &a.eye_r) {
        (Some(l), Some(r)) if r.icx > l.icx => {
            let measured = ((r.icy - l.icy) as f64).atan2((r.icx - l.icx) as f64);
            if measured.abs() < 0.5f64.to_radians() { 0.0 } else { measured.clamp(-20f64.to_radians(), 20f64.to_radians()) }
        }
        _ => 0.0,
    }
}

/// Her painted mouth, repainted when its shape changes.
#[derive(Debug, Clone)]
pub(crate) struct ContinuousMouth {
    setup: MouthSetup,
    last: Option<[f64; 3]>,
    pub texture: MouthTexture,
}

impl ContinuousMouth {
    pub fn new(setup: MouthSetup) -> ContinuousMouth {
        let [bx, by, bw, bh] = setup.block;
        let texture = MouthTexture { block: [bx as u32, by as u32, bw as u32, bh as u32], pixels: Arc::new(Vec::new()), revision: 0 };
        let mut mouth = ContinuousMouth { setup, last: None, texture };
        mouth.paint(0.0, 0.0, 0.0);
        mouth
    }

    /// Paints it `wide`, `round` and `narrow`, unless it is already near enough that shape.
    pub fn paint(&mut self, wide: f64, round: f64, narrow: f64) -> bool {
        if self.last.is_some_and(|l| (wide - l[0]).abs() < 0.004 && (round - l[1]).abs() < 0.004 && (narrow - l[2]).abs() < 0.004) {
            return false;
        }
        self.show([wide, round, narrow]);
        self.texture.revision = self.texture.revision.wrapping_add(1);
        true
    }

    /// The shape it is painted in (a pose's `mouth`).
    pub fn shape(&self) -> [f64; 3] {
        self.last.unwrap_or_default()
    }

    /// It painted exactly `shape`, this one left as it is: its own picture where it is in that shape already.
    pub fn shown_as(&self, shape: [f64; 3]) -> MouthTexture {
        if self.last == Some(shape) {
            return self.texture.clone();
        }
        // (Marked as no frame of her own is, so whichever is drawn after the other is painted.)
        static SHOWN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1 << 63);
        let mut shown = self.clone();
        shown.show(shape);
        shown.texture.revision = SHOWN.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        shown.texture
    }

    fn show(&mut self, [wide, round, narrow]: [f64; 3]) {
        let s = &self.setup;
        let (w, h, bw) = (s.width, s.height, s.block[2]);
        let painted = paint([wide, round, narrow], w, h, s.roll, &s.palette, s.lips.as_ref());
        let mut block = vec![0u8; bw * s.block[3] * 4];
        for y in 0..h {
            for x in 0..w {
                let (from, to) = ((y * w + x) * 4, ((y + 2) * bw + x + 2) * 4);
                let alpha = painted[from + 3] as u32;
                for c in 0..3 {
                    block[to + c] = ((painted[from + c] as u32 * alpha + 127) / 255) as u8;
                }
                block[to + 3] = painted[from + 3];
            }
        }
        self.texture.pixels = Arc::new(block);
        self.last = Some([wide, round, narrow]);
    }
}

/// The lips and teeth her shut mouth was painted with (`RigSourceLipMouth.Painted`).
#[derive(Debug, Clone, Copy, PartialEq)]
struct Painted {
    lips: Color,
    teeth: Color,
}

/// The colours a mouth without painted lips is drawn in (`RigSourceMouthPalette.Palette`).
#[derive(Debug, Clone, Copy, PartialEq)]
struct Palette {
    line: Color,
    cavity: Color,
    fill: Color,
}

const FALLBACK: Palette = Palette { line: [104.0, 57.0, 75.0], cavity: [91.0, 45.0, 65.0], fill: [232.0, 139.0, 151.0] };

fn luminance(c: Color) -> f64 {
    c[0] * 0.299 + c[1] * 0.587 + c[2] * 0.114
}

/// The mean colour, rounded.
fn average(colors: &[Color]) -> Color {
    if colors.is_empty() {
        return FALLBACK.fill;
    }
    let n = colors.len() as f64;
    let sum = colors.iter().fold([0.0; 3], |s, c| [s[0] + c[0], s[1] + c[1], s[2] + c[2]]);
    sum.map(|v| (v / n + 0.5).floor())
}

/// From `a` toward `b` by `t`, rounded (`RigSourceMouthPalette.mix`).
fn mix(a: Color, b: Color, t: f64) -> Color {
    let t = t.clamp(0.0, 1.0);
    [0, 1, 2].map(|i| (a[i] + (b[i] - a[i]) * t + 0.5).floor())
}

/// Darker by `amount` (`RigSourceMouth.shade`).
fn shade(c: Color, amount: f64) -> Color {
    let kept = 1.0 - amount.clamp(0.0, 1.0);
    c.map(|v| (v * kept + 0.5).floor())
}

fn smooth(v: f64) -> f64 {
    let t = v.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn byte(v: f64) -> u8 {
    (v.clamp(0.0, 255.0) + 0.5).floor() as u8
}

impl Palette {
    /// Its outline from the darkest twelfth of the shut mouth, its inside from its warm colours
    /// (`RigSourceMouthPalette.sample`).
    fn sample(art: &Art) -> Palette {
        let mut visible: Vec<(Color, f64, usize)> = Vec::new();
        for (i, p) in art.pixels.as_chunks::<4>().0.iter().enumerate() {
            if p[3] >= 40 {
                let c = [p[0] as f64, p[1] as f64, p[2] as f64];
                visible.push((c, luminance(c), i));
            }
        }
        if visible.is_empty() {
            return FALLBACK;
        }
        visible.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.2.cmp(&b.2)));
        let dark = ((visible.len() as f64 * 0.08).ceil() as usize).max(1);
        let sampled: Vec<Color> = visible[..dark].iter().map(|v| v.0).collect();
        let sampled = average(&sampled);
        let line = if luminance(sampled) <= 145.0 { mix(sampled, FALLBACK.line, 0.18) } else { FALLBACK.line };
        let warm: Vec<Color> = visible.iter().map(|v| v.0).filter(|c| c[0] > c[1] * 1.04 && c[0] > c[2] * 0.96).collect();
        let all: Vec<Color> = visible.iter().map(|v| v.0).collect();
        Palette { line, cavity: mix(line, FALLBACK.cavity, 0.58), fill: mix(average(if warm.is_empty() { &all } else { &warm }), FALLBACK.fill, 0.72) }
    }
}

/// Her shut mouth's painted lips, when a quarter of it is lip-coloured and it is not a mere line
/// (`RigSourceLipMouth.detect`).
fn detect(art: &Art) -> Option<Painted> {
    let (width, height) = (art.width, art.height);
    if width < 8 || height < 4 {
        return None;
    }
    let (mut visible, mut lips, mut teeth) = (0usize, Vec::new(), Vec::new());
    let (mut min_x, mut max_x, mut min_y, mut max_y) = (width, 0usize, height, 0usize);
    for y in 0..height {
        for x in 0..width {
            let p = &art.pixels[(y * width + x) * 4..][..4];
            if p[3] < 128 {
                continue;
            }
            visible += 1;
            (min_x, max_x, min_y, max_y) = (min_x.min(x), max_x.max(x), min_y.min(y), max_y.max(y));
            let c = [p[0] as f64, p[1] as f64, p[2] as f64];
            let light = luminance(c);
            let (most, least) = (c[0].max(c[1]).max(c[2]), c[0].min(c[1]).min(c[2]));
            let saturation = if most <= 0.0 { 0.0 } else { (most - least) / most };
            if c[0] > c[1] * 1.3 && c[0] > c[2] * 1.05 && light > 45.0 && light < 215.0 && saturation > 0.3 {
                lips.push(c);
            } else if light > 195.0 && saturation < 0.22 {
                teeth.push(c);
            }
        }
    }
    if visible < 80 || max_x < min_x {
        return None;
    }
    let aspect = (max_y - min_y + 1) as f64 / (max_x - min_x + 1) as f64;
    if (lips.len() as f64) / (visible as f64) < 0.25 || aspect < 0.22 {
        return None;
    }
    Some(Painted { lips: average(&lips), teeth: if teeth.len() as f64 >= visible as f64 * 0.03 { average(&teeth) } else { [246.0, 240.0, 238.0] } })
}

/// Over what is there by `alpha` (`RigSourceEyeBitmap.blend`), straight alpha.
fn blend(data: &mut [u8], i: usize, color: Color, alpha: f64) {
    let source = alpha.clamp(0.0, 1.0);
    let destination = data[i + 3] as f64 / 255.0;
    let output = source + destination * (1.0 - source);
    if output <= 0.0 {
        return;
    }
    let retained = destination * (1.0 - source);
    for c in 0..3 {
        data[i + c] = byte((color[c] * source + data[i + c] as f64 * retained) / output);
    }
    data[i + 3] = byte(output * 255.0);
}

/// A 3×3 blur by alpha, as a painter's soft edge (`RigSourceLipMouth.soften`).
fn soften(data: &[u8], width: usize, height: usize) -> Vec<u8> {
    let mut output = vec![0u8; data.len()];
    let kernel = [1.0, 2.0, 1.0];
    for y in 0..height {
        for x in 0..width {
            let (mut alpha, mut rgb, mut total) = (0.0, [0.0; 3], 0.0);
            for dy in -1isize..=1 {
                for dx in -1isize..=1 {
                    let (nx, ny) = (x as isize + dx, y as isize + dy);
                    if nx < 0 || ny < 0 || nx >= width as isize || ny >= height as isize {
                        continue;
                    }
                    let weight = kernel[(dx + 1) as usize] * kernel[(dy + 1) as usize];
                    let i = (ny as usize * width + nx as usize) * 4;
                    let a = data[i + 3] as f64 / 255.0 * weight;
                    for c in 0..3 {
                        rgb[c] += data[i + c] as f64 * a;
                    }
                    alpha += a;
                    total += weight;
                }
            }
            if alpha <= 0.0 {
                continue;
            }
            let i = (y * width + x) * 4;
            for c in 0..3 {
                output[i + c] = byte(rgb[c] / alpha);
            }
            output[i + 3] = byte(alpha / total * 255.0);
        }
    }
    output
}

const ANGLES: usize = 128;

fn angle(i: usize) -> f64 {
    -PI + 2.0 * PI * (i as f64 + 0.5) / ANGLES as f64
}

/// The outlines of the open, wide and round mouths the painted one blends (`RigSourceMouth.path`).
const OPEN_PATH: [[f64; 2]; 12] = [[-0.2, -0.82], [0.22, -0.8], [0.54, -0.62], [0.7, -0.27], [0.67, 0.2], [0.48, 0.58], [0.15, 0.78], [-0.2, 0.76], [-0.5, 0.56], [-0.67, 0.19], [-0.68, -0.28], [-0.51, -0.63]];
const WIDE_PATH: [[f64; 2]; 12] = [[-0.93, -0.06], [-0.76, -0.36], [-0.4, -0.53], [0.0, -0.55], [0.4, -0.53], [0.76, -0.36], [0.93, -0.06], [0.8, 0.26], [0.4, 0.46], [0.0, 0.5], [-0.4, 0.46], [-0.8, 0.26]];
const ROUND_PATH: [[f64; 2]; 12] = [[-0.4, -0.77], [-0.08, -0.91], [0.28, -0.79], [0.53, -0.51], [0.62, -0.08], [0.55, 0.38], [0.3, 0.72], [-0.04, 0.86], [-0.36, 0.72], [-0.58, 0.39], [-0.62, -0.06], [-0.57, -0.46]];

/// A mouth's outline as its radius at each of the angles, its inside's offset and its tongue.
struct Profile {
    radius: [f32; ANGLES],
    inner_y: f64,
    tongue_base: f64,
    tongue_curve: f64,
}

fn profile(path: &[[f64; 2]], inner_y: f64, tongue_base: f64, tongue_curve: f64) -> Profile {
    let mut radius = [0f32; ANGLES];
    for (index, r) in radius.iter_mut().enumerate() {
        let (dy, dx) = angle(index).sin_cos();
        let mut nearest = f64::INFINITY;
        for i in 0..path.len() {
            let (a, b) = (path[i], path[(i + 1) % path.len()]);
            let (ex, ey) = (b[0] - a[0], b[1] - a[1]);
            let denominator = dx * ey - dy * ex;
            if denominator.abs() < 1e-12 {
                continue;
            }
            let t = (a[0] * ey - a[1] * ex) / denominator;
            let u = (a[0] * dy - a[1] * dx) / denominator;
            if t > 0.0 && (0.0..=1.0).contains(&u) {
                nearest = nearest.min(t);
            }
        }
        *r = if nearest.is_finite() { nearest as f32 } else { 0.0 };
    }
    Profile { radius, inner_y, tongue_base, tongue_curve }
}

/// The painted mouth's outline: the open, wide and round outlines blended by its shape.
struct Outline {
    radius: [f32; ANGLES],
    min_radius: f64,
    max_radius: f64,
    inner_x: f64,
    inner_y: f64,
    inner_offset: f64,
    tongue_base: f64,
    tongue_curve: f64,
}

impl Outline {
    fn new(wide: f64, round: f64) -> Outline {
        let profiles = [profile(&OPEN_PATH, 0.025, 0.24, -0.16), profile(&WIDE_PATH, 0.045, 0.2, -0.12), profile(&ROUND_PATH, 0.025, 0.3, -0.12)];
        let (w, r) = (unit(wide), unit(round));
        let scale = if w + r > 1.0 { 1.0 / (w + r) } else { 1.0 };
        let weights = [1.0 - (w + r) * scale, w * scale, r * scale];
        let mut o = Outline { radius: [0.0; ANGLES], min_radius: f64::INFINITY, max_radius: 0.0, inner_x: 0.0, inner_y: 0.0, inner_offset: 0.0, tongue_base: 0.0, tongue_curve: 0.0 };
        for (p, weight) in profiles.iter().zip(weights) {
            if weight <= 0.0 {
                continue;
            }
            for i in 0..ANGLES {
                o.radius[i] = (o.radius[i] as f64 + p.radius[i] as f64 * weight) as f32;
            }
            o.inner_x += 0.78 * weight;
            o.inner_y += 0.75 * weight;
            o.inner_offset += p.inner_y * weight;
            o.tongue_base += p.tongue_base * weight;
            o.tongue_curve += p.tongue_curve * weight;
        }
        for r in o.radius {
            o.min_radius = o.min_radius.min(r as f64);
            o.max_radius = o.max_radius.max(r as f64);
        }
        o
    }

    fn inside(&self, x: f64, y: f64) -> bool {
        let squared = x * x + y * y;
        if squared <= self.min_radius * self.min_radius {
            return true;
        }
        if squared > self.max_radius * self.max_radius {
            return false;
        }
        let position = ((y.atan2(x) + PI) / (2.0 * PI)) * ANGLES as f64 - 0.5;
        let index = position.floor() as isize;
        let t = position - position.floor();
        let at = |i: isize| self.radius[i.rem_euclid(ANGLES as isize) as usize] as f64;
        let (first, second) = (at(index), at(index + 1));
        squared.sqrt() <= first + (second - first) * t
    }

    fn point(&self, i: usize) -> [f64; 2] {
        let (s, c) = angle(i).sin_cos();
        [self.radius[i] as f64 * c as f32 as f64, self.radius[i] as f64 * s as f32 as f64]
    }
}

/// Where the outline sits upright in the bitmap, turned with her face (`Placement`).
struct Placement {
    c: f64,
    s: f64,
    center: [f64; 2],
    unit: [f64; 2],
    pixel: [f64; 2],
}

impl Placement {
    fn new(outline: &Outline, width: usize, height: usize, roll: f64, margin: f64) -> Placement {
        let (mut left, mut right, mut top, mut bottom) = (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY);
        for i in 0..ANGLES {
            let [x, y] = outline.point(i);
            (left, right, top, bottom) = (left.min(x), right.max(x), top.min(y), bottom.max(y));
        }
        let (s, c) = roll.sin_cos();
        let center = [(left + right) / 2.0, (top + bottom) / 2.0];
        let (target_w, target_h) = ((width as f64 - 2.0 * margin).max(1.0), (height as f64 - 2.0 * margin).max(1.0));
        let (mut upright_w, mut upright_h, mut offset) = (target_w, target_h, [0.0, 0.0]);
        for _ in 0..6 {
            let (ux, uy) = ((right - left) / upright_w, (bottom - top) / upright_h);
            let (mut min_x, mut max_x, mut min_y, mut max_y) = (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY);
            for i in 0..ANGLES {
                let [px, py] = outline.point(i);
                let (x, y) = ((px - center[0]) / ux, (py - center[1]) / uy);
                let (vx, vy) = (x * c - y * s, x * s + y * c);
                (min_x, max_x, min_y, max_y) = (min_x.min(vx), max_x.max(vx), min_y.min(vy), max_y.max(vy));
            }
            offset = [(min_x + max_x) / 2.0, (min_y + max_y) / 2.0];
            upright_w *= target_w / (max_x - min_x).max(1e-6);
            upright_h *= target_h / (max_y - min_y).max(1e-6);
        }
        let unit = [(right - left) / upright_w, (bottom - top) / upright_h];
        Placement { c, s, center, unit, pixel: [width as f64 / 2.0 - offset[0], height as f64 / 2.0 - offset[1]] }
    }

    /// The outline's point under bitmap pixel position `(x, y)`.
    fn point(&self, x: f64, y: f64) -> [f64; 2] {
        let (vx, vy) = (x - self.pixel[0], y - self.pixel[1]);
        [self.center[0] + (vx * self.c + vy * self.s) * self.unit[0], self.center[1] + (-vx * self.s + vy * self.c) * self.unit[1]]
    }
}

fn unit(v: f64) -> f64 {
    if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.0 }
}

/// The mouth `[wide, round, narrow]` in a `width` × `height` bitmap turned by `roll`, straight
/// RGBA: with painted lips as lips, teeth and tongue; otherwise as a cel outline, its inside and
/// its tongue in the shut mouth's colours (`RigContinuousMouthBitmap.paint`).
fn paint(shape: [f64; 3], width: usize, height: usize, roll: f64, palette: &Palette, lips: Option<&Painted>) -> Vec<u8> {
    let outline = Outline::new(shape[0], shape[1]);
    let place = Placement::new(&outline, width, height, roll, if lips.is_none() { 0.0 } else { 1.0 });
    if let Some(lips) = lips {
        return paint_lips(shape, &outline, &place, width, height, lips);
    }
    let mut data = vec![0u8; width * height * 4];
    for y in 0..height {
        for x in 0..width {
            let (mut outer, mut inner, mut tongue) = (0.0, 0.0, 0.0);
            for [ox, oy] in [[0.25, 0.25], [0.75, 0.25], [0.25, 0.75], [0.75, 0.75]] {
                let [px, py] = place.point(x as f64 + ox, y as f64 + oy);
                if !outline.inside(px, py) {
                    continue;
                }
                outer += 0.25;
                if !outline.inside(px / outline.inner_x, (py - outline.inner_offset) / outline.inner_y) {
                    continue;
                }
                inner += 0.25;
                if py > outline.tongue_base + outline.tongue_curve * (1.0 - px * px) {
                    tongue += 0.25;
                }
            }
            if outer <= 0.0 {
                continue;
            }
            let i = (y * width + x) * 4;
            blend(&mut data, i, palette.line, outer);
            if inner > 0.0 {
                blend(&mut data, i, palette.cavity, inner);
            }
            if tongue > 0.0 {
                blend(&mut data, i, palette.fill, tongue);
            }
        }
    }
    data
}

fn paint_lips(shape: [f64; 3], outline: &Outline, place: &Placement, width: usize, height: usize, lips: &Painted) -> Vec<u8> {
    let n = unit(shape[2]);
    let r = (1.0 - n).min(unit(shape[1]));
    let (opening_x, opening_y, line_x, line_y) = (0.8 + 0.04 * n, 0.62 - 0.16 * n, 0.845 + 0.035 * n, 0.7 - 0.14 * n);
    let ys: Vec<f64> = (0..ANGLES).map(|i| outline.point(i)[1]).collect();
    let top = -0.06 + ys.iter().copied().fold(f64::INFINITY, f64::min) * opening_y;
    let bottom = -0.06 + ys.iter().copied().fold(f64::NEG_INFINITY, f64::max) * opening_y;
    let rows = (bottom - top) / place.unit[1];
    let teeth_depth = (0.24 + 0.06 * n - 0.08 * r).max(3.5 / rows.max(1.0)).min(0.45);
    let lip_shade = shade(lips.lips, 0.14);
    let lip_light = mix(lips.lips, [255.0, 236.0, 236.0], 0.3);
    let line = shade(lips.lips, 0.55);
    let cavity_top = shade(mix(lips.lips, [70.0, 18.0, 30.0], 0.55), 0.35);
    let cavity_bottom = shade(mix(lips.lips, [90.0, 26.0, 38.0], 0.45), 0.18);
    let tongue = mix(lips.lips, [245.0, 150.0, 160.0], 0.45);
    let mut data = vec![0u8; width * height * 4];
    for y in 0..height {
        for x in 0..width {
            let (mut outer, mut line_coverage, mut opening) = (0.0, 0.0, 0.0);
            for sy in 0..4 {
                for sx in 0..4 {
                    let [px, py] = place.point(x as f64 + (sx as f64 + 0.5) / 4.0, y as f64 + (sy as f64 + 0.5) / 4.0);
                    if !outline.inside(px, py) {
                        continue;
                    }
                    outer += 1.0;
                    if !outline.inside(px / line_x, (py + 0.06) / line_y) {
                        continue;
                    }
                    line_coverage += 1.0;
                    if outline.inside(px / opening_x, (py + 0.06) / opening_y) {
                        opening += 1.0;
                    }
                }
            }
            if outer <= 0.0 {
                continue;
            }
            let [px, py] = place.point(x as f64 + 0.5, y as f64 + 0.5);
            let i = (y * width + x) * 4;
            let lower = smooth((py - top) / (bottom - top).max(0.01));
            let highlight = lower * (1.0 - smooth(px.abs() / 0.55)) * smooth((py - bottom) / 0.2);
            blend(&mut data, i, mix(mix(lip_shade, lips.lips, lower), lip_light, highlight * 0.7), outer / 16.0);
            if line_coverage > 0.0 {
                blend(&mut data, i, line, line_coverage / 16.0);
            }
            if opening > 0.0 {
                let depth = (py - top) / (bottom - top).max(0.01);
                let tongue_top = 0.62 + 0.12 * px * px;
                let mut color = mix(cavity_top, cavity_bottom, smooth(depth / 0.8));
                if depth > tongue_top {
                    color = mix(color, tongue, smooth((depth - tongue_top) / 0.18));
                }
                let teeth = if depth < teeth_depth && px.abs() < 0.5 { 1.0 - smooth((depth - teeth_depth * 0.7) / (teeth_depth * 0.3)) } else { 0.0 };
                if teeth > 0.0 {
                    color = mix(color, mix(shade(lips.teeth, 0.12), lips.teeth, smooth(depth / teeth_depth)), teeth);
                }
                blend(&mut data, i, color, opening / 16.0);
            }
        }
    }
    soften(&data, width, height)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shut_mouth(lips: [u8; 3]) -> Art {
        let (width, height) = (40, 16);
        let mut pixels = vec![0u8; width * height * 4];
        for y in 4..12 {
            for x in 6..34 {
                pixels[(y * width + x) * 4..][..4].copy_from_slice(&[lips[0], lips[1], lips[2], 255]);
            }
        }
        Art { width, height, pixels }
    }

    #[test]
    fn painted_lips_are_read_from_a_shut_mouth_and_a_drawn_line_is_not_lips() {
        let painted = detect(&shut_mouth([200, 80, 100])).expect("rosy lips");
        assert_eq!(painted.lips, [200.0, 80.0, 100.0]);
        assert_eq!(painted.teeth, [246.0, 240.0, 238.0]);
        assert!(detect(&shut_mouth([70, 60, 65])).is_none(), "a dark line is not painted lips");
    }

    #[test]
    fn the_painted_mouth_opens_in_her_lips_colours_and_takes_the_shape_she_says() {
        let lips = Painted { lips: [200.0, 80.0, 100.0], teeth: [246.0, 240.0, 238.0] };
        let (w, h) = (48, 32);
        let open = paint([0.0, 0.0, 0.0], w, h, 0.0, &FALLBACK, Some(&lips));
        let wide = paint([1.0, 0.0, 0.0], w, h, 0.0, &FALLBACK, Some(&lips));
        let alpha = |d: &[u8], x: usize, y: usize| d[(y * w + x) * 4 + 3];
        // Its middle is filled; its corners clear.
        assert_eq!(alpha(&open, w / 2, h / 2), 255);
        assert_eq!(alpha(&open, 0, 0), 0);
        // Inside it is dark, as a mouth's inside is, and its teeth show light near its top.
        let middle = &open[((h / 2) * w + w / 2) * 4..][..3];
        assert!(middle.iter().map(|&c| c as u32).sum::<u32>() < 400, "{middle:?}");
        // Wide, it is drawn otherwise: its outline is another, and its inside with it.
        let differ = open.chunks(4).zip(wide.chunks(4)).filter(|(a, b)| a.iter().zip(*b).any(|(x, y)| x.abs_diff(*y) > 20)).count();
        assert!(differ * 20 > w * h, "{differ} of {}", w * h);
    }

    #[test]
    fn it_is_repainted_only_when_its_shape_moves() {
        let setup = MouthSetup { layer: 0, width: 24, height: 16, block: [8, 100, 28, 20], roll: 0.0, lips: None, palette: FALLBACK };
        let mut mouth = ContinuousMouth::new(setup);
        let first = mouth.texture.revision;
        assert_eq!(mouth.texture.pixels.len(), 28 * 20 * 4);
        assert!(!mouth.paint(0.002, 0.0, 0.0));
        assert!(mouth.paint(0.5, 0.0, 0.0));
        assert_eq!(mouth.texture.revision, first + 1);
        // Its clear edge stays clear.
        assert!(mouth.texture.pixels.chunks(4).take(28).all(|p| p[3] == 0));
    }
}
