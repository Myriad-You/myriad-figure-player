//! Her blinks (driverComposition.ts, gazeBlink.ts): on their own clock, and as a long look sets off.

use crate::driver::{Driver, Key};

/// Blinks on its own clock (driverComposition.ts `stepAnime25DBlink`): most blinks near three seconds
/// apart, now and then a quick one, sometimes a long stare (`blink_interval`), and 18% of the time a
/// second one just after the first. One lid trails the other by up to 0.01 s; lids already low blink
/// slower and less often, eyes held wide less often still.
#[derive(Debug, Clone)]
pub struct Idle {
    seed: u64,
    next_blink: f64,
    /// Seconds into the blink under way; below 0, none.
    active: f64,
    /// This blink's: how far the right lid trails the left (negative, the left trails) and how
    /// much slower than a waking blink it runs. Set as each blink starts.
    lag: Option<f64>,
    pace: Option<f64>,
}

impl Idle {
    /// Her first blink 1.8 s in, as the web's (`{ activeSeconds: -1, nextAtSeconds: 1.8 }`).
    pub fn new(seed: u64) -> Idle {
        let mut idle = Idle { seed: seed | 1, next_blink: 1.8, active: -1.0, lag: None, pace: None };
        // The first draw from a small seed is near nought: let it go.
        idle.random();
        idle
    }

    /// Her next chance, 0 to 1, from her seed (0.5 every time under `steady_chance`).
    pub fn random(&mut self) -> f32 {
        draw(&mut self.seed)
    }

    /// Advances the blink by `elapsed` to `t` seconds and closes `target`'s lids by it. Apply it to
    /// the eyes as shown, after any smoothing: smoothed, a quarter-second blink never shuts. While
    /// `suppressed` (a sticker face has her eyes) she does not blink, nor for 1.8 seconds after;
    /// while not `enabled` no blink starts. A blink under way is finished either way.
    pub fn step(&mut self, target: &mut Driver, t: f64, elapsed: f64, enabled: bool, suppressed: bool) {
        let mut seed = self.seed;
        self.step_drawing(target, t, elapsed, enabled, suppressed, &mut || draw(&mut seed) as f64);
        self.seed = seed;
    }

    /// `step`, its chances drawn from `random` (0 to 1) in place of her seed.
    pub fn step_drawing(&mut self, target: &mut Driver, t: f64, elapsed: f64, enabled: bool, suppressed: bool, random: &mut dyn FnMut() -> f64) {
        if suppressed || !enabled {
            if suppressed {
                self.next_blink = t + 1.8;
            }
            if self.active < 0.0 {
                return;
            }
        } else {
            if self.active < 0.0 && t > self.next_blink {
                self.active = 0.0;
                self.next_blink = t + blink_interval(random(), target);
                if random() < 0.18 {
                    let pace = 1.0 + DROWSY_SLOWER * drowsiness(target);
                    self.next_blink = t + BLINK * pace + DOUBLE_GAP;
                }
            }
            if self.active < 0.0 {
                return;
            }
        }
        if self.active == 0.0 || self.pace.is_none() || self.lag.is_none() {
            // Which lid trails, and by how much, from the moment: no draw of its own, so the rest
            // of the motion's chances stay as they were.
            let phase = (((t * 7.31) % 1.0) + 1.0) % 1.0;
            self.lag = Some(LAG * (phase * 2.0 - 1.0));
            self.pace = Some(1.0 + DROWSY_SLOWER * drowsiness(target));
        }
        self.active += elapsed;
        let (s, pace, lag) = (self.active, self.pace.unwrap_or(1.0), self.lag.unwrap_or(0.0));
        let open_l = blink_open(s - (-lag).max(0.0), pace);
        let open_r = blink_open(s - lag.max(0.0), pace);
        if s >= BLINK * pace + lag.abs() {
            self.active = -1.0;
        }
        target[Key::eyeOpenL] = target[Key::eyeOpenL].min(open_l as f32);
        target[Key::eyeOpenR] = target[Key::eyeOpenR].min(open_r as f32);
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

    /// Blinks now, taking in the next `step`'s frame, and on her own clock again after
    /// (basicDriving.ts `blinkNow`); `target` is the lids as asked, before any blink.
    pub fn blink_now(&mut self, t: f64, target: &Driver) {
        let draw = self.random() as f64;
        self.blink_now_drawing(t, target, draw);
    }

    /// `blink_now`, its chance `draw` (0 to 1) given in place of her seed's.
    pub fn blink_now_drawing(&mut self, t: f64, target: &Driver, draw: f64) {
        self.active = 0.0;
        self.next_blink = t + blink_interval(draw, target);
    }

    pub fn blinking(&self) -> bool {
        self.active >= 0.0
    }
}

/// The next of a seed's chances, 0 to 1 (0.5 every time under `steady_chance`).
fn draw(seed: &mut u64) -> f32 {
    if crate::steady() {
        return 0.5;
    }
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    (*seed >> 40) as f32 / (1u64 << 24) as f32
}

/// Seconds to the next blink from one draw (driverComposition.ts `blinkInterval`): most near three
/// seconds apart, now and then a quick one, sometimes a long stare, as people do (rather than
/// evenly spread), drawn out further when drowsy or staring.
pub fn blink_interval(draw: f64, target: &Driver) -> f64 {
    let d = if draw.is_finite() { draw.clamp(0.0, 1.0) } else { 0.5 };
    let spread = (2.8 * ((d + 0.02) / (1.02 - d)).powf(0.3)).clamp(1.2, 8.0);
    spread * (1.0 + DROWSY_RARER * drowsiness(target) + STARING_RARER * staring(target))
}

/// How drowsy the eyes look: lids held well down, before any blink (a narrowed, sceptical look
/// is not drowsy).
fn drowsiness(target: &Driver) -> f64 {
    smooth_unit((0.7 - target[Key::eyeOpenL].max(target[Key::eyeOpenR]) as f64) / 0.4)
}

fn staring(target: &Driver) -> f64 {
    smooth_unit(target[Key::eyeWide] as f64)
}

fn smooth_unit(value: f64) -> f64 {
    let b = if value.is_finite() { value.clamp(0.0, 1.0) } else { 0.0 };
    b * b * (3.0 - 2.0 * b)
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
const GAZE_CHANCE: f64 = 0.75;
const GAZE_MOVING: f64 = 0.6;
const GAZE_ARRIVED: f64 = 0.25;
const GAZE_REST: f64 = 0.9;

impl GazeBlink {
    /// Whether this look should start a blink now; `random` is drawn only once a long look is decided.
    pub fn step(&mut self, d: &Driver, dt: f64, blinking: bool, random: impl FnOnce() -> f32) -> bool {
        self.step_drawing(d, dt, blinking, || random() as f64)
    }

    /// `step`, its chance drawn from `random` as a double (as the TypeScript driving draws it).
    pub fn step_drawing(&mut self, d: &Driver, dt: f64, blinking: bool, random: impl FnOnce() -> f64) -> bool {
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

/// A blink as a person makes it: the lid drops fast, gathering speed (0.07 s), stays shut a moment
/// (0.04 s) and lifts a little slower, quick at first (0.16 s); `pace` times as long when drowsy.
const CLOSE: f64 = 0.07;
const SHUT: f64 = 0.04;
const OPEN: f64 = 0.16;
const BLINK: f64 = CLOSE + SHUT + OPEN;
/// A double blink leaves the eye open this long between the two.
const DOUBLE_GAP: f64 = 0.12;
/// The two lids of one blink part by at most this: less than a frame, even at 30 fps.
const LAG: f64 = 0.01;
/// A drowsy blink runs up to this much slower, and comes this much less often; eyes held wide
/// come this much less often.
const DROWSY_SLOWER: f64 = 0.8;
const DROWSY_RARER: f64 = 0.5;
const STARING_RARER: f64 = 0.6;

/// How open a lid is `s` seconds into a blink run `pace` times slower than a waking one.
fn blink_open(s: f64, pace: f64) -> f64 {
    let (close, shut, open) = (CLOSE * pace, SHUT * pace, OPEN * pace);
    if s <= 0.0 {
        1.0
    } else if s < close {
        let t = s / close;
        1.0 - t * t
    } else if s < close + shut {
        0.0
    } else if s < close + shut + open {
        let t = (s - close - shut) / open;
        1.0 - (1.0 - t) * (1.0 - t)
    } else {
        1.0
    }
}
