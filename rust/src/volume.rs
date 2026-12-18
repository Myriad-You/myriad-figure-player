//! Her head and her sleeves giving a little as they are carried (`RigSoftBodyMotion`'s head and
//! parts, `RigJellyVolume`): each a soft volume hung from a point, its head's chin or a sleeve's
//! shoulder, which that point's acceleration stretches along its length and squeezes across it,
//! keeping its area, and which springs back.

use crate::arm::Arms;
use crate::package::Span;

/// `RigJellyVolume.Tuning`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Tuning {
    pub(crate) hz: f64,
    pub(crate) damping: f64,
    pub(crate) gain: f64,
    pub(crate) stretch_limit: f64,
    pub(crate) sway_limit: f64,
}

const HEAD: Tuning = Tuning { hz: 3.4, damping: 0.22, gain: 1.6, stretch_limit: 0.03, sway_limit: 0.0 };
pub(crate) const SLEEVE: Tuning = Tuning { hz: 3.0, damping: 0.22, gain: 4.5, stretch_limit: 0.07, sway_limit: 0.0 };

/// Where a volume hangs as drawn (`RigJellyVolume.Element`): from `anchor` along `axis`, `length`
/// long; cut off by the canvas at `cut_y`; giving all along it (`soft_reach` 1), or in its middle
/// over that share of its length.
#[derive(Debug, Clone, Copy)]
struct Element {
    anchor: [f64; 2],
    axis: [f64; 2],
    length: f64,
    cut_y: Option<f64>,
    soft_reach: f64,
}

impl Element {
    /// How far `rest` moves for a volume stretched by `stretch` and swayed by `sway`
    /// (`RigJellyVolume.displacement`).
    fn displacement(&self, rest: [f64; 2], stretch: f64, sway: f64) -> [f64; 2] {
        if (stretch == 0.0 && sway == 0.0) || self.length <= 0.0 {
            return [0.0; 2];
        }
        let (dx, dy) = (rest[0] - self.anchor[0], rest[1] - self.anchor[1]);
        let [ax, ay] = self.axis;
        let (along, across) = (dx * ax + dy * ay, -dx * ay + dy * ax);
        let mut weight = if self.soft_reach < 1.0 {
            let t = along / (self.length * self.soft_reach);
            if t > 0.0 && t < 1.0 { (std::f64::consts::PI * t).sin().powi(2) } else { 0.0 }
        } else {
            smooth(along / self.length)
        };
        if let Some(cut) = self.cut_y {
            weight *= smooth((cut - rest[1]) / (self.length * 0.35));
        }
        if weight <= 0.0 {
            return [0.0; 2];
        }
        let scale = 1.0 + stretch * weight;
        let (shift_along, shift_across) = (along * (scale - 1.0), across * (1.0 / scale - 1.0) + sway * weight * self.length);
        [shift_along * ax - shift_across * ay, shift_along * ay + shift_across * ax]
    }
}

fn smooth(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn soft_limit(value: f64, limit: f64) -> f64 {
    if limit > 0.0 { limit * (value / limit).tanh() } else { 0.0 }
}

/// A volume's motion, kept from frame to frame (`RigJellyVolume`).
#[derive(Debug, Clone, Default)]
pub(crate) struct Jelly {
    pub(crate) stretch: f64,
    pub(crate) sway: f64,
    along: f64,
    across: f64,
    along_velocity: f64,
    across_velocity: f64,
    last: [f64; 2],
    velocity: [f64; 2],
    acceleration: [f64; 2],
    samples: u8,
    /// The next step finds the anchor of a package just taken, on bones not yet posed (`unposed`).
    unposed: bool,
}

impl Jelly {
    /// Its anchor at `anchor` after `dt` seconds, hanging along `axis`, `length` long; not
    /// `dynamic` (her physics off), it rests where its anchor is.
    pub(crate) fn step(&mut self, tuning: &Tuning, anchor: [f64; 2], axis: [f64; 2], length: f64, dt: f64, dynamic: bool) {
        let dt = if dt.is_finite() { dt.max(0.0) } else { 0.0 };
        if !dynamic || !(anchor[0].is_finite() && anchor[1].is_finite()) || length <= 0.0 {
            self.reset(anchor);
            return;
        }
        if dt <= 0.0 {
            return;
        }
        let mut a = [0.0; 2];
        if !std::mem::take(&mut self.unposed) {
            let v = [(anchor[0] - self.last[0]) / dt, (anchor[1] - self.last[1]) / dt];
            if self.samples >= 2 {
                let blend = 1.0 - (-std::f64::consts::TAU * 8.0 * dt).exp();
                for ((a, v), u) in self.acceleration.iter_mut().zip(v).zip(self.velocity) {
                    *a += (((v - u) / dt).clamp(-30000.0, 30000.0) - *a) * blend;
                }
                a = self.acceleration;
            }
            if self.samples >= 1 {
                self.velocity = v;
            }
            self.samples = (self.samples + 1).min(2);
            self.last = anchor;
        }
        let [ax, ay] = axis;
        let drive_along = -tuning.gain * (a[0] * ax + a[1] * ay);
        let drive_across = -tuning.gain * (-a[0] * ay + a[1] * ax);
        let omega = std::f64::consts::TAU * tuning.hz;
        let damping = 2.0 * tuning.damping * omega;
        let steps = crate::shell::steps(dt, 240.0);
        let h = dt / steps as f64;
        for _ in 0..steps {
            self.along_velocity += (drive_along - omega * omega * self.along - damping * self.along_velocity) * h;
            self.along += self.along_velocity * h;
            self.across_velocity += (drive_across - omega * omega * self.across - damping * self.across_velocity) * h;
            self.across += self.across_velocity * h;
        }
        if ![self.along, self.across, self.along_velocity, self.across_velocity].iter().all(|v| v.is_finite()) {
            self.reset(anchor);
            return;
        }
        self.stretch = soft_limit(self.along / length, tuning.stretch_limit);
        self.sway = soft_limit(self.across / length, tuning.sway_limit);
    }

    pub(crate) fn reset(&mut self, anchor: [f64; 2]) {
        let finite = anchor[0].is_finite() && anchor[1].is_finite();
        *self = Jelly { samples: u8::from(finite), last: if finite { anchor } else { [0.0; 2] }, ..Jelly::default() };
    }
}

/// Her head's volume and each full-size sleeve's (`RigSoftBodyMotion.bind`).
#[derive(Debug, Clone)]
pub(crate) struct Volumes {
    head: Option<(Element, Jelly)>,
    /// By layer.
    sleeves: Vec<(usize, Element, Jelly)>,
}

impl Volumes {
    /// Her head hangs from her chin, a face and a half up; a sleeve from its shoulder down its
    /// length, giving only in its middle unless it drapes.
    pub fn new(face: &Span, arms: Option<&Arms>) -> Volumes {
        let height = (face.y1 - face.y0) as f64;
        let head = (height > 0.0).then(|| {
            let element = Element { anchor: [face.center().0 as f64, face.y1 as f64], axis: [0.0, -1.0], length: height * 1.5, cut_y: None, soft_reach: 1.0 };
            (element, Jelly::default())
        });
        let sleeves = match head {
            Some(_) => arms.map_or_else(Vec::new, |arms| {
                arms.sleeves()
                    .map(|(layer, pivot, length, cut_y, drape)| {
                        let element = Element { anchor: pivot, axis: [0.0, 1.0], length, cut_y, soft_reach: if drape { 1.0 } else { 0.55 } };
                        (layer, element, Jelly::default())
                    })
                    .collect()
            }),
            None => Vec::new(),
        };
        Volumes { head, sleeves }
    }

    /// Takes her head's volume as it was moving from `last`, on the package this one replaces (the TypeScript body's one
    /// `headJelly`), giving by the same share of her head's length, but not where her chin was nor how that moved, which
    /// says nothing of how hers moves now, nor where the first step finds hers, a standing figure's hips tilting with her
    /// lean only as that step ends (`changeElement`); each sleeve's starts at rest, as its are made anew, and on a
    /// `standing` figure not from where that first step finds its shoulder either (`takeUnposed`). A bust's bones are
    /// posed already.
    pub(crate) fn carry_on(&mut self, last: &Volumes, standing: bool) {
        if standing {
            for (_, _, jelly) in &mut self.sleeves {
                jelly.unposed = true;
            }
        }
        if let (Some((element, jelly)), Some((before, was))) = (&mut self.head, &last.head) {
            let scale = element.length / before.length;
            // A length she has none of, or none to speak of, is nothing to go by: at rest, as made.
            if scale.is_finite() && scale > 0.0 {
                *jelly = Jelly {
                    along: was.along * scale,
                    across: was.across * scale,
                    along_velocity: was.along_velocity * scale,
                    across_velocity: was.across_velocity * scale,
                    stretch: was.stretch,
                    sway: was.sway,
                    unposed: true,
                    ..Jelly::default()
                };
            }
        }
    }

    /// Steps her head's volume from where her chin was carried (`chin`), and each sleeve's from
    /// where its shoulder was (`shoulder`, by layer), over `dt` seconds, down being the way her
    /// head is tilted (`tilt`, `headTilt`); not `dynamic` (her physics off), each rests where it is.
    pub fn step(&mut self, chin: [f64; 2], tilt: f64, shoulder: impl Fn(usize) -> Option<[f64; 2]>, dt: f64, dynamic: bool) {
        let Some((head, jelly)) = &mut self.head else { return };
        let down = [-tilt.sin(), tilt.cos()];
        jelly.step(&HEAD, chin, [-down[0], -down[1]], head.length, dt, dynamic);
        for (layer, element, jelly) in &mut self.sleeves {
            if let Some(at) = shoulder(*layer) {
                jelly.step(&SLEEVE, at, down, element.length, dt, dynamic);
            }
        }
    }

    /// How far a point of `layer` drawn at `rest` gives (on her head if `head`), before the rest
    /// of her moves it, in double.
    pub fn displacement(&self, layer: usize, head: bool, rest: [f32; 2]) -> Option<[f64; 2]> {
        let rest = [rest[0] as f64, rest[1] as f64];
        let mut moved = None::<[f64; 2]>;
        if let Some((element, jelly)) = self.head.as_ref().filter(|(_, j)| head && j.stretch != 0.0) {
            moved = Some(element.displacement(rest, jelly.stretch, jelly.sway));
        }
        if let Some((_, element, jelly)) = self.sleeves.iter().find(|(l, _, _)| *l == layer) {
            let o = element.displacement(rest, jelly.stretch, jelly.sway);
            let m = moved.get_or_insert([0.0; 2]);
            *m = [m[0] + o[0], m[1] + o[1]];
        }
        moved
    }

    /// How far her head gives.
    pub(crate) fn head_stretch(&self) -> f64 {
        self.head.as_ref().map_or(0.0, |(_, jelly)| jelly.stretch)
    }

    /// How far a point of her head drawn at `rest` would give at `stretch`.
    pub(crate) fn on_head(&self, rest: [f32; 2], stretch: f64) -> [f32; 2] {
        self.head.as_ref().map_or([0.0; 2], |(element, _)| element.displacement(rest.map(f64::from), stretch, 0.0).map(|v| v as f32))
    }

    /// Where her head's volume last hung from.
    #[cfg(test)]
    pub(crate) fn chin(&self) -> Option<[f64; 2]> {
        self.head.as_ref().map(|(_, jelly)| jelly.last)
    }

    /// Whether any of it gives now.
    pub fn moving(&self) -> bool {
        self.head.as_ref().is_some_and(|(_, j)| j.stretch != 0.0 || j.sway != 0.0) || self.sleeves.iter().any(|(_, _, j)| j.stretch != 0.0 || j.sway != 0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_volume_stretches_from_its_anchor_keeping_its_area_and_springs_back() {
        let element = Element { anchor: [0.0, 0.0], axis: [0.0, 1.0], length: 100.0, cut_y: None, soft_reach: 1.0 };
        // Stretched, its far end goes further along and in across; its anchor stays.
        assert_eq!(element.displacement([10.0, 0.0], 0.05, 0.0), [0.0, 0.0]);
        let end = element.displacement([10.0, 100.0], 0.05, 0.0);
        assert!((end[1] - 5.0).abs() < 1e-9 && end[0] < 0.0, "{end:?}");
        // Its shoulder jerked up, a sleeve hanging from it stretches, then settles.
        let mut jelly = Jelly::default();
        let mut most = 0.0_f64;
        for frame in 0..240 {
            let y = if frame < 10 { 0.0 } else if frame < 16 { -(frame - 10) as f64 * 3.0 } else { -18.0 };
            jelly.step(&SLEEVE, [0.0, y], [0.0, 1.0], 100.0, 1.0 / 60.0, true);
            most = most.max(jelly.stretch.abs());
        }
        assert!(most > 0.005 && most <= 0.07, "{most}");
        assert!(jelly.stretch.abs() < 1e-3, "{}", jelly.stretch);
    }
}
