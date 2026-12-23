//! The masks that cut layers to others (`clipMasks.ts`, docs/format.md §5.15.2): for each clip with something of it
//! showing, how much of each pixel its layers may be drawn on, a texel a pixel of the target, the right way up as the
//! eye mask is. Two clips go into one texture laid out as the eye mask is, in the channels an iris reads there, and a
//! clipped layer is drawn with that texture in the eye mask's place: nothing else of drawing it differs. Where the back
//! hair is clipped, her face's silhouette is in the texture too, for her scalp over it.

use crate::drawing::{Clip, Drawing};

/// The clips of a package that has any: their pipelines (`inside`, `outside`; from the atlas, and from a picture of a
/// layer's own), made once, and their textures, made when first needed.
pub(crate) struct ClipMasks {
    pub inside: [wgpu::RenderPipeline; 2],
    pub outside: [wgpu::RenderPipeline; 2],
    clips: Vec<Clip<usize>>,
    targets: Vec<Target>,
    size: (u32, u32),
    /// The clips showing this frame, in the order they lie in the textures.
    shown: Vec<usize>,
    /// Each layer's place among them.
    of: Vec<Option<usize>>,
}

struct Target {
    view: wgpu::TextureView,
    group: wgpu::BindGroup,
}

impl ClipMasks {
    /// `pipeline`: one of the masks' of `[from the atlas, from a picture of its own]` and how it blends.
    pub(crate) fn new(drawing: &Drawing<usize>, layers: usize, pipeline: impl Fn(bool, wgpu::BlendState) -> wgpu::RenderPipeline) -> ClipMasks {
        let blend = |src_factor| {
            let each = wgpu::BlendComponent { src_factor, dst_factor: wgpu::BlendFactor::OneMinusSrc, operation: wgpu::BlendOperation::Add };
            wgpu::BlendState { color: each, alpha: each }
        };
        ClipMasks {
            inside: [false, true].map(|own| pipeline(own, blend(wgpu::BlendFactor::One))),
            outside: [false, true].map(|own| pipeline(own, blend(wgpu::BlendFactor::Zero))),
            clips: drawing.clips.clone(),
            targets: Vec::new(),
            size: (0, 0),
            shown: Vec::new(),
            of: vec![None; layers],
        }
    }

    /// Finds which clips have a layer showing by `states` (as opaque as it is, whatever is seen from behind her face).
    pub(crate) fn show(&mut self, states: &[[f32; 4]]) {
        self.shown.clear();
        self.of.fill(None);
        for (k, clip) in self.clips.iter().enumerate() {
            if !clip.layers.iter().any(|&i| states.get(i).is_some_and(|s| s[0] >= 0.004)) {
                continue;
            }
            for &i in &clip.layers {
                self.of[i] = Some(self.shown.len());
            }
            self.shown.push(k);
        }
    }

    pub(crate) fn any(&self) -> bool {
        !self.shown.is_empty()
    }

    /// The channel `layer` reads its mask in, numbered as an iris's side is (1 red, 2 green); none for one drawn whole.
    pub(crate) fn side(&self, layer: usize) -> Option<f32> {
        self.of.get(layer).copied().flatten().map(|at| (at % 2 + 1) as f32)
    }

    /// What binds the texture `layer`'s mask is in, in the eye mask's place; none for one drawn whole.
    pub(crate) fn group(&self, layer: usize) -> Option<&wgpu::BindGroup> {
        self.of.get(layer).copied().flatten().map(|at| &self.targets[at / 2].group)
    }

    /// Makes what textures this frame's clips need, at `size`.
    pub(crate) fn make(&mut self, device: &wgpu::Device, layout: &wgpu::BindGroupLayout, format: wgpu::TextureFormat, size: (u32, u32)) {
        if self.size != size {
            self.targets.clear();
            self.size = size;
        }
        while self.targets.len() < self.shown.len().div_ceil(2) {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("rig clip masks"),
                size: wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });
            let view = texture.create_view(&Default::default());
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("rig clip masks"),
                layout,
                entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) }],
            });
            self.targets.push(Target { view, group });
        }
    }

    /// This frame's textures, each with its clips by channel (0 red, 1 green).
    pub(crate) fn painted(&self) -> impl Iterator<Item = (&wgpu::TextureView, Vec<(u32, &Clip<usize>)>)> {
        self.shown.chunks(2).zip(&self.targets).map(|(clips, target)| (&target.view, clips.iter().enumerate().map(|(channel, &k)| (channel as u32, &self.clips[k])).collect()))
    }

    /// Whether `layer`'s mask is in `view`.
    pub(crate) fn within(&self, layer: usize, view: &wgpu::TextureView) -> bool {
        self.of.get(layer).copied().flatten().is_some_and(|at| std::ptr::eq(&self.targets[at / 2].view, view))
    }
}
