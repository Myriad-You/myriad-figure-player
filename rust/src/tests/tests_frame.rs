//! `FigureCore` against the TypeScript player: rust/fixtures/frame-oracle.json is what the TypeScript stage drew of the
//! test figure (src/fixtures/test-figure/) driven the same way (rust/scripts/frame-oracle.ts makes it again).

use crate::frame::{ByFace, Channel, Clip, DrawKind, FigureCore, Fixed, Frame, body_point, draw_list, glints_of, key_named};
use crate::stage::Pose;
use crate::tests_pose::{case, package};

/// How far a vertex may stand from where the TypeScript player put it, in canvas pixels.
const PLACE: f32 = 1e-3;

pub(crate) const TEST_FIGURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../src/fixtures/test-figure/");

pub(crate) fn test_figure() -> FigureCore {
    let manifest = std::fs::read(format!("{TEST_FIGURE}manifest.json")).unwrap();
    let atlas = std::fs::read(format!("{TEST_FIGURE}atlas.png")).unwrap();
    FigureCore::read(&manifest, &atlas).unwrap()
}

/// The test figure as a package of version 9 (docs/format.md §5.14): version 8's identity and axes, each layer of a
/// class naming its piece, and the table of them, as the reference runtime holds a figure not split further. `edit`
/// changes the playback before it is read.
fn test_figure_nine(edit: impl FnOnce(&mut serde_json::Value)) -> FigureCore {
    let mut m = crate::tests::as_eight(&std::fs::read(format!("{TEST_FIGURE}manifest.json")).unwrap());
    let p = &mut m["anime25dPlayback"];
    p["version"] = serde_json::json!(9);
    for layer in p["layers"].as_array_mut().unwrap() {
        if layer["role"] == "topwear" {
            layer["piece"] = serde_json::json!("topwear");
        }
    }
    p["pieces"] = serde_json::json!({"version": 1, "pieces": [{"id": "topwear", "label": "上衣", "kind": "garment", "source": "ai-vision"}]});
    edit(p);
    let atlas = std::fs::read(format!("{TEST_FIGURE}atlas.png")).unwrap();
    FigureCore::read(&serde_json::to_vec(&m).unwrap(), &atlas).unwrap()
}

fn oracle() -> serde_json::Value {
    serde_json::from_str(include_str!("../../fixtures/frame-oracle.json")).unwrap()
}

/// The layers a frame draws in their own places, in order: not a copy behind her face, her scalp's redraw or a brow
/// through her hair.
fn drawn_layers(frame: &Frame) -> Vec<(usize, f32)> {
    frame.draws.iter().filter(|d| d.kind == DrawKind::Own).map(|d| (d.layer, d.opacity)).collect()
}

/// A layer's opacity in the TypeScript player as it is drawn: none fainter than 0.004 but an eye white (`drawLayer`).
fn shown(opacity: f32, name: &str) -> f32 {
    if opacity < 0.004 && !name.starts_with("eyewhite") { 0.0 } else { opacity }
}

#[test]
fn frames_match_the_typescript_player() {
    match_the_typescript_player(test_figure());
}

#[test]
fn a_bust_whose_package_gives_her_neck_a_depth_turns_on_it_as_the_typescript_player_turns_her() {
    // rust/fixtures/frame-oracle-neck-depth.json: the test figure (a bust) with `neckDepth` 0.4 on her torso, driven as
    // for frame-oracle.json. The TypeScript player takes a bust's own (`figureShellProfile` only replaces a standing
    // figure's): her cylinder falls away as `figureRound`, her front stands out less toward her neck
    // (`figureFrontDepth`), and her neck and head are carried across only as far as it (`anime25DTorsoNeckOffsetX`).
    let neck: serde_json::Value = serde_json::from_str(include_str!("../../fixtures/frame-oracle-neck-depth.json")).unwrap();
    let mut m: serde_json::Value = serde_json::from_slice(&std::fs::read(format!("{TEST_FIGURE}manifest.json")).unwrap()).unwrap();
    m["anime25dPlayback"]["shellProfile"]["torso"]["neckDepth"] = neck["neckDepth"].clone();
    assert_eq!(neck["neckDepth"], 0.4);
    let atlas = std::fs::read(format!("{TEST_FIGURE}atlas.png")).unwrap();
    let core = FigureCore::read(&serde_json::to_vec(&m).unwrap(), &atlas).unwrap();
    // (Not as if she had none: some of her turned elsewhere.)
    let plain = oracle();
    let moved = |a: &serde_json::Value, b: &serde_json::Value| {
        let points = |v: &serde_json::Value| -> Vec<f64> { v["layers"].as_array().unwrap().iter().flat_map(|l| l["drawn"].as_array().into_iter().flatten().map(|p| p.as_f64().unwrap())).collect() };
        points(a).iter().zip(points(b)).map(|(p, q)| (p - q).abs()).fold(0.0, f64::max)
    };
    let most = plain["samples"].as_array().unwrap().iter().zip(neck["samples"].as_array().unwrap()).map(|(a, b)| moved(a, b)).fold(0.0, f64::max);
    assert!(most > 1.0, "{most} px");
    eprintln!("as if she had none: {most} px off");
    match_the_typescript_player_on(core, &neck);
}

#[test]
fn a_package_of_version_9_not_split_further_is_drawn_as_the_typescript_player_draws_it() {
    // Its pieces are its layers' classes, with no host, key or motion of their own: drawn as the same figure of
    // version 7 is (§5.14.5), which the TypeScript player drew for the reference, and nothing is missing.
    match_the_typescript_player(test_figure_nine(|_| ()));
    let (mut seven, mut nine) = (test_figure(), test_figure_nine(|_| ()));
    assert_eq!(nine.layout().layers.len(), seven.layout().layers.len());
    assert_eq!((&nine.layout().uvs, &nine.layout().indices), (&seven.layout().uvs, &seven.layout().indices));
    for core in [&mut seven, &mut nine] {
        assert!(core.set("headYaw", 0.6) && core.set("jaw", 0.5));
    }
    for _ in 0..30 {
        let (a, b) = (seven.step(1.0 / 60.0), nine.step(1.0 / 60.0));
        assert_eq!((a.positions, a.draws, a.masks), (b.positions, b.draws, b.masks));
        assert!(b.missing.is_empty(), "{:?}", b.missing);
    }
}

/// The test figure as a package of version 9 with a hair clip over her front hair (drawn with her nose's pixels), its
/// piece `headwear:clip`, and `turn` as its turn keys; `edit` changes the playback before it is read.
fn with_a_clip(turn: serde_json::Value, edit: impl Fn(&mut serde_json::Value)) -> FigureCore {
    test_figure_nine(|p| {
        let nose = p["layers"].as_array().unwrap().iter().find(|l| l["name"] == "nose").unwrap().clone();
        let mut clip = nose;
        for (k, v) in [("name", serde_json::json!("clip")), ("role", serde_json::json!("headwear")), ("piece", serde_json::json!("headwear:clip"))] {
            clip[k] = v;
        }
        for (k, v) in [("x", 100.0), ("y", 30.0), ("z", 21.0)] {
            clip[k] = serde_json::json!(v);
        }
        p["layers"].as_array_mut().unwrap().push(clip);
        p["turnKeyforms"] = turn.clone();
        edit(p);
    })
}

/// Her frames over a turn of her head, which carries a clip by what it is worn on and turns it by its key.
fn turning(mut core: FigureCore) -> Vec<Frame> {
    assert!(core.set("headYaw", 0.6) && core.set("headRoll", 0.3));
    (0..30).map(|_| core.step(1.0 / 60.0)).collect()
}

fn same(a: &[Frame], b: &[Frame]) -> bool {
    a.iter().zip(b).all(|(a, b)| (&a.positions, &a.draws, &a.masks) == (&b.positions, &b.draws, &b.masks))
}

#[test]
fn the_core_plays_a_version_9_package_split_into_pieces_as_section_5_14_5_says() {
    let piece = |p: &mut serde_json::Value, more: serde_json::Value| p["pieces"]["pieces"].as_array_mut().unwrap().push(more);
    let clip = |extra: serde_json::Value| {
        let mut entry = serde_json::json!({"id": "headwear:clip", "label": "发夹", "kind": "accessory", "source": "human"});
        entry.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        entry
    };
    let lattice = |v: f64| serde_json::json!({"box": [60.0, 20.0, 240.0, 120.0], "grid": 2, "back": vec![v; 8]});
    let key = |v: f64| serde_json::json!({"plus": lattice(v), "minus": lattice(-v)});
    let keys = serde_json::json!({"headwear": key(2.0), "headwear:clip": key(6.0)});

    // A piece that follows its host is worn on it, as a layer whose `mount` names it; and nothing is missing.
    let followed = turning(with_a_clip(keys.clone(), |p| piece(p, clip(serde_json::json!({"host": "face", "follow": "host"})))));
    let mounted = turning(with_a_clip(keys.clone(), |p| p["layers"].as_array_mut().unwrap().last_mut().unwrap()["mount"] = serde_json::json!("face")));
    let guessed = turning(with_a_clip(keys.clone(), |_| {}));
    assert!(same(&followed, &mounted));
    assert!(!same(&followed, &guessed), "the face, not the front hair it is drawn over");
    assert!(followed.iter().all(|f| f.missing.is_empty()), "{:?}", followed[0].missing);

    // A piece that follows its own key turns by it, as one whose role's key it were.
    let own = turning(with_a_clip(keys.clone(), |p| piece(p, clip(serde_json::json!({"follow": "own"})))));
    let as_its_roles = turning(with_a_clip(serde_json::json!({"headwear": key(6.0)}), |_| {}));
    assert!(same(&own, &as_its_roles));
    assert!(!same(&own, &guessed), "its own key, not its role's");
    assert!(own.iter().all(|f| f.missing.is_empty()));

    // Two layers of her top on one rectangle, one naming its piece, deform as one surface.
    let split = test_figure_nine(|p| {
        let mut second = p["layers"][1].clone();
        second["name"] = serde_json::json!("topwear:cardigan");
        second["piece"] = serde_json::json!("topwear:cardigan");
        p["layers"][1]["piece"] = serde_json::json!("topwear:shirt");
        p["layers"].as_array_mut().unwrap().insert(2, second);
    });
    let whole = test_figure_nine(|_| {});
    let span = |core: &FigureCore, i: usize| core.layout().layers[i].vertices.clone().unwrap();
    let (shirt, cardigan, top) = (span(&split, 1), span(&split, 2), span(&whole, 1));
    assert_eq!(split.layout().layers[2].name, "topwear:cardigan");
    let (worn, alone) = (turning(split), turning(whole));
    assert!(worn.iter().all(|f| f.missing.is_empty()));
    assert!(worn.iter().zip(&alone).all(|(w, a)| w.positions[shirt.clone()] == w.positions[cardigan.clone()] && w.positions[shirt.clone()] == a.positions[top.clone()]), "both pieces where her top alone is");
    assert!(worn[0].positions[shirt.clone()] != worn[29].positions[shirt], "her top turns with her");
}

/// The test figure as a package of version 10 (docs/format.md §5.15) with the clip of `with_a_clip` and `drawing`.
fn with_a_drawing(drawing: serde_json::Value) -> FigureCore {
    with_a_clip(serde_json::json!({}), |p| {
        p["version"] = serde_json::json!(10);
        p["drawing"] = drawing.clone();
    })
}

#[test]
fn a_layer_part_way_of_a_switch_is_drawn_in_both_its_places_and_one_cut_to_others_is_named_missing() {
    let switches = serde_json::json!([{"layers": ["clip"], "axis": "headYaw", "past": 0.3, "back": 0.2, "under": "face", "seconds": 0.5}]);
    let mut core = with_a_drawing(serde_json::json!({"version": 1, "switches": switches, "clips": []}));
    let named = |name: &str| core.layout().layers.iter().position(|l| l.name == name).unwrap();
    let (clip, face) = (named("clip"), named("face"));
    let places = |frame: &Frame| -> Vec<(usize, f32)> { drawn_layers(frame).into_iter().enumerate().filter(|(_, (i, _))| *i == clip).map(|(at, (_, opacity))| (at, opacity)).collect() };
    let last = |frame: &Frame| drawn_layers(frame).len() - 1;

    // Over her hair, in its own place and whole.
    let before = core.step(1.0 / 60.0);
    assert_eq!(places(&before), [(last(&before), 1.0)]);
    assert!(before.missing.is_empty());

    // Her head turned far enough, it is for a while drawn twice, never at less than whole in one of the two; then under
    // her face alone.
    assert!(core.set("headYaw", 0.9));
    let (mut twice, mut under) = (0, None);
    for _ in 0..120 {
        let frame = core.step(1.0 / 60.0);
        let at = places(&frame);
        assert!(at.iter().any(|(_, opacity)| *opacity == 1.0), "{at:?}");
        twice += usize::from(at.len() == 2);
        under = Some(at);
    }
    assert!((15..=31).contains(&twice), "{twice} frames");
    let place = drawn_layers(&before).iter().position(|(i, _)| *i == face).unwrap();
    assert_eq!(under.unwrap(), [(place, 1.0)]);

    // A layer cut to others is drawn whole, and the frame says so while it shows.
    let clips = serde_json::json!([{"layers": ["clip"], "inside": ["face"]}]);
    let mut cut = with_a_drawing(serde_json::json!({"version": 1, "switches": [], "clips": clips}));
    assert_eq!(cut.step(1.0 / 60.0).missing, ["layer-clips"]);
}

#[test]
fn an_own_mouth_speaks_without_its_tongue_and_teeth_which_a_frame_cannot_cut_to_it() {
    let (manifest, atlas) = package(case("of version 10, with eyes and a mouth of her own"));
    let mut core = FigureCore::read(&manifest, &atlas).unwrap();
    let names: Vec<String> = core.layout().layers.iter().map(|l| l.name.clone()).collect();
    let mouth = |frame: &Frame| -> Vec<String> { frame.draws.iter().map(|d| names[d.layer].clone()).filter(|name| name.starts_with("mouth")).collect() };

    // Shut, nothing of it is cut.
    let shut = core.step(1.0 / 60.0);
    assert_eq!(mouth(&shut), ["mouth-close"]);
    assert!(shut.missing.is_empty(), "{:?}", shut.missing);

    // Drawn whole they would lie over her face: her mouth's inside and its outline are drawn alone, and the frame says
    // that something is missing.
    assert!(core.set("jaw", 0.8));
    for shape in [None, Some("mouthWide"), Some("mouthRound")] {
        assert!(shape.is_none_or(|shape| core.set(shape, 1.0)));
        let frame = (0..60).map(|_| core.step(1.0 / 60.0)).last().unwrap();
        assert_eq!(mouth(&frame), ["mouth-own-fill", "mouth-own-line"], "{shape:?}");
        assert_eq!(frame.missing, ["layer-clips"], "{shape:?}");
        assert!(shape.is_none_or(|shape| core.set(shape, 0.0)));
    }
}

/// The test figure's manifest with a drawn gesture arm, a wave on her right (drawn with her nose's pixels).
fn with_a_wave() -> Vec<u8> {
    let mut m: serde_json::Value = serde_json::from_slice(&std::fs::read(format!("{TEST_FIGURE}manifest.json")).unwrap()).unwrap();
    let layers = m["anime25dPlayback"]["layers"].as_array_mut().unwrap();
    let mut arm = layers.iter().find(|l| l["name"] == "nose").unwrap().clone();
    for (k, v) in [
        ("name", serde_json::json!("arm-wave-R")),
        ("role", serde_json::json!("arm-variant")),
        ("side", serde_json::json!("R")),
        ("fade", serde_json::json!("armVariant")),
        ("armVariant", serde_json::json!({"gesture": "wave"})),
        ("z", serde_json::json!(30.0)),
    ] {
        arm[k] = v;
    }
    layers.push(arm);
    serde_json::to_vec(&m).unwrap()
}

/// Her face's vertices where they are drawn, from her stage stepped `frames` times with `d`, her body answering a hand
/// she raises (`GestureCarry`) as a host that draws her arms adds it; and what she has raised then.
fn face_with_a_wave(stage: &mut crate::Stage, carry: &mut crate::GestureCarry, rig: &crate::Rig, mesh: &crate::Mesh, d: &crate::Driver, t: &mut f64, frames: usize) -> (Vec<[f32; 2]>, [Option<String>; 2]) {
    let mut pose = None;
    for _ in 0..frames {
        *t += 1.0 / 60.0;
        let mut carried = d.clone();
        carry.step(&mut carried, 1.0 / 60.0, stage.raised());
        let mut frame = crate::StageFrame::new(*t, 1.0 / 60.0, &carried);
        frame.followed = d;
        frame.target = d;
        pose = Some(stage.step(&rig.playback, mesh, &frame));
    }
    let pose = pose.unwrap();
    let face = rig.playback.layers.iter().position(|l| l.role == "face").unwrap();
    let r = mesh.ranges[face].clone().unwrap();
    (stage.positions()[r].iter().map(|&p| body_point(&pose, p)).collect(), stage.raised().map(|g| g.map(str::to_owned)))
}

#[test]
fn a_raised_hand_tips_her_head_toward_it_and_let_go_she_comes_back() {
    let atlas = std::fs::read(format!("{TEST_FIGURE}atlas.png")).unwrap();
    let rig = crate::Rig::read(&with_a_wave(), &atlas).unwrap();
    let mesh = crate::Mesh::build(&rig.playback).unwrap();
    let (mut raised, mut still) = (crate::Stage::new(&rig.playback, &mesh, Some(&rig.atlas)), crate::Stage::new(&rig.playback, &mesh, Some(&rig.atlas)));
    let (mut carry, mut calm) = (crate::GestureCarry::default(), crate::GestureCarry::default());
    let (mut up, rest) = (crate::Driver::default(), crate::Driver::default());
    up[crate::driver::Key::handWaveR] = 1.0;
    let (mut t, mut u) = (0.0, 0.0);
    let apart = |a: &[[f32; 2]], b: &[[f32; 2]]| a.iter().zip(b).map(|(p, q)| (p[0] - q[0]).hypot(p[1] - q[1])).fold(0.0f32, f32::max);
    let (face, shown) = face_with_a_wave(&mut raised, &mut carry, &rig, &mesh, &up, &mut t, 60);
    let (calm_face, none) = face_with_a_wave(&mut still, &mut calm, &rig, &mesh, &rest, &mut u, 60);
    assert_eq!(shown, [None, Some("wave".to_owned())]);
    assert_eq!(none, [None, None]);
    // (Nothing else of a drawn gesture moves her face.)
    let most = apart(&face, &calm_face);
    assert!(most > 1.0, "her face {most} px from where it stands with her hand down");
    let (face, _) = face_with_a_wave(&mut raised, &mut carry, &rig, &mesh, &rest, &mut t, 360);
    let (calm_face, _) = face_with_a_wave(&mut still, &mut calm, &rig, &mesh, &rest, &mut u, 360);
    let last = apart(&face, &calm_face);
    assert!(last < 1e-3, "her face {last} px off six seconds after letting go");
}

#[test]
fn the_core_tips_her_head_toward_a_drawn_gesture_arm_it_shows_and_let_go_she_comes_back() {
    // (Her drawn gesture arms are in its frames, and her body answers them as the TypeScript player's does; her modelled
    // arms are not, `gesture-arms`, and nor is its answer to them.)
    let atlas = std::fs::read(format!("{TEST_FIGURE}atlas.png")).unwrap();
    let (mut raised, mut still) = (FigureCore::read(&with_a_wave(), &atlas).unwrap(), FigureCore::read(&with_a_wave(), &atlas).unwrap());
    let layers = &raised.layout().layers;
    let (face, arm) = (layers.iter().position(|l| l.role == "face").unwrap(), layers.iter().position(|l| l.name == "arm-wave-R").unwrap());
    let r = layers[face].vertices.clone().unwrap();
    let apart = |a: &Frame, b: &Frame| a.positions[r.clone()].iter().zip(&b.positions[r.clone()]).map(|(p, q)| (p[0] - q[0]).hypot(p[1] - q[1])).fold(0.0f32, f32::max);
    assert!(raised.set("handWaveR", 1.0));
    let mut most = 0.0f32;
    let mut shown = false;
    for _ in 0..60 {
        let (a, b) = (raised.step(1.0 / 60.0), still.step(1.0 / 60.0));
        assert!(a.missing.is_empty(), "{:?}", a.missing);
        shown |= a.draws.iter().any(|d| d.layer == arm && d.opacity > 0.5);
        most = most.max(apart(&a, &b));
    }
    assert!(shown, "her arm drawn waving");
    assert!(most > 1.0, "her face {most} px from where it stands with her hand down");
    assert!(raised.set("handWaveR", 0.0));
    let mut last = f32::INFINITY;
    for _ in 0..360 {
        last = apart(&raised.step(1.0 / 60.0), &still.step(1.0 / 60.0));
    }
    assert!(last < 1e-3, "her face {last} px off six seconds after letting go");
}

/// Drives `core` as the TypeScript player was driven for `rust/fixtures/frame-oracle.json` and holds every sampled
/// frame to what it drew.
fn match_the_typescript_player(core: FigureCore) {
    match_the_typescript_player_on(core, &oracle());
}

/// `match_the_typescript_player` against `oracle`, the TypeScript player driven the same way on another package.
fn match_the_typescript_player_on(core: FigureCore, oracle: &serde_json::Value) {
    match_frames(core, oracle, |_, _| {});
}

/// `match_the_typescript_player_on`, `before` given her and each frame's index before it is driven. A frame may set a
/// switch besides (`true` or `false`), for it alone; each frame is `dt` long, or as long as `dts` has it.
pub(crate) fn match_frames(mut core: FigureCore, oracle: &serde_json::Value, mut before: impl FnMut(&mut FigureCore, usize)) {
    let dt = oracle["dt"].as_f64().unwrap();
    let samples = oracle["samples"].as_array().unwrap();
    let mut next = 0;
    let (mut worst_place, mut worst_opacity) = (0.0f32, 0.0f32);
    for (index, numbers) in oracle["frames"].as_array().unwrap().iter().enumerate() {
        before(&mut core, index);
        core.rest();
        for (name, on) in oracle["switches"].as_object().unwrap() {
            assert!(core.set_switch(name, on.as_bool().unwrap()), "{name}");
        }
        for (name, value) in numbers.as_object().unwrap() {
            match value.as_bool() {
                Some(on) => assert!(core.set_switch(name, on), "{name}"),
                None => assert!(core.set(name, value.as_f64().unwrap() as f32), "{name}"),
            }
        }
        let frame = core.step(oracle["dts"].get(index).and_then(serde_json::Value::as_f64).unwrap_or(dt));
        let Some(sample) = samples.get(next).filter(|s| s["frame"].as_u64() == Some(index as u64)) else { continue };
        next += 1;
        assert!(frame.missing.is_empty(), "frame {index} lacks {:?}", frame.missing);
        let layout = core.layout();
        let layers = sample["layers"].as_array().unwrap();
        // Every layer, unless it reported only some (`only`, by name).
        let only = oracle["lone"].is_array();
        if !only {
            assert_eq!(layers.len(), layout.layers.len());
        }
        let drawn = drawn_layers(&frame);
        for (k, seen) in layers.iter().enumerate() {
            let i = if only { layout.layers.iter().position(|l| seen["name"].as_str() == Some(l.name.as_str())).unwrap() } else { k };
            let layer = &layout.layers[i];
            assert_eq!(seen["name"].as_str(), Some(layer.name.as_str()));
            let opacity = seen["opacity"].as_f64().unwrap() as f32;
            let ours = drawn.iter().find(|&&(l, _)| l == i).map_or(0.0, |&(_, o)| o);
            let expected = shown(opacity, &layer.name);
            worst_opacity = worst_opacity.max((ours - expected).abs());
            assert!((ours - expected).abs() < 1e-4, "frame {index} {}: opacity {ours} for {opacity}", layer.name);
            // A layer not drawn is not placed anew by the TypeScript stage: where it stands does not show.
            if opacity == 0.0 {
                continue;
            }
            let points: Vec<f32> = seen["drawn"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap() as f32).collect();
            let range = layer.vertices.clone().unwrap_or(0..0);
            assert_eq!(points.len() / 2, range.len(), "frame {index} {}: vertex count", layer.name);
            for (k, at) in range.enumerate() {
                let [x, y] = frame.positions[at];
                let error = (x - points[2 * k]).abs().max((y - points[2 * k + 1]).abs());
                worst_place = worst_place.max(error);
                assert!(error < PLACE, "frame {index} {} vertex {k}: ({x}, {y}) for ({}, {})", layer.name, points[2 * k], points[2 * k + 1]);
            }
        }
        // Drawn in the order it draws them: those it draws at all.
        if only {
            continue;
        }
        let order: Vec<usize> = sample["order"].as_array().unwrap().iter().map(|v| v.as_u64().unwrap() as usize).collect();
        let ours: Vec<usize> = drawn.iter().map(|&(l, _)| l).collect();
        let theirs: Vec<usize> = order.into_iter().filter(|l| ours.contains(l)).collect();
        assert_eq!(ours, theirs, "frame {index}: order");
    }
    assert_eq!(next, samples.len(), "every sample reached");
    eprintln!("worst place {worst_place} px, worst opacity {worst_opacity}");
}

#[test]
fn accessories_off_their_hosts_triangles_ride_their_hosts_as_the_typescript_player_carries_them() {
    // rust/fixtures/frame-oracle-lone.json: the test figure given glasses beside her face, a clip above her front hair,
    // a choker beside her neck and a brooch beside her top, each held by the nearest of what it goes on and anchored
    // where that has no triangle: the TypeScript player carries each by its host's deformation at the anchor and a
    // pixel across (`deformAnime25DSecondaryPoint`), as her head, her neck and her top turn, nod, lean and breathe.
    let lone: serde_json::Value = serde_json::from_str(include_str!("../../fixtures/frame-oracle-lone.json")).unwrap();
    assert!(lone["groundY"].is_null());
    match_the_typescript_player_on(held_alone(&lone), &lone);
}

#[test]
fn standing_accessories_off_their_hosts_triangles_ride_her_bones_as_the_typescript_player_carries_them() {
    // rust/fixtures/frame-oracle-lone-standing.json: the same, she standing on the canvas's bottom, so that her bones
    // carry each where its host has gone (`carryOnFigure` in `deformAnime25DSecondaryPoint`) as she leans and turns.
    let lone: serde_json::Value = serde_json::from_str(include_str!("../../fixtures/frame-oracle-lone-standing.json")).unwrap();
    assert_eq!(lone["groundY"], 360);
    match_the_typescript_player_on(held_alone(&lone), &lone);
}

#[test]
fn accessories_off_keyed_hosts_and_off_a_swinging_sleeve_ride_them_as_the_typescript_player_carries_them() {
    // rust/fixtures/frame-oracle-lone-keyed.json: the same bust, her face and front hair given turn keys that pull each
    // vertex its own way, a sleeve with a charm worn on it beside it, and a pendant the size of her neck beside that: the
    // anchor goes by its host's key at the host's vertex 0 and the pixel across by its vertex 1
    // (`writeAnime25DAttachmentTransform`), the charm swings with the sleeve as her arm does
    // (`deformAnime25DSecondaryPoint`'s `arm`), and the pendant's far edge turns as far as theirs does.
    let lone: serde_json::Value = serde_json::from_str(include_str!("../../fixtures/frame-oracle-lone-keyed.json")).unwrap();
    assert!(lone["groundY"].is_null() && lone["turnKeyforms"].is_object());
    match_the_typescript_player_on(held_alone(&lone), &lone);
}

/// The test figure given `oracle`'s accessories (`lone`: name, role, group and top left corner; drawn with her nose's
/// pixels), standing on its `groundY` where it gives one, with its `turnKeyforms` and `added` (layers, each a copy of
/// its `from` as given) where it gives them, each held alone by the host the reference player picks.
fn held_alone(oracle: &serde_json::Value) -> FigureCore {
    let (manifest, atlas) = held_alone_package(oracle);
    FigureCore::read(&manifest, &atlas).unwrap()
}

/// `held_alone`'s package: its manifest and atlas.
fn held_alone_package(oracle: &serde_json::Value) -> (Vec<u8>, Vec<u8>) {
    let mut m: serde_json::Value = serde_json::from_slice(&std::fs::read(format!("{TEST_FIGURE}manifest.json")).unwrap()).unwrap();
    if !oracle["groundY"].is_null() {
        m["anime25dPlayback"]["anchors"]["groundY"] = oracle["groundY"].clone();
    }
    let layers = m["anime25dPlayback"]["layers"].as_array_mut().unwrap();
    let nose = layers.iter().find(|l| l["name"] == "nose").unwrap().clone();
    let given = oracle["lone"].as_array().unwrap();
    assert_eq!(given.len(), 4);
    for spec in given {
        let mut layer = nose.clone();
        for (k, at) in ["name", "role", "group", "x", "y"].into_iter().zip(0..) {
            layer[k] = spec[at].clone();
        }
        layer["z"] = serde_json::json!(layers.len());
        layers.push(layer);
    }
    for given in oracle["added"].as_array().into_iter().flatten() {
        let mut layer = layers.iter().find(|l| l["name"] == given["from"]).unwrap().clone();
        for (k, v) in given.as_object().unwrap().iter().filter(|(k, _)| *k != "from") {
            layer[k] = v.clone();
        }
        layer["z"] = serde_json::json!(layers.len());
        layers.push(layer);
    }
    if oracle["turnKeyforms"].is_object() {
        m["anime25dPlayback"]["turnKeyforms"] = oracle["turnKeyforms"].clone();
    }
    let manifest = serde_json::to_vec(&m).unwrap();
    let atlas = std::fs::read(format!("{TEST_FIGURE}atlas.png")).unwrap();
    let rig = crate::Rig::read(&manifest, &atlas).unwrap();
    let mesh = crate::Mesh::build(&rig.playback).unwrap();
    let mut held = crate::attach::Attachment::bind_all(&rig.playback, &mesh, |_| None);
    let name = |i: usize| rig.playback.layers[i].name.as_str();
    let mut hosts: Vec<(&str, &str)> = held.iter_mut().filter_map(|a| Some((name(a.layer()), name(a.lones().next()?.host)))).collect();
    hosts.sort();
    let mut expected = vec![("lone-face", "face"), ("lone-hair", "front-hair"), ("lone-neck", "neck"), ("lone-top", "topwear")];
    if oracle["added"].is_array() {
        expected.insert(0, ("lone-big", "neck"));
        expected.insert(4, ("lone-sleeve", "handwear-R"));
    }
    assert_eq!(hosts, expected);
    (manifest, atlas)
}

#[test]
fn drawn_gesture_arms_rise_and_go_down_as_the_typescript_player_moves_them() {
    // rust/fixtures/gesture-oracle.json: two gesture arms held on her top, one moved whole and one lifted from the
    // shoulder, raised and put down while her body leans and turns, so the top under them turns: each is lifted as it
    // rests and then carried, its shift turned with her top. (Lifted where it is drawn instead, an arm on its way
    // misses by up to 0.016 px here.)
    // These arms are her top's copies, reading her top's block of the atlas, and her top's collar is repainted
    // (`collar::plain`) before each arm finds its anchor in its own pixels: the repaint is her top's alone, so each arm
    // finds it in the pixels the package drew, as the TypeScript player does. (Read from the repainted block, an arm's
    // anchor is some 0.04 px off, and each arm misses by up to some 2.6e-3 px as her top is squashed under it.)
    // Not to the bit: her vertices' own f32 steps, some 1.7e-4 px.
    const CARRIED: f32 = 3e-4;
    let oracle: serde_json::Value = serde_json::from_str(include_str!("../../fixtures/gesture-oracle.json")).unwrap();
    let mut m: serde_json::Value = serde_json::from_slice(&std::fs::read(format!("{TEST_FIGURE}manifest.json")).unwrap()).unwrap();
    let layers = m["anime25dPlayback"]["layers"].as_array_mut().unwrap();
    let top = layers.iter().find(|l| l["name"] == "topwear").unwrap().clone();
    for (i, arm) in oracle["arms"].as_array().unwrap().iter().enumerate() {
        let mut layer = top.clone();
        for (k, v) in arm.as_object().unwrap() {
            layer[k] = v.clone();
        }
        for (k, v) in [("role", serde_json::json!("arm-variant")), ("fade", serde_json::json!("armVariant")), ("z", serde_json::json!(30 + i))] {
            layer[k] = v;
        }
        layers.push(layer);
    }
    let atlas = std::fs::read(format!("{TEST_FIGURE}atlas.png")).unwrap();
    let mut core = FigureCore::read(&serde_json::to_vec(&m).unwrap(), &atlas).unwrap();
    for (name, on) in oracle["switches"].as_object().unwrap() {
        if !core.set_switch(name, on.as_bool().unwrap()) {
            assert!(!on.as_bool().unwrap(), "{name}");
        }
    }
    let dt = oracle["dt"].as_f64().unwrap();
    let samples = oracle["samples"].as_array().unwrap();
    // Each arm where it is held up, both arms up and her body still: what one on its way is well off.
    let held = samples.iter().find(|s| s["frame"] == 65).unwrap()["layers"].as_array().unwrap().clone();
    let (mut next, mut worst, mut moved) = (0, 0.0f32, 0);
    for (index, numbers) in oracle["frames"].as_array().unwrap().iter().enumerate() {
        core.rest();
        for (name, value) in numbers.as_object().unwrap() {
            assert!(core.set(name, value.as_f64().unwrap() as f32), "{name}");
        }
        let frame = core.step(dt);
        let Some(sample) = samples.get(next).filter(|s| s["frame"].as_u64() == Some(index as u64)) else { continue };
        next += 1;
        let drawn = drawn_layers(&frame);
        for seen in sample["layers"].as_array().unwrap() {
            let name = seen["name"].as_str().unwrap();
            let i = core.layout().layers.iter().position(|l| l.name == name).unwrap();
            let opacity = seen["opacity"].as_f64().unwrap() as f32;
            let ours = drawn.iter().find(|&&(l, _)| l == i).map_or(0.0, |&(_, o)| o);
            assert!((ours - shown(opacity, name)).abs() < 1e-4, "frame {index} {name}: opacity {ours} for {opacity}");
            if opacity == 0.0 {
                continue;
            }
            let points: Vec<f32> = seen["drawn"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap() as f32).collect();
            let range = core.layout().layers[i].vertices.clone().unwrap();
            assert_eq!(points.len() / 2, range.len(), "frame {index} {name}: vertex count");
            let up = held.iter().find(|l| l["name"] == name).unwrap()["drawn"].as_array().unwrap();
            for (k, at) in range.enumerate() {
                let [x, y] = frame.positions[at];
                let error = (x - points[2 * k]).abs().max((y - points[2 * k + 1]).abs());
                worst = worst.max(error);
                let place = if name == "topwear" { PLACE } else { CARRIED };
                assert!(error < place, "frame {index} {name} vertex {k}: ({x}, {y}) for ({}, {})", points[2 * k], points[2 * k + 1]);
                if name != "topwear" && (points[2 * k + 1] - up[2 * k + 1].as_f64().unwrap() as f32).abs() > 5.0 {
                    moved += 1;
                }
            }
        }
    }
    assert_eq!(next, samples.len(), "every sample reached");
    assert!(moved > 100, "only {moved} vertices of an arm on its way");
    eprintln!("worst place {worst} px");
}

#[test]
fn a_driver_number_is_set_by_its_name_alone_and_clamped() {
    assert!(key_named("headYaw").is_some());
    assert!(key_named("noSuchNumber").is_none());
    let mut core = test_figure();
    assert!(core.set("headYaw", 5.0));
    let key = key_named("headYaw").unwrap();
    assert_eq!(core.get("headYaw"), Some(key.range().1 as f32));
    assert_eq!(core.get("noSuchNumber"), None);
    assert!(!core.set("headYaw", f32::NAN));
    assert!(!core.set("noSuchNumber", 0.5));
    core.rest();
    assert_eq!(core.get("headYaw"), Some(key.rest() as f32));
    // Every number docs/driver.json lists is one it sets, by its name.
    let manifest: serde_json::Value = serde_json::from_str(include_str!("../../../docs/driver.json")).unwrap();
    for field in manifest["numbers"].as_array().unwrap() {
        let name = field["name"].as_str().unwrap();
        assert!(key_named(name).is_some(), "{name}");
    }
    // By the name a version 1 pose wrote one under it sets nothing, as the TypeScript player's `set`.
    let older: Vec<&str> = manifest["numbers"].as_array().unwrap().iter().filter_map(|f| f["poseV1Key"].as_str()).collect();
    assert_eq!(older.len(), 16);
    for name in older {
        assert!(!core.set(name, 0.5) && core.get(name).is_none() && core.current(name).is_none(), "{name}");
    }
    for field in manifest["numbers"].as_array().unwrap() {
        let name = field["name"].as_str().unwrap();
        assert_eq!(core.get(name), key_named(name).map(|k| k.rest() as f32), "{name}");
    }
    assert!(core.set_switch("hairWind", false) && core.set_switch("autoBlink", true) && !core.set_switch("noSuchSwitch", true));
}

/// The test figure's rig and mesh, and a pose its stage made, to change the fields of.
fn rig_and_pose() -> (crate::package::Rig, crate::mesh::Mesh, Pose) {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../src/fixtures/test-figure/");
    let rig = crate::package::Rig::read(&std::fs::read(format!("{dir}manifest.json")).unwrap(), &std::fs::read(format!("{dir}atlas.png")).unwrap()).unwrap();
    let mesh = crate::mesh::Mesh::build(&rig.playback).unwrap();
    let mut stage = crate::stage::Stage::new(&rig.playback, &mesh, Some(&rig.atlas));
    let driver = crate::driver::Driver::default();
    let pose = stage.step(&rig.playback, &mesh, &crate::stage::StageFrame::new(0.1, 0.1, &driver));
    (rig, mesh, pose)
}

fn a_pose() -> Pose {
    rig_and_pose().2
}

#[test]
fn a_point_is_where_the_shader_puts_it() {
    let mut core = test_figure();
    let frame = core.step(1.0 / 60.0);
    // At rest the body neither rolls, pitches nor rises: a point stays.
    let still = Pose { bend: [150.0, 300.0, 0.0, 0.0], lift: [150.0, 100.0, 360.0, 0.0], pitch: [200.0, 0.0, 0.0, 0.0], ..a_pose() };
    assert_eq!(body_point(&still, [120.0, 80.0]), [120.0, 80.0]);
    // Rolled a quarter turn about its pivot, wholly (no reach): (pivot + (dx, dy)) goes to (pivot + (−dy, dx)).
    let rolled = Pose { bend: [100.0, 100.0, 0.0, std::f32::consts::FRAC_PI_2], ..still.clone() };
    let [x, y] = body_point(&rolled, [110.0, 100.0]);
    assert!((x - 100.0).abs() < 1e-4 && (y - 110.0).abs() < 1e-4, "({x}, {y})");
    // Risen: the top of the span moves up by the amount, the bottom not at all.
    let risen = Pose { lift: [150.0, 100.0, 360.0, 10.0], ..still.clone() };
    assert!((body_point(&risen, [150.0, 100.0])[1] - 90.0).abs() < 1e-4);
    assert_eq!(body_point(&risen, [150.0, 360.0])[1], 360.0);
    assert!(!frame.positions.is_empty());
}

#[test]
fn the_layout_and_the_draws_hold_together() {
    let mut core = test_figure();
    let frame = core.step(1.0 / 60.0);
    let layout = core.layout();
    assert_eq!(layout.atlas.len() as u32, layout.atlas_width * layout.atlas_height * 4);
    assert_eq!(layout.uvs.len(), frame.positions.len());
    assert_eq!(layout.indices.len() % 3, 0);
    assert!(layout.indices.iter().all(|&i| (i as usize) < layout.uvs.len()));
    for d in &frame.draws {
        assert_eq!(d.triangles.len() % 3, 0);
        assert!(d.triangles.end as usize <= layout.indices.len());
    }
    // Each eye white draws into its eye's channel, and each iris is clipped by it.
    let whites: Vec<_> = frame.masks.iter().filter(|m| matches!(m.channel, crate::frame::Channel::LeftEye | crate::frame::Channel::RightEye)).collect();
    assert_eq!(whites.len(), 2);
    let irides: Vec<_> = frame.draws.iter().filter(|d| matches!(d.clip, Clip::Eye(_))).map(|d| layout.layers[d.layer].name.as_str()).collect();
    assert_eq!(irides, ["irides-L", "irides-R"]);
    // Her mouths are layers of their own, not painted: no block of the atlas is ever painted anew.
    assert!(frame.atlas_patch.is_none());
    assert!(core.set("jaw", 0.8) && core.set("mouthRound", 0.7));
    assert!(core.step(0.25).atlas_patch.is_none());
}

#[test]
fn what_a_frame_does_not_carry_is_what_docs_engine_support_json_lists() {
    let support: serde_json::Value = serde_json::from_str(include_str!("../../../docs/engine-support.json")).unwrap();
    let parts = support["unsupported"].as_array().unwrap();
    let names: Vec<&str> = parts.iter().map(|p| p["name"].as_str().unwrap()).collect();
    assert_eq!(names, crate::frame::UNSUPPORTED);
    let numbers: Vec<&str> = parts.iter().flat_map(|p| p["numbers"].as_array().unwrap()).map(|n| n.as_str().unwrap()).collect();
    assert_eq!(numbers, crate::frame::UNSUPPORTED_NUMBERS);
    let switches: Vec<&str> = parts.iter().flat_map(|p| p["switches"].as_array().unwrap()).map(|n| n.as_str().unwrap()).collect();
    assert_eq!(switches, crate::frame::UNSUPPORTED_SWITCHES);
    let mut core = test_figure();
    assert!(switches.iter().all(|s| !core.set_switch(s, false)));
    // Every switch of `docs/driver.json` is read.
    let driver: serde_json::Value = serde_json::from_str(include_str!("../../../docs/driver.json")).unwrap();
    for name in driver["switches"].as_array().unwrap().iter().map(|s| s["name"].as_str().unwrap()) {
        assert_eq!(core.set_switch(name, true), !switches.contains(&name), "{name}");
    }
    // Each a number it has a key for: set, it moves nothing a frame carries.
    assert!(numbers.iter().all(|n| key_named(n).is_some()));
}

/// A layer of the test figure, by name.
fn layer_named(rig: &crate::package::Rig, name: &str) -> usize {
    rig.playback.layers.iter().position(|l| l.name == name).unwrap_or_else(|| panic!("{name}"))
}

#[test]
fn what_is_seen_behind_her_face_is_drawn_before_it_where_they_share_and_past_it_in_its_place() {
    let (rig, mesh, mut pose) = rig_and_pose();
    let fixed = Fixed::of(&rig, &mesh);
    let lash = layer_named(&rig, "eyelash-L");
    let face = layer_named(&rig, "face");
    let before = pose.layers[lash][0];
    pose.brows_over_hair = 0.0;
    pose.behind = vec![(lash, 1.0)];
    let (masks, draws) = draw_list(&fixed, &rig.playback, &mesh, &pose);
    let at_face = draws.iter().position(|d| d.layer == face && d.kind == DrawKind::Own).unwrap();
    let copy = &draws[at_face - 1];
    assert_eq!((copy.layer, copy.kind, copy.clip, copy.by_face), (lash, DrawKind::Behind, Clip::None, Some(ByFace::On { painted: 1.0 / 16.0 })));
    assert_eq!(copy.opacity, before);
    let own = draws.iter().find(|d| d.layer == lash && d.kind == DrawKind::Own).unwrap();
    assert_eq!((own.opacity, own.clip, own.by_face), (before, Clip::None, Some(ByFace::Past { painted: 1.0 / 16.0 })));
    // What both read, once, though no brow shows through her hair.
    assert_eq!(masks.iter().filter(|m| m.channel == Channel::FaceCoverage).map(|m| (m.layer, m.weight)).collect::<Vec<_>>(), [(face, 1.0)]);
    // Her scalp is drawn again right after her face, clipped by its silhouette, which the mask draws from the face.
    let crown = &draws[at_face + 1];
    assert_eq!((crown.layer, crown.kind), (layer_named(&rig, "back-hair"), DrawKind::Crown));
    assert!(matches!(crown.clip, Clip::Crown { .. }));
    // Her face half gone hides it by as much of itself as shows; not drawn, it hides nothing.
    pose.layers[face][0] = 0.5;
    let (_, draws) = draw_list(&fixed, &rig.playback, &mesh, &pose);
    assert!(draws.iter().any(|d| d.kind == DrawKind::Behind && d.by_face == Some(ByFace::On { painted: 1.0 / 8.0 })));
    // Fainter all over than what hides: more than any pixel's coverage, so that all of it is past her face.
    pose.layers[face][0] = 1.0 / 32.0;
    let (_, draws) = draw_list(&fixed, &rig.playback, &mesh, &pose);
    assert!(draws.iter().any(|d| d.layer == lash && d.by_face == Some(ByFace::Past { painted: 2.0 })));
    for gone in [0.0, 0.0039] {
        pose.layers[face][0] = gone;
        let (_, draws) = draw_list(&fixed, &rig.playback, &mesh, &pose);
        assert!(draws.iter().all(|d| d.kind != DrawKind::Behind && d.by_face.is_none()));
    }
}

#[test]
fn a_layer_too_faint_to_show_is_not_drawn_but_an_eyes_white() {
    // Gone, just under what shows, just at it, and (as the web compares) not a number; an eye's white gone; one without
    // a state of its own.
    let states = [[0.0, 0.0, 0.0, 0.0], [0.0039, 0.0, 0.0, 0.0], [0.004, 0.0, 0.0, 0.0], [f32::NAN, 0.0, 0.0, 0.0], [0.0, 0.0, 2.0, 0.0]];
    let retained = [false, false, false, false, true];
    assert_eq!(crate::frame::drawn(&states, &retained, 6), [false, false, true, true, true, true]);
}

#[test]
fn a_layer_too_faint_to_show_is_left_out_of_the_draws_but_an_eyes_white() {
    let (rig, mesh, mut pose) = rig_and_pose();
    let fixed = Fixed::of(&rig, &mesh);
    let (lash, white, face, back) = (layer_named(&rig, "eyelash-L"), layer_named(&rig, "eyewhite-L"), layer_named(&rig, "face"), layer_named(&rig, "back-hair"));
    let own = |draws: &[crate::frame::Draw], layer: usize| draws.iter().any(|d| d.layer == layer && d.kind == DrawKind::Own);
    let crowned = |masks: &[crate::frame::MaskDraw], draws: &[crate::frame::Draw]| {
        (masks.iter().any(|m| m.channel == Channel::FaceSilhouette), draws.iter().any(|d| d.kind == DrawKind::Crown))
    };
    pose.layers[lash][0] = 0.0039;
    pose.layers[white][0] = 0.0;
    let (masks, draws) = draw_list(&fixed, &rig.playback, &mesh, &pose);
    assert!(!own(&draws, lash) && own(&draws, white));
    assert_eq!(crowned(&masks, &draws), (true, true));
    pose.layers[lash][0] = 0.004;
    assert!(own(&draw_list(&fixed, &rig.playback, &mesh, &pose).1, lash));
    // Her scalp is not drawn again over a face not drawn, nor when it is itself too faint.
    pose.layers[face][0] = 0.0;
    let (masks, draws) = draw_list(&fixed, &rig.playback, &mesh, &pose);
    assert!(!own(&draws, face));
    assert_eq!(crowned(&masks, &draws), (false, false));
    pose.layers[face][0] = 1.0;
    pose.layers[back][0] = 0.0039;
    let (masks, draws) = draw_list(&fixed, &rig.playback, &mesh, &pose);
    assert_eq!(crowned(&masks, &draws), (false, false));
}

#[test]
fn her_brows_show_through_her_hair_after_the_last_front_hair_by_her_faces_coverage() {
    let (rig, mesh, mut pose) = rig_and_pose();
    let fixed = Fixed::of(&rig, &mesh);
    let (masks, draws) = draw_list(&fixed, &rig.playback, &mesh, &pose);
    assert!(draws.iter().all(|d| d.kind != DrawKind::BrowOverHair) && masks.iter().all(|m| m.channel != Channel::FaceCoverage));
    pose.brows_over_hair = 0.5;
    let brow = layer_named(&rig, "eyebrow-L");
    let (masks, draws) = draw_list(&fixed, &rig.playback, &mesh, &pose);
    let hair = draws.iter().position(|d| d.layer == layer_named(&rig, "front-hair") && d.kind == DrawKind::Own).unwrap();
    let over: Vec<_> = draws[hair + 1..].iter().filter(|d| d.kind == DrawKind::BrowOverHair).collect();
    assert_eq!(over.len(), 2);
    assert_eq!((over[0].layer, over[0].clip), (brow, Clip::FaceCoverage));
    assert!((over[0].opacity - pose.layers[brow][0] * 0.5).abs() < 1e-6);
    let coverage: Vec<_> = masks.iter().filter(|m| m.channel == Channel::FaceCoverage).collect();
    assert_eq!(coverage.len(), 1);
    assert_eq!((coverage[0].layer, coverage[0].weight), (layer_named(&rig, "face"), 1.0));
}

#[test]
fn each_eye_white_masks_its_own_eye_and_tints_carry_to_the_draws() {
    let (rig, mesh, mut pose) = rig_and_pose();
    let fixed = Fixed::of(&rig, &mesh);
    let iris = layer_named(&rig, "irides-R");
    pose.tints[iris] = [0.5, 0.25, 1.0, 1.0];
    let (masks, draws) = draw_list(&fixed, &rig.playback, &mesh, &pose);
    let named = |c: Channel| masks.iter().filter(|m| m.channel == c).map(|m| rig.playback.layers[m.layer].name.as_str()).collect::<Vec<_>>();
    assert_eq!(named(Channel::LeftEye), ["eyewhite-L"]);
    assert_eq!(named(Channel::RightEye), ["eyewhite-R"]);
    let drawn = draws.iter().find(|d| d.layer == iris).unwrap();
    assert_eq!(drawn.clip, Clip::Eye(crate::package::Side::Right));
    assert_eq!(drawn.tint, [0.5, 0.25, 1.0]);
}

#[test]
fn a_long_step_is_the_substeps_it_is_split_into() {
    let (mut once, mut twice) = (test_figure(), test_figure());
    for core in [&mut once, &mut twice] {
        assert!(core.set("headYaw", 0.8) && core.set("jaw", 0.5));
    }
    // 0.1 s is two substeps of 0.05.
    let a = once.step(0.1);
    twice.step(0.05);
    let b = twice.step(0.05);
    assert_eq!(a.time, b.time);
    let worst = a.positions.iter().zip(&b.positions).map(|(p, q)| (p[0] - q[0]).abs().max((p[1] - q[1]).abs())).fold(0.0, f32::max);
    assert!(worst < 1e-4, "{worst}");
    // More than a quarter second is let go, not caught up: ten seconds move her as a quarter second does (with
    // nothing that runs on the clock itself, her breath and the breeze).
    let (mut late, mut quarter) = (test_figure(), test_figure());
    for core in [&mut late, &mut quarter] {
        assert!(core.set("headYaw", 0.8) && core.set_switch("breathing", false) && core.set_switch("hairWind", false));
    }
    let (a, b) = (late.step(10.0), quarter.step(0.25));
    assert!((a.time - 10.0).abs() < 1e-9);
    let worst = a.positions.iter().zip(&b.positions).map(|(p, q)| (p[0] - q[0]).abs().max((p[1] - q[1]).abs())).fold(0.0, f32::max);
    assert!(worst < 1e-3, "{worst}");
}

#[test]
fn a_bust_may_fade_at_its_lower_edge() {
    let core = test_figure();
    assert_eq!(core.layout().bottom_fade, Some(crate::frame::BUST_FADE));
}

#[test]
fn what_is_set_is_composed_her_head_turning_with_her_torso_within_her_envelope() {
    use crate::driver::{Driver, Key};
    use crate::envelope::Profile;
    let open = Profile::derive(["face"], None, false, false, true);
    let mut set = Driver::default();
    set[Key::torsoTurn] = 0.4;
    set[Key::angleX] = 0.1;
    // Her head takes the share of her torso's turn it rides with.
    let compose = |set: &Driver, rides: f64, envelope: &Profile| {
        let mut working = set.clone();
        crate::driving::compose(&mut working, rides, envelope);
        working
    };
    let composed = compose(&set, 0.5, &open);
    assert!((composed[Key::angleX] - 0.3).abs() < 1e-6, "{}", composed[Key::angleX]);
    assert_eq!(compose(&set, 0.0, &open)[Key::angleX], 0.1);
    // A high collar keeps her nod within it, as projecting into her envelope does.
    let collar = Profile::derive(["face", "collar-front"], None, false, false, true);
    set[Key::angleY] = 1.0;
    let mut projected = set.clone();
    collar.project(&mut projected);
    let composed = compose(&set, 0.0, &collar);
    assert!(composed[Key::angleY] < 1.0);
    assert_eq!(composed, projected);
}

#[test]
fn a_blink_shuts_her_eyes_at_once_where_a_lid_set_eases() {
    let (mut blinked, mut lidded, mut open) = (test_figure(), test_figure(), test_figure());
    for core in [&mut blinked, &mut lidded, &mut open] {
        core.step(1.0 / 60.0);
    }
    blinked.set_blink(0.0, 0.0);
    assert!(lidded.set("lidL", 0.0) && lidded.set("lidR", 0.0));
    let (b, l, o) = (blinked.step(1.0 / 60.0), lidded.step(1.0 / 60.0), open.step(1.0 / 60.0));
    let closed = blinked.layout().layers.iter().position(|l| l.name == "eye-close-L").unwrap();
    // How much of her left closed eye shows.
    let shut = |f: &Frame| {
        let i = closed;
        f.draws.iter().find(|d| d.layer == i && d.kind == DrawKind::Own).map_or(0.0, |d| d.opacity)
    };
    // Blinked, her closed eye shows wholly in the first frame; a lid set is a frame's easing of the way there.
    assert!(shut(&b) > 0.99, "{}", shut(&b));
    assert!(shut(&l) < 0.5, "{}", shut(&l));
    assert_eq!(shut(&o), 0.0);
    // Let go, she opens again, and the lid set is untouched by it.
    blinked.set_blink(1.0, 1.0);
    assert_eq!(shut(&blinked.step(1.0 / 60.0)), 0.0);
    assert_eq!(blinked.get("lidL"), Some(1.0));
}

#[test]
fn a_crying_or_silly_face_is_carried_in_the_frame() {
    // Her crying mouth and her silly face's hold on her mouth are the driving's, and so the frame's.
    let mut core = test_figure();
    assert!(core.step(1.0 / 60.0).missing.is_empty());
    assert!(core.set("eyeCry", 0.5) && core.set("silly", 0.5));
    for _ in 0..30 {
        assert!(core.step(1.0 / 60.0).missing.is_empty());
    }
    // Crying, her mouth opens though nothing set it.
    assert!(core.current("jaw").unwrap() > 0.05, "{:?}", core.current("jaw"));
}

#[test]
fn with_physics_off_her_hair_holds_as_she_is_posed() {
    // Her back hair as locks that swing on strands (docs/format.md §5.3.4), which the test figure's does not.
    let mut m: serde_json::Value = serde_json::from_slice(&std::fs::read(format!("{TEST_FIGURE}manifest.json")).unwrap()).unwrap();
    let hair = m["anime25dPlayback"]["layers"].as_array_mut().unwrap().iter_mut().find(|l| l["name"] == "back-hair").unwrap();
    hair["phys"] = serde_json::json!("hair");
    hair["strands"] = serde_json::json!([{"x": 70, "rootY": 60, "tipY": 290}, {"x": 110, "rootY": 40, "tipY": 290}, {"x": 190, "rootY": 40, "tipY": 290}, {"x": 230, "rootY": 60, "tipY": 290}]);
    let atlas = std::fs::read(format!("{TEST_FIGURE}atlas.png")).unwrap();
    let read = || FigureCore::read(&serde_json::to_vec(&m).unwrap(), &atlas).unwrap();
    let (mut on, mut off, mut still) = (read(), read(), read());
    assert!(off.set_switch("physics", false) && still.set_switch("physics", false));
    let hair = on.layout().layers.iter().position(|l| l.name == "back-hair").unwrap();
    let tips: Vec<usize> = on.layout().layers[hair].vertices.clone().unwrap().collect();
    let gap = |a: &Frame, b: &Frame| {
        tips.iter().map(|&v| (a.positions[v][0] - b.positions[v][0]).abs().max((a.positions[v][1] - b.positions[v][1]).abs())).fold(0.0f32, f32::max)
    };
    // Her head turned a quarter second and back: with physics on, her locks swing on after it; off, they hold as her
    // head is, and once it is back they stand where they stand on one who never turned.
    let (mut swung, mut held) = (0.0f32, 0.0f32);
    for frame in 0..240 {
        for core in [&mut on, &mut off] {
            assert!(core.set("headYaw", if frame < 15 { 0.8 } else { 0.0 }));
        }
        let (a, b, c) = (on.step(1.0 / 60.0), off.step(1.0 / 60.0), still.step(1.0 / 60.0));
        assert!(b.missing.is_empty(), "{:?}", b.missing);
        if frame >= 120 {
            swung = swung.max(gap(&a, &b));
            held = held.max(gap(&b, &c));
        }
    }
    assert!(swung > 1.0, "her locks hold alike with physics on and off: {swung} px apart at most");
    assert!(held < 1e-4, "with physics off her locks swing on: {held} px from where they hold");
}

#[test]
fn a_glint_is_drawn_right_after_its_pieces_own_draw_as_the_renderer_draws_it() {
    let (rig, mesh, mut pose) = rig_and_pose();
    let fixed = Fixed::of(&rig, &mesh);
    let hair = layer_named(&rig, "front-hair");
    let nose = layer_named(&rig, "nose");
    // Rolled, so its corners are carried as her vertices are.
    pose.bend = [150.0, 300.0, 0.0, 0.1];
    pose.tints[hair] = [0.5, 1.0, 0.25, 1.0];
    pose.layers[nose][0] = 0.0;
    let corners = [[100.0, 50.0], [110.0, 50.0], [100.0, 60.0], [110.0, 60.0]];
    let glint = |layer: usize, strength: f32| crate::glint::Draw { layer, corners, strength, tint: [1.0, 0.9, 0.8] };
    // Its piece's, one too faint to show, and one on a layer not drawn.
    pose.glints = vec![glint(hair, 0.5), glint(hair, 0.001), glint(nose, 1.0)];
    let (_, draws) = draw_list(&fixed, &rig.playback, &mesh, &pose);
    let glints = glints_of(&pose, &draws);
    assert_eq!(glints.len(), 1, "{glints:?}");
    let g = &glints[0];
    let own = draws.iter().position(|d| d.layer == hair && d.kind == DrawKind::Own).unwrap();
    assert_eq!((g.layer, g.after), (hair, own));
    assert!((g.opacity - 0.5 * draws[own].opacity).abs() < 1e-6);
    assert_eq!(g.tint, [0.5, 0.9, 0.2]);
    assert_eq!(g.corners, corners.map(|c| body_point(&pose, c)));
    assert_ne!(g.corners, corners);
    // Where something follows its piece there, the renderer draws none; a follow with nothing to draw takes none.
    pose.follow = vec![crate::arm3d::arms::Follow { host: hair, layers: Vec::new() }];
    assert_eq!(glints_of(&pose, &draws), glints);
    let tex =
        crate::arm3d::picture::Tex { id: 1, pixels: std::sync::Arc::new(vec![0; 4]), width: 1, height: 1, mip: false, repeat_u: false, premultiplied: true };
    pose.follow[0].layers.push((nose, tex));
    assert!(glints_of(&pose, &draws).is_empty());
    // The star it draws is the renderer's.
    let core = test_figure();
    let layout = core.layout();
    assert_eq!(layout.star_size as usize, crate::glint::STAR_SIZE);
    assert_eq!(layout.star, crate::glint::star_pixels(crate::glint::STAR_SIZE));
    assert_eq!(layout.star.len(), (layout.star_size * layout.star_size * 4) as usize);
}

#[test]
fn a_glint_stays_square_on_a_piece_her_heads_key_squeezes() {
    // `accessoryGlint.ts` draws the star in its piece's own frame, carried by its `layerTransform` alone: held rigid,
    // its host's turn there and no stretch. Her head's key bends the piece's vertices in that frame, not the star.
    let mut lone: serde_json::Value = serde_json::from_str(include_str!("../../fixtures/frame-oracle-lone-keyed.json")).unwrap();
    // Narrower and sheared all over: what is drawn at the sides of its box rests 8 px further out, and up or down.
    let x = [-1, 0, 1].map(|k| k as f64 * 8.0);
    let back: Vec<f64> = (0..3).flat_map(|_| (0..3).flat_map(|c| [x[c], x[c]])).collect();
    let key = serde_json::json!({ "box": [4, 2, 36, 34], "grid": 3, "back": back });
    lone["turnKeyforms"]["headwear"] = serde_json::json!({ "plus": key, "minus": key });
    let (manifest, atlas) = held_alone_package(&lone);
    let mut rig = crate::Rig::read(&manifest, &atlas).unwrap();
    let piece = layer_named(&rig, "lone-hair");
    let l = &rig.playback.layers[piece];
    let spot = crate::glint::Spot { x: l.x as f64 + l.w as f64 / 2.0, y: l.y as f64 + l.h as f64 / 2.0, radius: 2.0, color: [1.0; 3], score: 10.0 };
    rig.playback.glints = vec![(piece, vec![spot])];
    let mut core = crate::FigurePlayer::with_driving(rig, crate::BasicDriving::seeded(1)).unwrap();
    assert!(core.set("headYaw", 1.0) && core.set("headRoll", 0.5));
    let (mut seen, mut squeezed, mut turned) = (0, false, 0f64);
    for _ in 0..60 {
        let pose = core.tick(1.0 / 60.0);
        let Some(star) = pose.glints.iter().find(|g| g.layer == piece) else { continue };
        let [a, b, c, _] = star.corners.map(|p| p.map(f64::from));
        let (across, down) = ([b[0] - a[0], b[1] - a[1]], [c[0] - a[0], c[1] - a[1]]);
        let (w, h) = (across[0].hypot(across[1]), down[0].hypot(down[1]));
        assert!(w > 1.0 && (w - h).abs() < 1e-3 * w && (across[0] * down[0] + across[1] * down[1]).abs() < 1e-3 * w * w, "{:?}", star.corners);
        seen += 1;
        turned = turned.max((across[1] / w).abs());
        // Its own mesh there is not square.
        let at = core.mesh().ranges[piece].clone().unwrap();
        let (rest, now) = (&core.mesh().rest[at.clone()], &core.positions()[at]);
        let (first, last) = (0, rest.iter().position(|p| p[1] > rest[0][1]).unwrap() - 1);
        let wide = |p: &[[f32; 2]]| (p[last][0] - p[first][0]).hypot(p[last][1] - p[first][1]);
        squeezed |= wide(now) < 0.9 * wide(rest);
    }
    // And it is turned with her head.
    assert!(seen > 10 && squeezed && turned > 0.05, "{seen} {squeezed} {turned}");
}

#[test]
fn jewellery_is_placed_vertex_by_vertex_where_the_reference_player_couples_it() {
    // `resolveAnime25DLayerDeformationPolicy`'s `coupled`: her head's shell, or hair's sway. A fade is not among them.
    let lone: serde_json::Value = serde_json::from_str(include_str!("../../fixtures/frame-oracle-lone-keyed.json")).unwrap();
    let (manifest, atlas) = held_alone_package(&lone);
    let mut rig = crate::Rig::read(&manifest, &atlas).unwrap();
    let (hair, neck) = (layer_named(&rig, "lone-hair"), layer_named(&rig, "lone-neck"));
    let coupled = |rig: &crate::Rig, i: usize| crate::attach::coupled(&rig.playback, &rig.playback.layers[i]);
    assert!(!coupled(&rig, hair) && !coupled(&rig, neck), "of a kind held rigid");
    for i in [hair, neck] {
        rig.playback.layers[i].fade = Some("accentSparkle".into());
    }
    assert!(coupled(&rig, hair) && !coupled(&rig, neck), "a head's on its shell, a neck's on none");
    rig.playback.shell_profile.enabled = false;
    assert!(!coupled(&rig, hair), "her shell off");
    rig.playback.shell_profile.enabled = true;
    rig.playback.shell_profile.blend = 0.0;
    assert!(!coupled(&rig, hair), "her shell blended out");
    rig.playback.layers[neck].phys = Some("hair".into());
    assert!(coupled(&rig, neck), "swaying as hair");
}

/// How far, at least, the TypeScript player's locks stand off where her head alone would carry them (her physics off) as
/// they swing, in canvas pixels: 29 as recorded.
const SWING: f32 = 10.0;

#[test]
fn locks_of_hair_swing_and_settle_as_the_typescript_player_swings_them() {
    // rust/fixtures/hair-motion-oracle.json (rust/scripts/hair-motion-oracle.ts): the locks of hair-oracle.json, each
    // shell's on a playback of its own, her head turned, nodded and rolled and her body leaning, then held while her
    // hair settles. Her stage is given what the TypeScript stage drew from each frame (`carried`, and `followed` for her
    // posture), so only her stage is held to it: each lock's vertices as placed, at each sampled frame, to the bit.
    locks_of_hair_swing_as(include_str!("../../fixtures/hair-motion-oracle.json"), 2, false, 0.0);
}

/// The same with a breeze in her hair (`hairWind`) and her breath off (`torsoBreath`, `breathing`): the two are switches
/// of their own (rust/fixtures/hair-wind-oracle.json, `hair-motion-oracle.ts wind`).
#[test]
fn a_breeze_stirs_her_hair_without_her_breath_as_the_typescript_player_does() {
    locks_of_hair_swing_as(include_str!("../../fixtures/hair-wind-oracle.json"), 2, true, 0.0);
}

/// The breeze to come round whole in a loop a recording asks for (`set_loop`; rust/fixtures/hair-loop-oracle.json,
/// `hair-motion-oracle.ts loop`).
#[test]
fn a_breeze_in_a_loop_stirs_her_hair_as_the_typescript_player_does() {
    let oracle = include_str!("../../fixtures/hair-loop-oracle.json");
    assert_eq!(serde_json::from_str::<serde_json::Value>(oracle).unwrap()["loop"], 3.4);
    locks_of_hair_swing_as(oracle, 1, true, 0.0);
}

/// The back hair of a standing figure, drawn in finer cells than it swings by where its turn and nod are keyed, and in
/// those it swings by where they are computed (rust/fixtures/hair-standing-oracle.json, `hair-motion-oracle.ts standing`).
#[test]
fn a_standing_figures_back_hair_is_drawn_between_the_cells_it_swings_by_as_the_typescript_player_draws_it() {
    let oracle = include_str!("../../fixtures/hair-standing-oracle.json");
    let runs = serde_json::from_str::<serde_json::Value>(oracle).unwrap()["runs"].clone();
    let atlas = std::fs::read(format!("{TEST_FIGURE}atlas.png")).unwrap();
    let swing_cells = |playback: &serde_json::Value| {
        let manifest = serde_json::json!({"schemaVersion": 1, "parts": [], "anime25dPlayback": playback});
        crate::Mesh::build(&crate::Rig::read(&serde_json::to_vec(&manifest).unwrap(), &atlas).unwrap().playback).unwrap().swing_cells
    };
    assert_eq!([0, 1].map(|run| swing_cells(&runs[run]["playback"])), [[3], [1]]);
    // Keyed across alone, the computed head still nods it.
    let mut across = runs[0]["playback"].clone();
    across["turnKeyforms"]["back-hair"].as_object_mut().unwrap().remove("up");
    assert_eq!(swing_cells(&across), [1]);
    // As the web cuts them (hairBetween.test.ts): hair down to the floor no finer than its vertices allow.
    let cells = |cols, rows, size| crate::mesh::back_hair_cells(cols, rows, size, 134.375 / 20.0);
    assert_eq!([cells(5, 5, [736.0, 636.0]), cells(10, 28, [1400.0, 3800.0]), cells(446, 446, [6e4, 6e4]), cells(2, 5, [7.0, 636.0])], [7, 3, 1, 3]);
    // (Her bones carry her in single, where the web carries her in double: a last place off, all over her.)
    locks_of_hair_swing_as(oracle, 2, false, PLACE);
}

/// Back hair the package says is tied in tails (`tails`), beside some that is as long and says nothing: as above; at 20
/// frames a second, swinging further than by default; standing, in the finer cells (her bones a last place off, as above);
/// and without her physics, where it stays with her head (rust/fixtures/hair-tails-oracle.json, `hair-motion-oracle.ts
/// tails`).
#[test]
fn hair_tied_in_tails_trails_a_turn_as_the_typescript_player_has_it() {
    let oracle: serde_json::Value = serde_json::from_str(include_str!("../../fixtures/hair-tails-oracle.json")).unwrap();
    let runs = oracle["runs"].as_array().unwrap();
    assert_eq!(runs.len(), 4);
    for (run, (physics, place)) in runs.iter().zip([(true, 0.0), (true, 0.0), (true, PLACE), (false, 0.0)]) {
        let swung = locks_swing_as(run, run, false, physics, place);
        assert!(if physics { swung > SWING } else { swung == 0.0 }, "{swung}");
    }
}

fn locks_of_hair_swing_as(oracle: &str, count: usize, wind: bool, place: f32) {
    let oracle: serde_json::Value = serde_json::from_str(oracle).unwrap();
    let runs = oracle["runs"].as_array().unwrap();
    assert_eq!(runs.len(), count);
    let swung = runs.iter().map(|run| locks_swing_as(run, &oracle, wind, true, place)).fold(0.0, f32::max);
    // Held to something: her locks swing well off where her head alone carries them.
    assert!(swung > SWING, "{swung}");
}

/// Steps a run as recorded at `played`'s `dt` and `switches`, each lock held to within `place`: how far, at most, one
/// stands off where her head alone carries it.
fn locks_swing_as(run: &serde_json::Value, played: &serde_json::Value, wind: bool, physics: bool, place: f32) -> f32 {
    // Recorded as she is stepped here: nothing of her own moving her but her physics and the breeze, if `physics` and `wind`.
    let switches = serde_json::json!({"breathing": false, "torsoBreath": false, "hairWind": wind, "physics": physics, "talking": false,
        "singing": false, "thinking": false, "idleSway": false, "autoBlink": false, "followPointer": false});
    assert_eq!(played["switches"], switches);
    let dt = played["dt"].as_f64().unwrap();
    let atlas = std::fs::read(format!("{TEST_FIGURE}atlas.png")).unwrap();
    let driver = |numbers: &serde_json::Value| {
        let mut d = crate::Driver::default();
        for (name, value) in numbers.as_object().unwrap() {
            d[key_named(name).unwrap_or_else(|| panic!("{name}"))] = value.as_f64().unwrap();
        }
        d
    };
    let mut swung = 0.0f32;
    let parts: Vec<serde_json::Value> = [("eye-left", "open"), ("eye-right", "open"), ("eye-left", "closed"), ("eye-right", "closed")]
        .into_iter()
        .chain(["closed", "open", "wide", "round", "narrow"].map(|v| ("mouth", v)))
        .map(|(slot, variant)| serde_json::json!({"id": format!("a25d-{slot}-{variant}"), "slot": slot, "variant": variant}))
        .collect();
    let manifest = serde_json::json!({"schemaVersion": 1, "parts": parts, "anime25dPlayback": run["playback"].clone()});
    let rig = crate::Rig::read(&serde_json::to_vec(&manifest).unwrap(), &atlas).unwrap();
    let mesh = crate::Mesh::build(&rig.playback).unwrap();
    let mut stage = crate::Stage::new(&rig.playback, &mesh, Some(&rig.atlas));
    // The same, her physics off: where her locks are carried with her head, not swung.
    let mut still = crate::Stage::new(&rig.playback, &mesh, Some(&rig.atlas));
    let mut locks: Vec<&str> = rig.playback.layers.iter().filter(|l| l.role.ends_with("hair")).map(|l| l.name.as_str()).collect();
    locks.sort_unstable();
    let samples = run["samples"].as_array().unwrap();
    let mut next = 0;
    let mut t = 0.0;
    for (index, drawn) in run["drivers"].as_array().unwrap().iter().enumerate() {
        t += dt;
        let (carried, followed) = (driver(&drawn["carried"]), driver(&drawn["followed"]));
        let mut frame = crate::StageFrame::new(t, dt, &carried);
        frame.followed = &followed;
        frame.target = &followed;
        (frame.idle, frame.breathing, frame.breath, frame.physics) = (wind, false, false, physics);
        frame.loop_seconds = played["loop"].as_f64().unwrap_or(0.0);
        stage.step(&rig.playback, &mesh, &frame);
        frame.physics = false;
        still.step(&rig.playback, &mesh, &frame);
        let Some(sample) = samples.get(next).filter(|s| s["frame"].as_u64() == Some(index as u64)) else { continue };
        next += 1;
        let mut sampled: Vec<&str> = sample["layers"].as_array().unwrap().iter().map(|l| l["name"].as_str().unwrap()).collect();
        sampled.sort_unstable();
        assert_eq!(sampled, locks, "frame {index}: every lock of hers sampled");
        for lock in sample["layers"].as_array().unwrap() {
            let name = lock["name"].as_str().unwrap();
            let at = rig.playback.layers.iter().position(|l| l.name == name).unwrap();
            let range = mesh.ranges[at].clone().unwrap();
            let placed: Vec<f32> = lock["placed"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap() as f32).collect();
            assert_eq!(placed.len(), 2 * range.len(), "{name}");
            swung = still.positions()[range.clone()].iter().flatten().zip(&placed).fold(swung, |m, (c, p)| m.max((c - p).abs()));
            let off = stage.positions()[range].iter().flatten().zip(&placed).map(|(a, b)| if a.to_bits() == b.to_bits() { 0.0 } else { (a - b).abs().max(f32::MIN_POSITIVE) });
            let off = off.fold(0.0f32, |m, d| if d.is_nan() { f32::INFINITY } else { m.max(d) });
            assert!(off <= place, "frame {index} {name}: {off} px");
        }
    }
    assert_eq!(next, samples.len(), "every sample reached");
    swung
}

/// `step_pose` is `step`'s pose: a host drawing it with `positions` (rust/examples/render.rs) draws her where a host
/// drawing `step`'s frame does, frame by frame, the driver set as it goes.
#[test]
fn a_pose_stepped_for_the_renderer_is_the_frame_stepped_for_a_host() {
    let (mut framed, mut posed) = (test_figure(), test_figure());
    for core in [&mut framed, &mut posed] {
        assert!(core.set("torsoTurn", 0.8) && core.set("bodyPitch", 0.6) && core.set("headYaw", 0.5));
    }
    for i in 0..30 {
        if i == 15 {
            for core in [&mut framed, &mut posed] {
                core.set("torsoTurn", -0.4);
            }
        }
        let frame = framed.step(1.0 / 60.0);
        let pose = posed.step_pose(1.0 / 60.0);
        let placed: Vec<[f32; 2]> = posed.positions().iter().map(|&p| body_point(&pose, p)).collect();
        assert_eq!(placed, frame.positions, "frame {i}");
    }
    // Followed there at its rates, not set at once.
    assert!(posed.current("torsoTurn").unwrap() > -0.4);
}
