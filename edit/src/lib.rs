//! Applies an edit record to a figure package (docs/edit-record.md): the old package and the record in, the new
//! package out. Every host saves an edited figure through this one program, so the same record on the same package
//! makes the same bytes wherever it runs.
//!
//! It changes the playback (`anime25dPlayback` in the manifest) and the atlas's pixels in place; it does not move cuts
//! in the atlas, so the rest of the manifest stays true and is kept as it was, but for an atlas grown to hold a new
//! piece (docs/edit-record.md §4.5): then the manifest's record of its size and its parts' texture coordinates are
//! written for the new size. Naming the result (the package id) is the host's.

mod added;
mod anchor;
mod arm;
mod atlas;
mod chain;
mod extract;
mod hold;
mod picture;
mod recolor;
mod record;
mod region;
mod strands;
mod turn;

use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap};

use serde::Serialize;
use serde_json::{Map, Number, Value};
use sha2::{Digest, Sha256};

pub use added::{MAX_LAYERS, MAX_PIECES};
pub use extract::{Extracted, extract};
pub use picture::{LayerPicture, layer_picture};
pub use record::{ADDED_ROLES, ArmJoint, ArmPose, Basis, EditRecord, Hand, MotionKind, PIECE_CLASSES, PartMotion, RECORD_VERSION, Step, Strand, Tint, TurnWay, mount_fits, piece_class};

/// The roles a record may change: what is worn or held, not the body. `handwear` is the arm and hand itself.
pub const EDITABLE_ROLES: [&str; 8] =
    ["headwear", "earwear", "neckwear", "topwear", "bottomwear", "legwear", "footwear", "objects"];

/// The roles of the pictures of an arm and hand, sleeve and all: hanging, in a gesture, and a gesture's hand alone.
/// `region` says which of their pixels are a piece's, and `replace` puts another picture in their place.
pub const ARM_ROLES: [&str; 3] = ["handwear", "arm-variant", "arm-variant-hand"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditError {
    /// The manifest is not JSON with a playback of layers.
    Manifest(String),
    /// The atlas is not the PNG the format stores.
    Atlas(String),
    /// The record is not one this program applies (its version, or a value out of bounds).
    Record(String),
    /// The record was made on another portrait (`basis`): it no longer applies and is not replayed.
    Basis,
    /// The package was itself made by a record (it carries `editRecord`): a record is applied to the package it was
    /// made on, `editBase`, as a whole.
    Edited,
    /// An image the record names (`add`'s and `replace`'s `image`, `assign`'s and `region`'s `mask`) was not supplied, is not the
    /// image its hash names, or is not an 8-bit RGBA PNG.
    Image(String),
}

impl std::fmt::Display for EditError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            EditError::Manifest(message) => write!(f, "manifest: {message}"),
            EditError::Atlas(message) => write!(f, "atlas: {message}"),
            EditError::Record(message) => write!(f, "record: {message}"),
            EditError::Basis => write!(f, "the record was made on another portrait"),
            EditError::Edited => write!(f, "the package was made by a record; apply records to its base"),
            EditError::Image(message) => write!(f, "image: {message}"),
        }
    }
}

impl std::error::Error for EditError {}

/// What became of one step.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "status", content = "reason", rename_all = "kebab-case")]
pub enum Outcome {
    Done,
    Skipped(Skip),
}

/// Why a step that fits the record did not fit the package. A host shows it beside the step; the step stays in the
/// record until someone clears it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Skip {
    /// No layer is that piece (it was taken off, or the outfit was split again without it); or that gesture (`hold`).
    TargetMissing,
    /// The target's layers include one that is not worn or held (`EDITABLE_ROLES`, or a body piece); `replace` takes the
    /// hair and the arms' pictures (`ARM_ROLES`) too, and `region` only those.
    NotEditable,
    /// Another layer is cut from the same atlas pixels, so changing them would change it too.
    SharedCut,
    /// `above` or `below` names no layer, or names the target itself; or no layer is the one whose pixels a step is
    /// about (`assign`, `region`).
    ReferenceMissing,
    /// Taking it off would leave no layers.
    WouldEmpty,
    /// What another layer is drawn only inside of (`drawing`'s `inside`, playback version 10 on) would all go with it.
    HoldsOthers,
    /// Its new stacking place would fall outside the coordinates the format allows; or a joint, or it would leave a bone
    /// no length (`arm`); or what a point (`anchor`) or a turn (`turn`) carries with it.
    OutOfRange,
    /// A new moving part would pass the most `partProfile` holds (`MAX_PARTS`).
    TooManyParts,
    /// The piece a step would make is there already (`add`, `assign` with a label).
    Exists,
    /// Nothing in the package is what the new piece is mounted on (`add`, `assign`).
    MountMissing,
    /// The atlas has no room for the new pixels, nor can it grow to hold them within 8192 a side (`add`, `assign`,
    /// `region`).
    AtlasFull,
    /// A new layer would pass the most `layers` holds (`MAX_LAYERS`).
    TooManyLayers,
    /// The mask covers none of the layer's pixels (`assign`, `region`), or only another piece's (`region`).
    MaskEmpty,
    /// A new piece would pass the most the piece table lists, or a layer says it holds part of (`region`)
    /// (`MAX_PIECES`; playback version 9 on).
    TooManyPieces,
    /// The layer no longer holds the pixels its new picture was made from (`replace`): the figure was built again, or
    /// an earlier step changed them.
    PictureChanged,
    /// The new picture is not the size, in pixels, of the layer's cut (`replace`).
    PictureSize,
    /// The layer holds part of another piece (`pieceRegions`, playback version 9 on), which taking that piece off
    /// would clear out of the new picture (`replace`).
    HoldsPieces,
    /// The playback is of a version before the one that has what the step writes (`region`: `PIECES_VERSION`).
    OldVersion,
    /// The gesture is drawn flat, without a model of the arm to hold elsewhere (`hold`) or to put a joint of (`arm`).
    NoModel,
}

/// Where a host keeps the images a record names (`add`'s and `replace`'s `image`, `assign`'s and `region`'s `mask`): by content, the
/// SHA-256 of the PNG's bytes as 64 lowercase hex digits (`image_id`). A record never holds an image itself; it is applied with the
/// images beside it (`apply_with_images`), and `EditRecord::images` lists the ones it needs. A store may hold the
/// bytes (a map) or fetch them when asked (from disk, a database).
pub trait Images {
    /// The PNG whose SHA-256 is `hash`, if the host has it.
    fn png(&self, hash: &str) -> Option<Cow<'_, [u8]>>;
}

impl<T: Images + ?Sized> Images for &T {
    fn png(&self, hash: &str) -> Option<Cow<'_, [u8]>> {
        (**self).png(hash)
    }
}

impl<S: std::hash::BuildHasher> Images for HashMap<String, Vec<u8>, S> {
    fn png(&self, hash: &str) -> Option<Cow<'_, [u8]>> {
        self.get(hash).map(|bytes| Cow::Borrowed(bytes.as_slice()))
    }
}

impl Images for BTreeMap<String, Vec<u8>> {
    fn png(&self, hash: &str) -> Option<Cow<'_, [u8]>> {
        self.get(hash).map(|bytes| Cow::Borrowed(bytes.as_slice()))
    }
}

/// No images: for a record that names none.
pub struct NoImages;

impl Images for NoImages {
    fn png(&self, _: &str) -> Option<Cow<'_, [u8]>> {
        None
    }
}

/// An image's name in a record and in the image store: the SHA-256 of its bytes, 64 lowercase hex digits.
pub fn image_id(png: &[u8]) -> String {
    Sha256::digest(png).iter().map(|byte| format!("{byte:02x}")).collect()
}

#[derive(Debug, Clone, PartialEq)]
pub struct Edited {
    /// The new manifest, compact JSON, every object's keys in sorted order.
    pub manifest: Vec<u8>,
    /// The new atlas; `None` when no step touched a pixel, and the old atlas's bytes stand.
    pub atlas: Option<Vec<u8>>,
    /// One outcome per step, in order.
    pub outcomes: Vec<Outcome>,
}

/// Applies `record` to the package (`manifest`, the manifest's JSON with the playback inside; `atlas`, its PNG), whose
/// id (docs/format.md §1.3) is `base`. The record is the whole of what was changed since the figure was built, not
/// what was added since it was last saved: the result carries it (`editRecord`) and `base` (`editBase`). A record that
/// names images (`EditRecord::images`) is applied with them, by `apply_with_images`.
pub fn apply(manifest: &[u8], atlas: &[u8], record: &EditRecord, base: &str) -> Result<Edited, EditError> {
    apply_with_images(manifest, atlas, record, base, &NoImages)
}

/// As `apply`, with the images the record names (`add`'s and `replace`'s `image`, `assign`'s and `region`'s `mask`) from
/// `images`, by content hash.
pub fn apply_with_images(
    manifest: &[u8],
    atlas: &[u8],
    record: &EditRecord,
    base: &str,
    images: &dyn Images,
) -> Result<Edited, EditError> {
    record::check(record).map_err(EditError::Record)?;
    if base.len() != 64 || !base.bytes().all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)) {
        return Err(EditError::Record("base must be a package id: 64 lowercase hex digits".into()));
    }
    let mut manifest: Value = serde_json::from_slice(manifest).map_err(|error| EditError::Manifest(error.to_string()))?;
    let source = manifest.get("sourceMasterAssetId").and_then(Value::as_str);
    if source != Some(record.basis.source_master_asset_id.as_str()) {
        return Err(EditError::Basis);
    }
    // What of the atlas the rig manifest's parts draw from: a new cut is not laid over it.
    let reserved = added::reserved(&manifest);
    let playback = manifest
        .get_mut("anime25dPlayback")
        .and_then(Value::as_object_mut)
        .ok_or_else(|| EditError::Manifest("no anime25dPlayback object".into()))?;
    let layer_count = playback.get("layers").and_then(Value::as_array).map(|layers| layers.len());
    let all_records = playback
        .get("layers")
        .and_then(Value::as_array)
        .is_some_and(|layers| layers.iter().all(|layer| layer.get("name").and_then(Value::as_str).is_some()));
    if layer_count.is_none_or(|count| count == 0) || !all_records {
        return Err(EditError::Manifest("anime25dPlayback.layers must be layers with names".into()));
    }
    if playback.contains_key("editRecord") || playback.contains_key("editBase") {
        return Err(EditError::Edited);
    }
    let mut work = added::Work::new(atlas, images, reserved);
    let mut outcomes = Vec::with_capacity(record.steps.len());
    for step in &record.steps {
        let outcome = match step {
            Step::Remove { target } => remove(playback, target, &mut work)?,
            Step::Recolor { target, hue, saturation, lightness, tint } => {
                // Its colour was read in record::check.
                let tint = tint.as_ref().and_then(|tint| Some(recolor::factors(tint.rgb()?, tint.strength)));
                let by = recolor::Shift { hue: *hue, saturation: *saturation, lightness: *lightness, tint: tint.unwrap_or([1.0; 3]) };
                let outcome = recolor(playback, target, by, &mut work)?;
                work.touched |= outcome == Outcome::Done;
                outcome
            }
            Step::Order { target, above, below } => order(playback, target, above.as_deref(), below.as_deref()),
            Step::Motion { target, motion } => set_motion(playback, target, motion.as_ref()),
            Step::Chain { target, chains } => chain::chain(playback, target, chains.as_deref()),
            Step::Add { target, label, image, x, y, mount, above, below, motion } => {
                let reference = added::Reference { name: above.as_deref().or(below.as_deref()).unwrap_or(""), above: above.is_some() };
                added::add(playback, &mut work, added::Addition { target, label, image, at: [*x, *y], mount, reference, motion: motion.as_ref() })?
            }
            Step::Assign { target, label, from, mask, x, y, mount } => {
                added::assign(playback, &mut work, added::Assignment { target, label: label.as_deref(), from, mask, at: [*x, *y], mount: mount.as_deref() })?
            }
            Step::Region { target, layer, mask, x, y } => region::region(playback, &mut work, region::Region { target, layer, mask, at: [*x, *y] })?,
            Step::Replace { target, of, image } => picture::replace(playback, &mut work, target, of, image)?,
            Step::Rename { target, label } => rename(playback, target, label),
            Step::Hold { target, side, out, up, forward, swivel } => hold::hold(playback, target, *side, [*out, *up, *forward, *swivel]),
            Step::Arm { target, side, pose, joint, x, y } => arm::arm(playback, target, *side, *pose, *joint, [*x, *y]),
            Step::Strands { target, strands } => strands::strands(playback, target, strands),
            Step::Anchor { target, x, y } => anchor::anchor(playback, target, *x, *y),
            Step::Turn { target, way, x, y, wide, high } => turn::turn(playback, target, *way, [*x, *y], [*wide, *high]),
            Step::Joint { target, x, y } => added::joint(playback, target, *x, *y),
        };
        outcomes.push(outcome);
    }
    // What it was made with, for an editor to show and change, and for the figure built again to be made the same.
    // A record with no step leaves the package as it was.
    if !record.steps.is_empty() {
        let carried = serde_json::to_value(record).map_err(|error| EditError::Record(error.to_string()))?;
        playback.insert("editRecord".into(), carried);
        playback.insert("editBase".into(), Value::String(base.into()));
    }
    // A grown atlas: the manifest's own record of its size, and its parts' texture coordinates, follow.
    work.regrid_manifest(&mut manifest);
    let manifest = serde_json::to_vec(&sorted(manifest)).map_err(|error| EditError::Manifest(error.to_string()))?;
    let atlas = work.pixels.filter(|_| work.touched).map(|pixels| atlas::write(&pixels)).transpose().map_err(EditError::Atlas)?;
    Ok(Edited { manifest, atlas, outcomes })
}

/// The value with every object's keys in the byte order of their UTF-8, at every depth. serde_json writes a map in
/// its own order: sorted by default, but in insertion order when any crate in a host's build switches on its
/// `preserve_order`. Inserting the keys sorted gives the same bytes either way.
fn sorted(value: Value) -> Value {
    match value {
        Value::Object(map) => {
            let mut entries: Vec<(String, Value)> = map.into_iter().collect();
            entries.sort_by(|(a, _), (b, _)| a.as_bytes().cmp(b.as_bytes()));
            Value::Object(entries.into_iter().map(|(key, value)| (key, sorted(value))).collect())
        }
        Value::Array(items) => Value::Array(items.into_iter().map(sorted).collect()),
        other => other,
    }
}

fn layers(playback: &Map<String, Value>) -> &Vec<Value> {
    playback["layers"].as_array().expect("checked in apply")
}

fn layers_mut(playback: &mut Map<String, Value>) -> &mut Vec<Value> {
    playback.get_mut("layers").and_then(Value::as_array_mut).expect("checked in apply")
}

fn field<'a>(layer: &'a Value, key: &str) -> Option<&'a str> {
    layer.get(key).and_then(Value::as_str)
}

/// The first playback version whose layers may name a piece (`piece`) and that carries a piece table (`pieces`).
/// Before it those fields mean nothing (docs/format.md §2.5), and a layer is found by its name or role alone.
pub const PIECES_VERSION: u64 = 9;

/// The first playback version that says how its layers are drawn beyond their order (`drawing`, docs/format.md §5.15).
const DRAWING_VERSION: u64 = 10;

fn has_pieces(playback: &Map<String, Value>) -> bool {
    from_version(playback, PIECES_VERSION)
}

fn from_version(playback: &Map<String, Value>, first: u64) -> bool {
    playback.get("version").and_then(Value::as_f64).is_some_and(|version| version >= first as f64)
}

/// The piece a layer names, on a playback that has pieces.
fn piece_of(layer: &Value, pieces: bool) -> Option<&str> {
    if pieces { field(layer, "piece") } else { None }
}

/// Whether `layer` is (part of) `target`: the piece it names; a layer named the target or one of its sub-layers
/// (`<target>.<sub>`); or, for a layer that names no piece, its coarse class (its role). `pieces`: whether the
/// playback has pieces (`PIECES_VERSION`).
pub fn is_target(layer: &Value, target: &str, pieces: bool) -> bool {
    let name = field(layer, "name").unwrap_or("");
    let named = name == target || name.strip_prefix(target).is_some_and(|rest| rest.starts_with('.'));
    match piece_of(layer, pieces) {
        Some(piece) => piece == target || named,
        None => named || field(layer, "role") == Some(target),
    }
}

fn targets(playback: &Map<String, Value>, target: &str) -> Vec<usize> {
    let pieces = has_pieces(playback);
    layers(playback).iter().enumerate().filter(|(_, layer)| is_target(layer, target, pieces)).map(|(index, _)| index).collect()
}

/// The piece table's entry for `id`.
fn piece_entry<'a>(playback: &'a Map<String, Value>, id: &str) -> Option<&'a Value> {
    playback.get("pieces")?.get("pieces")?.as_array()?.iter().find(|piece| field(piece, "id") == Some(id))
}

/// The piece table's entry for `id`, to write in.
fn piece_entry_mut<'a>(playback: &'a mut Map<String, Value>, id: &str) -> Option<&'a mut Map<String, Value>> {
    playback.get_mut("pieces")?.get_mut("pieces")?.as_array_mut()?.iter_mut().find(|piece| field(piece, "id") == Some(id))?.as_object_mut()
}

/// The target's layers, when there are any and every one is worn or held: of an editable role, and not of a piece the
/// table calls part of the body (skin left in a garment's coarse layer), nor drawn as her own eyes or mouth.
fn editable(playback: &Map<String, Value>, target: &str) -> Result<Vec<usize>, Skip> {
    let found = targets(playback, target);
    if found.is_empty() {
        return Err(Skip::TargetMissing);
    }
    let pieces = has_pieces(playback);
    let worn = |index: &usize| {
        let layer = &layers(playback)[*index];
        let role = field(layer, "role").is_some_and(|role| EDITABLE_ROLES.contains(&role));
        let body = piece_of(layer, pieces)
            .and_then(|piece| piece_entry(playback, piece))
            .is_some_and(|entry| field(entry, "kind") == Some("body"));
        role && !body && !own_face(playback, field(layer, "name").unwrap_or(""))
    };
    if found.iter().all(worn) { Ok(found) } else { Err(Skip::NotEditable) }
}

/// Whether her own eyes or mouth (version 10's `drawing.ownFace`, docs/format.md §5.15.3) are drawn by the layers `name`:
/// they are taken along its lines, which no edit draws again.
fn own_face(playback: &Map<String, Value>, name: &str) -> bool {
    fn names(value: &Value, name: &str) -> bool {
        match value {
            Value::String(text) => text == name,
            Value::Array(items) => items.iter().any(|item| names(item, name)),
            Value::Object(fields) => fields.values().any(|field| names(field, name)),
            _ => false,
        }
    }
    from_version(playback, DRAWING_VERSION) && playback.get("drawing").and_then(|drawing| drawing.get("ownFace")).is_some_and(|own| names(own, name))
}

fn without(list: &mut Vec<Value>, drop: &[usize]) {
    let mut index = 0;
    list.retain(|_| {
        let keep = !drop.contains(&index);
        index += 1;
        keep
    });
}

fn remove(playback: &mut Map<String, Value>, target: &str, work: &mut added::Work) -> Result<Outcome, EditError> {
    let found = match editable_or_held(playback, target) {
        Ok(found) => found,
        Err(skip) => return Ok(Outcome::Skipped(skip)),
    };
    if found.len() == layers(playback).len() {
        return Ok(Outcome::Skipped(Skip::WouldEmpty));
    }
    if holds_others(playback, &found) {
        return Ok(Outcome::Skipped(Skip::HoldsOthers));
    }
    // Its pixels in other layers (version 9's `pieceRegions`) go with it: cleared there, and the regions dropped.
    let holders = regions_of(playback, target, &found);
    if !holders.is_empty() {
        let image = work.atlas()?;
        let (width, height) = (image.width, image.height);
        // A mask is read by its pixels' alpha, which clearing loses: none may lie over a holder (§5.14.4).
        let all = layers(playback);
        let holder_cuts: Vec<[u32; 4]> = holders.iter().filter_map(|(holder, _)| cut_of(&all[*holder], width, height)).collect();
        let over = masks(playback).into_iter().filter_map(|mask| rect_cut(mask, width, height));
        if over.into_iter().any(|mask| holder_cuts.iter().any(|cut| atlas::overlaps(*cut, mask))) {
            return Ok(Outcome::Skipped(Skip::SharedCut));
        }
        let Some(pixels) = region_pixels(all, &holders, image)? else { return Ok(Outcome::Skipped(Skip::SharedCut)) };
        let cleared = !pixels.is_empty();
        for at in pixels {
            image.pixels[at..at + 4].fill(0);
        }
        work.touched |= cleared;
        let mut held: Vec<usize> = holders.iter().map(|(holder, _)| *holder).collect();
        held.dedup();
        for holder in held {
            let layer = layers_mut(playback)[holder].as_object_mut().expect("layers are records");
            for key in ["pieceRegions", "pieces"] {
                let emptied = layer.get_mut(key).and_then(Value::as_array_mut).is_some_and(|items| {
                    items.retain(|item| item.as_str().or_else(|| field(item, "piece")) != Some(target));
                    items.is_empty()
                });
                if emptied {
                    layer.remove(key);
                }
            }
        }
    }
    let pieces = has_pieces(playback);
    let all = layers(playback);
    let names: Vec<String> = found.iter().map(|index| field(&all[*index], "name").unwrap_or("").to_owned()).collect();
    // Its own turn keys and table entry go only when it is a piece some removed layer names, or one only other layers
    // hold part of: a coarse class's keys, and a family that merely shares the target's spelling, belong to what else
    // is drawn.
    let own_piece = found.is_empty() || found.iter().any(|index| piece_of(&all[*index], pieces) == Some(target));
    without(layers_mut(playback), &found);
    if let Some(parts) = playback.get_mut("partProfile").and_then(|profile| profile.get_mut("parts")).and_then(Value::as_array_mut) {
        parts.retain(|part| field(part, "layer").is_none_or(|layer| !names.iter().any(|name| name == layer)));
    }
    undraw(playback, &names);
    if own_piece {
        for keys in ["turnKeyforms", "bodyTurnKeyforms"] {
            if let Some(keys) = playback.get_mut(keys).and_then(Value::as_object_mut) {
                keys.remove(target);
            }
        }
        if let Some(table) = playback.get_mut("pieces").and_then(|table| table.get_mut("pieces")).and_then(Value::as_array_mut) {
            table.retain(|piece| field(piece, "id") != Some(target));
        }
    }
    Ok(Outcome::Done)
}

/// Whether taking the layers at `found` off would leave a layer drawn only inside of others (version 10's
/// `drawing.clips`, docs/format.md §5.15.2) with none of those: it would show nowhere, and a clip cannot say that.
fn holds_others(playback: &Map<String, Value>, found: &[usize]) -> bool {
    if !from_version(playback, DRAWING_VERSION) {
        return false;
    }
    let left: Vec<&str> = layers(playback).iter().enumerate().filter(|(index, _)| !found.contains(index)).filter_map(|(_, layer)| field(layer, "name")).collect();
    let some_left = |clip: &Value, key: &str| clip.get(key).and_then(Value::as_array).map(|names| names.iter().any(|name| name.as_str().is_some_and(|name| left.contains(&name))));
    let clips = playback.get("drawing").and_then(|drawing| drawing.get("clips")).and_then(Value::as_array);
    clips.into_iter().flatten().any(|clip| some_left(clip, "layers") == Some(true) && some_left(clip, "inside") == Some(false))
}

/// Takes the layers `removed` out of a playback's `drawing` (version 10's, docs/format.md §5.15), which may name none that is not
/// there: out of what is moved and what is cut, and out of what others are cut to. A move or a cut left with no layer to
/// move or cut, a move with no place left to move to, and a cut left with nothing to keep off go with them. (A name
/// another layer still has stays; `holds_others` has refused what would leave a layer nothing to be inside of.)
fn undraw(playback: &mut Map<String, Value>, removed: &[String]) {
    if !from_version(playback, DRAWING_VERSION) {
        return;
    }
    let left: Vec<String> = layers(playback).iter().filter_map(|layer| field(layer, "name")).map(str::to_owned).collect();
    let gone = |name: &Value| name.as_str().is_some_and(|name| removed.iter().any(|r| r == name) && !left.iter().any(|l| l == name));
    let Some(drawing) = playback.get_mut("drawing").and_then(Value::as_object_mut) else { return };
    // Drops those gone from the list `key`, and the list once it is empty; whether it is there still.
    let thin = |item: &mut Map<String, Value>, key: &str| {
        let Some(list) = item.get_mut(key).and_then(Value::as_array_mut) else { return false };
        list.retain(|name| !gone(name));
        let some = !list.is_empty();
        if !some {
            item.remove(key);
        }
        some
    };
    if let Some(switches) = drawing.get_mut("switches").and_then(Value::as_array_mut) {
        switches.retain_mut(|item| item.as_object_mut().is_none_or(|item| thin(item, "layers") && !["under", "over"].iter().any(|key| item.get(*key).is_some_and(gone))));
    }
    if let Some(clips) = drawing.get_mut("clips").and_then(Value::as_array_mut) {
        clips.retain_mut(|item| {
            item.as_object_mut().is_none_or(|item| {
                let (inside, outside) = (thin(item, "inside"), thin(item, "outside"));
                thin(item, "layers") && (inside || outside)
            })
        });
    }
}

/// Has a new layer `name`, holding pixels that were `source`'s and lying directly over it, drawn as they were or as what
/// they join (`like`; the source again for a piece of its own): moved and cut where `like` is, cutting others where
/// `source` does, and under what is moved to just over `source`.
fn draw_as(playback: &mut Map<String, Value>, name: &str, source: &str, like: &str) {
    if !from_version(playback, DRAWING_VERSION) {
        return;
    }
    let Some(drawing) = playback.get_mut("drawing").and_then(Value::as_object_mut) else { return };
    // Puts it beside `of` in the list `key`; whether `of` is there.
    let beside = |item: &mut Value, key: &str, of: &str| {
        let Some(names) = item.get_mut(key).and_then(Value::as_array_mut).filter(|names| names.iter().any(|n| n == of)) else { return false };
        names.push(Value::from(name));
        true
    };
    for item in drawing.get_mut("switches").and_then(Value::as_array_mut).into_iter().flatten() {
        if !beside(item, "layers", like) && item.get("over").is_some_and(|over| over == source) {
            item["over"] = Value::from(name);
        }
    }
    for item in drawing.get_mut("clips").and_then(Value::as_array_mut).into_iter().flatten() {
        // (Where its pixels cut what it joins they go on doing so, and are not cut themselves: the source is clear there
        // now, and nothing is cut to itself.)
        let (inside, outside) = (beside(item, "inside", source), beside(item, "outside", source));
        if !inside && !outside {
            beside(item, "layers", like);
        }
    }
}

/// The target's layers as `editable` finds them; none for a piece only other layers hold part of (version 9's
/// `pieceRegions`: a bracelet on a hand), when its class is one a step changes and the table does not call it the
/// body's.
fn editable_or_held(playback: &Map<String, Value>, target: &str) -> Result<Vec<usize>, Skip> {
    match editable(playback, target) {
        Err(Skip::TargetMissing) if !regions_of(playback, target, &[]).is_empty() => {
            let worn = piece_class(target).is_some_and(|class| EDITABLE_ROLES.contains(&class));
            let body = piece_entry(playback, target).is_some_and(|entry| field(entry, "kind") == Some("body"));
            if worn && !body { Ok(Vec::new()) } else { Err(Skip::NotEditable) }
        }
        other => other,
    }
}

/// The layers besides the target's (`found`) that hold part of it, each with the mask of where (version 9's
/// `pieceRegions`, docs/format.md §5.14.2): the sleeve of a cardigan in an arm's layer.
fn regions_of<'a>(playback: &'a Map<String, Value>, target: &str, found: &[usize]) -> Vec<(usize, &'a Value)> {
    if !has_pieces(playback) {
        return Vec::new();
    }
    let all = layers(playback);
    let holders = (0..all.len()).filter(|index| !found.contains(index));
    holders
        .flat_map(|index| {
            list(all[index].get("pieceRegions"))
                .into_iter()
                .filter(|region| field(region, "piece") == Some(target))
                .filter_map(move |region| region.get("mask").map(|mask| (index, mask)))
        })
        .collect()
}

/// The atlas offsets of the pixels the regions (`regions_of`) mark in their layers, each once; `None` when another
/// layer's cut overlaps a holder's, so that changing them would change it too (`shared-cut`).
fn region_pixels(all: &[Value], regions: &[(usize, &Value)], image: &atlas::Atlas) -> Result<Option<Vec<usize>>, EditError> {
    let (width, height) = (image.width, image.height);
    let cut = |index: usize| cut_of(&all[index], width, height).ok_or_else(|| EditError::Manifest(format!("layer {index} has no atlas cut")));
    let mut pixels = Vec::new();
    for (holder, mask) in regions {
        let own = cut(*holder)?;
        for index in (0..all.len()).filter(|index| index != holder) {
            if atlas::overlaps(own, cut(index)?) {
                return Ok(None);
            }
        }
        let mask = rect_cut(mask, width, height).ok_or_else(|| EditError::Manifest(format!("a region of layer {holder} has no mask cut")))?;
        let [x0, y0, x1, y1] = own;
        for y in y0..y1 {
            for x in x0..x1 {
                if masked(image, own, mask, x, y) {
                    pixels.push((y as usize * width as usize + x as usize) * 4);
                }
            }
        }
    }
    pixels.sort_unstable();
    pixels.dedup();
    Ok(Some(pixels))
}

/// Whether a layer's atlas pixel `(x, y)`, inside its cut `layer` (whole pixels), is in a mask cut `mask` over that
/// layer (docs/format.md §5.14.4): the mask stretched over the layer's canvas rectangle as the layer's own cut is,
/// read at the atlas pixel under the pixel's middle; in from an alpha of 128.
fn masked(image: &atlas::Atlas, layer: [u32; 4], mask: [u32; 4], x: u32, y: u32) -> bool {
    let at = |p: u32, from: u32, to: u32, onto_from: u32, onto_to: u32| {
        let share = (f64::from(p - from) + 0.5) / f64::from(to - from);
        (onto_from + (share * f64::from(onto_to - onto_from)) as u32).min(onto_to - 1)
    };
    if mask[2] <= mask[0] || mask[3] <= mask[1] {
        return false;
    }
    let mx = at(x, layer[0], layer[2], mask[0], mask[2]);
    let my = at(y, layer[1], layer[3], mask[1], mask[3]);
    image.pixels[(my as usize * image.width as usize + mx as usize) * 4 + 3] >= added::MASKED
}

/// The masks over the layers `found` whose pixels a recolour of `target` leaves alone, each with its layer: the pieces'
/// accents (docs/format.md §5.14.3), parts of a piece in a colour of their own; and the regions of other pieces in
/// them (§5.14.2), which are those pieces'.
fn kept_over<'a>(playback: &'a Map<String, Value>, target: &str, found: &[usize]) -> Vec<(usize, &'a Value)> {
    if !has_pieces(playback) {
        return Vec::new();
    }
    let all = layers(playback);
    let table = list(playback.get("pieces").and_then(|table| table.get("pieces")));
    // An accent's layer is the first of that name, as a name is read (docs/format.md §5.3).
    let accents = table.into_iter().flat_map(|piece| list(piece.get("accents"))).filter_map(|accent| {
        let layer = all.iter().position(|layer| field(layer, "name").is_some() && field(layer, "name") == field(accent, "layer"))?;
        found.contains(&layer).then_some((layer, accent.get("mask")?))
    });
    let others = found.iter().flat_map(|&index| {
        list(all[index].get("pieceRegions"))
            .into_iter()
            .filter(|region| field(region, "piece") != Some(target))
            .filter_map(move |region| Some((index, region.get("mask")?)))
    });
    accents.chain(others).collect()
}

fn cut_of(layer: &Value, width: u32, height: u32) -> Option<[u32; 4]> {
    rect_cut(layer.get("atlas")?, width, height)
}

/// The atlas pixels a cut's shares (a layer's `atlas`, a mask) cover.
fn rect_cut(rect: &Value, width: u32, height: u32) -> Option<[u32; 4]> {
    let share = |key: &str| rect.get(key)?.as_f64();
    Some(atlas::cut([share("x")?, share("y")?, share("w")?, share("h")?], width, height))
}

/// Every mask a version 9 playback holds (docs/format.md §5.14.4): the layers' `pieceRegions` and the pieces'
/// `accents`. Each is a cut of the atlas of its own, which no layer's cut nor other mask lies over.
fn masks(playback: &Map<String, Value>) -> Vec<&Value> {
    if !has_pieces(playback) {
        return Vec::new();
    }
    let regions = layers(playback).iter().flat_map(|layer| list(layer.get("pieceRegions")));
    let accents = list(playback.get("pieces").and_then(|table| table.get("pieces"))).into_iter().flat_map(|piece| list(piece.get("accents")));
    regions.chain(accents).filter_map(|holder| holder.get("mask")).collect()
}

fn list(value: Option<&Value>) -> Vec<&Value> {
    value.and_then(Value::as_array).map(|items| items.iter().collect()).unwrap_or_default()
}

fn recolor(
    playback: &mut Map<String, Value>,
    target: &str,
    by: recolor::Shift,
    work: &mut added::Work,
) -> Result<Outcome, EditError> {
    let found = match editable_or_held(playback, target) {
        Ok(found) => found,
        Err(skip) => return Ok(Outcome::Skipped(skip)),
    };
    let image = work.atlas()?;
    let (width, height) = (image.width, image.height);
    let all = layers(playback);
    let cut = |index: usize| cut_of(&all[index], width, height).ok_or_else(|| EditError::Manifest(format!("layer {index} has no atlas cut")));
    let cuts = found.iter().map(|index| cut(*index)).collect::<Result<Vec<_>, _>>()?;
    for index in (0..all.len()).filter(|index| !found.contains(index)) {
        let other = cut(index)?;
        if cuts.iter().any(|mine| atlas::overlaps(*mine, other)) {
            return Ok(Outcome::Skipped(Skip::SharedCut));
        }
    }
    // Its pixels in other layers (version 9's `pieceRegions`) turn with it.
    let Some(mut pixels) = region_pixels(all, &regions_of(playback, target, &found), image)? else {
        return Ok(Outcome::Skipped(Skip::SharedCut));
    };
    // Its accents, and other pieces' regions in its layers (version 9), keep their own colours.
    let kept: Vec<([u32; 4], [u32; 4])> = kept_over(playback, target, &found)
        .into_iter()
        .filter_map(|(layer, mask)| Some((cut_of(&all[layer], width, height)?, rect_cut(mask, width, height)?)))
        .collect();
    let inside = |cut: &[u32; 4], x: u32, y: u32| x >= cut[0] && x < cut[2] && y >= cut[1] && y < cut[3];
    let [x0, y0, x1, y1] = cuts.iter().fold([u32::MAX, u32::MAX, 0, 0], |[a, b, c, d], cut| {
        [a.min(cut[0]), b.min(cut[1]), c.max(cut[2]), d.max(cut[3])]
    });
    for y in y0..y1 {
        for x in x0..x1 {
            // Once per pixel, however many of the target's cuts cover it.
            if !cuts.iter().any(|cut| inside(cut, x, y)) {
                continue;
            }
            if kept.iter().any(|(layer, mask)| inside(layer, x, y) && masked(image, *layer, *mask, x, y)) {
                continue;
            }
            pixels.push((y as usize * width as usize + x as usize) * 4);
        }
    }
    for at in pixels {
        if image.pixels[at + 3] == 0 {
            continue;
        }
        let [r, g, b] = recolor::shift([image.pixels[at], image.pixels[at + 1], image.pixels[at + 2]], by);
        image.pixels[at..at + 3].copy_from_slice(&[r, g, b]);
    }
    Ok(Outcome::Done)
}

/// A layer's place in the stacking the player compares: its `z`, or its index where it gives none (docs/format.md
/// §5.3).
fn z_of(layer: &Value, index: usize) -> f64 {
    layer.get("z").and_then(Value::as_f64).unwrap_or(index as f64)
}

fn order(playback: &mut Map<String, Value>, target: &str, above: Option<&str>, below: Option<&str>) -> Outcome {
    let found = match editable(playback, target) {
        Ok(found) => found,
        Err(skip) => return Outcome::Skipped(skip),
    };
    let reference = above.or(below).expect("checked in record::check");
    let others = targets(playback, reference);
    if others.is_empty() || others.iter().any(|index| found.contains(index)) {
        return Outcome::Skipped(Skip::ReferenceMissing);
    }
    let pieces = has_pieces(playback);
    let mut all = layers(playback).clone();
    let moved: Vec<Value> = found.iter().map(|index| all[*index].clone()).collect();
    without(&mut all, &found);
    // The reference's layers and their stacking, with the target out of the list.
    let rest: Vec<usize> = all.iter().enumerate().filter(|(_, layer)| is_target(layer, reference, pieces)).map(|(index, _)| index).collect();
    match place(&mut all, moved, &rest, above.is_some()) {
        Ok(()) => {
            *layers_mut(playback) = all;
            Outcome::Done
        }
        Err(skip) => Outcome::Skipped(skip),
    }
}

/// Puts `moved` into `all` directly after the last of the layers `rest` (indices in `all`), or directly before the
/// first, each with a `z` evenly spaced between two bounds (docs/edit-record.md §4.3); nothing moves when a `z` would
/// leave the coordinates.
fn place(all: &mut Vec<Value>, moved: Vec<Value>, rest: &[usize], above: bool) -> Result<(), Skip> {
    let stacked: Vec<f64> = rest.iter().map(|index| z_of(&all[*index], *index)).collect();
    let count = moved.len();
    let (at, low, high) = if above {
        let at = rest[rest.len() - 1] + 1;
        let low = stacked.iter().copied().fold(f64::MIN, f64::max);
        let next = all.get(at).map(|layer| z_of(layer, at + count)).filter(|next| *next > low);
        (at, low, next.unwrap_or(low + 1.0))
    } else {
        let at = rest[0];
        let high = stacked.iter().copied().fold(f64::MAX, f64::min);
        let before = at.checked_sub(1).map(|index| z_of(&all[index], index)).filter(|before| *before < high);
        (at, before.unwrap_or(high - 1.0), high)
    };
    // The moved layers take places evenly between: over every layer of `above` (under every layer of `below`) and
    // under (over) the neighbour they now meet, so the player's comparisons agree with the drawing order.
    let places: Vec<f64> = (0..count).map(|step| low + (high - low) * (step + 1) as f64 / (count + 1) as f64).collect();
    if places.iter().any(|z| !z.is_finite() || z.abs() > 16384.0) {
        return Err(Skip::OutOfRange);
    }
    all.splice(at..at, moved);
    for (step, z) in places.into_iter().enumerate() {
        if let (Some(layer), Some(z)) = (all[at + step].as_object_mut(), Number::from_f64(z)) {
            layer.insert("z".into(), Value::Number(z));
        }
    }
    Ok(())
}

/// The most moving parts `partProfile` holds (docs/format.md §5.10).
pub const MAX_PARTS: usize = 64;

fn set_motion(playback: &mut Map<String, Value>, target: &str, motion: Option<&PartMotion>) -> Outcome {
    let found = match editable(playback, target) {
        Ok(found) => found,
        Err(skip) => return Outcome::Skipped(skip),
    };
    let all = layers(playback);
    let names: Vec<String> = found.iter().map(|index| field(&all[*index], "name").unwrap_or("").to_owned()).collect();
    let first = &all[found[0]];
    let rect = ["x", "y", "w", "h"].map(|key| first.get(key).and_then(Value::as_f64).unwrap_or(0.0));
    // The pieces the step sets as a whole: those every layer of which is the target's. A layer that names no piece is
    // of its role's class (docs/format.md §5.14.2).
    let piece = |layer: &Value| piece_of(layer, true).or_else(|| field(layer, "role")).map(str::to_owned);
    let mut whole: Vec<String> = if has_pieces(playback) { found.iter().filter_map(|index| piece(&all[*index])).collect() } else { Vec::new() };
    whole.sort_unstable();
    whole.dedup();
    whole.retain(|id| all.iter().enumerate().all(|(index, layer)| found.contains(&index) || piece(layer).as_deref() != Some(id)));
    let mine = |part: &Value| field(part, "layer").is_some_and(|layer| names.iter().any(|name| name == layer));
    let existing = playback.get("partProfile").and_then(|profile| profile.get("parts")).and_then(Value::as_array);
    if existing.is_some_and(|parts| parts.len() >= MAX_PARTS && motion.is_some() && !parts.iter().any(mine)) {
        return Outcome::Skipped(Skip::TooManyParts);
    }
    let profile = playback.entry("partProfile").or_insert_with(|| {
        serde_json::json!({ "version": 1, "source": "none", "parts": [] })
    });
    let Some(parts) = profile.get_mut("parts").and_then(Value::as_array_mut) else {
        return Outcome::Skipped(Skip::TargetMissing);
    };
    let number = |value: f64| Number::from_f64(value).map_or(Value::Null, Value::Number);
    let fields = motion.map(|motion| {
        [
            ("anchor", Value::Array(motion.anchor.iter().map(|value| number(*value)).collect())),
            ("bone", Value::String(motion.bone.clone())),
            ("motion", Value::String(motion.motion.name().into())),
            ("material", Value::String(motion.material.clone())),
            ("stiffness", number(motion.stiffness)),
            ("weight", number(motion.weight)),
        ]
    });
    match &fields {
        None => parts.retain(|part| !mine(part)),
        Some(fields) => {
            let mut any = false;
            for part in parts.iter_mut().filter(|part| mine(part)) {
                if let Some(part) = part.as_object_mut() {
                    for (key, value) in fields {
                        part.insert((*key).into(), value.clone());
                    }
                    any = true;
                }
            }
            if !any {
                // A part of its own: the whole layer is the part.
                let mut part = Map::new();
                part.insert("name".into(), Value::String(target.into()));
                part.insert("layer".into(), Value::String(names[0].clone()));
                part.insert("separate".into(), Value::Bool(true));
                let [x, y, w, h] = rect;
                part.insert("box".into(), Value::Array([x, y, x + w, y + h].into_iter().map(number).collect()));
                for (key, value) in fields {
                    part.insert((*key).into(), value.clone());
                }
                parts.push(Value::Object(part));
            }
        }
    }
    // The piece table says how a piece moves too (docs/format.md §5.14.3), and the two are written the same
    // (§5.14.5): the entry of each such piece the table lists takes the motion the parts took, or `null`.
    let motion = fields.map_or(Value::Null, |fields| Value::Object(fields.into_iter().map(|(key, value)| (key.to_owned(), value)).collect()));
    // An entry says a piece moves only where a part of it does: of two pieces one target names, the step may have
    // given a part to the first alone.
    let all = layers(playback);
    let parts = playback.get("partProfile").and_then(|profile| profile.get("parts")).and_then(Value::as_array);
    let moving = |id: &str| {
        let own = |part: &Value| found.iter().any(|index| piece(&all[*index]).as_deref() == Some(id) && field(part, "layer") == field(&all[*index], "name"));
        parts.is_some_and(|parts| parts.iter().any(own))
    };
    whole.retain(|id| motion.is_null() || moving(id));
    for id in &whole {
        if let Some(entry) = piece_entry_mut(playback, id) {
            entry.insert("motion".into(), motion.clone());
        }
    }
    Outcome::Done
}

/// `rename` (docs/edit-record.md §4.10): the table entry's `label`, marked as set by hand (`humanFields`).
fn rename(playback: &mut Map<String, Value>, target: &str, label: &str) -> Outcome {
    let entry = if has_pieces(playback) { piece_entry_mut(playback, target) } else { None };
    let Some(entry) = entry else { return Outcome::Skipped(Skip::TargetMissing) };
    entry.insert("label".into(), Value::String(label.into()));
    let fields = entry.entry("humanFields").or_insert_with(|| Value::Array(Vec::new()));
    if let Some(fields) = fields.as_array_mut()
        && !fields.iter().any(|name| name == "label")
    {
        fields.push(Value::String("label".into()));
    }
    Outcome::Done
}

#[cfg(test)]
mod tests;
