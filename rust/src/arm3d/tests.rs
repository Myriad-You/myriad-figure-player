//! The modelled gesture arm, and her body's answer to it, against the TypeScript player's own runtime on the same
//! inputs (`rust/scripts/arm3d-oracle.ts`; `fixtures/arm3d-oracle.json`).

use serde_json::{Value, json};

use super::math::V3;
use super::model::{ArmModel, Bones, Shape};
use super::motion::{Hang, Motion, Pose, blend_hands, forearm_over, lift_forearm};

fn oracle() -> Value {
    serde_json::from_str(include_str!("../../fixtures/arm3d-oracle.json")).unwrap()
}

#[track_caller]
fn near(a: f64, b: &Value, what: &str) {
    let b = b.as_f64().unwrap_or_else(|| panic!("{what}: {b}"));
    assert!((a - b).abs() <= 1e-6 * (1.0 + b.abs()), "{what}: {a} against {b}");
}

#[track_caller]
fn near3(a: V3, b: &Value, what: &str) {
    for (k, x) in a.iter().enumerate() {
        near(*x, &b[k], what);
    }
}

#[track_caller]
fn near_pose(a: &Pose, b: &Value, what: &str) {
    near3(a.s, &b["s"], &format!("{what} s"));
    near3(a.e, &b["e"], &format!("{what} e"));
    near3(a.w, &b["w"], &format!("{what} w"));
    for (j, p) in a.hand.iter().enumerate() {
        near3(*p, &b["hand"][j], &format!("{what} hand {j}"));
    }
}

/// The same JSON, numbers compared as numbers (`9.0` is `9`).
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => x.as_f64() == y.as_f64(),
        (Value::Array(x), Value::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(x, y)| same(x, y)),
        _ => a == b,
    }
}

pub(super) fn model(oracle: &Value, name: &str) -> ArmModel {
    let mut m = oracle["models"][name].clone();
    // (The archive's restReach entries are pairs or null; its outlines may be empty.)
    if m["palmOutline"].is_null() {
        m["palmOutline"] = Value::Null;
    }
    ArmModel::read(&m).unwrap_or_else(|| panic!("{name} reads"))
}

#[test]
fn the_arm_rises_holds_and_comes_down_as_the_webs() {
    let oracle = oracle();
    for (name, model_name, wave, side, keep, hang, away) in [
        ("bustWave", "bust", true, 0.0, false, false, 0.0),
        ("figureChin", "figure", false, -1.0, false, false, -1.0),
        ("figureKept", "figure", true, 1.0, true, false, 1.0),
        ("bustHung", "bust", false, 0.0, false, true, 0.0),
        ("bustHeld", "bust", false, 0.0, false, false, 1.0),
        ("bustWaveAway", "bust", true, 0.0, false, true, -1.0),
        ("bustCaught", "bust", false, 0.0, false, false, -1.0),
        ("bustHeldLoop", "bust", false, 0.0, false, false, 1.0),
        ("bustWaveLoop", "bust", true, 0.0, false, false, 0.0),
        ("figureWaveLoop", "figure", true, 1.0, true, false, 1.0),
    ] {
        let shape = Shape::of(&model(&oracle, model_name), 100.0, 50.0);
        let hung = hang.then(|| Hang {
            rest: Bones { s: shape.rest.s, e: [shape.rest.e[0] + 20.0, shape.rest.e[1] - 10.0, 5.0], w: [shape.rest.w[0] + 30.0, shape.rest.w[1] - 30.0, 10.0] },
            upper: 220.0,
            fore: 270.0,
        });
        let mut motion = Motion::new(&shape, wave, side, keep, hung, away);
        if name.ends_with("Loop") {
            motion.loop_seconds = 3.4;
        }
        let anchor = shape.rest.s;
        let expected = &oracle[name];
        near_pose(&super::carry::worn_on(&motion, &shape), &expected["worn"], &format!("{name} worn"));
        near_pose(&motion.key_pose(0, anchor), &expected["key0"], &format!("{name} key 0"));
        near_pose(&motion.key_pose(1, anchor), &expected["key1"], &format!("{name} key 1"));
        let mut t = 0.0;
        let mut k = 0;
        for i in 0..150 {
            // (Caught: let go early on its way up, raised again on its way down, let go again from near the top.)
            motion.wanted = if name == "bustCaught" { i < 4 || (20..50).contains(&i) } else { i < 90 };
            t += 1.0 / 60.0;
            motion.step(t);
            if i % 5 != 4 {
                continue;
            }
            let f = &expected["frames"][k];
            k += 1;
            let what = format!("{name} frame {i}");
            let pose = motion.pose(anchor);
            near_pose(&pose, &f["pose"], &what);
            near(motion.progress(), &f["progress"], &format!("{what} progress"));
            near(motion.hand_rest(), &f["handRest"], &format!("{what} hand rest"));
            near(motion.hand_turned(), &f["handTurned"], &format!("{what} hand turned"));
            near(motion.hanging(), &f["hanging"], &format!("{what} hanging"));
            near(motion.upper(), &f["upper"], &format!("{what} upper"));
            assert_eq!(motion.resting(), f["resting"] == true, "{what} resting");
            near_pose(&lift_forearm(&shape, &pose), &f["lifted"], &format!("{what} lifted"));
            let (from, to, r) = forearm_over(&shape.radius, shape.fore_shift.as_deref(), &pose);
            near(from[0], &f["over"]["from"][0], &what);
            near(from[1], &f["over"]["from"][1], &what);
            near(to[0], &f["over"]["to"][0], &what);
            near(to[1], &f["over"]["to"][1], &what);
            near(r, &f["over"]["r"], &what);
        }
        for (j, p) in motion.hang_hand().iter().enumerate() {
            near3(*p, &expected["hang"][j], &format!("{name} hang {j}"));
        }
    }
    let a = Shape::of(&model(&oracle, "bust"), 0.0, 0.0);
    let (rest, raised) = (Motion::new(&a, false, 0.0, false, None, 0.0).key_pose(0, a.rest.s), Motion::new(&a, false, 0.0, false, None, 0.0).key_pose(1, a.rest.s));
    for (j, p) in blend_hands(&rest.hand, &raised.hand, 0.37).iter().enumerate() {
        near3(*p, &oracle["blend"][j], &format!("blend {j}"));
    }
}

#[test]
fn what_a_gesture_draws_under_its_arm_fades_as_the_arm_is_put_off_it() {
    // (arm3d.test.ts's own cases.)
    let cases = [
        (0.0, [25.0, 100.0, 40.0], true, 0.01, 0.0),
        (0.0, [25.0, 105.0, 40.0], true, 0.01, 0.0),
        (0.0, [25.0, 107.0, 40.0], true, 0.01, 0.1),
        (0.45, [25.0, 105.0, 0.0], true, 0.01, 0.55),
        (0.45, [25.0, 103.0, 0.0], true, 0.01, 0.35),
        (0.95, [-30.0, 100.0, 0.0], true, 0.02, 1.0),
        (0.45, [60.0, 140.0, 0.0], false, 0.01, 0.45),
        (0.45, [40.0, 100.0, 0.0], false, 0.01, 0.35),
        (0.05, [0.0, 100.0, 0.0], false, 0.01, 0.0),
        (0.0, [60.0, 140.0, 0.0], false, 0.01, 0.0),
    ];
    for (before, e, put, dt, after) in cases {
        let now = super::reach::bared(before, e, [[0.0, 100.0, 9.0], [50.0, 100.0, -9.0]], 100.0, put, dt);
        assert!((now - after).abs() < 1e-9, "{before} {e:?} {put}: {now}");
    }
}

#[test]
fn what_a_gesture_keeps_of_the_hanging_sleeve_hangs_with_the_arm() {
    // (arm3d.test.ts's own cases.) The body leans: a turn and a shift.
    let placed = |p: [f64; 2]| {
        let (s, c) = 0.1f64.sin_cos();
        [p[0] * c - p[1] * s + 30.0, p[0] * s + p[1] * c - 5.0]
    };
    let rest = [[100.0, 90.0], [100.0, 120.0], [110.0, 160.0], [90.0, 200.0], [105.0, 215.0], [100.0, 280.0]];
    let was = [[100.0, 100.0, 0.0], [100.0, 200.0, 5.0], [90.0, 300.0, 9.0]];
    let now = [[118.0, 104.0, 0.0], [95.0, 203.0, 5.0], [70.0, 300.0, 9.0]];
    let cases = [
        (1.0, [[120.515, 94.534], [113.829, 123.861], [113.941, 165.663], [85.188, 201.107], [97.674, 218.54], [82.906, 281.818]]),
        (0.4, [[120.515, 94.534], [116.044, 124.175], [119.663, 165.375], [93.825, 202.234], [106.876, 219.061], [94.091, 282.878]]),
        (0.0, [[120.515, 94.534], [117.52, 124.384], [123.477, 165.182], [99.584, 202.986], [113.011, 219.408], [101.547, 283.585]]),
    ];
    for (share, at) in cases {
        for (i, (r, to)) in rest.iter().zip(at).enumerate() {
            let q = placed(super::hung::hung_point(*r, *r, &was, &now, share, &placed));
            assert!((q[0] - to[0]).abs() < 2e-3 && (q[1] - to[1]).abs() < 2e-3, "{share} {i}: {q:?}");
        }
    }
}

#[test]
fn a_held_forearms_cut_goes_with_its_own_bone() {
    // (arm3d.test.ts's own cases.)
    let near = |got: &[f64], want: &[f64]| assert!(got.iter().zip(want).all(|(a, b)| (a - b).abs() < 1e-9), "{got:?}");
    let carried = super::hung::bone_carry([95.0, 203.0, 5.0], [70.0, 300.0, 9.0], [100.0, 200.0, 5.0], [180.0, 110.0, 9.0]);
    near(&carried, &[-1.069364161849711, -0.5491329479768786, 90.11560693641617, 469.2485549132948]);
    let side = super::hung::upper_side([60.0, 90.0, 0.0], [100.0, 200.0, 5.0], [180.0, 110.0, 9.0]);
    near(&side, &[-0.9822046873332094, -0.18781361021148693, 135.78319077561835]);
    near(&super::hung::upper_side([100.0, 100.0, 0.0], [100.0, 200.0, 5.0], [100.0, 150.0, 9.0]), &[0.0; 3]);
}

#[test]
fn a_busts_held_arm_is_cut_where_its_gesture_draws_none() {
    use super::prepare::{HeldOn, Rect, body_over, held_clip};
    // (arm3d.test.ts's own cases.)
    let picture = |f: &dyn Fn(usize, usize) -> [u8; 4]| (0..100).flat_map(|i| f(i % 10, i / 10)).collect::<Vec<u8>>();
    let gesture = picture(&|x, _| [90, 90, 90, if x < 5 { 255 } else if x == 5 { 60 } else { 0 }]);
    let body = picture(&|x, y| [200, 180, 160, if y < 3 && x > 7 { 0 } else { 255 }]);
    let portrait = picture(&|_, y| [if y > 7 { 170 } else { 200 }, 180, 160, 255]);
    // Two pixels wide, twenty high: down its left side its line runs down, on the right it comes in halfway.
    let ground = ((0..20).flat_map(|y| [10, 20, 0, 255, 30, if y < 10 { 5 } else { 40 }, 0, 255]).collect::<Vec<u8>>(), Rect { x: 104.0, y: 203.0, w: 2.0, h: 20.0 });
    let on = HeldOn { gesture: &gesture, body: &body, under: &[0; 400], portrait: &portrait };
    let places: [[usize; 2]; 14] = [[104, 203], [105, 203], [90, 260], [20, 203], [116, 210], [111, 210], [102, 210], [118, 202], [116, 217], [116, 200], [130, 210], [105, 222], [105, 223], [104, 215]];
    let cuts: [[u8; 3]; 14] = [[10, 20, 0], [30, 5, 0], [10, 20, 0], [0, 0, 0], [30, 5, 255], [30, 5, 168], [10, 20, 0], [30, 5, 0], [30, 40, 244], [30, 5, 0], [30, 5, 255], [30, 40, 0], [65, 5, 0], [10, 20, 0]];
    // (A forearm that swings off its drawing is not cut by it.)
    for (forearm, blue) in [(Some([[110.0, 200.0], [110.0, 220.0]]), true), (None, false)] {
        let (pixels, rect) = held_clip(Some(&ground), &on, [10, 10], Rect { x: 100.0, y: 200.0, w: 20.0, h: 20.0 }, forearm).unwrap();
        assert_eq!(rect, Rect { x: 20.0, y: 120.0, w: 180.0, h: 180.0 });
        for ([x, y], cut) in places.iter().zip(cuts) {
            let o = ((y - 120) * 180 + x - 20) * 4;
            assert_eq!(pixels[o..o + 3], [cut[0], cut[1], if blue { cut[2] } else { 0 }], "{x} {y}");
        }
    }
    let mut under = vec![0u8; 64];
    under[3] = 200;
    body_over(&mut under, Rect { x: 0.0, y: 0.0, w: 4.0, h: 4.0 }, &[0, 0, 0, 90, 0, 0, 0, 180, 0, 0, 0, 0, 0, 0, 0, 0], [2, 2], Rect { x: 1.0, y: 0.0, w: 2.0, h: 4.0 });
    assert_eq!(under.iter().skip(3).step_by(4).copied().collect::<Vec<u8>>(), [200, 90, 180, 0, 0, 90, 180, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
}

#[test]
fn a_gesture_is_held_off_where_it_is_drawn_as_on_the_web() {
    use super::math::norm;
    use super::reach::{Stance, held_off, held_stance};
    let oracle = oracle();
    let a = Shape::of(&model(&oracle, "bust"), 0.0, 0.0);
    let hand: Vec<V3> = Motion::new(&a, false, 0.0, false, None, 0.0).key_pose(1, a.rest.s).hand.iter().map(|q| [q[0] - 300.0, q[1] - 470.0, q[2]]).collect();
    let drawn = (norm([-0.6, -0.2, 0.5]), norm([0.1, -0.9, 0.3]));
    let offs = [serde_json::json!({ "out": 0.1, "up": -0.08, "forward": 0.05, "swivel": 0.2 }), serde_json::json!({ "out": -0.2, "up": 0.4 })];
    for (k, off) in offs.iter().enumerate() {
        for (j, side) in [1.0, -1.0].into_iter().enumerate() {
            let e = &oracle["held"][k][j];
            let held = held_off(Some(off), drawn, side, 230.0, 280.0).unwrap();
            for (name, value) in [("out", held.aim.out), ("up", held.aim.up), ("forward", held.aim.forward), ("swivel", held.aim.swivel)] {
                near(value, &e["aim"][name], &format!("held {k} {side} {name}"));
            }
            for (m, modelled) in [false, true].into_iter().enumerate() {
                for (h, hanging) in [1.0, 0.6, 0.0].into_iter().enumerate() {
                    let own = Stance { du: drawn.0, df: drawn.1, upper: 230.0, fore: 280.0, hand: hand.clone(), hand_rest: 0.0, hanging };
                    let now = held_stance(own.clone(), &held, modelled);
                    let e = &e["stances"][m][h];
                    near3(now.du, &e["du"], "held du");
                    near3(now.df, &e["df"], "held df");
                    for (i, p) in now.hand.iter().enumerate() {
                        near3(*p, &e["hand"][i], "held hand");
                    }
                    assert_eq!(now == own, hanging == 1.0, "hanging it is not moved, to the last bit");
                }
            }
        }
    }
    // Nowhere else, or written wrong: as drawn.
    for off in [serde_json::json!({}), serde_json::json!("x"), serde_json::json!({ "out": 0, "up": 0.0 }), serde_json::json!({ "out": 0.1 }), serde_json::json!({ "out": 0.1, "up": "0" }), serde_json::json!({ "out": 0.1, "up": 0, "forward": null })] {
        assert_eq!(held_off(Some(&off), drawn, 1.0, 230.0, 280.0), None, "{off}");
    }
    assert_eq!(held_off(None, drawn, 1.0, 230.0, 280.0), None);
}

#[test]
fn a_hand_is_aimed_carried_and_taken_between_stances_as_on_the_web() {
    use super::reach::{Aim, Stance, Transit, aim_bones, aim_hand, aim_of, carry_hand};
    let oracle = oracle();
    let aims = [(0.3, 0.4, 0.2, 0.0), (-0.2, -0.9, 0.1, 0.6), (0.0, 0.0, 0.0, 0.0), (0.9, 0.5, 0.6, -1.2)];
    for (k, (out, up, forward, swivel)) in aims.into_iter().enumerate() {
        for (j, side) in [1.0, -1.0].into_iter().enumerate() {
            let e = &oracle["aims"][k][j];
            let (du, df) = aim_bones(&Aim { out, up, forward, swivel, hand: None }, side, 230.0, 280.0);
            near3(du, &e["du"], "aim du");
            near3(df, &e["df"], "aim df");
            let back = aim_of(du, df, side, 230.0, 280.0);
            for (name, value) in [("out", back.out), ("up", back.up), ("forward", back.forward), ("swivel", back.swivel)] {
                near(value, &e["back"][name], &format!("aim {k} {side} {name}"));
            }
        }
    }
    let a = Shape::of(&model(&oracle, "bust"), 0.0, 0.0);
    let hand: Vec<V3> = Motion::new(&a, false, 0.0, false, None, 0.0).key_pose(1, a.rest.s).hand.iter().map(|q| [q[0] - 300.0, q[1] - 470.0, q[2]]).collect();
    let cases = [([0.2, -0.9, 0.1], [0.7, 0.1, 0.3], 0.4, 0.0), ([0.2, -0.9, 0.1], [-0.3, 0.8, -0.2], -0.3, 5.9), ([0.0, 0.0, 1.0], [0.0, 0.0, 1.0], 0.2, 0.3)];
    for (k, (drawn, df, depth, turned)) in cases.into_iter().enumerate() {
        let (h, t) = aim_hand(&hand, drawn, df, depth, turned);
        near(t, &oracle["aimHand"][k]["turned"], "aim hand turn");
        for (j, p) in h.iter().enumerate() {
            near3(*p, &oracle["aimHand"][k]["hand"][j], "aim hand");
        }
    }
    for (j, p) in carry_hand(&hand, [0.2, -0.9, 0.1], [-0.6, 0.5, 0.4], 0.5).iter().enumerate() {
        near3(*p, &oracle["carryHand"][j], "carry hand");
    }
    let stance = |du: V3, df: V3, hanging: f64, hand_rest: f64| Stance {
        du: super::math::norm(du),
        df: super::math::norm(df),
        upper: 230.0 + hanging * 10.0,
        fore: 280.0 - hanging * 20.0,
        hand: hand.iter().map(|q| [q[0] * (1.0 + hanging), q[1], q[2]]).collect(),
        hand_rest,
        hanging,
    };
    let stances = [stance([0.1, 1.0, 0.05], [0.0, 1.0, 0.1], 1.0, 1.0), stance([-0.6, -0.2, 0.5], [0.1, -0.9, 0.3], 0.0, 0.0), stance([0.7, 0.3, -0.2], [-0.2, -0.7, 0.6], 0.0, 0.2)];
    for (n, hand_in_time) in [false, true].into_iter().enumerate() {
        let mut transit = Transit::default();
        transit.hand_in_time = hand_in_time;
        let mut wanted = &stances[0];
        for i in 0..120 {
            for (at, to) in [(10, 1), (30, 2), (70, 0)] {
                if i == at {
                    wanted = &stances[to];
                    transit.retarget(wanted);
                }
            }
            let now = transit.pose(wanted, 1.0 / 60.0);
            if i % 3 != 0 {
                continue;
            }
            let e = &oracle["transit"][n][i / 3];
            let what = format!("transit {hand_in_time} {i}");
            near3(now.du, &e["du"], &what);
            near3(now.df, &e["df"], &what);
            near(now.upper, &e["upper"], &what);
            near(now.fore, &e["fore"], &what);
            near(now.hand_rest, &e["handRest"], &what);
            near(now.hanging, &e["hanging"], &what);
            near(transit.left(), &e["left"], &what);
            assert_eq!(transit.idle(), e["idle"] == true, "{what}");
            for (j, p) in now.hand.iter().enumerate() {
                near3(*p, &e["hand"][j], &what);
            }
        }
    }
}

#[test]
fn a_share_or_a_step_that_is_nan_stays_nan_as_on_the_web() {
    // `arm3DTurnWear`, `arm3DMixedWear` as the web gives them (`Math.max`/`Math.min` keep NaN, as `f64::max`/`min` do
    // not): read off the TypeScript functions.
    use super::look::{Wear, mixed_wear, turn_wear};
    let same = |ours: &[f64], web: &[f64]| ours.len() == web.len() && ours.iter().zip(web).all(|(a, b)| a == b || (a.is_nan() && b.is_nan()));
    let nan = f64::NAN;
    assert!(same(&turn_wear(&[0.2, 0.8], 0, nan), &[nan, nan]));
    assert!(same(&turn_wear(&[nan, 0.8], 0, 0.1), &[nan, 0.0]));
    assert!(same(&turn_wear(&[0.2, nan], 0, 0.1), &[0.30000000000000004, nan]));
    let wears = [Wear { radius: vec![10.0, 9.0, 8.0, 7.0], rest_end: 0.4, fore_shift: None, ink: 0.2 }, Wear { radius: vec![12.0, 11.0, 9.0, 8.0], rest_end: 0.5, fore_shift: None, ink: 0.4 }];
    // A share that is NaN leaves the sum NaN: the shown gesture's own.
    let w = mixed_wear(&wears, &[nan, 0.5], 0, 1, 0.0);
    assert!(same(&w.radius, &wears[0].radius) && w.rest_end == 0.4 && w.ink == 0.2, "{w:?}");
    let w = mixed_wear(&wears, &[0.5, 0.5], 0, 1, nan);
    assert!(w.radius.iter().all(|r| r.is_nan()) && w.rest_end.is_nan() && w.ink.is_nan(), "{w:?}");
}

#[test]
fn one_look_wears_and_swings_are_the_webs() {
    use super::look::{Wear, draped, in_look, mixed_wear, one_look, one_sleeve, swung, turn_wear, wear_drawn};
    let oracle = oracle();
    let (bust, figure) = (model(&oracle, "bust"), model(&oracle, "figure"));
    let third = ArmModel {
        radius: bust.radius.iter().map(|r| r + 3.0).collect(),
        fingers: vec![0.0, 9.0, 7.0, 8.0, 6.0],
        hidden_fingers: vec![0, 2],
        finger_profile: vec![vec![1.0], vec![2.0], vec![3.0], vec![4.0], vec![5.0]],
        key_profile: vec![vec![6.0], vec![7.0]],
        rest_end: 0.5,
        cuff: 0.7,
        ..bust.clone()
    };
    let point = ArmModel { hidden_fingers: vec![0], ..bust.clone() };
    let wave = ArmModel { cuff: 0.3, key_profile: vec![vec![1.0, 2.0]], ..figure.clone() };
    let looks = [one_look(&[("chin", &third), ("chest", &bust), ("point", &point)]), one_look(&[("chin", &figure), ("wave", &wave)]), one_look(&[("chin", &figure), ("wave", &bust)])];
    for (k, look) in looks.iter().enumerate() {
        let e = &oracle["looks"][k];
        let Some((lead, look, is_bust)) = look else {
            assert!(e.is_null(), "look {k}");
            continue;
        };
        assert_eq!((*lead as u64, *is_bust), (e["lead"].as_u64().unwrap(), e["bust"] == true), "look {k}");
        let l = &e["look"];
        assert!(same(&serde_json::to_value(&look.fingers).unwrap(), &l["fingers"]), "look {k} fingers");
        assert!(same(&serde_json::to_value(&look.finger_profile).unwrap(), &l["fingerProfile"]), "look {k} finger profile");
        assert!(same(&serde_json::to_value(&look.key_profile).unwrap(), &l["keyProfile"]), "look {k} key profile");
        assert!(same(&serde_json::to_value(&look.hidden_fingers).unwrap(), &l["hiddenFingers"]), "look {k} hidden");
        near(look.cuff, &l["cuff"], "look cuff");
        near(look.rest_end, &l["restEnd"], "look rest end");
    }
    let shaped = Shape::of(&ArmModel { drawn_radius: Some(bust.radius.clone()), short_sleeve: Some(0.3), rest_band: Some([0.1, 0.2]), ..bust.clone() }, 5.0, 7.0);
    let worn = in_look(&shaped, &looks[0].as_ref().unwrap().1);
    let e = &oracle["inLook"];
    assert!(worn.drawn_radius.is_none() && worn.short_sleeve.is_none() && worn.rest_band.is_none() && e["drawnRadius"].is_null() && e["shortSleeve"].is_null());
    near3(worn.rest.s, &e["rest"]["s"], "in look keeps its bones");
    assert!(same(&serde_json::to_value(&worn.fingers).unwrap(), &e["fingers"]));
    for (k, (shares, to, step)) in [(vec![0.2, 0.5, 0.3], 0, 0.3), (vec![1.0, 0.0, 0.0], 2, 0.5), (vec![0.2, 0.8], 1, 0.9)].into_iter().enumerate() {
        for (i, s) in turn_wear(&shares, to, step).iter().enumerate() {
            near(*s, &oracle["turnWear"][k][i], "turn wear");
        }
    }
    let wears = [Wear { radius: vec![10.0, 9.0, 8.0, 7.0], rest_end: 0.4, fore_shift: None, ink: 0.2 }, Wear { radius: vec![12.0, 11.0, 9.0, 8.0], rest_end: 0.5, fore_shift: None, ink: 0.4 }, Wear { radius: vec![8.0, 7.0], rest_end: 0.6, fore_shift: None, ink: 0.1 }];
    for (k, (shares, of, lead, hung)) in [(vec![0.3, 0.7, 0.4], 0, 1, 0.25), (vec![0.0, 0.0, 1.0], 0, 1, 0.0), (vec![0.6, 0.4, 0.0], 1, 0, 1.0)].into_iter().enumerate() {
        let w = mixed_wear(&wears, &shares, of, lead, hung);
        let e = &oracle["mixedWear"][k];
        near(w.rest_end, &e["restEnd"], "mixed rest end");
        near(w.ink, &e["ink"], "mixed ink");
        for (i, r) in w.radius.iter().enumerate() {
            near(*r, &e["radius"][i], "mixed radius");
        }
    }
    let aside = [
        Wear { fore_shift: Some(vec![0.0, -6.0]), ..wears[0].clone() },
        wears[1].clone(),
        Wear { radius: vec![13.0, 12.0, 9.0, 7.0], fore_shift: Some(vec![0.0, 4.0]), rest_end: 0.3, ink: 0.3 },
    ];
    for (k, (shares, of, lead, hung)) in [([0.3, 0.5, 0.4], 0, 1, 0.25), ([0.0, 1.0, 0.0], 1, 0, 0.6), ([0.0, 0.0, 1.0], 2, 1, 0.0), ([0.0, 0.0, 0.0], 1, 2, 0.5)].into_iter().enumerate() {
        let w = mixed_wear(&aside, &shares, of, lead, hung);
        let e = &oracle["mixedAside"][k];
        near(w.rest_end, &e["restEnd"], "mixed rest end, a sleeve aside");
        for (i, s) in w.fore_shift.expect("one of them is off its bone").iter().enumerate() {
            near(*s, &e["foreShift"][i], "mixed aside");
        }
    }
    assert!(mixed_wear(&wears, &[0.5, 0.5, 0.0], 0, 1, 0.4).fore_shift.is_none(), "none of them off its bone");
    let drawn_cases: [(Vec<f64>, usize, i64, f64); 6] =
        [(vec![0.5, 0.5, 0.0], 0, 1, 0.3), (vec![0.45, 0.55, 0.0], 1, 0, 0.0), (vec![0.1, 0.3, 0.6], 2, 0, 0.5), (vec![0.0, 1.0, 0.0], 0, -1, 1.0), (vec![1.0, 0.0, 0.0], 0, 0, 0.4), (vec![0.2, 0.2, 0.6], 1, 2, 0.0)];
    for (k, (shares, drawn, lead, hung)) in drawn_cases.into_iter().enumerate() {
        let (other, led) = wear_drawn(&shares, drawn, usize::try_from(lead).ok(), hung);
        let e = &oracle["wearDrawn"][k];
        near(led, &e["lead"], "wear drawn lead");
        match other {
            None => assert!(e["other"].is_null(), "wear drawn {k}"),
            Some((of, much)) => {
                assert_eq!(of as u64, e["other"][0].as_u64().unwrap(), "wear drawn {k}");
                near(much, &e["other"][1], "wear drawn much");
            }
        }
    }
    let shaved = ArmModel { radius: bust.radius.iter().enumerate().map(|(i, r)| r - (i % 3) as f64).collect(), ..bust.clone() };
    for (k, m) in one_sleeve(&[bust.clone(), third, shaved]).iter().enumerate() {
        for (i, r) in m.radius.iter().enumerate() {
            near(*r, &oracle["oneSleeve"][k][i], "one sleeve");
        }
    }
    let a = Shape::of(&bust, 0.0, 0.0);
    let posed = Motion::new(&a, false, 0.0, false, None, 0.0).key_pose(1, a.rest.s);
    near_pose(&swung(&posed, 0.2, -0.4, 0.3), &oracle["swung"], "swung");
    near_pose(&draped(&posed, 0.1, -0.25), &oracle["draped"], "draped");
}

/// A mesh as the fixture sums it up: counts, sums weighted `1 + i % 7` and every 211th vertex.
#[track_caller]
fn same_mesh(m: &super::mesh::Mesh, e: &Value, what: &str) {
    let sum = |a: &[f64]| a.iter().enumerate().map(|(i, x)| x * (1 + i % 7) as f64).sum::<f64>();
    let close = |a: f64, b: &Value, part: &str| {
        let b = b.as_f64().unwrap_or_else(|| panic!("{what} {part}: {b}"));
        assert!((a - b).abs() <= 1e-8 * b.abs() + 1e-6, "{what} {part}: {a} against {b}");
    };
    assert_eq!(m.pos.len() / 3, e["n"].as_u64().unwrap() as usize, "{what} vertices");
    assert_eq!(m.idx.len(), e["idx"].as_u64().unwrap() as usize, "{what} indices");
    close(sum(&m.idx.iter().map(|i| *i as f64).collect::<Vec<_>>()), &e["idxSum"], "idx");
    close(sum(&m.pos), &e["pos"], "pos");
    close(sum(&m.nrm), &e["nrm"], "nrm");
    close(sum(&m.uv), &e["uv"], "uv");
    for (name, part) in [("along", &m.along), ("tip", &m.tip), ("part", &m.part), ("face", &m.face), ("own", &m.own)] {
        match part {
            Some(part) => close(sum(part), &e[name], name),
            None => assert!(e[name].is_null(), "{what} {name}"),
        }
    }
    for (name, value) in [("gained", m.gained), ("tubes", m.tubes), ("elbow", m.elbow)] {
        assert_eq!(value.map(|v| v as u64), e[name].as_u64(), "{what} {name}");
    }
    match m.twist {
        Some(t) => close(t, &e["twist"], "twist"),
        None => assert!(e["twist"].is_null(), "{what} twist"),
    }
    for (k, p) in e["pick"].as_array().unwrap().iter().enumerate() {
        near3(m.vertex(k * 211), p, &format!("{what} vertex {}", k * 211));
    }
    for (k, uv) in e["pickUv"].as_array().unwrap().iter().enumerate() {
        near(m.uv[k * 211 * 2], &uv[0], &format!("{what} uv {}", k * 211));
        near(m.uv[k * 211 * 2 + 1], &uv[1], &format!("{what} uv {}", k * 211));
    }
}

/// `out.away`: a bust's arm on its way up, by how much of the way it has come, how exactly it is held, how far it hangs and how its hand is
/// turned by itself; a figure's, never.
#[test]
fn how_far_an_arm_is_from_its_drawing_is_as_on_the_web() {
    let oracle = oracle();
    for (m, name) in ["bust", "figure"].into_iter().enumerate() {
        let shape = Shape::of(&ArmModel::read(&oracle["models"][name]).unwrap(), 100.0, 50.0);
        let motion = Motion::new(&shape, false, 0.0, false, None, 0.0);
        let (hung, raised) = (motion.key_pose(0, shape.rest.s), motion.key_pose(1, shape.rest.s));
        let steps: [(f64, f64, f64, f64); 7] = [(0.0, 0.0, 1.0, 0.0), (0.1, 0.0, 0.95, 0.0), (0.6, 0.0, 0.0, 0.0), (0.8, 0.1, 0.05, 0.6), (0.8, 0.1, 0.0, -0.65), (0.9, 0.3, 0.0, 0.7), (1.0, 1.0, 0.0, 0.0)];
        for (i, (k, exact, hanging, turn)) in steps.into_iter().enumerate() {
            let on = |a: V3, b: V3| [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k, a[2] + (b[2] - a[2]) * k];
            let hand: Vec<V3> = hung.hand.iter().zip(&raised.hand).map(|(a, b)| on(*a, *b)).collect();
            let (cos, sin, at) = (turn.cos(), turn.sin(), hand[0]);
            let turned = |[x, y, z]: V3| [at[0] + cos * (x - at[0]) - sin * (y - at[1]), at[1] + sin * (x - at[0]) + cos * (y - at[1]), z];
            let pose = Pose { s: on(hung.s, raised.s), e: on(hung.e, raised.e), w: on(hung.w, raised.w), hand: hand.iter().map(|q| turned(*q)).collect() };
            let away = super::view::away(&shape, &raised.hand, &pose, exact, hanging);
            near(away[0], &oracle["away"][m][i][0], &format!("{name} {i} hand"));
            near(away[1], &oracle["away"][m][i][1], &format!("{name} {i} forearm"));
        }
    }
}

/// How far off its bone the oracle's shifted sleeves lie.
const SHIFT: [f64; 12] = [0.0, -4.0, -13.0, -20.0, -22.0, -24.0, -25.0, -26.0, -28.0, -29.0, -30.0, -14.0];

#[test]
fn a_sleeve_off_its_bone_is_touched_where_it_lies() {
    use super::touch::{Part, touched};
    let oracle = oracle();
    for (m, name) in ["bust", "shifted", "shiftedBare"].into_iter().enumerate() {
        let shape = Shape::of(&ArmModel::read(&oracle["meshModels"][name]).unwrap(), 100.0, 50.0);
        let pose = Motion::new(&shape, false, 0.0, false, None, 0.0).key_pose(1, shape.rest.s);
        for (k, rest) in [0.0, 0.4].into_iter().enumerate() {
            let got: String = (0..27 * 23)
                .map(|i| match touched(&shape, &pose, [220.0 + (i % 27) as f64 * 12.0, 480.0 + (i / 27) as f64 * 14.0], rest) {
                    Some(Part::Fore) => 'f',
                    Some(Part::Upper) => 'u',
                    None => '-',
                })
                .collect();
            assert_eq!(got, oracle["touched"][m][k].as_str().unwrap(), "{name} at {rest}");
        }
    }
}

#[test]
fn a_sleeve_off_its_bone_is_read_as_the_web_checks_it() {
    let model = &oracle()["meshModels"]["shifted"];
    let with = |shift: Value| {
        let mut m = model.clone();
        m["foreShift"] = shift;
        ArmModel::read(&m).is_some()
    };
    assert!(with(json!(SHIFT)));
    for bad in [json!(null), json!([]), json!(SHIFT[..11]), json!(SHIFT.map(|s| s + 1.0)), json!(SHIFT.map(|s| s.to_string())), json!(3)] {
        assert!(!with(bad.clone()), "{bad}");
    }
}

#[test]
fn a_sleeve_drawn_wider_of_other_lengths_reads_as_no_model() {
    let model = &oracle()["meshModels"]["shifted"];
    let with = |drawn: Value| {
        let mut m = model.clone();
        m["drawnRadius"] = drawn;
        ArmModel::read(&m).is_some()
    };
    assert!(with(model["radius"].clone()));
    for bad in [json!([]), json!([5]), json!([5, 5])] {
        assert!(!with(bad.clone()), "{bad}");
    }
}

#[test]
fn every_kind_of_arm_is_meshed_as_on_the_web() {
    use super::mesh::{cap_reach, hand_mesh, keep_whole, palm_as_modelled, shoulder_is_bare, sleeve_mesh, wrist_mesh};
    let oracle = oracle();
    for name in ["bust", "figure", "short", "worn", "bare", "lined", "shifted", "shiftedBare", "shiftedFigure", "palmed"] {
        let model = ArmModel::read(&oracle["meshModels"][name]).unwrap_or_else(|| panic!("{name} reads"));
        let mut shape = Shape::of(&model, 100.0, 50.0);
        shape.worn = name == "worn";
        let mut motion = { let out = if shape.rest_fore.is_none() { 0.0 } else { -1.0 }; Motion::new(&shape, false, out, false, None, out) };
        let mut poses = vec![motion.key_pose(0, shape.rest.s), motion.key_pose(1, shape.rest.s)];
        for i in 0..40 {
            motion.wanted = true;
            motion.step(i as f64 / 60.0);
        }
        poses.push(motion.pose(shape.rest.s));
        near(cap_reach(&shape), &oracle["meshes"][format!("{name}Cap")], "cap reach");
        // On its way to another gesture's cuff, a bare forearm's place in the picture is where it lies at the drawn pose.
        for cuff in [1.0, 0.59, 0.15] {
            let (part_way, raised) = (Shape { cuff, ..shape.clone() }, &poses[1]);
            let wrist = wrist_mesh(&part_way, raised, 0.0);
            let anew = |bare| super::view::wrist_pic_anew(&part_way, &raised.hand, [raised.e, raised.w], [100.0, 200.0, 1.0 / 400.0, 1.0 / 500.0], bare);
            let (pic, wt) = anew(super::mesh::wrist_bare(&part_way, raised, 0.0));
            assert!(pic.len() == wrist.pos.len() / 3 * 2 && wt.len() * 2 == pic.len() && wt.iter().any(|w| *w > 0.9), "{name} cuff {cuff}");
            for (p, q) in wrist.pos.chunks(3).zip(pic.chunks(2)) {
                assert!((f64::from(q[0]) - (p[0] - 100.0) / 400.0).abs() < 1e-6 && (f64::from(q[1]) - (p[1] - 200.0) / 500.0).abs() < 1e-6, "{name} cuff {cuff}: {q:?} for {p:?}");
            }
            // Of as many rings as it is told, though it is drawn with others.
            for pose in &poses {
                for rest in [0.4, 0.0] {
                    let bare = super::mesh::wrist_bare(&part_way, pose, rest);
                    assert_eq!(anew(bare).1.len(), wrist_mesh(&part_way, pose, rest).pos.len() / 3, "{name} cuff {cuff} at {rest}");
                }
            }
        }
        for (k, pose) in poses.iter().enumerate() {
            let e = &oracle["meshes"][name][k];
            for (j, rest) in [1.0, 0.4, 0.0].into_iter().enumerate() {
                same_mesh(&sleeve_mesh(&shape, pose, rest, 1.3, (k == 2).then_some(0.4)), &e["sleeve"][j], &format!("{name} pose {k} sleeve at {rest}"));
            }
            for (j, rest) in [1.0, 0.0].into_iter().enumerate() {
                same_mesh(&wrist_mesh(&shape, pose, rest), &e["wrist"][j], &format!("{name} pose {k} wrist at {rest}"));
            }
            let palm = palm_as_modelled(&pose.hand, model.palm_outline.as_deref());
            match &palm {
                None => assert!(e["palm"].is_null(), "{name} palm"),
                Some(palm) => {
                    for (i, p) in palm.iter().enumerate() {
                        near(p[0], &e["palm"][i][0], "palm");
                        near(p[1], &e["palm"][i][1], "palm");
                    }
                }
            }
            same_mesh(&hand_mesh(&shape, pose, palm.as_deref(), None), &e["hand"], &format!("{name} pose {k} hand"));
            // Between gestures, the palm drawn on the raised hand.
            let raised = &poses[1].hand;
            let drawn_palm = palm_as_modelled(raised, model.palm_outline.as_deref());
            for (j, amount) in [0.4, 1.0].into_iter().enumerate() {
                same_mesh(&hand_mesh(&shape, pose, drawn_palm.as_deref(), Some((raised, amount))), &e["between"][j], &format!("{name} pose {k} hand {amount} between"));
            }
            let squeezed = Pose { hand: squeezed(&pose.hand), ..pose.clone() };
            same_mesh(&hand_mesh(&shape, &squeezed, drawn_palm.as_deref(), Some((raised, 0.7))), &e["squeezed"], &format!("{name} pose {k} hand squeezed"));
        }
    }
    let w = 40;
    let mut pixels = vec![0u8; w * w * 4];
    for y in 0..w {
        for x in 0..w {
            if (x > 5 && x < 25 && y > 5 && y < 30) || (x == 35 && y == 35) || (x > 30 && x < 34 && y < 3) {
                pixels[(y * w + x) * 4 + 3] = 255;
            }
        }
    }
    keep_whole(&mut pixels, w, w, 0.05);
    let kept: String = (0..w * w).map(|i| pixels[i * 4 + 3].to_string()).collect();
    assert_eq!(kept, oracle["keepWhole"].as_str().unwrap());
    for (k, (cx, cy, r)) in [(15.0, 20.0, 8.0), (15.0, 6.0, 4.0), (3.0, 3.0, 2.0), (30.0, 38.0, 12.0)].into_iter().enumerate() {
        assert_eq!(shoulder_is_bare(&pixels, w, w, cx, cy, r), oracle["shoulders"][k] == true, "shoulder {k}");
    }
}

fn unhex(v: &Value) -> Vec<u8> {
    let s = v.as_str().unwrap();
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}

#[track_caller]
fn same_pixels(a: &[u8], b: &Value, what: &str) {
    let b = unhex(b);
    assert_eq!(a.len(), b.len(), "{what} size");
    if let Some(i) = a.iter().zip(&b).position(|(x, y)| x != y) {
        panic!("{what}: byte {i} (pixel {}, channel {}) {} against {}", i / 4, i % 4, a[i], b[i]);
    }
}

#[test]
fn a_held_arm_is_cut_away_under_an_elbow_a_few_pixels_off_the_foot_and_has_no_outline_along_it() {
    use super::prepare::{Rect, ground_clip};
    let cut_all = |rings: &[Vec<[f64; 2]>]| {
        let clear = |rect: Rect| vec![0u8; (rect.w * rect.h) as usize * 4];
        ground_clip(rings, [30.0, 20.0], [30.0, 60.0], [30.0, 20.0], 40.0, 6.0, &clear, false, None).unwrap()
    };
    let cut = |ring: Vec<[f64; 2]>| cut_all(&[ring]);
    let clip = |elbow: f64| cut(vec![[0.0, 0.0], [20.0, 0.0], [20.0, elbow], [40.0, elbow], [40.0, 0.0], [60.0, 0.0], [60.0, 80.0], [0.0, 80.0]]);
    let (pixels, rect) = clip(73.0);
    let at = |x: usize, y: usize| [pixels[(y * 60 + x) * 4], pixels[(y * 60 + x) * 4 + 1]];
    assert!((rect.x, rect.y, rect.w, rect.h) == (0.0, 0.0, 60.0, 80.0));
    assert!(at(30, 79)[0] > 200, "{:?}", at(30, 79));
    assert_eq!(at(30, 60), [0, 0], "the arm itself");
    for y in 60..80 {
        assert_eq!(at(6, y), [255, 0], "beside it, {y}");
    }
    // Down to the foot, the elbow has no ground under it.
    let (whole, _) = clip(80.0);
    for y in 60..80 {
        assert_eq!(whole[(y * 60 + 30) * 4], 0, "{y}");
    }
    // What comes to the foot aslant keeps its slant, coming in as going out.
    let slant = vec![[0.0, 0.0], [10.0, 0.0], [50.0, 80.0], [0.0, 80.0]];
    let (out, _) = cut(slant.clone());
    assert!(out[(60 * 50 + 33) * 4] > 200, "{}", out[(60 * 50 + 33) * 4]);
    assert!(cut(slant.into_iter().rev().collect()).0 == out, "whichever way round it is drawn");
    let (into, _) = cut(vec![[0.0, 0.0], [50.0, 0.0], [10.0, 80.0], [0.0, 80.0]]);
    assert_eq!(into[(75 * 50 + 17) * 4..(75 * 50 + 17) * 4 + 2], [0, 0]);
    // A nick at the foot, its outline as wide as it, is no dark speck.
    let (nicked, _) = cut_all(&[vec![[0.0, 0.0], [20.0, 0.0], [20.0, 80.0], [0.0, 80.0]], vec![[34.0, 70.0], [42.0, 80.0], [34.0, 80.0]], vec![[70.0, 0.0], [80.0, 0.0], [80.0, 80.0], [70.0, 80.0]]]);
    for y in 60..80 {
        for x in 32..46 {
            assert_eq!(nicked[(y * 80 + x) * 4..(y * 80 + x) * 4 + 2], [0, 0], "{x} {y}");
        }
    }
}

#[test]
fn a_bare_forearm_takes_no_colour_from_where_neither_picture_has_any() {
    use super::prepare::{PortraitOn, split};
    let model = model(&oracle(), "bust");
    let (w, h, x, y) = (480, 760, 200, 480);
    // The gesture drew nothing there, and the portrait ends at the forearm's middle.
    let none = vec![0u8; w * h * 4];
    let mut whole = none.clone();
    for (i, p) in whole.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        if i % w >= x {
            *p = [200, 150, 140, if i % w == x + 4 { 128 } else { 255 }];
        }
    }
    let hand = split(&none, w, h, &model, 1.0, &PortraitOn { whole: &whole, arm: &none, near: &none }, false).hand;
    let at = |column: usize| &hand[(y * w + column) * 4..][..4];
    assert_eq!(at(x + 6), [200, 150, 140, 255]);
    assert_eq!(at(x + 4), [200, 150, 140, 128], "half there, half taken");
    assert_eq!(at(x - 4), [0, 0, 0, 0]);
}

#[test]
fn a_hand_painted_away_in_its_arms_picture_is_whole_all_the_same_in_its_skin() {
    use super::prepare::{PortraitOn, split};
    let mut model = model(&oracle(), "bust");
    let (x, y) = (model.hand[0][0].round(), model.hand[0][1].round());
    model.hand_outline = vec![vec![[x - 20.0, y - 20.0], [x + 20.0, y - 20.0], [x + 20.0, y + 20.0], [x - 20.0, y + 20.0]]];
    model.skin = [240.0, 210.0, 200.0];
    let (w, h, x, y) = (480, 760, x as usize, y as usize);
    let none = vec![0u8; w * h * 4];
    let on = PortraitOn { whole: &none, arm: &none, near: &none };
    let made = split(&none, w, h, &model, 1.0, &on, false);
    let at = |from: &[u8], x: usize| <[u8; 4]>::try_from(&from[(y * w + x) * 4..][..4]).unwrap();
    assert_eq!(at(&made.hand, x), [240, 210, 200, 255]);
    assert_eq!(at(&made.arm, x), [0; 4], "no cloth of it");
    // Along its outline, which can take in what is no hand, only what was drawn.
    assert_eq!(at(&made.hand, x + 19)[3], 0);
    // Half drawn, it is that over its skin.
    let drawn = [90u8, 80, 70, 128].repeat(w * h);
    assert_eq!(at(&split(&drawn, w, h, &model, 1.0, &on, false).hand, x), [165, 145, 135, 255]);
}

#[test]
fn a_hand_painted_away_in_its_own_whole_picture_is_made_good_in_its_skin() {
    let mut model = model(&oracle(), "bust");
    model.hand_outline = vec![vec![[40.0, 50.0], [80.0, 50.0], [80.0, 90.0], [40.0, 90.0]]];
    model.skin = [240.0, 210.0, 200.0];
    // The picture's corner at (30, 40) of the gesture's layer, two pixels to a unit.
    let (w, h) = (120, 120);
    let mut pixels = [90u8, 80, 70, 255].repeat(w * h);
    let whole = pixels.clone();
    super::prepare::whole_hand(&mut pixels, w, h, &model, 2.0, [30.0, 40.0]);
    assert!(pixels == whole);
    for (x, a) in [(60, 0), (62, 128), (24, 0), (10, 0)] {
        pixels[(60 * w + x) * 4 + 3] = a;
    }
    super::prepare::whole_hand(&mut pixels, w, h, &model, 2.0, [30.0, 40.0]);
    let at = |x: usize| <[u8; 4]>::try_from(&pixels[(60 * w + x) * 4..][..4]).unwrap();
    assert_eq!(at(60), [240, 210, 200, 255]);
    assert_eq!(at(62), [165, 145, 135, 255]);
    assert_eq!(at(24)[3], 0, "along its outline, which can take in what is no hand");
    assert_eq!(at(10)[3], 0, "beside the hand");
}

#[test]
fn what_a_hands_outline_bit_off_it_is_given_back_and_what_only_lies_beside_it_is_not() {
    let mut model = model(&oracle(), "bust");
    (model.skin, model.shade) = ([240.0, 210.0, 200.0], [200.0, 150.0, 145.0]);
    let (w, h, fw, fh) = (100, 100, 140, 120);
    // The gesture's layer at (20, 10) of the whole hand's picture: `[x0, y0, x1, y1]`, there and on the layer.
    let paint = |on: &mut [u8], width: usize, [x0, y0, x1, y1]: [usize; 4], c: [u8; 4]| {
        for y in y0..y1 {
            for x in x0..x1 {
                on[(y * width + x) * 4..][..4].copy_from_slice(&c);
            }
        }
    };
    let on_full = |[x0, y0, x1, y1]: [usize; 4]| [x0 + 20, y0 + 10, x1 + 20, y1 + 10];
    let (skin, shade, line, none) = ([240, 210, 200, 255], [200, 150, 145, 255], [110, 60, 55, 255], [0; 4]);
    let mut full = [120u8, 90, 200, 255].repeat(fw * fh);
    let mut hand = vec![0u8; w * h * 4];
    paint(&mut full, fw, on_full([20, 20, 80, 80]), skin);
    paint(&mut hand, w, [20, 20, 80, 80], skin);
    // A knuckle, its line outside it, and a hole in the palm's shadow.
    paint(&mut full, fw, on_full([80, 28, 82, 40]), line);
    paint(&mut hand, w, [70, 30, 80, 38], none);
    paint(&mut full, fw, on_full([40, 50, 48, 58]), shade);
    paint(&mut hand, w, [40, 50, 48, 58], none);
    // (The soft edge of the cut, in another colour.)
    paint(&mut hand, w, [69, 33, 70, 34], [90, 90, 90, 200]);
    // (A crease of the cloth behind that ends at its line.)
    paint(&mut full, fw, on_full([82, 34, 90, 35]), [100, 85, 85, 255]);
    // White cloth between the fingers, a neck running off the picture, a cheek the hand touches, and below the wrist.
    paint(&mut full, fw, on_full([55, 50, 60, 55]), [252, 252, 252, 255]);
    paint(&mut hand, w, [55, 50, 60, 55], none);
    paint(&mut full, fw, [0, 30, 40, 70], skin);
    paint(&mut full, fw, on_full([80, 45, 90, 55]), skin);
    paint(&mut hand, w, [45, 73, 50, 78], none);
    let before = hand.clone();
    let map = [20.0 / fw as f64, 10.0 / fh as f64, w as f64 / fw as f64, h as f64 / fh as f64];
    let full = super::prepare::WholeHand { pixels: full, w: fw, h: fh, map };
    super::prepare::mend_hand(&mut hand, [w, h], &full, &model, [50.0, 75.0], [50.0, 35.0]);
    let at = |x: usize, y: usize| <[u8; 4]>::try_from(&hand[(y * w + x) * 4..][..4]).unwrap();
    assert_eq!(at(75, 33), skin);
    assert_eq!(at(81, 33), line, "its line with it");
    assert_eq!(at(69, 33), skin, "and the soft edge there was");
    assert_eq!(at(43, 53), shade);
    let changed = hand.as_chunks::<4>().0.iter().zip(before.as_chunks::<4>().0).filter(|(a, b)| a != b).count();
    assert_eq!(changed, 10 * 8 + 2 * 12 + 1 + 8 * 8, "nothing else");
}

#[test]
fn a_knuckle_given_back_at_the_edge_of_its_drawing_has_the_light_and_the_line_along_it() {
    let mut model = model(&oracle(), "bust");
    (model.skin, model.shade) = ([240.0, 210.0, 200.0], [200.0, 150.0, 145.0]);
    let (w, h) = (100, 100);
    let paint = |on: &mut [u8], [x0, y0, x1, y1]: [usize; 4], c: [u8; 4]| {
        for y in y0..y1 {
            for x in x0..x1 {
                on[(y * w + x) * 4..][..4].copy_from_slice(&c);
            }
        }
    };
    let (skin, light, line, none) = ([240, 210, 200, 255], [255, 254, 255, 255], [110, 60, 55, 255], [0; 4]);
    let soft = |a: u8| [110, 60, 55, a];
    let mut full = vec![0u8; w * h * 4];
    paint(&mut full, [20, 20, 80, 80], skin);
    let mut hand = full.clone();
    paint(&mut hand, [70, 30, 80, 44], none);
    paint(&mut full, [80, 28, 82, 38], light);
    paint(&mut full, [82, 28, 83, 38], line);
    paint(&mut full, [83, 28, 84, 38], soft(172));
    paint(&mut full, [84, 28, 85, 38], soft(52));
    paint(&mut full, [85, 28, 86, 38], [0, 0, 0, 1]);
    // White cloth, which runs on a little further; and on her other side a lock of blue hair, and gauze past it.
    paint(&mut full, [80, 38, 87, 60], light);
    paint(&mut hand, [20, 30, 30, 44], none);
    paint(&mut full, [17, 28, 20, 38], [150, 170, 240, 255]);
    paint(&mut full, [10, 38, 20, 46], [255, 254, 255, 200]);
    let full = super::prepare::WholeHand { pixels: full, w, h, map: [0.0, 0.0, 1.0, 1.0] };
    super::prepare::mend_hand(&mut hand, [w, h], &full, &model, [50.0, 75.0], [50.0, 35.0]);
    let at = |x: usize, y: usize| <[u8; 4]>::try_from(&hand[(y * w + x) * 4..][..4]).unwrap();
    assert_eq!([75, 80, 81, 82, 83, 84, 85].map(|x| at(x, 33)), [skin, light, light, line, soft(172), soft(52), none]);
    assert_eq!([80, 82, 85].map(|x| at(x, 42)), [none; 3], "the cloth is not the hand's");
    assert_eq!([(25, 33), (19, 33), (18, 33), (19, 41)].map(|(x, y)| at(x, y)), [skin, none, none, none], "nor the hair and the gauze");
}

#[test]
fn how_small_how_near_its_colour_and_how_far_shut_in_by_the_hand_a_patch_must_be_to_be_the_hands() {
    let mut model = model(&oracle(), "bust");
    (model.skin, model.shade) = ([240.0, 210.0, 200.0], [200.0, 150.0, 145.0]);
    let (w, h) = (100, 100);
    let paint = |on: &mut [u8], [x, y, across, down]: [usize; 4], c: [u8; 4]| {
        for v in y..y + down {
            for u in x..x + across {
                on[(v * w + u) * 4..][..4].copy_from_slice(&c);
            }
        }
    };
    let skin = [240, 210, 200, 255];
    let mut full = [120u8, 90, 200, 255].repeat(w * h);
    let mut hand = vec![0u8; w * h * 4];
    paint(&mut full, [15, 5, 85, 90], skin);
    paint(&mut hand, [15, 5, 85, 90], skin);
    // [x, y, w, h], its colour, and whether it is given back. The hand is 40 long: a tenth of its square is 160.
    let patches = [
        ([20, 10, 12, 13], skin, true),
        ([40, 10, 13, 13], skin, false),
        ([20, 30, 2, 1], skin, true),
        ([30, 30, 1, 1], skin, false),
        // To the picture's edge.
        ([94, 10, 6, 6], skin, false),
        // A yellow, a cold white, and what the picture itself has see-through.
        ([20, 40, 6, 6], [240, 230, 160, 255], false),
        ([30, 40, 6, 6], [225, 205, 222, 255], false),
        ([40, 40, 6, 6], [240, 210, 200, 240], false),
        // Ten square, three deep in the hand (18 of the 44 about it are the hand's) and two deep (16).
        ([8, 50, 10, 10], skin, true),
        ([7, 70, 10, 10], skin, false),
    ];
    for (at, colour, _) in patches {
        paint(&mut full, at, colour);
        paint(&mut hand, at, [0; 4]);
    }
    let cut = hand.clone();
    let mut full = super::prepare::WholeHand { pixels: full, w, h, map: [0.0; 4] };
    let nowhere = f64::INFINITY;
    for map in [[-nowhere, 0.0, nowhere, 1.0], [0.0, -nowhere, 1.0, nowhere]] {
        full.map = map;
        super::prepare::mend_hand(&mut hand, [w, h], &full, &model, [50.0, 95.0], [50.0, 55.0]);
    }
    assert!(hand == cut, "a picture that lies nowhere gives nothing");
    full.map = [0.0, 0.0, 1.0, 1.0];
    super::prepare::mend_hand(&mut hand, [w, h], &full, &model, [50.0, 95.0], [50.0, 55.0]);
    assert_eq!(patches.map(|([x, y, ..], _, _)| hand[(y * w + x) * 4 + 3] == 255), patches.map(|(_, _, given)| given));
}

/// Her shoulder before her and her wrist behind her as far as a number goes (a pose a host read may say so): the lift of
/// her forearm overflows and her hand is of no size, and its mesh is made all the same.
#[test]
fn a_hand_of_no_size_is_made_without_failing() {
    use super::mesh::hand_mesh;
    let shape = Shape::of(&ArmModel::read(&oracle()["meshModels"]["palmed"]).expect("a model with its fingers' widths"), 100.0, 50.0);
    let mut pose = Motion::new(&shape, false, 0.0, false, None, 0.0).key_pose(1, shape.rest.s);
    let of = hand_mesh(&shape, &pose, None, None).pos.len();
    (pose.s[2], pose.w) = (1e308, [pose.s[0], pose.s[1], -1e308]);
    let lifted = lift_forearm(&shape, &pose);
    assert!(lifted.hand[0][2].is_infinite());
    assert_eq!(hand_mesh(&shape, &lifted, None, None).pos.len(), of);
}

#[test]
fn the_pictures_the_arm_wears_are_worked_as_on_the_web() {
    use super::mesh::hand_mesh;
    use super::prepare::{PortraitOn, Rect, bare_below_sleeve, cloth_cuff_mouth, cloth_fill, cut_edge, ground_clip, ink, project, ring_fill, split, spread_fill, upper_arm_alone, wrist_tone};
    let oracle = oracle();
    let ring = unhex(&oracle["ringIn"]);
    let mut filled = ring.clone();
    ring_fill(&mut filled, 32, 64, 0);
    same_pixels(&filled, &oracle["ringFill"], "ring fill");
    let mut inset = ring.clone();
    ring_fill(&mut inset, 32, 64, 3);
    same_pixels(&inset, &oracle["ringInset"], "ring fill inset");
    let mut spread = ring.clone();
    spread_fill(&mut spread, 32, 64);
    same_pixels(&spread, &oracle["spreadFill"], "spread fill");
    let mut patch = unhex(&oracle["patchIn"]);
    cloth_fill(&mut patch, &mut unhex(&oracle["patchCloth"]), 32, 64, 5);
    same_pixels(&patch, &oracle["clothFill"], "cloth fill");
    let mut bare = unhex(&oracle["bareIn"]);
    bare_below_sleeve(&mut bare, 24, 50, 0.3, 0.5, &[240.0, 210.0, 196.0], &[210.0, 170.0, 160.0]);
    same_pixels(&bare, &oracle["bareBelow"], "bare below the sleeve");
    let mut cuff = unhex(&oracle["cuffIn"]);
    cloth_cuff_mouth(&mut cuff, 20, 50);
    same_pixels(&cuff, &oracle["cuffMouth"], "cuff mouth");
    let (aw, ah) = (60, 80);
    let input = &oracle["upperIn"];
    let (gesture, portrait, front) = (unhex(&input["gesture"]), unhex(&input["portrait"]), unhex(&input["front"]));
    let arm: Vec<f64> = input["arm"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap() as f32 as f64).collect();
    let mut small = model(&oracle, "bust");
    small.raised = super::model::Joints { shoulder: [30.0, 10.0, 0.0], elbow: [20.0, 40.0, 10.0], wrist: [35.0, 70.0, 20.0] };
    small.radius = small.radius.iter().map(|r| r / 6.0).collect();
    let mut off = small.clone();
    off.raised.wrist[2] = 48.0;
    off.fore_shift = Some(SHIFT.iter().map(|s| s / 6.0).collect());
    for (name, still, small) in [("upper", false, &small), ("upperStill", true, &small), ("upperAside", false, &off), ("upperAsideStill", true, &off)] {
        let u = upper_arm_alone(&gesture, &portrait, &front, aw, ah, small, 1.3, &arm, still);
        let e = &oracle[name];
        same_pixels(&u.over, &e["over"], &format!("{name} over"));
        same_pixels(&u.beside, &e["beside"], &format!("{name} beside"));
        match (&u.fore, &u.fore_front) {
            (Some(fore), Some(fore_front)) => {
                same_pixels(fore, &e["fore"], &format!("{name} fore"));
                same_pixels(fore_front, &e["foreFront"], &format!("{name} fore front"));
            }
            _ => assert!(e["fore"].is_null() && e["foreFront"].is_null()),
        }
    }
    let ground = [vec![[0.0, 0.0], [aw as f64, 0.0], [aw as f64, ah as f64], [0.0, ah as f64]]];
    let on = |at: [f64; 3]| [at[0], at[1]];
    for (k, model) in [&small, &off].into_iter().enumerate() {
        let joints = &model.raised;
        let clear = |rect: Rect| vec![0u8; (rect.w * rect.h) as usize * 4];
        let (cut, _) = ground_clip(&ground, on(joints.shoulder), on(joints.elbow), on(joints.wrist), 40.0, 6.0, &clear, false, Some(model)).unwrap();
        same_pixels(&cut, &oracle["groundAside"][k], &format!("cut away {k}"));
    }
    for (k, name) in ["shifted", "shiftedFigure"].into_iter().enumerate() {
        let shape = Shape::of(&ArmModel::read(&oracle["meshModels"][name]).unwrap(), 100.0, 50.0);
        let raised = Motion::new(&shape, false, 1.0, false, None, 1.0).key_pose(1, shape.rest.s);
        let ((from, to, r), e) = (forearm_over(&shape.radius, shape.fore_shift.as_deref(), &raised), &oracle["overAside"][k]);
        for (got, wanted) in [(from[0], &e["from"][0]), (from[1], &e["from"][1]), (to[0], &e["to"][0]), (to[1], &e["to"][1]), (r, &e["r"])] {
            near(got, wanted, &format!("{name} over"));
        }
    }
    let none = vec![0u8; portrait.len()];
    for (k, model) in [&small, &off].into_iter().enumerate() {
        let model = ArmModel { hand: model.hand.iter().map(|[x, y]| [x / 6.0, y / 6.0]).collect(), ..model.clone() };
        let made = split(&gesture, aw, ah, &model, 1.3, &PortraitOn { whole: &portrait, arm: &none, near: &front }, false);
        same_pixels(&made.arm, &oracle["split"][k], &format!("split {k}"));
    }
    let mut disk = vec![0u8; 200 * 200 * 4];
    for y in 0..200 {
        for x in 0..200 {
            let r = (x as f64 - 100.0).hypot(y as f64 - 100.0);
            if r < 80.0 {
                let c = if r > 74.0 { [120, 110, 105] } else { [200, 180, 170] };
                disk[(y * 200 + x) * 4..][..4].copy_from_slice(&[c[0], c[1], c[2], 255]);
            }
        }
    }
    near(ink(&disk, 200, 200), &oracle["ink"], "ink");
    let sh = Shape::of(&model(&oracle, "bust"), 100.0, 50.0);
    let hand = unhex(&oracle["handIn"]);
    let to_layer = |x: f64, y: f64| [(x - 270.0) / 2.0, (y - 400.0) / 2.0];
    near3(wrist_tone(&hand, aw, ah, &sh, &to_layer), &oracle["wristTone"][0], "wrist tone");
    near3(wrist_tone(&hand, aw, ah, &Shape { rest_fore: Some(200.0), ..sh.clone() }, &to_layer), &oracle["wristTone"][1], "a figure's wrist tone");
    let (a, b): (Vec<[f32; 2]>, Vec<[f32; 2]>) = (vec![[0.0, 10.0], [0.0, 90.0], [50.0, 50.0], [99.8, 40.0]], vec![[100.0, 0.0], [100.0, 100.0], [3.0, 3.0]]);
    let drawn = super::prepare::Picture { pixels: unhex(&oracle["cutEdge"]["alpha"]), width: 12, height: 20, x: 0.0, y: 0.0, w: 12.0, h: 20.0 };
    for (k, (out, height, body)) in [(-1.0, 100.0, 0.0), (1.0, 100.0, 0.0), (1.0, 99.0, 0.0), (-1.0, 100.0, -3.0), (-1.0, 100.0, -4.0)].into_iter().enumerate() {
        let side = cut_edge(&[&a, &b], &drawn, &[&[[body, 50.0]]], out, height);
        let expected: Vec<(usize, usize)> = oracle["cutEdge"]["at"][k].as_array().unwrap().iter().map(|p| (p[0].as_u64().unwrap() as usize, p[1].as_u64().unwrap() as usize)).collect();
        assert_eq!(side, expected, "cut edge {k}");
    }
    let m = hand_mesh(&sh, &Motion::new(&sh, false, 0.0, false, None, 0.0).key_pose(1, sh.rest.s), None, None);
    let (uv, wt) = project(&m, &|x, y| [x / 300.0, y / 500.0]);
    for (k, v) in uv.iter().step_by(37).enumerate() {
        assert!((*v as f64 - oracle["project"]["uv"][k].as_f64().unwrap()).abs() < 1e-6, "project uv {k}");
    }
    for (k, v) in wt.iter().step_by(19).enumerate() {
        assert!((*v as f64 - oracle["project"]["wt"][k].as_f64().unwrap()).abs() < 1e-6, "project weight {k}");
    }
}

#[test]
fn a_cape_on_the_upper_arm_is_cut_meshed_and_moved_as_on_the_web() {
    use super::cloth::{Limb, Sim, cut, mesh, over, pin};
    let oracle = oracle();
    let (cw, ch) = (140usize, 180usize);
    let mut cape = vec![0u8; cw * ch * 4];
    for y in 0..ch {
        for x in 0..cw {
            let (xf, yf) = (x as f64, y as f64);
            let in_cape = y > 20 && y < 120 && xf > 40.0 + yf * 0.1 && xf < 100.0 + yf * 0.2;
            let in_body = x < 45 && y > 30;
            if in_cape || in_body {
                cape[(y * cw + x) * 4 + 3] = if in_cape { 255 } else { 200 };
            }
        }
    }
    let piece = cut(&cape, cw, ch, [60.0, 30.0], [70.0, 110.0], 14.0, 1.0).expect("a cape is cut");
    same_pixels(&piece.piece, &oracle["clothCut"]["piece"], "cloth piece");
    same_pixels(&piece.seam, &oracle["clothCut"]["seam"], "cloth seam");
    let bx: Vec<u64> = oracle["clothCut"]["box"].as_array().unwrap().iter().map(|v| v.as_u64().unwrap()).collect();
    assert_eq!([piece.x0, piece.y0, piece.x1, piece.y1].map(|v| v as u64).to_vec(), bx);
    let m = mesh(&piece, cw, 6.0).expect("a cape is meshed");
    let e = &oracle["clothMesh"];
    assert_eq!(m.near as u64, e["near"].as_u64().unwrap());
    let list = |v: &Value| v.as_array().unwrap().iter().map(|x| x.as_f64().unwrap()).collect::<Vec<f64>>();
    assert_eq!(m.pos.iter().map(|v| *v as f64).collect::<Vec<_>>(), list(&e["pos"]));
    assert_eq!(m.idx.iter().map(|v| *v as f64).collect::<Vec<_>>(), list(&e["idx"]));
    assert_eq!(m.links.iter().map(|v| *v as f64).collect::<Vec<_>>(), list(&e["links"]));
    for (a, b) in m.from_seam.iter().zip(list(&e["fromSeam"])) {
        assert!((*a as f64 - b).abs() < 1e-6, "from seam {a} {b}");
    }
    for (k, (d, r)) in [(0.0, 10.0), (5.0, 10.0), (19.0, 10.0), (25.0, 10.0)].into_iter().enumerate() {
        near(over(d, r), &oracle["clothOver"][k], "cloth over");
    }
    let n = m.pos.len() / 2;
    let mut rest = vec![0.0f32; n * 3];
    let mut pins = vec![0.0f32; n];
    for i in 0..n {
        rest[i * 3] = m.pos[i * 2];
        rest[i * 3 + 1] = m.pos[i * 2 + 1];
        rest[i * 3 + 2] = over((m.pos[i * 2] as f64 - 65.0).abs(), 14.0) as f32;
        pins[i] = pin((m.pos[i * 2 + 1] as f64 - 30.0) / 80.0, m.from_seam[i] as f64) as f32;
    }
    for (a, b) in pins.iter().zip(list(&oracle["clothPins"])) {
        assert!((*a as f64 - b).abs() < 1e-6, "pin {a} {b}");
    }
    let mut sim = Sim::new(&rest, &pins, &m.links, m.near, 80.0, &m.idx.iter().map(|i| *i as u32).collect::<Vec<_>>());
    let mut k = 0;
    for i in 0..60 {
        let lift = (i as f64 / 20.0).min(1.0) * if i < 40 { 1.0 } else { (1.0 - (i - 40) as f64 / 15.0).max(0.0) };
        let elbow = [70.0 + 40.0 * lift, 110.0 - 60.0 * lift, 10.0 * lift];
        let mut to = rest.clone();
        for p in 0..n {
            if pins[p] >= 1.0 {
                to[p * 3] = (to[p * 3] as f64 + 3.0 * lift) as f32;
                to[p * 3 + 1] = (to[p * 3 + 1] as f64 - 2.0 * lift) as f32;
            }
        }
        let limbs = [Limb { a: [60.0, 30.0, 0.0], b: elbow, r: 14.0, worn: true }, Limb { a: elbow, b: [elbow[0] + 50.0 * lift, elbow[1] + 60.0, 0.0], r: 11.0, worn: false }];
        sim.step(&to, &limbs, lift, if i == 30 { 0.05 } else { 1.0 / 60.0 });
        if i % 6 == 5 {
            let f = &oracle["cloth"]["frames"][k];
            k += 1;
            near(sim.off(&rest), &f["off"], &format!("cloth frame {i} off"));
            for (j, (a, b)) in sim.x.iter().zip(list(&f["x"])).enumerate() {
                assert!((*a as f64 - b).abs() <= 1e-4 * (1.0 + b.abs()), "cloth frame {i} node {} axis {}: {a} against {b}", j / 3, j % 3);
            }
        }
    }
    sim.settle(&rest, 0.5);
    for (a, b) in sim.x.iter().zip(list(&oracle["cloth"]["settled"])) {
        assert!((*a as f64 - b).abs() <= 1e-4 * (1.0 + b.abs()), "settled {a} against {b}");
    }
}

/// A hand's knuckles drawn in toward its middle finger's, as a hand turning from palm to back draws them.
fn squeezed(hand: &[V3]) -> Vec<V3> {
    let mut h = hand.to_vec();
    for j in [5, 13, 17] {
        for k in 0..4 {
            h[j + k] = [0, 1, 2].map(|x| h[j + k][x] + (h[9 + k][x] - h[j + k][x]) * 0.6);
        }
    }
    h
}

#[test]
fn hands_show_the_same_face_as_on_the_web() {
    let oracle = oracle();
    let sh = Shape::of(&model(&oracle, "bust"), 100.0, 50.0);
    let h = Motion::new(&sh, false, 0.0, false, None, 0.0).key_pose(1, sh.rest.s).hand;
    let hands = [h.clone(), h.iter().map(|q| [2.0 * h[0][0] - q[0], q[1], q[2]]).collect(), squeezed(&h), h.iter().map(|q| [q[0], 2.0 * h[0][1] - q[1], -q[2]]).collect()];
    for (i, a) in hands.iter().enumerate() {
        for (j, b) in hands.iter().enumerate() {
            assert_eq!(super::mesh::same_face(a, b), oracle["sameFace"][i][j] == true, "hands {i} and {j}");
        }
    }
}

#[test]
fn her_body_answers_raised_hands_as_on_the_web() {
    use crate::driver::{Driver, Key};
    let oracle = oracle();
    let e = &oracle["carry"];
    let mut carry = crate::gesture_carry::GestureCarry::default();
    let mut pose = Driver::default();
    let keys = [Key::angleZ, Key::angleY, Key::body];
    for (k, key) in keys.iter().enumerate() {
        pose[*key] = e["from"][k].as_f64().unwrap();
    }
    for i in 0..150 {
        let left = (40..80).contains(&i).then_some("chin");
        let right = if i < 60 { Some("wave") } else if i < 70 { Some("point") } else { None };
        carry.release(&mut pose);
        carry.step(&mut pose, if i % 3 == 0 { 1.0 / 30.0 } else { 1.0 / 60.0 }, [left, right]);
        for (k, key) in keys.iter().enumerate() {
            // (Within 1e-6 of the numbers the oracle wrote.)
            let want = e["frames"][i][k].as_f64().unwrap();
            assert!((pose[*key] - want).abs() <= 1e-6, "frame {i} key {k}: {} against {want}", pose[*key]);
        }
    }
}

#[test]
fn an_arm_takes_the_next_gestures_picture_only_once_off_the_last_and_showing_its_face() {
    use super::side::takes_picture;
    let oracle = oracle();
    let sh = Shape::of(&model(&oracle, "bust"), 100.0, 50.0);
    let h = Motion::new(&sh, false, 0.0, false, None, 0.0).key_pose(1, sh.rest.s).hand;
    let mirrored: Vec<V3> = h.iter().map(|q| [2.0 * h[0][0] - q[0], q[1], q[2]]).collect();
    assert!(takes_picture(0.0, || 0.0, &h, &h));
    assert!(!takes_picture(0.0, || 0.0, &h, &mirrored), "the other face still showing");
    assert!(!takes_picture(0.01, || 0.0, &h, &h), "near the last one's drawing");
    assert!(!takes_picture(0.0, || 0.01, &h, &h), "its hand still the last one's");
}

#[test]
fn between_gestures_an_arm_is_switching_by_what_is_left_of_the_way_not_at_rest_nor_aiming() {
    use super::reach::{Stance, Transit};
    use super::side::switching;
    let stance = |du: V3, df: V3| Stance { du: super::math::norm(du), df: super::math::norm(df), upper: 230.0, fore: 280.0, hand: vec![[0.0; 3]; 21], hand_rest: 0.0, hanging: 0.0 };
    let (a, b) = (stance([0.1, 1.0, 0.05], [0.0, 1.0, 0.1]), stance([-0.6, -0.2, 0.5], [0.1, -0.9, 0.3]));
    let mut transit = Transit::default();
    transit.pose(&a, 1.0 / 60.0);
    assert_eq!(switching(&transit, false), 0.0);
    transit.retarget(&b);
    transit.pose(&b, 1.0 / 60.0);
    let left = switching(&transit, false);
    assert!(left > 0.5 && left == transit.left(), "{left}");
    assert_eq!(switching(&transit, true), 0.0, "aiming");
    for _ in 0..240 {
        transit.pose(&b, 1.0 / 60.0);
    }
    assert_eq!(switching(&transit, false), 0.0, "arrived");
}

#[test]
fn snapped_while_it_is_lowered_an_arm_is_lowered_afresh_as_on_the_web() {
    let oracle = oracle();
    let shape = Shape::of(&model(&oracle, "bust"), 100.0, 50.0);
    let mut motion = Motion::new(&shape, false, 0.0, false, None, 1.0);
    let mut t = 0.0;
    for i in 0..90 {
        motion.wanted = i < 30;
        if i == 40 {
            motion.snap(false);
        }
        if i == 55 {
            motion.snap(true);
        }
        if i == 56 {
            motion.wanted = false;
        }
        t += 1.0 / 60.0;
        motion.step(t);
        near(motion.progress(), &oracle["snapped"][i], &format!("frame {i}"));
    }
}

#[test]
fn a_cloths_node_is_where_the_layer_has_it_to_the_bit_as_on_the_web() {
    // `Arm3DClothLayer.step`'s sum run on Float32Arrays in JavaScript (doubles, kept in singles once), at four nodes
    // where summing in singles step by step lands a bit off.
    let from: [f32; 16] = [
        338.82242, 219.70592, 316.9168, 494.83676, 368.87418, 311.68118, 447.95743, 466.13065,
        129.82388, 498.94925, 183.85353, 177.34186, 497.10403, 123.61365, 253.6258, 112.10141,
    ];
    let now: Vec<[f32; 2]> = from.chunks(2).map(|p| [p[0], p[1]]).collect();
    type Node = ([u32; 3], [f32; 3], [f32; 2]);
    let nodes: [Node; 4] = [
        ([5, 6, 6], [0.20148596, 0.50151116, 0.29700288], [433.98846, 134.43913]),
        ([2, 6, 2], [0.25209618, 0.5246693, 0.22323456], [436.15247, 213.00793]),
        ([1, 3, 4], [0.631594, 0.24907143, 0.119334556], [327.22864, 488.17764]),
        ([6, 4, 2], [0.33478376, 0.4304686, 0.23474765], [308.8998, 329.33224]),
    ];
    for (at, share, web) in nodes {
        let got = super::cloth_layer::on_layer(&now, &at, &share);
        assert_eq!(got.map(f32::to_bits), web.map(f32::to_bits), "{at:?}");
    }
}

#[test]
fn what_is_drawn_over_a_modelled_arm_again_is_what_the_web_draws_as_an_ordinary_picture() {
    // The test figure with a modelled left arm under her neck: what lies after its sleeve is drawn over the arm again
    // (`Arm3DSide.front`), but only an ordinary picture (`renderKind`): not her neck, nor an eye white or an iris,
    // whether it has a side or not.
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../src/fixtures/test-figure/");
    let mut m: Value = serde_json::from_slice(&std::fs::read(format!("{dir}manifest.json")).unwrap()).unwrap();
    let layers = m["anime25dPlayback"]["layers"].as_array_mut().unwrap();
    let mut hand = layers[1].clone();
    (hand["name"], hand["role"], hand["side"]) = ("handwear-L".into(), "handwear".into(), "L".into());
    (hand["x"], hand["y"], hand["w"], hand["h"]) = (20.into(), 250.into(), 60.into(), 110.into());
    let mut arm = hand.clone();
    (arm["name"], arm["role"], arm["fade"]) = ("arm-variant-wave-left".into(), "arm-variant".into(), "armVariant".into());
    arm["armVariant"] = serde_json::json!({"gesture": "wave", "lift": "whole", "model": oracle()["models"]["bust"]});
    // Eye whites and irides without a side, by name and by role alone.
    let named = |name: &str| layers.iter().find(|l| l["name"] == name).unwrap().clone();
    let (white, iris) = (named("eyewhite-R"), named("irides-R"));
    let eyes: Vec<Value> = [(&white, "eyewhite-x", None), (&iris, "irides-x", None), (&white, "silly-white", Some("eye-silly-white")), (&iris, "silly", Some("iris-silly")), (&iris, "heart", Some("lovestruck-heart"))]
        .into_iter()
        .map(|(of, name, role)| {
            let mut l = of.clone();
            (l["name"], l["side"]) = (name.into(), Value::Null);
            if let Some(role) = role {
                l["role"] = role.into();
            }
            l
        })
        .collect();
    let at = layers.iter().position(|l| l["name"] == "front-hair").unwrap();
    layers.splice(at..at, eyes);
    layers.insert(1, hand);
    layers.push(arm);
    let rig = crate::package::Rig::read(&serde_json::to_vec(&m).unwrap(), &std::fs::read(format!("{dir}atlas.png")).unwrap()).unwrap();
    let mesh = crate::mesh::Mesh::build(&rig.playback).unwrap();
    let arms = super::arms::Arms::bind(&rig.playback, &mesh, &rig.atlas, |_| false);
    assert_eq!(arms.modelled(), [true, false]);
    let front: Vec<&str> = arms.fronts()[0].unwrap().iter().map(|&i| rig.playback.layers[i].name.as_str()).collect();
    let web = [
        "topwear", "face", "eyelash-L", "eye-close-L", "eyebrow-L", "eyelash-R", "eye-close-R", "eyebrow-R", "nose",
        "mouth-close", "mouth-open", "mouth-wide", "mouth-round", "mouth-narrow", "front-hair",
    ];
    assert_eq!(front, web);
}

#[test]
fn a_modelled_arms_pictures_are_read_from_where_the_web_reads_them() {
    // Three layers of the test figure, their regions of an atlas as it came two rows high, seventeen more rows laid
    // below it since (every region moved up to make room, in singles). Each pixel of the atlas is its column (red) and its
    // row (green, 10 a row).
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../src/fixtures/test-figure/");
    let mut m: Value = serde_json::from_slice(&std::fs::read(format!("{dir}manifest.json")).unwrap()).unwrap();
    let layers = m["anime25dPlayback"]["layers"].as_array_mut().unwrap();
    // A region whose left edge, as read, is half a pixel on (as a single, just short of it), in the atlas's second row.
    (layers[0]["x"], layers[0]["y"], layers[0]["w"], layers[0]["h"]) = (0.1.into(), 0.3.into(), 10.000000000000002.into(), 1.into());
    layers[0]["atlas"] = serde_json::json!({"x": 0.1235, "y": 0.5, "w": 0.0105, "h": 0.5});
    // One drawn a canvas pixel to an atlas pixel (how it is sampled is the browser's pictures' to pin).
    (layers[1]["x"], layers[1]["y"], layers[1]["w"], layers[1]["h"]) = (0.into(), 0.into(), 10.into(), 1.into());
    layers[1]["atlas"] = serde_json::json!({"x": 0.2, "y": 0.5, "w": 0.01, "h": 0.5});
    // A cloth's host, its corner, as read, half a pixel on both ways: as a single its left edge falls short of it, and
    // so does its top edge moved up and back down (`f32(f32(0.75) · 2 / 19) · 19` is 1.49999994).
    (layers[2]["x"], layers[2]["y"], layers[2]["w"], layers[2]["h"]) = (2.3.into(), 0.into(), 10.into(), 1.into());
    layers[2]["atlas"] = serde_json::json!({"x": 0.1255, "y": 0.75, "w": 0.01, "h": 0.25});
    let mut playback = crate::package::Playback::read(&serde_json::to_vec(&m).unwrap()).unwrap();
    let (width, height, read) = (1000, 19, 2);
    for l in &mut playback.layers[..3] {
        let scale = read as f32 / height as f32;
        (l.atlas.y, l.atlas.h) = (l.atlas.y * scale, l.atlas.h * scale);
    }
    let atlas: Vec<u8> = (0..width * height).flat_map(|i| [(i % width % 256) as u8, (i / width * 10) as u8, 0, 255]).collect();
    let n = playback.layers.len();
    let figure = super::side::Figure {
        layers: &playback.layers,
        rest: vec![&[][..]; n],
        indices: vec![Vec::new(); n],
        atlas: super::prepare::AtlasPixels { pixels: &atlas, width, height },
        drawn: None,
        atlas_read_height: Some(read),
        gpu_rows: None,
        canvas: [300.0, 360.0],
        ordinary: Vec::new(),
        carried: Default::default(),
        swinging: Vec::new(),
    };
    let s = figure.source(0);
    assert_eq!([s.x, s.y, s.w, s.h].map(f64::to_bits), [0.1, 0.3, 10.000000000000002, 1.0].map(f64::to_bits));
    assert_eq!(s.atlas.map(f64::to_bits), [0.1235 * 1000.0, 0.5 * 2.0, 0.0105 * 1000.0, 0.5 * 2.0].map(f64::to_bits));
    // `readLayerPixels`: from column `Math.round(0.1235 * 1000)`, 124, of the second row.
    let (pixels, w, h) = figure.pixels(0).unwrap();
    assert_eq!((w, h, &pixels[..4]), (11, 1, &[124, 10, 0, 255][..]));
    // `composeArm3DPicture`: each pixel its own of the atlas.
    let picture = figure.compose(&[1], super::prepare::Rect { x: 0.0, y: 0.0, w: 10.0, h: 1.0 }, None, 0.0);
    let drawn: Vec<[u8; 2]> = picture.pixels.chunks(4).map(|p| [p[0], p[1]]).collect();
    assert_eq!(drawn, (200..210).map(|x| [x as u8, 10]).collect::<Vec<_>>());
    // Drawn twice as high, its lower row reads past the atlas as it came, into the rows laid below it since: the web's
    // picture ends there, so the sampler holds at its last row.
    assert_eq!(s.atlas_rows, 2);
    let picture = figure.compose(&[1], super::prepare::Rect { x: 0.0, y: 0.0, w: 10.0, h: 1.0 }, Some((10.0, 2.0)), 0.0);
    let drawn: Vec<[u8; 2]> = picture.pixels.chunks(4).map(|p| [p[0], p[1]]).collect();
    assert_eq!(drawn, [7, 10].into_iter().flat_map(|g| (200..210).map(move |x| [x as u8, g])).collect::<Vec<_>>());
    // A cloth is cut from its host's pixels from `Math.round(0.1255 * 1000)`, 126, and row `Math.round(0.75 * 2)`, 2.
    let host = figure.host(2);
    assert_eq!((host.crop(), host.rect.map(f64::to_bits)), ([126, 2, 10, 1], [2.3, 0.0, 10.0, 1.0].map(f64::to_bits)));
    // `wholeHand`: where one layer lies on another, in doubles.
    let (a, b) = ([0.1, 0.3, 10.000000000000002, 1.0], [0.0, 0.0, 10.0, 1.0]);
    assert_eq!(figure.on_own(0, 1).map(f64::to_bits), [(a[0] - b[0]) / b[2], (a[1] - b[1]) / b[3], a[2] / b[2], a[3] / b[3]].map(f64::to_bits));
}

#[test]
fn a_blur_is_as_wide_as_skia_makes_it_of_its_deviation_as_a_float() {
    // 1.329807600338109 as a double makes boxes 2 pixels wide (2, 2, 3: 5 pixels in all); as the
    // float Skia holds it, 3 (3, 3, 3: 7).
    let (w, h) = (15, 15);
    let mut px = vec![0u8; w * h * 4];
    px[(7 * w + 7) * 4 + 3] = 255;
    super::canvas::blur(&mut px, w, h, 1.329807600338109);
    let reached = |at: &dyn Fn(usize) -> usize| (0..15).filter(|&i| px[at(i) * 4 + 3] > 0).count();
    assert_eq!((reached(&|x| 7 * w + x), reached(&|y| y * w + 7)), (7, 7));
}

#[test]
fn layers_are_composed_as_chromium_composes_them_to_the_bit() {
    // `composeArm3DPicture` in Chromium itself (rust/scripts/canvas-oracle.ts), on an atlas of noise, opaque and
    // translucent: rectangles between pixels, scaled draws, layers past the picture's edges, reading past their regions,
    // and blurred.
    use super::prepare::{AtlasPixels, Rect, Source, compose};
    let oracle: Value = serde_json::from_str(include_str!("../../fixtures/canvas-oracle.json")).unwrap();
    let bytes = |v: &Value| v.as_array().unwrap().iter().map(|b| b.as_u64().unwrap() as u8).collect::<Vec<u8>>();
    let n = |v: &Value| v.as_f64().unwrap();
    let (width, height) = (oracle["atlas"]["width"].as_u64().unwrap() as usize, oracle["atlas"]["height"].as_u64().unwrap() as usize);
    let mut pixels = bytes(&oracle["atlas"]["rgba"]);
    crate::package::premultiply(&mut pixels);
    let atlas = AtlasPixels { pixels: &pixels, width, height };
    let jobs = oracle["jobs"].as_array().unwrap();
    assert_eq!(jobs.len(), 58);
    let mut wrong_jobs = Vec::new();
    for (i, job) in jobs.iter().enumerate() {
        let r: Vec<f64> = job["rect"].as_array().unwrap().iter().map(n).collect();
        let size = job.get("size").filter(|s| !s.is_null()).map(|s| (n(&s[0]), n(&s[1])));
        // Where the web reads each layer: its share of the atlas times the atlas's size, in doubles.
        let layers: Vec<Source> = job["layers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|l| {
                let a = &l["atlas"];
                let atlas = [n(&a["x"]) * width as f64, n(&a["y"]) * height as f64, n(&a["w"]) * width as f64, n(&a["h"]) * height as f64];
                Source { x: n(&l["x"]), y: n(&l["y"]), w: n(&l["w"]), h: n(&l["h"]), atlas, atlas_rows: height }
            })
            .collect();
        let blur = job.get("blur").and_then(Value::as_f64).unwrap_or(0.0);
        let picture = compose(&atlas, &layers, Rect { x: r[0], y: r[1], w: r[2], h: r[3] }, size, blur);
        let want = bytes(&job["pixels"]);
        assert_eq!(picture.pixels.len(), want.len(), "job {i}");
        let wrong = picture.pixels.chunks(4).zip(want.chunks(4)).filter(|(a, b)| a != b).count();
        let most = picture.pixels.iter().zip(&want).map(|(a, b)| a.abs_diff(*b)).max().unwrap_or(0);
        if wrong > 0 {
            wrong_jobs.push(format!("job {i}: {wrong} pixels differ, by up to {most}"));
        }
    }
    assert!(wrong_jobs.is_empty(), "{wrong_jobs:#?}");
}

#[test]
fn outlines_are_softened_as_chromium_blurs_a_filled_path_to_the_bit() {
    // `coverage` under `filter = blur()` as Chromium itself fills and blurs (rust/scripts/coverage-oracle.ts): outlines
    // on whole pixels (so filled alike), inside the grid and past its edges, a hole, scaled, odd and even boxes, a blur
    // too small to run, and none.
    use super::prepare::coverage;
    let oracle: Value = serde_json::from_str(include_str!("../../fixtures/coverage-oracle.json")).unwrap();
    let cases = oracle["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 8);
    let n = |v: &Value| v.as_f64().unwrap();
    let mut wrong = Vec::new();
    for (i, case) in cases.iter().enumerate() {
        let (w, h) = (case["w"].as_u64().unwrap() as usize, case["h"].as_u64().unwrap() as usize);
        let rings: Vec<Vec<[f64; 2]>> = case["rings"].as_array().unwrap().iter().map(|r| r.as_array().unwrap().iter().map(|p| [n(&p[0]), n(&p[1])]).collect()).collect();
        let got = coverage(&rings, w, h, n(&case["scale"]), n(&case["blur"]));
        let want: Vec<u8> = case["alpha"].as_array().unwrap().iter().map(|a| a.as_u64().unwrap() as u8).collect();
        let got: Vec<u8> = got.iter().map(|a| (a * 255.0).round() as u8).collect();
        assert_eq!(got.len(), want.len(), "case {i}");
        let differ = got.iter().zip(&want).filter(|(a, b)| a != b).count();
        if differ > 0 {
            wrong.push(format!("case {i}: {differ} pixels differ, by up to {}", got.iter().zip(&want).map(|(a, b)| a.abs_diff(*b)).max().unwrap()));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn a_sleeves_texture_is_baked_as_the_typescript_players_gpu_draws_it() {
    // fixtures/arm-bake-oracle.json (rust/scripts/arm-bake-oracle.ts): the web's own bake program drawing small meshes
    // from a picture of noise, in Chromium on ANGLE on Metal: larger and smaller than its pixels, with its mipmaps and
    // without, over edges texels' middles lie on, one pass after another, and only so far inside its outline.
    use super::bake::{Pass, Source, Vary, lay};
    let oracle: Value = serde_json::from_str(include_str!("../../fixtures/arm-bake-oracle.json")).unwrap();
    let n = |v: &Value| v.as_f64().unwrap();
    let list = |v: &Value| -> Vec<f64> { v.as_array().unwrap().iter().map(n).collect() };
    let size = |v: &Value| (v["width"].as_u64().unwrap() as usize, v["height"].as_u64().unwrap() as usize);
    let ((w, h), (pw, ph)) = (size(&oracle), size(&oracle["picture"]));
    let picture: Vec<u8> = list(&oracle["picture"]["pixels"]).iter().map(|&v| v as u8).collect();
    let (plain, mipmapped) = (Source::new(picture.clone(), pw, ph), Source::mipmapped(picture, pw, ph));
    let jobs = oracle["jobs"].as_array().unwrap();
    assert_eq!(jobs.len(), 12);
    let mut near = 0;
    for (i, job) in jobs.iter().enumerate() {
        let uv: Vec<[f64; 2]> = list(&job["uv"]).chunks(2).map(|p| [p[0], p[1]]).collect();
        let idx: Vec<u32> = list(&job["idx"]).iter().map(|&k| k as u32).collect();
        let (view, rows) = (list(&job["view"]), list(&job["overRows"]));
        let mut out = vec![0.0; w * h * 4];
        for pass in job["passes"].as_array().unwrap() {
            let vary: Vec<Vary> = list(&pass["at"]).chunks(3).zip(&uv).map(|(at, uv)| Vary { src: [at[0], at[1]], face: at[2], v: uv[1] }).collect();
            let rect = list(&pass["rect"]);
            let made = Pass {
                src: if pass["mip"].as_bool().unwrap() { mipmapped.clone() } else { plain.clone() },
                rect: [rect[0], rect[1], rect[2], rect[3]],
                // (`lay` reads no pose: its mesh is made already.)
                pose: Pose { s: [0.0; 3], e: [0.0; 3], w: [0.0; 3], hand: Vec::new() },
                rest: 0.0,
                min_face: n(&pass["minFace"]),
                mask_from: n(&pass["maskFrom"]),
                vmax: n(&pass["vmax"]),
                over: pass["over"].as_array().map(|o| ([n(&o[0]), n(&o[1])], [n(&o[2]), n(&o[3])], n(&o[4]))),
                inset: n(&pass["inset"]),
                shift: None,
            };
            lay(&mut out, w, h, &uv, &vary, &idx, &made, [view[0], view[1]], (rows[0], rows[1]));
        }
        let got: Vec<u8> = out.iter().map(|v| (v * 255.0).round() as u8).collect();
        let want: Vec<u8> = list(&job["baked"]).iter().map(|&v| v as u8).collect();
        assert_eq!(got.len(), want.len());
        let texels = || got.chunks(4).zip(want.chunks(4));
        // The texels a picture wrote, each one; their colours to the byte (one texel of the inset's a level off), but for
        // some read between two levels (a GPU's level is its own log2), a level off. Job 0, larger than its pixels, reads
        // the first level alone.
        let other: Vec<usize> = texels().enumerate().filter(|(_, (a, b))| a[3] != b[3]).map(|(k, _)| k).collect();
        assert!(other.is_empty(), "job {i}: written by one alone {other:?}");
        let off: Vec<u8> = texels().map(|(a, b)| (0..3).map(|c| a[c].abs_diff(b[c])).max().unwrap()).filter(|&d| d > 0).collect();
        let written = got.chunks(4).filter(|p| p[3] > 0).count();
        let between = i != 0 && job["passes"].as_array().unwrap().iter().any(|p| p["mip"].as_bool().unwrap());
        let allowed = if between { written * 9 / 20 } else { 1 };
        assert!(off.len() <= allowed && off.iter().all(|&d| d == 1), "job {i}: {} of {written} texels off, by up to {:?}", off.len(), off.iter().max());
        near += off.len();
    }
    assert!(near <= 360, "{near} texels a level off");
}

#[test]
fn a_baked_pictures_levels_are_those_the_typescript_players_browser_makes() {
    // fixtures/arm-picture-levels.json, as `a_mipmapped_picture_has_the_levels_…` below: made here on the CPU, each from
    // the one above, to the byte.
    let seen: Value = serde_json::from_str(include_str!("../../fixtures/arm-picture-levels.json")).unwrap();
    let bytes = |v: &Value| -> Vec<u8> { v.as_array().unwrap().iter().map(|b| b.as_u64().unwrap() as u8).collect() };
    let picture = super::bake::Source::mipmapped(bytes(&seen["pixels"]), seen["width"].as_u64().unwrap() as usize, seen["height"].as_u64().unwrap() as usize);
    let (got, want) = (picture.levels(), seen["levels"].as_array().unwrap());
    assert_eq!(got.len(), want.len() + 1);
    assert_eq!(got[0], bytes(&seen["pixels"]));
    for (level, (got, want)) in got[1..].iter().zip(want).enumerate() {
        assert_eq!(*got, bytes(want), "level {}", level + 1);
    }
    // Of the pictures an arm is baked from, the portrait's arm alone has them (`view.picture(…, true)`, arm3dArm.ts).
    let from = super::bake::Pictures::new((vec![0; 4 * 2 * 4], vec![0; 4 * 2 * 4], [4, 2]), (vec![0; 2 * 2 * 4], [2, 2]));
    assert_eq!([&from.whole, &from.arm, &from.key].map(|p| p.levels().len()), [1, 3, 1]);
}

/// `fixtures/bake-figure/`: the test figure with modelled arms on both sides, drawn on rows laid below her atlas (so
/// the hands' regions end at its bottom edge), and a gem hanging from a choker cut out at load (`split`), which lays
/// rows below the atlas again; built on `src/fixtures/test-figure` (an edit there changes it). Written, with
/// `fixtures/bake-figure.json`, by `BAKE_FIGURE_WRITE=1 cargo test bake` (`the_bake_figure_is_as_made`,
/// `a_modelled_arms_pictures_are_baked_as_they_were`).
fn bake_figure() -> (Vec<u8>, Vec<u8>) {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../src/fixtures/test-figure/");
    let (width, height, old) = crate::package::Atlas::straight(&std::fs::read(format!("{dir}atlas.png")).unwrap()).unwrap();
    let (w, h0) = (width as usize, height as usize);
    let h = h0 + 128;
    let mut rgba = old.clone();
    rgba.resize(w * h * 4, 0);
    let mut put = |x: usize, y: usize, c: [u8; 4]| rgba[(y * w + x) * 4..][..4].copy_from_slice(&c);
    // A limb's drawing in a region: an upright oval of a skin or a cloth tone, its rim translucent, a pattern of
    // stripes so a sample a row or a column off reads otherwise.
    let mut limb = |x0: usize, y0: usize, rw: usize, rh: usize, tone: [u8; 3]| {
        for y in 0..rh {
            for x in 0..rw {
                let (dx, dy) = ((x as f64 + 0.5) / rw as f64 * 2.0 - 1.0, (y as f64 + 0.5) / rh as f64 * 2.0 - 1.0);
                let r = (dx * dx * 1.6 + dy * dy).sqrt();
                let a = ((1.0 - r) * 12.0).clamp(0.0, 1.0);
                let stripe = ((x * 7 + y * 13) % 23) as u8 * 3;
                let c = [tone[0].saturating_sub(stripe), tone[1].saturating_sub(stripe / 2), tone[2].wrapping_add(stripe % 17), (a * 255.0).round() as u8];
                put(x0 + x, y0 + y, c);
            }
        }
    };
    limb(0, h0 + 32, 60, 96, [236, 196, 170]);
    limb(60, h0 + 32, 60, 96, [230, 190, 165]);
    limb(200, h0, 90, 128, [120, 150, 220]);
    limb(290, h0, 90, 128, [110, 160, 210]);
    limb(380, h0, 90, 128, [130, 140, 230]);
    limb(470, h0, 40, 40, [240, 200, 175]);
    // A choker, 80 × 40: its band, a string, a gem hanging below.
    for y in 0..40 {
        for x in 0..80 {
            let c = match (x, y) {
                (_, 0..6) => [30, 30, 40, 255],
                (40, 6..12) => [220, 200, 80, 255],
                (34..47, 12..30) => [200, 30, 60, 255],
                _ => [0, 0, 0, 0],
            };
            put(120 + x, h0 + y, c);
        }
    }
    let mut m: Value = serde_json::from_slice(&std::fs::read(format!("{dir}manifest.json")).unwrap()).unwrap();
    let p = &mut m["anime25dPlayback"];
    let layers = p["layers"].as_array_mut().unwrap();
    // Her regions as they were, of an atlas now taller.
    let k = h0 as f64 / h as f64;
    for l in layers.iter_mut() {
        let a = &mut l["atlas"];
        (a["y"], a["h"]) = ((a["y"].as_f64().unwrap() * k).into(), (a["h"].as_f64().unwrap() * k).into());
    }
    let region = |x: usize, y: usize, rw: usize, rh: usize| serde_json::json!({"x": x as f64 / w as f64, "y": y as f64 / h as f64, "w": rw as f64 / w as f64, "h": rh as f64 / h as f64});
    let layer = |of: &Value, name: &str, role: &str, side: Option<&str>, at: [i32; 4], atlas: Value| {
        let mut l = of.clone();
        (l["name"], l["role"], l["side"]) = (name.into(), role.into(), side.map_or(Value::Null, Into::into));
        (l["x"], l["y"], l["w"], l["h"]) = (at[0].into(), at[1].into(), at[2].into(), at[3].into());
        l["atlas"] = atlas;
        l
    };
    // On a canvas 900 × 1300, as the oracle's models are measured (her head as small as it was), under a top as large.
    p["pixelCanvas"] = serde_json::json!({"width": 900, "height": 1300});
    let layers = p["layers"].as_array_mut().unwrap();
    let at = layers.iter().position(|l| l["name"] == "topwear").unwrap();
    (layers[at]["x"], layers[at]["y"], layers[at]["w"], layers[at]["h"]) = (200.into(), 500.into(), 500.into(), 800.into());
    let top = layers[at].clone();
    // Her arms 10 thicker than the oracle's, so the elbow's own pieces find enough of a drawing to be baked.
    let mut model = oracle()["models"]["bust"].clone();
    model["radius"] = model["radius"].as_array().unwrap().iter().map(|r| r.as_f64().unwrap() + 10.0).collect();
    let gesture = |name: &str, side: &str, gesture: &str, at: [i32; 4], atlas: Value| {
        let mut l = layer(&top, name, "arm-variant", Some(side), at, atlas);
        l["fade"] = "armVariant".into();
        l["armVariant"] = serde_json::json!({"gesture": gesture, "lift": "whole", "model": model});
        l
    };
    let hands = [
        layer(&top, "handwear-L", "handwear", Some("L"), [330, 560, 160, 640], region(0, h0 + 32, 60, 96)),
        layer(&top, "handwear-R", "handwear", Some("R"), [410, 560, 160, 640], region(60, h0 + 32, 60, 96)),
    ];
    layers.splice(1..1, hands);
    let neck = layers.iter().position(|l| l["name"] == "neck").unwrap();
    let mut choker = layer(&top, "neckwear", "neckwear", None, [370, 640, 100, 100], region(120, h0, 80, 40));
    choker["depth"] = 0.96.into();
    layers.insert(neck + 1, choker);
    layers.push(gesture("arm-variant-wave-left", "L", "wave", [0, 0, 600, 1200], region(200, h0, 90, 128)));
    layers.push(gesture("arm-variant-chest-left", "L", "chest", [80, 560, 560, 640], region(290, h0, 90, 128)));
    layers.push(gesture("arm-variant-wave-right", "R", "wave", [300, 0, 600, 1200], region(380, h0, 90, 128)));
    let mut own = layer(&top, "arm-variant-hand-wave-left", "arm-variant-hand", Some("L"), [150, 300, 300, 400], region(470, h0, 40, 40));
    own["fade"] = "armVariant".into();
    layers.push(own);
    p["partProfile"] = serde_json::json!({"version": 1, "source": "ai-vision", "parts": [{
        "name": "gem", "layer": "neckwear", "separate": false, "box": [412.5, 670, 428.75, 715], "anchor": [420, 655],
        "motion": "dangle", "bone": "neck", "material": "metal", "stiffness": 0.6, "weight": 0.5
    }]});
    let mut png = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut png, width, h as u32);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.write_header().unwrap().write_image_data(&rgba).unwrap();
    }
    (serde_json::to_vec_pretty(&m).unwrap(), png)
}

/// FNV-1a, 64 bits: what `fixtures/bake-figure.json` keeps of each picture.
fn fnv(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf29ce484222325u64, |h, &b| (h ^ b as u64).wrapping_mul(0x100000001b3))
}

#[test]
fn the_bake_figure_is_as_made() {
    // `fixtures/bake-figure/` as `bake_figure` makes it (`BAKE_FIGURE_WRITE=1` writes it so).
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/fixtures/bake-figure/");
    let (manifest, atlas) = bake_figure();
    if std::env::var_os("BAKE_FIGURE_WRITE").is_some() {
        std::fs::create_dir_all(dir).unwrap();
        std::fs::write(format!("{dir}manifest.json"), &manifest).unwrap();
        std::fs::write(format!("{dir}atlas.png"), &atlas).unwrap();
    }
    assert!(std::fs::read(format!("{dir}manifest.json")).unwrap() == manifest, "manifest.json");
    // Its pixels (not the PNG's bytes, which another encoder writes otherwise).
    let decoded = |png: &[u8]| crate::package::Atlas::straight(png).unwrap();
    assert!(decoded(&std::fs::read(format!("{dir}atlas.png")).unwrap()) == decoded(&atlas), "atlas.png");
}

#[test]
fn a_modelled_arms_pictures_are_baked_as_they_were() {
    // `fixtures/bake-figure.json`: every picture her modelled arms are drawn with, as bound from
    // `fixtures/bake-figure/` (its size and FNV-1a of its bytes). The Swift port is held to the same, byte for byte.
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/fixtures/");
    // (Written over just now by `the_bake_figure_is_as_made` when regenerated, perhaps at once: bound as made then.)
    let (manifest, atlas) = match std::env::var_os("BAKE_FIGURE_WRITE") {
        Some(_) => bake_figure(),
        None => (std::fs::read(format!("{dir}bake-figure/manifest.json")).unwrap(), std::fs::read(format!("{dir}bake-figure/atlas.png")).unwrap()),
    };
    let rig = crate::package::Rig::read(&manifest, &atlas).unwrap();
    // Rows were laid below her atlas as it came, twice over: the hands' regions end above them.
    assert!(rig.playback.atlas_read_height.unwrap() < rig.atlas.height as usize, "{:?} {}", rig.playback.atlas_read_height, rig.atlas.height);
    assert!(rig.playback.layers.iter().any(|l| crate::split::cut_index(&l.name).is_some()), "the gem is cut out");
    let mesh = crate::mesh::Mesh::build(&rig.playback).unwrap();
    let arms = super::arms::Arms::bind(&rig.playback, &mesh, &rig.atlas, |_| false);
    assert_eq!(arms.modelled(), [true, true]);
    let baked: Vec<Value> = arms
        .named_pictures(&rig.playback.layers)
        .into_iter()
        .map(|(name, t)| serde_json::json!({"name": name, "width": t.width, "height": t.height, "fnv": format!("{:016x}", fnv(&t.pixels))}))
        .collect();
    let path = format!("{dir}bake-figure.json");
    if std::env::var_os("BAKE_FIGURE_WRITE").is_some() {
        std::fs::write(&path, serde_json::to_string_pretty(&serde_json::json!({"pictures": baked})).unwrap() + "\n").unwrap();
    }
    let kept: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(&baked, kept["pictures"].as_array().unwrap());
}

#[test]
fn a_gestures_whole_drawn_hand_is_worn_with_what_is_missing_of_it_within_its_outline_made_good() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/fixtures/bake-figure/");
    let mut manifest: Value = serde_json::from_slice(&std::fs::read(format!("{dir}manifest.json")).unwrap()).unwrap();
    for l in manifest["anime25dPlayback"]["layers"].as_array_mut().unwrap() {
        // Its picture nothing (its atlas's bare corner), 40 square over 300 × 400 at (150, 300) of the gesture's layer.
        if l["name"] == "arm-variant-hand-wave-left" {
            (l["atlas"]["x"], l["atlas"]["y"]) = (0.into(), 0.into());
        }
        if l["name"] == "arm-variant-wave-left" {
            l["armVariant"]["model"]["handOutline"] = serde_json::json!([[[210, 360], [330, 360], [330, 480], [210, 480]]]);
        }
    }
    let rig = crate::package::Rig::read(&serde_json::to_vec(&manifest).unwrap(), &std::fs::read(format!("{dir}atlas.png")).unwrap()).unwrap();
    let mesh = crate::mesh::Mesh::build(&rig.playback).unwrap();
    let arms = super::arms::Arms::bind(&rig.playback, &mesh, &rig.atlas, |_| false);
    let pictures = arms.named_pictures(&rig.playback.layers);
    let full = pictures.iter().find(|(name, _)| name == "L:arm-variant-wave-left/full").unwrap().1;
    assert_eq!((full.width, full.height), (40, 40));
    let at = |x: usize, y: usize| &full.pixels[(y * 40 + x) * 4..][..4];
    assert_eq!(at(16, 16), [240, 210, 196, 255]);
    assert_eq!((at(4, 16)[3], at(16, 4)[3], at(30, 30)[3]), (0, 0, 0), "beside the hand");
}

/// `fixtures/bake-figure/` as her arms are bound from it (no meshes), with its atlas as the package gives it,
/// premultiplied as `Atlas` keeps it, and how wide and high that is.
fn with_bake_figure(check: impl FnOnce(&super::side::Figure, &crate::package::Rig, &[u8], usize, usize)) {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/fixtures/bake-figure/");
    let png = std::fs::read(format!("{dir}atlas.png")).unwrap();
    let rig = crate::package::Rig::read(&std::fs::read(format!("{dir}manifest.json")).unwrap(), &png).unwrap();
    let (width, height, mut came) = crate::package::Atlas::straight(&png).unwrap();
    crate::package::premultiply(&mut came);
    let n = rig.playback.layers.len();
    let figure = super::side::Figure::of(&rig.playback, &rig.atlas, vec![&[][..]; n], vec![Vec::new(); n], vec![false; n]);
    check(&figure, &rig, &came, width as usize, height as usize);
}

/// `[x, y, w, h]` of premultiplied `atlas` (`width` wide), straight, as `readLayerPixels` reads a canvas.
fn read_straight(atlas: &[u8], width: usize, [x0, y0, w, h]: [usize; 4]) -> Vec<u8> {
    (y0..y0 + h)
        .flat_map(|y| (x0..x0 + w).map(move |x| (y * width + x) * 4))
        .flat_map(|i| {
            let (p, a) = (&atlas[i..i + 4], atlas[i + 3] as u32);
            let c = |v: u8| (v as u32 * 255 + a / 2).checked_div(a).map_or(0, |v| v.min(255) as u8);
            [c(p[0]), c(p[1]), c(p[2]), p[3]]
        })
        .collect()
}

fn rounded(a: [f64; 4]) -> [usize; 4] {
    a.map(|v| v.round() as usize)
}

#[test]
fn a_modelled_arm_is_taken_from_the_atlas_as_it_came_not_as_patched() {
    // Her face is filled with plain skin under her hair at load (`skin::fill`): the web's arm reads its image, without it.
    with_bake_figure(|figure, rig, came, width, _| {
        let face = rig.playback.layers.iter().position(|l| l.role == "face").unwrap();
        let at = figure.source(face);
        let region = rounded(at.atlas);
        let patched = &rig.atlas.levels[0];
        let filled = read_straight(patched, width, region);
        assert_ne!(read_straight(came, width, region), filled, "the face was patched at load");
        // `readLayerPixels`, and `composeArm3DPicture`, of the atlas as it came.
        let (pixels, w, h) = figure.pixels(face).unwrap();
        assert_eq!(([w, h], &pixels), ([region[2], region[3]], &read_straight(came, width, region)));
        let rect = super::prepare::Rect { x: at.x, y: at.y, w: at.w, h: at.h };
        let of = |pixels: &[u8], height: usize| super::prepare::compose(&super::prepare::AtlasPixels { pixels, width, height }, &[at], rect, None, 0.0).pixels;
        let picture = figure.compose(&[face], rect, None, 0.0).pixels;
        assert!(picture == of(came, figure.atlas.height), "composed from the atlas as it came");
        assert!(picture != of(patched, rig.atlas.height as usize), "not as patched");
    });
}

#[test]
fn a_cut_piece_is_read_where_it_was_drawn_in_its_host() {
    // The gem hangs from her choker, drawn into it at choker pixels (34, 1) on, 13 × 29 (its box), and is laid on rows of
    // its own below the atlas at load (`split`): the web reads it from its image where it was drawn (`source.atlas`).
    with_bake_figure(|figure, rig, came, width, height| {
        let layers = &rig.playback.layers;
        let gem = layers.iter().position(|l| crate::split::cut_index(&l.name).is_some()).unwrap();
        let host = layers.iter().position(|l| l.name == "neckwear").unwrap();
        let at = figure.source(gem).atlas;
        let choker = rounded(figure.source(host).atlas);
        assert_eq!(choker, [120, 512, 80, 40]);
        assert_eq!(rounded(at), [154, 513, 13, 29]);
        assert!(at[1] + at[3] <= height as f64 && figure.source(gem).atlas_rows == height);
        let (pixels, w, h) = figure.pixels(gem).unwrap();
        assert_eq!(([w, h], &pixels), ([13, 29], &read_straight(came, width, [154, 513, 13, 29])));
        // With what else of the choker its box holds (its band, its string), which the piece laid below has not.
        let laid = rounded(layers[gem].atlas_pixels(width, rig.atlas.height as usize, rig.playback.atlas_read_height));
        assert!(laid[1] >= height, "{laid:?}");
        assert_ne!(pixels, read_straight(&rig.atlas.levels[0], width, laid));
        let band = |p: &[u8]| p[..13 * 4].chunks(4).all(|p| p == [30, 30, 40, 255]);
        assert!(band(&pixels) && !band(&read_straight(&rig.atlas.levels[0], width, laid)));
    });
}

#[test]
fn a_cloth_is_cut_from_the_atlas_as_drawn() {
    // `Arm3DClothLayer.bind` reads the atlas texture, patched (the gem's hole in her choker filled).
    with_bake_figure(|figure, rig, came, width, _| {
        let host = rig.playback.layers.iter().position(|l| l.name == "neckwear").unwrap();
        let cloth = figure.host(host);
        let [x, y, w, h] = cloth.crop();
        assert_eq!((cloth.aw, cloth.ah), (rig.atlas.width as usize, rig.atlas.height as usize));
        let read = |atlas: &[u8]| (y..y + h).flat_map(|r| atlas[(r * width + x) * 4..(r * width + x + w) * 4].to_vec()).collect::<Vec<u8>>();
        assert!(read(cloth.atlas) == read(&rig.atlas.levels[0]), "as drawn");
        assert!(read(cloth.atlas) != read(came), "not as it came");
    });
}

/// Her atlas as it came is kept only until her arms are bound from it.
#[test]
fn the_atlas_as_it_came_is_let_go_once_her_arms_are_bound() {
    let (manifest, atlas) = bake_figure();
    let rig = crate::package::Rig::read(&manifest, &atlas).unwrap();
    assert!(rig.playback.atlas_as_read.is_some(), "kept for her modelled arms");
    let (kept, modelled) = crate::frame::FigureCore::read(&manifest, &atlas).unwrap().atlas_as_read_kept();
    assert_eq!((kept, modelled), (false, [true, true]));
}

/// A host that draws her modelled arms (this crate's `Renderer`) has her body answer them, as the TypeScript player's
/// does; a frame alone, which does not draw them, has it answer only her drawn ones (`gesture-arms`), on the next package
/// too. (That `FigurePlayer` answers them at first is what tests_pose.rs's poses of her modelled arms were taken with.)
#[test]
fn a_host_drawing_her_modelled_arms_has_her_body_answer_them() {
    let (manifest, atlas) = bake_figure();
    let read = || crate::frame::FigureCore::read(&manifest, &atlas).unwrap();
    let (mut answering, mut framed, mut still) = (read(), read(), read());
    answering.answer_modelled_arms(true);
    for core in [&mut answering, &mut framed] {
        assert!(core.set("handWaveL", 1.0));
    }
    let face = answering.layout().layers.iter().position(|l| l.role == "face").unwrap();
    let r = answering.layout().layers[face].vertices.clone().unwrap();
    let apart = |a: &crate::frame::Frame, b: &crate::frame::Frame| {
        a.positions[r.clone()].iter().zip(&b.positions[r.clone()]).map(|(p, q)| (p[0] - q[0]).hypot(p[1] - q[1])).fold(0.0f32, f32::max)
    };
    let (mut answered, mut unanswered) = (0.0f32, 0.0f32);
    for core in [&mut answering, &mut framed, &mut still] {
        core.replace(&manifest, &atlas).unwrap();
    }
    for _ in 0..60 {
        let calm = still.step(1.0 / 60.0);
        answered = answered.max(apart(&answering.step(1.0 / 60.0), &calm));
        unanswered = unanswered.max(apart(&framed.step(1.0 / 60.0), &calm));
    }
    assert!(answered > 0.5, "her face {answered} px from where it stands with her hand down");
    assert_eq!(unanswered, 0.0);
}

#[test]
fn a_mipmapped_picture_has_the_levels_the_typescript_players_browser_makes() {
    // fixtures/arm-picture-levels.json (rust/scripts/arm-picture-levels.ts): a 21 × 11 picture of random bytes uploaded
    // straight, `generateMipmap`ped and each level read back, in Chromium on ANGLE on Metal, as the parity runs draw.
    // Odd across, a level there is not a 2 × 2 mean of the one above (that drifts a texel by its far side); the hand's
    // edges are read from these levels.
    let Some((_one_at_a_time, device, queue)) = crate::tests::gpu() else {
        assert!(std::env::var_os("MYRIAD_REQUIRE_GPU").is_none(), "MYRIAD_REQUIRE_GPU is set and no GPU adapter was found");
        eprintln!("no GPU here; skipped");
        return;
    };
    let seen: Value = serde_json::from_str(include_str!("../../fixtures/arm-picture-levels.json")).unwrap();
    let bytes = |v: &Value| -> Vec<u8> { v.as_array().unwrap().iter().map(|b| b.as_u64().unwrap() as u8).collect() };
    let (w, h) = (seen["width"].as_u64().unwrap() as u32, seen["height"].as_u64().unwrap() as u32);
    let picture = |mip| super::view::upload(&device, &queue, &super::picture::Tex::new(bytes(&seen["pixels"]), w as usize, h as usize, mip));
    // (Not mipmapped, `LINEAR`: its pixels alone.)
    assert_eq!(picture(false).mip_level_count(), 1);
    let texture = picture(true);
    let levels = seen["levels"].as_array().unwrap();
    assert_eq!(texture.mip_level_count() as usize, levels.len() + 1);
    for (i, want) in levels.iter().enumerate() {
        let level = i as u32 + 1;
        let (lw, lh) = ((w >> level).max(1), (h >> level).max(1));
        let row = (lw * 4).div_ceil(256) * 256;
        let buffer = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: (row * lh) as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
        let mut encoder = device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo { texture: &texture, mip_level: level, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            wgpu::TexelCopyBufferInfo { buffer: &buffer, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: Some(lh) } },
            wgpu::Extent3d { width: lw, height: lh, depth_or_array_layers: 1 },
        );
        queue.submit([encoder.finish()]);
        buffer.slice(..).map_async(wgpu::MapMode::Read, |r| r.unwrap());
        device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        let data = buffer.slice(..).get_mapped_range().unwrap();
        let got: Vec<u8> = (0..lh as usize).flat_map(|y| data[y * row as usize..][..lw as usize * 4].to_vec()).collect();
        let want = bytes(want);
        assert_eq!(got.len(), want.len(), "level {level}");
        // Where it was measured, on Metal, to the byte. Another GPU's filtering may round a weight between texels its own
        // way (Mesa's software Vulkan, on CI): a level off at each step, made from the one above as it came out.
        let far = if cfg!(target_vendor = "apple") { 0 } else { level as u8 };
        let off: Vec<(usize, u8, u8)> = got.iter().zip(&want).enumerate().filter(|(_, (a, b))| a.abs_diff(**b) > far).map(|(k, (a, b))| (k, *a, *b)).collect();
        assert!(off.is_empty(), "level {level} ({lw} × {lh}): (byte, ours, the browser's) {off:?}");
    }
}

/// The hand's box on the arm's target is `drawGap`'s, its rows counted up from the bottom as GL's framebuffer counts
/// them (`arm3dGap.ts`), to the pixel: one high on the canvas lies high in the target's rows, clamped to it.
#[test]
fn the_hands_box_on_the_arms_target_counts_its_rows_up_from_the_bottom_as_gl_does() {
    // `box` in `drawArm3DGap`, as written there.
    let web = |x0: f64, y0: f64, x1: f64, y1: f64, pad: f64, to_buffer: f64, (w, h): (u32, u32)| {
        let (w, h) = (w as f64, h as f64);
        let bx0 = 0f64.max(((x0 - pad) * to_buffer).floor());
        let bx1 = w.min(((x1 + pad) * to_buffer).ceil());
        let by0 = 0f64.max((h - (y1 + pad) * to_buffer).floor());
        let by1 = h.min((h - (y0 - pad) * to_buffer).ceil());
        (bx1 > bx0 && by1 > by0).then_some([bx0 as u32, by0 as u32, (bx1 - bx0) as u32, (by1 - by0) as u32])
    };
    let size = (686, 915);
    let mut seen = 0;
    for (x0, y0, x1, y1) in [(120.3, 40.7, 260.2, 180.9), (10.0, 700.25, 90.5, 905.0), (-30.0, -12.0, 40.0, 30.0), (600.0, 850.0, 720.0, 990.0), (300.0, 2000.0, 320.0, 2100.0)] {
        for pad in [0.0, 7.5, 31.25] {
            for to_buffer in [1.0, 1.093, 0.5] {
                let got = super::view::hand_box(x0, y0, x1, y1, pad, to_buffer, size);
                assert_eq!(got, web(x0, y0, x1, y1, pad, to_buffer, size), "{x0} {y0} {x1} {y1} out by {pad}, × {to_buffer}");
                seen += got.is_some() as usize;
            }
        }
    }
    assert!(seen > 30, "{seen} boxes on the target");
    // High on the canvas, high in the rows: its last row the target's top.
    assert_eq!(super::view::hand_box(100.0, 0.0, 200.0, 50.0, 0.0, 1.0, size), Some([100, 865, 100, 50]));
}

#[test]
fn the_hand_is_depth_tested_as_the_web_draws_it_while_it_marks_the_stencil() {
    // `drawHand` turns the stencil test on for the hand, its depth test left on as `draw` set it (`LEQUAL`): of a
    // finger's near and far side the near is drawn, whichever comes last (of two as near, the last). No other pass
    // reads depth.
    use super::view::{Ds, depth_test};
    assert_eq!(depth_test(Ds::MarkHand), depth_test(Ds::Depth));
    assert_eq!(depth_test(Ds::Depth), (true, wgpu::CompareFunction::LessEqual));
    for ds in [Ds::Off, Ds::NotHand, Ds::MarkArm, Ds::OnArm] {
        assert_eq!(depth_test(ds), (false, wgpu::CompareFunction::Always), "{ds:?}");
    }
}

/// Drawn into the arm's own target its rows go up from the bottom (`TARGET_ROWS`, as GL's do), into her frame down
/// from the top; a triangle faces the same way into either, so the faces each pass culls (the outline's back faces
/// pushed out) and the sleeve's `front_facing` are the web's.
#[test]
fn a_face_drawn_upside_down_into_the_arms_target_faces_as_it_does_on_her_frame() {
    use super::view::{FRAME_ROWS, Into, TARGET_ROWS, front_face, rows};
    assert_eq!((TARGET_ROWS, FRAME_ROWS), (-1.0, 1.0));
    // Her canvas is drawn upside down as the arm's own target is; her surface as kept the right way up.
    assert_eq!((rows(Into::Canvas), rows(Into::Msaa), rows(Into::Frame)), (TARGET_ROWS, TARGET_ROWS, FRAME_ROWS));
    // Front facing as the pipeline has it: wound counter-clockwise in clip space (y up) when front faces wind so.
    let faces = |tri: [[f64; 2]; 3], rows: f64, into: Into| {
        let clip: Vec<[f64; 2]> = tri.iter().map(|p| [p[0] / 400.0 * 2.0 - 1.0, (1.0 - p[1] / 300.0 * 2.0) * rows]).collect();
        let area = (clip[1][0] - clip[0][0]) * (clip[2][1] - clip[0][1]) - (clip[2][0] - clip[0][0]) * (clip[1][1] - clip[0][1]);
        (area > 0.0) == (front_face(into) == wgpu::FrontFace::Ccw)
    };
    for tri in [[[10.0, 10.0], [10.0, 200.0], [300.0, 10.0]], [[10.0, 10.0], [300.0, 10.0], [10.0, 200.0]]] {
        let on_frame = faces(tri, FRAME_ROWS, Into::Frame);
        assert_eq!(faces(tri, TARGET_ROWS, Into::Msaa), on_frame, "{tri:?} into the four-sample target");
        assert_eq!(faces(tri, TARGET_ROWS, Into::Plain), on_frame, "{tri:?} into a one-sample one");
        assert_eq!(faces(tri, rows(Into::Canvas), Into::Canvas), on_frame, "{tri:?} into her canvas");
    }
    // (Her frame's own: wound counter-clockwise on the canvas as seen, rows down, it faces front.)
    assert!(faces([[10.0, 10.0], [10.0, 200.0], [300.0, 10.0]], FRAME_ROWS, Into::Frame));
}

/// The arm's shaders are taken by the device (naga's checks; it does not hold a fragment shader to uniform control
/// flow, so this does not show each implicit read lies in it), and none reads a picture at a level worked out from
/// derivatives taken apart (`textureSampleGrad`): what GL's `texture` reads, the GPU's own level, as the web's is.
#[test]
fn the_arms_shaders_are_taken_and_none_reads_a_picture_at_a_level_from_derivatives_taken_apart() {
    let Some((_one_at_a_time, device, _queue)) = crate::tests::gpu() else {
        assert!(std::env::var_os("MYRIAD_REQUIRE_GPU").is_none(), "MYRIAD_REQUIRE_GPU is set and no GPU adapter was found");
        eprintln!("no GPU here; skipped");
        return;
    };
    let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let _view = super::view::View::new(&device, wgpu::TextureFormat::Rgba8Unorm);
    let error = pollster::block_on(scope.pop());
    assert!(error.is_none(), "{error:?}");
    // (Its level worked out from derivatives the shader takes, a picture is read a little otherwise than the web reads it.)
    assert!(!include_str!("arm3d.wgsl").contains("textureSampleGrad"));
}

/// Her modelled arm, drawn into its own target (upside down there, its rows up from the bottom as GL's go) and laid on
/// her frame (rows down from the top), lies on her frame where it is posed, its hand where its hand is: turned over the
/// same way going into its target as coming out of it (not drawn one way and read back the other), and not lost (its
/// rows left unset, flat). What she draws again over its upper arm, marked on her frame, is drawn again only there.
/// Her canvas is fitted into a frame of another shape, so it lies at a scale and off the frame's corner. Judged by what
/// drawing the arm changes of her frame.
#[test]
fn her_modelled_arm_turned_over_into_its_own_target_and_back_lies_on_her_frame_where_it_is_posed() {
    let (manifest, atlas) = bake_figure();
    // Her left hand waved over her head, and her right arm hanging beside; then her left hand on its way down to her
    // chest, its upper arm low on the canvas (far from its middle, where turned over it would lie high).
    let posed: Vec<(&str, bool, crate::frame::FigureCore, crate::stage::Pose)> = [("handWaveL", true), ("handWaveL", false), ("handChestL", true)]
        .into_iter()
        .map(|(gesture, gesturing)| {
            let mut core = crate::frame::FigureCore::read(&manifest, &atlas).unwrap();
            for switch in ["breathing", "torsoBreath", "hairWind", "talking"] {
                assert!(core.set_switch(switch, false), "{switch}");
            }
            core.answer_modelled_arms(true);
            assert!(core.set(gesture, 1.0));
            let mut pose = core.step_pose(1.0 / 60.0);
            for _ in 1..90 {
                pose = core.step_pose(1.0 / 60.0);
            }
            // That arm alone: the one gesturing, or the other (hanging, as modelled).
            assert_eq!(pose.arms.len(), 2, "{gesture}");
            pose.arms.retain(|d| (d.frame.hanging < 1.0) == gesturing);
            assert_eq!(pose.arms.len(), 1, "{gesture}, gesturing {gesturing}");
            (gesture, gesturing, core, pose)
        })
        .collect();
    let Some((_one_at_a_time, device, queue)) = crate::tests::gpu() else {
        assert!(std::env::var_os("MYRIAD_REQUIRE_GPU").is_none(), "MYRIAD_REQUIRE_GPU is set and no GPU adapter was found");
        eprintln!("no GPU here; skipped");
        return;
    };
    for (gesture, gesturing, core, pose) in &posed {
        let what = format!("{gesture}, her {} arm", if *gesturing { "gesturing" } else { "other" });
        let canvas = core.rig().playback.pixel_canvas;
        // Half her canvas across, in a frame taller than that: fitted at half, 25 rows down.
        let (w, h) = ((canvas.width / 2.0) as u32, (canvas.height / 2.0) as u32 + 50);
        let (x0, y0, scale) = { let (x, y, fw, _) = crate::render::fit((w, h), [canvas.width, canvas.height]); (x as f64, y as f64, fw as f64 / canvas.width as f64) };
        assert!(y0 > 10.0 && (scale - 0.5).abs() < 1e-6, "{what}: at {y0}, × {scale}");
        let drawn = |pose: &crate::stage::Pose| -> Vec<u8> {
            // (A renderer afresh each time: one keeps how far each elbow turned last, which would turn the next.)
            let mut renderer = crate::render::Renderer::new(&device, &queue, crate::render::ATLAS_FORMAT, core.rig(), core.mesh()).unwrap();
            let target = device.create_texture(&wgpu::TextureDescriptor {
                label: None,
                size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: crate::render::ATLAS_FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            });
            renderer.draw(&device, &queue, &target.create_view(&Default::default()), (w, h), pose, core.positions());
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
        };
        // Where two frames differ (by more than an edge's faint rounding), by pixel centre on her canvas.
        let apart = |a: &[u8], b: &[u8]| -> Vec<(f64, f64)> {
            (0..(w * h) as usize)
                .filter(|&i| (0..4).any(|c| a[i * 4 + c].abs_diff(b[i * 4 + c]) > 8))
                .map(|i| (((i % w as usize) as f64 + 0.5 - x0) / scale, ((i / w as usize) as f64 + 0.5 - y0) / scale))
                .collect()
        };
        let with_arm = drawn(pose);
        let mut without = pose.clone();
        without.arms.clear();
        let changed = apart(&with_arm, &drawn(&without));
        let mut unmarked = pose.clone();
        unmarked.arms[0].front = std::sync::Arc::new(Vec::new());
        let again = apart(&with_arm, &drawn(&unmarked));
        let arm = &pose.arms[0].frame.pose;
        let dist = |a: V3, b: V3| (a[0] - b[0]).hypot(a[1] - b[1]);
        let reach = (dist(arm.s, arm.e) + dist(arm.e, arm.w)) / 2.0;
        // The box round points as posed, out by `pad`, and its area in the frame's pixels.
        let boxed = |points: &[V3], pad: f64| {
            let (bx0, bx1) = (points.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min) - pad, points.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max) + pad);
            let (by0, by1) = (points.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min) - pad, points.iter().map(|p| p[1]).fold(f64::NEG_INFINITY, f64::max) + pad);
            let area = (bx1.min(canvas.width as f64) - bx0.max(0.0)).max(0.0) * (by1.min(canvas.height as f64) - by0.max(0.0)).max(0.0) * scale * scale;
            (move |(x, y): (f64, f64)| x >= bx0 && x <= bx1 && y >= by0 && y <= by1, area)
        };
        let mut points = vec![arm.s, arm.e, arm.w];
        points.extend_from_slice(&arm.hand);
        // Her shoulder, elbow, wrist and hand, out by a sleeve's breadth; her hand alone; her upper arm.
        // (Hanging, what the portrait draws over its arm lies over it all the way down.)
        let over = if *gesturing { [arm.s, arm.e, arm.e] } else { [arm.s, arm.e, arm.w] };
        let ((in_arm, arm_area), (in_hand, hand_area), (in_upper, _)) = (boxed(&points, reach * 0.4), boxed(&arm.hand, 0.0), boxed(&over, reach * 0.25));
        let inside = changed.iter().filter(|&&p| in_arm(p)).count();
        let on_hand = changed.iter().filter(|&&p| in_hand(p)).count();
        let upper = again.iter().filter(|&&p| in_upper(p)).count();
        eprintln!("{what}: changed {} (box {arm_area:.0}), inside {inside}, on her hand {on_hand} of {hand_area:.0}; again {}, over the upper arm {upper}", changed.len(), again.len());
        assert!(hand_area > 1000.0, "{what}: her hand on the frame, {hand_area} px");
        assert!(changed.len() as f64 > arm_area * 0.05, "{what}: {} pixels of her frame changed by it", changed.len());
        assert!(inside as f64 >= changed.len() as f64 * 0.95, "{what}: {inside} of {} changed where it is posed", changed.len());
        assert!(on_hand as f64 >= hand_area * 0.15, "{what}: {on_hand} of the {hand_area} pixels round its hand changed");
        // Drawn again over it (where any is): there.
        assert!(upper as f64 >= again.len() as f64 * 0.95, "{what}: {upper} of the {} drawn again over its upper arm there", again.len());
        if *gesture == "handChestL" {
            assert!(again.len() > 200, "{what}: {} drawn again over its upper arm", again.len());
        }
    }
}

#[test]
fn hidden_fingers_are_whole_numbers_however_written() {
    // `isAnime25DPlayback`: `Number.isInteger`, which 2.0 is and 2.5 is not.
    let oracle = oracle();
    let with = |hidden: Value| {
        let mut m = oracle["models"]["bust"].clone();
        m["hiddenFingers"] = hidden;
        ArmModel::read(&m)
    };
    assert_eq!(with(serde_json::json!([0, 2])).map(|m| m.hidden_fingers), Some(vec![0, 2]));
    assert_eq!(with(serde_json::from_str("[0.0, 2.0, 4e0]").unwrap()).map(|m| m.hidden_fingers), Some(vec![0, 2, 4]));
    assert!(with(serde_json::json!([2.5])).is_none());
    assert!(with(serde_json::json!([-1])).is_none());
}

#[test]
fn a_busts_drawn_hand_is_as_drawn_larger_or_smaller_too() {
    use super::math::hand_exactness;
    let drawn = [[0.0, 0.0, 0.0], [30.0, 0.0, 0.0], [0.0, 40.0, 5.0], [22.0, 31.0, 0.0]];
    let laid = |size: f64| drawn.map(|[x, y, z]: [f64; 3]| [80.0 - size * y, 7.0 + size * x, z]);
    assert!(hand_exactness(&drawn, &laid(1.0), 1.0, 1.0, 4.0, false) > 1.0 - 1e-9);
    assert_eq!(hand_exactness(&drawn, &laid(1.4), 1.0, 1.0, 4.0, false), 0.0, "one modelled whole is not grown");
    assert!(hand_exactness(&drawn, &laid(1.4), 1.0, 1.0, 4.0, true) > 1.0 - 1e-9);
    assert_eq!(hand_exactness(&drawn, &laid(2.2), 1.0, 1.0, 4.0, true), 0.0, "past what an aimed hand grows");
}

#[test]
fn a_gesture_with_no_model_comes_up_flat_once_the_modelled_arm_is_down_and_out() {
    // The bake figure with no model of the hand on her chest: that is raised flat, her wave (left) as modelled.
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/fixtures/bake-figure/");
    let mut m: Value = serde_json::from_slice(&std::fs::read(format!("{dir}manifest.json")).unwrap()).unwrap();
    let layers = m["anime25dPlayback"]["layers"].as_array_mut().unwrap();
    let chest = layers.iter_mut().find(|l| l["name"] == "arm-variant-chest-left").unwrap();
    chest["armVariant"].as_object_mut().unwrap().remove("model").unwrap();
    let rig = crate::package::Rig::read(&serde_json::to_vec(&m).unwrap(), &std::fs::read(format!("{dir}atlas.png")).unwrap()).unwrap();
    let mesh = crate::mesh::Mesh::build(&rig.playback).unwrap();
    let mut stage = crate::Stage::new(&rig.playback, &mesh, Some(&rig.atlas));
    let at = |name: &str| rig.playback.layers.iter().position(|l| l.name == name).unwrap();
    let (chest, portrait) = (at("arm-variant-chest-left"), at("handwear-L"));
    assert_eq!(stage.arm_gestures()[0], ["wave", "chest"]);
    let mut t = 0.0;
    // Each frame: how far her modelled arm shows, how far it hangs, her chest gesture's and her portrait arm's opacity.
    let mut run = |wave: f64, on_chest: f64, frames: usize| {
        let mut d = crate::Driver::default();
        d[crate::driver::Key::handWaveL] = wave;
        d[crate::driver::Key::handChestL] = on_chest;
        let mut seen = Vec::new();
        for _ in 0..frames {
            t += 1.0 / 60.0;
            let pose = stage.step(&rig.playback, &mesh, &crate::StageFrame::new(t, 1.0 / 60.0, &d));
            let arm = pose.arms.iter().find(|a| !a.leaving && a.side == 0).map(|a| (a.frame.presence, a.frame.hanging));
            let (shown, hanging) = arm.unwrap_or((0.0, 1.0));
            let (flat, drawn) = (pose.layers[chest][0], pose.layers[portrait][0]);
            assert!(flat == 0.0 || shown == 0.0, "never both: {shown} {flat}");
            assert!(shown == 1.0 || hanging > 0.999, "it goes where it hangs: {shown} {hanging}");
            assert!(shown == 1.0 || flat == 1.0 || drawn == 1.0, "one of them is whole: {shown} {flat} {drawn}");
            seen.push((shown, flat));
        }
        (seen, stage.raised()[0].map(str::to_owned), stage.raised_drawn()[0].map(str::to_owned))
    };
    let (seen, raised, flat) = run(1.0, 0.0, 150);
    assert_eq!((seen[149], raised.as_deref(), flat), ((1.0, 0.0), Some("wave"), None));
    let (seen, raised, flat) = run(0.0, 1.0, 180);
    assert_eq!((seen[179], raised.as_deref(), flat.as_deref()), ((0.0, 1.0), Some("chest"), Some("chest")));
    assert!(seen.iter().position(|s| s.1 == 1.0).unwrap() < 90);
    let (seen, raised, flat) = run(1.0, 0.0, 180);
    assert_eq!((seen[179], raised.as_deref(), flat), ((1.0, 0.0), Some("wave"), None));
    let (seen, raised, _) = run(0.0, 0.0, 180);
    assert_eq!((seen[179], raised), ((1.0, 0.0), None));
}

#[test]
fn asked_for_another_modelled_gesture_as_it_makes_way_the_arm_stays_where_it_hangs_till_it_is_wholly_in() {
    // The bake figure with a third gesture on her left, a point drawn alone.
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/fixtures/bake-figure/");
    let mut m: Value = serde_json::from_slice(&std::fs::read(format!("{dir}manifest.json")).unwrap()).unwrap();
    let layers = m["anime25dPlayback"]["layers"].as_array_mut().unwrap();
    let mut point = layers.iter().find(|l| l["name"] == "arm-variant-chest-left").unwrap().clone();
    point["name"] = serde_json::json!("arm-variant-point-left");
    point["armVariant"] = serde_json::json!({"gesture": "point"});
    layers.push(point);
    let rig = crate::package::Rig::read(&serde_json::to_vec(&m).unwrap(), &std::fs::read(format!("{dir}atlas.png")).unwrap()).unwrap();
    let mesh = crate::mesh::Mesh::build(&rig.playback).unwrap();
    let mut stage = crate::Stage::new(&rig.playback, &mesh, Some(&rig.atlas));
    let mut t = 0.0;
    let mut run = |key: crate::driver::Key, frames: usize| {
        let mut d = crate::Driver::default();
        d[key] = 1.0;
        for i in 0..frames {
            t += 1.0 / 60.0;
            let pose = stage.step(&rig.playback, &mesh, &crate::StageFrame::new(t, 1.0 / 60.0, &d));
            let half = pose.arms.iter().find(|a| !a.leaving && a.side == 0 && a.frame.presence < 1.0);
            assert!(half.is_none_or(|a| a.frame.hanging > 0.999), "frame {i}: half in at {:?}", half.map(|a| a.frame.hanging));
        }
        stage.raised()[0].map(str::to_owned)
    };
    use crate::driver::Key::{handChestL, handPointL, handWaveL};
    for gap in (55..=85).step_by(3) {
        assert_eq!(run(handWaveL, 120).as_deref(), Some("wave"));
        run(handPointL, gap);
        assert_eq!(run(handChestL, 150).as_deref(), Some("chest"), "after {gap} frames");
    }
}

#[test]
fn a_busts_plain_sleeve_goes_over_into_its_gestures_and_one_trimmed_there_does_not() {
    use super::look::{band, plain_lifted};
    assert_eq!([0.49, 0.4, 0.34, 0.33, 0.3].map(plain_lifted), [true, true, true, false, false]);
    assert_eq!(band(None, false), [0.0; 3]);
    assert_eq!(band(Some([0.3, 0.62]), true), [0.3, 0.62, 2.0]);
    assert_eq!(band(Some([0.3, 0.62]), false), [0.3, 0.62, 1.0]);
}

/// `arm3DFootOf`: a bust's foot is her body's, with her arms' outermost beyond it, while a piece swinging on its own rests
/// on it.
#[test]
fn a_busts_foot_is_her_bodys_with_her_arms_outermost_while_a_swinging_piece_rests_on_it() {
    use super::side::{Followed, foot_of};
    // A bust cut at y = 100: the cardigan's body and a sleeve either side rest on it, and so does a front panel split off
    // the cardigan that swings as it will (`piecePhysics`), and a ribbon hanging from its knot (`earwearPhysics`).
    let sleeve = [[0.0, 0.0], [40.0, 0.0], [0.0, 100.0], [20.0, 100.0], [40.0, 100.0]];
    let body = [[30.0, 0.0], [120.0, 0.0], [30.0, 100.0], [120.0, 100.0]];
    let front = [[35.0, 0.0], [70.0, 0.0], [35.0, 100.0], [70.0, 100.0]];
    let ribbon = [[80.0, 60.0], [90.0, 60.0], [80.0, 100.0], [90.0, 100.0]];
    let other = [[110.0, 0.0], [150.0, 0.0], [110.0, 100.0], [130.0, 100.0], [150.0, 100.0]];
    let within = [[50.0, 0.0], [60.0, 0.0], [50.0, 100.0], [60.0, 100.0]];
    let rest: [&[[f32; 2]]; 6] = [&sleeve, &body, &front, &ribbon, &other, &within];
    let foot = |shown: &[usize]| foot_of(&rest, shown, 100.0, |i| i == 2 || i == 3, |i| i == 0 || i >= 4);
    let at = |of: &[[usize; 2]]| of.iter().map(|&[layer, vertex]| Followed { layer, vertex }).collect::<Vec<_>>();
    assert_eq!(foot(&[0, 1, 2, 3, 4]), at(&[[1, 2], [1, 3], [0, 2], [4, 4]]));
    // None swinging on it, or no body of hers there: all that rests on it.
    assert_eq!(foot(&[0, 1, 4]), at(&[[0, 2], [0, 3], [0, 4], [1, 2], [1, 3], [4, 2], [4, 3], [4, 4]]));
    assert_eq!(foot(&[0, 2]), at(&[[0, 2], [0, 3], [0, 4], [2, 2], [2, 3]]));
    // An arm within her body's width gives it nothing.
    assert_eq!(foot(&[5, 1, 2]), at(&[[1, 2], [1, 3]]));
}
