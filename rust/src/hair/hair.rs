//! Her hair swaying (`RigHairPhysics`, `RigHairChain`, `RigHairMotion`, `RigHairSurface`;
//! upstream `hairPhysics.ts`, `hairChain.ts`, `hairSurface.ts`): each lock the rig draws is a
//! chain of five links hanging from a root carried with her head; it lags, swings, settles and
//! drifts in an idle breeze, and the whole layer hangs back toward the vertical as her head tilts
//! (`crate::hang`). Each vertex of
//! a hair layer follows its locks by how near it is to each and how far down it is; the surface
//! then keeps every edge from stretching more than a quarter and every triangle from folding.

use std::f64::consts::PI;

use crate::glint::js_hypot;
use crate::hang::{Carry, Hang};
use crate::mesh::Mesh;
use crate::package::{Playback, ShellProfile, Strand};
use crate::shell::{self, Mode, clamp};
use crate::hair_tails::HairTails;

const LINKS: usize = 5;

/// A chain's character (`RigHairChain.Tuning`).
#[derive(Debug, Clone, Copy)]
struct Tuning {
    omega: f64,
    damping: f64,
    carry: f64,
    tip_stiffness: f64,
    drag: f64,
    limit: f64,
}

/// A bang swings at most 30°, rear hair 45°.
const FRONT: Tuning = Tuning { omega: 24.0, damping: 0.7, carry: 0.8, tip_stiffness: 0.8, drag: 10.0, limit: 0.52 };
const REAR: Tuning = Tuning { omega: 12.0, damping: 0.9, carry: 0.55, tip_stiffness: 0.6, drag: 3.0, limit: 0.79 };

/// A fixed-length particle ribbon (`RigHairChain`).
#[derive(Debug, Clone)]
struct Chain {
    link_length: f64,
    rest: [f64; 2],
    x: [f64; LINKS + 1],
    y: [f64; LINKS + 1],
    vx: [f64; LINKS + 1],
    vy: [f64; LINKS + 1],
    offset: [[f32; 2]; LINKS + 1],
    /// Each link's turn from the way the lock hangs, as of the last step.
    turns: [f64; LINKS],
    settled: bool,
    /// Steps left that hang the lock still from where they find its root (hairChain.ts `hanging`): in a package taken
    /// in place of another, its root found on the first step, on bones not yet posed, is not taken for a swing.
    hanging: u8,
}

fn wrap(a: f64) -> f64 {
    if a > PI {
        a - 2.0 * PI
    } else if a < -PI {
        a + 2.0 * PI
    } else {
        a
    }
}

impl Chain {
    fn new(root: [f64; 2], tip: [f64; 2]) -> Chain {
        let length = js_hypot(tip[0] - root[0], tip[1] - root[1]);
        let rest = if length > 1e-6 { [(tip[0] - root[0]) / length, (tip[1] - root[1]) / length] } else { [0.0, 1.0] };
        let zero = [0.0; LINKS + 1];
        Chain {
            link_length: if length > 1e-6 { length } else { 1.0 } / LINKS as f64,
            rest,
            x: zero,
            y: zero,
            vx: zero,
            vy: zero,
            offset: [[0.0; 2]; LINKS + 1],
            turns: [0.0; LINKS],
            settled: false,
            hanging: 0,
        }
    }

    fn reset(&mut self, rx: f64, ry: f64) {
        for i in 0..=LINKS {
            self.x[i] = rx + self.rest[0] * self.link_length * i as f64;
            self.y[i] = ry + self.rest[1] * self.link_length * i as f64;
            self.vx[i] = 0.0;
            self.vy[i] = 0.0;
            self.offset[i] = [0.0; 2];
        }
        self.turns = [0.0; LINKS];
        self.settled = true;
    }

    fn step(&mut self, rx: f64, ry: f64, t: &Tuning, wind_x: f64, elapsed: f64) {
        if !rx.is_finite() || !ry.is_finite() {
            return;
        }
        let [rest_x, rest_y] = self.rest;
        if self.hanging > 0 {
            self.hanging -= 1;
            for i in 0..=LINKS {
                self.x[i] = rx + rest_x * self.link_length * i as f64;
                self.y[i] = ry + rest_y * self.link_length * i as f64;
                self.vx[i] = 0.0;
                self.vy[i] = 0.0;
            }
            self.settled = true;
            self.write_offsets();
            self.turns = std::array::from_fn(|link| self.link_turn(link));
            return;
        }
        if !self.settled || js_hypot(rx - self.x[0], ry - self.y[0]) > self.link_length * LINKS as f64 * 0.5 {
            self.reset(rx, ry);
            // Set where it hangs, it is settled from its first step with time in it (the Mac's
            // first frame always has some).
            self.settled = elapsed.is_finite() && elapsed > 0.0;
            return;
        }
        if !(elapsed.is_finite() && elapsed > 0.0) {
            return;
        }
        let bounded = elapsed.min(0.05);
        let steps = crate::shell::steps(bounded, 240.0);
        let h = bounded / steps as f64;
        let (omega, carry) = (t.omega.max(0.0), t.carry.clamp(0.0, 1.0));
        let (start_x, start_y) = (self.x[0], self.y[0]);
        for step in 1..=steps {
            let s = step as f64 / steps as f64;
            let (next_x, next_y) = (start_x + (rx - start_x) * s, start_y + (ry - start_y) * s);
            self.vx[0] = (next_x - self.x[0]) / h;
            self.vy[0] = (next_y - self.y[0]) / h;
            self.x[0] = next_x;
            self.y[0] = next_y;
            let (mut parent_x, mut parent_y) = (rest_x, rest_y);
            for i in 1..=LINKS {
                let share = (i - 1) as f64 / (LINKS - 1) as f64;
                let stiffness = omega * omega * (1.0 + (t.tip_stiffness - 1.0) * share);
                let damping = 2.0 * t.damping * stiffness.max(0.0).sqrt();
                let turn = wrap(parent_y.atan2(parent_x) - rest_y.atan2(rest_x)) * carry;
                let (ts, tc) = turn.sin_cos();
                let (want_x, want_y) = (rest_x * tc - rest_y * ts, rest_x * ts + rest_y * tc);
                let (target_x, target_y) = (self.x[i - 1] + want_x * self.link_length, self.y[i - 1] + want_y * self.link_length);
                let ax = stiffness * (target_x - self.x[i]) - damping * (self.vx[i] - self.vx[i - 1]) - t.drag * (self.vx[i] - self.vx[0]) + wind_x * (i as f64 / LINKS as f64);
                let ay = stiffness * (target_y - self.y[i]) - damping * (self.vy[i] - self.vy[i - 1]) - t.drag * (self.vy[i] - self.vy[0]);
                let (before_x, before_y) = (self.x[i], self.y[i]);
                self.vx[i] += ax * h;
                self.vy[i] += ay * h;
                let (mut nx, mut ny) = (before_x + self.vx[i] * h, before_y + self.vy[i] * h);
                let (dx, dy) = (nx - self.x[i - 1], ny - self.y[i - 1]);
                let distance = js_hypot(dx, dy);
                if distance > 1e-9 {
                    // The link keeps its length, and swings no further than the limit.
                    let (mut ux, mut uy) = (dx / distance, dy / distance);
                    let swing = (rest_x * uy - rest_y * ux).atan2(rest_x * ux + rest_y * uy);
                    if t.limit < PI && swing.abs() > t.limit {
                        let (hs, hc) = (swing.signum() * t.limit).sin_cos();
                        (ux, uy) = (rest_x * hc - rest_y * hs, rest_x * hs + rest_y * hc);
                    }
                    nx = self.x[i - 1] + ux * self.link_length;
                    ny = self.y[i - 1] + uy * self.link_length;
                } else {
                    nx = self.x[i - 1] + want_x * self.link_length;
                    ny = self.y[i - 1] + want_y * self.link_length;
                }
                self.vx[i] = (nx - before_x) / h;
                self.vy[i] = (ny - before_y) / h;
                self.x[i] = nx;
                self.y[i] = ny;
                parent_x = (nx - self.x[i - 1]) / self.link_length;
                parent_y = (ny - self.y[i - 1]) / self.link_length;
            }
        }
        if !self.write_offsets() {
            self.reset(rx, ry);
            return;
        }
        self.turns = std::array::from_fn(|link| self.link_turn(link));
    }

    /// Writes each particle's offset from the lock as drawn, carried rigidly; false if one is not
    /// finite (hairChain.ts `writeHairChainOffsets`).
    fn write_offsets(&mut self) -> bool {
        let mut finite = true;
        for i in 0..=LINKS {
            let ox = self.x[i] - (self.x[0] + self.rest[0] * self.link_length * i as f64);
            let oy = self.y[i] - (self.y[0] + self.rest[1] * self.link_length * i as f64);
            finite &= ox.is_finite() && oy.is_finite();
            self.offset[i] = [ox as f32, oy as f32];
        }
        finite
    }

    /// How fast the tip moves against the root, in canvas pixels per second (`RigHairChain.swing`).
    fn swing(&self) -> f64 {
        let speed = (self.vx[LINKS] - self.vx[0]).hypot(self.vy[LINKS] - self.vy[0]);
        if speed.is_finite() { speed } else { 0.0 }
    }

    fn offset(&self, along: f64) -> [f64; 2] {
        let position = along.clamp(0.0, 1.0) * LINKS as f64;
        let i = (position.floor() as usize).min(LINKS - 1);
        let t = position - i as f64;
        let (a, b) = (self.offset[i], self.offset[i + 1]);
        [a[0] as f64 + (b[0] as f64 - a[0] as f64) * t, a[1] as f64 + (b[1] as f64 - a[1] as f64) * t]
    }

    fn turn(&self, along: f64) -> f64 {
        let position = along.clamp(0.0, 1.0) * LINKS as f64 - 0.5;
        let first = (position.floor().max(0.0) as usize).min(LINKS - 1);
        let second = (first + 1).min(LINKS - 1);
        let t = (position - first as f64).clamp(0.0, 1.0);
        let turn = self.turns[first];
        turn + wrap(self.turns[second] - turn) * t
    }

    fn link_turn(&self, link: usize) -> f64 {
        let (dx, dy) = (self.x[link + 1] - self.x[link], self.y[link + 1] - self.y[link]);
        if dx == 0.0 && dy == 0.0 { 0.0 } else { wrap(dy.atan2(dx) - self.rest[1].atan2(self.rest[0])) }
    }
}

/// One lock (`RigHairPhysics.Spring`), rooted where its layer's mesh is at its root.
#[derive(Debug, Clone)]
struct Lock {
    root: [f64; 2],
    chain: Chain,
    phase: f64,
    amplitude: f64,
    stiffness: f64,
    frequency: f64,
    damping_ratio: f64,
    /// The three vertices around the root and their weights.
    anchor: [(usize, f64); 3],
}

/// One hair layer's locks and how its vertices follow them.
#[derive(Debug, Clone)]
struct Layer {
    range: std::ops::Range<usize>,
    front: bool,
    locks: Vec<Lock>,
    /// Per vertex per lock, already times the lock's amplitude.
    weights: Vec<f32>,
    along: Vec<f32>,
    /// How it hangs back from a tilt of her head; none where it goes round with it.
    hang: Option<Hang>,
    pins: Option<Vec<f32>>,
    /// A fringe's vertices' shares of its left, middle and right (`bangWeights`), which `bangL`,
    /// `bangC` and `bangR` push across.
    bangs: Option<Vec<[f32; 3]>>,
    /// The surface: each edge (local indices) with its longest, each triangle, each vertex's give.
    edges: Vec<[u32; 2]>,
    triangles: Vec<[u32; 3]>,
    mobility: Vec<f32>,
    /// What lies between the surface's vertices, where the hair is drawn in finer cells than it swings by.
    between: Option<Between>,
    /// The tails the package says it is tied in: a turn of her head bends them besides.
    tails: Option<HairTails>,
}

/// Drawn vertices the swing is not worked out at, and the triangle of ones it is, that each lies in (`HairBetween`).
#[derive(Debug, Clone)]
struct Between {
    /// Per vertex of the layer, whether it is one of these.
    is: Vec<bool>,
    /// Each with its corners, and how much of each corner's swing it takes, in parts of `cells`.
    carried: Vec<(usize, [usize; 3], [f64; 3])>,
    cells: f64,
}

impl Between {
    /// What lies between, in a grid of `cols` by `rows` that draws each cell her hair swings by as `cells` by `cells`
    /// (`hairSwingCells`): a swung cell's two triangles are split as those drawn in it are, so that hair which only swings
    /// is drawn as it would be with no more than these.
    fn new([cols, rows]: [usize; 2], cells: usize) -> Between {
        let across = cols + 1;
        let mut is = vec![false; across * (rows + 1)];
        let mut carried = Vec::new();
        for row in 0..=rows {
            for col in 0..=cols {
                if row % cells == 0 && col % cells == 0 {
                    continue;
                }
                let (left, top) = ((col - col % cells).min(cols - cells), (row - row % cells).min(rows - cells));
                let (u, v) = (col - left, row - top);
                let a = top * across + left;
                let (b, c) = (a + cells, a + cells * across);
                is[row * across + col] = true;
                let (corners, parts) = if u + v <= cells { ([a, b, c], [cells - u - v, u, v]) } else { ([b, c + cells, c], [cells - v, u + v - cells, cells - u]) };
                carried.push((row * across + col, corners, parts.map(|p| p as f64)));
            }
        }
        Between { is, carried, cells: cells as f64 }
    }

    /// Carries them by how far those about them swung, from where they are this frame (`carryHairBetween`).
    fn carry(&self, candidate: &mut [[f32; 2]], base: &[[f32; 2]]) {
        for (at, corners, parts) in &self.carried {
            candidate[*at] = std::array::from_fn(|k| {
                let [a, b, c]: [f64; 3] = std::array::from_fn(|i| (candidate[corners[i]][k] as f64 - base[corners[i]][k] as f64) * parts[i]);
                (base[*at][k] as f64 + (a + b + c) / self.cells) as f32
            });
        }
    }
}

/// Her hair's motion, for every layer with locks.
#[derive(Debug, Clone)]
pub struct Hair {
    layers: Vec<Layer>,
}

/// What a frame's hair reads.
pub struct HairFrame<'a> {
    pub t: f64,
    pub elapsed: f64,
    /// Her head's turn (`angleX`), which tied tails trail (`HairTails`).
    pub turn: f64,
    pub face_scale: f64,
    /// Her head as it carries her hair, which hangs back from its tilt (`Hang`).
    pub carry: Carry<'a>,
    /// Her body's roll, radians (`bodyRoll`): each lock's offset is turned back by it.
    pub roll: f64,
    pub activation: f64,
    /// How far her fringe and the rest of her hair sway (`fhAmp`; `physAmp`, whose rest is 0.5),
    /// and how soft their tips are (`fhSoft`, `soft`): `[front, rear]`.
    pub amplitude: [f64; 2],
    pub softness: [f64; 2],
    /// Idle, a breeze stirs it (the Mac's `idle`).
    pub idle: bool,
    /// Her physics (the driver's `physics`): off, her locks hold as they are and add nothing.
    pub physics: bool,
    /// How far her fringe's left, middle and right are pushed across (`bangL`, `bangC`, `bangR`).
    pub bangs: [f64; 3],
}

impl Hair {
    /// The first lock's weight on each vertex of her first layer of locks.
    #[cfg(test)]
    pub(crate) fn first_weights(&self) -> Vec<f32> {
        let layer = &self.layers[0];
        layer.weights.iter().step_by(layer.locks.len()).copied().collect()
    }

    /// Each vertex's weight on each lock (by vertex, then lock) and how far along its locks it lies, of the layer of locks
    /// on `range` of her vertices.
    #[cfg(test)]
    pub(crate) fn bound(&self, range: &std::ops::Range<usize>) -> Option<(&[f32], &[f32])> {
        self.layers.iter().find(|l| l.range == *range).map(|l| (l.weights.as_slice(), l.along.as_slice()))
    }

    /// How firmly each vertex is held at her hairline and how far it may be moved back into shape, of the layer of
    /// locks on `range` of her vertices.
    #[cfg(test)]
    pub(crate) fn held(&self, range: &std::ops::Range<usize>) -> Option<(Option<&[f32]>, &[f32])> {
        self.layers.iter().find(|l| l.range == *range).map(|l| (l.pins.as_deref(), l.mobility.as_slice()))
    }

    /// Where the vertices of the layer of locks on `range` are put, swung to `swung` from `base`.
    #[cfg(test)]
    pub(crate) fn settled(&self, range: &std::ops::Range<usize>, mut swung: Vec<[f32; 2]>, base: &[[f32; 2]]) -> Option<Vec<[f32; 2]>> {
        constrain(self.layers.iter().find(|l| l.range == *range)?, &mut swung, base);
        Some(swung)
    }

    /// The fastest any lock swings against its root, in canvas pixels per second
    /// (`RigSceneMotion.hairSwing`): her player draws more often while it is fast.
    pub(crate) fn swing(&self) -> f64 {
        self.layers.iter().flat_map(|l| &l.locks).map(|lock| lock.chain.swing()).fold(0.0, f64::max)
    }

    pub fn new(playback: &Playback, mesh: &Mesh) -> Hair {
        let face = &playback.anchors.face;
        let shell = &playback.shell_profile;
        let mut layers = Vec::new();
        for (index, layer) in playback.layers.iter().enumerate() {
            let (Some(range), [cols, rows]) = (mesh.ranges[index].clone(), mesh.grids[index]) else { continue };
            if layer.strands.is_empty() || layer.phys.as_deref() != Some("hair") {
                continue;
            }
            let rest = &mesh.rest[range.clone()];
            let front = layer.role == "front-hair";
            layers.push(hair_layer(layer, rest, range, ([cols, rows], mesh.swing_cells[index]), front, face, shell));
        }
        Hair { layers }
    }

    /// Whether `range` is a hair layer's.
    pub(crate) fn holds(&self, range: &std::ops::Range<usize>) -> bool {
        self.layers.iter().any(|l| l.range == *range)
    }

    /// Steps every lock from where the layer's mesh now holds its root (`base`, before the hair),
    /// carried into the picture by `support` (her body's roll and lift, which her drawing takes
    /// after, about the lock's root): its root goes where it is seen, so a lock lags her body as it
    /// rolls and rises.
    pub(crate) fn step(&mut self, base: &[[f32; 2]], rest: &[[f32; 2]], f: &HairFrame<'_>, support: impl Fn([f64; 2], [f64; 2]) -> [f64; 2]) {
        for layer in &mut self.layers {
            let tuning = if layer.front { FRONT } else { REAR };
            if let Some(hang) = &mut layer.hang {
                hang.write(&f.carry);
            }
            for lock in &mut layer.locks {
                let (mut x, mut y) = (lock.root[0], lock.root[1]);
                for &(v, w) in &lock.anchor {
                    let v = layer.range.start + v;
                    x += (base[v][0] as f64 - rest[v][0] as f64) * w;
                    y += (base[v][1] as f64 - rest[v][1] as f64) * w;
                }
                let [x, y] = support([x, y], lock.root);
                let wind = if f.idle { 1.8 * (f.t * 0.8 + lock.phase).sin() + (f.t * 1.9 + lock.phase * 2.3).sin() } else { 0.0 };
                let t = Tuning {
                    omega: tuning.omega * lock.stiffness.sqrt() * lock.frequency,
                    damping: tuning.damping * lock.damping_ratio,
                    tip_stiffness: tuning.tip_stiffness / (1.0 + 0.3 * f.softness[if layer.front { 0 } else { 1 }].max(0.0)),
                    ..tuning
                };
                let wind_x = wind * if layer.front { 0.2 } else { 0.4 } * f.face_scale * t.omega * t.omega;
                lock.chain.step(x, y, &t, wind_x, f.elapsed);
            }
        }
        self.follow(f);
    }

    /// Has her hair's tails follow her head's turn; without her physics they hang still, wherever it turns.
    pub(crate) fn follow(&mut self, f: &HairFrame<'_>) {
        for tails in self.layers.iter_mut().filter_map(|l| l.tails.as_mut()) {
            tails.step(f.turn, f.elapsed, f.physics);
        }
    }

    /// For a package taken in place of another: each lock's next two steps hang it still from where they find its root
    /// (bodyFrames.ts `chain.hanging = 2`).
    pub(crate) fn hang_still(&mut self) {
        for lock in self.layers.iter_mut().flat_map(|l| &mut l.locks) {
            lock.chain.hanging = 2;
        }
    }

    /// Each lock's steps left hanging still (`hang_still`).
    #[cfg(test)]
    pub(crate) fn hanging(&self) -> Vec<u8> {
        self.layers.iter().flat_map(|l| &l.locks).map(|lock| lock.chain.hanging).collect()
    }

    /// Moves each hair vertex by its locks (`RigSecondaryDeformation.hair`), then holds the surface
    /// together (`RigHairSurface.constrain`) around `base`, where the vertices were before. The
    /// locks move each from `exact`, where it was in double, rounded once (`deformLayerVertices`).
    pub fn apply(&self, out: &mut [[f32; 2]], rest: &[[f32; 2]], base: &[[f32; 2]], exact: &[[f64; 2]], f: &HairFrame<'_>) {
        for layer in &self.layers {
            let n = layer.locks.len();
            for (local, v) in layer.range.clone().enumerate() {
                if layer.between.as_ref().is_some_and(|b| b.is[local]) {
                    continue;
                }
                let along = layer.along[local] as f64;
                let pin = layer.pins.as_ref().map_or(0.0, |p| p[local] as f64) * f.activation;
                let (mut x, mut y) = (0.0, 0.0);
                // Without her physics her locks add nothing; her fringe is still pushed across
                // (`secondaryDeformation.ts`: the bangs before the physics test).
                for (j, lock) in layer.locks.iter().enumerate().filter(|_| f.physics) {
                    let w = layer.weights[local * n + j] as f64 / lock.amplitude;
                    if w < 0.001 {
                        continue;
                    }
                    let o = lock.chain.offset(along);
                    x += w * o[0];
                    y += w * o[1];
                    let reach = 0.15 * lock.chain.link_length * LINKS as f64;
                    let across = (rest[v][0] as f64 - lock.root[0]).clamp(-reach, reach);
                    let turn = lock.chain.turn(along);
                    x += w * across * (turn.cos() - 1.0);
                    y += w * across * turn.sin();
                }
                let scale = f.amplitude[if layer.front { 0 } else { 1 }] * (1.0 - pin);
                let (s, c) = f.roll.sin_cos();
                let mut p = exact[v];
                // Her fringe pushed across, more toward its tips (`RigSecondaryDeformation.hair`).
                if let Some(bangs) = &layer.bangs {
                    let b = bangs[local].map(f64::from);
                    p[0] += (f.bangs[0] * b[0] + f.bangs[1] * b[1] + f.bangs[2] * b[2]) * (along.powf(1.4) * 22.0 * f.face_scale) * (1.0 - pin);
                }
                p[0] += (x * c + y * s) * scale;
                p[1] += (-x * s + y * c) * scale;
                // (In this mesh's coordinates already.)
                if let Some(hang) = layer.hang.as_ref().filter(|_| f.physics) {
                    let o = hang.offset(rest[v][1] as f64);
                    p[0] += o[0] * scale;
                    p[1] += o[1] * scale;
                }
                out[v] = [p[0] as f32, p[1] as f32];
            }
            if let Some(tails) = layer.tails.as_ref().filter(|_| f.physics) {
                tails.bend(&rest[layer.range.clone()], &base[layer.range.clone()], &mut out[layer.range.clone()], f.amplitude[1]);
            }
            constrain(layer, &mut out[layer.range.clone()], &base[layer.range.clone()]);
            if let Some(between) = &layer.between {
                between.carry(&mut out[layer.range.clone()], &base[layer.range.clone()]);
            }
        }
    }
}

fn hair_layer(
    layer: &crate::package::Layer,
    rest: &[[f32; 2]],
    range: std::ops::Range<usize>,
    ([cols, rows], cells): ([usize; 2], usize),
    front: bool,
    face: &crate::package::Span,
    shell: &ShellProfile,
) -> Layer {
    let (face_top, face_bottom) = (face.y0 as f64, face.y1 as f64);
    let strands: &[Strand] = &layer.strands;
    let count = strands.len();
    let spacing = if count > 1 {
        let mut gaps: Vec<f64> = strands.windows(2).map(|w| w[1].x - w[0].x).collect();
        gaps.sort_by(f64::total_cmp);
        gaps[gaps.len() >> 1]
    } else {
        120.0
    };
    let sigma = spacing * 0.6;
    let reference = (face_bottom - face_top).max(1.0);
    // `RigHairPhysics.dynamics`: a longer lock swings wider and slower.
    let dynamics: Vec<(f64, f64)> = strands
        .iter()
        .map(|s| {
            let length = s.tip_y - s.root_y;
            if !(length.is_finite() && length > 0.0) {
                return (1.0, 1.0);
            }
            let ratio = (length / reference).clamp(0.5, 2.5);
            (ratio, 1.0 / ratio)
        })
        .collect();
    // A lock left with one strand longer than her face is a side lock; bangs cut into it hold no
    // strand of their own. Hair further than about a strand's spacing from that strand goes with
    // her head instead of swinging with the side lock (`bindHair`); all of the layer hangs back from
    // a tilt alike, by its height (`Hang`).
    let side_lock = front && count == 1 && dynamics[0].0 > 1.0;
    let depths = if front { Vec::new() } else { depth_strands(strands, reference) };
    let depths = if depths.is_empty() { strands } else { &depths[..] };
    let (mut weights, mut along) = (vec![0.0f32; rest.len() * count], vec![0.0f32; rest.len()]);
    for (v, p) in rest.iter().enumerate() {
        let (x, y) = (p[0] as f64, p[1] as f64);
        let mut total = 0.0;
        for (j, s) in strands.iter().enumerate() {
            let w = (-((x - s.x) / sigma).powi(2)).exp();
            weights[v * count + j] = w as f32;
            total += w;
        }
        let (mut root, mut tip) = (0.0, 0.0);
        let reach = if side_lock { total.min(1.0) } else { 1.0 };
        if total > 1e-6 {
            for (j, depth) in depths.iter().enumerate() {
                // (Kept in singles, as the web keeps it, before it is weighed further: by its reach, then by its
                // lock's amplitude, in that order.)
                let w = (weights[v * count + j] as f64 / total) as f32 as f64;
                root += w * depth.root_y;
                tip += w * depth.tip_y;
                weights[v * count + j] = (w * reach * dynamics[j].0) as f32;
            }
        } else {
            weights[v * count] = if side_lock { 0.0 } else { dynamics[0].0 as f32 };
            (root, tip) = (depths[0].root_y, depths[0].tip_y);
        }
        along[v] = clamp((y - root) / (tip - root).max(1.0), 0.0, 1.0) as f32;
    }
    if !weights.iter().chain(&along).all(|w| w.is_finite()) {
        weights.iter_mut().for_each(|w| *w = 0.0);
    }
    // `RigHairPhysics.lockCharacter`: front-hair-N detunes by its number; a tuft above the face is quicker.
    let (frequency, damping_ratio) = if front {
        let detune = layer
            .name
            .strip_prefix("front-hair-")
            .filter(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit()))
            .and_then(|d| d.parse::<f64>().ok())
            .map_or(1.0, |n| 1.0 + 0.12 * (2.0 * (n * 0.618_033_988_7).fract() - 1.0));
        let tuft = layer.bottom() < face_top + (face_bottom - face_top) * 0.1;
        (detune * if tuft { 1.5 } else { 1.0 }, if tuft { 0.8 } else { 1.0 })
    } else {
        (1.0, 1.0)
    };
    // Rear hair: a pair of twin tails swings from its ties, looser than hair from the crown.
    let tied = if front { vec![None; count] } else { rear_strand_characters(strands, face) };
    let locks = strands
        .iter()
        .enumerate()
        .map(|(j, s)| Lock {
            root: [s.x, s.root_y],
            chain: Chain::new([s.x, s.root_y], [s.x, s.tip_y.max(s.root_y + 1.0)]),
            phase: j as f64 * 1.37 + layer.z as f64,
            amplitude: dynamics[j].0,
            stiffness: dynamics[j].1,
            frequency: tied[j].map_or(frequency, |t| t.0),
            damping_ratio: tied[j].map_or(damping_ratio, |t| t.1),
            anchor: anchor(rest, [cols, rows], cells, s.x, s.root_y),
        })
        .collect();
    let pins = if front && Mode::for_layer(layer.group.as_deref(), &layer.role) == Some(Mode::FrontHair) {
        let roots: Vec<(f64, f64)> = strands.iter().map(|s| (s.x, s.root_y)).collect();
        shell::pin_weights(rest, &roots, [layer.w as f64, layer.h as f64], rows, shell)
    } else {
        None
    };
    // Its left, middle and right parted 22% of her face's width either side of its middle.
    let bangs = front.then(|| {
        let (cx, half) = (face.center().0 as f64, (face.x1 - face.x0) as f64 * 0.22);
        rest.iter()
            .map(|p| {
                let l = smoothstep((p[0] as f64 - (cx - half)) / 36.0 + 0.5);
                let r = smoothstep((p[0] as f64 - (cx + half)) / 36.0 + 0.5);
                [(1.0 - l) as f32, (l * (1.0 - r)) as f32, r as f32]
            })
            .collect()
    });
    // Worked out in doubles and kept in singles, as the web's `Float32Array.map` keeps it.
    let mobility = along.iter().enumerate().map(|(v, &a)| (a as f64 * (1.0 - pins.as_ref().map_or(0.0, |p| p[v] as f64))) as f32).collect();
    // The triangles of the cells it swings by, most often the mesh's own, and each edge once, in the order they meet them.
    let mut triangles = Vec::new();
    let (across, n) = (cols as u32 + 1, cells as u32);
    for row in (0..rows as u32).step_by(cells) {
        for col in (0..cols as u32).step_by(cells) {
            let a = row * across + col;
            let (b, c) = (a + n, a + n * across);
            triangles.extend([[a, b, c], [b, c + n, c]]);
        }
    }
    let mut seen = std::collections::HashSet::new();
    let mut edges = Vec::new();
    for t in &triangles {
        for k in 0..3 {
            let (a, b) = (t[k].min(t[(k + 1) % 3]), t[k].max(t[(k + 1) % 3]));
            if seen.insert((a, b)) {
                edges.push([a, b]);
            }
        }
    }
    let hang = Hang::bind(dynamics.iter().map(|d| d.0), front, face, layer.bottom());
    let between = (cells > 1).then(|| Between::new([cols, rows], cells));
    let tails = layer.tails.as_ref().filter(|_| layer.role == "back-hair").and_then(|tails| HairTails::bind(rest, tails, between.as_ref().map(|b| b.is.as_slice())));
    Layer { range, front, locks, weights, along, hang, pins, bangs, edges, triangles, mobility, between, tails }
}

/// A strand of rear hair shorter than this, in face heights, is a stray end (`STRAY_STRAND`). A vertex has one depth down
/// the hair, averaged over the strands it follows; averaged with a strand a few pixels long, it ran from root to end
/// within a row or two of the mesh, and the swing of the long lock beside it folded the hair there. So depth beside a
/// stray end is measured along a longer strand: longer by `STRAY_RUN` times what it is short of this length, `STRAY_RISE`
/// of that above its root and the rest below its end. Most of the way down to its root the hair still stays with her
/// head; its own end is less than the whole way down, and swings less than it did.
const STRAY_STRAND: f64 = 0.45;
const STRAY_RUN: f64 = 3.0;
const STRAY_RISE: f64 = 0.15;

/// Rear hair's strands as depth is measured along them (`depthStrands`): stray ends made longer; none when every strand
/// is one, each then keeping its own.
fn depth_strands(strands: &[Strand], face_height: f64) -> Vec<Strand> {
    let missing = |s: &Strand| STRAY_STRAND * face_height - (s.tip_y - s.root_y);
    if strands.iter().all(|s| missing(s) > 0.0) {
        return Vec::new();
    }
    let longer = |s: &Strand| {
        let more = STRAY_RUN * missing(s).max(0.0);
        Strand { root_y: s.root_y - STRAY_RISE * more, tip_y: s.tip_y + (1.0 - STRAY_RISE) * more, ..*s }
    };
    strands.iter().map(longer).collect()
}

/// Twin tails swing from their ties, not from the scalp: looser, and they swing past and back
/// once before they settle (figure's `TIED_FREQUENCY`, `TIED_DAMPING`).
const TIED: (f64, f64) = (0.85, 0.4);
/// A twin tail is rooted beside the face, below this share of its height and above its chin
/// (`TIED_ROOT_DROP`), with one on the other side rooted within this share of the face's height of
/// it (`TIED_PAIR_SPREAD`). Hair spreading out below the chin, or a braid on one side, is not.
const TIED_ROOT_DROP: f64 = 0.3;
const TIED_PAIR_SPREAD: f64 = 0.25;

/// `rearStrandCharacters` (figure `hairPhysics.ts`, dde13fa): each strand of rear hair's frequency
/// and damping ratio apart from its length, `None` for hair falling from the crown.
pub(crate) fn rear_strand_characters(strands: &[Strand], face: &crate::package::Span) -> Vec<Option<(f64, f64)>> {
    let (x0, x1, y0, y1) = (face.x0 as f64, face.x1 as f64, face.y0 as f64, face.y1 as f64);
    let height = y1 - y0;
    let tied = |s: &Strand| (s.x < x0 || s.x > x1) && s.root_y > y0 + height * TIED_ROOT_DROP && s.root_y < y1;
    let left: Vec<&Strand> = strands.iter().filter(|s| tied(s) && s.x < x0).collect();
    let right: Vec<&Strand> = strands.iter().filter(|s| tied(s) && s.x > x1).collect();
    let paired = |s: &Strand| (if s.x < x0 { &right } else { &left }).iter().any(|o| (o.root_y - s.root_y).abs() <= height * TIED_PAIR_SPREAD);
    strands.iter().map(|s| (tied(s) && paired(s)).then_some(TIED)).collect()
}

/// The root's triangle in a layer's grid (`RigAttachmentMesh.bind`, the root held inside the
/// layer) and its weights there, carried on past the triangle to a root outside the layer
/// (`RigAttachmentMesh.offset`).
fn anchor(rest: &[[f32; 2]], [drawn, down]: [usize; 2], cells: usize, x: f64, y: f64) -> [(usize, f64); 3] {
    let (first, last) = (rest[0], rest[rest.len() - 1]);
    let (x0, y0, x1, y1) = (first[0] as f64, first[1] as f64, last[0] as f64, last[1] as f64);
    let (cols, rows) = (drawn / cells, down / cells);
    let gx = clamp((x - x0) / (x1 - x0).max(1e-6), 0.0, 1.0) * cols as f64;
    let gy = clamp((y - y0) / (y1 - y0).max(1e-6), 0.0, 1.0) * rows as f64;
    let (col, row) = ((gx.floor() as usize).min(cols - 1), (gy.floor() as usize).min(rows - 1));
    let (u, v) = (gx - col as f64, gy - row as f64);
    let a = (row * (drawn + 1) + col) * cells;
    let (b, c) = (a + cells, a + cells * (drawn + 1));
    let d = c + cells;
    let held = if u + v <= 1.0 { [(a, 1.0 - u - v), (b, u), (c, v)] } else { [(b, 1.0 - v), (d, u + v - 1.0), (c, 1.0 - u)] };
    let [p, q, r] = held.map(|(i, _)| [rest[i][0] as f64, rest[i][1] as f64]);
    let det = (q[1] - r[1]) * (p[0] - r[0]) + (r[0] - q[0]) * (p[1] - r[1]);
    if det.abs() < 1e-8 {
        return held;
    }
    let wp = ((q[1] - r[1]) * (x - r[0]) + (r[0] - q[0]) * (y - r[1])) / det;
    let wq = ((r[1] - p[1]) * (x - r[0]) + (p[0] - r[0]) * (y - r[1])) / det;
    [(held[0].0, wp), (held[1].0, wq), (held[2].0, 1.0 - wp - wq)]
}

/// `RigHairSurface.constrain`: no edge longer than a quarter past its length now, no triangle
/// thinner than a fifth of its area now, the roots held.
fn constrain(layer: &Layer, candidate: &mut [[f32; 2]], base: &[[f32; 2]]) {
    let d = |p: [f32; 2]| [p[0] as f64, p[1] as f64];
    let area = |p: &[[f32; 2]], [a, b, c]: [u32; 3]| {
        let (a, b, c) = (d(p[a as usize]), d(p[b as usize]), d(p[c as usize]));
        (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
    };
    let longest: Vec<f64> = layer
        .edges
        .iter()
        .map(|&[a, b]| {
            let (a, b) = (d(base[a as usize]), d(base[b as usize]));
            // Kept as the reference keeps it, a `Float32Array`.
            (js_hypot(b[0] - a[0], b[1] - a[1]) * 1.25) as f32 as f64
        })
        .collect();
    let mobility = &layer.mobility;
    open_turned_cells(layer, candidate, base);
    for pass in 0..64 {
        let mut corrected = false;
        if pass < 32 {
            for n in 0..layer.edges.len() {
                let e = if pass % 2 == 1 { layer.edges.len() - 1 - n } else { n };
                let [a, b] = layer.edges[e];
                let (a, b) = (a as usize, b as usize);
                let (pa, pb) = (d(candidate[a]), d(candidate[b]));
                let delta = [pb[0] - pa[0], pb[1] - pa[1]];
                let squared = delta[0] * delta[0] + delta[1] * delta[1];
                let (maximum, wa, wb) = (longest[e], mobility[a] as f64, mobility[b] as f64);
                if maximum < 1e-6 || squared <= maximum * maximum * 1.00002 || wa + wb <= 1e-12 {
                    continue;
                }
                let length = squared.sqrt();
                let scale = (length - maximum) / (length * (wa + wb));
                candidate[a] = [(pa[0] + delta[0] * scale * wa) as f32, (pa[1] + delta[1] * scale * wa) as f32];
                candidate[b] = [(pb[0] - delta[0] * scale * wb) as f32, (pb[1] - delta[1] * scale * wb) as f32];
                corrected = true;
            }
        }
        for n in 0..layer.triangles.len() {
            let t = layer.triangles[if pass % 2 == 1 { layer.triangles.len() - 1 - n } else { n }];
            let reference = area(base, t);
            if reference <= 1e-6 {
                continue;
            }
            let deficit = reference * 0.2 - area(candidate, t);
            if deficit <= reference * 1e-5 {
                continue;
            }
            let [a, b, c] = t.map(|i| i as usize);
            let (pa, pb, pc) = (d(candidate[a]), d(candidate[b]), d(candidate[c]));
            let (ax, ay) = (pb[1] - pc[1], pc[0] - pb[0]);
            let (bx, by) = (pc[1] - pa[1], pa[0] - pc[0]);
            let (cx, cy) = (pa[1] - pb[1], pb[0] - pa[0]);
            let (wa, wb, wc) = (mobility[a] as f64, mobility[b] as f64, mobility[c] as f64);
            let denominator = wa * (ax * ax + ay * ay) + wb * (bx * bx + by * by) + wc * (cx * cx + cy * cy);
            if denominator <= 1e-12 {
                continue;
            }
            let lambda = deficit / denominator;
            candidate[a] = [(pa[0] + lambda * wa * ax) as f32, (pa[1] + lambda * wa * ay) as f32];
            candidate[b] = [(pb[0] + lambda * wb * bx) as f32, (pb[1] + lambda * wb * by) as f32];
            candidate[c] = [(pc[0] + lambda * wc * cx) as f32, (pc[1] + lambda * wc * cy) as f32];
            corrected = true;
        }
        if !corrected {
            break;
        }
    }
}

/// `openTurnedCells` (hairSurface.ts): a triangle the swing carried inside out first has its corners' swing drawn together,
/// about where they swing between them, just as far as it takes to lie flat, so that the projection above never takes one
/// of two ways to turn it back on a hair's difference; one that is not inside out is left as it is.
fn open_turned_cells(layer: &Layer, candidate: &mut [[f32; 2]], base: &[[f32; 2]]) {
    let d = |p: [f32; 2]| [p[0] as f64, p[1] as f64];
    let area = |[a, b, c]: [[f64; 2]; 3]| (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
    for pass in 0..12 {
        let mut opened = false;
        for n in 0..layer.triangles.len() {
            let t = layer.triangles[if pass % 2 == 1 { layer.triangles.len() - 1 - n } else { n }].map(|i| i as usize);
            let rest = t.map(|i| d(base[i]));
            let reference = area(rest);
            let now = area(t.map(|i| d(candidate[i])));
            if reference <= 1e-6 || now >= reference * -1e-5 {
                continue;
            }
            let [a, b, c] = std::array::from_fn(|k| {
                let p = d(candidate[t[k]]);
                [p[0] - rest[k][0], p[1] - rest[k][1]]
            });
            // The less a corner may move, the more the others come to it.
            let [wa, wb, wc] = t.map(|i| 1.0 / (layer.mobility[i] as f64).max(1e-6));
            let middle: [f64; 2] = std::array::from_fn(|k| (a[k] * wa + b[k] * wb + c[k] * wc) / (wa + wb + wc));
            // Its area with a share s of the swing between its corners is reference + linear s + square s²: s at the first 0.
            let square = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
            let linear = now - reference - square;
            let share = 2.0 * reference / ((linear * linear - 4.0 * square * reference).max(0.0).sqrt() - linear);
            for (k, swing) in [a, b, c].into_iter().enumerate() {
                if layer.mobility[t[k]] > 0.0 {
                    candidate[t[k]] = std::array::from_fn(|i| (rest[k][i] + middle[i] + share * (swing[i] - middle[i])) as f32);
                }
            }
            opened = true;
        }
        if !opened {
            break;
        }
    }
}

/// Smoothstep on 0…1.
fn smoothstep(t: f64) -> f64 {
    let x = t.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

#[cfg(test)]
mod tests {
    use super::{Chain, LINKS, REAR};

    #[test]
    fn a_lock_made_to_hang_still_hangs_from_where_its_first_steps_find_its_root() {
        // hairChain.test.ts: not swung by the jump from where bones not yet posed had its root.
        let mut chain = Chain::new([10.0, 20.0], [10.0, 320.0]);
        chain.hanging = 2;
        // Its first step finds the root where bones not yet posed have it; its second, where they put it.
        chain.step(10.0, 20.0, &REAR, 0.0, 1.0 / 60.0);
        chain.step(40.0, 50.0, &REAR, 0.0, 1.0 / 60.0);
        assert_eq!(chain.hanging, 0);
        for _ in 0..60 {
            chain.step(40.0, 50.0, &REAR, 0.0, 1.0 / 60.0);
            for i in 0..=LINKS {
                assert!((chain.x[i] - 40.0).abs() < 1e-6, "x{i} {}", chain.x[i]);
                assert!((chain.y[i] - (50.0 + 60.0 * i as f64)).abs() < 1e-6, "y{i} {}", chain.y[i]);
                assert!(chain.offset[i][0].abs() < 1e-5, "offset{i} {:?}", chain.offset[i]);
            }
            assert!(chain.turns.iter().all(|turn| turn.abs() < 1e-6), "{:?}", chain.turns);
        }
        // Left to itself, a new lock is swung by it.
        let mut drawn = Chain::new([10.0, 20.0], [10.0, 320.0]);
        drawn.step(10.0, 20.0, &REAR, 0.0, 1.0 / 60.0);
        drawn.step(40.0, 50.0, &REAR, 0.0, 1.0 / 60.0);
        assert!((drawn.x[LINKS] - 40.0).abs() > 5.0, "{}", drawn.x[LINKS]);
    }
}
