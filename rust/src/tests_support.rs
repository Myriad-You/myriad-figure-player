//! What the tests share: the TypeScript player's reference values (`fixtures/figure-oracle.json`,
//! written by `scripts/figure-oracle.ts`) and the packages they are taken on.

use serde_json::{Value, json};

use crate::driver::{Driver, Key};

pub(crate) fn figure_oracle() -> Value {
    serde_json::from_str(include_str!("../fixtures/figure-oracle.json")).unwrap()
}

/// A driver from the TypeScript driver's fields (`docs/driver.json` names them; this player keeps
/// some under their version 1 keys), the rest at rest.
pub(crate) fn driver_from_ts(fields: &Value) -> Driver {
    let manifest: Value = serde_json::from_str(include_str!("../../docs/driver.json")).unwrap();
    let mut d = Driver::default();
    for (name, value) in fields.as_object().into_iter().flatten() {
        let field = manifest["numbers"].as_array().unwrap().iter().find(|f| f["name"] == *name).unwrap_or_else(|| panic!("{name}"));
        let key = field.get("poseV1Key").and_then(Value::as_str).unwrap_or(name);
        let key = *Key::ALL.iter().find(|k| format!("{k:?}") == key).unwrap_or_else(|| panic!("{key} is not a key here"));
        d[key] = value.as_f64().unwrap() as f32;
    }
    d
}

/// A layer as the oracle gives it (`name`, `role`, `side`, `fade`, `x`, `y`, `w`, `h`) as a package's.
pub(crate) fn layer_json(layer: &Value) -> Value {
    json!({"name": layer["name"], "role": layer["role"], "group": layer.get("group").cloned().unwrap_or(json!("head")),
           "side": layer["side"], "fade": layer["fade"], "phys": null,
           "x": layer["x"], "y": layer["y"], "w": layer["w"], "h": layer["h"], "z": 0, "depth": 1,
           "atlas": {"x": 0.0, "y": 0.0, "w": 0.5, "h": 0.5}, "strands": []})
}

/// A head shell that is off, as every package of versions 7 to 9 carries one (`isAnime25DShellProfile`).
pub(crate) fn quiet_shell() -> Value {
    json!({"version": 1, "source": "authored", "enabled": false, "blend": 0,
           "head": {"centerX": 150, "centerY": 130, "radiusX": 110, "radiusY": 120, "radiusZ": 90},
           "hair": {"centerX": 150, "centerY": 120, "radiusX": 125, "radiusY": 135, "radiusZ": 95,
                    "frontGap": 0.18, "frontBulge": 1, "backDepth": 0.35, "crownRound": 0.22,
                    "hairlinePin": {"enabled": false, "mode": "rectangle", "centerX": 0, "centerY": -0.45, "halfWidth": 1.1, "halfHeight": 0.32, "feather": 0.06}},
           "faceProfile": {"enabled": false, "startY": 60, "endY": 200,
                           "points": [{"v": 0.06, "z": 0.1}, {"v": 0.45, "z": 0.02}, {"v": 0.6, "z": 0.3}, {"v": 0.7, "z": 0.06}, {"v": 0.9, "z": 0.14}]},
           "torso": {"enabled": false, "blend": 0, "centerX": 150, "radiusX": 100, "radiusZ": 60}})
}

/// A version 7 package of `layers` on a 300 × 400 canvas, its eyes' anchors those of the oracle's eye.
pub(crate) fn manifest_of(layers: Vec<Value>) -> Vec<u8> {
    let parts: Vec<Value> = [("eye-left", "open"), ("eye-right", "open"), ("eye-left", "closed"), ("eye-right", "closed")]
        .into_iter()
        .chain(["closed", "open", "wide", "round", "narrow"].map(|v| ("mouth", v)))
        .map(|(slot, variant)| json!({"id": format!("a25d-{slot}-{variant}"), "slot": slot, "variant": variant}))
        .collect();
    serde_json::to_vec(&json!({
        "schemaVersion": 1,
        "parts": parts,
        "anime25dPlayback": {
            "kind": "anime-2.5d-rig", "version": 7, "engine": "Anime2.5DRig",
            "pixelCanvas": {"width": 300, "height": 400},
            "anchors": {"bodyPivot": {"x": 150, "y": 400}, "neckPivot": {"x": 150, "y": 220}, "neckBottom": 240,
                        "neckTop": 200, "faceScale": 1, "face": {"x0": 90, "x1": 210, "y0": 60, "y1": 200, "cx": 150, "cy": 130},
                        "mouth": {"x0": 140, "x1": 160, "y0": 170, "y1": 180, "cx": 150, "cy": 175},
                        "eyeL": {"x0": 100, "x1": 140, "y0": 100, "y1": 120, "icx": 120, "icy": 110, "closeY": 114},
                        "eyeR": {"x0": 160, "x1": 200, "y0": 100, "y1": 120, "icx": 180, "icy": 110, "closeY": 114}},
            "layers": layers,
            "shellProfile": quiet_shell(),
        }
    }))
    .unwrap()
}

/// Bytes from base64, as the oracle carries a picture.
pub(crate) fn base64(text: &str) -> Vec<u8> {
    let value = |c: u8| match c {
        b'A'..=b'Z' => c - b'A',
        b'a'..=b'z' => c - b'a' + 26,
        b'0'..=b'9' => c - b'0' + 52,
        b'+' => 62,
        b'/' => 63,
        _ => panic!("{c}"),
    } as u32;
    let mut out = Vec::new();
    for chunk in text.as_bytes().chunks(4) {
        let pad = chunk.iter().filter(|&&c| c == b'=').count();
        let n = chunk.iter().filter(|&&c| c != b'=').enumerate().fold(0u32, |n, (i, &c)| n | value(c) << (18 - 6 * i));
        out.extend_from_slice(&n.to_be_bytes()[1..4 - pad]);
    }
    out
}
