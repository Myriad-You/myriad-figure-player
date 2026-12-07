//! Her gesture arms as a 3D model (`arm3d*.ts`): measured at import from the gesture's picture
//! and the portrait (`Anime25DArmModel`), each side's arm is a tube of sleeve with a hand of
//! bones, posed between hanging and the gesture, the drawings only its textures. Ported file for
//! file from `myriad-figure`'s `src/anime25drig`, each checked against that runtime under Node
//! (`scripts/arm3d-oracle.ts`).

// Built up file by file, bottom first; the side that plays them binds them last.
#![allow(dead_code)]
// Indexed loops, pixel by pixel and node by node, as the web's are: kept so to read against it.
#![allow(clippy::needless_range_loop)]

pub mod arms;
pub(crate) mod bake;
pub(crate) mod cloth;
pub(crate) mod cloth_layer;
pub(crate) mod look;
pub(crate) mod math;
pub(crate) mod mesh;
pub(crate) mod model;
pub(crate) mod motion;
pub(crate) mod picture;
pub(crate) mod prepare;
pub(crate) mod reach;
pub(crate) mod side;
pub(crate) mod view;

#[cfg(test)]
mod tests;
