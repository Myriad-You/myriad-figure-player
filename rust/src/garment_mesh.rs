//! A garment's mesh laid along what is drawn, not as even cells over its rectangle (garmentMesh.ts, docs/format.md
//! §5.12): cells cut across a hem, a lapel or a ribbon's edge wherever they fall, and the edge bends as a row of
//! straight pieces. Its points: a ring on the outline (a little outside it, so no drawn pixel falls outside the
//! mesh), a second ring just inside the outline's drawn line where the line can be told (so the line bends as one
//! band rather than being cut across by cells), and points on a triangular lattice inside, as far apart as the even
//! cells would be. They are joined by a Delaunay triangulation, and a triangle is kept only where it lies on the
//! drawing.
//!
//! Everything is measured in the layer's own pixels, then laid on its canvas rectangle as the even cells are, so a
//! point at the layer's edge lies exactly on its rectangle's edge (the crop edge a bust's garment is cut at).
//!
//! The arithmetic is the reference player's, operation for operation (see `garment_outline`): the same pixels give
//! the same vertices in the same order and the same triangles, to the bit.

use std::collections::HashMap;

use crate::garment_outline::{Point, chamfer, resample_closed, sample_depth, sample_from_solid, simplify_closed, trace_loops};
use crate::glint::js_hypot;
use crate::package::{Layer, Playback};
use crate::split::{Art, Pixels};

/// The roles whose layers are garments worn on the body, meshed along what is drawn (`GARMENT_MESH_ROLES`).
pub(crate) const ROLES: [&str; 2] = ["topwear", "bottomwear"];
/// A mesh with more vertices than this is not made (the even cells are used).
pub(crate) const MAX_VERTICES: usize = 6000;
/// The vertices a figure's garments may come to along what is drawn, over what their even cells come to: a garment
/// that could pass it takes its even cells alone (`GARMENT_MESH_VERTEX_BUDGET`).
pub(crate) const VERTEX_BUDGET: usize = 65535;
/// A layer's mesh holds at most this many vertices, its even cells' among them.
pub(crate) const LAYER_VERTICES: usize = 65535;
/// Outline simplification tolerance, layer px.
const SIMPLIFY: f64 = 1.2;
/// The drawn line is looked for this far in from the outline, layer px.
const STROKE_LOOK: usize = 24;
/// The second ring lies at most this far in, layer px.
const MAX_STROKE: f64 = 14.0;
/// Left-out drawn pixels get a point among each block of this many px a side.
const REPAIR_BLOCK: usize = 4;

/// How a garment is meshed (`GarmentMeshOptions`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Options {
    /// The interior lattice's spacing, in canvas px: the even cell the layer would otherwise have.
    pub cell: f64,
    /// Spacing of the outline's points, in canvas px; half the cell when none.
    pub edge: Option<f64>,
    /// A pixel at least this opaque (of 255) is drawn.
    pub alpha: f64,
    /// The outline ring lies this many layer px outside the drawn pixels.
    pub margin: f64,
    /// Lay the second ring inside the outline's drawn line.
    pub stroke_ring: bool,
}

impl Options {
    /// The reference player's own, for a lattice `cell` apart.
    pub(crate) fn of(cell: f64) -> Options {
        Options { cell, edge: None, alpha: 8.0, margin: 3.0, stroke_ring: true }
    }
}

/// A garment's mesh along its drawing (`GarmentMesh`).
#[derive(Debug, Clone, PartialEq)]
pub struct GarmentMesh {
    /// Each vertex on the canvas.
    pub rest: Vec<[f32; 2]>,
    /// Each vertex over the layer's rectangle (0..1), as the even cells' local coordinates.
    pub local: Vec<[f32; 2]>,
    /// Its triangles, wound as the even cells' are.
    pub indices: Vec<u16>,
    /// Where the second ring lies, in layer px in from the outline ring (0: none).
    pub stroke: f64,
    /// Drawn pixels no triangle covers (they would not be drawn).
    pub uncovered: usize,
    /// Drawn pixels.
    pub drawn: usize,
}

/// `image` (straight RGBA, as the web reads a layer's pixels) meshed along what is drawn in it, laid on `rect`
/// (`[x, y, w, h]` on the canvas). None where nothing is drawn or the mesh would pass `MAX_VERTICES`
/// (`buildGarmentMesh`).
pub(crate) fn build(image: &Art, [rect_x, rect_y, rect_w, rect_h]: [f64; 4], options: &Options) -> Option<GarmentMesh> {
    let (w, h, pixels) = (image.width, image.height, &image.pixels);
    if w < 2 || h < 2 || rect_w <= 0.0 || rect_h <= 0.0 || pixels.len() < w * h * 4 {
        return None;
    }
    let margin = options.margin;
    // Canvas px per layer px.
    let scale = ((rect_w / w as f64) * (rect_h / h as f64)).sqrt();
    let cell = (options.cell / scale).max(2.0);
    let edge = (options.edge.unwrap_or(options.cell / 2.0) / scale).max(2.0);

    let solid: Vec<u8> = (0..w * h).map(|i| (pixels[i * 4 + 3] as f64 >= options.alpha) as u8).collect();
    let drawn = solid.iter().filter(|&&s| s != 0).count();
    if drawn == 0 {
        return None;
    }
    let from_solid = chamfer(&solid, w, h, false);
    let mask: Vec<u8> = from_solid.iter().map(|&d| (d as f64 <= margin) as u8).collect();
    let empty: Vec<u8> = mask.iter().map(|&m| (m == 0) as u8).collect();
    // Depth inside the mask: to its nearest empty pixel or the layer's edge.
    let depth = chamfer(&empty, w, h, true);

    let (mut xs, mut ys): (Vec<f64>, Vec<f64>) = (Vec::new(), Vec::new());
    let (mut stroke_sum, mut stroke_count) = (0.0f64, 0usize);
    let mut rings: Vec<(Vec<Point>, Vec<Point>)> = Vec::new();
    for outline in trace_loops(&mask, w, h) {
        let simplified = simplify_closed(&outline, SIMPLIFY);
        if simplified.len() < 3 {
            continue;
        }
        let points = resample_closed(&simplified, edge, (margin - SIMPLIFY).max(0.5));
        if points.len() < 3 {
            continue;
        }
        let normals = inward_normals(&points, &mask, w, h);
        if options.stroke_ring {
            for (&point, &normal) in points.iter().zip(&normals) {
                if let Some(run) = dark_run(image, &solid, point, normal, margin) {
                    stroke_sum += run as f64;
                    stroke_count += 1;
                }
            }
        }
        rings.push((points, normals));
    }
    // One inset for the layer: its drawn line's usual width, beyond the margin.
    let stroke = if !options.stroke_ring || stroke_count == 0 { 0.0 } else { (margin + (stroke_sum / stroke_count as f64).max(2.0) + 1.0).min(MAX_STROKE) };
    for (points, normals) in &rings {
        for (&[px, py], &[nx, ny]) in points.iter().zip(normals) {
            xs.push(px);
            ys.push(py);
            if stroke == 0.0 {
                continue;
            }
            let (qx, qy) = (px + nx * stroke, py + ny * stroke);
            // Only where the garment is thick enough for a band either side of its line.
            if sample_depth(&depth, w, h, qx, qy) >= stroke * 0.8 {
                xs.push(qx);
                ys.push(qy);
            }
        }
    }
    // The inside, on a triangular lattice, kept clear of the rings.
    let row_step = cell * 3f64.sqrt() / 2.0;
    let clear = stroke + cell * 0.5;
    let (mut row, mut y) = (0usize, cell / 2.0);
    while y < h as f64 {
        let mut x = if row % 2 == 0 { cell / 2.0 } else { cell };
        while x < w as f64 {
            if sample_depth(&depth, w, h, x, y) >= clear {
                xs.push(x);
                ys.push(y);
            }
            x += cell;
        }
        row += 1;
        y += row_step;
    }
    if xs.len() < 3 || xs.len() > MAX_VERTICES {
        return None;
    }

    let inside = |x: f64, y: f64, slack: f64| sample_from_solid(&from_solid, w, h, x, y) <= margin + slack;
    let triangulate = |xs: &[f64], ys: &[f64]| -> Vec<usize> {
        let triangles = delaunay(xs, ys);
        let mut kept = Vec::new();
        for t in triangles.chunks(3) {
            let (a, b, c) = (t[0], t[1], t[2]);
            let area = (xs[b] - xs[a]) * (ys[c] - ys[a]) - (xs[c] - xs[a]) * (ys[b] - ys[a]);
            if area.abs() < 1e-6 {
                continue;
            }
            let cx = (xs[a] + xs[b] + xs[c]) / 3.0;
            let cy = (ys[a] + ys[b] + ys[c]) / 3.0;
            if !inside(cx, cy, 0.5)
                || !inside((xs[a] + xs[b]) / 2.0, (ys[a] + ys[b]) / 2.0, 1.5)
                || !inside((xs[b] + xs[c]) / 2.0, (ys[b] + ys[c]) / 2.0, 1.5)
                || !inside((xs[c] + xs[a]) / 2.0, (ys[c] + ys[a]) / 2.0, 1.5)
            {
                continue;
            }
            // Wound as the even cells' triangles are.
            kept.extend(if area > 0.0 { [a, b, c] } else { [a, c, b] });
        }
        kept
    };
    let mut kept = triangulate(&xs, &ys);
    let mut covered = coverage(w, h, &xs, &ys, &kept);
    // Drawn pixels left out (a thin part the filter dropped a triangle across): a point among each few of them, and
    // the points joined again.
    for _pass in 0..3 {
        let before = xs.len();
        for by in (0..h).step_by(REPAIR_BLOCK) {
            for bx in (0..w).step_by(REPAIR_BLOCK) {
                let found = (by..h.min(by + REPAIR_BLOCK)).find_map(|y| (bx..w.min(bx + REPAIR_BLOCK)).map(|x| y * w + x).find(|&i| solid[i] != 0 && !covered[i]));
                if let Some(found) = found {
                    xs.push((found % w) as f64 + 0.5);
                    ys.push((found / w) as f64 + 0.5);
                }
            }
        }
        if xs.len() == before || xs.len() > MAX_VERTICES {
            break;
        }
        kept = triangulate(&xs, &ys);
        covered = coverage(w, h, &xs, &ys, &kept);
    }
    // Pixels those points still leave out: along a narrow gap a point set on one pixel can leave the next to a triangle
    // that lies across the gap, which is dropped. Each is laid as a square of its own after the rest, two triangles over
    // its four corners (one corner's vertex for all the squares that meet there). So every drawn pixel is covered,
    // nothing is laid across a gap, and what was joined before stays as it is. No more of them than a mesh may have
    // vertices for, and none when the points before have passed that already: a large drawing may leave millions out.
    if xs.len() > MAX_VERTICES {
        return None;
    }
    let mut corners: HashMap<(usize, usize), usize> = HashMap::new();
    for i in (0..w * h).filter(|&i| solid[i] != 0 && !covered[i]) {
        let (x, y) = (i % w, i / w);
        let [a, b, c, d] = [(x, y), (x + 1, y), (x + 1, y + 1), (x, y + 1)].map(|at| {
            *corners.entry(at).or_insert_with(|| {
                xs.push(at.0 as f64);
                ys.push(at.1 as f64);
                xs.len() - 1
            })
        });
        kept.extend([a, b, c, a, c, d]);
        if xs.len() > MAX_VERTICES {
            return None;
        }
    }
    if !corners.is_empty() {
        covered = coverage(w, h, &xs, &ys, &kept);
    }
    if kept.is_empty() {
        return None;
    }
    let uncovered = (0..w * h).filter(|&i| solid[i] != 0 && !covered[i]).count();

    // Drop points no triangle uses.
    let mut remap: Vec<Option<usize>> = vec![None; xs.len()];
    let mut count = 0;
    for &index in &kept {
        if remap[index].is_none() {
            remap[index] = Some(count);
            count += 1;
        }
    }
    let mut rest = vec![[0f32; 2]; count];
    let mut local = vec![[0f32; 2]; count];
    for (i, j) in remap.iter().enumerate() {
        let Some(j) = *j else { continue };
        let (u, v) = (xs[i] / w as f64, ys[i] / h as f64);
        local[j] = [u as f32, v as f32];
        rest[j] = [(rect_x + u * rect_w) as f32, (rect_y + v * rect_h) as f32];
    }
    let indices = kept.iter().map(|&index| remap[index].unwrap_or(0) as u16).collect();
    Some(GarmentMesh { rest, local, indices, stroke, uncovered, drawn })
}

/// A layer's pixels as the web reads them (`readLayerPixels`): drawn on a canvas, which keeps them premultiplied in
/// bytes, and read back straight, so the colour of a pixel not fully opaque comes back rounded twice.
pub(crate) fn as_read(mut art: Art) -> Art {
    crate::package::premultiply(&mut art.pixels);
    art.pixels = crate::arm3d::canvas::image_data(&art.pixels);
    art
}

/// The even cell a garment's lattice is as far apart as, in canvas px (`evenLayerCell` as a top's: a standing
/// figure's skirt is meshed as finely as her top). From her face's width or her canvas's as the package gives them, in
/// doubles: a width of no whole number kept in singles first would lay every point a hair off the web's.
fn even_cell(playback: &Playback, layer: &Layer) -> f64 {
    let scale = if playback.anchors.ground_y.is_some() { playback.face_width() / crate::mesh::FIGURE_TORSO_FACE_WIDTH } else { playback.canvas_width() / 768.0 };
    (if layer.phys.as_deref().is_some_and(|phys| !phys.is_empty()) { 30.0 } else { 42.0 }) * scale.max(0.6)
}

/// Every garment meshed along its drawing, by its place among her layers, from its own pixels as bound
/// (`garmentBinding`): not a piece the player cut out of a layer itself, nor one with strands, nor one other lines are
/// laid through (a collar's contact), nor one whose drawing cannot be meshed so or would be left with pixels no
/// triangle covers. `Mesh::build` lays them, while her garments together stay within `VERTEX_BUDGET`. One whose
/// collar `collar::plain` repainted (`plained`) is read as repainted, as the web keeps it (`bindingPixels`): that drawing
/// was made from the garment as read, so it is not read back again.
pub(crate) fn bind_all(playback: &Playback, pixels: &Pixels, plained: &[usize]) -> Vec<(usize, GarmentMesh)> {
    playback
        .layers
        .iter()
        .enumerate()
        .filter(|(index, layer)| {
            ROLES.contains(&layer.role.as_str())
                && layer.drawable()
                && layer.cut.is_none()
                && layer.strands.is_empty()
                && !playback.collar_contacts.iter().any(|(i, contact)| i == index && !(contact.grid_x.is_empty() && contact.grid_y.is_empty()))
        })
        .filter_map(|(index, layer)| {
            let image = pixels.layer(layer)?;
            let image = if plained.contains(&index) { image } else { as_read(image) };
            let mesh = build(&image, layer.rect(), &Options::of(even_cell(playback, layer)))?;
            (mesh.uncovered == 0).then_some((index, mesh))
        })
        .collect()
}

/// Each point's unit normal pointing into the mask.
fn inward_normals(points: &[Point], mask: &[u8], w: usize, h: usize) -> Vec<Point> {
    let n = points.len();
    let at = |x: f64, y: f64| {
        let (px, py) = (x.floor(), y.floor());
        px >= 0.0 && py >= 0.0 && px < w as f64 && py < h as f64 && mask[py as usize * w + px as usize] == 1
    };
    (0..n)
        .map(|i| {
            let [ax, ay] = points[(i + n - 1) % n];
            let [cx, cy] = points[(i + 1) % n];
            let (mut tx, mut ty) = (cx - ax, cy - ay);
            let length = Some(js_hypot(tx, ty)).filter(|&l| l != 0.0 && !l.is_nan()).unwrap_or(1.0);
            tx /= length;
            ty /= length;
            let (mut nx, mut ny) = (-ty, tx);
            let [px, py] = points[i];
            // Whichever side the mask is on, a couple of px off the outline.
            let votes: i32 = [1.5, 3.0, 5.0].iter().map(|&step| at(px + nx * step, py + ny * step) as i32 - at(px - nx * step, py - ny * step) as i32).sum();
            if votes < 0 {
                (nx, ny) = (-nx, -ny);
            }
            [nx, ny]
        })
        .collect()
}

/// How wide the drawn line is at an outline point: walking in, the run of drawn pixels much darker than the fill
/// beyond them. None where no such run is found (a garment drawn without a dark line there, or too thin to tell).
fn dark_run(image: &Art, solid: &[u8], [px, py]: Point, [nx, ny]: Point, margin: f64) -> Option<usize> {
    let (w, h, pixels) = (image.width, image.height, &image.pixels);
    // Luminance at each step in; not a number off the drawing.
    let lum: Vec<f64> = (0..=STROKE_LOOK)
        .map(|t| {
            let x = (px + nx * (margin + t as f64)).floor();
            let y = (py + ny * (margin + t as f64)).floor();
            // (A point that is no number is off the drawing too.)
            if !(x >= 0.0 && y >= 0.0 && x < w as f64 && y < h as f64) || solid[y as usize * w + x as usize] == 0 {
                return f64::NAN;
            }
            let i = (y as usize * w + x as usize) * 4;
            0.299 * pixels[i] as f64 + 0.587 * pixels[i + 1] as f64 + 0.114 * pixels[i + 2] as f64
        })
        .collect();
    let mut tail: Vec<f64> = lum[STROKE_LOOK - 6..].iter().copied().filter(|l| l.is_finite()).collect();
    if tail.len() < 3 {
        return None;
    }
    tail.sort_by(f64::total_cmp);
    let fill = tail[tail.len() >> 1];
    let mut start = None;
    for (t, &l) in lum.iter().enumerate() {
        if !l.is_finite() {
            continue;
        }
        if l < fill * 0.65 {
            start = Some(t);
            break;
        }
        if t > 6 {
            return None;
        }
    }
    let start = start?;
    let mut end = start;
    while end + 1 < lum.len() && lum[end + 1].is_finite() && lum[end + 1] < fill * 0.65 {
        end += 1;
    }
    let run = end - start + 1;
    (run as f64 <= MAX_STROKE).then_some(start + run)
}

/// Delaunay triangulation (Bowyer–Watson), deterministic: points are nudged by a fixed sub-pixel pattern so that
/// lattice points on one circle do not tie. Triangles as index triples.
pub(crate) fn delaunay(xs: &[f64], ys: &[f64]) -> Vec<usize> {
    let n = xs.len();
    let mut px = vec![0.0f64; n + 3];
    let mut py = vec![0.0f64; n + 3];
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    for i in 0..n {
        // A fixed nudge per point, 1e-4 px at most (`Math.imul`: the product's low 32 bits).
        let hash = (i as u32).wrapping_add(1).wrapping_mul(2_654_435_761);
        px[i] = xs[i] + ((hash & 0xFFFF) as f64 / 65535.0 - 0.5) * 2e-4;
        py[i] = ys[i] + ((hash >> 16) as f64 / 65535.0 - 0.5) * 2e-4;
        min_x = min_x.min(px[i]);
        min_y = min_y.min(py[i]);
        max_x = max_x.max(px[i]);
        max_y = max_y.max(py[i]);
    }
    let span = (max_x - min_x).max(max_y - min_y).max(1.0);
    let mid_x = (min_x + max_x) / 2.0;
    let mid_y = (min_y + max_y) / 2.0;
    px[n] = mid_x - 20.0 * span;
    py[n] = mid_y - span;
    px[n + 1] = mid_x;
    py[n + 1] = mid_y + 20.0 * span;
    px[n + 2] = mid_x + 20.0 * span;
    py[n + 2] = mid_y - span;

    // A triangle's circle: its centre and its radius squared.
    let circle = |a: usize, b: usize, c: usize| -> [f64; 3] {
        let (ax, ay, bx, by, cx, cy) = (px[a], py[a], px[b], py[b], px[c], py[c]);
        let d = 2.0 * (ax * (by - cy) + bx * (cy - ay) + cx * (ay - by));
        if d.abs() < 1e-18 {
            return [mid_x, mid_y, f64::INFINITY];
        }
        let a2 = ax * ax + ay * ay;
        let b2 = bx * bx + by * by;
        let c2 = cx * cx + cy * cy;
        let ux = (a2 * (by - cy) + b2 * (cy - ay) + c2 * (ay - by)) / d;
        let uy = (a2 * (cx - bx) + b2 * (ax - cx) + c2 * (bx - ax)) / d;
        [ux, uy, (ax - ux) * (ax - ux) + (ay - uy) * (ay - uy)]
    };
    // Each triangle: its corners and its circle.
    let mut triangles: Vec<([usize; 3], [f64; 3])> = vec![([n, n + 1, n + 2], circle(n, n + 1, n + 2))];
    // Insert in a spread order (by a fixed shuffle), which keeps the bad cavity small.
    let mut order: Vec<usize> = (0..n).collect();
    for i in (1..n).rev() {
        let j = (i as u32).wrapping_add(7).wrapping_mul(2_246_822_519) as usize % (i + 1);
        order.swap(i, j);
    }
    let mut keep: Vec<([usize; 3], [f64; 3])> = Vec::new();
    // The edges of the triangles a point takes out, in the order met, and how many of them each is of.
    let mut edges: Vec<(usize, usize, u32)> = Vec::new();
    let mut seen: HashMap<(usize, usize), usize> = HashMap::new();
    for &p in &order {
        let (x, y) = (px[p], py[p]);
        keep.clear();
        edges.clear();
        seen.clear();
        for &(corners, [ccx, ccy, r2]) in &triangles {
            let (dx, dy) = (x - ccx, y - ccy);
            if dx * dx + dy * dy < r2 {
                let [a, b, c] = corners;
                for (u, v) in [(a, b), (b, c), (c, a)] {
                    match seen.get(&(u.min(v), u.max(v))) {
                        Some(&at) => edges[at].2 += 1,
                        None => {
                            seen.insert((u.min(v), u.max(v)), edges.len());
                            edges.push((u, v, 1));
                        }
                    }
                }
            } else {
                keep.push((corners, [ccx, ccy, r2]));
            }
        }
        for &(u, v, times) in &edges {
            if times == 1 {
                keep.push(([u, v, p], circle(u, v, p)));
            }
        }
        std::mem::swap(&mut triangles, &mut keep);
    }
    triangles.iter().filter(|(corners, _)| corners.iter().all(|&i| i < n)).flat_map(|(corners, _)| *corners).collect()
}

/// Which pixels' centres some triangle covers.
fn coverage(w: usize, h: usize, xs: &[f64], ys: &[f64], triangles: &[usize]) -> Vec<bool> {
    let mut covered = vec![false; w * h];
    for t in triangles.chunks(3) {
        let (a, b, c) = (t[0], t[1], t[2]);
        let x0 = ((xs[a].min(xs[b]).min(xs[c]) - 0.5).floor().max(0.0)) as i64;
        let x1 = (xs[a].max(xs[b]).max(xs[c]).ceil().min(w as f64 - 1.0)) as i64;
        let y0 = ((ys[a].min(ys[b]).min(ys[c]) - 0.5).floor().max(0.0)) as i64;
        let y1 = (ys[a].max(ys[b]).max(ys[c]).ceil().min(h as f64 - 1.0)) as i64;
        let det = (ys[b] - ys[c]) * (xs[a] - xs[c]) + (xs[c] - xs[b]) * (ys[a] - ys[c]);
        if det.abs() < 1e-12 {
            continue;
        }
        for y in y0..=y1 {
            for x in x0..=x1 {
                let (cx, cy) = (x as f64 + 0.5, y as f64 + 0.5);
                let u = ((ys[b] - ys[c]) * (cx - xs[c]) + (xs[c] - xs[b]) * (cy - ys[c])) / det;
                let v = ((ys[c] - ys[a]) * (cx - xs[c]) + (xs[a] - xs[c]) * (cy - ys[c])) / det;
                if u >= -1e-6 && v >= -1e-6 && 1.0 - u - v >= -1e-6 {
                    covered[y as usize * w + x as usize] = true;
                }
            }
        }
    }
    covered
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;
    use crate::frame::FigureCore;
    use crate::mesh::Mesh;
    use crate::package::{Atlas, Playback, Rig};
    use crate::tests_support::{base64, garment_figure as package, garment_oracle as oracle, layer_json, manifest_of, numbers};

    /// A painted drawing the oracle carries (`png`), straight.
    fn drawing(case: &Value) -> Art {
        let (width, height, pixels) = Atlas::straight(&base64(case["png"].as_str().unwrap())).unwrap();
        Art { width: width as usize, height: height as usize, pixels }
    }

    fn rect(case: &Value) -> [f64; 4] {
        let rect = numbers(&case["rect"]);
        [rect[0], rect[1], rect[2], rect[3]]
    }

    fn options(case: &Value) -> Options {
        let given = &case["options"];
        let own = Options::of(given["cell"].as_f64().unwrap());
        Options {
            edge: given["edge"].as_f64(),
            alpha: given["alpha"].as_f64().unwrap_or(own.alpha),
            margin: given["margin"].as_f64().unwrap_or(own.margin),
            stroke_ring: given["strokeRing"].as_bool().unwrap_or(own.stroke_ring),
            ..own
        }
    }

    fn case(oracle: &Value, name: &str) -> Value {
        oracle["meshes"].as_array().unwrap().iter().find(|c| c["name"] == name).unwrap_or_else(|| panic!("{name}")).clone()
    }

    /// A C-shaped garment with a 3 px dark outline, cut at the layer's bottom edge (garmentMesh.test.ts's), on a
    /// rectangle twice its size.
    fn c_shape() -> (Art, [f64; 4]) {
        let c = case(&oracle(), "c");
        (drawing(&c), rect(&c))
    }

    fn pairs(v: &Value) -> Vec<[f32; 2]> {
        numbers(v).chunks(2).map(|p| [p[0] as f32, p[1] as f32]).collect()
    }

    #[test]
    fn a_garment_mesh_covers_every_drawn_pixel_and_keeps_off_the_gaps() {
        let (image, rect) = c_shape();
        let mesh = build(&image, rect, &Options::of(40.0)).unwrap();
        assert_eq!(mesh.uncovered, 0);
        // Nothing in the hole in the middle, nor in the C's opening.
        for t in mesh.indices.chunks(3) {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| mesh.local[i as usize]);
            let u = (a[0] as f64 + b[0] as f64 + c[0] as f64) / 3.0 * 200.0;
            let v = (a[1] as f64 + b[1] as f64 + c[1] as f64) / 3.0 * 200.0;
            assert!((u - 100.0).hypot(v - 100.0) > 34.0 || v >= 148.0, "triangle in the hole at {u}, {v}");
            assert!(!(u > 130.0 && (v - 100.0).abs() < 18.0), "triangle across the opening at {u}, {v}");
        }
    }

    #[test]
    fn a_garment_cut_at_its_layer_edge_has_vertices_exactly_on_that_edge() {
        let (image, rect) = c_shape();
        let mesh = build(&image, rect, &Options::of(40.0)).unwrap();
        let bottom = (rect[1] + rect[3]) as f32;
        assert!(mesh.rest.iter().all(|p| p[1] <= bottom + 1e-3));
        assert!(mesh.rest.iter().filter(|p| (p[1] - bottom).abs() < 0.5).count() >= 2);
        assert!(mesh.rest.iter().any(|p| p[1] == bottom));
    }

    #[test]
    fn the_second_ring_lies_inside_the_drawn_line() {
        let (image, rect) = c_shape();
        let mesh = build(&image, rect, &Options::of(40.0)).unwrap();
        // A 3 px line two px in from the outline ring: the ring is about 2 + 3 + 1 px in.
        assert!(mesh.stroke >= 5.0 && mesh.stroke <= 8.0, "stroke {}", mesh.stroke);
        let without = build(&image, rect, &Options { stroke_ring: false, ..Options::of(40.0) }).unwrap();
        assert_eq!(without.stroke, 0.0);
        assert!(without.rest.len() < mesh.rest.len());
    }

    #[test]
    fn an_empty_layer_has_no_garment_mesh() {
        let clear = Art { width: 10, height: 10, pixels: vec![0; 400] };
        assert_eq!(build(&clear, [300.0, 400.0, 400.0, 400.0], &Options::of(40.0)), None);
        // Nor has one a layer a pixel across, or a rectangle of no size.
        let (image, rect) = c_shape();
        assert_eq!(build(&Art { width: 1, height: 4, pixels: vec![255; 16] }, rect, &Options::of(40.0)), None);
        assert_eq!(build(&image, [0.0, 0.0, 0.0, 400.0], &Options::of(40.0)), None);
    }

    #[test]
    fn delaunay_triangulates_a_square_lattice_into_twice_as_many_triangles_as_cells_none_overlapping() {
        let (mut xs, mut ys) = (Vec::new(), Vec::new());
        for y in 0..=4 {
            for x in 0..=4 {
                xs.push(x as f64 * 10.0);
                ys.push(y as f64 * 10.0);
            }
        }
        let triangles = delaunay(&xs, &ys);
        assert_eq!(triangles.len() / 3, 32);
        let area: f64 = triangles.chunks(3).map(|t| ((xs[t[1]] - xs[t[0]]) * (ys[t[2]] - ys[t[0]]) - (xs[t[2]] - xs[t[0]]) * (ys[t[1]] - ys[t[0]])).abs() / 2.0).sum();
        assert!((area - 1600.0).abs() < 1e-6);
    }

    #[test]
    fn points_are_joined_into_the_triangles_the_typescript_player_joins_them_into() {
        // The same triangles in the same order, each from the same corner on: a garment's vertices are numbered as
        // its triangles first come to them.
        let oracle = oracle();
        let d = &oracle["delaunay"];
        let (xs, ys) = (numbers(&d["xs"]), numbers(&d["ys"]));
        let expected: Vec<usize> = numbers(&d["triangles"]).iter().map(|&i| i as usize).collect();
        assert!(xs.len() > 100 && expected.len() > 600);
        assert_eq!(delaunay(&xs, &ys), expected);
    }

    #[test]
    fn a_drawing_is_meshed_into_the_vertices_and_triangles_the_typescript_player_meshes_it_into() {
        let oracle = oracle();
        let cases = oracle["meshes"].as_array().unwrap();
        let (mut meshed, mut ringed, mut plain) = (0, 0, 0);
        for case in cases {
            let name = case["name"].as_str().unwrap();
            let ours = build(&drawing(case), rect(case), &options(case));
            let expected = &case["mesh"];
            if expected.is_null() {
                assert_eq!(ours, None, "{name}");
                continue;
            }
            let ours = ours.unwrap_or_else(|| panic!("{name}: no mesh"));
            assert_eq!((ours.drawn, ours.uncovered), (expected["drawn"].as_u64().unwrap() as usize, expected["uncovered"].as_u64().unwrap() as usize), "{name}");
            assert_eq!(ours.stroke.to_bits(), expected["stroke"].as_f64().unwrap().to_bits(), "{name}: second ring {} in", ours.stroke);
            assert_eq!(ours.indices, numbers(&expected["indices"]).iter().map(|&i| i as u16).collect::<Vec<_>>(), "{name}: triangles");
            // To the bit: an `f32` is its own number in JSON.
            assert_eq!(ours.local, pairs(&expected["local"]), "{name}: over the layer");
            assert_eq!(ours.rest, pairs(&expected["rest"]), "{name}: on the canvas");
            meshed += 1;
            ringed += (ours.stroke > 0.0) as usize;
            plain += (ours.stroke == 0.0) as usize;
        }
        assert!(meshed >= 14 && ringed >= 7 && plain >= 7 && cases.len() >= meshed + 2, "{meshed} {ringed} {plain}");
    }

    /// A figure of the oracle's, by name.
    fn figure(oracle: &Value, name: &str) -> Value {
        oracle["figures"].as_array().unwrap().iter().find(|f| f["name"] == name).unwrap_or_else(|| panic!("{name}")).clone()
    }

    /// A layer's vertices at rest and its triangles as drawn, counted from its first vertex.
    fn bound(mesh: &Mesh, layer: usize) -> (Vec<[f32; 2]>, Vec<u32>) {
        let range = mesh.ranges[layer].clone().unwrap();
        let span = mesh.spans[layer].clone();
        (mesh.rest[range.clone()].to_vec(), mesh.indices[span.start as usize..span.end as usize].iter().map(|i| i - range.start as u32).collect())
    }

    #[test]
    fn a_packages_garments_are_bound_as_the_typescript_player_binds_them() {
        // rust/fixtures/garment-oracle.json `figures`: the TypeScript player on the packages in the repository. The
        // test figure's top, repainted plain where it lies behind her neck (`collar::plain`), is left with one pixel
        // at the layer's edge for a square of its own; as a skirt it is not repainted, nor is the bake figure's top,
        // which her neck does not reach. The bake figure's top swaying by a strand keeps its even cells alone.
        //
        // And packages changed, each for something the cell a garment's points are as far apart as, or its pixels,
        // are read by: the bake figure standing, her face's edges of no whole number, her top swaying (her face's
        // width in doubles, and the finer cell of a garment that sways); on a canvas of no whole width (her canvas's
        // width in doubles); the test figure's skirt a faint veil on a rectangle of no whole numbers (its pixels as a
        // canvas gives them back, which tell no drawn line here; its rectangle in doubles).
        let oracle = oracle();
        let figures = oracle["figures"].as_array().unwrap();
        assert_eq!(figures.iter().map(|f| f["name"].as_str().unwrap()).collect::<Vec<_>>(), ["test-figure", "test-figure-skirt", "bake-figure", "bake-figure-standing", "bake-figure-wide", "test-figure-veil", "bake-figure-stranded"]);
        for figure in figures {
            let name = figure["name"].as_str().unwrap();
            let (manifest, atlas) = package(figure);
            let rig = Rig::read(&manifest, &atlas).unwrap();
            let mesh = Mesh::build(&rig.playback).unwrap();
            let garments = figure["garments"].as_array().unwrap();
            assert_eq!(garments.len(), 1, "{name}");
            for garment in garments {
                let layer = rig.playback.layers.iter().position(|l| l.name == garment["name"].as_str().unwrap()).unwrap();
                let (rest, triangles) = bound(&mesh, layer);
                let expected = pairs(&garment["rest"]);
                let along = rig.playback.garments.iter().find(|(i, _)| *i == layer).map(|(_, g)| g);
                assert_eq!(along.is_some(), name != "bake-figure-stranded", "{name}");
                assert_eq!(rest.len(), expected.len(), "{name}: vertices");
                assert_eq!(triangles, numbers(&garment["indices"]).iter().map(|&i| i as u32).collect::<Vec<_>>(), "{name}: triangles");
                // Its vertices along its drawing to the bit; its even cells too, unless its rectangle is of no whole
                // numbers: `Mesh::build` lays the cells of every layer from its rectangle in singles, the last place
                // of a single off the web's there.
                let drawn = along.map_or(0, |g| g.rest.len());
                assert_eq!(rest[..drawn], expected[..drawn], "{name}: along its drawing, to the bit");
                let source = &rig.playback.layers[layer];
                if source.rect().iter().all(|v| *v == (*v as f32) as f64) {
                    assert_eq!(rest[drawn..], expected[drawn..], "{name}: its even cells, to the bit");
                } else {
                    assert_eq!(name, "test-figure-veil");
                    assert!(drawn > 0 && rest[drawn..].iter().zip(&expected[drawn..]).all(|(a, b)| (a[0] - b[0]).abs() < 1e-4 && (a[1] - b[1]).abs() < 1e-4), "{name}: its even cells");
                }
                // Its even cells follow its vertices along its drawing, and are what rides it finds its place on.
                match (along, &mesh.hosts[layer]) {
                    (Some(along), Some(host)) => {
                        let range = mesh.ranges[layer].clone().unwrap();
                        assert_eq!(host.vertices, range.start + along.rest.len()..range.end);
                        assert_eq!(mesh.ridden_vertices(layer), Some(host.vertices.clone()));
                        assert_eq!(mesh.grids[layer], [0, 0]);
                        let ridden = mesh.ridden(layer);
                        assert!(!ridden.is_empty() && ridden.iter().all(|&i| host.vertices.contains(&(i as usize))));
                        let cells: std::collections::BTreeSet<u32> = ridden.iter().copied().collect();
                        assert_eq!(cells.len(), host.vertices.len());
                        assert!(triangles.iter().all(|&i| (i as usize) < along.rest.len()));
                    }
                    (None, None) => {
                        assert_eq!(mesh.ridden(layer).len(), triangles.len());
                        assert_eq!(mesh.ridden_vertices(layer), mesh.ranges[layer].clone());
                        assert_ne!(mesh.grids[layer], [0, 0]);
                    }
                    other => panic!("{name}: {other:?}"),
                }
            }
        }
    }

    #[test]
    fn a_top_along_its_drawing_goes_with_her_chest_at_each_of_its_vertices() {
        // Her rig's skin weights (`chest::WeightField`) are sampled where each vertex of her top rests
        // (`samplePlaybackChestWeights` over the binding's vertices): those along its drawing and its even cells'
        // after them alike. Here her rig skins her top to her chest by how far down the canvas a point is.
        let (manifest, atlas) = package(&figure(&oracle(), "bake-figure"));
        let mut manifest: Value = serde_json::from_slice(&manifest).unwrap();
        let vertex = |x: f64, y: f64| json!({"position": {"x": x, "y": y}, "joints": [1, 0], "weights": [y / 2.0, 1.0 - y / 2.0]});
        manifest["bones"] = json!([{"id": "root"}, {"id": "a25d-chest"}]);
        manifest["parts"] = json!([{"id": "a25d-topwear", "vertices": [vertex(0.0, 0.0), vertex(1.0, 0.0), vertex(0.0, 2.0), vertex(1.0, 2.0)]}]);
        let rig = Rig::read(&serde_json::to_vec(&manifest).unwrap(), &atlas).unwrap();
        let mesh = Mesh::build(&rig.playback).unwrap();
        let top = rig.playback.layers.iter().position(|l| l.role == "topwear").unwrap();
        let (range, host) = (mesh.ranges[top].clone().unwrap(), mesh.hosts[top].clone().expect("her top along its drawing"));
        let figure = crate::face::Figure::new(&rig.playback, &mesh);
        let weights = figure.chest_skin(top).expect("her top takes her rig's weights");
        assert_eq!(weights.len(), range.len());
        assert!(host.vertices.start > range.start && host.vertices.end == range.end);
        let width = rig.playback.pixel_canvas.width as f64;
        let (mut along, mut cells) = (std::collections::BTreeSet::new(), 0);
        for (at, weight) in range.clone().zip(weights) {
            let own = (mesh.rest[at][1] as f64 / width / 2.0).clamp(0.0, 1.0);
            assert!((*weight as f64 - own).abs() < 1e-5, "vertex {at} at {:?}: {weight} for {own}", mesh.rest[at]);
            if at < host.vertices.start {
                along.insert(weight.to_bits());
            } else {
                cells += 1;
            }
        }
        // (The vertices along her drawing are not on her cells' rows: each has a weight of its own.)
        assert!(along.len() > 50 && cells == host.vertices.len(), "{} {cells}", along.len());
    }

    #[test]
    fn a_packages_garments_and_what_rides_them_move_as_the_typescript_player_moves_them() {
        // The same figures driven through a turn of her torso, a lean, a rise and a pitch, breathing: her garment's
        // vertices along its drawing, its even cells after them, and what finds its place on those (her neck, a
        // necklace and the gem cut from it), each where the TypeScript player draws it.
        const PLACE: f32 = 1e-3;
        let oracle = oracle();
        // (The others are bound only.)
        let driven: Vec<&Value> = oracle["figures"].as_array().unwrap().iter().filter(|f| !f["frames"].as_array().unwrap().is_empty()).collect();
        assert_eq!(driven.len(), 3);
        for figure in driven {
            let name = figure["name"].as_str().unwrap();
            let (manifest, atlas) = package(figure);
            let mut core = FigureCore::read(&manifest, &atlas).unwrap();
            for (switch, on) in figure["switches"].as_object().unwrap() {
                // The switches it does not read are the host's to play, and off here.
                assert!(core.set_switch(switch, on.as_bool().unwrap()) || !on.as_bool().unwrap(), "{switch}");
            }
            let dt = figure["dt"].as_f64().unwrap();
            let samples = figure["samples"].as_array().unwrap();
            let (mut next, mut worst, mut compared) = (0, 0.0f32, 0);
            for (index, driven) in figure["frames"].as_array().unwrap().iter().enumerate() {
                core.rest();
                for (key, value) in driven.as_object().unwrap() {
                    assert!(core.set(key, value.as_f64().unwrap() as f32), "{key}");
                }
                let frame = core.step(dt);
                let Some(sample) = samples.get(next).filter(|s| s["frame"].as_u64() == Some(index as u64)) else { continue };
                next += 1;
                for seen in sample["layers"].as_array().unwrap() {
                    let layer = seen["name"].as_str().unwrap();
                    // A layer not drawn is not placed anew by the TypeScript stage: where it stands does not show.
                    if seen["opacity"].as_f64().unwrap() == 0.0 {
                        continue;
                    }
                    let info = core.layout().layers.iter().find(|l| l.name == layer).unwrap_or_else(|| panic!("{name}: no {layer}"));
                    let points = numbers(&seen["drawn"]);
                    let range = info.vertices.clone().unwrap_or(0..0);
                    assert_eq!(points.len() / 2, range.len(), "{name} frame {index} {layer}: vertex count");
                    for (k, at) in range.enumerate() {
                        let [x, y] = frame.positions[at];
                        let error = (x - points[2 * k] as f32).abs().max((y - points[2 * k + 1] as f32).abs());
                        worst = worst.max(error);
                        assert!(error < PLACE, "{name} frame {index} {layer} vertex {k}: ({x}, {y}) for ({}, {})", points[2 * k], points[2 * k + 1]);
                    }
                    compared += 1;
                }
            }
            assert_eq!(next, samples.len(), "{name}: every sample reached");
            assert!(compared >= 2 * samples.len(), "{name}");
            eprintln!("{name}: worst place {worst} px over {compared} layers");
        }
    }

    /// A figure of `count` skirts, one over the other, each with a mesh along its drawing of `vertices` vertices.
    fn skirts(count: usize, vertices: usize) -> Playback {
        let layers = (0..count).map(|i| layer_json(&json!({"name": format!("skirt-{i}"), "role": "bottomwear", "group": "body", "side": null, "fade": null, "x": 20, "y": 250, "w": 200, "h": 100}))).collect();
        let mut playback = Playback::read(&manifest_of(layers)).unwrap();
        let along = GarmentMesh { rest: vec![[30.0, 260.0]; vertices], local: vec![[0.05, 0.1]; vertices], indices: vec![0, 1, 2], stroke: 0.0, uncovered: 0, drawn: 1 };
        playback.garments = (0..count).map(|i| (i, along.clone())).collect();
        playback
    }

    #[test]
    fn garments_are_meshed_along_their_drawings_while_they_stay_within_their_vertices() {
        // Ten garments of 5 999 vertices leave no room for one more of up to `MAX_VERTICES`: the eleventh keeps its
        // even cells alone (`garmentPixelsOf`).
        let mesh = Mesh::build(&skirts(11, 5999)).unwrap();
        assert_eq!(mesh.hosts.iter().map(Option::is_some).collect::<Vec<_>>(), [vec![true; 10], vec![false]].concat());
        assert_eq!(mesh.ranges[9].clone().unwrap().len() - mesh.ranges[10].clone().unwrap().len(), 5999);
        // Of garments a little smaller the eleventh still has room.
        assert!(Mesh::build(&skirts(11, 5900)).unwrap().hosts.iter().all(Option::is_some));
        // With its even cells a garment stays within a layer's vertices, or keeps them alone.
        let cells = Mesh::build(&skirts(1, 3)).unwrap().hosts[0].clone().unwrap().vertices.len();
        assert!(Mesh::build(&skirts(1, LAYER_VERTICES - cells)).unwrap().hosts[0].is_some());
        assert!(Mesh::build(&skirts(1, LAYER_VERTICES - cells + 1)).unwrap().hosts[0].is_none());
        // Room for one more is room for `MAX_VERTICES` more, to the vertex: after 59 535 there is, after 59 536 not.
        let sized = |last: usize| {
            let mut playback = skirts(11, 6000);
            let tenth = &mut playback.garments[9].1;
            tenth.rest.truncate(last);
            tenth.local.truncate(last);
            Mesh::build(&playback).unwrap().hosts[10].is_some()
        };
        assert_eq!(9 * 6000 + 5535 + MAX_VERTICES, VERTEX_BUDGET);
        assert!(sized(5535) && !sized(5536));
    }

    #[test]
    fn a_garment_with_strands_or_cut_out_of_a_layer_keeps_its_even_cells() {
        // (`garmentBinding`: nothing is meshed along its drawing that sways by strands, or that the player cut out of
        // a layer itself.) The bake figure's top, read from her atlas as it is.
        let (manifest, atlas) = package(&figure(&oracle(), "bake-figure"));
        let playback = Playback::read(&manifest).unwrap();
        let (width, height, rgba) = Atlas::straight(&atlas).unwrap();
        let pixels = Pixels::new(width as usize, height as usize, rgba);
        let top = playback.layers.iter().position(|l| l.role == "topwear").unwrap();
        let bound = |playback: &Playback| bind_all(playback, &pixels, &[]).iter().map(|(layer, mesh)| (*layer, mesh.rest.len() > 100)).collect::<Vec<_>>();
        assert_eq!(bound(&playback), [(top, true)]);
        let mut stranded = playback.clone();
        stranded.layers[top].strands = vec![crate::package::Strand { x: 450.0, root_y: 520.0, tip_y: 1200.0 }];
        assert_eq!(bound(&stranded), []);
        let mut cut = playback.clone();
        cut.layers[top].cut = Some(crate::package::Cut { from: "neck".into(), anchor: [450.0, 520.0] });
        assert_eq!(bound(&cut), []);
    }

    #[test]
    fn a_garment_whose_collar_was_plained_is_meshed_from_that_drawing_as_made_not_read_back_again() {
        // A skirt of grey 98 drawn round with a 3 px line of grey 64 at alpha 129. Read back from a canvas the line is
        // grey 63, below 0.65 of its fill (63.7): a drawn line, the second ring laid inside it. As drawn it is not one.
        let (w, h) = (80, 60);
        let mut pixels = vec![0u8; w * h * 4];
        for y in 5..55 {
            for x in 5..75 {
                let line = !(8..72).contains(&x) || !(8..52).contains(&y);
                pixels[(y * w + x) * 4..][..4].copy_from_slice(if line { &[64, 64, 64, 129] } else { &[98, 98, 98, 255] });
            }
        }
        let art = Art { width: w, height: h, pixels };
        assert_eq!(as_read(art.clone()).pixels[(5 * w + 5) * 4..][..4], [63, 63, 63, 129]);
        let layers = vec![layer_json(&json!({"name": "skirt", "role": "bottomwear", "group": "body", "side": null, "fade": null, "x": 20, "y": 250, "w": 80, "h": 60}))];
        let playback = Playback::read(&manifest_of(layers)).unwrap();
        let options = Options::of(even_cell(&playback, &playback.layers[0]));
        let (read, drawn) = (build(&as_read(art.clone()), playback.layers[0].rect(), &options).unwrap(), build(&art, playback.layers[0].rect(), &options).unwrap());
        assert!(read.stroke > 0.0 && drawn.stroke == 0.0, "{} {}", read.stroke, drawn.stroke);
        // A garment is meshed from its pixels as the web reads them; one whose collar `collar::plain` repainted, from
        // that drawing as it was made (`plainHiddenCollars` reads the garment so, and the web keeps what it gives).
        let mut atlas = Pixels::new(256, 256, vec![0; 256 * 256 * 4]);
        atlas.repaint(&playback.layers[0], art);
        assert_eq!(bind_all(&playback, &atlas, &[]), [(0, read)]);
        assert_eq!(bind_all(&playback, &atlas, &[0]), [(0, drawn)]);
    }

    #[test]
    fn a_garments_cell_is_finer_where_it_sways_and_as_her_face_or_her_canvas_is_wide_in_doubles() {
        // (`evenLayerCell` as a top's.) A bust's by her canvas's width over 768, a standing figure's by her face's
        // over 310, neither under 0.6; 42 px at 1, 30 for a garment that sways.
        let read = |edit: Value| {
            let mut manifest: Value = serde_json::from_slice(&manifest_of(vec![layer_json(&json!({"name": "top", "role": "topwear", "group": "body", "side": null, "fade": null, "x": 20, "y": 250, "w": 200, "h": 100}))])).unwrap();
            for (key, value) in edit.as_object().unwrap() {
                manifest["anime25dPlayback"][key] = value.clone();
            }
            Playback::read(&serde_json::to_vec(&manifest).unwrap()).unwrap()
        };
        let face = |x0: f64, x1: f64, ground: Value| json!({"bodyPivot": {"x": 150, "y": 400}, "neckPivot": {"x": 150, "y": 220}, "neckBottom": 240, "faceScale": 1, "groundY": ground, "face": {"x0": x0, "x1": x1, "y0": 60, "y1": 200}});
        let bust = read(json!({"pixelCanvas": {"width": 1000.3, "height": 400}}));
        assert_eq!(even_cell(&bust, &bust.layers[0]).to_bits(), (42.0 * (1000.3f64 / 768.0)).to_bits());
        assert_ne!(even_cell(&bust, &bust.layers[0]).to_bits(), (42.0 * (1000.3f32 as f64 / 768.0)).to_bits());
        let mut swaying = bust.layers[0].clone();
        swaying.phys = Some("hair".into());
        assert_eq!(even_cell(&bust, &swaying).to_bits(), (30.0 * (1000.3f64 / 768.0)).to_bits());
        // A canvas resized since it was read is read as it is now.
        let mut resized = bust.clone();
        resized.pixel_canvas.width = 1536.0;
        assert_eq!(even_cell(&resized, &resized.layers[0]), 84.0);
        assert_eq!(even_cell(&read(json!({})), &bust.layers[0]), 42.0 * 0.6);
        let standing = read(json!({"pixelCanvas": {"width": 1000.3, "height": 400}, "anchors": face(40.3, 420.7, json!(390))}));
        assert_eq!(even_cell(&standing, &standing.layers[0]).to_bits(), (42.0 * ((420.7f64 - 40.3) / 310.0)).to_bits());
        assert_ne!(even_cell(&standing, &standing.layers[0]).to_bits(), (42.0 * ((420.7f32 as f64 - 40.3f32 as f64) / 310.0)).to_bits());
        let mut moved = standing.clone();
        moved.anchors.face.x1 = 660.25;
        assert_eq!(even_cell(&moved, &moved.layers[0]).to_bits(), (42.0 * ((660.25 - 40.3f32 as f64) / 310.0)).to_bits());
        let mut moved = standing.clone();
        moved.anchors.face.x0 = 20.25;
        assert_eq!(even_cell(&moved, &moved.layers[0]).to_bits(), (42.0 * ((420.7f32 as f64 - 20.25) / 310.0)).to_bits());
    }
}
