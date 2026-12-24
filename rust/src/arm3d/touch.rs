//! Whether a modelled arm, up or put somewhere, is under a touch (`arm3dTouch.ts`): told by its bones and how thick it is
//! about them, as seen. (Where it is drawn exactly is known only to the GPU; a finger on a screen asks for no more.)

use super::math::V3;
use super::mesh::{WRIST, sleeve_aside};
use super::model::Shape;
use super::motion::Pose;

/// The hand's bones by its points: the thumb from the wrist, the fingers from their roots.
const FINGERS: [&[usize]; 5] = [&[0, 1, 2, 3, 4], &[5, 6, 7, 8], &[9, 10, 11, 12], &[13, 14, 15, 16], &[17, 18, 19, 20]];
/// The palm's outline: the wrist, then the fingers' roots across.
const PALM: [usize; 6] = [0, 1, 5, 9, 13, 17];
/// A finger is this thick (its half), and the palm's rim, shares of the palm's length (the wrist to the middle finger's root).
const FINGER: f64 = 0.085;
const RIM: f64 = 0.12;

/// What of an arm a touch is on: its forearm or hand, or its upper arm alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Part {
    Fore,
    Upper,
}

/// The layers an arm stands for to a touch: each gesture's it carries a model of, and the portrait's own of it.
#[derive(Debug, Clone, Default)]
pub(crate) struct Layers {
    pub(crate) gestures: Vec<usize>,
    pub(crate) portrait: Vec<usize>,
}

/// An arm that is up, to a touch: its gesture's layer where the touch is on it, and the layers over it, the uppermost first.
pub(crate) type Up = (Option<usize>, [Vec<usize>; 3]);

/// `Anime25DArmVariants.touchedAt`: how her modelled arms (`draws`, as last drawn) are touched at `p` of her canvas. Their
/// gestures' layers never are (`opacities`, put here in place of those layers' own); the portrait's are while the arm
/// hangs as those draw it. What it gives, over all of these, is her arms that are up, the uppermost first.
pub(crate) fn touched_at(draws: &[super::arms::Draw], p: [f64; 2], opacities: &mut [[f32; 4]]) -> Vec<Up> {
    let mut up = Vec::new();
    for draw in draws.iter().rev() {
        let Some((layers, layer)) = &draw.touch else { continue };
        for &i in &layers.gestures {
            opacities[i][0] = 0.0;
        }
        let frame = &draw.frame;
        if frame.hanging > 0.5 {
            for &i in &layers.portrait {
                opacities[i][0] = 1.0;
            }
            continue;
        }
        let part = in_picture(&frame.foot, frame.sides, p).then(|| touched(&draw.bound.shape, &frame.pose, p, frame.hanging)).flatten();
        let [upper, lower] = &*draw.carried;
        let front = if part == Some(Part::Upper) { draw.front.to_vec() } else { Vec::new() };
        let upper = if part == Some(Part::Fore) && super::carry::folded(&frame.pose) { Vec::new() } else { upper.clone() };
        up.push((part.map(|_| *layer), [front, lower.clone(), upper]));
    }
    up
}

/// How far `(x, y)` is from the line between `a` and `b` as seen, and how far along that it is nearest (0–1).
fn to_line([x, y]: [f64; 2], a: V3, b: V3) -> (f64, f64) {
    let (ux, uy) = (b[0] - a[0], b[1] - a[1]);
    let along = (((x - a[0]) * ux + (y - a[1]) * uy) / (ux * ux + uy * uy).max(1e-9)).clamp(0.0, 1.0);
    ((x - a[0] - ux * along).hypot(y - a[1] - uy * along), along)
}

/// `arm3DTouched`: what of the arm of `shape` at `pose` (`rest`, how much of it hangs) is at `p` of the canvas; none for none.
pub(crate) fn touched(shape: &Shape, Pose { s, e, w, hand }: &Pose, p: [f64; 2], rest: f64) -> Option<Part> {
    let radius = &shape.radius;
    let last = radius.len() - 1;
    // The sleeve's radius at `v` (the shoulder 0, the elbow 0.5, its end 1).
    let sleeve = |v: f64| {
        let at = v.clamp(0.0, 1.0) * last as f64;
        let i = (at.floor() as usize).min(last - 1);
        radius[i] + (radius[i + 1] - radius[i]) * (at - i as f64)
    };
    let palm = {
        let d = [0, 1, 2].map(|k| hand[9][k] - hand[0][k]);
        d[0].hypot(d[1]).hypot(d[2])
    };
    let (mut from, on) = to_line(p, *e, *w);
    let down = 0.5 + 0.5 * on / shape.cuff.max(1e-6);
    if shape.fore_shift.is_some() && on <= shape.cuff {
        let aside = sleeve_aside(shape, *e, *w, down, rest);
        from = to_line([p[0] - aside[0], p[1] - aside[1]], *e, *w).0;
    }
    if from <= if on <= shape.cuff { sleeve(down) } else { (palm * WRIST).min(radius[last]) } {
        return Some(Part::Fore);
    }
    if FINGERS.iter().any(|chain| chain.windows(2).any(|k| to_line(p, hand[k[0]], hand[k[1]]).0 <= palm * FINGER)) {
        return Some(Part::Fore);
    }
    let mut inside = false;
    for i in 0..PALM.len() {
        let (a, b) = (hand[PALM[i]], hand[PALM[(i + PALM.len() - 1) % PALM.len()]]);
        if to_line(p, a, b).0 <= palm * RIM {
            return Some(Part::Fore);
        }
        if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0] {
            inside = !inside;
        }
    }
    if inside {
        return Some(Part::Fore);
    }
    let (from, down) = to_line(p, *s, *e);
    (from <= sleeve(down * 0.5)).then_some(Part::Upper)
}

/// `arm3DInPicture`: whether `(x, y)` is within the picture an arm is cut by, above its foot (left to right), between its sides.
pub(crate) fn in_picture(foot: &[[f64; 2]], sides: [f64; 2], [x, y]: [f64; 2]) -> bool {
    if x < sides[0] || x > sides[1] {
        return false;
    }
    let Some(end) = foot.last() else { return true };
    match foot.iter().position(|q| q[0] >= x) {
        None => y < end[1],
        Some(0) => y < foot[0][1],
        Some(next) => {
            let ([ax, ay], [bx, by]) = (foot[next - 1], foot[next]);
            y < ay + (by - ay) * (x - ax) / (bx - ax).max(1e-9)
        }
    }
}
