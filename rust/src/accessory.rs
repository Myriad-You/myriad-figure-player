//! Her accessories as the decomposition left them, sorted at load (`RigAccessoryArtwork`,
//! `RigArtworkPlan`): a necklace drawn into her headwear as well is taken out of it; an accessory
//! layer that only repeats another, or what her neck, top or hair already draw, is left out; and
//! a pair either side of her face drawn in one layer (two earrings, two hair clips) becomes two
//! layers, one each side, so each hangs from what it is on.

use crate::package::{Layer, Playback};
use crate::split::{Art, Pixels};

fn plain(value: &Option<String>) -> bool {
    value.as_deref().is_none_or(str::is_empty)
}

/// `RigAccessoryArtwork.removeNeckComponents`: takes out of each headwear layer (repainted in
/// `pixels`) the pieces below her neck's top that a necklace layer draws too, colour for colour,
/// where they overlap one.
pub(crate) fn clear_necklaces(playback: &Playback, pixels: &mut Pixels) {
    let layers = &playback.layers;
    let Some(neck_top) = playback.anchors.neck_top.map(|t| t as f64).filter(|t| t.is_finite()) else { return };
    // A piece that follows what it is worn on (`mount`) is one piece, as the editor that added it
    // drew it: none is taken out of it, nor is it taken out of another.
    let necklaces: Vec<&Layer> = layers.iter().filter(|l| l.role == "neckwear" && crate::mount::of(l).is_none()).collect();
    if necklaces.is_empty() {
        return;
    }
    for layer in layers.iter().filter(|l| l.role == "headwear" && crate::mount::of(l).is_none()) {
        if !necklaces.iter().any(|n| layer.overlaps(n)) {
            continue;
        }
        let Some(art) = pixels.layer(layer) else { continue };
        let targets: Vec<(&Layer, Art)> = necklaces.iter().filter_map(|n| Some((*n, pixels.layer(n)?))).collect();
        if let Some(cleared) = neck_components(layer, &art, &targets, neck_top) {
            pixels.repaint(layer, cleared);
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
    let [x, y, sw, sh] = source.rect();
    let world = |p: usize| {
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
            let [tx, ty, tw, th] = b.rect();
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let (mut covered, mut close, mut error_sum) = (0.0, 0.0, 0.0);
                    let (mut sa, mut sb, mut saa, mut sbb, mut sab) = (0.0, 0.0, 0.0, 0.0, 0.0);
                    for &p in &solid {
                        let point = world(p);
                        let bx0 = ((point[0] - tx) / tw * iw as f64).floor();
                        let by0 = ((point[1] - ty) / th * ih as f64).floor();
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
/// sources), after the hanging pieces are cut out (`split::split`), reading each layer's `pixels`.
pub(crate) fn sort(playback: &mut Playback, pixels: &Pixels) {
    let read = |l: &Layer| pixels.layer(l);
    let layers = &playback.layers;
    // The package's own layers; the pieces cut out of them follow their hosts.
    let own: Vec<usize> = (0..layers.len()).filter(|&i| layers[i].cut.is_none()).collect();
    let duplicates = duplicates(&own.iter().map(|&i| &layers[i]).collect::<Vec<_>>(), read);
    let face_x = playback.face_center_x();
    let mut sorted = Vec::with_capacity(layers.len() + 2);
    let mut next = crate::package::next_id(layers);
    // The last of her own layers, left out or split in two.
    let (mut dropped, mut split): (Option<&str>, Option<(&str, [Layer; 2])>) = (None, None);
    for (k, layer) in layers.iter().enumerate() {
        if let Some(cut) = &layer.cut {
            if dropped == Some(cut.from.as_str()) {
                continue;
            }
            let mut piece = layer.clone();
            // A piece cut from a pair hangs from the one of the two it lies on.
            let [middle, _] = piece.middle();
            if let (Some((name, parts)), Some(cut)) = (&split, piece.cut.as_mut())
                && cut.from == *name
            {
                let covers = |[x, _, w, _]: [f64; 4]| middle >= x && middle < x + w;
                cut.from = parts.iter().find(|p| covers(p.rect())).unwrap_or(&parts[0]).name.clone();
            }
            sorted.push(piece);
            continue;
        }
        (dropped, split) = (None, None);
        let place = own.iter().position(|&i| i == k);
        if place.is_some_and(|at| duplicates.contains(&at)) {
            dropped = Some(&layer.name);
            continue;
        }
        match read(layer).and_then(|art| pair(layer, &art, face_x)) {
            Some(mut parts) => {
                for part in &mut parts {
                    (part.id, next) = (next, next + 1);
                    // (Told with its place among her layers for its `z`, where the package gives none.)
                    if let (Some(said), Some(place)) = (&mut part.said, place)
                        && said.get("z").is_none_or(serde_json::Value::is_null)
                    {
                        std::sync::Arc::make_mut(said).insert("z".into(), place.into());
                    }
                }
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
            if layers[j + 1..i].iter().any(|l| l.overlaps(a)) {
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
                || a.rect() != b.rect()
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
    let ([ax, ay, aw, ah], [ox, oy, ow, oh]) = (a.rect(), b.rect());
    if !(ax >= ox && ay >= oy && ax + aw <= ox + ow && ay + ah <= oy + oh) {
        return false;
    }
    let (mut count, mut low, mut high) = (0, 255u8, 0u8);
    for y in 0..art.height {
        for x in 0..art.width {
            let p = (y * art.width + x) * 4;
            if art.pixels[p + 3] < 16 {
                continue;
            }
            let wx = ax + (x as f64 + 0.5) / art.width as f64 * aw;
            let wy = ay + (y as f64 + 0.5) / art.height as f64 * ah;
            let bx = ((wx - ox) / ow * base.width as f64).floor();
            let by = ((wy - oy) / oh * base.height as f64).floor();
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
    // In doubles, as the web has its place (`Layer::rect`).
    let [x, y, w, h] = source.rect();
    let center = ((face_x - x) / w * image.width as f64).floor();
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
    // Each half's place on her canvas and in the atlas worked out in doubles from the whole's and kept as such
    // (`exact`, `exact_atlas`), as the web's are: a half's place in singles is read from other texels with a LOD bias.
    let a = source.exact_atlas;
    let part = |side: &str, start: f64, end: f64| {
        let mut part = source.clone();
        part.name = format!("{}-{side}", source.name);
        part.side = Some(side.to_owned());
        part.exact = [x + w * start, y, w * (end - start), h];
        part.x = part.exact[0] as f32;
        part.w = part.exact[2] as f32;
        part.exact_atlas = [a[0] + a[2] * start, a[1], a[2] * (end - start), a[3]];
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

    /// Each half's place, on her canvas and in the atlas, is the web's to the bit (`splitPairedHeadAccessory`: `x +
    /// w · start`, `w · (end − start)` of the whole's place in doubles), its grid and its places in the atlas read from
    /// it as from any layer still where the package has it (`Layer::rect`, `Layer::uv_rect`): worked out from the
    /// whole's place as kept in singles, they are not.
    #[test]
    fn each_half_of_a_pair_lies_where_the_webs_does_to_the_bit() {
        let (place, atlas) = ([10.3f64, 2.7, 22.7, 4.1], [0.1003f64, 0.2007, 0.3011, 0.0503]);
        let mut source: Layer = serde_json::from_value(serde_json::json!({
            "name": "clips", "role": "headwear", "group": "head", "x": place[0], "y": place[1], "w": place[2], "h": place[3],
            "atlas": {"x": atlas[0], "y": atlas[1], "w": atlas[2], "h": atlas[3]}
        }))
        .unwrap();
        // As the package gives it (`Prepared::read`: `exact`, `exact_atlas`).
        (source.exact, source.exact_atlas) = (place, atlas);
        let mut image = Art { width: 20, height: 4, pixels: vec![0; 20 * 4 * 4] };
        for y in 0..4 {
            for x in (0..4).chain(14..20) {
                image.pixels[(y * 20 + x) * 4 + 3] = 255;
            }
        }
        let halves = pair(&source, &image, 19.834).expect("a pair");
        let cut = 9.0 / 20.0;
        let bits = |v: [f64; 4]| v.map(f64::to_bits);
        let mut apart = 0;
        for (half, (start, end)) in halves.iter().zip([(0.0, cut), (cut, 1.0)]) {
            let want = [place[0] + place[2] * start, place[1], place[2] * (end - start), place[3]];
            assert_eq!(bits(half.rect()), bits(want), "{}", half.name);
            assert_eq!([half.x, half.w], [want[0] as f32, want[2] as f32], "{}", half.name);
            let want_atlas = [atlas[0] + atlas[2] * start, atlas[1], atlas[2] * (end - start), atlas[3]];
            assert_eq!(bits(half.uv_rect(1024, None, 1024)), bits(want_atlas), "{}", half.name);
            let single = [source.atlas.x as f64 + source.atlas.w as f64 * start, source.atlas.w as f64 * (end - start)];
            apart += (single[0].to_bits() != want_atlas[0].to_bits()) as usize + (single[1].to_bits() != want_atlas[2].to_bits()) as usize;
        }
        assert!(apart > 0, "the whole's place in singles gives the same");
    }
}
