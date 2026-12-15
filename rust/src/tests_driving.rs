//! The basic driving and the player's clock against the TypeScript player's: rust/fixtures/driving-oracle.json is what
//! its basic driving (`Anime25DBasicDriving`) wrote substep by substep on the test figure bound four ways, driven
//! through a script of what a host does (rust/scripts/driving-oracle.ts). Here `FigurePlayer` plays the same script
//! with the same chances, and each substep its clock, how many chances it drew, every driver number and switch, her
//! second closed-eye drawings' share and her irises' rebound are set beside the TypeScript player's.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, LazyLock};

use serde_json::Value;

use crate::driving::Driving;
use crate::frame::key_named;
use crate::player::FigurePlayer;

const TEST_FIGURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../src/fixtures/test-figure/");

static ORACLE: LazyLock<Value> = LazyLock::new(|| {
    serde_json::from_slice(&std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/fixtures/driving-oracle.json")).unwrap()).unwrap()
});

/// How far a driver number may be from the TypeScript player's: her driver is f32 here, f64 there, and each substep
/// eases on from the last: a few f32 roundings at most (seen: 2.4e-7).
const NUMBERS: f64 = 1e-6;
/// Her closed-eye drawings' share and her irises' rebound (f64 and f32 here).
const EYES: f64 = 1e-6;

/// The worst of each comparison over a figure, and where it was.
#[derive(Debug, Default)]
struct Worst {
    number: (f64, String),
    eyes: (f64, String),
}

/// Her player on `figure`'s package, its chances the TypeScript player's in order, and how many it has drawn.
fn player(figure: &Value) -> (FigurePlayer, Arc<AtomicUsize>) {
    let manifest = serde_json::to_vec(&figure["manifest"]).unwrap();
    let atlas = std::fs::read(format!("{TEST_FIGURE}atlas.png")).unwrap();
    let draws: Vec<f64> = figure["draws"].as_array().unwrap().iter().map(|d| d.as_f64().unwrap()).collect();
    let drawn = Arc::new(AtomicUsize::new(0));
    let count = drawn.clone();
    let random = move || {
        let i = count.fetch_add(1, Ordering::Relaxed);
        // One more than the TypeScript player drew: none it would have had.
        draws.get(i).copied().unwrap_or(f64::NAN)
    };
    (FigurePlayer::read(&manifest, &atlas, random).unwrap(), drawn)
}

/// What the host does before a frame, as the script says.
fn host(player: &mut FigurePlayer, step: &Value) {
    if let Some(set) = step.get("set").and_then(Value::as_object) {
        for (name, value) in set {
            match value {
                Value::Bool(on) => assert!(player.set_switch(name, *on), "{name}"),
                _ => assert!(player.set(name, value.as_f64().unwrap() as f32), "{name}"),
            }
        }
    } else if let Some(p) = step.get("pointer") {
        player.set_pointer(p[0].as_f64().unwrap(), p[1].as_f64().unwrap(), p[2].as_bool().unwrap());
    } else {
        assert_eq!(step["blinkNow"], Value::Bool(true));
        player.blink_now();
    }
}

fn plays(name: &str) -> Worst {
    let figure = ORACLE["figures"].as_array().unwrap().iter().find(|f| f["name"] == name).unwrap();
    let (mut player, drawn) = player(figure);
    // Bound as the TypeScript stage binds her: what the driving measured, and her envelope.
    let measured = player.driving().figure();
    assert_eq!(measured.standing, figure["measured"]["standing"].as_bool().unwrap(), "{name}: standing");
    assert!((measured.head_rides_body - figure["measured"]["headRidesBody"].as_f64().unwrap()).abs() < 1e-12, "{name}: headRidesBody");
    let envelope = &figure["envelope"];
    let axis = |a: &str| (envelope[a]["startsAt"].as_f64().unwrap(), envelope[a]["limit"].as_f64().unwrap());
    let (arms, axes) = player.stage().envelope().axes();
    assert_eq!(arms, envelope["armMotion"].as_bool().unwrap(), "{name}: armMotion");
    for (here, there) in axes.iter().zip(["pitch", "torso", "rigidArm", "headTurn", "headTilt"]) {
        let (s, l) = axis(there);
        assert!((here.0 - s).abs() < 1e-12 && (here.1 - l).abs() < 1e-12, "{name}: {there} {here:?} against {s}, {l}");
    }
    let numbers: Vec<_> = figure["numbers"].as_array().unwrap().iter().map(|n| key_named(n.as_str().unwrap()).unwrap()).collect();
    let switches: Vec<&str> = figure["switches"].as_array().unwrap().iter().map(|n| n.as_str().unwrap()).collect();
    let mut worst = Worst::default();
    for (f, frame) in figure["frames"].as_array().unwrap().iter().enumerate() {
        for step in frame["steps"].as_array().unwrap() {
            host(&mut player, step);
        }
        let substeps = frame["substeps"].as_array().unwrap();
        let mut seen = 0;
        let mut before = drawn.load(Ordering::Relaxed);
        player.tick_seeing(frame["delta"].as_f64().unwrap(), |p, dt| {
            let s = &substeps[seen];
            let at = format!("{name} frame {f} substep {seen} (t {})", s["time"]);
            seen += 1;
            assert_eq!(dt, s["dt"].as_f64().unwrap(), "{at}: dt");
            assert_eq!(p.animation_time(), s["time"].as_f64().unwrap(), "{at}: time");
            let now = drawn.load(Ordering::Relaxed);
            assert_eq!(now - before, s["draws"].as_u64().unwrap() as usize, "{at}: chances drawn");
            before = now;
            for (i, &key) in numbers.iter().enumerate() {
                let there = s["current"][i].as_f64().unwrap();
                let off = (p.current()[key] as f64 - there).abs();
                assert!(off <= NUMBERS, "{at}: {key:?} {} against {there}", p.current()[key]);
                if off > worst.number.0 {
                    worst.number = (off, format!("{at} {key:?}"));
                }
            }
            for (i, &switch) in switches.iter().enumerate() {
                assert_eq!(p.driving().switches().get(switch), s["switches"][i].as_bool(), "{at}: {switch}");
            }
            let (closed, iris) = p.stage().eyes();
            let eyes = closed.iter().copied().chain(iris.iter().map(|&v| v as f64));
            let there = s["closed"].as_array().unwrap().iter().chain(s["iris"].as_array().unwrap()).map(|v| v.as_f64().unwrap());
            for (k, (here, there)) in eyes.zip(there).enumerate() {
                let off = (here - there).abs();
                assert!(off <= EYES, "{at}: eyes {k} {here} against {there}");
                if off > worst.eyes.0 {
                    worst.eyes = (off, format!("{at} eyes {k}"));
                }
            }
        });
        assert_eq!(seen, substeps.len(), "{name} frame {f}: substeps");
    }
    assert_eq!(drawn.load(Ordering::Relaxed), figure["draws"].as_array().unwrap().len(), "{name}: chances drawn in all");
    eprintln!("{name}: {worst:?}");
    worst
}

#[test]
fn a_bust_is_driven_as_the_typescript_player_drives_her() {
    plays("bust");
}

#[test]
fn a_standing_figure_is_driven_as_the_typescript_player_drives_her() {
    plays("standing");
}

#[test]
fn a_keyed_figure_held_in_by_her_outfit_is_driven_as_the_typescript_player_drives_her_at_any_frame_rate() {
    plays("keyed");
}

#[test]
fn a_standing_keyed_figure_whose_head_rides_all_her_body_shows_is_driven_as_the_typescript_player_drives_her() {
    plays("standing-keyed");
}

/// A switch is set by its `docs/driver.json` name only, as the TypeScript player's `set` takes it: the names a version 1
/// pose wrote them under (`poseV1Key`; `idle` is `torsoBreath`'s, which such a pose read as `hairWind` too) set nothing.
#[test]
fn a_switch_by_its_version_one_name_sets_nothing_as_the_typescript_player_sets_nothing() {
    let manifest: Value = serde_json::from_str(include_str!("../../docs/driver.json")).unwrap();
    let mut old = Vec::new();
    for field in manifest["switches"].as_array().unwrap() {
        let (name, rest) = (field["name"].as_str().unwrap(), field["rest"].as_bool().unwrap());
        let mut driving = crate::driving::BasicDriving::seeded(1);
        assert!(driving.set_switch(name, !rest), "{name}");
        driving.step(1.0 / 60.0, 1.0 / 60.0);
        assert_eq!(driving.switches().get(name), Some(!rest), "{name}");
        old.extend(field["poseV1Key"].as_str().filter(|&v1| v1 != name));
    }
    assert_eq!(old, ["idle", "phys", "rand", "blink", "mouse", "talk"]);
    let still = {
        let mut driving = crate::driving::BasicDriving::seeded(1);
        driving.step(1.0 / 60.0, 1.0 / 60.0);
        *driving.switches()
    };
    for name in old {
        let mut driving = crate::driving::BasicDriving::seeded(1);
        for on in [false, true] {
            assert!(!driving.set_switch(name, on), "{name}");
        }
        driving.step(1.0 / 60.0, 1.0 / 60.0);
        assert_eq!(*driving.switches(), still, "{name}");
        assert_eq!(driving.switches().get(name), None, "{name}");
    }
}
