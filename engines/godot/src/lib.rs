//! A Myriad figure in Godot 4 (docs/engine-export.md §6, §8): the `MyriadFigure` node draws a figure package live
//! with what the native core (`myriad_figure_player::FigureCore`) computes each frame, and plays a small idle over
//! what the game sets.

use godot::prelude::*;

mod figure;
pub mod idle;
mod shaders;

struct MyriadFigureExtension;

#[gdextension]
unsafe impl ExtensionLibrary for MyriadFigureExtension {}
