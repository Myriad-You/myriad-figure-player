//! One layer's picture: taken out as the atlas holds it (`layer_picture`), to be drawn on in another program, and put
//! back in its place (`replace`); docs/edit-record.md §4.9.

use serde_json::{Map, Value};
use sha2::{Digest, Sha256};

use crate::added::{ASSIGNED_FROM, Work};
use crate::{ARM_ROLES, EDITABLE_ROLES, EditError, Outcome, Skip, atlas, cut_of, field, has_pieces, layers, list, masks, piece_entry, piece_of, rect_cut};

/// A layer's picture as the atlas holds it, and where the layer is drawn.
#[derive(Debug, Clone, PartialEq)]
pub struct LayerPicture {
    /// The layer's cut, 8-bit RGBA, pixel for pixel, clear edges and all: what a `replace` step's image must be the
    /// size of.
    pub png: Vec<u8>,
    /// These pixels' fingerprint: a `replace` step's `of`.
    pub of: String,
    /// The canvas rectangle the picture is stretched over.
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

/// The picture of the layer named `name` (the first so named) in the package (`manifest`, the manifest's JSON with the
/// playback inside; `atlas`, its PNG), which is not changed: `None` when there is none. An editor takes it from the
/// package the steps before its `replace` leave, so that `of` is what `replace` finds there.
pub fn layer_picture(manifest: &[u8], atlas: &[u8], name: &str) -> Result<Option<LayerPicture>, EditError> {
    let manifest: Value = serde_json::from_slice(manifest).map_err(|error| EditError::Manifest(error.to_string()))?;
    let layers = manifest
        .get("anime25dPlayback")
        .and_then(|playback| playback.get("layers"))
        .and_then(Value::as_array)
        .ok_or_else(|| EditError::Manifest("no anime25dPlayback.layers".into()))?;
    let Some(layer) = layers.iter().find(|layer| field(layer, "name") == Some(name)) else { return Ok(None) };
    let image = atlas::read(atlas).map_err(EditError::Atlas)?;
    let cut = cut_of(layer, image.width, image.height).ok_or_else(|| EditError::Manifest(format!("layer {name} has no atlas cut")))?;
    let picture = taken(&image, cut);
    let number = |key: &str| layer.get(key).and_then(Value::as_f64).unwrap_or(0.0);
    Ok(Some(LayerPicture {
        of: fingerprint(&picture),
        png: atlas::write(&picture).map_err(EditError::Atlas)?,
        x: number("x"),
        y: number("y"),
        w: number("w"),
        h: number("h"),
    }))
}

/// `replace` (docs/edit-record.md §4.9).
pub(crate) fn replace(playback: &Map<String, Value>, work: &mut Work, target: &str, of: &str, image: &str) -> Result<Outcome, EditError> {
    // An image the host did not supply is an error whatever the package: the record cannot be applied as written.
    let picture = work.image(image)?;
    let skip = |skip: Skip| Ok(Outcome::Skipped(skip));
    let pieces = has_pieces(playback);
    let all = layers(playback);
    let Some(found) = all.iter().position(|layer| field(layer, "name") == Some(target)) else {
        return skip(Skip::TargetMissing);
    };
    let layer = &all[found];
    let role = field(layer, "role").unwrap_or("");
    let body = piece_of(layer, pieces).and_then(|piece| piece_entry(playback, piece)).is_some_and(|entry| field(entry, "kind") == Some("body"));
    if ![&EDITABLE_ROLES[..], &ASSIGNED_FROM, &ARM_ROLES].iter().any(|roles| roles.contains(&role)) || body {
        return skip(Skip::NotEditable);
    }
    if pieces && !list(layer.get("pieceRegions")).is_empty() {
        return skip(Skip::HoldsPieces);
    }
    let atlas = work.atlas()?;
    let (width, height) = (atlas.width, atlas.height);
    let cut = |index: usize| cut_of(&all[index], width, height).ok_or_else(|| EditError::Manifest(format!("layer {index} has no atlas cut")));
    let own = cut(found)?;
    for index in (0..all.len()).filter(|index| *index != found) {
        if atlas::overlaps(own, cut(index)?) {
            return skip(Skip::SharedCut);
        }
    }
    // A mask is read by its pixels' alpha, which the picture would write over (docs/format.md §5.14.4).
    if masks(playback).into_iter().filter_map(|mask| rect_cut(mask, width, height)).any(|mask| atlas::overlaps(own, mask)) {
        return skip(Skip::SharedCut);
    }
    let now = taken(atlas, own);
    if fingerprint(&now) != of {
        return skip(Skip::PictureChanged);
    }
    if [picture.width, picture.height] != [now.width, now.height] {
        return skip(Skip::PictureSize);
    }
    if picture.pixels != now.pixels {
        atlas::copy(atlas, &picture, [own[0], own[1]]);
        work.touched = true;
    }
    Ok(Outcome::Done)
}

/// The pixels of `cut`, as an image of their own.
fn taken(image: &atlas::Atlas, [x0, y0, x1, y1]: [u32; 4]) -> atlas::Atlas {
    let at = |x: u32, y: u32| (y as usize * image.width as usize + x as usize) * 4;
    let pixels = (y0..y1).flat_map(|y| image.pixels[at(x0, y)..at(x1, y)].iter().copied()).collect();
    atlas::Atlas { width: x1 - x0, height: y1 - y0, pixels }
}

/// A picture told apart from another: the SHA-256 of its width and height (32-bit, little-endian) and its pixels by
/// rows (R, G, B, A), a wholly clear one's colour, which nothing draws, taken as 0; 64 lowercase hex digits.
fn fingerprint(picture: &atlas::Atlas) -> String {
    let mut digest = Sha256::new();
    digest.update(picture.width.to_le_bytes());
    digest.update(picture.height.to_le_bytes());
    let mut pixels = picture.pixels.clone();
    for pixel in pixels.as_chunks_mut::<4>().0.iter_mut().filter(|pixel| pixel[3] == 0) {
        pixel.fill(0);
    }
    digest.update(&pixels);
    digest.finalize().iter().map(|byte| format!("{byte:02x}")).collect()
}
