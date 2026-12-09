//! What her moving head uncovers, repainted at load as a rigger paints it (`RigHiddenMaterial`,
//! hiddenNeck.ts, hiddenHair.ts, hiddenSkin.ts; `RigPixelMasks`): a decomposition paints whatever
//! under what covers it, which shows as her head turns and her fringe sways.
//!
//! - Without a neck turn key, her neck goes on up behind her face as a neck: its sides, read where
//!   it shows whole below her chin, carried straight up, and the rest of what her face hides cleared.
//! - Without turn keys, her back hair behind her head is the inside of her hair in its own shadow:
//!   what her face, ears and neck cover takes one dark tone read from what shows, blending into the
//!   drawn hair at its edge.
//! - Either way, what her front hair and headwear cover of her face takes a colour plane fitted on
//!   the skin that shows near it (its darkest tenth left out), feathered at the edge where that is
//!   lighter (the hair's shadow there goes at once).

use crate::package::{Layer, Playback};
use crate::split::{self, Art};

/// A layer's box in canvas pixels: `[x, y, w, h]`.
type Bounds = [f64; 4];

fn bounds(layer: &Layer) -> Bounds {
    [layer.x as f64, layer.y as f64, layer.w as f64, layer.h as f64]
}

/// Repaints what her head uncovers, in `rgba` (the atlas, straight, `width` × `height`), in the
/// Mac's order (`RigArtworkPlan`): her neck, her back hair, then her face.
pub(crate) fn fill(playback: &Playback, width: usize, height: usize, rgba: &mut [u8]) {
    let layers = &playback.layers;
    let face = layers.iter().find(|l| l.role == "face");
    let keys = playback.turn_keyforms.as_ref();
    let covers = |rgba: &[u8], cover: &dyn Fn(&Layer) -> bool| -> Vec<(Bounds, Art)> {
        layers.iter().filter(|l| cover(l)).filter_map(|l| split::crop(l, width, height, rgba).map(|art| (bounds(l), art))).collect()
    };
    let patch = |layer: &Layer, rgba: &mut [u8], paint: &dyn Fn(&Art) -> Option<Art>| {
        if let Some(image) = split::crop(layer, width, height, rgba)
            && let Some(painted) = paint(&image)
        {
            split::paste(&painted, split::rect(layer, width, height), width, rgba);
        }
    };
    if keys.is_none_or(|k| !k.contains_key("neck"))
        && let (Some(neck), Some(face)) = (layers.iter().find(|l| l.role == "neck"), face)
        && let Some(face_image) = split::crop(face, width, height, rgba)
    {
        patch(neck, rgba, &|image| trim_neck(bounds(neck), image, bounds(face), &face_image));
    }
    if keys.is_none()
        && let Some(back) = layers.iter().find(|l| l.head() && l.role == "back-hair")
    {
        let head = covers(rgba, &|l| ["face", "ears", "neck"].contains(&l.role.as_str()));
        patch(back, rgba, &|image| shade_back_hair(bounds(back), image, &head));
    }
    if let Some(face) = face {
        let hair = covers(rgba, &|l| l.head() && (l.role == "front-hair" || l.role == "headwear"));
        patch(face, rgba, &|image| fill_skin(bounds(face), image, &hair));
        // Above the eyes beside them it is hair: what the side locks cover there goes, and the back
        // hair shows (layerGpuBinding.ts, after the skin is filled).
        if let (Some(l), Some(r)) = (playback.anchors.eye_l, playback.anchors.eye_r) {
            patch(face, rgba, &|image| clear_temples(bounds(face), image, &hair, [l.x0 as f64, l.y0 as f64], [r.x1 as f64, r.y0 as f64]));
        }
    }
}

/// `clearHiddenTemples`: beside the eyes and above them the head is hair, down to the eyes' height.
/// What the hair covers there is cleared, outline and all, so the back hair behind the face shows;
/// a column where skin shows at rest keeps its skin from that height down. Nothing that shows at
/// rest changes. `eye_l` is the left eye's (x0, y0), `eye_r` the right's (x1, y0). None when nothing
/// is cleared.
fn clear_temples(face: Bounds, image: &Art, covers: &[(Bounds, Art)], eye_l: [f64; 2], eye_r: [f64; 2]) -> Option<Art> {
    let (width, height, pixels) = (image.width, image.height, &image.pixels);
    if width < 4 || height < 4 || pixels.len() != width * height * 4 {
        return None;
    }
    let (pixel_x, pixel_y) = (face[2] / width as f64, face[3] / height as f64);
    let count = width * height;
    let covered = covered(face, width, height, covers, 230);
    // The highest skin that shows in each column.
    let seen: Vec<i64> = (0..width).map(|x| (0..height).find(|&y| covered[y * width + x] == 0 && pixels[(y * width + x) * 4 + 3] > 192).unwrap_or(height) as i64).collect();
    let reach = js_round(8.0 / pixel_x).max(0) as usize;
    let mut temple = vec![0u8; count];
    let mut any = false;
    for x in 0..width {
        let canvas_x = face[0] + (x as f64 + 0.5) * pixel_x;
        let eye_y = if canvas_x < eye_l[0] {
            eye_l[1]
        } else if canvas_x > eye_r[0] {
            eye_r[1]
        } else {
            continue;
        };
        let mut limit = (height as i64).min(((eye_y - face[1]) / pixel_y).floor() as i64);
        for &skin in &seen[x.saturating_sub(reach)..=(x + reach).min(width - 1)] {
            limit = limit.min(skin);
        }
        for y in 0..limit.max(0) as usize {
            let p = y * width + x;
            if covered[p] != 0 && pixels[p * 4 + 3] > 0 {
                temple[p] = 1;
                any = true;
            }
        }
    }
    if !any {
        return None;
    }
    // It fades in from the skin that stays, and goes all at once out to the drawing's edge.
    let cleared: Vec<u8> = (0..count).map(|p| (temple[p] != 0 || pixels[p * 4 + 3] == 0) as u8).collect();
    let distance = inside_distance(&cleared, width, height);
    let feather = (6.0 / pixel_x).max(1.0);
    let mut out = pixels.clone();
    for p in 0..count {
        if temple[p] != 0 {
            out[p * 4 + 3] = byte(pixels[p * 4 + 3] as f64 * (1.0 - (distance[p] as f64 / feather).min(1.0)));
        }
    }
    Some(Art { width, height, pixels: out })
}

/// `trimNeck`: none when her face hides none of her neck, or too little of it shows whole.
fn trim_neck(neck: Bounds, image: &Art, face: Bounds, face_image: &Art) -> Option<Art> {
    let (width, height, pixels) = (image.width, image.height, &image.pixels);
    if width < 2 || height < 2 || pixels.len() != width * height * 4 || face_image.pixels.len() != face_image.width * face_image.height * 4 {
        return None;
    }
    let canvas_x = |column: usize| neck[0] + (column as f64 + 0.5) * neck[2] / width as f64;
    let canvas_y = |line: usize| neck[1] + (line as f64 + 0.5) * neck[3] / height as f64;
    let face_covers = |x: f64, y: f64| {
        let fx = ((x - face[0]) / face[2] * face_image.width as f64).floor();
        let fy = ((y - face[1]) / face[3] * face_image.height as f64).floor();
        fx >= 0.0
            && fy >= 0.0
            && fx < face_image.width as f64
            && fy < face_image.height as f64
            && face_image.pixels[(fy as usize * face_image.width + fx as usize) * 4 + 3] >= 128
    };
    let (mut spans, mut hidden) = (Vec::new(), false);
    for line in 0..height {
        let y = canvas_y(line);
        let (mut left, mut right) = (f64::INFINITY, f64::NEG_INFINITY);
        for column in (0..width).filter(|c| pixels[(line * width + c) * 4 + 3] >= 128) {
            let x = canvas_x(column);
            if face_covers(x, y) {
                hidden = true;
                continue;
            }
            left = left.min(x);
            right = right.max(x);
        }
        if right - left > 2.0 {
            spans.push((y, left, right));
        }
    }
    if !hidden || spans.len() < 3 {
        return None;
    }
    // Beside the jaw a sliver of neck can show rows before the chin ends; those are not its sides.
    let mut widths: Vec<f64> = spans.iter().map(|s| s.2 - s.1).collect();
    widths.sort_by(f64::total_cmp);
    let typical = widths[widths.len() / 2];
    let whole: Vec<(f64, f64, f64)> = spans.into_iter().filter(|s| s.2 - s.1 >= 0.7 * typical).collect();
    if whole.len() < 3 {
        return None;
    }
    let read = &whole[..(js_round(whole.len() as f64 * 0.3).max(3) as usize).min(whole.len())];
    let left_side = fit_line(read.iter().map(|s| (s.0, s.1)));
    let right_side = fit_line(read.iter().map(|s| (s.0, s.2)));
    let (top_y, read_width) = (read[0].0, read[0].2 - read[0].1);
    let mut out = pixels.clone();
    for line in 0..height {
        let y = canvas_y(line);
        let rise = y.min(top_y);
        let (left, right) = (left_side(rise), right_side(rise));
        let (middle, half) = ((left + right) / 2.0, ((right - left) / 2.0).min(read_width * 1.3 / 2.0));
        let (left, right) = (middle - half, middle + half);
        for column in 0..width {
            let at = (line * width + column) * 4 + 3;
            if out[at] == 0 {
                continue;
            }
            let x = canvas_x(column);
            if !face_covers(x, y) {
                continue;
            }
            let outside = (left - x).max(x - right);
            if outside > 0.0 {
                out[at] = byte(out[at] as f64 * (1.0 - outside / 2.0).max(0.0));
            }
        }
    }
    Some(Art { width, height, pixels: out })
}

/// The least-squares line through `(t, value)` pairs.
fn fit_line(points: impl Iterator<Item = (f64, f64)>) -> impl Fn(f64) -> f64 {
    let (mut n, mut st, mut sv, mut stt, mut stv) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for (t, v) in points {
        n += 1.0;
        st += t;
        sv += v;
        stt += t * t;
        stv += t * v;
    }
    let denominator = n * stt - st * st;
    let slope = if denominator.abs() > 1e-9 { (n * stv - st * sv) / denominator } else { 0.0 };
    let intercept = (sv - slope * st) / n;
    move |t| intercept + slope * t
}

/// `shadeBackHair`: none when nothing of the back hair is covered or too little of it shows.
fn shade_back_hair(hair: Bounds, image: &Art, head: &[(Bounds, Art)]) -> Option<Art> {
    let (width, height, pixels) = (image.width, image.height, &image.pixels);
    if width < 4 || height < 4 || pixels.len() != width * height * 4 {
        return None;
    }
    let pixel_x = hair[2] / width as f64;
    let count = width * height;
    let covered = covered(hair, width, height, head, 230);
    let (mut shows, mut hidden) = (Vec::new(), 0);
    for p in (0..count).filter(|p| pixels[p * 4 + 3] >= 250) {
        if covered[p] != 0 {
            hidden += 1;
        } else {
            shows.push(p);
        }
    }
    if hidden == 0 || shows.len() < 200 {
        return None;
    }
    // A stable sort, as `Array.prototype.sort` is: equal tones keep pixel order.
    let mut order = shows.clone();
    order.sort_by(|a, b| light(pixels, *a).total_cmp(&light(pixels, *b)));
    let shadow = &order[(order.len() as f64 * 0.05).floor() as usize..(order.len() as f64 * 0.15).ceil() as usize];
    let inner: Vec<f64> = (0..3).map(|c| shadow.iter().map(|p| pixels[p * 4 + c] as f64).sum::<f64>() / shadow.len() as f64).collect();
    let distance = inside_distance(&covered, width, height);
    let feather = (8.0 / pixel_x).max(1.0);
    let mut out = pixels.clone();
    for p in (0..count).filter(|p| covered[*p] != 0 && pixels[p * 4 + 3] != 0) {
        let weight = (distance[p] as f64 / feather).min(1.0);
        for (c, tone) in inner.iter().enumerate() {
            out[p * 4 + c] = byte(pixels[p * 4 + c] as f64 * (1.0 - weight) + tone * weight);
        }
    }
    Some(Art { width, height, pixels: out })
}

/// `fillSkin`: none when nothing of the face is covered or too little skin shows near it.
fn fill_skin(face: Bounds, image: &Art, covers: &[(Bounds, Art)]) -> Option<Art> {
    let (width, height, pixels) = (image.width, image.height, &image.pixels);
    if width < 4 || height < 4 || pixels.len() != width * height * 4 {
        return None;
    }
    let pixel_x = face[2] / width as f64;
    let count = width * height;
    let covered = covered(face, width, height, covers, 230);
    let hidden: Vec<u8> = (0..count).map(|p| (covered[p] != 0 && pixels[p * 4 + 3] > 64) as u8).collect();
    if !hidden.contains(&1) {
        return None;
    }
    let reach = (js_round(0.2 * face[2] / pixel_x) as usize).max(1);
    let near_hidden = spread(&hidden, width, height, reach, 1);
    let edge = (js_round(4.0 / pixel_x) as usize).max(1);
    let opaque: Vec<u8> = (0..count).map(|p| (pixels[p * 4 + 3] > 250) as u8).collect();
    let inner = spread(&opaque, width, height, edge, 0);
    let (mut samples, mut lightness) = (Vec::new(), Vec::new());
    for p in 0..count {
        if inner[p] != 0 && covered[p] == 0 && near_hidden[p] != 0 {
            samples.push(p);
            lightness.push(light(pixels, p));
        }
    }
    if samples.len() < 200 {
        return None;
    }
    let shadow = quantile(&lightness, 0.1);
    let skin: Vec<usize> = samples.iter().zip(&lightness).filter(|(_, l)| **l >= shadow).map(|(p, _)| *p).collect();
    let field: Vec<Plane> = (0..3).map(|c| fit_plane(&skin, pixels, c, width, height)).collect();
    let distance = inside_distance(&hidden, width, height);
    let feather = (6.0 / pixel_x).max(1.0);
    let mut out = pixels.clone();
    for p in 0..count {
        if hidden[p] == 0 {
            continue;
        }
        let (x, y) = ((p % width) as f64, (p / width) as f64);
        let value: Vec<f64> = field.iter().map(|plane| plane.low.max(plane.high.min(plane.a + plane.b * x + plane.c * y))).collect();
        // hiddenSkin.ts:91 (3f8a878d9): the edge of what is hidden is where the hair's shadow is
        // darkest, so a pixel darker than the fitted skin goes all at once instead of feathering.
        let darker = light(pixels, p) < value[0] * 0.299 + value[1] * 0.587 + value[2] * 0.114;
        let weight = if darker { 1.0 } else { (distance[p] as f64 / feather).min(1.0) };
        for (c, value) in value.iter().enumerate() {
            out[p * 4 + c] = byte(pixels[p * 4 + c] as f64 * (1.0 - weight) + value * weight);
        }
    }
    Some(Art { width, height, pixels: out })
}

/// A colour channel as `a + b·x + c·y` over the drawing's pixels, kept between its 5th and 95th
/// percentiles.
struct Plane {
    a: f64,
    b: f64,
    c: f64,
    low: f64,
    high: f64,
}

/// Least squares on centred, scaled coordinates (`fitPlane`).
fn fit_plane(samples: &[usize], pixels: &[u8], channel: usize, width: usize, height: usize) -> Plane {
    let (mut n, mut sx, mut sy, mut sxx, mut syy, mut sxy, mut sv, mut sxv, mut syv) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    let mut values = Vec::with_capacity(samples.len());
    for &p in samples {
        let x = (p % width) as f64 / width as f64 - 0.5;
        let y = (p / width) as f64 / height as f64 - 0.5;
        let v = pixels[p * 4 + channel] as f64;
        values.push(v);
        n += 1.0;
        sx += x;
        sy += y;
        sxx += x * x;
        syy += y * y;
        sxy += x * y;
        sv += v;
        sxv += x * v;
        syv += y * v;
    }
    let (s0, s1, s2) = solve3([[n, sx, sy], [sx, sxx, sxy], [sy, sxy, syy]], [sv, sxv, syv]);
    Plane { a: s0 - s1 * 0.5 - s2 * 0.5, b: s1 / width as f64, c: s2 / height as f64, low: quantile(&values, 0.05), high: quantile(&values, 0.95) }
}

/// Cramer's rule; a singular system keeps the mean.
pub(crate) fn solve3(m: [[f64; 3]; 3], v: [f64; 3]) -> (f64, f64, f64) {
    let det = |q: [[f64; 3]; 3]| {
        q[0][0] * (q[1][1] * q[2][2] - q[1][2] * q[2][1]) - q[0][1] * (q[1][0] * q[2][2] - q[1][2] * q[2][0]) + q[0][2] * (q[1][0] * q[2][1] - q[1][1] * q[2][0])
    };
    let d = det(m);
    if d.abs() < 1e-9 {
        return (v[0] / m[0][0].max(1.0), 0.0, 0.0);
    }
    let replace = |column: usize| {
        let mut q = m;
        for (r, row) in q.iter_mut().enumerate() {
            row[column] = v[r];
        }
        q
    };
    (det(replace(0)) / d, det(replace(1)) / d, det(replace(2)) / d)
}

pub(crate) fn quantile(values: &[f64], share: f64) -> f64 {
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    sorted[((share * sorted.len() as f64).floor().max(0.0) as usize).min(sorted.len() - 1)]
}

fn light(pixels: &[u8], p: usize) -> f64 {
    pixels[p * 4] as f64 * 0.299 + pixels[p * 4 + 1] as f64 * 0.587 + pixels[p * 4 + 2] as f64 * 0.114
}

/// `Math.round`.
pub(crate) fn js_round(x: f64) -> i64 {
    let r = x.floor();
    if x - r >= 0.5 { r as i64 + 1 } else { r as i64 }
}

/// `Math.round`, then a `Uint8ClampedArray` store.
pub(crate) fn byte(value: f64) -> u8 {
    if !value.is_finite() {
        return if value > 0.0 { 255 } else { 0 };
    }
    js_round(value).clamp(0, 255) as u8
}

/// Which pixels of a `width` × `height` drawing over `face` the covers hide with at least
/// `threshold` alpha, sampled at pixel centres (`RigPixelMasks.covered`).
fn covered(face: Bounds, width: usize, height: usize, covers: &[(Bounds, Art)], threshold: u8) -> Vec<u8> {
    let (pixel_x, pixel_y) = (face[2] / width as f64, face[3] / height as f64);
    let mut out = vec![0u8; width * height];
    for (layer, art) in covers {
        if art.pixels.len() != art.width * art.height * 4 {
            continue;
        }
        for y in 0..height {
            let ay = ((face[1] + (y as f64 + 0.5) * pixel_y - layer[1]) / layer[3] * art.height as f64).floor();
            if !(ay >= 0.0 && ay < art.height as f64) {
                continue;
            }
            for x in 0..width {
                let ax = ((face[0] + (x as f64 + 0.5) * pixel_x - layer[0]) / layer[2] * art.width as f64).floor();
                if !(ax >= 0.0 && ax < art.width as f64) {
                    continue;
                }
                if art.pixels[(ay as usize * art.width + ax as usize) * 4 + 3] >= threshold {
                    out[y * width + x] = 1;
                }
            }
        }
    }
    out
}

/// Chessboard dilation (`value` 1) or erosion (`value` 0) by `radius`, rows then columns.
pub(crate) fn spread(mask: &[u8], width: usize, height: usize, radius: usize, value: u8) -> Vec<u8> {
    let other = 1 - value;
    let far: i64 = 1 << 40;
    let radius = radius as i64;
    let mut rows = vec![0u8; mask.len()];
    for y in 0..height {
        let mut last = -far;
        for x in 0..width {
            if mask[y * width + x] == value {
                last = x as i64;
            }
            rows[y * width + x] = if x as i64 - last <= radius { value } else { other };
        }
        last = far;
        for x in (0..width).rev() {
            if mask[y * width + x] == value {
                last = x as i64;
            }
            if last - x as i64 <= radius {
                rows[y * width + x] = value;
            }
        }
    }
    let mut out = vec![0u8; mask.len()];
    for x in 0..width {
        let mut last = -far;
        for y in 0..height {
            if rows[y * width + x] == value {
                last = y as i64;
            }
            out[y * width + x] = if y as i64 - last <= radius { value } else { other };
        }
        last = far;
        for y in (0..height).rev() {
            if rows[y * width + x] == value {
                last = y as i64;
            }
            if last - y as i64 <= radius {
                out[y * width + x] = value;
            }
        }
    }
    out
}

/// Pixels from the nearest pixel outside `mask`, two-pass chamfer (`insideDistance`).
pub(crate) fn inside_distance(mask: &[u8], width: usize, height: usize) -> Vec<f32> {
    let far = (width + height) as f32;
    let mut d: Vec<f32> = mask.iter().map(|&m| if m != 0 { far } else { 0.0 }).collect();
    for y in 0..height {
        for x in 0..width {
            let p = y * width + x;
            if mask[p] == 0 {
                continue;
            }
            if x > 0 {
                d[p] = d[p].min(d[p - 1] + 1.0);
            }
            if y > 0 {
                d[p] = d[p].min(d[p - width] + 1.0);
            }
        }
    }
    for y in (0..height).rev() {
        for x in (0..width).rev() {
            let p = y * width + x;
            if mask[p] == 0 {
                continue;
            }
            if x + 1 < width {
                d[p] = d[p].min(d[p + 1] + 1.0);
            }
            if y + 1 < height {
                d[p] = d[p].min(d[p + width] + 1.0);
            }
        }
    }
    d
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 60×60 face of skin shaded left to right, with scribbles where a fringe covers its top.
    fn face() -> Art {
        let (width, height) = (60, 60);
        let mut pixels = vec![0u8; width * height * 4];
        for y in 0..height {
            for x in 0..width {
                let skin = [240 - x as u8 / 2, 210 - x as u8 / 2, 200, 255];
                let scribble = y < 20 && (x + y) % 5 == 0;
                pixels[(y * width + x) * 4..][..4].copy_from_slice(if scribble { &[40, 20, 60, 255] } else { &skin });
            }
        }
        Art { width, height, pixels }
    }

    fn fringe() -> (Bounds, Art) {
        let (width, height) = (60, 20);
        ([0.0, 0.0, 60.0, 20.0], Art { width, height, pixels: [200, 120, 150, 255].repeat(width * height) })
    }

    #[test]
    fn her_neck_goes_on_up_behind_her_face_as_a_neck() {
        // Below her chin (y 30) the neck shows 10…30 wide; behind her face it was drawn full width.
        let (width, height) = (40, 60);
        let mut pixels = vec![0u8; width * height * 4];
        for y in 0..height {
            for x in 0..width {
                if y < 30 || (10..30).contains(&x) {
                    pixels[(y * width + x) * 4..][..4].copy_from_slice(&[230, 200, 190, 255]);
                }
            }
        }
        let neck = Art { width, height, pixels };
        let face = Art { width: 40, height: 30, pixels: [240, 210, 200, 255].repeat(40 * 30) };
        let trimmed = trim_neck([0.0, 0.0, 40.0, 60.0], &neck, [0.0, 0.0, 40.0, 30.0], &face).expect("her face hides her neck");
        let alpha = |a: &Art, x: usize, y: usize| a.pixels[(y * a.width + x) * 4 + 3];
        // Behind her face, outside her neck's sides, cleared; inside kept; a pixel out, half.
        assert_eq!((alpha(&trimmed, 0, 10), alpha(&trimmed, 20, 10), alpha(&trimmed, 9, 10)), (0, 255, 128));
        // Below her chin, as drawn.
        assert_eq!((alpha(&trimmed, 20, 40), alpha(&trimmed, 0, 40)), (255, 0));
        // Nothing hidden, nothing to do.
        assert!(trim_neck([0.0, 0.0, 40.0, 60.0], &neck, [100.0, 0.0, 40.0, 30.0], &face).is_none());
    }

    #[test]
    fn her_back_hair_behind_her_head_is_its_own_shadow() {
        // Back hair lighter to the right; her face covers its middle.
        let (width, height) = (40, 40);
        let mut pixels = vec![0u8; width * height * 4];
        for y in 0..height {
            for x in 0..width {
                pixels[(y * width + x) * 4..][..4].copy_from_slice(&[100 + x as u8, 60 + x as u8, 80 + x as u8, 255]);
            }
        }
        let hair = Art { width, height, pixels };
        let face = ([10.0, 10.0, 20.0, 20.0], Art { width: 20, height: 20, pixels: [240, 210, 200, 255].repeat(400) });
        let shaded = shade_back_hair([0.0, 0.0, 40.0, 40.0], &hair, &[face]).expect("her face covers her back hair");
        let at = |a: &Art, x: usize, y: usize| a.pixels[(y * a.width + x) * 4..][..4].to_vec();
        // Deep behind her face, the tone of its darkest tenth but one (columns 1…4 of what shows).
        let deep = at(&shaded, 20, 20);
        assert!((101..=104).contains(&deep[0]) && deep[3] == 255, "{deep:?}");
        // At the edge, mostly as drawn; what shows, untouched.
        assert!(at(&shaded, 10, 20)[0] > 105);
        assert_eq!(at(&shaded, 35, 5), at(&hair, 35, 5));
    }

    #[test]
    fn her_temples_under_her_side_locks_clear_as_the_reference_clears_them() {
        let all: serde_json::Value = serde_json::from_str(include_str!("../fixtures/figure-oracle.json")).unwrap();
        let art = |v: &serde_json::Value| Art { width: v["width"].as_u64().unwrap() as usize, height: v["height"].as_u64().unwrap() as usize, pixels: crate::tests_support::base64(v["pixels"].as_str().unwrap()) };
        let bounds = |v: &serde_json::Value| ["x", "y", "w", "h"].map(|k| v[k].as_f64().unwrap());
        let cases = all["temples"].as_array().unwrap();
        assert_eq!(cases.len(), 9);
        for (n, c) in cases.iter().enumerate() {
            let covers: Vec<(Bounds, Art)> = c["covers"].as_array().unwrap().iter().map(|v| (bounds(&v["layer"]), art(v))).collect();
            let eye = |e: &serde_json::Value, x: &str| [e[x].as_f64().unwrap(), e["y0"].as_f64().unwrap()];
            let got = clear_temples(bounds(&c["face"]), &art(&c["image"]), &covers, eye(&c["eyeL"], "x0"), eye(&c["eyeR"], "x1"));
            let want = c["out"].as_str().map(crate::tests_support::base64);
            assert_eq!(got.map(|a| a.pixels), want, "case {n}");
        }
    }

    #[test]
    fn what_the_fringe_covers_of_her_face_becomes_skin_and_what_shows_stays() {
        let image = face();
        let plain = fill_skin([0.0, 0.0, 60.0, 60.0], &image, &[fringe()]).expect("a fringe covers her forehead");
        let at = |a: &Art, x: usize, y: usize| a.pixels[(y * a.width + x) * 4..][..3].to_vec();
        // A scribble deep under the fringe is skin now, shaded as the skin beside it.
        assert_eq!(at(&image, 10, 10), vec![40, 20, 60]);
        let filled = at(&plain, 10, 10);
        assert!(filled[0] > 200 && filled[2] > 180, "{filled:?}");
        // One at the fringe's edge too: darker than the skin, it is not feathered in.
        assert_eq!(at(&image, 1, 19), vec![40, 20, 60]);
        let edge = at(&plain, 1, 19);
        assert!(edge[0] > 200 && edge[2] > 180, "{edge:?}");
        // What shows is untouched.
        assert_eq!(at(&plain, 30, 40), at(&image, 30, 40));
        // Nothing covered, nothing to do.
        assert!(fill_skin([0.0, 0.0, 60.0, 60.0], &image, &[]).is_none());
    }
}
