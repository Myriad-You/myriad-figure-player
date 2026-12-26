//! Charamove Player, a 2.5D figure's render layer, in Rust with wgpu: a rig package read and checked,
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

// The files sit in folders named as the TypeScript and Swift players' are (README.md), while the modules stay flat:
// `#[path]` keeps `crate::hair` from becoming `crate::hair::hair`, and every `super::` and visibility as it was. A new
// module of the crate takes a `#[path]` line here; arm3d/ declares its own in arm3d/mod.rs, and the two parts of the
// stage are declared in stage/stage.rs.

#[doc(hidden)]
#[path = "clothes/accessory.rs"]
pub mod accessory;
#[doc(hidden)]
#[path = "arms/arm.rs"]
pub mod arm;
#[path = "arms/carried.rs"]
mod carried;
#[doc(hidden)]
pub mod arm3d;
#[doc(hidden)]
#[path = "clothes/attach.rs"]
pub mod attach;
#[doc(hidden)]
#[path = "motion/blink.rs"]
pub mod blink;
#[doc(hidden)]
#[path = "package/capability.rs"]
pub mod capability;
#[doc(hidden)]
#[path = "body/chest.rs"]
pub mod chest;
#[path = "render/clip_masks.rs"]
mod clip_masks;
#[doc(hidden)]
#[path = "clothes/collar.rs"]
pub mod collar;
#[doc(hidden)]
#[path = "body/columns.rs"]
pub mod columns;
#[doc(hidden)]
#[path = "skin/contact.rs"]
pub mod contact;
#[doc(hidden)]
#[path = "skin/crown.rs"]
pub mod crown;
#[doc(hidden)]
#[path = "package/drawing.rs"]
pub mod drawing;
#[doc(hidden)]
#[path = "face/own_curve.rs"]
pub mod own_curve;
#[doc(hidden)]
#[path = "face/own_eye.rs"]
pub mod own_eye;
#[doc(hidden)]
#[path = "package/own_face.rs"]
pub mod own_face;
#[doc(hidden)]
#[path = "face/own_features.rs"]
pub mod own_features;
#[doc(hidden)]
#[path = "face/own_mouth.rs"]
pub mod own_mouth;
#[doc(hidden)]
#[path = "head/own_turn.rs"]
pub mod own_turn;
#[path = "stage/draw_switches.rs"]
mod draw_switches;
#[doc(hidden)]
#[path = "motion/driver.rs"]
pub mod driver;
/// What moves her: the driving interface and the basic driving (`driving.ts`, `basicDriving.ts`).
#[path = "motion/driving.rs"]
pub mod driving;
#[doc(hidden)]
#[path = "clothes/earwear.rs"]
pub mod earwear;
#[doc(hidden)]
#[path = "motion/loop_rate.rs"]
pub mod loop_rate;
#[doc(hidden)]
#[path = "motion/envelope.rs"]
pub mod envelope;
#[doc(hidden)]
#[path = "face/face.rs"]
pub mod face;
#[doc(hidden)]
#[path = "body/figure.rs"]
pub mod figure;
/// Her figure computed, not drawn, for a renderer that is not this crate's (a game engine's plugin).
#[path = "player/frame.rs"]
pub mod frame;
#[doc(hidden)]
#[path = "mesh/garment_mesh.rs"]
pub mod garment_mesh;
#[path = "mesh/garment_outline.rs"]
mod garment_outline;
#[doc(hidden)]
#[path = "arms/gesture.rs"]
pub mod gesture;
/// Her body's small answer to a raised hand (`gestureCarry.ts`).
#[path = "arms/gesture_carry.rs"]
pub mod gesture_carry;
#[doc(hidden)]
#[path = "clothes/glint.rs"]
pub mod glint;
#[doc(hidden)]
#[path = "hair/hair.rs"]
pub mod hair;
#[path = "hair/hair_tails.rs"]
mod hair_tails;
#[doc(hidden)]
#[path = "hair/hang.rs"]
pub mod hang;
#[doc(hidden)]
#[path = "player/hit.rs"]
pub mod hit;
#[doc(hidden)]
#[path = "head/keyform.rs"]
pub mod keyform;
#[doc(hidden)]
#[path = "light/light.rs"]
pub mod light;
#[path = "clothes/glint_pass.rs"]
mod glint_pass;
#[path = "render/levels.rs"]
mod levels;
#[path = "light/light_pass.rs"]
mod light_pass;
#[doc(hidden)]
#[path = "mesh/mesh.rs"]
pub mod mesh;
#[doc(hidden)]
#[path = "clothes/mount.rs"]
pub mod mount;
#[doc(hidden)]
#[path = "face/mouth.rs"]
pub mod mouth;
#[doc(hidden)]
#[path = "skin/neck.rs"]
pub mod neck;
#[doc(hidden)]
#[path = "package/package.rs"]
pub mod package;
#[doc(hidden)]
#[path = "clothes/piece_swing.rs"]
pub mod piece_swing;
#[path = "clothes/given_chains.rs"]
mod given_chains;
#[path = "clothes/carried_swing.rs"]
mod carried_swing;
#[path = "clothes/rest_brake.rs"]
mod rest_brake;
#[doc(hidden)]
#[path = "clothes/pieces.rs"]
pub mod pieces;
#[doc(hidden)]
#[path = "body/pitch.rs"]
pub mod pitch;
/// Her figure moved on its own by a driving (`FigurePlayer`, player.ts).
#[path = "player/player.rs"]
pub mod player;
/// One drawn frame of her as plain data, its JSON, and between two (`pose.ts`).
#[path = "pose/pose.rs"]
pub mod pose;
#[path = "pose/pose_key.rs"]
mod pose_key;
#[doc(hidden)]
#[path = "body/posture.rs"]
pub mod posture;
#[doc(hidden)]
#[path = "face/rebound.rs"]
pub mod rebound;
#[doc(hidden)]
#[path = "render/render.rs"]
pub mod render;
#[doc(hidden)]
#[path = "motion/response.rs"]
pub mod response;
#[doc(hidden)]
#[path = "package/semantics.rs"]
pub mod semantics;
#[doc(hidden)]
#[path = "head/shell.rs"]
pub mod shell;
#[doc(hidden)]
#[path = "skin/shoulder.rs"]
pub mod shoulder;
#[doc(hidden)]
#[path = "skin/skin.rs"]
pub mod skin;
#[doc(hidden)]
#[path = "clothes/split.rs"]
pub mod split;
#[doc(hidden)]
#[path = "stage/stage.rs"]
pub mod stage;
#[doc(hidden)]
#[path = "body/torso.rs"]
pub mod torso;
#[doc(hidden)]
#[path = "head/turn.rs"]
pub mod turn;
#[doc(hidden)]
#[path = "body/volume.rs"]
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
pub use posture::{Field, body_lift_limit};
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
#[path = "tests/tests.rs"]
mod tests;
#[cfg(test)]
#[path = "tests/tests_canvas.rs"]
mod tests_canvas;
#[cfg(test)]
#[path = "tests/tests_driving.rs"]
mod tests_driving;
#[cfg(test)]
#[path = "tests/tests_frame.rs"]
mod tests_frame;
#[cfg(test)]
#[path = "tests/tests_light.rs"]
mod tests_light;
#[cfg(test)]
#[path = "tests/tests_mouth.rs"]
mod tests_mouth;
#[cfg(test)]
#[path = "tests/tests_host.rs"]
mod tests_host;
#[cfg(test)]
#[path = "tests/tests_pose.rs"]
mod tests_pose;
#[cfg(test)]
#[path = "tests/tests_swap.rs"]
mod tests_swap;
#[cfg(test)]
#[path = "tests/tests_variants.rs"]
mod tests_variants;
#[cfg(test)]
#[path = "tests/tests_piece.rs"]
mod tests_piece;
#[cfg(test)]
#[path = "tests/tests_glint.rs"]
mod tests_glint;
#[cfg(test)]
#[path = "tests/tests_support.rs"]
mod tests_support;
