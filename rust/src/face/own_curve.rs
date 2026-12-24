//! A line of her own face as a frame runs along it (`ownCurve.ts`).

use crate::own_face::OwnCurve;

/// Steps a line is run along at (`CURVE_STEPS`): more than any own layer's mesh has columns.
pub(crate) const STEPS: usize = 48;
/// Past its end a line goes on at this share of the slope it ends with.
const RUN_ON: f64 = 0.6;

/// A line as this frame has it: `y` at `STEPS` even steps from `x0` to `x1`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Line {
    pub(crate) x0: f64,
    pub(crate) x1: f64,
    pub(crate) y: [f64; STEPS + 1],
}

impl Line {
    pub(crate) const NONE: Line = Line { x0: 0.0, x1: 1.0, y: [0.0; STEPS + 1] };

    /// A package's line, read between `x0` and `x1` (`lineOf`).
    pub(crate) fn between(curve: &OwnCurve, x0: f64, x1: f64) -> Line {
        Line::of_samples(&curve.y, curve.x0, curve.x1, x0, x1)
    }

    pub(crate) fn of(curve: &OwnCurve) -> Line {
        Line::between(curve, curve.x0, curve.x1)
    }

    /// `samples` at even steps from `from` to `to`, read between `x0` and `x1`.
    pub(crate) fn of_samples(samples: &[f64], from: f64, to: f64, x0: f64, x1: f64) -> Line {
        let width = to - from;
        Line { x0, x1, y: std::array::from_fn(|i| line_at(samples, (x0 + (x1 - x0) * i as f64 / STEPS as f64 - from) / width)) }
    }
}

/// `samples` at `t` (0 at the first, 1 at the last), straight between them and straight on past the ends.
pub(crate) fn line_at(samples: &[f64], t: f64) -> f64 {
    let last = samples.len() - 1;
    let at = t * last as f64;
    if at.is_nan() {
        return f64::NAN;
    }
    if at <= 0.0 {
        return samples[0] + (samples[1] - samples[0]) * at * RUN_ON;
    }
    if at >= last as f64 {
        return samples[last] + (samples[last] - samples[last - 1]) * (at - last as f64) * RUN_ON;
    }
    let i = at.floor() as usize;
    samples[i] + (samples[i + 1] - samples[i]) * (at - i as f64)
}

/// The slope of a line `width` wide, at `t`.
pub(crate) fn slope_at(samples: &[f64], width: f64, t: f64) -> f64 {
    let step = 1.5 / (samples.len() - 1) as f64;
    let from = clamp(t - step, 0.0, 1.0 - 2.0 * step);
    (line_at(samples, from + 2.0 * step) - line_at(samples, from)) / (2.0 * step) / width.max(1.0)
}

/// How much taller a stroke along slope `from` is drawn along slope `to`, to be as thick there.
pub(crate) fn stroke_scale(from: f64, to: f64) -> f64 {
    clamp(((1.0 + to * to) / (1.0 + from * from)).sqrt(), 0.6, 1.7)
}

/// (`Math.max(least, Math.min(most, value))`: `least` where the two cross.)
pub(crate) fn clamp(value: f64, least: f64, most: f64) -> f64 {
    value.min(most).max(least)
}

pub(crate) fn mix(from: f64, to: f64, share: f64) -> f64 {
    from + (to - from) * share
}
