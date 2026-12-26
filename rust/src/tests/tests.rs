use serde_json::json;

use crate::*;
use crate::split::{Art, Pixels};

pub(crate) fn layer(name: &str, role: &str, side: Option<&str>, fade: Option<&str>, [x, y, w, h]: [f32; 4]) -> serde_json::Value {
    json!({"name": name, "role": role, "group": "head", "side": side, "fade": fade, "phys": null,
           "x": x, "y": y, "w": w, "h": h, "z": 0, "depth": 1,
           "atlas": {"x": 0.0, "y": 0.0, "w": 0.5, "h": 0.5}, "strands": []})
}

pub(crate) fn manifest(layers: Vec<serde_json::Value>) -> Vec<u8> {
    // The parts every package names: open and shut eyes, and the five mouths.
    let parts: Vec<serde_json::Value> = [("eye-left", "open"), ("eye-right", "open"), ("eye-left", "closed"), ("eye-right", "closed")]
        .into_iter()
        .chain(["closed", "open", "wide", "round", "narrow"].map(|v| ("mouth", v)))
        .map(|(slot, variant)| json!({"id": format!("a25d-{slot}-{variant}"), "slot": slot, "variant": variant}))
        .collect();
    serde_json::to_vec(&json!({
        "schemaVersion": 1,
        "parts": parts,
        "anime25dPlayback": {
            "kind": "anime-2.5d-rig", "version": 7, "engine": "Anime2.5DRig",
            "pixelCanvas": {"width": 300, "height": 400},
            "anchors": {"bodyPivot": {"x": 150, "y": 400}, "neckPivot": {"x": 150, "y": 220}, "neckBottom": 240,
                        "neckTop": 200, "faceScale": 1, "face": {"x0": 90, "x1": 210, "y0": 60, "y1": 200, "cx": 150, "cy": 130},
                        "mouth": {"x0": 140, "x1": 160, "y0": 170, "y1": 180, "cx": 150, "cy": 175},
                        "eyeL": {"x0": 100, "x1": 140, "y0": 100, "y1": 120, "icx": 120, "icy": 110, "closeY": 114},
                        "eyeR": {"x0": 160, "x1": 200, "y0": 100, "y1": 120, "icx": 180, "icy": 110, "closeY": 114}},
            "layers": layers,
            "shellProfile": crate::tests_support::quiet_shell(),
            "mouthProfile": crate::tests_support::quiet_mouth(),
        }
    }))
    .unwrap()
}

pub(crate) fn sample() -> Playback {
    Playback::read(&manifest(vec![
        layer("face", "face", None, None, [0.0, 0.0, 300.0, 400.0]),
        layer("mouth-close", "mouth-close", None, Some("mouthClose"), [140.0, 170.0, 20.0, 10.0]),
        layer("mouth-open", "mouth-open", None, Some("mouthOpen"), [140.0, 170.0, 20.0, 10.0]),
        layer("eyewhite-L", "eyewhite", Some("L"), Some("eyeOpen"), [100.0, 100.0, 40.0, 20.0]),
        layer("irides-L", "irides", Some("L"), Some("eyeOpen"), [110.0, 100.0, 20.0, 20.0]),
        layer("eye-close-L", "eye-close", Some("L"), Some("eyeClose"), [100.0, 100.0, 40.0, 20.0]),
        layer("irides", "irides", None, None, [0.0, 0.0, 10.0, 10.0]),
        layer("accent-blush", "accent-blush", None, Some("accentBlush"), [0.0, 0.0, 10.0, 10.0]),
    ]))
    .unwrap()
}

#[test]
fn only_a_v7_playback_with_sound_geometry_is_read() {
    let playback = sample();
    assert_eq!(playback.layers.len(), 8);
    assert_eq!(playback.layers[3].eye(), Eye::White(Side::Left));
    assert_eq!(playback.layers[4].eye(), Eye::Iris(Side::Left));
    let mut wrong: serde_json::Value = serde_json::from_slice(&manifest(vec![layer("face", "face", None, None, [0.0, 0.0, 1.0, 1.0])])).unwrap();
    wrong["anime25dPlayback"]["version"] = json!(6);
    assert!(Playback::read(&serde_json::to_vec(&wrong).unwrap()).is_err());
    assert!(Playback::read(&manifest(vec![layer("face", "face", None, None, [0.0, 0.0, -1.0, 1.0])])).is_err());
    assert!(Playback::read(&manifest(vec![])).is_err());
    assert!(Playback::read(br#"{"schemaVersion":1}"#).is_err());
}

#[test]
fn each_layer_is_a_grid_finer_at_the_eyes_and_mouth() {
    let playback = sample();
    let mesh = Mesh::build(&playback).unwrap();
    let count = |layer: u32| mesh.vertices.iter().filter(|v| v.layer == layer).count();
    // The face turns with her head, vertex by vertex: cells 3% of her face's width (120), at
    // least 4 px, so 75 columns and 100 rows (`headTurnCell`).
    assert_eq!(count(0), 76 * 101);
    // A mouth is at least 6 × 4 cells.
    assert_eq!(count(1), 7 * 5);
    // An eye white: cells of 4 × (120 / 333) px, at least 16 rows.
    assert_eq!(count(3), 29 * 17);
    // The sideless iris is not drawn.
    assert_eq!(count(6), 0);
    assert_eq!(mesh.mask_indices.len(), 28 * 16 * 6);
    let range = mesh.ranges[3].clone().unwrap();
    assert_eq!(mesh.rest[range.start], [100.0, 100.0]);
    assert_eq!((mesh.rest[range.end - 1], mesh.vertices[range.end - 1].uv), ([140.0, 120.0], [0.5, 0.5]));
    assert!(mesh.indices.iter().all(|&i| (i as usize) < mesh.rest.len()));
    // What is not on her head keeps cells of 42 × 0.6 px.
    let mut top = layer("topwear", "topwear", None, None, [0.0, 200.0, 300.0, 200.0]);
    top["group"] = json!("body");
    let body = Playback::read(&manifest(vec![top])).unwrap();
    assert_eq!(Mesh::build(&body).unwrap().rest.len(), 13 * 9);
    // With a face profile, her face is cut along it too: a quarter of a third of her head's
    // width either side of its middle, 17 lines (`face-profile-grid`).
    let profiled = Playback::read(&manifest_with(vec![layer("face", "face", None, None, [0.0, 0.0, 300.0, 400.0])], json!({"shellProfile": shell()}))).unwrap();
    let mesh = Mesh::build(&profiled).unwrap();
    let step = 110.0 * 0.34 / 4.0;
    for i in [-8.0, -1.0, 3.0, 8.0] {
        let x = (150.0 + i * step) as f32;
        assert!(mesh.rest.iter().any(|p| (p[0] - x).abs() < 1e-3), "{x}");
    }
    // Those cuts are uneven, so each vertex reads her drawing where it stands, not by its count.
    for (p, vertex) in mesh.rest.iter().zip(&mesh.vertices) {
        assert!((vertex.uv[0] - p[0] / 300.0 * 0.5).abs() < 1e-5, "{p:?} {:?}", vertex.uv);
        assert!((vertex.uv[1] - p[1] / 400.0 * 0.5).abs() < 1e-5, "{p:?} {:?}", vertex.uv);
    }
}

#[test]
fn the_head_rolls_as_the_mac_maps_it_and_offsets_mix_softly() {
    for roll in [0.0, 0.05, -0.2, 0.42] {
        assert!((head_roll(angle_z_for_roll(roll) as f64) as f32 - roll).abs() < 1e-4, "{roll}");
    }
    let mut d = Driver::default();
    d[Key::brow] = 0.9;
    d.mix(Key::brow, 0.5);
    assert!(d[Key::brow] > 0.9 && d[Key::brow] < 1.0);
    d.mix(Key::brow, -2.0);
    assert!(d[Key::brow] < -0.8);
}

#[test]
fn the_atlas_is_premultiplied_and_drawn_with_two_smaller_levels() {
    let mut px = [200, 100, 50, 128];
    premultiply(&mut px);
    assert_eq!(px, [100, 50, 25, 128]);
    let atlas = Atlas::decode(&png_bytes(5, 3, [255, 0, 0, 128])).unwrap();
    // Level 0 here; the two under it are made on the GPU, as the reference player's are.
    assert_eq!((atlas.levels.len(), atlas.level_count()), (1, 3));
    assert_eq!(&atlas.levels[0][..4], &[128, 0, 0, 128]);
    assert!(Atlas::decode(b"not a png").is_err());
}

pub(crate) fn png_bytes(width: u32, height: u32, rgba: [u8; 4]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(&rgba.repeat((width * height) as usize)).unwrap();
    writer.finish().unwrap();
    out
}

/// `layers`' manifest with `extra` added to its playback.
fn manifest_with(layers: Vec<serde_json::Value>, extra: serde_json::Value) -> Vec<u8> {
    let mut m: serde_json::Value = serde_json::from_slice(&manifest(layers)).unwrap();
    for (k, v) in extra.as_object().unwrap() {
        m["anime25dPlayback"][k] = v.clone();
    }
    serde_json::to_vec(&m).unwrap()
}

fn lattice(dx: f64) -> serde_json::Value {
    json!({"box": [0, 0, 300, 400], "grid": 2, "back": [dx, 0, dx, 0, dx, 0, dx, 0]})
}

fn shell() -> serde_json::Value {
    json!({"version": 1, "source": "anchor-derived", "enabled": true, "blend": 0.5,
           "head": {"centerX": 150, "centerY": 130, "radiusX": 110, "radiusY": 120, "radiusZ": 90},
           "hair": {"centerX": 150, "centerY": 120, "radiusX": 125, "radiusY": 135, "radiusZ": 95,
                    "frontGap": 0.18, "frontBulge": 1, "backDepth": 0.35, "crownRound": 0.22,
                    "hairlinePin": {"enabled": false, "mode": "rectangle", "centerX": 0, "centerY": -0.45, "halfWidth": 1.1, "halfHeight": 0.32, "feather": 0.06}},
           "faceProfile": {"enabled": true, "startY": 60, "endY": 200,
                           "points": [{"v": 0.06, "z": 0.1}, {"v": 0.45, "z": 0.02}, {"v": 0.6, "z": 0.3}, {"v": 0.7, "z": 0.06}, {"v": 0.9, "z": 0.14}]},
           "torso": {"enabled": false, "blend": 0, "centerX": 150, "radiusX": 100, "radiusZ": 60}})
}

#[test]
fn a_sticker_face_has_her_eyes_as_the_web_decides_it() {
    // `BasicDriving.step`'s `suppressed`, read off the TypeScript player for each (aimed at, drawn now): a sticker face
    // aimed at counts as far as her special eyes aimed at leave it (`resolveAnime25DStickerTargets`).
    use crate::driver::Key;
    type Set<'a> = &'a [(Key, f64)];
    let cases: [(Set, Set, bool); 13] = [
        // Just past the line, but a little crying, dizziness or squeezing holds it under: not hers.
        (&[(Key::maniac, 0.0301), (Key::eyeCry, 0.01)], &[], false),
        (&[(Key::silly, 0.0301), (Key::eyeDizzy, 0.01)], &[], false),
        (&[(Key::lovestruck, 0.0301), (Key::eyeSqueeze, 0.01)], &[], false),
        (&[(Key::maniac, 0.5)], &[], true),
        (&[], &[(Key::lovestruck, 0.04)], true),
        (&[(Key::maniac, 1.0), (Key::eyeDizzy, 1.0)], &[], true),
        (&[(Key::silly, 0.02)], &[(Key::silly, 0.02), (Key::eyeSqueeze, 0.025)], false),
        (&[(Key::lovestruck, 0.2), (Key::eyeSqueeze, 0.02)], &[], true),
        // Her special eyes as drawn count too.
        (&[], &[(Key::eyeCry, 0.04)], true),
        // A number that is NaN leaves them all NaN (`Math.max`): no sticker face. A special eye aimed at that is
        // infinite counts by itself.
        (&[(Key::maniac, 0.5)], &[(Key::maniac, f64::NAN)], false),
        (&[(Key::maniac, 0.5), (Key::eyeCry, f64::INFINITY)], &[], true),
        // A sticker face aimed at that is not finite is none (`finiteOrZero`): the others still count.
        (&[(Key::maniac, f64::NAN), (Key::silly, 0.5)], &[], true),
        (&[(Key::maniac, f64::INFINITY)], &[], false),
    ];
    for (aimed, drawn, web) in cases {
        let (mut working, mut current) = (Driver::default(), Driver::default());
        for &(k, v) in aimed {
            working[k] = v;
        }
        for &(k, v) in drawn {
            current[k] = v;
        }
        assert_eq!(crate::rebound::sticker_eyes(&current, &working), web, "aimed {aimed:?}, drawn {drawn:?}");
    }
}

#[test]
fn her_irises_give_with_a_blink_and_settle_and_hold_still_under_a_sticker_face() {
    use crate::rebound::IrisRebound;
    let dt = 1.0 / 60.0;
    let tf = dt as f32;
    // A blink: shut over 0.07 s, held, open over 0.16 s.
    let open = |t: f32| if t < 1.0 { 1.0 } else if t < 1.07 { 1.0 - (t - 1.0) / 0.07 } else if t < 1.11 { 0.0 } else { ((t - 1.11) / 0.16).min(1.0) };
    let run = |suppressed: bool| {
        let mut r = IrisRebound::new();
        let (mut t, mut most) = (0.0, 0.0f32);
        while t < 3.0 {
            r.step(dt, open(t), 0.0, [0.0, 0.0], suppressed);
            most = most.max((r.scale[1] - 1.0).abs());
            t += tf;
        }
        (most, r.scale)
    };
    let (most, settled) = run(false);
    // It swells a few percent, never past its limit, and comes back to rest within the three seconds.
    assert!(most > 0.01 && most < 0.12, "{most}");
    assert_eq!(settled, [1.0, 1.0]);
    assert_eq!(run(true).0, 0.0);
}

#[test]
fn a_keyed_heads_gaze_adds_to_the_drawn_look_within_the_reach_at_rest() {
    use crate::face::room;
    // Drawn looking straight: the gaze goes its full way either side.
    assert_eq!(room(0.0, 0.0, 11.0, 11.0), 11.0);
    assert_eq!(room(0.0, 0.0, -11.0, 11.0), -11.0);
    // Drawn already looking 8 to the right: only 3 more that way, the full way back.
    assert_eq!(room(0.0, 8.0, 11.0, 11.0), 3.0);
    assert_eq!(room(0.0, 8.0, -11.0, 11.0), -11.0);
    // Drawn past the reach: the gaze cannot push further, nor is the drawn look undone.
    assert_eq!(room(0.0, 14.0, 5.0, 11.0), 0.0);
    assert_eq!(room(0.0, 14.0, -20.0, 11.0), -20.0);
}

#[test]
fn between_two_mouths_at_an_even_balance_her_mouth_is_bridged_as_measured() {
    let layers = vec![
        layer("face", "face", None, None, [0.0, 0.0, 300.0, 400.0]),
        layer("mouth-close", "mouth-close", None, Some("mouthClose"), [140.0, 170.0, 20.0, 10.0]),
        layer("mouth-open", "mouth-open", None, Some("mouthOpen"), [140.0, 170.0, 20.0, 10.0]),
    ];
    let mut profile = crate::tests_support::quiet_mouth();
    for bridge in profile["bridges"].as_array_mut().unwrap() {
        (bridge["widthScale"], bridge["heightScale"], bridge["neutralization"], bridge["centerOffsetX"]) = (json!(0.8), json!(0.9), json!(0.5), json!(2.0));
    }
    let whole = Playback::read(&manifest_with(layers.clone(), json!({"mouthProfile": profile}))).unwrap();
    let table = whole.mouth_bridges().unwrap();
    assert!((0..6).all(|a| (0..6).all(|b| table[a][b] == if a == b { [1.0, 1.0, 0.0, 0.0, 0.0] } else { [0.8, 0.9, 0.5, 2.0, 0.0] })));
    // Made unsound since she was read, it is not used.
    let mut wild = whole.clone();
    wild.mouth_profile.as_mut().unwrap().bridges[0].width_scale = 0.5;
    assert!(wild.mouth_bridges().is_none());
    let plain = Playback::read(&manifest(layers)).unwrap();
    // Half open, shut and open are evenly called for: the bridge narrows and shifts it.
    let mut d = Driver::default();
    let presence = |o: f64| crate::face::mouth_scores(&{ let mut d = Driver::default(); d[Key::mouthOpen] = o; d });
    let half = (0..1000).map(|i| i as f64 / 1000.0).min_by(|a, b| { let s = presence(*a); (s[0] - s[1]).abs().total_cmp(&{ let t = presence(*b); (t[0] - t[1]).abs() }) }).unwrap();
    d[Key::mouthOpen] = half;
    let shape = |p: &Playback| Figure::new(p, &Mesh::build(p).unwrap()).mouth(&d).unwrap();
    let (bridged, unbridged) = (shape(&whole), shape(&plain));
    assert!((bridged.width / unbridged.width - 0.8).abs() < 0.02, "{} {}", bridged.width, unbridged.width);
    // Clearly shut, there is nothing to bridge.
    let shut = Driver::default();
    let figure = Figure::new(&whole, &Mesh::build(&whole).unwrap());
    let plain_figure = Figure::new(&plain, &Mesh::build(&plain).unwrap());
    assert_eq!(figure.mouth(&shut).unwrap().width, plain_figure.mouth(&shut).unwrap().width);
}

#[test]
fn an_earring_lags_her_head_swings_and_hangs_by_its_weight() {
    use crate::earwear::Pendulum;
    let mut p = Pendulum::new(180.0, 490.0, 1.0, None);
    let mut t = 0.0;
    let step = |p: &mut Pendulum, x: f64, roll: f64, t: &mut f64| {
        p.step(x, 600.0, roll, *t, 0.0, 0.0, true);
        *t += 1.0 / 60.0;
    };
    for _ in 0..30 {
        step(&mut p, 400.0, 0.0, &mut t);
    }
    assert_eq!(p.roll, 0.0);
    // Her head sets off to the right: the earring's foot is left behind, to the left.
    for i in 0..12 {
        step(&mut p, 400.0 + 4.0 * i as f64, 0.0, &mut t);
    }
    let lag = p.roll;
    assert!(lag > 0.02, "{lag}");
    // It settles, and on a tilted head hangs nearly straight down, not tilted with it.
    for _ in 0..180 {
        step(&mut p, 444.0, 0.4, &mut t);
    }
    assert!((p.roll - 0.06).abs() < 0.01, "{}", p.roll);
    // A jump (she reappears elsewhere) puts it back on her head at once.
    step(&mut p, 900.0, 0.4, &mut t);
    assert_eq!((p.roll, p.pitch), (0.4, 0.0));
}

#[test]
fn without_her_physics_an_earring_and_her_soft_parts_rest_as_she_is_posed() {
    use crate::earwear::Pendulum;
    // An earring follows her head's turn at once, unswung (`earwearPhysics.ts`, not `enabled`).
    let mut p = Pendulum::new(180.0, 490.0, 1.0, None);
    for i in 0..30 {
        p.step(400.0 + 6.0 * i as f64, 600.0, 0.3, i as f64 / 60.0, 0.0, 0.0, false);
        assert_eq!((p.roll, p.pitch), (0.3, 0.0));
    }
    // Turned on again, it swings from there.
    p.step(600.0, 600.0, 0.3, 0.5, 0.0, 0.0, true);
    p.step(640.0, 600.0, 0.3, 0.5 + 1.0 / 60.0, 0.0, 0.0, true);
    assert!(p.roll != 0.3);
    // Her soft parts rest where their anchor is, however it moves (`jellyVolume.ts`, not `dynamic`).
    let mut jelly = crate::volume::Jelly::default();
    for i in 0..30 {
        jelly.step(&crate::volume::SLEEVE, [0.0, 10.0 * (i * i) as f64], [0.0, 1.0], 100.0, 1.0 / 60.0, false);
        assert_eq!((jelly.stretch, jelly.sway), (0.0, 0.0));
    }
}

#[test]
fn an_earring_is_set_where_it_hangs_by_her_first_frame_with_time_in_it() {
    use crate::earwear::Pendulum;
    // A first frame with no time in it hangs it on her head but does not set it there: the next,
    // timed, frame sets it afresh where her head has moved, rather than swinging from the first.
    let mut p = Pendulum::new(180.0, 490.0, 1.0, None);
    p.first_step(400.0, 600.0, 0.0, 0.0, 0.0, 0.0, 0.0, true);
    p.first_step(460.0, 600.0, 0.3, 1.0 / 60.0, 0.0, 0.0, 1.0 / 60.0, true);
    let mut fresh = Pendulum::new(180.0, 490.0, 1.0, None);
    fresh.first_step(460.0, 600.0, 0.3, 1.0 / 60.0, 0.0, 0.0, 1.0 / 60.0, true);
    assert_eq!((p.roll, p.pitch), (fresh.roll, fresh.pitch));
    // Once set, a frame with no time in it neither resets it nor moves it on.
    p.first_step(500.0, 600.0, 0.3, 1.0 / 60.0, 0.0, 0.0, 0.0, true);
    p.first_step(520.0, 600.0, 0.3, 2.0 / 60.0, 0.0, 0.0, 1.0 / 60.0, true);
    fresh.first_step(520.0, 600.0, 0.3, 2.0 / 60.0, 0.0, 0.0, 1.0 / 60.0, true);
    assert_eq!((p.roll, p.pitch), (fresh.roll, fresh.pitch));
    assert!(p.roll != 0.3, "{}", p.roll);
}

#[test]
fn an_earring_made_to_hang_still_hangs_as_it_rests_from_where_its_first_two_frames_find_its_host() {
    // earwearPhysics.test.ts: not carried as drawn and then swung by the jump.
    use crate::earwear::Pendulum;
    let mut settled = Pendulum::new(100.0, 450.0, 1.0, None);
    for i in 0..600 {
        settled.step(420.0, 300.0, 0.4, i as f64 / 60.0, 0.0, 0.0, true);
    }
    let mut p = Pendulum::new(100.0, 450.0, 1.0, None);
    p.hang_still();
    // Its first frame finds the host where bones not yet posed have it; a repeat of a frame does not count.
    p.step(400.0, 300.0, 0.0, 0.0, 0.0, 0.0, true);
    p.step(400.0, 300.0, 0.0, 0.0, 0.0, 0.0, true);
    assert_eq!(p.hanging_frames(), 1);
    for i in 1..60 {
        p.step(420.0, 300.0, 0.4, i as f64 / 60.0, 0.0, 0.0, true);
        if i == 1 {
            // Where the spring below rests: a share of the host's roll, and no pitch.
            assert_eq!((p.roll, p.pitch, p.hanging_frames()), (0.4 * 0.15, 0.0, 0));
        }
        assert!((p.roll - settled.roll).abs() < 1e-5 && (p.pitch - settled.pitch).abs() < 1e-5, "frame {i}: {} {}", p.roll, settled.roll);
    }
    // Left to itself, it starts carried as drawn and swings.
    let mut q = Pendulum::new(100.0, 450.0, 1.0, None);
    q.step(400.0, 300.0, 0.0, 0.0, 0.0, 0.0, true);
    q.step(420.0, 300.0, 0.4, 1.0 / 60.0, 0.0, 0.0, true);
    assert!((q.roll - settled.roll).abs() > 0.04, "{} {}", q.roll, settled.roll);
    // Without her physics it is not held: it rests on its host as ever, and is left to swing once she has it.
    let mut off = Pendulum::new(100.0, 450.0, 1.0, None);
    off.hang_still();
    off.step(400.0, 300.0, 0.4, 0.0, 0.0, 0.0, false);
    assert_eq!((off.roll, off.hanging_frames()), (0.4, 2));
}

#[test]
fn a_part_profile_that_does_not_read_is_left_out() {
    let part = json!({"name": "earring", "layer": "face", "separate": true, "box": [0, 0, 10, 40], "anchor": [5, 0], "bone": "head", "motion": "dangle", "material": "metal", "stiffness": 0.6, "weight": 0.5});
    let read = Playback::read(&manifest_with(vec![layer("face", "face", None, None, [0.0, 0.0, 300.0, 400.0])], json!({"partProfile": {"version": 1, "source": "ai-vision", "parts": [part]}}))).unwrap();
    assert_eq!(read.part_profile.unwrap().parts[0].motion, crate::package::PartMotion::Dangle);
    let odd = json!({"version": 1, "source": "ai-vision", "parts": [{"name": "x", "motion": "spin"}]});
    let read = Playback::read(&manifest_with(vec![layer("face", "face", None, None, [0.0, 0.0, 300.0, 400.0])], json!({"partProfile": odd}))).unwrap();
    assert!(read.part_profile.is_none());
}

#[test]
fn an_earring_goes_behind_her_face_as_her_head_turns_its_side_away() {
    let mut playback = Playback::read(&manifest(vec![
        layer("face", "face", None, None, [0.0, 0.0, 300.0, 400.0]),
        layer("earring-left", "earwear", None, None, [60.0, 150.0, 20.0, 60.0]),
        layer("earring-right", "earwear", None, None, [220.0, 150.0, 20.0, 60.0]),
        layer("pendant", "earwear", None, None, [145.0, 200.0, 10.0, 30.0]),
    ]))
    .unwrap();
    let hold = |x: f64, y: f64| crate::attach::Held::Rigid(crate::attach::Hold { host: 0, anchor: [x, y], coiffure: false, patch: None });
    playback.attachments = vec![(1, hold(70.0, 155.0)), (2, hold(230.0, 155.0)), (3, hold(150.0, 202.0))];
    let mesh = Mesh::build(&playback).unwrap();
    let mut earwear = crate::earwear::Earwear::new(&playback, &mesh, None);
    // Facing you, both show; turned toward +x the right of the picture goes behind.
    assert!(earwear.behind(0.0).is_empty());
    assert_eq!(earwear.behind(30f64.to_radians().sin()), [(2, 1.0)]);
    assert!(earwear.behind(0.0).is_empty(), "and back");
    // Swaying about where it changes, it changes once.
    let degrees = [0.0, 1.5, 2.1, 1.9, 2.1, 1.5, 2.5, 8.0, 13.0, 8.0, 2.0, 0.5, -0.1, 0.5, 1.9];
    let seen = degrees.map(|d: f64| earwear.behind(d.to_radians().sin()).len());
    assert_eq!(seen, [0, 0, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 0, 0, 0]);
    // The other way, the left; one in front of her face never hides.
    assert_eq!(earwear.behind(-0.5), [(1, 1.0)]);
    // On a long ear, standing out past her cheek however far she turns, neither does the one there.
    let mut elf = Playback::read(&manifest(vec![
        layer("face", "face", None, None, [100.0, 0.0, 200.0, 400.0]),
        layer("ears", "ears", None, None, [40.0, 100.0, 80.0, 60.0]),
        layer("earring-left", "earwear", None, None, [100.0, 150.0, 20.0, 60.0]),
        layer("earring-right", "earwear", None, None, [280.0, 150.0, 20.0, 60.0]),
    ]))
    .unwrap();
    (elf.anchors.face.x0, elf.anchors.face.x1) = (100.0, 300.0);
    elf.attachments = vec![(2, hold(110.0, 155.0)), (3, hold(290.0, 155.0))];
    let mesh = Mesh::build(&elf).unwrap();
    let mut on_elf = crate::earwear::Earwear::new(&elf, &mesh, None);
    assert!(on_elf.behind(-0.5).is_empty());
    assert_eq!(on_elf.behind(0.5), [(3, 1.0)], "her other ear is a plain one");
    // One attached to nothing is on no side of her head (`earSide` is set only with its attachment): it never hides.
    playback.attachments.retain(|(layer, _)| *layer != 2);
    let mut earwear = crate::earwear::Earwear::new(&playback, &mesh, None);
    assert!(earwear.behind(30f64.to_radians().sin()).is_empty());
    assert_eq!(earwear.behind(-0.5), [(1, 1.0)]);
}

#[test]
fn an_earring_one_of_whose_layers_lies_over_her_face_stays_in_front_of_it_all_of_it() {
    // Her face across the middle; a drop beside it, touching a chain that is clear of it or runs over it.
    let gold = |_: f32, _: f32| [210, 170, 60, 255];
    let skin = |_: f32, _: f32| SKIN;
    let far = |chain: [f32; 4]| {
        let layers: [Painted; 3] = [
            ("face", "face", [40.0, 20.0, 100.0, 100.0], 0, &skin),
            ("drop", "earwear", [142.0, 60.0, 10.0, 40.0], 100, &gold),
            ("chain", "earwear", chain, 112, &gold),
        ];
        let (mut playback, rgba) = painted(&layers);
        (playback.anchors.face.x0, playback.anchors.face.x1) = (40.0, 140.0);
        let held = crate::attach::Held::Rigid(crate::attach::Hold { host: 0, anchor: [146.0, 62.0], coiffure: false, patch: None });
        playback.attachments = vec![(1, held), (2, held)];
        let atlas = Atlas { width: 256, height: 256, levels: vec![rgba] };
        crate::earwear::Earwear::new(&playback, &Mesh::build(&playback).unwrap(), Some(&atlas)).behind(0.5)
    };
    assert_eq!(far([144.0, 96.0, 40.0, 6.0]), [(1, 1.0), (2, 1.0)]);
    // A pixel's touch of her face's edge is nothing.
    assert_eq!(far([139.0, 96.0, 40.0, 6.0]), [(1, 1.0), (2, 1.0)]);
    assert!(far([104.0, 96.0, 40.0, 6.0]).is_empty());
}

#[test]
fn her_torso_follows_a_share_of_her_head_across_its_cylinder() {
    use crate::package::TorsoProfile;
    use crate::torso::{Torso, offset_x};
    let mut torso = Torso::default();
    let mut yaw = 0.0;
    for _ in 0..120 {
        yaw = torso.step(1.0, 0.0, 1.0 / 60.0, 1.0, false, (0.0, 0.0));
    }
    assert!((yaw - 0.45).abs() < 1e-3, "{yaw}");
    let p = TorsoProfile { enabled: true, blend: 0.5, center_x: 150.0, radius_x: 100.0, radius_z: 60.0, yaw_follow_scale: Some(1.0), neck_depth: None };
    assert_eq!(offset_x(150.0, &p, 0.0, 1.0), 0.0);
    // Turned toward +x its front carries across that way, its edges less.
    let middle = offset_x(150.0, &p, 0.3, 1.0);
    let edge = offset_x(240.0, &p, 0.3, 1.0);
    assert!(middle > 10.0 && edge.abs() < middle, "{middle} {edge}");
    assert!((offset_x(150.0, &p, 0.3, 0.5) - middle * 0.5).abs() < 1e-9);
    // A follow that is null, a profile out of range or not as it is written, or none at all, is no package, as the
    // TypeScript player refuses it (`isAnime25DShellProfile`): not a torso left out.
    let shell = |torso: Option<serde_json::Value>| {
        let mut s = shell();
        match torso {
            Some(torso) => s["torso"] = torso,
            None => {
                s.as_object_mut().unwrap().remove("torso");
            }
        }
        Playback::read(&manifest_with(vec![layer("face", "face", None, None, [0.0, 0.0, 300.0, 400.0])], json!({"shellProfile": s}))).map(|p| p.shell_profile.torso)
    };
    let given = shell(Some(json!({"enabled": true, "blend": 0.5, "centerX": 150, "radiusX": 100, "radiusZ": 60, "yawFollowScale": 1})));
    assert_eq!(given.unwrap().yaw_follow_scale, Some(1.0));
    // At its bounds (the canvas 300 wide, 400 high), and with keys it does not know: read.
    for (read, follow) in [
        (json!({"enabled": false, "blend": 0, "centerX": 0, "radiusX": 1, "radiusZ": 1}), None),
        (json!({"enabled": true, "blend": 1, "centerX": 300, "radiusX": 300, "radiusZ": 300, "yawFollowScale": 0}), Some(0.0)),
        (json!({"enabled": true, "blend": 0.5, "centerX": 150, "radiusX": 100, "radiusZ": 60, "yawFollowScale": 1, "note": "x"}), Some(1.0)),
    ] {
        assert_eq!(shell(Some(read.clone())).map(|t| t.yaw_follow_scale), Ok(follow), "{read}");
    }
    for refused in [
        json!({"enabled": true, "blend": 0.5, "centerX": 150, "radiusX": 100, "radiusZ": 60, "yawFollowScale": null}),
        json!({"enabled": true, "blend": 0.5, "centerX": 150, "radiusX": 100, "radiusZ": 60, "yawFollowScale": 1.5}),
        json!({"enabled": true, "blend": 0.5, "centerX": 150, "radiusX": 100, "radiusZ": 60, "yawFollowScale": "1"}),
        json!({"enabled": true, "blend": 0.5, "centerX": 150, "radiusX": 100, "radiusZ": 60, "yawFollowScale": -0.1}),
        json!({"enabled": true, "blend": 2, "centerX": 150, "radiusX": 100, "radiusZ": 60}),
        json!({"enabled": true, "blend": -0.1, "centerX": 150, "radiusX": 100, "radiusZ": 60}),
        // (Its bounds the canvas's width, 300, not its height, 400.)
        json!({"enabled": true, "blend": 0.5, "centerX": 350, "radiusX": 100, "radiusZ": 60}),
        json!({"enabled": true, "blend": 0.5, "centerX": -1, "radiusX": 100, "radiusZ": 60}),
        json!({"enabled": true, "blend": 0.5, "centerX": 150, "radiusX": 0.5, "radiusZ": 60}),
        json!({"enabled": true, "blend": 0.5, "centerX": 150, "radiusX": 350, "radiusZ": 60}),
        json!({"enabled": true, "blend": 0.5, "centerX": 150, "radiusX": 100, "radiusZ": 0.5}),
        json!({"enabled": true, "blend": 0.5, "centerX": 150, "radiusX": 100, "radiusZ": 350}),
        json!({"enabled": true, "blend": 0.5, "radiusX": 100, "radiusZ": 60}),
        json!({"enabled": true, "blend": 0.5, "centerX": 150, "radiusZ": 60}),
        json!({"enabled": true, "blend": 0.5, "centerX": 150, "radiusX": 100}),
        json!(1),
        json!("torso"),
        json!({"enabled": 1, "blend": 0.5, "centerX": 150, "radiusX": 100, "radiusZ": 60}),
        json!({"blend": 0.5, "centerX": 150, "radiusX": 100, "radiusZ": 60}),
        json!({"enabled": true, "centerX": 150, "radiusX": 100, "radiusZ": 60}),
        json!(null),
    ] {
        assert!(shell(Some(refused.clone())).is_err(), "{refused}");
    }
    assert!(shell(None).is_err(), "no torso");
}

#[test]
fn a_package_without_her_head_shell_or_its_hairline_pin_mode_is_none() {
    // types.ts (`isPlaybackContent`, `isAnime25DShellProfile`): versions 7 to 9 each carry a `shellProfile`, its
    // hairline pin's `mode` one of the two; else no playback, as the TypeScript player refuses it.
    let face = || vec![layer("face", "face", None, None, [0.0, 0.0, 300.0, 400.0])];
    let without = |shell: Option<serde_json::Value>| {
        let mut m: serde_json::Value = serde_json::from_slice(&manifest_with(face(), json!({}))).unwrap();
        let playback = m["anime25dPlayback"].as_object_mut().unwrap();
        match shell {
            Some(shell) => playback.insert("shellProfile".into(), shell),
            None => playback.remove("shellProfile"),
        };
        Playback::read(&serde_json::to_vec(&m).unwrap())
    };
    assert!(without(Some(shell())).is_ok());
    assert_eq!(without(None).err(), Some(RigError("rig head shell invalid")), "no shell");
    assert_eq!(without(Some(json!(null))).err(), Some(RigError("rig head shell invalid")), "a null shell");
    // One of an older version, with no shell, a null one, or one whose pin names no mode or a null one as before
    // version 7, is refused as that.
    let mut old = shell();
    old["hair"]["hairlinePin"].as_object_mut().unwrap().remove("mode");
    let mut null_mode = shell();
    null_mode["hair"]["hairlinePin"]["mode"] = json!(null);
    for given in [None, Some(json!(null)), Some(old), Some(null_mode)] {
        let mut m: serde_json::Value = serde_json::from_slice(&manifest_with(face(), json!({}))).unwrap();
        let p = m["anime25dPlayback"].as_object_mut().unwrap();
        p.insert("version".into(), json!(6));
        match given {
            Some(shell) => p.insert("shellProfile".into(), shell),
            None => p.remove("shellProfile"),
        };
        assert_eq!(Playback::read(&serde_json::to_vec(&m).unwrap()).err(), Some(RigError("unsupported rig playback version")));
    }
    for version in [8, 9] {
        let mut m = as_eight(&manifest_with(face(), json!({})));
        m["anime25dPlayback"]["version"] = json!(version);
        assert!(Playback::read(&serde_json::to_vec(&m).unwrap()).is_ok(), "version {version}, a shell");
        m["anime25dPlayback"]["shellProfile"] = json!(null);
        assert!(Playback::read(&serde_json::to_vec(&m).unwrap()).is_err(), "version {version}, a null shell");
        m["anime25dPlayback"].as_object_mut().unwrap().remove("shellProfile");
        assert!(Playback::read(&serde_json::to_vec(&m).unwrap()).is_err(), "version {version}, no shell");
    }
    let pin = |mode: Option<serde_json::Value>| {
        let mut s = shell();
        let pin = s["hair"]["hairlinePin"].as_object_mut().unwrap();
        match mode {
            Some(mode) => pin.insert("mode".into(), mode),
            None => pin.remove("mode"),
        };
        Playback::read(&manifest_with(face(), json!({"shellProfile": s}))).map(|p| p.shell_profile.hair.hairline_pin.mode)
    };
    for mode in ["rectangle", "strand-roots"] {
        assert_eq!(pin(Some(json!(mode))).unwrap(), mode);
    }
    for refused in [json!("strand"), json!(""), json!(null), json!(1)] {
        assert!(pin(Some(refused.clone())).is_err(), "{refused}");
    }
    assert_eq!(pin(Some(json!(null))).err(), Some(RigError("rig head shell invalid")), "a null mode");
    assert_eq!(pin(None).err(), Some(RigError("rig head shell invalid")), "no mode");
}

#[test]
fn a_shell_or_torso_that_is_off_turns_and_leans_nothing_with_it() {
    // Every package has a shell now: one that is off, or its torso off, turns her on no cylinder (`torsoShellBlend`);
    // her bust leans as deep as her torso where that is on, whatever her shell (`posture`, as `bodyFrames.ts` reads it).
    let face = || vec![layer("face", "face", None, None, [0.0, 0.0, 300.0, 400.0])];
    let read = |enabled: bool, torso: bool| {
        let mut s = shell();
        s["enabled"] = json!(enabled);
        s["torso"] = json!({"enabled": torso, "blend": 1, "centerX": 150, "radiusX": 100, "radiusZ": 60});
        Playback::read(&manifest_with(face(), json!({"shellProfile": s}))).unwrap()
    };
    assert!(crate::torso::cylinder(&read(true, true), 1.0).is_some());
    assert!(crate::torso::cylinder(&read(false, true), 1.0).is_none(), "its shell off");
    assert!(crate::torso::cylinder(&read(true, false), 1.0).is_none(), "its torso off");
    let mut d = crate::Driver::default();
    d[crate::driver::Key::bodyPitch] = 0.6;
    let pitch = |p: &Playback| crate::posture::Posture::default().field(p, &d, 0.0, 0.0).pitch;
    assert_ne!(pitch(&read(true, true)), pitch(&read(true, false)), "a bust leans as deep as her torso, where it is on");
    assert_eq!(pitch(&read(true, false)), pitch(&read(false, false)));
}

#[test]
fn what_her_top_cuts_off_on_her_head_bends_only_where_her_shell_is_on() {
    // A layer of her head cut off with her top bends with it where her head's shell turns it (`Crop::bind_all`).
    let cloth = |_: f32, _: f32| CLOTH;
    let sleeve = |_: f32, _: f32| [200, 200, 220, 255];
    let crops = |enabled: bool, blend: f64| {
        let (mut playback, rgba) = painted(&[
            ("topwear", "topwear", [0.0, 100.0, 100.0, 100.0], 0, &cloth),
            ("handwear-R", "handwear", [70.0, 120.0, 30.0, 80.0], 100, &sleeve),
            ("hair", "back-hair", [20.0, 120.0, 30.0, 80.0], 140, &sleeve),
        ]);
        playback.layers[2].group = Some("head".into());
        let mut s = shell();
        s["enabled"] = json!(enabled);
        s["blend"] = json!(blend);
        playback.shell_profile = serde_json::from_value(s).unwrap();
        playback.shoulders = crate::shoulder::find(&playback, &Pixels::new(256, 256, rgba.clone()));
        assert!(playback.shoulders.is_some());
        playback.crops = vec![2];
        let mesh = Mesh::build(&playback).unwrap();
        crate::contact::Crop::bind_all(&playback, &mesh, false).len()
    };
    assert_eq!(crops(true, 0.5), 1);
    assert_eq!(crops(false, 0.5), 0, "its shell off");
    assert_eq!(crops(true, 0.0), 0, "its shell not blended in");
}

#[test]
fn a_standing_figure_without_her_chest_neither_leans_nor_turns_on_it() {
    // `Body::new`: her pitch and turn are measured from her chest (`chestProfile`); without one, neither.
    let anchors = json!({"bodyPivot": {"x": 150, "y": 180}, "neckPivot": {"x": 150, "y": 90}, "neckBottom": 100, "groundY": 390, "faceScale": 1,
                         "face": {"x0": 120, "x1": 180, "y0": 20, "y1": 80, "cx": 150, "cy": 50}});
    let mut leg = layer("legwear-L", "legwear", Some("L"), None, [110.0, 180.0, 35.0, 210.0]);
    leg["group"] = json!("body");
    let mut playback = Playback::read(&manifest_with(vec![layer("face", "face", None, None, [120.0, 20.0, 60.0, 60.0]), leg], json!({"anchors": anchors}))).unwrap();
    stand(&mut playback, 150.0, 140.0);
    let mesh = Mesh::build(&playback).unwrap();
    let body = crate::figure::Body::new(&playback, &mesh.ranges, &mesh.rest, None).unwrap();
    assert!(body.turn().is_some() && body.pitch().is_some());
    playback.chest_profile = None;
    let body = crate::figure::Body::new(&playback, &mesh.ranges, &mesh.rest, None).unwrap();
    assert!(body.turn().is_none() && body.pitch().is_none());
}

#[test]
fn a_neck_depth_her_package_gives_is_read_and_one_out_of_range_or_null_refuses_it() {
    // types.ts (`isAnime25DShellProfile`): `neckDepth`, where given, a finite number in [0, 1]; else no playback.
    let read = |neck: Option<serde_json::Value>| {
        let mut s = shell();
        s["torso"] = json!({"enabled": true, "blend": 0.5, "centerX": 150, "radiusX": 100, "radiusZ": 60});
        if let Some(neck) = neck {
            s["torso"]["neckDepth"] = neck;
        }
        Playback::read(&manifest_with(vec![layer("face", "face", None, None, [0.0, 0.0, 300.0, 400.0])], json!({"shellProfile": s})))
            .map(|p| p.shell_profile.torso.neck_depth)
    };
    assert_eq!(read(None), Ok(None));
    for at in [0.0, 0.35, 1.0] {
        assert_eq!(read(Some(json!(at))), Ok(Some(at)), "{at}");
    }
    for refused in [json!(null), json!(-0.01), json!(1.01), json!(40), json!("0.5"), json!(true), json!([0.5])] {
        assert!(read(Some(refused.clone())).is_err(), "{refused}");
    }
    // (Given with a follow too, in range: read.)
    let mut s = shell();
    s["torso"] = json!({"enabled": true, "blend": 0.5, "centerX": 150, "radiusX": 100, "radiusZ": 60, "yawFollowScale": 0.5, "neckDepth": 0.5});
    let read = Playback::read(&manifest_with(vec![layer("face", "face", None, None, [0.0, 0.0, 300.0, 400.0])], json!({"shellProfile": s}))).unwrap();
    let torso = read.shell_profile.torso;
    assert_eq!((torso.yaw_follow_scale, torso.neck_depth), (Some(0.5), Some(0.5)));
    // Nor does her cylinder take one out of range (`RigTorsoProfile.validate`).
    let torso = |neck: f64| crate::package::TorsoProfile { enabled: true, blend: 0.5, center_x: 150.0, radius_x: 100.0, radius_z: 60.0, yaw_follow_scale: None, neck_depth: Some(neck) };
    assert!(torso(1.0).valid(300.0) && torso(0.0).valid(300.0));
    assert!(!torso(1.5).valid(300.0) && !torso(-0.5).valid(300.0) && !torso(f64::NAN).valid(300.0));
}

#[test]
fn not_breathing_she_holds_at_mid_breath() {
    // bodyFrames.ts: `breath = 0.5 + residual · weight`, `breathHead = 0.5 + 0.5 sin(…) · weight`.
    for t in [0.0, 0.7, 1.9, 3.1] {
        assert_eq!(crate::face::breath(t, 0.0), (1.0, 0.8));
        let (body, head) = crate::face::breath(t, 1.0);
        let phase = t * std::f64::consts::PI * 2.0 / 3.4;
        assert!((body - 2.0 * (0.5 + 0.5 * phase.sin())).abs() < 1e-6 && (head - 1.6 * (0.5 + 0.5 * (phase - 0.6).sin())).abs() < 1e-6);
    }
}

#[test]
fn her_chest_moves_after_her_head_and_her_top_rises_with_her_breath() {
    use crate::chest::Chest;
    use crate::torso::offset;
    let chest = |profile: serde_json::Value| {
        let top = json!({"name": "top", "role": "topwear", "group": "body", "x": 0, "y": 300, "w": 300, "h": 100, "depth": 0.9, "z": 1,
                         "atlas": {"x": 0, "y": 0, "w": 0.1, "h": 0.1}});
        let playback = Playback::read(&manifest_with(vec![layer("face", "face", None, None, [0.0, 0.0, 300.0, 400.0]), top], json!({"chestProfile": profile}))).unwrap();
        Chest::new(&playback)
    };
    // This rig's profile, as the import's vision measured it.
    let profile = json!({"centerX": 150, "centerY": 350, "radiusX": 75, "radiusY": 40, "enabled": true, "source": "ai-vision", "version": 2,
                         "visibleScale": 0.44, "motionScale": 0.616, "frequencyScale": 1.012, "supportScale": 0.61, "garmentMotionScale": 0.46, "confidence": 0.66});
    let mut c = chest(profile.clone()).unwrap();
    let mut d = Driver::default();
    let still = c.step(&d, 0.0, 1.0 / 60.0, 1.0, true);
    assert_eq!(still.offset[0], 0.0);
    // A sudden turn leaves the chest behind a moment; held, it settles ahead of what the top carries.
    d[Key::angleX] = 1.0;
    let first = c.step(&d, 1.0 / 60.0, 1.0 / 60.0, 1.0, true);
    let mut held = first;
    for i in 2..120 {
        held = c.step(&d, i as f64 / 60.0, 1.0 / 60.0, 1.0, true);
    }
    assert!(first.offset[0] < held.offset[0] && held.offset[0] > 0.5, "{first:?} {held:?}");
    // The two lobes take it most, the middle less; below the chest nothing.
    let field = held.field;
    assert!((field.weight(0.58, 0.0, 1.0) - 1.0).abs() < 1e-9);
    assert!(field.weight(0.0, 0.0, 1.0) < 0.5 && field.weight(0.58, 1.4, 1.0) == 0.0);
    // Above the chest her top rises as she breathes in, and moves with the chest on it.
    let mut breathing = held;
    breathing.offset = [0.0, 0.0];
    breathing.breath = 1.0;
    let lifted = breathing.breathe([150.0, 320.0], [150.0, 320.0], 150.0, 1.0, 1.0);
    assert!(lifted[1] < 320.0 && lifted[1] > 317.0, "{lifted:?}");
    let pushed = held.breathe([193.5, 350.0], [193.5, 350.0], 150.0, 1.0, 1.0);
    assert!(pushed[0] - 193.5 > held.offset[0] as f32 * 0.9, "{pushed:?}");
    // Turning, her top stands out further over the chest on the side toward you.
    let torso = crate::package::TorsoProfile { enabled: true, blend: 0.5, center_x: 150.0, radius_x: 100.0, radius_z: 60.0, yaw_follow_scale: Some(1.0), neck_depth: None };
    let shape = held.shape.unwrap();
    let flat = offset([193.5, 350.0], &torso, 0.3, 1.0, None, 1.0);
    let swollen = offset([193.5, 350.0], &torso, 0.3, 1.0, Some((&shape, 1.0, 1.0)), 1.0);
    assert!(swollen > flat, "{flat} {swollen}");
    // Off (a man's), hers neither moves nor swells however she is seen to have one, and her top breathes about its place.
    let mut off = profile.clone();
    off["enabled"] = json!(false);
    let mut c = chest(off).unwrap();
    for i in 0..30 {
        d[Key::angleX] = if i % 10 < 5 { 1.0 } else { -1.0 };
        let still = c.step(&d, i as f64 / 60.0, 1.0 / 60.0, 1.0, true);
        assert!(still.offset == [0.0, 0.0] && still.stretch == 0.0 && still.volume == 1.0 && still.shape.is_none(), "{still:?}");
        assert_eq!(still.region_y, 350.0);
        assert!(still.breathe([150.0, 320.0], [150.0, 320.0], 150.0, 1.0, 1.0)[1] < 320.0);
    }
    // Nor does a chest on after hers take on how one before it moved: as if hers were the first.
    let (mut moving, mut none, mut after, mut first) = (chest(profile.clone()).unwrap(), c.clone(), chest(profile.clone()).unwrap(), chest(profile.clone()).unwrap());
    for i in 0..9 {
        d[Key::angleX] = if i % 4 < 2 { 1.0 } else { -1.0 };
        moving.step(&d, i as f64 / 60.0, 1.0 / 60.0, 1.0, true);
    }
    none.carry_on(&moving);
    none.step(&d, 0.15, 1.0 / 60.0, 1.0, true);
    after.carry_on(&none);
    d[Key::angleX] = 0.5;
    assert_eq!(after.step(&d, 0.2, 1.0 / 60.0, 1.0, true).offset, first.step(&d, 0.2, 1.0 / 60.0, 1.0, true).offset);
    // A package that says nothing of her chest is read without one; one whose word of it does not read is no package.
    let read = |chest: Option<serde_json::Value>| {
        let layers = vec![layer("face", "face", None, None, [0.0, 0.0, 300.0, 400.0])];
        Playback::read(&chest.map_or_else(|| manifest(layers.clone()), |chest| manifest_with(layers.clone(), json!({"chestProfile": chest}))))
    };
    assert!(Chest::new(&read(None).unwrap()).is_none());
    let mut wrong = profile;
    for version in [json!(3), json!("2"), json!(2.5)] {
        wrong["version"] = version;
        assert!(read(Some(wrong.clone())).is_err(), "{wrong}");
    }
    wrong["version"] = json!(2.0);
    assert!(read(Some(wrong)).is_ok() && read(Some(json!("flat"))).is_err());
}

/// How many points a key's lattice has across is a whole number however it is written (`Number.isInteger`), from 2 to 64.
#[test]
fn a_turn_keys_grid_is_a_whole_number_however_it_is_written() {
    let key = |across: serde_json::Value| {
        let mut key = json!({"plus": lattice(-12.0), "minus": lattice(12.0)});
        key["plus"]["grid"] = across;
        json!({ "face": key })
    };
    let read = |which: &str, across: serde_json::Value| Playback::read(&manifest_with(vec![layer("face", "face", None, None, [80.0, 60.0, 140.0, 140.0])], json!({ which: key(across) })));
    let whole = read("turnKeyforms", json!(2)).unwrap();
    assert!(whole.turn_keyforms.is_some());
    assert_eq!(read("turnKeyforms", json!(2.0)).unwrap().turn_keyforms, whole.turn_keyforms);
    for across in [json!(2.5), json!("2"), json!(null), json!(-2.0), json!(1.0), json!(65.0), json!(1e300)] {
        assert!(read("turnKeyforms", across.clone()).is_err(), "{across}");
        assert!(read("bodyTurnKeyforms", across.clone()).unwrap().body_turn_keyforms.is_none(), "{across}");
    }
    assert!(read("bodyTurnKeyforms", json!(2.0)).unwrap().body_turn_keyforms.is_some());
}

#[test]
fn a_package_is_taken_or_refused_as_every_reader_of_the_format_does() {
    // contracts/figure_package_conformance.json, which the server's and the TypeScript player's validators are held to.
    let cases: serde_json::Value = serde_json::from_str(include_str!("../../../contracts/figure_package_conformance.json")).unwrap();
    assert!(cases["cases"].as_array().is_some_and(|cases| cases.len() > 40));
    agrees(&cases["packages"], &cases["cases"]);
}

#[test]
fn a_package_is_taken_or_refused_as_the_other_players_do() {
    // src/fixtures/packageIntake.json: cases the shared copy does not hold yet, on its packages.
    let shared: serde_json::Value = serde_json::from_str(include_str!("../../../contracts/figure_package_conformance.json")).unwrap();
    let cases: serde_json::Value = serde_json::from_str(include_str!("../../../src/fixtures/packageIntake.json")).unwrap();
    assert!(cases["cases"].as_array().is_some_and(|cases| !cases.is_empty()));
    let mut packages = shared["packages"].clone();
    packages.as_object_mut().unwrap().extend(cases["packages"].as_object().unwrap().clone());
    agrees(&packages, &cases["cases"]);
    // A chest taken on her canvas's edge is hers to breathe with, as the web's is.
    let mut edge = shared["packages"]["v8"].clone();
    edge["pixelCanvas"] = json!({"width": 100.1, "height": 120.1});
    edge["chestProfile"]["centerX"] = json!(100.1);
    edge["chestProfile"]["centerY"] = json!(120.1);
    let playback = Playback::read(json!({"anime25dPlayback": edge}).to_string().as_bytes()).unwrap();
    assert!(crate::chest::Chest::new(&playback).is_some());
}

/// A manifest whose outfit and parts are of types they should not be is played all the same, what is so as if it were not
/// written, as in the other players (src/fixtures/manifestTypes.json).
#[test]
fn what_is_beside_the_playback_never_has_a_package_refused() {
    let shared: serde_json::Value = serde_json::from_str(include_str!("../../../src/fixtures/manifestTypes.json")).unwrap();
    let mut whole: serde_json::Value = serde_json::from_slice(&manifest(vec![layer("face", "face", None, None, [0.0, 0.0, 1.0, 1.0])])).unwrap();
    let playback = whole["anime25dPlayback"].take();
    let cases = shared["cases"].as_array().unwrap();
    assert!(cases.len() > 20);
    for case in cases {
        let (name, fields) = (&case["name"], case["fields"].as_str().unwrap());
        let text = format!("{{{fields}{}\"anime25dPlayback\":{playback}}}", if fields.is_empty() { "" } else { "," });
        let read = Playback::read(text.as_bytes()).unwrap_or_else(|e| panic!("{name}: {e}"));
        let outfit = read.outfit.unwrap_or_default();
        assert_eq!(json!({"torsoTwistScale": outfit.torso_twist_scale, "secondaryMotionScale": outfit.secondary_motion_scale}), case["outfit"], "{name}");
        assert_eq!(json!(read.parts.iter().map(|p| json!([p.id, p.slot, p.variant])).collect::<Vec<_>>()), case["parts"], "{name}");
    }
    // What cannot be read beside her takes nothing else from her: her poses, her light's atlas and her chest's own skin.
    let mut figure = serde_json::from_str::<serde_json::Value>(include_str!("../../../contracts/figure_package_conformance.json")).unwrap()["packages"]["v8"].take();
    figure["chestProfile"]["source"] = json!("geometry-fallback");
    figure["chestProfile"]["enabled"] = json!(true);
    let vertex = |x: f64, y: f64| json!({"position": {"x": x, "y": y}, "joints": [1], "weights": [x]});
    let top = json!([vertex(0.25, 0.5), vertex(0.75, 0.5), vertex(0.25, 1.0), vertex(0.75, 1.0)]);
    let atlas = png_bytes(64, 64, [90, 80, 70, 255]);
    let read = |beside: &str| {
        let manifest = format!(
            "{{{beside}\"bones\":[{{\"id\":\"root\"}},{{\"id\":\"a25d-chest\"}}],\"parts\":[{{\"id\":\"a25d-face\",\"note\":1e400}},{{\"id\":\"a25d-topwear\",\"variant\":1e400,\"vertices\":{top}}}],\"anime25dPlayback\":{figure}}}"
        );
        let rig = crate::Rig::read(manifest.as_bytes(), &atlas).unwrap_or_else(|e| panic!("{beside}: {e}"));
        let chest = rig.playback.chest_weights.as_ref().unwrap_or_else(|| panic!("{beside}: her chest's skin")).sample(0.5, 0.75);
        let light = crate::light::atlas_of(manifest.as_bytes(), &atlas).unwrap_or_else(|e| panic!("{beside}: {e}"));
        let mut player = crate::FigurePlayer::with_driving(rig, crate::BasicDriving::new(|| 0.5)).unwrap();
        player.tick(1.0 / 60.0);
        (chest, light, player.get_pose().unwrap_or_else(|| panic!("{beside}: a pose")).figure().to_string())
    };
    let plain = read("");
    assert_eq!(plain.0, 0.5);
    for beside in ["\"outfitProfile\":{\"torsoTwistScale\":1e400},", "\"outfitProfile\":\"\\ud800\",", "\"motionProfile\":1e400,"] {
        assert!(read(beside) == plain, "{beside}");
    }
    let deep = format!("\"outfitProfile\":{}{},", "[".repeat(300), "]".repeat(300));
    assert!(read(&deep) == plain);
    // A scale too large for a number is none, the other one kept, as on the web; the Swift port reads no such manifest.
    let large = Playback::read(format!("{{\"outfitProfile\":{{\"torsoTwistScale\":1e400,\"secondaryMotionScale\":0.25}},\"anime25dPlayback\":{playback}}}").as_bytes()).unwrap();
    assert_eq!(large.outfit, Some(crate::Outfit { torso_twist_scale: None, secondary_motion_scale: Some(0.25) }));
    // Nothing that is no JSON is read, and her playback is held to all it was.
    let read = |text: &str| Playback::read(text.as_bytes()).map(|_| ()).map_err(|e| e.0);
    assert_eq!(read(&format!("{{\"parts\":[nul],\"anime25dPlayback\":{playback}}}")), Err("unreadable rig playback"));
    assert_eq!(read("{\"parts\":null,\"anime25dPlayback\":null}"), Err("rig has no 2.5D playback"));
    let mut wrong = playback.clone();
    wrong["pixelCanvas"]["width"] = json!("300");
    assert_eq!(read(&format!("{{\"parts\":null,\"anime25dPlayback\":{wrong}}}")), Err("unreadable rig playback"));
}

/// A canvas is 1 to 8192 a side (`isPlaybackCanvas`). No shared case tells 1 from less: a chest is refused on one under 2
/// first.
#[test]
fn a_canvas_is_at_least_a_pixel_either_way() {
    let refused = |width: f64, height: f64| {
        let m = manifest_with(vec![layer("face", "face", None, None, [0.0, 0.0, 1.0, 1.0])], json!({"pixelCanvas": {"width": width, "height": height}}));
        Playback::read(&m).err().map(|e| e.0)
    };
    assert_eq!(refused(0.999, 400.0), Some("rig canvas invalid"));
    assert_eq!(refused(300.0, 0.999), Some("rig canvas invalid"));
    assert_ne!(refused(1.0, 1.0), Some("rig canvas invalid"));
}

/// No document with a key twice is a package (docs/format.md §1.1), and no shared case can write one. What a field the
/// player does not read holds is passed over.
#[test]
fn a_canvas_or_mouth_with_a_key_twice_is_refused() {
    let text = String::from_utf8(manifest(vec![layer("face", "face", None, None, [0.0, 0.0, 1.0, 1.0])])).unwrap();
    let read = |from: &str, to: &str| {
        assert!(text.contains(from), "{from}");
        Playback::read(text.replacen(from, to, 1).as_bytes()).is_ok()
    };
    assert!(!read("\"width\":300", "\"width\":300,\"width\":8192.0001"));
    assert!(!read("\"fillRatio\":0.5", "\"fillRatio\":0.5,\"fillRatio\":0.5"));
    assert!(!read("\"neutralization\":0", "\"neutralization\":0,\"neutralization\":0"));
    assert!(read("\"fillRatio\":0.5", "\"fillRatio\":0.5,\"note\":1e400"));
}

/// Each case's package read as it expects: `set`, then `remove`, on one of `packages`.
fn agrees(packages: &serde_json::Value, cases: &serde_json::Value) {
    let mut wrong = Vec::new();
    for case in cases.as_array().unwrap() {
        let mut package = packages[case["package"].as_str().unwrap()].clone();
        for put in case["set"].as_array().into_iter().flatten() {
            let (within, key) = put[0].as_str().unwrap().rsplit_once('/').unwrap();
            match package.pointer_mut(within).unwrap() {
                serde_json::Value::Array(items) => items[key.parse::<usize>().unwrap()] = put[1].clone(),
                fields => fields[key] = put[1].clone(),
            }
        }
        for path in case["remove"].as_array().into_iter().flatten() {
            let (within, key) = path.as_str().unwrap().rsplit_once('/').unwrap();
            assert!(package.pointer_mut(within).unwrap().as_object_mut().unwrap().remove(key).is_some(), "{path}");
        }
        // `"FLOAT:8.0"` is that number, written so.
        let text = json!({"anime25dPlayback": package}).to_string();
        let mut parts = text.split("\"FLOAT:");
        let mut written = parts.next().unwrap().to_string();
        for part in parts {
            written.push_str(&part.replacen('"', "", 1));
        }
        let read = Playback::read(written.as_bytes());
        if read.is_ok() != case["valid"].as_bool().unwrap() {
            wrong.push(format!("{}: {:?}", case["name"], read.err()));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}


#[test]
fn her_top_goes_with_her_chest_as_her_rig_skins_it_to_its_chest_bone() {
    use crate::chest::{Chest, WeightField};
    // `buildChestWeightField`: the rig's top part, a 3 × 2 grid over the canvas (x and y over its width), each vertex
    // weighted by its joints' weights on the chest bone (joint 1) summed, at most 1.
    let vertex = |x: f64, y: f64, joints: [u32; 2], weights: [f64; 2]| json!({"position": {"x": x, "y": y}, "joints": joints, "weights": weights});
    let rig = |vertices: Vec<serde_json::Value>| {
        json!({"bones": [{"id": "root"}, {"id": "a25d-chest"}], "parts": [{"id": "a25d-face", "vertices": []}, {"id": "a25d-topwear", "vertices": vertices}]})
    };
    let grid = vec![
        vertex(0.75, 0.5, [0, 0], [1.0, 0.0]),
        vertex(0.25, 0.5, [0, 1], [0.5, 0.5]),
        vertex(0.5, 0.5, [1, 1], [0.6, 0.6]),
        vertex(0.25, 1.0, [1, 0], [0.2, 0.8]),
        vertex(0.5, 1.0, [0, 1], [0.0, 0.0]),
        vertex(0.75, 1.0, [1, 2], [0.4, 0.6]),
    ];
    let field = WeightField::read(&rig(grid.clone())).unwrap();
    // Stored as Float32, as her rig keeps them.
    let near = |got: f64, want: f64| assert!((got - want).abs() < 1e-5, "{got} {want}");
    // At its points; between them (`sampleChestWeight`) across, then down; beyond it, its edge.
    for ((x, y), want) in [((0.25, 0.5), 0.5), ((0.5, 0.5), 1.0), ((0.75, 0.5), 0.0), ((0.25, 1.0), 0.2), ((0.5, 1.0), 0.0), ((0.75, 1.0), 0.4)] {
        near(field.sample(x, y), want);
    }
    near(field.sample(0.375, 0.75), (0.75 + 0.1) / 2.0);
    near(field.sample(0.625, 0.625), 0.75 * (0.5 * 1.0 + 0.5 * 0.0) + 0.25 * (0.5 * 0.0 + 0.5 * 0.4));
    near(field.sample(0.0, 0.0), 0.5);
    near(field.sample(2.0, 2.0), 0.4);
    // Two coordinates within 1e-5 are one.
    let mut nudged = grid.clone();
    nudged[0]["position"]["x"] = json!(0.75 + 4e-6);
    assert!(WeightField::read(&rig(nudged)).is_some());
    // Not one vertex at every crossing of a grid, no chest bone, or no top part: none.
    assert!(WeightField::read(&rig(grid[..5].to_vec())).is_none());
    // As many as the grid has crossings, but one crossing twice and another not at all.
    let mut twice = grid.clone();
    twice[4] = vertex(0.5, 0.5, [1, 0], [1.0, 0.0]);
    assert!(WeightField::read(&rig(twice)).is_none());
    let mut boneless = rig(grid.clone());
    boneless["bones"][1]["id"] = json!("chest");
    assert!(WeightField::read(&boneless).is_none());
    let mut topless = rig(grid.clone());
    topless["parts"][1]["id"] = json!("a25d-top");
    assert!(WeightField::read(&topless).is_none());

    // Her chest not measured by vision, her top takes its motion (`breathe`) and its swell as she turns
    // (`torsoShellOffsetX`) as far as her rig skins it there; measured by vision, all of it whatever her rig says.
    let top = json!({"name": "top", "role": "topwear", "group": "body", "x": 0, "y": 300, "w": 300, "h": 100, "depth": 0.9, "z": 1,
                     "atlas": {"x": 0, "y": 0, "w": 0.1, "h": 0.1}});
    let measured = json!({"centerX": 150, "centerY": 350, "radiusX": 75, "radiusY": 40, "enabled": true, "source": "geometry-fallback", "version": 2,
                          "visibleScale": 0.5, "motionScale": 1.0, "frequencyScale": 1.0, "supportScale": 0.45, "garmentMotionScale": 0.65, "confidence": 0.0});
    let held = |profile: &serde_json::Value| {
        let playback = Playback::read(&manifest_with(vec![layer("face", "face", None, None, [0.0, 0.0, 300.0, 400.0]), top.clone()], json!({"chestProfile": profile}))).unwrap();
        let mut c = Chest::new(&playback).unwrap();
        let mut d = Driver::default();
        d[Key::angleX] = 1.0;
        (1..120).map(|i| c.step(&d, i as f64 / 60.0, 1.0 / 60.0, 1.0, true)).last().unwrap()
    };
    let torso = crate::package::TorsoProfile { enabled: true, blend: 0.5, center_x: 150.0, radius_x: 100.0, radius_z: 60.0, yaw_follow_scale: Some(1.0), neck_depth: None };
    let mut vision = measured.clone();
    vision["source"] = json!("ai-vision");
    for (profile, skinned) in [(&measured, true), (&vision, false)] {
        let mut c = held(profile);
        c.breath = 0.0;
        let at = [160.0, 350.0];
        let push = |skin: f64| c.breathe(at, at, 150.0, 1.0, skin)[0] as f64 - at[0] as f64;
        assert!(push(1.0) > 0.5, "{}", push(1.0));
        let shape = c.shape.unwrap();
        let swell = |skin: f64| crate::torso::offset([160.0, 350.0], &torso, 0.3, 1.0, Some((&shape, 1.0, skin)), 1.0);
        let flat = crate::torso::offset([160.0, 350.0], &torso, 0.3, 1.0, None, 1.0);
        if skinned {
            near(push(0.0), 0.0);
            assert!(push(0.25) > 0.1 * push(1.0) && push(0.25) < 0.5 * push(1.0), "{} {}", push(0.25), push(1.0));
            near(swell(0.0), flat);
            assert!(swell(1.0) > swell(0.5) && swell(0.5) > flat);
        } else {
            near(push(0.0), push(1.0));
            near(swell(0.0), swell(1.0));
        }
    }

    // Read at load from the manifest's rig, each vertex of her top sampled where it rests (over the canvas's width),
    // for a chest not measured by vision (`chestProfileUsesGeometryWeights`) only.
    let skin = |_: f32, _: f32| SKIN;
    let layers: [Painted; 2] = [("face", "face", [0.0, 0.0, 100.0, 60.0], 0, &skin), ("topwear", "topwear", [0.0, 100.0, 150.0, 150.0], 100, &skin)];
    let (manifest, rgba) = painted_package(&layers);
    let mut m: serde_json::Value = serde_json::from_slice(&manifest).unwrap();
    let r = rig(vec![
        vertex(0.0, 0.0, [1, 0], [0.0, 1.0]),
        vertex(1.0, 0.0, [1, 0], [0.0, 1.0]),
        vertex(0.0, 1.0, [1, 0], [1.0, 0.0]),
        vertex(1.0, 1.0, [1, 0], [1.0, 0.0]),
    ]);
    m["bones"] = r["bones"].clone();
    m["parts"].as_array_mut().unwrap().extend(r["parts"].as_array().unwrap().iter().cloned());
    let canvas = m["anime25dPlayback"]["pixelCanvas"]["width"].as_f64().unwrap();
    let read = |profile: Option<serde_json::Value>| {
        let mut m = m.clone();
        if let Some(p) = profile {
            m["anime25dPlayback"]["chestProfile"] = p;
        }
        let rig = Rig::read(&serde_json::to_vec(&m).unwrap(), &png_of(256, 256, &rgba)).unwrap();
        let mesh = Mesh::build(&rig.playback).unwrap();
        let top = rig.playback.layers.iter().position(|l| l.role == "topwear").unwrap();
        let figure = crate::face::Figure::new(&rig.playback, &mesh);
        let range = mesh.ranges[top].clone().unwrap();
        (figure.chest_skin(top).map(|w| w.to_vec()), mesh.rest[range].to_vec(), figure.chest_skin(0).is_some())
    };
    let (weights, rest, face) = read(Some(measured.clone()));
    let weights = weights.expect("her top takes her rig's weights");
    assert!(!face, "her face is not her top");
    assert_eq!(weights.len(), rest.len());
    for (w, p) in weights.iter().zip(&rest) {
        near(*w as f64, (p[1] as f64 / canvas).clamp(0.0, 1.0));
    }
    assert!(weights.iter().any(|w| *w > 0.1) && weights.iter().any(|w| *w < 0.9));
    assert!(read(Some(vision)).0.is_none(), "measured by vision");
    let mut off = measured;
    off["enabled"] = json!(false);
    assert!(read(Some(off)).0.is_none(), "off");
    assert!(read(None).0.is_none(), "no chest");
}

#[test]
fn as_she_turns_her_top_goes_with_her_chest_only_as_far_as_her_rig_skins_it() {
    // Through her stage: her top's vertices take her chest's motion (`breathe`) and its swell as her torso turns
    // (`torsoShellOffsetX`) by their own weights; skinned to all of it, as without weights.
    let skin = |_: f32, _: f32| SKIN;
    let layers: [Painted; 2] = [("face", "face", [0.0, 0.0, 100.0, 60.0], 0, &skin), ("topwear", "topwear", [0.0, 100.0, 150.0, 150.0], 100, &skin)];
    let (manifest, rgba) = painted_package(&layers);
    let mut m: serde_json::Value = serde_json::from_slice(&manifest).unwrap();
    m["anime25dPlayback"]["chestProfile"] = json!({"centerX": 75, "centerY": 175, "radiusX": 50, "radiusY": 40, "enabled": true, "source": "geometry-fallback",
        "version": 2, "visibleScale": 0.5, "motionScale": 1.0, "frequencyScale": 1.0, "supportScale": 0.45, "garmentMotionScale": 0.65, "confidence": 0.0});
    let shell = &mut m["anime25dPlayback"]["shellProfile"];
    (shell["enabled"], shell["blend"]) = (json!(true), json!(1));
    shell["torso"] = json!({"enabled": true, "blend": 0.6, "centerX": 75, "radiusX": 80, "radiusZ": 50});
    // Her head turned (her chest comes after it), her torso's turn off; or her torso turned as directed, her head and
    // so her chest still.
    // Her rig's weights by column across the canvas (x over its width, weight), top to bottom alike.
    let run = |columns: Option<&[(f64, f64)]>, torso_turned: bool| {
        let mut m = m.clone();
        m["anime25dPlayback"]["shellProfile"]["torso"]["enabled"] = json!(torso_turned);
        if let Some(columns) = columns {
            let vertex = |x: f64, y: f64, w: f64| json!({"position": {"x": x, "y": y}, "joints": [1, 0], "weights": [w, 1.0 - w]});
            m["bones"] = json!([{"id": "root"}, {"id": "a25d-chest"}]);
            let vertices: Vec<_> = [0.0, 1.0].iter().flat_map(|&y| columns.iter().map(move |&(x, w)| vertex(x, y, w))).collect();
            m["parts"].as_array_mut().unwrap().push(json!({"id": "a25d-topwear", "vertices": vertices}));
        }
        let rig = Rig::read(&serde_json::to_vec(&m).unwrap(), &png_of(256, 256, &rgba)).unwrap();
        let mesh = Mesh::build(&rig.playback).unwrap();
        let top = mesh.ranges[rig.playback.layers.iter().position(|l| l.role == "topwear").unwrap()].clone().unwrap();
        let mut stage = Stage::new(&rig.playback, &mesh, None);
        let (mut d, mut authority) = (Driver::default(), Driver::default());
        if torso_turned {
            (d[Key::torsoTurn], authority[Key::torsoTurn]) = (1.0, 1.0);
        } else {
            d[Key::angleX] = 1.0;
        }
        for i in 0..90 {
            let mut frame = StageFrame::new(i as f64 / 60.0, if i == 0 { 0.0 } else { 1.0 / 60.0 }, &d);
            (frame.idle, frame.breathing, frame.breath, frame.authority) = (false, false, false, &authority);
            stage.step(&rig.playback, &mesh, &frame);
        }
        (stage.positions()[top.clone()].to_vec(), mesh.rest[top].to_vec())
    };
    let apart = |a: &[[f32; 2]], b: &[[f32; 2]]| a.iter().zip(b).map(|(p, q)| (p[0] - q[0]).hypot(p[1] - q[1])).fold(0.0f32, f32::max);
    let even = |w: f64| [(0.0, w), (1.0, w)];
    for torso_turned in [false, true] {
        let (unweighted, rest) = run(None, torso_turned);
        let (none, half, all) = (run(Some(&even(0.0)), torso_turned).0, run(Some(&even(0.5)), torso_turned).0, run(Some(&even(1.0)), torso_turned).0);
        assert!(apart(&all, &unweighted) < 1e-4, "skinned to all of it ({torso_turned}): {}", apart(&all, &unweighted));
        assert!(apart(&none, &all) > 0.5, "skinned to none of it ({torso_turned}): {}", apart(&none, &all));
        assert!(apart(&half, &none) > 0.2 && apart(&half, &all) > 0.2, "{torso_turned}: {} {}", apart(&half, &none), apart(&half, &all));
        // Each vertex by its own weight: none of it up to a fifth of the canvas's width across (60 px), all of it from
        // three tenths (90 px).
        let (split, _) = run(Some(&[(0.0, 0.0), (0.2, 0.0), (0.3, 1.0), (1.0, 1.0)]), torso_turned);
        // (Counted just past the step too: x over her canvas's height would put those in between.)
        let (mut left, mut right, mut past_step) = (0, 0, 0);
        for (v, r) in rest.iter().enumerate() {
            let (like, other) = if r[0] <= 60.0 { (&none, &all) } else if r[0] >= 90.0 { (&all, &none) } else { continue };
            let gap = |a: &[[f32; 2]]| (split[v][0] - a[v][0]).hypot(split[v][1] - a[v][1]);
            assert!(gap(like) < 1e-4, "{torso_turned}: vertex {v} at {r:?}: {} from its own weight's", gap(like));
            if gap(other) > 0.1 {
                if r[0] <= 60.0 { left += 1 } else { right += 1 }
                if (90.0..120.0).contains(&r[0]) {
                    past_step += 1;
                }
            }
        }
        assert!(left > 0 && right > 0 && past_step > 0, "{torso_turned}: {left} {right} {past_step}");
    }
}

#[test]
fn her_chest_is_set_where_it_hangs_by_her_first_frame_with_time_in_it() {
    use crate::chest::Chest;
    let top = json!({"name": "top", "role": "topwear", "group": "body", "x": 0, "y": 300, "w": 300, "h": 100, "depth": 0.9, "z": 1,
                     "atlas": {"x": 0, "y": 0, "w": 0.1, "h": 0.1}});
    let profile = json!({"centerX": 150, "centerY": 350, "radiusX": 75, "radiusY": 40, "enabled": true, "source": "ai-vision", "version": 2,
                         "visibleScale": 0.44, "motionScale": 0.616, "frequencyScale": 1.012, "supportScale": 0.61, "garmentMotionScale": 0.46, "confidence": 0.66});
    let playback = Playback::read(&manifest_with(vec![layer("face", "face", None, None, [0.0, 0.0, 300.0, 400.0]), top], json!({"chestProfile": profile}))).unwrap();
    // A first frame with no time in it does not set it where she was then: turned by the next,
    // timed, frame, it starts there, not lagging behind from where she was.
    let (mut untimed, mut fresh) = (Chest::new(&playback).unwrap(), Chest::new(&playback).unwrap());
    let mut d = Driver::default();
    untimed.step(&d, 0.0, 0.0, 1.0, true);
    d[Key::angleX] = 1.0;
    let after = untimed.step(&d, 1.0 / 60.0, 1.0 / 60.0, 1.0, true);
    assert_eq!(after.offset, fresh.step(&d, 1.0 / 60.0, 1.0 / 60.0, 1.0, true).offset);
}
#[test]
fn standing_her_legs_turn_from_their_soles_on_the_torsos_cylinder_not_by_their_keys() {
    use crate::figure::Body;
    let piece = |name: &str, role: &str, side: Option<&str>, rect: [f32; 4]| {
        json!({"name": name, "role": role, "group": "body", "side": side, "x": rect[0], "y": rect[1], "w": rect[2], "h": rect[3], "depth": 1, "z": 1,
               "atlas": {"x": 0, "y": 0, "w": 0.1, "h": 0.1}})
    };
    let anchors = json!({"bodyPivot": {"x": 150, "y": 180}, "neckPivot": {"x": 150, "y": 90}, "neckBottom": 100, "groundY": 390, "faceScale": 1,
                         "face": {"x0": 120, "x1": 180, "y0": 20, "y1": 80, "cx": 150, "cy": 50}});
    let layers = vec![
        layer("face", "face", None, None, [120.0, 20.0, 60.0, 60.0]),
        piece("legwear-L", "legwear", Some("L"), [110.0, 180.0, 35.0, 210.0]),
        piece("footwear-L", "footwear", Some("L"), [105.0, 370.0, 45.0, 20.0]),
    ];
    // Keys measured on turned pictures that redraw her stance: her thigh and shin sent apart.
    let keys = json!({"thigh:L": {"plus": lattice(-30.0), "minus": lattice(30.0)}, "shin:L": {"plus": lattice(30.0), "minus": lattice(-30.0)},
                      "footwear:L": {"plus": lattice(-8.0), "minus": lattice(8.0)}});
    let playback = Playback::read(&manifest_with(layers, json!({"anchors": anchors, "bodyTurnKeyforms": keys}))).unwrap();
    let mesh = Mesh::build(&playback).unwrap();
    let mut body = Body::new(&playback, &mesh.ranges, &mesh.rest, None).unwrap();
    body.ask_and_step(0.0, 1.0 / 60.0, |_, _| None, |p| p, Default::default(), true);
    // Turned on her trunk's cylinder (a leg whose drawing was not read is no column of its own).
    let torso = (crate::package::TorsoProfile { enabled: true, blend: 1.0, center_x: 150.0, radius_x: 60.0, radius_z: 45.0, yaw_follow_scale: None, neck_depth: Some(0.25) }, 1.0);
    let turning = crate::figure::Turning { torso: Some(&torso), yaw: 0.3, neck_bottom: 100.0, chest_y: 140.0 };
    let mut out = mesh.rest.clone();
    body.carry(&mesh.ranges, &mesh.rest, &mut out, &turning);
    let leg = mesh.ranges[1].clone().unwrap();
    let across = |x: f32| crate::torso::offset_by([x as f64, 0.0], &torso.0, &crate::pitch::Rotation::of(0.3), 1.0, None, 1.0) as f32;
    // All of it at her hips, none at the ground, straight down between; no key bends her knee.
    assert!(leg.clone().all(|i| (out[i][0] - mesh.rest[i][0] - across(mesh.rest[i][0]) * (390.0 - mesh.rest[i][1]) / 210.0).abs() < 1e-3 && out[i][1] == mesh.rest[i][1]));
    assert!(leg.clone().filter(|&i| mesh.rest[i][1] == 180.0).all(|i| out[i][0] - mesh.rest[i][0] > 5.0));
    // Her shoe still turns by its own key.
    let shoe = mesh.ranges[2].clone().unwrap();
    assert!(shoe.clone().all(|i| (out[i][0] - mesh.rest[i][0]).abs() > 5.0), "{:?}", &out[shoe]);
}

#[test]
fn standing_a_point_of_her_leg_or_shoe_is_carried_as_her_vertex_there_is_by_her_key_and_sole_bound_at_it() {
    // `bindAttachmentRide`: an accessory alone on her (its anchor on none of its host's triangles) is turned by its
    // host's key and sole bound at the anchor and a pixel across, and carried on her bones there
    // (`deformAnime25DSecondaryPoint`'s `carryOnFigure`): at a vertex's own place, as the vertex is.
    use crate::figure::Body;
    let piece = |name: &str, role: &str, side: Option<&str>, rect: [f32; 4]| {
        json!({"name": name, "role": role, "group": "body", "side": side, "x": rect[0], "y": rect[1], "w": rect[2], "h": rect[3], "depth": 1, "z": 1,
               "atlas": {"x": 0, "y": 0, "w": 0.1, "h": 0.1}})
    };
    let anchors = json!({"bodyPivot": {"x": 150, "y": 180}, "neckPivot": {"x": 150, "y": 90}, "neckBottom": 100, "groundY": 390, "faceScale": 1,
                         "face": {"x0": 120, "x1": 180, "y0": 20, "y1": 80, "cx": 150, "cy": 50}});
    let layers = vec![
        layer("face", "face", None, None, [120.0, 20.0, 60.0, 60.0]),
        piece("legwear-L", "legwear", Some("L"), [110.0, 180.0, 35.0, 210.0]),
        piece("footwear-L", "footwear", Some("L"), [105.0, 370.0, 45.0, 20.0]),
    ];
    let keys = json!({"thigh:L": {"plus": lattice(-30.0), "minus": lattice(30.0)}, "shin:L": {"plus": lattice(30.0), "minus": lattice(-30.0)},
                      "footwear:L": {"plus": lattice(-8.0), "minus": lattice(8.0)}});
    let playback = Playback::read(&manifest_with(layers, json!({"anchors": anchors, "bodyTurnKeyforms": keys}))).unwrap();
    let mesh = Mesh::build(&playback).unwrap();
    let mut body = Body::new(&playback, &mesh.ranges, &mesh.rest, None).unwrap();
    body.ask_and_step(0.4, 1.0 / 60.0, |_, _| None, |p| p, Default::default(), true);
    let torso = (crate::package::TorsoProfile { enabled: true, blend: 1.0, center_x: 150.0, radius_x: 60.0, radius_z: 45.0, yaw_follow_scale: None, neck_depth: Some(0.25) }, 1.0);
    let turning = crate::figure::Turning { torso: Some(&torso), yaw: 0.3, neck_bottom: 100.0, chest_y: 140.0 };
    let mut out = mesh.rest.clone();
    body.carry(&mesh.ranges, &mesh.rest, &mut out, &turning);
    let mut moved = 0f32;
    for layer in [1, 2] {
        for i in mesh.ranges[layer].clone().unwrap() {
            let r = mesh.rest[i];
            let bones = body.rebind(&playback, layer, &[r, [r[0] + 1.0, r[1]]]);
            let q = body.carry_point(layer, 0, r, r, &bones, &turning);
            assert!((q[0] - out[i][0]).abs() < 1e-4 && (q[1] - out[i][1]).abs() < 1e-4, "layer {layer} vertex {i}: {q:?} for {:?}", out[i]);
            moved = moved.max((out[i][0] - r[0]).abs());
        }
    }
    assert!(moved > 5.0, "{moved}");
    // Bound at a point of its own, not at the vertex its index names: a pixel across a vertex of her shoe goes as far as
    // its key there has it.
    let shoe = mesh.ranges[2].clone().unwrap().start;
    let r = mesh.rest[shoe];
    let bones = body.rebind(&playback, 2, &[[r[0] + 7.0, r[1]], r]);
    let (a, b) = (body.carry_point(2, 0, [r[0] + 7.0, r[1]], [r[0] + 7.0, r[1]], &bones, &turning), body.carry_point(2, 1, r, r, &bones, &turning));
    assert!((b[0] - out[shoe][0]).abs() < 1e-4 && (b[1] - out[shoe][1]).abs() < 1e-4, "{b:?} for {:?}", out[shoe]);
    assert!(a[0].is_finite() && a[1].is_finite());
}

#[test]
fn an_accessory_held_off_its_hosts_triangles_is_carried_alone_and_one_on_them_by_them() {
    // `bindAttachmentMesh`: an anchor is on its host's triangles only inside one (barycentric weights no less than
    // -1e-5); else it rides its host's deformation at the point (`deformAnime25DSecondaryPoint`), not the nearest
    // triangle's carry stretched out to it. A brooch beside her top samples her chest's share there and a pixel across.
    let mut top = layer("topwear", "topwear", None, None, [0.0, 200.0, 300.0, 200.0]);
    top["group"] = json!("body");
    let mut playback = Playback::read(&manifest(vec![layer("face", "face", None, None, [100.0, 0.0, 100.0, 150.0]), top])).unwrap();
    let mesh = Mesh::build(&playback).unwrap();
    let top = 1;
    let range = mesh.ranges[top].clone().unwrap();
    let (lo, hi) = mesh.rest[range].iter().fold(([f32::MAX; 2], [f32::MIN; 2]), |(lo, hi), p| ([lo[0].min(p[0]), lo[1].min(p[1])], [hi[0].max(p[0]), hi[1].max(p[1])]));
    let inside = [((lo[0] + hi[0]) / 2.0) as f64 + 0.25, ((lo[1] + hi[1]) / 2.0) as f64 + 0.25];
    let beside = [lo[0] as f64 + 0.5, hi[1] as f64 + 0.01];
    assert!(matches!(crate::attach::At::bind(&playback, &mesh, top, inside), crate::attach::At::Mesh(_)));
    let mut at = crate::attach::At::bind(&playback, &mesh, top, beside);
    let lone = at.lone().expect("alone just off her top");
    assert_eq!((lone.host, lone.anchor, lone.chest.is_none(), lone.bones.is_none()), (top, beside, true, true));
    // As it rests until it is placed, and wherever it is placed, as placed.
    assert_eq!(lone.placed, [beside, [beside[0] + 1.0, beside[1]]]);
    lone.placed = [[1.0, 2.0], [3.0, 4.0]];
    assert_eq!(at.carried(&mesh, &mesh.rest), [[1.0, 2.0], [3.0, 4.0]]);
    // With her chest's weights, its share at the anchor and a pixel across.
    let vertex = |x: f64, y: f64| json!({"position": {"x": x, "y": y}, "joints": [1, 0], "weights": [x, 0.0]});
    let rig = json!({"bones": [{"id": "root"}, {"id": "a25d-chest"}], "parts": [{"id": "a25d-topwear", "vertices": [vertex(0.0, 0.0), vertex(1.0, 0.0), vertex(0.0, 2.0), vertex(1.0, 2.0)]}]});
    playback.chest_weights = crate::chest::WeightField::read(&rig);
    let w = playback.chest_weights.clone().expect("a weight field");
    let width = playback.pixel_canvas.width as f64;
    let mut at = crate::attach::At::bind(&playback, &mesh, top, beside);
    let chest = at.lone().unwrap().chest.unwrap();
    assert_eq!(chest, [w.sample(beside[0] / width, beside[1] / width) as f32, w.sample((beside[0] + 1.0) / width, beside[1] / width) as f32]);
    assert!(chest[1] > chest[0]);
}

/// Stands her on the ground at 390 with her trunk's cylinder about `center_x` and her chest at
/// `chest_y`, as `Body::new` needs them to lean her (`figurePitch`) and turn her (`figureTurn`).
fn stand(playback: &mut Playback, center_x: f64, chest_y: f64) {
    let mut s = shell();
    s["torso"] = json!({"enabled": true, "blend": 1, "centerX": center_x, "radiusX": 40, "radiusZ": 30});
    playback.anchors.ground_y = Some(390.0);
    playback.shell_profile = serde_json::from_value(s).unwrap();
    playback.chest_profile = Some(serde_json::from_value(json!({"centerX": center_x, "centerY": chest_y, "radiusX": 30, "radiusY": 20})).unwrap());
}

#[test]
fn standing_a_leg_on_the_torsos_cylinder_turns_with_her_torso_not_behind_with_her_hips() {
    // `turnWithTorso`: a leg that is no column takes `addTorsoShellShare`, which turns it by
    // `frame.torsoShellRotation`, however far behind her chest her hips still are (`figureTurn`).
    use crate::figure::{Body, Lean};
    use crate::pitch::Rotation;
    let anchors = json!({"bodyPivot": {"x": 150, "y": 180}, "neckPivot": {"x": 150, "y": 90}, "neckBottom": 100, "groundY": 390, "faceScale": 1,
                         "face": {"x0": 120, "x1": 180, "y0": 20, "y1": 80, "cx": 150, "cy": 50}});
    let mut leg = layer("legwear-L", "legwear", Some("L"), None, [110.0, 180.0, 35.0, 210.0]);
    leg["group"] = json!("body");
    let keys = json!({"thigh:L": {"plus": lattice(-30.0), "minus": lattice(30.0)}, "shin:L": {"plus": lattice(30.0), "minus": lattice(-30.0)}});
    let mut playback = Playback::read(&manifest_with(vec![layer("face", "face", None, None, [120.0, 20.0, 60.0, 60.0]), leg], json!({"anchors": anchors, "bodyTurnKeyforms": keys}))).unwrap();
    stand(&mut playback, 150.0, 140.0);
    let mesh = Mesh::build(&playback).unwrap();
    let mut body = Body::new(&playback, &mesh.ranges, &mesh.rest, None).unwrap();
    // Standing a frame, then directed round at once with her physics on: her hips are left behind her chest. (On
    // her first frame she would have nothing to come after: `FigureBody.step` asks the turn before `stepParts`.)
    body.ask_and_step(0.0, 1.0 / 60.0, |_, _| None, |p| p, Lean::default(), true);
    body.ask_and_step(0.0, 1.0 / 60.0, |_, _| None, |p| p, Lean { turn: 1.0, ..Default::default() }, true);
    let turn = *body.turn().unwrap();
    let torso = (crate::package::TorsoProfile { enabled: true, blend: 1.0, center_x: 150.0, radius_x: 60.0, radius_z: 45.0, yaw_follow_scale: None, neck_depth: Some(0.25) }, 1.0);
    let turning = crate::figure::Turning { torso: Some(&torso), yaw: 0.3, neck_bottom: 100.0, chest_y: 140.0 };
    let mut out = mesh.rest.clone();
    body.carry(&mesh.ranges, &mesh.rest, &mut out, &turning);
    let across = |x: f32, rotation: &Rotation| crate::torso::offset_by([x as f64, 0.0], &torso.0, rotation, 1.0, None, 1.0) as f32;
    let leg = mesh.ranges[1].clone().unwrap();
    let mut behind = 0f32;
    for i in leg {
        let [x, y] = mesh.rest[i];
        let share = (390.0 - y) / 210.0;
        assert!((out[i][0] - x - across(x, &Rotation::of(0.3)) * share).abs() < 1e-3, "vertex {i}: {:?} from {:?}", out[i], mesh.rest[i]);
        behind = behind.max((across(x, &Rotation::of(0.3).lagged(turn.trunk_lag(y as f64))) - across(x, &Rotation::of(0.3))).abs() * share);
    }
    // (Where her hips are behind, which a lagged turn would have shown.)
    assert!(behind > 1.0, "{behind}");
}

#[test]
fn standing_her_hips_chest_arms_and_knees_come_after_a_lean_and_a_turn_from_the_frame_they_are_asked() {
    // `updateSprings`: `prepareHeadFrame` (or `stepArms`'s, without her physics) runs `FigureBody.step`, which asks
    // the lean and the turn, before `stepParts` lets her parts come after them (`turn.follow`, `pitch.follow`), the
    // knees giving under a turn as far as `turnShown`, just set from the torso's blend, has it show. Asked only as she
    // is drawn, they would come after the ask a frame late, nothing of her moving the frame it is asked.
    use crate::figure::{Body, Lean};
    let anchors = json!({"bodyPivot": {"x": 150, "y": 180}, "neckPivot": {"x": 150, "y": 90}, "neckBottom": 100, "groundY": 390, "faceScale": 1,
                         "face": {"x0": 120, "x1": 180, "y0": 20, "y1": 80, "cx": 150, "cy": 50}});
    let mut leg = layer("legwear-L", "legwear", Some("L"), None, [110.0, 180.0, 35.0, 210.0]);
    leg["group"] = json!("body");
    let mut playback = Playback::read(&manifest_with(vec![layer("face", "face", None, None, [120.0, 20.0, 60.0, 60.0]), leg], json!({"anchors": anchors}))).unwrap();
    stand(&mut playback, 150.0, 140.0);
    let mesh = Mesh::build(&playback).unwrap();
    let asked = |lean: Lean| {
        let mut body = Body::new(&playback, &mesh.ranges, &mesh.rest, None).unwrap();
        // Standing still a moment with her physics on, her torso's turn not shown yet.
        for _ in 0..3 {
            body.ask_and_step(0.0, 1.0 / 60.0, |_, _| None, |p| p, Lean::default(), true);
        }
        body.ask_and_step(0.0, 1.0 / 60.0, |_, _| None, |p| p, lean, true);
        body
    };
    let turned = asked(Lean { pitch: 1.0, blend: 1.0, turn: 1.0, ..Default::default() });
    // Her hips have started round after her chest: less than the whole turn behind it.
    let behind = turned.turn().unwrap().leg_lag();
    assert!(behind > -crate::torso::HEAD_YAW_SHARE + 1e-6, "{behind}");
    // Her trunk, chest and arms have started toward the lean, and her knees to give.
    let [hips, chest, arms, dip] = turned.pitch().unwrap().taken();
    assert!(hips > 0.0 && chest > 0.0 && arms > 0.0 && dip > 0.0, "{hips} {chest} {arms} {dip}");
    // Under the turn, shown at once, her knees give more than under the lean alone.
    let [.., alone] = asked(Lean { pitch: 1.0, blend: 1.0, ..Default::default() }).pitch().unwrap().taken();
    assert!(dip > alone + 1e-9, "{dip} {alone}");
}

#[test]
fn standing_her_heads_soft_volume_hangs_from_her_chin_as_her_lean_carries_her_head() {
    // `stepJelly`: the head's anchor goes through `writeHeadWorldTransform`, whose `carryHead` hangs it from her chest
    // and then leans it as her head (`pitch.carryAffine` with `HEAD_PITCH`), as `prepareHeadFrame` posed the lean this
    // substep: before `stepParts` let her chest come after it.
    use crate::figure::{Body, Lean};
    let anchors = json!({"bodyPivot": {"x": 150, "y": 180}, "neckPivot": {"x": 150, "y": 90}, "neckBottom": 100, "groundY": 390, "faceScale": 1,
                         "face": {"x0": 120, "x1": 180, "y0": 20, "y1": 80, "cx": 150, "cy": 50}});
    let mut leg = layer("legwear-L", "legwear", Some("L"), None, [110.0, 180.0, 35.0, 210.0]);
    leg["group"] = json!("body");
    let mut playback = Playback::read(&manifest_with(vec![layer("face", "face", None, None, [120.0, 20.0, 60.0, 60.0]), leg], json!({"anchors": anchors}))).unwrap();
    stand(&mut playback, 150.0, 140.0);
    let mesh = Mesh::build(&playback).unwrap();
    // Upright, then leaning toward you as long as it takes her to settle, her breath held, her upper body lifted all
    // the while (the lift comes after: her chin is leant as her head before it is lifted, as her face is drawn).
    let mut stage = Stage::new(&playback, &mesh, None);
    let mut d = Driver::default();
    d[Key::bodyLift] = 1.0;
    // (Her face as it is drawn: lifted as the shader lifts her, `project`.)
    let step = |stage: &mut Stage, d: &Driver, i: usize| {
        let mut frame = StageFrame::new(i as f64 / 60.0, if i == 0 { 0.0 } else { 1.0 / 60.0 }, d);
        (frame.idle, frame.breathing, frame.breath) = (false, false, false);
        let pose = stage.step(&playback, &mesh, &frame);
        let field = crate::posture::Field { lift: pose.lift.map(f64::from), pitch: pose.pitch.map(f64::from) };
        stage.positions()[mesh.ranges[0].clone().unwrap()].iter().map(|&p| crate::posture::project(&field, p)).collect::<Vec<_>>()
    };
    let mut face = Vec::new();
    for i in 0..30 {
        face = step(&mut stage, &d, i);
    }
    let chin = stage.chin().unwrap();
    d[Key::bodyPitch] = 1.0;
    let mut leant_face = Vec::new();
    for i in 30..630 {
        leant_face = step(&mut stage, &d, i);
    }
    let leant = stage.chin().unwrap();
    // Her face is drawn leant as her head (grown about a point and moved): her chin goes the same way.
    let (a, b) = (0, face.len() - 1);
    let scale = (leant_face[b][1] - leant_face[a][1]) as f64 / (face[b][1] - face[a][1]) as f64;
    let carried = |p: [f64; 2]| [leant_face[a][0] as f64 + (p[0] - face[a][0] as f64) * scale, leant_face[a][1] as f64 + (p[1] - face[a][1] as f64) * scale];
    for (p, q) in face.iter().zip(&leant_face) {
        let r = carried([p[0] as f64, p[1] as f64]);
        assert!((r[0] - q[0] as f64).abs() < 1e-2 && (r[1] - q[1] as f64).abs() < 1e-2, "her face is leant as her head: {r:?} {q:?}");
    }
    let expected = carried(chin);
    assert!((leant[0] - expected[0]).hypot(leant[1] - expected[1]) < 1e-2, "{leant:?}, not {expected:?} (upright {chin:?})");
    assert!((leant[0] - chin[0]).hypot(leant[1] - chin[1]) > 1.0, "{leant:?} {chin:?}");

    // The frame a lean is asked, with her physics on, her head hangs as it was then leant, not yet as her chest
    // has come after it in that frame and she is drawn.
    let mut body = Body::new(&playback, &mesh.ranges, &mesh.rest, None).unwrap();
    for _ in 0..3 {
        body.ask_and_step(0.0, 1.0 / 60.0, |_, _| None, |p| p, Lean::default(), true);
    }
    body.ask_and_step(0.0, 1.0 / 60.0, |_, _| None, |p| p, Lean { pitch: 1.0, ..Default::default() }, true);
    let p = [150.0, 80.0];
    let (hung, drawn) = (body.lean_head(p), body.pitch().unwrap().carry_point(p, crate::pitch::Kind::Head, p));
    assert!((hung[0] - drawn[0]).hypot(hung[1] - drawn[1]) > 1e-4, "{hung:?} {drawn:?}");
    // Held, the two agree.
    for _ in 0..600 {
        body.ask_and_step(0.0, 1.0 / 60.0, |_, _| None, |p| p, Lean { pitch: 1.0, ..Default::default() }, true);
    }
    let (hung, drawn) = (body.lean_head(p), body.pitch().unwrap().carry_point(p, crate::pitch::Kind::Head, p));
    assert!((hung[0] - drawn[0]).hypot(hung[1] - drawn[1]) < 1e-6 && (hung[1] - p[1]).abs() > 1.0, "{hung:?} {drawn:?}");

    // Partway into a lean, the frame she sways her head hangs from her chest as this frame poses it on her last
    // stance (`FigureBody.step` on the bones `prepareHeadFrame` stands on), not from her chest as last drawn.
    let swayed = |sway: f64| {
        let mut body = Body::new(&playback, &mesh.ranges, &mesh.rest, None).unwrap();
        for i in 0..13 {
            body.ask_and_step(0.0, 1.0 / 60.0, |_, _| None, |p| p, Lean { pitch: if i < 3 { 0.0 } else { 1.0 }, ..Default::default() }, true);
        }
        body.ask_and_step(sway, 1.0 / 60.0, |_, _| None, |p| p, Lean { pitch: 1.0, ..Default::default() }, true);
        body.lean_head(p)
    };
    let (swayed, still) = (swayed(0.6), swayed(0.0));
    assert!((swayed[0] - still[0]).hypot(swayed[1] - still[1]) > 1e-3, "{swayed:?} {still:?}");
}

#[test]
fn standing_she_shifts_her_weight_onto_one_foot_and_the_free_knee_bends_in_over_the_other() {
    use crate::figure::{Body, weight_shift};
    let piece = |name: &str, role: &str, side: Option<&str>, rect: [f32; 4]| {
        json!({"name": name, "role": role, "group": "body", "side": side, "x": rect[0], "y": rect[1], "w": rect[2], "h": rect[3], "depth": 1, "z": 1,
               "atlas": {"x": 0, "y": 0, "w": 0.1, "h": 0.1}})
    };
    let anchors = json!({"bodyPivot": {"x": 150, "y": 180}, "neckPivot": {"x": 150, "y": 90}, "neckBottom": 100, "groundY": 390, "faceScale": 1,
                         "face": {"x0": 120, "x1": 180, "y0": 20, "y1": 80, "cx": 150, "cy": 50}});
    let layers = vec![
        layer("face", "face", None, None, [120.0, 20.0, 60.0, 60.0]),
        piece("legwear-L", "legwear", Some("L"), [110.0, 180.0, 35.0, 210.0]),
        piece("legwear-R", "legwear", Some("R"), [155.0, 180.0, 35.0, 210.0]),
        piece("bottomwear", "bottomwear", None, [100.0, 160.0, 100.0, 70.0]),
    ];
    let playback = Playback::read(&manifest_with(layers.clone(), json!({"anchors": anchors.clone()}))).unwrap();
    let mesh = Mesh::build(&playback).unwrap();
    assert!(Body::new(&sample(), &Mesh::build(&sample()).unwrap().ranges, &Mesh::build(&sample()).unwrap().rest, None).is_none());
    let mut body = Body::new(&playback, &mesh.ranges, &mesh.rest, None).unwrap();
    // She starts standing straight, and holds each lean for seconds.
    assert_eq!(weight_shift(0.0), 0.0);
    assert!(weight_shift(4.0) > 0.5 && weight_shift(12.0) < -0.4, "{} {}", weight_shift(4.0), weight_shift(12.0));
    // Leaning +x, over her right foot: a few frames in her skirt trails her hips.
    let carried = |body: &Body| {
        let mut out = mesh.rest.clone();
        body.carry(&mesh.ranges, &mesh.rest, &mut out, &crate::figure::Turning { torso: None, yaw: 0.0, neck_bottom: 100.0, chest_y: 140.0 });
        out
    };
    body.ask_and_step(0.0, 1.0 / 60.0, |_, _| None, |p| p, Default::default(), true);
    for _ in 0..6 {
        body.ask_and_step(0.6, 1.0 / 60.0, |_, _| None, |p| p, Default::default(), true);
    }
    let skirt = mesh.ranges[3].clone().unwrap();
    let hem = |out: &[[f32; 2]]| out[skirt.clone()].iter().zip(&mesh.rest[skirt.clone()]).filter(|(_, r)| r[1] > 225.0).map(|(p, r)| p[0] - r[0]).sum::<f32>();
    let trailing = hem(&carried(&body));
    for _ in 0..600 {
        body.ask_and_step(0.6, 1.0 / 60.0, |_, _| None, |p| p, Default::default(), true);
    }
    let out = carried(&body);
    assert!(hem(&out) > trailing + 1.0, "the hem catches up: {trailing} {}", hem(&out));
    let (left, right) = (mesh.ranges[1].clone().unwrap(), mesh.ranges[2].clone().unwrap());
    // The row of a leg's grid drawn nearest `y`: where it is now and where it was drawn, averaged.
    let row = |range: std::ops::Range<usize>, y: f32| {
        let near = mesh.rest[range.clone()].iter().map(|r| r[1]).min_by(|a, b| (a - y).abs().total_cmp(&(b - y).abs())).unwrap();
        let (mut now, mut was, mut n) = ([0.0f32; 2], [0.0f32; 2], 0.0);
        for (p, r) in out[range.clone()].iter().zip(&mesh.rest[range]).filter(|(_, r)| r[1] == near) {
            now = [now[0] + p[0], now[1] + p[1]];
            was = [was[0] + r[0], was[1] + r[1]];
            n += 1.0;
        }
        ([now[0] / n, now[1] / n], [was[0] / n, was[1] / n])
    };
    // Her hips are over her right foot, whose sole stays where it was drawn.
    let (sole, sole_rest) = row(right.clone(), 390.0);
    assert!((sole[0] - sole_rest[0]).abs() < 1.0 && (sole[1] - sole_rest[1]).abs() < 1.0, "{sole:?} {sole_rest:?}");
    // Her left knee bends in, toward and over her right leg, and its heel rises.
    let (knee, knee_rest) = row(left.clone(), 280.0);
    assert!(knee[0] > knee_rest[0] + 10.0, "{knee:?} {knee_rest:?}");
    let (heel, heel_rest) = row(left.clone(), 365.0);
    assert!(heel[1] < heel_rest[1] - 5.0, "{heel:?} {heel_rest:?}");
    // The free leg is drawn over the other.
    body.pass_legs();
    let order = body.order(playback.layers.len()).unwrap();
    assert!(order.iter().position(|&i| i == 1) > order.iter().position(|&i| i == 2), "{order:?}");
    // Legs her package gives no side stand on the sides they are drawn on (`bindStanding`): they bend, and trade
    // places, as hers do.
    let sideless: Vec<_> = layers
        .iter()
        .map(|l| {
            let mut l = l.clone();
            if l["role"] == "legwear" {
                l["side"] = serde_json::Value::Null;
            }
            l
        })
        .collect();
    let playback = Playback::read(&manifest_with(sideless, json!({"anchors": anchors}))).unwrap();
    let mesh = Mesh::build(&playback).unwrap();
    let mut body = Body::new(&playback, &mesh.ranges, &mesh.rest, None).unwrap();
    body.ask_and_step(0.0, 1.0 / 60.0, |_, _| None, |p| p, Default::default(), true);
    for _ in 0..606 {
        body.ask_and_step(0.6, 1.0 / 60.0, |_, _| None, |p| p, Default::default(), true);
    }
    assert_eq!(carried(&body), out);
    body.pass_legs();
    assert_eq!(body.order(playback.layers.len()).unwrap(), order);
}

#[test]
fn standing_her_arms_hang_plumb_from_her_leaning_chest_and_trail_as_she_moves_over() {
    use crate::figure::Body;
    let piece = |name: &str, role: &str, side: Option<&str>, rect: [f32; 4], atlas: [f32; 4]| {
        json!({"name": name, "role": role, "group": "body", "side": side, "x": rect[0], "y": rect[1], "w": rect[2], "h": rect[3], "depth": 1, "z": 1,
               "atlas": {"x": atlas[0], "y": atlas[1], "w": atlas[2], "h": atlas[3]}})
    };
    let anchors = json!({"bodyPivot": {"x": 150, "y": 180}, "neckPivot": {"x": 150, "y": 90}, "neckBottom": 100, "groundY": 390, "faceScale": 1,
                         "face": {"x0": 120, "x1": 180, "y0": 20, "y1": 80, "cx": 150, "cy": 50},
                         "skeleton": {"joints": {"shoulderL": {"x": 105, "y": 105}, "shoulderR": {"x": 195, "y": 105}}}});
    let layers = vec![
        layer("face", "face", None, None, [120.0, 20.0, 60.0, 60.0]),
        piece("legwear-L", "legwear", Some("L"), [110.0, 180.0, 35.0, 210.0], [0.0, 0.0, 0.1, 0.1]),
        piece("legwear-R", "legwear", Some("R"), [155.0, 180.0, 35.0, 210.0], [0.0, 0.0, 0.1, 0.1]),
        piece("handwear-L", "handwear", Some("L"), [95.0, 100.0, 20.0, 100.0], [0.0, 0.0, 0.25, 0.5]),
        piece("handwear-R", "handwear", Some("R"), [185.0, 100.0, 20.0, 100.0], [0.5, 0.0, 0.25, 0.5]),
    ];
    let playback = Playback::read(&manifest_with(layers, json!({"anchors": anchors}))).unwrap();
    let mesh = Mesh::build(&playback).unwrap();
    // Two bare arms, all skin.
    let atlas = Atlas { width: 64, height: 64, levels: vec![[230u8, 190, 170, 255].repeat(64 * 64)] };
    let mut body = Body::new(&playback, &mesh.ranges, &mesh.rest, Some(&atlas)).unwrap();
    let roll = |body: &Body| body.pose.chest.angle();
    body.ask_and_step(0.0, 1.0 / 60.0, |_, _| None, |p| p, Default::default(), true);
    assert_eq!(body.arm_angles().len(), 2, "both arms hang from her shoulders");
    // As she starts over to her right, her shoulders move off and her arms trail them, swinging
    // back the other way from where they hang.
    let mut most: f64 = 0.0;
    for _ in 0..20 {
        body.ask_and_step(0.6, 1.0 / 60.0, |_, _| None, |p| p, Default::default(), true);
        most = most.max(body.arm_angles()[0][0] + roll(&body));
    }
    assert!(most > 0.002, "the hand trails: {most}");
    // Settled, each hangs plumb whichever way her chest leans, within the drawing's soft limit.
    for _ in 0..600 {
        body.ask_and_step(0.6, 1.0 / 60.0, |_, _| None, |p| p, Default::default(), true);
    }
    assert!(roll(&body).abs() > 0.01, "{}", roll(&body));
    for angles in body.arm_angles() {
        let limit = 15f64.to_radians();
        assert!((angles[0] + limit * (roll(&body) / limit).tanh()).abs() < 1e-3, "plumb: {angles:?} {}", roll(&body));
    }
    // So drawn, a hand hangs below its shoulder still.
    let mut out = mesh.rest.clone();
    body.carry(&mesh.ranges, &mesh.rest, &mut out, &crate::figure::Turning { torso: None, yaw: 0.0, neck_bottom: 100.0, chest_y: 140.0 });
    let sleeve = mesh.ranges[3].clone().unwrap();
    let (top, bottom) = (out[sleeve.start], out[sleeve.end - 1]);
    let (rest_top, rest_bottom) = (mesh.rest[sleeve.start], mesh.rest[sleeve.end - 1]);
    let drift = (bottom[0] - top[0]) - (rest_bottom[0] - rest_top[0]);
    assert!(drift.abs() < 1.0, "{drift}");
}

#[test]
fn a_bust_lifts_one_arm_ahead_of_the_other_and_takes_a_directed_raise_and_swing() {
    use crate::arm::{Arms, BUST};
    let piece = |name: &str, side: &str, rect: [f32; 4], atlas: [f32; 4]| {
        json!({"name": name, "role": "handwear", "group": "body", "side": side, "x": rect[0], "y": rect[1], "w": rect[2], "h": rect[3], "depth": 1, "z": 1,
               "atlas": {"x": atlas[0], "y": atlas[1], "w": atlas[2], "h": atlas[3]}})
    };
    let anchors = json!({"bodyPivot": {"x": 150, "y": 280}, "neckPivot": {"x": 150, "y": 90}, "neckBottom": 100, "faceScale": 1,
                         "face": {"x0": 120, "x1": 180, "y0": 20, "y1": 80, "cx": 150, "cy": 50},
                         "skeleton": {"joints": {"shoulderL": {"x": 105, "y": 105}, "shoulderR": {"x": 195, "y": 105}}}});
    let layers = vec![
        layer("face", "face", None, None, [120.0, 20.0, 60.0, 60.0]),
        piece("handwear-L", "L", [95.0, 100.0, 20.0, 100.0], [0.0, 0.0, 0.25, 0.5]),
        piece("handwear-R", "R", [185.0, 100.0, 20.0, 100.0], [0.5, 0.0, 0.25, 0.5]),
    ];
    let playback = Playback::read(&manifest_with(layers, json!({"anchors": anchors}))).unwrap();
    let mesh = Mesh::build(&playback).unwrap();
    let atlas = Atlas { width: 64, height: 64, levels: vec![[230u8, 190, 170, 255].repeat(64 * 64)] };
    let new = || Arms::new(&playback.layers, &playback.anchors, &mesh.ranges, &mesh.rest, Some(&atlas), BUST);
    assert_eq!(new().bound(), vec!["L", "R"]);
    let open = |amount: f64| 15f64.to_radians() * (amount * 14f64.to_radians() / 15f64.to_radians()).tanh();
    let settle = |arms: &mut Arms, d: &Driver, authority: &Driver| {
        for _ in 0..600 {
            arms.step_bust(d, authority, |_| [0.0, 0.0], 0.0, 0.0, 1.0 / 60.0, true);
        }
    };
    // Lifting, one arm leads (her right, first) and the other follows with 40% of the lift; each
    // opens off her body.
    let mut d = Driver::default();
    d[Key::armY] = 0.8;
    let mut arms = new();
    settle(&mut arms, &d, &Driver::default());
    let [left, right] = [arms.angles()[0][0], arms.angles()[1][0]];
    assert!((left - open(0.32)).abs() < 1e-3 && (right + open(0.8)).abs() < 1e-3, "{left} {right}");
    // Looking to her left, that arm leads.
    d[Key::angleX] = -0.3;
    let mut arms = new();
    settle(&mut arms, &d, &Driver::default());
    assert!((arms.angles()[0][0] - open(0.8)).abs() < 1e-3, "{:?}", arms.angles());
    // A directed raise of her left arm takes it over as far as it is directed; a directed swing
    // of her right carries it across.
    let mut d = Driver::default();
    (d[Key::armRaiseL], d[Key::armSwingR]) = (1.0, 0.5);
    let mut authority = Driver::default();
    (authority[Key::armRaiseL], authority[Key::armSwingR]) = (1.0, 1.0);
    let mut arms = new();
    settle(&mut arms, &d, &authority);
    let [left, right] = [arms.angles()[0][0], arms.angles()[1][0]];
    assert!((left - open(1.0)).abs() < 1e-3 && (right + open(0.5)).abs() < 1e-3, "{left} {right}");
    // So drawn, her raised left sleeve's hand swings out to its side, and her swung right one
    // the way a sway goes, out to its own.
    let mut out = mesh.rest.clone();
    arms.apply(&mesh.ranges, &mesh.rest, &mut out);
    let hand = |layer: usize| {
        let at = mesh.ranges[layer].as_ref().unwrap().end - 1;
        out[at][0] - mesh.rest[at][0]
    };
    assert!(hand(1) < -10.0 && hand(2) > 5.0, "{} {}", hand(1), hand(2));
}

#[test]
fn a_pendant_cut_out_of_her_choker_rides_its_cut_and_swings_below_it() {
    let choker = layer("neckwear", "neckwear", None, None, [100.0, 230.0, 100.0, 20.0]);
    let gem = layer("part:0:gem", "objects", None, None, [140.0, 245.0, 20.0, 40.0]);
    let mut playback = Playback::read(&manifest(vec![choker, gem])).unwrap();
    playback.layers[1].cut = Some(Cut { from: "neckwear".into(), anchor: [150.0, 248.0] });
    playback.part_profile = Some(
        serde_json::from_value(json!({"parts": [{"name": "gem", "layer": "neckwear", "separate": false, "box": [140, 245, 160, 285],
                                                 "anchor": [150, 248], "motion": "dangle", "bone": "neck", "stiffness": 0.6, "weight": 0.5}]}))
        .unwrap(),
    );
    let mesh = Mesh::build(&playback).unwrap();
    let mut pieces = earwear::Pieces::new(&playback, &mesh);
    let [cols, rows] = mesh.grids[1];
    assert!(rows >= 10, "it bends over enough rows");
    let range = mesh.ranges[1].clone().unwrap();
    let (top, bottom) = (range.start + cols / 2, range.start + rows * (cols + 1) + cols / 2);
    let host = mesh.ranges[0].clone().unwrap();
    let d = Driver::default();
    let (mut lag, mut positions) = (0.0f32, mesh.rest.clone());
    for frame in 0..240 {
        let t = frame as f64 / 60.0;
        // Her choker carried 30 px across in a third of a second, and held there.
        let s = (t / 0.3).clamp(0.0, 1.0) as f32;
        let offset = 30.0 * s * s * (3.0 - 2.0 * s);
        positions.clone_from(&mesh.rest);
        positions[host.clone()].iter_mut().for_each(|p| p[0] += offset);
        pieces.apply(&mut positions, &mesh, &d, t, 1.0 / 60.0, None, true);
        assert!((positions[top][0] - (mesh.rest[top][0] + offset)).abs() < 1e-3, "its cut stays on the choker");
        lag = lag.max(mesh.rest[bottom][0] + offset - positions[bottom][0]);
    }
    assert!(lag > 2.0, "its bottom trails as the choker moves: {lag}");
    assert!((positions[bottom][0] - (mesh.rest[bottom][0] + 30.0)).abs() < 0.5, "and hangs plumb again once it stops");
    assert!(pieces.rolls()[0].abs() < 0.02);
}

#[test]
fn her_head_follows_with_weight_and_never_faster_than_a_body_moves() {
    let mut inertia = response::Inertia::default();
    let mut pose = Driver::default();
    inertia.step(&mut pose, 1.0 / 60.0, false);
    // Asked all the way round at once, it takes its time and keeps under 8.5 units (255°) a second.
    let (mut last, mut fastest, mut t) = (0.0, 0.0f64, 0.0);
    while t < 1.0 {
        pose[Key::angleX] = 1.0;
        inertia.step(&mut pose, 1.0 / 60.0, false);
        fastest = fastest.max((pose[Key::angleX] - last) * 60.0);
        last = pose[Key::angleX];
        t += 1.0 / 60.0;
    }
    assert!(fastest <= 8.5 + 1e-3, "{fastest}");
    assert!(fastest > 4.0, "it does move briskly: {fastest}");
    assert!((last - 1.0).abs() < 0.01, "and gets there: {last}");
}

#[test]
fn her_second_closed_eye_drawing_takes_over_while_her_eye_is_meant_shut() {
    let playback = Playback::read(&manifest(vec![
        layer("face", "face", None, None, [0.0, 0.0, 300.0, 400.0]),
        layer("eye-close-L", "eye-close", Some("L"), Some("eyeClose"), [100.0, 100.0, 40.0, 20.0]),
        layer("eye-close2-L", "eye-close2", Some("L"), Some("eyeClose"), [100.0, 100.0, 40.0, 20.0]),
        layer("eye-close-R", "eye-close", Some("R"), Some("eyeClose"), [160.0, 100.0, 40.0, 20.0]),
    ]))
    .unwrap();
    let mut eyes = crate::stage::ClosedEyes::new(&playback);
    let shown = |eyes: &crate::stage::ClosedEyes| eyes.apply(&playback, vec![[1.0, 0.0, 0.0, 0.0]; 4]).iter().map(|s| s[0]).collect::<Vec<f32>>();
    // Open: the first drawing (which the closed-eye channel then fades) and none of the second.
    assert_eq!(shown(&eyes), vec![1.0, 1.0, 0.0, 1.0]);
    // Meant shut a moment: the second has crossfaded in on the left; the right has only one.
    for _ in 0..60 {
        eyes.step(0.1, 0.1, 1.0 / 60.0);
    }
    assert_eq!(shown(&eyes), vec![1.0, 0.0, 1.0, 1.0]);
    // Opening a little stays with it, until past 0.38.
    eyes.step(0.33, 0.33, 0.5);
    assert_eq!(shown(&eyes)[2], 1.0);
    eyes.step(0.5, 0.5, 0.5);
    eyes.step(0.5, 0.5, 0.5);
    assert_eq!(shown(&eyes), vec![1.0, 1.0, 0.0, 1.0]);
}

#[test]
fn a_slower_eye_ease_closes_her_open_eye_sooner() {
    let playback = Playback::read(&manifest(vec![
        layer("face", "face", None, None, [0.0, 0.0, 300.0, 400.0]),
        layer("eye-L", "eye", Some("L"), Some("eyeOpen"), [100.0, 100.0, 40.0, 20.0]),
    ]))
    .unwrap();
    let shown = |open: f64, ease: f64| {
        let mut d = Driver::default();
        (d[Key::eyeOpenL], d[Key::eyeOpenR], d[Key::eyeEase]) = (open, open, ease);
        crate::stage::layers(&playback, &d, &[1.0, 0.0, 0.0, 0.0, 0.0], 1.0)[1][0]
    };
    // At her rest ease (0.3) an eye 0.26 open is drawn open; a slower ease (0.5) has shut it.
    assert!(shown(0.26, 0.3) == 1.0, "{}", shown(0.26, 0.3));
    assert_eq!(shown(0.26, 0.5), 0.0);
    assert_eq!(shown(1.0, 1.0), 1.0);
}

#[test]
fn a_directed_torso_turn_takes_its_share_of_her_torso_over() {
    let mut torso = crate::torso::Torso::default();
    // Wholly directed, her torso shows the directed turn at the head's share, whatever her head does.
    let mut yaw = 0.0;
    for _ in 0..60 {
        yaw = torso.step(1.0, 0.0, 1.0 / 60.0, 1.0, false, (0.7, 1.0));
    }
    assert!((yaw - 0.7 * 0.45).abs() < 1e-9, "{yaw}");
    // Half directed, half her own following.
    let own = torso.step(1.0, 0.0, 1.0 / 60.0, 1.0, false, (0.0, 0.0));
    let half = torso.step(1.0, 0.0, 0.0, 1.0, false, (0.7, 0.5));
    assert!((half - (own * 0.5 + 0.7 * 0.45)).abs() < 1e-9, "{half} {own}");
}

#[test]
fn standing_her_arms_hang_from_their_shoulders_as_her_lean_carries_them() {
    // `writeArmJoint`: an arm's joint vertex goes through `deformAnime25DSecondaryPoint`, whose `carryOnFigure` skins it
    // on her bones and then leans it with them (`pitch.carryPoint` with its layer's `figurePitch`), before it is taken
    // off to the shoulder; and in `updateSprings` the lean it takes is the one `prepareHeadFrame` has just asked.
    use crate::figure::{Body, Lean};
    let piece = |name: &str, role: &str, side: Option<&str>, rect: [f32; 4], atlas: [f32; 4]| {
        json!({"name": name, "role": role, "group": "body", "side": side, "x": rect[0], "y": rect[1], "w": rect[2], "h": rect[3], "depth": 1, "z": 1,
               "atlas": {"x": atlas[0], "y": atlas[1], "w": atlas[2], "h": atlas[3]}})
    };
    let anchors = json!({"bodyPivot": {"x": 150, "y": 180}, "neckPivot": {"x": 150, "y": 90}, "neckBottom": 100, "groundY": 390, "faceScale": 1,
                         "face": {"x0": 120, "x1": 180, "y0": 20, "y1": 80, "cx": 150, "cy": 50},
                         "skeleton": {"joints": {"shoulderL": {"x": 105, "y": 105}, "shoulderR": {"x": 195, "y": 125}}}});
    let layers = vec![
        layer("face", "face", None, None, [120.0, 20.0, 60.0, 60.0]),
        piece("legwear-L", "legwear", Some("L"), [110.0, 180.0, 35.0, 210.0], [0.0, 0.0, 0.1, 0.1]),
        piece("legwear-R", "legwear", Some("R"), [155.0, 180.0, 35.0, 210.0], [0.0, 0.0, 0.1, 0.1]),
        piece("handwear-L", "handwear", Some("L"), [95.0, 100.0, 20.0, 100.0], [0.0, 0.0, 0.25, 0.5]),
        piece("handwear-R", "handwear", Some("R"), [185.0, 100.0, 20.0, 100.0], [0.5, 0.0, 0.25, 0.5]),
    ];
    let mut playback = Playback::read(&manifest_with(layers, json!({"anchors": anchors}))).unwrap();
    stand(&mut playback, 150.0, 140.0);
    let mesh = Mesh::build(&playback).unwrap();
    let atlas = Atlas { width: 64, height: 64, levels: vec![[230u8, 190, 170, 255].repeat(64 * 64)] };
    let new = || Body::new(&playback, &mesh.ranges, &mesh.rest, Some(&atlas)).unwrap();
    // Each joint vertex as drawn before her bones carry it: where it was drawn.
    let rest = |layer: usize, vertex: usize| {
        let [x, y] = mesh.rest[mesh.ranges[layer].as_ref()?.start + vertex];
        Some(([x as f64, y as f64], [x as f64, y as f64]))
    };
    let joints: Vec<(usize, usize, [f64; 2])> = new().arms().joints().collect();
    assert_eq!(joints.len(), 2, "both arms hang from her shoulders");
    // Her shoulders stand unevenly, as found ones do: her lower joint vertex is below their mean (`figurePitchRest`'s
    // `shoulderY`), down where an arm hangs on beside her trunk, not where it is her trunk's.
    let shoulder_y = new().pitch().unwrap().rest.shoulder_y;
    assert!(joints.iter().any(|&(layer, vertex, _)| rest(layer, vertex).unwrap().1[1] > shoulder_y + 5.0), "{shoulder_y}");
    let shoulders = |body: &Body| joints.iter().map(|&(layer, _, _)| body.arms().shoulder(layer).unwrap()).collect::<Vec<_>>();
    // Leaning toward you as a held `bodyPitch` has her, her physics off: each arm hangs from where her joint vertex
    // is drawn, taken off to its shoulder.
    let mut body = new();
    for _ in 0..3 {
        body.ask_and_step(0.0, 1.0 / 60.0, rest, |p| p, Lean { pitch: 1.0, ..Default::default() }, false);
    }
    let mut drawn = mesh.rest.clone();
    body.carry(&mesh.ranges, &mesh.rest, &mut drawn, &crate::figure::Turning { torso: None, yaw: 0.0, neck_bottom: 100.0, chest_y: 140.0 });
    let mut upright = new();
    for _ in 0..3 {
        upright.ask_and_step(0.0, 1.0 / 60.0, rest, |p| p, Lean::default(), false);
    }
    let upright = shoulders(&upright);
    for (&(layer, vertex, pivot), shoulder) in joints.iter().zip(shoulders(&body)) {
        let at = mesh.ranges[layer].as_ref().unwrap().start + vertex;
        let expected = [pivot[0] + (drawn[at][0] - mesh.rest[at][0]) as f64, pivot[1] + (drawn[at][1] - mesh.rest[at][1]) as f64];
        assert!((shoulder[0] - expected[0]).abs() < 1e-3 && (shoulder[1] - expected[1]).abs() < 1e-3, "layer {layer}: {shoulder:?}, not {expected:?}");
        // (Which her lean has moved: upright, it would be elsewhere.)
        let upright = upright[joints.iter().position(|j| j.0 == layer).unwrap()];
        assert!((shoulder[0] - upright[0]).hypot(shoulder[1] - upright[1]) > 0.5, "{shoulder:?} {upright:?}");
    }
    // With her physics on, the frame a lean is asked her shoulders already go with it.
    let mut body = new();
    for _ in 0..3 {
        body.ask_and_step(0.0, 1.0 / 60.0, rest, |p| p, Lean::default(), true);
    }
    let still = shoulders(&body);
    body.ask_and_step(0.0, 1.0 / 60.0, rest, |p| p, Lean { pitch: 1.0, ..Default::default() }, true);
    for (now, was) in shoulders(&body).iter().zip(&still) {
        assert!((now[0] - was[0]).hypot(now[1] - was[1]) > 1e-3, "{now:?} {was:?}");
    }
}

#[test]
fn standing_in_a_turn_her_arms_hang_from_where_their_joints_are_drawn_in_their_own_columns() {
    // `writeArmJoint`: an arm's joint vertex goes through the whole of `deformAnime25DSecondaryPoint`, `turnWithTorso`
    // with it: on a standing figure her sleeve is her arm's own column (`figureSleeveOffsetX`), coming after her chest
    // (`armLag`), not a bust's sleeve taken across by its share of the torso's turn.
    let piece = |name: &str, role: &str, side: Option<&str>, rect: [f32; 4], atlas: [f32; 4]| {
        json!({"name": name, "role": role, "group": "body", "side": side, "x": rect[0], "y": rect[1], "w": rect[2], "h": rect[3], "depth": 1, "z": 1,
               "atlas": {"x": atlas[0], "y": atlas[1], "w": atlas[2], "h": atlas[3]}})
    };
    let anchors = json!({"bodyPivot": {"x": 150, "y": 180}, "neckPivot": {"x": 150, "y": 90}, "neckBottom": 100, "groundY": 390, "faceScale": 1,
                         "face": {"x0": 120, "x1": 180, "y0": 20, "y1": 80, "cx": 150, "cy": 50},
                         "skeleton": {"joints": {"shoulderL": {"x": 105, "y": 105}, "shoulderR": {"x": 195, "y": 125}}}});
    let layers = vec![
        layer("face", "face", None, None, [120.0, 20.0, 60.0, 60.0]),
        piece("legwear-L", "legwear", Some("L"), [110.0, 180.0, 35.0, 210.0], [0.0, 0.0, 0.1, 0.1]),
        piece("legwear-R", "legwear", Some("R"), [155.0, 180.0, 35.0, 210.0], [0.0, 0.0, 0.1, 0.1]),
        piece("handwear-L", "handwear", Some("L"), [95.0, 100.0, 20.0, 100.0], [0.0, 0.0, 0.25, 0.5]),
        piece("handwear-R", "handwear", Some("R"), [185.0, 100.0, 20.0, 100.0], [0.5, 0.0, 0.25, 0.5]),
    ];
    let mut playback = Playback::read(&manifest_with(layers, json!({"anchors": anchors}))).unwrap();
    stand(&mut playback, 150.0, 140.0);
    playback.limbs = crate::columns::read(&playback, &Pixels::new(64, 64, [255u8; 4].repeat(64 * 64)));
    let mesh = Mesh::build(&playback).unwrap();
    let atlas = Atlas { width: 64, height: 64, levels: vec![[230u8, 190, 170, 255].repeat(64 * 64)] };
    let joints: Vec<(usize, usize, [f64; 2])> = crate::figure::Body::new(&playback, &mesh.ranges, &mesh.rest, Some(&atlas)).unwrap().arms().joints().collect();
    assert_eq!(joints.len(), 2, "both arms hang from her shoulders");
    let mut stage = Stage::new(&playback, &mesh, Some(&atlas));
    let mut d = Driver::default();
    let step = |stage: &mut Stage, d: &Driver, i: usize| {
        let mut frame = StageFrame::new(i as f64 / 60.0, if i == 0 { 0.0 } else { 1.0 / 60.0 }, d);
        (frame.idle, frame.breathing, frame.breath) = (false, false, false);
        stage.step(&playback, &mesh, &frame);
    };
    let gap = |stage: &Stage, layer: usize, vertex: usize, pivot: [f64; 2]| {
        let at = mesh.ranges[layer].as_ref().unwrap().start + vertex;
        let (drawn, rest) = (stage.positions()[at], mesh.rest[at]);
        let shoulder = stage.shoulder(layer).unwrap();
        (shoulder[0] - pivot[0] - (drawn[0] - rest[0]) as f64).hypot(shoulder[1] - pivot[1] - (drawn[1] - rest[1]) as f64)
    };
    for i in 0..30 {
        step(&mut stage, &d, i);
    }
    // The frame she is directed round, her arms' joints already drawn in it: the one hung lower beside her trunk
    // comes after her chest by its hand's share (`armLag`), and hangs from there as drawn but for her arms' first
    // step after her chest (`turn.follow`).
    d[Key::torsoTurn] = 1.0;
    step(&mut stage, &d, 30);
    for &(layer, vertex, pivot) in &joints {
        let gap = gap(&stage, layer, vertex, pivot);
        assert!(gap < 0.2, "layer {layer}: {gap}");
    }
    // Turned and held there until all of her has come round and her arms hang still.
    for i in 31..600 {
        step(&mut stage, &d, i);
    }
    for &(layer, vertex, pivot) in &joints {
        assert!(playback.limbs.iter().any(|(at, _)| *at == layer), "layer {layer}: a column of its own");
        let gap = gap(&stage, layer, vertex, pivot);
        assert!(gap < 1e-2, "layer {layer}: {gap}");
        // (Where her turn has taken it across.)
        let at = mesh.ranges[layer].as_ref().unwrap().start + vertex;
        assert!((stage.positions()[at][0] - mesh.rest[at][0]).abs() > 1.0, "layer {layer}");
    }
}

#[test]
fn standing_her_hairs_roots_are_carried_as_she_was_asked_to_lean_before_her_parts_came_after_it() {
    // `updateSprings`: with her physics, `writeHairRootMotion` carries her hair's roots right after `prepareHeadFrame`
    // asked the lean and turn, before `stepParts` lets her trunk come after them (`pitch.follow`, `turn.follow`) and
    // before her bones are posed again from her stance and asked again as drawn.
    use crate::figure::{Body, Lean};
    let anchors = json!({"bodyPivot": {"x": 150, "y": 180}, "neckPivot": {"x": 150, "y": 90}, "neckBottom": 100, "groundY": 390, "faceScale": 1,
                         "face": {"x0": 120, "x1": 180, "y0": 20, "y1": 80, "cx": 150, "cy": 50}});
    let mut leg = layer("legwear-L", "legwear", Some("L"), None, [110.0, 180.0, 35.0, 210.0]);
    leg["group"] = json!("body");
    let mut playback = Playback::read(&manifest_with(vec![layer("face", "face", None, None, [120.0, 20.0, 60.0, 60.0]), leg], json!({"anchors": anchors}))).unwrap();
    stand(&mut playback, 150.0, 140.0);
    // (A sway drawn in her leg, for her parts' lags: what is carried as asked is all of her, her lean, her turn and
    // how her parts trail.)
    playback.part_profile = Some(
        serde_json::from_value(json!({"parts": [{"name": "hem", "layer": "legwear-L", "separate": false, "box": [110, 200, 145, 390],
                                                 "anchor": [127, 200], "motion": "sway", "bone": "hips", "stiffness": 0.3, "weight": 0.5}]}))
        .unwrap(),
    );
    // (Her leg a column of its own, which her turn takes round as far as her hips have come.)
    playback.limbs = crate::columns::read(&playback, &Pixels::new(64, 64, [255u8; 4].repeat(64 * 64)));
    let mesh = Mesh::build(&playback).unwrap();
    let mut body = Body::new(&playback, &mesh.ranges, &mesh.rest, None).unwrap();
    for _ in 0..3 {
        body.ask_and_step(0.0, 1.0 / 60.0, |_, _| None, |p| p, Lean::default(), true);
    }
    // Her weight going over, her parts trailing...
    body.ask_and_step(0.6, 1.0 / 60.0, |_, _| None, |p| p, Lean::default(), true);
    // ...as she is asked to lean toward you and turn.
    let lean = Lean { pitch: 1.0, yaw: 0.4, blend: 1.0, turn: 1.0, ..Default::default() };
    body.ask(0.6, &lean);
    // (As she is asked, carried as she is now.)
    let mut asked = body.clone();
    asked.forget_roots();
    let pose = body.supporting(0.6);
    body.step(0.6, 1.0 / 60.0, |_, _| None, |p| p, lean, true);
    let carried_layers: Vec<_> = mesh.ranges.to_vec();
    let torso = (crate::package::TorsoProfile { enabled: true, blend: 1.0, center_x: 150.0, radius_x: 60.0, radius_z: 45.0, yaw_follow_scale: None, neck_depth: Some(0.25) }, 1.0);
    let turning = crate::figure::Turning { torso: Some(&torso), yaw: 0.4, neck_bottom: 100.0, chest_y: 140.0 };
    let roots = |body: &Body| {
        let mut out = mesh.rest.clone();
        body.carry_on(&pose, &carried_layers, &mesh.rest, &mut out, &turning, true);
        out
    };
    let carried = roots(&body);
    assert!(carried.iter().zip(&roots(&asked)).all(|(a, b)| a.map(f32::to_bits) == b.map(f32::to_bits)), "carried as asked");
    // (Which is not as she has come after it: carried so, they would be elsewhere.)
    let mut followed = body.clone();
    followed.forget_roots();
    let moved = carried.iter().zip(&roots(&followed)).map(|(a, b)| (a[0] - b[0]).hypot(a[1] - b[1])).fold(0.0f32, f32::max);
    assert!(moved > 1e-3, "{moved}");
    // Without her physics, they are carried as she is drawn.
    let mut still = body.clone();
    still.ask_and_step(0.6, 1.0 / 60.0, |_, _| None, |p| p, lean, false);
    let mut drawn = still.clone();
    drawn.forget_roots();
    assert!(roots(&still).iter().zip(&roots(&drawn)).all(|(a, b)| a.map(f32::to_bits) == b.map(f32::to_bits)), "carried as drawn");
}

#[test]
fn standing_taken_in_place_of_another_her_skirt_knees_and_parts_start_where_her_lean_holds_them() {
    // bodySwap.test.ts, partSway.test.ts: a package taken in place of another (`settle_next`) has her stance and her
    // parts' sway settle for two steps, the first on bones not yet posed, the second where her lean puts them.
    use crate::figure::{Body, Lean};
    let anchors = json!({"bodyPivot": {"x": 150, "y": 180}, "neckPivot": {"x": 150, "y": 90}, "neckBottom": 100, "groundY": 390, "faceScale": 1,
                         "face": {"x0": 120, "x1": 180, "y0": 20, "y1": 80, "cx": 150, "cy": 50}});
    let mut leg = layer("legwear-L", "legwear", Some("L"), None, [110.0, 180.0, 35.0, 210.0]);
    leg["group"] = json!("body");
    let mut playback = Playback::read(&manifest_with(vec![layer("face", "face", None, None, [120.0, 20.0, 60.0, 60.0]), leg], json!({"anchors": anchors}))).unwrap();
    stand(&mut playback, 150.0, 140.0);
    playback.part_profile = Some(
        serde_json::from_value(json!({"parts": [{"name": "hem", "layer": "legwear-L", "separate": false, "box": [110, 200, 145, 390],
                                                 "anchor": [127, 200], "motion": "sway", "bone": "hips", "stiffness": 0.3, "weight": 0.5}]}))
        .unwrap(),
    );
    let mesh = Mesh::build(&playback).unwrap();
    let new = || Body::new(&playback, &mesh.ranges, &mesh.rest, None).unwrap();
    let step = |body: &mut Body, sway: f64| body.ask_and_step(sway, 1.0 / 60.0, |_, _| None, |p| p, Lean::default(), true);
    // Long held so, where her lean holds them.
    let mut held = new();
    for _ in 0..600 {
        step(&mut held, 0.6);
    }
    let (_, skirt, bend, lags) = held.settling();
    assert!(bend[0] > 0.5 && lags.len() == 1, "{bend:?} {lags:?}");
    let stance = |body: &Body| {
        let (_, s, b, _) = body.settling();
        (s - skirt).abs().max((b[0] - bend[0]).abs()).max((b[1] - bend[1]).abs())
    };
    let lag = |body: &Body| body.settling().3.iter().zip(&lags).map(|(a, b)| (a[0] - b[0]).hypot(a[1] - b[1])).fold(0.0, f64::max);
    let mut next = new();
    next.settle_next();
    // Its first step finds her bones not yet posed; its second, where her lean puts them.
    step(&mut next, 0.0);
    assert_eq!(next.settling().0, 1);
    step(&mut next, 0.6);
    assert_eq!(next.settling().0, 0);
    assert!(lag(&next) < 1e-9, "{:?}", next.settling());
    // Her skirt and knees stay there.
    for _ in 0..10 {
        assert!(stance(&next) < 1e-4, "{:?} {:?}", next.settling(), held.settling());
        step(&mut next, 0.6);
    }
    // Her first package's: from straight up, trailing her bones' first pose.
    let mut first = new();
    step(&mut first, 0.0);
    step(&mut first, 0.6);
    let (settling, s, b, l) = first.settling();
    assert_eq!(settling, 0);
    assert!((b[0] - bend[0]).abs() > 0.3, "knee {b:?}");
    assert!((s - skirt).abs() > 0.5, "skirt {s} {skirt}");
    assert!(l[0][0].hypot(l[0][1]) > 0.5, "lag {l:?}");
    // Leaning toward you, her hips down: her hem is not left up over them to fall after (standing.ts `settle(this.fall)`).
    let leaning = Lean { pitch: 0.8, ..Lean::default() };
    let lean_step = |body: &mut Body| body.ask_and_step(0.0, 1.0 / 60.0, |_, _| None, |p| p, leaning, true);
    let mut first = new();
    lean_step(&mut first);
    assert!(first.skirt_lift() > 0.3, "her first package's hem is left up: {}", first.skirt_lift());
    let mut next = new();
    next.settle_next();
    lean_step(&mut next);
    lean_step(&mut next);
    assert!(next.skirt_lift().abs() < 1e-9, "{}", next.skirt_lift());
}

#[test]
fn taken_in_place_of_another_her_hair_and_earrings_hang_still_from_her_first_step_not_on_her_first_package() {
    // bodySwap.test.ts: `Stage::carry_on` (a swap, never a first load) has her stance settle next, and her first step
    // after it, with her physics, has each lock hang still for two steps and each earring for two frames.
    let gold = |_: f32, _: f32| [210, 170, 60, 255];
    let (mut playback, rgba) = painted(&[
        ("back-hair", "back-hair", [10.0, 0.0, 80.0, 120.0], 0, &gold),
        ("face", "face", [30.0, 0.0, 40.0, 40.0], 80, &gold),
        ("earring", "earwear", [20.0, 30.0, 6.0, 20.0], 120, &gold),
    ]);
    (playback.layers[0].phys, playback.layers[0].strands) = (Some("hair".into()), vec![crate::package::Strand { x: 50.0, root_y: 5.0, tip_y: 115.0 }]);
    playback.attachments = vec![(2, crate::attach::Held::Rigid(crate::attach::Hold { host: 1, anchor: [23.0, 31.0], coiffure: false, patch: None }))];
    stand(&mut playback, 50.0, 110.0);
    let atlas = Atlas { width: 256, height: 256, levels: vec![rgba] };
    let mesh = Mesh::build(&playback).unwrap();
    let mut d = Driver::default();
    d[Key::angleZ] = 0.4;
    let stage = || Stage::new(&playback, &mesh, Some(&atlas));
    let at = |i: usize, physics: bool| {
        let mut frame = StageFrame::new(1.0 + i as f64 / 60.0, 1.0 / 60.0, &d);
        frame.physics = physics;
        frame
    };
    let mut first = stage();
    assert_eq!(first.settling(), (Some(0), vec![0], vec![0]));
    for i in 0..3 {
        first.step(&playback, &mesh, &at(i, true));
    }
    assert_eq!(first.settling(), (Some(0), vec![0], vec![0]), "her first package's");
    let mut next = stage();
    next.carry_on(&first);
    assert_eq!(next.settling(), (Some(2), vec![0], vec![0]));
    // A step not drawn: her lock hangs still for one more, her earring, not yet drawn, for both its frames.
    next.substep(&playback, &mesh, &at(3, true));
    assert_eq!(next.settling(), (Some(1), vec![1], vec![2]));
    next.step(&playback, &mesh, &at(4, true));
    assert_eq!(next.settling(), (Some(0), vec![0], vec![1]));
    next.step(&playback, &mesh, &at(5, true));
    assert_eq!(next.settling(), (Some(0), vec![0], vec![0]));
    // Taken with her physics off, nothing is left to hang still once it is on.
    let mut off = stage();
    off.carry_on(&first);
    off.step(&playback, &mesh, &at(3, false));
    off.step(&playback, &mesh, &at(4, true));
    assert_eq!(off.settling(), (Some(0), vec![0], vec![0]));
}

/// A layer to paint: `(name, role, [x, y, w, h], atlas x, its colour by canvas point)`.
type Painted<'a> = (&'a str, &'a str, [f32; 4], usize, &'a dyn Fn(f32, f32) -> [u8; 4]);

/// A 256 × 256 atlas (straight), and layers placed in it one canvas pixel to one atlas pixel.
fn painted(layers: &[Painted]) -> (Playback, Vec<u8>) {
    let (manifest, rgba) = painted_package(layers);
    (Playback::read(&manifest).unwrap(), rgba)
}

/// `painted`'s manifest, and its atlas.
fn painted_package(layers: &[Painted]) -> (Vec<u8>, Vec<u8>) {
    let mut rgba = vec![0u8; 256 * 256 * 4];
    let mut json_layers = Vec::new();
    for (name, role, [x, y, w, h], ax, paint) in layers {
        for row in 0..*h as usize {
            for col in 0..*w as usize {
                let at = (row * 256 + ax + col) * 4;
                rgba[at..at + 4].copy_from_slice(&paint(x + col as f32 + 0.5, y + row as f32 + 0.5));
            }
        }
        json_layers.push(json!({"name": name, "role": role, "group": "body", "x": x, "y": y, "w": w, "h": h, "z": 0, "depth": 1,
                                "atlas": {"x": *ax as f32 / 256.0, "y": 0.0, "w": w / 256.0, "h": h / 256.0}}));
    }
    let anchors = json!({"bodyPivot": {"x": 50, "y": 190}, "neckPivot": {"x": 50, "y": 75}, "neckBottom": 80, "faceScale": 1,
                         "face": {"x0": 30, "x1": 70, "y0": 0, "y1": 40, "cx": 50, "cy": 20}});
    (manifest_with(json_layers, json!({"anchors": anchors})), rgba)
}

/// A PNG of `rgba` (straight, `width` × `height`).
pub(crate) fn png_of(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(rgba).unwrap();
    writer.finish().unwrap();
    out
}

const SKIN: [u8; 4] = [235, 196, 178, 255];
const CLOTH: [u8; 4] = [60, 80, 200, 255];

#[test]
fn her_neck_is_drawn_over_her_open_top_fading_into_its_skin_with_her_choker_over_it() {
    let skin = |_: f32, _: f32| SKIN;
    let gold = |_: f32, _: f32| [210, 170, 60, 255];
    // Her top from her collarbones down, open at the throat: its neckline drawn as her skin.
    let open = |x: f32, y: f32| if (40.0..60.0).contains(&x) && y < 100.0 { SKIN } else { CLOTH };
    let (playback, rgba) = painted(&[
        ("neckwear", "neckwear", [40.0, 72.0, 20.0, 12.0], 0, &gold),
        ("neck", "neck", [40.0, 30.0, 20.0, 70.0], 32, &skin),
        ("topwear", "topwear", [0.0, 70.0, 100.0, 130.0], 64, &open),
    ]);
    let neck = crate::neck::resolve(&playback, &Pixels::new(256, 256, rgba.clone())).expect("an open neckline");
    assert_eq!((neck.neck, neck.body), (1, 2));
    // It fades out down the rows where it is drawn as the top's skin, to its foot.
    assert!((neck.fade_start - 40.5 / 70.0).abs() < 1e-9 && (neck.fade_end - 69.5 / 70.0).abs() < 1e-9, "{neck:?}");
    // Over the top, and the choker it buried over it.
    assert_eq!(neck.order, vec![2, 1, 0]);

    // A top closed up to her chin is no open neckline, nor is one with a collar.
    let closed = |_: f32, _: f32| CLOTH;
    let (playback, rgba) = painted(&[("neck", "neck", [40.0, 30.0, 20.0, 70.0], 32, &skin), ("topwear", "topwear", [0.0, 35.0, 100.0, 165.0], 64, &closed)]);
    assert_eq!(crate::neck::resolve(&playback, &Pixels::new(256, 256, rgba.clone())), None);
    let (playback, rgba) = painted(&[
        ("neck", "neck", [40.0, 30.0, 20.0, 70.0], 32, &skin),
        ("topwear", "topwear", [0.0, 70.0, 100.0, 130.0], 64, &open),
        ("collar-back", "collar-back", [30.0, 60.0, 40.0, 20.0], 170, &closed),
    ]);
    assert_eq!(crate::neck::resolve(&playback, &Pixels::new(256, 256, rgba.clone())), None);
}

#[test]
fn her_neck_is_not_lifted_over_a_top_drawn_over_her_face() {
    let skin = |_: f32, _: f32| SKIN;
    let gold = |_: f32, _: f32| [210, 170, 60, 255];
    let clear = |_: f32, _: f32| [0, 0, 0, 0];
    let open = |x: f32, y: f32| if (40.0..60.0).contains(&x) && y < 100.0 { SKIN } else { CLOTH };
    // A cardigan drawn over the foot of her neck in its own colour.
    let closed = |_: f32, y: f32| if y < 100.0 { CLOTH } else { [0, 0, 0, 0] };
    let neck: Painted = ("neck", "neck", [40.0, 30.0, 20.0, 70.0], 0, &skin);
    let face: Painted = ("face", "face", [30.0, 0.0, 40.0, 40.0], 20, &skin);
    let top: Painted = ("topwear", "topwear", [20.0, 70.0, 60.0, 130.0], 60, &open);
    // Two pieces that cover none of her neck (drawn from the same clear block of the atlas).
    let collar: Painted = ("topwear:collar", "topwear", [20.0, 70.0, 60.0, 130.0], 120, &clear);
    let bow: Painted = ("topwear:bow", "topwear", [20.0, 70.0, 60.0, 130.0], 120, &clear);
    let cardigan: Painted = ("topwear:cardigan", "topwear", [20.0, 70.0, 60.0, 130.0], 180, &closed);
    let choker: Painted = ("neckwear", "neckwear", [42.0, 72.0, 16.0, 12.0], 240, &gold);
    let order = |layers: &[Painted]| {
        let (manifest, rgba) = painted_package(layers);
        let mut nine = as_eight(&manifest);
        nine["anime25dPlayback"]["version"] = json!(9);
        for (i, layer) in layers.iter().enumerate().filter(|(_, layer)| layer.0.contains(':')) {
            nine["anime25dPlayback"]["layers"][i]["piece"] = json!(layer.0);
        }
        let playback = Playback::read(&serde_json::to_vec(&nine).unwrap()).unwrap();
        let names = |order: Vec<usize>| order.into_iter().map(|i| playback.layers[i].name.clone()).collect::<Vec<_>>();
        let at = playback.layers.iter().position(|l| l.role == "neck").unwrap();
        (crate::neck::bodies(&playback.layers, at), crate::neck::resolve(&playback, &Pixels::new(256, 256, rgba)).map(|neck| names(neck.order)))
    };
    let drawn = |names: &[&str]| Some(names.iter().map(|name| name.to_string()).collect::<Vec<_>>());
    // Her one top: under her face the neck is drawn over it; over her face (an `order` step can put it over her hair)
    // it is over her neck too.
    assert_eq!(order(&[neck, top, face]), (vec![1], drawn(&["topwear", "neck", "face"])));
    assert_eq!(order(&[neck, face, top]), (vec![], None));
    // A neck her package draws over her face is lifted over her top as ever: her face is not between them.
    assert_eq!(order(&[face, neck, top]), (vec![2], drawn(&["face", "topwear", "neck"])));
    // A piece that covers none of her neck, moved over her face: the neck is drawn over the pieces left under her
    // face, and does not follow the moved one there.
    assert_eq!(order(&[neck, top, collar, bow, face]), (vec![3], drawn(&["topwear", "topwear:collar", "topwear:bow", "neck", "face"])));
    assert_eq!(order(&[neck, top, collar, face, bow]), (vec![2], drawn(&["topwear", "topwear:collar", "neck", "face", "topwear:bow"])));
    // What hangs at her neck is lifted over it as before the piece was moved.
    assert_eq!(
        order(&[neck, top, choker, collar, bow, face]),
        (vec![4], drawn(&["topwear", "topwear:collar", "topwear:bow", "neck", "neckwear", "face"]))
    );
    assert_eq!(
        order(&[neck, top, choker, collar, face, bow]),
        (vec![3], drawn(&["topwear", "topwear:collar", "neck", "neckwear", "face", "topwear:bow"]))
    );
    // A piece drawn over the foot of her neck keeps the neck where it was, under her face or moved over it: the
    // surface is read with it either way, so the step changes nothing but where that piece is drawn.
    assert_eq!(order(&[neck, top, collar, cardigan, face]), (vec![3], None));
    assert_eq!(order(&[neck, top, collar, face, cardigan]), (vec![2], None));
    // Every piece over her face: nothing under it for the neck to be drawn over.
    assert_eq!(order(&[neck, face, top, collar]), (vec![], None));
}

#[test]
fn each_layer_reads_its_own_pixels_and_a_repaint_is_the_repainted_layers_alone() {
    // Her top, and a gesture arm drawn from the same block of the atlas (as an import may cut one).
    let cloth = |_: f32, _: f32| CLOTH;
    let (playback, rgba) = painted(&[("topwear", "topwear", [0.0, 40.0, 100.0, 160.0], 0, &cloth), ("arm", "arm-variant", [0.0, 40.0, 100.0, 160.0], 0, &cloth)]);
    let [top, arm] = [&playback.layers[0], &playback.layers[1]];
    let mut pixels = Pixels::new(256, 256, rgba);
    let as_drawn = pixels.layer(arm).unwrap();
    let red = Art { width: 100, height: 160, pixels: [200, 0, 0, 255].repeat(100 * 160) };
    pixels.repaint(top, red.clone());
    // Her top reads its repaint, and it is drawn; the arm still reads what the package drew there, even were it
    // named as her top is (a name need not be unique).
    assert_eq!(pixels.layer(top), Some(red.clone()));
    assert_eq!(pixels.layer(arm), Some(as_drawn.clone()));
    let twin = crate::package::Layer { name: top.name.clone(), ..arm.clone() };
    assert_eq!(pixels.layer(&twin), Some(as_drawn.clone()));
    assert_eq!(&pixels.clone().into_drawn()[..4], &[200, 0, 0, 255]);
    // What is only drawn over her top (her shoulders' seams) no layer reads.
    let blue = Art { width: 100, height: 160, pixels: [0, 0, 200, 255].repeat(100 * 160) };
    pixels.patch(top, &blue);
    assert_eq!(pixels.layer(top), Some(red.clone()));
    assert_eq!(pixels.layer(arm), Some(as_drawn.clone()));
    assert_eq!(&pixels.clone().into_drawn()[..4], &[0, 0, 200, 255]);
    // A piece laid on a strip below reads its own pixels there; her layers read theirs in the taller atlas.
    let mut piece = playback.layers[1].clone();
    piece.name = "part:0:charm".into();
    piece.id = crate::package::next_id(&playback.layers);
    piece.atlas = crate::package::Region { x: 8.0 / 256.0, y: 264.0 / 272.0, w: 2.0 / 256.0, h: 2.0 / 272.0 };
    let charm = Art { width: 2, height: 2, pixels: [9, 9, 9, 255].repeat(4) };
    pixels.grow(272);
    pixels.lay(piece.id, charm.clone(), [8, 264]);
    assert_eq!(pixels.layer(&piece), Some(charm));
    let mut moved = arm.clone();
    moved.atlas.y *= 256.0 / 272.0;
    moved.atlas.h *= 256.0 / 272.0;
    assert_eq!(pixels.layer(&moved), Some(as_drawn));
    let drawn = pixels.into_drawn();
    assert_eq!((drawn.len(), &drawn[(264 * 256 + 8) * 4..][..4]), (256 * 272 * 4, &[9, 9, 9, 255][..]));
}

#[test]
fn her_temples_clear_to_the_row_her_eyes_stand_at_where_the_package_gives_thirds() {
    // Her face and her eyes at thirds of a pixel, as a canvas 1042 wide gives them: her eyes stand a whole number of rows
    // down her face, and kept in singles (her face, her eyes, or both) a hair less, which clears a row fewer.
    for (face_y, eye_y, rows) in [(33.666666666666664, 64.66666666666667, 31), (33.666666666666664, 54.666666666666664, 21), (33.333333333333336, 54.333333333333336, 21)] {
        let mut face = layer("face", "face", None, None, [90.0, 0.0, 120.0, 120.0]);
        let mut hair = layer("front-hair", "front-hair", None, None, [90.0, 0.0, 120.0, 120.0]);
        for (l, x) in [(&mut face, 0.0), (&mut hair, 0.5)] {
            l["y"] = serde_json::json!(face_y);
            l["atlas"] = serde_json::json!({"x": x, "y": 0.0, "w": 120.0 / 256.0, "h": 120.0 / 256.0});
        }
        let mut m: serde_json::Value = serde_json::from_slice(&manifest(vec![face, hair])).unwrap();
        for eye in ["eyeL", "eyeR"] {
            m["anime25dPlayback"]["anchors"][eye]["y0"] = serde_json::json!(eye_y);
        }
        let rig = crate::package::Rig::read(&serde_json::to_vec(&m).unwrap(), &png_of(256, 256, &[230, 200, 190, 255].repeat(256 * 256))).unwrap();
        // Beside her left eye (it starts 10 px in from her face's edge), all under her hair.
        let alpha = |row: usize| rig.atlas.levels[0][(row * 256 + 5) * 4 + 3];
        assert!(alpha(rows - 1) < 255 && alpha(rows) == 255, "{face_y} {eye_y}: {:?}", [alpha(rows - 2), alpha(rows - 1), alpha(rows)]);
    }
}

#[test]
fn her_scalps_band_is_set_by_where_her_eyes_stand_unrounded() {
    // Her back hair, her face and her fringe, her eyes at thirds of a pixel: the band runs from 0.65 to 0.85 of the way
    // from her face's top to her eyes (`crownOcclusion.ts`), as doubles have it, with one eye too.
    let (face_y, eye_y, back_y) = (33.666666666666664, 84.66666666666667, 13.333333333333334);
    let mut layers: Vec<serde_json::Value> = ["back-hair", "face", "front-hair"].iter().map(|role| layer(role, role, None, None, [90.0, 0.0, 120.0, 120.0])).collect();
    for (l, y) in layers.iter_mut().zip([back_y, face_y, face_y]) {
        l["y"] = json!(y);
    }
    let mut m: serde_json::Value = serde_json::from_slice(&manifest(layers)).unwrap();
    for eye in ["eyeL", "eyeR"] {
        m["anime25dPlayback"]["anchors"][eye]["y0"] = json!(eye_y);
    }
    let mut playback = Playback::read(&serde_json::to_vec(&m).unwrap()).unwrap();
    for _ in 0..2 {
        let band = crate::crown::find(&playback, &Pixels::new(256, 256, vec![255; 256 * 256 * 4])).expect("covered by her fringe and her back hair").band;
        let at = |share: f64| (face_y + (eye_y - face_y) * share - back_y) / 120.0;
        assert!((band.start - at(0.65)).abs() < 1e-12 && (band.end - at(0.85)).abs() < 1e-12, "{band:?}");
        playback.anchors.eye_r = None;
    }
}

#[test]
fn what_a_step_at_load_repaints_of_a_layer_that_layer_reads_from_then_on() {
    let at = |a: &Art, x: usize, y: usize| a.pixels[(y * a.width + x) * 4..][..4].to_vec();
    // Her face scribbled under her fringe: the face reads skin there once it is filled (`fillSkin`).
    let face = |x: f32, y: f32| if y < 20.0 && (x as usize + y as usize).is_multiple_of(5) { [40, 20, 60, 255] } else { [240 - x as u8 / 2, 210 - x as u8 / 2, 200, 255] };
    let fringe = |_: f32, _: f32| [200, 120, 150, 255];
    let (mut playback, rgba) = painted(&[("face", "face", [0.0, 0.0, 60.0, 60.0], 0, &face), ("front-hair", "front-hair", [0.0, 0.0, 60.0, 20.0], 64, &fringe)]);
    playback.layers[1].group = Some("head".into());
    let mut pixels = Pixels::new(256, 256, rgba);
    assert_eq!(at(&pixels.layer(&playback.layers[0]).unwrap(), 12, 13), vec![40, 20, 60, 255]);
    crate::skin::fill(&playback, &mut pixels);
    let filled = at(&pixels.layer(&playback.layers[0]).unwrap(), 12, 13);
    assert!(filled[0] > 200 && filled[2] > 180, "{filled:?}");

    // A gem hanging from her choker: the choker reads the hole it left once it is cut out (`splitHangingParts`), the
    // gem its own pixels below the atlas.
    let choker = |x: f32, y: f32| match (x as usize, y as usize) {
        (_, 10..18) => [30, 30, 40, 255],
        (30, 18..24) => [220, 200, 80, 255],
        (24..37, 24..44) => [200, 30, 60, 255],
        _ => [0, 0, 0, 0],
    };
    let (mut playback, rgba) = painted(&[("neckwear", "neckwear", [0.0, 0.0, 60.0, 60.0], 0, &choker)]);
    playback.part_profile = Some(
        serde_json::from_value(json!({"parts": [{"name": "gem", "layer": "neckwear", "separate": false, "box": [24, 18, 37, 44],
                                                 "anchor": [30, 18], "motion": "dangle", "bone": "neck", "stiffness": 0.6, "weight": 0.5}]}))
        .unwrap(),
    );
    let mut pixels = Pixels::new(256, 256, rgba);
    crate::split::split(&mut playback, &mut pixels);
    assert_eq!(playback.layers.len(), 2, "the gem is cut out");
    let (band, gem) = (pixels.layer(&playback.layers[0]).unwrap(), pixels.layer(&playback.layers[1]).unwrap());
    assert_eq!(at(&band, 30, 30)[3], 0, "where it hung is clear");
    assert_eq!(at(&band, 10, 12)[3], 255, "the band is still there");
    assert_eq!(at(&gem, gem.width / 2, gem.height / 2)[3], 255);
}

#[test]
fn her_shoulders_seams_are_drawn_over_her_top_as_it_was_before_her_collar_was_plained_as_the_web_draws_them() {
    // Her top, scribbled under her neck and her shoulder bare from x 70; her bare arm lying on it; her neck over it.
    let top = |x: f32, y: f32| if (40.0..60.0).contains(&x) && y < 100.0 { [250, 100, 150, 255] } else if x >= 70.0 { SKIN } else { CLOTH };
    let arm = |_: f32, _: f32| [228, 190, 170, 255];
    let skin = |_: f32, _: f32| SKIN;
    let layers: [Painted; 3] = [
        ("topwear", "topwear", [0.0, 70.0, 100.0, 130.0], 0, &top),
        ("handwear-R", "handwear", [70.0, 80.0, 30.0, 100.0], 100, &arm),
        ("neck", "neck", [40.0, 30.0, 20.0, 70.0], 140, &skin),
    ];
    let (manifest, rgba) = painted_package(&layers);
    let (playback, _) = painted(&layers);
    // What each step makes of her top on its own.
    let mut plained = Pixels::new(256, 256, rgba.clone());
    crate::collar::plain(&playback, &mut plained);
    let shoulders = crate::shoulder::find(&playback, &Pixels::new(256, 256, rgba.clone()));
    let body = crate::shoulder::body(&playback, shoulders.as_ref(), &Pixels::new(256, 256, rgba.clone()));
    let seams = crate::shoulder::fill(&playback, shoulders.as_ref(), body.as_ref(), &plained);
    let top_of = |rgba: &[u8]| crate::split::crop(&playback.layers[0], 256, 256, rgba).unwrap();
    let plain_top = plained.layer(&playback.layers[0]).unwrap();
    assert_ne!(plain_top, top_of(&rgba), "her collar is plained");
    assert_eq!(seams.len(), 1, "her seams are painted");
    assert_ne!(seams[0].1, top_of(&rgba));
    // The seams, painted over her top as it was drawn, are drawn over the plained top: the web draws its patches in
    // turn, the seams last, each a whole layer's pixels.
    let rig = Rig::read(&manifest, &png_of(256, 256, &rgba)).unwrap();
    let mut seamed = seams[0].1.pixels.clone();
    premultiply(&mut seamed);
    assert_eq!(crate::split::crop(&rig.playback.layers[0], 256, 256, &rig.atlas.levels[0]).unwrap().pixels, seamed);
}

#[test]
fn her_head_turns_about_her_face_as_it_was_drawn_not_as_its_hidden_skin_was_filled() {
    // Her face, her fringe over it down to just above her eyes and out past its sides: at load the skin under the
    // fringe is filled, and beside her eyes, above them, what the fringe covers is cleared (`fillHiddenSkinSteps`,
    // `clearHiddenTemples`), and her face no longer reads as it was drawn.
    let skin = |_: f32, _: f32| SKIN;
    let hair = |_: f32, _: f32| [60, 40, 30, 255];
    let layers: [Painted; 2] = [("face", "face", [100.0, 20.0, 100.0, 100.0], 0, &skin), ("front-hair", "front-hair", [96.0, 16.0, 108.0, 56.0], 110, &hair)];
    let (manifest, rgba) = painted_package(&layers);
    let mut m: serde_json::Value = serde_json::from_slice(&manifest).unwrap();
    let p = &mut m["anime25dPlayback"];
    for l in p["layers"].as_array_mut().unwrap() {
        l["group"] = json!("head");
    }
    p["anchors"]["eyeL"] = json!({"x0": 120, "x1": 140, "y0": 75, "y1": 85, "icx": 130, "icy": 80, "closeY": 82});
    p["anchors"]["eyeR"] = json!({"x0": 160, "x1": 180, "y0": 75, "y1": 85, "icx": 170, "icy": 80, "closeY": 82});
    let rig = Rig::read(&serde_json::to_vec(&m).unwrap(), &png_of(256, 256, &rgba)).unwrap();
    let atlas = &rig.atlas;
    let repainted = crate::turn::Silhouette::of(&rig.playback, atlas.width as usize, atlas.height as usize, &atlas.levels[0]);
    let drawn = crate::turn::Silhouette::of(&rig.playback, 256, 256, &rgba);
    assert!(drawn.is_some() && repainted.is_some());
    assert_ne!(repainted, drawn, "her face is repainted at load");
    // Her head turns about her face as drawn (`headSilhouetteFromFace` reads it before it is repainted).
    assert_eq!(rig.playback.face_outline, drawn);
    let mesh = Mesh::build(&rig.playback).unwrap();
    assert_eq!(Stage::new(&rig.playback, &mesh, Some(&rig.atlas)).face_outline(), drawn.as_ref());
}

#[test]
fn what_her_neck_hides_of_her_top_is_plained_into_its_cloth_and_nothing_that_shows_changes() {
    let skin = |_: f32, _: f32| SKIN;
    // Under her neck the decomposition painted stray pink.
    let scribbled = |x: f32, y: f32| if (40.0..60.0).contains(&x) && y < 100.0 { [250, 100, 150, 255] } else { CLOTH };
    let (playback, rgba) = painted(&[("topwear", "topwear", [0.0, 40.0, 100.0, 160.0], 64, &scribbled), ("neck", "neck", [40.0, 30.0, 20.0, 70.0], 32, &skin)]);
    let before = rgba.clone();
    let mut pixels = Pixels::new(256, 256, rgba);
    crate::collar::plain(&playback, &mut pixels);
    let rgba = pixels.into_drawn();
    let at = |rgba: &[u8], x: usize, y: usize| rgba[(y * 256 + 64 + x) * 4..][..4].to_vec();
    // In the top's own pixels: canvas (50, 80) is under the neck, (10, 150) shows.
    assert_eq!(at(&rgba, 50, 40), CLOTH.to_vec());
    assert_eq!(at(&rgba, 10, 110), at(&before, 10, 110));
}

#[test]
fn the_cloth_around_her_collar_is_told_by_its_colours_distance_as_math_hypot_gives_it() {
    // `Math.hypot` of three numbers in the reference runtime (V8, Node 24), to the bit: scaled by the largest, the
    // squares summed with Kahan's compensation (`plainHiddenCollars` tells the cloth by it). Each differs in its last
    // bit from the square root of the sum of the squares; the last two from that sum unless it is compensated too.
    let given: [([f64; 3], u64); 8] = [
        ([-30.0, -40.0, -17.0], 0x404a67ce506785e5),
        ([-30.0, -31.0, -28.0], 0x4049b6fbefaa6fb2),
        ([-30.0, -31.0, -6.0], 0x4045c6fbefa6b89a),
        ([-30.0, -22.0, -50.0], 0x404f292ef76be586),
        ([-30.0, -22.0, -39.0], 0x404af2f35d75e521),
        ([-30.0, -22.0, 49.0], 0x404ec2dc7c19a8dc),
        ([-1.0, 6.0, -1.0], 0x4018a85c24f7065a),
        ([-1.0, 21.0, -4.0], 0x403566a3a5b2e1b2),
    ];
    for (v, bits) in given {
        assert_eq!(crate::glint::js_hypot_of(v).to_bits(), bits, "{v:?}");
        assert_ne!((v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().to_bits(), bits, "{v:?}");
    }
    assert_eq!(crate::glint::js_hypot_of([0.0, -0.0, 0.0]), 0.0);
    assert!(crate::glint::js_hypot_of([1.0, f64::NAN, 2.0]).is_nan());
    assert_eq!(crate::glint::js_hypot_of([f64::NAN, f64::NEG_INFINITY, 2.0]), f64::INFINITY);
}

#[test]
fn her_top_is_plained_as_the_web_reads_it_and_what_is_plained_is_given_back() {
    // Her top as `what_her_neck_hides_of_her_top_is_plained_…`'s, and at canvas (10, 150) a faint stroke (grey 64 at
    // alpha 129): the web reads her top from a canvas (`readBindingPixels`), which gives the stroke back grey 63, and
    // plains that (`plainHiddenCollars`), the stroke as read kept in what it gives back.
    let skin = |_: f32, _: f32| SKIN;
    let scribbled = |x: f32, y: f32| if (40.0..60.0).contains(&x) && y < 100.0 { [250, 100, 150, 255] } else if (10.0..11.0).contains(&x) && (150.0..151.0).contains(&y) { [64, 64, 64, 129] } else { CLOTH };
    let (playback, rgba) = painted(&[("topwear", "topwear", [0.0, 40.0, 100.0, 160.0], 64, &scribbled), ("neck", "neck", [40.0, 30.0, 20.0, 70.0], 32, &skin)]);
    let mut pixels = Pixels::new(256, 256, rgba);
    assert_eq!(crate::collar::plain(&playback, &mut pixels), [0]);
    let top = pixels.layer(&playback.layers[0]).unwrap();
    let at = |x: usize, y: usize| top.pixels[(y * top.width + x) * 4..][..4].to_vec();
    assert_eq!(at(10, 110), [63, 63, 63, 129]);
    assert_eq!(at(50, 40), CLOTH.to_vec());
    // Where the neck hides none of her garments nothing is plained.
    let (playback, rgba) = painted(&[("topwear", "topwear", [0.0, 140.0, 100.0, 60.0], 64, &scribbled), ("neck", "neck", [40.0, 30.0, 20.0, 70.0], 32, &skin)]);
    assert_eq!(crate::collar::plain(&playback, &mut Pixels::new(256, 256, rgba)), [0usize; 0]);
}

#[test]
fn a_split_tops_seams_go_to_its_pieces_as_each_reads_once_her_collar_is_plained() {
    // Her shirt, scribbled under her neck and bare from x 70, and over it her cardigan, open but for its left edge: the
    // one top of a split figure. Her bare arm lies on her shoulder; her neck over it all.
    let shirt = |x: f32, y: f32| if (40.0..60.0).contains(&x) && y < 100.0 { [250, 100, 150, 255] } else if x >= 70.0 { SKIN } else { CLOTH };
    let cardigan = |x: f32, _: f32| if x < 20.0 { [90, 40, 30, 255] } else { [0, 0, 0, 0] };
    let arm = |_: f32, _: f32| [228, 190, 170, 255];
    let skin = |_: f32, _: f32| SKIN;
    let layers: [Painted; 4] = [
        ("topwear", "topwear", [0.0, 70.0, 100.0, 130.0], 0, &shirt),
        ("handwear-R", "handwear", [70.0, 80.0, 30.0, 100.0], 100, &arm),
        ("topwear:cardigan", "topwear", [0.0, 70.0, 100.0, 130.0], 150, &cardigan),
        ("neck", "neck", [40.0, 30.0, 20.0, 70.0], 130, &skin),
    ];
    let (manifest, rgba) = painted_package(&layers);
    let mut nine = as_eight(&manifest);
    nine["anime25dPlayback"]["version"] = json!(9);
    nine["anime25dPlayback"]["pieces"] = json!({"version": 1, "pieces": [piece("topwear:shirt", json!({})), piece("topwear:cardigan", json!({}))]});
    nine["anime25dPlayback"]["layers"][0]["piece"] = json!("topwear:shirt");
    nine["anime25dPlayback"]["layers"][2]["piece"] = json!("topwear:cardigan");
    let manifest = serde_json::to_vec(&nine).unwrap();
    let playback = Playback::read(&manifest).unwrap();
    assert_eq!(crate::pieces::split_top(&playback.layers), Some(vec![0, 2]));
    // What each step makes of her top on its own.
    let shoulders = crate::shoulder::find(&playback, &Pixels::new(256, 256, rgba.clone()));
    let body = crate::shoulder::body(&playback, shoulders.as_ref(), &Pixels::new(256, 256, rgba.clone())).expect("her arm lies on her shoulder");
    let mut plained = Pixels::new(256, 256, rgba.clone());
    crate::collar::plain(&playback, &mut plained);
    let plain = plained.layer(&playback.layers[0]).unwrap();
    let at = |a: &Art, x: usize, y: usize| a.pixels[(y * a.width + x) * 4..][..4].to_vec();
    assert_ne!(at(&body, 50, 10), at(&plain, 50, 10), "her collar is plained");
    let seams = crate::shoulder::fill(&playback, shoulders.as_ref(), Some(&body), &plained);
    // The seams fall where only the shirt is drawn, and its share is the shirt as plained, the seams painted in: the web
    // shares them out over each piece as it reads it when it draws them (`shareSurfacePatch`), after the plain.
    assert_eq!(seams.iter().map(|(l, _)| *l).collect::<Vec<_>>(), [0]);
    let share = &seams[0].1;
    assert_eq!(at(share, 50, 10), at(&plain, 50, 10), "the plain stays");
    let changed: Vec<usize> = (0..100 * 130).filter(|&i| share.pixels[i * 4..][..4] != plain.pixels[i * 4..][..4]).collect();
    assert!(!changed.is_empty() && changed.iter().all(|&i| body.pixels[i * 4..][..4] != share.pixels[i * 4..][..4]), "only seams");
    // And so her shirt is drawn.
    let rig = Rig::read(&manifest, &png_of(256, 256, &rgba)).unwrap();
    let mut seamed = share.pixels.clone();
    premultiply(&mut seamed);
    assert_eq!(crate::split::crop(&rig.playback.layers[0], 256, 256, &rig.atlas.levels[0]).unwrap().pixels, seamed);
}

#[test]
fn her_front_collar_meets_her_neck_down_its_opening_and_her_neck_shows_through_it() {
    // A front collar open over her neck down its upper half, closed below.
    let collar = |x: f32, y: f32| if (40.0..60.0).contains(&x) && y < 90.0 { [0, 0, 0, 0] } else { CLOTH };
    let skin = |_: f32, _: f32| SKIN;
    // And a choker on her neck, above the collar, and a pendant cut out of her neck's drawing.
    let band = |_: f32, _: f32| [40, 40, 40, 255];
    let (mut playback, rgba) = painted(&[
        ("neck", "neck", [35.0, 20.0, 30.0, 70.0], 0, &skin),
        ("collar-front", "collar-front", [0.0, 60.0, 100.0, 60.0], 40, &collar),
        ("choker", "neckwear", [45.0, 30.0, 10.0, 10.0], 150, &band),
        ("part:0:pendant", "objects", [48.0, 40.0, 4.0, 12.0], 170, &band),
    ]);
    playback.layers[3].cut = Some(crate::package::Cut { from: "neck".into(), anchor: [50.0, 40.0] });
    playback.part_profile = Some(serde_json::from_value(json!({"parts": [{"name": "pendant", "layer": "neck", "separate": true,
        "box": [48, 40, 52, 52], "anchor": [50, 40], "motion": "dangle", "stiffness": 0.3, "weight": 0.4}]})).unwrap());
    let art = crate::split::crop(&playback.layers[1], 256, 256, &rgba).unwrap();
    let contact = crate::collar::contact(&playback.layers[1], &art, 50.0).expect("an opening");
    // Six rows down the opening, each where the collar stops and starts again; it closes below.
    assert_eq!(contact.pairs.len(), 6);
    assert_eq!(&contact.handles[..4], &[[0.0, 60.5], [40.0, 60.5], [60.0, 60.5], [100.0, 60.5]]);
    assert_eq!(contact.closure, Some([50.5, 90.5]));
    // Her neck shows whole above it, then through the opening a pixel either side of its edges,
    // to where it closes.
    let clip = crate::collar::clip(&contact, &playback.layers[0], &playback.layers[1]).unwrap();
    assert_eq!(&clip[..4], &[[35.0, 20.0], [65.0, 20.0], [35.0, 53.5], [65.0, 53.5]]);
    assert_eq!(clip[4], [39.0, 60.5]);
    assert_eq!(&clip[clip.len() - 2..], &[[49.5, 90.5], [51.5, 90.5]]);
    playback.collar_contacts = vec![(1, contact)];
    playback.attachments = vec![(2, crate::attach::Held::Rigid(crate::attach::Hold { host: 0, anchor: [50.0, 35.0], coiffure: false, patch: None }))];
    let mesh = Mesh::build(&playback).unwrap();
    let drawn = mesh.clip.clone().unwrap();
    assert_eq!((drawn.layer, drawn.vertices.len(), drawn.indices.len()), (0, 18, 48));
    // The collar is cut along the opening's edges.
    let range = mesh.ranges[1].clone().unwrap();
    assert!(mesh.rest[range.clone()].iter().any(|p| p[0] == 40.0) && mesh.rest[range].iter().any(|p| p[1] == 60.5));
    // As she turns, nods and rolls her head, leans and turns her torso, a bust or standing, her neck's own grid stays
    // as it rests: drawn through the opening, it has no mesh of its own to move (`renderKind === 'neck' &&
    // collarClip`). The opening goes instead.
    for standing in [false, true] {
        let mut playback = playback.clone();
        if standing {
            stand(&mut playback, 50.0, 110.0);
        }
        let mesh = Mesh::build(&playback).unwrap();
        let mut stage = Stage::new(&playback, &mesh, None);
        assert_eq!(stage.standing(), standing);
        let mut d = Driver::default();
        (d[Key::angleX], d[Key::angleY], d[Key::angleZ], d[Key::bodyPitch], d[Key::torsoTurn], d[Key::bodyYaw]) = (1.0, 0.5, 0.5, 0.5, 0.5, 1.0);
        for i in 0..60 {
            stage.step(&playback, &mesh, &StageFrame::new(i as f64 / 60.0, if i == 0 { 0.0 } else { 1.0 / 60.0 }, &d));
        }
        let at = stage.positions();
        let opening = mesh.clip.clone().unwrap();
        let neck = mesh.ranges[opening.layer].clone().unwrap();
        assert_eq!(&at[neck.clone()], &mesh.rest[neck.clone()], "standing {standing}");
        // The opening goes instead, its top carried well to her right by her head.
        let moved = opening.vertices.clone().map(|i| (at[i][0] - mesh.rest[i][0]).hypot(at[i][1] - mesh.rest[i][1])).fold(0.0f32, f32::max);
        assert!(moved > 0.5, "standing {standing}: {moved}");
        let top = opening.vertices.start;
        assert_eq!(mesh.rest[top], [35.0, 20.0]);
        assert!(at[top][0] > 38.0, "standing {standing}: {:?}", at[top]);
        // Her choker rides the opening, as drawn (`attachmentHosts`), not her neck's grid left as it rests.
        let choker = mesh.ranges[2].clone().unwrap();
        let shift = choker.map(|i| at[i][0] - mesh.rest[i][0]).fold(f32::INFINITY, f32::min);
        assert!(shift > 2.0, "standing {standing}: {shift}");
        // And the pendant hangs from the opening, where it was cut moving with it.
        let pendant = mesh.ranges[3].clone().unwrap();
        let cut: Vec<_> = pendant.filter(|&i| mesh.rest[i][1] == 40.0).collect();
        assert!(!cut.is_empty());
        let shift = cut.iter().map(|&i| at[i][0] - mesh.rest[i][0]).fold(f32::INFINITY, f32::min);
        assert!(shift > 2.0, "standing {standing}: {shift}");
        // Touched, her neck is where it is drawn, in the opening (`touchLayersFor`): there beside where its grid
        // rests, as her head has carried it to her right, and no longer at its left edge, where nothing is drawn.
        let atlas = Atlas { width: 256, height: 256, levels: vec![rgba.clone()] };
        let edge = at[top + 3];
        assert_eq!(mesh.rest[top + 3], [65.0, 53.5]);
        let beside = [edge[0] - 1.0, edge[1] - 1.0];
        assert!(beside[0] > 65.5, "standing {standing}: {beside:?}");
        assert_eq!(stage.region_at(&playback, &mesh, &atlas, beside), Some(crate::hit::Region::Body), "standing {standing}");
        assert_eq!(stage.region_at(&playback, &mesh, &atlas, [36.0, 30.0]), None, "standing {standing}");
        // Down where the collar closes, the opening goes with the collar round it, a bust or standing: on her bones
        // as her neck would be (`carryCollarClipOnFigure`), and turned at her neck's depth (`figureFrontDepth`).
        let collar = mesh.ranges[1].clone().unwrap();
        let moved = |i: usize| [at[i][0] - mesh.rest[i][0], at[i][1] - mesh.rest[i][1]];
        assert!(opening.vertices.clone().any(|i| mesh.rest[i][1] > 85.0));
        for i in opening.vertices.clone().filter(|&i| mesh.rest[i][1] > 85.0) {
            let near = collar.clone().min_by(|&a, &b| {
                let d = |j: usize| (mesh.rest[j][0] - mesh.rest[i][0]).hypot(mesh.rest[j][1] - mesh.rest[i][1]);
                d(a).total_cmp(&d(b))
            }).unwrap();
            let (o, c) = (moved(i), moved(near));
            assert!((o[0] - c[0]).hypot(o[1] - c[1]) < 0.25, "standing {standing}: {:?} {o:?}, collar {:?} {c:?}", mesh.rest[i], mesh.rest[near]);
        }
    }
    // On her bones the opening goes exactly as her neck's own grid would, with her neck's binding
    // (`carryCollarClipOnFigure`): swaying and leaning, where the two rest on the same point, up under her chin, they
    // are carried alike.
    let mut standing = playback.clone();
    stand(&mut standing, 50.0, 110.0);
    let mesh = Mesh::build(&standing).unwrap();
    let mut body = crate::figure::Body::new(&standing, &mesh.ranges, &mesh.rest, None).unwrap();
    for _ in 0..30 {
        body.ask_and_step(0.5, 1.0 / 60.0, |_, _| None, |p| p, crate::figure::Lean { pitch: 0.6, recruited: 1.0, ..Default::default() }, true);
    }
    let turning = crate::figure::Turning { torso: None, yaw: 0.0, neck_bottom: 80.0, chest_y: 110.0 };
    let (mut grid, mut drawn) = (mesh.rest.clone(), mesh.rest.clone());
    body.carry(&mesh.ranges, &mesh.rest, &mut grid, &turning);
    let clip = mesh.clip.clone().unwrap();
    body.carry_clip(&clip, &mesh.rest, &mut drawn);
    let neck = mesh.ranges[clip.layer].clone().unwrap();
    assert_eq!([mesh.rest[clip.vertices.start], mesh.rest[clip.vertices.start + 1]], [[35.0, 20.0], [65.0, 20.0]]);
    for top in [clip.vertices.start, clip.vertices.start + 1] {
        let twin = neck.clone().find(|&i| mesh.rest[i] == mesh.rest[top]).unwrap();
        assert_eq!(drawn[top], grid[twin], "{:?}", mesh.rest[top]);
        let moved = (drawn[top][0] - mesh.rest[top][0]).hypot(drawn[top][1] - mesh.rest[top][1]);
        assert!(moved > 0.5, "{:?}: {moved}", mesh.rest[top]);
    }
}

#[test]
fn her_bare_arm_on_her_shoulder_is_cut_into_her_tops_triangles_and_goes_where_it_goes() {
    // Her top, bare skin to x 80; her bare arm lying on it from x 70, wholly within its box.
    let shoulder = |x: f32, _: f32| if x < 80.0 { SKIN } else { CLOTH };
    let arm = |_: f32, _: f32| [228, 190, 170, 255];
    let (mut playback, rgba) = painted(&[("topwear", "topwear", [0.0, 70.0, 100.0, 130.0], 0, &shoulder), ("handwear-R", "handwear", [70.0, 80.0, 30.0, 100.0], 100, &arm)]);
    playback.shoulders = crate::shoulder::find(&playback, &Pixels::new(256, 256, rgba.clone()));
    assert_eq!(playback.shoulders.as_ref().map(|s| (s.torso, s.arms.len())), Some((0, 1)), "her arm's skin lies on her shoulder's");
    let mesh = Mesh::build(&playback).unwrap();
    let range = mesh.ranges[1].clone().unwrap();
    assert_eq!(mesh.grids[1], [0, 0]);
    assert!(mesh.spans[1].len() >= 3 * 8 && mesh.spans[1].len().is_multiple_of(3), "{:?}", mesh.spans[1]);
    // Every point within her arm's box, sampling her arm's drawing there.
    for (p, v) in mesh.rest[range.clone()].iter().zip(&mesh.vertices[range.clone()]) {
        assert!((70.0..=100.0).contains(&p[0]) && (80.0..=180.0).contains(&p[1]), "{p:?}");
        assert!((v.uv[0] * 256.0 - (100.0 + p[0] - 70.0)).abs() < 1e-3 && (v.uv[1] * 256.0 - (p[1] - 80.0)).abs() < 1e-3, "{p:?} {:?}", v.uv);
    }

    // Her top carried 6 to the right; her arm left where it was drawn.
    let contacts = crate::contact::Contact::bind_all(&playback, &mesh);
    assert_eq!(contacts.len(), 1);
    let mut positions = mesh.rest.clone();
    for p in &mut positions[mesh.ranges[0].clone().unwrap()] {
        p[0] += 6.0;
    }
    contacts[0].apply(&mesh, &mut positions);
    let moved = |at: [f32; 2]| {
        let i = range.clone().min_by(|&a, &b| {
            let d = |i: usize| (mesh.rest[i][0] - at[0]).hypot(mesh.rest[i][1] - at[1]);
            d(a).total_cmp(&d(b))
        });
        let i = i.unwrap();
        positions[i][0] - mesh.rest[i][0]
    };
    // Where it touches, it goes with her top; far down her arm, it stays.
    assert!((moved([71.0, 82.0]) - 6.0).abs() < 0.01, "{}", moved([71.0, 82.0]));
    assert!(moved([100.0, 180.0]).abs() < 0.5, "{}", moved([100.0, 180.0]));

    // An arm reaching out past her top keeps its own grid.
    let (mut playback, rgba) = painted(&[("topwear", "topwear", [0.0, 70.0, 100.0, 130.0], 0, &shoulder), ("handwear-R", "handwear", [75.0, 80.0, 30.0, 100.0], 100, &arm)]);
    playback.shoulders = crate::shoulder::find(&playback, &Pixels::new(256, 256, rgba.clone()));
    assert_eq!(playback.shoulders.as_ref().map(|s| s.arms.len()), Some(1));
    assert_ne!(Mesh::build(&playback).unwrap().grids[1], [0, 0]);
}


#[test]
fn her_earrings_drawn_in_one_layer_hang_one_each_side_and_a_repeated_layer_is_left_out() {
    // Two earrings either side of her face (its middle at x 50), drawn in one layer, and that
    // layer again.
    let rings = |x: f32, _: f32| if !(20.0..80.0).contains(&x) { [200, 170, 60, 255] } else { [0, 0, 0, 0] };
    let (mut playback, rgba) = painted(&[("earwear", "earwear", [0.0, 30.0, 100.0, 20.0], 0, &rings), ("again", "earwear", [0.0, 30.0, 100.0, 20.0], 100, &rings)]);
    for layer in &mut playback.layers {
        layer.group = Some("head".into());
    }
    // A charm cut out of the right one, drawn after it.
    let mut charm = playback.layers[0].clone();
    (charm.name, charm.x, charm.w, charm.cut) = ("charm".into(), 85.0, 10.0, Some(crate::package::Cut { from: "earwear".into(), anchor: [90.0, 40.0] }));
    charm.id = crate::package::next_id(&playback.layers);
    playback.layers.insert(1, charm);
    // Cut out of its host, the earrings' layer reads with a hole where the charm was (and so does the layer again).
    let mut pixels = Pixels::new(256, 256, rgba.clone());
    let mut holed = pixels.layer(&playback.layers[0]).unwrap();
    for y in 0..20 {
        holed.pixels[(y * 100 + 85) * 4..][..40].fill(0);
    }
    pixels.repaint(&playback.layers[0], holed.clone());
    pixels.repaint(&playback.layers[2], holed);
    crate::accessory::sort(&mut playback, &pixels);
    let names: Vec<&str> = playback.layers.iter().map(|l| l.name.as_str()).collect();
    assert_eq!(names, ["earwear-L", "earwear-R", "charm"]);
    // Each half a layer of its own, which reads the atlas as it came (the web's are new layers, none repainted).
    for half in &playback.layers[..2] {
        assert_eq!(pixels.layer(half), crate::split::crop(half, 256, 256, &rgba), "{}", half.name);
    }
    let [left, right] = [&playback.layers[0], &playback.layers[1]];
    assert_eq!((left.side.as_deref(), left.x, left.w, right.side.as_deref(), right.x, right.w), (Some("L"), 0.0, 50.0, Some("R"), 50.0, 50.0));
    assert!((right.atlas.x - 50.0 / 256.0).abs() < 1e-6 && (right.atlas.w - 50.0 / 256.0).abs() < 1e-6, "{:?}", right.atlas);
    // The charm hangs from the earring it lies on.
    assert_eq!(playback.layers[2].cut.as_ref().map(|c| c.from.as_str()), Some("earwear-R"));

    // Drawn with her face turned a little: they part at her face's middle as it was measured, not halfway between its sides.
    let turned = |x: f32, _: f32| if !(60.0..80.0).contains(&x) { [200, 170, 60, 255] } else { [0, 0, 0, 0] };
    let (mut playback, rgba) = painted(&[("earwear", "earwear", [0.0, 30.0, 100.0, 20.0], 0, &turned)]);
    playback.layers[0].group = Some("head".into());
    let face = playback.anchors.face;
    assert_eq!((face.x0 + face.x1) / 2.0, 50.0);
    playback.anchors.face.cx = Some(70.0);
    crate::accessory::sort(&mut playback, &Pixels::new(256, 256, rgba));
    assert_eq!(playback.layers.iter().map(|l| l.name.as_str()).collect::<Vec<_>>(), ["earwear-L", "earwear-R"]);

    // A band across her head stays whole.
    let band = |_: f32, _: f32| [200, 170, 60, 255];
    let (mut playback, rgba) = painted(&[("headwear", "headwear", [0.0, 0.0, 100.0, 20.0], 0, &band)]);
    playback.layers[0].group = Some("head".into());
    crate::accessory::sort(&mut playback, &Pixels::new(256, 256, rgba.clone()));
    assert_eq!(playback.layers.len(), 1);
}

#[test]
fn a_necklace_drawn_into_her_headwear_too_is_taken_out_of_it() {
    // Her necklace from y 40 (her neck's top 35), its beads shaded across; her headwear has her
    // hat above her neck and the necklace drawn again below.
    let bead = |x: f32| [40 + (x as u8 % 10) * 15, 30 + (x as u8 % 10) * 12, 50 + (x as u8 % 10) * 10, 255];
    let necklace = move |x: f32, _: f32| bead(x);
    let headwear = move |x: f32, y: f32| match (x, y) {
        (x, y) if y < 10.0 && (10.0..30.0).contains(&x) => [90, 60, 40, 255],
        (x, y) if (45.0..55.0).contains(&y) && (20.0..40.0).contains(&x) => bead(x),
        _ => [0, 0, 0, 0],
    };
    let (mut playback, rgba) = painted(&[("headwear", "headwear", [0.0, 0.0, 60.0, 60.0], 0, &headwear), ("neckwear", "neckwear", [10.0, 40.0, 40.0, 20.0], 64, &necklace)]);
    playback.anchors.neck_top = Some(35.0);
    let mut pixels = Pixels::new(256, 256, rgba);
    crate::accessory::clear_necklaces(&playback, &mut pixels);
    // Her headwear reads itself without it from now on, as it is drawn.
    let hat = pixels.layer(&playback.layers[0]).unwrap();
    assert_eq!((hat.pixels[(50 * 60 + 25) * 4 + 3], hat.pixels[(5 * 60 + 15) * 4 + 3]), (0, 255));
    let rgba = pixels.into_drawn();
    let alpha = |x: usize, y: usize| rgba[(y * 256 + x) * 4 + 3];
    assert_eq!(alpha(25, 50), 0, "the necklace in her headwear is gone");
    assert_eq!(alpha(15, 5), 255, "her hat stays");
    assert_eq!(alpha(64 + 15, 10), 255, "the necklace itself stays");
}


#[test]
fn her_sleeve_cut_off_by_the_canvas_with_her_top_is_cut_where_her_top_is() {
    // Her top and her sleeve both run off the canvas's bottom at y 200.
    let cloth = |_: f32, _: f32| CLOTH;
    let sleeve = |_: f32, _: f32| [200, 200, 220, 255];
    let (mut playback, rgba) = painted(&[("topwear", "topwear", [0.0, 100.0, 100.0, 100.0], 0, &cloth), ("handwear-R", "handwear", [70.0, 120.0, 30.0, 80.0], 100, &sleeve)]);
    playback.shoulders = crate::shoulder::find(&playback, &Pixels::new(256, 256, rgba.clone()));
    playback.crops = crate::package::crops(&playback, &Pixels::new(256, 256, rgba.clone()));
    assert_eq!(playback.crops, vec![1]);
    let mesh = Mesh::build(&playback).unwrap();
    let crops = crate::contact::Crop::bind_all(&playback, &mesh, false);
    assert_eq!(crops.len(), 1);
    // Her top's bottom carried down 5.
    let mut positions = mesh.rest.clone();
    for i in mesh.ranges[0].clone().unwrap() {
        if mesh.rest[i][1] > 199.5 {
            positions[i][1] += 5.0;
        }
    }
    crops[0].apply(&mesh, &mut positions);
    for i in mesh.ranges[1].clone().unwrap() {
        let moved = positions[i][1] - mesh.rest[i][1];
        match mesh.rest[i][1] {
            y if y > 199.5 => assert!((moved - 5.0).abs() < 1e-3, "its cut goes with her top's: {moved}"),
            y if y < 200.0 - 32.0 => assert_eq!(moved, 0.0, "above the band it stays"),
            _ => assert!((0.0..5.0).contains(&moved)),
        }
    }

    // Not where her top ends above the canvas's bottom.
    let (mut playback, rgba) = painted(&[("topwear", "topwear", [0.0, 100.0, 100.0, 90.0], 0, &cloth), ("handwear-R", "handwear", [70.0, 120.0, 30.0, 80.0], 100, &sleeve)]);
    playback.shoulders = crate::shoulder::find(&playback, &Pixels::new(256, 256, rgba.clone()));
    assert!(crate::package::crops(&playback, &Pixels::new(256, 256, rgba.clone())).is_empty());
}

#[test]
fn she_does_not_blink_while_a_sticker_face_has_her_eyes_and_not_for_a_moment_after() {
    let mut idle = Idle::new(7);
    let frames = |from: usize, to: usize| (from..to).map(|i| i as f64 / 60.0);
    let mut eyes = |t: f64, suppressed: bool| {
        let mut d = Driver::default();
        idle.step(&mut d, t, 1.0 / 60.0, true, suppressed);
        d[driver::Key::eyeOpenL].min(d[driver::Key::eyeOpenR])
    };
    // Her eyes held for ten seconds: no blink at all.
    assert!(frames(0, 600).all(|t| eyes(t, true) == 1.0));
    // Let go, she holds them open 1.8 seconds more, then blinks on her clock.
    assert!(frames(600, 600 + 107).all(|t| eyes(t, false) == 1.0));
    let first = frames(707, 1200).find(|&t| eyes(t, false) < 1.0).expect("a blink");
    assert!(first < 11.85, "{first}");
}

#[test]
fn her_irises_rebound_as_the_typescript_player_has_them() {
    // irisRebound.ts on the TypeScript runtime (fixtures/figure-oracle.json): [dt, open, wide, gazeX, gazeY,
    // suppressed, x, y, swell, highlightX, highlightY, highlightScale] a frame.
    let oracle = crate::tests_support::figure_oracle();
    let mut r = crate::rebound::IrisRebound::new();
    let mut worst = 0.0f64;
    for frame in oracle["irisRebound"].as_array().unwrap() {
        let f: Vec<f64> = frame.as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect();
        r.step(f[0], f[1] as f32, f[2] as f32, [f[3] as f32, f[4] as f32], f[5] == 1.0);
        for (got, want) in r.frame().iter().zip(&f[6..]) {
            worst = worst.max((*got as f64 - want).abs());
            assert!((*got as f64 - want).abs() < 1e-6, "{frame}: {:?}", r.frame());
        }
    }
    eprintln!("iris rebound: worst {worst}");
}

#[test]
fn drawn_eyes_take_hers_and_its_iris_is_meshed_as_the_typescript_player_has_them() {
    // mouthRuntime.ts's opacity for each eye fade, and layerGrid.ts's iris grid (fixtures/figure-oracle.json).
    let oracle = crate::tests_support::figure_oracle();
    let fades = oracle["eyeOpacity"]["fades"].as_array().unwrap();
    let layers = fades
        .iter()
        .enumerate()
        .map(|(i, f)| crate::tests_support::layer_json(&json!({"name": format!("layer-{i}"), "role": "facedetail", "side": f[1], "fade": f[0], "x": 0, "y": 0, "w": 10, "h": 10})))
        .collect();
    let playback = Playback::read(&crate::tests_support::manifest_of(layers)).unwrap();
    for case in oracle["eyeOpacity"]["cases"].as_array().unwrap() {
        let d = crate::tests_support::driver_from_ts(&case["driver"]);
        let got = crate::stage::layers(&playback, &d, &[0.0; 5], 1.0);
        for ((g, want), fade) in got.iter().zip(case["opacity"].as_array().unwrap()).zip(fades) {
            assert!((g[0] as f64 - want.as_f64().unwrap()).abs() < 1e-6, "{fade} under {}: {} want {want}", case["driver"], g[0]);
        }
    }
    for case in oracle["irisGrid"].as_array().unwrap() {
        let c: Vec<f64> = case.as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect();
        let side = if c[2] == 1.0 { json!("L") } else { json!(null) };
        let layer = crate::tests_support::layer_json(&json!({"name": "irides-L", "role": "irides", "side": side, "fade": "eyeOpen", "x": 110, "y": 100, "w": c[0], "h": c[1]}));
        let playback = Playback::read(&crate::tests_support::manifest_of(vec![layer])).unwrap();
        let mesh = Mesh::build(&playback).unwrap();
        if c[2] == 1.0 {
            assert_eq!(mesh.rest.len(), (c[3] as usize + 1) * (c[4] as usize + 1), "{case}");
        } else {
            // An iris with no eye is never drawn (renderer.ts `drawLayer` returns before it), so here it is given no
            // vertices at all rather than the grid the TypeScript player builds and leaves unused.
            assert_eq!(mesh.rest.len(), 0, "{case}");
        }
    }
}

#[test]
fn her_brows_show_through_her_hair_as_the_typescript_player_has_them() {
    // faceFrames.ts's browOverHair, eased by browOverHairShown (fixtures/figure-oracle.json): [time, browLift,
    // browTilt, browTiltL, browTiltR, target, shown] a frame.
    let oracle = crate::tests_support::figure_oracle();
    let playback = sample();
    let mesh = Mesh::build(&playback).unwrap();
    let mut stage = Stage::new(&playback, &mesh, None);
    for frame in oracle["browOverHair"].as_array().unwrap() {
        let f: Vec<f64> = frame.as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect();
        let d = crate::tests_support::driver_from_ts(&json!({"browLift": f[1], "browTilt": f[2], "browTiltL": f[3], "browTiltR": f[4]}));
        let target = crate::stage::brow_over_hair(&d);
        assert!((target - f[5]).abs() < 1e-6, "{frame}: {target}");
        let shown = stage.brows_over_hair(f[5], f[0]);
        assert!((shown - f[6]).abs() < 1e-9, "{frame}: {shown}");
    }
    // And the stage hands it on: a second of brows raised, then two at rest.
    let mut stage = Stage::new(&playback, &mesh, None);
    let mut d = Driver::default();
    d[Key::brow] = 0.8;
    let mut shown = Vec::new();
    for i in 1..=180 {
        if i == 61 {
            d[Key::brow] = 0.0;
        }
        shown.push(stage.step(&playback, &mesh, &StageFrame::new(i as f64 / 60.0, 1.0 / 60.0, &d)).brows_over_hair);
    }
    assert!((shown[59] - 0.45).abs() < 1e-3, "raised: {}", shown[59]);
    assert!(shown[60] > 0.4 && shown[179] < 0.05, "{} {}", shown[60], shown[179]);
}

#[test]
fn her_blinks_keep_the_typescript_clock() {
    // driverComposition.ts's stepAnime25DBlink and blinkInterval on the TypeScript runtime (fixtures/figure-oracle.json).
    let oracle: serde_json::Value = serde_json::from_str(include_str!("../../fixtures/figure-oracle.json")).unwrap();
    let n = |v: &serde_json::Value| v.as_f64().unwrap_or(f64::NAN);
    for case in oracle["blinkInterval"].as_array().unwrap() {
        let c = case.as_array().unwrap();
        let mut d = Driver::default();
        (d[driver::Key::eyeOpenL], d[driver::Key::eyeOpenR], d[driver::Key::eyeWide]) = (n(&c[1]), n(&c[2]), n(&c[3]));
        let got = crate::blink::blink_interval(n(&c[0]), &d);
        assert!((got - n(&c[4])).abs() < 1e-6, "{case}: {got}");
    }
    let draws: Vec<f64> = oracle["blink"]["draws"].as_array().unwrap().iter().map(n).collect();
    let mut k = 0;
    let mut random = || {
        k += 1;
        draws[(k - 1) % draws.len()]
    };
    let mut idle = Idle::new(1);
    for frame in oracle["blink"]["frames"].as_array().unwrap() {
        let f: Vec<f64> = frame.as_array().unwrap().iter().map(n).collect();
        let mut d = Driver::default();
        (d[driver::Key::eyeOpenL], d[driver::Key::eyeOpenR], d[driver::Key::eyeWide]) = (f[2], f[2] * 0.95, f[3]);
        idle.step_drawing(&mut d, f[0], f[1], f[4] == 1.0, f[5] == 1.0, &mut random);
        assert!((d[driver::Key::eyeOpenL] - f[6]).abs() < 1e-6 && (d[driver::Key::eyeOpenR] - f[7]).abs() < 1e-6, "{frame}: {} {}", d[driver::Key::eyeOpenL], d[driver::Key::eyeOpenR]);
        assert!((idle.next_blink() - f[9]).abs() < 1e-6 && idle.blinking() == (f[8] >= 0.0), "{frame}");
    }
}

/// The same package written as version 8 (myriad-figure-player `docs/format.md`): its identity in
/// `credits`, the axes of its pose corrections renamed.
pub(crate) fn as_eight(manifest: &[u8]) -> serde_json::Value {
    let mut m: serde_json::Value = serde_json::from_slice(manifest).unwrap();
    let p = m["anime25dPlayback"].as_object_mut().unwrap();
    for gone in ["engine", "engineUrl", "license", "copyright"] {
        p.remove(gone);
    }
    p.insert("kind".into(), json!("myriad-figure"));
    p.insert("version".into(), json!(8));
    p.insert("credits".into(), json!([{"name": "Anime2.5DRig", "url": "https://github.com/852wa/Anime2.5DRig", "license": "MIT", "copyright": "Copyright (c) 2026 hakoniwa"}]));
    if let Some(corrections) = p.get_mut("shellProfile").and_then(|s| s.get_mut("poseCorrections")).and_then(|c| c.as_array_mut()) {
        for c in corrections {
            let at = c["at"].as_object().unwrap().clone();
            let renamed: serde_json::Map<String, serde_json::Value> = at
                .into_iter()
                .map(|(k, v)| {
                    let eight = [("angleX", "headYaw"), ("angleY", "headPitch"), ("eyeCloseL", "lidCloseL"), ("eyeCloseR", "lidCloseR"), ("mouthOpen", "jaw")]
                        .iter()
                        .find(|(seven, _)| *seven == k)
                        .map_or(k.clone(), |(_, e)| e.to_string());
                    (eight, v)
                })
                .collect();
            c["at"] = serde_json::Value::Object(renamed);
        }
    }
    m
}

#[test]
fn a_package_of_version_8_is_read_as_the_same_one_of_7() {
    let shell = {
        let mut s = shell();
        s["poseCorrections"] = json!([{"surface": "head", "at": {"angleX": 0.8, "angleY": 0.3, "mouthOpen": 0.5},
                                       "patches": [{"x": 0.18, "y": 0.17, "radiusX": 0.5, "radiusY": 0.5, "dx": 0.1, "dy": 0}]}]);
        s
    };
    let seven = manifest_with(vec![layer("face", "face", None, None, [0.0, 0.0, 300.0, 400.0])], json!({"shellProfile": shell}));
    let eight = as_eight(&seven);
    let read = |m: &serde_json::Value| Playback::read(&serde_json::to_vec(m).unwrap());
    let (a, b) = (Playback::read(&seven).unwrap(), read(&eight).unwrap());
    // Everything she is drawn and moved by is the same, the corner of her correction too.
    assert_eq!(a.layers, b.layers);
    assert_eq!(a.anchors, b.anchors);
    assert_eq!(a.shell_profile, b.shell_profile);
    // `8.0` is version 8; `"8"`, 8.5 and a version not read are no package.
    let mut whole = eight.clone();
    whole["anime25dPlayback"]["version"] = json!(8.0);
    assert!(read(&whole).is_ok());
    // Version 9 has 8's identity and axes, and pieces: the same one again, but for the piece it names.
    let mut nine = eight.clone();
    nine["anime25dPlayback"]["version"] = json!(9);
    nine["anime25dPlayback"]["pieces"] = json!({"version": 1, "pieces": [{"id": "skin", "label": "皮肤", "kind": "body", "source": "ai-vision"}]});
    nine["anime25dPlayback"]["layers"][0]["piece"] = json!("skin");
    let mut c = read(&nine).unwrap();
    assert_eq!(c.layers[0].piece.as_deref(), Some("skin"));
    c.layers[0].piece = None;
    assert_eq!((&a.layers, &a.anchors, &a.shell_profile), (&c.layers, &c.anchors, &c.shell_profile));
    // Version 8 carries no pieces: such fields are not read.
    let mut carried = eight.clone();
    carried["anime25dPlayback"]["layers"][0]["piece"] = json!("skin");
    assert_eq!(read(&carried).unwrap().layers[0].piece, None);
    for version in [json!("8"), json!(8.5), json!(11), json!(null)] {
        let mut wrong = eight.clone();
        wrong["anime25dPlayback"]["version"] = version.clone();
        assert!(read(&wrong).is_err(), "{version}");
    }
    // Version 8 is credited: no credits, none, more than sixteen or a blank name is no package.
    for credits in [json!(null), json!([]), json!(vec![json!({"name": "A"}); 17]), json!([{"name": " \u{feff}"}]), json!([{"name": "A", "url": null}])] {
        let mut wrong = eight.clone();
        if credits.is_null() {
            wrong["anime25dPlayback"].as_object_mut().unwrap().remove("credits");
        } else {
            wrong["anime25dPlayback"]["credits"] = credits.clone();
        }
        assert!(read(&wrong).is_err(), "{credits}");
    }
    // Credits of any works, not the reference project's alone.
    let mut others = eight.clone();
    others["anime25dPlayback"]["credits"] = json!([{"name": "Someone's rig"}, {"name": "Anime2.5DRig", "license": "MIT"}]);
    assert!(read(&others).is_ok());
    // An axis of 7 in a package of 8 is not one of its axes.
    let mut mixed = eight.clone();
    mixed["anime25dPlayback"]["shellProfile"]["poseCorrections"][0]["at"] = json!({"angleX": 0.8, "headPitch": 0.3});
    assert!(read(&mixed).is_err());
    // Version 7 keeps its own identity: the kind of 8 with version 7 is no package.
    let mut crossed = eight;
    crossed["anime25dPlayback"]["version"] = json!(7);
    assert!(read(&crossed).is_err());
}

#[test]
fn a_keyed_brooch_gives_back_its_vertices_as_its_keys_have_them_with_its_carry() {
    let cloth = |_: f32, _: f32| CLOTH;
    let gold = |x: f32, _: f32| [210, 170, 60 + (x as u8 % 5) * 10, 255];
    let (mut playback, rgba) = painted(&[("topwear", "topwear", [0.0, 70.0, 100.0, 130.0], 0, &cloth), ("brooch", "neckwear", [40.0, 120.0, 10.0, 10.0], 100, &gold)]);
    playback.attachments = crate::attach::bind_all(&playback, &Pixels::new(256, 256, rgba.clone()), &Default::default());
    let lattice = |v: f64| json!({"box": [30.0, 110.0, 60.0, 140.0], "grid": 2, "back": [v, 0.0, v, 0.0, v, 0.0, v, 0.0]});
    let key = json!({"plus": lattice(4.0), "minus": lattice(-4.0)});
    playback.turn_keyforms = Some(serde_json::from_value(json!({ "neckwear": key })).unwrap());
    let mesh = Mesh::build(&playback).unwrap();
    let held = crate::attach::Attachment::bind_all(&playback, &mesh, |_| None);
    // Her top turned 10° about the brooch's pin and carried 4 down; her head turned, which its keys take.
    let (s, c) = 10f32.to_radians().sin_cos();
    let mut positions = mesh.rest.clone();
    for p in &mut positions[mesh.ranges[0].clone().unwrap()] {
        let (x, y) = (p[0] - 45.0, p[1] - 125.0);
        *p = [45.0 + x * c - y * s, 129.0 + x * s + y * c];
    }
    let mut turn = crate::turn::HeadTurn::new(None, true);
    turn.amount = 0.6;
    // Nothing hanging from it to bend them, it gives none, its keys turning it all the same.
    assert!(held[0].turned());
    let mut unasked = positions.clone();
    assert!(held[0].apply(&mesh, &mesh.rest, &mut unasked, &turn, true, None).unwrap().keyed.is_none());
    let held = crate::attach::Attachment::bind_all(&playback, &mesh, |_| Some(crate::earwear::Hangs::Below));
    let carried = held[0].apply(&mesh, &mesh.rest, &mut positions, &turn, true, None).unwrap();
    let brooch = mesh.ranges[1].clone().unwrap();
    assert_eq!(unasked[brooch.clone()], positions[brooch.clone()], "placed the same, asked or not");
    // What its keys did to it, before its carry (`deformAttachmentTurn`'s `keyed`): its carry puts that where it was put.
    let keyed = carried.keyed.as_ref().expect("its keys' vertices");
    assert_eq!(keyed.len(), brooch.len());
    assert!(keyed.iter().zip(&mesh.rest[brooch.clone()]).any(|(k, r)| (k[0] - r[0]).abs() > 0.5), "its keys moved it");
    for (v, i) in brooch.clone().enumerate() {
        let q = placed_at(&carried, keyed[v]);
        assert!((q[0] - positions[i][0]).abs() < 1e-3 && (q[1] - positions[i][1]).abs() < 1e-3, "vertex {v}: {q:?} {:?}", positions[i]);
    }
    // Taking no keys, there are none to give.
    turn.amount = 0.0;
    let mut plain = playback.clone();
    plain.turn_keyforms = None;
    let held = crate::attach::Attachment::bind_all(&plain, &mesh, |_| Some(crate::earwear::Hangs::Below));
    assert!(held[0].apply(&mesh, &mesh.rest, &mut positions, &turn, false, None).unwrap().keyed.is_none());
}

/// An ornament 40 square, its middle at (55, 55), on her hair 100 wide (or on `role` instead), held as her rig holds
/// it, with her mesh.
fn ornament_on(role: &'static str, keys: Option<serde_json::Value>) -> (Playback, Mesh) {
    let hair = |_: f32, _: f32| [230, 160, 180, 255];
    let gold = |_: f32, _: f32| [210, 170, 60, 255];
    let (mut playback, rgba) = painted(&[(role, role, [0.0, 0.0, 100.0, 100.0], 0, &hair), ("headwear", "headwear", [35.0, 35.0, 40.0, 40.0], 100, &gold)]);
    for l in &mut playback.layers {
        l.group = Some("head".into());
    }
    playback.attachments = crate::attach::bind_all(&playback, &Pixels::new(256, 256, rgba), &Default::default());
    playback.turn_keyforms = keys.map(|k| serde_json::from_value(k).unwrap());
    let mesh = Mesh::build(&playback).unwrap();
    (playback, mesh)
}

/// How far the ornament's carry turns it, in degrees.
fn carried_turn(carried: &crate::attach::Carried) -> f64 {
    (carried.m[1] as f64).atan2(carried.m[0] as f64).to_degrees()
}

#[test]
fn an_ornament_takes_the_turn_of_her_back_hair_under_it_not_of_the_gap_between_two_of_its_locks() {
    // Her hair turned 20° about its middle, the vertices just right of the ornament's middle (one lock) fallen 12 below.
    let turned = |role: &'static str| {
        let (playback, mesh) = ornament_on(role, None);
        let held = crate::attach::Attachment::bind_all(&playback, &mesh, |_| None);
        let mut positions = mesh.rest.clone();
        let hair = mesh.ranges[0].clone().unwrap();
        let lock = mesh.rest[hair.clone()].iter().map(|p| p[0]).filter(|x| *x > 55.0).fold(f32::INFINITY, f32::min);
        let (s, c) = 20f32.to_radians().sin_cos();
        for p in &mut positions[hair] {
            let (x, y, fallen) = (p[0] - 50.0, p[1] - 50.0, if p[0] == lock { 12.0 } else { 0.0 });
            *p = [50.0 + x * c - y * s, 50.0 + x * s + y * c + fallen];
        }
        carried_turn(&held[0].apply(&mesh, &mesh.rest, &mut positions, &crate::turn::HeadTurn::new(None, true), true, None).unwrap())
    };
    let hair = turned("back-hair");
    assert!((hair - 20.0).abs() < 5.0, "{hair}");
    // A pixel across its middle lies in that gap: any other host's turn is still read there.
    let face = turned("face");
    assert!(face > 40.0, "{face}");
}

#[test]
fn the_key_of_her_hair_under_an_ornament_is_taken_off_as_the_ornament_takes_it() {
    // Her hair's key is all that moves it, and the ornament's own holds it still: carried, it is where it was.
    let lattice = |back: &dyn Fn(f64) -> f64| {
        let back: Vec<f64> = (0..441).flat_map(|i| [0.0, back((i % 21) as f64 * 10.0 - 50.0)]).collect();
        json!({"box": [-50.0, -50.0, 150.0, 150.0], "grid": 21, "back": back})
    };
    let (bend, still) = (lattice(&|x| -(x - 20.0).powi(2) / 200.0), lattice(&|_| 0.0));
    let keys = json!({"back-hair": {"plus": bend, "minus": still}, "headwear": {"plus": still, "minus": still}});
    let (playback, mesh) = ornament_on("back-hair", Some(keys));
    let held = crate::attach::Attachment::bind_all(&playback, &mesh, |_| None);
    let mut positions = mesh.rest.clone();
    let hair = mesh.ranges[0].clone().unwrap();
    let key = crate::keyform::bind_part(playback.turn_keyforms.as_ref().unwrap(), &playback.layers[0], &mesh.rest[hair.clone()]).unwrap();
    for (v, i) in hair.enumerate() {
        let o = crate::keyform::offset(&key, v, 1.0, 0.0);
        positions[i] = [(positions[i][0] as f64 + o[0]) as f32, (positions[i][1] as f64 + o[1]) as f32];
    }
    let mut turn = crate::turn::HeadTurn::new(None, true);
    turn.amount = 1.0;
    let carried = held[0].apply(&mesh, &mesh.rest, &mut positions, &turn, true, None).unwrap();
    assert!(carried_turn(&carried).abs() > 5.0, "her hair turns under it: {}", carried_turn(&carried));
    for i in mesh.ranges[1].clone().unwrap() {
        let (p, r) = (positions[i], mesh.rest[i]);
        assert!((p[0] - r[0]).hypot(p[1] - r[1]) < 0.5, "{r:?} → {p:?}");
    }
}

#[test]
fn a_brooch_rides_her_top_where_it_is_pinned_turning_with_it_but_never_stretched() {
    let cloth = |_: f32, _: f32| CLOTH;
    let gold = |x: f32, _: f32| [210, 170, 60 + (x as u8 % 5) * 10, 255];
    let (mut playback, rgba) = painted(&[("topwear", "topwear", [0.0, 70.0, 100.0, 130.0], 0, &cloth), ("brooch", "neckwear", [40.0, 120.0, 10.0, 10.0], 100, &gold)]);
    playback.attachments = crate::attach::bind_all(&playback, &Pixels::new(256, 256, rgba.clone()), &Default::default());
    let [(1, crate::attach::Held::Rigid(hold))] = playback.attachments[..] else { panic!("{:?}", playback.attachments) };
    assert_eq!(hold.host, 0);
    assert!((hold.anchor[0] - 45.0).abs() < 0.01 && (hold.anchor[1] - 125.0).abs() < 0.01, "{:?}", hold.anchor);
    let mesh = Mesh::build(&playback).unwrap();
    let held = crate::attach::Attachment::bind_all(&playback, &mesh, |_| None);
    // Her top turned 10° about the brooch's pin, carried 4 down, and stretched half again across.
    let (s, c) = 10f32.to_radians().sin_cos();
    let mut positions = mesh.rest.clone();
    for p in &mut positions[mesh.ranges[0].clone().unwrap()] {
        let (x, y) = ((p[0] - 45.0) * 1.5, p[1] - 125.0);
        *p = [45.0 + x * c - y * s, 129.0 + x * s + y * c];
    }
    let carried = held[0].apply(&mesh, &mesh.rest, &mut positions, &crate::turn::HeadTurn::new(None, false), false, None).unwrap();
    let brooch = mesh.ranges[1].clone().unwrap();
    // The carry it gives back (its `layerTransform`) puts it where it was put, nothing leaning.
    assert_eq!((carried.layer, carried.anchor, carried.lean), (1, hold.anchor, None));
    let m = carried.m.map(f64::from);
    for i in brooch.clone() {
        let r = mesh.rest[i].map(f64::from);
        let q = [m[0] * r[0] + m[3] * r[1] + m[6], m[1] * r[0] + m[4] * r[1] + m[7]];
        assert!((q[0] - positions[i][0] as f64).abs() < 1e-3 && (q[1] - positions[i][1] as f64).abs() < 1e-3, "vertex {i}: {q:?} {:?}", positions[i]);
    }
    assert_eq!((m[2], m[5], m[8]), (0.0, 0.0, 1.0));
    let (a, b) = (brooch.start, brooch.end - 1);
    let span = |p: &[[f32; 2]]| (p[b][0] - p[a][0]).hypot(p[b][1] - p[a][1]);
    assert!((span(&positions) - span(&mesh.rest)).abs() < 1e-3, "never stretched");
    let turned = (positions[b][1] - positions[a][1]).atan2(positions[b][0] - positions[a][0]) - (mesh.rest[b][1] - mesh.rest[a][1]).atan2(mesh.rest[b][0] - mesh.rest[a][0]);
    assert!(turned > 0.05, "it turns with her top: {turned}");
    let middle = |p: &[[f32; 2]]| brooch.clone().fold([0.0, 0.0], |m, i| [m[0] + p[i][0] / brooch.len() as f32, m[1] + p[i][1] / brooch.len() as f32]);
    assert!((middle(&positions)[1] - 129.0).abs() < 0.5, "carried where it is pinned: {:?}", middle(&positions));
}

#[test]
fn a_piece_lifted_as_it_rests_is_carried_lifted_turning_with_what_it_rides() {
    // A gesture arm on its way up is lifted where it rests and then carried (`applyLift` writes its `deformed`, which
    // its `layerTransform` carries): its lift turns with her top. The brooch as above, lifted 20 down.
    let cloth = |_: f32, _: f32| CLOTH;
    let gold = |x: f32, _: f32| [210, 170, 60 + (x as u8 % 5) * 10, 255];
    let (mut playback, rgba) = painted(&[("topwear", "topwear", [0.0, 70.0, 100.0, 130.0], 0, &cloth), ("brooch", "neckwear", [40.0, 120.0, 10.0, 10.0], 100, &gold)]);
    playback.attachments = crate::attach::bind_all(&playback, &Pixels::new(256, 256, rgba.clone()), &Default::default());
    let mesh = Mesh::build(&playback).unwrap();
    let held = crate::attach::Attachment::bind_all(&playback, &mesh, |_| None);
    let (s, c) = 10f32.to_radians().sin_cos();
    let mut turned = mesh.rest.clone();
    for p in &mut turned[mesh.ranges[0].clone().unwrap()] {
        let (x, y) = (p[0] - 45.0, p[1] - 125.0);
        *p = [45.0 + x * c - y * s, 129.0 + x * s + y * c];
    }
    let brooch = mesh.ranges[1].clone().unwrap();
    let mut lifted = mesh.rest.clone();
    for p in &mut lifted[brooch.clone()] {
        p[1] += 20.0;
    }
    let (mut still, mut up) = (turned.clone(), turned);
    let turn = crate::turn::HeadTurn::new(None, false);
    held[0].apply(&mesh, &mesh.rest, &mut still, &turn, false, None);
    held[0].apply(&mesh, &lifted, &mut up, &turn, false, None);
    // The lift, 20 down, turned 10° with her top: (−20 sin, 20 cos), not straight down.
    for i in brooch {
        let moved = [up[i][0] - still[i][0], up[i][1] - still[i][1]];
        assert!((moved[0] + 20.0 * s).abs() < 1e-3 && (moved[1] - 20.0 * c).abs() < 1e-3, "vertex {i}: {moved:?}");
    }
}

#[test]
fn a_piece_that_says_what_it_is_worn_on_rides_that_alone() {
    let skin = |_: f32, _: f32| SKIN;
    let cloth = |_: f32, _: f32| CLOTH;
    let gold = |x: f32, _: f32| [210, 170, 60 + (x as u8 % 5) * 10, 255];
    let (mut playback, rgba) = painted(&[
        ("topwear", "topwear", [0.0, 70.0, 100.0, 130.0], 0, &cloth),
        ("neck", "neck", [40.0, 30.0, 20.0, 70.0], 100, &skin),
        ("necklace", "neckwear", [44.0, 60.0, 12.0, 50.0], 130, &gold),
        ("brooch", "neckwear", [40.0, 120.0, 10.0, 10.0], 140, &gold),
    ]);
    playback.anchors.neck_top = Some(40.0);
    // Worn on her torso, the necklace across her neck's foot rides her top alone, not both; a
    // brooch on her top said to be worn on her neck rides her neck, the nearest of it.
    playback.layers[2].mount = Some("torso".into());
    playback.layers[3].mount = Some("neck".into());
    playback.attachments = crate::attach::bind_all(&playback, &Pixels::new(256, 256, rgba.clone()), &Default::default());
    let [(2, crate::attach::Held::Rigid(necklace)), (3, crate::attach::Held::Rigid(brooch))] = playback.attachments[..] else { panic!("{:?}", playback.attachments) };
    assert_eq!((necklace.host, brooch.host), (0, 1));
    // A value it does not know, or one no layer is, leaves it riding what its role guesses.
    playback.layers[2].mount = Some("sleeve".into());
    playback.layers[3].mount = Some("footwear@l".into());
    playback.attachments = crate::attach::bind_all(&playback, &Pixels::new(256, 256, rgba.clone()), &Default::default());
    let [(2, crate::attach::Held::Bridge { .. }), (3, crate::attach::Held::Rigid(brooch))] = playback.attachments[..] else { panic!("{:?}", playback.attachments) };
    assert_eq!(brooch.host, 0);
}

#[test]
fn a_necklace_from_her_neck_down_her_chest_is_held_at_both_and_bends_between() {
    let skin = |_: f32, _: f32| SKIN;
    let cloth = |_: f32, _: f32| CLOTH;
    let gold = |x: f32, _: f32| [210, 170, 60 + (x as u8 % 5) * 10, 255];
    let (mut playback, rgba) = painted(&[
        ("topwear", "topwear", [0.0, 70.0, 100.0, 130.0], 0, &cloth),
        ("neck", "neck", [40.0, 30.0, 20.0, 70.0], 100, &skin),
        ("necklace", "neckwear", [44.0, 60.0, 12.0, 50.0], 130, &gold),
    ]);
    playback.anchors.neck_top = Some(40.0);
    playback.attachments = crate::attach::bind_all(&playback, &Pixels::new(256, 256, rgba.clone()), &Default::default());
    let [(2, crate::attach::Held::Bridge { upper, lower })] = playback.attachments[..] else { panic!("{:?}", playback.attachments) };
    assert_eq!((upper.host, lower.host), (1, 0));
    let mesh = Mesh::build(&playback).unwrap();
    let held = crate::attach::Attachment::bind_all(&playback, &mesh, |_| None);
    // Her neck lifted 6; her top stays.
    let mut positions = mesh.rest.clone();
    for p in &mut positions[mesh.ranges[1].clone().unwrap()] {
        p[1] -= 6.0;
    }
    // Held at both ends, it has no one carry.
    assert!(held[0].apply(&mesh, &mesh.rest, &mut positions, &crate::turn::HeadTurn::new(None, false), false, None).is_none());
    for i in mesh.ranges[2].clone().unwrap() {
        let moved = positions[i][1] - mesh.rest[i][1];
        match mesh.rest[i][1] {
            y if y <= 60.5 => assert!((moved + 6.0).abs() < 1e-3, "its top goes with her neck: {moved}"),
            y if y >= 109.5 => assert!(moved.abs() < 1e-3, "its foot stays on her top: {moved}"),
            _ => assert!((-6.0..=0.0).contains(&moved)),
        }
    }
}

/// `playback`'s figure stood (`stand`) and leaning toward you as a held `bodyPitch` has her, her
/// physics off.
fn leaning(playback: &Playback, mesh: &Mesh) -> crate::figure::Body {
    let mut body = crate::figure::Body::new(playback, &mesh.ranges, &mesh.rest, None).unwrap();
    for _ in 0..3 {
        body.ask_and_step(0.0, 1.0 / 60.0, |_, _| None, |p| p, crate::figure::Lean { pitch: 1.0, ..Default::default() }, false);
    }
    body
}

/// Each of `range` at `rest` grown by `scale` about `anchor`.
fn grown_about(positions: &[[f32; 2]], rest: &[[f32; 2]], range: std::ops::Range<usize>, anchor: [f64; 2], scale: f64) {
    for i in range {
        let expected = [anchor[0] + (rest[i][0] as f64 - anchor[0]) * scale, anchor[1] + (rest[i][1] as f64 - anchor[1]) * scale];
        assert!((positions[i][0] as f64 - expected[0]).abs() < 1e-3 && (positions[i][1] as f64 - expected[1]).abs() < 1e-3, "vertex {i}: {:?}, not {expected:?}", positions[i]);
    }
}

#[test]
fn a_charm_worn_on_her_sleeve_grows_with_her_arm_as_she_leans_not_as_her_trunk() {
    // `leanAnime25DAttachment` takes `attachment.binding.figurePitch`, its host's
    // (`binding = {...host.secondaryDeformation}`): a charm, of her trunk's kind, worn on her sleeve
    // leans as her arm does there.
    let cloth = |_: f32, _: f32| CLOTH;
    let gold = |x: f32, _: f32| [210, 170, 60 + (x as u8 % 5) * 10, 255];
    let (mut playback, rgba) = painted(&[
        ("topwear", "topwear", [0.0, 70.0, 100.0, 130.0], 0, &cloth),
        ("handwear-R", "handwear", [70.0, 80.0, 30.0, 120.0], 100, &cloth),
        ("charm", "objects", [75.0, 150.0, 10.0, 10.0], 140, &gold),
    ]);
    playback.layers[1].side = Some("R".into());
    playback.layers[2].mount = Some("handwear@r".into());
    stand(&mut playback, 50.0, 130.0);
    playback.attachments = crate::attach::bind_all(&playback, &Pixels::new(256, 256, rgba.clone()), &Default::default());
    let [(2, crate::attach::Held::Rigid(hold))] = playback.attachments[..] else { panic!("{:?}", playback.attachments) };
    assert_eq!(hold.host, 1);
    let mesh = Mesh::build(&playback).unwrap();
    let held = crate::attach::Attachment::bind_all(&playback, &mesh, |_| None);
    let body = leaning(&playback, &mesh);
    let (arm, trunk) = (body.lean_scale(1, hold.anchor).unwrap(), body.lean_scale(2, hold.anchor).unwrap());
    assert!((arm - trunk).abs() > 1e-3, "{arm} {trunk}");
    let mut positions = mesh.rest.clone();
    let carried = held[0].apply(&mesh, &mesh.rest, &mut positions, &crate::turn::HeadTurn::new(None, false), false, Some(&body)).unwrap();
    grown_about(&positions, &mesh.rest, mesh.ranges[2].clone().unwrap(), hold.anchor, arm);
    // Its carry comes back unleaned, its lean beside it (`leanAnime25DAttachment` comes after a swing).
    assert_eq!(carried.lean, Some(arm));
    assert!((carried.m[0] - 1.0).abs() < 1e-6 && carried.m[1].abs() < 1e-6, "{:?}", carried.m);
}

#[test]
fn either_end_of_a_necklace_grows_with_what_it_is_held_on_as_she_leans() {
    // `deformNeckwearBridge` leans `bridge.upper` and `bridge.lower`, each bound on its own host:
    // its top as her neck does, its foot as her top does. (Its own kind made her head's, so that
    // neither is its own.)
    let skin = |_: f32, _: f32| SKIN;
    let cloth = |_: f32, _: f32| CLOTH;
    let gold = |x: f32, _: f32| [210, 170, 60 + (x as u8 % 5) * 10, 255];
    let (mut playback, rgba) = painted(&[
        ("topwear", "topwear", [0.0, 70.0, 100.0, 130.0], 0, &cloth),
        ("neck", "neck", [40.0, 30.0, 20.0, 70.0], 100, &skin),
        ("necklace", "neckwear", [44.0, 60.0, 12.0, 50.0], 130, &gold),
    ]);
    playback.anchors.neck_top = Some(40.0);
    stand(&mut playback, 50.0, 130.0);
    playback.attachments = crate::attach::bind_all(&playback, &Pixels::new(256, 256, rgba.clone()), &Default::default());
    let [(2, crate::attach::Held::Bridge { upper, lower })] = playback.attachments[..] else { panic!("{:?}", playback.attachments) };
    let mesh = Mesh::build(&playback).unwrap();
    let held = crate::attach::Attachment::bind_all(&playback, &mesh, |_| None);
    playback.layers[2].group = Some("head".into());
    let body = leaning(&playback, &mesh);
    let (neck, top) = (body.lean_scale(1, upper.anchor).unwrap(), body.lean_scale(0, lower.anchor).unwrap());
    assert!((neck - body.lean_scale(2, upper.anchor).unwrap()).abs() > 1e-3 && (top - body.lean_scale(2, lower.anchor).unwrap()).abs() > 1e-3, "{neck} {top}");
    let mut positions = mesh.rest.clone();
    held[0].apply(&mesh, &mesh.rest, &mut positions, &crate::turn::HeadTurn::new(None, false), false, Some(&body));
    let range = mesh.ranges[2].clone().unwrap();
    // Above the bend all its top's; below it all its foot's.
    let (above, below): (Vec<usize>, Vec<usize>) = (range.clone().filter(|&i| mesh.rest[i][1] <= 70.0).collect(), range.filter(|&i| mesh.rest[i][1] >= 90.0).collect());
    assert!(!above.is_empty() && !below.is_empty());
    for i in above {
        grown_about(&positions, &mesh.rest, i..i + 1, upper.anchor, neck);
    }
    for i in below {
        grown_about(&positions, &mesh.rest, i..i + 1, lower.anchor, top);
    }
}

#[test]
fn a_piece_cut_out_of_her_sleeve_grows_with_her_arm_as_she_leans() {
    // A cut piece's attachment is bound on `cutHost`, whose `figurePitch` it takes
    // (`leanAnime25DAttachment`): her arm's, not that of the objects it is now.
    let cloth = |_: f32, _: f32| CLOTH;
    let (mut playback, _) = painted(&[("handwear-R", "handwear", [70.0, 80.0, 30.0, 120.0], 0, &cloth), ("part:0:charm", "objects", [75.0, 150.0, 10.0, 30.0], 40, &cloth)]);
    playback.layers[0].side = Some("R".into());
    playback.layers[1].cut = Some(Cut { from: "handwear-R".into(), anchor: [80.0, 150.0] });
    playback.part_profile = Some(
        serde_json::from_value(json!({"parts": [{"name": "charm", "layer": "handwear-R", "separate": false, "box": [75, 150, 85, 180],
                                                 "anchor": [80, 150], "motion": "dangle", "bone": "lowerArmR", "stiffness": 0.6, "weight": 0.5}]}))
        .unwrap(),
    );
    stand(&mut playback, 50.0, 130.0);
    let mesh = Mesh::build(&playback).unwrap();
    let mut pieces = earwear::Pieces::new(&playback, &mesh);
    let body = leaning(&playback, &mesh);
    let anchor = [80.0, 150.0];
    let (arm, own) = (body.lean_scale(0, anchor).unwrap(), body.lean_scale(1, anchor).unwrap());
    assert!((arm - own).abs() > 1e-3, "{arm} {own}");
    let mut positions = mesh.rest.clone();
    pieces.apply(&mut positions, &mesh, &Driver::default(), 0.0, 1.0 / 60.0, Some(&body), false);
    grown_about(&positions, &mesh.rest, mesh.ranges[1].clone().unwrap(), anchor, arm);
}

/// A 2 × 2 key over 300 × 400 whose corners are pulled back by `back` (x, y per corner).
fn key_lattice(back: [f64; 8]) -> crate::package::Lattice {
    serde_json::from_value(json!({"box": [0, 0, 300, 400], "grid": 2, "back": back})).unwrap()
}

#[test]
fn a_turn_and_a_nod_that_each_narrow_her_compose_at_the_corner_instead_of_folding() {
    // The turn and the nod each narrow her by half across, about x 150.
    let narrow = || key_lattice([-150.0, 0.0, 150.0, 0.0, -150.0, 0.0, 150.0, 0.0]);
    let key = crate::package::TurnKey { plus: narrow(), minus: narrow(), up: Some(narrow()), down: Some(narrow()) };
    let bound = crate::keyform::bind(&key, &[[250.0, 200.0], [50.0, 200.0]]);
    // Along each axis alone: half way in.
    assert!((crate::keyform::offset(&bound, 0, 1.0, 0.0)[0] + 50.0).abs() < 0.01);
    // At the corner the nod narrows what the turn left: a quarter way, not all the way to her middle.
    let corner = crate::keyform::offset(&bound, 0, 1.0, 1.0)[0];
    assert!((corner + 75.0).abs() < 0.01, "{corner}");
    assert!((crate::keyform::offset(&bound, 1, -1.0, -1.0)[0] - 75.0).abs() < 0.01);
}

/// As src/head/turnKeyforms.test.ts: the turn slides everything aside, and the nod lifts only a strip about x 150.
#[test]
fn at_a_corner_the_parts_her_head_is_made_of_take_their_turn_and_nod_added() {
    let lattice = |back: &dyn Fn(f64) -> [f64; 2]| -> crate::package::Lattice {
        let back: Vec<f64> = (0..21 * 21).flat_map(|n| back((n % 21) as f64 * 15.0)).collect();
        serde_json::from_value(json!({"box": [0, 0, 300, 400], "grid": 21, "back": back})).unwrap()
    };
    let aside = |dx: f64| lattice(&move |x| [dx * (1.0 - (x - 150.0).abs() / 150.0), 0.0]);
    let lifted = || lattice(&|x| [0.0, (1.0 - (x - 150.0).abs() / 60.0).max(0.0) * 24.0]);
    let key = crate::package::TurnKey { plus: aside(-36.0), minus: aside(36.0), up: Some(lifted()), down: Some(lifted()) };
    let across = crate::package::TurnKey { up: None, down: None, ..key.clone() };
    let families = ["face", "front-hair", "front-hair:2", "back-hair", "ears", "neck", "neckwear", "eye:L", "iris:L", "brow:L", "earwear", "headwear"];
    let keyforms: std::collections::HashMap<_, _> = families.iter().map(|f| (f.to_string(), key.clone())).chain([("mouth".to_owned(), across)]).collect();
    let rest = [[126.0, 200.0], [150.0, 200.0], [174.0, 200.0]];
    // How far a corner is from its turn and its nod added, at most.
    let bend = |name: &str, role: &str, side: Option<&str>| {
        let part: crate::package::Layer = serde_json::from_value(layer(name, role, side, None, [120.0, 180.0, 60.0, 40.0])).unwrap();
        let bound = crate::keyform::bind_part(&keyforms, &part, &rest).unwrap();
        let mut most = 0f64;
        for (turn, nod) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
            for v in 0..rest.len() {
                let at = |turn, nod| crate::keyform::offset(&bound, v, turn, nod);
                let (both, turned, nodded) = (at(turn, nod), at(turn, 0.0), at(0.0, nod));
                most = (0..2).map(|k| (both[k] - turned[k] - nodded[k]).abs()).fold(most, f64::max);
            }
        }
        most
    };
    for (name, role) in [("face", "face"), ("front-hair", "front-hair"), ("front-hair-2", "front-hair"), ("back-hair", "back-hair"), ("ears", "ears"), ("neck", "neck"), ("neckwear", "neckwear"), ("mouth-close", "mouth-close"), ("nose", "nose")] {
        assert!(bend(name, role, None) < 1e-4, "{name} {}", bend(name, role, None));
    }
    for (role, side) in [("eyewhite", Some("L")), ("irides", Some("L")), ("eyebrow", Some("L")), ("earwear", None), ("headwear", None)] {
        assert!(bend(role, role, side) > 1.0, "{role} {}", bend(role, role, side));
    }
}

#[test]
fn a_turn_key_that_squeezes_her_hard_is_solved_on_its_lattice() {
    // Squeezed to a tenth across about x 150: stepping toward it swings out for ever.
    let squeeze = key_lattice([-1350.0, 0.0, 1350.0, 0.0, -1350.0, 0.0, 1350.0, 0.0]);
    let key = crate::package::TurnKey { plus: squeeze.clone(), minus: squeeze, up: None, down: None };
    let bound = crate::keyform::bind(&key, &[[250.0, 200.0]]);
    let o = crate::keyform::offset(&bound, 0, 1.0, 0.0);
    assert!((o[0] + 90.0).abs() < 0.01 && o[1].abs() < 0.01, "{o:?}");
}

#[test]
fn her_mouths_turn_key_moves_and_narrows_it_but_never_shears_it() {
    // A key that pushes her mouth's top right and its bottom left, and moves it all 4 right.
    let sheared = key_lattice([-4.0 + 20.0, 0.0, -4.0 + 20.0, 0.0, -4.0 - 20.0, 0.0, -4.0 - 20.0, 0.0]);
    let key = crate::package::TurnKey { plus: sheared.clone(), minus: sheared, up: None, down: None };
    let keyforms = std::collections::HashMap::from([("mouth".to_owned(), key)]);
    let mouth: crate::package::Layer = serde_json::from_value(layer("mouth", "mouth", None, None, [130.0, 180.0, 40.0, 40.0])).unwrap();
    let rest = [[130.0, 180.0], [170.0, 180.0], [130.0, 220.0], [170.0, 220.0]];
    let bound = crate::keyform::bind_part(&keyforms, &mouth, &rest).unwrap();
    let x: Vec<f64> = (0..4).map(|v| crate::keyform::offset(&bound, v, 1.0, 0.0)[0]).collect();
    // Top and bottom go alike: moved, not sheared.
    assert!((x[0] - x[2]).abs() < 1e-3 && (x[1] - x[3]).abs() < 1e-3 && (x[0] - 4.0).abs() < 0.5, "{x:?}");
    // Any other part keeps the key as drawn.
    let face: crate::package::Layer = serde_json::from_value(layer("face", "face", None, None, [0.0, 0.0, 300.0, 400.0])).unwrap();
    let keyforms = std::collections::HashMap::from([("face".to_owned(), keyforms["mouth"].clone())]);
    let bound = crate::keyform::bind_part(&keyforms, &face, &rest).unwrap();
    assert!((crate::keyform::offset(&bound, 0, 1.0, 0.0)[0] - crate::keyform::offset(&bound, 2, 1.0, 0.0)[0]).abs() > 1.0);
}

#[test]
fn her_head_settles_as_smoothly_drawn_at_30_or_10_frames_a_second_as_at_60() {
    // At this stiffness one step of 1/30 s or more overshoots and swings between the speed caps
    // for good; it is taken in pieces of 1/240 s (`poseInertia.ts`).
    let settle = |dt: f64| {
        let mut inertia = crate::response::Inertia::default();
        let mut pose = Driver::default();
        inertia.step(&mut pose, dt, false);
        let mut path = Vec::new();
        let mut t = 0.0;
        while t < 1.0 {
            pose[Key::angleX] = 0.5;
            inertia.step(&mut pose, dt, false);
            path.push(pose[Key::angleX]);
            t += dt;
        }
        path
    };
    for dt in [1.0 / 30.0, 0.05, 0.1] {
        let path = settle(dt);
        assert!(path.iter().all(|a| *a <= 0.5 + 1e-3), "{dt}: {path:?}");
        assert!((path.last().unwrap() - 0.5).abs() < 1e-3, "{dt}: {path:?}");
    }
}

#[test]
fn every_frame_rate_carries_the_same_movement_the_same_way() {
    // A head turn arriving at once, then a slow sway: at 120 fps and at 30 her body follows alike.
    let at = |fps: usize| {
        let mut inertia = crate::response::Inertia::default();
        let mut samples = Vec::new();
        for frame in 0..fps * 3 / 2 {
            let time = (frame + 1) as f64 / fps as f64;
            let mut pose = Driver::default();
            pose[Key::angleX] = if time <= 0.1 { 0.0 } else { 0.9 + 0.3 * (time * 4.0).sin() };
            inertia.step(&mut pose, 1.0 / fps as f64, false);
            if (frame + 1) % (fps / 10) == 0 {
                samples.push(pose[Key::angleX]);
            }
        }
        samples
    };
    let finest = at(240);
    for fps in [30, 60, 120] {
        let worst = at(fps).iter().zip(&finest).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max);
        assert!(worst < 0.02, "{fps} fps strays {worst} from 240 fps");
    }
}

#[test]
fn what_moves_her_gets_its_own_pose_back_not_the_one_her_body_lags_at() {
    let mut inertia = crate::response::Inertia::default();
    let mut pose = Driver::default();
    inertia.step(&mut pose, 1.0 / 60.0, false);
    pose[Key::angleX] = 0.8;
    pose[Key::eyeX] = 0.3;
    inertia.step(&mut pose, 1.0 / 60.0, false);
    assert!(pose[Key::angleX] < 0.8, "her body lags the jump");
    inertia.release(&mut pose);
    assert_eq!(pose[Key::angleX], 0.8);
    assert_eq!(pose[Key::eyeX], 0.3, "channels it does not carry are left alone");
}

#[test]
fn a_charm_pinned_to_her_top_swings_when_the_inventory_says_it_hangs_on_its_own() {
    let cloth = |_: f32, _: f32| CLOTH;
    let gold = |x: f32, _: f32| [210, 170, 60 + (x as u8 % 5) * 10, 255];
    let (mut playback, rgba) = painted(&[("topwear", "topwear", [0.0, 70.0, 100.0, 130.0], 0, &cloth), ("charm", "objects", [40.0, 110.0, 10.0, 40.0], 100, &gold)]);
    playback.attachments = crate::attach::bind_all(&playback, &Pixels::new(256, 256, rgba.clone()), &Default::default());
    assert!(matches!(playback.attachments[..], [(1, crate::attach::Held::Rigid(_))]), "{:?}", playback.attachments);
    let mesh = Mesh::build(&playback).unwrap();
    let swings = |separate: bool, motion: &str| {
        let mut playback = playback.clone();
        playback.part_profile = Some(serde_json::from_value(json!({"parts": [{"name": "charm", "layer": "charm", "separate": separate,
            "box": [40, 110, 50, 150], "anchor": [45, 112], "motion": motion, "stiffness": 0.3, "weight": 0.4}]})).unwrap());
        crate::earwear::Earwear::new(&playback, &mesh, None).swings(1)
    };
    // Drawn alone in its layer and said to dangle: it swings from where it is pinned.
    assert!(swings(true, "dangle"));
    // Drawn with other things, or said to be rigid, or said nothing of: held still.
    assert!(!swings(false, "dangle") && !swings(true, "rigid"));
    assert!(!crate::earwear::Earwear::new(&playback, &mesh, None).swings(1));
    let mut hanging = playback.clone();
    hanging.part_profile = Some(serde_json::from_value(json!({"parts": [{"name": "charm", "layer": "charm", "separate": true,
        "box": [40, 110, 50, 150], "anchor": [45, 112], "motion": "dangle", "stiffness": 0.3, "weight": 0.4}]})).unwrap());
    let mut earwear = crate::earwear::Earwear::new(&hanging, &mesh, None);
    let charm = mesh.ranges[1].clone().unwrap();
    let lean = |p: &[[f32; 2]]| p[charm.end - 1][0] - p[charm.start][0];
    let [(1, crate::attach::Held::Rigid(hold))] = hanging.attachments[..] else { panic!("{:?}", hanging.attachments) };
    // Her top carried to the right fast: the charm lags behind and swings.
    let mut positions = mesh.rest.clone();
    let mut leans = Vec::new();
    for frame in 0..30 {
        let dx = (frame as f32 * 2.0).min(30.0);
        for (p, r) in positions.iter_mut().zip(&mesh.rest) {
            *p = [r[0] + dx, r[1]];
        }
        let mut k = crate::attach::Carried { layer: 1, m: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, dx, 0.0, 1.0], anchor: hold.anchor, lean: None, keyed: None, drawn: [0.0; 9] };
        earwear.apply(&mut positions, &mesh.rest, &mut k, &mesh, &Driver::default(), frame as f64 / 60.0, 1.0 / 60.0, 0.0, true);
        leans.push(lean(&positions));
    }
    assert!(leans.iter().any(|l| (l - lean(&mesh.rest)).abs() > 1.0), "it swings: {leans:?}");
    // Another accessory's carry is nothing for it to swing from: it is left where it was put, unswung.
    let mut unheld = positions.clone();
    let mut other = crate::attach::Carried { layer: 0, m: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 9.0, 0.0, 1.0], anchor: hold.anchor, lean: None, keyed: None, drawn: [0.0; 9] };
    earwear.apply(&mut unheld, &mesh.rest, &mut other, &mesh, &Driver::default(), 0.5, 1.0 / 60.0, 0.0, true);
    assert_eq!(unheld, positions);

    // Held rigid, it hangs from its carry (`layerTransform`), not from where its vertices were left: its host turned
    // 0.3 about its pin and carried (10, 5), on its first frame it is set by that carry, turned as it is
    // (`atan2(m[1], m[0])`), its own vertices carried from where they rest.
    let (s, c) = 0.3f64.sin_cos();
    let [ax, ay] = hold.anchor;
    let m = [c as f32, s as f32, 0.0, -s as f32, c as f32, 0.0, (10.0 + ax - c * ax + s * ay) as f32, (5.0 + ay - s * ax - c * ay) as f32, 1.0];
    let carry = |lean: Option<f64>| crate::attach::Carried { layer: 1, m, anchor: hold.anchor, lean, keyed: None, drawn: [0.0; 9] };
    let set = |lean: Option<f64>, physics: bool, yaw: f64| {
        let mut earwear = crate::earwear::Earwear::new(&hanging, &mesh, None);
        let mut positions = mesh.rest.clone();
        let mut d = Driver::default();
        d[Key::angleX] = yaw;
        earwear.apply(&mut positions, &mesh.rest, &mut carry(lean), &mesh, &d, 0.0, 1.0 / 60.0, 0.0, physics);
        positions
    };
    for (lean, scale) in [(None, 1.0), (Some(1.25), 1.25)] {
        let positions = set(lean, true, 0.0);
        for i in charm.clone() {
            // Grown about where its pin has gone, as a standing figure's lean has it (`leanAnime25DAttachment`).
            let (x, y) = (mesh.rest[i][0] as f64 - ax, mesh.rest[i][1] as f64 - ay);
            let expected = [10.0 + ax + (x * c - y * s) * scale, 5.0 + ay + (x * s + y * c) * scale];
            assert!((positions[i][0] as f64 - expected[0]).abs() < 1e-3 && (positions[i][1] as f64 - expected[1]).abs() < 1e-3, "vertex {i}: {:?}, not {expected:?}", positions[i]);
        }
    }
    // Without her physics it keeps where its carry puts it, untwisted however her head is turned, leant as she
    // leans; nothing else is touched.
    let still = set(None, false, 0.6);
    for (i, (&at, &r)) in still.iter().zip(&mesh.rest).enumerate() {
        assert_eq!(at, if charm.contains(&i) { placed_at(&carry(None), r) } else { r }, "vertex {i}");
    }
    let leant = set(Some(1.25), false, 0.6);
    for i in charm.clone() {
        let (x, y) = (mesh.rest[i][0] as f64 - ax, mesh.rest[i][1] as f64 - ay);
        let expected = [10.0 + ax + (x * c - y * s) * 1.25, 5.0 + ay + (x * s + y * c) * 1.25];
        assert!((leant[i][0] as f64 - expected[0]).abs() < 1e-3 && (leant[i][1] as f64 - expected[1]).abs() < 1e-3, "vertex {i}: {:?}, not {expected:?}", leant[i]);
    }
    // Swung, twisted as her head turns and foreshortened as it swings toward her, over many frames.
    let mut by_carry = crate::earwear::Earwear::new(&hanging, &mesh, None);
    let mut pitched = false;
    for frame in 0..40 {
        // Her head carried across and turning, both stopping short (frames 12 and 15): the stops swing it across
        // and toward her (`z` comes of her turn).
        let mut d = Driver::default();
        d[Key::angleX] = (frame as f64 / 12.0).min(1.0) * 0.6;
        d[Key::angleY] = 0.4;
        let dx = (frame as f64 * 3.0).min(45.0);
        let k = crate::attach::Carried { layer: 1, m: [c as f32, s as f32, 0.0, -s as f32, c as f32, 0.0, (dx + ax - c * ax + s * ay) as f32, (5.0 + ay - s * ax - c * ay) as f32, 1.0], anchor: hold.anchor, lean: None, keyed: None, drawn: [0.0; 9] };
        let mut a: Vec<[f32; 2]> = mesh.rest.iter().map(|&r| placed_at(&k, r)).collect();
        let mut swung = k.clone();
        by_carry.apply(&mut a, &mesh.rest, &mut swung, &mesh, &d, frame as f64 / 60.0, 1.0 / 60.0, 0.0, true);
        // Its swing is left as its carry is drawn: what lies on it (a glint's star) goes by it.
        let drawn = crate::attach::Carried { m: swung.drawn, ..k.clone() };
        for i in charm.clone() {
            assert_eq!(placed_at(&drawn, mesh.rest[i]), a[i], "frame {frame} vertex {i}");
        }
        let (roll, pitch) = by_carry.swing(1).unwrap();
        pitched |= pitch.abs() > 1e-3;
        // As `EarwearPhysics.apply` writes it: Rz(roll) Rx(pitch) Ry(twist), projected, hung where the carry has its pin.
        let twist = (d[Key::angleX] * 0.4).clamp(-0.45, 0.45);
        let km = k.m.map(f64::from);
        let at = [km[0] * ax + km[3] * ay + km[6], km[1] * ax + km[4] * ay + km[7]];
        let w = [roll.cos() * twist.cos() - roll.sin() * pitch.sin() * twist.sin(), roll.sin() * twist.cos() + roll.cos() * pitch.sin() * twist.sin(), -roll.sin() * pitch.cos(), roll.cos() * pitch.cos()];
        for i in charm.clone() {
            let (x, y) = (mesh.rest[i][0] as f64 - ax, mesh.rest[i][1] as f64 - ay);
            let expected = [at[0] + w[0] * x + w[2] * y, at[1] + w[1] * x + w[3] * y];
            assert!((a[i][0] as f64 - expected[0]).abs() < 1e-3 && (a[i][1] as f64 - expected[1]).abs() < 1e-3, "frame {frame} vertex {i}: {:?}, not {expected:?}", a[i]);
        }
        if frame == 39 {
            assert!(charm.clone().any(|i| (a[i][0] - placed_at(&k, mesh.rest[i])[0]).abs() > 0.5), "it swung");
        }
    }
    assert!(pitched, "it swung toward her too");
}

/// Where the carry `k` puts `r`, in f32 step by step.
fn placed_at(k: &crate::attach::Carried, r: [f32; 2]) -> [f32; 2] {
    [k.m[0] * r[0] + k.m[3] * r[1] + k.m[6], k.m[1] * r[0] + k.m[4] * r[1] + k.m[7]]
}

#[test]
fn a_piece_cut_out_of_a_pairs_half_hangs_from_where_it_lay_on_that_half_as_drawn() {
    let gold = |_: f32, _: f32| [210, 170, 60, 255];
    // A hair ornament's half over her hair's top 60 rows, a charm hanging 40 down from row 40;
    // as packed, the charm is cleared out of the half.
    let (mut playback, mut rgba) = painted(&[("headwear-R", "headwear", [0.0, 0.0, 100.0, 60.0], 0, &gold), ("part:0:charm", "objects", [40.0, 40.0, 20.0, 40.0], 100, &gold)]);
    for y in 40..60 {
        rgba[(y * 256 + 40) * 4..(y * 256 + 60) * 4].fill(0);
    }
    playback.layers[1].cut = Some(Cut { from: "headwear-R".into(), anchor: [50.0, 40.0] });
    // Cleared, nothing of it lies on the half: it hangs from its own middle.
    crate::attach::cut_anchors(&mut playback, &Pixels::new(256, 256, rgba.clone()), &Default::default());
    let anchor = playback.layers[1].cut.as_ref().unwrap().anchor;
    assert!((anchor[0] - 50.0).abs() < 0.01 && (anchor[1] - 60.0).abs() < 0.01, "{anchor:?}");
    // The half as drawn still has it: it hangs from the middle of its 20 rows on the half.
    let drawn = crate::split::Art { width: 100, height: 60, pixels: [210, 170, 60, 255].repeat(100 * 60) };
    crate::attach::cut_anchors(&mut playback, &Pixels::new(256, 256, rgba.clone()), &[(0, drawn)].into_iter().collect());
    let anchor = playback.layers[1].cut.as_ref().unwrap().anchor;
    assert!((anchor[0] - 50.0).abs() < 0.01 && (anchor[1] - 50.0).abs() < 0.01, "{anchor:?}");
}

#[test]
fn a_hanging_piece_twists_with_her_head_as_an_earring_does() {
    let choker = layer("neckwear", "neckwear", None, None, [100.0, 230.0, 100.0, 20.0]);
    let gem = layer("part:0:gem", "objects", None, None, [140.0, 245.0, 20.0, 40.0]);
    let mut playback = Playback::read(&manifest(vec![choker, gem])).unwrap();
    playback.layers[1].cut = Some(Cut { from: "neckwear".into(), anchor: [150.0, 248.0] });
    playback.part_profile = Some(
        serde_json::from_value(json!({"parts": [{"name": "gem", "layer": "neckwear", "separate": false, "box": [140, 245, 160, 285],
                                                 "anchor": [150, 248], "motion": "dangle", "bone": "neck", "stiffness": 0.6, "weight": 0.5}]}))
        .unwrap(),
    );
    let mesh = Mesh::build(&playback).unwrap();
    let mut pieces = earwear::Pieces::new(&playback, &mesh);
    let [cols, rows] = mesh.grids[1];
    let range = mesh.ranges[1].clone().unwrap();
    let (left, right) = (range.start + rows * (cols + 1), range.start + rows * (cols + 1) + cols);
    let mut d = Driver::default();
    d[Key::angleX] = 1.0;
    let mut positions = mesh.rest.clone();
    for frame in 0..240 {
        positions.clone_from(&mesh.rest);
        pieces.apply(&mut positions, &mesh, &d, frame as f64 / 60.0, 1.0 / 60.0, None, true);
    }
    // Turned 0.4 of a radian about its string, its foot narrows to cos 0.4 of its width.
    let width = |p: &[[f32; 2]]| p[right][0] - p[left][0];
    let narrowed = width(&positions) / width(&mesh.rest);
    assert!((narrowed - 0.4f32.cos()).abs() < 0.02, "{narrowed}");
}

#[test]
fn taken_in_place_of_another_a_piece_cut_out_of_its_host_hangs_still_from_her_first_step() {
    // bodySwap.test.ts: every hanging layer's `earwearPhysics`, a piece cut out of its host's too.
    let choker = layer("neckwear", "neckwear", None, None, [100.0, 230.0, 100.0, 20.0]);
    let gem = layer("part:0:gem", "objects", None, None, [140.0, 245.0, 20.0, 40.0]);
    let mut playback = Playback::read(&manifest(vec![choker, gem])).unwrap();
    playback.layers[1].cut = Some(Cut { from: "neckwear".into(), anchor: [150.0, 248.0] });
    playback.part_profile = Some(
        serde_json::from_value(json!({"parts": [{"name": "gem", "layer": "neckwear", "separate": false, "box": [140, 245, 160, 285],
                                                 "anchor": [150, 248], "motion": "dangle", "bone": "neck", "stiffness": 0.6, "weight": 0.5}]}))
        .unwrap(),
    );
    let mesh = Mesh::build(&playback).unwrap();
    let d = Driver::default();
    let first = Stage::new(&playback, &mesh, None);
    let mut next = Stage::new(&playback, &mesh, None);
    assert_eq!(next.settling().2, [0]);
    next.carry_on(&first);
    next.step(&playback, &mesh, &StageFrame::new(1.0, 1.0 / 60.0, &d));
    assert_eq!(next.settling().2, [1]);
    next.step(&playback, &mesh, &StageFrame::new(1.0 + 1.0 / 60.0, 1.0 / 60.0, &d));
    assert_eq!(next.settling().2, [0]);
}

#[test]
fn her_hair_hangs_from_its_roots_where_her_body_rolls_and_lifts_them() {
    let mut hair = layer("back-hair", "back-hair", None, None, [60.0, 20.0, 180.0, 360.0]);
    (hair["phys"], hair["strands"]) = (json!("hair"), json!([{"x": 150, "rootY": 30, "tipY": 370}]));
    let playback = Playback::read(&manifest(vec![hair, layer("face", "face", None, None, [90.0, 60.0, 120.0, 140.0])])).unwrap();
    let mesh = Mesh::build(&playback).unwrap();
    let mut locks = crate::hair::Hair::new(&playback, &mesh);
    let f = crate::hair::HairFrame { t: 0.0, elapsed: 1.0 / 60.0, face_scale: 1.0, turn: 0.0, carry: crate::hang::Carry { roll: 0.0, body_tilt: 0.0, standing: false, anchors: &playback.anchors }, roll: 0.0, activation: 1.0, amplitude: [1.0, 1.0], softness: [0.0, 0.0], air: crate::loop_rate::Air { wind: false, loop_seconds: 0.0 }, physics: true, bangs: [0.0; 3] };
    for _ in 0..3 {
        locks.step(&mesh.rest, &mesh.rest, &f, |p, _| p);
    }
    assert!(locks.swing() < 1e-6);
    // Her mesh holds still where it is drawn, but her body's roll carries the root 8 px across
    // as she is seen: the lock swings after it.
    locks.step(&mesh.rest, &mesh.rest, &f, |[x, y], _| [x + 8.0, y]);
    assert!(locks.swing() > 100.0, "{}", locks.swing());
}

/// `writeHairHang` (`hairHang.ts`), its numbers as the web works them out: a bust's side hair from her eyes at 200 down to
/// 900, where the canvas cuts it, her head rolled 0.4 on a body leaning 0.05.
#[test]
fn her_hair_hangs_back_from_a_tilt_as_the_web_has_it() {
    let mut anchors = Playback::read(&manifest(vec![layer("face", "face", None, None, [90.0, 60.0, 120.0, 140.0])])).unwrap().anchors;
    (anchors.neck_pivot.y, anchors.neck_bottom, anchors.body_pivot.y) = (350.0, 360.0, 900.0);
    // Her hair rests on her body over 1.5 of her face's height: 400.
    (anchors.face.y0, anchors.face.y1) = (100.0, 100.0 + 800.0 / 3.0);
    let face = crate::package::Span { y0: 100.0, y1: 300.0, cy: Some(200.0), ..anchors.face };
    let mut hang = crate::hang::Hang::bind([0.6, 1.1].into_iter(), true, &face, 900.0).unwrap();
    hang.write(&crate::hang::Carry { roll: 0.4, body_tilt: 0.05, standing: false, anchors: &anchors });
    let web = [
        (120.0, [0.0, 0.0]),
        (200.0, [0.0, 0.0]),
        (290.0, [7.1720302691833435, 2.5003733302413393]),
        (455.0, [33.97034579758201, 9.245025598729288]),
        (700.0, [27.862733947381724, 3.588529009045652]),
        (900.0, [23.774889260691666, 0.0]),
        (950.0, [23.774889260691666, 0.0]),
    ];
    for (y, [x, down]) in web {
        let by = hang.offset(y);
        // (Her anchors are kept in singles.)
        assert!((by[0] - x).abs() < 1e-4 && (by[1] - down).abs() < 1e-4, "{y}: {by:?}");
    }
    // Standing, all of it on her chest.
    hang.write(&crate::hang::Carry { roll: 0.4, body_tilt: 0.05, standing: true, anchors: &anchors });
    let web = [
        (290.0, [7.0381005169954225, 2.85570062950111]),
        (455.0, [33.481068331395306, 11.776476087419756]),
        (700.0, [29.253500187733916, 12.880598650370676]),
        (950.0, [28.914438062635405, 12.93703817045056]),
    ];
    for (y, [x, down]) in web {
        let by = hang.offset(y);
        assert!((by[0] - x).abs() < 1e-4 && (by[1] - down).abs() < 1e-4, "standing {y}: {by:?}");
    }
}

/// `hairHang.ts`: hair longer than her face hangs back below her chin, the same all across its layer at a height, however
/// far from its one lock, goes round with her head at her eyes, and ends on the canvas cut.
#[test]
fn her_long_hair_hangs_back_from_a_tilt_all_across_and_her_bangs_go_round_with_her_head() {
    let strand = |tip: u32| json!([{"x": 100, "rootY": 30, "tipY": tip}]);
    let mut side = layer("front-hair-1", "front-hair", None, None, [60.0, 20.0, 180.0, 330.0]);
    (side["phys"], side["strands"]) = (json!("hair"), strand(340));
    let mut bang = layer("front-hair-2", "front-hair", None, None, [60.0, 20.0, 180.0, 80.0]);
    (bang["phys"], bang["strands"]) = (json!("hair"), strand(90));
    let playback = Playback::read(&manifest(vec![side, bang, layer("face", "face", None, None, [90.0, 60.0, 120.0, 140.0])])).unwrap();
    let mesh = Mesh::build(&playback).unwrap();
    let a = &playback.anchors;
    let moved = |roll: f64| {
        let mut hair = crate::hair::Hair::new(&playback, &mesh);
        let f = crate::hair::HairFrame { t: 0.0, elapsed: 1.0 / 60.0, face_scale: 1.0, turn: 0.0, carry: crate::hang::Carry { roll, body_tilt: 0.0, standing: false, anchors: a }, roll: 0.0, activation: 0.0, amplitude: [1.0, 1.0], softness: [0.0, 0.0], air: crate::loop_rate::Air { wind: false, loop_seconds: 0.0 }, physics: true, bangs: [0.0; 3] };
        hair.step(&mesh.rest, &mesh.rest, &f, |p, _| p);
        let mut out = mesh.rest.clone();
        let exact: Vec<[f64; 2]> = mesh.rest.iter().map(|p| p.map(f64::from)).collect();
        hair.apply(&mut out, &mesh.rest, &mesh.rest, &exact, &f);
        out
    };
    assert_eq!(moved(0.0), mesh.rest);
    let (tilted, back) = (moved(0.3), moved(-0.3));
    let eyes = a.face.center().1;
    let mut rows = std::collections::BTreeMap::<u32, Vec<f32>>::new();
    for v in mesh.ranges[0].clone().unwrap() {
        let (r, p) = (mesh.rest[v], tilted[v]);
        if r[1] <= eyes {
            assert_eq!(p, r, "at her eyes it goes round with her head");
        }
        assert!((p[0] - r[0] + (back[v][0] - r[0])).abs() < 1e-3, "the other way, the same");
        rows.entry(r[1].to_bits()).or_default().push(p[0] - r[0]);
    }
    let across = rows.values().map(|row| (row[0], row.iter().fold(0.0f32, |w, x| w.max((x - row[0]).abs())))).collect::<Vec<_>>();
    assert!(across.iter().any(|(by, _)| *by > 10.0), "{across:?}");
    assert!(across.iter().all(|(_, apart)| *apart < 1e-3), "{across:?}");
    let bangs = mesh.ranges[1].clone().unwrap();
    assert_eq!(tilted[bangs.clone()], mesh.rest[bangs]);
}

#[test]
fn a_lock_is_set_where_it_hangs_by_its_first_step_with_time_in_it() {
    let mut hair = layer("back-hair", "back-hair", None, None, [60.0, 20.0, 180.0, 360.0]);
    (hair["phys"], hair["strands"]) = (json!("hair"), json!([{"x": 150, "rootY": 30, "tipY": 370}]));
    let playback = Playback::read(&manifest(vec![hair, layer("face", "face", None, None, [90.0, 60.0, 120.0, 140.0])])).unwrap();
    let mesh = Mesh::build(&playback).unwrap();
    let mut locks = crate::hair::Hair::new(&playback, &mesh);
    let frame = |elapsed: f64| crate::hair::HairFrame { t: 0.0, elapsed, face_scale: 1.0, turn: 0.0, carry: crate::hang::Carry { roll: 0.0, body_tilt: 0.0, standing: false, anchors: &playback.anchors }, roll: 0.0, activation: 1.0, amplitude: [1.0, 1.0], softness: [0.0, 0.0], air: crate::loop_rate::Air { wind: false, loop_seconds: 0.0 }, physics: true, bangs: [0.0; 3] };
    // Her first frame, with no time in it, hangs it; her first with time, already 8 px on (as the
    // Mac's first frame finds her), hangs it again there rather than swinging it.
    locks.step(&mesh.rest, &mesh.rest, &frame(0.0), |p, _| p);
    locks.step(&mesh.rest, &mesh.rest, &frame(1.0 / 60.0), |[x, y], _| [x + 8.0, y]);
    assert!(locks.swing() < 1e-6, "{}", locks.swing());
    // From then on it swings.
    locks.step(&mesh.rest, &mesh.rest, &frame(1.0 / 60.0), |[x, y], _| [x + 16.0, y]);
    assert!(locks.swing() > 100.0, "{}", locks.swing());
}

#[test]
fn her_springs_take_as_many_steps_as_the_mac_s_for_the_same_frame() {
    // `ceil(dt / (1 / 240))`, as the Mac's springs count them: a sixtieth is four, and the
    // difference of two frames' times that reads a hair over a sixtieth (548 of her first half
    // minute's 1,799) is five, as it is on the Mac given the same times.
    assert_eq!(crate::shell::steps(1.0 / 60.0, 240.0), 4);
    let over = (1..1_800u32).filter(|&frame| crate::shell::steps(frame as f64 / 60.0 - (frame - 1) as f64 / 60.0, 240.0) == 5).count();
    assert_eq!(over, 548);
    assert_eq!(crate::shell::steps(1.0 / 30.0, 240.0), 8);
    assert_eq!(crate::shell::steps(0.0175, 240.0), 5);
}

#[test]
fn an_unmarked_hanging_earring_swings_as_the_right_one_wherever_it_hangs() {
    // The Mac's `bind` takes an earring's side from its layer's mark, `L` or else the right: an
    // unmarked one hanging left of her face swings toward her as a right one does.
    let gold = |_: f32, _: f32| [210, 170, 60, 255];
    let (mut playback, rgba) = painted(&[("earring", "earwear", [20.0, 30.0, 6.0, 20.0], 0, &gold), ("marked", "earwear", [20.0, 30.0, 6.0, 20.0], 16, &gold)]);
    playback.layers[1].side = Some("L".into());
    let atlas = Atlas { width: 256, height: 256, levels: vec![rgba] };
    let mesh = Mesh::build(&playback).unwrap();
    // Attached to nothing, neither swings (`bindEarwearPhysics` takes its attachment): each is drawn as her head has it.
    assert!(crate::earwear::Earwear::new(&playback, &mesh, Some(&atlas)).swinging_sides().is_empty());
    let hold = |host: usize| crate::attach::Held::Rigid(crate::attach::Hold { host, anchor: [23.0, 31.0], coiffure: false, patch: None });
    playback.attachments = vec![(0, hold(1)), (1, hold(0))];
    let earwear = crate::earwear::Earwear::new(&playback, &mesh, Some(&atlas));
    assert_eq!(earwear.swinging_sides(), [(0, 1.0), (1, -1.0)]);
}

#[test]
fn her_jaw_drops_by_her_open_mouths_outlines_as_measured_else_by_their_layers() {
    let layers = vec![layer("face", "face", None, None, [0.0, 0.0, 300.0, 400.0]), layer("mouth-open", "mouth", None, Some("mouthOpen"), [130.0, 150.0, 40.0, 30.0])];
    let travel = |playback: &Playback| crate::face::Figure::new(playback, &Mesh::build(playback).unwrap()).jaw_travel;
    // Its drawing measured 22 high, inside its layer's margin (`RigJawMotion.travel`).
    let mut profile = crate::tests_support::quiet_mouth();
    profile["silhouettes"][1]["height"] = json!(22);
    let mut playback = Playback::read(&manifest_with(layers, json!({"mouthProfile": profile}))).unwrap();
    assert!((travel(&playback) - 1.76).abs() < 1e-4);
    // Unmeasured, its layer 30 high: 8% of it, within 1.1–1.9% of her face's 140.
    playback.mouth_profile = None;
    assert!((travel(&playback) - 2.4).abs() < 1e-4);
}

#[test]
fn bangs_cut_into_a_side_lock_go_with_her_head_not_with_its_one_long_strand() {
    let bind = |tip: f32| {
        let mut lock = layer("front-hair-1", "front-hair", None, None, [60.0, 20.0, 220.0, 360.0]);
        (lock["phys"], lock["strands"]) = (json!("hair"), json!([{"x": 250, "rootY": 22, "tipY": tip}]));
        let playback = Playback::read(&manifest(vec![lock, layer("face", "face", None, None, [90.0, 60.0, 120.0, 140.0])])).unwrap();
        let mesh = Mesh::build(&playback).unwrap();
        let weights = crate::hair::Hair::new(&playback, &mesh).first_weights();
        let rest = &mesh.rest[mesh.ranges[0].clone().unwrap()];
        let at = |x: f32| {
            let nearest = (0..rest.len()).min_by(|&a, &b| (rest[a][0] - x).abs().total_cmp(&(rest[b][0] - x).abs())).unwrap();
            weights[nearest]
        };
        (at(250.0), at(70.0))
    };
    // Longer than her face (140 px): the bangs 180 px from its strand barely swing.
    let (near, far) = bind(360.0);
    assert!(near > 0.9 * 2.4 && far < 0.05, "{near} {far}");
    // A lock of bangs alone keeps its one strand's swing across it.
    let (near, far) = bind(120.0);
    assert_eq!(near, far);
}

/// Her face over her back hair, with her front hair across the left of an ornament on the right
/// of her head, the ornament drawn over her front hair or behind it, held as her rig holds it.
fn ornament_on_her_back_hair(over: bool) -> Playback {
    let mut back = layer("back-hair", "back-hair", None, None, [0.0, 0.0, 300.0, 400.0]);
    let mut front = layer("front-hair", "front-hair", None, None, [200.0, 200.0, 70.0, 80.0]);
    let mut art = layer("hairpin", "headwear", None, None, [250.0, 230.0, 40.0, 40.0]);
    let mut face = layer("face", "face", None, None, [0.0, 0.0, 300.0, 400.0]);
    (back["z"], face["z"], front["z"], art["z"]) = (json!(0), json!(1), json!(2), json!(if over { 3 } else { 1 }));
    art["group"] = json!("head");
    let mut playback = Playback::read(&manifest(vec![back, face, front, art])).unwrap();
    let rgba = [255u8; 4].repeat(64 * 64);
    playback.attachments = crate::attach::bind_all(&playback, &Pixels::new(64, 64, rgba.clone()), &std::collections::HashMap::new());
    playback
}

#[test]
fn an_ornament_drawn_over_her_front_hair_sits_on_her_heads_side_and_one_behind_it_in_her_back_hair() {
    let held = |over: bool| {
        let playback = ornament_on_her_back_hair(over);
        let art = playback.layers.iter().position(|l| l.name == "hairpin").unwrap();
        let (_, held) = playback.attachments.iter().find(|(l, _)| *l == art).unwrap();
        let crate::attach::Held::Rigid(hold) = *held else { panic!("not rigid") };
        (playback.layers[hold.host].role.clone(), hold.coiffure)
    };
    assert_eq!(held(true), ("back-hair".to_string(), true));
    assert_eq!(held(false), ("back-hair".to_string(), false));
}

/// A hair ornament in the top-left of a 64 px atlas: a full piece pinned in her hair (its top half)
/// with three chains hanging below it, or none.
fn ornament_atlas(chains: bool) -> Atlas {
    let side = 64usize;
    let mut pixels = vec![0u8; side * side * 4];
    for y in 0..32 {
        for x in 0..32 {
            if (y < 16 && (3..29).contains(&x)) || (chains && y >= 16 && [6, 16, 26].contains(&x)) {
                pixels[(y * side + x) * 4..][..4].copy_from_slice(&[255; 4]);
            }
        }
    }
    Atlas { width: side as u32, height: side as u32, levels: vec![pixels] }
}

#[test]
fn a_head_ornament_hangs_from_the_bottom_of_the_piece_pinned_in_her_hair_not_from_its_top() {
    let mut l = layer("headwear", "headwear", None, None, [100.0, 200.0, 32.0, 64.0]);
    l["group"] = json!("head");
    let playback = Playback::read(&manifest(vec![l])).unwrap();
    let start = |atlas: &Atlas| {
        let a = |x: usize, y: usize| atlas.levels[0][(y * 64 + x) * 4 + 3];
        crate::earwear::ornament_hang_start(&playback.layers[0], 32, 32, a)
    };
    let [x, y] = start(&ornament_atlas(true)).unwrap();
    assert_eq!(y, 232.0);
    assert!((x - 116.5).abs() < 1.0, "under the middle of its chains: {x}");
    // Nothing hangs: it never swings.
    assert_eq!(start(&ornament_atlas(false)), None);
}

#[test]
fn her_inventorys_hanging_hair_ornament_swings_its_chains_only_and_its_pinned_piece_stays_on_its_host() {
    let mut art = layer("headwear", "headwear", None, None, [100.0, 40.0, 32.0, 64.0]);
    art["group"] = json!("head");
    let front = layer("front-hair", "front-hair", None, None, [60.0, 20.0, 180.0, 200.0]);
    let part = json!({"name": "hairpin", "layer": "headwear", "separate": true, "box": [100, 40, 132, 104], "anchor": [116, 60], "bone": "head", "motion": "dangle", "material": "metal", "stiffness": 0.35, "weight": 0.3});
    let extra = json!({"partProfile": {"version": 1, "source": "ai-vision", "parts": [part]}});
    let mut playback = Playback::read(&manifest_with(vec![front, art, layer("face", "face", None, None, [90.0, 60.0, 120.0, 140.0])], extra)).unwrap();
    let atlas = ornament_atlas(true);
    playback.attachments = crate::attach::bind_all(&playback, &Pixels::new(64, 64, atlas.levels[0].clone()), &std::collections::HashMap::new());
    let mesh = Mesh::build(&playback).unwrap();
    let earwear = crate::earwear::Earwear::new(&playback, &mesh, Some(&atlas));
    let hang = earwear.hang(1).expect("it hangs").to_vec();
    let rest = &mesh.rest[mesh.ranges[1].clone().unwrap()];
    for (p, w) in rest.iter().zip(&hang) {
        if p[1] <= 72.0 {
            assert_eq!(*w, 0.0, "the pinned piece: {p:?}");
        }
        if p[1] >= 80.0 {
            assert_eq!(*w, 1.0, "its chains: {p:?}");
        }
    }
    assert!(!earwear.swings(1), "it still turns by its keys");
    let range = mesh.ranges[1].clone().unwrap();
    let from = crate::earwear::ornament_hang_start(&playback.layers[1], 32, 32, |x, y| atlas.levels[0][(y * 64 + x) * 4 + 3]).unwrap();
    // Its keys have moved it this frame (turned 0.2 about its pin and 6 across): its pinned piece goes as they have it,
    // but what hangs still hangs from where its carry puts the point it hangs from at rest, its host's turn read off
    // that carry, not off its keyed vertices.
    let (ks, kc) = 0.2f64.sin_cos();
    let keyed: Vec<[f32; 2]> = rest.iter().map(|r| {
        let (x, y) = (r[0] as f64 - 116.0, r[1] as f64 - 60.0);
        [(116.0 + 6.0 + x * kc - y * ks) as f32, (60.0 + x * ks + y * kc) as f32]
    }).collect();
    let carry = |dx: f64, lean: Option<f64>| {
        let (s, c) = 0.3f64.sin_cos();
        let m = [c as f32, s as f32, 0.0, -s as f32, c as f32, 0.0, (dx + 116.0 - c * 116.0 + s * 60.0) as f32, (5.0 + 60.0 - s * 116.0 - c * 60.0) as f32, 1.0];
        crate::attach::Carried { layer: 1, m, anchor: [116.0, 60.0], lean, keyed: Some(keyed.clone()), drawn: crate::earwear::leant(m, [116.0, 60.0], lean) }
    };
    // As the reference player draws it (`EarwearPhysics.apply`, `bendHanging`, the vertex stage), in doubles: its
    // carry H times its keyed vertex k, and by its share w of the swing S (Rz(roll) Rx(pitch) Ry(twist), projected,
    // hung where H puts `from`), H·k + w (S·k − H·k); then grown about its pin by the lean.
    let expected = |k: &crate::attach::Carried, swing: Option<(f64, f64, f64)>, v: usize| {
        let h = k.m.map(f64::from);
        let r = [keyed[v][0] as f64, keyed[v][1] as f64];
        let held = [h[0] * r[0] + h[3] * r[1] + h[6], h[1] * r[0] + h[4] * r[1] + h[7]];
        let mut q = held;
        if let Some((roll, pitch, twist)) = swing {
            let at = [h[0] * from[0] + h[3] * from[1] + h[6], h[1] * from[0] + h[4] * from[1] + h[7]];
            let w = [roll.cos() * twist.cos() - roll.sin() * pitch.sin() * twist.sin(), roll.sin() * twist.cos() + roll.cos() * pitch.sin() * twist.sin(), -roll.sin() * pitch.cos(), roll.cos() * pitch.cos()];
            let (x, y) = (r[0] - from[0], r[1] - from[1]);
            let swung = [at[0] + w[0] * x + w[2] * y, at[1] + w[1] * x + w[3] * y];
            let share = hang[v] as f64;
            q = [held[0] + share * (swung[0] - held[0]), held[1] + share * (swung[1] - held[1])];
        }
        let pin = [h[0] * 116.0 + h[3] * 60.0 + h[6], h[1] * 116.0 + h[4] * 60.0 + h[7]];
        let grown = k.lean.unwrap_or(1.0);
        [pin[0] + (q[0] - pin[0]) * grown, pin[1] + (q[1] - pin[1]) * grown]
    };
    // Over many frames, standing straight or leaning (her lean grows what is drawn about its pin, not its swing).
    for lean in [None, Some(1.25)] {
        let mut earwear = crate::earwear::Earwear::new(&playback, &mesh, Some(&atlas));
        let mut pitched = false;
        for frame in 0..40 {
            // Her head carried across and turning, both stopping short (frames 12 and 15).
            let mut d = Driver::default();
            d[Key::angleX] = (frame as f64 / 12.0).min(1.0) * 0.6;
            d[Key::angleY] = 0.4;
            let k = carry((frame as f64 * 3.0).min(45.0), lean);
            let mut positions = mesh.rest.clone();
            earwear.apply(&mut positions, &mesh.rest, &mut k.clone(), &mesh, &d, frame as f64 / 60.0, 1.0 / 60.0, 0.0, true);
            let (roll, pitch) = earwear.swing(1).unwrap();
            if frame == 0 {
                assert!((roll - 0.3).abs() < 1e-6, "it first hangs as its carry turns its host, not as its keys turn it: {roll}");
            }
            pitched |= pitch.abs() > 1e-3;
            let twist = (d[Key::angleX] * 0.4).clamp(-0.45, 0.45);
            for (v, i) in range.clone().enumerate() {
                let e = expected(&k, Some((roll, pitch, twist)), v);
                assert!((positions[i][0] as f64 - e[0]).abs() < 1e-3 && (positions[i][1] as f64 - e[1]).abs() < 1e-3, "frame {frame} vertex {v}: {:?}, not {e:?}", positions[i]);
            }
            if frame == 39 {
                assert!(range.clone().enumerate().any(|(v, i)| (positions[i][0] as f64 - expected(&k, None, v)[0]).abs() > 0.5), "its chains swung");
            }
        }
        assert!(pitched, "its chains swung toward her too");
    }
    // Without her physics: neither swung nor bent (nor twisted as her head turns), its keyed vertices where its carry
    // puts them, grown by her lean.
    for lean in [None, Some(1.25)] {
        let mut still = crate::earwear::Earwear::new(&playback, &mesh, Some(&atlas));
        let k = carry(10.0, lean);
        let mut positions = mesh.rest.clone();
        let mut d = Driver::default();
        d[Key::angleX] = 0.6;
        still.apply(&mut positions, &mesh.rest, &mut k.clone(), &mesh, &d, 0.0, 1.0 / 60.0, 0.0, false);
        for (v, i) in range.clone().enumerate() {
            let e = expected(&k, None, v);
            assert!((positions[i][0] as f64 - e[0]).abs() < 1e-3 && (positions[i][1] as f64 - e[1]).abs() < 1e-3, "lean {lean:?} vertex {v}: {:?}, not {e:?}", positions[i]);
        }
    }
    // Taking no keys of its own, without her physics its vertices at rest are where its carry puts them.
    let mut plain = crate::earwear::Earwear::new(&playback, &mesh, Some(&atlas));
    let k = crate::attach::Carried { keyed: None, ..carry(0.0, None) };
    let mut positions = mesh.rest.clone();
    plain.apply(&mut positions, &mesh.rest, &mut k.clone(), &mesh, &Driver::default(), 0.0, 1.0 / 60.0, 0.0, false);
    for i in range.clone() {
        assert_eq!(positions[i], placed_at(&k, mesh.rest[i]), "vertex {i}");
    }
}

#[test]
fn a_hat_in_several_layers_rides_its_largest_pieces_anchor_and_a_ribbon_keeps_its_own() {
    let head = |name: &str, [x, y, w, h]: [f32; 4]| {
        let mut l = layer(name, "headwear", None, None, [x, y, w, h]);
        l["group"] = json!("head");
        l
    };
    let hair = layer("front-hair", "front-hair", None, None, [40.0, 10.0, 220.0, 200.0]);
    let (crown, brim, mut ribbon) = (head("hat-crown", [80.0, 20.0, 140.0, 60.0]), head("hat-brim", [100.0, 70.0, 100.0, 20.0]), head("hat-ribbon", [190.0, 60.0, 30.0, 120.0]));
    // Its own corner of the atlas: a knot, and one tail hanging down from it.
    ribbon["atlas"] = json!({"x": 0.5, "y": 0.5, "w": 0.5, "h": 0.5});
    let held = |profile: serde_json::Value| {
        let bytes = manifest_with(vec![hair.clone(), crown.clone(), brim.clone(), ribbon.clone(), layer("face", "face", None, None, [90.0, 60.0, 120.0, 140.0])], profile);
        let playback = Playback::read(&bytes).unwrap();
        let mut rgba = [255u8; 4].repeat(64 * 64);
        for y in 32..64 {
            for x in 32..64 {
                rgba[(y * 64 + x) * 4 + 3] = if y < 44 || x == 48 { 255 } else { 0 };
            }
        }
        crate::attach::bind_all(&playback, &Pixels::new(64, 64, rgba.clone()), &std::collections::HashMap::new())
    };
    let anchor = |held: &[(usize, crate::attach::Held)], index: usize| match held.iter().find(|(i, _)| *i == index).unwrap().1 {
        crate::attach::Held::Rigid(hold) => hold.anchor,
        _ => panic!("not rigid"),
    };
    let all = held(json!({}));
    assert_eq!(anchor(&all, 2), anchor(&all, 1));
    assert_eq!(anchor(&all, 3), anchor(&all, 1));
    // A ribbon the inventory says hangs on its own swings, and keeps where it hangs from.
    let part = json!({"partProfile": {"version": 1, "source": "ai-vision", "parts": [{"name": "ribbon", "layer": "hat-ribbon", "separate": true, "box": [190, 60, 220, 180], "anchor": [205, 60], "bone": "head", "motion": "dangle", "material": "cloth", "stiffness": 0.5, "weight": 0.5}]}});
    let swinging = held(part);
    assert_eq!(anchor(&swinging, 2), anchor(&swinging, 1));
    assert_ne!(anchor(&swinging, 3), anchor(&swinging, 1));
}

#[test]
fn her_jaw_springs_as_the_mac_works_it_out_whatever_her_frames() {
    use crate::stage::jaw_spring;
    // Worked out exactly, two sixtieths are one thirtieth on the way open.
    let (twice, once) = (jaw_spring(jaw_spring((0.0, 0.0), 0.6, 1.0 / 60.0), 0.6, 1.0 / 60.0), jaw_spring((0.0, 0.0), 0.6, 2.0 / 60.0));
    assert!((twice.0 - once.0).abs() < 1e-12 && (twice.1 - once.1).abs() < 1e-9, "{twice:?} {once:?}");
    // A long frame is 50 ms of it.
    assert_eq!(jaw_spring((0.0, 0.0), 0.6, 0.2), jaw_spring((0.0, 0.0), 0.6, 0.05));
    // It swings a little past shut, never more than 0.045, and comes to rest exactly there.
    let (mut jaw, mut lowest) = ((1.0, 0.0), 1.0f64);
    for _ in 0..240 {
        jaw = jaw_spring(jaw, 0.0, 1.0 / 60.0);
        lowest = lowest.min(jaw.0);
    }
    assert!((-0.045..0.0).contains(&lowest), "{lowest}");
    assert_eq!(jaw, (0.0, 0.0));
}

#[test]
fn a_hanging_piece_rides_its_host_s_own_triangle_not_its_cell() {
    let choker = layer("neckwear", "neckwear", None, None, [100.0, 230.0, 100.0, 20.0]);
    let gem = layer("part:0:gem", "objects", None, None, [140.0, 245.0, 20.0, 40.0]);
    let mut playback = Playback::read(&manifest(vec![choker, gem])).unwrap();
    let anchor = [153.3f32, 241.7];
    playback.layers[1].cut = Some(Cut { from: "neckwear".into(), anchor });
    playback.part_profile = Some(
        serde_json::from_value(json!({"parts": [{"name": "gem", "layer": "neckwear", "separate": false, "box": [140, 245, 160, 285],
                                                 "anchor": [153.3, 241.7], "motion": "dangle", "bone": "neck", "stiffness": 0.6, "weight": 0.5}]}))
        .unwrap(),
    );
    let mesh = Mesh::build(&playback).unwrap();
    let mut pieces = earwear::Pieces::new(&playback, &mesh);
    // The choker's triangle that holds the anchor (`RigAttachmentMesh.bind`), and the corner of
    // its cell that triangle leaves out.
    let span = mesh.spans[0].clone();
    let inside = |t: &[u32]| {
        let [a, b, c] = [0, 1, 2].map(|k| mesh.rest[t[k] as usize]);
        let side = |p: [f32; 2], q: [f32; 2]| (q[0] - p[0]) * (anchor[1] - p[1]) - (q[1] - p[1]) * (anchor[0] - p[0]);
        let s = [side(a, b), side(b, c), side(c, a)];
        s.iter().all(|&v| v >= 0.0) || s.iter().all(|&v| v <= 0.0)
    };
    let triangle = mesh.indices[span.start as usize..span.end as usize].chunks(3).find(|t| inside(t)).unwrap().to_vec();
    let [cols, _] = mesh.grids[0];
    let host = mesh.ranges[0].clone().unwrap();
    let layer = &playback.layers[0];
    let (i, j) = (((anchor[0] - layer.x) / layer.w * cols as f32) as usize, ((anchor[1] - layer.y) / layer.h * mesh.grids[0][1] as f32) as usize);
    let corners = [(i, j), (i + 1, j), (i, j + 1), (i + 1, j + 1)].map(|(i, j)| host.start + j * (cols + 1) + i);
    let left_out = corners.into_iter().find(|v| !triangle.contains(&(*v as u32))).unwrap();
    // That corner pulled down: the cell bends, but the anchor's own triangle does not move.
    let mut positions = mesh.rest.clone();
    positions[left_out][1] += 6.0;
    pieces.apply(&mut positions, &mesh, &Driver::default(), 0.0, 1.0 / 60.0, None, true);
    let gem = mesh.ranges[1].clone().unwrap();
    for v in gem {
        let (p, r) = (positions[v], mesh.rest[v]);
        assert!((p[0] - r[0]).abs() < 1e-3 && (p[1] - r[1]).abs() < 1e-3, "{v}: {p:?} from {r:?}");
    }
}

/// The figure's lean, its turn taken part after part, and its limbs' columns, against what
/// `myriad-figure`'s own runtime gives on the same inputs (`scripts/figure-oracle.ts`, run at
/// figure `75339b5`; `fixtures/figure-oracle.json`).
#[test]
fn a_standing_figures_lean_turn_and_columns_are_the_webs() {
    use crate::columns::{Column, Limb};
    use crate::figure::Bone;
    use crate::package::TorsoProfile;
    use crate::pitch::{self, Kind, Pitch, Rotation, Turn};
    let oracle: serde_json::Value = serde_json::from_str(include_str!("../../fixtures/figure-oracle.json")).unwrap();
    let near = |a: f64, b: &serde_json::Value, what: &str| {
        let b = b.as_f64().unwrap();
        assert!((a - b).abs() < 1e-6 * (1.0 + b.abs()), "{what}: {a} against {b}");
    };
    let torso = TorsoProfile { enabled: true, blend: 1.0, center_x: 150.0, radius_x: 60.0, radius_z: 45.0, yaw_follow_scale: None, neck_depth: Some(0.25) };
    let measures = pitch::Measures {
        hips: [150.0, 200.0],
        waist_y: 155.0,
        neck_base: [150.0, 100.0],
        ground_y: 400.0,
        ankles: [370.0, 372.0],
        face: (20.0, 80.0, 50.0),
        eyes: &[48.0, 50.0],
        shoulders: &[108.0, 112.0],
        chest_y: 140.0,
        standing: true,
    };
    let rest = pitch::Rest::of(measures, torso.clone());
    for (key, value) in [("chestY", rest.chest_y), ("headY", rest.head_y), ("shoulderY", rest.shoulder_y), ("ankleY", rest.ankle_y), ("focal", rest.focal), ("eyeY", rest.eye_y)] {
        near(value, &oracle["rest"][key], key);
    }
    let chest = Bone::of(0.03f64.cos(), 0.03f64.sin(), -0.03f64.sin(), 0.03f64.cos(), 2.0, -1.0);
    let (mut lean, mut turn) = (Pitch::new(rest), Turn::new(140.0, 200.0, 200.0));
    let yaw: f64 = 0.3 * 0.8;
    for (i, frame) in oracle["frames"].as_array().unwrap().iter().enumerate() {
        turn.follow(1.0 / 60.0, true);
        lean.follow(1.0 / 60.0, true, turn.hips_speed() * 0.8);
        turn.step(if i < 20 { 0.45 } else { -0.2 });
        let directed = if i < 25 { 1.0 } else { -0.6 };
        let angle = pitch::angle(directed, -0.3);
        lean.step(angle, yaw, (1.0 - yaw * yaw).sqrt(), &chest, angle - pitch::angle(directed, 0.0));
        let what = |name: &str| format!("frame {i} {name}");
        near(lean.angle, &frame["angle"], &what("angle"));
        assert_eq!(lean.active(), frame["active"] == true);
        assert_eq!(lean.thrown(), frame["thrown"] == true);
        near(lean.hips_across(), &frame["across"], &what("across"));
        near(lean.hips_down(), &frame["down"], &what("down"));
        near(lean.head_ahead(), &frame["ahead"], &what("ahead"));
        for (name, kind, x, y) in [("head", Kind::Head, 0.0, 0.0), ("neck", Kind::Neck, 145.0, 90.0), ("trunk", Kind::Trunk, 170.0, 160.0), ("hem", Kind::Trunk, 160.0, 300.0), ("foot", Kind::Trunk, 130.0, 390.0), ("arm", Kind::Arm, 100.0, 150.0), ("hand", Kind::Arm, 100.0, 195.0)] {
            let c = lean.carry_at(kind, x, y);
            for (k, v) in [c.scale, c.x, c.y].into_iter().enumerate() {
                near(v, &frame[name][k], &what(name));
            }
        }
        let travel = lean.head_travel([140.0, 30.0]);
        near(travel[0], &frame["travel"][0], &what("travel"));
        near(travel[1], &frame["travel"][1], &what("travel"));
        for (k, y) in [120.0, 170.0, 230.0].into_iter().enumerate() {
            near(turn.trunk_lag(y), &frame["trunkLag"][k], &what("trunk lag"));
        }
        near(turn.leg_lag(), &frame["legLag"], &what("leg lag"));
        near(turn.arm_lag(180.0, 100.0), &frame["armLag"], &what("arm lag"));
        near(turn.hips_speed(), &frame["hipsSpeed"], &what("hips speed"));
    }
    let lagged = Rotation::of(0.3).lagged(0.12);
    near(lagged.sine, &oracle["lagged"]["yawSine"], "lagged sine");
    near(lagged.cosine, &oracle["lagged"]["yawCosine"], "lagged cosine");

    // A leg drawn narrowing down with a strap beside its top, a shoe, an arm drawn behind her top.
    let art = |w: usize, h: usize, drawn: &dyn Fn(usize, usize) -> bool| {
        let mut pixels = vec![0u8; w * h * 4];
        for y in 0..h {
            for x in 0..w {
                if drawn(x, y) {
                    pixels[(y * w + x) * 4..][..4].copy_from_slice(&[200, 150, 120, 255]);
                }
            }
        }
        crate::split::Art { width: w, height: h, pixels }
    };
    let playback = Playback::read(&manifest_with(
        vec![layer("legwear-L", "legwear", Some("L"), None, [110.0, 200.0, 40.0, 200.0]), layer("footwear-L", "footwear", Some("L"), None, [115.0, 375.0, 30.0, 25.0]), layer("handwear-L", "handwear", Some("L"), None, [90.0, 100.0, 20.0, 100.0])],
        json!({}),
    ))
    .unwrap();
    let points = |p: &[f32]| p.chunks(2).map(|c| [c[0], c[1]]).collect::<Vec<[f32; 2]>>();
    let leg_rest = points(&[115.0, 200.0, 135.0, 210.0, 150.0, 260.0, 140.0, 330.0, 128.0, 395.0, 152.0, 395.0]);
    let leg_art = art(40, 100, &|x, y| (x >= 10 + y / 20 && x < 30 - y / 25) || (y < 15 && (34..37).contains(&x)));
    let leg = Column::bind(&playback.layers[0], &Limb::read(&playback.layers[0], Some(&leg_art)).hemmed(Some(250.0)), &leg_rest, Some((200.0, 400.0))).unwrap();
    let shoe_rest = points(&[120.0, 380.0, 130.0, 395.0, 140.0, 399.0]);
    let shoe_art = art(30, 25, &|x, _| x > 3 && x < 27);
    let shoe = Column::bind(&playback.layers[1], &Limb::read(&playback.layers[1], Some(&shoe_art)), &shoe_rest, Some((200.0, 400.0))).unwrap();
    let arm_rest = points(&[95.0, 110.0, 100.0, 150.0, 104.0, 190.0]);
    let arm_art = art(20, 100, &|x, _| x > 2 && x < 17);
    let arm = Column::bind(&playback.layers[2], &Limb::read(&playback.layers[2], Some(&arm_art)).behind(), &arm_rest, Some((200.0, 400.0))).unwrap();
    assert!(arm.whole);
    let rotation = Rotation::of(0.35);
    for (name, column, rest) in [("leg", &leg, &leg_rest), ("shoe", &shoe, &shoe_rest), ("arm", &arm, &arm_rest)] {
        for (v, r) in rest.iter().enumerate() {
            near(column.offset_x(r[0] as f64, v, &torso, &rotation, 0.9), &oracle[name]["offsets"][v], &format!("{name} {v}"));
        }
    }
    for (v, _) in leg_rest.iter().enumerate() {
        near(leg.trunk_share(v), &oracle["leg"]["trunk"][v], &format!("leg trunk {v}"));
    }
    for (k, x) in [100.0, 120.0, 160.0].into_iter().enumerate() {
        for (j, behind) in [None, Some(101.0), Some(199.0)].into_iter().enumerate() {
            near(crate::torso::figure_sleeve_offset_x(x, 7.0, &torso, &rotation, 0.9, 0.8, behind), &oracle["sleeve"][k][j], &format!("sleeve {x} {behind:?}"));
        }
    }
    for (k, x) in [100.0, 140.0, 205.0, 215.0].into_iter().enumerate() {
        near(crate::torso::offset_by([x, 0.0], &torso, &rotation, 0.9, None, 1.0), &oracle["cylinder"][k], &format!("cylinder {x}"));
    }
}

/// A leg under a skirt hands its top over to its own column by the skirt's hem; under trousers'
/// seat (the same drawing as the leg) slowly, down to a third of the way: as `myriad-figure`
/// reads them off the drawing (`legHem`, `pairHem`; `fixtures/figure-oracle.json`).
#[test]
fn a_legs_top_hands_over_by_its_skirts_hem_and_slowly_under_its_seat_as_on_the_web() {
    use crate::columns::Column;
    let oracle: serde_json::Value = serde_json::from_str(include_str!("../../fixtures/figure-oracle.json")).unwrap();
    let skin = [230u8, 190, 170];
    for (case, cover) in [("skirt", [180u8, 40, 60]), ("seat", skin)] {
        // The atlas: the two legs (40 × 100 each) and what covers them (100 × 100), side by side.
        let (width, height) = (180usize, 100usize);
        let mut rgba = vec![0u8; width * height * 4];
        for y in 0..height {
            for x in 0..width {
                let colour = match x {
                    4..36 | 44..76 => Some(skin),
                    80.. if y < 70 => Some(cover),
                    _ => None,
                };
                if let Some([r, g, b]) = colour {
                    rgba[(y * width + x) * 4..][..4].copy_from_slice(&[r, g, b, 255]);
                }
            }
        }
        let piece = |name: &str, role: &str, rect: [f32; 4], at: f32, w: f32, z: f32| {
            json!({"name": name, "role": role, "group": "body", "x": rect[0], "y": rect[1], "w": rect[2], "h": rect[3], "depth": 1, "z": z,
                   "atlas": {"x": at / 180.0, "y": 0, "w": w / 180.0, "h": 1}})
        };
        let anchors = json!({"bodyPivot": {"x": 150, "y": 200}, "neckPivot": {"x": 150, "y": 90}, "neckBottom": 100, "groundY": 400, "faceScale": 1,
                             "face": {"x0": 120, "x1": 180, "y0": 20, "y1": 80, "cx": 150, "cy": 50}});
        let layers = vec![
            piece("legwear-L", "legwear", [110.0, 200.0, 40.0, 200.0], 0.0, 40.0, 1.0),
            piece("legwear-R", "legwear", [152.0, 200.0, 40.0, 200.0], 40.0, 40.0, 1.0),
            piece("bottomwear", "bottomwear", [100.0, 180.0, 100.0, 100.0], 80.0, 100.0, 2.0),
        ];
        let playback = Playback::read(&manifest_with(layers, json!({"anchors": anchors}))).unwrap();
        let limbs = crate::columns::read(&playback, &Pixels::new(width, height, rgba.clone()));
        let (_, limb) = limbs.iter().find(|(i, _)| *i == 0).unwrap();
        let points: Vec<[f32; 2]> = (0..21).map(|i| [130.0, 200.0 + i as f32 * 10.0]).collect();
        let column = Column::bind(&playback.layers[0], limb, &points, Some((200.0, 400.0))).unwrap();
        for v in 0..points.len() {
            let expected = oracle[case][v].as_f64().unwrap();
            assert!((column.trunk_share(v) - expected).abs() < 1e-5, "{case} {v}: {} against {expected}", column.trunk_share(v));
        }
    }
}

/// Laces drawn on a standing figure's shoe in a layer of their own, held on the shoe, stand with
/// the shoe's own bones and turn as its column does under them (`standOnLimb`): where they lie on
/// it they go as the shoe does there, not sliding on it as their own box would have them.
#[test]
fn laces_on_a_standing_figures_shoe_turn_with_the_shoe_under_them() {
    use crate::figure::Body;
    let piece = |name: &str, role: &str, side: Option<&str>, rect: [f32; 4]| {
        json!({"name": name, "role": role, "group": "body", "side": side, "x": rect[0], "y": rect[1], "w": rect[2], "h": rect[3], "depth": 1, "z": 1,
               "atlas": {"x": 0, "y": 0, "w": 1.0, "h": 1.0}})
    };
    let anchors = json!({"bodyPivot": {"x": 150, "y": 180}, "neckPivot": {"x": 150, "y": 90}, "neckBottom": 100, "groundY": 390, "faceScale": 1,
                         "face": {"x0": 120, "x1": 180, "y0": 20, "y1": 80, "cx": 150, "cy": 50}});
    let layers = vec![
        layer("face", "face", None, None, [120.0, 20.0, 60.0, 60.0]),
        piece("legwear-L", "legwear", Some("L"), [110.0, 180.0, 35.0, 200.0]),
        piece("footwear-L", "footwear", Some("L"), [100.0, 350.0, 60.0, 40.0]),
        piece("laces", "objects", None, [105.0, 355.0, 30.0, 20.0]),
    ];
    let mut playback = Playback::read(&manifest_with(layers, json!({"anchors": anchors}))).unwrap();
    let rgba = [255u8; 4].repeat(64 * 64);
    playback.limbs = crate::columns::read(&playback, &Pixels::new(64, 64, rgba.clone()));
    assert!(playback.limbs.iter().any(|(i, _)| *i == 2), "the shoe is read as a limb");
    let mesh = Mesh::build(&playback).unwrap();
    let laces = mesh.ranges[3].clone().unwrap();
    let shoe = mesh.ranges[2].clone().unwrap();
    let torso = (crate::package::TorsoProfile { enabled: true, blend: 1.0, center_x: 150.0, radius_x: 60.0, radius_z: 45.0, yaw_follow_scale: None, neck_depth: Some(0.25) }, 1.0);
    let turning = crate::figure::Turning { torso: Some(&torso), yaw: 0.4, neck_bottom: 100.0, chest_y: 140.0 };
    let turned = |ride: bool| {
        let mut body = Body::new(&playback, &mesh.ranges, &mesh.rest, None).unwrap();
        if ride {
            assert!(body.ride(3, 2, &playback.layers, &playback.limbs, &mesh.rest[laces.clone()]));
        }
        body.ask_and_step(0.0, 1.0 / 60.0, |_, _| None, |p| p, Default::default(), true);
        let mut out = mesh.rest.clone();
        body.carry(&mesh.ranges, &mesh.rest, &mut out, &turning);
        // How far each lace point is from where the shoe's nearest point has gone with it.
        laces
            .clone()
            .map(|i| {
                let r = mesh.rest[i];
                let near = shoe.clone().min_by(|&a, &b| {
                    let d = |j: usize| (mesh.rest[j][0] - r[0]).hypot(mesh.rest[j][1] - r[1]);
                    d(a).total_cmp(&d(b))
                });
                let j = near.unwrap();
                let (dl, ds) = ([out[i][0] - r[0], out[i][1] - r[1]], [out[j][0] - mesh.rest[j][0], out[j][1] - mesh.rest[j][1]]);
                (dl[0] - ds[0]).hypot(dl[1] - ds[1])
            })
            .fold(0f32, f32::max)
    };
    let (apart, with) = (turned(false), turned(true));
    // (Against the shoe's nearest vertex, a cell of its grid away, not the shoe at that very point.)
    assert!(with < 3.0 && with * 5.0 < apart, "standing with the shoe: {with}; on its own box: {apart}");
}

/// Only what stands on her lower leg or shoe stands with the limb it is held on (`standOnLimb`
/// returns on `!own.standing`): a bow on her thigh or a charm on her sleeve, above her lower leg,
/// keeps riding its anchor.
#[test]
fn only_a_piece_on_her_lower_leg_stands_with_the_limb_it_is_held_on() {
    use crate::figure::Body;
    let piece = |name: &str, role: &str, side: Option<&str>, rect: [f32; 4]| {
        json!({"name": name, "role": role, "group": "body", "side": side, "x": rect[0], "y": rect[1], "w": rect[2], "h": rect[3], "depth": 1, "z": 1,
               "atlas": {"x": 0, "y": 0, "w": 1.0, "h": 1.0}})
    };
    let anchors = json!({"bodyPivot": {"x": 150, "y": 180}, "neckPivot": {"x": 150, "y": 90}, "neckBottom": 100, "groundY": 390, "faceScale": 1,
                         "face": {"x0": 120, "x1": 180, "y0": 20, "y1": 80, "cx": 150, "cy": 50}});
    let layers = vec![
        layer("face", "face", None, None, [120.0, 20.0, 60.0, 60.0]),
        piece("legwear-L", "legwear", Some("L"), [110.0, 180.0, 35.0, 200.0]),
        piece("footwear-L", "footwear", Some("L"), [100.0, 350.0, 60.0, 40.0]),
        piece("handwear-R", "handwear", Some("R"), [190.0, 100.0, 30.0, 120.0]),
        piece("laces", "objects", None, [105.0, 355.0, 30.0, 20.0]),
        piece("bow", "objects", None, [115.0, 190.0, 20.0, 20.0]),
        piece("charm", "objects", None, [195.0, 150.0, 10.0, 10.0]),
        piece("chain", "neckwear", None, [105.0, 360.0, 20.0, 10.0]),
        piece("tag", "objects", None, [140.0, 355.0, 10.0, 25.0]),
    ];
    let mut playback = Playback::read(&manifest_with(layers, json!({"anchors": anchors}))).unwrap();
    // (A tag on her shoe that hangs on its own: `bindHangingPhysics`.)
    playback.part_profile = Some(
        serde_json::from_value(json!({"parts": [{"name": "tag", "layer": "tag", "separate": true, "box": [140, 355, 150, 380],
                                                 "anchor": [145, 357], "motion": "dangle", "stiffness": 0.5, "weight": 0.5}]}))
        .unwrap(),
    );
    playback.limbs = crate::columns::read(&playback, &Pixels::new(64, 64, [255u8; 4].repeat(64 * 64)));
    // Held rigid where it lies as anything else is, standing or not (`bindLayerAttachments`), and so given to the
    // stage to stand with its limb (`standOnLimb`).
    let held = crate::attach::bind_all(&playback, &Pixels::new(64, 64, [255u8; 4].repeat(64 * 64)), &std::collections::HashMap::new());
    let host = |layer: usize| {
        held.iter().find(|(l, _)| *l == layer).and_then(|(_, h)| match h {
            crate::attach::Held::Rigid(hold) => Some(hold.host),
            crate::attach::Held::Bridge { .. } => None,
        })
    };
    assert_eq!(host(4), Some(2), "laces held by her shoe");
    assert!(host(5).is_some(), "a bow held on her thigh");
    assert_eq!(host(8), Some(2), "a tag held by her shoe");
    playback.attachments = held;
    let mesh = Mesh::build(&playback).unwrap();
    // Her stage stands the laces with her shoe, and the bow still rides its anchor.
    let stage = crate::stage::Stage::new(&playback, &mesh, None);
    assert!(!stage.rides_anchor(4) && stage.stands_with_limb(4), "laces stand with her shoe");
    assert!(stage.rides_anchor(5) && !stage.stands_with_limb(5), "a bow rides its anchor");
    // What hangs from her shoe swings from where it is held instead (`standOnLimb` passes over `earwearPhysics`).
    assert!(stage.rides_anchor(8) && !stage.stands_with_limb(8), "a tag hangs from its anchor");
    let mut body = Body::new(&playback, &mesh.ranges, &mesh.rest, None).unwrap();
    let mut ride = |rider: usize, host: usize| body.ride(rider, host, &playback.layers, &playback.limbs, &mesh.rest[mesh.ranges[rider].clone().unwrap()]);
    assert!(!ride(5, 1), "a bow on her thigh");
    assert!(!ride(6, 3), "a charm on her sleeve");
    assert!(!ride(7, 2), "what hangs from her neck, however low");
    assert!(ride(4, 2), "laces on her shoe");
}

/// The tails a layer of rear hair is tied in (docs/format.md §5.3.8) are read within their limits only, wherever they lie;
/// on a layer they do nothing for, all the same.
#[test]
fn a_layers_tails_are_read_within_their_limits_only() {
    let one = json!({"tie": [50, 140], "tip": [50, 240], "width": 60});
    let with = |key: &str, value: serde_json::Value| {
        let mut tail = one.clone();
        tail[key] = value;
        json!([tail])
    };
    let read = |role: &str, tails: &serde_json::Value| {
        let mut hair = layer("hair", role, None, None, [10.0, 60.0, 280.0, 260.0]);
        hair["tails"] = tails.clone();
        Playback::read(&manifest(vec![hair]))
    };
    let count = |n: usize| serde_json::Value::Array(vec![one.clone(); n]);
    let bad = [
        json!(null), json!({}), json!([]), count(9), json!([null]), json!([[]]), json!([{}]), json!([[[50, 140], [50, 240], 60]]),
        with("tie", json!([16_385, 140])), with("tip", json!([50, -16_385])), with("width", json!(16_385)),
        with("tie", json!([null, 140])), with("tie", json!([50])), with("tie", json!([50, 140, 0])), with("tip", json!({"x": 50, "y": 240})),
        with("tip", json!([50, 140])), with("tip", json!([50.9, 140])), with("tip", json!([50, 1e200])), with("width", json!(1e200)),
        json!([{"tie": [0, 0], "tip": [0, 1e-200], "width": 60}]), with("width", json!(0)), with("width", json!(0.999)), with("width", json!(-60)), with("width", json!("60")), with("width", json!(null)),
    ];
    for role in ["back-hair", "face"] {
        for tails in [count(1), count(8), with("tie", json!([-16_384, 16_384])), json!([{"tie": [50, 140], "tip": [51, 140], "width": 1}]), with("name", json!("left"))] {
            assert!(read(role, &tails).is_ok(), "{role}: {tails}");
        }
        for tails in &bad {
            assert!(read(role, tails).is_err(), "{role}: {tails}");
        }
    }
}

/// What no package may hold is not bent, and nothing is looked for without end.
#[test]
fn a_tail_of_no_size_or_beyond_measure_is_left_out() {
    use crate::hair_tails::HairTails;
    use crate::package::Tail;
    let rest: Vec<[f32; 2]> = (0..150).map(|i| [10.0 + (i % 15) as f32 * 20.0, 60.0 + (i / 15) as f32 * 20.0]).collect();
    let tail = |tie: [f64; 2], tip: [f64; 2], width: f64| Tail { tie, tip, width };
    let none = [
        tail([0.0, 0.0], [0.0, 1e-200], 60.0),
        tail([50.0, 140.0], [50.0, 140.0], 60.0),
        tail([50.0, 140.0], [50.0, 240.0], 5e-324),
        tail([50.0, 140.0], [50.0, 240.0], f64::NAN),
        tail([50.0, 140.0], [50.0, 1e200], 60.0),
        tail([50.0, -1e200], [50.0, 240.0], 60.0),
        tail([1e200, 140.0], [1e200, 240.0], 60.0),
    ];
    for tail in none {
        assert!(HairTails::bind(&rest, &[tail], None).is_none(), "{tail:?}");
    }
    let mut wide = HairTails::bind(&rest, &[tail([50.0, 140.0], [50.0, 240.0], 1e200)], None).expect("hair in its reach");
    wide.step(0.0, 0.1, true);
    wide.step(1.0, 0.1, true);
    let mut bent = rest.clone();
    wide.bend(&rest, &rest, &mut bent, 1.0);
    assert!(bent.iter().flatten().all(|v| v.is_finite()));
    // Of four vertices to read her turn by, two lie nowhere: it is left out.
    let torn = [[50.0, 200.0], [60.0, 220.0], [f32::NAN, 0.0], [f32::NAN, 0.0]];
    assert!(HairTails::bind(&torn, &[tail([50.0, 140.0], [50.0, 240.0], 60.0)], None).is_none());
}

/// Twin tails swing looser than hair from the crown: the figure's own cases
/// (`hairPhysics.test.ts`, myriad-figure dde13fa).
#[test]
fn a_pair_of_twin_tails_swings_looser_and_nothing_else_does() {
    use crate::hair::rear_strand_characters;
    use crate::package::{Span, Strand};
    let face: Span = serde_json::from_value(json!({"x0": 350, "x1": 710, "y0": 215, "y1": 600})).unwrap();
    let strand = |x: f64, root_y: f64| Strand { x, root_y, tip_y: root_y + 300.0 };
    let crown = [strand(366.0, 177.0), strand(492.0, 79.0), strand(876.0, 248.0)];
    let tails = [strand(243.0, 444.0), strand(999.0, 420.0)];
    let tuned = rear_strand_characters(&[tails[0], crown[0], crown[1], crown[2], tails[1]], &face);
    for tail in [tuned[0], tuned[4]] {
        let (frequency, damping) = tail.expect("a twin tail");
        assert!(damping < 0.5 && frequency < 1.0);
    }
    assert_eq!(&tuned[1..4], &[None, None, None]);
    // One side alone is a braid.
    assert_eq!(rear_strand_characters(&[tails[0], crown[0], crown[1], crown[2]], &face), vec![None; 4]);
    // Rooted below the chin: hair spreading out, not tails.
    assert_eq!(rear_strand_characters(&[strand(59.0, 841.0), crown[0], crown[1], crown[2], strand(1086.0, 900.0)], &face), vec![None; 5]);
    // Rooted at heights too far apart to be a pair.
    assert_eq!(rear_strand_characters(&[strand(120.0, 380.0), strand(963.0, 588.0)], &face), vec![None; 2]);
}

/// The stage alone, given `driver` each frame (no driving of its own): every frame's pose and
/// positions at 60 frames a second up to `seconds`.
pub(crate) fn staged(playback: &Playback, atlas: Option<&Atlas>, driver: &Driver, seconds: f64) -> (Pose, Vec<[f32; 2]>) {
    let mesh = Mesh::build(playback).unwrap();
    let mut stage = Stage::new(playback, &mesh, atlas);
    let (mut t, mut last) = (0.0, None::<f64>);
    loop {
        let elapsed = last.map_or(0.0, |l| t - l);
        last = Some(t);
        let frame = StageFrame::new(t, elapsed, driver);
        let pose = stage.step(playback, &mesh, &frame);
        if t >= seconds {
            return (pose, stage.positions().to_vec());
        }
        t = (t + 1.0 / 60.0).min(seconds);
    }
}

/// What the stage draws with, one test at a time (two devices at once can stop dead in some
/// drivers' own locks).
pub(crate) fn gpu() -> Option<(std::sync::MutexGuard<'static, ()>, wgpu::Device, wgpu::Queue)> {
    static ONE_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let guard = ONE_AT_A_TIME.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let instance = if cfg!(windows) {
        wgpu::Instance::new(wgpu::InstanceDescriptor { backends: wgpu::Backends::DX12, ..wgpu::InstanceDescriptor::new_without_display_handle() })
    } else {
        wgpu::Instance::default()
    };
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())).ok()?;
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor { required_limits: Renderer::limits(&adapter), ..Default::default() })).ok()?;
    Some((guard, device, queue))
}

#[test]
fn the_stage_given_a_driver_settles_her_where_it_says() {
    let playback = sample();
    let mut driver = Driver::default();
    driver[Key::angleX] = 0.6;
    driver[Key::eyeOpenL] = 1.0;
    driver[Key::eyeOpenR] = 1.0;
    let (still, rest) = staged(&playback, None, &Driver::default(), 1.0);
    let (turned, moved) = staged(&playback, None, &driver, 1.0);
    assert_eq!(still.layers.len(), playback.layers.len());
    assert_eq!(rest.len(), moved.len());
    // Her head turned, her face's vertices are not where they rest.
    assert!(rest.iter().zip(&moved).any(|(a, b)| (a[0] - b[0]).abs() > 1.0), "{:?}", turned.bend);
}

/// Draws a one-layer rig off screen from the stage and reads the pixels back, where this machine
/// has a GPU (where it has none, says so and passes).
#[test]
fn the_stage_is_drawn_premultiplied_and_centred() {
    let Some((_one_at_a_time, device, queue)) = gpu() else {
        // CI sets this, so a GPU it cannot find fails instead of passing unseen.
        assert!(std::env::var_os("MYRIAD_REQUIRE_GPU").is_none(), "MYRIAD_REQUIRE_GPU is set and no GPU adapter was found");
        eprintln!("no GPU here; skipped");
        return;
    };
    let playback = Playback::read(&manifest(vec![layer("face", "face", None, None, [0.0, 0.0, 300.0, 400.0])])).unwrap();
    let rig = Rig { playback, atlas: Atlas::decode(&png_bytes(4, 4, [0, 255, 0, 255])).unwrap() };
    let mut renderer = Renderer::new(&device, &queue, ATLAS_FORMAT, &rig, &Mesh::build(&rig.playback).unwrap()).unwrap();
    let (w, h) = (64u32, 32u32);
    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: ATLAS_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let (pose, positions) = staged(&rig.playback, None, &Driver::default(), 0.0);
    renderer.draw(&device, &queue, &target.create_view(&Default::default()), (w, h), &pose, &positions);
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
    let at = |x: u32, y: u32| data[(y * row + x * 4) as usize..][..4].to_vec();
    // 3:4 in 64×32 is 24 px wide, centred: transparent at the sides, green in the middle.
    assert_eq!(at(32, 16), [0, 255, 0, 255]);
    assert_eq!(at(2, 16), [0, 0, 0, 0]);
    assert_eq!(at(61, 16), [0, 0, 0, 0]);
}

/// A layer seen from behind her face is hidden where her face is and whole past it, in front of her face or not by its
/// place; one a cloth is lifted off without the cloth in both (`drawBehindFace` reads its own picture), not from the atlas.
#[test]
fn a_layer_a_cloth_is_lifted_off_is_drawn_behind_her_face_without_it() {
    let Some((_one_at_a_time, device, queue)) = gpu() else {
        assert!(std::env::var_os("MYRIAD_REQUIRE_GPU").is_none(), "MYRIAD_REQUIRE_GPU is set and no GPU adapter was found");
        eprintln!("no GPU here; skipped");
        return;
    };
    // Her face on the left, her top over its right half and past it; the atlas green, the top's own picture red.
    let face = layer("face", "face", None, None, [0.0, 0.0, 150.0, 400.0]);
    let top = layer("top", "topwear", None, None, [80.0, 0.0, 220.0, 400.0]);
    let playback = Playback::read(&manifest(vec![face, top])).unwrap();
    let rig = Rig { playback, atlas: Atlas::decode(&png_bytes(4, 4, [0, 255, 0, 255])).unwrap() };
    let mut renderer = Renderer::new(&device, &queue, ATLAS_FORMAT, &rig, &Mesh::build(&rig.playback).unwrap()).unwrap();
    let (w, h) = (30u32, 40u32);
    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: ATLAS_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let (mut pose, positions) = staged(&rig.playback, None, &Driver::default(), 0.0);
    let red = crate::arm3d::picture::Tex { premultiplied: true, ..crate::arm3d::picture::Tex::new([255, 0, 0, 255].repeat(16), 4, 4, true) };
    pose.worn = vec![(1, red)];
    let mut drawn = |face: f32, behind: Vec<(usize, f32)>| {
        pose.behind = behind;
        pose.layers[0][0] = face;
        renderer.draw(&device, &queue, &target.create_view(&Default::default()), (w, h), &pose, &positions);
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
        [7, 12, 22].map(|x: u32| data[(20 * row + x * 4) as usize..][..4].to_vec())
    };
    let (red, green) = (vec![255, 0, 0, 255], vec![0, 255, 0, 255]);
    // In its own place it is over her face; seen from behind it, hidden by it, and past it as it was.
    assert_eq!(drawn(1.0, Vec::new()), [green.clone(), red.clone(), red.clone()]);
    assert_eq!(drawn(1.0, vec![(1, 1.0)]), [green.clone(), green.clone(), red.clone()]);
    // A share, as an older pose has it, is the same.
    assert_eq!(drawn(1.0, vec![(1, 0.5)]), [green.clone(), green, red.clone()]);
    // Her face too faint to hide anything, or gone: drawn whole, as if it were not behind her face.
    for face in [0.03, 0.0] {
        let seen = drawn(face, vec![(1, 1.0)]);
        assert_eq!(seen[1..], [red.clone(), red.clone()]);
        assert_eq!(seen, drawn(face, Vec::new()));
    }
}

/// The atlas on the GPU is the package's own size, as the reference player's is: what is laid below it at load (her painted mouth's block here) is drawn from pictures of its own, and
/// the rest is read where it is, its levels made from that size.
#[test]
fn the_atlas_on_the_gpu_is_the_packages_own_size_and_her_painted_mouth_its_own_picture() {
    let Some((_one_at_a_time, device, queue)) = gpu() else {
        assert!(std::env::var_os("MYRIAD_REQUIRE_GPU").is_none(), "MYRIAD_REQUIRE_GPU is set and no GPU adapter was found");
        eprintln!("no GPU here; skipped");
        return;
    };
    // Her skirt down to the atlas's last row, red above its middle and blue below; her face; her shut mouth, and
    // the open one made up at import, so that hers is painted (on rows added below the atlas at load).
    let skirt = |_: f32, y: f32| if y < 140.0 + 125.0 { [220, 30, 30, 255] } else { [30, 30, 220, 255] };
    let skin = |_: f32, _: f32| SKIN;
    let lips = |x: f32, y: f32| if (31.0..41.0).contains(&x) && (32.0..36.0).contains(&y) { [150, 40, 60, 255] } else { [0, 0, 0, 0] };
    let layers: [Painted; 4] = [
        ("face", "face", [0.0, 0.0, 60.0, 60.0], 100, &skin),
        ("skirt", "bottomwear", [150.0, 140.0, 100.0, 254.0], 0, &skirt),
        ("mouth-close", "mouth", [30.0, 30.0, 12.0, 8.0], 170, &lips),
        ("mouth-open", "mouth", [30.0, 30.0, 12.0, 8.0], 190, &lips),
    ];
    let (manifest, rgba) = painted_package(&layers);
    let mut m: serde_json::Value = serde_json::from_slice(&manifest).unwrap();
    let ls = m["anime25dPlayback"]["layers"].as_array_mut().unwrap();
    for l in ls.iter_mut() {
        l["group"] = json!(if l["role"] == "bottomwear" { "body" } else { "head" });
    }
    ls[2]["fade"] = json!("mouthClose");
    (ls[3]["fade"], ls[3]["synthetic"]) = (json!("mouthOpen"), json!(true));
    for l in ls.iter_mut() {
        l["atlas"]["h"] = json!(l["h"].as_f64().unwrap() / 254.0);
    }
    let rig = Rig::read(&serde_json::to_vec(&m).unwrap(), &png_of(256, 254, &rgba[..256 * 254 * 4])).unwrap();
    let playback = &rig.playback;
    let mouth = playback.continuous_mouth.as_ref().expect("her mouth is painted");
    assert_eq!(playback.atlas_read_height, Some(254));
    assert!(rig.atlas.height > 254, "the block is laid below the atlas: {}", rig.atlas.height);
    // Nothing but her painted mouth is read below the package's rows; her skirt reaches down to them.
    assert_eq!(crate::render::past_rows(playback, rig.atlas.height, 254), Vec::<usize>::new());
    let skirt_at = playback.layers.iter().position(|l| l.name == "skirt").unwrap();
    assert_eq!(crate::render::past_rows(playback, rig.atlas.height, 238), vec![skirt_at]);
    // Only the package's rows go on the GPU, unless a layer reaches below them: then all of them.
    assert_eq!(crate::render::upload_rows(playback, rig.atlas.height, 254), 254);
    assert_eq!(crate::render::upload_rows(playback, rig.atlas.height, 238), rig.atlas.height);
    assert_eq!(playback.atlas_rows, Some((rig.atlas.height as usize, 254)), "as her mesh has them");

    let mut renderer = Renderer::new(&device, &queue, ATLAS_FORMAT, &rig, &Mesh::build(playback).unwrap()).unwrap();
    assert_eq!(renderer.atlas_size(), (256, 254, crate::package::level_count(256, 254)), "the package's own size, its levels made from it");
    let (w, h) = (300u32, 400u32);
    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: ATLAS_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let mut open = Driver::default();
    open[Key::mouthOpen] = 1.0;
    let (pose, positions) = staged(playback, Some(&rig.atlas), &open, 1.0);
    assert!(pose.mouth.is_some() && pose.layers[mouth.layer][0] > 0.5, "her mouth is open: {:?}", pose.layers[mouth.layer]);
    renderer.draw(&device, &queue, &target.create_view(&Default::default()), (w, h), &pose, &positions);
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
    let at = |x: u32, y: u32| data[(y * row + x * 4) as usize..][..4].to_vec();
    // Her skirt read where it is: blue just below its middle (read through all the atlas's rows, it would be red),
    // red above.
    let (below, above) = (at(200, 140 + 130), at(200, 140 + 118));
    assert!(below[2] > 200 && below[0] < 60, "{below:?}");
    assert!(above[0] > 200 && above[2] < 60, "{above:?}");
    // Down to its last row, on the atlas's last: blue and whole, as the package has it. (Drawn as large as she is, every
    // pixel is read at the middle of its texel: what lies below is not blended in either way, so this does not tell the
    // last row clamped from rows read below it; `upload_rows` above keeps a layer reaching there off the cropped atlas.)
    let bottom = (300..400).rev().find(|&y| at(200, y)[3] > 0).unwrap();
    assert!(bottom >= 140 + 248, "drawn down to {bottom}");
    assert_eq!(at(200, bottom), [30, 30, 220, 255]);
    // Her open mouth drawn from its picture over her skin: pinker than her skin.
    let mouth_px = at(36, 34);
    let skin_px = at(10, 10);
    assert!((mouth_px[1] as i32) < skin_px[1] as i32 - 50, "mouth {mouth_px:?}, skin {skin_px:?}");
}

/// A piece cut out of a layer it shared is drawn from a picture of its own, read as it is however small she is drawn,
/// as the web gives it one without levels (`createCutTexture`), not from the atlas's blurred levels.
#[test]
fn a_piece_cut_out_of_a_layer_is_drawn_from_its_own_picture_without_levels() {
    let Some((_one_at_a_time, device, queue)) = gpu() else {
        assert!(std::env::var_os("MYRIAD_REQUIRE_GPU").is_none(), "MYRIAD_REQUIRE_GPU is set and no GPU adapter was found");
        eprintln!("no GPU here; skipped");
        return;
    };
    // Her face in a corner, green; the piece below it, drawn in half-clear stripes two atlas pixels wide, red and blue,
    // with the atlas two and a half times as fine as her canvas.
    let mut face = layer("face", "face", None, None, [0.0, 0.0, 10.0, 10.0]);
    face["atlas"] = json!({"x": 0.75, "y": 0.0, "w": 0.0625, "h": 0.0625});
    let mut gem = layer("part:0:gem", "objects", None, None, [100.0, 100.0, 100.0, 200.0]);
    gem["atlas"] = json!({"x": 0.0, "y": 0.0, "w": 0.5, "h": 1.0});
    let mut playback = Playback::read(&manifest(vec![face, gem])).unwrap();
    playback.layers[1].cut = Some(Cut { from: "face".into(), anchor: [150.0, 100.0] });
    let size = 512usize;
    let mut base = vec![0u8; size * size * 4];
    for y in 0..size {
        for x in 0..size {
            let p = if x >= 384 { [0, 255, 0, 255] } else if (x / 2) % 2 == 0 { [128, 0, 0, 128] } else { [0, 0, 128, 128] };
            base[(y * size + x) * 4..][..4].copy_from_slice(&p);
        }
    }
    let rig = Rig { playback, atlas: Atlas::with_mips(size as u32, size as u32, base) };
    let mut renderer = Renderer::new(&device, &queue, ATLAS_FORMAT, &rig, &Mesh::build(&rig.playback).unwrap()).unwrap();
    // A quarter of her canvas: some ten atlas pixels to each of hers.
    let (w, h) = (75u32, 100u32);
    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: ATLAS_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let (pose, positions) = staged(&rig.playback, None, &Driver::default(), 0.0);
    renderer.draw(&device, &queue, &target.create_view(&Default::default()), (w, h), &pose, &positions);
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
    // Inside the piece (canvas 100..200 × 100..300, here 25..50 × 25..75).
    let inside: Vec<[u8; 4]> = (30..70).flat_map(|y| (28..47).map(move |x| (x, y))).map(|(x, y)| data[(y * row + x * 4) as usize..][..4].try_into().unwrap()).collect();
    // Read from its own picture, many of her pixels land on one stripe: mostly red or mostly blue, half clear,
    // premultiplied once. The atlas's levels would make every one of them purple.
    let stripe = inside.iter().filter(|p| p[0].abs_diff(p[2]) > 100).count();
    assert!(stripe * 5 > inside.len(), "{stripe} of {} mostly red or mostly blue: {:?}", inside.len(), &inside[..8]);
    assert!(inside.iter().all(|p| p[3].abs_diff(128) <= 1 && p[1] == 0), "{:?}", inside.iter().find(|p| p[3].abs_diff(128) > 1 || p[1] != 0));
    let reddest = inside.iter().map(|p| p[0]).max().unwrap();
    assert!(reddest.abs_diff(128) <= 1, "premultiplied once: {reddest}");
}

#[test]
fn a_cloth_is_cut_from_her_top_but_not_its_lining_or_a_piece_cut_out_of_a_layer() {
    let layers = vec![
        layer("topwear", "topwear", None, None, [0.0, 70.0, 100.0, 130.0]),
        layer("topwear-lining", "topwear", None, None, [0.0, 70.0, 100.0, 130.0]),
        layer("topwear-2", "topwear", None, None, [0.0, 70.0, 100.0, 130.0]),
        layer("face", "face", None, None, [0.0, 0.0, 300.0, 400.0]),
    ];
    let mut playback = Playback::read(&manifest(layers)).unwrap();
    playback.layers[2].cut = Some(crate::package::Cut { from: "topwear".into(), anchor: [50.0, 100.0] });
    let hosts: Vec<bool> = playback.layers.iter().map(crate::arm3d::side::cloth_host).collect();
    assert_eq!(hosts, [true, false, false, false]);
}

/// A layer of hair bound to its strands as the reference player binds it (`bindHair`, `fixtures/hair-oracle.json`): a
/// side lock, a lock of two strands and her back hair of five, back hair with a stray end among longer strands, with one
/// just too long to be one, and short all over, and locks whose far hair lies past every strand's reach,
/// to the bit; and the front locks held at her hairline (`bindHairSurface`): along their roots (under hair far from
/// every strand, the nearest one's, even weighed a little on two), or at a rectangle, in its corners as along its sides;
/// one held nowhere has no pin at all; and where it is put when swung inside out (`constrain`).
#[test]
fn hair_is_bound_to_its_strands_to_the_bit_as_the_web_binds_it() {
    let oracle: serde_json::Value = serde_json::from_str(include_str!("../../fixtures/hair-oracle.json")).unwrap();
    let shells = oracle["shells"].as_array().unwrap();
    assert_eq!(shells.iter().map(|s| s["layers"].as_array().unwrap().len()).collect::<Vec<_>>(), [13, 2]);
    let bits = |v: &serde_json::Value| -> Vec<u32> { v.as_array().unwrap().iter().map(|x| (x.as_f64().unwrap() as f32).to_bits()).collect() };
    let own = |v: &[f32]| v.iter().map(|w| w.to_bits()).collect::<Vec<_>>();
    let mut unheld = Vec::new();
    for shell in shells {
        let cases = shell["layers"].as_array().unwrap();
        // Her shell as the oracle gave it, its hairline pin on: along her locks' roots, or at a rectangle.
        let layers = cases.iter().map(|c| c["layer"].clone()).collect();
        // (With a torso, which a playback's shell has: binding her hair does not read it.)
        let mut profile = shell["shellProfile"].clone();
        profile["torso"] = json!({"enabled": false, "blend": 0, "centerX": 0, "radiusX": 1, "radiusZ": 1});
        // (The first names no pin mode, which the web's shell reads as its source's, `strand-roots` for one derived
        // from her anchors; a package names it, or is none.)
        let pin = &mut profile["hair"]["hairlinePin"];
        if pin.get("mode").is_none() {
            assert_eq!(shell["shellProfile"]["source"], "anchor-derived");
            pin["mode"] = json!("strand-roots");
        }
        let playback = Playback::read(&manifest_with(layers, json!({"shellProfile": profile}))).unwrap();
        let mesh = Mesh::build(&playback).unwrap();
        let hair = crate::hair::Hair::new(&playback, &mesh);
        for (i, case) in cases.iter().enumerate() {
            let name = case["layer"]["name"].as_str().unwrap();
            let range = mesh.ranges[i].clone().unwrap();
            let rest: Vec<u32> = mesh.rest[range.clone()].iter().flatten().map(|v| v.to_bits()).collect();
            assert_eq!(rest, bits(&case["rest"]), "{name}: its vertices");
            let (weights, along) = hair.bound(&range).unwrap();
            let (pins, mobility) = hair.held(&range).unwrap();
            assert_eq!(own(weights), bits(&case["weights"]), "{name}: weights");
            assert_eq!(own(along), bits(&case["along"]), "{name}: along");
            // A front lock held at her hairline, partly a little below it: what is left to move is `along * (1 - pin)`,
            // rounded once. One held nowhere has no pin (not a pin of nothing, nor one holding all of it).
            assert!(case["layer"]["role"] == "front-hair" || case["pins"].is_null(), "{name}: held only as a front lock");
            if case["layer"]["role"] == "front-hair" && case["pins"].is_null() {
                unheld.push(name);
            }
            assert_eq!(pins.map(own), (!case["pins"].is_null()).then(|| bits(&case["pins"])), "{name}: pins");
            assert_eq!(own(mobility), bits(&case["mobility"]), "{name}: mobility");
            let points = |v: &serde_json::Value| -> Vec<[f32; 2]> {
                let n: Vec<f32> = v.as_array().unwrap().iter().map(|x| x.as_f64().unwrap() as f32).collect();
                n.chunks(2).map(|p| [p[0], p[1]]).collect()
            };
            let settled = hair.settled(&range, points(&case["swung"]), &points(&case["rest"])).unwrap();
            assert_eq!(own(settled.as_flattened()), bits(&case["settled"]), "{name}: turned back from inside out");
        }
    }
    // Every other front lock is held: the oracle's pin is on.
    assert_eq!(unheld, ["front-hair-8", "front-hair-9"]);
}

#[test]
fn every_driver_key_rests_and_ranges_as_the_driver_manifest_says() {
    // docs/driver.json is the TypeScript driver written out (driverManifest()); this player keeps some fields under
    // their version 1 keys, which the manifest gives as `poseV1Key`. A key is matched on those first, and on a name
    // only among the fields that keep their name, so a version 1 key equal to another field's name cannot mismatch.
    let manifest: serde_json::Value = serde_json::from_str(include_str!("../../../docs/driver.json")).unwrap();
    let numbers = manifest["numbers"].as_array().unwrap();
    let mut matched = std::collections::HashSet::new();
    for key in driver::Key::ALL {
        let name = format!("{key:?}");
        let field = numbers
            .iter()
            .find(|field| field["poseV1Key"].as_str() == Some(&name))
            .or_else(|| numbers.iter().find(|field| field.get("poseV1Key").is_none() && field["name"].as_str() == Some(&name)))
            .unwrap_or_else(|| panic!("{name} is not in docs/driver.json"));
        let read = |what: &str| field[what].as_f64().unwrap();
        assert_eq!(key.rest(), read("rest"), "{name} rest");
        assert_eq!(key.range(), (read("min"), read("max")), "{name} range");
        matched.insert(field["name"].as_str().unwrap());
    }
    // And the other way: every number in it is one key here, so it is the whole list (docs/engine-export.md §3).
    assert_eq!(matched.len(), numbers.len(), "docs/driver.json has numbers this player has no key for");
}

#[test]
fn a_drawn_gesture_arm_is_lifted_to_the_bit_as_the_web_lifts_it() {
    // rust/fixtures/gesture-lift-oracle.json: what the TypeScript presenter (`Anime25DArmVariants`) wrote into each
    // arm's `deformed` (its vertices as they rest, lifted) at each time: a hand on her chest lifted from her left
    // shoulder (her drawn arm's top), a wave on her right moved whole; raised at 1 s, put down at 3 s, raised again at 5 s
    // and put down on the way up (down from where it was). Its weights are a
    // `Float32Array`'s and each vertex is rounded once, `Math.fround(rest + shift * weight)`: weights kept as f64, or the
    // shift rounded before it is added, miss on some vertices by a bit.
    let oracle: serde_json::Value = serde_json::from_str(include_str!("../../fixtures/gesture-lift-oracle.json")).unwrap();
    let f32s = |v: &serde_json::Value| v.as_array().unwrap().iter().map(|x| x.as_f64().unwrap() as f32).collect::<Vec<f32>>();
    let (mut layers, mut rest, mut ranges) = (Vec::new(), Vec::new(), Vec::new());
    for l in oracle["layers"].as_array().unwrap() {
        let points = f32s(&l["rest"]);
        let mut entry = layer(l["name"].as_str().unwrap(), l["role"].as_str().unwrap(), l["side"].as_str(), None, [0.0, 0.0, 10.0, 10.0]);
        if !l["armVariant"].is_null() {
            entry["fade"] = json!("armVariant");
            entry["armVariant"] = l["armVariant"].clone();
        }
        layers.push(entry);
        ranges.push(Some(rest.len()..rest.len() + points.len() / 2));
        rest.extend(points.chunks(2).map(|p| [p[0], p[1]]));
    }
    let mut m: serde_json::Value = serde_json::from_slice(&manifest(layers)).unwrap();
    m["anime25dPlayback"]["pixelCanvas"]["height"] = oracle["canvasHeight"].clone();
    let playback = Playback::read(&serde_json::to_vec(&m).unwrap()).unwrap();
    let names: Vec<&str> = playback.layers.iter().map(|l| l.name.as_str()).collect();
    let (mut up, down) = (Driver::default(), Driver::default());
    up[crate::driver::Key::handChestL] = 1.0;
    up[crate::driver::Key::handWaveR] = 1.0;
    // Held on what it rides, it is lifted as it rests; not, where it is drawn (here where it rests): alike.
    for carried in [true, false] {
        let mut gestures = crate::gesture::Gestures::new(&playback, &ranges, &rest, &[None, None], |_| carried);
        let (mut lifted, mut wrong) = (rest.clone(), 0);
        for frame in oracle["frames"].as_array().unwrap() {
            let t = frame["t"].as_f64().unwrap();
            gestures.follow(if frame["raised"] == true { &up } else { &down }, &[None, None]);
            gestures.step(t, [true, true]);
            if carried {
                gestures.lift_rest(t, &ranges, &rest, &mut lifted);
            } else {
                lifted.clone_from(&rest);
                gestures.apply_lift(t, &ranges, &mut lifted);
            }
            for (name, want) in frame["lifted"].as_object().unwrap() {
                let at = ranges[names.iter().position(|n| n == name).unwrap()].clone().unwrap();
                let want = f32s(want);
                for (k, p) in lifted[at].iter().enumerate() {
                    assert_eq!(p[0], want[2 * k], "carried {carried}, at {t} s, {name} vertex {k} x");
                    wrong += usize::from(p[1].to_bits() != want[2 * k + 1].to_bits());
                }
            }
        }
        assert_eq!(wrong, 0, "carried {carried}: vertices off the web's");
    }
}

#[test]
fn gesture_arm_with_arm_variant_fade_is_a_rigid_attachment() {
    assert_eq!(crate::semantics::resolved("arm-variant", "arm-variant", Some("head")), ("arm-variant".into(), Some("body".into())));
    assert_eq!(crate::semantics::resolved("arm-variant-hand", "arm-variant-hand", Some("body")), ("arm-variant-hand".into(), Some("head".into())));
    let mut entry = layer("arm-wave-L", "arm-variant", Some("L"), Some("armVariant"), [10.0, 20.0, 30.0, 40.0]);
    entry["mount"] = json!("torso");
    let mut unmounted = layer("arm-point-L", "arm-variant", Some("L"), Some("armVariant"), [10.0, 20.0, 30.0, 40.0]);
    unmounted["group"] = json!("head");
    let mut wrong_fade = layer("arm-blink", "arm-variant", Some("L"), Some("eyeOpen"), [10.0, 20.0, 30.0, 40.0]);
    wrong_fade["mount"] = json!("torso");
    let mut empty_fade_phys = layer("arm-empty", "arm-variant", Some("L"), Some(""), [10.0, 20.0, 30.0, 40.0]);
    empty_fade_phys["phys"] = json!("");
    let mut non_rigid_role = layer("top", "topwear", None, Some("armVariant"), [0.0, 70.0, 100.0, 130.0]);
    non_rigid_role["mount"] = json!("neck");
    let mut hair_phys = layer("arm-sway", "arm-variant", Some("L"), Some("armVariant"), [10.0, 20.0, 30.0, 40.0]);
    hair_phys["phys"] = json!("hair");
    let topwear = layer("topwear", "topwear", None, None, [0.0, 70.0, 100.0, 130.0]);
    let face = layer("face", "face", None, None, [0.0, 0.0, 300.0, 400.0]);
    let mut playback = Playback::read(&manifest(vec![face, topwear, entry, unmounted, wrong_fade, empty_fade_phys, non_rigid_role, hair_phys])).unwrap();
    assert_eq!(playback.layers[3].group.as_deref(), Some("body"), "arm-variant resolves to body group");
    assert!(crate::attach::rigid(&playback.layers[2]));
    assert!(crate::mount::of(&playback.layers[2]).is_some());
    assert!(!crate::attach::rigid(&playback.layers[4]));
    assert!(crate::mount::of(&playback.layers[4]).is_none());
    assert!(crate::attach::rigid(&playback.layers[5]));
    assert!(!crate::attach::rigid(&playback.layers[6]), "non-rigid role with fade armVariant is not rigid");
    assert!(crate::mount::of(&playback.layers[6]).is_none());
    assert!(!crate::attach::rigid(&playback.layers[7]));
    playback.attachments = crate::attach::bind_all(&playback, &Pixels::new(300, 400, vec![0u8; 300 * 400 * 4]), &Default::default());
    assert!(playback.attachments.iter().any(|(i, held)| matches!(held, crate::attach::Held::Rigid(h) if *i == 3 && h.host == 1)), "unmounted arm-variant binds to topwear host");
}

/// A version 9 package of `layers` with a table of `pieces` (format §5.14).
fn nine_with(layers: Vec<serde_json::Value>, pieces: serde_json::Value, extra: serde_json::Value) -> Vec<u8> {
    let mut m = as_eight(&manifest_with(layers, extra));
    m["anime25dPlayback"]["version"] = json!(9);
    m["anime25dPlayback"]["pieces"] = json!({"version": 1, "pieces": pieces});
    serde_json::to_vec(&m).unwrap()
}

fn piece(id: &str, extra: serde_json::Value) -> serde_json::Value {
    let mut p = json!({"id": id, "label": id, "kind": if id.starts_with("topwear") { "garment" } else { "accessory" }, "source": "human"});
    p.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
    p
}

fn with(mut layer: serde_json::Value, fields: serde_json::Value) -> serde_json::Value {
    layer.as_object_mut().unwrap().extend(fields.as_object().unwrap().clone());
    layer
}

#[test]
fn a_split_tops_first_piece_holds_what_is_worn_on_any_of_them_and_the_pieces_ride_nothing() {
    let body = |l: serde_json::Value, extra: serde_json::Value| with(with(l, json!({"group": "body"})), extra);
    let layers = vec![
        layer("face", "face", None, None, [90.0, 60.0, 120.0, 140.0]),
        body(layer("neck", "neck", None, None, [120.0, 180.0, 60.0, 80.0]), json!({})),
        body(layer("topwear", "topwear", None, None, [0.0, 220.0, 300.0, 180.0]), json!({"piece": "topwear:shirt"})),
        body(layer("topwear:cardigan", "topwear", None, None, [0.0, 220.0, 300.0, 180.0]), json!({"piece": "topwear:cardigan"})),
        // A head's piece, so that only its mount takes it to her top.
        with(layer("brooch", "headwear", None, None, [60.0, 300.0, 20.0, 20.0]), json!({"mount": "topwear:cardigan"})),
        body(layer("badge", "objects", None, None, [200.0, 330.0, 20.0, 20.0]), json!({})),
    ];
    let p = Playback::read(&nine_with(layers, json!([piece("topwear:shirt", json!({})), piece("topwear:cardigan", json!({}))]), json!({}))).unwrap();
    let held = crate::attach::bind_all(&p, &Pixels::new(64, 64, [255u8; 4].repeat(64 * 64)), &std::collections::HashMap::new());
    let host = |i: usize| match held.iter().find(|(h, _)| *h == i).map(|(_, held)| *held) {
        Some(crate::attach::Held::Rigid(hold)) => Some(hold.host),
        _ => None,
    };
    // The brooch is worn on the cardigan, which the first piece, the shirt, stands for; the badge is held by it, by its role.
    assert_eq!(host(4), Some(2));
    assert_eq!(host(5), Some(2));
    // The pieces themselves ride nothing, and nothing rides the second.
    assert!(held.iter().all(|(i, _)| ![2, 3].contains(i)), "{held:?}");
    assert!(held.iter().all(|(_, h)| !matches!(h, crate::attach::Held::Rigid(hold) if hold.host == 3)));
}

#[test]
fn pieces_play_their_hosts_and_own_keys_as_section_5_14_5_says() {
    let body = json!({"group": "body"});
    let layers = vec![
        layer("face", "face", None, None, [0.0, 0.0, 300.0, 400.0]),
        with(layer("neck", "neck", None, None, [120.0, 180.0, 60.0, 80.0]), body.clone()),
        with(layer("topwear", "topwear", None, None, [0.0, 220.0, 300.0, 180.0]), json!({"group": "body", "piece": "topwear:shirt"})),
        with(layer("topwear:cardigan", "topwear", None, None, [0.0, 220.0, 300.0, 180.0]), json!({"group": "body", "piece": "topwear:cardigan"})),
        with(layer("choker", "neckwear", None, None, [130.0, 230.0, 40.0, 20.0]), json!({"group": "body", "piece": "neckwear:choker"})),
        with(layer("brooch", "neckwear", None, None, [130.0, 260.0, 20.0, 20.0]), json!({"group": "body", "piece": "neckwear:brooch", "mount": "topwear:shirt"})),
        with(layer("ring-l", "earwear", Some("L"), None, [80.0, 150.0, 20.0, 40.0]), json!({"piece": "earwear:ring@l"})),
        with(layer("ring-r", "earwear", Some("R"), None, [200.0, 150.0, 20.0, 40.0]), json!({"piece": "earwear:ring@r"})),
        with(layer("clip", "headwear", None, None, [100.0, 40.0, 30.0, 20.0]), json!({})),
    ];
    let pieces = json!([
        piece("topwear:shirt", json!({"follow": "own"})),
        piece("topwear:cardigan", json!({"follow": "own"})),
        piece("neckwear:choker", json!({"host": "neck", "follow": "host"})),
        piece("neckwear:brooch", json!({"host": "neck", "follow": "host"})),
        piece("earwear:ring@l", json!({"side": "L", "host": "ears@l", "follow": "own"})),
        piece("earwear:ring@r", json!({"side": "R", "follow": "host"})),
        piece("headwear", json!({"host": "front-hair", "follow": "host"})),
    ]);
    let p = Playback::read(&nine_with(layers.clone(), pieces.clone(), json!({}))).unwrap();
    let named = |n: &str| p.layers.iter().find(|l| l.name == n).unwrap();
    // A rigid piece that follows its host is worn on it; its own `mount` comes first.
    assert_eq!(named("choker").mount.as_deref(), Some("neck"));
    assert_eq!(named("brooch").mount.as_deref(), Some("topwear:shirt"));
    // A layer of no piece of its own is of its role's class, which the table may list.
    assert_eq!(named("clip").mount.as_deref(), Some("front-hair"));
    // One that follows its own key is marked to take it; one with no host follows its family.
    assert_eq!(named("ring-l").own_key.as_deref(), Some("earwear:ring@l"));
    assert_eq!((named("ring-r").mount.as_deref(), named("ring-r").own_key.as_deref()), (None, None));
    // The worn top takes no key or host of a piece's own, and is one surface of two layers.
    assert!(p.layers.iter().filter(|l| l.role == "topwear").all(|l| l.own_key.is_none() && l.mount.is_none()));
    let surface = crate::pieces::worn_surface(&p.layers, "topwear").unwrap();
    assert_eq!(surface.iter().map(|&i| p.layers[i].name.as_str()).collect::<Vec<_>>(), ["topwear", "topwear:cardigan"]);
    assert!(crate::pieces::is_split(named("topwear")) && !crate::pieces::is_split(named("clip")));
    // Tops of a figure not split (no piece named), or not on one rectangle, are no surface.
    let mut loose = p.layers.clone();
    loose[3].y += 1.0;
    assert_eq!(crate::pieces::worn_surface(&loose, "topwear"), None);
    for l in &mut loose {
        l.piece = None;
    }
    loose[3].y -= 1.0;
    assert_eq!(crate::pieces::worn_surface(&loose, "topwear"), None);

    // The left ring turns by its own key where one was measured, else by its family's.
    let lattice = |v: f64| json!({"box": [0.0, 0.0, 300.0, 400.0], "grid": 2, "back": vec![v; 8]});
    let key = |v: f64| serde_json::from_value::<TurnKey>(json!({"plus": lattice(v), "minus": lattice(-v)})).unwrap();
    let mut keys = std::collections::HashMap::from([("earwear".to_string(), key(1.0))]);
    assert_eq!(crate::keyform::key(&keys, named("ring-l")), Some(key(1.0)));
    keys.insert("earwear:ring@l".into(), key(2.0));
    assert_eq!(crate::keyform::key(&keys, named("ring-l")), Some(key(2.0)));
    assert_eq!(crate::keyform::key(&keys, named("ring-r")), Some(key(1.0)));

    // Without a table, and in version 8, nothing is played as a piece.
    let bare = Playback::read(&nine_with(layers.clone(), json!([]), json!({}))).unwrap();
    assert!(bare.layers.iter().all(|l| l.own_key.is_none()) && bare.layers.iter().find(|l| l.name == "choker").unwrap().mount.is_none());
    let mut eight: serde_json::Value = serde_json::from_slice(&nine_with(layers.clone(), pieces.clone(), json!({}))).unwrap();
    eight["anime25dPlayback"]["version"] = json!(8);
    let eight = Playback::read(&serde_json::to_vec(&eight).unwrap()).unwrap();
    assert!(eight.layers.iter().all(|l| l.own_key.is_none() && l.piece.is_none()) && eight.pieces.is_none());
    assert!(eight.layers.iter().find(|l| l.name == "choker").unwrap().mount.is_none());
    assert_eq!(crate::pieces::worn_surface(&eight.layers, "topwear"), None);

}

#[test]
fn without_sticker_motion_her_stickers_are_drawn_as_they_are_as_the_basic_driving_draws_them() {
    // The basic driving hands the stage no sticker face motion (`stickerFaceMotion` null): each
    // sticker, its silly eyes, lovestruck hearts, face, drool, anger mark and sweat, is drawn as it is,
    // so it moves as the same layer without its sticker fade does.
    use crate::driver::Key;
    let stickers = [
        ("iris-silly-L", "iris-silly", Some("L"), "eyeSilly", [110.0, 100.0, 20.0, 20.0]),
        ("eye-silly-white-R", "eye-silly-white", Some("R"), "eyeSilly", [160.0, 100.0, 40.0, 20.0]),
        ("lovestruck-heart-L", "lovestruck-heart", Some("L"), "lovestruckHeart", [112.0, 102.0, 16.0, 14.0]),
        ("lovestruck-heart-R", "lovestruck-heart", Some("R"), "lovestruckHeart", [172.0, 102.0, 16.0, 14.0]),
        ("lovestruck-face-effect", "lovestruck-face-effect", None, "lovestruckFace", [95.0, 120.0, 110.0, 40.0]),
        ("lovestruck-drool", "lovestruck-drool", None, "lovestruckDrool", [150.0, 178.0, 8.0, 12.0]),
        ("anger-mark", "anger-mark", None, "angerMark", [190.0, 60.0, 20.0, 20.0]),
        ("speechless-sweat", "speechless-sweat", None, "speechlessSweat", [205.0, 80.0, 10.0, 16.0]),
    ];
    let figure = |faded: bool| {
        let mut layers = vec![layer("face", "face", None, None, [0.0, 0.0, 300.0, 400.0])];
        layers.extend(stickers.iter().map(|&(name, role, side, fade, rect)| layer(name, role, side, faded.then_some(fade), rect)));
        Playback::read(&manifest(layers)).unwrap()
    };
    let mut d = Driver::default();
    (d[Key::angleX], d[Key::angleZ], d[Key::eyeX], d[Key::eyeOpenL], d[Key::eyeOpenR]) = (0.4, -0.3, 0.6, 0.2, 0.7);
    // Both on the faded figure's mesh (a sticker fade meshes its art more finely).
    let mesh = Mesh::build(&figure(true)).unwrap();
    let at = |playback: &Playback| {
        let mut stage = Stage::new(playback, &mesh, None);
        for i in 0..=30 {
            stage.step(playback, &mesh, &StageFrame::new(i as f64 / 60.0, if i == 0 { 0.0 } else { 1.0 / 60.0 }, &d));
        }
        stage.positions().to_vec()
    };
    let (drawn, plain) = (at(&figure(true)), at(&figure(false)));
    // (Without its fade a layer is carried whole, by a transform in singles: the last bits of a place may differ.)
    assert!(drawn.iter().zip(&plain).all(|(a, b)| (a[0] - b[0]).abs().max((a[1] - b[1]).abs()) < 1e-3));
    // With motion, they move by it: at none of it (the old stand-in) the hearts and the face shrink to a point.
    let playback = figure(true);
    let still = Stickers::default();
    let mut stage = Stage::new(&playback, &mesh, None);
    let mut frame = StageFrame::new(0.0, 0.0, &d);
    frame.stickers = Some(&still);
    stage.step(&playback, &mesh, &frame);
    let shrunk = stage.positions().to_vec();
    let (_, unmoved) = staged(&playback, None, &d, 0.0);
    for (i, _) in stickers.iter().enumerate().filter(|(_, s)| ["lovestruckHeart", "lovestruckFace"].contains(&s.3)) {
        let range = mesh.ranges[i + 1].clone().unwrap();
        let first = shrunk[range.start];
        assert!(shrunk[range.clone()].iter().all(|p| *p == first), "{}", stickers[i].0);
        assert_ne!(unmoved[range.start], unmoved[range.end - 1]);
    }
}

#[test]
fn without_sticker_motion_her_sticker_mouths_are_drawn_as_the_basic_driving_draws_them() {
    // `mouthSilly` gathers shut by the motion's `sillyMouthOpen` alone, and the maniac's upper lip
    // lifts by its `maniacUpperMouthPulse` alone: without motion the one is drawn open, the other still.
    use crate::driver::Key;
    let playback = Playback::read(&manifest(vec![
        layer("face", "face", None, None, [0.0, 0.0, 300.0, 400.0]),
        layer("mouth-close", "mouth-close", None, Some("mouthClose"), [140.0, 170.0, 20.0, 10.0]),
        layer("mouth-silly", "mouth-silly", None, Some("mouthSilly"), [138.0, 168.0, 24.0, 14.0]),
        layer("mouth-maniac", "mouth-maniac", None, Some("mouthManiac"), [136.0, 166.0, 28.0, 18.0]),
    ]))
    .unwrap();
    let mesh = Mesh::build(&playback).unwrap();
    let mut d = Driver::default();
    (d[Key::angleZ], d[Key::silly], d[Key::maniac]) = (0.3, 1.0, 1.0);
    let at = |stickers: Option<&Stickers>| {
        let mut stage = Stage::new(&playback, &mesh, None);
        let mut frame = StageFrame::new(0.0, 0.0, &d);
        frame.stickers = stickers;
        stage.step(&playback, &mesh, &frame);
        let of = |i: usize| stage.positions()[mesh.ranges[i].clone().unwrap()].iter().flat_map(|p| p.map(f32::to_bits)).collect::<Vec<_>>();
        (of(2), of(3))
    };
    let open = Stickers { silly_mouth_open: 1.0, ..Stickers::default() };
    let shut = Stickers::default();
    let lifting = Stickers { silly_mouth_open: 1.0, maniac_upper_mouth_pulse: 1.0, ..Stickers::default() };
    // Drawn open, as fully open motion draws it: not gathered at all, which the gather at full opening
    // matches to the bit (each point is near its gathered spot, so the difference and the sum back are exact).
    let none = at(None);
    assert_eq!(none, at(Some(&open)));
    assert_ne!(none.0, at(Some(&shut)).0);
    assert_ne!(none.1, at(Some(&lifting)).1);
}

/// A layer's place and its region of the atlas are kept in singles to draw her by, but read in doubles, as the package
/// gives them, to work her modelled arms' pictures out of the atlas (`Arm3DSourceLayer`, `readLayerPixels`): the web
/// reads `layer.atlas.y * atlas.height` of the picture as it came, however far below it rows are laid since.
#[test]
fn a_layers_place_and_region_are_read_in_doubles_as_the_web_reads_them() {
    let (rect, region) = ([511.625, 741.0000000000001, 166.00000000000003, 172.0], [0.4313943161634103, 0.34562607204116635, 0.03685612788632327, 0.07375643224699828]);
    let mut l = layer("neckwear", "neckwear", None, None, [0.0; 4]);
    (l["x"], l["y"], l["w"], l["h"]) = (json!(rect[0]), json!(rect[1]), json!(rect[2]), json!(rect[3]));
    l["atlas"] = json!({"x": region[0], "y": region[1], "w": region[2], "h": region[3]});
    let mut playback = Playback::read(&manifest(vec![l])).unwrap();
    let bits = |v: [f64; 4]| v.map(f64::to_bits);
    let (width, height) = (4504, 2332);
    let as_read = [region[0] * 4504.0, region[1] * 2332.0, region[2] * 4504.0, region[3] * 2332.0];
    let layer = &playback.layers[0];
    let a = layer.atlas;
    assert_eq!(bits(layer.rect()), bits(rect));
    assert_ne!(bits([layer.x, layer.y, layer.w, layer.h].map(f64::from)), bits(rect), "(kept in singles, it is not)");
    assert_eq!(bits(layer.atlas_rect(height, Some(height))), bits(region));
    assert_eq!(bits(layer.atlas_pixels(width, height, Some(height))), bits(as_read));
    assert_eq!(bits(layer.atlas_pixels(width, height, None)), bits(as_read));
    assert_ne!(a.y as f64 * 2332.0, as_read[1], "(kept in singles, it is not)");
    // Rows laid below the atlas move every region up, in singles (`split`, `mouth::reserve`): read still as it came.
    let grown = 2532;
    let scale = height as f32 / grown as f32;
    (playback.layers[0].atlas.y, playback.layers[0].atlas.h) = (a.y * scale, a.h * scale);
    let layer = &playback.layers[0];
    let s = height as f64 / grown as f64;
    assert_eq!(bits(layer.atlas_pixels(width, grown, Some(height))), bits(as_read));
    assert_eq!(bits(layer.atlas_rect(grown, Some(height))), bits([region[0], region[1] * s, region[2], region[3] * s]));
    // Moved or resized since it was read: as it is kept.
    playback.layers[0].atlas.x += 0.25;
    playback.layers[0].x += 1.0;
    let layer = &playback.layers[0];
    let a = layer.atlas;
    assert_eq!(bits(layer.atlas_pixels(width, grown, Some(height))), bits([a.x as f64 * 4504.0, a.y as f64 * 2532.0, a.w as f64 * 4504.0, a.h as f64 * 2532.0]));
    assert_eq!(bits(layer.atlas_rect(grown, Some(height))), bits([a.x, a.y, a.w, a.h].map(f64::from)));
    assert_eq!(bits(layer.rect()), bits([layer.x, layer.y, layer.w, layer.h].map(f64::from)));
    // Her rig knows how high her atlas came.
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../src/fixtures/test-figure/");
    let rig = Rig::read(&std::fs::read(format!("{dir}manifest.json")).unwrap(), &std::fs::read(format!("{dir}atlas.png")).unwrap()).unwrap();
    assert_eq!(rig.playback.atlas_read_height, Some(512));
}

/// Her mesh's places in the atlas are worked out in doubles from the package's region and kept once as singles, as the
/// web's `Float32Array` and the Mac's are, in shares of the atlas's rows on the GPU, the package's alone: rows laid
/// below it (`split`, `mouth::reserve`) move none of them. (Read with a LOD bias, an atlas read a last bit of a single
/// off is read from other texels, on Apple's GPUs at least.)
#[test]
fn her_meshs_places_in_the_atlas_are_the_packages_worked_out_in_doubles_and_kept_once_in_singles() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/fixtures/bake-figure/");
    let rig = Rig::read(&std::fs::read(format!("{dir}manifest.json")).unwrap(), &std::fs::read(format!("{dir}atlas.png")).unwrap()).unwrap();
    let p = &rig.playback;
    let (height, read) = (rig.atlas.height as usize, p.atlas_read_height.unwrap());
    assert!(height > read, "rows laid below her atlas: {height} {read}");
    assert_eq!(p.atlas_rows, Some((height, read)), "the package's rows alone on the GPU");
    let mesh = crate::mesh::Mesh::build(p).unwrap();
    let (mut seen, mut apart) = (0, 0);
    for (i, l) in p.layers.iter().enumerate() {
        // Each layer still where the package has it: there to the bit; then on its even cells (not her face's profile
        // or a collar's contact), each place.
        if l.atlas_rows(height, Some(read)) != read {
            continue;
        }
        let e = l.exact_atlas;
        assert_eq!(p.uv_rect(i).map(f64::to_bits), e.map(f64::to_bits), "{}", l.name);
        let (Some(range), [cols, rows]) = (mesh.ranges[i].clone(), mesh.grids[i]) else { continue };
        if cols == 0 || l.role == "face" || p.collar_contacts.iter().any(|(c, _)| *c == i) {
            continue;
        }
        for (k, vertex) in mesh.vertices[range].iter().enumerate() {
            let (col, row) = (k % (cols + 1), k / (cols + 1));
            let [u, v] = [col as f64 / cols as f64, row as f64 / rows as f64].map(|s| s as f32 as f64);
            let want = [(e[0] + u * e[2]) as f32, (e[1] + v * e[3]) as f32];
            assert_eq!(vertex.uv.map(f32::to_bits), want.map(f32::to_bits), "{} vertex {k}", l.name);
            // (Worked out in singles, some would not be.)
            let [x, y, w, h] = e.map(|v| v as f32);
            apart += ([x + u as f32 * w, y + v as f32 * h] != want) as usize;
            seen += 1;
        }
    }
    assert!(seen > 1000 && apart > 0, "{seen} places, {apart} apart in singles");
}

/// Her face cut along its profile (`face-profile-grid`) rests and reads the atlas as the web's does, to the bit
/// (`fixtures/mesh-oracle.json`, `buildAnime25DLayerBinding` on the TypeScript runtime): its cuts in doubles from its
/// place as the package has it, each vertex kept in singles and its place in the atlas worked out from the cut as it is
/// (`gridBinding`). As the package has her face and moved to a place singles cannot hold.
#[test]
fn her_faces_profile_cuts_rest_and_read_the_atlas_as_the_webs_to_the_bit() {
    let oracle: serde_json::Value = serde_json::from_str(include_str!("../../fixtures/mesh-oracle.json")).unwrap();
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/fixtures/bake-figure/");
    let atlas = std::fs::read(format!("{dir}atlas.png")).unwrap();
    for case in ["package", "moved"] {
        let mut manifest = std::fs::read_to_string(format!("{dir}manifest.json")).unwrap();
        if case == "moved" {
            // Her face's place, in the package's own lines (the only layer with these).
            let m = &oracle["place"];
            for (from, to) in [
                ("\"h\": 202,\n        \"name\": \"face\",".to_owned(), format!("\"h\": {},\n        \"name\": \"face\",", m["h"])),
                ("\"w\": 152,\n        \"x\": 74,\n        \"y\": 35,\n        \"z\": 3\n".to_owned(), format!("\"w\": {},\n        \"x\": {},\n        \"y\": {},\n        \"z\": 3\n", m["w"], m["x"], m["y"])),
            ] {
                assert_eq!(manifest.matches(&from).count(), 1, "{from}");
                manifest = manifest.replace(&from, &to);
            }
        }
        let rig = Rig::read(manifest.as_bytes(), &atlas).expect(case);
        let mesh = crate::mesh::Mesh::build(&rig.playback).unwrap();
        let face = rig.playback.layers.iter().position(|l| l.role == "face").unwrap();
        let range = mesh.ranges[face].clone().unwrap();
        let want = |key: &str| -> Vec<u32> { oracle[case][key].as_array().unwrap().iter().map(|v| (v.as_f64().unwrap() as f32).to_bits()).collect() };
        let rest: Vec<u32> = mesh.rest[range.clone()].iter().flat_map(|p| p.map(f32::to_bits)).collect();
        let uv: Vec<u32> = mesh.vertices[range.clone()].iter().flat_map(|v| v.uv.map(f32::to_bits)).collect();
        assert_eq!(rest, want("rest"), "{case}: rest");
        assert_eq!(uv, want("uv"), "{case}: places in the atlas");
        // (Read from the cuts as kept in singles, some places would not be.)
        let [lx, _, lw, _] = rig.playback.layers[face].rect();
        let at = rig.playback.uv_rect(face);
        let apart = mesh.rest[range.clone()].iter().zip(&mesh.vertices[range]).filter(|(p, v)| ((at[0] + (p[0] as f64 - lx) / lw * at[2]) as f32) != v.uv[0]).count();
        assert!(apart > 0, "{case}: none apart in singles");
    }
}

/// `layer` of `playback` meshed along its drawing: `vertices` of them (four at least, the first at its corners), in two
/// triangles over its rectangle.
fn along_its_drawing(playback: &mut Playback, layer: usize, vertices: usize) {
    let l = &playback.layers[layer];
    let mut local = vec![[0.0, 0.0], [1.0, 0.0], [0.0, 1.0], [1.0, 1.0]];
    local.resize(vertices, [0.5, 0.5]);
    let rest = local.iter().map(|[u, v]| [l.x + u * l.w, l.y + v * l.h]).collect();
    let mesh = crate::garment_mesh::GarmentMesh { rest, local, indices: vec![0, 1, 2, 1, 3, 2], stroke: 0.0, uncovered: 0, drawn: 1 };
    playback.garments.push((layer, mesh));
}

#[test]
fn her_arm_on_her_shoulder_goes_by_the_even_cells_of_a_top_meshed_along_its_drawing() {
    // (`hostIndices`.) Her top and her bare arm as above, her top meshed along its drawing.
    let shoulder = |x: f32, _: f32| if x < 80.0 { SKIN } else { CLOTH };
    let arm = |_: f32, _: f32| [228, 190, 170, 255];
    let (mut playback, rgba) = painted(&[("topwear", "topwear", [0.0, 70.0, 100.0, 130.0], 0, &shoulder), ("handwear-R", "handwear", [70.0, 80.0, 30.0, 100.0], 100, &arm)]);
    playback.shoulders = crate::shoulder::find(&playback, &Pixels::new(256, 256, rgba.clone()));
    along_its_drawing(&mut playback, 0, 4);
    let mesh = Mesh::build(&playback).unwrap();
    let host = mesh.hosts[0].clone().expect("her top along its drawing");
    let (top, range) = (mesh.ranges[0].clone().unwrap(), mesh.ranges[1].clone().unwrap());
    assert_eq!((top.start + 4, top.end), (host.vertices.start, host.vertices.end));
    let contacts = crate::contact::Contact::bind_all(&playback, &mesh);
    assert_eq!(contacts.len(), 1);
    // Her top's even cells carried 6 to the right, its vertices along its drawing left where they are: her arm goes
    // with the cells.
    let mut positions = mesh.rest.clone();
    for p in &mut positions[host.vertices.clone()] {
        p[0] += 6.0;
    }
    contacts[0].apply(&mesh, &mut positions);
    let touching = range.clone().min_by(|&a, &b| (mesh.rest[a][0] - 71.0).hypot(mesh.rest[a][1] - 82.0).total_cmp(&(mesh.rest[b][0] - 71.0).hypot(mesh.rest[b][1] - 82.0))).unwrap();
    let moved = positions[touching][0] - mesh.rest[touching][0];
    assert!((moved - 6.0).abs() < 0.01, "{moved}");
}

#[test]
fn her_sleeve_cut_off_with_her_top_is_cut_where_the_even_cells_of_a_top_meshed_along_its_drawing_are() {
    let cloth = |_: f32, _: f32| CLOTH;
    let sleeve = |_: f32, _: f32| [200, 200, 220, 255];
    let (mut playback, rgba) = painted(&[("topwear", "topwear", [0.0, 100.0, 100.0, 100.0], 0, &cloth), ("handwear-R", "handwear", [70.0, 120.0, 30.0, 80.0], 100, &sleeve)]);
    playback.shoulders = crate::shoulder::find(&playback, &Pixels::new(256, 256, rgba.clone()));
    playback.crops = crate::package::crops(&playback, &Pixels::new(256, 256, rgba.clone()));
    along_its_drawing(&mut playback, 0, 4);
    let mesh = Mesh::build(&playback).unwrap();
    let host = mesh.hosts[0].clone().expect("her top along its drawing");
    let crops = crate::contact::Crop::bind_all(&playback, &mesh, false);
    assert_eq!(crops.len(), 1);
    // Her top's even cells' bottom row carried down 5; its two corners along its drawing, on that row too, left.
    let mut positions = mesh.rest.clone();
    for i in host.vertices.clone() {
        if mesh.rest[i][1] > 199.5 {
            positions[i][1] += 5.0;
        }
    }
    crops[0].apply(&mesh, &mut positions);
    let cut: Vec<f32> = mesh.ranges[1].clone().unwrap().filter(|&i| mesh.rest[i][1] > 199.5).map(|i| positions[i][1] - mesh.rest[i][1]).collect();
    assert!(cut.len() >= 2 && cut.iter().all(|moved| (moved - 5.0).abs() < 1e-3), "{cut:?}");
}

#[test]
fn a_piece_cut_out_of_a_top_meshed_along_its_drawing_hangs_from_its_even_cells() {
    let top = layer("topwear", "topwear", None, None, [100.0, 230.0, 100.0, 60.0]);
    let gem = layer("part:0:gem", "objects", None, None, [140.0, 245.0, 20.0, 40.0]);
    let mut playback = Playback::read(&manifest(vec![top, gem])).unwrap();
    playback.layers[1].cut = Some(Cut { from: "topwear".into(), anchor: [150.0, 248.0] });
    playback.part_profile = Some(
        serde_json::from_value(json!({"parts": [{"name": "gem", "layer": "topwear", "separate": false, "box": [140, 245, 160, 285],
                                                 "anchor": [150, 248], "motion": "dangle", "bone": "neck", "stiffness": 0.6, "weight": 0.5}]}))
        .unwrap(),
    );
    along_its_drawing(&mut playback, 0, 4);
    let mesh = Mesh::build(&playback).unwrap();
    let host = mesh.hosts[0].clone().expect("her top along its drawing");
    let mut pieces = earwear::Pieces::new(&playback, &mesh);
    let [cols, _] = mesh.grids[1];
    let cut = mesh.ranges[1].clone().unwrap().start + cols / 2;
    let d = Driver::default();
    let mut positions = mesh.rest.clone();
    for frame in 0..30 {
        // Her top's even cells 30 px across, its vertices along its drawing left where they are.
        positions.clone_from(&mesh.rest);
        positions[host.vertices.clone()].iter_mut().for_each(|p| p[0] += 30.0);
        pieces.apply(&mut positions, &mesh, &d, frame as f64 / 60.0, 1.0 / 60.0, None, true);
        assert!((positions[cut][0] - (mesh.rest[cut][0] + 30.0)).abs() < 1e-3, "its cut stays on her top's cells: {}", positions[cut][0] - mesh.rest[cut][0]);
    }
}

#[test]
fn her_top_takes_its_room_along_its_drawing_before_the_garments_after_the_arm_lying_on_it() {
    // The web binds her top as it comes to the first arm lying on it, before the layers between them
    // (`garmentPixelsOf`): of eleven garments each 5 999 vertices along its drawing, ten have room, and her top, last
    // of her layers, is one of them; the last skirt keeps its even cells.
    let shoulder = |x: f32, _: f32| if x < 80.0 { SKIN } else { CLOTH };
    let arm = |_: f32, _: f32| [228, 190, 170, 255];
    let cloth = |_: f32, _: f32| CLOTH;
    let names: Vec<String> = (0..10).map(|i| format!("skirt-{i}")).collect();
    let her_arm: Painted = ("handwear-R", "handwear", [70.0, 80.0, 30.0, 100.0], 100, &arm);
    let mut layers = vec![her_arm];
    for name in &names {
        layers.push((name.as_str(), "bottomwear", [0.0, 150.0, 40.0, 40.0], 140, &cloth));
    }
    layers.push(("topwear", "topwear", [0.0, 70.0, 100.0, 130.0], 0, &shoulder));
    let (mut playback, rgba) = painted(&layers);
    playback.shoulders = crate::shoulder::find(&playback, &Pixels::new(256, 256, rgba.clone()));
    assert_eq!(playback.shoulders.as_ref().map(|s| (s.torso, s.arms.iter().map(|(arm, _)| *arm).collect::<Vec<_>>())), Some((11, vec![0])));
    for layer in 1..=11 {
        along_its_drawing(&mut playback, layer, 5999);
    }
    let mesh = Mesh::build(&playback).unwrap();
    let along: Vec<bool> = mesh.hosts.iter().map(Option::is_some).collect();
    assert_eq!(along, [vec![false], vec![true; 9], vec![false, true]].concat());
}

/// As src/head/turnKeyforms.test.ts.
#[test]
fn the_faces_key_is_evened_and_a_mouth_without_a_key_goes_with_the_skin() {
    let grid = 17;
    let lattice = |dy: &dyn Fn(usize, usize) -> f64| crate::package::Lattice {
        bounds: [0.0, 0.0, 160.0, 160.0],
        grid,
        back: (0..grid * grid).flat_map(|n| [0.25 * (n % grid) as f64 - 3.0, dy(n % grid, n / grid)]).collect(),
        multiply: None,
    };
    // A move and a stretch stay.
    let plain = lattice(&|i, j| 5.0 - 0.5 * j as f64 + 0.125 * i as f64);
    for (is, was) in crate::keyform::evened(&plain).back.iter().zip(&plain.back) {
        assert!((is - was).abs() < 1e-9, "{is} for {was}");
    }
    // A bump of the fit goes, on the face alone.
    let flat = lattice(&|_, _| 5.0);
    let bumped = lattice(&|i, j| if i == 6 && j == grid - 1 { 11.0 } else { 5.0 });
    let key = crate::package::TurnKey { plus: bumped.clone(), minus: flat.clone(), up: Some(bumped), down: Some(flat) };
    let keys: std::collections::HashMap<_, _> = ["face", "ears"].map(|family| (family.to_string(), key.clone())).into();
    let lifted = |role: &str| {
        let part: crate::package::Layer = serde_json::from_value(layer(role, role, None, None, [0.0, 0.0, 160.0, 200.0])).unwrap();
        let bound = crate::keyform::bind_part(&keys, &part, &[[58.5, 190.0]]).unwrap();
        [crate::keyform::offset(&bound, 0, 1.0, 0.0)[1], crate::keyform::offset(&bound, 0, 0.0, 1.0)[1]]
    };
    assert!((lifted("face")[0] + 5.0).abs() < 2.0, "{:?}", lifted("face"));
    assert!((lifted("ears")[0] + 11.0).abs() < 0.1, "{:?}", lifted("ears"));
    assert_eq!(lifted("nose"), lifted("face"));
}
