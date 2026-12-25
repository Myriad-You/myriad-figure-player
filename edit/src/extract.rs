//! A piece taken out of a package, read only, as an `add` step takes one (docs/edit-record.md §4.8): its picture on the
//! canvas as a PNG, where it is, and what it is.

use serde_json::Value;

use crate::chain::{alone, chains_of, takes};
use crate::record::{Mount, MotionKind, PartMotion};
use crate::{EditError, atlas, cut_of, field, has_pieces, image_id, layers, piece_entry, targets};

/// What `extract` takes out of a package.
#[derive(Debug, Clone, PartialEq)]
pub struct Extracted {
    /// The picture, 8-bit RGBA, written as the crate writes every PNG: the same pixels make the same bytes.
    pub png: Vec<u8>,
    /// Its name in an image store and in an `add` step (`image_id(png)`).
    pub image: String,
    /// The picture's top-left corner on the canvas, whole pixels: `add`'s `x` and `y`.
    pub x: f64,
    pub y: f64,
    /// The role of the target's first layer. `add` makes pieces of `ADDED_ROLES`; a caller adding another role's
    /// piece names it in one of those (a brooch out of a blouse as an `objects` piece).
    pub role: String,
    /// How it moves on its own: the part (`partProfile`) `chains` are of, else the first drawn in one of its layers, if
    /// it has one.
    pub motion: Option<PartMotion>,
    /// The chains of joints it swings by, each from its root to its tip, on this package's canvas, as a `chain` step
    /// (§4.13) takes them: those of the first of its layers whose own part gives it some. `None` without any such
    /// a step would take.
    pub chains: Option<Vec<Vec<[f64; 2]>>>,
    /// What it is worn on: its first layer's `mount`, else its piece table entry's `host` (playback version 9 on); only
    /// a value an `add` step takes. Whether it fits the class the caller adds the piece as is `mount_fits`'s.
    pub mount: Option<String>,
    /// Its piece table entry's `label` (playback version 9 on).
    pub label: Option<String>,
}

/// Takes `target` (docs/edit-record.md §2) out of the package (`manifest`, the manifest's JSON with the playback
/// inside; `atlas`, its PNG), changing nothing: `None` when no layer is the target. Its layers are drawn onto the canvas
/// in their order, each as the player stretches its cut over its rectangle (nearest pixel), one over another with
/// straight alpha; the picture is the whole canvas pixels their rectangles cover.
pub fn extract(manifest: &[u8], atlas: &[u8], target: &str) -> Result<Option<Extracted>, EditError> {
    let manifest: Value = serde_json::from_slice(manifest).map_err(|error| EditError::Manifest(error.to_string()))?;
    let playback = manifest
        .get("anime25dPlayback")
        .and_then(Value::as_object)
        .ok_or_else(|| EditError::Manifest("no anime25dPlayback object".into()))?;
    let all_named = playback
        .get("layers")
        .and_then(Value::as_array)
        .is_some_and(|layers| !layers.is_empty() && layers.iter().all(|layer| field(layer, "name").is_some()));
    if !all_named {
        return Err(EditError::Manifest("anime25dPlayback.layers must be layers with names".into()));
    }
    let found = targets(playback, target);
    if found.is_empty() {
        return Ok(None);
    }
    let image = atlas::read(atlas).map_err(EditError::Atlas)?;
    let all = layers(playback);
    let rect = |layer: &Value| ["x", "y", "w", "h"].map(|key| layer.get(key).and_then(Value::as_f64).unwrap_or(0.0));
    let mut bounds = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    for index in &found {
        let [x, y, w, h] = rect(&all[*index]);
        bounds = [bounds[0].min(x), bounds[1].min(y), bounds[2].max(x + w), bounds[3].max(y + h)];
    }
    let [left, top] = [bounds[0].floor(), bounds[1].floor()];
    let size = [(bounds[2].ceil() - left).max(1.0), (bounds[3].ceil() - top).max(1.0)];
    if size[0] > 8192.0 || size[1] > 8192.0 {
        return Err(EditError::Manifest(format!("{target} is larger than 8192 a side")));
    }
    let [width, height] = size.map(|edge| edge as u32);
    let mut pixels = vec![0u8; width as usize * height as usize * 4];
    for index in &found {
        let layer = &all[*index];
        let [lx, ly, lw, lh] = rect(layer);
        let cut = cut_of(layer, image.width, image.height).ok_or_else(|| EditError::Manifest(format!("layer {index} has no atlas cut")))?;
        let [x0, y0, x1, y1] = cut;
        if x1 <= x0 || y1 <= y0 || lw <= 0.0 || lh <= 0.0 {
            continue;
        }
        for j in 0..height {
            let py = top + f64::from(j) + 0.5;
            if py < ly || py >= ly + lh {
                continue;
            }
            let v = (y0 + ((py - ly) / lh * f64::from(y1 - y0)) as u32).min(y1 - 1);
            for i in 0..width {
                let px = left + f64::from(i) + 0.5;
                if px < lx || px >= lx + lw {
                    continue;
                }
                let u = (x0 + ((px - lx) / lw * f64::from(x1 - x0)) as u32).min(x1 - 1);
                let from = (v as usize * image.width as usize + u as usize) * 4;
                let to = (j as usize * width as usize + i as usize) * 4;
                over(&mut pixels[to..to + 4], &image.pixels[from..from + 4]);
            }
        }
    }
    let png = atlas::write(&atlas::Atlas { width, height, pixels }).map_err(EditError::Atlas)?;
    let first = &all[found[0]];
    let names: Vec<&str> = found.iter().filter_map(|index| field(&all[*index], "name")).collect();
    let none = Vec::new();
    let parts = playback.get("partProfile").and_then(|profile| profile.get("parts")).and_then(Value::as_array).unwrap_or(&none);
    let pieces = has_pieces(playback);
    // The part whose chains the player swings a layer by: the layer's first that has some.
    let chained = found
        .iter()
        .map(|index| &all[*index])
        .filter(|layer| takes(layer, pieces))
        .find_map(|layer| parts.iter().find(|part| alone(part, layer) && part.get("chains").is_some()));
    let moving = chained.or_else(|| parts.iter().find(|part| field(part, "layer").is_some_and(|layer| names.contains(&layer))));
    let entry = if pieces { piece_entry(playback, target) } else { None };
    // Only what an `add` step takes: another value (an import's own word for a place) is no mount to it.
    let mount = field(first, "mount")
        .or_else(|| entry.and_then(|entry| field(entry, "host")))
        .filter(|mount| Mount::read(mount).is_some())
        .map(str::to_owned);
    Ok(Some(Extracted {
        image: image_id(&png),
        png,
        x: left,
        y: top,
        role: field(first, "role").unwrap_or("").to_owned(),
        motion: moving.and_then(part_motion),
        chains: chained.and_then(chains_of),
        mount,
        label: entry.and_then(|entry| field(entry, "label")).map(str::to_owned),
    }))
}

/// `top` drawn over `under`, straight alpha, each channel rounded to the nearest level.
fn over(under: &mut [u8], top: &[u8]) {
    let a = f64::from(top[3]) / 255.0;
    if a == 0.0 {
        return;
    }
    let b = f64::from(under[3]) / 255.0 * (1.0 - a);
    let alpha = a + b;
    for c in 0..3 {
        under[c] = ((f64::from(top[c]) * a + f64::from(under[c]) * b) / alpha).round() as u8;
    }
    under[3] = (alpha * 255.0).round() as u8;
}

/// A part's motion as a `motion` step gives it (docs/edit-record.md §4.4); `None` when the part lacks a field of it.
fn part_motion(part: &Value) -> Option<PartMotion> {
    let motion = match field(part, "motion")? {
        "rigid" => MotionKind::Rigid,
        "sway" => MotionKind::Sway,
        "dangle" => MotionKind::Dangle,
        "flutter" => MotionKind::Flutter,
        _ => return None,
    };
    let anchor = part.get("anchor")?.as_array()?;
    let number = |key: &str| part.get(key).and_then(Value::as_f64);
    Some(PartMotion {
        motion,
        anchor: [anchor.first()?.as_f64()?, anchor.get(1)?.as_f64()?],
        bone: field(part, "bone")?.to_owned(),
        material: field(part, "material")?.to_owned(),
        stiffness: number("stiffness")?,
        weight: number("weight")?,
    })
}
