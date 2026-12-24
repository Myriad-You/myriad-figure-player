//! `anchor` (docs/edit-record.md §4.16): a point her head, body or face moves about, put elsewhere.

use serde_json::{Map, Value};

use crate::added::number;
use crate::record::is_coordinate;
use crate::{Outcome, Skip};

/// What `anchor` may name, and whether it has an x: a height alone has none.
pub(crate) const ANCHORS: [(&str, bool); 9] = [
    ("neckPivot", true),
    ("bodyPivot", true),
    ("neckTop", false),
    ("neckBottom", false),
    ("mouth", true),
    ("irisL", true),
    ("irisR", true),
    ("lidL", false),
    ("lidR", false),
];

pub(crate) fn anchor(playback: &mut Map<String, Value>, name: &str, x: Option<f64>, y: f64) -> Outcome {
    let missing = Outcome::Skipped(Skip::TargetMissing);
    let Some(anchors) = playback.get_mut("anchors").and_then(Value::as_object_mut) else { return missing };
    let (at, across, down) = match name {
        "neckTop" | "neckBottom" => {
            let Some(height) = anchors.get_mut(name).filter(|height| height.is_number()) else { return missing };
            *height = number(y);
            return Outcome::Done;
        }
        "irisL" => ("eyeL", "icx", "icy"),
        "irisR" => ("eyeR", "icx", "icy"),
        "lidL" => ("eyeL", "", "closeY"),
        "lidR" => ("eyeR", "", "closeY"),
        "mouth" => ("mouth", "cx", "cy"),
        name => (name, "x", "y"),
    };
    let Some(point) = anchors.get_mut(at).and_then(Value::as_object_mut) else { return missing };
    if name == "mouth" {
        // Her mouth's bounds go with its middle.
        for (key, sides, to) in [(across, ["x0", "x1"], x.unwrap_or_default()), (down, ["y0", "y1"], y)] {
            let Some(was) = point.get(key).and_then(Value::as_f64) else { return missing };
            for side in sides {
                let Some(value) = point.get(side).and_then(Value::as_f64) else { return missing };
                if !is_coordinate(value + (to - was)) {
                    return Outcome::Skipped(Skip::OutOfRange);
                }
            }
        }
        for (key, sides, to) in [(across, ["x0", "x1"], x.unwrap_or_default()), (down, ["y0", "y1"], y)] {
            let was = point[key].as_f64().unwrap_or_default();
            for side in sides {
                let value = point[side].as_f64().unwrap_or_default();
                point.insert(side.into(), number(value + (to - was)));
            }
        }
    }
    if let Some(x) = x {
        point.insert(across.into(), number(x));
    }
    point.insert(down.into(), number(y));
    Outcome::Done
}
