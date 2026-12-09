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

/// The id the test package goes by.
const BASE: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

fn record(steps: Value) -> EditRecord {
    serde_json::from_value(json!({ "recordVersion": 1, "basis": { "sourceMasterAssetId": "master-1" }, "steps": steps }))
        .unwrap()
}

fn run(steps: Value) -> (Value, Option<atlas::Atlas>, Vec<Outcome>) {
    run_on(|_| {}, steps)
}

/// As `run`, on the package changed first by `change` (given the manifest).
fn run_on(change: impl FnOnce(&mut Value), steps: Value) -> (Value, Option<atlas::Atlas>, Vec<Outcome>) {
    let (manifest, atlas) = package();
    let mut manifest: Value = serde_json::from_slice(&manifest).unwrap();
    change(&mut manifest);
    let edited = apply(&serde_json::to_vec(&manifest).unwrap(), &atlas, &record(steps), BASE).unwrap();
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
    assert_eq!(recolor::shift([40, 40, 40], recolor::Shift { hue: 0, saturation: 0, lightness: 20 }), [83, 83, 83]);
    assert_eq!(recolor::shift([200, 30, 40], recolor::Shift { hue: 0, saturation: 0, lightness: 0 }), [200, 30, 40]);
    assert_eq!(recolor::shift([200, 30, 40], recolor::Shift { hue: 0, saturation: -100, lightness: 0 }), [115, 115, 115]);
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
    let once = recolor::shift([200, 30, 40], recolor::Shift { hue: 0, saturation: 0, lightness: -50 });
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
        let edited = apply(&manifest, &atlas, &record, BASE).unwrap();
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
