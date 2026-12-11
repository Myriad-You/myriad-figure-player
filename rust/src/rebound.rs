//! Her irises giving as her lids and gaze move (irisRebound.ts): when a lid snaps open or the eyes
//! go wide the iris dips, swells and bounces back a few times, its middle (the pupil) more than its
//! rim; a darting gaze squashes and stretches it a little, keeping its area. Its main highlight, in
//! a layer of its own (`irides-highlight`), rides up as the iris swells, glints larger and smaller,
//! and trails a darting gaze a little.

use crate::driver::{Driver, Key};
use crate::volume::{Jelly, Tuning};

/// A soft, slow body: about three and a half bounces a second, three of them seen before it
/// settles within a second.
const LID: Tuning = Tuning { hz: 3.6, damping: 0.2, gain: 0.12, stretch_limit: 0.06, sway_limit: 0.0 };
/// Eyes going wide is a jolt of its own: the iris swells further than after a blink.
const WIDE: Tuning = Tuning { hz: 3.6, damping: 0.2, gain: 0.32, stretch_limit: 0.08, sway_limit: 0.0 };
const GAZE: Tuning = Tuning { hz: 6.5, damping: 0.26, gain: 0.19, stretch_limit: 0.04, sway_limit: 0.0 };
/// The highlight trails the gaze: a light, quick spring, a pixel or two at most.
const DRIFT: Tuning = Tuning { hz: 5.0, damping: 0.3, gain: 0.3, stretch_limit: 0.02, sway_limit: 0.02 };
/// A wide eye opens further than a plain one; the lid feels that too.
const WIDE_TRAVEL: f64 = 0.3;
/// An iris swells taller than it does wide, as a drop of water does.
const SWELL_ACROSS: f64 = 0.7;
const SWELL_DOWN: f64 = 1.3;
/// It dips before it swells, but only about half as far.
const DIP: f64 = 0.5;
/// The pupil swells this many times as much as the iris around it.
const PUPIL_SWELL: f64 = 2.5;
/// The highlight rises this far (in half the eye's width) for each unit of the iris's swell, and
/// glints this many times larger.
const HIGHLIGHT_RISE: f64 = 1.1;
const HIGHLIGHT_GLINT: f64 = 2.0;
/// Eyes relaxing from wide ease back over about this long (seconds), so only the widening jolts.
const WIDE_RELAX: f64 = 0.4;
/// Below this the wobble is gone to the eye; the iris is reported still.
const REST: f64 = 1e-3;

/// `STICKER_EYES`: a sticker face past this has her eyes, and her irises hold still.
const STICKER_EYES: f64 = 0.03;

/// Whether a sticker face has her eyes (`BasicDriving.step`'s `suppressed`): her sticker faces as aimed at, each
/// blocked by how far her special eyes (dizzy, squeezed, crying) are aimed at (`resolveAnime25DStickerTargets`), or as
/// drawn now; or her special eyes, aimed at (`working`) or drawn (`current`).
pub(crate) fn sticker_eyes(current: &Driver, working: &Driver) -> bool {
    let unit = |v: f32| if v.is_finite() { (v as f64).clamp(0.0, 1.0) } else { 0.0 };
    let special = [Key::eyeCry, Key::eyeDizzy, Key::eyeSqueeze];
    let blocker = 1.0 - special.iter().map(|&k| unit(working[k])).fold(0.0, f64::max);
    let faces = [Key::maniac, Key::silly, Key::lovestruck];
    let aimed = faces.iter().map(|&k| unit(working[k]) * blocker);
    let drawn = faces.iter().chain(&special).map(|&k| current[k] as f64);
    let aimed_special = special.iter().map(|&k| working[k] as f64);
    // (`Math.max`: one that is NaN leaves them NaN, which has no sticker face.)
    aimed.chain(drawn).chain(aimed_special).fold(0.0, crate::arm3d::math::js_max) > STICKER_EYES
}

#[derive(Debug, Clone)]
pub(crate) struct IrisRebound {
    /// How much wider and taller her irises are drawn, 1 at rest.
    pub scale: [f32; 2],
    /// How much more the iris's middle swells than its rim, as a share of the rim's distance.
    pub swell: f32,
    /// The highlight's own move (in half the eye's width, down positive) and scale about its centre.
    pub highlight: [f32; 2],
    pub highlight_scale: f32,
    lid: Jelly,
    wide: Jelly,
    gaze_x: Jelly,
    gaze_y: Jelly,
    drift: Jelly,
    /// How wide the eyes are, as the springs feel it: at once going wide, slowly coming back.
    wide_felt: f64,
}

/// Steps `jelly` toward `anchor`, or holds it there (`dynamic` false), as `JellyVolume.step`.
fn follow(jelly: &mut Jelly, tuning: &Tuning, anchor: [f64; 2], axis: [f64; 2], dt: f64, dynamic: bool) {
    if dynamic {
        jelly.step(tuning, anchor, axis, 1.0, dt, true);
    } else {
        jelly.reset(anchor);
    }
}

impl IrisRebound {
    pub fn new() -> IrisRebound {
        IrisRebound {
            scale: [1.0; 2],
            swell: 0.0,
            highlight: [0.0; 2],
            highlight_scale: 1.0,
            lid: Jelly::default(),
            wide: Jelly::default(),
            gaze_x: Jelly::default(),
            gaze_y: Jelly::default(),
            drift: Jelly::default(),
            wide_felt: 0.0,
        }
    }

    /// Follows how open her eye is drawn now (`eye_open`), how wide (`eye_wide`) and where it looks
    /// (`eye`) over `dt` seconds; `suppressed` holds the iris still under effects that redraw the eye.
    pub fn step(&mut self, dt: f64, eye_open: f32, eye_wide: f32, eye: [f32; 2], suppressed: bool) {
        let wide = if eye_wide.is_finite() { eye_wide as f64 } else { 0.0 };
        let elapsed = dt;
        let dt = if dt.is_finite() { dt.max(0.0) } else { 0.0 };
        self.wide_felt = if suppressed || wide >= self.wide_felt { wide } else { self.wide_felt + (wide - self.wide_felt) * (1.0 - (-dt / WIDE_RELAX).exp()) };
        let [x, y] = eye.map(f64::from);
        let dynamic = !suppressed;
        follow(&mut self.lid, &LID, [0.0, eye_open as f64 + WIDE_TRAVEL * self.wide_felt], [0.0, 1.0], elapsed, dynamic);
        follow(&mut self.wide, &WIDE, [0.0, self.wide_felt], [0.0, 1.0], elapsed, dynamic);
        follow(&mut self.gaze_x, &GAZE, [x, 0.0], [1.0, 0.0], elapsed, dynamic);
        follow(&mut self.gaze_y, &GAZE, [0.0, y], [0.0, 1.0], elapsed, dynamic);
        follow(&mut self.drift, &DRIFT, [x, y], [0.0, 1.0], elapsed, dynamic);
        // The lid and the widening swell it all round; the gaze stretches it one way and narrows it
        // the other, keeping its area.
        let wobble = self.lid.stretch + self.wide.stretch;
        let bulge = if wobble < 0.0 { DIP * wobble } else { wobble };
        let vertical = 1.0 + self.gaze_y.stretch;
        let horizontal = 1.0 + self.gaze_x.stretch;
        let mut sx = (horizontal / vertical) * (1.0 + SWELL_ACROSS * bulge);
        let mut sy = (vertical / horizontal) * (1.0 + SWELL_DOWN * bulge);
        let mut swell = PUPIL_SWELL * bulge;
        // Hung below the gaze, the drift's sideways lean points away from where it went.
        let mut hx = -self.drift.sway;
        let mut hy = self.drift.stretch - HIGHLIGHT_RISE * bulge;
        let mut hs = 1.0 + HIGHLIGHT_GLINT * bulge;
        // The iris and its highlight come to rest each on its own.
        if (sx - 1.0).abs() < REST && (sy - 1.0).abs() < REST && swell.abs() < REST {
            (sx, sy, swell) = (1.0, 1.0, 0.0);
        }
        if hx.abs() < REST && hy.abs() < REST && (hs - 1.0).abs() < REST {
            (hx, hy, hs) = (0.0, 0.0, 1.0);
        }
        self.scale = [sx as f32, sy as f32];
        self.swell = swell as f32;
        self.highlight = [hx as f32, hy as f32];
        self.highlight_scale = hs as f32;
    }

    /// The same, unrounded, for checking against the TypeScript player: `[x, y, swell, highlightX,
    /// highlightY, highlightScale]`.
    #[cfg(test)]
    pub fn frame(&self) -> [f32; 6] {
        [self.scale[0], self.scale[1], self.swell, self.highlight[0], self.highlight[1], self.highlight_scale]
    }
}
