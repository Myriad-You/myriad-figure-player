//! Her figure drawn frame by frame from a driver (`RigScenePlayer`, `RigPhysicalMotion`,
//! `RigVisibleMotion`): her jaw and mouths, her head on its ball (`turn`), her torso, posture and
//! chest, her arms and bones, her hair swaying after them (`hair`), what she wears riding on
//! her, and each layer's opacity. What moves her (the driver, as followed and weighted) is given
//! each frame; nothing here decides it. Pure values.

#[path = "../pose/stage_pose.rs"]
pub(crate) mod pose;
#[path = "stage_swap.rs"]
mod swap;
pub use pose::PoseFrame;
use std::f32::consts::TAU;

use crate::arm::Arms;
use crate::chest::Chest;
use crate::driver::{Driver, Key};
use crate::earwear::{Earwear, Pieces};
use crate::envelope::Profile;
use crate::face::{CLOSE, FaceFrame, Figure, MANIAC, MATERIALS, OPEN, PARTED_BY, Stickers, covered, head_point, head_roll, mouth_scores, open_mix, regular_mouth, smooth, strongest};
use crate::figure::Body;
use crate::hair::{Hair, HairFrame};
use crate::arm3d::reach::Aim;
use crate::hit::{Hit, Region};
use crate::loop_rate::Air;
use crate::mesh::Mesh;
use crate::mouth::{ContinuousMouth, MouthTexture};
use crate::own_features::Covering;
use crate::package::{Atlas, Eye, Layer, Playback, Side};
use crate::posture::{Field, Posture};
use crate::rebound::IrisRebound;
use crate::torso::{self, Torso};
use crate::turn::HeadTurn;
use crate::volume::Volumes;

/// What the shaders take for one frame, besides the vertex positions.
#[derive(Debug, Clone, PartialEq)]
pub struct Pose {
    /// `(pivot.x, pivot.y, bend height, angle)`: the body's roll about its pivot (`RigBodyPose`).
    pub bend: [f32; 4],
    /// `(center x, upper y, lower y, amount)`: her upper body's rise (`RigBodyLift`).
    pub lift: [f32; 4],
    /// `(shoulder y, scale − 1, shift, 0)`: her upper body's pitch (`RigBodyLift.pitchCoefficients`).
    pub pitch: [f32; 4],
    /// Per layer: `(opacity, iris side 0/1 left/2 right, mask side 0/1/2, mask weight)`.
    pub layers: Vec<[f32; 4]>,
    /// Per layer: its colour multiple `(r, g, b, 1)`.
    pub tints: Vec<[f32; 4]>,
    /// The thinking sticker by her head, while it shows.
    pub sticker: Option<Sticker>,
    /// `(seconds, eyeCry)`: how far she cries, and the clock her tears run on.
    pub cry: [f32; 2],
    /// Layers seen from behind her face as her head turns them away, and 1: her face hides what of them they share; past
    /// it they are drawn in their own places, whole. (Any other share but 0, as an older pose may have, is drawn as 1.)
    pub behind: Vec<(usize, f32)>,
    /// The layers in the order to draw them, when not as stacked: her neck over her open top
    /// (`RigNeckSurfaceLayout`), and standing, her freer leg over the other (`RigLegOrder`).
    pub order: Option<Vec<usize>>,
    /// How far each of her package's switches has moved its layers from their place in `order`, 0…1 (docs/format.md
    /// §5.15.1); empty for a package without any, and then none is moved.
    pub switched: Vec<f64>,
    /// Her painted mouth, for its block of the atlas, when she has one.
    pub mouth: Option<MouthTexture>,
    /// Her gesture arms modelled in 3D, drawn over her (`drawModelled`).
    pub arms: Vec<crate::arm3d::arms::Draw>,
    /// Gesture layers drawn in their hosts' places, with pictures of their own.
    pub follow: Vec<crate::arm3d::arms::Follow>,
    /// Her layers drawn in their own place with a picture of their own: a layer a cloth is lifted
    /// off, without it.
    pub worn: Vec<(usize, crate::arm3d::picture::Tex)>,
    /// How much of her brows is drawn again over her front hair, over her face's skin only: none at
    /// rest; raised, lowered or knit, they show through the bangs (faceFrames.ts `browOverHair`).
    pub brows_over_hair: f32,
    /// The stage's clock this frame, in seconds: what moves her light's atmosphere.
    pub time: f64,
    /// Her jewellery's glints showing now, each drawn right after its piece (`crate::glint`).
    pub glints: Vec<crate::glint::Draw>,
}

/// The little turning ring by her head while she thinks (`RigThinkingSticker.Sample`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sticker {
    /// Its centre in canvas pixels, as drawn: on her body's roll and breath.
    pub at: [f32; 2],
    /// Half its side, in canvas pixels.
    pub size: f32,
    /// How far it shows, 0 to 1.
    pub amount: f32,
    /// Where its sweep has turned to, in radians.
    pub phase: f32,
}

/// Which drawn mouth is called for, and the one it is taking over from (`MouthTransitionController`): a mouth takes over
/// only when clearly ahead, over 0.08 s.
#[derive(Debug, Clone)]
pub(crate) struct Mouths {
    active: usize,
    previous: usize,
    since: f64,
}

const HANDOFF: f64 = 0.08;

impl Mouths {
    /// Shut, and long so.
    pub(crate) fn new() -> Mouths {
        Mouths { active: CLOSE, previous: CLOSE, since: f64::NEG_INFINITY }
    }

    /// Each regular mouth's opacity: shut, open, wide, round, narrow; the maniac's is drawn over them (`mouthLayerMix`).
    /// With her mouth painted as it moves (`continuous`), the open one takes every open shape.
    pub(crate) fn opacities(&mut self, d: &Driver, t: f64, continuous: bool) -> [f32; 5] {
        let scores = mouth_scores(d);
        let best = strongest(&scores);
        if best != self.active && f64::from(scores[best]) > f64::from(scores[self.active]) + margin(best, self.active) {
            // Turning back before a handoff is half done keeps the mouth it came from.
            if (t - self.since) / HANDOFF >= 0.5 {
                self.previous = self.active;
            }
            self.active = best;
            self.since = t;
        }
        let h = ((t - self.since) as f32 / HANDOFF as f32).clamp(0.0, 1.0);
        // Under the maniac's, the one called for most but for it, with no lead to take (`regularMouthMaterial`).
        let under = if self.active == MANIAC { regular_mouth(d) } else { self.active };
        let painted = |m: usize| if continuous && m != CLOSE && m != MANIAC { OPEN } else { m };
        let (under, previous) = (painted(under), painted(self.previous));
        // Only one open shape hands over to another (`OpacityFrame.opacity`): the shut mouth comes
        // at once, an open one as her lips part, and the shut one lingers as they do.
        let handing = h < 1.0 && under != CLOSE && previous != under && previous != CLOSE && previous != MANIAC;
        let mix = open_mix(d);
        let parting = smooth(mix / PARTED_BY);
        let mut out = [0.0; 5];
        if under == CLOSE {
            out[CLOSE] = 1.0;
        } else {
            out[under] = parting * if handing { smooth(2.0 * h) } else { 1.0 };
            if handing {
                out[previous] = parting * (1.0 - smooth(2.0 * h - 1.0));
            }
            out[CLOSE] = 1.0 - smooth(mix / 0.3);
        }
        out
    }
}

/// How far ahead a mouth must be to take over from another (`switchMargin`): a narrow mouth only
/// clearly, so a passing "u" does not flicker.
fn margin(first: usize, second: usize) -> f64 {
    const NARROW: usize = 4;
    const ROUND: usize = 3;
    if first == CLOSE || second == CLOSE {
        0.04
    } else if first == NARROW && second != MANIAC {
        0.3
    } else if first == MANIAC || second == MANIAC {
        0.055
    } else if first == ROUND || second == ROUND {
        0.08
    } else if second == NARROW {
        0.07
    } else {
        0.08
    }
}

/// What moves her this frame, as the stage is given it (`RigPhysicalMotion.Input`,
/// `RigVisibleMotion.Input`).
#[derive(Debug, Clone, Copy)]
#[non_exhaustive]
pub struct StageFrame<'a> {
    /// Seconds since she began.
    pub t: f64,
    /// Seconds since the last step, a twentieth at most (`FigurePlayer::tick` cuts a longer frame into so many).
    pub elapsed: f64,
    /// Her driver as drawn: followed, carried with its weight, her blink in it.
    pub driver: &'a Driver,
    /// Her driver as followed, before its weight (`RigMotionPlayer`'s torso and posture read it).
    pub followed: &'a Driver,
    /// What her driver was aimed at this frame, within her motion envelope.
    pub target: &'a Driver,
    /// How much of each directed body control is directed, as followed (`directedAuthority`):
    /// `torsoTurn`, `bodyLift`, `bodyPitch`, `armRaiseL`/`R`, `armSwingL`/`R`.
    pub authority: &'a Driver,
    /// Opens her jaw a little wider than her mouth asks, 0 to 1 (a tenth wider at 1).
    pub jaw_boost: f32,
    /// How her sticker faces' drawings move. None, as the basic driving has it
    /// (`stickerFaceMotion` null): each is drawn as it is.
    pub stickers: Option<&'a Stickers>,
    /// How far their pulses bob her head (canvas pixels at face scale 1): 0 without sticker motion.
    pub head_offset: f32,
    /// How far the thinking sticker by her head shows, 0 to 1.
    pub spinner: f32,
    /// How much of her silly face's own mouth is drawn (`sillyMouthShare`).
    pub sticker_mouth_share: f32,
    /// She is idle (not held for a picture): breath lifts her, a breeze stirs her hair.
    pub idle: bool,
    /// Her posture breathes (idle, or speaking).
    pub breathing: bool,
    /// She breathes at all (the driver's `breathing`): off, her head and body ease to mid-breath
    /// and stay there, her chest holds, and `breathing` lifts nothing.
    pub breath: bool,
    /// Her physics (the driver's `physics`): off, her hair, her chest's volume, her soft parts,
    /// her arms' swing, her standing body's give and her earrings hold still as she is posed.
    pub physics: bool,
    /// The loop a modelled arm's held sway and wave and the breeze come round in, seconds; 0 for none
    /// (`FigurePlayer::set_loop`).
    pub loop_seconds: f64,
}

/// Nothing of her body directed: each control at rest, its weight none.
static NO_DIRECTION: std::sync::LazyLock<Driver> = std::sync::LazyLock::new(Driver::default);

impl<'a> StageFrame<'a> {
    /// A frame that draws `driver` as it is: followed, aimed and drawn the same, nothing directed,
    /// her jaw as her mouth asks, her sticker faces still, no thinking sticker, her own silly mouth
    /// drawn, idle and breathing, in no loop. Set the other fields on it as a driving has them.
    pub fn new(t: f64, elapsed: f64, driver: &'a Driver) -> StageFrame<'a> {
        StageFrame {
            t,
            elapsed,
            driver,
            followed: driver,
            target: driver,
            authority: &NO_DIRECTION,
            jaw_boost: 0.0,
            stickers: None,
            head_offset: 0.0,
            spinner: 0.0,
            sticker_mouth_share: 1.0,
            idle: true,
            breathing: true,
            breath: true,
            physics: true,
            loop_seconds: 0.0,
        }
    }
}

/// Her jewellery with highlights, in the order the reference takes them: as her layers are
/// compiled, with what hangs at her neck lifted over it (`liftNeckOverBody`), which seeds and
/// orders the glints.
fn glint_order(playback: &Playback) -> Vec<(usize, Vec<crate::glint::Spot>)> {
    let mut found = playback.glints.clone();
    if let Some(order) = playback.neck.as_ref().map(|n| &n.order).filter(|o| o.len() == playback.layers.len()) {
        found.sort_by_key(|(layer, _)| order.iter().position(|l| l == layer).unwrap_or(usize::MAX));
    }
    found
}

/// Her figure on the stage: everything of her that is drawn, and moves as it is carried.
#[derive(Debug, Clone)]
pub struct Stage {
    figure: Figure,
    /// Her drawn gesture arms, raised flat (`armVariantPresenter`), and those carrying a 3D model,
    /// played as it (`Arm3DSide`).
    gestures: crate::gesture::Gestures,
    pub(crate) modelled: crate::arm3d::arms::Arms,
    /// How far she may move as drawn: her collar, her clothes, a hand on her head (`RigMotionEnvelope`).
    envelope: Profile,
    /// How far the package's switches have moved its layers.
    switches: crate::draw_switches::DrawSwitches,
    /// Which of her two closed-eye drawings shows (`RigClosedEyePresentation`).
    closed_eyes: ClosedEyes,
    /// How much head turn a directed torso turn brings with it (`RigBodyTurnKeyforms.headRidesBody`).
    head_rides_body: f64,
    /// Her upper body's own rise and pitch (`RigBodyLift.Motion`).
    posture: Posture,
    rebound: IrisRebound,
    /// How far her brows show through her hair, eased in time, and the clock it was last eased at.
    brows: (f64, Option<f64>),
    jaw: (f64, f64),
    /// How much of her breath comes through (`breathWeight`): 1 while she breathes, easing to 0
    /// (mid-breath) while she does not; none until her first frame, which takes it as it is.
    breath: Option<f64>,
    mouths: Mouths,
    turn: HeadTurn,
    /// How far her head ball has come in since she appeared (`shellActivation`): it reaches 1 in 0.125 s.
    activation: f64,
    hair: Hair,
    /// A package just taken in place of another (`Stage::carry_on`): her hair and what hangs from her, made anew, are
    /// left to hang still from where her next step finds them (bodyFrames.ts `hangsStill`), once.
    hangs_still: bool,
    earwear: Earwear,
    /// The pieces cut out of the layers they were drawn into.
    pieces: Pieces,
    /// A split garment's pieces that swing on their own as what they are, by layer (`piecePhysics`).
    swings: Vec<(usize, crate::piece_swing::PiecePhysics)>,
    /// What swings over its carry by chains the package gives it.
    carried_swings: Vec<crate::carried_swing::CarriedSwing>,
    /// Her mouth painted as it moves, if her rig's speaking mouths were made up.
    painted_mouth: Option<ContinuousMouth>,
    torso: Torso,
    chest: Option<Chest>,
    /// Her bones, if she stands full length.
    body: Option<Body>,
    /// A bust's arms, which she lifts and carries (a standing figure's hang from her bones).
    arms: Option<Arms>,
    /// How her head and full-size sleeves give as they are carried.
    volumes: Volumes,
    /// Her bare arms held to the shoulders they lie on.
    shoulders: Vec<crate::contact::Contact>,
    /// Her accessories held rigid on what they are on.
    attachments: Vec<crate::attach::Attachment>,
    /// Her hair and arms cut off with her top, cut where it is.
    crops: Vec<crate::contact::Crop>,
    /// The last frame as drawn, for finding what of her a pointer is on.
    drawn: Option<Drawn>,
    /// Each layer carried whole by a transform, and that transform this frame (`layerTransform`): what a pose says of it
    /// in place of its vertices. Every other layer's vertices are where they are drawn.
    whole: Vec<pose::Whole>,
    positions: Vec<[f32; 2]>,
    /// Her jewellery catching the light now and then.
    glints: crate::glint::Glints,
    /// The positions before her hair sways.
    base: Vec<[f32; 2]>,
    /// Her head's, in double before they are rounded for `positions` (`deformLayerVertices`' point).
    exact: Vec<[f64; 2]>,
    /// Standing, her hair's roots on her bones as they stood while her physics stepped.
    roots: Vec<[f32; 2]>,
    /// Her vertices as they rest this frame, a gesture arm held on what it rides lifted in them (`Gestures::lift_rest`);
    /// empty while she has none.
    lifted: Vec<[f32; 2]>,
}

/// The last frame as drawn, but for where its vertices are (`Stage::positions`).
#[derive(Debug, Clone)]
struct Drawn {
    pose: Pose,
    lift: Field,
    /// How far she leans and how deep her trunk is there, as `lift.pitch` is worked out from (`bodyLift.pitch`, `depth`).
    pitch: (f64, f64),
    /// Her driver as it was drawn.
    driver: Driver,
}

/// The screen's map of a layer drawn where its vertices are.
const IDENTITY: [f32; 9] = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];

/// Below this opacity a layer is hidden, and not worked out (`HIDDEN_OPACITY`).
const HIDDEN_OPACITY: f32 = 0.004;

/// Whether a layer at `opacity` is shown, and worked out this frame (`shouldDeformLayer`): an eye's white is, to mask
/// its iris.
pub(crate) fn shows(layer: &Layer, opacity: f32) -> bool {
    opacity >= HIDDEN_OPACITY || layer.name.starts_with("eyewhite")
}

/// A split garment's pieces that swing on their own (`pieceSwing`): each with a moving part drawn alone in its layer, or
/// given chains by its package, as what is worn may be. All of them, as the web gives each its `piecePhysics`; of them
/// only those given chains or deformed vertex by vertex (`crate::piece_swing::deformed_by_vertex`) ever swing.
fn swings(playback: &Playback, mesh: &Mesh) -> Vec<(usize, crate::piece_swing::PiecePhysics)> {
    let face = &playback.anchors.face;
    let label = |piece: Option<&str>| playback.pieces.as_ref()?.pieces.iter().find(|p| Some(p.id.as_str()) == piece)?.label.as_deref();
    playback
        .layers
        .iter()
        .enumerate()
        .filter_map(|(index, layer)| {
            let range = mesh.ranges.get(index)?.clone()?;
            let span = mesh.spans.get(index)?;
            let indices: Vec<u32> = mesh.indices[span.start as usize..span.end as usize].iter().map(|&i| i - range.start as u32).collect();
            let swing = crate::piece_swing::for_layer(layer, playback.part_profile.as_ref(), label(layer.piece.as_deref()), &mesh.rest[range], &indices, [face.y0 as f64, face.y1 as f64])?;
            Some((index, swing))
        })
        .collect()
}

impl Stage {
    /// The outline her head turns about (`HeadTurn`'s).
    #[cfg(test)]
    pub(crate) fn face_outline(&self) -> Option<&crate::turn::Silhouette> {
        self.turn.silhouette.as_ref()
    }

    /// Her figure with `mesh` (`Mesh::build` of `playback`); `atlas`: her pixels as bound, which her body, arms and
    /// accessories are read by. Her head turns about her face's outline as read at load (`Playback::face_outline`),
    /// whether or not `atlas` is given, and without one does not turn: a playback `Rig::read` did not read (one from
    /// `Playback::read` alone) has none of what is read at load, that outline among it, and does not turn its head.
    pub fn new(playback: &Playback, mesh: &Mesh, atlas: Option<&Atlas>) -> Stage {
        let mut body = Body::new(playback, &mesh.ranges, &mesh.rest, atlas);
        let earwear = Earwear::new(playback, mesh, atlas);
        let mut pieces = Pieces::new(playback, mesh);
        let mut swings = swings(playback, mesh);
        // A side whose gesture arms carry a model plays them as it, and raises flat those that carry none. Its picture's
        // foot is not followed by what swings on its own, as the web's layers have it (`piecePhysics`, `earwearPhysics`).
        let modelled = atlas.map_or_else(Default::default, |atlas| {
            crate::arm3d::arms::Arms::bind(playback, mesh, atlas, |layer| swings.iter().any(|(l, _)| *l == layer) || earwear.hangs(layer) || pieces.holds(layer))
        });
        swings.retain(|(layer, swing)| swing.given || crate::piece_swing::deformed_by_vertex(playback, &playback.layers[*layer]));
        let crops = crate::contact::Crop::bind_all(playback, mesh, body.is_some());
        let mut attachments = crate::attach::Attachment::bind_all(playback, mesh, |layer| earwear.hanging(layer));
        let whole = pose::Whole::of_all(playback, mesh, &modelled.gestures(), &attachments, |layer| earwear.hanging(layer), |layer| pieces.holds(layer), |layer| swings.iter().any(|(l, swing)| *l == layer && swing.given));
        // Standing, an anchor on none of its host's triangles is turned by its host's key and limb column as bound at it
        // (`bindAttachmentRide`).
        if let Some(body) = &body {
            for lone in attachments.iter_mut().flat_map(|a| a.lones()).chain(pieces.lones()) {
                lone.bones = Some(body.rebind(playback, lone.host, &lone.points()));
            }
        }
        // A standing figure's piece held rigid on a limb, turning by no keys of its own and not
        // hanging, stands with that limb instead of riding its anchor (`standOnLimb`).
        if let Some(body) = body.as_mut() {
            attachments.retain(|a| {
                let layer = a.layer();
                let host = playback.attachments.iter().find(|(l, _)| *l == layer).and_then(|(_, held)| match held {
                    crate::attach::Held::Rigid(hold) => Some(hold.host),
                    crate::attach::Held::Bridge { .. } => None,
                });
                let Some(host) = host.filter(|_| !earwear.hangs(layer) && !a.turned()) else { return true };
                let Some(range) = mesh.ranges[layer].clone() else { return true };
                !body.ride(layer, host, &playback.layers, &playback.limbs, &mesh.rest[range])
            });
        }
        let carried: Vec<usize> = attachments.iter().map(|a| a.layer()).collect();
        // What is held on something swings by the chains it is given over its carry, as does what is carried whole.
        let (over, swings): (Vec<_>, Vec<_>) = swings.into_iter().partition(|(layer, swing)| swing.given && (carried.contains(layer) || !pose::local_dynamic(playback, &playback.layers[*layer])));
        let carried_swings = over.into_iter().filter_map(|(layer, swing)| crate::carried_swing::CarriedSwing::new(layer, swing, &attachments, mesh)).collect();
        let gestures = crate::gesture::Gestures::new(playback, &mesh.ranges, &mesh.rest, &modelled.gestures(), |layer| carried.contains(&layer));
        let arms = body.is_none().then(|| Arms::new(&playback.layers, &playback.anchors, &mesh.ranges, &mesh.rest, atlas, crate::arm::BUST));
        let linked = atlas.is_some_and(|atlas| crate::arm::linked(&playback.layers, atlas));
        let mut figure = Figure::new(playback, mesh);
        if linked {
            figure.link_sleeves(&playback.layers);
        }
        let envelope = Profile::derive(
            playback.layers.iter().map(|l| l.role.as_str()),
            playback.outfit,
            linked,
            atlas.is_some_and(|atlas| crate::arm::on_head(&playback.layers, &playback.anchors, atlas)),
            playback.turn_keyforms.is_some(),
        );
        let volumes = Volumes::new(&playback.anchors.face, arms.as_ref().or(body.as_ref().map(|b| b.arms())));
        Stage {
            turn: HeadTurn::new(playback.face_outline.clone(), playback.turn_keyforms.is_some()),
            activation: 0.0,
            hair: Hair::new(playback, mesh),
            hangs_still: false,
            earwear,
            attachments,
            pieces,
            swings,
            carried_swings,
            painted_mouth: playback.continuous_mouth.clone().map(ContinuousMouth::new),
            torso: Torso::default(),
            chest: Chest::new(playback),
            body,
            arms,
            volumes,
            shoulders: crate::contact::Contact::bind_all(playback, mesh),
            crops,
            drawn: None,
            whole,
            base: Vec::new(),
            exact: Vec::new(),
            roots: Vec::new(),
            lifted: if gestures.carries() { mesh.rest.clone() } else { Vec::new() },
            figure,
            gestures,
            modelled,
            envelope,
            switches: Default::default(),
            closed_eyes: ClosedEyes::new(playback),
            head_rides_body: head_rides_body(playback),
            posture: Posture::default(),
            rebound: IrisRebound::new(),
            brows: (0.0, None),
            jaw: (0.0, 0.0),
            breath: None,
            mouths: Mouths::new(),
            positions: Vec::new(),
            glints: crate::glint::Glints::new(&glint_order(playback), &mesh.rest, &mesh.indices, &mesh.spans, playback.anchors.face.x1 as f64 - playback.anchors.face.x0 as f64, |layer| playback.layers[layer].name.clone()),
        }
    }

    /// What a package taken in place of another settles and hangs still: her standing body's steps left settling, each
    /// lock's steps left hanging still, and each earring's and cut piece's frames.
    #[cfg(test)]
    pub(crate) fn settling(&self) -> (Option<u8>, Vec<u8>, Vec<u8>) {
        (self.body.as_ref().map(|b| b.settling().0), self.hair.hanging(), self.earwear.hanging_frames(&self.pieces))
    }

    /// She stands full length, on her bones.
    pub fn standing(&self) -> bool {
        self.body.is_some()
    }

    /// What each side (`[L, R]`) shows or is raising now, modelled or drawn; `None` while down or going down
    /// (`Anime25DArmVariants.raised`).
    pub fn raised(&self) -> [Option<&str>; 2] {
        let modelled = self.modelled.raised();
        let drawn = self.gestures.raised();
        [0, 1].map(|i| modelled[i].or(drawn[i]))
    }

    /// The gestures each side (`[L, R]`) was drawn with (`armVariantGestures`).
    pub fn arm_gestures(&self) -> [Vec<&str>; 2] {
        let mut gestures = self.modelled.gestures().map(Option::unwrap_or_default);
        for (own, flat) in gestures.iter_mut().zip(self.gestures.gestures()) {
            own.extend(flat);
        }
        gestures
    }

    /// Puts `side`'s hand where `aim` says (from its shoulder, in arm lengths), from wherever the arm is and whatever
    /// the driver asks; none lets it follow the driver again (`aimArm`). Led a little each frame the hand is there at
    /// once; moved far at once the arm goes there. A hand drawn on the face goes with the face too, near where it was drawn
    /// on it. Only a modelled gesture arm can.
    pub fn aim_arm(&mut self, side: Side, aim: Option<Aim>) {
        self.modelled.aim(side as usize, aim);
    }

    /// The aim that holds `side`'s arm where its `gesture` holds it (as drawn, or its `held` off that), a place to start an aim from (`armGestureAim`); none
    /// for a gesture it was not drawn with, or an arm not modelled.
    pub fn arm_gesture_aim(&self, side: Side, gesture: &str) -> Option<Aim> {
        self.modelled.aim_of(side as usize, gesture)
    }

    /// What each side (`[L, R]`) shows or is raising now of the gestures raised flat (not modelled).
    pub fn raised_drawn(&self) -> [Option<&str>; 2] {
        self.gestures.raised()
    }

    /// Standing, she leans as her weight shifts (`RigPoseInertia`'s lean).
    pub fn leans(&self) -> bool {
        self.body.as_ref().is_some_and(|b| b.leans())
    }

    /// How far she may move as drawn (`RigMotionEnvelope`): a target is projected into it before
    /// it is followed.
    pub fn envelope(&self) -> &Profile {
        &self.envelope
    }

    /// The arms a driving may direct: a bust's bound arms where her outfit lets them move; a
    /// standing figure's arms hang and go as her body carries them.
    pub fn directed_arms(&self, playback: &Playback) -> Vec<&'static str> {
        self.arms.as_ref().filter(|_| self.envelope.moves_arms() && playback.anchors.ground_y.is_none()).map_or(Vec::new(), |a| a.bound())
    }

    /// How much head turn a directed torso turn brings with it (`headRidesBody`).
    pub fn head_rides_body(&self) -> f64 {
        self.head_rides_body
    }

    /// How far her hair swings now, in canvas pixels.
    pub fn hair_swing(&self) -> f64 {
        self.hair.swing()
    }

    /// The layers of her drawn arms that swing as modelled meshes (a bust's, unless her hands touch).
    pub(crate) fn swung_arms(&self) -> Vec<usize> {
        self.arms.as_ref().map_or_else(Vec::new, Arms::layers)
    }

    /// Her second closed-eye drawings' share, left and right, and her irises' rebound, as last stepped.
    #[cfg(test)]
    pub(crate) fn eyes(&self) -> ([f64; 2], [f32; 6]) {
        (self.closed_eyes.mix, self.rebound.frame())
    }

    /// Where her head's soft volume last hung from (her chin as carried for it).
    #[cfg(test)]
    pub(crate) fn chin(&self) -> Option<[f64; 2]> {
        self.volumes.chin()
    }

    /// Where `layer`'s arm hangs from now.
    #[cfg(test)]
    pub(crate) fn shoulder(&self, layer: usize) -> Option<[f64; 2]> {
        self.arms.as_ref().or(self.body.as_ref().map(|b| b.arms())).and_then(|a| a.shoulder(layer))
    }

    /// Whether `layer` rides the anchor it is held at (`attachment`), not standing with a limb.
    #[cfg(test)]
    pub(crate) fn rides_anchor(&self, layer: usize) -> bool {
        self.attachments.iter().any(|a| a.layer() == layer)
    }

    /// Whether `layer` stands with a limb of hers, as a column of its own (`standOnLimb`).
    #[cfg(test)]
    pub(crate) fn stands_with_limb(&self, layer: usize) -> bool {
        self.body.as_ref().is_some_and(|b| b.column(layer).is_some())
    }

    /// What rides `host` (`attachmentDependents`): what is held on it (an accessory, either end of a bridge), what was
    /// cut out of it, and on her torso her bare arms lying on her top and what is cut off at its edge.
    pub(crate) fn riders(&self, playback: &Playback, host: usize) -> Vec<usize> {
        let mut riders: Vec<usize> = self.attachments.iter().filter(|a| a.hosts().contains(&Some(host))).map(|a| a.layer()).collect();
        let name = &playback.layers[host].name;
        riders.extend(playback.layers.iter().enumerate().filter(|(_, l)| l.cut.as_ref().is_some_and(|c| &c.from == name)).map(|(i, _)| i));
        if playback.shoulders.as_ref().is_some_and(|s| s.torso == host) {
            riders.extend(self.shoulders.iter().map(|c| c.layer()).chain(self.crops.iter().map(|c| c.layer())));
        }
        riders
    }

    /// Every vertex's position as last drawn.
    pub fn positions(&self) -> &[[f32; 2]] {
        &self.positions
    }

    /// What of her is at `point` on her canvas as she was last drawn (`RigTouchPicking`); none
    /// before she is first drawn.
    pub fn region_at(&self, playback: &Playback, mesh: &Mesh, atlas: &Atlas, point: [f32; 2]) -> Option<Region> {
        self.hit_at(playback, mesh, atlas, point)?.region
    }

    /// `region_at`, with which of her layers it is and where on it (`hitTestTouch`).
    pub fn hit_at(&self, playback: &Playback, mesh: &Mesh, atlas: &Atlas, point: [f32; 2]) -> Option<Hit> {
        if self.positions.len() != mesh.rest.len() {
            return None;
        }
        let Drawn { pose, lift, .. } = self.drawn.as_ref()?;
        // In her own order, not her legs' as they pass (`touchLayers`), but for what her package's switches have moved:
        // part way, where most of it is (`drawnTouchLayers`).
        let shares: Vec<f64> = pose.switched.iter().map(|share| (share + 0.5).floor()).collect();
        let made = |i: usize| mesh.ranges.get(i).is_some_and(Option::is_some);
        let order: Vec<usize> = crate::draw_switches::switched_stack(&crate::pose_key::order(playback), playback.drawing.as_deref(), &shares, made, None).into_iter().map(|(i, _)| i).collect();
        let mut opacities = pose.layers.clone();
        let up = crate::arm3d::touch::touched_at(&pose.arms, point.map(f64::from), &mut opacities);
        let hit = |opacities: &[[f32; 4]], among: &[usize]| crate::hit::hit_at(playback, mesh, &self.positions, opacities, pose.bend, lift, Some(among), atlas, point);
        for (on, over) in &up {
            // (The rest as if hidden: a layer may take another's place, her scalp her face's.)
            let alone = |among: &Vec<usize>| -> Vec<[f32; 4]> { pose.layers.iter().enumerate().map(|(i, l)| if among.contains(&i) { *l } else { [0.0; 4] }).collect() };
            if let Some(hit) = over.iter().filter(|layers| !layers.is_empty()).find_map(|layers| hit(&alone(layers), &order)) {
                return Some(hit);
            }
            if let Some(arm) = on {
                return crate::hit::on_arm(playback, *arm, point);
            }
        }
        hit(&opacities, &order)
    }

    /// One frame: steps everything of her that moves as she is carried, and gives the uniforms
    /// to draw her with; `positions()` then has every vertex.
    pub fn step(&mut self, playback: &Playback, mesh: &Mesh, frame: &StageFrame) -> Pose {
        self.advance(playback, mesh, frame, true).expect("a drawn step gives its pose")
    }

    /// `step` for a substep that is not drawn (stage.ts `tick`: `updateSprings` every substep, `deform` after the last):
    /// her springs go on, and what moves by the frames she is drawn in (her gesture arms, modelled or drawn, what
    /// hangs from her ears and garments, the mouths' handoff, her legs' order, her glints) waits for the next drawn
    /// step. Until that, `positions` and what is touched (`hit_at`, `region_at`) are of no frame: do not read them.
    pub fn substep(&mut self, playback: &Playback, mesh: &Mesh, frame: &StageFrame) {
        self.advance(playback, mesh, frame, false);
    }

    fn advance(&mut self, playback: &Playback, mesh: &Mesh, frame: &StageFrame, drawn: bool) -> Option<Pose> {
        let (t, elapsed, d, target, responded) = (frame.t, frame.elapsed, frame.driver, frame.target, frame.followed);
        let dt = elapsed as f32;
        let standing = self.body.is_some();
        let cuts_others = |layer: usize| playback.drawing.as_ref().is_some_and(|drawing| drawing.cuts_others(layer));
        if let Some(drawing) = &playback.drawing {
            // (At once until she has been drawn: what is first seen is not seen changing places.)
            let dt = if self.drawn.is_some() { elapsed } else { f64::INFINITY };
            self.switches.step(&drawing.switches, d[Key::angleX], d[Key::angleY], dt);
        }
        self.closed_eyes.step(target[Key::eyeOpenL], target[Key::eyeOpenR], elapsed);
        self.jaw = jaw_spring(self.jaw, jaw_goal(d, frame.jaw_boost), elapsed);
        let materials = if drawn { self.mouths.opacities(d, t, self.painted_mouth.is_some()) } else { [0.0; 5] };
        let mut mouth = self.figure.mouth(d);
        if let (true, Some(painted), Some(shape)) = (drawn, &mut self.painted_mouth, &mouth)
            && shape.open_mix > 0.0
        {
            painted.paint(shape.wide as f64, shape.round as f64, shape.narrow as f64);
        }
        let covering = covering(d, frame.sticker_mouth_share);
        let own_face = self.figure.own_now(d, mouth.as_mut(), &covering, self.jaw.0 as f32, t);

        self.turn.update(d[Key::angleX], d[Key::angleY]);
        self.activation = (self.activation + elapsed * 8.0).min(1.0);
        // Her irises give with her lids and gaze, unless a sticker face has her eyes.
        let sticker_eyes = crate::rebound::sticker_eyes(d, target);
        self.rebound.step(elapsed, (d[Key::eyeOpenL] as f32).max(d[Key::eyeOpenR] as f32), d[Key::eyeWide] as f32, [d[Key::eyeX] as f32, d[Key::eyeY] as f32], sticker_eyes);
        // Her torso follows a share of her head's turn and her body's sway (`stepAnime25DTorsoShellRotation`).
        let follow = playback.shell_profile.torso.yaw_follow_scale.unwrap_or(1.0)
            * responded[Key::bodyYaw].clamp(0.0, 1.0);
        // What sways her: her body as she shows it, her breath and weight shift in it.
        let sway = d[Key::body];
        // Her head's own turn: what it took from a directed torso turn is not followed back; that
        // turn is her torso's, as much as it is directed.
        let own = responded[Key::angleX] - responded[Key::torsoTurn] * self.head_rides_body;
        let directed_turn = (responded[Key::torsoTurn], frame.authority[Key::torsoTurn].clamp(0.0, 1.0));
        let yaw = self.torso.step(own, responded[Key::body], elapsed, follow, standing, directed_turn);
        // Held for a picture, she is not idle (the Mac's `idle`): no breath lifts her, no breeze
        // stirs her hair.
        let air = Air { wind: frame.idle, loop_seconds: frame.loop_seconds };
        let breath = self.breathe(frame.breath, elapsed);
        self.posture.step(responded, t, elapsed, frame.breathing, breath);
        let posture = self.posture.field(playback, d, frame.authority[Key::bodyLift].clamp(0.0, 1.0), frame.authority[Key::bodyPitch].clamp(0.0, 1.0));
        // Her chest moves after her head and body, and her top with it as she breathes.
        let chest = self.chest.as_mut().map(|c| c.step(d, t, elapsed, breath, frame.physics));
        let face_frame = FaceFrame {
            driver: d,
            mouth,
            jaw: self.jaw.0 as f32,
            t,
            breath,
            turn: &self.turn,
            activation: self.activation,
            stickers: frame.stickers,
            head_offset: frame.head_offset,
            iris: crate::face::IrisFrame { scale: self.rebound.scale, swell: self.rebound.swell, highlight: self.rebound.highlight, highlight_scale: self.rebound.highlight_scale },
            torso: yaw,
            chest,
            volumes: None,
            body: None,
            own: own_face.as_deref(),
        };
        let bend = bend(playback, d);
        let [px, py, _, roll] = bend;
        let (s, c) = roll.sin_cos();
        let turned = |[x, y]: [f64; 2]| crate::posture::project64(&posture, [px + (x - px) * c - (y - py) * s, py + (x - px) * s + (y - py) * c]);
        // A lock's root as `writeHairRootMotion` carries it: rolled as an offset from where it is
        // rooted, then lifted.
        let rooted = |[x, y]: [f64; 2], [rx, ry]: [f64; 2]| {
            let support = [px + (x - px) * c - (y - py) * s - rx, py + (x - px) * s + (y - py) * c - ry];
            let q = crate::posture::project64(&posture, [support[0] + rx, support[1] + ry]);
            [rx + (q[0] - rx), ry + (q[1] - ry)]
        };
        // Her arms, and her head and sleeves giving, step before she is drawn, from where the rest
        // of her carried her shoulders and chin (`RigSoftBodyMotion.step` in her physics): first
        // her arms' layers alone, for their shoulders.
        let arm_layers: Vec<usize> = self.arms.as_ref().or(self.body.as_ref().map(|b| b.arms())).map_or_else(Vec::new, |a| a.joints().map(|(layer, _, _)| layer).collect());
        // Standing, she leans toward you as directed and as her nod recruits, the way her torso
        // faces, and comes round part after part in a turn she is directed to make: asked first
        // (`prepareHeadFrame`), so that her arms' layers are drawn for their joints in it, each
        // in its own column and coming after her chest as drawn (`writeArmJoint`).
        let lean = crate::figure::Lean {
            pitch: d[Key::bodyPitch],
            recruited: -self.posture.recruited(frame.authority[Key::bodyPitch].clamp(0.0, 1.0)),
            yaw,
            blend: torso::cylinder(playback, self.activation).map_or(0.0, |(_, blend)| blend),
            turn: d[Key::torsoTurn],
        };
        if let Some(body) = &mut self.body {
            body.ask(sway, &lean);
        }
        if !arm_layers.is_empty() {
            let face_frame = FaceFrame { body: self.body.as_ref(), ..face_frame };
            self.figure.deform(playback, mesh, &face_frame, Some(&arm_layers), &mut self.positions, None);
        }
        // Her chin as her head carries it, standing on her chest as it stands while her physics
        // steps, rolled with her body and lifted (`RigHeadWorldPose.project`), and down for her
        // head (`headTilt`).
        let supporting = self.body.as_ref().map(|b| b.supporting(sway));
        let face = &playback.anchors.face;
        let chin = head_point(playback, d, (t, breath), [face.center().0, face.y1], 0.3, frame.head_offset, torso::neck_offset(playback, self.activation, yaw));
        let chin = supporting.as_ref().map_or(chin, |pose| pose.chest.apply(chin));
        let body_tilt = s.atan2(c) + supporting.as_ref().map_or(0.0, |pose| pose.chest.angle());
        let tilt = head_roll(d[Key::angleZ]) + body_tilt;
        // A bust's arms swing from her shoulders as the rest of her carried them, swung as they
        // were the frame before, rolled with her body and lifted with her chest
        // (`RigSoftBodyMotion.support`).
        if let Some(arms) = &mut self.arms {
            let positions = &self.positions;
            let joints: Vec<(usize, [f64; 2])> = arms
                .joints()
                .map(|(layer, joint, pivot)| {
                    let at = mesh.ranges[layer].as_ref().map_or(0, |r| r.start) + joint;
                    let r = [mesh.rest[at][0] as f64, mesh.rest[at][1] as f64];
                    let p = arms.swing(layer, joint, [positions[at][0] as f64, positions[at][1] as f64], r);
                    (layer, turned([pivot[0] + p[0] - r[0], pivot[1] + p[1] - r[1]]))
                })
                .collect();
            let shoulder = |layer: usize| joints.iter().find(|(l, _)| *l == layer).map_or([0.0, 0.0], |(_, p)| *p);
            let shrug = d[Key::armY] * crate::arm::SHRUG * playback.anchors.face_scale as f64;
            arms.step_bust(d, frame.authority, shoulder, roll, shrug, elapsed, frame.physics);
        }
        // Standing, her bones carry all of it: her weight on one foot, the other knee easing, her
        // skirt trailing, her legs turning by their keys; her hair then hangs from where they
        // carried its roots, its locks swinging in the picture (`RigPrimaryMotion`: the bones
        // step before the hair).
        if let Some(body) = &mut self.body {
            let (positions, rest) = (&self.positions, &mesh.rest);
            let joint = |layer: usize, vertex: usize| {
                let at = mesh.ranges[layer].as_ref()?.start + vertex;
                let (p, r) = (positions.get(at)?, rest.get(at)?);
                Some(([p[0] as f64, p[1] as f64], [r[0] as f64, r[1] as f64]))
            };
            body.arms_mut().choreograph(d, elapsed, frame.physics);
            body.step(
                sway,
                elapsed,
                joint,
                |p| {
                    let q = crate::posture::project(&posture, [p[0] as f32, p[1] as f32]);
                    [q[0] as f64, q[1] as f64]
                },
                lean,
                frame.physics,
            );
            if drawn {
                body.pass_legs();
            }
        }
        // Her chin, on her chest, leans with her head as her physics stepped (`carryHead`).
        let chin = self.body.as_ref().map_or(chin, |body| body.lean_head(chin));
        let arms = self.arms.as_ref().or(self.body.as_ref().map(|b| b.arms()));
        self.volumes.step(turned(chin), tilt, |layer| arms.and_then(|a| a.shoulder(layer)), elapsed, frame.physics);
        // Each layer's opacity this frame, as her face and her drawn eyes have it; then her gesture arms follow her
        // drivers and step to `t` (`applyOpacity`'s first step), and every arm's opacity is settled: her drawn arm fading
        // under the gesture arm that comes up, one not held on anything rising in from below once she is drawn. All of it
        // before she is deformed, as the reference player settles it (`armVariants.applyOpacity`, then `deformLayers`,
        // which works out what is shown).
        let shown = drawn.then(|| {
            let mut shown = self.closed_eyes.apply(playback, layers(playback, d, &materials, frame.sticker_mouth_share));
            self.figure.own_opacities(own_face.as_deref(), &covering, &mut shown);
            let asked = self.gestures.follow(d, &self.modelled.gestures());
            self.modelled.request(&asked);
            // (Her modelled arm first: a gesture arm comes up in the frame that is gone.)
            self.modelled.make_way(self.gestures.calls());
            self.modelled.apply_opacity(t, frame.loop_seconds, &mut shown);
            self.gestures.step(t, self.modelled.leaves());
            self.gestures.apply_opacity(t, &mut shown);
            shown
        });
        let face_frame = FaceFrame { volumes: Some(&self.volumes), body: self.body.as_ref(), ..face_frame };
        self.figure.deform(playback, mesh, &face_frame, None, &mut self.positions, Some(&mut self.exact));
        // Her hair's roots are where she is drawn before her head gives (`RigHairMotion.step`
        // samples `RigSecondaryDeformation.deform`, past the facial stage that adds it).
        let hair_layers: Vec<usize> = mesh.ranges.iter().enumerate().filter(|(_, r)| r.as_ref().is_some_and(|r| self.hair.holds(r))).map(|(layer, _)| layer).collect();
        let given = self.volumes.moving() && !hair_layers.is_empty();
        if given {
            let face_frame = FaceFrame { volumes: None, ..face_frame };
            self.figure.deform(playback, mesh, &face_frame, Some(&hair_layers), &mut self.roots, None);
        }
        if let Some(arms) = &self.arms {
            arms.apply(&mesh.ranges, &mesh.rest, &mut self.positions);
        }
        // How far the torso's turn takes a point across, its front standing out by
        // `figureFrontDepth` (`addShellShare`).
        let a = &playback.anchors;
        let chest_y = chest.map_or(a.neck_bottom as f64 + a.face.height().max(1.0) as f64 * 0.5, |c| c.region_y);
        let shell = torso::cylinder(playback, self.activation);
        let turning = crate::figure::Turning { torso: shell.as_ref(), yaw, neck_bottom: a.neck_bottom as f64, chest_y };
        if let Some(body) = &self.body {
            // Her hair steps on her bones as they stood while her physics stepped, before her
            // stance did (`RigPrimaryMotion.prepare`), its roots carried there.
            if let Some(pose) = &supporting {
                if !given {
                    self.roots.clone_from(&self.positions);
                }
                let hair: Vec<_> = mesh.ranges.iter().map(|r| r.clone().filter(|r| self.hair.holds(r))).collect();
                body.carry_on(pose, &hair, &mesh.rest, &mut self.roots, &turning, true);
            }
            // (Not a neck drawn through her collar's opening: its own grid stays as it rests.)
            let moving: std::borrow::Cow<[_]> = match &mesh.clip {
                Some(_) => mesh.ranges.iter().enumerate().map(|(layer, r)| r.clone().filter(|_| !mesh.clipped(layer))).collect(),
                None => std::borrow::Cow::Borrowed(&mesh.ranges),
            };
            body.carry(&moving, &mesh.rest, &mut self.positions, &turning);
            // The opening her neck is drawn through goes on her bones as her neck would.
            if let Some(clip) = &mesh.clip {
                body.carry_clip(clip, &mesh.rest, &mut self.positions);
            }
            // Her bones carry her in single, after her head: her hair goes on from there.
            self.exact.clear();
            self.exact.extend(self.positions.iter().map(|p| p.map(f64::from)));
        }
        if let Some(shown) = &shown {
            // A split garment's piece swings from where her garment has carried it, before what rides it reads it
            // (`deformLayerVertices` then `PiecePhysics.apply`), and only while it is worked out (`deformLayers`:
            // shown, or others cut to it, or followed by a modelled arm, or ridden by what is: `riders`); one the
            // reference player carries whole by its transform it never swings (`swings`). Its vertices are where they
            // are drawn: the screen's map is the identity, as the `layerTransform` of a garment deformed vertex by
            // vertex is, one that fades too (the fading collars of rust/scripts/piece-oracle.ts).
            let worked = |layer: usize| shows(&playback.layers[layer], shown[layer][0]) || cuts_others(layer) || self.modelled.follows_layer(layer);
            let visible: Vec<bool> = self.swings.iter().map(|(layer, _)| worked(*layer) || self.riders(playback, *layer).into_iter().any(worked)).collect();
            for ((layer, swing), visible) in self.swings.iter_mut().zip(visible) {
                let Some(range) = mesh.ranges[*layer].clone() else { continue };
                if !visible {
                    continue;
                }
                swing.apply(t, frame.physics, air, &mesh.rest[range.clone()], &mut self.positions[range], &IDENTITY);
            }
        }
        self.base.clone_from(&self.positions);
        let roots = if given || supporting.is_some() { &self.roots } else { &self.base };
        let hair = HairFrame {
            t,
            elapsed,
            turn: d[Key::angleX],
            face_scale: playback.anchors.face_scale as f64,
            // Her head's own roll and, in the picture, her body's, and standing her chest's as her hair steps.
            carry: crate::hang::Carry { roll: head_roll(d[Key::angleZ]), body_tilt, standing: supporting.is_some(), anchors: &playback.anchors },
            roll,
            activation: self.activation,
            amplitude: [d[Key::fhAmp], d[Key::physAmp] / 0.5],
            softness: [d[Key::fhSoft], d[Key::soft]],
            air,
            physics: frame.physics,
            bangs: [d[Key::bangL], d[Key::bangC], d[Key::bangR]],
        };
        // A package just taken in place of another: on its first step her hair and what hangs from her start hanging
        // still from where they find their roots and hosts, not as drawn, then swung by the jump (bodyFrames.ts
        // `updateSprings`, before the hair steps). Without her physics they are drawn where her pose holds them anyway.
        if std::mem::take(&mut self.hangs_still) && frame.physics {
            self.hair.hang_still();
            self.earwear.hang_still();
            self.pieces.hang_still();
            self.carried_swings.iter_mut().for_each(|s| s.hang_still());
        }
        // Her body's roll about its pivot and her lift, as her drawing takes them
        // (`RigHairMotion.step`'s support). Without her physics her locks hold as they were
        // (`stepAnime25DHairLayerSprings` returns at once).
        if frame.physics {
            self.hair.step(roots, &mesh.rest, &hair, rooted);
        } else {
            self.hair.follow(&hair);
        }
        let shown = shown?;
        self.hair.apply(&mut self.positions, &mesh.rest, &self.base, &self.exact, &hair);
        // Where a bare arm lies on her shoulder, it goes where her top has gone (`RigSurfaceBindings`).
        for contact in &self.shoulders {
            contact.apply(mesh, &mut self.positions);
        }
        // Then a cut by the canvas's bottom follows her top's cut (`RigCropBoundary`).
        for crop in &self.crops {
            crop.apply(mesh, &mut self.positions);
        }
        // Her gesture arms, raised on each side as her drivers ask (above): one held on what it rides is carried there
        // lifted (`applyLift` writes its vertices, which its carry then moves).
        let rest = if self.lifted.is_empty() {
            &mesh.rest
        } else {
            debug_assert_eq!(self.lifted.len(), mesh.rest.len());
            self.gestures.lift_rest(t, &mesh.ranges, &mesh.rest, &mut self.lifted);
            &self.lifted
        };
        // What is held where its host has no triangle rides its host's deformation there instead
        // (`deformAnime25DSecondaryPoint`): her head, neck and body carry the point as they carry her host's vertices,
        // then a bust's sleeve swings it or her bones carry it, a point a pixel across with it.
        {
            let (figure, arms, body) = (&self.figure, &self.arms, &self.body);
            let place = |lone: &mut crate::attach::Lone| {
                let points = lone.points();
                lone.placed = [0, 1].map(|v| {
                    let r = points[v];
                    let mut q = figure.deform_point(playback, &face_frame, lone.host, v, r, lone.chest.map(|c| c[v]), lone.key.as_ref(), lone.bones.as_ref().and_then(|b| b.column.as_ref()));
                    let rest = [r[0] as f64, r[1] as f64];
                    if let Some(arms) = arms {
                        let p = arms.swing(lone.host, v, [q[0] as f64, q[1] as f64], rest);
                        q = [p[0] as f32, p[1] as f32];
                    }
                    if let (Some(body), Some(bones)) = (body, &lone.bones) {
                        q = body.carry_point(lone.host, v, q, r, bones, &turning);
                    }
                    // As far as the point at rest has gone (`r`, the anchor in f32).
                    [lone.anchor[0] + v as f64 + (q[0] - r[0]) as f64, lone.anchor[1] + (q[1] - r[1]) as f64]
                });
            };
            self.attachments.iter_mut().flat_map(|a| a.lones()).chain(self.pieces.lones()).for_each(place);
        }
        // Her accessories ride what they are on as it has gone (`RigAttachmentBindings.resolve`),
        // and her earrings swing from there.
        // What swings by chains it is given goes over its carry, while it is worked out (`swingOver`), and what is worn on
        // it, laid after it, as it has swung.
        let worked = |layer: usize| shows(&playback.layers[layer], shown[layer][0]) || cuts_others(layer) || self.modelled.follows_layer(layer);
        let laid: Vec<bool> = self.carried_swings.iter().map(|s| if s.bridge() { shows(&playback.layers[s.layer], shown[s.layer][0]) } else { worked(s.layer) || self.riders(playback, s.layer).into_iter().any(worked) }).collect();
        let mut swings: Vec<_> = self.carried_swings.iter_mut().zip(laid).filter_map(|(swing, laid)| laid.then_some(swing)).collect();
        let mut carried = Vec::with_capacity(self.attachments.len());
        let ahead = self.body.as_ref().map_or(0.0, |b| b.head_ahead());
        // (A host's own carry is before those of what it holds: `Attachment::bind_all`.)
        for attachment in &self.attachments {
            for host in attachment.hosts().into_iter().flatten() {
                if let Some(i) = swings.iter().position(|s| s.layer == host) {
                    swings.remove(i).apply(mesh, &mut self.positions, &carried, t, frame.physics, air);
                }
            }
            let mut carry = attachment.apply(mesh, rest, &mut self.positions, &self.turn, playback.turn_keyforms.is_some(), self.body.as_ref());
            if let Some(k) = &mut carry {
                self.earwear.apply(&mut self.positions, rest, k, mesh, d, t, dt, ahead, frame.physics);
            }
            carried.extend(carry);
        }
        for swing in swings {
            swing.apply(mesh, &mut self.positions, &carried, t, frame.physics, air);
        }
        // A pendant cut out of her choker, a charm off her shoe: hung from where all of that left
        // what they were cut from.
        self.pieces.apply(&mut self.positions, mesh, d, t, dt, self.body.as_ref(), frame.physics);
        self.gestures.apply_lift(t, &mesh.ranges, &mut self.positions);
        // What is carried whole lies where its transform puts it, in the singles the reference player draws it in.
        for whole in &mut self.whole {
            whole.carry(mesh, carried.iter().find(|k| k.layer == whole.layer).map(|k| k.drawn), &mut self.positions);
        }
        // A modelled arm is posed once she is drawn: hung from her shoulder as her body carries it,
        // swung as her drawn arm would be, and put on her body as her shader puts every layer.
        let on_body = |q: [f64; 3]| {
            let [px, py, height, roll] = bend;
            let (ox, oy) = (q[0] - px, q[1] - py);
            let share = if height > 0.0 { crate::shell::smooth(-oy / height) } else { 1.0 };
            let (s, c) = (roll * share).sin_cos();
            let p = crate::posture::project64(&posture, [px + ox * c - oy * s, py + ox * s + oy * c]);
            [p[0], p[1], q[2]]
        };
        let drawn_arms = self.arms.as_ref().or(self.body.as_ref().map(|b| b.arms()));
        let swing = |layer: usize| {
            let (scale, elbow, wrist, drape, angles, arm) = drawn_arms?.sway(layer)?;
            Some(crate::arm3d::side::Swing { scale, elbow, wrist, drape, angles, drape_weight: arm })
        };
        let chest = self.body.as_ref().map(|b| b.arm_carry());
        self.modelled.apply_lift(&self.positions, mesh, &swing, chest, &on_body);
        self.modelled.hang_sleeves(&mut self.positions, mesh, &on_body);
        // What an arm shown wears goes with it, its vertices as they rest.
        for (layer, transform) in self.modelled.carrying() {
            match self.whole.iter_mut().find(|whole| whole.layer == layer) {
                Some(whole) => whole.carry(mesh, Some(transform), &mut self.positions),
                None => match self.carried_swings.iter().find(|s| s.layer == layer) {
                    Some(swing) => swing.place(mesh, &transform, &mut self.positions),
                    None => pose::carry_whole(layer, &transform, mesh, &mut self.positions),
                },
            }
        }
        let arms = self.modelled.draws(&self.positions, mesh, &on_body);
        // Her jewellery's glints, once she is deformed and her layers' opacities are known. A star lies in its piece's own
        // frame, carried by its `layerTransform` alone: a piece's held rigid, its carry; one held at both ends or placed
        // vertex by vertex, none of its own; any other (fading with an expression, or held on nothing) goes by her head's
        // or her body's move there, which the triangle under the star tells.
        let carry = |layer: usize| match carried.iter().find(|k| k.layer == layer) {
            Some(k) => Some([[k.drawn[0] as f64, k.drawn[1] as f64], [k.drawn[3] as f64, k.drawn[4] as f64]]),
            None if self.attachments.iter().any(|a| a.layer() == layer) || crate::attach::coupled(playback, &playback.layers[layer]) => Some([[1.0, 0.0], [0.0, 1.0]]),
            None => None,
        };
        let glints = self.glints.update(t, &mesh.rest, &self.positions, &mesh.indices, |layer| shown.get(layer).map_or(0.0, |s| s[0] as f64), carry);
        let pose = Pose {
            bend: bend.map(|v| v as f32),
            lift: posture.lift.map(|v| v as f32),
            pitch: posture.pitch.map(|v| v as f32),
            layers: shown,
            arms,
            follow: self.modelled.follows(),
            worn: self.modelled.worn(),
            tints: self.figure.tints(&self.turn),
            sticker: sticker(playback, d, (t, breath), frame.spinner, frame.head_offset, torso::neck_offset(playback, self.activation, yaw)).map(|mut s| {
                if let Some(body) = &self.body {
                    s.at = body.on_chest(s.at);
                }
                let [x, y, _] = on_body([s.at[0] as f64, s.at[1] as f64, 0.0]);
                s.at = [x as f32, y as f32];
                s
            }),
            order: order(playback, self.body.as_ref()),
            switched: self.switches.now().to_vec(),
            cry: crying(t, d[Key::eyeCry] as f32),
            behind: self.earwear.behind(self.turn.sine()),
            mouth: self.painted_mouth.as_ref().map(|m| m.texture.clone()),
            brows_over_hair: self.brows_over_hair(brow_over_hair(d), t) as f32,
            time: t,
            glints,
        };
        let pitch = self.posture.pitch_in_depth(playback, d, frame.authority[Key::bodyPitch].clamp(0.0, 1.0));
        self.drawn = Some(Drawn { pose: pose.clone(), lift: posture, pitch, driver: d.clone() });
        Some(pose)
    }
}

/// How fast her breath eases out and back in as she is set to breathe or not (per second), and
/// where it counts as there (`BREATH_EASE_RATE`, `BREATH_SETTLED`).
const BREATH_EASE_RATE: f64 = 3.0;
const BREATH_SETTLED: f64 = 1e-4;

impl Stage {
    /// Her breath's weight after `dt` toward `on` (`stepPosture`): her first frame takes it as it
    /// is, so she starts still when she starts not breathing.
    fn breathe(&mut self, on: bool, dt: f64) -> f64 {
        let wanted = if on { 1.0 } else { 0.0 };
        let weight = match self.breath {
            None => wanted,
            Some(w) if w != wanted => {
                let eased = w + (wanted - w) * (1.0 - (-BREATH_EASE_RATE * dt).exp());
                if (eased - wanted).abs() < BREATH_SETTLED { wanted } else { eased }
            }
            Some(w) => w,
        };
        self.breath = Some(weight);
        weight
    }
}

/// At most this share of a brow shows through the bangs; a brow moved less than `FROM` stays as
/// drawn, under the hair, and shows through fully once moved `BY`. It comes through over about
/// `IN` seconds and fades back over about `OUT`, so the beats of speech do not make it pulse.
const BROW_OVER_HAIR: f64 = 0.45;
const BROW_OVER_HAIR_FROM: f64 = 0.18;
const BROW_OVER_HAIR_BY: f64 = 0.5;
const BROW_OVER_HAIR_IN: f64 = 0.08;
const BROW_OVER_HAIR_OUT: f64 = 0.7;

/// How much of her brows shows through her front hair as `d` moves them (`browOverHair`).
pub(crate) fn brow_over_hair(d: &Driver) -> f64 {
    let each = [(d[Key::brow] as f32).abs(), (d[Key::browAngL] as f32 + d[Key::browAngSym] as f32).abs(), (d[Key::browAngR] as f32 - d[Key::browAngSym] as f32).abs()];
    // `Math.max`: any NaN makes it NaN, and NaN is not past the start.
    let moved = if each.iter().any(|v| v.is_nan()) { f64::NAN } else { each.iter().fold(0f32, |m, v| m.max(*v)) as f64 };
    if moved.is_nan() || moved <= BROW_OVER_HAIR_FROM {
        return 0.0;
    }
    let t = ((moved - BROW_OVER_HAIR_FROM) / (BROW_OVER_HAIR_BY - BROW_OVER_HAIR_FROM)).min(1.0);
    BROW_OVER_HAIR * t * t * (3.0 - 2.0 * t)
}

impl Stage {
    /// Her brows' show through her hair toward `target` at `t` seconds (`browOverHairShown`).
    pub(crate) fn brows_over_hair(&mut self, target: f64, t: f64) -> f64 {
        let (shown, at) = &mut self.brows;
        let elapsed = at.map_or(0.0, |at| (t - at).clamp(0.0, 0.25));
        *at = Some(t);
        let seconds = if target > *shown { BROW_OVER_HAIR_IN } else { BROW_OVER_HAIR_OUT };
        *shown += (target - *shown) * (1.0 - (-elapsed / seconds).exp());
        if target == 0.0 && *shown < 0.02 {
            *shown = 0.0;
        }
        *shown
    }
}

/// Her jaw's place and speed after `elapsed` on a damped spring toward `goal`, worked out exactly
/// (`RigJawMotion.step`): quicker and stiffer opening than closing, a little past either end at
/// most, still once it is all but there, and over 50 ms at most at a time.
pub fn jaw_spring((value, velocity): (f64, f64), goal: f64, elapsed: f64) -> (f64, f64) {
    let dt = if elapsed.is_finite() { elapsed.clamp(0.0, 0.05) } else { 0.0 };
    if dt == 0.0 {
        return (value, velocity);
    }
    let opening = goal > value;
    let omega = TAU as f64 * if opening { 7.4 } else { 5.4 };
    let damping: f64 = if opening { 0.86 } else { 0.72 };
    let decay = damping * omega;
    let damped = omega * (1.0 - damping.powi(2)).max(1e-5).sqrt();
    let (offset, fade, (sine, cosine)) = (value - goal, (-decay * dt).exp(), (damped * dt).sin_cos());
    let next = fade * (offset * cosine + (velocity + decay * offset) / damped * sine);
    let next_velocity = fade * (velocity * cosine - (decay * velocity + omega.powi(2) * offset) / damped * sine);
    let value = (goal + next).clamp(-0.045, 1.04);
    if (value - goal).abs() < 1e-5 && next_velocity.abs() < 1e-4 { (goal, 0.0) } else { (value, next_velocity) }
}

/// How far her open mouth drops her jaw (`RigJawMotion.target`): less for a wide, round or narrow
/// one, a little less sealed, and a tenth further on a stressed word.
fn jaw_goal(d: &Driver, emphasis: f32) -> f64 {
    let unit = |v: f32| if v.is_finite() { (v as f64).clamp(0.0, 1.0) } else { 0.0 };
    let (w, r, n) = (unit(d[Key::mouthWide] as f32), unit(d[Key::mouthRound] as f32), unit(d[Key::mouthNarrow] as f32));
    let scale = if w + r + n > 1.0 { 1.0 / (w + r + n) } else { 1.0 };
    let (w, r, n) = (w * scale, r * scale, n * scale);
    let share = (1.0 - w - r - n).max(0.0) + w * 0.76 + r * 0.92 + n * 0.58;
    let seal = unit(d[Key::mouthSeal] as f32);
    let sealed = seal * seal * seal * (seal * (seal * 6.0 - 15.0) + 10.0);
    (unit(d[Key::mouthOpen] as f32) * share * (1.0 - sealed * 0.08) * (1.0 + unit(emphasis) * 0.1)).clamp(0.0, 1.0)
}

/// The thinking sticker at its `amount`, just inside her face's upper corner on the far side
/// and a little in front of it, so it turns and nods with her head (`RigThinkingSticker.sample`).
fn sticker(playback: &Playback, d: &Driver, t: (f64, f64), amount: f32, head_offset: f32, neck_offset: f64) -> Option<Sticker> {
    if amount < 0.002 {
        return None;
    }
    let face = &playback.anchors.face;
    let width = face.x1 - face.x0;
    let at = head_point(playback, d, t, [face.x1 - width * 0.04, face.y0 + face.height() * 0.08], 0.3, head_offset, neck_offset).map(|v| v as f32);
    Some(Sticker { at, size: width * 0.155, amount, phase: sweep(t.0) })
}

/// Where the thinking sticker's sweep has turned to at `t` seconds.
fn sweep(t: f64) -> f32 {
    ((t * std::f64::consts::PI * 1.5) % std::f64::consts::TAU) as f32
}

/// `(seconds, eyeCry)` as the shader takes them: her tears' cycle (0.62 a second in it) comes round whole every 50 s.
fn crying(t: f64, cry: f32) -> [f32; 2] {
    [(t % 50.0) as f32, cry.clamp(0.0, 1.0)]
}

/// How much `layer` masks: an eye's white its iris, shut too (`retainedWhite`).
fn masks(layer: &Layer, opacity: f32) -> f32 {
    let white = matches!(layer.eye(), Eye::White(_));
    if white && (opacity >= 0.004 || layer.fade.as_deref() == Some("eyeOpen")) { 1.0 } else { 0.0 }
}

/// The layers in the order to draw them: her neck's over her open top, then her freer leg's over
/// the other, if either.
fn order(playback: &Playback, body: Option<&Body>) -> Option<Vec<usize>> {
    let count = playback.layers.len();
    let legs = body.and_then(|b| b.order(count));
    let neck = playback.neck.as_ref().map(|n| n.order.clone()).filter(|o| o.len() == count);
    match (neck, legs) {
        (Some(neck), Some(legs)) => Some(neck.into_iter().map(|i| legs[i]).collect()),
        (neck, legs) => neck.or(legs),
    }
}

fn bend(playback: &Playback, d: &Driver) -> [f64; 4] {
    let a = &playback.anchors;
    // How her body sways (`body`, her breath in it) rolls it a little (`bodyRoll`); standing,
    // her bones sway her instead.
    let angle = if a.ground_y.is_some() { 0.0 } else { d[Key::body] * 0.05 };
    [a.body_pivot.x as f64, a.body_pivot.y as f64, (a.body_pivot.y - a.neck_bottom).max(1.0) as f64, angle]
}

/// `RigBodyTurnKeyforms.headRidesBody`: with keyed turns of her head and body, a directed torso
/// turn adds as much head turn as her body shows (all of it standing, half on a bust); a computed
/// turn would slide her head and the top of her neck with it, shearing a choker against her collar.
pub(crate) fn head_rides_body(playback: &Playback) -> f64 {
    let standing = playback.anchors.ground_y.is_some();
    if playback.turn_keyforms.is_none() || playback.body_turn_keyforms.is_none() {
        return 0.0;
    }
    torso::HEAD_YAW_SHARE * if standing { 1.0 } else { 0.5 } / crate::turn::TURN_RADIANS
}

/// Each layer's opacity for the face `d` (`RigMouthRuntime` 121–181): which eyes, which mouth,
/// which stickers and accents.
/// Her two closed-eye drawings share one closed-eye channel and one blink
/// (`RigClosedEyePresentation`, closedEyePresentation.ts): with an `eye-close2`, it takes over
/// while her eye is meant shut (below 0.28 open, until above 0.38), crossfading in about 55 ms; a
/// blink alone keeps the first.
#[derive(Debug, Clone, Default)]
pub(crate) struct ClosedEyes {
    available: [bool; 2],
    selected: [bool; 2],
    mix: [f64; 2],
}

impl ClosedEyes {
    pub(crate) fn new(playback: &Playback) -> ClosedEyes {
        let has = |side| playback.layers.iter().any(|l| l.role == "eye-close2" && l.fade.as_deref() == Some("eyeClose") && l.side() == Some(side));
        ClosedEyes { available: [has(Side::Left), has(Side::Right)], ..ClosedEyes::default() }
    }

    pub(crate) fn step(&mut self, open_left: f64, open_right: f64, dt: f64) {
        let response = 1.0 - (-dt.max(0.0) / 0.055).exp();
        for (k, open) in [open_left, open_right].into_iter().enumerate() {
            if open < 0.28 {
                self.selected[k] = true;
            } else if open > 0.38 {
                self.selected[k] = false;
            }
            let target = if self.available[k] && self.selected[k] { 1.0 } else { 0.0 };
            self.mix[k] += (target - self.mix[k]) * response;
            if (target - self.mix[k]).abs() < 0.0001 {
                self.mix[k] = target;
            }
        }
    }

    /// `opacities` (one per layer, as `layers` gives them) with each closed-eye drawing's share.
    pub(crate) fn apply(&self, playback: &Playback, mut opacities: Vec<[f32; 4]>) -> Vec<[f32; 4]> {
        for (layer, state) in playback.layers.iter().zip(opacities.iter_mut()) {
            if layer.fade.as_deref() != Some("eyeClose") {
                continue;
            }
            let blend = match layer.side() {
                Some(Side::Left) => self.mix[0],
                Some(Side::Right) => self.mix[1],
                None => 0.0,
            };
            state[0] *= (if layer.role == "eye-close2" { blend } else { 1.0 - blend }) as f32;
        }
        opacities
    }
}

/// How far the drawings of other faces have taken her eyes and her mouth (`writeAnime25DOpacityFrame`).
fn covering(d: &Driver, silly_share: f32) -> Covering {
    // Drawn eyes come in only once her own are shut (eyeTakeover).
    let shown = crate::face::eye_takeover_shown;
    let (dizzy, cry, squeeze) = (shown(d[Key::eyeDizzy] as f32), shown(d[Key::eyeCry] as f32), shown(d[Key::eyeSqueeze] as f32));
    let maniac = smooth(d[Key::maniac] as f32);
    let silly = shown(d[Key::silly] as f32) * (1.0 - dizzy) * (1.0 - cry) * (1.0 - squeeze) * (1.0 - maniac);
    Covering { dizzy, cry, squeeze, maniac, silly, mouth_cry: cry * (1.0 - dizzy), silly_mouth: silly * silly_share.clamp(0.0, 1.0) }
}

/// Each layer's opacity this frame (`RigMouthRuntime.OpacityFrame`): her special eyes and
/// mouths, each smoothed in from her driver, cover what they are drawn over; `mouths` are her
/// regular mouths as her mouth hands over between them; `silly_share` how far her voice leaves
/// her silly face her mouth (`sillyMouthShare`).
pub fn layers(playback: &Playback, d: &Driver, mouths: &[f32; 5], silly_share: f32) -> Vec<[f32; 4]> {
    let s = smooth;
    // A mouth arrives by its first half and covers what is under it by its second.
    let arriving = |amount: f32| s(amount * 2.0);
    let Covering { dizzy, cry, squeeze, maniac, silly, mouth_cry, silly_mouth } = covering(d, silly_share);
    let (anger, speechless) = (s(d[Key::anger] as f32), s(d[Key::speechless] as f32));
    let love = s(d[Key::lovestruck] as f32) * (1.0 - dizzy) * (1.0 - cry) * (1.0 - squeeze) * (1.0 - maniac) * (1.0 - silly);
    let eyes_shown = (1.0 - dizzy) * (1.0 - squeeze) * (1.0 - cry) * (1.0 - silly);
    let blocker = eyes_shown * (1.0 - love);
    // What her crying and her silly mouth leave of those under them, the maniac's too.
    let left = covered(mouth_cry) * covered(silly_mouth);
    let regular = covered(maniac) * left;
    // A layer without a side goes by the right eye, as the web's does.
    let open = |side: Option<Side>| if side == Some(Side::Left) { d[Key::eyeOpenL] as f32 } else { d[Key::eyeOpenR] as f32 };
    // Her own eye shut before a drawn one is shown (`openEyeShare`).
    let open_limit = crate::face::eye_takeover_open_limit(crate::face::eye_takeover(d));
    let share = |side| smooth((open(side).min(open_limit) - (0.05 + d[Key::eyeEase] as f32 * 0.45)) / 0.07);
    playback
        .layers
        .iter()
        .map(|layer| {
            let side = layer.side();
            let opacity = match layer.fade.as_deref() {
                None | Some("") => 1.0,
                Some("eyeOpen") => share(side) * eyes_shown,
                Some("eyeClose") => (1.0 - share(side)) * eyes_shown,
                Some("eyeDizzy") => dizzy,
                Some("eyeCry") => mouth_cry,
                Some("eyeSqueeze") => squeeze * (1.0 - dizzy) * (1.0 - cry),
                Some("eyeSilly") => silly,
                Some("lovestruckHeart") => love * s((open(side) - 0.12) / 0.28),
                Some("lovestruckFace" | "lovestruckDrool") => love,
                Some("maniacEyeShadow" | "maniacMouthShadow") => maniac * blocker,
                Some("angerMark") => anger * (1.0 - maniac) * blocker,
                Some("speechlessSweat") => speechless * (1.0 - anger) * (1.0 - maniac) * blocker,
                Some("accentNotes") => s(d[Key::accentNotes] as f32),
                Some("accentQuestion") => s(d[Key::accentQuestion] as f32),
                Some("accentSleep") => s(d[Key::accentSleep] as f32),
                Some("accentSparkle") => s(d[Key::accentSparkle] as f32),
                Some("accentBlush") => s(d[Key::accentBlush] as f32),
                Some("mouthManiac") => arriving(maniac) * left,
                Some("mouthCry") => arriving(mouth_cry),
                Some("mouthSilly") => arriving(silly_mouth) * (1.0 - mouth_cry),
                Some(f) => MATERIALS[..5].iter().position(|m| *m == f).map_or(0.0, |i| mouths[i] * regular),
            };
            let side_code = |s: Side| if s == Side::Left { 1.0 } else { 2.0 };
            let (iris, mask) = match layer.eye() {
                Eye::Iris(s) => (side_code(s), 0.0),
                Eye::White(s) => (0.0, side_code(s)),
                Eye::None => (0.0, 0.0),
            };
            [opacity.clamp(0.0, 1.0), iris, mask, masks(layer, opacity)]
        })
        .collect()
}
