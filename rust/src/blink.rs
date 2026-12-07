//! Her blinks (`RigEyeMotion`, `RigGazeBlink`): on their own clock, and as a long look sets off.

use crate::driver::{Driver, Key};

/// Blinks on its own clock (`RigEyeMotion`): another one 1.6–5.4 s after the last, and 18% of
/// the time a second one 0.39 s after the first.
#[derive(Debug, Clone)]
pub struct Idle {
    seed: u64,
    next_blink: f64,
    blink_at: Option<f64>,
}

impl Idle {
    /// Her first blink 1.8 s in, as the Mac's and the web's (`RigBlinkMotion(nextAtSeconds: 1.8)`).
    pub fn new(seed: u64) -> Idle {
        let mut idle = Idle { seed: seed | 1, next_blink: 1.8, blink_at: None };
        // The first draw from a small seed is near nought: let it go.
        idle.random();
        idle
    }

    /// Her next chance, 0 to 1, from her seed (0.5 every time under `steady_chance`).
    pub fn random(&mut self) -> f32 {
        if crate::steady() {
            return 0.5;
        }
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 7;
        self.seed ^= self.seed << 17;
        (self.seed >> 40) as f32 / (1u64 << 24) as f32
    }

    /// How open her eyes are at `t` seconds, 1 open to 0 shut (`RigBlinkMotion`). On her clock she
    /// blinks every 1.6 to 5.4 seconds, now and then twice; not while `suppressed` (a sticker face
    /// has her eyes, her lids are on their way), and not for 1.8 seconds after. A blink under way
    /// is finished. A blink takes in the frame it starts on (`elapsed` since the last), as the
    /// Mac's counts it.
    pub fn eyes(&mut self, t: f64, elapsed: f64, suppressed: bool) -> f32 {
        if suppressed {
            self.next_blink = t + 1.8;
        } else if self.blink_at.is_none() && t > self.next_blink {
            self.blink_at = Some(t - elapsed);
            self.next_blink = t + 1.6 + self.random() as f64 * 3.8;
            if self.random() < 0.18 {
                self.next_blink = t + BLINK + 0.12;
            }
        }
        let Some(start) = self.blink_at else { return 1.0 };
        if t - start < BLINK {
            return blink_open((t - start) as f32);
        }
        self.blink_at = None;
        1.0
    }

    /// Her clock starting at `t`: the first blink no sooner than 1.6 s on (light mode's blinks).
    pub fn starting(seed: u64, t: f64) -> Idle {
        let mut idle = Idle::new(seed);
        idle.next_blink = t + 1.6;
        idle
    }

    /// When her next blink is due, seconds.
    pub fn next_blink(&self) -> f64 {
        self.next_blink
    }

    /// Blinks now, this frame (`elapsed` long) the first of it, and on her own clock again after
    /// (`blinkNow`).
    pub fn blink_now(&mut self, t: f64, elapsed: f64) {
        self.blink_at = Some(t - elapsed);
        self.next_blink = t + 1.6 + self.random() as f64 * 3.8;
    }

    pub fn blinking(&self) -> bool {
        self.blink_at.is_some()
    }
}

/// A look carried a long way, head and eyes together, usually takes a blink as it sets off
/// (`RigGazeBlink`, gazeBlink.ts).
#[derive(Debug, Clone, Default)]
pub struct GazeBlink {
    /// Where the look was last frame; none before the first.
    last: Option<[f64; 2]>,
    moving: bool,
    travelled: f64,
    decided: bool,
    /// Since the last blink began; none before the first.
    since_blink: Option<f64>,
}

/// How far a look goes (head angle units, eyes at half) before it takes a blink, and how often.
const GAZE_TRAVEL: f64 = 0.32;
const GAZE_CHANCE: f32 = 0.75;
const GAZE_MOVING: f64 = 0.6;
const GAZE_ARRIVED: f64 = 0.25;
const GAZE_REST: f64 = 0.9;
/// How often a full stop's pause takes a blink (`pauseBlinkChance`).
pub const PAUSE_BLINK: f32 = 0.6;

impl GazeBlink {
    /// Whether this look should start a blink now; `random` is drawn only once a long look is decided.
    pub fn step(&mut self, d: &Driver, dt: f64, blinking: bool, random: impl FnOnce() -> f32) -> bool {
        let finite = |v: f32| if v.is_finite() { v as f64 } else { 0.0 };
        let at = [finite(d[Key::angleX]) + 0.5 * finite(d[Key::eyeX]), finite(d[Key::angleY]) + 0.5 * finite(d[Key::eyeY])];
        let dt = if dt.is_finite() { dt.max(0.0) } else { 0.0 };
        self.since_blink = if blinking { Some(0.0) } else { self.since_blink.map(|s| s + dt) };
        let moved = self.last.map_or(0.0, |l| (at[0] - l[0]).hypot(at[1] - l[1]));
        self.last = Some(at);
        if dt <= 0.0 {
            return false;
        }
        let speed = moved / dt;
        if !self.moving {
            if speed < GAZE_MOVING {
                return false;
            }
            (self.moving, self.travelled, self.decided) = (true, 0.0, false);
        } else if speed < GAZE_ARRIVED {
            self.moving = false;
            return false;
        }
        self.travelled += moved;
        if self.decided || self.travelled < GAZE_TRAVEL {
            return false;
        }
        self.decided = true;
        self.since_blink.is_none_or(|s| s >= GAZE_REST) && random() < GAZE_CHANCE
    }
}

/// Shut over 0.07 s, held 0.04 s, open again over 0.16 s.
const BLINK: f64 = 0.27;

fn blink_open(s: f32) -> f32 {
    if s < 0.07 {
        1.0 - (s / 0.07).powi(2)
    } else if s < 0.11 {
        0.0
    } else {
        1.0 - (1.0 - ((s - 0.11) / 0.16).min(1.0)).powi(2)
    }
}
