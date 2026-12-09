//! `FigureCore` against the TypeScript player: rust/fixtures/frame-oracle.json is what the TypeScript stage drew of the
//! test figure (src/fixtures/test-figure/) driven the same way (rust/scripts/frame-oracle.ts makes it again).

use crate::frame::{Clip, FigureCore, Frame, body_point, key_named};
use crate::stage::Pose;

fn test_figure() -> FigureCore {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../src/fixtures/test-figure/");
    let manifest = std::fs::read(format!("{dir}manifest.json")).unwrap();
    let atlas = std::fs::read(format!("{dir}atlas.png")).unwrap();
    FigureCore::read(&manifest, &atlas).unwrap()
}

fn oracle() -> serde_json::Value {
    serde_json::from_str(include_str!("../fixtures/frame-oracle.json")).unwrap()
}

/// The layers a frame draws, in order, each once: its own draw, not a copy behind her face, her scalp's redraw or a
/// brow through her hair.
fn drawn_layers(frame: &Frame) -> Vec<(usize, f32)> {
    let mut seen = Vec::new();
    for d in &frame.draws {
        if matches!(d.clip, Clip::None | Clip::Eye(_)) && !seen.iter().any(|&(l, _)| l == d.layer) {
            seen.push((d.layer, d.opacity));
        }
    }
    seen
}

#[test]
fn frames_match_the_typescript_player() {
    let oracle = oracle();
    let mut core = test_figure();
    for (name, on) in oracle["switches"].as_object().unwrap() {
        // The switches it does not read are the host's, and off here as there.
        if !core.set_switch(name, on.as_bool().unwrap()) {
            assert!(!on.as_bool().unwrap() || name == "talking" || name == "idleSway" || name == "autoBlink", "{name}");
        }
    }
    let dt = oracle["dt"].as_f64().unwrap();
    let samples = oracle["samples"].as_array().unwrap();
    let mut next = 0;
    let (mut worst_place, mut worst_opacity) = (0.0f32, 0.0f32);
    for (index, numbers) in oracle["frames"].as_array().unwrap().iter().enumerate() {
        core.rest();
        for (name, value) in numbers.as_object().unwrap() {
            assert!(core.set(name, value.as_f64().unwrap() as f32), "{name}");
        }
        let frame = core.step(dt);
        let Some(sample) = samples.get(next).filter(|s| s["frame"].as_u64() == Some(index as u64)) else { continue };
        next += 1;
        assert!(frame.missing.is_empty(), "frame {index} lacks {:?}", frame.missing);
        let layout = core.layout();
        let layers = sample["layers"].as_array().unwrap();
        assert_eq!(layers.len(), layout.layers.len());
        let drawn = drawn_layers(&frame);
        for (i, (seen, layer)) in layers.iter().zip(&layout.layers).enumerate() {
            assert_eq!(seen["name"].as_str(), Some(layer.name.as_str()));
            let opacity = seen["opacity"].as_f64().unwrap() as f32;
            let ours = drawn.iter().find(|&&(l, _)| l == i).map_or(0.0, |&(_, o)| o);
            worst_opacity = worst_opacity.max((ours - opacity).abs());
            assert!((ours - opacity).abs() < 2e-3, "frame {index} {}: opacity {ours} for {opacity}", layer.name);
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
                assert!(error < 0.05, "frame {index} {} vertex {k}: ({x}, {y}) for ({}, {})", layer.name, points[2 * k], points[2 * k + 1]);
            }
        }
        // Drawn in the order it draws them: those it draws at all.
        let order: Vec<usize> = sample["order"].as_array().unwrap().iter().map(|v| v.as_u64().unwrap() as usize).collect();
        let ours: Vec<usize> = drawn.iter().map(|&(l, _)| l).collect();
        let theirs: Vec<usize> = order.into_iter().filter(|l| ours.contains(l)).collect();
        assert_eq!(ours, theirs, "frame {index}: order");
    }
    assert_eq!(next, samples.len(), "every sample reached");
    eprintln!("worst place {worst_place} px, worst opacity {worst_opacity}");
}

#[test]
fn a_driver_number_is_set_by_its_name_or_its_older_one_and_clamped() {
    // `headYaw` is version 1's `angleX`.
    assert_eq!(key_named("headYaw"), key_named("angleX"));
    assert!(key_named("headYaw").is_some());
    assert!(key_named("noSuchNumber").is_none());
    let mut core = test_figure();
    assert!(core.set("headYaw", 5.0));
    let key = key_named("headYaw").unwrap();
    assert_eq!(core.driver()[key], key.range().1);
    assert!(!core.set("headYaw", f32::NAN));
    assert!(!core.set("noSuchNumber", 0.5));
    core.rest();
    assert_eq!(core.driver()[key], key.rest());
    // Every number docs/driver.json lists is one it sets, by its name.
    let manifest: serde_json::Value = serde_json::from_str(include_str!("../../docs/driver.json")).unwrap();
    for field in manifest["numbers"].as_array().unwrap() {
        let name = field["name"].as_str().unwrap();
        assert!(key_named(name).is_some(), "{name}");
    }
    assert!(core.set_switch("hairWind", false) && !core.set_switch("autoBlink", true));
}

/// A pose the test figure's stage made, to change the body's fields of.
fn a_pose() -> Pose {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../src/fixtures/test-figure/");
    let rig = crate::package::Rig::read(&std::fs::read(format!("{dir}manifest.json")).unwrap(), &std::fs::read(format!("{dir}atlas.png")).unwrap()).unwrap();
    let mesh = crate::mesh::Mesh::build(&rig.playback).unwrap();
    let mut stage = crate::stage::Stage::new(&rig.playback, &mesh, Some(&rig.atlas));
    let driver = crate::driver::Driver::default();
    stage.step(&rig.playback, &mesh, &crate::stage::StageFrame::new(0.1, 0.1, &driver))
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
    let support: serde_json::Value = serde_json::from_str(include_str!("../../docs/engine-support.json")).unwrap();
    let parts = support["unsupported"].as_array().unwrap();
    let names: Vec<&str> = parts.iter().map(|p| p["name"].as_str().unwrap()).collect();
    assert_eq!(names, crate::frame::UNSUPPORTED);
    let numbers: Vec<&str> = parts.iter().flat_map(|p| p["numbers"].as_array().unwrap()).map(|n| n.as_str().unwrap()).collect();
    assert_eq!(numbers, crate::frame::UNSUPPORTED_NUMBERS);
    // Each a number it has a key for: set, it moves nothing a frame carries.
    assert!(numbers.iter().all(|n| key_named(n).is_some()));
}
