//! How the player plays a figure split into pieces (docs/format.md §5.14.5; `piecePlay.ts`,
//! `wornSurface.ts`): the layers of role `topwear` drawn as one surface, a piece that follows its
//! host played as a layer whose `mount` is that host, one that follows its own key marked to take
//! it, and a layer that is a piece already not cut again.

use std::collections::HashMap;

use serde::Deserialize;

use crate::package::{Layer, Playback};
use crate::split::Art;

/// The table of a version 9 package's pieces (`pieces`, §5.14.3), as far as the player reads it.
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct Table {
    pub pieces: Vec<Piece>,
}

/// One piece of the table: its id, what it is worn on, and how it turns with the head.
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct Piece {
    pub id: String,
    /// What a person calls it (`label`): a garment's piece may be told its kind by it (`piece_swing`).
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub host: Option<String>,
    #[serde(default)]
    pub follow: Option<String>,
}

/// The roles whose layers are worn as one surface (§5.14.5): what lies on it takes no key or host
/// of a piece's own.
const SURFACE_ROLES: [&str; 2] = ["topwear", "bottomwear"];

/// `playPieces`: a package's layers as the player plays their pieces. A layer of a piece that
/// follows its host, and is a layer §5.3.7 reads a `mount` on, is played as one whose `mount` is
/// the host; a layer of a piece that follows its own key is marked to take it (`own_key`). A layer
/// with a `mount` of its own, and a layer of the worn surface, takes neither. Read after each
/// layer's role is resolved; without a table, nothing changes.
pub(crate) fn play(playback: &mut Playback) {
    let Some(table) = playback.pieces.as_ref().filter(|t| !t.pieces.is_empty()) else { return };
    let by_id: HashMap<&str, &Piece> = table.pieces.iter().map(|p| (p.id.as_str(), p)).collect();
    for layer in &mut playback.layers {
        let Some(piece) = by_id.get(layer.piece.as_deref().unwrap_or(&layer.role)) else { continue };
        if SURFACE_ROLES.contains(&layer.role.as_str()) || crate::mount::of(layer).is_some() {
            continue;
        }
        match (piece.follow.as_deref(), piece.host.as_deref()) {
            (Some("host"), Some(host)) if crate::attach::rigid(layer) => layer.mount = Some(host.to_owned()),
            (Some("own"), _) => layer.own_key = Some(piece.id.clone()),
            _ => {}
        }
    }
}

/// `isSplitPiece`: whether a layer is a piece already (§5.14.5, not cut again): its `piece` names
/// more than a class.
pub fn is_split(layer: &Layer) -> bool {
    layer.piece.as_deref().is_some_and(|p| p.contains(':'))
}

/// `wornSurface`: the layers of `role` but linings, in drawing order, as one surface: the one
/// layer there is, or several when at least one names its piece (a split figure, even where a
/// remnant left unsplit names none) and all lie on one rectangle. None for none, and for several of
/// a figure not split.
pub(crate) fn worn_surface(layers: &[Layer], role: &str) -> Option<Vec<usize>> {
    let worn: Vec<usize> = (0..layers.len()).filter(|&i| layers[i].role == role && !crate::shoulder::lining(&layers[i].name)).collect();
    if worn.len() == 1 {
        return Some(worn);
    }
    let first = &layers[*worn.first()?];
    let same = |l: &Layer| l.x == first.x && l.y == first.y && l.w == first.w && l.h == first.h;
    (worn.iter().any(|&i| layers[i].piece.is_some()) && worn.iter().all(|&i| same(&layers[i]))).then_some(worn)
}

/// The worn top of several layers (`wornSurface(…, 'topwear')` when it is more than one).
pub(crate) fn split_top(layers: &[Layer]) -> Option<Vec<usize>> {
    worn_surface(layers, "topwear").filter(|s| s.len() > 1)
}

/// A number written to a `Uint8ClampedArray`: clamped, and rounded half to even.
fn clamped(v: f64) -> u8 {
    v.clamp(0.0, 255.0).round_ties_even() as u8
}

/// Where a pixel of an image `width` × `height` falls in another's of the same canvas rectangle.
fn sample_at(own: &Art, width: usize, height: usize, x: usize, y: usize) -> (usize, usize) {
    let sx = if own.width == width { x } else { (((x as f64 + 0.5) * own.width as f64 / width as f64).floor() as usize).min(own.width - 1) };
    let sy = if own.height == height { y } else { (((y as f64 + 0.5) * own.height as f64 / height as f64).floor() as usize).min(own.height - 1) };
    (sx, sy)
}

/// `surfacePixels`: the surface's drawing, its layers' drawn one over another in order, at the size
/// the first is read at (each of the others read at the nearest of its own pixels). One layer's is
/// its own.
pub(crate) fn surface_pixels(surface: &[usize], read: impl Fn(usize) -> Option<Art>) -> Option<Art> {
    let (&first, rest) = surface.split_first()?;
    let mut base = read(first).filter(|a| a.width > 0 && a.height > 0)?;
    let (width, height) = (base.width, base.height);
    for &layer in rest {
        let Some(own) = read(layer).filter(|a| a.width > 0 && a.height > 0) else { continue };
        for y in 0..height {
            let sy = (((y as f64 + 0.5) * own.height as f64 / height as f64).floor() as usize).min(own.height - 1);
            for x in 0..width {
                let sx = (((x as f64 + 0.5) * own.width as f64 / width as f64).floor() as usize).min(own.width - 1);
                let s = (sy * own.width + sx) * 4;
                let top = own.pixels[s + 3] as f64 / 255.0;
                if top == 0.0 {
                    continue;
                }
                let d = (y * width + x) * 4;
                let under = base.pixels[d + 3] as f64 / 255.0 * (1.0 - top);
                let alpha = top + under;
                for c in 0..3 {
                    base.pixels[d + c] = clamped((own.pixels[s + c] as f64 * top + base.pixels[d + c] as f64 * under) / alpha);
                }
                base.pixels[d + 3] = clamped(alpha * 255.0);
            }
        }
    }
    Some(base)
}

/// `shareSurfacePatch`: pixels repainted on the surface given back to its layers, each changed pixel
/// to the topmost layer drawn there (the first, where none is): each layer that takes some, with
/// its drawing so changed.
pub(crate) fn share_patch(surface: &[usize], before: &Art, after: &Art, read: impl Fn(usize) -> Option<Art>) -> Vec<(usize, Art)> {
    let owns: Vec<Option<Art>> = surface.iter().map(|&l| read(l).filter(|a| a.width > 0 && a.height > 0)).collect();
    let (width, height) = (before.width, before.height);
    let mut shares: Vec<(usize, Art)> = Vec::new();
    if width == 0 || height == 0 {
        return shares;
    }
    for y in 0..height {
        for x in 0..width {
            let d = (y * width + x) * 4;
            if before.pixels[d..d + 4] == after.pixels[d..d + 4] {
                continue;
            }
            let taker = (1..surface.len())
                .rev()
                .find(|&k| {
                    owns[k].as_ref().is_some_and(|own| {
                        let (sx, sy) = sample_at(own, width, height, x, y);
                        own.pixels[(sy * own.width + sx) * 4 + 3] > 0
                    })
                })
                .unwrap_or(0);
            let Some(own) = owns[taker].as_ref() else { continue };
            let (sx, sy) = sample_at(own, width, height, x, y);
            let at = match shares.iter().position(|(k, _)| *k == taker) {
                Some(at) => at,
                None => {
                    shares.push((taker, own.clone()));
                    shares.len() - 1
                }
            };
            let s = (sy * own.width + sx) * 4;
            shares[at].1.pixels[s..s + 4].copy_from_slice(&after.pixels[d..d + 4]);
        }
    }
    shares.into_iter().map(|(k, art)| (surface[k], art)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn art(width: usize, height: usize, px: [u8; 4]) -> Art {
        Art { width, height, pixels: px.repeat(width * height) }
    }

    #[test]
    fn a_surface_is_its_layers_drawn_over_one_another_at_the_first_ones_size() {
        let mut top = art(1, 1, [0, 0, 255, 128]);
        top.pixels = vec![0, 0, 255, 128];
        let layers = [art(2, 2, [255, 0, 0, 255]), top];
        let surface = surface_pixels(&[0, 1], |i| Some(layers[i].clone())).unwrap();
        assert_eq!((surface.width, surface.height), (2, 2));
        // 128/255 blue over opaque red, rounded as a Uint8ClampedArray rounds.
        let t = 128.0 / 255.0;
        assert_eq!(&surface.pixels[..4], &[clamped(255.0 * (1.0 - t)), 0, clamped(255.0 * t), 255]);
    }

    #[test]
    fn a_patch_goes_to_the_topmost_layer_drawn_there_else_the_first() {
        let mut upper = art(2, 1, [0, 0, 0, 0]);
        upper.pixels[3] = 255; // drawn at x 0 only
        let layers = [art(2, 1, [9, 9, 9, 255]), upper];
        let before = surface_pixels(&[0, 1], |i| Some(layers[i].clone())).unwrap();
        let after = Art { width: 2, height: 1, pixels: vec![1, 2, 3, 255, 4, 5, 6, 255] };
        let shares = share_patch(&[10, 11], &before, &after, |i| Some(layers[i - 10].clone()));
        let upper = shares.iter().find(|(k, _)| *k == 11).expect("the upper layer takes x 0");
        assert_eq!(&upper.1.pixels[..4], &[1, 2, 3, 255]);
        let first = shares.iter().find(|(k, _)| *k == 10).expect("the first takes x 1");
        assert_eq!(&first.1.pixels[4..], &[4, 5, 6, 255]);
    }

    #[test]
    fn a_layer_read_at_another_size_takes_its_share_at_its_nearest_pixel() {
        // The first 4 × 2; the second 2 × 1 over the same rectangle, drawn on its left half.
        let mut upper = art(2, 1, [0, 0, 0, 0]);
        upper.pixels[..4].copy_from_slice(&[0, 0, 200, 255]);
        let layers = [art(4, 2, [9, 9, 9, 255]), upper];
        let before = surface_pixels(&[0, 1], |i| Some(layers[i].clone())).unwrap();
        assert_eq!((before.width, before.height), (4, 2));
        assert_eq!(&before.pixels[4..8], &[0, 0, 200, 255], "x 1 samples the upper's x 0");
        assert_eq!(&before.pixels[8..12], &[9, 9, 9, 255], "x 2 samples its x 1, nothing");
        let mut after = before.clone();
        after.pixels[4..8].copy_from_slice(&[1, 1, 1, 255]); // (1, 0): the upper's (0, 0)
        after.pixels[(4 + 3) * 4..(4 + 3) * 4 + 4].copy_from_slice(&[2, 2, 2, 255]); // (3, 1): the first's own
        let shares = share_patch(&[0, 1], &before, &after, |i| Some(layers[i].clone()));
        assert_eq!(shares.iter().map(|(k, _)| *k).collect::<Vec<_>>(), [1, 0]);
        assert_eq!((shares[0].1.width, shares[0].1.height), (2, 1));
        assert_eq!(&shares[0].1.pixels[..4], &[1, 1, 1, 255]);
        assert_eq!(&shares[1].1.pixels[28..32], &[2, 2, 2, 255]);
    }
}
