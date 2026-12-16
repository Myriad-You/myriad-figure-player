//! Jewellery catching the light (accessoryGlintSpots.ts, accessoryGlint.ts): the few highlights
//! painted on an earring, a hair ornament or a necklace, found in the layer's own pixels when the
//! package is loaded, and now and then one of them flaring into a small four-pointed star that
//! fades. It glints as the piece moves (her head turning, the earring swinging), as a real
//! reflection sweeps across it, and once in a while when she is still; two at most at once across
//! the figure. The star is drawn right after its piece, held where the highlight is on the piece's
//! mesh as drawn, so it swings, turns and fades with it, and what is drawn over the piece covers it.
//!
//! Values follow the reference player's arithmetic: its `Float32Array`s are `f32` here, the rest
//! `f64`, and `Math.hypot` is its own (`js_hypot`).

/// The roles that glint: what is worn as jewellery.
pub const GLINT_ROLES: [&str; 3] = ["earwear", "headwear", "neckwear"];

/// A highlight is near white: L* (as 0–255) above this, HSV saturation (0–255) below.
const LIGHTNESS: f64 = 215.0;
const SATURATION: f64 = 80.0;
/// ...and stands out from what is round it by this much L*, over a blur of this many pixels.
const CONTRAST: f64 = 25.0;
const SURROUND_SIGMA: f64 = 3.0;
/// A pixel of the piece, not its soft edge.
const SOLID_ALPHA: u8 = 200;
/// Its share of the piece's solid pixels, and at least this many pixels.
const MAX_SHARE: f64 = 0.03;
const MIN_PIXELS: usize = 3;
/// How fully it fills its convex hull: a dab, not a streak along an edge.
const MIN_SOLIDITY: f64 = 0.75;
/// It lies this many pixels inside the piece.
const INSET: usize = 2;
/// At most this many a piece, this far apart as a share of its diagonal, a second only as strong
/// as this share of the first.
const MAX_SPOTS: usize = 2;
const MIN_SPACING: f64 = 0.15;
const NEXT_SHARE: f64 = 0.7;
/// This many dabs alike on one piece are a printed pattern, not a shine: none glints.
const PATTERN: usize = 5;

/// A highlight worth a glint.
#[derive(Debug, Clone, PartialEq)]
pub struct Spot {
    /// Its centre on the canvas, at rest.
    pub x: f64,
    pub y: f64,
    /// Its radius on the canvas.
    pub radius: f64,
    /// Its own colour, straight, 0–1.
    pub color: [f64; 3],
    /// How strongly it stands out: the stronger glints more often.
    pub score: f64,
}

/// `Math.hypot` of two numbers as the reference runtime computes it: scaled by the larger, the
/// squares summed with Kahan's compensation.
pub(crate) fn js_hypot(a: f64, b: f64) -> f64 {
    js_hypot_of([a, b])
}

/// `Math.hypot` of any count of numbers as the reference runtime computes it (V8's `MathHypot`): infinity if one is,
/// else NaN if one is, else scaled by the largest, the squares summed in turn with Kahan's compensation.
pub(crate) fn js_hypot_of<const N: usize>(values: [f64; N]) -> f64 {
    let values = values.map(f64::abs);
    if values.iter().any(|v| v.is_infinite()) {
        return f64::INFINITY;
    }
    if values.iter().any(|v| v.is_nan()) {
        return f64::NAN;
    }
    let max = values.iter().fold(0.0f64, |max, &v| if v > max { v } else { max });
    if max == 0.0 {
        return 0.0;
    }
    let (mut sum, mut compensation) = (0.0f64, 0.0f64);
    for v in values {
        let n = v / max;
        let summand = n * n - compensation;
        let preliminary = sum + summand;
        compensation = (preliminary - sum) - summand;
        sum = preliminary;
    }
    sum.sqrt() * max
}

/// The highlights worth a glint on a layer of `role` drawn at `(x, y, w, h)` on the canvas, from
/// its pixels (straight RGBA, `width` × `height`) as cropped from the atlas; strongest first.
pub fn find_spots(role: &str, [sx, sy, sw, sh]: [f64; 4], pixels: &[u8], width: usize, height: usize) -> Vec<Spot> {
    if !GLINT_ROLES.contains(&role) || sw.is_nan() || sw <= 0.0 || sh.is_nan() || sh <= 0.0 {
        return Vec::new();
    }
    let count = width * height;
    if count == 0 || pixels.len() < count * 4 {
        return Vec::new();
    }
    let mut solid = vec![0u8; count];
    let mut lightness = vec![0f32; count];
    let mut weighted = vec![0f32; count];
    let mut cover = vec![0f32; count];
    let mut solid_count = 0usize;
    for index in 0..count {
        let o = index * 4;
        lightness[index] = l_star(pixels[o], pixels[o + 1], pixels[o + 2]) as f32;
        if pixels[o + 3] > SOLID_ALPHA {
            solid[index] = 1;
            cover[index] = 1.0;
            weighted[index] = lightness[index];
            solid_count += 1;
        }
    }
    if solid_count == 0 {
        return Vec::new();
    }
    let surround = blur(&weighted, width, height, SURROUND_SIGMA);
    let surround_cover = blur(&cover, width, height, SURROUND_SIGMA);
    let mut candidate = vec![0u8; count];
    let mut contrast = vec![0f32; count];
    for index in 0..count {
        if solid[index] == 0 || lightness[index] as f64 <= LIGHTNESS {
            continue;
        }
        let o = index * 4;
        if saturation(pixels[o], pixels[o + 1], pixels[o + 2]) >= SATURATION {
            continue;
        }
        let around = if surround_cover[index] > 0.0 { surround[index] as f64 / surround_cover[index] as f64 } else { 0.0 };
        contrast[index] = (lightness[index] as f64 - around) as f32;
        if contrast[index] as f64 > CONTRAST {
            candidate[index] = 1;
        }
    }
    let inside = shrink(&solid, width, height, INSET);
    let (scale_x, scale_y) = (sw / width as f64, sh / height as f64);
    let mut found: Vec<Spot> = Vec::new();
    for piece in pieces(&candidate, width, height) {
        if piece.len() < MIN_PIXELS || piece.len() as f64 > (MIN_PIXELS as f64).max(solid_count as f64 * MAX_SHARE) {
            continue;
        }
        if !piece.iter().all(|&i| inside[i] != 0) || solidity(&piece, width) < MIN_SOLIDITY {
            continue;
        }
        let (mut x, mut y, mut stand_out, mut color) = (0.0f64, 0.0f64, 0.0f64, [0.0f64; 3]);
        for &index in &piece {
            x += (index % width) as f64 + 0.5;
            y += (index / width) as f64 + 0.5;
            stand_out += contrast[index] as f64;
            for (c, sum) in color.iter_mut().enumerate() {
                *sum += pixels[index * 4 + c] as f64 / 255.0;
            }
        }
        let n = piece.len() as f64;
        found.push(Spot {
            x: sx + (x / n) * scale_x,
            y: sy + (y / n) * scale_y,
            radius: (n / std::f64::consts::PI).sqrt() * (scale_x * scale_y).sqrt(),
            color: color.map(|c| c / n),
            score: (stand_out / n) * n.sqrt(),
        });
    }
    // Stable, as the reference runtime's sort.
    found.sort_by(|a, b| (b.score - a.score).partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal));
    if let Some(first) = found.first()
        && found.iter().filter(|s| s.score >= first.score * NEXT_SHARE).count() >= PATTERN
    {
        return Vec::new();
    }
    let spacing = MIN_SPACING * js_hypot(sw, sh);
    let mut kept: Vec<Spot> = Vec::new();
    for spot in found {
        if kept.len() >= MAX_SPOTS || (!kept.is_empty() && spot.score < kept[0].score * NEXT_SHARE) {
            break;
        }
        if kept.iter().all(|o| js_hypot(o.x - spot.x, o.y - spot.y) >= spacing) {
            kept.push(spot);
        }
    }
    kept
}

/// Where a point lies in a mesh at rest: a triangle (its first index's place in the indices) and
/// its weights there.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    pub triangle: usize,
    pub weights: [f64; 3],
}

/// The triangle of `indices` over `rest` that holds `(x, y)`, or the nearest one; none without any.
pub fn place_in_mesh(rest: &[[f32; 2]], indices: &[u32], x: f64, y: f64) -> Option<Place> {
    let mut best = None;
    let mut best_outside = f64::INFINITY;
    let mut triangle = 0;
    while triangle + 2 < indices.len() {
        let at = |k: usize| rest.get(indices[triangle + k] as usize).map(|p| [p[0] as f64, p[1] as f64]);
        let (Some(a), Some(b), Some(c)) = (at(0), at(1), at(2)) else {
            triangle += 3;
            continue;
        };
        let (v0x, v0y, v1x, v1y) = (b[0] - a[0], b[1] - a[1], c[0] - a[0], c[1] - a[1]);
        let denominator = v0x * v1y - v1x * v0y;
        if denominator.abs() >= 1e-9 {
            let (px, py) = (x - a[0], y - a[1]);
            let u = (px * v1y - v1x * py) / denominator;
            let v = (v0x * py - px * v0y) / denominator;
            let w = 1.0 - u - v;
            let outside = (-u).max(0.0) + (-v).max(0.0) + (-w).max(0.0);
            if outside < best_outside {
                best_outside = outside;
                best = Some(Place { triangle, weights: [w, u, v] });
                if outside == 0.0 {
                    break;
                }
            }
        }
        triangle += 3;
    }
    best
}

/// The place's point in `positions` (moved as `rest` was laid out).
pub fn point_at(positions: &[[f32; 2]], indices: &[u32], place: &Place) -> [f64; 2] {
    let p = |k: usize| positions[indices[place.triangle + k] as usize];
    let ([a, b, c], [wa, wb, wc]) = ([p(0), p(1), p(2)], place.weights);
    [a[0] as f64 * wa + b[0] as f64 * wb + c[0] as f64 * wc, a[1] as f64 * wa + b[1] as f64 * wb + c[1] as f64 * wc]
}

/// How the triangle of `place` has been carried from `rest` to `positions`: its linear part, the
/// columns where a step across and a step down at rest went.
fn carried(rest: &[[f32; 2]], positions: &[[f32; 2]], indices: &[u32], place: &Place) -> [[f64; 2]; 2] {
    let at = |v: &[[f32; 2]], k: usize| {
        let p = v[indices[place.triangle + k] as usize];
        [p[0] as f64, p[1] as f64]
    };
    let (r, q) = ([at(rest, 0), at(rest, 1), at(rest, 2)], [at(positions, 0), at(positions, 1), at(positions, 2)]);
    let (r1, r2) = ([r[1][0] - r[0][0], r[1][1] - r[0][1]], [r[2][0] - r[0][0], r[2][1] - r[0][1]]);
    let (q1, q2) = ([q[1][0] - q[0][0], q[1][1] - q[0][1]], [q[2][0] - q[0][0], q[2][1] - q[0][1]]);
    let det = r1[0] * r2[1] - r2[0] * r1[1];
    if det.abs() < 1e-12 {
        return [[1.0, 0.0], [0.0, 1.0]];
    }
    // [q1 q2] · [r1 r2]⁻¹, column by column.
    let inv = [[r2[1] / det, -r1[1] / det], [-r2[0] / det, r1[0] / det]];
    [[q1[0] * inv[0][0] + q2[0] * inv[0][1], q1[1] * inv[0][0] + q2[1] * inv[0][1]], [q1[0] * inv[1][0] + q2[0] * inv[1][1], q1[1] * inv[1][0] + q2[1] * inv[1][1]]]
}

fn pieces(mask: &[u8], width: usize, height: usize) -> Vec<Vec<usize>> {
    let count = width * height;
    let mut seen = vec![0u8; mask.len()];
    let mut stack: Vec<usize> = Vec::new();
    let mut result = Vec::new();
    for start in 0..mask.len() {
        if mask[start] == 0 || seen[start] != 0 {
            continue;
        }
        let mut piece = Vec::new();
        seen[start] = 1;
        stack.push(start);
        while let Some(index) = stack.pop() {
            piece.push(index);
            let x = index % width;
            let near = [
                if x > 0 { index as isize - 1 } else { -1 },
                if x < width - 1 { index as isize + 1 } else { -1 },
                index as isize - width as isize,
                (index + width) as isize,
            ];
            for next in near {
                if next < 0 || next as usize >= count || seen[next as usize] != 0 || mask[next as usize] == 0 {
                    continue;
                }
                seen[next as usize] = 1;
                stack.push(next as usize);
            }
        }
        result.push(piece);
    }
    result
}

fn shrink(mask: &[u8], width: usize, height: usize, by: usize) -> Vec<u8> {
    let mut current = mask.to_vec();
    for _ in 0..by {
        let mut next = vec![0u8; current.len()];
        for y in 0..height {
            for x in 0..width {
                let i = y * width + x;
                if current[i] == 0 || x == 0 || y == 0 || x == width - 1 || y == height - 1 {
                    continue;
                }
                next[i] = current[i - 1] & current[i + 1] & current[i - width] & current[i + width] & current[i - width - 1] & current[i - width + 1] & current[i + width - 1] & current[i + width + 1];
            }
        }
        current = next;
    }
    current
}

/// A separable Gaussian, edges clamped, through `f32` as the reference's arrays hold it.
fn blur(image: &[f32], width: usize, height: usize, sigma: f64) -> Vec<f32> {
    let radius = (sigma * 3.0).ceil() as isize;
    let mut kernel = vec![0f32; (radius * 2 + 1) as usize];
    let mut sum = 0.0f64;
    for i in -radius..=radius {
        let value = (-((i * i) as f64) / (2.0 * sigma * sigma)).exp();
        kernel[(i + radius) as usize] = value as f32;
        sum += value;
    }
    for k in &mut kernel {
        *k = (*k as f64 / sum) as f32;
    }
    let (w, h) = (width as isize, height as isize);
    let mut across = vec![0f32; image.len()];
    let mut out = vec![0f32; image.len()];
    for y in 0..h {
        for x in 0..w {
            let mut value = 0.0f64;
            for i in -radius..=radius {
                value += image[(y * w + (x + i).clamp(0, w - 1)) as usize] as f64 * kernel[(i + radius) as usize] as f64;
            }
            across[(y * w + x) as usize] = value as f32;
        }
    }
    for y in 0..h {
        for x in 0..w {
            let mut value = 0.0f64;
            for i in -radius..=radius {
                value += across[((y + i).clamp(0, h - 1) * w + x) as usize] as f64 * kernel[(i + radius) as usize] as f64;
            }
            out[(y * w + x) as usize] = value as f32;
        }
    }
    out
}

/// The piece's area over the area of the convex hull of its pixels' squares.
fn solidity(piece: &[usize], width: usize) -> f64 {
    let mut corners: Vec<[i64; 2]> = Vec::with_capacity(piece.len() * 4);
    for &index in piece {
        let (x, y) = ((index % width) as i64, (index / width) as i64);
        corners.extend([[x, y], [x + 1, y], [x, y + 1], [x + 1, y + 1]]);
    }
    corners.sort_by(|a, b| a[0].cmp(&b[0]).then(a[1].cmp(&b[1])));
    let cross = |o: [i64; 2], a: [i64; 2], b: [i64; 2]| (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0]);
    let hull = |points: &mut dyn Iterator<Item = [i64; 2]>| {
        let mut chain: Vec<[i64; 2]> = Vec::new();
        for point in points {
            while chain.len() >= 2 && cross(chain[chain.len() - 2], chain[chain.len() - 1], point) <= 0 {
                chain.pop();
            }
            chain.push(point);
        }
        chain.pop();
        chain
    };
    let mut outline = hull(&mut corners.iter().copied());
    outline.extend(hull(&mut corners.iter().rev().copied()));
    let mut area = 0i64;
    for (i, a) in outline.iter().enumerate() {
        let b = outline[(i + 1) % outline.len()];
        area += a[0] * b[1] - b[0] * a[1];
    }
    if area != 0 { piece.len() as f64 / (area.abs() as f64 / 2.0) } else { 0.0 }
}

/// CIE L* of an sRGB colour, as 0–255.
fn l_star(r: u8, g: u8, b: u8) -> f64 {
    let y = 0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b);
    let f = if y > 216.0 / 24389.0 { y.cbrt() } else { (24389.0 / 27.0 * y + 16.0) / 116.0 };
    (116.0 * f - 16.0) * 2.55
}

fn linear(channel: u8) -> f64 {
    let c = channel as f64 / 255.0;
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

/// HSV saturation, as 0–255.
fn saturation(r: u8, g: u8, b: u8) -> f64 {
    let max = r.max(g).max(b) as f64;
    if max == 0.0 { 0.0 } else { (max - r.min(g).min(b) as f64) / max * 255.0 }
}

/// A glint's course, in seconds: up quickly, held a moment, then fading as it shrinks.
const RISE: f64 = 0.09;
const HOLD: f64 = 0.05;
const FALL: f64 = 0.31;
const DURATION: f64 = RISE + HOLD + FALL;
const PEAK: f64 = 0.9;
const START_SIZE: f64 = 0.4;
const END_SIZE: f64 = 0.7;
/// Its rays' half length: this many times the highlight's radius, within these shares of the
/// face's width.
const REACH: f64 = 6.0;
const MIN_REACH: f64 = 0.04;
const MAX_REACH: f64 = 0.08;
/// A glint takes this much of its highlight's own colour; the rest is white.
const TINT: f64 = 0.3;
/// Still, one of her pieces glints every this many seconds, at random between them; the first a
/// little sooner.
const IDLE_MIN: f64 = 6.0;
const IDLE_MAX: f64 = 14.0;
const FIRST_MIN: f64 = 3.0;
const FIRST_MAX: f64 = 8.0;
/// At most this many glints in a burst, and one more for each this many seconds since.
const BUDGET: f64 = 3.0;
const REFILL: f64 = 6.0;
/// Moving a face's width sweeps the light this many times across a piece, but only what moves
/// faster than this many face widths a second.
const SWEEP: f64 = 10.0;
const SWEEP_FLOOR: f64 = 0.04;
/// A piece glints again only after this long, and a glint waits this long after another starts.
const COOLDOWN: f64 = 1.5;
const STAGGER: f64 = 0.4;
/// At most this many at once.
const MAX_AT_ONCE: usize = 2;
/// A move this large in one frame (a share of the face's width) is a jump, not motion.
const JUMP: f64 = 0.5;
/// The star texture's size, in pixels.
pub const STAR_SIZE: usize = 64;

/// How bright and how large a glint `elapsed` seconds into it is: 0 before and after.
pub fn envelope(elapsed: f64) -> (f64, f64) {
    if elapsed.is_nan() || elapsed < 0.0 || elapsed >= DURATION {
        return (0.0, 0.0);
    }
    if elapsed < RISE {
        let k = elapsed / RISE;
        let eased = 1.0 - (1.0 - k) * (1.0 - k);
        return (PEAK * eased, START_SIZE + (1.0 - START_SIZE) * eased);
    }
    if elapsed < RISE + HOLD {
        return (PEAK, 1.0);
    }
    let k = (elapsed - RISE - HOLD) / FALL;
    (PEAK * (1.0 - k) * (1.0 - k), 1.0 - (1.0 - END_SIZE) * k)
}

/// The star a glint draws, premultiplied white RGBA: a soft core, a halo, a long upright ray and a
/// shorter level one.
pub fn star_pixels(size: usize) -> Vec<u8> {
    let mut pixels = vec![0u8; size * size * 4];
    let ray = |across: f64, along: f64, length: f64| {
        let t = along.abs() / length;
        if t >= 1.0 {
            return 0.0;
        }
        let width = (0.07 * (1.0 - t)).max(0.006);
        (-(across / width).powi(2)).exp() * (1.0 - t).powf(1.2)
    };
    for y in 0..size {
        for x in 0..size {
            let u = ((x as f64 + 0.5) / size as f64) * 2.0 - 1.0;
            let v = ((y as f64 + 0.5) / size as f64) * 2.0 - 1.0;
            let r2 = u * u + v * v;
            let core = (-r2 / (2.0 * 0.12 * 0.12)).exp();
            let halo = 0.25 * (-r2 / (2.0 * 0.3 * 0.3)).exp();
            let value = (core + halo + ray(u, v, 1.0).max(ray(v, u, 0.6))).min(1.0);
            // `Math.round`: halves up.
            let level = (value * 255.0 + 0.5).floor() as u8;
            pixels[(y * size + x) * 4..][..4].fill(level);
        }
    }
    pixels
}

/// `figureLightRandom`, kept as a value.
#[derive(Debug, Clone)]
struct Random(u32);

impl Random {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6D2B79F5);
        let s = self.0;
        let mut t = (s ^ (s >> 15)).wrapping_mul(1 | s);
        t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
        (t ^ (t >> 14)) as f64 / 4294967296.0
    }
}

/// A seed of its own for each piece, from its name (FNV-1a over its UTF-16 units).
fn seed_of(name: &str) -> u32 {
    name.encode_utf16().fold(0x811C9DC5u32, |hash, unit| (hash ^ unit as u32).wrapping_mul(0x01000193))
}

#[derive(Debug, Clone)]
struct OnMesh {
    spot: Spot,
    place: Place,
    /// (1 − TINT) white and TINT its own.
    tint: [f64; 3],
}

#[derive(Debug, Clone)]
struct Piece {
    /// Its layer, and where its triangles lie in the mesh's indices.
    layer: usize,
    span: std::ops::Range<usize>,
    spots: Vec<OnMesh>,
    random: Random,
    sweep: f64,
    last: Option<[f64; 2]>,
    cooldown_until: f64,
    /// Which spot glints, from when.
    glint: Option<(usize, f64)>,
}

/// A glint to draw over its piece this frame.
#[derive(Debug, Clone, PartialEq)]
pub struct Draw {
    /// The piece it is drawn right after.
    pub layer: usize,
    /// Its square's corners on the canvas (top left, top right, bottom left, bottom right), carried
    /// by the piece's own transform.
    pub corners: [[f32; 2]; 4],
    /// How bright, before its piece's own opacity.
    pub strength: f32,
    /// The light's colour (its piece's own multiply comes on top).
    pub tint: [f32; 3],
}

/// Her jewellery's glints.
#[derive(Debug, Clone, Default)]
pub struct Glints {
    pieces: Vec<Piece>,
    face_width: f64,
    last_start: f64,
    last_time: Option<f64>,
    budget: f64,
    next_idle: f64,
    random: Option<Random>,
    /// What showed last, kept through a frame without a time (the reference leaves its followers).
    shown: Vec<Draw>,
}

impl Glints {
    /// For the pieces `found` on her layers (`Playback.glints`), placed on `rest` through each
    /// layer's triangles (`spans`, ranges of `indices`), each seeded by its layer's `name`;
    /// `face_width` her face's.
    pub fn new(found: &[(usize, Vec<Spot>)], rest: &[[f32; 2]], indices: &[u32], spans: &[std::ops::Range<u32>], face_width: f64, name: impl Fn(usize) -> String) -> Glints {
        let mut glints = Glints { face_width, last_start: f64::NEG_INFINITY, budget: BUDGET, next_idle: f64::INFINITY, ..Default::default() };
        if face_width.is_nan() || face_width <= 0.0 {
            return glints;
        }
        let mut names = Vec::new();
        for (layer, spots) in found {
            let Some(span) = spans.get(*layer).map(|s| s.start as usize..s.end as usize).filter(|s| s.end <= indices.len()) else { continue };
            let triangles = &indices[span.clone()];
            let spots: Vec<OnMesh> = spots
                .iter()
                .filter_map(|spot| {
                    let place = place_in_mesh(rest, triangles, spot.x, spot.y)?;
                    Some(OnMesh { spot: spot.clone(), place, tint: spot.color.map(|c| 1.0 - TINT + TINT * c) })
                })
                .collect();
            if spots.is_empty() {
                continue;
            }
            let own = name(*layer);
            let mut random = Random(seed_of(&own));
            let sweep = random.next();
            names.push(own);
            glints.pieces.push(Piece { layer: *layer, span, spots, random, sweep, last: None, cooldown_until: 0.0, glint: None });
        }
        if !glints.pieces.is_empty() {
            glints.random = Some(Random(seed_of(&names.join("\n"))));
        }
        glints
    }

    /// Whether any piece of hers can glint.
    pub fn shining(&self) -> bool {
        !self.pieces.is_empty()
    }

    fn random(&mut self) -> f64 {
        self.random.as_mut().map_or(0.0, Random::next)
    }

    /// Moves the glints on to `time` (her own seconds), once she is deformed for it: `positions`
    /// where her vertices are drawn (`rest` where they started, `indices` her triangles) and
    /// `opacity` each layer's this frame; `carry` the linear part of each layer's own transform (the columns where a step
    /// across and a step down in its frame go), or none where its triangles went whole by it and tell. The glints
    /// showing, to draw over their pieces.
    #[allow(clippy::type_complexity)]
    pub fn update(
        &mut self,
        time: f64,
        rest: &[[f32; 2]],
        positions: &[[f32; 2]],
        indices: &[u32],
        opacity: impl Fn(usize) -> f64,
        carry: impl Fn(usize) -> Option<[[f64; 2]; 2]>,
    ) -> Vec<Draw> {
        if self.pieces.is_empty() {
            return Vec::new();
        }
        if !time.is_finite() {
            return self.shown.clone();
        }
        if self.last_time.is_none_or(|last| time < last) {
            self.last_time = Some(time);
            self.budget = BUDGET;
            self.next_idle = time + FIRST_MIN + (FIRST_MAX - FIRST_MIN) * self.random();
            self.last_start = f64::NEG_INFINITY;
            for piece in &mut self.pieces {
                piece.glint = None;
                piece.cooldown_until = time;
                piece.last = None;
            }
        }
        let dt = time - self.last_time.unwrap_or(time);
        self.last_time = Some(time);
        self.budget = BUDGET.min(self.budget + dt / REFILL);
        let mut showing = 0;
        for piece in &mut self.pieces {
            if piece.glint.is_some_and(|(_, start)| time - start >= DURATION) {
                piece.glint = None;
            }
            if piece.glint.is_some() {
                showing += 1;
            }
        }
        let ready = |piece: &Piece| piece.glint.is_none() && time >= piece.cooldown_until && opacity(piece.layer) > 0.05;
        for i in 0..self.pieces.len() {
            let moved = self.movement(i, positions, indices);
            let piece = &mut self.pieces[i];
            piece.sweep += (moved - SWEEP_FLOOR * dt).max(0.0) * SWEEP;
            if piece.sweep < 1.0 {
                continue;
            }
            piece.sweep -= piece.sweep.floor();
            if ready(&self.pieces[i]) && self.room(showing, time) {
                self.start(i, time);
                showing += 1;
            }
        }
        if time >= self.next_idle {
            let candidates: Vec<usize> = if self.room(showing, time) { (0..self.pieces.len()).filter(|&i| ready(&self.pieces[i])).collect() } else { Vec::new() };
            if candidates.is_empty() {
                self.next_idle = time + STAGGER;
            } else {
                let i = self.pick_piece(&candidates);
                self.start(i, time);
                self.next_idle = time + IDLE_MIN + (IDLE_MAX - IDLE_MIN) * self.random();
            }
        }
        self.shown = self.pieces.iter().filter_map(|piece| self.present(piece, time, rest, positions, indices, &carry)).collect();
        self.shown.clone()
    }

    fn room(&self, showing: usize, time: f64) -> bool {
        showing < MAX_AT_ONCE && time - self.last_start >= STAGGER && self.budget >= 1.0
    }

    fn start(&mut self, i: usize, time: f64) {
        let spot = Self::pick(&mut self.pieces[i]);
        let piece = &mut self.pieces[i];
        piece.glint = Some((spot, time));
        piece.cooldown_until = time + COOLDOWN;
        self.last_start = time;
        self.budget -= 1.0;
    }

    /// One of the pieces, the one with the stronger highlight more often.
    fn pick_piece(&mut self, candidates: &[usize]) -> usize {
        let total = candidates.iter().fold(0.0, |sum, &i| sum + self.pieces[i].spots[0].spot.score);
        let mut left = self.random() * total;
        for &i in candidates {
            left -= self.pieces[i].spots[0].spot.score;
            if left <= 0.0 {
                return i;
            }
        }
        candidates[0]
    }

    /// One of the piece's highlights, the stronger more often.
    fn pick(piece: &mut Piece) -> usize {
        let total = piece.spots.iter().fold(0.0, |sum, s| sum + s.spot.score);
        let mut left = piece.random.next() * total;
        for (i, s) in piece.spots.iter().enumerate() {
            left -= s.spot.score;
            if left <= 0.0 {
                return i;
            }
        }
        0
    }

    /// How far the piece's first highlight moved since the last frame, as a share of her face's width.
    fn movement(&mut self, i: usize, positions: &[[f32; 2]], indices: &[u32]) -> f64 {
        let face_width = self.face_width;
        let piece = &mut self.pieces[i];
        let [x, y] = point_at(positions, &indices[piece.span.clone()], &piece.spots[0].place);
        let Some(last) = piece.last.replace([x, y]) else { return 0.0 };
        let moved = js_hypot(x - last[0], y - last[1]) / face_width;
        if moved < JUMP && moved.is_finite() { moved } else { 0.0 }
    }

    fn present(&self, piece: &Piece, time: f64, rest: &[[f32; 2]], positions: &[[f32; 2]], indices: &[u32], carry: impl Fn(usize) -> Option<[[f64; 2]; 2]>) -> Option<Draw> {
        let (spot, start) = piece.glint?;
        let (strength, size) = envelope(time - start);
        if strength <= 0.0 {
            return None;
        }
        let on = &piece.spots[spot];
        let triangles = &indices[piece.span.clone()];
        let reach = (MAX_REACH * self.face_width).min((MIN_REACH * self.face_width).max(REACH * on.spot.radius)) * size;
        let at = point_at(positions, triangles, &on.place);
        // The reference draws the square in the piece's own frame and carries it by the piece's
        // transform: upright on a piece her head's keys or shell only bend, not squeezed with it.
        let [across, down] = carry(piece.layer).unwrap_or_else(|| carried(rest, positions, triangles, &on.place));
        let corner = |sx: f64, sy: f64| [(at[0] + reach * (sx * across[0] + sy * down[0])) as f32, (at[1] + reach * (sx * across[1] + sy * down[1])) as f32];
        Some(Draw {
            layer: piece.layer,
            corners: [corner(-1.0, -1.0), corner(1.0, -1.0), corner(-1.0, 1.0), corner(1.0, 1.0)],
            strength: strength as f32,
            tint: on.tint.map(|c| c as f32),
        })
    }
}
