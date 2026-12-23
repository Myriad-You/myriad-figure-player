//! Her canvas as the web's is drawn (`render::SAMPLES`): four samples a pixel, upside down, then turned
//! back the right way up; what is read from a target drawn the right way up (her eye mask) read there
//! with its rows turned, and what is placed on her (the thinking sticker) where it is placed.

use crate::Driver;
use crate::mesh::Mesh;
use crate::package::{Atlas, Playback, Rig};
use crate::render::{ATLAS_FORMAT, Renderer};
use crate::stage::{Pose, Sticker};
use crate::tests::{gpu, layer, manifest, png_bytes, png_of, staged};
use crate::tests_pose::read_back;

/// Where the GPU puts a pixel's four samples (WebGPU's standard pattern, as Metal's and Direct3D's
/// default), from its top left corner, rows down. (A GLES driver may place them otherwise; the test of
/// her canvas's coverage holds for this pattern.)
const SAMPLE_POSITIONS: [[f64; 2]; 4] = [[0.375, 0.125], [0.875, 0.375], [0.125, 0.625], [0.625, 0.875]];

/// `rig` drawn with `pose` at `positions` into a `w` × `h` target, read back: straight rows of
/// premultiplied RGBA. None where this machine has no GPU (which `MYRIAD_REQUIRE_GPU` does not allow).
fn drawn(rig: &Rig, pose: &Pose, positions: &[[f32; 2]], (w, h): (u32, u32)) -> Option<Vec<u8>> {
    let Some((_one_at_a_time, device, queue)) = gpu() else {
        assert!(std::env::var_os("MYRIAD_REQUIRE_GPU").is_none(), "MYRIAD_REQUIRE_GPU is set and no GPU adapter was found");
        eprintln!("no GPU here; skipped");
        return None;
    };
    let mut renderer = Renderer::new(&device, &queue, ATLAS_FORMAT, rig, &Mesh::build(&rig.playback).unwrap()).unwrap();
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
    renderer.draw(&device, &queue, &target.create_view(&Default::default()), (w, h), pose, positions);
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
    Some((0..h as usize).flat_map(|y| data[y * row as usize..][..w as usize * 4].to_vec()).collect())
}

/// `rig` at rest, still: neither rolled, bent nor lifted.
fn still(rig: &Rig) -> (Pose, Vec<[f32; 2]>) {
    let (mut pose, _) = staged(&rig.playback, None, &Driver::default(), 0.0);
    pose.bend[3] = 0.0;
    pose.lift[3] = 0.0;
    pose.pitch = [0.0; 4];
    (pose, Mesh::build(&rig.playback).unwrap().rest)
}

/// Her face, opaque, slanted into a parallelogram on a target as large as her canvas is at a fifth: each
/// pixel along its edges is as opaque as how many of its samples, mirrored top to bottom, lie inside it.
/// Drawn the right way up the samples would be others, at least some twenty pixels' worth.
#[test]
fn her_canvas_is_drawn_with_four_samples_a_pixel_upside_down_as_the_webs_is() {
    let rig = Rig { playback: Playback::read(&manifest(vec![layer("face", "face", None, None, [0.0, 0.0, 300.0, 400.0])])).unwrap(), atlas: Atlas::decode(&png_bytes(4, 4, [0, 255, 0, 255])).unwrap() };
    let (pose, rest) = still(&rig);
    // In target pixels: its top left corner, its width, height and slant across its height.
    let (x0, y0, width, height, slant) = (10.3f64, 12.37, 30.1, 50.29, 13.7);
    let positions: Vec<[f32; 2]> = rest
        .iter()
        .map(|p| {
            let (u, v) = (p[0] as f64 / 300.0, p[1] as f64 / 400.0);
            [((x0 + u * width + v * slant) * 5.0) as f32, ((y0 + v * height) * 5.0) as f32]
        })
        .collect();
    let (w, h) = (60u32, 80u32);
    let Some(pixels) = drawn(&rig, &pose, &positions, (w, h)) else { return };
    let inside = |x: f64, y: f64| {
        let v = (y - y0) / height;
        let u = (x - x0 - v * slant) / width;
        (0.0..=1.0).contains(&u) && (0.0..=1.0).contains(&v)
    };
    let covered = |x: u32, y: u32, mirrored: bool| SAMPLE_POSITIONS.iter().filter(|s| inside(x as f64 + s[0], y as f64 + if mirrored { 1.0 - s[1] } else { s[1] })).count();
    // How far a point is from the nearest of its edges: one closer than a hundredth of a pixel lies
    // where the GPU's rounding of her vertices decides it, not this.
    let slanted = (1.0 + (slant / height).powi(2)).sqrt();
    let off_edge = |x: f64, y: f64| {
        let along = x - x0 - (y - y0) / height * slant;
        [(y - y0).abs(), (y - y0 - height).abs(), along.abs() / slanted, (along - width).abs() / slanted].into_iter().fold(f64::INFINITY, f64::min)
    };
    let near_edge = |x: u32, y: u32| SAMPLE_POSITIONS.iter().any(|s| [s[1], 1.0 - s[1]].iter().any(|&sy| off_edge(x as f64 + s[0], y as f64 + sy) < 0.01));
    let (mut apart, mut edges) = (0, 0);
    for y in 0..h {
        for x in 0..w {
            if near_edge(x, y) {
                continue;
            }
            let n = covered(x, y, true);
            edges += usize::from(n > 0 && n < 4);
            let alpha = pixels[((y * w + x) * 4 + 3) as usize];
            let expected = (n as f64 * 255.0 / 4.0).round() as u8;
            assert!(alpha.abs_diff(expected) <= 1, "({x}, {y}): alpha {alpha}, {n} of its samples mirrored inside ({} the right way up)", covered(x, y, false));
            apart += usize::from(n != covered(x, y, false));
        }
    }
    assert!(edges > 60, "only {edges} pixels along its edges checked");
    assert!(apart >= 20, "only {apart} pixels tell upside down from the right way up");
}

/// Her left eye's white on her canvas's top quarter only, her iris over all of it: the iris shows over
/// the white alone, not where the white would lie with her eye mask read the wrong way up (the bottom
/// quarter).
#[test]
fn her_iris_is_kept_to_her_eye_white_on_her_canvas_drawn_upside_down() {
    let mut white = layer("eyewhite-L", "eyewhite", Some("L"), None, [0.0, 0.0, 300.0, 100.0]);
    white["atlas"] = serde_json::json!({"x": 0.0, "y": 0.0, "w": 0.5, "h": 0.5});
    let mut iris = layer("irides-L", "irides", Some("L"), None, [0.0, 0.0, 300.0, 400.0]);
    iris["atlas"] = serde_json::json!({"x": 0.5, "y": 0.0, "w": 0.5, "h": 0.5});
    // White on the left of the atlas, red on the right.
    let rgba: Vec<u8> = (0..16).flat_map(|i| if i % 4 < 2 { [255, 255, 255, 255] } else { [255, 0, 0, 255] }).collect();
    let rig = Rig::read(&manifest(vec![white, iris]), &png_of(4, 4, &rgba)).unwrap();
    let (pose, rest) = still(&rig);
    let (w, h) = (60u32, 80u32);
    let Some(pixels) = drawn(&rig, &pose, &rest, (w, h)) else { return };
    let at = |x: u32, y: u32| &pixels[((y * w + x) * 4) as usize..][..4];
    // Over the white: red.
    for y in 1..19 {
        let p = at(30, y);
        assert!(p[0] > 240 && p[1] < 15 && p[3] > 240, "row {y}: {p:?}");
    }
    // Below it, its mirrored place too: nothing.
    for y in 22..h {
        for x in 0..w {
            assert_eq!(at(x, y), [0, 0, 0, 0], "({x}, {y})");
        }
    }
}

/// A crying eye's tear is drawn back along its layer, so its rows lie closer than the layer's own: it is read from the
/// atlas at the level its own place asks for (GL's `texture` there, `sceneFragment`'s cry), where rows a texel high run
/// together, not at the layer's, where they stand apart.
#[test]
fn her_tears_are_read_at_the_level_their_own_stretch_asks_for() {
    let mut eye = layer("eye-cry-L", "eye-cry", Some("L"), Some("eyeCry"), [0.0, 0.0, 300.0, 400.0]);
    eye["atlas"] = serde_json::json!({"x": 0.0, "y": 0.0, "w": 1.0, "h": 1.0});
    // A texel of the atlas to a pixel of the target, its rows two blues in turn, both water.
    let (w, h) = (300u32, 400u32);
    let rgba: Vec<u8> = (0..h).flat_map(|y| (0..w).flat_map(move |_| if y % 2 == 0 { [40, 120, 240, 255] } else { [40, 240, 240, 255] })).collect();
    let rig = Rig::read(&manifest(vec![eye]), &png_of(w, h, &rgba)).unwrap();
    let (mut pose, rest) = still(&rig);
    pose.layers[0][0] = 1.0;
    // At the start of a tear's cycle: neither stretched further nor fallen.
    pose.cry = [0.0, 1.0];
    let Some(pixels) = drawn(&rig, &pose, &rest, (w, h)) else { return };
    let green = |y: u32| pixels[((y * w + w / 2) * 4 + 1) as usize] as i32;
    let stands_out = (160..240).map(|y| (green(y) - 180).abs()).max().unwrap();
    // (How far together is the GPU's own: it has some leave in how it reads a footprint longer than wide.)
    assert!(stands_out < 54, "{stands_out} of 60");
}

/// The thinking sticker on her canvas's upper part is drawn there, and nothing where it would lie were
/// it not turned with her canvas (its mirrored place).
#[test]
fn her_thinking_sticker_is_where_it_is_placed_on_her_canvas_drawn_upside_down() {
    // Her face a band across her middle, clear of both.
    let rig = Rig { playback: Playback::read(&manifest(vec![layer("face", "face", None, None, [0.0, 180.0, 300.0, 40.0])])).unwrap(), atlas: Atlas::decode(&png_bytes(4, 4, [0, 255, 0, 255])).unwrap() };
    let (mut pose, rest) = still(&rig);
    pose.sticker = Some(Sticker { at: [150.0, 80.0], size: 30.0, amount: 1.0, phase: 0.0 });
    let (w, h) = (60u32, 80u32);
    let Some(pixels) = drawn(&rig, &pose, &rest, (w, h)) else { return };
    let shown = |rows: std::ops::Range<u32>| rows.flat_map(|y| (0..w).map(move |x| (x, y))).filter(|&(x, y)| pixels[((y * w + x) * 4 + 3) as usize] > 0).count();
    // Its ring, 2.4 to 5.4 pixels out from (30, 16).
    let ring = shown(8..25);
    assert!(ring > 40, "{ring} pixels of it where it is placed");
    assert_eq!(shown(55..72), 0, "where it would lie turned the wrong way");
}

/// Her canvas drawn upside down, as she is (`SAMPLES`), a vertex lands where the web's does on Metal: 2 / c first, then
/// her place by it and one in one fused step (`on_canvas`). Some thousand triangles drawn by `vs`, each pixel how far
/// across its triangle it is, are on Metal to the bit those drawn at the places that arithmetic gives here; elsewhere all
/// but the same. Drawn at the places dividing first (`1 - p / c * 2`) gives, some are others, so this would see it in
/// y; in x, on a canvas 1024 wide, both come to the same. (The right way up Metal fuses that too, and nothing is seen.)
#[test]
fn a_vertex_is_put_on_her_canvas_where_the_webs_is() {
    let source = include_str!("../render/rig.wgsl");
    // Both places of this shader where a point of her canvas is drawn, the thinking sticker's too, go by the one function.
    assert_eq!((source.matches("out.position = ").count(), source.matches("out.position = on_canvas(p);").count()), (2, 2));
    let Some((_one_at_a_time, device, queue)) = gpu() else {
        assert!(std::env::var_os("MYRIAD_REQUIRE_GPU").is_none(), "MYRIAD_REQUIRE_GPU is set and no GPU adapter was found");
        eprintln!("no GPU here; skipped");
        return;
    };
    if device.limits().max_texture_dimension_2d < 8192 {
        eprintln!("no viewport of 8192 here; skipped");
        return;
    }
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: None,
        source: wgpu::ShaderSource::Wgsl(
            format!(
                "{source}
@vertex fn put(@location(0) position: vec2<f32>, @location(1) uv: vec2<f32>, @location(2) layer: u32) -> Out {{
    var out: Out;
    out.position = vec4<f32>(position, 0.0, 1.0);
    out.uv = uv;
    return out;
}}
@fragment fn across(in: Out) -> @location(0) vec4<f32> {{ return vec4<f32>(in.uv, 0.0, 1.0); }}
"
            )
            .into(),
        ),
    });
    // The last eighth of her canvas, drawn `SCALE` times as large as the target: a last place of `p / c` is then some
    // 1/2000 of a pixel. A triangle to each cell of 32 pixels. (Of these sides a GPU's 1 / c is the one rounded here; of
    // some others Apple's is a last place off.)
    const SCALE: f32 = 8.0;
    let (canvas, side) = ([1024.0f32, 1536.0], 1024u32);
    let cells = side / 32;
    let mut seed = 1u32;
    let mut random = || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 8) as f32 / (1 << 24) as f32
    };
    // Where each vertex is on her canvas; in clip space as the web's is; and as dividing first has it.
    let mut vertices = [Vec::<[f32; 5]>::new(), Vec::new(), Vec::new()];
    for cell in 0..cells * cells {
        let corner = [cell % cells, cell / cells].map(|c| c as f32 * 32.0 + (SCALE - 1.0) * side as f32);
        for at in [[0.0, 0.0], [16.0, 0.0], [0.0, 16.0]] {
            let p: [f32; 2] = std::array::from_fn(|i| (corner[i] + at[i] + random() * 15.0) / (SCALE * side as f32) * canvas[i]);
            let (across, per) = (random() + 1.0, canvas.map(|c| 2.0 * (1.0 / c)));
            vertices[0].push([p[0], p[1], across, 0.0, 0.0]);
            vertices[1].push([p[0].mul_add(per[0], -1.0), -(-p[1]).mul_add(per[1], 1.0), across, 0.0, 0.0]);
            vertices[2].push([p[0] / canvas[0] * 2.0 - 1.0, -(1.0 - p[1] / canvas[1] * 2.0), across, 0.0, 0.0]);
        }
    }
    let buffer = |bytes: &[u8], usage| {
        let buffer = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: bytes.len() as u64, usage: usage | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        queue.write_buffer(&buffer, 0, bytes);
        buffer
    };
    let mut frame = [0.0f32; crate::render::FRAME_NUMBERS + crate::render::SHARES];
    frame[..2].copy_from_slice(&canvas);
    let frame = buffer(bytemuck::cast_slice(&frame), wgpu::BufferUsages::UNIFORM);
    let upside_down = || wgpu::PipelineCompilationOptions { constants: &[("rows", -1.0)], ..Default::default() };
    let drawn = |entry: &str, vertices: &[[f32; 5]]| {
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: None,
            layout: None,
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some(entry),
                compilation_options: upside_down(),
                buffers: &[Some(wgpu::VertexBufferLayout { array_stride: 20, step_mode: wgpu::VertexStepMode::Vertex, attributes: &wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x2, 2 => Uint32] })],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState { module: &shader, entry_point: Some("across"), compilation_options: upside_down(), targets: &[Some(wgpu::TextureFormat::R32Float.into())] }),
            multiview_mask: None,
            cache: None,
        });
        let target = device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d { width: side, height: side, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R32Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = target.create_view(&Default::default());
        let (count, vertices) = (vertices.len() as u32, buffer(bytemuck::cast_slice(vertices), wgpu::BufferUsages::VERTEX));
        let mut encoder = device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &view, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store } })],
                ..Default::default()
            });
            pass.set_pipeline(&pipeline);
            let shown = SCALE * side as f32;
            pass.set_viewport(side as f32 - shown, 0.0, shown, shown, 0.0, 1.0);
            if entry == "vs" {
                let entries = [wgpu::BindGroupEntry { binding: 0, resource: frame.as_entire_binding() }];
                pass.set_bind_group(0, &device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &pipeline.get_bind_group_layout(0), entries: &entries }), &[]);
            }
            pass.set_vertex_buffer(0, vertices.slice(..));
            pass.draw(0..count, 0..1);
        }
        queue.submit([encoder.finish()]);
        read_back(&device, &queue, &target, (side, side)).as_chunks::<4>().0.iter().map(|v| f32::from_le_bytes(*v)).collect::<Vec<f32>>()
    };
    let [hers, webs, divided] = [("vs", &vertices[0]), ("put", &vertices[1]), ("put", &vertices[2])].map(|(entry, vertices)| drawn(entry, vertices));
    assert!(webs.iter().filter(|v| **v > 0.0).count() > 50_000);
    // Off Metal a driver may round a fused step twice, and a vertex be a last place off: only a few pixels at the
    // triangles' edges are then others, the more the coarser its steps within a pixel.
    let apart = hers.iter().zip(&webs).filter(|(a, b)| (**a - **b).abs() > 1e-3).count();
    assert!(apart < 1000, "{apart} pixels");
    if cfg!(target_os = "macos") {
        let others = |a: &[f32]| (0..(cells * cells) as usize).filter(|cell| (0..32 * 32).any(|i| { let at = (cell / cells as usize * 32 + i / 32) * side as usize + cell % cells as usize * 32 + i % 32; a[at] != webs[at] })).count();
        assert!(others(&divided) > 10, "dividing first is not seen");
        assert_eq!(others(&hers), 0, "triangles");
    }
}

/// A red face, a blue patch over its right and a green bow over both, on a version 10 package with `drawing`
/// (docs/format.md §5.15), her package's switches where `switched` has them: the bow on the face, on the patch, and on
/// the face below the patch (as DrawingTests.swift has them).
fn bow(drawing: serde_json::Value, switched: &[f64]) -> Option<[[u8; 3]; 3]> {
    let mut package: serde_json::Value = serde_json::from_slice(&manifest(
        [("face", "face", [0.0, 0.0, 300.0, 400.0]), ("patch", "objects", [100.0, 50.0, 100.0, 100.0]), ("bow", "objects", [50.0, 100.0, 100.0, 100.0])]
            .into_iter()
            .enumerate()
            .map(|(i, (name, role, rect))| {
                let mut layer = layer(name, role, None, None, rect);
                layer["atlas"] = serde_json::json!({"x": i as f64 * 0.25, "y": 0, "w": 0.25, "h": 1});
                layer
            })
            .collect(),
    ))
    .unwrap();
    let playback = package["anime25dPlayback"].as_object_mut().unwrap();
    playback.remove("engine");
    playback.extend([("kind".into(), "myriad-figure".into()), ("version".into(), 10.into()), ("credits".into(), serde_json::json!([{"name": "Anime2.5DRig"}])), ("drawing".into(), drawing)]);
    let colours: [[u8; 4]; 4] = [[255, 0, 0, 255], [0, 0, 255, 255], [0, 255, 0, 255], [0; 4]];
    let pixels: Vec<u8> = (0..64 * 16).flat_map(|i| colours[i % 64 / 16]).collect();
    let rig = Rig { playback: Playback::read(package.to_string().as_bytes()).unwrap(), atlas: Atlas::decode(&png_of(64, 16, &pixels)).unwrap() };
    let (mut pose, rest) = still(&rig);
    assert_eq!(pose.switched.len(), switched.len());
    pose.switched = switched.to_vec();
    pose.layers.iter_mut().for_each(|state| state[0] = 1.0);
    let pixels = drawn(&rig, &pose, &rest, (300, 400))?;
    Some([(75, 125), (125, 125), (125, 175)].map(|(x, y)| std::array::from_fn(|i| pixels[(y * 300 + x) * 4 + i])))
}

#[test]
fn a_layer_is_drawn_only_where_its_clip_leaves_it_and_where_its_switch_has_it() {
    let [red, green, blue] = [[255, 0, 0], [0, 255, 0], [0, 0, 255]];
    let check = |drawing: serde_json::Value, switched: &[f64], want: [[u8; 3]; 3]| {
        let Some(got) = bow(drawing.clone(), switched) else { return };
        // (A share of a colour may round either way.)
        assert!(got.iter().flatten().zip(want.iter().flatten()).all(|(a, b)| a.abs_diff(*b) <= 1), "{drawing} {switched:?}: {got:?} for {want:?}");
    };
    let clips = |clips: serde_json::Value| serde_json::json!({"version": 1, "clips": clips});
    check(clips(serde_json::json!([])), &[], [green, green, green]);
    check(clips(serde_json::json!([{"layers": ["bow"], "inside": ["patch"]}])), &[], [red, green, red]);
    check(clips(serde_json::json!([{"layers": ["bow"], "outside": ["patch"]}])), &[], [green, blue, green]);
    check(clips(serde_json::json!([{"layers": ["bow"], "inside": ["face"], "outside": ["patch"]}])), &[], [green, blue, green]);
    // A third clip lies in a second texture.
    check(clips(serde_json::json!([{"layers": ["face"], "outside": ["bow"]}, {"layers": ["patch"], "inside": ["face"]}, {"layers": ["bow"], "outside": ["patch"]}])), &[], [green, blue, green]);
    let moved = serde_json::json!({"version": 1, "switches": [{"layers": ["bow"], "axis": "headYaw", "past": 0.4, "back": 0.3, "under": "patch"}]});
    check(moved.clone(), &[0.0], [green, green, green]);
    check(moved.clone(), &[1.0], [green, blue, green]);
    check(moved.clone(), &[0.25], [green, green, green]);
    check(moved, &[0.75], [green, [0, 128, 128], green]);
}
