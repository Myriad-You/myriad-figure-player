//! `hold` (docs/edit-record.md §4.12): where a gesture holds the hand, off where it is drawn.

use serde_json::{Map, Value};

use crate::added::number;
use crate::record::Hand;
use crate::{Outcome, Skip, field, layers_mut};

/// The most of `out`, `up` and `forward`, and of `swivel`, either way (docs/format.md §5.3.5: the player holds the hand
/// no further off).
pub(crate) const MOST_OFF: f64 = 0.25;
pub(crate) const MOST_SWIVEL: f64 = 0.5;

/// Every picture of the gesture `gesture` of the arm `side` (an outfit may have the arm drawn in more than one), with a
/// model: the player holds the arm there by it.
pub(crate) fn hold(playback: &mut Map<String, Value>, gesture: &str, side: Hand, [out, up, forward, swivel]: [f64; 4]) -> Outcome {
    let mut skip = Skip::TargetMissing;
    let mut done = false;
    for layer in layers_mut(playback) {
        if field(layer, "side") != Some(side.name()) {
            continue;
        }
        let Some(variant) = layer.get_mut("armVariant").and_then(Value::as_object_mut) else { continue };
        if variant.get("gesture").and_then(Value::as_str) != Some(gesture) {
            continue;
        }
        if !variant.get("model").is_some_and(Value::is_object) {
            skip = Skip::NoModel;
            continue;
        }
        done = true;
        if [out, up, forward, swivel].iter().all(|value| *value == 0.0) {
            variant.remove("held");
            continue;
        }
        let mut held = Map::new();
        held.insert("out".into(), number(out));
        held.insert("up".into(), number(up));
        for (key, value) in [("forward", forward), ("swivel", swivel)] {
            if value != 0.0 {
                held.insert(key.into(), number(value));
            }
        }
        variant.insert("held".into(), Value::Object(held));
    }
    if done { Outcome::Done } else { Outcome::Skipped(skip) }
}
