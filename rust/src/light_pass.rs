//! Her light drawn over her finished frame (`docs/light.md` §5, `lightPass.ts`): the frame is
//! drawn into a copy with mip levels, its coverage blurred by them, and the lit frame written to the
//! target in one full-target pass (`light.wgsl`). Her surface, drawn from the package's light atlas
//! before her colours, is kept with four levels for the light to read. Nothing here is made until a
//! light is asked for.

use crate::light::{self, Light};

/// A texture and its mip levels, each a view to draw into, and what reads each one to make the next.
pub(crate) struct Levels {
    pub size: (u32, u32),
    texture: wgpu::Texture,
    /// Every level, for sampling.
    pub all: wgpu::TextureView,
    /// Each level on its own, to draw into.
    pub each: Vec<wgpu::TextureView>,
    /// Level i read to make level i + 1.
    halves: Vec<wgpu::BindGroup>,
}

pub(crate) struct LightPass {
    format: wgpu::TextureFormat,
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    half: wgpu::RenderPipeline,
    half_layout: wgpu::BindGroupLayout,
    filtered: wgpu::Sampler,
    uniforms: wgpu::Buffer,
    /// Read in place of her surface while there is none.
    none: wgpu::TextureView,
    pub copy: Option<Levels>,
    pub surface: Option<Levels>,
}

/// Each texel the level above sampled bilinearly at its centre: a 2×2 mean where the level above is
/// even, a little of a third row or column where it is odd. As the reference player's
/// `generateMipmap` makes its levels where it was measured (ANGLE on Metal); other implementations
/// of it may filter otherwise.
const HALF: &str = "
@group(0) @binding(0) var level_above: texture_2d<f32>;
@group(0) @binding(1) var filtered: sampler;

@vertex
fn half_vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    return vec4<f32>(select(-1.0, 3.0, i == 1u), select(-1.0, 3.0, i == 2u), 0.0, 1.0);
}

@fragment
fn half_fs(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let here = max(vec2<f32>(1.0), floor(vec2<f32>(textureDimensions(level_above)) / 2.0));
    return textureSampleLevel(level_above, filtered, at.xy / here, 0.0);
}
";

fn texture_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
        count: None,
    }
}

fn sampler_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry { binding, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None }
}

impl LightPass {
    /// For a frame drawn in `format`.
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, format: wgpu::TextureFormat) -> LightPass {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("rig light"), source: wgpu::ShaderSource::Wgsl(include_str!("light.wgsl").into()) });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("rig light"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                    count: None,
                },
                texture_entry(1),
                texture_entry(2),
                sampler_entry(3),
            ],
        });
        let pipeline = |module: &wgpu::ShaderModule, layout: &wgpu::BindGroupLayout, vs: &str, fs: &str| {
            let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some(fs), bind_group_layouts: &[Some(layout)], ..Default::default() });
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(fs),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState { module, entry_point: Some(vs), compilation_options: Default::default(), buffers: &[] },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                // Blending off: every pixel of the target is written.
                fragment: Some(wgpu::FragmentState { module, entry_point: Some(fs), compilation_options: Default::default(), targets: &[Some(format.into())] }),
                multiview_mask: None,
                cache: None,
            })
        };
        let light = pipeline(&module, &layout, "light_vs", "light_fs");
        let half_module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("rig light levels"), source: wgpu::ShaderSource::Wgsl(HALF.into()) });
        let half_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("rig light levels"), entries: &[texture_entry(0), sampler_entry(1)] });
        let half = pipeline(&half_module, &half_layout, "half_vs", "half_fs");
        // Clamped: a figure the canvas cuts off at its edge reads as going on past it, with no rim along the cut.
        let filtered = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("rig light"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("rig light"),
            size: (light::UNIFORM_FLOATS * 4) as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let none = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("rig no surface"),
            size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        queue.write_texture(none.as_image_copy(), &[0; 4], wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(4), rows_per_image: Some(1) }, wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 });
        LightPass {
            format,
            pipeline: light,
            layout,
            half,
            half_layout,
            filtered,
            uniforms,
            none: none.create_view(&Default::default()),
            copy: None,
            surface: None,
        }
    }

    /// A texture of `size` with `count` levels, to draw into and to read.
    fn levels(&self, device: &wgpu::Device, size: (u32, u32), count: u32, label: &str) -> Levels {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
            mip_level_count: count,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let each: Vec<wgpu::TextureView> = (0..count)
            .map(|level| texture.create_view(&wgpu::TextureViewDescriptor { base_mip_level: level, mip_level_count: Some(1), ..Default::default() }))
            .collect();
        let halves = each[..count as usize - 1]
            .iter()
            .map(|view| {
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some(label),
                    layout: &self.half_layout,
                    entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(view) }, wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.filtered) }],
                })
            })
            .collect();
        Levels { size, all: texture.create_view(&Default::default()), each, halves, texture }
    }

    /// The frame's copy at `size`, made or remade: up to seven levels, fewer for a small target.
    pub fn copy_at(&mut self, device: &wgpu::Device, size: (u32, u32)) -> wgpu::TextureView {
        if self.copy.as_ref().is_none_or(|c| c.size != size) {
            let count = light::LEVELS.min(size.0.max(size.1).max(1).ilog2() + 1);
            self.copy = Some(self.levels(device, size, count, "rig light frame"));
        }
        self.copy.as_ref().unwrap().each[0].clone()
    }

    /// Puts a frame already drawn, premultiplied RGBA of the copy's size, into the copy's first level.
    pub fn write_copy(&self, queue: &wgpu::Queue, premultiplied: &[u8]) {
        let Some(copy) = &self.copy else { return };
        let (w, h) = copy.size;
        queue.write_texture(
            copy.texture.as_image_copy(),
            premultiplied,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: Some(h) },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
    }

    /// Her surface at `size`, made or remade: four levels, fewer for a target under 8 pixels.
    pub fn surface_at(&mut self, device: &wgpu::Device, size: (u32, u32)) -> wgpu::TextureView {
        if self.surface.as_ref().is_none_or(|c| c.size != size) {
            let count = 4.min(size.0.min(size.1).max(1).ilog2() + 1);
            self.surface = Some(self.levels(device, size, count, "rig light surface"));
        }
        self.surface.as_ref().unwrap().each[0].clone()
    }

    /// Lets her surface go (no light atlas, or no key light to read it).
    pub fn drop_surface(&mut self) {
        self.surface = None;
    }

    fn make_levels(&self, encoder: &mut wgpu::CommandEncoder, levels: &Levels) {
        for (i, group) in levels.halves.iter().enumerate() {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("rig light level"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &levels.each[i + 1],
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
                })],
                ..Default::default()
            });
            pass.set_pipeline(&self.half);
            pass.set_bind_group(0, group, &[]);
            pass.draw(0..3, 0..1);
        }
    }

    /// Lights the frame drawn into the copy onto `target` with `light`, its atmosphere as at `time`;
    /// her surface read if `surface` (drawn this frame).
    #[allow(clippy::too_many_arguments)]
    pub fn paint(&self, device: &wgpu::Device, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder, target: &wgpu::TextureView, light: &Light, time: f64, surface: bool) {
        let Some(copy) = &self.copy else { return };
        self.make_levels(encoder, copy);
        let surface = self.surface.as_ref().filter(|_| surface);
        if let Some(s) = surface {
            self.make_levels(encoder, s);
        }
        let (w, h) = copy.size;
        queue.write_buffer(&self.uniforms, 0, bytemuck::cast_slice(&light::uniforms(light, w as f64, h as f64, surface.is_some(), time)));
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("rig light"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: self.uniforms.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&copy.all) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(surface.map_or(&self.none, |s| &s.all)) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(&self.filtered) },
            ],
        });
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("rig light"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
            })],
            ..Default::default()
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.draw(0..3, 0..1);
    }
}
