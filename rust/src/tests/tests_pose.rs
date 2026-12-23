//! Her poses (`pose.ts`, `poseFrame.ts`) held to the TypeScript player's (rust/fixtures/pose-oracle.json, from
//! rust/scripts/pose-oracle.ts): their JSON, what is between two, whose they are, what is taken of a frame and what is
//! drawn again.

use serde_json::Value;

use crate::driving::BasicDriving;
use crate::package::Rig;
use crate::player::{FigurePlayer, Prepared};
use crate::pose::{Data, FigurePose, PoseError};
use crate::render::{ATLAS_FORMAT, Renderer};
use crate::stage::{Pose, PoseFrame};
use crate::tests::gpu;
use crate::tests_swap::Spinning;

fn oracle() -> &'static Value {
    static ORACLE: std::sync::LazyLock<Value> = std::sync::LazyLock::new(|| serde_json::from_str(include_str!("../../fixtures/pose-oracle.json")).unwrap());
    &ORACLE
}

pub(crate) fn text(v: &Value) -> &str {
    v.as_str().unwrap()
}

fn cases() -> impl Iterator<Item = &'static Value> {
    oracle()["cases"].as_array().unwrap().iter()
}

pub(crate) fn case(name: &str) -> &'static Value {
    cases().find(|c| c["name"] == name).unwrap_or_else(|| panic!("{name}"))
}

/// The case's package: its figure with its `changes` made to it.
pub(crate) fn package(case: &Value) -> (Vec<u8>, Vec<u8>) {
    let dir = format!("{}/../{}", env!("CARGO_MANIFEST_DIR"), text(&case["figure"]));
    let mut manifest: Value = serde_json::from_slice(&std::fs::read(format!("{dir}/manifest.json")).unwrap()).unwrap();
    let playback = &mut manifest["anime25dPlayback"];
    for change in case["changes"].as_array().unwrap() {
        let (key, to) = change[0].as_array().unwrap().split_last().unwrap();
        let at = to.iter().fold(&mut *playback, |at, key| match key.as_u64() {
            Some(i) => &mut at[i as usize],
            None => &mut at[text(key)],
        });
        match (key, change.get(1)) {
            (Value::Number(n), Some(value)) if n.as_i64() == Some(-1) => {
                let layers = at.as_array_mut().unwrap();
                let mut layer = layers.iter().find(|l| l["name"] == value["copy"]).unwrap().clone();
                layer["z"] = layers.len().into();
                for (name, value) in value.as_object().unwrap().iter().filter(|(name, _)| *name != "copy") {
                    layer[name] = value.clone();
                }
                layers.push(layer);
            }
            (Value::Number(n), Some(value)) => at[n.as_u64().unwrap() as usize] = value.clone(),
            (key, Some(value)) => at[text(key)] = value.clone(),
            (key, None) => {
                at.as_object_mut().unwrap().remove(text(key));
            }
        }
    }
    (serde_json::to_vec(&manifest).unwrap(), std::fs::read(format!("{dir}/atlas.png")).unwrap())
}

/// The case's package made ready, to be taken in place of hers.
pub(crate) fn prepared(case: &Value) -> Prepared {
    let (manifest, atlas) = package(case);
    Prepared::read(&manifest, &atlas).unwrap()
}

pub(crate) fn player(case: &Value) -> FigurePlayer<Spinning> {
    let (manifest, atlas) = package(case);
    let mut player = FigurePlayer::with_driving(Rig::read(&manifest, &atlas).unwrap(), Spinning { basic: BasicDriving::new(|| 0.5), level: 0.0 }).unwrap();
    for switch in ["breathing", "torsoBreath", "hairWind", "idleSway", "autoBlink", "followPointer", "talking"] {
        assert!(player.driving_mut().basic.set_switch(switch, false), "{switch}");
    }
    player
}

/// Moves her through one of the case's `stretches`, each frame `seen`.
pub(crate) fn stretch(player: &mut FigurePlayer<Spinning>, stretch: &Value, mut seen: impl FnMut(&FigurePlayer<Spinning>, Pose)) {
    let driving = player.driving_mut();
    for (name, value) in stretch["driver"].as_object().unwrap() {
        let set = match value.as_bool() {
            Some(on) => driving.basic.set_switch(name, on),
            None => driving.basic.set(name, value.as_f64().unwrap() as f32),
        };
        assert!(set, "{name}");
    }
    driving.level = stretch.get("spinner").map_or(0.0, |v| v.as_f64().unwrap() as f32);
    let delta = stretch.get("delta").map_or(1.0 / 60.0, |v| v.as_f64().unwrap());
    for _ in 0..stretch["frames"].as_u64().unwrap() {
        let pose = player.tick(delta);
        seen(player, pose);
    }
}

fn read(json: &str) -> FigurePose {
    FigurePose::from_json(json).unwrap()
}

#[test]
fn a_pose_reads_and_writes_as_the_typescript_player_reads_and_writes_it() {
    for case in oracle()["read"].as_array().unwrap() {
        let given = text(&case["given"]);
        match FigurePose::from_json(given) {
            Ok(pose) => assert_eq!(Some(pose.to_json().as_str()), case.get("text").map(text), "{given}"),
            Err(PoseError::Version(version)) => assert_eq!(Some(version.as_str()), case.get("version").map(text), "{given}"),
            Err(PoseError::Unreadable(_)) => assert!(case.get("unreadable").is_some(), "{given}"),
        }
    }
    assert_eq!(FigurePose::from_json("{\"version\":3}").unwrap_err().to_string(), "This pose is of version 3; this player reads versions 1, 2.");
    for pose in cases().flat_map(|c| c["poses"].as_array().unwrap()) {
        let (ours, theirs) = (read(text(pose)).to_json(), text(pose));
        let at = ours.bytes().zip(theirs.bytes()).position(|(a, b)| a != b);
        assert!(ours == theirs, "written again: {:?} for {:?}", at.map(|at| &ours[at.saturating_sub(40)..at + 40]), at.map(|at| &theirs[at.saturating_sub(40)..at + 40]));
    }
}

/// What the TypeScript player reads of JSON and this port says it cannot (rust/README.md): no player writes any of it.
#[test]
fn json_this_port_does_not_read_is_unreadable() {
    let nested = |deep: usize| format!("{{\"version\":2,\"a\":{}{}}}", "[".repeat(deep - 1), "]".repeat(deep - 1));
    for text in ["{\"version\":2,\"a\":1e400}", "{\"version\":2,\"a\":\"\\ud800\"}", &nested(128)] {
        assert!(matches!(FigurePose::from_json(text), Err(PoseError::Unreadable(_))), "{text}");
    }
    assert!(FigurePose::from_json(&nested(127)).is_ok());
}

#[test]
fn a_pose_of_version_1_reads_as_it_is_now() {
    let v1 = include_str!("../../../src/fixtures/pose-v1.json");
    let pose = read(v1);
    let was: Value = serde_json::from_str(v1).unwrap();
    assert_eq!(was["version"], 1);
    assert_eq!(pose.driver("headYaw"), was["driver"]["angleX"].as_f64());
    assert_eq!(pose.switch("torsoBreath"), was["driver"]["idle"].as_bool());
    assert_eq!((pose.switch("hairWind"), pose.switch("breathing")), (was["driver"]["idle"].as_bool(), Some(true)));
    assert_eq!((pose.driver("angleX"), pose.switch("idle")), (None, None));
    assert_eq!(read(&pose.to_json()), pose);
}

/// A text's length in UTF-16 and its FNV-1a over code points, as the oracle tells one too long to keep.
fn digest(text: &str) -> String {
    let hash = text.chars().fold(0x811C_9DC5u32, |hash, c| (hash ^ c as u32).wrapping_mul(0x0100_0193));
    format!("{}-{hash:x}", text.encode_utf16().count())
}

#[test]
fn between_two_poses_is_what_the_typescript_player_has_between_them() {
    for case in oracle()["blends"].as_array().unwrap() {
        let (a, b) = (read(text(&case["a"])), read(text(&case["b"])));
        let share = case["share"].as_f64().unwrap_or(f64::NAN);
        assert_eq!(FigurePose::blend(&a, &b, share).to_json(), text(&case["out"]), "{share} of the way");
    }
    for case in oracle()["wholeBlends"].as_array().unwrap() {
        let of = &oracle()["cases"][case["case"].as_u64().unwrap() as usize];
        let from = case["from"].as_u64().unwrap() as usize;
        let (a, b) = (read(text(&of["poses"][from])), read(text(&of["poses"][from + 1])));
        assert_eq!(digest(&FigurePose::blend(&a, &b, case["share"].as_f64().unwrap()).to_json()), text(&case["out"]), "{} {case}", of["name"]);
    }
}

#[test]
fn her_poses_are_told_as_the_typescript_player_tells_them() {
    for case in cases() {
        let mut player = player(case);
        assert!(player.get_pose().is_none(), "none before a frame");
        player.tick(1.0 / 60.0);
        assert_eq!(player.get_pose().unwrap().figure(), text(&case["key"]), "{}", case["name"]);
    }
}

/// How far `ours` may be from the TypeScript player's, by what it is: pixels of the canvas, or shares and angles.
const PLACE: f64 = 0.02;
const SHARE: f64 = 2e-3;

/// Each number of `ours` near `theirs`, and everything else the same.
pub(crate) fn near(ours: &Data, theirs: &Data, within: f64, what: &str) {
    match (ours, theirs) {
        (Data::Number(a), Data::Number(b)) => assert!((a - b).abs() <= within || a == b, "{what}: {a} for {b}"),
        (Data::F32(a), Data::F32(b)) => {
            assert_eq!(a.len(), b.len(), "{what}");
            for (i, (a, b)) in a.iter().zip(b).enumerate() {
                assert!(f64::from((a - b).abs()) <= within, "{what} {i}: {a} for {b}");
            }
        }
        (Data::List(a), Data::List(b)) => {
            assert_eq!(a.len(), b.len(), "{what}");
            a.iter().zip(b).enumerate().for_each(|(i, (a, b))| near(a, b, within, &format!("{what} {i}")));
        }
        (Data::Record(a), Data::Record(b)) => {
            assert_eq!(a.keys().collect::<Vec<_>>(), b.keys().collect::<Vec<_>>(), "{what}");
            for (key, a) in a {
                let within = match key.as_str() {
                    "joints" | "foot" | "corners" | "pos" | "sides" | "collar" | "x" | "y" | "size" | "nodes" => PLACE,
                    // (The map back to the drawing: its shifts are pixels.)
                    "toDrawn" => 0.1,
                    _ => within,
                };
                // (Only a drawn arm turns its elbow: `drawn_poses_are_the_typescript_players`.)
                if key != "twist" {
                    near(a, &b[key], within, &format!("{what} {key}"));
                }
            }
        }
        _ => assert_eq!(ours, theirs, "{what}"),
    }
}

/// What is taken of her is what the TypeScript player takes: the same lists of the same lengths, each number near its.
#[test]
fn a_pose_taken_of_her_is_the_typescript_players() {
    // (Poses with a layer part way between two places.)
    let mut moved = 0;
    for case in cases().filter(|c| !c["poses"].as_array().unwrap().is_empty()) {
        let name = text(&case["name"]);
        let mut player = player(case);
        for (k, theirs) in case["poses"].as_array().unwrap().iter().enumerate() {
            stretch(&mut player, &case["stretches"][k], |_, _| {});
            let (ours, theirs) = (player.get_pose().unwrap(), read(text(theirs)));
            let what = format!("{name} {k}");
            for key in ["version", "figure", "time", "driver", "frame", "collar", "mouth", "browOverHair", "sticker", "arms"] {
                near(ours.0.get(key).unwrap(), theirs.0.get(key).unwrap(), SHARE, &format!("{what} {key}"));
            }
            assert_eq!(ours.0.get("order"), theirs.0.get("order"), "{what} order");
            assert_eq!(ours.0.get("switched").is_some(), theirs.0.get("switched").is_some(), "{what} switched");
            if let (Some(a), Some(b)) = (ours.0.get("switched"), theirs.0.get("switched")) {
                near(a, b, SHARE, &format!("{what} switched"));
                moved += usize::from(b.list().is_some_and(|l| l.iter().any(|s| matches!(s, Data::Number(s) if *s > 0.0 && *s < 1.0))));
            }
            for (i, (a, b)) in ours.0.get("layers").unwrap().list().unwrap().iter().zip(theirs.0.get("layers").unwrap().list().unwrap()).enumerate() {
                assert_eq!(*a.get("vertices").unwrap() == Data::Null, *b.get("vertices").unwrap() == Data::Null, "{what} layer {i}");
                for key in ["opacity", "behindFace"] {
                    near(a.get(key).unwrap(), b.get(key).unwrap(), SHARE, &format!("{what} layer {i} {key}"));
                }
            }
            // Theirs drawn here is drawn as ours is.
            let (ours, theirs) = (player.pose_frame(&ours).unwrap(), player.pose_frame(&theirs).expect(&what));
            for (i, range) in player.mesh().ranges.iter().enumerate() {
                let Some(range) = range.clone().filter(|_| ours.pose.layers[i][0] >= 0.004) else { continue };
                for v in range {
                    let ([x, y], [u, w]) = (ours.positions[v], theirs.positions[v]);
                    assert!(f64::from((x - u).abs().max((y - w).abs())) < PLACE, "{what} layer {i} vertex {v}: {x}, {y} for {u}, {w}");
                }
                for (a, b) in ours.pose.tints[i].iter().zip(theirs.pose.tints[i]) {
                    assert!((a - b).abs() < 1e-3, "{what} layer {i}: coloured {a} for {b}");
                }
                assert_eq!(ours.pose.layers[i][1..], theirs.pose.layers[i][1..], "{what} layer {i}");
            }
            assert_eq!(ours.pose.order, theirs.pose.order);
            assert_eq!(ours.pose.switched.len(), theirs.pose.switched.len());
        }
    }
    assert!(moved > 0);
}

/// A `value` changed as the oracle's `change` says.
fn change(value: &mut Data, change: &str) {
    *value = match (change, &*value) {
        ("null", _) => Data::Null,
        ("text", _) => Data::Text("other".into()),
        ("list", _) => Data::List(vec![Data::Number(0.0)]),
        ("endless", _) => Data::Number(f64::INFINITY),
        ("nan", Data::Number(_)) => Data::Number(f64::NAN),
        ("nan", Data::F32(v)) => Data::F32(v.iter().enumerate().map(|(i, v)| if i == 0 { f32::NAN } else { *v }).collect()),
        ("nan", Data::U16(v)) => Data::U16(v.iter().enumerate().map(|(i, v)| if i == 0 { u16::MAX } else { *v }).collect()),
        ("none", Data::F32(_)) => Data::F32(Vec::new()),
        ("none", Data::U16(_)) => Data::U16(Vec::new()),
        ("none", Data::List(_)) => Data::List(Vec::new()),
        ("shorter", Data::F32(v)) => Data::F32(v[..v.len().saturating_sub(1)].to_vec()),
        ("shorter", Data::U16(v)) => Data::U16(v[..v.len().saturating_sub(1)].to_vec()),
        ("shorter", Data::List(v)) => Data::List(v[..v.len().saturating_sub(1)].to_vec()),
        ("longer", Data::F32(v)) => Data::F32(v.iter().copied().chain([0.0]).collect()),
        ("longer", Data::U16(v)) => Data::U16(v.iter().copied().chain([0]).collect()),
        // (Nothing to say twice: a hole, which is not one of them.)
        ("longer", Data::List(v)) => Data::List(v.iter().cloned().chain([v.last().cloned().unwrap_or(Data::Null)]).collect()),
        (change, value) => panic!("{change} of {value:?}"),
    };
}

/// A pose changed at any place of it is drawn, or not, as the TypeScript player draws it or does not.
#[test]
fn a_pose_not_of_her_whole_is_not_drawn() {
    let mut told = 0;
    for case in cases().filter(|c| !c["refusals"].as_array().unwrap().is_empty()) {
        let mut player = player(case);
        player.tick(1.0 / 60.0);
        let whole = read(text(case["poses"].as_array().unwrap().last().unwrap()));
        assert!(player.pose_frame(&whole).is_some(), "{}", case["name"]);
        for refusal in case["refusals"].as_array().unwrap() {
            let mut pose = whole.clone();
            let (key, to) = refusal["path"].as_array().unwrap().split_last().unwrap();
            let at = to.iter().fold(&mut pose.0, |at, key| match (at, key) {
                (Data::Record(fields), Value::String(key)) => fields.get_mut(key).unwrap(),
                (Data::List(list), Value::Number(i)) => &mut list[i.as_u64().unwrap() as usize],
                (at, key) => panic!("{key} of {at:?}"),
            });
            let how = text(&refusal["change"]);
            match (at, key) {
                (Data::Record(fields), Value::String(key)) if how == "missing" => {
                    fields.remove(key);
                }
                (Data::List(list), Value::Number(i)) if how == "missing" => {
                    list.remove(i.as_u64().unwrap() as usize);
                }
                (Data::Record(fields), Value::String(key)) => change(fields.get_mut(key).unwrap(), how),
                (Data::List(list), Value::Number(i)) => change(&mut list[i.as_u64().unwrap() as usize], how),
                (at, key) => panic!("{key} of {at:?}"),
            }
            assert_eq!(player.pose_frame(&pose).is_some(), refusal["fits"].as_bool().unwrap(), "{}: {refusal}", case["name"]);
            told += 1;
        }
    }
    assert!(told > 500, "{told}");
}

/// A frame drawn into a `w` × `h` target, read back.
pub(crate) fn read_back(device: &wgpu::Device, queue: &wgpu::Queue, target: &wgpu::Texture, (w, h): (u32, u32)) -> Vec<u8> {
    let row = (w * 4).div_ceil(256) * 256;
    let buffer = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: (row * h) as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        target.as_image_copy(),
        wgpu::TexelCopyBufferInfo { buffer: &buffer, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: Some(h) } },
        wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
    );
    queue.submit([encoder.finish()]);
    buffer.slice(..).map_async(wgpu::MapMode::Read, |r| r.unwrap());
    device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    let data = buffer.slice(..).get_mapped_range().unwrap();
    (0..h as usize).flat_map(|y| data[y * row as usize..][..w as usize * 4].to_vec()).collect()
}

/// What draws a frame: where every vertex is and every number her drawing reads, but for what a pose leaves out (a
/// glint).
fn same_frame(PoseFrame { pose: drawn, positions }: &PoseFrame, shown: &PoseFrame, count: usize, what: &str) {
    assert!(*positions == shown.positions, "{what}: her vertices");
    let order = |pose: &Pose| pose.order.clone().unwrap_or_else(|| (0..count).collect());
    let a = Pose { glints: Vec::new(), order: None, behind: Vec::new(), ..drawn.clone() };
    let b = Pose { order: None, behind: Vec::new(), ..shown.pose.clone() };
    assert_eq!(order(drawn), order(&shown.pose), "{what}");
    let behind = |pose: &Pose| {
        let mut behind = pose.behind.clone();
        behind.sort_by_key(|(layer, _)| *layer);
        behind
    };
    assert_eq!(behind(drawn), behind(&shown.pose), "{what}");
    assert_eq!((a.bend, a.lift, a.pitch, &a.layers, &a.tints), (b.bend, b.lift, b.pitch, &b.layers, &b.tints), "{what}");
    assert_eq!((a.sticker, a.cry, a.time, a.brows_over_hair), (b.sticker, b.cry, b.time, b.brows_over_hair), "{what}");
    assert_eq!(a.mouth.as_ref().map(|m| &m.pixels), b.mouth.as_ref().map(|m| &m.pixels), "{what}: her mouth");
    assert_eq!((a.arms.len(), a.follow), (b.arms.len(), b.follow), "{what}");
    for (a, b) in a.arms.iter().zip(&b.arms) {
        assert_eq!((a.twist, a.leaving, a.side, &a.front), (b.twist, b.leaving, b.side, &b.front), "{what}: her arm");
        let (a_frame, b_frame) = (&a.frame, &b.frame);
        assert_eq!((&a_frame.pose, &a_frame.foot, a_frame.sides, &a_frame.rest), (&b_frame.pose, &b_frame.foot, b_frame.sides, &b_frame.rest), "{what}: her arm");
        let numbers = |f: &crate::arm3d::side::Frame| [f.presence, f.hand_rest, f.hanging, f.rest_near, f.unlined, f.switching];
        assert_eq!(numbers(a_frame), numbers(b_frame), "{what}: her arm");
        let held = |f: &crate::arm3d::side::Frame| f.held.as_ref().map(|h| (h.pos.clone(), h.uv.clone(), h.idx.clone(), h.near, h.exact, h.to_drawn));
        assert!(held(a_frame) == held(b_frame), "{what}: her drawn hand");
        let also = |f: &crate::arm3d::side::Frame| f.also.as_ref().map(|also| also.each_ref().map(|(bound, much)| (bound.gesture.clone(), *much)));
        assert_eq!(also(a_frame), also(b_frame), "{what}: her arm's other pictures");
        assert!(a.cloths.len() == b.cloths.len() && a.cloths.iter().zip(&b.cloths).all(|(a, b)| (&a.xy, &a.under, &a.front) == (&b.xy, &b.under, &b.front)), "{what}: her cloths");
    }
    assert_eq!(a.worn.iter().map(|(layer, _)| layer).collect::<Vec<_>>(), b.worn.iter().map(|(layer, _)| layer).collect::<Vec<_>>(), "{what}");
}

/// A pose kept, written and read again draws the very frame it was taken of, whatever she has been drawn in since; and
/// she goes on as if it had not been drawn.
#[test]
fn a_pose_drawn_again_is_the_frame_it_was_taken_of_and_leaves_her_as_she_was() {
    let gpu = gpu();
    assert!(gpu.is_some() || std::env::var_os("MYRIAD_REQUIRE_GPU").is_none(), "MYRIAD_REQUIRE_GPU is set and no GPU adapter was found");
    for case in cases().filter(|c| !c["poses"].as_array().unwrap().is_empty()) {
        let name = text(&case["name"]);
        let (mut her, mut beside) = (player(case), player(case));
        let count = her.rig().playback.layers.len();
        let canvas = her.rig().playback.pixel_canvas;
        let size = (canvas.width as u32 / 2, canvas.height as u32 / 2);
        let mut screen = gpu.as_ref().map(|(_, device, queue)| {
            let renderer = Renderer::new(device, queue, ATLAS_FORMAT, her.rig(), her.mesh()).unwrap();
            let target = device.create_texture(&wgpu::TextureDescriptor {
                label: None,
                size: wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: ATLAS_FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            });
            (device, queue, renderer, target)
        });
        let mut draw = |pose: &Pose, positions: &[[f32; 2]], read: bool| {
            let (device, queue, renderer, target) = screen.as_mut()?;
            renderer.draw(device, queue, &target.create_view(&Default::default()), size, pose, positions);
            read.then(|| read_back(device, queue, target, size))
        };
        let mut kept: Vec<(FigurePose, PoseFrame, Option<Vec<u8>>)> = Vec::new();
        for each in case["stretches"].as_array().unwrap() {
            let mut last = None;
            stretch(&mut her, each, |her, pose| {
                draw(&pose, her.positions(), false);
                last = Some((pose, her.positions().to_vec()));
            });
            let (pose, positions) = last.unwrap();
            let picture = draw(&pose, &positions, true);
            kept.push((read(&her.get_pose().unwrap().to_json()), PoseFrame { pose, positions }, picture));
            stretch(&mut beside, each, |_, _| {});
        }
        // (Her brows come through her hair meanwhile, as the poses' do not.)
        stretch(&mut her, &serde_json::json!({ "driver": { "headYaw": -0.7, "jaw": 0.9, "mouthRound": 0.0, "handPointR": 1.0, "browLift": -0.9 }, "frames": 5 }), |her, pose| {
            draw(&pose, her.positions(), false);
        });
        stretch(&mut beside, &serde_json::json!({ "driver": { "headYaw": -0.7, "jaw": 0.9, "mouthRound": 0.0, "handPointR": 1.0, "browLift": -0.9 }, "frames": 5 }), |_, _| {});
        for (k, (pose, drawn, picture)) in kept.iter().enumerate() {
            let what = format!("{name} {k}");
            let shown = her.pose_frame(pose).expect(&what);
            same_frame(drawn, &shown, count, &what);
            assert!(draw(&shown.pose, &shown.positions, true) == *picture, "{what}: the picture");
        }
        for _ in 0..3 {
            let (a, b) = (her.tick(1.0 / 60.0), beside.tick(1.0 / 60.0));
            assert!(her.positions() == beside.positions() && a.layers == b.layers && a.mouth.map(|m| m.pixels) == b.mouth.map(|m| m.pixels), "{name}: she goes on");
        }
    }
}

/// A pose written before it said how her brows show through her hair and how far an arm has to go between two gestures
/// is drawn with her brows as they show now, and an arm as one that is there.
#[test]
fn a_pose_written_before_it_said_so_is_drawn_as_it_was_then() {
    let case = case("a gesture giving way to another on slow frames");
    let (mut her, theirs) = (player(case), read(text(&case["poses"][1])));
    stretch(&mut her, &serde_json::json!({ "driver": { "browLift": 0.9 }, "frames": 30 }), |_, _| {});
    let mut old = theirs.clone();
    let Data::Record(fields) = &mut old.0 else { panic!("a pose's fields") };
    assert_eq!(fields.remove("browOverHair"), Some(Data::Number(0.0)));
    let Some(Data::List(arms)) = fields.get_mut("arms") else { panic!("its arms") };
    for arm in arms {
        let Data::Record(arm) = arm else { panic!("an arm's fields") };
        for key in ["now", "leaving"] {
            if let Some(Data::Record(drawn)) = arm.get_mut(key) {
                assert!(drawn.remove("switching").is_some());
            }
        }
    }
    let old = read(&old.to_json());
    let said = |pose: &FigurePose| {
        let frame = her.pose_frame(pose).expect("hers").pose;
        (f64::from(frame.brows_over_hair), frame.arms.iter().map(|arm| arm.frame.switching).fold(0.0, f64::max))
    };
    assert_eq!(said(&theirs).0, 0.0);
    assert!(said(&theirs).1 > 0.3, "on its way");
    assert!(said(&old).0 > 0.2, "her brows as they show now");
    assert_eq!(said(&old).1, 0.0);
}

/// With every frame drawn, her modelled arms' elbows turn as the TypeScript player's, and a pose says so.
#[test]
fn drawn_poses_are_the_typescript_players() {
    let gpu = gpu();
    assert!(gpu.is_some() || std::env::var_os("MYRIAD_REQUIRE_GPU").is_none(), "MYRIAD_REQUIRE_GPU is set and no GPU adapter was found");
    let Some((_one_at_a_time, device, queue)) = gpu else { return };
    let case = case("her modelled arms");
    let mut her = player(case);
    let mut renderer = Renderer::new(&device, &queue, ATLAS_FORMAT, her.rig(), her.mesh()).unwrap();
    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d { width: 90, height: 130, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: ATLAS_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    for (k, theirs) in case["poses"].as_array().unwrap().iter().enumerate() {
        stretch(&mut her, &case["stretches"][k], |her, pose| renderer.draw(&device, &queue, &target.create_view(&Default::default()), (90, 130), &pose, her.positions()));
        let twists = |pose: &FigurePose| -> Vec<f64> { pose.0.get("arms").unwrap().list().unwrap().iter().map(|arm| arm.get("now").unwrap().get("twist").unwrap().number().unwrap()).collect() };
        for (a, b) in twists(&her.get_pose().unwrap()).into_iter().zip(twists(&read(text(theirs)))) {
            assert!((a - b).abs() < 1e-3, "stretch {k}: an elbow turned {a} for {b}");
        }
    }
}

/// Her layers are drawn in the pose's order (her legs' passing), not in her package's.
#[test]
fn a_pose_is_drawn_in_its_own_order() {
    let case = case("turned and speaking");
    let mut her = player(case);
    her.tick(1.0 / 60.0);
    let mut pose = her.get_pose().unwrap();
    let own = her.pose_frame(&pose).unwrap().pose.order.unwrap();
    let Data::Record(fields) = &mut pose.0 else { panic!("a pose's fields") };
    let Some(Data::U16(order)) = fields.get_mut("order") else { panic!("its order") };
    order.rotate_left(3);
    let mut turned = own.clone();
    turned.rotate_left(3);
    assert_eq!(her.pose_frame(&pose).unwrap().pose.order, Some(turned));
}

/// A pose of hers with joints as far off as a number goes is drawn as it can be, and breaks nothing.
#[test]
fn a_pose_with_joints_far_off_is_drawn_without_failing() {
    let gpu = gpu();
    assert!(gpu.is_some() || std::env::var_os("MYRIAD_REQUIRE_GPU").is_none(), "MYRIAD_REQUIRE_GPU is set and no GPU adapter was found");
    let Some((_one_at_a_time, device, queue)) = gpu else { return };
    let case = case("her modelled arms");
    let mut her = player(case);
    stretch(&mut her, &case["stretches"][0], |_, _| {});
    let mut renderer = Renderer::new(&device, &queue, ATLAS_FORMAT, her.rig(), her.mesh()).unwrap();
    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d { width: 64, height: 64, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: ATLAS_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let whole: Value = serde_json::from_str(&her.get_pose().unwrap().to_json()).unwrap();
    // Each joint as it is, or as far before her or behind her as a number goes: their distances overflow.
    for far in [1e308, 1e160] {
        for which in 1..27 {
            let mut pose = whole.clone();
            let joints = &mut pose["arms"][0]["now"]["joints"];
            for (joint, at) in [("s", which % 3), ("e", which / 3 % 3), ("w", which / 9)] {
                if at > 0 {
                    joints[joint][2] = if at == 1 { far } else { -far }.into();
                }
            }
            // (Her wrist over her upper arm, where the forearm is laid in front of it.)
            let shoulder = joints["s"].clone();
            (joints["w"][0], joints["w"][1]) = (shoulder[0].clone(), shoulder[1].clone());
            let shown = her.pose_frame(&read(&pose.to_string())).expect("every number a number");
            renderer.draw(&device, &queue, &target.create_view(&Default::default()), (64, 64), &shown.pose, &shown.positions);
        }
    }
}

/// Every number is written as the TypeScript player writes it, and reads back as itself.
#[test]
fn numbers_are_written_as_the_typescript_player_writes_them() {
    let numbers = oracle()["numbers"].as_array().unwrap();
    assert!(numbers.len() > 300);
    for number in numbers.iter().map(text) {
        assert_eq!(crate::pose::js_string(number.parse().unwrap()), number);
    }
}
