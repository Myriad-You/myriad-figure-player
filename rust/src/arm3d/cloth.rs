//! A standing figure's cloth that lies on her upper arm without being the arm's (a cape off the
//! shoulder), as a piece of its own (`arm3dCloth.ts`): cut out of the layer that draws it, hung
//! from where it was cut, and moved as cloth is, by its weight and the arm under it.
//!
//! Its nodes are kept in `f32` as the web's `Float32Array` keeps them, worked in `f64` between.

use super::math::{V3, hypot3, smoothstep};

/// `DRAWN`: a pixel this opaque is drawn.
const DRAWN: u8 = 16;
/// `ABOVE`, `BELOW`, `WHOLE`: the cut reaches this far above the shoulder and below the elbow
/// (shares of the upper arm); a cloth ending of itself before `WHOLE` is cut whole.
const ABOVE: f64 = -0.25;
const BELOW: f64 = 1.6;
const WHOLE: f64 = 2.6;
/// `INWARD`: this far toward her body from the arm's axis (shares of its radius) is her body's.
const INWARD: f64 = 0.9;
/// `OVERLAP`: the piece's picture goes on this many pixels past the cut.
const OVERLAP: usize = 3;

/// `Arm3DClothCut`: per pixel of the layer, 1 the cloth, 2 the layer's own just past the cut, 3
/// the cloth's soft rim, 0 not the piece's; 1 on the cloth's pixels touching what they were cut
/// from; and the box its pixels lie in.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Cut {
    pub(crate) piece: Vec<u8>,
    pub(crate) seam: Vec<u8>,
    pub(crate) x0: usize,
    pub(crate) y0: usize,
    pub(crate) x1: usize,
    pub(crate) y1: usize,
}

/// `cutArm3DCloth`: the cloth in a layer's picture lying on the outer half of the upper arm from
/// `s` to `e` (layer pixels), `radius` thick, on the picture's side `side`; none where none lies.
pub(crate) fn cut(rgba: &[u8], width: usize, height: usize, s: [f64; 2], e: [f64; 2], radius: f64, side: f64) -> Option<Cut> {
    let (dx, dy) = (e[0] - s[0], e[1] - s[1]);
    let length = dx.hypot(dy);
    if length < 4.0 || radius < 2.0 {
        return None;
    }
    let (ux, uy) = (dx / length, dy / length);
    let next = |p: usize, k: usize| -> Option<usize> {
        let x = p % width;
        match k {
            0 => (x > 0).then(|| p - 1),
            1 => (x < width - 1).then(|| p + 1),
            2 => (p >= width).then(|| p - width),
            _ => (p < width * (height - 1)).then(|| p + width),
        }
    };
    let x0 = (s[0].min(e[0]) - radius).floor().max(0.0) as usize;
    let x1 = (width as f64).min((s[0].max(e[0]) + radius).ceil() + 1.0).max(0.0) as usize;
    let y0 = (s[1].min(e[1]) - radius).floor().max(0.0) as usize;
    let y1 = (height as f64).min((s[1].max(e[1]) + radius).ceil() + 1.0).max(0.0) as usize;
    // All that is drawn joined to the cloth's sure place, down to `below`; whether it ended short.
    let flood = |below: f64| -> (Vec<u8>, usize, bool) {
        let mut piece = vec![0u8; width * height];
        let mut ended = true;
        let may = |p: usize, ended: &mut bool| -> u8 {
            if rgba[p * 4 + 3] < DRAWN {
                return 0;
            }
            let x = (p % width) as f64 - s[0];
            let y = (p / width) as f64 - s[1];
            let t = (x * ux + y * uy) / length;
            let out = side * (uy * x - ux * y);
            if t >= below && out > -INWARD * radius {
                *ended = false;
            }
            if t <= ABOVE || t >= below || out <= -INWARD * radius {
                return 0;
            }
            if t > 0.2 && t < 0.6 && out > 0.0 && out < radius { 2 } else { 1 }
        };
        let mut stack = Vec::new();
        let mut seeds = 0;
        for y in y0..y1 {
            for x in x0..x1 {
                let p = y * width + x;
                if may(p, &mut ended) != 2 {
                    continue;
                }
                piece[p] = 1;
                stack.push(p);
                seeds += 1;
            }
        }
        ended = true;
        while let Some(p) = stack.pop() {
            for k in 0..4 {
                let Some(q) = next(p, k) else { continue };
                if piece[q] != 0 || may(q, &mut ended) == 0 {
                    continue;
                }
                piece[q] = 1;
                stack.push(q);
            }
        }
        (piece, seeds, ended)
    };
    let (mut piece, seeds, ended) = flood(WHOLE);
    // Cloth on a good part of it, not the edge of a coat beside the arm.
    if (seeds as f64) < 0.25 * 0.4 * length * radius {
        return None;
    }
    if !ended {
        piece = flood(BELOW).0;
    }
    // Past the cut: what is drawn there is the layer's still; what is not, the cloth's soft rim.
    let mut seam = vec![0u8; width * height];
    let mut front: Vec<usize> = (0..piece.len()).filter(|&p| piece[p] == 1).collect();
    for _ in 0..OVERLAP {
        let mut grown = Vec::new();
        for &p in &front {
            for k in 0..4 {
                let Some(q) = next(p, k) else { continue };
                if piece[q] != 0 {
                    continue;
                }
                let drawn = rgba[q * 4 + 3] >= DRAWN;
                if drawn && piece[p] == 1 {
                    seam[p] = 1;
                }
                // A soft rim does not lead on into another thing drawn beside the cloth.
                if drawn && piece[p] == 3 {
                    continue;
                }
                piece[q] = if drawn { 2 } else { 3 };
                grown.push(q);
            }
        }
        front = grown;
    }
    let (mut bx0, mut by0, mut bx1, mut by1) = (width, height, 0, 0);
    for (p, v) in piece.iter().enumerate() {
        if *v == 0 {
            continue;
        }
        let (x, y) = (p % width, p / width);
        bx0 = bx0.min(x);
        bx1 = bx1.max(x + 1);
        by0 = by0.min(y);
        by1 = by1.max(y + 1);
    }
    Some(Cut { piece, seam, x0: bx0, y0: by0, x1: bx1, y1: by1 })
}

/// `Arm3DClothMesh`: nodes in the layer's pixels, triangles, each node's distance from the seam
/// in grid cells, pairs kept apart as they rest (the first `near` along the grid and across its
/// cells, the rest every other one along it).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ClothMesh {
    pub(crate) pos: Vec<f32>,
    pub(crate) idx: Vec<u16>,
    pub(crate) from_seam: Vec<f32>,
    pub(crate) links: Vec<u32>,
    pub(crate) near: usize,
}

/// `arm3DClothMesh`: a grid of `spacing` over the piece, the cells holding any of it; none for one
/// too small or too large to be a cloth.
pub(crate) fn mesh(cut: &Cut, width: usize, spacing: f64) -> Option<ClothMesh> {
    let nx = ((cut.x1 as f64 - cut.x0 as f64) / spacing).ceil() as usize;
    let ny = ((cut.y1 as f64 - cut.y0 as f64) / spacing).ceil() as usize;
    if nx < 2 || ny < 2 {
        return None;
    }
    let mut cells = vec![0u8; nx * ny];
    let mut seams: Vec<f64> = Vec::new();
    for y in cut.y0..cut.y1 {
        for x in cut.x0..cut.x1 {
            let p = y * width + x;
            if cut.piece[p] == 0 {
                continue;
            }
            cells[((y - cut.y0) as f64 / spacing).floor() as usize * nx + ((x - cut.x0) as f64 / spacing).floor() as usize] = 1;
            if cut.seam[p] != 0 {
                seams.extend_from_slice(&[x as f64, y as f64]);
            }
        }
    }
    let mut node = vec![-1i64; (nx + 1) * (ny + 1)];
    let mut pos: Vec<f64> = Vec::new();
    let mut at = |i: usize, j: usize, pos: &mut Vec<f64>| -> u32 {
        let k = j * (nx + 1) + i;
        if node[k] < 0 {
            node[k] = (pos.len() / 2) as i64;
            pos.extend_from_slice(&[cut.x0 as f64 + i as f64 * spacing, cut.y0 as f64 + j as f64 * spacing]);
        }
        node[k] as u32
    };
    let mut idx: Vec<u32> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut links: Vec<u32> = Vec::new();
    let mut link = |a: u32, b: u32, links: &mut Vec<u32>| {
        let key = a.min(b) as u64 * 65536 + a.max(b) as u64;
        if seen.insert(key) {
            links.extend_from_slice(&[a, b]);
        }
    };
    for j in 0..ny {
        for i in 0..nx {
            if cells[j * nx + i] == 0 {
                continue;
            }
            let (a, b, c, d) = (at(i, j, &mut pos), at(i + 1, j, &mut pos), at(i, j + 1, &mut pos), at(i + 1, j + 1, &mut pos));
            idx.extend_from_slice(&[a, b, c, b, d, c]);
            for (p, q) in [(a, b), (a, c), (b, d), (c, d), (a, d), (b, c)] {
                link(p, q, &mut links);
            }
        }
    }
    let count = pos.len() / 2;
    if !(9..=65535).contains(&count) {
        return None;
    }
    let near = links.len() / 2;
    let has = |i: usize, j: usize| if i <= nx && j <= ny { node[j * (nx + 1) + i] } else { -1 };
    for j in 0..=ny {
        for i in 0..=nx {
            let a = has(i, j);
            if a < 0 {
                continue;
            }
            if has(i + 1, j) >= 0 && has(i + 2, j) >= 0 {
                link(a as u32, has(i + 2, j) as u32, &mut links);
            }
            if has(i, j + 1) >= 0 && has(i, j + 2) >= 0 {
                link(a as u32, has(i, j + 2) as u32, &mut links);
            }
        }
    }
    let from_seam = (0..count)
        .map(|k| {
            let least = seams.chunks(2).map(|q| (q[0] - pos[k * 2]).powi(2) + (q[1] - pos[k * 2 + 1]).powi(2)).fold(f64::INFINITY, f64::min);
            (least.sqrt() / spacing) as f32
        })
        .collect();
    Some(ClothMesh { pos: pos.iter().map(|v| *v as f32).collect(), idx: idx.iter().map(|i| *i as u16).collect(), from_seam, links, near })
}

/// `arm3DClothOver`: how far toward you cloth lies at `d` from a limb's axis as it hangs over it.
pub(crate) fn over(d: f64, r: f64) -> f64 {
    let k = d / (2.0 * r);
    if k >= 1.0 { 0.0 } else { r * (1.0 - k * k).powi(2) }
}

/// `Arm3DClothLimb`: a limb the cloth lies on, round, from `a` to `b`; `worn` over it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Limb {
    pub(crate) a: V3,
    pub(crate) b: V3,
    pub(crate) r: f64,
    pub(crate) worn: bool,
}

/// `STEP`, `MOST_STEPS`, `ROUNDS`, `STIFF`, `FLAT`, `FALL`, `AIR`, `SAIL`, `RUB`, `BACK`, `REACH`.
const STEP: f64 = 1.0 / 240.0;
const MOST_STEPS: usize = 12;
const ROUNDS: usize = 8;
const STIFF: f64 = 0.9;
const FLAT: f64 = 0.6;
const FALL: f64 = 33.0;
const AIR: f64 = 0.9;
const SAIL: f64 = 9.0;
const RUB: f64 = 0.6;
const BACK: f64 = 14.0;
const REACH: f64 = 1.04;

fn dist(a: &[f32], i: usize, b: &[f32], j: usize) -> f64 {
    hypot3(a[i * 3] as f64 - b[j * 3] as f64, a[i * 3 + 1] as f64 - b[j * 3 + 1] as f64, a[i * 3 + 2] as f64 - b[j * 3 + 2] as f64)
}

/// `along`: how far along the limb the node at `o` lies nearest.
fn along(x: &[f32], o: usize, limb: &Limb) -> f64 {
    let (dx, dy, dz) = (limb.b[0] - limb.a[0], limb.b[1] - limb.a[1], limb.b[2] - limb.a[2]);
    let l = dx * dx + dy * dy + dz * dz;
    if l < 1e-9 {
        return 0.0;
    }
    (((x[o] as f64 - limb.a[0]) * dx + (x[o + 1] as f64 - limb.a[1]) * dy + (x[o + 2] as f64 - limb.a[2]) * dz) / l).clamp(0.0, 1.0)
}

/// `Arm3DClothSim`: the cloth's nodes as weights joined at their drawn distances.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Sim {
    /// Where the nodes are (x, y, z triples; z toward you).
    pub(crate) x: Vec<f32>,
    was: Vec<f32>,
    held: Vec<f32>,
    long: Vec<f32>,
    tether: Vec<i64>,
    tether_long: Vec<f32>,
    limbs: Option<Vec<Limb>>,
    blown: Vec<f32>,
    pin: Vec<f32>,
    links: Vec<u32>,
    near: usize,
    unit: f64,
    faces: Vec<u32>,
}

impl Sim {
    /// `rest`: the nodes as drawn; `pin`: how fixed each is; `links`, `near` as the mesh gives
    /// them; `unit`: the upper arm's length; `faces`: its triangles.
    pub(crate) fn new(rest: &[f32], pin: &[f32], links: &[u32], near: usize, unit: f64, faces: &[u32]) -> Sim {
        let long = (0..links.len() / 2).map(|k| dist(rest, links[k * 2] as usize, rest, links[k * 2 + 1] as usize) as f32).collect();
        let count = pin.len();
        let mut tether = vec![-1i64; count];
        let mut tether_long = vec![0.0f32; count];
        for i in 0..count {
            if pin[i] >= 1.0 {
                continue;
            }
            let mut least = f64::INFINITY;
            for j in 0..count {
                if pin[j] < 1.0 {
                    continue;
                }
                let d = dist(rest, i, rest, j);
                if d < least {
                    least = d;
                    tether[i] = j as i64;
                }
            }
            tether_long[i] = (least * REACH) as f32;
        }
        Sim {
            x: rest.to_vec(),
            was: rest.to_vec(),
            held: rest.to_vec(),
            long,
            tether,
            tether_long,
            limbs: None,
            blown: vec![0.0; rest.len() / 3 * 4],
            pin: pin.to_vec(),
            links: links.to_vec(),
            near,
            unit,
            faces: faces.to_vec(),
        }
    }

    /// `reset`: at rest where it is told, nothing of an earlier motion in it.
    pub(crate) fn reset(&mut self, to: &[f32]) {
        self.x.copy_from_slice(to);
        self.was.copy_from_slice(to);
        self.held.copy_from_slice(to);
        self.limbs = None;
    }

    /// `step`: `dt` on, the nodes wanted at `to`, the limbs lying as `limbs`; `active`, how far the
    /// arm is from hanging (0: back to where it was drawn; 1: its own).
    pub(crate) fn step(&mut self, to: &[f32], limbs: &[Limb], active: f64, dt: f64) {
        if dt.is_nan() || dt <= 0.0 {
            return;
        }
        let count = self.pin.len();
        let steps = (((dt / STEP - 1e-6).ceil()) as usize).clamp(1, MOST_STEPS);
        let h = dt / steps as f64;
        let from: Vec<Limb> = match &self.limbs {
            Some(l) if l.len() == limbs.len() => l.clone(),
            _ => limbs.to_vec(),
        };
        let fall = FALL * self.unit * active * h * h;
        let air = (-AIR * h).exp();
        let back = 1.0 - (-(1.0 - active) * BACK * h).exp();
        let sail = 1.0 - (-SAIL * h).exp();
        let mut now: Vec<Limb> = limbs.iter().map(|l| Limb { a: [0.0; 3], b: [0.0; 3], r: l.r, worn: l.worn }).collect();
        let mut before: Vec<Limb> = limbs.iter().map(|l| Limb { a: [0.0; 3], b: [0.0; 3], r: l.r, worn: false }).collect();
        // (A `Float32Array(3)` on the web: each part rounded as it is stored.)
        let mut want = [0.0f32; 3];
        for s in 1..=steps {
            let f = s as f64 / steps as f64;
            for k in 0..limbs.len() {
                for c in 0..3 {
                    before[k].a[c] = from[k].a[c] + (limbs[k].a[c] - from[k].a[c]) * (s - 1) as f64 / steps as f64;
                    before[k].b[c] = from[k].b[c] + (limbs[k].b[c] - from[k].b[c]) * (s - 1) as f64 / steps as f64;
                    now[k].a[c] = from[k].a[c] + (limbs[k].a[c] - from[k].a[c]) * f;
                    now[k].b[c] = from[k].b[c] + (limbs[k].b[c] - from[k].b[c]) * f;
                }
            }
            self.sail(sail);
            let (x, was, held, pin) = (&mut self.x, &mut self.was, &self.held, &self.pin);
            for i in 0..count {
                let o = i * 3;
                if pin[i] >= 1.0 {
                    for c in 0..3 {
                        was[o + c] = x[o + c];
                        x[o + c] = (held[o + c] as f64 + (to[o + c] as f64 - held[o + c] as f64) * f) as f32;
                    }
                    continue;
                }
                for c in 0..3 {
                    let v = (x[o + c] as f64 - was[o + c] as f64) * air;
                    was[o + c] = x[o + c];
                    x[o + c] = (x[o + c] as f64 + v) as f32;
                }
                x[o + 1] = (x[o + 1] as f64 + fall) as f32;
            }
            for _ in 0..ROUNDS {
                for k in 0..self.long.len() {
                    let (a, b) = (self.links[k * 2] as usize, self.links[k * 2 + 1] as usize);
                    let (wa, wb) = (1.0 - self.pin[a] as f64, 1.0 - self.pin[b] as f64);
                    if wa + wb <= 0.0 {
                        continue;
                    }
                    let (ax, bx) = (a * 3, b * 3);
                    let x = &mut self.x;
                    let (dx, dy, dz) = (x[bx] as f64 - x[ax] as f64, x[bx + 1] as f64 - x[ax + 1] as f64, x[bx + 2] as f64 - x[ax + 2] as f64);
                    let d = hypot3(dx, dy, dz);
                    if d < 1e-6 {
                        continue;
                    }
                    let by = if k < self.near { STIFF } else { FLAT } * (d - self.long[k] as f64) / d / (wa + wb);
                    x[ax] = (x[ax] as f64 + dx * by * wa) as f32;
                    x[ax + 1] = (x[ax + 1] as f64 + dy * by * wa) as f32;
                    x[ax + 2] = (x[ax + 2] as f64 + dz * by * wa) as f32;
                    x[bx] = (x[bx] as f64 - dx * by * wb) as f32;
                    x[bx + 1] = (x[bx + 1] as f64 - dy * by * wb) as f32;
                    x[bx + 2] = (x[bx + 2] as f64 - dz * by * wb) as f32;
                }
                for i in 0..count {
                    let j = self.tether[i];
                    if j < 0 {
                        continue;
                    }
                    let j = j as usize;
                    let x = &mut self.x;
                    let d = dist(x, i, x, j);
                    let most = self.tether_long[i] as f64;
                    if d <= most {
                        continue;
                    }
                    for c in 0..3 {
                        x[i * 3 + c] = (x[j * 3 + c] as f64 + (x[i * 3 + c] as f64 - x[j * 3 + c] as f64) * most / d) as f32;
                    }
                }
                for i in 0..count {
                    if self.pin[i] >= 1.0 {
                        continue;
                    }
                    let o = i * 3;
                    let (x, was) = (&mut self.x, &self.was);
                    for (k, limb) in now.iter().enumerate() {
                        let u = along(x, o, limb);
                        let mut nx = x[o] as f64 - (limb.a[0] + (limb.b[0] - limb.a[0]) * u);
                        let mut ny = x[o + 1] as f64 - (limb.a[1] + (limb.b[1] - limb.a[1]) * u);
                        let mut nz = x[o + 2] as f64 - (limb.a[2] + (limb.b[2] - limb.a[2]) * u);
                        // (Worn over it, what got behind it is brought round to the front.)
                        if limb.worn && nz < 0.0 && nx.hypot(ny) < limb.r {
                            nz = -nz;
                        }
                        let d = hypot3(nx, ny, nz);
                        if d >= limb.r {
                            continue;
                        }
                        if d < 1e-6 {
                            (nx, ny, nz) = (0.0, 0.0, 1.0);
                        } else {
                            (nx, ny, nz) = (nx / d, ny / d, nz / d);
                        }
                        let cx = limb.a[0] + (limb.b[0] - limb.a[0]) * u;
                        let cy = limb.a[1] + (limb.b[1] - limb.a[1]) * u;
                        let cz = limb.a[2] + (limb.b[2] - limb.a[2]) * u;
                        x[o] = (cx + nx * limb.r) as f32;
                        x[o + 1] = (cy + ny * limb.r) as f32;
                        x[o + 2] = (cz + nz * limb.r) as f32;
                        // It goes with the limb it lies on, less what slides.
                        let old = &before[k];
                        for (c, w) in want.iter_mut().enumerate() {
                            let moved = limb.a[c] + (limb.b[c] - limb.a[c]) * u - (old.a[c] + (old.b[c] - old.a[c]) * u);
                            *w = (x[o + c] as f64 - was[o + c] as f64 - moved) as f32;
                        }
                        let want = want.map(|w| w as f64);
                        let slide = want[0] * nx + want[1] * ny + want[2] * nz;
                        x[o] = (x[o] as f64 - RUB * (want[0] - slide * nx)) as f32;
                        x[o + 1] = (x[o + 1] as f64 - RUB * (want[1] - slide * ny)) as f32;
                        x[o + 2] = (x[o + 2] as f64 - RUB * (want[2] - slide * nz)) as f32;
                    }
                    // Her body is behind it.
                    if x[o + 2] < 0.0 {
                        x[o + 2] = 0.0;
                    }
                }
            }
            let (x, held, pin) = (&mut self.x, &self.held, &self.pin);
            for i in 0..count {
                if pin[i] >= 1.0 {
                    continue;
                }
                let hold = (pin[i] as f64).max(back);
                if hold <= 0.0 {
                    continue;
                }
                let o = i * 3;
                for c in 0..3 {
                    x[o + c] = (x[o + c] as f64 + (held[o + c] as f64 + (to[o + c] as f64 - held[o + c] as f64) * f - x[o + c] as f64) * hold) as f32;
                }
            }
        }
        self.held.copy_from_slice(to);
        self.limbs = Some(limbs.iter().map(|l| Limb { a: l.a, b: l.b, r: l.r, worn: false }).collect());
    }

    /// `sail`: the air against each face, `by` of every free node's speed across its faces lost.
    fn sail(&mut self, by: f64) {
        if self.faces.is_empty() {
            return;
        }
        let (x, was) = (&self.x, &mut self.was);
        self.blown.fill(0.0);
        for t in self.faces.chunks(3) {
            let (a, b, c) = (t[0] as usize * 3, t[1] as usize * 3, t[2] as usize * 3);
            let g = |i: usize| x[i] as f64;
            let (ux, uy, uz) = (g(b) - g(a), g(b + 1) - g(a + 1), g(b + 2) - g(a + 2));
            let (vx, vy, vz) = (g(c) - g(a), g(c + 1) - g(a + 1), g(c + 2) - g(a + 2));
            let (mut nx, mut ny, mut nz) = (uy * vz - uz * vy, uz * vx - ux * vz, ux * vy - uy * vx);
            let n = hypot3(nx, ny, nz);
            if n < 1e-9 {
                continue;
            }
            (nx, ny, nz) = (nx / n, ny / n, nz / n);
            let w = |i: usize| was[i] as f64;
            let across = ((g(a) - w(a) + g(b) - w(b) + g(c) - w(c)) * nx + (g(a + 1) - w(a + 1) + g(b + 1) - w(b + 1) + g(c + 1) - w(c + 1)) * ny + (g(a + 2) - w(a + 2) + g(b + 2) - w(b + 2) + g(c + 2) - w(c + 2)) * nz) / 3.0;
            for i in [t[0] as usize, t[1] as usize, t[2] as usize] {
                self.blown[i * 4] = (self.blown[i * 4] as f64 + across * nx) as f32;
                self.blown[i * 4 + 1] = (self.blown[i * 4 + 1] as f64 + across * ny) as f32;
                self.blown[i * 4 + 2] = (self.blown[i * 4 + 2] as f64 + across * nz) as f32;
                self.blown[i * 4 + 3] += 1.0;
            }
        }
        for i in 0..self.pin.len() {
            let n = self.blown[i * 4 + 3] as f64;
            if self.pin[i] >= 1.0 || n == 0.0 {
                continue;
            }
            for c in 0..3 {
                was[i * 3 + c] = (was[i * 3 + c] as f64 + by * self.blown[i * 4 + c] as f64 / n) as f32;
            }
        }
    }

    /// `settle`: brought `by` of the way to `to`.
    pub(crate) fn settle(&mut self, to: &[f32], by: f64) {
        for i in 0..self.x.len() {
            self.x[i] = (self.x[i] as f64 + (to[i] as f64 - self.x[i] as f64) * by) as f32;
            self.was[i] = (self.was[i] as f64 + (to[i] as f64 - self.was[i] as f64) * by) as f32;
        }
    }

    /// `off`: the furthest any node is from `to`.
    pub(crate) fn off(&self, to: &[f32]) -> f64 {
        (0..self.pin.len()).map(|i| dist(&self.x, i, to, i)).fold(0.0, f64::max)
    }
}

/// `arm3DClothPin`: how fixed a node is: all the way at the shoulder and at the seam.
pub(crate) fn pin(t: f64, from_seam: f64) -> f64 {
    (1.0 - smoothstep(0.02, 0.2, t)).max(1.0 - smoothstep(1.0, 2.5, from_seam))
}
