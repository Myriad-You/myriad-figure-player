//! How far she may move as drawn (`RigMotionEnvelope`, motionEnvelope.ts): a high collar keeps her
//! from nodding all the way, a long skirt or a coat from twisting and swinging her arms all the
//! way, and a hand on her head keeps her head to about a third of its range. Past where each
//! starts to give, a key eases toward its limit, and what it cannot take goes on to the keys after
//! it in the Mac's order, so she still moves as much, only otherwise.

use crate::driver::{Driver, Key};
use crate::shell::clamp;

/// From where (`starts_at`) a key gives, and how far it goes at most (`limit`); 1 and 1: freely.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Axis {
    starts_at: f64,
    limit: f64,
}

impl Axis {
    fn new(starts_at: f64, limit: f64) -> Axis {
        let limit = unit(limit);
        Axis { starts_at: bounded(starts_at, 0.0, limit), limit }
    }

    const FREE: Axis = Axis { starts_at: 1.0, limit: 1.0 };
}

/// The manifest's `outfitProfile` scales: how much of her twist and her arms' swing her clothes allow.
#[derive(Debug, Clone, Copy, Default, PartialEq, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Outfit {
    #[serde(default)]
    pub torso_twist_scale: Option<f64>,
    #[serde(default)]
    pub secondary_motion_scale: Option<f64>,
}

impl Outfit {
    /// The manifest's `outfitProfile`: none if it is no object; a scale that is no number is as if not written.
    pub(crate) fn loose(json: &serde_json::value::RawValue) -> Option<Outfit> {
        let fields = crate::package::loose_fields(json)?;
        let scale = |key: &str| fields.get(key).and_then(|json| crate::package::loose::<f64>(json));
        Some(Outfit { torso_twist_scale: scale("torsoTwistScale"), secondary_motion_scale: scale("secondaryMotionScale") })
    }
}

/// How far each of her keys may go (`RigMotionEnvelope.Profile`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Profile {
    arm_motion: bool,
    pitch: Axis,
    torso: Axis,
    rigid_arm: Axis,
    head_turn: Axis,
    head_tilt: Axis,
}

/// With a hand on the head the head keeps to about a third of its range, and turns at most about 5°.
const HEAD_CONTACT_STARTS_AT: f64 = 0.2;
const HEAD_CONTACT_LIMIT: f64 = 0.35;
const HEAD_CONTACT_TURN_STARTS_AT: f64 = 0.052;
const HEAD_CONTACT_TURN_LIMIT: f64 = 0.091;

impl Profile {
    /// Before a package is bound (`OPEN_MOTION_ENVELOPE`): every key free.
    pub(crate) const OPEN: Profile =
        Profile { arm_motion: true, pitch: Axis::FREE, torso: Axis::FREE, rigid_arm: Axis::FREE, head_turn: Axis::FREE, head_tilt: Axis::FREE };

    /// Whether her arms move, and each axis's `(starts_at, limit)`: pitch, torso, rigid arm, head turn, head tilt.
    #[cfg(test)]
    pub(crate) fn axes(&self) -> (bool, [(f64, f64); 5]) {
        let a = |x: Axis| (x.starts_at, x.limit);
        (self.arm_motion, [a(self.pitch), a(self.torso), a(self.rigid_arm), a(self.head_turn), a(self.head_tilt)])
    }

    /// Whether her outfit lets her arms move at all (`rigidArm.limit > 0`).
    pub(crate) fn moves_arms(&self) -> bool {
        self.rigid_arm.limit > 0.0
    }

    /// `RigMotionEnvelope.derive`: from her layers' roles, her outfit, whether her hands touch each
    /// other (`linked`) or her head, and whether her head turns by keys (to 30°, else 11°).
    pub(crate) fn derive<'a>(roles: impl IntoIterator<Item = &'a str>, outfit: Option<Outfit>, linked: bool, touching_head: bool, keyed_turn: bool) -> Profile {
        let roles: Vec<&str> = roles.into_iter().collect();
        let high_collar = roles.iter().any(|r| *r == "collar-back" || *r == "collar-front");
        let arm_motion = roles.contains(&"handwear");
        let finite_or_one = |n: Option<f64>| n.filter(|n| n.is_finite()).unwrap_or(1.0);
        let outfit = outfit.unwrap_or_default();
        let torso = clamp(finite_or_one(outfit.torso_twist_scale), 0.25, 1.0);
        let arm = if arm_motion && !linked { clamp(finite_or_one(outfit.secondary_motion_scale), 0.2, 1.0) } else { 0.0 };
        let turn = if keyed_turn { crate::turn::TURN_RADIANS } else { crate::turn::PLAIN_TURN_RADIANS };
        let contact = Axis::new(HEAD_CONTACT_STARTS_AT, HEAD_CONTACT_LIMIT);
        Profile {
            arm_motion,
            pitch: if touching_head {
                contact
            } else if high_collar {
                Axis::new(0.56, 0.8)
            } else {
                Axis::FREE
            },
            torso: Axis::new(torso * 0.78, torso),
            rigid_arm: Axis::new(arm * 0.78, arm),
            head_turn: if touching_head { Axis::new(HEAD_CONTACT_TURN_STARTS_AT / turn, HEAD_CONTACT_TURN_LIMIT / turn) } else { Axis::FREE },
            head_tilt: if touching_head { contact } else { Axis::FREE },
        }
    }

    /// `RigMotionEnvelope.project`: `target` within her limits, what each key cannot take passed on.
    pub fn project(&self, target: &mut Driver) {
        let get = |d: &Driver, k: Key| finite(d[k]);
        let shift = |d: &mut Driver, k: Key, offset: f64| d[k] = add(d[k], offset);
        let pitch = get(target, Key::angleY);
        let limited = soft_limit(pitch, self.pitch);
        target[Key::angleY] = limited;
        let residual = pitch - limited;
        let amount = residual.abs();
        if amount > 1e-6 {
            let (side, direction) = (preferred_side(target), sign(residual));
            shift(target, Key::angleX, side * amount * 0.34);
            shift(target, Key::angleZ, side * amount * 0.2);
            shift(target, Key::eyeX, side * amount * 0.16);
            shift(target, Key::eyeY, direction * amount * 0.12);
            shift(target, Key::body, direction * amount * 0.26);
            if self.arm_motion {
                shift(target, Key::armY, amount * 0.24);
                shift(target, Key::armPos, side * amount * 0.18);
            }
        }
        if self.arm_motion {
            for (key, vertical) in [(Key::armY, true), (Key::armPos, false)] {
                let value = get(target, key);
                let limited = soft_limit(value, self.rigid_arm);
                target[key] = limited;
                transfer_arm(target, value - limited, vertical);
            }
        }
        target[Key::torsoTurn] = soft_limit(get(target, Key::torsoTurn), self.torso);
        for key in [Key::armRaiseL, Key::armRaiseR, Key::armSwingL, Key::armSwingR] {
            target[key] = soft_limit(get(target, key), self.rigid_arm);
        }
        let body = get(target, Key::body);
        let limited = soft_limit(body, self.torso);
        target[Key::body] = limited;
        let (residual, amount) = (body - limited, (body - limited).abs());
        if amount > 1e-6 {
            let (direction, side) = (sign(residual), preferred_side(target));
            shift(target, Key::angleX, direction * amount * 0.42);
            shift(target, Key::angleZ, side * amount * 0.3);
            shift(target, Key::eyeX, side * amount * 0.14);
            shift(target, Key::eyeY, -direction * amount * 0.08);
        }
        if self.head_turn.limit < 1.0 || self.head_tilt.limit < 1.0 {
            let yaw = get(target, Key::angleX);
            let limited = soft_limit(yaw, self.head_turn);
            target[Key::angleX] = limited;
            let residual = yaw - limited;
            if residual.abs() > 1e-6 {
                shift(target, Key::body, residual * 0.45);
                shift(target, Key::eyeX, residual * 0.4);
            }
            let roll = get(target, Key::angleZ);
            let limited = soft_limit(roll, self.head_tilt);
            target[Key::angleZ] = limited;
            target[Key::body] = soft_limit(add(target[Key::body], (roll - limited) * 0.3), self.torso);
        }
    }
}

/// What an arm could not take turns her head and body with it (`transferArm`).
fn transfer_arm(target: &mut Driver, residual: f64, vertical: bool) {
    let amount = residual.abs();
    if amount <= 1e-6 {
        return;
    }
    let (side, direction) = (preferred_side(target), sign(residual));
    let mut shift = |k: Key, offset: f64| target[k] = add(target[k], offset);
    shift(Key::angleX, direction * amount * if vertical { 0.18 } else { 0.3 });
    shift(Key::angleZ, side * amount * if vertical { 0.28 } else { 0.16 });
    shift(Key::body, direction * amount * 0.24);
    shift(Key::eyeX, side * amount * 0.08);
}

fn finite(value: f64) -> f64 {
    if value.is_finite() { value } else { 0.0 }
}

fn bounded(value: f64, lower: f64, upper: f64) -> f64 {
    if value.is_finite() { upper.min(lower.max(value)) } else { lower }
}

fn unit(value: f64) -> f64 {
    bounded(value, 0.0, 1.0)
}

fn sign(value: f64) -> f64 {
    if value < 0.0 {
        -1.0
    } else if value > 0.0 {
        1.0
    } else {
        0.0
    }
}

/// Which way she leans her head, −1…1, for what a key cannot take to go that way.
fn preferred_side(d: &Driver) -> f64 {
    clamp(finite(d[Key::angleZ] * 0.7 + d[Key::angleX] * 0.3) / 0.08, -1.0, 1.0)
}

fn add(value: f64, offset: f64) -> f64 {
    clamp(finite(value) + finite(offset), -1.0, 1.0)
}

/// Unchanged up to where `axis` starts to give, then easing into its limit; nothing past 1.
fn soft_limit(value: f64, axis: Axis) -> f64 {
    let limit = unit(axis.limit);
    if limit <= 0.0 {
        return 0.0;
    }
    let start = bounded(axis.starts_at, 0.0, limit);
    let sign = if value < 0.0 { -1.0 } else { 1.0 };
    let amount = unit(finite(value).abs());
    if amount <= start {
        return value;
    }
    if limit >= 1.0 - 1e-6 {
        return sign * amount;
    }
    let (input, output) = ((1.0 - start).max(1e-6), (limit - start).max(1e-6));
    let progress = clamp((amount - start) / input, 0.0, 1.0);
    sign * (start + output * (1.0 - (1.0 - progress).powf(input / output)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fitted() -> Profile {
        Profile::derive(["face", "topwear", "handwear"], None, false, false, true)
    }

    #[test]
    fn a_fitted_outfit_moves_freely() {
        let mut d = Driver::default();
        d[Key::angleY] = 0.9;
        d[Key::body] = -0.95;
        d[Key::armY] = 0.99;
        let before = d.clone();
        fitted().project(&mut d);
        assert_eq!(d, before);
    }

    #[test]
    fn a_long_coat_eases_her_twist_and_passes_the_rest_to_her_head() {
        // The Mac's `long-coat`: twist to 0.82, arms to 0.72.
        let coat = Outfit { torso_twist_scale: Some(0.82), secondary_motion_scale: Some(0.72) };
        let p = Profile::derive(["face", "topwear", "handwear"], Some(coat), false, false, true);
        let mut d = Driver::default();
        d[Key::body] = 0.5;
        p.project(&mut d);
        // Below where it gives (0.82 · 0.78 ≈ 0.64), untouched.
        assert_eq!(d[Key::body], 0.5);
        d[Key::body] = 1.0;
        p.project(&mut d);
        // All the way in, at its limit; the 0.18 it could not take turns her head the same way.
        assert!((d[Key::body] - 0.82).abs() < 1e-5, "{}", d[Key::body]);
        assert!((d[Key::angleX] - 0.18 * 0.42).abs() < 1e-5, "{}", d[Key::angleX]);
        // Halfway past where it gives, eased: more than the start, less than a straight line.
        let (start, limit) = (0.82 * 0.78, 0.82);
        let eased = soft_limit(start + (1.0 - start) / 2.0, p.torso);
        assert!(eased > start + (limit - start) / 2.0 && eased < limit, "{eased}");
    }

    #[test]
    fn a_high_collar_keeps_her_nod_and_a_hand_on_her_head_her_turn() {
        let collar = Profile::derive(["face", "collar-front"], None, false, false, true);
        let mut d = Driver::default();
        d[Key::angleY] = -1.0;
        collar.project(&mut d);
        assert!((d[Key::angleY] + 0.8).abs() < 1e-5, "{}", d[Key::angleY]);
        // Her body bows the way her head would have.
        assert!(d[Key::body] < 0.0);

        let hand = Profile::derive(["face", "handwear"], None, false, true, true);
        let mut d = Driver::default();
        d[Key::angleX] = 1.0;
        hand.project(&mut d);
        // About 5° of her keyed 30°.
        assert!((d[Key::angleX] - 0.091 / 0.52).abs() < 1e-5, "{}", d[Key::angleX]);
        assert!(d[Key::eyeX] > 0.3 && d[Key::body] > 0.3);
    }

    #[test]
    fn linked_hands_do_not_swing() {
        let p = Profile::derive(["handwear"], None, true, false, false);
        let mut d = Driver::default();
        d[Key::armY] = 0.6;
        p.project(&mut d);
        assert_eq!(d[Key::armY], 0.0);
    }
}
