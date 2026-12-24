//! Her last frame as a pose, and a pose as a frame to draw (`poseFrame.ts`): the frame drawn for a pose is made beside
//! her, and nothing of her is touched, so she goes on from where she was.

use super::{Drawn, Pose, Stage, Sticker, crying, masks, sweep};
use crate::driving::Switches;
use crate::mesh::Mesh;
use crate::package::{Layer, Playback};
use crate::pose::{Data, FigurePose, POSE_VERSION, floats, number};
use crate::posture::pitch_coefficients;

/// A pose as a frame to draw: what `Renderer::draw` takes, in place of a tick's.
#[derive(Debug, Clone)]
pub struct PoseFrame {
    pub pose: Pose,
    /// Every vertex's position (`FigurePlayer::positions`).
    pub positions: Vec<[f32; 2]>,
}

/// A layer carried whole by a transform (`moves` false: `shaderGlobalTransform` without `localDynamic`), its vertices as
/// they rest.
#[derive(Debug, Clone)]
pub(crate) struct Whole {
    pub(crate) layer: usize,
    /// Column-major 3 × 3 (`layerTransform`).
    transform: [f32; 9],
    /// Three of its vertices not on one line, which tell its transform.
    corners: [usize; 3],
}

impl Whole {
    /// Every layer of hers carried whole. `modelled`: the gestures each side plays as a model; `attachments`: what is
    /// held on something; `hanging`: how a layer hangs from where it is held; `cut`: whether one hangs where it was cut;
    /// `swings`: whether one swings over its carry by chains it is given.
    pub(super) fn of_all(
        playback: &Playback,
        mesh: &Mesh,
        modelled: &[Option<Vec<&str>>; 2],
        attachments: &[crate::attach::Attachment],
        hanging: impl Fn(usize) -> Option<crate::earwear::Hangs>,
        cut: impl Fn(usize) -> bool,
        swings: impl Fn(usize) -> bool,
    ) -> Vec<Whole> {
        (0..playback.layers.len())
            .filter(|&i| !mesh.clipped(i))
            .filter(|&i| {
                let layer = &playback.layers[i];
                let held = attachments.iter().find(|a| a.layer() == i);
                let bends = held.is_some_and(|a| a.turned() || a.hosts()[1].is_some()) || hanging(i) == Some(crate::earwear::Hangs::Below) || cut(i) || swings(i);
                let flat = crate::gesture::raised_flat(layer, modelled);
                !bends && !flat && !local_dynamic(playback, layer)
            })
            .filter_map(|layer| Whole::of(mesh, layer))
            .collect()
    }

    pub(crate) fn of(mesh: &Mesh, layer: usize) -> Option<Whole> {
        let rest = &mesh.rest[mesh.ranges[layer].clone()?];
        let along = |of: fn([f32; 2]) -> f32| (0..rest.len()).max_by(|&a, &b| of(rest[a]).total_cmp(&of(rest[b])));
        let corners = [along(|p| -p[0] - p[1])?, along(|p| p[0] - p[1])?, along(|p| p[1] - p[0])?];
        let mut identity = [0.0; 9];
        (identity[0], identity[4], identity[8]) = (1.0, 1.0, 1.0);
        Some(Whole { layer, transform: identity, corners })
    }

    /// Its transform, told from where its vertices `at` are.
    pub(crate) fn told(&self, rest: &[[f32; 2]], at: &[[f32; 2]]) -> Option<[f32; 9]> {
        told(self.corners.map(|v| rest[v]), self.corners.map(|v| at[v]))
    }

    /// Its transform this frame, `drawn` where what carries it wrote one, else told from where `positions` have it; and
    /// its vertices where that puts them, in singles as the vertex stage multiplies them.
    pub(super) fn carry(&mut self, mesh: &Mesh, drawn: Option<[f32; 9]>, positions: &mut [[f32; 2]]) {
        let Some(range) = mesh.ranges[self.layer].clone() else { return };
        let (rest, at) = (&mesh.rest[range.clone()], &mut positions[range]);
        let Some(transform) = drawn.or_else(|| self.told(rest, at)) else { return };
        self.transform = transform;
        for (p, r) in at.iter_mut().zip(rest) {
            *p = placed(&transform, *r);
        }
    }
}

/// `layer`'s vertices where `transform` puts them as they rest.
pub(super) fn carry_whole(layer: usize, transform: &[f32; 9], mesh: &Mesh, positions: &mut [[f32; 2]]) {
    let Some(range) = mesh.ranges[layer].clone() else { return };
    for (p, r) in positions[range.clone()].iter_mut().zip(&mesh.rest[range]) {
        *p = placed(transform, *r);
    }
}

/// The map taking each of `from` to its `to`.
fn told(from: [[f32; 2]; 3], to: [[f32; 2]; 3]) -> Option<[f32; 9]> {
    let [a, b, c] = from.map(|p| p.map(f64::from));
    let (u, v) = ([b[0] - a[0], b[1] - a[1]], [c[0] - a[0], c[1] - a[1]]);
    let det = u[0] * v[1] - u[1] * v[0];
    if det.abs() < 1e-9 {
        return None;
    }
    let mut m = [0.0; 9];
    m[8] = 1.0;
    for axis in 0..2 {
        let [a1, b1, c1] = to.map(|p| f64::from(p[axis]));
        let (du, dv) = (b1 - a1, c1 - a1);
        let (x, y) = ((du * v[1] - dv * u[1]) / det, (dv * u[0] - du * v[0]) / det);
        m[axis] = x as f32;
        m[3 + axis] = y as f32;
        m[6 + axis] = (a1 - x * a[0] - y * a[1]) as f32;
    }
    Some(m)
}

pub(crate) fn placed(m: &[f32], [x, y]: [f32; 2]) -> [f32; 2] {
    [m[0] * x + m[3] * y + m[6], m[1] * x + m[4] * y + m[7]]
}

/// Whether the reference player works out `layer`'s vertices (`localDynamic`, `resolveAnime25DLayerDeformationPolicy`),
/// not what it is held on.
pub(crate) fn local_dynamic(playback: &Playback, layer: &Layer) -> bool {
    const LOCAL: [&str; 8] = ["eye-close", "eye-close2", "eye-dizzy", "eye-squeeze", "eye-cry", "eyebrow", "face", "nose"];
    !crate::piece_swing::carried_whole(playback, layer)
        || !crate::attach::rigid(layer)
            && (LOCAL.contains(&layer.role.replace('_', "-").as_str())
                || layer.fade.as_deref().is_some_and(|fade| !fade.is_empty() && fade != "maniacEyeShadow" && fade != "maniacMouthShadow"))
}

impl Stage {
    /// Whose poses she gives and draws (`figureKey`); none for a playback not read by `Rig::read`.
    fn figure_key(&self, playback: &Playback, mesh: &Mesh) -> Option<String> {
        Some(playback.told?.key(self.modelled.named(), mesh.clip.as_ref().map_or(0, |c| c.vertices.len() * 2), playback.continuous_mouth.is_some()))
    }

    /// The last frame drawn, as a pose (`capturePose`), with her driver's `switches`. None before one is drawn.
    pub(crate) fn pose(&self, playback: &Playback, mesh: &Mesh, switches: &Switches) -> Option<FigurePose> {
        let Drawn { pose, lift, pitch, driver } = self.drawn.as_ref()?;
        if self.positions.len() != mesh.rest.len() {
            return None;
        }
        let n = |v: f32| Data::Number(f64::from(v));
        let numbers = crate::frame::keys().map(|(name, key)| (name.to_owned(), Data::Number(driver[key])));
        let switches = Switches::NAMES.iter().filter_map(|name| Some(((*name).to_owned(), Data::Bool(switches.get(name)?))));
        let driver = Data::Record(numbers.chain(switches).collect());
        let order = crate::pose_key::order(playback);
        let mut place = vec![0; order.len()];
        for (at, &i) in order.iter().enumerate() {
            place[i] = at;
        }
        // (What a bust's gesture keeps of her sleeve goes with the arm: said where it lies.)
        let whole: Vec<Option<&Whole>> = (0..order.len()).map(|i| self.whole.iter().find(|w| w.layer == i && !self.modelled.hangs(i))).collect();
        let layers = order
            .iter()
            .map(|&i| {
                let mut transform = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
                if let Some(whole) = whole[i] {
                    transform = whole.transform;
                }
                let vertices = mesh.ranges[i].clone().filter(|_| whole[i].is_none() && !mesh.clipped(i));
                Data::record([
                    ("transform", Data::F32(transform.to_vec())),
                    ("opacity", n(pose.layers[i][0])),
                    ("multiply", Data::or_null(self.figure.tinted(i).then(|| Data::F32(pose.tints[i][..3].to_vec())))),
                    ("behindFace", n(pose.behind.iter().find(|(l, _)| *l == i).map_or(0.0, |(_, b)| *b))),
                    ("vertices", Data::or_null(vertices.map(|r| Data::F32(self.positions[r].as_flattened().to_vec())))),
                ])
            })
            .collect();
        let [px, py, height, angle] = pose.bend;
        let (sine, cosine) = f64::from(angle).sin_cos();
        let canvas = playback.pixel_canvas;
        let frame = Data::record([
            ("viewWidth", n(canvas.width)),
            ("viewHeight", n(canvas.height)),
            ("bodyPivotX", n(px)),
            ("bodyPivotY", n(py)),
            ("bodyRotationCosine", Data::Number(cosine)),
            ("bodyRotationSine", Data::Number(sine)),
            ("bodyBendHeight", n(height)),
            ("time", Data::Number(pose.time)),
            ("eyeCry", n(pose.cry[1])),
            (
                "bodyLift",
                Data::record([
                    ("centerX", Data::Number(lift.lift[0])),
                    ("upperY", Data::Number(lift.lift[1])),
                    ("lowerY", Data::Number(lift.lift[2])),
                    ("amount", Data::Number(lift.lift[3])),
                    ("pitch", Data::Number(pitch.0)),
                    ("depth", Data::Number(pitch.1)),
                    ("shoulderY", Data::Number(lift.pitch[0])),
                ]),
            ),
        ]);
        let mut taken = Data::record([
            ("version", Data::Number(f64::from(POSE_VERSION))),
            ("figure", Data::Text(self.figure_key(playback, mesh)?)),
            ("time", Data::Number(pose.time)),
            ("driver", driver),
            ("frame", frame),
            ("order", Data::U16(self.sequence(pose, playback).iter().map(|&i| place[i] as u16).collect())),
            ("layers", Data::List(layers)),
            ("collar", Data::or_null(mesh.clip.as_ref().map(|c| Data::F32(self.positions[c.vertices.clone()].as_flattened().to_vec())))),
            (
                "mouth",
                Data::or_null(self.painted_mouth.as_ref().map(|m| {
                    let [wide, round, narrow] = m.shape().map(Data::Number);
                    Data::record([("wide", wide), ("round", round), ("narrow", narrow)])
                })),
            ),
            ("browOverHair", Data::Number(if playback.layers.iter().any(|l| l.role == "eyebrow") { self.brows.0 } else { 0.0 })),
            (
                "sticker",
                Data::or_null(pose.sticker.map(|s| {
                    Data::record([("time", Data::Number(pose.time)), ("amount", n(s.amount)), ("x", n(s.at[0])), ("y", n(s.at[1])), ("size", n(s.size))])
                })),
            ),
            ("arms", self.modelled.taken(&pose.arms)),
        ]);
        // (Said only for a figure with switches.)
        if let (Data::Record(fields), false) = (&mut taken, pose.switched.is_empty()) {
            fields.insert("switched".into(), Data::numbers(pose.switched.iter().copied()));
        }
        Some(FigurePose(taken))
    }

    /// Her layers in the order `pose` draws them.
    fn sequence(&self, pose: &Pose, playback: &Playback) -> Vec<usize> {
        pose.order.clone().unwrap_or_else(|| (0..playback.layers.len()).collect())
    }

    /// The frame that draws `of` (`poseFits`, `poseFrame`); none if it is not of this figure, whole: every layer, vertex
    /// and arm she is drawn with.
    pub(crate) fn pose_frame(&self, playback: &Playback, mesh: &Mesh, of: &FigurePose) -> Option<PoseFrame> {
        let of = &of.0;
        let count = playback.layers.len();
        if !matches!(of.get("version")?.number()?, 1.0 | 2.0) || of.get("figure")?.text()? != self.figure_key(playback, mesh)? {
            return None;
        }
        let Data::U16(sequence) = of.get("order")? else { return None };
        let mut seen = vec![false; count];
        if sequence.len() != count || !sequence.iter().all(|&at| seen.get_mut(usize::from(at)).is_some_and(|seen| !std::mem::replace(seen, true))) {
            return None;
        }
        let compiled = crate::pose_key::order(playback);
        let frame = of.get("frame")?;
        let n = |key: &str| number(frame.get(key));
        for key in ["viewWidth", "viewHeight"] {
            n(key)?;
        }
        let angle = n("bodyRotationSine")?.atan2(n("bodyRotationCosine")?);
        let time = n("time")?;
        let (lift, pitch) = match frame.get("bodyLift") {
            None => ([0.0; 4], [0.0; 4]),
            Some(lift) => {
                let n = |key: &str| number(lift.get(key));
                let or = |key: &str| match lift.get(key) {
                    None => Some(None),
                    v => number(v).map(Some),
                };
                let [center, upper, lower, amount] = [n("centerX")?, n("upperY")?, n("lowerY")?, n("amount")?];
                let (pitch, depth, shoulder) = (or("pitch")?, or("depth")?, or("shoulderY")?);
                ([center, upper, lower, amount].map(|v| v as f32), pitch_coefficients(shoulder.unwrap_or(upper), lower, pitch.unwrap_or(0.0), depth.unwrap_or(0.0)).map(|v| v as f32))
            }
        };
        let own = of.get("layers")?.list().filter(|own| own.len() == count)?;
        let mut positions = mesh.rest.clone();
        let mut states = self.drawn.as_ref().map(|d| d.pose.layers.clone()).filter(|l| l.len() == count).unwrap_or_else(|| super::layers(playback, &crate::Driver::default(), &[0.0; 5], 1.0));
        let (mut tints, mut behind) = (vec![[1.0; 4]; count], Vec::new());
        for (&i, own) in compiled.iter().zip(own) {
            let transform = floats(own.get("transform")?, 9)?;
            let opacity = number(own.get("opacity"))? as f32;
            states[i][0] = opacity;
            states[i][3] = masks(&playback.layers[i], opacity);
            match own.get("multiply")? {
                Data::Null => {}
                multiply => tints[i][..3].copy_from_slice(floats(multiply, 3)?),
            }
            let b = number(own.get("behindFace"))? as f32;
            if b > 0.0 {
                behind.push((i, b));
            }
            let range = mesh.ranges[i].clone();
            let rests = mesh.clipped(i) || range.is_none() || self.whole.iter().any(|w| w.layer == i && !self.modelled.hangs(i));
            let vertices = match (own.get("vertices")?, rests) {
                (Data::Null, true) => None,
                // (It did not move up to 0.5.1: a pose of then has none, and lay as it rests.)
                (Data::Null, false) if playback.layers[i].role == "arm-variant" => None,
                (vertices, false) => Some(floats(vertices, range.clone().map_or(0, |r| r.len()) * 2)?),
                _ => return None,
            };
            let Some(range) = range.filter(|_| !mesh.clipped(i)) else { continue };
            for (v, p) in positions[range].iter_mut().enumerate() {
                *p = placed(transform, vertices.map_or(*p, |at| [at[2 * v], at[2 * v + 1]]));
            }
        }
        match (of.get("collar")?, &mesh.clip) {
            (Data::Null, None) => {}
            (collar, Some(clip)) => positions[clip.vertices.clone()].copy_from_slice(floats(collar, clip.vertices.len() * 2)?.as_chunks::<2>().0),
            _ => return None,
        }
        let mouth = match (of.get("mouth")?, &self.painted_mouth) {
            (Data::Null, None) => None,
            (mouth, Some(painted)) => {
                let n = |key: &str| number(mouth.get(key));
                Some(painted.shown_as([n("wide")?, n("round")?, n("narrow")?]))
            }
            _ => return None,
        };
        let switched = match of.get("switched") {
            // (A pose that does not say moves none.)
            None => Vec::new(),
            shares => crate::pose::numbers(shares?, playback.drawing.as_ref().map_or(0, |d| d.switches.len()))?,
        };
        let brows = match of.get("browOverHair") {
            // (Not said in a pose written before it was: as hers show now.)
            None => self.brows.0,
            shown => number(shown)?,
        };
        let sticker = match of.get("sticker")? {
            Data::Null => None,
            sticker => {
                let n = |key: &str| number(sticker.get(key));
                Some(Sticker { at: [n("x")? as f32, n("y")? as f32], size: n("size")? as f32, amount: n("amount")? as f32, phase: sweep(n("time")?) })
            }
        };
        let (arms, worn) = self.modelled.drawn_pose(of.get("arms")?)?;
        let pose = Pose {
            bend: [n("bodyPivotX")? as f32, n("bodyPivotY")? as f32, n("bodyBendHeight")? as f32, angle as f32],
            lift,
            pitch,
            layers: states,
            tints,
            sticker,
            cry: crying(time, n("eyeCry")? as f32),
            behind,
            order: Some(sequence.iter().map(|&at| compiled[usize::from(at)]).collect()),
            mouth,
            arms,
            follow: self.modelled.follows(),
            worn,
            switched,
            brows_over_hair: brows as f32,
            time,
            // (A glint passes, and is no part of a pose.)
            glints: Vec::new(),
        };
        Some(PoseFrame { pose, positions })
    }
}
