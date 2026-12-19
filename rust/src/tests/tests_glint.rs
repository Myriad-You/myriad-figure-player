//! Her jewellery's glints against the reference player's own runtime (`fixtures/figure-oracle.json`,
//! `glint`: accessoryGlintSpots.ts and accessoryGlint.ts).

use crate::glint::{Glints, Spot, envelope, find_spots, place_in_mesh, star_pixels};
use crate::tests_support::base64;

fn oracle() -> serde_json::Value {
    let all: serde_json::Value = serde_json::from_str(include_str!("../../fixtures/figure-oracle.json")).unwrap();
    all["glint"].clone()
}

fn f(v: &serde_json::Value) -> f64 {
    v.as_f64().unwrap_or(f64::NAN)
}

fn spot(v: &serde_json::Value) -> Spot {
    let c = &v["color"];
    Spot { x: f(&v["x"]), y: f(&v["y"]), radius: f(&v["radius"]), color: [f(&c[0]), f(&c[1]), f(&c[2])], score: f(&v["score"]) }
}

#[test]
fn the_highlights_on_a_piece_of_jewellery_are_found_as_the_reference_finds_them() {
    for (case, o) in oracle()["spots"].as_array().unwrap().iter().enumerate() {
        let s = &o["source"];
        let pixels = base64(o["pixels"].as_str().unwrap());
        let (w, h) = (o["width"].as_u64().unwrap() as usize, o["height"].as_u64().unwrap() as usize);
        let got = find_spots(s["role"].as_str().unwrap(), [f(&s["x"]), f(&s["y"]), f(&s["w"]), f(&s["h"])], &pixels, w, h);
        let want: Vec<Spot> = o["spots"].as_array().unwrap().iter().map(spot).collect();
        assert_eq!(got.len(), want.len(), "case {case}: {got:?}");
        for (g, w) in got.iter().zip(&want) {
            assert!((g.x - w.x).abs() < 1e-9 && (g.y - w.y).abs() < 1e-9 && (g.radius - w.radius).abs() < 1e-12, "case {case}: {g:?} {w:?}");
            assert!(g.color.iter().zip(w.color).all(|(a, b)| (a - b).abs() < 1e-12), "case {case}: {g:?} {w:?}");
            assert!((g.score - w.score).abs() <= w.score * 1e-9, "case {case}: {} {}", g.score, w.score);
        }
    }
}

#[test]
fn a_glint_and_its_star_are_the_reference_s() {
    let o = oracle();
    for e in o["envelope"].as_array().unwrap() {
        let (strength, size) = envelope(f(&e[0]));
        assert!((strength - f(&e[1])).abs() < 1e-15 && (size - f(&e[2])).abs() < 1e-15, "{e}");
    }
    let star = star_pixels(64);
    let want = base64(o["star"].as_str().unwrap());
    let alpha: Vec<u8> = star.chunks(4).map(|p| p[3]).collect();
    assert_eq!(alpha, want);
    assert!(star.chunks(4).all(|p| p[0] == p[3] && p[1] == p[3] && p[2] == p[3]));
}

#[test]
fn a_point_is_held_in_a_mesh_as_the_reference_holds_it() {
    for mesh in oracle()["places"].as_array().unwrap() {
        let rest: Vec<[f32; 2]> = mesh["rest"].as_array().unwrap().chunks(2).map(|p| [f(&p[0]) as f32, f(&p[1]) as f32]).collect();
        let indices: Vec<u32> = mesh["indices"].as_array().unwrap().iter().map(|i| i.as_u64().unwrap() as u32).collect();
        let points = [[7.0, 6.0], [10.5, 5.0], [5.0, 5.0], [0.0, 0.0], [-3.0, 12.0], [56.0, 55.0], [70.0, 70.0], [48.5, 49.25]];
        for (p, want) in points.iter().zip(mesh["places"].as_array().unwrap()) {
            let got = place_in_mesh(&rest, &indices, p[0], p[1]);
            match got {
                None => assert!(want.is_null(), "{p:?}"),
                Some(g) => {
                    assert_eq!(g.triangle as u64, want["triangle"].as_u64().unwrap(), "{p:?}");
                    for (a, b) in g.weights.iter().zip(want["weights"].as_array().unwrap()) {
                        assert!((a - f(b)).abs() < 1e-12, "{p:?} {g:?} {want}");
                    }
                }
            }
        }
    }
}

#[test]
fn a_figure_s_glints_come_and_go_as_the_reference_s_do() {
    let o = oracle();
    let run = &o["run"];
    let four = run["four"].as_array().unwrap();
    // Each piece a square of two triangles, 0..10 on both axes, bent in its own frame (`bend`) and carried by its own
    // transform.
    let square = [[0f32, 0.0], [10.0, 0.0], [0.0, 10.0], [10.0, 10.0]];
    let rest: Vec<[f32; 2]> = (0..four.len()).flat_map(|_| square).collect();
    let indices: Vec<u32> = (0..four.len() as u32).flat_map(|k| [0, 1, 2, 2, 1, 3].map(|i| k * 4 + i)).collect();
    let spans: Vec<std::ops::Range<u32>> = (0..four.len() as u32).map(|k| k * 6..k * 6 + 6).collect();
    let found: Vec<(usize, Vec<Spot>)> = four.iter().enumerate().map(|(i, p)| (i, p["spots"].as_array().unwrap().iter().map(spot).collect())).collect();
    let name = |i: usize| four[i]["name"].as_str().unwrap().to_string();
    let mut glints = Glints::new(&found, &rest, &indices, &spans, f(&run["faceWidth"]), name);
    // The transform as a Float32Array holds it.
    let m: Vec<[f32; 6]> = four
        .iter()
        .map(|p| {
            let (a, [x, y]) = (f(&p["angle"]), [f(&p["at"][0]), f(&p["at"][1])]);
            [(a.cos() * 1.5) as f32, (a.sin() * 1.5) as f32, (-a.sin() * 1.5) as f32, (a.cos() * 1.5) as f32, x as f32, y as f32]
        })
        .collect();
    let mut shown = run["shown"].as_array().unwrap().iter().peekable();
    let (mut matched, mut worst) = (0, 0f64);
    for (step, time) in run["times"].as_array().unwrap().iter().enumerate() {
        let time = time.as_f64().unwrap_or(f64::NAN);
        let shift = if time > 12.0 && time <= 40.0 { 50.0 * ((time - 12.0) * std::f64::consts::PI).sin() } else { 0.0 };
        let positions: Vec<[f32; 2]> = rest
            .iter()
            .enumerate()
            .map(|(v, p)| {
                let bend = if four[v / 4]["bend"].is_null() { [1.0, 0.0, 0.0, 1.0] } else { [0, 1, 2, 3].map(|k| f(&four[v / 4]["bend"][k])) };
                let [px, py] = p.map(f64::from);
                let (m, x, y) = (m[v / 4], (bend[0] * px + bend[2] * py + shift) as f32 as f64, (bend[1] * px + bend[3] * py) as f32 as f64);
                [(m[0] as f64 * x + m[2] as f64 * y + m[4] as f64) as f32, (m[1] as f64 * x + m[3] as f64 * y + m[5] as f64) as f32]
            })
            .collect();
        let draws = glints.update(time, &rest, &positions, &indices, |i| f(&four[i]["opacity"]), |i| Some([[m[i][0] as f64, m[i][1] as f64], [m[i][2] as f64, m[i][3] as f64]]));
        let mut want = Vec::new();
        while let Some(s) = shown.next_if(|s| s["step"].as_u64() == Some(step as u64)) {
            want.push(s);
        }
        assert_eq!(draws.len(), want.len(), "step {step} at {time}: {draws:?} {want:?}");
        for (d, w) in draws.iter().zip(&want) {
            let i = w["index"].as_u64().unwrap() as usize;
            assert_eq!(d.layer, i, "step {step}");
            let host = if four[i]["multiply"].is_null() { [1.0; 3] } else { [0, 1, 2].map(|c| f(&four[i]["multiply"][c]) as f32) };
            assert!((d.strength as f64 * f(&four[i]["opacity"]) - f(&w["opacity"])).abs() < 1e-6, "step {step}: {d:?} {w}");
            for c in 0..3 {
                assert!((d.tint[c] * host[c] - f(&w["multiply"][c]) as f32).abs() < 1e-6, "step {step}: {d:?} {w}");
            }
            for (k, corner) in d.corners.iter().enumerate() {
                for a in 0..2 {
                    let e = (corner[a] as f64 - f(&w["corners"][k * 2 + a])).abs();
                    worst = worst.max(e);
                    assert!(e < 1e-3, "step {step}: {d:?} {w}");
                }
            }
            matched += 1;
        }
    }
    assert!(shown.next().is_none());
    assert_eq!(matched, run["shown"].as_array().unwrap().len());
    eprintln!("{matched} glint frames matched, corners within {worst:.2e} px");
}
