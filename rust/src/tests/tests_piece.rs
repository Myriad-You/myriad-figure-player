//! A garment's pieces swinging each as what it is (`piece_swing`) against the TypeScript player: rust/fixtures/piece-oracle.json
//! is what `piecePhysics.ts` and the player made of them (rust/scripts/piece-oracle.ts makes it again).

use serde_json::{Value, json};

use crate::frame::FigureCore;
use crate::loop_rate::Air;
use crate::package::{Layer, PartProfile};
use crate::piece_swing::{PieceKind, PiecePhysics, for_layer, kind_of, material_of, soft_limit};

/// How far a vertex may stand from where the TypeScript player put it, in canvas pixels.
const PLACE: f32 = 1e-3;

const TEST_FIGURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../src/fixtures/test-figure/");
const BAKE_FIGURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/fixtures/bake-figure/");

fn oracle() -> Value {
    serde_json::from_str(include_str!("../../fixtures/piece-oracle.json")).unwrap()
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
        let physics = for_layer(&run_layer(run), profile.as_ref(), run["label"].as_str(), &rest, &indices, [run["faceY1"].as_f64().unwrap() - run["faceHeight"].as_f64().unwrap(), run["faceY1"].as_f64().unwrap()]);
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
            let moved = physics.apply(step["time"].as_f64().unwrap(), step["physics"].as_bool().unwrap(), Air { wind: step["wind"].as_bool().unwrap(), loop_seconds: step["loop"].as_f64().unwrap_or(0.0) }, &rest, &mut deformed, &transform);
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

#[test]
fn an_earring_and_a_charm_swing_step_by_step_as_the_typescript_player_swings_them() {
    let oracle = oracle();
    let (mut worst, mut compared, mut swung) = (0.0f64, 0, 0);
    for run in oracle["hangs"].as_array().unwrap() {
        let name = run["name"].as_str().unwrap();
        let tuning = (!run["part"].is_null()).then(|| crate::earwear::Tuning::of(&part(&run["part"])));
        let mut physics = crate::earwear::Pendulum::new(run["length"].as_f64().unwrap(), run["faceHeight"].as_f64().unwrap(), run["side"].as_f64().unwrap(), tuning);
        if !run["settles"].as_bool().unwrap() {
            physics = physics.ringing();
        }
        let anchor: [f64; 2] = numbers(&run["anchor"]).try_into().unwrap();
        for (index, step) in run["steps"].as_array().unwrap().iter().enumerate() {
            let [a, b, c, d, tx, ty]: [f64; 6] = numbers(&step["host"]).try_into().unwrap();
            let (yaw, at) = (step["yaw"].as_f64().unwrap(), [a * anchor[0] + c * anchor[1] + tx, b * anchor[0] + d * anchor[1] + ty]);
            physics.step(at[0], at[1], b.atan2(a), step["time"].as_f64().unwrap(), yaw, step["nod"].as_f64().unwrap(), true);
            let ours = crate::earwear::swung(&physics, yaw, at, anchor);
            let theirs = numbers(&step["m"]);
            // How far apart the two put its foot, `length` below where it hangs.
            let foot = |m: [f64; 6]| [m[0] * anchor[0] + m[2] * (anchor[1] + physics_length(run)) + m[4], m[1] * anchor[0] + m[3] * (anchor[1] + physics_length(run)) + m[5]];
            let (o, t) = (foot([0, 1, 3, 4, 6, 7].map(|k| ours[k] as f64)), foot(theirs.try_into().unwrap()));
            let error = (o[0] - t[0]).abs().max((o[1] - t[1]).abs());
            worst = worst.max(error);
            assert!(error < PLACE as f64, "{name} step {index}: {o:?} for {t:?}");
            compared += 1;
            if (t[0] - at[0]).abs() > 3.0 {
                swung += 1;
            }
        }
    }
    assert!(compared > 2000 && swung > 200, "{compared} steps, {swung} swung");
    eprintln!("worst foot {worst} px over {compared} steps");
}

fn physics_length(run: &Value) -> f64 {
    run["length"].as_f64().unwrap()
}

/// The test figure as a package of version 9 whose top is the piece the oracle's figure made it (`playback`), as
/// rust/scripts/piece-oracle.ts makes it; `swinging` false leaves its part out, so that nothing of it swings.
fn package(figure: &Value, swinging: bool) -> FigureCore {
    package_changed(figure, swinging, |_| {})
}

/// `package`'s, its playback then changed by `change`.
fn package_changed(figure: &Value, swinging: bool, change: impl Fn(&mut Value)) -> FigureCore {
    let given = &figure["playback"];
    let dir = if given.get("from") == Some(&json!("bake-figure")) { BAKE_FIGURE } else { TEST_FIGURE };
    let mut m = crate::tests::as_eight(&std::fs::read(format!("{dir}manifest.json")).unwrap());
    let p = &mut m["anime25dPlayback"];
    p["version"] = json!(9);
    let top = p["layers"].as_array_mut().unwrap().iter_mut().find(|l| l["role"] == "topwear").unwrap();
    let top_name = top["name"].clone();
    top["role"] = given["role"].clone();
    top["piece"] = given["piece"].clone();
    if let Some(fade) = given.get("fade") {
        top["fade"] = fade.clone();
    }
    p["pieces"] = given["pieces"].clone();
    if swinging {
        p["partProfile"] = given["partProfile"].clone();
    }
    if let Some(ground) = given.get("groundY") {
        p["anchors"]["groundY"] = ground.clone();
    }
    if let Some(torso) = given.get("torsoShell") {
        p["shellProfile"]["torso"]["enabled"] = torso.clone();
    }
    // Layers left out of her, by name.
    if let Some(gone) = given.get("drop").and_then(Value::as_array) {
        p["layers"].as_array_mut().unwrap().retain(|l| !gone.contains(&l["name"]));
    }
    // A brooch on her top, drawn with her nose's pixels.
    if let Some(brooch) = given.get("brooch") {
        let layers = p["layers"].as_array_mut().unwrap();
        let mut brooch = brooch.clone();
        brooch["atlas"] = layers.iter().find(|l| l["name"] == "nose").unwrap()["atlas"].clone();
        let at = layers.iter().position(|l| l["name"] == top_name).unwrap() + 1;
        layers.insert(at, brooch);
    }
    change(p);
    let atlas = std::fs::read(format!("{dir}atlas.png")).unwrap();
    FigureCore::read(&serde_json::to_vec(&m).unwrap(), &atlas).unwrap()
}

/// Where `core` driven as `figure` drew its piece (her test figure's top) at each frame, each frame's keys `also` set
/// after its own.
fn piece_drawn(mut core: FigureCore, figure: &Value, also: impl Fn(usize) -> Vec<(&'static str, f32)>) -> Vec<Vec<[f32; 2]>> {
    for (switch, on) in figure["switches"].as_object().unwrap() {
        assert!(core.set_switch(switch, on.as_bool().unwrap()) || !on.as_bool().unwrap(), "{switch}");
    }
    let dt = figure["dt"].as_f64().unwrap();
    let range = core.layout().layers.iter().find(|l| l.name == "topwear").unwrap().vertices.clone().unwrap();
    let mut drawn = Vec::new();
    for (index, driven) in figure["frames"].as_array().unwrap().iter().enumerate() {
        core.rest();
        for (key, value) in driven.as_object().unwrap() {
            assert!(core.set(key, value.as_f64().unwrap() as f32), "{key}");
        }
        for (key, value) in also(index) {
            assert!(core.set(key, value), "{key}");
        }
        drawn.push(core.step(dt).positions[range.clone()].to_vec());
    }
    drawn
}

#[test]
fn a_skirt_carried_whole_by_its_transform_does_not_swing() {
    // The oracle's split skirt on her bust, her torso's shell off: the reference player does not deform it vertex by
    // vertex but carries it whole by its transform (`localDynamic` false), and its piece never swings (`deformLayers`).
    let oracle = oracle();
    let figure = oracle["figures"].as_array().unwrap().iter().find(|f| f["name"] == "test-figure-skirt").unwrap();
    let off = |p: &mut Value| p["shellProfile"]["torso"]["enabled"] = json!(false);
    let core = package_changed(figure, true, off);
    assert!(!crate::piece_swing::deformed_by_vertex(&core.rig().playback, &core.rig().playback.layers[1]));
    assert_eq!(piece_drawn(core, figure, |_| vec![]), piece_drawn(package_changed(figure, false, off), figure, |_| vec![]));
    // On her torso's shell it is deformed so, and swings.
    let on = piece_drawn(package(figure, true), figure, |_| vec![]);
    assert_ne!(on, piece_drawn(package(figure, false), figure, |_| vec![]));
}

#[test]
fn a_piece_swings_only_while_it_is_shown() {
    // The oracle's split collar, fading as her blush does: shown only from frame 40 (`deformLayers` works out what
    // is shown). Hidden it is not swung, nor stepped: from frame 40 it swings as one that came in then.
    let oracle = oracle();
    let figure = oracle["figures"].as_array().unwrap().iter().find(|f| f["name"] == "test-figure-collar").unwrap();
    assert!(figure["frames"].as_array().unwrap().len() > 80);
    let fading = |p: &mut Value| {
        let top = p["layers"].as_array_mut().unwrap().iter_mut().find(|l| l["name"] == "topwear").unwrap();
        top["fade"] = json!("accentBlush");
    };
    let blush = |from: usize| move |index: usize| vec![("accentBlush", if index >= from { 1.0 } else { 0.0 })];
    let swinging = piece_drawn(package_changed(figure, true, fading), figure, blush(40));
    let still = piece_drawn(package_changed(figure, false, fading), figure, blush(40));
    assert_eq!(swinging[..40], still[..40], "hidden, not swung");
    assert_ne!(swinging[40..], still[40..], "shown, swung");
    // Shown all along it had swung before frame 40, and goes on from there.
    let shown = piece_drawn(package_changed(figure, true, fading), figure, blush(0));
    assert_ne!(shown[..40], still[..40]);
    assert_ne!(shown[40..], swinging[40..], "stepped while hidden");
}

#[test]
fn a_layer_is_worked_out_while_it_shows_or_is_an_eyes_white() {
    // (`shouldDeformLayer`: `HIDDEN_OPACITY`, and an eye's white, which masks its iris shut or not.)
    let layer = |name: &str| run_layer(&json!({"layer": {"name": name, "role": "topwear"}}));
    let (top, white) = (layer("topwear"), layer("eyewhite-L"));
    assert!(crate::stage::shows(&top, 0.004) && crate::stage::shows(&top, 1.0));
    assert!(!crate::stage::shows(&top, 0.0039) && !crate::stage::shows(&top, 0.0));
    assert!(crate::stage::shows(&white, 0.0));
}

#[test]
fn a_garment_is_deformed_vertex_by_vertex_as_the_typescript_player_deforms_it() {
    // (`resolveAnime25DLayerDeformationPolicy`'s `localDynamic` for a top or a skirt.) A skirt on a bust with her
    // shells off, of no fade or sway, is carried whole.
    let oracle = oracle();
    let figure = oracle["figures"].as_array().unwrap().iter().find(|f| f["name"] == "test-figure-skirt").unwrap();
    let quiet = |p: &mut Value| {
        p["shellProfile"]["enabled"] = json!(false);
        p["shellProfile"]["torso"]["enabled"] = json!(false);
    };
    let base = package_changed(figure, true, quiet).rig().playback.clone();
    let skirt = base.layers[1].clone();
    assert_eq!(skirt.role, "bottomwear");
    let by_vertex = |change: &dyn Fn(&mut crate::package::Playback, &mut Layer)| {
        let (mut playback, mut layer) = (base.clone(), skirt.clone());
        change(&mut playback, &mut layer);
        crate::piece_swing::deformed_by_vertex(&playback, &layer)
    };
    assert!(!by_vertex(&|_, _| {}));
    assert!(by_vertex(&|_, l| l.role = "topwear".into()));
    assert!(by_vertex(&|p, _| p.anchors.ground_y = Some(360.0)), "standing");
    // On her torso's shell: hers on, its torso on, each blended in.
    let shells = |on: bool, blend: f64, torso: bool, torso_blend: f64| {
        by_vertex(&|p, _| {
            p.shell_profile.enabled = on;
            p.shell_profile.blend = blend;
            p.shell_profile.torso.enabled = torso;
            p.shell_profile.torso.blend = torso_blend;
        })
    };
    assert!(shells(true, 0.5, true, 0.5));
    assert!(!shells(false, 0.5, true, 0.5) && !shells(true, 0.0, true, 0.5) && !shells(true, 0.5, false, 0.5) && !shells(true, 0.5, true, 0.0));
    // (A top's or a skirt's group is always her body's, and neither has a key of its own: the head, no-group and
    // own-key cases are `localDynamic`'s branches, not what a package has.) In her head's group, on her head's shell.
    assert!(by_vertex(&|p, l| {
        l.group = Some("head".into());
        p.shell_profile.enabled = true;
        p.shell_profile.blend = 0.5;
    }));
    assert!(!by_vertex(&|p, l| {
        l.group = Some("head".into());
        p.shell_profile.blend = 0.5;
    }));
    // In neither group, on neither shell.
    assert!(!by_vertex(&|p, l| {
        l.group = None;
        p.shell_profile.enabled = true;
        p.shell_profile.blend = 0.5;
        p.shell_profile.torso.enabled = true;
        p.shell_profile.torso.blend = 0.5;
    }));
    // Turning by a body key: the skirt's, or its piece's own; on her body only.
    let lattice = json!({"box": [0, 0, 1, 1], "grid": 2, "back": vec![0.0; 8]});
    let key: crate::package::TurnKey = serde_json::from_value(json!({"plus": lattice, "minus": lattice})).unwrap();
    let keyed = |name: &'static str, own: Option<&'static str>, group: &'static str| {
        let key = key.clone();
        by_vertex(&move |p, l| {
            p.body_turn_keyforms = Some([(name.to_string(), key.clone())].into());
            l.own_key = own.map(Into::into);
            l.group = Some(group.into());
        })
    };
    assert!(keyed("bottomwear", None, "body") && keyed("skirt-own", Some("skirt-own"), "body"));
    assert!(!keyed("topwear", None, "body") && !keyed("skirt-own", None, "body") && !keyed("bottomwear", None, "head"));
    assert!(by_vertex(&|_, l| l.phys = Some("hair".into())));
    assert!(!by_vertex(&|_, l| l.phys = Some("cloth".into())));
    assert!(by_vertex(&|_, l| l.fade = Some("accentBlush".into())));
    assert!(!by_vertex(&|_, l| l.fade = Some("maniacEyeShadow".into())) && !by_vertex(&|_, l| l.fade = Some("maniacMouthShadow".into())) && !by_vertex(&|_, l| l.fade = Some(String::new())));
}

/// How far each sampled frame of `core` driven as `figure` was stands from where the TypeScript player put each layer
/// of her body, at most.
fn drive(mut core: FigureCore, figure: &Value) -> f32 {
    for (switch, on) in figure["switches"].as_object().unwrap() {
        // The switches it does not read are the host's to play, and off here.
        assert!(core.set_switch(switch, on.as_bool().unwrap()) || !on.as_bool().unwrap(), "{switch}");
    }
    core.set_loop(figure.get("loop").and_then(Value::as_f64));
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
            // (A gesture arm pinned on a swinging top turns with the triangle it is pinned on, its far end off by ten
            // times the swing's roundings there: on the bake figure 1.1e-3 px, 1.2e-4 px pinned on a top that does not
            // swing. Held to twice the place.)
            let slack = if core.rig().playback.layers.iter().any(|l| l.name == layer && l.role == "arm-variant") { 2.0 } else { 1.0 };
            for (at, theirs) in range.zip(&theirs) {
                let [x, y] = frame.positions[at];
                worst = worst.max((x - theirs[0]).abs().max((y - theirs[1]).abs()) / slack);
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
    // where her body carries it, and her neck as it is; the skirt with her torso's shell off, which the reference player
    // carries whole and does not swing; the collar fading in at frame 40, not swung nor stepped until it shows, unless
    // what rides it shows (a brooch, the bake figure's necklace, a gesture arm raised) or a modelled arm follows it,
    // when it swings hidden too; not for gesture arms riding it put down. And the skirt in a breeze that comes round in
    // a loop, which its own breeze would have stand elsewhere.
    let oracle = oracle();
    let figures = oracle["figures"].as_array().unwrap();
    assert_eq!(figures.len(), 11);
    for figure in figures {
        let name = figure["name"].as_str().unwrap();
        let worst = drive(package(figure, true), figure);
        assert!(worst < PLACE, "{name}: {worst} px off");
        // (Not as if it did not swing: that stands well off. One carried whole is where it is either way.)
        let still = drive(package(figure, false), figure);
        if figure["playback"].get("torsoShell") == Some(&json!(false)) {
            assert!(still < PLACE, "{name}: {still} px off");
        } else {
            assert!(still > 1.0, "{name}: {still} px off without its swing");
        }
        if figure.get("loop").is_some() {
            let mut own = figure.clone();
            own.as_object_mut().unwrap().remove("loop");
            let own = drive(package(figure, true), &own);
            assert!(own > 0.1, "{name}: {own} px off in its own breeze");
        }
        eprintln!("{name}: worst place {worst} px; {still} px without its swing");
    }
}

#[test]
fn what_rides_a_layer_and_what_a_modelled_arm_follows_are_the_typescript_players() {
    // What a piece's swing is gated on besides its own showing (`deformLayers`): what rides its layer
    // (`attachmentDependents`) and whether a modelled arm follows it (`followedByArms`), on every layer of every figure,
    // as the reference player bound them.
    let oracle = oracle();
    for figure in oracle["figures"].as_array().unwrap() {
        let name = figure["name"].as_str().unwrap();
        let mut core = package(figure, true);
        core.step(figure["dt"].as_f64().unwrap());
        let (playback, stage) = (&core.rig().playback, core.stage());
        let theirs = figure["riders"].as_array().unwrap();
        for (index, layer) in playback.layers.iter().enumerate() {
            let given = theirs.iter().find(|r| r["name"] == layer.name.as_str());
            let mut want: Vec<&str> = given.map_or(vec![], |r| r["riders"].as_array().unwrap().iter().map(|n| n.as_str().unwrap()).collect());
            let mut got: Vec<&str> = stage.riders(playback, index).into_iter().map(|i| playback.layers[i].name.as_str()).collect();
            want.sort_unstable();
            got.sort_unstable();
            assert_eq!(got, want, "{name}: what rides {}", layer.name);
            assert_eq!(stage.modelled.follows_layer(index), given.is_some_and(|r| r["followed"] == true), "{name}: {} followed", layer.name);
        }
    }
}

#[test]
fn a_piece_with_its_physics_off_goes_as_its_garment_carries_it_and_settles_from_there() {
    let rest: Vec<[f32; 2]> = (0..=20).flat_map(|i| [[45.0, i as f32 * 10.0], [55.0, i as f32 * 10.0]]).collect();
    let drawn: Vec<usize> = (0..rest.len()).collect();
    let given = json!({"name": "x", "layer": "t", "separate": true, "box": [40, 0, 60, 200], "anchor": [50, 0], "motion": "dangle", "material": "silk", "stiffness": 0.3, "weight": 0.3});
    let part = part(&given);
    let mut physics = PiecePhysics::new(PieceKind::Rope, material_of(&part, PieceKind::Rope), &rest, &drawn, [50.0, 0.0], 300.0, true, None);
    let identity = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
    for f in 0..10 {
        let mut deformed: Vec<[f32; 2]> = rest.iter().map(|r| [r[0] + f as f32 * 10.0, r[1]]).collect();
        let carried = deformed.clone();
        assert!(!physics.apply(f as f64 / 30.0, false, Air { wind: false, loop_seconds: 0.0 }, &rest, &mut deformed, &identity));
        assert_eq!(deformed, carried);
    }
}

#[test]
fn a_parts_chains_are_read_within_their_limits_only() {
    let read = |chains: Value| {
        let mut given = json!({"name": "x", "layer": "topwear", "separate": true, "box": [0, 0, 100, 100], "anchor": [50, 0], "bone": "chest", "motion": "sway", "material": "", "stiffness": 0.3, "weight": 0.3});
        given["chains"] = chains;
        serde_json::from_value::<crate::package::Part>(given).is_ok_and(|part| part.valid())
    };
    let joints = |count: usize| json!({"joints": (0..count).map(|i| json!([i, 16_384])).collect::<Vec<_>>()});
    let chains = |count: usize, joint: usize| Value::Array(vec![joints(joint); count]);
    assert!([chains(1, 2), chains(8, 16)].into_iter().all(read));
    let bad = [json!(null), json!([]), chains(9, 2), chains(1, 1), chains(1, 17), json!([{"joints": [[0, 0], [0, 16_385]]}]), json!([{"joints": [[0, 0], [1]]}]), json!([[[0, 0], [1, 1]]]), json!([{}])];
    for given in bad {
        assert!(!read(given.clone()), "{given}");
    }
}

#[test]
fn a_loop_no_number_holds_a_rate_for_is_none() {
    for seconds in [1e-308, 1e308, f64::INFINITY, f64::NAN, 0.0, -3.4] {
        assert_eq!(crate::loop_rate::loop_rate(1.9, seconds, std::f64::consts::TAU), 1.9, "{seconds}");
    }
    assert_eq!((crate::loop_rate::loop_rate(1.15, 3.4, 1.0), crate::loop_rate::loop_rate(0.13, 3.4, 1.0)), (4.0 / 3.4, 1.0 / 3.4));
    assert_eq!([None, Some(f64::NAN), Some(f64::INFINITY), Some(-3.4), Some(3.4)].map(crate::loop_rate::loop_length), [0.0, 0.0, 0.0, 0.0, 3.4]);
}
