use super::*;
use serde_json::json;
use sha2::{Digest, Sha256};

/// (name, role, piece, cut in atlas pixels [x, y, w, h], colour)
type FixtureLayer = (&'static str, &'static str, Option<&'static str>, [u32; 4], [u8; 3]);

/// A small package: a 64×32 atlas of solid cuts, one layer per role the steps care about.
fn package() -> (Vec<u8>, Vec<u8>) {
    let layers: [FixtureLayer; 9] = [
        ("back-hair", "back-hair", None, [0, 0, 8, 8], [60, 40, 30]),
        ("topwear", "topwear", None, [16, 0, 16, 16], [30, 60, 160]),
        ("neckwear", "neckwear", None, [40, 0, 8, 8], [200, 200, 40]),
        ("front-hair", "front-hair", None, [0, 16, 16, 8], [70, 45, 35]),
        ("earwear:birdcage@l", "earwear", Some("earwear:birdcage@l"), [24, 24, 8, 8], [180, 180, 190]),
        ("earwear:birdcage@r", "earwear", Some("earwear:birdcage@r"), [40, 24, 8, 8], [180, 180, 190]),
        ("topwear:bow", "topwear", Some("topwear:bow"), [52, 0, 8, 8], [200, 30, 40]),
        ("headwear", "headwear", None, [52, 16, 8, 8], [250, 220, 60]),
        ("front-hair-2", "front-hair", None, [56, 16, 8, 8], [70, 45, 35]),
    ];
    let (width, height) = (64u32, 32u32);
    let mut pixels = vec![0u8; (width * height * 4) as usize];
    for (_, _, _, [x, y, w, h], [r, g, b]) in layers {
        for py in y..y + h {
            for px in x..x + w {
                let at = ((py * width + px) * 4) as usize;
                pixels[at..at + 4].copy_from_slice(&[r, g, b, 255]);
            }
        }
    }
    // In the bow: a grey outline pixel and a clear one, which a recolour must leave grey and clear.
    let at = |x: u32, y: u32| ((y * width + x) * 4) as usize;
    pixels[at(52, 0)..at(52, 0) + 4].copy_from_slice(&[40, 40, 40, 255]);
    pixels[at(53, 0)..at(53, 0) + 4].copy_from_slice(&[200, 30, 40, 0]);
    let atlas = atlas::write(&atlas::Atlas { width, height, pixels }).unwrap();
    let layers: Vec<Value> = layers
        .iter()
        .enumerate()
        .map(|(index, (name, role, piece, [x, y, w, h], _))| {
            let mut layer = json!({
                "name": name, "role": role, "z": index, "depth": 1.0, "group": "head", "phys": null, "fade": null,
                "side": null, "x": 100 + x, "y": 100 + y, "w": w, "h": h, "strands": [],
                "atlas": {
                    "x": f64::from(*x) / f64::from(width), "y": f64::from(*y) / f64::from(height),
                    "w": f64::from(*w) / f64::from(width), "h": f64::from(*h) / f64::from(height)
                }
            });
            if let Some(piece) = piece {
                layer["piece"] = json!(piece);
            }
            layer
        })
        .collect();
    let lattice = json!({ "box": [0, 0, 10, 10], "grid": [], "back": [] });
    let manifest = json!({
        "schemaVersion": 1,
        "sourceMasterAssetId": "master-1",
        "textures": [{ "id": "atlas", "url": "asset://atlas/atlas", "width": width, "height": height }],
        "anime25dPlayback": {
            "version": 9,
            "pixelCanvas": { "width": 400, "height": 400 },
            "layers": layers,
            "anchors": {},
            "turnKeyforms": {
                "face": { "plus": lattice, "minus": lattice },
                "earwear:birdcage@l": { "plus": lattice, "minus": lattice }
            },
            "partProfile": {
                "version": 1,
                "source": "ai-vision",
                "parts": [
                    { "name": "birdcage earring left", "layer": "earwear:birdcage@l", "separate": true,
                      "box": [124, 124, 132, 132], "anchor": [128, 124], "bone": "head", "motion": "dangle",
                      "material": "metal", "stiffness": 0.7, "weight": 0.6 },
                    { "name": "choker gem", "layer": "neckwear", "separate": false,
                      "box": [140, 100, 148, 108], "anchor": [144, 100], "bone": "neck", "motion": "dangle",
                      "material": "metal", "stiffness": 0.6, "weight": 0.5 }
                ]
            }
        }
    });
    (serde_json::to_vec(&manifest).unwrap(), atlas)
}

/// A small picture, `size` a side: a diamond of `colour`, clear about it, its edge half clear.
fn diamond(size: u32, colour: [u8; 3]) -> Vec<u8> {
    let middle = (size as i32 - 1) as f64 / 2.0;
    let pixels = (0..size * size)
        .flat_map(|at| {
            let (x, y) = (f64::from(at % size), f64::from(at / size));
            let reach = (x - middle).abs() + (y - middle).abs();
            let alpha = if reach < middle { 255 } else if reach <= middle + 0.5 { 128 } else { 0 };
            [colour[0], colour[1], colour[2], alpha]
        })
        .collect();
    atlas::write(&atlas::Atlas { width: size, height: size, pixels }).unwrap()
}

/// A mask `w` × `h`, all in.
fn mask(w: u32, h: u32) -> Vec<u8> {
    atlas::write(&atlas::Atlas { width: w, height: h, pixels: [0, 0, 0, 255].repeat((w * h) as usize) }).unwrap()
}

/// The images the tests' records name, as a host keeps them: by content.
fn images() -> std::collections::BTreeMap<String, Vec<u8>> {
    [diamond(6, [240, 200, 40]), diamond(20, [90, 200, 240]), diamond(8, [30, 160, 90]), mask(4, 4)].into_iter().map(|png| (image_id(&png), png)).collect()
}

fn star() -> String {
    image_id(&diamond(6, [240, 200, 40]))
}

fn moon() -> String {
    image_id(&diamond(20, [90, 200, 240]))
}

/// A picture the bow's size, to put in its place.
fn leaf() -> String {
    image_id(&diamond(8, [30, 160, 90]))
}

fn square() -> String {
    image_id(&mask(4, 4))
}

/// The id the test package goes by.
const BASE: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

fn record(steps: Value) -> EditRecord {
    serde_json::from_value(json!({ "recordVersion": 1, "basis": { "sourceMasterAssetId": "master-1" }, "steps": steps }))
        .unwrap()
}

fn run(steps: Value) -> (Value, Option<atlas::Atlas>, Vec<Outcome>) {
    run_on(|_| {}, steps)
}

/// As `run`, on the package changed first by `change` (given the manifest), with the fixture images (`images()`).
fn run_on(change: impl FnOnce(&mut Value), steps: Value) -> (Value, Option<atlas::Atlas>, Vec<Outcome>) {
    let (manifest, atlas) = package();
    let mut manifest: Value = serde_json::from_slice(&manifest).unwrap();
    change(&mut manifest);
    let edited = apply_with_images(&serde_json::to_vec(&manifest).unwrap(), &atlas, &record(steps), BASE, &images()).unwrap();
    let manifest = serde_json::from_slice(&edited.manifest).unwrap();
    (manifest, edited.atlas.map(|bytes| atlas::read(&bytes).unwrap()), edited.outcomes)
}

fn names(manifest: &Value) -> Vec<&str> {
    manifest["anime25dPlayback"]["layers"].as_array().unwrap().iter().map(|layer| layer["name"].as_str().unwrap()).collect()
}

fn pixel(atlas: &atlas::Atlas, x: u32, y: u32) -> [u8; 4] {
    let at = ((y * atlas.width + x) * 4) as usize;
    atlas.pixels[at..at + 4].try_into().unwrap()
}

#[test]
fn removing_a_piece_takes_its_layers_moving_parts_and_own_turn_keys() {
    let (manifest, atlas, outcomes) = run(json!([{ "op": "remove", "target": "earwear:birdcage@l" }]));
    assert_eq!(outcomes, [Outcome::Done]);
    assert!(atlas.is_none(), "a removal leaves the atlas's bytes as they were");
    assert!(!names(&manifest).contains(&"earwear:birdcage@l"));
    assert!(names(&manifest).contains(&"earwear:birdcage@r"));
    let playback = &manifest["anime25dPlayback"];
    let parts = playback["partProfile"]["parts"].as_array().unwrap();
    assert_eq!(parts.len(), 1);
    assert_eq!(parts[0]["layer"], "neckwear");
    assert!(playback["turnKeyforms"].get("earwear:birdcage@l").is_none());
    assert!(playback["turnKeyforms"].get("face").is_some());
}

#[test]
fn a_coarse_class_names_only_the_layers_that_name_no_piece() {
    let (_, _, outcomes) = run(json!([{ "op": "remove", "target": "earwear" }]));
    assert_eq!(outcomes, [Outcome::Skipped(Skip::TargetMissing)]);
    let (manifest, _, outcomes) = run(json!([{ "op": "remove", "target": "neckwear" }]));
    assert_eq!(outcomes, [Outcome::Done]);
    assert!(!names(&manifest).contains(&"neckwear"));
    // The class's turn key is shared by what else wears it: it stays.
    assert!(manifest["anime25dPlayback"]["turnKeyforms"].get("face").is_some());
}

#[test]
fn the_body_is_not_a_record_s_to_change() {
    let (manifest, _, outcomes) = run(json!([
        { "op": "remove", "target": "front-hair" },
        { "op": "recolor", "target": "back-hair", "hue": 30, "saturation": 0, "lightness": 0 }
    ]));
    assert_eq!(outcomes, [Outcome::Skipped(Skip::NotEditable), Outcome::Skipped(Skip::NotEditable)]);
    assert!(names(&manifest).contains(&"front-hair"));
}

#[test]
fn recolouring_turns_the_piece_s_colours_and_nothing_else() {
    let (_, atlas, outcomes) = run(json!([{ "op": "recolor", "target": "topwear:bow", "hue": 120, "saturation": 0, "lightness": 0 }]));
    assert_eq!(outcomes, [Outcome::Done]);
    let atlas = atlas.expect("a recolour writes the atlas");
    let [r, g, b, a] = pixel(&atlas, 55, 4);
    assert!(g > r && g > b && a == 255, "red turned a third of the way round is green: {r} {g} {b}");
    assert_eq!(pixel(&atlas, 52, 0), [40, 40, 40, 255], "grey stays grey");
    assert_eq!(pixel(&atlas, 53, 0), [200, 30, 40, 0], "a clear pixel is left alone");
    assert_eq!(pixel(&atlas, 20, 4), [30, 60, 160, 255], "the cardigan is another piece");
    assert_eq!(pixel(&atlas, 51, 4), [0, 0, 0, 0], "the gutter beside the cut is untouched");
}

#[test]
fn lightness_alone_moves_grey_too() {
    assert_eq!(recolor::shift([40, 40, 40], shift_of(0, 0, 20)), [83, 83, 83]);
    assert_eq!(recolor::shift([200, 30, 40], shift_of(0, 0, 0)), [200, 30, 40]);
    assert_eq!(recolor::shift([200, 30, 40], shift_of(0, -100, 0)), [115, 115, 115]);
}

fn shift_of(hue: i32, saturation: i32, lightness: i32) -> recolor::Shift {
    recolor::Shift { hue, saturation, lightness, tint: [1.0; 3] }
}

#[test]
fn a_tint_multiplies_what_the_shift_made() {
    let rose = [230, 120, 150];
    let tinted = |rgb: [u8; 3], strength: u32, lightness: i32| {
        recolor::shift(rgb, recolor::Shift { tint: recolor::factors(rose, strength), ..shift_of(0, 0, lightness) })
    };
    assert_eq!(tinted([255, 255, 255], 100, 0), rose, "white takes the colour itself");
    assert_eq!(tinted([128, 128, 128], 100, 0), [115, 60, 75], "a grey takes a darker one: the shading stays");
    assert_eq!(tinted([0, 0, 0], 100, 0), [0, 0, 0], "black stays black");
    assert_eq!(tinted([0, 0, 0], 100, 50), [115, 60, 75], "made lighter in the same step, it takes the colour too");
    assert_eq!(tinted([255, 255, 255], 50, 0), [243, 188, 203], "half of it, halfway");
    let steel = recolor::Shift { tint: recolor::factors([0x3a, 0x6e, 0xa5], 80), ..shift_of(0, -100, 30) };
    assert_eq!(recolor::shift([2, 2, 2], steel), [30, 42, 56], "rounded once: rounded before the tint too, its green is 43");
    // At no strength, and by white, every colour stays as the shift left it; the shift by nothing keeps it too.
    for r in (0..=255u8).step_by(5) {
        for g in (0..=255u8).step_by(5) {
            for b in (0..=255u8).step_by(5) {
                assert_eq!(tinted([r, g, b], 0, 0), [r, g, b]);
                let white = recolor::Shift { tint: recolor::factors([255; 3], 100), ..shift_of(70, -30, 20) };
                assert_eq!(recolor::shift([r, g, b], white), recolor::shift([r, g, b], shift_of(70, -30, 20)));
            }
        }
    }
}

#[test]
fn a_tint_colours_what_recolouring_changes_and_nothing_else() {
    let steps = json!([{ "op": "recolor", "target": "topwear:bow", "hue": 0, "saturation": 0, "lightness": 0, "tint": { "color": "#8040c0", "strength": 100 } }]);
    let (manifest, atlas, outcomes) = run_with_bow_masks("neckwear", steps.clone());
    assert_eq!(outcomes, [Outcome::Done]);
    let atlas = atlas.expect("a tint writes the atlas");
    assert_eq!(pixel(&atlas, 57, 4), [100, 8, 30, 255], "the bow, its red darkened");
    assert_eq!(pixel(&atlas, 54, 4), [200, 30, 40, 255], "its clasp keeps its colour");
    assert_eq!(pixel(&atlas, 44, 1), [100, 50, 30, 255], "its tails over the choker take it");
    assert_eq!(pixel(&atlas, 44, 6), [200, 200, 40, 255], "the choker does not");
    assert_eq!(pixel(&atlas, 20, 4), [30, 60, 160, 255], "nor the cardigan");
    assert_eq!(manifest["anime25dPlayback"]["editRecord"]["steps"], steps, "the record is carried as it was written");
    let (_, atlas, outcomes) = run(json!([{ "op": "recolor", "target": "headwear", "hue": 0, "saturation": 0, "lightness": 0, "tint": { "color": "#8040c0", "strength": 100 } }]));
    assert_eq!((atlas.is_none(), outcomes), (true, vec![Outcome::Skipped(Skip::SharedCut)]));
}

#[test]
fn a_tint_is_a_lowercase_colour_and_a_percent() {
    let (manifest, atlas) = package();
    let with = |tint: Value| {
        serde_json::from_value::<EditRecord>(json!({
            "recordVersion": 1, "basis": { "sourceMasterAssetId": "master-1" },
            "steps": [{ "op": "recolor", "target": "topwear:bow", "hue": 0, "saturation": 0, "lightness": 0, "tint": tint }]
        }))
    };
    for color in ["8040c0", "#8040C0", "#8040c", "#8040c00", "#+040c0", "#八0c0", ""] {
        let record = with(json!({ "color": color, "strength": 50 })).unwrap();
        assert!(matches!(apply(&manifest, &atlas, &record, BASE), Err(EditError::Record(_))), "{color}");
    }
    let strong = with(json!({ "color": "#8040c0", "strength": 101 })).unwrap();
    assert!(matches!(apply(&manifest, &atlas, &strong, BASE), Err(EditError::Record(_))));
    for tint in [json!({ "color": "#8040c0" }), json!({ "color": "#8040c0", "strength": -1 }), json!({ "color": "#8040c0", "strength": 0.5 }), json!({ "color": "#8040c0", "strength": 50, "mode": "screen" })] {
        assert!(with(tint.clone()).is_err(), "{tint}");
    }
}

#[test]
fn a_cut_another_layer_draws_from_is_not_recoloured() {
    let (_, atlas, outcomes) = run(json!([{ "op": "recolor", "target": "headwear", "hue": 90, "saturation": 0, "lightness": 0 }]));
    assert_eq!(outcomes, [Outcome::Skipped(Skip::SharedCut)]);
    assert!(atlas.is_none(), "nothing was changed, so the atlas's bytes stand");
}

#[test]
fn ordering_draws_the_piece_over_its_reference_and_places_its_z_between() {
    let (manifest, _, outcomes) = run(json!([{ "op": "order", "target": "topwear:bow", "above": "neckwear" }]));
    assert_eq!(outcomes, [Outcome::Done]);
    let order = names(&manifest);
    let bow = order.iter().position(|name| *name == "topwear:bow").unwrap();
    assert_eq!(order[bow - 1], "neckwear");
    let layers = manifest["anime25dPlayback"]["layers"].as_array().unwrap();
    let z = |index: usize| layers[index]["z"].as_f64().unwrap();
    assert!(z(bow - 1) < z(bow) && z(bow) < z(bow + 1));
    let (manifest, _, _) = run(json!([{ "op": "order", "target": "topwear:bow", "below": "back-hair" }]));
    assert_eq!(names(&manifest)[0], "topwear:bow");
    // A coarse class is every layer of it: over the front hair is over all of it.
    let (manifest, _, _) = run(json!([{ "op": "order", "target": "topwear:bow", "above": "front-hair" }]));
    assert_eq!(names(&manifest).last(), Some(&"topwear:bow"));
    let layers = manifest["anime25dPlayback"]["layers"].as_array().unwrap();
    assert_eq!(layers[layers.len() - 1]["z"].as_f64(), Some(8.5), "past the last: halfway to one step on");
}

#[test]
fn ordering_against_itself_or_nothing_is_skipped() {
    let (_, _, outcomes) = run(json!([
        { "op": "order", "target": "topwear:bow", "above": "topwear:bow" },
        { "op": "order", "target": "topwear:bow", "above": "no-such-layer" }
    ]));
    assert_eq!(outcomes, [Outcome::Skipped(Skip::ReferenceMissing), Outcome::Skipped(Skip::ReferenceMissing)]);
}

#[test]
fn motion_sets_a_part_adds_one_or_holds_it_still() {
    let motion = json!({ "motion": "flutter", "anchor": [154, 100], "bone": "chest", "material": "ribbon", "stiffness": 0.2, "weight": 0.25 });
    let (manifest, _, outcomes) = run(json!([
        { "op": "motion", "target": "topwear:bow", "motion": motion },
        { "op": "motion", "target": "neckwear", "motion": null },
        { "op": "motion", "target": "earwear:birdcage@l", "motion": { "motion": "sway", "anchor": [128, 124], "bone": "head", "material": "metal", "stiffness": 0.5, "weight": 0.5 } }
    ]));
    assert_eq!(outcomes, [Outcome::Done; 3]);
    let parts = manifest["anime25dPlayback"]["partProfile"]["parts"].as_array().unwrap();
    assert_eq!(parts.len(), 2);
    assert_eq!(parts[0]["layer"], "earwear:birdcage@l");
    assert_eq!(parts[0]["motion"], "sway");
    assert_eq!(parts[0]["name"], "birdcage earring left", "what it was called stays");
    assert_eq!(parts[1]["layer"], "topwear:bow");
    assert_eq!(parts[1]["separate"], true);
    assert_eq!(parts[1]["box"], json!([152.0, 100.0, 160.0, 108.0]));
}

#[test]
fn a_step_after_its_piece_is_gone_is_skipped_not_failed() {
    let (_, _, outcomes) = run(json!([
        { "op": "remove", "target": "topwear:bow" },
        { "op": "recolor", "target": "topwear:bow", "hue": 10, "saturation": 0, "lightness": 0 }
    ]));
    assert_eq!(outcomes, [Outcome::Done, Outcome::Skipped(Skip::TargetMissing)]);
}

#[test]
fn a_record_of_another_portrait_or_version_is_refused() {
    let (manifest, atlas) = package();
    let mut other = record(json!([]));
    other.basis.source_master_asset_id = "master-2".into();
    assert_eq!(apply(&manifest, &atlas, &other, BASE), Err(EditError::Basis));
    let mut newer = record(json!([]));
    newer.record_version = 2;
    assert!(matches!(apply(&manifest, &atlas, &newer, BASE), Err(EditError::Record(_))));
    let unknown = serde_json::from_value::<EditRecord>(json!({
        "recordVersion": 1, "basis": { "sourceMasterAssetId": "master-1" }, "steps": [{ "op": "replace", "target": "x" }]
    }));
    assert!(unknown.is_err(), "a step this program does not know refuses the record");
    let stray = serde_json::from_value::<EditRecord>(json!({
        "recordVersion": 1, "basis": { "sourceMasterAssetId": "master-1" }, "steps": [{ "op": "remove", "target": "x", "also": 1 }]
    }));
    assert!(stray.is_err(), "nor does a field it does not know");
    let wide = record(json!([{ "op": "recolor", "target": "topwear:bow", "hue": 200, "saturation": 0, "lightness": 0 }]));
    assert!(matches!(apply(&manifest, &atlas, &wide, BASE), Err(EditError::Record(_))));
}

#[test]
fn the_package_carries_its_record_and_base_and_is_not_edited_again() {
    let (manifest, atlas) = package();
    let steps = json!([
        { "op": "remove", "target": "earwear:birdcage@l" },
        { "op": "remove", "target": "nothing" },
        { "op": "recolor", "target": "topwear:bow", "hue": 30, "saturation": 0, "lightness": 0 },
        { "op": "order", "target": "neckwear", "above": "front-hair" },
        { "op": "motion", "target": "earwear:birdcage@r", "motion": null }
    ]);
    let once = apply(&manifest, &atlas, &record(steps.clone()), BASE).unwrap();
    let carried: Value = serde_json::from_slice(&once.manifest).unwrap();
    let playback = &carried["anime25dPlayback"];
    assert_eq!(playback["editRecord"], serde_json::to_value(record(steps.clone())).unwrap(), "skipped steps too");
    assert_eq!(playback["editBase"], json!(BASE));

    // The whole record again, on the package it was made on, makes the same package.
    let again = apply(&manifest, &atlas, &record(steps.clone()), BASE).unwrap();
    assert_eq!((again.manifest, again.atlas), (once.manifest.clone(), once.atlas.clone()));

    // A package a record made is not edited again: a record goes on its base, as a whole.
    let edited_atlas = once.atlas.clone().unwrap();
    assert_eq!(apply(&once.manifest, &edited_atlas, &record(steps), BASE), Err(EditError::Edited));
    let mut stray: Value = serde_json::from_slice(&manifest).unwrap();
    stray["anime25dPlayback"]["editBase"] = json!(BASE);
    assert_eq!(apply(&serde_json::to_vec(&stray).unwrap(), &atlas, &record(json!([])), BASE), Err(EditError::Edited));

    // A base that is not a package id is refused.
    for base in ["", "0123", &BASE.to_uppercase()] {
        assert!(matches!(apply(&manifest, &atlas, &record(json!([])), base), Err(EditError::Record(_))));
    }
}

#[test]
fn the_rest_of_the_manifest_is_kept_as_it_came() {
    let (manifest, atlas) = package();
    let edited = apply(&manifest, &atlas, &record(json!([])), BASE).unwrap();
    let before: Value = serde_json::from_slice(&manifest).unwrap();
    let after: Value = serde_json::from_slice(&edited.manifest).unwrap();
    assert_eq!(after, before);
    assert_eq!(edited.manifest, serde_json::to_vec(&sorted(before)).unwrap());
    let text = String::from_utf8(edited.manifest.clone()).unwrap();
    assert!(text.find("\"anime25dPlayback\"").unwrap() < text.find("\"schemaVersion\"").unwrap(), "keys sorted");
    assert_eq!(edited.outcomes, []);
    assert!(edited.atlas.is_none());
}

#[test]
fn before_pieces_a_layer_s_piece_field_means_nothing() {
    let older = |manifest: &mut Value| manifest["anime25dPlayback"]["version"] = json!(8);
    let (manifest, _, outcomes) = run_on(older, json!([{ "op": "remove", "target": "earwear" }]));
    assert_eq!(outcomes, [Outcome::Done], "both earrings are of the class: neither names a piece here");
    assert!(!names(&manifest).iter().any(|name| name.starts_with("earwear")));
    // A layer named like a piece is still found by its name, and a turn family spelt the same is not its to take.
    let (manifest, _, outcomes) = run_on(older, json!([{ "op": "remove", "target": "earwear:birdcage@l" }]));
    assert_eq!(outcomes, [Outcome::Done]);
    assert!(manifest["anime25dPlayback"]["turnKeyforms"].get("earwear:birdcage@l").is_some());
}

#[test]
fn a_layer_taken_off_is_taken_out_of_the_drawing_too() {
    // (All of them layers of `package`, as a drawing must have them.)
    let drawn = |version: u64| {
        move |manifest: &mut Value| {
            let playback = &mut manifest["anime25dPlayback"];
            playback["version"] = json!(version);
            playback["drawing"] = json!({
                "version": 1,
                "switches": [
                    { "layers": ["earwear:birdcage@l", "neckwear"], "axis": "headYaw", "past": 0.4, "back": 0.3, "under": "front-hair" },
                    { "layers": ["earwear:birdcage@l"], "axis": "headYaw", "past": 0.4, "back": 0.3, "under": "front-hair" },
                    { "layers": ["neckwear"], "axis": "headYaw", "past": 0.4, "back": 0.3, "over": "earwear:birdcage@l" }
                ],
                "clips": [
                    { "layers": ["earwear:birdcage@l"], "inside": ["topwear"] },
                    { "layers": ["neckwear"], "inside": ["topwear", "earwear:birdcage@l"], "outside": ["earwear:birdcage@l", "back-hair"] },
                    { "layers": ["headwear"], "outside": ["earwear:birdcage@l"] }
                ]
            });
        }
    };
    let off = json!([{ "op": "remove", "target": "earwear:birdcage@l" }]);
    let (manifest, _, outcomes) = run_on(drawn(10), off.clone());
    assert_eq!(outcomes, [Outcome::Done]);
    assert_eq!(manifest["anime25dPlayback"]["drawing"], json!({
        "version": 1,
        "switches": [{ "layers": ["neckwear"], "axis": "headYaw", "past": 0.4, "back": 0.3, "under": "front-hair" }],
        "clips": [{ "layers": ["neckwear"], "inside": ["topwear"], "outside": ["back-hair"] }]
    }));
    // Before version 10 the field means nothing, and is kept as it came.
    let (manifest, _, _) = run_on(drawn(9), off);
    assert_eq!(manifest["anime25dPlayback"]["drawing"]["switches"].as_array().unwrap().len(), 3);
}

#[test]
fn what_another_layer_is_drawn_only_inside_of_is_not_taken_off_before_it() {
    let inside = |manifest: &mut Value| {
        manifest["anime25dPlayback"]["version"] = json!(10.0);
        manifest["anime25dPlayback"]["drawing"] = json!({ "version": 1, "clips": [{ "layers": ["topwear:bow"], "inside": ["neckwear"] }] });
    };
    let (manifest, _, outcomes) = run_on(inside, json!([{ "op": "remove", "target": "neckwear" }, { "op": "remove", "target": "topwear:bow" }, { "op": "remove", "target": "neckwear" }]));
    assert_eq!(outcomes, [Outcome::Skipped(Skip::HoldsOthers), Outcome::Done, Outcome::Done]);
    assert_eq!(manifest["anime25dPlayback"]["drawing"], json!({ "version": 1, "clips": [] }));
}

#[test]
fn her_own_eyes_and_mouth_are_kept_as_they_came_and_their_layers_are_not_edited() {
    // (With a field of a later player's.)
    let own = json!({ "version": 1, "mouth": { "fill": "mouth-own-fill", "closed": ["neckwear"], "lineWidth": 1.1 }, "eyes": { "R": { "y": [0.1, -2.5e-7, 3] } }, "later": null });
    let drawn = |version: u64| {
        let own = own.clone();
        move |manifest: &mut Value| {
            manifest["anime25dPlayback"]["version"] = json!(version);
            manifest["anime25dPlayback"]["drawing"] = json!({ "version": 1, "clips": [{ "layers": ["earwear:birdcage@l"], "inside": ["topwear"] }], "ownFace": own });
        }
    };
    let steps = json!([
        { "op": "remove", "target": "earwear:birdcage@l" },
        { "op": "assign", "from": "topwear", "mask": square(), "x": 120, "y": 104, "target": "objects:brooch", "label": "胸针", "mount": "torso" },
        { "op": "remove", "target": "neckwear" }
    ]);
    let (manifest, _, outcomes) = run_on(drawn(10), steps.clone());
    assert_eq!(outcomes, [Outcome::Done, Outcome::Done, Outcome::Skipped(Skip::NotEditable)]);
    assert_eq!(manifest["anime25dPlayback"]["drawing"]["ownFace"], own);
    // Before version 10 the field means nothing.
    let (manifest, _, outcomes) = run_on(drawn(9), steps);
    assert_eq!(outcomes, [Outcome::Done; 3]);
    assert_eq!(manifest["anime25dPlayback"]["drawing"]["ownFace"], own);
}

#[test]
fn pixels_brushed_off_a_layer_are_moved_and_cut_as_what_they_were_or_join() {
    let drawn = |manifest: &mut Value| {
        manifest["anime25dPlayback"]["version"] = json!(10);
        manifest["anime25dPlayback"]["drawing"] = json!({
            "version": 1,
            "switches": [
                { "layers": ["topwear"], "axis": "headYaw", "past": 0.4, "back": 0.3, "under": "back-hair" },
                { "layers": ["topwear:bow"], "axis": "headYaw", "past": 0.4, "back": 0.3, "under": "back-hair" },
                { "layers": ["neckwear"], "axis": "headYaw", "past": 0.4, "back": 0.3, "over": "topwear" }
            ],
            "clips": [{ "layers": ["topwear:bow"], "outside": ["topwear"] }, { "layers": ["neckwear"], "inside": ["topwear"] }]
        });
    };
    let brush = |more: Value| {
        let mut step = json!({ "op": "assign", "from": "topwear", "mask": square(), "x": 120, "y": 104 });
        step.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        let (manifest, _, outcomes) = run_on(drawn, json!([step]));
        assert_eq!(outcomes, [Outcome::Done]);
        manifest["anime25dPlayback"]["drawing"].clone()
    };
    let lists = |drawing: &Value| {
        json!([drawing["switches"][0]["layers"], drawing["switches"][1]["layers"], drawing["clips"][0]["layers"], drawing["clips"][0]["outside"], drawing["clips"][1]["inside"], drawing["switches"][2]["over"]])
    };
    let own = brush(json!({ "target": "objects:brooch", "label": "胸针", "mount": "torso" }));
    assert_eq!(lists(&own), json!([["topwear", "objects:brooch"], ["topwear:bow"], ["topwear:bow"], ["topwear", "objects:brooch"], ["topwear", "objects:brooch"], "objects:brooch"]));
    let joined = brush(json!({ "target": "topwear:bow" }));
    assert_eq!(lists(&joined), json!([["topwear"], ["topwear:bow", "topwear:bow.brush"], ["topwear:bow"], ["topwear", "topwear:bow.brush"], ["topwear", "topwear:bow.brush"], "topwear:bow.brush"]));
}

#[test]
fn a_body_piece_is_not_a_record_s_to_change() {
    let skin = |manifest: &mut Value| {
        let playback = &mut manifest["anime25dPlayback"];
        playback["layers"][1]["piece"] = json!("skin");
        playback["pieces"] = json!({ "version": 1, "pieces": [{ "id": "skin", "kind": "body" }] });
    };
    let (_, _, outcomes) = run_on(skin, json!([
        { "op": "recolor", "target": "skin", "hue": 40, "saturation": 0, "lightness": 0 },
        { "op": "remove", "target": "skin" }
    ]));
    assert_eq!(outcomes, [Outcome::Skipped(Skip::NotEditable); 2]);
}

#[test]
fn a_new_moving_part_stops_at_the_most_the_profile_holds() {
    let full = |manifest: &mut Value| {
        let parts = manifest["anime25dPlayback"]["partProfile"]["parts"].as_array_mut().unwrap();
        while parts.len() < MAX_PARTS {
            let mut part = parts[1].clone();
            part["layer"] = json!("back-hair");
            parts.push(part);
        }
    };
    let motion = json!({ "motion": "sway", "anchor": [154, 100], "bone": "chest", "material": "ribbon", "stiffness": 0.2, "weight": 0.25 });
    let (manifest, _, outcomes) = run_on(full, json!([
        { "op": "motion", "target": "topwear:bow", "motion": motion },
        { "op": "motion", "target": "neckwear", "motion": motion }
    ]));
    assert_eq!(outcomes, [Outcome::Skipped(Skip::TooManyParts), Outcome::Done], "changing one it has is not adding one");
    assert_eq!(manifest["anime25dPlayback"]["partProfile"]["parts"].as_array().unwrap().len(), MAX_PARTS);
}

#[test]
fn motion_writes_the_piece_table_s_entry_as_it_writes_the_parts() {
    // The table lists the bow (still), the left earring and the choker's class (each dangling, as the import found
    // them), and not the right earring.
    let found = json!({ "motion": "dangle", "anchor": [128, 124], "bone": "head", "material": "metal", "stiffness": 0.7, "weight": 0.6 });
    let table = |manifest: &mut Value| {
        manifest["anime25dPlayback"]["pieces"] = json!({ "version": 1, "pieces": [
            { "id": "topwear:bow", "label": "bow", "kind": "garment", "source": "ai-vision" },
            { "id": "earwear:birdcage@l", "label": "earring", "kind": "accessory", "side": "L", "source": "ai-vision", "motion": found },
            { "id": "neckwear", "label": "choker", "kind": "accessory", "source": "ai-vision", "motion": found }
        ] });
    };
    let flutter = json!({ "motion": "flutter", "anchor": [154.5, 100], "bone": "chest", "material": "ribbon", "stiffness": 0.2, "weight": 0.25 });
    let sway = json!({ "motion": "sway", "anchor": [128, 124], "bone": "head", "material": "metal", "stiffness": 0.5, "weight": 0.5 });
    let steps = json!([
        { "op": "motion", "target": "topwear:bow", "motion": flutter },
        { "op": "motion", "target": "earwear:birdcage@l", "motion": sway },
        { "op": "motion", "target": "neckwear", "motion": null },
        { "op": "motion", "target": "earwear:birdcage@r", "motion": sway }
    ]);
    let (manifest, _, outcomes) = run_on(table, steps.clone());
    assert_eq!(outcomes, [Outcome::Done; 4]);
    let playback = &manifest["anime25dPlayback"];
    let entries = playback["pieces"]["pieces"].as_array().unwrap();
    let entry = |id: &str| entries.iter().find(|piece| piece["id"] == id).unwrap();
    // Each entry says what the part of its piece says, field for field.
    let part = |layer: &str| playback["partProfile"]["parts"].as_array().unwrap().iter().find(|part| part["layer"] == layer).unwrap();
    for id in ["topwear:bow", "earwear:birdcage@l"] {
        let moves = entry(id)["motion"].as_object().unwrap();
        assert_eq!(moves.len(), 6, "{id}");
        for (key, value) in moves {
            assert_eq!(&part(id)[key], value, "{id} {key}");
        }
    }
    assert_eq!(entry("topwear:bow")["motion"]["motion"], "flutter");
    assert_eq!(entry("earwear:birdcage@l")["motion"]["motion"], "sway");
    // Held still, it says so; what else the entry says stays.
    assert_eq!(entry("neckwear"), &json!({ "id": "neckwear", "label": "choker", "kind": "accessory", "source": "ai-vision", "motion": null }));
    // A piece the table does not list gets its part and no entry.
    assert_eq!(part("earwear:birdcage@r")["motion"], "sway");
    assert_eq!(entries.len(), 3);

    // Named by a layer: the piece that layer is all of is set as a whole, its entry with it. The left earring's one
    // layer under a sub-layer's name, and the choker's under its class's name though it names a piece.
    let renamed = |manifest: &mut Value| {
        table(manifest);
        let playback = &mut manifest["anime25dPlayback"];
        for layer in playback["layers"].as_array_mut().unwrap() {
            if layer["name"] == "earwear:birdcage@l" {
                layer["name"] = json!("earwear:birdcage@l.cage");
            } else if layer["name"] == "neckwear" {
                layer["piece"] = json!("neckwear:choker");
            }
        }
        playback["partProfile"]["parts"][0]["layer"] = json!("earwear:birdcage@l.cage");
        playback["pieces"]["pieces"][2]["id"] = json!("neckwear:choker");
    };
    let (manifest, _, outcomes) = run_on(renamed, json!([
        { "op": "motion", "target": "earwear:birdcage@l.cage", "motion": sway },
        { "op": "motion", "target": "neckwear", "motion": null }
    ]));
    assert_eq!(outcomes, [Outcome::Done; 2]);
    let playback = &manifest["anime25dPlayback"];
    assert_eq!(playback["partProfile"]["parts"], json!([{ "name": "birdcage earring left", "layer": "earwear:birdcage@l.cage", "separate": true,
        "box": [124, 124, 132, 132], "anchor": [128.0, 124.0], "bone": "head", "motion": "sway", "material": "metal", "stiffness": 0.5, "weight": 0.5 }]));
    assert_eq!(playback["pieces"]["pieces"][1]["motion"]["motion"], "sway");
    assert_eq!(playback["pieces"]["pieces"][2], json!({ "id": "neckwear:choker", "label": "choker", "kind": "accessory", "source": "ai-vision", "motion": null }));

    // One sub-layer of a piece of two: its part takes the motion, the piece's entry says what it said.
    let two = |manifest: &mut Value| {
        table(manifest);
        let layers = manifest["anime25dPlayback"]["layers"].as_array_mut().unwrap();
        let right = layers.iter_mut().find(|layer| layer["name"] == "earwear:birdcage@r").unwrap();
        right["name"] = json!("earwear:birdcage@l.chain");
        right["piece"] = json!("earwear:birdcage@l");
    };
    let (manifest, _, outcomes) = run_on(two, json!([{ "op": "motion", "target": "earwear:birdcage@l.chain", "motion": sway }]));
    assert_eq!(outcomes, [Outcome::Done]);
    let playback = &manifest["anime25dPlayback"];
    let moves = |layer: &str| playback["partProfile"]["parts"].as_array().unwrap().iter().find(|part| part["layer"] == layer).unwrap()["motion"].clone();
    assert_eq!((moves("earwear:birdcage@l"), moves("earwear:birdcage@l.chain")), (json!("dangle"), json!("sway")));
    assert_eq!(playback["pieces"]["pieces"][1]["motion"], found);
    // And the piece named whole: both layers' parts and the entry.
    let (manifest, _, outcomes) = run_on(two, json!([{ "op": "motion", "target": "earwear:birdcage@l", "motion": sway }]));
    assert_eq!(outcomes, [Outcome::Done]);
    assert_eq!(manifest["anime25dPlayback"]["pieces"]["pieces"][1]["motion"]["motion"], "sway");

    // One target the whole of two pieces, the step giving only the first a part: the other's entry is not said to move.
    let both = |manifest: &mut Value| {
        table(manifest);
        let playback = &mut manifest["anime25dPlayback"];
        let layers = playback["layers"].as_array_mut().unwrap();
        let right = layers.iter_mut().find(|layer| layer["name"] == "earwear:birdcage@r").unwrap();
        right["name"] = json!("neckwear.gem");
        right["role"] = json!("neckwear");
        right["piece"] = json!("neckwear:gem");
        playback["pieces"]["pieces"].as_array_mut().unwrap().push(json!({ "id": "neckwear:gem", "label": "gem", "kind": "accessory", "source": "ai-vision" }));
    };
    let (manifest, _, outcomes) = run_on(both, json!([{ "op": "motion", "target": "neckwear", "motion": sway }]));
    assert_eq!(outcomes, [Outcome::Done]);
    let entries = &manifest["anime25dPlayback"]["pieces"]["pieces"];
    assert_eq!(entries[2]["motion"]["motion"], "sway");
    assert_eq!(entries[3].get("motion"), None);
    let (manifest, _, _) = run_on(both, json!([{ "op": "motion", "target": "neckwear", "motion": null }]));
    assert_eq!((&manifest["anime25dPlayback"]["pieces"]["pieces"][2]["motion"], &manifest["anime25dPlayback"]["pieces"]["pieces"][3]["motion"]), (&Value::Null, &Value::Null));

    // A step skipped changes no entry.
    let broken = |manifest: &mut Value| {
        table(manifest);
        manifest["anime25dPlayback"]["partProfile"]["parts"] = json!({});
    };
    let (manifest, _, outcomes) = run_on(broken, json!([{ "op": "motion", "target": "earwear:birdcage@l", "motion": sway }]));
    assert_eq!(outcomes, [Outcome::Skipped(Skip::TargetMissing)]);
    assert_eq!(manifest["anime25dPlayback"]["pieces"]["pieces"][1]["motion"], found);

    // Before version 9 the table means nothing and is left as it was.
    let older = |manifest: &mut Value| {
        table(manifest);
        manifest["anime25dPlayback"]["version"] = json!(8);
    };
    let (manifest, _, outcomes) = run_on(older, json!([{ "op": "motion", "target": "earwear:birdcage@l", "motion": sway }]));
    assert_eq!(outcomes, [Outcome::Done]);
    assert_eq!(manifest["anime25dPlayback"]["partProfile"]["parts"][0]["motion"], "sway");
    assert_eq!(manifest["anime25dPlayback"]["pieces"]["pieces"][1]["motion"], found);
}

#[test]
fn a_package_without_moving_parts_gets_a_profile_for_its_first() {
    let none = |manifest: &mut Value| {
        manifest["anime25dPlayback"].as_object_mut().unwrap().remove("partProfile");
    };
    let motion = json!({ "motion": "dangle", "anchor": [128, 124], "bone": "head", "material": "metal", "stiffness": 0.7, "weight": 0.6 });
    let (manifest, _, outcomes) = run_on(none, json!([{ "op": "motion", "target": "earwear:birdcage@r", "motion": motion }]));
    assert_eq!(outcomes, [Outcome::Done]);
    let profile = &manifest["anime25dPlayback"]["partProfile"];
    assert_eq!(profile["source"], "none");
    assert_eq!(profile["parts"][0]["layer"], "earwear:birdcage@r");
}

#[test]
fn ordering_compares_with_the_reference_s_own_place_even_where_z_and_index_disagree() {
    // The front hair stacks at 40 though it is fifth in the list, and the layer after it gives no z.
    let skewed = |manifest: &mut Value| {
        let layers = manifest["anime25dPlayback"]["layers"].as_array_mut().unwrap();
        layers[3]["z"] = json!(40);
        layers[4].as_object_mut().unwrap().remove("z");
    };
    let (manifest, _, outcomes) = run_on(skewed, json!([{ "op": "order", "target": "topwear:bow", "above": "front-hair" }]));
    assert_eq!(outcomes, [Outcome::Done]);
    let layers = manifest["anime25dPlayback"]["layers"].as_array().unwrap();
    let bow = layers.iter().position(|layer| layer["name"] == "topwear:bow").unwrap();
    assert!(layers[bow]["z"].as_f64().unwrap() > 40.0, "over the front hair in the player's comparison too");
    // Under the first layer: below its place.
    let (manifest, _, _) = run(json!([{ "op": "order", "target": "headwear", "below": "back-hair" }]));
    assert_eq!(manifest["anime25dPlayback"]["layers"][0]["z"].as_f64(), Some(-0.5));
    // Past what the format allows: skipped, nothing moved.
    let edge = |manifest: &mut Value| manifest["anime25dPlayback"]["layers"][0]["z"] = json!(-16384);
    let (manifest, _, outcomes) = run_on(edge, json!([{ "op": "order", "target": "headwear", "below": "back-hair" }]));
    assert_eq!(outcomes, [Outcome::Skipped(Skip::OutOfRange)]);
    assert_eq!(names(&manifest)[0], "back-hair");
}

#[test]
fn cuts_of_one_piece_that_overlap_are_recoloured_once() {
    let twice = |manifest: &mut Value| {
        let layers = manifest["anime25dPlayback"]["layers"].as_array_mut().unwrap();
        let mut copy = layers[6].clone();
        copy["name"] = json!("topwear:bow.knot");
        layers.push(copy);
    };
    let (_, atlas, outcomes) = run_on(twice, json!([{ "op": "recolor", "target": "topwear:bow", "hue": 0, "saturation": 0, "lightness": -50 }]));
    assert_eq!(outcomes, [Outcome::Done]);
    let once = recolor::shift([200, 30, 40], shift_of(0, 0, -50));
    assert_eq!(pixel(&atlas.unwrap(), 55, 4)[..3], once);
}

#[test]
fn text_is_counted_and_trimmed_as_the_reader_does() {
    assert!(record::is_text(&"金".repeat(64), 64), "64 characters of one UTF-16 unit each");
    assert!(!record::is_text(&"金".repeat(65), 64));
    assert!(!record::is_text(&"😀".repeat(33), 64), "two units each");
    assert!(!record::is_text(" \u{3000}\u{feff}", 64), "white space alone is empty");
    let (manifest, atlas) = package();
    let blank = record(json!([{ "op": "motion", "target": "topwear:bow", "motion": { "motion": "sway", "anchor": [0, 0], "bone": "  ", "material": "cloth", "stiffness": 0.5, "weight": 0.5 } }]));
    assert!(matches!(apply(&manifest, &atlas, &blank, BASE), Err(EditError::Record(_))));
}

#[test]
fn a_motion_step_must_say_its_motion() {
    let missing = serde_json::from_value::<EditRecord>(json!({
        "recordVersion": 1, "basis": { "sourceMasterAssetId": "master-1" }, "steps": [{ "op": "motion", "target": "neckwear" }]
    }));
    assert!(missing.is_err(), "a missing motion is not a null one");
}

#[test]
fn the_atlas_written_reads_back_as_the_same_pixels() {
    let (width, height) = (37u32, 23u32);
    let pixels: Vec<u8> = (0..width * height * 4).map(|index| (index * 7 % 251) as u8).collect();
    let bytes = atlas::write(&atlas::Atlas { width, height, pixels: pixels.clone() }).unwrap();
    let read = atlas::read(&bytes).unwrap();
    assert_eq!((read.width, read.height), (width, height));
    assert_eq!(read.pixels, pixels);
}

fn hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|byte| format!("{byte:02x}")).collect()
}

/// fixtures/cases.json: each record, and what it makes of the package above, by digest. A change to what any record
/// makes shows here; `EDIT_CASES_UPDATE=1` writes the new digests when the change is meant.
#[test]
fn each_case_makes_the_bytes_it_made_before() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/fixtures/cases.json");
    let mut cases: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let (manifest, atlas) = package();
    let update = std::env::var("EDIT_CASES_UPDATE").as_deref() == Ok("1");
    for case in cases["cases"].as_array_mut().unwrap() {
        let record: EditRecord = serde_json::from_value(case["record"].clone()).unwrap();
        // (`arms`: on the package with an arm's pictures in it, `with_arms`; `"wave"`, with a gesture's model too;
        // `"joints"`, with two gestures' whole models, `arms`.)
        let manifest = if let Some(arms) = case.get("arms") {
            let mut value = serde_json::from_slice(&manifest).unwrap();
            match arms.as_str() {
                Some("wave") => with_wave(&mut value),
                Some("joints") => self::arms(&mut value),
                _ => with_arms(&mut value),
            }
            serde_json::to_vec(&value).unwrap()
        } else {
            manifest.clone()
        };
        // (`head`: with the points she moves about and her face's turn keys, `with_head`.)
        let manifest = if case.get("head").is_some() {
            let mut value = serde_json::from_slice(&manifest).unwrap();
            with_head(&mut value);
            serde_json::to_vec(&value).unwrap()
        } else {
            manifest
        };
        let edited = apply_with_images(&manifest, &atlas, &record, BASE, &images()).unwrap();
        let made = json!({
            "outcomes": edited.outcomes,
            "manifest": hex(&edited.manifest),
            "atlas": edited.atlas.as_deref().map(hex),
        });
        if update {
            case["expect"] = made;
        } else {
            assert_eq!(case["expect"], made, "{}", case["name"]);
        }
    }
    if update {
        // Keys sorted, whichever order the test build's serde_json keeps: the file changes only where a digest does.
        std::fs::write(path, serde_json::to_string_pretty(&sorted(cases)).unwrap() + "\n").unwrap();
    }
}

fn layer<'a>(manifest: &'a Value, name: &str) -> &'a Value {
    manifest["anime25dPlayback"]["layers"].as_array().unwrap().iter().find(|layer| layer["name"] == name).unwrap()
}

/// A layer's cut, in whole pixels, of an atlas.
fn cut_in(layer: &Value, atlas: &atlas::Atlas) -> [u32; 4] {
    cut_of(layer, atlas.width, atlas.height).unwrap()
}

#[test]
fn adding_makes_a_layer_of_the_image_mounted_and_stacked_where_asked() {
    // The bow taken off first leaves room for the star beside where it was.
    let (manifest, atlas, outcomes) = run(json!([
        { "op": "remove", "target": "topwear:bow" },
        { "op": "add", "target": "headwear:clip-star@l", "label": "星星发夹", "image": star(), "x": 112.5, "y": 98,
          "mount": "front-hair", "above": "front-hair" }
    ]));
    assert_eq!(outcomes, [Outcome::Done; 2]);
    let atlas = atlas.expect("the image is put into the atlas");
    assert_eq!((atlas.width, atlas.height), (64, 32), "it fit where the bow was: the atlas did not grow");
    let star_layer = layer(&manifest, "headwear:clip-star@l");
    assert_eq!(star_layer["role"], "headwear");
    assert_eq!(star_layer["group"], "head");
    assert_eq!(star_layer["side"], "L");
    assert_eq!(star_layer["mount"], "front-hair");
    assert_eq!(star_layer["piece"], "headwear:clip-star@l", "version 9 names its piece");
    assert_eq!(
        [&star_layer["x"], &star_layer["y"], &star_layer["w"], &star_layer["h"]],
        [&json!(112.5), &json!(98.0), &json!(6), &json!(6)]
    );
    // Its pixels, 1:1, where its cut says, and the gutter about them clear.
    let [x0, y0, x1, y1] = cut_in(star_layer, &atlas);
    assert_eq!([x1 - x0, y1 - y0], [6, 6]);
    assert_eq!(pixel(&atlas, x0 + 3, y0 + 3), [240, 200, 40, 255]);
    assert_eq!(pixel(&atlas, x0, y0)[3], 0);
    // Over every front-hair layer: last drawn, highest.
    let order = names(&manifest);
    assert_eq!(order.last(), Some(&"headwear:clip-star@l"));
    // The piece table lists it, made by a person, following what it is mounted on.
    let entry = manifest["anime25dPlayback"]["pieces"]["pieces"]
        .as_array()
        .unwrap()
        .iter()
        .find(|piece| piece["id"] == "headwear:clip-star@l")
        .unwrap()
        .clone();
    assert_eq!(
        entry,
        json!({ "id": "headwear:clip-star@l", "label": "星星发夹", "kind": "accessory", "side": "L", "host": "front-hair",
        "follow": "host", "source": "human", "motion": null })
    );
}

#[test]
fn an_added_piece_is_a_piece_like_any_other() {
    let (manifest, atlas, outcomes) = run(json!([
        { "op": "remove", "target": "neckwear" },
        { "op": "add", "target": "objects:brooch", "label": "胸针", "image": star(), "x": 120, "y": 104, "mount": "torso", "below": "topwear:bow",
          "motion": { "motion": "sway", "anchor": [123, 104], "bone": "chest", "material": "metal", "stiffness": 0.5, "weight": 0.5 } },
        { "op": "recolor", "target": "objects:brooch", "hue": 180, "saturation": 0, "lightness": 0 },
        { "op": "order", "target": "objects:brooch", "above": "topwear:bow" }
    ]));
    assert_eq!(outcomes, [Outcome::Done; 4]);
    let brooch = layer(&manifest, "objects:brooch");
    assert_eq!(brooch["group"], "body", "an object takes its mount's group");
    let order = names(&manifest);
    assert_eq!(order[order.iter().position(|name| *name == "objects:brooch").unwrap() - 1], "topwear:bow");
    let parts = manifest["anime25dPlayback"]["partProfile"]["parts"].as_array().unwrap();
    let part = parts.iter().find(|part| part["layer"] == "objects:brooch").unwrap();
    assert_eq!((&part["motion"], &part["box"]), (&json!("sway"), &json!([120.0, 104.0, 126.0, 110.0])));
    let atlas = atlas.unwrap();
    let [x0, y0, ..] = cut_in(brooch, &atlas);
    let [r, g, b, _] = pixel(&atlas, x0 + 3, y0 + 3);
    assert!(b > r && g > r, "yellow turned half way round is blue: {r} {g} {b}");
    // And taken off again, with its moving part and table entry.
    let (manifest, _, outcomes) = run(json!([
        { "op": "remove", "target": "neckwear" },
        { "op": "add", "target": "objects:brooch", "label": "胸针", "image": star(), "x": 120, "y": 104, "mount": "torso", "above": "topwear",
          "motion": { "motion": "sway", "anchor": [123, 104], "bone": "chest", "material": "metal", "stiffness": 0.5, "weight": 0.5 } },
        { "op": "remove", "target": "objects:brooch" }
    ]));
    assert_eq!(outcomes, [Outcome::Done; 3]);
    assert!(!names(&manifest).contains(&"objects:brooch"));
    assert!(manifest["anime25dPlayback"]["pieces"]["pieces"].as_array().unwrap().is_empty());
    assert_eq!(manifest["anime25dPlayback"]["partProfile"]["parts"].as_array().unwrap().len(), 1);
}

#[test]
fn an_atlas_without_room_grows_below_and_every_cut_keeps_its_pixels() {
    let (before, _) = package();
    let before: Value = serde_json::from_slice(&before).unwrap();
    let (manifest, atlas, outcomes) = run(json!([
        { "op": "add", "target": "headwear:moon", "label": "月亮", "image": moon(), "x": 90, "y": 80, "mount": "back-hair", "above": "headwear" }
    ]));
    assert_eq!(outcomes, [Outcome::Done]);
    let atlas = atlas.unwrap();
    assert_eq!((atlas.width, atlas.height), (64, 32 + 8 + 20));
    assert_eq!(manifest["textures"][0]["height"], 60, "the manifest's record of the atlas follows");
    let (_, old_png) = package();
    let old = atlas::read(&old_png).unwrap();
    for (index, was) in before["anime25dPlayback"]["layers"].as_array().unwrap().iter().enumerate() {
        let now = &manifest["anime25dPlayback"]["layers"]
            .as_array()
            .unwrap()
            .iter()
            .find(|layer| layer["name"] == was["name"])
            .unwrap();
        assert_eq!(cut_in(was, &old), cut_in(now, &atlas), "layer {index} is cut from the same pixels");
    }
    let moon_layer = layer(&manifest, "headwear:moon");
    assert_eq!(cut_in(moon_layer, &atlas), [0, 40, 20, 60]);
    assert_eq!(pixel(&atlas, 10, 50), [90, 200, 240, 255]);
    // Within 8192 a side it grows; past it there is no room.
    let tall = |manifest: &mut Value| {
        manifest["anime25dPlayback"]["version"] = json!(8);
    };
    let (manifest, _, _) = run_on(
        tall,
        json!([
            { "op": "add", "target": "headwear:moon", "label": "月亮", "image": moon(), "x": 90, "y": 80, "mount": "back-hair", "above": "headwear" }
        ]),
    );
    let moon_layer = layer(&manifest, "headwear:moon");
    assert!(moon_layer.get("piece").is_none(), "before version 9 a layer names no piece");
    assert!(manifest["anime25dPlayback"].get("pieces").is_none());
}

#[test]
fn an_addition_that_does_not_fit_the_package_is_skipped() {
    let add = |id: &str, mount: &str, above: &str| json!({ "op": "add", "target": id, "label": "x", "image": star(), "x": 0, "y": 0, "mount": mount, "above": above });
    let (manifest, atlas, outcomes) = run(json!([
        add("earwear:birdcage@l", "front-hair", "front-hair"),
        add("headwear:clip", "ears@l", "front-hair"),
        add("headwear:clip", "front-hair", "no-such-layer"),
        add("headwear:clip", "earwear:hoop@r", "front-hair")
    ]));
    assert_eq!(
        outcomes,
        [
            Outcome::Skipped(Skip::Exists),
            Outcome::Skipped(Skip::MountMissing),
            Outcome::Skipped(Skip::ReferenceMissing),
            Outcome::Skipped(Skip::MountMissing),
        ]
    );
    assert!(atlas.is_none());
    assert_eq!(names(&manifest).len(), 9);
    let full = |manifest: &mut Value| {
        let layers = manifest["anime25dPlayback"]["layers"].as_array_mut().unwrap();
        while layers.len() < MAX_LAYERS {
            let mut copy = layers[0].clone();
            copy["name"] = json!(format!("back-hair-{}", layers.len()));
            layers.push(copy);
        }
    };
    let (_, _, outcomes) = run_on(full, json!([add("headwear:clip", "front-hair", "front-hair")]));
    assert_eq!(outcomes, [Outcome::Skipped(Skip::TooManyLayers)]);
}

#[test]
fn a_record_s_images_are_supplied_beside_it_and_checked() {
    let (manifest, atlas) = package();
    let steps = json!([
        { "op": "add", "target": "headwear:clip", "label": "发夹", "image": star(), "x": 0, "y": 0, "mount": "front-hair", "above": "front-hair" },
        { "op": "assign", "target": "objects:x", "label": "x", "from": "topwear", "mask": square(), "x": 0, "y": 0 },
        { "op": "add", "target": "headwear:clip-b", "label": "发夹", "image": star(), "x": 0, "y": 0, "mount": "front-hair", "above": "front-hair" }
    ]);
    assert_eq!(record(steps.clone()).images(), [star(), square()]);
    assert!(matches!(apply(&manifest, &atlas, &record(steps.clone()), BASE), Err(EditError::Image(_))), "not supplied");
    let mut wrong = images();
    let star_bytes = wrong.remove(&star()).unwrap();
    wrong.insert(star(), star_bytes[..star_bytes.len() - 1].to_vec());
    assert!(
        matches!(apply_with_images(&manifest, &atlas, &record(steps.clone()), BASE, &wrong), Err(EditError::Image(_))),
        "not that image"
    );
    let mut grey = images();
    let png = {
        let mut bytes = Vec::new();
        let mut encoder = png::Encoder::new(&mut bytes, 2, 2);
        encoder.set_color(png::ColorType::Grayscale);
        encoder.write_header().unwrap().write_image_data(&[0, 0, 0, 0]).unwrap();
        bytes
    };
    let hash = image_id(&png);
    grey.insert(hash.clone(), png);
    let steps = json!([{ "op": "add", "target": "headwear:clip", "label": "发夹", "image": hash, "x": 0, "y": 0, "mount": "front-hair", "above": "front-hair" }]);
    assert!(
        matches!(apply_with_images(&manifest, &atlas, &record(steps), BASE, &grey), Err(EditError::Image(_))),
        "not RGBA"
    );
}

#[test]
fn an_addition_is_well_formed_or_the_record_is_refused() {
    let (manifest, atlas) = package();
    let refused = |step: Value| {
        let record = serde_json::from_value::<EditRecord>(
            json!({ "recordVersion": 1, "basis": { "sourceMasterAssetId": "master-1" }, "steps": [step] }),
        );
        record.is_err() || matches!(apply_with_images(&manifest, &atlas, &record.unwrap(), BASE, &images()), Err(EditError::Record(_)))
    };
    let add = |id: &str, mount: &str| json!({ "op": "add", "target": id, "label": "x", "image": star(), "x": 0, "y": 0, "mount": mount, "above": "front-hair" });
    assert!(!refused(add("headwear:clip", "front-hair")));
    assert!(!refused(add("objects:charm", "topwear:bow")), "on a piece");
    assert!(!refused(add("neckwear:locket", "neck")));
    for (id, mount) in [
        ("headwear:clip-2", "front-hair"),
        ("headwear:clip-l", "front-hair"),
        ("headwear:Clip", "front-hair"),
        ("headwear", "front-hair"),
        ("topwear:patch", "torso"),
        ("headwear:clip", "torso"),
        ("neckwear:locket", "face"),
        ("headwear:clip", "ears"),
        ("headwear:clip", "ear-l"),
    ] {
        assert!(refused(add(id, mount)), "{id} on {mount}");
    }
    let mut both = add("headwear:clip", "front-hair");
    both["below"] = json!("back-hair");
    assert!(refused(both));
    let mut short = add("headwear:clip", "front-hair");
    short["image"] = json!("abc");
    assert!(refused(short));
    assert!(
        refused(
            json!({ "op": "assign", "target": "objects:x", "from": "topwear", "mask": square(), "x": 0, "y": 0, "mount": "torso" })
        ),
        "a mount without a new piece"
    );
    assert!(
        refused(
            json!({ "op": "assign", "target": "topwear", "label": "x", "from": "topwear", "mask": square(), "x": 0, "y": 0 })
        ),
        "a coarse class is no new piece"
    );
    assert!(refused(json!({ "op": "joint", "target": "elbow", "x": 0, "y": 0 })));
    assert!(refused(json!({ "op": "joint", "target": "elbowL", "x": 0, "y": 20000 })));
}

#[test]
fn assigning_moves_the_masked_pixels_into_a_new_piece_over_where_they_were() {
    // The mask covers canvas (120, 104)–(124, 108): the cardigan's pixels at (20, 4)–(24, 8) of the atlas.
    let (manifest, atlas, outcomes) = run(json!([
        { "op": "remove", "target": "neckwear" },
        { "op": "assign", "target": "objects:brooch", "label": "胸针", "from": "topwear", "mask": square(), "x": 120, "y": 104, "mount": "torso" }
    ]));
    assert_eq!(outcomes, [Outcome::Done; 2]);
    let atlas = atlas.unwrap();
    assert_eq!(pixel(&atlas, 21, 5), [0, 0, 0, 0], "taken out of the cardigan");
    assert_eq!(pixel(&atlas, 19, 5), [30, 60, 160, 255], "the rest of it stays");
    let brooch = layer(&manifest, "objects:brooch");
    assert_eq!(
        [&brooch["x"], &brooch["y"], &brooch["w"], &brooch["h"]],
        [&json!(120.0), &json!(104.0), &json!(4.0), &json!(4.0)]
    );
    assert_eq!((&brooch["depth"], &brooch["group"], &brooch["mount"]), (&json!(1.0), &json!("body"), &json!("torso")));
    let [x0, y0, x1, y1] = cut_in(brooch, &atlas);
    assert_eq!([x1 - x0, y1 - y0], [4, 4]);
    assert_eq!(pixel(&atlas, x0, y0), [30, 60, 160, 255]);
    let order = names(&manifest);
    assert_eq!(
        order[order.iter().position(|name| *name == "objects:brooch").unwrap() - 1],
        "topwear",
        "drawn right over it"
    );
    let entry = &manifest["anime25dPlayback"]["pieces"]["pieces"][0];
    assert_eq!(
        (&entry["id"], &entry["host"], &entry["follow"]),
        (&json!("objects:brooch"), &json!("torso"), &json!("host"))
    );
}

#[test]
fn assigning_to_a_piece_the_package_has_makes_a_layer_of_that_piece() {
    let (manifest, _, outcomes) = run(json!([
        { "op": "remove", "target": "neckwear" },
        { "op": "assign", "target": "topwear:bow", "from": "topwear", "mask": square(), "x": 120, "y": 104 },
        { "op": "recolor", "target": "topwear:bow", "hue": 90, "saturation": 0, "lightness": 0 }
    ]));
    assert_eq!(outcomes, [Outcome::Done; 3]);
    let joined = layer(&manifest, "topwear:bow.brush");
    assert_eq!(
        (&joined["piece"], &joined["role"], &joined["depth"]),
        (&json!("topwear:bow"), &json!("topwear"), &json!(1.0))
    );
}

#[test]
fn an_assignment_that_does_not_fit_the_package_is_skipped() {
    let assign = |target: &str, label: Option<&str>, from: &str, x: f64| {
        let y = if from == "front-hair" { 116 } else { 104 };
        let mut step = json!({ "op": "assign", "target": target, "from": from, "mask": square(), "x": x, "y": y });
        if let Some(label) = label {
            step["label"] = json!(label);
        }
        step
    };
    let (_, atlas, outcomes) = run(json!([
        assign("objects:a", Some("a"), "nothing", 120.0),
        assign("objects:a", Some("a"), "face", 120.0),
        assign("topwear:bow", Some("a"), "topwear", 120.0),
        assign("topwear:shirt", None, "topwear", 120.0),
        assign("objects:a", Some("a"), "topwear", 400.0),
        assign("objects:a", Some("a"), "headwear", 152.0)
    ]));
    assert_eq!(
        outcomes,
        [
            Outcome::Skipped(Skip::ReferenceMissing),
            Outcome::Skipped(Skip::ReferenceMissing),
            Outcome::Skipped(Skip::Exists),
            Outcome::Skipped(Skip::TargetMissing),
            Outcome::Skipped(Skip::MaskEmpty),
            Outcome::Skipped(Skip::SharedCut),
        ]
    );
    assert!(atlas.is_none());
    let (_, _, outcomes) = run(json!([assign("objects:a", Some("a"), "front-hair", 100.0)]));
    assert_eq!(outcomes, [Outcome::Done], "pixels may be taken out of the hair");
    let (_, _, outcomes) = run(json!([assign("objects:a", None, "topwear", 120.0)]));
    assert_eq!(outcomes, [Outcome::Skipped(Skip::TargetMissing)]);
}

#[test]
fn a_joint_is_put_where_it_is_asked_listed_if_it_was_not() {
    let skeleton = |manifest: &mut Value| {
        manifest["anime25dPlayback"]["anchors"]["skeleton"] =
            json!({ "model": "pose", "joints": { "elbowL": { "x": 10, "y": 20, "score": 0.9 } } });
    };
    let (manifest, atlas, outcomes) = run_on(
        skeleton,
        json!([
            { "op": "joint", "target": "elbowL", "x": 12.5, "y": 22 },
            { "op": "joint", "target": "wristL", "x": 30, "y": 40 }
        ]),
    );
    assert_eq!(outcomes, [Outcome::Done; 2]);
    assert!(atlas.is_none());
    let joints = &manifest["anime25dPlayback"]["anchors"]["skeleton"]["joints"];
    assert_eq!(joints["elbowL"], json!({ "x": 12.5, "y": 22.0, "score": 0.9 }));
    assert_eq!(joints["wristL"], json!({ "x": 30.0, "y": 40.0, "score": 1 }));
    let (manifest, _, _) = run(json!([{ "op": "joint", "target": "nose", "x": 1, "y": 2 }]));
    assert_eq!(
        manifest["anime25dPlayback"]["anchors"]["skeleton"],
        json!({ "model": "edit-record", "joints": { "nose": { "x": 1.0, "y": 2.0, "score": 1 } } })
    );
}

#[test]
fn the_rig_manifest_s_parts_keep_their_pixels_and_follow_a_grown_atlas() {
    // A part of the rig manifest drawn from where the bow was: nothing new is laid over it, and when the atlas grows
    // its texture coordinates name the same pixels.
    let drawn = |manifest: &mut Value| {
        manifest["parts"] = json!([
            { "id": "a25d-bow", "textureId": "atlas", "vertices": [
                { "position": { "x": 0, "y": 0 }, "uv": { "x": 0.8125, "y": 0 } },
                { "position": { "x": 1, "y": 1 }, "uv": { "x": 1, "y": 0.25 } }
            ] },
            { "id": "other", "textureId": "elsewhere", "vertices": [{ "uv": { "x": 0.5, "y": 0.5 } }] }
        ]);
    };
    let (manifest, atlas, outcomes) = run_on(
        drawn,
        json!([
            { "op": "remove", "target": "topwear:bow" },
            { "op": "add", "target": "headwear:clip-star@l", "label": "星星发夹", "image": star(), "x": 112.5, "y": 98, "mount": "front-hair", "above": "front-hair" }
        ]),
    );
    assert_eq!(outcomes, [Outcome::Done; 2]);
    let atlas = atlas.unwrap();
    assert_eq!((atlas.width, atlas.height), (64, 46), "no room left beside the part: it grew");
    let parts = &manifest["parts"];
    assert_eq!(parts[0]["vertices"][0]["uv"], json!({ "x": 0.8125, "y": 0 }), "zero stays as written");
    assert_eq!(parts[0]["vertices"][1]["uv"]["y"].as_f64().unwrap() * 46.0, 8.0);
    assert_eq!(
        parts[1]["vertices"][0]["uv"],
        json!({ "x": 0.5, "y": 0.5 }),
        "another texture's part is not this atlas's"
    );
    assert_eq!(manifest["textures"][0]["height"], 46);
}

#[test]
fn a_recolour_before_an_addition_shares_the_atlas_with_it() {
    let (manifest, atlas, outcomes) = run(json!([
        { "op": "recolor", "target": "topwear:bow", "hue": 120, "saturation": 0, "lightness": 0 },
        { "op": "remove", "target": "neckwear" },
        { "op": "add", "target": "headwear:clip", "label": "发夹", "image": star(), "x": 0, "y": 0, "mount": "front-hair", "above": "front-hair" },
        { "op": "assign", "target": "objects:brooch", "label": "胸针", "from": "topwear", "mask": square(), "x": 120, "y": 104, "mount": "torso" }
    ]));
    assert_eq!(outcomes, [Outcome::Done; 4]);
    let atlas = atlas.unwrap();
    let bow = cut_in(layer(&manifest, "topwear:bow"), &atlas);
    let [r, g, _, _] = pixel(&atlas, bow[0] + 3, bow[1] + 4);
    assert!(g > r, "the recolour stands in the atlas the later steps grew");
}

#[test]
fn assigning_maps_the_canvas_to_a_cut_drawn_at_another_scale() {
    // The cardigan drawn twice its cut's size: its 16 × 16 pixels cover 32 × 32 of the canvas from (116, 100).
    let doubled = |manifest: &mut Value| {
        let layers = manifest["anime25dPlayback"]["layers"].as_array_mut().unwrap();
        layers[1]["w"] = json!(32);
        layers[1]["h"] = json!(32);
    };
    // A 4 × 4 mask at (124, 108) covers the middles of cut pixels (20, 4)–(21, 5): two by two.
    let (manifest, atlas, outcomes) = run_on(doubled, json!([
        { "op": "remove", "target": "neckwear" },
        { "op": "assign", "target": "objects:brooch", "label": "胸针", "from": "topwear", "mask": square(), "x": 124, "y": 108 }
    ]));
    assert_eq!(outcomes, [Outcome::Done; 2]);
    let atlas = atlas.unwrap();
    for (x, y) in [(20, 4), (21, 5)] {
        assert_eq!(pixel(&atlas, x, y)[3], 0, "({x}, {y}) moved");
    }
    for (x, y) in [(19, 4), (22, 4), (20, 6)] {
        assert_eq!(pixel(&atlas, x, y)[3], 255, "({x}, {y}) stays");
    }
    let brooch = layer(&manifest, "objects:brooch");
    assert_eq!([&brooch["x"], &brooch["y"], &brooch["w"], &brooch["h"]], [&json!(124.0), &json!(108.0), &json!(4.0), &json!(4.0)]);
    assert_eq!(cut_in(brooch, &atlas)[2] - cut_in(brooch, &atlas)[0], 2);
    // A mask lying partly off the layer takes what it covers of it.
    let (manifest, _, outcomes) = run(json!([
        { "op": "remove", "target": "neckwear" },
        { "op": "assign", "target": "objects:edge", "label": "边", "from": "topwear", "mask": square(), "x": 114, "y": 98 }
    ]));
    assert_eq!(outcomes, [Outcome::Done; 2]);
    let edge = layer(&manifest, "objects:edge");
    assert_eq!([&edge["x"], &edge["y"], &edge["w"], &edge["h"]], [&json!(116.0), &json!(100.0), &json!(2.0), &json!(2.0)]);
}

#[test]
fn an_atlas_grows_wider_for_a_wider_image_and_not_past_what_the_format_holds() {
    let narrow = |manifest: &mut Value| {
        // Only the back hair, in an atlas 64 wide: the moon (20) is narrower, a wide image is not.
        let playback = &mut manifest["anime25dPlayback"];
        let back = playback["layers"][0].clone();
        playback["layers"] = json!([back]);
    };
    let (manifest, atlas) = package();
    let mut manifest: Value = serde_json::from_slice(&manifest).unwrap();
    narrow(&mut manifest);
    let wide = atlas::write(&atlas::Atlas { width: 70, height: 3, pixels: [9, 9, 9, 255].repeat(210) }).unwrap();
    let mut store = images();
    store.insert(image_id(&wide), wide.clone());
    let steps = json!([{ "op": "add", "target": "headwear:band", "label": "发带", "image": image_id(&wide), "x": 0, "y": 0, "mount": "back-hair", "above": "back-hair" }]);
    let edited = apply_with_images(&serde_json::to_vec(&manifest).unwrap(), &atlas, &record(steps), BASE, &store).unwrap();
    assert_eq!(edited.outcomes, [Outcome::Done]);
    let grown = atlas::read(&edited.atlas.unwrap()).unwrap();
    assert_eq!((grown.width, grown.height), (70, 32 + 8 + 3));
    let after: Value = serde_json::from_slice(&edited.manifest).unwrap();
    assert_eq!(cut_in(&after["anime25dPlayback"]["layers"][0], &grown), [0, 0, 8, 8]);
    assert_eq!(after["textures"][0]["width"], 70);
    // Past 8192 a side there is no room.
    let tall = atlas::write(&atlas::Atlas { width: 1, height: 8192, pixels: vec![255; 8192 * 4] }).unwrap();
    store.insert(image_id(&tall), tall.clone());
    let steps = json!([{ "op": "add", "target": "headwear:pole", "label": "杆", "image": image_id(&tall), "x": 0, "y": 0, "mount": "back-hair", "above": "back-hair" }]);
    let edited = apply_with_images(&serde_json::to_vec(&manifest).unwrap(), &atlas, &record(steps), BASE, &store).unwrap();
    assert_eq!((edited.outcomes, edited.atlas), (vec![Outcome::Skipped(Skip::AtlasFull)], None));
}

#[test]
fn an_atlas_with_a_cut_between_pixels_is_not_grown() {
    // Written again for a larger atlas, a cut half a pixel off could round to other pixels: no room instead.
    let between = |manifest: &mut Value| manifest["anime25dPlayback"]["layers"][0]["atlas"]["x"] = json!(0.5 / 64.0);
    let (manifest, atlas, outcomes) = run_on(between, json!([
        { "op": "add", "target": "headwear:moon", "label": "月亮", "image": moon(), "x": 90, "y": 80, "mount": "back-hair", "above": "headwear" }
    ]));
    assert_eq!(outcomes, [Outcome::Skipped(Skip::AtlasFull)]);
    assert!(atlas.is_none());
    assert!(!names(&manifest).contains(&"headwear:moon"));
}

#[test]
fn an_added_piece_s_motion_makes_a_profile_where_there_was_none() {
    let none = |manifest: &mut Value| {
        manifest["anime25dPlayback"].as_object_mut().unwrap().remove("partProfile");
    };
    let motion = json!({ "motion": "dangle", "anchor": [3, 0], "bone": "head", "material": "metal", "stiffness": 0.6, "weight": 0.4 });
    let (manifest, _, outcomes) = run_on(none, json!([
        { "op": "add", "target": "headwear:clip", "label": "发夹", "image": star(), "x": 0, "y": 0, "mount": "front-hair", "above": "front-hair", "motion": motion }
    ]));
    assert_eq!(outcomes, [Outcome::Done]);
    let profile = &manifest["anime25dPlayback"]["partProfile"];
    assert_eq!((&profile["source"], &profile["parts"][0]["layer"]), (&json!("none"), &json!("headwear:clip")));
    // A profile whose parts are not a list takes none: the step changes nothing.
    let broken = |manifest: &mut Value| manifest["anime25dPlayback"]["partProfile"]["parts"] = json!(null);
    let (manifest, atlas, outcomes) = run_on(broken, json!([
        { "op": "add", "target": "headwear:clip", "label": "发夹", "image": star(), "x": 0, "y": 0, "mount": "front-hair", "above": "front-hair", "motion": motion }
    ]));
    assert_eq!(outcomes, [Outcome::Skipped(Skip::TargetMissing)]);
    assert!(atlas.is_none() && !names(&manifest).contains(&"headwear:clip"));
}

#[test]
fn before_pieces_a_stray_piece_table_does_not_stop_an_addition() {
    let stray = |manifest: &mut Value| {
        let playback = &mut manifest["anime25dPlayback"];
        playback["version"] = json!(8);
        playback["pieces"] = json!({ "version": 1, "pieces": [{ "id": "headwear:clip" }] });
    };
    let (_, _, outcomes) = run_on(stray, json!([
        { "op": "add", "target": "headwear:clip", "label": "发夹", "image": star(), "x": 0, "y": 0, "mount": "front-hair", "above": "front-hair" }
    ]));
    assert_eq!(outcomes, [Outcome::Done]);
}

#[test]
fn a_joint_without_a_place_to_go_is_skipped() {
    let no_anchors = |manifest: &mut Value| {
        manifest["anime25dPlayback"].as_object_mut().unwrap().remove("anchors");
    };
    let (_, _, outcomes) = run_on(no_anchors, json!([{ "op": "joint", "target": "nose", "x": 1, "y": 2 }]));
    assert_eq!(outcomes, [Outcome::Skipped(Skip::TargetMissing)]);
    let null_skeleton = |manifest: &mut Value| manifest["anime25dPlayback"]["anchors"]["skeleton"] = json!(null);
    let (_, _, outcomes) = run_on(null_skeleton, json!([{ "op": "joint", "target": "nose", "x": 1, "y": 2 }]));
    assert_eq!(outcomes, [Outcome::Skipped(Skip::TargetMissing)]);
}

#[test]
fn a_new_piece_s_mount_pairs_with_its_class_in_assign_as_in_add() {
    let (manifest, atlas) = package();
    let step = json!({ "op": "assign", "target": "headwear:x", "label": "x", "from": "topwear", "mask": square(), "x": 0, "y": 0, "mount": "torso" });
    let record = serde_json::from_value::<EditRecord>(json!({ "recordVersion": 1, "basis": { "sourceMasterAssetId": "master-1" }, "steps": [step] })).unwrap();
    assert!(matches!(apply_with_images(&manifest, &atlas, &record, BASE, &images()), Err(EditError::Record(_))));
}

#[test]
fn a_piece_taken_out_of_a_package_is_what_an_addition_takes() {
    let (manifest, atlas) = package();
    let taken = extract(&manifest, &atlas, "earwear:birdcage@l").unwrap().unwrap();
    assert_eq!((taken.x, taken.y, taken.role.as_str()), (124.0, 124.0, "earwear"));
    assert_eq!(taken.image, image_id(&taken.png));
    let picture = atlas::read(&taken.png).unwrap();
    assert_eq!((picture.width, picture.height), (8, 8));
    assert_eq!(pixel(&picture, 3, 3), [180, 180, 190, 255], "a 1:1 layer gives back its cut's pixels");
    let motion = taken.motion.clone().unwrap();
    assert_eq!((motion.motion, motion.anchor), (MotionKind::Dangle, [128.0, 124.0]));
    assert_eq!((taken.mount, taken.label), (None, None));
    assert!(extract(&manifest, &atlas, "nothing").unwrap().is_none());
    // Fed to `add` on the same package under another id, it makes a piece of the same pixels.
    let mut store = images();
    store.insert(taken.image.clone(), taken.png.clone());
    let steps = json!([
        { "op": "remove", "target": "topwear:bow" },
        { "op": "add", "target": "earwear:birdcage-b@l", "label": "鸟笼", "image": taken.image, "x": taken.x, "y": taken.y, "mount": "front-hair", "above": "earwear:birdcage@l",
          "motion": serde_json::to_value(&motion).unwrap() }
    ]);
    let edited = apply_with_images(&manifest, &atlas, &record(steps), BASE, &store).unwrap();
    assert_eq!(edited.outcomes, [Outcome::Done; 2]);
    let again = extract(&edited.manifest, edited.atlas.as_deref().unwrap(), "earwear:birdcage-b@l").unwrap().unwrap();
    assert_eq!((again.png, again.x, again.y, again.mount.as_deref()), (taken.png, 124.0, 124.0, Some("front-hair")));
}

#[test]
fn a_piece_taken_out_brings_the_chains_it_swings_by() {
    let (manifest, atlas) = package();
    let taken_with = |change: &dyn Fn(&mut Value), target: &str| {
        let mut manifest: Value = serde_json::from_slice(&manifest).unwrap();
        change(&mut manifest["anime25dPlayback"]);
        extract(&serde_json::to_vec(&manifest).unwrap(), &atlas, target).unwrap().unwrap()
    };
    let earring = "earwear:birdcage@l";
    assert_eq!(taken_with(&|_| (), earring).chains, None, "the player's own");
    // Two parts of the layer have some: the first is what the player swings it by, though another part comes before.
    let given = json!([{ "joints": [[128, 124], [127.5, 128], [128, 132]] }, { "joints": [[128, 124], [130, 131]] }]);
    let two = |playback: &mut Value| {
        let parts = playback["partProfile"]["parts"].as_array_mut().unwrap();
        let mut own = parts[0].clone();
        own["stiffness"] = json!(0.2);
        own["chains"] = given.clone();
        let mut later = own.clone();
        later["stiffness"] = json!(0.9);
        later["chains"] = json!([{ "joints": [[1, 1], [2, 2]] }]);
        parts.extend([own, later]);
    };
    let taken = taken_with(&two, earring);
    let chains = vec![vec![[128.0, 124.0], [127.5, 128.0], [128.0, 132.0]], vec![[128.0, 124.0], [130.0, 131.0]]];
    assert_eq!(taken.chains.as_ref(), Some(&chains));
    assert_eq!(taken.motion.as_ref().unwrap().stiffness, 0.2, "it moves as the same part says");
    // Put on another figure as they are, it gives them back.
    let mut store = images();
    store.insert(taken.image.clone(), taken.png.clone());
    let steps = json!([
        { "op": "remove", "target": "topwear:bow" },
        { "op": "add", "target": "earwear:birdcage-b@l", "label": "b", "image": taken.image, "x": taken.x, "y": taken.y, "mount": "front-hair", "above": earring,
          "motion": serde_json::to_value(taken.motion.as_ref().unwrap()).unwrap() },
        { "op": "chain", "target": "earwear:birdcage-b@l", "chains": taken.chains }
    ]);
    let edited = apply_with_images(&manifest, &atlas, &record(steps), BASE, &store).unwrap();
    assert_eq!(edited.outcomes, [Outcome::Done; 3]);
    let again = extract(&edited.manifest, edited.atlas.as_deref().unwrap(), "earwear:birdcage-b@l").unwrap().unwrap();
    assert_eq!((again.chains, again.motion), (taken.chains, taken.motion));
    // Of several layers, the first with some: here the second drawn. A piece split out of a garment is one from version 9 on.
    let knot = |playback: &mut Value| {
        let layers = playback["layers"].as_array_mut().unwrap();
        let mut knot = layers.iter().find(|layer| layer["name"] == "topwear:bow").unwrap().clone();
        knot["name"] = json!("topwear:bow.knot");
        knot["piece"] = json!("topwear:bow");
        layers.push(knot);
        let mut part = playback["partProfile"]["parts"][0].clone();
        part["layer"] = json!("topwear:bow.knot");
        part["chains"] = given.clone();
        playback["partProfile"]["parts"].as_array_mut().unwrap().push(part);
    };
    assert_eq!(taken_with(&knot, "topwear:bow").chains.as_ref(), Some(&chains));
    let older = |playback: &mut Value| {
        knot(playback);
        playback["version"] = json!(8);
    };
    assert_eq!(taken_with(&older, "topwear:bow.knot").chains, None);
    // As many as the format takes, and one more of each.
    let many = |chains: usize, joints: usize| {
        let chain = json!({ "joints": (0..joints).map(|at| json!([128, 124 + at])).collect::<Vec<_>>() });
        taken_with(&|playback| playback["partProfile"]["parts"][0]["chains"] = json!(vec![chain.clone(); chains]), earring).chains
    };
    assert_eq!(many(8, 16).map(|chains| (chains.len(), chains[7].len())), Some((8, 16)));
    assert_eq!((many(9, 2), many(1, 17)), (None, None));
    // Chains the player takes no notice of are none: a part drawn with other things, a layer that swings by none.
    let shared = |playback: &mut Value| playback["partProfile"]["parts"][1]["chains"] = given.clone();
    assert_eq!(taken_with(&shared, "neckwear").chains, None);
    let blouse = |playback: &mut Value| {
        playback["partProfile"]["parts"][0]["layer"] = json!("topwear");
        playback["partProfile"]["parts"][0]["chains"] = given.clone();
    };
    assert_eq!(taken_with(&blouse, "topwear").chains, None);
    // Nor are any a `chain` step would refuse: too few joints, a joint that is not a point.
    for bad in [json!([]), json!([{ "joints": [[1, 1]] }]), json!([{ "joints": [[1, 1], [2]] }]), json!([{ "joints": [[1, 1], [2, 20000]] }]), json!("none")] {
        let broken = |playback: &mut Value| playback["partProfile"]["parts"][0]["chains"] = bad.clone();
        assert_eq!(taken_with(&broken, earring).chains, None, "{bad}");
    }
}

#[test]
fn a_piece_of_several_layers_is_drawn_together_at_their_scales() {
    // The bow as two layers: its own, and a second drawn twice its cut's size half over it, from (156, 100).
    let two = |manifest: &mut Value| {
        let layers = manifest["anime25dPlayback"]["layers"].as_array_mut().unwrap();
        let mut knot = layers[1].clone();
        knot["name"] = json!("topwear:bow.knot");
        knot["piece"] = json!("topwear:bow");
        knot["x"] = json!(156);
        knot["w"] = json!(32);
        knot["h"] = json!(32);
        layers.push(knot);
    };
    let (manifest, atlas) = package();
    let mut manifest: Value = serde_json::from_slice(&manifest).unwrap();
    two(&mut manifest);
    let taken = extract(&serde_json::to_vec(&manifest).unwrap(), &atlas, "topwear:bow").unwrap().unwrap();
    let picture = atlas::read(&taken.png).unwrap();
    assert_eq!((taken.x, taken.y, picture.width, picture.height), (152.0, 100.0, 36, 32));
    assert_eq!(pixel(&picture, 1, 4), [200, 30, 40, 255], "the bow where the knot is not");
    assert_eq!(pixel(&picture, 6, 4), [30, 60, 160, 255], "the knot over it");
    assert_eq!(pixel(&picture, 2, 20)[3], 0, "clear where neither is");
}

#[test]
fn a_mount_taken_out_is_one_an_addition_takes() {
    let hosted = |host: &'static str| {
        move |manifest: &mut Value| {
            manifest["anime25dPlayback"]["pieces"] = json!({ "version": 1, "pieces": [{ "id": "earwear:birdcage@l", "host": host }] });
        }
    };
    for (host, kept) in [("ears@l", Some("ears@l")), ("chest", None), ("head", None)] {
        let (manifest, atlas) = package();
        let mut manifest: Value = serde_json::from_slice(&manifest).unwrap();
        hosted(host)(&mut manifest);
        let taken = extract(&serde_json::to_vec(&manifest).unwrap(), &atlas, "earwear:birdcage@l").unwrap().unwrap();
        assert_eq!(taken.mount.as_deref(), kept, "{host}");
    }
    assert!(mount_fits("earwear", "ears@l") && mount_fits("objects", "torso") && mount_fits("headwear", "topwear:bow"));
    assert!(!mount_fits("headwear", "torso") && !mount_fits("neckwear", "face") && !mount_fits("objects", "chest"));
}

/// The bow's layer taken out of the package (its pixels left in the atlas), a mask of the cardigan's over those
/// pixels in its stead, and an accent of the bow's over the cardigan: version 9's masks (docs/format.md §5.14.4).
fn with_masks(manifest: &mut Value) {
    let playback = &mut manifest["anime25dPlayback"];
    let layers = playback["layers"].as_array_mut().unwrap();
    layers.retain(|layer| layer["name"] != "topwear:bow");
    let topwear = layers.iter_mut().find(|layer| layer["name"] == "topwear").unwrap();
    topwear["pieces"] = json!(["topwear:bow"]);
    topwear["pieceRegions"] = json!([{ "piece": "topwear:bow", "mask": { "x": 52.0 / 64.0, "y": 0, "w": 8.0 / 64.0, "h": 8.0 / 32.0 } }]);
    playback["pieces"] = json!({ "version": 1, "pieces": [{
        "id": "topwear:bow", "label": "蝴蝶结", "kind": "garment", "source": "ai-vision",
        "accents": [{ "label": "扣", "layer": "topwear", "mask": { "x": 32.0 / 64.0, "y": 8.0 / 32.0, "w": 4.0 / 64.0, "h": 4.0 / 32.0 } }]
    }] });
}

fn masks_of(manifest: &Value) -> [&Value; 2] {
    let playback = &manifest["anime25dPlayback"];
    [&layer(manifest, "topwear")["pieceRegions"][0]["mask"], &playback["pieces"]["pieces"][0]["accents"][0]["mask"]]
}

/// A cut (a layer's `atlas`, a mask) in whole pixels of an atlas.
fn rect_in(rect: &Value, atlas: &atlas::Atlas) -> [u32; 4] {
    rect_cut(rect, atlas.width, atlas.height).unwrap()
}

#[test]
fn a_mask_is_a_cut_of_its_own_that_nothing_is_put_over() {
    let (manifest, atlas, outcomes) = run_on(with_masks, json!([
        { "op": "add", "target": "headwear:clip-star@l", "label": "星星发夹", "image": star(), "x": 112.5, "y": 98,
          "mount": "front-hair", "above": "front-hair" }
    ]));
    assert_eq!(outcomes, [Outcome::Done]);
    let atlas = atlas.unwrap();
    let [x0, y0, x1, y1] = cut_in(layer(&manifest, "headwear:clip-star@l"), &atlas);
    for mask in masks_of(&manifest) {
        let [mx0, my0, mx1, my1] = rect_in(mask, &atlas);
        let apart = x1 + atlas::GUTTER <= mx0 || mx1 + atlas::GUTTER <= x0 || y1 + atlas::GUTTER <= my0 || my1 + atlas::GUTTER <= y0;
        assert!(apart, "the star {:?} keeps off the mask {:?}", [x0, y0, x1, y1], [mx0, my0, mx1, my1]);
    }
    // The mask's pixels are as they were: where the bow was drawn.
    let [mx0, my0, ..] = rect_in(masks_of(&manifest)[0], &atlas);
    assert_eq!(pixel(&atlas, mx0 + 4, my0 + 4), [200, 30, 40, 255]);
}

#[test]
fn a_grown_atlas_moves_the_masks_with_the_cuts() {
    let (before, old_png) = package();
    let mut before: Value = serde_json::from_slice(&before).unwrap();
    with_masks(&mut before);
    let old = atlas::read(&old_png).unwrap();
    let (manifest, atlas, outcomes) = run_on(with_masks, json!([
        { "op": "add", "target": "headwear:moon", "label": "月亮", "image": moon(), "x": 90, "y": 80, "mount": "back-hair", "above": "headwear" }
    ]));
    assert_eq!(outcomes, [Outcome::Done]);
    let atlas = atlas.unwrap();
    assert_eq!((atlas.width, atlas.height), (64, 60), "grown below");
    for (was, now) in masks_of(&before).into_iter().zip(masks_of(&manifest)) {
        assert_eq!(rect_in(was, &old), rect_in(now, &atlas), "the same pixels");
        assert_ne!(was["h"], now["h"], "written for the atlas as it now is");
    }
    // A mask between pixels could round to other pixels: the atlas does not grow.
    let between = |manifest: &mut Value| {
        with_masks(manifest);
        manifest["anime25dPlayback"]["pieces"]["pieces"][0]["accents"][0]["mask"]["x"] = json!(32.5 / 64.0);
    };
    let (_, atlas, outcomes) = run_on(between, json!([
        { "op": "add", "target": "headwear:moon", "label": "月亮", "image": moon(), "x": 90, "y": 80, "mount": "back-hair", "above": "headwear" }
    ]));
    assert_eq!(outcomes, [Outcome::Skipped(Skip::AtlasFull)]);
    assert!(atlas.is_none());
}

#[test]
fn the_masks_count_with_the_cuts_toward_what_the_atlas_may_be_cut() {
    // Eight accents each as large as the atlas: past four times over even once it has grown to hold the moon.
    let crowded = |manifest: &mut Value| {
        with_masks(manifest);
        let whole = json!({ "label": "满", "layer": "topwear", "mask": { "x": 0, "y": 0, "w": 1, "h": 1 } });
        manifest["anime25dPlayback"]["pieces"]["pieces"][0]["accents"] = json!(vec![whole; 8]);
    };
    let (_, atlas, outcomes) = run_on(crowded, json!([
        { "op": "add", "target": "headwear:moon", "label": "月亮", "image": moon(), "x": 90, "y": 80, "mount": "back-hair", "above": "headwear" }
    ]));
    assert_eq!(outcomes, [Outcome::Skipped(Skip::AtlasFull)]);
    assert!(atlas.is_none());
}

#[test]
fn every_class_of_piece_may_be_mounted_on() {
    for id in ["eyewear:glasses", "eyewear", "skin", "skin:neckline", "handwear", "handwear:glove@l"] {
        assert!(piece_class(id).is_some(), "{id}");
        assert!(mount_fits("objects", id), "{id}");
    }
    assert_eq!(piece_class("skin:neckline"), Some("skin"));
    assert!(piece_class("hair:lock").is_none() && piece_class("skin:neck-2").is_none());
    let glasses = |manifest: &mut Value| {
        let layer = &mut manifest["anime25dPlayback"]["layers"][7];
        layer["name"] = json!("eyewear:glasses");
        layer["role"] = json!("eyewear");
        layer["piece"] = json!("eyewear:glasses");
    };
    let (manifest, _, outcomes) = run_on(glasses, json!([
        { "op": "remove", "target": "topwear:bow" },
        { "op": "add", "target": "objects:charm", "label": "挂坠", "image": star(), "x": 152, "y": 118,
          "mount": "eyewear:glasses", "above": "eyewear:glasses" }
    ]));
    assert_eq!(outcomes, [Outcome::Done; 2]);
    assert_eq!(layer(&manifest, "objects:charm")["mount"], "eyewear:glasses");
}

#[test]
fn a_garment_made_by_assigning_keeps_its_host_but_follows_its_family() {
    // A garment's layers are played by its family's key whatever they say (docs/format.md §5.14.5): no `mount` on
    // its layer, no `follow`, and what it is worn on still in the table.
    let (manifest, _, outcomes) = run(json!([
        { "op": "remove", "target": "neckwear" },
        { "op": "assign", "target": "topwear:ribbon", "label": "缎带", "from": "topwear", "mask": square(), "x": 120, "y": 104, "mount": "torso" }
    ]));
    assert_eq!(outcomes, [Outcome::Done; 2]);
    assert!(layer(&manifest, "topwear:ribbon").get("mount").is_none());
    let entry = &manifest["anime25dPlayback"]["pieces"]["pieces"][0];
    assert_eq!((&entry["id"], &entry["kind"], &entry["host"]), (&json!("topwear:ribbon"), &json!("garment"), &json!("torso")));
    assert!(entry.get("follow").is_none());
}

#[test]
fn a_new_piece_stops_at_the_most_the_table_lists() {
    let full = |manifest: &mut Value| {
        let pieces: Vec<Value> = (0..MAX_PIECES)
            .map(|index| json!({ "id": format!("objects:p{index}x"), "label": "件", "kind": "accessory", "source": "none" }))
            .collect();
        manifest["anime25dPlayback"]["pieces"] = json!({ "version": 1, "pieces": pieces });
    };
    let (_, _, outcomes) = run_on(full, json!([
        { "op": "remove", "target": "topwear:bow" },
        { "op": "add", "target": "headwear:clip-star@l", "label": "星星发夹", "image": star(), "x": 112.5, "y": 98,
          "mount": "front-hair", "above": "front-hair" },
        { "op": "remove", "target": "neckwear" },
        { "op": "assign", "target": "objects:brooch", "label": "胸针", "from": "topwear", "mask": square(), "x": 120, "y": 104 }
    ]));
    assert_eq!(outcomes, [Outcome::Done, Outcome::Skipped(Skip::TooManyPieces), Outcome::Done, Outcome::Skipped(Skip::TooManyPieces)]);
}

#[test]
fn before_pieces_masks_mounts_and_a_full_table_are_carried_as_they_were() {
    // Version 8 does not define them (docs/format.md §2.5): a stray mask is not moved, a garment keeps its mount on its
    // layer as it always did, and a stray table of 128 stops nothing.
    let older = |manifest: &mut Value| {
        with_masks(manifest);
        manifest["anime25dPlayback"]["version"] = json!(8);
        let pieces: Vec<Value> = (0..MAX_PIECES).map(|index| json!({ "id": format!("objects:p{index}x") })).collect();
        manifest["anime25dPlayback"]["pieces"]["pieces"] = json!(pieces);
    };
    let (manifest, atlas, outcomes) = run_on(older, json!([
        { "op": "add", "target": "headwear:moon", "label": "月亮", "image": moon(), "x": 90, "y": 80, "mount": "back-hair", "above": "headwear" },
        { "op": "remove", "target": "neckwear" },
        { "op": "assign", "target": "topwear:ribbon", "label": "缎带", "from": "topwear", "mask": square(), "x": 120, "y": 104, "mount": "torso" }
    ]));
    assert_eq!(outcomes, [Outcome::Done; 3]);
    assert_eq!(atlas.unwrap().height, 60, "grown");
    assert_eq!(layer(&manifest, "topwear")["pieceRegions"][0]["mask"]["h"], json!(8.0 / 32.0), "as it was written");
    assert_eq!(layer(&manifest, "topwear:ribbon")["mount"], "torso");
}

#[test]
fn assigning_from_a_layer_a_mask_lies_over_is_skipped() {
    // A mask over the cardigan's own pixels breaks §5.14.4; the brush would clear its alpha, so it leaves it alone.
    let over = |manifest: &mut Value| {
        with_masks(manifest);
        manifest["anime25dPlayback"]["pieces"]["pieces"][0]["accents"][0]["mask"]["x"] = json!(20.0 / 64.0);
    };
    let (_, atlas, outcomes) = run_on(over, json!([
        { "op": "remove", "target": "neckwear" },
        { "op": "assign", "target": "objects:brooch", "label": "胸针", "from": "topwear", "mask": square(), "x": 120, "y": 104 }
    ]));
    assert_eq!(outcomes, [Outcome::Done, Outcome::Skipped(Skip::SharedCut)]);
    assert!(atlas.is_none());
}

/// The package with the bow's piece in the table and two masks painted into free atlas pixels
/// (docs/format.md §5.14.4): an accent over the bow's left half, a clasp of another colour; and a region of the
/// bow's in the choker's layer, its upper half, where the bow's tails lie over the choker.
fn run_with_bow_masks(region_in: &str, steps: Value) -> (Value, Option<atlas::Atlas>, Vec<Outcome>) {
    run_with_bow_masks_and(region_in, |_| {}, steps)
}

/// As `run_with_bow_masks`, with the playback changed by `change` after.
fn run_with_bow_masks_and(region_in: &str, change: impl FnOnce(&mut Value), steps: Value) -> (Value, Option<atlas::Atlas>, Vec<Outcome>) {
    let (manifest, atlas) = package();
    let mut manifest: Value = serde_json::from_slice(&manifest).unwrap();
    let mut pixels = atlas::read(&atlas).unwrap();
    let width = pixels.width;
    // The accent's mask at [32, 0, 8, 8], in for its left half; the region's at [32, 8, 8, 8], in for its upper half.
    for y in 0..16u32 {
        for x in 32..40u32 {
            let inside = if y < 8 { x < 36 } else { y < 12 };
            let at = ((y * width + x) * 4) as usize;
            pixels.pixels[at..at + 4].copy_from_slice(&[0, 0, 0, if inside { 255 } else { 0 }]);
        }
    }
    let playback = &mut manifest["anime25dPlayback"];
    playback["pieces"] = json!({ "version": 1, "pieces": [{
        "id": "topwear:bow", "label": "蝴蝶结", "kind": "accessory", "source": "ai-vision",
        "accents": [{ "label": "扣", "layer": "topwear:bow", "mask": { "x": 32.0 / 64.0, "y": 0, "w": 8.0 / 64.0, "h": 8.0 / 32.0 } }]
    }] });
    let holder = playback["layers"].as_array_mut().unwrap().iter_mut().find(|layer| layer["name"] == region_in).unwrap();
    holder["pieces"] = json!(["topwear:bow"]);
    holder["pieceRegions"] = json!([{ "piece": "topwear:bow", "mask": { "x": 32.0 / 64.0, "y": 8.0 / 32.0, "w": 8.0 / 64.0, "h": 8.0 / 32.0 } }]);
    change(playback);
    let atlas = atlas::write(&pixels).unwrap();
    let edited = apply_with_images(&serde_json::to_vec(&manifest).unwrap(), &atlas, &record(steps), BASE, &images()).unwrap();
    let manifest = serde_json::from_slice(&edited.manifest).unwrap();
    (manifest, edited.atlas.map(|bytes| atlas::read(&bytes).unwrap()), edited.outcomes)
}

#[test]
fn recolouring_leaves_the_piece_s_accents_alone() {
    let (_, atlas, outcomes) = run_with_bow_masks("neckwear", json!([{ "op": "recolor", "target": "topwear:bow", "hue": 120, "saturation": 0, "lightness": 0 }]));
    assert_eq!(outcomes, [Outcome::Done]);
    let atlas = atlas.expect("a recolour writes the atlas");
    // The bow's cut is [52, 0, 8, 8]: its left half is the accent's, the right half the bow's own colour.
    assert_eq!(pixel(&atlas, 54, 4), [200, 30, 40, 255], "the clasp keeps its colour (docs/format.md §5.14.3)");
    let [r, g, b, _] = pixel(&atlas, 57, 4);
    assert!(g > r && g > b, "the rest of the bow turns: {r} {g} {b}");
    // The masks themselves are never drawn nor changed.
    assert_eq!(pixel(&atlas, 33, 1), [0, 0, 0, 255]);
}

#[test]
fn recolouring_a_piece_turns_its_region_in_another_layer() {
    let (_, atlas, outcomes) = run_with_bow_masks("neckwear", json!([{ "op": "recolor", "target": "topwear:bow", "hue": 120, "saturation": 0, "lightness": 0 }]));
    assert_eq!(outcomes, [Outcome::Done]);
    let atlas = atlas.unwrap();
    // The choker's cut is [40, 0, 8, 8]: its upper half is the bow's (the region), the lower half the choker's own.
    assert_ne!(pixel(&atlas, 44, 1), [200, 200, 40, 255], "the bow's tails over the choker turn with the bow");
    assert_eq!(pixel(&atlas, 44, 1), {
        let [r, g, b] = recolor::shift([200, 200, 40], shift_of(120, 0, 0));
        [r, g, b, 255]
    });
    assert_eq!(pixel(&atlas, 44, 6), [200, 200, 40, 255], "the choker itself does not");
}

#[test]
fn removing_a_piece_clears_its_region_in_another_layer() {
    let (manifest, atlas, outcomes) = run_with_bow_masks("neckwear", json!([{ "op": "remove", "target": "topwear:bow" }]));
    assert_eq!(outcomes, [Outcome::Done]);
    assert!(!names(&manifest).contains(&"topwear:bow"));
    let atlas = atlas.expect("clearing the region writes the atlas");
    assert_eq!(pixel(&atlas, 44, 1), [0, 0, 0, 0], "the bow's tails over the choker go with it");
    assert_eq!(pixel(&atlas, 44, 6), [200, 200, 40, 255], "the choker stays");
    let choker = layer(&manifest, "neckwear");
    assert!(choker.get("pieceRegions").is_none() && choker.get("pieces").is_none(), "emptied, they are dropped: {choker}");
}

/// A scarf's region in the choker's layer too, at [32, 12, 8, 4] (the region painting's lower, clear half: in nowhere,
/// so it marks none of the choker's pixels), beside the bow's.
fn with_a_scarf_in_the_choker(playback: &mut Value) {
    let choker = playback["layers"].as_array_mut().unwrap().iter_mut().find(|layer| layer["name"] == "neckwear").unwrap();
    choker["pieces"] = json!(["topwear:bow", "topwear:scarf"]);
    choker["pieceRegions"].as_array_mut().unwrap().push(json!({ "piece": "topwear:scarf", "mask": { "x": 32.0 / 64.0, "y": 12.0 / 32.0, "w": 8.0 / 64.0, "h": 4.0 / 32.0 } }));
}

#[test]
fn removing_a_piece_keeps_the_regions_of_others_in_the_same_layer() {
    let (manifest, _, outcomes) = run_with_bow_masks_and("neckwear", with_a_scarf_in_the_choker, json!([{ "op": "remove", "target": "topwear:bow" }]));
    assert_eq!(outcomes, [Outcome::Done]);
    let choker = layer(&manifest, "neckwear");
    assert_eq!(choker["pieces"], json!(["topwear:scarf"]));
    assert_eq!(choker["pieceRegions"].as_array().unwrap().len(), 1);
    assert_eq!(choker["pieceRegions"][0]["piece"], "topwear:scarf");
}

#[test]
fn recolouring_a_layer_leaves_the_regions_of_other_pieces_in_it() {
    let (_, atlas, outcomes) = run_with_bow_masks("neckwear", json!([{ "op": "recolor", "target": "neckwear", "hue": 120, "saturation": 0, "lightness": 0 }]));
    assert_eq!(outcomes, [Outcome::Done]);
    let atlas = atlas.unwrap();
    assert_eq!(pixel(&atlas, 44, 1), [200, 200, 40, 255], "the bow's tails over the choker are the bow's");
    assert_ne!(pixel(&atlas, 44, 6), [200, 200, 40, 255], "the choker turns");
}

#[test]
fn a_mask_is_stretched_over_its_layer_as_the_layer_s_cut_is() {
    // The region's mask at [32, 10, 4, 4]: half the choker's size each way, its upper half in (rows 10 and 11). Over
    // the choker's 8 × 8 cut it marks the upper four rows; read 1:1 from its corner it would mark only two.
    let smaller = |playback: &mut Value| {
        let choker = playback["layers"].as_array_mut().unwrap().iter_mut().find(|layer| layer["name"] == "neckwear").unwrap();
        choker["pieceRegions"][0]["mask"] = json!({ "x": 32.0 / 64.0, "y": 10.0 / 32.0, "w": 4.0 / 64.0, "h": 4.0 / 32.0 });
    };
    let (_, atlas, outcomes) = run_with_bow_masks_and("neckwear", smaller, json!([{ "op": "remove", "target": "topwear:bow" }]));
    assert_eq!(outcomes, [Outcome::Done]);
    let atlas = atlas.unwrap();
    for x in [40, 47] {
        assert_eq!(pixel(&atlas, x, 3), [0, 0, 0, 0], "row 3 of the choker is under the mask's row 11");
        assert_eq!(pixel(&atlas, x, 4), [200, 200, 40, 255], "row 4 is under its row 12, out");
    }
}

#[test]
fn a_piece_only_other_layers_hold_part_of_is_removed_and_recoloured_there() {
    let without_its_layer = |playback: &mut Value| playback["layers"].as_array_mut().unwrap().retain(|layer| layer["name"] != "topwear:bow");
    let (_, atlas, outcomes) =
        run_with_bow_masks_and("neckwear", without_its_layer, json!([{ "op": "recolor", "target": "topwear:bow", "hue": 120, "saturation": 0, "lightness": 0 }]));
    assert_eq!(outcomes, [Outcome::Done]);
    let atlas = atlas.unwrap();
    assert_ne!(pixel(&atlas, 44, 1), [200, 200, 40, 255]);
    assert_eq!(pixel(&atlas, 44, 6), [200, 200, 40, 255]);
    let (manifest, atlas, outcomes) = run_with_bow_masks_and("neckwear", without_its_layer, json!([{ "op": "remove", "target": "topwear:bow" }]));
    assert_eq!(outcomes, [Outcome::Done]);
    assert_eq!(pixel(&atlas.unwrap(), 44, 1), [0, 0, 0, 0]);
    assert!(layer(&manifest, "neckwear").get("pieceRegions").is_none());
    assert!(manifest["anime25dPlayback"]["pieces"]["pieces"].as_array().unwrap().is_empty(), "its table entry goes");
    // Of a class a step does not change (the arm and hand), it is not editable.
    let on_a_hand = |playback: &mut Value| {
        without_its_layer(playback);
        let choker = playback["layers"].as_array_mut().unwrap().iter_mut().find(|layer| layer["name"] == "neckwear").unwrap();
        choker["pieces"] = json!(["handwear:bracelet"]);
        choker["pieceRegions"][0]["piece"] = json!("handwear:bracelet");
    };
    let (_, _, outcomes) = run_with_bow_masks_and("neckwear", on_a_hand, json!([{ "op": "remove", "target": "handwear:bracelet" }]));
    assert_eq!(outcomes, [Outcome::Skipped(Skip::NotEditable)]);
}

#[test]
fn clearing_a_region_under_a_mask_is_left_alone() {
    // The bow's accent moved over the choker's cut (the validator does not check it): clearing would lose its alpha.
    let accent_over_the_choker = |playback: &mut Value| {
        playback["pieces"]["pieces"][0]["accents"][0]["mask"] = json!({ "x": 44.0 / 64.0, "y": 0, "w": 4.0 / 64.0, "h": 4.0 / 32.0 });
    };
    let (_, atlas, outcomes) = run_with_bow_masks_and("neckwear", accent_over_the_choker, json!([{ "op": "remove", "target": "topwear:bow" }]));
    assert_eq!(outcomes, [Outcome::Skipped(Skip::SharedCut)]);
    assert!(atlas.is_none());
}

#[test]
fn before_version_9_regions_and_accents_mean_nothing() {
    let eight = |playback: &mut Value| playback["version"] = json!(8);
    let (manifest, atlas, outcomes) = run_with_bow_masks_and("neckwear", eight, json!([
        { "op": "recolor", "target": "topwear:bow", "hue": 120, "saturation": 0, "lightness": 0 },
        { "op": "remove", "target": "topwear:bow" }
    ]));
    assert_eq!(outcomes, [Outcome::Done, Outcome::Done]);
    let atlas = atlas.unwrap();
    let [r, g, b, _] = pixel(&atlas, 54, 4);
    assert!(g > r && g > b, "the clasp turns with the bow: {r} {g} {b}");
    assert_eq!(pixel(&atlas, 44, 1), [200, 200, 40, 255], "the choker is the choker's");
    assert!(layer(&manifest, "neckwear").get("pieceRegions").is_some());
}

#[test]
fn a_region_in_a_cut_another_layer_draws_from_is_left_alone() {
    // The headwear's cut is shared with the second front hair's: clearing or turning the region would change both.
    for step in [json!({ "op": "remove", "target": "topwear:bow" }), json!({ "op": "recolor", "target": "topwear:bow", "hue": 120, "saturation": 0, "lightness": 0 })] {
        let (manifest, atlas, outcomes) = run_with_bow_masks("headwear", json!([step]));
        assert_eq!(outcomes, [Outcome::Skipped(Skip::SharedCut)], "{step}");
        assert!(atlas.is_none());
        assert!(names(&manifest).contains(&"topwear:bow"));
    }
}

/// The fingerprint of a layer's picture in the test package.
fn of(name: &str) -> String {
    let (manifest, atlas) = package();
    layer_picture(&manifest, &atlas, name).unwrap().unwrap().of
}

/// A piece table of the bow alone, `more` in its entry.
fn with_a_table(manifest: &mut Value, more: Value) {
    let mut entry = json!({ "id": "topwear:bow", "label": "蝴蝶结", "kind": "accessory", "source": "ai-vision" });
    entry.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    manifest["anime25dPlayback"]["pieces"] = json!({ "version": 1, "pieces": [entry] });
}

const DONE: Outcome = Outcome::Done;
fn skipped(skip: Skip) -> Outcome {
    Outcome::Skipped(skip)
}

#[test]
fn a_layer_s_picture_is_its_cut_as_it_is_and_goes_back_unchanged() {
    let (manifest, atlas) = package();
    let picture = layer_picture(&manifest, &atlas, "topwear:bow").unwrap().unwrap();
    assert_eq!([picture.x, picture.y, picture.w, picture.h], [152.0, 100.0, 8.0, 8.0]);
    let read = atlas::read(&picture.png).unwrap();
    assert_eq!([read.width, read.height], [8, 8]);
    assert_eq!([pixel(&read, 0, 0), pixel(&read, 1, 0), pixel(&read, 7, 7)], [[40, 40, 40, 255], [200, 30, 40, 0], [200, 30, 40, 255]]);
    assert_eq!(layer_picture(&manifest, &atlas, "nothing").unwrap(), None);
    // Put back as it came: done, and the atlas's bytes stand.
    let same = BTreeMap::from([(image_id(&picture.png), picture.png.clone())]);
    let steps = json!([{ "op": "replace", "target": "topwear:bow", "of": picture.of, "image": image_id(&picture.png) }]);
    let edited = apply_with_images(&manifest, &atlas, &record(steps), BASE, &same).unwrap();
    assert_eq!((edited.outcomes, edited.atlas), (vec![DONE], None));
    // Its fingerprint is of what is drawn: a wholly clear pixel's colour is not.
    let mut pixels = atlas::read(&atlas).unwrap();
    let at = (53 * 4) as usize;
    pixels.pixels[at..at + 4].copy_from_slice(&[9, 9, 9, 0]);
    let cleared = layer_picture(&manifest, &atlas::write(&pixels).unwrap(), "topwear:bow").unwrap().unwrap();
    assert_eq!(cleared.of, picture.of);
    pixels.pixels[at + 3] = 1;
    assert_ne!(layer_picture(&manifest, &atlas::write(&pixels).unwrap(), "topwear:bow").unwrap().unwrap().of, picture.of);
}

#[test]
fn a_picture_put_in_a_layer_s_place_takes_its_pixels_and_no_others() {
    let (_, atlas, outcomes) = run(json!([{ "op": "replace", "target": "topwear:bow", "of": of("topwear:bow"), "image": leaf() }]));
    let atlas = atlas.unwrap();
    let (_, before) = package();
    let (before, drawn) = (atlas::read(&before).unwrap(), atlas::read(&diamond(8, [30, 160, 90])).unwrap());
    assert_eq!(outcomes, [DONE]);
    for y in 0..atlas.height {
        for x in 0..atlas.width {
            let inside = (52..60).contains(&x) && y < 8;
            let expected = if inside { pixel(&drawn, x - 52, y) } else { pixel(&before, x, y) };
            assert_eq!(pixel(&atlas, x, y), expected, "{x}, {y}");
        }
    }
    // An arm's pictures: hanging, a gesture's, and a gesture's hand.
    for role in ARM_ROLES {
        let arm = |manifest: &mut Value| manifest["anime25dPlayback"]["layers"][6]["role"] = json!(role);
        let steps = json!([{ "op": "replace", "target": "topwear:bow", "of": of("topwear:bow"), "image": leaf() }]);
        assert_eq!(run_on(arm, steps).2, [DONE], "{role}");
    }
    // What was measured on the old picture stays as it was, and a `hold` goes with it.
    let model = json!({ "rest": { "wrist": [1.5, 2.5] }, "skin": [240, 210, 190] });
    let gesture = |manifest: &mut Value| {
        let layer = &mut manifest["anime25dPlayback"]["layers"][6];
        layer["role"] = json!("arm-variant");
        layer["side"] = json!("L");
        layer["armVariant"] = json!({ "gesture": "wave", "model": model });
    };
    let replace = json!({ "op": "replace", "target": "topwear:bow", "of": of("topwear:bow"), "image": leaf() });
    let hold = json!({ "op": "hold", "target": "wave", "side": "L", "out": 0.05, "up": 0, "forward": 0, "swivel": 0 });
    let (manifest, _, outcomes) = run_on(gesture, json!([replace, hold]));
    assert_eq!(outcomes, [DONE, DONE]);
    let variant = &manifest["anime25dPlayback"]["layers"][6]["armVariant"];
    assert_eq!((&variant["model"], &variant["held"]["out"]), (&model, &json!(0.05)));
    // A garment's whole layer, of no piece, and the hair are drawn on too.
    let (_, _, outcomes) = run(json!([
        { "op": "replace", "target": "back-hair", "of": of("back-hair"), "image": leaf() },
        { "op": "replace", "target": "neckwear", "of": of("neckwear"), "image": leaf() },
    ]));
    assert_eq!(outcomes, [DONE, DONE]);
}

#[test]
fn a_picture_made_from_other_pixels_is_not_put_over_these() {
    let replace = json!({ "op": "replace", "target": "topwear:bow", "of": of("topwear:bow"), "image": leaf() });
    let recolor = json!({ "op": "recolor", "target": "topwear:bow", "hue": 120, "saturation": 0, "lightness": 0 });
    // After a step that changed the layer, it would undo that step unseen; before it, that step changes the new picture.
    let (_, _, outcomes) = run(json!([recolor, replace]));
    assert_eq!(outcomes, [DONE, skipped(Skip::PictureChanged)]);
    let (_, atlas, outcomes) = run(json!([replace, recolor]));
    assert_eq!(outcomes, [DONE, DONE]);
    assert_eq!(pixel(&atlas.unwrap(), 56, 4)[3], 255);
    // The figure built again, the layer drawn elsewhere on it: its pixels are the same, and so the step holds.
    let moved = |manifest: &mut Value| manifest["anime25dPlayback"]["layers"][6]["x"] = json!(300);
    assert_eq!(run_on(moved, json!([replace])).2, [DONE]);
    let other = json!({ "op": "replace", "target": "topwear:bow", "of": of("neckwear"), "image": leaf() });
    assert_eq!(run(json!([other])).2, [skipped(Skip::PictureChanged)]);
}

#[test]
fn a_picture_that_does_not_fit_the_layer_is_skipped() {
    let replace = |target: &str, image: String| json!([{ "op": "replace", "target": target, "of": if target == "gone" { of("topwear") } else { of(target) }, "image": image }]);
    assert_eq!(run(replace("gone", leaf())).2, [skipped(Skip::TargetMissing)]);
    let (_, atlas, outcomes) = run(replace("topwear:bow", star()));
    assert_eq!((outcomes, atlas.is_none()), (vec![skipped(Skip::PictureSize)], true));
    let role = |role: &'static str| move |manifest: &mut Value| manifest["anime25dPlayback"]["layers"][6]["role"] = json!(role);
    for part in ["face", "neck", "arm"] {
        assert_eq!(run_on(role(part), replace("topwear:bow", leaf())).2, [skipped(Skip::NotEditable)], "{part}");
    }
    assert_eq!(run_on(|manifest| with_a_table(manifest, json!({ "kind": "body" })), replace("topwear:bow", leaf())).2, [skipped(Skip::NotEditable)]);
    // `headwear` is cut from [52, 16, 8, 8], and `front-hair-2` from half of it.
    assert_eq!(run(replace("headwear", leaf())).2, [skipped(Skip::SharedCut)]);
    let error = apply(&package().0, &package().1, &record(replace("topwear:bow", leaf())), BASE);
    assert!(matches!(error, Err(EditError::Image(_))), "{error:?}");
}

#[test]
fn a_layer_holding_another_piece_or_under_a_mask_is_not_drawn_over() {
    let steps = || json!([{ "op": "replace", "target": "neckwear", "of": of("neckwear"), "image": leaf() }]);
    // Part of the bow in the choker's layer: taking the bow off would clear it out of the new picture.
    let (_, _, outcomes) = run_with_bow_masks("neckwear", steps());
    assert_eq!(outcomes, [skipped(Skip::HoldsPieces)]);
    // Before version 9 the field means nothing.
    let (_, _, outcomes) = run_with_bow_masks_and("neckwear", |playback| playback["version"] = json!(8), steps());
    assert_eq!(outcomes, [DONE]);
    // The bow's own accent stays over it, as it was.
    let bow = json!([{ "op": "replace", "target": "topwear:bow", "of": of("topwear:bow"), "image": leaf() }]);
    let (manifest, _, outcomes) = run_with_bow_masks("neckwear", bow);
    assert_eq!(outcomes, [DONE]);
    assert!(manifest["anime25dPlayback"]["pieces"]["pieces"][0]["accents"][0]["mask"].is_object());
    // An accent's mask on the choker's own pixels.
    let on_it = |manifest: &mut Value| with_a_table(manifest, json!({ "accents": [{ "label": "扣", "layer": "topwear:bow", "mask": { "x": 44.0 / 64.0, "y": 0, "w": 4.0 / 64.0, "h": 4.0 / 32.0 } }] }));
    assert_eq!(run_on(on_it, steps()).2, [skipped(Skip::SharedCut)]);
}

#[test]
fn a_hole_is_painted_in_after_the_step_that_left_it() {
    // A brooch taken out of the garment, and the garment's picture then taken from what that left, the hole painted in.
    let assign = json!({ "op": "assign", "target": "objects:brooch", "label": "胸针", "from": "topwear", "mask": square(), "x": 120, "y": 104, "mount": "torso" });
    let (manifest, atlas) = package();
    let first = apply_with_images(&manifest, &atlas, &record(json!([assign])), BASE, &images()).unwrap();
    let parted = first.atlas.unwrap();
    let picture = layer_picture(&first.manifest, &parted, "topwear").unwrap().unwrap();
    let mut painted = atlas::read(&picture.png).unwrap();
    let holes = painted.pixels.as_chunks_mut::<4>().0.iter_mut().filter(|pixel| pixel[3] == 0);
    assert!(holes.map(|pixel| *pixel = [1, 2, 3, 255]).count() > 0);
    let png = atlas::write(&painted).unwrap();
    let mut given = images();
    given.insert(image_id(&png), png.clone());
    let replace = |of: &str| json!({ "op": "replace", "target": "topwear", "of": of, "image": image_id(&png) });
    let run = |steps: Value| apply_with_images(&manifest, &atlas, &record(steps), BASE, &given).unwrap();
    let edited = run(json!([assign, replace(&picture.of)]));
    assert_eq!(edited.outcomes, [DONE, DONE]);
    let atlas_now = edited.atlas.unwrap();
    let brooch = |manifest: &[u8], atlas: &[u8]| layer_picture(manifest, atlas, "objects:brooch").unwrap().unwrap().of;
    assert_eq!(brooch(&edited.manifest, &atlas_now), brooch(&first.manifest, &parted), "the brooch is still the brooch");
    assert_eq!(layer_picture(&edited.manifest, &atlas_now, "topwear").unwrap().unwrap().png, png);
    // Taken from the base it is of other pixels, and is not laid over these.
    assert_eq!(run(json!([assign, replace(&of("topwear"))])).outcomes, [DONE, skipped(Skip::PictureChanged)]);
}

#[test]
fn a_hole_a_piece_taken_off_left_is_painted_in_after_it() {
    // The bow's region in the choker's layer, cleared when the bow is taken off.
    let remove = json!({ "op": "remove", "target": "topwear:bow" });
    let (manifest, atlas, outcomes) = run_with_bow_masks("neckwear", json!([remove]));
    assert_eq!(outcomes, [DONE]);
    let atlas = atlas::write(&atlas.unwrap()).unwrap();
    let left = layer_picture(&serde_json::to_vec(&manifest).unwrap(), &atlas, "neckwear").unwrap().unwrap().of;
    let replace = |of: String| json!({ "op": "replace", "target": "neckwear", "of": of, "image": leaf() });
    assert_eq!(run_with_bow_masks("neckwear", json!([remove, replace(left)])).2, [DONE, DONE]);
    assert_eq!(run_with_bow_masks("neckwear", json!([remove, replace(of("neckwear"))])).2, [DONE, skipped(Skip::PictureChanged)]);
}

#[test]
fn a_picture_holds_in_an_atlas_grown_for_another() {
    let steps = json!([
        { "op": "add", "target": "objects:moon", "label": "月亮", "image": moon(), "x": 120, "y": 104, "mount": "torso", "above": "topwear" },
        { "op": "replace", "target": "topwear:bow", "of": of("topwear:bow"), "image": leaf() },
    ]);
    let (manifest, atlas, outcomes) = run(steps);
    let atlas = atlas.unwrap();
    assert_eq!(outcomes, [DONE, DONE]);
    assert!(atlas.height > 32, "{}", atlas.height);
    let picture = layer_picture(&serde_json::to_vec(&manifest).unwrap(), &atlas::write(&atlas).unwrap(), "topwear:bow").unwrap().unwrap();
    assert_eq!(atlas::read(&picture.png).unwrap().pixels, atlas::read(&diamond(8, [30, 160, 90])).unwrap().pixels);
}

#[test]
fn a_picture_goes_to_the_first_layer_of_that_very_name() {
    // A layer of the piece, but not of its name.
    let sub_layer = |manifest: &mut Value| manifest["anime25dPlayback"]["layers"][6]["name"] = json!("topwear:bow.front");
    let steps = json!([{ "op": "replace", "target": "topwear:bow", "of": of("topwear:bow"), "image": leaf() }]);
    assert_eq!(run_on(sub_layer, steps.clone()).2, [skipped(Skip::TargetMissing)]);
    // Two of one name: the first, as `layer_picture` gives it.
    let (manifest, atlas) = package();
    let mut twice: Value = serde_json::from_slice(&manifest).unwrap();
    let layers = twice["anime25dPlayback"]["layers"].as_array_mut().unwrap();
    let choker = layers.iter().position(|layer| layer["name"] == "neckwear").unwrap();
    let bow = layers.iter().position(|layer| layer["name"] == "topwear:bow").unwrap();
    layers[choker.max(bow)]["name"] = layers[choker.min(bow)]["name"].clone();
    let (first, name) = if bow < choker { (of("topwear:bow"), "topwear:bow") } else { (of("neckwear"), "neckwear") };
    let twice = serde_json::to_vec(&twice).unwrap();
    assert_eq!(layer_picture(&twice, &atlas, name).unwrap().unwrap().of, first);
    let steps = json!([{ "op": "replace", "target": name, "of": first, "image": leaf() }]);
    assert_eq!(apply_with_images(&twice, &atlas, &record(steps), BASE, &images()).unwrap().outcomes, [DONE]);
}

#[test]
fn the_reason_given_is_the_first_that_holds() {
    // Other pixels, and a picture of another size; another piece's region, in a cut another layer draws from.
    let step = |target: &str, of: String| json!([{ "op": "replace", "target": target, "of": of, "image": star() }]);
    assert_eq!(run(step("topwear:bow", of("neckwear"))).2, [skipped(Skip::PictureChanged)]);
    assert_eq!(run_with_bow_masks("headwear", step("headwear", of("headwear"))).2, [skipped(Skip::HoldsPieces)]);
}

#[test]
fn a_piece_renamed_has_its_name_marked_as_set_by_hand() {
    let steps = json!([{ "op": "rename", "target": "topwear:bow", "label": "领结" }]);
    let entry = |manifest: &Value| manifest["anime25dPlayback"]["pieces"]["pieces"][0].clone();
    let (manifest, atlas, outcomes) = run_on(|manifest| with_a_table(manifest, json!({})), steps.clone());
    assert_eq!((outcomes, atlas.is_none()), (vec![DONE], true));
    assert_eq!(entry(&manifest), json!({ "id": "topwear:bow", "label": "领结", "kind": "accessory", "source": "ai-vision", "humanFields": ["label"] }));
    // Listed once, beside what was set by hand before.
    let twice = json!([steps[0], { "op": "rename", "target": "topwear:bow", "label": "大蝴蝶结" }]);
    let (manifest, _, _) = run_on(|manifest| with_a_table(manifest, json!({ "humanFields": ["motion"] })), twice);
    assert_eq!((&entry(&manifest)["label"], &entry(&manifest)["humanFields"]), (&json!("大蝴蝶结"), &json!(["motion", "label"])));
    // No table, a piece it does not list, or a playback from before pieces: nothing to name.
    assert_eq!(run(steps.clone()).2, [skipped(Skip::TargetMissing)]);
    let other = json!([{ "op": "rename", "target": "topwear:coat", "label": "外套" }]);
    assert_eq!(run_on(|manifest| with_a_table(manifest, json!({})), other).2, [skipped(Skip::TargetMissing)]);
    let old = |manifest: &mut Value| {
        with_a_table(manifest, json!({}));
        manifest["anime25dPlayback"]["version"] = json!(8);
    };
    assert_eq!(run_on(old, steps).2, [skipped(Skip::TargetMissing)]);
}

#[test]
fn a_replacement_or_a_name_is_well_formed_or_the_record_is_refused() {
    let (manifest, atlas) = package();
    let hash = leaf();
    for steps in [
        json!([{ "op": "replace", "target": "topwear", "of": "abc", "image": hash }]),
        json!([{ "op": "replace", "target": "topwear", "of": hash.to_uppercase(), "image": hash }]),
        json!([{ "op": "replace", "target": "topwear", "of": hash, "image": "abc" }]),
        json!([{ "op": "replace", "target": " ", "of": hash, "image": hash }]),
        json!([{ "op": "rename", "target": "topwear:bow", "label": " " }]),
        json!([{ "op": "rename", "target": "topwear:bow", "label": "长".repeat(65) }]),
        json!([{ "op": "rename", "target": "front-hair", "label": "刘海" }]),
    ] {
        let refused = apply_with_images(&manifest, &atlas, &record(steps.clone()), BASE, &images());
        assert!(matches!(refused, Err(EditError::Record(_))), "{steps}: {refused:?}");
    }
    let read = serde_json::from_value::<Step>(json!({ "op": "replace", "target": "topwear", "image": hash }));
    assert!(read.is_err(), "`of` left out");
    assert_eq!(record(json!([{ "op": "replace", "target": "topwear", "of": of("topwear"), "image": hash }])).images(), [hash.as_str()]);
}

/// The package with an arm's pictures: a `handwear` layer drawn 8 × 8 at (240, 100) from an 8 × 8 cut of its own, and a
/// gesture's `arm-variant` from another, drawn twice that size at (300, 100).
fn with_arms(manifest: &mut Value) {
    let layers = manifest["anime25dPlayback"]["layers"].as_array_mut().unwrap();
    let arm = |name: &str, role: &str, x: f64, y: f64, w: f64, cut: [f64; 2]| {
        json!({
            "name": name, "role": role, "z": 20, "depth": 1.0, "group": "body", "phys": null, "fade": null, "side": "L",
            "x": x, "y": y, "w": w, "h": w, "strands": [],
            "atlas": { "x": cut[0] / 64.0, "y": cut[1] / 32.0, "w": 8.0 / 64.0, "h": 8.0 / 32.0 }
        })
    };
    // (Over the choker's cut and the headwear's, whose layers go: solid pixels to mark.)
    layers.retain(|layer| layer["name"] != "neckwear" && layer["name"] != "headwear" && layer["name"] != "front-hair-2");
    layers.push(arm("handwear-L", "handwear", 240.0, 100.0, 8.0, [40.0, 0.0]));
    layers.push(arm("arm-variant-wave-L", "arm-variant", 300.0, 100.0, 16.0, [52.0, 16.0]));
}

fn region_step(target: &str, layer: &str, x: f64, y: f64) -> Value {
    json!({ "op": "region", "target": target, "layer": layer, "mask": square(), "x": x, "y": y })
}

#[test]
fn a_region_says_which_of_an_arm_s_pixels_are_the_garment_s_and_moves_none() {
    let (before, _, _) = run_on(with_arms, json!([]));
    let (manifest, atlas, outcomes) = run_on(with_arms, json!([region_step("topwear", "handwear-L", 242.0, 102.0)]));
    assert_eq!(outcomes, [Outcome::Done]);
    let atlas = atlas.unwrap();
    let arm = layer(&manifest, "handwear-L");
    assert_eq!(arm["pieces"], json!(["topwear"]));
    assert_eq!(arm["pieceRegions"].as_array().unwrap().len(), 1);
    assert_eq!(arm["pieceRegions"][0]["piece"], "topwear");
    // The mask is as large as the layer's cut, in where the step's was: the middle 4 × 4.
    let [x0, y0, x1, y1] = rect_in(&arm["pieceRegions"][0]["mask"], &atlas);
    assert_eq!([x1 - x0, y1 - y0], [8, 8]);
    for v in 0..8 {
        for u in 0..8 {
            let inside = (2..6).contains(&u) && (2..6).contains(&v);
            assert_eq!(pixel(&atlas, x0 + u, y0 + v)[3], if inside { 255 } else { 0 }, "{u}, {v}");
        }
    }
    // The arm draws what it drew, and nothing else of the package changes.
    let (_, package_atlas) = package();
    let was = atlas::read(&package_atlas).unwrap();
    let old = rect_in(&layer(&before, "handwear-L")["atlas"], &was);
    let new = cut_in(arm, &atlas);
    for v in 0..8 {
        for u in 0..8 {
            assert_eq!(pixel(&atlas, new[0] + u, new[1] + v), pixel(&was, old[0] + u, old[1] + v));
        }
    }
    assert!(manifest["anime25dPlayback"].get("pieces").is_none(), "a class alone needs no table");
    assert_eq!(names(&manifest), names(&before));
}

#[test]
fn a_garment_recoloured_after_its_region_turns_the_sleeve_and_not_the_hand() {
    let (manifest, atlas, outcomes) = run_on(with_arms, json!([
        region_step("topwear", "handwear-L", 242.0, 102.0),
        region_step("topwear", "arm-variant-wave-L", 300.0, 100.0),
        { "op": "recolor", "target": "topwear", "hue": 120, "saturation": 0, "lightness": 0 }
    ]));
    assert_eq!(outcomes, [Outcome::Done; 3]);
    let atlas = atlas.unwrap();
    let hanging = cut_in(layer(&manifest, "handwear-L"), &atlas);
    let turned = recolor::shift([200, 200, 40], shift_of(120, 0, 0));
    assert_eq!(pixel(&atlas, hanging[0] + 3, hanging[1] + 3)[..3], turned);
    assert_eq!(pixel(&atlas, hanging[0], hanging[1]), [200, 200, 40, 255], "the hand keeps its colour");
    // Drawn at twice its cut's size, a mask 4 canvas pixels wide marks 2 of the cut's.
    let raised = cut_in(layer(&manifest, "arm-variant-wave-L"), &atlas);
    let was = [250, 220, 60];
    assert_eq!(pixel(&atlas, raised[0] + 1, raised[1] + 1)[..3], recolor::shift(was, shift_of(120, 0, 0)));
    assert_eq!(pixel(&atlas, raised[0] + 2, raised[1] + 1)[..3], was);
}

#[test]
fn a_region_drawn_again_takes_the_last_one_s_place() {
    let (manifest, atlas, outcomes) = run_on(with_arms, json!([
        region_step("topwear", "handwear-L", 240.0, 100.0),
        region_step("topwear:bow", "handwear-L", 243.0, 103.0),
        region_step("topwear", "handwear-L", 244.0, 104.0)
    ]));
    assert_eq!(outcomes, [Outcome::Done; 3]);
    let atlas = atlas.unwrap();
    let arm = layer(&manifest, "handwear-L");
    assert_eq!(arm["pieces"], json!(["topwear", "topwear:bow"]));
    let regions = arm["pieceRegions"].as_array().unwrap();
    assert_eq!(regions.iter().map(|region| field(region, "piece").unwrap()).collect::<Vec<_>>(), ["topwear:bow", "topwear"]);
    let marked = |region: &Value, u: u32, v: u32| {
        let [x, y, ..] = rect_in(&region["mask"], &atlas);
        pixel(&atlas, x + u, y + v)[3] == 255
    };
    // The bow had (3, 3) from the shirt's first region, whose pixels were the shirt's already: it took none of those.
    assert!(!marked(&regions[0], 3, 3) && marked(&regions[0], 4, 4) && marked(&regions[0], 6, 6));
    // Drawn again, the shirt's leaves the bow's alone and has nothing of where it was first.
    assert!(!marked(&regions[1], 0, 0) && !marked(&regions[1], 4, 4) && marked(&regions[1], 7, 7));
}

#[test]
fn a_region_that_does_not_fit_the_package_is_skipped() {
    let one = |change: fn(&mut Value), step: Value| run_on(change, json!([step])).2[0];
    let fits = || region_step("topwear", "handwear-L", 242.0, 102.0);
    assert_eq!(one(with_arms, region_step("legwear", "handwear-L", 242.0, 102.0)), skipped(Skip::TargetMissing));
    assert_eq!(one(with_arms, region_step("topwear", "handwear-R", 242.0, 102.0)), skipped(Skip::ReferenceMissing));
    assert_eq!(one(with_arms, region_step("topwear", "topwear:bow", 152.0, 100.0)), skipped(Skip::NotEditable));
    assert_eq!(one(with_arms, region_step("topwear", "handwear-L", 0.0, 0.0)), skipped(Skip::MaskEmpty));
    let old = |manifest: &mut Value| {
        with_arms(manifest);
        manifest["anime25dPlayback"]["version"] = json!(8);
    };
    assert_eq!(one(old, fits()), skipped(Skip::OldVersion));
    let shared = |manifest: &mut Value| {
        with_arms(manifest);
        let layers = manifest["anime25dPlayback"]["layers"].as_array_mut().unwrap();
        let mut again = layers.last().unwrap().clone();
        again["name"] = json!("again");
        again["atlas"] = layers[layers.len() - 2]["atlas"].clone();
        layers.push(again);
    };
    assert_eq!(one(shared, fits()), skipped(Skip::SharedCut));
    // All of it another piece's already.
    let (_, _, outcomes) = run_on(with_arms, json!([
        region_step("topwear:bow", "handwear-L", 242.0, 102.0),
        region_step("topwear", "handwear-L", 242.0, 102.0)
    ]));
    assert_eq!(outcomes, [Outcome::Done, skipped(Skip::MaskEmpty)]);
    let full = |manifest: &mut Value| {
        with_arms(manifest);
        let arm = manifest["anime25dPlayback"]["layers"].as_array_mut().unwrap().iter_mut().find(|layer| layer["name"] == "handwear-L").unwrap();
        arm["pieces"] = (0..128).map(|index| json!(format!("objects:thing-x{index}"))).collect();
    };
    assert_eq!(one(full, fits()), skipped(Skip::TooManyPieces));
}

#[test]
fn a_region_with_no_room_for_its_mask_leaves_the_one_it_was_to_replace() {
    let crowded = |manifest: &mut Value| {
        with_arms(manifest);
        let layers = manifest["anime25dPlayback"]["layers"].as_array_mut().unwrap();
        // A cut between pixels: the atlas does not grow; and one over all that is free.
        layers[0]["atlas"]["w"] = json!(8.3 / 64.0);
        for (name, [x, y, w, h]) in [("over", [0.0, 24.0, 24.0, 8.0]), ("beside", [32.0, 8.0, 32.0, 8.0]), ("under", [48.0, 24.0, 16.0, 8.0])] {
            let mut cover = layers[0].clone();
            cover["name"] = json!(name);
            cover["atlas"] = json!({ "x": x / 64.0, "y": y / 32.0, "w": w / 64.0, "h": h / 32.0 });
            layers.push(cover);
        }
        let arm = layers.iter_mut().find(|layer| layer["name"] == "handwear-L").unwrap();
        arm["pieces"] = json!(["topwear"]);
        arm["pieceRegions"] = json!([{ "piece": "topwear", "mask": { "x": 32.0 / 64.0, "y": 0, "w": 4.0 / 64.0, "h": 4.0 / 32.0 } }]);
    };
    let (manifest, atlas, outcomes) = run_on(crowded, json!([region_step("topwear", "handwear-L", 242.0, 102.0)]));
    assert_eq!(outcomes, [skipped(Skip::AtlasFull)]);
    assert!(atlas.is_none());
    assert_eq!(layer(&manifest, "handwear-L")["pieceRegions"][0]["mask"]["w"], json!(4.0 / 64.0), "as it was");
}

#[test]
fn a_grown_atlas_moves_the_masks_a_region_made_with_the_cuts() {
    // The second mask, and the star's cut after it, find no room but below: the first's place is written anew.
    let (manifest, atlas, outcomes) = run_on(with_arms, json!([
        region_step("topwear", "handwear-L", 242.0, 102.0),
        region_step("topwear", "arm-variant-wave-L", 300.0, 100.0),
        { "op": "add", "target": "headwear:star", "label": "星", "image": moon(), "x": 10, "y": 10, "mount": "front-hair", "above": "front-hair" }
    ]));
    assert_eq!(outcomes, [Outcome::Done; 3]);
    let atlas = atlas.unwrap();
    assert!(atlas.height > 32);
    let [x, y, ..] = rect_in(&layer(&manifest, "handwear-L")["pieceRegions"][0]["mask"], &atlas);
    assert_eq!([pixel(&atlas, x + 1, y + 1)[3], pixel(&atlas, x + 2, y + 2)[3], pixel(&atlas, x + 5, y + 5)[3], pixel(&atlas, x + 6, y + 6)[3]], [0, 255, 255, 0]);
}

#[test]
fn a_region_is_well_formed_or_the_record_is_refused() {
    let (manifest, atlas) = package();
    let refused = |change: fn(&mut Value)| {
        let mut step = region_step("topwear", "handwear-L", 0.0, 0.0);
        change(&mut step);
        let Ok(record) = serde_json::from_value::<EditRecord>(json!({ "recordVersion": 1, "basis": { "sourceMasterAssetId": "master-1" }, "steps": [step] })) else { return true };
        matches!(apply_with_images(&manifest, &atlas, &record, BASE, &images()), Err(EditError::Record(_)))
    };
    assert!(!refused(|_| {}));
    assert!(refused(|step| step["target"] = json!("handwear")));
    assert!(refused(|step| step["target"] = json!("recovered-topwear-2")));
    assert!(refused(|step| step["layer"] = json!(" ")));
    assert!(refused(|step| step["mask"] = json!("0C9A")));
    assert!(refused(|step| step["x"] = json!(20000)));
    assert!(refused(|step| step["label"] = json!("袖")));
    let mut step = region_step("topwear", "handwear-L", 0.0, 0.0);
    step["mask"] = json!("0".repeat(64));
    assert!(matches!(apply_with_images(&manifest, &atlas, &record(json!([step])), BASE, &images()), Err(EditError::Image(_))));
}

#[test]
fn a_region_marks_drawn_pixels_alone_at_any_place_and_in_a_hand_s_picture_too() {
    // The hand's cut from the choker's right half on to 4 clear columns; the mask half a pixel off, over rows 2 to 5.
    let hand = |manifest: &mut Value| {
        with_arms(manifest);
        let layers = manifest["anime25dPlayback"]["layers"].as_array_mut().unwrap();
        let arm = layers.iter_mut().find(|layer| layer["name"] == "handwear-L").unwrap();
        arm["name"] = json!("arm-variant-wave-L-hand");
        arm["role"] = json!("arm-variant-hand");
        arm["atlas"]["x"] = json!(44.0 / 64.0);
    };
    let (manifest, atlas, outcomes) = run_on(hand, json!([region_step("topwear", "arm-variant-wave-L-hand", 242.4, 101.6)]));
    assert_eq!(outcomes, [Outcome::Done]);
    let atlas = atlas.unwrap();
    let [x, y, ..] = rect_in(&layer(&manifest, "arm-variant-wave-L-hand")["pieceRegions"][0]["mask"], &atlas);
    let marked: Vec<[u32; 2]> = (0..8).flat_map(|v| (0..8).map(move |u| [u, v])).filter(|[u, v]| pixel(&atlas, x + u, y + v)[3] != 0).collect();
    assert_eq!(marked, (2..6).flat_map(|v| [[2, v], [3, v]]).collect::<Vec<_>>());
    // Drawn at twice its cut's size, a pixel's middle at 301 is left of a mask from 301.4 and one at 305 is under it:
    // it is read where it lies, not from a whole pixel.
    let (manifest, atlas, _) = run_on(with_arms, json!([region_step("topwear", "arm-variant-wave-L", 301.4, 101.4)]));
    let atlas = atlas.unwrap();
    let [x, y, ..] = rect_in(&layer(&manifest, "arm-variant-wave-L")["pieceRegions"][0]["mask"], &atlas);
    let marked: Vec<[u32; 2]> = (0..8).flat_map(|v| (0..8).map(move |u| [u, v])).filter(|[u, v]| pixel(&atlas, x + u, y + v)[3] != 0).collect();
    assert_eq!(marked, [[1, 1], [2, 1], [1, 2], [2, 2]]);
}

#[test]
fn a_garment_removed_after_its_region_takes_the_sleeve_and_leaves_the_hand() {
    let (manifest, atlas, outcomes) = run_on(with_arms, json!([
        region_step("topwear", "handwear-L", 242.0, 102.0),
        { "op": "remove", "target": "topwear" },
        region_step("topwear", "handwear-L", 242.0, 102.0)
    ]));
    assert_eq!(outcomes, [Outcome::Done, Outcome::Done, skipped(Skip::TargetMissing)]);
    let atlas = atlas.unwrap();
    let arm = layer(&manifest, "handwear-L");
    assert!(arm.get("pieceRegions").is_none() && arm.get("pieces").is_none(), "{arm}");
    let [x, y, ..] = cut_in(arm, &atlas);
    assert_eq!(pixel(&atlas, x + 3, y + 3), [0, 0, 0, 0]);
    assert_eq!(pixel(&atlas, x, y), [200, 200, 40, 255]);
}

#[test]
fn a_region_can_be_drawn_again_of_a_piece_only_the_arm_holds() {
    // A watch the import saw in the raised arm alone: the hanging arm gets its region too.
    let watch = |manifest: &mut Value| {
        with_arms(manifest);
        let playback = &mut manifest["anime25dPlayback"];
        let arm = playback["layers"].as_array_mut().unwrap().iter_mut().find(|layer| layer["name"] == "arm-variant-wave-L").unwrap();
        arm["pieces"] = json!(["objects:watch"]);
        arm["pieceRegions"] = json!([{ "piece": "objects:watch", "mask": { "x": 32.0 / 64.0, "y": 0, "w": 4.0 / 64.0, "h": 4.0 / 32.0 } }]);
    };
    let (manifest, _, outcomes) = run_on(watch, json!([region_step("objects:watch", "handwear-L", 242.0, 102.0)]));
    assert_eq!(outcomes, [Outcome::Done]);
    assert_eq!(layer(&manifest, "handwear-L")["pieces"], json!(["objects:watch"]));
}

#[test]
fn a_layer_full_of_regions_takes_one_only_in_place_of_its_own() {
    let full = |mine: bool| move |manifest: &mut Value| {
        with_arms(manifest);
        let arm = manifest["anime25dPlayback"]["layers"].as_array_mut().unwrap().iter_mut().find(|layer| layer["name"] == "handwear-L").unwrap();
        let mask = json!({ "x": 32.0 / 64.0, "y": 0, "w": 4.0 / 64.0, "h": 4.0 / 32.0 });
        arm["pieceRegions"] = (0..128).map(|index| if mine && index == 0 { "topwear".into() } else { format!("objects:thing-x{index}") })
            .map(|piece: String| json!({ "piece": piece, "mask": mask })).collect();
        if mine {
            arm["pieces"] = arm["pieceRegions"].as_array().unwrap().iter().map(|region| region["piece"].clone()).collect();
        }
    };
    let step = || json!([region_step("topwear", "handwear-L", 242.0, 102.0)]);
    assert_eq!(run_on(full(false), step()).2, [skipped(Skip::TooManyPieces)]);
    let (manifest, _, outcomes) = run_on(full(true), step());
    assert_eq!(outcomes, [Outcome::Done]);
    let arm = layer(&manifest, "handwear-L");
    assert_eq!([arm["pieces"].as_array().unwrap().len(), arm["pieceRegions"].as_array().unwrap().len()], [128, 128]);
}

#[test]
fn an_atlas_a_region_grows_keeps_the_accents_masks_where_they_were() {
    let accent = |manifest: &mut Value| {
        with_arms(manifest);
        manifest["anime25dPlayback"]["pieces"] = json!({ "version": 1, "pieces": [{
            "id": "topwear:bow", "label": "蝴蝶结", "kind": "accessory", "source": "ai-vision",
            "accents": [{ "label": "扣", "layer": "topwear:bow", "mask": { "x": 32.0 / 64.0, "y": 8.0 / 32.0, "w": 8.0 / 64.0, "h": 8.0 / 32.0 } }]
        }] });
    };
    let (manifest, atlas, outcomes) = run_on(accent, json!([
        region_step("topwear", "handwear-L", 242.0, 102.0),
        region_step("topwear", "arm-variant-wave-L", 300.0, 100.0),
        region_step("topwear:bow", "handwear-L", 240.0, 100.0)
    ]));
    assert_eq!(outcomes, [Outcome::Done; 3]);
    let atlas = atlas.unwrap();
    assert!(atlas.height > 32);
    let accent = &manifest["anime25dPlayback"]["pieces"]["pieces"][0]["accents"][0]["mask"];
    assert_eq!(rect_in(accent, &atlas), [32, 8, 40, 16]);
}

/// `with_arms`, the wave with a model, and drawn flat on the other arm; the player reads nothing of the model here.
fn with_wave(manifest: &mut Value) {
    with_arms(manifest);
    let layers = manifest["anime25dPlayback"]["layers"].as_array_mut().unwrap();
    let wave = layers.last_mut().unwrap();
    wave["armVariant"] = json!({ "gesture": "wave", "lift": "whole", "model": { "upper": 30, "fore": 28 } });
    let mut flat = wave.clone();
    flat["name"] = json!("arm-variant-wave-R");
    flat["side"] = json!("R");
    flat["armVariant"].as_object_mut().unwrap().remove("model");
    layers.push(flat);
}

fn hold_step(side: &str, [out, up, forward, swivel]: [f64; 4]) -> Value {
    json!({ "op": "hold", "target": "wave", "side": side, "out": out, "up": up, "forward": forward, "swivel": swivel })
}

#[test]
fn a_gesture_is_held_where_the_last_step_says_and_drawn_again_when_all_is_0() {
    let held = |steps: Value| {
        let (manifest, atlas, outcomes) = run_on(with_wave, steps);
        assert!(atlas.is_none() && outcomes.iter().all(|outcome| *outcome == Outcome::Done), "{outcomes:?}");
        assert!(layer(&manifest, "arm-variant-wave-R")["armVariant"].get("held").is_none(), "the other arm");
        layer(&manifest, "arm-variant-wave-L")["armVariant"].clone()
    };
    let arm = held(json!([hold_step("L", [0.05, -0.03, 0.0, 0.1])]));
    assert_eq!(arm["held"], json!({ "out": 0.05, "up": -0.03, "swivel": 0.1 }));
    assert_eq!(arm["model"], json!({ "upper": 30, "fore": 28 }));
    let again = held(json!([hold_step("L", [0.05, -0.03, 0.2, 0.1]), hold_step("L", [0.0, 0.25, 0.0, 0.0])]));
    assert_eq!(again["held"], json!({ "out": 0.0, "up": 0.25 }));
    let back = held(json!([hold_step("L", [0.05, 0.0, 0.0, 0.0]), { "op": "hold", "target": "wave", "side": "L", "out": 0, "up": 0 }]));
    assert!(back.get("held").is_none());
}

#[test]
fn a_gesture_not_there_or_drawn_flat_is_not_held_elsewhere() {
    let one = |step: Value| run_on(with_wave, json!([step])).2[0];
    let mut chin = hold_step("L", [0.1; 4]);
    chin["target"] = json!("chin");
    assert_eq!(one(chin), skipped(Skip::TargetMissing));
    assert_eq!(one(hold_step("R", [0.1; 4])), skipped(Skip::NoModel));
}

#[test]
fn a_hold_is_well_formed_or_the_record_is_refused() {
    let (manifest, atlas) = package();
    let refused = |change: fn(&mut Value)| {
        let mut step = hold_step("L", [0.25, -0.25, 0.25, -0.5]);
        change(&mut step);
        let Ok(record) = serde_json::from_value::<EditRecord>(json!({ "recordVersion": 1, "basis": { "sourceMasterAssetId": "master-1" }, "steps": [step] })) else { return true };
        matches!(apply_with_images(&manifest, &atlas, &record, BASE, &images()), Err(EditError::Record(_)))
    };
    assert!(!refused(|_| {}));
    assert!(refused(|step| step["out"] = json!(0.26)));
    assert!(refused(|step| step["up"] = json!(-0.26)));
    assert!(refused(|step| step["forward"] = json!(0.26)));
    assert!(refused(|step| step["swivel"] = json!(0.51)));
    assert!(refused(|step| step["side"] = json!("l")));
    assert!(refused(|step| step["target"] = json!(" ")));
    assert!(refused(|step| drop(step.as_object_mut().unwrap().remove("up"))));
}

#[test]
fn chain_gives_a_piece_s_part_its_chains_or_takes_them_off() {
    let chains = json!([[[154, 100], [150.5, 110], [148, 122]], [[154, 100], [160, 121]]]);
    let kept = json!([
        { "joints": [[154.0, 100.0], [150.5, 110.0], [148.0, 122.0]] },
        { "joints": [[154.0, 100.0], [160.0, 121.0]] }
    ]);
    let step = |target: &str, chains: &Value| json!({ "op": "chain", "target": target, "chains": chains });
    let table = |manifest: &mut Value| {
        manifest["anime25dPlayback"]["pieces"] = json!({ "version": 1, "pieces": [
            { "id": "topwear:bow", "label": "bow", "kind": "garment", "source": "ai-vision", "motion": null },
            { "id": "earwear:birdcage@l", "label": "earring", "kind": "accessory", "side": "L", "source": "ai-vision", "motion": { "motion": "dangle" } }
        ] });
    };
    let (manifest, atlas, outcomes) = run_on(table, json!([step("topwear:bow", &chains), step("earwear:birdcage@l", &chains), step("neckwear", &chains)]));
    assert_eq!(outcomes, [Outcome::Done; 3]);
    assert!(atlas.is_none(), "no pixel changes");
    let playback = &manifest["anime25dPlayback"];
    let parts = playback["partProfile"]["parts"].as_array().unwrap();
    let (was, _) = package();
    let was: Value = serde_json::from_slice(&was).unwrap();
    // Its part takes them and stays as it was.
    let mut earring = was["anime25dPlayback"]["partProfile"]["parts"][0].clone();
    earring["chains"] = kept.clone();
    assert_eq!(parts[0], earring);
    // A part drawn together with other things is not it: the layer gets one of its own, as one with none does.
    assert_eq!(parts[1], was["anime25dPlayback"]["partProfile"]["parts"][1]);
    assert_eq!(parts.len(), 4);
    let bow = layer(&manifest, "topwear:bow");
    let side = |at: &str, size: &str| bow[at].as_f64().unwrap() + bow[size].as_f64().unwrap();
    let motion = json!({ "motion": "flutter", "anchor": [154.0, 100.0], "bone": "chest", "material": "ribbon", "stiffness": 0.3, "weight": 0.3 });
    let mut part = motion.clone();
    part["name"] = json!("bow");
    part["layer"] = json!("topwear:bow");
    part["separate"] = json!(true);
    part["box"] = json!([bow["x"].as_f64(), bow["y"].as_f64(), side("x", "w"), side("y", "h")]);
    part["chains"] = kept.clone();
    assert_eq!(parts[2], part);
    assert_eq!([&parts[3]["layer"], &parts[3]["name"], &parts[3]["bone"]], ["neckwear", "neckwear", "chest"]);
    // The table says the one that held still moves; not its chains.
    assert_eq!(playback["pieces"]["pieces"][0]["motion"], motion);
    assert_eq!(playback["pieces"]["pieces"][1]["motion"], json!({ "motion": "dangle" }));

    // An earring with no part swings as metal, on the head; `null` takes chains off and leaves the part.
    let (manifest, _, outcomes) = run(json!([step("earwear:birdcage@r", &chains), step("earwear:birdcage@l", &chains), step("earwear:birdcage@l", &Value::Null), step("topwear:bow", &Value::Null)]));
    assert_eq!(outcomes, [Outcome::Done; 4]);
    let parts = manifest["anime25dPlayback"]["partProfile"]["parts"].as_array().unwrap();
    assert_eq!(parts.len(), 3, "taking off what is not there adds nothing");
    assert_eq!(parts[0], was["anime25dPlayback"]["partProfile"]["parts"][0]);
    assert_eq!([&parts[2]["motion"], &parts[2]["material"], &parts[2]["bone"]], ["dangle", "metal", "head"]);

    // A package without a profile gets one; with a full one only a part that is there takes chains.
    let bare = |manifest: &mut Value| drop(manifest["anime25dPlayback"].as_object_mut().unwrap().remove("partProfile"));
    let (manifest, _, outcomes) = run_on(bare, json!([step("topwear:bow", &Value::Null), step("topwear:bow", &chains)]));
    assert_eq!(outcomes, [Outcome::Done; 2]);
    assert_eq!(manifest["anime25dPlayback"]["partProfile"]["source"], "none");
    let full = |manifest: &mut Value| {
        let parts = manifest["anime25dPlayback"]["partProfile"]["parts"].as_array_mut().unwrap();
        parts.resize(MAX_PARTS, parts[1].clone());
    };
    let (_, _, outcomes) = run_on(full, json!([step("topwear:bow", &chains), step("earwear:birdcage@l", &chains)]));
    assert_eq!(outcomes, [Outcome::Skipped(Skip::TooManyParts), Outcome::Done]);
}

#[test]
fn chain_is_skipped_where_the_player_takes_none_and_refused_out_of_its_limits() {
    let step = |target: &str, chains: Value| json!({ "op": "chain", "target": target, "chains": chains });
    let line = |joints: usize| json!((0..joints).map(|i| [i, 16_384]).collect::<Vec<_>>());
    let (manifest, _, outcomes) = run_on(
        |manifest| manifest["anime25dPlayback"]["layers"].as_array_mut().unwrap().iter_mut().for_each(|layer| {
            if layer["name"] == "neckwear" { layer["fade"] = json!("raised") }
        }),
        json!([step("front-hair", json!([line(2)])), step("neckwear", json!([line(2)])), step("headwear:none", json!([line(2)]))]),
    );
    assert_eq!(outcomes, [Outcome::Skipped(Skip::NotEditable), Outcome::Skipped(Skip::NotEditable), Outcome::Skipped(Skip::TargetMissing)]);
    assert_eq!(manifest["anime25dPlayback"]["partProfile"]["parts"].as_array().unwrap().len(), 2);

    let (manifest, atlas) = package();
    let read = |step: Value| {
        let steps = json!({ "recordVersion": 1, "basis": { "sourceMasterAssetId": "master-1" }, "steps": [step] });
        serde_json::from_value::<EditRecord>(steps).is_ok_and(|record| apply_with_images(&manifest, &atlas, &record, BASE, &images()).is_ok())
    };
    assert!(read(step("topwear:bow", json!(vec![line(16); 8]))) && read(step("topwear:bow", json!([line(2)]))));
    for bad in [json!([]), json!(vec![line(2); 9]), json!([line(1)]), json!([line(17)]), json!([[[0, 0], [0, 16_385]]]), json!([[[0, 0], [1]]]), json!([{ "joints": [[0, 0], [1, 1]] }])] {
        assert!(!read(step("topwear:bow", bad.clone())), "{bad}");
    }
    assert!(!read(json!({ "op": "chain", "target": "topwear:bow" })), "`chains` is written out");
}

#[test]
fn strands_take_the_place_of_a_layer_of_hair_s_own() {
    let own = |manifest: &mut Value| {
        for layer in manifest["anime25dPlayback"]["layers"].as_array_mut().unwrap() {
            layer["strands"] = json!([{ "x": 1, "rootY": 2, "tipY": 3 }]);
        }
    };
    let step = |target: &str, strands: Value| json!({ "op": "strands", "target": target, "strands": strands });
    let two = json!([{ "x": 104, "rootY": 100.5, "tipY": 118 }, { "x": 112, "rootY": 99, "tipY": 121 }]);
    let (manifest, atlas, outcomes) = run_on(own, json!([
        step("front-hair", json!([])), step("front-hair", two.clone()), step("front-hair-2", json!([])), step("neckwear", two.clone()), step("front-hair-9", two.clone())
    ]));
    assert_eq!(outcomes, [Outcome::Done, Outcome::Done, Outcome::Done, Outcome::Skipped(Skip::NotEditable), Outcome::Skipped(Skip::TargetMissing)]);
    assert!(atlas.is_none(), "no pixel changes");
    assert_eq!(layer(&manifest, "front-hair")["strands"], json!([{ "x": 104.0, "rootY": 100.5, "tipY": 118.0 }, { "x": 112.0, "rootY": 99.0, "tipY": 121.0 }]));
    assert_eq!(layer(&manifest, "front-hair-2")["strands"], json!([]), "that layer alone, not the class");
    assert_eq!(layer(&manifest, "neckwear")["strands"], json!([{ "x": 1, "rootY": 2, "tipY": 3 }]));

    let (manifest, atlas) = package();
    let read = |strands: Value| {
        let steps = json!({ "recordVersion": 1, "basis": { "sourceMasterAssetId": "master-1" }, "steps": [step("front-hair", strands)] });
        serde_json::from_value::<EditRecord>(steps).is_ok_and(|record| apply_with_images(&manifest, &atlas, &record, BASE, &images()).is_ok())
    };
    let row = |count: usize| json!((0..count).map(|x| json!({ "x": x, "rootY": 0, "tipY": 1 })).collect::<Vec<_>>());
    assert!(read(row(0)) && read(row(32)));
    let at = |x: f64, root: f64, tip: f64| json!({ "x": x, "rootY": root, "tipY": tip });
    let bad = [row(33), json!([at(2.0, 0.0, 1.0), at(2.0, 0.0, 1.0)]), json!([at(2.0, 0.0, 1.0), at(1.0, 0.0, 1.0)]), json!([at(1.0, 5.0, 5.0)]), json!([at(16_385.0, 0.0, 1.0)]), json!([{ "x": 1, "rootY": 0 }]), Value::Null];
    for strands in bad {
        assert!(!read(strands.clone()), "{strands}");
    }
}

/// A bust's arm of the side R, its layer at (100, 200): hanging straight down as long as drawn, raised with its elbow a
/// little toward the viewer; `wave` beside it, the same arm with a forearm of its own.
fn arms(manifest: &mut Value) {
    let model = |fore: f64| {
        json!({
            "upper": 100, "fore": fore, "radius": [20, 18, 16, 14], "cuff": 0.8, "bare": 9, "bareShift": 2,
            "restReach": [[20, 20], null, [16, 12], [15, 3]],
            "rest": { "shoulder": [10, 10, 0], "elbow": [10, 110, 0], "wrist": [10, 110.0 + fore, 0] },
            "raised": { "shoulder": [10, 10, 0], "elbow": [10, 90, 60], "wrist": [10.0 - fore, 90, 60] },
        })
    };
    for (index, gesture, fore) in [(5, "wave", 40.0), (6, "chest", 50.0)] {
        let layer = &mut manifest["anime25dPlayback"]["layers"][index];
        (layer["role"], layer["side"], layer["x"], layer["y"]) = (json!("arm-variant"), json!("R"), json!(100), json!(200));
        layer["armVariant"] = json!({ "gesture": gesture, "model": model(fore) });
    }
}

fn arm_step(pose: &str, joint: &str, x: f64, y: f64) -> Value {
    json!({ "op": "arm", "target": "chest", "side": "R", "pose": pose, "joint": joint, "x": x, "y": y })
}

fn armed(step: Value) -> ([Value; 2], Outcome) {
    let (manifest, _, outcomes) = run_on(arms, json!([step]));
    let model = |index: usize| manifest["anime25dPlayback"]["layers"][index]["armVariant"]["model"].clone();
    ([model(5), model(6)], outcomes[0])
}

fn near(value: &Value, wanted: &[f64]) {
    let got: Vec<f64> = value.as_array().map_or_else(|| vec![value.as_f64().unwrap()], |list| list.iter().map(|v| v.as_f64().unwrap()).collect());
    assert!(got.len() == wanted.len() && got.iter().zip(wanted).all(|(a, b)| (a - b).abs() < 1e-9), "{got:?} for {wanted:?}");
}

/// Both poses' bones are as long as `upper` and `fore` say.
fn bones_agree(model: &Value) {
    let at = |pose: &str, joint: &str| -> Vec<f64> { model[pose][joint].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect() };
    let long = |pose: &str, a: &str, b: &str| at(pose, a).iter().zip(at(pose, b)).map(|(a, b)| (a - b).powi(2)).sum::<f64>().sqrt();
    for pose in ["rest", "raised"] {
        near(&model["upper"], &[long(pose, "shoulder", "elbow")]);
        near(&model["fore"], &[long(pose, "elbow", "wrist")]);
    }
}

#[test]
fn a_raised_wrist_put_elsewhere_makes_the_forearm_that_long_and_leaves_what_is_drawn_where_it_is() {
    let ([wave, chest], outcome) = armed(arm_step("raised", "wrist", 50.0, 290.0));
    assert_eq!(outcome, DONE);
    near(&chest["raised"]["wrist"], &[-50.0, 90.0, 60.0]);
    near(&chest["fore"], &[60.0]);
    // The sleeve ended 40 px from the elbow, and does.
    near(&chest["cuff"], &[40.0 / 60.0]);
    near(&chest["bareShift"], &[2.0]);
    // Hanging it goes the way it went, as long.
    near(&chest["rest"]["wrist"], &[10.0, 170.0, 0.0]);
    bones_agree(&chest);
    // Another gesture's forearm is its own.
    near(&wave["fore"], &[40.0]);
    // Off to the side: the bare skin stays where it is drawn, the bone going from it.
    let ([_, chest], _) = armed(arm_step("raised", "wrist", 60.0, 300.0));
    near(&chest["raised"]["wrist"], &[-40.0, 100.0, 60.0]);
    let (from, long) = ([10.0, 90.0], 2600f64.sqrt());
    let at = chest["bareShift"].as_f64().unwrap();
    // (Its middle, 45 px along the old bone and 2 off it, is as far off the new one.)
    let p = [-35.0 - from[0], 88.0 - from[1]];
    assert!((at - (p[1] * -50.0 - p[0] * 10.0) / long).abs() < 1e-9, "{at}");
    bones_agree(&chest);
}

/// Off its bone, a sleeve stays where it is drawn as the bone goes from under it, however far the forearm is turned
/// toward the viewer.
#[test]
fn a_sleeve_off_its_bone_stays_where_it_is_drawn() {
    // Where the sleeve's end lies in the picture (§5.3.6): off the bone as much less as the bone is seen short.
    let end = |model: &Value| -> [f64; 2] {
        let at = |joint: &str| -> Vec<f64> { model["raised"][joint].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect() };
        let (e, w, cuff, shift) = (at("elbow"), at("wrist"), model["cuff"].as_f64().unwrap(), model["foreShift"][1].as_f64().unwrap());
        let [dx, dy] = [w[0] - e[0], w[1] - e[1]];
        let by = shift / (dx * dx + dy * dy + (w[2] - e[2]).powi(2)).sqrt();
        [e[0] + dx * cuff - dy * by, e[1] + dy * cuff + dx * by]
    };
    for turned in [60.0, 95.0] {
        let shifted = |manifest: &mut Value| {
            arms(manifest);
            let model = &mut manifest["anime25dPlayback"]["layers"][6]["armVariant"]["model"];
            (model["foreShift"], model["raised"]["wrist"][2]) = (json!([0, -7]), json!(turned));
        };
        let was = end(&run_on(shifted, json!([])).0["anime25dPlayback"]["layers"][6]["armVariant"]["model"]);
        for step in [arm_step("raised", "wrist", 60.0, 330.0), arm_step("raised", "elbow", 104.0, 281.0)] {
            let (manifest, _, outcomes) = run_on(shifted, json!([step]));
            assert_eq!(outcomes[0], DONE);
            let model = &manifest["anime25dPlayback"]["layers"][6]["armVariant"]["model"];
            assert_eq!(model["foreShift"][0], json!(0));
            assert_ne!(model["foreShift"][1], json!(-7));
            let is = end(model);
            assert!((is[0] - was[0]).abs() < 1e-9 && (is[1] - was[1]).abs() < 1e-9, "{is:?} for {was:?}");
        }
    }
    // All the way down, its middle lies where it was drawn, however it bends: its elbow moved, its wrist, and both.
    let bent = |manifest: &mut Value| {
        arms(manifest);
        let model = &mut manifest["anime25dPlayback"]["layers"][6]["armVariant"]["model"];
        model["radius"] = json!([20, 20, 20, 20, 20, 20, 20, 20, 20, 20, 20, 20]);
        model["restReach"] = json!([null, null, null, null, null, null, null, null, null, null, null, null]);
        (model["foreShift"], model["raised"]["wrist"][2]) = (json!([0, -9, -14, -12, -5, -7]), json!(70));
    };
    // Its middle's places in the picture, the first at the elbow's end.
    let middle = |model: &Value| -> Vec<[f64; 2]> {
        let at = |joint: &str| -> Vec<f64> { model["raised"][joint].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect() };
        let (e, w, cuff) = (at("elbow"), at("wrist"), model["cuff"].as_f64().unwrap());
        let [dx, dy] = [w[0] - e[0], w[1] - e[1]];
        let long = (dx * dx + dy * dy + (w[2] - e[2]).powi(2)).sqrt();
        model["foreShift"].as_array().unwrap().iter().enumerate().map(|(i, shift)| {
            let (share, by) = ((2.0 * (6 + i) as f64 / 11.0 - 1.0) * cuff, shift.as_f64().unwrap() / long);
            [e[0] + dx * share - dy * by, e[1] + dy * share + dx * by]
        }).collect()
    };
    let was = middle(&run_on(bent, json!([])).0["anime25dPlayback"]["layers"][6]["armVariant"]["model"]);
    let (wrist, elbow) = (arm_step("raised", "wrist", 62.0, 326.0), arm_step("raised", "elbow", 106.0, 284.0));
    for steps in [json!([wrist]), json!([elbow]), json!([wrist, elbow])] {
        let (manifest, _, outcomes) = run_on(bent, steps.clone());
        assert!(outcomes.iter().all(|o| *o == DONE), "{steps}");
        for [x, y] in middle(&manifest["anime25dPlayback"]["layers"][6]["armVariant"]["model"]).into_iter().skip(2) {
            // From the line through where it was drawn.
            let away = was.windows(2).map(|p| {
                let [dx, dy] = [p[1][0] - p[0][0], p[1][1] - p[0][1]];
                let t = (((x - p[0][0]) * dx + (y - p[0][1]) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
                ((x - p[0][0] - dx * t).powi(2) + (y - p[0][1] - dy * t).powi(2)).sqrt()
            }).fold(f64::INFINITY, f64::min);
            // (A second step goes by the line the first left, a bend between two of its places cut a little short.)
            assert!(away < if steps.as_array().unwrap().len() == 1 { 1e-9 } else { 0.5 }, "{steps}: {away}");
        }
    }
    // Seen all but end on, across the way it was drawn, the sleeve would have to be further off than the format has room for.
    let deep = |shift: Value| move |manifest: &mut Value| {
        arms(manifest);
        let model = &mut manifest["anime25dPlayback"]["layers"][6]["armVariant"]["model"];
        (model["foreShift"], model["raised"]["wrist"][2]) = (shift.clone(), json!(1560));
    };
    assert_eq!(run_on(deep(json!([0, -400])), json!([arm_step("raised", "wrist", 60.0, 291.0)])).2[0], DONE);
    assert_eq!(run_on(deep(json!([0, -400])), json!([arm_step("raised", "wrist", 110.0, 291.0)])).2[0], skipped(Skip::OutOfRange));
    assert_eq!(run_on(deep(Value::Null), json!([arm_step("raised", "wrist", 110.0, 291.0)])).2[0], DONE);
    // Put where it hangs, the raised sleeve is as it was: hanging it is on its bone.
    let hung = run_on(|manifest| { arms(manifest); manifest["anime25dPlayback"]["layers"][6]["armVariant"]["model"]["foreShift"] = json!([0, -7]); }, json!([arm_step("rest", "wrist", 130.0, 340.0)])).0;
    assert_eq!(hung["anime25dPlayback"]["layers"][6]["armVariant"]["model"]["foreShift"], json!([0, -7]));
}

#[test]
fn an_elbow_put_elsewhere_is_as_deep_as_the_arm_is_long() {
    // Nearer in the picture, it comes further toward the viewer, the forearm with it.
    let ([_, chest], outcome) = armed(arm_step("raised", "elbow", 110.0, 270.0));
    assert_eq!(outcome, DONE);
    near(&chest["upper"], &[100.0]);
    near(&chest["raised"]["elbow"], &[10.0, 70.0, 6400f64.sqrt()]);
    bones_agree(&chest);
    // Further than the arm was long, it is longer, and hanging as long too, where the portrait has its elbow.
    let ([wave, chest], _) = armed(arm_step("raised", "elbow", 110.0, 330.0));
    near(&chest["upper"], &[120.0]);
    near(&chest["raised"]["elbow"], &[10.0, 130.0, 0.0]);
    near(&chest["rest"]["elbow"], &[10.0, 110.0, 4400f64.sqrt()]);
    bones_agree(&chest);
    bones_agree(&wave);
}

#[test]
fn the_hanging_arm_is_one_for_every_gesture_of_its_side() {
    let (both, outcome) = armed(arm_step("rest", "elbow", 116.0, 310.0));
    assert_eq!(outcome, DONE);
    for model in &both {
        near(&json!(model["rest"]["elbow"].as_array().unwrap()[..2]), &[16.0, 110.0]);
        // The drawn arm lies where it lay: the bone 6 px to the right at the elbow has more of it on its left (+) side.
        let sides = &model["restReach"];
        near(&sides[0], &[20.0, 20.0]);
        assert!(sides[1].is_null());
        bones_agree(model);
    }
    let long = 2536f64.sqrt();
    near(&both[1]["restReach"][2], &[16.0 + 220.0 / long, 12.0 - 220.0 / long]);
    near(&both[1]["restReach"][3], &[15.0 + 60.0 / long, 3.0 - 60.0 / long]);
    let ([wave, chest], _) = armed(arm_step("rest", "shoulder", 114.0, 210.0));
    assert_eq!(wave["rest"]["shoulder"], chest["rest"]["shoulder"]);
    // (Across the bone as it slants now, all but level.)
    let reach = &chest["restReach"][0];
    assert!((reach[0].as_f64().unwrap() - 24.0).abs() < 0.01 && (reach[1].as_f64().unwrap() - 16.0).abs() < 0.01, "{reach}");
    near(&chest["raised"]["shoulder"], &[10.0, 10.0, 0.0]);
}

#[test]
fn a_joint_that_cannot_be_there_is_skipped() {
    assert_eq!(armed(arm_step("raised", "wrist", 110.0, 290.0)).1, skipped(Skip::OutOfRange));
    assert_eq!(armed(arm_step("raised", "wrist", -16384.0, 290.0)).1, skipped(Skip::OutOfRange));
    let mut other = arm_step("rest", "elbow", 110.0, 300.0);
    other["target"] = json!("point");
    assert_eq!(armed(other).1, skipped(Skip::TargetMissing));
    let flat = |manifest: &mut Value| {
        arms(manifest);
        manifest["anime25dPlayback"]["layers"][6]["armVariant"].as_object_mut().unwrap().remove("model");
    };
    assert_eq!(run_on(flat, json!([arm_step("raised", "elbow", 110.0, 300.0)])).2, [skipped(Skip::NoModel)]);
    let bad = |key: &str, value: Value| {
        let mut step = arm_step("raised", "elbow", 110.0, 300.0);
        step[key] = value;
        let (manifest, atlas) = package();
        let record = json!({ "recordVersion": 1, "basis": { "sourceMasterAssetId": "master-1" }, "steps": [step] });
        serde_json::from_value::<EditRecord>(record).map_or(true, |record| matches!(apply(&manifest, &atlas, &record, BASE), Err(EditError::Record(_))))
    };
    assert!(bad("joint", json!("hand")) && bad("pose", json!("held")) && bad("x", json!(20000)) && bad("side", json!("left")));
}

#[test]
fn a_standing_figure_s_hanging_forearm_is_as_long_as_it_is_put() {
    let standing = |manifest: &mut Value| {
        arms(manifest);
        let model = &mut manifest["anime25dPlayback"]["layers"][6]["armVariant"]["model"];
        (model["restFore"], model["restCuff"], model["cuffFrom"]) = (json!(50), json!(0.9), json!(0.6));
    };
    let model = |steps: Value| {
        let (manifest, _, outcomes) = run_on(standing, steps);
        assert!(outcomes.iter().all(|outcome| *outcome == DONE));
        manifest["anime25dPlayback"]["layers"][6]["armVariant"]["model"].clone()
    };
    let hung = model(json!([arm_step("rest", "wrist", 110.0, 370.0)]));
    near(&hung["rest"]["wrist"], &[10.0, 170.0, 0.0]);
    near(&hung["restFore"], &[60.0]);
    near(&hung["fore"], &[50.0]);
    // The cuff, 45 px from the elbow, and where it begins, 30.
    near(&hung["restCuff"], &[0.75]);
    near(&hung["cuffFrom"], &[0.5]);
    // The raised wrist is no matter of the hanging one's.
    let raised = model(json!([arm_step("raised", "wrist", 50.0, 290.0)]));
    near(&raised["rest"]["wrist"], &[10.0, 160.0, 0.0]);
    near(&raised["restFore"], &[50.0]);
    // Without `restCuff` its hanging sleeve is as long as its forearm, whatever the raised one's cuff.
    let bare = |manifest: &mut Value| {
        standing(manifest);
        for index in [5, 6] {
            manifest["anime25dPlayback"]["layers"][index]["armVariant"]["model"].as_object_mut().unwrap().remove("restCuff");
        }
    };
    let (manifest, _, _) = run_on(bare, json!([arm_step("rest", "wrist", 120.0, 360.0)]));
    let reach = &manifest["anime25dPlayback"]["layers"][6]["armVariant"]["model"]["restReach"];
    near(&reach[3], &[15.0 + 500.0 / 2600f64.sqrt(), 0.0]);
    // Two joints that each have a place, too far apart for the length between them to have one.
    let far = arm_step("raised", "wrist", 16384.0, 16384.0);
    assert_eq!(run_on(standing, json!([far])).2, [skipped(Skip::OutOfRange)]);
}

fn with_head(manifest: &mut Value) {
    let eye = |x: i32| json!({ "x0": x, "y0": 180, "x1": x + 30, "y1": 200, "icx": x + 15, "icy": 190, "closeY": 196 });
    manifest["anime25dPlayback"]["anchors"] = json!({
        "neckPivot": { "x": 200, "y": 260 }, "bodyPivot": { "x": 200, "y": 390 }, "neckTop": 250, "neckBottom": 280,
        "mouth": { "cx": 200, "cy": 230, "x0": 190, "y0": 226, "x1": 212, "y1": 234 }, "eyeL": eye(150),
    });
    let lattice = json!({ "box": [100, 120, 300, 260], "grid": 3, "back": (0..18).map(|n| n % 5 - 2).collect::<Vec<i32>>(), "multiply": [1, 0.9, 0.9] });
    manifest["anime25dPlayback"]["turnKeyforms"]["face"] = json!({ "plus": lattice, "minus": lattice });
}

#[test]
fn an_anchor_is_put_where_it_is_given_and_a_mouth_takes_its_bounds_along() {
    let steps = json!([
        { "op": "anchor", "target": "neckPivot", "x": 204.5, "y": 262 },
        { "op": "anchor", "target": "neckBottom", "y": 284 },
        { "op": "anchor", "target": "irisL", "x": 163, "y": 191.5 },
        { "op": "anchor", "target": "lidL", "y": 198 },
        { "op": "anchor", "target": "mouth", "x": 203, "y": 226 },
        { "op": "anchor", "target": "irisR", "x": 230, "y": 190 },
        { "op": "anchor", "target": "mouth", "x": 16380, "y": 226 },
    ]);
    let (manifest, _, outcomes) = run_on(with_head, steps);
    assert!(outcomes[..5].iter().all(|outcome| *outcome == DONE), "{outcomes:?}");
    assert_eq!(outcomes[5..], [skipped(Skip::TargetMissing), skipped(Skip::OutOfRange)]);
    assert_eq!(
        manifest["anime25dPlayback"]["anchors"],
        json!({
            "neckPivot": { "x": 204.5, "y": 262.0 }, "bodyPivot": { "x": 200, "y": 390 }, "neckTop": 250, "neckBottom": 284.0,
            "mouth": { "cx": 203.0, "cy": 226.0, "x0": 193.0, "y0": 222.0, "x1": 215.0, "y1": 230.0 },
            "eyeL": { "x0": 150, "y0": 180, "x1": 180, "y1": 200, "icx": 163.0, "icy": 191.5, "closeY": 198.0 },
        })
    );
    // An anchor there is none of; a height with an x, and a point without one.
    for step in [json!({ "op": "anchor", "target": "chin", "x": 1, "y": 2 }), json!({ "op": "anchor", "target": "neckTop", "x": 1, "y": 2 }), json!({ "op": "anchor", "target": "mouth", "y": 2 })] {
        assert!(refused(step.clone()), "{step}");
    }
}

#[test]
fn a_part_is_moved_and_stretched_at_one_full_turn_and_its_points_still_lead_back_to_rest() {
    let turn = |family: &str, way: &str, x: f64, wide: f64| json!({ "op": "turn", "target": family, "way": way, "x": x, "y": -4, "wide": wide, "high": 1.5 });
    let (manifest, _, outcomes) = run_on(with_head, json!([turn("face", "plus", 6.0, 0.5), turn("face", "up", 6.0, 0.5), turn("nose", "plus", 6.0, 0.5), turn("face", "minus", 16300.0, 1.0)]));
    assert_eq!(outcomes, [DONE, skipped(Skip::TargetMissing), skipped(Skip::TargetMissing), skipped(Skip::OutOfRange)]);
    let mut before = json!({ "anime25dPlayback": { "turnKeyforms": {} } });
    with_head(&mut before);
    let face = |manifest: &Value, way: &str| manifest["anime25dPlayback"]["turnKeyforms"]["face"][way].clone();
    let (was, is) = (face(&before, "plus"), face(&manifest, "plus"));
    near(&is["box"], &[156.0, 81.0, 256.0, 291.0]);
    assert_eq!((&is["grid"], &is["multiply"]), (&was["grid"], &was["multiply"]));
    let rest = |lattice: &Value| -> Vec<f64> {
        let (bounds, back) = (&lattice["box"], lattice["back"].as_array().unwrap());
        let side = |k: usize| bounds[k].as_f64().unwrap();
        (0..18).map(|n| {
            let (axis, step) = (n % 2, if n % 2 == 0 { n / 2 % 3 } else { n / 6 });
            side(axis) + (side(axis + 2) - side(axis)) * step as f64 / 2.0 + back[n].as_f64().unwrap()
        }).collect()
    };
    near(&json!(rest(&is)), &rest(&was));
    assert_eq!(face(&manifest, "minus"), face(&before, "minus"));
    assert!(refused(turn("face", "plus", 0.0, 0.2)) && refused(turn("face", "left", 0.0, 1.0)));
}

/// Whether a record of this step alone is refused.
fn refused(step: Value) -> bool {
    let (manifest, atlas) = package();
    let record = json!({ "recordVersion": 1, "basis": { "sourceMasterAssetId": "master-1" }, "steps": [step] });
    serde_json::from_value::<EditRecord>(record).map_or(true, |record| apply_with_images(&manifest, &atlas, &record, BASE, &images()).is_err())
}
