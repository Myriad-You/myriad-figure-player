//! Her earrings swinging (`RigEarwearPhysics`, `RigPartPhysics`): each hangs as a pendulum from
//! where it meets her ear, carried by her head; as the head moves it lags, swings and settles, by
//! what the import's inventory says it is made of. Anything else held rigid where it is pinned (a
//! charm, a bag, a hair ornament) swings the same way when the inventory says it hangs on its own
//! (`bindHanging`).

use crate::contact::{self, Sample};
use crate::driver::{Driver, Key};
use crate::mesh::Mesh;
use crate::package::{Atlas, Layer, Part, PartMotion, Playback};

/// How a part swings: its spring's scale, damping as a share of the spring's root, and how far it
/// may swing (`PendulumTuning`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Tuning {
    stiffness: f64,
    damping: f64,
    reach: f64,
}

/// An earring's tuning when nothing else is known (`pendulumDefault`).
const DEFAULT: Tuning = Tuning { stiffness: 1.0, damping: 0.65, reach: 1.0 };

impl Tuning {
    /// Limp, light things swing slow and wide; stiff ones quick and short (`pendulumTuning`).
    fn of(part: &Part) -> Tuning {
        let flutter = part.motion == PartMotion::Flutter;
        let (stiffness, weight) = (part.stiffness as f64, part.weight as f64);
        Tuning {
            stiffness: (0.55 + 0.9 * stiffness) * if flutter { 0.7 } else { 1.0 },
            damping: if flutter { 0.3 } else { 0.4 } + 0.35 * stiffness + 0.15 * weight,
            reach: (1.25 - 0.5 * stiffness) * if flutter { 1.3 } else { 1.0 },
        }
    }
}

/// One earring's pendulum: its roll across the picture and pitch toward her, in radians.
#[derive(Debug, Clone)]
pub(crate) struct Pendulum {
    length: f64,
    face_height: f64,
    side: f64,
    tuning: Tuning,
    time: Option<f64>,
    at: [f64; 3],
    velocity: [f64; 3],
    has_velocity: bool,
    pub roll: f64,
    roll_velocity: f64,
    pub pitch: f64,
    pitch_velocity: f64,
    /// How far toward you a standing figure's lean has carried her head besides, pixels
    /// (`headAhead`): it comes nearer on that too.
    pub ahead: f64,
}

impl Pendulum {
    pub fn new(length: f64, face_height: f64, side: f64, tuning: Option<Tuning>) -> Pendulum {
        Pendulum {
            length,
            face_height,
            side,
            tuning: tuning.unwrap_or(DEFAULT),
            time: None,
            at: [0.0; 3],
            velocity: [0.0; 3],
            has_velocity: false,
            roll: 0.0,
            roll_velocity: 0.0,
            pitch: 0.0,
            pitch_velocity: 0.0,
            ahead: 0.0,
        }
    }

    /// Follows its anchor carried to `x`, `y` on a host turned `host_roll`, at `now`; `yaw` and
    /// `nod` bring it toward her or away (`RigEarwearPhysics.apply`). A long gap or a jump settles
    /// it on the host at once, as every step does without her physics (not `enabled`).
    #[allow(clippy::too_many_arguments)]
    pub fn step(&mut self, x: f64, y: f64, host_roll: f64, now: f64, yaw: f64, nod: f64, enabled: bool) {
        let z = self.face_height * (self.side * yaw * 0.12 + nod * 0.08) + self.ahead;
        let dt = self.time.map_or(0.0, |t| now - t);
        let [px, py, pz] = self.at;
        let jump = ((x - px).hypot(y - py)).hypot(z - pz);
        if !enabled || self.time.is_none() || !(0.0..=0.1).contains(&dt) || jump > self.face_height * 0.4 {
            self.roll = host_roll;
            self.pitch = 0.0;
            self.roll_velocity = 0.0;
            self.pitch_velocity = 0.0;
            self.has_velocity = false;
        } else if dt > 0.0 {
            let v = [(x - px) / dt, (y - py) / dt, (z - pz) / dt];
            let limit = self.face_height * 30.0;
            let a: Vec<f64> = (0..3).map(|i| if self.has_velocity { ((v[i] - self.velocity[i]) / dt).clamp(-limit, limit) } else { 0.0 }).collect();
            let omega2 = (self.face_height / self.length * 24.0).clamp(36.0, 180.0) * self.tuning.stiffness;
            let damping = self.tuning.damping * omega2.sqrt();
            let (roll_limit, pitch_limit) = (0.65 * self.tuning.reach, 0.55 * self.tuning.reach);
            // `RigEarwearPhysics`: `ceil(dt * 240)`, as it works it.
            let count = (dt * 240.0).ceil().max(1.0);
            let h = dt / count;
            for _ in 0..count as u32 {
                self.roll_velocity += (-omega2 * (self.roll - host_roll * 0.15).sin() - damping * self.roll_velocity + (a[0] * self.roll.cos() + a[1] * self.roll.sin()) / self.length) * h;
                self.pitch_velocity += (-omega2 * self.pitch.sin() - damping * self.pitch_velocity + (-a[2] * self.pitch.cos() + a[1] * self.pitch.sin()) / self.length) * h;
                self.roll += self.roll_velocity * h;
                self.pitch += self.pitch_velocity * h;
                if self.roll.abs() > roll_limit {
                    self.roll = self.roll.clamp(-roll_limit, roll_limit);
                    self.roll_velocity = 0.0;
                }
                if self.pitch.abs() > pitch_limit {
                    self.pitch = self.pitch.clamp(-pitch_limit, pitch_limit);
                    self.pitch_velocity = 0.0;
                }
            }
            self.velocity = v;
            self.has_velocity = true;
        }
        if dt != 0.0 || self.time.is_none() {
            self.at = [x, y, z];
            self.time = Some(now);
        }
    }

    /// `step` on a frame `elapsed` after the last: one with no time in it hangs it but leaves it
    /// to be set again by the first with time (the Mac's first frame always has some).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn first_step(&mut self, x: f64, y: f64, host_roll: f64, now: f64, yaw: f64, nod: f64, elapsed: f32, enabled: bool) {
        let fresh = self.time.is_none();
        self.step(x, y, host_roll, now, yaw, nod, enabled);
        if fresh && elapsed <= 0.0 {
            self.time = None;
        }
    }
}

#[derive(Debug, Clone)]
struct Earring {
    layer: usize,
    /// Where it meets the ear, at rest; a head ornament, where it starts to hang.
    anchor: [f32; 2],
    pendulum: Pendulum,
    /// A head ornament's: only what hangs from it swings.
    hang: Option<Hang>,
}

/// How what is drawn in a layer hangs from where it is held (`earwearPhysics`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Hangs {
    /// Swinging whole: an earring, a charm; it takes no keys of its own.
    Whole,
    /// Only what hangs below the piece pinned in her hair (a head ornament), bending its vertices as its keys have them.
    Below,
}

/// What hangs from a head ornament pinned in her hair (`EarwearPhysics.from`, `bindHangBend`).
#[derive(Debug, Clone)]
struct Hang {
    /// Where it starts to hang, at rest (`ornamentHangStart`).
    from: [f64; 2],
    /// Each vertex's share of the swing: what is pinned in her hair takes none.
    weights: Vec<f32>,
}

/// Rows of a head ornament filled less than this share of its fullest row hang from it: chains,
/// tassels (`HANG_COVER`).
const HANG_COVER: f64 = 0.45;
/// Less than this share of a head ornament hanging below the piece pinned in her hair is nothing
/// that swings (`HANG_MIN`).
const HANG_MIN: f64 = 0.15;
/// The share of what hangs that the swing takes to take over below the pinned piece (`HANG_BLEND`).
const HANG_BLEND: f64 = 0.08;

/// `ornamentHangStart`: where a head ornament drawn whole in its layer starts to hang, below the
/// last row it fills at least `HANG_COVER` as much as its fullest row, under the middle of what
/// hangs there; none when too little hangs below it. `alpha` reads its `width` × `height` drawing.
pub(crate) fn ornament_hang_start(layer: &Layer, width: usize, height: usize, alpha: impl Fn(usize, usize) -> u8) -> Option<[f64; 2]> {
    let cover: Vec<usize> = (0..height).map(|y| (0..width).filter(|&x| alpha(x, y) >= 32).count()).collect();
    let fullest = *cover.iter().max()?;
    let bottom = cover.iter().rposition(|&c| c > 0)?;
    let pinned = (0..=bottom).rev().find(|&y| cover[y] as f64 >= fullest as f64 * HANG_COVER)?;
    if ((bottom - pinned) as f64) < (bottom + 1) as f64 * HANG_MIN {
        return None;
    }
    // Across, the middle of the top of what hangs.
    let band = bottom.min(pinned + (crate::skin::js_round((bottom - pinned) as f64 * 0.1).max(2) as usize));
    let (mut sum, mut count) = (0.0, 0.0);
    for y in pinned + 1..=band {
        for x in (0..width).filter(|&x| alpha(x, y) >= 32) {
            sum += x as f64 + 0.5;
            count += 1.0;
        }
    }
    (count > 0.0).then(|| [layer.x as f64 + sum / count / width as f64 * layer.w as f64, layer.y as f64 + (pinned + 1) as f64 / height as f64 * layer.h as f64])
}

/// Her swinging earrings.
#[derive(Debug, Clone)]
pub(crate) struct Earwear {
    earrings: Vec<Earring>,
    /// Each earring's layer and side of her head, +1 the right of the picture, 0 in front of her
    /// face (`earSideOf`).
    sides: Vec<(usize, f32)>,
}

impl Earwear {
    pub fn new(playback: &Playback, mesh: &Mesh, atlas: Option<&Atlas>) -> Earwear {
        let face = &playback.anchors.face;
        let face_height = face.height() as f64;
        let mut earrings = Vec::new();
        let mut sides = Vec::new();
        for (index, layer) in playback.layers.iter().enumerate() {
            if mesh.ranges.get(index).is_none_or(|r| r.is_none()) || layer.cut.is_some() {
                continue;
            }
            let earwear = layer.role == "earwear";
            // Held where it is attached (`bindHanging`), else where it meets the ear. Anything else
            // held rigid where it is pinned swings too when the inventory says it hangs on its own.
            let attached = playback.attachments.iter().find(|(l, _)| *l == index).map(|(_, h)| h);
            if !earwear && !matches!(attached, Some(crate::attach::Held::Rigid(_))) {
                continue;
            }
            let held = attached.map(|h| match h {
                crate::attach::Held::Rigid(hold) => hold.anchor,
                crate::attach::Held::Bridge { upper, .. } => upper.anchor,
            });
            let moving = playback.part_profile.as_ref().and_then(|p| p.parts.iter().find(|p| p.layer.as_deref() == Some(layer.name.as_str()) && p.motion != PartMotion::Rigid));
            if !earwear && !moving.is_some_and(|p| p.separate) {
                continue;
            }
            let image = atlas.and_then(|atlas| Image::of(layer, atlas));
            let anchor = held.map(|[x, y]| [x as f32, y as f32]).unwrap_or_else(|| image.as_ref().map_or([layer.x + layer.w / 2.0, layer.y + layer.h * 0.12], |image| image.attachment(layer)));
            let out = (anchor[0] - face.center().0) / ((face.x1 - face.x0) / 2.0).max(1.0);
            if earwear && out.abs() >= 0.3 {
                sides.push((index, out.signum()));
            }
            if layer.phys.is_some() || layer.fade.is_some() || face_height <= 0.0 {
                continue;
            }
            let side = if anchor[0] < face.center().0 { -1.0 } else { 1.0 };
            // A head ornament is pinned in her hair: only what hangs from it swings (`bindHanging`).
            if let Some(part) = moving.filter(|p| p.separate && layer.role == "headwear") {
                let Some(from) = image.as_ref().and_then(|i| ornament_hang_start(layer, i.width, i.height, |x, y| i.alpha(x, y))) else { continue };
                let length = (layer.y + layer.h) as f64 - from[1];
                if length > face_height * 0.05 {
                    let blend = HANG_BLEND * length.max(1.0);
                    let rest = mesh.ranges[index].clone().map_or(&[][..], |r| &mesh.rest[r]);
                    let hang = rest.iter().map(|p| crate::shell::smooth((p[1] as f64 - from[1]) / blend) as f32).collect();
                    let pendulum = Pendulum::new(length, face_height, side, Some(Tuning::of(part)));
                    earrings.push(Earring { layer: index, anchor: [from[0] as f32, from[1] as f32], pendulum, hang: Some(Hang { from, weights: hang }) });
                }
                continue;
            }
            let pendulum = match moving {
                // A part the inventory says hangs on its own swings from its anchor to the bottom of
                // its drawing, by what it is made of (`bindPartPhysics`).
                Some(part) if part.separate => {
                    let length = (layer.y + layer.h).max(part.bounds[3]) as f64 - anchor[1] as f64;
                    (length > face_height * 0.05).then(|| Pendulum::new(length, face_height, side, Some(Tuning::of(part))))
                }
                // An earring it said nothing of still swings when its drawing hangs (`bind`), on the
                // side its layer is marked (unmarked, the right's).
                _ => {
                    let side = if layer.side.as_deref() == Some("L") { -1.0 } else { 1.0 };
                    image.as_ref().and_then(|image| image.hangs(layer, anchor[1], face_height)).map(|length| Pendulum::new(length, face_height, side, None))
                }
            };
            if let Some(pendulum) = pendulum {
                earrings.push(Earring { layer: index, anchor, pendulum, hang: None });
            }
        }
        Earwear { earrings, sides }
    }

    /// Whether the layer hangs from where it is held, swinging or bending (`earwearPhysics`).
    pub(crate) fn hangs(&self, layer: usize) -> bool {
        self.earrings.iter().any(|e| e.layer == layer)
    }

    /// Whether the earring drawn in `layer` swings whole: a head ornament pinned in her hair still
    /// turns by its keys, and only what hangs from it swings.
    #[cfg(test)]
    pub(crate) fn swings(&self, layer: usize) -> bool {
        self.hanging(layer) == Some(Hangs::Whole)
    }

    /// How what is drawn in `layer` hangs from where it is held, if it does.
    pub(crate) fn hanging(&self, layer: usize) -> Option<Hangs> {
        self.earrings.iter().find(|e| e.layer == layer).map(|e| if e.hang.is_none() { Hangs::Whole } else { Hangs::Below })
    }

    /// How far the earring drawn in `layer` has swung across and toward her (roll, pitch).
    #[cfg(test)]
    pub(crate) fn swing(&self, layer: usize) -> Option<(f64, f64)> {
        self.earrings.iter().find(|e| e.layer == layer).map(|e| (e.pendulum.roll, e.pendulum.pitch))
    }

    /// A swinging head ornament's vertices' shares of its swing.
    #[cfg(test)]
    pub(crate) fn hang(&self, layer: usize) -> Option<&[f32]> {
        self.earrings.iter().find(|e| e.layer == layer).and_then(|e| e.hang.as_ref()).map(|h| &h.weights[..])
    }

    /// The earrings her head's turn (`sine`, toward +x) takes behind her face: from about 6° of
    /// turn away to 20° (`earBehindFace`).
    pub fn behind(&self, sine: f64) -> Vec<(usize, f32)> {
        let (from, hidden) = (6f64.to_radians().sin(), 20f64.to_radians().sin());
        self.sides
            .iter()
            .filter_map(|&(layer, side)| {
                let t = ((side as f64 * sine - from) / (hidden - from)).clamp(0.0, 1.0);
                let b = (t * t * (3.0 - 2.0 * t)) as f32;
                (b > 0.0).then_some((layer, b))
            })
            .collect()
    }

    #[cfg(test)]
    pub(crate) fn swinging_sides(&self) -> Vec<(usize, f64)> {
        self.earrings.iter().map(|e| (e.layer, e.pendulum.side)).collect()
    }

    /// Swings each earring in `positions` (carried by her head) at `t`; without her `physics` it
    /// hangs as her head carries it, neither swung nor twisted (`earwearPhysics.ts` `!enabled`).
    /// `held`: the carries of the accessories held rigid this frame (`Attachment::apply`); an earring held so
    /// swings from its carry, as the reference player's does from its `layerTransform`, and `rest` is what that
    /// carries (its own vertices as they rest this frame).
    #[allow(clippy::too_many_arguments)]
    pub fn apply(&mut self, positions: &mut [[f32; 2]], rest: &[[f32; 2]], held: &[crate::attach::Carried], mesh: &Mesh, playback: &Playback, d: &Driver, t: f64, dt: f32, ahead: f64, physics: bool) {
        let (yaw, nod) = (d[Key::angleX] as f64, d[Key::angleY] as f64);
        for e in &mut self.earrings {
            e.pendulum.ahead = ahead;
            let (Some(range), [cols, rows]) = (mesh.ranges[e.layer].clone(), mesh.grids[e.layer]) else { continue };
            if let Some(k) = held.iter().find(|k| k.layer == e.layer) {
                let (grid, rest) = (&mut positions[range.clone()], &rest[range]);
                match &e.hang {
                    None => swing_carried(&mut e.pendulum, k, grid, rest, t, yaw, nod, dt, physics),
                    Some(hang) => hang_carried(&mut e.pendulum, k, hang, grid, rest, t, yaw, nod, dt, physics),
                }
                continue;
            }
            let layer = &playback.layers[e.layer];
            let grid = &mut positions[range];
            let a = carried(grid, cols, rows, layer, e.anchor);
            let b = carried(grid, cols, rows, layer, [e.anchor[0] + 1.0, e.anchor[1]]);
            let host_roll = ((b[1] - a[1]) as f64).atan2((b[0] - a[0]) as f64);
            let p = &mut e.pendulum;
            p.first_step(a[0] as f64, a[1] as f64, host_roll, t, yaw, nod, dt, physics);
            if !physics {
                continue;
            }
            // Hung by its swing in place of its host's turn, foreshortened as it swings toward her,
            // and twisted as her head turns: a swinging earring takes no key of its own, keyed head
            // or not (`keyRoll` nil).
            let twist = (yaw * 0.4).clamp(-0.45, 0.45);
            let (s, c) = p.roll.sin_cos();
            let (sp, cp) = p.pitch.sin_cos();
            let (st, ct) = twist.sin_cos();
            let (hs, hc) = host_roll.sin_cos();
            for (i, v) in grid.iter_mut().enumerate() {
                let (dx, dy) = ((v[0] - a[0]) as f64, (v[1] - a[1]) as f64);
                let (x, y) = (dx * hc + dy * hs, -dx * hs + dy * hc);
                let (x, y) = (ct * x, sp * st * x + cp * y);
                let swung = [a[0] + (x * c - y * s) as f32, a[1] + (x * s + y * c) as f32];
                // What is pinned in her hair stays where her head has it, keys and all.
                let w = e.hang.as_ref().map_or(1.0, |h| h.weights[i]);
                *v = [v[0] + w * (swung[0] - v[0]), v[1] + w * (swung[1] - v[1])];
            }
        }
    }
}

/// `EarwearPhysics.apply` on an earring held rigid: it hangs from where its carry `k` puts the point it is held at,
/// its host's turn read off that carry (`atan2(m[1], m[0])`), and its swing is written in place of the carry, in
/// f32 as the reference player's `layerTransform` is; then its lean (`leanAnime25DAttachment`), and its vertices
/// where that carries `rest`, as the vertex stage multiplies them (f32). Without physics it keeps its carry (leant).
#[allow(clippy::too_many_arguments)]
fn swing_carried(p: &mut Pendulum, k: &crate::attach::Carried, grid: &mut [[f32; 2]], rest: &[[f32; 2]], t: f64, yaw: f64, nod: f64, dt: f32, physics: bool) {
    let [ax, ay] = k.anchor;
    let m = k.m.map(f64::from);
    let (x, y) = (m[0] * ax + m[3] * ay + m[6], m[1] * ax + m[4] * ay + m[7]);
    p.first_step(x, y, m[1].atan2(m[0]), t, yaw, nod, dt, physics);
    let w = leant(if physics { swung(p, yaw, [x, y], k.anchor) } else { k.m }, k.anchor, k.lean);
    for (v, r) in grid.iter_mut().zip(rest) {
        *v = placed(&w, *r);
    }
}

/// `EarwearPhysics.apply` and `bendHanging` on a head ornament held rigid: what hangs from it hangs from where its
/// carry `k` puts the point it starts to hang at, its host's turn read off that carry (`atan2(m[1], m[0])`), as the
/// reference player's does from its `layerTransform`. Its vertices as its keys have them (or `rest`) bend by its
/// swing in its own space (the carry's inverse times the swing), each by its share, and are stored in f32; the carry
/// (leant) then puts them where it is drawn, as the vertex stage multiplies them (f32). Without physics they keep
/// their keys and the carry alone draws them.
#[allow(clippy::too_many_arguments)]
fn hang_carried(p: &mut Pendulum, k: &crate::attach::Carried, hang: &Hang, grid: &mut [[f32; 2]], rest: &[[f32; 2]], t: f64, yaw: f64, nod: f64, dt: f32, physics: bool) {
    let [fx, fy] = hang.from;
    let h = k.m.map(f64::from);
    let (x, y) = (h[0] * fx + h[3] * fy + h[6], h[1] * fx + h[4] * fy + h[7]);
    p.first_step(x, y, h[1].atan2(h[0]), t, yaw, nod, dt, physics);
    let keyed = k.keyed.as_deref().unwrap_or(rest);
    let w = leant(k.m, k.anchor, k.lean);
    let det = h[0] * h[4] - h[3] * h[1];
    if det == 0.0 {
        // Never so: its carry is its host's turn there, a unit rotation. (`bendHanging` would draw it as it was the
        // frame before; here it is drawn as its keys have it.)
        for (v, r) in grid.iter_mut().zip(keyed) {
            *v = placed(&w, *r);
        }
        return;
    }
    // Without her physics it is not swung (`!enabled`), and bends by its carry over itself, as the reference does.
    let s = if physics { swung(p, yaw, [x, y], hang.from) } else { k.m }.map(f64::from);
    // The swing in its own space: host⁻¹ · swung.
    let (ia, ib, ic, id) = (h[4] / det, -h[1] / det, -h[3] / det, h[0] / det);
    let (r0, r1, r3, r4) = (ia * s[0] + ic * s[1], ib * s[0] + id * s[1], ia * s[3] + ic * s[4], ib * s[3] + id * s[4]);
    let (r6, r7) = (ia * (s[6] - h[6]) + ic * (s[7] - h[7]), ib * (s[6] - h[6]) + id * (s[7] - h[7]));
    for ((v, r), share) in grid.iter_mut().zip(keyed).zip(&hang.weights) {
        let (x, y, share) = (r[0] as f64, r[1] as f64, *share as f64);
        let bent = [(x + share * (r0 * x + r3 * y + r6 - x)) as f32, (y + share * (r1 * x + r4 * y + r7 - y)) as f32];
        *v = placed(&w, bent);
    }
}

/// The swing written in place of a carry, in f32 as the reference player's `layerTransform` is: hung from `at` (where
/// its carry has `pivot`) by its swing in place of its host's turn, foreshortened as it swings toward her, and twisted
/// as her head turns, the XY projection of Rz(roll) Rx(pitch) Ry(twist) (`keyRoll` nil: what swings takes no key of
/// its own).
fn swung(p: &Pendulum, yaw: f64, [x, y]: [f64; 2], [ax, ay]: [f64; 2]) -> [f32; 9] {
    let twist = (yaw * 0.4).clamp(-0.45, 0.45);
    let (s, c) = p.roll.sin_cos();
    let (sp, cp) = p.pitch.sin_cos();
    let (st, ct) = twist.sin_cos();
    let mut w = [(c * ct - s * sp * st) as f32, (s * ct + c * sp * st) as f32, 0.0, (-s * cp) as f32, (c * cp) as f32, 0.0, 0.0, 0.0, 1.0];
    w[6] = (x - w[0] as f64 * ax - w[3] as f64 * ay) as f32;
    w[7] = (y - w[1] as f64 * ax - w[4] as f64 * ay) as f32;
    w
}

/// A carry `w` grown by a standing figure's lean about the point it is held at (`leanAnime25DAttachment`), in f32.
fn leant(mut w: [f32; 9], [ax, ay]: [f64; 2], lean: Option<f64>) -> [f32; 9] {
    if let Some(scale) = lean {
        let f = w.map(f64::from);
        let at = [f[0] * ax + f[3] * ay + f[6], f[1] * ax + f[4] * ay + f[7]];
        for i in [0, 1, 3, 4] {
            w[i] = (w[i] as f64 * scale) as f32;
        }
        let f = w.map(f64::from);
        w[6] = (at[0] - (f[0] * ax + f[3] * ay)) as f32;
        w[7] = (at[1] - (f[1] * ax + f[4] * ay)) as f32;
    }
    w
}

/// Where the carry `w` puts `r`, as the vertex stage multiplies them (f32).
fn placed(w: &[f32; 9], r: [f32; 2]) -> [f32; 2] {
    [w[0] * r[0] + w[3] * r[1] + w[6], w[1] * r[0] + w[4] * r[1] + w[7]]
}

/// A piece cut out of the layer it was drawn into (`bindHangBend`, `bendHanging`): it rides its
/// host at its cut, turning as the host's surface there turns, and below its cut swings as a
/// pendulum, bending over the top of its length (a stiff gem or charm only over its link).
#[derive(Debug, Clone)]
struct Piece {
    layer: usize,
    /// What it was cut out of, whose lean it takes (`cutHost`'s `secondaryDeformation`).
    host: usize,
    anchor: [f32; 2],
    /// Its anchor and a pixel across on its host's own triangle (`RigLayerAttachment.meshSamples`).
    at: [Sample; 2],
    /// Each vertex's share of the swing: none at the cut, all of it below.
    bend: Vec<f32>,
    pendulum: Pendulum,
}

/// Her cut-out pieces, hanging from what they were cut out of.
#[derive(Debug, Clone, Default)]
pub(crate) struct Pieces(Vec<Piece>);

impl Pieces {
    pub fn new(playback: &Playback, mesh: &Mesh) -> Pieces {
        let face = &playback.anchors.face;
        let face_height = face.height() as f64;
        let parts = playback.part_profile.as_ref().map_or(&[][..], |p| &p.parts[..]);
        let mut pieces = Vec::new();
        for (index, layer) in playback.layers.iter().enumerate() {
            let Some(cut) = &layer.cut else { continue };
            let Some(host) = playback.layers.iter().position(|l| l.name == cut.from) else { continue };
            let (Some(range), Some(Some(_))) = (mesh.ranges[index].clone(), mesh.ranges.get(host)) else { continue };
            let span = &mesh.spans[host];
            let triangles = &mesh.indices[span.start as usize..span.end as usize];
            let Some(origin) = contact::locate(&mesh.rest, triangles, [cut.anchor[0] as f64, cut.anchor[1] as f64]) else { continue };
            let Some(across) = origin.offset(&mesh.rest, [1.0, 0.0]) else { continue };
            let Some(part) = crate::split::cut_index(&layer.name).and_then(|i| parts.get(i)) else { continue };
            // Its pendulum runs from its cut to the bottom of its drawing (`bindPartPhysics`).
            let length = (layer.y + layer.h).max(part.bounds[3]) as f64 - cut.anchor[1] as f64;
            if face_height <= 0.0 || length <= face_height * 0.05 {
                continue;
            }
            let side = if cut.anchor[0] < face.center().0 { -1.0 } else { 1.0 };
            let reach = if part.stiffness >= 0.5 { 0.25 } else { 0.6 } * ((layer.y + layer.h - cut.anchor[1]) as f64).max(1.0);
            let bend = mesh.rest[range]
                .iter()
                .map(|p| {
                    let t = ((p[1] - cut.anchor[1]) as f64 / reach).clamp(0.0, 1.0);
                    (t * t * (3.0 - 2.0 * t)) as f32
                })
                .collect();
            pieces.push(Piece { layer: index, host, anchor: cut.anchor, at: [origin, across], bend, pendulum: Pendulum::new(length, face_height, side, Some(Tuning::of(part))) });
        }
        Pieces(pieces)
    }

    /// Hangs each piece in `positions` from where its host has been carried this frame at `t`.
    /// `lean`: a standing figure leaning toward you or away (`ahead`, how far her head besides),
    /// whose pieces grow with their host there, about their cut (`leanAnime25DAttachment`).
    /// Without her `physics` each rides its host unbent (`bendHanging` from an unswung pendulum).
    #[allow(clippy::too_many_arguments)]
    pub fn apply(&mut self, positions: &mut [[f32; 2]], mesh: &Mesh, d: &Driver, t: f64, dt: f32, lean: Option<&crate::figure::Body>, physics: bool) {
        let (yaw, nod) = (d[Key::angleX] as f64, d[Key::angleY] as f64);
        for p in &mut self.0 {
            let Some(range) = mesh.ranges[p.layer].clone() else { continue };
            p.pendulum.ahead = lean.map_or(0.0, |b| b.head_ahead());
            let grown = lean.and_then(|b| b.lean_scale(p.host, [p.anchor[0] as f64, p.anchor[1] as f64])).unwrap_or(1.0);
            let (a, b) = (p.at[0].carried(&mesh.rest, positions), p.at[1].carried(&mesh.rest, positions));
            // Its host's surface carries its rotation only, not its stretch.
            let host_roll = (b[1] - a[1]).atan2(b[0] - a[0]);
            p.pendulum.first_step(a[0], a[1], host_roll, t, yaw, nod, dt, physics);
            let (hs, hc) = host_roll.sin_cos();
            let (s, c) = p.pendulum.roll.sin_cos();
            let (sp, cp) = p.pendulum.pitch.sin_cos();
            // Twisted as her head turns, as an earring is.
            let (st, ct) = (yaw * 0.4).clamp(-0.45, 0.45).sin_cos();
            for (i, v) in positions[range.clone()].iter_mut().enumerate() {
                let rest = mesh.rest[range.start + i];
                let (dx, dy) = ((rest[0] - p.anchor[0]) as f64, (rest[1] - p.anchor[1]) as f64);
                let held = [dx * hc - dy * hs, dx * hs + dy * hc];
                let (x, y) = (ct * dx, sp * st * dx + cp * dy);
                let swung = [x * c - y * s, x * s + y * c];
                let w = if physics { p.bend[i] as f64 } else { 0.0 };
                *v = [(a[0] + (held[0] + w * (swung[0] - held[0])) * grown) as f32, (a[1] + (held[1] + w * (swung[1] - held[1])) * grown) as f32];
            }
        }
    }

    #[cfg(test)]
    pub fn rolls(&self) -> Vec<f64> {
        self.0.iter().map(|p| p.pendulum.roll).collect()
    }
}

/// Where her head carries a rest point of a layer, from its grid.
fn carried(grid: &[[f32; 2]], cols: usize, rows: usize, layer: &Layer, p: [f32; 2]) -> [f32; 2] {
    let u = ((p[0] - layer.x) / layer.w.max(1e-3) * cols as f32).clamp(0.0, cols as f32);
    let v = ((p[1] - layer.y) / layer.h.max(1e-3) * rows as f32).clamp(0.0, rows as f32);
    let (i, j) = ((u.floor() as usize).min(cols - 1), (v.floor() as usize).min(rows - 1));
    let (fu, fv) = (u - i as f32, v - j as f32);
    let at = |i: usize, j: usize| grid[j * (cols + 1) + i];
    let mix = |a: [f32; 2], b: [f32; 2], f: f32| [a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f];
    mix(mix(at(i, j), at(i + 1, j), fu), mix(at(i, j + 1), at(i + 1, j + 1), fu), fv)
}

/// A layer's drawing as its alpha.
struct Image<'a> {
    pixels: &'a [u8],
    stride: usize,
    origin: [usize; 2],
    width: usize,
    height: usize,
}

impl<'a> Image<'a> {
    fn of(layer: &Layer, atlas: &'a Atlas) -> Option<Image<'a>> {
        let (aw, ah) = (atlas.width as usize, atlas.height as usize);
        let x0 = (layer.atlas.x as f64 * aw as f64).round() as usize;
        let y0 = (layer.atlas.y as f64 * ah as f64).round() as usize;
        let width = ((layer.atlas.w as f64 * aw as f64).round() as usize).min(aw.saturating_sub(x0));
        let height = ((layer.atlas.h as f64 * ah as f64).round() as usize).min(ah.saturating_sub(y0));
        (width > 0 && height > 0).then_some(Image { pixels: atlas.levels.first()?, stride: aw, origin: [x0, y0], width, height })
    }

    fn alpha(&self, x: usize, y: usize) -> u8 {
        self.pixels[((self.origin[1] + y) * self.stride + self.origin[0] + x) * 4 + 3]
    }

    /// Its rows with any pixel at least `threshold`, first and last.
    fn rows(&self, threshold: u8) -> Option<(usize, usize)> {
        let drawn = |y: &usize| (0..self.width).any(|x| self.alpha(x, *y) >= threshold);
        Some(((0..self.height).find(drawn)?, (0..self.height).rev().find(drawn)?))
    }

    /// Where it meets the ear: the middle of its top eighth or so, by alpha (`footprint`,
    /// `centroid`), or near its top in the middle when it shows nothing.
    fn attachment(&self, layer: &Layer) -> [f32; 2] {
        let fallback = [layer.x + layer.w / 2.0, layer.y + layer.h * 0.12];
        let Some((top, bottom)) = self.rows(16) else { return fallback };
        let root = bottom.min((top as f32 + (bottom - top + 1) as f32 * 0.12).floor() as usize);
        let (mut mass, mut sx, mut sy) = (0.0, 0.0, 0.0);
        for y in top..=root {
            for x in 0..self.width {
                let alpha = self.alpha(x, y);
                if alpha >= 16 {
                    let w = alpha as f32 / 255.0;
                    mass += w;
                    sx += w * (layer.x + (x as f32 + 0.5) / self.width as f32 * layer.w);
                    sy += w * (layer.y + (y as f32 + 0.5) / self.height as f32 * layer.h);
                }
            }
        }
        if mass > 0.0 { [sx / mass, sy / mass] } else { fallback }
    }

    /// How long it hangs below `attachment_y` when its drawing is tall and narrow enough to hang.
    fn hangs(&self, layer: &Layer, attachment_y: f32, face_height: f64) -> Option<f64> {
        let (top, bottom) = self.rows(32)?;
        let columns: Vec<usize> = (0..self.width).filter(|x| (top..=bottom).any(|y| self.alpha(*x, y) >= 32)).collect();
        let width = (columns.last()? - columns.first()? + 1) as f64 * layer.w as f64 / self.width as f64;
        let height = (bottom - top + 1) as f64 * layer.h as f64 / self.height as f64;
        if height < face_height * 0.09 || height < width * 1.25 {
            return None;
        }
        let length = layer.y as f64 + (bottom + 1) as f64 * layer.h as f64 / self.height as f64 - attachment_y as f64;
        (length > 0.0).then_some(length)
    }
}
