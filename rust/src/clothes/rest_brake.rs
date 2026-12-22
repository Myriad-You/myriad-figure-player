//! What brings a hanging thing to rest once what carries it is still (`restBrake.ts`, docs/format.md §5.10.1).
//!
//! A thing swings as its own spring says for as long as its support moves, and is thrown past as far when the support
//! stops; only on its way back from there, with the support still, is it braked: sprung harder and all but critically
//! damped. Still is told by share: the support moves slower than `STILL` of how fast it did in the last second. All of it
//! is kept in `f64`, as the reference player keeps it.

use crate::glint::js_hypot;

const STILL: f64 = 0.25;
/// How long the support's speed is held over (s), so the ends of a sway, where it stands an instant, are not stops.
const HOLD: f64 = 0.12;
/// How long how fast it was is remembered (s).
const MEMORY: f64 = 1.0;
/// The support's way is told while it goes at least this share of its fastest.
const HEADING: f64 = 0.3;
/// How quickly the brake comes on and goes off (s).
const ON: f64 = 0.06;
const OFF: f64 = 0.04;
/// How long it is held (s).
const LASTS: f64 = 1.2;
/// How many times its spring's rate a braked thing is sprung at, and its damping ratio.
const BRAKED_RATE: f64 = 2.5;
const BRAKED_DAMPING: f64 = 0.9;

/// `RestBrake`.
#[derive(Debug, Clone, Default)]
pub(crate) struct RestBrake {
    /// 0, off; 1, full on.
    amount: f64,
    level: f64,
    fastest: f64,
    /// The support's speed alone, remembered the same.
    swiftest: f64,
    still: bool,
    /// Still this frame, held or not.
    paused: bool,
    braked: f64,
    /// The way the support last went.
    heading: [f64; 2],
    /// Whether it has swung out that way, past where it rests, since the support stopped.
    thrown: bool,
}

impl RestBrake {
    pub fn reset(&mut self) {
        *self = RestBrake::default();
    }

    /// The support this frame: how fast it goes (any two axes the thing swings on), and how fast that changes, as the
    /// speed the thing's own spring would make of it (÷ its ω).
    pub fn carry(&mut self, dt: f64, vx: f64, vy: f64, change: f64) {
        let speed = js_hypot(vx, vy);
        let now = js_hypot(speed, change);
        self.level = now.max(self.level * (-dt / HOLD).exp());
        self.fastest = now.max(self.fastest * (-dt / MEMORY).exp());
        self.swiftest = speed.max(self.swiftest * (-dt / MEMORY).exp());
        if speed > HEADING * self.swiftest {
            self.heading = [vx, vy];
        }
        self.still = self.level < STILL * self.fastest;
        self.paused = now < STILL * self.fastest;
        if !self.still {
            self.braked = 0.0;
        }
        if !self.paused {
            self.thrown = false;
        }
    }

    /// One step of the thing's motion: how far it is from where it rests, and its velocity, on the axes of `carry`.
    pub fn step(&mut self, h: f64, [x, y]: [f64; 2], [vx, vy]: [f64; 2]) {
        let returning = x * vx + y * vy < 0.0;
        if self.paused && !returning && x * self.heading[0] + y * self.heading[1] > 0.0 {
            self.thrown = true;
        }
        let on = self.still && self.braked < LASTS && (self.braked > 0.0 || (self.thrown && returning));
        if on {
            self.braked += h;
        }
        self.amount += (if on { 1.0 } else { 0.0 } - self.amount) * (1.0 - (-h / if on { ON } else { OFF }).exp());
    }

    /// A spring's rate (ω) under the brake.
    pub fn rate(&self, omega: f64) -> f64 {
        omega * (1.0 + (BRAKED_RATE - 1.0) * self.amount)
    }

    /// A damping ratio under the brake: never less than its own.
    pub fn damping(&self, ratio: f64) -> f64 {
        ratio + (BRAKED_DAMPING - ratio).max(0.0) * self.amount
    }
}
