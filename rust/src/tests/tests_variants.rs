//! Packages that read otherwise than an import writes them (a chest turned off, as a man's is; a layer, a profile, a
//! skeleton missing; scripts/variants.ts), as the TypeScript player draws them: rust/fixtures/variant-oracle.json, from
//! rust/scripts/variant-oracle.ts.

use serde_json::Value;

use crate::frame::{DrawKind, FigureCore};
use crate::tests_frame::TEST_FIGURE;

/// How far a vertex may stand from where the TypeScript player put it, in canvas pixels.
const PLACE: f32 = 1e-3;

#[test]
fn packages_no_import_writes_are_drawn_as_the_typescript_player_draws_them() {
    let oracle: Value = serde_json::from_str(include_str!("../../fixtures/variant-oracle.json")).unwrap();
    let atlas = std::fs::read(format!("{TEST_FIGURE}atlas.png")).unwrap();
    let dt = oracle["dt"].as_f64().unwrap();
    let frames = oracle["frames"].as_array().unwrap();
    // Every variant is gone through before any fails, so that one change is seen in all it reaches.
    let mut wrong = Vec::new();
    for case in oracle["variants"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let manifest = serde_json::to_vec(&serde_json::json!({ "anime25dPlayback": case["playback"] })).unwrap();
        let mut core = match FigureCore::read(&manifest, &atlas) {
            Ok(core) => core,
            Err(error) => {
                wrong.push(format!("{name}: not read: {error}"));
                continue;
            }
        };
        let mut samples = case["samples"].as_array().unwrap().iter();
        let mut next = samples.next();
        let (mut worst, mut at) = (0.0f32, String::new());
        let mut see = |error: f32, what: String| {
            // (No number at all is as far as can be.)
            let error = if error.is_nan() { f32::INFINITY } else { error };
            if error > worst {
                (worst, at) = (error, what);
            }
        };
        // Each earring, whether the TypeScript player shows it at all, and whether it is drawn so in a frame.
        let mut earrings = std::collections::BTreeMap::new();
        for (index, numbers) in case["frames"].as_array().unwrap_or(frames).iter().enumerate() {
            core.rest();
            for (switch, on) in oracle["switches"].as_object().unwrap() {
                assert!(core.set_switch(switch, on.as_bool().unwrap()), "{switch}");
            }
            for (number, value) in numbers.as_object().unwrap() {
                assert!(core.set(number, value.as_f64().unwrap() as f32), "{number}");
            }
            let frame = core.step(dt);
            let Some(sample) = next.filter(|s| s["frame"].as_u64() == Some(index as u64)) else { continue };
            next = samples.next();
            if !frame.missing.is_empty() {
                see(f32::INFINITY, format!("frame {index} lacks {:?}", frame.missing));
            }
            let (layout, layers) = (core.layout(), sample["layers"].as_array().unwrap());
            let names: Vec<&str> = layout.layers.iter().map(|l| l.name.as_str()).collect();
            assert_eq!(names, layers.iter().map(|l| l["name"].as_str().unwrap()).collect::<Vec<_>>(), "{name}");
            for (i, (layer, seen)) in layout.layers.iter().zip(layers).enumerate() {
                // An iris of no side has no white to be seen through, and is drawn by neither.
                if layer.vertices.is_none() && layer.role == "irides" && layer.side.is_none() {
                    continue;
                }
                let opacity = seen["opacity"].as_f64().unwrap() as f32;
                let ours = frame.draws.iter().find(|d| d.kind == DrawKind::Own && d.layer == i).map_or(0.0, |d| d.opacity);
                // An earring's own draw fades as it goes behind her face, which `inspect` says nothing of: never above
                // what is said, and in some frame that.
                let earring = layer.role == "earwear";
                let shown = if opacity < 0.004 && !layer.name.starts_with("eyewhite") { 0.0 } else { opacity };
                let off = (ours - shown).abs();
                if earring {
                    let (wanted, drawn) = earrings.entry(i).or_insert((false, false));
                    *wanted |= shown > 0.0;
                    *drawn |= shown > 0.0 && off < 1e-4;
                }
                if if earring { ours > shown + 1e-4 || ours.is_nan() } else { off.is_nan() || off >= 1e-4 } {
                    see(f32::INFINITY, format!("frame {index} {}: opacity {ours} for {opacity}", layer.name));
                }
                // A layer not drawn is not placed anew by the TypeScript stage: where it stands does not show.
                if opacity == 0.0 {
                    continue;
                }
                let range = layer.vertices.clone().unwrap_or(0..0);
                if seen["vertices"].as_u64() != Some(range.len() as u64) {
                    see(f32::INFINITY, format!("frame {index} {}: {} vertices for {}", layer.name, range.len(), seen["vertices"]));
                    continue;
                }
                let points = seen["drawn"].as_array().unwrap();
                for (at, to) in range.step_by(seen["every"].as_u64().unwrap() as usize).zip(points.chunks(2)) {
                    let ([x, y], [tx, ty]) = (frame.positions[at], [0, 1].map(|k| to[k].as_f64().unwrap() as f32));
                    let off = if x.is_finite() && y.is_finite() { (x - tx).abs().max((y - ty).abs()) } else { f32::INFINITY };
                    see(off, format!("frame {index} {} at {at}: ({x}, {y}) for ({tx}, {ty})", layer.name));
                }
            }
            // Drawn in the order it draws them: those drawn at all.
            let ours: Vec<u64> = frame.draws.iter().filter(|d| d.kind == DrawKind::Own).map(|d| d.layer as u64).collect();
            let theirs: Vec<u64> = sample["order"].as_array().unwrap().iter().map(|v| v.as_u64().unwrap()).filter(|l| ours.contains(l)).collect();
            if ours != theirs {
                see(f32::INFINITY, format!("frame {index}: drawn in the order {ours:?} for {theirs:?}"));
            }
        }
        if let Some((layer, _)) = earrings.iter().find(|(_, (wanted, drawn))| *wanted && !drawn) {
            see(f32::INFINITY, format!("earring {layer} never shown"));
        }
        assert!(next.is_none(), "{name}: every sample reached");
        if worst >= PLACE {
            wrong.push(format!("{name}: {worst} px, {at}"));
        }
    }
    assert!(wrong.is_empty(), "{} variants drawn otherwise:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn a_hidden_piece_others_are_cut_to_swings_as_a_shown_one() {
    let oracle: Value = serde_json::from_str(include_str!("../../fixtures/variant-oracle.json")).unwrap();
    let atlas = std::fs::read(format!("{TEST_FIGURE}atlas.png")).unwrap();
    let chains = &oracle["variants"].as_array().unwrap().iter().find(|v| v["name"] == "chains").unwrap()["playback"];
    // Her second top, a garment's piece with chains of its own, after a turn of her torso.
    let placed = |hidden: bool, cuts: bool| {
        let mut playback = chains.clone();
        playback["version"] = 10.into();
        if hidden {
            playback["layers"].as_array_mut().unwrap().iter_mut().find(|l| l["name"] == "topwear-2").unwrap()["fade"] = "eyeCry".into();
        }
        if cuts {
            playback["drawing"] = serde_json::json!({ "version": 1, "clips": [{ "layers": ["neckwear"], "outside": ["topwear-2"] }] });
        }
        let mut core = FigureCore::read(&serde_json::to_vec(&serde_json::json!({ "anime25dPlayback": playback })).unwrap(), &atlas).unwrap();
        for i in 0..20 {
            assert!(core.set("torsoTurn", if i < 5 { 0.0 } else { 1.0 }));
            core.step(1.0 / 15.0);
        }
        let layer = core.layout().layers.iter().position(|l| l.name == "topwear-2").unwrap();
        let range = core.layout().layers[layer].vertices.clone().unwrap();
        let frame = core.step(1.0 / 15.0);
        assert_eq!(hidden, !frame.draws.iter().any(|d| d.kind == DrawKind::Own && d.layer == layer && d.opacity > 0.0));
        frame.positions[range].to_vec()
    };
    let shown = placed(false, false);
    assert_eq!(placed(true, true), shown);
    assert_ne!(placed(true, false), shown, "one none is cut to is not swung");
}
