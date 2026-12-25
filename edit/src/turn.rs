//! `turn` (docs/edit-record.md §4.17): how a part of her head lies at a full turn or nod, moved and stretched as one.

use serde_json::{Map, Value};

use crate::added::number;
use crate::record::{TurnWay, is_coordinate};
use crate::{Outcome, Skip};

/// The least and most a step stretches a part by.
pub(crate) const LEAST_STRETCH: f64 = 0.25;
pub(crate) const MOST_STRETCH: f64 = 4.0;

/// The lattice of `family`'s key at `way` (docs/format.md §5.8), its box moved by `by` and stretched by `stretch` about
/// its middle, each of its points still leading back to where it was at rest.
pub(crate) fn turn(playback: &mut Map<String, Value>, family: &str, way: TurnWay, by: [f64; 2], stretch: [f64; 2]) -> Outcome {
    let missing = Outcome::Skipped(Skip::TargetMissing);
    let key = playback.get_mut("turnKeyforms").and_then(|keys| keys.get_mut(family));
    let Some(lattice) = key.and_then(|key| key.get_mut(way.name())).and_then(Value::as_object_mut) else { return missing };
    let numbers = |name: &str| lattice.get(name).and_then(Value::as_array)?.iter().map(Value::as_f64).collect::<Option<Vec<f64>>>();
    let (Some(bounds), Some(mut back)) = (numbers("box"), numbers("back")) else { return missing };
    let Some(grid) = lattice.get("grid").and_then(Value::as_f64).filter(|grid| (2.0..=64.0).contains(grid) && grid.fract() == 0.0) else { return missing };
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // (A whole number of 2 to 64.)
    let points = grid as usize;
    if bounds.len() != 4 || back.len() != points * points * 2 {
        return missing;
    }
    let mut to = bounds.clone();
    for axis in 0..2 {
        let (from, until) = (bounds[axis], bounds[axis + 2]);
        let middle = (from + until) / 2.0;
        let moved = |at: f64| middle + (at - middle) * stretch[axis] + by[axis];
        (to[axis], to[axis + 2]) = (moved(from), moved(until));
        for (index, offset) in back.iter_mut().enumerate().filter(|(index, _)| index % 2 == axis) {
            let step = if axis == 0 { index / 2 % points } else { index / 2 / points };
            #[allow(clippy::cast_precision_loss)] // (Under 64.)
            let at = from + (until - from) * step as f64 / (grid - 1.0);
            *offset += at - moved(at);
        }
    }
    let apart = to[2] > to[0] && to[3] > to[1];
    if !apart || !to.iter().chain(&back).all(|value| is_coordinate(*value)) {
        return Outcome::Skipped(Skip::OutOfRange);
    }
    for (name, values) in [("box", to), ("back", back)] {
        lattice.insert(name.into(), Value::Array(values.into_iter().map(number).collect()));
    }
    Outcome::Done
}
