//! Where each vertex goes this frame, before the shader's body bend and breath: her lids,
//! irises, brows and mouth move on the face; then her head carries the head layers, the body
//! follows a little, and the neck blends between the two vertex by vertex so nothing parts.
//! As she turns and nods, each head part goes as its turn key draws it, or on the head ball
//! (`shell`, `turn`) where it has none; the flat carry fades out as the ball comes in.
//! Ported from the Mac (`RigFeatureDeformation`, `RigMouthDeformation`, `RigMouthRuntime`,
//! `RigLayerTransform`, `RigSecondaryDeformation`, `RigNeckFollow`); each step cites its source.

use std::collections::HashMap;

use crate::chest::ChestFrame;
use crate::driver::{Driver, Key};
use crate::keyform::{self, Bound};
use crate::mesh::Mesh;
use crate::own_face::OwnPart;
use crate::own_features::{Covering, OwnFeatures, OwnNow};
use crate::package::{EyeAnchor, Layer, Playback, Side, Span, TurnKey};
use crate::shell::{self, Mode, Rotation};
use crate::torso;
use crate::turn::{self, Feature, HeadTurn, View};

/// How her sticker layers move (`RigExpressionDeformation.Motion`).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Stickers {
    pub anger_mark_offset_y: f32,
    pub anger_mark_rotation: f32,
    pub anger_mark_scale: f32,
    pub lovestruck_face_scale: f32,
    /// How far down the lovestruck drool hangs, at face scale 1.
    pub lovestruck_drool_offset_y: f32,
    pub lovestruck_heart_scale: f32,
    pub maniac: f32,
    pub silly_eye_scale: f32,
    pub silly_iris_offset: [[f32; 2]; 2],
    pub silly_mouth_open: f32,
    /// The maniac's upper lip lifting with each laugh.
    pub maniac_upper_mouth_pulse: f32,
    pub sweat_offset: [f32; 2],
    pub sweat_rotation: f32,
    pub sweat_scale: f32,
}

pub(crate) fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

pub fn smoother(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * x * (x * (x * 6.0 - 15.0) + 10.0)
}

/// What a layer is to the face's own motion.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    /// Eye white, lashes: squashed toward the line the lids close on.
    Lid(Side),
    Iris(Side),
    /// The drawn shut eye.
    EyeClose(Side),
    Brow(Side),
    /// One of her mouths; `speaking` for the open shapes.
    Mouth { speaking: bool, close: bool, maniac: bool },
    /// The crying mouth keeps its own drawing, sobbing.
    MouthCry,
    /// The silly mouth keeps its own drawing, opening and shutting.
    MouthSilly,
    /// A drawn eye for a sticker face (`RigExpressionDeformation`'s dizzy, squeeze and cry
    /// eyes): sized to the eye's box, and a crying eye's tears drift.
    Special(Side, Special),
    /// A sticker that moves as its face is acted out: the anger mark, the sweat, the lovestruck
    /// glow, the hearts in her eyes, the silly eyes and their irises, the maniac's lifted nose.
    Styled(Styled),
    /// The face itself: the jaw drops its lower part.
    Face,
    Neck,
    Plain,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Box2 {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

impl Box2 {
    fn of(layer: &Layer) -> Box2 {
        Box2 { x: layer.x, y: layer.y, w: layer.w, h: layer.h }
    }
    fn center(&self) -> (f32, f32) {
        (self.x + self.w / 2.0, self.y + self.h / 2.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Styled {
    AngerMark,
    Sweat,
    LoveFace,
    Drool,
    Heart(Side),
    SillyEye(Side),
    SillyIris(Side),
    Nose,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Special {
    Dizzy,
    Squeeze,
    Cry,
}

/// An iris's gaze in a keyed head (`RigKeyedGaze`): its eye white's key at the white's middle,
/// left, right, top and bottom, and its own at its middle.
#[derive(Debug, Clone)]
struct Gaze {
    white: keyform::Bound,
    iris: keyform::Bound,
    center: [f32; 2],
    half: [f32; 2],
    rest: [f32; 2],
}

/// How far a full `eyeX` and `eyeY` move an iris at rest, at face scale 1 (`GAZE_REACH_X/Y`).
const REACH: [f32; 2] = [11.0, 6.0];

impl Gaze {
    fn bind(keyforms: &HashMap<String, TurnKey>, layer: &Layer, eye: &EyeAnchor) -> Option<Gaze> {
        let center = [(eye.x0 + eye.x1) / 2.0, (eye.y0 + eye.y1) / 2.0];
        let white = Layer { role: "eyewhite".into(), name: String::new(), ..layer.clone() };
        let points = [center, [eye.x0, center[1]], [eye.x1, center[1]], [center[0], eye.y0], [center[0], eye.y1]];
        Some(Gaze {
            white: keyform::bind(&keyform::key(keyforms, &white)?, &points),
            iris: keyform::bind(&keyform::key(keyforms, layer)?, &[[eye.icx, eye.icy]]),
            center,
            half: [((eye.x1 - eye.x0) / 2.0).max(1.0), ((eye.y1 - eye.y0) / 2.0).max(1.0)],
            rest: [eye.icx, eye.icy],
        })
    }

    /// The iris's move for `eye` (`eyeX`, `eyeY`) at this turn and nod (`keyedGazeShift`): the
    /// drawn look is the key's, the gaze adds to it no further across the white than at rest,
    /// and travels as far as the white is wide this frame. None where a key has no point.
    fn shift(&self, amount: f64, nod: f64, eye: [f32; 2], f: f32) -> Option<[f32; 2]> {
        let keyed = |b: &keyform::Bound, v: usize, p: [f32; 2]| {
            let o = keyform::offset(b, v, amount, nod);
            [p[0] + o[0] as f32, p[1] + o[1] as f32]
        };
        let (c, h) = (self.center, self.half);
        let mid = keyed(&self.white, 0, c);
        let left = keyed(&self.white, 1, [c[0] - h[0], c[1]]);
        let right = keyed(&self.white, 2, [c[0] + h[0], c[1]]);
        let top = keyed(&self.white, 3, [c[0], c[1] - h[1]]);
        let bottom = keyed(&self.white, 4, [c[0], c[1] + h[1]]);
        let iris = keyed(&self.iris, 0, self.rest);
        let size = [((right[0] - left[0]).abs() / (2.0 * h[0])).max(0.05), ((bottom[1] - top[1]).abs() / (2.0 * h[1])).max(0.05)];
        let out: [f32; 2] = std::array::from_fn(|k| {
            let look = (iris[k] - mid[k]) / size[k];
            let reach = REACH[k] * f;
            room(self.rest[k] - c[k], look, eye[k] * reach, reach) * size[k]
        });
        out.iter().all(|v| v.is_finite()).then_some(out)
    }
}

/// The gaze's move along one axis (`RigKeyedGaze.room`): the key's look plus `wanted`, kept
/// within `reach` of the look at rest. The key's own look is never undone; the gaze only cannot
/// push past it.
pub(crate) fn room(rest_look: f32, key_look: f32, wanted: f32, reach: f32) -> f32 {
    wanted.clamp((rest_look - reach - key_look).min(0.0), (rest_look + reach - key_look).max(0.0))
}

#[derive(Debug, Clone)]
struct Part {
    kind: Kind,
    head: bool,
    /// Carried whole, as its middle is (`carried_whole`), not point by point.
    whole: bool,
    /// Only the body's layers follow the head a little; others not at all.
    body: bool,
    /// How far in front of the face plane, 1 on it.
    depth: f32,
    rect: Box2,
    /// Where on the head ball it lies; none below the head.
    mode: Option<Mode>,
    /// Its turn as drawn, vertex by vertex.
    keyform: Option<Bound>,
    /// On a bust, her body's turn as drawn there, in place of her torso's cylinder (`bodyTurnKeyform`).
    body_key: Option<Bound>,
    feature: Option<Feature>,
    /// What her pose corrections move it by at their corners, vertex by vertex.
    corrections: Vec<Correction>,
    /// Painted on the face: it shares the face's relief once the ball is in.
    facial: bool,
    /// Beside the cheek: ears and what hangs from them.
    on_side: bool,
    /// A collar, which holds still under a keyed head and follows her neck as it is cut.
    collar: Option<Collar>,
    /// Her top rises with her breath and moves with her chest.
    topwear: bool,
    /// Each vertex's share of her chest as her rig skins her top to it (`chestWeights`); without one, all of it.
    chest_skin: Option<Vec<f32>>,
    /// Front hair stands off the face less toward its root (`RigHairPhysics.frontParallax`).
    parallax: Option<Vec<f32>>,
    gaze: Option<Gaze>,
    /// An iris's main highlight lifted into a layer of its own (`irides-highlight`, format.md
    /// §5.3.1): it moves on its own, unstretched by the iris's middle.
    highlight: bool,
    /// How the torso's turn takes it (`RigTorso.Mode`); a neck turns with it as `Kind::Neck`.
    torso: Option<TorsoMode>,
    /// The part of her own face it draws, which moves it in place of its eye's or its mouth's motion.
    own: Option<Box<OwnLayer>>,
    /// What closes the eye it is in is her own lids', not a squash toward the line they meet on (`ownLids`).
    own_lids: bool,
}

/// A layer of her own face (`ownFacePart`), and what it takes beside its turn key (`own_turn`).
#[derive(Debug, Clone)]
struct OwnLayer {
    part: OwnPart,
    /// What its key takes on as its eye shuts, turned away.
    shutting: Option<Bound>,
    /// Its key's stretch, for a mouth not at the size it is drawn at.
    stretch: Option<Bound>,
}

/// How a collar follows her neck (`RigSecondaryDeformation.neckAndHead`, `RigCollarMotion`).
#[derive(Debug, Clone, PartialEq)]
enum Collar {
    /// The back of a collar: up its height into the neck's motion, as the neck goes.
    Rear,
    /// The front, which meets the neck where its `contact` was found and follows it there by
    /// `weights` (all of the neck's motion over it, less beside it); else free: its inner upper
    /// part goes a little with her head.
    Front { contact: bool, weights: Option<Vec<f32>> },
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum TorsoMode {
    /// Clothes on the cylinder, point by point.
    Surface,
    /// A sleeve, as one drawing hanging from its anchor.
    Sleeve,
}

/// The mouth materials in the Mac's order.
pub(crate) const CLOSE: usize = 0;
pub(crate) const OPEN: usize = 1;
pub(crate) const MANIAC: usize = 5;
const ROUND: usize = 3;
pub(crate) const MATERIALS: [&str; 6] = ["mouthClose", "mouthOpen", "mouthWide", "mouthRound", "mouthNarrow", "mouthManiac"];

/// What of her rig the face's motion needs, read once.
#[derive(Debug, Clone)]
pub struct Figure {
    parts: Vec<Part>,
    /// Each mouth material's box (the first layer drawn for it).
    mouths: [Option<Box2>; 6],
    /// The face's own tilt, from one eye to the other.
    roll: f32,
    neck_top: f32,
    neck_span: f32,
    high_collar: bool,
    /// Drawn over her open top, her neck's foot fades into its skin and stays with her body; it
    /// goes with her head only above this (`neckFollowBottom`, `liftNeckOverBody`).
    neck_follow_bottom: Option<f32>,
    /// How far the jaw drops at most, in pixels.
    pub(crate) jaw_travel: f32,
    /// The bridges between her drawn mouths (`Playback::mouth_bridges`).
    bridges: Option<[[[f32; 5]; 6]; 6]>,
    /// Her own eyes and mouth, if her package has them.
    own: Option<Box<OwnFeatures>>,
    face: Span,
    mouth_anchor: Option<Span>,
    /// Where both sleeves hang from on the torso's cylinder when her hands touch and move as one
    /// (`linkedArmAnchorX`); else each from its own middle.
    sleeve_x: Option<f32>,
}

impl Figure {
    /// Her hands touch and move as one: both sleeves hang from the middle of the two across
    /// (`linkedArmAnchorX`).
    pub(crate) fn link_sleeves(&mut self, layers: &[crate::package::Layer]) {
        let sleeve = |side: &str| layers.iter().find(|l| l.role == "handwear" && l.side.as_deref() == Some(side));
        if let (Some(l), Some(r)) = (sleeve("L"), sleeve("R")) {
            self.sleeve_x = Some((l.x.min(r.x) + (l.x + l.w).max(r.x + r.w)) / 2.0);
        }
    }

    pub fn new(playback: &Playback, mesh: &Mesh) -> Figure {
        let a = &playback.anchors;
        let features = turn::features(&playback.layers);
        let own = OwnFeatures::bind(playback).map(Box::new);
        let own_face = playback.drawing.as_ref().and_then(|d| d.own_face.as_deref());
        let parts = playback
            .layers
            .iter()
            .zip(&mesh.ranges)
            .zip(features)
            .map(|((layer, range), feature)| {
                let rest = range.clone().map_or(&[][..], |r| &mesh.rest[r]);
                let mut part = part(layer, a);
                part.whole = crate::piece_swing::carried_whole(playback, layer);
                part.feature = feature;
                part.corrections = Correction::bind(&playback.shell_profile, part.mode, layer, rest);
                part.keyform = playback.turn_keyforms.as_ref().and_then(|k| keyform::bind_part(k, layer, rest));
                part.body_key = crate::figure::bust_key(playback, layer, rest);
                // Its lifted highlight looks with it.
                if let (Kind::Iris(side), Some(keyforms)) = (part.kind, &playback.turn_keyforms) {
                    part.gaze = a.eye(side).and_then(|eye| Gaze::bind(keyforms, layer, eye));
                }
                if let (Some(own), Some(face)) = (&own, own_face) {
                    own_part(&mut part, own, face, playback, layer, rest);
                }
                if let (Some(Collar::Front { contact, weights }), Some(neck)) = (&mut part.collar, playback.layers.iter().find(|l| l.role == "neck")) {
                    *contact = playback.collar_contacts.iter().any(|(i, _)| playback.layers.get(*i).is_some_and(|l| std::ptr::eq(l, layer)));
                    *weights = (!playback.neck_spans.is_empty()).then(|| crate::collar::neck_weights(rest, neck, &playback.neck_spans));
                }
                // Her top's share of her chest at each vertex, as her rig skins it (`samplePlaybackChestWeights`).
                if part.topwear {
                    part.chest_skin = playback.chest_weights.as_ref().map(|w| w.sample_all(rest, playback.pixel_canvas.width as f64));
                }
                if layer.role == "front-hair" && !layer.strands.is_empty() {
                    let (top, bottom) = (a.face.y0, a.face.y1);
                    part.parallax = Some(rest.iter().map(|p| front_parallax(p[1], layer, top, bottom)).collect());
                }
                part
            })
            .collect();
        let mut mouths = [None; 6];
        for layer in &playback.layers {
            if let Some(i) = layer.fade.as_deref().and_then(|f| MATERIALS.iter().position(|m| *m == f)) {
                mouths[i].get_or_insert(Box2::of(layer));
            }
        }
        let roll = match (&a.eye_l, &a.eye_r) {
            // eyeL is drawn on the image's right: from the image-left eye to the image-right one.
            (Some(l), Some(r)) => {
                let (from, to) = if l.icx <= r.icx { (l, r) } else { (r, l) };
                (to.icy - from.icy).atan2(to.icx - from.icx)
            }
            _ => 0.0,
        };
        let f = a.face_scale;
        let top = (a.neck_top.unwrap_or(a.face.y1)).max(a.face.y1 + 5.0 * f).min(a.neck_bottom - 1.0);
        let face_h = a.face.height();
        // How far her jaw drops by her open mouths' heights as drawn (`RigJawMotion.travel`): their
        // outlines as measured, else their layers'.
        let outline = |material: &str| playback.mouth_profile.as_ref().filter(|p| !p.silhouettes.is_empty()).map(|p| p.silhouettes.iter().find(|s| s.material == material).map_or(0.0, |s| s.height as f32));
        let open_h = outline("mouthOpen").unwrap_or_else(|| mouths[OPEN].map_or(0.0, |b| b.h));
        let round_h = outline("mouthRound").unwrap_or_else(|| mouths[ROUND].map_or(0.0, |b| b.h));
        let jaw_travel = (open_h.max(round_h * 0.88) * 0.08).clamp(0.011 * face_h, 0.019 * face_h);
        if let Some((boxes, count)) = own.as_ref().and_then(|own| own.mouth_boxes()) {
            for (mouth, b) in mouths[OPEN..].iter_mut().zip(boxes).take(count) {
                let [x, y, w, h] = b.map(|v| v as f32);
                *mouth = Some(Box2 { x, y, w, h });
            }
        }
        Figure {
            sleeve_x: None,
            parts,
            mouths,
            roll,
            neck_top: top,
            neck_span: (a.neck_bottom - top).max(1.0),
            high_collar: playback.layers.iter().any(|l| l.role == "collar-front" || l.role == "collar-back"),
            neck_follow_bottom: playback.neck.as_ref().and_then(|n| {
                let neck = &playback.layers[n.neck];
                let follow_top = a.neck_bottom - (a.neck_bottom - a.neck_top.unwrap_or(a.face.y1).max(a.face.y1)).max(1.0);
                let fade_top = neck.y + n.fade_start as f32 * neck.h;
                // Over at least a third of its follow span.
                (fade_top < a.neck_bottom).then(|| fade_top.max(follow_top + (a.neck_bottom - follow_top) / 3.0))
            }),
            jaw_travel,
            bridges: playback.mouth_bridges(),
            own,
            face: a.face,
            mouth_anchor: a.mouth,
        }
    }
}

/// Binds what `layer` is to her own face: a part of it, or the iris of one of its eyes.
fn own_part(part: &mut Part, own: &OwnFeatures, face: &crate::own_face::OwnFace, playback: &Playback, layer: &Layer, rest: &[[f32; 2]]) {
    let keyforms = playback.turn_keyforms.as_ref();
    if let Some(drawn) = face.part(&layer.name).filter(|drawn| !matches!(drawn, OwnPart::Eye(side, _) if !own.has_eye(*side))) {
        part.keyform = keyforms.and_then(|k| crate::own_turn::bind(k, layer, rest, drawn, face));
        part.own = Some(Box::new(OwnLayer {
            part: drawn,
            shutting: keyforms.and_then(|k| crate::own_turn::bind_shutting(k, layer, rest, drawn, face)),
            stretch: keyforms.and_then(|k| crate::own_turn::bind_stretch(k, layer, rest, drawn, face)),
        }));
        return;
    }
    // What is drawn in an own eye: the iris it goes with, whose highlight is a layer of its own.
    let Kind::Iris(side) = part.kind else { return };
    let (true, Some(eye)) = (own.has_eye(side), playback.anchors.eye(side)) else { return };
    let Some(iris) = playback.layers.iter().find(|l| l.side() == Some(side) && l.role == "irides" && !is_iris_highlight(l)) else { return };
    part.own_lids = true;
    let Some(keyforms) = keyforms else { return };
    part.keyform = crate::own_turn::bind_iris(keyforms, layer, iris, eye, rest);
    if let Some(gaze) = &mut part.gaze {
        let named = Layer { name: iris.name.clone(), ..layer.clone() };
        if let Some(middle) = crate::own_turn::bind_iris(keyforms, &named, iris, eye, &[[eye.icx, eye.icy]]) {
            gaze.iris = middle;
        }
    }
}

fn part(layer: &Layer, anchors: &crate::package::Anchors) -> Part {
    let fade = layer.fade.as_deref();
    // The side of hers it is on, if she has that eye: without it, it moves as no part of an eye.
    let eye = layer.side().filter(|s| anchors.eye(*s).is_some());
    let kind = match (layer.role.as_str(), fade, eye) {
        ("eye-close" | "eye-close2", _, Some(s)) => Kind::EyeClose(s),
        ("irides", Some("eyeOpen"), Some(s)) => Kind::Iris(s),
        (_, Some("eyeOpen"), Some(s)) => Kind::Lid(s),
        // A brow needs no eye under it, and one of neither side goes as the right one.
        ("eyebrow", _, _) => Kind::Brow(layer.side().unwrap_or(Side::Right)),
        ("eye-dizzy" | "eye_dizzy", _, Some(s)) | (_, Some("eyeDizzy"), Some(s)) => Kind::Special(s, Special::Dizzy),
        ("eye-squeeze" | "eye_squeeze", _, Some(s)) | (_, Some("eyeSqueeze"), Some(s)) => Kind::Special(s, Special::Squeeze),
        ("eye-cry" | "eye_cry", _, Some(s)) | (_, Some("eyeCry"), Some(s)) => Kind::Special(s, Special::Cry),
        ("iris-silly", Some("eyeSilly"), Some(s)) => Kind::Styled(Styled::SillyIris(s)),
        (_, Some("eyeSilly"), Some(s)) => Kind::Styled(Styled::SillyEye(s)),
        (_, Some("lovestruckHeart"), Some(s)) => Kind::Styled(Styled::Heart(s)),
        (_, Some("lovestruckFace"), _) => Kind::Styled(Styled::LoveFace),
        (_, Some("lovestruckDrool"), _) => Kind::Styled(Styled::Drool),
        (_, Some("angerMark"), _) => Kind::Styled(Styled::AngerMark),
        (_, Some("speechlessSweat"), _) => Kind::Styled(Styled::Sweat),
        ("nose", _, _) => Kind::Styled(Styled::Nose),
        (_, Some("mouthSilly"), _) => Kind::MouthSilly,
        (_, Some(f), _) if MATERIALS.contains(&f) => Kind::Mouth {
            speaking: matches!(f, "mouthOpen" | "mouthWide" | "mouthRound" | "mouthNarrow"),
            close: f == "mouthClose",
            maniac: f == "mouthManiac",
        },
        (_, Some("mouthCry"), _) => Kind::MouthCry,
        ("face", _, _) => Kind::Face,
        ("neck", _, _) => Kind::Neck,
        _ => Kind::Plain,
    };
    let role = layer.role.as_str();
    let facial = layer.head()
        && (FACE_ROLES.contains(&role) || role.starts_with("mouth-") || role.starts_with("eye-"));
    Part {
        kind,
        head: layer.head(),
        whole: false,
        body: layer.group.as_deref() == Some("body"),
        depth: layer.depth,
        rect: Box2::of(layer),
        mode: Mode::for_layer(layer.group.as_deref(), role),
        keyform: None,
        body_key: None,
        feature: None,
        corrections: Vec::new(),
        facial,
        on_side: role == "ears" || role == "earwear",
        collar: match role {
            "collar-back" => Some(Collar::Rear),
            "collar-front" => Some(Collar::Front { contact: false, weights: None }),
            _ => None,
        },
        topwear: role == "topwear",
        chest_skin: None,
        parallax: None,
        gaze: None,
        highlight: matches!(kind, Kind::Iris(_)) && is_iris_highlight(layer),
        torso: match (layer.group.as_deref(), role) {
            (Some("body"), "topwear" | "bottomwear" | "collar-front" | "collar-back") => Some(TorsoMode::Surface),
            (Some("body"), "handwear") => Some(TorsoMode::Sleeve),
            _ => None,
        },
        own: None,
        own_lids: false,
    }
}

/// An iris's main highlight in a layer of its own (`isAnime25DIrisHighlight`): role `irides`, named
/// `irides-highlight` (with any side or number after).
pub(crate) fn is_iris_highlight(layer: &Layer) -> bool {
    layer.role == "irides" && crate::semantics::parts(&crate::semantics::canonical(&layer.name)).0 == "irides-highlight"
}

/// How far a drawn eye has taken hers (eyeTakeover.ts): the largest of them. The silly eyes give
/// way to a maniac face, which keeps her own eyes, so they take hers only as far as it lets them.
pub(crate) fn eye_takeover(d: &Driver) -> f32 {
    let share = |v: f32| if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.0 };
    share(d[Key::eyeDizzy] as f32).max(share(d[Key::eyeCry] as f32)).max(share(d[Key::eyeSqueeze] as f32)).max(share(d[Key::silly] as f32) * (1.0 - smooth(share(d[Key::maniac] as f32))))
}

/// By this share of a drawn eye's coming her own eye is shut; the drawn one comes in over the
/// short span after (a swap, not a fade: two half-seen pairs of eyes read as a double exposure).
const TAKEOVER_SHUT_BY: f32 = 0.4;
const TAKEOVER_REVEAL_OVER: f32 = 0.12;

/// How open her own eye may be at `takeover`: shut before anything else is shown.
pub(crate) fn eye_takeover_open_limit(takeover: f32) -> f32 {
    1.0 - smooth(takeover / TAKEOVER_SHUT_BY)
}

/// How much of a drawn eye at `amount` is shown: only once her own is shut.
pub(crate) fn eye_takeover_shown(amount: f32) -> f32 {
    smooth((amount - TAKEOVER_SHUT_BY) / TAKEOVER_REVEAL_OVER)
}

/// One pose correction bound to a part (`RigPoseCorrection.Binding`): its corner's axes and
/// where it aims each, and what it moves each vertex by there.
#[derive(Debug, Clone)]
struct Correction {
    axes: Vec<(Key, f64)>,
    offsets: Vec<[f32; 2]>,
}

impl Correction {
    /// `RigPoseCorrection.bind`: the corrections on `mode`'s surface that move any of `rest`; none
    /// for a layer held rigid on its host.
    fn bind(profile: &crate::package::ShellProfile, mode: Option<Mode>, layer: &Layer, rest: &[[f32; 2]]) -> Vec<Correction> {
        use crate::package::Surface;
        let rigid = crate::attach::rigid(layer);
        let surface = match mode {
            Some(Mode::Head) => Surface::Head,
            Some(Mode::FrontHair) => Surface::FrontHair,
            Some(Mode::BackHair) => Surface::BackHair,
            None => return Vec::new(),
        };
        let head = &profile.head;
        let mut bound = Vec::new();
        for c in profile.pose_corrections.iter().flatten().filter(|c| c.surface == surface && !rigid) {
            let offsets: Vec<[f32; 2]> = rest
                .iter()
                .map(|p| {
                    let (x, y) = ((p[0] as f64 - head.center_x) / head.radius_x, (p[1] as f64 - head.center_y) / head.radius_y);
                    let mut o = [0f32; 2];
                    for patch in &c.patches {
                        let r = ((x - patch.x) / patch.radius_x).hypot((y - patch.y) / patch.radius_y);
                        if r < 1.0 {
                            // `poseCorrectionInfluence`: a C2 brush, flat at its rim.
                            let influence = (1.0 - r).powi(4) * (1.0 + 4.0 * r);
                            o[0] = (o[0] as f64 + patch.dx * head.radius_x * influence) as f32;
                            o[1] = (o[1] as f64 + patch.dy * head.radius_y * influence) as f32;
                        }
                    }
                    o
                })
                .collect();
            if offsets.iter().any(|o| *o != [0.0, 0.0]) {
                let axes = crate::package::CORRECTION_AXES
                    .iter()
                    .zip([Key::angleX, Key::angleY, Key::eyeOpenL, Key::eyeOpenR, Key::mouthOpen])
                    .filter_map(|(name, key)| c.at.get(*name).map(|&at| (key, at)))
                    .collect();
                bound.push(Correction { axes, offsets });
            }
        }
        bound
    }

    /// `poseCorrectionWeight`: how much of its corner `d` holds, each axis eased in on its way.
    fn weight(&self, d: &Driver) -> f64 {
        self.axes
            .iter()
            .map(|&(key, at)| {
                let value = match key {
                    Key::eyeOpenL | Key::eyeOpenR => 1.0 - d[key],
                    _ => d[key],
                };
                crate::shell::smooth(value / at)
            })
            .product()
    }
}

/// Painted features share the face's relief (`usesFaceSurface`).
const FACE_ROLES: [&str; 13] = [
    "face",
    "facedetail",
    "nose",
    "eyewhite",
    "eyelash",
    "eyebrow",
    "irides",
    "iris-silly",
    "lovestruck-heart",
    "lovestruck-face-effect",
    "lovestruck-drool",
    "maniac-eye-shadow",
    "maniac-mouth-shadow",
];

/// `RigHairPhysics.frontParallax`: a bang reaching well below the face stands off it fully only
/// from about halfway down. Worked out in double and kept in single, as `frontHairUpperParallaxScale`.
fn front_parallax(y: f32, layer: &Layer, face_top: f32, face_bottom: f32) -> f32 {
    let (y, top, h, face_top, face_bottom) = (y as f64, layer.y as f64, layer.h as f64, face_top as f64, face_bottom as f64);
    let progress = ((y - top) / h.max(1.0)).clamp(0.0, 1.0);
    let release = shell::smooth((progress - 0.45) / (0.75 - 0.45));
    let scale = 0.2 + (1.0 - 0.2) * release;
    let tail = (top + h - face_bottom).max(0.0) / (face_bottom - face_top).max(1.0);
    (1.0 - shell::smooth((tail - 0.2) / (0.45 - 0.2)) * (1.0 - scale)) as f32
}

/// The mouth's continuous shape this frame (`RigMouthRuntime` 46–84): a box blended from the
/// drawn mouths by how open and which shape, the open part dropping from the shut lips.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MouthShape {
    pub open_mix: f32,
    center_x: f32,
    center_y: f32,
    pub(crate) width: f32,
    height: f32,
    open_center_y: f32,
    open_height: f32,
    pub(crate) wide: f32,
    pub(crate) round: f32,
    pub(crate) narrow: f32,
}

impl MouthShape {
    /// Its middle, its size, what is open of it (the middle's y and the height), and how wide, round and narrow.
    #[cfg(test)]
    pub(crate) fn numbers(&self) -> [f32; 9] {
        [self.center_x, self.center_y, self.width, self.height, self.open_center_y, self.open_height, self.wide, self.round, self.narrow]
    }

    /// Takes `share` of a mouth in the box `[x, y, w, h]` (`readOwnMouth`).
    pub(crate) fn take(&mut self, [x, y, w, h]: [f64; 4], share: f32) {
        let mix = |own: &mut f32, to: f64| *own += (to as f32 - *own) * share;
        mix(&mut self.center_x, x + w / 2.0);
        mix(&mut self.width, w);
        mix(&mut self.center_y, y + h / 2.0);
        mix(&mut self.height, h);
        mix(&mut self.open_center_y, y + h / 2.0);
        mix(&mut self.open_height, h);
    }
}

/// What a drawing of a mouth at `amount` leaves of those under it: it covers them by its second half.
pub(crate) fn covered(amount: f32) -> f32 {
    1.0 - smooth(amount * 2.0 - 1.0)
}

/// Parted this far, the open drawing has come in whole, as wide as the shape it speaks: shut, the lips are as drawn.
pub(crate) const PARTED_BY: f32 = 0.08;

pub fn open_mix(d: &Driver) -> f32 {
    let ease = d[Key::mouthEase] as f32;
    smooth((d[Key::mouthOpen] as f32 - (0.02 + ease * 0.08)) / (0.53 + ease * 0.17)) * (1.0 - smooth(d[Key::mouthSeal] as f32))
}

/// How strongly each drawn mouth is called for (`RigMouthTransition.scores`), in `MOUTHS` order.
pub(crate) fn mouth_scores(d: &Driver) -> [f32; 6] {
    scores_under(d, d[Key::maniac] as f32)
}

/// The same were her maniac's mouth called for by `maniac`.
fn scores_under(d: &Driver, maniac: f32) -> [f32; 6] {
    let presence = smoother(((d[Key::mouthOpen] as f32).clamp(0.0, 1.0) - 0.035) / (0.14 + (d[Key::mouthEase] as f32).clamp(0.0, 1.0) * 0.04)) * (1.0 - smoother((d[Key::mouthSeal] as f32).clamp(0.0, 1.0)));
    let unit = |k: Key| (d[k] as f32).clamp(0.0, 1.0);
    let total = unit(Key::mouthWide) + unit(Key::mouthRound) + unit(Key::mouthNarrow);
    let k = if total > 1.0 { 1.0 / total } else { 1.0 };
    let (w, r, n) = (unit(Key::mouthWide) * k, unit(Key::mouthRound) * k, unit(Key::mouthNarrow) * k);
    let ordinary = (1.0 - w - r - n).max(0.0);
    let maniac = smoother(maniac.clamp(0.0, 1.0));
    let regular = 1.0 - maniac;
    [(1.0 - presence) * regular, presence * ordinary * regular, presence * w * regular, presence * r * regular, presence * n * regular, maniac]
}

/// The mouth called for most: of two called for alike, the first.
pub(crate) fn strongest(scores: &[f32; 6]) -> usize {
    (1..scores.len()).fold(CLOSE, |best, i| if scores[i] > scores[best] { i } else { best })
}

/// Her mouth under the maniac's: the one called for most were that not called for (`regularMouthMaterial`).
pub(crate) fn regular_mouth(d: &Driver) -> usize {
    strongest(&scores_under(d, 0.0))
}

/// How much each shape the open mouth takes: `(open, wide, round, narrow)`, summing to 1.
pub(crate) fn shape_shares(d: &Driver) -> [f32; 4] {
    let (w, r, n) = ((d[Key::mouthWide] as f32).max(0.0), (d[Key::mouthRound] as f32).max(0.0), (d[Key::mouthNarrow] as f32).max(0.0));
    let sum = w + r + n;
    let k = if sum > 1.0 { 1.0 / sum } else { 1.0 };
    let art = 1.0 - smooth(d[Key::mouthSeal] as f32);
    let (w, r, n) = (w * k * art, r * k * art, n * k * art);
    [(1.0 - w - r - n).max(0.0), w, r, n]
}

impl Figure {
    /// Where her mouth is and how open, wide, round and narrow, from the mouths drawn for her: one she was not drawn
    /// takes no part, and without any it is where her package says her mouth is (none, should it not).
    pub fn mouth(&self, d: &Driver) -> Option<MouthShape> {
        let open_mix = open_mix(d);
        let [o, w, r, n] = shape_shares(d);
        let maniac = smooth(d[Key::maniac] as f32);
        let regular = 1.0 - maniac;
        let down = [(1.0 - open_mix) * regular, open_mix * o * regular, open_mix * w * regular, open_mix * r * regular, open_mix * n * regular, maniac];
        // Across, a shape is as drawn once the lips have parted, however little the jaw opens: a small "u" is as round as a
        // large "o", not a slit as wide as shut lips. Only what no shape has claimed goes on widening with the opening.
        let taken = open_mix.max(smooth(open_mix / PARTED_BY));
        let shaped: f32 = [w, r, n].iter().zip(&self.mouths[OPEN + 1..MANIAC]).filter(|(_, b)| b.is_some()).map(|(share, _)| share).sum();
        let along = [((1.0 - open_mix) * (1.0 - shaped).max(0.0) + (1.0 - taken) * shaped) * regular, open_mix * o * regular, taken * w * regular, taken * r * regular, taken * n * regular, maniac];
        let open_mix = open_mix.max(maniac);
        let (mut total, mut across, mut cx, mut cy, mut wide_sum, mut high_sum) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
        for ((down, along), b) in down.into_iter().zip(along).zip(&self.mouths).filter_map(|(weights, b)| Some((weights, (*b)?))) {
            let (x, y) = b.center();
            if down > 0.0 {
                total += down;
                cy += y * down;
                high_sum += b.h * down;
            }
            if along > 0.0 {
                across += along;
                cx += x * along;
                wide_sum += b.w * along;
            }
        }
        let (mut center_x, mut center_y, mut width, mut height, mut open_center_y, mut open_height);
        if total <= 0.0 {
            let at = self.mouth_anchor?;
            (center_x, center_y) = at.center();
            (width, height) = ((at.x1 - at.x0).max(1.0), at.height().max(1.0));
            (open_center_y, open_height) = (center_y, height);
        } else {
            (center_x, center_y, width, height) = (cx / across, cy / total, (wide_sum / across).max(1.0), (high_sum / total).max(1.0));
            (open_center_y, open_height) = (center_y, height);
            if let Some(close) = self.mouths[CLOSE] {
                if open_mix > 0.0 {
                    // The top stays near the shut lip (the maniac's goes up with it); the bottom drops.
                    let (top, bottom) = (center_y - height / 2.0, center_y + height / 2.0);
                    let anchored = close.y + (top - close.y) * (0.32 + maniac * 0.68);
                    let released = (close.y + close.h) + (bottom - (close.y + close.h)) * (0.88 + maniac * 0.12);
                    center_y = (anchored + released) / 2.0;
                    height = (released - anchored).max(1.0);
                }
                let slit = (close.h * 0.2).max(1.0);
                let parted_top = close.y + (close.h - slit) / 2.0;
                open_height = slit + (height - slit) * open_mix;
                open_center_y = parted_top + (center_y - height / 2.0 - parted_top) * open_mix + open_height / 2.0;
            }
            // The maniac's grin stays within her face: no wider than half of it, no lower than her chin.
            if maniac > 0.0 {
                let (fw, fh) = ((self.face.x1 - self.face.x0).max(1.0), self.face.height().max(1.0));
                let mouth_cy = self.mouth_anchor.map_or(center_y, |m| m.center().1);
                let room = (self.face.y1 - mouth_cy - (fh * 0.01).max(2.0)).max(1.0);
                width += (width.min(fw * 0.54) - width) * maniac;
                height += (height.min((room / 0.44).max(1.0)) - height) * maniac;
                center_y += (center_y.min(mouth_cy) - center_y) * maniac;
            }
        }
        let (mut wide, mut round, mut narrow) = (w, r, n);
        // Between two mouths at an even balance, bridged as the profile measured (`applyBridge`).
        if let Some(table) = &self.bridges {
            let scores = mouth_scores(d);
            let mut order: Vec<usize> = (0..6).collect();
            order.sort_by(|a, b| scores[*b].total_cmp(&scores[*a]));
            let (first, second) = (scores[order[0]], scores[order[1]]);
            let sum = first + second;
            let balance = if sum > 1e-5 { 1.0 - (first - second).abs() / sum } else { 0.0 };
            let bridge = smoother((balance - 0.28) / 0.72);
            let [cw, ch, neutral, ox, oy] = table[order[0]][order[1]];
            width = (width * (1.0 - (1.0 - cw) * bridge)).max(1.0);
            let hs = 1.0 - (1.0 - ch) * bridge;
            height = (height * hs).max(1.0);
            open_height = (open_height * hs).max(1.0);
            center_x += ox * bridge;
            center_y += oy * bridge;
            open_center_y += oy * bridge;
            let kept = 1.0 - neutral * bridge;
            (wide, round, narrow) = (wide * kept, round * kept, narrow * kept);
        }
        Some(MouthShape { open_mix, center_x, center_y, width, height, open_center_y, open_height, wide, round, narrow })
    }
}

/// Her breath, as the head and body bob with it (`RigPrimaryMotion` 9–13), in pixels before the
/// face scale: `(body, head)`; `weight` of its swing about mid-breath (`breathWeight`).
pub fn breath(t: f64, weight: f64) -> (f64, f64) {
    let body = 0.5 + crate::chest::breath_residual(t) * weight;
    let head = 0.5 + 0.5 * ((t * std::f64::consts::PI * 2.0) / 3.4 - 0.6).sin() * weight;
    (body * 2.0, head * 1.6)
}

/// How far a crying eye's tears have drifted and run (`RigCryMotion.tears`), in canvas pixels.
fn tears(t: f64, side: Side, intensity: f32, face_scale: f32) -> [f32; 2] {
    let phase = if side == Side::Left { 0.35 } else { 2.05 };
    let flow = (1.8 + (t * 2.15 + phase).sin() * 0.75 + (t * 0.83 + phase * 1.7).sin() * 0.35) as f32;
    let drift = ((t * 1.27 + phase).sin() + (t * 0.61 + phase * 1.4).sin() * 0.35) as f32;
    let amount = intensity.clamp(0.0, 1.0) * face_scale.max(0.0);
    [drift * 0.45 * amount, flow * amount]
}

/// The head's roll for `angleZ` (`RigBodyPose.headRoll`): 0.15 rad per unit in everyday motion,
/// curving up to 0.42 rad (about 24°) only for a directed tilt; in double, as `headRollRadians`.
pub fn head_roll(angle_z: f64) -> f64 {
    let amount = angle_z.abs();
    let past = ((amount.min(1.0) - 0.45) / (1.0 - 0.45)).max(0.0);
    angle_z.signum() * (amount * 0.15 + past * past * (0.42 - 0.15))
}

/// The `angleZ` that rolls the head by `radians` (`RigBodyPose.angleZ(forHeadRoll:)`).
pub fn angle_z_for_roll(radians: f32) -> f32 {
    let roll = radians.abs().min(0.42);
    let knee = 0.45 * 0.15;
    if roll <= knee {
        return radians.signum() * roll / 0.15;
    }
    let (linear, curve) = (0.55 * 0.15, 0.42 - 0.15);
    let past = (-linear + (linear * linear + 4.0 * curve * (roll - knee)).sqrt()) / (2.0 * curve);
    radians.signum() * (0.45 + 0.55 * past)
}

/// Where a point `depth` in front of the face plane goes as her head moves, before the body's
/// roll and breath (`RigHeadWorldPose.project`): rolled about the neck, carried flat with the
/// head, lifted by its breath and carried across with her neck's foot (`neck_offset`). Through
/// the head's transform as the GPU keeps it, in single (`writeHeadWorldTransform`), worked in
/// double (`headWorldPoint`).
pub fn head_point(playback: &Playback, d: &Driver, (t, weight): (f64, f64), p: [f32; 2], depth: f64, head_offset: f32, neck_offset: f64) -> [f64; 2] {
    let a = &playback.anchors;
    let f = a.face_scale as f64;
    let [nx, ny] = [a.neck_pivot.x as f64, a.neck_pivot.y as f64];
    let (ax, ay) = (d[Key::angleX], d[Key::angleY]);
    let (sine, cosine) = head_roll(d[Key::angleZ]).sin_cos();
    let (mut m0, mut m1, mut m3, mut m4) = (1.0 + (cosine - 1.0), sine, -sine, 1.0 + (cosine - 1.0));
    let (mut tx, mut ty) = (nx - cosine * nx + sine * ny, ny - sine * nx - cosine * ny);
    let shear = f * ax * 0.028;
    m0 -= shear * m1;
    m3 -= shear * m4;
    tx += f * ax * (14.0 + 40.0 * depth + ny * 0.028) - shear * ty;
    let scale = 1.0 - f * ay * depth * 0.05;
    m1 *= scale;
    m4 *= scale;
    ty = ty * scale + f * (-ay * (9.0 + 30.0 * depth) + ay * depth * a.face.center().1 as f64 * 0.05);
    ty += head_offset as f64 * a.face_scale as f64 - breath(t, weight).1 * f;
    let [m0, m1, m3, m4, ty] = [m0, m1, m3, m4, ty].map(|v| v as f32 as f64);
    let tx = (tx as f32 as f64 + neck_offset) as f32 as f64;
    let [x, y] = [p[0] as f64, p[1] as f64];
    [m0 * x + m3 * y + tx, m1 * x + m4 * y + ty]
}

fn rotate(p: [f32; 2], about: [f32; 2], angle: f32) -> [f32; 2] {
    if angle == 0.0 {
        return p;
    }
    turn_by(p, about, angle.sin_cos())
}

/// `rotate` by an angle's `(sin, cos)`.
fn turn_by(p: [f32; 2], about: [f32; 2], (s, c): (f32, f32)) -> [f32; 2] {
    let (x, y) = (p[0] - about[0], p[1] - about[1]);
    [about[0] + x * c - y * s, about[1] + x * s + y * c]
}

/// Everything a frame's deformation reads.
pub struct FaceFrame<'a> {
    pub driver: &'a Driver,
    pub mouth: Option<MouthShape>,
    /// The jaw, 0 shut to 1 at its travel, a little past either as it springs (it only drops,
    /// never narrows, above 0: `jawDrop` and `jawOpen`).
    pub jaw: f32,
    /// Seconds on her clock.
    pub t: f64,
    /// How much of her breath comes through, 0 (held at mid-breath) to 1 (`breathWeight`).
    pub breath: f64,
    /// The head ball, turned for this frame.
    pub turn: &'a HeadTurn,
    /// How far the ball has come in since she appeared, 0 to 1.
    pub activation: f64,
    /// How her sticker faces' drawings move. None, as the basic driving has it
    /// (`stickerFaceMotion` null): each is drawn as it is.
    pub stickers: Option<&'a Stickers>,
    /// How far their pulses bob her head (canvas pixels at face scale 1): 0 without sticker motion.
    pub head_offset: f32,
    /// How her irises give (`IrisRebound`): `[x, y]` scale (1 at rest), how much more their middle
    /// swells, their highlight's move (half the eye's width) and scale.
    pub iris: IrisFrame,
    /// Her torso's turn, radians toward +x (`Torso`).
    pub torso: f64,
    /// Her chest's motion and breath under her top, if her rig measured her chest.
    pub chest: Option<ChestFrame>,
    /// How her head and sleeves give as they are carried (`RigSoftBodyMotion`), once stepped.
    pub(crate) volumes: Option<&'a crate::volume::Volumes>,
    /// A standing figure's body: her limbs' columns and her directed turn as her hips and arms come
    /// after her chest (`figureColumns`, `figureTurn`).
    pub(crate) body: Option<&'a crate::figure::Body>,
    /// Her own eyes and mouth as they are this frame (`Figure::own_now`), if she has them.
    pub(crate) own: Option<&'a OwnNow>,
}

/// How the iris wobbles this frame (`Anime25DIrisReboundFrame`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct IrisFrame {
    pub scale: [f32; 2],
    pub swell: f32,
    pub highlight: [f32; 2],
    pub highlight_scale: f32,
}

impl Default for IrisFrame {
    fn default() -> IrisFrame {
        IrisFrame { scale: [1.0; 2], swell: 0.0, highlight: [0.0; 2], highlight_scale: 1.0 }
    }
}

impl Figure {
    /// Each layer's colour multiple as its turn key holds it (a turned neck in shadow), `[r, g, b, 1]`.
    pub fn tints(&self, turn: &HeadTurn) -> Vec<[f32; 4]> {
        self.parts
            .iter()
            .map(|part| {
                let [r, g, b] = part.keyform.as_ref().map_or([1.0; 3], |k| keyform::multiply(k, turn.amount, turn.nod_amount));
                [r, g, b, 1.0]
            })
            .collect()
    }

    /// Whether `layer` is coloured by its keys (`frameMultiply`).
    pub(crate) fn tinted(&self, layer: usize) -> bool {
        self.parts[layer].keyform.as_ref().is_some_and(keyform::tints)
    }
}

impl Figure {
    /// Her own eyes and mouth as `d` has them, if she has them (`poseOwnFace`); `mouth` then holds a laughing one's place
    /// and size.
    pub(crate) fn own_now(&self, d: &Driver, mouth: Option<&mut MouthShape>, covering: &Covering, jaw: f32, t: f64) -> Option<Box<OwnNow>> {
        Some(Box::new(self.own.as_ref()?.pose(d, mouth, covering, f64::from(jaw * self.jaw_travel), t)))
    }

    /// Puts how much shows of each layer of her own face in place of what its fade has of it.
    pub(crate) fn own_opacities(&self, now: Option<&OwnNow>, covering: &Covering, shown: &mut [[f32; 4]]) {
        let (Some(own), Some(now)) = (&self.own, now) else { return };
        for (part, shown) in self.parts.iter().zip(shown) {
            if let Some(layer) = &part.own {
                shown[0] = own.opacity(now, layer.part, covering).clamp(0.0, 1.0);
            }
        }
    }
}

impl Figure {
    /// Each vertex's share of her chest as her rig skins `layer` to it, if it is her top and she has the weights.
    #[cfg(test)]
    pub(crate) fn chest_skin(&self, layer: usize) -> Option<&[f32]> {
        self.parts[layer].chest_skin.as_deref()
    }

    /// Writes every vertex's position for `frame` into `out`, from `mesh.rest`; with `only`, just
    /// those layers', the rest left as drawn. With `exact`, her head's vertices also as worked out
    /// in double, before `out` rounds them (`deformLayerVertices`' point before `Math.fround`).
    pub fn deform(&self, playback: &Playback, mesh: &Mesh, frame: &FaceFrame, only: Option<&[usize]>, out: &mut Vec<[f32; 2]>, mut exact: Option<&mut Vec<[f64; 2]>>) {
        out.clear();
        out.extend_from_slice(&mesh.rest);
        if let Some(exact) = exact.as_deref_mut() {
            exact.clear();
            exact.extend(mesh.rest.iter().map(|p| p.map(f64::from)));
        }
        let c = self.ctx(playback, frame);
        let (a, d, f, turn) = (c.a, c.d, c.f, c.turn);
        let (jaw_drop, face_h) = (c.jaw_drop, c.face_h);

        let volumes = frame.volumes.filter(|v| v.moving());
        for (layer, (part, range)) in self.parts.iter().zip(&mesh.ranges).enumerate() {
            let Some(range) = range.clone() else { continue };
            // A neck drawn through her collar's opening: its own grid stays as it rests, the opening moving instead
            // (below).
            if only.is_some_and(|only| !only.contains(&layer)) || mesh.clipped(layer) {
                continue;
            }
            let rest = &mesh.rest[range.clone()];
            let start = range.start;
            let points = &mut out[range];
            let mut given: Vec<[f64; 2]> = Vec::new();
            match part.kind {
                _ if let Some(layer) = &part.own => {
                    if let (Some(own), Some(now)) = (&self.own, frame.own) {
                        given = own_points(own, now, layer, turn, rest);
                        for (p, g) in points.iter_mut().zip(&given) {
                            *p = g.map(|v| v as f32);
                        }
                    }
                }
                Kind::Brow(side) => {
                    let open = eye_open(d, side);
                    for p in points.iter_mut() {
                        *p = brow_point(part, side, d, open, f, *p);
                    }
                }
                Kind::Lid(side) | Kind::Iris(side) | Kind::EyeClose(side) => {
                    let Some(eye) = a.eye(side) else { continue };
                    let open = eye_open(d, side);
                    let look = part.gaze.as_ref().and_then(|g| g.shift(turn.amount, turn.nod_amount, [d[Key::eyeX] as f32, d[Key::eyeY] as f32], f));
                    for p in points.iter_mut() {
                        *p = eye_point(part, eye, d, open, f, &frame.iris, look, *p);
                    }
                }
                Kind::Mouth { speaking, close, maniac } => {
                    let Some(shape) = frame.mouth else { continue };
                    let scale = d[Key::mouthScale] as f32;
                    let center = a.mouth.map_or(part.rect.center(), |m| m.center());
                    let width = a.mouth.map_or(part.rect.w, |m| m.x1 - m.x0);
                    let pulse = frame.stickers.map_or(0.0, |m| m.maniac_upper_mouth_pulse);
                    for (p, r) in points.iter_mut().zip(rest) {
                        *p = mouth_point(part, &shape, self.roll, speaking, *r);
                        // Sized about her mouth (`RigMouthDeformation` 53–56), then the jaw.
                        *p = [center.0 + (p[0] - center.0) * scale, center.1 + (p[1] - center.1) * scale];
                        let jaw_y = (r[1] - part.rect.y) / part.rect.h.max(1.0);
                        p[1] += jaw_drop * (0.08 + 0.72 * smooth((jaw_y - 0.18) / 0.82));
                        if maniac {
                            let q = (p[0] - center.0).abs() / (width / 2.0 + 4.0);
                            p[1] -= d[Key::mouthForm] as f32 * 0.28 * 6.0 * f * (q.powf(1.5) - 0.35);
                            p[1] += d[Key::mouthCY] as f32 * 14.0 * f;
                            // Its upper lip lifts with each laugh.
                            if pulse != 0.0 {
                                let ly = ((r[1] - part.rect.y) / part.rect.h.max(1.0)).clamp(0.0, 1.0);
                                let anchor = shape.center_y - shape.height * 0.045;
                                let to = [shape.center_x + (p[0] - shape.center_x) * (1.0 - pulse * 0.5), anchor + (p[1] - anchor) * (1.0 + pulse * 3.4)];
                                let weight = 1.0 - smooth((ly - 0.16) / 0.31);
                                *p = [p[0] + (to[0] - p[0]) * weight, p[1] + (to[1] - p[1]) * weight];
                            }
                            *p = rotate(*p, [center.0, center.1], d[Key::mouthCAng] as f32 * 0.24);
                        } else if speaking || close {
                            let lx = ((r[0] - part.rect.center().0) / (part.rect.w / 2.0).max(1.0)).clamp(-1.0, 1.0);
                            let art = 1.0 - shape.open_mix * (0.2 + shape.round * 0.45 + shape.narrow * 0.1);
                            p[1] -= d[Key::mouthForm] as f32 * shape.width * scale * 0.28 * art * (lx.abs().powf(1.5) - 0.4);
                        }
                        // Only the shut mouth is placed and turned; the open ones follow her voice.
                        if close {
                            p[1] += d[Key::mouthCY] as f32 * 14.0 * f;
                            *p = rotate(*p, [center.0, center.1], d[Key::mouthCAng] as f32 * 0.35);
                        }
                    }
                }
                Kind::MouthCry => {
                    let scale = d[Key::mouthScale] as f32;
                    let center = a.mouth.map_or(part.rect.center(), |m| m.center());
                    let half = a.mouth.map_or(part.rect.w, |m| m.x1 - m.x0) / 2.0 + 4.0;
                    let sob = (frame.t * 2.55 + 0.35).sin() as f32;
                    for (p, r) in points.iter_mut().zip(rest) {
                        *p = [center.0 + (p[0] - center.0) * scale, center.1 + (p[1] - center.1) * scale];
                        let jaw_y = (r[1] - part.rect.y) / part.rect.h.max(1.0);
                        p[1] += jaw_drop * (0.08 + 0.72 * smooth((jaw_y - 0.18) / 0.82));
                        let lx = (r[0] - center.0).abs() / half;
                        p[1] += d[Key::mouthCY] as f32 * 14.0 * f;
                        p[1] += smooth(d[Key::eyeCry] as f32) * sob * 0.42 * f * (0.45 + 0.55 * (1.0 - lx.min(1.0)));
                    }
                }
                Kind::MouthSilly => {
                    // Shaped as her shut mouth is (`RigMouthDeformation`'s continuous mouths), it
                    // opens and shuts on its own rhythm, gathered toward its middle when shut.
                    let Some(shape) = frame.mouth else { continue };
                    let r = &part.rect;
                    let size = r.h.max(1.0);
                    for (p, rest) in points.iter_mut().zip(rest) {
                        *p = mouth_point(part, &shape, self.roll, false, *rest);
                        // Without sticker motion it is drawn open, as it is (`mouthSilly`'s rhythm
                        // goes by the motion alone).
                        let Some(m) = frame.stickers else { continue };
                        let opening = m.silly_mouth_open.clamp(0.0, 1.0);
                        let lx = ((rest[0] - r.center().0) / (r.w / 2.0).max(1.0)).clamp(-1.0, 1.0);
                        let ly = ((rest[1] - r.center().1) / (r.h / 2.0).max(1.0)).clamp(-1.0, 1.0);
                        let lobe = (std::f32::consts::PI * lx.abs()).sin();
                        let x = shape.center_x + (p[0] - shape.center_x) * 0.88;
                        let y = shape.center_y - size * 0.04 + lobe * size * 0.12 + ly * size * 0.025;
                        *p = [x + (p[0] - x) * opening, y + (p[1] - y) * opening];
                    }
                }
                Kind::Special(side, special) => {
                    let Some(eye) = a.eye(side) else { continue };
                    let r = &part.rect;
                    // `displayScale`: as wide as the eye a little over, a dizzy eye by its larger side.
                    let (layer, span, fit) = match special {
                        Special::Dizzy => (r.w.max(r.h), (eye.x1 - eye.x0).max(eye.y1 - eye.y0), 0.92),
                        Special::Squeeze => (r.w, eye.x1 - eye.x0, 1.04),
                        Special::Cry => (r.w, eye.x1 - eye.x0, 1.1),
                    };
                    let scale = if layer > 0.0 && span > 0.0 { (span * fit / layer).clamp(1.0, 2.2) } else { 1.0 };
                    let pivot = if special == Special::Dizzy { [eye.icx, eye.icy] } else { [r.center().0, r.center().1] };
                    let tears = if special == Special::Cry { tears(frame.t, side, d[Key::eyeCry] as f32, f) } else { [0.0; 2] };
                    for (p, rest) in points.iter_mut().zip(rest) {
                        if scale != 1.0 {
                            *p = [pivot[0] + (p[0] - pivot[0]) * scale, pivot[1] + (p[1] - pivot[1]) * scale];
                        }
                        // The tears below the eye drift and run; the eye itself stays.
                        let weight = smooth(((rest[1] - r.y) / r.h.max(1.0) - 0.31) / 0.62);
                        p[0] += tears[0] * weight;
                        p[1] += tears[1] * weight;
                    }
                }
                Kind::Styled(styled) => {
                    // Without sticker motion each sticker is drawn as it is (`if (!motion) return`).
                    if let Some(m) = frame.stickers {
                        let r = &part.rect;
                        let center = [r.center().0, r.center().1];
                        let around = |p: [f32; 2], pivot: [f32; 2], scale: f32| [pivot[0] + (p[0] - pivot[0]) * scale, pivot[1] + (p[1] - pivot[1]) * scale];
                        for (p, rest) in points.iter_mut().zip(rest) {
                            *p = match styled {
                                Styled::AngerMark | Styled::Sweat => {
                                    let anger = styled == Styled::AngerMark;
                                    let (scale, angle) = if anger { (m.anger_mark_scale, m.anger_mark_rotation) } else { (m.sweat_scale, m.sweat_rotation) };
                                    let offset = if anger { [0.0, m.anger_mark_offset_y] } else { m.sweat_offset };
                                    let q = rotate(around(*p, center, scale), center, angle);
                                    [q[0] + offset[0] * f, q[1] + offset[1] * f]
                                }
                                Styled::LoveFace => around(*p, center, m.lovestruck_face_scale),
                                Styled::Drool => {
                                    // From her mouth's corner on her right, hanging along her face's
                                    // tilt, a little lower as she breathes.
                                    let Some(shape) = frame.mouth else { continue };
                                    let (sin, cos) = self.roll.sin_cos();
                                    let (along, down, drip) = (shape.width * 0.48, shape.height * 0.18, m.lovestruck_drool_offset_y * f);
                                    let x = shape.center_x + along * cos - down * sin;
                                    let y = shape.center_y + along * sin + down * cos;
                                    [p[0] + x - center[0] - drip * sin, p[1] + y - center[1] + drip * cos]
                                }
                                Styled::Heart(side) => {
                                    // Where her iris would be looking, shut as her eye shuts, and beating.
                                    let Some(e) = a.eye(side) else { continue };
                                    let open = d[if side == Side::Left { Key::eyeOpenL } else { Key::eyeOpenR }] as f32;
                                    let q = around(*p, [e.icx, e.icy], d[Key::irisScale] as f32);
                                    let q = [q[0] + d[Key::eyeX] as f32 * 11.0 * f, q[1] + d[Key::eyeY] as f32 * 6.0 * f];
                                    let q = [q[0], e.close_y + (q[1] - e.close_y) * (1.0 - 0.8 * smooth((0.32 - open) / 0.32))];
                                    around(q, center, m.lovestruck_heart_scale)
                                }
                                Styled::SillyEye(side) | Styled::SillyIris(side) => {
                                    let Some(e) = a.eye(side) else { continue };
                                    let q = around(*p, [e.icx, e.icy], 0.84 + m.silly_eye_scale * 0.16);
                                    if let Styled::SillyIris(_) = styled {
                                        let o = m.silly_iris_offset[if side == Side::Left { 0 } else { 1 }];
                                        [q[0] + o[0] * (e.x1 - e.x0).max(1.0), q[1] + o[1] * (e.y1 - e.y0).max(1.0)]
                                    } else {
                                        q
                                    }
                                }
                                Styled::Nose => [p[0], p[1] - m.maniac * 10.0 * f * smooth((rest[1] - r.y) / r.h.max(1.0))],
                            };
                        }
                    }
                }
                Kind::Face => {
                    if let Some(mouth) = a.mouth {
                        let start = mouth.center().1 - 0.025 * face_h;
                        let (face_cx, _) = a.face.center();
                        for (p, r) in points.iter_mut().zip(rest) {
                            let wt = smooth((r[1] - start) / (a.face.y1 - start).max(1.0));
                            p[1] += jaw_drop * wt;
                            p[0] += (face_cx - p[0]) * frame.jaw.max(0.0) * 0.006 * wt * wt;
                        }
                    }
                }
                Kind::Neck | Kind::Plain => {}
            }
            // Her head and sleeves give as they are carried, before the rest of her moves them
            // (`RigLocalDeformation.facial`'s physical displacements), added in double; her head
            // goes on from there in double.
            if given.is_empty() {
                given.extend(points.iter().map(|p| p.map(f64::from)));
            }
            if let Some(volumes) = volumes {
                // A layer carried whole gives as its middle does (`writeRigidLayerTransform`), every frame.
                let middle = [part.rect.x + part.rect.w / 2.0, part.rect.y + part.rect.h / 2.0];
                for ((p, g), r) in points.iter_mut().zip(&mut given).zip(rest) {
                    if let Some(o) = volumes.displacement(layer, part.head, if part.whole { middle } else { *r }) {
                        *g = [g[0] + o[0], g[1] + o[1]];
                        *p = [g[0] as f32, g[1] as f32];
                    }
                }
            }
            // Then her head, neck and body carry it, vertex by vertex (`deformAnime25DSecondaryPoint`).
            let held = self.held(&c, layer, frame.body.and_then(|b| b.column(layer)));
            for (v, ((p, r), g)) in points.iter_mut().zip(rest).zip(&given).enumerate() {
                let skin = part.chest_skin.as_ref().map_or(1.0, |w| w[v] as f64);
                let parallax = part.parallax.as_ref().map_or(1.0, |s| s[v]);
                let (q, worked) = self.secondary(&c, &held, v, *p, *g, *r, skin, parallax);
                *p = q;
                if let Some(exact) = exact.as_deref_mut() {
                    exact[start + v] = worked.unwrap_or(q.map(f64::from));
                }
            }
        }
        // The opening of her front collar her neck shows through goes as the collar does there
        // (`RigCollarMotion.Clip.deform`): into the neck's motion up its height, still in turns
        // and nods under a keyed head.
        if let Some(clip) = &mesh.clip {
            let (neck, theta, keyed_head, f) = (c.neck, c.theta, c.keyed_head, c.f);
            let drawn_depth = playback.layers.get(clip.layer).map_or(0.95, |l| l.depth);
            for i in clip.vertices.clone() {
                let r = mesh.rest[i];
                let rise = ((self.neck_top + self.neck_span - r[1]) / self.neck_span).clamp(0.0, 1.0);
                let blend = smooth(rise.powi(3));
                let follow = 0.16 + 0.84 * blend;
                let rolled = rotate(r, neck, theta);
                let p = [r[0] + (rolled[0] - r[0]) * follow, r[1] + (rolled[1] - r[1]) * follow];
                let carried = c.carry(p, if keyed_head { 0.0 } else { follow }, (drawn_depth - 1.0) * (1.0 - blend));
                let mut q = carried;
                if blend > 0.0 && !keyed_head {
                    let m = turn.neck_move(r[0] as f64, r[1] as f64);
                    q = [carried[0] + (m[0] as f32 - (carried[0] - p[0])) * blend, carried[1] + (m[1] as f32 - (carried[1] - p[1])) * blend];
                }
                q[1] -= (c.body_breath + (c.head_breath - c.body_breath) * blend) * f;
                // It turns as near the axis as her neck's own grid would, at her neck's depth (`figureFrontDepth`),
                // not the whole trunk's, or it runs off sideways from the collar round it.
                let body = c.torso.as_ref().map_or(0.0, |(t, tb)| torso::offset_x_at(q[0] as f64, t, frame.torso, tb * (1.0 - blend) as f64, c.depth(t, r[1])) as f32);
                q[0] += body + c.neck_offset * blend;
                out[i] = q;
                if let Some(exact) = exact.as_deref_mut() {
                    exact[i] = q.map(f64::from);
                }
            }
        }
    }

    /// Where a point drawn at `rest` goes this frame as a point of `host` (`deformAnime25DSecondaryPoint`): carried by
    /// her head, neck and body as `host`'s vertices are, before her bones carry it (`Body::carry_point`) or a bust's
    /// sleeve swings it. What an accessory whose anchor lies on none of its host's triangles is placed by (with the
    /// point a pixel across), as `RigLayerAttachment` places one without its host's mesh to sample.
    /// `vertex`: 0 for the anchor, 1 for the point across, which is what `host`'s own per-vertex readings (its turn key,
    /// its pose corrections, a front collar's share of the neck) are read at, as the reference player reads them.
    /// `chest`: its share of her chest there, sampled at the point (`chestWeights` at the anchor and across), none
    /// for all of it; `key`: `host`'s body key bound at the two points, on a bust; `column`: its limb column bound
    /// there, standing. Her face's own motions (lids,
    /// mouths, the jaw) and the give of her head and sleeves are no part of it; nor is a front hair's parallax.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn deform_point(&self, playback: &Playback, frame: &FaceFrame, host: usize, vertex: usize, rest: [f32; 2], chest: Option<f32>, key: Option<&Bound>, column: Option<&crate::columns::Column>) -> [f32; 2] {
        let c = self.ctx(playback, frame);
        // (Point by point, though its host be carried whole: `binding.shaderGlobalTransform = false`, layerAttachment.ts.)
        let held = Held { whole: false, body_key: key, ..self.held(&c, host, column) };
        self.secondary(&c, &held, vertex, rest, rest.map(f64::from), rest, chest.map_or(1.0, f64::from), 1.0).0
    }

    /// What every layer's deformation this frame reads, worked out once.
    fn ctx<'a>(&self, playback: &'a Playback, frame: &'a FaceFrame<'a>) -> Ctx<'a> {
        let a = &playback.anchors;
        let d = frame.driver;
        let face_h = a.face.height().max(1.0);
        let shell = playback.shell_profile.enabled.then_some(&playback.shell_profile);
        let (ax, ay) = (d[Key::angleX], d[Key::angleY]);
        let activation = frame.activation;
        let turn = frame.turn;
        let breaths = breath(frame.t, frame.breath);
        let roll = head_roll(d[Key::angleZ]);
        let neck_shift = torso::neck_offset(playback, activation, frame.torso);
        Ctx {
            a,
            d,
            f: a.face_scale,
            jaw_drop: frame.jaw * self.jaw_travel,
            body_breath: breaths.0 as f32,
            head_breath: breaths.1 as f32,
            breaths,
            roll,
            theta: roll as f32,
            ax: ax as f32,
            ay: ay as f32,
            neck: [a.neck_pivot.x, a.neck_pivot.y],
            face_cy: a.face.center().1,
            face_h,
            bend_height: (a.body_pivot.y - a.neck_bottom).max(1.0),
            turn,
            shell,
            rotation: Rotation::new(ax, ay),
            activation,
            // A head turning on its outline is all ball (`shellTurnBlend`); else half ball, half flat.
            ball: shell.map_or(0.0, |p| shell::turn_blend(turn.silhouette.is_some(), activation, p.blend * activation)),
            keyed_head: playback.turn_keyforms.is_some(),
            body_turn: crate::figure::key_amount(frame.torso, activation, crate::figure::BUST_TURN_SHARE),
            // The torso's turn across its cylinder, as far as the ball has come in, and the neck's foot
            // (with the head on it) carried along (`torsoShellBlend`, `torsoNeckOffsetX`).
            torso: torso::cylinder(playback, activation),
            neck_offset: neck_shift as f32,
            neck_shift,
            // Given a neck's depth (a standing figure's always, a bust's as her package gives it), her front stands out
            // less toward her neck (`figureFrontDepth`), down to her chest.
            chest_y: frame.chest.map_or(a.neck_bottom as f64 + face_h as f64 * 0.5, |c| c.region_y),
            frame,
        }
    }

    /// What `layer`'s vertices all share in `secondary` this frame; `column`, its limb's column standing.
    fn held<'a>(&'a self, c: &Ctx<'a>, layer: usize, column: Option<&'a crate::columns::Column>) -> Held<'a> {
        let part = &self.parts[layer];
        let frame = c.frame;
        let (mut head, mut body) = (None, None);
        if part.kind != Kind::Neck && part.head {
            let shared = part.facial && part.mode == Some(Mode::Head) && c.shell.is_some_and(|p| p.blend > 0.0 && p.face_profile.enabled);
            let depth = if shared { part.depth as f64 + (1.0 - part.depth as f64) * c.activation } else { part.depth as f64 };
            head = Some(OnHead {
                depth,
                view: part.keyform.as_ref().map_or(View::Full, |k| if k.up.is_some() { View::Still } else { View::NodOnly }),
                corrected: part.corrections.iter().map(|k| k.weight(frame.driver)).collect(),
                trig: c.theta.sin_cos(),
                trig64: c.roll.sin_cos(),
            });
        } else if part.kind != Kind::Neck && part.body {
            let (cx, cy) = part.rect.center();
            // Standing (`frame.figure`), a sleeve is her arm's column where it has one (`torsoTurn`): not
            // as her trunk's neck is deep, which a bust's package may give.
            let standing = frame.body.is_some();
            body = Some(OnBody {
                collar: part.collar.as_ref().map(|collar| match collar {
                    Collar::Rear => (true, false),
                    Collar::Front { contact, .. } => (*contact, true),
                }),
                chest: frame.chest.as_ref().filter(|_| part.topwear),
                // A sleeve shrugs up with her arms (`swingArm`: 8 px at full `armY`).
                shrug: (part.torso == Some(TorsoMode::Sleeve)).then(|| c.d[Key::armY] as f32 * 8.0 * c.f),
                center: (cx, cy),
                standing,
                shift: match part.torso {
                    Some(TorsoMode::Sleeve) if standing => None,
                    Some(TorsoMode::Sleeve) => c.torso.as_ref().map(|(t, _)| c.across(torso::sleeve_anchor(self.sleeve_x.unwrap_or(cx) as f64, t) as f32, torso::SLEEVE as f32)),
                    _ => None,
                },
                rotation: crate::pitch::Rotation::of(frame.torso),
                // Standing, a directed turn is led by her chest: a point may be behind that yet, or
                // past it (`figureTurn`); and her arm is a column of its own (`figureColumns`).
                figure_turn: frame.body.and_then(|b| b.turn()).filter(|t| t.active()),
                column,
            });
        }
        Held { part, whole: part.whole, body_key: part.body_key.as_ref(), head, body }
    }

    fn neck_blend(&self, c: &Ctx, y: f32) -> f32 {
        let rise = ((self.neck_top + self.neck_span - y) / self.neck_span).clamp(0.0, 1.0);
        if self.high_collar { smooth(rise.powi(3)) } else { smooth((c.a.neck_bottom - y) / self.neck_span) }
    }

    /// One vertex `v` of the layer `held` is of, at `p` (its face's own motion done; `given`, the same before it was
    /// rounded), drawn at `r`: carried by her head, neck and body (`deformAnime25DSecondaryPoint`, up to her bones).
    /// `skin`: its share of her chest as her rig skins her top (1 without one); `parallax`, a front hair's standing off
    /// her face there. With it, the point in double before it is rounded, where her head carries it point by point.
    #[allow(clippy::too_many_arguments)]
    fn secondary(&self, c: &Ctx, held: &Held, v: usize, mut p: [f32; 2], given: [f64; 2], r: [f32; 2], skin: f64, parallax: f32) -> ([f32; 2], Option<[f64; 2]>) {
        let part = held.part;
        let (a, f, neck, theta, turn) = (c.a, c.f, c.neck, c.theta, c.turn);
        let frame = c.frame;
        // (Carried whole, it takes none of its turn as drawn: only what moves with the head point by point does.)
        let keyed = |v: usize| part.keyform.as_ref().filter(|_| !held.whole).map(|k| keyform::offset(k, v, turn.amount, turn.nod_amount));
        // Her body's turn as drawn there, `share` of it, in place of what her torso's cylinder would move it across.
        let turned = |share: f32| held.body_key.map(|k| keyform::offset(k, v, c.body_turn * share as f64, 0.0));
        if part.kind == Kind::Neck {
            // Vertex by vertex between the body's carry and the head's (`RigSecondaryDeformation`
            // 190–262): exactly the head's at the top, the body's at the neck's foot. A keyed
            // neck takes the shape measured on the turned drawings; else its top goes with
            // the chin (`RigNeckFollow`).
            let y = r[1];
            let nb = match self.neck_follow_bottom {
                Some(bottom) if !self.high_collar => smooth((bottom - y) / (bottom - a.neck_bottom + self.neck_span).max(1.0)),
                _ => self.neck_blend(c, y),
            };
            let hf = 0.16 + 0.84 * nb;
            let local = p;
            let roll = if y > a.neck_bottom { theta * c.bend_share(y) } else { theta };
            let rolled = rotate(p, neck, roll);
            p = [p[0] + (rolled[0] - p[0]) * hf, p[1] + (rolled[1] - p[1]) * hf];
            let carried = c.carry(p, hf, (part.depth - 1.0) * (1.0 - nb));
            p = match keyed(v) {
                Some(o) => [p[0] + o[0] as f32, p[1] + o[1] as f32],
                None if nb > 0.0 && turn.silhouette.is_some() => {
                    let m = turn.neck_move(local[0] as f64, y as f64);
                    [carried[0] + (m[0] as f32 - (carried[0] - p[0])) * nb, carried[1] + (m[1] as f32 - (carried[1] - p[1])) * nb]
                }
                None => carried,
            };
            p[1] -= (c.body_breath + (c.head_breath - c.body_breath) * nb) * f;
            p[1] += frame.head_offset * f * nb;
            // The body's share of the torso's turn below, its front standing out at her
            // neck's foot only as far as her neck (`figureFrontDepth`); the head's carry above.
            let body = turned(1.0 - nb).unwrap_or_else(|| [c.torso.as_ref().map_or(0.0, |(t, blend)| torso::offset_x_at(p[0] as f64, t, frame.torso, blend * (1.0 - nb) as f64, c.depth(t, y))), 0.0]);
            p = [p[0] + (body[0] as f32 + c.neck_offset * nb), p[1] + body[1] as f32];
        } else if let Some(head) = held.head.as_ref().filter(|_| !held.whole) {
            // `followHead`, in double as `deformAnime25DSecondaryPoint` works it out: rolled about the neck, carried flat,
            // and on the ball or by its key; the flat carry gives way to the ball as it comes in. Rounded once, as the
            // GPU takes it.
            let depth = head.depth;
            let ([nx, ny], fs) = (neck.map(f64::from), f as f64);
            let (ax, ay) = (c.d[Key::angleX], c.d[Key::angleY]);
            let local = given;
            // Long hair below the neck rolls less with the head, and less again down her body as the body's own roll
            // does.
            let (s, cs) = if c.roll != 0.0 && r[1] > a.neck_bottom {
                let share = crate::hang::roll_share(a, r[1] as f64);
                if share < 1.0 { (c.roll * share).sin_cos() } else { head.trig64 }
            } else {
                head.trig64
            };
            let (rx, ry) = (local[0] - nx, local[1] - ny);
            let [x, y] = [local[0] + (rx * cs - ry * s - rx), local[1] + (rx * s + ry * cs - ry)];
            let delta = (depth - 1.0) * parallax as f64;
            let legacy = [
                x + fs * (ax * (14.0 + 40.0 * delta) + ax * (ny - y) * 0.028),
                y + fs * (-ay * (9.0 + 30.0 * delta) - ay * delta * (y - c.face_cy as f64) * 0.05),
            ];
            let mut q = match (part.mode, c.shell) {
                (Some(mode), Some(profile)) => {
                    let mut q = shell::project(local, r[1] as f64, mode, profile, &c.rotation, depth, Some((turn, head.view)), part.feature.as_ref(), part.on_side);
                    if let Some(o) = keyed(v) {
                        q = [q[0] + o[0], q[1] + o[1]];
                    }
                    for (k, &w) in part.corrections.iter().zip(&head.corrected).filter(|(_, w)| **w != 0.0) {
                        q = [q[0] + k.offsets[v][0] as f64 * w, q[1] + k.offsets[v][1] as f64 * w];
                    }
                    let (sx, sy) = (q[0] - nx, q[1] - ny);
                    let q = [q[0] + (sx * cs - sy * s - sx), q[1] + (sx * s + sy * cs - sy)];
                    [legacy[0] + (q[0] - legacy[0]) * c.ball, legacy[1] + (q[1] - legacy[1]) * c.ball]
                }
                _ => keyed(v).map_or(legacy, |o| [x + o[0], y + o[1]]),
            };
            if frame.head_offset != 0.0 {
                q[1] += frame.head_offset as f64 * fs;
            }
            q[1] -= c.breaths.1 * fs;
            q[0] += c.neck_shift;
            return ([q[0] as f32, q[1] as f32], Some(q));
        } else if let Some(head) = &held.head {
            // Carried whole (`writeRigidLayerTransform`): all of it rolled about the neck as her head is and carried
            // flat, kept in single as its transform is.
            p = turn_by(p, neck, head.trig);
            p = c.carry(p, 1.0, (head.depth as f32 - 1.0) * parallax);
            p[1] -= c.head_breath * f;
            p[1] += frame.head_offset * f;
            p[0] += c.neck_offset;
        } else if let Some(body) = &held.body {
            // A collar follows her neck as much as it is cut to (`neckAndHead`): the back up
            // its height as the neck does, the front where it meets the neck, or its inner upper
            // part a little with her head if it is free. Its share of the torso's turn and of the
            // neck's offset with it, for below.
            let (mut body_weight, mut neck_share) = (1.0, 0.0);
            if let (Some(collar), Some((contour, front))) = (&part.collar, body.collar) {
                let free = front && !contour;
                let rect = part.rect;
                let y = r[1];
                let weight = match collar {
                    Collar::Front { weights: Some(w), .. } => w.get(v).copied().unwrap_or(1.0),
                    _ => 1.0,
                };
                let nb = if contour { self.neck_blend(c, y) * weight } else { 0.0 };
                let (front_weight, front_blend) = if free {
                    let progress = (1.0 - (y - rect.y) / (rect.h * 0.78).max(1.0)).clamp(0.0, 1.0);
                    let across = ((r[0] - (rect.x + rect.w / 2.0)) / (rect.w / 2.0).max(1.0)).abs();
                    let w = smooth(progress) * smooth((1.0 - across) / 0.72);
                    (w, w * 0.42)
                } else {
                    (0.0, 0.0)
                };
                let share = if contour { nb } else { front_blend };
                body_weight = if contour { 1.0 - nb } else if front { 1.0 - front_weight } else { 1.0 };
                neck_share = share;
                let hf = 0.16 + 0.84 * share;
                let local = p;
                let roll = if y > a.neck_bottom { theta * c.bend_share(y) } else { theta };
                let rolled = rotate(p, neck, roll);
                p = [p[0] + (rolled[0] - p[0]) * hf, p[1] + (rolled[1] - p[1]) * hf];
                // Under a keyed head it holds still in turns and nods.
                let carried = c.carry(p, if c.keyed_head { 0.0 } else { hf }, (part.depth - 1.0) * (1.0 - share));
                p = match keyed(v) {
                    Some(o) => [p[0] + o[0] as f32, p[1] + o[1] as f32],
                    None if contour && !c.keyed_head && nb > 0.0 && turn.silhouette.is_some() => {
                        let m = turn.neck_move(local[0] as f64, y as f64);
                        [carried[0] + (m[0] as f32 - (carried[0] - p[0])) * nb, carried[1] + (m[1] as f32 - (carried[1] - p[1])) * nb]
                    }
                    None => carried,
                };
                if free {
                    p[1] += frame.head_offset * f * front_blend;
                }
                p[1] -= (c.body_breath + (c.head_breath - c.body_breath) * share) * f;
            } else {
                // The rest of the body follows the head a little (`RigCollarMotion`: 0.16), its roll
                // less down her body (`followHead`); a keyed part (the neckwear) as its key draws it.
                // Carried whole, it rolls as its middle does.
                let follow = 0.16;
                let y = if held.whole { body.center.1 } else { r[1] };
                let roll = if held.whole || y > a.neck_bottom { theta * c.bend_share(y) } else { theta };
                let rolled = rotate(p, neck, roll);
                p = [p[0] + (rolled[0] - p[0]) * 0.16, p[1] + (rolled[1] - p[1]) * 0.16];
                p = match keyed(v) {
                    Some(o) => [p[0] + o[0] as f32, p[1] + o[1] as f32],
                    None => c.carry(p, follow, part.depth - 1.0),
                };
                p[1] -= c.body_breath * f;
            }
            // Her top rises toward her chest as she breathes, and moves with her chest (`breathe`), as far as her rig
            // skins it to her chest.
            if let Some(chest) = body.chest {
                p = chest.breathe(p, r, neck[0], f, skin);
            }
            // The torso's turn (`turnTorso`): clothes over the cylinder; a sleeve as one piece
            // from its anchor, a little less.
            if let Some(shrug) = body.shrug {
                p[1] -= shrug;
            }
            let (cx, _) = body.center;
            // Her top stands out further over her chest as it turns.
            let swell = body.chest.and_then(|c| c.shape.as_ref().map(|s| (s, c.volume, skin)));
            let rotation = body.rotation;
            let trunk = body.figure_turn.map_or(rotation, |t| rotation.behind(t.trunk_lag(r[1] as f64)));
            let key = turned(body_weight);
            p[1] += key.map_or(0.0, |o| o[1] as f32);
            p[0] += match (part.torso, c.torso.as_ref()) {
                _ if let Some(o) = key => o[0] as f32,
                (Some(TorsoMode::Surface), Some((t, blend))) => torso::offset_by([p[0] as f64, p[1] as f64], t, &trunk, *blend * body_weight as f64, swell, c.depth(t, r[1])) as f32,
                // Standing, a sleeve lies on her body where it covers it (as far round as
                // her body under it) and is her arm's column beyond.
                (Some(TorsoMode::Sleeve), Some((t, blend))) if body.standing => {
                    let arm = body.figure_turn.map_or(rotation, |turn| rotation.behind(turn.arm_lag(r[1] as f64, a.neck_bottom as f64)));
                    match body.column {
                        Some(column) => {
                            let own = column.offset_x(r[0] as f64, v, t, &arm, *blend);
                            let on = if body.figure_turn.is_some() { trunk } else { arm };
                            torso::figure_sleeve_offset_x(r[0] as f64, own, t, &on, *blend, c.depth(t, r[1]), column.whole.then_some(column.middle_x)) as f32
                        }
                        None => torso::offset_by([torso::sleeve_anchor(self.sleeve_x.unwrap_or(cx) as f64, t), 0.0], t, &arm, *blend * torso::SLEEVE, None, 1.0) as f32,
                    }
                }
                _ => body.shift.unwrap_or(0.0),
            };
            p[0] += c.neck_offset * neck_share;
        } else {
            p[1] -= c.body_breath * f;
        }
        (p, None)
    }
}

/// What a frame's deformation reads, worked out once (`Figure::ctx`).
struct Ctx<'a> {
    a: &'a crate::package::Anchors,
    d: &'a Driver,
    f: f32,
    jaw_drop: f32,
    body_breath: f32,
    head_breath: f32,
    /// Her breath's bob, `(body, head)`, in double (`breath`).
    breaths: (f64, f64),
    /// Her head's roll in double (`headRollAngle`), and in single (`theta`).
    roll: f64,
    theta: f32,
    ax: f32,
    ay: f32,
    neck: [f32; 2],
    face_cy: f32,
    face_h: f32,
    bend_height: f32,
    turn: &'a HeadTurn,
    shell: Option<&'a crate::package::ShellProfile>,
    rotation: Rotation,
    activation: f64,
    ball: f64,
    keyed_head: bool,
    /// How far through its keyed turn a bust's body is (`bodyTurnAmount`).
    body_turn: f64,
    torso: Option<(crate::package::TorsoProfile, f64)>,
    neck_offset: f32,
    /// The same in double (`torsoNeckOffsetX`).
    neck_shift: f64,
    chest_y: f64,
    frame: &'a FaceFrame<'a>,
}

impl Ctx<'_> {
    /// How much of her body's roll a point at `y` below her neck takes.
    fn bend_share(&self, y: f32) -> f32 {
        smooth((self.a.body_pivot.y - y) / self.bend_height)
    }

    /// The flat carry (`RigLayerTransform` 12–26): shifted as it turns and nods, nearer layers
    /// more, as far as `follow` takes the head.
    fn carry(&self, p: [f32; 2], follow: f32, delta: f32) -> [f32; 2] {
        let (f, ax, ay, neck, face_cy) = (self.f, self.ax, self.ay, self.neck, self.face_cy);
        [
            p[0] + follow * f * (ax * (14.0 + 40.0 * delta) + ax * (neck[1] - p[1]) * 0.028),
            p[1] + follow * f * (-ay * (9.0 + 30.0 * delta) - ay * delta * (p[1] - face_cy) * 0.05),
        ]
    }

    /// How far the torso's turn takes a point at `x` across, by `weight` of it.
    fn across(&self, x: f32, weight: f32) -> f32 {
        self.torso.as_ref().map_or(0.0, |(t, blend)| torso::offset_x(x as f64, t, self.frame.torso, blend * weight as f64) as f32)
    }

    /// How far her front stands out at `y` (`figureFrontDepth`).
    fn depth(&self, t: &crate::package::TorsoProfile, y: f32) -> f64 {
        torso::front_depth(t, y as f64, self.a.neck_bottom as f64, self.chest_y)
    }
}

/// What all of a layer's vertices share in `Figure::secondary` this frame.
struct Held<'a> {
    part: &'a Part,
    /// Carried whole (`Part::whole`), not point by point.
    whole: bool,
    /// Her body's turn as drawn there, on a bust (`Part::body_key`).
    body_key: Option<&'a Bound>,
    head: Option<OnHead>,
    body: Option<OnBody<'a>>,
}

/// A head layer's: its depth on the ball's surface, how its key lets the ball turn it, its pose corrections' weights
/// and her head's roll.
struct OnHead {
    depth: f64,
    view: View,
    corrected: Vec<f64>,
    trig: (f32, f32),
    trig64: (f64, f64),
}

/// A body layer's.
struct OnBody<'a> {
    /// A collar's: whether it follows her neck up its contour, and whether it is the front.
    collar: Option<(bool, bool)>,
    chest: Option<&'a ChestFrame>,
    shrug: Option<f32>,
    center: (f32, f32),
    standing: bool,
    /// What the torso's turn moves it by whole, as a sleeve is.
    shift: Option<f32>,
    rotation: crate::pitch::Rotation,
    figure_turn: Option<&'a crate::pitch::Turn>,
    column: Option<&'a crate::columns::Column>,
}

/// Where the points of a layer of her own face are this frame before her head carries them, in double: as the face has
/// them, then an eye turned away on its way to its shut line, or a mouth not as large as it is drawn stretched by its
/// key as far as it is.
fn own_points(own: &OwnFeatures, now: &OwnNow, layer: &OwnLayer, turn: &HeadTurn, rest: &[[f32; 2]]) -> Vec<[f64; 2]> {
    if !now.moves(layer.part) {
        return rest.iter().map(|r| r.map(f64::from)).collect();
    }
    let shutting = layer.shutting.as_ref().map(|key| (key, now.shutting(layer.part))).filter(|(_, share)| *share > 0.0);
    let stretch = layer.stretch.as_ref().map(|key| crate::own_turn::stretch(key, turn.amount, turn.nod_amount));
    rest.iter()
        .enumerate()
        .map(|(v, r)| {
            let r = r.map(f64::from);
            let mut p = own.place(now, layer.part, r);
            if let Some((key, share)) = shutting {
                let o = keyform::offset(key, v, turn.amount, turn.nod_amount);
                p = [p[0] + o[0] * share, p[1] + o[1] * share];
            }
            if let Some(s) = stretch {
                p = [p[0] + (p[0] - r[0]) * s[0], p[1] + (p[1] - r[1]) * s[1]];
            }
            p
        })
        .collect()
}

/// How open her own `side` eye is drawn: its lid, held down by any drawn eye taking hers
/// (eyeTakeover), which shuts her own first.
fn eye_open(d: &Driver, side: Side) -> f32 {
    (d[if side == Side::Left { Key::eyeOpenL } else { Key::eyeOpenR }] as f32).clamp(0.0, 1.0).min(eye_takeover_open_limit(eye_takeover(d)))
}

/// At a full smile the lower lid's middle sits this share of the eye's height below the eye's
/// middle line, bowing down by `SMILE_LID_BOW` toward the corners until it meets the lid as drawn;
/// the upper lid comes down `SMILE_UPPER_DROP`, and the iris rides up `SMILE_IRIS_LIFT`.
const SMILE_LID_MIDDLE: f32 = 0.19;
const SMILE_LID_BOW: f32 = 0.18;
const SMILE_UPPER_DROP: f32 = 0.08;
const SMILE_IRIS_LIFT: f32 = 0.06;
/// A fully smiling closed lid bows up by this share of the eye's height at its middle.
const CLOSED_SMILE_BOW: f32 = 0.22;
/// Opened wide, the upper lid lifts this share of the eye's height, the lower drops a little, and
/// the iris tightens.
const WIDE_UPPER_LIFT: f32 = 0.2;
const WIDE_LOWER_DROP: f32 = 0.06;
const WIDE_IRIS_SHRINK: f32 = 0.12;
/// A swell is held within these, so the pupil neither turns inside out nor fills the iris.
const SWELL_RANGE: [f32; 2] = [-0.3, 0.4];

/// A share 0 to 1, a value that is not a number none (`smileAmount`).
fn amount(value: f32) -> f32 {
    if value.is_finite() { value.clamp(0.0, 1.0) } else { 0.0 }
}

/// An eye layer's vertex (layerDeformation.ts `deformAnime25DEyeFeaturePoint`); `open` is her lid,
/// already held down by any drawn eye taking hers.
#[allow(clippy::too_many_arguments)]
fn eye_point(part: &Part, eye: &EyeAnchor, d: &Driver, open: f32, f: f32, iris: &IrisFrame, look: Option<[f32; 2]>, mut p: [f32; 2]) -> [f32; 2] {
    let cx = (eye.x0 + eye.x1) / 2.0;
    match part.kind {
        Kind::Lid(_) => {
            // The lids go 85% of the way; the drawn shut eye takes over from there.
            let o = 1.0 - 0.85 * (1.0 - open);
            let hw = ((eye.x1 - eye.x0) / 2.0).max(1.0);
            let across = ((p[0] - cx).abs() / hw).min(1.0);
            let edge = eye.close_y - (eye.close_y - eye.y0) * (1.0 - across * across).sqrt();
            if p[1] >= edge {
                p[1] = eye.close_y + (p[1] - eye.close_y) * o;
            } else {
                p[1] += (eye.close_y - edge) * (1.0 - o);
            }
            smile_lids(&mut p, eye, amount(d[Key::eyeSmile] as f32));
            wide_lids(&mut p, eye, amount(d[Key::eyeWide] as f32));
        }
        Kind::Iris(_) => {
            // Its give from the lids and gaze shows as far as the eye is open.
            let visible = smooth((open - 0.4) / 0.6);
            let [sx, sy] = iris.scale.map(|s| 1.0 + (s - 1.0) * visible);
            // The highlight moves on its own, then with the iris's outline, unstretched by its middle.
            if part.highlight {
                glint_highlight(&mut p, eye, part, iris, visible);
            } else {
                swell_iris(&mut p, eye, part, iris.swell * visible);
            }
            let scale = d[Key::irisScale] as f32;
            p = [eye.icx + (p[0] - eye.icx) * scale * sx, eye.icy + (p[1] - eye.icy) * scale * sy];
            let look = look.unwrap_or([d[Key::eyeX] as f32 * REACH[0] * f, d[Key::eyeY] as f32 * REACH[1] * f]);
            p[0] += look[0];
            p[1] += look[1];
            if !part.own_lids {
                p[1] = eye.close_y + (p[1] - eye.close_y) * (1.0 - 0.8 * smooth((0.32 - open) / 0.32));
            }
            // The iris only rides up a little; the rising lid, not a squash, hides its lower part.
            p[1] -= amount(d[Key::eyeSmile] as f32) * (eye.y1 - eye.y0) * SMILE_IRIS_LIFT;
            // Wide eyes show white all round a tightened iris.
            let wide = amount(d[Key::eyeWide] as f32);
            if wide > 0.0 {
                let k = 1.0 - WIDE_IRIS_SHRINK * wide;
                p = [eye.icx + (p[0] - eye.icx) * k, eye.icy + (p[1] - eye.icy) * k];
            }
        }
        Kind::EyeClose(side) => {
            // Sized about her eye's middle, set lower and turned (`eyeScaleL/R`, `eyeCY`, `eyeCAng`).
            let scale = d[if side == Side::Left { Key::eyeScaleL } else { Key::eyeScaleR }] as f32;
            if scale != 1.0 {
                let cy = (eye.y0 + eye.y1) / 2.0;
                p = [cx + (p[0] - cx) * scale, cy + (p[1] - cy) * scale];
            }
            p[1] -= open * 3.0;
            // A smiling closed eye arches up into ^: the lid line bows from its sag.
            let smile = amount(d[Key::eyeSmile] as f32);
            if smile > 0.0 {
                let hw = ((eye.x1 - eye.x0) / 2.0).max(1.0);
                let across = (p[0] - cx) / hw;
                p[1] -= smile * (eye.y1 - eye.y0) * CLOSED_SMILE_BOW * (1.0 - across * across);
            }
            p[1] += d[Key::eyeCY] as f32 * 14.0 * f;
            let turn = d[Key::eyeCAng] as f32 * 0.3 * if side == Side::Left { 1.0 } else { -1.0 };
            p = rotate(p, [part.rect.center().0, part.rect.center().1], turn);
        }
        _ => {}
    }
    p
}

/// A brow's vertex (`deformAnime25DEyeFeaturePoint`): up and tilted as she has it, and down a little as her lid is.
fn brow_point(part: &Part, side: Side, d: &Driver, open: f32, f: f32, mut p: [f32; 2]) -> [f32; 2] {
    p[1] += (-(d[Key::brow] as f32) * 9.0 + (1.0 - open) * 3.5) * f;
    let angle = match side {
        Side::Left => d[Key::browAngL] as f32 + d[Key::browAngSym] as f32,
        Side::Right => d[Key::browAngR] as f32 - d[Key::browAngSym] as f32,
    } * 0.3;
    rotate(p, [part.rect.center().0, part.rect.center().1], angle)
}

/// The highlight scaled about its own centre and moved, as much as the eye is open to show it.
fn glint_highlight(p: &mut [f32; 2], eye: &EyeAnchor, part: &Part, iris: &IrisFrame, visible: f32) {
    let scale = 1.0 + (iris.highlight_scale - 1.0) * visible;
    let reach = ((eye.x1 - eye.x0) / 2.0).max(1.0) * visible;
    let [mx, my] = iris.highlight;
    if (scale == 1.0 && mx == 0.0 && my == 0.0) || ![scale, mx, my].iter().all(|v| v.is_finite()) {
        return;
    }
    let (cx, cy) = part.rect.center();
    *p = [cx + (p[0] - cx) * scale + mx * reach, cy + (p[1] - cy) * scale + my * reach];
}

/// The middle of the iris (its pupil) swells more than its rim: a point is pushed out from the
/// iris's centre by `swell` of its distance there, less the further out it lies, and the rim not
/// at all, so the drawing stretches and never folds.
fn swell_iris(p: &mut [f32; 2], eye: &EyeAnchor, part: &Part, swell: f32) {
    let (rx, ry) = (part.rect.w / 2.0, part.rect.h / 2.0);
    if swell == 0.0 || !swell.is_finite() || rx.is_nan() || rx <= 0.0 || ry.is_nan() || ry <= 0.0 {
        return;
    }
    let (dx, dy) = (p[0] - eye.icx, p[1] - eye.icy);
    let r2 = (dx / rx).powi(2) + (dy / ry).powi(2);
    if r2 >= 1.0 {
        return;
    }
    let amount = swell.clamp(SWELL_RANGE[0], SWELL_RANGE[1]) * (1.0 - r2).powi(2);
    *p = [eye.icx + dx * (1.0 + amount), eye.icy + dy * (1.0 + amount)];
}

/// A smile reaching the eyes: the lower lid rises into an upward bow, so the open eye reads as a
/// crescent, highest in the middle, easing back to the lid as drawn at the corners; the upper lid
/// settles a little.
fn smile_lids(p: &mut [f32; 2], eye: &EyeAnchor, smile: f32) {
    if smile <= 0.0 {
        return;
    }
    let height = (eye.y1 - eye.y0).max(1.0);
    let hw = ((eye.x1 - eye.x0) / 2.0).max(1.0);
    let cx = (eye.x0 + eye.x1) / 2.0;
    let middle = eye.y0 + height * 0.45;
    let across = ((p[0] - cx).abs() / (hw * 1.25)).min(1.0);
    let arch = 1.0 - 0.55 * across * across;
    if p[1] > middle {
        // Between the middle line and the lid the column is drawn together; the lower lashes beyond
        // the lid ride along whole.
        let side = ((p[0] - cx).abs() / hw).min(1.0);
        let drawn = (eye.y1 - middle) * (1.0 - side * side).sqrt();
        if drawn <= 0.0 {
            return;
        }
        let bowed = drawn.min(height * (SMILE_LID_MIDDLE + SMILE_LID_BOW * side * side));
        let to_corner = (1.0 - side * side).powf(1.5);
        p[1] -= smile * (drawn - bowed) * to_corner * ((p[1] - middle) / drawn).min(1.0);
    } else {
        let upper = smooth((middle - p[1]) / (middle - eye.y0 + height * 0.3));
        p[1] += smile * height * SMILE_UPPER_DROP * upper * arch;
    }
}

fn wide_lids(p: &mut [f32; 2], eye: &EyeAnchor, wide: f32) {
    if wide <= 0.0 {
        return;
    }
    let height = (eye.y1 - eye.y0).max(1.0);
    let hw = ((eye.x1 - eye.x0) / 2.0).max(1.0);
    let middle = eye.y0 + height * 0.5;
    let across = ((p[0] - (eye.x0 + eye.x1) / 2.0).abs() / (hw * 1.25)).min(1.0);
    let arch = 1.0 - 0.5 * across * across;
    if p[1] < middle {
        let upper = smooth((middle - p[1]) / (middle - eye.y0 + height * 0.3));
        p[1] -= wide * height * WIDE_UPPER_LIFT * upper * arch;
    } else {
        let lower = smooth((p[1] - middle) / (eye.y1 + height * 0.2 - middle));
        p[1] += wide * height * WIDE_LOWER_DROP * lower * arch;
    }
}

/// A mouth layer's vertex, morphed into this frame's mouth (`RigMouthDeformation` 31–52).
fn mouth_point(part: &Part, s: &MouthShape, roll: f32, speaking: bool, rest: [f32; 2]) -> [f32; 2] {
    let (lcx, lcy) = part.rect.center();
    let o = rotate([rest[0] - lcx, rest[1] - lcy], [0.0, 0.0], -roll);
    let lx = o[0] / (part.rect.w / 2.0).max(0.5);
    let ly = o[1] / (part.rect.h / 2.0).max(0.5);
    let (xm, ym) = (lx.abs().min(1.0), ly.abs().min(1.0));
    let (cy, h) = if speaking { (s.open_center_y, s.open_height) } else { (s.center_y, s.height) };
    let pinch = 1.0 - s.round * 0.13 * (0.28 + ym.powf(1.35)) + s.wide * 0.035 * (1.0 - ym);
    let x = s.center_x + lx * (s.width / 2.0) * pinch;
    let curve = (0.075 + s.round * 0.14 - s.wide * 0.025) * xm.powf(1.65);
    let upper = cy - h / 2.0 + h * curve - s.open_mix * h * 0.034 * (1.0 - xm).powi(2);
    let lower = cy + h / 2.0 - h * curve * 0.82 + h * (0.018 + s.open_mix * 0.018) * (1.0 - xm.powf(1.7));
    let tracked = upper + (lower - upper) * ((ly + 1.0) / 2.0).clamp(0.0, 1.0).powf(1.0 + s.open_mix * 0.12);
    let straight = cy + ly * h / 2.0;
    let y = straight + (tracked - straight) * smooth(s.open_mix);
    let back = rotate([x - s.center_x, y - cy], [0.0, 0.0], roll);
    [s.center_x + back[0], cy + back[1]]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slower_ease_holds_her_mouth_shut_longer() {
        // A slower ease (1 against her rest 0.45) opens it less for the same opening, and keeps
        // the closed mouth drawn longer; a quicker one (0) opens it more.
        let mut d = Driver::default();
        d[Key::mouthOpen] = 0.4;
        let rest = open_mix(&d);
        d[Key::mouthEase] = 1.0;
        assert!(open_mix(&d) < rest, "{} {rest}", open_mix(&d));
        d[Key::mouthEase] = 0.0;
        assert!(open_mix(&d) > rest);
        d[Key::mouthOpen] = 0.1;
        let quick = mouth_scores(&d);
        d[Key::mouthEase] = 1.0;
        assert!(mouth_scores(&d)[0] > quick[0], "{:?} {quick:?}", mouth_scores(&d));
    }

    #[test]
    fn rigid_arm_variant_skips_pose_corrections() {
        let playback = Playback::read(&crate::tests_support::manifest_of(vec![
            crate::tests_support::layer_json(&serde_json::json!({
                "name": "arm-wave-L", "role": "arm-variant", "group": "head", "side": "L", "fade": "armVariant", "phys": null,
                "x": 140.0, "y": 120.0, "w": 20.0, "h": 20.0, "z": 0, "depth": 1,
                "atlas": {"x": 0.0, "y": 0.0, "w": 0.5, "h": 0.5}, "strands": []
            })),
        ]))
        .unwrap();
        let profile: crate::package::ShellProfile = serde_json::from_value(serde_json::json!({
            "version": 1, "source": "anchor-derived", "enabled": true, "blend": 0.5,
            "head": {"centerX": 150.0, "centerY": 130.0, "radiusX": 110.0, "radiusY": 120.0, "radiusZ": 90.0},
            "hair": {"centerX": 150.0, "centerY": 120.0, "radiusX": 125.0, "radiusY": 135.0, "radiusZ": 95.0, "frontGap": 0.18, "frontBulge": 1.0, "backDepth": 0.35, "crownRound": 0.22,
                     "hairlinePin": {"enabled": false, "mode": "rectangle", "centerX": 0.0, "centerY": -0.45, "halfWidth": 1.1, "halfHeight": 0.32, "feather": 0.06}},
            "faceProfile": {"enabled": true, "startY": 60.0, "endY": 200.0, "points": [{"v": 0.1, "z": 0.1}]},
            "torso": {"enabled": false, "blend": 0, "centerX": 150, "radiusX": 100, "radiusZ": 60},
            "poseCorrections": [{
                "surface": "head",
                "at": {"angleX": 1.0},
                "patches": [{"x": 0.0, "y": 0.0, "radiusX": 1.0, "radiusY": 1.0, "dx": 0.1, "dy": 0.1}]
            }]
        }))
        .unwrap();
        assert!(Correction::bind(&profile, Some(Mode::Head), &playback.layers[0], &[[150.0, 130.0]]).is_empty());
        let mut non_rigid = playback.layers[0].clone();
        non_rigid.role = "face".into();
        non_rigid.fade = None;
        assert_eq!(Correction::bind(&profile, Some(Mode::Head), &non_rigid, &[[150.0, 130.0]]).len(), 1);
    }

    #[test]
    fn her_face_takes_up_the_corrections_her_shell_carries() {
        // `Figure::new` binds each part to the pose corrections of its surface (`RigPoseCorrection.bind`).
        let mut shell = crate::tests_support::quiet_shell();
        shell["enabled"] = serde_json::json!(true);
        shell["blend"] = serde_json::json!(0.5);
        shell["poseCorrections"] = serde_json::json!([{"surface": "head", "at": {"angleX": 1.0, "angleY": 0.5},
            "patches": [{"x": 0.0, "y": 0.0, "radiusX": 1.0, "radiusY": 1.0, "dx": 0.1, "dy": 0.1}]}]);
        let mut manifest: serde_json::Value = serde_json::from_slice(&crate::tests_support::manifest_of(vec![crate::tests_support::layer_json(&serde_json::json!({
            "name": "face", "role": "face", "group": "head", "side": null, "fade": null, "x": 90.0, "y": 60.0, "w": 120.0, "h": 140.0
        }))]))
        .unwrap();
        manifest["anime25dPlayback"]["shellProfile"] = shell;
        let playback = Playback::read(&serde_json::to_vec(&manifest).unwrap()).unwrap();
        let mesh = Mesh::build(&playback).unwrap();
        assert_eq!(Figure::new(&playback, &mesh).parts[0].corrections.len(), 1);
    }
}

#[cfg(test)]
mod oracle {
    use super::*;
    use crate::tests_support::{driver_from_ts, figure_oracle, layer_json, manifest_of};

    #[test]
    fn her_eyes_deform_as_the_typescript_player_does() {
        // layerDeformation.ts's deformAnime25DEyeFeaturePoint on the TypeScript runtime (fixtures/figure-oracle.json).
        let oracle = figure_oracle();
        let o = &oracle["eyePoints"];
        let layers: Vec<serde_json::Value> = o["layers"].as_array().unwrap().iter().map(layer_json).collect();
        let playback = Playback::read(&manifest_of(layers)).unwrap();
        let eye = playback.anchors.eye(Side::Left).unwrap();
        let f = o["faceScale"].as_f64().unwrap() as f32;
        let points: Vec<[f32; 2]> = o["points"].as_array().unwrap().iter().map(|p| [p[0].as_f64().unwrap() as f32, p[1].as_f64().unwrap() as f32]).collect();
        let mut worst = 0.0f32;
        for case in o["cases"].as_array().unwrap() {
            let index = playback.layers.iter().position(|l| l.name == case["layer"].as_str().unwrap()).unwrap();
            let part = part(&playback.layers[index], &playback.anchors);
            let d = driver_from_ts(&case["expression"]);
            let r = &case["iris"];
            let n = |k: &str, or: f64| r.get(k).and_then(|v| v.as_f64()).unwrap_or(or) as f32;
            let iris = IrisFrame { scale: [n("x", 1.0), n("y", 1.0)], swell: n("swell", 0.0), highlight: [n("highlightX", 0.0), n("highlightY", 0.0)], highlight_scale: n("highlightScale", 1.0) };
            let side = match part.kind {
                Kind::Lid(s) | Kind::Iris(s) | Kind::EyeClose(s) | Kind::Brow(s) => s,
                other => panic!("{other:?}"),
            };
            for (p, want) in points.iter().zip(case["points"].as_array().unwrap()) {
                let open = eye_open(&d, side);
                let got = if let Kind::Brow(_) = part.kind { brow_point(&part, side, &d, open, f, *p) } else { eye_point(&part, eye, &d, open, f, &iris, None, *p) };
                for (g, w) in got.iter().zip(want.as_array().unwrap()) {
                    let err = (*g as f64 - w.as_f64().unwrap()).abs() as f32;
                    worst = worst.max(err);
                    assert!(err < 2e-4, "{} {} {:?}: {p:?} → {got:?}, want {want}", case["layer"], case["expression"], case["iris"]);
                }
            }
        }
        eprintln!("eye points: worst {worst} px");
    }
}
