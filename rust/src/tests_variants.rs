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
    let oracle: Value = serde_json::from_str(include_str!("../fixtures/variant-oracle.json")).unwrap();
    let atlas = std::fs::read(format!("{TEST_FIGURE}atlas.png")).unwrap();
    let (dt, every) = (oracle["dt"].as_f64().unwrap(), oracle["every"].as_u64().unwrap() as usize);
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
            if error > worst {
                (worst, at) = (error, what);
            }
        };
        for (index, numbers) in frames.iter().enumerate() {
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
                // (An earring's own draw fades as it goes behind her face, which `inspect` says nothing of.)
                let earring = layer.role == "earwear";
                let shown = if opacity < 0.004 && !layer.name.starts_with("eyewhite") { 0.0 } else { opacity };
                if !earring && (ours - shown).abs() >= 1e-4 {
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
                for (at, to) in range.step_by(every).zip(points.chunks(2)) {
                    let ([x, y], [tx, ty]) = (frame.positions[at], [0, 1].map(|k| to[k].as_f64().unwrap() as f32));
                    see((x - tx).abs().max((y - ty).abs()), format!("frame {index} {} at {at}: ({x}, {y}) for ({tx}, {ty})", layer.name));
                }
            }
        }
        assert!(next.is_none(), "{name}: every sample reached");
        if worst >= PLACE {
            wrong.push(format!("{name}: {worst} px, {at}"));
        }
    }
    assert!(wrong.is_empty(), "{} variants drawn otherwise:\n{}", wrong.len(), wrong.join("\n"));
}
