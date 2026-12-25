//! Her light against the conformance cases every port is held to (`src/fixtures/lightConformance.json`,
//! `docs/light.md`), and her light atlas against the TypeScript player's, byte for byte.

use serde_json::Value;

use crate::light::{self, AtlasLayer, Light, Sample, Surface};

fn conformance() -> Value {
    serde_json::from_str(include_str!("../../../src/fixtures/lightConformance.json")).unwrap()
}

fn n(v: &Value) -> f64 {
    v.as_f64().unwrap()
}

fn numbers<const N: usize>(v: &Value) -> [f64; N] {
    std::array::from_fn(|i| n(&v[i]))
}

fn close(got: f64, want: f64, what: &str) {
    assert!((got - want).abs() < 1e-6, "{what}: {got} want {want}");
}

fn same(got: &Light, want: &Value, what: &str) {
    close(got.toward[0], n(&want["towardX"]), what);
    close(got.toward[1], n(&want["towardY"]), what);
    let values = [
        (got.key_strength, "keyStrength"),
        (got.key_shadow, "keyShadow"),
        (got.key_spread, "keySpread"),
        (got.key_round, "keyRound"),
        (got.key_cel, "keyCel"),
        (got.cast_strength, "castStrength"),
        (got.cast_reach, "castReach"),
        (got.cast_rise, "castRise"),
        (got.cast_hair, "castHair"),
        (got.cast_hair_reach, "castHairReach"),
        (got.rim_strength, "rimStrength"),
        (got.rim_width, "rimWidth"),
        (got.rim_wrap, "rimWrap"),
        (got.glow_strength, "glowStrength"),
        (got.glow_radius, "glowRadius"),
        (got.grade_amount, "gradeAmount"),
        (got.bokeh, "bokeh"),
        (got.dust, "dust"),
    ];
    for (value, name) in values {
        close(value, n(&want[name]), &format!("{what} {name}"));
    }
    let colors = [
        (got.key_color, "keyColor"),
        (got.key_shadow_color, "keyShadowColor"),
        (got.cast_hair_color, "castHairColor"),
        (got.rim_color, "rimColor"),
        (got.glow_color, "glowColor"),
        (got.grade_color, "gradeColor"),
        (got.atmosphere_color, "atmosphereColor"),
        (got.atmosphere_accent, "atmosphereAccent"),
    ];
    for (value, name) in colors {
        for i in 0..3 {
            close(value[i], n(&want[name][i]), &format!("{what} {name}"));
        }
    }
    assert_eq!(got.seed as i64, want["seed"].as_i64().unwrap(), "{what} seed");
}

pub(crate) fn sample(v: &Value) -> Sample {
    let surface = v.get("surface").map(|s| Surface {
        normal: numbers(&s["normal"]),
        height: n(&s["height"]),
        ahead: s["ahead"].as_array().unwrap().iter().map(n).collect(),
        ahead_most: s.get("aheadMost").map(|v| v.as_array().unwrap().iter().map(n).collect()),
        hair_ahead: s.get("hairAhead").map(numbers),
        hair_ahead_most: s.get("hairAheadMost").map(numbers),
        about: s.get("about").map(n),
    });
    Sample {
        figure: numbers(&v["figure"]),
        place: v.get("place").map(numbers).unwrap_or([0.5, 0.5]),
        slope: v.get("slope").map(numbers).unwrap_or([0.0, 0.0]),
        surface,
        toward: n(&v["toward"]),
        near: n(&v["near"]),
        far: n(&v["far"]),
        wide: n(&v["wide"]),
        behind: numbers(&v["behind"]),
    }
}

#[test]
fn her_light_resolves_and_eases_as_every_port_does() {
    let c = conformance();
    let resolved = c["resolved"].as_array().unwrap();
    assert!(!resolved.is_empty());
    for case in resolved {
        same(&Light::resolve(&case["light"]), &case["resolved"], &case["light"].to_string());
    }
    let eased = c["eased"].as_array().unwrap();
    assert!(!eased.is_empty());
    for case in eased {
        let mut current = Light::resolve(&case["from"]);
        let target = Light::resolve(&case["to"]);
        for dt in case["seconds"].as_array().unwrap() {
            current.ease(&target, n(dt));
        }
        same(&current, &case["after"], &format!("{} → {}", case["from"], case["to"]));
    }
}

#[test]
fn every_preset_is_there_by_name_and_lights_her() {
    // As written, two spaces in: the order is the TypeScript player's.
    let written: Vec<&str> = include_str!("../../fixtures/light-presets.json").lines().filter_map(|l| l.strip_prefix("  \"")?.strip_suffix("\": {")).collect();
    assert_eq!(written, light::PRESETS, "every preset named, in order, and no other");
    for name in light::PRESETS {
        let preset = light::preset(name).unwrap();
        assert!(!Light::resolve(&preset).is_off(), "{name}");
    }
    assert_eq!(light::preset("dusk"), None);
}

#[test]
fn her_atmosphere_lies_where_every_port_has_it() {
    let c = conformance();
    for case in c["atmosphere"].as_array().unwrap() {
        let (bokeh, dust) = light::atmosphere(case["seed"].as_i64().unwrap() as i32, n(&case["time"]));
        for (got, want) in [(bokeh, &case["bokeh"]), (dust, &case["dust"])] {
            let want = want.as_array().unwrap();
            assert_eq!(got.len(), want.len());
            for (g, w) in got.iter().zip(want) {
                for (value, name) in [(g.x, "x"), (g.y, "y"), (g.radius, "radius"), (g.alpha, "alpha"), (g.hue, "hue")] {
                    close(value, n(&w[name]), &format!("{case:.40} {name}"));
                }
            }
        }
    }
    for case in c["behind"].as_array().unwrap() {
        let l = Light::resolve(&case["light"]);
        let spots = light::atmosphere(case["seed"].as_i64().unwrap() as i32, n(&case["time"]));
        let got = light::behind(&l, &spots, n(&case["x"]), n(&case["y"]), n(&case["width"]), n(&case["height"]));
        for i in 0..4 {
            close(got[i], n(&case["behind"][i]), "behind");
        }
    }
}

#[test]
fn her_pixels_are_lit_as_every_port_lights_them() {
    let c = conformance();
    let pixels = c["pixels"].as_array().unwrap();
    assert!(pixels.len() > 100);
    for case in pixels {
        let got = light::pixel(&Light::resolve(&case["light"]), &sample(&case["sample"]));
        for i in 0..4 {
            close(got[i], n(&case["lit"][i]), &format!("{} {}", case["light"], case["sample"]));
        }
    }
}

#[test]
fn her_light_atlas_is_the_typescript_players_to_the_byte() {
    let o = &crate::tests_support::figure_oracle()["lightAtlas"];
    let (width, height) = (o["width"].as_u64().unwrap() as usize, o["height"].as_u64().unwrap() as usize);
    let pixels = crate::tests_support::base64(o["pixels"].as_str().unwrap());
    let layers: Vec<AtlasLayer> = o["layers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| AtlasLayer {
            atlas: l["atlas"].as_object().map(|a| [n(&a["x"]), n(&a["y"]), n(&a["w"]), n(&a["h"])]),
            role: l["role"].as_str().unwrap().to_string(),
            depth: l.get("depth").and_then(Value::as_f64),
        })
        .collect();
    let want = crate::tests_support::base64(o["out"].as_str().unwrap());
    let got = light::make_atlas(&pixels, width, height, &layers);
    assert_eq!(got.len(), want.len());
    assert!(want.chunks(4).filter(|t| t[3] > 0).count() > 1000);
    let differ = got.iter().zip(&want).filter(|(a, b)| a != b).count();
    assert_eq!(differ, 0, "{differ} bytes differ");
}

/// What `light.wgsl`'s `lit` reads, from a case: its `Read`, packed as `conformance_fs` takes it.
fn read_floats(s: &Sample) -> Vec<f32> {
    let g = s.surface.clone().unwrap_or_default();
    let twelve = |v: &[f64]| -> [f64; 12] { std::array::from_fn(|i| v.get(i).copied().unwrap_or(0.0)) };
    let hair = g.hair_ahead.unwrap_or([0.0, 0.0]);
    let hair_most = g.hair_ahead_most.unwrap_or(hair);
    let mut v = Vec::new();
    v.extend_from_slice(&s.figure);
    v.extend_from_slice(&[s.place[0], s.place[1], s.slope[0], s.slope[1]]);
    v.extend_from_slice(&[if s.surface.is_some() { 1.0 } else { 0.0 }, g.height, g.about.unwrap_or(g.height), s.toward]);
    v.extend_from_slice(&[s.near, s.far, s.wide, 0.0]);
    v.extend_from_slice(&[g.normal[0], g.normal[1], hair[0], hair[1]]);
    v.extend_from_slice(&twelve(&g.ahead));
    v.extend_from_slice(&twelve(g.ahead_most.as_ref().unwrap_or(&g.ahead)));
    v.extend_from_slice(&s.behind);
    v.extend_from_slice(&[hair_most[0], hair_most[1], 0.0, 0.0]);
    v.into_iter().map(|x| x as f32).collect()
}

const CONFORMANCE_FS: &str = "
struct ReadIn { figure: vec4<f32>, place_slope: vec4<f32>, ground: vec4<f32>, more: vec4<f32>, normal_hair: vec4<f32>, ahead: array<vec4<f32>, 6>, behind: vec4<f32>, hair_most: vec4<f32> }
@group(1) @binding(0) var<uniform> read_in: ReadIn;

@fragment
fn conformance_fs() -> @location(0) vec4<f32> {
    var r: Read;
    r.figure = read_in.figure;
    r.place = read_in.place_slope.xy;
    r.slope = read_in.place_slope.zw;
    r.has_surface = read_in.ground.x > 0.5;
    r.ground.height = read_in.ground.y;
    r.ground.about = read_in.ground.z;
    r.toward = read_in.ground.w;
    r.near = read_in.more.x;
    r.far = read_in.more.y;
    r.wide = read_in.more.z;
    r.ground.normal = read_in.normal_hair.xy;
    r.ground.hair_ahead = read_in.normal_hair.zw;
    r.ground.hair_ahead_most = read_in.hair_most.xy;
    for (var i = 0; i < 12; i++) {
        r.ground.ahead[i] = read_in.ahead[i / 4][i % 4];
        r.ground.ahead_most[i] = read_in.ahead[3 + i / 4][i % 4];
    }
    r.behind = read_in.behind;
    return lit(r);
}
";

#[test]
fn her_light_shader_lights_pixels_as_every_port_does() {
    // light.wgsl's `lit` on the GPU, each conformance pixel drawn into its own texel of a float target.
    let Some((_one, device, queue)) = crate::tests::gpu() else {
        assert!(std::env::var_os("MYRIAD_REQUIRE_GPU").is_none(), "MYRIAD_REQUIRE_GPU is set but there is no GPU");
        return;
    };
    use wgpu::util::DeviceExt;
    let c = conformance();
    let cases = c["pixels"].as_array().unwrap();
    let count = cases.len() as u32;
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("light conformance"),
        source: wgpu::ShaderSource::Wgsl(format!("{}\n{CONFORMANCE_FS}", include_str!("../light/light.wgsl")).into()),
    });
    let format = wgpu::TextureFormat::Rgba32Float;
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("light conformance"),
        layout: None,
        vertex: wgpu::VertexState { module: &module, entry_point: Some("light_vs"), compilation_options: Default::default(), buffers: &[] },
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(wgpu::FragmentState { module: &module, entry_point: Some("conformance_fs"), compilation_options: Default::default(), targets: &[Some(format.into())] }),
        multiview_mask: None,
        cache: None,
    });
    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d { width: count, height: 1, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = target.create_view(&Default::default());
    let mut groups = Vec::new();
    for case in cases {
        let s = sample(&case["sample"]);
        let l = Light::resolve(&case["light"]);
        let buffer = |contents: &[f32]| device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: None, contents: bytemuck::cast_slice(contents), usage: wgpu::BufferUsages::UNIFORM });
        let (u, r) = (buffer(&light::uniforms(&l, 1000.0, 1400.0, s.surface.is_some(), 0.0)), buffer(&read_floats(&s)));
        let group = |index: u32, b: &wgpu::Buffer| device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &pipeline.get_bind_group_layout(index), entries: &[wgpu::BindGroupEntry { binding: 0, resource: b.as_entire_binding() }] });
        groups.push((group(0, &u), group(1, &r)));
    }
    let mut encoder = device.create_command_encoder(&Default::default());
    {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: None,
            color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &view, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store } })],
            ..Default::default()
        });
        pass.set_pipeline(&pipeline);
        for (i, (u, r)) in groups.iter().enumerate() {
            pass.set_viewport(i as f32, 0.0, 1.0, 1.0, 0.0, 1.0);
            pass.set_bind_group(0, u, &[]);
            pass.set_bind_group(1, r, &[]);
            pass.draw(0..3, 0..1);
        }
    }
    let row = (count * 16).div_ceil(256) * 256;
    let buffer = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: row as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
    encoder.copy_texture_to_buffer(
        target.as_image_copy(),
        wgpu::TexelCopyBufferInfo { buffer: &buffer, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: Some(1) } },
        wgpu::Extent3d { width: count, height: 1, depth_or_array_layers: 1 },
    );
    queue.submit([encoder.finish()]);
    buffer.slice(..).map_async(wgpu::MapMode::Read, |r| r.unwrap());
    device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    let data = buffer.slice(..).get_mapped_range().unwrap();
    let got: &[f32] = bytemuck::cast_slice(&data[..(count * 16) as usize]);
    let mut worst = 0f64;
    for (i, case) in cases.iter().enumerate() {
        for k in 0..4 {
            let d = (got[i * 4 + k] as f64 - n(&case["lit"][k])).abs();
            worst = worst.max(d);
            assert!(d <= 1.0 / 255.0, "{} {}: {} want {}", case["light"], case["sample"], got[i * 4 + k], case["lit"][k]);
        }
    }
    eprintln!("light shader: worst {worst:e} over {count} pixels");
}

#[test]
fn a_layer_whose_rectangle_is_missing_a_part_or_lies_off_the_atlas_is_passed_over() {
    // As `makeFigureLightAtlas` does in doubles: NaN anywhere, or a rectangle off the atlas, draws nothing.
    let (w, h) = (16, 16);
    let pixels = vec![255u8; w * h * 4];
    let layer = |atlas: [f64; 4]| crate::light::AtlasLayer { atlas: Some(atlas), role: "body".into(), depth: None };
    for atlas in [[f64::NAN, 0.0, 0.5, 0.5], [0.0, f64::NAN, 0.5, 0.5], [0.0, 0.0, 0.5, f64::NAN], [1e300, 0.0, 0.5, 0.5], [f64::INFINITY, 0.0, 0.5, 0.5]] {
        assert!(crate::light::make_atlas(&pixels, w, h, &[layer(atlas)]).iter().all(|&b| b == 0), "{atlas:?}");
    }
    assert!(crate::light::make_atlas(&pixels, w, h, &[layer([0.0, 0.0, 0.5, 0.5])]).iter().any(|&b| b != 0));
}

#[test]
fn the_atlas_is_read_as_the_typescript_player_reads_it_for_how_large_it_is_drawn() {
    // atlasSampling.test.ts: Catmull-Rom only drawn larger, a LOD bias only drawn smaller than 2^−0.4, at most half a level.
    use crate::render::plan_atlas_sampling as plan;
    assert_eq!(plan(2.0), (1.0, 0.0));
    assert_eq!(plan(1.2), (1.0, 0.0));
    for m in [1.05, 1.0, 0.8, 2f64.powf(-0.4)] {
        assert_eq!(plan(m), (0.0, 0.0), "m {m}");
    }
    let (variant, bias) = plan(0.65);
    assert_eq!(variant, 2.0);
    assert!((bias as f64 + ((1.0f64 / 0.65).log2() - 0.4)).abs() < 1e-6);
    assert!((bias + 0.2215).abs() < 1e-4);
    assert_eq!(plan(0.53), (2.0, -0.5));
    assert_eq!(plan(0.31), (2.0, -0.5));
    for nonsense in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert_eq!(plan(nonsense).1, 0.0, "{nonsense}");
    }
    // A finer layer: from 1.9 times the rest's density, both ways; a level down, and little by little finer as it is drawn larger.
    use crate::render::{atlas_finer_level as level, atlas_layer_finer as finer, FINER_FULL_FROM, FINER_MIX_FROM};
    let files = ["manifest.json", "atlas.png"].map(|name| std::fs::read(format!("{}{name}", crate::tests_frame::TEST_FIGURE)).unwrap());
    let mut layer = crate::Rig::read(&files[0], &files[1]).unwrap().playback.layers[0].clone();
    (layer.w, layer.h) = (100.0, 50.0);
    let mut at = |across: f32, down: f32, texels: f64| {
        (layer.atlas.w, layer.atlas.h) = (across * 100.0 / 1000.0, down * 50.0 / 500.0);
        finer(&layer, (1000.0, 500.0), texels)
    };
    assert_eq!([at(1.0, 1.0, 1.0), at(1.7, 1.7, 1.0), at(2.0, 1.0, 1.0), at(1.0, 2.0, 1.0), at(2.0, 2.0, 1.0), at(2.0, 2.0, 2.0)], [false, false, false, false, true, false]);
    assert_eq!([at(1.89, 1.89, 1.0), at(1.91, 1.89, 1.0), at(1.89, 1.91, 1.0), at(1.91, 1.91, 1.0)], [false, false, false, true]);
    assert_eq!([level(1.2), level(FINER_MIX_FROM), level(FINER_FULL_FROM), level(2.0)], [1.0, 1.0, 0.0, 0.0]);
    assert!((level(1.65) - 0.504_15).abs() < 1e-4, "half way, both: {}", level(1.65));
}

/// `createCutTexture`: a cut piece's picture is as it always was; one of a finer layer has levels, of an even picture.
#[test]
fn a_piece_cut_out_of_a_finer_layer_has_levels() {
    let files = ["manifest.json", "atlas.png"].map(|name| std::fs::read(format!("{}{name}", crate::tests_frame::TEST_FIGURE)).unwrap());
    let mut rig = crate::Rig::read(&files[0], &files[1]).unwrap();
    // (Any drawing will do, taken an odd number of pixels across.)
    let across = rig.atlas.width as f64;
    let wide = |l: &crate::package::Layer| (l.atlas.w as f64 * across).round() as u32;
    let odd = rig.playback.layers.iter().position(|l| l.cut.is_none() && wide(l) > 8).expect("a layer with a drawing");
    let taken = (wide(&rig.playback.layers[odd]) - 1) | 1;
    rig.playback.layers[odd].atlas.w = (taken as f64 / across) as f32;
    for layer in &mut rig.playback.layers {
        layer.cut = None;
    }
    rig.playback.layers[odd].cut = Some(crate::package::Cut { from: "face".into(), anchor: [0.0, 0.0] });
    let mut finer = vec![false; rig.playback.layers.len()];
    let cut = |finer: &[bool]| crate::render::cut_pictures(&rig.playback, &rig.atlas, finer).pop().unwrap();
    let (at, even, uv) = cut(&finer);
    assert_eq!((at, even.mip, uv), (odd, false, [0.0, 0.0, 1.0, 1.0]));
    finer[odd] = true;
    let (_, levelled, uv) = cut(&finer);
    assert!(levelled.mip && levelled.premultiplied);
    assert_eq!((levelled.width, levelled.height), (even.width + 1, even.height.next_multiple_of(2)));
    assert_eq!(uv, [0.0, 0.0, even.width as f32 / levelled.width as f32, even.height as f32 / levelled.height as f32]);
    let (row, wider) = (even.width as usize * 4, levelled.width as usize * 4);
    for y in 0..even.height as usize {
        assert_eq!(levelled.pixels[y * wider..][..row], even.pixels[y * row..][..row]);
        assert_eq!(levelled.pixels[y * wider + row..][..4], [0; 4]);
    }
}

#[test]
fn her_light_goes_on_easing_on_the_renderer_made_for_the_next_package() {
    let Some((_one, device, queue)) = crate::tests::gpu() else {
        eprintln!("no GPU here; skipped");
        return;
    };
    let files = ["manifest.json", "atlas.png"].map(|name| std::fs::read(format!("{}{name}", crate::tests_frame::TEST_FIGURE)).unwrap());
    let rig = crate::Rig::read(&files[0], &files[1]).unwrap();
    let mesh = crate::Mesh::build(&rig.playback).unwrap();
    let made = || crate::Renderer::new(&device, &queue, crate::ATLAS_FORMAT, &rig, &mesh).unwrap();
    let mut first = made();
    first.set_light(&serde_json::json!({ "key": { "strength": 0.6 }, "rim": { "strength": 0.5 } }), true);
    first.set_light(&serde_json::json!({ "angle": 60, "key": { "strength": 0.2 } }), false);
    first.advance_light(0.05);
    let mut next = made();
    next.take_light(&first);
    // Midway between the two, not at either, then on toward what was asked of the first.
    assert_eq!(next.light(), first.light());
    assert!(next.light().key_strength < 0.6 && next.light().key_strength > 0.2, "{:?}", next.light());
    for _ in 0..10 {
        first.advance_light(0.05);
        next.advance_light(0.05);
    }
    assert_eq!(next.light(), first.light());
    assert!(next.light().key_strength < 0.5, "{:?}", next.light());
}
