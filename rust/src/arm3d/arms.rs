//! Her two sides' modelled arms, as her motion steps them (`Anime25DArmVariants` for the sides
//! whose gesture arms carry a model): bound once, raised as her drivers ask, posed once she is
//! drawn, and handed to the renderer.

use std::sync::{Arc, PoisonError};

use super::math::V3;
use super::picture::Tex;
use super::side::{Bound, Figure, Frame, Placed, Side, Swing};
use crate::mesh::Mesh;
use crate::package::{Atlas, Playback};
use crate::pose::Data;

/// Her sides, as a package names them.
const CODES: [&str; 2] = ["L", "R"];

/// One arm to draw this frame (`drawModelled`): its gesture's pictures, where it is, and what of
/// her is drawn again over its upper arm.
#[derive(Debug, Clone)]
pub struct Draw {
    pub bound: Arc<Bound>,
    pub frame: Frame,
    /// What it wears that is a layer of its own, laid on it: on its upper arm, and past it.
    pub(crate) carried: Arc<[Vec<usize>; 2]>,
    pub(crate) front: Arc<Vec<usize>>,
    /// Drawn under the arm turned to, while that comes in (`leavingFrame`): no front of its own.
    pub(crate) leaving: bool,
    /// The cloths lifted off her layers with it, drawn over it.
    pub cloths: Vec<super::cloth_layer::ClothDraw>,
    /// Which side of her it is on, `L` 0, `R` 1.
    pub(crate) side: usize,
    /// Which way round its elbow was turned as last drawn, kept to; afresh without.
    pub(crate) twist: Option<f64>,
    /// The layers a touch on her takes it by, and its gesture's; none while it is not whole, nor of a pose shown.
    pub(crate) touch: Option<(Arc<super::touch::Layers>, usize)>,
}

/// (Two draws are the same arm, posed alike, in the same pictures.)
impl PartialEq for Draw {
    fn eq(&self, other: &Draw) -> bool {
        Arc::ptr_eq(&self.bound, &other.bound) && self.leaving == other.leaving && self.frame.pose == other.frame.pose && self.frame.presence == other.frame.presence && self.cloths == other.cloths
    }
}

/// What of her the renderer draws of the modelled arms beside them: each gesture layer drawn in
/// its host's place with a picture of its own (the body its arm leaves bare).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Follow {
    pub host: usize,
    pub layers: Vec<(usize, Tex)>,
}

/// Her modelled sides.
#[derive(Debug, Clone, Default)]
pub struct Arms {
    sides: Vec<(usize, Side, Arc<Vec<usize>>)>,
    /// What each side wears that is a layer of its own (`Draw::carried`).
    carried: Vec<Arc<[Vec<usize>; 2]>>,
    /// What layers each side's arm stands for to a touch (`Draw::touch`).
    touch: Vec<Arc<super::touch::Layers>>,
    rest: Vec<Vec<[f32; 2]>>,
    indices: Vec<Vec<u32>>,
    /// Which of her layers wear a cloth's cut now, by the cloth's piece.
    worn: std::collections::HashMap<usize, u64>,
}

impl Arms {
    /// Each side whose gesture arms carry a model that binds, `L` then `R`. `swings`: whether a layer swings on its own
    /// (`piecePhysics`, `earwearPhysics`), which the picture's foot is then not followed by (`arm3DFootOf`).
    pub fn bind(playback: &Playback, mesh: &Mesh, atlas: &Atlas, swings: impl Fn(usize) -> bool) -> Arms {
        let rest: Vec<Vec<[f32; 2]>> = mesh.ranges.iter().map(|r| r.clone().map_or_else(Vec::new, |r| mesh.rest[r].to_vec())).collect();
        let indices: Vec<Vec<u32>> = mesh
            .spans
            .iter()
            .zip(&mesh.ranges)
            .map(|(span, r)| {
                let start = r.as_ref().map_or(0, |r| r.start) as u32;
                mesh.indices[span.start as usize..span.end as usize].iter().map(|i| i - start).collect()
            })
            .collect();
        // (Nothing modelled to bind: no work.)
        if !playback.modelled_arms() || atlas.levels.is_empty() {
            return Arms { sides: Vec::new(), carried: Vec::new(), touch: Vec::new(), rest, indices, worn: Default::default() };
        }
        let swinging = (0..playback.layers.len()).map(swings).collect();
        let figure = Figure::of(playback, atlas, rest.iter().map(Vec::as_slice).collect(), indices.clone(), swinging);
        let sides: Vec<_> = [(0, "L"), (1, "R")]
            .into_iter()
            .filter_map(|(i, code)| {
                let side = Side::bind(&figure, code)?;
                let front = Arc::new(side.front.clone());
                Some((i, side, front))
            })
            .collect();
        let carried = sides.iter().map(|(_, side, _): &(usize, Side, _)| Arc::new(side.carried())).collect();
        let touch = sides.iter().map(|(_, side, _)| Arc::new(super::touch::Layers { gestures: side.followers(), portrait: side.bases.iter().chain(&side.pieces).copied().collect() })).collect();
        Arms { sides, carried, touch, rest, indices, worn: Default::default() }
    }

    /// What each bound side (`[L, R]`) draws over its arm again (`Arm3DSide.front`).
    #[cfg(test)]
    pub(crate) fn fronts(&self) -> [Option<&[usize]>; 2] {
        [0, 1].map(|i| self.sides.iter().find(|(s, ..)| *s == i).map(|(_, side, _)| side.front.as_slice()))
    }

    /// Which sides (`[L, R]`) play their gestures as a model.
    pub fn modelled(&self) -> [bool; 2] {
        [0, 1].map(|i| self.sides.iter().any(|(s, ..)| *s == i))
    }

    /// What each modelled side (`[L, R]`) shows or is raising now (`Arm3DSide.raised`); `None` while down or going
    /// down, or not modelled.
    pub fn raised(&self) -> [Option<&str>; 2] {
        [0, 1].map(|i| self.sides.iter().find(|(s, ..)| *s == i).and_then(|(_, side, _)| side.raised()))
    }

    /// What each modelled side's (`[L, R]`) gestures are; `None` where the side is not modelled.
    pub(crate) fn gestures(&self) -> [Option<Vec<&str>>; 2] {
        [0, 1].map(|i| self.sides.iter().find(|(s, ..)| *s == i).map(|(_, side, _)| side.gestures()))
    }

    /// `aim`: put `side`'s hand where `aim` says; none lets it follow the gestures asked for again.
    pub(crate) fn aim(&mut self, side: usize, aim: Option<super::reach::Aim>) {
        if let Some((_, side, _)) = self.sides.iter_mut().find(|(s, ..)| *s == side) {
            side.aim_at(aim);
        }
    }

    /// `aimOf`: the aim that holds `side`'s arm where `gesture` holds it (as drawn, or its `held` off that).
    pub(crate) fn aim_of(&self, side: usize, gesture: &str) -> Option<super::reach::Aim> {
        self.sides.iter().find(|(s, ..)| *s == side)?.1.aim_of(gesture)
    }

    /// `request`: what each side (`[L, R]`) is asked to raise; one it has no model of puts its arm down.
    pub(crate) fn request(&mut self, asked: &[Option<String>; 2]) {
        for (i, side, _) in &mut self.sides {
            side.request(asked[*i].as_deref());
        }
    }

    /// Each side's arm out of the way from before a gesture arm comes up flat till that is down again (`standAside`):
    /// `flat`, whether one is not down, and whether one is asked for.
    pub(crate) fn make_way(&mut self, flat: [(bool, bool); 2]) {
        for (i, side, _) in &mut self.sides {
            let (up, asked) = flat[*i];
            side.stand_aside(up || (asked && !side.aim_asked()));
        }
    }

    /// Whether each side (`[L, R]`) leaves its place to a gesture arm raised flat: not modelled, or stood aside and gone.
    pub(crate) fn leaves(&self) -> [bool; 2] {
        [0, 1].map(|i| self.sides.iter().find(|(s, ..)| *s == i).is_none_or(|(_, side, _)| side.gone() && !side.aim_asked()))
    }

    /// Whether a side follows `layer` (`followedByArms`): it is worked out every frame, shown or not.
    pub(crate) fn follows_layer(&self, layer: usize) -> bool {
        self.sides.iter().any(|(_, side, _)| side.followed().any(|l| l == layer))
    }

    /// `applyOpacity`, both sides: what an arm does held comes round in `loop_seconds` (0: none).
    pub fn apply_opacity(&mut self, t: f64, loop_seconds: f64, opacities: &mut [[f32; 4]]) {
        for (_, side, _) in &mut self.sides {
            side.apply_opacity(t, loop_seconds, opacities);
        }
    }

    /// `applyLift`, both sides: `swing` gives the drawn arm of a layer as a modelled one stands
    /// for it, `chest` her chest's turn and her lean's scale at her shoulders (a standing figure's).
    pub fn apply_lift<'a>(&mut self, positions: &[[f32; 2]], mesh: &Mesh, swing: &'a dyn Fn(usize) -> Option<Swing<'a>>, chest: Option<(f64, f64)>, on_body: &dyn Fn(V3) -> V3) {
        for (_, side, _) in &mut self.sides {
            let base = side.bases.first().copied();
            side.apply_lift(positions, &mesh.rest, &mesh.ranges, base.and_then(swing), chest, on_body, &mut self.worn);
        }
    }

    /// Whether `hang_sleeves` moves `layer`'s vertices.
    pub(crate) fn hangs(&self, layer: usize) -> bool {
        self.sides.iter().any(|(_, side, _)| side.hangs(layer))
    }

    /// `hangSleeves`, both sides: once each is posed.
    pub(crate) fn hang_sleeves(&self, positions: &mut [[f32; 2]], mesh: &Mesh, on_body: &dyn Fn(V3) -> V3) {
        for (_, side, _) in &self.sides {
            side.hang_sleeves(positions, &mesh.rest, &mesh.ranges, on_body);
        }
    }

    /// What her shown arms wear, each layer's transform this frame (`carryTo`).
    pub(crate) fn carrying(&self) -> impl Iterator<Item = (usize, [f32; 9])> + '_ {
        self.sides.iter().flat_map(|(_, side, _)| side.carrying.iter().copied())
    }

    /// `drawModelled`'s arms this frame, each side's leaving one under its own.
    pub fn draws(&mut self, positions: &[[f32; 2]], mesh: &Mesh, on_body: &dyn Fn(V3) -> V3) -> Vec<Draw> {
        let rest: Vec<&[[f32; 2]]> = self.rest.iter().map(Vec::as_slice).collect();
        let placed = Placed { positions, ranges: &mesh.ranges, rest: &rest, indices: &self.indices, on_body };
        let mut out = Vec::new();
        let twist = |bound: &Bound| *bound.elbow_twist.lock().unwrap_or_else(PoisonError::into_inner);
        for (((i, side, front), carried), touch) in self.sides.iter_mut().zip(&self.carried).zip(&self.touch) {
            if let Some((bound, frame)) = side.leaving_frame(&placed) {
                out.push(Draw { twist: twist(&bound), bound, frame, carried: Arc::default(), front: front.clone(), leaving: true, cloths: Vec::new(), side: *i, touch: None });
            }
            if let Some((bound, frame)) = side.frame(&placed) {
                let cloths = side.cloths.iter().filter(|c| c.awake).map(|c| c.drawn()).collect();
                out.push(Draw { twist: twist(&bound), bound, frame, carried: carried.clone(), front: front.clone(), leaving: false, cloths, side: *i, touch: side.touched_as().map(|layer| (touch.clone(), layer)) });
            }
        }
        out
    }

    /// Each modelled side (`L`, then `R`) and its gestures (`modelledArms`).
    pub(crate) fn named(&self) -> impl Iterator<Item = (&str, Vec<&str>)> {
        self.sides.iter().map(|(i, side, _)| (CODES[*i], side.gestures()))
    }

    /// Her modelled sides as `draws` have them this frame, for a pose (`captureArms`).
    pub(crate) fn taken(&self, draws: &[Draw]) -> Data {
        Data::List(self.sides.iter().map(|(i, side, _)| side.taken(CODES[*i], &draws.iter().filter(|d| d.side == *i).collect::<Vec<_>>())).collect())
    }

    /// Her modelled arms as a pose says (`arms`), and which of her layers wear their pictures without the cloth it has
    /// off them; none if it is not of these arms.
    #[allow(clippy::type_complexity)]
    pub(crate) fn drawn_pose(&self, arms: &Data) -> Option<(Vec<Draw>, Vec<(usize, Tex)>)> {
        let own = arms.list().filter(|own| own.len() == self.sides.len())?;
        let (mut draws, mut worn) = (Vec::new(), Vec::new());
        for (((i, side, front), carried), own) in self.sides.iter().zip(&self.carried).zip(own) {
            let drawn = side.drawn_pose(CODES[*i], own, &self.rest, &self.indices)?;
            let mut push = |arm, leaving, cloths| {
                let (bound, frame, twist) = arm;
                draws.push(Draw { bound, frame, carried: if leaving { Arc::default() } else { carried.clone() }, front: front.clone(), leaving, cloths, side: *i, twist, touch: None });
            };
            worn.extend(drawn.cloths.iter().map(|(at, _)| (side.cloths[*at].host, side.cloths[*at].without.clone())));
            if let Some(arm) = drawn.leaving {
                push(arm, true, Vec::new());
            }
            if let Some(arm) = drawn.now {
                push(arm, false, drawn.cloths.into_iter().map(|(_, cloth)| cloth).collect());
            }
        }
        Some((draws, worn))
    }

    /// Her layers wearing their pictures without the cloth cut from them, while it is lifted.
    pub fn worn(&self) -> Vec<(usize, Tex)> {
        self.sides.iter().flat_map(|(_, side, _)| side.cloths.iter()).filter(|c| c.awake && self.worn.get(&c.host) == Some(&c.piece.id)).map(|c| (c.host, c.without.clone())).collect()
    }

    /// The gesture layers drawn in their hosts' places, with pictures of their own.
    pub fn follows(&self) -> Vec<Follow> {
        self.sides.iter().filter_map(|(_, side, _)| Some(Follow { host: side.host?, layers: side.owns.clone() })).collect()
    }
}

#[cfg(test)]
impl Arms {
    /// Every picture its sides are drawn with, by side (`L`, `R`) and name (`Side::named_pictures`).
    pub(crate) fn named_pictures(&self, layers: &[crate::package::Layer]) -> Vec<(String, &super::picture::Tex)> {
        let mut out = Vec::new();
        for (i, side, _) in &self.sides {
            let code = if *i == 0 { "L" } else { "R" };
            out.extend(side.named_pictures(layers).into_iter().map(|(name, t)| (format!("{code}:{name}"), t)));
        }
        out
    }
}
