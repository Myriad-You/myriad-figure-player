//! What is worn, and a garment's piece carried whole by its transform, swinging by the chains the package gives it
//! (`swingsWhole`, `swingOver`): over where its host has carried it and its keys have turned it, not over its own
//! vertices as her body deforms them (`Stage`'s `swings`).

use crate::attach::{Attachment, Carried};
use crate::loop_rate::Air;
use crate::mesh::Mesh;
use crate::piece_swing::PiecePhysics;
use crate::stage::pose::{Whole, placed};

const IDENTITY: [f32; 9] = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];

/// What a layer is carried by.
#[derive(Debug, Clone)]
enum By {
    /// Its host, held rigid there (`Carried`).
    Host,
    /// Her neck and her top, its vertices already where they are drawn.
    Bridge,
    /// Its own transform, held on nothing.
    Whole(Whole),
}

/// One layer swinging so.
#[derive(Debug, Clone)]
pub(crate) struct CarriedSwing {
    pub(crate) layer: usize,
    by: By,
    swing: PiecePhysics,
    /// Its vertices in its own frame, as its transform then places them (`deformed`); empty where they are where they
    /// are drawn already.
    own: Vec<[f32; 2]>,
}

impl CarriedSwing {
    pub(crate) fn new(layer: usize, swing: PiecePhysics, attachments: &[Attachment], mesh: &Mesh) -> Option<CarriedSwing> {
        let by = match attachments.iter().find(|a| a.layer() == layer) {
            Some(held) if held.hosts()[1].is_some() => By::Bridge,
            Some(_) => By::Host,
            None => By::Whole(Whole::of(mesh, layer)?),
        };
        Some(CarriedSwing { layer, by, swing, own: Vec::new() })
    }

    /// Whether it is laid only while it is shown itself, not for what is worn on it (a bridge).
    pub(crate) fn bridge(&self) -> bool {
        matches!(self.by, By::Bridge)
    }

    /// For a package taken in place of another: what is held on something hangs as it is carried for two frames.
    pub(crate) fn hang_still(&mut self) {
        if !matches!(self.by, By::Whole(_)) {
            self.swing.hang_still();
        }
    }

    /// Swings it in `positions`, where its carry has put it, at `t`. `held`: this frame's carries.
    pub(crate) fn apply(&mut self, mesh: &Mesh, positions: &mut [[f32; 2]], held: &[Carried], t: f64, physics: bool, air: Air) {
        let Some(range) = mesh.ranges[self.layer].clone() else { return };
        let (rest, at) = (&mesh.rest[range.clone()], &mut positions[range]);
        let transform = match &self.by {
            By::Bridge => {
                self.swing.apply(t, physics, air, rest, at, &IDENTITY);
                return;
            }
            By::Host => {
                let Some(carry) = held.iter().find(|k| k.layer == self.layer) else { return };
                self.own.clear();
                self.own.extend_from_slice(carry.keyed.as_deref().unwrap_or(rest));
                carry.drawn
            }
            By::Whole(whole) => {
                let Some(transform) = whole.told(rest, at) else { return };
                self.own.clear();
                self.own.extend_from_slice(rest);
                transform
            }
        };
        self.swing.apply(t, physics, air, rest, &mut self.own, &transform);
        self.place(mesh, &transform, positions);
    }

    /// Its vertices in `positions` where `transform` puts them, as it is swung.
    pub(crate) fn place(&self, mesh: &Mesh, transform: &[f32; 9], positions: &mut [[f32; 2]]) {
        let Some(range) = mesh.ranges[self.layer].clone().filter(|r| r.len() == self.own.len()) else { return };
        for (p, own) in positions[range].iter_mut().zip(&self.own) {
            *p = placed(transform, *own);
        }
    }
}
