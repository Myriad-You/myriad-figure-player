//! The render layer of Myriad's 2.5D figure, in Rust with wgpu: a rig package read and checked,
//! her figure moved frame by frame from a driver (her head on its ball or by its turn keys, her
//! face, her hair, chest, clothes and what she wears swaying, her arms and, standing, her bones),
//! touch hit-testing, and the renderer. What moves her (the driver) is given each frame; deciding
//! it (performance, speech, behaviour) is the app's.
//!
//! Ported from the Swift player, which follows the TypeScript one in `src/` of this repository;
//! its motion derives from Anime2.5DRig (MIT, see `NOTICE`).
//!
//! The modules are public for the apps built on this crate and carry no promise between versions
//! before 1.0; the names re-exported here are the ones to use.

#[doc(hidden)]
pub mod accessory;
#[doc(hidden)]
pub mod arm;
#[doc(hidden)]
pub mod arm3d;
#[doc(hidden)]
pub mod attach;
#[doc(hidden)]
pub mod blink;
#[doc(hidden)]
pub mod capability;
#[doc(hidden)]
pub mod chest;
#[doc(hidden)]
pub mod collar;
#[doc(hidden)]
pub mod columns;
#[doc(hidden)]
pub mod contact;
#[doc(hidden)]
pub mod crown;
#[doc(hidden)]
pub mod driver;
/// What moves her: the driving interface and the basic driving (`driving.ts`, `basicDriving.ts`).
pub mod driving;
#[doc(hidden)]
pub mod earwear;
#[doc(hidden)]
pub mod envelope;
#[doc(hidden)]
pub mod face;
#[doc(hidden)]
pub mod figure;
/// Her figure computed, not drawn, for a renderer that is not this crate's (a game engine's plugin).
pub mod frame;
#[doc(hidden)]
pub mod garment_mesh;
mod garment_outline;
#[doc(hidden)]
pub mod gesture;
/// Her body's small answer to a raised hand (`gestureCarry.ts`).
pub mod gesture_carry;
#[doc(hidden)]
pub mod glint;
#[doc(hidden)]
pub mod hair;
#[doc(hidden)]
pub mod hit;
#[doc(hidden)]
pub mod keyform;
#[doc(hidden)]
pub mod light;
mod glint_pass;
mod kept;
mod levels;
mod light_pass;
#[doc(hidden)]
pub mod mesh;
#[doc(hidden)]
pub mod mount;
#[doc(hidden)]
pub mod mouth;
#[doc(hidden)]
pub mod neck;
#[doc(hidden)]
pub mod package;
#[doc(hidden)]
pub mod piece_swing;
#[doc(hidden)]
pub mod pieces;
#[doc(hidden)]
pub mod pitch;
/// Her figure moved on its own by a driving (`FigurePlayer`, player.ts).
pub mod player;
/// One drawn frame of her as plain data, its JSON, and between two (`pose.ts`).
pub mod pose;
mod pose_key;
#[doc(hidden)]
pub mod posture;
#[doc(hidden)]
pub mod rebound;
#[doc(hidden)]
pub mod render;
#[doc(hidden)]
pub mod response;
#[doc(hidden)]
pub mod semantics;
#[doc(hidden)]
pub mod shell;
#[doc(hidden)]
pub mod shoulder;
#[doc(hidden)]
pub mod skin;
#[doc(hidden)]
pub mod split;
#[doc(hidden)]
pub mod stage;
#[doc(hidden)]
pub mod torso;
#[doc(hidden)]
pub mod turn;
#[doc(hidden)]
pub mod volume;

pub use arm3d::reach::Aim as ArmAim;
pub use attach::{Held, Hold};
pub use blink::{GazeBlink, Idle};
pub use capability::Part;
pub use collar::Contact;
pub use crown::{Band, Crown};
pub use driver::{Driver, Key};
pub use driving::{BasicDriving, BasicFigure, BoundBody, Driving, FrameSample, Switches};
pub use envelope::{Outfit, Profile as MotionEnvelope};
pub use face::{Figure, Stickers, angle_z_for_roll, head_roll};
pub use frame::FigureCore;
pub use gesture_carry::GestureCarry;
pub use hair::Hair;
pub use hit::{Hit, Region};
pub use mesh::{Mesh, Vertex};
pub use mouth::{MouthSetup, MouthTexture};
pub use neck::{Contour, Neck};
pub use package::{
    ATLAS_MAX_BYTES, ATLAS_MAX_SIDE, Anchors, Atlas, Cut, Eye, EyeAnchor, Layer, Lattice, MANIFEST_MAX_BYTES, PLAYBACK_VERSIONS_READ, Playback, Rig, RigError, ShellProfile, Side,
    Strand, TurnKey, premultiply,
};
pub use player::{FigurePlayer, Prepared};
pub use pose::{FigurePose, POSE_VERSION, PoseError};
pub use posture::Field;
pub use render::{ATLAS_FORMAT, Renderer};
pub use response::{Inertia, PoseResponse, respond};
pub use shoulder::{Shoulders, Touch};
pub use stage::{Pose, PoseFrame, Stage, StageFrame, Sticker};
pub use turn::HeadTurn;

static STEADY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Every chance she takes comes out even, 0.5, as the Mac's player is driven to be set beside
/// her (`advance(random: { 0.5 })`): only for comparing players, frame by frame.
#[doc(hidden)]
pub fn steady_chance(on: bool) {
    STEADY.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// Her chances come out even (`steady_chance`).
pub(crate) fn steady() -> bool {
    STEADY.load(std::sync::atomic::Ordering::Relaxed)
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_canvas;
#[cfg(test)]
mod tests_driving;
#[cfg(test)]
mod tests_frame;
#[cfg(test)]
mod tests_light;
#[cfg(test)]
mod tests_mouth;
#[cfg(test)]
mod tests_host;
#[cfg(test)]
mod tests_pose;
#[cfg(test)]
mod tests_swap;
#[cfg(test)]
mod tests_variants;
#[cfg(test)]
mod tests_piece;
#[cfg(test)]
mod tests_glint;
#[cfg(test)]
mod tests_support;
