//! Draws a package off screen to a PNG, for setting a frame beside the TypeScript player's:
//! `cargo run --release --example render -- <package dir> '<driver JSON>' <seconds> <width> <height> <out.png>`.
//! The package directory holds `manifest.json` and `atlas.png`; the driver is the TypeScript driver's fields
//! (`docs/driver.json` names them), the rest at rest, set as a host sets them (`BasicDriving::set`): her driver follows
//! them at its rates, her head rides her body and her head and body move with their weight, as the TypeScript player's
//! do. She is held still (not idle, not breathing at all; `PHYSICS=0` holds her soft parts too) and stepped at 60
//! frames a second for `seconds` (`FigurePlayer::tick`), each frame drawn; the PNG, of the last one, is straight (not
//! premultiplied) RGBA.
//! Her body answers a hand she raises (`gestureCarry`), drawn or modelled, as the TypeScript player's does
//! (`FigurePlayer::answer_modelled_arms`: her modelled arms are drawn here). A switch in the driver JSON
//! (`true`/`false`) is set as one.
//! A seventh argument lights her (a `FigureLight` as JSON, taken at once); an eighth, `atlas`, gives
//! her the light atlas made from her package's atlas (`light::atlas_of`). With `LIGHT_OVER` naming a
//! PNG another player drew (straight RGBA, `width` × `height`), only her light is drawn, over that frame.
//! A last argument `script=<JSON>` (`Script`) has what is asked of her on the way, the frames drawn before the last one
//! and her chances, as `scripts/parity.ts` writes it (`scriptOf`).
//! With `POSE_OUT` naming a file, the last frame's own pose is written to it (`FigurePlayer::get_pose`); with `POSE_IN`
//! naming a pose's JSON, any of the three players', that pose is drawn after the last frame (with `POSE_TO` another's,
//! blended `POSE_SHARE` of the way to it), as `scripts/poses.ts` has the TypeScript player draw one.
//! With `GLINTS` set, the highlights found on her jewellery and each frame's glints are written to stderr.

use myriad_figure_player::package::Playback;
use myriad_figure_player::{ATLAS_FORMAT, BasicDriving, BasicFigure, Driver, Driving, FigurePlayer, FigurePose, MotionEnvelope, Prepared, Renderer, Rig, Switches};
use serde_json::Value;

/// The basic driving, but for the thinking sticker and the jaw's boost, which it leaves at 0.
struct Shown {
    basic: BasicDriving,
    spinner: f32,
    jaw_boost: f32,
}

impl Driving for Shown {
    type Measured = BasicFigure;
    fn step(&mut self, dt: f64, time: f64) {
        self.basic.step(dt, time);
    }
    fn current(&self) -> &Driver {
        self.basic.current()
    }
    fn switches(&self) -> &Switches {
        self.basic.switches()
    }
    fn working(&self) -> &Driver {
        self.basic.working()
    }
    fn jaw_boost(&self) -> f32 {
        self.jaw_boost
    }
    fn spinner_level(&self) -> f32 {
        self.spinner
    }
    fn measure(&self, playback: &Playback) -> BasicFigure {
        self.basic.measure(playback)
    }
    fn bind(&mut self, measured: BasicFigure, envelope: &MotionEnvelope) {
        self.basic.bind(measured, envelope);
    }
}

/// What is asked past one frame of a driver set once.
#[derive(serde::Deserialize)]
struct Script {
    /// Her chances, in turn and over again.
    random: Vec<f64>,
    /// The frames drawn before the last, each a picture.
    shots: Vec<Shot>,
    /// What is asked of her, in order.
    then: Vec<Asked>,
}

impl Default for Script {
    fn default() -> Script {
        Script { random: vec![0.5], shots: Vec::new(), then: Vec::new() }
    }
}

/// The picture of the frame with which `frames` are drawn.
#[derive(serde::Deserialize)]
struct Shot {
    frames: usize,
    file: String,
}

/// What is asked once `frames` are drawn, before the next (`ParityStep`, scripts/parity.page.ts).
#[derive(serde::Deserialize)]
struct Asked {
    frames: usize,
    package: Option<Next>,
    #[serde(default)]
    driver: serde_json::Map<String, Value>,
    #[serde(default, deserialize_with = "given")]
    pointer: Option<Value>,
    spinner: Option<f32>,
    #[serde(rename = "jawBoost")]
    jaw_boost: Option<f32>,
    #[serde(default)]
    blink: bool,
    #[serde(default, deserialize_with = "given")]
    light: Option<Value>,
    #[serde(default)]
    immediate: bool,
    #[serde(default)]
    atlas: bool,
}

/// A package, and the size she is then drawn at.
#[derive(serde::Deserialize)]
struct Next {
    dir: String,
    width: u32,
    height: u32,
}

/// A field given, if only as null (which asks for none of it).
fn given<'de, D: serde::Deserializer<'de>>(value: D) -> Result<Option<Value>, D::Error> {
    serde::Deserialize::deserialize(value).map(Some)
}

/// Sets her driver's numbers and switches by the names `docs/driver.json` has.
fn set(player: &mut FigurePlayer<Shown>, fields: &serde_json::Map<String, Value>) {
    let driving = &mut player.driving_mut().basic;
    for (name, value) in fields {
        // A switch the case sets (`physics: false`), or a number.
        let set = match value.as_bool() {
            Some(on) => driving.set_switch(name, on),
            None => driving.set(name, value.as_f64().unwrap() as f32),
        };
        assert!(set, "{name}");
    }
}

/// Her package's two files.
fn package(dir: &std::path::Path) -> [Vec<u8>; 2] {
    ["manifest.json", "atlas.png"].map(|name| std::fs::read(dir.join(name)).unwrap())
}

fn target(device: &wgpu::Device, (width, height): (u32, u32)) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: ATLAS_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    })
}

fn main() {
    let mut args: Vec<String> = std::env::args().collect();
    let script: Script = match args.last().and_then(|last| last.strip_prefix("script=")) {
        Some(json) => {
            let script = serde_json::from_str(json).unwrap();
            args.pop();
            script
        }
        None => Script::default(),
    };
    let (args, light) = if args.len() > 7 { (&args[..7], Some(&args[7..])) } else { (&args[..], None) };
    let [_, dir, driver, seconds, width, height, out] = args else {
        eprintln!("usage: render <package dir> '<driver JSON>' <seconds> <width> <height> <out.png> ['<light JSON>' [atlas]] [script='<JSON>']");
        std::process::exit(2);
    };
    let mut files = package(std::path::Path::new(dir));
    // Her driver followed at its rates, her head and body with their weight, as the TypeScript player's are.
    let mut chances = script.random.into_iter().cycle();
    let driving = Shown { basic: BasicDriving::new(move || chances.next().expect("a chance")), spinner: 0.0, jaw_boost: 0.0 };
    let mut player = FigurePlayer::with_driving(Rig::read(&files[0], &files[1]).unwrap(), driving).unwrap();
    for switch in ["breathing", "torsoBreath", "hairWind", "idleSway", "autoBlink", "followPointer", "talking"] {
        assert!(player.driving_mut().basic.set_switch(switch, false), "{switch}");
    }
    assert!(player.driving_mut().basic.set_switch("physics", std::env::var("PHYSICS").map_or(true, |v| v != "0")));
    // Her modelled arms are drawn here (`Renderer`), and her body answers them.
    player.answer_modelled_arms(true);
    let glints = std::env::var_os("GLINTS").is_some();
    if glints {
        for (layer, spots) in &player.rig().playback.glints {
            eprintln!("spots {} {spots:?}", player.rig().playback.layers[*layer].name);
        }
    }
    set(&mut player, serde_json::from_str::<Value>(driver).unwrap().as_object().unwrap());

    let mut size: (u32, u32) = (width.parse().unwrap(), height.parse().unwrap());
    let instance = wgpu::Instance::default();
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())).expect("a GPU");
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor { required_limits: Renderer::limits(&adapter), ..Default::default() })).unwrap();
    // A renderer for the package she has. `BUST_FADE=1`: a bust's lower edge fades, as a host asks with `set_bust_fade`.
    let renderer_of = |player: &FigurePlayer<Shown>| {
        let mut renderer = Renderer::new(&device, &queue, ATLAS_FORMAT, player.rig(), player.mesh()).unwrap();
        renderer.set_bust_fade(std::env::var_os("BUST_FADE").is_some());
        renderer
    };
    let light_atlas = |renderer: &mut Renderer, [manifest, atlas]: &[Vec<u8>; 2]| {
        let (w, h, atlas) = myriad_figure_player::light::atlas_of(manifest, atlas).unwrap();
        if let Some(path) = std::env::var_os("LIGHT_ATLAS_OUT") {
            std::fs::write(path, &atlas).unwrap();
        }
        renderer.set_light_atlas(&device, &queue, Some((w, h, &atlas)));
    };
    let mut renderer = renderer_of(&player);
    if let Some(light) = light {
        renderer.set_light(&serde_json::from_str(&light[0]).unwrap(), true);
        if light.get(1).is_some_and(|a| a == "atlas") {
            light_atlas(&mut renderer, &files);
        }
    }
    let mut texture = target(&device, size);
    let seconds: f64 = seconds.parse().unwrap();
    let frames = (seconds * 60.0).round().max(1.0) as usize;
    let light_over = std::env::var_os("LIGHT_OVER");
    let mut view = texture.create_view(&Default::default());
    let mut time = 0.0;
    let mut then = script.then.into_iter().peekable();
    for i in 1..=frames {
        while let Some(asked) = then.next_if(|asked| asked.frames < i) {
            if let Some(next) = asked.package {
                // As a host swaps her package (the README): her player takes it, and a renderer is made for it, which
                // goes on with her light as it was and is asked for the fade again.
                files = package(std::path::Path::new(&next.dir));
                player.swap(Prepared::read(&files[0], &files[1]).unwrap());
                let last = std::mem::replace(&mut renderer, renderer_of(&player));
                renderer.take_light(&last);
                size = (next.width, next.height);
                texture = target(&device, size);
                view = texture.create_view(&Default::default());
            }
            set(&mut player, &asked.driver);
            match asked.pointer.as_ref().map(|at| at.as_array()) {
                Some(Some(at)) => player.driving_mut().basic.set_pointer(at[0].as_f64().unwrap(), at[1].as_f64().unwrap(), true),
                Some(None) => player.driving_mut().basic.set_pointer(0.0, 0.0, false),
                None => {}
            }
            if let Some(level) = asked.spinner {
                player.driving_mut().spinner = level;
            }
            if let Some(boost) = asked.jaw_boost {
                player.driving_mut().jaw_boost = boost;
            }
            if asked.blink {
                let time = player.animation_time();
                player.driving_mut().basic.blink_now(time);
            }
            if let Some(light) = asked.light {
                renderer.set_light(&light, asked.immediate);
            }
            if asked.atlas {
                light_atlas(&mut renderer, &files);
            }
        }
        let pose = player.tick(1.0 / 60.0);
        renderer.advance_light(1.0 / 60.0);
        for g in pose.glints.iter().filter(|_| glints) {
            eprintln!("glint {i} {} {:.4}", player.rig().playback.layers[g.layer].name, g.strength);
        }
        time = pose.time;
        // Every frame is drawn, as a host draws her and the TypeScript player each tick: her renderer keeps some of her
        // from one frame to the next (how a modelled arm's elbow turned).
        if light_over.is_none() {
            renderer.draw(&device, &queue, &view, size, &pose, player.positions());
            device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        }
        for shot in script.shots.iter().filter(|shot| shot.frames == i) {
            write(&device, &queue, &texture, &shot.file);
        }
    }
    if let Some(path) = std::env::var_os("POSE_OUT") {
        std::fs::write(path, player.get_pose().unwrap().to_json()).unwrap();
    }
    let read = |name: &str| std::env::var_os(name).map(|path| FigurePose::from_json(&std::fs::read_to_string(path).unwrap()).unwrap());
    if let Some(mut pose) = read("POSE_IN") {
        if let Some(to) = read("POSE_TO") {
            pose = FigurePose::blend(&pose, &to, std::env::var("POSE_SHARE").map_or(0.5, |v| v.parse().unwrap()));
        }
        let shown = player.pose_frame(&pose).expect("a pose of this package");
        renderer.draw(&device, &queue, &view, size, &shown.pose, &shown.positions);
    }
    if let Some(path) = light_over {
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
        renderer.light_over(&device, &queue, &view, size, &frame, time);
    }
    write(&device, &queue, &texture, out);
}

/// The frame drawn on `texture` as a straight RGBA PNG.
fn write(device: &wgpu::Device, queue: &wgpu::Queue, texture: &wgpu::Texture, out: &str) {
    let (w, h) = (texture.width(), texture.height());
    let row = (w * 4).div_ceil(256) * 256;
    let buffer = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: (row * h) as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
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
