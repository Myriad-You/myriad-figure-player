//! `chain` (docs/edit-record.md §4.13): the chains of joints a layer's own part swings by.

use serde_json::{Map, Value, json};

use crate::added::number;
use crate::record::{FURTHEST, is_coordinate, role_group};
use crate::{MAX_PARTS, Outcome, Skip, editable, field, has_pieces, layers, piece_entry_mut, piece_of};

/// The most chains a part has, and joints a chain (docs/format.md §5.10).
pub(crate) const MAX_CHAINS: usize = 8;
pub(crate) const MAX_JOINTS: usize = 16;

/// Whether the player swings a layer by chains its part gives (docs/format.md §5.10.2): a piece split out of a garment,
/// or what is worn or held.
pub(crate) fn takes(layer: &Value, pieces: bool) -> bool {
    let none = |key: &str| field(layer, key).is_none_or(str::is_empty);
    match field(layer, "role") {
        Some("topwear" | "bottomwear") => piece_of(layer, pieces).is_some_and(|piece| piece.contains(':')),
        Some("headwear" | "earwear" | "neckwear" | "objects") => none("fade") && none("phys"),
        _ => false,
    }
}

/// Whether a part is `layer`'s own: its name's, and `separate`.
pub(crate) fn alone(part: &Value, layer: &Value) -> bool {
    field(part, "layer") == field(layer, "name") && part.get("separate") == Some(&Value::Bool(true))
}

/// A part's `chains` as a `chain` step gives them; `None` when it has none, or not ones a step takes.
pub(crate) fn chains_of(part: &Value) -> Option<Vec<Vec<[f64; 2]>>> {
    let point = |joint: &Value| match joint.as_array()?.as_slice() {
        [x, y] => Some([x.as_f64()?, y.as_f64()?]).filter(|at| at.iter().all(|value| is_coordinate(*value))),
        _ => None,
    };
    let joints = |chain: &Value| {
        let joints = chain.get("joints")?.as_array()?;
        (2..=MAX_JOINTS).contains(&joints.len()).then(|| joints.iter().map(point).collect::<Option<Vec<_>>>())?
    };
    let chains = part.get("chains")?.as_array()?;
    (1..=MAX_CHAINS).contains(&chains.len()).then(|| chains.iter().map(joints).collect::<Option<Vec<_>>>())?
}

/// `chains`: `None`, the player's own again.
pub(crate) fn chain(playback: &mut Map<String, Value>, target: &str, chains: Option<&[Vec<[f64; 2]>]>) -> Outcome {
    let found = match editable(playback, target) {
        Ok(found) => found,
        Err(skip) => return Outcome::Skipped(skip),
    };
    let pieces = has_pieces(playback);
    let taking: Vec<Value> = found.iter().map(|index| &layers(playback)[*index]).filter(|layer| takes(layer, pieces)).cloned().collect();
    let Some(first) = taking.first() else { return Outcome::Skipped(Skip::NotEditable) };
    let parts = playback.get("partProfile").and_then(|profile| profile.get("parts"));
    if parts.is_none() && chains.is_none() {
        return Outcome::Done;
    }
    let none = Vec::new();
    let Some(parts) = parts.map_or(Some(&none), Value::as_array) else { return Outcome::Skipped(Skip::TargetMissing) };
    // The layer the target names; else the first with a part of its own; else the first.
    let layer = taking
        .iter()
        .find(|layer| field(layer, "name") == Some(target))
        .or_else(|| taking.iter().find(|layer| parts.iter().any(|part| alone(part, layer))))
        .unwrap_or(first);
    // Its part: the one that has chains, which the player takes; else the one that moves; else the first.
    let own = |test: &dyn Fn(&Value) -> bool| parts.iter().position(|part| alone(part, layer) && test(part));
    let at = own(&|part| part.get("chains").is_some()).or_else(|| own(&|part| field(part, "motion") != Some("rigid"))).or_else(|| own(&|_| true));
    if at.is_none() && chains.is_some() && parts.len() >= MAX_PARTS {
        return Outcome::Skipped(Skip::TooManyParts);
    }
    let profile = playback.entry("partProfile").or_insert_with(|| json!({ "version": 1, "source": "none", "parts": [] }));
    let Some(parts) = profile.get_mut("parts").and_then(Value::as_array_mut) else { return Outcome::Skipped(Skip::TargetMissing) };
    let Some(chains) = chains else {
        for part in parts.iter_mut().filter(|part| taking.iter().any(|layer| alone(part, layer))).filter_map(Value::as_object_mut) {
            part.remove("chains");
        }
        return Outcome::Done;
    };
    let point = |at: &[f64; 2]| Value::Array(at.iter().map(|value| number(*value)).collect());
    let given = Value::Array(chains.iter().map(|joints| json!({ "joints": joints.iter().map(point).collect::<Vec<_>>() })).collect());
    if let Some(part) = at.and_then(|at| parts[at].as_object_mut()) {
        part.insert("chains".into(), given);
        return Outcome::Done;
    }
    // A part of its own, as the player previews it: soft cloth held where the first chain starts; metal at the ear.
    let role = field(layer, "role").unwrap_or("");
    let earring = role == "earwear";
    let head = role_group(role).or(field(layer, "group")) == Some("head");
    let motion = json!({
        "anchor": point(&chains[0][0]),
        "bone": if head { "head" } else { "chest" },
        "motion": if earring { "dangle" } else { "flutter" },
        "material": if earring { "metal" } else { "ribbon" },
        "stiffness": 0.3,
        "weight": 0.3,
    });
    let name = field(layer, "name").unwrap_or("");
    let [x, y, w, h] = ["x", "y", "w", "h"].map(|key| layer.get(key).and_then(Value::as_f64).unwrap_or(0.0));
    let mut part = json!({
        "name": name.split_once(':').map_or(name, |(_, slug)| if slug.trim().is_empty() { name } else { slug }),
        "layer": name,
        "separate": true,
        "box": [number(x), number(y), number((x + w).min(FURTHEST)), number((y + h).min(FURTHEST))],
        "chains": given,
    });
    if let (Some(part), Some(motion)) = (part.as_object_mut(), motion.as_object()) {
        part.extend(motion.clone());
    }
    parts.push(part);
    // The piece table says how a piece moves too (docs/format.md §5.14.5): one it had holding still now moves so.
    let piece = if pieces { piece_of(layer, true).or(field(layer, "role")) } else { None };
    if let Some(entry) = piece.and_then(|piece| piece_entry_mut(playback, piece))
        && entry.get("motion").is_none_or(Value::is_null)
    {
        entry.insert("motion".into(), motion);
    }
    Outcome::Done
}
