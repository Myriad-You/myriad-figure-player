//! Her body answers a raised hand, a little (`gestureCarry.ts`): raising a hand she leans a touch toward it and tips her
//! head that way; a hand to her chin takes her head's weight; a hand to her chest bows her head a little. Each is held
//! small and comes on with the arm's rise; let go, it settles back with a slight give past rest.
//!
//! Added after the pose's own composition and inertia, and taken off again (`release`) before the next step composes,
//! so nothing that composes ever sees it. With no gesture ever raised it adds nothing at all.

use crate::driver::{Driver, Key};

/// The keys it moves: `headRoll`, `headPitch`, `bodyLean`.
const KEYS: [Key; 3] = [Key::angleZ, Key::angleY, Key::body];

/// `ANSWERS`: per gesture, for a hand on the picture's right (the left mirrors the tilt and the lean, not the nod), as
/// `KEYS`: + tilts her head and leans her body toward that side, + raises her face.
const ANSWERS: [(&str, [f64; 3]); 4] =
    [("wave", [0.09, 0.02, 0.07]), ("point", [0.06, 0.03, 0.04]), ("chest", [0.04, -0.05, 0.02]), ("chin", [0.1, -0.03, 0.03])];

/// `OMEGA`, `ZETA`: the answer's spring, about the arm's own rise and a little under critical.
const OMEGA: f64 = 2.0 * std::f64::consts::PI * 1.3;
const ZETA: f64 = 0.62;
/// `REST`: back at rest this close, it is put exactly at rest.
const REST: f64 = 1e-5;

/// `Anime25DGestureCarry`.
#[derive(Debug, Clone, Default)]
pub struct GestureCarry {
    x: [f64; 3],
    v: [f64; 3],
    /// What each key was before the last step added to it, and what that made it.
    applied: [Option<(f32, f32)>; 3],
}

impl GestureCarry {
    /// Takes off what the last step added, for the composition to go on from its own pose.
    pub fn release(&mut self, pose: &mut Driver) {
        // (Exactly as it was where nothing has moved it since: its numbers are f32, the answer's f64.)
        for (applied, &key) in self.applied.iter_mut().zip(&KEYS) {
            if let Some((was, made)) = applied.take() {
                pose[key] = if pose[key] == made { was } else { pose[key] - (made - was) };
            }
        }
    }

    /// Moves the answer toward what the gestures `raised` on each side (`[L, R]`) ask, and adds it to `pose`.
    pub fn step(&mut self, pose: &mut Driver, dt: f64, raised: [Option<&str>; 2]) {
        if dt.is_nan() || dt <= 0.0 {
            return;
        }
        let mut target = [0.0; 3];
        for (name, s) in raised.iter().zip([-1.0, 1.0]) {
            let Some((_, answer)) = name.and_then(|name| ANSWERS.iter().find(|(n, _)| *n == name)) else { continue };
            target[0] += s * answer[0];
            target[2] += s * answer[2];
            target[1] += answer[1];
        }
        let n = (dt / (1.0 / 240.0) - 1e-9).ceil();
        let h = dt / n;
        for ((x0, v0), &t) in self.x.iter_mut().zip(self.v.iter_mut()).zip(&target) {
            let (mut x, mut v) = (*x0, *v0);
            if x == t && v == 0.0 {
                continue;
            }
            for _ in 0..n as usize {
                v += (-(OMEGA * OMEGA) * (x - t) - 2.0 * ZETA * OMEGA * v) * h;
                x += v * h;
            }
            if (x - t).abs() < REST && v.abs() < REST * 10.0 {
                (x, v) = (t, 0.0);
            }
            (*x0, *v0) = (x, v);
        }
        for (k, &key) in KEYS.iter().enumerate() {
            let off = self.x[k];
            if off == 0.0 {
                continue;
            }
            let was = pose[key];
            pose[key] = (was as f64 + off) as f32;
            self.applied[k] = Some((was, pose[key]));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(carry: &mut GestureCarry, pose: &mut Driver, frames: usize, raised: [Option<&str>; 2]) {
        for _ in 0..frames {
            carry.release(pose);
            carry.step(pose, 1.0 / 30.0, raised);
        }
    }

    #[test]
    fn with_no_gesture_ever_raised_the_pose_is_left_exactly_as_it_was() {
        let mut pose = Driver::default();
        pose[Key::angleZ] = 0.1234;
        pose[Key::body] = -0.25;
        let before = pose.clone();
        run(&mut GestureCarry::default(), &mut pose, 60, [None, None]);
        assert_eq!(pose, before);
    }

    #[test]
    fn a_raised_hand_tips_the_head_and_leans_the_body_toward_its_side_the_left_mirroring_the_right() {
        let (mut right, mut left) = (Driver::default(), Driver::default());
        run(&mut GestureCarry::default(), &mut right, 60, [None, Some("wave")]);
        run(&mut GestureCarry::default(), &mut left, 60, [Some("wave"), None]);
        assert!(right[Key::angleZ] > 0.05 && right[Key::body] > 0.03);
        assert!((left[Key::angleZ] + right[Key::angleZ]).abs() < 1e-7);
        assert!((left[Key::angleY] - right[Key::angleY]).abs() < 1e-7);
    }

    #[test]
    fn let_go_the_body_settles_back_to_exactly_its_own_pose() {
        let mut carry = GestureCarry::default();
        let mut pose = Driver::default();
        pose[Key::angleZ] = 0.2;
        let before = pose.clone();
        run(&mut carry, &mut pose, 45, [None, Some("chin")]);
        assert_ne!(pose, before);
        run(&mut carry, &mut pose, 300, [None, None]);
        assert_eq!(pose, before);
    }

    #[test]
    fn a_gesture_it_has_no_answer_for_moves_nothing() {
        let mut pose = Driver::default();
        run(&mut GestureCarry::default(), &mut pose, 30, [Some("toString"), Some("fist")]);
        assert_eq!(pose, Driver::default());
    }
}
