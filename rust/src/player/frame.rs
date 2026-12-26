//! Her figure computed, not drawn: for a game engine's plugin (docs/engine-export.md) or any renderer that is not
//! this crate's. Each frame, from her driver and the seconds since the last, every vertex where it is drawn (the body's
//! roll, rise and pitch the shader would add already applied), and the list of what to draw in order: each layer's
//! triangles with its opacity, colour multiple and what clips it, and the masks those clips read. The atlas it all
//! samples is the one the package was read into (its hidden skin filled in, its painted mouth's block added), with the
//! painted mouth's block handed over again whenever it is painted anew.
//!
//! It is `Renderer::draw` step by step, without the GPU: a renderer that draws `Frame::draws` in order over a
//! transparent target with premultiplied alpha blending (one, one minus source alpha), sampling the atlas
//! (premultiplied, gamma space, as `Layout::atlas` gives it) and clipping as `Clip` says from a mask drawn first from
//! `Frame::masks`, draws what the TypeScript player draws (and this crate's renderer, with its bust fade left to the
//! host: `Layout::bottom_fade`), but for what `UNSUPPORTED` lists. Engine-neutral: plain numbers, no engine's types.

use std::ops::Range;

use crate::driver::Key;
use crate::driving::BasicDriving;
use crate::mesh::Mesh;
use crate::own_face::{OwnMouthPart, OwnPart};
use crate::package::{Rig, RigError, Side};
use crate::player::{FigurePlayer, Prepared};
use crate::pose::FigurePose;
use crate::stage::{Pose, PoseFrame};

/// What this crate draws that a frame here does not carry, as `docs/engine-support.json` lists it (docs/engine-export.md
/// §3): a plugin cannot show them yet.
pub const UNSUPPORTED: [&str; 7] = [
    // The modelled gesture arms are drawn by their own pipeline, not here, nor her body's answer to them (her drawn
    // gesture arms, and her answer to them, are in the frame).
    "gesture-arms",
    // The light over her (docs/light.md) is a pass of its own over the whole frame.
    "light",
    // Her crying eyes' tears run in the fragment shader; the frame gives the clock (`Frame::cry`) and the layers.
    "tears",
    // The thinking sticker by her head.
    "thinking-sticker",
    // A layer cut to others by her package (docs/format.md §5.15.2) needs a mask of its own: the frame draws it whole,
    // but for her own mouth's tongue and teeth (§5.15.3), which it leaves out.
    "layer-clips",
    // How the atlas is sampled by how large it is drawn (Catmull-Rom up close): the engine's sampler decides.
    "atlas-sampling",
    // `Renderer::glow`, for glasses that add light to the room: the renderer's setting, not the pose's.
    "glow",
];

/// The driver switches a frame here does not read (`UNSUPPORTED`): none.
pub const UNSUPPORTED_SWITCHES: [&str; 0] = [];

/// The driver numbers whose part a frame here does not carry: the gesture arms' (`UNSUPPORTED`), which raise her
/// modelled arms (not in the frame) as well as her drawn ones (in it).
pub const UNSUPPORTED_NUMBERS: [&str; 8] = ["handWaveL", "handPointL", "handChestL", "handChinL", "handWaveR", "handPointR", "handChestR", "handChinR"];

/// What does not change while the package is the same: the atlas, every vertex's place in it, the triangles, and
/// what a renderer needs to know of the layers.
#[derive(Debug, Clone)]
pub struct Layout {
    /// The canvas every position is in, in pixels: `[width, height]`, y down.
    pub canvas: [f32; 2],
    /// The atlas: `width` × `height`, RGBA premultiplied, gamma space, top row first. Upload it as is (no sRGB
    /// decode) and blend in gamma space too (a non-sRGB target): a renderer that blends in linear light draws her
    /// edges and soft shadows otherwise than this crate's. Its regions are kept 8 pixels apart; this crate samples
    /// its mipmaps no coarser than level 1.5 (`lod_max_clamp`), so a region does not bleed into the next.
    pub atlas_width: u32,
    pub atlas_height: u32,
    pub atlas: Vec<u8>,
    /// Each vertex's place in the atlas, normalised, y down.
    pub uvs: Vec<[f32; 2]>,
    /// Triangles, three vertex indices each: every layer's, then the neck's opening through her collar.
    pub indices: Vec<u32>,
    pub layers: Vec<LayerInfo>,
    /// Her neck fading into her open top, if it does (`Draw::neck_fade` marks its draws).
    pub neck: Option<NeckFade>,
    /// Her crying eyes, left then right: the layer and its place in the atlas `[x, y, w, h]`, for a renderer that runs
    /// their tears (`Frame::cry`).
    pub crying: [Option<(usize, [f32; 4])>; 2],
    /// A bust (no ground under her) may fade out at its lower edge instead of ending in a cut, if the host wants it:
    /// over this share of the canvas's height at its bottom, every draw multiplied by `smoothstep(0, 1, (canvas_h −
    /// y) / (share · canvas_h))` at the drawn point's canvas `y`. `None` for a figure standing on the ground. Off
    /// unless a host turns it on, as in the TypeScript player, which draws the cut.
    pub bottom_fade: Option<f32>,
    /// The star a glint on her jewellery draws (`Frame::glints`): `star_size` pixels square, RGBA premultiplied
    /// white, gamma space, top row first. Sampled across each glint's square corner to corner.
    pub star_size: u32,
    pub star: Vec<u8>,
}

/// One layer as the package names it.
#[derive(Debug, Clone)]
pub struct LayerInfo {
    pub name: String,
    pub role: String,
    pub side: Option<Side>,
    /// Its vertices in `Frame::positions` and `Layout::uvs`; none for a layer not drawn.
    pub vertices: Option<Range<usize>>,
    /// Its triangles in `Layout::indices` (a range of index positions, a multiple of 3 long). Their vertices are
    /// mostly its own `vertices`, but not always: her neck under a collar draws through the collar's opening, whose
    /// vertices come after every layer's. Take the vertices a range of triangles uses from the indices themselves.
    pub triangles: Range<u32>,
    /// Its place in the atlas `[x, y, w, h]`, normalised.
    pub atlas: [f32; 4],
}

/// Her neck drawn over her open top fades down its contour (`RigNeckSurface`): at a point of the neck's layer whose
/// place in the neck's atlas rectangle is `(u, v)` (0…1 across and down it), its opacity is
/// `1 − smoothstep(start(u), end(u), v)`, where between `left` and `right` across it the band is interpolated from
/// the 16 columns' `(start, end)`, and outside them (or when `right ≤ left`) it is `(fade_start, fade_end)`.
#[derive(Debug, Clone, PartialEq)]
pub struct NeckFade {
    pub layer: usize,
    pub fade_start: f32,
    pub fade_end: f32,
    pub left: f32,
    pub right: f32,
    /// The neck's place in the atlas `[x, y, w, h]`.
    pub atlas: [f32; 4],
    /// The 16 columns' `(start, end)`.
    pub columns: [[f32; 2]; 16],
}

/// What clips a draw, read from the mask at the pixel drawn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Clip {
    None,
    /// An iris: by the left or right eye whites' channel of the mask.
    Eye(Side),
    /// Her scalp drawn over her face: by the face's silhouette channel, and by a band down the back hair's own height:
    /// at atlas `v`, with `h = (v − atlas_y) / atlas_h`, `1 − smoothstep(start, end, h)` (1 when `end ≤ start`).
    Crown {
        start: f32,
        end: f32,
        atlas_y: f32,
        atlas_h: f32,
    },
    /// A brow shown through her hair: by her face's coverage channel.
    FaceCoverage,
}

/// Where a draw of what is seen from behind her face is made, all of it there and nothing elsewhere: her face's soft edge
/// is laid over the one, and each pixel is drawn by one of the two. A host that does not read it (`Draw::by_face`) leaves
/// out the first (`DrawKind::Behind`), and so draws such a layer once, whole, in its own place; drawing both, its soft edges
/// come out heavier, and it lies over what is drawn between it and her face.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ByFace {
    /// Only where her face's coverage channel is at least `painted`: just before her face (`DrawKind::Behind`).
    On { painted: f32 },
    /// Only where it is less: in its own place.
    Past { painted: f32 },
}

/// Why a layer is drawn where it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrawKind {
    /// In its place in the order; part way of a switch (docs/format.md §5.15.1), in both its places, each at a share of
    /// its opacity.
    Own,
    /// Again just before her face, where that hides it (`Pose::behind`, `ByFace::On`): in its own place it is drawn only
    /// past it (`ByFace::Past`).
    Behind,
    /// Her back hair again just after her face, as her scalp over it (`Clip::Crown`).
    Crown,
    /// A brow again just after her last front hair, shown through it (`Clip::FaceCoverage`).
    BrowOverHair,
}

/// One draw: a layer's triangles over all before it.
#[derive(Debug, Clone, PartialEq)]
pub struct Draw {
    pub layer: usize,
    pub kind: DrawKind,
    /// In `Layout::indices`.
    pub triangles: Range<u32>,
    /// Multiplies the premultiplied colour.
    pub opacity: f32,
    /// Multiplies the colour (not alpha) before the opacity.
    pub tint: [f32; 3],
    pub clip: Clip,
    /// Besides `clip`, for what is seen from behind her face.
    pub by_face: Option<ByFace>,
    /// It fades as `Layout::neck` says.
    pub neck_fade: bool,
}

/// The mask's channels: four, each blended as `src + dst · (1 − src)` on its own, cleared to 0 each frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Channel {
    /// The left eye whites (red in this crate's renderer).
    LeftEye,
    /// The right eye whites (green).
    RightEye,
    /// Her face's silhouette: 1 where its atlas alpha times `MaskDraw::weight` is at least 0.25, else 0 (blue).
    FaceSilhouette,
    /// Her face's coverage: its atlas alpha (alpha).
    FaceCoverage,
}

/// One draw into the mask: atlas alpha times `weight` (for `FaceSilhouette`, thresholded) into one channel.
#[derive(Debug, Clone, PartialEq)]
pub struct MaskDraw {
    pub layer: usize,
    /// Positions in `Layout::indices` of the triangles to draw, as ranges.
    pub triangles: Vec<Range<u32>>,
    pub channel: Channel,
    pub weight: f32,
}

/// A block of the atlas painted anew: `[x, y, w, h]` in pixels, its RGBA premultiplied, top row first.
#[derive(Debug, Clone, PartialEq)]
pub struct AtlasPatch {
    pub block: [u32; 4],
    pub pixels: std::sync::Arc<Vec<u8>>,
}

/// A glint on a piece of her jewellery (`crate::glint`): the star of `Layout::star` drawn on a square right after its
/// piece's own draw, blended as a draw is (premultiplied), its colour multiplied by `tint` and then everything by
/// `opacity`; only past her face, as its piece's own draw is, where that is `ByFace::Past`. What is drawn over its piece
/// covers it.
#[derive(Debug, Clone, PartialEq)]
pub struct Glint {
    /// Its piece's layer.
    pub layer: usize,
    /// The draw in `Frame::draws` it is drawn right after: its piece's own (`DrawKind::Own`).
    pub after: usize,
    /// The square's corners where drawn, canvas pixels, y down (the body's roll, rise and pitch applied): top left,
    /// top right, bottom left, bottom right, where the star's `(0, 0)`, `(1, 0)`, `(0, 1)`, `(1, 1)` are drawn. Two
    /// triangles: `0, 1, 2` and `2, 1, 3`.
    pub corners: [[f32; 2]; 4],
    /// The light's colour times its piece's colour multiple.
    pub tint: [f32; 3],
    /// How bright, times its piece's opacity as its own draw has it.
    pub opacity: f32,
}

/// One frame, computed.
#[derive(Debug, Clone)]
pub struct Frame {
    /// Every vertex where it is drawn, canvas pixels, y down.
    pub positions: Vec<[f32; 2]>,
    /// What goes into the mask, before any draw.
    pub masks: Vec<MaskDraw>,
    /// What is drawn, in order.
    pub draws: Vec<Draw>,
    /// Her jewellery's glints showing now, each right after a draw of `draws`, in its order: at most two, each once for every
    /// place its piece is drawn in.
    pub glints: Vec<Glint>,
    /// The painted mouth's block of the atlas, when it was painted anew since the last frame.
    pub atlas_patch: Option<AtlasPatch>,
    /// `(seconds, eyeCry)`: how far she cries and her tears' clock (`Layout::crying`).
    pub cry: [f32; 2],
    /// The stage's clock, in seconds.
    pub time: f64,
    /// Parts of `UNSUPPORTED` this frame needs and does not carry (empty when it carries all it shows).
    pub missing: Vec<&'static str>,
}

/// What the renderer works out of a package once (`Renderer::new`): the triangles each layer draws (her neck through
/// her collar's opening instead of its grid), her face, brows and front hair, her scalp over her face and her neck
/// over her top.
#[derive(Debug, Clone)]
pub(crate) struct Fixed {
    pub spans: Vec<Range<u32>>,
    /// Where the first face layer's triangles start, if she has one.
    pub face: Option<u32>,
    pub brows: Vec<usize>,
    pub front_hair: Vec<bool>,
    pub head_face: Vec<usize>,
    pub crown: Option<(usize, usize, [f32; 4])>,
    /// Each layer drawn however faint (`retainWhenHidden`: an eye white).
    pub retained: Vec<bool>,
    /// Which layers are drawn on past the lips for a clip to cut (her own mouth's tongue and teeth): not in a frame,
    /// which cuts nothing.
    pub past_lips: Vec<bool>,
}

impl Fixed {
    pub(crate) fn of(rig: &Rig, mesh: &Mesh) -> Fixed {
        let playback = &rig.playback;
        let mut spans = mesh.spans.clone();
        if let Some(clip) = &mesh.clip {
            spans[clip.layer] = clip.indices.clone();
        }
        let face = playback.layers.iter().position(|l| l.role == "face").map(|i| spans[i].start);
        let head = |l: &crate::package::Layer| l.group.as_deref() == Some("head");
        let brows = playback.layers.iter().enumerate().filter(|(i, l)| l.role == "eyebrow" && !spans[*i].is_empty()).map(|(i, _)| i).collect();
        let front_hair = playback.layers.iter().map(|l| l.role == "front-hair" && head(l)).collect();
        let head_face = playback.layers.iter().enumerate().filter(|(i, l)| l.role == "face" && head(l) && !spans[*i].is_empty()).map(|(i, _)| i).collect();
        let crown = playback.crown.map(|c| {
            let r = &playback.layers[c.back].atlas;
            (c.face, c.back, [c.band.start as f32, c.band.end as f32, r.y, r.h])
        });
        let retained = playback.layers.iter().map(|l| l.name.starts_with("eyewhite")).collect();
        let own_face = playback.drawing.as_ref().and_then(|d| d.own_face.as_deref());
        let past_lips = playback.layers.iter().map(|l| own_face.is_some_and(|own| matches!(own.part(&l.name), Some(OwnPart::Mouth(OwnMouthPart::Tongue | OwnMouthPart::Teeth))))).collect();
        Fixed { spans, face, brows, front_hair, head_face, crown, retained, past_lips }
    }
}

/// WGSL's `smoothstep(0, 1, x)`.
fn smooth01(x: f32) -> f32 {
    let t = x.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Where the vertex stage puts a point (`rig.wgsl` `lifted(bent(p))`): her body's roll about its pivot, then her upper
/// body's pitch in perspective and its rise. In f32 as the shader computes it.
pub fn body_point(pose: &Pose, p: [f32; 2]) -> [f32; 2] {
    let b = pose.bend;
    let offset = [p[0] - b[0], p[1] - b[1]];
    let share = if b[2] > 0.0 { smooth01(-offset[1] / b[2]) } else { 1.0 };
    let angle = b[3] * share;
    let (s, c) = angle.sin_cos();
    let mut p = [b[0] + offset[0] * c - offset[1] * s, b[1] + offset[0] * s + offset[1] * c];
    let f = pose.lift;
    let q = pose.pitch;
    if q[1] != 0.0 || q[2] != 0.0 {
        let span = (f[2] - q[0]).max(1.0);
        let t = ((f[2] - p[1]) / span).clamp(0.0, 1.0);
        let share = t * t * (3.0 - 2.0 * t);
        p[0] = f[0] + (p[0] - f[0]) * (1.0 + q[1] * share);
        p[1] += q[2] * share + if p[1] < q[0] { (p[1] - q[0]) * q[1] } else { q[1] * span * t * t * (1.0 - t) };
    }
    let span = (f[2] - f[1]).max(1.0);
    let t = ((f[2] - p[1]) / span).clamp(0.0, 1.0);
    let amount = f[3].clamp(-span * 0.08, span * 0.08);
    let gradient = amount * 6.0 * t * (1.0 - t) / span;
    let away = (((p[0] - f[0]).abs() / span - 0.5) / 0.5).clamp(0.0, 1.0);
    let widened = (1.0 / (1.0 + gradient).sqrt() - 1.0) * (1.0 - away * away * (3.0 - 2.0 * away));
    [f[0] + (p[0] - f[0]) * (1.0 + widened), p[1] - amount * t * t * (3.0 - 2.0 * t)]
}

/// Which of `count` layers are drawn at all, by their `states` (its opacity first):
/// none fainter than 0.004, as `drawLayer` and `redrawAnime25DLayers` leave them out, but those
/// `retained` (an eye white, which `drawLayer` keeps; nothing `redrawAnime25DLayers` draws is one).
/// Drawing one that shows nothing is not quite drawing nothing: where it lies a pixel can come out a
/// level off.
pub(crate) fn drawn(states: &[[f32; 4]], retained: &[bool], count: usize) -> Vec<bool> {
    (0..count).map(|i| retained.get(i).copied().unwrap_or(false) || !states.get(i).is_some_and(|s| s[0] < 0.004)).collect()
}

/// Where her face is painted at least this much it is what hides, its soft edge laid over what is behind it
/// (`FACE_PAINTED`).
pub(crate) const FACE_PAINTED: f32 = 1.0 / 16.0;

/// Her `face` as what is behind it is hidden by it, and how opaque it is by `states`; none while it is not drawn (`markFace`).
pub(crate) fn hiding_face(face: Option<usize>, spans: &[Range<u32>], states: &[[f32; 4]]) -> Option<(usize, f32)> {
    let face = face?;
    states.get(face).map(|s| s[0]).filter(|opacity| *opacity >= 0.004 && !spans[face].is_empty()).map(|opacity| (face, opacity))
}

/// The layers `pose` has seen from behind her face that are drawn at all, and how opaque (`seenFromBehind`).
pub(crate) fn behind_face(pose: &Pose, states: &[[f32; 4]]) -> impl Iterator<Item = (usize, f32)> {
    pose.behind.iter().filter(|(_, b)| *b != 0.0).filter_map(|&(i, _)| Some((i, states.get(i)?[0]))).filter(|(_, opacity)| *opacity >= 0.004)
}

/// Her `crown` (face, back hair, band) where her scalp is drawn again over her face this frame: not over a face not
/// `drawn`, nor of back hair itself fainter than 0.004 (`drawLayer`'s `crownOccluders`), of the `count` layers posed.
pub(crate) fn crowned(crown: Option<(usize, usize, [f32; 4])>, count: usize, drawn: &[bool], layers: &[[f32; 4]]) -> Option<(usize, usize, [f32; 4])> {
    crown.filter(|&(face, back, _)| face < count && back < count && drawn[face] && !layers.get(back).is_some_and(|s| s[0] < 0.004))
}

/// The list `Renderer::draw` draws a pose by: the masks and the draws, in order. Pure.
/// `neck_fade` is left false: `FigureCore::frame_of` marks it.
pub(crate) fn draw_list(fixed: &Fixed, playback: &crate::package::Playback, mesh: &Mesh, pose: &Pose) -> (Vec<MaskDraw>, Vec<Draw>) {
    let layer_count = fixed.spans.len();
    let count = pose.layers.len().min(layer_count);
    let states = pose.layers[..count].to_vec();
    // None too faint to draw (`drawLayer`), nor her scalp drawn again over a face not drawn or too faint itself.
    let drawn = drawn(&states, &fixed.retained, layer_count);
    let crown = crowned(fixed.crown, count, &drawn, &pose.layers);
    // What is seen from behind her face is drawn just before it where they share, and in its own place past it.
    let hiding = hiding_face(playback.layers.iter().position(|l| l.role == "face"), &fixed.spans, &states);
    let behind: Vec<(usize, f32)> = behind_face(pose, &states).filter(|_| hiding.is_some()).collect();
    let painted = hiding.map_or(0.0, |(_, opacity)| FACE_PAINTED / opacity);
    let sequence: Vec<usize> = pose.order.clone().unwrap_or_else(|| (0..layer_count).collect());
    let stack = crate::draw_switches::switched_stack(&sequence, playback.drawing.as_deref(), &pose.switched, |i| fixed.spans.get(i).is_some_and(|span| !span.is_empty()), None);
    let brows_after = (pose.brows_over_hair > 0.0 && !fixed.brows.is_empty() && !fixed.head_face.is_empty())
        .then(|| stack.iter().rposition(|&(i, _)| fixed.front_hair.get(i).copied().unwrap_or(false)))
        .flatten();
    // How much of a layer each of its places in the stack draws, where what is left of `opacity` there shows at all.
    let shares = |layer: usize, opacity: f32| stack.iter().filter(move |(i, share)| *i == layer && (*share >= 1.0 || opacity * *share as f32 >= 0.004)).map(|(_, share)| *share as f32);
    let brows_over: Vec<usize> = fixed.brows.iter().copied().filter(|&b| states.get(b).is_some_and(|s| s[0] * pose.brows_over_hair >= 0.004)).collect();
    let brows_share = if brows_after.is_some() { pose.brows_over_hair } else { 0.0 };
    let state = |i: usize| states.get(i).copied().unwrap_or([0.0; 4]);
    let tint = |i: usize| pose.tints.get(i).map_or([1.0; 3], |t| [t[0], t[1], t[2]]);
    // (What a modelled arm wears goes with that arm, which is not drawn here.)
    let follows: Vec<usize> = pose.follow.iter().flat_map(|f| f.layers.iter().map(|(l, _)| *l)).chain(pose.arms.iter().flat_map(|arm| arm.carried.iter().flatten().copied())).collect();

    // The mask: her face's coverage, the eye whites, her face's silhouette.
    let mut masks = Vec::new();
    if brows_after.is_some() {
        for &face in &fixed.head_face {
            masks.push(MaskDraw { layer: face, triangles: vec![fixed.spans[face].clone()], channel: Channel::FaceCoverage, weight: 1.0 });
        }
    }
    if let Some((face, _)) = hiding.filter(|(face, _)| !behind.is_empty() && (brows_after.is_none() || !fixed.head_face.contains(face))) {
        masks.push(MaskDraw { layer: face, triangles: vec![fixed.spans[face].clone()], channel: Channel::FaceCoverage, weight: 1.0 });
    }
    for (layer, triangles) in eye_white_runs(playback, mesh) {
        let s = state(layer);
        let channel = match s[2] {
            1.0 => Channel::LeftEye,
            2.0 => Channel::RightEye,
            _ => continue,
        };
        masks.push(MaskDraw { layer, triangles, channel, weight: s[3] });
    }
    if let Some((face, _, _)) = crown {
        masks.push(MaskDraw { layer: face, triangles: vec![fixed.spans[face].clone()], channel: Channel::FaceSilhouette, weight: state(face)[0] });
    }

    let eye_clip = |s: [f32; 4]| match s[1] {
        1.0 => Clip::Eye(Side::Left),
        2.0 => Clip::Eye(Side::Right),
        _ => Clip::None,
    };
    let mut draws = Vec::new();
    let face = fixed.face.filter(|_| !behind.is_empty() || crown.is_some());
    let mut behind_drawn = false;
    for (at, &(i, share)) in stack.iter().enumerate() {
        let share = share as f32;
        if i >= layer_count || follows.contains(&i) {
            continue;
        }
        let at_face = face.is_some_and(|f| fixed.spans[i].start == f);
        if at_face && !std::mem::replace(&mut behind_drawn, true) {
            for &(b, opacity) in &behind {
                draws.extend(shares(b, opacity).map(|share| Draw {
                    layer: b,
                    kind: DrawKind::Behind,
                    triangles: fixed.spans[b].clone(),
                    opacity: opacity * share,
                    tint: tint(b),
                    clip: Clip::None,
                    by_face: Some(ByFace::On { painted }),
                    neck_fade: false,
                }));
            }
        }
        let s = state(i);
        let shown = drawn[i] && (share >= 1.0 || fixed.retained[i] || s[0] * share >= 0.004);
        draws.extend(shown.then(|| Draw {
            layer: i,
            kind: DrawKind::Own,
            triangles: fixed.spans[i].clone(),
            opacity: s[0] * share,
            tint: tint(i),
            clip: eye_clip(s),
            by_face: behind.iter().any(|(b, _)| *b == i).then_some(ByFace::Past { painted }),
            neck_fade: false,
        }));
        if let Some((_, back, band)) = crown.filter(|_| at_face && shown) {
            let clip = Clip::Crown { start: band[0], end: band[1], atlas_y: band[2], atlas_h: band[3] };
            draws.push(Draw {
                layer: back,
                kind: DrawKind::Crown,
                triangles: fixed.spans[back].clone(),
                opacity: state(back)[0],
                tint: tint(back),
                clip,
                by_face: None,
                neck_fade: false,
            });
        }
        if brows_after == Some(at) {
            for &brow in &brows_over {
                let opacity = state(brow)[0] * brows_share;
                draws.extend(shares(brow, opacity).map(|share| Draw {
                    layer: brow,
                    kind: DrawKind::BrowOverHair,
                    triangles: fixed.spans[brow].clone(),
                    opacity: opacity * share,
                    tint: tint(brow),
                    clip: Clip::FaceCoverage,
                    by_face: None,
                    neck_fade: false,
                }));
            }
        }
    }
    draws.retain(|d| !d.triangles.is_empty());
    (masks, draws)
}

/// The glints of a pose (`Pose::glints`) as `Renderer::draw` draws them, among the draws `draw_list` made of it: each
/// right after its piece's own draw (each of them, while a switch has it part way), but where something else follows the piece there (`Pose::follow`, drawn by no
/// frame), its piece is not drawn, or it shows less than a draw does at all (`drawLayer`'s 0.004).
pub(crate) fn glints_of(pose: &Pose, draws: &[Draw]) -> Vec<Glint> {
    pose.glints
        .iter()
        .filter(|g| !pose.follow.iter().any(|f| f.host == g.layer && !f.layers.is_empty()))
        .flat_map(|g| {
            draws.iter().enumerate().filter(|(_, d)| d.layer == g.layer && d.kind == DrawKind::Own).filter_map(move |(after, host)| {
                let opacity = g.strength * host.opacity;
                (opacity >= 0.004).then(|| Glint {
                    layer: g.layer,
                    after,
                    corners: g.corners.map(|c| body_point(pose, c)),
                    tint: [g.tint[0] * host.tint[0], g.tint[1] * host.tint[1], g.tint[2] * host.tint[2]],
                    opacity,
                })
            })
        })
        .collect()
}

/// The eye whites' triangles, by layer in layer order: `Mesh::mask_indices` is every eye white's whole grid, as
/// `Mesh::build` adds them, and the same triangles are the layer's own in `Mesh::indices`.
fn eye_white_runs(playback: &crate::package::Playback, mesh: &Mesh) -> Vec<(usize, Vec<Range<u32>>)> {
    playback
        .layers
        .iter()
        .enumerate()
        .filter(|(i, l)| matches!(l.eye(), crate::package::Eye::White(_)) && mesh.spans.get(*i).is_some_and(|s| !s.is_empty()))
        .map(|(i, _)| (i, vec![mesh.spans[i].clone()]))
        .collect()
}

/// A package read for computing frames: her rig, mesh and stage moved by the basic driving (`FigurePlayer`), and what
/// a renderer needs of it.
pub struct FigureCore {
    player: FigurePlayer,
    fixed: Fixed,
    layout: Layout,
    mouth_revision: Option<u64>,
}

/// A driver number's key here, by its name in `docs/driver.json`. Not by the name a version 1 pose wrote it under
/// (`poseV1Key`): the TypeScript player's `set` takes that and moves nothing by it.
pub fn key_named(name: &str) -> Option<Key> {
    KEYS.get(name).copied()
}

/// Every number's name and key.
pub(crate) fn keys() -> impl Iterator<Item = (&'static str, Key)> {
    KEYS.iter().map(|(name, key)| (name.as_str(), *key))
}

/// Every number of `docs/driver.json` by its name, built once (a `Key` is called as a version 1 pose wrote it).
static KEYS: std::sync::LazyLock<std::collections::HashMap<String, Key>> = std::sync::LazyLock::new(|| {
    let manifest: serde_json::Value = serde_json::from_str(include_str!("../../../docs/driver.json")).expect("docs/driver.json is JSON");
    let by_debug: std::collections::HashMap<String, Key> = Key::ALL.iter().map(|k| (format!("{k:?}"), *k)).collect();
    let mut keys = std::collections::HashMap::new();
    for field in manifest["numbers"].as_array().into_iter().flatten() {
        let Some(name) = field["name"].as_str() else { continue };
        let old = field.get("poseV1Key").and_then(|k| k.as_str()).unwrap_or(name);
        if let Some(&key) = by_debug.get(old) {
            keys.insert(name.to_owned(), key);
        }
    }
    keys
});

/// How much of a bust's height may fade at its lower edge (`Layout::bottom_fade`): this crate's renderer's.
pub const BUST_FADE: f32 = 0.12;

/// The longest substep (the TypeScript stage's `MAX_ANIMATION_STEP_SECONDS`).
pub const SUBSTEP: f64 = crate::player::SUBSTEP;

impl FigureCore {
    /// Whether she still keeps her atlas as it came, and has arms bound from it (`[L, R]` modelled).
    #[cfg(test)]
    pub(crate) fn atlas_as_read_kept(&self) -> (bool, [bool; 2]) {
        (self.player.rig().playback.atlas_as_read.is_some(), self.player.stage().modelled.modelled())
    }

    /// Reads a package (`manifest.json`, `atlas.png`) as `Rig::read` does. Her own blinks, sway and look at the pointer
    /// (`autoBlink`, `idleSway`, `followPointer`) start off, for the host to play or to turn on; the other switches
    /// start at their rest.
    pub fn read(manifest: &[u8], atlas_png: &[u8]) -> Result<FigureCore, RigError> {
        let mut driving = BasicDriving::seeded(1);
        for (name, on) in [("autoBlink", false), ("idleSway", false), ("talking", true)] {
            driving.set_switch(name, on);
        }
        let player = FigurePlayer::with_driving(Rig::read(manifest, atlas_png)?, driving)?;
        Ok(FigureCore::around(player))
    }

    /// Reads a package (`manifest.json`, `atlas.png`) and takes it in place of hers (the TypeScript player's
    /// `replaceLivePackage`; `FigurePlayer::swap`), the next frame drawn as the next package's: how she is driven (the
    /// driver and switches as set, her blinks and sway, her clock), the weight her head and body carry and what the
    /// TypeScript stage keeps of her body (`Stage::carry_on`) go on as they were; the rest of her starts at rest on the
    /// next package, as there. Its `layout` is the next package's from here on. On an error she is left as she was.
    pub fn replace(&mut self, manifest: &[u8], atlas_png: &[u8]) -> Result<(), RigError> {
        let next = Prepared::read(manifest, atlas_png)?;
        self.player.swap(next);
        (self.fixed, self.layout) = FigureCore::made_for(&self.player);
        // The next atlas has its own painted mouth, told anew.
        self.mouth_revision = None;
        Ok(())
    }

    fn around(mut player: FigurePlayer) -> FigureCore {
        // (A frame shows no modelled arm: `gesture-arms`.)
        player.answer_modelled_arms(false);
        let (fixed, layout) = FigureCore::made_for(&player);
        FigureCore { player, fixed, layout, mouth_revision: None }
    }

    /// Her frame's fixed parts and layout, made for a player's package.
    fn made_for(player: &FigurePlayer) -> (Fixed, Layout) {
        let (rig, mesh) = (player.rig(), player.mesh());
        let fixed = Fixed::of(rig, mesh);
        let playback = &rig.playback;
        let layout = Layout {
            canvas: [playback.pixel_canvas.width, playback.pixel_canvas.height],
            atlas_width: rig.atlas.width,
            atlas_height: rig.atlas.height,
            atlas: rig.atlas.levels[0].clone(),
            // Shares of all the atlas's rows, as the layout's atlas has them; the mesh's are of those on the GPU.
            uvs: mesh.vertices.iter().map(|v| [v.uv[0], playback.atlas_rows.map_or(v.uv[1], |(height, rows)| (v.uv[1] as f64 * rows as f64 / height as f64) as f32)]).collect(),
            indices: mesh.indices.clone(),
            layers: playback
                .layers
                .iter()
                .enumerate()
                .map(|(i, l)| LayerInfo {
                    name: l.name.clone(),
                    role: l.role.clone(),
                    side: l.side(),
                    vertices: mesh.ranges[i].clone(),
                    triangles: fixed.spans[i].clone(),
                    atlas: [l.atlas.x, l.atlas.y, l.atlas.w, l.atlas.h],
                })
                .collect(),
            neck: playback.neck.as_ref().filter(|n| n.neck < playback.layers.len()).map(|n| {
                let r = playback.layers[n.neck].atlas;
                let mut columns = [[0.0; 2]; 16];
                for (k, c) in columns.iter_mut().enumerate() {
                    *c = [n.contour.bands[2 * k], n.contour.bands[2 * k + 1]];
                }
                NeckFade {
                    layer: n.neck,
                    fade_start: n.fade_start as f32,
                    fade_end: n.fade_end as f32,
                    left: n.contour.left as f32,
                    right: n.contour.right as f32,
                    atlas: [r.x, r.y, r.w, r.h],
                    columns,
                }
            }),
            bottom_fade: playback.anchors.ground_y.is_none().then_some(BUST_FADE),
            crying: [Side::Left, Side::Right].map(|side| {
                playback.layers.iter().position(|l| l.fade.as_deref() == Some("eyeCry") && l.side() == Some(side)).map(|i| {
                    let r = &playback.layers[i].atlas;
                    (i, [r.x, r.y, r.w, r.h])
                })
            }),
            star_size: crate::glint::STAR_SIZE as u32,
            star: crate::glint::star_pixels(crate::glint::STAR_SIZE),
        };
        (fixed, layout)
    }

    pub fn layout(&self) -> &Layout {
        &self.layout
    }

    /// A number as last set, by its `docs/driver.json` name: where she is going (its rest until set). `None` for a
    /// name it has none for.
    pub fn get(&self, name: &str) -> Option<f32> {
        key_named(name).map(|k| self.player.get()[k] as f32)
    }

    /// A number as she has followed it so far (before her head and body's weight), by its name.
    pub fn current(&self, name: &str) -> Option<f32> {
        key_named(name).map(|k| self.player.current()[k] as f32)
    }

    /// Sets a driver number by its `docs/driver.json` name, clamped to its range. False for a name it has none for.
    pub fn set(&mut self, name: &str, value: f32) -> bool {
        self.player.set(name, value)
    }

    /// Every number set back to its rest (the switches stay as set): she eases back there over the next frames.
    pub fn rest(&mut self) {
        self.player.driving_mut().rest();
    }

    /// Sets one of the driver's switches by its `docs/driver.json` name: `breathing` (she breathes at all: off, her head
    /// and body ease to mid-breath and hold), `hairWind` (a breeze stirs her hair), `torsoBreath`, `talking` and
    /// `singing` (while any is on, her breath lifts her body), `physics` (off, her hair, her chest's volume, her soft
    /// parts, her standing body's give and her earrings hold still as she is posed), and the basic driving's own:
    /// `autoBlink` (her own blinks, and one as a long look sets off), `idleSway` (her slow idle sway; standing, her
    /// weight shifting) and `followPointer` (her look following `set_pointer`), all three off at first, and
    /// `thinking`, which moves nothing. `talking` and `singing` move nothing else here: her mouth is the numbers the
    /// host sets. False for any other name.
    pub fn set_switch(&mut self, name: &str, on: bool) -> bool {
        self.player.set_switch(name, on)
    }

    /// The pointer over her canvas, −1…1 across and down it, and whether it is over it: her head and eyes follow it
    /// while `followPointer` is on, and ease back once it leaves.
    pub fn set_pointer(&mut self, x: f64, y: f64, inside: bool) {
        self.player.set_pointer(x, y, inside);
    }

    /// She blinks now, as `autoBlink` blinks (and goes on blinking at her own pace if it is on).
    pub fn blink_now(&mut self) {
        self.player.blink_now();
    }

    /// A blink the host plays: how far each eye is let open now, left and right, 0 shut to 1 (no blink). Her lids, as
    /// they are eased, are opened no further than it, as the TypeScript player lays its own blinks, so a quick blink shuts them
    /// fully and shows her ordinary closed eyes; a lid set with `set("lidL", …)` is a held expression and eases.
    pub fn set_blink(&mut self, left: f32, right: f32) {
        self.player.set_blink(left, right);
    }

    /// Moves her on by `dt` seconds and computes the frame, as the TypeScript player (`FigurePlayer`, its basic driving)
    /// does for a driver set on it. Its clock: at least a millisecond, at most a quarter second caught up (the rest let
    /// go), in even substeps of at most `SUBSTEP`. Each substep the basic driving composes what the host set (her
    /// pointer's pull, her sway, her crying mouth, her silly face's hold on her mouth, her head turned with her torso,
    /// everything within her motion envelope), follows it at its rates and lays her blinks over it, and her head and
    /// body follow that with their weight.
    pub fn step(&mut self, dt: f64) -> Frame {
        let pose = self.step_pose(dt);
        self.frame_of(&pose)
    }

    /// `step`'s pose, for a host that draws it with this crate's `Renderer` (with `positions`), not its frame. (A
    /// painted mouth's block is told anew only by the frames `step` gives: this leaves that as it was.)
    pub fn step_pose(&mut self, dt: f64) -> Pose {
        self.player.tick(dt)
    }

    /// The last frame she was stepped to, as plain data (`FigurePlayer::get_pose`).
    pub fn get_pose(&self) -> Option<FigurePose> {
        self.player.get_pose()
    }

    /// The frame that draws a pose of this package with this crate's renderer (`FigurePlayer::pose_frame`).
    pub fn pose_frame(&self, pose: &FigurePose) -> Option<PoseFrame> {
        self.player.pose_frame(pose)
    }

    /// Makes her, held in a pose, come round whole in `seconds`, for a recording that is to loop (`FigurePlayer::set_loop`).
    pub fn set_loop(&mut self, seconds: Option<f64>) {
        self.player.set_loop(seconds);
    }

    /// For a host that draws her modelled arms as well as her frame (this crate's `Renderer`, with `step_pose`): her
    /// body answers a hand raised on them too, as the TypeScript player's does (`gestureCarry` of every side's raised
    /// gesture, `Anime25DArmVariants.raised`). Off at first (`gesture-arms`).
    pub fn answer_modelled_arms(&mut self, on: bool) {
        self.player.answer_modelled_arms(on);
    }

    /// Her stage.
    #[cfg(test)]
    pub(crate) fn stage(&self) -> &crate::stage::Stage {
        self.player.stage()
    }

    /// Her rig, as read.
    pub fn rig(&self) -> &Rig {
        self.player.rig()
    }

    /// Her mesh, as built.
    pub fn mesh(&self) -> &Mesh {
        self.player.mesh()
    }

    /// Her vertices as the last step left them, before her body's give (`Stage::positions`): what `Renderer::draw`
    /// draws a pose of `step_pose` with.
    pub fn positions(&self) -> &[[f32; 2]] {
        self.player.positions()
    }

    /// The frame of a pose this figure's stage made, with its positions as they stand.
    fn frame_of(&mut self, pose: &Pose) -> Frame {
        let positions = self.player.positions().iter().map(|&p| body_point(pose, p)).collect();
        let (masks, mut draws) = draw_list(&self.fixed, &self.player.rig().playback, self.player.mesh(), pose);
        if let Some(neck) = &self.layout.neck {
            for d in draws.iter_mut().filter(|d| d.layer == neck.layer && neck.fade_end > neck.fade_start) {
                // Not her scalp's redraw, which is the back hair.
                d.neck_fade = !matches!(d.clip, Clip::Crown { .. });
            }
        }
        let atlas_patch =
            pose.mouth.as_ref().filter(|m| Some(m.revision) != self.mouth_revision).map(|m| AtlasPatch { block: m.block, pixels: m.pixels.clone() });
        if let Some(m) = &pose.mouth {
            self.mouth_revision = Some(m.revision);
        }
        let mut missing = Vec::new();
        if !pose.arms.is_empty() || !pose.follow.is_empty() || !pose.worn.is_empty() {
            missing.push("gesture-arms");
        }
        if pose.sticker.is_some() {
            missing.push("thinking-sticker");
        }
        if pose.cry[1] > 0.001 && self.layout.crying.iter().any(Option::is_some) {
            missing.push("tears");
        }
        let cut = |i: usize| self.player.rig().playback.drawing.as_ref().is_some_and(|d| d.clip_of(i).is_some());
        if draws.iter().any(|d| cut(d.layer)) {
            missing.push("layer-clips");
        }
        // Uncut they would lie over her face, many times as large as her mouth: it speaks without them.
        draws.retain(|d| !self.fixed.past_lips[d.layer]);
        let glints = glints_of(pose, &draws);
        Frame { positions, masks, draws, glints, atlas_patch, cry: pose.cry, time: pose.time, missing }
    }
}
