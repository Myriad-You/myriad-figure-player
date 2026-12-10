//! Draws a package off screen to a PNG, for setting a frame beside the TypeScript player's:
//! `cargo run --release --example render -- <package dir> '<driver JSON>' <seconds> <width> <height> <out.png>`.
//! The package directory holds `manifest.json` and `atlas.png`; the driver is the TypeScript driver's fields
//! (`docs/driver.json` names them), the rest at rest. She is held still (not idle, not breathing at all) and stepped at
//! 60 frames a second for `seconds`, then drawn; the PNG is straight (not premultiplied) RGBA. Her body answers a hand
//! she raises (`GestureCarry`), as the TypeScript player's does, on top of the driver.
//! A seventh argument lights her (a `FigureLight` as JSON, taken at once); an eighth, `atlas`, gives
//! her the light atlas made from her package's atlas (`light::atlas_of`). With `LIGHT_OVER` naming a
//! PNG another player drew (straight RGBA, `width` × `height`), only her light is drawn, over that frame.
//! With `GLINTS` set, the highlights found on her jewellery and each frame's glints are written to stderr.

use myriad_figure_player::{ATLAS_FORMAT, Driver, GestureCarry, Key, Mesh, Renderer, Rig, Stage, StageFrame};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (args, light) = if args.len() > 7 { (&args[..7], Some(&args[7..])) } else { (&args[..], None) };
    let [_, dir, driver, seconds, width, height, out] = args else {
        eprintln!("usage: render <package dir> '<driver JSON>' <seconds> <width> <height> <out.png>");
        std::process::exit(2);
    };
    let dir = std::path::Path::new(dir);
    let rig = Rig::read(&std::fs::read(dir.join("manifest.json")).unwrap(), &std::fs::read(dir.join("atlas.png")).unwrap()).unwrap();
    let mesh = Mesh::build(&rig.playback).unwrap();
    let mut stage = Stage::new(&rig.playback, &mesh, Some(&rig.atlas));
    let glints = std::env::var_os("GLINTS").is_some();
    if glints {
        for (layer, spots) in &rig.playback.glints {
            eprintln!("spots {} {spots:?}", rig.playback.layers[*layer].name);
        }
    }

    let manifest: serde_json::Value = serde_json::from_str(include_str!("../../docs/driver.json")).unwrap();
    let mut d = Driver::default();
    for (name, value) in serde_json::from_str::<serde_json::Value>(driver).unwrap().as_object().unwrap() {
        let field = manifest["numbers"].as_array().unwrap().iter().find(|f| f["name"] == *name).unwrap_or_else(|| panic!("{name}"));
        let key = field.get("poseV1Key").and_then(|k| k.as_str()).unwrap_or(name);
        let key = *Key::ALL.iter().find(|k| format!("{k:?}") == key).unwrap_or_else(|| panic!("{key}"));
        d[key] = value.as_f64().unwrap() as f32;
    }

    let seconds: f64 = seconds.parse().unwrap();
    let frames = (seconds * 60.0).round().max(1.0) as usize;
    let mut pose = None;
    let mut carry = GestureCarry::default();
    for i in 1..=frames {
        let mut carried = d.clone();
        carry.step(&mut carried, 1.0 / 60.0, stage.raised());
        let mut frame = StageFrame::new(i as f64 / 60.0, 1.0 / 60.0, &carried);
        // Followed (her torso, her posture) and aimed (her closed eyes) without it, as the TypeScript player's do.
        frame.followed = &d;
        frame.target = &d;
        frame.idle = false;
        frame.breathing = false;
        frame.breath = false;
        frame.physics = std::env::var("PHYSICS").map_or(true, |v| v != "0");
        pose = Some(stage.step(&rig.playback, &mesh, &frame));
        for g in pose.iter().flat_map(|p| &p.glints).filter(|_| glints) {
            eprintln!("glint {i} {} {:.4}", rig.playback.layers[g.layer].name, g.strength);
        }
    }
    let pose = pose.unwrap();

    let (w, h): (u32, u32) = (width.parse().unwrap(), height.parse().unwrap());
    let instance = wgpu::Instance::default();
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())).expect("a GPU");
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor { required_limits: Renderer::limits(&adapter), ..Default::default() })).unwrap();
    let mut renderer = Renderer::new(&device, &queue, ATLAS_FORMAT, &rig, &mesh).unwrap();
    // `BUST_FADE=1`: a bust's lower edge fades, as a host asks with `set_bust_fade`.
    renderer.set_bust_fade(std::env::var_os("BUST_FADE").is_some());
    if let Some(light) = light {
        renderer.set_light(&serde_json::from_str(&light[0]).unwrap(), true);
        if light.get(1).is_some_and(|a| a == "atlas") {
            let (w, h, atlas) = myriad_figure_player::light::atlas_of(&std::fs::read(dir.join("manifest.json")).unwrap(), &std::fs::read(dir.join("atlas.png")).unwrap()).unwrap();
            if let Some(path) = std::env::var_os("LIGHT_ATLAS_OUT") {
                std::fs::write(path, &atlas).unwrap();
            }
            renderer.set_light_atlas(&device, &queue, Some((w, h, &atlas)));
        }
    }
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
    if let Some(path) = std::env::var_os("LIGHT_OVER") {
        let decoder = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(path).unwrap()));
        let mut reader = decoder.read_info().unwrap();
        let mut straight = vec![0; reader.output_buffer_size().unwrap()];
        reader.next_frame(&mut straight).unwrap();
        let frame: Vec<u8> = straight
            .chunks(4)
            .flat_map(|p| {
                let a = p[3] as f32 / 255.0;
                [(p[0] as f32 * a).round() as u8, (p[1] as f32 * a).round() as u8, (p[2] as f32 * a).round() as u8, p[3]]
            })
            .collect();
        renderer.light_over(&device, &queue, &target.create_view(&Default::default()), (w, h), &frame, pose.time);
    } else {
        renderer.draw(&device, &queue, &target.create_view(&Default::default()), (w, h), &pose, stage.positions());
    }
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
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for px in data[(y * row) as usize..][..(w * 4) as usize].chunks(4) {
            let a = px[3] as f32 / 255.0;
            let straight = |c: u8| if a > 0.0 { ((c as f32 / a).round()).min(255.0) as u8 } else { 0 };
            rgba.extend_from_slice(&[straight(px[0]), straight(px[1]), straight(px[2]), px[3]]);
        }
    }
    let file = std::fs::File::create(out).unwrap();
    let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), w, h);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header().unwrap().write_image_data(&rgba).unwrap();
}
