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
spaces kept, anything else `_`). Entries are stored, not compressed (the atlas and frames are PNGs already), dated
1980-01-01 and named in UTF-8, so the same files make the same zip. There is no ZIP64: a bundle over 4 GiB or 65 535
files is refused.

A bundle is written whole or not at all: the folder is written beside its place and renamed into it, and an existing
folder is never written over.

## 2. `bundle.json`

```json
{
  "format": "myriad-figure-bundle",
  "bundleVersion": 1,
  "name": "Mira",
  "packageId": "…",
  "figure": { "manifest": "figure/manifest.json", "atlas": "figure/atlas.png",
              "playbackVersion": 7, "atlasWidth": 2912, "atlasHeight": 2912 },
  "parameters": "parameters.json",
  "frames": { "index": "frames/index.json", "clips": ["idle", "blink"] },
  "license": { "player": "MIT", "text": "LICENSE.txt", "notice": "NOTICE.txt" },
  "files": [ { "path": "LICENSE.txt", "bytes": 2584, "sha256": "…" } ]
}
```

- `bundleVersion` rises when a file moves or changes meaning; a new file or field keeps it. A reader refuses a
  version it does not know.
- `packageId` is the host's id for the package (docs/format.md §1.3), recorded as given and absent when the host gave
  none. The bundle writer does not compute or check it.
- `figure.playbackVersion` and the atlas size are read from the package. The writer checks only what a plugin would
  otherwise trip over later: the manifest is JSON with an `anime25dPlayback` that has a version and layers, and the
  atlas is an 8-bit RGBA PNG without interlace whose size is the one the manifest's first texture gives.
- `frames` is `null` when the bundle has no frames; otherwise it names the clips in the index's order.
- `files` lists every other file with its size and SHA-256, in path order. `bundle.json` is not in it.

## 3. Parameters

`parameters.json` is `docs/driver.json`, copied as it is. It is the one list of what moves a figure, for every host:

```json
{ "version": 1,
  "numbers": [ { "name": "headYaw", "rest": 0, "min": -1, "max": 1, "poseV1Key": "angleX" }, … ],
  "switches": [ { "name": "breathing", "rest": true }, … ] }
```

- Each number has its **rest** (what the figure shows with nothing driving it) and its **range**; the player clamps
  to the range. Each switch has its rest.
- `poseV1Key` is the number's older name, which a version 1 pose and the native players (`rust/`, `swift/`) still use
  (docs/format.md §9.3). An engine plugin takes the `name`.
- One source, checked everywhere: the TypeScript player writes the file from its driver (`driverManifest()` from
  `DRIVER_LIMITS` and `IDENTITY_DRIVER` in `src/anime25drig/driver.ts`; `src/anime25drig/driverManifest.test.ts`
  fails when they differ, and `DRIVER_MANIFEST_UPDATE=1 pnpm test` rewrites it). The Rust and Swift players' tests
  check their key tables against it both ways: every key's rest and range is the file's, and every number in the file
  is one of their keys (the Swift player has no gesture arms yet and lacks the eight `hand…` numbers; its test names
  exactly those). The export crate copies it in at build time.
- `version` is the list's own version: raised when a field is renamed or removed or a rest or range changes meaning.
  Adding a field keeps it.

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

- Every frame is an 8-bit RGBA PNG of `width` × `height` pixels, straight (not premultiplied) alpha, sRGB, the
  figure where the player draws it on a canvas of that size (aspect-fit, centred).
- A clip plays its `frames` in order at `fps`; `loop` says whether its last frame leads back to its first. A clip may
  name a frame twice (a hold): it is one file.
- Frame paths are relative, `/`-separated, of ASCII letters, digits, `-`, `_` and `.`, and end in `.png`. The writer
  refuses an index whose files are missing, extra, of another size or not PNGs.
- An index may carry more fields (what drove each clip, for one); readers ignore what they do not know.

## 5. License

`LICENSE.txt` and `NOTICE.txt` are the repository's `LICENSE` and `NOTICE`: the player, its native ports and its
engine plugins are MIT, and they follow Anime2.5DRig (MIT), as NOTICE records. They cover the player's code. The
figure's artwork, in `figure/` and `frames/`, is not licensed by them; it stays its owner's.

## 6. Setting a bundle up

### Godot 4

- With the plugin (`engines/godot/`, coming with the native core): add the plugin's folder to the project, add a
  `MyriadFigure` node and point it at the bundle's `figure/` folder. It draws the figure live and exposes every
  parameter in `parameters.json` by its `name`.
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

Use the player itself (`@myriad-you/figure-player`, the README): it reads `figure/manifest.json` and
`figure/atlas.png` directly and draws the figure live. The frames are not needed.

### Anything else

Play the frames, or read the package with the Rust core (`rust/`) and draw its layers.

## 7. Writing a bundle

From Rust (the studio links this crate by git revision, as it links `myriad-figure-edit`):

```rust
use myriad_figure_export::{Frames, Options, Package, bundle, safe_name, write_dir, write_zip};

let frames = Frames::read_dir(&frames_dir)?; // or Frames { index, files } built in memory
let files = bundle(
    Package { manifest: &manifest_bytes, atlas: &atlas_bytes },
    &Options { name: "Mira", package_id: Some(&id), frames: Some(&frames) },
)?;
write_dir(&files, &out_dir)?;                              // a new folder
std::fs::write(&zip_path, write_zip(&files, &safe_name("Mira"))?)?; // or a zip
```

From a shell:

```sh
cargo run --release --manifest-path export/Cargo.toml -- [--zip] [--frames <dir>] [--name <name>] [--package-id <id>] <package dir> <out>
```

`<package dir>` holds `manifest.json` and `atlas.png`; `<out>` is the new folder, or with `--zip` the zip file. The
bundle is called after the package's folder unless `--name` is given.
