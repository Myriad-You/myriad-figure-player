//! Her neck over an open top (`RigNeckSurface`, `RigNeckSurfaceLayout`): a decomposition can leave
//! the neck drawn under her top, which draws the skin of her neckline again, so as her head turns
//! the neck slides under a seam of the top's own skin. Only where it is proven — no collar, her
//! top open at the throat, and the neck's foot drawn the same as the top's skin there — the neck
//! is drawn over the top instead, fading out down a contour into that skin, and what hangs at her
//! neck that it buried is drawn over it again. Its foot stays with her body; it goes with her head
//! only above the fade.

use crate::package::{Layer, Playback};
use crate::split::{Art, Pixels};

/// Her neck drawn over her top (`RigNeckSurface.Plan`): which layers, and where in the neck's own
/// height (0 its top, 1 its bottom) it fades out, by column across its drawing.
#[derive(Debug, Clone, PartialEq)]
pub struct Neck {
    pub neck: usize,
    pub body: usize,
    pub fade_start: f64,
    pub fade_end: f64,
    pub contour: Contour,
    /// The layers in the order to draw them: the neck just over the top, and what hangs at her
    /// neck that it buried just over the neck (`RigNeckSurfaceLayout.drawOrder`).
    pub order: Vec<usize>,
}

/// The fade per column (`RigNeckSurface.Contour`): from `left` to `right` across the neck's
/// drawing, 16 columns' start and end.
#[derive(Debug, Clone, PartialEq)]
pub struct Contour {
    pub left: f64,
    pub right: f64,
    pub bands: [f32; 32],
}

struct Bounds {
    left: usize,
    top: usize,
    right: usize,
    bottom: usize,
}

/// A layer's box in canvas pixels, and its drawing.
struct Drawing<'a> {
    layer: &'a Layer,
    art: &'a Art,
}

impl Drawing<'_> {
    fn valid(layer: &Layer) -> bool {
        [layer.x, layer.y, layer.w, layer.h].iter().all(|v| v.is_finite()) && layer.w > 0.0 && layer.h > 0.0
    }

    /// `RigNeckSurface.pixel`: where `(x, y)` in the canvas is in the drawing.
    fn pixel(&self, x: f64, y: f64) -> Option<usize> {
        let [lx, ly, lw, lh] = self.layer.rect();
        let px = ((x - lx) / lw * self.art.width as f64).floor();
        let py = ((y - ly) / lh * self.art.height as f64).floor();
        (px >= 0.0 && py >= 0.0 && px < self.art.width as f64 && py < self.art.height as f64).then(|| (py as usize * self.art.width + px as usize) * 4)
    }

    fn alpha(&self, x: f64, y: f64) -> u8 {
        self.pixel(x, y).map_or(0, |i| self.art.pixels[i + 3])
    }
}

fn opaque_bounds(art: &Art) -> Option<Bounds> {
    let (mut left, mut right, mut top, mut bottom) = (art.width, 0, art.height, 0);
    for y in 0..art.height {
        for x in 0..art.width {
            if art.pixels[(y * art.width + x) * 4 + 3] >= 16 {
                (left, right, top, bottom) = (left.min(x), right.max(x + 1), top.min(y), bottom.max(y + 1));
            }
        }
    }
    (right > left && bottom > top).then_some(Bounds { left, top, right, bottom })
}

/// `RigNeckSurface.contour`: in each of 16 columns, the longest run of rows down which the neck
/// agrees with the top's skin, smoothed twice across its neighbours.
fn contour(width: usize, height: usize, bounds: &Bounds, agreement: &[u8], start: usize, end: usize) -> Option<Contour> {
    if !(width > 0 && height > 0 && width <= 8192 && height <= 8192 && agreement.len() == width * height)
        || !(bounds.left < bounds.right && bounds.right <= width && bounds.bottom <= height && bounds.top <= start && start <= end && end < bounds.bottom)
    {
        return None;
    }
    let mut bands = [0f32; 32];
    let radius = (((bounds.right - bounds.left) as f64 * 0.06 + 0.5).floor() as usize).max(1);
    let minimum_run = (((bounds.bottom - bounds.top) as f64 * 0.04).ceil() as usize).max(3);
    for column in 0..16 {
        let center = bounds.left as f64 + column as f64 / 15.0 * (bounds.right - bounds.left - 1) as f64;
        let left = ((center - radius as f64).floor().max(0.0) as usize).max(bounds.left);
        let right = ((center + radius as f64 + 1.0).ceil() as usize).min(bounds.right);
        let (mut run, mut best_start, mut best_end, mut best_length) = (0, start, end, 0);
        for y in start..=end {
            let (mut valid, mut matches) = (0, 0);
            for x in left..right {
                let value = agreement[y * width + x];
                if value != 0 {
                    valid += 1;
                    if value == 2 {
                        matches += 1;
                    }
                }
            }
            run = if valid as f64 >= (right - left) as f64 * 0.5 && matches as f64 / valid as f64 >= 0.85 { run + 1 } else { 0 };
            if run >= minimum_run && run > best_length {
                (best_length, best_start, best_end) = (run, y + 1 - run, y);
            }
        }
        bands[column * 2] = ((best_start as f64 + 0.5) / height as f64) as f32;
        bands[column * 2 + 1] = ((best_end as f64 + 0.5) / height as f64) as f32;
    }
    for _ in 0..2 {
        let previous = bands;
        for column in 1..15 {
            for edge in 0..2 {
                let i = column * 2 + edge;
                bands[i] = ((previous[i - 2] as f64 + 2.0 * previous[i] as f64 + previous[i + 2] as f64) / 4.0) as f32;
            }
        }
    }
    Some(Contour { left: (bounds.left as f64 + 0.5) / width as f64, right: (bounds.right as f64 - 0.5) / width as f64, bands })
}

/// `neckBodies`: her top where her neck can be drawn on it, the layers of it drawn under her face. A
/// top, or a piece of a split one, drawn over her face (an edit can put a piece over her hair) is
/// over her neck too: the neck is not lifted over it, nor read against it. The second is a split
/// figure's pieces among them, read as the one surface they draw (format §5.14.5; `None` for a
/// figure not split); the first the layers the neck may meet: the topmost of those pieces, standing
/// for them all, or each top of a figure not split.
pub(crate) fn bodies(layers: &[Layer]) -> (Vec<usize>, Option<Vec<usize>>) {
    let face = layers.iter().position(|l| l.role == "face").unwrap_or(layers.len());
    match crate::pieces::split_top(layers) {
        Some(surface) => {
            let split: Vec<usize> = surface.into_iter().filter(|&i| i < face).collect();
            (split.last().copied().into_iter().collect(), Some(split))
        }
        None => ((0..face).filter(|&i| layers[i].role == "topwear" && !crate::shoulder::lining(&layers[i].name)).collect(), None),
    }
}

/// `RigNeckSurface.resolve`: from each layer's `pixels`, her one neck over the one top it meets, if
/// that top is open at the throat and the neck's foot is drawn as its skin.
pub(crate) fn resolve(playback: &Playback, pixels: &Pixels) -> Option<Neck> {
    let layers = &playback.layers;
    let a = &playback.anchors;
    let (face_bottom, neck_bottom) = (a.face.y1 as f64, a.neck_bottom as f64);
    if layers.iter().any(|l| l.role == "collar-front" || l.role == "collar-back") || !face_bottom.is_finite() || !neck_bottom.is_finite() {
        return None;
    }
    let mut necks = layers.iter().enumerate().filter(|(_, l)| l.role == "neck");
    let (neck_id, neck) = necks.next()?;
    if necks.next().is_some() || !Drawing::valid(neck) {
        return None;
    }
    let art = pixels.layer(neck)?;
    let bounds = opaque_bounds(&art).filter(|_| art.height >= 8)?;
    let [nx, ny, nw, nh] = neck.rect();
    let (visible_height, visible_width) = ((bounds.bottom - bounds.top) as f64, (bounds.right - bounds.left) as f64);
    let mut candidates = Vec::new();
    // A lining tucked behind the neck is no body the neck meets. A split figure's top is one body, its
    // topmost piece standing for it, read as the surface its pieces draw (format §5.14.5): of those
    // under her face (`bodies`).
    let (bodies, surface) = bodies(layers);
    let read = |i: usize| match &surface {
        Some(surface) if surface.contains(&i) => crate::pieces::surface_pixels(surface, |j| pixels.layer(&layers[j])),
        _ => pixels.layer(&layers[i]),
    };
    for (body_id, body) in bodies.into_iter().map(|i| (i, &layers[i])) {
        let [bx, by, bw, _] = body.rect();
        if !Drawing::valid(body) || !(bx < nx + nw && bx + bw > nx && by < ny + nh) {
            continue;
        }
        let Some(image) = read(body_id) else { continue };
        let top_drawing = Drawing { layer: body, art: &image };
        let top = ny.max(face_bottom);
        let upper_end = top + (neck_bottom - top).max(0.0) * 0.35;
        let (mut upper, mut covered, mut open_rows, mut open_run) = (0, 0, 0, 0);
        let mut matching = vec![0u8; art.height];
        let (mut blending, mut supported) = (matching.clone(), matching.clone());
        let mut agreement = vec![0u8; art.width * art.height];
        for y in bounds.top..bounds.bottom {
            let wy = ny + (y as f64 + 0.5) / art.height as f64 * nh;
            let (mut row_pixels, mut opaque_pixels, mut matches, mut blend_matches, mut unsupported, mut row_covered) = (0, 0, 0, 0, 0, 0);
            for x in bounds.left..bounds.right {
                let n = (y * art.width + x) * 4;
                if art.pixels[n + 3] < 16 {
                    continue;
                }
                let wx = nx + (x as f64 + 0.5) / art.width as f64 * nw;
                let b = top_drawing.pixel(wx, wy);
                let alpha = b.map_or(0, |b| image.pixels[b + 3]);
                if wy >= top && wy <= upper_end {
                    upper += 1;
                    if alpha >= 16 {
                        covered += 1;
                    }
                }
                row_pixels += 1;
                if alpha >= 16 {
                    row_covered += 1;
                }
                if alpha < 250 {
                    unsupported += 1;
                }
                let Some(b) = b.filter(|_| art.pixels[n + 3] >= 240 && alpha >= 250) else { continue };
                opaque_pixels += 1;
                let d = |c: usize| art.pixels[n + c] as i32 - image.pixels[b + c] as i32;
                let error = d(0) * d(0) * 2 + d(1) * d(1) * 4 + d(2) * d(2);
                let matched = error <= 12 * 12 * 7;
                if error <= 24 * 24 * 7 {
                    blend_matches += 1;
                }
                agreement[y * art.width + x] = if matched { 2 } else { 1 };
                if matched {
                    matches += 1;
                }
            }
            supported[y] = u8::from(row_pixels == 0 || unsupported == 0);
            if wy >= top && wy <= upper_end && row_pixels >= 4 {
                open_run = if (row_covered as f64) / (row_pixels as f64) < 0.2 { open_run + 1 } else { 0 };
                open_rows = open_rows.max(open_run);
            }
            let usable = supported[y] != 0 && opaque_pixels as f64 >= (visible_width * 0.2).max(4.0);
            matching[y] = u8::from(usable && matches as f64 / opaque_pixels as f64 >= 0.85);
            blending[y] = u8::from(usable && blend_matches as f64 / opaque_pixels as f64 >= 0.7);
        }
        let exposed_rows = (neck_bottom - top).max(0.0) / nh * art.height as f64;
        let open_aperture = open_rows as f64 >= (exposed_rows * 0.12).max(3.0);
        let share = covered as f64 / upper as f64;
        if upper < 24 || (share >= 0.5 && (!open_aperture || share >= 0.65)) {
            continue;
        }
        let Some(mut end) = (0..bounds.bottom).rev().find(|&y| matching[y] != 0) else { continue };
        if (end as f64) < bounds.top as f64 + visible_height * 0.85 {
            continue;
        }
        let mut start = end;
        while start as f64 > bounds.top as f64 + visible_height * 0.5 && blending[start - 1] != 0 {
            start -= 1;
        }
        while end + 1 < bounds.bottom && blending[end + 1] != 0 {
            end += 1;
        }
        if supported[start..bounds.bottom].contains(&0) {
            continue;
        }
        let strong = matching[start..=end].iter().filter(|&&m| m != 0).count();
        if strong < 3 || ((end - start + 1) as f64) < (visible_height * 0.08).max(4.0) {
            continue;
        }
        let Some(contour) = contour(art.width, art.height, &bounds, &agreement, start, end) else { continue };
        candidates.push(Neck {
            neck: neck_id,
            body: body_id,
            fade_start: (start as f64 + 0.5) / art.height as f64,
            fade_end: (end as f64 + 0.5) / art.height as f64,
            contour,
            order: Vec::new(),
        });
    }
    if candidates.len() != 1 {
        return None;
    }
    let mut plan = candidates.remove(0);
    plan.order = layout(layers, plan.neck, plan.body, pixels);
    Some(plan)
}

/// `RigNeckSurfaceLayout`: the neck moved just over the top, and the neckwear before it that
/// lies on the neck's foot over the top, with nothing between, lifted just over the neck.
fn layout(layers: &[Layer], neck: usize, body: usize, pixels: &Pixels) -> Vec<usize> {
    let mut ordered: Vec<usize> = (0..layers.len()).collect();
    let (neck_index, body_index) = (neck, body);
    if neck_index < body_index {
        ordered.remove(neck_index);
        ordered.insert(body_index, neck);
    }
    let recovered = ordered.iter().position(|&i| i == neck).unwrap_or(0);
    let lifted: Vec<usize> = (0..recovered)
        .filter(|&index| {
            let accessory = ordered[index];
            layers[accessory].role == "neckwear"
                && layers[accessory].overlaps(&layers[neck])
                && can_lift(layers, accessory, neck, body, &ordered[index + 1..recovered], pixels)
        })
        .map(|index| ordered[index])
        .collect();
    ordered.retain(|i| !lifted.contains(i));
    let at = ordered.iter().position(|&i| i == neck).unwrap_or(0) + 1;
    ordered.splice(at..at, lifted);
    ordered
}

/// `RigNeckSurfaceLayout.canLift`: neckwear lies on the neck's foot where the top is opaque under
/// it, with nothing it crosses on the way up drawn over it.
fn can_lift(layers: &[Layer], accessory: usize, neck: usize, body: usize, crossed: &[usize], pixels: &Pixels) -> bool {
    // A split figure's top: the body is read as the surface its pieces under her face draw (`bodies`).
    let surface = bodies(layers).1;
    let crop = |i: usize| match &surface {
        Some(surface) if i == body => crate::pieces::surface_pixels(surface, |j| pixels.layer(&layers[j])),
        _ => pixels.layer(&layers[i]),
    };
    if ![accessory, neck, body].iter().all(|&i| Drawing::valid(&layers[i])) {
        return false;
    }
    let (Some(art), Some(neck_art), Some(body_art)) = (crop(accessory), crop(neck), crop(body)) else { return false };
    let obstacles: Vec<(usize, Option<Art>)> =
        crossed.iter().copied().filter(|&i| ![accessory, neck, body].contains(&i) && layers[accessory].overlaps(&layers[i])).map(|i| (i, crop(i))).collect();
    if !obstacles.iter().all(|(i, art)| art.is_some() && Drawing::valid(&layers[*i])) {
        return false;
    }
    let obstacles: Vec<Drawing> = obstacles.iter().map(|(i, art)| Drawing { layer: &layers[*i], art: art.as_ref().unwrap() }).collect();
    let (neck_drawing, body_drawing) = (Drawing { layer: &layers[neck], art: &neck_art }, Drawing { layer: &layers[body], art: &body_art });
    let [lx, ly, lw, lh] = layers[accessory].rect();
    let mut contact = 0.0;
    for y in 0..art.height {
        for x in 0..art.width {
            let a = art.pixels[(y * art.width + x) * 4 + 3];
            if a < 16 {
                continue;
            }
            let wx = lx + (x as f64 + 0.5) / art.width as f64 * lw;
            let wy = ly + (y as f64 + 0.5) / art.height as f64 * lh;
            if obstacles.iter().any(|o| o.alpha(wx, wy) >= 16) {
                return false;
            }
            if neck_drawing.alpha(wx, wy) >= 16 && body_drawing.alpha(wx, wy) >= 250 {
                contact += a as f64 / 255.0;
            }
        }
    }
    contact >= 1.0
}
