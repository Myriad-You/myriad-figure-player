//! What the tests share: the TypeScript player's reference values (`fixtures/figure-oracle.json`,
//! written by `scripts/figure-oracle.ts`) and the packages they are taken on.

use serde_json::{Value, json};

use crate::driver::{Driver, Key};

pub(crate) fn figure_oracle() -> Value {
    serde_json::from_str(include_str!("../../fixtures/figure-oracle.json")).unwrap()
}

/// rust/fixtures/garment-oracle.json: a garment meshed along what is drawn, as the TypeScript player meshes it
/// (rust/scripts/garment-oracle.ts).
pub(crate) fn garment_oracle() -> Value {
    serde_json::from_str(include_str!("../../fixtures/garment-oracle.json")).unwrap()
}

/// A package of the repository as that oracle gives it (one of its `figures`): its manifest (`from`) as the oracle
/// changed it (`edit`, laid over its playback: `layers` by each layer's name), and its atlas, or the one the oracle
/// painted for it (`atlas`).
pub(crate) fn garment_figure(figure: &Value) -> (Vec<u8>, Vec<u8>) {
    let dir = match figure["from"].as_str().unwrap() {
        "bake-figure" => concat!(env!("CARGO_MANIFEST_DIR"), "/fixtures/bake-figure/"),
        "test-figure" => concat!(env!("CARGO_MANIFEST_DIR"), "/../src/fixtures/test-figure/"),
        other => panic!("{other}"),
    };
    fn merge(into: &mut Value, from: &Value) {
        for (key, value) in from.as_object().unwrap() {
            if value.is_object() && into[key].is_object() { merge(&mut into[key], value) } else { into[key] = value.clone() }
        }
    }
    let mut manifest: Value = serde_json::from_slice(&std::fs::read(format!("{dir}manifest.json")).unwrap()).unwrap();
    let playback = &mut manifest["anime25dPlayback"];
    for (key, change) in figure.get("edit").and_then(Value::as_object).into_iter().flatten() {
        if key != "layers" {
            merge(&mut playback[key], change);
            continue;
        }
        for (name, change) in change.as_object().unwrap() {
            merge(playback["layers"].as_array_mut().unwrap().iter_mut().find(|l| l["name"] == *name).unwrap_or_else(|| panic!("{name}")), change);
        }
    }
    let atlas = figure.get("atlas").and_then(Value::as_str).map_or_else(|| std::fs::read(format!("{dir}atlas.png")).unwrap(), base64);
    (serde_json::to_vec(&manifest).unwrap(), atlas)
}

/// The numbers of a JSON array.
pub(crate) fn numbers(v: &Value) -> Vec<f64> {
    v.as_array().unwrap().iter().map(|n| n.as_f64().unwrap()).collect()
}

/// A driver from the TypeScript driver's fields (`docs/driver.json` names them; this player keeps
/// some under their version 1 keys), the rest at rest.
pub(crate) fn driver_from_ts(fields: &Value) -> Driver {
    let manifest: Value = serde_json::from_str(include_str!("../../../docs/driver.json")).unwrap();
    let mut d = Driver::default();
    for (name, value) in fields.as_object().into_iter().flatten() {
        let field = manifest["numbers"].as_array().unwrap().iter().find(|f| f["name"] == *name).unwrap_or_else(|| panic!("{name}"));
        let key = field.get("poseV1Key").and_then(Value::as_str).unwrap_or(name);
        let key = *Key::ALL.iter().find(|k| format!("{k:?}") == key).unwrap_or_else(|| panic!("{key} is not a key here"));
        d[key] = value.as_f64().unwrap();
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

/// A mouth profile that bridges nothing, its outlines as high as a mouth `manifest` draws, as every package carries one
/// (`isAnime25DMouthProfile`).
pub(crate) fn quiet_mouth() -> Value {
    let mouths = crate::package::MOUTHS;
    let silhouette = |material: &&str| json!({"material": material, "centerX": 150, "centerY": 175, "width": 20, "height": 10, "leftCornerY": 175, "rightCornerY": 175, "fillRatio": 0.5, "aperture": 0.5});
    let bridges = mouths.iter().enumerate().flat_map(|(i, first)| {
        mouths[i + 1..].iter().map(move |second| json!({"first": first, "second": second, "widthScale": 1, "heightScale": 1, "neutralization": 0, "centerOffsetX": 0, "centerOffsetY": 0}))
    });
    json!({"version": 1, "source": "alpha-contour", "silhouettes": mouths.iter().map(silhouette).collect::<Vec<_>>(), "bridges": bridges.collect::<Vec<_>>()})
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
            "mouthProfile": quiet_mouth(),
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
