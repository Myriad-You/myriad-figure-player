//! Her irises giving a little as her lids and gaze move (`RigIrisRebound`): a blink or a quick
//! look squashes and stretches them on small springs, keeping their area.

use crate::volume::{Jelly, Tuning};

/// `RigIrisRebound`'s springs, worked in double as the Mac's.
const LID: Tuning = Tuning { hz: 6.0, damping: 0.24, gain: 0.75, stretch_limit: 0.055, sway_limit: 0.0 };
const GAZE: Tuning = Tuning { hz: 6.5, damping: 0.26, gain: 0.19, stretch_limit: 0.04, sway_limit: 0.0 };

#[derive(Debug, Clone)]
pub(crate) struct IrisRebound {
    /// How much wider and taller her irises are drawn, 1 at rest.
    pub scale: [f32; 2],
    lid: Jelly,
    gaze_x: Jelly,
    gaze_y: Jelly,
}

impl IrisRebound {
    pub fn new() -> IrisRebound {
        IrisRebound { scale: [1.0; 2], lid: Jelly::default(), gaze_x: Jelly::default(), gaze_y: Jelly::default() }
    }

    /// Follows her lids (`eye_open`, `eye_wide`) and gaze over `dt` seconds; `suppressed` while a
    /// sticker face has her eyes, which then settle at once.
    pub fn step(&mut self, dt: f64, eye_open: f32, eye_wide: f32, eye: [f32; 2], suppressed: bool) {
        let [x, y] = eye.map(f64::from);
        let lid = [0.0, eye_open as f64 + 0.3 * eye_wide as f64];
        for (jelly, tuning, anchor, axis) in [(&mut self.lid, &LID, lid, [0.0, 1.0]), (&mut self.gaze_x, &GAZE, [x, 0.0], [1.0, 0.0]), (&mut self.gaze_y, &GAZE, [0.0, y], [0.0, 1.0])] {
            if suppressed {
                jelly.reset(anchor);
            } else {
                jelly.step(tuning, anchor, axis, 1.0, dt);
            }
        }
        let vertical = 1.0 + self.lid.stretch + self.gaze_y.stretch;
        let horizontal = 1.0 + self.gaze_x.stretch;
        let (sx, sy) = (horizontal / vertical, vertical / horizontal);
        self.scale = if (sx - 1.0).abs() < 2e-4 && (sy - 1.0).abs() < 2e-4 { [1.0; 2] } else { [sx as f32, sy as f32] };
    }
}
