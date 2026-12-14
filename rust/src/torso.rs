//! Her torso turning with her head (`RigTorso`): as she looks aside her upper body follows a
//! share of it, her clothes moving across a cylinder seen in perspective, her neck and head carried
//! along at its foot.

use crate::chest::Shape;
use crate::package::{Playback, TorsoProfile};
use crate::pitch::Rotation;
use crate::shell::smooth;

/// The torso follows this share of the head's turn (`headYawShare`).
pub(crate) const HEAD_YAW_SHARE: f64 = 0.45;
/// `FIGURE_BODY_YAW`, `FIGURE_LOOK_SHARE`, `FIGURE_MAX_YAW`.
const FIGURE_BODY_YAW: f64 = 0.35;
const FIGURE_LOOK_SHARE: f64 = 0.2;
const FIGURE_MAX_YAW: f64 = 0.45;
/// A sleeve keeps this share of the turn at its anchor (`sleeveTransmission`).
pub(crate) const SLEEVE: f64 = 0.85;

/// Its turn, in radians, with the velocity it carries when its target moves (`YawState`).
#[derive(Debug, Clone, Default)]
pub(crate) struct Torso {
    value: f64,
    velocity: f64,
}

impl Torso {
    /// Toward `angle_x`'s share and the body's sway, critically damped at 12 (`YawState.step`).
    /// Standing, she turns with her sway, about 20° toward the leg she goes over at her full range,
    /// a look carrying her torso round by a fifth of a bust's follow, within 0.45 rad.
    /// What is directed (`(turn, share)`) takes its share of the turn over, at the head's share.
    pub fn step(&mut self, angle_x: f64, body: f64, dt: f64, follow: f64, standing: bool, (turn, share): (f64, f64)) -> f64 {
        let raw = angle_x * HEAD_YAW_SHARE * follow.clamp(0.0, 1.0) * if standing { FIGURE_LOOK_SHARE } else { 1.0 } + body * if standing { FIGURE_BODY_YAW } else { 0.1 };
        let target = if standing { raw.clamp(-FIGURE_MAX_YAW, FIGURE_MAX_YAW) } else { raw };
        if dt.is_finite() && dt > 0.0 && target.is_finite() {
            let displacement = self.value - target;
            let coefficient = self.velocity + 12.0 * displacement;
            let decay = (-12.0 * dt).exp();
            self.value = target + (displacement + coefficient * dt) * decay;
            self.velocity = (self.velocity - 12.0 * coefficient * dt) * decay;
        }
        let share = if share.is_finite() { share.clamp(0.0, 1.0) } else { 0.0 };
        self.value * (1.0 - share) + if turn.is_finite() { turn.clamp(-1.0, 1.0) } else { 0.0 } * HEAD_YAW_SHARE
    }
}

/// How far the torso's turn `yaw` carries a point at `x` across, as much as `blend` takes it
/// (`RigTorso.offset`, without the chest's swell).
pub(crate) fn offset_x(x: f64, p: &TorsoProfile, yaw: f64, blend: f64) -> f64 {
    offset_x_at(x, p, yaw, blend, 1.0)
}

/// The same, its front standing out `depth` of the trunk's depth.
pub(crate) fn offset_x_at(x: f64, p: &TorsoProfile, yaw: f64, blend: f64, depth: f64) -> f64 {
    offset([x, 0.0], p, yaw, blend, None, depth)
}

/// `RigTorso.offset`: a point of her top at `point` stands out on the cylinder, and further
/// where `chest` swells it (by its breath's `volume`, and as far as the point's share of her chest as her rig skins
/// her top, `WeightField`), most on the side turning toward you, which also pushes her outline out a little.
/// `depth` is the share of the cylinder's depth her front stands out at there (`figureFrontDepth`).
pub(crate) fn offset(point: [f64; 2], p: &TorsoProfile, yaw: f64, blend: f64, chest: Option<(&Shape, f64, f64)>, depth: f64) -> f64 {
    offset_by(point, p, &Rotation::of(yaw), blend, chest, depth)
}

/// `offset` for a turn given as its rotation (a part of her that lags her chest's).
pub(crate) fn offset_by(point: [f64; 2], p: &TorsoProfile, rotation: &Rotation, blend: f64, chest: Option<(&Shape, f64, f64)>, depth: f64) -> f64 {
    if !p.enabled || blend <= 0.0 || !rotation.active {
        return 0.0;
    }
    let x = point[0] - p.center_x;
    let normalized = x / p.radius_x;
    // Given a neck's depth (a standing figure's always, a bust's as her package gives it), her cylinder falls away no
    // steeper than near its edge (`figureRound`).
    let round = if p.neck_depth.is_some() { figure_round(normalized.abs()) } else { (1.0 - (normalized * normalized).min(1.0)).max(0.0).sqrt() };
    let mut z = round * p.radius_z * depth;
    let s = rotation.sine;
    let mut silhouette = 0.0;
    if let Some((chest, volume, skin)) = chest {
        let (nx, ny) = ((point[0] - chest.center_x) / chest.radius_x, (point[1] - chest.center_y) / chest.radius_y);
        let distance = nx.abs().max(ny.abs());
        if distance < 1.5 {
            let direction = (s * 4.0).clamp(-1.0, 1.0);
            let side = if nx < 0.0 { -1.0 } else { 1.0 };
            let toward = side * direction;
            let fade = smooth((1.5 - distance) / 0.28);
            let paired = chest.field.weight(nx, ny, skin) * fade;
            let field = &chest.field;
            let gain = 1.0 + field.near_depth_gain * toward.max(0.0) + field.far_depth_gain * (-toward).max(0.0);
            z += p.radius_z * field.depth_ratio * chest.scale * volume.clamp(0.9, 1.1) * paired * gain;
            let edge = smooth((normalized.abs() - 0.2) / 0.5) * smooth((1.18 - normalized.abs()) / 0.35);
            silhouette = side * p.radius_x * field.silhouette_ratio * chest.scale * paired * fade * toward.max(0.0) * edge;
        }
    }
    (turned_x(x, z, p, rotation) + silhouette) * blend
}

/// `FIGURE_EDGE_FROM`: a standing figure's cylinder falls away to its edge no steeper than it does
/// at this share of its half-width, and on at that slope a little past it: a circle's upright side
/// carried her far side's clothes across faster than they are wide, folding them over themselves.
const FIGURE_EDGE_FROM: f64 = 0.86;

/// `figureRound`.
fn figure_round(across: f64) -> f64 {
    let height = (1.0 - FIGURE_EDGE_FROM * FIGURE_EDGE_FROM).sqrt();
    if across <= FIGURE_EDGE_FROM {
        return (1.0 - across * across).sqrt();
    }
    (height - (across - FIGURE_EDGE_FROM) * (FIGURE_EDGE_FROM / height)).max(0.0)
}

/// `turnedX`: how far across a point `x` from the turn's axis and `z` out toward you shows once turned.
fn turned_x(x: f64, z: f64, p: &TorsoProfile, rotation: &Rotation) -> f64 {
    let (rotated_x, rotated_z) = (x * rotation.cosine + z * rotation.sine, -x * rotation.sine + z * rotation.cosine);
    let focal = (p.radius_z * 6.0).max(1.0);
    let rotated_scale = focal / (focal - rotated_z * 0.5).max(1.0);
    let rest_scale = focal / (focal - z * 0.5).max(1.0);
    rotated_x * rotated_scale - x * rest_scale
}

/// `anime25DTurnedScale`: how much larger what is `x` from the turn's axis shows once turned.
pub(crate) fn turned_scale(x: f64, p: &TorsoProfile, rotation: &Rotation) -> f64 {
    if !p.enabled || !rotation.active {
        return 1.0;
    }
    let focal = (p.radius_z * 6.0).max(1.0);
    focal / (focal + x * rotation.sine * 0.5).max(1.0)
}

/// `anime25DTurnedOffsetX`: the same for what turns about its axis without being on the cylinder
/// (a limb's column), `x` from the axis and standing `z` out toward you.
pub(crate) fn turned_offset_x(x: f64, z: f64, p: &TorsoProfile, rotation: &Rotation, blend: f64) -> f64 {
    if !p.enabled || blend <= 0.0 || !rotation.active {
        return 0.0;
    }
    turned_x(x, z, p, rotation) * blend
}

/// Where a sleeve hangs from on the cylinder: its anchor, within 0.8 of the half-width
/// (`sleeveAnchor`).
pub(crate) fn sleeve_anchor(x: f64, p: &TorsoProfile) -> f64 {
    let radius = p.radius_x.max(1.0);
    p.center_x + ((x - p.center_x) / radius).clamp(-0.8, 0.8) * radius
}

/// `FIGURE_TORSO_DEPTH`, `FIGURE_NECK_DEPTH`, `FIGURE_BODY_EDGE`, `FIGURE_BODY_EDGE_FADE`: a
/// standing figure's trunk, as a drawn turn shows it: the front of the chest and skirt travels
/// across while the head, arms and legs hold near the turn's axis (her limbs are columns of their
/// own about it, `columns.rs`).
pub(crate) const FIGURE_TORSO_DEPTH: f64 = 0.75;
pub(crate) const FIGURE_NECK_DEPTH: f64 = 0.25;
const FIGURE_BODY_EDGE: f64 = 1.25;
const FIGURE_BODY_EDGE_FADE: f64 = 0.3;

/// Her torso's cylinder, where her shell and it are on (a package's torso is always there, in
/// range), and how far it turns her as her head's ball has come in (`activation`):
/// `torsoShellBlend`. Standing, she turns on the whole of a deeper cylinder, her neck near its
/// axis (`figureProfile`).
pub(crate) fn cylinder(playback: &Playback, activation: f64) -> Option<(TorsoProfile, f64)> {
    let shell = &playback.shell_profile;
    let torso = &shell.torso;
    if !shell.enabled || !torso.enabled {
        return None;
    }
    if playback.anchors.ground_y.is_some() {
        let figure = TorsoProfile { radius_z: torso.radius_x * FIGURE_TORSO_DEPTH, neck_depth: Some(FIGURE_NECK_DEPTH), ..torso.clone() };
        return Some((figure, activation));
    }
    Some((torso.clone(), shell.blend * activation * torso.blend))
}

/// How far the turn carries her neck's foot, and her head on it, across (`neckOffsetX`).
pub(crate) fn neck_offset(playback: &Playback, activation: f64, yaw: f64) -> f32 {
    cylinder(playback, activation).map_or(0.0, |(t, blend)| offset([playback.anchors.neck_pivot.x as f64, 0.0], &t, yaw, blend, None, t.neck_depth.unwrap_or(1.0)) as f32)
}

/// `figureFrontDepth`: how far out her front stands at `rest_y`, as a share of her trunk's depth,
/// given a neck's depth (a standing figure's always, a bust's as her package gives it): at the
/// neck's foot only as far as the neck, down to her chest's middle the whole of it; else 1.
pub(crate) fn front_depth(p: &TorsoProfile, rest_y: f64, neck_bottom: f64, chest_y: f64) -> f64 {
    p.neck_depth.map_or(1.0, |neck| neck + (1.0 - neck) * smooth((rest_y - neck_bottom) / (chest_y - neck_bottom).max(1.0)))
}

/// `FIGURE_SLEEVE_BEHIND`: a sleeve drawn behind her top gives up her body's surface for its own
/// column over this much of the turn's sine.
const FIGURE_SLEEVE_BEHIND: f64 = 0.12;

/// `figureSleeveOffsetX`: a standing figure's sleeve, across: clear of her body it is the arm's own
/// column going round with its shoulder (`column`, how far that takes this point); over her body it
/// lies on the cylinder like the clothes under it, so their seam holds. But drawn behind her top
/// (`behind_at`: the middle of such an arm, which says its side), only on the side turned toward
/// you; on the far side her front comes over it.
pub(crate) fn figure_sleeve_offset_x(rest_x: f64, column: f64, p: &TorsoProfile, rotation: &Rotation, blend: f64, depth: f64, behind_at: Option<f64>) -> f64 {
    let out = (rest_x - p.center_x).abs() / p.radius_x.max(1.0);
    let clear = ((out - (FIGURE_BODY_EDGE - FIGURE_BODY_EDGE_FADE)) / FIGURE_BODY_EDGE_FADE).clamp(0.0, 1.0);
    // (The whole arm by the side it is on, eased in with the turn.)
    let behind = behind_at.map_or(0.0, |at| smooth(sign(at - p.center_x) * rotation.sine / FIGURE_SLEEVE_BEHIND));
    let own = clear.max(behind);
    if own >= 1.0 {
        return column;
    }
    let on_body = offset_by([rest_x, 0.0], p, rotation, blend, None, depth);
    on_body + (column - on_body) * own
}

/// `Math.sign`.
fn sign(x: f64) -> f64 {
    if x > 0.0 { 1.0 } else if x < 0.0 { -1.0 } else { 0.0 }
}
