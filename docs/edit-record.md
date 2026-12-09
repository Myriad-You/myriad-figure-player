# Edit records

An **edit record** is the list of changes someone made to one outfit's figure after it was imported: a piece taken
off, a colour changed, a piece drawn over another, how a piece moves. A host saves an edited figure by applying the
record to the package it was made on; the result is a new package (docs/format.md), stored beside the old one.

The record, not the package, is what is kept: when the same portrait's figure is built again (fitted again, an
expression or gesture redrawn, imported again), the host applies the record to the new package before using it. A
package that should carry a record and has not had it applied is not used.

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

A layer is the target when:

- its `piece` is the target; or
- its `name` is the target, or begins with the target and a `.` (a piece's sub-layers, `topwear:cardigan.front@l`); or
- it has no `piece` and its `role` is the target.

`remove`, `recolor`, `order` and `motion` change only what is worn or held. Every layer of the target must have one of
the roles `headwear`, `earwear`, `neckwear`, `topwear`, `bottomwear`, `legwear`, `footwear`, `objects`; otherwise the
step is skipped (`not-editable`). `handwear` is the arm and hand.

## 3. Outcomes

Each step ends `done` or `skipped` with a reason:

| Reason | When |
|---|---|
| `target-missing` | No layer is the target: it was taken off by an earlier step, or the outfit was split again without it. |
| `not-editable` | A layer of the target is not worn or held. |
| `shared-cut` | Another layer is cut from the same atlas pixels (`recolor`). |
| `reference-missing` | `above`/`below` names no layer, or overlaps the target (`order`). |
| `would-empty` | Removing it would leave no layers. |

A skipped step stays in the record; the host shows the reason beside it and lets the user clear it. A record that is
not well formed (bad version, unknown op or field, a value out of bounds) is an error for the whole record.

## 4. Steps

### 4.1 `remove`

Takes the target's layers out of `layers`; its moving parts (`partProfile.parts` whose `layer` is one of them); and,
when the target is a piece id (it contains `:`), its own keys in `turnKeyforms` and `bodyTurnKeyforms` and its entry
in a piece table (`pieces.pieces`, `id`). A coarse class's turn keys are shared with what else wears that class and
stay. The atlas is not changed: the removed layers' pixels stay in it, unused.

### 4.2 `recolor`

| Field | Rule |
|---|---|
| `hue` | integer, −180…180: degrees to turn the hue |
| `saturation` | integer, −100…100: percent of the way toward full saturation (+) or grey (−) |
| `lightness` | integer, −100…100: percent of the way toward white (+) or black (−) |

For each pixel inside the target's atlas cuts (each cut's corners rounded as docs/format.md §7 says, once per pixel
where cuts overlap) with alpha above 0: convert straight RGB to HSL; turn the hue; move saturation and lightness as
above; convert back and round each channel to the nearest of 0…255. Alpha is kept. A pixel with no saturation (a grey,
an outline) keeps none: only its lightness moves. If any other layer's cut overlaps the target's, nothing is changed
(`shared-cut`).

The arithmetic is plain IEEE double precision, with no fused operations and no trigonometry
(`edit/src/recolor.rs`), so every platform rounds the same. Recolouring twice is two lossy steps; an editor merges a
target's colour changes into one step.

### 4.3 `order`

Exactly one of `above` and `below`, a target named as §2 (any role). The target's layers, in their own order, move to
directly after the last layer of `above`, or directly before the first layer of `below`. When the moved layers have a
`z`, each takes a `z` evenly between its new neighbours' (a neighbour without one counts its index), because the
player compares stacking by `z` (docs/format.md §5.3).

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
layer, `separate: true`, `box` that layer's rectangle. A package without `partProfile` gets one with `source: "none"`.

## 5. What the result is

- The manifest is written as compact JSON, its keys in the order they came; everything a step did not change is
  kept, including the manifest's fields outside the playback. The host names the package (docs/format.md §1.3).
- The atlas is written only when a step changed a pixel, as 8-bit RGBA PNG with the crate's pinned encoder and fixed
  settings; otherwise the old atlas's bytes stand. Cuts are never moved, so texture coordinates elsewhere in the
  manifest stay true.
- The result is not validated here; the host checks it as it checks any package it stores.

## 6. Not yet

Adding a piece (a new layer and atlas space), assigning pixels between pieces, joints, and keeping a piece's accent
colours out of a recolour wait for the import pipeline's piece table (version 9 of the playback). Gesture-arm layers
that list a piece among their `pieces` are not changed by a step on that piece until those layers carry per-piece
regions.
