//! Where her bare arm meets her bare shoulder, one skin (`RigShoulderSurface`, `RigShoulder`):
//! a decomposition draws the arm and the top apart, and their seam shows as a line of the top's
//! edge between two skins. At load, where the arm's skin is proven to lie on the shoulder's —
//! enough rows of it, matching within 35 a channel — the top's edge takes the arm's colour over a
//! band that fades into the shoulder, every alpha byte kept.

use crate::package::{Layer, Playback};
use crate::split::{Art, Pixels};

/// A layer's box in canvas pixels.
#[derive(Clone, Copy)]
struct Bounds {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

impl Bounds {
    fn of(layer: &Layer) -> Bounds {
        Bounds { x: layer.x as f64, y: layer.y as f64, w: layer.w as f64, h: layer.h as f64 }
    }

    fn valid(&self) -> bool {
        [self.x, self.y, self.w, self.h].iter().all(|v| v.is_finite()) && self.w > 0.0 && self.h > 0.0
    }
}

/// `RigShoulder.isSkinTone`.
fn skin_tone([r, g, b]: [i32; 3]) -> bool {
    r > 100 && r > g + 3 && g > b - 12 && r - b > 8 && r - g < 85
}

/// `RigContactRaster.color`: the colour at a canvas point over `layer`, if fairly opaque there.
fn color(art: &Art, layer: Bounds, x: f64, y: f64) -> Option<[i32; 3]> {
    let ix = ((x - layer.x) / layer.w * art.width as f64).floor();
    let iy = ((y - layer.y) / layer.h * art.height as f64).floor();
    if !(ix >= 0.0 && iy >= 0.0 && ix < art.width as f64 && iy < art.height as f64) {
        return None;
    }
    let p = &art.pixels[(iy as usize * art.width + ix as usize) * 4..][..4];
    (p[3] >= 220).then(|| [p[0] as i32, p[1] as i32, p[2] as i32])
}

/// Her bare arms whose skin lies on her one top's (`RigSurfaceBindings`): the top, and each such
/// arm with where it touches.
#[derive(Debug, Clone, PartialEq)]
pub struct Shoulders {
    pub torso: usize,
    pub arms: Vec<(usize, Touch)>,
}

/// Where an arm's skin was proven to lie on the shoulder's: rows of `(left, right, y)` in canvas
/// pixels, and the arm's width.
#[derive(Debug, Clone, PartialEq)]
pub struct Touch {
    rows: Vec<(f64, f64, f64)>,
    width: f64,
}

impl Touch {
    /// `RigShoulder.contactWeights`: how much each of `rest` (canvas points on the arm) is held by
    /// the shoulder, full within an eighth of the arm's width of where they touch.
    pub(crate) fn weights(&self, rest: &[[f32; 2]]) -> Vec<f32> {
        rest.iter()
            .map(|p| {
                let (px, py) = (p[0] as f64, p[1] as f64);
                let distance = self.rows.iter().fold(f64::INFINITY, |d, &(left, right, y)| d.min((left - px).max(0.0).max(px - right).hypot(py - y)));
                (1.0 - crate::shell::smooth((distance - self.width * 0.12) / (self.width * 0.7))) as f32
            })
            .collect()
    }
}

/// Which of her arms lie on her top, read from each layer's `pixels`; none without exactly one top, or one split figure's top
/// (format §5.14.5), whose pieces are read as the one surface they draw, the first standing for them.
pub(crate) fn find(playback: &Playback, pixels: &Pixels) -> Option<Shoulders> {
    let layers = &playback.layers;
    let surface = crate::pieces::worn_surface(layers, "topwear")?;
    let torso = surface[0];
    if !layers.iter().any(|l| l.role == "handwear") {
        return None;
    }
    let body = crate::pieces::surface_pixels(&surface, |i| pixels.layer(&layers[i]))?;
    let arms = (0..layers.len())
        .filter(|&i| layers[i].role == "handwear")
        .filter_map(|i| Some((i, touch(Bounds::of(&layers[i]), &pixels.layer(&layers[i])?, Bounds::of(&layers[torso]), &body)?)))
        .collect();
    Some(Shoulders { torso, arms })
}

/// Her top's layers, the first her torso: the pieces of a split figure's, else the one.
fn surface(playback: &Playback, shoulders: &Shoulders) -> Vec<usize> {
    crate::pieces::worn_surface(&playback.layers, "topwear").unwrap_or_else(|| vec![shoulders.torso])
}

/// Her top as each layer's `pixels` have it, the one drawing of a split figure's pieces
/// (`torsoPixels`), when an arm lies on her shoulders: what [`fill`] paints her seams on.
pub(crate) fn body(playback: &Playback, shoulders: Option<&Shoulders>, pixels: &Pixels) -> Option<Art> {
    let shoulders = shoulders.filter(|s| !s.arms.is_empty())?;
    crate::pieces::surface_pixels(&surface(playback, shoulders), |i| pixels.layer(&playback.layers[i]))
}

/// The seams where her bare arms lie on her bare shoulders, painted over her top as `body` had it
/// (`fuseShoulderPatch`): by layer, a patch to draw over it that no layer reads.
/// Only an arm whose skin touches the top's (`shoulders`) gives, as `layerGpuBinding.ts` binds its
/// shoulder contact.
/// A split figure's top is painted as the one surface, each pixel changed written over the piece
/// drawn on top there as `pixels` have it now; one top's patch is the whole of `body`, seams and all.
pub(crate) fn fill(playback: &Playback, shoulders: Option<&Shoulders>, body: Option<&Art>, pixels: &Pixels) -> Vec<(usize, Art)> {
    let (Some(shoulders), Some(body)) = (shoulders.filter(|s| !s.arms.is_empty()), body) else { return Vec::new() };
    let torso = &playback.layers[shoulders.torso];
    let surface = surface(playback, shoulders);
    let read = |i: usize| pixels.layer(&playback.layers[i]);
    let arms: Vec<(Bounds, Art)> = shoulders
        .arms
        .iter()
        .filter_map(|(i, _)| pixels.layer(&playback.layers[*i]).map(|art| (Bounds::of(&playback.layers[*i]), art)))
        .collect();
    let Some(fused) = fuse(Bounds::of(torso), body, &arms) else { return Vec::new() };
    if surface.len() == 1 { vec![(shoulders.torso, fused)] } else { crate::pieces::share_patch(&surface, body, &fused, read) }
}

/// `RigLayerSemantics.isLiningPiece`: `…-lining` or `…-lining-2`.
pub(crate) fn lining(name: &str) -> bool {
    let Some(at) = name.rfind("-lining") else { return false };
    let rest = &name[at + "-lining".len()..];
    rest.is_empty() || rest.strip_prefix('-').is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// `RigShoulder.contactWeights`: where the arm's skin lies on the shoulder's, none when it does
/// not touch the top's over enough rows.
fn touch(arm: Bounds, image: &Art, torso: Bounds, body: &Art) -> Option<Touch> {
    if !arm.valid() || !torso.valid() || image.pixels.len() != image.width * image.height * 4 || body.pixels.len() != body.width * body.height * 4 {
        return None;
    }
    let matching = |a: [i32; 3], b: Option<[i32; 3]>| {
        b.is_some_and(|b| skin_tone(a) && skin_tone(b) && (0..3).all(|c| (a[c] - b[c]).abs() < 35))
    };
    let inner_right = arm.x + arm.w / 2.0 < torso.x + torso.w / 2.0;
    let (step, reach) = ((arm.h / 80.0).max(1.0), (arm.w * 0.08).max(2.0));
    let mut contacts: Vec<(f64, f64, f64)> = Vec::new();
    let mut y = arm.y;
    while y < arm.y + arm.h * 0.65 {
        for n in 0..40 {
            let x = arm.x + arm.w * if inner_right { 1.0 - n as f64 / 80.0 } else { n as f64 / 80.0 };
            let Some(own) = color(image, arm, x, y) else { continue };
            if skin_tone(own) {
                let mut d = 0.0;
                while d <= reach {
                    if matching(own, color(body, torso, x + if inner_right { d } else { -d }, y)) {
                        let (direction, stride) = (if inner_right { -1.0 } else { 1.0 }, (arm.w / 160.0).max(1.0));
                        let (mut outer, mut distance) = (x, stride);
                        while distance <= arm.w {
                            let candidate = x + distance * direction;
                            let Some(there) = color(image, arm, candidate, y) else { break };
                            if !matching(there, color(body, torso, candidate, y)) {
                                break;
                            }
                            outer = candidate;
                            distance += stride;
                        }
                        contacts.push((x.min(outer), x.max(outer), y));
                        break;
                    }
                    d += (reach / 4.0).max(1.0);
                }
            }
            break;
        }
        y += step;
    }
    if contacts.len() < 10 || contacts[contacts.len() - 1].2 - contacts[0].2 < arm.h * 0.18 {
        return None;
    }
    Some(Touch { rows: contacts, width: arm.w })
}

/// A row of the top's edge proven to lie under the arm's skin, and the arm's colours across it.
struct Row {
    x: usize,
    y: usize,
    donors: Vec<[u8; 4]>,
    strong: bool,
}

/// `RigShoulderSurface.fuse`: the top's drawing with its shoulder seams painted, none when no
/// arm lies on enough of it.
fn fuse(torso: Bounds, body: &Art, arms: &[(Bounds, Art)]) -> Option<Art> {
    let (width, height) = (body.width, body.height);
    if !torso.valid() || body.pixels.len() != width * height * 4 || width == 0 || height == 0 {
        return None;
    }
    let pixel = |art: &Art, x: f64, y: f64| -> Option<[u8; 4]> {
        let (x, y) = (x.floor(), y.floor());
        if !(x >= 0.0 && y >= 0.0 && x < art.width as f64 && y < art.height as f64) {
            return None;
        }
        let p = &art.pixels[(y as usize * art.width + x as usize) * 4..][..4];
        Some([p[0], p[1], p[2], p[3]])
    };
    let skin = |p: Option<[u8; 4]>| p.is_some_and(|p| p[3] >= 250 && skin_tone([p[0] as i32, p[1] as i32, p[2] as i32]));
    let mut output: Option<Vec<u8>> = None;
    for (arm, image) in arms {
        let arm = *arm;
        if !arm.valid() || image.pixels.len() != image.width * image.height * 4 {
            continue;
        }
        let band = (width as f64 / torso.w * arm.w * 0.055 + 0.5).floor().max(6.0);
        if band >= width as f64 {
            continue;
        }
        let band = band as i64;
        let direction: i64 = if arm.x + arm.w / 2.0 < torso.x + torso.w / 2.0 { 1 } else { -1 };
        let mut rows = Vec::new();
        for y in 0..height {
            let wy = torso.y + (y as f64 + 0.5) / height as f64 * torso.h;
            if wy < arm.y || wy > arm.y + arm.h * 0.65 {
                continue;
            }
            let (near, far) = if direction == 1 { (arm.x, arm.x + arm.w) } else { (arm.x + arm.w, arm.x) };
            let start_d = ((near - torso.x) / torso.w * width as f64).floor();
            let end_d = ((far - torso.x) / torso.w * width as f64).floor();
            let inside_image = if direction == 1 { start_d < width as f64 && end_d >= 0.0 } else { start_d >= 0.0 && end_d < width as f64 };
            if !start_d.is_finite() || !end_d.is_finite() || !inside_image {
                continue;
            }
            let start = start_d.clamp(0.0, width as f64 - 1.0) as i64;
            let end = end_d.clamp(-1.0, width as f64) as i64;
            let mut x = start;
            while if direction == 1 { x <= end } else { x >= end } {
                let here = x;
                x += direction;
                let Some(edge) = pixel(body, here as f64, y as f64) else { continue };
                if edge[3] < 16 {
                    continue;
                }
                let inside = pixel(body, (here + direction * band) as f64, y as f64);
                if !skin(inside) {
                    break;
                }
                let (mut donors, mut strong) = (Vec::new(), true);
                for d in 0..=band {
                    let wx = torso.x + ((here + direction * d) as f64 + 0.5) / width as f64 * torso.w;
                    let donor = pixel(image, (wx - arm.x) / arm.w * image.width as f64, (wy - arm.y) / arm.h * image.height as f64);
                    let ordinary = skin(donor);
                    let highlight = donor.is_some_and(|p| p[3] >= 250 && p[2] >= 220 && p[0] >= p[1] && p[1] >= p[2] && p[0] as i32 - p[2] as i32 >= 4);
                    let (Some(donor), Some(inside)) = (donor, inside) else { break };
                    if !(ordinary || highlight) || (0..3).any(|c| (donor[c] as i32 - inside[c] as i32).abs() > 35) {
                        break;
                    }
                    donors.push(donor);
                    strong &= ordinary;
                }
                if donors.len() as i64 == band + 1 {
                    rows.push(Row { x: here as usize, y, donors, strong });
                }
                break;
            }
        }
        let seeds = rows.iter().filter(|r| r.strong).count();
        if (seeds as f64) < (arm.h / torso.h * height as f64 * 0.15).max(12.0) {
            continue;
        }
        // Weak rows (a highlight among the donors) count only within three bands of a strong one.
        let mut accepted: std::collections::HashSet<usize> = rows.iter().filter(|r| r.strong).map(|r| r.y).collect();
        for forward in [true, false] {
            let (mut distance, mut previous) = (f64::INFINITY, f64::NEG_INFINITY);
            let ordered: Box<dyn Iterator<Item = &Row>> = if forward { Box::new(rows.iter()) } else { Box::new(rows.iter().rev()) };
            for row in ordered {
                if (row.y as f64 - previous).abs() != 1.0 {
                    distance = f64::INFINITY;
                }
                distance = if row.strong { 0.0 } else { distance + 1.0 };
                if distance <= band as f64 * 3.0 {
                    accepted.insert(row.y);
                }
                previous = row.y as f64;
            }
        }
        for row in rows.iter().filter(|r| accepted.contains(&r.y)) {
            for d in 0..band {
                let i = ((row.y * width) as i64 + row.x as i64 + direction * d) as usize * 4;
                let t = ((d - 2) as f64 / (band - 2) as f64).max(0.0);
                let mix = t * t * (3.0 - 2.0 * t);
                let out = output.get_or_insert_with(|| body.pixels.clone());
                for c in 0..3 {
                    out[i + c] = (row.donors[d as usize][c] as f64 * (1.0 - mix) + body.pixels[i + c] as f64 * mix + 0.5).floor() as u8;
                }
            }
        }
    }
    output.map(|pixels| Art { width, height, pixels })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHOULDER: [u8; 4] = [230, 190, 170, 255];
    const ARM: [u8; 4] = [225, 185, 165, 255];

    /// A 100×100 top whose bare shoulder ends at x 80, and a bare arm over x 70…100 lying on it.
    fn figure() -> (Bounds, Art, Bounds, Art) {
        let mut body = vec![0u8; 100 * 100 * 4];
        for y in 0..100 {
            for x in 0..80 {
                body[(y * 100 + x) * 4..][..4].copy_from_slice(&SHOULDER);
            }
        }
        let torso = Bounds { x: 0.0, y: 0.0, w: 100.0, h: 100.0 };
        let arm = Bounds { x: 70.0, y: 0.0, w: 30.0, h: 100.0 };
        (torso, Art { width: 100, height: 100, pixels: body }, arm, Art { width: 30, height: 100, pixels: ARM.repeat(30 * 100) })
    }

    #[test]
    fn a_bare_arm_on_a_bare_shoulder_paints_the_seam_in_its_skin() {
        let (torso, body, arm, image) = figure();
        let weights = touch(arm, &image, torso, &body).expect("the arm's skin lies on the shoulder's").weights(&[[75.0, 20.0], [95.0, 99.0]]);
        assert!(weights[0] > 0.99 && weights[1] < weights[0], "{weights:?}");
        let fused = fuse(torso, &body, &[(arm, image)]).expect("a seam to paint");
        let at = |a: &Art, x: usize, y: usize| a.pixels[(y * a.width + x) * 4..][..4].to_vec();
        // The top's edge under the arm is the arm's skin; a band in, the shoulder's; alpha kept.
        assert_eq!(at(&fused, 79, 10), ARM.to_vec());
        assert_eq!(at(&fused, 72, 10), SHOULDER.to_vec());
        assert_eq!(at(&fused, 85, 10), at(&body, 85, 10));
        // Below the arm's upper two thirds, nothing.
        assert_eq!(at(&fused, 79, 80), SHOULDER.to_vec());
    }

    #[test]
    fn a_sleeve_leaves_the_shoulder_alone() {
        let (torso, body, arm, _) = figure();
        let sleeve = Art { width: 30, height: 100, pixels: [40, 50, 120, 255].repeat(30 * 100) };
        assert!(touch(arm, &sleeve, torso, &body).is_none());
        assert!(fuse(torso, &body, &[(arm, sleeve)]).is_none());
    }

    #[test]
    fn lining_pieces_are_named_so() {
        assert!(lining("coat-lining") && lining("coat-lining-2"));
        assert!(!lining("coat") && !lining("coat-lining-x") && !lining("coat-lining-"));
    }
}
