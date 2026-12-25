//! Which of her mouths shows as the maniac's comes up over her speaking one, stays half way and goes down, as the
//! TypeScript player has it: rust/fixtures/mouth-oracle.json, from rust/scripts/mouth-oracle.ts.

use serde_json::Value;

use crate::driver::{Driver, Key};
use crate::face::Figure;
use crate::frame::{FigureCore, key_named};
use crate::mesh::Mesh;
use crate::pose::FigurePose;
use crate::package::Playback;
use crate::stage::{Mouths, layers};
use crate::tests_frame::TEST_FIGURE;

/// How far apart a mouth may show in the two players.
const SHOWN: f32 = 1e-4;

#[test]
fn her_mouth_under_the_maniacs_is_the_one_the_typescript_player_shows() {
    let oracle: Value = serde_json::from_str(include_str!("../../fixtures/mouth-oracle.json")).unwrap();
    let atlas = std::fs::read(format!("{TEST_FIGURE}atlas.png")).unwrap();
    let packages: Vec<Vec<u8>> = oracle["packages"].as_array().unwrap().iter().map(|p| serde_json::to_vec(&serde_json::json!({ "anime25dPlayback": p })).unwrap()).collect();
    let mouths: Vec<&str> = oracle["mouths"].as_array().unwrap().iter().map(|m| m.as_str().unwrap()).collect();
    let mut wrong = Vec::new();
    for case in oracle["cases"].as_array().unwrap() {
        let of: Vec<usize> = case["of"].as_array().unwrap().iter().map(|v| v.as_u64().unwrap() as usize).collect();
        let mut core = FigureCore::read(&packages[of[0]], &atlas).unwrap();
        for (index, numbers) in oracle["frames"].as_array().unwrap().iter().enumerate() {
            if index > 0 && of[index] != of[index - 1] {
                core.replace(&packages[of[index]], &atlas).unwrap();
            }
            core.rest();
            for (switch, on) in oracle["switches"].as_object().unwrap() {
                assert!(core.set_switch(switch, on.as_bool().unwrap()), "{switch}");
            }
            for (number, value) in numbers.as_object().unwrap() {
                assert!(core.set(number, value.as_f64().unwrap() as f32), "{number}");
            }
            let pose = core.step_pose(oracle["dts"][index].as_f64().unwrap());
            for (k, fade) in mouths.iter().enumerate() {
                let layer = core.rig().playback.layers.iter().position(|l| l.fade.as_deref() == Some(*fade)).unwrap();
                let (ours, theirs) = (pose.layers[layer][0], case["shown"][index][k].as_f64().unwrap() as f32);
                if ours.is_nan() || (ours - theirs).abs() >= SHOWN {
                    wrong.push(format!("{} {index} {fade}: {ours} for {theirs}", case["name"]));
                }
            }
            // Kept as data and drawn again, she shows the same ones.
            let kept = FigurePose::from_json(&core.get_pose().unwrap().to_json()).unwrap();
            assert!(core.pose_frame(&kept).unwrap().pose.layers == pose.layers, "{} {index}: drawn again", case["name"]);
        }
    }
    assert!(wrong.is_empty(), "{} mouths shown otherwise:\n{}", wrong.len(), wrong[..wrong.len().min(40)].join("\n"));
}

/// Her mouth chosen alone, asked step after step where one takes over from another, two are called for alike and a
/// handoff is half done (`steps`).
#[test]
fn her_mouth_takes_over_from_another_where_the_typescript_players_does() {
    let oracle: Value = serde_json::from_str(include_str!("../../fixtures/mouth-oracle.json")).unwrap();
    let playback = Playback::read(&serde_json::to_vec(&serde_json::json!({ "anime25dPlayback": oracle["packages"][0] })).unwrap()).unwrap();
    let steps = &oracle["steps"];
    let keys: Vec<Key> = steps["numbers"].as_array().unwrap().iter().map(|n| key_named(n.as_str().unwrap()).unwrap()).collect();
    let places: Vec<usize> = oracle["mouths"].as_array().unwrap().iter().map(|fade| playback.layers.iter().position(|l| l.fade.as_deref() == fade.as_str()).unwrap()).collect();
    let mut wrong = Vec::new();
    for (how, painted) in [("drawn", false), ("painted", true)] {
        let mut mouths = Mouths::new();
        for (i, asked) in steps["asked"].as_array().unwrap().iter().enumerate() {
            let mut driver = Driver::default();
            for (key, value) in keys.iter().zip(asked.as_array().unwrap()) {
                driver[*key] = value.as_f64().unwrap();
            }
            let shown = mouths.opacities(&driver, steps["times"][i].as_f64().unwrap(), painted);
            let drawn = layers(&playback, &driver, &shown, 1.0);
            for (&layer, theirs) in places.iter().zip(steps[how][i].as_array().unwrap()) {
                let (ours, theirs) = (drawn[layer][0], theirs.as_f64().unwrap() as f32);
                if ours.is_nan() || (ours - theirs).abs() >= SHOWN {
                    wrong.push(format!("{how} {i} {}: {ours} for {theirs}", playback.layers[layer].name));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{} mouths shown otherwise:\n{}", wrong.len(), wrong[..wrong.len().min(40)].join("\n"));
}

/// Where her mouth is and how large, however little her jaw opens and whatever shape she says (`lips`).
#[test]
fn her_mouth_is_where_and_as_large_as_the_typescript_players() {
    let oracle: Value = serde_json::from_str(include_str!("../../fixtures/mouth-oracle.json")).unwrap();
    let lips = &oracle["lips"];
    let keys: Vec<Key> = lips["numbers"].as_array().unwrap().iter().map(|n| key_named(n.as_str().unwrap()).unwrap()).collect();
    let (mut wrong, mut compared) = (Vec::new(), 0);
    for drawn in lips["drawn"].as_array().unwrap() {
        let without = drawn["without"].as_array().unwrap();
        let mut package = oracle["packages"][0].clone();
        package["mouthProfile"]["bridges"] = lips["bridges"].clone();
        let layers = package["layers"].as_array_mut().unwrap();
        layers.retain(|l| !without.contains(&l["fade"]));
        for layer in layers {
            if let Some(at) = layer["fade"].as_str().and_then(|fade| lips["boxes"].get(fade)) {
                for (k, name) in ["x", "y", "w", "h"].into_iter().enumerate() {
                    layer[name] = at[k].clone();
                }
            }
        }
        let playback = Playback::read(&serde_json::to_vec(&serde_json::json!({ "anime25dPlayback": package })).unwrap()).unwrap();
        let figure = Figure::new(&playback, &Mesh::build(&playback).unwrap());
        for (asked, theirs) in lips["asked"].as_array().unwrap().iter().zip(drawn["lips"].as_array().unwrap()) {
            let mut driver = Driver::default();
            for (key, value) in keys.iter().zip(asked.as_array().unwrap()) {
                driver[*key] = value.as_f64().unwrap();
            }
            let ours = figure.mouth(&driver).unwrap().numbers();
            compared += 1;
            if ours.iter().zip(theirs.as_array().unwrap()).any(|(a, b)| a.is_nan() || (a - b.as_f64().unwrap() as f32).abs() >= 1e-3) {
                wrong.push(format!("without {without:?}, {asked}: {ours:?} for {theirs}"));
            }
        }
    }
    assert!(compared > 700 && wrong.is_empty(), "{} of {compared} elsewhere:\n{}", wrong.len(), wrong[..wrong.len().min(20)].join("\n"));
}
