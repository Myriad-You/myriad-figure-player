//! Draws a modelled gesture arm with wgpu (`Arm3DView`, `arm3dTarget.ts`): into a target of its
//! own (four samples, with depth and stencil), the gap shadow between the fingers over it, then
//! onto her canvas (as many samples as hers, upside down as she is drawn there: `render::SAMPLES`);
//! and marks where her upper arm is, for what is drawn over it to be drawn again there. On her
//! surface for the light, as kept, one sample the right way up.

use std::collections::HashMap;

use wgpu::util::DeviceExt;

use super::arms::Draw;
use super::math::{V3, hand_exactness, len, norm, similarity2d, smoothstep, sub};
use super::mesh::{Mesh, bare_from_elbow, hand_mesh, sleeve_mesh, wrist_bare, wrist_mesh, wrist_mesh_as};
use super::model::Shape;
use super::motion::{Pose, lift_forearm, wrist_over_upper};
use super::picture::Tex;
use super::prepare::{INK, project};
use super::side::{Bound, Frame};

/// The arm's own uniforms, one block per draw (`Arm` in arm3d.wgsl).
const BLOCK: usize = 768;
const SLOTS: usize = 128;
/// `ARM3D_STENCIL`: a stencil bit of her own frame: the upper arm.
pub(crate) const STENCIL: u32 = 16;
/// The arm's target is drawn with this many samples.
const SAMPLES: u32 = 4;
const COLOR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
pub(crate) const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth24PlusStencil8;
/// Her canvas's stencil (`render::SAMPLES` a pixel): a stencil alone, as the web's canvas has, nothing
/// drawn into it reading depth.
pub(crate) const CANVAS_STENCIL: wgpu::TextureFormat = wgpu::TextureFormat::Stencil8;

/// One block of the `Arm` uniform, field by field as arm3d.wgsl lays it out (44 vec4).
#[derive(Clone, Copy)]
struct U([[f32; 4]; 44]);

impl Default for U {
    fn default() -> U {
        U([[0.0; 4]; 44])
    }
}

impl U {
    fn set(&mut self, slot: usize, v: [f64; 4]) {
        self.0[slot] = v.map(|x| x as f32);
    }
    fn at(&mut self, slot: usize, k: usize, v: f64) {
        self.0[slot][k] = v as f32;
    }
}

// Where each field lies in `U`.
const SIZE: usize = 0;
const A: usize = 1;
const SOLID: usize = 2;
const MASK_RECT: usize = 3;
const B: usize = 4;
const BAND: usize = 5;
const BAND_B: usize = 6;
const BAND_C: usize = 7;
const C: usize = 8;
const ELBOW_ON: usize = 9;
const LINE: usize = 10;
const GROUND_RECT: usize = 11;
const TO_DRAWN0: usize = 12;
const TO_DRAWN1: usize = 13;
const H: usize = 14;
const I: usize = 15;
const LIT: usize = 16;
const SHADE: usize = 17;
const WRIST: usize = 18;
const FULL_MAP: usize = 19;
const PIC_MAP: usize = 20;
const J: usize = 21;
const ROW0: usize = 22;
const ROW1: usize = 23;
const AXIS: usize = 24;
const PIXEL: usize = 25;
const K: usize = 26;
const HOLE_TONE: usize = 27;
const SKIN: usize = 28;
const TONE: usize = 29;
const SIDES: usize = 30;
const FOOT: usize = 31;
const ROWS: usize = 39;
const TO_FORE: usize = 40;
const UPPER: usize = 41;
const GROUND_BONE: usize = 42;
const AWAY: usize = 43;

/// `arm3DAway`: how far a bust's arm at `pose` is from its gesture's drawing: its hand from where that is (there it is laid
/// on with all the drawing has about it, elsewhere alone); and its forearm from the way it goes from the hand there,
/// whatever way the hand is turned in the picture (as drawn, the wrist is the drawn one). `exact`: how near the drawing it
/// is held; `hanging`: how far it hangs, where it is neither. None of a figure's.
pub(crate) fn away(shape: &Shape, drawn_hand: &[V3], pose: &Pose, exact: f64, hanging: f64) -> [f64; 2] {
    if !shape.flat_hand() {
        return [0.0; 2];
    }
    // (Let down, a forearm's angle to its hand passes the drawn one by chance: its picture stays off, once off.)
    let up = smoothstep(0.0, 0.1, 1.0 - hanging);
    let a = sub(drawn_hand[9], drawn_hand[0]);
    let b = sub(pose.hand[9], pose.hand[0]);
    let turn = (a[0] * b[1] - a[1] * b[0]).atan2(a[0] * b[0] + a[1] * b[1]);
    let (s, c) = turn.sin_cos();
    let raised = &shape.raised;
    let [x, y, z] = norm(sub(raised.w, raised.e));
    let off = len(sub(norm(sub(pose.w, pose.e)), [c * x - s * y, s * x + c * y, z]));
    [up * (1.0 - smoothstep(0.0, 0.5, exact)), up * smoothstep(0.5, 0.75, off).max(smoothstep(0.0, 0.1, hanging))]
}

/// `rows` for what is drawn into the arm's own target: upside down, its rows up from the bottom as
/// GL's framebuffer has them (the web's arm target, as ANGLE lays it in Metal's memory).
pub(crate) const TARGET_ROWS: f64 = -1.0;
/// `rows` for what is drawn into her frame the right way up (her surface as kept), its rows down from
/// the top.
pub(crate) const FRAME_ROWS: f64 = 1.0;

/// `rows` for what is drawn `into` a target: all but her surface as kept are drawn upside down, the
/// arm's own targets as the web's arm target and her canvas as the web's canvas, as ANGLE lays both
/// in Metal's memory.
pub(crate) fn rows(into: Into) -> f64 {
    if into == Into::Frame { FRAME_ROWS } else { TARGET_ROWS }
}

/// Whether a draw of `ds` writes depth, and how it tests it: the tube's surfaces and the hand (`drawHand` turns the
/// stencil test on for the hand, the depth test left on) as `LEQUAL`; nothing else reads depth.
pub(crate) fn depth_test(ds: Ds) -> (bool, wgpu::CompareFunction) {
    if matches!(ds, Ds::Depth | Ds::MarkHand) { (true, wgpu::CompareFunction::LessEqual) } else { (false, wgpu::CompareFunction::Always) }
}

/// Which way a front face winds drawn `into` a target: turned over by its rows (`rows`), the way round
/// it winds is too.
pub(crate) fn front_face(into: Into) -> wgpu::FrontFace {
    if into == Into::Frame { wgpu::FrontFace::Ccw } else { wgpu::FrontFace::Cw }
}

/// The hand's box on the arm's target (`drawGap`'s `box`): canvas `x0`…`x1`, `y0`…`y1` out by `pad`,
/// `to_buffer` target pixels to a canvas one, on a `size` target whose rows count up from the bottom;
/// none where nothing of it is on the target.
pub(crate) fn hand_box(x0: f64, y0: f64, x1: f64, y1: f64, pad: f64, to_buffer: f64, size: (u32, u32)) -> Option<[u32; 4]> {
    let bx0 = ((x0 - pad) * to_buffer).floor().max(0.0) as u32;
    let bx1 = (((x1 + pad) * to_buffer).ceil().max(0.0) as u32).min(size.0);
    let by0 = (size.1 as f64 - (y1 + pad) * to_buffer).floor().max(0.0) as u32;
    let by1 = ((size.1 as f64 - (y0 - pad) * to_buffer).ceil().max(0.0) as u32).min(size.1);
    (bx1 > bx0 && by1 > by0).then_some([bx0, by0, bx1 - bx0, by1 - by0])
}

/// The arm's own target (`Arm3DTarget`): its four-sample colour with depth and stencil, what it
/// resolves to, the gap's mask, and the hand's cover.
struct Target {
    size: (u32, u32),
    msaa: wgpu::TextureView,
    depth: wgpu::TextureView,
    resolved: wgpu::TextureView,
    mask: wgpu::TextureView,
    cover: wgpu::TextureView,
}

/// What a pipeline does with depth and stencil.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum Ds {
    /// Depth tested and written (the tube's surfaces, the wrist's among them).
    Depth,
    /// Neither (pictures laid on).
    Off,
    /// The hand, depth tested and written as the tube's surfaces are, marks the stencil where it is drawn (ref 1):
    /// `drawHand` sets the stencil test on, the depth test left on.
    MarkHand,
    /// Only where the hand is not (stencil ≠ 1).
    NotHand,
    /// Her frame's upper arm mark: written with the reference given, colour untouched.
    MarkArm,
    /// Only where her upper arm's bit is set (the hand marked on her surface).
    OnArm,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Blend {
    Over,
    /// `DST_ALPHA, ONE_MINUS_SRC_ALPHA` on colour, keeping alpha: only over what is drawn.
    OverDrawn,
    None,
    Mark,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Program {
    Sleeve,
    Hand,
    Held,
    Whole,
    Gap,
    Gap2,
    Composite,
    /// Laid on her surface for the light, flat at an arm's height.
    SurfaceArm,
    /// Laid on her surface for the light, flat at a hand's height.
    SurfaceHand,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
struct Key {
    program: Program,
    cull: bool,
    ds: Ds,
    blend: Blend,
    /// Drawn into the four-sample target, a one-sample one, her canvas or her surface as kept.
    target: Into,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum Into {
    Msaa,
    Plain,
    /// Her canvas: her frame's format, her canvas's samples and stencil, upside down.
    Canvas,
    /// Her surface for the light as kept: her frame's format, one sample, the right way up.
    Frame,
}

/// The modelled arms' renderer, kept by her renderer.
pub(crate) struct View {
    shader: wgpu::ShaderModule,
    layout: wgpu::BindGroupLayout,
    pipeline_layout: wgpu::PipelineLayout,
    pipelines: HashMap<Key, wgpu::RenderPipeline>,
    repeat: wgpu::Sampler,
    clamp: wgpu::Sampler,
    /// The gap's mask's: a texel at a time, as the web's is read (`NEAREST`). A hole's colour lies where a gap's marks do
    /// beside it, and read between the two would be neither.
    nearest: wgpu::Sampler,
    uniforms: wgpu::Buffer,
    textures: HashMap<u64, wgpu::TextureView>,
    blank: wgpu::TextureView,
    target: Option<Target>,
    frame_format: wgpu::TextureFormat,
    /// How far she is lifted for glasses that add light to the room, as her layers are.
    pub(crate) glow: f32,
}

/// A mesh's buffers and how many indices.
struct Gpu {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    count: u32,
}

impl View {
    pub(crate) fn new(device: &wgpu::Device, frame_format: wgpu::TextureFormat) -> View {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("arm3d"), source: wgpu::ShaderSource::Wgsl(include_str!("arm3d.wgsl").into()) });
        let mut entries = vec![
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: true, min_binding_size: None },
                count: None,
            },
            wgpu::BindGroupLayoutEntry { binding: 1, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
            wgpu::BindGroupLayoutEntry { binding: 2, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
        ];
        for b in 3..15 {
            entries.push(wgpu::BindGroupLayoutEntry {
                binding: b,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
                count: None,
            });
        }
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("arm3d"), entries: &entries });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("arm3d"), bind_group_layouts: &[Some(&layout)], ..Default::default() });
        let sampler = |u: wgpu::AddressMode, filter: wgpu::FilterMode, aniso: u16| {
            device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("arm3d"),
                address_mode_u: u,
                address_mode_v: wgpu::AddressMode::ClampToEdge,
                mag_filter: filter,
                min_filter: filter,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                anisotropy_clamp: aniso,
                ..Default::default()
            })
        };
        let uniforms = device.create_buffer(&wgpu::BufferDescriptor { label: Some("arm3d"), size: (BLOCK * SLOTS) as u64, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let blank = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("arm3d blank"),
                size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: COLOR,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&Default::default());
        View {
            shader,
            layout,
            pipeline_layout,
            pipelines: HashMap::new(),
            // (Seen slanting round the sleeve's sides its texture is squeezed one way only.)
            repeat: sampler(wgpu::AddressMode::Repeat, wgpu::FilterMode::Linear, 8),
            clamp: sampler(wgpu::AddressMode::ClampToEdge, wgpu::FilterMode::Linear, 1),
            nearest: sampler(wgpu::AddressMode::ClampToEdge, wgpu::FilterMode::Nearest, 1),
            uniforms,
            textures: HashMap::new(),
            blank,
            target: None,
            frame_format,
            glow: 0.0,
        }
    }

    fn pipeline(&mut self, device: &wgpu::Device, key: Key) -> &wgpu::RenderPipeline {
        let (shader, layout, frame_format) = (&self.shader, &self.pipeline_layout, self.frame_format);
        self.pipelines.entry(key).or_insert_with(|| {
            let (vs, fs) = match key.program {
                Program::Sleeve => ("sleeve_vs", "sleeve_fs"),
                Program::Hand => ("hand_vs", "hand_fs"),
                Program::Held => ("held_vs", "held_fs"),
                Program::Whole => ("full_vs", "whole_fs"),
                Program::Gap => ("full_vs", "gap_fs"),
                Program::Gap2 => ("full_vs", "gap2_fs"),
                Program::Composite => ("full_vs", "composite_fs"),
                Program::SurfaceArm => ("full_vs", "surface_arm_fs"),
                Program::SurfaceHand => ("full_vs", "surface_hand_fs"),
            };
            let attrs: Vec<(u32, wgpu::VertexFormat)> = match key.program {
                Program::Sleeve => vec![(0, wgpu::VertexFormat::Float32x3), (1, wgpu::VertexFormat::Float32x3), (2, wgpu::VertexFormat::Float32x2), (3, wgpu::VertexFormat::Float32x2), (4, wgpu::VertexFormat::Float32x2)],
                Program::Hand => vec![
                    (0, wgpu::VertexFormat::Float32x3),
                    (1, wgpu::VertexFormat::Float32x3),
                    (2, wgpu::VertexFormat::Float32x2),
                    (3, wgpu::VertexFormat::Float32x2),
                    (4, wgpu::VertexFormat::Float32),
                    (5, wgpu::VertexFormat::Float32x2),
                    (6, wgpu::VertexFormat::Float32),
                    (7, wgpu::VertexFormat::Float32),
                    (8, wgpu::VertexFormat::Float32),
                ],
                Program::Held => vec![(0, wgpu::VertexFormat::Float32x2), (1, wgpu::VertexFormat::Float32x2)],
                _ => vec![],
            };
            // One buffer, its attributes side by side in each vertex (more buffers than eight a
            // device need not take).
            let mut stride = 0;
            let attributes: Vec<wgpu::VertexAttribute> = attrs
                .iter()
                .map(|(loc, format)| {
                    let a = wgpu::VertexAttribute { format: *format, offset: stride, shader_location: *loc };
                    stride += format.size();
                    a
                })
                .collect();
            let buffers: Vec<Option<wgpu::VertexBufferLayout>> = if attributes.is_empty() { Vec::new() } else { vec![Some(wgpu::VertexBufferLayout { array_stride: stride, step_mode: wgpu::VertexStepMode::Vertex, attributes: &attributes })] };
            let over = wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING;
            let blend = match key.blend {
                Blend::Over => Some(over),
                Blend::OverDrawn => Some(wgpu::BlendState {
                    color: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::DstAlpha, dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha, operation: wgpu::BlendOperation::Add },
                    alpha: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::Zero, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add },
                }),
                Blend::None | Blend::Mark => None,
            };
            let write = if key.blend == Blend::Mark { wgpu::ColorWrites::empty() } else { wgpu::ColorWrites::ALL };
            let format = match key.target {
                Into::Frame | Into::Canvas => frame_format,
                _ => COLOR,
            };
            let stencil_face = |compare: wgpu::CompareFunction, pass: wgpu::StencilOperation| wgpu::StencilFaceState { compare, fail_op: wgpu::StencilOperation::Keep, depth_fail_op: wgpu::StencilOperation::Keep, pass_op: pass };
            let ds = match (key.target, key.ds) {
                (Into::Plain, _) => None,
                (_, ds) => {
                    let (depth_write, depth_compare) = depth_test(ds);
                    let (face, read, write) = match ds {
                        Ds::MarkHand => (stencil_face(wgpu::CompareFunction::Always, wgpu::StencilOperation::Replace), 0xff, 0xff),
                        Ds::NotHand => (stencil_face(wgpu::CompareFunction::NotEqual, wgpu::StencilOperation::Keep), 0xff, 0),
                        Ds::MarkArm => (stencil_face(wgpu::CompareFunction::Always, wgpu::StencilOperation::Replace), STENCIL, STENCIL),
                        Ds::OnArm => (stencil_face(wgpu::CompareFunction::Equal, wgpu::StencilOperation::Keep), STENCIL, 0),
                        _ => (stencil_face(wgpu::CompareFunction::Always, wgpu::StencilOperation::Keep), 0xff, 0),
                    };
                    Some(wgpu::DepthStencilState {
                        // (Nothing drawn into her canvas reads depth.)
                        format: if key.target == Into::Canvas { CANVAS_STENCIL } else { DEPTH },
                        depth_write_enabled: Some(depth_write),
                        depth_compare: Some(depth_compare),
                        stencil: wgpu::StencilState { front: face, back: face, read_mask: read, write_mask: write },
                        bias: Default::default(),
                    })
                }
            };
            let count = match key.target {
                Into::Msaa => SAMPLES,
                Into::Canvas => crate::render::SAMPLES,
                Into::Plain | Into::Frame => 1,
            };
            let multisample = wgpu::MultisampleState { count, ..Default::default() };
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("arm3d"),
                layout: Some(layout),
                vertex: wgpu::VertexState { module: shader, entry_point: Some(vs), compilation_options: Default::default(), buffers: &buffers },
                primitive: wgpu::PrimitiveState {
                    cull_mode: key.cull.then_some(wgpu::Face::Front),
                    front_face: front_face(key.target),
                    ..Default::default()
                },
                depth_stencil: ds,
                multisample,
                fragment: Some(wgpu::FragmentState { module: shader, entry_point: Some(fs), compilation_options: Default::default(), targets: &[Some(wgpu::ColorTargetState { format, blend, write_mask: write })] }),
                multiview_mask: None,
                cache: None,
            })
        })
    }

    /// A picture's texture, uploaded the first time it is drawn.
    pub(crate) fn texture(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, tex: &Tex) -> wgpu::TextureView {
        if let Some(view) = self.textures.get(&tex.id) {
            return view.clone();
        }
        let texture = upload(device, queue, tex);
        let view = texture.create_view(&Default::default());
        self.textures.insert(tex.id, view.clone());
        view
    }

    fn ensure_target(&mut self, device: &wgpu::Device, size: (u32, u32)) {
        if self.target.as_ref().is_some_and(|t| t.size == size) {
            return;
        }
        let make = |label: &str, format: wgpu::TextureFormat, samples: u32, binding: bool| {
            device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some(label),
                    size: wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
                    mip_level_count: 1,
                    sample_count: samples,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT | if binding { wgpu::TextureUsages::TEXTURE_BINDING } else { wgpu::TextureUsages::empty() },
                    view_formats: &[],
                })
                .create_view(&Default::default())
        };
        self.target = Some(Target {
            size,
            msaa: make("arm3d msaa", COLOR, SAMPLES, false),
            depth: make("arm3d depth", DEPTH, SAMPLES, false),
            resolved: make("arm3d resolved", COLOR, 1, true),
            mask: make("arm3d mask", COLOR, 1, true),
            cover: make("arm3d cover", COLOR, 1, true),
        });
    }

    fn group(&self, device: &wgpu::Device, textures: &[&wgpu::TextureView]) -> wgpu::BindGroup {
        self.group_read(device, textures, &self.clamp)
    }

    /// `group`, its clamped pictures read with `clamp`.
    fn group_read(&self, device: &wgpu::Device, textures: &[&wgpu::TextureView], clamp: &wgpu::Sampler) -> wgpu::BindGroup {
        let mut entries = vec![
            wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding { buffer: &self.uniforms, offset: 0, size: wgpu::BufferSize::new(BLOCK as u64) }) },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.repeat) },
            wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(clamp) },
        ];
        for b in 0..12 {
            entries.push(wgpu::BindGroupEntry { binding: 3 + b as u32, resource: wgpu::BindingResource::TextureView(textures.get(b).copied().unwrap_or(&self.blank)) });
        }
        device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("arm3d"), layout: &self.layout, entries: &entries })
    }

    /// The arm of `draw` into its own target, ready to be laid on her (`draw`, up to the composite);
    /// `size` is her canvas's size in the frame, `origin` where it starts there, rows down from the
    /// top, `canvas_origin` where with her frame drawn upside down, rows up from the bottom. Uniform
    /// blocks are written into `blocks`.
    /// With `surface`, it is to be laid on her surface for the light as well, its hand marked there.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn render(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder, draw: &Draw, size: (u32, u32), origin: [f32; 2], canvas_origin: [f32; 2], base: &mut usize, surface: bool) -> Option<Pass> {
        if size.0 == 0 || size.1 == 0 {
            return None;
        }
        self.ensure_target(device, size);
        let bound = &draw.bound;
        let frame = &draw.frame;
        let px = bound.px;
        let pose = lift_forearm(&bound.shape, &frame.pose);
        let mut blocks: Vec<U> = Vec::new();
        // (Drawn into the arm's own target, upside down; `on_frame` for what is drawn into her surface as
        // kept, `on_canvas` into her canvas.)
        let common = |u: &mut U| {
            u.set(SIZE, [frame.view[0], frame.view[1], 0.0, 6000.0 * px]);
            u.at(A, 0, 0.0);
            u.at(ROWS, 0, TARGET_ROWS);
        };
        let on_frame = |u: &mut U| u.at(ROWS, 0, FRAME_ROWS);
        let on_canvas = |u: &U| {
            let mut u = *u;
            u.at(ROWS, 0, rows(Into::Canvas));
            u
        };
        // The sleeve as posed, its elbow turned the way it was last frame (afresh once it hangs).
        let near = if frame.hanging >= 1.0 { None } else { draw.twist };
        let sleeve = sleeve_mesh(&bound.shape, &pose, frame.hanging, px, near);
        *bound.elbow_twist.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = sleeve.twist;
        // How far between gestures, eased out over the last of the way. (A bust's palm only: a
        // standing figure's is laid on its lead gesture's hand.)
        let between = smoothstep(0.0, 0.3, frame.switching);
        let hand = hand_mesh(&bound.shape, &pose, bound.palm.as_deref(), (between > 0.0 && bound.shape.rest_hand.is_none()).then_some((&bound.drawn_hand[..], between)));
        let wrist = wrist_mesh(&bound.shape, &pose, frame.hanging);
        let line = bound.shape.line.map(|c| c / 255.0 * 0.85);
        // Sleeve uniforms.
        let mut s = U::default();
        common(&mut s);
        let (_, _, ru, over) = wrist_over_upper(&bound.shape, &pose);
        s.at(A, 1, over * ru * 2.5);
        s.at(A, 2, frame.hanging);
        s.at(A, 3, frame.unlined);
        s.set(MASK_RECT, bound.mask_rect);
        s.set(B, [0.26, bound.shape.rest_end, if bare_from_elbow(&bound.shape) { 0.5 } else { 1.0 }, if bound.shape.rest_cuff.is_none() { 0.0 } else { 1.0 }]);
        let band = |b: &Bound| super::look::band(b.shape.rest_band.filter(|_| b.lifted.is_some()), b.shape.rest_over);
        let mine = band(bound);
        s.set(BAND, [mine[0], mine[1], mine[2], bound.ink.unwrap_or(INK)]);
        let also: Vec<(&Bound, f64)> = match &frame.also {
            Some([a, b]) => vec![(&*a.0, a.1), (&*b.0, b.1)],
            None => vec![(&**bound, 0.0), (&**bound, 0.0)],
        };
        let bb = band(also[0].0);
        let bc = band(also[1].0);
        s.set(BAND_B, [bb[0], bb[1], bb[2], 0.0]);
        s.set(BAND_C, [bc[0], bc[1], bc[2], 0.0]);
        let ground_on = match (&bound.ground_clip, frame.held.as_ref().and_then(|h| h.to_drawn.map(|t| (t, [h.near, h.exact])))) {
            (Some((_, rect)), Some((t, on))) => {
                s.set(GROUND_RECT, *rect);
                s.set(TO_DRAWN0, [t[0], t[1], t[2], 0.0]);
                s.set(TO_DRAWN1, [t[3], t[4], t[5], 0.0]);
                let raised = &bound.shape.raised;
                s.set(TO_FORE, super::hung::bone_carry(pose.e, pose.w, raised.e, raised.w));
                let [nx, ny, c] = super::hung::upper_side(raised.s, raised.e, raised.w);
                s.set(UPPER, [nx, ny, c, 0.0]);
                on
            }
            _ => {
                s.set(GROUND_RECT, [0.0, 0.0, 1.0, 1.0]);
                s.set(TO_DRAWN0, [1.0, 0.0, 0.0, 0.0]);
                s.set(TO_DRAWN1, [0.0, 1.0, 0.0, 0.0]);
                s.set(TO_FORE, [1.0, 0.0, 0.0, 0.0]);
                [0.0, 0.0]
            }
        };
        let (shoulder, elbow) = (bound.shape.raised.s, bound.shape.raised.e);
        s.set(GROUND_BONE, [shoulder[0], shoulder[1], elbow[0], elbow[1]]);
        // (A bust's: how far about the drawn upper arm its cut starts closing in; a figure's is faded in.)
        s.set(AWAY, if bound.shape.flat_hand() { [0.0, 0.0, 1.2 * bound.shape.radius.iter().copied().fold(0.0, f64::max), 1.0] } else { [0.0; 4] });
        s.set(SKIN, [bound.shape.skin[0] / 255.0, bound.shape.skin[1] / 255.0, bound.shape.skin[2] / 255.0, 0.0]);
        s.set(SHADE, [bound.shape.shade[0] / 255.0, bound.shape.shade[1] / 255.0, bound.shape.shade[2] / 255.0, 0.0]);
        s.set(C, [also[0].1, also[1].1, ground_on[0], ground_on[1]]);
        s.set(ELBOW_ON, [bound.elbow.is_some() as u8 as f64, also[0].0.elbow.is_some() as u8 as f64, also[1].0.elbow.is_some() as u8 as f64, 0.0]);
        s.set(LINE, [line[0], line[1], line[2], 1.0]);
        let mut sleeve_outline = s;
        sleeve_outline.at(SIZE, 2, 1.6 * px);
        sleeve_outline.set(SOLID, [line[0], line[1], line[2], 2.0]);
        let sleeve_fill = s;
        // Hand uniforms.
        let mut h = U::default();
        common(&mut h);
        let d = &bound.shape;
        let fold = if bare_from_elbow(d) { over * ru * 2.5 } else { 0.0 };
        h.at(A, 1, fold);
        let n = hand.pos.len() / 3;
        let fits = bound.hand_pic.len() == n * 2;
        let hangs = fits && bound.hand_hang.as_ref().is_some_and(|(p, _)| p.len() == n * 2);
        h.set(H, [frame.hanging, frame.rest_near, if hangs { 1.0 } else { 0.0 }, frame.hand_rest]);
        let flat = bound.shape.flat_hand();
        h.set(I, [frame.rest.as_ref().map_or(0.0, |r| r.1), hand_exactness(&bound.drawn_hand, &pose.hand, px, 1.0, 4.0, flat), hand_exactness(&bound.drawn_hand, &pose.hand, px, 2.0, 12.0, flat), bound.full.is_some() as u8 as f64]);
        h.set(LIT, [d.skin[0] / 255.0, d.skin[1] / 255.0, d.skin[2] / 255.0, if d.rest_cuff.is_none() { 0.0 } else { 1.0 }]);
        // Between gestures, how far the hand has gone from its picture's (`uUnworn`).
        let unworn = if between > 0.0 { (1.0 - hand_exactness(&bound.drawn_hand, &pose.hand, px, 2.0, 40.0, false)) * between } else { 0.0 };
        h.set(SHADE, [d.shade[0] / 255.0 * 0.97, d.shade[1] / 255.0 * 0.97, d.shade[2] / 255.0 * 0.97, unworn]);
        h.set(WRIST, [bound.wrist_tone[0], bound.wrist_tone[1], bound.wrist_tone[2], if flat { 1.0 - frame.hanging } else { 0.0 }]);
        let away = away(d, &bound.drawn_hand, &pose, frame.held.as_ref().map_or(0.0, |h| h.exact), frame.hanging);
        h.set(AWAY, [away[0], away[1], 0.0, 0.0]);
        h.set(FULL_MAP, bound.full_map);
        h.set(LINE, [line[0], line[1], line[2], 1.0]);
        let skin_line: Vec<f64> = (0..3).map(|i| line[i] * 0.35 + d.shade[i] / 255.0 * 0.55).collect();
        let mut hand_outline = h;
        hand_outline.at(SIZE, 2, 1.6 * px * 0.6);
        hand_outline.set(SOLID, [skin_line[0], skin_line[1], skin_line[2], 1.0]);
        hand_outline.at(A, 0, len(sub(pose.hand[9], pose.hand[0])) * 0.1);
        let hand_fill = h;
        // Textures.
        let tex = |v: &mut View, t: &Tex| v.texture(device, queue, t);
        let sleeve_t = tex(self, &bound.sleeve);
        let mask_t = tex(self, &bound.arm_mask);
        let lifted_t = tex(self, bound.lifted.as_ref().unwrap_or(&bound.sleeve));
        let ground_t = bound.ground_clip.as_ref().map_or(mask_t.clone(), |(t, _)| tex(self, t));
        let cap_t = tex(self, bound.cap.as_ref().unwrap_or(&bound.arm_mask));
        let sleeve_b = tex(self, &also[0].0.sleeve);
        let lifted_b = tex(self, also[0].0.lifted.as_ref().unwrap_or(&also[0].0.sleeve));
        let sleeve_c = tex(self, &also[1].0.sleeve);
        let lifted_c = tex(self, also[1].0.lifted.as_ref().unwrap_or(&also[1].0.sleeve));
        let elbow_t = tex(self, bound.elbow.as_ref().unwrap_or(&bound.sleeve));
        let elbow_b = tex(self, also[0].0.elbow.as_ref().unwrap_or(&also[0].0.sleeve));
        let elbow_c = tex(self, also[1].0.elbow.as_ref().unwrap_or(&also[1].0.sleeve));
        let hand_t = tex(self, &bound.hand);
        let drawn_t = tex(self, &bound.drawn);
        let full_t = tex(self, bound.full.as_ref().unwrap_or(&bound.hand));
        let sleeve_group = self.group(device, &[&sleeve_t, &mask_t, &lifted_t, &ground_t, &cap_t, &sleeve_b, &lifted_b, &sleeve_c, &lifted_c, &elbow_t, &elbow_b, &elbow_c]);
        let hand_group = self.group(device, &[&hand_t, &mask_t, &drawn_t, &full_t]);
        // Meshes.
        let sleeve_gpu = sleeve_buffers(device, &sleeve, bound, frame);
        // Each picture of the wrist as far as it was made for this wrist: a forearm modelled bare
        // raised but not hanging (or the other way) has a wrist of other rings in each.
        let wrist_n = wrist.pos.len() / 3 * 2;
        let anew = wrist_pic(bound, wrist.pos.len() / 3, &pose, frame.hanging);
        let wrist_pic = anew.as_ref().map_or((&bound.wrist_pic, &bound.wrist_wt), |(pic, wt)| (pic, wt));
        let wrist_gpu = hand_buffers(device, &wrist, Some(wrist_pic), (bound.wrist_hang_pic.len() == wrist_n).then_some((&bound.wrist_hang_pic, &bound.wrist_hang_wt)));
        let hand_gpu = hand_buffers(device, &hand, fits.then_some((&bound.hand_pic, &bound.hand_wt)), bound.hand_hang.as_ref().filter(|_| hangs).map(|h| (&h.0, &h.1)));
        let held = frame.held.as_ref().filter(|h| h.near > 0.004);
        let mut layers_laid: Vec<(wgpu::BindGroup, Gpu, U, Blend, Ds)> = Vec::new();
        // The portrait's arm as it hangs, laid under the tube, near its rest.
        let rest_gpu = frame.rest.as_ref().map(|(corners, alpha)| {
            let pos: Vec<f32> = corners.iter().map(|v| *v as f32).collect();
            let gpu = held_buffers(device, &pos, &[0.0, 0.0, 1.0, 0.0, 1.0, 1.0, 0.0, 1.0], &[0, 1, 2, 0, 2, 3]);
            let mut u = U::default();
            common(&mut u);
            u.set(LINE, [0.0, 0.0, 0.0, *alpha]);
            (gpu, u)
        });
        let rest_t = tex(self, &bound.rest_arm.0);
        let rest_group = self.group(device, &[&rest_t]);
        // The gesture's drawing of its upper arm, held: over the sleeve, then beside it.
        let held_parts: Vec<(Tex, Blend, f64, Ds)> = match held {
            Some(h) if bound.held.is_some() => {
                let mut v = vec![(bound.held.clone().unwrap(), Blend::OverDrawn, h.near, Ds::Off)];
                if let Some(b) = &bound.held_beside {
                    v.push((b.clone(), Blend::Over, h.near, Ds::Off));
                }
                v
            }
            _ => Vec::new(),
        };
        let fore_parts: Vec<(Tex, Blend, f64, Ds)> = match held {
            Some(h) => {
                let mut v = Vec::new();
                if let Some(f) = &bound.held_fore {
                    v.push((f.clone(), Blend::Over, h.near, Ds::NotHand));
                    if let (Some(ff), true) = (&bound.held_fore_front, h.exact > 0.004) {
                        v.push((ff.clone(), Blend::Over, h.exact, Ds::NotHand));
                    }
                }
                v
            }
            None => Vec::new(),
        };
        for (t, blend, alpha, ds) in held_parts.iter().chain(&fore_parts) {
            let held = held.unwrap();
            let view = tex(self, t);
            let gpu = held_buffers(device, &held.pos, &held.uv, &held.idx);
            let mut u = U::default();
            common(&mut u);
            u.set(LINE, [0.0, 0.0, 0.0, *alpha]);
            layers_laid.push((self.group(device, &[&view]), gpu, u, *blend, *ds));
        }
        // The whole drawn hand, in the drawn shape and raised, where the modelled one is not.
        let exact = if bound.full.is_some() { hand_exactness(&bound.drawn_hand, &pose.hand, px, 1.0, 4.0, flat) * held.map_or(0.0, |h| h.near).max(if flat { smoothstep(0.0, 0.3, 1.0 - frame.hanging) } else { 0.0 }) } else { 0.0 };
        let fit = similarity2d(&pose.hand, &bound.drawn_hand).filter(|_| exact > 0.0);
        let whole_u = |solid: bool| {
            let fit = fit?;
            let mut u = U::default();
            u.set(FULL_MAP, bound.full_map);
            u.set(PIC_MAP, bound.drawn_pic);
            u.set(J, [frame.view[0] / size.0 as f64, frame.view[1] / size.1 as f64, size.1 as f64, if solid { 1.0 } else { 0.0 }]);
            u.set(ROW0, [fit[0][0], fit[0][1], fit[0][2], 0.0]);
            u.set(ROW1, [fit[1][0], fit[1][1], fit[1][2], 0.0]);
            u.at(I, 1, exact);
            u.set(AWAY, [away[0], if flat { 1.0 } else { 0.0 }, 0.0, 0.0]);
            let w = &bound.drawn_hand;
            u.set(AXIS, [w[0][0], w[0][1], w[9][0] - w[0][0], w[9][1] - w[0][1]]);
            Some(u)
        };
        let whole_group = self.group(device, &[&hand_t, &full_t]);
        // Into the arm's own target.
        let push = |blocks: &mut Vec<U>, u: U| {
            blocks.push(u);
            blocks.len() - 1
        };
        let rest_slot = rest_gpu.as_ref().map(|(_, u)| push(&mut blocks, *u));
        let so = push(&mut blocks, sleeve_outline);
        let sf = push(&mut blocks, sleeve_fill);
        let laid_slots: Vec<usize> = layers_laid.iter().map(|(_, _, u, _, _)| push(&mut blocks, *u)).collect();
        let ho = push(&mut blocks, hand_outline);
        let hf = push(&mut blocks, hand_fill);
        let whole_slot = whole_u(false).map(|u| push(&mut blocks, u));
        // The gap pass's own blocks.
        let hs = len(sub(pose.hand[9], pose.hand[0]));
        let to_buffer = size.0 as f64 / frame.view[0];
        let (mut x0, mut y0, mut x1, mut y1) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
        for p in hand.pos.chunks(3) {
            (x0, x1, y0, y1) = (x0.min(p[0]), x1.max(p[0]), y0.min(p[1]), y1.max(p[1]));
        }
        let scissor = |pad: f64| hand_box(x0, y0, x1, y1, pad, to_buffer, size);
        let (inner, outer) = (scissor(hs * 0.4), scissor(hs * 0.4 + 14.0 * px));
        let step = [px * to_buffer / size.0 as f64, px * to_buffer / size.1 as f64];
        let hole: Vec<f64> = (0..3).map(|i| (d.shade[i] * 0.7 + d.skin[i] * 0.3) / 255.0).collect();
        let tone: Vec<f64> = (0..3).map(|i| (d.shade[i] * 0.55 + d.line[i] * 0.45) / 255.0).collect();
        let mut cover_u = U::default();
        common(&mut cover_u);
        cover_u.set(SOLID, [1.0, 1.0, 1.0, 1.0]);
        cover_u.set(LINE, [0.0, 0.0, 0.0, 1.0]);
        let cover_slot = push(&mut blocks, cover_u);
        let whole_solid_slot = whole_u(true).map(|u| push(&mut blocks, u));
        let mut gap_u = U::default();
        gap_u.set(PIXEL, [1.0 / size.0 as f64, 1.0 / size.1 as f64, step[0], step[1]]);
        gap_u.set(K, [(hs / px * 0.03).max(1.5), hs / px * 0.25, 0.0, 0.0]);
        gap_u.set(HOLE_TONE, [hole[0], hole[1], hole[2], 0.0]);
        gap_u.set(SKIN, [d.skin[0] / 255.0, d.skin[1] / 255.0, d.skin[2] / 255.0, 0.0]);
        gap_u.set(TONE, [tone[0], tone[1], tone[2], 0.0]);
        let gap_slot = push(&mut blocks, gap_u);
        // The composite's.
        let mut comp = U::default();
        comp.set(PIXEL, [1.0 / size.0 as f64, 1.0 / size.1 as f64, 0.0, 0.0]);
        comp.set(J, [frame.view[0] / size.0 as f64, frame.view[1] / size.1 as f64, 0.0, 0.0]);
        let feet: Vec<[f64; 2]> = frame.foot.iter().take(16).copied().collect();
        comp.set(K, [0.0, 0.0, feet.len() as f64, self.glow as f64]);
        for (i, f) in feet.iter().enumerate() {
            comp.0[FOOT + i / 2][(i % 2) * 2] = f[0] as f32;
            comp.0[FOOT + i / 2][(i % 2) * 2 + 1] = f[1] as f32;
        }
        comp.set(SIDES, [frame.sides[0].max(-1e9), frame.sides[1].min(1e9), origin[0] as f64, origin[1] as f64]);
        comp.set(LINE, [0.0, 0.0, 0.0, frame.presence]);
        on_frame(&mut comp);
        let composite_slot = push(&mut blocks, comp);
        // Laid on her canvas: its rows up from the bottom, where her canvas starts there.
        let mut comp_canvas = on_canvas(&comp);
        comp_canvas.at(SIDES, 2, canvas_origin[0] as f64);
        comp_canvas.at(SIDES, 3, canvas_origin[1] as f64);
        let composite_canvas_slot = push(&mut blocks, comp_canvas);
        // The upper arm's mark on her frame (`markUpperArm`), when what is drawn over it is to be
        // drawn again there, or it wears a piece the forearm may be folded in front of.
        let mark = (!draw.leaving && (!draw.front.is_empty() || !draw.cloths.is_empty() || !draw.carried[0].is_empty())).then(|| {
            let mut mu = U::default();
            common(&mut mu);
            on_frame(&mut mu);
            mu.at(A, 2, 0.0);
            mu.set(B, [0.0001, bound.shape.rest_end, 1.0, 0.0]);
            mu.set(SOLID, [1.0, 1.0, 1.0, 1.0]);
            mu.set(GROUND_RECT, s.0[GROUND_RECT].map(f64::from));
            mu.set(TO_DRAWN0, s.0[TO_DRAWN0].map(f64::from));
            mu.set(TO_DRAWN1, s.0[TO_DRAWN1].map(f64::from));
            mu.set(TO_FORE, s.0[TO_FORE].map(f64::from));
            mu.set(UPPER, s.0[UPPER].map(f64::from));
            mu.set(GROUND_BONE, s.0[GROUND_BONE].map(f64::from));
            mu.set(AWAY, s.0[AWAY].map(f64::from));
            mu.at(C, 2, ground_on[0]);
            mu.at(C, 3, ground_on[1]);
            let mut up = mu;
            up.at(SIZE, 2, 2.0 * px);
            let marks = [push(&mut blocks, up), push(&mut blocks, mu)];
            let on_her_canvas = [push(&mut blocks, on_canvas(&up)), push(&mut blocks, on_canvas(&mu))];
            // The portrait's own arm laid under it, all of it behind what the portrait draws there.
            let rest = rest_gpu.as_ref().filter(|_| hung_behind(bound, frame) >= 1.0 && frame.rest.as_ref().is_some_and(|r| r.1 > 0.5)).map(|_| {
                let mut ru = U::default();
                common(&mut ru);
                on_frame(&mut ru);
                ru.set(SOLID, [0.0, 0.0, 0.0, 0.5]);
                ru.set(LINE, [0.0, 0.0, 0.0, 1.0]);
                [push(&mut blocks, ru), push(&mut blocks, on_canvas(&ru))]
            });
            (marks, on_her_canvas, rest)
        });
        // Its hand and wrist, solid, pushed a pixel toward the eye: what marks her stencil there
        // (`markUpperArm`'s last step, `markArm3DHand`).
        let hand_mark = (mark.is_some() || surface).then(|| {
            let mut hu = U::default();
            common(&mut hu);
            on_frame(&mut hu);
            hu.at(SIZE, 2, px);
            hu.set(SOLID, [1.0, 1.0, 1.0, 1.0]);
            hu.set(LINE, [0.0, 0.0, 0.0, 1.0]);
            [push(&mut blocks, hu), push(&mut blocks, on_canvas(&hu))]
        });
        // And the drawn hand laid where the modelled one is not.
        let whole_mark = whole_u(true).filter(|_| hand_mark.is_some()).map(|mut u| {
            on_frame(&mut u);
            u.at(SIDES, 2, origin[0] as f64);
            u.at(SIDES, 3, origin[1] as f64);
            let mut canvas = on_canvas(&u);
            canvas.at(SIDES, 2, canvas_origin[0] as f64);
            canvas.at(SIDES, 3, canvas_origin[1] as f64);
            [push(&mut blocks, u), push(&mut blocks, canvas)]
        });
        let bytes: Vec<u8> = blocks.iter().flat_map(|b| {
            let mut v = bytemuck::cast_slice::<[f32; 4], u8>(&b.0).to_vec();
            v.resize(BLOCK, 0);
            v
        }).collect();
        // (Each arm drawn this frame has blocks of its own: all are written before any is drawn.)
        if *base + blocks.len() > SLOTS {
            return None;
        }
        let first = *base;
        queue.write_buffer(&self.uniforms, (first * BLOCK) as u64, &bytes);
        *base += blocks.len();
        let at = |slot: usize| ((first + slot) * BLOCK) as u32;
        // Pipelines.
        let keys = [
            (Program::Held, false, Ds::Off, Blend::Over, Into::Msaa),
            (Program::Held, false, Ds::Off, Blend::OverDrawn, Into::Msaa),
            (Program::Held, false, Ds::NotHand, Blend::Over, Into::Msaa),
            (Program::Sleeve, true, Ds::Depth, Blend::Over, Into::Msaa),
            (Program::Sleeve, false, Ds::Depth, Blend::Over, Into::Msaa),
            (Program::Hand, true, Ds::MarkHand, Blend::Over, Into::Msaa),
            (Program::Hand, true, Ds::Depth, Blend::Over, Into::Msaa),
            (Program::Hand, false, Ds::MarkHand, Blend::Over, Into::Msaa),
            (Program::Hand, false, Ds::Depth, Blend::Over, Into::Msaa),
            (Program::Whole, false, Ds::NotHand, Blend::Over, Into::Msaa),
            (Program::Hand, false, Ds::Off, Blend::None, Into::Plain),
            (Program::Whole, false, Ds::Off, Blend::None, Into::Plain),
            (Program::Gap, false, Ds::Off, Blend::None, Into::Plain),
            (Program::Gap2, false, Ds::Off, Blend::Over, Into::Plain),
        ];
        for (program, cull, ds, blend, target) in keys {
            self.pipeline(device, Key { program, cull, ds, blend, target });
        }
        let t = self.target.as_ref().unwrap();
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("arm3d"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &t.msaa, depth_slice: None, resolve_target: Some(&t.resolved), ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Discard } })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &t.depth,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Discard }),
                    stencil_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(0), store: wgpu::StoreOp::Discard }),
                }),
                ..Default::default()
            });
            if let (Some((gpu, _)), Some(slot)) = (&rest_gpu, rest_slot) {
                pass.set_pipeline(pipe(self, Program::Held, false, Ds::Off, Blend::Over, Into::Msaa));
                pass.set_bind_group(0, &rest_group, &[at(slot)]);
                draw_gpu(&mut pass, gpu);
            }
            // The sleeve: its outline first (back faces pushed out), then itself.
            pass.set_bind_group(0, &sleeve_group, &[at(so)]);
            pass.set_pipeline(pipe(self, Program::Sleeve, true, Ds::Depth, Blend::Over, Into::Msaa));
            draw_gpu(&mut pass, &sleeve_gpu);
            pass.set_bind_group(0, &sleeve_group, &[at(sf)]);
            pass.set_pipeline(pipe(self, Program::Sleeve, false, Ds::Depth, Blend::Over, Into::Msaa));
            draw_gpu(&mut pass, &sleeve_gpu);
            // The drawing held over the sleeve and beside it.
            for ((group, gpu, _, blend, ds), slot) in layers_laid.iter().zip(&laid_slots).take(held_parts.len()) {
                pass.set_pipeline(pipe(self, Program::Held, false, *ds, *blend, Into::Msaa));
                pass.set_bind_group(0, group, &[at(*slot)]);
                draw_gpu(&mut pass, gpu);
            }
            // The wrist and hand: both outlines first, then both fills; the hand marks the stencil.
            pass.set_stencil_reference(1);
            for (slot, cull) in [(ho, true), (hf, false)] {
                pass.set_bind_group(0, &hand_group, &[at(slot)]);
                pass.set_pipeline(pipe(self, Program::Hand, cull, Ds::Depth, Blend::Over, Into::Msaa));
                draw_gpu(&mut pass, &wrist_gpu);
                pass.set_pipeline(pipe(self, Program::Hand, cull, Ds::MarkHand, Blend::Over, Into::Msaa));
                draw_gpu(&mut pass, &hand_gpu);
            }
            // The drawn forearm held still, wherever the modelled hand is not.
            for ((group, gpu, _, blend, ds), slot) in layers_laid.iter().zip(&laid_slots).skip(held_parts.len()) {
                pass.set_pipeline(pipe(self, Program::Held, false, *ds, *blend, Into::Msaa));
                pass.set_bind_group(0, group, &[at(*slot)]);
                draw_gpu(&mut pass, gpu);
            }
            // Held as drawn, the whole drawn hand wherever the modelled one is not.
            if let Some(slot) = whole_slot {
                pass.set_pipeline(pipe(self, Program::Whole, false, Ds::NotHand, Blend::Over, Into::Msaa));
                pass.set_bind_group(0, &whole_group, &[at(slot)]);
                pass.draw(0..3, 0..1);
            }
        }
        // The gap shadow and small holes, within the hand's box (`drawGap`).
        if let (Some(inner), Some(outer)) = (inner, outer) {
            {
                let mut pass = plain_pass(encoder, &t.cover, "arm3d cover");
                pass.set_scissor_rect(outer[0], outer[1], outer[2], outer[3]);
                pass.set_pipeline(pipe(self, Program::Hand, false, Ds::Off, Blend::None, Into::Plain));
                pass.set_bind_group(0, &hand_group, &[at(cover_slot)]);
                draw_gpu(&mut pass, &wrist_gpu);
                draw_gpu(&mut pass, &hand_gpu);
                if let Some(slot) = whole_solid_slot {
                    pass.set_pipeline(pipe(self, Program::Whole, false, Ds::Off, Blend::None, Into::Plain));
                    pass.set_bind_group(0, &whole_group, &[at(slot)]);
                    pass.draw(0..3, 0..1);
                }
            }
            let resolved_cover = self.group(device, &[&t.resolved, &t.cover]);
            {
                let mut pass = plain_pass(encoder, &t.mask, "arm3d gap");
                pass.set_scissor_rect(outer[0], outer[1], outer[2], outer[3]);
                pass.set_pipeline(pipe(self, Program::Gap, false, Ds::Off, Blend::None, Into::Plain));
                pass.set_bind_group(0, &resolved_cover, &[at(gap_slot)]);
                pass.draw(0..3, 0..1);
            }
            let mask_group = self.group_read(device, &[&t.mask], &self.nearest);
            {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("arm3d gap over"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &t.resolved, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store } })],
                    ..Default::default()
                });
                pass.set_scissor_rect(inner[0], inner[1], inner[2], inner[3]);
                pass.set_pipeline(pipe(self, Program::Gap2, false, Ds::Off, Blend::Over, Into::Plain));
                pass.set_bind_group(0, &mask_group, &[at(gap_slot)]);
                pass.draw(0..3, 0..1);
            }
        }
        let composite_group = self.group(device, &[&t.resolved]);
        let marks = mark.map(|([up, rest_slot], [up_canvas, rest_canvas], rest)| {
            let hung = hung_behind(bound, frame);
            let up_idx = mark_rows(&sleeve, frame, &bound.rest_arm.2, &pose, hung, true);
            let low_idx = mark_rows(&sleeve, frame, &bound.rest_arm.2, &pose, hung, false);
            let gpu_up = sleeve_buffers_with(device, &sleeve, &up_idx);
            let gpu_low = sleeve_buffers_with(device, &sleeve, &low_idx);
            Marks { up: ([at(up), at(up_canvas)], gpu_up), low: ([at(rest_slot), at(rest_canvas)], gpu_low), rest: rest.zip(rest_gpu).map(|(slots, (gpu, _))| (rest_group, slots.map(at), gpu)) }
        });
        let hand_mark = hand_mark.map(|[slot, canvas]| HandMark { slots: [at(slot), at(canvas)], wrist: hand_buffers(device, &wrist, None, None), hand: hand_buffers(device, &hand, None, None) });
        let whole_mark = whole_mark.map(|slots| (whole_group, slots.map(&at)));
        Some(Pass { composite: (composite_group, at(composite_slot), at(composite_canvas_slot)), sleeve_group, hand_group, marks, hand_mark, whole_mark })
    }

    /// Lays the arm rendered last onto her canvas (`pass` open on it, upside down, her canvas's
    /// viewport set).
    pub(crate) fn composite(&mut self, device: &wgpu::Device, pass: &mut wgpu::RenderPass, arm: &Pass) {
        let key = Key { program: Program::Composite, cull: false, ds: Ds::Off, blend: Blend::Over, target: Into::Canvas };
        self.pipeline(device, key);
        pass.set_pipeline(&self.pipelines[&key]);
        pass.set_bind_group(0, &arm.composite.0, &[arm.composite.2]);
        pass.draw(0..3, 0..1);
    }

    /// `markUpperArm`: the stencil bit set where her upper arm is (with `upper`; else only where it
    /// was set before), less where the forearm or hand crosses it; on her canvas or her surface as
    /// kept (`into`).
    pub(crate) fn mark(&mut self, device: &wgpu::Device, pass: &mut wgpu::RenderPass, arm: &Pass, upper: bool, into: Into) {
        let (Some(m), Some(h)) = (&arm.marks, &arm.hand_mark) else { return };
        for (program, cull) in [(Program::Sleeve, false), (Program::Hand, false), (Program::Held, false), (Program::Whole, false)] {
            self.pipeline(device, Key { program, cull, ds: Ds::MarkArm, blend: Blend::Mark, target: into });
        }
        let sleeve = &self.pipelines[&Key { program: Program::Sleeve, cull: false, ds: Ds::MarkArm, blend: Blend::Mark, target: into }];
        let hand = &self.pipelines[&Key { program: Program::Hand, cull: false, ds: Ds::MarkArm, blend: Blend::Mark, target: into }];
        // Its blocks drawn the right way up, or upside down.
        let k = usize::from(into == Into::Canvas);
        if let (true, Some((group, slots, gpu))) = (upper, &m.rest) {
            pass.set_stencil_reference(STENCIL);
            pass.set_pipeline(&self.pipelines[&Key { program: Program::Held, cull: false, ds: Ds::MarkArm, blend: Blend::Mark, target: into }]);
            pass.set_bind_group(0, group, &[slots[k]]);
            draw_gpu(pass, gpu);
        }
        pass.set_pipeline(sleeve);
        if upper {
            pass.set_stencil_reference(STENCIL);
            pass.set_bind_group(0, &arm.sleeve_group, &[m.up.0[k]]);
            draw_gpu(pass, &m.up.1);
        }
        pass.set_stencil_reference(0);
        pass.set_bind_group(0, &arm.sleeve_group, &[m.low.0[k]]);
        draw_gpu(pass, &m.low.1);
        pass.set_pipeline(hand);
        pass.set_bind_group(0, &arm.hand_group, &[h.slots[k]]);
        draw_gpu(pass, &h.wrist);
        draw_gpu(pass, &h.hand);
        // And the drawn hand laid where the modelled one is not: a fingertip that is the drawing's alone would be under the coat.
        if let Some((group, slots)) = &arm.whole_mark {
            pass.set_pipeline(&self.pipelines[&Key { program: Program::Whole, cull: false, ds: Ds::MarkArm, blend: Blend::Mark, target: into }]);
            pass.set_bind_group(0, group, &[slots[k]]);
            pass.draw(0..3, 0..1);
        }
    }

    /// Lays the arm rendered last on her surface for the light (`pass` open on it with its stencil
    /// cleared, her canvas's viewport set): flat at an arm's height, and again where its hand and
    /// wrist are (the drawn hand laid where the modelled one is not too) at a hand's, what lies behind
    /// it no part of its surface (`draw` with a surface).
    pub(crate) fn lay_on_surface(&mut self, device: &wgpu::Device, pass: &mut wgpu::RenderPass, arm: &Pass) {
        let keys = [
            Key { program: Program::SurfaceArm, cull: false, ds: Ds::Off, blend: Blend::Over, target: Into::Frame },
            Key { program: Program::Hand, cull: false, ds: Ds::MarkArm, blend: Blend::Mark, target: Into::Frame },
            Key { program: Program::SurfaceHand, cull: false, ds: Ds::OnArm, blend: Blend::Over, target: Into::Frame },
            Key { program: Program::Whole, cull: false, ds: Ds::MarkArm, blend: Blend::Mark, target: Into::Frame },
        ];
        for key in keys {
            self.pipeline(device, key);
        }
        pass.set_pipeline(&self.pipelines[&keys[0]]);
        pass.set_bind_group(0, &arm.composite.0, &[arm.composite.1]);
        pass.draw(0..3, 0..1);
        let Some(h) = &arm.hand_mark else { return };
        pass.set_stencil_reference(STENCIL);
        pass.set_pipeline(&self.pipelines[&keys[1]]);
        pass.set_bind_group(0, &arm.hand_group, &[h.slots[0]]);
        draw_gpu(pass, &h.wrist);
        draw_gpu(pass, &h.hand);
        if let Some((group, slots)) = &arm.whole_mark {
            pass.set_pipeline(&self.pipelines[&keys[3]]);
            pass.set_bind_group(0, group, &[slots[0]]);
            pass.draw(0..3, 0..1);
        }
        pass.set_pipeline(&self.pipelines[&keys[2]]);
        pass.set_bind_group(0, &arm.composite.0, &[arm.composite.1]);
        pass.draw(0..3, 0..1);
    }

    /// Forgets what pictures no frame draws any more.
    pub(crate) fn keep(&mut self, live: &std::collections::HashSet<u64>) {
        self.textures.retain(|id, _| live.contains(id));
    }
}

/// The marks a drawn arm leaves on her frame's stencil: their uniforms' slots, the right way up (her
/// surface as kept) and upside down (her canvas), and their meshes.
pub(crate) struct Marks {
    up: ([u32; 2], Gpu),
    low: ([u32; 2], Gpu),
    /// The portrait's own arm laid under it, hanging: its picture, and as the others.
    rest: Option<(wgpu::BindGroup, [u32; 2], Gpu)>,
}

/// Its hand and wrist as they mark a stencil: their uniforms' slots, as `Marks` has them, and their
/// meshes.
pub(crate) struct HandMark {
    slots: [u32; 2],
    wrist: Gpu,
    hand: Gpu,
}

/// An arm rendered into its own target, ready to lay on her.
pub(crate) struct Pass {
    /// What binds the arm's target, and its uniforms' slots laid on her surface as kept (her canvas's
    /// origin in it, its rows down from the top) and on her canvas (upside down).
    composite: (wgpu::BindGroup, u32, u32),
    sleeve_group: wgpu::BindGroup,
    hand_group: wgpu::BindGroup,
    pub(crate) marks: Option<Marks>,
    hand_mark: Option<HandMark>,
    /// The drawn hand laid where the modelled one is not, as it marks her surface and what stands in
    /// front of the upper arm: what it is drawn from, and its uniforms' slots (as `HandMark`'s).
    whole_mark: Option<(wgpu::BindGroup, [u32; 2])>,
}

fn plain_pass<'e>(encoder: &'e mut wgpu::CommandEncoder, view: &wgpu::TextureView, label: &str) -> wgpu::RenderPass<'e> {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some(label),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment { view, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store } })],
        ..Default::default()
    })
}

fn draw_gpu(pass: &mut wgpu::RenderPass, gpu: &Gpu) {
    if gpu.count == 0 {
        return;
    }
    pass.set_vertex_buffer(0, gpu.vertices.slice(..));
    pass.set_index_buffer(gpu.indices.slice(..), wgpu::IndexFormat::Uint32);
    pass.draw_indexed(0..gpu.count, 0, 0..1);
}

/// The attributes `parts` give (each its values and how many to a vertex), side by side in each
/// of `n` vertices.
fn buffer(device: &wgpu::Device, n: usize, parts: &[(&[f32], usize)]) -> wgpu::Buffer {
    let mut data = Vec::with_capacity(n * parts.iter().map(|p| p.1).sum::<usize>());
    for i in 0..n {
        for (values, k) in parts {
            for c in 0..*k {
                data.push(values.get(i * k + c).copied().unwrap_or(0.0));
            }
        }
    }
    // (A buffer is never empty.)
    if data.is_empty() {
        data = vec![0.0; 4];
    }
    device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("arm3d"), contents: bytemuck::cast_slice(&data), usage: wgpu::BufferUsages::VERTEX })
}

fn index_buffer(device: &wgpu::Device, idx: &[u32]) -> (wgpu::Buffer, u32) {
    let data: Vec<u32> = if idx.is_empty() { vec![0; 3] } else { idx.to_vec() };
    (device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("arm3d"), contents: bytemuck::cast_slice(&data), usage: wgpu::BufferUsages::INDEX }), idx.len() as u32)
}

fn f32s(v: &[f64]) -> Vec<f32> {
    v.iter().map(|x| *x as f32).collect()
}

/// `drawSleeve`'s attributes: positions, normals, uv, where the hanging sleeve has each point on
/// her canvas (points past the elbow, where they are now), and the elbow's own places.
fn sleeve_buffers(device: &wgpu::Device, m: &Mesh, bound: &Bound, frame: &Frame) -> Gpu {
    sleeve_with(device, m, &m.idx, Some((bound, frame)))
}

fn sleeve_buffers_with(device: &wgpu::Device, m: &Mesh, idx: &[u32]) -> Gpu {
    sleeve_with(device, m, idx, None)
}

fn sleeve_with(device: &wgpu::Device, m: &Mesh, idx: &[u32], with: Option<(&Bound, &Frame)>) -> Gpu {
    let n = m.pos.len() / 3;
    let mut pic = vec![0.0f32; n * 2];
    if let Some((bound, frame)) = with {
        let k = bound.hang_pic.len().min(n * 2);
        pic[..k].copy_from_slice(&bound.hang_pic[..k]);
        for i in bound.hang_pic.len() / 2..n {
            pic[i * 2] = (m.pos[i * 3] / frame.view[0]) as f32;
            pic[i * 2 + 1] = (m.pos[i * 3 + 1] / frame.view[1]) as f32;
        }
    }
    let own = m.own.as_ref().map_or_else(|| vec![0.0f32; n * 2], |o| f32s(o));
    let (indices, count) = index_buffer(device, idx);
    Gpu { vertices: buffer(device, n, &[(&f32s(&m.pos), 3), (&f32s(&m.nrm), 3), (&f32s(&m.uv), 2), (&pic, 2), (&own, 2)]), indices, count }
}

/// Where a hand's points lie on its pictures and how much each shows there, as drawn and hanging.
/// A picture laid on a mesh (`pic`, `wt`).
type Pic<'a> = (&'a Vec<f32>, &'a Vec<f32>);

/// Nowhere in a picture (`OFF_PICTURE`): past its edge by far, where the hand's shading takes none of it (at its corner, 0,
/// it would).
const OFF_PICTURE: f32 = -1e3;

/// `arm3DWristPic`: where each vertex of the wrist (the bare forearm too; `n` of them), as it is at `pose`, lies in the
/// gesture's picture, and how squarely that saw it; none where it is as bound, for a wrist of these rings. A forearm on its
/// way from another gesture's cuff, or bent so its cuff is further off the hand than drawn, has others: its place is found
/// anew, at the drawn pose with the cuff it has now. Not with more of it bare than was drawn, which has its sleeve there;
/// that has no picture.
pub(crate) fn wrist_pic(bound: &Bound, n: usize, pose: &Pose, hanging: f64) -> Option<(Vec<f32>, Vec<f32>)> {
    if bound.wrist_pic.len() == n * 2 {
        return None;
    }
    if hanging >= 1.0 || bound.shape.cuff < bound.drawn_cuff - 1e-3 {
        return Some((vec![OFF_PICTURE; n * 2], vec![0.0; n]));
    }
    Some(wrist_pic_anew(&bound.shape, &bound.drawn_hand, bound.drawn_fore, bound.drawn_pic, wrist_bare(&bound.shape, pose, hanging)))
}

/// Its place found anew: at the drawn pose (`hand`, `e`, `w`), `bare` as it is now, in a picture that has the canvas at `at`.
pub(crate) fn wrist_pic_anew(shape: &Shape, hand: &[V3], [e, w]: [V3; 2], at: [f64; 4], bare: bool) -> (Vec<f32>, Vec<f32>) {
    let pose = Pose { s: e, e, w, hand: hand.to_vec() };
    project(&wrist_mesh_as(shape, &pose, 0.0, bare), &|x, y| [(x - at[0]) * at[2], (y - at[1]) * at[3]])
}

/// `sendPart`: `drawHand`'s attributes; a picture not given, nothing of it.
fn hand_buffers(device: &wgpu::Device, m: &Mesh, pic: Option<Pic>, hang: Option<Pic>) -> Gpu {
    let n = m.pos.len() / 3;
    let zeros2 = vec![0.0f32; n * 2];
    let zeros1 = vec![0.0f32; n];
    let (pic, wt) = pic.unwrap_or((&zeros2, &zeros1));
    let (hang_pic, hang_wt) = hang.unwrap_or((&zeros2, &zeros1));
    let opt = |v: &Option<Vec<f64>>| v.as_ref().map_or_else(|| zeros1.clone(), |v| f32s(v));
    let (indices, count) = index_buffer(device, &m.idx);
    Gpu {
        vertices: buffer(
            device,
            n,
            &[(&f32s(&m.pos), 3), (&f32s(&m.nrm), 3), (&f32s(&m.uv), 2), (pic, 2), (wt, 1), (hang_pic, 2), (hang_wt, 1), (&opt(&m.along), 1), (&opt(&m.face), 1)],
        ),
        indices,
        count,
    }
}

fn held_buffers(device: &wgpu::Device, pos: &[f32], uv: &[f32], idx: &[u32]) -> Gpu {
    let (indices, count) = index_buffer(device, idx);
    Gpu { vertices: buffer(device, pos.len() / 2, &[(pos, 2), (uv, 2)]), indices, count }
}

/// How far a bust's arm is behind what the portrait draws over its arm all the way down, as drawn: hanging. (Come out in
/// front below the elbow, its sleeve would step over the coat's side as she leans.)
fn hung_behind(bound: &Bound, frame: &Frame) -> f64 {
    if bound.shape.rest_fore.is_none() { super::math::smoothstep(0.93, 1.0, frame.hanging) } else { 0.0 }
}

/// The sleeve's triangles `markUpperArm` marks: by the v they wear, the upper arm (`up`: as far
/// down as it stays the portrait's) or what clears the mark below the elbow.
fn mark_rows(sleeve: &Mesh, frame: &Frame, rest_at: &[f64], pose: &Pose, hung: f64, up: bool) -> Vec<u32> {
    let was = [rest_at[2] - rest_at[0], rest_at[3] - rest_at[1]];
    let moved = (pose.e[0] - pose.s[0] - was[0]).hypot(pose.e[1] - pose.s[1] - was[1]) / was[0].hypot(was[1]).max(1e-6);
    let smooth = super::math::smoothstep;
    let stays = (1.0 - smooth(0.08, 0.3, moved)) * smooth(0.0, 0.05, 1.0 - frame.hanging) * smooth(0.3, 0.6, frame.hanging);
    let down = 0.36 + 0.14 * stays;
    let (lo, hi) = if up { (f64::NEG_INFINITY, down + (1.2 - down) * hung) } else { (f64::max(0.5, 1.2 * hung), f64::INFINITY) };
    let gained = sleeve.gained.unwrap_or(usize::MAX);
    let mut keep = Vec::new();
    for (k, t) in sleeve.idx.chunks(3).enumerate() {
        let i = k * 3;
        let v = if i < gained || frame.hanging >= 1.0 { sleeve.uv[t[0] as usize * 2 + 1] } else { 0.5 };
        if v >= lo && v < hi {
            keep.extend_from_slice(t);
        }
    }
    keep
}

fn pipe(v: &View, program: Program, cull: bool, ds: Ds, blend: Blend, target: Into) -> &wgpu::RenderPipeline {
    &v.pipelines[&Key { program, cull, ds, blend, target }]
}

/// A picture as `arm3DTexture` makes it: its pixels as level 0 and, mipmapped, the levels under it made on the GPU as
/// the reference player's `generateMipmap` makes them (`levels`: where a level above is odd across, a 2 × 2 mean would
/// drift up to a texel from them, and the hand's edges are read from those levels).
pub(crate) fn upload(device: &wgpu::Device, queue: &wgpu::Queue, tex: &Tex) -> wgpu::Texture {
    let size = wgpu::Extent3d { width: tex.width, height: tex.height, depth_or_array_layers: 1 };
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("arm3d picture"),
        size,
        mip_level_count: if tex.mip { size.max_mips(wgpu::TextureDimension::D2) } else { 1 },
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: COLOR,
        // (Drawn into to make its levels; read back by the test of them.)
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::COPY_SRC | if tex.mip { wgpu::TextureUsages::RENDER_ATTACHMENT } else { wgpu::TextureUsages::empty() },
        view_formats: &[],
    });
    queue.write_texture(
        texture.as_image_copy(),
        &tex.pixels,
        wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(tex.width * 4), rows_per_image: Some(tex.height) },
        size,
    );
    crate::levels::make(device, queue, &texture, COLOR);
    texture
}
