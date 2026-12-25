//! The pictures the modelled arm wears, cut from the gesture's layer and the portrait
//! (`arm3dPrepare.ts`).
//!
//! The web draws some of these with a Canvas 2D context (layers blitted from the atlas, outlines
//! filled even-odd, CSS `blur()`). Layers are blitted and blurred as Chromium does, to the bit
//! (`canvas`); outlines are filled at 4 × 4 samples a pixel, which differs from Skia's
//! anti-aliasing by some levels of 255 along their edges, and blurred as Skia blurs.

use super::canvas;
use super::math::{len, smoothstep, sub};
use super::mesh::Mesh;
use super::model::{ArmModel, Shape};

/// `Arm3DPicture`: a picture cut out of the playback canvas, straight RGBA, and its rectangle on
/// the canvas.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Picture {
    pub(crate) pixels: Vec<u8>,
    pub(crate) width: usize,
    pub(crate) height: usize,
    pub(crate) x: f64,
    pub(crate) y: f64,
    pub(crate) w: f64,
    pub(crate) h: f64,
}

/// `Arm3DSourceLayer`: a layer as it lies at rest, and where its pixels are in the atlas (in its pixels).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Source {
    pub(crate) x: f64,
    pub(crate) y: f64,
    pub(crate) w: f64,
    pub(crate) h: f64,
    pub(crate) atlas: [f64; 4],
    /// How many of the atlas's top rows the picture it is drawn from has: its bottom edge, where sampling holds.
    pub(crate) atlas_rows: usize,
}

/// A rectangle on the canvas.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Rect {
    pub(crate) x: f64,
    pub(crate) y: f64,
    pub(crate) w: f64,
    pub(crate) h: f64,
}

/// A value into a `Uint8ClampedArray`: clamped and rounded half to even, as `ToUint8Clamp`.
pub(crate) fn clamp_u8(v: f64) -> u8 {
    if v.is_nan() || v <= 0.0 {
        return 0;
    }
    if v >= 255.0 {
        return 255;
    }
    let f = v.floor();
    let rounded = if v - f > 0.5 || (v - f == 0.5 && f % 2.0 != 0.0) { f + 1.0 } else { f };
    rounded as u8
}

/// `Math.round`.
fn js_round(v: f64) -> f64 {
    (v + 0.5).floor()
}

/// The atlas's level 0 as premultiplied RGBA, `width` × `height` (as `Atlas` keeps it).
#[derive(Clone, Copy)]
pub(crate) struct AtlasPixels<'a> {
    pub(crate) pixels: &'a [u8],
    pub(crate) width: usize,
    pub(crate) height: usize,
}

/// The most `compose` blurs by, in canvas pixels.
const MOST_BLUR: f64 = 500.0;

/// `composeArm3DPicture`: layers drawn in order, at rest, into `rect` of the canvas: one canvas
/// pixel each, or `size` pixels in all; each softened by `blur` of those pixels as it is drawn.
/// Drawn as Chromium draws them (`canvas`).
pub(crate) fn compose(atlas: &AtlasPixels, layers: &[Source], rect: Rect, size: Option<(f64, f64)>, blur_by: f64) -> Picture {
    let width = js_round(size.map_or(rect.w, |s| s.0)).max(1.0) as usize;
    let height = js_round(size.map_or(rect.h, |s| s.1)).max(1.0) as usize;
    // `setTransform(width / rect.w, 0, 0, height / rect.h, 0, 0)`.
    let scale = [width as f64 / rect.w, height as f64 / rect.h];
    let mut out = vec![0u8; width * height * 4];
    for layer in layers {
        let atlas = &AtlasPixels { height: layer.atlas_rows.min(atlas.height), ..*atlas };
        let dst = [layer.x - rect.x, layer.y - rect.y, layer.w, layer.h];
        // (A blur the web cannot set, as `blur(Infinitypx)`, leaves the filter as it was, none; one
        // far past any an arm asks for, σ ≤ 10, Skia blurs another way, not modelled: left unblurred.)
        if blur_by <= 0.0 || !blur_by.is_finite() || blur_by > MOST_BLUR {
            canvas::draw_image(&mut out, width, height, [0, 0], scale, atlas, layer.atlas, dst);
            continue;
        }
        // Under `filter`, the layer is drawn alone into a layer of its own reaching past the
        // picture (`canvas`), blurred, and laid on.
        let reach = (3.0 * blur_by as f32).ceil() as usize + 1;
        let (mx, my) = (reach, reach);
        let (bw, bh) = (width + 2 * mx, height + 2 * my);
        let mut alone = vec![0u8; bw * bh * 4];
        if !canvas::draw_image(&mut alone, bw, bh, [-(mx as i64), -(my as i64)], scale, atlas, layer.atlas, dst) {
            continue;
        }
        canvas::blur(&mut alone, bw, bh, blur_by);
        for y in 0..height {
            for x in 0..width {
                let a = &alone[((y + my) * bw + x + mx) * 4..][..4];
                canvas::over(&mut out[(y * width + x) * 4..][..4], std::array::from_fn(|c| a[c] as i64));
            }
        }
    }
    Picture { pixels: canvas::image_data(&out), width, height, x: rect.x, y: rect.y, w: rect.w, h: rect.h }
}

/// `coverage`: rings filled even-odd on a `w` × `h` grid, `scale` grid pixels to a ring unit,
/// softened by `blur_by` pixels; each pixel's share covered. Under `filter = blur()` the canvas
/// fills the outline alone into a layer reaching past the grid, blurs it as Skia blurs
/// (`canvas::blur`, the boxes `compose`'s layers are blurred with), and lays it on the clear grid:
/// what lies just past the grid's edge bleeds in.
pub(crate) fn coverage(rings: &[Vec<[f64; 2]>], w: usize, h: usize, scale: f64, blur_by: f64) -> Vec<f64> {
    // (As in `compose`: no blur the web cannot set, nor one far past any an arm asks for.)
    let blurred = blur_by > 0.0 && blur_by.is_finite() && blur_by <= MOST_BLUR;
    let reach = if blurred { (3.0 * blur_by as f32).ceil() as usize + 1 } else { 0 };
    let (bw, bh) = (w + 2 * reach, h + 2 * reach);
    let filled = fill(rings, bw, bh, scale, reach as f64);
    if !blurred {
        return filled.iter().map(|&a| clamp_u8(a * 255.0) as f64 / 255.0).collect();
    }
    // (Through the layer's bytes, and the canvas's as `getImageData` reads them.)
    let mut layer: Vec<u8> = filled.iter().flat_map(|&a| [0, 0, 0, clamp_u8(a * 255.0)]).collect();
    canvas::blur(&mut layer, bw, bh, blur_by);
    (0..w * h).map(|i| layer[((i / w + reach) * bw + i % w + reach) * 4 + 3] as f64 / 255.0).collect()
}

/// Rings filled even-odd at 4 × 4 samples a pixel on a `w` × `h` grid, `scale` grid pixels to a
/// ring unit, moved `by` grid pixels right and down; each pixel's share covered.
fn fill(rings: &[Vec<[f64; 2]>], w: usize, h: usize, scale: f64, by: f64) -> Vec<f64> {
    const SAMPLES: usize = 4;
    let mut out = vec![0.0f64; w * h];
    let edges: Vec<([f64; 2], [f64; 2])> = rings
        .iter()
        .filter(|r| r.len() >= 2)
        .flat_map(|ring| (0..ring.len()).map(move |i| (ring[i], ring[(i + 1) % ring.len()])))
        .map(|(a, b)| ([a[0] * scale + by, a[1] * scale + by], [b[0] * scale + by, b[1] * scale + by]))
        .collect();
    if edges.is_empty() {
        return out;
    }
    let mut crossings: Vec<f64> = Vec::new();
    for y in 0..h {
        for sy in 0..SAMPLES {
            let yy = y as f64 + (sy as f64 + 0.5) / SAMPLES as f64;
            crossings.clear();
            for (a, b) in &edges {
                if (a[1] <= yy) != (b[1] <= yy) {
                    crossings.push(a[0] + (yy - a[1]) / (b[1] - a[1]) * (b[0] - a[0]));
                }
            }
            crossings.sort_by(f64::total_cmp);
            for pair in crossings.chunks(2) {
                let [x0, x1] = [pair[0], *pair.get(1).unwrap_or(&pair[0])];
                for x in (x0.floor().max(0.0) as usize)..((x1.ceil().max(0.0) as usize).min(w)) {
                    for sx in 0..SAMPLES {
                        let xx = x as f64 + (sx as f64 + 0.5) / SAMPLES as f64;
                        if xx >= x0 && xx < x1 {
                            out[y * w + x] += 1.0 / (SAMPLES * SAMPLES) as f64;
                        }
                    }
                }
            }
        }
    }
    out
}

/// `BORDER`: how far in from its box the ground is read, where the box cuts it.
const BORDER: usize = 8;

/// `arm3DGroundClip`: where a held arm is cut away (red, its edge green) on a rect of the canvas:
/// the drawing's own ground well inside it, about the upper arm and elbow as raised, not along the
/// forearm. `portrait_on`: the portrait's own picture on a rect, softened. `past`: however far past the elbow's end, too
/// (a bust's sleeve hangs on there, off the drawing). None when nothing is cut.
#[allow(clippy::too_many_arguments)]
pub(crate) fn ground_clip(ground: &[Vec<[f64; 2]>], s: [f64; 2], e: [f64; 2], w: [f64; 2], reach: f64, fore_reach: f64, portrait_on: &dyn Fn(Rect) -> Vec<u8>, past: bool, aside: Option<&ArmModel>) -> Option<(Vec<u8>, Rect)> {
    let points: Vec<[f64; 2]> = ground.iter().flatten().copied().collect();
    if points.is_empty() {
        return None;
    }
    let min = |k: usize| points.iter().map(|q| q[k]).fold(f64::INFINITY, f64::min);
    let max = |k: usize| points.iter().map(|q| q[k]).fold(f64::NEG_INFINITY, f64::max);
    let (x0, y0) = (min(0).floor(), min(1).floor());
    let rect = Rect { x: x0, y: y0, w: (max(0).ceil() - x0).max(1.0), h: (max(1).ceil() - y0).max(1.0) };
    let (rw, rh) = (rect.w as usize, rect.h as usize);
    // Where the box's foot cuts it (its outline runs along there) it goes on below, so that it is not softened there.
    // (Straight down from where it is cut, so that what comes to the foot aslant keeps its slant. A nick there is
    // left out: its outline would leave nothing of it but a dark speck.)
    let foot = max(1) - 1.0;
    let below = rect.h + (BORDER * 3) as f64;
    let nick = |ring: &[[f64; 2]]| {
        let span = |k: usize| ring.iter().map(|q| q[k]).fold(f64::NEG_INFINITY, f64::max) - ring.iter().map(|q| q[k]).fold(f64::INFINITY, f64::min);
        ring.iter().any(|q| q[1] >= foot) && [0, 1].iter().all(|&k| span(k) < (BORDER * 2) as f64)
    };
    let moved: Vec<Vec<[f64; 2]>> = ground
        .iter()
        .filter(|ring| !nick(ring))
        .map(|ring| {
            let mut out = Vec::with_capacity(ring.len() + 2);
            for (i, [x, y]) in ring.iter().enumerate() {
                let (at, under) = ([x - rect.x, y - rect.y], [x - rect.x, below]);
                let last = ring[(i + ring.len() - 1) % ring.len()][1] >= foot;
                let next = ring[(i + 1) % ring.len()][1] >= foot;
                match (*y >= foot, last, next) {
                    (true, true, true) => out.push(under),
                    (true, false, true) => out.extend([at, under]),
                    (true, true, false) => out.extend([under, at]),
                    _ => out.push(at),
                }
            }
            out
        })
        .collect();
    let field = coverage(&moved, rw, rh, 1.0, 3.0);
    let portrait = portrait_on(rect);
    let mut pixels = vec![0u8; rw * rh * 4];
    for p in pixels.chunks_mut(4) {
        p[3] = 255;
    }
    let (ax, ay) = (e[0] - s[0], e[1] - s[1]);
    let aa = (ax * ax + ay * ay).max(1e-6);
    let mut any = false;
    for p in 0..rw * rh {
        let x = rect.x + (p % rw) as f64 + 0.5;
        let y = rect.y + (p / rw) as f64 + 0.5;
        let fy = (p / rw).clamp(BORDER, (rh - 1).saturating_sub(BORDER).max(BORDER));
        let fx = (p % rw).clamp(BORDER, (rw - 1).saturating_sub(BORDER).max(BORDER));
        let inside = field.get(fy * rw + fx).copied().unwrap_or(field[p]);
        // At its foot also as it is there: under an elbow drawn a few pixels off the foot there is none further in.
        let f = inside.max(field.get((p / rw).max(BORDER) * rw + fx).copied().unwrap_or(0.0));
        let cut = smoothstep(0.85, 1.0, f);
        let edge = smoothstep(0.35, 0.6, f) * (1.0 - cut);
        if edge + cut <= 0.0 {
            continue;
        }
        let (_, up_d) = along(x, y, s, e, None);
        let (fore_t, fore_d) = along(x, y, e, w, aside);
        let not_fore = 1.0 - smoothstep(0.12, 0.25, fore_t) * (1.0 - smoothstep(fore_reach * 0.9, fore_reach * 1.1, fore_d));
        let about = (1.0 - smoothstep(reach * 0.9, reach * 1.1, up_d)).max(if past { smoothstep(1.0, 1.05, ((x - s[0]) * ax + (y - s[1]) * ay) / aa) } else { 0.0 });
        let zone = about * not_fore * (1.0 - smoothstep(0.02, 0.2, portrait[p * 4 + 3] as f64 / 255.0));
        pixels[p * 4] = js_round(cut * zone * 255.0) as u8;
        pixels[p * 4 + 1] = js_round(edge * zone * 255.0) as u8;
        if cut * zone > 0.004 {
            any = true;
        }
    }
    any.then_some((pixels, rect))
}

/// `arm3DBodyOver`: the body's picture (`size` over `area` of the canvas) in the coverage of `on`, a picture of `rect` a
/// pixel each.
pub(crate) fn body_over(on: &mut [u8], rect: Rect, body: &[u8], size: [usize; 2], area: Rect) {
    let (rw, rh) = (rect.w as usize, rect.h as usize);
    for row in 0..rh {
        let y = ((rect.y + row as f64 + 0.5 - area.y) / area.h * size[1] as f64).floor();
        if y < 0.0 || y >= size[1] as f64 {
            continue;
        }
        for column in 0..rw {
            let x = ((rect.x + column as f64 + 0.5 - area.x) / area.w * size[0] as f64).floor();
            if x < 0.0 || x >= size[0] as f64 {
                continue;
            }
            let o = (row * rw + column) * 4 + 3;
            on[o] = on[o].max(body[(y as usize * size[0] + x as usize) * 4 + 3]);
        }
    }
}

/// `PAST`: how far past the gesture's box a held arm is still cut: the modelled sleeve is a little wider than any drawn.
const PAST: f64 = 80.0;

/// On the gesture's pixels: the gesture itself, the body its arm leaves, the figure without her drawn arm, and the
/// portrait whole.
pub(crate) struct HeldOn<'a> {
    pub(crate) gesture: &'a [u8],
    pub(crate) body: &'a [u8],
    pub(crate) under: &'a [u8],
    pub(crate) portrait: &'a [u8],
}

/// `arm3DHeldClip`: where a bust's held arm is cut away, on its gesture's box (`area`, `size` pixels of `on` over it)
/// and `PAST` about it: the ground's red and green, its edge carried on past its box (the line of it below only where it
/// runs down: one running along the picture's foot would go on as a thick stump), and in blue the forearm where the
/// gesture draws none and what is under it already shows what the gesture does there. `forearm` (elbow, wrist): none for
/// one that swings off its drawing.
pub(crate) fn held_clip(ground: Option<&(Vec<u8>, Rect)>, on: &HeldOn, size: [usize; 2], area: Rect, forearm: Option<[[f64; 2]; 2]>) -> Option<(Vec<u8>, Rect)> {
    let (x0, y0) = (area.x.floor() - PAST, area.y.floor() - PAST);
    let rect = Rect { x: x0, y: y0, w: (area.x + area.w).ceil() + PAST - x0, h: (area.y + area.h).ceil() + PAST - y0 };
    let (rw, rh) = (rect.w as usize, rect.h as usize);
    let mut pixels = vec![0u8; rw * rh * 4];
    let mut any = false;
    for row in 0..rh {
        let y = rect.y + row as f64 + 0.5;
        for column in 0..rw {
            let x = rect.x + column as f64 + 0.5;
            let o = (row * rw + column) * 4;
            pixels[o + 3] = 255;
            if let Some((ground, g)) = ground {
                let (gx, gy) = ((x - g.x).floor(), (y - g.y).floor());
                if gx >= -PAST && gx < g.w + PAST && gy >= -PAST && gy < g.h + PAST {
                    let i = (gy.clamp(0.0, g.h - 1.0) as usize * g.w as usize + gx.clamp(0.0, g.w - 1.0) as usize) * 4;
                    let above = ((g.h as usize).saturating_sub(1 + BORDER * 2) * g.w as usize + gx.clamp(0.0, g.w - 1.0) as usize) * 4;
                    let line = if gy < g.h { ground[i + 1] } else { ground[i + 1].min(ground[above + 1]) };
                    pixels[o] = ground[i].saturating_add(ground[i + 1] - line);
                    pixels[o + 1] = line;
                }
            }
            if let Some([e, w]) = forearm {
                // (Past the box as at its edge: the sleeve cut within it alone would leave a strip standing beside.)
                let lx = ((x - area.x) / area.w * size[0] as f64).floor().clamp(0.0, size[0] as f64 - 1.0);
                let ly = ((y - area.y) / area.h * size[1] as f64).floor().clamp(0.0, size[1] as f64 - 1.0);
                let i = (ly as usize * size[0] + lx as usize) * 4;
                let undrawn = 1.0 - smoothstep(0.0, 0.6, on.gesture[i + 3] as f64 / 255.0);
                if undrawn > 0.0 {
                    let b = on.body[i + 3] as f64 / 255.0;
                    let u = on.under[i + 3] as f64 / 255.0 * (1.0 - b);
                    let p = on.portrait[i + 3] as f64 / 255.0;
                    let mut off = 255.0 * (b + u - p).abs();
                    for c in 0..3 {
                        off += (on.body[i + c] as f64 * b + on.under[i + c] as f64 * u - on.portrait[i + c] as f64 * p).abs();
                    }
                    let (vx, vy) = (w[0] - e[0], w[1] - e[1]);
                    let along = ((x - e[0]) * vx + (y - e[1]) * vy) / (vx * vx + vy * vy).max(1e-6);
                    pixels[o + 2] = js_round(255.0 * undrawn * (1.0 - smoothstep(24.0, 72.0, off)) * smoothstep(-0.05, 0.1, along)) as u8;
                }
            }
            any |= pixels[o] > 1 || pixels[o + 2] > 1;
        }
    }
    any.then_some((pixels, rect))
}

/// What `split` gives: the hand alone, the arm as the sleeve's source, the body the portrait's
/// arm leaves bare, and the portrait's arm's share at each pixel.
pub(crate) struct Split {
    pub(crate) hand: Vec<u8>,
    pub(crate) arm: Vec<u8>,
    pub(crate) body: Vec<u8>,
    pub(crate) portrait_arm: Vec<f64>,
}

/// The portrait on the layer's pixels: as it rests, its arm alone, and that arm spread a little.
pub(crate) struct PortraitOn<'a> {
    pub(crate) whole: &'a [u8],
    pub(crate) arm: &'a [u8],
    pub(crate) near: &'a [u8],
}

/// `arm3DWholeHand`: a gesture's whole drawn hand (`scale` of its pixels to a unit, its corner at `at` on the gesture's
/// layer) with what was painted away of it made good in its skin, some way in from its outline: the modelled hand is cut
/// where this one has nothing.
pub(crate) fn whole_hand(pixels: &mut [u8], w: usize, h: usize, model: &ArmModel, scale: f64, at: [f64; 2]) {
    let rings: Vec<Vec<[f64; 2]>> = model.hand_outline.iter().map(|ring| ring.iter().map(|p| [p[0] - at[0], p[1] - at[1]]).collect()).collect();
    let soft = coverage(&rings, w, h, scale, 4.0 * scale);
    for (q, soft) in pixels.as_chunks_mut::<4>().0.iter_mut().zip(soft) {
        let a = q[3] as f64 / 255.0;
        let fill = (1.0 - a) * ((soft - 0.9) / 0.07).clamp(0.0, 1.0);
        if fill <= 0.0 {
            continue;
        }
        for c in 0..3 {
            q[c] = clamp_u8((q[c] as f64 * a + model.skin[c] * fill) / (a + fill));
        }
        q[3] = clamp_u8((a + fill) * 255.0);
    }
}

/// A gesture's whole drawn hand (`arm-variant-hand`), and where the gesture's layer lies on it, in shares of it.
pub(crate) struct WholeHand {
    pub(crate) pixels: Vec<u8>,
    pub(crate) w: usize,
    pub(crate) h: usize,
    pub(crate) map: [f64; 4],
}

/// `arm3DMendHandSteps`: a gesture's cut-out hand (`hand`, the gesture layer's pixels) with what its outline bit off it given
/// back, from the whole drawn hand (`full`): a small patch of skin shut in by its drawn lines, two fifths of whose edge or more are the hand's, the line
/// about it, and where the drawing ends close beside it, all of it up to there. A knuckle the outline cut
/// across, or a palm in shadow it left out as a hole, is the hand's; the neck and the hair beside a hand run on (past the
/// picture's edge, too), or touch it along less. White is no skin, and what lies down from the wrist is left as it is.
/// (A small patch of the neck or of skin-coloured cloth, seen shut in between the fingers, cannot be told from the hand.)
/// `wrist` and `knuckle` (the middle one): the hand's, in the layer's pixels.
pub(crate) fn mend_hand(hand: &mut [u8], [w, h]: [usize; 2], full: &WholeHand, model: &ArmModel, wrist: [f64; 2], knuckle: [f64; 2]) {
    let WholeHand { pixels: full, w: fw, h: fh, map } = full;
    let (skin, shade) = (&model.skin, &model.shade);
    let to_shade = [skin[0] - shade[0], skin[1] - shade[1], skin[2] - shade[2]];
    let span = (to_shade[0] * to_shade[0] + to_shade[1] * to_shade[1] + to_shade[2] * to_shade[2]).max(1e-6);
    let light = |c: [f64; 3]| 0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2];
    let dark = light(*shade) - 12.0;
    let lightest = light(*skin);
    let warm = 0.15 * (skin[0] - skin[2]);
    let (ux, uy) = (knuckle[0] - wrist[0], knuckle[1] - wrist[1]);
    let square = ux * ux + uy * uy;
    // Where each pixel lies in the whole hand's picture (none off it), and what it is: 1 skin the cut-out
    // lacks, 2 a warm dark line, 3 what may lie at the drawing's edge with them (what is no darker than the skin, and any
    // of the three half see-through).
    let mut from = vec![usize::MAX; w * h];
    let mut kind = vec![0u8; w * h];
    for y in 0..h {
        let fy = (((y as f64 + 0.5) / h as f64 * map[3] + map[1]) * *fh as f64).floor();
        // (Said so, a place that is no number is off the picture.)
        if !(0.0..*fh as f64).contains(&fy) {
            continue;
        }
        for x in 0..w {
            let fx = (((x as f64 + 0.5) / w as f64 * map[2] + map[0]) * *fw as f64).floor();
            if !(0.0..*fw as f64).contains(&fx) {
                continue;
            }
            let f = (fy as usize * fw + fx as usize) * 4;
            let p = y * w + x;
            from[p] = f;
            if hand[p * 4 + 3] >= 128 {
                continue;
            }
            let c = [full[f] as f64, full[f + 1] as f64, full[f + 2] as f64];
            let (r, g, b) = (skin[0] - c[0], skin[1] - c[1], skin[2] - c[2]);
            // How far off the skin's own way into shadow it is.
            let t = ((r * to_shade[0] + g * to_shade[1] + b * to_shade[2]) / span).max(0.0);
            let (dr, dg, db) = (r - to_shade[0] * t, g - to_shade[1] * t, b - to_shade[2] * t);
            let off = (dr * dr + dg * dg + db * db).sqrt() / 255.0;
            let (lit, warmth) = (light(c), c[0] - c[2]);
            if warmth >= warm {
                kind[p] = if lit >= dark { u8::from(off < 0.12) } else { 2 * u8::from(off < 0.35) };
            }
            if if kind[p] == 0 { lit >= lightest } else { full[f + 3] < 250 } {
                kind[p] = 3;
            }
        }
    }
    let most = 0.1 * square;
    // The patch each pixel is of, and the last one it was found beside.
    let mut seen = vec![0u32; w * h];
    let mut met = vec![0u32; w * h];
    let mut given: Vec<usize> = Vec::new();
    let mut cells = 0;
    for start in 0..kind.len() {
        if kind[start] != 1 || seen[start] != 0 {
            continue;
        }
        cells += 1;
        let mut cell = vec![start];
        let mut whole = true;
        let mut along = 0.0;
        seen[start] = cells;
        let mut i = 0;
        while i < cell.len() {
            let p = cell[i];
            i += 1;
            let (x, y) = (p % w, p / w);
            whole &= x > 0 && x < w - 1 && y > 0 && y < h - 1;
            along += (x as f64 + 0.5 - wrist[0]) * ux + (y as f64 + 0.5 - wrist[1]) * uy;
            let next = [(x > 0).then(|| p - 1), (x < w - 1).then(|| p + 1), (y > 0).then(|| p - w), (y < h - 1).then(|| p + w)];
            for q in next.into_iter().flatten() {
                if kind[q] == 1 && seen[q] == 0 {
                    seen[q] = cells;
                    cell.push(q);
                }
            }
        }
        let count = cell.len() as f64;
        if !whole || count > most || count < 0.001 * square || along < 0.1 * square * count {
            continue;
        }
        // What is about it, each pixel once: the hand's, of all.
        let (mut about, mut hands) = (0, 0);
        for &p in &cell {
            for q in around(p, 1, w, h) {
                if seen[q] == cells || met[q] == cells {
                    continue;
                }
                met[q] = cells;
                about += 1;
                hands += usize::from(hand[q * 4 + 3] >= 128);
            }
        }
        if hands * 5 >= about * 2 {
            given.extend(cell);
        }
    }
    // How solid the drawing is there.
    let drawn = |p: usize| if from[p] == usize::MAX { 0 } else { full[from[p] + 3] };
    // Where the drawing ends within five pixels of the patch, what is drawn up to there: its line, the pale light along it,
    // which is no skin, and its soft edge. (Hair or cloth of another colour in the way is not the hand's;
    // of a pixel all but clear, the colour says nothing.)
    let mut rim: Vec<usize> = Vec::new();
    for &p in &given {
        let (x, y) = ((p % w) as isize, (p / w) as isize);
        for (u, v) in (-1..=1).flat_map(|v| (-1..=1).map(move |u| (u, v))).filter(|&to| to != (0, 0)) {
            let mut way = [0; 5];
            for k in 0..if u != 0 && v != 0 { 3 } else { 5 } {
                let (a, b) = (x + u * (k as isize + 1), y + v * (k as isize + 1));
                if !(0..w as isize).contains(&a) || !(0..h as isize).contains(&b) {
                    break;
                }
                let q = b as usize * w + a as usize;
                if from[q] == usize::MAX || hand[q * 4 + 3] >= 128 || (drawn(q) >= 16 && kind[q] == 0) {
                    break;
                }
                way[k] = q;
                if drawn(q) < 128 {
                    rim.extend(&way[..=k]);
                    break;
                }
            }
        }
    }
    let give = |hand: &mut [u8], p: usize| {
        hand[p * 4..p * 4 + 3].copy_from_slice(&full[from[p]..from[p] + 3]);
        hand[p * 4 + 3] = if drawn(p) >= 250 { 255 } else { drawn(p) };
    };
    for &p in &given {
        // (With the soft edge the cut-out had there.)
        for q in around(p, 2, w, h) {
            if drawn(q) >= 250 && (kind[q] == 2 || hand[q * 4 + 3] >= 128) {
                give(hand, q);
            }
        }
    }
    for &p in &given {
        give(hand, p);
    }
    for p in rim {
        if drawn(p) > hand[p * 4 + 3] {
            give(hand, p);
        }
    }
}

/// Each pixel within `r` of p, a square of them, p's own too.
fn around(p: usize, r: usize, w: usize, h: usize) -> impl Iterator<Item = usize> {
    let (x, y) = (p % w, p / w);
    (y.saturating_sub(r)..=(y + r).min(h - 1)).flat_map(move |v| (x.saturating_sub(r)..=(x + r).min(w - 1)).map(move |u| v * w + u))
}

/// `splitArm3DLayer`: the gesture layer split by its model's outlines. `scale`: layer pixels to a
/// model unit. `portrait_only`: the body without the gesture's picture beside its arm.
pub(crate) fn split(pixels: &[u8], w: usize, h: usize, model: &ArmModel, scale: f64, portrait: &PortraitOn, portrait_only: bool) -> Split {
    let hand_cover = coverage(&model.hand_outline, w, h, scale, 0.0);
    // The hand's softened: near 1 only some way in from its outline.
    let hand_soft = coverage(&model.hand_outline, w, h, scale, 4.0 * scale);
    let arm_cover = coverage(&model.arm_outline, w, h, scale, 2.0 * scale);
    let arm_hard = coverage(&model.arm_outline, w, h, scale, 0.0);
    let [hx, hy] = model.hand[0];
    let size = (model.hand[9][0] - hx).hypot(model.hand[9][1] - hy);
    let (fx, fy) = (model.raised.wrist[0] - model.raised.elbow[0], model.raised.wrist[1] - model.raised.elbow[1]);
    let fl = { let l = fx.hypot(fy); if l == 0.0 { 1.0 } else { l } };
    let mut hand = vec![0u8; pixels.len()];
    let mut arm = vec![0u8; pixels.len()];
    let mut body = vec![0u8; pixels.len()];
    let mut portrait_arm = vec![0.0; w * h];
    let [ex, ey] = [model.raised.elbow[0], model.raised.elbow[1]];
    let (cuff_x, cuff_y) = (ex + fx * model.cuff, ey + fy * model.cuff);
    let r = &model.radius;
    let core = |p: usize| {
        let (x, y) = ((p % w) as f64 / scale, (p / w) as f64 / scale);
        let (vx, vy) = (cuff_x - ex, cuff_y - ey);
        let t = (((x - ex) * vx + (y - ey) * vy) / (vx * vx + vy * vy).max(1e-6)).clamp(0.0, 1.0);
        let k = (0.5 + 0.5 * t) * (r.len() - 1) as f64;
        let j = (r.len() - 2).min(k.floor() as usize);
        let rr = 0.8 * (r[j] + (r[j + 1] - r[j]) * (k - j as f64));
        let aside = aside_at(model, k);
        let d = (x - ex - vx * t + fy / fl * aside).hypot(y - ey - vy * t - fx / fl * aside);
        ((rr - d) * scale + 0.5).clamp(0.0, 1.0) * 255.0
    };
    let bare = model.bare.is_some();
    let along_fore = |p: usize| (((p % w) as f64 / scale - ex) * fx + ((p / w) as f64 / scale - ey) * fy) / (fl * fl);
    let bare_at = |p: usize| {
        let (x, y) = ((p % w) as f64 / scale - ex, (p / w) as f64 / scale - ey);
        let across = (x * -fy + y * fx) / fl - model.bare_shift;
        ((model.bare.unwrap_or(0.0) - across.abs()) * scale + 0.5).clamp(0.0, 1.0)
    };
    for p in 0..w * h {
        let i = p * 4;
        let a = pixels[i + 3] as f64;
        let near = (portrait.near[i + 3] as f64 / 255.0 * 3.0).min(1.0);
        let fa = if portrait_only { 0.0 } else { a / 255.0 * (1.0 - arm_hard[p]) * near };
        let pa = arm_hard[p] * portrait.arm[i + 3] as f64 / 255.0;
        portrait_arm[p] = pa;
        let ba = if portrait_only { 0.0 } else { fa + pa * (1.0 - fa) };
        if ba > 0.0 {
            for c in 0..3 {
                body[i + c] = clamp_u8((pixels[i + c] as f64 * fa + portrait.whole[i + c] as f64 * pa * (1.0 - fa)) / ba);
            }
            body[i + 3] = clamp_u8(ba * 255.0);
        }
        let arm_a = core(p).max(((arm_cover[p] * 255.0 - 128.0) * 2.5 + 128.0).clamp(0.0, 255.0));
        let k = a / 255.0;
        let x = (p % w) as f64 / scale;
        let y = (p / w) as f64 / scale;
        let into_hand = (((x - hx) * fx + (y - hy) * fy) / fl + 0.12 * size).max(0.0) / (0.08 * size);
        let hand_a = hand_cover[p] * into_hand.min(1.0);
        let fore_a = if bare { bare_at(p) * ((along_fore(p) - model.cuff - 0.02) / 0.05).max(0.0).min(((1.04 - along_fore(p)) / 0.04).max(0.0)).min(1.0) } else { 0.0 };
        if hand_a <= 0.0 && fore_a <= 0.0 && arm_a <= 0.0 {
            continue;
        }
        // Only where either picture has anything: past both it is solid black, which a sleeve or a bare forearm would wear.
        let have = k + (1.0 - k) * portrait.whole[i + 3] as f64 / 255.0;
        // The hand is where its outline has it: painted away in the arm's picture, it is whole all the same, what is
        // left over its skin. Not along the outline itself, which can take in what is no hand (a pale fringe).
        let fill = if hand_a > 0.0 { (1.0 - have) * ((hand_soft[p] - 0.9) / 0.07).clamp(0.0, 1.0) } else { 0.0 };
        for c in 0..3 {
            let seen = if have > 0.0 { (pixels[i + c] as f64 * k + portrait.whole[i + c] as f64 * (1.0 - k) * portrait.whole[i + 3] as f64 / 255.0) / have } else { 0.0 };
            arm[i + c] = clamp_u8(seen);
            hand[i + c] = if fill > 0.0 {
                clamp_u8((seen * have + model.skin[c] * fill) / (have + fill))
            } else if have > 0.0 || hand_a <= 0.0 {
                arm[i + c]
            } else {
                clamp_u8(model.skin[c])
            };
        }
        hand[i + 3] = clamp_u8((hand_a * (have + fill)).max(fore_a * have) * 255.0);
        arm[i + 3] = clamp_u8(arm_a * have);
    }
    Split { hand, arm, body, portrait_arm }
}

/// `arm3DWristTone`: the drawn skin just up the hand from its wrist point, 0–1 RGB.
pub(crate) fn wrist_tone(hand: &[u8], w: usize, h: usize, shape: &Shape, to_layer: &dyn Fn(f64, f64) -> [f64; 2]) -> [f64; 3] {
    let [wx, wy] = to_layer(shape.hand[0][0], shape.hand[0][1]);
    let [kx, ky] = to_layer(shape.hand[9][0], shape.hand[9][1]);
    let (cx, cy) = (wx + (kx - wx) * 0.15, wy + (ky - wy) * 0.15);
    let r = ((kx - wx).hypot(ky - wy) * 0.25).max(4.0);
    let mut got: Vec<[f64; 3]> = Vec::new();
    let (y0, y1) = ((cy - r).floor().max(0.0) as usize, ((cy + r).ceil().max(0.0) as usize).min(h));
    let (x0, x1) = ((cx - r).floor().max(0.0) as usize, ((cx + r).ceil().max(0.0) as usize).min(w));
    for y in y0..y1 {
        for x in x0..x1 {
            let i = (y * w + x) * 4;
            if hand[i + 3] > 240 && (x as f64 - cx).hypot(y as f64 - cy) < r {
                got.push([hand[i] as f64, hand[i + 1] as f64, hand[i + 2] as f64]);
            }
        }
    }
    let skin = shape.skin.map(|c| c / 255.0);
    if got.len() < 20 {
        return skin;
    }
    got.sort_by(|a, b| (b[0] + b[1] + b[2]).total_cmp(&(a[0] + a[1] + a[2])));
    let top = &got[(got.len() as f64 * 0.1).floor() as usize..(got.len() as f64 * 0.5).floor() as usize];
    let tone: [f64; 3] = std::array::from_fn(|c| top.iter().map(|q| q[c]).sum::<f64>() / top.len() as f64 / 255.0);
    // A standing figure's wrist may wear a band there: what is far off its skin is not its skin.
    if shape.rest_fore.is_some() && tone.iter().zip(&skin).any(|(v, s)| (v - s).abs() > 0.1) {
        return skin;
    }
    tone
}

/// `bareBelowSleeve`: a baked sleeve's rows from a short sleeve's end `from` to a little past the
/// bare elbow's row `to` as the nearest skin from the row `to` on.
pub(crate) fn bare_below_sleeve(px: &mut [u8], w: usize, h: usize, from: f64, to: f64, skin: &[f64; 3], shade: &[f64; 3]) {
    let y0 = (from * h as f64).floor().max(0.0) as usize;
    let y1 = (h - 1).min(((to + 0.12) * h as f64).floor() as usize);
    let at = (h - 1).min((to * h as f64).floor() as usize);
    let off = |px: &[u8], i: usize, c: &[f64; 3]| super::math::hypot3(px[i] as f64 - c[0], px[i + 1] as f64 - c[1], px[i + 2] as f64 - c[2]);
    let bare = |px: &[u8], i: usize| px[i + 3] > 0 && off(px, i, skin).min(off(px, i, shade)) < 48.0;
    for x in 0..w {
        let mut src = None;
        let mut y = at;
        while y <= y1 && src.is_none() {
            if bare(px, (y * w + x) * 4) {
                src = Some((y * w + x) * 4);
            }
            y += 1;
        }
        let Some(mut src) = src else { continue };
        for y in (y0..=y1).rev() {
            let i = (y * w + x) * 4;
            if bare(px, i) {
                src = i;
            } else {
                px.copy_within(src..src + 4, i);
            }
        }
    }
}

/// `clothCuffMouth`: a cuff's last rows as its cloth all round; a dark band worn round its end is
/// its trim and is left.
pub(crate) fn cloth_cuff_mouth(px: &mut [u8], w: usize, h: usize) {
    let from = (h as f64 * 0.88).floor() as usize;
    let above = (h as f64 * 0.76).floor() as usize;
    let light = |px: &[u8], i: usize| (px[i] as f64 * 0.3 + px[i + 1] as f64 * 0.59 + px[i + 2] as f64 * 0.11) / 255.0;
    let tint = |px: &[u8], i: usize| {
        let hi = px[i].max(px[i + 1]).max(px[i + 2]) as f64;
        if hi > 0.0 { (hi - px[i].min(px[i + 1]).min(px[i + 2]) as f64) / hi } else { 1.0 }
    };
    let plain = |px: &[u8], i: usize| tint(px, i) < 0.24;
    let mut lights: Vec<f64> = Vec::new();
    for y in above..from {
        for x in 0..w {
            let i = (y * w + x) * 4;
            if px[i + 3] > 0 && plain(px, i) {
                lights.push(light(px, i));
            }
        }
    }
    if !lights.is_empty() {
        lights.sort_by(f64::total_cmp);
        let dark = lights[lights.len() >> 1] * 0.5;
        let mut banded = 0;
        for y in from..h {
            let (mut drawn, mut under) = (0, 0);
            for x in 0..w {
                let i = (y * w + x) * 4;
                if px[i + 3] == 0 {
                    continue;
                }
                drawn += 1;
                if light(px, i) < dark {
                    under += 1;
                }
            }
            if drawn > 0 && under as f64 >= 0.85 * drawn as f64 {
                banded += 1;
            }
        }
        if banded as f64 >= 0.3 * (h - from) as f64 {
            return;
        }
    }
    for x in 0..w {
        let mut cloth: Vec<usize> = (above..from).map(|y| (y * w + x) * 4).filter(|&i| px[i + 3] > 0 && plain(px, i)).collect();
        if cloth.len() < 3 {
            continue;
        }
        cloth.sort_by(|a, b| light(px, *a).total_cmp(&light(px, *b)));
        let at = cloth[(cloth.len() as f64 * 0.75).floor() as usize];
        let colour = [px[at], px[at + 1], px[at + 2]];
        let reference = light(px, at);
        for y in from..h {
            let i = (y * w + x) * 4;
            if px[i + 3] > 0 && (tint(px, i) < 0.4 || (tint(px, i) < 0.6 && light(px, i) < reference * 0.5)) {
                px[i..i + 3].copy_from_slice(&colour);
            }
        }
    }
}

/// `ringFill`: each row's unwritten texels take the nearest written one round the ring; a row
/// with none, the nearest row. With `inset`, taken that many texels further into the written run.
pub(crate) fn ring_fill(px: &mut [u8], w: usize, h: usize, inset: usize) {
    let mut row_has = vec![false; h];
    let mut near = vec![-1i64; w];
    let mut dist = vec![1i64 << 30; w];
    let (mut ahead, mut behind) = (vec![0usize; w], vec![0usize; w]);
    for y in 0..h {
        let row = y * w * 4;
        near.fill(-1);
        dist.fill(1 << 30);
        let mut any = false;
        for x in 0..w {
            if px[row + x * 4 + 3] > 0 {
                near[x] = x as i64;
                dist[x] = 0;
                any = true;
            }
        }
        if !any {
            continue;
        }
        row_has[y] = true;
        // Twice round each way, so the nearest is found across the seam too.
        for _ in 0..2 {
            for k in 1..2 * w {
                let (x, p) = (k % w, (k - 1) % w);
                if near[p] >= 0 && dist[p] + 1 < dist[x] {
                    near[x] = near[p];
                    dist[x] = dist[p] + 1;
                }
            }
            for k in (0..=2 * w - 2).rev() {
                let (x, p) = (k % w, (k + 1) % w);
                if near[p] >= 0 && dist[p] + 1 < dist[x] {
                    near[x] = near[p];
                    dist[x] = dist[p] + 1;
                }
            }
        }
        if inset > 0 {
            ahead.fill(0);
            behind.fill(0);
            for k in (0..2 * w).rev() {
                ahead[k % w] = if dist[k % w] == 0 { w.min(1 + ahead[(k + 1) % w]) } else { 0 };
            }
            for k in 0..2 * w {
                behind[k % w] = if dist[k % w] == 0 { w.min(1 + behind[(k + w - 1) % w]) } else { 0 };
            }
        }
        for x in 0..w {
            if dist[x] == 0 {
                continue;
            }
            let n = near[x] as usize;
            let toward: i64 = if ((n + w - x) % w) as f64 <= w as f64 / 2.0 { 1 } else { -1 };
            let run = if inset > 0 { if toward > 0 { ahead[n] } else { behind[n] } } else { 1 };
            let step = inset.min((run.max(1) - 1) >> 1) as i64;
            let s = row + ((n as i64 + toward * step + w as i64) as usize % w) * 4;
            let d = row + x * 4;
            px.copy_within(s..s + 3, d);
            px[d + 3] = 255;
        }
    }
    for y in 0..h {
        if row_has[y] {
            continue;
        }
        let mut best = None;
        let mut k = 1;
        while k < h && best.is_none() {
            if y >= k && row_has[y - k] {
                best = Some(y - k);
            } else if y + k < h && row_has[y + k] {
                best = Some(y + k);
            }
            k += 1;
        }
        if let Some(best) = best {
            px.copy_within(best * w * 4..(best + 1) * w * 4, y * w * 4);
        }
    }
}

/// `clothFill`: what a texture's drawn texels leave undrawn, worn from `cloth` (as large): the
/// drawing's own colours spread out from its edge, turning into the cloth's within `reach` texels.
pub(crate) fn cloth_fill(px: &mut [u8], cloth: &mut [u8], w: usize, h: usize, reach: usize) {
    let drawn: Vec<bool> = px.chunks(4).map(|p| p[3] > 0).collect();
    // How many drawn texels are within `reach` of each: summed along the rows, then down them.
    let mut along = vec![0i32; w * h];
    for y in 0..h {
        let at = |x: usize| i32::from(drawn[y * w + x % w]);
        let mut sum: i32 = (0..=2 * reach).map(|x| at(x + w - reach)).sum();
        for x in 0..w {
            along[y * w + x] = sum;
            sum += at(x + reach + 1) - at(x + w - reach);
        }
    }
    spread_fill(px, w, h);
    spread_fill(cloth, w, h);
    let mut down = vec![0i32; w];
    for y in 0..h.min(reach) {
        for x in 0..w {
            down[x] += along[y * w + x];
        }
    }
    for y in 0..h {
        if y + reach < h {
            for x in 0..w {
                down[x] += along[(y + reach) * w + x];
            }
        }
        if y > reach {
            for x in 0..w {
                down[x] -= along[(y - reach - 1) * w + x];
            }
        }
        let all = ((2 * reach + 1) * ((h - 1).min(y + reach) - y.saturating_sub(reach) + 1)) as f64;
        for x in 0..w {
            let o = y * w + x;
            // (Beside a straight edge half of what is about it is drawn.)
            let t = 1.0 - 2.0 * down[x] as f64 / all;
            // (No cloth was seen at all: the drawing's own colours are kept.)
            if drawn[o] || t <= 0.0 || cloth[o * 4 + 3] == 0 {
                continue;
            }
            for k in o * 4..o * 4 + 3 {
                let (from, to) = (px[k] as f64, cloth[k] as f64);
                px[k] = (from + (to - from) * t + 0.5).floor() as u8;
            }
        }
    }
}

/// `spreadFill`: a texture's unwritten texels made the written ones' colours spread smoothly into
/// them (round the ring; `w` and `h` powers of two).
pub(crate) fn spread_fill(px: &mut [u8], w: usize, h: usize) {
    assert!(w.is_power_of_two() && h.is_power_of_two(), "spreadFill: a power of two each way");
    struct Level {
        w: usize,
        h: usize,
        c: Vec<f32>,
        a: Vec<f32>,
    }
    let mut first = Level { w, h, c: vec![0.0; w * h * 3], a: vec![0.0; w * h] };
    for i in 0..w * h {
        if px[i * 4 + 3] == 0 {
            continue;
        }
        first.a[i] = 1.0;
        for k in 0..3 {
            first.c[i * 3 + k] = px[i * 4 + k] as f32;
        }
    }
    let mut levels = vec![first];
    while levels.last().is_some_and(|l| l.w > 1 && l.h > 1) {
        let from = levels.last().unwrap();
        let (tw, th) = (from.w >> 1, from.h >> 1);
        let mut to = Level { w: tw, h: th, c: vec![0.0; tw * th * 3], a: vec![0.0; tw * th] };
        for y in 0..th {
            for x in 0..tw {
                let o = y * tw + x;
                for i in [2 * y * from.w + 2 * x, 2 * y * from.w + 2 * x + 1, (2 * y + 1) * from.w + 2 * x, (2 * y + 1) * from.w + 2 * x + 1] {
                    to.a[o] += from.a[i] / 4.0;
                    for k in 0..3 {
                        to.c[o * 3 + k] += from.c[i * 3 + k] / 4.0;
                    }
                }
            }
        }
        levels.push(to);
    }
    let top = levels.last_mut().unwrap();
    for i in 0..top.a.len() {
        if top.a[i] <= 0.0 {
            continue;
        }
        for k in 0..3 {
            top.c[i * 3 + k] /= top.a[i];
        }
        top.a[i] = 1.0;
    }
    for l in (0..levels.len() - 1).rev() {
        let (lower, upper) = levels.split_at_mut(l + 1);
        let (to, from) = (&mut lower[l], &upper[0]);
        for y in 0..to.h {
            let fy = ((y as f64 - 0.5) / 2.0).clamp(0.0, (from.h - 1) as f64);
            let y0 = fy.floor() as usize;
            let y1 = (from.h - 1).min(y0 + 1);
            let ty = (fy - y0 as f64) as f32;
            for x in 0..to.w {
                let o = y * to.w + x;
                if to.a[o] >= 1.0 {
                    continue;
                }
                let fx = (x as f64 - 0.5) / 2.0;
                let x0 = (fx.floor() as i64).rem_euclid(from.w as i64) as usize;
                let x1 = (x0 + 1) % from.w;
                let tx = (fx - fx.floor()) as f32;
                let (mut a, mut c) = (0.0f32, [0.0f32; 3]);
                for (i, wt) in [(y0 * from.w + x0, (1.0 - tx) * (1.0 - ty)), (y0 * from.w + x1, tx * (1.0 - ty)), (y1 * from.w + x0, (1.0 - tx) * ty), (y1 * from.w + x1, tx * ty)] {
                    a += from.a[i] * wt;
                    for k in 0..3 {
                        c[k] += from.c[i * 3 + k] * wt;
                    }
                }
                if a <= 0.0 {
                    continue;
                }
                let lack = 1.0 - to.a[o];
                for k in 0..3 {
                    to.c[o * 3 + k] += c[k] / a * lack;
                }
                to.a[o] = 1.0;
            }
        }
    }
    let first = &levels[0];
    for i in 0..w * h {
        if px[i * 4 + 3] > 0 || first.a[i] <= 0.0 {
            continue;
        }
        for k in 0..3 {
            px[i * 4 + k] = js_round(first.c[i * 3 + k] as f64).clamp(0.0, 255.0) as u8;
        }
        px[i * 4 + 3] = 255;
    }
}

/// `arm3DProject`: where each vertex of the hand lies in its picture, and how squarely the
/// picture saw it.
pub(crate) fn project(m: &Mesh, to_picture: &dyn Fn(f64, f64) -> [f64; 2]) -> (Vec<f32>, Vec<f32>) {
    let n = m.pos.len() / 3;
    let mut uv = vec![0.0f32; n * 2];
    let mut wt = vec![0.0f32; n];
    for i in 0..n {
        let [u, v] = to_picture(m.pos[i * 3], m.pos[i * 3 + 1]);
        uv[i * 2] = u as f32;
        uv[i * 2 + 1] = v as f32;
        let t = ((m.nrm[i * 3 + 2] - 0.1) / 0.3).clamp(0.0, 1.0);
        wt[i] = (t * t * (3.0 - 2.0 * t) * (1.0 - m.tip.as_ref().map_or(0.0, |tip| tip[i]))) as f32;
    }
    (uv, wt)
}

/// What `upper_arm_alone` gives: laid over the sleeve, beside it, and a still forearm as drawn,
/// apart where the portrait draws in front of it.
pub(crate) struct UpperArm {
    pub(crate) over: Vec<u8>,
    pub(crate) beside: Vec<u8>,
    pub(crate) fore: Option<Vec<u8>>,
    pub(crate) fore_front: Option<Vec<u8>>,
}

/// `asideAt`: how far off its bone the raised forearm's sleeve is drawn, `k` the place among all of `radius`: as
/// `sleeve_aside` has it there.
fn aside_at(model: &ArmModel, k: f64) -> f64 {
    let Some(s) = &model.fore_shift else { return 0.0 };
    let x = (k - (model.radius.len() - s.len()) as f64).max(0.0);
    let i = (s.len() - 2).min(x.floor() as usize);
    let fore = sub(model.raised.wrist, model.raised.elbow);
    (s[i] + (s[i + 1] - s[i]) * (x - i as f64)) * (fore[0].hypot(fore[1]) / len(fore).max(1e-6))
}

/// How far down the bone `a`–`b` (0 to 1) `x`, `y` is, and how far off it, or off `sleeve`'s forearm sleeve as raised there.
fn along(x: f64, y: f64, a: [f64; 2], b: [f64; 2], sleeve: Option<&ArmModel>) -> (f64, f64) {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let t = (((x - a[0]) * dx + (y - a[1]) * dy) / (dx * dx + dy * dy).max(1e-6)).clamp(0.0, 1.0);
    let Some(m) = sleeve.filter(|m| m.fore_shift.is_some()) else { return (t, (x - a[0] - dx * t).hypot(y - a[1] - dy * t)) };
    let k = aside_at(m, (0.5 + 0.5 * (t / m.cuff.max(1e-6)).min(1.0)) * (m.radius.len() - 1) as f64) / dx.hypot(dy).max(1e-6);
    (t, (x - a[0] - dx * t + dy * k).hypot(y - a[1] - dy * t - dx * k))
}

/// `arm3DUpperArmAlone`: the gesture as drawn about its upper arm and elbow alone.
#[allow(clippy::too_many_arguments)]
pub(crate) fn upper_arm_alone(gesture: &[u8], portrait: &[u8], front: &[u8], w: usize, h: usize, model: &ArmModel, scale: f64, portrait_arm: &[f64], still: bool) -> UpperArm {
    let mut out = vec![0u8; gesture.len()];
    let mut beside = vec![0u8; gesture.len()];
    let mut fore = still.then(|| vec![0u8; gesture.len()]);
    let mut fore_front = still.then(|| vec![0u8; gesture.len()]);
    let (s, e, wr) = (model.raised.shoulder, model.raised.elbow, model.raised.wrist);
    let r = &model.radius;
    let half = r.len() >> 1;
    let upper_r = 1.25 * r[..=half].iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let fore_r = 1.1 * r[half..].iter().sum::<f64>() / (r.len() - half) as f64;
    let fore_wide = fore_r.max(1.1 * r[half..].iter().copied().fold(f64::NEG_INFINITY, f64::max));
    let on = |at: [f64; 3]| [at[0], at[1]];
    let (s, e, wr) = (on(s), on(e), on(wr));
    for p in 0..w * h {
        let (x, y) = ((p % w) as f64 / scale, (p / w) as f64 / scale);
        let (_, up_d) = along(x, y, s, e, None);
        let (fore_t, fore_d) = along(x, y, e, wr, Some(model));
        let past_elbow = smoothstep(0.12, 0.25, fore_t);
        let not_fore = 1.0 - past_elbow * (1.0 - smoothstep(fore_r * 0.9, fore_r * 1.1, fore_d));
        let keep = (1.0 - smoothstep(upper_r * 0.9, upper_r * 1.1, up_d)) * not_fore;
        let i = p * 4;
        let k = gesture[i + 3] as f64 / 255.0;
        let a = k.max(portrait[i + 3] as f64 / 255.0);
        for c in 0..3 {
            let v = clamp_u8(gesture[i + c] as f64 * k + portrait[i + c] as f64 * (1.0 - k));
            out[i + c] = v;
            beside[i + c] = v;
        }
        let in_front = front[i + 3] as f64 / 255.0;
        out[i + 3] = clamp_u8(a * keep * (1.0 - in_front) * 255.0);
        beside[i + 3] = clamp_u8(portrait_arm[p] * (1.0 - past_elbow) * (1.0 - in_front) * 255.0);
        if let (Some(fore), Some(fore_front)) = (&mut fore, &mut fore_front) {
            fore[i..i + 3].copy_from_slice(&out[i..i + 3]);
            let sleeve = 1.0 - smoothstep(fore_wide * 1.15, fore_wide * 1.35, fore_d);
            let drawn = k * past_elbow * sleeve;
            let before = drawn * (1.0 - in_front);
            fore[i + 3] = clamp_u8(before * 255.0);
            fore_front[i + 3] = if before < 1.0 { clamp_u8(((drawn - before) / (1.0 - before)).min(1.0) * 255.0) } else { 0 };
            fore_front[i..i + 3].copy_from_slice(&out[i..i + 3]);
        }
    }
    UpperArm { over: out, beside, fore, fore_front }
}

/// How far in from its outer edge a cut arm is still solid, in pixels of the canvas, and how solid.
const CUT_WITHIN: usize = 3;
const CUT_SOLID: u8 = 200;

/// `arm3DCutEdge`: the points (layer, vertex) of the hanging arm's outer edge, as they rest, where
/// the picture's edge cuts it (`arm`, its layers drawn alone, is solid along that edge a tenth of
/// `height`, and nothing of `figure`, what of her is always shown, lies farther out); empty for one
/// that ends inside the picture.
pub(crate) fn cut_edge(layers: &[&[[f32; 2]]], arm: &Picture, figure: &[&[[f32; 2]]], out: f64, height: f64) -> Vec<(usize, usize)> {
    let solid = (0..arm.height)
        .filter(|y| (0..CUT_WITHIN.min(arm.width)).any(|k| arm.pixels[(y * arm.width + if out < 0.0 { k } else { arm.width - 1 - k }) * 4 + 3] > CUT_SOLID))
        .count();
    if solid as f64 <= 0.1 * height {
        return Vec::new();
    }
    let reach = |of: &[&[[f32; 2]]]| of.iter().flat_map(|l| l.iter()).map(|p| out * p[0] as f64).fold(f64::NEG_INFINITY, f64::max);
    let edge = reach(layers);
    if reach(figure) > edge + CUT_WITHIN as f64 {
        return Vec::new();
    }
    let mut on = Vec::new();
    for (l, layer) in layers.iter().enumerate() {
        on.extend(layer.iter().enumerate().filter(|(_, p)| out * p[0] as f64 >= edge - 0.5).map(|(i, _)| (l, i)));
    }
    on
}

/// `ARM3D_INK`: a sleeve's outline as dark as the drawings have theirs where nothing is measured.
pub(crate) const INK: f64 = 0.4;

/// `arm3DInk`: how dark the picture draws the line round its arm, of the cloth just inside it.
pub(crate) fn ink(arm: &[u8], width: usize, height: usize) -> f64 {
    let solid = |x: i64, y: i64| x >= 0 && y >= 0 && (x as usize) < width && (y as usize) < height && arm[(y as usize * width + x as usize) * 4 + 3] > 250;
    let ringed = |x: usize, y: usize, r: f64| {
        (0..8).all(|k| {
            let a = k as f64 * std::f64::consts::FRAC_PI_4;
            solid(js_round(x as f64 + a.cos() * r) as i64, js_round(y as f64 + a.sin() * r) as i64)
        })
    };
    let luma = |x: usize, y: usize| {
        let i = (y * width + x) * 4;
        0.299 * arm[i] as f64 + 0.587 * arm[i + 1] as f64 + 0.114 * arm[i + 2] as f64
    };
    let r = js_round(width.max(height) as f64 / 400.0).max(2.0);
    let (mut edge, mut inside) = (Vec::new(), Vec::new());
    for y in (0..height).step_by(2) {
        for x in (0..width).step_by(2) {
            if !solid(x as i64, y as i64) {
                continue;
            }
            if !ringed(x, y, r * 2.0) {
                edge.push(luma(x, y));
            } else if ringed(x, y, r * 5.0) && !ringed(x, y, r * 9.0) {
                inside.push(luma(x, y));
            }
        }
    }
    if edge.len() < 200 || inside.len() < 200 {
        return INK;
    }
    edge.sort_by(f64::total_cmp);
    inside.sort_by(f64::total_cmp);
    let cloth = inside[inside.len() >> 1];
    if cloth < 1.0 {
        return INK;
    }
    (edge[(edge.len() as f64 * 0.2).floor() as usize] / cloth).clamp(INK, 0.8)
}
