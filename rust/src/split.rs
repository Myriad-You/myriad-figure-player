//! Hanging pieces drawn into a layer they share (`RigPartSplit`, partSplit.ts): a pendant on her
//! choker, a charm on her shoe, cut out at load to swing on its own as a rigger would give it a
//! layer. The import's inventory says where it is; its pixels are told from what is around it by
//! its form (hanging in the open on both sides, drawn out downward, strung by a thin string), moved
//! to a layer of their own just over the host, and the hole is filled from the host around it. A
//! piece that cannot be told apart stays where it was drawn.

use std::collections::{BTreeMap, HashMap, HashSet};

use crate::package::{ATLAS_MAX_SIDE, Cut, Layer, Part, PartMotion, Playback, Region};

const MAX_AREA_SHARE: f64 = 0.03;
const PIECE_DISTANCE: i32 = 72;
const PIECE_SHARE: (f64, f64) = (0.01, 0.85);
const OVERLAP: usize = 4;
const CLOTH_GAP: usize = 4;
const OUTLINE: usize = 2;
const SIDE_OPEN: f64 = 0.75;
const MIN_FREE: f64 = 0.4;
const AGAINST_ROWS: usize = 4;
const STRING: usize = 16;
const STRUNG_SHARE: f64 = 0.2;
const HANG_GAP: f64 = 0.08;
const HANG_ASPECT: f64 = 0.8;
const SEED_ASPECT: f64 = 0.5;
const BOX_SLACK: f64 = 0.75;
const ABOVE_ANCHOR: f64 = 0.15;
const ANCHOR_DROPS: [f64; 5] = [0.0, 0.08, 0.16, 0.24, 0.32];
const REACH_OUT: usize = 12;
/// Layers a piece may be drawn into, and those that go with the head (`HOST_ROLES`, `HEAD_ROLES`).
const HOST_ROLES: [&str; 11] = ["front-hair", "back-hair", "headwear", "neckwear", "neck", "topwear", "bottomwear", "legwear", "footwear", "handwear", "objects"];
const HEAD_ROLES: [&str; 3] = ["front-hair", "back-hair", "headwear"];
const NEIGHBOURS: [(isize, isize); 4] = [(-1, 0), (1, 0), (0, -1), (0, 1)];
/// Clear pixels around each piece in the atlas, so her mipmaps keep it from what lies beside it.
pub(crate) const PAD: usize = 8;

/// A layer's drawing, straight RGBA.
#[derive(Debug, Clone, PartialEq)]
pub struct Art {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<u8>,
}

impl Art {
    fn at(&self, x: usize, y: usize) -> usize {
        (y * self.width + x) * 4
    }
}

/// The name of a piece's own layer, which says which part of the inventory it is (`splitLayerName`).
pub(crate) fn layer_name(index: usize, part: &Part) -> String {
    format!("part:{index}:{}", part.name)
}

/// The inventory index in `part:<n>:` (`/^part:(\d+):/`).
pub(crate) fn cut_index(name: &str) -> Option<usize> {
    let rest = name.strip_prefix("part:")?;
    let digits = rest.chars().take_while(|c| c.is_ascii_digit()).count();
    (digits > 0 && rest[digits..].starts_with(':')).then(|| rest[..digits].parse().unwrap_or(usize::MAX))
}

/// A dangling part not alone in its layer and no bigger than 3% of the canvas (`cutsOut`).
pub(crate) fn cuts_out(part: &Part, canvas: [f64; 2]) -> bool {
    let b = &part.bounds;
    !part.separate && part.motion == PartMotion::Dangle && ((b[2] - b[0]) * (b[3] - b[1])) as f64 <= MAX_AREA_SHARE * canvas[0] * canvas[1]
}

/// Cuts the hanging pieces of `playback`'s inventory out of the layers they share in `pixels`: each
/// host repainted with the hole filled in place, each piece on a strip added below, every layer's
/// atlas region moved to the taller atlas.
pub(crate) fn split(playback: &mut Playback, pixels: &mut Pixels) {
    let (width, height) = (pixels.width, pixels.height);
    let canvas = [playback.pixel_canvas.width as f64, playback.pixel_canvas.height as f64];
    let cuts = cut(&playback.layers, playback.part_profile.as_ref().map_or(&[][..], |p| &p.parts), canvas, height, |layer| pixels.layer(layer));
    if cuts.is_empty() {
        return;
    }
    // The pieces side by side on shelves below the atlas.
    let (mut x, mut y, mut shelf, mut places) = (PAD, height + PAD, 0, Vec::new());
    for cut in &cuts {
        if x + cut.pixels.width + PAD > width {
            (x, y, shelf) = (PAD, y + shelf + PAD, 0);
        }
        if cut.pixels.width + 2 * PAD > width {
            return;
        }
        places.push([x, y]);
        x += cut.pixels.width + PAD;
        shelf = shelf.max(cut.pixels.height);
    }
    let grown = (y + shelf + PAD).next_multiple_of(4);
    if grown > ATLAS_MAX_SIDE as usize {
        return;
    }
    let mut hosts: HashMap<usize, &Art> = HashMap::new();
    for cut in &cuts {
        hosts.insert(cut.host, &cut.host_pixels);
    }
    for (&host, art) in &hosts {
        pixels.repaint(&playback.layers[host], (*art).clone());
    }
    pixels.grow(grown);
    let scale = height as f32 / grown as f32;
    for layer in &mut playback.layers {
        layer.atlas.y *= scale;
        layer.atlas.h *= scale;
    }
    // Each piece drawn just after its host, the later ones over the earlier.
    let mut inserted = vec![0; playback.layers.len()];
    let first = crate::package::next_id(&playback.layers);
    for (k, (cut, place)) in cuts.into_iter().zip(places).enumerate() {
        let mut piece = cut.source;
        piece.id = first + k;
        piece.atlas = Region {
            x: place[0] as f32 / width as f32,
            y: place[1] as f32 / grown as f32,
            w: cut.pixels.width as f32 / width as f32,
            h: cut.pixels.height as f32 / grown as f32,
        };
        pixels.lay(piece.id, cut.pixels, place);
        let at = cut.host + 1 + inserted[cut.host] + inserted[..cut.host].iter().sum::<usize>();
        inserted[cut.host] += 1;
        playback.layers.insert(at, piece);
    }
}

/// Where a piece is looked for (`searchWindow`): around the inventory's box, and above where it hangs only just, since
/// above that is only what it hangs from.
fn search_window([x0, y0, x1, y1]: [f64; 4], anchor_y: f64) -> [f64; 4] {
    let (pad_x, pad_y) = (BOX_SLACK * (x1 - x0), BOX_SLACK * (y1 - y0));
    [x0 - pad_x, (y0 - pad_y).max(y0.min(anchor_y) - ABOVE_ANCHOR * (y1 - y0)), x1 + pad_x, y1 + pad_y]
}

/// A little around a box: the inventory's are loose (`aroundWindow`).
fn around_window([x0, y0, x1, y1]: [f64; 4]) -> [f64; 4] {
    let margin = (0.1 * (x1 - x0).max(y1 - y0)).max(2.0);
    [(x0 - margin).floor(), (y0 - margin).floor(), (x1 + margin).ceil(), (y1 + margin).ceil()]
}

/// Where on the canvas a piece may lie (`pieceWindow`). It is looked for in its layer's own pixels, a whole one out
/// either way; drawn at a pixel to the canvas's or finer, that is no further than this. Found further out, it is none
/// of the part's.
fn piece_window(part: &Part) -> [f64; 4] {
    let [x0, y0, x1, y1] = around_window(search_window([0, 1, 2, 3].map(|i| part.bounds[i] as f64), part.anchor[1] as f64));
    [x0 - 1.0, y0 - 1.0, x1 + 1.0, y1 + 1.0]
}

/// Where a layer is in the atlas, in pixels: `[x, y, width, height]`.
pub(crate) fn rect(layer: &Layer, width: usize, height: usize) -> [usize; 4] {
    let x0 = ((layer.atlas.x as f64 * width as f64).round() as usize).min(width);
    let y0 = ((layer.atlas.y as f64 * height as f64).round() as usize).min(height);
    let w = ((layer.atlas.w as f64 * width as f64).round() as usize).min(width - x0);
    let h = ((layer.atlas.h as f64 * height as f64).round() as usize).min(height - y0);
    [x0, y0, w, h]
}

pub fn crop(layer: &Layer, width: usize, height: usize, rgba: &[u8]) -> Option<Art> {
    let [x0, y0, w, h] = rect(layer, width, height);
    if w == 0 || h == 0 {
        return None;
    }
    let mut pixels = Vec::with_capacity(w * h * 4);
    for y in y0..y0 + h {
        pixels.extend_from_slice(&rgba[(y * width + x0) * 4..(y * width + x0 + w) * 4]);
    }
    Some(Art { width: w, height: h, pixels })
}

pub(crate) fn paste(art: &Art, [x0, y0, w, h]: [usize; 4], width: usize, rgba: &mut [u8]) {
    for y in 0..h.min(art.height) {
        let row = w.min(art.width) * 4;
        rgba[((y0 + y) * width + x0) * 4..][..row].copy_from_slice(&art.pixels[y * art.width * 4..][..row]);
    }
}

/// The atlas (straight, `width` × `height`) as her rig is bound by it, each layer reading its own pixels
/// (`readBindingPixels`): as the package drew them, or as a step at load repainted them for that layer
/// (`bindingPixels.set`). A repaint is drawn too, but it is that layer's alone: another layer drawn from the same
/// block of the atlas still reads what the package drew there. What is only drawn (`fuseShoulderPatch`) no layer
/// reads.
#[derive(Debug, Clone)]
pub struct Pixels {
    pub width: usize,
    pub height: usize,
    /// What is drawn: the atlas as it came with every repaint and patch pasted in, and the strips laid below it.
    drawn: Vec<u8>,
    /// The atlas as it came, as tall as `drawn`.
    came: Vec<u8>,
    /// Each repainted layer's pixels, by its `id`.
    own: HashMap<usize, Art>,
}

impl Pixels {
    pub fn new(width: usize, height: usize, rgba: Vec<u8>) -> Pixels {
        Pixels { width, height, came: rgba.clone(), drawn: rgba, own: HashMap::new() }
    }

    /// `layer`'s pixels: its own repaint, or its block of the atlas as it came.
    pub fn layer(&self, layer: &Layer) -> Option<Art> {
        match self.own.get(&layer.id) {
            Some(art) => Some(art.clone()),
            None => crop(layer, self.width, self.height, &self.came),
        }
    }

    /// Repaints `layer`: drawn in its block, and what it reads from now on.
    pub(crate) fn repaint(&mut self, layer: &Layer, art: Art) {
        self.patch(layer, &art);
        self.own.insert(layer.id, art);
    }

    /// Draws `art` in `layer`'s block, which no layer reads (`atlasPatches` alone).
    pub(crate) fn patch(&mut self, layer: &Layer, art: &Art) {
        paste(art, rect(layer, self.width, self.height), self.width, &mut self.drawn);
    }

    /// Lays `art` at `[x, y]` (on a strip below the atlas), drawn, and what the layer `id` reads.
    pub(crate) fn lay(&mut self, id: usize, art: Art, [x, y]: [usize; 2]) {
        paste(&art, [x, y, art.width, art.height], self.width, &mut self.drawn);
        self.own.insert(id, art);
    }

    /// Draws `art` at `block` (`[x, y, width, height]`), which no layer reads.
    pub(crate) fn draw(&mut self, art: &Art, block: [usize; 4]) {
        paste(art, block, self.width, &mut self.drawn);
    }

    /// The atlas `height` tall, the rows added clear.
    pub(crate) fn grow(&mut self, height: usize) {
        self.drawn.resize(self.width * height * 4, 0);
        self.came.resize(self.width * height * 4, 0);
        self.height = height;
    }

    pub(crate) fn into_drawn(self) -> Vec<u8> {
        self.drawn
    }
}

/// One piece cut out (`SplitPart`): its own layer, its pixels, its host and the host's with it out.
struct Piece {
    source: Layer,
    pixels: Art,
    host: usize,
    host_pixels: Art,
}

/// `splitHangingParts`: the hanging pieces of an inventory, cut out of the layers they share. A host
/// cut twice keeps both cuts: each later piece reads it with the earlier ones out.
fn cut(layers: &[Layer], parts: &[Part], canvas: [f64; 2], height: usize, read: impl Fn(&Layer) -> Option<Art>) -> Vec<Piece> {
    let mut cuts: Vec<Piece> = Vec::new();
    let mut host_pixels: HashMap<usize, Art> = HashMap::new();
    for (index, part) in parts.iter().enumerate().filter(|(_, p)| cuts_out(p, canvas)) {
        // An inventory that hangs it from the head but finds it in the clothes (or the other way)
        // has mistaken what it is.
        let Some(host_id) = host(part, layers, &read) else { continue };
        let host = &layers[host_id];
        if (part.bone.as_deref() == Some("head")) != HEAD_ROLES.contains(&host.role.as_str()) {
            continue;
        }
        let Some(art) = host_pixels.get(&host_id).cloned().or_else(|| read(host)) else { continue };
        let [hx, hy, hw, hh] = host.rect();
        let (sx, sy) = (art.width as f64 / hw, art.height as f64 / hh);
        let Some(found) = find_piece(&art, part, |x| (x - hx) * sx, |y| (y - hy) * sy) else { continue };
        let (x0, y0) = (found.x as f64, found.y as f64);
        let (pw, ph) = (found.piece.width as f64, found.piece.height as f64);
        let mut source = host.clone();
        source.name = layer_name(index, part);
        source.role = "objects".into();
        source.side = None;
        source.phys = None;
        source.fade = None;
        source.z = host.z + 0.5;
        source.exact = [hx + x0 / sx, hy + y0 / sy, pw / sx, ph / sy];
        [source.x, source.y, source.w, source.h] = source.exact.map(|v| v as f32);
        let ([x, y, w, h], window) = (source.exact, piece_window(part));
        if x < window[0] || y < window[1] || x + w > window[2] || y + h > window[3] {
            continue;
        }
        // Where it was drawn in its host, in shares of the atlas as the package gives it (`atlas`, in doubles): what the
        // web reads it from as it reads its image (a modelled arm's pictures); drawn, it is laid on rows of its own.
        let ha = host.atlas_rect(height, Some(height));
        let (aw, ah) = (art.width as f64, art.height as f64);
        source.exact_atlas = [ha[0] + x0 / aw * ha[2], ha[1] + y0 / ah * ha[3], pw / aw * ha[2], ph / ah * ha[3]];
        let anchor = attachment(&source, &found.piece, host, &found.host);
        source.cut = Some(Cut { from: host.name.clone(), anchor });
        host_pixels.insert(host_id, found.host.clone());
        cuts.push(Piece { source, pixels: found.piece, host: host_id, host_pixels: found.host });
    }
    for cut in &mut cuts {
        if let Some(art) = host_pixels.get(&cut.host) {
            cut.host_pixels = art.clone();
        }
    }
    cuts
}

/// The layer the inventory named, or the topmost one opaque at the piece's middle (`hostOf`).
fn host(part: &Part, layers: &[Layer], read: &impl Fn(&Layer) -> Option<Art>) -> Option<usize> {
    // A layer that is a piece already is not cut again (format §5.14.5): nothing is cut where one is
    // drawn on top.
    if let Some(name) = &part.layer {
        return layers.iter().position(|l| &l.name == name && HOST_ROLES.contains(&l.role.as_str())).filter(|&i| !crate::pieces::is_split(&layers[i]));
    }
    let b = &part.bounds;
    let (cx, cy) = ((b[0] + b[2]) as f64 / 2.0, (b[1] + b[3]) as f64 / 2.0);
    let host = (0..layers.len()).rev().find(|&i| {
        let l = &layers[i];
        let [x, y, w, h] = l.rect();
        if !HOST_ROLES.contains(&l.role.as_str()) || l.fade.as_deref().is_some_and(|f| !f.is_empty()) || cx < x || cx >= x + w || cy < y || cy >= y + h {
            return false;
        }
        let Some(art) = read(l) else { return false };
        let px = ((cx - x) / w * art.width as f64).floor() as usize;
        let py = ((cy - y) / h * art.height as f64).floor() as usize;
        art.pixels[art.at(px, py) + 3] > 128
    })?;
    (!crate::pieces::is_split(&layers[host])).then_some(host)
}

/// Where a piece hangs from its host (`RigLayerAttachment.bind`, `footprint`): the middle of its
/// drawing, by alpha, over the part of it its host still covers once it is out, its cut.
fn attachment(piece: &Layer, art: &Art, host: &Layer, host_art: &Art) -> [f32; 2] {
    let mut samples = Vec::new();
    let ([lx, ly, lw, lh], [ox, oy, ow, oh]) = (piece.rect(), host.rect());
    for y in 0..art.height {
        for x in 0..art.width {
            let alpha = art.pixels[art.at(x, y) + 3];
            if alpha >= 16 {
                let px = lx + (x as f64 + 0.5) / art.width as f64 * lw;
                let py = ly + (y as f64 + 0.5) / art.height as f64 * lh;
                samples.push((px, py, alpha as f64 / 255.0));
            }
        }
    }
    let centroid = |samples: &mut dyn Iterator<Item = &(f64, f64, f64)>| {
        let (mut mass, mut sx, mut sy) = (0.0, 0.0, 0.0);
        for &(x, y, w) in samples {
            mass += w;
            sx += x * w;
            sy += y * w;
        }
        (mass > 0.0).then(|| [(sx / mass) as f32, (sy / mass) as f32])
    };
    let covered = |&&(x, y, _): &&(f64, f64, f64)| {
        let hx = ((x - ox) / ow * host_art.width as f64).floor();
        let hy = ((y - oy) / oh * host_art.height as f64).floor();
        hx >= 0.0
            && hy >= 0.0
            && (hx as usize) < host_art.width
            && (hy as usize) < host_art.height
            && host_art.pixels[host_art.at(hx as usize, hy as usize) + 3] as f64 / 255.0 > 0.5
    };
    centroid(&mut samples.iter().filter(covered))
        .or_else(|| centroid(&mut samples.iter()))
        .unwrap_or([piece.x + piece.w / 2.0, piece.y + piece.h / 2.0])
}

struct Mask {
    mask: Vec<u8>,
    x0: usize,
    y0: usize,
    w: usize,
    h: usize,
    size: usize,
}

struct Found {
    piece: Art,
    x: usize,
    y: usize,
    host: Art,
}

fn distance(px: &[u8], i: usize, colour: &[i32; 3]) -> i32 {
    (px[i] as i32 - colour[0]).abs() + (px[i + 1] as i32 - colour[1]).abs() + (px[i + 2] as i32 - colour[2]).abs()
}

/// The sorted value at half its count.
fn median(mut values: Vec<i32>) -> i32 {
    if values.is_empty() {
        return 0;
    }
    values.sort_unstable();
    values[values.len() >> 1]
}

/// `pieceMask`: which of a box's pixels are a piece hanging from row `anchor_y`; none when none can
/// be told apart.
fn piece_mask(art: &Art, bounds: [f64; 4], anchor_y: f64, cloth: Option<[i32; 3]>, height: f64, area: f64) -> Option<Mask> {
    let around = around_window(bounds);
    let index = |v: f64, limit: usize| if v.is_nan() { 0 } else { v.min(limit as f64).max(0.0) as usize };
    let (x0, y0) = (index(around[0], art.width), index(around[1], art.height));
    let (x1, y1) = (index(around[2], art.width), index(around[3], art.height));
    let (w, h) = (x1.saturating_sub(x0), y1.saturating_sub(y0));
    if w < 3 || h < 3 {
        return None;
    }
    let px = &art.pixels;
    // The colour around the piece: the median of the opaque pixels on the box's rim.
    let mut rim: [Vec<i32>; 3] = Default::default();
    for y in y0..y1 {
        for x in x0..x1 {
            if y > y0 + 1 && y + 2 < y1 && x > x0 + 1 && x + 2 < x1 {
                continue;
            }
            let i = art.at(x, y);
            if px[i + 3] < 128 {
                continue;
            }
            for c in 0..3 {
                rim[c].push(px[i + c] as i32);
            }
        }
    }
    let around = (!rim[0].is_empty()).then(|| rim.map(median));
    let (mut mask, mut solid, mut plain, mut opaque) = (vec![0u8; w * h], vec![0u8; w * h], vec![0u8; w * h], 0usize);
    for y in 0..h {
        for x in 0..w {
            let i = art.at(x0 + x, y0 + y);
            if px[i + 3] < 64 {
                continue;
            }
            opaque += 1;
            solid[y * w + x] = 1;
            // Hanging over nothing, all of it is the piece; over the host, what differs from it
            // there and from its cloth.
            let differs = around.is_none_or(|c| distance(px, i, &c) > PIECE_DISTANCE) && cloth.is_none_or(|c| distance(px, i, &c) > PIECE_DISTANCE);
            if !differs {
                plain[y * w + x] = 1;
            } else if (y0 + y) as f64 >= anchor_y {
                mask[y * w + x] = 1;
            }
        }
    }
    // Plain colour is the cloth only where it runs on from the cloth; an island of it below is a
    // facet of the piece.
    let below = |k: usize| (y0 + k / w) as f64 >= anchor_y;
    let cloth_body = plain_cloth(&plain, w, h, (anchor_y - y0 as f64).ceil().max(0.0) as usize);
    for k in 0..mask.len() {
        if plain[k] == 1 && cloth_body[k] == 0 && below(k) {
            mask[k] = 1;
        }
    }
    // What lies right against the cloth is the cloth's (its lit edge, its seam): it does not tie
    // a piece on.
    let on_cloth = morph(&cloth_body, w, h, CLOTH_GAP, true);
    let loose: Vec<u8> = (0..mask.len()).map(|k| mask[k] & (1 - on_cloth[k])).collect();
    // A thin outline the piece is drawn across does not carry it off: what is that thin is set
    // aside first.
    let mut core = morph(&morph(&loose, w, h, OUTLINE, false), w, h, OUTLINE, true);
    keep_enclosed(&mut core, w, h, x0 > 0, x1 < art.width, y1 < art.height);
    let from = anchor_y - y0 as f64;
    let reach = from + (HANG_GAP * height).max(3.0) + (CLOTH_GAP + OUTLINE) as f64;
    if keep_hanging(&mut core, &solid, w, h, from, reach) == 0 {
        return None;
    }
    // The piece is what is drawn there: out from its core over what is not the cloth, and its own
    // outline with it.
    let piece = spread(&core, &mask, w, h, CLOTH_GAP + OUTLINE + 1);
    let ring = morph(&core, w, h, OUTLINE + 1, true);
    let mut count = 0;
    for k in 0..mask.len() {
        mask[k] = (piece[k] | (ring[k] & solid[k])) & below(k) as u8;
        count += mask[k] as usize;
    }
    // All of it differing from what is around it is a misread, unless nothing is around it.
    if opaque == 0 || (count as f64) < PIECE_SHARE.0 * area || (around.is_some() && count as f64 > PIECE_SHARE.1 * opaque as f64) {
        return None;
    }
    Some(Mask { mask, x0, y0, w, h, size: count })
}

/// Rounds half to even, clamped, as a `Uint8ClampedArray` stores it.
fn clamped(v: f64) -> u8 {
    if v.is_nan() || v <= 0.0 {
        return 0;
    }
    if v >= 255.0 {
        return 255;
    }
    v.round_ties_even() as u8
}

/// `applyCut`: the piece's pixels (as big as it is, with a few rows of what it hangs by over its
/// cut), and the host's with the hole filled ring by ring from the host around it (left clear where
/// nothing is around).
fn apply_cut(art: &Art, found: Mask) -> Found {
    let Mask { mask, x0, y0, w, h, .. } = found;
    let px = &art.pixels;
    let at = |x: usize, y: usize| art.at(x0 + x, y0 + y);
    // Its soft edge too: opaque pixels next to it.
    let mut grown = mask.clone();
    for y in 0..h {
        for x in 0..w {
            if mask[y * w + x] == 1 || px[at(x, y) + 3] < 16 {
                continue;
            }
            let next = (x > 0 && mask[y * w + x - 1] == 1) || (x + 1 < w && mask[y * w + x + 1] == 1) || (y > 0 && mask[(y - 1) * w + x] == 1) || (y + 1 < h && mask[(y + 1) * w + x] == 1);
            if next {
                grown[y * w + x] = 1;
            }
        }
    }
    // Where it was cut from what it hangs by, it takes a few rows of that along: swinging, it
    // covers its cut.
    let mut lap = vec![0u8; w * h];
    for x in 0..w {
        let Some(start) = (0..h).find(|&y| grown[y * w + x] == 1) else { continue };
        // Only as far as it goes on in its own colour: not a line drawn across it.
        let o = at(x, start);
        let own = [px[o] as i32, px[o + 1] as i32, px[o + 2] as i32];
        for y in (start.saturating_sub(OVERLAP)..start).rev() {
            let i = at(x, y);
            if grown[y * w + x] == 1 || px[i + 3] < 16 || distance(px, i, &own) > PIECE_DISTANCE {
                break;
            }
            lap[y * w + x] = 1;
        }
    }
    // Its own layer is just as big as it is.
    let mut b = [w, h, 0, 0];
    for k in 0..grown.len() {
        if grown[k] == 1 || lap[k] == 1 {
            let (x, y) = (k % w, k / w);
            b = [b[0].min(x), b[1].min(y), b[2].max(x + 1), b[3].max(y + 1)];
        }
    }
    let (pw, ph) = (b[2].saturating_sub(b[0]).max(1), b[3].saturating_sub(b[1]).max(1));
    let mut piece = vec![0u8; pw * ph * 4];
    let mut host = px.clone();
    let mut known = vec![0u8; w * h];
    for y in 0..h {
        for x in 0..w {
            let i = at(x, y);
            if grown[y * w + x] == 1 || lap[y * w + x] == 1 {
                let o = ((y - b[1]) * pw + x - b[0]) * 4;
                piece[o..o + 4].copy_from_slice(&px[i..i + 4]);
            }
            if grown[y * w + x] == 0 && px[i + 3] >= 128 {
                known[y * w + x] = 1;
            }
        }
    }
    for _ in 0..w + h {
        let mut filled = 0;
        for y in 0..h {
            for x in 0..w {
                if grown[y * w + x] == 0 || known[y * w + x] != 0 {
                    continue;
                }
                let (mut sum, mut n) = ([0u32; 3], 0);
                for (dx, dy) in NEIGHBOURS {
                    let (nx, ny) = (x as isize + dx, y as isize + dy);
                    if nx < 0 || ny < 0 || nx >= w as isize || ny >= h as isize || known[ny as usize * w + nx as usize] != 1 {
                        continue;
                    }
                    let j = at(nx as usize, ny as usize);
                    for c in 0..3 {
                        sum[c] += host[j + c] as u32;
                    }
                    n += 1;
                }
                if n < 2 {
                    continue;
                }
                let i = at(x, y);
                for c in 0..3 {
                    host[i + c] = clamped(sum[c] as f64 / n as f64);
                }
                host[i + 3] = 255;
                known[y * w + x] = 2;
                filled += 1;
            }
        }
        known.iter_mut().filter(|k| **k == 2).for_each(|k| *k = 1);
        if filled == 0 {
            break;
        }
    }
    for k in 0..grown.len() {
        if grown[k] == 1 && known[k] == 0 {
            host[at(k % w, k / w) + 3] = 0;
        }
    }
    Found {
        piece: Art { width: pw, height: ph, pixels: piece },
        x: x0 + b[0],
        y: y0 + b[1],
        host: Art { width: art.width, height: art.height, pixels: host },
    }
}

/// `colourOf`: a layer's cloth colour, the median of its opaque pixels sampled away from the
/// piece's box widened by half.
fn colour(art: &Art, away: [f64; 4]) -> Option<[i32; 3]> {
    let mut channels: [Vec<i32>; 3] = Default::default();
    let step = (((art.width * art.height) as f64 / 20000.0).sqrt().floor() as usize).max(1);
    let (pad_x, pad_y) = ((away[2] - away[0]) / 2.0, (away[3] - away[1]) / 2.0);
    for y in (0..art.height).step_by(step) {
        for x in (0..art.width).step_by(step) {
            let (fx, fy) = (x as f64, y as f64);
            if fx > away[0] - pad_x && fx < away[2] + pad_x && fy > away[1] - pad_y && fy < away[3] + pad_y {
                continue;
            }
            let i = art.at(x, y);
            if art.pixels[i + 3] < 128 {
                continue;
            }
            for (c, channel) in channels.iter_mut().enumerate() {
                channel.push(art.pixels[i + c] as i32);
            }
        }
    }
    (channels[0].len() >= 50).then(|| channels.map(median))
}

/// `keepHanging`: keeps the connected parts that hang from row `from` in the open, drawn out
/// downward, and what hangs below a kept part by a thin string; clears the rest. How many parts it
/// kept.
fn keep_hanging(mask: &mut [u8], solid: &[u8], w: usize, h: usize, from: f64, reach: f64) -> usize {
    let mut label = vec![0i32; mask.len()];
    let (mut hanging, mut free, mut biggest, mut next) = (HashSet::new(), HashMap::new(), 0usize, 0i32);
    for start in 0..mask.len() {
        if mask[start] != 1 || label[start] != 0 {
            continue;
        }
        next += 1;
        label[start] = next;
        let (mut members, mut queue) = (Vec::new(), vec![start]);
        let mut bounds = [w as i64, h as i64, -1, -1];
        while let Some(k) = queue.pop() {
            members.push(k);
            let (x, y) = ((k % w) as i64, (k / w) as i64);
            bounds = [bounds[0].min(x), bounds[1].min(y), bounds[2].max(x), bounds[3].max(y)];
            for (dx, dy) in NEIGHBOURS {
                let (nx, ny) = (x + dx as i64, y + dy as i64);
                if nx < 0 || ny < 0 || nx >= w as i64 || ny >= h as i64 {
                    continue;
                }
                let n = ny as usize * w + nx as usize;
                if mask[n] == 0 || label[n] != 0 {
                    continue;
                }
                label[n] = next;
                queue.push(n);
            }
        }
        let Some(free_from) = hangs_free_from(&members, solid, w, from) else { continue };
        // Above where it hangs free it lies against its host, and stays with it.
        (bounds[0], bounds[1], bounds[2]) = (w as i64, h as i64, -1);
        for &k in &members {
            let (x, y) = (k % w, k / w);
            if y < free_from {
                mask[k] = 0;
                label[k] = 0;
                continue;
            }
            bounds = [bounds[0].min(x as i64), bounds[1].min(y as i64), bounds[2].max(x as i64), bounds[3]];
        }
        // What it hangs by hangs too: a clasp spread flat across it is the host's.
        let kept = members.iter().filter(|&&k| mask[k] == 1).count();
        if ((bounds[3] - bounds[1]) as f64) < SEED_ASPECT * (bounds[2] - bounds[0]) as f64 {
            continue;
        }
        free.insert(next, kept);
        if bounds[1] as f64 <= reach {
            hanging.insert(next);
            biggest = biggest.max(kept);
        }
    }
    let strung = |id: &i32| *free.get(id).unwrap_or(&0) as f64 >= STRUNG_SHARE * biggest as f64;
    // Not a crumb of its host the cut left loose.
    hanging.retain(|id| strung(id));
    // What hangs from a kept part by a thin string.
    for _ in 0..3 {
        if hanging.is_empty() {
            break;
        }
        let kept: Vec<u8> = label.iter().map(|l| hanging.contains(l) as u8).collect();
        let near = morph(&kept, w, h, STRING, true);
        let before = hanging.len();
        for k in 0..mask.len() {
            if near[k] == 1 && strung(&label[k]) {
                hanging.insert(label[k]);
            }
        }
        if hanging.len() == before {
            break;
        }
    }
    let mut bounds = [w as i64, h as i64, -1, -1];
    for k in 0..mask.len() {
        mask[k] = hanging.contains(&label[k]) as u8;
        if mask[k] == 1 {
            let (x, y) = ((k % w) as i64, (k / w) as i64);
            bounds = [bounds[0].min(x), bounds[1].min(y), bounds[2].max(x), bounds[3].max(y)];
        }
    }
    // Together it is drawn out downward by its weight; a flat run is part of the host.
    if hanging.is_empty() || ((bounds[3] - bounds[1]) as f64) < HANG_ASPECT * (bounds[2] - bounds[0]) as f64 {
        return 0;
    }
    hanging.len()
}

/// `hangsFreeFrom`: the row from which most rows have open space a little way out on both sides;
/// none when it hangs free for too little of itself (a frill, a stripe or the lit edge of a leg
/// lies on its cloth).
fn hangs_free_from(members: &[usize], solid: &[u8], w: usize, from: f64) -> Option<usize> {
    let mut sides: BTreeMap<usize, (usize, usize)> = BTreeMap::new();
    for &k in members {
        let (x, y) = (k % w, k / w);
        if (y as f64) < from {
            continue;
        }
        let side = sides.entry(y).or_insert((x, x));
        *side = (side.0.min(x), side.1.max(x));
    }
    let rows: Vec<usize> = sides.keys().copied().collect();
    let (&first, &last) = (rows.first()?, rows.last()?);
    let open_at = |y: usize, x: usize, step: isize| {
        for d in 1..=REACH_OUT as isize {
            let nx = x as isize + step * d;
            if nx < 0 || nx >= w as isize {
                return false;
            }
            if solid[y * w + nx as usize] == 0 {
                return true;
            }
        }
        false
    };
    // It hangs free below the last stretch of rows where it lies against its host.
    let open: Vec<bool> = rows.iter().map(|&y| open_at(y, sides[&y].0, -1) && open_at(y, sides[&y].1, 1)).collect();
    let (mut start, mut against) = (0, 0);
    for (i, &o) in open.iter().enumerate() {
        against = if o { 0 } else { against + 1 };
        if against >= AGAINST_ROWS {
            start = i + 1;
        }
    }
    let free_rows = &open[start..];
    if free_rows.is_empty() || ((last - rows[start] + 1) as f64) < MIN_FREE * (last - first + 1) as f64 {
        return None;
    }
    (free_rows.iter().filter(|&&o| o).count() as f64 >= SIDE_OPEN * free_rows.len() as f64).then_some(rows[start])
}

/// `morph`: a w×h mask grown (or shrunk) by a square of radius r, as running counts along rows then
/// columns; outside the box counts as unset.
fn morph(mask: &[u8], w: usize, h: usize, r: usize, grow: bool) -> Vec<u8> {
    let pass = |from: &[u8], along_x: bool| {
        let mut to = vec![0u8; from.len()];
        let (lines, length, stride, full) = if along_x { (h, w, 1, 2 * r + 1) } else { (w, h, w, 2 * r + 1) };
        for line in 0..lines {
            let base = if along_x { line * w } else { line };
            let mut count = (0..=r.min(length - 1)).filter(|&i| from[base + i * stride] != 0).count();
            for i in 0..length {
                to[base + i * stride] = if grow { count > 0 } else { count == full } as u8;
                if i >= r && from[base + (i - r) * stride] != 0 {
                    count -= 1;
                }
                if i + r + 1 < length && from[base + (i + r + 1) * stride] != 0 {
                    count += 1;
                }
            }
        }
        to
    };
    pass(&pass(mask, true), false)
}

/// `plainCloth`: the plain pixels of a w×h box that run on from its edges or from above row `top`.
fn plain_cloth(plain: &[u8], w: usize, h: usize, top: usize) -> Vec<u8> {
    let mut cloth = vec![0u8; plain.len()];
    let mut queue = Vec::new();
    let reach = |k: usize, cloth: &mut Vec<u8>, queue: &mut Vec<usize>| {
        if plain[k] == 1 && cloth[k] == 0 {
            cloth[k] = 1;
            queue.push(k);
        }
    };
    for k in 0..plain.len() {
        let (x, y) = (k % w, k / w);
        if y < top || x == 0 || y == 0 || x == w - 1 || y == h - 1 {
            reach(k, &mut cloth, &mut queue);
        }
    }
    while let Some(k) = queue.pop() {
        for n in neighbours(k, w, h) {
            reach(n, &mut cloth, &mut queue);
        }
    }
    cloth
}

fn neighbours(k: usize, w: usize, h: usize) -> impl Iterator<Item = usize> {
    let (x, y) = ((k % w) as isize, (k / w) as isize);
    NEIGHBOURS.into_iter().filter_map(move |(dx, dy)| {
        let (nx, ny) = (x + dx, y + dy);
        (nx >= 0 && ny >= 0 && nx < w as isize && ny < h as isize).then(|| ny as usize * w + nx as usize)
    })
}

/// `spread`: from `seed`, over `through`, out to `steps` px.
fn spread(seed: &[u8], through: &[u8], w: usize, h: usize, steps: usize) -> Vec<u8> {
    let mut out = seed.to_vec();
    let mut front: Vec<usize> = (0..seed.len()).filter(|&k| seed[k] == 1).collect();
    for _ in 0..steps {
        if front.is_empty() {
            break;
        }
        let mut next = Vec::new();
        for k in front {
            for n in neighbours(k, w, h) {
                if out[n] == 0 && through[n] != 0 {
                    out[n] = 1;
                    next.push(n);
                }
            }
        }
        front = next;
    }
    out
}

/// `keepEnclosed`: clears the parts of a w×h mask that reach the given edges.
fn keep_enclosed(mask: &mut [u8], w: usize, h: usize, left: bool, right: bool, bottom: bool) {
    let mut queue = Vec::new();
    let clear = |k: usize, mask: &mut [u8], queue: &mut Vec<usize>| {
        if mask[k] == 1 {
            mask[k] = 0;
            queue.push(k);
        }
    };
    if bottom {
        for x in 0..w {
            clear((h - 1) * w + x, mask, &mut queue);
        }
    }
    for y in 0..h {
        if left {
            clear(y * w, mask, &mut queue);
        }
        if right {
            clear(y * w + w - 1, mask, &mut queue);
        }
    }
    while let Some(k) = queue.pop() {
        for n in neighbours(k, w, h) {
            clear(n, mask, &mut queue);
        }
    }
}

/// `findPiece`: the piece in a window 0.75× its box around where the inventory put it (its boxes
/// are often off), trying lower hanging lines too (a knot's loops belong to the host); the line
/// that frees the most wins.
fn find_piece(art: &Art, part: &Part, to_x: impl Fn(f64) -> f64, to_y: impl Fn(f64) -> f64) -> Option<Found> {
    let b = &part.bounds;
    let (x0, y0, x1, y1) = (to_x(b[0] as f64), to_y(b[1] as f64), to_x(b[2] as f64), to_y(b[3] as f64));
    let anchor_y = to_y(part.anchor[1] as f64);
    let window = search_window([x0, y0, x1, y1], anchor_y);
    let cloth = colour(art, [x0, y0, x1, y1]);
    let mut best: Option<Mask> = None;
    for drop in ANCHOR_DROPS {
        if let Some(found) = piece_mask(art, window, anchor_y + drop * (y1 - y0), cloth, y1 - y0, (x1 - x0) * (y1 - y0))
            && best.as_ref().is_none_or(|b| found.size > b.size)
        {
            best = Some(found);
        }
    }
    best.map(|m| apply_cut(art, m))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A choker band across a box with a gem hanging below it on a short string.
    fn choker() -> Art {
        let (width, height) = (60, 60);
        let mut pixels = vec![0u8; width * height * 4];
        let mut put = |x: usize, y: usize, c: [u8; 4]| pixels[(y * width + x) * 4..][..4].copy_from_slice(&c);
        for y in 10..18 {
            for x in 0..width {
                put(x, y, [30, 30, 40, 255]);
            }
        }
        for y in 18..24 {
            put(30, y, [220, 200, 80, 255]);
        }
        for y in 24..44 {
            for x in 24..37 {
                put(x, y, [200, 30, 60, 255]);
            }
        }
        Art { width, height, pixels }
    }

    fn gem() -> Part {
        serde_json::from_value(serde_json::json!({
            "name": "gem", "layer": "neckwear", "separate": false, "box": [24, 18, 37, 44], "anchor": [30, 18],
            "motion": "dangle", "bone": "neck", "stiffness": 0.6, "weight": 0.5
        }))
        .unwrap()
    }

    #[test]
    fn a_gem_hanging_from_a_choker_is_cut_out_and_its_cut_closed_from_the_band() {
        let art = choker();
        let found = find_piece(&art, &gem(), |x| x, |y| y).expect("the gem is told apart");
        // All of the gem goes with it, and the band stays.
        assert!(found.x <= 24 && found.x + found.piece.width >= 37, "{} {}", found.x, found.piece.width);
        assert!(found.y + found.piece.height >= 44);
        assert!(found.y + 1 + OVERLAP >= 18, "it takes at most a few rows of the band over its cut: {}", found.y);
        let alpha = |a: &Art, x: usize, y: usize| a.pixels[a.at(x, y) + 3];
        assert_eq!(alpha(&found.host, 30, 30), 0, "where it hung in the open is clear");
        assert_eq!(alpha(&found.host, 10, 12), 255, "the band is still there");
        assert_eq!(&found.host.pixels[found.host.at(30, 12)..][..3], &[30, 30, 40], "the band runs on where it was cut");
        assert_eq!(alpha(&found.piece, 30 - found.x, 30 - found.y), 255);
    }

    #[test]
    fn a_piece_lies_where_it_was_drawn_in_its_layer_unrounded() {
        // Its layer at thirds of a pixel: the piece's place and size in doubles, as `partSplit.ts` has them.
        let art = choker();
        let at = 1.0 / 3.0;
        let mut choker: Layer = serde_json::from_value(serde_json::json!({
            "name": "neckwear", "role": "neckwear", "group": "body", "x": at, "y": at, "w": 60, "h": 60,
            "atlas": {"x": 0, "y": 0, "w": 1, "h": 1}
        }))
        .unwrap();
        choker.exact = [at, at, 60.0, 60.0];
        let cuts = cut(&[choker], &[gem()], [300.0, 400.0], 60, |_| Some(art.clone()));
        let [x, y, w, h] = cuts[0].source.rect();
        assert_eq!([w, h], [cuts[0].pixels.width as f64, cuts[0].pixels.height as f64]);
        for v in [x, y] {
            assert!((v - at - (v - at).round()).abs() < 1e-12, "{v}");
        }
    }

    #[test]
    fn a_piece_found_outside_where_its_part_may_be_stays_on_a_layer_drawn_coarser_one_way() {
        // A wide gold block hanging from a band of her hair; the part is a thin strip of it (`partSplit.test.ts`).
        let mut art = Art { width: 120, height: 120, pixels: Vec::new() };
        for y in 0..120 {
            for x in 0..120 {
                let gold = (30..90).contains(&x) && (30..100).contains(&y);
                art.pixels.extend(if gold { [210, 160, 40, 255] } else { [240, 170, 190, if y >= 34 { 0 } else { 255 }] });
            }
        }
        let cut_at = |scale: f64, half: f64| {
            let hair: Layer = serde_json::from_value(serde_json::json!({
                "name": "hair", "role": "back-hair", "group": "head", "phys": "hair", "x": 0, "y": 0, "w": 120.0 * scale, "h": 120,
                "atlas": {"x": 0, "y": 0, "w": 1, "h": 1}
            }))
            .unwrap();
            let part: Part = serde_json::from_value(serde_json::json!({
                "name": "block", "layer": "hair", "separate": false, "box": [(60.0 - half) * scale, 30, (60.0 + half) * scale, 100],
                "anchor": [60.0 * scale, 30], "bone": "head", "motion": "dangle", "stiffness": 0.2, "weight": 0.5
            }))
            .unwrap();
            cut(&[hair], &[part], [8192.0, 8192.0], 120, |_| Some(art.clone())).len()
        };
        assert_eq!(cut_at(1.0, 30.0), 1, "one to one, it is cut");
        assert_eq!(cut_at(20.0, 30.0), 1, "stretched, it is cut where its box is");
        assert_eq!(cut_at(20.0, 9.0), 0, "found past its window, it is not the part");
    }

    #[test]
    fn a_layer_that_is_a_piece_already_is_not_cut_again() {
        let art = choker();
        let choker: Layer = serde_json::from_value(serde_json::json!({
            "name": "neckwear", "role": "neckwear", "group": "body", "x": 0, "y": 0, "w": 60, "h": 60,
            "atlas": {"x": 0, "y": 0, "w": 1, "h": 1}
        }))
        .unwrap();
        let read = |_: &Layer| Some(art.clone());
        let mut found = gem();
        assert_eq!(host(&found, std::slice::from_ref(&choker), &read), Some(0));
        found.layer = None;
        assert_eq!(host(&found, std::slice::from_ref(&choker), &read), Some(0), "found by its pixels");
        // A layer whose piece names more than a class (format §5.14.5) is not cut, named or found.
        let piece = Layer { piece: Some("neckwear:choker".into()), ..choker.clone() };
        assert_eq!(host(&found, std::slice::from_ref(&piece), &read), None);
        assert_eq!(host(&gem(), std::slice::from_ref(&piece), &read), None);
        let class = Layer { piece: Some("neckwear".into()), ..choker };
        assert_eq!(host(&gem(), std::slice::from_ref(&class), &read), Some(0));
    }

    #[test]
    fn only_a_small_dangling_part_drawn_with_others_is_cut_out() {
        let canvas = [300.0, 400.0];
        assert!(cuts_out(&gem(), canvas));
        let mut alone = gem();
        alone.separate = true;
        assert!(!cuts_out(&alone, canvas));
        let mut swaying = gem();
        swaying.motion = PartMotion::Sway;
        assert!(!cuts_out(&swaying, canvas));
        assert_eq!(cut_index("part:3:shoe star charm"), Some(3));
        assert_eq!(cut_index("part:x:charm"), None);
        assert_eq!(cut_index("neckwear"), None);
    }
}
