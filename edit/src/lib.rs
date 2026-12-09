//! Applies an edit record to a figure package (docs/edit-record.md): the old package and the record in, the new
//! package out. Every host saves an edited figure through this one program, so the same record on the same package
//! makes the same bytes wherever it runs.
//!
//! It changes the playback (`anime25dPlayback` in the manifest) and the atlas's pixels in place; it does not move cuts
//! in the atlas, so the rest of the manifest (its parts' texture coordinates included) stays true and is kept as it
//! was. Naming the result (the package id) is the host's.

mod atlas;
mod recolor;
mod record;

use serde::Serialize;
use serde_json::{Map, Number, Value};

pub use record::{Basis, EditRecord, MotionKind, PartMotion, RECORD_VERSION, Step};

/// The roles a record may change: what is worn or held, not the body. `handwear` is the arm and hand itself.
pub const EDITABLE_ROLES: [&str; 8] =
    ["headwear", "earwear", "neckwear", "topwear", "bottomwear", "legwear", "footwear", "objects"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditError {
    /// The manifest is not JSON with a playback of layers.
    Manifest(String),
    /// The atlas is not the PNG the format stores.
    Atlas(String),
    /// The record is not one this program applies (its version, or a value out of bounds).
    Record(String),
    /// The record was made on another portrait (`basis`): it no longer applies and is not replayed.
    Basis,
}

impl std::fmt::Display for EditError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            EditError::Manifest(message) => write!(f, "manifest: {message}"),
            EditError::Atlas(message) => write!(f, "atlas: {message}"),
            EditError::Record(message) => write!(f, "record: {message}"),
            EditError::Basis => write!(f, "the record was made on another portrait"),
        }
    }
}

impl std::error::Error for EditError {}

/// What became of one step.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "status", content = "reason", rename_all = "kebab-case")]
pub enum Outcome {
    Done,
    Skipped(Skip),
}

/// Why a step that fits the record did not fit the package. A host shows it beside the step; the step stays in the
/// record until someone clears it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Skip {
    /// No layer is that piece (it was taken off, or the outfit was split again without it).
    TargetMissing,
    /// The target's layers include one that is not worn or held (`EDITABLE_ROLES`).
    NotEditable,
    /// Another layer is cut from the same atlas pixels, so changing them would change it too.
    SharedCut,
    /// `above` or `below` names no layer, or names the target itself.
    ReferenceMissing,
    /// Taking it off would leave no layers.
    WouldEmpty,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Edited {
    /// The new manifest, compact JSON, keys in the order they came.
    pub manifest: Vec<u8>,
    /// The new atlas; `None` when no step touched a pixel, and the old atlas's bytes stand.
    pub atlas: Option<Vec<u8>>,
    /// One outcome per step, in order.
    pub outcomes: Vec<Outcome>,
}

/// Applies `record` to the package (`manifest`, the manifest's JSON with the playback inside; `atlas`, its PNG).
pub fn apply(manifest: &[u8], atlas: &[u8], record: &EditRecord) -> Result<Edited, EditError> {
    record::check(record).map_err(EditError::Record)?;
    let mut manifest: Value = serde_json::from_slice(manifest).map_err(|error| EditError::Manifest(error.to_string()))?;
    let source = manifest.get("sourceMasterAssetId").and_then(Value::as_str);
    if source != Some(record.basis.source_master_asset_id.as_str()) {
        return Err(EditError::Basis);
    }
    let playback = manifest
        .get_mut("anime25dPlayback")
        .and_then(Value::as_object_mut)
        .ok_or_else(|| EditError::Manifest("no anime25dPlayback object".into()))?;
    let layer_count = playback.get("layers").and_then(Value::as_array).map(|layers| layers.len());
    let all_records = playback
        .get("layers")
        .and_then(Value::as_array)
        .is_some_and(|layers| layers.iter().all(|layer| layer.get("name").and_then(Value::as_str).is_some()));
    if layer_count.is_none_or(|count| count == 0) || !all_records {
        return Err(EditError::Manifest("anime25dPlayback.layers must be layers with names".into()));
    }
    let mut pixels: Option<atlas::Atlas> = None;
    let mut touched = false;
    let mut outcomes = Vec::with_capacity(record.steps.len());
    for step in &record.steps {
        let outcome = match step {
            Step::Remove { target } => remove(playback, target),
            Step::Recolor { target, hue, saturation, lightness } => {
                let by = recolor::Shift { hue: *hue, saturation: *saturation, lightness: *lightness };
                let outcome = recolor(playback, target, by, &mut pixels, atlas)?;
                touched |= outcome == Outcome::Done;
                outcome
            }
            Step::Order { target, above, below } => order(playback, target, above.as_deref(), below.as_deref()),
            Step::Motion { target, motion } => set_motion(playback, target, motion.as_ref()),
        };
        outcomes.push(outcome);
    }
    let manifest = serde_json::to_vec(&manifest).map_err(|error| EditError::Manifest(error.to_string()))?;
    let atlas = pixels.filter(|_| touched).map(|pixels| atlas::write(&pixels)).transpose().map_err(EditError::Atlas)?;
    Ok(Edited { manifest, atlas, outcomes })
}

fn layers(playback: &Map<String, Value>) -> &Vec<Value> {
    playback["layers"].as_array().expect("checked in apply")
}

fn layers_mut(playback: &mut Map<String, Value>) -> &mut Vec<Value> {
    playback.get_mut("layers").and_then(Value::as_array_mut).expect("checked in apply")
}

fn field<'a>(layer: &'a Value, key: &str) -> Option<&'a str> {
    layer.get(key).and_then(Value::as_str)
}

/// Whether `layer` is (part of) `target`: the piece it names; a layer named the target or one of its sub-layers
/// (`<target>.<sub>`); or, for a layer that names no piece, its coarse class (its role).
pub fn is_target(layer: &Value, target: &str) -> bool {
    let name = field(layer, "name").unwrap_or("");
    let named = name == target || name.strip_prefix(target).is_some_and(|rest| rest.starts_with('.'));
    match field(layer, "piece") {
        Some(piece) => piece == target || named,
        None => named || field(layer, "role") == Some(target),
    }
}

fn targets(playback: &Map<String, Value>, target: &str) -> Vec<usize> {
    layers(playback).iter().enumerate().filter(|(_, layer)| is_target(layer, target)).map(|(index, _)| index).collect()
}

/// The target's layers, when there are any and every one is worn or held.
fn editable(playback: &Map<String, Value>, target: &str) -> Result<Vec<usize>, Skip> {
    let found = targets(playback, target);
    if found.is_empty() {
        return Err(Skip::TargetMissing);
    }
    let worn = |index: &usize| field(&layers(playback)[*index], "role").is_some_and(|role| EDITABLE_ROLES.contains(&role));
    if found.iter().all(worn) { Ok(found) } else { Err(Skip::NotEditable) }
}

fn remove(playback: &mut Map<String, Value>, target: &str) -> Outcome {
    let found = match editable(playback, target) {
        Ok(found) => found,
        Err(skip) => return Outcome::Skipped(skip),
    };
    if found.len() == layers(playback).len() {
        return Outcome::Skipped(Skip::WouldEmpty);
    }
    let names: Vec<String> = found.iter().map(|index| field(&layers(playback)[*index], "name").unwrap_or("").to_owned()).collect();
    let mut index = 0;
    layers_mut(playback).retain(|_| {
        let keep = !found.contains(&index);
        index += 1;
        keep
    });
    // Its moving parts: the ones drawn in a layer that is gone.
    if let Some(parts) = playback.get_mut("partProfile").and_then(|profile| profile.get_mut("parts")).and_then(Value::as_array_mut) {
        parts.retain(|part| field(part, "layer").is_none_or(|layer| !names.iter().any(|name| name == layer)));
    }
    // Its own turn keys and its entry in the piece table, when it is a piece (a coarse class's keys are shared).
    if target.contains(':') {
        for keys in ["turnKeyforms", "bodyTurnKeyforms"] {
            if let Some(keys) = playback.get_mut(keys).and_then(Value::as_object_mut) {
                keys.shift_remove(target);
            }
        }
        if let Some(pieces) = playback.get_mut("pieces").and_then(|table| table.get_mut("pieces")).and_then(Value::as_array_mut) {
            pieces.retain(|piece| field(piece, "id") != Some(target));
        }
    }
    Outcome::Done
}

fn cut_of(layer: &Value, width: u32, height: u32) -> Option<[u32; 4]> {
    let share = |key: &str| layer.get("atlas")?.get(key)?.as_f64();
    Some(atlas::cut([share("x")?, share("y")?, share("w")?, share("h")?], width, height))
}

fn recolor(
    playback: &mut Map<String, Value>,
    target: &str,
    by: recolor::Shift,
    pixels: &mut Option<atlas::Atlas>,
    png: &[u8],
) -> Result<Outcome, EditError> {
    let found = match editable(playback, target) {
        Ok(found) => found,
        Err(skip) => return Ok(Outcome::Skipped(skip)),
    };
    if pixels.is_none() {
        *pixels = Some(atlas::read(png).map_err(EditError::Atlas)?);
    }
    let image = pixels.as_mut().expect("read above");
    let (width, height) = (image.width, image.height);
    let all = layers(playback);
    let mut cuts = Vec::with_capacity(found.len());
    for index in &found {
        cuts.push(cut_of(&all[*index], width, height).ok_or_else(|| EditError::Manifest(format!("layer {index} has no atlas cut")))?);
    }
    for (index, layer) in all.iter().enumerate() {
        if found.contains(&index) {
            continue;
        }
        let other = cut_of(layer, width, height).ok_or_else(|| EditError::Manifest(format!("layer {index} has no atlas cut")))?;
        if cuts.iter().any(|cut| atlas::overlaps(*cut, other)) {
            return Ok(Outcome::Skipped(Skip::SharedCut));
        }
    }
    let [x0, y0, x1, y1] = cuts.iter().fold([u32::MAX, u32::MAX, 0, 0], |[a, b, c, d], cut| {
        [a.min(cut[0]), b.min(cut[1]), c.max(cut[2]), d.max(cut[3])]
    });
    for y in y0..y1 {
        for x in x0..x1 {
            // Once per pixel, however many of the target's cuts cover it.
            if !cuts.iter().any(|cut| x >= cut[0] && x < cut[2] && y >= cut[1] && y < cut[3]) {
                continue;
            }
            let at = (y as usize * width as usize + x as usize) * 4;
            if image.pixels[at + 3] == 0 {
                continue;
            }
            let [r, g, b] = recolor::shift([image.pixels[at], image.pixels[at + 1], image.pixels[at + 2]], by);
            image.pixels[at..at + 3].copy_from_slice(&[r, g, b]);
        }
    }
    Ok(Outcome::Done)
}

fn z_of(layer: &Value, index: usize) -> f64 {
    layer.get("z").and_then(Value::as_f64).unwrap_or(index as f64)
}

fn order(playback: &mut Map<String, Value>, target: &str, above: Option<&str>, below: Option<&str>) -> Outcome {
    let found = match editable(playback, target) {
        Ok(found) => found,
        Err(skip) => return Outcome::Skipped(skip),
    };
    let reference = above.or(below).expect("checked in record::check");
    let others = targets(playback, reference);
    if others.is_empty() || others.iter().any(|index| found.contains(index)) {
        return Outcome::Skipped(Skip::ReferenceMissing);
    }
    let all = layers_mut(playback);
    let moved: Vec<Value> = found.iter().map(|index| all[*index].clone()).collect();
    let mut index = 0;
    all.retain(|_| {
        let keep = !found.contains(&index);
        index += 1;
        keep
    });
    // Where the reference's layers are now, with the target out of the list.
    let rest: Vec<usize> = all.iter().enumerate().filter(|(_, layer)| is_target(layer, reference)).map(|(index, _)| index).collect();
    let at = if above.is_some() { rest[rest.len() - 1] + 1 } else { rest[0] };
    let count = moved.len();
    let had_z = moved.iter().any(|layer| layer.get("z").is_some());
    all.splice(at..at, moved);
    // The player compares stacking by `z` (docs/format.md §5.3), so the moved layers take places between their new
    // neighbours'. Layers that gave none keep giving none.
    if had_z {
        let low = if at == 0 { z_of(&all[at + count], at + count) - 1.0 } else { z_of(&all[at - 1], at - 1) };
        let high = if at + count < all.len() { z_of(&all[at + count], at + count) } else { low + count as f64 + 1.0 };
        for step in 0..count {
            let z = low + (high - low) * (step + 1) as f64 / (count + 1) as f64;
            if let (Some(layer), Some(z)) = (all[at + step].as_object_mut(), Number::from_f64(z)) {
                layer.insert("z".into(), Value::Number(z));
            }
        }
    }
    Outcome::Done
}

fn set_motion(playback: &mut Map<String, Value>, target: &str, motion: Option<&PartMotion>) -> Outcome {
    let found = match editable(playback, target) {
        Ok(found) => found,
        Err(skip) => return Outcome::Skipped(skip),
    };
    let all = layers(playback);
    let names: Vec<String> = found.iter().map(|index| field(&all[*index], "name").unwrap_or("").to_owned()).collect();
    let first = &all[found[0]];
    let rect = ["x", "y", "w", "h"].map(|key| first.get(key).and_then(Value::as_f64).unwrap_or(0.0));
    let profile = playback.entry("partProfile").or_insert_with(|| {
        serde_json::json!({ "version": 1, "source": "none", "parts": [] })
    });
    let Some(parts) = profile.get_mut("parts").and_then(Value::as_array_mut) else {
        return Outcome::Skipped(Skip::TargetMissing);
    };
    let mine = |part: &Value| field(part, "layer").is_some_and(|layer| names.iter().any(|name| name == layer));
    let Some(motion) = motion else {
        parts.retain(|part| !mine(part));
        return Outcome::Done;
    };
    let number = |value: f64| Number::from_f64(value).map_or(Value::Null, Value::Number);
    let fields = [
        ("anchor", Value::Array(motion.anchor.iter().map(|value| number(*value)).collect())),
        ("bone", Value::String(motion.bone.clone())),
        ("motion", Value::String(motion.motion.name().into())),
        ("material", Value::String(motion.material.clone())),
        ("stiffness", number(motion.stiffness)),
        ("weight", number(motion.weight)),
    ];
    let mut any = false;
    for part in parts.iter_mut().filter(|part| mine(part)) {
        if let Some(part) = part.as_object_mut() {
            for (key, value) in &fields {
                part.insert((*key).into(), value.clone());
            }
            any = true;
        }
    }
    if !any {
        // A part of its own: the whole layer is the part.
        let mut part = Map::new();
        part.insert("name".into(), Value::String(target.into()));
        part.insert("layer".into(), Value::String(names[0].clone()));
        part.insert("separate".into(), Value::Bool(true));
        let [x, y, w, h] = rect;
        part.insert("box".into(), Value::Array([x, y, x + w, y + h].into_iter().map(number).collect()));
        for (key, value) in fields {
            part.insert(key.into(), value);
        }
        parts.push(Value::Object(part));
    }
    Outcome::Done
}

#[cfg(test)]
mod tests;
