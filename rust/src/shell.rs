//! Her head and hair on a ball (`RigShell`, upstream `shellDeformation.ts`): as she turns and
//! nods, a point goes where it would on an ellipsoid seen in perspective, the face standing
//! out by its relief and the front hair a little off the skull. With her face's outline known,
//! the computed head (`turn`) takes over from the ellipsoid.

use crate::package::{Ellipsoid, ShellProfile};
use crate::turn::{Feature, HeadTurn, Surface, View};

/// How many equal steps of at most 1/`rate` s cover `dt` (at least one), worked as the Mac's
/// springs work it (`max(1, ceil(dt / (1 / rate)))`): a frame a hair over a sixtieth takes one
/// step more at 240 a second, as it does on the Mac.
pub fn steps(dt: f64, rate: f64) -> usize {
    ((dt / (1.0 / rate)).ceil() as usize).max(1)
}

pub(crate) fn clamp(x: f64, low: f64, high: f64) -> f64 {
    x.min(high).max(low)
}

pub(crate) fn smooth(x: f64) -> f64 {
    let t = clamp(x, 0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// What of the ball a layer lies on (`RigShellMode`): only her head's layers do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mode {
    Head,
    FrontHair,
    BackHair,
}

impl Mode {
    pub(crate) fn for_layer(group: Option<&str>, role: &str) -> Option<Mode> {
        if group != Some("head") {
            return None;
        }
        Some(match role {
            "back-hair" => Mode::BackHair,
            "front-hair" | "headwear" => Mode::FrontHair,
            _ => Mode::Head,
        })
    }
}

/// The ball's turn for `angleX` and `angleY` (`RigShell.Rotation`).
#[derive(Debug, Clone, Copy)]
pub(crate) struct Rotation {
    active: bool,
    yaw: (f64, f64),
    pitch: (f64, f64),
}

impl Rotation {
    pub(crate) fn new(angle_x: f64, angle_y: f64) -> Rotation {
        let (ys, yc) = (angle_x * 0.45).sin_cos();
        let (ps, pc) = (angle_y * 0.32).sin_cos();
        Rotation { active: angle_x != 0.0 || angle_y != 0.0, yaw: (yc, ys), pitch: (pc, ps) }
    }
}

/// `RigShell.project`: where `input` (at rest row `rest_y`) goes as the head turns. `turn` is the
/// computed head as this part takes it; `depth` its surface depth (1 on the face).
#[allow(clippy::too_many_arguments)]
pub(crate) fn project(
    input: [f64; 2],
    rest_y: f64,
    mode: Mode,
    profile: &ShellProfile,
    r: &Rotation,
    depth: f64,
    turn: Option<(&HeadTurn, View)>,
    feature: Option<&Feature>,
    on_side: bool,
) -> [f64; 2] {
    if !profile.enabled || profile.blend <= 0.0 || !r.active {
        return input;
    }
    // A part held still on a known head (both its turn and nod keyed) stays where it is.
    if let Some((turn, view)) = turn
        && turn.silhouette.is_some()
        && !turn.moves(view)
    {
        return input;
    }
    let hair = &profile.hair;
    let e: &Ellipsoid = if mode == Mode::Head { &profile.head } else { &hair.ellipsoid };
    let nx = (input[0] - e.center_x) / e.radius_x;
    let ny = (input[1] - e.center_y) / e.radius_y;
    let radial = (1.0 - (nx * nx + ny * ny).min(1.0)).max(0.0).sqrt();
    let crown_surface = if mode == Mode::BackHair { 1.0 - smooth((ny + 0.05) / 0.65) } else { 1.0 };
    let normalized_depth = match mode {
        Mode::FrontHair => hair.front_bulge * radial + hair.front_gap,
        Mode::BackHair => {
            let rear = -hair.back_depth * radial - 0.05;
            let front = hair.front_bulge * radial + hair.front_gap;
            rear * (1.0 - crown_surface) + front * crown_surface
        }
        Mode::Head => radial + face_relief(input, profile, depth - 1.0),
    };
    if let Some((turn, view)) = turn.filter(|(t, _)| t.silhouette.is_some()) {
        if mode == Mode::Head
            && let Some(feature) = feature
        {
            return turn.move_feature(view, input, feature, feature_lift(feature, profile, depth));
        }
        let surface = if on_side {
            Surface::Side
        } else {
            match mode {
                Mode::Head => Surface::Skin,
                Mode::FrontHair => Surface::FrontHair,
                Mode::BackHair => Surface::BackHair,
            }
        };
        let lift = if mode == Mode::Head { normalized_depth - radial } else { hair.front_gap } * e.radius_z;
        let o = turn.offset(view, input, surface, lift, crown_surface);
        return [input[0] + o[0], input[1] + o[1]];
    }
    let (x, y, z) = (input[0] - e.center_x, input[1] - e.center_y, normalized_depth * e.radius_z);
    let (yc, ys) = r.yaw;
    let (pc, ps) = r.pitch;
    let (yaw_x, yaw_z) = (x * yc + z * ys, -x * ys + z * yc);
    let (pitch_y, pitch_z) = (y * pc - yaw_z * ps, y * ps + yaw_z * pc);
    let focal = (e.radius_z * 5.0).max(1.0);
    let rotated = focal / (focal - pitch_z * 0.5).max(1.0);
    let rest = focal / (focal - z * 0.5).max(1.0);
    let mut point = [input[0] + yaw_x * rotated - x * rest, input[1] + pitch_y * rotated - y * rest];
    if mode != Mode::Head && hair.crown_round > 0.0 {
        let head = &profile.head;
        let start = head.center_y - head.radius_y * 0.18;
        let span = (head.radius_y * 0.62).max(1.0);
        let crown = smooth((start - rest_y) / span) * (1.0 - nx * nx).max(0.0).sqrt();
        let full_turn = 1.0 - 0.45f64.cos() * 0.32f64.cos();
        let mix = clamp(hair.crown_round * crown * crown_surface * 0.3 * smooth((1.0 - yc * pc) / full_turn), 0.0, 0.6);
        let target = [head.center_x + (input[0] - head.center_x) * 0.55, head.center_y - head.radius_y * 0.88];
        point[0] += (target[0] - point[0]) * mix;
        point[1] += (target[1] - point[1]) * mix;
    }
    point
}

/// `shellTurnBlend`: a head turning on its outline is all ball, no flat slide.
pub(crate) fn turn_blend(turning: bool, activation: f64, blend: f64) -> f64 {
    if turning { activation } else { blend }
}

/// A feature stands off the face by the relief at its centre, never vertex by vertex.
pub(crate) fn feature_lift(feature: &Feature, profile: &ShellProfile, depth: f64) -> f64 {
    face_relief([feature.center_x, feature.center_y], profile, depth - 1.0) * profile.head.radius_z
}

fn face_relief(p: [f64; 2], profile: &ShellProfile, depth_offset: f64) -> f64 {
    let face = &profile.face_profile;
    if !face.enabled {
        return depth_offset * 0.55;
    }
    let vertical = (p[1] - face.start_y) / (face.end_y - face.start_y).max(1.0);
    let x = (p[0] - profile.head.center_x) / (profile.head.radius_x * 0.34).max(1.0);
    curve(face, vertical) * (-(x * x)).exp() + depth_offset * 0.55
}

/// The face's depth down its middle: a monotone Hermite curve through its points.
fn curve(face: &crate::package::FaceProfile, raw: f64) -> f64 {
    let points = &face.points;
    let v = clamp(raw, 0.0, 1.0);
    let last = points.len() - 1;
    if v <= points[0].v {
        return points[0].z;
    }
    if v >= points[last].v {
        return points[last].z;
    }
    let mut i = 0;
    while i < last - 1 && v > points[i + 1].v {
        i += 1;
    }
    let (a, b) = (points[i], points[i + 1]);
    let span = (b.v - a.v).max(1e-6);
    let t = (v - a.v) / span;
    let (t2, t3) = (t * t, t * t * t);
    (2.0 * t3 - 3.0 * t2 + 1.0) * a.z + (t3 - 2.0 * t2 + t) * slope(points, i) * span + (-2.0 * t3 + 3.0 * t2) * b.z + (t3 - t2) * slope(points, i + 1) * span
}

fn slope(points: &[crate::package::CurvePoint], i: usize) -> f64 {
    if i == 0 || i == points.len() - 1 {
        return 0.0;
    }
    let (a, b, c) = (points[i - 1], points[i], points[i + 1]);
    let (left_span, right_span) = ((b.v - a.v).max(1e-6), (c.v - b.v).max(1e-6));
    let (left, right) = ((b.z - a.z) / left_span, (c.z - b.z) / right_span);
    if left * right <= 0.0 {
        return 0.0;
    }
    let (lw, rw) = (2.0 * right_span + left_span, right_span + 2.0 * left_span);
    (lw + rw) / (lw / left + rw / right)
}

fn rectangle_pin_weight(p: [f64; 2], profile: &ShellProfile) -> f64 {
    let (pin, head) = (&profile.hair.hairline_pin, &profile.head);
    if !profile.enabled || !pin.enabled {
        return 0.0;
    }
    let (cx, cy) = (head.center_x + pin.center_x * head.radius_x, head.center_y + pin.center_y * head.radius_y);
    let outside_x = ((p[0] - cx).abs() - pin.half_width * head.radius_x).max(0.0) / head.radius_x;
    let outside_y = ((p[1] - cy).abs() - pin.half_height * head.radius_y).max(0.0) / head.radius_y;
    let outside = outside_x.hypot(outside_y);
    if pin.feather <= 0.001 {
        return if outside <= 1e-6 { 1.0 } else { 0.0 };
    }
    1.0 - smooth(outside / pin.feather)
}

/// `RigShell.pinWeights`: how firmly each vertex of a front-hair layer is held at the hairline,
/// 1 at its lock's root, let go over two rows below it.
pub(crate) fn pin_weights(rest: &[[f32; 2]], strands: &[(f64, f64)], size: [f64; 2], rows: usize, profile: &ShellProfile) -> Option<Vec<f32>> {
    let pin = &profile.hair.hairline_pin;
    if !profile.enabled || !pin.enabled {
        return None;
    }
    let mode = pin.mode.as_deref().unwrap_or(if profile.source == "anchor-derived" { "strand-roots" } else { "rectangle" });
    let mut ordered: Vec<(f64, f64)> = strands.iter().copied().filter(|(x, y)| x.is_finite() && y.is_finite()).collect();
    ordered.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut gaps: Vec<f64> = ordered.windows(2).map(|w| w[1].0 - w[0].0).filter(|g| *g > 0.0).collect();
    gaps.sort_by(f64::total_cmp);
    let spacing = if gaps.is_empty() { (size[0] / ordered.len().max(1) as f64).max(1.0) } else { gaps[gaps.len() / 2] };
    let sigma = (spacing * 0.6).max(1.0);
    let release = (size[1] / rows.max(1) as f64 * 2.0).max(1.0);
    let fallback = profile.head.center_y - profile.head.radius_y * 0.45;
    let weights: Vec<f32> = rest
        .iter()
        .map(|p| {
            let (x, y) = (p[0] as f64, p[1] as f64);
            if mode == "rectangle" {
                return rectangle_pin_weight([x, y], profile) as f32;
            }
            let (mut total, mut sum, mut nearest, mut nearest_root) = (0.0, 0.0, f64::INFINITY, fallback);
            for &(sx, root) in &ordered {
                let distance = (x - sx).abs();
                if distance < nearest {
                    nearest = distance;
                    nearest_root = root;
                }
                let w = (-(distance / sigma).powi(2)).exp();
                total += w;
                sum += root * w;
            }
            let root = if total > 1e-6 { sum / total } else { nearest_root };
            (1.0 - smooth((y - root) / release)) as f32
        })
        .collect();
    weights.iter().any(|w| *w > 0.0).then_some(weights)
}
