//! Her drawn gesture arms (`armVariantPresenter.ts`, `armVariants.ts`): the site has the image model
//! draw her with one arm changed (waving, a finger up, a hand on her chest, at her chin, each side
//! of the picture), and the import cuts the raised arm out as a layer of its own (`arm-variant`),
//! hidden until she raises it. One gesture per side at a time: another waits for this one to go
//! down. A side whose gesture arms carry a 3D model plays them as that model (`arm3d`); one
//! without is raised in flat, as here; and so are the gestures a modelled side has no model of,
//! once its modelled arm hangs and has left her drawn one in its place (`Arms::make_way`).
//!
//! Raised flat, over `RISE_SECONDS`: the gesture arm is opaque from the first frame and eases up
//! out of `RISE_SHARE` of the drop from its top to the canvas floor; her drawn arm stays under it
//! until halfway, then fades out by the end. Lowering is that played backwards. An arm across her
//! body (`shoulder` lift) stays on its shoulder and lifts most at the hand; a hand raised clear of
//! her body moves whole.

use crate::driver::{Driver, Key};
use crate::package::Playback;

/// `ARM_VARIANT_GESTURES`.
pub const GESTURES: [&str; 4] = ["wave", "point", "chest", "chin"];
/// `ARM_VARIANT_DRIVERS`: the driver that raises each gesture, each side.
const DRIVERS: [[Key; 4]; 2] = [
    [Key::handWaveL, Key::handPointL, Key::handChestL, Key::handChinL],
    [Key::handWaveR, Key::handPointR, Key::handChestR, Key::handChinR],
];
/// `RAISED_AT`: a gesture's driver past this raises it; the strongest one on a side wins.
const RAISED_AT: f64 = 0.5;
/// `ARM_VARIANT_RISE_SECONDS`, `RISE_SHARE`.
pub(crate) const RISE_SECONDS: f64 = 0.3;
const RISE_SHARE: f64 = 0.35;
/// `SHOULDER_REACH`: a `shoulder` lift reaches its full shift this share of the arm's length
/// from the shoulder; `SHOULDER_ROWS`: the shoulder is the top of her drawn arm, over these rows.
const SHOULDER_REACH: f64 = 0.6;
const SHOULDER_ROWS: f64 = 20.0;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Phase {
    Rising,
    Held,
    Lowering,
}

/// One gesture arm, bound (`BoundVariant`).
#[derive(Debug, Clone, PartialEq)]
struct Variant {
    layer: usize,
    gesture: String,
    rise: f64,
    /// Each vertex's share of the shift (a `shoulder` lift), kept as `Float32Array` keeps it; none moves it whole.
    weights: Option<Vec<f32>>,
    /// Held rigid on what it rides (`attachment`): the shift goes into its vertices as they rest, before that carries
    /// them (`lift_rest`); otherwise onto where they are drawn (`apply_lift`).
    carried: bool,
}

/// One side of the picture (`SideState`).
#[derive(Debug, Clone, Default, PartialEq)]
struct Side {
    /// Her drawn arm on this side.
    bases: Vec<usize>,
    /// What it wears that is a layer of its own: it goes as that arm does (`carriedPieces`).
    worn: Vec<usize>,
    variants: Vec<Variant>,
    shown: Option<usize>,
    phase: Option<Phase>,
    since: f64,
    wanted: Option<String>,
}

/// Her gesture arms, both sides.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Gestures {
    sides: [Side; 2],
}

fn ease_out_cubic(x: f64) -> f64 {
    1.0 - (1.0 - x).powi(3)
}

/// The gesture whose driver is strongest past `RAISED_AT` on side `side` (0 left, 1 right),
/// among `gestures`.
pub(crate) fn strongest(d: &Driver, side: usize, gestures: &[&str]) -> Option<String> {
    let mut best = None;
    let mut most = RAISED_AT;
    for g in gestures {
        let Some(at) = GESTURES.iter().position(|it| it == g) else { continue };
        let value = d[DRIVERS[side][at]];
        if value >= most {
            most = value;
            best = Some(g.to_string());
        }
    }
    best
}

/// Whether `layer` is a gesture arm raised flat: on a side with none of its gestures played as a model (`modelled`), or
/// one that side has no model of.
pub(crate) fn raised_flat(layer: &crate::package::Layer, modelled: &[Option<Vec<&str>>; 2]) -> bool {
    let Some(variant) = layer.arm_variant.as_ref().filter(|_| layer.role == "arm-variant") else { return false };
    let Some(side) = ["L", "R"].iter().position(|code| layer.side.as_deref() == Some(*code)) else { return false };
    modelled[side].as_ref().is_none_or(|own| !own.contains(&variant.gesture.as_str()))
}

impl Gestures {
    /// Her gesture arms and her drawn arms, from her package's layers and their meshes' `rest`
    /// vertices (`ranges`), on a canvas `height` tall. `modelled`: the gestures each side plays as a 3D model, if it has
    /// any; `carried` layers are held rigid on what they ride.
    pub fn new(playback: &Playback, ranges: &[Option<std::ops::Range<usize>>], rest: &[[f32; 2]], modelled: &[Option<Vec<&str>>; 2], carried: impl Fn(usize) -> bool) -> Gestures {
        let height = playback.pixel_canvas.height as f64;
        let points = |layer: usize| ranges.get(layer).cloned().flatten().map_or(&[][..], |r| &rest[r]);
        let mut out = Gestures::default();
        let worn = crate::carried::carried_pieces(&playback.layers);
        for (i, code) in ["L", "R"].into_iter().enumerate() {
            let on = |l: &crate::package::Layer| l.side.as_deref() == Some(code);
            let bases: Vec<usize> = playback.layers.iter().enumerate().filter(|(_, l)| l.role == "handwear" && on(l)).map(|(i, _)| i).collect();
            let variants: Vec<Variant> = playback
                .layers
                .iter()
                .enumerate()
                .filter(|(_, l)| on(l) && raised_flat(l, modelled))
                .filter_map(|(layer, l)| {
                    let variant = l.arm_variant.as_ref()?;
                    let own = points(layer);
                    let top = own.iter().map(|p| p[1] as f64).fold(f64::INFINITY, f64::min);
                    let top = if top.is_finite() { top } else { 0.0 };
                    Some(Variant {
                        layer,
                        gesture: variant.gesture.clone(),
                        rise: RISE_SHARE * (height - top).max(0.0),
                        weights: (variant.lift.as_deref() == Some("shoulder")).then(|| lift_weights(own, bases.iter().map(|&b| points(b)))),
                        carried: carried(layer),
                    })
                })
                .collect();
            if modelled[i].is_some() && variants.is_empty() {
                continue;
            }
            out.sides[i] = Side { bases, worn: worn[i].iter().map(|piece| piece.layer).collect(), variants, ..Side::default() };
        }
        out
    }

    /// The gestures each side raises flat.
    #[doc(hidden)]
    pub fn gestures(&self) -> [Vec<&str>; 2] {
        self.sides.each_ref().map(|s| s.variants.iter().map(|v| v.gesture.as_str()).collect())
    }

    /// What each side shows or is raising now; none while down or going down.
    #[doc(hidden)]
    pub fn raised(&self) -> [Option<&str>; 2] {
        self.sides.each_ref().map(|s| match s.phase {
            Some(Phase::Rising | Phase::Held) => s.shown.map(|i| s.variants[i].gesture.as_str()),
            _ => None,
        })
    }

    /// `follow`: raises on each side the gesture whose driver is strongest past `RAISED_AT`, among those it raises flat
    /// and those it plays as a model (`modelled`), or puts it down. What each is asked for, of either.
    pub fn follow(&mut self, d: &Driver, modelled: &[Option<Vec<&str>>; 2]) -> [Option<String>; 2] {
        [0, 1].map(|i| {
            let side = &mut self.sides[i];
            let gestures: Vec<&str> = modelled[i].iter().flatten().copied().chain(side.variants.iter().map(|v| v.gesture.as_str())).collect();
            let best = strongest(d, i, &gestures);
            side.wanted = best.clone().filter(|g| side.variants.iter().any(|v| &v.gesture == g));
            best
        })
    }

    /// Each side: whether a gesture arm is not down, and whether one is asked for (`Arms::make_way`).
    pub(crate) fn calls(&self) -> [(bool, bool); 2] {
        self.sides.each_ref().map(|s| (s.phase.is_some(), s.wanted.is_some()))
    }

    /// Steps each side to `t` (`applyOpacity`'s first step), once it has followed her drivers and before she is
    /// deformed: what it raises is lifted as her layers are carried. `free`: the sides whose gesture arm may be up now
    /// (`Arms::leaves`).
    pub fn step(&mut self, t: f64, free: [bool; 2]) {
        for (side, free) in self.sides.iter_mut().zip(free) {
            if !side.variants.is_empty() {
                side.step(t, free);
            }
        }
    }

    /// `applyOpacity`, once stepped (`step`, which it no longer does itself): writes this frame's opacity into `layers`
    /// (`[opacity, …]` by layer): the gesture arm shown, the others hidden, her drawn arm faded under it. After every
    /// layer's own opacity is written.
    pub fn apply_opacity(&self, t: f64, layers: &mut [[f32; 4]]) {
        for side in &self.sides {
            if side.variants.is_empty() {
                continue;
            }
            let x = side.progress(t);
            for (i, variant) in side.variants.iter().enumerate() {
                if let Some(layer) = layers.get_mut(variant.layer) {
                    layer[0] = if side.shown == Some(i) && side.phase.is_some() { 1.0 } else { 0.0 };
                }
            }
            let base = match side.phase {
                Some(Phase::Rising) if x < 0.5 => 1.0,
                Some(Phase::Rising) => (1.0 - (x - 0.5) / 0.5).max(0.0),
                Some(Phase::Held) => 0.0,
                Some(Phase::Lowering) => (x / 0.5).min(1.0),
                None => 1.0,
            };
            if base < 1.0 {
                for &b in side.bases.iter().chain(&side.worn) {
                    if let Some(layer) = layers.get_mut(b) {
                        layer[0] *= base as f32;
                    }
                }
            }
        }
    }

    /// Whether any gesture arm is held rigid on what it rides, its vertices to be lifted as they rest (`lift_rest`).
    pub fn carries(&self) -> bool {
        self.sides.iter().any(|s| s.variants.iter().any(|v| v.carried))
    }

    /// `writeShift` of each gesture arm held rigid on what it rides: its vertices in `lifted` as they rest (`rest`), the
    /// shown one's moved down by this frame's shift, for what carries it to place (`applyLift` writes its `deformed`,
    /// which its `layerTransform` then carries).
    /// (Its carry then adds what it adds on the CPU, a keyed turn's offsets or a bridge's bend; the web's `writeShift`
    /// overwrites those in `deformed`. A gesture arm is neither.)
    pub fn lift_rest(&self, t: f64, ranges: &[Option<std::ops::Range<usize>>], rest: &[[f32; 2]], lifted: &mut [[f32; 2]]) {
        for side in &self.sides {
            let shift = side.shift(t);
            for (i, variant) in side.variants.iter().enumerate().filter(|(_, v)| v.carried) {
                let Some(range) = ranges.get(variant.layer).cloned().flatten() else { continue };
                let shift = shift.filter(|_| side.shown == Some(i));
                for (v, at) in range.enumerate() {
                    lifted[at] = rest[at];
                    if let Some(shift) = shift {
                        lifted[at][1] = (rest[at][1] as f64 + shift * variant.weights.as_ref().map_or(1.0, |w| w[v] as f64)) as f32;
                    }
                }
            }
        }
    }

    /// `applyLift` of a gesture arm not held rigid on anything: the shown one's vertices in `positions` moved down by
    /// this frame's shift, once her layers are deformed.
    /// (Not the web's: its `deformed` is `rest` lifted, which her layer's own transform then moves on the GPU, so the
    /// shift turns with that transform and her CPU deformation of it is dropped; here the shift is added where she is
    /// drawn, straight down.)
    pub fn apply_lift(&self, t: f64, ranges: &[Option<std::ops::Range<usize>>], positions: &mut [[f32; 2]]) {
        for side in &self.sides {
            let (Some(shown), Some(shift)) = (side.shown, side.shift(t)) else { continue };
            let variant = &side.variants[shown];
            if variant.carried {
                continue;
            }
            let Some(range) = ranges.get(variant.layer).cloned().flatten() else { continue };
            for (v, p) in positions[range].iter_mut().enumerate() {
                p[1] = (p[1] as f64 + shift * variant.weights.as_ref().map_or(1.0, |w| w[v] as f64)) as f32;
            }
        }
    }
}

impl Side {
    fn progress(&self, t: f64) -> f64 {
        ((t - self.since) / RISE_SECONDS).clamp(0.0, 1.0)
    }

    /// How far down the shown arm is at `t`; none while held or down.
    fn shift(&self, t: f64) -> Option<f64> {
        let variant = &self.variants[self.shown?];
        let x = self.progress(t);
        let shift = match self.phase? {
            Phase::Rising => (1.0 - ease_out_cubic(x)) * variant.rise,
            Phase::Lowering => x * x * x * variant.rise,
            Phase::Held => 0.0,
        };
        (shift != 0.0).then_some(shift)
    }

    /// `step`: `free`, what is wanted may be up now.
    fn step(&mut self, t: f64, free: bool) {
        let wanted = self.wanted.as_deref().filter(|_| free);
        let x = self.progress(t);
        if self.phase == Some(Phase::Rising) && x >= 1.0 {
            self.phase = Some(Phase::Held);
        }
        if self.phase == Some(Phase::Lowering) && x >= 1.0 {
            // Back to rest, hidden, for the next time it comes up.
            (self.phase, self.shown) = (None, None);
        }
        let shown = self.shown.map(|i| self.variants[i].gesture.as_str());
        if matches!(self.phase, Some(Phase::Rising | Phase::Held)) && shown != wanted {
            // Down from wherever it is now, so the arm never jumps.
            let at = if self.phase == Some(Phase::Rising) { 1.0 - ease_out_cubic(x) } else { 0.0 };
            self.phase = Some(Phase::Lowering);
            self.since = t - at.cbrt() * RISE_SECONDS;
        }
        if self.phase.is_none()
            && let Some(wanted) = wanted
        {
            self.shown = self.variants.iter().position(|v| v.gesture == wanted);
            if self.shown.is_some() {
                self.phase = Some(Phase::Rising);
                self.since = t;
            }
        }
    }
}

/// `liftWeights`: none at the shoulder, all of it `SHOULDER_REACH` of the arm's length away. The
/// shoulder is the top of her drawn arm; without one, the top of this one.
fn lift_weights<'a>(rest: &[[f32; 2]], mut bases: impl Iterator<Item = &'a [[f32; 2]]>) -> Vec<f32> {
    let extent = |points: &[[f32; 2]]| {
        let (top, bottom) = points.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(t, b), p| (t.min(p[1] as f64), b.max(p[1] as f64)));
        bottom - top
    };
    let arm = bases.find(|points| points.len() >= 3 && extent(points) > 8.0).unwrap_or(rest);
    let (top, bottom) = arm.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(t, b), p| (t.min(p[1] as f64), b.max(p[1] as f64)));
    let near: Vec<f64> = arm.iter().filter(|p| (p[1] as f64) < top + SHOULDER_ROWS).map(|p| p[0] as f64).collect();
    let shoulder_x = if near.is_empty() { 0.0 } else { near.iter().sum::<f64>() / near.len() as f64 };
    let reach = (SHOULDER_REACH * (bottom - top)).max(1.0);
    rest.iter()
        .map(|p| {
            let x = ((p[0] as f64 - shoulder_x).hypot(p[1] as f64 - top) / reach).min(1.0);
            (x * x * (3.0 - 2.0 * x)) as f32
        })
        .collect()
}
