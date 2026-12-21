//! A bare arm lying on her shoulder, held to it (`RigContactSurfaceMesh`, `RigSurfaceContact`):
//! where the arm's box lies wholly on her top, its drawing is cut into her top's own triangles,
//! so the two bend as one surface; and every frame, where its skin touches the shoulder's, it is
//! carried to where her top's surface has gone, by how near it is to the touch.

use std::collections::HashMap;

use crate::mesh::Mesh;
use crate::package::Playback;

type Point = [f64; 2];

/// A drawing cut into its host's triangles: its points in canvas pixels, and its triangles.
pub(crate) type Surface = (Vec<[f32; 2]>, Vec<u32>);

/// `RigContactSurfaceMesh.build`: the triangles of `host` (canvas points, `indices` in threes)
/// cut to the box `[x, y, w, h]` and halved until no edge is longer than an eighth of its width,
/// as points and their triangles; none when the host does not cover all of the box.
pub(crate) fn surface(host: &[[f32; 2]], indices: &[u32], [x, y, w, h]: [f64; 4]) -> Option<Surface> {
    if !(w > 0.0 && h > 0.0 && (x + w).is_finite() && (y + h).is_finite()) || !indices.len().is_multiple_of(3) || indices.iter().any(|&i| i as usize >= host.len()) {
        return None;
    }
    fn clip(input: Vec<Point>, axis: usize, bound: f64, above: bool) -> Vec<Point> {
        let mut output = Vec::new();
        for i in 0..input.len() {
            let (a, b) = (input[i], input[(i + 1) % input.len()]);
            let inside = |p: Point| if above { p[axis] >= bound } else { p[axis] <= bound };
            if inside(a) {
                output.push(a);
            }
            if inside(a) != inside(b) {
                let t = (bound - a[axis]) / (b[axis] - a[axis]);
                let mut point = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
                point[axis] = bound;
                output.push(point);
            }
        }
        output
    }
    let (mut triangles, mut covered, mut largest) = (Vec::new(), 0.0, 0.0f64);
    for tri in indices.chunks(3) {
        let mut polygon: Vec<Point> = tri.iter().map(|&i| [host[i as usize][0] as f64, host[i as usize][1] as f64]).collect();
        polygon = clip(polygon, 0, x, true);
        polygon = clip(polygon, 0, x + w, false);
        polygon = clip(polygon, 1, y, true);
        polygon = clip(polygon, 1, y + h, false);
        if polygon.len() < 3 {
            continue;
        }
        for n in 1..polygon.len() - 1 {
            let mut t = [polygon[0], polygon[n], polygon[n + 1]];
            let [a, b, c] = t;
            let area = ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])) / 2.0;
            if area.abs() < 1e-7 {
                continue;
            }
            if area < 0.0 {
                t.swap(1, 2);
            }
            covered += area.abs();
            for e in 0..3 {
                let (p, q) = (t[e], t[(e + 1) % 3]);
                largest = largest.max((p[0] - q[0]).hypot(p[1] - q[1]));
            }
            triangles.push(t);
        }
    }
    let full = w * h;
    if !(full > 0.0 && full.is_finite() && (covered - full).abs() <= full * 1e-5 && largest > 0.0) {
        return None;
    }
    let levels = (largest / (w * 0.12).max(1.0)).log2().ceil().max(0.0);
    if !levels.is_finite() || triangles.len() as f64 * 4f64.powf(levels) * 3.0 > 65535.0 {
        return None;
    }
    let (mut points, mut out, mut ids) = (Vec::new(), Vec::new(), HashMap::new());
    fn append(t: [Point; 3], remaining: u32, points: &mut Vec<[f32; 2]>, out: &mut Vec<u32>, ids: &mut HashMap<[u32; 2], u32>) {
        if remaining > 0 {
            let [a, b, c] = t;
            let mid = |p: Point, q: Point| [(p[0] + q[0]) / 2.0, (p[1] + q[1]) / 2.0];
            let (ab, bc, ca) = (mid(a, b), mid(b, c), mid(c, a));
            for t in [[a, ab, ca], [ab, b, bc], [ca, bc, c], [ab, bc, ca]] {
                append(t, remaining - 1, points, out, ids);
            }
        } else {
            for p in t {
                let point = [p[0] as f32, p[1] as f32];
                let id = *ids.entry(point.map(f32::to_bits)).or_insert_with(|| {
                    points.push(point);
                    points.len() as u32 - 1
                });
                out.push(id);
            }
        }
    }
    for t in triangles {
        append(t, levels as u32, &mut points, &mut out, &mut ids);
    }
    Some((points, out))
}

/// Where a point lies on its host (`RigAttachmentMesh.Sample`): three of the host's vertices and
/// its weights on them, outside their triangle when the point lies off the host.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Sample {
    vertices: [usize; 3],
    weights: [f64; 3],
    at: Point,
}

impl Sample {
    /// Where it rests.
    pub(crate) fn at(&self) -> Point {
        self.at
    }

    /// `RigAttachmentMesh.offset`: the point `d` across from this one, on the same triangle
    /// (beyond its edge if it falls there), so the two are carried by the one surface.
    pub(crate) fn offset(&self, rest: &[[f32; 2]], d: Point) -> Option<Sample> {
        let at = [self.at[0] + d[0], self.at[1] + d[1]];
        Some(Sample { vertices: self.vertices, weights: barycentric(rest, self.vertices, at)?, at })
    }

    /// `RigAttachmentMesh.sample`: where the point has gone with its host in `positions`.
    pub(crate) fn carried(&self, rest: &[[f32; 2]], positions: &[[f32; 2]]) -> Point {
        let mut p = self.at;
        for (&v, &k) in self.vertices.iter().zip(&self.weights) {
            p[0] += (positions[v][0] - rest[v][0]) as f64 * k;
            p[1] += (positions[v][1] - rest[v][1]) as f64 * k;
        }
        p
    }
}

/// `p` on the host made of `triangles` (global vertices in threes of `rest`): on the first that
/// holds it, else on the one at the host's vertex nearest it, beyond its edge (`offset`).
pub(crate) fn locate(rest: &[[f32; 2]], triangles: &[u32], p: Point) -> Option<Sample> {
    if let Some(inside) = bind(rest, triangles, p) {
        return Some(inside);
    }
    let nearest = triangles.iter().fold((usize::MAX, f64::INFINITY), |(n, d), &i| {
        let q = rest[i as usize];
        let e = (q[0] as f64 - p[0]).hypot(q[1] as f64 - p[1]);
        if e < d { (i as usize, e) } else { (n, d) }
    });
    let q = rest.get(nearest.0)?;
    let root = bind(rest, triangles, [q[0] as f64, q[1] as f64])?;
    Some(Sample { vertices: root.vertices, weights: barycentric(rest, root.vertices, p)?, at: p })
}

/// One arm held to her top (`RigSurfaceContact`).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Contact {
    arm: usize,
    samples: Vec<Option<Sample>>,
    weights: Vec<f32>,
}

/// `RigAttachmentMesh.bind`: the first of `triangles` (global vertices in threes) that holds
/// `p`, at rest.
pub(crate) fn bind(rest: &[[f32; 2]], triangles: &[u32], p: Point) -> Option<Sample> {
    triangles.chunks(3).find_map(|t| {
        let vertices = [t[0] as usize, t[1] as usize, t[2] as usize];
        let weights = barycentric(rest, vertices, p)?;
        (weights.iter().copied().fold(f64::INFINITY, f64::min) >= -1e-5).then_some(Sample { vertices, weights, at: p })
    })
}

/// Where `p` lies on the triangle `vertices` of `rest`, as weights on them; none when it is flat.
fn barycentric(rest: &[[f32; 2]], vertices: [usize; 3], [x, y]: Point) -> Option<[f64; 3]> {
    let [a, b, c] = vertices.map(|i| [rest[i][0] as f64, rest[i][1] as f64]);
    let det = (b[1] - c[1]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[1] - c[1]);
    if det.abs() < 1e-8 {
        return None;
    }
    let u = ((b[1] - c[1]) * (x - c[0]) + (c[0] - b[0]) * (y - c[1])) / det;
    let v = ((c[1] - a[1]) * (x - c[0]) + (a[0] - c[0]) * (y - c[1])) / det;
    Some([u, v, 1.0 - u - v])
}

impl Contact {
    /// The arm lying on her top.
    pub(crate) fn layer(&self) -> usize {
        self.arm
    }

    /// Every arm lying on her top, bound to the top's triangles at rest.
    pub(crate) fn bind_all(playback: &Playback, mesh: &Mesh) -> Vec<Contact> {
        let Some(shoulders) = &playback.shoulders else { return Vec::new() };
        let triangles = mesh.ridden(shoulders.torso);
        if triangles.is_empty() {
            return Vec::new();
        }
        shoulders
            .arms
            .iter()
            .filter_map(|(arm, touch)| {
                let range = mesh.ranges[*arm].clone()?;
                let rest = &mesh.rest[range];
                let weights = touch.weights(rest);
                let samples = rest
                    .iter()
                    .zip(&weights)
                    .map(|(p, &w)| if w <= 0.0 { Some(None) } else { locate(&mesh.rest, triangles, [p[0] as f64, p[1] as f64]).map(Some) })
                    .collect::<Option<Vec<_>>>()?;
                Some(Contact { arm: *arm, samples, weights })
            })
            .collect()
    }

    /// Carries the arm in `positions` to where her top has gone this frame, by its weights.
    pub(crate) fn apply(&self, mesh: &Mesh, positions: &mut [[f32; 2]]) {
        let Some(range) = mesh.ranges[self.arm].clone() else { return };
        for ((i, sample), &w) in range.zip(&self.samples).zip(&self.weights) {
            let Some(s) = sample else { continue };
            let target = s.carried(&mesh.rest, positions);
            let p = &mut positions[i];
            let (x, y) = (p[0] as f64, p[1] as f64);
            *p = [(x + (target[0] - x) * w as f64) as f32, (y + (target[1] - y) * w as f64) as f32];
        }
    }
}

/// `RigCropBoundary.hasCutEdge`: whether a drawing runs off its box's bottom, cut by the canvas:
/// long opaque runs along its last row and the one two above it.
pub(crate) fn cut_edge(image: &crate::split::Art) -> bool {
    if image.height < 4 || image.pixels.len() != image.width * image.height * 4 {
        return false;
    }
    [image.height - 1, image.height - 3].iter().all(|&y| {
        let (mut run, mut longest) = (0, 0);
        for x in 0..image.width {
            run = if image.pixels[(y * image.width + x) * 4 + 3] >= 128 { run + 1 } else { 0 };
            longest = longest.max(run);
        }
        longest as f64 >= (image.width as f64 * 0.06).max(24.0)
    })
}

/// Her hair or arm cut off by the canvas's bottom with her top (`RigCropBoundary`): its cut
/// follows her top's, fading up over two fifths of the shorter of the two.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Crop {
    /// Her top's bottom row, left to right, and the layer's.
    edge: Vec<usize>,
    own_edge: Vec<usize>,
    layer: usize,
    weights: Vec<f32>,
    /// Which of `own_edge` each vertex goes by: the nearest across.
    columns: Vec<u16>,
}

impl Crop {
    /// The layer cut off with her top.
    pub(crate) fn layer(&self) -> usize {
        self.layer
    }

    /// Every layer read at load as cut off with her top (`playback.crops`) that bends on its own:
    /// an arm, or hair that sways as hair, turns on her head's shell, or stands with her.
    pub(crate) fn bind_all(playback: &Playback, mesh: &Mesh, standing: bool) -> Vec<Crop> {
        let Some(shoulders) = &playback.shoulders else { return Vec::new() };
        let torso = &playback.layers[shoulders.torso];
        // Her top is ridden at its even cells' vertices where it is meshed along its drawing (`hostIndices`).
        let Some(host) = mesh.ridden_vertices(shoulders.torso) else { return Vec::new() };
        let shell = playback.shell_profile.enabled && playback.shell_profile.blend > 0.0;
        playback
            .crops
            .iter()
            .filter_map(|&index| {
                let layer = &playback.layers[index];
                let bends = layer.role == "handwear"
                    || layer.phys.as_deref() == Some("hair")
                    || standing
                    || shell && crate::shell::Mode::for_layer(layer.group.as_deref(), &layer.role).is_some();
                let range = mesh.ranges[index].clone().filter(|_| bends)?;
                let bottom = layer.bottom();
                let mut edge: Vec<usize> = host.clone().filter(|&i| (mesh.rest[i][1] as f64 - bottom).abs() < 0.5).collect();
                edge.sort_by(|&a, &b| mesh.rest[a][0].total_cmp(&mesh.rest[b][0]));
                let own_edge: Vec<usize> = range.clone().filter(|&i| (mesh.rest[i][1] as f64 - bottom).abs() < 0.5).collect();
                if edge.len() < 2 || own_edge.len() < 2 {
                    return None;
                }
                let band = layer.h.min(torso.h) as f64 * 0.4;
                if !(band > 0.0 && band.is_finite()) {
                    return None;
                }
                let (mut weights, mut columns) = (Vec::new(), Vec::new());
                for p in &mesh.rest[range] {
                    let t = (1.0 - (bottom - p[1] as f64) / band).clamp(0.0, 1.0);
                    weights.push((t * t * (3.0 - 2.0 * t)) as f32);
                    let (mut distance, mut column) = (f64::INFINITY, 0);
                    for (j, &i) in own_edge.iter().enumerate() {
                        let d = (mesh.rest[i][0] as f64 - p[0] as f64).abs();
                        if d < distance {
                            (distance, column) = (d, j);
                        }
                    }
                    columns.push(column as u16);
                }
                Some(Crop { edge, own_edge, layer: index, weights, columns })
            })
            .collect()
    }

    /// Takes the layer's cut in `positions` to where her top's has gone this frame, unless her
    /// top's bottom has folded over itself.
    pub(crate) fn apply(&self, mesh: &Mesh, positions: &mut [[f32; 2]]) {
        let Some(range) = mesh.ranges[self.layer].clone() else { return };
        let points: Vec<[f32; 2]> = self.edge.iter().map(|&i| positions[i]).collect();
        if points.windows(2).any(|w| w[1][0] <= w[0][0]) {
            return;
        }
        let deltas: Vec<f64> = self
            .own_edge
            .iter()
            .map(|&index| {
                let x = positions[index][0] as f64;
                let mut j = 1;
                while j < points.len() - 1 && (points[j][0] as f64) < x {
                    j += 1;
                }
                let (a, b) = (points[j - 1], points[j]);
                let t = (x - a[0] as f64) / (b[0] as f64 - a[0] as f64);
                a[1] as f64 + t * (b[1] as f64 - a[1] as f64) - positions[index][1] as f64
            })
            .collect();
        if deltas.iter().any(|d| !d.is_finite()) {
            return;
        }
        for ((i, &w), &column) in range.zip(&self.weights).zip(&self.columns) {
            if w != 0.0 {
                positions[i][1] = (positions[i][1] as f64 + deltas[column as usize] * w as f64) as f32;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pixel_across_from_an_anchor_by_a_seam_is_carried_by_the_anchors_own_triangle() {
        // Two cells meeting at x = 10; the right one's far corner moves a long way.
        let rest = [[0.0, 0.0], [10.0, 0.0], [0.0, 10.0], [20.0, 0.0], [10.0, 10.0]];
        let triangles = [0, 1, 2, 1, 3, 4];
        let mut positions = rest;
        positions[4][1] -= 100.0;
        let origin = locate(&rest, &triangles, [9.0, 0.5]).unwrap();
        // On the anchor's triangle, which has not moved, the pixel across stays a pixel across.
        let across = origin.offset(&rest, [1.0, 0.0]).unwrap();
        assert_eq!((origin.carried(&rest, &positions), across.carried(&rest, &positions)), ([9.0, 0.5], [10.0, 0.5]));
        // Located on its own it lands on the next cell, and the pair would turn by its seam.
        let alone = locate(&rest, &triangles, [10.0, 0.5]).unwrap().carried(&rest, &positions);
        assert!(alone[1] < -4.0, "{alone:?}");
    }
}
