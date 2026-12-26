//! Her arms (`RigArm`, `RigArmPendulum`, `RigArmDrape`, `RigArmSegment`, `RigArmChoreography`,
//! `swingArm`): each sleeve, hand and all, hangs from its shoulder as a pendulum. A standing
//! figure's hang plumb whichever way her chest leans, so one opens off her body as the other closes
//! in; the hand trails her body by about an eighth of a second, swings past and settles. A bust's
//! open and sway as she lifts or carries them (`armY`, `armPos`), one arm leading and the other
//! following, and as the director raises or swings each. A forearm and hand found in the drawing
//! sag a little on their own, and a raised forearm comes forward. Where the shoulder, elbow and
//! wrist are and how thick the sleeve is are read from the drawing once, as the Mac binds them.

use crate::driver::{Driver, Key};
use crate::package::{Anchors, Atlas, Layer};
use crate::shell::smooth;

/// `maxRigidArmRotationDegrees` (core `merope_rig_contract.json`): how far a drawn arm turns at most.
const MAXIMUM: f64 = 15.0 * std::f64::consts::PI / 180.0;
/// `openRadians`, `swayRadians`: how far a full lift opens an arm, a full sway carries it.
const OPEN: f64 = 14.0 * std::f64::consts::PI / 180.0;
const SWAY: f64 = 14.0 * std::f64::consts::PI / 180.0;
/// `RigArm.shrug`: how far a full lift raises her sleeves, in face-scaled pixels.
pub(crate) const SHRUG: f64 = 8.0;

/// How a pendulum arm is tuned (`RigArmDynamics.Swing`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Swing {
    inertia_gain: f64,
    hang: f64,
    hz: f64,
    damping: f64,
}

/// `figureSwing`: a standing figure's arms hang plumb (`hang` 1), trail her body and settle over
/// two or three swings.
pub(crate) const FIGURE: Swing = Swing { inertia_gain: 1.0, hang: 1.0, hz: 1.2, damping: 0.45 };
/// `bustSwing`: a bust's arm, drawn cropped at the shoulder and moved by a flat body, gives half a
/// roll back to gravity, and its shoulder's acceleration under-reads the roll in depth (4.5).
pub(crate) const BUST: Swing = Swing { inertia_gain: 4.5, hang: 0.5, hz: 1.6, damping: 0.55 };

/// What one arm is asked to do (`RigArmChoreography.DirectedIntent`): open off her body, bend at
/// the elbow, bring the forearm forward (0 hanging to 1), and sway across.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Intent {
    pub(crate) open: f64,
    pub(crate) bend: f64,
    pub(crate) reach: f64,
    pub(crate) sway: f64,
}

/// `HANGING_ARM`: a standing figure's arm hangs at its side and goes as her body carries it.
pub(crate) const HANGING: Intent = Intent { open: 0.0, bend: 0.0, reach: 0.0, sway: 0.0 };
/// With an elbow, 40% of a lift leaves the shoulder; the forearm turns out this far and mostly
/// comes forward (`elbowFlex`, `elbowReach`).
const ELBOW_FLEX: f64 = 0.18;
const ELBOW_REACH: f64 = 0.8;

fn finite(value: f64) -> f64 {
    if value.is_finite() { value } else { 0.0 }
}

/// A lift brings the forearm forward; drawing the arms in does not push it back (`forwardReach`).
fn forward_reach(lift: f64) -> f64 {
    (finite(lift) * ELBOW_REACH).clamp(0.0, 1.0)
}

/// One side's own lift (`SideIntent`): at the shoulder, all of it, or 60% with an elbow taking a
/// bend and a reach.
fn lift(lift: f64, elbow: bool) -> Intent {
    if elbow { Intent { open: lift * 0.6, bend: lift * ELBOW_FLEX, reach: forward_reach(lift), sway: 0.0 } } else { Intent { open: lift, ..HANGING } }
}

/// `RigArmChoreography.directed`: a directed raise and swing replace her own lift and sway by
/// their shares, at the shoulder and elbow together.
fn directed(automatic: Intent, sway: f64, raise: f64, swing: f64, raise_share: f64, swing_share: f64, elbow: bool) -> Intent {
    let raised = lift(raise, elbow);
    Intent {
        open: automatic.open * (1.0 - raise_share) + raised.open,
        bend: automatic.bend * (1.0 - raise_share) + raised.bend,
        reach: (automatic.reach * (1.0 - raise_share) + raised.reach).min(1.0),
        sway: sway * (1.0 - swing_share) + swing,
    }
}

/// `RigArmChoreography` (armChoreography.ts): as she lifts her arms one leads, the side she looks
/// or sways to (else each in turn), and the other follows with 40% of the lift, a quarter second
/// behind.
#[derive(Debug, Clone, Default)]
pub(crate) struct Choreography {
    sides: [Intent; 2],
    /// Which side leads (0 left, 1 right), while she lifts.
    lead: Option<usize>,
    follower: usize,
    followed: f64,
    started: bool,
    next_lead: usize,
}

impl Choreography {
    fn new() -> Choreography {
        Choreography { next_lead: 1, ..Choreography::default() }
    }

    /// `step`: `open` her lift, `sway` her carry across, `head_turn` where she looks; not
    /// `dynamic` (her physics off), the follower is where it is asked at once.
    fn step(&mut self, open: f64, sway: f64, head_turn: f64, elbows: [bool; 2], dt: f64, dynamic: bool) {
        let open = finite(open);
        if self.lead.is_none() && open.abs() >= 0.08 {
            let lead = self.choose(head_turn, sway);
            self.lead = Some(lead);
            self.follower = 1 - lead;
        } else if self.lead.is_some() && open.abs() < 0.03 {
            self.lead = None;
        }
        let target = if self.lead.is_none() { open } else { open * 0.4 };
        let dt = if dt.is_finite() { dt.max(0.0) } else { 0.0 };
        if self.started && dynamic {
            self.followed += (target - self.followed) * (1.0 - (-dt / 0.25).exp());
        } else {
            // Set where it is asked by its first step with time in it (the Mac's first frame
            // always has some), and at each step without her physics.
            self.started |= dt > 0.0;
            self.followed = target;
        }
        for (side, elbow) in elbows.into_iter().enumerate() {
            self.sides[side] = lift(if side == self.follower { self.followed } else { open }, elbow);
        }
    }

    fn choose(&mut self, head_turn: f64, sway: f64) -> usize {
        let (head, sway) = (finite(head_turn), finite(sway));
        let chosen = if head.abs() >= 0.05 {
            usize::from(head > 0.0)
        } else if sway.abs() >= 0.1 {
            usize::from(sway > 0.0)
        } else {
            self.next_lead
        };
        self.next_lead = 1 - chosen;
        chosen
    }
}

/// A layer's drawing, as straight colour and alpha (`RigContactRaster`).
struct Raster<'a> {
    pixels: &'a [u8],
    stride: usize,
    origin: [usize; 2],
    width: usize,
    height: usize,
}

impl<'a> Raster<'a> {
    /// Read from the atlas as drawn, where the web reads the arm's own pixels (`readBindingPixels`): the same for an
    /// arm in a block of its own, as each is in a package, the only repaint of an arm being where a piece is cut from
    /// it, which both read. An arm drawn from a block another layer's repaints or seams fall on would read those.
    fn of(layer: &Layer, atlas: &'a Atlas) -> Option<Raster<'a>> {
        let (aw, ah) = (atlas.width as usize, atlas.height as usize);
        let x0 = (layer.atlas.x as f64 * aw as f64).round() as usize;
        let y0 = (layer.atlas.y as f64 * ah as f64).round() as usize;
        let width = ((layer.atlas.w as f64 * aw as f64).round() as usize).min(aw.saturating_sub(x0));
        let height = ((layer.atlas.h as f64 * ah as f64).round() as usize).min(ah.saturating_sub(y0));
        (width >= 2 && height >= 2).then_some(Raster { pixels: atlas.levels.first()?, stride: aw, origin: [x0, y0], width, height })
    }

    fn at(&self, x: usize, y: usize) -> usize {
        ((self.origin[1] + y) * self.stride + self.origin[0] + x) * 4
    }

    fn opaque(&self, x: usize, y: usize) -> bool {
        self.pixels[self.at(x, y) + 3] >= 128
    }

    /// Its opaque pixels' middles on the canvas, for `layer` (`eachOpaque`).
    fn each_opaque(&self, layer: &Layer) -> impl Iterator<Item = [f64; 2]> + '_ {
        let [lx, ly, lw, lh] = layer.rect();
        let (sx, sy) = (lw / self.width as f64, lh / self.height as f64);
        (0..self.height).flat_map(move |y| (0..self.width).filter(move |&x| self.opaque(x, y)).map(move |x| [lx + (x as f64 + 0.5) * sx, ly + (y as f64 + 0.5) * sy]))
    }

    /// Its straight colour (the atlas is premultiplied).
    fn color(&self, x: usize, y: usize) -> [i32; 3] {
        let i = self.at(x, y);
        let a = self.pixels[i + 3] as i32;
        if a == 0 {
            return [0; 3];
        }
        std::array::from_fn(|c| (self.pixels[i + c] as i32 * 255 + a / 2) / a)
    }
}

/// `RigArm.touching`: whether two sleeves' drawings meet, within two pixels, in six places.
fn touching(first: (&Layer, &Raster), second: (&Layer, &Raster)) -> bool {
    let cell = |p: [f64; 2]| ((p[0] / 2.0).floor() as i64, (p[1] / 2.0).floor() as i64);
    let occupied: std::collections::HashSet<(i64, i64)> = second.1.each_opaque(second.0).map(cell).collect();
    first
        .1
        .each_opaque(first.0)
        .filter(|p| {
            let (cx, cy) = cell(*p);
            (-1..=1).any(|dy| (-1..=1).any(|dx| occupied.contains(&(cx + dx, cy + dy))))
        })
        .take(6)
        .count()
        >= 6
}

/// Whether her two hands touch, and so move as one (`armsLinked`).
pub(crate) fn linked(layers: &[Layer], atlas: &Atlas) -> bool {
    let sleeve = |side: &str| layers.iter().find(|l| l.role == "handwear" && l.side.as_deref() == Some(side));
    match (sleeve("L"), sleeve("R")) {
        (Some(l), Some(r)) => match (Raster::of(l, atlas), Raster::of(r, atlas)) {
            (Some(a), Some(b)) => touching((l, &a), (r, &b)),
            _ => false,
        },
        _ => false,
    }
}

/// Whether a hand rests on her head (`RigArm.handTouchesHead`): her sleeves cover at least 2% of
/// her face's box within an ellipse a little wider and taller than it.
pub(crate) fn on_head(layers: &[Layer], anchors: &Anchors, atlas: &Atlas) -> bool {
    let face = &anchors.face;
    let (x0, y0, x1, y1) = (face.x0 as f64, face.y0 as f64, face.x1 as f64, face.y1 as f64);
    let (rx, ry) = ((x1 - x0) / 2.0 * 1.25, (y1 - y0) / 2.0 * 1.2);
    if !(rx > 0.0 && ry > 0.0) {
        return false;
    }
    let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    let mut covered = 0.0;
    for layer in layers.iter().filter(|l| l.role == "handwear") {
        let Some(image) = Raster::of(layer, atlas) else { continue };
        let [_, _, lw, lh] = layer.rect();
        let area = lw / image.width as f64 * (lh / image.height as f64);
        for [x, y] in image.each_opaque(layer) {
            let (dx, dy) = ((x - cx) / rx, (y - cy) / ry);
            if dx * dx + dy * dy <= 1.0 {
                covered += area;
            }
        }
    }
    covered >= (x1 - x0) * (y1 - y0) * 0.02
}

/// `RigShoulder.isSkinTone`.
fn skin_tone([r, g, b]: [i32; 3]) -> bool {
    r > 100 && r > g + 3 && g > b - 12 && r - b > 8 && r - g < 85
}

/// `largestPatch`: the pixels of the largest patch of `marked`, rows of `width`: touching side by side or up and down.
fn largest_patch(mut marked: Vec<bool>, width: usize) -> usize {
    let (mut largest, mut open) = (0, Vec::new());
    for start in 0..marked.len() {
        if !std::mem::take(&mut marked[start]) {
            continue;
        }
        open.push(start);
        let mut size = 0;
        while let Some(at) = open.pop() {
            size += 1;
            let x = at % width;
            let beside = [(x > 0).then(|| at - 1), (x + 1 < width).then_some(at + 1), at.checked_sub(width), Some(at + width)];
            for next in beside.into_iter().flatten() {
                if marked.get_mut(next).is_some_and(std::mem::take) {
                    open.push(next);
                }
            }
        }
        largest = largest.max(size);
    }
    largest
}

/// One arm as drawn (`RigArm`): where it hangs from, how thick and long it is, whether its sleeve
/// drapes, and its elbow and wrist where the drawing shows them.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Arm {
    outward: f64,
    pivot: [f64; 2],
    radius: f64,
    reach: f64,
    length: f64,
    scale: f64,
    cut_y: Option<f64>,
    drape: bool,
    elbow: Option<[f64; 2]>,
    wrist: Option<[f64; 2]>,
}

/// `cutBand`.
const CUT_BAND: f64 = 0.45;

fn segment_distance(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let length2 = dx * dx + dy * dy;
    let t = if length2 > 0.0 { (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / length2).clamp(0.0, 1.0) } else { 0.0 };
    (p[0] - a[0] - dx * t).hypot(p[1] - a[1] - dy * t)
}

fn ray_distance(p: [f64; 2], a: [f64; 2], d: [f64; 2]) -> f64 {
    let length2 = d[0] * d[0] + d[1] * d[1];
    let t = if length2 > 0.0 { (((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / length2).max(0.0) } else { 0.0 };
    (p[0] - a[0] - d[0] * t).hypot(p[1] - a[1] - d[1] * t)
}

impl Arm {
    /// `RigArm.bind`: the shoulder is the skeleton's where it lies on the sleeve, else the
    /// sleeve's drawing nearest where a shoulder would be; a sleeve drawn reaching above it is
    /// posed and keeps 30% of the swing; one with no patch of skin of any size in its lower half drapes.
    fn bind(layer: &Layer, image: &Raster, anchors: &Anchors, content_bottom: f64) -> Option<Arm> {
        let side = layer.side.as_deref().filter(|s| *s == "L" || *s == "R")?;
        let face = &anchors.face;
        let (fw, fh) = ((face.x1 - face.x0) as f64, (face.y1 - face.y0) as f64);
        if !(fw > 0.0 && fh > 0.0) {
            return None;
        }
        let [lx, ly, lw, lh] = layer.rect();
        let (w, h) = (image.width, image.height);
        let (sx, sy) = (lw / w as f64, lh / h as f64);
        let joint = |name: &str| anchors.joint(&format!("{name}{side}")).map(|j| [j[0] as f64, j[1] as f64]);
        let found = joint("shoulder");
        let shoulder = found.unwrap_or([anchors.neck_pivot.x as f64 + if side == "L" { -1.0 } else { 1.0 } * fw * 0.72, anchors.neck_bottom as f64 + fh * 0.04]);
        let shoulder_top = anchors.neck_bottom as f64 - fh * 0.05;
        let (mut nearest, mut hit, mut area) = (f64::INFINITY, None, 0usize);
        for y in 0..h {
            let above = ly + (y as f64 + 0.5) * sy < shoulder_top;
            for x in 0..w {
                if !image.opaque(x, y) {
                    continue;
                }
                area += 1;
                if above {
                    continue;
                }
                let distance = (lx + (x as f64 + 0.5) * sx - shoulder[0]).hypot(ly + (y as f64 + 0.5) * sy - shoulder[1]);
                if distance < nearest {
                    nearest = distance;
                    hit = Some((x, y));
                }
            }
        }
        let (hx, hy) = hit.filter(|_| area >= 16)?;
        let run = |y: usize| {
            let seed = (0..w).find_map(|d| {
                if hx >= d && image.opaque(hx - d, y) {
                    Some(hx - d)
                } else if hx + d < w && image.opaque(hx + d, y) {
                    Some(hx + d)
                } else {
                    None
                }
            })?;
            let (mut left, mut right) = (seed, seed);
            while left > 0 && image.opaque(left - 1, y) {
                left -= 1;
            }
            while right < w - 1 && image.opaque(right + 1, y) {
                right += 1;
            }
            Some((left, right))
        };
        let girth = run((h - 1).min(hy + ((h as f64 * 0.06).round() as usize).max(1))).unwrap_or((hx, hx));
        let radius = ((girth.1 - girth.0 + 1) as f64 * sx / 2.0).max(2.0);
        let joint_delta = (h as f64).min((radius * 0.7 / sy).round()) as usize;
        let joint_row = (h - 1).min(hy + joint_delta);
        let span = run(joint_row).unwrap_or(girth);
        let on_sleeve = found.is_some_and(|f| f[0] >= lx - radius && f[0] <= lx + lw + radius && f[1] >= ly - radius && f[1] <= ly + lh);
        let pivot = match found.filter(|_| on_sleeve) {
            Some(f) => f,
            None => [lx + (span.0 + span.1 + 1) as f64 / 2.0 * sx, ly + (joint_row as f64 + 0.5) * sy],
        };
        let rows = |v: f64| (v.floor().max(0.0) as usize).min(h);
        let raised = (0..rows((pivot[1] - radius - ly) / sy)).map(|y| (0..w).filter(|&x| image.opaque(x, y)).count()).sum::<usize>();
        let posed = raised as f64 / area as f64 > 0.05;
        let cut_columns = (0..w).filter(|&x| image.opaque(x, h.saturating_sub(2)) && image.opaque(x, h.saturating_sub(4))).count();
        let cut = (ly + lh - content_bottom).abs() <= 0.5 && cut_columns as f64 * sx >= radius * 0.5;
        let lower_row = rows((pivot[1] + (ly + lh - pivot[1]) * 0.5 - ly) / sy);
        let (mut lower, mut skin) = (0usize, vec![false; (h - lower_row) * w]);
        for y in lower_row..h {
            for x in (0..w).filter(|&x| image.opaque(x, y)) {
                lower += 1;
                if skin_tone(image.color(x, y)) {
                    skin[(y - lower_row) * w + x] = true;
                }
            }
        }
        // One patch of skin is a hand or a forearm showing; the many small spots of a pale printed fabric are not.
        let drape = !posed && lower > 0 && (largest_patch(skin, w) as f64 / lower as f64) < 0.05;
        // Elbow and wrist wherever the arm is posed, inside the sleeve's box, a bone apart, with
        // drawing past each.
        let in_box = |j: [f64; 2]| j[0] >= lx - radius * 0.5 && j[0] <= lx + lw + radius * 0.5 && j[1] >= ly - radius * 0.5 && j[1] <= ly + lh + radius * 0.5;
        let past = |j: [f64; 2], d: [f64; 2], beyond: f64| {
            let length = d[0].hypot(d[1]);
            if length <= 0.0 {
                return 0;
            }
            let mut count = 0;
            for y in 0..h {
                for x in (0..w).filter(|&x| image.opaque(x, y)) {
                    if ((lx + (x as f64 + 0.5) * sx - j[0]) * d[0] + (ly + (y as f64 + 0.5) * sy - j[1]) * d[1]) / length > beyond {
                        count += 1;
                    }
                }
            }
            count
        };
        let shown = |pixels: usize| pixels as f64 * sx * sy >= radius * radius * 0.5;
        let (elbow_joint, wrist_joint) = (joint("elbow"), joint("wrist"));
        let elbow = elbow_joint.filter(|e| !cut && in_box(*e) && (e[0] - pivot[0]).hypot(e[1] - pivot[1]) > radius * 1.5).filter(|e| {
            let ahead = wrist_joint.map_or([e[0] - pivot[0], e[1] - pivot[1]], |w| [w[0] - e[0], w[1] - e[1]]);
            shown(past(*e, ahead, radius * 0.5))
        });
        // A hand hidden in a draped sleeve is cloth, which trails on its own.
        let wrist = elbow.and_then(|e| {
            wrist_joint.filter(|j| !drape && in_box(*j) && (j[0] - e[0]).hypot(j[1] - e[1]) > radius && shown(past(*j, [j[0] - e[0], j[1] - e[1]], radius * 0.25)))
        });
        Some(Arm {
            outward: if side == "L" { 1.0 } else { -1.0 },
            pivot,
            radius,
            reach: (ly + lh - pivot[1]).max(fh * 2.2),
            length: ly + lh - pivot[1],
            scale: if posed { 0.3 } else { 1.0 },
            cut_y: cut.then_some(ly + lh),
            drape,
            elbow,
            wrist,
        })
    }

    pub(crate) fn drape_weight(&self, y: f64) -> f64 {
        if self.drape { smooth((y - self.pivot[1] - self.length * 0.35) / (self.length * (1.0 - 0.35))) } else { 0.0 }
    }

    /// `segmentShares`: a point's share of the forearm's and the hand's own turns, by the nearer
    /// bone, blended across the joint's thickness.
    fn shares(&self, p: [f64; 2]) -> (f64, f64) {
        let Some(elbow) = self.elbow else { return (0.0, 0.0) };
        let ahead = self.wrist.map_or([elbow[0] - self.pivot[0], elbow[1] - self.pivot[1]], |w| [w[0] - elbow[0], w[1] - elbow[1]]);
        let band = self.radius.max(1.0);
        let upper = segment_distance(p, self.pivot, elbow);
        let fore = smooth((upper - ray_distance(p, elbow, ahead)) / band + 0.5);
        let Some(wrist) = self.wrist else { return (fore, 0.0) };
        let forearm = segment_distance(p, elbow, wrist);
        (fore, smooth((forearm - ray_distance(p, wrist, ahead)) / (band * 0.6).max(1.0) + 0.5))
    }

    /// `segmentPoint`: a forearm reached toward the viewer drawn shorter, its hand nearer and
    /// larger; then the hand turned about the (moved) wrist and the forearm about the elbow, in
    /// rest space.
    fn segment_point(&self, rest: [f64; 2], forearm: f64, hand: f64, reach: f64, (fore, own): (f64, f64)) -> [f64; 2] {
        let mut point = rest;
        let mut wrist_point = self.wrist.unwrap_or([0.0, 0.0]);
        if let (Some(elbow), Some(wrist)) = (self.elbow, self.wrist)
            && reach > 0.0
        {
            let (ux, uy) = (wrist[0] - elbow[0], wrist[1] - elbow[1]);
            let length = ux.hypot(uy);
            if length > 0.0 {
                let (shorten, grow, ax, ay) = (0.35 * reach, 0.15 * reach, ux / length, uy / length);
                let along = (rest[0] - elbow[0]) * ax + (rest[1] - elbow[1]) * ay;
                let across = (rest[0] - elbow[0]) * -ay + (rest[1] - elbow[1]) * ax;
                let wrist_along = length * (1.0 - shorten);
                let mut seen = if along <= length { along * (1.0 - shorten) } else { along - shorten * length };
                seen += (seen - wrist_along) * grow * own;
                seen = along + (seen - along) * fore;
                let width = across * (1.0 + grow * own);
                point = [elbow[0] + ax * seen - ay * width, elbow[1] + ay * seen + ax * width];
                wrist_point = [elbow[0] + ax * wrist_along, elbow[1] + ay * wrist_along];
            }
        }
        let turn = |p: [f64; 2], about: [f64; 2], angle: f64| {
            let (s, c) = angle.sin_cos();
            let (x, y) = (p[0] - about[0], p[1] - about[1]);
            [about[0] + x * c - y * s, about[1] + x * s + y * c]
        };
        if self.wrist.is_some() && hand * own != 0.0 {
            point = turn(point, wrist_point, hand * own);
        }
        if let Some(elbow) = self.elbow
            && forearm * fore != 0.0
        {
            point = turn(point, elbow, forearm * fore);
        }
        point
    }
}

/// `armPendulum.ts`'s segment: a forearm or hand settling toward the arm above it, sagging a little.
#[derive(Debug, Clone, Copy)]
struct Segment {
    hz: f64,
    damping: f64,
    sag: f64,
    max_bend: f64,
    state: f64,
    velocity: f64,
}

impl Segment {
    const fn new(hz: f64, damping: f64, sag: f64, max_bend: f64) -> Segment {
        Segment { hz, damping, sag, max_bend, state: 0.0, velocity: 0.0 }
    }

    fn step(&mut self, above: f64, roll: f64, dt: Option<f64>, bend: f64) -> f64 {
        let target = above * (1.0 - self.sag) - roll * self.sag + finite(bend);
        match dt {
            None => (self.state, self.velocity) = (target, 0.0),
            Some(dt) => {
                let omega = std::f64::consts::TAU * self.hz;
                self.velocity += (-omega * omega * (self.state - target) - 2.0 * self.damping * omega * self.velocity) * dt;
                self.state += self.velocity * dt;
                if !self.state.is_finite() || !self.velocity.is_finite() {
                    (self.state, self.velocity) = (target, 0.0);
                }
            }
        }
        (self.state - above).clamp(-self.max_bend, self.max_bend)
    }
}

/// One side's arm in motion: its pendulum, its sleeve's drape, its forearm and hand.
#[derive(Debug, Clone)]
struct Motion {
    /// Which way is away from her body: 1 on her left, -1 on her right.
    outward: f64,
    state: f64,
    velocity: f64,
    /// Where its last step found its shoulder, which her sleeve's volume hangs from.
    shoulder: Option<[f64; 2]>,
    /// That, as its next step takes the shoulder's speed from it: unknown before its first, and at the first two after a
    /// swap.
    last: Option<[f64; 2]>,
    /// The next step finds the shoulder of a package just taken, on bones not yet posed (`unposed`).
    unposed: bool,
    support_velocity: Option<[f64; 2]>,
    drape: f64,
    drape_velocity: f64,
    forearm: Segment,
    hand: Segment,
    /// How far its forearm has come forward.
    reach: Segment,
    /// This frame's turns: the arm's, its drape's, its forearm's and hand's; and its reach.
    angles: [f64; 4],
    reached: f64,
    /// Whether it has had its first step with time in it (`initialized`), each side its own, as each side's pendulum is.
    started: bool,
}

impl Motion {
    fn new(outward: f64) -> Motion {
        Motion {
            outward,
            state: 0.0,
            velocity: 0.0,
            shoulder: None,
            last: None,
            unposed: false,
            support_velocity: None,
            drape: 0.0,
            drape_velocity: 0.0,
            forearm: Segment::new(1.6, 0.4, 0.3, 0.35),
            hand: Segment::new(2.4, 0.45, 0.25, 0.22),
            reach: Segment::new(1.4, 0.8, 0.0, 1.0),
            angles: [0.0; 4],
            reached: 0.0,
            started: false,
        }
    }

    /// `RigArmPendulum`, `RigArmDrape`, `RigArmSegment`: toward what it is asked to do, from its shoulder and over how
    /// far it reaches (`support`; none where she has no sleeve), her chest rolled by `roll`.
    fn step(&mut self, intent: Intent, support: Option<([f64; 2], f64)>, tuning: Swing, roll: f64, dt: f64, physics: bool) {
        // Its first step with time in it sets it where it is asked (`initialized`: the Mac's first
        // frame always has some), as does every step without her physics (`!input.dynamic`).
        let started = self.started;
        self.started |= dt > 0.0;
        let dt = (started && dt > 0.0 && physics).then_some(dt.min(0.05));
        let unposed = std::mem::take(&mut self.unposed);
        self.shoulder = support.map(|(at, _)| at);
        // Open off her body and swayed across as asked; plumb whichever way her chest leans,
        // as far as it hangs.
        let target = self.outward * finite(intent.open) * OPEN - finite(intent.sway) * SWAY - tuning.hang * roll;
        match dt {
            None => {
                (self.state, self.velocity, self.support_velocity) = (target, 0.0, None);
                self.last = self.shoulder;
            }
            Some(dt) => {
                // Her shoulder's acceleration swings the arm the other way.
                let velocity = support.and_then(|(at, _)| self.last.map(|l| [(at[0] - l[0]) / dt, (at[1] - l[1]) / dt]));
                let accel = match (velocity, self.support_velocity) {
                    (Some(v), Some(u)) => [((v[0] - u[0]) / dt).clamp(-20000.0, 20000.0), ((v[1] - u[1]) / dt).clamp(-20000.0, 20000.0)],
                    _ => [0.0, 0.0],
                };
                (self.last, self.support_velocity) = (self.shoulder.filter(|_| !unposed), velocity);
                let omega = std::f64::consts::TAU * tuning.hz * (1.0 + self.outward * 0.04);
                let world = self.state + roll;
                let inertia = support.map_or(0.0, |(_, reach)| tuning.inertia_gain * (accel[0] * world.cos() + accel[1] * world.sin()) / reach.max(1.0));
                let acceleration = -omega * omega * (self.state - target) - 2.0 * tuning.damping * omega * self.velocity + inertia;
                self.velocity += acceleration * dt;
                self.state += self.velocity * dt;
                if !self.state.is_finite() || !self.velocity.is_finite() {
                    (self.state, self.velocity) = (target, 0.0);
                }
            }
        }
        let angle = MAXIMUM * (self.state / MAXIMUM).tanh();
        // The sleeve's drape: softer, gravity pulling it toward plumb as it trails.
        let drape_target = angle * 0.7 - roll * 0.3;
        match dt {
            None => (self.drape, self.drape_velocity) = (drape_target, 0.0),
            Some(dt) => {
                let omega = std::f64::consts::TAU * 0.85;
                self.drape_velocity += (-omega * omega * (self.drape - drape_target) - 2.0 * 0.35 * omega * self.drape_velocity) * dt;
                self.drape += self.drape_velocity * dt;
            }
        }
        let drape = MAXIMUM * (self.drape / MAXIMUM).tanh();
        // The right forearm bends the other way.
        let forearm = self.forearm.step(angle, roll, dt, intent.bend * self.outward);
        let hand = self.hand.step(angle + forearm, roll, dt, 0.0);
        self.reached = self.reach.step(0.0, 0.0, dt, intent.reach).max(0.0);
        self.angles = [angle, drape, forearm, hand];
    }
}

/// An arm bound to its sleeve's layer, and how it moves.
#[derive(Debug, Clone)]
struct Side {
    layer: usize,
    arm: Arm,
    weights: Vec<f32>,
    shares: Vec<(f64, f64)>,
    /// The drawn point nearest its shoulder, which carries it (`jointVertex`).
    joint: usize,
    motion: Motion,
}

/// Her arms (`RigSoftBodyMotion`'s): a standing figure's hanging (`HANGING_ARM`, `figureSwing`), a
/// bust's as she moves them (`bustSwing`).
#[derive(Debug, Clone)]
pub(crate) struct Arms {
    sides: Vec<Side>,
    /// How an arm would move on each side that has no sleeve: nothing is drawn by it, but the next package's sleeve
    /// there goes on from it (`carry_on`).
    bare: Vec<Motion>,
    swing: Swing,
    choreography: Choreography,
    /// How far her sleeves are shrugged up this frame, which a sleeve's cut edge does not show.
    shrug: f64,
}

impl Arms {
    /// Each sleeve's arm as drawn, unless the two hands touch (and so move as one, unswung).
    pub(crate) fn new(layers: &[Layer], anchors: &Anchors, ranges: &[Option<std::ops::Range<usize>>], rest: &[[f32; 2]], atlas: Option<&Atlas>, swing: Swing) -> Arms {
        let content_bottom = layers.iter().map(Layer::bottom).fold(0.0, f64::max);
        let linked = atlas.is_some_and(|atlas| linked(layers, atlas));
        let sides: Vec<Side> = atlas
            .filter(|_| !linked)
            .map(|atlas| {
                layers
                    .iter()
                    .enumerate()
                    .filter(|(_, l)| l.role == "handwear")
                    .filter_map(|(i, l)| {
                        let arm = Arm::bind(l, &Raster::of(l, atlas)?, anchors, content_bottom)?;
                        let points = &rest[ranges[i].clone()?];
                        let weights = points
                            .iter()
                            .map(|p| smooth(((p[0] as f64 - arm.pivot[0]).hypot(p[1] as f64 - arm.pivot[1]) - arm.radius * 0.25) / (arm.radius * 1.5 - arm.radius * 0.25)) as f32)
                            .collect();
                        let shares = points.iter().map(|p| arm.shares([p[0] as f64, p[1] as f64])).collect();
                        let distance = |p: &[f32; 2]| (p[0] as f64 - arm.pivot[0]).hypot(p[1] as f64 - arm.pivot[1]);
                        let joint = (0..points.len()).fold(0, |best, i| if distance(&points[i]) < distance(&points[best]) { i } else { best });
                        let motion = Motion::new(arm.outward);
                        Some(Side {
                            layer: i,
                            arm,
                            weights,
                            shares,
                            joint,
                            motion,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        let bare = [1.0, -1.0].into_iter().filter(|outward| sides.iter().all(|s| s.arm.outward != *outward)).map(Motion::new).collect();
        Arms { sides, bare, swing, choreography: Choreography::new(), shrug: 0.0 }
    }

    /// Takes from `last`, her arms on the package this one replaces, how they were moving (stage.ts `commitSwap`: the
    /// same pendulums, drapes and segments, by side, with a sleeve or without, and the same choreography). Where its
    /// shoulders were says nothing of how hers move now, so neither they nor their speed are taken, nor where the first
    /// step finds hers: a standing figure's hips tilt with her lean only as that step ends (`changeSupport`).
    pub(crate) fn carry_on(&mut self, last: &Arms) {
        self.choreography = last.choreography.clone();
        for motion in self.sides.iter_mut().map(|s| &mut s.motion).chain(&mut self.bare) {
            if let Some(was) = last.sides.iter().map(|s| &s.motion).chain(&last.bare).find(|m| m.outward == motion.outward) {
                *motion = Motion { angles: motion.angles, reached: motion.reached, last: None, unposed: true, support_velocity: None, ..was.clone() };
            }
        }
    }

    /// The layers of the sleeves an arm is bound on.
    pub(crate) fn layers(&self) -> Vec<usize> {
        self.sides.iter().map(|s| s.layer).collect()
    }

    /// The sides she has an arm bound on (`L`, `R`).
    pub(crate) fn bound(&self) -> Vec<&'static str> {
        self.sides.iter().map(|s| if s.arm.outward > 0.0 { "L" } else { "R" }).collect()
    }

    /// Each arm drawn at its full size (`scale` 1): its layer, its shoulder and length as drawn,
    /// where the canvas cuts it and whether its sleeve drapes (`RigSoftBodyMotion.bind`'s parts).
    pub(crate) fn sleeves(&self) -> impl Iterator<Item = (usize, [f64; 2], f64, Option<f64>, bool)> + '_ {
        self.sides.iter().filter(|s| s.arm.scale == 1.0).map(|s| (s.layer, s.arm.pivot, s.arm.length, s.arm.cut_y, s.arm.drape))
    }

    /// Where `layer`'s arm hung from when it last stepped (`RigSoftBodyMotion.Shoulder`).
    pub(crate) fn shoulder(&self, layer: usize) -> Option<[f64; 2]> {
        self.sides.iter().find(|s| s.layer == layer)?.motion.shoulder
    }

    /// Each arm's layer, its drawn point nearest the shoulder and its shoulder as drawn.
    pub(crate) fn joints(&self) -> impl Iterator<Item = (usize, usize, [f64; 2])> + '_ {
        self.sides.iter().map(|s| (s.layer, s.joint, s.arm.pivot))
    }

    /// Steps the lead and follow of her lift (`armY`), standing too, where her arms only hang: a bust she becomes goes
    /// on from it (`carry_on`). Gives which sides have an elbow, left first.
    pub(crate) fn choreograph(&mut self, d: &Driver, dt: f64, physics: bool) -> [bool; 2] {
        let elbow = |outward: f64| self.sides.iter().any(|s| s.arm.outward == outward && s.arm.elbow.is_some());
        let elbows = [elbow(1.0), elbow(-1.0)];
        self.choreography.step(d[Key::armY], d[Key::armPos], d[Key::angleX], elbows, dt, physics);
        elbows
    }

    /// A bust's arms as she moves them (`RigSoftBodyMotion.step` with `bustSwing`): the lead and
    /// follow of her lift (`armY`), her carry across (`armPos`), each side's directed raise and
    /// swing by `authority`'s share, from her shoulders (`shoulder`, by layer) on her body rolled by
    /// `roll`, raised by `shrug`.
    /// Without her `physics` each arm is where it is asked at once.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn step_bust(&mut self, d: &Driver, authority: &Driver, shoulder: impl Fn(usize) -> [f64; 2], roll: f64, shrug: f64, dt: f64, physics: bool) {
        let elbows = self.choreograph(d, dt, physics);
        let share = |k: Key| authority[k].clamp(0.0, 1.0);
        let intents = [0, 1].map(|side| {
            let (raise, swing) = [(Key::armRaiseL, Key::armSwingL), (Key::armRaiseR, Key::armSwingR)][side];
            directed(self.choreography.sides[side], d[Key::armPos], d[raise], d[swing], share(raise), share(swing), elbows[side])
        });
        self.shrug = shrug;
        self.pendulum(intents, |i, _| shoulder(i), roll, dt, physics);
    }

    /// Steps each arm hanging from its shoulder, carried by her chest (`shoulder`, by layer, joint
    /// vertex and drawn shoulder; her chest turns it by `roll`), over `dt` seconds
    /// (`RigArmPendulum`, `RigArmDrape`, `RigArmSegment`); without her `physics`, hanging as
    /// they are carried.
    pub(crate) fn step(&mut self, shoulder: impl Fn(usize, usize, [f64; 2]) -> [f64; 2], roll: f64, dt: f64, physics: bool) {
        let joints: Vec<(usize, usize)> = self.sides.iter().map(|s| (s.layer, s.joint)).collect();
        let joint = |layer: usize| joints.iter().find(|(l, _)| *l == layer).map_or(0, |(_, j)| *j);
        self.pendulum([HANGING; 2], |layer, pivot| shoulder(layer, joint(layer), pivot), roll, dt, physics);
    }

    /// Each arm toward what it is asked to do (`intents`, left first), from its shoulder (`shoulder`, by layer and drawn
    /// shoulder); a side with no sleeve from none.
    fn pendulum(&mut self, intents: [Intent; 2], shoulder: impl Fn(usize, [f64; 2]) -> [f64; 2], roll: f64, dt: f64, physics: bool) {
        let intent = |motion: &Motion| intents[usize::from(motion.outward < 0.0)];
        for Side { layer, arm, motion, .. } in &mut self.sides {
            motion.step(intent(motion), Some((shoulder(*layer, arm.pivot), arm.reach)), self.swing, roll, dt, physics);
        }
        for motion in &mut self.bare {
            motion.step(intent(motion), None, self.swing, roll, dt, physics);
        }
    }

    /// Swings the sleeve of `layer`'s points `out`, drawn at `rest` (`swingArm`), before her bones
    /// carry it.
    pub(crate) fn swing(&self, layer: usize, v: usize, p: [f64; 2], rest: [f64; 2]) -> [f64; 2] {
        let Some(side) = self.sides.iter().find(|s| s.layer == layer) else { return p };
        let arm = &side.arm;
        let [angle, drape, forearm, hand] = side.motion.angles;
        let swing = angle * arm.scale;
        let drape = if arm.drape { drape * arm.scale } else { swing };
        let turn = swing * side.weights.get(v).copied().unwrap_or(1.0) as f64 + (drape - swing) * arm.drape_weight(rest[1]);
        let forearm = if arm.elbow.is_some() { forearm * arm.scale } else { 0.0 };
        let hand = if arm.wrist.is_some() { hand * arm.scale } else { 0.0 };
        let reach = if arm.wrist.is_some() { side.motion.reached * arm.scale } else { 0.0 };
        let point = arm.segment_point(rest, forearm, hand, reach, side.shares.get(v).copied().unwrap_or((0.0, 0.0)));
        let mut out = [p[0] + point[0] - rest[0], p[1] + point[1] - rest[1]];
        if turn != 0.0 {
            let (s, c) = turn.sin_cos();
            let (dx, dy) = (point[0] - arm.pivot[0], point[1] - arm.pivot[1]);
            out[0] += dx * c - dy * s - dx;
            out[1] += dx * s + dy * c - dy;
        }
        if let Some(cut) = arm.cut_y {
            // A sleeve cut off by the canvas' bottom holds its cut edge where it was.
            let band = (cut - arm.pivot[1]) * CUT_BAND;
            let blend = smooth((rest[1] - cut + band) / band);
            if blend > 0.0 {
                let dy = cut - arm.pivot[1];
                let angle = swing + (drape - swing) * arm.drape_weight(cut);
                out[1] += (dy - ((rest[0] - arm.pivot[0]) * angle.sin() + dy * angle.cos()) + self.shrug) * blend;
            }
        }
        out
    }

    /// The drawn arm of `layer` as a modelled one stands for it (`ArmRig` and this frame's turns):
    /// its scale, whether it bends at the elbow and wrist and drapes, its turns `[arm, drape,
    /// forearm, hand]`, and the arm itself (its drape's weight down it).
    #[allow(clippy::type_complexity)]
    pub(crate) fn sway(&self, layer: usize) -> Option<(f64, bool, bool, bool, [f64; 4], &Arm)> {
        let side = self.sides.iter().find(|s| s.layer == layer)?;
        let arm = &side.arm;
        Some((arm.scale, arm.elbow.is_some(), arm.wrist.is_some(), arm.drape, side.motion.angles, arm))
    }

    /// Swings each bust sleeve's points in `out` (`swingArm`), after the rest of her deformation.
    pub(crate) fn apply(&self, ranges: &[Option<std::ops::Range<usize>>], rest: &[[f32; 2]], out: &mut [[f32; 2]]) {
        for side in &self.sides {
            let Some(range) = ranges.get(side.layer).cloned().flatten() else { continue };
            for (v, (p, r)) in out[range.clone()].iter_mut().zip(&rest[range]).enumerate() {
                let q = self.swing(side.layer, v, [p[0] as f64, p[1] as f64], [r[0] as f64, r[1] as f64]);
                *p = [q[0] as f32, q[1] as f32];
            }
        }
    }

    #[cfg(test)]
    pub(crate) fn angles(&self) -> Vec<[f64; 4]> {
        self.sides.iter().map(|s| s.motion.angles).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_following_arm_is_set_where_it_is_asked_by_her_first_frame_with_time_in_it() {
        // A first frame with no time in it does not hold the follower at that frame's lift: the
        // next, timed, one sets it at its own, as a lift too small to lead leaves both arms.
        let mut c = Choreography::new();
        c.step(0.0, 0.0, 0.0, [false; 2], 0.0, true);
        c.step(0.03, 0.0, 0.0, [false; 2], 1.0 / 60.0, true);
        assert_eq!((c.sides[0].open, c.sides[1].open), (0.03, 0.03));
        // Once set, it eases a quarter second behind.
        c.step(0.05, 0.0, 0.0, [false; 2], 1.0 / 60.0, true);
        assert!(c.sides[c.follower].open < 0.05, "{:?}", c.sides);
    }

    #[test]
    fn the_largest_patch_of_skin_is_one_that_holds_together() {
        // Corners do not join, nor a row's end the next one's start.
        let of = |rows: [&str; 4]| largest_patch(rows.concat().chars().map(|c| c == '#').collect(), 6);
        assert_eq!(of(["#.#.##", ".#.#..", "#.#.#.", "......"]), 2);
        assert_eq!(of([".....#", "#.....", ".....#", "#....."]), 1);
        assert_eq!(of(["###...", "#.#..#", "###..#", "..####"]), 14);
        assert_eq!(of(["......"; 4]), 0);
    }

    fn arm() -> Arm {
        Arm {
            outward: 1.0,
            pivot: [100.0, 100.0],
            radius: 10.0,
            reach: 200.0,
            length: 200.0,
            scale: 1.0,
            cut_y: None,
            drape: false,
            elbow: Some([100.0, 200.0]),
            wrist: Some([100.0, 280.0]),
        }
    }

    #[test]
    fn a_reached_forearm_is_drawn_shorter_with_its_hand_nearer_and_larger() {
        let arm = arm();
        // At full reach the wrist comes 35% of the forearm up toward the elbow; past it, the hand
        // comes up as much and grows 15% about it.
        let wrist = arm.segment_point([100.0, 280.0], 0.0, 0.0, 1.0, (1.0, 1.0));
        assert!((wrist[1] - 252.0).abs() < 1e-9, "{wrist:?}");
        let fingertip = arm.segment_point([110.0, 300.0], 0.0, 0.0, 1.0, (1.0, 1.0));
        assert!((fingertip[1] - (252.0 + 20.0 * 1.15)).abs() < 1e-9 && (fingertip[0] - 111.5).abs() < 1e-9, "{fingertip:?}");
        // The upper arm, with no share of the forearm, stays.
        assert_eq!(arm.segment_point([100.0, 150.0], 0.0, 0.0, 1.0, (0.0, 0.0)), [100.0, 150.0]);
        assert_eq!(arm.segment_point([110.0, 300.0], 0.0, 0.0, 0.0, (1.0, 1.0)), [110.0, 300.0]);
    }

    #[test]
    fn with_an_elbow_a_lift_bends_and_reaches_as_well_as_opening() {
        assert_eq!(lift(1.0, false), Intent { open: 1.0, ..HANGING });
        assert_eq!(lift(1.0, true), Intent { open: 0.6, bend: 0.18, reach: 0.8, sway: 0.0 });
        // Drawing the arms in does not push the forearm back.
        assert_eq!(lift(-0.5, true).reach, 0.0);
        // A half-directed raise keeps half her own lift, and adds the raise.
        let own = lift(0.5, true);
        let mixed = directed(own, 0.2, 1.0, 0.0, 0.5, 0.0, true);
        assert!((mixed.open - (0.15 + 0.6)).abs() < 1e-12 && (mixed.reach - 1.0).abs() < 1e-12 && mixed.sway == 0.2, "{mixed:?}");
    }
}
