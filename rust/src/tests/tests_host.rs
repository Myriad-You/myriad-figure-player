//! What a host asks of her (`armVariantGestures`, `raisedArmVariants`, `armGestureAim`, `aimArm`, `hitTestTouch`) held to
//! the TypeScript player's (rust/fixtures/host-oracle.json, from rust/scripts/host-oracle.ts).

use serde_json::Value;

use crate::arm3d::reach::Aim;
use crate::hit::Hit;
use crate::package::Side;
use crate::pose::FigurePose;
use crate::tests_pose::{near, player, prepared, stretch, text};

const SIDES: [(Side, &str); 2] = [(Side::Left, "L"), (Side::Right, "R")];

/// An aim as the oracle says it, a number it has none of no number.
fn aim(of: &Value) -> Option<Aim> {
    let n = |key: &str| of[key].as_f64().unwrap_or(f64::NAN);
    (!of.is_null()).then(|| Aim {
        out: n("out"),
        up: n("up"),
        forward: n("forward"),
        // (One JSON cannot hold is written as a text.)
        swivel: of.get("swivel").map_or(0.0, |v| v.as_f64().unwrap_or(f64::NAN)),
        hand: of.get("hand").map(|v| text(v).into()),
    })
}

#[test]
fn a_host_is_answered_as_the_typescript_player_answers_it() {
    let oracle: Value = serde_json::from_str(include_str!("../../fixtures/host-oracle.json")).unwrap();
    assert_eq!(serde_json::json!(crate::PLAYBACK_VERSIONS_READ), oracle["versionsRead"]);
    let (mut aimed, mut found) = (0, 0);
    for case in oracle["cases"].as_array().unwrap() {
        let name = text(&case["name"]);
        let mut her = player(case);
        assert!(her.hit_at([200.0, 200.0]).is_none() && her.region_at([200.0, 200.0]).is_none(), "{name}: not drawn yet");
        for (i, (side, code)) in SIDES.into_iter().enumerate() {
            let gestures: Vec<&str> = case["gestures"][code].as_array().unwrap().iter().map(text).collect();
            assert_eq!(her.stage().arm_gestures()[i], gestures, "{name} {code}");
            for (gesture, theirs) in gestures.into_iter().chain(["none"]).zip(case["aims"][code].as_array().unwrap()) {
                let (ours, theirs) = (her.stage().arm_gesture_aim(side, gesture), aim(theirs));
                assert_eq!(ours.as_ref().map(|a| &a.hand), theirs.as_ref().map(|a| &a.hand), "{name} {code} {gesture}");
                let (Some(a), Some(b)) = (ours, theirs) else { continue };
                for (a, b) in [(a.out, b.out), (a.up, b.up), (a.forward, b.forward), (a.swivel, b.swivel)] {
                    assert!((a - b).abs() < 1e-9, "{name} {code} {gesture}: {a} for {b}");
                }
                aimed += 1;
            }
        }
        let order = crate::pose_key::order(&her.rig().playback);
        for (k, (each, after)) in case["stretches"].as_array().unwrap().iter().zip(case["after"].as_array().unwrap()).enumerate() {
            if each.get("swap").is_some() {
                her.swap(prepared(case));
            }
            if let Some(seconds) = each.get("loop") {
                her.set_loop(seconds.as_f64());
            }
            for (side, code) in SIDES {
                if let Some(to) = each.get("aims").and_then(|aims| aims.get(code)) {
                    her.aim_arm(side, aim(to));
                }
            }
            stretch(&mut her, each, |_, _| {});
            let what = format!("{name} {k}");
            for (i, (_, code)) in SIDES.into_iter().enumerate() {
                assert_eq!(her.stage().raised()[i], after["raised"][code].as_str(), "{what} {code}");
            }
            let theirs = FigurePose::from_json(&serde_json::json!({ "version": 2, "arms": after["arms"] }).to_string()).unwrap();
            near(her.get_pose().unwrap().0.get("arms").unwrap(), theirs.0.get("arms").unwrap(), 2e-3, &what);
            for hit in after["hits"].as_array().unwrap() {
                let n = |i: usize| hit[i].as_f64().unwrap();
                let at = [n(0) as f32, n(1) as f32];
                let ours = her.hit_at(at);
                assert_eq!(her.region_at(at), ours.and_then(|h| h.region), "{what} {at:?}");
                let Some(Hit { region, layer, triangle, uv }) = ours else {
                    assert!(hit.get(2).is_none(), "{what} {at:?}: nothing for {hit}");
                    continue;
                };
                assert_eq!((region.map(|r| r.name()), layer, triangle as u64), (hit[2].as_str(), order[hit[3].as_u64().unwrap() as usize], hit[4].as_u64().unwrap()), "{what} {at:?}");
                assert!((uv[0] - n(5)).abs() < 1e-5 && (uv[1] - n(6)).abs() < 1e-5, "{what} {at:?}: {uv:?} for {hit}");
                found += 1;
            }
        }
    }
    assert!(aimed == 27 && found > 15800, "{aimed} aims, {found} hits");
}
