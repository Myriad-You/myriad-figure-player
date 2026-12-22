//! Putting a hand where it is wanted, and the way between one stance of the arm and the next
//! (`arm3dReach.ts`).

use super::math::{V3, add, carry, cross, dot, len, mul, norm, smoothstep, spin, sub};
use super::motion::blend_hands;

/// Where a hand is wanted, from its shoulder, in arm lengths (`Anime25DArmAim`): `out` away from
/// her body, `up`, `forward` toward you; `swivel` turns the elbow about the line from shoulder to
/// hand (radians; 0 where an arm's elbow falls of itself); `hand` names the gesture whose drawn
/// hand it wears, unnamed the one drawn nearest where the aim began.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Aim {
    pub out: f64,
    pub up: f64,
    pub forward: f64,
    pub swivel: f64,
    pub hand: Option<String>,
}

/// An arm without its shoulder (`Arm3DStance`): its bones' directions and lengths, its hand from
/// the wrist, how much a figure's hand still is her drawn one, and how near hanging it is.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Stance {
    pub(crate) du: V3,
    pub(crate) df: V3,
    pub(crate) upper: f64,
    pub(crate) fore: f64,
    pub(crate) hand: Vec<V3>,
    pub(crate) hand_rest: f64,
    pub(crate) hanging: f64,
}

/// `POLE`: where an elbow falls of itself, seen from the shoulder: down, a little out and back.
const POLE: V3 = [0.35, 1.0, -0.5];

/// `poleFrame`: across the line to the hand `t`, toward where the elbow falls, and square to that.
fn pole_frame(t: V3, side: f64) -> (V3, V3) {
    let down = [POLE[0] * side, POLE[1], POLE[2]];
    let mut p = sub(down, mul(t, dot(down, t)));
    if len(p) < 1e-4 {
        p = sub([side, 0.0, 0.0], mul(t, t[0] * side));
    }
    let p = norm(p);
    (p, cross(t, p))
}

/// `arm3DAimBones`: the two bones that put the hand where `aim` wants it, on `side` (1 the
/// picture's right, −1 its left): `(du, df)`.
pub(crate) fn aim_bones(aim: &Aim, side: f64, upper: f64, fore: f64) -> (V3, V3) {
    let reach = upper + fore;
    let t = [aim.out * side * reach, -aim.up * reach, aim.forward * reach];
    let far = len(t);
    let c = reach.min(((upper - fore).abs() + reach * 1e-3).max(far));
    let dir = if far < 1e-6 { [0.0, 1.0, 0.0] } else { mul(t, 1.0 / far) };
    let (p, q) = pole_frame(dir, side);
    let n = add(mul(p, aim.swivel.cos()), mul(q, aim.swivel.sin()));
    let cos_a = ((upper * upper + c * c - fore * fore) / (2.0 * upper * c)).clamp(-1.0, 1.0);
    let sin_a = (1.0 - cos_a * cos_a).sqrt();
    let e = add(mul(dir, upper * cos_a), mul(n, upper * sin_a));
    (norm(e), norm(sub(mul(dir, c), e)))
}

/// `arm3DAimOf`: the aim two bones make (`hand` none).
pub(crate) fn aim_of(du: V3, df: V3, side: f64, upper: f64, fore: f64) -> Aim {
    let reach = upper + fore;
    let e = mul(du, upper);
    let w = add(e, mul(df, fore));
    let far = len(w);
    let dir = if far < 1e-6 { [0.0, 1.0, 0.0] } else { mul(w, 1.0 / far) };
    let (p, q) = pole_frame(dir, side);
    let n = sub(e, mul(dir, dot(e, dir)));
    Aim { out: w[0] * side / reach, up: -w[1] / reach, forward: w[2] / reach, swivel: if len(n) < 1e-6 { 0.0 } else { dot(n, q).atan2(dot(n, p)) }, hand: None }
}

/// `VIEWER`: how far off you stand, in arm lengths: a hand reached toward you grows as if seen
/// from there.
const VIEWER: f64 = 3.5;

/// `arm3DAimHand`: a drawn hand (from its wrist, forearm along `drawn`) on a forearm along `df`,
/// turned in the picture's plane as the forearm is seen to turn and larger the nearer it comes;
/// `turned` the turn it had last. Gives the hand and its turn.
pub(crate) fn aim_hand(hand: &[V3], drawn: V3, df: V3, depth: f64, turned: f64) -> (Vec<V3>, f64) {
    let seen = df[0].hypot(df[1]);
    let mut turn = turned;
    if seen > 1e-3 && drawn[0].hypot(drawn[1]) > 1e-3 {
        turn = df[1].atan2(df[0]) - drawn[1].atan2(drawn[0]);
        turn += std::f64::consts::TAU * super::motion::js_round((turned - turn) / std::f64::consts::TAU);
    }
    let by = turn * smoothstep(0.2, 0.55, seen);
    let size = (VIEWER / (VIEWER - depth)).clamp(0.75, 1.6);
    (hand.iter().map(|q| mul(spin(*q, by), size)).collect(), turn)
}

/// `arm3DCarryHand`: a modelled hand turned with the forearm as a hand on an arm is, by way of
/// toward you, and larger the nearer it comes.
pub(crate) fn carry_hand(hand: &[V3], drawn: V3, df: V3, depth: f64) -> Vec<V3> {
    let mid = norm(add(add(drawn, df), [0.0, 0.0, 0.6]));
    let size = (VIEWER / (VIEWER - depth)).clamp(0.75, 1.6);
    hand.iter().map(|q| mul(carry(carry(*q, drawn, mid), mid, df), size)).collect()
}

/// `HELD_REACH`, `HELD_SWIVEL`: the furthest a gesture is held off where it is drawn: arm lengths each way, and the
/// elbow's turn (radians).
const HELD_REACH: f64 = 0.25;
const HELD_SWIVEL: f64 = 0.5;

/// `Arm3DHeld`: where a gesture holds the hand off where it is drawn (`armVariant.held`): the arm's bones (`(du, df)`)
/// as drawn and as held, and the aim that holds it there.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct HeldOff {
    drawn: (V3, V3),
    held: (V3, V3),
    pub(crate) aim: Aim,
}

/// `arm3DHeldOff`: `off`, as the package has it, from the bones as drawn; none where there is none, or it is not
/// numbers. One further than it may be is taken as far as it may.
pub(crate) fn held_off(off: Option<&serde_json::Value>, drawn: (V3, V3), side: f64, upper: f64, fore: f64) -> Option<HeldOff> {
    let off = off?;
    let of = |key: &str| off.get(key)?.as_f64().filter(|n| n.is_finite());
    let or_none = |key: &str| if off.get(key).is_some() { of(key) } else { Some(0.0) };
    let (out, up, forward, swivel) = (of("out")?, of("up")?, or_none("forward")?, or_none("swivel")?);
    if [out, up, forward, swivel].iter().all(|n| *n == 0.0) {
        return None;
    }
    let at = aim_of(drawn.0, drawn.1, side, upper, fore);
    let aim = Aim {
        out: at.out + out.clamp(-HELD_REACH, HELD_REACH),
        up: at.up + up.clamp(-HELD_REACH, HELD_REACH),
        forward: at.forward + forward.clamp(-HELD_REACH, HELD_REACH),
        swivel: at.swivel + swivel.clamp(-HELD_SWIVEL, HELD_SWIVEL),
        hand: None,
    };
    Some(HeldOff { drawn, held: aim_bones(&aim, side, upper, fore), aim })
}

/// `arm3DBared`: how far to a bust's gesture layer is faded out, `dt` on from `before`: what it draws under the arm is
/// there to be covered, and an arm put elsewhere (`put`: held off its drawing, or aimed) uncovers it. By how far the elbow
/// (`e`) is, as seen, off the way from where the arm hangs to where it is drawn, of the upper arm; else it only fades back in.
pub(crate) fn bared(before: f64, e: V3, [hangs, drawn]: [V3; 2], upper: f64, put: bool, dt: f64) -> f64 {
    if !put && before <= 0.0 {
        return 0.0;
    }
    let (ux, uy) = (drawn[0] - hangs[0], drawn[1] - hangs[1]);
    let (vx, vy) = (e[0] - hangs[0], e[1] - hangs[1]);
    let along = ((vx * ux + vy * uy) / (ux * ux + uy * uy).max(1e-9)).clamp(0.0, 1.0);
    let to: f64 = if len([vx - ux * along, vy - uy * along, 0.0]) > upper * if before > 0.0 { 0.04 } else { 0.06 } { 1.0 } else { 0.0 };
    let step = dt / 0.1;
    to.min(if put { before + step } else { before }).max(before - step)
}

/// `arm3DHeldStance`: a gesture's own motion moved to where it is held, by as much as it is up: each bone turned as the
/// drawn one is to the held one, and the hand with the forearm as an aim's is (a figure's, `modelled`, turned as a hand
/// on an arm; a bust's in the picture's plane).
pub(crate) fn held_stance(stance: Stance, at: &HeldOff, modelled: bool) -> Stance {
    let by = 1.0 - stance.hanging;
    if by <= 0.0 {
        return stance;
    }
    let turned = |v: V3, a: V3, b: V3| norm(carry(v, a, norm(add(mul(a, 1.0 - by), mul(b, by)))));
    let du = turned(stance.du, at.drawn.0, at.held.0);
    let df = turned(stance.df, at.drawn.1, at.held.1);
    let (upper, fore) = (stance.upper, stance.fore);
    let depth = ((du[2] - stance.du[2]) * upper + (df[2] - stance.df[2]) * fore) / (upper + fore);
    let hand = if modelled { carry_hand(&stance.hand, stance.df, df, depth) } else { aim_hand(&stance.hand, stance.df, df, depth, 0.0).0 };
    Stance { du, df, hand, ..stance }
}

fn rotate(v: V3, r: V3) -> V3 {
    let a = len(r);
    if a < 1e-12 {
        return v;
    }
    let k = mul(r, 1.0 / a);
    let c = a.cos();
    add(add(mul(v, c), mul(cross(k, v), a.sin())), mul(k, dot(k, v) * (1.0 - c)))
}

/// `turnBetween`: the turn (its axis, as long as its angle) taking direction `a` to `b`: the least,
/// but near half a turn the way round that passes toward you.
fn turn_between(a: V3, b: V3) -> V3 {
    let ax = cross(a, b);
    let sn = len(ax);
    let co = dot(a, b);
    if sn < 1e-6 {
        if co > 0.0 {
            return [0.0; 3];
        }
        let k = cross(a, [0.0, 0.0, 1.0]);
        return mul(if len(k) < 1e-6 { [1.0, 0.0, 0.0] } else { norm(k) }, std::f64::consts::PI);
    }
    let k = mul(ax, 1.0 / sn);
    let angle = sn.atan2(co);
    if angle > 2.2 && rotate(a, mul(k, angle / 2.0))[2] < 0.0 {
        return mul(k, angle - std::f64::consts::TAU);
    }
    mul(k, angle)
}

/// `FORWARD`: how far a half turn swings out toward you on its way. `STILL`: a turn is over within
/// this. `FASTEST`: the fastest a bone is taken to be turning as it is caught.
const FORWARD: f64 = 0.9;
const STILL: f64 = 2e-4;
const FASTEST: f64 = 14.0;

/// One bone's turn off where it is wanted, dying away like a sprung weight (`Turn`).
#[derive(Debug, Clone, PartialEq)]
struct Turn {
    r: V3,
    v: V3,
    from: f64,
    lift: f64,
    omega: f64,
    zeta: f64,
}

impl Turn {
    fn new(omega: f64, zeta: f64) -> Turn {
        Turn { r: [0.0; 3], v: [0.0; 3], from: 0.0, lift: 0.0, omega, zeta }
    }

    fn set(&mut self, wanted: V3, now: V3, turning: V3) {
        self.r = turn_between(wanted, now);
        let speed = len(turning);
        self.v = if speed > FASTEST { mul(turning, FASTEST / speed) } else { turning };
        self.from = len(self.r);
        self.lift = FORWARD * ((1.0 - self.from.min(std::f64::consts::PI).cos()) / 2.0).powi(2);
    }

    fn step(&mut self, dt: f64) {
        let h = dt / 4.0;
        for _ in 0..4 {
            self.v = add(self.v, mul(add(mul(self.r, -(self.omega * self.omega)), mul(self.v, -2.0 * self.zeta * self.omega)), h));
            self.r = add(self.r, mul(self.v, h));
        }
    }

    fn on(&self, wanted: V3) -> V3 {
        let a = len(self.r);
        if a < 1e-12 {
            return wanted;
        }
        let d = rotate(wanted, self.r);
        if self.lift < 1e-4 {
            return d;
        }
        let s = (std::f64::consts::PI * (a / self.from).min(1.0)).sin();
        norm(add(d, [0.0, 0.0, self.lift * s * s]))
    }

    fn left(&self) -> f64 {
        if self.from < 0.02 { 0.0 } else { (len(self.r) / self.from).min(1.0) }
    }

    fn still(&self) -> bool {
        len(self.r) < STILL && len(self.v) < STILL * 10.0
    }

    fn clear(&mut self) {
        (self.r, self.v, self.from, self.lift) = ([0.0; 3], [0.0; 3], 0.0, 0.0);
    }
}

/// `LEAST`: the least a change takes. `HAND`: what a hand takes to turn into the next in its own time.
const LEAST: f64 = 0.15;
const HAND: f64 = 0.3;

/// `Arm3DTransit`: takes the arm from wherever it is to wherever it is next wanted, with no stop
/// between, each bone a sprung weight, the hand turning from the one into the other meanwhile.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Transit {
    upper: Turn,
    fore: Turn,
    from: Option<Stance>,
    since: f64,
    now: Option<Stance>,
    turning: (V3, V3),
    /// The hand turns into the next one in its own time, not the bones' (`handInTime`).
    pub(crate) hand_in_time: bool,
}

impl Default for Transit {
    fn default() -> Transit {
        Transit {
            upper: Turn::new(std::f64::consts::TAU * 1.35, 0.85),
            fore: Turn::new(std::f64::consts::TAU * 1.1, 0.68),
            from: None,
            since: 0.0,
            now: None,
            turning: ([0.0; 3], [0.0; 3]),
            hand_in_time: false,
        }
    }
}

impl Transit {
    /// Nothing of an earlier stance left in the arm.
    pub(crate) fn idle(&self) -> bool {
        self.from.is_none()
    }

    fn least(&self) -> f64 {
        if self.hand_in_time { HAND } else { LEAST }
    }

    /// How much of what it left is still in the arm (1 just left, 0 arrived).
    pub(crate) fn left(&self) -> f64 {
        if self.from.is_none() {
            return 0.0;
        }
        self.upper.left().max(self.fore.left()).max(1.0 - self.since / self.least()).min(1.0)
    }

    /// `retarget`: from now the arm is wanted as `wanted`, from where it last was.
    pub(crate) fn retarget(&mut self, wanted: &Stance) {
        let Some(now) = self.now.clone() else { return };
        self.upper.set(wanted.du, now.du, self.turning.0);
        self.fore.set(wanted.df, now.df, self.turning.1);
        self.from = Some(now);
        self.since = 0.0;
    }

    /// `pose`: the arm this frame, `dt` on, wanted as `wanted`.
    pub(crate) fn pose(&mut self, wanted: &Stance, dt: f64) -> Stance {
        let mut out = wanted.clone();
        if let Some(from) = self.from.clone() {
            self.upper.step(dt);
            self.fore.step(dt);
            self.since += dt;
            if self.upper.still() && self.fore.still() && self.since >= self.least() {
                self.from = None;
                self.upper.clear();
                self.fore.clear();
            } else {
                let m = smoothstep(0.0, 1.0, self.left());
                // In its own time the hand is the next one, but onto her own drawn hand it turns
                // with the bones; its fingers in their own time either way.
                let own = smoothstep(0.0, 1.0, (1.0 - self.since / HAND).max(0.0));
                let h = if self.hand_in_time && wanted.hand_rest <= from.hand_rest { own } else { m };
                let g = if self.hand_in_time { own } else { h };
                let df = self.fore.on(wanted.df);
                let next: Vec<V3> = if self.hand_in_time { wanted.hand.iter().map(|q| carry(*q, wanted.df, df)).collect() } else { wanted.hand.clone() };
                let last: Vec<V3> = from.hand.iter().map(|q| carry(*q, from.df, df)).collect();
                out = Stance {
                    du: self.upper.on(wanted.du),
                    df,
                    upper: wanted.upper + (from.upper - wanted.upper) * m,
                    fore: wanted.fore + (from.fore - wanted.fore) * m,
                    hand: blend_hands(&next, &last, g),
                    hand_rest: wanted.hand_rest + (from.hand_rest - wanted.hand_rest) * h,
                    hanging: wanted.hanging + (from.hanging - wanted.hanging) * m,
                };
            }
        }
        if let Some(last) = &self.now
            && dt > 0.0
        {
            self.turning = (mul(cross(last.du, out.du), 1.0 / dt), mul(cross(last.df, out.df), 1.0 / dt));
        }
        self.now = Some(out.clone());
        out
    }
}
