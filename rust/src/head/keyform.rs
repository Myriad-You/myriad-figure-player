//! Her head's turn as drawn, not computed (`RigTurnKeyforms`, upstream `turnKeyforms.ts`): as a
//! Live2D rigger keys a warp deformer at AngleX ±30, each part of her head has its shape at the
//! full turn either way, as a lattice over its bounds; a turn in between mixes rest and key
//! linearly, and nod keys, where drawn, add.

use std::collections::HashMap;

use serde_json::Value;

use crate::package::{Lattice, Layer, TurnKey};

/// `turnKeyformFamily`: every drawing of one eye turns with that eye's key.
fn family(layer: &Layer) -> Option<String> {
    let role = layer.role.as_str();
    let side = layer.side.as_deref().filter(|s| !s.is_empty());
    if role == "neck" || role == "neckwear" {
        return Some(role.into());
    }
    if !layer.head() {
        return None;
    }
    if ["back-hair", "front-hair", "headwear", "ears", "earwear"].contains(&role) || role == "nose" {
        return Some(role.into());
    }
    if role == "eyebrow" {
        return Some(side.map_or("face".into(), |s| format!("brow:{s}")));
    }
    if let Some(side) = side
        && ["eye", "iris", "irides", "lovestruck-heart"].iter().any(|k| role.contains(k))
    {
        return Some(format!("eye:{side}"));
    }
    if role.contains("mouth") || role.contains("drool") {
        return Some("mouth".into());
    }
    Some("face".into())
}

/// `turnKeyFor`: a lock of front hair cut into its own layer turns by its own key where one was
/// measured; an iris by its own inside the white; a mouth, nose or brow without one with the face;
/// one keyed across but not nodding borrows the face's nod, without its colour; a piece that follows
/// its own key (§5.14.5) takes it where one was measured.
/// A piece that follows what it is worn on (`mount`) takes none: its role's were fitted on other
/// pieces.
pub(crate) fn key(keyforms: &HashMap<String, TurnKey>, layer: &Layer) -> Option<TurnKey> {
    let family = family(layer)?;
    if crate::mount::of(layer).is_some() {
        return None;
    }
    let key = measured(keyforms, layer, &family);
    if !["mouth", "nose", "brow:L", "brow:R"].contains(&family.as_str()) {
        let face = keyforms.get("face");
        return key.map(|key| if family == "face" && face.is_some_and(|face| std::ptr::eq(face, key)) { evened_face(key) } else { key.clone() });
    }
    let face = keyforms.get("face");
    let Some(key) = key else { return face.map(evened_face) };
    match face.and_then(|f| f.up.as_ref().zip(f.down.as_ref())) {
        Some((up, down)) if key.up.is_none() || key.down.is_none() => {
            let plain = |lattice: &Lattice| Some(Lattice { multiply: None, ..evened(lattice) });
            Some(TurnKey { up: plain(up), down: plain(down), ..key.clone() })
        }
        _ => Some(key.clone()),
    }
}

/// How far the face's key is evened, as a share of its box: the standard deviation of the average it is taken by.
const FACE_EVENING: f64 = 0.08;
/// Where down its box the face's key begins to be evened, and from where it is wholly so: her jaw, not her temples.
const EVENED_FROM: f64 = 0.5;
const EVENED_BY: f64 = 0.8;
/// Where her cheek by the near ear keeps to the drawing: from its edge, as shares of the box's width, whole to the
/// first and gone by the second; and down the box the same.
const CHEEK_ACROSS: [f64; 2] = [0.25, 0.5];
const CHEEK_DOWN: [f64; 2] = [0.7, 0.9];

/// `evenedFace`: the face's key, evened. It is fitted along the drawn line of her jaw, and the fit
/// leaves small bumps there from one lattice point to the next, which draw her chin flat or with a
/// corner either side. The skin has no feature of its own to keep in place, so its key can be averaged
/// over its neighbours; above the jaw it is left as fitted, where it meets her ears. A mouth, nose or
/// brow that takes the face's key takes it evened too, and stays on the skin. Turned, the average draws
/// her cheek in from the near ear, the left one of the canvas at a full turn right, and what is behind
/// shows between the two: there it is kept out where it was fitted.
fn evened_face(face: &TurnKey) -> TurnKey {
    TurnKey { plus: cheek_kept(&face.plus, 1.0), minus: cheek_kept(&face.minus, -1.0), up: face.up.as_ref().map(evened), down: face.down.as_ref().map(evened) }
}

/// Eased from 0 at `from` to 1 at `by`.
fn eased(at: f64, [from, by]: [f64; 2]) -> f64 {
    let t = ((at - from) / (by - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// `cheekKept`: a turn's lattice evened, but no further into her face by the near ear than as fitted; `side` 1 has that
/// ear on the left of the canvas, −1 on the right.
pub(crate) fn cheek_kept(lattice: &Lattice, side: f64) -> Lattice {
    let (grid, last) = (lattice.grid, (lattice.grid - 1) as f64);
    let mut out = evened(lattice);
    for (n, (v, was)) in out.back.iter_mut().zip(&lattice.back).enumerate().step_by(2) {
        // A lattice point's offset is back to rest: less of it at the left edge draws the edge further right.
        if (was - *v) * side <= 0.0 {
            continue;
        }
        let across = (n / 2 % grid) as f64 / last;
        let down = (n / 2 / grid) as f64 / last;
        let share = (1.0 - eased(if side > 0.0 { across } else { 1.0 - across }, CHEEK_ACROSS)) * (1.0 - eased(down, CHEEK_DOWN));
        *v += (was - *v) * share;
    }
    out
}

/// `evenedLattice`: a lattice with its lower part averaged over its neighbours, across and then down. Past an edge the
/// offsets go on as they came to it (each the edge's twice less the one as far inside), so a key that
/// only moves or stretches the part is left as it is.
pub(crate) fn evened(lattice: &Lattice) -> Lattice {
    let grid = lattice.grid;
    let last = grid - 1;
    let deviation = FACE_EVENING * last as f64;
    let reach = (3.0 * deviation).ceil() as usize;
    let weights: Vec<f64> = (0..=2 * reach).map(|n| n as f64 - reach as f64).map(|d| (-0.5 * d * d / (deviation * deviation)).exp()).collect();
    let total: f64 = weights.iter().sum();
    let averaged = |values: &[f64], step: usize, across: usize| {
        let mut out = vec![0.0; values.len()];
        for line in 0..grid {
            for c in 0..2 {
                let at = |n: usize| values[(line * across + n * step) * 2 + c];
                for n in 0..grid {
                    let mut sum = 0.0;
                    for (k, weight) in weights.iter().enumerate() {
                        // `n + k − reach`, turned about the edge it is past.
                        let m = n + k;
                        let value = if m < reach {
                            2.0 * at(0) - at(reach - m)
                        } else if m - reach > last {
                            2.0 * at(last) - at(2 * last - (m - reach))
                        } else {
                            at(m - reach)
                        };
                        sum += weight * value;
                    }
                    out[(line * across + n * step) * 2 + c] = sum / total;
                }
            }
        }
        out
    };
    let even = averaged(&averaged(&lattice.back, 1, grid), grid, 1);
    let back = lattice.back.iter().zip(&even).enumerate().map(|(n, (v, even))| {
        v + (even - v) * eased((n / 2 / grid) as f64 / last as f64, [EVENED_FROM, EVENED_BY])
    });
    Lattice { back: back.collect(), ..lattice.clone() }
}

/// `measuredKey`: the key measured on the layer or its family, before what a feature borrows from the face.
fn measured<'a>(keyforms: &'a HashMap<String, TurnKey>, layer: &Layer, family: &str) -> Option<&'a TurnKey> {
    // A lock, an iris, or a piece that follows its own key (format §5.14.5) has a key of its own;
    // else its family's.
    let lock = layer.name.strip_prefix("front-hair-").filter(|digits| family == "front-hair" && !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()));
    let iris = family.strip_prefix("eye:").filter(|_| ["iris", "irides", "lovestruck-heart"].iter().any(|k| layer.role.contains(k)));
    let own = match (lock, iris) {
        (Some(digits), _) => Some(format!("front-hair:{digits}")),
        (None, Some(side)) => Some(format!("iris:{side}")),
        _ => layer.own_key.clone(),
    };
    own.and_then(|own| keyforms.get(&own)).or_else(|| keyforms.get(family))
}

/// `composesCorners`: whether a layer's corner keys are composed (`turned_nod`) rather than added:
/// a small part's, told by its family, where its nod was measured on it. The parts her head is made of are keyed over
/// their whole outline, where their nod key bends most: read where the turn has taken a point it is
/// read off the line it was fitted to, and the jaw buckles. One that nods with the face goes as the
/// face does, or it slides over the skin.
fn composes_corners(keyforms: &HashMap<String, TurnKey>, layer: &Layer) -> bool {
    family(layer).is_some_and(|family| {
        !["face", "front-hair", "back-hair", "ears", "neck", "neckwear"].contains(&family.as_str())
            && measured(keyforms, layer, &family).is_some_and(|key| key.up.is_some() && key.down.is_some())
    })
}

/// `RigTurnKeyforms.bind`: a layer's key bound to `rest`. An earring's or headwear's key is
/// fitted on the pieces of that kind the decomposition had; one lying mostly outside its box is
/// another piece, which the key would fling off her head, so it takes none (`holds`).
pub(crate) fn bind_part(keyforms: &HashMap<String, TurnKey>, layer: &Layer, rest: &[[f32; 2]]) -> Option<Bound> {
    bind_fitted(keyforms, layer, rest, rest)
}

/// `bind_part`, a mouth's move and stretch fitted on `fitted`: its own points, or a larger drawing's it is one part of.
pub(crate) fn bind_fitted(keyforms: &HashMap<String, TurnKey>, layer: &Layer, rest: &[[f32; 2]], fitted: &[[f32; 2]]) -> Option<Bound> {
    let key = key(keyforms, layer)?;
    let family = family(layer);
    if family.as_deref().is_some_and(|f| f == "earwear" || f == "headwear") && !holds(&key, rest) {
        return None;
    }
    let composed = composes_corners(keyforms, layer);
    Some(if family.as_deref() == Some("mouth") { unsheared(bind_with(&key, fitted, composed), fitted, rest) } else { bind_with(&key, rest, composed) })
}

/// `turnedNod`: a small part's corner key composed rather than summed: each rest point turned (less the key's
/// whole move, so a small part's nod is read on the part), then nodded as the nod key moves the
/// place it was turned to. Summed, a turn and a nod that each narrow a part along one line take
/// its width away twice over, and it folds.
fn turned_nod(rest: &[[f32; 2]], turn: &[[f32; 2]], lattice: &Lattice, nod: &Lattice) -> Vec<[f32; 2]> {
    let count = (lattice.back.len() / 2) as f64;
    let (mx, my) = lattice.back.chunks(2).fold((0.0, 0.0), |(x, y), b| (x - b[0], y - b[1]));
    let (mx, my) = (mx / count, my / count);
    let turned: Vec<[f32; 2]> = rest.iter().zip(turn).map(|(r, t)| [(r[0] as f64 + t[0] as f64 - mx) as f32, (r[1] as f64 + t[1] as f64 - my) as f32]).collect();
    invert(nod, &turned).into_iter().zip(turn).map(|(n, t)| [(n[0] as f64 + t[0] as f64) as f32, (n[1] as f64 + t[1] as f64) as f32]).collect()
}

/// `unsheared`: a mouth's key as a move and a stretch along each axis only (at most a quarter
/// either way), fitted over its own points. Fitted on the mouth the turned drawings drew, often
/// another shape than the one shown, the full key came out sheared into a hard parallelogram. `at` are the points given
/// that fit.
fn unsheared(bound: Bound, rest: &[[f32; 2]], at: &[[f32; 2]]) -> Bound {
    let n = rest.len() as f64;
    let centre = [0, 1].map(|axis| rest.iter().map(|q| q[axis] as f64 / n).sum::<f64>());
    let fit = |offsets: &Vec<[f32; 2]>| -> Vec<[f32; 2]> {
        let mut out = vec![[0f32; 2]; at.len()];
        for axis in 0..2 {
            let mean = offsets.iter().take(rest.len()).map(|o| o[axis] as f64 / n).sum::<f64>();
            let (mut covariance, mut variance) = (0.0, 0.0);
            for (q, o) in rest.iter().zip(offsets) {
                let d = q[axis] as f64 - centre[axis];
                covariance += d * (o[axis] as f64 - mean);
                variance += d * d;
            }
            // A mouth drawn as a line has no height to stretch.
            let scale = if variance / n < 1.0 { 0.0 } else { (covariance / variance).clamp(-0.25, 0.25) };
            for (o, p) in out.iter_mut().zip(at) {
                o[axis] = (mean + scale * (p[axis] as f64 - centre[axis])) as f32;
            }
        }
        out
    };
    Bound {
        plus: fit(&bound.plus),
        minus: fit(&bound.minus),
        up: bound.up.as_ref().map(fit),
        down: bound.down.as_ref().map(fit),
        corners: bound.corners.as_ref().map(|c| [fit(&c[0]), fit(&c[1]), fit(&c[2]), fit(&c[3])]),
        multiply: bound.multiply,
    }
}

/// `holds`: at least half of `rest` within the key's box at the full turn either way.
fn holds(key: &TurnKey, rest: &[[f32; 2]]) -> bool {
    let within = |b: &[f64; 4], x: f64, y: f64| x >= b[0] && x <= b[2] && y >= b[1] && y <= b[3];
    let inside = rest.iter().filter(|q| {
        let (x, y) = (q[0] as f64, q[1] as f64);
        within(&key.plus.bounds, x, y) || within(&key.minus.bounds, x, y)
    });
    rest.is_empty() || inside.count() as f64 >= rest.len() as f64 * 0.5
}

/// Each vertex's offset at each full key (`RigTurnKeyforms.Bound`).
#[derive(Debug, Clone)]
pub(crate) struct Bound {
    plus: Vec<[f32; 2]>,
    minus: Vec<[f32; 2]>,
    pub(crate) up: Option<Vec<[f32; 2]>>,
    down: Option<Vec<[f32; 2]>>,
    multiply: Option<Multiply>,
    /// At the full turn and the full nod together, composed: plus-up, plus-down, minus-up,
    /// minus-down (`Corners`), or the two added (`composes_corners`); none without a nod key.
    corners: Option<[Vec<[f32; 2]>; 4]>,
}

/// Which way each of `Bound::keys` turns her head: 1 toward the image's right, −1 its left, 0 a nod alone.
pub(crate) const TURNS: [i8; 8] = [1, -1, 0, 0, 1, 1, -1, -1];

impl Bound {
    /// Its offsets at each key it has: turned either way, nodding up and down, and at the four corners.
    pub(crate) fn keys(&self) -> [Option<&[[f32; 2]]>; 8] {
        let corner = |k: usize| self.corners.as_ref().map(|c| &c[k][..]);
        [Some(&self.plus), Some(&self.minus), self.up.as_deref(), self.down.as_deref(), corner(0), corner(1), corner(2), corner(3)]
    }

    pub(crate) fn keys_mut(&mut self) -> [Option<&mut [[f32; 2]]>; 8] {
        let [a, b, c, d] = match &mut self.corners {
            Some([a, b, c, d]) => [Some(&mut a[..]), Some(&mut b[..]), Some(&mut c[..]), Some(&mut d[..])],
            None => [None, None, None, None],
        };
        [Some(&mut self.plus), Some(&mut self.minus), self.up.as_deref_mut(), self.down.as_deref_mut(), a, b, c, d]
    }

    /// Each vertex's offset at the full turn either way taken from `other`'s but `own` of it (`sewnToTorso`).
    pub(crate) fn sew(&mut self, other: &Bound, own: &[f64]) {
        for (to, from) in [(&mut self.plus, &other.plus), (&mut self.minus, &other.minus)] {
            for ((to, from), w) in to.iter_mut().zip(from).zip(own) {
                *to = [0, 1].map(|k| (from[k] as f64 + (to[k] as f64 - from[k] as f64) * w) as f32);
            }
        }
    }
}

#[derive(Debug, Clone)]
struct Multiply {
    plus: [f32; 3],
    minus: [f32; 3],
    up: Option<[f32; 3]>,
    down: Option<[f32; 3]>,
}

/// `bindTurnKey`: where in each turned drawing each rest point went, the corners composed.
pub(crate) fn bind(key: &TurnKey, rest: &[[f32; 2]]) -> Bound {
    bind_with(key, rest, true)
}

/// `bind`, its corners composed (`turned_nod`), or its turn and nod added.
fn bind_with(key: &TurnKey, rest: &[[f32; 2]], composed: bool) -> Bound {
    let nod = key.up.as_ref().zip(key.down.as_ref());
    let tinted = truthy(&key.plus.multiply) || truthy(&key.minus.multiply) || nod.is_some_and(|(u, d)| truthy(&u.multiply) || truthy(&d.multiply));
    let (plus, minus) = (invert(&key.plus, rest), invert(&key.minus, rest));
    let (up, down) = (nod.map(|(u, _)| invert(u, rest)), nod.map(|(_, d)| invert(d, rest)));
    let added = |turn: &[[f32; 2]], nod: &[[f32; 2]]| -> Vec<[f32; 2]> { turn.iter().zip(nod).map(|(t, n)| [0, 1].map(|k| (t[k] as f64 + n[k] as f64) as f32)).collect() };
    let corners = if composed {
        nod.map(|(up, down)| {
            [
                turned_nod(rest, &plus, &key.plus, up),
                turned_nod(rest, &plus, &key.plus, down),
                turned_nod(rest, &minus, &key.minus, up),
                turned_nod(rest, &minus, &key.minus, down),
            ]
        })
    } else {
        up.as_ref().zip(down.as_ref()).map(|(up, down)| [added(&plus, up), added(&plus, down), added(&minus, up), added(&minus, down)])
    };
    Bound {
        corners,
        plus,
        minus,
        up,
        down,
        multiply: tinted.then(|| Multiply {
            plus: multiply_of(&key.plus),
            minus: multiply_of(&key.minus),
            up: nod.map(|(u, _)| multiply_of(u)),
            down: nod.map(|(_, d)| multiply_of(d)),
        }),
    }
}

/// JavaScript truthiness of a JSON value.
fn truthy(v: &Option<Value>) -> bool {
    match v {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().is_some_and(|n| n != 0.0),
        Some(Value::String(s)) => !s.is_empty(),
        Some(Value::Array(_) | Value::Object(_)) => true,
    }
}

/// `multiplyOf`: a key's multiply colour, white without one; each channel held to 0.5…1.5.
fn multiply_of(l: &Lattice) -> [f32; 3] {
    std::array::from_fn(|i| {
        if !truthy(&l.multiply) {
            return 1.0;
        }
        let v = match &l.multiply {
            Some(Value::Array(a)) => a.get(i),
            Some(Value::Object(o)) => o.get(&i.to_string()),
            _ => None,
        };
        match v.and_then(Value::as_f64) {
            Some(n) if n.is_finite() => n.clamp(0.5, 1.5) as f32,
            _ => 1.0,
        }
    })
}

/// For each rest point q, the turned point t with t + back(t) = q, as t − q.
fn invert(l: &Lattice, rest: &[[f32; 2]]) -> Vec<[f32; 2]> {
    let mut cells: Option<Cells> = None;
    rest.iter()
        .map(|q| {
            let (qx, qy) = (q[0] as f64, q[1] as f64);
            let (mut tx, mut ty) = (qx, qy);
            let mut settled = false;
            for _ in 0..30 {
                let at = sample(l, tx, ty);
                let (nx, ny) = (qx - at[0] as f64, qy - at[1] as f64);
                let moved = (nx - tx).abs() + (ny - ty).abs();
                (tx, ty) = (nx, ny);
                if moved < 0.01 {
                    settled = true;
                    break;
                }
            }
            // Where a part is squeezed hard the steps swing back and forth for ever: solved on the
            // lattice itself.
            if !settled && let Some([x, y]) = cells.get_or_insert_with(|| Cells::of(l)).root(qx, qy) {
                (tx, ty) = (x as f32 as f64, y as f32 as f64);
            }
            [(tx - qx) as f32, (ty - qy) as f32]
        })
        .collect()
}

/// The bilinear backward offset at (x, y), held to the lattice.
/// `LatticeCells`: the lattice as cells, each with where its corners land at rest (t + back(t)),
/// ringed by cells reaching far beyond the box that carry its edge's offsets outward, as
/// `sample` holds them past it. Within a cell t + back(t) is bilinear.
struct Cells {
    xs: Vec<f64>,
    ys: Vec<f64>,
    landed: Vec<[f64; 2]>,
    bounds: Vec<[f64; 4]>,
}

impl Cells {
    const FAR: f64 = 1e5;

    fn of(l: &Lattice) -> Cells {
        let [x0, y0, x1, y1] = l.bounds;
        let (grid, side) = (l.grid, l.grid + 2);
        let (mut xs, mut ys) = (vec![0.0; side], vec![0.0; side]);
        for k in 0..grid {
            xs[k + 1] = x0 + (x1 - x0) * k as f64 / (grid - 1) as f64;
            ys[k + 1] = y0 + (y1 - y0) * k as f64 / (grid - 1) as f64;
        }
        (xs[0], ys[0], xs[side - 1], ys[side - 1]) = (x0 - Self::FAR, y0 - Self::FAR, x1 + Self::FAR, y1 + Self::FAR);
        let mut landed = vec![[0.0; 2]; side * side];
        for j in 0..side {
            let lj = (j as i64 - 1).clamp(0, grid as i64 - 1) as usize;
            for i in 0..side {
                let li = (i as i64 - 1).clamp(0, grid as i64 - 1) as usize;
                let b = (lj * grid + li) * 2;
                landed[j * side + i] = [xs[i] + l.back[b], ys[j] + l.back[b + 1]];
            }
        }
        let mut bounds = Vec::with_capacity((side - 1) * (side - 1));
        for j in 0..side - 1 {
            for i in 0..side - 1 {
                let mut b = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
                for n in [j * side + i, j * side + i + 1, (j + 1) * side + i, (j + 1) * side + i + 1] {
                    b = [b[0].min(landed[n][0]), b[1].min(landed[n][1]), b[2].max(landed[n][0]), b[3].max(landed[n][1])];
                }
                bounds.push(b);
            }
        }
        Cells { xs, ys, landed, bounds }
    }

    /// `latticeRoot`: the turned point landing on `(qx, qy)`, solved cell by cell; where a key
    /// folds and several do, the one nearest the rest point.
    fn root(&self, qx: f64, qy: f64) -> Option<[f64; 2]> {
        let side = self.xs.len();
        let (mut best, mut found) = (f64::INFINITY, None);
        for j in 0..side - 1 {
            for i in 0..side - 1 {
                let b = self.bounds[j * (side - 1) + i];
                let slack = 1e-6 * (1.0 + b[2] - b[0] + b[3] - b[1]);
                if qx < b[0] - slack || qy < b[1] - slack || qx > b[2] + slack || qy > b[3] + slack {
                    continue;
                }
                let (a, r, d, c) = (self.landed[j * side + i], self.landed[j * side + i + 1], self.landed[(j + 1) * side + i], self.landed[(j + 1) * side + i + 1]);
                let (ex, ey) = (r[0] - a[0], r[1] - a[1]);
                let (fx, fy) = (d[0] - a[0], d[1] - a[1]);
                let (gx, gy) = (a[0] - r[0] + c[0] - d[0], a[1] - r[1] + c[1] - d[1]);
                let (hx, hy) = (qx - a[0], qy - a[1]);
                // h = u·e + v·f + u·v·g, crossed with the cell's sides: k2·v² + k1·v + k0 = 0.
                let (k2, k1, k0) = (gx * fy - gy * fx, ex * fy - ey * fx + hx * gy - hy * gx, hx * ey - hy * ex);
                let scale = k1.abs() + k2.abs() + k0.abs();
                if scale == 0.0 {
                    continue;
                }
                let roots: Vec<f64> = if k2.abs() <= 1e-12 * scale {
                    if k1.abs() <= 1e-12 * scale {
                        continue;
                    }
                    vec![-k0 / k1]
                } else {
                    let disc = k1 * k1 - 4.0 * k0 * k2;
                    if disc < 0.0 {
                        continue;
                    }
                    let w = disc.sqrt();
                    vec![(-k1 - w) / (2.0 * k2), (-k1 + w) / (2.0 * k2)]
                };
                for v in roots {
                    if !(-1e-9..=1.0 + 1e-9).contains(&v) {
                        continue;
                    }
                    let (sx, sy) = (ex + gx * v, ey + gy * v);
                    let along = sx * sx + sy * sy;
                    if along == 0.0 {
                        continue;
                    }
                    let u = ((hx - fx * v) * sx + (hy - fy * v) * sy) / along;
                    if !(-1e-9..=1.0 + 1e-9).contains(&u) {
                        continue;
                    }
                    let (tx, ty) = (self.xs[i] + (self.xs[i + 1] - self.xs[i]) * u, self.ys[j] + (self.ys[j + 1] - self.ys[j]) * v);
                    let away = (tx - qx).powi(2) + (ty - qy).powi(2);
                    if away < best {
                        (best, found) = (away, Some([tx, ty]));
                    }
                }
            }
        }
        found
    }
}

fn sample(l: &Lattice, x: f64, y: f64) -> [f32; 2] {
    let [x0, y0, x1, y1] = l.bounds;
    let last = (l.grid - 1) as f64;
    let gx = (((x - x0) / (x1 - x0).max(1e-6)) * last).min(last - 1e-6).max(0.0);
    let gy = (((y - y0) / (y1 - y0).max(1e-6)) * last).min(last - 1e-6).max(0.0);
    if gx.is_nan() || gy.is_nan() {
        return [f32::NAN, f32::NAN];
    }
    let (i, j) = (gx.floor() as usize, gy.floor() as usize);
    let (tx, ty) = (gx - i as f64, gy - j as f64);
    let corner = |ci: usize, cj: usize, c: usize| l.back[(cj * l.grid + ci) * 2 + c];
    std::array::from_fn(|c| {
        (corner(i, j, c) * (1.0 - tx) * (1.0 - ty) + corner(i + 1, j, c) * tx * (1.0 - ty) + corner(i, j + 1, c) * (1.0 - tx) * ty + corner(i + 1, j + 1, c) * tx * ty) as f32
    })
}

/// `turnKeyformOffset`: at `amount` of the full turn (−1…1) and `nod` of the full nod.
pub(crate) fn offset(b: &Bound, vertex: usize, amount: f64, nod: f64) -> [f64; 2] {
    let key = if amount >= 0.0 { &b.plus } else { &b.minus };
    let share = amount.abs().min(1.0);
    let Some(k) = key.get(vertex) else { return [f64::NAN, f64::NAN] };
    let mut out = [k[0] as f64 * share, k[1] as f64 * share];
    if nod != 0.0
        && let Some(n) = (if nod >= 0.0 { &b.up } else { &b.down }).as_ref().and_then(|n| n.get(vertex))
    {
        let nod_share = nod.abs().min(1.0);
        out[0] += n[0] as f64 * nod_share;
        out[1] += n[1] as f64 * nod_share;
        // Between the axes the four keys around the pose mix bilinearly, the corner composed or added.
        if let Some(corners) = &b.corners
            && share != 0.0
        {
            let corner = &corners[match (amount >= 0.0, nod >= 0.0) {
                (true, true) => 0,
                (true, false) => 1,
                (false, true) => 2,
                (false, false) => 3,
            }];
            let c = corner.get(vertex).map_or([f64::NAN; 2], |c| [c[0] as f64, c[1] as f64]);
            let both = share * nod_share;
            out[0] += (c[0] - k[0] as f64 - n[0] as f64) * both;
            out[1] += (c[1] - k[1] as f64 - n[1] as f64) * both;
        }
    }
    out
}

/// Whether a key has a colour of its own.
pub(crate) fn tints(b: &Bound) -> bool {
    b.multiply.is_some()
}

/// `turnKeyformMultiply`: rest's white, mixed toward each key by its share.
pub(crate) fn multiply(b: &Bound, amount: f64, nod: f64) -> [f32; 3] {
    let Some(m) = &b.multiply else { return [1.0; 3] };
    let key = if amount >= 0.0 { m.plus } else { m.minus };
    let share = amount.abs().min(1.0);
    let nod_key = if nod >= 0.0 { m.up } else { m.down };
    let nod_share = nod.abs().min(1.0);
    std::array::from_fn(|i| (1.0 + (key[i] as f64 - 1.0) * share + nod_key.map_or(0.0, |n| (n[i] as f64 - 1.0) * nod_share)) as f32)
}
