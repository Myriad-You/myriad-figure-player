//! Her accessories as the decomposition left them, sorted at load (`RigAccessoryArtwork`,
//! `RigArtworkPlan`): a necklace drawn into her headwear as well is taken out of it; an accessory
//! layer that only repeats another, or what her neck, top or hair already draw, is left out; and
//! a pair either side of her face drawn in one layer (two earrings, two hair clips) becomes two
//! layers, one each side, so each hangs from what it is on.

use crate::package::{Layer, Playback};
use crate::split::{self, Art};

/// `RigAccessoryArtwork.overlaps`.
fn overlaps(a: &Layer, b: &Layer) -> bool {
    a.x < b.x + b.w && a.x + a.w > b.x && a.y < b.y + b.h && a.y + a.h > b.y
}

fn plain(value: &Option<String>) -> bool {
    value.as_deref().is_none_or(str::is_empty)
}

/// `RigAccessoryArtwork.removeNeckComponents`: takes out of each headwear layer (in `rgba`, the
/// atlas, straight, `width` × `height`) the pieces below her neck's top that a necklace layer
/// draws too, colour for colour, where they overlap one.
pub(crate) fn clear_necklaces(playback: &Playback, width: usize, height: usize, rgba: &mut [u8]) {
    let layers = &playback.layers;
    let Some(neck_top) = playback.anchors.neck_top.map(|t| t as f64).filter(|t| t.is_finite()) else { return };
    // A piece that follows what it is worn on (`mount`) is one piece, as the editor that added it
    // drew it: none is taken out of it, nor is it taken out of another.
    let necklaces: Vec<&Layer> = layers.iter().filter(|l| l.role == "neckwear" && crate::mount::of(l).is_none()).collect();
    if necklaces.is_empty() {
        return;
    }
    for layer in layers.iter().filter(|l| l.role == "headwear" && crate::mount::of(l).is_none()) {
        if !necklaces.iter().any(|n| overlaps(layer, n)) {
            continue;
        }
        let Some(art) = split::crop(layer, width, height, rgba) else { continue };
        let targets: Vec<(&Layer, Art)> = necklaces.iter().filter_map(|n| Some((*n, split::crop(n, width, height, rgba)?))).collect();
        if let Some(cleared) = neck_components(layer, &art, &targets, neck_top) {
            split::paste(&cleared, split::rect(layer, width, height), width, rgba);
        }
    }
}

fn neck_components(source: &Layer, art: &Art, targets: &[(&Layer, Art)], neck_top: f64) -> Option<Art> {
    if source.role != "headwear" || !plain(&source.fade) || !plain(&source.phys) || targets.is_empty() {
        return None;
    }
    let (w, h) = (art.width, art.height);
    let n = w * h;
    let alpha = |p: usize| art.pixels[p * 4 + 3];
    let mut visited = vec![false; n];
    let mut components: Vec<Vec<usize>> = Vec::new();
    for start in 0..n {
        if visited[start] || alpha(start) == 0 {
            continue;
        }
        let (mut queue, mut k) = (vec![start], 0);
        visited[start] = true;
        while k < queue.len() {
            let p = queue[k];
            let (x, y) = ((p % w) as i64, (p / w) as i64);
            k += 1;
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let (nx, ny) = (x + dx, y + dy);
                    if nx < 0 || ny < 0 || nx >= w as i64 || ny >= h as i64 {
                        continue;
                    }
                    let q = ny as usize * w + nx as usize;
                    if visited[q] || alpha(q) == 0 {
                        continue;
                    }
                    visited[q] = true;
                    queue.push(q);
                }
            }
        }
        components.push(queue);
    }
    if components.len() < 2 {
        return None;
    }
    let world = |p: usize| {
        let (x, y, sw, sh) = (source.x as f64, source.y as f64, source.w as f64, source.h as f64);
        [x + ((p % w) as f64 + 0.5) / w as f64 * sw, y + ((p / w) as f64 + 0.5) / h as f64 * sh]
    };
    let mut output: Option<Vec<u8>> = None;
    for component in &components {
        let solid: Vec<usize> = component.iter().copied().filter(|&p| alpha(p) >= 220).collect();
        if solid.len() < 32 || component.len() as f64 > n as f64 * 0.5 || solid.iter().any(|&p| world(p)[1] < neck_top) {
            continue;
        }
        let matched = targets.iter().any(|(b, image)| {
            if b.role != "neckwear" || !plain(&b.fade) || !plain(&b.phys) {
                return false;
            }
            let (iw, ih) = (image.width as i64, image.height as i64);
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let (mut covered, mut close, mut error_sum) = (0.0, 0.0, 0.0);
                    let (mut sa, mut sb, mut saa, mut sbb, mut sab) = (0.0, 0.0, 0.0, 0.0, 0.0);
                    for &p in &solid {
                        let point = world(p);
                        let bx0 = ((point[0] - b.x as f64) / b.w as f64 * iw as f64).floor();
                        let by0 = ((point[1] - b.y as f64) / b.h as f64 * ih as f64).floor();
                        if !(bx0 >= -1.0 && by0 >= -1.0 && bx0 <= iw as f64 && by0 <= ih as f64) {
                            continue;
                        }
                        let (bx, by) = (bx0 as i64 + dx, by0 as i64 + dy);
                        if bx < 0 || by < 0 || bx >= iw || by >= ih {
                            continue;
                        }
                        let q = (by * iw + bx) as usize * 4;
                        if image.pixels[q + 3] < 220 {
                            continue;
                        }
                        covered += 1.0;
                        let (pa, pb) = (&art.pixels[p * 4..p * 4 + 3], &image.pixels[q..q + 3]);
                        let error = (0..3).map(|c| (pa[c] as f64 - pb[c] as f64).abs()).fold(0.0, f64::max);
                        if error <= 24.0 {
                            close += 1.0;
                        }
                        error_sum += error;
                        let a = pa.iter().map(|&v| v as f64).sum::<f64>() / 3.0;
                        let v = pb.iter().map(|&v| v as f64).sum::<f64>() / 3.0;
                        sa += a;
                        sb += v;
                        saa += a * a;
                        sbb += v * v;
                        sab += a * v;
                    }
                    let count = solid.len() as f64;
                    if covered / count < 0.97 || close / count < 0.75 || error_sum / covered > 16.0 {
                        continue;
                    }
                    let (va, vb) = (saa - sa * sa / covered, sbb - sb * sb / covered);
                    if va / covered < 100.0 || vb / covered < 100.0 {
                        continue;
                    }
                    if (sab - sa * sb / covered) / (va * vb).sqrt() >= 0.75 {
                        return true;
                    }
                }
            }
            false
        });
        if matched {
            let out = output.get_or_insert_with(|| art.pixels.clone());
            for &p in component {
                out[p * 4 + 3] = 0;
            }
        }
    }
    output.map(|pixels| Art { width: w, height: h, pixels })
}

/// Leaves out her repeated accessory layers and splits her paired ones (`RigArtworkPlan`'s render
/// sources), after the hanging pieces are cut out (`split::split`), reading `rgba` (the atlas,
/// straight, `width` × `height`).
pub(crate) fn sort(playback: &mut Playback, width: usize, height: usize, rgba: &[u8]) {
    let read = |l: &Layer| split::crop(l, width, height, rgba);
    let layers = &playback.layers;
    // The package's own layers; the pieces cut out of them follow their hosts.
    let own: Vec<usize> = (0..layers.len()).filter(|&i| layers[i].cut.is_none()).collect();
    let duplicates = duplicates(&own.iter().map(|&i| &layers[i]).collect::<Vec<_>>(), read);
    let face_x = playback.anchors.face.center().0 as f64;
    let mut sorted = Vec::with_capacity(layers.len() + 2);
    // The last of her own layers, left out or split in two.
    let (mut dropped, mut split): (Option<&str>, Option<(&str, [Layer; 2])>) = (None, None);
    for (k, layer) in layers.iter().enumerate() {
        if let Some(cut) = &layer.cut {
            if dropped == Some(cut.from.as_str()) {
                continue;
            }
            let mut piece = layer.clone();
            // A piece cut from a pair hangs from the one of the two it lies on.
            if let (Some((name, parts)), Some(cut)) = (&split, piece.cut.as_mut())
                && cut.from == *name
            {
                let middle = piece.x + piece.w / 2.0;
                cut.from = parts.iter().find(|p| middle >= p.x && middle < p.x + p.w).unwrap_or(&parts[0]).name.clone();
            }
            sorted.push(piece);
            continue;
        }
        (dropped, split) = (None, None);
        if own.iter().position(|&i| i == k).is_some_and(|at| duplicates.contains(&at)) {
            dropped = Some(&layer.name);
            continue;
        }
        match read(layer).and_then(|art| pair(layer, &art, face_x)) {
            Some(parts) => {
                sorted.extend(parts.iter().cloned());
                split = Some((&layer.name, parts));
            }
            None => sorted.push(layer.clone()),
        }
    }
    playback.layers = sorted;
}

/// `RigAccessoryArtwork.duplicates`: which of `layers` (by position) only repeat an earlier one
/// (the same box, drawing and kind) or are already drawn in her neck, top or hair beneath them.
fn duplicates(layers: &[&Layer], read: impl Fn(&Layer) -> Option<Art>) -> Vec<usize> {
    let mut duplicates = Vec::new();
    for i in 0..layers.len() {
        let a = layers[i];
        if !matches!(a.role.as_str(), "neckwear" | "headwear" | "earwear" | "eyewear") {
            continue;
        }
        for j in 0..i {
            let b = layers[j];
            if layers[j + 1..i].iter().any(|l| overlaps(l, a)) {
                continue;
            }
            if plain(&a.fade)
                && plain(&a.phys)
                && matches!(b.role.as_str(), "neck" | "topwear" | "front-hair" | "back-hair")
                && a.group == b.group
                && embedded(a, b, read(a).as_ref(), read(b).as_ref())
            {
                duplicates.push(i);
                break;
            }
            if duplicates.contains(&j)
                || a.role != b.role
                || a.side != b.side
                || a.group != b.group
                || a.depth != b.depth
                || a.fade != b.fade
                || (a.x, a.y, a.w, a.h) != (b.x, b.y, b.w, b.h)
            {
                continue;
            }
            if let (Some(pa), Some(pb)) = (read(a), read(b))
                && (pa.width, pa.height) == (pb.width, pb.height)
                && pa.pixels == pb.pixels
            {
                duplicates.push(i);
                break;
            }
        }
    }
    duplicates
}

/// `RigAccessoryArtwork.embedded`: whether all of `a` is drawn, pixel for pixel, in the opaque
/// part of `b` it lies within, and is more than a flat patch.
fn embedded(a: &Layer, b: &Layer, art: Option<&Art>, base: Option<&Art>) -> bool {
    let (Some(art), Some(base)) = (art, base) else { return false };
    if !(a.x >= b.x && a.y >= b.y && a.x + a.w <= b.x + b.w && a.y + a.h <= b.y + b.h) {
        return false;
    }
    let (mut count, mut low, mut high) = (0, 255u8, 0u8);
    for y in 0..art.height {
        for x in 0..art.width {
            let p = (y * art.width + x) * 4;
            if art.pixels[p + 3] < 16 {
                continue;
            }
            let wx = a.x as f64 + (x as f64 + 0.5) / art.width as f64 * a.w as f64;
            let wy = a.y as f64 + (y as f64 + 0.5) / art.height as f64 * a.h as f64;
            let bx = ((wx - b.x as f64) / b.w as f64 * base.width as f64).floor();
            let by = ((wy - b.y as f64) / b.h as f64 * base.height as f64).floor();
            if !(bx >= 0.0 && by >= 0.0 && bx < base.width as f64 && by < base.height as f64) {
                return false;
            }
            let q = (by as usize * base.width + bx as usize) * 4;
            if base.pixels[q + 3] != 255 || art.pixels[p..p + 3] != base.pixels[q..q + 3] {
                return false;
            }
            low = low.min(art.pixels[p]);
            high = high.max(art.pixels[p]);
            count += 1;
        }
    }
    count >= 16 && high - low >= 30
}

/// `RigAccessoryArtwork.splitPairedHeadAccessory`: a head accessory drawn either side of her face
/// with a clear gap about its middle, as its left and right halves; none for one that goes
/// across (a band, a hat).
fn pair(source: &Layer, image: &Art, face_x: f64) -> Option<[Layer; 2]> {
    if !matches!(source.role.as_str(), "earwear" | "headwear")
        || source.group.as_deref() != Some("head")
        || !plain(&source.side)
        || !plain(&source.phys)
        || !plain(&source.fade)
        || crate::mount::of(source).is_some()
        || image.width < 4
    {
        return None;
    }
    let center = ((face_x - source.x as f64) / source.w as f64 * image.width as f64).floor();
    if !(center > 0.0 && center < (image.width - 1) as f64) {
        return None;
    }
    let center = center as usize;
    let mut columns = vec![0usize; image.width];
    for y in 0..image.height {
        for (x, column) in columns.iter_mut().enumerate() {
            if image.pixels[(y * image.width + x) * 4 + 3] > 0 {
                *column += 1;
            }
        }
    }
    if columns[center] != 0 {
        return None;
    }
    let (mut left, mut right) = (center, center);
    while left > 0 && columns[left - 1] == 0 {
        left -= 1;
    }
    while right + 1 < image.width && columns[right + 1] == 0 {
        right += 1;
    }
    if ((right - left + 1) as f64) < (image.width as f64 * 0.12).max(2.0) || columns[..left].iter().sum::<usize>() < 16 || columns[right + 1..].iter().sum::<usize>() < 16 {
        return None;
    }
    let cut = ((left + right + 1) as f64 / 2.0).floor() / image.width as f64;
    let part = |side: &str, start: f64, end: f64| {
        let mut part = source.clone();
        part.name = format!("{}-{side}", source.name);
        part.side = Some(side.to_owned());
        part.x = (source.x as f64 + source.w as f64 * start) as f32;
        part.w = (source.w as f64 * (end - start)) as f32;
        part.atlas.x = (source.atlas.x as f64 + source.atlas.w as f64 * start) as f32;
        part.atlas.w = (source.atlas.w as f64 * (end - start)) as f32;
        part.halved = Some((source.name.clone(), start, end));
        part
    };
    Some([part("L", 0.0, cut), part("R", cut, 1.0)])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_half_of_a_pair_keeps_its_pieces_own_key() {
        let mut source: Layer = serde_json::from_value(serde_json::json!({
            "name": "rings", "role": "earwear", "group": "head", "x": 0, "y": 0, "w": 20, "h": 4,
            "atlas": {"x": 0, "y": 0, "w": 1, "h": 1}
        }))
        .unwrap();
        source.piece = Some("earwear:ring".into());
        source.own_key = Some("earwear:ring".into());
        // Drawn on its four columns either side, clear between.
        let mut image = Art { width: 20, height: 4, pixels: vec![0; 20 * 4 * 4] };
        for y in 0..4 {
            for x in (0..4).chain(16..20) {
                image.pixels[(y * 20 + x) * 4 + 3] = 255;
            }
        }
        let halves = pair(&source, &image, 10.0).expect("a pair");
        for half in &halves {
            assert_eq!((half.piece.as_deref(), half.own_key.as_deref()), (Some("earwear:ring"), Some("earwear:ring")), "{}", half.name);
        }
    }
}
