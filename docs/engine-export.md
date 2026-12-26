# Exporting a figure to a game engine

A figure leaves Myriad for a game engine as a **bundle**: the figure package as it is (docs/format.md), the list of
parameters that move it, optionally the figure pre-drawn as sequence frames, and the player's license, in one folder
or zip. One program writes bundles, the Rust crate in `export/` (`myriad_figure_export`), so the studio, scripts and
CI make the same bundle from the same package.

Why our own bundle and not a generic 2D skeleton format: a figure is not bones and slots. Its head turns by turn
keyforms and a ball-shaped shell, what it wears rides on the part it hangs from, its hair, chest and cloth swing by
their own physics, and each iris is clipped by its eye white. A bone format keeps none of that. So an engine gets the
package itself and a thin plugin around the player's core (Godot first, `engines/godot/`; Unity and Unreal later,
on the same engine-neutral core), and, for any engine without a plugin, the figure drawn by the player as sequence
frames.

## 1. Layout

```
<name>/
  bundle.json            what is here (§2)
  figure/manifest.json   the package, byte for byte as stored
  figure/atlas.png
  parameters.json        the driver's parameters (§3)
  frames/index.json      sequence frames, when the bundle has them (§4)
  frames/<clip>/<n>.png
  LICENSE.txt            the player's license (MIT) and the work it follows (§5)
  NOTICE.txt
  README.md              a short pointer to this document
```

As a zip, every file is under one root folder named after the figure (`safe_name`: letters, digits, `-`, `_` and
inner spaces kept, anything else `_`, at most 64 characters and 128 bytes, a `_` after a name Windows keeps for a device such as
`CON`). Entries are stored, not compressed (the atlas and frames are PNGs already), dated 1980-01-01 and named in
UTF-8, so the same files make the same zip. There is no ZIP64: a bundle of 4 GiB or more, or of 65 535 files or more,
is refused. The text files the writer carries (`parameters.json`, `LICENSE.txt`, `NOTICE.txt`) are written with LF
line ends wherever it was built.

A bundle is written whole or not at all, and never over anything: the folder's name is claimed first (it must not be
there), the files are written into a scratch folder beside it and moved into its place; a zip file is written beside
its place and linked into it only if the name is still free. On failure nothing is left. The folder's or file's parent
must exist. Only a crash or a kill midway can leave the empty claimed folder and a hidden `.<name>.partial-…` beside
it; a host may remove both.

## 2. `bundle.json`

```json
{
  "format": "myriad-figure-bundle",
  "bundleVersion": 1,
  "name": "Mira",
  "packageId": "5f0c…",
  "figure": {
    "manifest": "figure/manifest.json",
    "atlas": "figure/atlas.png",
    "playbackVersion": 7,
    "atlasWidth": 2912,
    "atlasHeight": 2912
  },
  "parameters": "parameters.json",
  "frames": { "index": "frames/index.json", "clips": ["idle", "blink"] },
  "license": { "player": "MIT", "text": "LICENSE.txt", "notice": "NOTICE.txt" },
  "files": [{ "path": "LICENSE.txt", "bytes": 2584, "sha256": "4b67…" }]
}
```

- `bundleVersion` rises when a file moves or changes meaning; a new file or field keeps it. A reader refuses a
  version it does not know.
- `packageId` is the host's id for the package (docs/format.md §1.3), recorded as given and absent when the host gave
  none. The bundle writer does not compute or check it.
- `figure.playbackVersion` and the atlas size are read from the package. The writer checks only what a plugin would
  otherwise trip over later: the manifest is JSON with an `anime25dPlayback` that has layers and a version the player
  reads (7, 8, 9 or 10, docs/format.md §3), and the atlas is an 8-bit RGBA PNG without interlace whose size is the one the
  manifest's first texture gives, where it gives one.
- `frames` is `null` when the bundle has no frames; otherwise it names the clips in the index's order.
- `files` lists every other file with its size and SHA-256, in byte order of the paths (so `LICENSE.txt` comes before
  `figure/…`). `bundle.json` is not in it.

## 3. Parameters

`parameters.json` is `docs/driver.json` as it is, with `docs/engine-support.json` added as its last field,
`engineCore`. It is the one list of what moves a figure, for every host:

```json
{
  "version": 1,
  "numbers": [{ "name": "headYaw", "rest": 0, "min": -1, "max": 1, "poseV1Key": "angleX" }],
  "switches": [{ "name": "breathing", "rest": true }]
}
```

(one entry of each shown, `engineCore` left out; the file has 70 numbers and 10 switches)

- Each number has its **rest** (what the figure shows with nothing driving it) and its **range**; the player clamps
  to the range. Each switch has its rest.
- `poseV1Key` is the number's older name: a version 1 pose was written with it (docs/format.md §9.3), and the native
  players (`rust/`, `swift/`) still call the field by it inside. An engine plugin takes the `name`, as every player's
  `set` does.
- One source, checked everywhere: the TypeScript player writes the file from its driver (`driverManifest()` from
  `DRIVER_LIMITS` and `IDENTITY_DRIVER` in `src/motion/driver.ts`; `src/motion/driverManifest.test.ts`
  fails when they differ, and `DRIVER_MANIFEST_UPDATE=1 pnpm test` rewrites it). The Rust and Swift players' tests
  check their key tables against it both ways: every key's rest and range is the file's, and every number in the file
  is one of their keys, the eight `hand…` numbers of the gesture arms included. The export crate copies it in at build
  time.
- `version` is the list's own version: raised when a field is renamed or removed or a rest or range changes meaning.
  Adding a field keeps it.
- `engineCore` is what the native core an engine plugin draws with (§8) does not carry yet, each part with the
  numbers and switches that only it reads (setting them moves nothing in a plugin, but for what an entry's `about`
  says the frame does carry: the `hand…` numbers raise her drawn gesture arms, and her body answers them, in the frame;
  only her modelled arms are not in it):

  ```json
  {
    "version": 1,
    "core": "myriad-figure-player (rust/), FigureCore",
    "unsupported": [{ "name": "gesture-arms", "about": "…", "numbers": ["handWaveL", "…"], "switches": [] }]
  }
  ```

  Today: `gesture-arms` (her modelled gesture arms; the eight `hand…` numbers), `light`, `tears`, `thinking-sticker`, `atlas-sampling`,
  `layer-clips` (the layers a version 10 package cuts to others: a frame draws them whole, but for the tongue and the teeth of the figure's own mouth, docs/format.md §5.15.3, which it leaves out), `glow` (a renderer setting for glasses). Most of these come off as the native ports catch up with the TypeScript player. The Rust crate's `frame::UNSUPPORTED`, `UNSUPPORTED_NUMBERS` and `UNSUPPORTED_SWITCHES` are held to this
  file by its tests; a part comes off the list when the core carries it. The sequence frames (§4) are drawn by the
  TypeScript player and show everything. A version 9 figure split into pieces is played by the core as
  docs/format.md §5.14.5 says, so `pieces` is not on the list.

## 4. Sequence frames

The figure drawn by the TypeScript player, frame by frame, as transparent PNG sequences: the fallback any engine can
play as sprite animation. `frames/index.json`:

```json
{
  "framesVersion": 1,
  "fps": 30,
  "width": 768,
  "height": 1024,
  "clips": [
    { "name": "idle", "loop": true, "frames": ["idle/0000.png", "idle/0001.png", "…"] },
    { "name": "blink", "loop": false, "frames": ["blink/0000.png", "…"] }
  ]
}
```

- Every frame is an 8-bit RGBA PNG, not interlaced, of `width` × `height` pixels (each 1 to 16 384), straight (not
  premultiplied) alpha, sRGB, the figure where the player draws it on a canvas of that size (aspect-fit, centred).
- `fps` is over 0 and at most 240. A clip plays its `frames` in order at `fps`; `loop` (required, a boolean) says
  whether its last frame leads back to its first. Clip names are unique (an engine makes an animation of each). A
  clip may name a frame twice (a hold): it is one file. At most 60 000 frames in all.
- Frame paths are relative and `/`-separated; each part is lower-case ASCII letters, digits, `-`, `_` and `.`, neither
  starts nor ends with a dot and is not a name Windows keeps for a device (`con`, `aux`, `com1`, …); the path ends in
  `.png`. So a path names the same one file on every system, whether it ignores case or not. No frame is also a folder
  of frames, nor under `index.json`. The writer refuses an index whose files are missing, extra, of another size or
  not PNGs.
- An index may carry more fields (what drove each clip, for one); readers ignore what they do not know.

### 4.1 Recording frames

The frames are drawn by this player and read back from its canvas (`recordFigureFrames` in
`src/pose/frameRecorder.ts`, exported from `@myriad-you/figure-player/workbench`). It runs in any page with
WebGL2: the studio's webview, or headless Chromium from the script below. The recorder keeps its own clock (each frame
is one tick of `1 / fps` seconds) and seeds what is left to chance, so the same package and options make the same frames
on the same browser and GPU. A frame the same as one already made (a held pose) is written once and named again.

Each clip starts from rest: the driver back at every rest, nothing moving her on her own (no idle sway, hair wind or
blinks), held still at mid-breath, then run 1.5 s unrecorded so her hair and chest settle (4 s after a clip that
breathed, as the breath fades out over about 3). Then the driver is asked for
the clip's values, and she eases there as she does for any host, while frames are taken. So every clip but `idle`
begins at the same pose, and a game can cut from one clip's first frame to another's. (The same
clips with the same options make the same frames.)

| Clip | Loops | Seconds | What drives it |
|---|---|---|---|
| `idle` | yes | 3.4 | breathing only: whole breaths, as many (up to 10) as make a whole number of frames, so its last frame leads into its first: one at 30 or 60 fps, five at 12 or 24 |
| `blink` | no | 0.5 | one blink |
| `mouth-a`, `-i`, `-u`, `-e`, `-o` | no | 0.4 | the mouth opening to each vowel's shape (`jaw`, `mouthWide`, `mouthRound`), held at its end |
| `smile`, `angry`, `sad`, `surprised`, `blush` | no | 0.8 | an expression (`eyeSmile`, `lipCurve`, `anger`, `browLift`, `eyeWide`, `accentBlush`, …), held at its end |
| `look-n`, `-ne`, `-e`, `-se`, `-s`, `-sw`, `-w`, `-nw` | no | 0.8 | the head and eyes turning toward that way on the picture (north up, east image right), held |

The index gives each clip's driver values (`set`, and `blink` or `breathing` where they apply), so a clip can be
recorded again or matched by a live plugin. Played backwards, a held clip returns to rest. A host can record its own
clips: `recordFigureFrames(playback, atlasUrl, rigManifest, { clips, width, height, fps, onFrame })` with
`FigureFrameClip` records, checked by `checkFrameClips`.

From a shell (Chromium from `pnpm exec playwright install chromium`):

```sh
pnpm record-frames <package dir> <out dir> [--width W] [--height H] [--fps N] [--clips idle,blink] [--software] [--check]
```

It writes `index.json` and the frames into the new `<out dir>`, ready for `myriad-figure-export --frames <out dir>`.
Frames default to the package's canvas, scaled down to 768 pixels wide where it is wider, at 30 fps. The figure is
fitted inside the frame and centred; the player draws it at most twice its canvas's size, so in a frame larger than
that it stays that size. `--software` draws with SwiftShader, on a machine without a GPU (CI does). `--check` fails if
a frame is all but empty or a clip never moves within itself. The test figure (`src/fixtures/test-figure/`, drawn from
shapes by `scripts/test-figure.ts` so CI has a package without anyone's artwork) makes 489 frames at 30 fps; a held
pose is written once, so there are fewer files.

## 5. License

`LICENSE.txt` and `NOTICE.txt` are the repository's `LICENSE` and `NOTICE`: the player, its native ports and its
engine plugins are MIT, and they follow Anime2.5DRig (MIT), as NOTICE records. They cover the player's code. The
figure's artwork, in `figure/` and `frames/`, is not licensed by them; it stays its owner's.

## 6. Setting a bundle up

### Godot 4

- With the plugin (`engines/godot/`, its README): build it (`engines/godot/stage.sh --release`), copy
  `engines/godot/demo/addons/myriad_figure/` into the project, add a `MyriadFigure` node and set its `package` to
  the bundle's folder (or its `figure/`). It draws the figure live with the native core (§8) and exposes every
  parameter in `parameters.json` by its `name` as a property; it blinks, breathes and sways by itself unless those
  switches are turned off. Godot 4.4 or later; for an exported game, see its README on carrying the package.
- Without it: import `frames/` and build a `SpriteFrames` resource with one animation per clip (speed `fps`, looping
  as `loop`), played by an `AnimatedSprite2D`. Keep the textures' filter linear and their import's
  "Premult Alpha" off: the PNGs hold straight alpha.

### Unity

- Frames: import `frames/` as sprites (Texture Type Sprite, Alpha Is Transparency on, no compression for crisp
  lines), make one Animation Clip per clip at `fps` with its loop time from `loop`, and play them from an Animator.
- A native plugin will wrap the same core as Godot's.

### Unreal Engine

- Frames: import `frames/` as textures, make Paper2D sprites from them and one Flipbook per clip at `fps`.
- A native plugin will wrap the same core as Godot's.

### Web

Use Charamove Player itself (`@myriad-you/figure-player`, the README): it reads `figure/manifest.json` and
`figure/atlas.png` directly and draws the figure live. The frames are not needed.

### Anything else

Play the frames, or read the package with the native core (§8) and draw what it computes.

## 7. Writing a bundle

From Rust (the studio links this crate by git revision, as it links `myriad-figure-edit`):

```rust
use myriad_figure_export::{ExportError, Frames, Options, Package, bundle, safe_name, write_dir, write_zip_file};

let frames = Frames::read_dir(&frames_dir)?; // or Frames { index, files } built in memory
let files = bundle(
    Package { manifest: &manifest_bytes, atlas: &atlas_bytes },
    &Options { name: "Mira", package_id: Some(&id), frames: Some(&frames) },
)?;
write_dir(&files, &out_dir)?;                                  // a new folder
write_zip_file(&files, &safe_name("Mira"), &zip_path)?;        // or a new zip file
// write_zip(&files, root, &mut any_writer) streams the same zip anywhere.
```

`bundle` borrows the package's and the frames' bytes; a zip streams out file by file, so memory holds the files once.
Every call blocks on the disk or on hashing: a host with an event loop runs it off that loop (Tauri:
`tauri::async_runtime::spawn_blocking`). `ExportError::Exists` means the folder or file is already there (pick
another name); the other variants say what was wrong with the package, the frames or the disk.

From a shell:

```sh
cargo run --release --manifest-path export/Cargo.toml -- [--zip] [--frames <dir>] [--name <name>] [--package-id <id>] <package dir> <out>
```

`<package dir>` holds `manifest.json` and `atlas.png`; `<out>` is the new folder, or with `--zip` the zip file. The
bundle is called after the package's folder unless `--name` is given.

## 8. The native core

An engine plugin does not draw with the player's renderer; it asks the Rust crate (`rust/`,
`myriad_figure_player::FigureCore`) for each frame as numbers and draws them with the engine's own meshes and
shaders. Nothing in it is any engine's: Godot's plugin wraps it first, Unity's and Unreal's will wrap the same.

```rust
use myriad_figure_player::FigureCore;

let mut core = FigureCore::read(&manifest_bytes, &atlas_bytes)?;
let layout = core.layout();          // once: atlas, UVs, triangles, layers
core.set("headYaw", 0.4);            // any number of parameters.json, by name, clamped to its range
core.set_switch("breathing", true);  // any switch of parameters.json; autoBlink, idleSway, followPointer start off
let frame = core.step(1.0 / 60.0);   // each frame: seconds since the last
```

- What is set is where she goes, as with the web player's `set`: each frame the core runs the player's own basic
  driving on it (`FigurePlayer` in the crate: her crying mouth, her silly face's hold on her mouth, her head turned
  with her torso, everything kept within what her outfit lets her do), eases her there at the player's rates, and
  lets her head and body follow with their weight. A host sets targets; it does not ease them itself. The driving's
  own blinks, sway and look at the pointer start off in the core: a host turns them on with `autoBlink`, `idleSway`
  and `followPointer` (`set_pointer`, `blink_now`), or plays its own, a sway by setting numbers and a blink with
  `set_blink(left, right)`, which is laid over her eased lids as the player lays its own (Godot's plugin plays its
  own). `thinking` moves nothing. `talking` and `singing` only let her breath lift her body, as `torsoBreath` does; her mouth is
  its numbers. `physics` off stops her hair, her chest's volume, her soft parts, her standing body's give and her
  earrings swinging: they follow her pose and hold where they are, as in the player.
- `Layout` does not change while the package is the same: the canvas size, the atlas (RGBA, premultiplied, gamma
  space, top row first), each vertex's UV, the triangles, and per layer its name, role, side, vertices and
  triangles (take the vertices a range of triangles uses from its indices: her neck under a collar draws through
  the collar's opening, whose vertices come after every layer's). Her neck's fade into an open top (`NeckFade`),
  her crying eyes' places and how much of a bust may fade at its lower edge (`bottom_fade`) are there too, and the
  star her jewellery's glints draw (`star`, `star_size` pixels square, premultiplied white).
- `Frame` is one frame: every vertex where it is drawn (canvas pixels, y down, the body's roll, rise and pitch
  already applied), the mask draws, the draws in order (each a layer's triangles with its opacity, colour multiple,
  clip, neck fade and why it is there: `Own`, `Behind` her face, her scalp's `Crown` redraw, a `BrowOverHair`), her
  jewellery's glints (`glints`: at most two showing, each once for every place its piece is drawn in, part way through a switch; the four corners of a square, the draw it comes right after, a
  colour multiple and an opacity), a block of the atlas when the painted mouth was painted anew, and `missing`: the
  parts of `engineCore` this frame shows and does not carry.
- Drawing a frame: clear four mask channels and draw `masks` into them, each `src + dst·(1 − src)` per channel; then
  draw `draws` in order over a transparent target with premultiplied blending (one, one minus source alpha),
  multiplying the sampled colour by `tint` and then everything by `opacity`, and clipping by the mask as `Clip`
  says: an iris by its eye white's channel, the scalp's redraw by the face's silhouette and its band, a brow shown
  through the hair by the face's coverage; a neck draw marked so fades as `NeckFade` says. What is seen from behind her
  face (an earring on the side her head turns away) is there twice, whole each time, with `by_face` saying where:
  `On`, just before her face, only where the face's coverage is at least `painted`, so that the face's own soft edge is
  laid over it, and `Past`, in its own place, only where it is less. A plugin that does not read `by_face` leaves out
  the first (`DrawKind::Behind`), and so draws it once, whole, in its own place, as before her head turned; drawing both,
  its soft edges come out heavier, and it lies over what is drawn between it and her face. Right after the draw a
  glint names, draw the star on its square (two triangles, `0, 1, 2` and `2, 1, 3`, the star's corners at its
  corners, read at its full size with bilinear filtering and no mipmaps), blended and multiplied as a draw is and
  not clipped, but past the face only where the draw it names is `Past` it; what is drawn after covers it. A host may fade a bust's
  lower edge as `bottom_fade` says (off by default, as the TypeScript player draws the cut). Upload the atlas as it
  is (no sRGB decode) and blend in gamma space, as the player does; sample its mipmaps no coarser than level 1.5
  (its regions are 8 pixels apart). That is what the TypeScript player draws, step by step, but for what
  `engineCore` lists.
- `step` keeps the player's clock: at least a millisecond, at most a quarter second caught up (the rest let go), in
  even substeps of at most 0.05 s.

It is held to the TypeScript player by numbers: `rust/fixtures/frame-oracle.json` is what the player itself
(`FigurePlayer`, its own driving) drew of the test figure (`src/fixtures/test-figure/`) asked through two seconds of
turns, nods, lids, mouths, a torso turn and the body's lean, rise and pitch, every tenth frame's layers (opacity, and
each vertex where the GPU puts it, for every layer drawn). `rust/src/tests/tests_frame.rs` asks the core the same and fails
beyond 0.001 px, an opacity off by 0.0001 or a different order (today: 0.0001 px at most); further tests there
check the redraws behind her face, of her scalp and of her brows, the eye masks, tints and substeps on poses the
test figure does not reach by itself. `pnpm exec tsx rust/scripts/frame-oracle.ts >
rust/fixtures/frame-oracle.json` makes the reference again, with Chromium from `pnpm exec playwright install chromium`.
`rust/fixtures/frame-oracle-neck-depth.json` is the same with the test figure's torso given a `neckDepth` (0.4, as a
bust's package may give one; kept in the file as `neckDepth`), made again by `FRAME_ORACLE_NECK_DEPTH=0.4 pnpm exec
tsx rust/scripts/frame-oracle.ts > rust/fixtures/frame-oracle-neck-depth.json`.
