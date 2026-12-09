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
    { "op": "order", "target": "headwear:clip-star", "above": "front-hair" },
    { "op": "motion", "target": "neckwear:choker", "motion": null }
  ]
}
```

| Field | Rule |
|---|---|
| `recordVersion` | exactly `1` |
| `basis.sourceMasterAssetId` | text(512). The manifest's `sourceMasterAssetId`: the portrait the figure was made from. |
| `steps` | array, applied in order |

Every text field of a record (`sourceMasterAssetId`, `target`, `above`, `below`, `bone`, `material`) is text(n) as
docs/format.md §2.4 counts it: UTF-16 code units, not blank once trimmed. A `motion` step must write its `motion` out;
a missing one is not taken for `null`.

**Basis.** A record applies only to a package whose manifest has the same `sourceMasterAssetId`. A package of another
portrait (the portrait redrawn or uploaded again) voids the record: the premise it was made on is gone. The program
refuses it (`EditError::Basis`); the host does not replay it.

**Versions.** A new kind of step, a renamed field, or a step whose meaning changes raises `recordVersion`. A program
refuses a version it does not know.

## 2. Targets

Every step names a `target`:

- a **piece id** (`topwear:bow`, `earwear:birdcage@l`; the form is the import pipeline's piece contract);
- a **coarse class** (`earwear`, `topwear`): the layers of that role that name no piece, which on a package from
  before pieces is every layer of that role;
- on a package without pieces, a **layer name** (`recovered-earwear-2`).

Layers name their piece in a `piece` field, and the playback lists its pieces in a table (`pieces.pieces`, each with
an `id` and a `kind`), from playback version 9 (the version the import pipeline's piece contract introduces; not yet
in docs/format.md). On an older playback those fields mean nothing (docs/format.md §2.5) and are not read: a layer is
found by its name or role alone.

A layer is the target when:

- its `piece` is the target (version 9 on); or
- its `name` is the target, or begins with the target and a `.` (a piece's sub-layers, `topwear:cardigan.front@l`); or
- it names no piece and its `role` is the target.

`remove`, `recolor`, `order` and `motion` change only what is worn or held. Every layer of the target must have one of
the roles `headwear`, `earwear`, `neckwear`, `topwear`, `bottomwear`, `legwear`, `footwear`, `objects`; otherwise the
step is skipped (`not-editable`). `handwear` is the arm and hand. A layer of a piece whose table entry has `kind: "body"` (skin
left inside a garment's coarse layer) is not editable either.

## 3. Outcomes

Each step ends `done` or `skipped` with a reason:

| Reason | When |
|---|---|
| `target-missing` | No layer is the target: it was taken off by an earlier step, or the outfit was split again without it. |
| `not-editable` | A layer of the target is not worn or held. |
| `shared-cut` | Another layer is cut from the same atlas pixels (`recolor`). |
| `reference-missing` | `above`/`below` names no layer, or overlaps the target (`order`). |
| `would-empty` | Removing it would leave no layers. |
| `out-of-range` | The moved layers' new `z` would fall outside ±16384 (`order`). |
| `too-many-parts` | A new moving part would make more than 64 (`motion`; docs/format.md §5.10). |

A skipped step stays in the record; the host shows the reason beside it and lets the user clear it. A record that is
not well formed (bad version, unknown op or field, a value out of bounds) is an error for the whole record.

## 4. Steps

### 4.1 `remove`

Takes the target's layers out of `layers`; its moving parts (`partProfile.parts` whose `layer` is one of them); and,
when a removed layer names the target as its piece, the target's own keys in `turnKeyforms` and `bodyTurnKeyforms`
and its entry in the piece table. A coarse class's turn keys are shared with what else wears that class, and a family
merely spelt like a layer's name is another thing: both stay. The atlas is not changed: the removed layers' pixels stay in it, unused.

### 4.2 `recolor`

| Field | Rule |
|---|---|
| `hue` | integer, −180…180: degrees to turn the hue |
| `saturation` | integer, −100…100: percent of the way toward full saturation (+) or grey (−) |
| `lightness` | integer, −100…100: percent of the way toward white (+) or black (−) |

For each pixel inside the target's atlas cuts (each cut in whole pixels as the player crops it, `layerCropRect`: the
corner and the size each rounded to the nearest pixel, at least one; once per pixel where cuts overlap) with alpha above 0: convert straight RGB to HSL; turn the hue; move saturation and lightness as
above; convert back and round each channel to the nearest of 0…255. Alpha is kept. A pixel with no saturation (a grey,
an outline) keeps none: only its lightness moves. If any other layer's cut overlaps the target's, nothing is changed
(`shared-cut`).

The arithmetic is plain IEEE double precision, with no fused operations and no trigonometry
(`edit/src/recolor.rs`), so every platform rounds the same. Recolouring twice is two lossy steps; an editor merges a
target's colour changes into one step.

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

## 5. What the result is

- The manifest is written as compact JSON, every object's keys sorted in the byte order of their UTF-8 (by the crate itself, whatever
  order the host's serde_json keeps); every value a step did not change is kept,
  including the manifest's fields outside the playback, and numbers keep whether they were written as integers. The
  host names the package (docs/format.md §1.3).
- The atlas is written only when a step changed a pixel; otherwise the old atlas's bytes stand. It is written by the
  crate itself, not through a PNG library's encoder (whose zlib backend a host's other crates can switch): 8-bit RGBA,
  each row with the filter whose bytes, read as signed, sum smallest (the lowest filter type on a tie), the rows
  compressed by `miniz_oxide` (pinned to one release) at level 6 into a single IDAT, no other chunks. Cuts are never
  moved, so texture coordinates elsewhere in the manifest stay true.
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

Adding a piece (a new layer and atlas space), assigning pixels between pieces, joints, and keeping a piece's accent
colours out of a recolour wait for the import pipeline's piece table (version 9 of the playback). Gesture-arm layers
that list a piece among their `pieces` are not changed by a step on that piece until those layers carry per-piece
regions.

## 7. Previewing before saving

An editor shows a record's look before saving it on the live stage, without making a package
(`Anime25DStage.previewEdits`, in the `./workbench` entry): `hidden` layers are not drawn nor picked, `recolor` shifts
their colours in the shader by the same arithmetic as §4.2, `selected` marks them. `pickPackageLayer` answers which
package layer is drawn under a point, past hidden ones, optionally among only those an editor accepts (an earring is
picked through the hair over it). Layers are named as in the package, whichever halves or cut-out pieces the player
draws them as.

A preview is close to, not the same as, what saving makes:

- the shader shifts colours after the atlas is sampled and filtered, the program before, so edges and colours a few
  levels apart can differ;
- where the player fills one layer from another's pixels as it binds the package (a sleeve fitted under a cardigan's
  edge, the skin between collar and neck, a shoulder patch), those fills keep the old colours, and keep showing what a
  hidden layer gave them, until the package is saved and bound again;
- a modelled arm's sleeve, hand and what it holds are baked from the atlas when the package is bound: a raised arm
  shows them unchanged;
- `order` and `motion` are not previewed: their result shows once saved;
- a layer named in two `recolor` entries takes the last (an editor gives each target one change); hiding is meant for
  what is worn or held (§2), and the face's or eyes' own masks do not follow it.

A glint on a hidden layer is hidden with it. A preview set while a pose is shown (`renderPose`) shows once the pose
is shown again or the live figure is.

The saved package is what the figure is; an editor saves (and binds the result) to show it exactly.

