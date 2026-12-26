//! Her earrings swinging (`RigEarwearPhysics`, `RigPartPhysics`): each hangs as a pendulum from
//! where it meets her ear, carried by her head; as the head moves it lags, swings and settles, by
//! what the import's inventory says it is made of. Anything else held rigid where it is pinned (a
//! charm, a bag, a hair ornament) swings the same way when the inventory says it hangs on its own
//! (`bindHanging`).

use crate::driver::{Driver, Key};
use crate::mesh::Mesh;
use crate::rest_brake::RestBrake;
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
    pub(crate) fn of(part: &Part) -> Tuning {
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
    /// Frames left that hang it still as it rests from where they find its host (earwearPhysics.ts `hanging`,
    /// `hang_still`).
    hanging: u8,
    /// Whether it is brought to rest once what it hangs from is still (`rest_brake`), or rings out as its spring does.
    settles: bool,
    brake: RestBrake,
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
            hanging: 0,
            settles: true,
            brake: RestBrake::default(),
        }
    }

    /// One that rings out as its spring does: what hangs from her hair or from a head ornament.
    pub fn ringing(mut self) -> Pendulum {
        self.settles = false;
        self
    }

    /// For a package taken in place of another (`hangStill`): its next two frames hang it still as it hangs from where
    /// they find its host, the first of them on bones not yet posed, rather than carried as drawn and then swung by the
    /// jump.
    pub(crate) fn hang_still(&mut self) {
        self.hanging = 2;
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
        if enabled && self.hanging > 0 {
            // A repeat of a frame does not count.
            if dt != 0.0 || self.time.is_none() {
                self.hanging -= 1;
            }
            // Where the spring below rests: a share of the host's roll, and no pitch.
            self.roll = host_roll * 0.15;
            self.pitch = 0.0;
            self.roll_velocity = 0.0;
            self.pitch_velocity = 0.0;
            self.has_velocity = false;
        } else if !enabled || self.time.is_none() || !(0.0..=0.1).contains(&dt) || jump > self.face_height * 0.4 {
            self.brake.reset();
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
            let omega = omega2.sqrt();
            if self.settles && self.has_velocity {
                self.brake.carry(dt, v[0], v[2], crate::glint::js_hypot_of([a[0], a[1], a[2]]) / omega);
            }
            let (roll_limit, pitch_limit) = (0.65 * self.tuning.reach, 0.55 * self.tuning.reach);
            // `RigEarwearPhysics`: `ceil(dt * 240)`, as it works it.
            let count = (dt * 240.0).ceil().max(1.0);
            let h = dt / count;
            for _ in 0..count as u32 {
                let rate = self.brake.rate(omega);
                let spring = rate * rate;
                let damping = 2.0 * self.brake.damping(self.tuning.damping / 2.0) * rate;
                self.roll_velocity += (-spring * (self.roll - host_roll * 0.15).sin() - damping * self.roll_velocity + (a[0] * self.roll.cos() + a[1] * self.roll.sin()) / self.length) * h;
                self.pitch_velocity += (-spring * self.pitch.sin() - damping * self.pitch_velocity + (-a[2] * self.pitch.cos() + a[1] * self.pitch.sin()) / self.length) * h;
                self.roll += self.roll_velocity * h;
                self.pitch += self.pitch_velocity * h;
                // Its foot goes against the roll, and with the pitch.
                if self.settles {
                    self.brake.step(h, [host_roll * 0.15 - self.roll, self.pitch], [-self.roll_velocity, self.pitch_velocity]);
                }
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

    /// Frames left that hang it still (`hang_still`).
    #[cfg(test)]
    pub(crate) fn hanging_frames(&self) -> u8 {
        self.hanging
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
    let [x, y, w, h] = layer.rect();
    (count > 0.0).then(|| [x + sum / count / width as f64 * w, y + (pinned + 1) as f64 / height as f64 * h])
}

/// `longEar`: whether the ear on a side of her head is a long one (an elf's), drawn past her face's edge by more than half
/// its half-width: it still stands out past her cheek at a full turn away. A layer reaching up over her face says nothing
/// of it: a cat's ears may be drawn there, in one with her own.
fn long_ear(side: f32, playback: &Playback) -> bool {
    let face = &playback.anchors.face;
    let (x0, x1) = (face.x0 as f64, face.x1 as f64);
    playback.layers.iter().filter(|l| matches!(l.role.as_str(), "ears" | "ears-l" | "ears-r")).any(|ear| {
        let [x, y, w, _] = ear.rect();
        y >= face.y0 as f64 && (if side > 0.0 { x + w - x1 } else { x0 - x }) > 0.5 * (x1 - x0) / 2.0
    })
}

/// An earring drawn over her face by more than this share of it lies on it; one beside it only touches its edge
/// (`LIES_ON_FACE`).
const LIES_ON_FACE: f64 = 0.02;

/// `liesOnFace`: whether an earring, all its layers together (`pieces`), is drawn over her face at rest: it stays there,
/// in front, however her head turns.
fn lies_on_face<'a>(pieces: impl Iterator<Item = &'a Layer>, face: &Layer, atlas: &Atlas) -> bool {
    let Some(skin) = Image::of(face, atlas) else { return false };
    let [face_x, face_y, face_w, face_h] = face.rect();
    let (mut drawn, mut over) = (0usize, 0usize);
    for piece in pieces {
        let Some(image) = Image::of(piece, atlas) else { continue };
        let [x, y, w, h] = piece.rect();
        for row in 0..image.height {
            for column in (0..image.width).filter(|&column| image.alpha(column, row) >= 128) {
                drawn += 1;
                let across = ((x + ((column as f64 + 0.5) * w) / image.width as f64 - face_x) * skin.width as f64 / face_w).floor();
                let down = ((y + ((row as f64 + 0.5) * h) / image.height as f64 - face_y) * skin.height as f64 / face_h).floor();
                if across < 0.0 || down < 0.0 || across >= skin.width as f64 || down >= skin.height as f64 {
                    continue;
                }
                over += usize::from(skin.alpha(across as usize, down as usize) >= 128);
            }
        }
    }
    over as f64 > drawn as f64 * LIES_ON_FACE
}

/// An earring on a side of her head, and whether it is behind her face now.
#[derive(Debug, Clone)]
struct Beside {
    layer: usize,
    /// +1 on the right of the picture (`earSideOf`).
    side: f32,
    behind: bool,
}

/// Her swinging earrings.
#[derive(Debug, Clone)]
pub(crate) struct Earwear {
    earrings: Vec<Earring>,
    /// The earrings on a side of her head: not one in front of her face or drawn over it (`lies_on_face`), nor on a long
    /// ear (`long_ear`), which never go behind it.
    sides: Vec<Beside>,
}

impl Earwear {
    pub fn new(playback: &Playback, mesh: &Mesh, atlas: Option<&Atlas>) -> Earwear {
        let face = &playback.anchors.face;
        let face_height = face.height() as f64;
        let mut earrings = Vec::new();
        let mut sides = Vec::new();
        let groups = crate::attach::earring_groups(playback, &playback.attachments);
        let skin = playback.layers.iter().find(|l| l.role == "face");
        // By all the layers it is drawn in (`earringSide`).
        let on_face = |layer: usize| {
            let group = groups.iter().find(|group| group.iter().any(|&k| playback.attachments[k].0 == layer));
            let pieces = group.map_or_else(|| vec![layer], |group| group.iter().map(|&k| playback.attachments[k].0).collect());
            skin.zip(atlas).is_some_and(|(skin, atlas)| lies_on_face(pieces.iter().map(|&i| &playback.layers[i]), skin, atlas))
        };
        for (index, layer) in playback.layers.iter().enumerate() {
            if mesh.ranges.get(index).is_none_or(|r| r.is_none()) || layer.cut.is_some() {
                continue;
            }
            let earwear = layer.role == "earwear";
            // Held rigid where it is attached, it hangs from there (`bindHangingPhysics`): an earring, or anything
            // else the inventory says hangs on its own. One attached to nothing (on no ear, nor anything else) is no
            // earring that swings, nor one on a side of her head (`earSide`): it is drawn as her head has it.
            let Some(crate::attach::Held::Rigid(hold)) = playback.attachments.iter().find(|(l, _)| *l == index).map(|(_, h)| h) else { continue };
            let moving = playback.part_profile.as_ref().and_then(|p| p.parts.iter().find(|p| p.layer.as_deref() == Some(layer.name.as_str()) && p.motion != PartMotion::Rigid));
            if !earwear && !moving.is_some_and(|p| p.separate) {
                continue;
            }
            let image = atlas.and_then(|atlas| Image::of(layer, atlas));
            let anchor = [hold.anchor[0] as f32, hold.anchor[1] as f32];
            let out = (anchor[0] - face.center().0) / ((face.x1 - face.x0) / 2.0).max(1.0);
            if earwear && out.abs() >= 0.3 && !long_ear(out.signum(), playback) && !on_face(index) {
                sides.push(Beside { layer: index, side: out.signum(), behind: false });
            }
            // By chains it is given it bends instead (`carried_swing`).
            if crate::given_chains::of(layer, playback.part_profile.as_ref()).is_some() {
                continue;
            }
            if layer.phys.is_some() || layer.fade.is_some() || face_height <= 0.0 {
                continue;
            }
            let side = if anchor[0] < face.center().0 { -1.0 } else { 1.0 };
            // A head ornament is pinned in her hair: only what hangs from it swings (`bindHanging`).
            if let Some(part) = moving.filter(|p| p.separate && layer.role == "headwear") {
                let Some(from) = image.as_ref().and_then(|i| ornament_hang_start(layer, i.width, i.height, |x, y| i.alpha(x, y))) else { continue };
                let length = layer.bottom() - from[1];
                if length > face_height * 0.05 {
                    let blend = HANG_BLEND * length.max(1.0);
                    let rest = mesh.ranges[index].clone().map_or(&[][..], |r| &mesh.rest[r]);
                    let hang = rest.iter().map(|p| crate::shell::smooth((p[1] as f64 - from[1]) / blend) as f32).collect();
                    let pendulum = Pendulum::new(length, face_height, side, Some(Tuning::of(part))).ringing();
                    earrings.push(Earring { layer: index, pendulum, hang: Some(Hang { from, weights: hang }) });
                }
                continue;
            }
            let pendulum = match moving {
                // A part the inventory says hangs on its own swings from its anchor to the bottom of
                // its drawing, by what it is made of (`bindPartPhysics`).
                Some(part) if part.separate => {
                    let length = layer.bottom().max(part.bounds[3] as f64) - anchor[1] as f64;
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
                earrings.push(Earring { layer: index, pendulum, hang: None });
            }
        }
        Earwear { earrings, sides }
    }

    /// For a package taken in place of another: each earring hangs still from where its next two frames find it.
    pub(crate) fn hang_still(&mut self) {
        for e in &mut self.earrings {
            e.pendulum.hang_still();
        }
    }

    /// Each earring's frames left hanging still (`hang_still`), then each cut piece's.
    #[cfg(test)]
    pub(crate) fn hanging_frames(&self, pieces: &Pieces) -> Vec<u8> {
        self.earrings.iter().map(|e| &e.pendulum).chain(pieces.0.iter().map(|p| &p.pendulum)).map(Pendulum::hanging_frames).collect()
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

    /// The earrings her face hides what it covers of, her head turned by `sine` toward +x: each from its side's turning
    /// away by 2° until it is back within 0.5°, so a head held still by either does not go back and forth
    /// (`earBehindFace`). Beside her face at rest, it is nowhere on it yet as that begins.
    pub fn behind(&mut self, sine: f64) -> Vec<(usize, f32)> {
        let (from, to) = (2f64.to_radians().sin(), 0.5f64.to_radians().sin());
        for e in &mut self.sides {
            e.behind = e.side as f64 * sine >= (if e.behind { to } else { from });
        }
        self.sides.iter().filter(|e| e.behind).map(|e| (e.layer, 1.0)).collect()
    }

    #[cfg(test)]
    pub(crate) fn swinging_sides(&self) -> Vec<(usize, f64)> {
        self.earrings.iter().map(|e| (e.layer, e.pendulum.side)).collect()
    }

    /// Swings each earring in `positions` (carried by her head) at `t`; without her `physics` it
    /// hangs as her head carries it, neither swung nor twisted (`earwearPhysics.ts` `!enabled`).
    /// `k`: the carry this frame of an accessory held rigid (`Attachment::apply`); if it is one of these it swings from
    /// it, as the reference player's does from its `layerTransform`, and `rest` is what that carries (its own
    /// vertices as they rest this frame). What swings whole is left its swing as its carry is drawn (`Carried::drawn`).
    /// Right after its carry, before those of what is worn on it (`layAttached`).
    #[allow(clippy::too_many_arguments)]
    pub fn apply(&mut self, positions: &mut [[f32; 2]], rest: &[[f32; 2]], k: &mut crate::attach::Carried, mesh: &Mesh, d: &Driver, t: f64, dt: f32, ahead: f64, physics: bool) {
        let (yaw, nod) = (d[Key::angleX], d[Key::angleY]);
        let layer = k.layer;
        for e in self.earrings.iter_mut().filter(|e| e.layer == layer) {
            e.pendulum.ahead = ahead;
            let Some(range) = mesh.ranges[e.layer].clone() else { continue };
            let (grid, rest) = (&mut positions[range.clone()], &rest[range]);
            match &e.hang {
                None => swing_carried(&mut e.pendulum, k, grid, rest, t, yaw, nod, dt, physics),
                Some(hang) => hang_carried(&mut e.pendulum, k, hang, grid, rest, t, yaw, nod, dt, physics),
            }
        }
    }
}

/// `EarwearPhysics.apply` on an earring held rigid: it hangs from where its carry `k` puts the point it is held at,
/// its host's turn read off that carry (`atan2(m[1], m[0])`), and its swing is written in place of the carry, in
/// f32 as the reference player's `layerTransform` is; then its lean (`leanAnime25DAttachment`), and its vertices
/// where that carries `rest`, as the vertex stage multiplies them (f32). Without physics it keeps its carry (leant).
#[allow(clippy::too_many_arguments)]
fn swing_carried(p: &mut Pendulum, k: &mut crate::attach::Carried, grid: &mut [[f32; 2]], rest: &[[f32; 2]], t: f64, yaw: f64, nod: f64, dt: f32, physics: bool) {
    let [ax, ay] = k.anchor;
    let m = k.m.map(f64::from);
    let (x, y) = (m[0] * ax + m[3] * ay + m[6], m[1] * ax + m[4] * ay + m[7]);
    p.first_step(x, y, m[1].atan2(m[0]), t, yaw, nod, dt, physics);
    let w = leant(if physics { swung(p, yaw, [x, y], k.anchor) } else { k.m }, k.anchor, k.lean);
    k.drawn = w;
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
    let w = k.drawn;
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
pub(crate) fn swung(p: &Pendulum, yaw: f64, [x, y]: [f64; 2], [ax, ay]: [f64; 2]) -> [f32; 9] {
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
pub(crate) fn leant(mut w: [f32; 9], [ax, ay]: [f64; 2], lean: Option<f64>) -> [f32; 9] {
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
    /// Its anchor and a pixel across on its host's own triangle (`RigLayerAttachment.meshSamples`), or carried as
    /// points of its host where its anchor lies on none of its triangles.
    at: crate::attach::At,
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
            // Cut out of her neck drawn through her collar's opening, it hangs from the opening (`attachmentHosts`);
            // out of a garment along its drawing, from its even cells (`hostIndices`).
            let at = crate::attach::At::bind(playback, mesh, host, [cut.anchor[0] as f64, cut.anchor[1] as f64]);
            let Some(part) = crate::split::cut_index(&layer.name).and_then(|i| parts.get(i)) else { continue };
            // Its pendulum runs from its cut to the bottom of its drawing (`bindPartPhysics`).
            let length = layer.bottom().max(part.bounds[3] as f64) - cut.anchor[1] as f64;
            if face_height <= 0.0 || length <= face_height * 0.05 {
                continue;
            }
            let side = if cut.anchor[0] < face.center().0 { -1.0 } else { 1.0 };
            let reach = if part.stiffness >= 0.5 { 0.25 } else { 0.6 } * (layer.bottom() - cut.anchor[1] as f64).max(1.0);
            let bend = mesh.rest[range]
                .iter()
                .map(|p| {
                    let t = ((p[1] - cut.anchor[1]) as f64 / reach).clamp(0.0, 1.0);
                    (t * t * (3.0 - 2.0 * t)) as f32
                })
                .collect();
            let mut pendulum = Pendulum::new(length, face_height, side, Some(Tuning::of(part)));
            // Cut out of her hair or of a head ornament it rings out as they do; any other is brought to rest.
            let role = &playback.layers[host].role;
            if role == "headwear" || role.ends_with("hair") {
                pendulum = pendulum.ringing();
            }
            pieces.push(Piece { layer: index, host, anchor: cut.anchor, at, bend, pendulum });
        }
        Pieces(pieces)
    }

    /// Hangs each piece in `positions` from where its host has been carried this frame at `t`.
    /// `lean`: a standing figure leaning toward you or away (`ahead`, how far her head besides),
    /// whose pieces grow with their host there, about their cut (`leanAnime25DAttachment`).
    /// Without her `physics` each rides its host unbent (`bendHanging` from an unswung pendulum).
    #[allow(clippy::too_many_arguments)]
    pub fn apply(&mut self, positions: &mut [[f32; 2]], mesh: &Mesh, d: &Driver, t: f64, dt: f32, lean: Option<&crate::figure::Body>, physics: bool) {
        let (yaw, nod) = (d[Key::angleX], d[Key::angleY]);
        for p in &mut self.0 {
            let Some(range) = mesh.ranges[p.layer].clone() else { continue };
            p.pendulum.ahead = lean.map_or(0.0, |b| b.head_ahead());
            let grown = lean.and_then(|b| b.lean_scale(p.host, [p.anchor[0] as f64, p.anchor[1] as f64])).unwrap_or(1.0);
            let [a, b] = p.at.carried(mesh, positions);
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

    /// For a package taken in place of another: each piece hangs still from where its next two frames find its host.
    pub(crate) fn hang_still(&mut self) {
        for p in &mut self.0 {
            p.pendulum.hang_still();
        }
    }

    /// Whether `layer` is one of them, hung where it was cut.
    pub(crate) fn holds(&self, layer: usize) -> bool {
        self.0.iter().any(|p| p.layer == layer)
    }

    /// Their anchors on none of their hosts' triangles, to be placed each frame before they hang from them.
    pub(crate) fn lones(&mut self) -> impl Iterator<Item = &mut crate::attach::Lone> {
        self.0.iter_mut().filter_map(|p| p.at.lone())
    }

    #[cfg(test)]
    pub fn rolls(&self) -> Vec<f64> {
        self.0.iter().map(|p| p.pendulum.roll).collect()
    }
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

    /// How long it hangs below `attachment_y` when its drawing is tall and narrow enough to hang.
    fn hangs(&self, layer: &Layer, attachment_y: f32, face_height: f64) -> Option<f64> {
        let (top, bottom) = self.rows(32)?;
        let columns: Vec<usize> = (0..self.width).filter(|x| (top..=bottom).any(|y| self.alpha(*x, y) >= 32)).collect();
        let [_, y, w, h] = layer.rect();
        let width = (columns.last()? - columns.first()? + 1) as f64 * w / self.width as f64;
        let height = (bottom - top + 1) as f64 * h / self.height as f64;
        if height < face_height * 0.09 || height < width * 1.25 {
            return None;
        }
        let length = y + (bottom + 1) as f64 * h / self.height as f64 - attachment_y as f64;
        (length > 0.0).then_some(length)
    }
}
