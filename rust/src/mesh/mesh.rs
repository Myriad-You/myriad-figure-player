//! One grid per layer, as the Mac builds them (`RigLayerMesh`, `RigPreviewRenderer`): uniform
//! for most of her, fine enough for the body to bend and breathe without seams; much finer for
//! the eyes, so the lids can close over them, and for what turns with her head, which turns
//! vertex by vertex; and at least 6 × 4 for the mouths, so they can open and change shape.

use std::ops::Range;

use bytemuck::{Pod, Zeroable};

use crate::own_curve::{clamp, line_at, slope_at};
use crate::own_face::OwnMouth;
use crate::own_mouth::{RIM, upright};
use crate::package::{Eye, Playback, RigError};

/// A layer's grid holds at most this many vertices (the Mac indexes each layer in 16 bits).
const MAX_LAYER_VERTICES: usize = 65_536;
/// `headTurnCell`: what turns with her head is cut this share of her face's width apart, at least
/// 4 pixels.
const HEAD_TURN_CELL: f64 = 0.03;
/// `figureTorsoFaceWidth`, `figureTorsoRoles`: standing, her top and collars are cut by her face's
/// width against this one, not the canvas's.
pub(crate) const FIGURE_TORSO_FACE_WIDTH: f64 = 310.0;
const FIGURE_TORSO_ROLES: [&str; 3] = ["topwear", "collar-front", "collar-back"];
const MAX_VERTICES: usize = 1_000_000;

/// What a vertex keeps for good: where it samples the atlas and which layer it belongs to.
/// Its position is computed every frame (`Mesh::rest` is where it starts).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct Vertex {
    /// Atlas, normalized.
    pub uv: [f32; 2],
    /// Which layer, for its opacity and eye mask.
    pub layer: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Mesh {
    /// Each vertex at rest, in canvas pixels.
    pub rest: Vec<[f32; 2]>,
    pub vertices: Vec<Vertex>,
    /// Every layer in drawing order.
    pub indices: Vec<u32>,
    /// Only the eye whites, for the mask pass.
    pub mask_indices: Vec<u32>,
    /// Each layer's vertices; none for a layer that is not drawn.
    pub ranges: Vec<Option<Range<usize>>>,
    /// Each layer's grid, `[columns, rows]` of cells (`[0, 0]` when not drawn): its vertices are
    /// `rows + 1` rows of `columns + 1`, top row first.
    /// A bare arm lying on her top is cut into the top's triangles instead (`[0, 0]`), and a garment along its
    /// drawing (`[0, 0]`; its even cells are its `hosts`).
    pub grids: Vec<[usize; 2]>,
    /// Each layer's triangles in `indices`.
    pub spans: Vec<Range<u32>>,
    /// The triangles what rides a layer finds its place on, where they are not the ones drawn (`hostIndices`): a
    /// garment meshed along its drawing (`garment_mesh`) keeps its even cells for that.
    pub host_indices: Vec<u32>,
    /// Each such layer's even cells: none for a layer ridden on the triangles it is drawn with.
    pub hosts: Vec<Option<Host>>,
    /// Per layer, how many of its grid's cells, each way, make one of those its hair swings by (`swingCells`): 1 for most.
    pub(crate) swing_cells: Vec<usize>,
    /// Her neck drawn through her front collar's opening instead of its own grid, if she has one.
    pub clip: Option<Clip>,
}

/// A garment's even cells, kept beside the mesh along its drawing: their vertices come after the drawn ones in the
/// layer's range, are moved with them and are not drawn, for what rides the layer (a sleeve, an accessory, the edge a
/// bust is cut at) to find its place on.
#[derive(Debug, Clone, PartialEq)]
pub struct Host {
    pub vertices: Range<usize>,
    /// In `Mesh::host_indices`.
    pub triangles: Range<u32>,
}

/// The opening of her front collar her neck is drawn through (`RigCollarMotion.Clip`): rows of a
/// left and a right point, appended after every layer's, and their triangles after every layer's.
#[derive(Debug, Clone, PartialEq)]
pub struct Clip {
    /// The neck's layer.
    pub layer: usize,
    pub vertices: Range<usize>,
    pub indices: Range<u32>,
}

/// A standing figure's back hair turns with her head as a surface seen from the side: canvas-sized cells, a fifth to a
/// third of her face each, would draw the crown and the long locks as a few straight pieces. So each cell her hair swings by is drawn as
/// several, about this share of her face's width; the swing stays with the cells it had (`Mesh::swing_cells`), whose size
/// its strands' weights and its surface's limits were made for. A layer comes to no more than this many vertices by it, and
/// a cell to no less than a pixel (lines much closer are laid as one). Only where its turn and its nod are both keyed
/// (`turnsAndNodsByKey`): the computed head breaks off at the ball's edge and at its crown, which its hair's own cells pass
/// over and finer ones would show as a crease. (`FIGURE_BACK_HAIR_CELL`, `BACK_HAIR_VERTICES`.)
const FIGURE_BACK_HAIR_CELL: f64 = 0.05;
const BACK_HAIR_VERTICES: usize = 4096;

/// How many cells each way one of `cols` by `rows` is drawn as: `wanted`, or as many as leave a layer of this size within
/// its limits (`backHairCells`).
pub(crate) fn back_hair_cells(cols: usize, rows: usize, [w, h]: [f64; 2], wanted: f64) -> usize {
    let mut cells = (wanted.round() as usize).max(1);
    while cells > 1 {
        let (across, down) = (cols.saturating_mul(cells), rows.saturating_mul(cells));
        if (across + 1).saturating_mul(down + 1) <= BACK_HAIR_VERTICES && w >= across as f64 && h >= down as f64 {
            break;
        }
        cells -= 1;
    }
    cells
}

/// An iris's cells, canvas pixels at a 333-wide face, and how many at most each way.
const IRIS_CELL: f64 = 3.5;
const IRIS_MAX_CELLS: usize = 32;

const MOUTH_FADES: [&str; 7] = ["mouthClose", "mouthOpen", "mouthWide", "mouthRound", "mouthNarrow", "mouthManiac", "mouthSilly"];

/// The place in the atlas of a vertex `u`, `v` across its layer at `[x, y, w, h]` in it (`Playback::uv_rect`): worked out
/// in doubles and kept as singles, as the web's `Float32Array` keeps it. (Read with a LOD bias and anisotropy, a place a
/// last bit of a single off is read from other texels: measured on an Apple M-series GPU through Metal, a few
/// hundred pixels of a frame drawn at 0.4 of her size; other GPUs uncertain. Without a bias, none.)
fn uv([x, y, w, h]: [f64; 4], u: f64, v: f64) -> [f32; 2] {
    [(x + u * w) as f32, (y + v * h) as f32]
}

impl Mesh {
    /// Whether `layer` is her neck drawn through her front collar's opening: its own grid is neither drawn, moved
    /// nor touched, the opening in its place (`renderKind === 'neck' && collarClip` gives it no mesh, so nothing
    /// deforms it).
    pub(crate) fn clipped(&self, layer: usize) -> bool {
        self.clip.as_ref().is_some_and(|c| c.layer == layer)
    }

    /// The triangles `layer` is drawn with: its own, or for her neck drawn through her front collar's opening, the
    /// opening's, which is what is touched and what her accessories ride there (`touchLayersFor`, `attachmentHosts`).
    pub(crate) fn drawn_span(&self, layer: usize) -> &Range<u32> {
        match &self.clip {
            Some(clip) if clip.layer == layer => &clip.indices,
            _ => &self.spans[layer],
        }
    }

    /// The triangles of `layer` that what rides it finds its place on (`hostIndices ?? indices`), global vertices in
    /// threes: a garment's even cells, any other layer's triangles as drawn (`drawn_span`: her neck's opening).
    pub fn ridden(&self, layer: usize) -> &[u32] {
        match self.hosts.get(layer) {
            Some(Some(host)) => &self.host_indices[host.triangles.start as usize..host.triangles.end as usize],
            _ if layer < self.spans.len() => {
                let span = self.drawn_span(layer);
                &self.indices[span.start as usize..span.end as usize]
            }
            _ => &[],
        }
    }

    /// The vertices of `layer` those triangles are of: a garment's even cells', any other layer's own.
    pub fn ridden_vertices(&self, layer: usize) -> Option<Range<usize>> {
        match self.hosts.get(layer) {
            Some(Some(host)) => Some(host.vertices.clone()),
            _ => self.ranges.get(layer)?.clone(),
        }
    }

    pub fn build(playback: &Playback) -> Result<Mesh, RigError> {
        // Her canvas's width as the package gives it, in doubles, as `layerGrid.ts` reads it.
        let scale = (playback.canvas_width() / 768.0).max(0.6);
        let face_width = playback.face_width();
        let eye_scale = (face_width / 333.0).max(0.25);
        let figure = playback.anchors.ground_y.is_some();
        // Her face is cut along its profile too, where it stands forward (`face-profile-grid`).
        let profile = Some(&playback.shell_profile).filter(|s| s.enabled && s.blend > 0.0 && s.face_profile.enabled).map(|shell| {
            let width = (shell.head.radius_x * 0.34).max(1.0);
            let xs: Vec<f64> = (0..17).map(|i| shell.head.center_x + (i as f64 - 8.0) * width / 4.0).collect();
            let p = &shell.face_profile;
            let mut ys = Vec::new();
            for (i, point) in p.points.iter().enumerate() {
                let (start, end) = (point.v, p.points.get(i + 1).map_or(point.v, |n| n.v));
                for n in 0..if end == start { 1 } else { 8 } {
                    ys.push(p.start_y + (start + (end - start) * n as f64 / 8.0) * (p.end_y - p.start_y));
                }
            }
            (xs, ys)
        });
        let mut mesh = Mesh { rest: Vec::new(), vertices: Vec::new(), indices: Vec::new(), mask_indices: Vec::new(), ranges: Vec::new(), grids: Vec::new(), spans: Vec::new(), host_indices: Vec::new(), hosts: Vec::new(), swing_cells: vec![1; playback.layers.len()], clip: None };
        // Each layer's cuts across and down, in canvas pixels: in doubles, as the web cuts them (`layerGridAxis`), its
        // vertices kept in singles and its place in the atlas read from the cut as it is.
        // (And how many of the cells they make, each way, are one its hair swings by.)
        let grid = |index: usize| -> Result<(Vec<f64>, Vec<f64>, usize), RigError> {
            let layer = &playback.layers[index];
            let role = layer.role.as_str();
            let lid = matches!(role, "eyewhite" | "eyelash");
            let eye = layer.head() && (lid || matches!(role, "irides" | "eye-close" | "eye-close2" | "eyebrow"));
            let mouth = layer.fade.as_deref().is_some_and(|f| MOUTH_FADES.contains(&f));
            let (phys, fade) = (layer.phys.as_deref().unwrap_or(""), layer.fade.as_deref().unwrap_or(""));
            let [w, h] = layer.size();
            // An iris swells more in its middle than at its rim (`iris-mesh-density`): a few pixels a
            // cell, so the swell is a curve and not a fold, no more than IRIS_MAX_CELLS each way. Its
            // lifted highlight goes by role, not name, and is meshed alike.
            let iris = eye && role == "irides" && layer.fade.as_deref() == Some("eyeOpen") && layer.side().is_some();
            let (cols, rows) = if iris {
                let cell = IRIS_CELL * eye_scale;
                let cells = |n: f64| ((n / cell).round() as usize).min(IRIS_MAX_CELLS);
                (cells(w).max(8), cells(h).max(4))
            } else if eye {
                let cell = if lid { 4.0 } else { 12.0 } * eye_scale;
                (((w / cell).round() as usize).max(8), ((h / cell).round() as usize).max(if lid { 16 } else { 4 }))
            } else {
                // What turns with her head turns vertex by vertex: cells the canvas's size would
                // fold a drawn line at every cell's edge. Hair keeps the topology its strands are
                // bound to (a standing figure's back hair in finer cells between, below); faded expression and mouth art have their own.
                let cell = if layer.head() && phys.is_empty() && fade.is_empty() {
                    (face_width * HEAD_TURN_CELL).max(4.0)
                } else {
                    let base = match role {
                        "neck" => 28.0,
                        "collar-front" => 22.0,
                        _ if !phys.is_empty() => 30.0,
                        _ => 42.0,
                    };
                    base * if figure && FIGURE_TORSO_ROLES.contains(&role) { (face_width / FIGURE_TORSO_FACE_WIDTH).max(0.6) } else { scale }
                };
                let (min_cols, min_rows) = match layer.fade.as_deref() {
                    Some("mouthManiac") => (14, 10),
                    Some("mouthSilly") => (10, 8),
                    _ if mouth => (6, 4),
                    // A crying eye's tears run down it (`cry-eye-mesh-density`).
                    _ if role == "eye-cry" => (2, 3),
                    _ => (2, 2),
                };
                // A piece cut out of its host bends from its cut by its swing, over at least ten rows.
                let min_rows = if layer.cut.is_some() { min_rows.max(10) } else { min_rows };
                // A standing figure's limbs turn each as a column of its own (`figureColumns`): at
                // least ten cells across, a leg forty down for its top's handing over and a shoe
                // sixteen; what is drawn on a leg in a layer of its own twelve each way
                // (`FIGURE_LIMB_COLS`, `FIGURE_LEG_ROWS`, `FIGURE_SHOE_ROWS`, `FIGURE_RIDER_CELLS`).
                let on_body = figure && layer.group.as_deref() == Some("body");
                let rider = on_body && role == "objects";
                let min_cols = min_cols.max(if on_body && matches!(role, "legwear" | "footwear" | "handwear") { crate::columns::LIMB_COLS } else { 0 }).max(if rider { crate::columns::RIDER_CELLS } else { 0 });
                let min_rows = min_rows
                    .max(if on_body && role == "legwear" { crate::columns::LEG_ROWS } else { 0 })
                    .max(if rider { crate::columns::RIDER_CELLS } else { 0 })
                    .max(if on_body && role == "footwear" { crate::columns::SHOE_ROWS } else { 0 });
                (((w / cell).round() as usize).max(min_cols), ((h / cell).round() as usize).max(min_rows))
            };
            // A line of her own face bends between its cells' corners.
            let least = playback.drawing.as_ref().and_then(|d| d.own_face.as_ref()?.cells(&layer.name));
            // What is worn bends by the chains it is given.
            let least = least.or_else(|| crate::given_chains::cells(layer, playback.part_profile.as_ref()));
            let (cols, rows) = least.map_or((cols, rows), |[across, down]| (cols.max(across), rows.max(down)));
            let hair = figure && role == "back-hair" && phys == "hair" && layer.cut.is_none();
            let hair = hair && playback.turn_keyforms.as_ref().and_then(|keys| crate::keyform::key(keys, layer)).is_some_and(|key| key.up.is_some() && key.down.is_some());
            let swing = if hair { back_hair_cells(cols, rows, [w, h], 30.0 * scale / (face_width * FIGURE_BACK_HAIR_CELL).max(1.0)) } else { 1 };
            let (cols, rows) = (cols * swing, rows * swing);
            // A front collar is cut along where it meets her neck as well (`collar-contact-grid`).
            let contact = playback.collar_contacts.iter().find(|(i, _)| *i == index).map(|(_, c)| c);
            let (mut extra_x, mut extra_y) = contact.map_or((Vec::new(), Vec::new()), |c| (c.grid_x.clone(), c.grid_y.clone()));
            if let Some((xs, ys)) = profile.as_ref().filter(|_| role == "face") {
                extra_x.extend(xs);
                extra_y.extend(ys);
            }
            let axis = |origin: f64, length: f64, count: usize, extra: &[f64]| -> Vec<f64> {
                let mut all: Vec<f64> = (0..=count).map(|i| origin + length * i as f64 / count as f64).collect();
                all.extend(extra.iter().copied().filter(|&x| x >= origin && x <= origin + length));
                all.sort_by(f64::total_cmp);
                let mut unique: Vec<f64> = Vec::new();
                for x in all {
                    if unique.last().is_none_or(|last| (x - last).abs() > 0.05) {
                        unique.push(x);
                    }
                }
                unique
            };
            let [x, y, w, h] = layer.rect();
            let (xs, ys) = (axis(x, w, cols, &extra_x), axis(y, h, rows, &extra_y));
            if xs.len() * ys.len() > MAX_LAYER_VERTICES {
                return Err(RigError("rig mesh over its limits"));
            }
            Ok((xs, ys, swing))
        };
        // A bare arm lying wholly on her one top is cut into the top's triangles, so the two bend
        // as one surface (`RigContactSurfaceMesh`); not one that sways as hair.
        let mut surfaces: Vec<Option<crate::contact::Surface>> = vec![None; playback.layers.len()];
        if let Some(shoulders) = &playback.shoulders
            && playback.layers[shoulders.torso].drawable()
        {
            let (xs, ys, _) = grid(shoulders.torso)?;
            let host: Vec<[f32; 2]> = ys.iter().flat_map(|&y| xs.iter().map(move |&x| [x as f32, y as f32])).collect();
            let cols = xs.len() - 1;
            let triangles: Vec<u32> = (0..ys.len() - 1)
                .flat_map(|row| (0..cols).flat_map(move |col| {
                    let a = (row * (cols + 1) + col) as u32;
                    let (b, c) = (a + 1, a + cols as u32 + 1);
                    [a, b, c, b, c + 1, c]
                }))
                .collect();
            for (arm, _) in &shoulders.arms {
                let layer = &playback.layers[*arm];
                if layer.drawable() && layer.phys.as_deref() != Some("hair") {
                    surfaces[*arm] = crate::contact::surface(&host, &triangles, layer.rect());
                }
            }
        }
        // Which of her garments are meshed along their drawings (`garmentBinding`, `garmentPixelsOf`): each as the web
        // comes to bind it (her layers in order, her top brought forward to the first arm lying on it), while her
        // garments so far leave room for one more, and with its even cells it stays within a layer's vertices.
        let mut order: Vec<usize> = (0..playback.layers.len()).collect();
        if let Some(shoulders) = playback.shoulders.as_ref().filter(|s| playback.layers[s.torso].drawable())
            && let Some(arm) = shoulders.arms.iter().map(|(arm, _)| *arm).filter(|&arm| playback.layers[arm].drawable() && playback.layers[arm].phys.as_deref() != Some("hair")).min()
            && arm < shoulders.torso
        {
            order.remove(shoulders.torso);
            order.insert(arm + 1, shoulders.torso);
        }
        let mut garments: Vec<Option<&crate::garment_mesh::GarmentMesh>> = vec![None; playback.layers.len()];
        let mut along = 0;
        for index in order {
            let Some((_, garment)) = playback.garments.iter().find(|(i, _)| *i == index && playback.layers[index].drawable()) else { continue };
            if along + crate::garment_mesh::MAX_VERTICES > crate::garment_mesh::VERTEX_BUDGET {
                continue;
            }
            let (xs, ys, _) = grid(index)?;
            if garment.rest.len() + xs.len() * ys.len() <= crate::garment_mesh::LAYER_VERTICES {
                garments[index] = Some(garment);
                along += garment.rest.len();
            }
        }
        for (index, layer) in playback.layers.iter().enumerate() {
            let start = mesh.indices.len() as u32;
            if !layer.drawable() {
                mesh.ranges.push(None);
                mesh.grids.push([0, 0]);
                mesh.spans.push(start..start);
                mesh.hosts.push(None);
                continue;
            }
            if let Some((points, triangles)) = surfaces[index].take() {
                if mesh.rest.len() + points.len() > MAX_VERTICES {
                    return Err(RigError("rig mesh over its limits"));
                }
                let base = mesh.rest.len();
                let ([x, y, w, h], at) = (layer.rect(), playback.uv_rect(index));
                for p in points {
                    let (u, v) = ((p[0] as f64 - x) / w, (p[1] as f64 - y) / h);
                    mesh.rest.push(p);
                    mesh.vertices.push(Vertex { uv: uv(at, u, v), layer: index as u32 });
                }
                mesh.indices.extend(triangles.into_iter().map(|i| base as u32 + i));
                mesh.ranges.push(Some(base..mesh.rest.len()));
                mesh.grids.push([0, 0]);
                mesh.spans.push(start..mesh.indices.len() as u32);
                mesh.hosts.push(None);
                continue;
            }
            let (xs, ys, swing) = grid(index)?;
            mesh.swing_cells[index] = swing;
            let contact = playback.collar_contacts.iter().find(|(i, _)| *i == index).map(|(_, c)| c);
            let (cols, rows) = (xs.len() - 1, ys.len() - 1);
            let garment = garments[index];
            if mesh.rest.len() + garment.map_or(0, |g| g.rest.len()) + xs.len() * ys.len() > MAX_VERTICES {
                return Err(RigError("rig mesh over its limits"));
            }
            // An axis cut along her collar or her face's profile is uneven, so its drawing is read
            // where each cut falls, not by the cut's count (`layerBinding.ts`): counted, her jaw
            // would break into steps at every cell.
            let profiled = profile.as_ref().filter(|_| layer.role == "face");
            let by_x = contact.is_some_and(|c| !c.grid_x.is_empty()) || profiled.is_some_and(|p| !p.0.is_empty());
            let by_y = contact.is_some_and(|c| !c.grid_y.is_empty()) || profiled.is_some_and(|p| !p.1.is_empty());
            let first = mesh.rest.len();
            // A garment's vertices along its drawing, and their triangles, are what is drawn of it; its even cells
            // follow (`garmentBinding`).
            if let Some(garment) = garment {
                let at = playback.uv_rect(index);
                for (p, local) in garment.rest.iter().zip(&garment.local) {
                    mesh.rest.push(*p);
                    mesh.vertices.push(Vertex { uv: uv(at, local[0] as f64, local[1] as f64), layer: index as u32 });
                }
                mesh.indices.extend(garment.indices.iter().map(|&i| first as u32 + i as u32));
            }
            let base = mesh.rest.len();
            let ([lx, ly, lw, lh], at) = (layer.rect(), playback.uv_rect(index));
            for (row, &y) in ys.iter().enumerate() {
                for (col, &x) in xs.iter().enumerate() {
                    // An even cut's share as a single, as the web keeps it (`layerBinding.ts`).
                    let u = if by_x { (x - lx) / lw.max(1.0) } else { (col as f64 / cols as f64) as f32 as f64 };
                    let v = if by_y { (y - ly) / lh.max(1.0) } else { (row as f64 / rows as f64) as f32 as f64 };
                    mesh.rest.push([x as f32, y as f32]);
                    mesh.vertices.push(Vertex { uv: uv(at, u, v), layer: index as u32 });
                }
            }
            if let Some(mouth) = playback.drawing.as_ref().and_then(|d| d.own_face.as_ref()?.mouth.as_ref()).filter(|m| m.fill == layer.name || m.line == layer.name) {
                lay_along_lips(&mut mesh.rest[base..], &mut mesh.vertices[base..], [cols, rows], layer.rect(), at, mouth);
            }
            mesh.ranges.push(Some(first..mesh.rest.len()));
            mesh.grids.push(if garment.is_some() { [0, 0] } else { [cols, rows] });
            let white = matches!(layer.eye(), Eye::White(_));
            let ridden = mesh.host_indices.len() as u32;
            for row in 0..rows {
                for col in 0..cols {
                    let a = (base + row * (cols + 1) + col) as u32;
                    let (b, c) = (a + 1, a + cols as u32 + 1);
                    let quad = [a, b, c, b, c + 1, c];
                    if garment.is_some() {
                        mesh.host_indices.extend_from_slice(&quad);
                        continue;
                    }
                    mesh.indices.extend_from_slice(&quad);
                    if white {
                        mesh.mask_indices.extend_from_slice(&quad);
                    }
                }
            }
            mesh.spans.push(start..mesh.indices.len() as u32);
            mesh.hosts.push(garment.map(|_| Host { vertices: base..mesh.rest.len(), triangles: ridden..mesh.host_indices.len() as u32 }));
        }
        // Through a front collar with a contact, the first, her neck shows only in its opening.
        let neck = playback.layers.iter().position(|l| l.role == "neck").filter(|&n| mesh.ranges[n].is_some());
        let collar = playback.collar_contacts.iter().min_by_key(|(i, _)| *i);
        if let (Some(neck), Some((collar, contact))) = (neck, collar)
            && let Some(points) = crate::collar::clip(contact, &playback.layers[neck], &playback.layers[*collar])
            && points.len() >= 4
            && mesh.rest.len() + points.len() <= MAX_VERTICES
        {
            let ([x, y, w, h], at) = (playback.layers[neck].rect(), playback.uv_rect(neck));
            let base = mesh.rest.len();
            for p in &points {
                let (u, v) = ((p[0] as f64 - x) / w.max(1.0), (p[1] as f64 - y) / h.max(1.0));
                mesh.rest.push(*p);
                mesh.vertices.push(Vertex { uv: uv(at, u, v), layer: neck as u32 });
            }
            let start = mesh.indices.len() as u32;
            for row in 0..points.len() / 2 - 1 {
                let tl = (base + row * 2) as u32;
                mesh.indices.extend_from_slice(&[tl, tl + 1, tl + 2, tl + 1, tl + 3, tl + 2]);
            }
            mesh.clip = Some(Clip { layer: neck, vertices: base..mesh.rest.len(), indices: start..mesh.indices.len() as u32 });
        }
        Ok(mesh)
    }
}

/// The outline takes this many rows of cells along either lip, over `own_mouth::RIM` of its widths.
const RIM_ROWS: usize = 2;

/// Lays an own mouth's grid, `cols` by `rows` cells on the layer at `[x, y, w, h]`, along its lips as drawn
/// (`layAlongLips`, docs/format.md §5.15.3): its columns closer to the corners, its rows with the outline. Cells straight
/// across the canvas would cut the outline slantwise, and a mouth nearly shut would have it in steps. As many vertices as
/// before, joined as they were.
fn lay_along_lips(rest: &mut [[f32; 2]], vertices: &mut [Vertex], [cols, rows]: [usize; 2], [x0, y0, w, h]: [f64; 4], at: [f64; 4], mouth: &OwnMouth) {
    if cols < 6 || rows < 2 * RIM_ROWS + 4 {
        return;
    }
    let ah = &mouth.ah;
    let width = ah.x1 - ah.x0;
    let (right, bottom) = (x0 + w, y0 + h);
    for col in 0..=cols {
        let x = match col {
            0 => x0,
            _ if col == cols => right,
            _ => clamp(ah.x0 + width * (1.0 - (std::f64::consts::PI * (col - 1) as f64 / (cols - 2) as f64).cos()) / 2.0, x0, right),
        };
        let t = (x - ah.x0) / width;
        let top = line_at(&ah.upper, t);
        let height = (line_at(&ah.lower, t) - top).max(0.0);
        // (A steep lip's stroke is that much taller.)
        let rim = |lip: &[f64]| (mouth.line_width * RIM * upright(slope_at(lip, width, t))).min(height / 3.0);
        let (over, under) = (rim(&ah.upper), rim(&ah.lower));
        for row in 0..=rows {
            let y = if row == 0 {
                y0
            } else if row == rows {
                bottom
            } else if row <= RIM_ROWS + 1 {
                top + over * (row - 1) as f64 / RIM_ROWS as f64
            } else if rows - 1 - row <= RIM_ROWS {
                top + height - under * (rows - 1 - row) as f64 / RIM_ROWS as f64
            } else {
                top + over + (height - over - under) * (row - 1 - RIM_ROWS) as f64 / (rows - 2 - 2 * RIM_ROWS) as f64
            };
            let i = row * (cols + 1) + col;
            rest[i] = [x as f32, clamp(y, y0, bottom) as f32];
            vertices[i].uv = uv(at, (x - x0) / w, (f64::from(rest[i][1]) - y0) / h);
        }
    }
}
