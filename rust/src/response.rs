//! How her head, body and eyes follow what moves them: first a third-order critically damped
//! response at a few hertz (`RigPoseResponse`, poseResponse.ts), then the weight her head and body
//! carry (`RigPoseInertia`, poseInertia.ts): whatever moves them (her looks, cues, speech,
//! watching you, the hand-offs between them), they follow last through a critically damped spring
//! with a speed cap, so nothing jerks them faster than a body moves.

use std::f64::consts::TAU;

use crate::driver::{Driver, Key};

/// The pose channels and how fast each responds, in hertz (`RigPoseKey`, `RigPoseResponse.step`):
/// her eyes quickest, her body and arms a little slower than her head; her torso's own turn, lift
/// and pitch, and each arm's raise and swing, as their own (`independentKeys`).
const POSE: [(Key, f64); 8] =
    [(Key::angleX, 9.5), (Key::angleY, 9.5), (Key::angleZ, 9.5), (Key::body, 7.0), (Key::armY, 8.0), (Key::armPos, 8.0), (Key::eyeX, 16.0), (Key::eyeY, 16.0)];
const INDEPENDENT: [(Key, f64); 7] = [
    (Key::torsoTurn, 7.0),
    (Key::bodyLift, 7.0),
    (Key::bodyPitch, 7.0),
    (Key::armRaiseL, 8.0),
    (Key::armRaiseR, 8.0),
    (Key::armSwingL, 8.0),
    (Key::armSwingR, 8.0),
];

/// Each pose channel's velocity and acceleration, which survive changes of where it is going.
#[derive(Debug, Clone, Default)]
pub struct PoseResponse {
    state: [(f64, f64); POSE.len() + INDEPENDENT.len()],
}

impl PoseResponse {
    /// The keys it moves; the rest of her follows by other rates.
    pub fn moves(key: Key) -> bool {
        POSE.iter().chain(&INDEPENDENT).any(|(k, _)| *k == key)
    }

    /// Moves `current`'s pose channels toward `target` over `dt` seconds, exactly, `scale` times
    /// as quick as usual (0.75–1.35, by the quality of what moves her).
    pub fn step(&mut self, current: &mut Driver, target: &Driver, dt: f64, scale: f64) {
        let dt = if dt.is_finite() { dt.max(0.0) } else { 0.0 };
        if dt == 0.0 {
            return;
        }
        let scale = if scale.is_finite() { scale.clamp(0.75, 1.35) } else { 1.0 };
        for (i, &(key, hz)) in POSE.iter().chain(&INDEPENDENT).enumerate() {
            let omega = TAU * hz * scale;
            let value = current[key] as f64;
            let goal = if target[key].is_finite() { target[key] as f64 } else { value };
            let (v, a) = self.state[i];
            let offset = value - goal;
            let c1 = v + omega * offset;
            let c2 = a + 2.0 * omega * v + omega * omega * offset;
            let polynomial = offset + c1 * dt + c2 * dt * dt / 2.0;
            let derivative = c1 + c2 * dt;
            let decay = (-omega * dt).exp();
            current[key] = (goal + polynomial * decay) as f32;
            self.state[i] = ((derivative - omega * polynomial) * decay, (c2 - 2.0 * omega * derivative + omega * omega * polynomial) * decay);
        }
    }
}

/// Natural frequency, rad/s: a step settles in about a fifth of a second.
const STIFFNESS: f64 = 24.0;
/// Speed caps in driver units per second (head angles: 1 unit is 30°).
/// A standing figure's lean toward you is her whole trunk's and has that weight, at most 3 a second
/// (`bodyPitch`); a bust's is a nudge in its shader and is not carried.
const CAPS: [(Key, f64); 7] = [(Key::angleX, 8.5), (Key::angleY, 7.0), (Key::angleZ, 6.0), (Key::body, 5.0), (Key::torsoTurn, 5.0), (Key::bodyLift, 5.0), (Key::bodyPitch, 3.0)];
/// The longest integration step: a frame is split so every frame rate moves alike (`MAX_STEP`).
const LONGEST_STEP: f64 = 1.0 / 240.0;

#[derive(Debug, Clone, Default)]
pub struct Inertia {
    /// Where each carried channel has got to and how fast it moves; none before the first frame.
    at: [Option<(f64, f64)>; CAPS.len()],
    /// The pose composed for each channel last, before it was carried.
    composed: [Option<f32>; CAPS.len()],
}

impl Inertia {
    /// Puts back the pose last composed for the composition to go on from (`release`): fed where
    /// her body had got to, its spring would start over from there each frame, and how far she
    /// moved would hang on her frame rate (`poseInertia.ts`).
    pub fn release(&self, pose: &mut Driver) {
        for (composed, &(key, _)) in self.composed.iter().zip(&CAPS) {
            if let Some(composed) = composed {
                pose[key] = *composed;
            }
        }
    }

    /// Replaces the carried channels of `pose` with where her body has got to after `dt` seconds.
    /// `leans`: a standing figure, whose lean toward you is carried (`poseInertia.ts`).
    pub fn step(&mut self, pose: &mut Driver, dt: f64, leans: bool) {
        if dt.is_nan() || dt <= 0.0 {
            return;
        }
        let pieces = ((dt / LONGEST_STEP - 1e-9).ceil() as usize).max(1);
        let h = dt / pieces as f64;
        for (i, &(key, cap)) in CAPS.iter().enumerate() {
            if key == Key::bodyPitch && !leans {
                // (A figure's carried lean must not stay behind on a bust.)
                (self.composed[i], self.at[i]) = (None, None);
                continue;
            }
            self.composed[i] = Some(pose[key]);
            let target = pose[key] as f64;
            let Some((mut at, mut v)) = self.at[i] else {
                self.at[i] = Some((target, 0.0));
                continue;
            };
            for _ in 0..pieces {
                let accel = STIFFNESS * STIFFNESS * (target - at) - 2.0 * STIFFNESS * v;
                v = (v + accel * h).clamp(-cap, cap);
                at += v * h;
            }
            self.at[i] = Some((at, v));
            pose[key] = at as f32;
        }
    }
}

/// The driver follows its targets at the Mac's rates (`RigDriverResponse`): her head, body and
/// eyes by their third-order response, her mouth and faces by their own rates, the rest at 14/s.
pub fn respond(response: &mut PoseResponse, current: &mut Driver, target: &Driver, elapsed: f64, scale: f64) {
    response.step(current, target, elapsed, scale);
    let mut left = elapsed as f32;
    while left > 0.0 {
        let h = left.min(0.05);
        for &key in Key::ALL.iter().filter(|k| !PoseResponse::moves(**k)) {
            let (cur, tgt) = (current[key], target[key]);
            let rising = tgt > cur;
            let rate = match key {
                Key::mouthOpen => Some(if rising { 20.0 } else { 10.0 }),
                Key::mouthWide | Key::mouthRound | Key::mouthNarrow => Some(18.0),
                Key::mouthForm => Some(10.0),
                Key::mouthSeal => Some(if rising { 32.0 } else { 19.0 }),
                Key::eyeCry => Some(if rising { 6.0 } else { 4.5 }),
                Key::maniac => Some(if rising { 7.2 } else { 4.4 }),
                Key::silly => Some(if rising { 7.0 } else { 4.2 }),
                Key::lovestruck => Some(if rising { 6.6 } else { 3.8 }),
                _ => None,
            };
            current[key] = match rate {
                // Her mouth's own rates come to rest on what they follow within 1e-5 (mouthResponse.ts
                // `stepExponential`); her faces' do not.
                Some(_) if matches!(key, Key::mouthOpen | Key::mouthWide | Key::mouthRound | Key::mouthNarrow | Key::mouthForm | Key::mouthSeal)
                    && (!cur.is_finite() || !tgt.is_finite() || (tgt - cur).abs() <= 1e-5) =>
                {
                    tgt
                }
                Some(rate) => cur + (tgt - cur) * (1.0 - (-rate * h).exp()),
                None => cur + (tgt - cur) * (h * 14.0).min(1.0),
            };
        }
        left -= h;
    }
}
