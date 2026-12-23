//! The steps that add to a package rather than change what it has: a new piece from an image (`add`), pixels of a
//! layer moved into a layer of their own (`assign`), and a joint put elsewhere (`joint`); docs/edit-record.md §4.5–4.7.
//! New pixels go into the atlas where nothing else is cut, or, when there is no room, below what it holds, the atlas
//! grown and every cut's shares written again for its new size.

use serde_json::{Map, Number, Value, json};

use crate::record::{Mount, piece_side, role_group};
use crate::{
    EDITABLE_ROLES, EditError, Images, MAX_PARTS, Outcome, PartMotion, Skip, atlas, cut_of, draw_as, editable, field,
    has_pieces, image_id, layers, layers_mut, masks, piece_entry, piece_of, place, rect_cut, set_motion, targets,
};

/// The most layers a playback holds (docs/format.md §5.3, the rig contract's `limits.maxParts`).
pub const MAX_LAYERS: usize = 128;

/// The largest atlas the format stores, a side (docs/format.md §7).
const MAX_ATLAS_EDGE: u32 = 8192;

/// The most the layers' cuts may cover of the atlas, together (docs/format.md §5.12).
const MAX_ATLAS_COVER: f64 = 4.0;

/// The atlas as the steps leave it, read when a step first needs its pixels, and the images they read.
pub(crate) struct Work<'a> {
    png: &'a [u8],
    images: &'a dyn Images,
    pub(crate) pixels: Option<atlas::Atlas>,
    /// Whether a step changed a pixel: else the atlas's bytes stand.
    pub(crate) touched: bool,
    /// The rig manifest's parts' texture rectangles in the atlas, as shares of its size before any step.
    reserved: Vec<[f64; 4]>,
    /// The atlas's size before any step, once read.
    original: Option<[u32; 2]>,
}

impl<'a> Work<'a> {
    pub(crate) fn new(png: &'a [u8], images: &'a dyn Images, reserved: Vec<[f64; 4]>) -> Self {
        Work { png, images, pixels: None, touched: false, reserved, original: None }
    }

    /// The atlas's pixels as the steps have left them, read from the package's PNG the first time.
    pub(crate) fn atlas(&mut self) -> Result<&mut atlas::Atlas, EditError> {
        if self.pixels.is_none() {
            let read = atlas::read(self.png).map_err(EditError::Atlas)?;
            self.original = Some([read.width, read.height]);
            self.pixels = Some(read);
        }
        Ok(self.pixels.as_mut().expect("read above"))
    }

    /// The image the store holds under `hash`, checked to be that image.
    pub(crate) fn image(&self, hash: &str) -> Result<atlas::Atlas, EditError> {
        let bytes = self.images.png(hash).ok_or_else(|| EditError::Image(format!("{hash} was not supplied")))?;
        if image_id(&bytes) != hash {
            return Err(EditError::Image(format!("the bytes supplied as {hash} are another image")));
        }
        let image = atlas::read(&bytes).map_err(|error| EditError::Image(format!("{hash}: {error}")))?;
        if image.width > MAX_ATLAS_EDGE || image.height > MAX_ATLAS_EDGE {
            return Err(EditError::Image(format!("{hash} is larger than 8192 a side")));
        }
        Ok(image)
    }

    /// The atlas pixels new cuts keep off: every layer's cut, every mask (docs/format.md §5.14.4: its pixels are its
    /// own), and the rig manifest's parts' rectangles.
    fn occupied(&self, playback: &Map<String, Value>) -> Result<Vec<[u32; 4]>, EditError> {
        let image = self.pixels.as_ref().expect("read before");
        let [width, height] = self.original.expect("read before");
        let mut taken = Vec::new();
        for (index, layer) in layers(playback).iter().enumerate() {
            taken.push(cut_of(layer, image.width, image.height).ok_or_else(|| EditError::Manifest(format!("layer {index} has no atlas cut")))?);
        }
        for mask in masks(playback) {
            taken.push(rect_cut(mask, image.width, image.height).ok_or_else(|| EditError::Manifest("a mask is not a cut of the atlas".into()))?);
        }
        for [u0, v0, u1, v1] in &self.reserved {
            let pixels = |share: f64, edge: u32, up: bool| {
                let value = share * f64::from(edge);
                (if up { value.ceil() } else { value.floor() }).clamp(0.0, f64::from(edge)) as u32
            };
            taken.push([pixels(*u0, width, false), pixels(*v0, height, false), pixels(*u1, width, true), pixels(*v1, height, true)]);
        }
        Ok(taken)
    }

    /// Where a cut of `size` pixels goes: its corner, and the atlas's size once it is there (grown, when it had no
    /// room); `None` when it cannot hold it.
    pub(crate) fn room(&self, playback: &Map<String, Value>, size: [u32; 2]) -> Result<Option<Room>, EditError> {
        let image = self.pixels.as_ref().expect("read before");
        let taken = self.occupied(playback)?;
        let room = match atlas::find_room([image.width, image.height], &taken, size) {
            Some(corner) => Room { corner, atlas: [image.width, image.height] },
            None => {
                // Below everything, the atlas as wide as it was or as the cut.
                let grown = [image.width.max(size[0]), image.height + atlas::GUTTER + size[1]];
                if grown[0] > MAX_ATLAS_EDGE || grown[1] > MAX_ATLAS_EDGE {
                    return Ok(None);
                }
                // Written again for a new size, a cut between pixels could round to other pixels than it did.
                let cuts = layers(playback).iter().filter_map(|layer| layer.get("atlas")).chain(masks(playback));
                if !cuts.into_iter().all(|cut| on_whole_pixels(cut, [image.width, image.height])) {
                    return Ok(None);
                }
                Room { corner: [0, image.height + atlas::GUTTER], atlas: grown }
            }
        };
        // The cuts' shares of the atlas, the masks' with them, and this one, within what the format allows.
        let mut cover = f64::from(size[0]) * f64::from(size[1]) / (f64::from(room.atlas[0]) * f64::from(room.atlas[1]));
        let cuts = layers(playback).iter().filter_map(|layer| layer.get("atlas")).chain(masks(playback));
        for cut in cuts {
            let share = |key: &str| cut.get(key).and_then(Value::as_f64).unwrap_or(0.0);
            cover += share("w") * share("h") * f64::from(image.width) * f64::from(image.height)
                / (f64::from(room.atlas[0]) * f64::from(room.atlas[1]));
        }
        Ok((cover <= MAX_ATLAS_COVER).then_some(room))
    }

    /// Puts `image` into the atlas at `room`, growing it first if `room` says so: the cut and the gutter about it
    /// cleared, then the image's pixels as they are.
    pub(crate) fn put(&mut self, room: Room, image: &atlas::Atlas) {
        let target = self.pixels.as_mut().expect("read before");
        if [target.width, target.height] != room.atlas {
            atlas::grow(target, room.atlas);
        }
        let [x, y] = room.corner;
        atlas::clear(target, [
            x.saturating_sub(atlas::GUTTER),
            y.saturating_sub(atlas::GUTTER),
            x + image.width + atlas::GUTTER,
            y + image.height + atlas::GUTTER,
        ]);
        atlas::copy(target, image, [x, y]);
        self.touched = true;
    }

    /// When a step grew the atlas: the manifest's own record of the atlas's size (`textures[0]`), and the texture
    /// coordinates of its parts drawn from it, for the atlas as it now is. A share of the old size is the same pixel
    /// of the new.
    pub(crate) fn regrid_manifest(&self, manifest: &mut Value) {
        let (Some([width, height]), Some(image)) = (self.original, self.pixels.as_ref()) else { return };
        if [width, height] == [image.width, image.height] {
            return;
        }
        let texture = manifest.get("textures").and_then(|textures| textures.get(0)).and_then(|texture| field(texture, "id")).map(str::to_owned);
        if let Some(texture) = manifest.get_mut("textures").and_then(|textures| textures.get_mut(0)).and_then(Value::as_object_mut) {
            for (key, edge) in [("width", image.width), ("height", image.height)] {
                if texture.contains_key(key) {
                    texture.insert(key.into(), json!(edge));
                }
            }
        }
        let Some(parts) = manifest.get_mut("parts").and_then(Value::as_array_mut) else { return };
        for part in parts.iter_mut().filter(|part| texture.is_some() && field(part, "textureId") == texture.as_deref()) {
            for vertex in part.get_mut("vertices").and_then(Value::as_array_mut).into_iter().flatten() {
                if let Some(uv) = vertex.get_mut("uv").and_then(Value::as_object_mut) {
                    for (key, [old, new]) in [("x", [width, image.width]), ("y", [height, image.height])] {
                        rescale(uv, key, old, new);
                    }
                }
            }
        }
    }
}

/// A share of an edge of `old` pixels written again for one of `new`: `(share × old) / new`, in double precision. A
/// zero, and what is not a number, stay as written.
fn rescale(object: &mut Map<String, Value>, key: &str, old: u32, new: u32) {
    let Some(value) = object.get(key).and_then(Value::as_f64) else { return };
    if value == 0.0 || old == new {
        return;
    }
    if let Some(number) = Number::from_f64(value * f64::from(old) / f64::from(new)) {
        object.insert(key.into(), Value::Number(number));
    }
}

/// How far a cut may lie from a whole pixel, in pixels, and still be taken for one: past what a share kept to six
/// places or in single precision loses, well short of a cut truly between pixels.
const WHOLE: f64 = 1e-3;

/// Whether a cut (a layer's `atlas`, a mask) lies on whole pixels of an atlas of `edges` (docs/format.md §7: writers
/// place them so).
fn on_whole_pixels(cut: &Value, [width, height]: [u32; 2]) -> bool {
    [("x", width), ("w", width), ("y", height), ("h", height)].into_iter().all(|(key, edge)| {
        cut.get(key).and_then(Value::as_f64).is_some_and(|share| {
            let pixels = share * f64::from(edge);
            (pixels - pixels.round()).abs() <= WHOLE
        })
    })
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Room {
    pub(crate) corner: [u32; 2],
    pub(crate) atlas: [u32; 2],
}

/// The rig manifest's parts' texture rectangles in the atlas (`textures[0]`), as shares: `[u0, v0, u1, v1]`.
pub(crate) fn reserved(manifest: &Value) -> Vec<[f64; 4]> {
    let texture = manifest.get("textures").and_then(|textures| textures.get(0)).and_then(|texture| field(texture, "id"));
    let Some(parts) = manifest.get("parts").and_then(Value::as_array) else { return Vec::new() };
    parts
        .iter()
        .filter(|part| texture.is_some() && field(part, "textureId") == texture)
        .filter_map(|part| {
            let vertices = part.get("vertices")?.as_array()?;
            let mut bounds = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
            for uv in vertices.iter().filter_map(|vertex| vertex.get("uv")) {
                let (Some(u), Some(v)) = (uv.get("x").and_then(Value::as_f64), uv.get("y").and_then(Value::as_f64)) else { continue };
                bounds = [bounds[0].min(u), bounds[1].min(v), bounds[2].max(u), bounds[3].max(v)];
            }
            (bounds[0] <= bounds[2] && bounds[1] <= bounds[3]).then_some(bounds)
        })
        .collect()
}

/// The layers what is mounted rides: of a body part, those of its first role that has any (of its side, or of none);
/// of a piece, its layers (docs/edit-record.md §2).
fn mount_layers(playback: &Map<String, Value>, mount: &Mount) -> Vec<usize> {
    match mount {
        Mount::Body { roles, side, .. } => {
            for role in *roles {
                let found: Vec<usize> = layers(playback)
                    .iter()
                    .enumerate()
                    .filter(|(_, layer)| field(layer, "role") == Some(role))
                    .filter(|(_, layer)| side.is_none() || field(layer, "side").is_none_or(|own| Some(own) == *side))
                    .map(|(index, _)| index)
                    .collect();
                if !found.is_empty() {
                    return found;
                }
            }
            Vec::new()
        }
        Mount::Piece(id) => targets(playback, id),
    }
}

/// The depth the import tool gives a role (docs/format.md §5.3.1), for an added piece's head-turn parallax.
fn conventional_depth(role: &str) -> f64 {
    match role {
        "headwear" => 1.2,
        "earwear" => 0.97,
        _ => 1.0,
    }
}

pub(crate) fn number(value: f64) -> Value {
    Number::from_f64(value).map_or(Value::Null, Value::Number)
}

/// A cut's place in the atlas, as shares of its size.
pub(crate) fn shares([x, y]: [u32; 2], [w, h]: [u32; 2], [width, height]: [u32; 2]) -> Value {
    json!({
        "x": number(f64::from(x) / f64::from(width)),
        "y": number(f64::from(y) / f64::from(height)),
        "w": number(f64::from(w) / f64::from(width)),
        "h": number(f64::from(h) / f64::from(height)),
    })
}

/// The layers, with every cut's shares written for an atlas of `to` pixels that was `from`, each cut on whole pixels
/// (`Work::room` grows no atlas with a cut that is not): the whole pixels it was on, divided by the new size. From
/// version 9 (`pieces`) the masks of their `pieceRegions` are written so with them (docs/format.md §5.14.4); the
/// table's are `regrid_accents`'. Before it those fields mean nothing and are carried as they are (§2.5).
pub(crate) fn regridded(all: &[Value], from: [u32; 2], to: [u32; 2], pieces: bool) -> Vec<Value> {
    let mut all = all.to_vec();
    if from == to {
        return all;
    }
    for layer in &mut all {
        if let Some(cut) = layer.get_mut("atlas") {
            regrid(cut, from, to);
        }
        let regions = layer.get_mut("pieceRegions").filter(|_| pieces).and_then(Value::as_array_mut);
        for region in regions.into_iter().flatten() {
            if let Some(mask) = region.get_mut("mask") {
                regrid(mask, from, to);
            }
        }
    }
    all
}

/// The masks of the piece table's accents written for an atlas of `to` pixels that was `from`, as `regridded` writes
/// the layers'.
pub(crate) fn regrid_accents(playback: &mut Map<String, Value>, from: [u32; 2], to: [u32; 2]) {
    if from == to || !has_pieces(playback) {
        return;
    }
    let pieces = playback.get_mut("pieces").and_then(|table| table.get_mut("pieces")).and_then(Value::as_array_mut);
    for piece in pieces.into_iter().flatten() {
        for accent in piece.get_mut("accents").and_then(Value::as_array_mut).into_iter().flatten() {
            if let Some(mask) = accent.get_mut("mask") {
                regrid(mask, from, to);
            }
        }
    }
}

/// A cut's shares written for an atlas of `to` pixels that was `from`.
fn regrid(cut: &mut Value, from: [u32; 2], to: [u32; 2]) {
    let Some(cut) = cut.as_object_mut() else { return };
    for (key, old, new) in [("x", from[0], to[0]), ("w", from[0], to[0]), ("y", from[1], to[1]), ("h", from[1], to[1])] {
        let Some(share) = cut.get(key).and_then(Value::as_f64) else { continue };
        if share == 0.0 || old == new {
            continue;
        }
        cut.insert(key.into(), number((share * f64::from(old)).round() / f64::from(new)));
    }
}

/// The classes whose layers the player carries on what they are worn on, reading their `mount` (docs/format.md §5.3.7).
const MOUNTED_CLASSES: [&str; 5] = ["headwear", "eyewear", "earwear", "neckwear", "objects"];

/// The most pieces the table lists (docs/format.md §5.14.3).
pub const MAX_PIECES: usize = 128;

/// Whether the piece table has room for one more.
fn table_full(playback: &Map<String, Value>) -> bool {
    has_pieces(playback)
        && playback.get("pieces").and_then(|table| table.get("pieces")).and_then(Value::as_array).is_some_and(|pieces| pieces.len() >= MAX_PIECES)
}

/// The piece table's entry for a piece a step made (playback version 9 on: docs/edit-record.md §2).
fn table_entry(playback: &mut Map<String, Value>, id: &str, label: &str, mount: Option<&str>, motion: Option<&PartMotion>) {
    let class = crate::record::piece_class(id).unwrap_or(id);
    let kind = if class == "skin" {
        "body"
    } else if crate::ADDED_ROLES.contains(&class) || class == "eyewear" {
        "accessory"
    } else {
        "garment"
    };
    let mut entry = json!({
        "id": id, "label": label, "kind": kind, "side": piece_side(id), "host": mount, "source": "human",
        "motion": motion.map(|motion| json!({
            "motion": motion.motion.name(), "anchor": [number(motion.anchor[0]), number(motion.anchor[1])],
            "bone": motion.bone, "material": motion.material,
            "stiffness": number(motion.stiffness), "weight": number(motion.weight),
        })),
    });
    // It follows its host where the player reads a mount on its layers (docs/format.md §5.14.5); a garment's are
    // played by its family's key whatever the table says, so it keeps the default.
    if mount.is_some() && MOUNTED_CLASSES.contains(&class) {
        entry["follow"] = json!("host");
    }
    let table = playback.entry("pieces").or_insert_with(|| json!({ "version": 1, "pieces": [] }));
    if let Some(pieces) = table.get_mut("pieces").and_then(Value::as_array_mut) {
        pieces.push(entry);
    }
}

/// Where a new layer is stacked: directly over (`above`) or under the layers `name` is.
pub(crate) struct Reference<'a> {
    pub name: &'a str,
    pub above: bool,
}

pub(crate) struct Addition<'a> {
    pub target: &'a str,
    pub label: &'a str,
    pub image: &'a str,
    pub at: [f64; 2],
    pub mount: &'a str,
    pub reference: Reference<'a>,
    pub motion: Option<&'a PartMotion>,
}

/// `add` (docs/edit-record.md §4.5).
pub(crate) fn add(playback: &mut Map<String, Value>, work: &mut Work, step: Addition) -> Result<Outcome, EditError> {
    // An image the host did not supply is an error whatever the package: the record cannot be applied as written.
    let image = work.image(step.image)?;
    let id = step.target;
    let skip = |skip: Skip| Ok(Outcome::Skipped(skip));
    let pieces = has_pieces(playback);
    if !targets(playback, id).is_empty() || (pieces && piece_entry(playback, id).is_some()) {
        return skip(Skip::Exists);
    }
    let rest = targets(playback, step.reference.name);
    if rest.is_empty() {
        return skip(Skip::ReferenceMissing);
    }
    let mount = Mount::read(step.mount).expect("checked in record::check");
    let on = mount_layers(playback, &mount);
    if on.is_empty() {
        return skip(Skip::MountMissing);
    }
    if layers(playback).len() >= MAX_LAYERS {
        return skip(Skip::TooManyLayers);
    }
    if table_full(playback) {
        return skip(Skip::TooManyPieces);
    }
    if step.motion.is_some() {
        // As `motion` adds a part: into the profile's list, a profile made where there is none.
        match playback.get("partProfile").map(|profile| profile.get("parts").and_then(Value::as_array)) {
            Some(None) => return skip(Skip::TargetMissing),
            Some(Some(parts)) if parts.len() >= MAX_PARTS => return skip(Skip::TooManyParts),
            _ => {}
        }
    }
    work.atlas()?;
    let size = [image.width, image.height];
    let Some(room) = work.room(playback, size)? else { return skip(Skip::AtlasFull) };
    let role = crate::record::piece_class(id).expect("checked in record::check");
    let group = role_group(role)
        .or(mount.group())
        .or_else(|| field(&layers(playback)[on[0]], "group"))
        .unwrap_or("body");
    let mut layer = json!({
        "name": id, "role": role, "depth": conventional_depth(role), "group": group, "phys": null, "fade": null,
        "side": piece_side(id), "x": number(step.at[0]), "y": number(step.at[1]),
        "w": image.width, "h": image.height, "atlas": shares(room.corner, size, room.atlas), "strands": [],
        "mount": step.mount,
    });
    if pieces {
        layer["piece"] = json!(id);
    }
    let current = work.pixels.as_ref().map(|pixels| [pixels.width, pixels.height]).expect("read above");
    let mut all = regridded(layers(playback), current, room.atlas, pieces);
    if let Err(skip) = place(&mut all, vec![layer], &rest, step.reference.above) {
        return Ok(Outcome::Skipped(skip));
    }
    *layers_mut(playback) = all;
    regrid_accents(playback, current, room.atlas);
    work.put(room, &image);
    if pieces {
        table_entry(playback, id, step.label, Some(step.mount), step.motion);
    }
    if let Some(motion) = step.motion {
        // Checked above: it adds the part.
        set_motion(playback, id, Some(motion));
    }
    Ok(Outcome::Done)
}

pub(crate) struct Assignment<'a> {
    pub target: &'a str,
    pub label: Option<&'a str>,
    pub from: &'a str,
    pub mask: &'a str,
    pub at: [f64; 2],
    pub mount: Option<&'a str>,
}

/// The roles `assign` takes pixels from: what is worn or held, and the hair, which an accessory is often left in.
pub(crate) const ASSIGNED_FROM: [&str; 2] = ["front-hair", "back-hair"];

/// A mask's pixel is in it from this alpha on.
pub(crate) const MASKED: u8 = 128;

/// A layer's canvas rectangle.
fn rect_of(layer: &Value) -> [f64; 4] {
    ["x", "y", "w", "h"].map(|key| layer.get(key).and_then(Value::as_f64).unwrap_or(0.0))
}

/// Which of the atlas pixels of `layer`'s cut (`own`) are under `mask`, an image placed 1:1 with its corner `at` on the
/// canvas: those whose middle is drawn over one of its pixels that is in it.
pub(crate) fn under_mask<'m>(layer: &Value, own: [u32; 4], mask: &'m atlas::Atlas, at: [f64; 2]) -> impl Fn(u32, u32) -> bool + use<'m> {
    let rect = rect_of(layer);
    let [x0, y0, x1, y1] = own;
    let [across, down] = [f64::from(x1 - x0), f64::from(y1 - y0)];
    move |u: u32, v: u32| {
        let px = rect[0] + (f64::from(u - x0) + 0.5) / across * rect[2] - at[0];
        let py = rect[1] + (f64::from(v - y0) + 0.5) / down * rect[3] - at[1];
        if px < 0.0 || py < 0.0 || px >= f64::from(mask.width) || py >= f64::from(mask.height) {
            return false;
        }
        mask.pixels[(py as usize * mask.width as usize + px as usize) * 4 + 3] >= MASKED
    }
}

/// `assign` (docs/edit-record.md §4.6).
pub(crate) fn assign(playback: &mut Map<String, Value>, work: &mut Work, step: Assignment) -> Result<Outcome, EditError> {
    let mask = work.image(step.mask)?;
    let skip = |skip: Skip| Ok(Outcome::Skipped(skip));
    let pieces = has_pieces(playback);
    let all = layers(playback);
    let Some(source) = all.iter().position(|layer| field(layer, "name") == Some(step.from)) else {
        return skip(Skip::ReferenceMissing);
    };
    let from = &all[source];
    let role = field(from, "role").unwrap_or("");
    let body = piece_of(from, pieces).and_then(|piece| piece_entry(playback, piece)).is_some_and(|entry| field(entry, "kind") == Some("body"));
    if !(EDITABLE_ROLES.contains(&role) || ASSIGNED_FROM.contains(&role)) || body {
        return skip(Skip::NotEditable);
    }
    // What the pixels join: a new piece, or the layers of one the package has.
    let joined = match step.label {
        Some(_) => {
            if !targets(playback, step.target).is_empty() || (pieces && piece_entry(playback, step.target).is_some()) {
                return skip(Skip::Exists);
            }
            let mount = step.mount.map(|mount| Mount::read(mount).expect("checked in record::check"));
            if mount.is_some_and(|mount| mount_layers(playback, &mount).is_empty()) {
                return skip(Skip::MountMissing);
            }
            if table_full(playback) {
                return skip(Skip::TooManyPieces);
            }
            None
        }
        None => match editable(playback, step.target) {
            Ok(found) => Some(found[0]),
            Err(why) => return skip(why),
        },
    };
    if all.len() >= MAX_LAYERS {
        return skip(Skip::TooManyLayers);
    }
    let image = work.atlas()?;
    let (width, height) = (image.width, image.height);
    let all = layers(playback);
    let cut = |index: usize| cut_of(&all[index], width, height).ok_or_else(|| EditError::Manifest(format!("layer {index} has no atlas cut")));
    let own = cut(source)?;
    for index in (0..all.len()).filter(|index| *index != source) {
        if atlas::overlaps(own, cut(index)?) {
            return skip(Skip::SharedCut);
        }
    }
    // A mask is read by its pixels' alpha, which the taken pixels lose: none may lie over them (docs/format.md §5.14.4).
    if masks(playback).into_iter().filter_map(|mask| rect_cut(mask, width, height)).any(|mask| atlas::overlaps(own, mask)) {
        return skip(Skip::SharedCut);
    }
    let masked = under_mask(from, own, &mask, step.at);
    let rect = rect_of(from);
    let [x0, y0, x1, y1] = own;
    let [across, down] = [f64::from(x1 - x0), f64::from(y1 - y0)];
    let mut taken = Vec::new();
    let mut bounds = [u32::MAX, u32::MAX, 0, 0];
    for v in y0..y1 {
        for u in x0..x1 {
            if image.pixels[(v as usize * width as usize + u as usize) * 4 + 3] != 0 && masked(u, v) {
                taken.push([u, v]);
                bounds = [bounds[0].min(u), bounds[1].min(v), bounds[2].max(u + 1), bounds[3].max(v + 1)];
            }
        }
    }
    if taken.is_empty() {
        return skip(Skip::MaskEmpty);
    }
    let size = [bounds[2] - bounds[0], bounds[3] - bounds[1]];
    let mut moved = atlas::Atlas { width: size[0], height: size[1], pixels: vec![0; size[0] as usize * size[1] as usize * 4] };
    for [u, v] in &taken {
        let at = (*v as usize * width as usize + *u as usize) * 4;
        let to = ((v - bounds[1]) as usize * size[0] as usize + (u - bounds[0]) as usize) * 4;
        moved.pixels[to..to + 4].copy_from_slice(&image.pixels[at..at + 4]);
    }
    let Some(room) = work.room(playback, size)? else { return skip(Skip::AtlasFull) };
    // The new layer covers the canvas the taken pixels did, at the source's scale.
    let canvas = [
        rect[0] + f64::from(bounds[0] - x0) / across * rect[2],
        rect[1] + f64::from(bounds[1] - y0) / down * rect[3],
        f64::from(size[0]) / across * rect[2],
        f64::from(size[1]) / down * rect[3],
    ];
    let all = layers(playback);
    let from = &all[source];
    let mut layer = Map::new();
    match joined {
        Some(member) => {
            // A layer of the piece: drawn and moved as its first layer is.
            let like = &all[member];
            for key in ["role", "depth", "group", "phys", "fade", "side", "mount"] {
                if let Some(value) = like.get(key) {
                    layer.insert(key.into(), value.clone());
                }
            }
            if let Some(piece) = piece_of(like, pieces) {
                layer.insert("piece".into(), json!(piece));
            }
            let taken_names = |name: &str| all.iter().any(|layer| field(layer, "name") == Some(name));
            let name = std::iter::once(format!("{}.brush", step.target))
                .chain(('b'..='z').map(|letter| format!("{}.brush-{letter}", step.target)))
                .find(|name| !taken_names(name));
            let Some(name) = name else { return skip(Skip::Exists) };
            layer.insert("name".into(), json!(name));
        }
        None => {
            // A piece of its own: at the source's depth, so it is where its pixels were as the head turns.
            let role = crate::record::piece_class(step.target).expect("checked in record::check");
            let mount = step.mount.and_then(Mount::read);
            let group = role_group(role).or(mount.and_then(|mount| mount.group())).or_else(|| field(from, "group")).unwrap_or("body");
            layer.insert("name".into(), json!(step.target));
            layer.insert("role".into(), json!(role));
            layer.insert("depth".into(), from.get("depth").cloned().unwrap_or(json!(1)));
            layer.insert("group".into(), json!(group));
            layer.insert("phys".into(), Value::Null);
            layer.insert("fade".into(), Value::Null);
            layer.insert("side".into(), json!(piece_side(step.target)));
            // From version 9 only where the player reads it: a garment's layer is played as its role's family whatever
            // it says, and the table keeps what it is worn on as its `host`. Before, as it always was.
            if let Some(mount) = step.mount.filter(|_| !pieces || MOUNTED_CLASSES.contains(&role)) {
                layer.insert("mount".into(), json!(mount));
            }
            if pieces {
                layer.insert("piece".into(), json!(step.target));
            }
        }
    }
    for (key, value) in ["x", "y", "w", "h"].into_iter().zip(canvas) {
        layer.insert(key.into(), number(value));
    }
    layer.insert("atlas".into(), shares(room.corner, size, room.atlas));
    layer.insert("strands".into(), json!([]));
    let name = layer.get("name").and_then(Value::as_str).unwrap_or("").to_owned();
    let like = joined.and_then(|member| field(&all[member], "name")).unwrap_or(step.from).to_owned();
    let mut all = regridded(all, [width, height], room.atlas, pieces);
    // Drawn directly over the layer it was taken from, where its pixels were.
    if let Err(skip) = place(&mut all, vec![Value::Object(layer)], &[source], true) {
        return Ok(Outcome::Skipped(skip));
    }
    *layers_mut(playback) = all;
    draw_as(playback, &name, step.from, &like);
    regrid_accents(playback, [width, height], room.atlas);
    let image = work.pixels.as_mut().expect("read above");
    for [u, v] in &taken {
        let at = (*v as usize * width as usize + *u as usize) * 4;
        image.pixels[at..at + 4].fill(0);
    }
    work.put(room, &moved);
    if let (Some(label), true) = (step.label, pieces) {
        table_entry(playback, step.target, label, step.mount, None);
    }
    Ok(Outcome::Done)
}

/// `joint` (docs/edit-record.md §4.7): the skeleton's joint at a new place, its confidence kept; a joint the
/// skeleton does not list is listed, and a package without a skeleton gets one.
pub(crate) fn joint(playback: &mut Map<String, Value>, name: &str, x: f64, y: f64) -> Outcome {
    let Some(anchors) = playback.get_mut("anchors").and_then(Value::as_object_mut) else {
        return Outcome::Skipped(Skip::TargetMissing);
    };
    let skeleton = anchors.entry("skeleton").or_insert_with(|| json!({ "model": "edit-record", "joints": {} }));
    let Some(joints) = skeleton.get_mut("joints").and_then(Value::as_object_mut) else {
        return Outcome::Skipped(Skip::TargetMissing);
    };
    let Some(joint) = joints.entry(name).or_insert_with(|| json!({ "score": 1 })).as_object_mut() else {
        return Outcome::Skipped(Skip::TargetMissing);
    };
    joint.insert("x".into(), number(x));
    joint.insert("y".into(), number(y));
    Outcome::Done
}
