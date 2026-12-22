//! A piece worn on an arm (`mount` handwear, docs/format.md §5.3.7) while that arm is a modelled one (`arm3dCarry.ts`):
//! flat, as it is drawn, it goes with the bone of the arm it lies nearest where the portrait's arm hangs.

use super::math::{V3, add, spin, sub};
use super::model::Shape;
use super::motion::{Motion, Pose};

/// A bone by its two ends, as places among the arm's points (`point`).
pub(crate) type Bone = [usize; 2];

/// The upper arm, the forearm, the palm (to the middle finger's root), then each finger's bones from its root.
fn bones() -> impl Iterator<Item = Bone> {
    let fingers = [1, 5, 9, 13, 17].into_iter().flat_map(|root| (0..3).map(move |k| [3 + root + k, 4 + root + k]));
    [[0, 1], [1, 2], [2, 3 + 9]].into_iter().chain(fingers)
}

/// Seen end on, a bone is all but a point: what is worn on it is drawn no shorter along it than this, of its length
/// hanging.
const SHORTEST: f64 = 0.35;

/// `handAlong`: the hand at `pose` from its wrist, turned in the picture as its forearm is to lie along `along`'s, and put
/// there.
fn hand_along(pose: &Pose, along: &Pose) -> Vec<V3> {
    let turn = (along.w[1] - along.e[1]).atan2(along.w[0] - along.e[0]) - (pose.w[1] - pose.e[1]).atan2(pose.w[0] - pose.e[0]);
    pose.hand.iter().map(|&q| add(along.w, spin(sub(q, pose.w), turn))).collect()
}

/// Whether a model is a bust's: its arm hangs out of the picture, its hand undrawn.
fn is_bust(shape: &Shape) -> bool {
    shape.rest_hand.is_none() && shape.rest_fore.is_none()
}

/// `arm3DWornOn`: the arm as the portrait hangs it, which what it wears is drawn on. A bust's motion keeps its hand as the
/// gesture is drawn, up over the forearm, out of the picture: for what is worn it is turned down with that.
pub(crate) fn worn_on(motion: &Motion, shape: &Shape) -> Pose {
    let hung = motion.key_pose(0, shape.rest.s);
    if !is_bust(shape) {
        return hung;
    }
    Pose { hand: hand_along(&motion.rest_pose(shape.rest.s), &hung), ..hung }
}

/// `arm3DWornAt`: the arm at `pose` for what it wears, `hanging` as `worn_on` has it: a bust's come to where it hangs
/// (`at_rest`) has its hand down as there, so what is worn stays where it is given.
pub(crate) fn worn_at(pose: &Pose, hanging: &Pose, shape: &Shape, at_rest: bool) -> Pose {
    if at_rest && is_bust(shape) { Pose { hand: hand_along(hanging, pose), ..pose.clone() } } else { pose.clone() }
}

/// Whether a bone is the upper arm: what is worn there goes under a forearm folded up in front of it.
pub(crate) fn on_upper_arm(bone: Bone) -> bool {
    bone[0] == 0
}

/// Whether the arm is bent enough (past 60°) for its forearm to come in front of its upper arm; less, a band by the
/// elbow would be cut at it.
pub(crate) fn folded(pose: &Pose) -> bool {
    let (s, e, w) = (pose.s, pose.e, pose.w);
    let u = [e[0] - s[0], e[1] - s[1], e[2] - s[2]];
    let f = [w[0] - e[0], w[1] - e[1], w[2] - e[2]];
    let long = |v: V3| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    u[0] * f[0] + u[1] * f[1] + u[2] * f[2] < 0.5 * long(u) * long(f)
}

fn point(pose: &Pose, at: usize) -> V3 {
    match at {
        0 => pose.s,
        1 => pose.e,
        2 => pose.w,
        _ => pose.hand[at - 3],
    }
}

/// `arm3DBoneAt`: the bone of the arm as it hangs (`hanging`) nearest to `at`; of two as near, the one nearer the
/// shoulder.
pub(crate) fn bone_at([x, y]: [f64; 2], hanging: &Pose) -> Bone {
    let mut best = [0, 1];
    let mut nearest = f64::INFINITY;
    for bone in bones() {
        let (a, b) = (point(hanging, bone[0]), point(hanging, bone[1]));
        let (ux, uy) = (b[0] - a[0], b[1] - a[1]);
        let along = (((x - a[0]) * ux + (y - a[1]) * uy) / (ux * ux + uy * uy).max(1e-9)).clamp(0.0, 1.0);
        let d = (x - a[0] - ux * along).hypot(y - a[1] - uy * along);
        if d < nearest {
            nearest = d;
            best = bone;
        }
    }
    best
}

/// `arm3DCarried`: what takes a point beside `bone` as the arm hangs to where it is with the arm at `pose`, as an affine
/// map (x' = m0 x + m1 y + m2, y' = m3 x + m4 y + m5): turned with the bone, as long along it as the bone is seen, as
/// wide across it as it was.
pub(crate) fn carried(bone: Bone, hanging: &Pose, pose: &Pose) -> [f64; 6] {
    let (a, b) = (point(hanging, bone[0]), point(hanging, bone[1]));
    let (c, d) = (point(pose, bone[0]), point(pose, bone[1]));
    let before = (b[0] - a[0]).hypot(b[1] - a[1]).max(1e-6);
    let now = (d[0] - c[0]).hypot(d[1] - c[1]);
    let (ux, uy) = ((b[0] - a[0]) / before, (b[1] - a[1]) / before);
    // (Seen exactly end on it has no way of its own: kept as it hung.)
    let (vx, vy) = if now > 1e-6 { ((d[0] - c[0]) / now, (d[1] - c[1]) / now) } else { (ux, uy) };
    let k = SHORTEST.max(now / before);
    // Along the bone u → k v; across it (−uy, ux) → (−vy, vx).
    let m0 = k * vx * ux + vy * uy;
    let m1 = k * vx * uy - vy * ux;
    let m3 = k * vy * ux - vx * uy;
    let m4 = k * vy * uy + vx * ux;
    [m0, m1, c[0] - m0 * a[0] - m1 * a[1], m3, m4, c[1] - m3 * a[0] - m4 * a[1]]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As `armCarried.test.ts` has it.
    #[test]
    fn a_piece_turns_with_the_bone_it_lies_on() {
        let hand = |x: f64, y: f64, ux: f64, uy: f64| (0..21).map(|i| [x + ux * i as f64, y + uy * i as f64, 0.0]).collect::<Vec<V3>>();
        let hanging = Pose { s: [0.0; 3], e: [0.0, 100.0, 0.0], w: [0.0, 200.0, 0.0], hand: hand(0.0, 200.0, 0.0, 2.0) };
        let raised = Pose { s: [0.0; 3], e: [0.0, 100.0, 0.0], w: [50.0, 100.0, 80.0], hand: hand(50.0, 100.0, 2.0, 0.0) };
        assert_eq!(bone_at([5.0, 40.0], &hanging), [0, 1]);
        assert_eq!(bone_at([5.0, 190.0], &hanging), [1, 2]);
        let at = |m: [f64; 6], x: f64, y: f64| [m[0] * x + m[1] * y + m[2], m[3] * x + m[4] * y + m[5]].map(|v| (v * 1e6).round() / 1e6 + 0.0);
        let fore = carried([1, 2], &hanging, &raised);
        assert_eq!([at(fore, 0.0, 100.0), at(fore, 0.0, 200.0), at(fore, 10.0, 100.0)], [[0.0, 100.0], [50.0, 100.0], [0.0, 90.0]]);
        let end = Pose { w: [0.0, 100.0, 100.0], ..raised.clone() };
        assert_eq!(at(carried([1, 2], &hanging, &end), 0.0, 200.0), [0.0, 135.0]);
        assert_eq!([folded(&hanging), folded(&raised)], [false, true]);
    }

    /// As `arm3d.test.ts` has it.
    #[test]
    fn what_a_bust_wears_about_its_forearm_goes_with_the_forearm() {
        let oracle = serde_json::from_str(include_str!("../../fixtures/arm3d-oracle.json")).unwrap();
        let shape = Shape::of(&crate::arm3d::tests::model(&oracle, "bust"), 100.0, 50.0);
        let hanging = worn_on(&Motion::new(&shape, false, 0.0, false, None, 0.0), &shape);
        let (e, w) = (hanging.e, hanging.w);
        let long = (w[0] - e[0]).hypot(w[1] - e[1]);
        for part in [0.15, 0.4, 0.6, 0.8] {
            for off in [-60.0, -30.0, 0.0, 30.0, 60.0] {
                let at = [e[0] + (w[0] - e[0]) * part - (w[1] - e[1]) / long * off, e[1] + (w[1] - e[1]) * part + (w[0] - e[0]) / long * off];
                assert_eq!(bone_at(at, &hanging), [1, 2], "{part} {off}");
            }
        }
        // Come to rest, its hand is down as well; raised, where it is.
        let up = Motion::new(&shape, false, 0.0, false, None, 0.0).key_pose(0, shape.rest.s);
        for (a, b) in worn_at(&up, &hanging, &shape, true).hand.iter().zip(&hanging.hand) {
            assert!((0..3).all(|k| (a[k] - b[k]).abs() < 1e-9), "{a:?} {b:?}");
        }
        assert_eq!(worn_at(&up, &hanging, &shape, false).hand, up.hand);
        // A standing figure's as its motion hangs it, its hand drawn hanging or not.
        let mut standing = shape.clone();
        standing.rest_fore = Some(260.0);
        let motion = Motion::new(&standing, false, 0.0, false, None, 0.0);
        assert_eq!(worn_on(&motion, &standing).hand, motion.key_pose(0, standing.rest.s).hand);
    }
}
