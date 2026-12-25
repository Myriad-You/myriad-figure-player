//! How a figure's layers are drawn beyond their array order (`drawing.ts`, docs/format.md §5.15), from version 10 on:
//! layers that change places as the head turns, layers cut to others, and her own eyes and mouth. A package names a
//! layer as `layers` names it, and a name stands for every layer that has it; what is made of one at load (a piece cut
//! out of it, a half of a pair) goes with it.

use std::collections::HashSet;
use std::sync::Arc;

use serde_json::{Map, Value};

use crate::own_face::OwnFace;
use crate::package::{Layer, Playback, RigError, loose, loose_fields, manifest_fields};

/// How long a move is faded over when its switch does not say (`DRAW_SWITCH_SECONDS`).
const SWITCH_SECONDS: f64 = 0.3;
/// The least a switch's `past` and `back` lie apart (`DRAW_SWITCH_MARGIN`).
const SWITCH_MARGIN: f64 = 0.02;
const MAX_SWITCH_SECONDS: f64 = 2.0;
/// The most switches, clips, and names in each of their lists (`MAX_DRAWING`).
const MAX_DRAWING: usize = 128;

/// Which way of her head a switch goes by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Axis {
    HeadYaw,
    HeadPitch,
}

/// Where a switch draws what it moves: just under the lowest layer of a name, or just over its uppermost.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    Under,
    Over,
}

/// Layers drawn in another place in the stack while her head is turned past an angle (`Anime25DDrawSwitch`), `L` what
/// the package names them by and then which they are.
#[derive(Debug, Clone, PartialEq)]
pub struct Switch<L> {
    pub layers: Vec<L>,
    pub axis: Axis,
    pub past: f64,
    pub back: f64,
    pub place: Place,
    /// What they are moved to: one name; the layers that have it.
    pub to: Vec<L>,
    pub seconds: f64,
}

/// Layers drawn only where others are (`inside`), only where others are not (`outside`), or both (`Anime25DDrawClip`).
#[derive(Debug, Clone, PartialEq)]
pub struct Clip<L> {
    pub layers: Vec<L>,
    pub inside: Option<Vec<L>>,
    pub outside: Vec<L>,
}

/// A package's `drawing`, by its layers' names (`Drawing<String>`) or, once she is read, by which of `Playback::layers`
/// they are (`Drawing<usize>`).
#[derive(Debug, Clone, PartialEq)]
pub struct Drawing<L> {
    pub switches: Vec<Switch<L>>,
    pub clips: Vec<Clip<L>>,
    /// Her own eyes and mouth (`Anime25DDrawing.ownFace`), by the package's names for their layers: each draws its part
    /// whatever has been made of the others at load.
    pub own_face: Option<Arc<OwnFace>>,
}

impl Drawing<String> {
    /// A version 10 package's `drawing`, none if it says none; `layers` as the package has them (`isDrawing`).
    pub(crate) fn read(manifest: &[u8], layers: &[Layer]) -> Result<Option<Drawing<String>>, RigError> {
        let wrong = RigError("rig drawing invalid");
        let playback = manifest_fields(manifest).and_then(|fields| loose_fields(fields.get("anime25dPlayback")?)).ok_or(RigError("unreadable rig playback"))?;
        let Some(said) = playback.get("drawing") else { return Ok(None) };
        let said: Value = loose(said).ok_or(wrong.clone())?;
        Drawing::of(&said, layers).map(Some).ok_or(wrong)
    }

    /// `said` as a drawing of `layers`; none if it is not one.
    pub(crate) fn of(said: &Value, layers: &[Layer]) -> Option<Drawing<String>> {
        let said = said.as_object()?;
        if said.get("version")?.as_f64()? != 1.0 || !says_only(said, &["version", "switches", "clips", "ownFace"]) {
            return None;
        }
        let names: HashSet<&str> = layers.iter().map(|l| l.name.as_str()).collect();
        let named = |name: &Value| name.as_str().filter(|n| names.contains(n)).map(str::to_owned);
        let listed = |list: &Value| -> Option<Vec<String>> { list.as_array().filter(|l| !l.is_empty() && l.len() <= MAX_DRAWING)?.iter().map(named).collect() };
        let apart = |list: Option<&Value>, from: &[String]| -> Option<Option<Vec<String>>> {
            let Some(list) = list else { return Some(None) };
            listed(list).filter(|l| !l.iter().any(|name| from.contains(name))).map(Some)
        };
        let turn = |v: Option<&Value>| v?.as_f64().filter(|v| (-1.0..=1.0).contains(v));
        let switches = items(said, "switches", |item| {
            if !says_only(item, &["layers", "axis", "past", "back", "under", "over", "seconds"]) {
                return None;
            }
            let layers = listed(item.get("layers")?)?;
            let axis = match item.get("axis")?.as_str()? {
                "headYaw" => Axis::HeadYaw,
                "headPitch" => Axis::HeadPitch,
                _ => return None,
            };
            let (past, back) = (turn(item.get("past"))?, turn(item.get("back"))?);
            if (past - back).abs() < SWITCH_MARGIN - 1e-9 {
                return None;
            }
            let (place, to) = match (item.get("under"), item.get("over")) {
                (Some(under), None) => (Place::Under, under),
                (None, Some(over)) => (Place::Over, over),
                _ => return None,
            };
            let to = named(to).filter(|to| !layers.contains(to))?;
            let seconds = match item.get("seconds") {
                None => SWITCH_SECONDS,
                Some(v) => v.as_f64().filter(|v| (0.0..=MAX_SWITCH_SECONDS).contains(v))?,
            };
            Some(Switch { layers, axis, past, back, place, to: vec![to], seconds })
        })?;
        // One mask a layer; and an iris is cut to its eye white already (§5.3.1).
        let mut clipped: HashSet<String> = layers.iter().filter(|l| l.iris()).map(|l| l.name.clone()).collect();
        let clips = items(said, "clips", |item| {
            if !says_only(item, &["layers", "inside", "outside"]) {
                return None;
            }
            let layers = listed(item.get("layers")?)?;
            let (inside, outside) = (apart(item.get("inside"), &layers)?, apart(item.get("outside"), &layers)?);
            if (inside.is_none() && outside.is_none()) || !layers.iter().all(|name| clipped.insert(name.clone())) {
                return None;
            }
            Some(Clip { layers, inside, outside: outside.unwrap_or_default() })
        })?;
        let own_face = match said.get("ownFace") {
            None => None,
            Some(own) => Some(Arc::new(OwnFace::of(own, layers, &clips)?)),
        };
        Some(Drawing { switches, clips, own_face })
    }

    /// By which of `playback`'s layers it names, once they are cut, sorted and split.
    pub(crate) fn bound(&self, playback: &Playback) -> Drawing<usize> {
        let names: Vec<&str> = (0..playback.layers.len()).map(|i| package_name(&playback.layers, i)).collect();
        let of = |wanted: &Vec<String>| names.iter().enumerate().filter(|(_, name)| wanted.iter().any(|w| w == *name)).map(|(i, _)| i).collect::<Vec<usize>>();
        Drawing {
            switches: self
                .switches
                .iter()
                .map(|s| Switch { layers: of(&s.layers), axis: s.axis, past: s.past, back: s.back, place: s.place, to: of(&s.to), seconds: s.seconds })
                .collect(),
            clips: self.clips.iter().map(|c| Clip { layers: of(&c.layers), inside: c.inside.as_ref().map(of), outside: of(&c.outside) }).collect(),
            own_face: self.own_face.clone(),
        }
    }
}

impl Drawing<usize> {
    /// What `layer` is cut to, and which of the clips that is.
    pub(crate) fn clip_of(&self, layer: usize) -> Option<(usize, &Clip<usize>)> {
        self.clips.iter().enumerate().find(|(_, c)| c.layers.contains(&layer))
    }

    /// Whether others are cut to `layer`'s drawing, shown or not (`cutsOthers`).
    pub(crate) fn cuts_others(&self, layer: usize) -> bool {
        self.clips.iter().any(|c| c.outside.contains(&layer) || c.inside.as_ref().is_some_and(|i| i.contains(&layer)))
    }
}

/// Whether `said` has no field but `fields`: one that says more than is read here would be drawn wrong.
pub(crate) fn says_only(said: &Map<String, Value>, fields: &[&str]) -> bool {
    said.keys().all(|field| fields.contains(&field.as_str()))
}

/// The list `key` of `said`, each of it as `is` reads it; empty without one, none if it is no such list.
fn items<T>(said: &Map<String, Value>, key: &str, is: impl FnMut(&Map<String, Value>) -> Option<T>) -> Option<Vec<T>> {
    let Some(list) = said.get(key) else { return Some(Vec::new()) };
    list.as_array().filter(|l| l.len() <= MAX_DRAWING)?.iter().map(Value::as_object).collect::<Option<Vec<_>>>()?.into_iter().map(is).collect()
}

/// The name of the package's layer that `layers[index]` is drawn for (`packageLayerOf`): its own, but for a piece cut
/// out of one and a half of a pair.
fn package_name(layers: &[Layer], index: usize) -> &str {
    fn whole(layer: &Layer) -> &str {
        layer.halved.as_ref().map_or(&layer.name, |(from, _, _)| from)
    }
    match &layers[index].cut {
        // (Its host may be a half itself.)
        Some(cut) => layers.iter().find(|l| l.cut.is_none() && l.name == cut.from).map_or(&cut.from, whole),
        None => whole(&layers[index]),
    }
}
