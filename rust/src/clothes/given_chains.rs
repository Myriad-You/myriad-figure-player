//! The chains of joints a package gives a part (`givenChains.ts`, docs/format.md §5.10 `chains`), in place of those the
//! player would work out for it: which layers take them, and how their vertices follow them. The swing itself is
//! `piece_swing`'s.

use crate::package::{Layer, Part, PartProfile};

/// A joint, in canvas pixels.
pub type Joint = [f64; 2];

/// The most chains a part has, and joints a chain (`MAX_PART_CHAINS`, `MAX_CHAIN_JOINTS`).
pub(crate) const MAX_PART_CHAINS: usize = 8;
pub(crate) const MAX_CHAIN_JOINTS: usize = 16;
/// The furthest a joint is off the canvas's corner, each way.
pub(crate) const FARTHEST_JOINT: f64 = 16_384.0;
/// What is worn is meshed for its chains with at least this many cells along its longer side (`CHAIN_CELLS`).
const CHAIN_CELLS: f64 = 16.0;
/// Across a chain's bend a vertex follows every segment about as near as the nearest: this share further off, and a
/// pixel (`BEND_REACH`).
const BEND_REACH: f64 = 0.5;
/// A chain over about three times as far off as the nearest has no say in a vertex (`FAR_SHARE`).
const FAR_SHARE: f64 = 0.1;
/// A joint is told apart from the one before it as if at least this share of its chain's length further along
/// (`LEAST_STEP`).
const LEAST_STEP: f64 = 0.02;

/// Whether a layer is a piece of a split garment (`isGarmentPiece`).
pub(crate) fn garment_piece(layer: &Layer) -> bool {
    crate::garment_mesh::ROLES.contains(&layer.role.as_str()) && layer.piece.as_deref().is_some_and(|piece| piece.contains(':'))
}

/// Whether a layer is worn or held whole, and so takes chains (`isWorn`).
fn worn(layer: &Layer) -> bool {
    crate::attach::rigid(layer) && layer.fade.as_deref().is_none_or(str::is_empty) && layer.cut.is_none()
}

/// The package's name for a layer: a pair's halves share theirs (`packageLayerOf`).
pub(crate) fn package_name(layer: &Layer) -> &str {
    layer.halved.as_ref().map_or(&layer.name, |(whole, _, _)| whole)
}

fn part_of<'a>(layer: &Layer, profile: Option<&'a PartProfile>) -> Option<&'a Part> {
    if !garment_piece(layer) && !worn(layer) {
        return None;
    }
    profile?.parts.iter().find(|p| p.layer.as_deref() == Some(package_name(layer)) && p.separate && p.chains.is_some())
}

/// The part whose chains `layer` swings by, and those of them that are its own (`givenChainsOf`): none for a layer that
/// takes none or is given none. Of a pair in one layer drawn as two halves, each takes the chains on its side of where
/// they part.
pub(crate) fn of<'a>(layer: &Layer, profile: Option<&'a PartProfile>) -> Option<(&'a Part, Vec<Vec<Joint>>)> {
    let part = part_of(layer, profile)?;
    let [x, _, w, _] = layer.rect();
    let own = |joints: &[Joint]| {
        let middle = joints.iter().map(|j| j[0]).sum::<f64>() / joints.len() as f64;
        layer.halved.is_none() || if layer.side.as_deref() == Some("L") { middle < x + w } else { middle >= x }
    };
    let chains: Vec<Vec<Joint>> = part.chains.iter().flatten().map(|chain| chain.joints.clone()).filter(|joints| own(joints)).collect();
    (!chains.is_empty()).then_some((part, chains))
}

/// The least cells each way the mesh of a worn layer given chains needs to bend by them (`chainedCells`); a pair's
/// halves each as many as the whole.
pub(crate) fn cells(layer: &Layer, profile: Option<&PartProfile>) -> Option<[usize; 2]> {
    if !worn(layer) {
        return None;
    }
    part_of(layer, profile)?;
    let [_, _, w, h] = layer.rect();
    // (The whole's width out of a half's: to a millionth of a pixel, as it was written.)
    let w = layer.halved.as_ref().map_or(w, |(_, start, end)| (w / (end - start) * 1e6).round() / 1e6);
    let cell = w.max(h).max(1.0) / CHAIN_CELLS;
    Some([w, h].map(|side| ((side / cell).ceil() as usize).max(2)))
}

/// How far along a chain each joint is, from 0 at its root to 1 at its tip, and its length: along its own line, however
/// it winds (`alongChain`). Joints drawn on one another still come one after the other.
pub(crate) fn along(joints: &[Joint]) -> (Vec<f64>, f64) {
    let steps: Vec<f64> = joints.windows(2).map(|j| ((j[1][0] - j[0][0]).powi(2) + (j[1][1] - j[0][1]).powi(2)).sqrt()).collect();
    let length: f64 = steps.iter().sum();
    let least = (LEAST_STEP * length).max(1e-3);
    let mut at = vec![0.0];
    for step in &steps {
        at.push(at[at.len() - 1] + step.max(least));
    }
    let whole = at[at.len() - 1];
    (at.iter().map(|v| v / whole).collect(), length)
}

/// How each vertex follows the joints (`ChainWeights`): each joint, numbered through the chains, and how much, for
/// vertex `v` those from `start[v]` to `start[v + 1]`.
#[derive(Debug, Clone, Default)]
pub(crate) struct Weights {
    pub start: Vec<usize>,
    pub joints: Vec<(usize, f32)>,
}

/// Each vertex goes as its nearest place on the nearest chain does (`chainWeights`): what is past a root, or beside it,
/// is held with it. Where another segment is about as near (inside a bend) or another chain (between two tails), it goes
/// partly with that too, by how near each is, so nothing parts or folds from one to the next.
pub(crate) fn weights(chains: &[Vec<Joint>], rest: &[[f32; 2]]) -> Weights {
    let mut first = Vec::with_capacity(chains.len());
    let mut total = 0;
    for joints in chains {
        first.push(total);
        total += joints.len();
    }
    let mut out = Weights { start: vec![0], joints: Vec::new() };
    let mut shares = vec![0.0f64; total];
    for p in rest {
        shares.fill(0.0);
        let reached: Vec<(f64, Vec<Near>)> = chains.iter().map(|joints| near(joints, p[0] as f64, p[1] as f64)).collect();
        let nearest = reached.iter().fold(f64::INFINITY, |least, (distance, _)| least.min(*distance));
        let says: Vec<f64> = reached.iter().map(|(distance, _)| (((nearest + 1.0) / (distance + 1.0)).powi(2) - FAR_SHARE).max(0.0)).collect();
        let said: f64 = says.iter().sum();
        for (c, (_, segments)) in reached.iter().enumerate() {
            for near in segments {
                let own = near.weight * says[c] / said;
                shares[first[c] + near.segment] += own * (1.0 - near.t);
                shares[first[c] + near.segment + 1] += own * near.t;
            }
        }
        // (A root does not swing: its share says only that the vertex is held.)
        out.joints.extend(shares.iter().enumerate().filter(|(joint, share)| **share > 0.0 && !first.contains(joint)).map(|(joint, share)| (joint, *share as f32)));
        out.start.push(out.joints.len());
    }
    out
}

struct Near {
    segment: usize,
    t: f64,
    weight: f64,
}

/// How far a point is from a chain, and the segments it is about nearest to, with how much each has of it, together 1
/// (`nearSegments`).
fn near(joints: &[Joint], x: f64, y: f64) -> (f64, Vec<Near>) {
    let reached: Vec<(f64, f64)> = joints
        .windows(2)
        .map(|j| {
            let ([x0, y0], [x1, y1]) = (j[0], j[1]);
            let (ex, ey) = (x1 - x0, y1 - y0);
            let length = ex * ex + ey * ey;
            let t = (((x - x0) * ex + (y - y0) * ey) / if length == 0.0 { 1.0 } else { length }).clamp(0.0, 1.0);
            (t, ((x - x0 - t * ex).powi(2) + (y - y0 - t * ey).powi(2)).sqrt())
        })
        .collect();
    let distance = reached.iter().fold(f64::INFINITY, |least, (_, d)| least.min(*d));
    let band = BEND_REACH * distance + 1.0;
    let mut segments: Vec<Near> = reached.iter().enumerate().map(|(segment, &(t, d))| Near { segment, t, weight: (1.0 - (d - distance) / band).max(0.0).powi(2) }).collect();
    let sum: f64 = segments.iter().map(|s| s.weight).sum();
    segments.retain(|s| s.weight > 0.0);
    for segment in &mut segments {
        segment.weight /= sum;
    }
    (distance, segments)
}
