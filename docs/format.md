# Myriad figure package format

This document specifies the Myriad figure package: the data a host hands to the figure player so that it can draw and
animate a layered 2.5D figure. It is written for a third party implementing a reader or a writer.

The reference implementation is Charamove Player: this repository, the package `@myriad-you/figure-player`. Where this
document names a source file (for example `src/package/types.ts`), that file is normative for anything this document
leaves out. Where the two disagree, report it: the disagreement is a defect in one of them.

> **Pre-release.** The player is before 1.0. The rules in §3 say how the format changes from here on.

## Contents

1. [Scope and terms](#1-scope-and-terms)
2. [Conventions](#2-conventions)
3. [Versioning and compatibility](#3-versioning-and-compatibility)
4. [Identity fields](#4-identity-fields)
5. [Playback content](#5-playback-content)
6. [Pose corrections](#6-pose-corrections)
7. [Atlas image](#7-atlas-image)
8. [Rig manifest and rig contract](#8-rig-manifest-and-rig-contract)
9. [Pose JSON](#9-pose-json)
10. [Changes from version 7 to version 8](#10-changes-from-version-7-to-version-8)
11. [Changes from version 8 to version 9](#11-changes-from-version-8-to-version-9)
12. [Changes from version 9 to version 10](#12-changes-from-version-9-to-version-10)

---

## 1. Scope and terms

A **package** consists of:

| Part | Form | Required | Notes |
|---|---|---|---|
| Playback document | JSON object | yes | Everything the player draws from: canvas, layers, anchors, profiles. §4–§6. Called "the playback" below. |
| Atlas image | PNG | yes | The single image the layers are cut from. §7. |
| Rig manifest | JSON object | no | A host may carry the playback inside it. On the server the playback is stored in the manifest's `anime25dPlayback` field. §8. |

Two further documents belong to the format:

- **Pose corrections** are not a separate document. They are a list inside the playback, at
  `shellProfile.poseCorrections` (§6).
- **Pose JSON** is a separate document that hosts exchange: one drawn frame of a figure, bound to the package it was
  taken of (§9).

What the reference player checks:

- `isAnime25DPlayback(value)` (`src/package/types.ts`) validates a whole playback document of any version the player
  reads. It returns a boolean and never throws. It checks every rule marked as a bound or invariant in §4–§6.
- The stage (`Anime25DStage`, and `FigurePlayer`, which wraps it) does **not** validate. It converts the playback to
  the form it holds internally by version (`readAnime25DPlayback`, `src/package/packageFormat.ts`). The conversion
  throws a `FigureError` for a version it does not read (`anime25dPlaybackVersion`, §3.2) and for a version 7 package
  not shaped as the conversion needs (`anime25dPlaybackInvalid`, §3.4), never a bare `TypeError`. A host must call
  `isAnime25DPlayback` before it hands a package to the stage. A package that fails it may crash the stage or draw
  wrongly.
- The player does not validate the rig manifest or the atlas image. Pose JSON is checked when it is drawn (§9).
- The server that stores packages validates only a subset (§1.2).

### 1.1 How the parts travel, and what they are written in

- Every JSON document of the format is UTF-8 text without a byte-order mark, as JSON (RFC 8259) requires for
  exchange. Object keys must be unique within an object; a document with a duplicate key is not a package of this
  format, and a reader may refuse it or keep either value (`JSON.parse` keeps the last). Writers never write one.
- On the server, a package is a directory named by its id (§1.3) holding two files: `atlas.png` (§7) and
  `manifest.json`, the rig manifest (§8) with the playback in its `anime25dPlayback` field and the atlas URL in
  `textures[0].url`. A host fetches the manifest, takes `anime25dPlayback` from it, and loads the atlas from that URL.
  The player needs the playback and the atlas URL; the manifest is optional to it (§8).
- Size limits: the playback's own bounds are in §5 (canvas at most 8192 a side, at most 128 layers, the mesh and
  outline limits of §5.12). The atlas is 256 to 8192 pixels on each side as the server stores it (§7). The format
  sets no limit on a document's size in bytes; hosts may set their own.

### 1.2 What the server validates

The server (`myriad-core`'s `anime25d_contract.rs`, called when a package is imported or rewritten) checks less than
a reader:

- identity and versions: `kind`, `version`, `engine` (version 7), `credits` (version 8), all as §4;
- `pixelCanvas` width and height positive and finite; `layers` a non-empty array; `anchors` an object;
- `mouthProfile`, `chestProfile` and `shellProfile` with every bound of §5.5–§5.7, and pose corrections as §6.

It does not check the layers, anchors, arm models, turn keyforms, `enhancement`, `partProfile`, `figureStance`, nor
version 7's `engineUrl`, `license` and `copyright` beyond their presence. A package the server accepts may still fail
`isAnime25DPlayback`; a reader must validate what it reads. The rules both check are pinned by one set of accept and
reject cases, `contracts/figure_package_conformance.json` (a copy of the server core's
`crates/conformance/v1/figure/package.json`), which both test suites run.

### 1.3 The package id

A stored package is named by its id: SHA-256, as 64 lowercase hex digits, over these bytes in order
(`rig_package_id` in the server core's `myriad-persona-sync`):

1. the ASCII bytes `myriad-rig-package-v1` and one zero byte;
2. the atlas file's length in bytes, as an unsigned 64-bit big-endian integer, then the atlas file's bytes;
3. the canonical manifest's length in bytes, the same way, then the canonical manifest.

The canonical manifest is the manifest as the server reads it (only the fields of §8; any other top-level field of
the manifest is not kept), with every `textures[i].url` replaced by `asset://atlas/` followed by that texture's `id`,
written as canonical JSON (`myriad-canonical`):

- no whitespace anywhere;
- object keys in the byte order of their UTF-8, at every depth (the playback inside included);
- strings escaped as serde_json escapes them: `"` and `\` and the control characters U+0000–U+001F escaped
  (`\b \f \n \r \t` by those names, the rest as `\u00XX` with lowercase hex), every other character (`/` and U+007F
  included) as its UTF-8;
- `null`, `true`, `false` as such;
- a number whose literal was an integer (no fraction, no exponent; within 64-bit integers) as its decimal digits, with
  `-` if negative; any other number as the shortest digits that read back to the same 64-bit float (serde_json's
  writer, `ryu`): when 1e-5 ≤ |x| < 1e16, or x is zero, as a plain decimal with at least one digit after the point
  (`0.0`, `-0.0`, `1.0`, `8.0` for a literal `80e-1`, `0.00001`, `1000000000000000.0`); otherwise as digits, `e`, a
  sign and the exponent, with a point only when there is more than one digit (`1e+16`, `1.2345678901234568e+20`,
  `1e-6`).

So the id depends on the values and on whether each number was written as an integer or not, never on the order of
keys or on whitespace. A reader that does not keep that distinction (JavaScript's `JSON.parse` does not) cannot
reproduce the id from what it parsed; it should keep the stored bytes when the id matters.

## 2. Conventions

### 2.1 Coordinates

Unless a field says otherwise, positions and lengths are in the pixel space of `pixelCanvas`:

- the origin is the top-left corner of the canvas;
- x grows to the right;
- y grows downward (a face's `y0` is above its `y1`; `neckTop` is above `neckBottom`);
- one unit is one canvas pixel. Values need not be integers.

Where a third axis is used (the arm model, §5.3.6), z points toward the viewer.

Some fields use **normalised** units relative to an ellipsoid or a box. Each such field says so.

### 2.2 Sides

`L` and `R` name sides **of the picture as seen**. `L` is the one on the viewer's left. This applies to layer `side`,
to joint names (`shoulderL` is the shoulder on the left of the picture), to `eyeL`/`eyeR`, to the driver fields `lidL`
and `lidR`, and to arm sides. It is not the figure's own left.

### 2.3 Numbers

- Every number is a JSON number. JSON has no NaN or Infinity, so every number in a playback document is finite. (Pose
  JSON writes non-finite numbers and −0 in a form of its own, §9.2.)
- Readers that validate objects already in memory should note that the reference validator's `isBetween` does not test
  for NaN separately. NaN still fails every bound, because every comparison with NaN is false. Infinity fails every
  bound because every bound is finite. Several other checks (`numberInRange` in `types.ts`, `finite` in
  `poseCorrections.ts`) also call `Number.isFinite` explicitly.
- Bounds in this document are inclusive unless stated otherwise.
- "Integer" means that `Number.isInteger` is true. A field that does not say "integer" accepts fractions.
- `W` and `H` stand for `pixelCanvas.width` and `pixelCanvas.height`.

### 2.4 Value kinds

The validator (`src/package/playbackValidation.ts`) uses these kinds throughout:

| Kind | Rule |
|---|---|
| coordinate | number in [−16384, 16384] (twice `MAX_PLAYBACK_EDGE` = 8192) |
| length | number in [0, 16384] |
| bone | number in [0.001, 16384]. A length the runtime divides by. |
| share | number in [0, 1] |
| along | number in [0, 4]. A place along a forearm: 0 the elbow, 1 the wrist, more than 1 past the wrist. |
| level | number in [0, 255] (a colour channel) |
| text(n) | a string, with `length` ≤ n in UTF-16 code units, that is not empty once ECMAScript's `trim()` has removed its leading and trailing WhiteSpace and LineTerminator characters (U+0009, U+000B, U+000C, U+0020, U+00A0, U+FEFF, the Zs characters, U+000A, U+000D, U+2028, U+2029). Used for the fields only a reader checks; a credit's `name` has its own rule (§4.2). |
| point(x, y) | an object whose two named members are coordinates |
| box | an object with `x0`, `y0`, `x1`, `y1` coordinates, `x1 ≥ x0` and `y1 ≥ y0`. The edges are the first and last pixels of what the box bounds, so a line one pixel thick has `y0 = y1`. |
| record | a non-null object that is not an array |

An array of a given length must have exactly that many elements. A sparse array, or one with a missing element, fails.

### 2.5 Unknown fields

A reader ignores every field that the package's version does not define, at any depth. The reference validator
accepts such fields. For example, a version 8 package carrying a stray `engine` field passes.

A writer must not put meaning into undefined fields. A later version may define the same name with another meaning
(§3). Converting between versions (§3.4) carries undefined fields unchanged; where one would collide with a field the
other version defines, it is moved or the conversion fails (§3.4), never dropped.

### 2.6 Absent and `null`

A field marked "optional" may be left out. It may not be `null` unless the field's type includes `null`.

The layer fields `phys`, `fade` and `side` accept either form for "none": the key may be absent or set to `null`. A
writer should write `null`, which is what the type declares.

---

## 3. Versioning and compatibility

### 3.1 The version field selects the rules

The top-level `version` field of the playback is the only thing that says which rules apply. A reader decides the
version from this field alone and never guesses it from which keys are present.

A version (this one and the sub-block versions of §3.3) is a JSON number whose value is a non-negative integer. It is
read by its value, however the literal is written: `8`, `8.0` and `80e-1` are all version 8. A string (`"8"`), a
fraction (`8.5`), `null` or a missing field is no version, and the package is refused. Writers write versions as
integer literals.

Versions defined by this document:

| `version` | `kind` | Status |
|---|---|---|
| 7 | `"anime-2.5d-rig"` | Frozen. **The version writers emit today.** |
| 8 | `"myriad-figure"` | Defined and read now. |
| 9 | `"myriad-figure"` | Defined and read now: version 8 with a figure split into pieces (§5.14). The current form the reference runtime holds every package in. |
| 10 | `"myriad-figure"` | Defined, and read by this repository's three players and its export and edit tools: version 9 with layers that change places and are cut to others (§5.15). Players and tools released before it refuse it, and so does the server until its contract takes it. |

> **Writers emit version 7.**
>
> Versions 8 and 9 are defined, and readers read them now, so that readers ship before writers do. A writer may switch
> to emitting a version only once every reader it reaches reads that version. That includes servers that validate
> uploaded or stored packages, other players, and tools. Until then, write version 7.
>
> A reader written today must read 7, 8, 9 and 10. Write version 10 only for a package that has a `drawing` (§5.15), and only
> where every reader it reaches reads it.
>
> Reading version 9 means drawing its pieces as §5.14.5 says. The reference player's TypeScript, Rust and Swift stages
> do.

### 3.2 Unknown versions

A reader refuses a package whose `version` it does not read. It does not fall back to the nearest version.

- `isAnime25DPlayback` returns `false`.
- `readAnime25DPlayback` and `writeAnime25DPlayback` throw a `FigureError` with code `anime25dPlaybackVersion` and
  params `version` (the value found, as a string) and `read` (the versions read, as `"7, 8, 9, 10"`). The English fallback
  message is `This figure package is of version {version}; this player reads versions {read}.`
- The list of versions read is exported as `ANIME25D_PLAYBACK_VERSIONS_READ` (`[7, 8, 9, 10]`, oldest first; the Rust and Swift players' own lists are the same).

### 3.3 Fixed sub-block versions

Some sub-blocks carry a `version` of their own. Within each package version these values are fixed. They are not
independent version numbers:

| Block | `version` in package 7, 8, 9 and 10 |
|---|---|
| `mouthProfile` | 1 |
| `chestProfile` | 2 |
| `shellProfile` | 1 |
| `partProfile` | 1 |
| `pieces` | 1 (from version 9, §5.14.3) |

A package with any other value fails validation.

### 3.4 Rules for change

1. Any change to a field's meaning, unit, bounds that rejects something accepted before, or a renamed key, needs a new
   package version.
2. A version, once defined, is frozen. Its rules do not change.
3. A reader keeps reading every version it read before.
4. Converting between versions renames only. Every field keeps its place and its value. The reference conversion is
   `readAnime25DPlayback` (any version read → version 9; version 10 is held as it is) and
   `writeAnime25DPlayback(playback, version)` (either → any version read) in `src/package/packageFormat.ts`.

The conversion between 7 and 8 does this:

- The identity fields (§4) are replaced by the other version's identity (mapped as §4.3). The new identity is written
  where `kind` was, in the order `kind`, `version`, then the rest of that version's identity; with no `kind`, it comes
  first. The source version's other identity fields are removed wherever they were.
- The `at` keys of every pose correction are renamed (§6.3). Each key keeps its place within `at`. Everything else in
  `shellProfile` keeps its place.
- Every other field is the same value, in the same place. Nothing is dropped:
  - a version 7 document's own `credits` field (version 7 does not define it) is carried in the current form as
    `credits@7`, and written back as `credits` in version 7; a version 7 document that already has a `credits@7`
    cannot be read (`anime25dPlaybackUnconvertible`);
  - writing version 7 fails (`anime25dPlaybackUnconvertible`, params `version` 7 and `field`) when the package has
    `engine`, `engineUrl`, `license` or `copyright` fields of its own, or credits version 7 cannot hold (§4.3).
- Reading version 7 fails with `anime25dPlaybackInvalid` (param `field`, the path of what is wrong) when the document is
  not an object, its `engine` is not a string, its `engineUrl`, `license` or `copyright` is present but not a string,
  its `shellProfile` is not an object, its `poseCorrections` is present but not an array, or a correction or its `at`
  is not an object. Nothing else is checked; that is `isAnime25DPlayback`'s.

The conversion between 8 and 9 renames only the `version`, and carries what version 9 defines:

- Reading version 7 or 8, the fields version 9 gives a meaning to and the document holds undefined (§2.5) are carried
  under their name with `@8` added, in place: the playback's `pieces` as `pieces@8`, a layer's `piece`, `pieces` and
  `pieceRegions` as `piece@8`, `pieces@8` and `pieceRegions@8`. A document that already holds one of those carried names
  where it would carry one cannot be read (`anime25dPlaybackUnconvertible`, params `version` 9 and `field`, its path:
  `pieces@8`, `layers.0.piece@8`). Reading version 7 does this as well as the conversion to 8.
- Writing version 7 or 8, the carried names are written back as their own. A package that holds pieces as version 9
  means them (the playback's `pieces`, a layer's `piece`, `pieces` or `pieceRegions`, or a `partProfile` whose `source`
  is `human`) cannot be written in either (`anime25dPlaybackUnconvertible`, params the version and `field`: `pieces`,
  `layers.3.piece`, `partProfile.source`). This is checked before anything else of the conversion.
- `version` keeps its place: only its value changes, `8` to `9` or back.

So a version 8 document read and written as 8 again is the same, byte for byte, whatever the order of its keys, as is
one of version 9 with no pieces written as 8 and read again.

So version 7 → 8 → 7 gives the same value: every key with the same value, and a JavaScript reader's `JSON.stringify`
of it the same text when the version 7 document had its identity first (`kind`, `version`, `engine`, then whichever of
`engineUrl`, `license`, `copyright` are present), as the reference writer lays it out. A document with its keys in
another order (the server's store keeps keys sorted, §1.3) comes back with its identity where `kind` was, so the same
value in a different key order. The package id (§1.3) does not depend on key order.

The conversion between 9 and 10 renames only the `version`, and carries what version 10 defines:

- Writing a version 9 package as version 10, a `drawing` field it holds undefined (§2.5) is carried in place as
  `drawing@9`. A package that already holds a `drawing@9` cannot be written so (`anime25dPlaybackUnconvertible`, params
  `version` 10 and `field` `drawing@9`).
- Writing version 9, 8 or 7, `drawing@9` is written back as `drawing`. A package with a `drawing` cannot be written in
  any of them (`anime25dPlaybackUnconvertible`, params the version and `field` `drawing`): a tool that means it to be
  drawn in its array order takes the `drawing` out first.
- Reading version 10 gives the document itself: what the runtime holds is version 9's form, with the `drawing` a version
  10 package may add.

Converting version 9 → 9 returns the document itself. Reading version 8 returns a copy.

---

## 4. Identity fields

### 4.1 Version 7

| Field | Type | Required | Rule |
|---|---|---|---|
| `kind` | string | yes | exactly `"anime-2.5d-rig"` |
| `version` | number | yes | 7 (§3.1) |
| `engine` | string | yes | exactly `"Anime2.5DRig"` |
| `engineUrl` | string | no | `length` ≤ 512. May be empty. |
| `license` | string | no | `length` ≤ 512. May be empty. |
| `copyright` | string | no | `length` ≤ 512. May be empty. |

These fields credit the reference project as its MIT licence requires. That requirement is why they are kept.
Version 7 is frozen. The reference writer persists them as these literals (`src/package/credit.ts`):

| Field | Value |
|---|---|
| `engine` | `Anime2.5DRig` |
| `engineUrl` | `https://github.com/852wa/Anime2.5DRig` |
| `license` | `MIT` |
| `copyright` | `Copyright (c) 2026 hakoniwa` |

The server does not check `engineUrl`, `license` or `copyright` (§1.2); a reader does.

### 4.2 Version 8

| Field | Type | Required | Rule |
|---|---|---|---|
| `kind` | string | yes | exactly `"myriad-figure"` |
| `version` | number | yes | 8 (§3.1) |
| `credits` | array of credit | yes | 1 to 16 entries |

A **credit** is a record:

| Field | Type | Required | Rule |
|---|---|---|---|
| `name` | string | yes | at most 512 UTF-16 code units; not blank |
| `url` | string | no | at most 512 UTF-16 code units. May be empty. |
| `license` | string | no | at most 512 UTF-16 code units. May be empty. |
| `copyright` | string | no | at most 512 UTF-16 code units. May be empty. |

Lengths count UTF-16 code units (a character outside the Basic Multilingual Plane counts 2). A `name` is **not blank**
when at least one of its characters is neither Unicode `White_Space` nor U+FEFF; so `"\u0085"`, `"\uFEFF"` and
`"\u00A0\u3000"` are blank, and `"\u200B"` is not. A present `url`, `license` or `copyright` must be a string; `null`
is refused.

`credits` is required, so the attribution travels with every package of version 8. It lists the works the package is made with. For each work it keeps what that work's licence requires a copy
to keep. For a work under the MIT licence, that is the copyright notice and the licence. `license` holds the licence's
name.

A writer of version 8 credits the reference project in `credits`, one entry whose `name` is `"Anime2.5DRig"` and
whose `url`, `license` and `copyright` are the literals of §4.1.

`engine`, `engineUrl` and the top-level `license` and `copyright` are not part of version 8. A reader of version 8
ignores them (§2.5).

### 4.3 Mapping

Reading version 7 (version 7 → 8):

| Version 7 | Version 8 |
|---|---|
| `engine` | `credits[0].name` |
| `engineUrl` | `credits[0].url` |
| `license` | `credits[0].license` |
| `copyright` | `credits[0].copyright` |

`credits` has exactly that one entry. A version 7 field that is absent leaves the matching credit field absent.

Writing version 7 (version 8 → 7):

| Version 8 | Version 7 |
|---|---|
| `credits[0].name`, which must be `"Anime2.5DRig"` | `engine` |
| `credits[0].url` | `engineUrl` |
| `credits[0].license` | `license` |
| `credits[0].copyright` | `copyright` |

Version 7 holds exactly one credit, the reference project's. A package whose `credits` is not exactly one entry named
`"Anime2.5DRig"` with no fields besides `name`, `url`, `license` and `copyright` cannot be written in version 7: the
conversion fails with `anime25dPlaybackUnconvertible` (`field`: `credits`, or `credits.0.<field>`) rather than drop a
credit. Absent credit fields are left out.

---

## 5. Playback content

Every version holds the same content besides its identity, with two exceptions: the keys of pose-correction axes
(§6.3), and the pieces version 9 adds (§5.14). The top-level fields are:

| Field | Type | Required | Section |
|---|---|---|---|
| `pixelCanvas` | record | yes | §5.1 |
| `layers` | array | yes | §5.3 |
| `anchors` | record | yes | §5.4 |
| `mouthProfile` | record | yes | §5.5 |
| `chestProfile` | record | yes | §5.6 |
| `shellProfile` | record | yes | §5.7 |
| `turnKeyforms` | record | no | §5.8 |
| `bodyTurnKeyforms` | record | no | §5.8 |
| `enhancement` | record | no | §5.9 |
| `partProfile` | record | no | §5.10 |
| `figureStance` | string | no | §5.11 |
| `editRecord` | record | no | §5.13 |
| `editBase` | string | no | §5.13 |
| `pieces` | record | no; from version 9 | §5.14.3 |
| `madeFrom` | record | no | §5.16 |

Package-wide limits that span several blocks are collected in §5.12.

Some fields are validated but not read by the reference player. They are marked "not read by the player". A writer
must still give them within bounds.

### 5.1 `pixelCanvas`

| Field | Type | Rule | Meaning |
|---|---|---|---|
| `width` | number | [1, 8192] | Canvas width in pixels (`W`) |
| `height` | number | [1, 8192] | Canvas height in pixels (`H`) |

This is the space every coordinate is given in (§2.1). The limit of 8192 is `MAX_PLAYBACK_EDGE`. The validator's
comment explains it: the bounds are the import tool's own, with room. A document is at most 4096 a side, and a standing
figure's frame is at most half as wide again, with a height up to 16/9 of its width.

A **standing figure** (a full body down to its soles) is a package whose `anchors.groundY` is present. A **bust** is
one without it. Several fields behave differently on a standing figure, and each says so.

### 5.2 Drawing order

Layers are drawn in array order: the first layer is drawn first, at the back. Each later layer is drawn over the ones
before it. On a standing figure the player may swap the order of the two legs from frame to frame. A version 10
package may move layers to another place as the head turns (§5.15.1); the array is their order with the head at rest. A
layer's `z` (§5.3) does not reorder drawing.

### 5.3 `layers`

An array of 1 to 128 layers. The maximum is the rig contract's `limits.maxParts` (`MAX_RIG_PARTS`, 128 in
`contracts/merope_rig_contract.json`). Each layer is a record:

| Field | Type | Required | Rule |
|---|---|---|---|
| `name` | string | yes | text(512) |
| `role` | string | yes | text(64) |
| `z` | number | no | coordinate |
| `depth` | number | yes | [0, 4] |
| `group` | string | yes | `"head"` or `"body"` |
| `phys` | `"hair"` or `null` | yes, may be absent (§2.6) | |
| `fade` | fade name or `null` | yes, may be absent (§2.6) | one of §5.3.2 |
| `side` | `"L"`, `"R"` or `null` | yes, may be absent (§2.6) | |
| `x` | number | yes | coordinate |
| `y` | number | yes | coordinate |
| `w` | number | yes | [0.5, 8192] |
| `h` | number | yes | [0.5, 8192] |
| `atlas` | record | yes | §5.3.3 |
| `strands` | array | yes | §5.3.4. May be empty. |
| `tails` | array | no | §5.3.8 |
| `synthetic` | boolean | no | the type declares only `true`. The validator accepts `false`. |
| `armVariant` | record | no | §5.3.5 |
| `mount` | string | no | §5.3.7. Not checked by the validator. |
| `piece` | string | no; from version 9 | a piece id (§5.14.2) |
| `pieces` | array of string | no; from version 9 | at most 128 piece ids (§5.14.2) |
| `pieceRegions` | array | no; from version 9 | at most 128 regions (§5.14.2) |

Meaning of each field:

- **`name`**: the layer's name as drawn, usually the name of the layer in the source drawing. When `role` is
  `"unknown"`, the role is resolved from the name (§5.3.1). `partProfile` refers to layers by name (§5.10). The
  reference player gives the names `part:<index>:<part name>` to pieces it cuts out of layers itself. A package layer
  should not use a name of that form, because it would be taken for that part. Names should be unique within
  `layers`: the validator does not require it, but where the player looks a layer up by name (`partProfile`, a gesture
  arm's hand) it takes the first layer, in array order, with that name.
- **`role`**: what the layer depicts (§5.3.1). Most of the runtime's behaviour is chosen by role.
- **`z`**: the layer's place in the original drawing's stacking order. It does not reorder drawing (§5.2). The
  player uses it where it compares two layers' stacking, for example whether a head ornament lies over the front hair,
  or whether a garment lies over a leg. It also seeds a per-layer motion phase. When absent, the layer's index in
  `layers` stands in.
- **`depth`**: the layer's depth for head-turn parallax. 1 is the plane of the face. Greater than 1 is nearer the
  viewer, less than 1 is further away. The head-turn offsets scale with `depth − 1`. For example, the horizontal offset
  at full `headYaw` is `faceScale · (14 + 40·(depth − 1) + 0.028·neckPivot.y)` pixels for a layer that follows the head
  fully (`src/stage/layerTransform.ts`). The shell surfaces (§5.7) use the same `depth − 1` for relief. The import
  tool's conventional depths per role are listed in §5.3.1.
- **`group`**: `"head"` layers move with the head (turn, nod, roll). `"body"` layers move with the body and follow the
  head only slightly. The player replaces `group` from the role (§5.3.1), so for a known role `group` is implied.
- **`phys`**: `"hair"` marks a layer as hair driven by strand physics. With strands (§5.3.4) it swings and hangs.
  `null` means no hair physics.
- **`fade`**: the expression channel that controls the layer's opacity (§5.3.2). `null` means the layer is always
  shown.
- **`side`**: the side of the picture the layer belongs to (§2.2). This matters for paired features, for example an
  eye's drawings, a brow, an ear ornament, a gesture arm, or a leg. A layer with fade `eyeOpen` or `eyeClose` and no
  side is driven as if it were `R`. Writers should give eye layers a side.
- **`x`, `y`, `w`, `h`**: the rectangle the layer occupies on the canvas at rest, in canvas pixels. Its top-left corner
  is (`x`, `y`). It may lie partly off the canvas, within the coordinate bounds.
- **`atlas`**: where the layer's picture is in the atlas image (§5.3.3).
- **`strands`**: the hair strands of a hair lock (§5.3.4).
- **`tails`**: the tails rear hair is tied in, which a turn of the head swings (§5.3.8).
- **`synthetic`**: the layer was drawn by the import tool, not by the artist, and the runtime may redraw it. The
  reference player uses this for the speaking mouth. For each of the fades `mouthOpen`, `mouthWide`, `mouthRound` and
  `mouthNarrow` it looks at the first layer (in array order) with that fade; it draws those mouths live when there is
  a `mouthOpen` layer, each of those first layers that exists is synthetic, and the first `mouthClose` layer's pixels
  can be read. Later layers with the same fade are not looked at. (This is how the reference player has always
  decided it; changing it to every layer would change how existing packages with a second, drawn mouth play, so the
  format states the rule as it is. A writer gives each mouth fade one layer.)
- **`armVariant`**: present on a gesture-arm layer (§5.3.5).
- **`mount`**: what a piece worn or held is worn on, for the player to carry it there (§5.3.7).
- **`piece`**, **`pieces`**, **`pieceRegions`**: the piece the layer is of, and the other pieces it holds part of
  (§5.14.2).

#### 5.3.1 Roles and their resolution

`role` is a free string of at most 64 characters. The validator does not restrict it to a list. The runtime recognises
the roles below. The table also gives the import tool's conventional `depth` and `fade` for each role
(`ANIME25D_LAYER_DESCRIPTORS` in `src/package/anime25d.ts`). The player reads `depth` and `fade` from the layer, not from
this table.

| Role | Group | Conventional depth | Conventional fade |
|---|---|---|---|
| `back-hair` | head | 0.55 | — |
| `bottomwear` | body | 0.88 | — |
| `legwear` | body | 0.87 | — |
| `footwear` | body | 0.87 | — |
| `collar-back` | body | 0.94 | — |
| `neck` | body | 0.95 | — |
| `collar-front` | body | 0.955 | — |
| `topwear` | body | 0.9 | — |
| `handwear` | body | 0.86 | — |
| `arm-variant` | body | 0.86 | `armVariant` |
| `arm-variant-hand` | head | 0.86 | `armVariant` |
| `earwear` | head | 0.97 | — |
| `neckwear` | body | 1 | — |
| `eyewear` | head | 1.16 | — |
| `wings` | body | 1 | — |
| `tail` | body | 1 | — |
| `objects` | the layer's own `group` | 1 | — |
| `ears` | head | 0.96 | — |
| `face` | head | 1 | — |
| `facedetail` | head | 1.02 | — |
| `lovestruck-face-effect` | head | 1.04 | `lovestruckFace` |
| `accent-blush` | head | 1.035 | `accentBlush` |
| `maniac-eye-shadow` | head | 1.04 | `maniacEyeShadow` |
| `maniac-mouth-shadow` | head | 1.07 | `maniacMouthShadow` |
| `headwear` | head | 1.2 | — |
| `mouth-close` | head | 1.08 | `mouthClose` |
| `mouth-open` | head | 1.08 | `mouthOpen` |
| `mouth-wide` | head | 1.08 | `mouthWide` |
| `mouth-round` | head | 1.08 | `mouthRound` |
| `mouth-narrow` | head | 1.08 | `mouthNarrow` |
| `mouth-cry` | head | 1.08 | `mouthCry` |
| `mouth-maniac` | head | 1.08 | `mouthManiac` |
| `mouth-silly` | head | 1.08 | `mouthSilly` |
| `lovestruck-drool` | head | 1.09 | `lovestruckDrool` |
| `nose` | head | 1.15 | — |
| `eyewhite` | head | 1.06 | `eyeOpen` |
| `eyebrow` | head | 1.14 | — |
| `irides` | head | 1.08 | `eyeOpen` |
| `lovestruck-heart` | head | 1.1 | `lovestruckHeart` |
| `eyelash` | head | 1.12 | `eyeOpen` |
| `eye-close` | head | 1.12 | `eyeClose` |
| `eye-close2` | head | 1.12 | `eyeClose` |
| `eye-dizzy` | head | 1.12 | `eyeDizzy` |
| `eye-squeeze` | head | 1.12 | `eyeSqueeze` |
| `eye-cry` | head | 1.12 | `eyeCry` |
| `eye-silly-white` | head | 1.12 | `eyeSilly` |
| `iris-silly` | head | 1.13 | `eyeSilly` |
| `front-hair` | head | 1.28 | — |
| `anger-mark` | head | 1.3 | `angerMark` |
| `speechless-sweat` | head | 1.3 | `speechlessSweat` |
| `accent-music-notes` | head | 1.3 | `accentNotes` |
| `accent-question` | head | 1.3 | `accentQuestion` |
| `accent-sleep` | head | 1.3 | `accentSleep` |
| `accent-sparkle` | head | 1.3 | `accentSparkle` |

`unknown` is a reserved role: "resolve from the name".

**The iris's highlight.** An iris may come as two layers: the iris itself, and its main highlight lifted off it into a
layer of its own. The highlight layer has role `irides`, the iris's `side` and `fade`, and a `name` whose base is
`irides-highlight`, e.g. `irides-highlight-L`. The base is what steps 1.1 to 1.3 and 1.5 of the resolution below leave,
without the renames of step 1.4 or the aliases of step 1.6. It is drawn right after its iris. The player moves it as the
iris, except that the iris's swell (its middle swelling more than its rim) leaves it whole: it is scaled about its own
centre and moved on its own instead. A reader that does not know the name moves and clips it as part of the iris, where
it was drawn, so such a package needs no newer reader. The iris layer under it has what the highlight covered filled
in, and the two drawn over each other give back the iris as drawn.

**Glints on jewellery.** The package says nothing of them; they are the player's own. When it loads a package, the
player looks for small, round, near-white highlights painted well inside each `earwear`, `headwear` and `neckwear` layer
drawn from the atlas (not a piece cut out of a layer it shared), and now and then draws a brief star of light on one:
every few seconds across the figure while she is still, and sooner while a piece moves fast, as when she turns her head.
The star is held on the layer's mesh, drawn right after it with its opacity and transform, and so covered by whatever
covers it. It is seeded from the layer names, so a package glints the same way each time. A reader may draw no glints at
all.

The player resolves each layer before it meshes or draws it, with `resolveAnime25DLayerSemantics`
(`src/package/anime25dLayerSemantics.ts`). The validator's mesh check (§5.12) resolves layers the same way. Resolution
works as follows:

1. **Role.** If `role` is `"unknown"`, the name is normalised:
   1. Unicode NFKC, trimmed, lower-cased.
   2. A trailing `copy` or `のコピー`, optionally followed by whitespace and digits, is removed together with any
      whitespace before it (the regular expression `\s*(?:のコピー|copy)(?:\s*\d+)?$`, Unicode-aware). No space is
      needed before it: `hair copy 2`, `haircopy` and `hairのコピー3` all become `hair`.
   3. Runs of whitespace (any Unicode whitespace, `\s`) and underscores become `-`, and repeated `-` collapse to one.
   4. `eyelash-c` becomes `eye-close`. `mouth-c` becomes `mouth-close`. `mouth`, and `mouth` followed by digits
      (optionally after `-`), become `mouth-open`. `レイヤー-1` becomes `facedetail`.
   5. A trailing run of `-<digits>`, `-l`, `-r`, `-left`, `-right`, `-top` or `-bottom` fragments is set aside as
      the suffix. The rest is the base.
   6. The base is replaced by its alias, if it has one: `hair`, `hairf` → `front-hair`; `hairb` → `back-hair`;
      `eyes` → `eyelash`; `eyer` → `eyelash-r`; `eyel` → `eyelash-l`; `browr` → `eyebrow-r`; `browl` → `eyebrow-l`;
      `earr` → `ears-r`; `earl` → `ears-l`; `eyebg` → `eyewhite`; `eyeclose` → `eye-close`; `eyeclose2` →
      `eye-close2`; `necklace`, `pendant`, `amulet` → `neckwear`; `glasses`, `goggles` → `eyewear`; `earrings`,
      `ear-ornament` → `earwear`; `hairclip`, `hairpin`, `hair-ornament` → `headwear`.
   7. The base of the result is split from its suffix again. If that base is a role in the table above, it becomes
      the role. Otherwise the role stays `"unknown"`.

   A role other than `"unknown"` is kept as given.
2. **Group.** The group is then set from the resolved role:
   - `neck`, `neckwear`, `topwear`, `bottomwear`, `legwear`, `footwear`, `handwear`, `arm-variant`, `collar-front`,
     `collar-back`, `wings` and `tail` → `"body"`;
   - `objects`, and any role not in the table (including `"unknown"`) → the layer's own `group`;
   - every other role in the table → `"head"`.

   This applies to every layer, not only to those with role `"unknown"`. A layer with role `face` and group `"body"`
   is drawn as a head layer.

#### 5.3.2 Fade names

`fade` is one of these 27 names, or `null`:

| Fade | Shown by |
|---|---|
| `eyeOpen` | the eye's openness (`lidL`/`lidR` by `side`), less any eye variant shown |
| `eyeClose` | one less the eye's openness, less any eye variant shown. With role `eye-close2`, an alternative closed-eye drawing. |
| `eyeDizzy` | `eyeDizzy` |
| `eyeSqueeze` | `eyeSqueeze` |
| `eyeCry` | `eyeCry` |
| `eyeSilly` | `silly` |
| `lovestruckHeart` | `lovestruck`, per side |
| `lovestruckFace` | `lovestruck` |
| `lovestruckDrool` | `lovestruck` |
| `maniacEyeShadow` | `maniac` |
| `maniacMouthShadow` | `maniac` |
| `angerMark` | `anger` |
| `speechlessSweat` | `speechless` |
| `accentNotes` | `accentNotes` |
| `accentQuestion` | `accentQuestion` |
| `accentSleep` | `accentSleep` |
| `accentSparkle` | `accentSparkle` |
| `accentBlush` | `accentBlush` |
| `mouthOpen` | the mouth mix (one of the mouth shapes) |
| `mouthWide` | the mouth mix |
| `mouthRound` | the mouth mix |
| `mouthNarrow` | the mouth mix |
| `mouthClose` | the mouth mix |
| `mouthCry` | the crying mouth |
| `mouthManiac` | the mouth mix and `maniac` |
| `mouthSilly` | the silly mouth |
| `armVariant` | never shown as a plain layer. The gesture-arm presenter shows it (§5.3.5). |

The second column names driver fields (§9.4). The exact opacity formulas, including how variants hide one another,
are `fadeOpacityFromFrame` in `src/face/mouthRuntime.ts`. They are runtime behaviour, not format.

#### 5.3.3 `atlas`: the layer's cut of the atlas

| Field | Type | Rule |
|---|---|---|
| `x` | number | share: [0, 1] |
| `y` | number | share: [0, 1] |
| `w` | number | share, and `w > 0` |
| `h` | number | share, and `h > 0` |

Invariants:

- `x + w ≤ 1 + 1e-6`
- `y + h ≤ 1 + 1e-6`

The rectangle is given as fractions of the atlas image's width and height. Its origin is the top-left of the image
and y grows downward (§7). The cut is stretched linearly over the layer's canvas rectangle. A canvas point
(`px`, `py`) inside the layer's rectangle samples the atlas at

```
u = atlas.x + (px − x) / w · atlas.w
v = atlas.y + (py − y) / h · atlas.h
```

so the cut's size in atlas pixels need not equal `w` × `h`. Several layers may share or overlap cuts. The sum of
`atlas.w · atlas.h` over all layers is limited (§5.12).

#### 5.3.4 `strands`

An array of at most 32 strands. Each strand is a record:

| Field | Type | Rule | Meaning |
|---|---|---|---|
| `x` | number | coordinate | the strand's position across, in canvas pixels |
| `rootY` | number | coordinate | where it grows from |
| `tipY` | number | coordinate | where it ends |

Invariant: `x` is strictly increasing along the array, so strands run left to right and no two share an `x`.

Strands give a hair lock its physics. Vertices are weighted to nearby strands by their distance across, and the median
gap between strands sets that distance. Each strand's length relative to the face height sets how it swings. A strand of
rear hair shorter than 0.45 face heights is a stray end: how far down the hair a vertex beside it lies is measured as
though the strand were longer, by three times what it is short of that length, 15 % of it above `rootY` and the rest
below `tipY`, so its own end swings less than its length alone would have it. Where every strand of the layer is that
short, each is measured as it is. An empty array means the layer has no strand dynamics. On a hair layer whose shell
hairline pin uses `strand-roots` mode (§5.7.3), the strands' `rootY` also places the pinned hairline.

#### 5.3.5 `armVariant`

Present on a gesture-arm layer: a drawn arm that rises in when the figure gestures.

| Field | Type | Required | Rule |
|---|---|---|---|
| `gesture` | string | yes | text(64). The gesture the arm draws. The reference driver's gestures are `wave`, `point`, `chest` and `chin` (driver fields `handWaveL`, `handPointL`, …). |
| `lift` | string | yes | `"whole"` or `"shoulder"` |
| `model` | record | no | §5.3.6. Without it, the arm is raised in flat; where another gesture of that side has one, once the modelled arm hangs again and has given its place back to the portrait's own (a player of 0.5.1 or before does not raise it). |
| `held` | record | no | Below. Not checked by the validator. |

- `lift: "whole"` moves the layer as one piece, for a hand raised clear of the body.
- `lift: "shoulder"` holds the layer at the shoulder and lifts the hand most, for an arm folded across the body.

Such layers conventionally have role `arm-variant`, fade `armVariant`, and a `side`.

- `held` is where the gesture holds the hand, off where it is drawn: `out` (away from the body), `up`, and optionally
  `forward` (toward the viewer), in arm lengths (`upper` + `fore` of the `model`), and optionally `swivel`, the elbow's
  turn about the line from shoulder to hand, in radians. The arm comes to it as it rises, and the gesture's own motion
  (a wave) goes on about it. It has no effect without a `model`. Each length is taken within ±0.25 and `swivel` within
  ±0.5. With `out` or `up` missing, or any of the four not a number, or all of them 0, the gesture is held as drawn. A
  reader that does not know it holds the gesture as drawn. A hand drawn on the face goes with the face as the head moves,
  held so too as long as it is still near where it was drawn on it, and less the further off it is held.

#### 5.3.6 Arm model (`Anime25DArmModel`)

The arm as a 3D model, with the drawing serving only as its texture. Its coordinates are **layer-local pixels**: the
origin is the layer's (`x`, `y`) corner, the scale is canvas pixels, x is right, y is down, and z is toward the viewer.
Below, `w` and `h` are the owning layer's `w` and `h`, and `n` is the length of `radius`.

| Field | Type | Required | Rule | Meaning |
|---|---|---|---|---|
| `trialPixel` | number | no | [0.001, 64] | Document pixels per reference pixel. A reference pixel is one pixel of a bust drawn 540 wide, and the arm's drawn sizes (outlines, gaps it fills) are given in reference pixels. Absent on a bust, where it is `W / 540`. |
| `restHand` | array | no | hand (below) | A standing figure's hand as the portrait draws it hanging. Absent on a bust. |
| `drawnRadius` | number[] | no | exactly `n` bones | A standing figure's sleeve as wide as drawn, where that is wider than `radius`. |
| `shortSleeve` | number | no | share | Where a short sleeve ends along the arm (shoulder 0, elbow 0.5, wrist 1). |
| `restFore` | number | no | bone | A standing figure's forearm length as drawn hanging. |
| `restCuff` | number | no | along, and ≥ 0.1 | Where the hanging sleeve ends along that forearm (elbow 0, wrist 1). |
| `cuffFrom` | number | no | along | Where the hanging sleeve's cuff begins. |
| `upper` | number | yes | bone | Upper-arm length |
| `fore` | number | yes | bone | Forearm length |
| `radius` | number[] | yes | 2 to 256 bones | The sleeve's radius at evenly spaced places, shoulder to elbow, then elbow to cuff |
| `cuff` | number | yes | along | Where the drawn sleeve ends on the raised forearm. Bare skin lies past it. |
| `bare` | number | no | bone | Half the drawn bare forearm's width past the cuff. Absent when none shows. |
| `bareShift` | number | yes | coordinate | How far the bare forearm's middle lies off the elbow–wrist line, across it on screen |
| `foreShift` | number[] | no | exactly `n / 2` coordinates, the first 0; `radius` then has 4 values or more, an even count | How far the forearm's sleeve lies off the elbow–wrist line at each of `radius`'s places from the elbow to the cuff, across it on screen as `bareShift` is: the positive side is along (−dy, dx) of the elbow-to-wrist direction. It is worn so only raised, not hanging, and less as the forearm turns toward the viewer: on screen it is the number times how long the forearm is seen (elbow to wrist by x and y) over how long it is (by x, y and z). So of a sleeve measured off the drawing, the number is what was measured over that share of `raised`'s. Between two gestures it turns from one's to the other's, as `radius` does. Absent, the sleeve lies on that line. Something worn on the forearm (§5.3.7) goes by the line, not by this. A reader that does not know the field draws the sleeve on the line. |
| `restEnd` | number | yes | share | When raised, how far down the upper arm (shoulder 0, elbow 0.5) the portrait's own sleeve is worn |
| `restBand` | [number, number] | no | 2 shares | A band of the portrait's sleeve (shoulder 0, elbow 0.5) that every gesture draws at the wrist instead. It is worn only while the arm hangs. |
| `restReach` | array | yes | exactly `n` entries, each `null` or [length, length] | Hanging, how far the drawn arm reaches either side of the bone at the radius's places. The positive side is along (−dy, dx) of the bone direction. `null` where off the arm. |
| `rest` | joints | yes | below | The portrait's arm, hanging |
| `raised` | joints | yes | below | The gesture's arm |
| `hand` | array | yes | hand | The gesture's hand |
| `fingers` | number[] | yes | exactly 5 lengths | Half each finger's drawn width, thumb first. 0 when not drawn. |
| `fingerProfile` | number[][] | yes | at most 5 arrays of 0 to 256 lengths | Each finger's drawn half-width at nine places, knuckle to tip. Empty when not measured. |
| `keyProfile` | number[][] | yes | as `fingerProfile` | The same, with implausible measurements left empty |
| `palmOutline` | array or `null` | yes | `null`, or 3 to 256 points [a, b], each in [−64, 64] | The drawn palm's outline in the palm's frame: wrist + a·(middle knuckle − wrist) + b·(the same length across the palm, toward the little finger) |
| `hiddenFingers` | number[] | yes | at most 5 integers, each in [0, 4] | Fingers the drawn hand hides behind itself. The thumb is 0. |
| `skin` | [r, g, b] | yes | 3 levels | Skin colour, 0–255 per channel |
| `shade` | [r, g, b] | yes | 3 levels | Shade colour |
| `line` | [r, g, b] | yes | 3 levels | Line colour |
| `handOutline` | rings | yes | rings | The hand's own cut (skin and lines, no sleeve) |
| `armOutline` | rings | yes | rings | The gesture's arm within the layer. The rest of the layer is body the portrait's arm left bare. |
| `ground` | rings | no | rings | The drawing's empty ground about its upper arm and elbow. Absent when not measured. |

Sub-kinds used above:

- **joints**: a record with `shoulder`, `elbow` and `wrist`. Each is an array of exactly 3 coordinates [x, y, z].
- **hand**: exactly 21 points, each an array of exactly 2 coordinates: point 0 the wrist, then four points for each
  finger from its root to its tip, thumb first: 1–4 the thumb, 5–8 the index finger, 9–12 the middle finger, 13–16
  the ring finger, 17–20 the little finger (so point 9 is the middle finger's knuckle). Invariant: the distance from point 0 to point 9 is a bone,
  that is in [0.001, 16384]. The modelled hand is scaled by that distance.
- **rings**: an array of at most 256 rings, filled with the even-odd rule. Each ring is an array of points. Each point
  is an array of exactly 2 numbers [x, y], with x in [−2·w, 3·w] and y in [−2·h, 3·h]: a ring may reach past its
  layer by twice the layer's size. Across all rings of one field there are at most 16384 points. A ring may be empty.

Cross-field invariants:

- `drawnRadius` (when present) and `restReach` have the same length as `radius`, and `foreShift` (when present) half of it.
- The `ground` rings of all layers together are limited in area (§5.12).

#### 5.3.7 `mount`: what a piece is worn on

Optional, a string. A piece worn or held that follows what it is worn on, frame by frame, instead of taking a turn key
of its own role. Written by the program that applies edit records (docs/edit-record.md §4.5, §4.6) on a piece it adds:
the keys a role shares (`headwear`, `earwear`, `neckwear`, §5.8) were fitted on the pieces the import found, cover the
whole head, and would pull a new piece apart.

| Value | The layers it is worn on |
|---|---|
| `front-hair`, `back-hair`, `face`, `neck` | layers of that role |
| `ears@l`, `ears@r` | layers of role `ears`, of side `L` (`R`) or of none |
| `torso` | layers of role `topwear` |
| `waist` | layers of role `bottomwear`; without any, `topwear` |
| `handwear@l`, `handwear@r`, `legwear@l`, `legwear@r`, `footwear@l`, `footwear@r` | layers of that role, of that side or of none |
| a piece id or a class alone (docs/edit-record.md §2) | the layer named it, its sub-layers (named it and `.`), or, for a class alone, layers of that role |

The player reads it on a layer it carries rigid on what it is worn on: no `phys`, `fade` `null` (or `armVariant`), and
role `headwear`, `earwear`, `neckwear`, `eyewear`, `objects`, `wings`, `tail`, `arm-variant` or `unknown`. On such a
layer:

- the layer rides one of the layers it is worn on, as an ornament rides its host: the one it covers most, else the
  nearest, by the same rule the player picks any ornament's host with among the roles it guesses;
- it takes no key of its own from `turnKeyforms` or `bodyTurnKeyforms`: it turns as its host does where it rides it;
- the player does not split it, as it may split a layer holding a pair of ornaments, nor take a neck ornament out of it
  or take it out of a hat as one, nor bridge it between the neck and the body, nor carry it with another hat piece or
  earring it touches;
- a piece the player cuts out of it to swing (§5.10) hangs from it, whatever it is worn on;
- one worn on an arm (`handwear`, a `handwear` piece, or a piece such a one wears) goes with that arm as a gesture raises
  it. Where the gesture arms carry a model (§5.3.6) it is drawn over the modelled arm, flat: it turns with the bone it
  lies nearest to where the portrait's arm hangs (the upper arm, the forearm, the palm or a finger's), as long along it
  as the bone is seen, never under 0.35 of its length, and as wide across it as it is drawn. A bust's model
  (neither `restHand` nor `restFore`) counts as hanging its gesture's hand, turned in the picture's plane as its forearm
  is from the gesture to hanging: below the picture's edge, where a piece on that hand is given and stays until the arm
  is raised. One on the upper arm goes under a forearm folded up in front of
  it. Where they carry none, it fades with the drawn arm. One worn on either arm
  (`handwear`, no side) is the nearer one's.

A value not in the table is ignored: the layer plays as its role says, as does a layer of another role. A value in the
table that no layer is leaves the layer riding the host its role guesses, still with no key of its own and not split,
bridged or shared. The validator does not check it.

`mount` was added after versions 7 and 8 were defined, in both (version 9 has it too); no writer put a meaning in it before (§2.5), so a
package without it plays as it did. A reader that does not know it plays the layer as its
role says: a valid package, the piece riding the host the reader guesses and taking its role's shared key where one is
held (§5.8), so it may be pulled out of shape as the head turns.

#### 5.3.8 `tails`: hair tied in tails

An optional array of 1 to 8 tails on a layer of rear hair: which of its hair is tied in a tail (a ponytail, each of a
pair of twin tails, one at one side). Each is a record, in canvas pixels, the space of the layer's own `x`, `y` and
`strands`, not of the atlas:

| Field | Type | Rule | Meaning |
|---|---|---|---|
| `tie` | `[x, y]` | each within ±16384 | where it is tied: the point it swings from |
| `tip` | `[x, y]` | each within ±16384; at least 1 pixel from `tie` | the middle of its end as drawn, which way it hangs and how long it is; not the end of its longest wisp |
| `width` | number | at least 1, at most 16384 | how wide the tail is at its widest, across the line from `tie` to `tip` |

The strands (§5.3.4) swing with where the head is carried, and a turn hardly carries the ties of tails. With `tails`, a
quick turn of the head (`headYaw`) also bends each tail back from its tie, the further down the more, and spreads its end
a little, by as much as rear hair is asked to swing (`rearHairSway`). Tails need not come in pairs. With the head still,
or with physics off, the hair is as it is without `tails`.

How far, in the reference player (`src/hair/hairTails.ts`):

- **How long the bend is.** It starts an eighth of the way down and is 1.25 times as long as from `tie` to `tip`.
- **How far it bends.** The end of a tail hanging straight down bends by at most 0.46 radians, and its edges spread by at
  most 0.09 of its width or of the bend's length, whichever is less. A tail that lies level does not bend. One that is
  long for its width bends less (its end goes about half its width), and so does one that is wide for its length (0.44
  radians × the bend's length ÷ `width`).
- **How soon it stops.** The bend follows the turn as a spring of 14 rad/s with a damping ratio of 0.75. Half a second after
  the head has stopped, less than 2 % of the most is left.
- **Which hair goes with it.** The hair within half of `width` of the line from `tie` to `tip`. Hair further off goes with
  it less and less, none of it from two widths off that line. Hair past the end of the bend goes with it less and less too,
  none of it from one and a half widths past. Loose hair out of that reach stays with the head.
- **Where tails overlap.** Hair in the reach of several moves by a weighted mean of what each asks of it, weighted by how far it
  goes with each, and altogether as far as with the one it goes with most. The same tail given twice is one tail.

Do not mark a thin or short lock that lies on a much larger tail as a tail of its own. Hair a few pixels apart would be
asked to go very different ways, and the mesh can fold there. The player does not check for it.

It takes effect on a layer whose role resolves to `back-hair`, with `phys` `"hair"` and at least one strand. On any other
layer it is checked and does nothing. Whether a tail lies on the layer is not checked: one with none of the layer's hair
in reach does nothing. A player released before `tails` ignores it (§2.5) and swings the hair by its strands alone, so the
field needs no new package version. The player does not guess tails from the strands: hair without `tails` is not bent.

### 5.4 `anchors`

All positions are canvas pixels.

| Field | Type | Required | Rule | Meaning |
|---|---|---|---|---|
| `face` | box + `cx`, `cy` | yes | box with `x1 > x0` and `y1 > y0` strictly; `cx`, `cy` coordinates | The face's bounds and centre. The face's size scales the head's meshes and turns. `cy` is the face centre line for nod parallax. |
| `mouth` | box + `cx`, `cy` | yes | box (may be zero-sized); `cx`, `cy` coordinates | The mouth's bounds and centre |
| `neckPivot` | point(`x`, `y`) | yes | | The point the head rolls about |
| `neckTop` | number | yes | coordinate | The y of the neck's top |
| `neckBottom` | number | yes | coordinate | The y of the neck's base, where the shoulders begin. On a standing figure it is also the neck base of the skeleton. |
| `bodyPivot` | point(`x`, `y`) | yes | | The point the body leans about. On a standing figure it is the hips. |
| `groundY` | number | no | coordinate | A standing figure's soles. Its presence makes the package a standing figure (§5.1). A bust leaves it out. |
| `skeleton` | record | no | below | Joints found on the master portrait |
| `faceScale` | number | yes | [0.001, 64] | Dimensionless. Fixed pixel amplitudes of head and face motion are multiplied by it, for example the head-turn offset (§5.3, `depth`), the mouth's moves, and the breathing offset. The reference size these amplitudes are calibrated for is not specified by this document. |
| `eyeL` | eye | no | below | The eye on the left of the picture |
| `eyeR` | eye | no | below | The eye on the right of the picture |

The validator does not require `neckTop ≤ neckBottom`. In practice the neck's top lies above its base.

**eye**: a box (`x0`, `y0`, `x1`, `y1`, with `x1 ≥ x0` and `y1 ≥ y0`), plus:

| Field | Rule | Meaning |
|---|---|---|
| `icx`, `icy` | coordinates | The iris's centre. The iris scales about it, and gaze and keyed turns move it. |
| `closeY` | coordinate | The y the lid closes toward. A closing eye's drawing is squashed toward this line. |

**skeleton**:

| Field | Type | Rule |
|---|---|---|
| `model` | string | text(512). Names the pose model that found the joints. Not read by the player. |
| `joints` | record | Each key is a joint name. Each value is a record with `x`, `y` (coordinates, canvas pixels) and `score` in [0, 16] (the model's confidence; not read by the player). |

Joint names: `nose`, and each of `eye`, `ear`, `shoulder`, `elbow`, `wrist`, `hip`, `knee`, `ankle`, `bigToe`,
`smallToe`, `heel` followed by `L` or `R`. That gives 23 names, sided as in §2.2. Any other key fails validation. Only
joints seen clearly and inside the frame should be listed. Each one listed replaces a proportion the rig would
otherwise assume (shoulders, elbows and wrists for arms, legs and feet for a standing figure).

### 5.5 `mouthProfile`

| Field | Type | Rule |
|---|---|---|
| `version` | number | exactly `1` |
| `source` | string | `"alpha-contour"` or `"bounds-fallback"`. Records how the silhouettes were measured. Not read by the player. |
| `silhouettes` | array | exactly 6 |
| `bridges` | array | exactly 15 |

The mouth **materials** are `mouthClose`, `mouthOpen`, `mouthWide`, `mouthRound`, `mouthNarrow` and `mouthManiac`.

**Silhouette**: the measured shape of one material's drawing.

| Field | Rule | Meaning |
|---|---|---|
| `material` | a material | |
| `centerX` | [−W, 2·W] | Centre, canvas pixels |
| `centerY` | [−H, 2·H] | |
| `width` | [0.25, W] | Size, canvas pixels |
| `height` | [0.25, H] | |
| `leftCornerY` | [−H, 2·H] | Corner heights. Not read by the player. |
| `rightCornerY` | [−H, 2·H] | |
| `fillRatio` | [0, 1] | Not read by the player |
| `aperture` | [0, 4] | |

Invariant: each of the 6 materials appears exactly once.

The player reads the `height` of `mouthOpen` and of `mouthRound` to size the jaw's travel.

**Bridge**: how the mouth is tuned while it passes between two materials.

| Field | Rule | Meaning |
|---|---|---|
| `first` | a material | |
| `second` | a material, and not equal to `first` | |
| `widthScale` | [0.75, 1] | Width multiplier at the midpoint of the transition |
| `heightScale` | [0.65, 1] | Height multiplier there |
| `neutralization` | [0, 1] | How much the shape is neutralised there |
| `centerOffsetX` | [−W/4, W/4] | Centre offset there, canvas pixels |
| `centerOffsetY` | [−H/4, H/4] | |

Invariant: the 15 bridges are the 15 unordered pairs of distinct materials, each exactly once. A bridge applies in
both directions, so (`mouthOpen`, `mouthWide`) and (`mouthWide`, `mouthOpen`) are the same pair and cannot both
appear.

### 5.6 `chestProfile`

| Field | Type | Rule | Meaning |
|---|---|---|---|
| `version` | number | exactly `2` | |
| `enabled` | boolean | | Whether the chest moves at all |
| `source` | string | `"ai-vision"`, `"geometry-fallback"` or `"gender-policy"` | How the profile was made. When `enabled` and not `"ai-vision"`, the player weights the chest from the rig manifest's geometry, if one is given (§8). |
| `centerX` | number | [0, W] | Chest region centre, canvas pixels |
| `centerY` | number | [0, H] | |
| `radiusX` | number | [1, W/2] | Chest region radii, canvas pixels |
| `radiusY` | number | [1, H/2] | |
| `visibleScale` | number | [0, 1] | How visible the chest's motion is |
| `motionScale` | number | [0, 1.25] | Amplitude multiplier |
| `frequencyScale` | number | [0.75, 1.25] | Frequency multiplier |
| `supportScale` | number | [0, 1] | How supported (held) the chest is |
| `garmentMotionScale` | number | [0, 1] | How much the garment moves with it |
| `confidence` | number | [0, 1] | Not read by the player |

The exact use of the scales is in `src/body/chestPhysics.ts` and `chestField.ts`. Their meaning beyond the bounds
is not specified by this document.

### 5.7 `shellProfile`

The shell is the 3D surface the head and hair turn on.

| Field | Type | Required | Rule | Meaning |
|---|---|---|---|---|
| `version` | number | yes | exactly `1` | |
| `source` | string | yes | `"anchor-derived"` or `"authored"` | |
| `enabled` | boolean | yes | | Whether the shell deforms anything. Pose corrections apply only when it is `true`. |
| `blend` | number | yes | [0, 1] | How much of the shell projection a point takes |
| `head` | ellipsoid | yes | §5.7.1 | |
| `faceProfile` | record | yes | §5.7.2 | |
| `hair` | ellipsoid + hair fields | yes | §5.7.3 | |
| `torso` | record | yes | §5.7.4 | |
| `poseCorrections` | array | no | §6 | Absent means the package has no pose corrections |

**Shell surface of a layer.** Each head-group layer (after resolution, §5.3.1) is on one of three surfaces. Role
`back-hair` is on `back-hair`. Roles `front-hair` and `headwear` are on `front-hair`. Every other head layer is on
`head`. Body layers are on none.

#### 5.7.1 Ellipsoid

Used by `head` and `hair`. All values are canvas pixels.

| Field | Rule |
|---|---|
| `centerX` | [0, W] |
| `centerY` | [0, H] |
| `radiusX` | [1, W] |
| `radiusY` | [1, H] |
| `radiusZ` | [1, W] (depth radius, toward the viewer) |

**Head radii** below means a position normalised by `head`: (`(x − head.centerX) / head.radiusX`,
`(y − head.centerY) / head.radiusY`). A displacement in head radii is multiplied by `radiusX` and `radiusY` to give
pixels.

#### 5.7.2 `faceProfile`

The face's relief down its middle: nose, brow, mouth.

| Field | Rule | Meaning |
|---|---|---|
| `enabled` | boolean | When false, the relief is a constant `0.55·(depth − 1)` |
| `startY` | [0, H] | Canvas y where the curve starts |
| `endY` | [0, 1.2·H], and `endY > startY` | Canvas y where the curve ends |
| `points` | exactly 5 points | |

Each point:

| Field | Rule | Meaning |
|---|---|---|
| `v` | [0, 1] | Place down the face: `(y − startY) / (endY − startY)` |
| `z` | [−0.4, 0.8] | Relief at that place, in units of the head's `radiusZ` |

Invariant: `v` is strictly increasing along the array.

The curve is a shape-preserving Hermite interpolation through the points. It is constant before the first and after
the last point. Across the face it falls off as a Gaussian of width `0.34·head.radiusX` about `head.centerX`.

#### 5.7.3 `hair`

An ellipsoid (§5.7.1), plus:

| Field | Rule | Meaning (depths in units of `hair.radiusZ`) |
|---|---|---|
| `frontGap` | [0, 0.6] | How far the front hair stands off the surface |
| `frontBulge` | [0, 1.5] | How much the front hair's depth follows the ellipsoid's curvature |
| `backDepth` | [0, 1] | How far back the rear hair lies |
| `crownRound` | [0, 1] | How much the crown is rounded as the head turns |
| `hairlinePin` | record | below |

`hairlinePin`: the region where hair is pinned to the scalp.

| Field | Rule | Meaning |
|---|---|---|
| `enabled` | boolean | |
| `mode` | `"rectangle"` or `"strand-roots"` | `rectangle` pins a feathered rectangle. `strand-roots` pins each hair layer above the line its strands' `rootY` trace (§5.3.4). |
| `centerX` | [−1.5, 1.5] | Rectangle centre, in head radii |
| `centerY` | [−1.5, 1.5] | |
| `halfWidth` | [0.01, 2] | Rectangle half-sizes, in head radii |
| `halfHeight` | [0.01, 2] | |
| `feather` | [0, 0.5] | Soft edge outside the rectangle, in head radii. 0.001 or less is a hard edge. |

#### 5.7.4 `torso`

The torso as a cylinder that the body turns on.

| Field | Required | Rule | Meaning |
|---|---|---|---|
| `enabled` | yes | boolean | |
| `blend` | yes | [0, 1] | How much of the cylinder's turn a point takes |
| `centerX` | yes | [0, W] | Cylinder axis, canvas pixels |
| `radiusX` | yes | [1, W] | Cylinder radii, canvas pixels |
| `radiusZ` | yes | [1, W] | |
| `yawFollowScale` | no | [0, 1] | How much of the automatic head-follow the torso turns by. Absent means 1. |
| `neckDepth` | no | [0, 1] | How far toward the front the neck stands, as a share of the depth there. Absent means 1 (on the front). |

### 5.8 `turnKeyforms` and `bodyTurnKeyforms`

Keyed turns: shapes drawn at the full turn, instead of computed ones.

- `turnKeyforms` keys the **head**. When it is absent, the head's turn is computed.
- `bodyTurnKeyforms` keys a figure's **body**. When it is absent, the torso turns as the cylinder of §5.7.4.

Both have the same layout. The value is a record (not an array) of at most 128 entries. Each key is a **family** name
of at most 64 characters, and each value is a **key**:

| Field | Required | Meaning |
|---|---|---|
| `plus` | yes | Lattice at the full turn toward +x (image right, `headYaw = +1`) |
| `minus` | yes | Lattice at the full turn toward −x |
| `up` | no | Lattice at the full nod raising the face (`headPitch = +1`). Head keys only. |
| `down` | no | Lattice at the full nod lowering it |

The nod lattices are used only when both `up` and `down` are present. Otherwise the nod is computed. The one exception
is a mouth, nose or brow key without both nod lattices, which takes the `face` key's nod lattices when the `face` key
has both.

Turned and nodded at once, a layer moves in one of two ways, told by its family (below):

- **Added.** The families the head is made of (`face`, `front-hair`, `back-hair`, `ears`, `neck`, `neckwear`), and a
  mouth, nose or brow that takes the face's nod, move by their offset at the turn plus their offset at the nod. A layer
  of such a family that has a key of its own (a lock of front hair, a piece with its own key) moves so too.
- **Composed.** Any other family with its own nod lattices (`eye`, `iris`, `mouth`, `nose`, `brow`, `earwear`,
  `headwear`) is turned, then nodded from where the turn took it: the nod's offset is read at the turned point less the
  turn key's mean move over its lattice, and added to the turn's. What the turn has narrowed the nod then does not
  narrow twice over.

**Lattice**:

| Field | Type | Rule | Meaning |
|---|---|---|---|
| `box` | [x0, y0, x1, y1] | 4 numbers, each with \|v\| ≤ 16384; `x1 > x0` and `y1 > y0` | The canvas bounds the lattice spans **in the turned drawing** |
| `grid` | number | integer in [2, 64] | Lattice points per side |
| `back` | number[] | exactly `grid · grid · 2` numbers, each with \|v\| ≤ 16384 | For each lattice point, the offset (dx, dy) back to where that point was at rest, in canvas pixels |
| `multiply` | [r, g, b] | optional; 3 numbers in [0, 16] | The part's colour at the full turn as a multiple of its colour at rest. The player clamps each channel to [0.5, 1.5]. |

Layout of `back`: lattice point (i, j), with i across and j down, both from 0 to `grid − 1`, lies in the turned
drawing at

```
X = x0 + (x1 − x0) · i / (grid − 1)
Y = y0 + (y1 − y0) · j / (grid − 1)
```

and its offset is `back[(j · grid + i) · 2]` (dx) and `back[(j · grid + i) · 2 + 1]` (dy). Points are stored row by
row from the top, each row left to right. The point at rest is (X + dx, Y + dy). Between points the offset is
bilinear, and outside the box it is held at the edge. The `face` key's lattices, wherever they are used, are first
averaged over their neighbours, across and then down, by a Gaussian whose standard deviation is 0.08 of the box, cut
at three deviations: the fit along the jaw leaves small bumps that would show in the line of the chin. The average takes over
down the box, from none at half its height to all of it at 0.8 (`3t² − 2t³` between). Past an edge
the offsets are taken as twice the edge's less the one as far inside, so a key that only moves or stretches the face
is used as it is. In `plus` and `minus` a dx is not averaged where that would draw the cheek in from the near ear (a
smaller dx in the left half of `plus`, a larger one in the right half of `minus`): there the average is given up, all of
it from that edge to a quarter of the box's width and down to 0.7 of its height, none from half its width or 0.9 of its
height on, by the same easing. The player inverts the lattice to find, for each rest vertex,
where it lies in the turned drawing.

A turn between rest and the full turn mixes the two linearly by the turn's share (−1…1). Partly
turned and partly nodded, it is mixed bilinearly from rest, the turn, the nod, and the two at once (added or composed,
above). For the head, the full turn is `headYaw = ±1`, which for keyed heads the player takes as 0.52
radians (about 30°). For the body, the full turn is 20° of torso yaw.

**Head families** (`turnKeyformFamily` in `src/head/turnKeyforms.ts`, applied to resolved layers):

| Family | Layers |
|---|---|
| `neck`, `neckwear` | layers of that role, in either group |
| `back-hair`, `front-hair`, `headwear`, `ears`, `earwear` | head layers of that role |
| `front-hair:N` | a head layer named exactly `front-hair-N` (N digits). Falls back to `front-hair`. |
| `nose` | role `nose` |
| `brow:L`, `brow:R` | role `eyebrow` with that side. A brow without a side uses `face`. |
| `eye:L`, `eye:R` | a sided head layer whose role contains `eye`, `iris`, `irides` or `lovestruck-heart` |
| `iris:L`, `iris:R` | a sided head layer whose role contains `iris`, `irides` or `lovestruck-heart`. Falls back to `eye:<side>`. |
| `mouth` | a head layer whose role contains `mouth` or `drool`. Applied as a move and a stretch only, without shear. |
| `face` | every other head layer, and a mouth, nose or brow without a key of its own |

A key for `earwear` or `headwear` is ignored for a layer of which less than half the vertices lie inside its `plus` or
`minus` box.

**Body families** (`bodyTurnKeyFamily` in `src/body/bodyTurnKeyforms.ts`, body layers only):

| Family | Layers |
|---|---|
| `topwear` | role `topwear`, `collar-front`, `collar-back`, and `handwear` without a side |
| `arm:L`, `arm:R` | role `handwear` with that side. Blended into `topwear` at the shoulder seam. |
| `legwear:L`, `legwear:R`, `footwear:L`, `footwear:R` | sided legs and shoes. Fall back to `legwear` and `footwear`. |
| `thigh:L`, `thigh:R` | on a standing figure, bound for a sided `legwear` layer in preference to `legwear:<side>` |
| `neck`, `bottomwear`, `legwear`, `footwear` | layers of that role |

On a standing figure, only the families whose names start with `thigh`, `shin`, `legwear` or `footwear` are used.
Its trunk, sleeves, neck and head turn on the torso's cylinder. A standing figure's legs turn from their soles and do
not use their keys' offsets. Their keys' presence still matters, because it is what makes the head turn with the body.

Families with other names are valid and ignored, but for a piece's own key in version 9: a family of either record
named by a piece id (§5.14.1) is that piece's key, used as §5.14.5 says.

### 5.9 `enhancement`

A record of what generated drawings the rig was enhanced with when imported. It is not read by the player.

| Field | Type | Required | Meaning |
|---|---|---|---|
| `turn` | boolean | yes | Turn keys were fitted to generated turned drawings |
| `expressions` | boolean | yes | Expressions were redrawn by an image model |
| `body` | boolean | no | A standing figure's body turn keys were fitted to generated drawings |
| `arms` | boolean | no | Gesture arms were drawn by an image model |

### 5.10 `partProfile`

The parts that move on their own, such as an earring, a charm, a skirt or a ribbon, each as a rigger would give it a
bone and a swing.

| Field | Type | Rule |
|---|---|---|
| `version` | number | exactly `1` |
| `source` | string | `"ai-vision"` or `"none"`; in version 9 also `"human"`, a person changed the parts |
| `parts` | array | at most 64 parts |

**Part** (canvas pixels):

| Field | Type | Rule | Meaning |
|---|---|---|---|
| `name` | string | text(512) | |
| `layer` | string or `null` | `null` or text(512) | The name of the layer it is drawn in. `null` when none fits. |
| `separate` | boolean | | That layer is the part alone |
| `box` | [x0, y0, x1, y1] | 4 coordinates | The part's bounds. The validator does not check the order of the corners. |
| `anchor` | [x, y] | 2 coordinates | Where it is fixed and hangs from |
| `bone` | string | text(64) | The bone that carries it. The player recognises `head`, `hips`, `waist`, `thighL`, `thighR`, `shinL`, `shinR`, `footL` and `footR`. Any other name hangs from the chest. |
| `motion` | string | `"rigid"`, `"sway"`, `"dangle"` or `"flutter"` | How it moves |
| `material` | string | text(64) | What it is made of |
| `stiffness` | number | share | 0 limp … 1 stiff |
| `weight` | number | share | 0 very light … 1 heavy |
| `chains` | array | optional; 1 to 8 chains, each a record whose `joints` is an array of 2 to 16 `[x, y]`, every number within ±16384 | The chains of joints it swings by, each from its root to its tip, in place of those the player works out (§5.10.2) |

A part that is not `separate`, has `motion: "dangle"`, and is small relative to the canvas, is cut out of the layer it
shares and meshed as a piece of its own (`src/clothes/partSplit.ts`). Such pieces count toward the mesh limits
(§5.12).

#### 5.10.1 A garment's pieces

A piece split out of a garment (§5.14) that has a part of its own (`separate`, its `layer` the piece's layer, a
`motion` other than `"rigid"`) swings by what it is (`src/clothes/piecePhysics.ts`):

| Kind | What it is | How it swings |
|---|---|---|
| bow | a bow, a ribbon, a knot | The knot stays where it is tied. Each loop and each tail is a chain of its own; a loop, held at both ends, turns half as far as a tail. |
| collar | a collar | Four short chains from the neckline, the two fronts and the two lapels on the shoulders. The part by the neck stays; the points lag a little. |
| skirt | a skirt | Five chains side by side from waist to hem, each point between the two nearest: the hem sways across as one, the waist stays. |
| panel | an open garment's front, a hanging sleeve, a cape, a coat's tail; anything else | One chain down from its top edge, stiff across, the lower part moving most. |
| rope | a tassel, a cord, a fringe, a chain | A soft chain from its anchor, bending all along. |
| pendant | a charm, a gem | A rigid pendulum on its anchor. |

The kind is told from words in, in this order, the slug of the piece's id (§5.14.1), the piece's `label`, the part's
`name`; the first that has a word of a kind names it (`KIND_WORDS`; a slug `sailor-bow` is a bow, `pleated-skirt` a
skirt, `cardigan-front` a panel). With no such word: a part that `"dangle"`s is a rope when its drawing is more than
2.5 times as tall as wide, else a pendant; one that `"flutter"`s is a bow when wider than 0.6 of its height, else a
rope; any other is a panel. A writer that wants a kind names the piece for it.

The part's `anchor` is where a rope or a pendant hangs from and where a bow is tied; `material`, `stiffness` and
`weight` set how fast it springs back, how far it may turn and how much it hangs (a word of a known cloth, metal or
stone in `material`, else the kind's own; stiffer springs back faster and turns less, heavier hangs more and settles
sooner). Whatever its `bone`, the piece is carried by its garment's surface, on a bust as on a standing figure; `bone`
only tells a bow on the chest from one lower down (below).

Each chain's root rides where the garment's own deformation carries it. Its other joints are springs toward where the
garment would carry them, pushed the other way as the body speeds up and on past as it stops, each softer than the one
before it, so a tail bends as it swings. A joint may turn only so far from where it is carried, and gives out softly
toward that. The air that moves the hair (`hairWind`) moves the pieces too, more toward their ends. Cloth is moved
with its chain without turning, so a hem stays level; a pendant turns as one. With `physics` off nothing swings.

Once the garment is still, a piece swings out past where it rests once, and is braked on its way back
(`src/clothes/restBrake.ts`): sprung harder and nearly critically damped until it is at rest or the garment moves again.
While the garment moves it is not braked, unless it moves less than a quarter as fast as it did in the last second or so:
a slow move that starts right after a quick one stops finds the brake still on, for 1.2 seconds at most. An earring, and a charm that does not hang from the
hair or from a head ornament, is braked the same way. A bow is braked when it is tied at least 0.45 face heights below
the chin (`anchors.face`) and its `bone` is not one of the hips, the waist, an arm or a leg; one at the throat or on
the waist rings out.

#### 5.10.2 Chains of its own

A `separate` part with `chains` swings by them, whatever its `motion` (a `"rigid"` one too), when its layer is

- a piece split out of a garment (§5.10.1), or
- worn or held: a layer that rides what it is on whole (`isAnime25DRigidAttachment`: headwear, eyewear, neckwear, earwear, a
  thing held) and has no `fade` and no `phys`.

On any other layer (hair, the face, a garment not split) `chains` is checked and does nothing. Of several such parts of
one layer the first with `chains` is taken. A player released before `chains` reads the package and swings the part its own way, so the
version stays as it is.

The first joint of a chain is its root: it does not swing. What is worn then no longer swings whole as a pendulum
(an earring, a charm, what hangs from a head ornament): it goes where its host carries it, turned by its own turn keys,
and bends from there by its chains. What is worn on it goes with it.

How it swings is still by what it is: the kind is told as in §5.10.1, a layer with no `piece` by its name after the
`:`, and `material`, `stiffness` and `weight` say how fast and how far. A bow's chain that goes out to a side turns half
as far as one that hangs. A pendant with one chain of two joints turns as one, rigid; with any other chains it is a rope.
Lengths are taken along the chain, however it winds. `anchor` does not move the chains.

Each vertex goes with its nearest place on the nearest chain. Inside a bend it goes partly with each segment about as
near, and between two chains partly with each, so the cloth does not part. What lies beside a root or past it is held with it. (A chain that
doubles back close beside itself, or two drawn over one another, asks two ways of the same cloth: thrown hard, some of
it folds there.) A worn layer given chains is meshed with at least 16 cells along its longer side.

A pair drawn in one layer that the player draws as two halves gives each half the chains whose joints lie, on average, on
its side. A piece the player cuts out of a layer itself (§5.10) takes no chains.

### 5.11 `figureStance`

Optional. `"ground"` or `"float"`. When absent, `"ground"` applies. It is read only for a standing figure.

- `"ground"`: the figure stands on its soles.
- `"float"`: the figure floats. The upper body leads, and the legs hang and swing from the hips.

### 5.12 Package-wide limits

| Limit | Rule |
|---|---|
| Layers | 1 ≤ `layers.length` ≤ 128 (`contracts/merope_rig_contract.json`, `limits.maxParts`) |
| Atlas cuts | Σ over layers of `atlas.w · atlas.h` ≤ 4. The atlas may be cut out at most four times over. The import tool lays each layer in a place of its own, so its sum stays under 1. In version 9 the masks (§5.14.4) count with the layers' cuts. |
| Gesture-arm ground | Σ over layers of the bounding-box area of all points of `armVariant.model.ground`, where the area of one layer's rings is `(max x − min x + 1) · (max y − min y + 1)`. Must be ≤ 2 · 4096² = 33 554 432. |
| Mesh vertices per layer | ≤ 65 535 |
| Mesh vertices in total | ≤ 8 · 65 535 = 524 280 |

**Mesh limits.** The player meshes each layer as a grid. It uses 16-bit vertex indices, "the last of which means a new
strip". The rig contract's own vertex limits are for the manifest's parts, which are not drawn, and do not apply here.

**Garments.** A layer of role `topwear` or `bottomwear` is drawn on a mesh laid along what is drawn in it rather than on
its grid (`src/mesh/garmentMesh.ts`): a ring of points round its outline, a second ring just inside the outline's
drawn line where one can be told, and points inside as far apart as its grid's cells, joined into triangles that are
kept where they lie on the drawing. Drawn pixels left out (a thin part, the edge of a narrow gap) get points of their
own, three rounds of them, and a pixel still left out after those is laid as a square of its own. A hem, a lapel or a
ribbon's edge then bends along its own line, not as the straight pieces the cells would cut it into. The layer keeps its
grid as well, deformed with it and not drawn, for what rides it (a sleeve, an accessory, the edge a bust is cut at) to
find its place on. A garment keeps its grid alone when its drawing cannot be meshed so (nothing drawn; more than 6 000
points; with its grid, more than 65 535), when other lines are laid through its grid (a collar's contact), when it has
strands, when it is a piece the player cut out of a layer itself (§5.10), and once the figure's garments together could
come to more than 65 535 vertices along their drawings. These vertices are over what the validator counts below, and
bounded by that last rule.

The validator computes the most vertices each layer's mesh can come to (`layerMeshVertexBound` in
`src/mesh/layerGrid.ts`). For each hanging piece that may be cut out (§5.10), it takes the finest mesh among the
layers the piece may be cut from. It requires each mesh to be ≤ 65 535 vertices and the running total to be ≤
524 280. The comment on `playbackMeshesFit` says:

> The meshes the runtime would build, the hanging pieces it may cut out among them: each within what its indices
> reach (past that they wrap round), and all of them within memory.

A layer's grid depends on its resolved role and group, `fade`, `phys`, `w` and `h`, the face's width, the canvas
width, the shell's face profile, whether the package is a standing figure, and whether it has `turnKeyforms`. For example, head-surface layers are
meshed in cells of about 3% of the face's width, and eye layers more finely. A head layer much larger than the face is
therefore the usual way to exceed the limit.

A writer cannot easily precompute this bound without the reference mesher. A writer should keep layers within the
import tool's bounds: a document at most 4096 a side, and layers no larger than they need to be, especially head
layers relative to the face. It should then check the result with the reference validator (`isAnime25DPlayback`).

---

### 5.13 `editRecord` and `editBase`

Optional, together; not read by the player, not checked by the validator. Written by the program that applies edit
records (docs/edit-record.md) to a package it made: `editRecord` is the record it applied, `editBase` the id (§1.3) of
the package it applied it to. A host building the same portrait's figure again applies `editRecord` to the new
package; an editor shows the record and saves a changed one onto `editBase`.

### 5.14 Pieces (version 9)

A figure **split into pieces** has its clothes and accessories each in layers of their own: a cardigan, the shirt
under it, a bow, a brooch, each of a pair of earrings. The layers keep their roles (a cardigan's layers are of role
`topwear`), so a reader that does not know pieces draws the figure as it did before it was split; version 9 says which
piece each layer is of, and holds a table of the pieces. Validated by `isAnime25DPlayback` for a version 9 package
(`src/package/pieces.ts`); version 7 and 8 do not define these fields (§3.4 says how they are carried).

#### 5.14.1 Piece ids

A **piece id** is

- a **class** alone: `headwear`, `eyewear`, `earwear`, `neckwear`, `topwear`, `bottomwear`, `handwear`, `legwear`,
  `footwear`, `objects` (the roles of what is worn or held, §5.3.1), or `skin`. A class alone is the piece of every
  layer of that role that names no other: an outfit not split, or what was left of a role unsplit;
- or a class, `:`, a **slug**, and for one of a pair `@l` or `@r`: the side of the picture it is on (§2.2). The slug is
  `[a-z0-9]+(-[a-z0-9]+)*`, at most 32 characters. Its last segment is neither all digits nor `l`, `r`, `left`,
  `right`, `top`, `bottom`, `lining` or `copy` (suffixes the role resolution strips, §5.3.1). A second piece of one kind
  takes `-b`, `-c`, not `-2`.

Examples: `topwear:cardigan`, `topwear:bow`, `headwear:clip-star`, `earwear:birdcage@l`, `skin`. Everything in an id is
lower case. `skin` is skin a garment's layer was drawn over (a neckline, a bare waist), taken out of the garment as a
piece of its own.

Exported as `pieceClass(id)` (its class, or `null` for a string that is not a piece id) and `pieceSide(id)`
(`./internals`).

#### 5.14.2 Layer fields

| Field | Type | Rule | Meaning |
|---|---|---|---|
| `piece` | string | a piece id | The piece the layer is of. Absent, the layer is of its role's class (or, for a role that is not a class, of no piece). |
| `pieces` | array | at most 128 piece ids | Pieces the layer holds part of besides its own: the sleeve of a cardigan in an arm's `handwear` or `arm-variant` layer, a bracelet on a hand. |
| `pieceRegions` | array | at most 128 regions | Where each of those is in the layer. |

A **region** is a record: `piece`, a piece id that `pieces` lists; `mask`, a mask (§5.14.4) over this layer.

A piece's layers are the layers whose `piece` is its id. A piece of several layers names them with its id as it is, a
`.` and a name of the part (`topwear:cardigan.front`, `earwear:birdcage@l.chain`); a lining ends in `-lining`. A
reader goes by `piece`, not by the name, but for a `mount` naming a piece (§5.3.7), which is read by name.
A layer may name a piece the table does not list, or the package may have no table; such a piece is played with no
host, its family's key and no motion (§5.14.5).

#### 5.14.3 The table: `pieces`

Optional. A record:

| Field | Type | Rule |
|---|---|---|
| `version` | number | exactly `1` |
| `pieces` | array | at most 128 pieces, each id once |

A **piece**:

| Field | Type | Required | Rule | Meaning |
|---|---|---|---|---|
| `id` | string | yes | a piece id, not used by another piece | |
| `label` | string | yes | text(64) | The name people see |
| `kind` | string | yes | `"garment"`, `"accessory"`, or `"body"` exactly when its class is `skin` | A garment is worn on the body; an accessory on the body or on a piece |
| `side` | `"L"`, `"R"` or `null` | when its id names a side | the side its id names; `null` or absent when it names none | |
| `host` | string or `null` | no | one of `front-hair`, `back-hair`, `face`, `ears@l`, `ears@r`, `neck`, `torso`, `waist`, `handwear@l`, `handwear@r`, `legwear@l`, `legwear@r`, `footwear@l`, `footwear@r` (as §5.3.7 reads them), or a piece id other than its own | What it is worn on. `null` or absent for a garment worn on the body itself. |
| `over` | array | no | at most 128 piece ids, not its own | The pieces it lies directly over. The drawing order is still the layers' (§5.2). |
| `hiddenComplete` | boolean | no | | Taking off what lies over it leaves no hole in it: what was hidden under those is drawn. Absent, it is not known to be. |
| `follow` | string | no | `"own"`, `"host"` or `"family"` | How it turns with the head (§5.14.5). Absent is `"family"`. |
| `motion` | record or `null` | no | | How it moves on its own: a part's `motion`, `anchor`, `bone`, `material`, `stiffness` and `weight`, with their rules (§5.10). `null` or absent, it does not. |
| `source` | string | yes | `"ai-vision"`, `"human"` or `"none"` | Where it comes from: found in the picture, added by a person, or neither |
| `humanFields` | array | no | each of `label`, `kind`, `host`, `over`, `hiddenComplete`, `follow`, `motion`, `accents` at most once | The fields a person set by hand. Finding the pieces again keeps them. |
| `mergedFrom` | array | no | at most 128 piece ids | Pieces joined into this one when the figure was split again |
| `accents` | array | no | at most 128 accents | Parts of it in a colour of their own |

An **accent** is a record: `label`, text(64); `layer`, text(512), the name of one of the piece's layers; `mask`, a mask
(§5.14.4) over that layer. It marks the pixels of the layer that are not of the piece's own colour: a button, a print,
lace, skin left in a garment's layer, a fringe of another piece. An editor recolouring the piece leaves them alone or
recolours them apart.

The validator checks the rules in the tables. It does not check that a layer, a host or an `over` names something the
package holds: an edit that takes a piece off may leave a name to nothing, which a reader ignores.

#### 5.14.4 Masks

A **mask** is a cut of the atlas, with the fields and rules of a layer's `atlas` (§5.3.3), stretched over the canvas
rectangle of the layer it is over as that layer's own cut is, read at the nearest atlas pixel. A pixel of the layer
is inside the mask when the mask's alpha there is at least 128 of 255; its colour is not read. A mask is never drawn.
The masks count toward the atlas cuts (§5.12).

A mask's pixels are its own: no layer's cut and no other mask lies over them (the validator does not check it). A writer that grows, moves or repacks
the atlas moves and rewrites the masks with the layers' cuts, and does not draw a new picture over a mask.

#### 5.14.5 How a reader plays them

- **What the body wears.** The layers of role `topwear` are worn on the body itself, whatever their pieces: the
  garments, an accessory split out of a garment's layer (a bow), and `skin`, which keeps the role of the layer it was
  taken out of. Drawn together they are what one `topwear` layer was before the figure was split. A reader deforms
  them as one: one surface, turned, bent and pinned as a single `topwear` layer is, each layer drawn on it with its own
  picture, so that none parts from another at rest or moving. The layers of role `bottomwear` are deformed as one in
  the same way, as a single `bottomwear` layer is. The surface takes its role's keys (§5.8); a layer on it takes no key of its
  piece's own, whatever its `follow`. A piece that moves on its own (Motion, below) then swings from where the surface
  carries it; at rest it lies where the surface does.
- **Hosts.** A layer of a piece whose `follow` is `"host"` and whose `host` is not null is played as a layer whose
  `mount` (§5.3.7) is the piece's `host`, where §5.3.7 reads a `mount` on a layer of its kind; the layer's own `mount`,
  where it has one, comes first. On a layer §5.3.7 reads no `mount` on (a garment's), and for a piece with no host, it
  is played as `"family"`.
- **Turn keys.** A layer of a piece whose `follow` is `"own"` takes the key named by the piece's id: from
  `turnKeyforms` for a head layer, from `bodyTurnKeyforms` for a body layer (on a standing figure, only where §5.8 lets
  a body layer take a key at all); where there is none of that name, its family's key (§5.8). A layer with a `mount`
  §5.3.7 reads takes no key of its own, whatever its piece's `follow`. `"family"` takes its family's key, as in every
  version.
- **Motion.** The player moves parts by `partProfile` (§5.10), as in every version; it does not read a piece's
  `motion`. A writer that gives a piece a `motion` writes the same in a part of `partProfile` too, `layer` the piece's
  first layer and `separate` true. A layer of role `topwear` or `bottomwear` whose `piece` is not a class alone, with
  such a part whose `motion` is not `"rigid"`, swings as the kind of thing it is (§5.10.1).
- **Not cut again.** A layer whose `piece` is not a class alone is a piece already: the player does not cut parts out
  of it (§5.10).
- `over`, `hiddenComplete`, `source`, `humanFields`, `mergedFrom`, `accents`, `pieces` and `pieceRegions` are for the
  tools that edit a figure; the player does not read them. It reads a `label` only for the kind of thing a piece is, where
  its id does not say (§5.10.1).

### 5.15 `drawing` (version 10)

Optional. How layers are drawn beyond their array order: which change places as the head turns, and which are cut to
others. Without it, and in every earlier version, layers are drawn as §5.2 says, whole.

| Field | Type | Required | Rule |
|---|---|---|---|
| `version` | number | yes | 1 |
| `switches` | array | no | at most 128 (§5.15.1) |
| `clips` | array | no | at most 128 (§5.15.2) |
| `ownFace` | record | no | the figure's own eyes and mouth (§5.15.3) |

Layers are named by their `name`. A name stands for every layer that has it, and for the pieces the player cuts out of
those layers itself (§5.10); each must be a layer of the package. A list of names holds 1 to 128.

A player that does not read version 10 refuses the package (§3.2); it does not draw it in its array order. A writer
keeps the array order right for the head at rest all the same: that is what every other version of the package shows.

A `drawing`, a switch or a clip with a field that is not listed here is refused with its package: what a reader left
out would be drawn wrong, not merely less well. A field added here later is added to every reader's list.

#### 5.15.1 Switches

A switch draws its layers in another place in the stack while the head is turned past an angle: a bow on the side of
the head goes behind the hair as that side turns away.

| Field | Type | Required | Rule |
|---|---|---|---|
| `layers` | array of string | yes | what moves |
| `axis` | string | yes | `"headYaw"` or `"headPitch"` |
| `past` | number | yes | [−1, 1] |
| `back` | number | yes | [−1, 1], at least 0.02 from `past` |
| `under` | string | one of the two | not one of `layers` |
| `over` | string | one of the two | not one of `layers` |
| `seconds` | number | no | [0, 2]; 0.3 when absent |

- The axis is read as the stage draws the frame, after the motion envelope and the pose's own inertia: the same value
  that picks the turn keyforms (§5.8), ±1 the full turn.
- **When.** With `past` > `back`, the switch turns on when the value is ≥ `past` and off when it is ≤ `back`. With
  `past` < `back`, on when it is ≤ `past` and off when it is ≥ `back`. Between the two it stays as it is, so a head that
  sways there does not flicker. A figure drawn for the first time between the two is off.
- **Where.** On, its layers are drawn directly before the first layer named `under`, or directly after the last one
  named `over`, by those layers' places in the array (whether or not another switch has moved them). They keep their
  order among themselves.
- **How.** The switch has a share, 0 off to 1 on, which runs from one to the other at a constant rate over `seconds` of
  the figure's own time, and turns round where it is when the head turns back. The first frame drawn of a package has
  it at 0 or 1 at once. While the share `s` is between, each of its layers is drawn in both places: in the new one at
  `min(1, 2s)` of its opacity, in its own at `min(1, 2 − 2s)`. So one of the two is always whole: where nothing lies
  between them the layer is never seen through, and where something does, it fades from over it to under it. With
  `seconds` 0 it changes at once; use that where the layers do not lie over what they pass, or are hidden there.
- What the player draws again over a modelled arm (§5.3.6), the hair and what else the array has in front of the arm,
  keeps to it: a moved layer is drawn again, in its new place, when the layer it is moved to is one of those. Moved to
  any other (the top behind the arm, but also the arm's own layer, or an eye), it is not drawn over the arm; so to bring
  a layer in front of a raised arm, name one that is drawn again.
- Do not move a layer that is worn on a modelled arm: it is drawn with the arm while that is raised, and what it is
  moved to is not, so it would not be seen until the arm is down.
- A brow showing through the front hair is drawn right after the uppermost front hair, wherever a switch has
  taken that: do not move front hair past something that is to cover the brow.
- A layer in several switches (one for each side of the turn) is drawn in the place of each that is on, and in its own
  at the least any of them leaves it.

#### 5.15.2 Clips

A clip draws its layers only where others are, only where others are not, or both: a blush inside the face and outside
the hair over it, teeth inside the mouth.

| Field | Type | Required | Rule |
|---|---|---|---|
| `layers` | array of string | yes | what is cut. A layer is in one clip at most, and is not an eye's iris (`irides…`, `iris-silly`, `lovestruck-heart`), which is cut to its eye white already. |
| `inside` | array of string | one or both | not one of the clip's `layers` |
| `outside` | array of string | one or both | not one of the clip's `layers` |

A clip with any other field is refused with its package (§5.15).

- Each pixel of its layers is multiplied by `I · (1 − O)`. `I` is how much of the pixel the layers of `inside` cover
  together (1 without `inside`), `O` how much those of `outside` do (0 without). Several cover `1 − Π(1 − aᵢ)`, `aᵢ` the
  alpha of each one's drawing there, as it lies this frame. So the cut edge is as soft as the drawing's own.
- A mask is its layers' drawing alone: whatever their opacity (a mouth fading in cuts its teeth to its whole shape, and
  they fade by their own `fade`), whether they are covered, and whether they are cut themselves.
  A layer part way through a switch counts once.
- A brow showing through the front hair (§5.15.1) is not cut by its own clip where it is drawn again there: it is kept
  to the face's skin instead. In its own place it is cut like any other layer.
- The mask has one texel for each pixel of the drawing buffer, whatever part of it the layers take up.

#### 5.15.3 The figure's own eyes and mouth

Without this a blink is the open eye pressed flat and changed for another drawing, and a mouth opens by changing one
drawing for the next. `ownFace` says along which lines this figure's lids and lips were drawn, open, shut, smiling and
speaking, so that the player can carry her own lash and her own lips from one to the other.

| Field | Type | Required | Rule |
|---|---|---|---|
| `version` | number | yes | `1` |
| `eyes` | record | no | `L` and `R`, each optional, each an eye |
| `mouth` | record | no | a mouth |

A **line** is `{ "x0", "x1", "y" }`: canvas pixels, `x1` at least 1 more than `x0`, `y` 2 to 65 values at even steps
from `x0` to `x1`, straight between them. Every name below is a layer's of the package, once in all of `ownFace`; where
several layers have one name, it stands for all of them, and each has to have the `fade` and `side` asked for.

Nothing else may be left of what `ownFace` draws: with an eye here, no other layer has `fade` `eyeClose` and that `side` or none;
with a mouth here, none has `mouthClose`, `mouthOpen`, `mouthWide`, `mouthRound` or `mouthNarrow`. Nor has any record here a
field that is not listed (§5.15). A package that breaks a rule of this section is refused whole, as one that breaks any
other of `drawing`'s.

An **eye**:

| Field | Rule | What it is |
|---|---|---|
| `lash`, `white` | 1 to 8 names each; `fade` `eyeOpen`, `side` the eye's | the lashes, upper and lower; the eye white |
| `smile` | 1 to 8 names; `fade` `eyeClose`, `side` the eye's | the eye shut in a smile |
| `shut` | the same; optional | the eye shut at rest. Without it `smile` is laid along both lines |
| `open` | line | the under edge of the upper lash, open as drawn |
| `shutLine`, `smileLine` | line | the under edge of the shut eye's line, at rest and smiling. `smileLine` is where `smile` is drawn |
| `lower` | line | the under edge of the white |
| `lashWidth`, `lineWidth` | 0.1 to 8192 | how thick the lash and the line of `smile` are drawn, px |

A **mouth**:

| Field | Rule | What it is |
|---|---|---|
| `closed` | 1 to 8 names, `fade` `mouthClose` | the closed mouth |
| `rest` | line | the line it is drawn along |
| `fill`, `line`, `tongue`, `teeth` | a name each, `fade` `mouthOpen` | one mouth, drawn open on "ah", in four flats: its inside, its outline, the tongue, the upper teeth |
| `lineWidth` | 0.1 to 8192 | how thick the outline is, px |
| `ah`, `ee` | `{ "x0", "x1", "upper", "lower", "teeth", "tongue" }` | the outer edges of the lips on each vowel, as a line's `y` (3 to 65 values, as many in both, `upper` nowhere under `lower`); how far the teeth come down from the upper lip and the tongue up from the lower one, as shares [0, 1] of the greatest height. `ah` is where the four flats are drawn |
| `talk` | `open`, `wide`, `round`, `narrow`, each `[width, height]`, 1 to 8192 | how large each shape is when she speaks with it fully open, px |

The tongue and the teeth are drawn on past the lips, so each must be in a clip of the package (§5.15.2) whose `inside` is
`fill` alone. The array order is `fill`, `tongue`, `teeth`, `line`.

**The eye.** The lid opens it by `g` (below), 1 as drawn and 0 shut.
The upper lid is the line between the shut one (itself between `shutLine` and `smileLine` by `eyeSmile`) and `open`, by
`g`. Every layer goes by its place along its own line and its height over it, and keeps its thickness where the line is
steeper or flatter. The white lies between the upper lid and the lower one, and none of it shows over the lash; the iris
is not pressed flat, it is cut by the white. What the lash has under the upper lid keeps its share of the way between
the two, so the ink of the outer corner folds up with the lids. Closing, the lower lid comes up some way to meet the
upper one. Under `g` 0.27 the lash is drawn together to the line's own thickness;
`smile` (or `shut`) comes in over it from 0.30 to 0.16, and the lash goes from 0.16 to 0.02. Smiling, the lower lid comes
up as an arch, `smileLine`'s own. A blink and a smile are the one motion to two lines.

With `h` the eye anchor's height, `s` `eyeSmile`, `w` `eyeWide`, `u` −1…1 across the eye, `arch = 1 − 0.55 (u / 1.25)²`:

| What | By |
|---|---|
| `g` | `1 − 0.85 (1 − lid)`, times a step from 0 at `lid = 0.05 + 0.45 eyeEase` to 1 at 0.35 (or 0.08 further on, whichever is higher) |
| the open upper lid | `h · arch · (0.08 s − 0.2 w)` down |
| the lower lid, eyes wide | `0.06 h · arch · w` down |
| the lower lid, closing | up by `0.7 · arch · (1 − g)(1 − s)` of what lies between `lower` and `shutLine` at the middle |
| the smile's arch at `g` 1 | its middle 0.64 `h` under the anchor's top at `s` 1, and 0.8 `h` lower at `s` 0; the lids run into each other over 0.06 `h` |
| the lids' ends | from the shut line's to `open`'s by `1 − (1 − g)²` |
| the lash drawn together | from `g` 0.27 to 0.14 |
| the white closed by the lash | under `g` 0.22 |
| the outer corner, whose ink closes with the lids | where they are nearer than 0.5 `h` |

These steps are smooth (`3t² − 2t³`).

**The mouth.** It is worked out upright, along the drawn face's own axes, and turned with them: by the angle of the line
through the two irises, as the other mouths are (0 under 0.5°, at most 20°), about the middle of `rest`. `ah` and `ee` are
first freed of the slope they were drawn at (the straight line nearest the middle between their lips), as a slant. So a
mouth on a face drawn tilted keeps the face's tilt, shut, speaking, round, crying or smiling. The `talk` sizes are along
those axes too. The jaw's own drop goes straight down the canvas.

Its lips are `rest` when shut and otherwise lines of `ah` and `ee` mixed, at the size `talk` has for the
shape: open is `ah`, wide is `ee`, narrow mostly `ee`, round an oval. Both vowels are drawn smiling, and the corners are
up as drawn only as far as the face smiles (`lipCurve` or `eyeSmile`, in full from 0.5): with a still face they lie
near the middle of the opening's height (0.33 of it down for open, 0.42 wide, 0.5 round, 0.45 narrow), and a crying
mouth's at the bottom of it (0.92). A mouth at the size it is drawn at
(below) has its corners as drawn too. The teeth show only in the open and
the wide shape (and a maniac's), once the lips are some ten widths of the outline apart. It opens to the size it is drawn at only with
`jaw` past 0.6 together with `eyeSmile` past 0.55 or `eyeWide` past 0.2: a laugh, a start. However loud she speaks with
a still face it does not. The closed drawing goes with the lips and keeps its
own wobbles. The outline keeps its thickness; the teeth hang from the upper lip, the tongue lies on the
lower one. Without layers of their own for them, a maniac's and a crying mouth are made of the same lines. Another
drawing of the mouth, or by it (`mouthManiac`, `mouthSilly`, `lovestruckDrool`), is placed and sized by the shapes'
`talk` sizes, and in a laugh by the lips, not by the box of the four flats.

| What | By |
|---|---|
| the shares of `ee` | open 0, wide 1, round 0, narrow 0.7, maniac's 0.45, crying 0.35 |
| the shares of an oval | round 0.85, narrow 0.2 |
| a still lip | falls to the corner as the 2.5th power of the way out |
| the size of a maniac's | 1.25 `wide`'s width, at most 1.1 of the wider vowel's; 1.8 `open`'s height, at most `ah`'s |
| the size of a crying one | 0.95 `wide`'s width, 1.05 `open`'s height |
| a round one in a laugh | 0.62 of `ah`'s width, 0.95 of its height |
| the corners reach their width | `open`'s by 0.625 of the opening; `wide`'s, `round`'s and `narrow`'s by 0.12 |
| the closed drawing goes, the four flats come | from 0.19 to 0.35 of the opening; from 0.02 to 0.18 |
| the closed line leaves its own wobbles for its plain curve | over 0.12 of the opening |
| the teeth come in | while the lips are 7 to 14 `lineWidth`s apart, and are then no less than 2.6 of them deep |
| the teeth with a still face | 0.55 of a smile's, 0.6 less again at the corners |

**The turned head.** The keyforms (§5.8) say where an eye's lash and white go and how wide they are there. What is in it
is the player's. Turned fully away, an iris stays upright; it is as wide to its white as it is drawn, or as its own key
has it if that is wider, and never wider than drawn; it is as high as its key has it, within 0.85 to 1.03; and what
white is left lies either side of it in the shares it is drawn with. Its highlight goes along and keeps its size; the
lash's outer end is up to 0.45 thicker. The near eye's shut line takes the key of the lash it is changed for. The far
one's is carried whole, so that it is one arc however the open eye is folded there: across, by the white's key at the
two ends of `lower`, the inner end's move and the narrowing between them, so that the line is as wide to its eye, and as
far past the inner corner, as drawn; down, by the eye's key where the line lies, as a move and a lean alone. Its outer
end is up to 0.2 thicker; its lash and white come to that as `g` falls from 1 to 0.30. The four flats of a mouth take
one key between them, a move and a stretch, and the stretch is of the lips as they are this frame, not of the drawing.

A layer `ownFace` names is moved by this and by none of the eye and mouth rules of §5.3.2; the expressions that change
an eye or a mouth for another drawing (dizzy, squeezed, silly, crying) change these for it too.

### 5.16 `madeFrom`: what the figure was converted from

Optional, in every version; not read by the player, not checked by the validator. Written by a program that makes a
package out of a character in another format: whose work the character is and on what terms, so that this goes where the
package goes. The character is named here only. It is not added to the identity's credits (§4), which name what the
package is made with and which version 7 cannot add to.

| Field | Type | Required | Meaning |
|---|---|---|---|
| `format` | string | yes | The format converted from: the extension of its files, in lower-case ASCII, without the dot. At most 64 characters. |
| `name` | string | no | The character's name |
| `author` | record | no | `name` (string, required; several authors in one line) and `url` (string, optional) |
| `license` | record | no | `id` (string: an SPDX identifier where there is one), `url` (string) and `text` (string: what the source itself says of its terms), each optional, at least one present |
| `watermark` | record | no | The mark the source asks to be shown with the character: `kind`, `text` and `center`, as below |
| `lost` | record | no | What the conversion left out, in the converting program's own fields. Any other program carries it and does not interpret it. |

`license.text` is at most 65536 UTF-16 code units, and every other string here but `format` and those in `lost` at most
512. Of terms longer than that, `text` holds the beginning and says at its end that it was cut.

`watermark.kind` is `"none"` (the source asks for no mark), `"text"` (the words of `text`, then required) or the name
the source format has for a mark of its own. With a mark of its own, `center` (boolean) says whether it is asked for
over the middle of the figure as well as beside it; absent, it is `true`. A host that does not know a `kind` treats the
figure as one that asks for a mark it cannot draw, never as `"none"`.

- A field the source says nothing about is left out: the writer makes none up. Where the source format itself says what
  leaving something out means, the writer writes that meaning out.
- The player draws no mark. A host that shows or passes on the figure sees to the mark and the terms itself, and does
  not take a missing `license` for permission.
- Anyone may have written a package. A host takes a field that is not of its type here for absent, shows the strings as
  plain text, with the whole of a shortened `license.text` still to be had, and makes a link of a `url` only when it is
  an `https:` one without a user name or password.
- A program that changes the package or writes it in another version (§3.4) carries the field unchanged.
- It speaks of the figure as a whole. It does not say that every layer is that character's, and a program that takes
  layers into another package does not bring their terms along by it, and sees to that itself.

## 6. Pose corrections

Pose corrections are authored residuals added to the head and hair at combinations of pose axes, for example a turn
together with a closed eye. They live at `shellProfile.poseCorrections`.

### 6.1 Structure

`poseCorrections` is an array of at most 16 **corrections**. Each correction is a record:

| Field | Type | Rule |
|---|---|---|
| `surface` | string | `"head"`, `"front-hair"` or `"back-hair"` (§5.7) |
| `at` | record | 2 or 3 axis entries (§6.2) |
| `patches` | array | 1 to 8 patches |

**Patch** (all values finite):

| Field | Rule | Unit |
|---|---|---|
| `x` | [−2, 2] | Brush centre, head radii |
| `y` | [−2, 2] | |
| `radiusX` | [0.1, 2] | Brush radii, head radii |
| `radiusY` | [0.1, 2] | |
| `dx` | [−0.25, 0.25] | Displacement at the centre, head radii (× `head.radiusX`) |
| `dy` | [−0.25, 0.25] | Displacement at the centre, head radii (× `head.radiusY`) |

### 6.2 Rules for `at`

`at` maps axis keys (§6.3) to target values. The rules are:

- It has 2 or 3 entries.
- At least one entry is a head axis (`headYaw` or `headPitch`; in version 7 `angleX` or `angleY`).
- Every value is finite and in [−1, 1].
- A head axis value has |value| ≥ 0.05. It may be negative.
- Every other axis value is ≥ 0.05. It is positive.
- Every key is an axis key **of the package's version**. A key of the other version, or any other key, makes the
  package invalid.
- One correction per **corner**. A corner is the surface together with the sign of each axis present. Two corrections
  with the same surface, the same set of axes and the same signs are invalid, even if their values differ.

A correction of higher order must contain only the residual left after the lower-order corrections. It must not
contain a second absolute pose.

### 6.3 Axis keys by version

| Axis (version 8) | Version 7 key | Driver field it reads (§9.4) | Driver range |
|---|---|---|---|
| `headYaw` | `angleX` | `headYaw` | [−1, 1]; + turns the head toward image right |
| `headPitch` | `angleY` | `headPitch` | [−1, 1]; + raises the face |
| `lidCloseL` | `eyeCloseL` | `1 − lidL` | `lidL` in [0, 1]; 1 open as drawn, 0 shut |
| `lidCloseR` | `eyeCloseR` | `1 − lidR` | `lidR` in [0, 1] |
| `jaw` | `mouthOpen` | `jaw` | [0, 1]; 0 shut, 1 fully open |

The keys map one to one, in this order. The driver ranges are those `sanitizeDriverPatch` clamps to
(`src/motion/driver.ts`).

### 6.4 Evaluation

**Weight.** For each correction and each frame:

```
weight = Π over the axes in `at` of  s(clamp(value / target, 0, 1))
s(t)   = t² · (3 − 2t)            (smoothstep)
```

Here `value` is the driver field of §6.3 and `target` is the axis's value in `at`. The weight is 1 at the corner and
beyond it, and 0 when any axis is at rest or on the other side.

**Brush.** For each vertex of each layer whose surface equals the correction's `surface`, the reference player:

1. normalises the vertex's **rest** position to head radii (§5.7.1), giving (x, y);
2. for each patch, computes `r = hypot((x − patch.x) / patch.radiusX, (y − patch.y) / patch.radiusY)`;
3. computes the kernel `k(r) = (1 − r)⁴ · (1 + 4r)` for r < 1, and 0 otherwise. This is a compact C² brush with zero
   value and zero slope at its edge;
4. sums over patches, overlaps included, the offset `(patch.dx · head.radiusX · k, patch.dy · head.radiusY · k)` in
   pixels.

Each frame the vertex moves by `weight × offset`. The offset is added **after the shell projection** (and after any
keyed turn) and **before the head's roll**. The shell's blend then mixes the whole corrected shell once.

Pose corrections apply only while `shellProfile.enabled` is true. They do not apply to rigid attachments: layers with
no `phys`, no fade other than `armVariant`, and role `neckwear`, `eyewear`, `earwear`, `headwear`, `wings`, `tail`,
`objects`, `arm-variant` or `unknown` (`isAnime25DRigidAttachment`).

---

## 7. Atlas image

- **Format.** A PNG image: 8-bit RGBA (colour type 6, bit depth 8), not interlaced, in the sRGB colour space (the
  import tool draws it on an sRGB canvas; no colour profile or gamma chunk is needed, and the player does not use one).
  It is the one image every layer's `atlas` rectangle cuts from (§5.3.3). The server stores only such PNGs, 256 to 8192
  pixels on each side. The reference player loads it through the browser's image decoder, so in practice it would draw
  any image the browser decodes, but the package format is the PNG above.
- **Orientation.** The image's first row is its top. Atlas `y` = 0 is the top edge and y grows downward. The player
  does not flip the image on upload.
- **Alpha.** The PNG holds straight (not premultiplied) alpha, as PNG defines. The player premultiplies on upload and
  draws premultiplied.
- **Pixel alignment.** When the player reads or patches a layer's own pixels, it rounds `atlas.x · width` and
  `atlas.y · height` to whole pixels. Writers should place cuts on whole pixels.
- **Gutters.** The player samples the atlas with mipmaps up to level 2. That assumes an 8-pixel transparent gutter
  between neighbouring cuts (`ANIME25D_ATLAS_MIP_GUTTER_PX`). Writers should leave at least 8 pixels between cuts.
  When the atlas is drawn larger than it is, the player samples level 0 with a Catmull-Rom filter, which reads up to
  2 pixels beyond a cut; the same gutter covers that.
- **Density.** The atlas's own density is its pixels per canvas unit across the widest layer (`w`). A layer may be packed
  finer: the layer that is the widest must not be, or the rest are taken for coarse. How a layer packed at 1.9 times that
  density or more both ways is read goes by `m`, the width of the player's drawing buffer in pixels over the canvas's
  width times the atlas's own density. That is not how large the figure looks on the page: the buffer has at most 2
  pixels to a canvas unit, however large she is shown and however fine the screen (`runtimePolicy.ts`), so on a screen of
  one pixel to a CSS pixel `m` is never over 1 for an atlas of density 1.
  - Up to `m` 1.4 the layer is read no finer than mipmap level 1 (with Catmull-Rom, up to 6 pixels beyond its cut): its
    fine lines would shimmer where its pixels are drawn smaller than the buffer's.
  - From 1.95 it is read at its full size, level 0, alone.
  - Between them the two are mixed, level 1's share being log2(1.95 ÷ `m`) ÷ log2(1.95 ÷ 1.4): 0.504 at 1.65.
  - The pictures the player itself makes of such a layer are read by the same rule: a piece it cuts out of one to hang,
    and a layer's cloth on a modelled arm. So is the mouth it paints as she speaks, by the density it is painted at. In
    an atlas with no such layer all of these, that mouth among them, are read as they were before the rule.
    A piece cut out is first made an even number of pixels across and down, with a clear column at its right and a
    clear row at its bottom where it was odd, and its smaller levels are made of that.
  - Not by it, having no smaller levels: a glint, and what is left of a layer whose drawn arm a modelled one takes the
    place of. They are read at their full size.

  A player without the rule draws such a package all the same, shimmering at those sizes.
- **Size.** The player enforces no atlas size limit of its own, beyond what the browser and GPU can load; the server
  stores atlases of 256 to 8192 pixels on each side (§1.1).

---

## 8. Rig manifest and rig contract

**Decision.** The rig manifest's field names (`schemaVersion`, `rigIrVersion`, `characterAssetContractVersion`,
`profile`, `sourceMasterAssetId`, `sourceGenerationFingerprint`, `quality`, `canvas`, `textures`, `bones`, `parts`,
`motionProfile`, `outfitProfile`, `semanticAnchors`, `semantics`, `spatialProfile`, `anime25dPlayback`) and the rig
contract `contracts/merope_rig_contract.json` are part of the persisted format. They are frozen as they are and owned
by the shared rig contract. Playback versions 7 to 10 do not change them. The contract file in this repository is a
byte-for-byte copy and is never edited here. They are persisted names because servers and other ports read stored
manifests by them, and because a stored package is named by a hash of its atlas and manifest bytes: renaming a field
would change every stored package's name. A change to them is a change to the shared rig contract (its
`schemaVersion`), not to the playback's version.

`MeropeRigManifest` (`src/package/manifest/types.ts`) is the name of the TypeScript type in the reference code. It is not a
persisted name and appears in no document.

**What the player reads from a manifest.** The manifest is optional. The player reads it in only two places:

- **Chest weights.** When `chestProfile.enabled` is true and `chestProfile.source` is not `"ai-vision"`, the player
  looks for the bone whose `id` is `"a25d-chest"` in `bones`, and the part whose `id` is `"a25d-topwear"` in `parts`.
  Their `vertices` must form a full grid: every (x, y) combination of the vertices' distinct `position.x` and
  `position.y` values appears once. From them, the player takes each vertex's weight on that bone (the sum of
  `weights[k]` where `joints[k]` is the bone's index) as the chest weight field. If any of this is missing or not a
  full grid, the chest is weighted without it.
- **Capabilities.** The whole manifest is passed to the host's driver (`Anime25DDriving.measureCapabilities`). The
  basic driver ignores it.

The player does not read `anime25dPlayback`. The host passes the playback to the player separately, even when it is
stored inside the manifest.

For every other field of the manifest, and for the contract's profiles, capabilities, semantic roles, limits and
patterns, see `contracts/merope_rig_contract.json` and `src/package/manifest/types.ts`. This document does not restate them. The
playback uses one value from the contract: `limits.maxParts` (128) bounds the number of layers (§5.12).

---

## 9. Pose JSON

A pose is one drawn frame of a figure as plain data: everything its drawing reads that changes from frame to frame.
Drawn again by a player of the same package, at any size, it gives the same picture. The reference reader and writer
are `poseToJSON` and `poseFromJSON` in `src/pose/pose.ts`; the Rust player's (`rust/src/pose/pose.rs`) and the
Swift player's (`swift/Sources/MyriadFigurePlayer/Pose/FigurePose.swift`) read and write the same, and each draws the
others' poses.

### 9.1 Versions

| `version` | Status |
|---|---|
| 1 | Read. Driver fields under their version 1 keys (§9.3). |
| 2 | **Written today** (`POSE_VERSION`). Driver fields under the driver's own names. |

`poseFromJSON` reads version 1 into version 2. For any other `version` value, including the string `"2"`, it throws a
`FigureError` with code `anime25dPoseVersion` and params `version` and `read` (`"1, 2"`). The English fallback message
is `This pose is of version {version}; this player reads versions {read}.` Text that is not JSON, or invalid base64,
throws an ordinary error.

### 9.2 Encoding

The pose is a JSON object. Three kinds of value are encoded as an object with exactly one key and a string value:

| Value | Encoded as |
|---|---|
| a `Float32Array` | `{"f32": "<base64>"}` |
| a `Uint16Array` | `{"u16": "<base64>"}` |
| −0, Infinity, −Infinity, NaN | `{"number": "-0"}`, `{"number": "Infinity"}`, `{"number": "-Infinity"}`, `{"number": "NaN"}` |

- The base64 is standard base64 with padding. It encodes the array's bytes as they lie in memory. Every platform the
  reference implementation runs on is little-endian, so readers must take the bytes as **little-endian** IEEE 754
  binary32 (`f32`) and little-endian unsigned 16-bit integers (`u16`).
- Every other number is a plain JSON number.
- The order of an object's fields says nothing: the Rust and Swift players write them sorted by name, the reference in the
  order the pose holds them.
- The −0 and non-finite encoding applies to every number anywhere in the pose, inside plain arrays too: a `number[]`
  is a JSON array whose elements are plain numbers or `{"number": …}` objects (an arm's `sides` is often
  `[{"number": "-Infinity"}, 5.25]`). Typed arrays carry their own bits and need no such encoding.
- A reader decodes every object that has exactly one key, `f32`, `u16` or `number`, with a string value. It decodes
  such an object anywhere in the document. A `number` string is read as a JavaScript `Number(...)` conversion.

### 9.3 Version 1 driver keys

Version 1 keeps 16 driver fields and 6 switches under other keys. Every other field is under its own name in both
versions.

| Version 2 (driver field) | Version 1 key |
|---|---|
| `headYaw` | `angleX` |
| `headPitch` | `angleY` |
| `headRoll` | `angleZ` |
| `lidL` | `eyeOpenL` |
| `lidR` | `eyeOpenR` |
| `gazeX` | `eyeX` |
| `gazeY` | `eyeY` |
| `jaw` | `mouthOpen` |
| `lipCurve` | `mouthForm` |
| `browLift` | `brow` |
| `browTiltL` | `browAngL` |
| `browTiltR` | `browAngR` |
| `browTilt` | `browAngSym` |
| `bodyLean` | `body` |
| `torsoFollow` | `bodyYaw` |
| `rearHairSway` | `physAmp` |
| `torsoBreath` | `idle` |
| `physics` | `phys` |
| `idleSway` | `rand` |
| `autoBlink` | `blink` |
| `followPointer` | `mouse` |
| `talking` | `talk` |

Version 1 has no `hairWind` and no `breathing`: its `idle` switched the hair's wind as well as the torso's breath,
and the stage always breathed. Reading version 1 renames these keys inside `driver` only, keeping their order; then,
where the driver has no `hairWind`, sets it to the value read as `torsoBreath`, and where it has no `breathing`, sets
it to `true` (both added after the other fields). It sets `version` to 2. The rest of the document is the same in both
versions.

### 9.4 Fields (`Anime25DPose`)

| Field | Type | Meaning |
|---|---|---|
| `version` | number | 2 (or 1 on input) |
| `figure` | string | The package the pose was taken of (§9.5) |
| `time` | number | The stage's clock when the pose was taken |
| `driver` | record | Every driver field as it stood (below). This is the pose's meaning. It is not read to draw it. |
| `frame` | record | `viewWidth`, `viewHeight`, `bodyPivotX`, `bodyPivotY`, `bodyRotationCosine`, `bodyRotationSine`, `bodyBendHeight`, `time`, `eyeCry` (numbers), and optionally `bodyLift`: `centerX`, `upperY`, `lowerY`, `amount` and the optional `pitch`, `depth`, `shoulderY` |
| `order` | u16 | The drawn layers' indices in drawing order, before any switch (§5.15.1) moves them: a permutation of 0 … n−1 |
| `switched` | array of number, optional | Each of the package's switches' share, in their order. Absent for a package without any |
| `layers` | array | One per drawn layer (below) |
| `collar` | f32 or `null` | The collar clip's vertices, when the figure has one |
| `mouth` | record or `null` | The live mouth's shape: `wide`, `round`, `narrow` (the rest of the weight is the plain open mouth) |
| `browOverHair` | number, optional | How much of the brows is drawn again over the front hair, 0 to 0.45 |
| `sticker` | record or `null` | `time`, `amount`, `x`, `y`, `size` |
| `arms` | array | One per modelled arm side (below) |

**Layer pose**: `transform` (f32, 9 values, a 3×3 matrix in column order), `opacity` (number), `multiply` (f32 of 3, or
`null`), `behindFace` (number: 0, or 1 for one seen from behind the face, which hides what it covers of it; any other,
as a blend of two poses has, and a pose written up to 0.5.3 where it was a share, is read as 1; a player of 0.5.3 or before
draws the layer the fainter by it, and at 1 not at all), `vertices` (f32 of x, y per vertex, or `null` for a layer whose vertices never move;
a gesture arm's layer on a side with a modelled arm may have `null`, as a pose written up to 0.5.1 does, and is then
drawn as it rests. A player of 0.5.1 or before refuses a pose that has them there: a bust's, and a standing figure's with
a gesture drawn flat on the same side). A layer has as many vertices as the player that wrote it meshes it with, and a
pose of another number is refused. After 0.5.1 a standing figure's back hair keyed for the turn and the nod is meshed
finer, and what is worn finer where its package gives it `chains`: poses of either are not read across the two.

**Arm pose**: `side` (`"L"` or `"R"`), `now` and `leaving` (drawn arm or `null`), `cloths` (array, each `null` or
`{nodes: f32, under: u16, front: u16}`).

**Drawn arm**: `gesture` (string), `twist` (number or `null`), `cuff` (number), `radius` (number[]), `restEnd`
(number), `ink` (number or `null`), `joints` (`{s, e, w: number[3], hand: number[3][]}`), `presence`, `handRest`,
`hanging`, `restNear`, `unlined` (numbers), `foot` (at most 16 [x, y] pairs), `sides` (2 numbers), `held`
(`{pos: f32, near, exact: number, toDrawn: number[6] or null}` or `null`), `rest` (`{corners: number[8], alpha}` or
`null`), `also` (`null` or exactly 2 `{gesture, weight}`), and optionally `switching` (number: how far the arm still has
to go from one gesture to the next, or on from an aim let go, 1 to 0; otherwise 0, also while it is raised from hanging
or let down from a gesture it had come to, and while `aimArm` holds it)
and `foreShift` (number[], half as many as `radius`: how far off its bone the sleeve is worn, §5.3.6).

**Optional fields.** `browOverHair` and `switching` are in every pose written since 0.5.0 and in none before it; both
are version 2. Without `browOverHair` a pose is drawn with the brows showing as the live figure's do at that moment;
without `switching` an arm is drawn as one that is there. When present each must be a finite number, or the pose is
refused. A reader from before 0.5.0 ignores both. `switched` is in a pose of a package with switches alone, which no
earlier reader draws; without it no layer is moved. When present it must have one finite number for each switch.
`foreShift` is in a drawn arm of a package whose gestures have it alone; without it the sleeve is drawn on its bone.
When present it must have one finite number for each of the sleeve's places from the elbow on. A reader from before it
ignores it.

The layers, `order`, collar and arms are those of the player's prepared figure. That is not the package's `layers`
array one for one, because the player may split, drop or cut out layers. Their counts and lengths must match the
figure the pose is drawn on.

**Driver fields** (`Anime25DDriver`, `src/motion/driver.ts`). In version 2, `driver` has these keys:

- Numbers: `headYaw`, `headPitch`, `headRoll`, `lidL`, `lidR`, `eyeDizzy`, `eyeSqueeze`, `eyeCry`, `anger`,
  `speechless`, `accentNotes`, `accentQuestion`, `accentSleep`, `accentSparkle`, `accentBlush`, `handWaveL`,
  `handPointL`, `handChestL`, `handChinL`, `handWaveR`, `handPointR`, `handChestR`, `handChinR`, `maniac`, `silly`,
  `lovestruck`, `gazeX`, `gazeY`, `browLift`, `jaw`, `mouthWide`, `mouthRound`, `mouthNarrow`, `mouthSeal`,
  `lipCurve`, `mouthCY`, `bodyLean`, `torsoFollow`, `torsoTurn`, `bodyLift`, `bodyPitch`, `rearHairSway`, `soft`,
  `browTiltL`, `browTiltR`, `browTilt`, `bangL`, `bangC`, `bangR`, `armY`, `armPos`, `armRaiseL`, `armRaiseR`,
  `armSwingL`, `armSwingR`, `bust`, `bustY`, `irisScale`, `eyeSmile`, `eyeWide`, `mouthEase`, `eyeEase`, `fhAmp`,
  `fhSoft`, `eyeCY`, `eyeCAng`, `mouthCAng`, `eyeScaleL`, `eyeScaleR`, `mouthScale`.
- Booleans: `breathing`, `torsoBreath`, `hairWind`, `physics`, `idleSway`, `autoBlink`, `followPointer`, `thinking`,
  `singing`, `talking`.

Their ranges are `DRIVER_LIMITS` in `src/motion/driver.ts`. `docs/driver.json` (`@myriad-you/figure-player/driver.json`)
lists every field with its rest and range, and as `poseV1Key` its version 1 key where §9.3 renames it, as data for a
host in another language; `driverManifest()` in `./contract` returns the same. `bodyLift` 1 is as far as a performance
lifts a figure; it goes on to 2.4 for a host that asks, and each figure takes only as much as its body has to give
(`bodyLiftLimit`: anywhere from 1.14 to 2.4, by how long her body is drawn below her neck), drawn as at that when
asked for more.

### 9.5 Binding a pose to its package

`figure` is the figure key (`figureKey` in `src/pose/poseFrame.ts`). It has the form `<n>-<hash>`:

- `n` is the number of layers in the player's prepared figure.
- `hash` is a 32-bit hash written in lower-case hexadecimal with no leading zeros (`Number.prototype.toString(16)`).
  It starts at `0x811C9DC5`; for each Unicode code point `c` of the text below, in order, it becomes
  `(hash XOR c) × 0x01000193 mod 2³²` (FNV-1a, with whole code points in place of bytes). The text is these parts
  joined with `|`:
  1. for each prepared layer, a canonical text of the layer as the package gives it, after role and group resolution
     and including its arm model: an object as `{key:value,…}` with its keys sorted by UTF-16 code units and members
     whose value is undefined left out, an array as `[a,b,…]`, a string, boolean or `null` as `JSON.stringify` writes
     it, and a number `v` as the decimal integer `Math.round(v · e · 100000)`, where `e` is Euler's number as a 64-bit
     float (`Math.E`, 2.718281828459045) and `Math.round` rounds halves up. A piece the player cut out of a layer is
     given by its name instead;
  2. for each modelled arm, `<side>:<its gestures joined by ",">`;
  3. `collar:<number of collar clip values>` and `mouth:<true|false>`.

The key does not depend on the package's version, its identity fields, or how the JSON was written out. The same layers
give the same key in version 7 and version 8. A pose is drawn only on a figure whose key equals `figure` and whose
counts and lengths all fit the pose. Otherwise it is refused: `renderPose` returns `false` and draws nothing.

The prepared layers depend on steps that read the atlas's pixels, such as splitting a paired ornament. A third party
therefore cannot always compute the key without the reference player. It should treat `figure` as an opaque string,
compare it for equality, and keep it unchanged.

### 9.6 Between two poses

`blendPoses(a, b, share)` gives a pose `share` of the way from `a` to `b`, for a frame between two neighbouring ones.
Below, "the nearer" is `a` while `share` < 0.5, else `b`.

- At `share` ≤ 0 it is `a`, at `share` ≥ 1 it is `b`; for poses of two figures it is the nearer,
  whole.
- Two finite numbers, also inside an f32 or an array of the same length, are `x + (y − x) · share`. Where either is not
  finite, and for any two values of unlike kind or length, texts, booleans, `null` and u16, it is the nearer's.
- A record has the nearer's fields. One both have is blended; one only the nearer has is as it is there; one only the
  other has is left out. So if only one of the two has `browOverHair` or `switching`, the result has it just when that
  one is the nearer.
- A layer hidden (`opacity` < 0.004) in one of the two and not in the other is the nearer's, whole.
- A drawn arm whose `gesture` differs between the two is the nearer's, whole, its `switching` with it: it is in one
  picture or the other; so is each of its `also`. In the same gesture, `switching` is blended as any number is.

---

## 10. Changes from version 7 to version 8

- [ ] `kind`: `"anime-2.5d-rig"` → `"myriad-figure"`.
- [ ] `version`: `7` → `8`.
- [ ] `engine`, `engineUrl`, `license`, `copyright` → removed. They are replaced by `credits[]` with `name`, `url`,
      `license`, `copyright` (§4.3). `credits` is required in version 8, 1 to 16 entries. Version 7 has room for one.
- [ ] Pose-correction axis keys in `shellProfile.poseCorrections[].at`: `angleX` → `headYaw`, `angleY` → `headPitch`,
      `eyeCloseL` → `lidCloseL`, `eyeCloseR` → `lidCloseR`, `mouthOpen` → `jaw`. The other version's keys are invalid.
- [ ] Everything else is unchanged: every other field, its place, its bounds, the sub-block versions, the atlas, the
      rig manifest and the contract.
- [ ] Writers keep emitting version 7 until every reader they reach reads version 8 (§3.1).

Separately from the package versions, pose JSON version 2 writes under their own names the 16 driver fields and 6
switches that version 1 keeps under other keys (§9.3).

## 11. Changes from version 8 to version 9

- [ ] `version`: `8` → `9`. `kind`, `credits` and the pose-correction axes are version 8's.
- [ ] New: the playback's `pieces` table, and on layers `piece`, `pieces` and `pieceRegions` (§5.14). A
      `turnKeyforms` or `bodyTurnKeyforms` family named by a piece id is that piece's key. `partProfile.source` may be `"human"`. Masks count toward the
      atlas cuts.
- [ ] Everything else is unchanged.
- [ ] A version 8 package is a version 9 package with no pieces, but for its `version`. Fields a version 7 or 8
      document held under the names version 9 defines are carried as `<name>@8` (§3.4).
- [ ] Writers keep emitting version 7 until every reader they reach reads version 9, pieces drawn as §5.14.5 says
      (§3.1).

## 12. Changes from version 9 to version 10

- [ ] `version`: `9` → `10`. Everything version 9 defines is unchanged.
- [ ] New: the playback's optional `drawing`, with layers that change places as the head turns and layers cut to others
      (§5.15). Pose JSON gains the optional `switched` (§9.4), its version the same.
- [ ] `drawing` may hold `ownFace`: the lines the figure's own eyes and mouth are drawn along (§5.15.3). A layer it names is
      moved along them, and a reader that does not read it must refuse the package: its layers alone are half a face.
      With it, its tongue and teeth are cut by `clips`, and no other layer is left of the eyes and the mouth it draws.
- [ ] A version 9 package is a version 10 package with no `drawing`, but for its `version`. A field a version 9 document
      held undefined under that name is carried as `drawing@9` (§3.4).
- [ ] Writers write version 10 only for a package with a `drawing`, and only where every reader they reach reads it
      (§3.1).
