//! What her rig can show (`RigAssetCapabilities`, anime25dCapabilities.ts, rigStateSummary.ts): a
//! directed control plays only if her drawings have what it needs (a cry needs crying eyes, a
//! laugh the laughing mouth, a torso turn her torso's volume), as the Mac's directed pose and
//! acting gate them. Without, the control is left alone instead of fading out eyes she has for
//! eyes she has not.

use std::collections::BTreeSet;

use serde::Deserialize;

use crate::package::Playback;

/// A part of the package (`parts`): which slot it fills, and as which variant.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Part {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub slot: Option<String>,
    #[serde(default)]
    pub variant: Option<String>,
}

/// One layer as the capabilities read it: the package's parts, then the playback's layers.
struct Entry<'a> {
    id: &'a str,
    role: Option<&'a str>,
    side: Option<&'a str>,
    slot: Option<&'a str>,
    variant: Option<&'a str>,
}

/// `RigAssetCapabilities.has`.
fn has(capability: &str, layers: &[Entry]) -> bool {
    let layer = |name: &str| {
        let prefixed = format!("a25d-{name}");
        layers.iter().any(|l| {
            l.role == Some(name) || [name, prefixed.as_str()].iter().any(|n| l.id == *n || l.id.strip_prefix(n).is_some_and(|rest| rest.starts_with('-')))
        })
    };
    let side = |role: &str, side: &str| layers.iter().any(|l| l.role == Some(role) && l.side == Some(side)) || layer(&format!("{role}-{side}"));
    let variant = |slot: &str, variant: &str| layers.iter().any(|l| l.slot == Some(slot) && l.variant == Some(variant));
    let eyes = |name: &str| variant("eye-left", name) && variant("eye-right", name);
    match capability {
        "music-notes" => layer("accent-music-notes"),
        "question-mark" => layer("accent-question"),
        "sleep-z" => layer("accent-sleep"),
        "sparkles" => layer("accent-sparkle"),
        "blush" => layer("accent-blush"),
        "separate-face" => layer("face"),
        "independent-eyes" => eyes("open"),
        "blink" => eyes("closed"),
        "dizzy-eye-variant" => eyes("dizzy"),
        "squeeze-eye-variant" => eyes("squeeze"),
        "cry-eye-variant" => eyes("cry"),
        "silly-eye-variant" => eyes("silly"),
        "lovestruck-heart-pupils" => side("lovestruck-heart", "left") && side("lovestruck-heart", "right"),
        "lovestruck-face-effects" => layer("lovestruck-face-effect") && layer("lovestruck-drool"),
        "cry-mouth-variant" => variant("mouth", "cry"),
        "maniac-mouth-variant" => variant("mouth", "maniac"),
        "silly-mouth-variant" => variant("mouth", "silly"),
        "mouth-shapes" => ["closed", "open", "wide", "round", "narrow"].iter().all(|v| variant("mouth", v)),
        "separate-front-hair" => layer("front-hair"),
        // Hair drawn all in front of the shoulders leaves none behind the head to separate (35a14e1ab).
        "separate-back-hair" => layer("back-hair") || layer("front-hair"),
        "separate-topwear" => layer("topwear"),
        "rigid-left-arm-fragment" => side("handwear", "left"),
        "rigid-right-arm-fragment" => side("handwear", "right"),
        _ => false,
    }
}

/// What she can show (`semantic`, then `bound` as `RigSceneMotion` gives it the directed pose):
/// head and body always, her torso's volume when her shell and torso turn, her arms when the
/// director may move them (`arms`, `L` and `R`), and what her drawings have.
pub fn capabilities(playback: &Playback, arms: &[&str]) -> BTreeSet<String> {
    let side = |s: &Option<String>| match s.as_deref() {
        Some("L") => Some("left"),
        Some("R") => Some("right"),
        _ => None,
    };
    let entries: Vec<Entry> = playback
        .parts
        .iter()
        .map(|p| Entry { id: &p.id, role: None, side: None, slot: p.slot.as_deref(), variant: p.variant.as_deref() })
        .chain(playback.layers.iter().map(|l| Entry { id: &l.name, role: Some(&l.role), side: side(&l.side), slot: None, variant: None }))
        .collect();
    const MAPPING: [(&str, &str); 17] = [
        ("music-notes", "music-notes"),
        ("question-mark", "question-mark"),
        ("sleep-z", "sleep-z"),
        ("sparkles", "sparkles"),
        ("blush", "blush"),
        ("blink", "blink"),
        ("independent-eyes", "independent-eyes"),
        ("dizzy-eye-variant", "dizzy-eye"),
        ("squeeze-eye-variant", "squeeze-eye"),
        ("cry-eye-variant", "cry-eye"),
        ("silly-eye-variant", "silly-eye"),
        ("lovestruck-heart-pupils", "lovestruck"),
        ("lovestruck-face-effects", "lovestruck"),
        ("cry-mouth-variant", "cry-mouth"),
        ("maniac-mouth-variant", "maniac-mouth"),
        ("silly-mouth-variant", "silly-mouth"),
        ("mouth-shapes", "mouth-shapes"),
    ];
    let mut result: BTreeSet<String> = MAPPING.iter().filter(|(internal, _)| has(internal, &entries)).map(|(_, name)| name.to_string()).collect();
    result.insert("head-body".into());
    let shell = playback.shell_profile.as_ref();
    let torso = shell.and_then(|s| s.torso.as_ref());
    if shell.is_some_and(|s| s.enabled && s.blend > 0.0) && torso.is_some_and(|t| t.enabled && t.blend > 0.0) {
        result.insert("torso-volume".into());
    }
    for (side, name) in [("L", "left-arm"), ("R", "right-arm")] {
        if arms.contains(&side) {
            result.insert(name.into());
        }
    }
    // A drawn gesture arm, by the side of the picture it raises (`left-hand-wave`), when her
    // package carries one (`playbackBodyCapabilities`).
    for layer in &playback.layers {
        let (Some(variant), Some(side)) = (&layer.arm_variant, side(&layer.side)) else { continue };
        if crate::gesture::GESTURES.contains(&variant.gesture.as_str()) {
            result.insert(format!("{side}-hand-{}", variant.gesture));
        }
    }
    result
}
