//! `strands` (docs/edit-record.md §4.14): where a lock of hair's strands hang, which it swings by.

use serde_json::{Map, Value, json};

use crate::added::{ASSIGNED_FROM, number};
use crate::record::Strand;
use crate::{Outcome, Skip, field, layers_mut};

/// The most strands a layer has (docs/format.md §5.3.4).
pub(crate) const MAX_STRANDS: usize = 32;

/// The layer named `target` (the first so named) takes `strands` in place of its own.
pub(crate) fn strands(playback: &mut Map<String, Value>, target: &str, strands: &[Strand]) -> Outcome {
    let Some(layer) = layers_mut(playback).iter_mut().find(|layer| field(layer, "name") == Some(target)) else {
        return Outcome::Skipped(Skip::TargetMissing);
    };
    // Only the hair swings by strands.
    let hair = field(layer, "role").is_some_and(|role| ASSIGNED_FROM.contains(&role));
    let Some(layer) = layer.as_object_mut().filter(|_| hair) else { return Outcome::Skipped(Skip::NotEditable) };
    let list = strands.iter().map(|Strand { x, root_y, tip_y }| json!({ "x": number(*x), "rootY": number(*root_y), "tipY": number(*tip_y) }));
    layer.insert("strands".into(), Value::Array(list.collect()));
    Outcome::Done
}
