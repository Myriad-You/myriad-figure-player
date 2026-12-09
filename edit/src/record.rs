//! The edit record: what was changed on one outfit's figure, step by step (docs/edit-record.md).

use serde::{Deserialize, Serialize};

/// The record's own version. Raised when a step is renamed or removed, or a step's meaning changes; a new kind of step
/// raises it too, so a program that does not know a step refuses the record instead of skipping what it was asked.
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
    /// Shift the piece's colours in hue, saturation and lightness (docs/edit-record.md §4.2).
    Recolor { target: String, hue: i32, saturation: i32, lightness: i32 },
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
}

impl Step {
    pub fn target(&self) -> &str {
        match self {
            Step::Remove { target }
            | Step::Recolor { target, .. }
            | Step::Order { target, .. }
            | Step::Motion { target, .. } => target,
        }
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
            Step::Recolor { hue, saturation, lightness, .. } => {
                if !(-180..=180).contains(hue) {
                    return Err(at("hue must be within -180..=180".into()));
                }
                if !(-100..=100).contains(saturation) || !(-100..=100).contains(lightness) {
                    return Err(at("saturation and lightness must be within -100..=100".into()));
                }
            }
            Step::Order { above, below, .. } => match (above, below) {
                (Some(other), None) | (None, Some(other)) => text(other, "above/below", 512).map_err(at)?,
                _ => return Err(at("give exactly one of above and below".into())),
            },
            Step::Motion { motion: Some(motion), .. } => {
                let share = |value: f64| (0.0..=1.0).contains(&value);
                let coordinate = |value: f64| value.is_finite() && value.abs() <= 16384.0;
                if !share(motion.stiffness) || !share(motion.weight) {
                    return Err(at("stiffness and weight must be within 0..=1".into()));
                }
                if !motion.anchor.iter().all(|value| coordinate(*value)) {
                    return Err(at("anchor must be two coordinates".into()));
                }
                text(&motion.bone, "bone", 64).map_err(at)?;
                text(&motion.material, "material", 64).map_err(at)?;
            }
            Step::Motion { motion: None, .. } => {}
        }
    }
    Ok(())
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
