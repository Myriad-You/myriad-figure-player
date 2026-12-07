//! Her scalp over her forehead (`RigCrownOcclusion`): a decomposition leaves the top of her head
//! drawn on the face layer, and as her fringe sways or her head turns the face's own scalp shows
//! where the back hair should cover it. Only where it is proven — the fringe and back hair both
//! cover the upper face at rest — the back hair is drawn once more after the face, within her
//! face's silhouette, opaque above a band of its height and fading out through it; the whole back
//! hair is never reordered. The band stops above any forehead the fringe shows at rest (a drawn
//! hairline, gaps between locks), which is the portrait's.

use crate::package::{Layer, Playback};
use crate::split::{self, Art};

/// Her face, the back hair redrawn over it, and through what band it fades.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Crown {
    pub face: usize,
    pub back: usize,
    pub band: Band,
}

/// Where her scalp is redrawn over her face, if anywhere, from the atlas (straight, `width` ×
/// `height`): the back hair drawn before the face, all her front hair as one.
pub(crate) fn find(playback: &Playback, width: usize, height: usize, rgba: &[u8]) -> Option<Crown> {
    let layers = &playback.layers;
    let face = layers.iter().position(|l| l.role == "face")?;
    let back = layers.iter().position(|l| l.role == "back-hair").filter(|&b| b < face)?;
    let eyes = [playback.anchors.eye_l, playback.anchors.eye_r];
    let eye_top = eyes.iter().flatten().map(|e| e.y0 as f64).fold(f64::INFINITY, f64::min);
    let crop = |l: &Layer| split::crop(l, width, height, rgba);
    let drawing = |l: &Layer, image| Drawing { x: l.x as f64, y: l.y as f64, w: l.w as f64, h: l.h as f64, image };
    let locks: Vec<(&Layer, Art)> = layers.iter().filter(|l| l.role == "front-hair").filter_map(|l| crop(l).map(|art| (l, art))).collect();
    let parts: Vec<Drawing> = locks.iter().map(|(l, art)| drawing(l, art)).collect();
    let ([x, y, w, h], fringe) = union(&parts)?;
    let (face_art, back_art) = (crop(&layers[face])?, crop(&layers[back])?);
    let band = derive(drawing(&layers[face], &face_art), Drawing { x, y, w, h, image: &fringe }, drawing(&layers[back], &back_art), eye_top)?;
    Some(Crown { face, back, band })
}

/// A layer's box in canvas pixels, and its drawing.
#[derive(Clone, Copy)]
pub(crate) struct Drawing<'a> {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub image: &'a Art,
}

impl Drawing<'_> {
    fn valid(&self) -> bool {
        [self.x, self.y, self.w, self.h].iter().all(|v| v.is_finite())
            && self.w > 0.0
            && self.h > 0.0
            && self.image.pixels.len() == self.image.width * self.image.height * 4
            && self.image.width > 0
            && self.image.height > 0
    }

    /// `RigNeckSurface.pixel`, then its alpha; nothing outside.
    fn alpha(&self, x: f64, y: f64) -> u8 {
        let px = ((x - self.x) / self.w * self.image.width as f64).floor();
        let py = ((y - self.y) / self.h * self.image.height as f64).floor();
        if !(px >= 0.0 && py >= 0.0 && px < self.image.width as f64 && py < self.image.height as f64) {
            return 0;
        }
        self.image.pixels[(py as usize * self.image.width + px as usize) * 4 + 3]
    }
}

/// Where in the back hair's own height (0 its top, 1 its bottom) the redrawn scalp fades out:
/// opaque above `start`, gone below `end`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Band {
    pub start: f64,
    pub end: f64,
}

/// `RigCrownOcclusion.derive`: `eye_top` is the higher of her eyes' tops.
pub(crate) fn derive(face: Drawing, front: Drawing, back: Drawing, eye_top: f64) -> Option<Band> {
    let span = eye_top - face.y;
    if !(face.valid() && front.valid() && back.valid())
        || !span.is_finite()
        || span < face.h * 0.3
        || span > face.h * 0.8
        || front.y > face.y
        || back.y > face.y
        || back.w < face.w * 0.8
    {
        return None;
    }
    // At rest the fringe and the back hair both cover the middle of her upper forehead.
    let (mut count, mut covered_front, mut covered_back) = (0, 0, 0);
    for row in 0..12 {
        for column in 0..8 {
            let x = face.x + face.w * (0.3 + (column as f64 + 0.5) / 8.0 * 0.4);
            let y = face.y + span * (row as f64 + 0.5) / 12.0 * 0.65;
            if face.alpha(x, y) < 192 {
                continue;
            }
            count += 1;
            covered_front += (front.alpha(x, y) >= 192) as usize;
            covered_back += (back.alpha(x, y) >= 224) as usize;
        }
    }
    if count < 48 || (covered_front as f64) < count as f64 * 0.9 || (covered_back as f64) < count as f64 * 0.95 {
        return None;
    }
    // The first row down with a forehead showing three pixels wide anywhere across the face, after
    // one that showed too, sets the band's end a row above that one.
    let (mut start, mut end, mut previous) = (0.65, 0.85, None::<f64>);
    for row in 0..22 {
        let progress = 0.2 + row as f64 * 0.03;
        let y = face.y + span * progress;
        let (mut run, mut opening) = (0, false);
        for column in 0..48 {
            let x = face.x + face.w * (0.05 + (column as f64 + 0.5) / 48.0 * 0.9);
            run = if face.alpha(x, y) >= 192 && front.alpha(x, y) < 64 { run + 1 } else { 0 };
            opening |= run >= 3;
        }
        if opening && let Some(previous) = previous {
            end = (previous - 0.03).max(0.2);
            start = (end - 0.2).max(0.0);
            break;
        }
        previous = opening.then_some(progress);
    }
    Some(Band { start: (face.y + span * start - back.y) / back.h, end: (face.y + span * end - back.y) / back.h })
}

/// `Math.round`.
fn js_round(x: f64) -> i64 {
    let r = x.floor();
    if x - r >= 0.5 { r as i64 + 1 } else { r as i64 }
}

/// `RigCrownOcclusion.union`: front hair cut into locks covers her scalp together, as one drawing
/// over their joint box whose alpha is the highest of theirs (colour left out). One lock is
/// itself; none, nothing.
pub(crate) fn union(parts: &[Drawing]) -> Option<([f64; 4], Art)> {
    let (first, rest) = parts.split_first()?;
    if rest.is_empty() {
        return Some(([first.x, first.y, first.w, first.h], first.image.clone()));
    }
    let x0 = parts.iter().map(|p| p.x).fold(f64::INFINITY, f64::min);
    let y0 = parts.iter().map(|p| p.y).fold(f64::INFINITY, f64::min);
    let x1 = parts.iter().map(|p| p.x + p.w).fold(f64::NEG_INFINITY, f64::max);
    let y1 = parts.iter().map(|p| p.y + p.h).fold(f64::NEG_INFINITY, f64::max);
    let scale = parts.iter().map(|p| p.image.width as f64 / p.w.max(1e-6)).fold(f64::NEG_INFINITY, f64::max);
    let width = js_round((x1 - x0) * scale).max(1) as usize;
    let height = js_round((y1 - y0) * scale).max(1) as usize;
    let mut pixels = vec![0u8; width * height * 4];
    for row in 0..height {
        for column in 0..width {
            let (x, y) = (x0 + (column as f64 + 0.5) / scale, y0 + (row as f64 + 0.5) / scale);
            pixels[(row * width + column) * 4 + 3] = parts.iter().map(|p| p.alpha(x, y)).max().unwrap_or(0);
        }
    }
    Some(([x0, y0, x1 - x0, y1 - y0], Art { width, height, pixels }))
}

/// How opaque the redrawn back hair is at `v`, its own height from the top (`crown_opacity` in
/// the Mac's fragment shader; `crown` in rig.wgsl).
#[cfg(test)]
fn opacity(band: Band, v: f64) -> f64 {
    if band.end > band.start { 1.0 - crate::shell::smooth((v - band.start) / (band.end - band.start)) } else { 1.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid(width: usize, height: usize, alpha: u8) -> Art {
        Art { width, height, pixels: [200, 150, 120, alpha].repeat(width * height) }
    }

    /// A 100×100 face at the origin; back hair 120 wide from above it; a fringe covering its top
    /// `fringe` pixels, with a 10 pixel gap between locks at x 10…20 from `gap` down.
    fn head(fringe: usize, gap: usize) -> (Art, Art, Art) {
        let mut front = solid(100, 100, 0);
        for y in 0..fringe {
            for x in 0..100 {
                if !(y >= gap && (10..20).contains(&x)) {
                    front.pixels[(y * 100 + x) * 4 + 3] = 255;
                }
            }
        }
        (solid(100, 100, 255), front, solid(120, 120, 255))
    }

    fn drawings<'a>(face: &'a Art, front: &'a Art, back: &'a Art) -> (Drawing<'a>, Drawing<'a>, Drawing<'a>) {
        (
            Drawing { x: 0.0, y: 0.0, w: 100.0, h: 100.0, image: face },
            Drawing { x: 0.0, y: 0.0, w: 100.0, h: 100.0, image: front },
            Drawing { x: -10.0, y: -20.0, w: 120.0, h: 120.0, image: back },
        )
    }

    #[test]
    fn a_fringe_over_her_whole_forehead_gives_the_scalp_its_default_band() {
        let (face, front, back) = head(50, 100);
        let (f, h, b) = drawings(&face, &front, &back);
        let band = derive(f, h, b, 50.0).expect("fringe and back hair cover her forehead");
        // 0.65 and 0.85 of the 50 pixels to her eyes, in the back hair's 120 from y −20.
        assert!((band.start - (32.5 + 20.0) / 120.0).abs() < 1e-9 && (band.end - (42.5 + 20.0) / 120.0).abs() < 1e-9, "{band:?}");
        assert_eq!(opacity(band, 0.0), 1.0);
        assert_eq!(opacity(band, 1.0), 0.0);
    }

    #[test]
    fn a_gap_between_locks_stops_the_band_above_it() {
        // The forehead shows between locks from y 20, 40% of the way to her eyes.
        let (face, front, back) = head(50, 20);
        let (f, h, b) = drawings(&face, &front, &back);
        let band = derive(f, h, b, 50.0).expect("still covered across the middle");
        // Rows at 0.41 and 0.44 show it; the band ends a row above the first, at 0.38.
        let end = (50.0 * 0.38 + 20.0) / 120.0;
        assert!((band.end - end).abs() < 1e-9 && (band.start - (50.0 * 0.18 + 20.0) / 120.0).abs() < 1e-9, "{band:?}");
    }

    #[test]
    fn a_short_fringe_proves_nothing() {
        let (face, front, back) = head(10, 100);
        let (f, h, b) = drawings(&face, &front, &back);
        assert!(derive(f, h, b, 50.0).is_none());
    }

    #[test]
    fn locks_cover_together() {
        let (left, right) = (solid(10, 10, 255), solid(10, 10, 128));
        let parts = [Drawing { x: 0.0, y: 0.0, w: 10.0, h: 10.0, image: &left }, Drawing { x: 20.0, y: 5.0, w: 10.0, h: 10.0, image: &right }];
        let (bounds, art) = union(&parts).unwrap();
        assert_eq!(bounds, [0.0, 0.0, 30.0, 15.0]);
        assert_eq!((art.width, art.height), (30, 15));
        let alpha = |x: usize, y: usize| art.pixels[(y * 30 + x) * 4 + 3];
        assert_eq!((alpha(5, 2), alpha(25, 12), alpha(15, 7)), (255, 128, 0));
    }
}
