# Edit records

An **edit record** is the list of changes someone made to one outfit's figure after it was imported: a piece taken
off, a colour changed, a piece drawn over another, how a piece moves. A host saves an edited figure by applying the
record to the package it was made on; the result is a new package (docs/format.md), stored beside the old one.

The record, not the package, is what is kept: when the same portrait's figure is built again (fitted again, an
expression or gesture redrawn, imported again), the host applies the record to the new package before using it. A
package that should carry a record and has not had it applied is not used.

A record is always the whole of what was changed since the figure was built, applied to the package as built (its
**base**), never to a package a record made. The result carries both (`editRecord`, `editBase`, §5), so wherever the
package goes the record goes with it:

- **Saving** an edit: the host applies the editor's whole record to the base the current package names (or to the
  current package, when it names none). Clearing a skipped step, undoing one, or folding two colour changes of one
  piece into one (§4.2) is a change to the record, saved the same way.
- **Building again**: the host applies the record the replaced package carries to the new package, which becomes the
  base.
- **Changing what a record does not** (pose corrections, moving parts found again, a stance): the host makes that
  change on the base, then applies the record to the result.

The host keeps the base: a package is never deleted while a package names it.

One program applies records: the Rust crate in `edit/` (`myriad_figure_edit::apply`). Every host links it, so a
record makes the same bytes wherever it is applied. This document is its contract; `edit/fixtures/cases.json` pins
what it makes.

## 1. Form

UTF-8 JSON, as docs/format.md §1.1. Unknown fields anywhere are refused: a record a program does not fully understand
is not applied in part.

```json
{
  "recordVersion": 1,
  "basis": { "sourceMasterAssetId": "…" },
  "steps": [
    { "op": "remove", "target": "earwear:birdcage@l" },
    { "op": "recolor", "target": "topwear:bow", "hue": 120, "saturation": 0, "lightness": -10 },
    {
      "op": "recolor",
      "target": "topwear",
      "hue": 0,
      "saturation": 0,
      "lightness": 0,
      "tint": { "color": "#e6a0b4", "strength": 100 }
    },
    { "op": "order", "target": "headwear:clip-star", "above": "front-hair" },
    { "op": "motion", "target": "neckwear:choker", "motion": null },
    {
      "op": "add",
      "target": "headwear:clip-star@l",
      "label": "星星发夹",
      "image": "41f970ac…",
      "x": 412,
      "y": 160,
      "mount": "front-hair",
      "above": "front-hair"
    },
    {
      "op": "assign",
      "target": "objects:brooch",
      "label": "胸针",
      "from": "topwear",
      "mask": "0c9a7966…",
      "x": 380,
      "y": 520,
      "mount": "torso"
    },
    { "op": "joint", "target": "elbowL", "x": 212.5, "y": 640 },
    { "op": "rename", "target": "topwear:bow", "label": "领结" }
  ]
}
```

(`replace`, §4.9, goes before a `recolor` of the same layer. The image hashes are cut short here; a record writes all
64 digits.)

| Field | Rule |
|---|---|
| `recordVersion` | exactly `1` |
| `basis.sourceMasterAssetId` | text(512). The manifest's `sourceMasterAssetId`: the portrait the figure was made from. |
| `steps` | array, applied in order |

Every text field of a record (`sourceMasterAssetId`, `target`, `above`, `below`, `bone`, `material`, `label`, `from`,
`layer`)
is text(n) as docs/format.md §2.4 counts it: UTF-16 code units, not blank once trimmed. A `motion` step must write its
`motion` out, a `chain` step its `chains`; a missing one is not taken for `null`. A coordinate (`x`, `y`, `anchor`) is docs/format.md §2.4's: a
number within ±16384, in canvas pixels.

**Basis.** A record applies only to a package whose manifest has the same `sourceMasterAssetId`. A package of another
portrait (the portrait redrawn or uploaded again) voids the record: the premise it was made on is gone. The program
refuses it (`EditError::Basis`); the host does not replay it.

**Versions.** A renamed or removed step or field, or a step whose meaning changes, raises `recordVersion`. A program
refuses a version it does not know. A new kind of step, or a new field a step may leave out, does not raise it: a
program that does not know it refuses the whole record already (an unknown `op` or field is not well formed), and every
record written before it means what it meant. `add`, `assign` and `joint` came after the first four steps, in version
1, `recolor`'s `tint` (§4.2) after those, `replace` (§4.9) and `rename` (§4.10) after that, `region` (§4.11) after those,
`hold` (§4.12), then `chain`, `strands` and `arm` (§4.13, §4.14, §4.15), and `anchor` and `turn` (§4.16, §4.17) last. `replace` was at first skipped on an arm's picture (`not-editable`) where it is now applied: a
program from before that makes another package of such a record, and refuses nothing. So every host that
applies records takes a program that knows a step or field before any editor writes it: on a host that does not, one
tinted piece keeps the whole record from being applied, not that step alone. A host keeps a record its program cannot
read, as it keeps any other (it may have been made by a newer program): it does not apply it, and it does not throw it
away.

**Images.** A record never holds an image. `add`, `assign`, `region` and `replace` name theirs by content: `image` and `mask` are the
SHA-256 of the PNG file's bytes, 64 lowercase hex digits. The host keeps the images (an image store) and supplies them
beside the record when it applies it (`apply_with_images(manifest, atlas, record, base, &images)`, where `images` is
any `Images`: a `HashMap` or `BTreeMap` from hash to bytes, or the host's own store, which may lend the bytes or
fetch them when asked (`fn png(&self, hash) -> Option<Cow<[u8]>>`); `image_id(bytes)` names an image,
`EditRecord::images()` lists the ones a record needs). The store is kept with the record: a record is applied again
whenever the figure is built again (above), so an image is kept as long as a record names it. An image that is not
supplied, whose bytes are not the ones its hash names, or that is not an 8-bit RGBA PNG, not interlaced, at most 8192
a side, is an error for the whole record (`EditError::Image`): the record cannot be applied as written.

## 2. Targets

Every step names a `target`:

- a **piece id** (`topwear:bow`, `earwear:birdcage@l`; the form is the import pipeline's piece contract);
- a **coarse class** (`earwear`, `topwear`): the layers of that role that name no piece, which on a package from
  before pieces is every layer of that role;
- on a package without pieces, a **layer name** (`recovered-earwear-2`).

Layers name their piece in a `piece` field, and the playback lists its pieces in a table (`pieces.pieces`, each with
an `id` and a `kind`), from playback version 9 (docs/format.md §5.14). On an older playback those fields mean nothing
(docs/format.md §2.5) and are not read: a layer is found by its name or role alone.

A layer is the target when:

- its `piece` is the target (version 9 on); or
- its `name` is the target, or begins with the target and a `.` (a piece's sub-layers, `topwear:cardigan.front`); or
- it names no piece and its `role` is the target.

A **piece id** is spelt as playback version 9 spells one (docs/format.md §5.14.1): `<class>:<slug>`, then `@l` or `@r`
for one of a pair (the side of the picture, docs/format.md §2.2), or a class alone. The class is one of `headwear`,
`eyewear`, `earwear`, `neckwear`, `topwear`, `bottomwear`, `handwear`, `legwear`, `footwear`, `objects` and `skin`
(`PIECE_CLASSES`); a target or a `mount` may name a piece of any of them, and a step makes pieces of the classes its
section says (`add` §4.5, `assign` §4.6). The slug is `[a-z0-9]+(-[a-z0-9]+)*`, at most 32 characters, its last segment neither all digits nor `l`, `r`, `left`, `right`,
`top`, `bottom`, `lining` or `copy` (suffixes the player's role resolution strips). A second piece of one kind takes
`-b`, `-c`, not `-2`. An id spelt otherwise is an error for the record.

`replace` and `strands` name one layer instead (§4.9, §4.14), and `rename` a piece of the table (§4.10). `region` names a layer beside its
target (§4.11). The target of `hold` and `arm` is a gesture, of the arm its `side` says (§4.12, §4.15), of `joint` and `anchor` a point's name (§4.7, §4.16), and of `turn` a turn key's family (§4.17).

`remove`, `recolor`, `order`, `motion` and `chain` change only what is worn or held. Every layer of the target must have one of
the roles `headwear`, `earwear`, `neckwear`, `topwear`, `bottomwear`, `legwear`, `footwear`, `objects`; otherwise the
step is skipped (`not-editable`). `handwear` is the arm and hand. A layer of a piece whose table entry has `kind: "body"` (skin
left inside a garment's coarse layer) is not editable either.

## 3. Outcomes

Each step ends `done` or `skipped` with a reason:

| Reason | When |
|---|---|
| `target-missing` | No layer is the target: it was taken off by an earlier step, or the outfit was split again without it (for `remove`, `recolor` and `region`, nor does any layer hold a region of it, version 9). For `joint`, the package's anchors or skeleton are not records to put a joint in; for `chain` and `add` with `motion`, the profile's `parts` is not a list; for `rename`, the piece table does not list the piece, or there is none; for `hold` and `arm`, no layer is the gesture of that arm; for `anchor`, the package has no such point; for `turn`, no such key, or not that way. |
| `not-editable` | A layer of the target is not worn or held (for `assign`, also `from`, §4.6; for `replace`, the hair and the arms' pictures are taken too, §4.9); `region`'s `layer` is not a picture of an arm (§4.11); no layer of `chain`'s target swings by chains (§4.13); `strands`' layer is not hair (§4.14); for a piece only other layers hold part of, its class or table entry says it is not (§4.1). |
| `shared-cut` | Another layer is cut from the same atlas pixels (`recolor`, `assign`'s `from`, `region`'s `layer`, `replace`; for `remove` and `recolor`, also as a layer holding a region of the target, version 9), or a mask lies over a layer `remove` clears a region in, or a mask lies over `assign`'s `from` or `replace`'s layer (version 9). |
| `reference-missing` | `above`/`below` names no layer, or overlaps the target (`order`, `add`); no layer is `assign`'s `from`, or `region`'s `layer`. |
| `would-empty` | Removing it would leave no layers. |
| `holds-others` | Another layer is drawn only inside of it (`remove`; version 10 on, a clip's `inside`, docs/format.md §5.15.2): with it gone that layer would show nowhere. Remove that one first. |
| `out-of-range` | The moved layers' new `z` would fall outside ±16384 (`order`, `add`, `assign`); a joint would, in its layer's own pixels, or would leave a bone shorter than a pixel (`arm`); the mouth's bounds (`anchor`), or a lattice's box or offsets (`turn`), would. |
| `too-many-parts` | A new moving part would make more than 64 (`motion`, `chain`, `add`; docs/format.md §5.10). |
| `exists` | The piece a step would make is there already (`add`, `assign` with a `label`), or the piece joined has every name `assign` gives a layer of it. |
| `mount-missing` | Nothing in the package is what the new piece is mounted on (`add`, `assign`). |
| `atlas-full` | The atlas has no room for the new pixels and cannot grow to hold them within 8192 a side, or the cuts would cover it more than four times over (`add`, `assign`, `region`; docs/format.md §5.12). |
| `too-many-layers` | A new layer would make more than 128 (`add`, `assign`; docs/format.md §5.3). |
| `mask-empty` | The mask covers none of the layer's drawn pixels (`assign`, `region`), or only ones that are another piece's (`region`). |
| `too-many-pieces` | A new piece would make the piece table list more than 128 (`add`, `assign` with a `label`; version 9 on, docs/format.md §5.14.3), or a layer say it holds part of more than 128 (`region`; §5.14.2). |
| `picture-changed` | The layer does not hold the pixels its new picture was made from (`replace`, §4.9): the figure was built again and drawn otherwise, or an earlier step changed them. |
| `picture-size` | The new picture is not the size of the layer's cut (`replace`). |
| `holds-pieces` | The layer holds regions of other pieces (`replace`; version 9, `pieceRegions`). |
| `old-version` | The playback is of version 7 or 8, which has no `pieceRegions` (`region`, §4.11). |
| `no-model` | The gesture is drawn flat, without a model of the arm to hold elsewhere (`hold`, §4.12) or to put a joint of (`arm`, §4.15). |

A skipped step stays in the record; the host shows the reason beside it and lets the user clear it. A record that is
not well formed (bad version, unknown op or field, a value out of bounds) is an error for the whole record.

## 4. Steps

### 4.1 `remove`

Takes the target's layers out of `layers`; its moving parts (`partProfile.parts` whose `layer` is one of them); and,
when a removed layer names the target as its piece, the target's own keys in `turnKeyforms` and `bodyTurnKeyforms`
and its entry in the piece table. A coarse class's turn keys are shared with what else wears that class, and a family
merely spelt like a layer's name is another thing: both stay. The removed layers' pixels stay in the atlas, unused;
before version 9, and where the target lies in no other layer, the atlas is not changed at all.

From version 10, the removed layers' names go out of `drawing` too (docs/format.md §5.15), which may name no layer that
is not there: out of what is moved, what is cut, and what others are cut to. A switch or a clip left with no layer to
move or cut is dropped, and so are a switch whose place was removed and a clip left with nothing to keep off. Skipped
(`holds-others`) when a layer that stays is drawn only inside of the removed ones.

The figure's own eyes and mouth (`drawing.ownFace`, docs/format.md §5.15.3) are kept as they came by every step. A layer
it names is not editable, whatever its role (`not-editable`): the lines it is drawn along stay.

From version 9, a piece also lies in other layers where their `pieceRegions` say (docs/format.md §5.14.2: a cardigan's
sleeve in an arm's layer). Removing it clears those pixels in each such layer (every channel to 0) and takes the
target out of that layer's `pieceRegions` and `pieces` (each field dropped when it is left empty). A pixel is in a
region as docs/format.md §5.14.4 reads a mask: its middle, on the canvas, over the mask stretched across the layer's
canvas rectangle, at the atlas pixel there, in from an alpha of 128. If another layer's cut overlaps such a layer's,
or a mask lies over it (clearing would lose the mask's alpha), nothing is changed (`shared-cut`). A piece that only
other layers hold part of (a bracelet in a hand's layer) is a target too, when its class is one of the roles above and
the table does not call it the body's: removing it clears its regions and takes its turn keys and table entry.

### 4.2 `recolor`

| Field | Rule |
|---|---|
| `hue` | integer, −180…180: degrees to turn the hue |
| `saturation` | integer, −100…100: percent of the way toward full saturation (+) or grey (−) |
| `lightness` | integer, −100…100: percent of the way toward white (+) or black (−) |
| `tint` | optional: `{ "color", "strength" }`, both given. `color` is `#rrggbb` in lowercase hex digits, `strength` an integer, 0…100: percent |

For each pixel inside the target's atlas cuts (each cut in whole pixels as the player crops it, `layerCropRect`: the
corner and the size each rounded to the nearest pixel, at least one; once per pixel where cuts overlap) with alpha above 0: convert straight RGB to HSL; turn the hue; move saturation and lightness as
above; convert back; multiply each channel by the tint's, if there is one; and round each channel, once, to the nearest
of 0…255. Alpha is kept. A pixel with no saturation (a grey, an outline) keeps none from the shift: only its lightness
moves. If any other layer's cut overlaps the target's, nothing is changed
(`shared-cut`).

**Tint.** What gives a white, grey or black piece a colour, which the shift cannot. With `c` the tint's colour in a
channel (0…1) and `s` its strength (0…1), the channel is multiplied by `1 − s·(1 − c)`: at 0 the pixel is as the shift
left it, at 100 it is the colour times the pixel. White becomes the colour itself, a grey a darker one, so folds and
shading stay, and black stays black.

The shift comes first, whatever the order the fields are written in, so its three fields say what the tint falls on:

- a black or very dark piece takes a colour once `lightness` raises it (black at `lightness` 50 is drawn as a middle
  grey, then tinted);
- a piece of another colour takes the tint's own once `saturation` is −100; without that the two colours multiply, to a
  darker and duller one.

It is not a colouring (the tint's hue and saturation at the pixel's own lightness): that leaves white white and black
black, since a lightness of 1 or 0 has no hue, and so does nothing for a white shirt.

From version 9:

- a pixel of the target's layers inside an accent's mask (docs/format.md §5.14.3, the accents of any piece in the
  table whose `layer` names one of the target's layers, the first layer of that name) keeps its colour: a button or
  a print stays as it was; so does a pixel inside another piece's region in the target's layers, which is that
  piece's;
- the target's regions in other layers (`pieceRegions`, as §4.1 reads them) are recoloured with it, pixel by pixel
  as above, and so is a piece that only other layers hold part of (§4.1). If another layer's cut overlaps such a
  layer's, nothing is changed (`shared-cut`).

The arithmetic is plain IEEE double precision, with no fused operations and no trigonometry
(`edit/src/recolor.rs`), so every platform rounds the same. Recolouring twice is two lossy steps, and a second shift
turns the first one's tint; an editor merges a target's colour changes, its tint with them, into one step.

### 4.3 `order`

Exactly one of `above` and `below`, a target named as §2 (any role). The target's layers, in their own order, move to
directly after the last layer of `above`, or directly before the first layer of `below`. The player compares stacking
by `z` (docs/format.md §5.3; a layer without one counts its index), so each moved layer takes a `z` too, evenly spaced
between two bounds:

- `above`: from the highest `z` among the reference's layers, to the `z` of the layer now after the moved ones if that
  is higher, else to one more than the highest;
- `below`: from the `z` of the layer now before the moved ones if that is lower than the lowest among the reference's
  layers, else one less than the lowest, to that lowest.

So the moved layers stack over every layer of `above` (under every layer of `below`) in the player's comparisons as
in the drawing order. If a new `z` would leave ±16384, nothing moves (`out-of-range`).

### 4.4 `motion`

`motion` is `null`, or:

| Field | Rule |
|---|---|
| `motion` | `"rigid"`, `"sway"`, `"dangle"` or `"flutter"` |
| `anchor` | [x, y], canvas coordinates |
| `bone` | text(64) |
| `material` | text(64) |
| `stiffness`, `weight` | share |

`null` removes the target's moving parts. Otherwise each existing part drawn in one of the target's layers takes these
fields (its `name`, `box` and `separate` stay). If there is none, a part is added: `name` the target, `layer` its first
layer, `separate: true`, `box` that layer's rectangle, unless the profile already holds 64 (`too-many-parts`). A
package without `partProfile` gets one with `source: "none"`.

From version 9 the piece table says how a piece moves too (docs/format.md §5.14.3), and the step writes it as it
writes the parts: for each piece every layer of which is the target's (a layer that names no piece is of its role's
class, docs/format.md §5.14.2), the table's entry, where it lists that piece, takes these six fields as its `motion`,
or `null` when the step's is `null`. A target named as a piece id or a coarse class, its layers naming it as §2 has
them, is such a piece; so is one named by a layer when that layer is all its piece has. A piece only some of whose
layers are the target's (one sub-layer of several, named by its name) keeps its entry: the step did not set it as a
whole. Where one target is the whole of two pieces and the step gave only the first a part (above), only that one's
entry takes the motion. The player moves parts by `partProfile` alone, so none of this changes what is drawn. A table that does not list the piece
gets no entry, a skipped step writes neither, and this step does not write `humanFields` (only `rename` does, §4.10):
the record the package carries (§5) is what says a person changed it.

### 4.5 `add`

A new piece from an image: an accessory the user drew, or one a generator made for them.

```json
{
  "op": "add",
  "target": "headwear:clip-star@l",
  "label": "星星发夹",
  "image": "41f970ac5832ceaf7d8bb53c2c41d381ccaaa71b9a995058bd68c7576ef089c5",
  "x": 412,
  "y": 160,
  "mount": "front-hair",
  "above": "front-hair",
  "motion": { "motion": "dangle", "anchor": [418, 160], "bone": "head", "material": "metal", "stiffness": 0.6, "weight": 0.4 }
}
```

| Field | Rule |
|---|---|
| `target` | the new piece's id (§2): class `headwear`, `earwear`, `neckwear` or `objects` |
| `label` | text(64): the name people see (the piece table's `label`) |
| `image` | the image, by hash (§1): a cut-out, clear around the piece |
| `x`, `y` | coordinates: where the image's top-left corner goes on the canvas. It is placed 1:1, one image pixel to one canvas pixel. |
| `mount` | what it is worn on and follows (docs/format.md §5.3.7): `front-hair`, `back-hair`, `face`, `ears@l`, `ears@r`, `neck`, `torso`, `waist`, `handwear@l`, `handwear@r`, `legwear@l`, `legwear@r`, `footwear@l`, `footwear@r`, or a piece id (a coarse class included) |
| `above` / `below` | exactly one, a target named as §2: where it is stacked, as `order` places a piece (§4.3) |
| `motion` | optional: how it moves on its own, as `motion`'s (§4.4); absent or `null`, it does not |

The classes are what is worn or held and carried rigid on what it is worn on (docs/format.md §5.3.7); a brooch on a
blouse is an `objects` piece mounted on the `torso`. A `headwear` or `earwear` piece is worn on the head (`front-hair`,
`back-hair`, `face`, `ears@*`), a `neckwear` piece on the body (any other part); an `objects` piece on either, and any
of them on a piece. Another pairing is an error for the record.

The step makes one layer: `name` the id; `role` its class; `group` `head` for `headwear` and `earwear`, `body` for
`neckwear`, and for `objects` the mount's (`head` on the head's parts above, `body` on the others, the group of the
mount's first layer on a piece); `depth` the import tool's for the role (`headwear` 1.2, `earwear` 0.97, else 1);
`side` `L` or `R` by the id's `@l`/`@r`, else `null`; `phys`, `fade` `null`; `x`, `y` as given and `w`, `h` the image's
size; `strands` empty; `mount`; and, from playback version 9, `piece` the id. It is stacked as `order` would place it.
With `motion`, it gets a moving part as `motion` adds one. From version 9 the piece table gets
`{ id, label, kind: "accessory", side, host: mount, follow: "host", source: "human", motion }` (`motion` `null` when
it has none), and a table where there was none.

**Where its pixels go.** The image is copied, pixel for pixel, into the atlas at the first place, by rows from the top
and then by columns from the left, at least 8 pixels (docs/format.md §7's gutter) from every layer's cut, every mask
(version 9: the layers' `pieceRegions` and the pieces' `accents`, docs/format.md §5.14.4, whose pixels are their own)
and every rectangle the rig manifest's parts (`parts[].vertices[].uv`, those of `textures[0]`) draw from. The places tried are
the atlas's edge and 8 pixels past each such rectangle's right or bottom edge. The 8 pixels about the new cut are
cleared. When there is no such place, the atlas grows: 8 pixels and the image's height taller (and as wide as the image,
if it is wider), the image at its left edge below everything. Every layer's cut and every mask is written for the new
size: each share is `round(share × old) / new` (in pixels of the old edge, rounded, divided by the new edge, in double
precision), so each names the same pixels as before. The atlas grows only when every cut and mask lies on whole pixels
(each share times its edge within 1e-3 of a whole number; docs/format.md §7 asks writers for that): one between pixels
could round to other pixels at the new size, so an atlas holding one has no room (`atlas-full`). The rig manifest's parts' texture
coordinates (those of `textures[0]`) are written as `(uv × old) / new`, and `textures[0]`'s `width` and `height`, where
it gives them, as the new size. A share or coordinate of 0 is left as written. A cover over four (docs/format.md §5.12,
the masks counted with the cuts) is no room either, whether the image would fit or the atlas would grow.

Skipped: `exists` (a layer is the target, or the table lists it), `reference-missing`, `mount-missing` (no layer is
the mount: a body part's role, of its side or of none; a piece's layers as §2), `too-many-layers`, `too-many-pieces`,
`too-many-parts` (with `motion`), `atlas-full`, `out-of-range` (§4.3). A skipped `add` changes nothing.

### 4.6 `assign`

The ownership brush: pixels the import gave the wrong layer (a brooch left in the blouse, a clip in the fringe) moved
into a layer of their own.

```json
{
  "op": "assign",
  "target": "objects:brooch",
  "label": "胸针",
  "from": "topwear",
  "mask": "0c9a7966f390d8c109755e02ee81ac260221f4525773e2fe952dd91f7b52f9f6",
  "x": 380,
  "y": 520,
  "mount": "torso"
}
```

Into a piece the package has:

```json
{ "op": "assign", "target": "topwear:bow", "from": "topwear", "mask": "0c9a7966…", "x": 380, "y": 520 }
```

| Field | Rule |
|---|---|
| `from` | text(512): the layer whose pixels move, by `name` (the first so named) |
| `mask` | an image, by hash (§1), placed 1:1 with its top-left at (`x`, `y`) on the canvas: a pixel is in the mask when its alpha is 128 or more |
| `x`, `y` | coordinates |
| `target` | where the pixels go: with `label`, a new piece (an id as §2, of a worn or held class); without, a piece the package has (an id or a coarse class, §2) |
| `label` | text(64), for a new piece |
| `mount` | optional, for a new piece only: what it follows, as `add`'s |

**Why a mask image and not a polygon.** The brush paints pixels, and a mask is what it paints; a polygon would have to
approximate the strokes, and filling one pins a rasterising rule (which pixels an edge takes) every host would have to
match. A mask in canvas coordinates, not the atlas's, still means the same pixels when the figure is built again and
its atlas is packed differently.

Each pixel of the layer's cut (whole pixels, as `recolor` takes it) whose alpha is above 0 moves when the mask's pixel
under the middle of where it is drawn on the canvas is in the mask: for the cut `[x0, y0, x1, y1)` and the layer's
rectangle (`x`, `y`, `w`, `h`), cut pixel (u, v) is drawn at `x + (u − x0 + 0.5)/(x1 − x0)·w`,
`y + (v − y0 + 0.5)/(y1 − y0)·h`. The moved pixels' bounding box, with only the moved pixels in it, becomes a new cut,
placed as `add` places an image (§4.5, the atlas grown if need be), and a new layer drawn over the canvas that box
covered, at the source's scale. In the source the moved pixels become clear (all four channels 0).

The new layer is stacked directly over the source, so at rest the figure looks as it did. From version 10 it goes into
`drawing` (docs/format.md §5.15): moved and cut where the source is, or, joining a piece, where that piece's first layer
is; named beside the source wherever others are cut to that (a cut that keeps the piece it joins inside or outside of
the source takes it there, not among what is cut); and what is moved to just over the source is moved to over it. It is:

- for a new piece: `name` the id, `role` its class, `depth` the source's (so it keeps its place as the head turns),
  `group` the class's, else (`objects`) the mount's, else the source's; `side` by the id; `phys`, `fade` `null`;
  `mount` when given (from version 9, only when the class is one whose layers the player carries on what they are
  worn on: `headwear`, `earwear`, `neckwear`, `objects`, docs/format.md §5.3.7); `piece` and a table entry
  (`source: "human"`, `host` the mount, `follow: "host"` when the layer has a `mount`) from version 9. From version 9
  a garment (`topwear`, `bottomwear`, `legwear`, `footwear`) given a mount keeps it only as the table's `host`: a
  garment's layers are played by its role's family whatever they say (docs/format.md §5.14.5), so it follows that
  (`follow` absent);
- for a piece the package has: a layer of that piece named `<target>.brush` (then `.brush-b`, … `.brush-z`), with the
  `role`, `depth`, `group`, `phys`, `fade`, `side`, `mount` and `piece` of the piece's first layer, so it is drawn and
  turned as the piece is. It takes none of the piece's moving parts (`partProfile` names parts by layer): of a piece that
  swings or dangles on its own, the moved pixels stay with what the piece is worn on while the rest of it swings.

A new piece's table entry has `kind` `accessory` for the classes `add` makes (and `eyewear`), `body` for `skin`,
`garment` for the others.

**What is left under them.** Nothing is painted into the hole: the source keeps no pixels where the moved ones were,
and at rest the new layer covers it exactly. Where the new layer then moves differently from the source (its own
swing, another role's motion, another depth), what was drawn under the source shows at the edge; taken off later
(`remove`), the piece leaves the hole, as any piece does that was drawn over something not drawn whole (the pieces
contract's `hiddenComplete`). Between two layers of one depth and one role that move together, nothing shows.

`from` must be a layer of a worn or held role (§2), or of the hair (`front-hair`, `back-hair`), and not a body piece.
Skipped: `reference-missing` (no layer is `from`), `not-editable` (`from`, or the piece the pixels join, is not one
`assign` may change), `exists`, `target-missing` (the package has no piece `target` to join), `mount-missing`, `too-many-layers`, `too-many-pieces`, `shared-cut` (another layer's cut
overlaps `from`'s), `mask-empty`, `atlas-full`, `out-of-range`.

### 4.7 `joint`

```json
{ "op": "joint", "target": "elbowL", "x": 212.5, "y": 640 }
```

Puts a joint of the skeleton found on the portrait (`anchors.skeleton.joints`, docs/format.md §5.4) at (`x`, `y`),
coordinates. `target` is one of the 23 joint names: `nose`, and `eye`, `ear`, `shoulder`, `elbow`, `wrist`, `hip`,
`knee`, `ankle`, `bigToe`, `smallToe`, `heel` each with `L` or `R` (the side of the picture). Its `score` is kept. A
joint the skeleton does not list is listed, with `score` 1; a package without a skeleton gets one,
`{ "model": "edit-record", "joints": { … } }`. The atlas is not changed. Skipped (`target-missing`) when the playback
has no `anchors` record, or its `skeleton`, its `joints` or the joint is there but not a record. Other points the format keeps are not joints
of this step: the anchors (`neckPivot`, `bodyPivot`, …: `anchor`, §4.16) and a gesture arm's own model (`arm`, §4.15).

### 4.8 Taking a piece out of a package

Not a step: `myriad_figure_edit::extract(manifest, atlas, target)` reads a package and changes nothing. It gives what an
`add` step needs to put the same piece on another figure (an editor's "take it from another outfit"), or `None` when no
layer is `target` (§2: a piece, a coarse class, a layer):

| Field | What |
|---|---|
| `png`, `image` | the picture, and its hash (§1), for the image store and `add`'s `image` |
| `x`, `y` | its top-left corner on the canvas, whole pixels: `add`'s `x`, `y` |
| `role` | the role of the target's first layer. `add` makes pieces of `headwear`, `earwear`, `neckwear`, `objects`; the caller names a piece of another role as one of those (a brooch from a blouse as `objects:…`). |
| `motion` | the part `chains` are of, else the first drawn in one of its layers, as `motion` gives it (§4.4); `None` without one |
| `chains` | the chains of joints it swings by, as `chain` gives them (§4.13), on this package's canvas: those of the first of its layers whose own part gives it some (docs/format.md §5.10.2). `None` without any a `chain` step would take. `add` takes none: see below. |
| `mount` | its first layer's `mount`, else its table entry's `host` (version 9 on), when it is one `add` takes (§4.5); else `None`. `mount_fits(class, mount)` says whether it fits the class the piece is added as. |
| `label` | its table entry's `label` (version 9 on) |

`chains` are put on the added piece by a `chain` step after the `add`. They go where the drawing goes: moved and scaled
on the canvas, so are they and `motion`'s `anchor`; only its clear edges cut off (which changes `x` and `y`, not where it
is drawn), neither is. Of a target of several layers that each have chains, only the first's are given: to keep them
all, take each layer by its name. How a piece swings by its chains goes also by the words in its id and `label`
(docs/format.md §5.10.1): one added under other words may swing as another kind of thing.

The picture covers the whole canvas pixels the target's layers' rectangles cover (each rectangle's left and top
rounded down, right and bottom up). Each layer is drawn in the package's order as the player stretches its cut
(whole pixels, as `recolor` takes it) over its rectangle: canvas pixel (i, j) takes the cut pixel under its middle,
nearest; each over the ones before with straight alpha (`α = a + b(1 − a)`, colour `(c·a + d·b(1 − a)) / α`, each
channel rounded to the nearest level, in double precision). A layer drawn 1:1 on whole pixels gives back its cut's
pixels exactly. It is written as the crate writes every PNG (§5), so the same pixels make the same bytes and the same
hash. A target larger than 8192 a side is an error.

A piece taken out of another figure was drawn for that figure's canvas: the caller places it (`x`, `y`) and stacks
it on the new one, under a new id when the new one has that piece already. `motion.anchor` is in the old figure's
canvas too: moved by an offset, the piece's anchor moves by the same.

### 4.9 `replace`

A layer drawn again by hand: what showed through where a piece was taken off painted in, the rim it left painted out.

```json
{ "op": "replace", "target": "topwear", "of": "5d41402a…", "image": "41f970ac…" }
```

| Field | Rule |
|---|---|
| `target` | text(512): the layer, by `name` (the first so named) |
| `of` | the fingerprint of the pixels the picture was made from: 64 lowercase hex digits |
| `image` | the new picture, by hash (§1), of the size of the layer's cut in atlas pixels |

The picture is copied, pixel for pixel, over the layer's cut (whole pixels, as `recolor` takes it). Nothing is scaled,
so what was not drawn on stays as it was; the layer's place on the canvas, its keys and its parts are kept. A piece of
several layers takes a step for each: one lies over another, and a picture of them together lacks what is under.

**The picture to draw on.** `myriad_figure_edit::layer_picture(manifest, atlas, name)` reads a package and changes
nothing. It gives, for the layer so named (`None` without one), `png`, the cut as it is, clear edges and all; `of`; and
`x`, `y`, `w`, `h`, the canvas rectangle it is stretched over. `extract` (§4.8) is not for this: it draws a piece on
the canvas's pixels, which may not be the cut's.

**Which package to take it from: the one the steps before it leave.** Apply the record up to where the step goes, and
call `layer_picture` on the result; with no step before it that touches the layer, that is the base (above). Where the
step goes depends on what the picture is for:

- *after* a step that takes pixels out of the layer (`assign` from it, `remove` of a piece whose region it holds), to
  paint in what that left. Put before an `assign`, a picture with the hole already painted in would have the paint
  moved out as the piece, and the piece itself lost, with every step `done`;
- after the step that makes the layer (`add`, `assign`): the base has none so named;
- *before* a `recolor` of the layer, so that its colour can still be changed: put after it, the picture is of the
  recoloured pixels, and another hue makes it skipped.

The first two hold always; the last gives way to them. Where a `recolor` of the layer comes before the `assign` or
`remove` the hole is from, the step goes after both, and is drawn again if that colour is changed.

**Drawing on it again.** The person goes on from the last picture (its `image`), and the new step takes the last one's
place, with the last one's `of`. But where a step between has taken pixels out of the layer (the first case above), the
last step stays, and the new one goes after that step, its picture and `of` taken from what it left: put back in the
last one's place, it would lose the piece as above.

An editor that changes, adds or takes away a step before this one which touches the layer has it skipped, mostly as
`picture-changed` (`target-missing` where the layer was that step's, `holds-pieces` where the piece it took off is back),
and has the person draw again.

**The fingerprint** is the SHA-256 of the picture's width and height (each 32-bit, little-endian), then its pixels by
rows, R, G, B, A, a pixel whose alpha is 0 taken as four zeros. The step is skipped (`picture-changed`) when what the
layer holds, as the steps before have left it, has another. So a picture drawn for one figure is never laid over a
layer the import has since drawn otherwise; where the figure was built again and the layer came out the same, it holds,
wherever in the atlas or on the canvas the layer now is.

`target` must be a layer `assign` takes pixels from (§4.6): of a worn or held role, in a piece or in none (a garment's
whole layer, the skin drawn in it with it), or of the hair; not a body piece; or an arm's picture (below). Skipped: `target-missing` (no layer is so
named), `not-editable`, `holds-pieces` (its `pieceRegions` say another piece lies in it: taking that piece off clears
those pixels, and what was painted there with them, so it goes after the `remove`), `shared-cut` (another layer's cut,
or a mask, lies over the layer's), `picture-changed`, `picture-size`. The masks of accents over the layer
(docs/format.md §5.14.3) are kept: they are stretched over the same rectangle, and so mark the same places of the new
picture. As with `recolor`, the rig manifest's `parts` that share the layer's pixels change with it; the player does
not draw them.

**An arm's picture** (`handwear`, `arm-variant`, `arm-variant-hand`) is drawn on the same way. What is painted shows
where the layer is drawn, and how much of it that is depends on the layer:

- a gesture without a `model` (docs/format.md §5.3.6), and a hanging arm (`handwear`) on a side whose gestures have none,
  are drawn as they are: what is painted past the old edge shows as well;
- a hanging arm on a side with a modelled gesture is drawn on the model too: painted inside its old edge it shows, past
  that edge it is cut off above the elbow. (While a gesture of that side without a `model` comes up and goes, the hanging
  arm is drawn as it is.) Raised, the arm wears this picture by the shoulder, whatever the gesture's
  own picture has there: a change to the whole sleeve goes into both;
- a gesture with a `model` is not drawn as a flat picture. Its sleeve and hand are taken from the picture inside the
  outlines the `model` measured on the old one (`armOutline`, `handOutline`), so a new pattern, a colour or a crease on the
  arm shows (by the shoulder, the hanging arm's does), and an arm or a finger painted past its outline is cut off there, for the most part. Another silhouette
  needs the gesture made again, not this step. A hand's picture (`arm-variant-hand`) may show the face or the chest
  about the hand: they are not drawn, and painting on them changes nothing (but for a small patch of skin colour shut in by
  the hand, which is taken for a piece of it that the outline left out). What is rubbed out of the hand in it, inside
  `handOutline` but for a margin along it, is drawn in the `model`'s `skin`. The `model`'s own colours (`skin`, `shade`, `line`)
  stay as they were measured: a hand painted another skin shows the old one, in part, on its way up and between gestures;
- one arm is in several layers (hanging, each gesture, each gesture's hand): each takes a step of its own.

A `region` of the layer (§4.11) goes after.

### 4.10 `rename`

```json
{ "op": "rename", "target": "topwear:bow", "label": "领结" }
```

Gives the entry `target` (a piece id or a coarse class, §2) of the piece table (`pieces.pieces`, from playback version
9) the name `label`, text(64), and lists `label` in its `humanFields`: a name set by hand, for whatever reads the table
and would name the piece itself. Where the figure is built again the record is applied again, and names it so again.
Skipped (`target-missing`) when the table does not list it, or there is none. A piece an earlier step makes has its
name in that step (`add`, `assign`): an editor writes it there.

A name can say how a piece of a garment swings, where its id does not (docs/format.md §5.10.1: the id is read first,
then the name). The import's ids say it, so naming a piece changes how it moves only where its id has none of those
words.

### 4.11 `region`

The arms' pictures are of the arm and what it wears in one: hanging (`handwear`), in a gesture (`arm-variant`), and a
gesture's hand (`arm-variant-hand`). This says which of a picture's pixels are a garment's, so that a step on the
garment reaches its sleeve.

```json
{
  "op": "region",
  "target": "topwear",
  "layer": "arm-variant-wave-L",
  "mask": "0c9a7966f390d8c109755e02ee81ac260221f4525773e2fe952dd91f7b52f9f6",
  "x": 96,
  "y": 610
}
```

| Field | Rule |
|---|---|
| `target` | the piece the pixels are: a piece id or a coarse class (§2), of a worn or held class |
| `layer` | text(512): the arm's layer, by `name` (the first so named), of role `handwear`, `arm-variant` or `arm-variant-hand` |
| `mask` | an image, by hash (§1), placed 1:1 with its top-left at (`x`, `y`) on the canvas, as `assign`'s (§4.6) |
| `x`, `y` | coordinates |

The mask lies where the layer's own rectangle is on the canvas: for a gesture, where the gesture was drawn, not where
the player holds the arm.

No pixel moves or changes. The layer's `pieces` list the target, and its `pieceRegions` get a region of it
(docs/format.md §5.14.2), whose mask, as large as the layer's cut, is placed in the atlas as `add` places an image
(§4.5, the atlas grown if need be). It marks each pixel of the cut whose alpha is above 0 and which is drawn under the
step's mask (as `assign` reads one, §4.6), but for those another piece's region in the layer marks: they stay that
piece's. Where the layer has a region of the target already, the import's or an earlier step's, the new one takes its
place; it is not added to it.

`recolor` and `remove` then reach those pixels (§4.1, §4.2): the sleeve turns with the garment, and is cleared with it,
which leaves the arm's picture without a sleeve. An editor that marks a sleeve only so that it turns writes the step
only for a garment it recolours. `recolor` of the target goes after its `region`: before, it does not reach the sleeve.

Skipped: `old-version` (the playback is of version 7 or 8; a host that wants the step to hold reads the package into
version 9 first, docs/format.md §3.4, and makes that the base), `target-missing` (no layer is `target` nor holds a region of it),
`not-editable`, `reference-missing` (no layer is `layer`), `too-many-pieces`, `shared-cut` (another layer's cut
overlaps `layer`'s), `mask-empty`, `atlas-full`.

### 4.12 `hold`

```json
{ "op": "hold", "target": "wave", "side": "L", "out": 0.05, "up": -0.03, "forward": 0, "swivel": 0.1 }
```

Where a gesture holds the hand, off where it is drawn (docs/format.md §5.3.5 `held`): the hand put a little higher or
further out than the picture has it, the elbow turned out.

| Field | Rule |
|---|---|
| `target` | text(64): the gesture, as a layer's `armVariant.gesture` names it (`wave`, `point`, `chest`, `chin`, …) |
| `side` | `"L"` or `"R"`: the arm, by the layer's `side` |
| `out`, `up` | numbers within ±0.25, in arm lengths: away from the body, and up |
| `forward` | optional, 0 when left out; the same, toward the viewer |
| `swivel` | optional, 0 when left out; within ±0.5, radians: the elbow's turn about the line from shoulder to hand |

Every layer that is this gesture of this arm and has a `model` gets `armVariant.held`, in place of the one it had: the
place is measured from the drawn one, not from the last step's. `forward` and `swivel` are written when they are not 0;
with all four 0 the field is taken off, and the gesture is held as drawn. No pixel changes, nor the `model`. A player
that does not know the field holds the gesture as drawn.

Skipped: `target-missing` (no layer is this gesture of this arm), `no-model` (one is, drawn flat).

### 4.13 `chain`

```json
{ "op": "chain", "target": "neckwear:ribbon", "chains": [[[212, 301], [205, 330], [198, 362]], [[212, 301], [226, 360]]] }
```

`chains` is a list of 1 to 8 chains, each the 2 to 16 joints `[x, y]` (canvas coordinates) it has from its root to its
tip, or `null`. The target's own part swings by them (docs/format.md §5.10.2), as the live preview shows (§7); with
`null` by the ones the player works out, again.

One layer takes them, of those of the target that swing by chains (pieces split out of a garment, what is worn or held:
docs/format.md §5.10.2): the one named the target; else the first drawn that has a part alone in it (`separate`); else the first. To give each of
several layers its own, a step names each by its name. The layer's part takes `chains`: the one that has some already,
else the first that is not `"rigid"`, else the first. Its other fields stay: how fast and how far it swings is still
set by `motion` (§4.4), which leaves `chains` be, but with `null` takes the part away, and them with it.

A layer with no part alone in it is not skipped: a part is added, unless the profile already holds 64
(`too-many-parts`), and a package without `partProfile` gets one with `source: "none"`:

| Field | Value |
|---|---|
| `name` | the layer's name, what is after its `:` (all of it where nothing is) |
| `layer`, `separate`, `box` | the layer, `true`, its rectangle |
| `anchor` | the first chain's root |
| `bone` | `head` for a layer the player puts on the head (docs/format.md §5.3.1), else `chest` |
| `motion`, `material` | `flutter`, `ribbon`; an earring's `dangle`, `metal` |
| `stiffness`, `weight` | 0.3 |

From version 9 the piece table's entry for the layer's piece takes the added part's motion (the six fields of §4.4), if
it had none.

`null` takes `chains` off the parts of every such layer of the target, and leaves the parts; where there are none it does nothing, and is `done`.

### 4.14 `strands`

```json
{ "op": "strands", "target": "front-hair-2", "strands": [{ "x": 512, "rootY": 300, "tipY": 610 }] }
```

| Field | Rule |
|---|---|
| `target` | text(512): the layer, by `name` (the first so named). Its role is `front-hair` or `back-hair`; any other is skipped (`not-editable`). |
| `strands` | 0 to 32 strands, `x`, `rootY` and `tipY` coordinates, `x` strictly increasing, each `tipY` greater than its `rootY` |

The layer's `strands` (docs/format.md §5.3.4) are these, in place of the ones it had: where its locks hang and how
long they are, by which it swings. With none it does not swing. The bangs of one head are often drawn in several layers;
each has its own strands and takes a step of its own. No pixel changes.

No other step reads or writes a layer's strands, or changes the name of a layer of hair, so it makes no difference where among them this one
goes; of two for one layer the later holds. An editor shows a change before it is saved by giving the live stage the playback with the new strands in
it (`replaceLivePackage`).

### 4.15 `arm`

```json
{ "op": "arm", "target": "chest", "side": "R", "pose": "raised", "joint": "elbow", "x": 868.5, "y": 1431 }
```

A joint of a gesture's arm model (docs/format.md §5.3.6) put where the drawing has it, when the import found it beside.

| Field | Rule |
|---|---|
| `target` | text(64): the gesture, as `hold`'s (§4.12) |
| `side` | `"L"` or `"R"`: the arm, by the layer's `side` |
| `pose` | `"raised"`, the arm as the gesture draws it, or `"rest"`, as the portrait has it hanging |
| `joint` | `"shoulder"`, `"elbow"` or `"wrist"` |
| `x`, `y` | coordinates, on the canvas |

With `raised`, every layer that is this gesture of this arm changes. With `rest`, every gesture of this arm does: the arm
that hangs is one, whichever gesture it is raised to. The arm turns about the shoulder of `rest`; the one of `raised` says
where the gesture's picture has it.

Moving a point alone would pull the arm out of shape, so the step works out again what the bones say:

- **How long they are.** `upper` is the longer of the upper arm's two lengths in the picture, hanging and raised (or
  what it was, where it is known to be longer than both). In each pose the elbow is as deep as that length needs, on the
  side of the shoulder it was on, and the wrist is moved in depth with it. `fore` is the raised forearm's length,
  the wrist as much nearer or further than the elbow as it was. A bust's forearm hangs out of the picture: `rest`'s wrist
  gives only which way it goes, and is put `fore` from the elbow that way. Of a standing figure (`restFore`) it stays where it is put,
  and `restFore` is the length.
- **What was measured from them.** What the drawing has beside a bone stays where it is drawn, as the bone goes from under
  it: where the sleeve ends (`cuff`; hanging `restCuff` and `cuffFrom`), the middle of the bare forearm (`bareShift`, where
  there is `bare`), how far off the bone its sleeve is (`foreShift`, where it has one: at each place as far as its middle was drawn there, none at the elbow still), and how far the hanging arm reaches either side (`restReach`).

The rest stays as it is: `radius` and the other widths, which are the sleeve's own; the places told as shares of the arm
(`shortSleeve`, `restEnd`, `restBand`), which go with the bones; the hand, whose points are where they are drawn; the outlines
(`armOutline`, `handOutline`, `ground`), which are cuts of the picture. The player lays the picture on the arm anew from
the joints, so the pose as drawn looks as it did, and the way there and back turns about the new ones. No pixel
changes. `held` (§4.12), in arm lengths from the place drawn, is kept.

Steps apply in order: of an elbow and a wrist both to be moved, in either order, each finds the other where it is then. An editor
shows a change before it is saved by giving the live stage the playback with the new model in it (`replaceLivePackage`).

Skipped: `target-missing` (no layer is this gesture of this arm), `no-model` (one is, drawn flat), `out-of-range` (the
joint, or something measured from the bones, would lie past ±16384 from its layer, or a bone would be longer than 16384 or
shorter than a pixel).

### 4.16 `anchor`

```json
{ "op": "anchor", "target": "neckPivot", "x": 612, "y": 803.5 }
```

A point she moves about (`anchors`, docs/format.md §5.4), put where the drawing has it.

| `target` | What it sets | `x` |
|---|---|---|
| `neckPivot`, `bodyPivot` | the point's `x`, `y` | needed |
| `neckTop`, `neckBottom` | the height | none |
| `irisL`, `irisR` | that eye's `icx`, `icy` | needed |
| `lidL`, `lidR` | that eye's `closeY` | none |
| `mouth` | `cx`, `cy`; `x0`, `x1`, `y0` and `y1` move with them | needed |

`x` and `y` are coordinates on the canvas; an `x` missing, or given where there is none, is an error for the record. The
sides are the picture's. Nothing else changes: no pixel, no layer's place, the other points, or the eye's own box, which
the step does not hold the iris or the lid's line inside of. An editor does that.

Skipped: `target-missing` (the package has no such point: an eye it lists none of), `out-of-range` (the mouth's bounds
would pass ±16384).

### 4.17 `turn`

```json
{ "op": "turn", "target": "front-hair:2", "way": "plus", "x": 6, "y": -2, "wide": 0.94, "high": 1 }
```

How a part of her head lies at a full turn or nod, put right by eye: moved, and made wider or narrower, as one.

| Field | Rule |
|---|---|
| `target` | text(64): a key of `turnKeyforms` as the package spells it (`face`, `eye:L`, `front-hair:2`, a piece's own; docs/format.md §5.8) |
| `way` | `"plus"`, `"minus"`, `"up"` or `"down"`: which of the key's lattices |
| `x`, `y` | canvas pixels, within ±16384: how far to move the part there |
| `wide`, `high` | 0.25…4: how many times as wide and high, about the middle of the lattice's box |

The lattice's box is moved and stretched, and each point's offset worked out again so that it leads back to the same place
at rest: `box` and `back` change, `grid` and `multiply` do not. In between, and at a turn and nod at once, the part goes
as the player mixes the keys. Every layer that turns by the key changes; what has no key of its own and takes the
face's does with `face`. To change a mouth, nose or brow that has none alone is not this step's.

Done, a step may still show little: a player stretches a mouth by a quarter at the most, goes by a nod only of a key that
has both `up` and `down`, and passes over a key of `earwear` or `headwear` whose boxes of `plus` and `minus` hold less
than half of the piece at rest (docs/format.md §5.8), which a small piece's box moved far leaves. An editor shows it.

The numbers are from where the lattice is when the step comes, so two steps of one part and way add up: an editor that
shows the sum keeps one step and rewrites it.

Skipped: `target-missing` (no such key, or not that way), `out-of-range` (the box or an offset would pass ±16384).

## 5. What the result is

- The manifest is written as compact JSON, every object's keys sorted in the byte order of their UTF-8 (by the crate itself, whatever
  order the host's serde_json keeps); every value a step did not change is kept,
  including the manifest's fields outside the playback, and numbers keep whether they were written as integers. The
  host names the package (docs/format.md §1.3).
- The atlas is written only when a step changed a pixel (`recolor`, `add`, `assign`, `region`, `replace`, and `remove` clearing a region, §4.1); otherwise the old atlas's bytes
  stand. It is written by the
  crate itself, not through a PNG library's encoder (whose zlib backend a host's other crates can switch): 8-bit RGBA,
  each row with the filter whose bytes, read as signed, sum smallest (the lowest filter type on a tie), the rows
  compressed by `miniz_oxide` (pinned to one release) at level 6 into a single IDAT, no other chunks. Cuts are never
  moved. An atlas grown by `add`, `assign` or `region` (§4.5) keeps every cut's pixels where they were and writes the shares
  that name them, in the playback and the rig manifest's parts, for its new size.
- A host must not switch on serde_json's `arbitrary_precision` for this crate's build: it would keep numbers' source
  spelling and change the manifest's bytes.
- When the record has a step, the playback carries the record as the program reads it (`editRecord`, written out
  again: an absent `above`/`below` is left out, a number is written as the crate writes it; skipped steps included:
  they wait for the user to clear them, §3) and the base's id (`editBase`, docs/format.md §1.3). The host gives the
  id and answers for it being the base's: the program checks only its form. With no
  step, neither is written and the result is the base as it was. A package whose playback already has `editRecord` or
  `editBase` is refused (`EditError::Edited`): its record goes on its base. A base that is not 64 lowercase hex digits
  is an error for the record. The same record on the same base makes the same bytes.
- The result is not validated here; the host checks it as it checks any package it stores.

## 6. Not yet

A layer that lists a piece among its `pieces` with no region of it in `pieceRegions` is not changed by a step on that
piece: where the piece is in it is not known. The live preview (§7) recolours a piece's accents with it, and does
not hide its regions in other layers: the saved package (§4.1, §4.2) is what counts. Removing a layer takes
with it the regions of other pieces it holds (an arm's layer, the cardigan's sleeve in it). `extract` (§4.8) takes the
piece's own layers only, not its regions in others. A piece only other layers hold part of is a target of `remove`,
`recolor` and `region` alone: `order` and `motion` find no layer of it (`target-missing`). `recolor` changes the target's own layers
and its regions, so a garment's pixels the package keeps in a layer of the body's keep their colour: the front of its
collar in a `collar-front` layer, its sleeves in the arm's (`handwear`, a gesture's) where that layer has no `pieceRegions` (`region`, §4.11, gives it one). A
piece mounted on an arm goes with it as it is raised (§5.3.7 of docs/format.md): flat on a modelled arm, and gone with
the drawn arm where the raised one is a picture of its own. The piece table's `over` and `hiddenComplete` are not
written for a piece a step makes.

## 7. Previewing before saving

An editor shows a record's look before saving it on the live stage, without making a package
(`Anime25DStage.previewEdits`, in the `./workbench` entry): `hidden` layers are not drawn nor picked, `recolor` changes
their colours in the shader by the same arithmetic as §4.2, its `tint` with them (one whose `color` is not as the step
writes it throws, changing nothing), `selected` marks them. `pickPackageLayer` answers which
package layer is drawn under a point, past hidden ones, optionally among only those an editor accepts (an earring is
picked through the hair over it). Layers are named as in the package, whichever halves or cut-out pieces the player
draws them as. A modelled arm is picked where it is drawn, wherever its hand is held: raised or aimed it is its gesture's
layer, hanging the portrait's arm (`handwear`); what it wears, and what the portrait draws in front of its upper arm, is
picked over it where that is drawn over it. (A cape a raised arm lifts is still picked where its layer lies.)

`added` draws pieces as `add` steps (§4.5) would add them, before their images are stored anywhere. Each is the step's
fields with the picture itself in place of its hash:

```ts
export interface Anime25DEditAddition {
  name: string // the new piece's id, `target` in the step
  image: { width: number; height: number; pixels: Uint8ClampedArray } // straight 8-bit RGBA, 1:1 on the canvas
  x: number
  y: number
  mount: string
  above?: string
  below?: string
  opacity?: number // 0 to 1, the preview's own: a piece being dragged drawn faint
}
```

The layer is made as the step makes it (role, side, depth and group from the id and the mount, `mount` on the layer,
`piece` on a package written in version 9, its `z` as §4.5 places it) and rides what it is mounted on (docs/format.md §5.3.7); one mounted on an addition before
it rides that. It is drawn straight over the last layer `above` names, or under the first `below` names. It is named,
hidden, recoloured, selected and picked by its `name`, as a package layer is. As the step skips one (§3), an addition
is drawn as nothing when a layer is already the piece it names (an earlier addition among them) or the piece table
lists it, no layer is what `above` or `below` names (`reference-missing`) or what it is mounted on (`mount-missing`),
its place is out of bounds, or the package with the additions before it already has 128 layers or its table 128
pieces; the layers looked at are the package's, those the player does not draw among them, found as §2 finds a
target (by their `piece` from version 9). One whose reference or mount is only a layer the player does not draw is drawn as
nothing too, though saving adds it. The same list again (the same objects in the same order) keeps the layers; any
other list makes them all anew, and draws the figure again at once. A pose shown (`renderPose`) is taken away when
they change, and a pose taken before does not fit the figure after. `previewEdits` throws, changing nothing, when an
addition is not one as the step's check would refuse it: a name not a piece id (§2) of `headwear`, `earwear`,
`neckwear` or `objects`, not exactly one of `above` and `below` (a text, not blank), a mount the step does not take for its class (§4.5),
a position not a number within ±16384, an image not 1 to 8192 pixels a side with four bytes to a pixel, or an opacity
not in [0, 1]. An addition named in `selected` is drawn marked; its opacity is its own layer's, nothing when it is not
drawn.

A garment's sleeve is part of the arms' pictures. A `recolor` entry with the step's target as its `piece` turns that
piece's regions in the arms' layers with it (`pieceRegions`, from version 9), and its `marks` turn what `region` steps
not saved yet would mark for it, each with the mask itself in place of its hash:

```ts
export interface Anime25DEditMark {
  layer: string // the arm's layer, as the step's
  mask: { width: number; height: number; pixels: Uint8ClampedArray } // in where its alpha is at least 128
  x: number
  y: number
}
```

As the step does, a mark takes the place of the region its layer has of the piece (the last, of two for one layer), and
leaves the pixels another piece's region marks. The same `pixels` array again is taken as the same mask. A mark on a
layer that is not an arm's turns nothing; one the step would refuse (an empty mask, a `pixels` of another length, a
position not within ±16384) makes `previewEdits` throw. These pixels are changed by §4.2's own arithmetic, to the byte.
An arm drawn from the atlas has them at once. A modelled one is made again in the background, as saving would make it:
it is drawn in the colours it had, moving on, until the new one is ready, about a second after the last change. While a
slider is dragged, so, the garment turns at once and a modelled arm's sleeve when it is let go.

`canvasPointAtClient(clientX, clientY)` gives the point of the package canvas (docs/format.md §2.1) shown at a point on
the page, and `clientPointOfCanvas(x, y)` the other way: where an editor puts a piece it drags (`x`, `y`) or a mask it
paints. The stage draws the whole canvas over its element, so they hold at any pose: the figure moves on the canvas, the
canvas stays where it is. Both are null until the stage is first sized (`resize`); a CSS border, padding, `object-fit`,
rotation or skew on the canvas element is not followed.

A piece mounted on an arm (`handwear`, with its side) is given where the arm hangs, and goes with a modelled arm raised
(docs/format.md §5.3.7), an `added` one too. For an editor that has it put on the raised arm, each null where that side
has no modelled arm drawn now (a flat one, one still being made, one a standing figure has handed back to its drawn arm):

- `hangingPointOfWorn(side, x, y, bone?)`: where the middle of the piece's image is to be as the arm hangs, for it to be
  drawn at (`x`, `y`) of the canvas now. The step's `x` and `y` are that less half the image's size.
- `drawnPointOfWorn(side, x, y, bone?)`: where a point given as the arm hangs is drawn now; for a corner of a piece,
  with the bone its middle gave.

Both give `{ x, y, bone, turn, stretch }`: the point, the bone it goes with (a number), how far that is turned from
hanging to now (radians, x toward y) and how long it is now along itself, of its length hanging. An image turned by
−`turn` before it is added stands on the raised arm as it was made, but for `stretch`, which is along the bone only.
The player takes the bone nearest the image's middle as the arm hangs, and nothing in the record can name another, so
`hangingPointOfWorn` gives a place whose bone brings it there. Beside a bend two may: `bone`, the one of the drag so
far, is kept while it is one of them. Past the outside of a bend none may, and about the place that comes nearest is given:
`drawnPointOfWorn` of it says where. They are of the live arm as it was last drawn, moving, and not of a pose shown
(`renderPose`). Most modelled arms are drawn while they hang as well (a bust's, and a standing figure's whose gestures
all have its hanging hand), and these answer then too: `raisedArmVariants` says what is raised.

`armBonesOnCanvas(side, aim?)` gives where the bones of that side's modelled arm are drawn on the canvas, for an editor to
draw them over the figure: `{ gesture, shoulder, elbow, wrist, hand }`, points `[x, y]`, `hand` the 21 of
`armVariant.model.hand` in their order (its first, the hand's root, is found on the gesture's drawing apart from
`raised.wrist`, and may lie a little off it). `gesture` is the one whose drawn hand the arm wears, which hanging, or just turned to another, is not
always the one asked for. They are of the live arm as last drawn, with the body's lean and sway, not of a pose shown
(`renderPose`), and null where the two above are. With `aim` (as `aimArm` takes it) they are where the arm would have them
with its hand there, once it has got there, the body and the head as they are now; that needs no arm up, and changes and draws nothing,
so it may be asked many times a frame. It is null only with no modelled arm on that side, before the first frame, and
for an aim that is not numbers.

`partChains(layer)` gives the chains of joints the part drawn alone in a layer of the package swings by, for an editor to
draw them over the figure: `{ source, rest, now }`, `rest` and `now` each a list of chains, a chain its joints `[x, y]`
from its root to its tip. `rest` has them as the part is drawn in the package; `now` where they are on the canvas as last
drawn, as `armBonesOnCanvas` gives an arm's, and as at rest before the first frame. `source` is `automatic`: the player
works the chains out from what the part is (docs/format.md §5.10.1); `package`: they are the ones the package gives
(docs/format.md §5.10.2), or the preview. What swings as one rigid pendulum (an earring, a
charm, what hangs from a head ornament) has one chain of two joints, where it hangs from and its foot. A pair drawn in
one layer has each half's. It is null for a layer without a part of its own that moves; so too for one whose moving part
is drawn together with other things (`separate: false`), a charm the player cuts out of it included, and for what moves
with no joints: the hair, and a figure's skirt not split into pieces, which trails as the body moves. (Earrings swing
whatever `separate` says.) It is null as well while a package being swapped in has its arms made. A layer the preview
hides has its joints going on with her.

`chains` in the preview is a record of layer names, each with the chains the layer's part is to swing by (a list of
chains, a chain its joints `[x, y]` in the package's canvas pixels, under docs/format.md §5.10's limits), or null for
the player's own again. A layer not named swings as its package has it. An `added` piece is named by its `name`. A layer that
swings by chains (docs/format.md §5.10.2) and has no part drawn alone in it is given one: `name` the layer's after
the `:`, `box` the layer's, `anchor` the first chain's root, `bone` `head` or `chest` by its group, `flutter`, `ribbon`,
`stiffness` and `weight` 0.3 (an earring: `dangle`, `metal`). One that takes no chains, or is not in the package, is left as it is. The same chains
passed again leave the swing going. A worn layer is meshed anew to bend by them, but not while a modelled arm reads
its vertices: it then bends as finely as its mesh was, until saved. Chains out of the limits make
`previewEdits` throw, changing nothing.

A preview is close to, not the same as, what saving makes:

- the shader changes colours after the atlas is sampled and filtered, the program before, so edges and colours a few
  levels apart can differ;
- where the player fills one layer from another's pixels as it binds the package (a sleeve fitted under a cardigan's
  edge, the skin between collar and neck, a shoulder patch), those fills keep the old colours, and keep showing what a
  hidden layer gave them, until the package is saved and bound again;
- a modelled arm's sleeve and hand are baked from the atlas: they take a colour about a second after it was last
  changed (below), and keep what a `hidden` layer gave them until the package is saved and bound again;
- `order` and `motion` are not previewed: their result shows once saved;
- an added piece is drawn from its own picture, not from a grown atlas; it picks its host by the atlas's pixels as
  drawn (an earlier addition's own picture for one riding it), not with what the player paints into some layers as it binds the package (the skin under the hair, the neck
  cut back), and a piece on the chest has no chest weight; `assign` and `joint` are not previewed;
- `hold` is not previewed as a step: an editor moves the live arm itself (`aimArm`), which shows the same place;
- `replace` is not previewed: a garment is meshed along what is drawn in it, so what a new picture fills in where nothing
  was drawn lies off the live figure's mesh and would be cut away. An editor applies the record and binds the result to
  show it;
- a layer named in two `recolor` entries takes the last (an editor gives each target one change); hiding is meant for
  what is worn or held (§2), and the face's or eyes' own masks do not follow it.

A glint on a hidden layer is hidden with it. A preview set while a pose is shown (`renderPose`) shows once the pose
is shown again or the live figure is.

The saved package is what the figure is; an editor saves (and binds the result) to show it exactly.

