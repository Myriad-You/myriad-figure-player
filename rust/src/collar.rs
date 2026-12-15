//! The inside of her collar (`RigHiddenMaterial.plainCollars`, hiddenCollar.ts): what a garment
//! has behind her neck is the inside of its collar, which the picture never shows and a
//! decomposition paints as anything (the neck's skin with stray strokes, a grey band, holes).
//! Turning her head carries the neck off part of it. The garment's layers behind the neck (the
//! top and the back of a collar split from it) take the cloth the garments show right around the
//! neck instead, as one smooth colour field blended into what was there at the edge; holes close,
//! from the garment that shows beside them where it is near. Nothing that shows at rest changes.
//!
//! Through a front collar the neck is drawn only within its opening (`clip`): outside it, only what
//! the front collar covers over the neck is hidden. The front collar's cloth is read too, but what
//! of it lies over the neck shows, so it is not plained.

use crate::package::Playback;
use crate::skin::{byte, inside_distance, js_round, quantile, solve3, spread};
use crate::split::{Art, Pixels};

/// Covered: the neck hides it.
const COVERED: u8 = 128;
/// The front collar hides what is behind it at rest.
const OPAQUE_FRONT: u8 = 230;
/// Drawn: a garment pixel the neck hides, not empty.
const DRAWN: u8 = 64;
/// The cloth is read in a ring this share of the neck's width around what the neck hides.
const RING: f64 = 0.08;
/// Holes this share of the neck's width across, in what the neck hides of a garment, are closed.
const HOLE: f64 = 0.04;
/// Of the ring, what lies within this colour distance of its middle is the cloth there.
const CLOTH_DISTANCE: f64 = 48.0;
const MIN_SAMPLES: usize = 40;
/// The new cloth blends into the old over this many canvas pixels inside what is hidden.
const FEATHER: f64 = 1.5;

/// A layer's box in canvas pixels: `[x, y, w, h]`.
type Bounds = [f64; 4];

struct Garment {
    layer: usize,
    bounds: Bounds,
    image: Art,
    /// The back of a collar split from the top: all of what is hidden becomes cloth, drawn or not.
    backing: bool,
    /// In front of the neck (the front collar).
    in_front: bool,
}

/// `insideClip`: within the opening's rows (left and right points) at rest, between consecutive rows.
fn inside_clip(rows: &[[f32; 2]], x: f64, y: f64) -> bool {
    let mut row = 0;
    while row + 3 < rows.len() {
        let (y0, y1) = (rows[row][1] as f64, rows[row + 2][1] as f64);
        row += 2;
        if y < y0.min(y1) || y > y0.max(y1) {
            continue;
        }
        let t = if y1 == y0 { 0.0 } else { (y - y0) / (y1 - y0) };
        let left = rows[row - 2][0] as f64 + (rows[row][0] as f64 - rows[row - 2][0] as f64) * t;
        let right = rows[row - 1][0] as f64 + (rows[row + 1][0] as f64 - rows[row - 1][0] as f64) * t;
        if x >= left && x <= right {
            return true;
        }
    }
    false
}

fn alpha_of(b: Bounds, image: &Art, x: f64, y: f64) -> u8 {
    let ix = ((x - b[0]) / b[2] * image.width as f64).floor();
    let iy = ((y - b[1]) / b[3] * image.height as f64).floor();
    if ix < 0.0 || iy < 0.0 || ix >= image.width as f64 || iy >= image.height as f64 {
        return 0;
    }
    image.pixels[(iy as usize * image.width + ix as usize) * 4 + 3]
}

/// `clothPlane`: value ≈ a + b·u + c·v over the samples' channel `k`, clamped to what they span.
fn cloth_plane(samples: &[[f64; 5]], k: usize) -> [f64; 5] {
    let (mut n, mut su, mut sv, mut suu, mut svv, mut suv, mut sz, mut suz, mut svz) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    for s in samples {
        let (u, v, z) = (s[0], s[1], s[k]);
        n += 1.0;
        su += u;
        sv += v;
        suu += u * u;
        svv += v * v;
        suv += u * v;
        sz += z;
        suz += u * z;
        svz += v * z;
    }
    let (a, b, c) = solve3([[n, su, sv], [su, suu, suv], [sv, suv, svv]], [sz, suz, svz]);
    let values: Vec<f64> = samples.iter().map(|s| s[k]).collect();
    [a, b, c, quantile(&values, 0.05), quantile(&values, 0.95)]
}

/// `fillCollarHoles`: the colours of the hidden pixels the garment left empty, spread in from the
/// garment that shows (drawn, not hidden) up to `reach` pixels away; farther holes take the cloth.
fn fill_holes(pixels: &[u8], width: usize, height: usize, hidden: &[u8], reach: usize) -> std::collections::HashMap<usize, [u8; 4]> {
    let mut filled = std::collections::HashMap::new();
    let source = |p: usize| hidden[p] == 0 && pixels[p * 4 + 3] > 250;
    let mut front: Vec<usize> = (0..width * height).filter(|&p| hidden[p] != 0 && pixels[p * 4 + 3] <= DRAWN).collect();
    let mut pass = 0;
    while pass < reach && !front.is_empty() {
        let (mut next, mut found) = (Vec::new(), Vec::new());
        for &p in &front {
            let (x, y) = ((p % width) as i64, (p / width) as i64);
            let (mut r, mut g, mut b, mut n) = (0.0, 0.0, 0.0, 0.0);
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let (nx, ny) = (x + dx, y + dy);
                    if nx < 0 || ny < 0 || nx >= width as i64 || ny >= height as i64 {
                        continue;
                    }
                    let q = ny as usize * width + nx as usize;
                    if let Some(known) = filled.get(&q) {
                        let known: &[u8; 4] = known;
                        (r, g, b, n) = (r + known[0] as f64, g + known[1] as f64, b + known[2] as f64, n + 1.0);
                    } else if source(q) {
                        (r, g, b, n) = (r + pixels[q * 4] as f64, g + pixels[q * 4 + 1] as f64, b + pixels[q * 4 + 2] as f64, n + 1.0);
                    }
                }
            }
            if n > 0.0 {
                found.push((p, [byte(r / n), byte(g / n), byte(b / n), 255]));
            } else {
                next.push(p);
            }
        }
        filled.extend(found);
        front = next;
        pass += 1;
    }
    filled
}

/// Plains the inside of her collar behind her neck, repainting each garment in `atlas`: none when
/// the neck hides none of her garments, or too little cloth shows near. The garments are read as the web reads a
/// layer (`readBindingPixels`, `crate::garment_mesh::as_read`), and what is repainted is that drawing with the inside
/// of its collar plain (`plainHiddenCollars`): the layers repainted so are given back, by their place among hers.
pub(crate) fn plain(playback: &Playback, atlas: &mut Pixels) -> Vec<usize> {
    let layers = &playback.layers;
    let Some(neck_id) = layers.iter().position(|l| l.role == "neck") else { return Vec::new() };
    let neck_layer = &layers[neck_id];
    let Some(neck_image) = atlas.layer(neck_layer) else { return Vec::new() };
    let neck = [neck_layer.x as f64, neck_layer.y as f64, neck_layer.w as f64, neck_layer.h as f64];
    // Through the first front collar with a contact, the neck shows within its opening.
    let clip = layers
        .iter()
        .enumerate()
        .filter(|(_, l)| l.role == "collar-front")
        .find_map(|(i, l)| playback.collar_contacts.iter().find(|(c, _)| *c == i).and_then(|(_, contact)| clip(contact, neck_layer, l)));
    // The garments behind the neck (the top and the back of a collar split from it), and the
    // front collar.
    let garments: Vec<Garment> = layers
        .iter()
        .enumerate()
        .filter(|(i, l)| l.role == "collar-front" || ((l.role == "topwear" || l.role == "collar-back") && *i < neck_id))
        .filter_map(|(i, l)| {
            let image = crate::garment_mesh::as_read(atlas.layer(l)?);
            Some(Garment { layer: i, bounds: [l.x as f64, l.y as f64, l.w as f64, l.h as f64], image, backing: l.role == "collar-back", in_front: l.role == "collar-front" })
        })
        .collect();
    let front_alpha = |x: f64, y: f64| garments.iter().filter(|g| g.in_front).map(|g| alpha_of(g.bounds, &g.image, x, y)).max().unwrap_or(0);
    let neck_alpha = |x: f64, y: f64| {
        let own = alpha_of(neck, &neck_image, x, y);
        match &clip {
            Some(rows) if !inside_clip(rows, x, y) => {
                if own < COVERED {
                    0
                } else {
                    front_alpha(x, y)
                }
            }
            _ => own,
        }
    };
    let backing_covered = |x: f64, y: f64| neck_alpha(x, y) >= COVERED || front_alpha(x, y) >= OPAQUE_FRONT;
    let mut hidden_of: Vec<Option<Vec<u8>>> = Vec::new();
    let mut samples: Vec<[f64; 5]> = Vec::new();
    for g in &garments {
        let (w, h, pixels) = (g.image.width, g.image.height, &g.image.pixels);
        if w < 4 || h < 4 {
            hidden_of.push(None);
            continue;
        }
        let (pixel_x, pixel_y) = (g.bounds[2] / w as f64, g.bounds[3] / h as f64);
        let count = w * h;
        let mut covered = vec![0u8; count];
        for y in 0..h {
            for x in 0..w {
                let (cx, cy) = (g.bounds[0] + (x as f64 + 0.5) * pixel_x, g.bounds[1] + (y as f64 + 0.5) * pixel_y);
                if if g.backing { backing_covered(cx, cy) } else { neck_alpha(cx, cy) >= COVERED } {
                    covered[y * w + x] = 1;
                }
            }
        }
        // Holes are closed against the whole garment, not only what is hidden: a hole under the
        // neck's lower edge has the garment that shows below it on one side.
        let drawn: Vec<u8> = (0..count).map(|p| u8::from(if g.backing { covered[p] != 0 } else { pixels[p * 4 + 3] > DRAWN })).collect();
        let hole = js_round(HOLE * neck[2] / pixel_x).max(1) as usize;
        let closed = spread(&spread(&drawn, w, h, hole, 1), w, h, hole, 0);
        let hidden: Vec<u8> = (0..count).map(|p| u8::from(covered[p] != 0 && closed[p] != 0)).collect();
        hidden_of.push((hidden.contains(&1) && !g.in_front).then_some(hidden));
        let ring = spread(&covered, w, h, js_round(RING * neck[2] / pixel_x).max(1) as usize, 1);
        for p in 0..count {
            if ring[p] == 0 || covered[p] != 0 || pixels[p * 4 + 3] <= 250 {
                continue;
            }
            let (x, y) = (p % w, p / w);
            samples.push([
                (g.bounds[0] + (x as f64 + 0.5) * pixel_x - neck[0]) / neck[2],
                (g.bounds[1] + (y as f64 + 0.5) * pixel_y - neck[1]) / neck[3],
                pixels[p * 4] as f64,
                pixels[p * 4 + 1] as f64,
                pixels[p * 4 + 2] as f64,
            ]);
        }
    }
    if !hidden_of.iter().any(Option::is_some) || samples.len() < MIN_SAMPLES {
        return Vec::new();
    }
    let middle: Vec<f64> = (2..5).map(|k| quantile(&samples.iter().map(|s| s[k]).collect::<Vec<_>>(), 0.5)).collect();
    let cloth: Vec<[f64; 5]> = samples
        .into_iter()
        .filter(|s| {
            let (a, b, c) = (s[2] - middle[0], s[3] - middle[1], s[4] - middle[2]);
            (a * a + b * b + c * c).sqrt() <= CLOTH_DISTANCE
        })
        .collect();
    if cloth.len() < MIN_SAMPLES {
        return Vec::new();
    }
    let field: Vec<[f64; 5]> = (2..5).map(|k| cloth_plane(&cloth, k)).collect();
    let mut plained = Vec::new();
    for (g, hidden) in garments.iter().zip(&hidden_of) {
        let Some(hidden) = hidden else { continue };
        let (w, h, pixels) = (g.image.width, g.image.height, &g.image.pixels);
        let (pixel_x, pixel_y) = (g.bounds[2] / w as f64, g.bounds[3] / h as f64);
        let distance = inside_distance(hidden, w, h);
        let feather = (FEATHER / pixel_x).max(1.0);
        let mut next = pixels.clone();
        // A hole in the garment (not a backing) takes the garment that shows beside it.
        let holes = (!g.backing).then(|| fill_holes(pixels, w, h, hidden, js_round(2.0 * HOLE * neck[2] / pixel_x).max(1) as usize));
        for p in (0..w * h).filter(|&p| hidden[p] != 0) {
            if let Some(colour) = holes.as_ref().and_then(|holes| holes.get(&p)) {
                next[p * 4..p * 4 + 4].copy_from_slice(colour);
                continue;
            }
            let (x, y) = (p % w, p / w);
            let u = (g.bounds[0] + (x as f64 + 0.5) * pixel_x - neck[0]) / neck[2];
            let v = (g.bounds[1] + (y as f64 + 0.5) * pixel_y - neck[1]) / neck[3];
            let weight = (distance[p] as f64 / feather).min(1.0);
            for (channel, plane) in field.iter().enumerate() {
                let value = (plane[0] + plane[1] * u + plane[2] * v).min(plane[4]).max(plane[3]);
                next[p * 4 + channel] = byte(pixels[p * 4 + channel] as f64 * (1.0 - weight) + value * weight);
            }
            next[p * 4 + 3] = byte(pixels[p * 4 + 3] as f64 + (255.0 - pixels[p * 4 + 3] as f64) * weight);
        }
        let image = Art { width: w, height: h, pixels: next };
        atlas.repaint(&layers[g.layer], image);
        plained.push(g.layer);
    }
    plained
}

/// A front collar's contact with her neck (`RigCollarContact`), read from its drawing in the
/// original atlas: down its opening, rows of where it starts and stops either side of the neck
/// (`handles`, `[x, y]` canvas points, four a row; `pairs` the inner two of each), where it closes
/// below the opening if it does, and the lines its mesh is cut along there.
#[derive(Debug, Clone, PartialEq)]
pub struct Contact {
    pub handles: Vec<[f32; 2]>,
    pub pairs: Vec<[usize; 2]>,
    pub grid_x: Vec<f64>,
    pub grid_y: Vec<f64>,
    pub closure: Option<[f64; 2]>,
}

/// `RigCollarContact.build`: none unless at least four rows of an opening at least 2.5% of its
/// width wide show around her neck (`neck_x`) within its upper 62%.
pub fn contact(layer: &crate::package::Layer, image: &Art, neck_x: f64) -> Option<Contact> {
    let (w, h) = (image.width, image.height);
    let (lx, ly, lw, lh) = (layer.x as f64, layer.y as f64, layer.w as f64, layer.h as f64);
    if w < 8 || h < 8 || image.pixels.len() != w * h * 4 || !(lw > 0.0 && lh > 0.0) || !neck_x.is_finite() {
        return None;
    }
    let cx = ((neck_x - lx) / lw.max(1.0) * w as f64).clamp(1.0, (w - 2) as f64);
    let maximum_y = ((h as f64 * 0.62).floor() as usize).max(1);
    let gap = (js_round(w as f64 * 0.025) as usize).max(3);
    let opaque = |x: usize, y: usize| image.pixels[(y * w + x) * 4 + 3] > 18;
    // (y, outer left, inner left, inner right, outer right)
    let row = |y: usize| -> Option<[usize; 5]> {
        let (mut il, mut ir) = (cx.floor() as i64, cx.ceil() as i64);
        while il >= 0 && !opaque(il as usize, y) {
            il -= 1;
        }
        while (ir as usize) < w && !opaque(ir as usize, y) {
            ir += 1;
        }
        if il < 0 || ir as usize >= w || ir - il - 1 < gap as i64 {
            return None;
        }
        let (il, ir) = (il as usize, ir as usize);
        let (mut ol, mut or) = (0, w - 1);
        while ol < il && !opaque(ol, y) {
            ol += 1;
        }
        while or > ir && !opaque(or, y) {
            or -= 1;
        }
        (ol < il && or > ir).then_some([y, ol, il, ir, or])
    };
    let mut rows: Vec<[usize; 5]> = Vec::new();
    let mut misses = 0;
    for y in 0..=maximum_y.min(h - 1) {
        if let Some(r) = row(y) {
            rows.push(r);
            misses = 0;
        } else if !rows.is_empty() {
            misses += 1;
            if misses > (js_round(h as f64 * 0.035) as usize).max(3) {
                break;
            }
        }
    }
    if rows.len() < 5 {
        return None;
    }
    let (first, last) = (rows[0][0], rows[rows.len() - 1][0]);
    let count = rows.len().min(6);
    let mut samples: Vec<[usize; 5]> = Vec::new();
    for i in 0..count {
        let target = first as f64 + ((last - first) * i) as f64 / (count - 1) as f64;
        let mut best = rows[0];
        for r in &rows {
            if (r[0] as f64 - target).abs() < (best[0] as f64 - target).abs() {
                best = *r;
            }
        }
        if samples.last().is_some_and(|s| s[0] == best[0]) {
            continue;
        }
        let nearby: Vec<&[usize; 5]> = rows.iter().filter(|r| r[0].abs_diff(best[0]) <= 2).collect();
        let median = |k: usize| {
            let mut v: Vec<usize> = nearby.iter().map(|r| r[k]).collect();
            v.sort_unstable();
            v[v.len() / 2]
        };
        samples.push([best[0], median(1), median(2), median(3), median(4)]);
    }
    if samples.len() < 4 {
        return None;
    }
    let (sx, sy) = (lw / w as f64, lh / h as f64);
    let (mut handles, mut pairs, mut grid_x, mut grid_y) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for s in &samples {
        let y = ly + (s[0] as f64 + 0.5) * sy;
        let xs = [s[1], s[2] + 1, s[3], s[4] + 1].map(|x| lx + x as f64 * sx);
        let start = handles.len();
        handles.extend(xs.iter().map(|&x| [x as f32, y as f32]));
        pairs.push([start + 1, start + 2]);
        grid_x.extend(xs);
        grid_y.push(y);
    }
    let end = (h - 1).min((h as f64 * 0.75).ceil() as usize);
    let closure = (last + 1..=end)
        .find(|&y| opaque(cx.floor() as usize, y) || opaque(cx.ceil() as usize, y))
        .map(|y| [lx + (cx + 0.5) * sx, ly + (y as f64 + 0.5) * sy]);
    if let Some([x, y]) = closure {
        grid_x.push(x);
        grid_y.push(y);
    }
    let bottom = ly + lh;
    for x in [lx, lx + lw / 2.0, lx + lw] {
        handles.push([x as f32, bottom as f32]);
        grid_x.push(x);
    }
    grid_y.push(bottom);
    Some(Contact { handles, pairs, grid_x, grid_y, closure })
}

/// Each row of her neck's drawing, where it is at least half opaque from and to across the
/// canvas (`frontCollarNeckWeights`' spans), none where it is not.
pub(crate) fn neck_spans(layer: &crate::package::Layer, image: &Art) -> Vec<Option<(f64, f64)>> {
    let (w, h) = (image.width, image.height);
    (0..h)
        .map(|row| {
            let opaque: Vec<usize> = (0..w).filter(|&x| image.pixels[(row * w + x) * 4 + 3] >= 128).collect();
            let (left, right) = (*opaque.first()?, *opaque.last()?);
            Some((layer.x as f64 + left as f64 / w as f64 * layer.w as f64, layer.x as f64 + (right + 1) as f64 / w as f64 * layer.w as f64))
        })
        .collect()
}

/// `frontCollarNeckWeights`: how much of her neck's motion each of `rest` (a front collar's
/// points) takes: all of it over the neck, fading out beside it within half its width there.
pub(crate) fn neck_weights(rest: &[[f32; 2]], neck: &crate::package::Layer, spans: &[Option<(f64, f64)>]) -> Vec<f32> {
    let height = spans.len();
    rest.iter()
        .map(|r| {
            if height == 0 {
                return 1.0;
            }
            let row = ((r[1] as f64 - neck.y as f64) / neck.h as f64 * height as f64).floor().clamp(0.0, (height - 1) as f64) as usize;
            let Some((left, right)) = spans[row] else { return 1.0 };
            let x = r[0] as f64;
            let outside = (left - x).max(x - right).max(0.0);
            let fade = ((right - left) * 0.5).max(1.0);
            crate::shell::smooth(1.0 - outside / fade) as f32
        })
        .collect()
}

/// `RigCollarMotion.Clip`: the opening of her front collar her neck is drawn through, as rows of
/// left and right points at rest: the neck's top, a transition into the opening's first contact,
/// each contact with a little allowance, and where it closes (or, open on down, the neck's foot).
pub(crate) fn clip(contact: &Contact, neck: &crate::package::Layer, collar: &crate::package::Layer) -> Option<Vec<[f32; 2]>> {
    let [left, right] = *contact.pairs.first()?;
    let (l, r) = (*contact.handles.get(left)?, *contact.handles.get(right)?);
    if !contact.handles.iter().flatten().all(|v| v.is_finite()) || contact.pairs.iter().flatten().any(|&i| i >= contact.handles.len()) {
        return None;
    }
    let (nx, ny, nw, nh) = (neck.x as f64, neck.y as f64, neck.w as f64, neck.h as f64);
    let (cy, cw, ch) = (collar.y as f64, collar.w as f64, collar.h as f64);
    let height = (ch * 0.16).min(nh * 0.1).max(7.0);
    let transition = ny.max(l[1] as f64 - height);
    let (margin, allowance) = (cw * 0.075, (cw * 0.01).clamp(1.0, 2.5));
    let mut points: Vec<[f64; 2]> = vec![[nx, ny], [nx + nw, ny], [nx.max(l[0] as f64 - margin), transition], [(nx + nw).min(r[0] as f64 + margin), transition]];
    for &[a, b] in &contact.pairs {
        let (a, b) = (contact.handles[a], contact.handles[b]);
        points.push([nx.max(a[0] as f64 - allowance), a[1] as f64]);
        points.push([(nx + nw).min(b[0] as f64 + allowance), b[1] as f64]);
    }
    let last_y = points[points.len() - 1][1];
    match contact.closure {
        Some([x, y]) if y > last_y => points.extend([[x - allowance, y], [x + allowance, y]]),
        Some(_) => {}
        // The opening goes on below where its contacts and closure are looked for (a deep V): the
        // neck shows on down through it, as wide as at the last contact.
        None => {
            let bottom = (ny + nh).min(cy + ch);
            if bottom > last_y {
                let (l, r) = (points[points.len() - 2][0], points[points.len() - 1][0]);
                points.extend([[l, bottom], [r, bottom]]);
            }
        }
    }
    Some(points.into_iter().map(|[x, y]| [x as f32, y as f32]).collect())
}
