//! Her hair hanging back from a tilt of her head (`hairHang.ts`, `RigHairHang`): gravity stays down while the head
//! tilts. Hair lies on the head down to the eyes and hangs free below the chin, so what hangs back is a height's, the
//! same all across the layer: hair side by side moves together, however high each of its locks starts in the drawing.

use crate::package::{Anchors, Span};
use crate::shell::{clamp, smooth};

/// Heights the hang is worked out at, from where it starts down to the layer's lowest hair.
const STEPS: usize = 32;
/// The share of a head tilt that the lowest hair still takes.
const DRAPE_ROLL_FLOOR: f64 = 0.2;

/// Her head as it carries her hair this frame.
pub struct Carry<'a> {
    /// Her head's own roll, radians, and what her body's lean adds to it in the picture.
    pub roll: f64,
    pub body_tilt: f64,
    /// She stands: her chest has turned all of her hair by that already.
    pub standing: bool,
    pub anchors: &'a Anchors,
}

/// The share of her body's lean a point at `y` takes: none on the canvas cut, all of it from her neck up
/// (`bodyLeanShare`).
fn lean_share(a: &Anchors, y: f64) -> f64 {
    smooth((a.body_pivot.y as f64 - y) / (a.body_pivot.y as f64 - a.neck_bottom as f64).max(1.0))
}

/// The share of her head's roll her hair takes at a height (`headRollShare`): long hair below her neck rolls less with
/// the head, as its lower length rests on her body, and less again down her body as the body's own roll does.
pub(crate) fn roll_share(a: &Anchors, y: f64) -> f64 {
    if y <= a.neck_bottom as f64 {
        return 1.0;
    }
    let share = lean_share(a, y);
    let drape = (a.face.y1 as f64 - a.face.y0 as f64) * 1.5;
    if drape == 0.0 {
        return share;
    }
    share * (1.0 - (1.0 - DRAPE_ROLL_FLOOR) * smooth((y - a.neck_bottom as f64) / drape))
}

/// `hairHangShare`: how much of a tilt hair hangs back from. Bangs go round with the head; hair longer than the face
/// hangs free.
fn hang_share(length_ratio: f64, front: bool) -> f64 {
    let t = clamp((length_ratio - 0.5) / (1.3 - 0.5), 0.0, 1.0);
    (if front { 0.5 } else { 0.7 }) * t * t * (3.0 - 2.0 * t)
}

/// How one layer of her hair hangs back (`HairHang`).
#[derive(Debug, Clone)]
pub struct Hang {
    /// How much of its tilt hair hanging free gives up, by its longest lock.
    share: f64,
    /// Where it starts to hang (her eyes) and hangs free (her chin).
    held_y: f64,
    free_y: f64,
    step_y: f64,
    /// This frame's offset at each height, from the hair carried with her head.
    offsets: [[f64; 2]; STEPS + 1],
}

impl Hang {
    /// The hang of a layer whose lowest hair is at `bottom` and whose locks are `ratios` face heights long
    /// (`bindHairHang`); none where none hangs.
    pub fn bind(ratios: impl Iterator<Item = f64>, front: bool, face: &Span, bottom: f64) -> Option<Hang> {
        let share = hang_share(ratios.fold(0.0, f64::max), front);
        let held_y = face.center().1 as f64;
        (share > 0.0 && bottom > held_y).then(|| Hang {
            share,
            held_y,
            free_y: (face.y1 as f64).max(held_y + 1.0),
            step_y: (bottom - held_y) / STEPS as f64,
            offsets: [[0.0; 2]; STEPS + 1],
        })
    }

    /// Works out this frame's hang (`writeHairHang`): down the hair from where it starts, each piece as her head's roll
    /// carries it turned back by its share of the tilt it is left with, so it keeps its length.
    pub fn write(&mut self, carry: &Carry<'_>) {
        let a = carry.anchors;
        if carry.roll == 0.0 && carry.body_tilt == 0.0 {
            self.offsets = [[0.0; 2]; STEPS + 1];
            return;
        }
        let carried = |y: f64| {
            let (s, c) = (carry.roll * roll_share(a, y)).sin_cos();
            let from_neck = y - a.neck_pivot.y as f64;
            [-from_neck * s, from_neck * c]
        };
        // Down a bust less and less of the lean, which turns the layer afterwards; all of it down a standing figure's hair.
        let lean = |y: f64| if carry.standing { 1.0 } else { lean_share(a, y) };
        let (tilt_s, tilt_c) = carry.body_tilt.sin_cos();
        let mut above = carried(self.held_y);
        let (mut across, mut down) = (0.0, 0.0);
        for step in 1..=STEPS {
            let y = self.held_y + self.step_y * step as f64;
            let middle = y - self.step_y / 2.0;
            let below = carried(y);
            let (dx, dy) = (below[0] - above[0], below[1] - above[1]);
            let tilt = (-dx).atan2(dy) + carry.body_tilt * lean(middle);
            let (s, c) = (-tilt * self.share * smooth((middle - self.held_y) / (self.free_y - self.held_y))).sin_cos();
            across += dx * c - dy * s - dx;
            down += dx * s + dy * c - dy;
            // Upright it reaches lower than it did aslant: hair the canvas cuts still ends on the cut.
            self.offsets[step] = if carry.standing { [across * tilt_c - down * tilt_s, across * tilt_s + down * tilt_c] } else { [across, down * lean(y)] };
            above = below;
        }
    }

    /// The hang's offset at rest height `y` (`hairHangOffset`).
    pub fn offset(&self, y: f64) -> [f64; 2] {
        let position = clamp((y - self.held_y) / self.step_y, 0.0, STEPS as f64);
        let index = (position.floor() as usize).min(STEPS - 1);
        let t = position - index as f64;
        let (a, b) = (self.offsets[index], self.offsets[index + 1]);
        [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
    }
}
