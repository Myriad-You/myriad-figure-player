//! One side's arm as a 3D model (`Arm3DSide`, `arm3dArm.ts`): always the arm on that side,
//! hanging too, raised to whichever of its gestures is wanted, one at a time. Bound once from her
//! layers (its pictures made on the CPU, `Tex`), stepped each frame, and handed to the renderer
//! as a `Bound` and a `Frame` to draw.

#[path = "side_pose.rs"]
mod pose;

use std::sync::{Arc, Mutex};

use super::bake::{self, Pass, Pictures};
use super::hung::hung_point;
use super::look::{self, BUST_LIFTED, Wear};
use super::math::{V3, add, hand_exactness, hypot3, mul, norm, smoothstep, sub};
use super::mesh::{cap_reach, hand_mesh, keep_whole, palm_as_modelled, same_face, shoulder_is_bare, sleeve_aside, sleeve_mesh, wrist_mesh};
use super::model::{ArmModel, Shape};
use super::motion::{Hang, Motion, Pose, forearm_over};
use super::picture::Tex;
use super::prepare::{self, AtlasPixels, HeldOn, PortraitOn, Rect, Source as Layer, body_over, compose, cut_edge, ground_clip, held_clip, ink, project, split, upper_arm_alone, wrist_tone};
use super::reach::{Aim, HeldOff, Stance, Transit, aim_bones, aim_hand, aim_of, bared, carry_hand, held_off, held_stance};

/// `CUFF`, `WEAR`: a bust's sleeve slides to the gesture turned to's cuff, and turns into its
/// sleeve, in about this long. `HANDOVER`: a standing figure's modelled arm comes in over its
/// drawn one, and goes, in this long. `SWITCH`: one gesture's picture gives way to another's.
/// `STAYED`: how long an arm has hung before the portrait's arm is all there again.
const CUFF: f64 = 0.1;
const WEAR: f64 = 0.35;
const HANDOVER: f64 = 0.12;
const SWITCH: f64 = 0.14;
const STAYED: f64 = 0.3;

/// What of her a side is bound from: her layers as they rest, their meshes, her atlas.
pub(crate) struct Figure<'a> {
    pub(crate) layers: &'a [crate::package::Layer],
    /// Each layer's vertices at rest, and its triangles (layer-local indices).
    pub(crate) rest: Vec<&'a [[f32; 2]]>,
    pub(crate) indices: Vec<Vec<u32>>,
    /// The atlas her arms are taken from: as it came, as the web reads its image (`bindSteps`'s `read` and `from`),
    /// none of what was patched into it at load.
    pub(crate) atlas: AtlasPixels<'a>,
    /// The atlas as drawn, patched and with rows laid below it, where `atlas` is the one as it came: what a cloth is
    /// cut from (`Arm3DClothGpu`'s texture). None: `atlas` is the one drawn.
    pub(crate) drawn: Option<AtlasPixels<'a>>,
    /// How high the atlas was read, before rows were laid below it.
    pub(crate) atlas_read_height: Option<usize>,
    /// How many of the drawn atlas's rows are on the GPU (`Playback::atlas_rows`); none: all of them.
    pub(crate) gpu_rows: Option<usize>,
    pub(crate) canvas: [f64; 2],
    /// Layers drawn as ordinary pictures (`renderKind` `ordinary`: not her neck, an eye white or an iris).
    pub(crate) ordinary: Vec<bool>,
    /// What each of her arms wears that is a layer of its own (`[L, R]`).
    pub(crate) carried: [Vec<crate::carried::CarriedPiece>; 2],
    /// Layers that swing on their own (`piecePhysics`, `earwearPhysics`): a split garment's piece, what hangs from where
    /// it is held. The picture's foot is not followed by them (`arm3DFootOf`).
    pub(crate) swinging: Vec<bool>,
}

impl<'a> Figure<'a> {
    /// Her figure as her arms are bound from it: `playback`'s layers at rest (`rest`, `indices`), taken from her atlas
    /// as it came where it was kept (`Playback::atlas_as_read`), as the web reads its image (`bindSteps`'s `read` and
    /// `from`), her cloths cut from `atlas` as drawn; `swinging`, by layer, those that swing on their own.
    pub(crate) fn of(playback: &'a crate::package::Playback, atlas: &'a crate::package::Atlas, rest: Vec<&'a [[f32; 2]]>, indices: Vec<Vec<u32>>, swinging: Vec<bool>) -> Figure<'a> {
        let drawn = AtlasPixels { pixels: &atlas.levels[0], width: atlas.width as usize, height: atlas.height as usize };
        let as_read = playback.atlas_as_read.as_ref().filter(|a| a.width == drawn.width && a.height <= drawn.height);
        let layers = &playback.layers;
        Figure {
            layers,
            rest,
            indices,
            atlas: as_read.map_or(drawn, |a| AtlasPixels { pixels: &a.pixels, width: a.width, height: a.height }),
            drawn: as_read.map(|_| drawn),
            atlas_read_height: playback.atlas_read_height,
            gpu_rows: playback.atlas_rows.map(|(_, rows)| rows),
            canvas: [playback.pixel_canvas.width as f64, playback.pixel_canvas.height as f64],
            ordinary: layers.iter().map(crate::package::Layer::ordinary).collect(),
            carried: crate::carried::carried_pieces(layers),
            swinging,
        }
        .without_carried()
    }

    /// `withoutCarried`: drawn over the arm wherever it is, what her arms wear is not baked into its pictures too, nor
    /// followed: it lies nowhere, as no picture.
    fn without_carried(mut self) -> Figure<'a> {
        for piece in self.carried.iter().flatten() {
            self.ordinary[piece.layer] = false;
            self.rest[piece.layer] = &[];
        }
        self
    }

    /// Whether her arms wear layer `i`.
    fn wears(&self, i: usize) -> bool {
        self.carried.iter().flatten().any(|piece| piece.layer == i)
    }

    /// The atlas as drawn.
    fn drawn(&self) -> &AtlasPixels<'_> {
        self.drawn.as_ref().unwrap_or(&self.atlas)
    }

    /// `Arm3DSourceLayer`: layer `i` as it lies at rest and where its pixels are in the atlas.
    pub(crate) fn source(&self, i: usize) -> Layer {
        let l = &self.layers[i];
        // In doubles, as the package gives them, as the web reads them.
        let [x, y, w, h] = l.rect();
        let d = self.drawn();
        let kept = l.atlas_pixels(d.width, d.height, self.atlas_read_height);
        if self.drawn.is_none() {
            return Layer { x, y, w, h, atlas: kept, atlas_rows: l.atlas_rows(d.height, self.atlas_read_height) };
        }
        // From the atlas as it came, where the package has it (in doubles, as the web reads its image), whether or not
        // it has been moved since: a piece cut out at load where it was drawn in its host (`splitHangingParts`' `atlas`),
        // not the rows it was laid on below; an open mouth painted at load in its own drawing, not its block. A half of a
        // pair where it is kept (in the rows of the atlas as it came).
        let e = l.exact_atlas;
        let (aw, ah) = (self.atlas.width as f64, self.atlas.height as f64);
        let atlas = if l.halved.is_none() && e[2] > 0.0 && e[3] > 0.0 { [e[0] * aw, e[1] * ah, e[2] * aw, e[3] * ah] } else { kept };
        Layer { x, y, w, h, atlas, atlas_rows: self.atlas.height }
    }

    /// Layer `i` as a cloth is cut from it: from the atlas as drawn.
    pub(crate) fn host(&self, i: usize) -> super::cloth_layer::Host<'_> {
        let (l, d) = (&self.layers[i], self.drawn());
        let [x, y, w, h] = l.rect();
        super::cloth_layer::Host {
            rect: [x, y, w, h],
            atlas_rect: l.uv_rect(d.height, self.atlas_read_height, self.gpu_rows.unwrap_or(d.height)),
            atlas_pixels: l.atlas_pixels(d.width, d.height, self.atlas_read_height),
            atlas: d.pixels,
            aw: d.width,
            ah: d.height,
            rest: self.rest[i],
            indices: &self.indices[i],
        }
    }

    /// Where layer `gesture` lies on layer `own`, in shares of it (`wholeHand`'s `fullMap`).
    pub(crate) fn on_own(&self, gesture: usize, own: usize) -> [f64; 4] {
        let (g, o) = (self.source(gesture), self.source(own));
        [(g.x - o.x) / o.w, (g.y - o.y) / o.h, g.w / o.w, g.h / o.h]
    }

    /// `readLayerPixels`: the layer's own pixels from the atlas, straight.
    pub(crate) fn pixels(&self, i: usize) -> Option<(Vec<u8>, usize, usize)> {
        let a = self.source(i).atlas;
        let (aw, ah) = (self.atlas.width, self.atlas.height);
        let x0 = a[0].round() as usize;
        let y0 = a[1].round() as usize;
        let w = (a[2].round() as usize).min(aw.saturating_sub(x0));
        let h = (a[3].round() as usize).min(ah.saturating_sub(y0));
        if w == 0 || h == 0 {
            return None;
        }
        let mut out = vec![0u8; w * h * 4];
        for y in 0..h {
            for x in 0..w {
                let i = ((y0 + y) * aw + x0 + x) * 4;
                let p = &self.atlas.pixels[i..i + 4];
                let a = p[3] as u32;
                let o = (y * w + x) * 4;
                for c in 0..3 {
                    out[o + c] = (p[c] as u32 * 255 + a / 2).checked_div(a).map_or(0, |v| v.min(255) as u8);
                }
                out[o + 3] = p[3];
            }
        }
        Some((out, w, h))
    }

    pub(crate) fn compose(&self, layers: &[usize], rect: Rect, size: Option<(f64, f64)>, blur: f64) -> prepare::Picture {
        let sources: Vec<Layer> = layers.iter().map(|&i| self.source(i)).collect();
        compose(&self.atlas, &sources, rect, size, blur)
    }
}

/// A vertex of a layer, followed: where it is now against where it rests (`Followed`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Followed {
    pub(crate) layer: usize,
    pub(crate) vertex: usize,
}

/// `Arm3DBound`: one gesture's arm, bound: its model, its pictures and where they lie.
#[derive(Debug, Clone)]
pub struct Bound {
    pub(crate) shape: Shape,
    pub(crate) px: f64,
    pub sleeve: Tex,
    pub(crate) lifted: Option<Tex>,
    pub(crate) hand: Tex,
    pub(crate) drawn: Tex,
    pub(crate) full: Option<Tex>,
    pub(crate) full_map: [f64; 4],
    pub(crate) drawn_pic: [f64; 4],
    pub(crate) arm_mask: Tex,
    pub(crate) cap: Option<Tex>,
    pub(crate) mask_rect: [f64; 4],
    pub(crate) hand_pic: Vec<f32>,
    pub(crate) hand_wt: Vec<f32>,
    pub(crate) wrist_pic: Vec<f32>,
    pub(crate) wrist_wt: Vec<f32>,
    pub(crate) wrist_hang_pic: Vec<f32>,
    pub(crate) wrist_hang_wt: Vec<f32>,
    pub(crate) hand_hang: Option<(Vec<f32>, Vec<f32>)>,
    pub(crate) hang_pic: Vec<f32>,
    pub(crate) palm: Option<Vec<[f64; 2]>>,
    pub(crate) wrist_tone: [f64; 3],
    pub(crate) ink: Option<f64>,
    pub(crate) elbow: Option<Tex>,
    pub(crate) drawn_hand: Vec<V3>,
    /// Its elbow and wrist at the drawn pose.
    pub(crate) drawn_fore: [V3; 2],
    /// Its own cuff: `shape`'s is where the sleeve ends now, on its way from another gesture's.
    pub(crate) drawn_cuff: f64,
    pub(crate) held: Option<Tex>,
    pub(crate) held_beside: Option<Tex>,
    pub(crate) held_fore: Option<Tex>,
    pub(crate) held_fore_front: Option<Tex>,
    pub(crate) ground_clip: Option<(Tex, [f64; 4])>,
    pub(crate) rest_arm: (Tex, [f64; 4], Vec<f64>),
    /// The gesture it is of.
    pub(crate) gesture: String,
    /// Which way round its elbow was last drawn turned (`elbowTwist`), the next frame's drawing to keep to it: the
    /// renderer's to write.
    pub(crate) elbow_twist: Arc<Mutex<Option<f64>>>,
}

/// The drawing laid on as held (`held`): the gesture layer's mesh where it is drawn this frame,
/// its texture places, how near the arm is held to the drawing, and the map back to it.
#[derive(Debug, Clone)]
pub struct Held {
    pub(crate) pos: Vec<f32>,
    pub(crate) uv: Vec<f32>,
    pub(crate) idx: Vec<u32>,
    pub(crate) near: f64,
    pub(crate) exact: f64,
    pub(crate) to_drawn: Option<[f64; 6]>,
}

/// `Arm3DFrame`: what the renderer draws of one arm this frame.
#[derive(Debug, Clone)]
pub struct Frame {
    pub pose: Pose,
    pub(crate) presence: f64,
    pub(crate) hand_rest: f64,
    pub(crate) hanging: f64,
    pub(crate) rest_near: f64,
    pub(crate) unlined: f64,
    pub(crate) view: [f64; 2],
    pub(crate) foot: Vec<[f64; 2]>,
    pub(crate) sides: [f64; 2],
    pub(crate) held: Option<Held>,
    pub(crate) rest: Option<(Vec<f64>, f64)>,
    /// A bust's sleeve on its way between gestures: other gestures' drawings and how much of each.
    pub(crate) also: Option<[(Arc<Bound>, f64); 2]>,
    /// `switching`: on its way from one gesture to another, how much of the way is left; 0 else.
    pub(crate) switching: f64,
}

/// Whether the arm takes the picture of the gesture it is going to (`drawn`, its hand as drawn) before it is there:
/// once the last one's is all gone from it (`near`, and `off`, how far its hand still is that one's), and not while it
/// still shows the face the last one did and this one does not (the new drawing laid on it would be the wrong way
/// round, its palm a slab past the fingers).
pub(crate) fn takes_picture(near: f64, off: impl FnOnce() -> f64, drawn: &[V3], hand: &[V3]) -> bool {
    near <= 0.004 && off() <= 0.004 && same_face(drawn, hand)
}

/// `switching`: on its way from one gesture to another, how much of the way is left; 0 at rest in one, and while
/// aiming (an aimed hand is its drawing grown or shrunk with the reach, its own picture all the way).
pub(crate) fn switching(transit: &Transit, aiming: bool) -> f64 {
    if transit.idle() || aiming { 0.0 } else { transit.left() }
}

/// One gesture of the side (`Gesture`).
#[derive(Debug, Clone)]
struct Gesture {
    layer: usize,
    /// Its layer's box on the canvas.
    src: [f64; 4],
    gesture: String,
    bound: Arc<Bound>,
    motion: Motion,
    touch: Option<Followed>,
    order: usize,
    near: f64,
    exact: f64,
    cuff: f64,
    /// Where its hand is held off where it is drawn (`armVariant.held`); none held as drawn.
    held: Option<HeldOff>,
    own: Wear,
}

/// `out`: which way is out from her body for this arm: 1 the picture's right, −1 its left.
fn out_of(d: &Shape, width: f64) -> f64 {
    if d.rest.s[0] < width / 2.0 { -1.0 } else { 1.0 }
}

/// `Arm3DSide`.
#[derive(Debug, Clone)]
pub struct Side {
    gestures: Vec<Gesture>,
    shown: Option<usize>,
    one_look: bool,
    bust_look: bool,
    wear: Vec<f64>,
    cuff: Option<f64>,
    hang_cuff: f64,
    rests: Option<usize>,
    hangs: Option<usize>,
    worn: Option<usize>,
    led: Option<usize>,
    wanted: Option<String>,
    shoulder: Option<Followed>,
    foot: Vec<Followed>,
    sides: [Vec<Followed>; 2],
    /// What the portrait draws in front of the upper arm, drawn again there.
    pub(crate) front: Vec<usize>,
    /// Her drawn arm on this side, and pieces cut out of it.
    pub(crate) bases: Vec<usize>,
    pub(crate) pieces: Vec<usize>,
    /// The pieces it wears, layers of their own, each with the bone it goes with (`carry::carried`).
    piece_bones: Vec<(usize, super::carry::Bone)>,
    /// This frame's transform (`layerTransform`) of each while the arm is shown; none while it is not.
    pub(crate) carrying: Vec<(usize, [f32; 9])>,
    pose: Option<Pose>,
    rest_near: f64,
    rest_whole: f64,
    rest_stayed: f64,
    unlined: f64,
    /// How far a bust's gesture layers are faded out from under an arm put off its drawing (`bared`), as of the last frame.
    bared: f64,
    /// How far its hand has gone with the face it is drawn on (`on_face`), and how far it had where its transit set out from.
    faced: [f64; 2],
    faced_from: [f64; 2],
    /// The arm's bones as the portrait hung it, as it would hang now on the canvas, and how far it hangs (`hang_sleeves`): a
    /// bust's, as of the last frame it was posed.
    hung: Option<(super::hung::Bones, super::hung::Bones, f64)>,
    time: Option<f64>,
    dt: f64,
    presence: f64,
    /// The side raises a gesture this arm has no model of: it hangs, then leaves her to her drawn arm (`aside`).
    aside: bool,
    last_time: Option<f64>,
    aim: Option<Aim>,
    aiming: bool,
    aim_turn: f64,
    aim_last: Option<Aim>,
    transit: Transit,
    turned: bool,
    leaving: Option<(usize, f64)>,
    stance: Option<Stance>,
    canvas: [f64; 2],
    /// Each gesture layer's own picture: the body its arm leaves bare.
    pub(crate) owns: Vec<(usize, Tex)>,
    /// The drawn arm's layer the gesture layers are drawn after.
    pub(crate) host: Option<usize>,
    /// The cloths her layers in front of the arm draw over it, cut out to move with it (a
    /// standing figure of one look's).
    pub(crate) cloths: Vec<super::cloth_layer::ClothLayer>,
}

/// Her layers where she is drawn this frame: every vertex (`positions`, by `ranges`), each
/// layer's vertices at rest and its triangles, and her body's lean and lift as her shader puts
/// them on (`arm3DOnBody`).
pub(crate) struct Placed<'a> {
    pub(crate) positions: &'a [[f32; 2]],
    pub(crate) ranges: &'a [Option<std::ops::Range<usize>>],
    pub(crate) rest: &'a [&'a [[f32; 2]]],
    pub(crate) indices: &'a [Vec<u32>],
    pub(crate) on_body: &'a dyn Fn(V3) -> V3,
}

/// Whether a layer in front of a standing figure's arm is cut into a cloth to go with it: her top, not its lining, nor a
/// piece cut out of a layer, which draws a picture of its own (`Arm3DArm`'s `ownTexture`).
pub(crate) fn cloth_host(l: &crate::package::Layer) -> bool {
    l.role == "topwear" && !crate::shoulder::lining(&l.name) && l.cut.is_none()
}

/// `trialPixel`: the trial drew the figure 540 wide.
fn trial_pixel(canvas: [f64; 2]) -> f64 {
    canvas[0] / 540.0
}

fn smooth01(x: f64) -> f64 {
    smoothstep(0.0, 1.0, x)
}

impl Side {
    /// `bind`: the side `code` (`L`, `R`) of her figure, if its gesture arms carry a model and
    /// at least one binds; none raises them flat.
    pub(crate) fn bind(figure: &Figure, code: &str) -> Option<Side> {
        let layers = figure.layers;
        let on = |l: &crate::package::Layer| l.side.as_deref() == Some(code);
        let bases: Vec<usize> = (0..layers.len()).filter(|&i| layers[i].role == "handwear" && on(&layers[i])).collect();
        let models: Vec<(usize, ArmModel)> = (0..layers.len())
            .filter(|&i| layers[i].role == "arm-variant" && on(&layers[i]))
            .filter_map(|i| Some((i, ArmModel::read(layers[i].arm_variant.as_ref()?.model.as_ref()?)?)))
            .collect();
        if models.is_empty() || bases.is_empty() {
            return None;
        }
        let names: std::collections::HashSet<&str> = bases.iter().map(|&b| layers[b].name.as_str()).collect();
        // A standing figure's arm pieces (a charm cut from the sleeve) go with its drawn arm.
        let figure_arm = models.iter().any(|(_, m)| m.rest_fore.is_some());
        let pieces: Vec<usize> = if figure_arm { (0..layers.len()).filter(|&i| layers[i].cut.as_ref().is_some_and(|c| names.contains(c.from.as_str()))).collect() } else { Vec::new() };
        let mut side = Side::empty(figure.canvas, bases, pieces);
        side.bind_gestures(figure, &models);
        side.carry(&figure.carried[usize::from(code == "R")]);
        (!side.gestures.is_empty()).then_some(side)
    }

    fn empty(canvas: [f64; 2], bases: Vec<usize>, pieces: Vec<usize>) -> Side {
        Side {
            gestures: Vec::new(),
            shown: None,
            one_look: false,
            bust_look: false,
            wear: Vec::new(),
            cuff: None,
            hang_cuff: 1.0,
            rests: None,
            hangs: None,
            worn: None,
            led: None,
            wanted: None,
            shoulder: None,
            foot: Vec::new(),
            sides: [Vec::new(), Vec::new()],
            front: Vec::new(),
            bases,
            pieces,
            piece_bones: Vec::new(),
            carrying: Vec::new(),
            pose: None,
            rest_near: 1.0,
            rest_whole: 1.0,
            rest_stayed: 1.0,
            unlined: 1.0,
            bared: 0.0,
            faced: [0.0; 2],
            faced_from: [0.0; 2],
            hung: None,
            time: None,
            dt: 0.0,
            presence: 1.0,
            aside: false,
            last_time: None,
            aim: None,
            aiming: false,
            aim_turn: 0.0,
            aim_last: None,
            transit: Transit::default(),
            turned: false,
            leaving: None,
            stance: None,
            canvas,
            owns: Vec::new(),
            host: None,
            cloths: Vec::new(),
        }
    }

    fn bind_gestures(&mut self, figure: &Figure, models: &[(usize, ArmModel)]) {
        let layers = figure.layers;
        let canvas = self.canvas;
        let bust_pixel = trial_pixel(canvas);
        let still: Vec<usize> = (0..layers.len()).filter(|&i| layers[i].role != "arm-variant" && layers[i].fade.as_deref().is_none_or(str::is_empty) && !figure.wears(i)).collect();
        // (A bust's gestures as wide in the forearm as the one sleeve they all wear.)
        let fitted: Vec<ArmModel> = if models.iter().all(|(_, m)| m.rest_fore.is_none()) { look::one_sleeve(&models.iter().map(|(_, m)| m.clone()).collect::<Vec<_>>()) } else { models.iter().map(|(_, m)| m.clone()).collect() };
        let base_at = self.bases.iter().copied().max().unwrap_or(0);
        let bases = self.bases.clone();
        let pieces = self.pieces.clone();
        self.front = (0..layers.len())
            .filter(|&i| {
                let r = layers[i].role.as_str();
                r != "arm-variant" && r != "arm-variant-hand" && r != "handwear" && !pieces.contains(&i) && r != "back-hair" && figure.ordinary[i] && (i > base_at || r.contains("hair"))
            })
            .collect();
        let one = look::one_look(&models.iter().zip(&fitted).map(|((i, _), m)| (layers[*i].arm_variant.as_ref().unwrap().gesture.as_str(), m)).collect::<Vec<_>>());
        let standing = one.as_ref().is_some_and(|(_, _, bust)| !bust);
        let lead = one.as_ref().map(|(lead, _, _)| *lead);
        let lead_model = lead.map(|l| &fitted[l]);
        let lead_shape = lead.map(|l| {
            let at = figure.source(models[l].0);
            Shape::of(&fitted[l], at.x, at.y)
        });
        let one_palm = match (&lead_shape, lead_model) {
            (Some(shape), Some(model)) => palm_as_modelled(&Motion::new(shape, false, 0.0, false, None, 0.0).key_pose(1, shape.rest.s).hand, model.palm_outline.as_deref()),
            _ => None,
        };
        self.one_look = standing;
        self.hang_cuff = one.as_ref().map_or(1.0, |(_, l, _)| l.cuff);
        self.bust_look = one.as_ref().is_some_and(|(_, _, bust)| *bust);
        self.transit.hand_in_time = standing;
        struct Waiting {
            lead: bool,
            shape: Shape,
            px: f64,
            tone: [f64; 3],
            passes: Vec<Vec<Pass>>,
            made: Made,
        }
        let mut waiting: Vec<Waiting> = Vec::new();
        for (k, (layer, _)) in models.iter().enumerate() {
            let layer = *layer;
            let model = fitted[k].clone();
            let Some((pixels, pw, ph)) = figure.pixels(layer) else { continue };
            let l = &layers[layer];
            let gesture = l.arm_variant.as_ref().unwrap().gesture.clone();
            let at = figure.source(layer);
            let own_shape = Shape::of(&model, at.x, at.y);
            let mut shape = match (&one, standing) {
                (Some((_, look, _)), true) => look::in_look(&own_shape, look),
                _ => own_shape.clone(),
            };
            let laid = own_shape.rest_fore.is_some();
            let px = if standing { lead_model.and_then(|m| m.trial_pixel) } else { None }.or(model.trial_pixel).unwrap_or(bust_pixel);
            let away = if own_shape.rest.s[0] < canvas[0] / 2.0 { -1.0 } else { 1.0 };
            let out = if own_shape.rest_fore.is_none() { 0.0 } else { away };
            let hang = match (&one, &lead_shape) {
                (Some((lead, _, true)), Some(lead_shape)) if *lead != k => Some(Hang::of(lead_shape)),
                _ => None,
            };
            let motion = Motion::new(&own_shape, gesture == "wave", out, one.is_some(), hang, away);
            let hanging = motion.key_pose(0, shape.rest.s);
            let raised = motion.key_pose(1, shape.rest.s);
            let hang_wrist = wrist_mesh(&shape, &hanging, 1.0);
            let palm = if standing { one_palm.clone() } else { palm_as_modelled(&raised.hand, model.palm_outline.as_deref()) };
            let hang_hand = shape.rest_hand.as_ref().map(|_| hand_mesh(&shape, &hanging, palm.as_deref(), None));
            let (mut x0, mut y0, mut x1, mut y1) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
            // (With room for a short sleeve's shoulder piece, should it prove to wear one.)
            let roomy = if shape.rest_fore.is_some() && shape.short_sleeve.is_some() { Shape { worn: true, ..shape.clone() } } else { shape.clone() };
            let hang_sleeve = sleeve_mesh(&roomy, &hanging, 1.0, px, None);
            for pos in [&hang_sleeve.pos, &hang_wrist.pos].into_iter().chain(hang_hand.as_ref().map(|m| &m.pos)) {
                for p in pos.chunks(3) {
                    (x0, x1, y0, y1) = (x0.min(p[0]), x1.max(p[0]), y0.min(p[1]), y1.max(p[1]));
                }
            }
            let pad = 8.0 * px;
            let rx = (x0 - pad).floor().max(0.0);
            let ry = (y0 - pad).floor().max(0.0);
            let rect = Rect { x: rx, y: ry, w: ((x1 + pad).ceil().min(canvas[0]) - rx).max(1.0), h: ((y1 + pad).ceil().min(canvas[1]) - ry).max(1.0) };
            let whole = figure.compose(&still, rect, None, 0.0);
            let arm_layers: Vec<usize> = bases.iter().chain(&pieces).copied().collect();
            let mut arm_only = figure.compose(&arm_layers, rect, None, 0.0);
            let (aw, ah) = (arm_only.width, arm_only.height);
            // The portrait's arm as it hangs, below the elbow only, come in across it.
            let mut rest_pixels = arm_only.pixels.clone();
            let elbow_y = hanging.e[1] - rect.y;
            let across = 0.2 * shape.upper;
            for ry in 0..ah {
                let k = smoothstep(elbow_y - across, elbow_y, (ry as f64 + 0.5) * rect.h / ah as f64);
                for rx in 0..aw {
                    let i = (ry * aw + rx) * 4 + 3;
                    rest_pixels[i] = prepare::clamp_u8(rest_pixels[i] as f64 * k);
                }
            }
            let rest_arm = Tex::new(rest_pixels, aw, ah, true);
            let mut cap_pixels = shape.rest_fore.map(|_| figure.compose(&bases, rect, None, 0.0).pixels);
            let cap_drawn = cap_pixels.clone();
            for i in (0..whole.pixels.len()).step_by(4) {
                let drawn = arm_only.pixels[i + 3] >= 128;
                if let Some(cap) = &mut cap_pixels {
                    let off = (0..3).map(|c| (whole.pixels[i + c] as i32 - cap[i + c] as i32).abs()).sum::<i32>();
                    cap[i + 3] = if cap[i + 3] >= 128 && off < 48 { 255 } else { 0 };
                    if cap[i + 3] == 0 {
                        cap[i..i + 3].copy_from_slice(&whole.pixels[i..i + 3]);
                    }
                }
                if !standing || !drawn {
                    arm_only.pixels[i..i + 3].copy_from_slice(&whole.pixels[i..i + 3]);
                }
                arm_only.pixels[i + 3] = if drawn { 255 } else { 0 };
            }
            if let Some(cap) = &mut cap_pixels {
                let k = aw as f64 / rect.w;
                let bare = standing && shoulder_is_bare(cap, aw, ah, (hanging.s[0] - rect.x) * k, (hanging.s[1] - rect.y) * k, cap_reach(&shape) * k);
                if !bare {
                    cap.fill(0);
                }
                // Something worn there over a short sleeve: the arm layer's own drawing of it all.
                if let (false, true, Some(drawn), Some(_)) = (bare, standing, &cap_drawn, shape.short_sleeve) {
                    shape.worn = true;
                    let hung_l = { let l = (hanging.e[0] - hanging.s[0]).hypot(hanging.e[1] - hanging.s[1]); if l == 0.0 { 1.0 } else { l } };
                    let (hx, hy) = ((hanging.e[0] - hanging.s[0]) / hung_l, (hanging.e[1] - hanging.s[1]) / hung_l);
                    for i in (0..drawn.len()).step_by(4) {
                        let at = i / 4;
                        let down = (((at % aw) as f64 + 0.5) / k + rect.x - hanging.s[0]) * hx + (((at / aw) as f64 + 0.5) / k + rect.y - hanging.s[1]) * hy;
                        let off = (0..3).map(|c| (whole.pixels[i + c] as i32 - drawn[i + c] as i32).abs()).sum::<i32>();
                        let on = drawn[i + 3] >= 128 && (off < 48 || down > 0.2 * shape.upper);
                        if on {
                            cap[i..i + 3].copy_from_slice(&drawn[i..i + 3]);
                            cap[i + 3] = 255;
                        } else {
                            cap[i..i + 3].copy_from_slice(&whole.pixels[i..i + 3]);
                            cap[i + 3] = 0;
                        }
                    }
                    keep_whole(cap, aw, ah, 0.02);
                }
            }
            let src = figure.source(layer);
            let layer_rect = Rect { x: src.x, y: src.y, w: src.w, h: src.h };
            let at_layer = |from: &[usize], blur: f64| figure.compose(from, layer_rect, Some((pw as f64, ph as f64)), blur).pixels;
            let portrait_here = at_layer(&still, 0.0);
            let scale = pw as f64 / src.w;
            let parts = split(&pixels, pw, ph, &model, scale, &PortraitOn { whole: &portrait_here, arm: &at_layer(&bases, 0.0), near: &at_layer(&bases, 4.0 * px * pw as f64 / src.w) }, standing);
            let to_layer = move |x: f64, y: f64| [(x - src.x) / src.w * pw as f64, (y - src.y) / src.h * ph as f64];
            let share = |r: Rect| [r.x / canvas[0], r.y / canvas[1], r.w / canvas[0], r.h / canvas[1]];
            let layer_share = share(layer_rect);
            let arm_mask = Tex::new(arm_only.pixels.clone(), aw, ah, true);
            let cap = cap_pixels.map(|c| Tex::new(c, aw, ah, true));
            // A bust's lifted upper sleeve is the gesture's drawing only where that shows it.
            let (over_from, over_to, over_r) = forearm_over(&shape.radius, shape.fore_shift.as_deref(), &raised);
            let over = Some((over_from, over_to, over_r));
            let rect_share = share(rect);
            let from = Pictures::new((whole.pixels.clone(), arm_only.pixels.clone(), [aw, ah]), (parts.arm.clone(), [pw, ph]));
            let rest_end = shape.rest_end;
            let passes = |up_to: f64, apart: bool| -> Vec<Pass> {
                let mut list = vec![
                    Pass { src: if standing { from.arm.clone() } else { from.whole.clone() }, rect: rect_share, pose: hanging.clone(), rest: 1.0, min_face: -0.05, mask_from: if standing { 0.0 } else { 2.0 }, vmax: rest_end.min(up_to), over: None, inset: 0.0, shift: None },
                    Pass { src: from.arm.clone(), rect: rect_share, pose: hanging.clone(), rest: 1.0, min_face: -0.05, mask_from: 0.0, vmax: up_to, over: None, inset: 0.0, shift: None },
                    Pass { src: from.key.clone(), rect: layer_share, pose: raised.clone(), rest: 0.0, min_face: 0.15, mask_from: 0.0, vmax: 2.0, over: if apart { over } else { None }, inset: 0.0, shift: None },
                ];
                if apart {
                    list.push(Pass { src: from.whole.clone(), rect: rect_share, pose: hanging.clone(), rest: 1.0, min_face: -0.05, mask_from: 2.0, vmax: rest_end, over: None, inset: 0.0, shift: None });
                    list.push(Pass { src: from.key.clone(), rect: layer_share, pose: raised.clone(), rest: 0.0, min_face: 0.15, mask_from: 0.0, vmax: 2.0, over: None, inset: 0.0, shift: None });
                }
                list
            };
            // A wave's forearm swings off the drawing; the others' is held where drawn.
            let alone = laid.then(|| upper_arm_alone(&pixels, &portrait_here, &at_layer(&self.front, 0.0), pw, ph, &model, scale, &parts.portrait_arm, gesture != "wave"));
            let piece = |of: Option<&Vec<u8>>| of.map(|p| Tex::new(p.clone(), pw, ph, true));
            let held = piece(alone.as_ref().map(|a| &a.over));
            let held_beside = piece(alone.as_ref().map(|a| &a.beside));
            let held_fore = piece(alone.as_ref().and_then(|a| a.fore.as_ref()));
            let held_fore_front = piece(alone.as_ref().and_then(|a| a.fore_front.as_ref()));
            let r = &model.radius;
            let half = r.len() >> 1;
            // What is under a bust's held arm: the figure without its drawn arm, and over that the picture of the body.
            let beneath: Vec<usize> = if laid { still.clone() } else { still.iter().copied().filter(|i| !bases.contains(i) && !pieces.contains(i)).collect() };
            let ground = model.ground.as_ref().and_then(|g| {
                let moved: Vec<Vec<[f64; 2]>> = g.iter().map(|ring| ring.iter().map(|[x, y]| [x + src.x, y + src.y]).collect()).collect();
                ground_clip(
                    &moved,
                    [shape.raised.s[0], shape.raised.s[1]],
                    [shape.raised.e[0], shape.raised.e[1]],
                    [shape.raised.w[0], shape.raised.w[1]],
                    1.25 * r[..=half].iter().copied().fold(f64::NEG_INFINITY, f64::max),
                    1.1 * r[half..].iter().sum::<f64>() / (r.len() - half) as f64,
                    &|rr| {
                        let mut on = figure.compose(&beneath, rr, None, 3.0).pixels;
                        if !laid {
                            body_over(&mut on, rr, &parts.body, [pw, ph], layer_rect);
                        }
                        on
                    },
                    !laid,
                    Some(&model),
                )
            });
            let ground = if laid {
                ground
            } else {
                let forearm = (gesture != "wave").then_some([[shape.raised.e[0], shape.raised.e[1]], [shape.raised.w[0], shape.raised.w[1]]]);
                held_clip(ground.as_ref(), &HeldOn { gesture: &pixels, body: &parts.body, under: &at_layer(&beneath, 0.0), portrait: &portrait_here }, [pw, ph], layer_rect, forearm)
            };
            let ground_clip = ground.map(|(pixels, rr)| (Tex::new(pixels, rr.w as usize, rr.h as usize, false), [rr.x, rr.y, rr.w, rr.h]));
            let hang_mesh = sleeve_mesh(&shape, &hanging, 1.0, px, None);
            let hang_pic: Vec<f32> = hang_mesh.pos.chunks(3).flat_map(|p| [(p[0] / canvas[0]) as f32, (p[1] / canvas[1]) as f32]).collect();
            let (dx, dy) = (raised.hand[0][0] - shape.hand[0][0], raised.hand[0][1] - shape.hand[0][1]);
            let on_layer = |x: f64, y: f64| {
                let [lx, ly] = to_layer(x - dx, y - dy);
                [lx / pw as f64, ly / ph as f64]
            };
            let (hand_pic, hand_wt) = project(&hand_mesh(&shape, &raised, palm.as_deref(), None), &on_layer);
            let (wrist_pic, wrist_wt) = project(&wrist_mesh(&shape, &raised, 0.0), &on_layer);
            let on_mask = |x: f64, y: f64| [(x - rect.x) / rect.w, (y - rect.y) / rect.h];
            let (wrist_hang_pic, wrist_hang_wt) = project(&hang_wrist, &on_mask);
            let hand_hang = hang_hand.as_ref().map(|m| project(m, &on_mask));
            let tone = wrist_tone(&parts.hand, pw, ph, &shape, &to_layer);
            let ink_of = if laid { prepare::INK } else { ink(&parts.arm, pw, ph) };
            let full = self.whole_hand(figure, layer, &model);
            // (After the wrist's tone, which the cut-out as drawn says.)
            let mut own_hand = parts.hand.clone();
            if let Some(full) = &full {
                let at = |i: usize| [model.hand[i][0] * pw as f64 / src.w, model.hand[i][1] * ph as f64 / src.h];
                prepare::mend_hand(&mut own_hand, [pw, ph], full, &model, at(0), at(9));
            }
            let full_map = full.as_ref().map_or([0.0, 0.0, 1.0, 1.0], |f| f.map);
            let full = full.map(|f| Tex::new(f.pixels, f.w, f.h, true));
            let rest_points = super::look::arm_points(&hanging);
            let order = layer;
            let touch = touch_of(figure, &shape);
            let drawn = motion.key_pose(1, [0.0; 3]);
            let held_at = held_off(l.arm_variant.as_ref().unwrap().held.as_ref(), (norm(drawn.e), norm(sub(drawn.w, drawn.e))), out_of(&shape, canvas[0]), shape.upper, shape.fore);
            let hand_tex = Tex::new(own_hand, pw, ph, true);
            let drawn_tex = Tex::new(pixels.clone(), pw, ph, true);
            let drawn_hand = raised.hand.clone();
            let drawn_fore = [raised.e, raised.w];
            let own_wear = Wear { radius: shape.radius.clone(), fore_shift: shape.fore_shift.clone(), rest_end: shape.rest_end, ink: ink_of };
            let cuff = shape.cuff;
            let shape_for_bound = shape.clone();
            let made = move |sleeve: Tex, lifted: Option<Tex>, wrist_tone: [f64; 3], elbow: Option<Tex>| -> (Bound, Gesture) {
                let bound = Bound {
                    shape: shape_for_bound,
                    px,
                    sleeve,
                    lifted,
                    hand: hand_tex,
                    drawn: drawn_tex,
                    full,
                    full_map,
                    drawn_pic: [dx + src.x, dy + src.y, 1.0 / src.w, 1.0 / src.h],
                    arm_mask,
                    cap,
                    mask_rect: rect_share,
                    hand_pic,
                    hand_wt,
                    wrist_pic,
                    wrist_wt,
                    wrist_hang_pic,
                    wrist_hang_wt,
                    hand_hang,
                    hang_pic,
                    palm,
                    wrist_tone,
                    ink: (!laid).then_some(ink_of),
                    elbow,
                    drawn_hand,
                    drawn_fore,
                    drawn_cuff: cuff,
                    held,
                    held_beside,
                    held_fore,
                    held_fore_front,
                    ground_clip,
                    rest_arm: (rest_arm, [rect.x, rect.y, rect.w, rect.h], rest_points),
                    gesture: gesture.clone(),
                    elbow_twist: Arc::default(),
                };
                let g = Gesture { layer, src: [src.x, src.y, src.w, src.h], gesture, bound: Arc::new(bound.clone()), motion, touch, order, near: 0.0, exact: 0.0, cuff, held: held_at, own: own_wear };
                (bound, g)
            };
            if standing {
                waiting.push(Waiting { lead: lead == Some(k), shape: shape.clone(), px, tone, passes: vec![passes(2.0, false), shape.rest_band.map_or_else(Vec::new, |b| passes(b[0], false))], made: Box::new(move |s, l, t| made(s, l, t, None)) });
            } else {
                // Lifted, the portrait's sleeve stops short of a band the gestures draw at the wrist.
                if !laid && shape.rest_band.is_none() {
                    shape.rest_band = Some(BUST_LIFTED);
                    shape.rest_over = look::plain_lifted(shape.rest_end);
                }
                let view = canvas;
                let baked = |list: &[Pass], elbow: bool| bake::bake(&shape, px, view, list, elbow);
                let sleeve = baked(&passes(2.0, false), false);
                let lifted = shape.rest_band.map(|b| baked(&passes(b[0], !laid), false));
                let elbow = if laid {
                    None
                } else {
                    let laid_on = |over, shift| Pass { src: from.key.clone(), rect: layer_share, pose: raised.clone(), rest: 0.0, min_face: -2.0, mask_from: 0.0, vmax: 2.0, over, inset: 6.0 * px, shift };
                    let mut list = vec![laid_on(over, None)];
                    // Turned past what it drew of the elbow, the forearm's cloth (from up it).
                    list.extend(bake::ELBOW_FROM.map(|along| {
                        let aside = sleeve_aside(&shape, raised.e, raised.w, 0.5 + 0.5 * (along / shape.cuff.max(1e-6)).min(1.0), 0.0);
                        laid_on(None, Some([(raised.w[0] - raised.e[0]) * along + aside[0], (raised.w[1] - raised.e[1]) * along + aside[1]]))
                    }));
                    let b = baked(&list, true);
                    (b.written as f64 >= 0.005 * (bake::ELBOW_SIZE * bake::ELBOW_SIZE) as f64).then(|| Tex::new(b.pixels, b.width, b.height, true))
                };
                // (A bust's rest band, set just now, is the bound's too.)
                let (mut bound, mut g) = made(Tex::sleeve(sleeve.pixels, sleeve.width, sleeve.height), lifted.map(|b| Tex::sleeve(b.pixels, b.width, b.height)), tone, elbow);
                bound.shape.rest_band = shape.rest_band;
                bound.shape.rest_over = shape.rest_over;
                g.bound = Arc::new(bound);
                self.gestures.push(g);
            }
            self.owns.push((layer, Tex::body(&parts.body, pw, ph)));
        }
        // A standing figure's gestures wear the one sleeve, baked from all their pictures.
        if let Some(led) = waiting.iter().position(|w| w.lead).or((!waiting.is_empty()).then_some(0)) {
            let view = canvas;
            let others: Vec<Pass> = waiting.iter().enumerate().filter(|(i, _)| *i != led).filter_map(|(_, w)| w.passes[0].get(2).cloned()).collect();
            let others_lifted: Vec<Pass> = waiting.iter().enumerate().filter(|(i, _)| *i != led).filter_map(|(_, w)| w.passes[1].get(2).cloned()).collect();
            let w = &waiting[led];
            let bake_with = |own: &[Pass], others: &[Pass]| {
                let list: Vec<Pass> = own.iter().chain(others).cloned().collect();
                bake::bake(&w.shape, w.px, view, &list, false)
            };
            let sleeve = bake_with(&w.passes[0], &others);
            let lifted = w.shape.rest_band.map(|_| bake_with(&w.passes[1], &others_lifted));
            let sleeve = Tex::sleeve(sleeve.pixels, sleeve.width, sleeve.height);
            let lifted = lifted.map(|b| Tex::sleeve(b.pixels, b.width, b.height));
            let tone = w.tone;
            for w in waiting {
                let (_, g) = (w.made)(sleeve.clone(), lifted.clone(), tone);
                self.gestures.push(g);
            }
            self.gestures.sort_by_key(|g| g.layer);
        }
        let Some(first) = self.gestures.first().map(|g| g.bound.shape.clone()) else { return };
        self.host = self.bases.iter().copied().max();
        // A standing figure of one look: what of her layers in front lies on the hanging arm as a
        // cloth is cut out of it, to go with the arm.
        if self.one_look {
            let half = first.radius.len() >> 1;
            let most = |r: &[f64]| r.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            let hanging = super::cloth_layer::ClothArm { s: first.rest.s, e: first.rest.e, w: first.rest.w, upper: most(&first.radius[..(half + 1).min(first.radius.len())]), fore: most(&first.radius[half..]), side: self.out(&first) };
            let pieces = self.pieces.clone();
            let mine = |i: usize| {
                let r = layers[i].role.as_str();
                r == "arm-variant" || r == "arm-variant-hand" || r == "handwear" || pieces.contains(&i)
            };
            for layer in self.front.clone() {
                let l = &layers[layer];
                if !cloth_host(l) || figure.rest[layer].is_empty() || self.owns.iter().any(|(o, _)| *o == layer) {
                    continue;
                }
                let over: Vec<usize> = (layer + 1..layers.len()).filter(|&i| figure.ordinary[i] && !mine(i)).collect();
                if let Some(cloth) = super::cloth_layer::ClothLayer::bind(layer, &figure.host(layer), over, hanging) {
                    self.cloths.push(cloth);
                }
            }
        }
        self.shoulder = nearest(figure, first.rest.s[0], first.rest.s[1], |i| {
            let r = layers[i].role.as_str();
            r != "arm-variant" && r != "arm-variant-hand" && r != "handwear" && !r.contains("hair")
        });
        // The picture's foot: the layers' lowest points as they rest, followed (`arm3DFootOf`).
        let shown: Vec<usize> = (0..layers.len()).filter(|&i| layers[i].role != "arm-variant-hand").collect();
        let foot_y = shown.iter().flat_map(|&i| figure.rest[i].iter()).map(|p| p[1] as f64).fold(f64::NEG_INFINITY, f64::max);
        self.foot = foot_of(&figure.rest, &shown, foot_y, |i| figure.swinging.get(i).copied().unwrap_or(false), |i| matches!(layers[i].role.as_str(), "handwear" | "arm-variant"));
        // Its side likewise where the picture's edge cuts the hanging arm; a standing figure is never cut so.
        self.sides = [Vec::new(), Vec::new()];
        if first.rest_fore.is_none() {
            let of = |v: fn([f64; 4]) -> f64, best: fn(f64, f64) -> f64| self.bases.iter().map(|&b| v(layers[b].rect())).reduce(best).unwrap_or(0.0);
            let (x, y) = (of(|[x, ..]| x, f64::min), of(|[_, y, ..]| y, f64::min));
            let rect = Rect { x, y, w: of(|[x, _, w, _]| x + w, f64::max) - x, h: of(|[_, y, _, h]| y + h, f64::max) - y };
            let out = self.out(&first);
            let rest: Vec<&[[f32; 2]]> = self.bases.iter().map(|&b| figure.rest[b]).collect();
            let always: Vec<&[[f32; 2]]> = (0..layers.len()).filter(|&i| layers[i].fade.as_deref().is_none_or(str::is_empty)).map(|i| figure.rest[i]).collect();
            let cut = cut_edge(&rest, &figure.compose(&self.bases, rect, None, 0.0), &always, out, canvas[1]);
            self.sides[usize::from(out >= 0.0)] = cut.into_iter().map(|(l, v)| Followed { layer: self.bases[l], vertex: v }).collect();
        }
        // One of one look hangs in a gesture's hand from the first frame.
        let hangs = if self.one_look { ["chest", "chin", "wave", "point"].iter().find_map(|name| self.gestures.iter().position(|g| g.gesture == *name)) } else { None };
        self.hangs = hangs;
        if let Some(h) = hangs {
            let hand = self.gestures[h].motion.hang_hand().to_vec();
            for g in &mut self.gestures {
                g.motion.hang_in(hand.clone());
            }
        }
        self.shown = hangs.or((!self.gestures.is_empty()).then_some(0));
        self.worn = self.shown;
        let lead_layer = lead.map(|l| models[l].0);
        self.led = if standing { lead_layer.and_then(|l| self.gestures.iter().position(|g| g.layer == l)) } else { None };
        self.rests = if self.bust_look { lead_layer.and_then(|l| self.gestures.iter().position(|g| g.layer == l)) } else { None };
    }

    /// `wholeHand`: the gesture's whole drawn hand (its own layer, never shown) and where it lies on
    /// the gesture's layer.
    fn whole_hand(&self, figure: &Figure, gesture: usize, model: &ArmModel) -> Option<prepare::WholeHand> {
        let g = &figure.layers[gesture];
        let name = format!("arm-variant-hand-{}", g.name.strip_prefix("arm-variant-").unwrap_or(&g.name));
        let own = figure.layers.iter().position(|l| l.role == "arm-variant-hand" && l.name == name)?;
        let (mut pixels, w, h) = figure.pixels(own)?;
        let (from, to) = (figure.source(gesture), figure.source(own));
        prepare::whole_hand(&mut pixels, w, h, model, w as f64 / to.w, [to.x - from.x, to.y - from.y]);
        Some(prepare::WholeHand { pixels, w, h, map: figure.on_own(gesture, own) })
    }

    /// Its gestures, by name.
    pub(crate) fn gestures(&self) -> Vec<&str> {
        self.gestures.iter().map(|g| g.gesture.as_str()).collect()
    }

    /// `request`: raise `gesture`, or put the arm down with none.
    pub(crate) fn request(&mut self, gesture: Option<&str>) {
        self.wanted = gesture.filter(|g| self.gestures.iter().any(|it| it.gesture == *g)).map(str::to_string);
    }

    /// `aimAt`: put the hand where `aim` says; none lets it follow the gestures asked for again.
    pub(crate) fn aim_at(&mut self, aim: Option<Aim>) {
        let sound = aim.as_ref().is_some_and(|a| [a.out, a.up, a.forward, a.swivel].iter().all(|n| n.is_finite()));
        self.aim = if sound && !self.gestures.is_empty() { aim } else { None };
    }

    /// `standAside`: go down and leave her to her drawn arm, whatever is asked of it, for as long as `aside`.
    pub(crate) fn stand_aside(&mut self, aside: bool) {
        self.aside = aside;
    }

    /// `gone`: stood aside, and wholly out.
    pub(crate) fn gone(&self) -> bool {
        self.aside && self.presence <= 0.0
    }

    /// `aimAsked`: whether it is asked to put its hand somewhere (`aim_at`).
    pub(crate) fn aim_asked(&self) -> bool {
        self.aim.is_some()
    }

    fn aim_leapt(&self, aim: &Aim) -> bool {
        let Some(last) = &self.aim_last else { return false };
        if last == aim {
            return false;
        }
        hypot3(aim.out - last.out, aim.up - last.up, aim.forward - last.forward) > 0.06 || (aim.swivel - last.swivel).abs() > 0.15
    }

    /// `aimOf`: the aim that holds the arm as `gesture` holds it (as drawn, or off it: `held`).
    pub(crate) fn aim_of(&self, gesture: &str) -> Option<Aim> {
        let g = self.gestures.iter().find(|g| g.gesture == gesture)?;
        Some(Aim { hand: Some(gesture.to_string()), ..self.drawn_aim(g) })
    }

    fn drawn_aim(&self, g: &Gesture) -> Aim {
        if let Some(held) = &g.held {
            return held.aim.clone();
        }
        let d = &g.bound.shape;
        let drawn = g.motion.key_pose(1, [0.0; 3]);
        aim_of(norm(drawn.e), norm(sub(drawn.w, drawn.e)), self.out(d), d.upper, d.fore)
    }

    fn out(&self, d: &Shape) -> f64 {
        out_of(d, self.canvas[0])
    }

    fn aim_look(&self, aim: &Aim, shown: usize) -> usize {
        if let Some(named) = aim.hand.as_ref().and_then(|h| self.gestures.iter().position(|g| &g.gesture == h)) {
            return named;
        }
        if self.aiming {
            return shown;
        }
        let mut best = shown;
        let mut nearest = f64::INFINITY;
        for (i, g) in self.gestures.iter().enumerate() {
            let at = self.drawn_aim(g);
            let off = hypot3(at.out - aim.out, at.up - aim.up, at.forward - aim.forward);
            if off < nearest {
                nearest = off;
                best = i;
            }
        }
        best
    }

    fn aimed(&mut self, aim: &Aim, g: usize) -> Stance {
        let d = self.gestures[g].bound.shape.clone();
        let (du, df) = aim_bones(aim, self.out(&d), d.upper, d.fore);
        let drawn = self.gestures[g].motion.key_pose(1, [0.0; 3]);
        let depth = (du[2] * d.upper + df[2] * d.fore - drawn.w[2]) / (d.upper + d.fore);
        let from: Vec<V3> = drawn.hand.iter().map(|q| sub(*q, drawn.w)).collect();
        let along = norm(sub(drawn.w, drawn.e));
        if self.one_look {
            return Stance { du, df, upper: d.upper, fore: d.fore, hand: carry_hand(&from, along, df, depth), hand_rest: 0.0, hanging: 0.0 };
        }
        let (hand, turned) = aim_hand(&from, along, df, depth, self.aim_turn);
        self.aim_turn = turned;
        Stance { du, df, upper: d.upper, fore: d.fore, hand, hand_rest: 0.0, hanging: 0.0 }
    }

    /// The layers it follows (`arm3DFollow`: its shoulder's, its foot's, its cut sides', the drawn arm's own), worked out
    /// every frame shown or not.
    pub(crate) fn followed(&self) -> impl Iterator<Item = usize> + '_ {
        self.shoulder.iter().chain(&self.foot).chain(self.sides.iter().flatten()).map(|f| f.layer).chain(self.bases.iter().chain(&self.pieces).copied())
    }

    /// `raised`: what it shows or is raising now.
    pub(crate) fn raised(&self) -> Option<&str> {
        let g = &self.gestures[self.shown?];
        g.motion.wanted.then_some(g.gesture.as_str())
    }

    fn turn_to(&mut self, to: Option<usize>) {
        let Some(from) = self.shown else { return };
        let next = to.unwrap_or(from);
        if next != from {
            self.leaving = Some((from, 0.0));
            self.gestures[from].motion.snap(false);
            self.shown = Some(next);
        }
        if !self.aiming && self.aim.is_some() {
            self.aim_turn = 0.0;
        }
        self.aiming = self.aim.is_some();
        self.gestures[next].motion.snap(to.is_some());
        self.turned = true;
    }

    /// `applyOpacity`: steps the arm to `time` and writes the layers' opacities (`[opacity, …]`
    /// by layer): the gesture's body patch shown, her drawn arm hidden while the model is.
    pub(crate) fn apply_opacity(&mut self, time: f64, loop_seconds: f64, opacities: &mut [[f32; 4]]) {
        let Some(shown) = self.shown else { return };
        for g in &mut self.gestures {
            g.motion.loop_seconds = loop_seconds;
        }
        self.dt = self.time.map_or(0.0, |t| (time - t).clamp(0.0, 0.1));
        self.time = Some(time);
        let handover = self.gestures[shown].bound.shape.rest_fore.is_some() && !self.one_look;
        let up = self.presence >= 1.0;
        let aim = self.aim.clone().filter(|_| !self.aside);
        let want = self.gestures.iter().position(|g| !self.aside && Some(&g.gesture) == self.wanted.as_ref());
        let called = !handover || want.is_some() || aim.is_some();
        let aimed = aim.is_some();
        if let Some(aim) = aim {
            let look = self.aim_look(&aim, shown);
            if up && (!self.aiming || look != shown) {
                self.turn_to(Some(look));
            } else if self.aiming && self.aim_leapt(&aim) {
                self.turned = true;
            }
            if self.aiming {
                self.aim_last = Some(aim);
            }
        } else if self.aiming || want.is_some_and(|w| up && w != shown && !(self.gestures[shown].motion.resting() && self.transit.idle())) {
            self.turn_to(want);
        }
        let now = self.shown.unwrap_or(shown);
        if !self.aiming {
            self.gestures[now].motion.wanted = want.is_some_and(|w| self.gestures[w].gesture == self.gestures[now].gesture);
        }
        if let (false, Some(want)) = (self.gestures[now].motion.wanted, want)
            && self.gestures[now].motion.resting()
            && self.transit.idle()
        {
            self.shown = Some(want);
        } else if let Some(rests) = self.rests
            && !aimed
            && want.is_none()
            && now != rests
            && self.gestures[now].motion.resting()
            && self.transit.idle()
        {
            self.shown = Some(rests);
        }
        self.show(time, called, opacities);
    }

    /// `called`: it is to be shown, moving or not.
    fn show(&mut self, time: f64, called: bool, opacities: &mut [[f32; 4]]) {
        let now = self.shown.unwrap();
        let dt = self.last_time.map_or(0.0, |t| (time - t).clamp(0.0, 1.0 / 30.0));
        // (Standing aside it does not wait for its wrist to settle: the gesture it makes way for would come late. But for
        // its cloths, which are drawn with it till their layers have them back.)
        let motion = &self.gestures[now].motion;
        let still = if self.aside { motion.down() && !self.cloths.iter().any(|c| c.awake) } else { motion.resting() };
        let active = (called && !self.aside) || self.turned || !still || !self.transit.idle();
        self.presence = match self.last_time {
            None => {
                if active {
                    1.0
                } else {
                    0.0
                }
            }
            Some(_) => (self.presence + if active { 1.0 } else { -1.0 } * dt / HANDOVER).clamp(0.0, 1.0),
        };
        // It sets off once wholly in.
        if self.presence < 1.0 && !self.aiming {
            self.gestures[now].motion.wanted = false;
        }
        self.last_time = Some(time);
        self.gestures[now].motion.step(time);
        if let Some((g, t)) = &mut self.leaving {
            *t += dt;
            if *t >= SWITCH || *g == now {
                self.leaving = None;
            }
        }
        let own = self.presence >= 1.0;
        let set = |opacities: &mut [[f32; 4]], layer: usize, v: f64| {
            if let Some(o) = opacities.get_mut(layer) {
                o[0] = v as f32;
            }
        };
        for (i, g) in self.gestures.iter().enumerate() {
            set(opacities, g.layer, if i == now && own { 1.0 } else { 0.0 });
        }
        // Coming in or going, her drawn arm stays whole under it.
        if !own {
            return;
        }
        if let (true, Some(led)) = (self.one_look, self.led) {
            for (i, g) in self.gestures.iter().enumerate() {
                set(opacities, g.layer, if i == led { 1.0 } else { 0.0 });
            }
        } else if let Some((left, _)) = self.leaving {
            let over = self.gestures[now].order > self.gestures[left].order;
            let switched = self.switched();
            set(opacities, self.gestures[left].layer, if over { 1.0 } else { 1.0 - switched });
            set(opacities, self.gestures[now].layer, if over { switched } else { 1.0 });
        }
        for g in &self.gestures {
            if let Some(o) = opacities.get_mut(g.layer) {
                o[0] = (o[0] as f64 * (1.0 - self.bared)) as f32;
            }
        }
        for &b in self.bases.iter().chain(&self.pieces) {
            set(opacities, b, 0.0);
        }
    }

    fn switched(&self) -> f64 {
        self.leaving.map_or(1.0, |(_, t)| smooth01(t / SWITCH))
    }

    /// The arm as the portrait hangs it, which what it wears is drawn on.
    fn hanging(&self) -> Option<Pose> {
        let g = self.gestures.get(self.rests.or(self.hangs).unwrap_or(0))?;
        Some(super::carry::worn_on(&g.motion, &g.bound.shape))
    }

    /// `carry`: wears `pieces`, which go with it, drawn over it.
    fn carry(&mut self, pieces: &[crate::carried::CarriedPiece]) {
        let Some(hanging) = self.hanging().filter(|_| !pieces.is_empty()) else { return };
        self.piece_bones = pieces.iter().map(|p| (p.layer, super::carry::bone_at(p.at, &hanging))).collect();
    }

    /// What it wears, on its upper arm and past it, each in the order she is drawn (`carried`).
    pub(crate) fn carried(&self) -> [Vec<usize>; 2] {
        [true, false].map(|upper| self.piece_bones.iter().filter(|(_, bone)| super::carry::on_upper_arm(*bone) == upper).map(|(layer, _)| *layer).collect())
    }

    /// `carryTo`: where the arm at `pose` (before the body's lean), of gesture `gi`, has what it wears, each layer's
    /// transform; not shown, it leaves them to the drawn arm.
    fn carry_to(&mut self, pose: &Pose, gi: usize) {
        self.carrying.clear();
        if self.piece_bones.is_empty() || self.presence <= 0.0 {
            return;
        }
        let Some(hanging) = self.hanging() else { return };
        let pose = super::carry::worn_at(pose, &hanging, &self.gestures[gi].bound.shape, self.rest_near >= 1.0);
        self.carrying.extend(self.piece_bones.iter().map(|&(layer, bone)| {
            let [a, b, x, c, d, y] = super::carry::carried(bone, &hanging, &pose).map(|v| v as f32);
            (layer, [a, c, 0.0, b, d, 0.0, x, y, 1.0])
        }));
    }

    /// `applyLift`: this frame's pose once her layers are carried (`positions` and `rest`, by
    /// `ranges`): hung from the shoulder as her body carries it, swung as the drawn arm it stands
    /// for would be (`swing`: the drawn arm's turns `[arm, drape, forearm, hand]`, its scale, and
    /// whether it has an elbow, a wrist, a drape; its drape weight at a height), carried by her
    /// chest (`chest`: its turn and her lean's scale there) and put on her body (`on_body`).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn apply_lift(
        &mut self,
        positions: &[[f32; 2]],
        rest: &[[f32; 2]],
        ranges: &[Option<std::ops::Range<usize>>],
        swing: Option<Swing>,
        chest: Option<(f64, f64)>,
        on_body: &dyn Fn(V3) -> V3,
        worn: &mut std::collections::HashMap<usize, u64>,
    ) {
        let Some(gi) = self.shown else { return };
        let moved = |f: Followed| -> [f64; 2] {
            let Some(r) = ranges.get(f.layer).cloned().flatten() else { return [0.0; 2] };
            let i = r.start + f.vertex;
            [(positions[i][0] - rest[i][0]) as f64, (positions[i][1] - rest[i][1]) as f64]
        };
        let [mx, my] = self.shoulder.map_or([0.0; 2], moved);
        let [dx, dy] = if chest.is_some() { [0.0; 2] } else { [mx, my] };
        let a = self.gestures[gi].bound.shape.rest.s;
        let anchor = [a[0] + dx, a[1] + dy, a[2]];
        let asked = self.gestures[gi].motion.pose(anchor);
        let own = match (self.aiming, self.aim.clone()) {
            (true, Some(aim)) => self.aimed(&aim, gi),
            _ => {
                let m = &self.gestures[gi].motion;
                Stance {
                    du: norm(sub(asked.e, asked.s)),
                    df: norm(sub(asked.w, asked.e)),
                    upper: m.upper(),
                    fore: hypot3(asked.w[0] - asked.e[0], asked.w[1] - asked.e[1], asked.w[2] - asked.e[2]),
                    hand: asked.hand.iter().map(|q| sub(*q, asked.w)).collect(),
                    hand_rest: m.hand_rest(),
                    hanging: m.hanging(),
                }
            }
        };
        let wanted = match &self.gestures[gi].held {
            Some(held) if !self.aiming => held_stance(own.clone(), held, self.one_look),
            _ => own.clone(),
        };
        if self.turned {
            self.transit.retarget(&wanted);
            self.faced_from = self.faced;
        }
        self.turned = false;
        let stance = self.transit.pose(&wanted, self.dt.min(1.0 / 30.0));
        self.stance = Some(stance.clone());
        if self.bust_look {
            self.wear = if self.wear.len() == self.gestures.len() { look::turn_wear(&self.wear, gi, self.dt / WEAR) } else { (0..self.gestures.len()).map(|i| if i == gi { 1.0 } else { 0.0 }).collect() };
            let to = self.hang_cuff + (self.gestures[gi].cuff - self.hang_cuff) * (1.0 - stance.hanging);
            self.cuff = Some(self.cuff.map_or(to, |c| c + (to - c) * (self.dt / CUFF).min(1.0)));
        }
        let mut pose = asked.clone();
        // The arm as it hangs, whatever it does: what is left of the portrait's sleeve goes with it.
        let mut hung = self.gestures[gi].motion.key_pose(0, anchor);
        if stance != own || self.aiming {
            let e = add(anchor, mul(stance.du, stance.upper));
            let w = add(e, mul(stance.df, stance.fore));
            pose = Pose { s: anchor, e, w, hand: stance.hand.iter().map(|q| add(w, *q)).collect() };
        }
        let hang = self.gestures[gi].motion.key_pose(0, anchor);
        let fore = self.gestures[gi].bound.shape.fore;
        self.rest_near = 1.0 - smoothstep(0.03 * fore, 0.25 * fore, hypot3(pose.w[0] - hang.w[0], pose.w[1] - hang.w[1], pose.w[2] - hang.w[2]));
        self.unlined = line_held_off(self.unlined, self.rest_near, self.dt);
        let upper = self.gestures[gi].bound.shape.upper;
        if self.gestures[gi].bound.shape.rest_fore.is_none() {
            let g = &self.gestures[gi];
            self.bared = bared(self.bared, pose.e, [hang.e, g.motion.rest_pose(anchor).e], upper, self.aiming || g.held.is_some(), self.dt.min(1.0 / 30.0));
        }
        self.rest_whole = if self.one_look { self.rest_near * (1.0 - smoothstep(0.03 * upper, 0.25 * upper, hypot3(pose.e[0] - hang.e[0], pose.e[1] - hang.e[1], pose.e[2] - hang.e[2]))) } else { self.rest_near };
        self.rest_stayed = if self.one_look && self.rest_whole < 0.85 { 0.0 } else { (self.rest_stayed + self.dt / STAYED).min(1.0) };
        // Held as drawn: its elbow where the gesture has it, its hand near.
        let mut near_of: Vec<usize> = Vec::new();
        if !self.one_look {
            near_of.push(gi);
            if let Some((l, _)) = self.leaving {
                near_of.push(l);
            }
            if let (true, Some(w)) = (self.bust_look, self.worn) {
                near_of.push(w);
            }
            near_of.sort_unstable();
            near_of.dedup();
        }
        for it in near_of {
            let g = &mut self.gestures[it];
            let drawn = g.motion.rest_pose(anchor);
            let (upper, reach) = (g.bound.shape.upper, g.bound.shape.fore);
            let off_w = hypot3(pose.w[0] - drawn.w[0], pose.w[1] - drawn.w[1], pose.w[2] - drawn.w[2]);
            g.near = (1.0 - smoothstep(0.01 * upper, 0.05 * upper, hypot3(pose.e[0] - drawn.e[0], pose.e[1] - drawn.e[1], pose.e[2] - drawn.e[2]))) * (1.0 - smoothstep(0.35 * reach, 0.6 * reach, off_w));
            g.exact = g.near * (1.0 - smoothstep(0.06 * reach, 0.2 * reach, off_w));
        }
        // The arm takes the hand's picture of the gesture it has turned to once its hand is no
        // longer the last one's; near hanging, the one it hangs in.
        let wears = match (self.one_look, self.aiming, self.hangs) {
            (true, false, Some(h)) if self.gestures[gi].motion.hand_turned() < 0.5 => h,
            _ => gi,
        };
        match self.worn {
            Some(_) if !(self.one_look || self.bust_look) || self.transit.idle() => self.worn = Some(wears),
            None => self.worn = Some(wears),
            Some(_) if wears != gi => {
                if self.transit.left() < 0.5 {
                    self.worn = Some(wears);
                }
            }
            Some(worn) => {
                let w = &self.gestures[worn];
                if worn != gi && takes_picture(w.near, || hand_exactness(&w.bound.drawn_hand, &pose.hand, w.bound.px, 2.0, 12.0, w.bound.shape.flat_hand()), &self.gestures[gi].bound.drawn_hand, &pose.hand) {
                    self.worn = Some(gi);
                }
            }
        }
        if let Some(s) = swing
            && s.scale * stance.hanging > 0.0
        {
            let k = s.scale * stance.hanging;
            let arm = s.angles[0] * k;
            pose = look::swung(&pose, arm, if s.elbow { s.angles[2] * k } else { 0.0 }, if s.wrist { s.angles[3] * k } else { 0.0 });
            hung = look::swung(&hung, arm, if s.elbow { s.angles[2] * k } else { 0.0 }, 0.0);
            let drape = if s.drape { s.angles[1] * k - arm } else { 0.0 };
            if drape != 0.0 {
                let r = self.gestures[gi].bound.shape.rest;
                let (at_elbow, at_wrist) = (drape * s.drape_weight.drape_weight(r.e[1]), drape * s.drape_weight.drape_weight(r.w[1]));
                pose = look::draped(&pose, at_elbow, at_wrist);
                hung = look::draped(&hung, at_elbow, at_wrist);
            }
        }
        // An arm raised to its gesture comes to the face with it. Put elsewhere (aimed, or held off its drawing), its hand is
        // on the face as far as it is where it was drawn on it. On its way, it leaves the face or comes to it with the arm.
        let left = self.transit.left();
        self.faced = [self.faced_from[0] * left, self.faced_from[1] * left];
        if let Some(touch) = self.gestures[gi].touch {
            let g = &self.gestures[gi];
            let raised = if self.aiming { 1.0 } else { ((g.motion.progress() - 0.85) / 0.15).clamp(0.0, 1.0) };
            let share = raised * on_face(g, self.aiming.then_some(&wanted), self.one_look) * (1.0 - left);
            let [fx, fy] = moved(touch);
            self.faced = [(fx - mx) * share + self.faced[0], (fy - my) * share + self.faced[1]];
        }
        if self.faced != [0.0, 0.0] {
            let [tx, ty] = self.faced;
            let m = |q: V3, f: f64| [q[0] + tx * f, q[1] + ty * f, q[2]];
            pose = Pose { s: pose.s, e: m(pose.e, 0.5), w: m(pose.w, 1.0), hand: pose.hand.iter().map(|q| m(*q, 1.0)).collect() };
        }
        if let Some((turn, near)) = chest {
            let (c, sn) = (turn.cos() * near, turn.sin() * near);
            let carried = |q: V3| {
                let (x, y) = (q[0] - a[0], q[1] - a[1]);
                [a[0] + mx + x * c - y * sn, a[1] + my + x * sn + y * c, q[2]]
            };
            pose = Pose { s: carried(pose.s), e: carried(pose.e), w: carried(pose.w), hand: pose.hand.iter().map(|q| carried(*q)).collect() };
        }
        self.carry_to(&pose, gi);
        // (Before the body's lean: the cloth's vertices get it from the shader, as every layer's do.)
        let (active, dt) = (1.0 - self.rest_near, self.dt.min(1.0 / 30.0));
        for cloth in &mut self.cloths {
            let now = ranges.get(cloth.host).cloned().flatten().map_or(&[][..], |r| &positions[r]);
            cloth.step(now, pose.s, pose.e, pose.w, active, dt, worn);
        }
        pose = Pose { s: on_body(pose.s), e: on_body(pose.e), w: on_body(pose.w), hand: pose.hand.iter().map(|q| on_body(*q)).collect() };
        self.pose = Some(pose);
        self.hung = self.bust_look.then(|| {
            let g = &self.gestures[gi];
            let was = g.motion.key_pose(0, g.bound.shape.rest.s);
            ([was.s, was.e, was.w], [on_body(hung.s), on_body(hung.e), on_body(hung.w)], stance.hanging)
        });
    }

    /// The layers `hang_sleeves` moves: a bust's gestures'.
    pub(crate) fn hangs(&self, layer: usize) -> bool {
        self.bust_look && self.gestures.iter().any(|g| g.layer == layer)
    }

    /// `hangSleeves`: what each picture of the body keeps of the portrait's sleeve, hung where the arm hangs.
    pub(crate) fn hang_sleeves(&self, positions: &mut [[f32; 2]], rest: &[[f32; 2]], ranges: &[Option<std::ops::Range<usize>>], on_body: &dyn Fn(V3) -> V3) {
        let Some((was, now, hanging)) = &self.hung else { return };
        let placed = |p: [f64; 2]| {
            let q = on_body([p[0], p[1], 0.0]);
            [q[0], q[1]]
        };
        for g in &self.gestures {
            let Some(range) = ranges.get(g.layer).cloned().flatten() else { continue };
            for i in range {
                let r = [rest[i][0] as f64, rest[i][1] as f64];
                let q = hung_point(r, [positions[i][0] as f64, positions[i][1] as f64], was, now, *hanging, &placed);
                positions[i] = [q[0] as f32, q[1] as f32];
            }
        }
    }

    /// `frame`: this frame's arm, for the renderer; none before the first lift.
    pub(crate) fn frame(&mut self, at: &Placed) -> Option<(Arc<Bound>, Frame)> {
        if self.one_look || self.bust_look {
            let worn = self.worn?;
            return self.frame_of(worn, self.presence, at);
        }
        let shown = self.shown?;
        self.frame_of(shown, self.presence * self.switched(), at)
    }

    /// The gesture's layer a touch on the arm is on; none while it is not whole: what is drawn is the portrait's.
    pub(crate) fn touched_as(&self) -> Option<usize> {
        let g = if self.one_look || self.bust_look { self.worn } else { self.shown }?;
        (self.presence >= 1.0).then(|| self.gestures[g].layer)
    }

    /// `leavingFrame`: the arm in the picture of the gesture it just turned from.
    pub(crate) fn leaving_frame(&mut self, at: &Placed) -> Option<(Arc<Bound>, Frame)> {
        let (g, _) = self.leaving.filter(|_| !self.one_look && !self.bust_look)?;
        self.frame_of(g, self.presence, at)
    }

    fn frame_of(&mut self, gi: usize, presence: f64, placed: &Placed) -> Option<(Arc<Bound>, Frame)> {
        let stance = self.stance.clone()?;
        let pose = self.pose.clone()?;
        if presence <= 0.0 {
            return None;
        }
        let mut also = None;
        if self.bust_look {
            let lead = self.rests;
            let hung = if lead.is_some() { smoothstep(0.55, 0.995, stance.hanging) } else { 0.0 };
            let wears: Vec<Wear> = self.gestures.iter().map(|g| g.own.clone()).collect();
            let shown = self.shown.unwrap_or(gi);
            let wear = look::mixed_wear(&wears, &self.wear, shown, lead.unwrap_or(usize::MAX), hung);
            let mut bound = (*self.gestures[gi].bound).clone();
            if let Some(c) = self.cuff {
                bound.shape.cuff = c;
            }
            bound.shape.radius = wear.radius;
            bound.shape.fore_shift = wear.fore_shift;
            bound.shape.rest_end = wear.rest_end;
            bound.ink = Some(wear.ink);
            self.gestures[gi].bound = Arc::new(bound);
            let (other, led) = look::wear_drawn(&self.wear, gi, lead, hung);
            let first = other.map_or((self.gestures[gi].bound.clone(), 0.0), |(o, w)| (self.gestures[o].bound.clone(), w));
            let second = (self.gestures[lead.unwrap_or(gi)].bound.clone(), led);
            if first.1 > 0.0 || second.1 > 0.0 {
                also = Some([first, second]);
            }
        }
        let at = |f: &Followed| -> Option<[f64; 2]> {
            let r = placed.ranges.get(f.layer).cloned().flatten()?;
            let p = placed.positions.get(r.start + f.vertex)?;
            Some([p[0] as f64, p[1] as f64])
        };
        let mut pts: Vec<[f64; 2]> = self.foot.iter().filter_map(at).collect();
        pts.sort_by(|a, b| a[0].total_cmp(&b[0]));
        let foot = if pts.len() <= 16 { pts } else { (0..16).map(|k| pts[super::motion::js_round(k as f64 * (pts.len() - 1) as f64 / 15.0) as usize]).collect() };
        let side = |on: &[Followed], sign: f64| if on.is_empty() { sign * f64::INFINITY } else { sign * on.iter().filter_map(at).map(|p| sign * p[0]).fold(f64::NEG_INFINITY, f64::max) };
        let sides = [side(&self.sides[0], -1.0), side(&self.sides[1], 1.0)];
        let g = &self.gestures[gi];
        let to = if self.rest_whole > 0.85 && !self.one_look { affine_fit(&g.bound.rest_arm.2, &look::arm_points(&pose)) } else { None };
        let [x, y, w, h] = g.bound.rest_arm.1;
        let rest = to.map(|to| {
            let corners: Vec<f64> = [[x, y], [x + w, y], [x + w, y + h], [x, y + h]].iter().flat_map(|[cx, cy]| [to[0] * cx + to[1] * cy + to[2], to[3] * cx + to[4] * cy + to[5]]).collect();
            (corners, smoothstep(0.85, 1.0, self.rest_whole) * if self.one_look { smoothstep(0.55, 1.0, self.rest_stayed) } else { 1.0 })
        });
        let hand_rest = if self.one_look { smoothstep(0.3, 0.7, stance.hand_rest) } else { stance.hand_rest };
        let held = self.held_mesh(gi, placed);
        let bound = self.gestures[gi].bound.clone();
        let switching = switching(&self.transit, self.aiming);
        Some((bound, Frame { pose, presence, hand_rest, hanging: stance.hanging, rest_near: self.rest_near, unlined: self.unlined, view: self.canvas, foot, sides, held, rest, also, switching }))
    }

    /// `heldMesh`: the gesture layer's mesh where it is drawn this frame, put on her body.
    fn held_mesh(&self, gi: usize, at: &Placed) -> Option<Held> {
        let g = &self.gestures[gi];
        if g.near <= 0.004 {
            return None;
        }
        let r = at.ranges.get(g.layer).cloned().flatten()?;
        let rest = at.rest[g.layer];
        let n = rest.len();
        let mut pos = vec![0.0f32; n * 2];
        for i in 0..n {
            let p = at.positions[r.start + i];
            let q = (at.on_body)([p[0] as f64, p[1] as f64, 0.0]);
            pos[i * 2] = q[0] as f32;
            pos[i * 2 + 1] = q[1] as f32;
        }
        let rest_flat: Vec<f64> = rest.iter().flat_map(|p| [p[0] as f64, p[1] as f64]).collect();
        let pos_flat: Vec<f64> = pos.iter().map(|v| *v as f64).collect();
        Some(Held { to_drawn: affine_fit(&pos_flat, &rest_flat), pos, uv: pose::held_uv(rest, g.src), idx: at.indices[g.layer].clone(), near: g.near, exact: g.exact })
    }

    /// The gesture layers this side draws in its host's place.
    pub(crate) fn followers(&self) -> Vec<usize> {
        self.gestures.iter().map(|g| g.layer).collect()
    }
}

/// What the drawn arm a modelled one stands for does this frame (`ArmRig` and its turns).
pub struct Swing<'a> {
    pub(crate) scale: f64,
    pub(crate) elbow: bool,
    pub(crate) wrist: bool,
    pub(crate) drape: bool,
    /// `[arm, drape, forearm, hand]`.
    pub(crate) angles: [f64; 4],
    /// The drawn arm, whose drape weighs down it (`armDrapeWeight`).
    pub(crate) drape_weight: &'a crate::arm::Arm,
}

/// What makes a standing figure's gesture once the one sleeve all of them wear is baked.
type Made = Box<dyn FnOnce(Tex, Option<Tex>, [f64; 3]) -> (Bound, Gesture)>;

/// `nearest`: the vertex of a layer `keep` takes nearest (`x`, `y`) at rest.
fn nearest(figure: &Figure, x: f64, y: f64, keep: impl Fn(usize) -> bool) -> Option<Followed> {
    let mut best = (f64::INFINITY, None);
    for (layer, rest) in figure.rest.iter().enumerate() {
        if !keep(layer) {
            continue;
        }
        for (vertex, p) in rest.iter().enumerate() {
            let d = (p[0] as f64 - x).hypot(p[1] as f64 - y);
            if d < best.0 {
                best = (d, Some(Followed { layer, vertex }));
            }
        }
    }
    best.1
}

/// `onFace`: how much a hand drawn on the face is still on it, aimed as `aimed` or (none) as its gesture holds it: 1 near
/// where it was drawn, 0 a hand and a half's length off. Of where the gesture holds it, not of its motion about there: a wave
/// would come on the face and off it with each swing. By its wrist, where an aim puts it: its elbow swung round
/// (`swivel`) turns the hand there, and would take it off the face by its fingertips.
fn on_face(g: &Gesture, aimed: Option<&Stance>, one_look: bool) -> f64 {
    if aimed.is_none() && g.held.is_none() {
        return 1.0;
    }
    let drawn = g.motion.key_pose(1, [0.0; 3]);
    let (e, w) = (drawn.e, drawn.w);
    let held = g.held.as_ref().map(|held| {
        let fore = hypot3(w[0] - e[0], w[1] - e[1], w[2] - e[2]);
        let as_drawn = Stance { du: norm(e), df: norm(sub(w, e)), upper: hypot3(e[0], e[1], e[2]), fore, hand: drawn.hand.iter().map(|q| sub(*q, w)).collect(), hand_rest: 0.0, hanging: 0.0 };
        held_stance(as_drawn, held, one_look)
    });
    let Some(stance) = aimed.or(held.as_ref()) else { return 1.0 };
    let at = add(mul(stance.du, stance.upper), mul(stance.df, stance.fore));
    let hand = &g.bound.shape.hand;
    let size = (hand[9][0] - hand[0][0]).hypot(hand[9][1] - hand[0][1]).max(1e-6);
    1.0 - smoothstep(0.5 * size, 1.5 * size, hypot3(at[0] - w[0], at[1] - w[1], at[2] - w[2]))
}

/// `arm3DFootOf`: the vertices the picture's foot is followed by, of the `shown` layers resting on it (`foot_y`): all of
/// them, unless a piece that swings on its own does (`swinging`: a split cardigan's front, a pendant whose box comes down
/// to it). Its hem goes up and down past the picture's edge as it swings, and the modelled arm, cut along the foot, would
/// lose its cuff or hang below. Then they are her body's there, and beyond it the outermost of her drawn `arms`, one a
/// side: the foot goes aslant from the one to the other, which her leaning puts at heights of their own. With nothing else
/// of her body there, they are the foot still.
pub(crate) fn foot_of(rest: &[&[[f32; 2]]], shown: &[usize], foot_y: f64, swinging: impl Fn(usize) -> bool, arms: impl Fn(usize) -> bool) -> Vec<Followed> {
    let all: Vec<Followed> = shown
        .iter()
        .flat_map(|&i| rest[i].iter().enumerate().filter(|(_, p)| p[1] as f64 >= foot_y - 0.5).map(move |(vertex, _)| Followed { layer: i, vertex }))
        .collect();
    let x = |f: &Followed| rest[f.layer][f.vertex][0];
    let (mut body, mut arm) = (Vec::new(), Vec::new());
    for &f in all.iter().filter(|f| !swinging(f.layer)) {
        if arms(f.layer) { arm.push(f) } else { body.push(f) }
    }
    if body.is_empty() || body.len() + arm.len() == all.len() {
        return all;
    }
    let (left, right) = body.iter().map(x).fold((f32::INFINITY, f32::NEG_INFINITY), |(l, r), x| (l.min(x), r.max(x)));
    let (mut out_left, mut out_right): (Option<Followed>, Option<Followed>) = (None, None);
    for f in &arm {
        if x(f) < out_left.as_ref().map_or(left, x) {
            out_left = Some(*f);
        }
        if x(f) > out_right.as_ref().map_or(right, x) {
            out_right = Some(*f);
        }
    }
    body.extend(out_left);
    body.extend(out_right);
    body
}

/// `touchOf`: a hand drawn touching her face (at the chin) stays on it while her head turns.
fn touch_of(figure: &Figure, shape: &Shape) -> Option<Followed> {
    let tip = shape.hand[8];
    let mut best = (f64::INFINITY, None);
    for (layer, rest) in figure.rest.iter().enumerate() {
        if figure.layers[layer].role != "face" {
            continue;
        }
        for (vertex, p) in rest.iter().enumerate() {
            let d = (p[0] as f64 - tip[0]).hypot(p[1] as f64 - tip[1]);
            if d < best.0 {
                best = (d, Some(Followed { layer, vertex }));
            }
        }
    }
    let size = (shape.hand[9][0] - shape.hand[0][0]).hypot(shape.hand[9][1] - shape.hand[0][1]);
    (best.0 <= size * 0.6).then_some(best.1).flatten()
}

/// `sleeveLineHeldOff`: how far the sleeve's own line is still held off (1 hanging).
pub(crate) fn line_held_off(previous: f64, rest_near: f64, dt: f64) -> f64 {
    smoothstep(0.85, 1.0, rest_near).max(previous - dt / 0.2)
}

/// `affineFit`: the affine map taking each `from` point (x, y pairs) nearest its `to`, least
/// squares, as `[a, b, c, d, e, f]`; none when the points are all on one line.
pub(crate) fn affine_fit(from: &[f64], to: &[f64]) -> Option<[f64; 6]> {
    let n = from.len().min(to.len()) >> 1;
    let (mut sxx, mut sxy, mut syy, mut sx, mut sy) = (0.0, 0.0, 0.0, 0.0, 0.0);
    let (mut ux, mut uy, mut u1, mut vx, mut vy, mut v1) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    for i in 0..n {
        let (x, y, u, v) = (from[i * 2], from[i * 2 + 1], to[i * 2], to[i * 2 + 1]);
        sxx += x * x;
        sxy += x * y;
        syy += y * y;
        sx += x;
        sy += y;
        ux += u * x;
        uy += u * y;
        u1 += u;
        vx += v * x;
        vy += v * y;
        v1 += v;
    }
    let nf = n as f64;
    let m = [sxx, sxy, sx, sxy, syy, sy, sx, sy, nf];
    let det3 = |c: [f64; 9]| c[0] * (c[4] * c[8] - c[5] * c[7]) - c[1] * (c[3] * c[8] - c[5] * c[6]) + c[2] * (c[3] * c[7] - c[4] * c[6]);
    let det = det3(m);
    if det.abs() < 1e-9 {
        return None;
    }
    let solve = |r0: f64, r1: f64, r2: f64| {
        [
            det3([r0, m[1], m[2], r1, m[4], m[5], r2, m[7], m[8]]) / det,
            det3([m[0], r0, m[2], m[3], r1, m[5], m[6], r2, m[8]]) / det,
            det3([m[0], m[1], r0, m[3], m[4], r1, m[6], m[7], r2]) / det,
        ]
    };
    let (a, b) = (solve(ux, uy, u1), solve(vx, vy, v1));
    Some([a[0], a[1], a[2], b[0], b[1], b[2]])
}

#[cfg(test)]
impl Side {
    /// Every picture it is drawn with, by name: each gesture's (by its layer's name), each gesture layer's own, each
    /// cloth's (by its host's name). For `fixtures/bake-figure.json`, which the Swift port is held to.
    pub(crate) fn named_pictures(&self, layers: &[crate::package::Layer]) -> Vec<(String, &Tex)> {
        let mut out = Vec::new();
        for g in &self.gestures {
            let (b, at) = (&g.bound, &layers[g.layer].name);
            let all = [
                ("sleeve", Some(&b.sleeve)),
                ("hand", Some(&b.hand)),
                ("drawn", Some(&b.drawn)),
                ("armMask", Some(&b.arm_mask)),
                ("restArm", Some(&b.rest_arm.0)),
                ("lifted", b.lifted.as_ref()),
                ("full", b.full.as_ref()),
                ("cap", b.cap.as_ref()),
                ("elbow", b.elbow.as_ref()),
                ("held", b.held.as_ref()),
                ("heldBeside", b.held_beside.as_ref()),
                ("heldFore", b.held_fore.as_ref()),
                ("heldForeFront", b.held_fore_front.as_ref()),
                ("groundClip", b.ground_clip.as_ref().map(|c| &c.0)),
            ];
            out.extend(all.into_iter().filter_map(|(kind, t)| t.map(|t| (format!("{at}/{kind}"), t))));
        }
        out.extend(self.owns.iter().map(|(layer, t)| (format!("{}/own", layers[*layer].name), t)));
        for c in &self.cloths {
            out.push((format!("{}/clothPiece", layers[c.host].name), &c.piece));
            out.push((format!("{}/clothWithout", layers[c.host].name), &c.without));
        }
        out
    }
}
