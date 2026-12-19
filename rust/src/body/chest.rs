//! Her chest under her top (`RigChestPhysics`, `RigPhysicalMotion`, `breathe` in
//! `RigSecondaryDeformation`): her top rises toward the chest with each breath, and the chest
//! moves on a spring after her head and body, a little more than the top carries it.

use crate::driver::{Driver, Key};
use crate::face::head_roll;
use crate::package::{ChestProfile, Playback};
use crate::shell::smooth;

fn mix(from: f64, to: f64, amount: f64) -> f64 {
    from + (to - from) * amount
}

/// How the chest's push falls off over the top and how deep it stands (`SpatialField`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Field {
    vision: bool,
    lobe_center: f64,
    lobe_radius: f64,
    center_bridge: f64,
    pub(crate) depth_ratio: f64,
    pub(crate) near_depth_gain: f64,
    pub(crate) far_depth_gain: f64,
    pub(crate) silhouette_ratio: f64,
    breath_volume_gain: f64,
    breath_motion_gain: f64,
}

impl Field {
    /// `spatialField`.
    fn of(p: &ChestProfile) -> Field {
        let (support, garment) = (p.support_scale.clamp(0.0, 1.0), p.garment_motion_scale.clamp(0.0, 1.0));
        let structure = smooth((support * 0.65 + (1.0 - garment) * 0.35).clamp(0.0, 1.0));
        Field {
            vision: p.source == "ai-vision",
            lobe_center: 0.58,
            lobe_radius: 0.62,
            center_bridge: mix(0.7, 0.36, structure),
            depth_ratio: mix(0.34, 0.24, structure),
            near_depth_gain: mix(0.35, 0.18, structure),
            far_depth_gain: mix(0.15, 0.08, structure),
            silhouette_ratio: mix(0.065, 0.03, structure),
            breath_volume_gain: mix(0.08, 0.025, structure) * (0.65 + garment * 0.35),
            breath_motion_gain: (1.0 - structure * 0.72) * (0.55 + garment * 0.45),
        }
    }

    /// How much of the chest's motion a point of her top at `(x, y)` takes, in chest radii
    /// from its centre (`deformationWeight`): two lobes bridged in the middle as the import saw
    /// them, one soft mound otherwise.
    /// `skin`: the point's share of her chest as her rig skins her top to it (`WeightField`; 1 without one), which a
    /// chest not measured by vision takes it by (`chestDeformationWeight`).
    pub(crate) fn weight(&self, x: f64, y: f64, skin: f64) -> f64 {
        let vertical = vertical_weight(y);
        if vertical <= 0.0 {
            return 0.0;
        }
        if !self.vision {
            return skin.clamp(0.0, 1.0) * (-(x * x)).exp() * vertical;
        }
        let lobe = (x.abs() - self.lobe_center) / self.lobe_radius;
        let paired = (-(lobe * lobe)).exp() * vertical;
        paired * (self.center_bridge + (1.0 - self.center_bridge) * smooth(x.abs() / self.lobe_center))
    }
}

/// `COORDINATE_EPSILON`: two coordinates of the rig's grid this close are one.
const COORDINATE_EPSILON: f64 = 1e-5;

/// How much each point of her top goes with her chest, as her rig skins its top to its chest bone
/// (`ChestWeightField`, `buildChestWeightField`): the `a25d-topwear` part's vertices, a grid over the canvas (x and y
/// over its width), each weighted by its joints' weights on the `a25d-chest` bone.
#[derive(Debug, Clone, PartialEq)]
pub struct WeightField {
    xs: Vec<f32>,
    ys: Vec<f32>,
    weights: Vec<f32>,
}

impl WeightField {
    /// From the manifest's `bones` and `parts`; none without the bone or the part, or where the part's vertices are
    /// not one each at every crossing of a grid.
    ///
    /// From a manifest as it came: what cannot be read of a bone or a part (a number too large, say) is as if not there.
    pub(crate) fn of(manifest: &[u8]) -> Option<WeightField> {
        use crate::package::{loose, loose_fields, manifest_fields};
        use serde_json::{Value, value::RawValue};
        let fields = manifest_fields(manifest)?;
        let list = |key: &str| {
            let items: Vec<&RawValue> = loose(fields.get(key)?)?;
            let item = |json: &RawValue| loose_fields(json).map(|of| of.into_iter().filter_map(|(name, v)| Some((name, loose::<Value>(v)?))).collect::<serde_json::Map<_, _>>());
            Some(items.into_iter().map(|json| item(json).map_or(Value::Null, Value::Object)).collect::<Vec<_>>())
        };
        WeightField::read(&serde_json::json!({ "bones": list("bones")?, "parts": list("parts")? }))
    }

    /// `of`, of a manifest's `bones` and `parts`.
    pub(crate) fn read(manifest: &serde_json::Value) -> Option<WeightField> {
        let joint = manifest["bones"].as_array()?.iter().position(|b| b["id"] == "a25d-chest")?;
        let top = manifest["parts"].as_array()?.iter().find(|p| p["id"] == "a25d-topwear")?;
        let vertices = top["vertices"].as_array()?;
        if vertices.is_empty() {
            return None;
        }
        let at = |v: &serde_json::Value, k: &str| v["position"][k].as_f64();
        let unique = |k: &str| {
            let mut values: Vec<f64> = vertices.iter().filter_map(|v| at(v, k)).collect();
            values.sort_by(f64::total_cmp);
            let mut out: Vec<f64> = Vec::new();
            for v in values {
                if out.last().is_none_or(|last| (v - last).abs() > COORDINATE_EPSILON) {
                    out.push(v);
                }
            }
            out
        };
        let (xs, ys) = (unique("x"), unique("y"));
        if xs.len() * ys.len() != vertices.len() {
            return None;
        }
        let index = |coordinates: &[f64], value: f64| coordinates.iter().position(|c| (c - value).abs() <= COORDINATE_EPSILON);
        let mut weights = vec![0.0f32; vertices.len()];
        let mut populated = vec![false; vertices.len()];
        for v in vertices {
            let (column, row) = (index(&xs, at(v, "x")?)?, index(&ys, at(v, "y")?)?);
            let (joints, shares) = (v["joints"].as_array()?, v["weights"].as_array()?);
            let chest: f64 = joints.iter().enumerate().filter(|(_, j)| j.as_f64() == Some(joint as f64)).map(|(i, _)| shares.get(i).and_then(|w| w.as_f64()).unwrap_or(0.0)).sum();
            let at = row * xs.len() + column;
            weights[at] = chest.clamp(0.0, 1.0) as f32;
            populated[at] = true;
        }
        if populated.contains(&false) {
            return None;
        }
        Some(WeightField { xs: xs.iter().map(|&x| x as f32).collect(), ys: ys.iter().map(|&y| y as f32).collect(), weights })
    }

    /// `sampleChestWeight`: at (`x`, `y`) over the canvas's width, between the grid's points.
    pub(crate) fn sample(&self, x: f64, y: f64) -> f64 {
        let between = |coordinates: &[f32], value: f64| -> (usize, usize, f64) {
            if coordinates.len() <= 1 || value <= coordinates[0] as f64 {
                return (0, 0, 0.0);
            }
            let last = coordinates.len() - 1;
            if value >= coordinates[last] as f64 {
                return (last, last, 0.0);
            }
            for upper in 1..coordinates.len() {
                if value > coordinates[upper] as f64 {
                    continue;
                }
                let lower = upper - 1;
                let span = COORDINATE_EPSILON.max(coordinates[upper] as f64 - coordinates[lower] as f64);
                return (lower, upper, ((value - coordinates[lower] as f64) / span).clamp(0.0, 1.0));
            }
            (last, last, 0.0)
        };
        let ((x0, x1, tx), (y0, y1, ty)) = (between(&self.xs, x), between(&self.ys, y));
        let columns = self.xs.len();
        let w = |row: usize, column: usize| self.weights[row * columns + column] as f64;
        let (top, bottom) = (mix(w(y0, x0), w(y0, x1), tx), mix(w(y1, x0), w(y1, x1), tx));
        mix(top, bottom, ty).clamp(0.0, 1.0)
    }

    /// Each of `rest`'s points' (canvas pixels, `width` wide): `samplePlaybackChestWeights`.
    pub(crate) fn sample_all(&self, rest: &[[f32; 2]], width: f64) -> Vec<f32> {
        let scale = width.max(1.0);
        rest.iter().map(|p| self.sample(p[0] as f64 / scale, p[1] as f64 / scale) as f32).collect()
    }
}

/// `verticalWeight`: most at the chest's middle, less above toward the collar, none below.
fn vertical_weight(y: f64) -> f64 {
    if !y.is_finite() {
        return 0.0;
    }
    const CURVE: [(f64, f64); 5] = [(-1.2, 0.0), (-0.55, 0.62), (0.0, 1.0), (0.62, 0.68), (1.35, 0.0)];
    for w in CURVE.windows(2) {
        let (a, b) = (w[0], w[1]);
        if y > b.0 {
            continue;
        }
        return mix(a.1, b.1, smooth((y - a.0) / (b.0 - a.0).max(1e-6)));
    }
    0.0
}

/// The breath's swing about its middle, ±0.5 every 3.4 s (`breathResidual`).
pub(crate) fn breath_residual(t: f64) -> f64 {
    0.5 * (if t.is_finite() { t } else { 0.0 } * std::f64::consts::TAU / 3.4).sin()
}

/// The chest as the torso's turn swells it (`RigTorso.ChestShape`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Shape {
    pub(crate) center_x: f64,
    pub(crate) center_y: f64,
    pub(crate) radius_x: f64,
    pub(crate) radius_y: f64,
    pub(crate) scale: f64,
    pub(crate) field: Field,
}

/// The chest's motion for this frame, for the top's vertices (`RigSecondaryDeformation.Frame`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChestFrame {
    /// The breath, 0 out to 1 in.
    pub(crate) breath: f64,
    pub(crate) center_x: f64,
    /// Where the breath lifts the top toward, and its reach.
    pub(crate) region_y: f64,
    pub(crate) radius_y: f64,
    /// The chest's centre as it moves, and its radii.
    pub motion_y: f64,
    pub(crate) radius_x: f64,
    pub offset: [f64; 2],
    pub(crate) stretch: f64,
    pub(crate) volume: f64,
    pub(crate) field: Field,
    /// For the torso's turn; none when it shows too little to swell.
    pub(crate) shape: Option<Shape>,
}

impl ChestFrame {
    /// Where a vertex of her top at `p`, `rest` before any motion, goes as she breathes and her
    /// chest moves (`breathe`).
    /// `skin`: its share of her chest as her rig skins her top (`WeightField`; 1 without one).
    pub(crate) fn breathe(&self, mut p: [f32; 2], rest: [f32; 2], neck_x: f32, face_scale: f32, skin: f64) -> [f32; 2] {
        let (x, y) = (p[0] as f64, p[1] as f64);
        let mut q = [x, y];
        if y < self.region_y {
            q[1] -= self.breath * 2.2 * face_scale as f64 * smooth((self.region_y - y) / (self.radius_y * 2.0));
        }
        let nx = neck_x as f64;
        q[0] = nx + (q[0] - nx) * (1.0 + self.breath * 0.003);
        if self.offset != [0.0, 0.0] {
            let (rx, ry) = (rest[0] as f64 - self.center_x, rest[1] as f64 - self.motion_y);
            let weight = self.field.weight(rx / self.radius_x, ry / self.radius_y, skin);
            q[0] += self.offset[0] * weight;
            q[1] += self.offset[1] * weight;
            if self.stretch != 0.0 {
                let scale = 1.0 + self.stretch * weight;
                q[0] += rx * (1.0 / scale - 1.0);
                q[1] += ry * (scale - 1.0);
            }
        }
        p = [q[0] as f32, q[1] as f32];
        p
    }
}

/// How the chest moves (`Dynamics`).
#[derive(Debug, Clone, Copy, PartialEq)]
struct Dynamics {
    follow: f64,
    response: f64,
    frequency: f64,
    damping: f64,
    inertia: f64,
    body_excitation: f64,
    volume: f64,
    breath_motion: f64,
    breath_volume: f64,
}

impl Dynamics {
    /// `dynamics`. A chest her profile turns off (a man's) keeps its place on her and moves by nothing.
    fn of(p: &ChestProfile, field: &Field) -> Dynamics {
        if !p.enabled {
            return Dynamics { follow: 0.0, response: 0.0, frequency: 1.0, damping: 1.0, inertia: 1.0, body_excitation: 0.0, volume: 0.0, breath_motion: 0.0, breath_volume: 0.0 };
        }
        let (support, garment) = (p.support_scale.clamp(0.0, 1.0), p.garment_motion_scale.clamp(0.0, 1.0));
        let visible = if field.vision { p.visible_scale.clamp(0.0, 1.0) } else { p.visible_scale.clamp(0.0, 1.0).min(0.4) };
        let progress = ((visible - 0.1) / (0.85 - 0.1)).clamp(0.0, 1.0);
        let boost = ((visible - 0.5) / (0.75 - 0.5)).clamp(0.0, 1.0);
        let size = ((0.04 + (1.0 - 0.04) * smooth(progress)) * (1.0 + 0.75 * smooth(boost))).min(1.0);
        let dynamic = smooth(((visible - 0.52) / (0.8 - 0.52)).clamp(0.0, 1.0));
        let follow = (0.35 + (1.0 - 0.35) * garment.powf(0.25)) * (1.0 - 0.12 * support.powf(1.1)) * size;
        let response = motion_scale(p, field) * (0.55 + (1.0 - 0.55) * garment.powf(0.25)) * (1.0 - 0.08 * support.powf(1.15)) * size;
        Dynamics {
            follow,
            response: follow.min(response),
            frequency: (p.frequency_scale * (0.94 + support * 0.08)).clamp(0.7, 1.45),
            damping: ((0.86 + support * 0.82 + (1.0 - garment) * 0.18) * (1.0 - 0.58 * dynamic)).clamp(0.4, 1.9),
            inertia: mix(1.0, 5.5, dynamic),
            body_excitation: dynamic,
            volume: smooth(((visible - 0.55) / (0.8 - 0.55)).clamp(0.0, 1.0)),
            breath_motion: field.breath_motion_gain,
            breath_volume: field.breath_volume_gain,
        }
    }
}

/// `motionScale`: as authored, held down where the import saw little of her chest.
fn motion_scale(p: &ChestProfile, field: &Field) -> f64 {
    let authored = p.motion_scale.clamp(0.0, 1.25);
    if !field.vision {
        return authored;
    }
    let progress = ((p.visible_scale.clamp(0.0, 1.0) - 0.1) / (0.85 - 0.1)).clamp(0.0, 1.0);
    authored.min(0.22 + (1.14 - 0.22) * smooth(progress))
}

/// A spring after its target, stepped at 120 Hz (`Spring`).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Spring {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    previous: [f64; 2],
    offset: [f64; 2],
    started: bool,
}

impl Spring {
    fn step(&mut self, target: [f64; 2], dt: f64, frequency: f64, damping: f64) {
        if !(target[0].is_finite() && target[1].is_finite() && dt.is_finite()) {
            return;
        }
        if !self.started {
            (self.x, self.y, self.previous, self.offset) = (target[0], target[1], target, [0.0; 2]);
            // It is set where it hangs by the first frame with time in it, as the Mac's first
            // frame always has some; one with none leaves it to be set again.
            if dt <= 0.0 {
                return;
            }
            self.started = true;
        }
        let dt = dt.clamp(0.001, 0.05);
        let (tvx, tvy) = ((target[0] - self.previous[0]) / dt, (target[1] - self.previous[1]) / dt);
        let (frequency, damping) = (frequency.clamp(0.7, 1.45), damping.clamp(0.4, 2.0));
        let stiffness = frequency * frequency;
        let steps = crate::shell::steps(dt, 120.0);
        let h = dt / steps as f64;
        let from = self.previous;
        for i in 0..steps {
            let blend = (i + 1) as f64 / steps as f64;
            let (sx, sy) = (from[0] + (target[0] - from[0]) * blend, from[1] + (target[1] - from[1]) * blend);
            let ax = -68.0 * stiffness * (self.x - sx) - 7.4 * frequency * damping * (self.vx - tvx);
            let ay = -82.0 * stiffness * (self.y - sy) - 8.0 * frequency * damping * (self.vy - tvy);
            self.vx += ax * h;
            self.vy += ay * h;
            self.x += self.vx * h;
            self.y += self.vy * h;
        }
        self.previous = target;
        self.offset = [self.x - target[0], self.y - target[1]];
    }
}

/// What moves her chest: her head's turn, nod and roll, her body's lean, and her breath's swing about its middle.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Drive {
    yaw: f64,
    pitch: f64,
    roll: f64,
    body: f64,
    breath: f64,
}

/// Her chest's motion, kept from frame to frame (`RigPhysicalMotion`'s chest).
#[derive(Debug, Clone)]
pub struct Chest {
    profile: ChestProfile,
    field: Field,
    dynamics: Dynamics,
    shape: Option<Shape>,
    spring: Spring,
    /// What moved it at its last step, from which another package's targets follow (`chestDrive`).
    drive: Drive,
    face_scale: f64,
    neck: [f64; 2],
    face_cy: f64,
    /// How far in front her top is drawn (`topwearDepth`).
    depth: f64,
}

impl Chest {
    /// Takes her chest's spring as it was moving from `last`, on the package this one replaces (the TypeScript body's one
    /// `chest` spring state, `carryChestSpring`): lagging as it did, its pixels hers (her face is larger or smaller), by
    /// where what last moved it would have taken her chest here. Left where it was, it would take one target's jump to
    /// the other for her moving. A chest that is not to move takes nothing on, and one after it starts at rest, its
    /// spring never having been (`bind` in bodyFrames.ts).
    pub(crate) fn carry_on(&mut self, last: &Chest) {
        if !self.profile.enabled {
            return;
        }
        let (was, scale) = (last.spring, self.face_scale / last.face_scale);
        self.drive = last.drive;
        let target = self.targets(&last.drive)[1];
        if !was.started || !scale.is_finite() || scale <= 0.0 || !target[0].is_finite() || !target[1].is_finite() {
            return;
        }
        let offset = was.offset.map(|v| v * scale);
        self.spring = Spring {
            x: target[0] + offset[0],
            y: target[1] + offset[1],
            vx: was.vx * scale,
            vy: was.vy * scale,
            previous: target,
            offset,
            started: true,
        };
    }

    /// Where `drive` carries her chest, and where its spring goes after that and the body's push (`writeChestTargets`).
    fn targets(&self, drive: &Drive) -> [[f64; 2]; 2] {
        let (f, dy) = (self.face_scale, &self.dynamics);
        let Drive { yaw, pitch, roll, body, breath } = *drive;
        let breath_y = if breath == 0.0 || dy.breath_motion <= 0.0 { 0.0 } else { -breath.clamp(-0.5, 0.5) * 1.2 * f * dy.breath_motion.clamp(0.0, 1.0) };
        let target = [(yaw * 5.5 - roll * 4.5) * f, -pitch * 4.5 * f + breath_y];
        [target, [target[0], target[1] + body * 20.0 * f * dy.body_excitation.clamp(0.0, 1.0)]]
    }

    /// Her chest, if her rig has a profile of it that reads: one it turns off too, whose top breathes and turns about
    /// where it is, though nothing of it moves or swells.
    pub fn new(playback: &Playback) -> Option<Chest> {
        let profile = playback.chest_profile.clone().filter(|p| p.valid(playback.canvas_width(), playback.canvas_height()))?;
        let field = Field::of(&profile);
        let a = &playback.anchors;
        let visible = smooth(profile.visible_scale.clamp(0.0, 1.0));
        let garment = 0.4 + (1.0 - 0.4) * profile.garment_motion_scale.clamp(0.0, 1.0).sqrt();
        let scale = visible * garment;
        let shape = (profile.enabled && scale > 1e-6).then_some(Shape {
            center_x: profile.center_x,
            center_y: profile.center_y,
            radius_x: profile.radius_x.max(1.0),
            radius_y: profile.radius_y.max(1.0),
            scale,
            field,
        });
        Some(Chest {
            dynamics: Dynamics::of(&profile, &field),
            field,
            shape,
            spring: Spring::default(),
            drive: Drive::default(),
            face_scale: a.face_scale.max(0.01) as f64,
            neck: [a.neck_pivot.x as f64, a.neck_pivot.y as f64],
            face_cy: a.face.center().1 as f64,
            depth: playback.layers.iter().find(|l| l.role == "topwear").map_or(0.9, |l| l.depth as f64),
            profile,
        })
    }

    /// Steps the chest after her head and body `d` by `dt` seconds at `t`, and says how her top
    /// moves with it (`step`, then `prepareVisibleFrame`); `weight` of her breath comes through.
    /// Without her `physics` it keeps no volume: the spring still steps (`bodyFrames.ts`).
    pub fn step(&mut self, d: &Driver, t: f64, dt: f64, weight: f64, physics: bool) -> ChestFrame {
        let (ax, ay, az) = (d[Key::angleX], d[Key::angleY], d[Key::angleZ]);
        // Where the chest would be with the head and the breath, and the body's push.
        let residual = breath_residual(t) * weight;
        self.drive = Drive { yaw: ax, pitch: ay, roll: az, body: d[Key::body], breath: residual };
        let [target, driven] = self.targets(&self.drive);
        let f = self.face_scale;
        let (p, dy) = (&self.profile, &self.dynamics);
        if p.enabled {
            self.spring.step(driven, dt, dy.frequency, dy.damping);
        }
        // What the top already carries it (`topwearMotion`).
        let (s, c) = head_roll(az).sin_cos();
        let (rx, ry) = (p.center_x - self.neck[0], p.center_y - self.neck[1]);
        let mut x = p.center_x + (rx * c - ry * s - rx) * 0.16;
        let mut y = p.center_y + (rx * s + ry * c - ry) * 0.16;
        let depth = self.depth - 1.0;
        x += 0.16 * f * (ax * (14.0 + 40.0 * depth) + ax * (self.neck[1] - y) * 0.028);
        y += 0.16 * f * (-ay * (9.0 + 30.0 * depth) - ay * depth * (y - self.face_cy) * 0.05);
        let parent = [x - p.center_x, y - p.center_y];
        // How much her chest follows and lags, by the driver's `bust` (`followMix`, `responseMix`;
        // its rest, 2.5, gives their full), and where its motion centres, by `bustY`.
        let bust = ((d[Key::bust] / 2.5) * 2.0).clamp(0.0, 1.6);
        let follow = (dy.follow * bust).clamp(0.0, 0.58);
        let response = (dy.response * bust).clamp(0.0, 0.94);
        let center_y = p.center_y + (d[Key::bustY] - 1.0) * 70.0 * f;
        let lag = [self.spring.offset[0] * response * dy.inertia, self.spring.offset[1] * response * dy.inertia];
        let stretch_limit = 0.06;
        let stretch = if p.radius_y > 0.0 && lag[1].is_finite() { stretch_limit * (0.45 * lag[1] / p.radius_y / stretch_limit).tanh() } else { 0.0 };
        ChestFrame {
            breath: 0.5 + residual,
            center_x: p.center_x,
            region_y: p.center_y,
            radius_y: p.radius_y,
            motion_y: center_y,
            radius_x: p.radius_x,
            offset: [(target[0] - parent[0]) * follow + lag[0], (target[1] - parent[1]) * follow + lag[1]],
            stretch: if physics { stretch * dy.volume } else { 0.0 },
            volume: 1.0 + residual * dy.breath_volume,
            field: self.field,
            shape: self.shape.map(|shape| Shape { center_y, ..shape }),
        }
    }
}
