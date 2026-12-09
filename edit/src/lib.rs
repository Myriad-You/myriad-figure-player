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
    /// The target's layers include one that is not worn or held (`EDITABLE_ROLES`, or a body piece).
    NotEditable,
    /// Another layer is cut from the same atlas pixels, so changing them would change it too.
    SharedCut,
    /// `above` or `below` names no layer, or names the target itself.
    ReferenceMissing,
    /// Taking it off would leave no layers.
    WouldEmpty,
    /// Its new stacking place would fall outside the coordinates the format allows.
    OutOfRange,
    /// A new moving part would pass the most `partProfile` holds (`MAX_PARTS`).
    TooManyParts,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Edited {
    /// The new manifest, compact JSON, every object's keys in sorted order.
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
    carry(playback, record)?;
    let manifest = serde_json::to_vec(&sorted(manifest)).map_err(|error| EditError::Manifest(error.to_string()))?;
    let atlas = pixels.filter(|_| touched).map(|pixels| atlas::write(&pixels)).transpose().map_err(EditError::Atlas)?;
    Ok(Edited { manifest, atlas, outcomes })
}

/// The package keeps what was asked of it (`editRecord` in the playback): the steps of the record it was made with,
/// after those of the one its source carried. Building the figure again applies that to the new package; an editor
/// shows it. Skipped steps are kept too: they wait until someone clears them (docs/edit-record.md §3).
fn carry(playback: &mut Map<String, Value>, record: &EditRecord) -> Result<(), EditError> {
    let mut steps = match playback.get("editRecord") {
        None => Vec::new(),
        Some(earlier) => {
            let earlier: EditRecord = serde_json::from_value(earlier.clone())
                .map_err(|error| EditError::Manifest(format!("editRecord: {error}")))?;
            record::check(&earlier).map_err(|error| EditError::Manifest(format!("editRecord: {error}")))?;
            if earlier.basis != record.basis {
                return Err(EditError::Manifest("editRecord was made on another portrait".into()));
            }
            earlier.steps
        }
    };
    steps.extend(record.steps.iter().cloned());
    if steps.is_empty() {
        return Ok(());
    }
    let carried = EditRecord { record_version: RECORD_VERSION, basis: record.basis.clone(), steps };
    let carried = serde_json::to_value(&carried).map_err(|error| EditError::Manifest(error.to_string()))?;
    playback.insert("editRecord".into(), carried);
    Ok(())
}

/// The value with every object's keys in the byte order of their UTF-8, at every depth. serde_json writes a map in
/// its own order: sorted by default, but in insertion order when any crate in a host's build switches on its
/// `preserve_order`. Inserting the keys sorted gives the same bytes either way.
fn sorted(value: Value) -> Value {
    match value {
        Value::Object(map) => {
            let mut entries: Vec<(String, Value)> = map.into_iter().collect();
            entries.sort_by(|(a, _), (b, _)| a.as_bytes().cmp(b.as_bytes()));
            Value::Object(entries.into_iter().map(|(key, value)| (key, sorted(value))).collect())
        }
        Value::Array(items) => Value::Array(items.into_iter().map(sorted).collect()),
        other => other,
    }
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

/// The first playback version whose layers may name a piece (`piece`) and that carries a piece table (`pieces`).
/// Before it those fields mean nothing (docs/format.md §2.5), and a layer is found by its name or role alone.
pub const PIECES_VERSION: u64 = 9;

fn has_pieces(playback: &Map<String, Value>) -> bool {
    playback.get("version").and_then(Value::as_u64).is_some_and(|version| version >= PIECES_VERSION)
}

/// The piece a layer names, on a playback that has pieces.
fn piece_of(layer: &Value, pieces: bool) -> Option<&str> {
    if pieces { field(layer, "piece") } else { None }
}

/// Whether `layer` is (part of) `target`: the piece it names; a layer named the target or one of its sub-layers
/// (`<target>.<sub>`); or, for a layer that names no piece, its coarse class (its role). `pieces`: whether the
/// playback has pieces (`PIECES_VERSION`).
pub fn is_target(layer: &Value, target: &str, pieces: bool) -> bool {
    let name = field(layer, "name").unwrap_or("");
    let named = name == target || name.strip_prefix(target).is_some_and(|rest| rest.starts_with('.'));
    match piece_of(layer, pieces) {
        Some(piece) => piece == target || named,
        None => named || field(layer, "role") == Some(target),
    }
}

fn targets(playback: &Map<String, Value>, target: &str) -> Vec<usize> {
    let pieces = has_pieces(playback);
    layers(playback).iter().enumerate().filter(|(_, layer)| is_target(layer, target, pieces)).map(|(index, _)| index).collect()
}

/// The piece table's entry for `id`.
fn piece_entry<'a>(playback: &'a Map<String, Value>, id: &str) -> Option<&'a Value> {
    playback.get("pieces")?.get("pieces")?.as_array()?.iter().find(|piece| field(piece, "id") == Some(id))
}

/// The target's layers, when there are any and every one is worn or held: of an editable role, and not of a piece the
/// table calls part of the body (skin left in a garment's coarse layer).
fn editable(playback: &Map<String, Value>, target: &str) -> Result<Vec<usize>, Skip> {
    let found = targets(playback, target);
    if found.is_empty() {
        return Err(Skip::TargetMissing);
    }
    let pieces = has_pieces(playback);
    let worn = |index: &usize| {
        let layer = &layers(playback)[*index];
        let role = field(layer, "role").is_some_and(|role| EDITABLE_ROLES.contains(&role));
        let body = piece_of(layer, pieces)
            .and_then(|piece| piece_entry(playback, piece))
            .is_some_and(|entry| field(entry, "kind") == Some("body"));
        role && !body
    };
    if found.iter().all(worn) { Ok(found) } else { Err(Skip::NotEditable) }
}

fn without(list: &mut Vec<Value>, drop: &[usize]) {
    let mut index = 0;
    list.retain(|_| {
        let keep = !drop.contains(&index);
        index += 1;
        keep
    });
}

fn remove(playback: &mut Map<String, Value>, target: &str) -> Outcome {
    let found = match editable(playback, target) {
        Ok(found) => found,
        Err(skip) => return Outcome::Skipped(skip),
    };
    if found.len() == layers(playback).len() {
        return Outcome::Skipped(Skip::WouldEmpty);
    }
    let pieces = has_pieces(playback);
    let all = layers(playback);
    let names: Vec<String> = found.iter().map(|index| field(&all[*index], "name").unwrap_or("").to_owned()).collect();
    // Its own turn keys and table entry go only when it is a piece some removed layer names: a coarse class's keys,
    // and a family that merely shares the target's spelling, belong to what else is drawn.
    let own_piece = found.iter().any(|index| piece_of(&all[*index], pieces) == Some(target));
    without(layers_mut(playback), &found);
    if let Some(parts) = playback.get_mut("partProfile").and_then(|profile| profile.get_mut("parts")).and_then(Value::as_array_mut) {
        parts.retain(|part| field(part, "layer").is_none_or(|layer| !names.iter().any(|name| name == layer)));
    }
    if own_piece {
        for keys in ["turnKeyforms", "bodyTurnKeyforms"] {
            if let Some(keys) = playback.get_mut(keys).and_then(Value::as_object_mut) {
                keys.remove(target);
            }
        }
        if let Some(table) = playback.get_mut("pieces").and_then(|table| table.get_mut("pieces")).and_then(Value::as_array_mut) {
            table.retain(|piece| field(piece, "id") != Some(target));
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
    let cut = |index: usize| cut_of(&all[index], width, height).ok_or_else(|| EditError::Manifest(format!("layer {index} has no atlas cut")));
    let cuts = found.iter().map(|index| cut(*index)).collect::<Result<Vec<_>, _>>()?;
    for index in (0..all.len()).filter(|index| !found.contains(index)) {
        let other = cut(index)?;
        if cuts.iter().any(|mine| atlas::overlaps(*mine, other)) {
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

/// A layer's place in the stacking the player compares: its `z`, or its index where it gives none (docs/format.md
/// §5.3).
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
    let pieces = has_pieces(playback);
    let mut all = layers(playback).clone();
    let moved: Vec<Value> = found.iter().map(|index| all[*index].clone()).collect();
    without(&mut all, &found);
    // The reference's layers and their stacking, with the target out of the list.
    let rest: Vec<usize> = all.iter().enumerate().filter(|(_, layer)| is_target(layer, reference, pieces)).map(|(index, _)| index).collect();
    let stacked: Vec<f64> = rest.iter().map(|index| z_of(&all[*index], *index)).collect();
    let count = moved.len();
    let (at, low, high) = if above.is_some() {
        let at = rest[rest.len() - 1] + 1;
        let low = stacked.iter().copied().fold(f64::MIN, f64::max);
        let next = all.get(at).map(|layer| z_of(layer, at + count)).filter(|next| *next > low);
        (at, low, next.unwrap_or(low + 1.0))
    } else {
        let at = rest[0];
        let high = stacked.iter().copied().fold(f64::MAX, f64::min);
        let before = at.checked_sub(1).map(|index| z_of(&all[index], index)).filter(|before| *before < high);
        (at, before.unwrap_or(high - 1.0), high)
    };
    // The moved layers take places evenly between: over every layer of `above` (under every layer of `below`) and
    // under (over) the neighbour they now meet, so the player's comparisons agree with the drawing order.
    let places: Vec<f64> = (0..count).map(|step| low + (high - low) * (step + 1) as f64 / (count + 1) as f64).collect();
    if places.iter().any(|z| !z.is_finite() || z.abs() > 16384.0) {
        return Outcome::Skipped(Skip::OutOfRange);
    }
    all.splice(at..at, moved);
    for (step, z) in places.into_iter().enumerate() {
        if let (Some(layer), Some(z)) = (all[at + step].as_object_mut(), Number::from_f64(z)) {
            layer.insert("z".into(), Value::Number(z));
        }
    }
    *layers_mut(playback) = all;
    Outcome::Done
}

/// The most moving parts `partProfile` holds (docs/format.md §5.10).
pub const MAX_PARTS: usize = 64;

fn set_motion(playback: &mut Map<String, Value>, target: &str, motion: Option<&PartMotion>) -> Outcome {
    let found = match editable(playback, target) {
        Ok(found) => found,
        Err(skip) => return Outcome::Skipped(skip),
    };
    let all = layers(playback);
    let names: Vec<String> = found.iter().map(|index| field(&all[*index], "name").unwrap_or("").to_owned()).collect();
    let first = &all[found[0]];
    let rect = ["x", "y", "w", "h"].map(|key| first.get(key).and_then(Value::as_f64).unwrap_or(0.0));
    let mine = |part: &Value| field(part, "layer").is_some_and(|layer| names.iter().any(|name| name == layer));
    let existing = playback.get("partProfile").and_then(|profile| profile.get("parts")).and_then(Value::as_array);
    if existing.is_some_and(|parts| parts.len() >= MAX_PARTS && motion.is_some() && !parts.iter().any(mine)) {
        return Outcome::Skipped(Skip::TooManyParts);
    }
    let profile = playback.entry("partProfile").or_insert_with(|| {
        serde_json::json!({ "version": 1, "source": "none", "parts": [] })
    });
    let Some(parts) = profile.get_mut("parts").and_then(Value::as_array_mut) else {
        return Outcome::Skipped(Skip::TargetMissing);
    };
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
