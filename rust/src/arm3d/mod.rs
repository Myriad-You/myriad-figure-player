//! Her gesture arms as a 3D model (`arm3d*.ts`): measured at import from the gesture's picture
//! and the portrait (`Anime25DArmModel`), each side's arm is a tube of sleeve with a hand of
//! bones, posed between hanging and the gesture, the drawings only its textures. Ported file for
//! file from `myriad-figure`'s `src/anime25drig`, each checked against that runtime under Node
//! (`rust/scripts/arm3d-oracle.ts`).

// Built up file by file, bottom first; the side that plays them binds them last.
#![allow(dead_code)]
// Indexed loops, pixel by pixel and node by node, as the web's are: kept so to read against it.
#![allow(clippy::needless_range_loop)]

pub mod arms;
pub mod bake;
pub(crate) mod canvas;
pub(crate) mod carry;
pub mod cloth;
pub mod cloth_layer;
pub(crate) mod hung;
pub mod look;
pub mod math;
pub mod mesh;
pub mod model;
pub mod motion;
pub mod picture;
pub mod prepare;
pub mod reach;
pub mod side;
pub(crate) mod touch;
pub mod view;

#[cfg(test)]
mod tests;
