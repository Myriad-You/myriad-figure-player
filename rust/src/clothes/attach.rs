//! Her accessories held rigid on what they are on (`RigLayerAttachment`, `RigNeckwearBridge`,
//! `RigAttachmentBindings`): an earring on her ear, a hair clip on her hair, glasses on her face,
//! a choker on her neck. Read at load, each finds its host by where its drawing lies on it, and
//! every frame rides the point of the host it is held at, turning as the surface there turns
//! but never stretched by it, with its own turn as drawn on top. A necklace from her neck down
//! her chest is held at both, and bends between them.

use std::collections::HashMap;

use crate::contact::{self, Sample};
use crate::keyform::{self, Bound};
use crate::mesh::Mesh;
use crate::package::{Layer, Playback};
use crate::split::{Art, Pixels};
use crate::turn::{HeadTurn, Surface, View};

/// `isAnime25DRigidAttachment`: the kinds of accessory held rigid, unless they sway as hair or
/// fade with an expression. A gesture arm (`fade` `armVariant`) fades in and out whole, and rides
/// her top like a pin.
pub(crate) fn rigid(layer: &Layer) -> bool {
    layer.fade.as_deref().is_none_or(|f| f.is_empty() || f == "armVariant")
        && layer.phys.as_deref().is_none_or(str::is_empty)
        && ["neckwear", "eyewear", "earwear", "headwear", "wings", "tail", "objects", "arm-variant", "unknown"].contains(&layer.role.as_str())
}

/// Whether the reference player places a piece of jewellery vertex by vertex, leaving it no transform of its own
/// (`!shaderGlobalTransform`, `resolveAnime25DLayerDeformationPolicy`'s `coupled`): not of a kind held rigid, held on
/// anything or not, and on her head's shell where it is on, or swaying as hair. Fading with an expression does not make it so. For earwear, headwear and
/// neckwear only: the policy's other branches (a top, a skirt, a collar, bangs) are never theirs.
pub(crate) fn coupled(playback: &Playback, layer: &Layer) -> bool {
    let shell = &playback.shell_profile;
    !rigid(layer) && (layer.phys.as_deref() == Some("hair") || (layer.group.as_deref() == Some("head") && shell.enabled && shell.blend > 0.0))
}

/// Where an accessory is held: its host and the point on it, canvas pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hold {
    pub host: usize,
    pub anchor: [f64; 2],
    /// A head ornament on her back hair drawn over her front hair: it sits on the side of her head
    /// and goes across as that does (`coiffure`).
    pub coiffure: bool,
    /// On her back hair: the bounds of what of it lies there (left, top, right, bottom), whose hair's turn as a whole
    /// it takes (`hairUnder`).
    pub patch: Option<[f64; 4]>,
}

/// How an accessory is held: at one point, or (a necklace down from her neck) at her neck and at
/// her top.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Held {
    Rigid(Hold),
    Bridge { upper: Hold, lower: Hold },
}

/// A footprint point: canvas position and its alpha's weight.
type Footprint = (f64, f64, f64);

/// `footprint`: the accessory's drawn points (an earring's top eighth or so, where it meets the
/// ear), at most about 4096 of them.
fn footprint(layer: &Layer, image: Option<&Art>) -> Vec<Footprint> {
    let Some(image) = image else { return Vec::new() };
    let alpha = |x: usize, y: usize| image.pixels[(y * image.width + x) * 4 + 3];
    let (mut top, mut bottom, mut opaque) = (image.height as i64, -1i64, 0usize);
    let [lx, ly, lw, lh] = layer.rect();
    for y in 0..image.height {
        for x in 0..image.width {
            if alpha(x, y) >= 16 {
                top = top.min(y as i64);
                bottom = bottom.max(y as i64);
                opaque += 1;
            }
        }
    }
    if bottom < top {
        return Vec::new();
    }
    let root = if layer.role == "earwear" { (bottom as f64).min(top as f64 + (bottom - top + 1) as f64 * 0.12) } else { bottom as f64 };
    let stride = (opaque as f64 / 4096.0).ceil().max(1.0) as usize;
    let (mut index, mut samples) = (0, Vec::new());
    for y in top as usize..=root.floor() as usize {
        for x in 0..image.width {
            let a = alpha(x, y);
            if a < 16 {
                continue;
            }
            let include = index % stride == 0;
            index += 1;
            if include {
                let px = lx + (x as f64 + 0.5) / image.width as f64 * lw;
                let py = ly + (y as f64 + 0.5) / image.height as f64 * lh;
                samples.push((px, py, a as f64 / 255.0));
            }
        }
    }
    samples
}

/// `coverage`: how much of `samples`' weight lies on `layer`'s drawing.
fn coverage(samples: &[Footprint], layer: &Layer, image: &Art) -> f64 {
    let (mut weight, mut supported) = (0.0, 0.0);
    let [lx, ly, lw, lh] = layer.rect();
    for &(x, y, w) in samples {
        weight += w;
        let ix = ((x - lx) / lw * image.width as f64).floor();
        let iy = ((y - ly) / lh * image.height as f64).floor();
        if ix >= 0.0 && iy >= 0.0 && ix < image.width as f64 && iy < image.height as f64 {
            supported += w * image.pixels[(iy as usize * image.width + ix as usize) * 4 + 3] as f64 / 255.0;
        }
    }
    if weight > 0.0 { supported / weight } else { 0.0 }
}

fn centroid(points: &[Footprint]) -> Option<[f64; 2]> {
    let mass: f64 = points.iter().map(|p| p.2).sum();
    (mass > 0.0).then(|| [points.iter().map(|p| p.0 * p.2).sum::<f64>() / mass, points.iter().map(|p| p.1 * p.2).sum::<f64>() / mass])
}

/// `NOT_ON_LEGS`: what hangs from her shoulders or hips, never from a leg.
const NOT_ON_LEGS: [&str; 5] = ["handwear", "topwear", "bottomwear", "neckwear", "hair"];

/// Whether `bindStanding` binds `layer` to her stance, her hips at `hip` over the ground at
/// `ground`: a skirt, a leg or a shoe of a side, or what else of her body lies on a lower leg
/// (`onLowerLeg`).
pub(crate) fn stands(layer: &Layer, hip: f64, ground: f64) -> bool {
    match layer.role.as_str() {
        "bottomwear" => true,
        // One its package gives no side is on the side it is drawn on, as its bones carry it.
        "legwear" | "footwear" => true,
        role => layer.group.as_deref() == Some("body") && !NOT_ON_LEGS.contains(&role) && (layer.middle()[1] - hip) / (ground - hip).max(1.0) > 0.45,
    }
}

/// Each accessory's hold, read from each layer's `pixels` as her layers finally stand
/// (`RigAttachmentBindings.init`). A piece cut out of its host hangs from it apart from this
/// (`earwear::Pieces`).
/// `halves`: each half of a split pair as it was drawn, which the Mac binds by (it crops them from
/// the atlas as it came, a piece cut from one still on it).
/// A split figure's top pieces deform as one surface (format §5.14.5): to what rides it they are one
/// host, the first piece, read as the surface's drawing, and a `mount` naming any of them holds it;
/// the pieces themselves ride nothing, as the one top layer rode nothing.
pub fn bind_all(playback: &Playback, pixels: &Pixels, halves: &HashMap<usize, Art>) -> Vec<(usize, Held)> {
    let layers = &playback.layers;
    let surface = crate::pieces::split_top(layers);
    let surface_image = surface.as_ref().and_then(|s| crate::pieces::surface_pixels(s, |i| pixels.layer(&layers[i])));
    let image = |i: usize| match (&surface, &surface_image) {
        (Some(s), _) if s[0] == i => surface_image.clone(),
        _ => halves.get(&i).cloned().or_else(|| pixels.layer(&layers[i])),
    };
    let hosts = Hosts { surface: surface.as_deref().unwrap_or(&[]) };
    let mut held = Vec::new();
    for (i, layer) in layers.iter().enumerate() {
        if !layer.drawable() || layer.cut.is_some() || !rigid(layer) || hosts.surface.contains(&i) {
            continue;
        }
        if let Some((upper, lower)) = bridge(playback, i, &image, &hosts) {
            held.push((i, Held::Bridge { upper, lower }));
        } else if let Some(hold) = hold(playback, i, &image, &hosts) {
            held.push((i, Held::Rigid(hold)));
        }
    }
    share_earring_hosts(playback, &mut held);
    share_hat_anchor(playback, &mut held, &image);
    held
}

/// What may hold an accessory: every layer but a split top's pieces after its first, which stands for
/// them all (`bindLayerAttachments`' `attachmentHosts`, `surfaceAliases`).
struct Hosts<'a> {
    surface: &'a [usize],
}

impl Hosts<'_> {
    fn hides(&self, c: usize) -> bool {
        self.surface.iter().skip(1).any(|&s| s == c)
    }

    /// Whether candidate `c` is held by a mount that holds `holds`: itself, or for the surface's first
    /// layer, any of the surface's.
    fn holds(&self, c: usize, holds: impl Fn(usize) -> bool) -> bool {
        holds(c) || (self.surface.first() == Some(&c) && self.surface.iter().any(|&s| holds(s)))
    }
}

/// `RigLayerAttachment.bind` for each piece cut out of its host: where it hangs from is the middle
/// of what of it lies on its host's drawing (`halves` as in `bind_all`), or of all of it where none
/// does. A pair's half is drawn as it came, the piece still in it, so a piece hangs from the middle
/// of where it overlaps that half, not from its cut.
pub(crate) fn cut_anchors(playback: &mut Playback, pixels: &Pixels, halves: &HashMap<usize, Art>) {
    let layers = &playback.layers;
    let image = |i: usize| halves.get(&i).cloned().or_else(|| pixels.layer(&layers[i]));
    let anchors: Vec<(usize, [f32; 2])> = layers
        .iter()
        .enumerate()
        .filter_map(|(i, layer)| {
            let cut = layer.cut.as_ref()?;
            let host = layers.iter().position(|l| l.name == cut.from)?;
            let samples = footprint(layer, image(i).as_ref());
            let mut center = centroid(&samples).unwrap_or(layer.middle());
            if let Some(art) = image(host).filter(|_| !samples.is_empty()) {
                let on: Vec<Footprint> = samples.iter().copied().filter(|s| coverage(&[*s], &layers[host], &art) > 0.5).collect();
                if let Some(c) = centroid(&on) {
                    center = c;
                }
            }
            Some((i, [center[0] as f32, center[1] as f32]))
        })
        .collect();
    for (i, anchor) in anchors {
        if let Some(cut) = playback.layers[i].cut.as_mut() {
            cut.anchor = anchor;
        }
    }
}

/// `RigLayerAttachment.bind`: the host its drawing lies on most, among the kinds it goes on in
/// order, else the nearest of the first kind there is; held at the middle of what lies on it.
/// A piece that says what it is worn on (`mount`) picks among those layers only, where there are
/// any: of a part of her body, those of its first role drawn; of a piece, that piece's layers.
fn hold(playback: &Playback, index: usize, image: &impl Fn(usize) -> Option<Art>, hosts: &Hosts) -> Option<Hold> {
    let layers = &playback.layers;
    let source = &layers[index];
    let samples = footprint(source, image(index).as_ref());
    let [sx, sy, sw, sh] = source.rect();
    let mut center = centroid(&samples).unwrap_or([sx + sw / 2.0, sy + sh * if source.role == "earwear" { 0.12 } else { 0.5 }]);
    let holding: Vec<usize> = crate::mount::of(source).map_or_else(Vec::new, |mount| {
        let holding: Vec<usize> = (0..layers.len())
            .filter(|&c| {
                c != index
                    && layers[c].drawable()
                    && !hosts.hides(c)
                    && hosts.holds(c, |m| m != index && mount.holds(crate::mount::package_name(layers, m), &layers[m].role, layers[m].side.as_deref()))
            })
            .collect();
        match mount.roles.and_then(|roles| roles.iter().find(|r| holding.iter().any(|&c| layers[c].role == **r))) {
            Some(first) => holding.into_iter().filter(|&c| layers[c].role == *first).collect(),
            None => holding,
        }
    });
    let mut mounted_roles: Vec<&str> = Vec::new();
    for &c in &holding {
        if !mounted_roles.contains(&layers[c].role.as_str()) {
            mounted_roles.push(&layers[c].role);
        }
    }
    let roles: &[&str] = match (source.group.as_deref(), source.role.as_str()) {
        _ if !holding.is_empty() => &mounted_roles,
        (Some("head"), "headwear") => &["front-hair", "back-hair", "face"],
        (Some("head"), "earwear") => &["ears", "face"],
        (Some("head"), _) => &["face"],
        (_, "neckwear") if center[1] < playback.anchors.neck_bottom as f64 => &["neck", "topwear", "bottomwear"],
        _ => &["topwear", "bottomwear", "neck", "legwear", "footwear"],
    };
    let (mut host, mut fallback, mut best) = (None, None, -1.0);
    for role in roles {
        let (mut distance, mut covered, mut nearest, mut role_fallback) = (f64::INFINITY, -1.0, f64::INFINITY, None);
        for (c, candidate) in layers.iter().enumerate() {
            if c == index || candidate.role != *role || !candidate.drawable() || hosts.hides(c) {
                continue;
            }
            if !holding.is_empty() {
                if !holding.contains(&c) {
                    continue;
                }
            } else if let (Some(side), Some(other)) = (source.side.as_deref().filter(|s| !s.is_empty()), candidate.side.as_deref().filter(|s| !s.is_empty()))
                && side != other
            {
                continue;
            }
            let [x, y, w, h] = candidate.rect();
            let dx = (x - center[0]).max(0.0).max(center[0] - x - w);
            let dy = (y - center[1]).max(0.0).max(center[1] - y - h);
            let next_distance = dx * dx + dy * dy;
            if next_distance < nearest {
                (nearest, role_fallback) = (next_distance, Some(c));
            }
            let next = if samples.is_empty() { -1.0 } else { image(c).map_or(-1.0, |art| coverage(&samples, candidate, &art)) };
            if next == 0.0 {
                continue;
            }
            if next > covered || (next == covered && next_distance < distance) {
                (distance, covered) = (next_distance, next);
                if next > best {
                    (host, best) = (Some(c), next);
                }
            }
        }
        if fallback.is_none() {
            fallback = role_fallback;
        }
    }
    let host = host.or(fallback)?;
    let mut patch = None;
    if !samples.is_empty()
        && let Some(art) = image(host)
    {
        let on: Vec<Footprint> = samples.iter().copied().filter(|s| coverage(&[*s], &layers[host], &art) > 0.5).collect();
        if let Some(c) = centroid(&on) {
            center = c;
        }
        // (A piece cut out of her back hair is not held here: it hangs from its cut.)
        if layers[host].role == "back-hair" && !on.is_empty() {
            patch = Some(on.iter().fold([f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY], |[l, t, r, b], s| [l.min(s.0), t.min(s.1), r.max(s.0), b.max(s.1)]));
        }
    }
    Some(Hold { host, anchor: center, coiffure: over_front_hair(playback, index, host, &samples, image), patch })
}

/// Least share of a head ornament lying on her front hair for it to be pinned on her head's side.
const COIFFURE_OVER: f64 = 0.05;

/// `overFrontHair`: a head ornament drawn over her front hair is pinned on the side of her head, on
/// hair that turns with it. One drawn behind her front hair sits in her back hair, on a braid, a
/// bun or a lock, and goes as that hair does.
fn over_front_hair(playback: &Playback, index: usize, host: usize, samples: &[Footprint], image: &impl Fn(usize) -> Option<Art>) -> bool {
    let layers = &playback.layers;
    let source = &layers[index];
    source.role == "headwear"
        && layers[host].role == "back-hair"
        && !samples.is_empty()
        && layers.iter().enumerate().any(|(c, candidate)| {
            candidate.role == "front-hair" && candidate.z < source.z && image(c).is_some_and(|art| coverage(samples, candidate, &art) >= COIFFURE_OVER)
        })
}

/// `RigNeckwearBridge.bind`: a necklace drawn across the foot of her neck, lying on her one neck
/// above and her one top below over enough of it, held at each where it lies on them.
fn bridge(playback: &Playback, index: usize, image: &impl Fn(usize) -> Option<Art>, hosts: &Hosts) -> Option<(Hold, Hold)> {
    let layers = &playback.layers;
    let source = &layers[index];
    let neck_bottom = playback.anchors.neck_bottom as f64;
    playback.anchors.neck_top?;
    // One that follows what it is worn on rides that, not her neck and her top both.
    if source.role != "neckwear" || crate::mount::of(source).is_some() || source.rect()[1] >= neck_bottom || source.bottom() <= neck_bottom {
        return None;
    }
    let samples = footprint(source, image(index).as_ref());
    let (upper, lower): (Vec<Footprint>, Vec<Footprint>) = samples.iter().partition(|s| s.1 < neck_bottom);
    if upper.len() < 8 || lower.len() < 8 {
        return None;
    }
    let held_by = |points: &[Footprint], role: &str| -> Option<Hold> {
        let candidates: Vec<usize> = (0..layers.len()).filter(|&i| layers[i].role == role && layers[i].drawable() && !hosts.hides(i)).collect();
        let [host] = candidates[..] else { return None };
        let art = image(host)?;
        let contact: Vec<Footprint> = points.iter().copied().filter(|p| coverage(&[*p], &layers[host], &art) >= 0.8).collect();
        if contact.len() < 8 || (contact.len() as f64) < points.len() as f64 * 0.25 {
            return None;
        }
        Some(Hold { host, anchor: centroid(&contact)?, coiffure: false, patch: None })
    };
    Some((held_by(&upper, "neck")?, held_by(&lower, "topwear")?))
}

/// `shareEarringHosts`: one earring drawn as several touching layers hangs from one ear. Every
/// piece is held where the piece on the ear is (else the largest), so a turning head never pulls
/// them apart.
fn share_earring_hosts(playback: &Playback, held: &mut [(usize, Held)]) {
    let layers = &playback.layers;
    let hold_of = |h: &Held| match h {
        Held::Rigid(hold) => *hold,
        Held::Bridge { upper, .. } => *upper,
    };
    for group in earring_groups(playback, held).into_iter().filter(|group| group.len() > 1) {
        let area = |k: usize| layers[held[k].0].w * layers[held[k].0].h;
        let lead = group.iter().copied().find(|&k| layers[hold_of(&held[k].1).host].role == "ears").unwrap_or_else(|| {
            group[1..].iter().fold(group[0], |lead, &k| if area(k) > area(lead) { k } else { lead })
        });
        let shared = held[lead].1;
        for &k in &group {
            held[k].1 = shared;
        }
    }
}

/// The layers each earring is drawn in, those that touch, by where they are in `held`.
pub(crate) fn earring_groups(playback: &Playback, held: &[(usize, Held)]) -> Vec<Vec<usize>> {
    let layers = &playback.layers;
    // One that follows what it is worn on rides that itself.
    let earrings: Vec<usize> = (0..held.len())
        .filter(|&k| layers[held[k].0].role == "earwear" && matches!(held[k].1, Held::Rigid(_)) && crate::mount::of(&layers[held[k].0]).is_none())
        .collect();
    let mut groups: Vec<Vec<usize>> = Vec::new();
    for &earring in &earrings {
        if groups.iter().any(|group| group.contains(&earring)) {
            continue;
        }
        let mut group = vec![earring];
        let mut i = 0;
        while i < group.len() {
            for &other in &earrings {
                if !group.contains(&other) && layers[held[group[i]].0].overlaps(&layers[held[other].0]) {
                    group.push(other);
                }
            }
            i += 1;
        }
        groups.push(group);
    }
    groups
}

/// `shareHatAnchor`: a hat drawn in several layers (its crown, its brim's front, its band) is one
/// rigid thing. Each piece held at its own point on the hair under it goes as the hair bends there,
/// and the pieces part along their seam, so pieces that overlap ride the largest one's anchor. One
/// that swings on its own (a ribbon) keeps its own.
fn share_hat_anchor(playback: &Playback, held: &mut [(usize, Held)], image: &impl Fn(usize) -> Option<Art>) {
    let layers = &playback.layers;
    let face_height = playback.anchors.face.height() as f64;
    // `bindHangingPhysics`, as `Earwear` binds it from the same drawing once her mesh is built.
    let swings = |k: usize| {
        let index = held[k].0;
        let layer = &layers[index];
        let separate = playback.part_profile.as_ref().is_some_and(|p| p.parts.iter().any(|p| p.separate && p.layer.as_deref() == Some(layer.name.as_str())));
        let from = image(index).filter(|_| separate).and_then(|art| crate::earwear::ornament_hang_start(layer, art.width, art.height, |x, y| art.pixels[(y * art.width + x) * 4 + 3]));
        from.is_some_and(|from| layer.bottom() - from[1] > face_height * 0.05)
    };
    let pieces: Vec<usize> = (0..held.len())
        .filter(|&k| {
            let layer = &layers[held[k].0];
            layer.group.as_deref() == Some("head") && layer.role == "headwear" && matches!(held[k].1, Held::Rigid(_)) && !swings(k) && crate::mount::of(layer).is_none()
        })
        .collect();
    let mut placed = Vec::new();
    for &piece in &pieces {
        if placed.contains(&piece) {
            continue;
        }
        let mut group = vec![piece];
        let mut i = 0;
        while i < group.len() {
            for &other in &pieces {
                if !group.contains(&other) && layers[held[group[i]].0].overlaps(&layers[held[other].0]) {
                    group.push(other);
                }
            }
            i += 1;
        }
        placed.extend(&group);
        if group.len() < 2 {
            continue;
        }
        let area = |k: usize| layers[held[k].0].w * layers[held[k].0].h;
        let lead = group[1..].iter().fold(group[0], |lead, &k| if area(k) > area(lead) { k } else { lead });
        let shared = held[lead].1;
        let host_of = |h: &Held| if let Held::Rigid(hold) = h { Some(hold.host) } else { None };
        for &k in &group {
            if host_of(&held[k].1) == host_of(&shared) {
                held[k].1 = shared;
            }
        }
    }
}

/// A keyed accessory's own turn, less what its host's key already carries it by at its anchor
/// (`RigTurnKeyforms.AttachmentTurn`).
#[derive(Debug, Clone)]
struct Turn {
    own: Bound,
    host: Option<Bound>,
    anchor: [f64; 2],
    /// Where it takes its turn from her hair under it (`Patch`): those points, whose host's key follows the anchor's two.
    patch: Vec<[f64; 2]>,
}

/// `PATCH_POINTS`: how many points across, and down, an ornament's hair is read at.
const PATCH_POINTS: usize = 5;

/// `hairUnder`: the hair an ornament lies on, as points evenly over what of it lies there. As her head tilts, each lock
/// of her back hair falls its own way: between two of them the drawing shears, and a pixel across the anchor can stand
/// upright there while the hair about it has turned as her head has. An ornament is wider than that and stiff, so it
/// takes the turn of the whole.
#[derive(Debug, Clone)]
struct Patch(Vec<Sample>);

impl Patch {
    fn bind(mesh: &Mesh, host: usize, [left, top, right, bottom]: [f64; 4]) -> Option<Patch> {
        let triangles = mesh.ridden(host);
        let step = |from: f64, to: f64, i: usize| from + (to - from) * i as f64 / (PATCH_POINTS - 1) as f64;
        let samples: Vec<Sample> = (0..PATCH_POINTS)
            .flat_map(|row| (0..PATCH_POINTS).map(move |column| [step(left, right, column), step(top, bottom, row)]))
            .filter_map(|p| contact::bind(&mesh.rest, triangles, p))
            .collect();
        // Two rows and two columns at least, or it is no better than the one triangle.
        let first = samples.first()?.at();
        (samples.iter().any(|s| s.at()[0] != first[0]) && samples.iter().any(|s| s.at()[1] != first[1])).then_some(Patch(samples))
    }

    fn points(&self) -> impl Iterator<Item = [f64; 2]> {
        self.0.iter().map(Sample::at)
    }

    fn turn(&self, mesh: &Mesh, positions: &[[f32; 2]]) -> [f64; 2] {
        turn_of(&self.0.iter().map(|s| (s.at(), s.carried(&mesh.rest, positions))).collect::<Vec<_>>())
    }
}

/// `turnOf`: the turn (cosine, sine) that best takes points from where they rest to where they are (least squares,
/// about their middles); none when they are one point.
fn turn_of(points: &[([f64; 2], [f64; 2])]) -> [f64; 2] {
    let count = points.len() as f64;
    let sum = points.iter().fold([0.0; 4], |[x, y, tx, ty], (p, q)| [x + p[0], y + p[1], tx + q[0], ty + q[1]]);
    let [x, y, tx, ty] = sum.map(|v| v / count);
    let (mut along, mut across) = (0.0, 0.0);
    for (p, q) in points {
        let (dx, dy, mx, my) = (p[0] - x, p[1] - y, q[0] - tx, q[1] - ty);
        along += dx * mx + dy * my;
        across += dx * my - dy * mx;
    }
    let length = along.hypot(across);
    if length > 1e-6 { [along / length, across / length] } else { [1.0, 0.0] }
}

impl Turn {
    /// `hostKeyMove`: how far the host's key moves the anchor, and how far it turns there.
    fn host_move(&self, amount: f64, nod: f64) -> [f64; 4] {
        let Some(host) = &self.host else { return [0.0, 0.0, 1.0, 0.0] };
        let origin = keyform::offset(host, 0, amount, nod);
        if !self.patch.is_empty() {
            // Its turn as the ornament reads it, so that taking it off leaves the ornament its own.
            let moved = |(i, p): (usize, &[f64; 2])| {
                let o = keyform::offset(host, i + 2, amount, nod);
                (*p, [p[0] + o[0], p[1] + o[1]])
            };
            let [c, s] = turn_of(&self.patch.iter().enumerate().map(moved).collect::<Vec<_>>());
            return [origin[0], origin[1], c, s];
        }
        let across = keyform::offset(host, 1, amount, nod);
        let (dx, dy) = (1.0 + across[0] - origin[0], across[1] - origin[1]);
        let length = dx.hypot(dy);
        if length > 1e-6 { [origin[0], origin[1], dx / length, dy / length] } else { [origin[0], origin[1], 1.0, 0.0] }
    }

    /// `undoHostKey`: the rigid carry brings the host's key at the anchor; its own key already
    /// holds where it goes, so that is taken back off once.
    fn undo(&self, [mx, my, c, s]: [f64; 4], x: f64, y: f64) -> [f64; 2] {
        let (rx, ry) = (x - self.anchor[0] - mx, y - self.anchor[1] - my);
        [self.anchor[0] + rx * c + ry * s, self.anchor[1] - rx * s + ry * c]
    }
}

/// How an anchor is carried each frame (`RigLayerAttachment`'s `meshSamples`, else `deformAnime25DSecondaryPoint`).
#[derive(Debug, Clone)]
pub(crate) enum At {
    /// On one of its host's triangles, with the point a pixel across on the same triangle (`bindAttachmentMesh`,
    /// `offsetAttachmentMeshSample`): both carried as its host's mesh is.
    Mesh([Sample; 2]),
    /// On none of them: carried as a point of its host (`Lone`). (Seldom: boxed.)
    Lone(Box<Lone>),
}

impl At {
    /// `anchor` on `host`: on the first of its drawn triangles holding it at rest (`bindAttachmentMesh`, the same
    /// tolerance), else alone.
    pub(crate) fn bind(playback: &Playback, mesh: &Mesh, host: usize, anchor: [f64; 2]) -> At {
        // On her neck drawn through her collar's opening, the opening (`attachmentHosts`); on a garment along its
        // drawing, its even cells (`hostIndices`).
        let triangles = mesh.ridden(host);
        // A pixel across on the anchor's own triangle (`RigAttachmentMesh.offset`): located on
        // its own, it can fall in the next cell over, and the carry takes the turn of a seam.
        if let Some(origin) = contact::bind(&mesh.rest, triangles, anchor)
            && let Some(across) = origin.offset(&mesh.rest, [1.0, 0.0])
        {
            return At::Mesh([origin, across]);
        }
        At::Lone(Box::new(Lone::bind(playback, host, anchor)))
    }

    /// Where the anchor and the point a pixel across from it have gone this frame, its host carried to `positions`.
    pub(crate) fn carried(&self, mesh: &Mesh, positions: &[[f32; 2]]) -> [[f64; 2]; 2] {
        match self {
            At::Mesh([origin, across]) => [origin.carried(&mesh.rest, positions), across.carried(&mesh.rest, positions)],
            At::Lone(lone) => lone.placed,
        }
    }

    /// Alone, where it is to be carried as a point of its host.
    pub(crate) fn lone(&mut self) -> Option<&mut Lone> {
        match self {
            At::Mesh(_) => None,
            At::Lone(lone) => Some(lone.as_mut()),
        }
    }
}

/// An anchor on none of its host's triangles, carried each frame as a point of its host is: its host's deformation
/// at the anchor and at a pixel across (`writeAnime25DAttachmentTransform` without `meshSamples`:
/// `deformAnime25DSecondaryPoint` with its host's binding, `vertex` 0 and 1). The stage places it (`placed`) before
/// what is held there is carried.
#[derive(Debug, Clone)]
pub(crate) struct Lone {
    pub(crate) host: usize,
    pub(crate) anchor: [f64; 2],
    /// Its host's share of her chest at the anchor and across, where it is her top and her rig skins her top to her
    /// chest (`binding.chestWeights` sampled there); else none, all of it.
    pub(crate) chest: Option<[f32; 2]>,
    /// On a bust, its host's body key bound at the two points (`bindAttachmentRide`'s `bindBodyTurnKeyform`).
    pub(crate) key: Option<Bound>,
    /// Standing, what her bones turn its host by at the two points, bound there (`bindAttachmentRide`: its host's
    /// body key and limb column at the anchor and a pixel across).
    pub(crate) bones: Option<crate::figure::Rebound>,
    /// The two where they have gone this frame; as they rest until placed.
    pub(crate) placed: [[f64; 2]; 2],
}

impl Lone {
    fn bind(playback: &Playback, host: usize, anchor: [f64; 2]) -> Lone {
        let [x, y] = anchor;
        let width = playback.pixel_canvas.width as f64;
        let chest = playback.chest_weights.as_ref().filter(|_| playback.layers[host].role == "topwear").map(|w| [w.sample(x / width, y / width) as f32, w.sample((x + 1.0) / width, y / width) as f32]);
        let key = crate::figure::bust_key(playback, &playback.layers[host], &[[x as f32, y as f32], [(x + 1.0) as f32, y as f32]]);
        Lone { host, anchor, chest, key, bones: None, placed: [[x, y], [x + 1.0, y]] }
    }

    /// The anchor and the point across, at rest, as the reference player binds them (`Float32Array`).
    pub(crate) fn points(&self) -> [[f32; 2]; 2] {
        let [x, y] = self.anchor;
        [[x as f32, y as f32], [(x + 1.0) as f32, y as f32]]
    }
}

#[derive(Debug, Clone)]
enum Carry {
    /// `host`: what it is held on, whose lean it takes (`binding = {...host.secondaryDeformation}`).
    Rigid { host: usize, anchor: [f64; 2], at: At, coiffure: bool, patch: Option<Patch> },
    /// Each end on its own host (`deformNeckwearBridge` leans `bridge.upper` and `bridge.lower`).
    Bridge { upper: (usize, [f64; 2], At), lower: (usize, [f64; 2], At), weights: Vec<f32> },
}

/// One accessory held this way, bound to its hosts' meshes.
#[derive(Debug, Clone)]
pub(crate) struct Attachment {
    layer: usize,
    carry: Carry,
    turn: Option<Turn>,
    /// Whether it gives back its vertices as its keys have them (`Carried::keyed`): a head ornament's do, what hangs
    /// from it bending them (`hang_carried`), and what swings by chains it is given (`carried_swing`).
    gives_keyed: bool,
}

impl Attachment {
    /// Its layer, and the one layer it is held rigid on (a bridge has two).
    pub(crate) fn layer(&self) -> usize {
        self.layer
    }

    /// What it is held on: its host, or a bridge's two.
    pub(crate) fn hosts(&self) -> [Option<usize>; 2] {
        match &self.carry {
            Carry::Rigid { host, .. } => [Some(*host), None],
            Carry::Bridge { upper, lower, .. } => [Some(upper.0), Some(lower.0)],
        }
    }

    /// Its anchors on none of their hosts' triangles, to be placed each frame before it is carried.
    pub(crate) fn lones(&mut self) -> impl Iterator<Item = &mut Lone> {
        let ats: [Option<&mut At>; 2] = match &mut self.carry {
            Carry::Rigid { at, .. } => [Some(at), None],
            Carry::Bridge { upper, lower, .. } => [Some(&mut upper.2), Some(&mut lower.2)],
        };
        ats.into_iter().flatten().filter_map(At::lone)
    }

    /// Whether it turns by keys of its own as drawn (`attachmentTurn`).
    pub(crate) fn turned(&self) -> bool {
        self.turn.is_some()
    }

    /// Every accessory read at load (`playback.attachments`), bound to its host's triangles (or, its anchor on none
    /// of them, to its host's deformation there: `At::Lone`), with
    /// its own turn as drawn unless it swings whole by `hanging` (a hanging earring rides its swing,
    /// not a key); a head ornament whose chains hang, or what is given chains, gives back its vertices as its keys have
    /// them. In the order they are carried: as drawn, but what holds another before it, wherever it is drawn
    /// (`layAttached`).
    pub(crate) fn bind_all(playback: &Playback, mesh: &Mesh, hanging: impl Fn(usize) -> Option<crate::earwear::Hangs>) -> Vec<Attachment> {
        let swings = |layer: usize| hanging(layer) == Some(crate::earwear::Hangs::Whole);
        // (A host without a mesh of its own holds nothing.)
        let at = |hold: &Hold| mesh.ranges[hold.host].as_ref().map(|_| (hold.host, hold.anchor, At::bind(playback, mesh, hold.host, hold.anchor)));
        let held = playback
            .attachments
            .iter()
            .filter_map(|(layer, held)| {
                let range = mesh.ranges[*layer].clone()?;
                let rest = &mesh.rest[range];
                let (carry, carrier) = match held {
                    Held::Rigid(hold) => {
                        let (host, anchor, at) = at(hold)?;
                        let patch = hold.patch.filter(|_| matches!(at, At::Mesh(_))).and_then(|bounds| Patch::bind(mesh, host, bounds));
                        (Carry::Rigid { host, anchor, at, coiffure: hold.coiffure, patch }, *hold)
                    }
                    Held::Bridge { upper, lower } => {
                        let a = &playback.anchors;
                        let (top, bottom) = (a.neck_top? as f64, a.neck_bottom as f64);
                        let span = (playback.layers[*layer].h as f64 * 0.35).min((bottom - top) * 0.5).max(1.0);
                        let weights = rest.iter().map(|p| crate::shell::smooth((p[1] as f64 - (bottom - span / 2.0)) / span) as f32).collect();
                        (Carry::Bridge { upper: at(upper)?, lower: at(lower)?, weights }, *upper)
                    }
                };
                let turn = playback.turn_keyforms.as_ref().filter(|_| !swings(*layer)).and_then(|keys| {
                    let own = keyform::bind_part(keys, &playback.layers[*layer], rest)?;
                    let [x, y] = carrier.anchor;
                    let patch: Vec<[f64; 2]> = if let Carry::Rigid { patch: Some(patch), .. } = &carry { patch.points().collect() } else { Vec::new() };
                    let points: Vec<[f32; 2]> = [[x, y], [x + 1.0, y]].iter().chain(&patch).map(|p| [p[0] as f32, p[1] as f32]).collect();
                    let host = keyform::bind_part(keys, &playback.layers[carrier.host], &points);
                    Some(Turn { own, host, anchor: carrier.anchor, patch })
                });
                Some(Attachment { layer: *layer, carry, turn, gives_keyed: hanging(*layer) == Some(crate::earwear::Hangs::Below) || crate::given_chains::of(&playback.layers[*layer], playback.part_profile.as_ref()).is_some() })
            })
            .collect();
        Attachment::hosts_first(held)
    }

    fn hosts_first(held: Vec<Attachment>) -> Vec<Attachment> {
        fn lay(at: usize, held: &[Attachment], order: &mut Vec<usize>, seen: &mut [bool]) {
            if std::mem::replace(&mut seen[at], true) {
                return;
            }
            for host in held[at].hosts().into_iter().flatten() {
                if let Some(host) = held.iter().position(|a| a.layer == host) {
                    lay(host, held, order, seen);
                }
            }
            order.push(at);
        }
        let (mut order, mut seen) = (Vec::with_capacity(held.len()), vec![false; held.len()]);
        (0..held.len()).for_each(|at| lay(at, &held, &mut order, &mut seen));
        let mut held: Vec<Option<Attachment>> = held.into_iter().map(Some).collect();
        order.into_iter().filter_map(|at| held[at].take()).collect()
    }

    /// Sets the accessory in `positions` where its hosts there have gone this frame, by her head's
    /// `turn`; `keyed`, by its keys' shares of her turn and nod.
    /// `lean`: a standing figure leaning toward you or away, who shows what she carries nearer or
    /// further: held rigid, it takes its host's size there, about the point it is held at
    /// (`leanAnime25DAttachment`).
    /// `rest`: its own vertices as they rest this frame, what it carries to place (its `deformed`, which its
    /// `layerTransform` carries): `mesh.rest`, but for a gesture arm on its way up or down (`Gestures::lift_rest`).
    /// Where its hosts are is read against `mesh.rest` still: they are not lifted.
    /// Held rigid, it gives back its carry as the reference player writes it (`Carried`).
    pub(crate) fn apply(&self, mesh: &Mesh, rest: &[[f32; 2]], positions: &mut [[f32; 2]], turn: &HeadTurn, keyed: bool, lean: Option<&crate::figure::Body>) -> Option<Carried> {
        let (amount, nod) = (turn.amount, turn.nod_amount);
        let range = mesh.ranges[self.layer].clone()?;
        // `transform`: the host's surface at the anchor (or her hair under it, `Patch`) carries its rotation, never its stretch.
        let surface = |at: &At, positions: &[[f32; 2]]| {
            let [o, t] = at.carried(mesh, positions);
            let (dx, dy) = (t[0] - o[0], t[1] - o[1]);
            let length = dx.hypot(dy);
            let (c, s) = if length > 1e-6 { (dx / length, dy / length) } else { (1.0, 0.0) };
            (o, c, s)
        };
        // (By its host's kind: `attachment.binding.figurePitch`, the host's.)
        let leaned = |host: usize, anchor: [f64; 2]| lean.and_then(|b| b.lean_scale(host, anchor));
        let place = |(o, c, s): ([f64; 2], f64, f64), grown: Option<f64>, anchor: [f64; 2]| {
            let (c, s) = (c * grown.unwrap_or(1.0), s * grown.unwrap_or(1.0));
            move |p: [f64; 2]| {
                let (x, y) = (p[0] - anchor[0], p[1] - anchor[1]);
                [o[0] + x * c - y * s, o[1] + x * s + y * c]
            }
        };
        let carried = |host: usize, anchor: [f64; 2], at: &At, positions: &[[f32; 2]]| place(surface(at, positions), leaned(host, anchor), anchor);
        let host_move = self.turn.as_ref().map(|t| t.host_move(amount, nod));
        match &self.carry {
            Carry::Rigid { host, anchor, at, coiffure, patch } => {
                let (mut frame, grown) = (surface(at, positions), leaned(*host, *anchor));
                if let Some(patch) = patch {
                    [frame.1, frame.2] = patch.turn(mesh, positions);
                }
                let m = place(frame, grown, *anchor);
                // `carryWithCoiffure`: below the widest of her skull her back hair stays behind her
                // outline as her head turns, and would leave an ornament on her head's side where
                // it was. It goes across as the hair on her head's side does; her back hair still
                // carries its sway and its nod. A keyed head's ornament takes its own keys.
                let across = if *coiffure && !keyed && turn.moves(View::Full) && turn.sine() != 0.0 {
                    let (side, rear) = (turn.offset(View::Full, *anchor, Surface::FrontHair, 0.0, 1.0), turn.offset(View::Full, *anchor, Surface::BackHair, 0.0, 1.0));
                    [side[0] - rear[0], side[1] - rear[1]]
                } else {
                    [0.0, 0.0]
                };
                let gives = self.gives_keyed && self.turn.is_some();
                let mut keyed = Vec::with_capacity(if gives { range.len() } else { 0 });
                for (v, i) in range.enumerate() {
                    let r = rest[i];
                    let mut p = [r[0] as f64, r[1] as f64];
                    if let (Some(turn), Some(moved)) = (&self.turn, host_move) {
                        let o = keyform::offset(&turn.own, v, amount, nod);
                        p = turn.undo(moved, p[0] + o[0], p[1] + o[1]);
                        if gives {
                            keyed.push([p[0] as f32, p[1] as f32]);
                        }
                    }
                    let q = m(p);
                    positions[i] = [(q[0] + across[0]) as f32, (q[1] + across[1]) as f32];
                }
                // Its `layerTransform` as `writeAnime25DAttachmentTransform` and `carryWithCoiffure` leave it, in
                // f32, its lean (`leanAnime25DAttachment`) still to come.
                let ([ox, oy], c, s) = frame;
                let [x, y] = *anchor;
                let mut m = [c as f32, s as f32, 0.0, -s as f32, c as f32, 0.0, (ox - c * x + s * y) as f32, (oy - s * x - c * y) as f32, 1.0];
                m[6] = (m[6] as f64 + across[0]) as f32;
                m[7] = (m[7] as f64 + across[1]) as f32;
                let drawn = crate::earwear::leant(m, *anchor, grown);
                Some(Carried { layer: self.layer, m, anchor: *anchor, lean: grown, keyed: gives.then_some(keyed), drawn })
            }
            Carry::Bridge { upper, lower, weights } => {
                let (a, b) = (carried(upper.0, upper.1, &upper.2, positions), carried(lower.0, lower.1, &lower.2, positions));
                for (v, i) in range.enumerate() {
                    let r = rest[i];
                    let (x, y, w) = (r[0] as f64, r[1] as f64, weights[v] as f64);
                    let (mut keyed, mut above) = ([0.0, 0.0], [x, y]);
                    if let (Some(turn), Some(moved)) = (&self.turn, host_move) {
                        keyed = keyform::offset(&turn.own, v, amount, nod);
                        above = turn.undo(moved, x, y);
                    }
                    let (p, q) = (a(above), b([x, y]));
                    positions[i] = [(p[0] * (1.0 - w) + q[0] * w + keyed[0]) as f32, (p[1] * (1.0 - w) + q[1] * w + keyed[1]) as f32];
                }
                None
            }
        }
    }
}

/// A rigid accessory's carry this frame as the reference player writes its `layerTransform`
/// (`writeAnime25DAttachmentTransform`, then `carryWithCoiffure`): column-major 3×3 in f32, its
/// lean still to come. What an earring held there swings from (`EarwearPhysics.apply`).
#[derive(Debug, Clone)]
pub(crate) struct Carried {
    pub(crate) layer: usize,
    pub(crate) m: [f32; 9],
    /// The point it is held at (`attachment.x`, `attachment.y`).
    pub(crate) anchor: [f64; 2],
    /// Its host's size there as a standing figure leans (`leanAnime25DAttachment`), when she does.
    pub(crate) lean: Option<f64>,
    /// Its own vertices as its keys have them this frame, before the carry (`deformAttachmentTurn`'s `keyed`, f32),
    /// when it takes keys of its own and what hangs from it bends them (`Hangs::Below`), or it swings by chains it is
    /// given.
    pub(crate) keyed: Option<Vec<[f32; 2]>>,
    /// Its `layerTransform` as it is drawn: its lean taken, and where it swings whole, its swing in place of the carry
    /// (`Earwear::apply`). What lies in its own frame on it (a glint's star) goes by this, not by its keys.
    pub(crate) drawn: [f32; 9],
}
