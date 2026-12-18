//! A standing figure's body (`RigFigureSkeleton`, `RigFigureBody`, `RigStanding`, `RigLegOrder`,
//! and `RigBodyTurnKeyforms` for its legs): bones nested as a Live2D rig nests its rotation
//! deformers, pelvis, abdomen and chest up the spine, thigh, shin and foot down each leg. Every
//! layer does its own deformation first and the bones then carry it. Her soles stay where they
//! were drawn; she shifts her weight from foot to foot, swaying from them as one, the free knee
//! bending in and its heel rising, her skirt trailing her hips and the freer leg drawn over the
//! other. A bust has no ground and builds none of this.

use std::collections::HashMap;

use crate::arm::Arms;
use crate::columns::Column;
use crate::keyform::{self, Bound};
use crate::package::{Atlas, Layer, Part, PartMotion, PartProfile, Playback, TorsoProfile, TurnKey};
use crate::pitch::{self, Pitch, Rotation, Turn};
use crate::shell::smooth;

/// A 2D affine transform: `p' = (a x + c y + tx, b x + d y + ty)` (`Bone`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Bone {
    a: f64,
    b: f64,
    c: f64,
    d: f64,
    tx: f64,
    ty: f64,
}

impl Bone {
    pub(crate) const IDENTITY: Bone = Bone { a: 1.0, b: 0.0, c: 0.0, d: 1.0, tx: 0.0, ty: 0.0 };

    #[cfg(test)]
    pub(crate) fn of(a: f64, b: f64, c: f64, d: f64, tx: f64, ty: f64) -> Bone {
        Bone { a, b, c, d, tx, ty }
    }

    pub(crate) fn apply(&self, p: [f64; 2]) -> [f64; 2] {
        [self.a * p[0] + self.c * p[1] + self.tx, self.b * p[0] + self.d * p[1] + self.ty]
    }

    /// `setRotationAbout`.
    fn rotation(angle: f64, about: [f64; 2]) -> Bone {
        let (s, c) = angle.sin_cos();
        Bone { a: c, b: s, c: -s, d: c, tx: about[0] - (c * about[0] - s * about[1]), ty: about[1] - (s * about[0] + c * about[1]) }
    }

    /// How far it turns what it carries.
    pub(crate) fn angle(&self) -> f64 {
        self.b.atan2(self.a)
    }

    /// `compose`: `p ∘ q`.
    fn compose(p: &Bone, q: &Bone) -> Bone {
        Bone {
            a: p.a * q.a + p.c * q.b,
            b: p.b * q.a + p.d * q.b,
            c: p.a * q.c + p.c * q.d,
            d: p.b * q.c + p.d * q.d,
            tx: p.a * q.tx + p.c * q.ty + p.tx,
            ty: p.b * q.tx + p.d * q.ty + p.ty,
        }
    }

    /// `setSegment`: the drawn segment `p`→`q` onto `from`→`to`, turned and stretched along its own
    /// length only.
    fn segment(p: [f64; 2], q: [f64; 2], from: [f64; 2], to: [f64; 2]) -> Bone {
        let (rx, ry) = (q[0] - p[0], q[1] - p[1]);
        let rest = rx.hypot(ry).max(1e-6);
        let (ux, uy) = (rx / rest, ry / rest);
        let k = (to[0] - from[0]).hypot(to[1] - from[1]) / rest;
        let angle = (to[1] - from[1]).atan2(to[0] - from[0]) - ry.atan2(rx);
        let (sine, cosine) = angle.sin_cos();
        let (s00, s01, s11) = (1.0 + (k - 1.0) * ux * ux, (k - 1.0) * ux * uy, 1.0 + (k - 1.0) * uy * uy);
        let mut out = Bone { a: cosine * s00 - sine * s01, b: sine * s00 + cosine * s01, c: cosine * s01 - sine * s11, d: sine * s01 + cosine * s11, tx: 0.0, ty: 0.0 };
        out.tx = from[0] - (out.a * p[0] + out.c * p[1]);
        out.ty = from[1] - (out.b * p[0] + out.d * p[1]);
        out
    }
}

/// A leg's joints as drawn (`LegRest`); `inward` toward the other leg, +1 for the picture's left.
#[derive(Debug, Clone, Copy, PartialEq)]
struct LegRest {
    hip: [f64; 2],
    knee: [f64; 2],
    ankle: [f64; 2],
    toe: [f64; 2],
    inward: f64,
}

/// The bones' joints as drawn, in canvas pixels (`Rest`); legs `[L, R]`, L on the picture's left.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Rest {
    hips: [f64; 2],
    waist: [f64; 2],
    neck_base: [f64; 2],
    ground_y: f64,
    leg_span: f64,
    legs: [LegRest; 2],
}

/// Every bone's place this frame (`Pose`); legs `[L, R]`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Pose {
    pub(crate) pelvis: Bone,
    pub(crate) abdomen: Bone,
    pub(crate) chest: Bone,
    pub(crate) thigh: [Bone; 2],
    pub(crate) shin: [Bone; 2],
    pub(crate) foot: [Bone; 2],
}

impl Default for Pose {
    fn default() -> Pose {
        let i = Bone::IDENTITY;
        Pose { pelvis: i, abdomen: i, chest: i, thigh: [i; 2], shin: [i; 2], foot: [i; 2] }
    }
}

/// How a layer rides the bones (`Skin`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Skin {
    Pelvis,
    Torso,
    Chest,
    Leg(usize),
}

/// The upper body's lean over the hips at `body` = ±1, radians (`lean`), and the hip shift then,
/// as a share of the leg span (`hipShift`).
const LEAN: f64 = 0.14;
const HIP_SHIFT: f64 = 0.2;
/// `heelLift`: at a full bend the free heel rises this much of the leg span. `legStretch`: the
/// most a bent leg's thigh and shin are drawn longer. `footStretch`: the most a free foot is drawn
/// taller, rising onto its toes. `kneeDrift`: how far in a bent knee comes, clear of the other leg.
const HEEL_LIFT: f64 = 0.1;
const LEG_STRETCH: f64 = 1.05;
const FOOT_STRETCH: f64 = 1.2;
const KNEE_DRIFT: f64 = 0.25;
const ABDOMEN_SHARE: f64 = 0.45;
const KNEE_AT: f64 = 0.45;
const ANKLE_AT: f64 = 0.85;
const KNEE_RANGE: (f64, f64) = (0.25, 0.65);
const ANKLE_RANGE: (f64, f64) = (0.7, 0.97);
const HIP_HALF_WIDTH: f64 = 0.09;
const WAIST_AT: f64 = 0.45;
const JOINT_BLEND: f64 = 0.18;
const KNEE_BLEND: f64 = 0.21;
/// Of the room beside her on her canvas, a full sway may take this much (`swayRoom`).
const SWAY_ROOM: f64 = 0.85;
/// What hangs from the shoulders and neck, carried whole by the chest (`chestRoles`).
const CHEST_ROLES: [&str; 12] = ["handwear", "neckwear", "neck", "collar_front", "collar_back", "collar-front", "collar-back", "hair", "front-hair", "back-hair", "earwear", "headwear"];
/// Below this share of the leg span, a loose part is on a leg (`lowOnLeg`).
const LOW_ON_LEG: f64 = 0.3;

fn clamp01(x: f64) -> f64 {
    x.clamp(0.0, 1.0)
}

/// How far below the joint at `at` a point at `y` is, blended over `band` either side.
fn across(y: f64, at: f64, band: f64) -> f64 {
    smooth((y - (at - band)) / (2.0 * band).max(1e-6))
}

impl Rest {
    /// `figureRest`: the rest skeleton from her anchors, or none for a bust.
    pub(crate) fn of(playback: &Playback) -> Option<Rest> {
        let a = &playback.anchors;
        let ground_y = a.ground_y? as f64;
        let hips = [a.body_pivot.x as f64, a.body_pivot.y as f64];
        let leg_span = (ground_y - hips[1]).max(1.0);
        let neck_base = [a.neck_pivot.x as f64, a.neck_bottom as f64];
        let waist = [hips[0] + (neck_base[0] - hips[0]) * WAIST_AT, hips[1] + (neck_base[1] - hips[1]) * WAIST_AT];
        let joint = |name: &str| a.joint(name).map(|j| [j[0] as f64, j[1] as f64]);
        let leg = |side: &str| {
            let outward = if side == "L" { -1.0 } else { 1.0 };
            let hip = joint(&format!("hip{side}")).map_or([hips[0] + outward * HIP_HALF_WIDTH * leg_span, hips[1]], |j| [j[0], j[1].min(hips[1] + leg_span * 0.2).max(hips[1])]);
            let found = |name: &str, (low, high): (f64, f64)| {
                joint(&format!("{name}{side}")).filter(|j| {
                    let at = (j[1] - hips[1]) / leg_span;
                    at >= low && at <= high
                })
            };
            let (knee, ankle) = match (found("knee", KNEE_RANGE), found("ankle", ANKLE_RANGE)) {
                (Some(k), Some(a)) => (k, a),
                _ => ([hip[0], hips[1] + KNEE_AT * leg_span], [hip[0], hips[1] + ANKLE_AT * leg_span]),
            };
            let toe = joint(&format!("bigToe{side}")).filter(|t| t[1] > ankle[1]).unwrap_or([ankle[0], ground_y]);
            LegRest { hip, knee, ankle, toe, inward: -outward }
        };
        Some(Rest { hips, waist, neck_base, ground_y, leg_span, legs: [leg("L"), leg("R")] })
    }

    /// `solveKnee`: the drawn leg turned onto `hip` and `ankle` and shortened to fit, the knee
    /// drifting inward as it bends; and whether it bent.
    fn knee(leg: &LegRest, hip: [f64; 2], ankle: [f64; 2]) -> ([f64; 2], bool) {
        let (rx, ry) = (leg.ankle[0] - leg.hip[0], leg.ankle[1] - leg.hip[1]);
        let rest_reach = rx.hypot(ry).max(1e-6);
        let (dx, dy) = (ankle[0] - hip[0], ankle[1] - hip[1]);
        let scale = dx.hypot(dy) / rest_reach;
        let (sine, cosine) = (dy.atan2(dx) - ry.atan2(rx)).sin_cos();
        let (kx, ky) = ((leg.knee[0] - leg.hip[0]) * scale, (leg.knee[1] - leg.hip[1]) * scale);
        let mut out = [hip[0] + kx * cosine - ky * sine, hip[1] + kx * sine + ky * cosine];
        let bent = (1.0 - scale * scale).max(0.0).sqrt();
        if bent > 0.0 {
            let thigh = (leg.knee[0] - leg.hip[0]).hypot(leg.knee[1] - leg.hip[1]);
            out[0] += leg.inward * KNEE_DRIFT * thigh * bent;
        }
        (out, bent > 0.0)
    }

    /// `balanceKnee`: a bent knee moved along its leg, keeping how far it drifted in, so its thigh
    /// and shin are shortened alike (one drawn longer than the other reads as a thinner or thicker
    /// leg); neither longer than `LEG_STRETCH`, a knee that drifted too far in for that coming back
    /// out to where both are that long.
    fn balance(leg: &LegRest, hip: [f64; 2], ankle: [f64; 2], knee: [f64; 2]) -> [f64; 2] {
        let thigh = (leg.knee[0] - leg.hip[0]).hypot(leg.knee[1] - leg.hip[1]);
        let shin = (leg.ankle[0] - leg.knee[0]).hypot(leg.ankle[1] - leg.knee[1]);
        let (dx, dy) = (ankle[0] - hip[0], ankle[1] - hip[1]);
        let reach = dx.hypot(dy);
        if !(thigh > 0.0 && shin > 0.0 && reach > 0.0) {
            return knee;
        }
        let (ux, uy) = (dx / reach, dy / reach);
        // The knee's drift off the line from the hip to the ankle, kept.
        let mut off = (knee[0] - hip[0]) * -uy + (knee[1] - hip[1]) * ux;
        // Along the line, where the thigh and the shin are shortened alike.
        let unequal = |along: f64, off: f64| along.hypot(off) / thigh - (reach - along).hypot(off) / shin;
        let (mut low, mut high) = (0.0, reach);
        for _ in 0..60 {
            let mid = (low + high) / 2.0;
            if unequal(mid, off) < 0.0 {
                low = mid;
            } else {
                high = mid;
            }
        }
        let mut along = (low + high) / 2.0;
        if along.hypot(off) > thigh * LEG_STRETCH {
            let (t, k) = (thigh * LEG_STRETCH, shin * LEG_STRETCH);
            along = if reach >= t + k { reach * t / (t + k) } else { (reach * reach + t * t - k * k) / (2.0 * reach) };
            // `Math.sign`: 0 stays 0.
            off = if off == 0.0 { 0.0 } else { off.signum() } * (t * t - along * along).max(0.0).sqrt();
        }
        [hip[0] + ux * along - uy * off, hip[1] + uy * along + ux * off]
    }

    /// `solveFigurePose`: this frame's bones for a sway of `body`, standing on her ground.
    pub(crate) fn solve(&self, body: f64, tilt: f64, bend: [f64; 2]) -> Pose {
        let body = body.clamp(-1.0, 1.0);
        // The pelvis tilts about the hips and moves over the feet; a leg reaches no further than
        // drawn, so the hips sink.
        let mut out = Pose { pelvis: Bone::rotation(tilt, self.hips), ..Pose::default() };
        out.pelvis.tx += body * HIP_SHIFT * self.leg_span;
        let mut sink: f64 = 0.0;
        for leg in &self.legs {
            let hip = out.pelvis.apply(leg.hip);
            let reach = (leg.ankle[0] - leg.hip[0]).hypot(leg.ankle[1] - leg.hip[1]);
            let dx = hip[0] - leg.ankle[0];
            sink = sink.max(leg.ankle[1] - hip[1] - (reach * reach - dx * dx).max(0.0).sqrt());
        }
        out.pelvis.ty += sink;
        // The upper body leans the way of the sway, less the pelvis' own tilt.
        let leaning = body * LEAN;
        out.abdomen = Bone::compose(&out.pelvis, &Bone::rotation(leaning * ABDOMEN_SHARE - tilt, self.hips));
        out.chest = Bone::compose(&out.abdomen, &Bone::rotation(leaning * (1.0 - ABDOMEN_SHARE), self.waist));
        for (i, leg) in self.legs.iter().enumerate() {
            // A free leg rises onto its toes: seen from the front its foot shows taller from its
            // toes up to the lifted ankle, but a shoe drawn that much taller reads as a longer
            // shoe, so it stretches `FOOT_STRETCH` at most; the knee bends for the whole lift.
            let toe_to_ankle = (leg.ankle[0] - leg.toe[0]).hypot(leg.ankle[1] - leg.toe[1]);
            let lift = (bend[i].max(0.0) * HEEL_LIFT * self.leg_span).min(toe_to_ankle * 0.6);
            let foot_lift = lift.min(toe_to_ankle * (FOOT_STRETCH - 1.0));
            let foot = if foot_lift > 0.0 && toe_to_ankle > 1.0 { Bone::segment(leg.toe, leg.ankle, leg.toe, [leg.ankle[0], leg.ankle[1] - foot_lift]) } else { Bone::IDENTITY };
            let hip = out.pelvis.apply(leg.hip);
            let ankle = foot.apply(leg.ankle);
            let knee = match Rest::knee(leg, hip, [ankle[0], ankle[1] - (lift - foot_lift)]) {
                (knee, true) => Rest::balance(leg, hip, ankle, knee),
                (knee, false) => knee,
            };
            out.thigh[i] = Bone::segment(leg.hip, leg.knee, hip, knee);
            out.shin[i] = Bone::segment(leg.knee, leg.ankle, knee, ankle);
            out.foot[i] = foot;
        }
        out
    }

    /// `bonesAt`: the bones a point drawn at height `y` rides, and their weights (summing to 1).
    fn bones(&self, skin: Skin, pose: &Pose, y: f64) -> ([(Bone, f64); 4], usize) {
        let mut out = [(Bone::IDENTITY, 0.0); 4];
        let mut n = 0;
        let mut add = |bone: Bone, weight: f64| {
            if weight > 1e-6 {
                out[n] = (bone, weight);
                n += 1;
            }
        };
        match skin {
            Skin::Chest => add(pose.chest, 1.0),
            Skin::Pelvis => add(pose.pelvis, 1.0),
            Skin::Torso => {
                // Above the waist the chest, down to the hips the abdomen, below them the pelvis.
                let below_waist = across(y, self.waist[1], ((self.waist[1] - self.neck_base[1]) * JOINT_BLEND).max(1.0));
                let below_hips = across(y, self.hips[1], ((self.hips[1] - self.waist[1]) * JOINT_BLEND).max(1.0));
                add(pose.chest, 1.0 - below_waist);
                add(pose.abdomen, below_waist * (1.0 - below_hips));
                add(pose.pelvis, below_waist * below_hips);
            }
            Skin::Leg(i) => {
                let leg = &self.legs[i];
                let thigh = (leg.knee[1] - leg.hip[1]).max(1.0);
                let shin = (leg.ankle[1] - leg.knee[1]).max(1.0);
                // The top of the leg's drawing, above its hip joint, is still on the pelvis.
                let on_leg = across(y, leg.hip[1], (thigh * JOINT_BLEND * 0.5).max(1.0));
                let below_knee = across(y, leg.knee[1], thigh.min(shin) * KNEE_BLEND);
                let below_ankle = across(y, leg.ankle[1], shin * JOINT_BLEND * 0.5);
                add(pose.pelvis, 1.0 - on_leg);
                add(pose.thigh[i], on_leg * (1.0 - below_knee));
                add(pose.shin[i], on_leg * below_knee * (1.0 - below_ankle));
                add(pose.foot[i], on_leg * below_knee * below_ankle);
            }
        }
        (out, n)
    }

    /// `skinFigurePoint`: a point done with its own deformation, carried by the bones it rides as
    /// drawn at `rest_y`.
    pub(crate) fn skin(&self, p: [f64; 2], rest_y: f64, skin: Skin, pose: &Pose) -> [f64; 2] {
        let (bones, n) = self.bones(skin, pose, rest_y);
        bones[..n].iter().fold([0.0, 0.0], |acc, (bone, w)| {
            let q = bone.apply(p);
            [acc[0] + q[0] * w, acc[1] + q[1] * w]
        })
    }

    /// `figureSwayReach`: the share of the full sway she has room for on her canvas, so that at a
    /// full lean the top of her drawing comes no nearer its edge than the room there allows.
    fn reach(&self, playback: &Playback) -> f64 {
        let (mut left, mut right, mut top) = (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY);
        for l in playback.layers.iter().filter(|l| l.w > 0.0 && l.h > 0.0) {
            let [x, y, w, _] = l.rect();
            (left, right, top) = (left.min(x), right.max(x + w), top.min(y));
        }
        if !left.is_finite() {
            return 1.0;
        }
        let room = left.min(playback.pixel_canvas.width as f64 - right).max(0.0) * SWAY_ROOM;
        let travel = HIP_SHIFT * self.leg_span + LEAN.tan() * (self.hips[1] - top).max(0.0);
        if travel > 0.0 { (room / travel).min(1.0) } else { 1.0 }
    }

    /// `bindFigureSkin`: a skirt rides the pelvis, a leg's clothing its own leg, the body's
    /// clothing the spine, and the head, hair, arms and what hangs at the neck the chest.
    fn bind(&self, layer: &Layer) -> Skin {
        let [x, y, w, h] = layer.rect();
        let role = layer.role.as_str();
        let by_x = || if x + w / 2.0 < self.hips[0] { 0 } else { 1 };
        if layer.head() || CHEST_ROLES.contains(&role) {
            return Skin::Chest;
        }
        match role {
            "bottomwear" => Skin::Pelvis,
            "legwear" | "footwear" => Skin::Leg(match layer.side.as_deref() {
                Some("L") => 0,
                Some("R") => 1,
                _ => by_x(),
            }),
            // A coat hangs from the shoulders however low a piece of it lies.
            "topwear" => Skin::Torso,
            // Anything else low on her (a buckle, a garter) is on the leg it sits over.
            _ if (y + h / 2.0 - self.hips[1]) / self.leg_span > LOW_ON_LEG => Skin::Leg(by_x()),
            _ => Skin::Torso,
        }
    }
}

/// Her stance this frame (`RigStanding.Frame`): how far her skirt trails her hips, her pelvis'
/// tilt, and how bent each knee is, `[L, R]`.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Stance {
    skirt_swing: f64,
    /// How far her hem is still up over hips that dropped under it (below them, negative).
    skirt_lift: f64,
    pelvis_tilt: f64,
    pub(crate) bend: [f64; 2],
}

#[derive(Debug, Clone, Copy, Default)]
struct Spring {
    value: f64,
    velocity: f64,
}

impl Spring {
    fn step(&mut self, target: f64, dt: f64, frequency: f64, damping: f64) {
        let omega = std::f64::consts::TAU * frequency;
        self.velocity += (-omega * omega * (self.value - target) - 2.0 * damping * omega * self.velocity) * dt;
        self.value += self.velocity * dt;
    }
}

/// A floating figure (`RigFigureFloat`, figureFloat.ts): the upper body leads, swaying as the
/// chest goes, and what is below hangs from it. The hips trail the chest on a spring and
/// overshoot; each leg is a pendulum on its hip; the knee of the leg the sway leaves behind bends,
/// its shin seen shorter and its foot drawn up. Nothing is planted.
#[derive(Debug, Clone, Default)]
struct Float {
    hips: Swing,
    legs: [Swing; 2],
    knees: [Swing; 2],
    settled: bool,
}

/// `RigFigureFloat.Spring`: a spring with an extra push.
#[derive(Debug, Clone, Copy, Default)]
struct Swing {
    value: f64,
    velocity: f64,
}

impl Swing {
    /// `step`: toward `target` with `push` besides; its acceleration.
    fn step(&mut self, target: f64, push: f64, dt: f64, frequency: f64, damping: f64) -> f64 {
        let omega = std::f64::consts::TAU * frequency;
        let acceleration = -omega * omega * (self.value - target) - 2.0 * damping * omega * self.velocity + push;
        self.velocity += acceleration * dt;
        self.value += self.velocity * dt;
        acceleration
    }
}

/// `sway`, `hipFrequency`, `hipDamping`, `legFrequency`, `legDamping`, `legReach`, `kneeFold`,
/// `kneeTurn`, `kneeFrequency`, `kneeDamping`.
const FLOAT_SWAY: f64 = 0.05;
const FLOAT_HIP: (f64, f64) = (1.0, 0.4);
const FLOAT_LEG: (f64, f64) = (0.9, 0.3);
const FLOAT_LEG_REACH: f64 = 0.3;
const FLOAT_KNEE_FOLD: f64 = 0.35;
const FLOAT_KNEE_TURN: f64 = 0.15;
const FLOAT_KNEE: (f64, f64) = (1.6, 0.6);

impl Float {
    fn chest_x(rest: &Rest, body: f64) -> f64 {
        body.clamp(-1.0, 1.0) * FLOAT_SWAY * rest.leg_span
    }

    /// Steps the hips, legs and knees after the chest moved to its sway at `body`; without her
    /// `physics` they are where the sway puts them at once (`figureFloat.ts` `!dynamic`).
    fn step(&mut self, rest: &Rest, dt: f64, body: f64, physics: bool) {
        let chest = Float::chest_x(rest, body);
        let sway = body.clamp(-1.0, 1.0);
        // The leg the sway leaves behind folds back at the knee.
        let fold = [sway.max(0.0), (-sway).max(0.0)];
        if !physics || !self.settled || dt.is_nan() || dt <= 0.0 {
            // Settled from its first step with time in it (the Mac's first frame always has some),
            // or one without her physics.
            let settled = self.settled || dt > 0.0 || !physics;
            *self = Float { hips: Swing { value: chest, velocity: 0.0 }, knees: fold.map(|f| Swing { value: f, velocity: 0.0 }), settled, ..Float::default() };
            return;
        }
        let acceleration = self.hips.step(chest, 0.0, dt, FLOAT_HIP.0, FLOAT_HIP.1);
        // A pendulum on a moving pivot: the hips' acceleration swings it the other way.
        let length = rest.leg_span.max(1.0);
        for ((leg, knee), fold) in self.legs.iter_mut().zip(&mut self.knees).zip(fold) {
            leg.step(0.0, -acceleration / length, dt, FLOAT_LEG.0, FLOAT_LEG.1);
            leg.value = leg.value.clamp(-FLOAT_LEG_REACH, FLOAT_LEG_REACH);
            knee.step(fold, 0.0, dt, FLOAT_KNEE.0, FLOAT_KNEE.1);
        }
    }

    /// The bones at a sway of `body`.
    fn pose(&self, rest: &Rest, body: f64) -> Pose {
        let chest_x = Float::chest_x(rest, body);
        let lean = body.clamp(-1.0, 1.0) * LEAN;
        // The chest sways and leans; the spine below bends to where the hips trail: at rest,
        // plumb under the chest.
        let mut chest = Bone::rotation(lean, rest.neck_base);
        chest.tx += chest_x;
        let spine = (rest.hips[1] - rest.waist[1]).max(1.0);
        let leaned_hips = chest_x - (rest.hips[1] - rest.neck_base[1]) * lean.sin();
        let abdomen = Bone::compose(&chest, &Bone::rotation(-(self.hips.value - leaned_hips) / spine, rest.waist));
        let mut out = Pose { chest, abdomen, pelvis: abdomen, ..Pose::default() };
        for (i, leg) in rest.legs.iter().enumerate() {
            let thigh = Bone::compose(&out.pelvis, &Bone::rotation(self.legs[i].value, leg.hip));
            // The shin folds back: seen shorter from the knee, its foot turned out a little.
            let fold = self.knees[i].value.clamp(0.0, 1.0);
            let outward = -leg.inward;
            let (dx, dy) = ((leg.ankle[0] - leg.knee[0]) * (1.0 - FLOAT_KNEE_FOLD * fold), (leg.ankle[1] - leg.knee[1]) * (1.0 - FLOAT_KNEE_FOLD * fold));
            let (s, c) = (outward * FLOAT_KNEE_TURN * fold).sin_cos();
            let ankle = [leg.knee[0] + dx * c - dy * s, leg.knee[1] + dx * s + dy * c];
            let shin = Bone::compose(&thigh, &Bone::segment(leg.knee, leg.ankle, leg.knee, ankle));
            (out.thigh[i], out.shin[i], out.foot[i]) = (thigh, shin, shin);
        }
        out
    }
}

/// `SKIRT_MAX_SWING`: the hem trails at most this share of the skirt's length, easing into it.
const SKIRT_MAX_SWING: f64 = 0.3;
/// `SKIRT_MAX_LIFT`, `SKIRT_BELL`: the hem is lifted over dropping hips at most this share of the
/// skirt's length, and belled out this many times as much across.
const SKIRT_MAX_LIFT: f64 = 0.08;
const SKIRT_BELL: f64 = 1.5;
/// `STANDING_HEAD_ROLL`: her head tips this much `angleZ` with her weight shift at a full lean.
pub const HEAD_ROLL: f64 = 0.7;
/// `STANDING_IDLE_SHARE`: what idles a standing figure takes this share of her full range; what
/// she is directed to do keeps all of it.
pub const IDLE_SHARE: f64 = 0.25;
/// `STANDING_IDLE_ROLL_SHARE`: and her head rolls this share as she looks about on her own.
pub const IDLE_ROLL_SHARE: f64 = 0.35;

/// `standingWeightShift`: she holds a lean for seconds at a time, moving off it over 1.4 s; a
/// held lean glides 12% further over the hold; the very first move starts from standing straight.
pub fn weight_shift(time: f64) -> f64 {
    const HOLDS: [f64; 6] = [7.5, 5.5, 9.0, 6.5, 8.0, 6.0];
    const LEANS: [f64; 6] = [0.55, 0.5, 0.45, 0.6, 0.42, 0.52];
    const MOVE: f64 = 1.4;
    const GLIDE: f64 = 0.12;
    let cycle: f64 = HOLDS.iter().sum();
    let t = if time.is_finite() { time.rem_euclid(cycle) } else { 0.0 };
    let lean = |i: isize| {
        let n = i.rem_euclid(HOLDS.len() as isize) as usize;
        if n.is_multiple_of(2) { LEANS[n] } else { -LEANS[n] }
    };
    let mut start = 0.0;
    for (i, hold) in HOLDS.iter().enumerate() {
        let end = start + hold;
        if t < end || i == HOLDS.len() - 1 {
            let i = i as isize;
            let u = clamp01((t - start) / MOVE);
            let eased = u * u * (3.0 - 2.0 * u);
            let from = if time < HOLDS[0] { 0.0 } else { lean(i - 1) * (1.0 + GLIDE) };
            let held = clamp01((t - start - MOVE) / (hold - MOVE).max(0.1));
            let glided = lean(i) * GLIDE * held * held * (3.0 - 2.0 * held);
            return from + (lean(i) - from) * eased + glided;
        }
        start = end;
    }
    0.0
}

/// A skirt hanging from the waist (`RigStanding.Skirt`).
#[derive(Debug, Clone, Copy, PartialEq)]
struct Skirt {
    top_y: f64,
    bottom_y: f64,
    center_x: f64,
}

impl Skirt {
    /// `applySkirtTrail`: its own trail behind the hips; it swings about the waist, the hem going
    /// aside and tipping with it, held short of a third of its length.
    /// Left up over hips that dropped (`lift`), the hem is lifted and belled out by the air under
    /// it; as they come up it hangs straighter.
    fn trail(&self, p: [f64; 2], rest: [f64; 2], swing: f64, lift: f64) -> [f64; 2] {
        let length = (self.bottom_y - self.top_y).max(1.0);
        let along = clamp01((rest[1] - self.top_y) / length);
        let most = SKIRT_MAX_SWING * length;
        let swing = most * (swing / most).tanh();
        let mut out = [p[0] + swing * along * along, p[1] - (rest[0] - self.center_x) * (swing / length) * along];
        if lift != 0.0 {
            let most = SKIRT_MAX_LIFT * length;
            let lift = most * (lift / most).tanh();
            out[1] -= lift * along * along;
            out[0] += (rest[0] - self.center_x) * (lift / length) * SKIRT_BELL * along * along;
        }
        out
    }
}

/// Which leg's layers are drawn over the other's (`RigLegOrder`): the freer leg, once it is
/// clearly freer, trading places only among the places the legs' layers hold in the stack.
#[derive(Debug, Clone, PartialEq)]
struct LegOrder {
    slots: Vec<usize>,
    sides: Vec<usize>,
    front: Option<usize>,
}

/// `LEAD`: the freer leg comes over once it bends this much more.
const LEG_LEAD: f64 = 0.02;

impl LegOrder {
    /// Each leg's legwear and footwear, and what is held on them (`hosts`: the layer each is held
    /// on, whether it hangs from it or stands with it). A leg or a shoe its package gives no side
    /// is on the side it is drawn on, of her hips' middle (`hips_x`), as it stands
    /// (`RigStanding.bind`).
    fn of(layers: &[Layer], hips_x: f64, hosts: &[(usize, usize)]) -> Option<LegOrder> {
        // By name, as the reference player has it: of two layers of one name, the later's.
        let mut by_name = HashMap::new();
        for layer in layers.iter().filter(|l| l.role == "legwear" || l.role == "footwear") {
            let side = match layer.side.as_deref() {
                Some("L") => 0,
                Some("R") => 1,
                _ => {
                    let [x, _, w, _] = layer.rect();
                    usize::from(x + w / 2.0 >= hips_x)
                }
            };
            by_name.insert(layer.name.as_str(), side);
        }
        let leg = |i: usize| by_name.get(layers[i].name.as_str()).copied();
        let (mut slots, mut sides) = (Vec::new(), Vec::new());
        for i in 0..layers.len() {
            let host = hosts.iter().find(|(l, _)| *l == i).map(|(_, h)| *h);
            if let Some(side) = leg(i).or_else(|| host.and_then(leg)) {
                slots.push(i);
                sides.push(side);
            }
        }
        (sides.contains(&0) && sides.contains(&1)).then_some(LegOrder { slots, sides, front: None })
    }

    fn step(&mut self, bend: [f64; 2]) {
        if bend[0] - bend[1] > LEG_LEAD {
            self.front = Some(0);
        } else if bend[1] - bend[0] > LEG_LEAD {
            self.front = Some(1);
        }
    }

    /// The layers in the order to draw them, the front leg's over the other's.
    fn order(&self, count: usize) -> Option<Vec<usize>> {
        let front = self.front?;
        let mut ordered: Vec<usize> = (0..count).collect();
        let mut slot = 0;
        for side in [1 - front, front] {
            for (i, own) in self.sides.iter().enumerate() {
                if *own == side {
                    ordered[self.slots[slot]] = self.slots[i];
                    slot += 1;
                }
            }
        }
        Some(ordered)
    }
}

/// `BODY_KEY_YAW`: the turn her body keys were drawn at.
const KEY_YAW: f64 = 20.0 * std::f64::consts::PI / 180.0;
/// `BODY_TURN_SHARE`: a bust's keys show this share of her torso's turn.
pub(crate) const BUST_TURN_SHARE: f64 = 0.5;

/// `bodyTurnKeyFamily`: which body key a layer turns with; none for the head and what is not of her body's own.
fn body_family(layer: &Layer) -> Option<String> {
    if layer.group.as_deref() != Some("body") {
        return None;
    }
    let side = layer.side.as_deref().filter(|s| !s.is_empty());
    match (layer.role.as_str(), side) {
        ("handwear", Some(side)) => Some(format!("arm:{side}")),
        ("handwear" | "collar-front" | "collar-back", _) => Some("topwear".into()),
        (role @ ("legwear" | "footwear"), Some(side)) => Some(format!("{role}:{side}")),
        (role @ ("neck" | "topwear" | "bottomwear" | "legwear" | "footwear"), _) => Some(role.into()),
        _ => None,
    }
}

/// The key `bindBodyTurnKeyform` takes for a layer: its piece's own where one was measured (format §5.14.5), its side's,
/// else both's. Every key is read on a bust; standing, only her legs' and shoes' (`playbackBodyKeys`).
fn family_key<'a>(keys: &'a HashMap<String, TurnKey>, layer: &Layer, standing: bool) -> Option<&'a TurnKey> {
    let family = body_family(layer)?;
    let key = |name: &str| if standing && !of_her_legs(name) { None } else { keys.get(name) };
    layer.own_key.as_deref().and_then(key).or_else(|| key(&family)).or_else(|| key(family.split(':').next()?))
}

/// Whether a layer turns by a body key (`Boolean(bodyTurnKeyform)`).
pub(crate) fn turns_by_key(playback: &Playback, layer: &Layer) -> bool {
    let Some(keys) = &playback.body_turn_keyforms else { return false };
    let standing = playback.anchors.ground_y.is_some();
    let thigh = || layer.side.as_deref().is_some_and(|s| layer.role == "legwear" && keys.contains_key(&format!("thigh:{s}")));
    family_key(keys, layer, standing).is_some() || (standing && layer.group.as_deref() == Some("body") && thigh())
}

/// `bindBodyTurnKeyform` on a bust: a layer's key at `points`, a sleeve's sewn to her torso's (`sewnToTorso`).
pub(crate) fn bust_key(playback: &Playback, layer: &Layer, points: &[[f32; 2]]) -> Option<Bound> {
    let keys = playback.body_turn_keyforms.as_ref().filter(|_| playback.anchors.ground_y.is_none())?;
    let mut bound = keyform::bind(family_key(keys, layer, false)?, points);
    if let Some(family) = body_family(layer)
        && let Some(side) = family.strip_prefix("arm:")
        && let Some(torso) = keys.get("topwear")
    {
        bound.sew(&keyform::bind(torso, points), &sewn(points, side));
    }
    Some(bound)
}

/// `sewnToTorso`'s weights: how much of its own key a sleeve takes at each point, none at the shoulder it is sewn on
/// (the top `SHOULDER_SEAM` of its height) and on the side it hangs against her torso by (`INNER_SIDE` of its width).
fn sewn(points: &[[f32; 2]], side: &str) -> Vec<f64> {
    let (mut x0, mut x1, mut y0, mut y1) = (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY);
    for [x, y] in points.iter().map(|p| p.map(f64::from)) {
        (x0, x1, y0, y1) = (x0.min(x), x1.max(x), y0.min(y), y1.max(y));
    }
    let (seam, inner) = (((y1 - y0) * 0.2).max(1.0), ((x1 - x0) * 0.35).max(1.0));
    points
        .iter()
        .map(|p| {
            let [x, y] = p.map(f64::from);
            // Her left arm hangs against her torso by its right (sides are the picture's).
            let from_inner = if side == "L" { x1 - x } else { x - x0 };
            smooth((y - y0) / seam) * smooth(from_inner / inner)
        })
        .collect()
}

/// How far through its keyed turn her body is, from her torso's `yaw` (`bodyTurnAmount`): `share` of the torso's turn,
/// which a standing figure's legs show all of.
pub(crate) fn key_amount(yaw: f64, activation: f64, share: f64) -> f64 {
    if yaw.abs() <= 1e-7 {
        return 0.0;
    }
    (yaw.sin().atan2(yaw.cos()) / KEY_YAW * share).clamp(-1.0, 1.0) * activation
}

/// `bindBodyTurnKeyform` for what a standing figure turns by key (`playbackBodyKeys`): her shoes,
/// each by its piece's own key or its own where one was measured, else with both; the rest of her turns on the
/// torso's cylinder. Her legs are left to `from_sole`.
fn body_key(keys: &HashMap<String, TurnKey>, layer: &Layer, rest: &[[f32; 2]]) -> Option<Bound> {
    if layer.group.as_deref() != Some("body") || layer.role != "footwear" {
        return None;
    }
    let family = layer.side.as_deref().filter(|s| !s.is_empty()).map_or("footwear".to_string(), |s| format!("footwear:{s}"));
    // A piece that follows its own key takes it where one was measured (format §5.14.5).
    let own = own_key(keys, layer);
    own.or_else(|| keys.get(&family)).or_else(|| keys.get("footwear")).map(|k| keyform::bind(k, rest))
}

/// The key of its own a layer's piece follows (format §5.14.5), where one was measured and a standing
/// figure keeps it (`playbackBodyKeys`: `/^(thigh|shin|legwear|footwear)\b/`, her legs' and shoes').
fn own_key<'a>(keys: &'a HashMap<String, TurnKey>, layer: &Layer) -> Option<&'a TurnKey> {
    let name = layer.own_key.as_deref()?;
    if of_her_legs(name) { keys.get(name) } else { None }
}

/// `/^(thigh|shin|legwear|footwear)\b/`.
fn of_her_legs(name: &str) -> bool {
    ["thigh", "shin", "legwear", "footwear"]
        .iter()
        .any(|prefix| name.strip_prefix(prefix).is_some_and(|rest| !rest.chars().next().is_some_and(|c| c.is_ascii_alphanumeric() || c == '_')))
}

/// `fromSole`: a standing leg with a key (its thigh's, else its own) turns as one from its sole:
/// its top goes with the torso's cylinder (it lies inside her skirt), the share falling straight
/// down the leg to nothing at the ground, the leg leaning over its planted foot. Its keys are not
/// used: fitted to turned pictures that redraw her stance, they send her hip one way and her shin
/// the other, and the knee buckles in (d834dc22a, 512c58b37). Each point's share.
fn from_sole(keys: &HashMap<String, TurnKey>, layer: &Layer, rest: &[[f32; 2]], hip_y: f64, ground_y: f64) -> Option<Vec<f64>> {
    if layer.group.as_deref() != Some("body") || layer.role != "legwear" {
        return None;
    }
    let side = layer.side.as_deref().filter(|s| !s.is_empty());
    let own = own_key(keys, layer).or_else(|| side.and_then(|s| keys.get(&format!("legwear:{s}")))).or_else(|| keys.get("legwear"));
    side.and_then(|s| keys.get(&format!("thigh:{s}"))).or(own)?;
    let span = (ground_y - hip_y).max(1.0);
    Some(rest.iter().map(|p| ((ground_y - p[1] as f64) / span).clamp(0.0, 1.0)).collect())
}

/// `RigPartSplit.maxAreaShare`: a dangling piece this small is cut out to a layer of its own.
const CUT_OUT_SHARE: f64 = 0.03;
/// `LAG_REACH`: a region's lag gives out softly at this share of its length.
const LAG_REACH: f64 = 0.02;

/// One region of a layer that sways, and the spring it takes its lag from (`RigPartSway.Binding`).
#[derive(Debug, Clone, Copy, PartialEq)]
struct Sway {
    spring: usize,
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
    anchor_y: f64,
    gain: f64,
}

impl Sway {
    /// `RigPartSway.bind`: the regions of `layer` that sway, from the parts drawn in it with other
    /// drawing; a small dangling piece is cut out and swings on its own instead (`cutsOut`).
    fn bind(profile: Option<&PartProfile>, layer: &str, canvas: f64) -> Vec<Sway> {
        let cuts_out = |p: &Part| p.motion == PartMotion::Dangle && ((p.bounds[2] - p.bounds[0]) * (p.bounds[3] - p.bounds[1])) as f64 <= CUT_OUT_SHARE * canvas;
        let Some(profile) = profile else { return Vec::new() };
        profile
            .parts
            .iter()
            .enumerate()
            .filter(|(_, p)| p.valid() && p.layer.as_deref() == Some(layer) && !p.separate && p.motion != PartMotion::Rigid && !cuts_out(p))
            .filter(|(_, p)| p.bounds[2] > p.bounds[0] && p.bounds[3] > p.bounds[1])
            .map(|(spring, p)| {
                let b: Vec<f64> = p.bounds.iter().map(|v| *v as f64).collect();
                // `swayGain`: a hem's far end swings further than its bone moves, more for a ribbon,
                // less as it gets heavier.
                let gain = match p.motion {
                    PartMotion::Flutter => 2.6,
                    PartMotion::Dangle => 2.2,
                    _ => 1.8,
                } * (1.2 - 0.4 * p.weight as f64);
                Sway { spring, x0: b[0], y0: b[1], x1: b[2], y1: b[3], anchor_y: (p.anchor[1] as f64).clamp(b[1], b[3]), gain }
            })
            .collect()
    }

    /// `swayShare`: none at the anchor, all at the far end, fading out at its sides.
    fn share(&self, x: f64, y: f64) -> f64 {
        if y <= self.anchor_y {
            return 0.0;
        }
        let feather = ((self.x1 - self.x0) * 0.12).max(1.0);
        let across = smooth((x - self.x0 + feather) / (2.0 * feather)).min(smooth((self.x1 + feather - x) / (2.0 * feather)));
        if across <= 0.0 {
            return 0.0;
        }
        let along = ((y - self.anchor_y) / (self.y1 - self.anchor_y).max(1.0)).min(1.0);
        let below = if y > self.y1 { smooth(1.0 - (y - self.y1) / feather) } else { 1.0 };
        across * along.powf(1.5) * below
    }
}

/// The bone a part's anchor rides (`RigPartSway.bone`): the head, neck and arms hang from the chest.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Carrier {
    Pelvis,
    Abdomen,
    Chest,
    Thigh(usize),
    Shin(usize),
    Foot(usize),
}

impl Carrier {
    fn of(bone: Option<&str>) -> Carrier {
        match bone {
            Some("hips") => Carrier::Pelvis,
            Some("waist") => Carrier::Abdomen,
            Some("thighL") => Carrier::Thigh(0),
            Some("thighR") => Carrier::Thigh(1),
            Some("shinL") => Carrier::Shin(0),
            Some("shinR") => Carrier::Shin(1),
            Some("footL") => Carrier::Foot(0),
            Some("footR") => Carrier::Foot(1),
            _ => Carrier::Chest,
        }
    }

    fn bone(self, pose: &Pose) -> Bone {
        match self {
            Carrier::Pelvis => pose.pelvis,
            Carrier::Abdomen => pose.abdomen,
            Carrier::Chest => pose.chest,
            Carrier::Thigh(i) => pose.thigh[i],
            Carrier::Shin(i) => pose.shin[i],
            Carrier::Foot(i) => pose.foot[i],
        }
    }
}

/// A swaying part's spring, trailing where its bone carries its anchor (`RigPartSway.Spring`).
#[derive(Debug, Clone, Copy, PartialEq)]
struct Lag {
    carrier: Carrier,
    anchor: [f64; 2],
    frequency: f64,
    damping: f64,
    reach: f64,
    at: Option<[f64; 2]>,
    velocity: [f64; 2],
    lag: [f64; 2],
}

impl Lag {
    fn of(part: &Part) -> Option<Lag> {
        if part.motion == PartMotion::Rigid || part.separate || !part.valid() {
            return None;
        }
        let (stiffness, weight) = (part.stiffness as f64, part.weight as f64);
        let flutter = part.motion == PartMotion::Flutter;
        Some(Lag {
            carrier: Carrier::of(part.bone.as_deref()),
            anchor: [part.anchor[0] as f64, part.anchor[1] as f64],
            frequency: (0.9 + 1.1 * stiffness) * if flutter { 0.8 } else { 1.0 },
            damping: if flutter { 0.18 } else { 0.28 } + 0.3 * stiffness + 0.12 * weight,
            reach: (LAG_REACH * (part.bounds[3] - part.anchor[1]) as f64).max(1.0),
            at: None,
            velocity: [0.0; 2],
            lag: [0.0; 2],
        })
    }

    /// `PartSways.step`: toward where the bones carry its anchor now, its lag giving out softly.
    /// What hangs free is thrown by a lean as by a sway: its anchor goes where her trunk's lean
    /// has it too (`lean`, once one is thrown). Without her `physics` it is at its target, and
    /// starts from there when she has it again (`partSway.ts`: `settled` as it is set).
    fn step(&mut self, pose: &Pose, dt: Option<f64>, lean: Option<&Pitch>, physics: bool) {
        let dt = dt.filter(|_| physics);
        let target = self.carrier.bone(pose).apply(self.anchor);
        let target = lean.map_or(target, |p| p.carry_point(target, pitch::Kind::Trunk, self.anchor));
        let at = match (self.at, dt) {
            (Some(at), Some(dt)) => {
                let omega = std::f64::consts::TAU * self.frequency;
                let mut at = at;
                for i in 0..2 {
                    self.velocity[i] += (-omega * omega * (at[i] - target[i]) - 2.0 * self.damping * omega * self.velocity[i]) * dt;
                    at[i] += self.velocity[i] * dt;
                }
                at
            }
            _ => {
                self.velocity = [0.0; 2];
                target
            }
        };
        // It starts from its first step with time in it (the Mac's first frame always has some), or
        // one without her physics.
        self.at = (self.at.is_some() || dt.is_some() || !physics).then_some(at);
        let (x, y) = (at[0] - target[0], at[1] - target[1]);
        let lag = x.hypot(y);
        let keep = if lag > 0.0 { self.reach * (lag / self.reach).tanh() / lag } else { 1.0 };
        self.lag = [x * keep, y * keep];
    }
}

/// Her standing body, kept from frame to frame (`RigFigureBody` with its `RigStanding`).
#[derive(Debug, Clone)]
pub struct Body {
    rest: Rest,
    pub(crate) pose: Pose,
    /// The share of the full sway her canvas has room for.
    reach: f64,
    /// A floating figure's springs (`figureStance: "float"`); a standing one has none.
    float: Option<Float>,
    stance: Stance,
    skirt: Spring,
    knees: [Spring; 2],
    skirt_tuning: (f64, f64),
    /// Each layer's bones, skirt and body key.
    skins: Vec<Skin>,
    /// The middle of each layer carried whole (`carried_whole`), where its bones and her lean take it.
    middles: Vec<Option<[f64; 2]>>,
    skirts: Vec<Option<Skirt>>,
    keys: Vec<Option<Bound>>,
    /// Each standing leg's share of the torso's cylinder, point by point (`fromSole`).
    soles: Vec<Option<Vec<f64>>>,
    legs: Option<LegOrder>,
    /// Each layer's swaying regions, and each part's spring by its place in the profile.
    sways: Vec<Vec<Sway>>,
    lags: Vec<Option<Lag>>,
    arms: Arms,
    /// Her lean toward you or away (`figurePitch`), and how each layer takes it.
    pitch: Option<Pitch>,
    kinds: Vec<pitch::Kind>,
    /// Her directed turn as her hips, arms and hem come after her chest (`figureTurn`), and how
    /// much of her torso's turn shows.
    turn: Option<Turn>,
    turn_shown: f64,
    /// How her lean carries her head while her physics steps (`carryHead`'s lean in `stepJelly`):
    /// as asked this step on her bones as her last stance left them, before her parts came after it.
    head_lean: Option<pitch::Carry>,
    /// Her lean, turn and parts' lags as asked this step, before her parts came after them: what
    /// carries her hair's roots (`writeHairRootMotion`, between `prepareHeadFrame` and
    /// `stepParts`). Kept only with her physics, which alone writes them.
    roots: Option<Asked>,
    /// Whether `ask` has asked her lean and turn for the step coming.
    asked: bool,
    /// How far her hem has got down after hips that dropped.
    fall: Spring,
    /// Each limb's own column in her turn (`figureColumns`).
    columns: Vec<Option<Column>>,
    /// Steps left that settle her skirt, knees and hem (standing.ts `settling`) and each part's sway (partSway.ts
    /// `settling`) where her pose holds them: a package taken in place of another has her bones posed only after its
    /// first step (`settle_next`).
    settling: u8,
}

/// Her lean, turn and parts' lags as `Body::ask` left them. (Not her stance: what trails her
/// hips, her skirt, is none of her hair.)
#[derive(Debug, Clone)]
struct Asked {
    pitch: Option<Pitch>,
    turn: Option<Turn>,
    lags: Vec<Option<Lag>>,
}

/// What leans and turns her this frame: her directed `bodyPitch` and what her nod recruits
/// (−1…1 each), her torso's turn (radians) as much as it shows (`blend`), and the turn she is
/// directed to make (`torsoTurn`, −1…1).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Lean {
    pub pitch: f64,
    pub recruited: f64,
    pub yaw: f64,
    pub blend: f64,
    pub turn: f64,
}

/// What her key, sole and limb column turn a layer by, bound at points of their own (`Body::rebind`).
#[derive(Debug, Clone)]
pub(crate) struct Rebound {
    key: Option<Bound>,
    sole: Option<Vec<f64>>,
    pub(crate) column: Option<Column>,
}

/// How `Body::carry` carries her this frame (`Body::carrying`).
#[derive(Clone, Copy)]
struct Carrying<'a> {
    pose: &'a Pose,
    turning: &'a Turning<'a>,
    amount: f64,
    rotation: Rotation,
    figure_turn: Option<&'a Turn>,
    pitch: Option<&'a Pitch>,
    lags: &'a [Option<Lag>],
    roots: bool,
}

/// What turns a layer's points as her torso turns: its key, its sole's share and its limb column.
struct Turns<'a> {
    key: Option<&'a Bound>,
    sole: Option<&'a [f64]>,
    column: Option<&'a Column>,
    /// The middle of a layer carried whole, as which its bones and her lean take it; a point of such a layer an
    /// accessory hangs at is carried at itself.
    middle: Option<[f64; 2]>,
}

/// How her torso turns her this frame, for what of her lies on its cylinder or is a column of its
/// own: its profile and how much of it shows, the turn, and where her front stands out.
pub struct Turning<'a> {
    pub torso: Option<&'a (TorsoProfile, f64)>,
    pub yaw: f64,
    pub neck_bottom: f64,
    pub chest_y: f64,
}

impl Turning<'_> {
    /// How far the cylinder takes a point at `x` across, drawn at `rest_y`, turned so
    /// (`addTorsoShellShare`), its front standing out by `figureFrontDepth`.
    fn cylinder(&self, x: f64, rest_y: f64, rotation: &Rotation) -> f64 {
        self.torso.map_or(0.0, |(t, blend)| crate::torso::offset_by([x, 0.0], t, rotation, *blend, None, crate::torso::front_depth(t, rest_y, self.neck_bottom, self.chest_y)))
    }
}

impl Body {
    /// Her standing body, if her rig stands on the ground.
    pub fn new(playback: &Playback, ranges: &[Option<std::ops::Range<usize>>], rest_points: &[[f32; 2]], atlas: Option<&Atlas>) -> Option<Body> {
        let rest = Rest::of(playback)?;
        let reach = rest.reach(playback);
        let a = &playback.anchors;
        let keys = playback.body_turn_keyforms.as_ref();
        let skirt = playback.part_profile.as_ref().and_then(|p| p.parts.iter().find(|p| p.layer.as_deref() == Some("bottomwear") && p.motion != PartMotion::Rigid));
        // Her lean and her turn taken in turn, once her trunk's depth and her chest are known.
        let torso = &playback.shell_profile.torso;
        let chest_y = playback.chest_profile.as_ref().map(|c| c.center_y);
        let (pitch, turn) = match chest_y {
            Some(chest_y) => {
                let figure = TorsoProfile { radius_z: torso.radius_x * crate::torso::FIGURE_TORSO_DEPTH, neck_depth: Some(crate::torso::FIGURE_NECK_DEPTH), ..torso.clone() };
                let eyes: Vec<f64> = [a.eye_l.as_ref(), a.eye_r.as_ref()].into_iter().flatten().map(|e| e.icy as f64).collect();
                let shoulders: Vec<f64> = ["shoulderL", "shoulderR"].iter().filter_map(|j| a.joint(j)).map(|j| j[1] as f64).collect();
                let measures = pitch::Measures {
                    hips: rest.hips,
                    waist_y: rest.waist[1],
                    neck_base: rest.neck_base,
                    ground_y: rest.ground_y,
                    ankles: [rest.legs[0].ankle[1], rest.legs[1].ankle[1]],
                    face: (a.face.y0 as f64, a.face.y1 as f64, a.face.center().1 as f64),
                    eyes: &eyes,
                    shoulders: &shoulders,
                    chest_y,
                    standing: !playback.floats(),
                };
                (Some(Pitch::new(pitch::Rest::of(measures, figure))), Some(Turn::new(chest_y, rest.hips[1], rest.leg_span)))
            }
            None => (None, None),
        };
        let ground = Some((rest.hips[1], rest.ground_y));
        let hips_x = rest.hips[0];
        Some(Body {
            pitch,
            turn,
            turn_shown: 0.0,
            head_lean: None,
            roots: None,
            asked: false,
            fall: Spring::default(),
            settling: 0,
            kinds: playback.layers.iter().map(|l| pitch::bind(&l.role, l.head())).collect(),
            columns: playback
                .layers
                .iter()
                .enumerate()
                .zip(ranges)
                .map(|((i, l), r)| {
                    let (_, limb) = playback.limbs.iter().find(|(at, _)| *at == i)?;
                    Column::bind(l, limb, &rest_points[r.clone()?], ground)
                })
                .collect(),
            skins: playback.layers.iter().map(|l| rest.bind(l)).collect(),
            middles: playback
                .layers
                .iter()
                .map(|l| {
                    let [x, y, w, h] = l.rect();
                    crate::piece_swing::carried_whole(playback, l).then_some([x + w / 2.0, y + h / 2.0])
                })
                .collect(),
            // A skirt cut in pieces (its lining behind her legs) swings as the one skirt
            // (`skirtSpan`): from the top of the highest piece of it to the hem of the lowest.
            skirts: playback
                .layers
                .iter()
                .map(|l| {
                    let pieces = playback.layers.iter().filter(|p| p.role == "bottomwear" && p.group == l.group);
                    let (top, bottom) = pieces.fold((l.rect()[1], l.bottom()), |(t, b), p| (t.min(p.rect()[1]), b.max(p.bottom())));
                    (l.role == "bottomwear").then_some(Skirt { top_y: top, bottom_y: bottom, center_x: a.body_pivot.x as f64 })
                })
                .collect(),
            keys: playback
                .layers
                .iter()
                .zip(ranges)
                .map(|(l, r)| body_key(keys?, l, &rest_points[r.clone()?]))
                .collect(),
            soles: playback
                .layers
                .iter()
                .zip(ranges)
                .map(|(l, r)| from_sole(keys?, l, &rest_points[r.clone()?], rest.hips[1], rest.ground_y))
                .collect(),
            legs: LegOrder::of(
                &playback.layers,
                hips_x,
                &playback
                    .attachments
                    .iter()
                    .filter_map(|(l, held)| match held {
                        crate::attach::Held::Rigid(hold) => Some((*l, hold.host)),
                        crate::attach::Held::Bridge { .. } => None,
                    })
                    .collect::<Vec<_>>(),
            ),
            sways: playback.layers.iter().map(|l| Sway::bind(playback.part_profile.as_ref(), &l.name, (playback.pixel_canvas.width * playback.pixel_canvas.height) as f64)).collect(),
            lags: playback.part_profile.as_ref().map_or(Vec::new(), |p| p.parts.iter().map(Lag::of).collect()),
            arms: Arms::new(&playback.layers, a, ranges, rest_points, atlas, crate::arm::FIGURE),
            // `skirtTuning`: as its material sets it, else 1.3 Hz at 0.35.
            skirt_tuning: skirt.map_or((1.3, 0.35), |p| {
                let (stiffness, weight) = (p.stiffness as f64, p.weight as f64);
                let flutter = p.motion == PartMotion::Flutter;
                (1.3 * (0.8 + 0.45 * stiffness) * if flutter { 0.85 } else { 1.0 }, 0.22 + 0.3 * stiffness + 0.12 * (1.0 - weight))
            }),
            rest,
            pose: Pose::default(),
            reach,
            float: playback.floats().then(Float::default),
            stance: Stance::default(),
            skirt: Spring::default(),
            knees: [Spring::default(); 2],
        })
    }

    /// Steps what hangs from her bones, then her stance, and poses her bones for a sway of `body`
    /// over `dt` seconds, in the Mac's order: her physics (her arms, a floating figure's springs,
    /// her cloth's sways) steps on her bones as her last stance left them (`RigPhysicalMotion.step`),
    /// then her stance steps (`RigStanding.step`), and her bones are posed from it to be drawn
    /// (`RigFigureBody.step` in `prepareVisibleFrame`): her hips go with the lean, over the leg she
    /// leans to, the other knee easing bent.
    ///
    /// Her arms hang from their shoulders as the rest of her carried them (`support`): `joint`
    /// gives a joint vertex of a layer as she has deformed it so far and as drawn, which its arm
    /// swings as it was and her bones then carry, and `lift` lifts it with her chest; without it,
    /// from her chest alone.
    ///
    /// She leans toward you or away and turns as `lean` says (`FigureBody.step`) first on her bones
    /// as her last stance left them, before anything of her physics steps (`prepareHeadFrame` in
    /// `updateSprings`, or `stepArms`'s without her physics): `ask`, called with the same `body`
    /// and `lean` before this step, so that her hips, chest and arms come after this lean and turn
    /// (`stepParts`), not the last; then here again on her bones as drawn.
    ///
    /// Without her `physics` (the driver's) nothing of it gives: each part is where it is asked
    /// at once, her skirt on her hips, her knees as her weight sets them (`settle`).
    ///
    /// Which leg is over the other is not its to say: `pass_legs`, once a frame drawn.
    pub fn step(&mut self, body: f64, dt: f64, joint: impl Fn(usize, usize) -> Option<([f64; 2], [f64; 2])>, lift: impl Fn([f64; 2]) -> [f64; 2], lean: Lean, physics: bool) {
        let body_reach = body * self.reach;
        let pose = self.posed(body_reach);
        let substep = (dt.is_finite() && dt > 0.0).then_some(dt.min(0.05));
        let asked = std::mem::take(&mut self.asked);
        debug_assert!(asked, "her lean and turn are asked (`Body::ask`) before she steps");
        self.keep_roots(physics);
        let (rest, skins, kinds) = (&self.rest, &self.skins, &self.kinds);
        let leaning = self.pitch.as_ref().filter(|p| p.active());
        // Each joint swung as its arm was the frame before, then carried: on her bones, then
        // leaning toward you or away with them as its layer does (`writeArmJoint` takes the joint
        // through `carryOnFigure`, this lean just asked), then off to the shoulder and lifted.
        let swung: Vec<_> = self.arms.joints().filter_map(|(layer, vertex, _)| joint(layer, vertex).map(|(p, r)| (layer, self.arms.swing(layer, vertex, p, r), r))).collect();
        let shoulder = |layer: usize, _: usize, pivot: [f64; 2]| match swung.iter().find(|(l, _, _)| *l == layer) {
            Some(&(_, p, r)) => {
                let q = rest.skin(p, r[1], skins[layer], &pose);
                let q = leaning.map_or(q, |pitch| pitch.carry_point(q, kinds[layer], r));
                lift([pivot[0] + q[0] - r[0], pivot[1] + q[1] - r[1]])
            }
            None => pose.chest.apply(pivot),
        };
        self.arms.step(shoulder, pose.chest.angle(), substep.unwrap_or(0.0), physics);
        if let Some(float) = &mut self.float {
            float.step(&self.rest, dt, body_reach, physics);
        }
        let thrown = self.pitch.as_ref().filter(|p| p.thrown());
        let settling = self.settling > 0;
        if settling {
            self.settling -= 1;
        }
        for lag in self.lags.iter_mut().flatten() {
            // (Settled on bones not yet posed, it is settled again on them posed.)
            if settling {
                lag.at = None;
            }
            lag.step(&pose, substep, thrown, physics);
        }
        let dynamic = substep.is_some() && physics;
        if let Some(turn) = &mut self.turn {
            turn.follow(substep.unwrap_or(0.0), dynamic);
        }
        // (Her knees give under a turn as far as it shows.)
        let turning = self.turn.as_ref().map_or(0.0, |t| t.hips_speed()) * self.turn_shown;
        if let Some(pitch) = &mut self.pitch {
            pitch.follow(substep.unwrap_or(0.0), dynamic, turning);
        }
        // A lean toward you takes her hips across besides on a turned figure, and down.
        let (across, down) = self.pitch.as_ref().map_or((0.0, 0.0), |p| (p.hips_across(), p.hips_down()));
        let shift_share = HIP_SHIFT * self.reach;
        let hips = body * shift_share * (self.rest.ground_y - self.rest.hips[1]) + across;
        let weight = body.clamp(-1.0, 1.0);
        let free = [weight.max(0.0), (-weight).max(0.0)];
        self.stance.pelvis_tilt = weight * 0.045;
        match substep {
            Some(dt) if physics && !settling => self.fall.step(down, dt, self.skirt_tuning.0, self.skirt_tuning.1),
            _ => self.fall = Spring { value: down, velocity: 0.0 },
        }
        if !physics || settling {
            self.skirt = Spring { value: hips, velocity: 0.0 };
            for (knee, f) in self.knees.iter_mut().zip(free) {
                *knee = Spring { value: f, velocity: 0.0 };
            }
        } else if let Some(dt) = substep {
            self.skirt.step(hips, dt, self.skirt_tuning.0, self.skirt_tuning.1);
            for (knee, f) in self.knees.iter_mut().zip(free) {
                knee.step(f, dt, 1.8, 0.75);
            }
        }
        self.stance.skirt_swing = self.skirt.value - hips;
        self.stance.skirt_lift = down - self.fall.value;
        self.stance.bend = self.knees.map(|k| k.value.max(0.0));
        self.pose = self.posed(body_reach);
        let chest = self.pose.chest;
        self.lean_on(&lean, &chest);
    }

    /// Taken for a package in place of another, her lean held (standing.ts `settleNext`, partSway.ts `takeUnposed`): her
    /// next two steps settle her skirt, knees and hem and each part's sway where her pose holds them, as a figure that
    /// had been standing so, not from straight up nor trailing her bones' first pose, not yet posed.
    pub(crate) fn settle_next(&mut self) {
        self.settling = 2;
    }

    /// Takes which leg is over the other as she now stands, once for each frame drawn (legOrder.ts `drawOrder`).
    pub fn pass_legs(&mut self) {
        if let Some(legs) = &mut self.legs {
            legs.step(self.stance.bend);
        }
    }

    /// Leans her toward you or away and turns her as `lean` says for a sway of `body`, on her bones
    /// as her last stance left them (`FigureBody.step` of `prepareHeadFrame`), ahead of `step`: so
    /// that what is drawn of her before it, her arms' layers for their joints (`writeArmJoint`),
    /// already stands in this lean and turn.
    pub fn ask(&mut self, body: f64, lean: &Lean) {
        let pose = self.posed(body * self.reach);
        self.lean_on(lean, &pose.chest);
        self.head_lean = self.pitch.as_ref().filter(|p| p.active()).map(|p| p.carry_at(pitch::Kind::Head, 0.0, 0.0));
        self.asked = true;
    }

    /// Keeps her lean, turn and parts' lags as they are now to carry her hair's roots by, with her
    /// `physics`; without it, they are carried as she is drawn.
    fn keep_roots(&mut self, physics: bool) {
        match (&mut self.roots, physics) {
            (Some(roots), true) => {
                roots.pitch.clone_from(&self.pitch);
                roots.turn = self.turn;
                roots.lags.clone_from(&self.lags);
            }
            (None, true) => self.roots = Some(Asked { pitch: self.pitch.clone(), turn: self.turn, lags: self.lags.clone() }),
            (_, false) => self.roots = None,
        }
    }

    /// Lets go of what she kept for her hair's roots: they are carried as she is drawn.
    #[cfg(test)]
    pub(crate) fn forget_roots(&mut self) {
        self.roots = None;
    }

    /// Steps left that settle her stance and parts' sway (`settle_next`), how far her skirt trails her hips, how bent
    /// each knee is, and each swaying part's lag.
    #[cfg(test)]
    pub(crate) fn settling(&self) -> (u8, f64, [f64; 2], Vec<[f64; 2]>) {
        (self.settling, self.stance.skirt_swing, self.stance.bend, self.lags.iter().flatten().map(|l| l.lag).collect())
    }

    /// How far her hem is still up over hips a lean took down (`skirtLift`).
    #[cfg(test)]
    pub(crate) fn skirt_lift(&self) -> f64 {
        self.stance.skirt_lift
    }

    /// `ask`, then `step`: a step with nothing of her drawn between.
    #[cfg(test)]
    pub(crate) fn ask_and_step(&mut self, body: f64, dt: f64, joint: impl Fn(usize, usize) -> Option<([f64; 2], [f64; 2])>, lift: impl Fn([f64; 2]) -> [f64; 2], lean: Lean, physics: bool) {
        self.ask(body, &lean);
        self.step(body, dt, joint, lift, lean, physics);
    }

    /// Leans her toward you or away and turns her as `lean` says, her head riding `chest` (the turn
    /// and lean of `FigureBody.step`, her bones posed apart).
    fn lean_on(&mut self, lean: &Lean, chest: &Bone) {
        self.turn_shown = if lean.blend.is_finite() { lean.blend.clamp(0.0, 1.0) } else { 0.0 };
        // (As asked, not as shown yet: coming in on a held turn she has nothing to come after.)
        if let Some(turn) = &mut self.turn {
            turn.step(if lean.turn.is_finite() { lean.turn.clamp(-1.0, 1.0) } else { 0.0 } * crate::torso::HEAD_YAW_SHARE);
        }
        if let Some(pitch) = &mut self.pitch {
            let yaw = if lean.yaw.abs() > 1e-7 { lean.yaw.sin() * lean.blend } else { 0.0 };
            let directed = lean.pitch.clamp(-1.0, 1.0);
            let angle = pitch::angle(directed, lean.recruited);
            // (What her nod recruits has its own spring: her trunk takes that as it is.)
            pitch.step(angle, yaw, (1.0 - yaw * yaw).max(0.0).sqrt(), chest, angle - pitch::angle(directed, 0.0));
        }
    }

    /// Her lean toward you is her whole trunk's (`poseInertia`'s `leans`).
    pub(crate) fn leans(&self) -> bool {
        self.pitch.is_some()
    }

    /// Her directed turn as her hips and arms come after her chest.
    pub(crate) fn turn(&self) -> Option<&Turn> {
        self.turn.as_ref()
    }

    /// A limb's own column in her turn, by layer.
    /// `standOnLimb`: a piece drawn on her lower leg or shoe (laces, a buckle) and held rigid
    /// there stands with that limb's own bones instead, point by point, turning as the limb's
    /// column does under it: carried by its anchor as well, it went twice as far as what it is
    /// drawn on. `rest`: its vertices at rest. Whether it now does.
    pub(crate) fn ride(&mut self, rider: usize, host: usize, layers: &[Layer], limbs: &[(usize, crate::columns::Limb)], rest: &[[f32; 2]]) -> bool {
        // Only what stands (`!own.standing`: `bindStanding`); a piece higher on her, on her sleeve
        // or thigh, rides its anchor still. (Every layer of hers has a skin: `own.figureSkin`.)
        if rider >= self.skins.len() || host >= self.skins.len() || !crate::attach::stands(&layers[rider], self.rest.hips[1], self.rest.ground_y) {
            return false;
        }
        let Some((_, limb)) = limbs.iter().find(|(at, _)| *at == host) else { return false };
        let Some(column) = Column::bind(&layers[host], limb, rest, Some((self.rest.hips[1], self.rest.ground_y))) else { return false };
        // (By the limb's own bones and stance, not the ones its own box would give it.)
        self.skins[rider] = self.skins[host];
        self.kinds[rider] = self.kinds[host];
        self.columns[rider] = Some(column);
        true
    }

    pub(crate) fn column(&self, layer: usize) -> Option<&Column> {
        self.columns.get(layer)?.as_ref()
    }

    /// How her chest carries a modelled arm: its turn, and her lean's scale at her shoulders.
    pub(crate) fn arm_carry(&self) -> (f64, f64) {
        (self.pose.chest.angle(), self.pitch.as_ref().filter(|p| p.active()).map_or(1.0, |p| p.hung_scale()))
    }

    /// How far toward you her lean has her head besides (what an earring swings behind).
    pub(crate) fn head_ahead(&self) -> f64 {
        self.pitch.as_ref().map_or(0.0, |p| p.head_ahead())
    }

    /// Her lean, if it moves anything this frame: what an accessory held on a point of `layer`
    /// at `at` grows by there (`leanAnime25DAttachment`).
    pub(crate) fn lean_scale(&self, layer: usize, at: [f64; 2]) -> Option<f64> {
        let pitch = self.pitch.as_ref().filter(|p| p.active())?;
        Some(pitch.carry_at(*self.kinds.get(layer)?, at[0], at[1]).scale)
    }

    /// Leans a point her chest carries as her head, as her lean was while her physics stepped
    /// (`carryHead`'s `pitch.carryAffine` with `HEAD_PITCH`): her head's soft volume hangs there.
    pub(crate) fn lean_head(&self, p: [f64; 2]) -> [f64; 2] {
        self.head_lean.map_or(p, |carry| carry.apply(p))
    }

    /// Her bones as her arms hang from them while she steps at a sway of `body`: on her stance as
    /// it stood (the Mac's physics steps before her stance does).
    pub(crate) fn supporting(&self, body: f64) -> Pose {
        self.posed(body * self.reach)
    }

    /// Her bones at a sway of `body` (her reach taken): floating, as its springs hold them;
    /// standing, on her stance.
    fn posed(&self, body: f64) -> Pose {
        match &self.float {
            Some(float) => float.pose(&self.rest, body),
            None => self.rest.solve(body, self.stance.pelvis_tilt, self.stance.bend),
        }
    }

    /// The layers in the order to draw them, if her freer leg is to come over the other.
    pub fn order(&self, count: usize) -> Option<Vec<usize>> {
        self.legs.as_ref()?.order(count)
    }

    /// Carries every vertex in `out` on her bones (`carryOnFigure`): her arms swing from their
    /// shoulders, her legs and shoes each turn as a column of its own (or, one not read, from its
    /// sole and by its key), her skirt trails her hips, cloth trails its bone, the bones carry each
    /// point as it was drawn, and then she leans toward you or away with them.
    pub fn carry(&self, ranges: &[Option<std::ops::Range<usize>>], rest: &[[f32; 2]], out: &mut [[f32; 2]], turning: &Turning) {
        self.carry_on(&self.pose, ranges, rest, out, turning, false);
    }

    /// `carry` on her bones at `pose`; `roots`: her hair's roots, which a lean throws only by how
    /// far her head travels (`headTravel`), carried as she was asked to lean and turn this step
    /// before her parts came after it (with her physics: `writeHairRootMotion`).
    pub(crate) fn carry_on(&self, pose: &Pose, ranges: &[Option<std::ops::Range<usize>>], rest: &[[f32; 2]], out: &mut [[f32; 2]], turning: &Turning, roots: bool) {
        let carrying = self.carrying(pose, turning, roots);
        for (layer, range) in ranges.iter().enumerate() {
            let Some(range) = range.clone() else { continue };
            let turns = Turns { key: self.keys[layer].as_ref(), sole: self.soles[layer].as_deref(), column: self.columns[layer].as_ref(), middle: self.middles[layer] };
            for (v, (p, r)) in out[range.clone()].iter_mut().zip(&rest[range]).enumerate() {
                *p = self.carry_vertex(&carrying, layer, v, *p, *r, &turns);
            }
        }
    }

    /// A point of `layer` at `p`, drawn at `r`, carried on her bones as `carry` carries `layer`'s vertex `vertex`, but
    /// turned by its key, its sole and its limb column as `bones` binds them at the point (`carryOnFigure` and the
    /// figure's part of `turnWithTorso` in `deformAnime25DSecondaryPoint`, for an accessory carried as a point of its
    /// host): `vertex`, which of the points it is (0 at the anchor, 1 across), is what `layer`'s own per-vertex readings
    /// (its sleeve's swing) are read at, as the reference player reads them.
    pub(crate) fn carry_point(&self, layer: usize, vertex: usize, p: [f32; 2], r: [f32; 2], bones: &Rebound, turning: &Turning) -> [f32; 2] {
        let carrying = self.carrying(&self.pose, turning, false);
        let turns = Turns { key: bones.key.as_ref(), sole: bones.sole.as_deref(), column: bones.column.as_ref(), middle: None };
        self.carry_vertex(&carrying, layer, vertex, p, r, &turns)
    }

    /// What her key, sole and limb column turn `layer` by at `points` instead of at its own vertices
    /// (`bindAttachmentRide`'s `bindBodyTurnKeyform` and `bindLimbColumn` at an accessory's anchor and a pixel across, for
    /// its host): none where `layer` has none of its own.
    pub(crate) fn rebind(&self, playback: &Playback, layer: usize, points: &[[f32; 2]]) -> Rebound {
        let (l, keys) = (&playback.layers[layer], playback.body_turn_keyforms.as_ref());
        let column = self.columns.get(layer).and_then(Option::as_ref).and_then(|_| {
            let (_, limb) = playback.limbs.iter().find(|(at, _)| *at == layer)?;
            Column::bind(l, limb, points, Some((self.rest.hips[1], self.rest.ground_y)))
        });
        Rebound {
            key: keys.and_then(|k| body_key(k, l, points)),
            sole: keys.and_then(|k| from_sole(k, l, points, self.rest.hips[1], self.rest.ground_y)),
            column,
        }
    }

    /// How `carry` carries her this frame, on her bones at `pose` (her hair's `roots` by her lean and turn as asked).
    fn carrying<'a>(&'a self, pose: &'a Pose, turning: &'a Turning<'a>, roots: bool) -> Carrying<'a> {
        let (pitch, turn, lags) = match self.roots.as_ref().filter(|_| roots) {
            Some(asked) => (&asked.pitch, &asked.turn, &asked.lags),
            None => (&self.pitch, &self.turn, &self.lags),
        };
        Carrying {
            pose,
            turning,
            amount: key_amount(turning.yaw, turning.torso.map_or(0.0, |(_, blend)| *blend), 1.0),
            rotation: Rotation::of(turning.yaw),
            figure_turn: turn.as_ref().filter(|t| t.active()),
            pitch: pitch.as_ref().filter(|p| p.active()),
            lags,
            roots,
        }
    }

    /// `layer`'s vertex `v` at `p`, drawn at `r`, as `carrying` carries it, turned by `turns`.
    fn carry_vertex(&self, carrying: &Carrying, layer: usize, v: usize, p: [f32; 2], r: [f32; 2], turns: &Turns) -> [f32; 2] {
        let Carrying { pose, turning, amount, rotation, figure_turn, pitch, lags, roots } = *carrying;
        let skin = self.skins[layer];
        let (key, sole) = (turns.key, turns.sole);
        // (Her sleeves are columns too, turned with her top in `face.rs`.)
        let column = turns.column.filter(|_| matches!(skin, Skin::Leg(_)) || self.kinds[layer] == pitch::Kind::Trunk);
        let r = [r[0] as f64, r[1] as f64];
        let mut q = self.arms.swing(layer, v, [p[0] as f64, p[1] as f64], r);
        match (column, turning.torso) {
            // A leg or a shoe is a column of its own about the turn's axis, its top going
            // with the trunk's cylinder like the skirt over it (`turnWithTorso`).
            (Some(column), Some((t, blend))) => {
                let trunk = column.trunk_share(v);
                let lag = figure_turn.map_or(0.0, |turn| turn.leg_lag() + (turn.trunk_lag(r[1]) - turn.leg_lag()) * trunk);
                let rotation = rotation.behind(lag);
                let own = column.offset_x(r[0], v, t, &rotation, *blend);
                q[0] += if trunk > 0.0 { own + (crate::torso::offset_by([r[0], 0.0], t, &rotation, *blend, None, 1.0) - own) * trunk } else { own };
            }
            (Some(_), None) => {}
            (None, _) => {
                // As her torso turns, behind her chest by nothing (`addTorsoShellShare`
                // takes `frame.torsoShellRotation`, not the lagged turn).
                if let Some(&share) = sole.and_then(|s| s.get(v))
                    && share > 0.0
                {
                    q[0] += turning.cylinder(q[0], r[1], &rotation) * share;
                }
                if let Some(key) = key
                    && amount != 0.0
                {
                    let o = keyform::offset(key, v, amount, 0.0);
                    if o[0].is_finite() && o[1].is_finite() {
                        q = [q[0] + o[0], q[1] + o[1]];
                    }
                }
            }
        }
        let q = self.on_bones(pose, layer, q, r, turns.middle, lags, pitch, roots);
        [q[0] as f32, q[1] as f32]
    }

    /// A point of `layer` at `q`, resting at `r`, as her bones carry it (`carryOnFigure`): her skirt's trail, her
    /// parts' sways (`lags`), her skin at `pose`, and her lean (`pitch`, her hair's `roots` thrown by how far her head
    /// travels). A layer carried whole rides her bones and her lean as its `middle` does, and no part of it trails
    /// here (`writeRigidLayerTransform`, `carryOnFigure`).
    #[allow(clippy::too_many_arguments)]
    fn on_bones(&self, pose: &Pose, layer: usize, mut q: [f64; 2], r: [f64; 2], middle: Option<[f64; 2]>, lags: &[Option<Lag>], pitch: Option<&Pitch>, roots: bool) -> [f64; 2] {
        if let Some(skirt) = &self.skirts[layer] {
            q = skirt.trail(q, r, self.stance.skirt_swing, self.stance.skirt_lift);
        }
        for sway in self.sways[layer].iter().filter(|_| middle.is_none()) {
            let share = sway.share(r[0], r[1]);
            if let Some(lag) = lags.get(sway.spring).copied().flatten()
                && share > 0.0
            {
                q = [q[0] + lag.lag[0] * share * sway.gain, q[1] + lag.lag[1] * share * sway.gain];
            }
        }
        let at = middle.unwrap_or(r);
        let mut q = self.rest.skin(q, at[1], self.skins[layer], pose);
        // Then she leans toward you or away with them.
        if let Some(pitch) = pitch {
            q = pitch.carry_point(q, self.kinds[layer], at);
            if roots && self.kinds[layer] == pitch::Kind::Head {
                q = pitch.head_travel(q);
            }
        }
        q
    }

    /// Her neck drawn through her front collar's opening, `clip` in `out` (rest in `rest`), carried on her bones as her
    /// neck would be (`carryCollarClipOnFigure`): only what they do to any point of it, none of her neck's own grid.
    pub fn carry_clip(&self, clip: &crate::mesh::Clip, rest: &[[f32; 2]], out: &mut [[f32; 2]]) {
        let pitch = self.pitch.as_ref().filter(|p| p.active());
        for (p, r) in out[clip.vertices.clone()].iter_mut().zip(&rest[clip.vertices.clone()]) {
            let q = self.on_bones(&self.pose, clip.layer, [p[0] as f64, p[1] as f64], [r[0] as f64, r[1] as f64], None, &self.lags, pitch, false);
            *p = [q[0] as f32, q[1] as f32];
        }
    }

    #[cfg(test)]
    pub(crate) fn pitch(&self) -> Option<&Pitch> {
        self.pitch.as_ref()
    }

    #[cfg(test)]
    pub(crate) fn arm_angles(&self) -> Vec<[f64; 4]> {
        self.arms.angles()
    }

    /// Her arms, hanging from her bones, to be moved on as they were moving on another package (`Stage::carry_on`).
    pub(crate) fn arms_mut(&mut self) -> &mut Arms {
        &mut self.arms
    }

    /// Her arms, hanging from her bones.
    pub(crate) fn arms(&self) -> &Arms {
        &self.arms
    }

    /// Carries a point that hangs from her chest (the thinking sticker).
    pub fn on_chest(&self, p: [f32; 2]) -> [f32; 2] {
        let q = self.pose.chest.apply([p[0] as f64, p[1] as f64]);
        // (With her head, as she leans.)
        let q = self.pitch.as_ref().filter(|p| p.active()).map_or(q, |pitch| pitch.carry_at(pitch::Kind::Head, 0.0, 0.0).apply(q));
        [q[0] as f32, q[1] as f32]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_free_leg_bends_its_thigh_and_shin_alike_and_rises_onto_its_toes_no_taller_than_a_shoe_reads() {
        let leg = |x: f64, inward: f64| LegRest { hip: [x, 200.0], knee: [x, 290.0], ankle: [x, 370.0], toe: [x + 10.0 * -inward, 400.0], inward };
        let rest = Rest { hips: [150.0, 200.0], waist: [150.0, 150.0], neck_base: [150.0, 100.0], ground_y: 400.0, leg_span: 200.0, legs: [leg(130.0, 1.0), leg(170.0, -1.0)] };
        // Her weight full on her right foot, her left knee easing all the way.
        let pose = rest.solve(1.0, 0.0, [1.0, 0.0]);
        let free = &rest.legs[0];
        let [hip, knee, ankle, toe] = [pose.thigh[0].apply(free.hip), pose.thigh[0].apply(free.knee), pose.shin[0].apply(free.ankle), pose.foot[0].apply(free.toe)];
        let length = |a: [f64; 2], b: [f64; 2]| (b[0] - a[0]).hypot(b[1] - a[1]);
        // Thigh and shin shortened alike, the knee in toward the other leg.
        let (thigh, shin) = (length(hip, knee) / 90.0, length(knee, ankle) / 80.0);
        assert!((thigh - shin).abs() < 1e-6 && thigh < 1.0, "{thigh} {shin}");
        assert!(knee[0] > (hip[0] + ankle[0]) / 2.0 + 5.0, "{knee:?}");
        // The heel's rise (20 at a full bend) is past what a shoe drawn taller reads as: the foot
        // rises a fifth of its toe-to-ankle length and no more, its toe on the ground; the knee
        // bends for the rest.
        assert!((toe[1] - 400.0).abs() < 1e-6);
        let rise = (free.ankle[1] - ankle[1]) / length(free.toe, free.ankle);
        assert!((rise - 0.2).abs() < 1e-6, "{rise}");
        // The standing leg is straight under her shifted hips.
        let standing = &rest.legs[1];
        let (hip, knee, ankle) = (pose.thigh[1].apply(standing.hip), pose.thigh[1].apply(standing.knee), pose.shin[1].apply(standing.ankle));
        assert!((length(hip, knee) + length(knee, ankle) - length(hip, ankle)).abs() < 1e-6);
    }

    #[test]
    fn floating_her_hips_trail_her_chest_her_legs_hang_and_the_knee_left_behind_folds() {
        let leg = |x: f64, inward: f64| LegRest { hip: [x, 200.0], knee: [x, 290.0], ankle: [x, 370.0], toe: [x, 400.0], inward };
        let rest = Rest { hips: [150.0, 200.0], waist: [150.0, 150.0], neck_base: [150.0, 100.0], ground_y: 400.0, leg_span: 200.0, legs: [leg(130.0, 1.0), leg(170.0, -1.0)] };
        let mut float = Float::default();
        float.step(&rest, 1.0 / 60.0, 0.0, true);
        // She sways full toward +x: her chest goes 10 across at once, her hips after it.
        let mut most: f64 = 0.0;
        for _ in 0..30 {
            float.step(&rest, 1.0 / 60.0, 1.0, true);
            let pose = float.pose(&rest, 1.0);
            // Her legs swing back from her hips' start, the other way.
            most = most.max(float.legs[0].value.abs());
            assert!((pose.chest.apply(rest.neck_base)[0] - 160.0).abs() < 1e-9);
        }
        assert!(most > 0.01, "{most}");
        for _ in 0..600 {
            float.step(&rest, 1.0 / 60.0, 1.0, true);
        }
        let pose = float.pose(&rest, 1.0);
        // Settled, her hips come under where her chest went (10 across), her spine bending back
        // against its lean (which alone would leave them 4 short of her start), and the left knee,
        // which the sway leaves behind, is folded: its shin seen shorter, its foot up and out.
        let hips = pose.pelvis.apply(rest.hips);
        assert!((hips[0] - 160.0).abs() < 0.1, "{hips:?}");
        let length = |a: [f64; 2], b: [f64; 2]| (b[0] - a[0]).hypot(b[1] - a[1]);
        let shin = |i: usize| length(pose.thigh[i].apply(rest.legs[i].knee), pose.shin[i].apply(rest.legs[i].ankle));
        assert!((shin(0) / 80.0 - (1.0 - FLOAT_KNEE_FOLD)).abs() < 1e-3 && (shin(1) - 80.0).abs() < 1e-6, "{} {}", shin(0), shin(1));
        // Nothing is planted: her right sole, which a standing figure keeps on its ground, goes
        // with her hips and the turn of her spine.
        let toe = pose.foot[1].apply(rest.legs[1].toe);
        assert!(length(toe, rest.legs[1].toe) > 5.0, "{toe:?}");
    }

    #[test]
    fn a_shoe_takes_its_pieces_own_key_where_a_standing_figure_keeps_one() {
        let lattice = |v: f64| serde_json::json!({"box": [0.0, 0.0, 100.0, 100.0], "grid": 2, "back": vec![v; 8]});
        let key = |v: f64| serde_json::from_value::<TurnKey>(serde_json::json!({"plus": lattice(v), "minus": lattice(-v)})).unwrap();
        let mut shoe: Layer = serde_json::from_value(serde_json::json!({
            "name": "shoe", "role": "footwear", "group": "body", "side": "L", "x": 0, "y": 0, "w": 100, "h": 100,
            "atlas": {"x": 0, "y": 0, "w": 1, "h": 1}
        }))
        .unwrap();
        let rest = [[10.0, 10.0]];
        let mut keys = HashMap::from([("footwear:L".to_string(), key(1.0)), ("footwear:boot@l".to_string(), key(2.0)), ("objects:boot".to_string(), key(3.0))]);
        let moved = |keys: &HashMap<String, TurnKey>, shoe: &Layer| format!("{:?}", body_key(keys, shoe, &rest).unwrap());
        let by = |k: &str, keys: &HashMap<String, TurnKey>| format!("{:?}", keyform::bind(&keys[k], &rest));
        assert_eq!(moved(&keys, &shoe), by("footwear:L", &keys));
        shoe.own_key = Some("footwear:boot@l".into());
        assert_eq!(moved(&keys, &shoe), by("footwear:boot@l", &keys));
        // A key a standing figure does not keep (`playbackBodyKeys`) is none of hers.
        shoe.own_key = Some("objects:boot".into());
        assert_eq!(moved(&keys, &shoe), by("footwear:L", &keys));
        shoe.own_key = Some("footwearx".into());
        keys.insert("footwearx".into(), key(4.0));
        assert_eq!(moved(&keys, &shoe), by("footwear:L", &keys));
    }
}
