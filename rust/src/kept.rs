//! What a layer carried whole was last worked out with (deformationDependencies.ts). The reference player moves such a
//! layer (her head's features, her head's ball off) in two parts: in its own place, its lids shut and its mouth shaped,
//! only in a frame something it is moved by has changed; and whole, by a transform, in every frame. Its head's give
//! (`jellyDisplacement`) is in both, the first as it was when the layer was last worked out, and so are the turn a keyed
//! head's iris looks within (`keyedGazeShift`) and how far her swaying parts trail there (`applyPartSways`): kept here.

use crate::driver::{Driver, Key};
use crate::face::{IrisFrame, MouthShape, Stickers};

pub(crate) const EYE: u8 = 1;
pub(crate) const MOUTH: u8 = 1 << 1;
pub(crate) const JAW: u8 = 1 << 2;
pub(crate) const STICKERS: u8 = 1 << 3;
pub(crate) const TIME: u8 = 1 << 4;

/// `EYE_DRIVER_KEYS`.
const EYE_KEYS: [Key; 19] = [
    Key::eyeOpenL,
    Key::eyeOpenR,
    Key::eyeScaleL,
    Key::eyeScaleR,
    Key::eyeCY,
    Key::eyeCAng,
    Key::eyeX,
    Key::eyeY,
    Key::irisScale,
    Key::eyeSmile,
    Key::eyeWide,
    Key::brow,
    Key::browAngL,
    Key::browAngR,
    Key::browAngSym,
    Key::eyeCry,
    Key::eyeDizzy,
    Key::eyeSqueeze,
    Key::silly,
];
/// `MOUTH_DRIVER_KEYS`.
const MOUTH_KEYS: [Key; 5] = [Key::mouthForm, Key::mouthCY, Key::mouthCAng, Key::mouthScale, Key::eyeCry];

/// What the layers are moved by in a frame (`Anime25DDeformationChangeState`).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Moved {
    eye: [f32; 19],
    iris: IrisFrame,
    mouth: ([f32; 5], Option<MouthShape>),
    jaw: f64,
    stickers: Stickers,
}

impl Moved {
    pub(crate) fn of(d: &Driver, iris: IrisFrame, mouth: Option<MouthShape>, jaw: f64, stickers: Option<&Stickers>) -> Moved {
        // (Without sticker motion, as with none of it: `current?.[key] ?? 0`.)
        Moved { eye: EYE_KEYS.map(|k| d[k] as f32), iris, mouth: (MOUTH_KEYS.map(|k| d[k] as f32), mouth), jaw, stickers: stickers.copied().unwrap_or_default() }
    }

    /// `captureAnime25DDeformationChanges`: what of it is not as in `last`; all of it in her first frame.
    fn since(&self, last: Option<&Moved>) -> u8 {
        let Some(last) = last else { return EYE | MOUTH | JAW | STICKERS | TIME };
        let changed = |bit: u8, changed: bool| if changed { bit } else { 0 };
        TIME | changed(EYE, self.eye != last.eye || self.iris != last.iris)
            | changed(MOUTH, self.mouth != last.mouth)
            | changed(JAW, self.jaw != last.jaw)
            | changed(STICKERS, self.stickers != last.stickers)
    }
}

/// One such layer's (`Anime25DLayerDeformationPlan`).
#[derive(Debug, Clone)]
struct Plan {
    layer: usize,
    /// What it is moved by in its own place.
    needs: u8,
    pending: u8,
    /// None before it has been worked out.
    at: Option<At>,
}

/// What of her went into a layer as it was last worked out.
#[derive(Debug, Clone, Default)]
pub(crate) struct At {
    /// How far her head gave.
    pub(crate) stretch: f64,
    /// How far her head was turned and nodded by its keys.
    pub(crate) turned: (f64, f64),
    /// How far each part of the layer that sways trailed (`Body::trails`).
    pub(crate) trails: Vec<[f64; 2]>,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Kept {
    last: Option<Moved>,
    plans: Vec<Plan>,
}

impl Kept {
    /// `layers`: each carried whole that moves in its own place besides, and what moves it there.
    pub(crate) fn new(layers: impl Iterator<Item = (usize, u8)>) -> Kept {
        Kept { last: None, plans: layers.map(|(layer, needs)| Plan { layer, needs, pending: 0, at: None }).collect() }
    }

    /// Whether she has any such layer: few packages do.
    pub(crate) fn any(&self) -> bool {
        !self.plans.is_empty()
    }

    /// A frame drawn with her layers `moved` so and what else goes into a layer as `at` says; `worked`, whether a layer
    /// is worked out in it (`shouldUpdateAnime25DLayerGeometry`, `markAnime25DLayerGeometryUpdated`).
    pub(crate) fn step(&mut self, moved: Moved, at: impl Fn(usize) -> At, worked: impl Fn(usize) -> bool) {
        let changes = moved.since(self.last.as_ref());
        self.last = Some(moved);
        for plan in &mut self.plans {
            plan.pending |= changes;
            if worked(plan.layer) && (plan.at.is_none() || plan.pending & plan.needs != 0) {
                plan.at = Some(at(plan.layer));
                plan.pending &= !plan.needs;
            }
        }
    }

    /// What went into `layer` as it was last worked out; none of a layer not kept so.
    pub(crate) fn of(&self, layer: usize) -> Option<&At> {
        self.plans.iter().find(|p| p.layer == layer)?.at.as_ref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What changes while a layer is hidden is made up for in the frame it is shown again, though nothing changes then
    /// (`dependencyPlan.pending`); what does not move it leaves it as it was.
    #[test]
    fn a_layer_hidden_while_it_changed_is_worked_out_once_shown() {
        let moved = |look: f32, jaw: f64| {
            let mut d = Driver::default();
            d[Key::eyeX] = look as f64;
            Moved::of(&d, IrisFrame::default(), None, jaw, None)
        };
        let mut kept = Kept::new([(3, EYE)].into_iter());
        let mut step = |moved: Moved, stretch: f64, shown: bool| {
            kept.step(moved, |_| At { stretch, ..At::default() }, |_| shown);
            kept.of(3).map(|at| at.stretch)
        };
        assert_eq!(step(moved(0.0, 0.0), 1.0, false), None, "not shown yet");
        assert_eq!(step(moved(0.0, 0.0), 2.0, true), Some(2.0), "shown");
        assert_eq!(step(moved(0.0, 0.5), 3.0, true), Some(2.0), "her jaw is nothing to it");
        assert_eq!(step(moved(0.4, 0.5), 4.0, false), Some(2.0), "hidden as she looks aside");
        assert_eq!(step(moved(0.4, 0.5), 5.0, true), Some(5.0), "shown, looking as before");
        assert_eq!(step(moved(0.4, 0.5), 6.0, true), Some(5.0), "nothing new");
    }
}
