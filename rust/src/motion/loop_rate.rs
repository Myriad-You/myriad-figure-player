//! What moves by itself made to come round whole in a loop a recording asks for (`src/motion/loopRate.ts`).

use std::f64::consts::TAU;

/// The rate nearest `rate` that comes round a whole number of times, once at least, in `loop_seconds`; `rate` itself
/// without a loop (0). `turn` is what one time round is in the rate's own units: 1 for Hz, 2π for radians a second.
pub(crate) fn loop_rate(rate: f64, loop_seconds: f64, turn: f64) -> f64 {
    let looped = ((rate * loop_seconds) / turn).round().max(1.0) * turn / loop_seconds;
    // (A loop too short or too long for its numbers is none.)
    if loop_seconds > 0.0 && looped.is_finite() { looped } else { rate }
}

/// What a host asks for as a loop, in seconds; 0 for none, and for anything that is no length of time.
pub(crate) fn loop_length(seconds: Option<f64>) -> f64 {
    seconds.filter(|s| s.is_finite() && *s > 0.0).unwrap_or(0.0)
}

/// The idle air her hair and what swings on her hang in.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Air {
    /// Whether it stirs (the driver's `hairWind`).
    pub wind: bool,
    /// The loop it comes round in, seconds; 0 for none.
    pub loop_seconds: f64,
}

impl Air {
    /// The air at `time` for what stands `phase` along it: two slow swings that never repeat together, but in a loop.
    pub(crate) fn at(self, time: f64, phase: f64) -> f64 {
        1.8 * (time * loop_rate(0.8, self.loop_seconds, TAU) + phase).sin() + (time * loop_rate(1.9, self.loop_seconds, TAU) + phase * 2.3).sin()
    }
}
