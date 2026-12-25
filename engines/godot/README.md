# Charamove Player for Godot 4

A GDExtension in Rust ([godot-rust](https://godot-rust.github.io)) with one node, `MyriadFigure`, which draws a Myriad
figure package live in a 2D scene. The figure is computed each frame by the player's native core (`rust/`,
`FigureCore`, docs/engine-export.md §8) and drawn with Godot's own canvas: each layer's triangles in order with a
material of their own, the irides clipped by their eye whites through masks drawn into viewports first. Godot 4.4 or
later.

## Building

```sh
engines/godot/stage.sh --release
```

builds the library (Rust from `rust-toolchain.toml`) into `demo/addons/myriad_figure/bin/` and copies the test figure
into `demo/figure/`. Open `demo/` in Godot: the figure follows the pointer and smiles while the mouse button is held.

To use it in a game, copy `engines/godot/demo/addons/myriad_figure/` (with its `bin/`) into the project, add a
`MyriadFigure` node and set its `package` to the folder holding the package's `manifest.json` and `atlas.png` (or
an export bundle's folder, which holds them in `figure/`). The node reads them as files, so an exported game must
carry them as they are: select the package's `atlas.png` in the FileSystem dock, set its importer to "Keep File
(exported as is)" in the Import dock and reimport, and add `*.json` to the export's non-resource files (Export →
Resources → "Filters to export non-resource files"). Or download the package to `user://` at run time and point
`package` there.

Keep the project's `rendering/viewport/hdr_2d` off (its default): the figure is drawn and blended in gamma space, as
the player draws her; with HDR 2D, Godot blends in linear light and her soft edges and shadows come out otherwise.

## The node

- Its origin is the top left of the figure's canvas, in canvas pixels (`canvas_size()`); scale and place it as any
  `Node2D`.
- Every number and switch of `parameters.json` (docs/driver.json) is a property, under `parameters/` and `switches/`,
  shown in the inspector with its range. From code: `set_parameter(name, value)`, `get_parameter(name)`,
  `set_switch(name, on)`, `parameter_names()`.
- `playing` (on): she moves by herself each frame, in the editor too. Off, `advance(seconds)` moves her.
- `bust_fade` (off): a bust fades out at its lower edge instead of ending in a cut.
- What is set is where she goes: she eases there as in the web player.
- Her idle plays over what the game sets: she blinks (`switches/autoBlink`), sways a little (`switches/idleSway`) and
  breathes (`switches/breathing`; her breath lifts her body while `torsoBreath`, `talking` or `singing` is on, and
  `hairWind` stirs her hair). Turn them off to drive her wholly. Each figure blinks and sways on its own clock.
  `switches/physics` off stops her hair, chest and earrings swinging: they follow her pose and hold where they are.
- Her jewellery glints now and then, as in the web player: a small star over an earring, a hair ornament or a
  necklace, drawn right after its piece.
- Her layers are drawn before the node's children: a hat or a speech bubble added as a child is drawn over her.
- What the core does not carry yet (`engineCore` in `parameters.json`: the modelled gesture arms, light, tears, the thinking
  sticker) is not drawn, nor are layers cut to others (`layer-clips`: they are drawn whole, but for the tongue and the teeth of a mouth of the figure's own, which are left out); the node warns once when a figure shows one, and `missing()` names them.

## Checking it

`demo/smoke.gd` loads the test figure, steps it and checks what the core computed; on a real renderer it reads the
frame back and looks for her skin and her irides. CI runs it in Godot 4.7.2 on Linux (drawn under Xvfb with Mesa's
software OpenGL) and macOS (headless):

```sh
godot --path engines/godot/demo --import --headless
godot --path engines/godot/demo -s res://smoke.gd
```

## License

MIT, as the rest of this repository. The plugin builds on the player's Rust port (`rust/`), published here under MIT.
It links godot-rust (`godot` on crates.io, MPL-2.0), used unmodified; its source is at
https://github.com/godot-rust/gdext.
