//! What tells one package's poses from another's (`figureKey`, poseFrame.ts): its layers as it says them, told as one
//! text and hashed. The same in all three players, or none would draw another's pose.

use std::sync::Arc;

use serde_json::{Map, Value};

use crate::package::{Layer, Playback, loose, loose_fields, manifest_fields};
use crate::pose::js_string;

/// What versions 7 and 8 carry version 9's layer fields under (`PIECES_LAYER_FIELDS`, `PIECES_CARRIED_SUFFIX`).
const CARRIED: [(&str, &str); 3] = [("piece", "piece@8"), ("pieces", "pieces@8"), ("pieceRegions", "pieceRegions@8")];

/// The key so far: how many layers, and the hash of their texts (FNV-1a over code points).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Told {
    layers: usize,
    hash: u32,
}

impl Told {
    fn part(&mut self, text: &str) {
        for c in text.chars().chain(['|']) {
            self.hash = (self.hash ^ c as u32).wrapping_mul(0x0100_0193);
        }
    }

    /// The whole key: her layers' parts, then each modelled arm's side and gestures, her collar's opening's numbers and
    /// whether her mouth is painted.
    pub(crate) fn key<'a>(mut self, arms: impl Iterator<Item = (&'a str, Vec<&'a str>)>, collar: usize, mouth: bool) -> String {
        for (side, gestures) in arms {
            self.part(&format!("{side}:{}", gestures.join(",")));
        }
        self.part(&format!("collar:{collar}"));
        // (The last part, with nothing after it.)
        for c in format!("mouth:{mouth}").chars() {
            self.hash = (self.hash ^ c as u32).wrapping_mul(0x0100_0193);
        }
        format!("{}-{:x}", self.layers, self.hash)
    }
}

/// Keeps with each of `playback`'s layers what the package says of it, to be told once they are cut, sorted and split.
pub(crate) fn keep(playback: &mut Playback, manifest: &[u8]) {
    let said = || loose::<Vec<Value>>(loose_fields(manifest_fields(manifest)?.get("anime25dPlayback")?)?.get("layers")?);
    let Some(layers) = said() else { return };
    let carried = playback.version != 9;
    for (layer, said) in playback.layers.iter_mut().zip(layers) {
        let Value::Object(mut said) = said else { continue };
        if carried {
            for (own, under) in CARRIED {
                if let Some(value) = said.remove(own) {
                    said.insert(under.into(), value);
                }
            }
        }
        layer.said = Some(Arc::new(said));
    }
}

/// Her layers told, in the order she is drawn, and what the package said of them let go.
pub(crate) fn tell(playback: &mut Playback) {
    let layers = &playback.layers;
    let mut told = Told { layers: layers.len(), hash: 0x811C_9DC5 };
    let mut whole = true;
    for i in order(playback) {
        let layer = &layers[i];
        if layer.cut.is_some() {
            // (Where it was cut is read from pixels, which no two players need read alike.)
            told.part(&layer.name);
        } else if let Some(said) = &layer.said {
            told.part(&text(&Value::Object(as_played(layer, said))));
        } else {
            whole = false;
        }
    }
    playback.told = whole.then_some(told);
    for layer in &mut playback.layers {
        layer.said = None;
    }
}

/// Her layers in the order she is drawn at rest, which is the order the TypeScript player keeps them in (and a pose
/// lists them in): her neck's over her open top, if it is (`liftNeckOverBody`).
pub(crate) fn order(playback: &Playback) -> Vec<usize> {
    let count = playback.layers.len();
    playback.neck.as_ref().map(|n| n.order.clone()).filter(|o| o.len() == count).unwrap_or_else(|| (0..count).collect())
}

/// What the package says of `layer`, with what it is played as: its role and group (`resolveAnime25DLayerSemantics`),
/// the host its piece follows (`playPieces`), and a pair's half as one layer of its own (`splitPairedHeadAccessory`).
fn as_played(layer: &Layer, said: &Map<String, Value>) -> Map<String, Value> {
    let mut said = said.clone();
    said.insert("role".into(), layer.role.clone().into());
    if let Some(group) = &layer.group {
        said.insert("group".into(), group.clone().into());
    }
    if let Some(mount) = &layer.mount {
        said.insert("mount".into(), mount.clone().into());
    }
    if layer.halved.is_some() {
        said.insert("name".into(), layer.name.clone().into());
        said.insert("side".into(), layer.side.clone().into());
        said.insert("x".into(), layer.exact[0].into());
        said.insert("w".into(), layer.exact[2].into());
        if let Some(Value::Object(atlas)) = said.get_mut("atlas") {
            atlas.insert("x".into(), layer.exact_atlas[0].into());
            atlas.insert("w".into(), layer.exact_atlas[2].into());
        }
    }
    said
}

/// A value as one text, whatever order its keys are in and however its numbers end (`told`).
fn text(value: &Value) -> String {
    match value {
        Value::Number(v) => {
            // (No step a number of few decimals falls just between: its last place would say which way it went.)
            let v = v.as_f64().unwrap_or(f64::NAN) * std::f64::consts::E * 100_000.0;
            // `Math.round`.
            let whole = v.floor();
            js_string(if v - whole >= 0.5 { whole + 1.0 } else { whole })
        }
        Value::Array(v) => format!("[{}]", v.iter().map(text).collect::<Vec<_>>().join(",")),
        Value::Object(v) => {
            let mut keys: Vec<&String> = v.keys().collect();
            keys.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
            format!("{{{}}}", keys.into_iter().map(|key| format!("{key}:{}", text(&v[key]))).collect::<Vec<_>>().join(","))
        }
        other => other.to_string(),
    }
}
