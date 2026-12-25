//! What an arm looks like whatever it does (`arm3dLook.ts`, `arm3dSleeveFit.ts`), and the arm
//! turned in the picture's plane as her drawn arms are (`arm3dSwing.ts`).

use super::math::{V3, js_max, js_min};
use super::model::{ArmModel, Shape};
use super::motion::Pose;

/// `ARM3D_BUST_LIFTED`: a bust's sleeve, lifted, is the gestures' own drawing of it about the
/// elbow, over this stretch along the arm (shoulder 0, elbow 0.5, wrist 1).
pub(crate) const BUST_LIFTED: [f64; 2] = [0.3, 0.62];

/// How far along the arm a bust's plain sleeve goes over into its gesture's (the shader's own number).
const LIFTED_OVER: f64 = 0.04;

/// `arm3DPlainLifted`: whether a bust's sleeve, `BUST_LIFTED` its band, goes over into its gesture's
/// there: where the portrait's is plain cloth past all of the way over. Trimmed there, it is changed
/// over in one row.
pub(crate) fn plain_lifted(rest_end: f64) -> bool {
    rest_end >= BUST_LIFTED[0] + LIFTED_OVER
}

/// `arm3DBand`: what the sleeve's shader is told of the shape's `rest_band`: its place, and 0 for none,
/// 1 for one changed over at its edge, 2 for one gone over into (`over`).
pub(crate) fn band(rest_band: Option<[f64; 2]>, over: bool) -> [f64; 3] {
    rest_band.map_or([0.0; 3], |b| [b[0], b[1], if over { 2.0 } else { 1.0 }])
}

/// `Arm3DLook`: what an arm looks like whatever it does.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Look {
    pub(crate) radius: Vec<f64>,
    pub(crate) drawn_radius: Option<Vec<f64>>,
    pub(crate) short_sleeve: Option<f64>,
    pub(crate) cuff: f64,
    pub(crate) rest_cuff: Option<(f64, f64)>,
    pub(crate) bare: Option<f64>,
    pub(crate) bare_shift: f64,
    pub(crate) fore_shift: Option<Vec<f64>>,
    pub(crate) rest_end: f64,
    pub(crate) rest_band: Option<[f64; 2]>,
    pub(crate) rest_reach: Vec<Option<[f64; 2]>>,
    pub(crate) fingers: Vec<f64>,
    pub(crate) finger_profile: Vec<Vec<f64>>,
    /// A finger's key widths, none where no picture measured them believably.
    pub(crate) key_profile: Vec<Option<Vec<f64>>>,
    pub(crate) palm_outline: Option<Vec<[f64; 2]>>,
    pub(crate) hidden_fingers: Vec<usize>,
    pub(crate) skin: V3,
    pub(crate) shade: V3,
    pub(crate) line: V3,
}

/// `arm3DOneLook`: one look for an arm out of its gestures' pictures: a standing figure's (every
/// gesture with its drawn hanging hand) or a bust's (`bust`); none for any other. Gives the
/// leading gesture's index, the look, and whether it is a bust's.
pub(crate) fn one_look(gestures: &[(&str, &ArmModel)]) -> Option<(usize, Look, bool)> {
    if gestures.is_empty() {
        return None;
    }
    let bust = gestures.iter().all(|(_, m)| m.rest_hand.is_none() && m.rest_fore.is_none());
    if !bust && gestures.iter().any(|(_, m)| m.rest_hand.is_none()) {
        return None;
    }
    // (A bust's, without a wave, the one folded least.)
    let names: &[&str] = if bust { &["wave", "chest", "point"] } else { &["wave"] };
    let lead = names.iter().find_map(|name| gestures.iter().position(|(g, _)| g == name)).unwrap_or(0);
    let first = gestures[lead].1;
    let order: Vec<&ArmModel> = std::iter::once(first).chain(gestures.iter().enumerate().filter(|(i, _)| *i != lead).map(|(_, (_, m))| *m)).collect();
    let mut fingers = first.fingers.clone();
    let mut finger_profile = first.finger_profile.clone();
    let mut key_profile: Vec<Option<Vec<f64>>> = first.key_profile.iter().cloned().map(Some).collect();
    let mut hidden_fingers = Vec::new();
    for ci in 0..5 {
        let from = order.iter().find(|m| !m.hidden_fingers.contains(&ci) && m.fingers.get(ci).copied().unwrap_or(0.0) > 0.0);
        let Some(from) = from else {
            if first.hidden_fingers.contains(&ci) {
                hidden_fingers.push(ci);
            }
            continue;
        };
        set(&mut fingers, ci, from.fingers[ci], 0.0);
        set(&mut finger_profile, ci, from.finger_profile.get(ci).cloned().unwrap_or_default(), Vec::new());
        match from.key_profile.get(ci) {
            Some(key) => set(&mut key_profile, ci, Some(key.clone()), None),
            // (`delete`: a hole where there was one, nothing past the end.)
            None => {
                if let Some(at) = key_profile.get_mut(ci) {
                    *at = None;
                }
            }
        }
    }
    let look = Look {
        radius: first.radius.clone(),
        drawn_radius: first.drawn_radius.clone(),
        short_sleeve: first.short_sleeve,
        cuff: first.cuff,
        rest_cuff: first.rest_cuff.zip(first.cuff_from),
        bare: first.bare,
        bare_shift: first.bare_shift,
        fore_shift: first.fore_shift.clone(),
        rest_end: first.rest_end,
        rest_band: first.rest_band,
        rest_reach: first.rest_reach.clone(),
        fingers,
        finger_profile,
        key_profile,
        palm_outline: first.palm_outline.clone(),
        hidden_fingers,
        skin: first.skin,
        shade: first.shade,
        line: first.line,
    };
    Some((lead, look, bust))
}

/// Sets `list[i]`, growing it with `fill` (a JavaScript array written past its end).
fn set<T: Clone>(list: &mut Vec<T>, i: usize, value: T, fill: T) {
    if list.len() <= i {
        list.resize(i + 1, fill);
    }
    list[i] = value;
}

/// `arm3DInLook`: a gesture's arm (its own bones and poses) in the look all its side's gestures
/// share.
pub(crate) fn in_look(shape: &Shape, look: &Look) -> Shape {
    Shape {
        radius: look.radius.clone(),
        drawn_radius: look.drawn_radius.clone(),
        short_sleeve: look.short_sleeve,
        cuff: look.cuff,
        rest_cuff: look.rest_cuff.map(|(c, _)| c),
        cuff_from: look.rest_cuff.map(|(_, f)| f),
        bare: look.bare,
        bare_shift: look.bare_shift,
        fore_shift: look.fore_shift.clone(),
        rest_end: look.rest_end,
        rest_band: look.rest_band,
        rest_reach: look.rest_reach.clone(),
        fingers: look.fingers.clone(),
        finger_profile: look.finger_profile.clone(),
        key_profile: look.key_profile.clone(),
        palm_outline: look.palm_outline.clone(),
        hidden_fingers: look.hidden_fingers.clone(),
        skin: look.skin,
        shade: look.shade,
        line: look.line,
        ..shape.clone()
    }
}

/// `Arm3DWear`: what of a bust's sleeve turns from one gesture's into another's on the way.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Wear {
    pub(crate) radius: Vec<f64>,
    pub(crate) fore_shift: Option<Vec<f64>>,
    pub(crate) rest_end: f64,
    pub(crate) ink: f64,
}

/// `arm3DTurnWear`: shares a step on toward being all `to`'s, the others giving way in the shares
/// they had.
pub(crate) fn turn_wear(shares: &[f64], to: usize, step: f64) -> Vec<f64> {
    if to >= shares.len() {
        return shares.to_vec();
    }
    // (`Math.max`/`Math.min`: a share or a step that is NaN stays NaN.)
    let was = shares[to].clamp(0.0, 1.0);
    let now = js_min(1.0, was + js_max(0.0, step));
    let rest = if was < 1.0 { (1.0 - now) / (1.0 - was) } else { 0.0 };
    shares.iter().enumerate().map(|(i, s)| if i == to { now } else { s * rest }).collect()
}

/// `arm3DMixedWear`: a bust's sleeve this frame, its gestures' own by their shares, and `hung` the
/// leading gesture's.
pub(crate) fn mixed_wear(wears: &[Wear], shares: &[f64], of: usize, lead: usize, hung: f64) -> Wear {
    let main = &wears[of];
    let fits = |w: Option<&Wear>| w.is_some_and(|w| w.radius.len() == main.radius.len());
    let mut sum = 0.0;
    // (None of them off its bone, none given: the sleeve stands as it always did.)
    let off = wears.iter().any(|w| fits(Some(w)) && w.fore_shift.is_some());
    let mut aside = vec![0.0; main.radius.len() / 2];
    let mut mixed = Wear { radius: vec![0.0; main.radius.len()], fore_shift: None, rest_end: 0.0, ink: 0.0 };
    for (i, w) in wears.iter().enumerate() {
        // (A share that is NaN stays NaN, and leaves the sum NaN: the shown one's own, as on the web.)
        let share = if fits(Some(w)) { js_max(0.0, shares.get(i).copied().unwrap_or(0.0)) } else { 0.0 };
        if share <= 0.0 {
            continue;
        }
        sum += share;
        for (k, r) in w.radius.iter().enumerate() {
            mixed.radius[k] += r * share;
        }
        mixed.rest_end += w.rest_end * share;
        for (k, s) in w.fore_shift.iter().flatten().enumerate() {
            aside[k] += s * share;
        }
        mixed.ink += w.ink * share;
    }
    let own = if sum > 0.0 { Wear { radius: mixed.radius.iter().map(|r| r / sum).collect(), fore_shift: off.then(|| aside.iter().map(|s| s / sum).collect()), rest_end: mixed.rest_end / sum, ink: mixed.ink / sum } } else { main.clone() };
    let h = if fits(wears.get(lead)) { hung.clamp(0.0, 1.0) } else { 0.0 };
    if h <= 0.0 {
        return own;
    }
    let to = &wears[lead];
    Wear {
        radius: own.radius.iter().zip(&to.radius).map(|(r, t)| r + (t - r) * h).collect(),
        fore_shift: off.then(|| {
            let at = |shift: &Option<Vec<f64>>, k: usize| shift.as_ref().map_or(0.0, |s| s[k]);
            (0..aside.len()).map(|k| at(&own.fore_shift, k) + (at(&to.fore_shift, k) - at(&own.fore_shift, k)) * h).collect()
        }),
        rest_end: own.rest_end + (to.rest_end - own.rest_end) * h,
        ink: own.ink + (to.ink - own.ink) * h,
    }
}

/// `arm3DWearDrawn`: whose drawings of the sleeve the arm wears this frame, drawn in gesture
/// `drawn`'s: another gesture and how much of it, then how much of that is the leading one's.
pub(crate) fn wear_drawn(shares: &[f64], drawn: usize, lead: Option<usize>, hung: f64) -> (Option<(usize, f64)>, f64) {
    let mut order: Vec<(f64, usize)> = shares.iter().enumerate().filter(|(_, s)| **s > 0.0).map(|(i, s)| (*s, i)).collect();
    order.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    let h = if lead.is_some() { hung.clamp(0.0, 1.0) } else { 0.0 };
    let led = if lead == Some(drawn) { 0.0 } else { h };
    let less = if lead == Some(drawn) { 1.0 - h } else { 1.0 };
    let other = |of: usize, much: f64| (much * less > 0.0).then_some((of, much * less));
    let Some(&first) = order.first() else { return (None, led) };
    let Some(&second) = order.get(1) else {
        return (if first.1 == drawn { None } else { other(first.1, 1.0) }, led);
    };
    // The pair in a set order, so that nothing turns over as their shares cross.
    let (p, q) = if first.1 < second.1 { (first, second) } else { (second, first) };
    let t = q.0 / (p.0 + q.0);
    let of_q = if t <= 0.4 {
        0.0
    } else if t >= 0.6 {
        1.0
    } else {
        let u = (t - 0.4) / 0.2;
        u * u * (3.0 - 2.0 * u)
    };
    if drawn == p.1 {
        return (other(q.1, of_q), led);
    }
    if drawn == q.1 {
        return (other(p.1, 1.0 - of_q), led);
    }
    (other(if of_q >= 0.5 { q.1 } else { p.1 }, 1.0), led)
}

/// `arm3DOneSleeve`: one side's gestures of a bust wear one sleeve, each one's raised forearm no
/// wider than that sleeve (the second narrowest of them at each place).
pub(crate) fn one_sleeve(models: &[ArmModel]) -> Vec<ArmModel> {
    if models.len() < 2 {
        return models.to_vec();
    }
    let size = models[0].radius.len();
    let half = size >> 1;
    let alike: Vec<&ArmModel> = models.iter().filter(|m| m.radius.len() == size).collect();
    let sleeve = |i: usize| {
        let mut all: Vec<f64> = alike.iter().map(|m| m.radius[i]).collect();
        all.sort_by(f64::total_cmp);
        all[(all.len() - 1).min(1)]
    };
    models
        .iter()
        .map(|m| if m.radius.len() == size { ArmModel { radius: m.radius.iter().enumerate().map(|(i, r)| if i < half { *r } else { r.min(sleeve(i)) }).collect(), ..m.clone() } } else { m.clone() })
        .collect()
}

/// `turned`: `q` turned by `angle` about `c` in the picture's plane, its depth kept.
fn turned(q: V3, c: V3, angle: f64) -> V3 {
    let (x, y) = (q[0] - c[0], q[1] - c[1]);
    let (cos, sin) = (angle.cos(), angle.sin());
    [c[0] + x * cos - y * sin, c[1] + x * sin + y * cos, q[2]]
}

/// `swung`: the hand turned about the wrist, the forearm about the elbow, the arm about the shoulder.
pub(crate) fn swung(pose: &Pose, arm: f64, forearm: f64, hand: f64) -> Pose {
    let mut pts: Vec<V3> = pose.hand.iter().map(|q| turned(*q, pose.w, hand)).collect();
    let w = turned(pose.w, pose.e, forearm);
    pts = pts.iter().map(|q| turned(*q, pose.e, forearm)).collect();
    let e = turned(pose.e, pose.s, arm);
    let w = turned(w, pose.s, arm);
    pts = pts.iter().map(|q| turned(*q, pose.s, arm)).collect();
    Pose { s: pose.s, e, w, hand: pts }
}

/// `draped`: the arm turned on about the shoulder by its elbow's share, and its forearm on about
/// the elbow by the wrist's beyond that.
pub(crate) fn draped(pose: &Pose, at_elbow: f64, at_wrist: f64) -> Pose {
    let e = turned(pose.e, pose.s, at_elbow);
    let hand = pose.hand.iter().map(|q| turned(turned(*q, pose.s, at_elbow), e, at_wrist - at_elbow)).collect();
    Pose { s: pose.s, e, w: turned(turned(pose.w, pose.s, at_elbow), e, at_wrist - at_elbow), hand }
}

/// `armPoints`: the arm's points (shoulder, elbow, wrist, hand) as x, y pairs.
pub(crate) fn arm_points(pose: &Pose) -> Vec<f64> {
    [pose.s, pose.e, pose.w].iter().chain(&pose.hand).flat_map(|q| [q[0], q[1]]).collect()
}
