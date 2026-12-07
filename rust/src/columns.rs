//! A standing figure's limbs in her turn (`figureColumns.ts`). Her trunk turns as one cylinder
//! (`torso.rs`); an arm or a leg is not a patch of that cylinder but a column of its own beside or
//! below it. Each limb has its own axis (the middle of its drawing at each height) and its own
//! roundness about it; its axis goes round her body's as she turns, the near shoulder and hip
//! coming toward you and showing a little larger, the far ones going away, and about its own axis
//! the limb turns as her body does: what is drawn on its front slides across it, its outline staying
//! a column's. A leg stands on its foot: its axis goes round by all of this at her hips and by none
//! of it at the ground, so her feet stay where they stand and turn there.
//!
//! What can be read only from her drawing (each row's middle and width, the hem a leg comes out
//! from under) is read once at load (`Art`); a layer's vertices are bound to it when she is built.

use crate::package::{Layer, Playback, TorsoProfile};
use crate::pitch::Rotation;
use crate::split::Art;

/// `LIMB_DEPTH`: a limb stands this far out from its axis at its middle, for its half-width.
const LIMB_DEPTH: f64 = 0.9;
/// `EDGE_EASE`: what is drawn on a limb slides most at its middle and not at all at its edges.
const EDGE_EASE: i32 = 3;
/// `TOE_REACH`, `TOE_HEIGHT`: a shoe's toe reaches this many of its half-widths out in front, over
/// this many of its widths up from its sole.
const TOE_REACH: f64 = 0.9;
const TOE_HEIGHT: f64 = 1.0;
/// `LEG_TOP`: a leg's top goes with the trunk's cylinder down to the first share of the way to the
/// ground, and is its own column from the second down (no sooner than the third, by a hem).
const LEG_TOP: [f64; 3] = [0.04, 0.36, 0.1];
/// `FIGURE_LEG_ROWS`, `FIGURE_LIMB_COLS`, `FIGURE_SHOE_ROWS`, `FIGURE_RIDER_CELLS`: a limb's mesh.
pub(crate) const LEG_ROWS: usize = 40;
pub(crate) const LIMB_COLS: usize = 10;
pub(crate) const SHOE_ROWS: usize = 16;
pub(crate) const RIDER_CELLS: usize = 12;
/// `ROWS`: its width is read in this many rows down its drawing.
const ROWS: usize = 48;
/// `START_WIDTH`: its own drawing starts at the first row at least this share as wide as its widest.
const START_WIDTH: f64 = 0.35;
/// `DRAWN_ALPHA`: a pixel at least this opaque is the limb's drawing.
const DRAWN_ALPHA: u8 = 48;
/// `HEM_COVER`: a leg is under her trunk's garments down to the first row less than this covered.
const HEM_COVER: f64 = 0.85;
/// `JOINED`: two legs are joined where the gap between them is no more than this of one's width.
const JOINED: f64 = 0.03;
/// `SAME_DRAWING`: a trouser leg's drawing is its seat's where they differ by no more than the
/// first over the second share of what is covered of its top (third) rows.
const SAME_DRAWING: (i32, f64, usize) = (4, 0.7, 3);

/// What her drawing says of one limb, read at load.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Limb {
    /// Each row's middle and half-width down its box, smoothed.
    middle: Vec<f64>,
    half: Vec<f64>,
    widest: f64,
    /// An arm drawn behind her top's clothing (`drawnBehind`).
    whole: bool,
    /// The hem a leg hands its top over by (`pairHem`), canvas y.
    hem: Option<f64>,
}

/// `bindFigureColumn`: per vertex of a limb.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Column {
    axis: Vec<f64>,
    depth: Vec<f64>,
    round: Vec<f64>,
    pub(crate) whole: bool,
    pub(crate) middle_x: f64,
    /// A leg: each vertex's share of the trunk's cylinder in place of its column.
    pub(crate) trunk: Option<Vec<f64>>,
    /// A shoe: how far out in front of its ankle each vertex is.
    reach: Option<Vec<f64>>,
}

fn is_limb(role: &str) -> bool {
    matches!(role, "legwear" | "footwear" | "handwear")
}

/// The run of a pixel row that carries on the run kept (the widest, where none does).
fn run(art: &Art, py: usize, kept: Option<(usize, usize)>) -> Option<(usize, usize)> {
    let (mut best, mut most, mut from) = (None, 0usize, None);
    for px in 0..=art.width {
        let drawn = px < art.width && art.pixels[(py * art.width + px) * 4 + 3] >= DRAWN_ALPHA;
        match (drawn, from) {
            (true, None) => from = Some(px),
            (false, Some(start)) => {
                // (Its overlap with the run kept counts before its width.)
                let shared = kept.map_or(0, |(a, b)| px.min(b).saturating_sub(start.max(a)));
                let worth = shared * art.width + (px - start);
                if worth > most {
                    most = worth;
                    best = Some((start, px));
                }
                from = None;
            }
            _ => {}
        }
    }
    best
}

impl Limb {
    /// Reads a limb's column off its drawing: in each row its middle and half-width (`art`: its
    /// pixels over its box; none, its box).
    pub(crate) fn read(layer: &Layer, art: Option<&Art>) -> Limb {
        let (bx, bw) = (layer.x as f64, layer.w as f64);
        let mut left = vec![f64::INFINITY; ROWS];
        let mut right = vec![f64::NEG_INFINITY; ROWS];
        if let Some(art) = art.filter(|a| a.width > 0 && a.height > 0) {
            // Followed down from the first row the limb itself is in, and up from there.
            let widths: Vec<usize> = (0..art.height).map(|py| run(art, py, None).map_or(0, |(a, b)| b - a)).collect();
            let widest = widths.iter().copied().max().unwrap_or(0) as f64;
            let mut start = 0;
            while start < art.height - 1 && (widths[start] as f64) < widest * START_WIDTH {
                start += 1;
            }
            let mut keep = |py: usize, (first, last): (usize, usize)| {
                let row = (ROWS - 1).min(((py as f64 / art.height as f64) * ROWS as f64).floor() as usize);
                left[row] = left[row].min(bx + first as f64 / art.width as f64 * bw);
                right[row] = right[row].max(bx + last as f64 / art.width as f64 * bw);
            };
            let mut kept = None;
            for py in start..art.height {
                if let Some(found) = run(art, py, kept) {
                    kept = Some(found);
                    keep(py, found);
                }
            }
            let mut kept = None;
            for py in (0..=start).rev() {
                if let Some(found) = run(art, py, kept) {
                    kept = Some(found);
                    if py != start {
                        keep(py, found);
                    }
                }
            }
        }
        // A row with nothing drawn takes its neighbours'; a layer that cannot be read, its box.
        for row in 1..ROWS {
            if left[row] > right[row] {
                (left[row], right[row]) = (left[row - 1], right[row - 1]);
            }
        }
        for row in (0..ROWS - 1).rev() {
            if left[row] > right[row] {
                (left[row], right[row]) = (left[row + 1], right[row + 1]);
            }
        }
        if left[0] > right[0] {
            left.fill(bx);
            right.fill(bx + bw);
        }
        let (mut middle, mut half) = (vec![0.0; ROWS], vec![0.0; ROWS]);
        for row in 0..ROWS {
            // (Over its neighbours, so a ribbon or a cuff does not kink the axis.)
            let near = row.saturating_sub(2)..=(row + 2).min(ROWS - 1);
            let n = near.clone().count() as f64;
            let (l, r): (f64, f64) = near.fold((0.0, 0.0), |(l, r), k| (l + left[k], r + right[k]));
            middle[row] = (l + r) / (2.0 * n);
            half[row] = ((r - l) / (2.0 * n)).max(1.0);
        }
        let widest = half.iter().copied().fold(0.0, f64::max);
        Limb { middle, half, widest, whole: false, hem: None }
    }
}

/// What `legHem` finds: the hem a leg comes out from under, whether just below it the leg is not
/// clear of the other, or that it is a trouser leg under its own seat.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Hem {
    At { y: f64, joined: bool },
    Seat,
}

/// `legHem`: down to it the garments of her trunk drawn in front of the leg cover it, read down
/// the leg's own drawing row by row; none for a leg whose top shows.
fn leg_hem(leg: usize, layers: &[Layer], art: &dyn Fn(usize) -> Option<Art>) -> Option<Hem> {
    let l = &layers[leg];
    let own = art(leg).filter(|a| a.width > 0 && a.height > 0)?;
    if !(l.w > 1.0 && l.h > 1.0) {
        return None;
    }
    let over: Vec<(&Layer, Art)> = layers
        .iter()
        .enumerate()
        .filter(|(_, o)| (o.role == "bottomwear" || o.role == "topwear") && !crate::shoulder::lining(&o.name) && o.w > 1.0 && o.h > 1.0 && o.z > l.z)
        .filter_map(|(i, o)| Some((o, art(i).filter(|a| a.width > 0 && a.height > 0)?)))
        .collect();
    if over.is_empty() {
        return None;
    }
    let (mut hem_row, mut same, mut covered, mut rows_read) = (None, 0usize, 0usize, 0usize);
    for row in 0..ROWS {
        let py = (own.height - 1).min((((row as f64 + 0.5) / ROWS as f64) * own.height as f64).floor() as usize);
        let y = l.y as f64 + (py as f64 + 0.5) / own.height as f64 * l.h as f64;
        let (mut drawn, mut under, mut alike) = (0usize, 0usize, 0usize);
        for px in 0..own.width {
            let at = (py * own.width + px) * 4;
            if own.pixels[at + 3] < DRAWN_ALPHA {
                continue;
            }
            drawn += 1;
            let x = l.x as f64 + (px as f64 + 0.5) / own.width as f64 * l.w as f64;
            // (Whichever of them is nearest the leg's own pixel there.)
            let mut differs = i32::MAX;
            for (layer, pixels) in &over {
                let qx = (((x - layer.x as f64) / layer.w as f64) * pixels.width as f64).floor();
                let qy = (((y - layer.y as f64) / layer.h as f64) * pixels.height as f64).floor();
                if qx < 0.0 || qy < 0.0 || qx >= pixels.width as f64 || qy >= pixels.height as f64 {
                    continue;
                }
                let q = (qy as usize * pixels.width + qx as usize) * 4;
                let cloth = &pixels.pixels;
                if cloth[q + 3] < DRAWN_ALPHA {
                    continue;
                }
                let d = (0..3).map(|c| (cloth[q + c] as i32 - own.pixels[at + c] as i32).abs()).max().unwrap_or(0);
                differs = differs.min(d);
            }
            if differs == i32::MAX {
                continue;
            }
            under += 1;
            if differs <= SAME_DRAWING.0 {
                alike += 1;
            }
        }
        if drawn == 0 {
            continue;
        }
        if (under as f64) < drawn as f64 * HEM_COVER {
            break;
        }
        hem_row = Some(row);
        if rows_read < SAME_DRAWING.2 {
            rows_read += 1;
            covered += under;
            same += alike;
        }
    }
    let hem_row = hem_row?;
    if same as f64 >= covered as f64 * SAME_DRAWING.1 {
        return Some(Hem::Seat);
    }
    // Whether what shows below the hem stands clear of the other leg there.
    let extent = |layer: &Layer, pixels: &Art, y: f64| -> Option<(f64, f64)> {
        let py = ((y - layer.y as f64) / layer.h as f64 * pixels.height as f64).floor();
        if py < 0.0 || py >= pixels.height as f64 {
            return None;
        }
        let py = py as usize;
        let drawn: Vec<usize> = (0..pixels.width).filter(|px| pixels.pixels[(py * pixels.width + px) * 4 + 3] >= DRAWN_ALPHA).collect();
        let (first, last) = (*drawn.first()?, *drawn.last()? + 1);
        Some((layer.x as f64 + first as f64 / pixels.width as f64 * layer.w as f64, layer.x as f64 + last as f64 / pixels.width as f64 * layer.w as f64))
    };
    let others: Vec<(&Layer, Option<Art>)> = layers
        .iter()
        .enumerate()
        .filter(|(i, o)| o.role == "legwear" && *i != leg && o.name != l.name && !crate::shoulder::lining(&o.name) && o.w > 1.0 && o.h > 1.0)
        .map(|(i, o)| (o, art(i)))
        .collect();
    let mut joined = false;
    for row in hem_row + 1..=(ROWS - 1).min(hem_row + 2) {
        let y = l.y as f64 + (row as f64 + 0.5) / ROWS as f64 * l.h as f64;
        let Some(mine) = extent(l, &own, y) else { continue };
        for (layer, pixels) in &others {
            let its = pixels.as_ref().filter(|p| p.width > 0 && p.height > 0).and_then(|p| extent(layer, p, y));
            if its.is_some_and(|its| (its.0 - mine.1).max(mine.0 - its.1) <= (mine.1 - mine.0) * JOINED) {
                joined = true;
            }
        }
    }
    Some(Hem::At { y: l.y as f64 + (hem_row + 1) as f64 / ROWS as f64 * l.h as f64, joined })
}

/// `pairHem`: the hem a leg hands its top over by, settled for the pair of legs as one: trousers
/// hand over slowly, both legs, or the seam between them is sheared where one does and not the other.
fn pair_hem(leg: usize, layers: &[Layer], art: &dyn Fn(usize) -> Option<Art>, hip_y: f64, ground_y: f64) -> Option<f64> {
    let Some(Hem::At { y, joined }) = leg_hem(leg, layers, art) else { return None };
    let span = (ground_y - hip_y).max(1.0);
    let trousers = |hem: Option<Hem>, of: &Layer| match hem {
        Some(Hem::Seat) => true,
        Some(Hem::At { y, joined }) => joined && (y - of.h as f64 / LEG_ROWS as f64 - hip_y) / span < LEG_TOP[2],
        None => false,
    };
    if trousers(Some(Hem::At { y, joined }), &layers[leg]) {
        return None;
    }
    for (i, other) in layers.iter().enumerate() {
        if other.role != "legwear" || i == leg || other.name == layers[leg].name || crate::shoulder::lining(&other.name) || !(other.w > 1.0 && other.h > 1.0) {
            continue;
        }
        let its = leg_hem(i, layers, art);
        // (Joined to a leg whose top shows, which hands over slowly, this one does as it does.)
        if trousers(its, other) || (its.is_none() && joined) {
            return None;
        }
    }
    Some(y)
}

/// `drawnBehind`: whether a layer is drawn behind every layer of `role` (none: not), not counting a
/// garment's lining pieces.
fn drawn_behind(layers: &[Layer], source: &Layer, role: &str) -> bool {
    let over: Vec<&Layer> = layers.iter().filter(|l| l.role == role && !crate::shoulder::lining(&l.name)).collect();
    !over.is_empty() && over.iter().all(|l| l.z > source.z)
}

/// Reads every limb of a standing figure off her drawing (straight RGBA `width` wide), by layer.
pub(crate) fn read(playback: &Playback, width: usize, height: usize, rgba: &[u8]) -> Vec<(usize, Limb)> {
    let Some(ground_y) = playback.anchors.ground_y.map(|g| g as f64) else { return Vec::new() };
    let hip_y = playback.anchors.body_pivot.y as f64;
    let art = |i: usize| crate::split::crop(&playback.layers[i], width, height, rgba);
    let layers = &playback.layers;
    layers
        .iter()
        .enumerate()
        .filter(|(_, l)| is_limb(&l.role) && !l.head())
        .map(|(i, l)| {
            let mut limb = Limb::read(l, art(i).as_ref());
            limb.whole = l.role == "handwear" && drawn_behind(layers, l, "topwear");
            limb.hem = if l.role == "legwear" { pair_hem(i, layers, &art, hip_y, ground_y) } else { None };
            (i, limb)
        })
        .collect()
}

impl Limb {
    /// The hem a leg hands its top over by, as `pairHem` would have found it.
    #[cfg(test)]
    pub(crate) fn hemmed(self, hem: Option<f64>) -> Limb {
        Limb { hem, ..self }
    }

    #[cfg(test)]
    pub(crate) fn behind(self) -> Limb {
        Limb { whole: true, ..self }
    }
}

impl Column {
    /// `bindFigureColumn`: the limb drawn as `layer` at its vertices `rest`; `ground` its hips' and
    /// ground's heights for a leg or a shoe.
    pub(crate) fn bind(layer: &Layer, limb: &Limb, rest: &[[f32; 2]], ground: Option<(f64, f64)>) -> Option<Column> {
        let (top, height) = (layer.y as f64, layer.h as f64);
        if rest.is_empty() || height.is_nan() || height <= 1.0 || layer.w.is_nan() || layer.w <= 1.0 {
            return None;
        }
        let arm = layer.role == "handwear";
        let shoe = layer.role == "footwear";
        let ground = if arm { None } else { ground };
        let span = ground.map_or(1.0, |(hip, g)| (g - hip).max(1.0));
        // (Done a row of its mesh above the hem.)
        let own = match (ground, limb.hem) {
            (Some((hip, _)), Some(hem)) => ((hem - height / LEG_ROWS as f64 - hip) / span).clamp(LEG_TOP[2], LEG_TOP[1]).max(LEG_TOP[2]),
            _ => LEG_TOP[1],
        };
        let mut out = Column {
            axis: Vec::with_capacity(rest.len()),
            depth: Vec::with_capacity(rest.len()),
            round: Vec::with_capacity(rest.len()),
            whole: arm && limb.whole,
            middle_x: layer.x as f64 + layer.w as f64 / 2.0,
            trunk: (ground.is_some() && !shoe).then(Vec::new),
            reach: shoe.then(Vec::new),
        };
        for p in rest {
            let (x, y) = (p[0] as f64, p[1] as f64);
            // Between the rows' middles, so the axis runs smoothly down the limb.
            let at = (((y - top) / height) * ROWS as f64 - 0.5).clamp(0.0, (ROWS - 1) as f64);
            let row = (ROWS - 2).min(at.floor() as usize);
            let t = at - row as f64;
            let mid = limb.middle[row] + (limb.middle[row + 1] - limb.middle[row]) * t;
            let radius = limb.half[row] + (limb.half[row + 1] - limb.half[row]) * t;
            let across = ((x - mid) / radius).clamp(-1.0, 1.0);
            out.axis.push(mid);
            out.depth.push((1.0 - across * across).sqrt().powi(EDGE_EASE) * radius * LIMB_DEPTH);
            out.round.push(ground.map_or(1.0, |(_, g)| ((g - y) / span).clamp(0.0, 1.0)));
            if let Some(reach) = &mut out.reach {
                let band = height.min(limb.widest * 2.0 * TOE_HEIGHT);
                let down = ((y - (top + height - band)) / band).clamp(0.0, 1.0);
                reach.push(down * down * (3.0 - 2.0 * down) * limb.widest * TOE_REACH);
            }
            if let (Some(trunk), Some((hip, _))) = (&mut out.trunk, ground) {
                let below = (((y - hip) / span - LEG_TOP[0]) / (own - LEG_TOP[0])).clamp(0.0, 1.0);
                trunk.push(1.0 - below * below * (3.0 - 2.0 * below));
            }
        }
        Some(out)
    }

    /// `figureColumnOffsetX`: how far the turn moves a vertex of it across, drawn at `rest_x`: its
    /// axis going round her body's, what is drawn on it sliding across it, and all of it a little
    /// wider or narrower for being nearer or further.
    pub(crate) fn offset_x(&self, rest_x: f64, vertex: usize, profile: &TorsoProfile, rotation: &Rotation, blend: f64) -> f64 {
        let Some(&axis) = self.axis.get(vertex) else { return 0.0 };
        let out = (axis - profile.center_x) * self.round[vertex];
        let depth = self.depth[vertex] + self.reach.as_ref().map_or(0.0, |r| r[vertex]);
        crate::torso::turned_offset_x(out, depth, profile, rotation, blend) + (rest_x - axis) * (crate::torso::turned_scale(out, profile, rotation) - 1.0) * blend
    }

    /// A leg's vertex's share of the trunk's cylinder.
    pub(crate) fn trunk_share(&self, vertex: usize) -> f64 {
        self.trunk.as_ref().and_then(|t| t.get(vertex)).copied().unwrap_or(0.0)
    }
}
