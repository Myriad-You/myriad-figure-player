//! Where the modelled arm is (`arm3dMotion.ts`): from hanging (the portrait) up to the gesture
//! along a curve near the drawn poses, held with a wave or a sway, and let go straight down to
//! hanging.

use super::math::{HAND_CHAINS, V3, add, bspline, carry, len, lerp, mul, norm, slerp, smoothstep, spin, sub};
use super::model::{Bones, Shape};
use crate::loop_rate::loop_rate;

/// `HAND_TURNS`: pose space over which a figure's drawn hand turns into the gesture's.
const HAND_TURNS: [f64; 2] = [0.25, 0.7];
/// `RISE_LEAD`, `RISE_LAG`: a raise, the forearm running ahead of the upper arm (a figure's and a
/// bust's), and the upper arm behind (a figure's).
const RISE_LEAD: f64 = 1.7;
const RISE_LAG: f64 = 1.5;
/// `WAVE_OPEN`, `WAVE_LEAN`: held waving, a figure's elbow stands out from where the picture drew
/// it, the forearm with it (radians).
const WAVE_OPEN: f64 = 0.3;
const WAVE_LEAN: f64 = 0.12;
/// `BUST_WAVE`, `BUST_WAVE_HZ`: a bust's held wave about the elbow (radians) and its rate (Hz),
/// smaller and slower than a figure's: seen near, her hand ran out past the picture's edge.
const BUST_WAVE: f64 = 0.12;
const BUST_WAVE_HZ: f64 = 1.15;
/// `LOWER_SECONDS`: let go from the gesture, a bust's arm is lowered over this long, set down,
/// not dropped.
const LOWER_SECONDS: f64 = 1.0;
/// `LOWER_LEAN`: how far a bust's hand leans with its forearm on the way down (radians, at most).
const LOWER_LEAN: f64 = 0.65;
/// `FALL_LEAD`, `FIGURE_FALL_LEAD`: how far the forearm leads the upper arm down (an exponent on
/// the forearm's share of the way), a bust's and a figure's.
const FALL_LEAD: f64 = 0.4;
const FIGURE_FALL_LEAD: f64 = 0.8;
/// `HOLD_DRIFT`, `HOLD_WRIST`: held (not waving), a bust's hand drifts a little, forearm and
/// wrist (radians).
const HOLD_DRIFT: f64 = 0.018;
const HOLD_WRIST: f64 = 0.014;
/// `RISE_WAY`: how far a bust's forearm leans in across her body and toward the viewer on its
/// way up (`way`'s `[inward, forward]`).
const RISE_WAY: [f64; 2] = [0.6, 0.8];
/// `ARRIVES`: progress from which a rise slows into the gesture.
const ARRIVES: f64 = 0.8;
/// The hand's way is walked in this many steps (`STEPS`).
const STEPS: usize = 64;

/// One arm posed (`Arm3DPose`): shoulder, elbow, wrist and its hand's 21 points.
#[derive(Debug, Clone, PartialEq)]
pub struct Pose {
    pub s: V3,
    pub e: V3,
    pub w: V3,
    pub hand: Vec<V3>,
}

/// `handOffsets`: the drawn hand as 3D offsets from its wrist; a finger the drawing hides goes
/// back behind the hand and runs no longer than a finger beside it.
fn hand_offsets(shape: &Shape) -> Vec<V3> {
    let h = &shape.hand;
    let w = shape.raised.w;
    let mut pts = vec![[0.0; 3]; 21];
    pts[0] = [h[0][0] - w[0], h[0][1] - w[1], 0.0];
    let size = (h[9][0] - h[0][0]).hypot(h[9][1] - h[0][1]);
    for (ci, chain) in HAND_CHAINS.iter().enumerate() {
        let total: f64 = (1..chain.len()).map(|i| (h[chain[i]][0] - h[chain[i - 1]][0]).hypot(h[chain[i]][1] - h[chain[i - 1]][1])).sum();
        let hid = shape.hidden_fingers.contains(&ci);
        let sc = if hid { (size * if ci == 0 { 0.85 } else { 1.0 } / total.max(1e-6)).min(1.0) } else { 1.0 };
        for i in 1..chain.len() {
            let (a, b) = (h[chain[i - 1]], h[chain[i]]);
            let l = (b[0] - a[0]).hypot(b[1] - a[1]);
            let prev = pts[chain[i - 1]];
            pts[chain[i]] = [prev[0] + (b[0] - a[0]) * sc, prev[1] + (b[1] - a[1]) * sc, prev[2] + if hid { -l * 0.35 * sc } else { 0.0 }];
        }
    }
    pts
}

/// A damped spring, stepped in four (`Spring`).
#[derive(Debug, Clone, Copy, PartialEq)]
struct Spring {
    x: f64,
    v: f64,
    omega: f64,
    zeta: f64,
}

impl Spring {
    fn new(x: f64, omega: f64, zeta: f64) -> Spring {
        Spring { x, v: 0.0, omega, zeta }
    }

    fn step(&mut self, target: f64, dt: f64) {
        let h = dt / 4.0;
        for _ in 0..4 {
            self.v += (-(self.omega * self.omega) * (self.x - target) - 2.0 * self.zeta * self.omega * self.v) * h;
            self.x += self.v * h;
        }
    }
}

/// What it hangs as, when not its own (`hang`): a bust's one arm for all its gestures hangs as the
/// leading one's.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Hang {
    pub(crate) rest: Bones,
    pub(crate) upper: f64,
    pub(crate) fore: f64,
}

impl Hang {
    pub(crate) fn of(shape: &Shape) -> Hang {
        Hang { rest: shape.rest, upper: shape.upper, fore: shape.fore }
    }
}

/// `Arm3DMotion`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Motion {
    d: Shape,
    wave: bool,
    out: f64,
    keep_hand: bool,
    hang: Option<Hang>,
    dirs_u: [V3; 2],
    dirs_f: [V3; 2],
    hands: [Vec<V3>; 2],
    p: Spring,
    flick: Spring,
    held: f64,
    sway: f64,
    last: Option<f64>,
    direct: f64,
    fall: f64,
    /// `lowerFrom`, `lowerV`, `lowerT`: where the progress was let go from (`None` while wanted),
    /// how fast it was going then, and for how long it has been lowered.
    lower_from: Option<f64>,
    lower_v: f64,
    lower_t: f64,
    /// `away`: which way is away from her body (1 the picture's right), the side a lowered
    /// forearm swings by.
    away: f64,
    walk_f: Vec<f64>,
    walk_a: Vec<f64>,
    pub(crate) wanted: bool,
    /// The loop its held motion comes round in, seconds; 0 for none (`loop`).
    pub(crate) loop_seconds: f64,
    figure: bool,
}

/// `P(i)` of a B-spline through two ends, extended linearly past them.
fn way_point(get: &dyn Fn(usize) -> V3, i: i32) -> V3 {
    match i {
        i if i < 0 => sub(mul(get(0), 2.0), get(1)),
        i if i > 1 => sub(mul(get(1), 2.0), get(0)),
        i => get(i as usize),
    }
}

fn spline(get: &dyn Fn(usize) -> V3, at: f64) -> V3 {
    norm(bspline(way_point(get, -1), way_point(get, 0), way_point(get, 1), way_point(get, 2), at))
}

impl Motion {
    /// `out`: which way is away from her body for a standing figure's arm (1 the picture's right,
    /// −1 its left), raising it elbow first. `keep_hand`: a figure's hand hangs as the gesture's
    /// own. `hang`: the arm it hangs as. `away`: which way is away from her body for any arm (`out`
    /// for a figure), the side a bust's forearm passes by.
    pub(crate) fn new(d: &Shape, wave: bool, out: f64, keep_hand: bool, hang: Option<Hang>, away: f64) -> Motion {
        let figure = d.rest_hand.is_some();
        let all = [d.rest, d.raised];
        // Every pose hangs from the portrait's shoulder, its elbow where the picture drew it and as
        // deep as the bone needs.
        let s0 = d.rest.s;
        let deep = |e: V3, s: V3, upper: f64, from: V3| {
            let (x, y) = (e[0] - from[0], e[1] - from[1]);
            let z = (upper * upper - x * x - y * y).max(0.0).sqrt();
            norm([x, y, if e[2] - s[2] < 0.0 { -z } else { z }])
        };
        let mut dirs_u = all.map(|k| deep(k.e, k.s, d.upper, s0));
        let mut dirs_f = all.map(|k| norm(sub(k.w, k.e)));
        if let Some(hang) = &hang {
            dirs_u[0] = deep(hang.rest.e, hang.rest.s, hang.upper, hang.rest.s);
            dirs_f[0] = norm(sub(hang.rest.w, hang.rest.e));
        }
        // A bust's portrait has no hand hanging: it is the gesture's. A figure's hangs as drawn.
        let hand = hand_offsets(d);
        let mut hands = [d.rest_hand.as_ref().map_or_else(|| hand.clone(), |drawn| drawn.iter().map(|p| [p[0] - d.rest.w[0], p[1] - d.rest.w[1], 0.0]).collect()), hand.clone()];
        if d.rest_hand.is_some() && keep_hand {
            // By way of toward you, as a hand on an arm is turned.
            let mid = norm(add(add(dirs_f[1], dirs_f[0]), [0.0, 0.0, 0.6]));
            hands[0] = hand.iter().map(|q| carry(carry(*q, dirs_f[1], mid), mid, dirs_f[0])).collect();
        }
        let mut motion = Motion {
            d: d.clone(),
            wave,
            out,
            keep_hand,
            hang,
            dirs_u,
            dirs_f,
            hands,
            p: Spring::new(0.0, std::f64::consts::TAU * 1.25, 0.72),
            flick: Spring::new(0.0, std::f64::consts::TAU * 3.6, 0.38),
            held: 0.0,
            sway: 0.0,
            last: None,
            direct: 0.0,
            fall: 0.0,
            lower_from: None,
            lower_v: 0.0,
            lower_t: 0.0,
            away,
            walk_f: vec![0.0],
            walk_a: vec![0.0],
            wanted: false,
            loop_seconds: 0.0,
            figure,
        };
        // Progress runs along the way the hand travels as it is seen, not evenly in pose.
        let points = |m: &Motion, f: f64| -> Vec<V3> {
            let q = m.shape(f);
            [0, 9, 4, 8, 12, 16, 20].iter().map(|&j| add(q.w, q.hand[j])).collect()
        };
        let mut prev = points(&motion, 0.0);
        for i in 1..=STEPS {
            let f = i as f64 / STEPS as f64;
            let q = points(&motion, f);
            let step = q.iter().zip(&prev).map(|(p, r)| (p[0] - r[0]).hypot(p[1] - r[1])).sum::<f64>() / q.len() as f64;
            motion.walk_f.push(f);
            let last = motion.walk_a[i - 1];
            motion.walk_a.push(last + step + 1e-3);
            prev = q;
        }
        let walked = *motion.walk_a.last().unwrap_or(&1.0);
        motion.walk_a.iter_mut().for_each(|x| *x /= walked);
        motion
    }

    /// `keyAt`: pose space (0 hanging, 1 the gesture) at progress `x` along the hand's way, slowed
    /// to a stop over the last stretch.
    fn key_at(&self, x: f64) -> f64 {
        let u = ((x - ARRIVES) / (1.0 - ARRIVES)).clamp(0.0, 1.0);
        let t = (if x < ARRIVES { x } else { ARRIVES + (1.0 - ARRIVES) * (u + u * u - u * u * u) }).clamp(0.0, 1.0);
        let a = &self.walk_a;
        let (mut lo, mut hi) = (0, a.len() - 1);
        while hi - lo > 1 {
            let mid = (lo + hi) >> 1;
            if a[mid] <= t {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        self.walk_f[lo] + (self.walk_f[hi] - self.walk_f[lo]) * (t - a[lo]) / (a[hi] - a[lo]).max(1e-9)
    }

    /// `fallLead`.
    fn fall_lead(&self) -> f64 {
        if self.figure { FIGURE_FALL_LEAD } else { FALL_LEAD }
    }

    /// Between the curve's pose space and the straight way's, as far as the arm follows each.
    fn turned_at(&self) -> f64 {
        let along = self.key_at(self.p.x);
        let straight = self.p.x.clamp(0.0, 1.0).powf(1.0 + self.fall_lead() * self.fall);
        along + (straight - along) * self.direct
    }

    /// `handRest`: how much a figure's hand still is the portrait's drawn one (1 at rest).
    pub(crate) fn hand_rest(&self) -> f64 {
        if !self.figure || self.keep_hand {
            return 0.0;
        }
        1.0 - smoothstep(HAND_TURNS[0] - 0.05, HAND_TURNS[1], self.turned_at())
    }

    /// `hangHand`: its hand as it hangs, from the wrist.
    pub(crate) fn hang_hand(&self) -> &[V3] {
        &self.hands[0]
    }

    /// `hangIn`: hanging, it has `hand` and turns into its own on the way up.
    pub(crate) fn hang_in(&mut self, hand: Vec<V3>) {
        if self.keep_hand && self.figure {
            self.hands[0] = hand;
        }
    }

    /// `handTurned`: how far a figure's hand is the gesture's own.
    pub(crate) fn hand_turned(&self) -> f64 {
        if !self.figure {
            return 1.0;
        }
        smoothstep(HAND_TURNS[0], HAND_TURNS[1], self.turned_at())
    }

    /// `hanging`: how near hanging the arm is (1 hanging).
    pub(crate) fn hanging(&self) -> f64 {
        let t = (self.p.x / 0.7).clamp(0.0, 1.0);
        1.0 - t * t * (3.0 - 2.0 * t)
    }

    pub(crate) fn progress(&self) -> f64 {
        self.p.x
    }

    /// `down`: back at hanging, if its wrist still settles.
    pub(crate) fn down(&self) -> bool {
        !self.wanted && self.p.x.abs() < 0.002 && self.p.v.abs() < 0.01 && self.sway < 0.01
    }

    /// `resting`: back at hanging and still.
    pub(crate) fn resting(&self) -> bool {
        self.down() && self.flick.x.abs() < 1e-3
    }

    /// `snap`: put at the gesture, held, or at hanging, at once and still.
    pub(crate) fn snap(&mut self, raised: bool) {
        self.wanted = raised;
        self.p.x = if raised { 1.0 } else { 0.0 };
        self.p.v = 0.0;
        self.flick.x = 0.0;
        self.flick.v = 0.0;
        self.direct = if raised { 0.0 } else { 1.0 };
        self.fall = 0.0;
        self.lower_from = None;
        self.sway = 0.0;
        self.held = 0.0;
    }

    /// `lower`: let go, down along an eased curve over `LOWER_SECONDS` (less from part of the way
    /// up), setting out at the speed it had.
    fn lower(&mut self, dt: f64) {
        let (from, v0) = match self.lower_from {
            Some(from) => (from, self.lower_v),
            None => {
                self.lower_from = Some(self.p.x);
                self.lower_v = self.p.v;
                self.lower_t = 0.0;
                (self.p.x, self.p.v)
            }
        };
        // At hanging and still (an arm never raised): its numbers left exactly as they were.
        if from == 0.0 && v0 == 0.0 {
            return;
        }
        let span = LOWER_SECONDS * from.clamp(0.4, 1.0);
        self.lower_t += dt;
        let u = (self.lower_t / span).min(1.0);
        // Hermite from (from, v0) to (0, 0).
        self.p.x = from * (2.0 * u * u * u - 3.0 * u * u + 1.0) + v0 * span * (u * u * u - 2.0 * u * u + u);
        self.p.v = if u < 1.0 { from * (6.0 * u * u - 6.0 * u) / span + v0 * (3.0 * u * u - 4.0 * u + 1.0) } else { 0.0 };
    }

    pub(crate) fn step(&mut self, time: f64) {
        let dt = self.last.map_or(0.0, |last| (time - last).clamp(0.0, 1.0 / 30.0));
        self.last = Some(time);
        let before = self.p.x;
        // (A whole figure's arm keeps the spring both ways.)
        if self.wanted || self.figure {
            self.lower_from = None;
            self.p.step(if self.wanted { 1.0 } else { 0.0 }, dt);
        } else {
            self.lower(dt);
        }
        // Let go, the arm comes straight down from where it is to hanging.
        self.direct += (if self.wanted { 0.0 } else { 1.0 } - self.direct) * (dt / 0.08).min(1.0);
        self.fall += (if !self.wanted && self.p.x > 0.05 { 1.0 } else { 0.0 } - self.fall) * (dt / 0.08).min(1.0);
        // The held motion's clock keeps running while it eases out.
        let holding = self.wanted && self.p.x > 0.9;
        self.sway += (if holding { 1.0 } else { 0.0 } - self.sway) * (dt / if holding { 0.35 } else { 0.12 }).min(1.0);
        self.held = if holding || self.sway > 0.01 { self.held + dt } else { 0.0 };
        let speed = if dt > 0.0 { (self.p.x - before) / dt } else { 0.0 };
        self.flick.step((-0.1 * speed).clamp(-0.5, 0.5), dt);
    }

    /// `restPose`: the gesture exactly as drawn.
    pub(crate) fn rest_pose(&self, anchor: V3) -> Pose {
        self.key_pose(1, anchor)
    }

    /// `foreAt`: the forearm's length at pose space `f`.
    fn fore_at(&self, f: f64) -> f64 {
        let t = f.clamp(0.0, 1.0);
        match self.d.rest_fore.or(self.hang.as_ref().map(|h| h.fore)) {
            None => self.d.fore,
            Some(r) => r + (self.d.fore - r) * t,
        }
    }

    /// `upperAt`: the upper arm's length at pose space `f`.
    fn upper_at(&self, f: f64) -> f64 {
        match &self.hang {
            None => self.d.upper,
            Some(h) => h.upper + (self.d.upper - h.upper) * f.clamp(0.0, 1.0),
        }
    }

    /// The upper arm's length as posed now.
    pub(crate) fn upper(&self) -> f64 {
        self.upper_at(self.p.x)
    }

    /// `keyPose`: pose `i` (0 hanging, 1 the gesture) exactly as drawn.
    pub(crate) fn key_pose(&self, i: usize, anchor: V3) -> Pose {
        let e = add(anchor, mul(self.dirs_u[i], self.upper_at(i as f64)));
        let w = add(e, mul(self.dirs_f[i], self.fore_at(i as f64)));
        Pose { s: anchor, e, w, hand: self.hands[i].iter().map(|o| add(w, *o)).collect() }
    }

    /// `shape`: the arm's directions and the hand (from its wrist) at pose space `f`.
    fn shape(&self, f: f64) -> Shaped {
        let u = f.clamp(0.0, 1.0);
        // A standing figure bends its elbow first and lifts the upper arm after.
        let elbow_first = self.figure && self.out != 0.0;
        let du = spline(&|i| self.dirs_u[i], if elbow_first { u.powf(RISE_LAG) } else { u });
        // A bust's forearm comes up before her body, as it goes down, and ahead of the upper arm.
        let df = if elbow_first {
            self.before(self.dirs_f[0], self.dirs_f[1], 1.0 - (1.0 - u).powf(RISE_LEAD))
        } else if self.figure {
            spline(&|i| self.dirs_f[i], u)
        } else {
            self.way_by(self.dirs_f[0], self.dirs_f[1], 1.0 - (1.0 - u).powf(RISE_LEAD), RISE_WAY)
        };
        // A figure's drawn hand first goes up as drawn, carried by the forearm, and turns into the
        // gesture's only on the way.
        let h = if self.figure { smoothstep(HAND_TURNS[0], HAND_TURNS[1], u) } else { u };
        let hands: [Vec<V3>; 2] = if self.figure { [self.hands[0].iter().map(|q| carry(*q, self.dirs_f[0], df)).collect(), self.hands[1].clone()] } else { self.hands.clone() };
        // The hand by its bones: each bone turns along a smooth curve and keeps its length.
        let mut hand = vec![[0.0; 3]; 21];
        hand[0] = lerp(hands[0][0], hands[1][0], h);
        for chain in HAND_CHAINS {
            for j in 1..chain.len() {
                let (a, b) = (chain[j - 1], chain[j]);
                let bone = |q: &[V3]| sub(q[b], q[a]);
                let dir = spline(&|i| norm(bone(&hands[i])), h);
                let l = len(bone(&hands[0])) * (1.0 - h) + len(bone(&hands[1])) * h;
                hand[b] = add(hand[a], mul(dir, l));
            }
        }
        Shaped { du, df, w: add(mul(du, self.upper_at(u)), mul(df, self.fore_at(u))), hand }
    }

    /// `way`: one end's direction to the other's through in front of her body, the way a hand is
    /// lowered.
    fn way(&self, a: V3, b: V3, f: f64) -> V3 {
        self.way_by(a, b, f, [0.85, 1.0])
    }

    /// `way` with its `[inward, forward]`: how far a bust's leans in across her body and toward the
    /// viewer on the way.
    fn way_by(&self, a: V3, b: V3, f: f64, [inward, forward]: [f64; 2]) -> V3 {
        let far = (1.0 - (a[0] * b[0] + a[1] * b[1] + a[2] * b[2])) / 2.0;
        let m = norm(add(add(a, b), mul([if self.figure { 0.0 } else { -self.away * inward }, 0.0, forward], 1.2 * far)));
        slerp(slerp(a, m, f), slerp(m, b, f), f)
    }

    /// `before`: a forearm's direction from hanging to raised by way of before her body and out.
    fn before(&self, a: V3, b: V3, f: f64) -> V3 {
        let far = (1.0 - (a[0] * b[0] + a[1] * b[1] + a[2] * b[2])) / 2.0;
        let m = norm(add(add(a, b), mul([self.out * 0.25, 0.0, 0.95], 1.2 * far)));
        slerp(slerp(a, m, f), slerp(m, b, f), f)
    }

    /// `carried`: pose `i`'s hand carried with the forearm along the straight way, a step at a time.
    fn carried(&self, i: usize, from: f64, to: f64) -> Vec<V3> {
        let mut h = self.hands[i].clone();
        let mut at = self.way(self.dirs_f[0], self.dirs_f[1], from);
        for k in 1..=12 {
            let next = self.way(self.dirs_f[0], self.dirs_f[1], from + (to - from) * k as f64 / 12.0);
            h = h.iter().map(|q| carry(*q, at, next)).collect();
            at = next;
        }
        h
    }

    /// `straight`: let go, the forearm falls ahead of the upper arm.
    fn straight(&self, f: f64, fall: f64) -> (V3, V3, Vec<V3>) {
        let ff = f.powf(1.0 + self.fall_lead() * fall);
        let du = self.way(self.dirs_u[0], self.dirs_u[1], f);
        let df = self.way(self.dirs_f[0], self.dirs_f[1], ff);
        // A bust's hand keeps the side the picture drew toward the viewer, only leaning with the forearm in the
        // picture's plane.
        if !self.figure {
            let r = self.dirs_f[1];
            let lean = LOWER_LEAN * (r[0] * df[1] - r[1] * df[0]) / r[0].hypot(r[1]).max(1e-6) * smoothstep(0.05, 0.3, ff);
            return (du, df, self.hands[1].iter().map(|q| spin(*q, lean)).collect());
        }
        let (a, b) = (self.carried(0, 0.0, ff), self.carried(1, 1.0, ff));
        (du, df, blend_hands(&a, &b, smoothstep(HAND_TURNS[0], HAND_TURNS[1], ff)))
    }

    /// `pose`: the arm now, from its shoulder at `anchor`.
    pub(crate) fn pose(&self, anchor: V3) -> Pose {
        let Shaped { mut du, mut df, mut hand, .. } = self.shape(self.key_at(self.p.x));
        if self.direct > 0.001 {
            let (gu, gf, gh) = self.straight(self.p.x.clamp(0.0, 1.0), self.fall);
            let t = self.direct;
            du = slerp(du, gu, t);
            df = slerp(df, gf, t);
            hand = blend_hands(&hand, &gh, t);
        }
        // Past the gesture the forearm runs on a little; held, it waves about the elbow.
        let ramp = self.sway;
        let mut turn = (self.p.x - 1.0).max(0.0) * -0.9;
        let (wave_amp, wave_hz) = if self.figure { (0.2, 1.6) } else { (BUST_WAVE, BUST_WAVE_HZ) };
        let rate = |hz: f64| loop_rate(hz, self.loop_seconds, 1.0);
        let wave_hz = rate(wave_hz);
        if self.wave {
            turn += ramp * wave_amp * (self.held * std::f64::consts::TAU * wave_hz).sin();
        } else {
            let drift = if self.figure { 0.0 } else { HOLD_DRIFT };
            turn += ramp * (0.025 * (self.held * std::f64::consts::TAU * rate(0.4)).sin() + drift * (self.held * std::f64::consts::TAU * rate(0.13)).sin());
        }
        df = spin(df, turn);
        // Held, a waving figure's elbow comes out from her body, the forearm leaning with it.
        if self.wave && self.figure && self.out != 0.0 {
            du = spin(du, self.out * ramp * -WAVE_OPEN);
            df = spin(df, self.out * ramp * WAVE_LEAN);
        }
        let s = anchor;
        let e = add(s, mul(du, self.upper()));
        let w = add(e, mul(df, self.fore_at(self.p.x)));
        let (wave_wrist, hold_wrist) = if self.figure { (0.12, 0.0) } else { (0.08, HOLD_WRIST) };
        let wrist = if self.wave { -ramp * wave_wrist * (self.held * std::f64::consts::TAU * wave_hz - 0.9).sin() } else { ramp * hold_wrist * (self.held * std::f64::consts::TAU * rate(0.21)).sin() };
        let wrist_turn = turn + self.flick.x + wrist;
        Pose { s, e, w, hand: hand.iter().map(|o| add(w, spin(*o, wrist_turn))).collect() }
    }
}

/// What `shape` gives: the upper arm's and forearm's directions, the wrist from the shoulder,
/// and the hand from the wrist.
struct Shaped {
    du: V3,
    df: V3,
    w: V3,
    hand: Vec<V3>,
}

/// `blendHands`: two hands bone by bone.
pub(crate) fn blend_hands(a: &[V3], b: &[V3], t: f64) -> Vec<V3> {
    let mut hand = vec![[0.0; 3]; 21];
    hand[0] = lerp(a[0], b[0], t);
    for chain in HAND_CHAINS {
        for j in 1..chain.len() {
            let (p, q) = (chain[j - 1], chain[j]);
            let (ba, bb) = (sub(a[q], a[p]), sub(b[q], b[p]));
            hand[q] = add(hand[p], mul(slerp(norm(ba), norm(bb), t), len(ba) * (1.0 - t) + len(bb) * t));
        }
    }
    hand
}

/// `wristOverUpper`: how far the wrist lies over the upper arm on screen, and the upper arm's
/// radius there: `(se, t, ru, over)`.
pub(crate) fn wrist_over_upper(d: &Shape, pose: &Pose) -> (V3, f64, f64, f64) {
    let se = sub(pose.e, pose.s);
    let l2 = se[0] * se[0] + se[1] * se[1];
    let t = (((pose.w[0] - pose.s[0]) * se[0] + (pose.w[1] - pose.s[1]) * se[1]) / l2.max(1e-6)).clamp(0.0, 1.0);
    let ru = d.radius[js_round(t * (d.radius.len() as f64 / 2.0 - 1.0)) as usize];
    let off = (pose.w[0] - (pose.s[0] + se[0] * t)).hypot(pose.w[1] - (pose.s[1] + se[1] * t));
    (se, t, ru, 1.0 - smoothstep(ru, ru * 1.5, off))
}

/// `Math.round`: half up.
pub(crate) fn js_round(x: f64) -> f64 {
    (x + 0.5).floor()
}

/// `liftForearm`: folded back over the upper arm, the forearm lies in front of it.
pub(crate) fn lift_forearm(d: &Shape, pose: &Pose) -> Pose {
    let (se, t, ru, over) = wrist_over_upper(d, pose);
    let lift = over * (ru * 1.1 - (pose.w[2] - (pose.s[2] + se[2] * t))).max(0.0);
    if lift <= 0.0 {
        return pose.clone();
    }
    Pose { s: pose.s, e: pose.e, w: [pose.w[0], pose.w[1], pose.w[2] + lift], hand: pose.hand.iter().map(|q| [q[0], q[1], q[2] + lift]).collect() }
}

/// `forearmOver`: what a picture of the arm posed so has lying over its upper sleeve: a band `r`
/// either side of `from`–`to`. A sleeve off its bone (`foreShift`) has the band out to its two sides.
pub(crate) fn forearm_over(radius: &[f64], fore_shift: Option<&[f64]>, pose: &Pose) -> ([f64; 2], [f64; 2], f64) {
    let r = 1.05 * radius[radius.len() >> 1..].iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let way = sub(pose.w, pose.e);
    let start = (r / len(way).max(1e-6)).min(1.0);
    let from = [pose.e[0] + way[0] * start, pose.e[1] + way[1] * start];
    let to = [pose.hand[9][0], pose.hand[9][1]];
    let seen = way[0].hypot(way[1]);
    let Some(shift) = fore_shift.filter(|_| seen >= 1e-6) else { return (from, to, r) };
    let turned = seen / len(way).max(1e-6);
    let widths = &radius[radius.len() - shift.len()..];
    let mut near = 1.05 * radius[radius.len() - 1];
    let mut far = near;
    for (width, s) in widths.iter().zip(shift) {
        near = near.max(1.05 * width - s * turned);
        far = far.max(1.05 * width + s * turned);
    }
    let by = (far - near) / 2.0 / seen;
    ([from[0] - way[1] * by, from[1] + way[0] * by], [to[0] - way[1] * by, to[1] + way[0] * by], (near + far) / 2.0)
}
