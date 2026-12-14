//! Her head as a computed ball (`RigHeadTurn`, upstream `headTurn.ts`): the face's outline, read
//! from its drawing, says how wide each row of her head is; as she turns, points on the face turn
//! in depth and are seen in perspective, features ride the skin as one piece, hair stays on the
//! ball, and the top of the neck follows the chin. Parts with turn keys take only the nod from
//! it, or nothing when the nod is keyed too.

use std::cell::RefCell;
use std::collections::HashMap;

use crate::package::{Layer, Playback};
use crate::shell::{clamp, smooth};

/// The full turn, radians, of a rig with turn keys: the 30° of a Live2D AngleX.
pub(crate) const TURN_RADIANS: f64 = 0.52;
const NOD_RADIANS: f64 = 0.2;
/// Without keys the whole turn is worked out from the front drawing: 11°.
pub(crate) const PLAIN_TURN_RADIANS: f64 = 11.0 * std::f64::consts::PI / 180.0;
const SPHERE: f64 = 1.25;
const FACE_DEPTH: f64 = 1.15;
const CHIN_DEPTH: f64 = 0.5;
const MOUTH_AT: f64 = 0.77;
const HINGE_WIDTH: f64 = 0.9;
const RIM_FADE: f64 = 0.35;
const EAR_DEPTH: f64 = 0.6;
const HAIR_GAP: f64 = 0.05;
const NEAR_PIN_FROM: f64 = -0.4;
const CROWN_SPAN: f64 = 0.8;
const NOD_SLIDE: f64 = 0.17;
const NOD_HAIR_SCALE: f64 = 1.12;
const NOD_PEAK: f64 = -0.3;
const NOD_NEAR_RIM: f64 = 1.1;
const FEATURE_SCALE: (f64, f64) = (0.86, 1.08);
const FEATURE_TURN: (f64, f64) = (0.45, 1.08);
const BELOW_CHIN_FADE: f64 = 0.4;
const VIEW_DISTANCE: f64 = 8.0;
const SLICE_ROUND: f64 = 0.8;
const SLICE_EDGE_SLOPE: f64 = 2.0;

/// Her face's outline, row by row (`RigHeadTurn.Silhouette`).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Silhouette {
    top: f64,
    center_x: Vec<f32>,
    half_width: Vec<f32>,
    widest_y: f64,
    chin_y: f64,
    crown_y: f64,
    radius: f64,
    center_at_widest: f64,
    hinge_y: f64,
    mouth_y: f64,
}

struct Row {
    center_x: f64,
    half_width: f64,
    weight: f64,
}

impl Silhouette {
    /// The outline of the first `face` layer, from its pixels in the atlas (`width` × `height`; only their alpha is
    /// read, so straight or premultiplied alike). Her rig reads it from the atlas as the package gives it, before
    /// anything is repainted at load, the skin under her hair filled above all (`headSilhouetteFromFace` reads her
    /// face before `fillHiddenSkinSteps` repaints it, layerGpuBinding.ts).
    pub(crate) fn of(playback: &Playback, width: usize, height: usize, rgba: &[u8]) -> Option<Silhouette> {
        let layer = playback.layers.iter().find(|l| l.role == "face")?;
        let art = crate::split::crop(layer, width, height, rgba)?;
        Silhouette::new(layer, art.width, art.height, |x, y| art.pixels[(y * art.width + x) * 4 + 3])
    }

    fn new(layer: &Layer, width: usize, height: usize, alpha: impl Fn(usize, usize) -> u8) -> Option<Silhouette> {
        let (lx, ly, lw, lh) = (layer.x as f64, layer.y as f64, layer.w as f64, layer.h as f64);
        if width < 4 || height < 8 || lw <= 0.0 || lh <= 0.0 || lh > 32768.0 {
            return None;
        }
        let (scale_x, scale_y) = (lw / width as f64, lh / height as f64);
        let top = ly.ceil();
        let rows = (((ly + lh).floor() - top) as i64).max(1) as usize;
        let (mut left, mut right) = (vec![f32::NAN; rows], vec![f32::NAN; rows]);
        for row in 0..rows {
            let y = (((top + row as f64 + 0.5 - ly) / scale_y).floor().max(0.0) as usize).min(height - 1);
            let mut opaque = (0..width).filter(|&x| alpha(x, y) >= 128);
            let Some(first) = opaque.next() else { continue };
            let last = opaque.last().unwrap_or(first);
            left[row] = (lx + first as f64 * scale_x) as f32;
            right[row] = (lx + (last + 1) as f64 * scale_x) as f32;
        }
        let first_row = left.iter().position(|v| !v.is_nan())?;
        let last_row = left.iter().rposition(|v| !v.is_nan())?;
        let count = last_row - first_row + 1;
        if count < 8 {
            return None;
        }
        let (mut centers, mut widths) = (vec![0.0f32; count], vec![0.0f32; count]);
        for row in 0..count {
            let index = first_row + row;
            if left[index].is_nan() {
                left[index] = left[index - 1];
                right[index] = right[index - 1];
            }
            centers[row] = ((left[index] as f64 + right[index] as f64) / 2.0) as f32;
            widths[row] = ((right[index] as f64 - left[index] as f64) / 2.0) as f32;
        }
        let window = ((count as f64 * 0.05 + 0.5).floor() as usize).max(1);
        let (center_x, half_width) = (smoothed(&centers, window), smoothed(&widths, window));
        let mut widest = 0;
        for row in 1..((count as f64 * 0.75 + 0.5).floor() as usize) {
            if half_width[row] > half_width[widest] {
                widest = row;
            }
        }
        let radius = half_width[widest] as f64;
        if radius <= 2.0 {
            return None;
        }
        let mut hinge = widest;
        while hinge < count - 1 && half_width[hinge] as f64 >= radius * HINGE_WIDTH {
            hinge += 1;
        }
        let top_y = top + first_row as f64;
        let (widest_y, chin_y) = (top_y + widest as f64, top_y + (count - 1) as f64);
        let s = Silhouette {
            top: top_y,
            center_at_widest: center_x[widest] as f64,
            center_x,
            half_width,
            widest_y,
            chin_y,
            crown_y: top_y.min(widest_y - radius * 1.25),
            radius,
            hinge_y: top_y + hinge as f64,
            mouth_y: widest_y + (chin_y - widest_y) * MOUTH_AT,
        };
        let finite = s.center_x.iter().all(|v| v.is_finite()) && s.half_width.iter().all(|v| v.is_finite() && *v > 0.0);
        (finite && s.chin_y >= s.widest_y && s.widest_y >= s.crown_y).then_some(s)
    }

    fn row(&self, y: f64) -> Row {
        if y <= self.widest_y {
            let t = (self.widest_y - y) / (self.widest_y - self.crown_y).max(1.0);
            return Row { center_x: self.center_at_widest, half_width: self.radius * (1.0 - t * t).max(0.04).sqrt(), weight: 1.0 };
        }
        let last = self.half_width.len() - 1;
        let row = (y - self.top).clamp(0.0, last as f64);
        let index = row.floor() as usize;
        let next = (index + 1).min(last);
        let t = row - index as f64;
        let lerp = |v: &[f32]| v[index] as f64 + (v[next] as f64 - v[index] as f64) * t;
        let weight = if y > self.chin_y {
            1.0 - smooth((y - self.chin_y) / ((self.chin_y - self.crown_y).max(1.0) * BELOW_CHIN_FADE))
        } else {
            1.0
        };
        Row { center_x: lerp(&self.center_x), half_width: (self.radius * 0.15).max(lerp(&self.half_width)), weight }
    }

    /// How far forward the face's front stands at row y: round to the crown, falling back below the mouth.
    fn front_share(&self, y: f64) -> f64 {
        if y < self.widest_y {
            let up = (self.widest_y - y) / (self.widest_y - self.crown_y).max(1.0);
            return (1.0 - up * up).max(0.0).sqrt();
        }
        1.0 - (1.0 - CHIN_DEPTH) * smooth((y - self.mouth_y) / (self.chin_y - self.mouth_y).max(1.0))
    }

    /// How far forward the drawn outline stands: none down to the hinge, the chin's at the chin.
    fn rim_share(&self, y: f64) -> f64 {
        self.front_share(y) * smooth((y - self.hinge_y) / (self.chin_y - self.hinge_y).max(1.0))
    }

    /// The skin's slice: above the widest row, the skull's full width.
    fn skin_slice(&self, y: f64) -> Row {
        let row = self.row(y);
        if y < self.widest_y { Row { center_x: self.center_at_widest, half_width: self.radius, weight: row.weight } } else { row }
    }

    fn ball_depth(&self, x: f64) -> f64 {
        let r = self.radius * SPHERE;
        let across = (x - self.center_at_widest) / r;
        r * (1.0 - across * across).max(0.0).sqrt()
    }
}

fn smoothed(values: &[f32], window: usize) -> Vec<f32> {
    (0..values.len())
        .map(|i| {
            let span = i.saturating_sub(window)..=(i + window).min(values.len() - 1);
            let n = span.clone().count();
            (values[span].iter().map(|v| *v as f64).sum::<f64>() / n as f64) as f32
        })
        .collect()
}

/// How the head is turned this frame, as one part takes it.
#[derive(Debug, Clone, Copy)]
struct Pose {
    active: bool,
    cosine: f64,
    sine: f64,
    nod_slide: f64,
    nod_sine: f64,
}

const STILL: Pose = Pose { active: false, cosine: 1.0, sine: 0.0, nod_slide: 0.0, nod_sine: 0.0 };

/// Which of the head a part takes: all of it, only the nod (its turn is keyed), or none (both keyed).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum View {
    Full,
    NodOnly,
    Still,
}

/// Where a point lies on the head (`RigHeadTurn.Surface`); `Side` is beside the cheek, where the ears are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Surface {
    Skin,
    Side,
    FrontHair,
    BackHair,
}

/// An eye, brow, mouth or nose, which turns as one piece.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Feature {
    nose: bool,
    brow: bool,
    pub(crate) center_x: f64,
    pub(crate) center_y: f64,
    half_width: f64,
    half_height: f64,
}

/// The head this frame (`RigHeadTurn.State`).
#[derive(Debug, Clone)]
pub struct HeadTurn {
    pub(crate) silhouette: Option<Silhouette>,
    radians: f64,
    full: Pose,
    nod_only: Pose,
    /// Shares of the full turn and nod, −1…1, for keyed parts.
    pub(crate) amount: f64,
    pub(crate) nod_amount: f64,
    /// Each row's edge-on point this frame (`edgeOnRows`).
    edges: RefCell<HashMap<i64, f64>>,
}

impl HeadTurn {
    pub(crate) fn new(silhouette: Option<Silhouette>, keyed: bool) -> HeadTurn {
        HeadTurn {
            silhouette,
            radians: if keyed { TURN_RADIANS } else { PLAIN_TURN_RADIANS },
            full: STILL,
            nod_only: STILL,
            amount: 0.0,
            nod_amount: 0.0,
            edges: RefCell::new(HashMap::new()),
        }
    }

    /// The sine of the head's turn this frame, toward +x.
    pub(crate) fn sine(&self) -> f64 {
        self.full.sine
    }

    /// `angleX` turns toward +x; `angleY` raises the face. Without an outline she does not turn.
    pub(crate) fn update(&mut self, angle_x: f64, angle_y: f64) {
        let known = self.silhouette.is_some();
        let x = if known && angle_x.is_finite() { clamp(angle_x, -1.0, 1.0) } else { 0.0 };
        let y = if known && angle_y.is_finite() { clamp(angle_y, -1.0, 1.0) } else { 0.0 };
        let (sine, cosine) = (x * self.radians).sin_cos();
        let (nod_slide, nod_sine) = (y * NOD_SLIDE, (y * NOD_RADIANS).sin());
        self.full = Pose { active: x != 0.0 || y != 0.0, cosine, sine, nod_slide, nod_sine };
        self.nod_only = Pose { active: y != 0.0, nod_slide, nod_sine, ..STILL };
        self.amount = x;
        self.nod_amount = y;
        self.edges.borrow_mut().clear();
    }

    /// Whether a part taking `view` of the head moves with it at all this frame.
    pub(crate) fn moves(&self, view: View) -> bool {
        self.silhouette.is_some() && self.pose(view).active
    }

    fn pose(&self, view: View) -> Pose {
        match view {
            View::Full => self.full,
            View::NodOnly => self.nod_only,
            View::Still => STILL,
        }
    }

    /// `moveHeadFeature`: the feature's middle goes where the face under it goes, standing off by
    /// its own height, and it narrows as that face does.
    pub(crate) fn move_feature(&self, view: View, p: [f64; 2], f: &Feature, lift: f64) -> [f64; 2] {
        let t = self.pose(view);
        let Some(s) = self.silhouette.as_ref().filter(|_| t.active) else { return p };
        let at = |x: f64, y: f64| self.offset(view, [x, y], Surface::Skin, lift, 0.0);
        let center = at(f.center_x, f.center_y);
        let (left, right) = (at(f.center_x - f.half_width, f.center_y), at(f.center_x + f.half_width, f.center_y));
        let scale_x = clamp(1.0 + (right[0] - left[0]) / (2.0 * f.half_width), FEATURE_TURN.0, FEATURE_TURN.1);
        let (upper, lower) = (at(f.center_x, f.center_y - f.half_height), at(f.center_x, f.center_y + f.half_height));
        let scale_y = clamp(1.0 + (lower[1] - upper[1]) / (2.0 * f.half_height), FEATURE_SCALE.0, FEATURE_SCALE.1);
        let kind_lift = if f.nose { 0.24 } else if f.brow { 0.03 } else { 0.0 };
        let stand_off = kind_lift * s.radius * t.sine * s.row(f.center_y).weight;
        [p[0] + center[0] + stand_off + (p[0] - f.center_x) * (scale_x - 1.0), p[1] + center[1] + (p[1] - f.center_y) * (scale_y - 1.0)]
    }

    /// `headTurnOffset`: `lift` is the nod's stand-off; `crown` the visible top of a back-hair drawing.
    pub(crate) fn offset(&self, view: View, p: [f64; 2], surface: Surface, lift: f64, crown: f64) -> [f64; 2] {
        let t = self.pose(view);
        let Some(s) = self.silhouette.as_ref().filter(|_| t.active) else { return [0.0, 0.0] };
        let weight = s.row(p[1]).weight;
        if weight <= 0.0 {
            return [0.0, 0.0];
        }
        let (mut dx, mut perspective_y) = (0.0, 0.0);
        if t.sine != 0.0 {
            [dx, perspective_y] = self.turn_across(&t, s, surface, p[0], p[1]);
        }
        let scale = if surface == Surface::Skin { 1.0 } else { NOD_HAIR_SCALE };
        let (half_height, middle_y) = ((s.chin_y - s.crown_y) / 2.0 * scale, (s.chin_y + s.crown_y) / 2.0);
        let across = (p[0] - s.center_at_widest) / (s.radius * scale);
        let column = half_height * (1.0 - across * across).max(0.04).sqrt();
        let v = (middle_y - p[1]) / column;
        let mut dy = -(column * nod_at(t.nod_slide, v) + lift * t.nod_sine * (1.0 - v * v).max(0.0).sqrt());
        if surface == Surface::BackHair {
            let rear = -column * nod_at(-t.nod_slide, v);
            dy = rear + (dy - rear) * crown;
        }
        [dx, dy * weight + perspective_y]
    }

    /// `headTurnNeckMove`: the top of the neck goes as the skin at the chin's row does.
    pub(crate) fn neck_move(&self, x: f64, y: f64) -> [f64; 2] {
        match &self.silhouette {
            Some(s) if self.full.active => self.offset(View::Full, [x, y.min(s.chin_y)], Surface::Skin, 0.0, 0.0),
            _ => [0.0, 0.0],
        }
    }

    /// Across as it turns, and up or down as it comes nearer or goes further, weighted below the chin.
    fn turn_across(&self, t: &Pose, s: &Silhouette, surface: Surface, x: f64, y: f64) -> [f64; 2] {
        let weight = s.row(y).weight;
        if weight <= 0.0 {
            return [0.0, 0.0];
        }
        let share = if surface == Surface::BackHair { smooth((s.widest_y - y) / (CROWN_SPAN * s.radius)) } else { 1.0 };
        let (landed_x, landed_scale) = match surface {
            Surface::Skin => self.skin_turned(t, s, x, y),
            Surface::Side => {
                let z = EAR_DEPTH * s.ball_depth(x);
                let scale = nearer(t, s, x, z);
                (s.center_at_widest + (turned(t, s, x, z) - s.center_at_widest) * scale, scale)
            }
            Surface::FrontHair | Surface::BackHair => hair_turned(t, s, x, y),
        };
        let middle_y = (s.crown_y + s.chin_y) / 2.0;
        [(landed_x - x) * weight * share, (y - middle_y) * (landed_scale - 1.0) * weight * share]
    }

    /// Where the skin at x, row y, lands; what would turn past the far outline stays on it.
    fn skin_turned(&self, t: &Pose, s: &Silhouette, x: f64, y: f64) -> (f64, f64) {
        let slice = s.skin_slice(y);
        let (center_x, half_width) = (slice.center_x, slice.half_width.max(1.0));
        let (front, rim) = (s.front_share(y), s.rim_share(y));
        let side = if t.sine >= 0.0 { 1.0 } else { -1.0 };
        let mut u = (x - center_x) / half_width;
        if side * u > 0.0 && side * u <= 1.0 {
            let key = if y.is_finite() { js_round(y) } else { i64::MIN };
            let edge_on = *self.edges.borrow_mut().entry(key).or_insert_with(|| edge_on_at(t, s, center_x, half_width, front, rim));
            if side * u > edge_on {
                u = side * edge_on;
            }
        }
        skin_landing(t, s, center_x, half_width, front, rim, u)
    }
}

/// `Math.round`: half rounds toward +∞.
fn js_round(x: f64) -> i64 {
    let r = x.floor();
    (if x - r >= 0.5 { r + 1.0 } else { r }) as i64
}

/// A nod's slide across a column (−1 near rim … 1 far rim), as a share of its peak.
fn nod_slide_shape(v: f64) -> f64 {
    if v >= 1.0 {
        return 0.0;
    }
    if v <= -1.0 {
        return NOD_NEAR_RIM;
    }
    if v >= NOD_PEAK {
        return 1.0 - ((v - NOD_PEAK) / (1.0 - NOD_PEAK)).powf(1.5);
    }
    1.0 - (1.0 - NOD_NEAR_RIM) * ((NOD_PEAK - v) / (1.0 + NOD_PEAK)).powf(1.5)
}

fn nod_at(amount: f64, v: f64) -> f64 {
    if amount == 0.0 { 0.0 } else { amount * nod_slide_shape(if amount > 0.0 { v } else { -v }) }
}

/// Where a point of depth z (pixels ahead of the ball's middle) at x lands across.
fn turned(t: &Pose, s: &Silhouette, x: f64, z: f64) -> f64 {
    x + (x - s.center_at_widest) * (t.cosine - 1.0) + z * t.sine
}

/// How much a point grows as the turn brings it nearer (below 1: further).
fn nearer(t: &Pose, s: &Silhouette, x: f64, z: f64) -> f64 {
    let forward = -(x - s.center_at_widest) * t.sine + z * (t.cosine - 1.0);
    let distance = VIEW_DISTANCE * s.radius;
    distance / (distance * 0.5).max(distance - forward)
}

/// The face's slice, front 1: round over the face, easing to a finite slope at the outline.
fn slice(u: f64) -> f64 {
    let round_end = (1.0 - SLICE_ROUND * SLICE_ROUND).sqrt();
    let round_slope = -SLICE_ROUND / round_end;
    let ease = (-SLICE_EDGE_SLOPE - round_slope) / (2.0 * (1.0 - SLICE_ROUND));
    let a = u.abs().min(1.0);
    if a <= SLICE_ROUND {
        return (1.0 - a * a).sqrt();
    }
    let t = a - SLICE_ROUND;
    round_end + round_slope * t + ease * t * t
}

fn skin_depth(front: f64, rim: f64, depth: f64, u: f64, side: f64) -> f64 {
    let on_face = depth * (rim + (front - rim) * slice(u));
    if u.abs() <= 1.0 {
        return on_face;
    }
    on_face + (side - on_face) * smooth((u.abs() - 1.0) / RIM_FADE)
}

/// Where the skin at u across a slice lands, in perspective, and its scale.
fn skin_landing(t: &Pose, s: &Silhouette, center_x: f64, half_width: f64, front: f64, rim: f64, u: f64) -> (f64, f64) {
    let at = center_x + u * half_width;
    let z = skin_depth(front, rim, FACE_DEPTH * s.radius, u, EAR_DEPTH * s.ball_depth(at));
    let scale = nearer(t, s, at, z);
    (s.center_at_widest + (turned(t, s, at, z) - s.center_at_widest) * scale, scale)
}

/// Golden-section search for where the slice's landing stops moving further across (0…1).
fn edge_on_at(t: &Pose, s: &Silhouette, center_x: f64, half_width: f64, front: f64, rim: f64) -> f64 {
    let side = if t.sine >= 0.0 { 1.0 } else { -1.0 };
    let landing = |v: f64| side * skin_landing(t, s, center_x, half_width, front, rim, side * v).0;
    let (mut a, mut b) = (0.0, 1.0);
    let r = (5.0f64.sqrt() - 1.0) / 2.0;
    let (mut c, mut d) = (b - r * (b - a), a + r * (b - a));
    for _ in 0..24 {
        if landing(c) > landing(d) {
            b = d;
        } else {
            a = c;
        }
        c = b - r * (b - a);
        d = a + r * (b - a);
    }
    if landing(1.0) >= landing((a + b) / 2.0) { 1.0 } else { (a + b) / 2.0 }
}

/// Hair on the ball, a little off it: past the far outline it stays on it; on the near side it is
/// pinned to the outline.
fn hair_turned(t: &Pose, s: &Silhouette, x: f64, y: f64) -> (f64, f64) {
    let (axis_x, radius) = (s.center_at_widest, s.radius * SPHERE);
    let (depth, gap) = (radius * s.front_share(y), HAIR_GAP * s.radius);
    let side = if t.sine >= 0.0 { 1.0 } else { -1.0 };
    let at = |m: f64| {
        let u = m.clamp(-1.0, 1.0);
        side * (turned(t, s, axis_x + side * m * radius, depth * (1.0 - u * u).sqrt() + gap) - axis_x)
    };
    let m = side * (x - axis_x) / radius;
    let a = depth * t.sine.abs() / radius;
    let ratio = t.cosine / a;
    let edge_on = if a > 1e-6 { ratio / (1.0 + ratio * ratio).sqrt() } else { 1.0 };
    let landed = if m > edge_on {
        at(edge_on) + (m - 1.0).max(0.0) * radius
    } else if m < NEAR_PIN_FROM {
        if m >= -1.0 {
            let pin = smooth((NEAR_PIN_FROM - m) / (NEAR_PIN_FROM + 1.0));
            at(m) + (-radius - at(-1.0)) * pin
        } else {
            -radius + (m + 1.0) * radius
        }
    } else {
        at(m)
    };
    let u = m.clamp(-1.0, 1.0);
    let scale = nearer(t, s, x, depth * (1.0 - u * u).sqrt() + gap);
    (axis_x + side * landed * scale, scale)
}

/// `RigHeadTurn.featureKey`.
fn feature_key(layer: &Layer) -> Option<String> {
    if !layer.head() {
        return None;
    }
    let role = layer.role.as_str();
    let side = layer.side.as_deref().filter(|s| !s.is_empty());
    if role == "nose" {
        return Some("nose".into());
    }
    if role == "eyebrow" {
        return Some(side.map_or("brow".into(), |s| format!("brow:{s}")));
    }
    if let Some(side) = side
        && ["eye", "iris", "irides", "lovestruck-heart"].iter().any(|k| role.contains(k))
    {
        return Some(format!("eye:{side}"));
    }
    ((role.contains("mouth") || role.contains("drool")) && !role.contains("shadow")).then(|| "mouth".into())
}

/// `RigHeadTurn.features`: each feature's box, from its everyday drawings where it has them.
pub(crate) fn features(layers: &[Layer]) -> Vec<Option<Feature>> {
    let mut members: Vec<(String, Vec<usize>)> = Vec::new();
    for (i, layer) in layers.iter().enumerate() {
        let Some(key) = feature_key(layer).filter(|_| layer.w > 0.0 && layer.h > 0.0) else { continue };
        match members.iter_mut().find(|(k, _)| *k == key) {
            Some((_, group)) => group.push(i),
            None => members.push((key, vec![i])),
        }
    }
    let mut out = vec![None; layers.len()];
    for (key, group) in &members {
        let kind = key.split(':').next().unwrap_or("");
        let everyday: &[&str] = match kind {
            "eye" => &["eyewhite", "irides", "eyelash", "eye-close"],
            "brow" => &["eyebrow"],
            "mouth" => &["mouth", "mouth-close"],
            "nose" => &["nose"],
            _ => &[],
        };
        let ordinary: Vec<usize> = group.iter().copied().filter(|&i| everyday.contains(&layers[i].role.as_str())).collect();
        let bounds = if ordinary.is_empty() { group } else { &ordinary };
        let fold = |f: fn(&Layer) -> f64, pick: fn(f64, f64) -> f64| bounds.iter().map(|&i| f(&layers[i])).reduce(pick).unwrap_or(0.0);
        let left = fold(|l| l.x as f64, f64::min);
        let right = fold(|l| (l.x + l.w) as f64, f64::max);
        let top = fold(|l| l.y as f64, f64::min);
        let bottom = fold(|l| (l.y + l.h) as f64, f64::max);
        let feature = Feature {
            nose: kind == "nose",
            brow: kind == "brow",
            center_x: (left + right) / 2.0,
            center_y: (top + bottom) / 2.0,
            half_width: ((right - left) / 2.0).max(1.0),
            half_height: ((bottom - top) / 2.0).max(1.0),
        };
        for &i in group {
            out[i] = Some(feature);
        }
    }
    out
}
