//! How her own eyes and mouth (docs/format.md §5.15.3) take the head's turn (`ownTurn.ts`). The package's keys say where
//! an eye goes and how wide it is there: its lash and its white. What is inside is this file's alone. A far eye's iris
//! stands upright and narrows with its white, which is seen on both sides of it as it is drawn; its highlight goes along
//! and is never squeezed; the outer end of its lash is heavier.

use std::collections::HashMap;

use crate::face::is_iris_highlight;
use crate::keyform::{Bound, TURNS, bind_fitted, bind_part, offset};
use crate::own_curve::{clamp, line_at, slope_at};
use crate::own_face::{OwnCurve, OwnEye, OwnEyePart, OwnFace, OwnMouth, OwnMouthPart, OwnPart};
use crate::package::{EyeAnchor, Layer, Side, TurnKey};
use crate::shell::smooth;

type Keys = HashMap<String, TurnKey>;

/// The far iris is as high as its key has it, within this; the near one, and either nodding, holds within `NEAR` of its
/// drawn size.
const FAR_IRIS_HEIGHT: [f64; 2] = [0.85, 1.03];
/// However far its keys draw the white and the iris together, the far iris keeps this share of its width.
const LEAST_IRIS_WIDTH: f64 = 0.05;
const NEAR: [f64; 2] = [0.92, 1.06];
/// The far lash's outer end is this much thicker, coming on over the outer half, and hooks down this many lash widths.
const FAR_LASH: [f64; 2] = [0.45, 0.35];
/// Shut, it is a line already: a little heavier, and no hook.
const FAR_SHUT: [f64; 2] = [0.2, 0.0];
/// Places along a shut line its turn is fitted on.
const SHUT_PROBES: usize = 9;

/// A turn toward image right (+) takes the picture's right eye to the far side.
fn far(side: Side, turn: i8) -> bool {
    turn == if side == Side::Right { 1 } else { -1 }
}

/// `layer`'s eye white, as its key goes by.
fn white_of(layer: &Layer) -> Layer {
    Layer { role: "eyewhite".into(), name: String::new(), mount: None, own_key: None, ..layer.clone() }
}

/// An iris's (or its highlight's) key as a move and a size, the iris upright (`bindOwnIris`). The far one is no wider to
/// its white than it is drawn, or it would fill the eye and go under the hair beside it, unless its own key has it wider:
/// narrower to its height than that it would be a bar. What white is left lies either side of it as drawn. `at` are the
/// points to bind: the layer's own, or its centre alone (the gaze's).
pub(crate) fn bind_iris(keyforms: &Keys, layer: &Layer, iris: &Layer, eye: &EyeAnchor, at: &[[f32; 2]]) -> Option<Bound> {
    let side = layer.side()?;
    let [x, y, w, h] = iris.rect();
    let centre = [x + w / 2.0, y + h / 2.0];
    let probe = |x: f64, y: f64| [x as f32, y as f32];
    let mut bound = bind_part(keyforms, layer, at)?;
    let own = Layer { role: "irides".into(), name: "irides".into(), ..layer.clone() };
    let own = bind_part(keyforms, &own, &[probe(centre[0], centre[1]), probe(x, centre[1]), probe(x + w, centre[1]), probe(centre[0], y), probe(centre[0], y + h)]);
    let [x0, x1, y0, y1] = [eye.x0, eye.x1, eye.y0, eye.y1].map(f64::from);
    let middle = (y0 + y1) / 2.0;
    let corners = bind_part(keyforms, &white_of(layer), &[probe(x0, middle), probe(x1, middle)]);
    let (Some(own), Some(corners)) = (own, corners) else { return Some(bound) };
    let span = (x1 - x0).max(1.0);
    // How the white beside the iris is shared between its two sides.
    let (left, right) = ((x - x0).max(0.0), (x1 - x - w).max(0.0));
    let share = if left + right > 0.0 { left / (left + right) } else { 0.5 };
    let glint = is_iris_highlight(layer).then(|| layer.middle());
    for (((out, key), white), turn) in bound.keys_mut().into_iter().zip(own.keys()).zip(corners.keys()).zip(TURNS) {
        let (Some(out), Some(key), Some(white)) = (out, key, white) else { continue };
        let far = far(side, turn);
        let n = |v: f32| f64::from(v);
        let width = 1.0 + (n(key[2][0]) - n(key[1][0])) / w;
        let height = 1.0 + (n(key[4][1]) - n(key[3][1])) / h;
        let narrowed = 1.0 + (n(white[1][0]) - n(white[0][0])) / span;
        let sx = if far { LEAST_IRIS_WIDTH.max(narrowed).max(width).min(1.0) } else { clamp(width, NEAR[0], NEAR[1]) };
        let [least, most] = if far { FAR_IRIS_HEIGHT } else { NEAR };
        let sy = clamp(height, least, most);
        let beside = (span * narrowed - w * sx).max(0.0);
        let mx = if far { x0 + n(white[0][0]) + beside * share + w * sx / 2.0 - centre[0] } else { n(key[0][0]) };
        let my = n(key[0][1]);
        for (out, at) in out.iter_mut().zip(at) {
            let p = glint.unwrap_or(at.map(f64::from));
            *out = [(mx + (sx - 1.0) * (p[0] - centre[0])) as f32, (my + (sy - 1.0) * (p[1] - centre[1])) as f32];
        }
    }
    Some(bound)
}

/// The key of one of the own face's layers (`bindOwnPart`). The near eye's closed lines take the turn of the open lash
/// they are drawn over while they change places; the far eye's are carried whole (`carry_shut`), and the lash and the
/// white come to them as the eye shuts (`bind_shutting`). So the two lie together in every pose. The four flats of the
/// mouth take one move and one size.
pub(crate) fn bind(keyforms: &Keys, layer: &Layer, rest: &[[f32; 2]], part: OwnPart, own: &OwnFace) -> Option<Bound> {
    let (side, part) = match part {
        OwnPart::Mouth(OwnMouthPart::Closed) => return bind_part(keyforms, layer, rest),
        OwnPart::Mouth(_) => return bind_fitted(keyforms, layer, rest, &own.mouth.as_ref().map(mouth_grid)?),
        OwnPart::Eye(side, part) => (side, part),
    };
    let eye = own.eye(side)?;
    let (line, far) = match part {
        OwnEyePart::White => return bind_part(keyforms, layer, rest),
        OwnEyePart::Lash => (&eye.open, FAR_LASH),
        OwnEyePart::Shut => (&eye.shut_line, FAR_SHUT),
        OwnEyePart::Smile => (&eye.smile_line, FAR_SHUT),
    };
    let mut bound = if part == OwnEyePart::Lash {
        bind_part(keyforms, layer, rest)?
    } else {
        let open = &eye.open;
        let at: Vec<[f32; 2]> = rest
            .iter()
            .map(|p| {
                let t = (f64::from(p[0]) - line.x0) / (line.x1 - line.x0);
                [(open.x0 + (open.x1 - open.x0) * t) as f32, (line_at(&open.y, t) + f64::from(p[1]) - line_at(&line.y, t)) as f32]
            })
            .collect();
        let mut bound = bind_part(keyforms, layer, &at)?;
        carry_shut(keyforms, layer, &mut bound, side, rest, line, eye);
        bound
    };
    thicken_far_lash(&mut bound, side, rest, line, eye.lash_width, far);
    Some(bound)
}

/// What the far eye's lash and white take on top of their own key as the eye shuts, in full with it shut
/// (`bindOwnShutting`): from there to where its shut line is carried. None where the head has no keys.
pub(crate) fn bind_shutting(keyforms: &Keys, layer: &Layer, rest: &[[f32; 2]], part: OwnPart, own: &OwnFace) -> Option<Bound> {
    let OwnPart::Eye(side, which @ (OwnEyePart::Lash | OwnEyePart::White)) = part else { return None };
    let eye = own.eye(side)?;
    let open = bind(keyforms, layer, rest, part, own)?;
    let mut shut = bind_part(keyforms, layer, rest)?;
    carry_shut(keyforms, layer, &mut shut, side, rest, &eye.open, eye);
    if which == OwnEyePart::Lash {
        thicken_far_lash(&mut shut, side, rest, &eye.open, eye.lash_width, FAR_SHUT);
    }
    for ((out, from), turn) in shut.keys_mut().into_iter().zip(open.keys()).zip(TURNS) {
        let (Some(out), Some(from)) = (out, from) else { continue };
        for (out, from) in out.iter_mut().zip(from) {
            *out = if far(side, turn) { [0, 1].map(|k| (f64::from(out[k]) - f64::from(from[k])) as f32) } else { [0.0; 2] };
        }
    }
    Some(shut)
}

/// The far eye's shut line, turned (`carryShut`): as wide to the eye as it is drawn and reaching as far past its inner
/// corner, which is all that is seen of it where hair hangs over the outer half; and down, its key where the line lies,
/// as a move and a lean. An open eye's key folds its outer end down round the ball; a shut one is a single arc, drawn
/// whole however narrow, and that fold in it would leave a hook at one end and a stub at the other. `line` is the one
/// `rest` lies along.
fn carry_shut(keyforms: &Keys, layer: &Layer, bound: &mut Bound, side: Side, rest: &[[f32; 2]], line: &OwnCurve, eye: &OwnEye) {
    let OwnEye { shut_line, smile_line, lower, .. } = eye;
    let along = |i: usize| (i % SHUT_PROBES) as f64 / (SHUT_PROBES - 1) as f64;
    let probes: [[f32; 2]; SHUT_PROBES * 2] = std::array::from_fn(|i| {
        let curve = if i < SHUT_PROBES { shut_line } else { smile_line };
        [(curve.x0 + (curve.x1 - curve.x0) * along(i)) as f32, line_at(&curve.y, along(i)) as f32]
    });
    let white = white_of(layer);
    let skin = bind_part(keyforms, &white, &probes);
    let corners = bind_part(keyforms, &white, &[[lower.x0 as f32, lower.y[0] as f32], [lower.x1 as f32, lower.y[lower.y.len() - 1] as f32]]);
    let (Some(skin), Some(corners)) = (skin, corners) else { return };
    // The two lines lie nearly one over the other, and what goes to them goes to either: between them.
    let (x0, x1) = ((shut_line.x0 + smile_line.x0) / 2.0, (shut_line.x1 + smile_line.x1) / 2.0);
    let right = side == Side::Right;
    let inner = if right { lower.x0 } else { lower.x1 };
    for (((out, key), corner), turn) in bound.keys_mut().into_iter().zip(skin.keys()).zip(corners.keys()).zip(TURNS) {
        let (true, Some(out), Some(key), Some(corner)) = (far(side, turn), out, key, corner) else { continue };
        let [first, last] = [corner[0], corner[1]].map(|c| f64::from(c[0]));
        let narrowing = (last - first) / (lower.x1 - lower.x0);
        let aside = if right { first } else { last };
        let (mut down, mut lean, mut spread) = (0.0, 0.0, 0.0);
        for (i, key) in key.iter().enumerate() {
            let from = along(i) - 0.5;
            down += f64::from(key[1]) / (SHUT_PROBES * 2) as f64;
            lean += from * f64::from(key[1]);
            spread += from * from;
        }
        for (out, p) in out.iter_mut().zip(rest) {
            let t = (f64::from(p[0]) - line.x0) / (line.x1 - line.x0);
            *out = [(aside + narrowing * (x0 + (x1 - x0) * t - inner)) as f32, (down + lean / spread * (t - 0.5)) as f32];
        }
    }
}

/// The far lash's outer end, as a drawn one is (`thickenFarLash`): thicker over the lid line, and with the eye open
/// hooking down past it.
fn thicken_far_lash(bound: &mut Bound, side: Side, rest: &[[f32; 2]], line: &OwnCurve, lash_width: f64, [thicker, hook]: [f64; 2]) {
    let width = line.x1 - line.x0;
    for (out, turn) in bound.keys_mut().into_iter().zip(TURNS) {
        let (true, Some(out)) = (far(side, turn), out) else { continue };
        for (out, p) in out.iter_mut().zip(rest) {
            let t = (f64::from(p[0]) - line.x0) / width;
            let outer = if side == Side::Right { t } else { 1.0 - t };
            if outer < 0.45 {
                continue;
            }
            let above = line_at(&line.y, t) - f64::from(p[1]);
            let steep = (1.0 + slope_at(&line.y, width, t).powi(2)).sqrt();
            let over = clamp(above, 0.0, lash_width * 1.5 * steep);
            let down = hook * lash_width * clamp((outer - 0.7) / 0.3, 0.0, 1.3).powi(2) - thicker * over * smooth((outer - 0.45) / 0.5);
            out[1] = (f64::from(out[1]) + down) as f32;
        }
    }
}

/// The two places a mouth's stretch is read between, px apart.
const STRETCH_SPAN: f64 = 100.0;

/// What a mouth's layer takes beside its key (`bindOwnMouthStretch`): the key's stretch alone, read by `stretch`. The key
/// holds what each point goes at rest, where the mouth lies as large as it is drawn; lips drawn in to a speaking size
/// would be narrowed by all the pixels the whole drawing is.
pub(crate) fn bind_stretch(keyforms: &Keys, layer: &Layer, rest: &[[f32; 2]], part: OwnPart, own: &OwnFace) -> Option<Bound> {
    let OwnPart::Mouth(part) = part else { return None };
    let mouth = own.mouth.as_ref()?;
    let [x, y, _, _] = layer.rect();
    let at = [[x as f32, y as f32], [(x + STRETCH_SPAN) as f32, (y + STRETCH_SPAN) as f32]];
    if part == OwnMouthPart::Closed { bind_fitted(keyforms, layer, &at, rest) } else { bind_fitted(keyforms, layer, &at, &mouth_grid(mouth)) }
}

/// How much of a point's way from its rest the turned mouth adds to it, along each axis (`ownMouthStretch`).
pub(crate) fn stretch(bound: &Bound, amount: f64, nod: f64) -> [f64; 2] {
    let (near, out) = (offset(bound, 0, amount, nod), offset(bound, 1, amount, nod));
    [0, 1].map(|k| (out[k] - near[k]) / STRETCH_SPAN)
}

/// Points over the whole mouth as drawn, which all its flats' keys are fitted on alike (`mouthGrid`).
fn mouth_grid(mouth: &OwnMouth) -> Vec<[f32; 2]> {
    let ah = &mouth.ah;
    let top = ah.upper.iter().copied().fold(f64::INFINITY, f64::min);
    let bottom = ah.lower.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    (0..25).map(|i| [(ah.x0 + (ah.x1 - ah.x0) * (i % 5) as f64 / 4.0) as f32, (top + (bottom - top) * (i / 5) as f64 / 4.0) as f32]).collect()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::tests::layer;

    /// Keys that draw an eye about x = 80 and its iris to `width` of theirs, either way (ownTurn.test.ts `key`).
    fn keys(width: f64) -> Keys {
        let side = || {
            let back: Vec<f64> = (0..882).map(|i| if i % 2 == 1 { 0.0 } else { (f64::from(i / 2 % 21) * 25.0 - 330.0) * (1.0 / width - 1.0) }).collect();
            json!({"box": [-250, -150, 250, 250], "grid": 21, "back": back})
        };
        serde_json::from_value(json!({"eye:R": {"plus": side(), "minus": side()}, "iris:R": {"plus": side(), "minus": side()}})).unwrap()
    }

    #[test]
    fn a_far_iris_is_never_drawn_to_nothing_however_thin_its_keys_have_it() {
        let iris: Layer = serde_json::from_value(layer("irides-R", "irides", Some("R"), Some("eyeOpen"), [60.0, -26.0, 40.0, 52.0])).unwrap();
        let eye = EyeAnchor { x0: 30.0, x1: 130.0, y0: -30.0, y1: 30.0, icx: 80.0, icy: 0.0, close_y: 12.0 };
        let width = |keys: &Keys| {
            let bound = bind_iris(keys, &iris, &iris, &eye, &[[60.0, 0.0], [100.0, 0.0]]).unwrap();
            let [Some(plus), ..] = bound.keys() else { panic!("turned by its key") };
            1.0 + f64::from(plus[1][0] - plus[0][0]) / 40.0
        };
        assert!((width(&keys(0.01)) - LEAST_IRIS_WIDTH).abs() < 1e-4, "{}", width(&keys(0.01)));
        assert!((width(&keys(0.6)) - 0.6).abs() < 0.01, "{}", width(&keys(0.6)));
    }
}
