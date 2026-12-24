//! Her own eyes and mouth (docs/format.md §5.15.3) as a package has them, and as they are a frame (`ownFace.ts`).

use crate::driver::{Driver, Key};
use crate::face::{MouthShape, covered, smooth};
use crate::own_eye::{Eye, EyeNow};
use crate::own_face::{OwnEyePart, OwnMouthPart, OwnPart};
use crate::own_mouth::{self, Mouth, MouthInput, MouthNow};
use crate::package::{Playback, Side};

/// How far the drawings of other faces have taken her eyes and her mouth this frame, each smoothed in from her driver
/// (`Anime25DOpacityFrame`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Covering {
    pub(crate) dizzy: f32,
    pub(crate) cry: f32,
    pub(crate) squeeze: f32,
    pub(crate) maniac: f32,
    pub(crate) silly: f32,
    pub(crate) mouth_cry: f32,
    pub(crate) silly_mouth: f32,
}

/// A package's own face (`OwnFaceBinding`).
#[derive(Debug, Clone)]
pub(crate) struct OwnFeatures {
    eyes: [Option<Eye>; 2],
    mouth: Option<Mouth>,
    /// Whether the package has another mouth for a maniac's and for a crying face, which the own one gives way to.
    maniac: bool,
    cry: bool,
    mouth_at: [f64; 2],
    face_scale: f64,
}

/// The own face this frame.
#[derive(Debug, Clone)]
pub(crate) struct OwnNow {
    eyes: [Option<EyeNow>; 2],
    mouth: Option<MouthNow>,
}

impl OwnFeatures {
    pub(crate) fn bind(playback: &Playback) -> Option<OwnFeatures> {
        let own = playback.drawing.as_ref()?.own_face.as_ref()?;
        let anchors = &playback.anchors;
        let has = |fade: &str| playback.layers.iter().any(|l| l.fade.as_deref() == Some(fade));
        // (Without an anchor of its own, where her mouth is drawn shut.)
        let mouth_at = anchors.mouth.map(|m| m.center()).map(|(x, y)| [f64::from(x), f64::from(y)]);
        let drawn = own.mouth.as_ref().map(|m| [(m.rest.x0 + m.rest.x1) / 2.0, m.rest.y[m.rest.y.len() / 2]]);
        Some(OwnFeatures {
            eyes: [Side::Left, Side::Right].map(|side| Some(Eye::bind(own.eye(side)?, side, anchors.eye(side)?))),
            mouth: own.mouth.as_ref().map(|m| Mouth::bind(m, axes(playback))),
            maniac: has("mouthManiac"),
            cry: has("mouthCry"),
            mouth_at: mouth_at.or(drawn).unwrap_or_default(),
            face_scale: f64::from(anchors.face_scale),
        })
    }

    /// The boxes of the mouths the own one speaks as, open, wide, round and narrow, and a maniac's where the package has
    /// no drawing of one: what the others are placed and sized by.
    pub(crate) fn mouth_boxes(&self) -> Option<([[f64; 4]; 5], usize)> {
        Some((self.mouth.as_ref()?.boxes(), if self.maniac { 4 } else { 5 }))
    }

    /// The face `d` asks for (`poseOwnFace`). `shape` then holds a laughing mouth's place and size.
    pub(crate) fn pose(&self, d: &Driver, shape: Option<&mut MouthShape>, covering: &Covering, jaw_drop: f64, time: f64) -> OwnNow {
        let eyes = [0, 1].map(|k| self.eyes[k].as_ref().map(|eye| eye.pose(d, self.face_scale)));
        let mouth = self.mouth.as_ref().zip(shape).map(|(mouth, shape)| {
            let now = mouth.pose(d, &MouthInput {
                open: f64::from(shape.open_mix),
                shape: [shape.wide, shape.round, shape.narrow].map(f64::from),
                maniac: if self.maniac { 0.0 } else { f64::from(covering.maniac) },
                cry: if self.cry { 0.0 } else { f64::from(smooth(d[Key::eyeCry] as f32) * (1.0 - covering.dizzy)) },
                jaw_drop,
                time,
                face_scale: self.face_scale,
            });
            let share = own_mouth::full(d) * if self.maniac { 1.0 - f64::from(covering.maniac) } else { 1.0 };
            if share > 0.0 {
                shape.take(mouth.lips(&now), share as f32);
            }
            now
        });
        OwnNow { eyes, mouth }
    }

    /// Where a point of one of its layers, at rest at `p`, is this frame, before the head's own turn
    /// (`deformOwnFacePoint`).
    pub(crate) fn place(&self, now: &OwnNow, part: OwnPart, p: [f64; 2]) -> [f64; 2] {
        match part {
            OwnPart::Eye(side, part) => match (&self.eyes[side as usize], &now.eyes[side as usize]) {
                (Some(eye), Some(now)) => eye.place(now, part, p),
                _ => p,
            },
            OwnPart::Mouth(part) => match (&self.mouth, &now.mouth) {
                (Some(mouth), Some(now)) => mouth.place(now, part, p, self.mouth_at),
                _ => p,
            },
        }
    }

    /// Whether `side`'s eye is her own.
    pub(crate) fn has_eye(&self, side: Side) -> bool {
        self.eyes[side as usize].is_some()
    }

    /// How much of one of its layers shows, `covering` what other drawings have taken (`ownFaceOpacity`).
    pub(crate) fn opacity(&self, now: &OwnNow, part: OwnPart, covering: &Covering) -> f32 {
        let Covering { dizzy, cry, squeeze, silly, maniac, mouth_cry, silly_mouth } = *covering;
        match part {
            OwnPart::Eye(side, part) => now.eyes[side as usize].as_ref().map_or(0.0, |eye| eye.opacity(part) as f32 * (1.0 - dizzy) * (1.0 - squeeze) * (1.0 - cry) * (1.0 - silly)),
            OwnPart::Mouth(part) => now.mouth.as_ref().map_or(0.0, |mouth| {
                let shown = if part == OwnMouthPart::Closed { mouth.closed_shown } else { mouth.open_shown };
                shown as f32 * covered(silly_mouth) * if self.cry { covered(mouth_cry) } else { 1.0 } * if self.maniac { covered(maniac) } else { 1.0 }
            }),
        }
    }
}

impl OwnNow {
    /// Whether anything of a layer moves this frame (`ownFaceMoves`).
    pub(crate) fn moves(&self, part: OwnPart) -> bool {
        match part {
            OwnPart::Eye(side, part) => self.eyes[side as usize].as_ref().is_some_and(|eye| eye.moves(part)),
            OwnPart::Mouth(_) => true,
        }
    }

    /// How far a turned-away eye's lash and white have come to where its shut line is carried.
    pub(crate) fn shutting(&self, part: OwnPart) -> f64 {
        match part {
            OwnPart::Eye(side, OwnEyePart::Lash | OwnEyePart::White) => self.eyes[side as usize].as_ref().map_or(0.0, EyeNow::shutting),
            _ => 0.0,
        }
    }
}

/// The cosine and sine of the drawn face's tilt, from one iris to the other (`resolveAnime25DFaceFrame`): none under half
/// a degree, and past twenty more likely a mistaken eye than a tilt.
fn axes(playback: &Playback) -> (f64, f64) {
    let a = &playback.anchors;
    let roll = match (&a.eye_l, &a.eye_r) {
        (Some(l), Some(r)) if r.icx > l.icx => {
            let roll = (f64::from(r.icy) - f64::from(l.icy)).atan2(f64::from(r.icx) - f64::from(l.icx));
            let most = 20f64.to_radians();
            if roll.abs() < 0.5f64.to_radians() { 0.0 } else { roll.clamp(-most, most) }
        }
        _ => 0.0,
    };
    (roll.cos(), roll.sin())
}
