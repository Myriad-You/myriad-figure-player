//! The edit record: what was changed on one outfit's figure, step by step (docs/edit-record.md).

use serde::{Deserialize, Serialize};

use crate::anchor::ANCHORS;
use crate::chain::{MAX_CHAINS, MAX_JOINTS};
use crate::hold::{MOST_OFF, MOST_SWIVEL};
use crate::strands::MAX_STRANDS;
use crate::turn::{LEAST_STRETCH, MOST_STRETCH};

/// The record's own version. Raised when a step or a field is renamed or removed, or a step's meaning changes. A new
/// kind of step, or a new field a step may leave out, does not raise it: a program that does not know it refuses the
/// whole record already (an unknown `op` or field is not well formed), and every record written before means what it
/// meant.
pub const RECORD_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EditRecord {
    pub record_version: u32,
    pub basis: Basis,
    pub steps: Vec<Step>,
}

/// What the record was made on. A package of another portrait voids the record: its premise is gone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Basis {
    /// The manifest's `sourceMasterAssetId`: the portrait the figure was made from.
    pub source_master_asset_id: String,
}

/// One change. `target` names a piece (`topwear:bow`, `earwear:birdcage@l`), a coarse class (`earwear`: every layer of
/// that role that names no piece), or, on a package without pieces, a layer by name.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Step {
    /// Take the piece off: its layers, and the moving parts and turn keys that are its alone.
    Remove { target: String },
    /// Shift the piece's colours in hue, saturation and lightness, then multiply them by a colour (`tint`): how a
    /// white, grey or black piece takes one (docs/edit-record.md §4.2).
    Recolor {
        target: String,
        hue: i32,
        saturation: i32,
        lightness: i32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        tint: Option<Tint>,
    },
    /// Draw the piece directly over `above`, or directly under `below`; exactly one of them.
    Order {
        target: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        above: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        below: Option<String>,
    },
    /// Set how the piece moves on its own; `null` holds it still. The field must be written out: a missing one is not
    /// taken for `null`.
    Motion {
        target: String,
        #[serde(deserialize_with = "Option::deserialize")]
        motion: Option<PartMotion>,
    },
    /// Set the chains of joints the piece's own part swings by, each from its root to its tip; `null`, the player's own
    /// again. As `motion`'s, the field must be written out (docs/edit-record.md §4.13).
    Chain {
        target: String,
        #[serde(deserialize_with = "Option::deserialize")]
        chains: Option<Vec<Vec<[f64; 2]>>>,
    },
    /// Make a new piece, `target`, from an image (by content, `image`: the SHA-256 of its PNG bytes, supplied beside
    /// the record), placed 1:1 with its top-left at (`x`, `y`) on the canvas, following `mount`, and drawn directly
    /// over `above` or directly under `below`, as `order` places a piece (docs/edit-record.md §4.5).
    Add {
        target: String,
        label: String,
        image: String,
        x: f64,
        y: f64,
        mount: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        above: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        below: Option<String>,
        /// How it moves on its own; absent or `null`, it does not.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        motion: Option<PartMotion>,
    },
    /// Move the pixels of the layer `from` under a mask (by content, `mask`, placed 1:1 at (`x`, `y`) on the canvas)
    /// into a layer of their own: of the piece `target`, a new one when `label` is given, else one the package has
    /// (docs/edit-record.md §4.6).
    Assign {
        target: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        label: Option<String>,
        from: String,
        mask: String,
        x: f64,
        y: f64,
        /// For a new piece: what it follows, as `add`'s `mount`; absent, it moves as its role does.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        mount: Option<String>,
    },
    /// Say which pixels of the arm layer named `layer` are the piece `target`'s (a sleeve): those under a mask (by
    /// content, `mask`, placed 1:1 at (`x`, `y`) on the canvas). None of them moves (docs/edit-record.md §4.11).
    Region { target: String, layer: String, mask: String, x: f64, y: f64 },
    /// Put another picture (by content, `image`) in place of what the layer named `target` is cut from the atlas, of the
    /// same size in pixels, as long as the layer still holds the pixels it was made from (`of`, their fingerprint as
    /// `layer_picture` gives it): docs/edit-record.md §4.9.
    Replace { target: String, of: String, image: String },
    /// Give the piece `target` another name for people to see, `label`: docs/edit-record.md §4.10.
    Rename { target: String, label: String },
    /// Hold the hand of the gesture `target` (`wave`, …) of the arm `side` off where it is drawn: `out` from the body, `up`
    /// and `forward` in arm lengths, `swivel` the elbow's turn in radians; all 0, as drawn (docs/edit-record.md §4.12).
    Hold {
        target: String,
        side: Hand,
        out: f64,
        up: f64,
        #[serde(default, skip_serializing_if = "is_zero")]
        forward: f64,
        #[serde(default, skip_serializing_if = "is_zero")]
        swivel: f64,
    },
    /// Put the shoulder, elbow or wrist (`joint`) of the arm `side` at (`x`, `y`) on the canvas: as the gesture `target`
    /// draws it raised, or as the portrait has it hanging (docs/edit-record.md §4.15).
    Arm { target: String, side: Hand, pose: ArmPose, joint: ArmJoint, x: f64, y: f64 },
    /// Put these strands in place of the ones the layer of hair named `target` swings by, left to right; none, and it
    /// does not swing (docs/edit-record.md §4.14).
    Strands { target: String, strands: Vec<Strand> },
    /// Put a point she moves about (`neckPivot`, `irisL`, …) at (`x`, `y`) on the canvas; `x` is left out for the ones that
    /// are a height alone (docs/edit-record.md §4.16).
    Anchor {
        target: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        x: Option<f64>,
        y: f64,
    },
    /// Move the part of her head that turns by the key `target` by (`x`, `y`) canvas pixels, and stretch it `wide` and `high`
    /// about its middle, as it lies at the full turn or nod `way` (docs/edit-record.md §4.17).
    Turn { target: String, way: TurnWay, x: f64, y: f64, wide: f64, high: f64 },
    /// Put the skeleton's joint `target` (`elbowL`, …: docs/format.md §5.4) at (`x`, `y`) on the canvas.
    Joint { target: String, x: f64, y: f64 },
}

impl Step {
    pub fn target(&self) -> &str {
        match self {
            Step::Remove { target }
            | Step::Recolor { target, .. }
            | Step::Order { target, .. }
            | Step::Motion { target, .. }
            | Step::Chain { target, .. }
            | Step::Add { target, .. }
            | Step::Assign { target, .. }
            | Step::Region { target, .. }
            | Step::Replace { target, .. }
            | Step::Rename { target, .. }
            | Step::Hold { target, .. }
            | Step::Arm { target, .. }
            | Step::Strands { target, .. }
            | Step::Anchor { target, .. }
            | Step::Turn { target, .. }
            | Step::Joint { target, .. } => target,
        }
    }

    /// The image the step reads from the image store, by content hash.
    pub fn image(&self) -> Option<&str> {
        match self {
            Step::Add { image, .. } | Step::Replace { image, .. } => Some(image),
            Step::Assign { mask, .. } | Step::Region { mask, .. } => Some(mask),
            _ => None,
        }
    }
}

impl EditRecord {
    /// Every image the record reads (`add`'s and `replace`'s `image`, `assign`'s and `region`'s `mask`), each once, in
    /// the order the steps first name them: what a host supplies beside it (`Images`).
    pub fn images(&self) -> Vec<&str> {
        let mut hashes: Vec<&str> = Vec::new();
        for hash in self.steps.iter().filter_map(Step::image) {
            if !hashes.contains(&hash) {
                hashes.push(hash);
            }
        }
        hashes
    }
}

#[allow(clippy::trivially_copy_pass_by_ref)] // (serde passes a reference.)
fn is_zero(value: &f64) -> bool {
    *value == 0.0
}

/// Which arm, by the side of the picture it is on, as a layer's `side`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Hand {
    L,
    R,
}

impl Hand {
    pub fn name(self) -> &'static str {
        match self {
            Hand::L => "L",
            Hand::R => "R",
        }
    }
}

/// Which of a gesture's two poses (docs/format.md §5.3.6): hanging, or as the gesture draws it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ArmPose {
    Rest,
    Raised,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ArmJoint {
    Shoulder,
    Elbow,
    Wrist,
}

/// Which of a head key's four full turns (docs/format.md §5.8).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TurnWay {
    Plus,
    Minus,
    Up,
    Down,
}

impl TurnWay {
    pub fn name(self) -> &'static str {
        match self {
            TurnWay::Plus => "plus",
            TurnWay::Minus => "minus",
            TurnWay::Up => "up",
            TurnWay::Down => "down",
        }
    }
}

/// A colour the pixels are multiplied by, and how much of it: 0 leaves them, 100 is the whole of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Tint {
    /// `#rrggbb`, lowercase.
    pub color: String,
    /// Percent, 0..=100.
    pub strength: u32,
}

impl Tint {
    /// The colour's red, green and blue; `None` when it is not written as it must be.
    pub(crate) fn rgb(&self) -> Option<[u8; 3]> {
        let hex = self.color.strip_prefix('#')?;
        if hex.len() != 6 || !hex.bytes().all(is_hex) {
            return None;
        }
        let value = u32::from_str_radix(hex, 16).ok()?;
        let [_, r, g, b] = value.to_be_bytes();
        Some([r, g, b])
    }
}

/// A moving part as `partProfile` gives it (docs/format.md §5.10), less what the package already knows: the layer and
/// its bounds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PartMotion {
    pub motion: MotionKind,
    pub anchor: [f64; 2],
    pub bone: String,
    pub material: String,
    pub stiffness: f64,
    pub weight: f64,
}

/// A strand of hair (docs/format.md §5.3.4): how far across it hangs, and from where to where down.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Strand {
    pub x: f64,
    pub root_y: f64,
    pub tip_y: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum MotionKind {
    Rigid,
    Sway,
    Dangle,
    Flutter,
}

impl MotionKind {
    pub fn name(self) -> &'static str {
        match self {
            MotionKind::Rigid => "rigid",
            MotionKind::Sway => "sway",
            MotionKind::Dangle => "dangle",
            MotionKind::Flutter => "flutter",
        }
    }
}

/// Why a record is not one this program applies. Each is about the record as a whole; a step that does not fit the
/// package is skipped instead (`Skip`).
pub(crate) fn check(record: &EditRecord) -> Result<(), String> {
    if record.record_version != RECORD_VERSION {
        return Err(format!("record version {} is not {RECORD_VERSION}", record.record_version));
    }
    let text = |value: &str, what: &str, most: usize| {
        if is_text(value, most) { Ok(()) } else { Err(format!("{what} must be text({most}) (docs/format.md §2.4)")) }
    };
    text(&record.basis.source_master_asset_id, "basis.sourceMasterAssetId", 512)?;
    for (index, step) in record.steps.iter().enumerate() {
        let at = |message: String| format!("step {index}: {message}");
        text(step.target(), "target", 512).map_err(at)?;
        match step {
            Step::Remove { .. } => {}
            Step::Recolor { hue, saturation, lightness, tint, .. } => {
                if !(-180..=180).contains(hue) {
                    return Err(at("hue must be within -180..=180".into()));
                }
                if !(-100..=100).contains(saturation) || !(-100..=100).contains(lightness) {
                    return Err(at("saturation and lightness must be within -100..=100".into()));
                }
                if let Some(tint) = tint {
                    if tint.rgb().is_none() {
                        return Err(at("tint.color must be #rrggbb, lowercase hex digits".into()));
                    }
                    if tint.strength > 100 {
                        return Err(at("tint.strength must be within 0..=100".into()));
                    }
                }
            }
            Step::Order { above, below, .. } => reference(above, below).map_err(at)?,
            Step::Motion { motion: Some(motion), .. } => check_motion(motion).map_err(at)?,
            Step::Motion { motion: None, .. } | Step::Chain { chains: None, .. } => {}
            Step::Chain { chains: Some(chains), .. } => {
                if !(1..=MAX_CHAINS).contains(&chains.len()) || !chains.iter().all(|joints| (2..=MAX_JOINTS).contains(&joints.len())) {
                    return Err(at(format!("chains must be 1 to {MAX_CHAINS}, each of 2 to {MAX_JOINTS} joints")));
                }
                if !chains.iter().flatten().flatten().all(|value| is_coordinate(*value)) {
                    return Err(at("a joint must be two coordinates".into()));
                }
            }
            Step::Add { target, label, image, x, y, mount, above, below, motion } => {
                let class = piece_class(target).filter(|class| ADDED_ROLES.contains(class) && target.contains(':'));
                let Some(class) = class else {
                    return Err(at(format!("target must be a piece id of one of {ADDED_ROLES:?} (the pieces contract)")));
                };
                text(label, "label", 64).map_err(at)?;
                hash(image, "image").map_err(at)?;
                point(*x, *y).map_err(at)?;
                let mount = Mount::read(mount).ok_or_else(|| at("mount must be a body part or a piece id".into()))?;
                if let (Some(fixed), Some(on)) = (role_group(class), mount.group())
                    && fixed != on
                {
                    return Err(at(format!("a {class} is worn on the {fixed}, not on {}", mount.name())));
                }
                reference(above, below).map_err(at)?;
                if let Some(motion) = motion {
                    check_motion(motion).map_err(at)?;
                }
            }
            Step::Assign { target, label, from, mask, x, y, mount } => {
                if piece_class(target).is_none_or(|class| !crate::EDITABLE_ROLES.contains(&class)) {
                    return Err(at("target must be a piece id, or a coarse class, of a worn or held role".into()));
                }
                text(from, "from", 512).map_err(at)?;
                hash(mask, "mask").map_err(at)?;
                point(*x, *y).map_err(at)?;
                match (label, mount) {
                    (Some(label), mount) => {
                        if !target.contains(':') {
                            return Err(at("a new piece's id is <class>:<slug>, not a coarse class".into()));
                        }
                        text(label, "label", 64).map_err(at)?;
                        if let Some(mount) = mount {
                            let mount = Mount::read(mount).ok_or_else(|| at("mount must be a body part or a piece id".into()))?;
                            let class = piece_class(target).unwrap_or("");
                            if let (Some(fixed), Some(on)) = (role_group(class), mount.group())
                                && fixed != on
                            {
                                return Err(at(format!("a {class} is worn on the {fixed}, not on {}", mount.name())));
                            }
                        }
                    }
                    (None, Some(_)) => return Err(at("mount is for a new piece (with a label)".into())),
                    (None, None) => {}
                }
            }
            Step::Region { target, layer, mask, x, y } => {
                if piece_class(target).is_none_or(|class| !crate::EDITABLE_ROLES.contains(&class)) {
                    return Err(at("target must be a piece id, or a coarse class, of a worn or held role".into()));
                }
                text(layer, "layer", 512).map_err(at)?;
                hash(mask, "mask").map_err(at)?;
                point(*x, *y).map_err(at)?;
            }
            Step::Replace { of, image, .. } => {
                hash(of, "of").map_err(at)?;
                hash(image, "image").map_err(at)?;
            }
            Step::Rename { target, label } => {
                if piece_class(target).is_none() {
                    return Err(at("target must be a piece id, or a coarse class (the pieces contract)".into()));
                }
                text(label, "label", 64).map_err(at)?;
            }
            Step::Hold { target, out, up, forward, swivel, .. } => {
                text(target, "target", 64).map_err(at)?;
                let within = |value: f64, most: f64| (-most..=most).contains(&value);
                if ![*out, *up, *forward].iter().all(|value| within(*value, MOST_OFF)) || !within(*swivel, MOST_SWIVEL) {
                    return Err(at(format!("out, up and forward must be within ±{MOST_OFF}, swivel within ±{MOST_SWIVEL}")));
                }
            }
            Step::Arm { target, x, y, .. } => {
                text(target, "target", 64).map_err(at)?;
                point(*x, *y).map_err(at)?;
            }
            Step::Strands { strands, .. } => {
                if strands.len() > MAX_STRANDS {
                    return Err(at(format!("strands must be at most {MAX_STRANDS}")));
                }
                if !strands.iter().all(|strand| [strand.x, strand.root_y, strand.tip_y].into_iter().all(is_coordinate)) {
                    return Err(at("a strand's x, rootY and tipY must be coordinates".into()));
                }
                if !strands.is_sorted_by(|left, right| left.x < right.x) || !strands.iter().all(|strand| strand.root_y < strand.tip_y) {
                    return Err(at("strands must go left to right, no two at one x, each tipY below its rootY".into()));
                }
            }
            Step::Anchor { target, x, y } => {
                let Some((_, across)) = ANCHORS.iter().find(|(name, _)| name == target) else {
                    return Err(at(format!("{target:?} is not an anchor")));
                };
                if x.is_some() != *across {
                    return Err(at(format!("{target} {} an x", if *across { "needs" } else { "takes no" })));
                }
                point(x.unwrap_or(0.0), *y).map_err(at)?;
            }
            Step::Turn { target, x, y, wide, high, .. } => {
                text(target, "target", 64).map_err(at)?;
                point(*x, *y).map_err(at)?;
                if ![wide, high].iter().all(|stretch| (LEAST_STRETCH..=MOST_STRETCH).contains(*stretch)) {
                    return Err(at(format!("wide and high must be within {LEAST_STRETCH}…{MOST_STRETCH}")));
                }
            }
            Step::Joint { target, x, y } => {
                if !is_joint(target) {
                    return Err(at("target must be a joint name (docs/format.md §5.4)".into()));
                }
                point(*x, *y).map_err(at)?;
            }
        }
    }
    Ok(())
}

fn check_motion(motion: &PartMotion) -> Result<(), String> {
    let share = |value: f64| (0.0..=1.0).contains(&value);
    if !share(motion.stiffness) || !share(motion.weight) {
        return Err("stiffness and weight must be within 0..=1".into());
    }
    if !motion.anchor.iter().all(|value| is_coordinate(*value)) {
        return Err("anchor must be two coordinates".into());
    }
    if !is_text(&motion.bone, 64) || !is_text(&motion.material, 64) {
        return Err("bone and material must be text(64) (docs/format.md §2.4)".into());
    }
    Ok(())
}

fn reference(above: &Option<String>, below: &Option<String>) -> Result<(), String> {
    match (above, below) {
        (Some(other), None) | (None, Some(other)) if is_text(other, 512) => Ok(()),
        (Some(_), None) | (None, Some(_)) => Err("above/below must be text(512) (docs/format.md §2.4)".into()),
        _ => Err("give exactly one of above and below".into()),
    }
}

/// The furthest coordinate, and the longest length, the format has room for (docs/format.md §2.4).
pub(crate) const FURTHEST: f64 = 16384.0;

/// docs/format.md §2.4 coordinate.
pub(crate) fn is_coordinate(value: f64) -> bool {
    value.is_finite() && value.abs() <= FURTHEST
}

fn point(x: f64, y: f64) -> Result<(), String> {
    if is_coordinate(x) && is_coordinate(y) { Ok(()) } else { Err("x and y must be coordinates".into()) }
}

/// A lowercase hex digit.
fn is_hex(byte: u8) -> bool {
    byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)
}

/// An image's name in the store: the SHA-256 of its PNG bytes, 64 lowercase hex digits.
fn hash(value: &str, what: &str) -> Result<(), String> {
    let hex = value.len() == 64 && value.bytes().all(is_hex);
    if hex { Ok(()) } else { Err(format!("{what} must be a SHA-256: 64 lowercase hex digits")) }
}

/// The coarse classes `add` makes a piece of: what is worn or held and the player carries rigid on what it is worn on
/// (docs/format.md §5.3.7). A brooch on a blouse is an `objects` piece mounted on the torso.
pub const ADDED_ROLES: [&str; 4] = ["headwear", "earwear", "neckwear", "objects"];

/// The group the player gives a role whatever the layer says (docs/format.md §5.3.1); `None` for `objects`, which
/// keeps the layer's own, and for roles this program does not place.
pub(crate) fn role_group(role: &str) -> Option<&'static str> {
    match role {
        "headwear" | "earwear" | "front-hair" | "back-hair" | "face" | "ears" => Some("head"),
        "neckwear" | "topwear" | "bottomwear" | "legwear" | "footwear" | "handwear" | "neck" => Some("body"),
        _ => None,
    }
}

/// The classes of pieces (docs/format.md §5.14.1): the roles of what is worn or held, and `skin`, skin a garment's
/// layer was drawn over and taken out of it.
pub const PIECE_CLASSES: [&str; 11] =
    ["headwear", "eyewear", "earwear", "neckwear", "topwear", "bottomwear", "handwear", "legwear", "footwear", "objects", "skin"];

/// A piece id's class (docs/format.md §5.14.1): `<class>:<slug>` with an optional `@l`/`@r`, or a class alone. The
/// slug is `[a-z0-9]+(-[a-z0-9]+)*`, at most 32 characters, its last segment neither all digits nor one of the
/// suffixes the player's role resolution strips (docs/format.md §5.3.1).
pub fn piece_class(id: &str) -> Option<&str> {
    let Some((class, rest)) = id.split_once(':') else {
        return PIECE_CLASSES.contains(&id).then_some(id);
    };
    if !PIECE_CLASSES.contains(&class) {
        return None;
    }
    let slug = rest.strip_suffix("@l").or_else(|| rest.strip_suffix("@r")).unwrap_or(rest);
    let segments: Vec<&str> = slug.split('-').collect();
    let well_formed = !slug.is_empty()
        && slug.len() <= 32
        && segments.iter().all(|segment| !segment.is_empty() && segment.bytes().all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit()));
    let last = segments[segments.len() - 1];
    let stripped = last.bytes().all(|byte| byte.is_ascii_digit())
        || ["l", "r", "left", "right", "top", "bottom", "lining", "copy"].contains(&last);
    (well_formed && !stripped).then_some(class)
}

/// The side a piece id names (`@l`, `@r`) as a layer's `side`.
pub(crate) fn piece_side(id: &str) -> Option<&'static str> {
    if id.ends_with("@l") {
        Some("L")
    } else if id.ends_with("@r") {
        Some("R")
    } else {
        None
    }
}

/// What an added piece follows (docs/format.md §5.3.7): a part of the body, or a piece.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mount<'a> {
    /// The layers of a role (`roles`, in order of preference), of the given side or of none.
    Body { name: &'a str, roles: &'static [&'static str], side: Option<&'static str> },
    /// The layers of a piece, or of a coarse class not split into pieces (docs/edit-record.md §2).
    Piece(&'a str),
}

/// The body parts a piece is mounted on, as the pieces contract lists them, and the roles of the layers that are each.
pub(crate) const BODY_MOUNTS: [(&str, &[&str], Option<&str>); 14] = [
    ("front-hair", &["front-hair"], None),
    ("back-hair", &["back-hair"], None),
    ("face", &["face"], None),
    ("ears@l", &["ears"], Some("L")),
    ("ears@r", &["ears"], Some("R")),
    ("neck", &["neck"], None),
    ("torso", &["topwear"], None),
    ("waist", &["bottomwear", "topwear"], None),
    ("handwear@l", &["handwear"], Some("L")),
    ("handwear@r", &["handwear"], Some("R")),
    ("legwear@l", &["legwear"], Some("L")),
    ("legwear@r", &["legwear"], Some("R")),
    ("footwear@l", &["footwear"], Some("L")),
    ("footwear@r", &["footwear"], Some("R")),
];

impl<'a> Mount<'a> {
    pub(crate) fn read(value: &'a str) -> Option<Mount<'a>> {
        if let Some((_, roles, side)) = BODY_MOUNTS.iter().find(|(name, _, _)| *name == value) {
            return Some(Mount::Body { name: value, roles, side: *side });
        }
        piece_class(value).map(|_| Mount::Piece(value))
    }

    pub(crate) fn name(&self) -> &'a str {
        match self {
            Mount::Body { name, .. } => name,
            Mount::Piece(id) => id,
        }
    }

    /// The group of what it is: a body part's own; a piece's is the package's to say.
    pub(crate) fn group(&self) -> Option<&'static str> {
        match self {
            Mount::Body { roles, .. } => role_group(roles[0]),
            Mount::Piece(_) => None,
        }
    }
}

/// Whether an `add` step (or an `assign` making a new piece) takes `mount` for a piece of `class`: a mount it reads
/// (docs/edit-record.md §4.5), worn where a piece of that class is.
pub fn mount_fits(class: &str, mount: &str) -> bool {
    Mount::read(mount).is_some_and(|mount| match (role_group(class), mount.group()) {
        (Some(fixed), Some(on)) => fixed == on,
        _ => true,
    })
}

/// docs/format.md §5.4: `nose`, and each of these followed by `L` or `R`.
pub(crate) fn is_joint(name: &str) -> bool {
    const SIDED: [&str; 11] = ["eye", "ear", "shoulder", "elbow", "wrist", "hip", "knee", "ankle", "bigToe", "smallToe", "heel"];
    name == "nose" || name.strip_suffix('L').or_else(|| name.strip_suffix('R')).is_some_and(|base| SIDED.contains(&base))
}

/// docs/format.md §2.4 text(n): at most `most` UTF-16 code units, and not empty once ECMAScript's `trim()` has taken
/// its white space and line terminators off both ends.
pub(crate) fn is_text(value: &str, most: usize) -> bool {
    let space = |character: char| {
        matches!(character, '\u{9}' | '\u{a}' | '\u{b}' | '\u{c}' | '\u{d}' | '\u{20}' | '\u{a0}' | '\u{1680}'
            | '\u{2000}'..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}' | '\u{feff}')
    };
    value.encode_utf16().count() <= most && !value.trim_matches(space).is_empty()
}
