//! A gesture arm as measured at import (`Anime25DArmModel`, `rig/armModel.ts`), in its layer's
//! own pixels from its top-left corner, and as moved onto her canvas (`Arm3DShape`).

use serde::Deserialize;

use super::math::V3;

/// An arm's three joints: x right, y down, z toward you (`Anime25DArmJoints`).
#[derive(Debug, Clone, Copy, Deserialize, PartialEq)]
pub(crate) struct Joints {
    pub(crate) shoulder: V3,
    pub(crate) elbow: V3,
    pub(crate) wrist: V3,
}

/// `Anime25DArmModel`; see figure's `types.ts` for what each measure is.
#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ArmModel {
    #[serde(default)]
    pub(crate) trial_pixel: Option<f64>,
    #[serde(default)]
    pub(crate) rest_hand: Option<Vec<[f64; 2]>>,
    #[serde(default)]
    pub(crate) drawn_radius: Option<Vec<f64>>,
    #[serde(default)]
    pub(crate) short_sleeve: Option<f64>,
    #[serde(default)]
    pub(crate) rest_fore: Option<f64>,
    #[serde(default)]
    pub(crate) rest_cuff: Option<f64>,
    #[serde(default)]
    pub(crate) cuff_from: Option<f64>,
    pub(crate) upper: f64,
    pub(crate) fore: f64,
    pub(crate) radius: Vec<f64>,
    pub(crate) cuff: f64,
    #[serde(default)]
    pub(crate) bare: Option<f64>,
    pub(crate) bare_shift: f64,
    #[serde(default, deserialize_with = "given")]
    pub(crate) fore_shift: Option<Vec<f64>>,
    pub(crate) rest_end: f64,
    #[serde(default)]
    pub(crate) rest_band: Option<[f64; 2]>,
    pub(crate) rest_reach: Vec<Option<[f64; 2]>>,
    pub(crate) rest: Joints,
    pub(crate) raised: Joints,
    pub(crate) hand: Vec<[f64; 2]>,
    pub(crate) fingers: Vec<f64>,
    pub(crate) finger_profile: Vec<Vec<f64>>,
    pub(crate) key_profile: Vec<Vec<f64>>,
    pub(crate) palm_outline: Option<Vec<[f64; 2]>>,
    /// Whole numbers however written (`Number.isInteger`): `2.0` is finger 2.
    #[serde(deserialize_with = "fingers")]
    pub(crate) hidden_fingers: Vec<usize>,
    pub(crate) skin: V3,
    pub(crate) shade: V3,
    pub(crate) line: V3,
    pub(crate) hand_outline: Vec<Vec<[f64; 2]>>,
    pub(crate) arm_outline: Vec<Vec<[f64; 2]>>,
    #[serde(default)]
    pub(crate) ground: Option<Vec<Vec<[f64; 2]>>>,
}

impl ArmModel {
    /// The model a layer's `armVariant` carries, if it reads whole: 21 points to each hand drawn.
    pub(crate) fn read(value: &serde_json::Value) -> Option<ArmModel> {
        let model: ArmModel = serde_json::from_value(value.clone()).ok()?;
        let whole = model.hand.len() == 21
            && model.rest_hand.as_ref().is_none_or(|h| h.len() == 21)
            && model.radius.len() >= 4
            && model.radius.len().is_multiple_of(2)
            && model.rest_reach.len() == model.radius.len()
            && model.drawn_radius.as_ref().is_none_or(|r| r.len() == model.radius.len())
            && model.fore_shift.as_ref().is_none_or(|s| s.len() == model.radius.len() / 2 && s[0] == 0.0)
            && model.upper > 0.0
            && model.fore > 0.0;
        whole.then_some(model)
    }
}

/// A field that may be left out, but where the key is given is what it is: null is refused (format §2.6).
fn given<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(d: D) -> Result<Option<T>, D::Error> {
    T::deserialize(d).map(Some)
}

/// Fingers by their numbers, each a whole number however it is written (`isAnime25DPlayback`).
fn fingers<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<usize>, D::Error> {
    Vec::<f64>::deserialize(d)?.into_iter().map(|v| crate::package::whole(v).map(|v| v as usize).ok_or_else(|| serde::de::Error::custom("no finger"))).collect()
}

/// The joints at one end of the arm's way, on her canvas (`{ s, e, w }`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Bones {
    pub(crate) s: V3,
    pub(crate) e: V3,
    pub(crate) w: V3,
}

/// A gesture arm's model on her canvas, moved from its layer's corner (`Arm3DShape`): the
/// model's measures but for its outlines, its joints and hands placed.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Shape {
    pub(crate) trial_pixel: Option<f64>,
    pub(crate) drawn_radius: Option<Vec<f64>>,
    pub(crate) short_sleeve: Option<f64>,
    pub(crate) rest_fore: Option<f64>,
    pub(crate) rest_cuff: Option<f64>,
    pub(crate) cuff_from: Option<f64>,
    pub(crate) upper: f64,
    pub(crate) fore: f64,
    pub(crate) radius: Vec<f64>,
    pub(crate) cuff: f64,
    pub(crate) bare: Option<f64>,
    pub(crate) bare_shift: f64,
    /// How far the forearm's sleeve lies off its bone at each of `radius`'s places from the elbow to the cuff, across it
    /// on screen as `bare_shift` is; none lies on it.
    pub(crate) fore_shift: Option<Vec<f64>>,
    pub(crate) rest_end: f64,
    pub(crate) rest_band: Option<[f64; 2]>,
    pub(crate) rest_reach: Vec<Option<[f64; 2]>>,
    pub(crate) fingers: Vec<f64>,
    pub(crate) finger_profile: Vec<Vec<f64>>,
    /// Each finger's key widths; none where no picture measured them believably (a hole in the
    /// web's array, which reads as nothing where an empty one would not).
    pub(crate) key_profile: Vec<Option<Vec<f64>>>,
    pub(crate) palm_outline: Option<Vec<[f64; 2]>>,
    pub(crate) hidden_fingers: Vec<usize>,
    pub(crate) skin: V3,
    pub(crate) shade: V3,
    pub(crate) line: V3,
    pub(crate) rest: Bones,
    pub(crate) raised: Bones,
    /// The gesture's drawn hand, 21 points.
    pub(crate) hand: Vec<[f64; 2]>,
    /// A standing figure's drawn hanging hand; none on a bust.
    pub(crate) rest_hand: Option<Vec<[f64; 2]>>,
    /// A standing figure's short sleeve with something worn on its shoulder, set once its picture
    /// is read.
    pub(crate) worn: bool,
    /// A bust's sleeve goes over into its gesture's from where `rest_band` begins (`plain_lifted`; set
    /// as it is bound).
    pub(crate) rest_over: bool,
}

impl Shape {
    /// `arm3DFlatHand`: its hand is its flat drawing wherever it is held (a bust's), not one modelled whole (a standing
    /// figure's).
    pub(crate) fn flat_hand(&self) -> bool {
        self.rest_fore.is_none()
    }

    /// `arm3DShape`: `model` moved from its layer's corner at (`x`, `y`).
    pub(crate) fn of(model: &ArmModel, x: f64, y: f64) -> Shape {
        let at = |p: V3| [p[0] + x, p[1] + y, p[2]];
        let joints = |j: &Joints| Bones { s: at(j.shoulder), e: at(j.elbow), w: at(j.wrist) };
        let place = |h: &[[f64; 2]]| h.iter().map(|p| [p[0] + x, p[1] + y]).collect();
        let m = model.clone();
        Shape {
            trial_pixel: m.trial_pixel,
            drawn_radius: m.drawn_radius,
            short_sleeve: m.short_sleeve,
            rest_fore: m.rest_fore,
            rest_cuff: m.rest_cuff,
            cuff_from: m.cuff_from,
            upper: m.upper,
            fore: m.fore,
            radius: m.radius,
            cuff: m.cuff,
            bare: m.bare,
            bare_shift: m.bare_shift,
            fore_shift: m.fore_shift,
            rest_end: m.rest_end,
            rest_band: m.rest_band,
            rest_reach: m.rest_reach,
            fingers: m.fingers,
            finger_profile: m.finger_profile,
            key_profile: m.key_profile.into_iter().map(Some).collect(),
            palm_outline: m.palm_outline,
            hidden_fingers: m.hidden_fingers,
            skin: m.skin,
            shade: m.shade,
            line: m.line,
            rest: joints(&model.rest),
            raised: joints(&model.raised),
            hand: place(&model.hand),
            rest_hand: model.rest_hand.as_deref().map(place),
            worn: false,
            rest_over: false,
        }
    }
}
