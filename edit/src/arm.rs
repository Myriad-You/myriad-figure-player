//! `arm` (docs/edit-record.md §4.15): a gesture's shoulder, elbow or wrist put where it is drawn.

use serde_json::{Map, Value};

use crate::added::number;
use crate::record::{ArmJoint, ArmPose, Hand, is_coordinate};
use crate::{Outcome, Skip, field, layers_mut};

type P2 = [f64; 2];
type P3 = [f64; 3];

/// The shortest bone left, in canvas pixels: shorter, it points nowhere.
const LEAST_BONE: f64 = 1.0;
/// The furthest along a forearm the format has a place (docs/format.md §2.4 `along`), and the least of `restCuff`.
const MOST_ALONG: f64 = 4.0;
const LEAST_CUFF: f64 = 0.1;

/// One pose's joints (docs/format.md §5.3.6).
#[derive(Clone, Copy, PartialEq)]
struct Joints {
    s: P3,
    e: P3,
    w: P3,
}

impl Joints {
    fn read(model: &Map<String, Value>, pose: &str) -> Option<Joints> {
        let at = |joint: &str| -> Option<P3> {
            let at = model.get(pose)?.get(joint)?.as_array()?;
            Some([at.first()?.as_f64()?, at.get(1)?.as_f64()?, at.get(2)?.as_f64()?])
        };
        Some(Joints { s: at("shoulder")?, e: at("elbow")?, w: at("wrist")? })
    }

    fn write(&self, was: &Joints, model: &mut Map<String, Value>, pose: &str) {
        for (joint, at, before) in [("shoulder", self.s, was.s), ("elbow", self.e, was.e), ("wrist", self.w, was.w)] {
            if at != before {
                model[pose][joint] = Value::Array(at.map(number).to_vec());
            }
        }
    }

    fn put(&mut self, joint: ArmJoint, [x, y]: P2) {
        let at = match joint {
            ArmJoint::Shoulder => &mut self.s,
            ArmJoint::Elbow => &mut self.e,
            ArmJoint::Wrist => &mut self.w,
        };
        (at[0], at[1]) = (x, y);
    }

    /// The elbow as deep as an upper arm `upper` long needs, on the side of the shoulder it was, the forearm with it.
    fn deepen(&mut self, upper: f64) {
        let seen = across(self.s, self.e);
        let deep = (upper * upper - seen * seen).max(0.0).sqrt();
        let z = self.s[2] + if self.e[2] < self.s[2] { -deep } else { deep };
        self.w[2] += z - self.e[2];
        self.e[2] = z;
    }

    /// Whether every joint is where the format has room for it.
    fn fits(&self) -> bool {
        [self.s, self.e, self.w].iter().flatten().all(|value| is_coordinate(*value))
    }
}

/// (Not `hypot`, whose last bit is each system's own: a record makes the same bytes everywhere.)
fn long(x: f64, y: f64, z: f64) -> f64 {
    (x * x + y * y + z * z).sqrt()
}

/// How long a bone is in the picture.
fn across(a: P3, b: P3) -> f64 {
    long(b[0] - a[0], b[1] - a[1], 0.0)
}

fn length(a: P3, b: P3) -> f64 {
    long(b[0] - a[0], b[1] - a[1], b[2] - a[2])
}

/// A bone as the picture has it: from where, and the way it goes.
#[derive(Clone, Copy)]
struct Seen {
    from: P2,
    along: P2,
}

impl Seen {
    /// None for a bone seen end on: nothing lies across it.
    fn of(a: P3, b: P3) -> Option<Seen> {
        (across(a, b) >= LEAST_BONE).then_some(Seen { from: [a[0], a[1]], along: [b[0] - a[0], b[1] - a[1]] })
    }

    fn at(&self, share: f64) -> P2 {
        [self.from[0] + self.along[0] * share, self.from[1] + self.along[1] * share]
    }

    /// Off it (the positive side along (−dy, dx)), and how far along (0 its start, 1 its end) `p` lies.
    fn place(&self, p: P2) -> (f64, f64) {
        let [x, y] = [p[0] - self.from[0], p[1] - self.from[1]];
        let [dx, dy] = self.along;
        let long = long(dx, dy, 0.0);
        ((y * dx - x * dy) / long, (x * dx + y * dy) / (long * long))
    }

    /// The point `off` it at `share` of the way.
    fn off(&self, share: f64, off: f64) -> P2 {
        let [dx, dy] = self.along;
        let long = long(dx, dy, 0.0);
        let [x, y] = self.at(share);
        [x - dy / long * off, y + dx / long * off]
    }
}

/// The joint `joint` of the arm `side`, as the gesture `gesture` draws it raised or as the portrait has it hanging
/// (`pose`), at (`x`, `y`) on the canvas. Hanging is the one arm all the side's gestures come from: every one's changes.
pub(crate) fn arm(playback: &mut Map<String, Value>, gesture: &str, side: Hand, pose: ArmPose, joint: ArmJoint, at: P2) -> Outcome {
    let mut skip = Skip::TargetMissing;
    let mut made = Vec::new();
    let layers = layers_mut(playback);
    for (index, layer) in layers.iter().enumerate() {
        if field(layer, "side") != Some(side.name()) {
            continue;
        }
        let Some(variant) = layer.get("armVariant") else { continue };
        let asked = field(variant, "gesture") == Some(gesture);
        if !asked && pose == ArmPose::Raised {
            continue;
        }
        let Some(model) = variant.get("model").and_then(Value::as_object).filter(|model| ["rest", "raised"].iter().all(|pose| Joints::read(model, pose).is_some())) else {
            if asked && skip == Skip::TargetMissing {
                skip = Skip::NoModel;
            }
            continue;
        };
        let corner = |key: &str| layer.get(key).and_then(Value::as_f64).unwrap_or(0.0);
        let mut model = model.clone();
        if !put(&mut model, pose, joint, [at[0] - corner("x"), at[1] - corner("y")]) {
            return Outcome::Skipped(Skip::OutOfRange);
        }
        made.push((index, asked, model));
    }
    if !made.iter().any(|(_, asked, _)| *asked) {
        return Outcome::Skipped(skip);
    }
    for (index, _, model) in made {
        layers[index]["armVariant"]["model"] = Value::Object(model);
    }
    Outcome::Done
}

/// Puts one joint of `model` at `at` (its layer's own pixels), and what goes by its bones as they are then; false where a
/// bone would have no length or a joint no place in the format.
fn put(model: &mut Map<String, Value>, pose: ArmPose, joint: ArmJoint, at: P2) -> bool {
    let bone = |model: &Map<String, Value>, key: &str| model.get(key).and_then(Value::as_f64);
    let (Some(rest), Some(raised), Some(upper)) = (Joints::read(model, "rest"), Joints::read(model, "raised"), bone(model, "upper")) else {
        return false;
    };
    let (mut hangs, mut lifts) = (rest, raised);
    match pose {
        ArmPose::Rest => hangs.put(joint, at),
        ArmPose::Raised => lifts.put(joint, at),
    }
    if joint != ArmJoint::Wrist {
        // As long as the longer of the two pictures of it: the other is turned toward the viewer or away. One known to be
        // longer than both is no shorter for it.
        let drawn = |rest: &Joints, raised: &Joints| across(rest.s, rest.e).max(across(raised.s, raised.e));
        let longest = drawn(&hangs, &lifts);
        let upper = if upper > drawn(&rest, &raised) + 0.5 { upper.max(longest) } else { longest };
        if upper < LEAST_BONE {
            return false;
        }
        hangs.deepen(upper);
        lifts.deepen(upper);
        model.insert("upper".into(), number(upper));
    }
    if joint != ArmJoint::Shoulder {
        let drawn_hanging = model.contains_key("restFore");
        if pose == ArmPose::Raised {
            let fore = length(lifts.e, lifts.w);
            if fore < LEAST_BONE {
                return false;
            }
            model.insert("fore".into(), number(fore));
        } else if drawn_hanging {
            let fore = length(hangs.e, hangs.w);
            if fore < LEAST_BONE {
                return false;
            }
            model.insert("restFore".into(), number(fore));
        }
        // A bust's forearm hangs out of the picture: the way it is put, as long as the gesture draws it.
        if !drawn_hanging {
            let (put, Some(fore)) = (length(hangs.e, hangs.w), bone(model, "fore")) else { return false };
            if put < LEAST_BONE {
                return false;
            }
            for i in 0..3 {
                hangs.w[i] = hangs.e[i] + (hangs.w[i] - hangs.e[i]) * (fore / put);
            }
        }
    }
    if !hangs.fits() || !lifts.fits() {
        return false;
    }
    measured_raised(model, &raised, &lifts);
    measured_hanging(model, &rest, &hangs);
    hangs.write(&rest, model, "rest");
    lifts.write(&raised, model, "raised");
    // (Joints that each have a place can lie further apart than a length may be.)
    ["upper", "fore", "restFore", "bareShift", "foreShift", "restReach"].iter().filter_map(|key| model.get(*key)).all(held)
}

/// Whether the format has room for every number of `value`.
fn held(value: &Value) -> bool {
    match value {
        Value::Array(list) => list.iter().all(held),
        value => value.as_f64().is_none_or(is_coordinate),
    }
}

/// What was measured off the raised forearm's bone stays where it is drawn: its sleeve's end, its bare skin, its sleeve.
fn measured_raised(model: &mut Map<String, Value>, was: &Joints, is: &Joints) {
    let (Some(from), Some(to), Some(cuff)) = (Seen::of(was.e, was.w), Seen::of(is.e, is.w), model.get("cuff").and_then(Value::as_f64)) else { return };
    if (was.e, was.w) == (is.e, is.w) {
        return;
    }
    // Off the bone its sleeve is worn less as the forearm turns toward the viewer: `flat`, how much of its length the
    // picture has.
    let flat = |arm: &Joints| across(arm.e, arm.w) / length(arm.e, arm.w);
    // Its end is the sleeve's own: beside the bone where the sleeve is.
    let aside = model.get("foreShift").and_then(Value::as_array).and_then(|shifts| shifts.last()?.as_f64()).unwrap_or(0.0);
    let ends = to.place(from.off(cuff, aside * flat(was))).1.clamp(0.0, MOST_ALONG);
    model.insert("cuff".into(), number(ends));
    if let (true, Some(shift)) = (model.contains_key("bare"), model.get("bareShift").and_then(Value::as_f64)) {
        let (off, _) = to.place(from.off((cuff + 1.0) / 2.0, shift));
        model.insert("bareShift".into(), number(off));
    }
    let Some(widths) = model.get("radius").and_then(Value::as_array).map(Vec::len) else { return };
    let Some(shifts) = model.get_mut("foreShift").and_then(Value::as_array_mut) else { return };
    // Its middle as drawn, from the elbow on: how far along the bone as it is now, and how far off it.
    let along = |i: usize| 2.0 * ((widths / 2 + i) as f64 / widths.saturating_sub(1).max(1) as f64) - 1.0;
    let drawn: Vec<(f64, f64)> = std::iter::once((0.0, 0.0))
        .chain(shifts.iter().enumerate().map(|(i, shift)| (along(i) * cuff, shift.as_f64().unwrap_or(0.0) * flat(was))))
        .map(|(share, off)| to.place(from.off(share, off)))
        .map(|(off, share)| (share, off))
        .collect();
    // (The elbow's own, the first, is none.)
    for (i, shift) in shifts.iter_mut().enumerate().skip(1) {
        *shift = number(off_at(&drawn, along(i) * ends) / flat(is));
    }
}

/// How far off `share` of the way is on the line through `points` (how far along, how far off), past its ends as at them.
fn off_at(points: &[(f64, f64)], share: f64) -> f64 {
    for pair in points.windows(2) {
        let [(a, from), (b, to)] = [pair[0], pair[1]];
        if share < b {
            return if share <= a { from } else { from + (to - from) * ((share - a) / (b - a)) };
        }
    }
    points.last().map_or(0.0, |&(_, off)| off)
}

/// The same of the hanging arm: a standing figure's cuff, and how far the drawn arm reaches either side of its bones.
fn measured_hanging(model: &mut Map<String, Value>, was: &Joints, is: &Joints) {
    if (was.s, was.e, was.w) == (is.s, is.e, is.w) {
        return;
    }
    // (As the players have the hanging sleeve end: a standing figure's at the wrist, unless it says where.)
    let ends = if model.contains_key("restFore") { "restCuff" } else { "cuff" };
    let cuff = model.get("restCuff").or(model.get(ends)).and_then(Value::as_f64).unwrap_or(1.0);
    let bones = [(Seen::of(was.s, was.e), Seen::of(is.s, is.e)), (Seen::of(was.e, was.w), Seen::of(is.e, is.w))];
    if let (Some(from), Some(to)) = bones[1] {
        for (key, least) in [("restCuff", LEAST_CUFF), ("cuffFrom", 0.0)] {
            if let Some(share) = model.get(key).and_then(Value::as_f64) {
                model.insert(key.into(), number(to.place(from.at(share)).1.clamp(least, MOST_ALONG)));
            }
        }
    }
    let Some(reach) = model.get_mut("restReach").and_then(Value::as_array_mut) else { return };
    let last = reach.len().saturating_sub(1).max(1) as f64;
    for (i, sides) in reach.iter_mut().enumerate() {
        let down = 2.0 * i as f64 / last;
        let ((Some(from), Some(to)), share) = (if down <= 1.0 { (bones[0], down) } else { (bones[1], (down - 1.0) * cuff) }) else { continue };
        let Some(sides) = sides.as_array_mut().filter(|sides| sides.len() == 2) else { continue };
        let (off, _) = to.place(from.at(share));
        for (side, by) in sides.iter_mut().zip([off, -off]) {
            if let Some(value) = side.as_f64() {
                *side = number((value + by).max(0.0));
            }
        }
    }
}
