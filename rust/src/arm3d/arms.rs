//! Her two sides' modelled arms, as her motion steps them (`Anime25DArmVariants` for the sides
//! whose gesture arms carry a model): bound once, raised as her drivers ask, posed once she is
//! drawn, and handed to the renderer.

use std::sync::Arc;

use super::math::V3;
use super::picture::Tex;
use super::side::{Bound, Figure, Frame, Placed, Side, Swing};
use crate::driver::Driver;
use crate::mesh::Mesh;
use crate::package::{Atlas, Playback};

/// One arm to draw this frame (`drawModelled`): its gesture's pictures, where it is, and what of
/// her is drawn again over its upper arm.
#[derive(Debug, Clone)]
pub struct Draw {
    pub bound: Arc<Bound>,
    pub frame: Frame,
    pub(crate) front: Arc<Vec<usize>>,
    /// Drawn under the arm turned to, while that comes in (`leavingFrame`): no front of its own.
    pub(crate) leaving: bool,
    /// The cloths lifted off her layers with it, drawn over it.
    pub cloths: Vec<super::cloth_layer::ClothDraw>,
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
    rest: Vec<Vec<[f32; 2]>>,
    indices: Vec<Vec<u32>>,
    /// Which of her layers wear a cloth's cut now, by the cloth's piece.
    worn: std::collections::HashMap<usize, u64>,
}

impl Arms {
    /// Each side whose gesture arms carry a model that binds, `L` then `R`.
    pub fn bind(playback: &Playback, mesh: &Mesh, atlas: &Atlas) -> Arms {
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
            return Arms { sides: Vec::new(), rest, indices, worn: Default::default() };
        }
        let figure = Figure::of(playback, atlas, rest.iter().map(Vec::as_slice).collect(), indices.clone());
        let sides = [(0, "L"), (1, "R")]
            .into_iter()
            .filter_map(|(i, code)| {
                let side = Side::bind(&figure, code)?;
                let front = Arc::new(side.front.clone());
                Some((i, side, front))
            })
            .collect();
        Arms { sides, rest, indices, worn: Default::default() }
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

    /// `follow`: raises on each side the gesture whose driver is strongest past a half.
    pub fn follow(&mut self, d: &Driver) {
        for (i, side, _) in &mut self.sides {
            let best = crate::gesture::strongest(d, *i, &side.gestures());
            side.request(best.as_deref());
        }
    }

    /// Whether a side follows `layer` (`followedByArms`): it is worked out every frame, shown or not.
    pub(crate) fn follows_layer(&self, layer: usize) -> bool {
        self.sides.iter().any(|(_, side, _)| side.followed().any(|l| l == layer))
    }

    /// `applyOpacity`, both sides.
    pub fn apply_opacity(&mut self, t: f64, opacities: &mut [[f32; 4]]) {
        for (_, side, _) in &mut self.sides {
            side.apply_opacity(t, opacities);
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

    /// `drawModelled`'s arms this frame, each side's leaving one under its own.
    pub fn draws(&mut self, positions: &[[f32; 2]], mesh: &Mesh, on_body: &dyn Fn(V3) -> V3) -> Vec<Draw> {
        let rest: Vec<&[[f32; 2]]> = self.rest.iter().map(Vec::as_slice).collect();
        let placed = Placed { positions, ranges: &mesh.ranges, rest: &rest, indices: &self.indices, on_body };
        let mut out = Vec::new();
        for (_, side, front) in &mut self.sides {
            if let Some((bound, frame)) = side.leaving_frame(&placed) {
                out.push(Draw { bound, frame, front: front.clone(), leaving: true, cloths: Vec::new() });
            }
            if let Some((bound, frame)) = side.frame(&placed) {
                let cloths = side.cloths.iter().filter(|c| c.awake).map(|c| c.drawn()).collect();
                out.push(Draw { bound, frame, front: front.clone(), leaving: false, cloths });
            }
        }
        out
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
