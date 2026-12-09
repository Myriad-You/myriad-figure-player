//! Mip levels made on the GPU as the reference player's `generateMipmap` makes them where it was
//! measured (Chrome, ANGLE on Metal): each texel the level above sampled bilinearly at its centre,
//! kept in the texture's format. A 2×2 mean where the level above is even (rounded as the GPU's
//! filtering rounds: to the byte with Chrome's levels of a real atlas), and where it is odd two
//! neighbouring texels mixed unequally by where the centre falls.

/// The shader: a full-target triangle, each texel one tap of the level above.
pub(crate) const HALF: &str = "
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

/// What makes a texture's levels from its level 0, kept for a texture drawn into again (her
/// painted mouth's block of the atlas).
pub(crate) struct Levels {
    pipeline: wgpu::RenderPipeline,
    /// Level n − 1 read to make level n, and level n to draw into.
    steps: Vec<(wgpu::BindGroup, wgpu::TextureView)>,
}

impl Levels {
    /// For `texture` (of `format`, with `RENDER_ATTACHMENT` and `TEXTURE_BINDING`).
    pub(crate) fn new(device: &wgpu::Device, texture: &wgpu::Texture, format: wgpu::TextureFormat) -> Levels {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("rig levels"), source: wgpu::ShaderSource::Wgsl(HALF.into()) });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("rig levels"),
            layout: None,
            vertex: wgpu::VertexState { module: &module, entry_point: Some("half_vs"), compilation_options: Default::default(), buffers: &[] },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState { module: &module, entry_point: Some("half_fs"), compilation_options: Default::default(), targets: &[Some(format.into())] }),
            multiview_mask: None,
            cache: None,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor { label: Some("rig levels"), mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() });
        let view = |l: u32| texture.create_view(&wgpu::TextureViewDescriptor { base_mip_level: l, mip_level_count: Some(1), ..Default::default() });
        let steps = (1..texture.mip_level_count())
            .map(|level| {
                let above = view(level - 1);
                let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("rig levels"),
                    layout: &pipeline.get_bind_group_layout(0),
                    entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&above) }, wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&sampler) }],
                });
                (group, view(level))
            })
            .collect();
        Levels { pipeline, steps }
    }

    /// Makes levels 1… from level 0: all of each, or only what lies over `region` of level 0 (x, y,
    /// w, h, each a multiple of 2^levels, so that every texel made reads only texels inside it).
    pub(crate) fn make(&self, encoder: &mut wgpu::CommandEncoder, region: Option<[u32; 4]>) {
        for (i, (group, here)) in self.steps.iter().enumerate() {
            let level = i as u32 + 1;
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("rig levels"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: here,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: if region.is_some() { wgpu::LoadOp::Load } else { wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT) }, store: wgpu::StoreOp::Store },
                })],
                ..Default::default()
            });
            if let Some([x, y, w, h]) = region {
                let (w, h) = ((w >> level).max(1), (h >> level).max(1));
                pass.set_scissor_rect(x >> level, y >> level, w, h);
            }
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, group, &[]);
            pass.draw(0..3, 0..1);
        }
    }
}

/// Makes levels 1… of `texture` (of `format`, with `RENDER_ATTACHMENT` and `TEXTURE_BINDING`) from
/// its level 0, submitted at once.
pub(crate) fn make(device: &wgpu::Device, queue: &wgpu::Queue, texture: &wgpu::Texture, format: wgpu::TextureFormat) {
    if texture.mip_level_count() < 2 {
        return;
    }
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("rig levels") });
    Levels::new(device, texture, format).make(&mut encoder, None);
    queue.submit([encoder.finish()]);
}
