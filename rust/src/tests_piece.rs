//! A garment's pieces swinging each as what it is (`piece_swing`) against the TypeScript player: rust/fixtures/piece-oracle.json
//! is what `piecePhysics.ts` and the player made of them (rust/scripts/piece-oracle.ts makes it again).

use serde_json::{Value, json};

use crate::frame::FigureCore;
use crate::package::{Layer, PartProfile};
use crate::piece_swing::{PieceKind, PiecePhysics, for_layer, kind_of, material_of, soft_limit};

/// How far a vertex may stand from where the TypeScript player put it, in canvas pixels.
const PLACE: f32 = 1e-3;

const TEST_FIGURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../src/fixtures/test-figure/");

fn oracle() -> Value {
    serde_json::from_str(include_str!("../fixtures/piece-oracle.json")).unwrap()
}

fn kind_named(name: &str) -> PieceKind {
    match name {
        "bow" => PieceKind::Bow,
        "panel" => PieceKind::Panel,
        "rope" => PieceKind::Rope,
        "pendant" => PieceKind::Pendant,
        "collar" => PieceKind::Collar,
        "skirt" => PieceKind::Skirt,
        _ => panic!("{name}"),
    }
}

/// A part as the oracle gives one: a version 1 part profile's.
fn part(given: &Value) -> crate::package::Part {
    serde_json::from_value(given.clone()).unwrap()
}

fn numbers(v: &Value) -> Vec<f64> {
    v.as_array().unwrap().iter().map(|n| n.as_f64().unwrap()).collect()
}

fn points(v: &Value) -> Vec<[f32; 2]> {
    numbers(v).chunks(2).map(|p| [p[0] as f32, p[1] as f32]).collect()
}

#[test]
fn a_part_is_told_its_kind_and_its_material_as_the_typescript_player_tells_them() {
    let oracle = oracle();
    let base = json!({"name": "x", "layer": "topwear", "separate": true, "box": [0, 0, 100, 100], "anchor": [50, 0], "bone": "chest", "motion": "sway", "material": "", "stiffness": 0.3, "weight": 0.3});
    let cases = oracle["kinds"].as_array().unwrap();
    assert!(cases.len() > 50);
    for case in cases {
        let mut given = base.clone();
        given["motion"] = case["motion"].clone();
        let names: Vec<&str> = case["names"].as_array().unwrap().iter().map(|n| n.as_str().unwrap()).collect();
        let kind = kind_of(&part(&given), &names, case["box"]["w"].as_f64().unwrap(), case["box"]["h"].as_f64().unwrap());
        assert_eq!(kind, kind_named(case["kind"].as_str().unwrap()), "{names:?} {}", case["motion"]);
    }
    let cases = oracle["materials"].as_array().unwrap();
    assert!(cases.len() > 500);
    for case in cases {
        let mut given = base.clone();
        for field in ["material", "stiffness", "weight"] {
            given[field] = case[field].clone();
        }
        let ours = material_of(&part(&given), kind_named(case["kind"].as_str().unwrap()));
        let theirs = &case["out"];
        let fields = [
            ("frequency", ours.frequency),
            ("damping", ours.damping),
            ("gravity", ours.gravity),
            ("bend", ours.bend),
            ("maxAngle", ours.max_angle),
            ("air", ours.air),
            ("inertia", ours.inertia),
        ];
        for (name, value) in fields {
            // (A part's stiffness and weight are read as singles, as every part's are.)
            let expected = theirs[name].as_f64().unwrap();
            assert!((value - expected).abs() <= 1e-7 * expected.abs().max(1.0), "{} {} {}: {name} {value} for {expected}", case["material"], case["kind"], case["stiffness"]);
        }
    }
    for case in oracle["softLimit"].as_array().unwrap() {
        let [turn, limit, expected] = [0, 1, 2].map(|i| case[i].as_f64().unwrap());
        let ours = soft_limit(turn, limit);
        assert!((ours - expected).abs() <= 1e-15, "{turn} {limit}: {ours} for {expected}");
        assert!(ours.abs() <= limit || ours == turn);
    }
}

/// A layer as the oracle's run names it.
fn run_layer(run: &Value) -> Layer {
    let mut given = json!({"group": "body", "x": 0, "y": 0, "w": 100, "h": 100, "atlas": {"x": 0, "y": 0, "w": 1, "h": 1}});
    for (key, value) in run["layer"].as_object().unwrap() {
        given[key] = value.clone();
    }
    serde_json::from_value(given).unwrap()
}

#[test]
fn a_piece_swings_step_by_step_as_the_typescript_player_swings_it() {
    let oracle = oracle();
    let (mut worst, mut compared, mut swung) = (0.0f32, 0, 0);
    for run in oracle["runs"].as_array().unwrap() {
        let name = run["name"].as_str().unwrap();
        let rest = points(&run["rest"]);
        let indices: Vec<u32> = run["indices"].as_array().unwrap().iter().map(|i| i.as_u64().unwrap() as u32).collect();
        let profile: Option<PartProfile> = run.get("parts").map(|parts| serde_json::from_value(json!({"parts": parts})).unwrap());
        let physics = for_layer(&run_layer(run), profile.as_ref(), run["label"].as_str(), &rest, &indices, run["faceHeight"].as_f64().unwrap());
        let Some(mut physics) = physics else {
            assert!(run["kind"].is_null(), "{name}: swings in the TypeScript player");
            continue;
        };
        assert_eq!(physics.kind, kind_named(run["kind"].as_str().expect(name)), "{name}");
        let material = &run["material"];
        assert!((physics.material.max_angle - material["maxAngle"].as_f64().unwrap()).abs() < 1e-7, "{name}");
        let samples = run["samples"].as_array().unwrap();
        let mut next = 0;
        for (index, step) in run["steps"].as_array().unwrap().iter().enumerate() {
            let [dx, dy, shear] = ["dx", "dy", "shear"].map(|k| step[k].as_f64().unwrap());
            let mut deformed: Vec<[f32; 2]> = rest.iter().map(|r| [(r[0] as f64 + dx + shear * r[1] as f64) as f32, (r[1] as f64 + dy) as f32]).collect();
            let transform: [f32; 9] = numbers(&step["transform"]).iter().map(|&v| v as f32).collect::<Vec<_>>().try_into().unwrap();
            let moved = physics.apply(step["time"].as_f64().unwrap(), step["physics"].as_bool().unwrap(), step["wind"].as_bool().unwrap(), &rest, &mut deformed, &transform);
            let Some(sample) = samples.get(next).filter(|s| s["step"].as_u64() == Some(index as u64)) else { continue };
            next += 1;
            assert_eq!(moved, sample["moved"].as_bool().unwrap(), "{name} step {index}: moved");
            let theirs = points(&sample["deformed"]);
            for (v, (ours, theirs)) in deformed.iter().zip(&theirs).enumerate() {
                let error = (ours[0] - theirs[0]).abs().max((ours[1] - theirs[1]).abs());
                worst = worst.max(error);
                assert!(error < PLACE, "{name} step {index} vertex {v}: {ours:?} for {theirs:?}");
                // (Off where its garment carried it, not where a shear put it.)
                let carried = [(rest[v][0] as f64 + dx + shear * rest[v][1] as f64) as f32, (rest[v][1] as f64 + dy) as f32];
                if (theirs[0] - carried[0]).abs().max((theirs[1] - carried[1]).abs()) > 1.0 {
                    swung += 1;
                }
            }
            compared += 1;
        }
        assert_eq!(next, samples.len(), "{name}: every sample reached");
    }
    // (It swings: many a vertex stood a pixel or more off where its garment carried it.)
    assert!(compared > 200 && swung > 1000, "{compared} samples, {swung} swung");
    eprintln!("worst place {worst} px over {compared} samples");
}

/// The test figure as a package of version 9 whose top is the piece the oracle's figure made it (`playback`), as
/// rust/scripts/piece-oracle.ts makes it; `swinging` false leaves its part out, so that nothing of it swings.
fn package(figure: &Value, swinging: bool) -> FigureCore {
    let mut m = crate::tests::as_eight(&std::fs::read(format!("{TEST_FIGURE}manifest.json")).unwrap());
    let p = &mut m["anime25dPlayback"];
    let given = &figure["playback"];
    p["version"] = json!(9);
    let top = p["layers"].as_array_mut().unwrap().iter_mut().find(|l| l["role"] == "topwear").unwrap();
    top["role"] = given["role"].clone();
    top["piece"] = given["piece"].clone();
    p["pieces"] = given["pieces"].clone();
    if swinging {
        p["partProfile"] = given["partProfile"].clone();
    }
    if let Some(ground) = given.get("groundY") {
        p["anchors"]["groundY"] = ground.clone();
    }
    let atlas = std::fs::read(format!("{TEST_FIGURE}atlas.png")).unwrap();
    FigureCore::read(&serde_json::to_vec(&m).unwrap(), &atlas).unwrap()
}

/// How far each sampled frame of `core` driven as `figure` was stands from where the TypeScript player put each layer
/// of her body, at most.
fn drive(mut core: FigureCore, figure: &Value) -> f32 {
    for (switch, on) in figure["switches"].as_object().unwrap() {
        // The switches it does not read are the host's to play, and off here.
        assert!(core.set_switch(switch, on.as_bool().unwrap()) || !on.as_bool().unwrap(), "{switch}");
    }
    let dt = figure["dt"].as_f64().unwrap();
    let samples = figure["samples"].as_array().unwrap();
    let (mut next, mut worst) = (0, 0.0f32);
    for (index, driven) in figure["frames"].as_array().unwrap().iter().enumerate() {
        core.rest();
        for (key, value) in driven.as_object().unwrap() {
            assert!(core.set(key, value.as_f64().unwrap() as f32), "{key}");
        }
        let frame = core.step(dt);
        let Some(sample) = samples.get(next).filter(|s| s["frame"].as_u64() == Some(index as u64)) else { continue };
        next += 1;
        for seen in sample["layers"].as_array().unwrap() {
            if seen["opacity"].as_f64().unwrap() == 0.0 {
                continue;
            }
            let layer = seen["name"].as_str().unwrap();
            let range = core.layout().layers.iter().find(|l| l.name == layer).unwrap().vertices.clone().unwrap();
            let theirs = points(&seen["drawn"]);
            assert_eq!(theirs.len(), range.len(), "frame {index} {layer}: vertex count");
            for (at, theirs) in range.zip(&theirs) {
                let [x, y] = frame.positions[at];
                worst = worst.max((x - theirs[0]).abs().max((y - theirs[1]).abs()));
            }
        }
    }
    assert_eq!(next, samples.len(), "every sample reached");
    worst
}

#[test]
fn a_figures_piece_swings_as_the_typescript_player_swings_it() {
    // The test figure turning her torso one way and back, leaning, rising and turning her head: her top a collar (by
    // its label), a skirt meshed along its drawing, and a bow on her as she stands on her bones, each swinging from
    // where her body carries it, and her neck as it is.
    let oracle = oracle();
    let figures = oracle["figures"].as_array().unwrap();
    assert_eq!(figures.len(), 3);
    for figure in figures {
        let name = figure["name"].as_str().unwrap();
        let worst = drive(package(figure, true), figure);
        assert!(worst < PLACE, "{name}: {worst} px off");
        // (Not as if it did not swing: that stands well off.)
        let still = drive(package(figure, false), figure);
        assert!(still > 1.0, "{name}: {still} px off without its swing");
        eprintln!("{name}: worst place {worst} px; {still} px without its swing");
    }
}

#[test]
fn a_piece_with_its_physics_off_goes_as_its_garment_carries_it_and_settles_from_there() {
    let rest: Vec<[f32; 2]> = (0..=20).flat_map(|i| [[45.0, i as f32 * 10.0], [55.0, i as f32 * 10.0]]).collect();
    let drawn: Vec<usize> = (0..rest.len()).collect();
    let given = json!({"name": "x", "layer": "t", "separate": true, "box": [40, 0, 60, 200], "anchor": [50, 0], "motion": "dangle", "material": "silk", "stiffness": 0.3, "weight": 0.3});
    let part = part(&given);
    let mut physics = PiecePhysics::new(PieceKind::Rope, material_of(&part, PieceKind::Rope), &rest, &drawn, [50.0, 0.0], 300.0);
    let identity = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
    for f in 0..10 {
        let mut deformed: Vec<[f32; 2]> = rest.iter().map(|r| [r[0] + f as f32 * 10.0, r[1]]).collect();
        let carried = deformed.clone();
        assert!(!physics.apply(f as f64 / 30.0, false, false, &rest, &mut deformed, &identity));
        assert_eq!(deformed, carried);
    }
}
