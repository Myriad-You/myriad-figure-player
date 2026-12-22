//! `region` (docs/edit-record.md §4.11): which of an arm layer's pixels are a piece's, the sleeve in a picture of the arm.

use serde_json::{Map, Value, json};

use crate::added::{MAX_PIECES, Work, regrid_accents, regridded, shares, under_mask};
use crate::{ARM_ROLES, EditError, Outcome, Skip, atlas, cut_of, editable_or_held, field, has_pieces, layers, layers_mut, list, masked, rect_cut};

/// A `region` step's fields.
pub(crate) struct Region<'a> {
    pub(crate) target: &'a str,
    pub(crate) layer: &'a str,
    pub(crate) mask: &'a str,
    pub(crate) at: [f64; 2],
}

pub(crate) fn region(playback: &mut Map<String, Value>, work: &mut Work, step: Region) -> Result<Outcome, EditError> {
    // An image the host did not supply is an error whatever the package: the record cannot be applied as written.
    let mask = work.image(step.mask)?;
    let skip = |skip: Skip| Ok(Outcome::Skipped(skip));
    if !has_pieces(playback) {
        return skip(Skip::OldVersion);
    }
    if let Err(why) = editable_or_held(playback, step.target) {
        return skip(why);
    }
    let all = layers(playback);
    let Some(holder) = all.iter().position(|layer| field(layer, "name") == Some(step.layer)) else {
        return skip(Skip::ReferenceMissing);
    };
    let layer = &all[holder];
    if !field(layer, "role").is_some_and(|role| ARM_ROLES.contains(&role)) {
        return skip(Skip::NotEditable);
    }
    let of_target = |region: &Value| region.as_str().or_else(|| field(region, "piece")) == Some(step.target);
    let others: Vec<&Value> = list(layer.get("pieceRegions")).into_iter().filter(|region| !of_target(region)).collect();
    if others.len() >= MAX_PIECES || list(layer.get("pieces")).into_iter().filter(|piece| !of_target(piece)).count() >= MAX_PIECES {
        return skip(Skip::TooManyPieces);
    }
    let image = work.atlas()?;
    let from = [image.width, image.height];
    let cut = |index: usize| cut_of(&all[index], from[0], from[1]).ok_or_else(|| EditError::Manifest(format!("layer {index} has no atlas cut")));
    let own = cut(holder)?;
    for index in (0..all.len()).filter(|index| *index != holder) {
        if atlas::overlaps(own, cut(index)?) {
            return skip(Skip::SharedCut);
        }
    }
    // The layer's drawn pixels under the mask, but for those that are another piece's already.
    let kept: Vec<[u32; 4]> = others.iter().filter_map(|region| rect_cut(region.get("mask")?, from[0], from[1])).collect();
    let under = under_mask(layer, own, &mask, step.at);
    let [x0, y0, x1, y1] = own;
    let size = [x1 - x0, y1 - y0];
    let mut marks = atlas::Atlas { width: size[0], height: size[1], pixels: vec![0; size[0] as usize * size[1] as usize * 4] };
    let mut any = false;
    for v in y0..y1 {
        for u in x0..x1 {
            let drawn = image.pixels[(v as usize * from[0] as usize + u as usize) * 4 + 3] != 0;
            if drawn && under(u, v) && !kept.iter().any(|other| masked(image, own, *other, u, v)) {
                let at = ((v - y0) as usize * size[0] as usize + (u - x0) as usize) * 4;
                marks.pixels[at..at + 4].fill(255);
                any = true;
            }
        }
    }
    if !any {
        return skip(Skip::MaskEmpty);
    }
    // In place of the region the layer has of it: its mask's place in the atlas is free again.
    let before = layer.clone();
    let held = layers_mut(playback)[holder].as_object_mut().expect("layers are records");
    if let Some(regions) = held.get_mut("pieceRegions").and_then(Value::as_array_mut) {
        regions.retain(|region| !of_target(region));
    }
    let Some(room) = work.room(playback, size)? else {
        layers_mut(playback)[holder] = before;
        return skip(Skip::AtlasFull);
    };
    let all = regridded(layers(playback), from, room.atlas, true);
    *layers_mut(playback) = all;
    regrid_accents(playback, from, room.atlas);
    let held = layers_mut(playback)[holder].as_object_mut().expect("layers are records");
    let mark = json!({ "piece": step.target, "mask": shares(room.corner, size, room.atlas) });
    for (key, item) in [("pieces", json!(step.target)), ("pieceRegions", mark)] {
        // (One written as anything but a list is no list of them: the validator refuses the package as it was.)
        if let Some(items) = held.entry(key).or_insert_with(|| json!([])).as_array_mut()
            && !items.contains(&item)
        {
            items.push(item);
        }
    }
    work.put(room, &marks);
    Ok(Outcome::Done)
}
