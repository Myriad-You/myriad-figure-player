//! `MyriadFigure`: a Myriad figure package drawn live in a 2D scene. The native core (`FigureCore`) computes each
//! frame; this node hands its triangles to Godot's canvas, in order, each with its own material, and draws the masks
//! the irides, her scalp and her brows are clipped by into viewports of their own first (docs/engine-export.md §8).

use std::collections::HashMap;
use std::ops::Range;

use godot::classes::image::Format;
use godot::classes::node::InternalMode;
use godot::classes::sub_viewport::UpdateMode;
use godot::classes::{FileAccess, INode2D, Image, ImageTexture, Node2D, RenderingServer, Shader, ShaderMaterial, SubViewport};
use godot::prelude::*;
use godot::register::info::{PropertyHint, PropertyHintInfo, PropertyInfo};
use myriad_figure_player::FigureCore;
use myriad_figure_player::frame::{ByFace, Channel, Clip, Draw, Frame, Glint, Layout};

use crate::idle::Idle;
use crate::shaders;

/// The parameters as `docs/driver.json` lists them: each number's name, rest and range; each switch's name and rest.
struct Parameters {
    numbers: Vec<(String, f32, f32, f32)>,
    switches: Vec<(String, bool)>,
}

fn parameters() -> &'static Parameters {
    static LIST: std::sync::LazyLock<Parameters> = std::sync::LazyLock::new(|| {
        let manifest: serde_json::Value = serde_json::from_str(include_str!("../../../docs/driver.json")).expect("docs/driver.json is JSON");
        let f = |v: &serde_json::Value| v.as_f64().unwrap_or(0.0) as f32;
        Parameters {
            numbers: manifest["numbers"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|n| (n["name"].as_str().unwrap_or_default().to_owned(), f(&n["rest"]), f(&n["min"]), f(&n["max"])))
                .collect(),
            switches: manifest["switches"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|s| (s["name"].as_str().unwrap_or_default().to_owned(), s["rest"].as_bool().unwrap_or(false)))
                .collect(),
        }
    });
    &LIST
}

/// The switches the core reads; `autoBlink` and `idleSway` are this node's idle; the rest (`followPointer`,
/// `thinking`) are kept, and move nothing.
const CORE_SWITCHES: [&str; 6] = ["breathing", "torsoBreath", "hairWind", "talking", "singing", "physics"];

/// The longest side a mask is drawn at, in pixels. The masks are looked up by canvas position, so their resolution only
/// softens the clip edges a little when she is drawn larger than this.
const MASK_SIDE: f32 = 1024.0;

/// The two shaders, made for each figure. (Not kept for all figures in a static: a Godot object held past the
/// extension's teardown would be released into an engine that is gone, and abort the process as it exits.)
fn shaders() -> (Gd<Shader>, Gd<Shader>) {
    let make = |code: &str| {
        let mut shader = Shader::new_gd();
        shader.set_code(code);
        shader
    };
    (make(shaders::DRAW), make(shaders::MASK))
}

/// A range of triangles ready for the canvas: its indices from its first vertex, and the vertices it spans.
struct Geometry {
    indices: PackedInt32Array,
    vertices: Range<usize>,
    uvs: PackedVector2Array,
}

/// One mask channel: its viewport, the node its draws hang from, and their canvas items.
struct Mask {
    viewport: Gd<SubViewport>,
    canvas: Gd<Node2D>,
    items: Vec<Rid>,
    material: Gd<ShaderMaterial>,
}

/// The painted mouth's block of the atlas, as a small texture of its own that is painted anew as she speaks.
struct Mouth {
    block: [u32; 4],
    texture: Gd<ImageTexture>,
}

/// A package read and set up for drawing. Dropped, it frees what it drew with.
struct Loaded {
    core: FigureCore,
    mouth: Option<Mouth>,
    geometry: HashMap<(u32, u32), Geometry>,
    /// By channel: left eye, right eye, face silhouette, face coverage; all four always drawn into, empty or not.
    masks: [Option<Mask>; 4],
    materials: Materials,
    /// Her jewellery's glints: the draws' shader reading the star (`Layout::star`) in place of the atlas.
    glint: Gd<ShaderMaterial>,
    /// The same on a piece drawn only past her face.
    glint_past: Gd<ShaderMaterial>,
    /// The canvas item every draw hangs from: under this node's own, drawn before any child node of it.
    container: Rid,
    items: Vec<Rid>,
    /// Her scalp's band, as last given to its material.
    crown: Option<[f32; 4]>,
    /// How much her face covers where it hides, as last given to the materials that read it.
    painted: Option<f32>,
    frame: Option<Frame>,
    warned: Vec<&'static str>,
}

impl Drop for Loaded {
    fn drop(&mut self) {
        let mut server = RenderingServer::singleton();
        for item in self.items.drain(..) {
            server.free_rid(item);
        }
        server.free_rid(self.container);
        for mask in self.masks.iter_mut().flatten() {
            for item in mask.items.drain(..) {
                server.free_rid(item);
            }
            // Freed with this node when it is freed; when only the package changes, freed here.
            if mask.viewport.is_instance_valid() {
                mask.viewport.queue_free();
            }
        }
    }
}

/// Not clipped, by the left eye, by the right eye, her scalp, her brows over her hair, what is behind her face on it and
/// past it, her neck fading.
struct Materials {
    plain: Gd<ShaderMaterial>,
    eye: [Gd<ShaderMaterial>; 2],
    crown: Gd<ShaderMaterial>,
    coverage: Gd<ShaderMaterial>,
    on_face: Gd<ShaderMaterial>,
    past_face: Gd<ShaderMaterial>,
    neck: Option<Gd<ShaderMaterial>>,
}

impl Materials {
    /// The draws' materials (the masks' have their own).
    fn all(&mut self) -> impl Iterator<Item = &mut Gd<ShaderMaterial>> {
        [&mut self.plain, &mut self.crown, &mut self.coverage, &mut self.on_face, &mut self.past_face].into_iter().chain(self.eye.iter_mut()).chain(self.neck.iter_mut())
    }
}

fn channel_index(channel: Channel) -> usize {
    match channel {
        Channel::LeftEye => 0,
        Channel::RightEye => 1,
        Channel::FaceSilhouette => 2,
        Channel::FaceCoverage => 3,
    }
}

/// A Myriad figure, drawn from its package (`manifest.json` and `atlas.png`, or a bundle holding them in `figure/`).
/// Its parameters are its properties under `parameters/` and `switches/`, by their `docs/driver.json` names.
#[derive(GodotClass)]
#[class(tool, base = Node2D)]
pub struct MyriadFigure {
    base: Base<Node2D>,
    /// The package's folder: `res://`, `user://` or a path on disk.
    #[export(dir)]
    #[var(set = set_package)]
    package: GString,
    /// She moves on by herself each frame; off, she moves only by `advance`.
    #[export]
    playing: bool,
    /// A bust fades out at its lower edge instead of ending in a cut (off: the cut, as the web player draws it).
    #[export]
    #[var(set = set_bust_fade)]
    bust_fade: bool,
    values: HashMap<String, f32>,
    switches: HashMap<String, bool>,
    idle: Option<Idle>,
    loaded: Option<Loaded>,
}

#[godot_api]
impl INode2D for MyriadFigure {
    fn init(base: Base<Node2D>) -> Self {
        let p = parameters();
        MyriadFigure {
            base,
            package: GString::new(),
            playing: true,
            bust_fade: false,
            values: p.numbers.iter().map(|(n, rest, _, _)| (n.clone(), *rest)).collect(),
            switches: p.switches.iter().map(|(n, rest)| (n.clone(), *rest)).collect(),
            idle: None,
            loaded: None,
        }
    }

    /// Read when she first enters the tree, and again if she left it without her package (a package set while she
    /// was out); leaving the tree keeps her as she is, so a reparented or pooled figure is drawn at once.
    fn enter_tree(&mut self) {
        if self.idle.is_none() {
            // Her own blink and sway: two figures in a scene do not blink together.
            let id = self.base().instance_id().to_i64() as u64;
            self.idle = Some(Idle::new((id ^ (id >> 32)) as u32));
            self.apply_switches();
        }
        if !self.package.is_empty() && self.loaded.is_none() {
            let path = self.package.clone();
            self.load_package(path);
        }
    }

    fn process(&mut self, delta: f64) {
        if self.playing && self.loaded.is_some() {
            self.advance(delta);
        }
    }

    fn on_get_property_list(&mut self) -> Vec<PropertyInfo> {
        let p = parameters();
        let mut list = Vec::with_capacity(p.numbers.len() + p.switches.len());
        for (name, _, min, max) in &p.numbers {
            list.push(
                PropertyInfo::new_export::<f32>(&format!("parameters/{name}"))
                    .with_hint_info(PropertyHintInfo { hint: PropertyHint::RANGE, hint_string: GString::from(format!("{min},{max},0.001").as_str()) }),
            );
        }
        for (name, _) in &p.switches {
            list.push(PropertyInfo::new_export::<bool>(&format!("switches/{name}")));
        }
        list
    }

    fn on_get(&self, property: StringName) -> Option<Variant> {
        let property = property.to_string();
        if let Some(name) = property.strip_prefix("parameters/") {
            return self.values.get(name).map(|v| v.to_variant());
        }
        if let Some(name) = property.strip_prefix("switches/") {
            return self.switches.get(name).map(|v| v.to_variant());
        }
        None
    }

    fn on_set(&mut self, property: StringName, value: Variant) -> bool {
        let property = property.to_string();
        if let Some(name) = property.strip_prefix("parameters/") {
            return value.try_to::<f32>().is_ok_and(|v| self.set_parameter(name.into(), v));
        }
        if let Some(name) = property.strip_prefix("switches/") {
            return value.try_to::<bool>().is_ok_and(|v| self.set_switch(name.into(), v));
        }
        false
    }

    fn on_property_get_revert(&self, property: StringName) -> Option<Variant> {
        let property = property.to_string();
        let p = parameters();
        if let Some(name) = property.strip_prefix("parameters/") {
            return p.numbers.iter().find(|n| n.0 == name).map(|n| n.1.to_variant());
        }
        if let Some(name) = property.strip_prefix("switches/") {
            return p.switches.iter().find(|s| s.0 == name).map(|s| s.1.to_variant());
        }
        None
    }
}

#[godot_api]
impl MyriadFigure {
    #[func]
    fn set_package(&mut self, path: GString) {
        self.package = path.clone();
        if path.is_empty() {
            self.loaded = None;
        } else if self.base().is_inside_tree() {
            self.load_package(path);
        } else {
            // Read when she enters the tree.
            self.loaded = None;
        }
    }

    #[func]
    fn set_bust_fade(&mut self, on: bool) {
        self.bust_fade = on;
        if let Some(loaded) = self.loaded.as_mut() {
            Self::apply_bust_fade(loaded, on);
        }
    }

    /// Reads the package at `path` (a folder holding `manifest.json` and `atlas.png`, or a bundle's folder) and draws
    /// it from the next frame. False, with an error printed, when it cannot.
    #[func]
    pub fn load_package(&mut self, path: GString) -> bool {
        self.loaded = None;
        let dir = path.to_string().trim_end_matches('/').to_owned();
        let dir = if FileAccess::file_exists(&format!("{dir}/figure/manifest.json")) { format!("{dir}/figure") } else { dir };
        let manifest = FileAccess::get_file_as_bytes(&format!("{dir}/manifest.json"));
        let atlas = FileAccess::get_file_as_bytes(&format!("{dir}/atlas.png"));
        if manifest.is_empty() || atlas.is_empty() {
            godot_error!("MyriadFigure: no manifest.json and atlas.png in {dir} (exported? see the plugin's README)");
            return false;
        }
        let core = match FigureCore::read(manifest.as_slice(), atlas.as_slice()) {
            Ok(core) => core,
            Err(error) => {
                godot_error!("MyriadFigure: {dir} is not a figure package: {error:?}");
                return false;
            }
        };
        match self.set_up(core) {
            Some(mut loaded) => {
                Self::apply_bust_fade(&mut loaded, self.bust_fade);
                self.loaded = Some(loaded);
                self.apply_switches();
                true
            }
            None => false,
        }
    }

    /// Whether a package is read and drawn.
    #[func]
    fn is_loaded(&self) -> bool {
        self.loaded.is_some()
    }

    /// Sets a number of `parameters.json` by its name, clamped to its range: where she goes, eased there. False for a
    /// name it does not have.
    #[func]
    pub fn set_parameter(&mut self, name: GString, value: f32) -> bool {
        let name = name.to_string();
        let Some((_, _, min, max)) = parameters().numbers.iter().find(|n| n.0 == name) else { return false };
        if !value.is_finite() {
            return false;
        }
        self.values.insert(name, value.clamp(*min, *max));
        true
    }

    #[func]
    fn get_parameter(&self, name: GString) -> f32 {
        self.values.get(&name.to_string()).copied().unwrap_or(0.0)
    }

    /// Every number's name, in `parameters.json`'s order.
    #[func]
    fn parameter_names(&self) -> PackedStringArray {
        parameters().numbers.iter().map(|n| GString::from(n.0.as_str())).collect()
    }

    /// Every switch's name, in `parameters.json`'s order.
    #[func]
    fn switch_names(&self) -> PackedStringArray {
        parameters().switches.iter().map(|s| GString::from(s.0.as_str())).collect()
    }

    /// Sets a switch of `parameters.json` by its name: `breathing` (she breathes), `torsoBreath`, `talking` and
    /// `singing` (while any is on, her breath lifts her body) and `hairWind` move her; `autoBlink` and `idleSway` are
    /// her idle. False for a name it does not have.
    #[func]
    pub fn set_switch(&mut self, name: GString, on: bool) -> bool {
        let name = name.to_string();
        if !self.switches.contains_key(&name) {
            return false;
        }
        self.switches.insert(name, on);
        self.apply_switches();
        true
    }

    #[func]
    fn get_switch(&self, name: GString) -> bool {
        self.switches.get(&name.to_string()).copied().unwrap_or(false)
    }

    /// Moves her on by `delta` seconds and draws her there.
    #[func]
    pub fn advance(&mut self, delta: f64) {
        let idle = self.idle.get_or_insert_with(|| Idle::new(1));
        idle.step(delta);
        let openness = idle.openness();
        let sway: Vec<(&str, f32)> = idle.sway().collect();
        let Some(loaded) = self.loaded.as_mut() else { return };
        let core = &mut loaded.core;
        core.rest();
        for (name, rest, _, _) in &parameters().numbers {
            let mut value = self.values.get(name).copied().unwrap_or(*rest);
            if let Some((_, by)) = sway.iter().find(|(n, _)| n == name) {
                value += by;
            }
            if value != *rest {
                core.set(name, value);
            }
        }
        core.set_blink(openness, openness);
        let frame = core.step(delta);
        for &part in &frame.missing {
            if !loaded.warned.contains(&part) {
                loaded.warned.push(part);
                godot_warn!("MyriadFigure: this figure shows {part}, which the plugin does not draw yet (docs/engine-support.json)");
            }
        }
        if let Some(patch) = &frame.atlas_patch {
            Self::patch_mouth(loaded, patch.block, &patch.pixels);
        }
        Self::draw(loaded, &frame);
        loaded.frame = Some(frame);
    }

    /// Her canvas's size in pixels: the node's origin is its top left corner.
    #[func]
    fn canvas_size(&self) -> Vector2 {
        self.loaded.as_ref().map_or(Vector2::ZERO, |l| Vector2::new(l.core.layout().canvas[0], l.core.layout().canvas[1]))
    }

    /// How many draws the last frame made (0 before the first).
    #[func]
    fn draw_count(&self) -> i64 {
        self.loaded.as_ref().and_then(|l| l.frame.as_ref()).map_or(0, |f| f.draws.len() as i64)
    }

    /// How many mask draws the last frame made.
    #[func]
    fn mask_count(&self) -> i64 {
        self.loaded.as_ref().and_then(|l| l.frame.as_ref()).map_or(0, |f| f.masks.len() as i64)
    }

    /// Where her vertices stand in the last frame: the smallest rectangle holding them all, in canvas pixels.
    #[func]
    fn drawn_rect(&self) -> Rect2 {
        let Some(frame) = self.loaded.as_ref().and_then(|l| l.frame.as_ref()) else { return Rect2::default() };
        let (mut lo, mut hi) = (Vector2::new(f32::MAX, f32::MAX), Vector2::new(f32::MIN, f32::MIN));
        for p in &frame.positions {
            lo = Vector2::new(lo.x.min(p[0]), lo.y.min(p[1]));
            hi = Vector2::new(hi.x.max(p[0]), hi.y.max(p[1]));
        }
        if lo.x > hi.x { Rect2::default() } else { Rect2::new(lo, hi - lo) }
    }

    /// The parts of `engineCore` (docs/engine-support.json) the last frame showed and the plugin does not draw.
    #[func]
    fn missing(&self) -> PackedStringArray {
        self.loaded.as_ref().and_then(|l| l.frame.as_ref()).map_or_else(PackedStringArray::new, |f| f.missing.iter().map(|m| GString::from(*m)).collect())
    }
}

impl MyriadFigure {
    fn apply_switches(&mut self) {
        let on = |name: &str| self.switches.get(name).copied().unwrap_or(true);
        let (blink, sway) = (on("autoBlink"), on("idleSway"));
        let states: Vec<(&str, bool)> = CORE_SWITCHES.iter().map(|&n| (n, on(n))).collect();
        if let Some(idle) = self.idle.as_mut() {
            idle.blink = blink;
            idle.sway = sway;
        }
        if let Some(loaded) = self.loaded.as_mut() {
            for (name, value) in states {
                loaded.core.set_switch(name, value);
            }
        }
    }

    fn apply_bust_fade(loaded: &mut Loaded, on: bool) {
        let share = if on { loaded.core.layout().bottom_fade.unwrap_or(0.0) } else { 0.0 };
        for material in loaded.materials.all().chain([&mut loaded.glint, &mut loaded.glint_past]) {
            material.set_shader_parameter("bottom_fade", &share.to_variant());
        }
    }

    /// The atlas as a texture, the masks' viewports and the materials, for a package just read.
    fn set_up(&mut self, core: FigureCore) -> Option<Loaded> {
        let layout = core.layout();
        let bytes = PackedByteArray::from(layout.atlas.as_slice());
        let Some(mut image) = Image::create_from_data(layout.atlas_width as i32, layout.atlas_height as i32, false, Format::RGBA8, &bytes) else {
            godot_error!("MyriadFigure: the atlas could not be made an image");
            return None;
        };
        image.generate_mipmaps();
        let Some(atlas) = ImageTexture::create_from_image(&image) else {
            godot_error!("MyriadFigure: the atlas could not be made a texture");
            return None;
        };
        let canvas = Vector2::new(layout.canvas[0], layout.canvas[1]);
        // The star a glint draws, read across its square at its full size (no mipmaps), as the player reads it.
        let star = PackedByteArray::from(layout.star.as_slice());
        let side = layout.star_size as i32;
        let Some(star) = Image::create_from_data(side, side, false, Format::RGBA8, &star) else {
            godot_error!("MyriadFigure: the glint's star could not be made an image");
            return None;
        };
        let Some(star) = ImageTexture::create_from_image(&star) else {
            godot_error!("MyriadFigure: the glint's star could not be made a texture");
            return None;
        };

        let mut geometry = HashMap::new();
        for layer in &layout.layers {
            add_geometry(&mut geometry, layout, &layer.triangles);
        }

        // The four mask channels, each a viewport of its own the size of her canvas (at most MASK_SIDE), kept inside
        // this node (not among its children a game sees or duplicates). One with nothing drawn into it costs a clear
        // a frame.
        let scale = (MASK_SIDE / canvas.x.max(canvas.y)).min(1.0);
        let size = Vector2i::new((canvas.x * scale).ceil().max(1.0) as i32, (canvas.y * scale).ceil().max(1.0) as i32);
        let (draw_shader, mask_shader) = shaders();
        let mut masks: [Option<Mask>; 4] = [None, None, None, None];
        for (channel, slot) in masks.iter_mut().enumerate() {
            let mut viewport = SubViewport::new_alloc();
            viewport.set_size(size);
            viewport.set_transparent_background(true);
            viewport.set_disable_3d(true);
            viewport.set_update_mode(UpdateMode::ALWAYS);
            let mut node = Node2D::new_alloc();
            node.set_scale(Vector2::new(scale, scale));
            viewport.add_child(&node);
            self.base_mut().add_child_ex(&viewport).internal(InternalMode::FRONT).done();
            let mut material = ShaderMaterial::new_gd();
            material.set_shader(&mask_shader);
            material.set_shader_parameter("atlas", &atlas.to_variant());
            material.set_shader_parameter("silhouette", &(channel == 2).to_variant());
            *slot = Some(Mask { viewport, canvas: node, items: Vec::new(), material });
        }

        let material = |clip: i32, mask: Option<&Mask>| {
            let mut m = ShaderMaterial::new_gd();
            m.set_shader(&draw_shader);
            m.set_shader_parameter("atlas", &atlas.to_variant());
            m.set_shader_parameter("canvas_size", &canvas.to_variant());
            m.set_shader_parameter("clip", &clip.to_variant());
            if let Some(mask) = mask {
                m.set_shader_parameter("mask", &mask.viewport.get_texture().to_variant());
            }
            m
        };
        let mut glint = material(0, None);
        glint.set_shader_parameter("atlas", &star.to_variant());
        let mut glint_past = material(4, masks[3].as_ref());
        glint_past.set_shader_parameter("atlas", &star.to_variant());
        let materials = Materials {
            plain: material(0, None),
            eye: [material(1, masks[0].as_ref()), material(1, masks[1].as_ref())],
            crown: material(2, masks[2].as_ref()),
            coverage: material(1, masks[3].as_ref()),
            on_face: material(3, masks[3].as_ref()),
            past_face: material(4, masks[3].as_ref()),
            neck: layout.neck.as_ref().map(|neck| {
                let mut mat = material(0, None);
                mat.set_shader_parameter("neck", &true.to_variant());
                mat.set_shader_parameter("neck_band", &Vector4::new(neck.fade_start, neck.fade_end, neck.left, neck.right).to_variant());
                mat.set_shader_parameter("neck_rect", &Vector4::new(neck.atlas[0], neck.atlas[1], neck.atlas[2], neck.atlas[3]).to_variant());
                let columns: PackedVector2Array = neck.columns.iter().map(|c| Vector2::new(c[0], c[1])).collect();
                mat.set_shader_parameter("neck_columns", &columns.to_variant());
                mat
            }),
        };

        // Her draws under one item of their own, sorted before this node's children: a hat or a speech bubble added
        // as a child is drawn over her, not between her layers.
        let mut server = RenderingServer::singleton();
        let container = server.canvas_item_create();
        server.canvas_item_set_parent(container, self.base().get_canvas_item());
        server.canvas_item_set_draw_index(container, i32::MIN);
        Some(Loaded {
            core,
            mouth: None,
            geometry,
            masks,
            materials,
            glint,
            glint_past,
            container,
            items: Vec::new(),
            crown: None,
            painted: None,
            frame: None,
            warned: Vec::new(),
        })
    }

    /// Her painted mouth's block painted anew: into its own small texture (made at the first), which the materials
    /// read in place of the atlas inside the block. The atlas itself is never uploaded again.
    fn patch_mouth(loaded: &mut Loaded, block: [u32; 4], pixels: &[u8]) {
        let [x, y, w, h] = block;
        if w == 0 || h == 0 || pixels.len() != (w * h * 4) as usize {
            godot_error!("MyriadFigure: a mouth of {} bytes for a {w} × {h} block", pixels.len());
            return;
        }
        let bytes = PackedByteArray::from(pixels);
        let Some(mut image) = Image::create_from_data(w as i32, h as i32, false, Format::RGBA8, &bytes) else { return };
        image.generate_mipmaps();
        match loaded.mouth.as_mut() {
            Some(mouth) if mouth.block == block => mouth.texture.update(&image),
            _ => {
                let Some(texture) = ImageTexture::create_from_image(&image) else { return };
                let layout = loaded.core.layout();
                let (aw, ah) = (layout.atlas_width as f32, layout.atlas_height as f32);
                let rect = Vector4::new(x as f32 / aw, y as f32 / ah, w as f32 / aw, h as f32 / ah);
                for material in loaded.materials.all() {
                    material.set_shader_parameter("mouth", &texture.to_variant());
                    material.set_shader_parameter("mouth_block", &rect.to_variant());
                }
                loaded.mouth = Some(Mouth { block, texture });
            }
        }
    }

    /// Hands a frame to the canvas: the masks into their viewports, then every draw in order under her container.
    fn draw(loaded: &mut Loaded, frame: &Frame) {
        let mut server = RenderingServer::singleton();
        let points: PackedVector2Array = frame.positions.iter().map(|p| Vector2::new(p[0], p[1])).collect();
        let points = points.as_slice();
        let layout = loaded.core.layout();

        // The masks, by channel.
        let mut used = [0usize; 4];
        for draw in &frame.masks {
            let c = channel_index(draw.channel);
            let Some(mask) = loaded.masks[c].as_mut() else { continue };
            for triangles in &draw.triangles {
                add_geometry(&mut loaded.geometry, layout, triangles);
                let Some(g) = loaded.geometry.get(&(triangles.start, triangles.end)) else { continue };
                let parent = mask.canvas.get_canvas_item();
                let item = item_at(&mut server, &mut mask.items, used[c], parent);
                used[c] += 1;
                server.canvas_item_set_material(item, mask.material.get_rid());
                add_triangles(&mut server, item, g, points, Color::from_rgba(1.0, 1.0, 1.0, draw.weight));
            }
        }
        for (c, mask) in loaded.masks.iter_mut().enumerate() {
            if let Some(mask) = mask {
                for &item in &mask.items[used[c]..] {
                    server.canvas_item_clear(item);
                }
            }
        }

        // The draws, in order, each followed by the glints drawn right after it.
        let mut n = 0;
        for (k, draw) in frame.draws.iter().enumerate() {
            for glint in frame.glints.iter().filter(|g| g.after + 1 == k) {
                let item = item_at(&mut server, &mut loaded.items, n, loaded.container);
                add_glint(&mut server, item, glint_material(loaded, &frame.draws[glint.after]), n, glint);
                n += 1;
            }
            let material = match draw.clip {
                Clip::None if draw.neck_fade => loaded.materials.neck.as_ref(),
                Clip::None => Some(&loaded.materials.plain),
                Clip::Eye(side) => Some(&loaded.materials.eye[usize::from(side == myriad_figure_player::package::Side::Right)]),
                Clip::Crown { start, end, atlas_y, atlas_h } => {
                    let band = [start, end, atlas_y, atlas_h];
                    if loaded.crown != Some(band) {
                        loaded.materials.crown.set_shader_parameter("crown", &Vector4::new(start, end, atlas_y, atlas_h).to_variant());
                        loaded.crown = Some(band);
                    }
                    Some(&loaded.materials.crown)
                }
                Clip::FaceCoverage => Some(&loaded.materials.coverage),
            };
            // (Such a one is cut to nothing else in a frame.)
            let material = match draw.by_face {
                None => material,
                Some(by) => {
                    let (ByFace::On { painted } | ByFace::Past { painted }) = by;
                    if loaded.painted != Some(painted) {
                        for m in [&mut loaded.materials.on_face, &mut loaded.materials.past_face, &mut loaded.glint_past] {
                            m.set_shader_parameter("painted", &painted.to_variant());
                        }
                        loaded.painted = Some(painted);
                    }
                    Some(if matches!(by, ByFace::On { .. }) { &loaded.materials.on_face } else { &loaded.materials.past_face })
                }
            };
            let Some(material) = material else { continue };
            add_geometry(&mut loaded.geometry, layout, &draw.triangles);
            let Some(g) = loaded.geometry.get(&(draw.triangles.start, draw.triangles.end)) else { continue };
            let item = item_at(&mut server, &mut loaded.items, n, loaded.container);
            server.canvas_item_set_material(item, material.get_rid());
            server.canvas_item_set_draw_index(item, n as i32);
            add_triangles(&mut server, item, g, points, Color::from_rgba(draw.tint[0], draw.tint[1], draw.tint[2], draw.opacity));
            n += 1;
        }
        for glint in frame.glints.iter().filter(|g| g.after + 1 == frame.draws.len()) {
            let item = item_at(&mut server, &mut loaded.items, n, loaded.container);
            add_glint(&mut server, item, glint_material(loaded, &frame.draws[glint.after]), n, glint);
            n += 1;
        }
        for &item in &loaded.items[n..] {
            server.canvas_item_clear(item);
        }
    }
}

/// The canvas item at `index` under `parent`, made when there is none yet; cleared for this frame.
fn item_at(server: &mut Gd<RenderingServer>, items: &mut Vec<Rid>, index: usize, parent: Rid) -> Rid {
    while items.len() <= index {
        let item = server.canvas_item_create();
        server.canvas_item_set_parent(item, parent);
        items.push(item);
    }
    let item = items[index];
    server.canvas_item_clear(item);
    item
}

/// Adds a range of triangles' geometry, unless it is there or empty.
fn add_geometry(geometry: &mut HashMap<(u32, u32), Geometry>, layout: &Layout, triangles: &Range<u32>) {
    let key = (triangles.start, triangles.end);
    if geometry.contains_key(&key) || triangles.is_empty() {
        return;
    }
    let indices = &layout.indices[triangles.start as usize..triangles.end as usize];
    let first = indices.iter().copied().min().unwrap_or(0) as usize;
    let last = indices.iter().copied().max().unwrap_or(0) as usize;
    geometry.insert(
        key,
        Geometry {
            indices: indices.iter().map(|&i| (i as usize - first) as i32).collect(),
            vertices: first..last + 1,
            uvs: layout.uvs[first..=last].iter().map(|uv| Vector2::new(uv[0], uv[1])).collect(),
        },
    );
}

fn add_triangles(server: &mut Gd<RenderingServer>, item: Rid, g: &Geometry, points: &[Vector2], color: Color) {
    let points = PackedVector2Array::from(&points[g.vertices.clone()]);
    let colors: PackedColorArray = std::iter::repeat_n(color, g.vertices.len()).collect();
    server.canvas_item_add_triangle_array_ex(item, &g.indices, &points, &colors).uvs(&g.uvs).done();
}

/// What a glint on the piece of `host` is drawn with: past her face only, where its piece is.
fn glint_material(loaded: &Loaded, host: &Draw) -> Rid {
    if matches!(host.by_face, Some(ByFace::Past { .. })) { loaded.glint_past.get_rid() } else { loaded.glint.get_rid() }
}

/// A glint's square: the star across it corner to corner, its colour multiple and opacity as a draw's.
fn add_glint(server: &mut Gd<RenderingServer>, item: Rid, material: Rid, n: usize, glint: &Glint) {
    server.canvas_item_set_material(item, material);
    server.canvas_item_set_draw_index(item, n as i32);
    let indices = PackedInt32Array::from(&[0, 1, 2, 2, 1, 3]);
    let points: PackedVector2Array = glint.corners.iter().map(|c| Vector2::new(c[0], c[1])).collect();
    let uvs = PackedVector2Array::from(&[Vector2::new(0.0, 0.0), Vector2::new(1.0, 0.0), Vector2::new(0.0, 1.0), Vector2::new(1.0, 1.0)]);
    let colors: PackedColorArray = std::iter::repeat_n(Color::from_rgba(glint.tint[0], glint.tint[1], glint.tint[2], glint.opacity), 4).collect();
    server.canvas_item_add_triangle_array_ex(item, &indices, &points, &colors).uvs(&uvs).done();
}
