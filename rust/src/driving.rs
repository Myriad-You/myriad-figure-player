//! What moves her (driving.ts, basicDriving.ts, driverComposition.ts): the stage draws a driver, `current`, which a
//! driving writes once per substep and answers the few questions her body, face and stickers ask besides. The basic
//! driving is the one with no performance: `current` eases toward what is asked (`target`), with her idle sway, her own
//! blinks, her crying mouth, her silly face's hold on her mouth and, while `followPointer` is on, her look following the
//! pointer. Her closed-eye drawings and her irises, which the TypeScript driving steps too, are stepped by the stage
//! from `working` and the driver it draws (`current` with a host's blink, her inertia and her body's answer to a raised
//! hand laid over it, none of which moves her eyes): the same inputs, so the same motion.

use crate::blink::{GazeBlink, Idle};
use crate::driver::{Driver, Key};
use crate::envelope::Profile;
use crate::face::Stickers;
use crate::package::{Playback, Side};
use crate::response::{PoseResponse, respond};

/// The driver's switches (`docs/driver.json`'s `switches`): what the stage reads of them, and what a driving plays.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Switches {
    /// The stage's breath (off, her head and body ease to mid-breath and hold).
    pub breathing: bool,
    /// The breath lifts her upper body as well (as `talking` and `singing` do).
    pub torso_breath: bool,
    /// A breeze stirs her hair springs (with `physics`).
    pub hair_wind: bool,
    /// Her hair, chest, cloth and accessory physics.
    pub physics: bool,
    /// The basic driving's slow idle sway; standing, her weight shifting from leg to leg.
    pub idle_sway: bool,
    /// The basic driving's own blinks.
    pub auto_blink: bool,
    /// The basic driving's look following the pointer (`BasicDriving::set_pointer`).
    pub follow_pointer: bool,
    /// She is thinking: not read by the stage.
    pub thinking: bool,
    pub singing: bool,
    pub talking: bool,
}

impl Default for Switches {
    /// Each at its rest in `docs/driver.json` (`IDENTITY_DRIVER`).
    fn default() -> Switches {
        Switches {
            breathing: true,
            torso_breath: true,
            hair_wind: true,
            physics: true,
            idle_sway: true,
            auto_blink: true,
            follow_pointer: false,
            thinking: false,
            singing: false,
            talking: true,
        }
    }
}

impl Switches {
    /// Where the basic driving starts (`BASIC_DRIVER`): at rest, but not talking, since nothing in it talks (a
    /// `talking` left on would keep the breath lifting her body after `torso_breath` is turned off).
    pub const BASIC: Switches = Switches {
        breathing: true,
        torso_breath: true,
        hair_wind: true,
        physics: true,
        idle_sway: true,
        auto_blink: true,
        follow_pointer: false,
        thinking: false,
        singing: false,
        talking: false,
    };

    /// Every switch's name in `docs/driver.json`, in its order.
    pub const NAMES: [&'static str; 10] =
        ["breathing", "torsoBreath", "hairWind", "physics", "idleSway", "autoBlink", "followPointer", "thinking", "singing", "talking"];

    /// A switch by its `docs/driver.json` name (or its version 1 name; `idle` names `torsoBreath`, which
    /// `BasicDriving::set_switch` sets `hairWind` with, as pose.ts reads a version 1 pose).
    pub fn named(&mut self, name: &str) -> Option<&mut bool> {
        Some(match name {
            "breathing" => &mut self.breathing,
            "torsoBreath" | "idle" => &mut self.torso_breath,
            "hairWind" => &mut self.hair_wind,
            "physics" | "phys" => &mut self.physics,
            "idleSway" | "rand" => &mut self.idle_sway,
            "autoBlink" | "blink" => &mut self.auto_blink,
            "followPointer" | "mouse" => &mut self.follow_pointer,
            "thinking" => &mut self.thinking,
            "singing" => &mut self.singing,
            "talking" | "talk" => &mut self.talking,
            _ => return None,
        })
    }

    /// A switch's value by its name.
    pub fn get(&self, name: &str) -> Option<bool> {
        let mut copy = *self;
        copy.named(name).map(|on| *on)
    }

    /// Her breath lifts her upper body (the stage's `breathing` for the frame): `torso_breath`, `talking` or `singing`.
    pub fn lifts(&self) -> bool {
        self.torso_breath || self.talking || self.singing
    }
}

/// One tick as it ended (`Anime25DFrameSample`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrameSample {
    /// The tick came late (more than 50 ms after the last).
    pub dropped: bool,
    /// What it cost the CPU, in milliseconds, when it was timed.
    pub cpu_ms: Option<f64>,
}

/// What of her body the stage measured can be moved (`Anime25DBoundBody`).
#[derive(Debug, Clone, PartialEq)]
pub struct BoundBody {
    /// Her torso turns as a volume (its shell is on).
    pub torso_volume: bool,
    /// The sides of the picture whose arm swings as a modelled mesh.
    pub arms: Vec<Side>,
}

/// What drives the stage (`Anime25DDriving`). `Measured` is what it measures of a package before it is bound.
pub trait Driving {
    type Measured;

    /// One substep: writes `current` for `time` (seconds since the stage began), `dt` after the last.
    fn step(&mut self, dt: f64, time: f64);

    /// The driver the stage draws (before her head and body's weight, which the stage lays over a copy of it).
    fn current(&self) -> &Driver;

    /// `current`'s switches, which the stage reads.
    fn switches(&self) -> &Switches;

    /// What `current` was aimed at this substep: her closed-eye drawings follow it, and whether a sticker face has her
    /// eyes is read of it.
    fn working(&self) -> &Driver;

    /// How far the driving directs a body control (`torsoTurn`, `bodyLift`, `bodyPitch`, `armRaiseL`/`R`,
    /// `armSwingL`/`R`), 0 to 1: her body's own motion of it gives way by as much.
    fn directed_body_weight(&self, _control: Key) -> f32 {
        0.0
    }

    /// Opens her jaw a little wider than `mouthOpen` asks, 0 to 1 (a tenth wider at 1).
    fn jaw_boost(&self) -> f32 {
        0.0
    }

    /// This substep's motion of her sticker faces' drawings; none draws them as authored, still.
    fn sticker_faces(&self) -> Option<&Stickers> {
        None
    }

    /// How far her sticker faces' head pulses bob her head now (canvas pixels at face scale 1): their pulses times
    /// the share of them that moves her head (`stickerFaceHeadShare`).
    fn sticker_head_offset(&self) -> f32 {
        0.0
    }

    /// How much of her silly face's own mouth is drawn, 0 to 1.
    fn sticker_mouth_share(&self) -> f32 {
        1.0
    }

    /// How strongly the thinking sticker shows, 0 to 1; read every substep.
    fn spinner_level(&self) -> f32 {
        0.0
    }

    /// Her frame was made: each tick.
    fn drawn(&mut self) {}

    /// A tick ended (each late one, and each one timed).
    fn frame(&mut self, _sample: FrameSample) {}

    /// Measures a package; changes nothing live.
    fn measure(&self, playback: &Playback) -> Self::Measured;

    /// Takes a package measured with `measure`, with the limits her motion envelope puts on the pose.
    fn bind(&mut self, measured: Self::Measured, envelope: &Profile);

    /// What the driving can move of a package once the stage has measured it; changes nothing live.
    fn measure_capabilities(&self, _playback: &Playback, _body: &BoundBody) -> Vec<String> {
        Vec::new()
    }

    /// Takes what `measure_capabilities` gave.
    fn bind_capabilities(&mut self, _capabilities: &[String]) {}
}

/// What the basic driving measures of a package (`Anime25DBasicFigure`): whether she stands, and how much her head
/// rides a turn of her torso.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BasicFigure {
    pub standing: bool,
    pub head_rides_body: f64,
}

impl BasicFigure {
    /// `measureAnime25DBasicFigure`.
    pub fn measure(playback: &Playback) -> BasicFigure {
        BasicFigure { standing: playback.anchors.ground_y.is_some(), head_rides_body: crate::stage::head_rides_body(playback) }
    }
}

/// How fast the pointer takes her head and eyes, and lets them go (per second).
const POINTER_ATTACK: f64 = 16.0;
const POINTER_RELEASE: f64 = 5.5;
/// How much of her idle sway comes through while the pointer leads her head.
const POINTER_SWAY_SHARE: f64 = 0.1;
/// How fast the sway's share rises and falls (per second), then the spring that eases it (Hz).
const SWAY_ATTACK: f64 = 18.0;
const SWAY_RELEASE: f64 = 6.2;
const SWAY_GATE_ATTACK_HZ: f64 = 8.0;
const SWAY_GATE_RELEASE_HZ: f64 = 4.5;
/// A sticker face or a special eye above this shuts out the blink.
const STICKER_EYES: f64 = 0.03;

/// The driver with no performance (`Anime25DBasicDriving`): `current` eases toward `target`, with her idle sway, her
/// own blinks and, while `follow_pointer` is on, her look following the pointer. The switches `idle_sway`,
/// `auto_blink` and `follow_pointer` turn those; the stage reads the rest of them. Speech, song, directed poses,
/// behaviours, the thinking sticker and the sticker faces' own motion are not here. `random` (0 to 1) decides her
/// blinks: the same draws, the same blinks.
pub struct BasicDriving {
    target: Driver,
    target_switches: Switches,
    current: Driver,
    switches: Switches,
    working: Driver,
    random: Box<dyn FnMut() -> f64 + Send>,
    /// Where the pointer is, −1…1 across and down the canvas, and whether it is over it.
    pointer: [f64; 2],
    pointer_inside: bool,
    pointer_authority: f64,
    /// The sway's share and its eased weight (none before the first step), and the weight's speed.
    sway_share: f64,
    sway_weight: f64,
    sway_velocity: f64,
    response: PoseResponse,
    gaze_blink: GazeBlink,
    blink: Idle,
    /// Her lids as the response left them, before the blink is laid over them.
    unblinked: [f32; 2],
    figure: BasicFigure,
    envelope: Profile,
}

impl std::fmt::Debug for BasicDriving {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BasicDriving").field("target", &self.target).field("current", &self.current).finish_non_exhaustive()
    }
}

impl BasicDriving {
    /// Her driving, her blinks decided by `random` (each call a chance, 0 to 1).
    pub fn new(random: impl FnMut() -> f64 + Send + 'static) -> BasicDriving {
        BasicDriving {
            target: Driver::default(),
            target_switches: Switches::BASIC,
            current: Driver::default(),
            switches: Switches::BASIC,
            working: Driver::default(),
            random: Box::new(random),
            pointer: [0.0; 2],
            pointer_inside: false,
            pointer_authority: 0.0,
            sway_share: f64::NAN,
            sway_weight: f64::NAN,
            sway_velocity: 0.0,
            response: PoseResponse::default(),
            gaze_blink: GazeBlink::default(),
            blink: Idle::new(1),
            unblinked: [1.0; 2],
            figure: BasicFigure { standing: false, head_rides_body: 0.0 },
            envelope: Profile::OPEN,
        }
    }

    /// Her driving, her chances drawn from `seed` (every one 0.5 under `steady_chance`).
    pub fn seeded(seed: u64) -> BasicDriving {
        let mut state = seed | 1;
        BasicDriving::new(move || {
            if crate::steady() {
                return 0.5;
            }
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            (state >> 11) as f64 / (1u64 << 53) as f64
        })
    }

    /// What it measured of the package it was bound to.
    pub fn figure(&self) -> BasicFigure {
        self.figure
    }

    /// What `current` eases toward.
    pub fn target(&self) -> &Driver {
        &self.target
    }

    /// The switches asked for.
    pub fn target_switches(&self) -> &Switches {
        &self.target_switches
    }

    /// Sets a number of `target`, clamped to its range; a value that is not finite is dropped (`sanitizeDriverPatch`).
    pub fn set_key(&mut self, key: Key, value: f32) {
        if value.is_finite() {
            let (min, max) = key.range();
            self.target[key] = value.clamp(min, max);
        }
    }

    /// Sets a number by its `docs/driver.json` name (or its version 1 name). False for a name it has none for or a
    /// value that is not finite.
    pub fn set(&mut self, name: &str, value: f32) -> bool {
        match crate::frame::key_named(name) {
            Some(key) if value.is_finite() => {
                self.set_key(key, value);
                true
            }
            _ => false,
        }
    }

    /// Sets a switch by its `docs/driver.json` name (or its version 1 name). False for a name it has none for.
    pub fn set_switch(&mut self, name: &str, on: bool) -> bool {
        if name == "idle" {
            // A version 1 driver's `idle` was her breath and the breeze in her hair both (pose.ts `completeDriver`).
            self.target_switches.hair_wind = on;
        }
        self.target_switches.named(name).map(|switch| *switch = on).is_some()
    }

    /// Every number of `target` back to its rest; the switches stay as set.
    pub fn rest(&mut self) {
        self.target = Driver::default();
    }

    /// Where the pointer is, −1…1 across and down the canvas, and whether it is over it at all (`setPointer`).
    /// Followed only while `follow_pointer` is on; once it leaves, her look eases back to `target`.
    pub fn set_pointer(&mut self, x: f64, y: f64, inside: bool) {
        self.pointer_inside = inside;
        if inside {
            self.pointer = [if x.is_finite() { x } else { 0.0 }, if y.is_finite() { y } else { 0.0 }];
        }
    }

    /// Blinks now (`time`: the stage's clock), then goes on blinking at her own pace.
    pub fn blink_now(&mut self, time: f64) {
        let draw = (self.random)();
        self.blink.blink_now_drawing(time, &self.target, draw);
    }

    /// Lays her idle sway over the head and body, at `wanted` of its strength once its share has eased there
    /// (`addIdleSway`); standing, she sways at her idle share and shifts her weight from leg to leg.
    fn add_idle_sway(&mut self, dt: f64, time: f64, wanted: f64) {
        let step = if dt.is_finite() { dt.clamp(0.0, 0.05) } else { 0.0 };
        if self.sway_share.is_nan() {
            self.sway_share = wanted;
            self.sway_weight = wanted;
        } else {
            let rate = if wanted > self.sway_share { SWAY_ATTACK } else { SWAY_RELEASE };
            self.sway_share += (wanted - self.sway_share) * (1.0 - (-rate * step).exp());
            self.step_sway_weight(step);
        }
        let weight = self.sway_weight.clamp(0.0, 1.0);
        if weight <= 0.0 {
            return;
        }
        let time = if time.is_finite() { time } else { 0.0 };
        let mut yaw = 0.13 * (time * 0.42).sin() + 0.05 * (time * 1.13).sin();
        let pitch = 0.08 * (time * 0.31 + 1.7).sin();
        let mut roll = 0.1 * (time * 0.23 + 0.5).sin();
        let mut lean = 0.16 * (time * 0.19 + 2.1).sin();
        if self.figure.standing {
            let shift = crate::figure::weight_shift(time) * crate::figure::IDLE_SHARE;
            lean = lean * crate::figure::IDLE_SHARE + shift;
            roll += shift * crate::figure::HEAD_ROLL;
        }
        yaw *= weight;
        let w = &mut self.working;
        for (key, offset) in [(Key::angleX, yaw), (Key::angleY, pitch * weight), (Key::angleZ, roll * weight), (Key::body, lean * weight)] {
            w[key] = mix(w[key] as f64, mix(0.0, offset, -1.0, 1.0, 0.0), -1.0, 1.0, 0.0) as f32;
        }
    }

    /// A critically damped spring from the sway's weight toward its share, quicker rising than falling.
    fn step_sway_weight(&mut self, dt: f64) {
        if dt <= 0.0 {
            return;
        }
        let (target, value) = (self.sway_share, self.sway_weight);
        let frequency = if target > value { SWAY_GATE_ATTACK_HZ } else { SWAY_GATE_RELEASE_HZ };
        let omega = std::f64::consts::PI * 2.0 * frequency;
        let displacement = value - target;
        let coefficient = self.sway_velocity + omega * displacement;
        let decay = (-omega * dt).exp();
        let next = target + (displacement + coefficient * dt) * decay;
        self.sway_velocity = if !(0.0..=1.0).contains(&next) { 0.0 } else { (self.sway_velocity - omega * coefficient * dt) * decay };
        self.sway_weight = next.clamp(0.0, 1.0);
    }
}

impl Driving for BasicDriving {
    type Measured = BasicFigure;

    fn step(&mut self, dt: f64, time: f64) {
        let following = self.target_switches.follow_pointer;
        let inside = following && self.pointer_inside;
        let wanted = if inside { 1.0 } else { 0.0 };
        let rate = if wanted > self.pointer_authority { POINTER_ATTACK } else { POINTER_RELEASE };
        self.pointer_authority += (wanted - self.pointer_authority) * (1.0 - (-rate * dt).exp());
        // `prepareAnime25DWorkingTarget`: the pointer's pull on her head and eyes, by its authority.
        self.working = self.target.clone();
        let pointer = self.pointer;
        let amount = if self.pointer_authority.is_finite() { self.pointer_authority.clamp(0.0, 1.0) } else { 0.0 };
        if following && amount > 0.0 {
            let w = &mut self.working;
            for (key, tracked) in [(Key::angleX, pointer[0] * 0.9), (Key::angleY, -pointer[1] * 0.7), (Key::eyeX, pointer[0] * 1.2), (Key::eyeY, -pointer[1] * 0.8)] {
                let bounded = tracked.clamp(-1.0, 1.0);
                let base = w[key] as f64;
                w[key] = (if amount >= 1.0 { bounded } else { base + (bounded - base) * amount }) as f32;
            }
        }
        let stickers = sticker_targets(&self.working);
        let sway = if self.target_switches.idle_sway { if inside { POINTER_SWAY_SHARE } else { 1.0 } } else { 0.0 };
        self.add_idle_sway(dt, time, sway);
        cry_mouth(&mut self.working, self.current[Key::eyeCry] as f64, time, dt);
        let silly = smooth_unit(stickers[3]) * self.sticker_mouth_share() as f64;
        sticker_mouth(&mut self.working, silly);
        compose(&mut self.working, self.figure.head_rides_body, &self.envelope);

        // The response eases the eyes as they would be without the blink; the blink is laid over what it gives.
        self.current[Key::eyeOpenL] = self.unblinked[0];
        self.current[Key::eyeOpenR] = self.unblinked[1];
        respond(&mut self.response, &mut self.current, &self.working, dt, 1.0);
        self.switches = self.target_switches;
        self.unblinked = [self.current[Key::eyeOpenL], self.current[Key::eyeOpenR]];

        let suppressed = stickers[2] > STICKER_EYES || stickers[3] > STICKER_EYES;
        let blinking = self.blink.blinking();
        let looked_far = self.gaze_blink.step_drawing(&self.current, dt, blinking, &mut self.random);
        if looked_far && self.switches.auto_blink && !suppressed && !blinking {
            self.blink_now(time);
        }
        let auto = self.switches.auto_blink;
        self.blink.step_drawing(&mut self.current, time, dt, auto, suppressed, &mut self.random);
    }

    fn current(&self) -> &Driver {
        &self.current
    }

    fn switches(&self) -> &Switches {
        &self.switches
    }

    fn working(&self) -> &Driver {
        &self.working
    }

    fn measure(&self, playback: &Playback) -> BasicFigure {
        BasicFigure::measure(playback)
    }

    fn bind(&mut self, measured: BasicFigure, envelope: &Profile) {
        self.figure = measured;
        self.envelope = *envelope;
    }
}

/// The last of what the driving composes before it is followed: her head turned with her torso by `head_rides_body` of
/// its turn, then everything kept within her motion envelope (what each key cannot take passed on to others).
pub(crate) fn compose(working: &mut Driver, head_rides_body: f64, envelope: &Profile) {
    working[Key::angleX] += working[Key::torsoTurn] * head_rides_body as f32;
    envelope.project(working);
}

/// Her sticker faces as `working` asks for them, held back by her special eyes (dizzy, squeezed shut, crying), which
/// they cannot be drawn over (`resolveAnime25DStickerTargets`): anger, speechless, maniac, silly, lovestruck.
fn sticker_targets(working: &Driver) -> [f64; 5] {
    let unit = |k: Key| {
        let v = working[k];
        if v.is_finite() { (v as f64).clamp(0.0, 1.0) } else { 0.0 }
    };
    let blocker = 1.0 - unit(Key::eyeDizzy).max(unit(Key::eyeSqueeze)).max(unit(Key::eyeCry));
    [Key::anger, Key::speechless, Key::maniac, Key::silly, Key::lovestruck].map(|k| unit(k) * blocker)
}

/// Her crying mouth over `working` (`applyAnime25DCryMouth`): how far she cries a step on from `current_cry`, her mouth
/// quivering open by it (`sampleCryMouthMotion`).
fn cry_mouth(working: &mut Driver, current_cry: f64, time: f64, dt: f64) {
    let aimed = working[Key::eyeCry] as f64;
    let rate = if aimed > current_cry { 6.0 } else { 4.5 };
    let amount = (current_cry + (aimed - current_cry) * (1.0 - (-rate * dt).exp())).clamp(0.0, 1.0);
    let [jaw, form, cy, scale] = if amount <= 0.001 {
        [0.0; 4]
    } else {
        let sob = 0.5 + 0.5 * (time * 2.55 + 0.35).sin();
        let tremble = (time * 4.4 + 0.3).sin();
        let uneven = (time * 2.15 + 1.1).sin();
        [
            amount * (0.415 + sob * 0.055 + tremble * 0.018),
            amount * (-0.58 + (time * 3.2 + 0.8).sin() * 0.022),
            amount * (uneven * 0.012 + (time * 5.9 + 1.6).sin() * 0.004),
            amount * (0.1 + sob * 0.025),
        ]
    };
    working[Key::mouthOpen] = (working[Key::mouthOpen] as f64).max(jaw) as f32;
    working[Key::mouthForm] = mix(working[Key::mouthForm] as f64, form, -1.0, 1.0, 0.0) as f32;
    working[Key::mouthCY] = mix(working[Key::mouthCY] as f64, cy, -1.0, 1.0, 0.0) as f32;
    working[Key::mouthScale] = mix(working[Key::mouthScale] as f64, scale, 0.5, 1.5, 1.0) as f32;
}

/// Hands `ownership` (0 to 1) of her mouth to her silly face (`applyAnime25DStickerMouthShare`): her mouth's numbers
/// keep the rest.
fn sticker_mouth(working: &mut Driver, ownership: f64) {
    if ownership <= 0.0 {
        return;
    }
    let retained = 1.0 - ownership;
    for key in [Key::mouthOpen, Key::mouthWide, Key::mouthRound, Key::mouthNarrow, Key::mouthSeal] {
        working[key] = (working[key] as f64 * retained) as f32;
    }
}

/// `smoothAnime25DUnit`.
fn smooth_unit(value: f64) -> f64 {
    let b = value.clamp(0.0, 1.0);
    b * b * (3.0 - 2.0 * b)
}

/// `mixBoundedExpressionChannel`, in f64: back toward neutral freely, then linearly to 80% of the way to the bound,
/// then ever more softly.
fn mix(base: f64, offset: f64, min: f64, max: f64, neutral: f64) -> f64 {
    let finite = |v: f64| if v.is_finite() { v } else { 0.0 };
    let base = finite(base).clamp(min, max);
    let offset = finite(offset);
    if offset == 0.0 {
        return base;
    }
    let direction = if offset > 0.0 { 1.0 } else { -1.0 };
    let boundary = if direction > 0.0 { max } else { min };
    let span = (boundary - neutral).abs();
    if span <= 0.0 {
        return base;
    }
    let (mut result, mut remaining) = (base, offset.abs());
    let to_neutral = direction * (neutral - result);
    if to_neutral > 0.0 {
        let inward = remaining.min(to_neutral);
        result += direction * inward;
        remaining -= inward;
    }
    if remaining <= 0.0 {
        return result.clamp(min, max);
    }
    let soft_start = neutral + direction * span * 0.8;
    let to_soft = direction * (soft_start - result);
    if to_soft > 0.0 {
        let linear = remaining.min(to_soft);
        result += direction * linear;
        remaining -= linear;
    }
    if remaining <= 0.0 {
        return result.clamp(min, max);
    }
    let headroom = (direction * (boundary - result)).max(0.0);
    if headroom <= 0.0 {
        return result.clamp(min, max);
    }
    (result + direction * (remaining * headroom) / (remaining + headroom)).clamp(min, max)
}
