//! Her jewellery's glints on the GPU (`crate::glint`): the star as a picture of its own, drawn on a
//! square right after its piece, through the layer shader as a follower of it (`glint_fs`): what
//! shades the piece (its opacity, its share seen from behind her face, its colour multiple) shades
//! the star.

use wgpu::util::DeviceExt;

use crate::glint::{Draw, STAR_SIZE, star_pixels};
use crate::mesh::Vertex;

/// At most this many show at once (`MAX_AT_ONCE`).
const SLOTS: usize = 2;

pub(crate) struct GlintPass {
    pipeline: wgpu::RenderPipeline,
    /// Per slot: (its piece's place in the atlas; the light's colour times how bright, how bright)
    /// as `Own` (`rect`, `uv`; never `finer`), and what binds it with the star.
    slots: Vec<(wgpu::Buffer, wgpu::BindGroup)>,
    positions: wgpu::Buffer,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
}

impl GlintPass {
    pub(crate) fn new(device: &wgpu::Device, queue: &wgpu::Queue, pipeline: wgpu::RenderPipeline, layout: &wgpu::BindGroupLayout, sampler: &wgpu::Sampler, format: wgpu::TextureFormat) -> GlintPass {
        let size = wgpu::Extent3d { width: STAR_SIZE as u32, height: STAR_SIZE as u32, depth_or_array_layers: 1 };
        let star = device.create_texture_with_data(
            queue,
            &wgpu::TextureDescriptor { label: Some("rig glint star"), size, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format, usage: wgpu::TextureUsages::TEXTURE_BINDING, view_formats: &[] },
            wgpu::util::TextureDataOrder::LayerMajor,
            &star_pixels(STAR_SIZE),
        );
        let view = star.create_view(&wgpu::TextureViewDescriptor::default());
        let slots = (0..SLOTS)
            .map(|_| {
                let at = device.create_buffer(&wgpu::BufferDescriptor { label: Some("rig glint"), size: 48, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
                let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("rig glint"),
                    layout,
                    entries: &[
                        wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) },
                        wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(sampler) },
                        wgpu::BindGroupEntry { binding: 2, resource: at.as_entire_binding() },
                    ],
                });
                (at, group)
            })
            .collect();
        let buffer = |label: &'static str, size: usize, usage: wgpu::BufferUsages| device.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size: size as u64, usage: usage | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let indices: Vec<u32> = (0..SLOTS as u32).flat_map(|k| [0, 1, 2, 2, 1, 3].map(|i| k * 4 + i)).collect();
        GlintPass {
            pipeline,
            slots,
            positions: buffer("rig glint corners", SLOTS * 4 * 8, wgpu::BufferUsages::VERTEX),
            vertices: buffer("rig glint vertices", SLOTS * 4 * std::mem::size_of::<Vertex>(), wgpu::BufferUsages::VERTEX),
            indices: device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("rig glint indices"), contents: bytemuck::cast_slice(&indices), usage: wgpu::BufferUsages::INDEX }),
        }
    }

    /// Writes this frame's glints to their slots: which layer each is drawn after, by slot.
    pub(crate) fn write(&self, queue: &wgpu::Queue, glints: &[Draw], rects: &[[f32; 4]]) -> Vec<(usize, usize)> {
        let mut placed = Vec::new();
        for (slot, g) in glints.iter().filter(|g| g.layer < rects.len()).take(SLOTS).enumerate() {
            let r = rects[g.layer];
            // The square's corners sample its piece's place in the atlas corner to corner, as the
            // reference's follower does; the star is read across it.
            let uv = [[r[0], r[1]], [r[0] + r[2], r[1]], [r[0], r[1] + r[3]], [r[0] + r[2], r[1] + r[3]]];
            let vertices: Vec<Vertex> = uv.iter().map(|&uv| Vertex { uv, layer: g.layer as u32 }).collect();
            queue.write_buffer(&self.positions, (slot * 32) as u64, bytemuck::cast_slice(&g.corners));
            queue.write_buffer(&self.vertices, (slot * 4 * std::mem::size_of::<Vertex>()) as u64, bytemuck::cast_slice(&vertices));
            let s = g.strength;
            let at = [r[0], r[1], r[2], r[3], g.tint[0] * s, g.tint[1] * s, g.tint[2] * s, s, 0.0, 0.0, 0.0, 0.0];
            queue.write_buffer(&self.slots[slot].0, 0, bytemuck::cast_slice(&at));
            placed.push((g.layer, slot));
        }
        placed
    }

    /// Draws the glint in `slot` as its piece is drawn by the instance `as_piece`; the pass's pipeline, picture and buffers are left as it set them.
    pub(crate) fn draw(&self, pass: &mut wgpu::RenderPass, slot: usize, as_piece: std::ops::Range<u32>) {
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(2, &self.slots[slot].1, &[]);
        pass.set_vertex_buffer(0, self.positions.slice(..));
        pass.set_vertex_buffer(1, self.vertices.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        let first = (slot * 6) as u32;
        pass.draw_indexed(first..first + 6, 0, as_piece);
    }
}
