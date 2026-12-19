//! A standing figure leaning toward you or away, and turning as she is directed, part after part
//! (`figurePitch.ts`, `figureTurn.ts`).
//!
//! Her lean is her bones' third dimension: her abdomen turns about her hips and her chest on about
//! her waist, in the plane she faces along; everything drawn on her trunk has a depth there (the
//! torso's cylinder) and turns with them, then is seen through one camera that stands still. So her
//! shoulders come nearer and grow more than her waist, and her trunk shows shorter, because it
//! turned. What hangs from her trunk stays upright: her head on her neck (it keeps facing you, and
//! grows about her chin as it nears) and her arms from her shoulders. Below her hips nothing is
//! still either: as her trunk leans in her hips go back, her legs leaning the other way from the
//! ankles; only her feet stay where they stand. A bust has no bones and none of this (its
//! shader's posture is its own).
//!
//! A directed turn is not taken all at once either: her chest leads, her hips come round after it,
//! her arms after her shoulders and a skirt's hem last, past where her hips stop, and back.

use crate::figure::Bone;
use crate::package::TorsoProfile;
use crate::shell::smooth;

/// `FIGURE_PITCH_FORWARD`, `FIGURE_PITCH_BACK`: the lean at `bodyPitch` = +1 (toward you) and −1.
pub(crate) const FORWARD: f64 = 25.0 * std::f64::consts::PI / 180.0;
pub(crate) const BACK: f64 = 20.0 * std::f64::consts::PI / 180.0;
/// `HIP_SHARE`: of the lean, her hips take this share; her waist the rest.
const HIP_SHARE: f64 = 0.5;
/// `LEG_COUNTER`: her legs lean the other way from the ankles by this share of the lean (none
/// floating: she has no weight to keep over her feet).
const LEG_COUNTER: f64 = 0.25;
/// `CAMERA_DISTANCE`: the camera stands this many trunk lengths away, level with her waist.
const CAMERA_DISTANCE: f64 = 4.0;
/// `HEAD_NEARNESS`, `TRUNK_NEARNESS`: her head and trunk show how far they lean out over her hips
/// this many times over (the camera alone gives too little to read as nearer).
const HEAD_NEARNESS: f64 = 2.35;
const TRUNK_NEARNESS: f64 = 2.3;
/// `FRONT_DEPTH`: her trunk's front stands this share of its cylinder's depth out from her spine.
const FRONT_DEPTH: f64 = 0.6;
/// `JOINT_BLEND`: bones blend across her hips and waist over this share of the bones meeting there.
const JOINT_BLEND: f64 = 0.18;
/// `SHOULDER_DEPTH`: an arm hangs from its shoulder this share of her chest's front out.
const SHOULDER_DEPTH: f64 = 0.3;
/// `HIP_FOLLOW`, `CHEST_FOLLOW`, `ARM_FOLLOW`, `KNEE_FOLLOW` (Hz, damping ratio): each comes on a
/// soft spring after the one before.
const HIP_FOLLOW: (f64, f64) = (2.6, 0.7);
const CHEST_FOLLOW: (f64, f64) = (1.7, 0.34);
const ARM_FOLLOW: (f64, f64) = (1.25, 0.42);
/// `KNEE_GIVE`, `KNEE_GIVE_SPEED`: her hips sink by this share of her legs' length while her trunk
/// turns on them at its fastest, less as it slows.
const KNEE_GIVE: f64 = 0.022;
const KNEE_GIVE_SPEED: f64 = 1.3;
const KNEE_FOLLOW: (f64, f64) = (2.4, 0.6);
/// `TURN_GIVE`, `TURN_GIVE_SPEED`: turning on her feet, her hips coming round at that speed, they
/// give this share as far.
const TURN_GIVE: f64 = 0.6;
const TURN_GIVE_SPEED: f64 = 2.0;
/// `HAIR_THROW`: her hair is thrown by a lean this many times as far as her head travels in it.
const HAIR_THROW: f64 = 1.7;
/// `FOLLOW_STEP`: the springs' longest step, so every frame rate moves alike.
const FOLLOW_STEP: f64 = 1.0 / 240.0;
/// `FOLLOW_REST`: a lean or a turn this small, or a spring this near its rest, is none.
const FOLLOW_REST: f64 = 1e-5;
/// `NOD_LEAN`: recruited by a nod alone, her trunk leans at most this far.
const NOD_LEAN: f64 = 0.18;
/// `NECK_SHORTEST`: her neck under a chin come down over it is pressed no shorter than this.
const NECK_SHORTEST: f64 = 0.45;

/// `figurePitchAngle`: the lean toward you at a directed `bodyPitch` and a recruited one (−1…1).
pub(crate) fn angle(directed: f64, recruited: f64) -> f64 {
    let angle = directed * if directed >= 0.0 { FORWARD } else { BACK } + recruited * NOD_LEAN;
    angle.clamp(-BACK, FORWARD)
}

/// How a layer takes the lean (`FigurePitchKind`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    /// Her head and all on it: upright on the top of her neck.
    Head,
    /// Her neck and what is worn on it: on her chest, its top going with her head.
    Neck,
    /// Her trunk, her legs and all worn on them.
    Trunk,
    /// An arm and its sleeve: hanging from the shoulder.
    Arm,
}

/// `bindFigurePitch`.
pub(crate) fn bind(role: &str, head: bool) -> Kind {
    if head {
        return Kind::Head;
    }
    match role {
        "handwear" => Kind::Arm,
        "neck" | "neckwear" => Kind::Neck,
        "hair" | "front-hair" | "back-hair" | "earwear" | "headwear" => Kind::Head,
        _ => Kind::Trunk,
    }
}

/// Where the lean puts a point: `p' = scale · p + (x, y)` (`FigureCarry`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Carry {
    pub(crate) scale: f64,
    pub(crate) x: f64,
    pub(crate) y: f64,
}

impl Carry {
    const IDENTITY: Carry = Carry { scale: 1.0, x: 0.0, y: 0.0 };

    pub(crate) fn apply(&self, p: [f64; 2]) -> [f64; 2] {
        [self.scale * p[0] + self.x, self.scale * p[1] + self.y]
    }

    fn mix(&mut self, to: &Carry, share: f64) {
        self.scale += (to.scale - self.scale) * share;
        self.x += (to.x - self.x) * share;
        self.y += (to.y - self.y) * share;
    }
}

/// How far a point is moved in her own plane (`moved`), and of its way forward what her legs
/// under it gave it (`stood`).
#[derive(Debug, Clone, Copy, PartialEq)]
struct Travel {
    up: f64,
    forward: f64,
    stood: f64,
}

/// A rigid motion in the plane she leans in: (height above her hips, depth toward her front).
#[derive(Debug, Clone, Copy, PartialEq)]
struct Sagittal {
    hh: f64,
    hd: f64,
    dh: f64,
    dd: f64,
    h: f64,
    d: f64,
}

impl Sagittal {
    const IDENTITY: Sagittal = Sagittal { hh: 1.0, hd: 0.0, dh: 0.0, dd: 1.0, h: 0.0, d: 0.0 };
}

/// Her measures for leaning, in canvas pixels (`FigurePitchRest`).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Rest {
    pub(crate) center_x: f64,
    pub(crate) hips_y: f64,
    pub(crate) waist_y: f64,
    pub(crate) neck_bottom: f64,
    pub(crate) chest_y: f64,
    /// Where her head rides: her skull's foot, level with her eyes.
    pub(crate) head_y: f64,
    /// Where her chin ends: what her head grows about.
    pub(crate) chin_y: f64,
    pub(crate) shoulder_y: f64,
    /// Her ankles: her legs lean from here, below it her feet stand still.
    pub(crate) ankle_y: f64,
    /// The share of the lean her legs lean the other way (`LEG_COUNTER` standing, none floating).
    pub(crate) counter: f64,
    pub(crate) torso: TorsoProfile,
    pub(crate) focal: f64,
    pub(crate) eye_x: f64,
    pub(crate) eye_y: f64,
}

/// Her figure's own measures for `Rest::of`.
pub(crate) struct Measures<'a> {
    pub(crate) hips: [f64; 2],
    pub(crate) waist_y: f64,
    pub(crate) neck_base: [f64; 2],
    pub(crate) ground_y: f64,
    pub(crate) ankles: [f64; 2],
    pub(crate) face: (f64, f64, f64),
    pub(crate) eyes: &'a [f64],
    pub(crate) shoulders: &'a [f64],
    pub(crate) chest_y: f64,
    pub(crate) standing: bool,
}

impl Rest {
    /// `figurePitchRest`: `face` is `(y0, y1, cy)`; `eyes` her irises' heights that were found,
    /// `shoulders` her shoulder joints'.
    pub(crate) fn of(m: Measures, torso: TorsoProfile) -> Rest {
        let trunk = (m.hips[1] - m.neck_base[1]).max(1.0);
        let eyes: Vec<f64> = m.eyes.iter().copied().filter(|y| y.is_finite()).collect();
        let eye_y = if eyes.is_empty() { m.face.2 } else { eyes.iter().sum::<f64>() / eyes.len() as f64 };
        let found: Vec<f64> = m.shoulders.iter().copied().filter(|y| y.is_finite()).collect();
        let shoulder_y = if found.is_empty() {
            m.neck_base[1] + trunk * 0.12
        } else {
            (found.iter().sum::<f64>() / found.len() as f64).min(m.neck_base[1] + trunk * 0.3).max(m.neck_base[1])
        };
        Rest {
            center_x: m.neck_base[0],
            hips_y: m.hips[1],
            waist_y: m.waist_y,
            neck_bottom: m.neck_base[1],
            chest_y: m.chest_y.min(m.waist_y).max(shoulder_y + 1.0),
            head_y: eye_y,
            chin_y: m.face.1,
            shoulder_y,
            ankle_y: ((m.ankles[0] + m.ankles[1]) / 2.0).min(m.ground_y).max(m.hips[1] + 1.0),
            counter: if m.standing { LEG_COUNTER } else { 0.0 },
            torso,
            focal: trunk * CAMERA_DISTANCE,
            eye_x: m.neck_base[0],
            eye_y: m.waist_y,
        }
    }
}

/// `across`: how far below the joint at `at` a point at `y` is, blended over `band` either side.
fn across(y: f64, at: f64, band: f64) -> f64 {
    smooth((y - (at - band)) / (2.0 * band).max(1e-6))
}

/// A damped spring (`{ value, velocity }`).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Spring {
    value: f64,
    velocity: f64,
}

impl Spring {
    /// `chase`: one step toward `goal`.
    fn chase(&mut self, goal: f64, (frequency, damping): (f64, f64), h: f64) {
        let omega = std::f64::consts::TAU * frequency;
        self.velocity += (-omega * omega * (self.value - goal) - 2.0 * damping * omega * self.velocity) * h;
        self.value += self.velocity * h;
    }
}

/// This frame's lean of a standing figure (`FigurePitch`).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Pitch {
    pub(crate) rest: Rest,
    /// The lean in radians, toward you.
    pub(crate) angle: f64,
    head: Carry,
    /// What hangs from her shoulders, at her shoulders.
    hung: Carry,
    /// The same where her arms have got to, coming after her chest: what her hands take.
    late: Carry,
    abdomen: Sagittal,
    chest: Sagittal,
    late_chest: Sagittal,
    hip_lean: Spring,
    chest_lean: Spring,
    arm_lean: Spring,
    give: Spring,
    dip: f64,
    loose: bool,
    asked: f64,
    asked_share: f64,
    head_forward: f64,
    hip_at: f64,
    chest_at: f64,
    arms_at: f64,
    yaw_sine: f64,
    yaw_cosine: f64,
    chin: [f64; 2],
    shoulders: [f64; 2],
    /// How far her legs' counter-lean has moved her hips (`up`, `forward`).
    hips: [f64; 2],
    hung_seen: f64,
    late_seen: f64,
}

impl Pitch {
    pub(crate) fn new(rest: Rest) -> Pitch {
        let (i, s) = (Carry::IDENTITY, Sagittal::IDENTITY);
        Pitch {
            rest,
            angle: 0.0,
            head: i,
            hung: i,
            late: i,
            abdomen: s,
            chest: s,
            late_chest: s,
            hip_lean: Spring::default(),
            chest_lean: Spring::default(),
            arm_lean: Spring::default(),
            give: Spring::default(),
            dip: 0.0,
            loose: false,
            asked: 0.0,
            asked_share: 0.0,
            head_forward: 0.0,
            hip_at: 0.0,
            chest_at: 0.0,
            arms_at: 0.0,
            yaw_sine: 0.0,
            yaw_cosine: 1.0,
            chin: [0.0; 2],
            shoulders: [0.0; 2],
            hips: [0.0; 2],
            hung_seen: 1.0,
            late_seen: 1.0,
        }
    }

    pub(crate) fn active(&self) -> bool {
        self.angle != 0.0 || self.hip_at != 0.0 || self.chest_at != 0.0 || self.arms_at != 0.0 || self.dip != 0.0
    }

    /// Where her hips, chest and arms have got to in the lean she is posed for, and how far her
    /// knees give.
    #[cfg(test)]
    pub(crate) fn taken(&self) -> [f64; 4] {
        [self.hip_at, self.chest_at, self.arms_at, self.dip]
    }

    /// `thrown`: a lean taken in turn is under way or held: what hangs free on her is thrown by it.
    pub(crate) fn thrown(&self) -> bool {
        self.asked != 0.0 || self.hip_lean.value != 0.0 || self.chest_lean.value != 0.0 || self.arm_lean.value != 0.0 || self.give.value != 0.0
    }

    /// `hipsAcross`: how far across the picture such a lean has her hips (what a skirt trails).
    pub(crate) fn hips_across(&self) -> f64 {
        if self.asked == 0.0 { 0.0 } else { (self.rest.ankle_y - self.rest.hips_y) * (-self.asked * self.rest.counter).sin() * self.yaw_sine }
    }

    /// `hipsDown`: how far such a lean has her hips down (what a skirt's hem is left up over).
    pub(crate) fn hips_down(&self) -> f64 {
        if self.asked == 0.0 && self.dip == 0.0 {
            return 0.0;
        }
        (self.rest.ankle_y - self.rest.hips_y) * (1.0 - (self.asked * self.rest.counter).cos()) + self.dip
    }

    /// What hangs from her shoulders shows at this scale (`hung.scale`): her arms come nearer
    /// or further with them.
    pub(crate) fn hung_scale(&self) -> f64 {
        self.hung.scale
    }

    /// `headAhead`: how far toward you such a lean has her head (what an earring swings behind).
    pub(crate) fn head_ahead(&self) -> f64 {
        self.head_forward * self.asked_share
    }

    /// `follow`: lets her trunk, chest and arms come after the lean last asked, once each step of
    /// her physics; not `dynamic`, they are held where it is asked. `turning`: how fast her hips
    /// come round in a directed turn, which her knees give under too.
    pub(crate) fn follow(&mut self, dt: f64, dynamic: bool, turning: f64) {
        if !dynamic || dt.is_nan() || dt <= 0.0 || !self.loose {
            for spring in [&mut self.hip_lean, &mut self.chest_lean, &mut self.arm_lean] {
                *spring = Spring { value: self.asked, velocity: 0.0 };
            }
            self.give = Spring::default();
            self.loose = dynamic && dt > 0.0;
            return;
        }
        let steps = ((dt / FOLLOW_STEP - 1e-9).ceil() as usize).max(1);
        let h = dt / steps as f64;
        // (A floating figure has no weight on her legs to give under.)
        let deepest = if self.rest.counter > 0.0 { (self.rest.ankle_y - self.rest.hips_y) * KNEE_GIVE } else { 0.0 };
        for _ in 0..steps {
            self.hip_lean.chase(self.asked, HIP_FOLLOW, h);
            self.chest_lean.chase(self.hip_lean.value, CHEST_FOLLOW, h);
            self.arm_lean.chase(self.chest_lean.value, ARM_FOLLOW, h);
            let goal = deepest * (self.hip_lean.velocity.abs() / KNEE_GIVE_SPEED + TURN_GIVE * turning.abs() / TURN_GIVE_SPEED).min(1.0);
            self.give.chase(goal, KNEE_FOLLOW, h);
        }
        let resting = |s: &Spring| s.value.abs() < FOLLOW_REST && s.velocity.abs() < FOLLOW_REST;
        if self.asked == 0.0 && resting(&self.hip_lean) && resting(&self.chest_lean) && resting(&self.arm_lean) && resting(&self.give) {
            for spring in [&mut self.hip_lean, &mut self.chest_lean, &mut self.arm_lean, &mut self.give] {
                *spring = Spring::default();
            }
        }
    }

    /// `step`: poses the lean, `angle` toward you, her turned by the torso's yaw, her head riding
    /// her chest bone where her sway has it. `own`: of that angle, her body's own answer to a nod,
    /// taken by her whole trunk as it is.
    pub(crate) fn step(&mut self, angle: f64, yaw_sine: f64, yaw_cosine: f64, chest: &Bone, own: f64) {
        let angle = if angle.is_finite() { angle } else { 0.0 };
        let own = if own.is_finite() { own } else { 0.0 };
        let hip_at = if self.loose { self.hip_lean.value + own } else { angle };
        let chest_at = if self.loose { self.chest_lean.value + own } else { angle };
        let arms_at = if self.loose { self.arm_lean.value + own } else { angle };
        let dip = if self.loose { self.give.value.max(0.0) } else { 0.0 };
        if angle == 0.0 && hip_at == 0.0 && chest_at == 0.0 && arms_at == 0.0 && dip == 0.0 && !self.active() {
            return;
        }
        self.angle = angle;
        self.dip = dip;
        // (By their sizes, not as a quotient of the lean: that jumped as a nod took the chest
        // through upright.)
        let taken = (chest_at - own).abs();
        self.asked_share = if taken > 0.0 { taken / (taken + own.abs()) } else { 0.0 };
        self.asked = if (angle - own).abs() < FOLLOW_REST { 0.0 } else { angle - own };
        (self.hip_at, self.chest_at, self.arms_at) = (hip_at, chest_at, arms_at);
        (self.yaw_sine, self.yaw_cosine) = (yaw_sine, yaw_cosine);
        let rest = self.rest.clone();
        // Her legs take the lean as it is asked; her trunk turns at her hips, her chest on about
        // her waist, by what each has got to.
        let counter = -angle * rest.counter;
        let leg = rest.ankle_y - rest.hips_y;
        self.hips = [-leg * (1.0 - counter.cos()) - dip, leg * counter.sin()];
        let (s, c) = (hip_at * HIP_SHARE).sin_cos();
        self.abdomen = Sagittal { hh: c, hd: -s, dh: s, dd: c, h: 0.0, d: 0.0 };
        self.chest = self.turn_chest(chest_at - chest_at * HIP_SHARE);
        self.late_chest = self.turn_chest(arms_at - arms_at * HIP_SHARE);
        // Her head, upright on her skull's foot, which her chest carries: it goes where that goes
        // and, nearer, grows about her chin, where it sits on her neck.
        let head = self.on_chest(rest.hips_y - rest.head_y, 0.0, &self.chest);
        self.head_forward = head.forward;
        self.head = self.carry_of(&head, rest.head_y);
        self.chin = chest.apply([rest.center_x, rest.chin_y]);
        let grown = self.grown(self.head.scale, &head, HEAD_NEARNESS);
        let at = [self.head.scale * self.chin[0] + self.head.x, self.head.scale * self.chin[1] + self.head.y];
        self.head.x = at[0] + (self.head.x - at[0]) * grown;
        self.head.y = at[1] + (self.head.y - at[1]) * grown;
        self.head.scale *= grown;
        let middle = self.on_trunk(rest.shoulder_y, self.front(rest.center_x, rest.shoulder_y));
        let middle = self.carry_of(&middle, rest.eye_y);
        // (Where her sway has it, like her head's own point.)
        let drawn = chest.apply([rest.center_x, rest.shoulder_y]);
        self.shoulders = [middle.scale * drawn[0] + middle.x, middle.scale * drawn[1] + middle.y];
        let shoulder_depth = self.front(rest.center_x, rest.chest_y) * SHOULDER_DEPTH;
        let travel = self.on_chest(rest.hips_y - rest.shoulder_y, shoulder_depth, &self.chest);
        let hung = self.carry_of(&travel, rest.eye_y);
        self.hung_seen = hung.scale;
        self.hung = self.grow(hung, &travel);
        let travel = self.on_chest(rest.hips_y - rest.shoulder_y, shoulder_depth, &self.late_chest);
        let late = self.carry_of(&travel, rest.eye_y);
        self.late_seen = late.scale;
        self.late = self.grow(late, &travel);
    }

    /// `turnChest`: her chest turned on about her waist by `waist`, then going with her abdomen.
    fn turn_chest(&self, waist: f64) -> Sagittal {
        let a = self.abdomen;
        let (s, c) = waist.sin_cos();
        let at = self.rest.hips_y - self.rest.waist_y;
        let (th, td) = (at * (1.0 - c), -s * at);
        Sagittal {
            hh: a.hh * c + a.hd * s,
            hd: -a.hh * s + a.hd * c,
            dh: a.dh * c + a.dd * s,
            dd: -a.dh * s + a.dd * c,
            h: a.hh * th + a.hd * td,
            d: a.dh * th + a.dd * td,
        }
    }

    /// `front`: her trunk's front at a rest point, how far it stands out from her spine.
    fn front(&self, x: f64, y: f64) -> f64 {
        let torso = &self.rest.torso;
        let across = (x - torso.center_x) / torso.radius_x.max(1.0);
        (1.0 - (across * across).min(1.0)).max(0.0).sqrt() * torso.radius_z * FRONT_DEPTH * crate::torso::front_depth(torso, y, self.rest.neck_bottom, self.rest.chest_y)
    }

    /// `onChest`: how far her chest (`k`: as it is, or as her arms have it) moves a point on it at
    /// height `h` over her hips and depth `d`.
    fn on_chest(&self, h: f64, d: f64, k: &Sagittal) -> Travel {
        Travel { up: k.hh * h + k.hd * d + k.h - h + self.hips[0], forward: k.dh * h + k.dd * d + k.d - d + self.hips[1], stood: self.hips[1] }
    }

    /// `onTrunk`: how far a point drawn at height `y`, `d` out from her spine, is moved: by her
    /// trunk's bones over her hips and by her legs under it (none below her ankles).
    fn on_trunk(&self, y: f64, d: f64) -> Travel {
        let rest = &self.rest;
        let h = rest.hips_y - y;
        let legs = ((rest.ankle_y - y) / (rest.ankle_y - rest.hips_y)).clamp(0.0, 1.0);
        let below_waist = across(y, rest.waist_y, ((rest.waist_y - rest.neck_bottom) * JOINT_BLEND).max(1.0));
        let below_hips = across(y, rest.hips_y, ((rest.hips_y - rest.waist_y) * JOINT_BLEND).max(1.0));
        let on_chest = 1.0 - below_waist;
        let on_abdomen = below_waist * (1.0 - below_hips);
        let (k, a) = (self.chest, self.abdomen);
        let stood = self.hips[1] * legs;
        Travel {
            up: on_chest * (k.hh * h + k.hd * d + k.h - h) + on_abdomen * (a.hh * h + a.hd * d - h) + self.hips[0] * legs,
            forward: on_chest * (k.dh * h + k.dd * d + k.d - d) + on_abdomen * (a.dh * h + a.dd * d - d) + stood,
            stood,
        }
    }

    /// `grown`: how much more than the camera's `scale` a part gone forward grows to show its
    /// lean `times` over: its lean out over her legs (`stood`, from the same point's travel).
    fn grown(&self, scale: f64, travel: &Travel, times: f64) -> f64 {
        let rest = &self.rest;
        let out = rest.focal / (rest.focal * 0.25).max(rest.focal - (travel.forward - travel.stood) * self.yaw_cosine);
        (scale + (times - 1.0) * (out - 1.0)) / scale
    }

    /// `onFront`: where her trunk's bones and the camera put her front at a rest point, grown; and
    /// how far it travelled.
    fn on_front(&self, x: f64, y: f64) -> (Carry, Travel) {
        let travel = self.on_trunk(y, self.front(x, y));
        (self.grow(self.carry_of(&travel, self.rest.eye_y), &travel), travel)
    }

    /// `grow`: a carry of her trunk, grown about the carried middle of her shoulder line.
    fn grow(&self, mut out: Carry, travel: &Travel) -> Carry {
        let grown = self.grown(out.scale, travel, TRUNK_NEARNESS);
        out.x = out.x * grown + self.shoulders[0] * (1.0 - grown);
        out.y = out.y * grown + self.shoulders[1] * (1.0 - grown);
        out.scale *= grown;
        out
    }

    /// `carryOf`: a point moved so in her own plane, as the camera, level with `eye_y`, sees it.
    fn carry_of(&self, travel: &Travel, eye_y: f64) -> Carry {
        let rest = &self.rest;
        let scale = rest.focal / (rest.focal * 0.25).max(rest.focal - travel.forward * self.yaw_cosine);
        Carry { scale, x: rest.eye_x * (1.0 - scale) + travel.forward * self.yaw_sine * scale, y: eye_y * (1.0 - scale) - travel.up * scale }
    }

    /// `carryAt`: where the lean puts what was drawn at (`x`, `y`) of a layer bound as `kind`.
    pub(crate) fn carry_at(&self, kind: Kind, x: f64, y: f64) -> Carry {
        if kind == Kind::Head {
            return self.head;
        }
        let (mut out, travel) = self.on_front(x, y);
        let rest = &self.rest;
        match kind {
            Kind::Neck => {
                // Under her chin her neck is her head's; at its foot her chest's. How far her chin
                // comes down on that foot, against how short her neck may be pressed.
                let (foot, _) = self.on_front(x, rest.neck_bottom);
                let pressed = (self.head.scale * rest.chin_y + self.head.y) - rest.chin_y - ((foot.scale * rest.neck_bottom + foot.y) - rest.neck_bottom);
                let most = (1.0 - NECK_SHORTEST) * (rest.neck_bottom - rest.chin_y).max(1.0);
                let share = if pressed > most { most / pressed } else { 1.0 };
                out.mix(&self.head, share * smooth((rest.neck_bottom - y) / (rest.neck_bottom - rest.chin_y).max(1.0)));
            }
            Kind::Arm => {
                // It drops and grows with its shoulder but stays beside her trunk at every height,
                // and down its length comes after its shoulder: her hand is last into a lean.
                let after = smooth((y - rest.chest_y) / (rest.hips_y - rest.chest_y).max(1.0));
                let seen = self.hung_seen + (self.late_seen - self.hung_seen) * after;
                let scale = self.hung.scale + (self.late.scale - self.hung.scale) * after;
                let grown = scale / seen;
                let hung = Carry {
                    scale,
                    y: self.hung.y + (self.late.y - self.hung.y) * after,
                    x: (rest.eye_x * (1.0 - seen) + travel.forward * self.yaw_sine * seen) * grown + self.shoulders[0] * (1.0 - grown),
                };
                out.mix(&hung, smooth((y - rest.shoulder_y) / (rest.chest_y - rest.shoulder_y).max(1.0)));
            }
            _ => {}
        }
        out
    }

    /// `headTravel`: a point of her head as carried, put back where it would be had her head
    /// moved as far and not grown (only travel throws her hair), then on by `HAIR_THROW` for a
    /// lean taken in turn.
    pub(crate) fn head_travel(&self, p: [f64; 2]) -> [f64; 2] {
        let Carry { scale, x, y } = self.head;
        let mut p = p;
        if scale != 1.0 {
            let grown = (scale - 1.0) / scale;
            p[0] -= grown * (p[0] - x - scale * self.chin[0]);
            p[1] -= grown * (p[1] - y - scale * self.chin[1]);
        }
        let more = (HAIR_THROW - 1.0) * self.asked_share;
        if more > 0.0 {
            p[0] += more * (scale * self.chin[0] + x - self.chin[0]);
            p[1] += more * (scale * self.chin[1] + y - self.chin[1]);
        }
        p
    }

    /// `carryPoint`: moves a point done with everything else, drawn at `rest`.
    pub(crate) fn carry_point(&self, p: [f64; 2], kind: Kind, rest: [f64; 2]) -> [f64; 2] {
        self.carry_at(kind, rest[0], rest[1]).apply(p)
    }
}

/// `HIPS_FOLLOW`, `ARMS_FOLLOW`, `HEM_FOLLOW`: a directed turn's springs, each after what carries it.
const HIPS_TURN: (f64, f64) = (2.0, 0.5);
const ARMS_TURN: (f64, f64) = (1.35, 0.36);
const HEM_TURN: (f64, f64) = (1.45, 0.3);
/// `HEM_BELOW`: a skirt's hem is this share of her legs' length below her hips.
const HEM_BELOW: f64 = 0.3;

/// Her directed turn as her hips, arms and hem come after her chest (`FigureTurn`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Turn {
    chest_y: f64,
    hips_y: f64,
    leg_span: f64,
    hips: Spring,
    arms: Spring,
    hem: Spring,
    asked: f64,
    loose: bool,
    hips_lag: f64,
    arms_lag: f64,
    hem_lag: f64,
}

impl Turn {
    pub(crate) fn new(chest_y: f64, hips_y: f64, leg_span: f64) -> Turn {
        Turn { chest_y, hips_y, leg_span, hips: Spring::default(), arms: Spring::default(), hem: Spring::default(), asked: 0.0, loose: false, hips_lag: 0.0, arms_lag: 0.0, hem_lag: 0.0 }
    }

    pub(crate) fn active(&self) -> bool {
        self.hips_lag != 0.0 || self.arms_lag != 0.0 || self.hem_lag != 0.0
    }

    /// `hipsSpeed`: how fast her hips come round; her knees give under them.
    pub(crate) fn hips_speed(&self) -> f64 {
        if self.loose { self.hips.velocity } else { 0.0 }
    }

    /// Poses it for a directed turn of `asked` radians (her chest's, which leads).
    pub(crate) fn step(&mut self, asked: f64) {
        self.asked = if asked.is_finite() && asked.abs() >= FOLLOW_REST { asked } else { 0.0 };
        let lag = |s: &Spring| if self.loose { s.value - self.asked } else { 0.0 };
        (self.hips_lag, self.arms_lag, self.hem_lag) = (lag(&self.hips), lag(&self.arms), lag(&self.hem));
    }

    /// `follow`: lets her hips, arms and hem come after the turn last asked.
    pub(crate) fn follow(&mut self, dt: f64, dynamic: bool) {
        if !dynamic || dt.is_nan() || dt <= 0.0 || !self.loose {
            for spring in [&mut self.hips, &mut self.arms, &mut self.hem] {
                *spring = Spring { value: self.asked, velocity: 0.0 };
            }
            self.loose = dynamic && dt > 0.0;
            return;
        }
        let steps = ((dt / FOLLOW_STEP - 1e-9).ceil() as usize).max(1);
        let h = dt / steps as f64;
        for _ in 0..steps {
            self.hips.chase(self.asked, HIPS_TURN, h);
            self.arms.chase(self.asked, ARMS_TURN, h);
            self.hem.chase(self.hips.value, HEM_TURN, h);
        }
        let asked = self.asked;
        if [self.hips, self.arms, self.hem].iter().all(|s| (s.value - asked).abs() < FOLLOW_REST && s.velocity.abs() < FOLLOW_REST) {
            for spring in [&mut self.hips, &mut self.arms, &mut self.hem] {
                *spring = Spring { value: asked, velocity: 0.0 };
            }
        }
    }

    /// `trunkLag`: how far behind her chest's turn a point of her trunk at `rest_y` is.
    pub(crate) fn trunk_lag(&self, rest_y: f64) -> f64 {
        if rest_y <= self.chest_y {
            return 0.0;
        }
        if rest_y <= self.hips_y {
            return self.hips_lag * smooth((rest_y - self.chest_y) / (self.hips_y - self.chest_y).max(1.0));
        }
        self.hips_lag + (self.hem_lag - self.hips_lag) * smooth((rest_y - self.hips_y) / (self.leg_span * HEM_BELOW).max(1.0))
    }

    /// `legLag`: a leg or a shoe stands under her hips.
    pub(crate) fn leg_lag(&self) -> f64 {
        self.hips_lag
    }

    /// `armLag`: none at her shoulder, her arms' by her hand, hanging by her hips.
    pub(crate) fn arm_lag(&self, rest_y: f64, shoulder_y: f64) -> f64 {
        self.arms_lag * smooth((rest_y - shoulder_y) / (self.hips_y - shoulder_y).max(1.0))
    }
}

/// A turn's rotation (`{active, yawSine, yawCosine}`, `Anime25DTorsoShellRotation`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Rotation {
    pub(crate) active: bool,
    pub(crate) sine: f64,
    pub(crate) cosine: f64,
}

impl Rotation {
    /// Her torso's turn of `yaw` radians: none this small.
    pub(crate) fn of(yaw: f64) -> Rotation {
        let (sine, cosine) = yaw.sin_cos();
        Rotation { active: yaw.abs() > 1e-7, sine, cosine }
    }

    /// `laggedTurn`: `lag` radians further round, to the second order.
    pub(crate) fn lagged(&self, lag: f64) -> Rotation {
        let (sine, cosine) = (lag - lag * lag * lag / 6.0, 1.0 - lag * lag / 2.0);
        Rotation { active: true, sine: self.sine * cosine + self.cosine * sine, cosine: self.cosine * cosine - self.sine * sine }
    }

    /// Lagged when there is a lag, else as it is.
    pub(crate) fn behind(&self, lag: f64) -> Rotation {
        if lag == 0.0 { *self } else { self.lagged(lag) }
    }
}
