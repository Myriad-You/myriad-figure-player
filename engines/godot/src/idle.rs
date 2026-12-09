//! A figure's idle when nothing else moves her: she blinks now and then and sways a little; her breath is the core's
//! own (`FigureCore::set_switch`). Plain numbers by `docs/driver.json` names, no engine's types, so any engine's plugin
//! can play it over what its host sets.

/// Seconds between blinks, from the end of one to the start of the next: anywhere in this span.
const BLINK_GAP: (f64, f64) = (2.2, 5.6);
/// A blink's closing, held shut and opening, in seconds.
const BLINK: (f64, f64, f64) = (0.07, 0.04, 0.11);
/// Now and then a second blink follows at once.
const DOUBLE_BLINK: f64 = 0.18;

/// Her sway: each number's amplitude and its two periods in seconds (two sines, so it never quite repeats).
const SWAY: [(&str, f32, f64, f64); 4] =
    [("headYaw", 0.035, 7.3, 11.9), ("headPitch", 0.025, 5.9, 9.7), ("headRoll", 0.03, 6.7, 13.1), ("bodyLean", 0.02, 8.9, 15.7)];

/// Her idle, stepped by the seconds that pass.
#[derive(Debug, Clone)]
pub struct Idle {
    pub blink: bool,
    pub sway: bool,
    t: f64,
    seed: u32,
    /// When the next blink starts.
    next_blink: f64,
    /// Where her sway's waves start, from her seed: two figures do not sway together.
    phase: f64,
}

impl Idle {
    pub fn new(seed: u32) -> Idle {
        let mut idle = Idle { blink: true, sway: true, t: 0.0, seed: seed | 1, next_blink: 0.0, phase: 0.0 };
        idle.next_blink = 1.2 + idle.random() * 2.0;
        idle.phase = idle.random() * 20.0;
        idle
    }

    /// 0 to 1, from her own seed (xorshift): the same seed blinks the same.
    fn random(&mut self) -> f64 {
        let mut x = self.seed;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.seed = x;
        f64::from(x) / f64::from(u32::MAX)
    }

    /// Moves her idle on by `dt` seconds.
    pub fn step(&mut self, dt: f64) {
        if !dt.is_finite() || dt <= 0.0 {
            return;
        }
        self.t += dt;
        let length = BLINK.0 + BLINK.1 + BLINK.2;
        // A long jump (a paused game, a script's huge step) starts the gaps afresh rather than counting them all out.
        if self.t - self.next_blink > 60.0 {
            self.next_blink = self.t + BLINK_GAP.0;
        }
        while self.t > self.next_blink + length {
            let gap = if self.random() < DOUBLE_BLINK { 0.12 } else { BLINK_GAP.0 + self.random() * (BLINK_GAP.1 - BLINK_GAP.0) };
            self.next_blink += length + gap;
        }
    }

    /// How open her eyes are let be, 0 shut to 1: her lids (`lidL`, `lidR`) are multiplied by it.
    pub fn openness(&self) -> f32 {
        if !self.blink {
            return 1.0;
        }
        let s = self.t - self.next_blink;
        let (close, hold, open) = BLINK;
        let shut = if s < 0.0 || s > close + hold + open {
            0.0
        } else if s < close {
            s / close
        } else if s < close + hold {
            1.0
        } else {
            1.0 - (s - close - hold) / open
        };
        let eased = shut * shut * (3.0 - 2.0 * shut);
        (1.0 - eased) as f32
    }

    /// What her sway adds to each number it moves now.
    pub fn sway(&self) -> impl Iterator<Item = (&'static str, f32)> + '_ {
        SWAY.iter().map(move |&(name, amplitude, a, b)| {
            let tau = std::f64::consts::TAU;
            let t = self.t + self.phase;
            let wave = 0.6 * (tau * t / a).sin() + 0.4 * (tau * t / b + 1.3).sin();
            (name, if self.sway { amplitude * wave as f32 } else { 0.0 })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn she_blinks_now_and_then_and_her_eyes_are_open_between() {
        let mut idle = Idle::new(7);
        let (mut shut, mut open, mut blinks, mut was_open) = (0, 0, 0, true);
        for _ in 0..60 * 60 {
            idle.step(1.0 / 60.0);
            let o = idle.openness();
            assert!((0.0..=1.0).contains(&o));
            if o < 0.05 {
                shut += 1;
            }
            if o == 1.0 {
                open += 1;
            }
            if was_open && o < 0.5 {
                blinks += 1;
            }
            was_open = o >= 0.5;
        }
        // About one a few seconds over a minute, and open nearly all the time.
        assert!((10..=30).contains(&blinks), "{blinks} blinks");
        assert!(open > 60 * 55 && shut > 0, "{open} open, {shut} shut");
        idle.blink = false;
        assert_eq!(idle.openness(), 1.0);
    }

    #[test]
    fn her_sway_is_small_and_stops_when_turned_off() {
        let mut idle = Idle::new(1);
        for _ in 0..600 {
            idle.step(0.05);
            for (name, by) in idle.sway() {
                assert!(by.abs() <= 0.04, "{name} {by}");
            }
        }
        idle.sway = false;
        assert!(idle.sway().all(|(_, by)| by == 0.0));
    }

    #[test]
    fn two_figures_sway_apart() {
        let (mut a, mut b) = (Idle::new(11), Idle::new(12));
        a.step(1.0);
        b.step(1.0);
        assert_ne!(a.sway().next(), b.sway().next());
    }

    #[test]
    fn a_huge_step_does_not_hang() {
        let mut idle = Idle::new(5);
        idle.step(1e12);
        assert!(idle.openness() == 1.0);
    }

    #[test]
    fn the_same_seed_blinks_the_same() {
        let (mut a, mut b) = (Idle::new(3), Idle::new(3));
        for _ in 0..1000 {
            a.step(0.016);
            b.step(0.016);
            assert_eq!(a.openness(), b.openness());
        }
    }
}
