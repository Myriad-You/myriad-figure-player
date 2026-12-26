//! Drawing her with wgpu: one vertex and index buffer for every layer, the eye mask pass, then
//! the colour pass, aspect-fit and centred in the target. The target is whatever the caller
//! gives: the headset's SurfaceEntity, or a texture read back to a file.
//!
//! She is drawn into a canvas of her own as the web's figure is drawn into its canvas (`SAMPLES` a
//! pixel, upside down), resolved, and turned back the right way up onto the target.

use wgpu::util::DeviceExt;

use std::collections::{HashMap, HashSet};

use crate::arm3d::view::{CANVAS_STENCIL, DEPTH, Into as ArmInto, STENCIL, View as ArmView};
use crate::clip_masks::ClipMasks;
use crate::frame::{behind_face, crowned, drawn, hiding_face};
use crate::stage::Pose;
use crate::mesh::{Mesh, Vertex};
use crate::mouth::MouthTexture;
use crate::package::{Rig, RigError, Side};

const LAYER_SLOTS: usize = 512;
/// The frame's numbers a draw always writes, and all its uniform holds: the shares of what is moving between two places
/// come after (`shares` in rig.wgsl).
pub(crate) const FRAME_NUMBERS: usize = 92;
pub(crate) const SHARES: usize = 256;
const FRAME_BYTES: u64 = ((FRAME_NUMBERS + SHARES) * 4) as u64;

/// What of her a draw is, as rig.wgsl reads it from the instance: a layer in its own place, again behind her face, her
/// scalp over her face, a brow over her hair.
const OWN: u32 = 0;
const BEHIND: u32 = 1;
const CROWN: u32 = 2;
const BROW: u32 = 3;

/// What a layer's state has in `z`, as rig.wgsl reads it (1 and 2, an eye white's side, are the mask's): seen from behind
/// her face, in its own place; and just before her face.
const PAST_FACE: f32 = 3.0;
const ON_FACE: f32 = 4.0;

/// The instance that draws as `what`, whole (`held` 0) or at the `held`th of the frame's shares.
fn instance(what: u32, held: u32) -> std::ops::Range<u32> {
    let at = what + 4 * held;
    at..at + 1
}

/// The atlas is RGBA bytes as the Mac uploads them (`rgba8Unorm`, not sRGB): she blends in gamma
/// space as she does on the web and the Mac. The target should be non-sRGB too.
pub const ATLAS_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const MASK_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// How much of a bust's height fades out at its lower edge: the Mac's 40 of 341 points.
const BUST_FADE: f32 = 0.12;

/// Her canvas's samples a pixel: the web's canvas is antialiased (`stage.ts` `antialias: true`), four
/// samples where Chrome draws it. She is drawn into it as the web's figure is drawn into that canvas,
/// upside down: ANGLE lays GL's framebuffers in Metal's memory rows up from the bottom, so a pixel's
/// samples lie mirrored against a top-down target's and an edge's share of them with them, and the
/// rasterizer's rules are met from the other side. Resolved, it is turned back the right way up
/// (`docs/light.md` §5 resolves the frame out of the multisampled canvas). Her eye mask, her surface for
/// the light as kept (what a modelled arm lays on it), the light and a bust's fade are drawn into
/// targets of one sample, as the web's are drawn into framebuffers of their own, the right way up.
/// (`rows` in rig.wgsl: each pipeline drawing into her canvas is made with it −1.)
pub(crate) const SAMPLES: u32 = 4;

pub struct Renderer {
    color: wgpu::RenderPipeline,
    mask: wgpu::RenderPipeline,
    sticker: wgpu::RenderPipeline,
    /// A bust's soft lower edge, over the finished figure (`bustFade.ts`).
    bust_fade: wgpu::RenderPipeline,
    /// Her line colour, which the thinking sticker is drawn in.
    ink: [f32; 3],
    /// Her crying eyes, left and right: each one's layer and place in the atlas.
    crying: [Option<(usize, [f32; 4])>; 2],
    frame: wgpu::Buffer,
    layers: wgpu::Buffer,
    tints: wgpu::Buffer,
    shared: wgpu::BindGroup,
    mask_layout: wgpu::BindGroupLayout,
    mask_target: Option<MaskTarget>,
    /// How the package's switches move her layers (docs/format.md §5.15), and what its clips cut them to, if it has any.
    drawing: Option<std::sync::Arc<crate::drawing::Drawing<usize>>>,
    clip_masks: Option<ClipMasks>,
    positions: wgpu::Buffer,
    vertex_count: usize,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    /// Each layer's run of `indices`, and where the face's begins.
    spans: Vec<std::ops::Range<u32>>,
    /// Her neck is drawn through her collar's opening (`Mesh::clip`): the layers one by one.
    clipped: bool,
    face: Option<u32>,
    /// The layer that is.
    face_layer: Option<usize>,
    /// Her face's layer, the back hair's redrawn over it within her face's silhouette, and the
    /// band it fades through with the back hair's place in the atlas (`RigCrownOcclusion`).
    crown: Option<(usize, usize, [f32; 4])>,
    /// Her neck drawn over her open top, fading into its skin (`RigNeckSurface`), as the frame
    /// carries it: its band and contour's span, its place in the atlas, its layer (−1 for none),
    /// and the contour's 16 columns.
    neck: [f32; 44],
    mask_indices: Option<(wgpu::Buffer, u32)>,
    canvas: [f32; 2],
    /// Atlas pixels per canvas unit (`atlasTexelsPerUnit`): how the atlas is read follows from it.
    texels_per_unit: f64,
    /// Which layers are packed finer than the rest of the atlas (`atlas_layer_finer`), each read at its own level.
    finer: Vec<bool>,
    /// A bust (no ground to stand on) fades out at its lower edge.
    /// Whether she is a bust (no ground under her) whose lower edge fades, as the host asked
    /// (`set_bust_fade`); off until asked.
    bust: bool,
    fade_asked: bool,
    /// The atlas and its mip levels, the package's rows alone as the reference player has them, unless a layer reads
    /// below them (`upload_rows`). The rows
    /// added below it at load hold what is drawn with pictures of its own (the pieces cut out of their layers, her
    /// painted mouth); her mesh's places in it, and the rectangles read with them, are in shares of the rows on the
    /// GPU (`Playback::uv_rect`).
    atlas: wgpu::Texture,
    /// Her painted mouth's picture of its own (`ContinuousMouthTexture`), if her mouth is painted.
    mouth: Option<MouthPicture>,
    /// A layer drawn with a picture of its own (`own_fs`), and what binds that picture by its layer
    /// and picture.
    own: wgpu::RenderPipeline,
    own_layout: wgpu::BindGroupLayout,
    own_sampler: wgpu::Sampler,
    owned: HashMap<(usize, u64), wgpu::BindGroup>,
    /// Each piece cut out of a layer it shared, with a picture of its own (`createCutTexture`).
    cuts: Vec<(usize, crate::arm3d::picture::Tex, [f32; 4])>,
    /// Her jewellery's glints, each drawn right after its piece.
    glint: crate::glint_pass::GlintPass,
    /// Each layer's place in the atlas.
    rects: Vec<[f32; 4]>,
    /// Her layers drawn again where the stencil marks a modelled arm's upper arm, those with
    /// pictures of their own likewise, those drawn anywhere while the stencil is on, and a cloth
    /// marking the stencil where it is drawn: into her canvas.
    front: wgpu::RenderPipeline,
    front_own: wgpu::RenderPipeline,
    free_own: wgpu::RenderPipeline,
    mark_own: wgpu::RenderPipeline,
    /// One of her layers marking the stencil where it is drawn, from the atlas: a piece worn on a modelled arm.
    mark: wgpu::RenderPipeline,
    /// The same onto her surface for the light as kept (one sample, the right way up): what she draws
    /// over a modelled arm's upper arm, and a cloth marking the stencil.
    kept_front: wgpu::RenderPipeline,
    kept_mark_own: wgpu::RenderPipeline,
    kept_mark: wgpu::RenderPipeline,
    /// The modelled gesture arms, and the stencil they mark on her surface as kept.
    arm: ArmView,
    stencil: Option<((u32, u32), wgpu::TextureView)>,
    /// Her canvas (`SAMPLES`), and what turns it back the right way up.
    canvas_target: Option<CanvasTarget>,
    turn_back: wgpu::RenderPipeline,
    turn_back_layout: wgpu::BindGroupLayout,
    /// How far she is lifted for glasses that add light to the room (`glowed`): 0 not at all.
    glow: f32,
    /// Her brows, drawn again over her front hair as they show through it, over her face's skin
    /// only: the brow layers, the front hair's, and her head's face, whose coverage keeps them to it.
    brows: Vec<usize>,
    front_hair: Vec<bool>,
    /// Her eye whites, drawn however faint (`retainWhenHidden`): a shut eye's white still masks its iris.
    retained: Vec<bool>,
    /// Layers drawn as ordinary pictures (`Layer::ordinary`).
    ordinary: Vec<bool>,
    head_face: Vec<usize>,
    /// Her light (`docs/light.md`): asked and eased, drawn over her frame once asked for; her light
    /// atlas, and what draws her from it as her surface.
    lighting: crate::light::Lighting,
    light_pass: Option<crate::light_pass::LightPass>,
    light_atlas: Option<LightAtlas>,
    format: wgpu::TextureFormat,
    shared_layout: wgpu::BindGroupLayout,
    atlas_sampler: wgpu::Sampler,
    finer_sampler: wgpu::Sampler,
}

/// Her light atlas on the GPU, and what draws her from it: its own frame uniforms (not lifted for
/// glasses), her layers' states, the light atlas in place of the atlas and no tints.
struct LightAtlas {
    frame: wgpu::Buffer,
    shared: wgpu::BindGroup,
}

struct MaskTarget {
    size: (u32, u32),
    view: wgpu::TextureView,
    group: wgpu::BindGroup,
}

/// Her canvas, the target's size: its colour and stencil (`SAMPLES` a pixel), what it resolves to
/// (upside down), and what binds that to be turned back.
struct CanvasTarget {
    size: (u32, u32),
    color: wgpu::TextureView,
    stencil: wgpu::TextureView,
    resolved: wgpu::TextureView,
    group: wgpu::BindGroup,
}

impl Renderer {
    /// Limits the rig's atlas asks of the device: as large as the adapter allows, up to 8192.
    pub fn limits(adapter: &wgpu::Adapter) -> wgpu::Limits {
        let mut limits = wgpu::Limits::downlevel_defaults().using_resolution(adapter.limits());
        limits.max_texture_dimension_2d = adapter.limits().max_texture_dimension_2d.min(crate::package::ATLAS_MAX_SIDE);
        limits
    }

    /// Draws `rig` with `mesh` (`Mesh::build` of its playback).
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, format: wgpu::TextureFormat, rig: &Rig, mesh: &Mesh) -> Result<Renderer, RigError> {
        let playback = &rig.playback;
        if playback.layers.len() > LAYER_SLOTS {
            return Err(RigError("rig layer count invalid"));
        }
        let atlas = &rig.atlas;
        let read = playback.atlas_read_height.map_or(atlas.height, |h| (h as u32).min(atlas.height)).max(1);
        // As her mesh has them (`Playback::atlas_rows`), for a rig read whole: its places in the atlas are shares of them.
        let rows = match playback.atlas_rows {
            Some((height, rows)) if height == atlas.height as usize => rows as u32,
            Some(_) => return Err(RigError("rig atlas not the one its mesh was laid on")),
            None => upload_rows(playback, atlas.height, read),
        };
        if atlas.width.max(rows) > device.limits().max_texture_dimension_2d {
            return Err(RigError("rig atlas larger than this GPU takes"));
        }

        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("rig atlas"),
            size: wgpu::Extent3d { width: atlas.width, height: rows, depth_or_array_layers: 1 },
            mip_level_count: crate::package::level_count(atlas.width, rows),
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: ATLAS_FORMAT,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        // Level 0 as decoded; the rest made on the GPU, as the reference player's are (`levels`).
        queue.write_texture(
            texture.as_image_copy(),
            &atlas.levels[0][..(atlas.width * rows * 4) as usize],
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(atlas.width * 4), rows_per_image: Some(rows) },
            wgpu::Extent3d { width: atlas.width, height: rows, depth_or_array_layers: 1 },
        );
        crate::levels::make(device, queue, &texture, ATLAS_FORMAT);
        let atlas_view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            // Drawn smaller and slanted, hair strands and outlines keep their line (`ATLAS_MAX_ANISOTROPY`).
            anisotropy_clamp: ATLAS_MAX_ANISOTROPY,
            ..atlas_sampling("rig atlas")
        });
        // `createFinerAtlasSampler`: no finer than level 1, which in a layer packed twice as fine is what the rest have for 0.
        let finer_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            anisotropy_clamp: ATLAS_MAX_ANISOTROPY,
            lod_min_clamp: 1.0,
            ..atlas_sampling("rig atlas, finer layers")
        });

        let texels_per_unit = texels_per_unit(&playback.layers, rig.atlas.width as f64);
        let finer: Vec<bool> = playback.layers.iter().map(|l| atlas_layer_finer(l, (rig.atlas.width as f64, rig.atlas.height as f64), texels_per_unit)).collect();
        let frame = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("rig frame"),
            size: FRAME_BYTES,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let layers = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("rig layers"),
            size: (2 * LAYER_SLOTS * 16) as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let tints = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("rig tints"),
            size: (LAYER_SLOTS * 16) as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        queue.write_buffer(&tints, 0, bytemuck::cast_slice(&[[1.0f32; 4]; LAYER_SLOTS]));

        let visible = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let shared_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("rig shared"),
            entries: &[
                uniform_entry(0, visible),
                uniform_entry(1, wgpu::ShaderStages::FRAGMENT),
                texture_entry(2, true),
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                uniform_entry(4, wgpu::ShaderStages::FRAGMENT),
                wgpu::BindGroupLayoutEntry {
                    binding: 5,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let mask_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("rig eye mask"),
            entries: &[texture_entry(0, false)],
        });
        let atlas_sampler = sampler.clone();
        let shared = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("rig shared"),
            layout: &shared_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: frame.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: layers.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&atlas_view) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(&sampler) },
                wgpu::BindGroupEntry { binding: 4, resource: tints.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::Sampler(&finer_sampler) },
            ],
        });

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("rig"),
            source: wgpu::ShaderSource::Wgsl(include_str!("rig.wgsl").into()),
        });
        // Positions change every frame; where each vertex samples and its layer do not.
        let position_layout = wgpu::VertexBufferLayout {
            array_stride: 8,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![0 => Float32x2],
        };
        let vertex_layout = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Vertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![1 => Float32x2, 2 => Uint32],
        };
        // Into her canvas (`SAMPLES` a pixel, upside down: `rows` −1), or one sample the right way up.
        let drawn_with = |samples: u32| {
            let constants: &'static [(&'static str, f64)] = if samples > 1 { &[("rows", -1.0)] } else { &[] };
            (wgpu::PipelineCompilationOptions { constants, ..Default::default() }, wgpu::MultisampleState { count: samples, ..Default::default() })
        };
        #[allow(clippy::too_many_arguments)]
        let pipeline = |layouts: &[Option<&wgpu::BindGroupLayout>], entry: &str, format: wgpu::TextureFormat, blend: wgpu::BlendState, write: wgpu::ColorWrites, depth_stencil: Option<wgpu::DepthStencilState>, samples: u32| {
            let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(entry),
                bind_group_layouts: layouts,
                ..Default::default()
            });
            let (compilation_options, multisample) = drawn_with(samples);
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(entry),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs"),
                    compilation_options: compilation_options.clone(),
                    buffers: &[Some(position_layout.clone()), Some(vertex_layout.clone())],
                },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil,
                multisample,
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(entry),
                    compilation_options,
                    targets: &[Some(wgpu::ColorTargetState { format, blend: Some(blend), write_mask: write })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let color = pipeline(&[Some(&shared_layout), Some(&mask_layout)], "color_fs", format, wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING, wgpu::ColorWrites::ALL, None, SAMPLES);
        let own_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("rig own picture"),
            entries: &[
                texture_entry(0, true),
                wgpu::BindGroupLayoutEntry { binding: 1, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
                uniform_entry(2, wgpu::ShaderStages::FRAGMENT),
            ],
        });
        let own = pipeline(&[Some(&shared_layout), Some(&mask_layout), Some(&own_layout)], "own_fs", format, wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING, wgpu::ColorWrites::ALL, None, SAMPLES);
        let own_sampler = device.create_sampler(&own_sampling());
        let rects: Vec<[f32; 4]> = (0..playback.layers.len()).map(|i| playback.uv_rect(i).map(|v| v as f32)).collect();
        let mut owned = HashMap::new();
        let mouth = playback.continuous_mouth.as_ref().filter(|m| m.layer < rects.len()).map(|m| {
            let picture = MouthPicture::new(device, m.layer, m.width as u32, m.height as u32);
            let finer = texels_finer(&playback.layers[m.layer], (m.width as f64, m.height as f64), texels_per_unit);
            owned.insert((m.layer, MOUTH), picture.group(device, &own_layout, &device.create_sampler(&mouth_sampling()), rects[m.layer], finer));
            picture
        });
        let glint_pipeline = pipeline(&[Some(&shared_layout), Some(&mask_layout), Some(&own_layout)], "glint_fs", format, wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING, wgpu::ColorWrites::ALL, None, SAMPLES);
        let glint = crate::glint_pass::GlintPass::new(device, queue, glint_pipeline, &own_layout, &own_sampler, ATLAS_FORMAT);
        // Only where a modelled arm's upper arm is marked (`gl.EQUAL, ARM3D_STENCIL`); anywhere;
        // marking it. Her canvas's stencil is a stencil alone; her surface's as kept has depth too.
        let stencil = |compare: wgpu::CompareFunction, pass_op: wgpu::StencilOperation, write_mask: u32, samples: u32| {
            let face = wgpu::StencilFaceState { compare, fail_op: wgpu::StencilOperation::Keep, depth_fail_op: wgpu::StencilOperation::Keep, pass_op };
            Some(wgpu::DepthStencilState {
                format: if samples > 1 { CANVAS_STENCIL } else { DEPTH },
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::Always),
                stencil: wgpu::StencilState { front: face, back: face, read_mask: STENCIL, write_mask },
                bias: Default::default(),
            })
        };
        let marked = |samples| stencil(wgpu::CompareFunction::Equal, wgpu::StencilOperation::Keep, 0, samples);
        let marking = |samples| stencil(wgpu::CompareFunction::Always, wgpu::StencilOperation::Replace, STENCIL, samples);
        let over = wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING;
        let all = wgpu::ColorWrites::ALL;
        let with_own = [Some(&shared_layout), Some(&mask_layout), Some(&own_layout)];
        let front = pipeline(&[Some(&shared_layout), Some(&mask_layout)], "color_fs", format, over, all, marked(SAMPLES), SAMPLES);
        let front_own = pipeline(&with_own, "own_fs", format, over, all, marked(SAMPLES), SAMPLES);
        let free_own = pipeline(&with_own, "own_fs", format, over, all, stencil(wgpu::CompareFunction::Always, wgpu::StencilOperation::Keep, 0, SAMPLES), SAMPLES);
        let mark_own = pipeline(&with_own, "own_mark_fs", format, over, wgpu::ColorWrites::empty(), marking(SAMPLES), SAMPLES);
        let kept_front = pipeline(&[Some(&shared_layout), Some(&mask_layout)], "color_fs", format, over, all, marked(1), 1);
        let kept_mark_own = pipeline(&with_own, "own_mark_fs", format, over, wgpu::ColorWrites::empty(), marking(1), 1);
        let mark = pipeline(&[Some(&shared_layout), Some(&mask_layout)], "mark_fs", format, over, wgpu::ColorWrites::empty(), marking(SAMPLES), SAMPLES);
        let kept_mark = pipeline(&[Some(&shared_layout), Some(&mask_layout)], "mark_fs", format, over, wgpu::ColorWrites::empty(), marking(1), 1);
        // Left eye in red, right in green, each over itself only; her face's silhouette in blue; her
        // face's coverage, for brows shown through her hair, in alpha.
        let per_channel = wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::OneMinusSrc, operation: wgpu::BlendOperation::Add };
        let mask = pipeline(
            &[Some(&shared_layout)],
            "mask_fs",
            MASK_FORMAT,
            wgpu::BlendState { color: per_channel, alpha: per_channel },
            wgpu::ColorWrites::ALL,
            None,
            1,
        );

        let clip_masks = playback.drawing.as_ref().filter(|d| !d.clips.is_empty()).map(|d| {
            ClipMasks::new(d, playback.layers.len(), |own, blend| {
                // (A picture of its own is bound third; second, the eye mask, unread.)
                let layouts: &[Option<&wgpu::BindGroupLayout>] = if own { &with_own } else { &with_own[..1] };
                pipeline(layouts, if own { "own_clip_fs" } else { "clip_fs" }, MASK_FORMAT, blend, wgpu::ColorWrites::ALL, None, 1)
            })
        });

        let sticker = {
            let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("sticker"),
                bind_group_layouts: &[Some(&shared_layout)],
                ..Default::default()
            });
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("sticker"),
                layout: Some(&layout),
                vertex: wgpu::VertexState { module: &shader, entry_point: Some("sticker_vs"), compilation_options: drawn_with(SAMPLES).0, buffers: &[] },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: drawn_with(SAMPLES).1,
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("sticker_fs"),
                    compilation_options: drawn_with(SAMPLES).0,
                    targets: &[Some(wgpu::ColorTargetState { format, blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING), write_mask: wgpu::ColorWrites::ALL })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };

        let bust_fade = {
            let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("bust fade"),
                bind_group_layouts: &[Some(&shared_layout)],
                ..Default::default()
            });
            // What is drawn, colour and alpha alike (premultiplied), times how much of it shows there.
            let times = wgpu::BlendComponent { src_factor: wgpu::BlendFactor::Zero, dst_factor: wgpu::BlendFactor::SrcAlpha, operation: wgpu::BlendOperation::Add };
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("bust fade"),
                layout: Some(&layout),
                vertex: wgpu::VertexState { module: &shader, entry_point: Some("bust_fade_vs"), compilation_options: Default::default(), buffers: &[] },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("bust_fade_fs"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState { format, blend: Some(wgpu::BlendState { color: times, alpha: times }), write_mask: wgpu::ColorWrites::ALL })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };

        // Her canvas as resolved onto the target the right way up, blending off: every pixel written.
        let turn_back_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("rig turn back"), entries: &[texture_entry(0, false)] });
        let turn_back = {
            let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("rig turn back"),
                bind_group_layouts: &[Some(&turn_back_layout)],
                ..Default::default()
            });
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("rig turn back"),
                layout: Some(&layout),
                vertex: wgpu::VertexState { module: &shader, entry_point: Some("bust_fade_vs"), compilation_options: Default::default(), buffers: &[] },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("turn_back_fs"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };

        let positions = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("rig positions"),
            contents: bytemuck::cast_slice(&mesh.rest),
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        });
        let vertices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("rig vertices"),
            contents: bytemuck::cast_slice(&mesh.vertices),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let indices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("rig indices"),
            contents: bytemuck::cast_slice(&mesh.indices),
            usage: wgpu::BufferUsages::INDEX,
        });
        let mask_indices = (!mesh.mask_indices.is_empty()).then(|| {
            let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("rig eye whites"),
                contents: bytemuck::cast_slice(&mesh.mask_indices),
                usage: wgpu::BufferUsages::INDEX,
            });
            (buffer, mesh.mask_indices.len() as u32)
        });
        let canvas = [playback.pixel_canvas.width, playback.pixel_canvas.height];
        // Through her front collar her neck is drawn only in its opening.
        let mut spans = mesh.spans.clone();
        if let Some(clip) = &mesh.clip {
            spans[clip.layer] = clip.indices.clone();
        }
        let face_layer = playback.layers.iter().position(|l| l.role == "face");
        let face = face_layer.map(|i| spans[i].start);
        let head = |l: &crate::package::Layer| l.group.as_deref() == Some("head");
        let brows = playback.layers.iter().enumerate().filter(|(i, l)| l.role == "eyebrow" && !spans[*i].is_empty()).map(|(i, _)| i).collect();
        let front_hair = playback.layers.iter().map(|l| l.role == "front-hair" && head(l)).collect();
        let head_face: Vec<usize> = playback.layers.iter().enumerate().filter(|(i, l)| l.role == "face" && head(l) && !spans[*i].is_empty()).map(|(i, _)| i).collect();
        Ok(Renderer {
            lighting: crate::light::Lighting::default(),
            light_pass: None,
            light_atlas: None,
            format,
            shared_layout,
            atlas_sampler,
            finer_sampler,
            brows,
            front_hair,
            retained: playback.layers.iter().map(|l| l.name.starts_with("eyewhite")).collect(),
            ordinary: playback.layers.iter().map(crate::package::Layer::ordinary).collect(),
            head_face,
            face_layer,
            atlas: texture.clone(),
            mouth,
            own,
            own_layout,
            own_sampler,
            owned,
            cuts: cut_pictures(playback, atlas, &finer),
            glint,
            rects,
            front,
            front_own,
            free_own,
            mark_own,
            kept_front,
            kept_mark_own,
            mark,
            kept_mark,
            arm: ArmView::new(device, format),
            stencil: None,
            canvas_target: None,
            turn_back,
            turn_back_layout,
            glow: 0.0,
            color,
            mask,
            sticker,
            ink: ink(rig),
            crying: [Side::Left, Side::Right].map(|side| {
                playback.layers.iter().position(|l| l.fade.as_deref() == Some("eyeCry") && l.side() == Some(side)).map(|i| (i, playback.uv_rect(i).map(|v| v as f32)))
            }),
            frame,
            layers,
            tints,
            shared,
            mask_layout,
            mask_target: None,
            drawing: playback.drawing.clone(),
            clip_masks,
            positions,
            vertex_count: mesh.rest.len(),
            vertices,
            indices,
            clipped: mesh.clip.is_some(),
            spans,
            face,
            crown: playback.crown.map(|c| {
                let r = playback.uv_rect(c.back).map(|v| v as f32);
                (c.face, c.back, [c.band.start as f32, c.band.end as f32, r[1], r[3]])
            }),
            mask_indices,
            canvas,
            texels_per_unit,
            finer,
            bust: playback.anchors.ground_y.is_none(),
            fade_asked: false,
            bust_fade,
            neck: {
                let mut neck = [0f32; 44];
                neck[8] = -1.0;
                if let Some(n) = playback.neck.as_ref().filter(|n| n.neck < LAYER_SLOTS) {
                    let c = &n.contour;
                    neck[..4].copy_from_slice(&[n.fade_start as f32, n.fade_end as f32, c.left as f32, c.right as f32]);
                    neck[4..8].copy_from_slice(&playback.uv_rect(n.neck).map(|v| v as f32));
                    neck[8] = n.neck as f32;
                    neck[12..].copy_from_slice(&c.bands);
                }
                neck
            },
        })
    }

    /// The atlas on the GPU's size.
    #[cfg(test)]
    pub(crate) fn atlas_size(&self) -> (u32, u32, u32) {
        (self.atlas.width(), self.atlas.height(), self.atlas.mip_level_count())
    }

    /// Draws `pose` with every vertex at `positions` (as many as the mesh has) into `target`
    /// (`size` pixels), cleared to transparent first.
    /// Her painted mouth into its picture of its own, and its levels made again (`ContinuousMouthTexture.show`).
    fn paint_mouth(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, mouth: &MouthTexture) {
        let Some(picture) = &mut self.mouth else { return };
        picture.paint(device, queue, mouth);
    }

    /// Lifts her for glasses that add light to the room, where black is clear and her darks
    /// faint (`glowed`): `amount` from 0, as she is drawn, to 1.
    pub fn glow(&mut self, amount: f32) {
        self.glow = amount.clamp(0.0, 1.0);
        self.arm.glow = self.glow;
    }

    /// Whether a bust ends in a soft fade over its lowest eighth or so (`BUST_FADE`) instead of a
    /// cut: off until asked, as a host that fades her in its own view would fade her twice. A
    /// standing figure (one with ground) never fades.
    pub fn set_bust_fade(&mut self, on: bool) {
        self.fade_asked = on;
    }

    /// Asks for her light (a `FigureLight` as JSON, `docs/light.md`; `null` for none), eased toward
    /// from the light now as [`Renderer::advance_light`] is called; `immediate` takes it at once.
    pub fn set_light(&mut self, light: &serde_json::Value, immediate: bool) {
        self.lighting.set(light, immediate);
    }

    /// Her light taken over from `last`, the renderer of the package this one's takes the place of (`FigurePlayer::swap`):
    /// what was asked of it and how far it had eased there, so it goes on as it was, as the TypeScript player's does
    /// across a swap. The light atlas is each package's own and is not taken.
    pub fn take_light(&mut self, last: &Renderer) {
        self.lighting = last.lighting.clone();
    }

    /// Moves her light on by `seconds` toward what was asked: with the stage's ticks, not with each drawing.
    pub fn advance_light(&mut self, seconds: f64) {
        self.lighting.advance(seconds);
    }

    /// Her light drawn now, as eased toward what was asked.
    pub fn light(&self) -> &crate::light::Light {
        self.lighting.now()
    }

    /// Her light (as it is now) over `frame`, premultiplied RGBA of `size` drawn by another player,
    /// onto `target`, without her surface: the light pass alone, for setting beside that player's.
    #[doc(hidden)]
    pub fn light_over(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, target: &wgpu::TextureView, size: (u32, u32), frame: &[u8], time: f64) {
        if frame.len() != (size.0 * size.1 * 4) as usize {
            return;
        }
        let light = *self.lighting.now();
        let bgra = matches!(self.format, wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb);
        let frame: std::borrow::Cow<[u8]> = if bgra { frame.chunks(4).flat_map(|p| [p[2], p[1], p[0], p[3]]).collect::<Vec<u8>>().into() } else { frame.into() };
        let lp = self.light_pass.get_or_insert_with(|| crate::light_pass::LightPass::new(device, queue, self.format));
        lp.copy_at(device, size);
        lp.write_copy(queue, &frame);
        let mut encoder = device.create_command_encoder(&Default::default());
        lp.paint(device, queue, &mut encoder, target, &light, time, false);
        queue.submit([encoder.finish()]);
    }

    /// Takes her package's light atlas (`docs/light.md` §7): straight RGBA laid out as the package's
    /// atlas, `(width, height, pixels)` (as [`crate::light::atlas_of`] makes it); `None` lets it go.
    /// Without one her light has no surface. What this player adds below the package's atlas (pieces
    /// cut from their layers, her painted mouth) has none, as a piece with a picture of its own has none.
    pub fn set_light_atlas(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, atlas: Option<(u32, u32, &[u8])>) {
        self.light_atlas = None;
        if let Some(lp) = &mut self.light_pass {
            lp.drop_surface();
        }
        let Some((given_width, given_height, pixels)) = atlas else { return };
        let (width, height) = (self.atlas.width(), self.atlas.height());
        if given_width != width || given_height > height || pixels.len() != (given_width * given_height * 4) as usize {
            return;
        }
        let mut rgba = pixels.to_vec();
        rgba.resize((width * height * 4) as usize, 0);
        crate::package::premultiply(&mut rgba);
        let atlas = crate::package::Atlas::with_mips(width, height, rgba);
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("rig light atlas"),
            size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
            mip_level_count: atlas.level_count(),
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: ATLAS_FORMAT,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        queue.write_texture(
            texture.as_image_copy(),
            &atlas.levels[0],
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(width * 4), rows_per_image: Some(height) },
            wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        );
        crate::levels::make(device, queue, &texture, ATLAS_FORMAT);
        let frame = device.create_buffer(&wgpu::BufferDescriptor { label: Some("rig light frame"), size: FRAME_BYTES, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        // No tint: its texels are not colours. (Each layer is read at the level its colours are.)
        let white = layer_tints([[1.0; 4]; LAYER_SLOTS].into_iter(), &self.finer);
        let white = device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("rig light tints"), contents: bytemuck::cast_slice(&white), usage: wgpu::BufferUsages::UNIFORM });
        let view = texture.create_view(&Default::default());
        let shared = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("rig light shared"),
            layout: &self.shared_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: frame.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: self.layers.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&view) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(&self.atlas_sampler) },
                wgpu::BindGroupEntry { binding: 4, resource: white.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::Sampler(&self.finer_sampler) },
            ],
        });
        self.light_atlas = Some(LightAtlas { frame, shared });
    }

    pub fn draw(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, target: &wgpu::TextureView, size: (u32, u32), pose: &Pose, positions: &[[f32; 2]]) {
        if size.0 == 0 || size.1 == 0 {
            return;
        }
        // With a light, she is drawn into a copy of the target's size and lit from it onto the target
        // (`FigureLighting.paint`); with a key light and a light atlas, drawn once more from that, before
        // her colours, as her surface. With none, nothing of it is made or kept.
        let light = *self.lighting.now();
        let out = target.clone();
        let copy = if light.is_off() {
            self.light_pass = None;
            None
        } else {
            let lp = self.light_pass.get_or_insert_with(|| crate::light_pass::LightPass::new(device, queue, self.format));
            Some(lp.copy_at(device, size))
        };
        let target = copy.as_ref().unwrap_or(target);
        let surface = match (&mut self.light_pass, &self.light_atlas) {
            (Some(lp), Some(_)) if light.key_strength > 0.0 || light.key_shadow > 0.0 => Some(lp.surface_at(device, size)),
            (Some(lp), _) => {
                lp.drop_surface();
                None
            }
            _ => None,
        };
        if positions.len() == self.vertex_count {
            queue.write_buffer(&self.positions, 0, bytemuck::cast_slice(positions));
        }
        if let Some(mouth) = &pose.mouth
            && self.mouth.as_ref().is_some_and(|m| m.revision != Some(mouth.revision))
        {
            self.paint_mouth(device, queue, mouth);
        }
        // Where she is drawn in the target; every pass shares it, since the mask is read by pixel.
        let viewport = fit(size, self.canvas);
        let (w, h) = (viewport.2, viewport.3);

        let mut frame = [0f32; FRAME_NUMBERS];
        frame[..2].copy_from_slice(&self.canvas);
        // A bust fades out at its lower edge instead of ending in a cut, over all of her once she
        // is drawn (`bustFade.ts`).
        let fading = self.bust && self.fade_asked;
        if fading {
            frame[2] = viewport.1 + h;
            frame[3] = h * BUST_FADE;
        }
        frame[4..8].copy_from_slice(&pose.bend);
        frame[8..12].copy_from_slice(&pose.lift);
        frame[40..44].copy_from_slice(&pose.pitch);
        frame[44..88].copy_from_slice(&self.neck);
        if let Some(sticker) = &pose.sticker {
            frame[12..16].copy_from_slice(&[sticker.at[0], sticker.at[1], sticker.size, sticker.amount]);
            frame[16..19].copy_from_slice(&self.ink);
            frame[19] = sticker.phase;
        }
        frame[20..22].copy_from_slice(&pose.cry);
        for (k, crying) in self.crying.iter().enumerate() {
            frame[22 + k] = crying.map_or(-1.0, |(i, _)| i as f32);
            frame[24 + 4 * k..28 + 4 * k].copy_from_slice(&crying.map_or([0.0, 0.0, 1.0, 1.0], |(_, r)| r));
        }
        let count = pose.layers.len().min(LAYER_SLOTS);
        let mut states = pose.layers[..count].to_vec();
        // A layer cut to others is drawn as an iris is, by the channel its mask is in.
        if let Some(clips) = &mut self.clip_masks {
            clips.show(&states);
            for (i, state) in states.iter_mut().enumerate() {
                if let Some(side) = clips.side(i) {
                    state[1] = side;
                }
            }
        }
        // What is seen from behind her face is drawn just before it only where her face is, whose soft edge then hides
        // it; and in its own place, over the hair it hangs over, only past her face: each pixel of it once, whole
        // (`drawBehindFace`). Which it is, its states' `z` says to rig.wgsl.
        let hiding = hiding_face(self.face_layer, &self.spans, &states);
        let mut behind: Vec<(usize, [f32; 4])> = Vec::new();
        for (i, _) in behind_face(pose, &states).filter(|_| hiding.is_some()).collect::<Vec<_>>() {
            behind.push((i, [states[i][0], states[i][1], ON_FACE, 0.0]));
            states[i][2] = PAST_FACE;
        }
        let drawn = drawn(&states, &self.retained, self.spans.len());
        // Her face draws its silhouette into the mask, and the back hair is drawn over it, each
        // as opaque as it is in its place now.
        // None over a face not drawn, nor a scalp too faint to draw (`drawLayer`'s `crownOccluders`).
        let crown = crowned(self.crown, count, &drawn, &pose.layers);
        if let Some((face, back, band)) = crown {
            frame[32..36].copy_from_slice(&band);
            frame[36] = states[face][0];
            frame[37] = states[back][0];
        }
        frame[38] = self.glow;
        // How the atlas is read, by how large an atlas pixel is drawn (`updateAtlasSampling`).
        let m = w as f64 / (self.canvas[0] as f64 * self.texels_per_unit);
        let sampling = plan_atlas_sampling(m);
        frame[88] = sampling.0;
        frame[89] = sampling.1;
        frame[91] = hiding.map_or(0.0, |(_, opacity)| opacity);
        frame[90] = if self.finer.contains(&true) { atlas_finer_level(m) } else { 0.0 };
        // Her brows drawn again after the last front hair drawn, as they show through it
        // (`lastFrontHairShowingBrows`): only with hair to show through and a face to keep to.
        let sequence: Vec<usize> = pose.order.clone().unwrap_or_else(|| (0..self.spans.len()).collect());
        // What her package's switches have moved is drawn in its other place, and part way in both, each at a share
        // (`held`: which of `shares`, from 1; 0, whole).
        let switched = pose.switched.iter().any(|share| *share > 0.0);
        let mut shares: Vec<f32> = Vec::new();
        let mut hold = |stack: Vec<(usize, f64)>| -> Vec<(usize, u32)> {
            let mut held = |share: f64| {
                if share >= 1.0 {
                    return 0;
                }
                let share = share as f32;
                let at = shares.iter().position(|s| *s == share).unwrap_or_else(|| {
                    shares.push(share);
                    shares.len() - 1
                });
                at as u32 + 1
            };
            stack.into_iter().map(|(i, share)| (i, held(share))).collect()
        };
        let made = |i: usize| self.spans.get(i).is_some_and(|span| !span.is_empty());
        let stack = hold(crate::draw_switches::switched_stack(&sequence, self.drawing.as_deref(), &pose.switched, made, None));
        let brows_after = (pose.brows_over_hair > 0.0 && !self.brows.is_empty() && !self.head_face.is_empty())
            .then(|| stack.iter().rposition(|&(i, _)| self.front_hair.get(i).copied().unwrap_or(false)))
            .flatten();
        // A brow fainter than this over the hair is not drawn there (`drawLayer` with a share).
        let brows_over: Vec<usize> = self.brows.iter().copied().filter(|&b| states.get(b).is_some_and(|s| s[0] * pose.brows_over_hair >= 0.004)).collect();
        frame[39] = if brows_after.is_some() { pose.brows_over_hair } else { 0.0 };
        queue.write_buffer(&self.frame, 0, bytemuck::cast_slice(&frame));
        for buffer in [Some(&self.frame), self.light_atlas.as_ref().map(|la| &la.frame)].into_iter().flatten().filter(|_| !shares.is_empty()) {
            queue.write_buffer(buffer, (FRAME_NUMBERS * 4) as u64, bytemuck::cast_slice(&shares[..shares.len().min(SHARES)]));
        }
        if let (Some(la), Some(_)) = (&self.light_atlas, &surface) {
            // Her surface is not lifted for glasses: its texels are not colours.
            let mut flat = frame;
            flat[38] = 0.0;
            queue.write_buffer(&la.frame, 0, bytemuck::cast_slice(&flat));
        }
        queue.write_buffer(&self.layers, 0, bytemuck::cast_slice(&states));
        for (i, state) in &behind {
            queue.write_buffer(&self.layers, ((LAYER_SLOTS + i) * 16) as u64, bytemuck::cast_slice(&[*state]));
        }
        queue.write_buffer(&self.tints, 0, bytemuck::cast_slice(&layer_tints(pose.tints.iter().copied(), &self.finer)));

        if self.mask_target.as_ref().is_none_or(|m| m.size != size) {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("rig eye mask"),
                size: wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: MASK_FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });
            let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("rig eye mask"),
                layout: &self.mask_layout,
                entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) }],
            });
            self.mask_target = Some(MaskTarget { size, view, group });
        }
        if let Some(clips) = &mut self.clip_masks {
            clips.make(device, &self.mask_layout, MASK_FORMAT, size);
        }
        if self.canvas_target.as_ref().is_none_or(|c| c.size != size) {
            let make = |label: &str, format: wgpu::TextureFormat, samples: u32, usage: wgpu::TextureUsages| {
                device
                    .create_texture(&wgpu::TextureDescriptor {
                        label: Some(label),
                        size: wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
                        mip_level_count: 1,
                        sample_count: samples,
                        dimension: wgpu::TextureDimension::D2,
                        format,
                        usage,
                        view_formats: &[],
                    })
                    .create_view(&Default::default())
            };
            let resolved = make("rig canvas resolved", self.format, 1, wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING);
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("rig turn back"),
                layout: &self.turn_back_layout,
                entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&resolved) }],
            });
            self.canvas_target = Some(CanvasTarget {
                size,
                color: make("rig canvas", self.format, SAMPLES, wgpu::TextureUsages::RENDER_ATTACHMENT),
                stencil: make("rig canvas stencil", CANVAS_STENCIL, SAMPLES, wgpu::TextureUsages::RENDER_ATTACHMENT),
                resolved,
                group,
            });
        }
        // The gesture layers a modelled arm leaves her body bare in, each drawn just after its host
        // with a picture of its own, not in its own place (`followers`, `ownTexture`).
        let mut followers: HashMap<usize, Vec<(usize, u64)>> = HashMap::new();
        let mut follows = HashSet::new();
        for f in &pose.follow {
            for (layer, tex) in &f.layers {
                if *layer >= self.rects.len() || f.host >= self.spans.len() {
                    continue;
                }
                self.own_group(device, queue, *layer, tex, [0.0, 0.0, 1.0, 1.0]);
                followers.entry(f.host).or_default().push((*layer, tex.id));
                follows.insert(*layer);
            }
        }
        // What a modelled arm wears is drawn over it, not in its own place (`carried`).
        follows.extend(pose.arms.iter().flat_map(|arm| arm.carried.iter().flatten().copied()));
        // The layers drawn with a picture of their own (`ownTexture`): a piece cut out of a layer it shared
        // (`createCutTexture`), and a layer a cloth is lifted off, drawn in its place without it.
        let mut pictured: HashMap<usize, u64> = HashMap::new();
        let count = self.rects.len();
        let cuts = std::mem::take(&mut self.cuts);
        let worn = pose.worn.iter().map(|(layer, tex)| (*layer, tex, [0.0, 0.0, 1.0, 1.0]));
        for (layer, tex, uv) in cuts.iter().map(|(layer, tex, uv)| (*layer, tex, *uv)).chain(worn).filter(|(l, ..)| *l < count) {
            self.own_group(device, queue, layer, tex, uv);
            pictured.insert(layer, tex.id);
        }
        self.cuts = cuts;
        // Her painted mouth, from its own picture (`createContinuousMouth`).
        if let Some(m) = &self.mouth {
            pictured.insert(m.layer, MOUTH);
        }
        // The cloths themselves, with their own pictures and vertices.
        let mut cloths: Vec<Vec<Cloth>> = Vec::new();
        for draw in &pose.arms {
            let mut these = Vec::new();
            for c in draw.cloths.iter().filter(|c| c.host < count) {
                self.own_group(device, queue, c.host, &c.piece, c.piece_uv);
                let vertices: Vec<Vertex> = c.uv.iter().map(|uv| Vertex { uv: *uv, layer: c.host as u32 }).collect();
                let buffer = |label: &str, contents: &[u8], usage: wgpu::BufferUsages| device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some(label), contents, usage });
                let indices = |idx: &[u32]| (!idx.is_empty()).then(|| (buffer("rig cloth indices", bytemuck::cast_slice(idx), wgpu::BufferUsages::INDEX), idx.len() as u32));
                these.push(Cloth {
                    group: (c.host, c.piece.id),
                    positions: buffer("rig cloth", bytemuck::cast_slice(&c.xy), wgpu::BufferUsages::VERTEX),
                    vertices: buffer("rig cloth", bytemuck::cast_slice(&vertices), wgpu::BufferUsages::VERTEX),
                    under: indices(&c.under),
                    front: indices(&c.front),
                    over: c.over.clone(),
                });
            }
            cloths.push(these);
        }
        let mask = &Masks { eye: &self.mask_target.as_ref().unwrap().group, clips: self.clip_masks.as_ref().filter(|clips| clips.any()) };
        let mask_view = &self.mask_target.as_ref().unwrap().view;
        // (The stack has every share there is: what is drawn again over an arm finds its own among them.)
        let share_of = |held: u32| if held == 0 { 1.0 } else { shares[held as usize - 1] };
        let made = |i: usize| self.spans.get(i).is_some_and(|span| !span.is_empty());
        let again = |layers: &[usize]| -> Vec<(usize, u32)> {
            crate::draw_switches::switched_stack(&sequence, self.drawing.as_deref(), &pose.switched, made, Some(layers))
                .into_iter()
                // (Only an ordinary picture is drawn again, whoever asks for it: `redrawAnime25DLayers`.)
                .filter(|&(i, _)| self.ordinary[i])
                .map(|(i, share)| (i, if share >= 1.0 { 0 } else { shares.iter().position(|s| *s == share as f32).map_or(0, |at| at as u32 + 1) }))
                .collect()
        };
        // Whether a layer is drawn at all where it is held at a share (`drawLayer`).
        let drawn_at = |i: usize, held: u32| drawn[i] && (held == 0 || self.retained[i] || states.get(i).is_some_and(|s| s[0] * share_of(held) >= 0.004));
        // Her jewellery's glints, each after its piece unless something else follows it there, and
        // not once faded below what shows (`drawLayer`'s 0.004).
        let mut glints: HashMap<usize, Vec<usize>> = HashMap::new();
        let shown_glints: Vec<_> = pose.glints.iter().filter(|g| !followers.contains_key(&g.layer) && states.get(g.layer).is_some_and(|s| g.strength * s[0] >= 0.004)).cloned().collect();
        for (layer, slot) in self.glint.write(queue, &shown_glints, &self.rects) {
            glints.entry(layer).or_default().push(slot);
        }

        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("rig") });
        let canvas = self.canvas_target.as_ref().unwrap();
        // Her canvas upside down: where she lies in it, rows up from the bottom.
        let upside_down = (viewport.0, size.1 as f32 - viewport.1 - viewport.3, viewport.2, viewport.3);
        // A pass over her canvas: four samples a pixel, resolved as it ends (what the last one leaves
        // is her frame), its stencil cleared (`markUpperArm` clears it each time).
        let begin_canvas = |encoder: &mut wgpu::CommandEncoder, label: &'static str, clear: bool, stencil: bool| {
            let load = if clear { wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT) } else { wgpu::LoadOp::Load };
            let mut pass = encoder
                .begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some(label),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &canvas.color, depth_slice: None, resolve_target: Some(&canvas.resolved), ops: wgpu::Operations { load, store: wgpu::StoreOp::Store } })],
                    depth_stencil_attachment: stencil.then_some(wgpu::RenderPassDepthStencilAttachment {
                        view: &canvas.stencil,
                        depth_ops: None,
                        stencil_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(0), store: wgpu::StoreOp::Discard }),
                    }),
                    ..Default::default()
                })
                .forget_lifetime();
            pass.set_viewport(upside_down.0, upside_down.1, upside_down.2, upside_down.3, 0.0, 1.0);
            pass
        };
        // Her canvas as resolved, the right way up onto `view`, every pixel of it.
        let turn_back = |encoder: &mut wgpu::CommandEncoder, view: &wgpu::TextureView| {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("rig turn back"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment { view, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store } })],
                ..Default::default()
            });
            pass.set_pipeline(&self.turn_back);
            pass.set_bind_group(0, &canvas.group, &[]);
            pass.draw(0..3, 0..1);
        };
        // Her surface first, from her light atlas (nothing with a picture of its own, which it lacks), drawn
        // into her canvas and kept (`captureSurface`); then her colours, drawn there anew.
        let mut runs: Vec<(&wgpu::BindGroup, Option<&wgpu::TextureView>)> = Vec::new();
        if let (Some(la), Some(view)) = (&self.light_atlas, &surface) {
            runs.push((&la.shared, Some(view)));
        }
        runs.push((&self.shared, None));
        for (shared, kept) in runs {
        let on_surface = kept.is_some();
        for masking in [true, false] {
            let mut pass = if masking {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("rig eye mask"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: mask_view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
                    })],
                    ..Default::default()
                });
                pass.set_viewport(viewport.0, viewport.1, viewport.2, viewport.3, 0.0, 1.0);
                pass.forget_lifetime()
            } else {
                if let Some(clips) = mask.clips {
                    let picture = |i: usize| pictured.get(&i).copied().or_else(|| followers.values().flatten().find(|(layer, _)| *layer == i).map(|(_, id)| *id));
                    let hidden: Vec<usize> = behind.iter().map(|(i, _)| *i).collect();
                    self.paint_clips(&mut encoder, clips, shared, viewport, &sequence, picture, crown.map(|(face, back, _)| (face, back)), hiding.map(|(face, _)| (face, &hidden[..])));
                }
                begin_canvas(&mut encoder, "rig", true, false)
            };
            pass.set_bind_group(0, shared, &[]);
            pass.set_vertex_buffer(0, self.positions.slice(..));
            pass.set_vertex_buffer(1, self.vertices.slice(..));
            if masking {
                pass.set_pipeline(&self.mask);
                // Her face's coverage first, into the mask's alpha, for brows shown through her hair;
                // the eye whites and her face's silhouette are added over it in their own channels.
                if brows_after.is_some() {
                    pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
                    for &face in &self.head_face {
                        pass.draw_indexed(self.spans[face].clone(), 0, instance(BROW, 0));
                    }
                }
                // And for what is seen from behind it.
                if let Some((face, _)) = hiding.filter(|(face, _)| !behind.is_empty() && (brows_after.is_none() || !self.head_face.contains(face))) {
                    pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(self.spans[face].clone(), 0, instance(BROW, 0));
                }
                if let Some((indices, count)) = &self.mask_indices {
                    pass.set_index_buffer(indices.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(0..*count, 0, 0..1);
                }
                if let Some((face, _, _)) = crown {
                    pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(self.spans[face].clone(), 0, instance(CROWN, 0));
                }
            } else {
                pass.set_pipeline(&self.color);
                pass.set_bind_group(1, mask.eye, &[]);
                pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
                // In layer order, as blending follows primitive order; what is seen from behind the face is
                // drawn just before it where they share, so the face covers it (`drawBehindFace`); her
                // scalp just after it, so all over the face covers that.
                let face = self.face.filter(|_| !behind.is_empty() || crown.is_some());
                let behind_drawn = std::cell::Cell::new(false);
                let around_face = |pass: &mut wgpu::RenderPass, at: usize, i: usize, held: u32| {
                    if follows.contains(&i) {
                        return;
                    }
                    let at_face = face.is_some_and(|f| self.spans[i].start == f);
                    if at_face && !behind_drawn.replace(true) {
                        for (b, state) in behind.iter().filter(|(b, _)| !(on_surface && pictured.contains_key(b))) {
                            for &(_, held) in stack.iter().filter(|(i, held)| i == b && state[0] * share_of(*held) >= 0.004) {
                                let clipped = mask.clip(pass, *b);
                                // One with a picture of its own, as in its own place (`drawBehindFace`).
                                if let Some(id) = pictured.get(b) {
                                    pass.set_pipeline(&self.own);
                                    pass.set_bind_group(2, &self.owned[&(*b, *id)], &[]);
                                    pass.draw_indexed(self.spans[*b].clone(), 0, instance(BEHIND, held));
                                    pass.set_pipeline(&self.color);
                                } else {
                                    pass.draw_indexed(self.spans[*b].clone(), 0, instance(BEHIND, held));
                                }
                                mask.whole(pass, clipped);
                            }
                        }
                    }
                    let shown = drawn_at(i, held);
                    let clipped = shown && mask.clip(pass, i);
                    if !shown {
                        // Too faint to draw at all (`drawLayer`).
                    } else if on_surface && pictured.contains_key(&i) {
                        // Nothing of it on her surface: its own picture has none.
                    } else if let Some(id) = pictured.get(&i) {
                        pass.set_pipeline(&self.own);
                        pass.set_bind_group(2, &self.owned[&(i, *id)], &[]);
                        pass.draw_indexed(self.spans[i].clone(), 0, instance(OWN, held));
                        pass.set_pipeline(&self.color);
                    } else {
                        pass.draw_indexed(self.spans[i].clone(), 0, instance(OWN, held));
                    }
                    mask.whole(pass, clipped);
                    if let Some((_, back, _)) = crown.filter(|_| at_face && shown) {
                        // (Her hair cut to its own mask, not her face's.)
                        let clipped = mask.clip(pass, back);
                        pass.draw_indexed(self.spans[back].clone(), 0, instance(CROWN, 0));
                        mask.whole(pass, clipped);
                    }
                    if let Some(after) = followers.get(&i).filter(|_| !on_surface) {
                        pass.set_pipeline(&self.own);
                        for (layer, id) in after.iter().filter(|(layer, _)| *layer >= drawn.len() || drawn_at(*layer, held)) {
                            let clipped = mask.clip(pass, *layer);
                            pass.set_bind_group(2, &self.owned[&(*layer, *id)], &[]);
                            pass.draw_indexed(self.spans[*layer].clone(), 0, instance(OWN, held));
                            mask.whole(pass, clipped);
                        }
                        pass.set_pipeline(&self.color);
                    }
                    if let Some(slots) = glints.get(&i).filter(|_| !on_surface) {
                        let clipped = mask.clip(pass, i);
                        for &slot in slots.iter().filter(|&&slot| held == 0 || shown_glints[slot].strength * states[i][0] * share_of(held) >= 0.004) {
                            self.glint.draw(pass, slot, instance(OWN, held));
                        }
                        mask.whole(pass, clipped);
                        pass.set_pipeline(&self.color);
                        pass.set_vertex_buffer(0, self.positions.slice(..));
                        pass.set_vertex_buffer(1, self.vertices.slice(..));
                        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
                    }
                    if brows_after == Some(at) {
                        for &brow in &brows_over {
                            for &(_, held) in stack.iter().filter(|(i, held)| *i == brow && (*held == 0 || states[brow][0] * pose.brows_over_hair * share_of(*held) >= 0.004)) {
                                pass.draw_indexed(self.spans[brow].clone(), 0, instance(BROW, held));
                            }
                        }
                    }
                };
                // Layer by layer where they are not as stacked (standing, her freer leg's come over the other's), where
                // something is drawn between them, or one of them otherwise than the rest; her neck through her collar's
                // opening in its own place, not where its triangles sit at the end of the buffer, and not its grid as well.
                let layered = pose.order.is_some() || switched || face.is_some() || self.clipped || !follows.is_empty() || !pictured.is_empty() || brows_after.is_some() || !glints.is_empty() || mask.clips.is_some();
                if layered {
                    stack.iter().enumerate().for_each(|(at, &(i, held))| around_face(&mut pass, at, i, held));
                } else {
                    // All of her at once, but what is too faint to draw: a call a run of layers drawn.
                    drawn_runs(&self.spans, &drawn).into_iter().for_each(|run| pass.draw_indexed(run, 0, 0..1));
                }
                if pose.sticker.is_some() && pose.arms.is_empty() && !on_surface {
                    pass.set_pipeline(&self.sticker);
                    pass.draw(0..6, 0..1);
                }
            }
        }
        if let Some(view) = kept {
            turn_back(&mut encoder, view);
        }
        }
        // The modelled gesture arms over her (`drawModelled`), each rendered into its own target and
        // laid on her canvas; then what she draws over its upper arm drawn again there (hair over the
        // shoulder). Onto her surface as kept, one sample the right way up, as the web's onto its
        // framebuffer.
        if !pose.arms.is_empty() {
            let on_surface = surface.as_ref().zip(self.light_atlas.as_ref());
            if on_surface.is_some() && self.stencil.as_ref().is_none_or(|(s, _)| *s != size) {
                let texture = device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("rig arm stencil"),
                    size: wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: DEPTH,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                    view_formats: &[],
                });
                self.stencil = Some((size, texture.create_view(&Default::default())));
            }
            let arm_size = (w.round() as u32, h.round() as u32);
            let mut base = 0;
            for (draw, cloths) in pose.arms.iter().zip(&cloths) {
                // (Where her canvas starts in her frame, the right way up and upside down: the same while `fit`
                // centres her, but kept apart as the web's composite reads `gl_FragCoord`.)
                let Some(arm) = self.arm.render(device, queue, &mut encoder, draw, arm_size, [viewport.0, viewport.1], [upside_down.0, upside_down.1], &mut base, on_surface.is_some()) else { continue };
                // A pass over her surface as kept, its stencil cleared (`markUpperArm` clears it each time).
                let begin_on = |encoder: &mut wgpu::CommandEncoder, target: &wgpu::TextureView| {
                    let stencil = &self.stencil.as_ref().unwrap().1;
                    let mut pass = encoder
                        .begin_render_pass(&wgpu::RenderPassDescriptor {
                            label: Some("rig arm on her surface"),
                            color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: target, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store } })],
                            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                                view: stencil,
                                depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Discard }),
                                stencil_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(0), store: wgpu::StoreOp::Discard }),
                            }),
                            ..Default::default()
                        })
                        .forget_lifetime();
                    pass.set_viewport(viewport.0, viewport.1, viewport.2, viewport.3, 0.0, 1.0);
                    pass
                };
                let begin = |encoder: &mut wgpu::CommandEncoder| begin_canvas(encoder, "rig arm", false, true);
                let mut pass = begin(&mut encoder);
                self.arm.composite(device, &mut pass, &arm);
                drop(pass);
                // What it wears, laid on it (`onto`): on the upper arm, but for where the forearm is folded up in front of
                // that (`within`); then what she draws in front of that.
                let folded = arm.marks.is_some() && crate::arm3d::carry::folded(&draw.frame.pose);
                for (upper, layers) in [true, false].into_iter().zip(draw.carried.iter()).filter(|(_, layers)| !layers.is_empty()) {
                    let reference = if upper && folded { STENCIL } else { 0 };
                    let mut pass = begin(&mut encoder);
                    if reference == STENCIL {
                        self.mark(&mut pass, &self.shared, mask, &again(layers), &pictured, drawn_at);
                        self.arm.mark(device, &mut pass, &arm, false, ArmInto::Canvas);
                    }
                    self.redraw(&mut pass, &self.shared, mask, &again(layers), reference, &pictured, drawn_at);
                }
                if arm.marks.is_some() && !draw.front.is_empty() {
                    let mut pass = begin(&mut encoder);
                    self.arm.mark(device, &mut pass, &arm, true, ArmInto::Canvas);
                    self.redraw(&mut pass, &self.shared, mask, &again(&draw.front), STENCIL, &pictured, drawn_at);
                }
                // On her surface too, flat and in front of all the rest (what lies behind a raised hand
                // is not the hand's surface); then what she draws in front of its upper arm, from her
                // light atlas. Its cloth has no surface of its own: the arm's, where it lies over it.
                if let Some((view, la)) = on_surface {
                    let mut pass = begin_on(&mut encoder, view);
                    self.arm.lay_on_surface(device, &mut pass, &arm);
                    drop(pass);
                    for (upper, layers) in [true, false].into_iter().zip(draw.carried.iter()).filter(|(_, layers)| !layers.is_empty()) {
                        let reference = if upper && folded { STENCIL } else { 0 };
                        let mut pass = begin_on(&mut encoder, view);
                        if reference == STENCIL {
                            self.mark(&mut pass, &la.shared, mask, &again(layers), &pictured, drawn_at);
                            self.arm.mark(device, &mut pass, &arm, false, ArmInto::Frame);
                        }
                        self.redraw(&mut pass, &la.shared, mask, &again(layers), reference, &pictured, drawn_at);
                    }
                    if arm.marks.is_some() && !draw.front.is_empty() {
                        let mut pass = begin_on(&mut encoder, view);
                        self.arm.mark(device, &mut pass, &arm, true, ArmInto::Frame);
                        self.redraw(&mut pass, &la.shared, mask, &again(&draw.front), STENCIL, &pictured, drawn_at);
                    }
                }
                // The arm's cloth over it: what of it lies under the forearm, but for the forearm and
                // hand come in front, then what lies over them; and over the cloth, where it is, what
                // she draws over its layer.
                if arm.marks.is_none() {
                    continue;
                }
                for c in cloths {
                    if let Some(under) = &c.under {
                        let mut pass = begin(&mut encoder);
                        self.cloth(&mut pass, mask, c, under, &self.mark_own, STENCIL);
                        self.arm.mark(device, &mut pass, &arm, false, ArmInto::Canvas);
                        self.cloth(&mut pass, mask, c, under, &self.front_own, STENCIL);
                    }
                    if let Some(front) = &c.front {
                        let mut pass = begin(&mut encoder);
                        self.cloth(&mut pass, mask, c, front, &self.free_own, 0);
                    }
                    if !c.over.is_empty() {
                        let mut pass = begin(&mut encoder);
                        if let Some(under) = &c.under {
                            self.cloth(&mut pass, mask, c, under, &self.mark_own, STENCIL);
                        }
                        self.arm.mark(device, &mut pass, &arm, false, ArmInto::Canvas);
                        if let Some(front) = &c.front {
                            self.cloth(&mut pass, mask, c, front, &self.mark_own, STENCIL);
                        }
                        self.redraw(&mut pass, &self.shared, mask, &again(&c.over), STENCIL, &pictured, drawn_at);
                        drop(pass);
                        if let Some((view, la)) = on_surface {
                            let mut pass = begin_on(&mut encoder, view);
                            if let Some(under) = &c.under {
                                self.cloth(&mut pass, mask, c, under, &self.kept_mark_own, STENCIL);
                            }
                            self.arm.mark(device, &mut pass, &arm, false, ArmInto::Frame);
                            if let Some(front) = &c.front {
                                self.cloth(&mut pass, mask, c, front, &self.kept_mark_own, STENCIL);
                            }
                            self.redraw(&mut pass, &la.shared, mask, &again(&c.over), STENCIL, &pictured, drawn_at);
                        }
                    }
                }
            }
            // The thinking sticker stays over all of her.
            if pose.sticker.is_some() {
                let mut pass = begin_canvas(&mut encoder, "rig sticker", false, false);
                pass.set_bind_group(0, &self.shared, &[]);
                pass.set_pipeline(&self.sticker);
                pass.draw(0..6, 0..1);
            }
        }
        // All of her drawn: her canvas the right way up onto the target (or the copy her light is drawn from).
        turn_back(&mut encoder, target);
        if let Some(lp) = &self.light_pass {
            lp.paint(device, queue, &mut encoder, &out, &light, pose.time, surface.is_some());
        }
        if fading {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("bust fade"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &out, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store } })],
                ..Default::default()
            });
            pass.set_bind_group(0, &self.shared, &[]);
            pass.set_pipeline(&self.bust_fade);
            pass.draw(0..3, 0..1);
        }
        queue.submit([encoder.finish()]);
    }
}

/// A cloth lifted off one of her layers, as drawn this frame: its picture's bind group (by layer
/// and picture), its vertices, what of it lies under the forearm and over it, and what she draws
/// over its layer.
struct Cloth {
    group: (usize, u64),
    positions: wgpu::Buffer,
    vertices: wgpu::Buffer,
    under: Option<(wgpu::Buffer, u32)>,
    front: Option<(wgpu::Buffer, u32)>,
    over: std::sync::Arc<Vec<usize>>,
}

/// What her layers are masked by this frame: the eye mask, and the masks of the package's clips that have something
/// showing, each bound in the eye mask's place for the layers it cuts.
struct Masks<'a> {
    eye: &'a wgpu::BindGroup,
    clips: Option<&'a ClipMasks>,
}

impl Masks<'_> {
    fn of(&self, layer: usize) -> &wgpu::BindGroup {
        self.clips.and_then(|clips| clips.group(layer)).unwrap_or(self.eye)
    }

    /// Binds what `layer` is cut to, if it is; `whole` after it.
    fn clip(&self, pass: &mut wgpu::RenderPass, layer: usize) -> bool {
        let Some(group) = self.clips.and_then(|clips| clips.group(layer)) else { return false };
        pass.set_bind_group(1, group, &[]);
        true
    }

    fn whole(&self, pass: &mut wgpu::RenderPass, clipped: bool) {
        if clipped {
            pass.set_bind_group(1, self.eye, &[]);
        }
    }
}

impl Renderer {
    /// Paints this frame's clip masks (`drawClipMasks`): the layers each clip is cut to as they now lie, by their
    /// drawings alone, from the atlas `shared` binds or a `picture` of their own. `crown`: her face and the back hair
    /// drawn over it. `behind`: her face and what is seen from behind it.
    #[allow(clippy::too_many_arguments)]
    fn paint_clips(&self, encoder: &mut wgpu::CommandEncoder, clips: &ClipMasks, shared: &wgpu::BindGroup, viewport: (f32, f32, f32, f32), sequence: &[usize], picture: impl Fn(usize) -> Option<u64>, crown: Option<(usize, usize)>, behind: Option<(usize, &[usize])>) {
        for (view, clips_here) in clips.painted() {
            // Cut to nothing, a layer may be drawn everywhere, but for what `outside` takes away.
            let everywhere = |channel: usize| if clips_here.get(channel).is_some_and(|(_, clip)| clip.inside.is_none()) { 1.0 } else { 0.0 };
            let clear = wgpu::Color { r: everywhere(0), g: everywhere(1), b: 0.0, a: 0.0 };
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("rig clip masks"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment { view, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(clear), store: wgpu::StoreOp::Store } })],
                ..Default::default()
            });
            pass.set_viewport(viewport.0, viewport.1, viewport.2, viewport.3, 0.0, 1.0);
            pass.set_bind_group(0, shared, &[]);
            pass.set_bind_group(1, &self.mask_target.as_ref().unwrap().group, &[]);
            pass.set_vertex_buffer(0, self.positions.slice(..));
            pass.set_vertex_buffer(1, self.vertices.slice(..));
            pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
            for (channel, clip) in &clips_here {
                for (pipelines, layers) in [(&clips.inside, clip.inside.as_deref().unwrap_or(&[])), (&clips.outside, clip.outside.as_slice())] {
                    for &i in sequence.iter().filter(|i| layers.contains(i) && !self.spans[**i].is_empty()) {
                        match picture(i) {
                            Some(id) => {
                                pass.set_pipeline(&pipelines[1]);
                                pass.set_bind_group(2, &self.owned[&(i, id)], &[]);
                            }
                            None => pass.set_pipeline(&pipelines[0]),
                        }
                        pass.draw_indexed(self.spans[i].clone(), 0, *channel..channel + 1);
                    }
                }
            }
            if let Some((face, _)) = crown.filter(|(_, back)| clips.within(*back, view)) {
                pass.set_pipeline(&self.mask);
                pass.draw_indexed(self.spans[face].clone(), 0, instance(CROWN, 0));
            }
            if let Some((face, _)) = behind.filter(|(_, hidden)| hidden.iter().any(|&i| clips.within(i, view))) {
                pass.set_pipeline(&self.mask);
                pass.draw_indexed(self.spans[face].clone(), 0, instance(BROW, 0));
            }
        }
    }

    /// What binds a picture of its own drawn for `layer`, made the first time (`uv`: where the
    /// layer's picture lies in it).
    fn own_group(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, layer: usize, tex: &crate::arm3d::picture::Tex, uv: [f32; 4]) {
        if self.owned.contains_key(&(layer, tex.id)) {
            return;
        }
        let view = self.arm.texture(device, queue, tex);
        let mut at = self.rects[layer].to_vec();
        at.extend_from_slice(&uv);
        // (A picture of a layer's pixels is as fine as the layer; without levels it is read whole.)
        at.extend_from_slice(&[if tex.mip && self.finer[layer] { 1.0 } else { 0.0 }, 0.0, 0.0, 0.0]);
        let rect = device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("rig own rect"), contents: bytemuck::cast_slice(&at), usage: wgpu::BufferUsages::UNIFORM });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("rig own picture"),
            layout: &self.own_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.own_sampler) },
                wgpu::BindGroupEntry { binding: 2, resource: rect.as_entire_binding() },
            ],
        });
        self.owned.insert((layer, tex.id), group);
    }

    /// `redraw`: `layers` again, only where the stencil is marked (`reference`: `STENCIL`; 0, cleared, anywhere), but those too faint to draw
    /// (`drawn`); those with a picture of their own (`pictured`) in it, into her canvas.
    /// From the light atlas (`shared` its), on her surface as kept: nothing with a picture of its own.
    #[allow(clippy::too_many_arguments)]
    fn redraw(&self, pass: &mut wgpu::RenderPass, shared: &wgpu::BindGroup, mask: &Masks, layers: &[(usize, u32)], reference: u32, pictured: &HashMap<usize, u64>, drawn: impl Fn(usize, u32) -> bool) {
        let on_surface = !std::ptr::eq(shared, &self.shared);
        pass.set_stencil_reference(reference);
        pass.set_bind_group(0, shared, &[]);
        pass.set_bind_group(1, mask.eye, &[]);
        pass.set_vertex_buffer(0, self.positions.slice(..));
        pass.set_vertex_buffer(1, self.vertices.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        for &(i, held) in layers.iter().filter(|&&(i, held)| i < self.spans.len() && drawn(i, held) && !(on_surface && pictured.contains_key(&i))) {
            match pictured.get(&i) {
                Some(id) => {
                    pass.set_pipeline(&self.front_own);
                    pass.set_bind_group(2, &self.owned[&(i, *id)], &[]);
                }
                // Onto her surface as kept, one sample the right way up; else into her canvas.
                None => pass.set_pipeline(if on_surface { &self.kept_front } else { &self.front }),
            }
            let clipped = mask.clip(pass, i);
            pass.draw_indexed(self.spans[i].clone(), 0, instance(OWN, held));
            mask.whole(pass, clipped);
        }
    }

    /// Marks the stencil where `layers` are drawn (`redraw` with `CLOTH_DRAWN`, no colour written), as `redraw` has them.
    fn mark(&self, pass: &mut wgpu::RenderPass, shared: &wgpu::BindGroup, mask: &Masks, layers: &[(usize, u32)], pictured: &HashMap<usize, u64>, drawn: impl Fn(usize, u32) -> bool) {
        let on_surface = !std::ptr::eq(shared, &self.shared);
        pass.set_stencil_reference(STENCIL);
        pass.set_bind_group(0, shared, &[]);
        pass.set_bind_group(1, mask.eye, &[]);
        pass.set_vertex_buffer(0, self.positions.slice(..));
        pass.set_vertex_buffer(1, self.vertices.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        for &(i, held) in layers.iter().filter(|&&(i, held)| i < self.spans.len() && drawn(i, held) && !(on_surface && pictured.contains_key(&i))) {
            match pictured.get(&i) {
                Some(id) => {
                    pass.set_pipeline(&self.mark_own);
                    pass.set_bind_group(2, &self.owned[&(i, *id)], &[]);
                }
                None => pass.set_pipeline(if on_surface { &self.kept_mark } else { &self.mark }),
            }
            let clipped = mask.clip(pass, i);
            pass.draw_indexed(self.spans[i].clone(), 0, instance(OWN, held));
            mask.whole(pass, clipped);
        }
    }

    /// A cloth's triangles `indices` with `pipeline`, the stencil's reference `reference`.
    fn cloth(&self, pass: &mut wgpu::RenderPass, mask: &Masks, c: &Cloth, indices: &(wgpu::Buffer, u32), pipeline: &wgpu::RenderPipeline, reference: u32) {
        pass.set_pipeline(pipeline);
        pass.set_stencil_reference(reference);
        pass.set_bind_group(0, &self.shared, &[]);
        pass.set_bind_group(1, mask.of(c.group.0), &[]);
        pass.set_bind_group(2, &self.owned[&c.group], &[]);
        pass.set_vertex_buffer(0, c.positions.slice(..));
        pass.set_vertex_buffer(1, c.vertices.slice(..));
        pass.set_index_buffer(indices.0.slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed(0..indices.1, 0, 0..1);
    }
}

/// Her line colour (`RigSourceEyeBitmap.tint`): the eyelash layer's pixels averaged, the darker
/// and more opaque the more they count; a deep violet if she has none.
pub(crate) fn ink(rig: &Rig) -> [f32; 3] {
    let fallback = [54.0 / 255.0, 47.0 / 255.0, 72.0 / 255.0];
    let Some(layer) = rig.playback.layers.iter().find(|l| l.role == "eyelash") else { return fallback };
    let atlas = &rig.atlas;
    let (w, h) = (atlas.width as f32, atlas.height as f32);
    let r = &layer.atlas;
    let x0 = (r.x * w).floor().clamp(0.0, w) as usize;
    let y0 = (r.y * h).floor().clamp(0.0, h) as usize;
    let x1 = ((r.x + r.w) * w).ceil().clamp(0.0, w) as usize;
    let y1 = ((r.y + r.h) * h).ceil().clamp(0.0, h) as usize;
    let pixels = &atlas.levels[0];
    let (mut sum, mut total) = ([0f64; 3], 0f64);
    for y in y0..y1 {
        for x in x0..x1 {
            let i = (y * atlas.width as usize + x) * 4;
            let a = pixels[i + 3] as f64;
            if a < 24.0 {
                continue;
            }
            // The atlas is premultiplied; the Mac averages straight colour.
            let c = [0, 1, 2].map(|k| (pixels[i + k] as f64 * 255.0 / a).min(255.0));
            let dark = 1.0 - (c[0] + c[1] + c[2]) / 3.0 / 255.0;
            let weight = a * dark * dark;
            for k in 0..3 {
                sum[k] += c[k] * weight;
            }
            total += weight;
        }
    }
    if total <= 0.001 { fallback } else { sum.map(|v| (v / total / 255.0) as f32) }
}

fn uniform_entry(binding: u32, visibility: wgpu::ShaderStages) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
        count: None,
    }
}

fn texture_entry(binding: u32, filterable: bool) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

/// `MAGNIFY_THRESHOLD`: above this an atlas pixel is drawn larger than it is (a little over 1, so a
/// canvas drawn 1:1 keeps bilinear).
const MAGNIFY_THRESHOLD: f64 = 1.05;
/// `ATLAS_MAX_ANISOTROPY`.
const ATLAS_MAX_ANISOTROPY: u16 = 4;

/// How the atlas is read: linearly, between its levels, never past the second (it keeps an 8 px gutter:
/// `anime25DAtlasMaxLod`).
fn atlas_sampling(label: &'static str) -> wgpu::SamplerDescriptor<'static> {
    wgpu::SamplerDescriptor {
        label: Some(label),
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::MipmapFilterMode::Linear,
        lod_max_clamp: 1.5,
        ..Default::default()
    }
}

/// How her painted mouth's picture is read: as a picture of its own, but with all its levels (`ContinuousMouthTexture`
/// sets no `TEXTURE_MAX_LOD`).
fn mouth_sampling() -> wgpu::SamplerDescriptor<'static> {
    wgpu::SamplerDescriptor { label: Some("rig mouth"), lod_max_clamp: 32.0, ..atlas_sampling("rig mouth") }
}

/// How a picture of its own is read: as the atlas is, without its anisotropy (the web's cloth pictures, `createTexture`
/// in `arm3dClothLayer.ts`). Only a cloth's cut, the layer it is lifted off and a piece cut out of a finer layer have
/// levels; the others have one.
fn own_sampling() -> wgpu::SamplerDescriptor<'static> {
    atlas_sampling("rig own picture")
}

/// The layers `drawn`, by their `spans` of the index buffer, in as few runs as they make.
fn drawn_runs(spans: &[std::ops::Range<u32>], drawn: &[bool]) -> Vec<std::ops::Range<u32>> {
    let mut out: Vec<std::ops::Range<u32>> = Vec::new();
    for span in spans.iter().zip(drawn).filter(|(span, drawn)| **drawn && !span.is_empty()).map(|(span, _)| span) {
        match out.last_mut() {
            Some(run) if run.end == span.start => run.end = span.end,
            _ => out.push(span.clone()),
        }
    }
    out
}

/// Where a `canvas` is drawn in a target of `size` pixels: (x, y, width, height). A target the
/// reference would make for it (each side the canvas's at one scale, rounded:
/// `resolveAnime25DRenderSurface`) is filled as it fills it, each side to its edges; any other is
/// fitted whole at one scale and centred.
pub fn fit(size: (u32, u32), canvas: [f32; 2]) -> (f32, f32, f32, f32) {
    let (width, height) = (size.0 as f64, size.1 as f64);
    let (cw, ch) = (canvas[0] as f64, canvas[1] as f64);
    if (((width - 0.5) / cw).max((height - 0.5) / ch)) <= ((width + 0.5) / cw).min((height + 0.5) / ch) {
        return (0.0, 0.0, size.0 as f32, size.1 as f32);
    }
    let ratio = (size.0 as f32 / canvas[0]).min(size.1 as f32 / canvas[1]);
    let (w, h) = (canvas[0] * ratio, canvas[1] * ratio);
    ((size.0 as f32 - w) / 2.0, (size.1 as f32 - h) / 2.0, w, h)
}

/// `planAtlasSampling`: for an atlas drawn `m` target pixels per atlas pixel, how its layers read it
/// (`frame.sampling`: 0 as always, 1 Catmull-Rom, 2 a LOD bias) and the bias.
pub(crate) fn plan_atlas_sampling(m: f64) -> (f32, f32) {
    if m > MAGNIFY_THRESHOLD {
        return (1.0, 0.0);
    }
    if m.is_nan() || m <= 0.0 || !m.is_finite() {
        return (0.0, 0.0);
    }
    // −clamp(log2(1/m) − 0.4, 0, 0.5): none until drawn smaller than 2^−0.4, at most half a level.
    let lean = ((1.0 / m).log2() - 0.4).clamp(0.0, 0.5);
    if lean > 1e-9 { (2.0, -lean as f32) } else { (0.0, 0.0) }
}

/// `FINER_FROM`: from how many times as fine as the rest a layer counts as finer.
const FINER_FROM: f64 = 1.9;
/// `FINER_MIX_FROM`: drawn up to this many target pixels per atlas pixel of the layers at the atlas's own density, a finer
/// layer is read a level down.
pub(crate) const FINER_MIX_FROM: f64 = 1.4;
/// `FINER_FULL_FROM`: from this many it is read at its full size alone; between the two, a mix of both.
pub(crate) const FINER_FULL_FROM: f64 = 1.95;

/// `atlasLayerFiner`: whether a layer is packed at about twice the atlas's own density or more, both ways.
pub(crate) fn atlas_layer_finer(layer: &crate::package::Layer, atlas: (f64, f64), texels_per_unit: f64) -> bool {
    texels_finer(layer, (atlas.0 * layer.atlas.w as f64, atlas.1 * layer.atlas.h as f64), texels_per_unit)
}

/// `texelsFiner`: the same of a layer whose drawing is so many texels across and down, wherever they are kept.
fn texels_finer(layer: &crate::package::Layer, texels: (f64, f64), texels_per_unit: f64) -> bool {
    let from = FINER_FROM * texels_per_unit;
    let packed = |texels: f64, units: f32| units > 0.0 && texels >= from * units as f64;
    packed(texels.0, layer.w) && packed(texels.1, layer.h)
}

/// `atlasFinerLevel`: the level a finer layer is read at, or a mix of the two between 0 and 1; never past 1, whose reads
/// the gutter still covers.
pub(crate) fn atlas_finer_level(m: f64) -> f32 {
    if m > FINER_MIX_FROM {
        ((FINER_FULL_FROM / m).log2() / (FINER_FULL_FROM / FINER_MIX_FROM).log2()).max(0.0) as f32
    } else {
        1.0
    }
}

/// Each layer's colour multiple as the shader takes it, with 2 beside a finer layer's.
fn layer_tints(tints: impl Iterator<Item = [f32; 4]>, finer: &[bool]) -> Vec<[f32; 4]> {
    let finer = finer.iter().copied().chain(std::iter::repeat(false));
    tints.take(LAYER_SLOTS).zip(finer).map(|([r, g, b, _], finer)| [r, g, b, if finer { 2.0 } else { 1.0 }]).collect()
}

/// `atlasTexelsPerUnit`: atlas pixels per canvas unit, from the widest drawing (the least rounded by
/// packing); 1 for none.
pub(crate) fn texels_per_unit(layers: &[crate::package::Layer], atlas_width: f64) -> f64 {
    let mut widest: Option<&crate::package::Layer> = None;
    for layer in layers {
        if layer.w > 0.0 && layer.atlas.w > 0.0 && widest.is_none_or(|w| layer.w > w.w) {
            widest = Some(layer);
        }
    }
    let texels = widest.filter(|_| atlas_width > 0.0).map_or(1.0, |l| atlas_width * l.atlas.w as f64 / l.w as f64);
    if texels.is_finite() && texels > 0.0 { texels } else { 1.0 }
}

#[cfg(test)]
mod sampling_tests {
    #[test]
    fn a_picture_of_its_own_is_read_as_the_atlas_is() {
        // Linear between levels, never past the second (`LINEAR_MIPMAP_LINEAR`, `TEXTURE_MAX_LOD` 1.5), no anisotropy.
        let own = super::own_sampling();
        assert_eq!((own.mag_filter, own.min_filter, own.mipmap_filter), (wgpu::FilterMode::Linear, wgpu::FilterMode::Linear, wgpu::MipmapFilterMode::Linear));
        assert_eq!((own.lod_min_clamp, own.lod_max_clamp, own.anisotropy_clamp), (0.0, 1.5, 1));
    }
}

#[cfg(test)]
mod fit_tests {
    use super::fit;

    #[test]
    fn a_target_the_reference_would_make_is_filled_and_any_other_fitted() {
        // resolveAnime25DRenderSurface: each side of the canvas at one scale, rounded.
        let canvas = [1133.25f32, 1511.0];
        for scale in [0.2, 0.6053, 0.6055, 1.0, 1.23, 1.6] {
            let size = ((1133.25f64 * scale).round() as u32, (1511f64 * scale).round() as u32);
            assert_eq!(fit(size, canvas), (0.0, 0.0, size.0 as f32, size.1 as f32), "{size:?}");
        }
        // Wider or taller than her: whole, at one scale, centred.
        let (x, y, w, h) = fit((800, 800), canvas);
        assert!((h - 800.0).abs() < 1e-3 && (w - 800.0 * 1133.25 / 1511.0).abs() < 1e-3 && (x - (800.0 - w) / 2.0).abs() < 1e-3 && y == 0.0);
        let (x, y, w, h) = fit((686, 1000), canvas);
        assert!(w == 686.0 && x == 0.0 && (y - (1000.0 - h) / 2.0).abs() < 1e-3 && h < 1000.0);
    }
}

#[cfg(test)]
mod drawn_tests {
    use super::drawn_runs;

    #[test]
    fn what_is_drawn_at_once_runs_over_the_layers_not_drawn() {
        let spans = [0..6, 6..12, 12..12, 12..18, 18..24, 24..30];
        assert_eq!(drawn_runs(&spans, &[true, false, true, true, true, false]), [0..6, 12..24]);
        assert_eq!(drawn_runs(&spans, &[false; 6]), []);
        // With every layer drawn, the test figure is drawn as it was, in one call over all its triangles.
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../src/fixtures/test-figure/");
        let rig = crate::package::Rig::read(&std::fs::read(format!("{dir}manifest.json")).unwrap(), &std::fs::read(format!("{dir}atlas.png")).unwrap()).unwrap();
        let mesh = crate::mesh::Mesh::build(&rig.playback).unwrap();
        let all = 0..mesh.indices.len() as u32;
        assert_eq!(drawn_runs(&mesh.spans, &vec![true; mesh.spans.len()]), [all]);
    }
}

/// The pieces cut out of a layer they shared (`split`), each with its pixels as a picture of its own and where in it they
/// lie: premultiplied, without levels, read as they are however small she is drawn (`createCutTexture`); one of a `finer`
/// layer with levels, made even with a clear row and column. The rows they are laid on below the atlas hold those pixels,
/// premultiplied as the web rounds them.
pub(crate) fn cut_pictures(playback: &crate::package::Playback, atlas: &crate::package::Atlas, finer: &[bool]) -> Vec<(usize, crate::arm3d::picture::Tex, [f32; 4])> {
    let (width, height) = (atlas.width as usize, atlas.height as usize);
    playback
        .layers
        .iter()
        .enumerate()
        .filter(|(_, l)| l.cut.is_some())
        .filter_map(|(i, l)| {
            let art = crate::split::crop(l, width, height, &atlas.levels[0])?;
            // Already premultiplied: a picture of its own is uploaded as it is.
            let picture = |pixels, width, height, mip| crate::arm3d::picture::Tex { premultiplied: true, ..crate::arm3d::picture::Tex::new(pixels, width, height, mip) };
            if !finer[i] {
                return Some((i, picture(art.pixels, art.width, art.height, false), [0.0, 0.0, 1.0, 1.0]));
            }
            let (across, down) = (art.width.next_multiple_of(2), art.height.next_multiple_of(2));
            let mut pixels = vec![0u8; across * down * 4];
            for (to, from) in pixels.chunks_exact_mut(across * 4).zip(art.pixels.chunks_exact(art.width * 4)) {
                to[..from.len()].copy_from_slice(from);
            }
            let uv = [0.0, 0.0, art.width as f32 / across as f32, art.height as f32 / down as f32];
            Some((i, picture(pixels, across, down, true), uv))
        })
        .collect()
}

/// What `owned` binds her painted mouth's picture by, with its layer (no `Tex` has it).
const MOUTH: u64 = u64::MAX;

/// Her painted mouth's picture of its own (`ContinuousMouthTexture`): the mouth `width` × `height` with a clear edge of 2
/// around it, all its levels, painted anew as she speaks.
struct MouthPicture {
    layer: usize,
    texture: wgpu::Texture,
    /// What makes its levels, each time it is painted.
    levels: crate::levels::Levels,
    /// Which painting of it is in it.
    revision: Option<u64>,
}

impl MouthPicture {
    fn new(device: &wgpu::Device, layer: usize, width: u32, height: u32) -> MouthPicture {
        let size = wgpu::Extent3d { width: width + 4, height: height + 4, depth_or_array_layers: 1 };
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("rig mouth"),
            size,
            mip_level_count: size.max_mips(wgpu::TextureDimension::D2),
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: ATLAS_FORMAT,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let levels = crate::levels::Levels::new(device, &texture, ATLAS_FORMAT);
        MouthPicture { layer, texture, levels, revision: None }
    }

    /// What binds it for its layer, at `rect` in the atlas: the mouth within its clear edge (`own.uv`), painted `finer`
    /// than the rest of the atlas or not.
    fn group(&self, device: &wgpu::Device, layout: &wgpu::BindGroupLayout, sampler: &wgpu::Sampler, rect: [f32; 4], finer: bool) -> wgpu::BindGroup {
        let (w, h) = (self.texture.width() as f64, self.texture.height() as f64);
        let uv = [2.0 / w, 2.0 / h, (w - 4.0) / w, (h - 4.0) / h].map(|v| v as f32);
        let at: Vec<f32> = rect.iter().chain(&uv).chain(&[if finer { 1.0 } else { 0.0 }, 0.0, 0.0, 0.0]).copied().collect();
        let rect = device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("rig mouth rect"), contents: bytemuck::cast_slice(&at), usage: wgpu::BufferUsages::UNIFORM });
        let view = self.texture.create_view(&Default::default());
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("rig mouth picture"),
            layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(sampler) },
                wgpu::BindGroupEntry { binding: 2, resource: rect.as_entire_binding() },
            ],
        })
    }

    /// `mouth`'s painting into it: its block's top left, as wide and high as it is (the block is wider and higher, to
    /// multiples of 4), and its levels made again.
    fn paint(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, mouth: &MouthTexture) {
        let [_, _, bw, bh] = mouth.block;
        let (w, h) = (self.texture.width(), self.texture.height());
        if mouth.pixels.len() != (bw * bh * 4) as usize || bw < w || bh < h {
            return;
        }
        queue.write_texture(
            self.texture.as_image_copy(),
            mouth.pixels.as_ref(),
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(bw * 4), rows_per_image: Some(bh) },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("rig mouth levels") });
        self.levels.make(&mut encoder);
        queue.submit([encoder.finish()]);
        self.revision = Some(mouth.revision);
    }
}

/// How many of the atlas's `height` rows `Renderer::new` puts on the GPU, `read` of them the package's: the package's
/// alone, as the reference player's atlas has nothing below them, its levels made from that size (`generateMipmap` reads
/// each level at the middle of each texel of the one above) and her mesh's places in it the package's to the bit
/// (`Playback::uv_rect`); all of them should a layer read from the atlas reach below the package's rows (`past_rows`;
/// none of the packages does), which the package's alone would not hold: read where it is, rather than at the last row.
pub(crate) fn upload_rows(playback: &crate::package::Playback, height: u32, read: u32) -> u32 {
    if past_rows(playback, height, read).is_empty() { read } else { height }
}

/// The layers read from the atlas (neither a piece cut out of its layer nor her painted mouth, drawn from pictures of
/// their own) whose place in it reaches below the package's `rows` of the atlas's `height` (by more than a hundredth of
/// a row, past the roundings of the atlas's place rescaled in `f32` as rows are laid below it).
pub(crate) fn past_rows(playback: &crate::package::Playback, height: u32, rows: u32) -> Vec<usize> {
    let mouth = playback.continuous_mouth.as_ref().map(|m| m.layer);
    playback
        .layers
        .iter()
        .enumerate()
        .filter(|&(i, l)| l.cut.is_none() && Some(i) != mouth)
        .filter(|(_, l)| (l.atlas.y as f64 + l.atlas.h as f64) * height as f64 > rows as f64 + 1e-2)
        .map(|(i, _)| i)
        .collect()
}
