//! A drawn arm as its part of a pose, and back (`captureArms`, `drawnFits`, `drawnArm`, poseFrame.ts).

use std::sync::Arc;

use super::super::arms::Draw;
use super::super::cloth_layer::ClothDraw;
use super::super::motion::Pose;
use super::{Bound, Frame, Held, Side, V3};
use crate::pose::{Data, floats, number, numbers};

/// What a pose says of one side's arm, as it is drawn (`DrawnArms`).
pub(crate) struct Drawn {
    pub(crate) leaving: Option<(Arc<Bound>, Frame, Option<f64>)>,
    pub(crate) now: Option<(Arc<Bound>, Frame, Option<f64>)>,
    /// The cloths off their layers: which, and how each lies.
    pub(crate) cloths: Vec<(usize, ClothDraw)>,
}

impl Side {
    /// `captureArms`: the side `code` as its `draws` have it this frame.
    pub(crate) fn taken(&self, code: &str, draws: &[&Draw]) -> Data {
        let arm = |leaving: bool| Data::or_null(draws.iter().find(|d| d.leaving == leaving).map(|d| taken(d)));
        let cloths: &[ClothDraw] = draws.iter().find(|d| !d.leaving).map_or(&[], |d| &d.cloths);
        Data::record([
            ("side", Data::Text(code.into())),
            ("now", arm(false)),
            ("leaving", arm(true)),
            (
                "cloths",
                Data::List(
                    self.cloths
                        .iter()
                        .map(|cloth| {
                            Data::or_null(cloths.iter().find(|c| c.piece.id == cloth.piece.id).map(|c| {
                                let corners = |of: &[u32]| Data::U16(of.iter().map(|i| *i as u16).collect());
                                Data::record([("nodes", Data::F32(c.xy.iter().flatten().copied().collect())), ("under", corners(&c.under)), ("front", corners(&c.front))])
                            }))
                        })
                        .collect(),
                ),
            ),
        ])
    }

    /// `armFits` and `poseFrame`'s arms: the side `code` as a pose says (`own`), its gestures' layers at rest in `rest`
    /// and their triangles in `indices`; none if it is not of this arm.
    pub(crate) fn drawn_pose(&self, code: &str, own: &Data, rest: &[Vec<[f32; 2]>], indices: &[Vec<u32>]) -> Option<Drawn> {
        if own.get("side")?.text()? != code {
            return None;
        }
        let arm = |key: &str| match own.get(key)? {
            Data::Null => Some(None),
            it => self.drawn_arm(it, rest, indices).map(Some),
        };
        let (leaving, now) = (arm("leaving")?, arm("now")?);
        let folds = own.get("cloths")?.list().filter(|c| c.len() == self.cloths.len())?;
        let mut cloths = Vec::new();
        for (i, (cloth, fold)) in self.cloths.iter().zip(folds).enumerate() {
            if *fold != Data::Null {
                let nodes = floats(fold.get("nodes")?, cloth.count * 2)?;
                let corners = |key: &str| match fold.get(key)? {
                    Data::U16(of) if of.len() % 3 == 0 && of.len() <= cloth.idx.len() && of.iter().all(|&at| usize::from(at) < cloth.count) => Some(of.iter().map(|&at| u32::from(at)).collect()),
                    _ => None,
                };
                cloths.push((i, cloth.folded(nodes.as_chunks::<2>().0.to_vec(), corners("under")?, corners("front")?)));
            }
        }
        Some(Drawn { leaving, now, cloths })
    }

    /// `drawnFits` and `drawnArm`: the arm as its gesture binds it, with the sleeve and elbow the pose wears.
    fn drawn_arm(&self, it: &Data, rest: &[Vec<[f32; 2]>], indices: &[Vec<u32>]) -> Option<(Arc<Bound>, Frame, Option<f64>)> {
        let of = |name: Option<&Data>| {
            let name = name?.text()?;
            self.gestures.iter().find(|g| g.gesture == name)
        };
        let (n, list) = (|key: &str| number(it.get(key)), |key: &str, length: usize| numbers(it.get(key)?, length));
        let or_null = |key: &str| match it.get(key)? {
            Data::Null => Some(None),
            v => number(Some(v)).map(Some),
        };
        let g = of(it.get("gesture"))?;
        let (twist, ink) = (or_null("twist")?, or_null("ink")?);
        // (A bust's arm between gestures wears the sleeve of another of them.)
        let radius = self.gestures.iter().find_map(|g| list("radius", g.own.radius.len()))?;
        let fore_shift = match it.get("foreShift") {
            None => None,
            Some(off) => Some(numbers(off, radius.len() / 2)?),
        };
        let mut bound = (*g.bound).clone();
        (bound.shape.cuff, bound.shape.radius, bound.shape.rest_end, bound.ink) = (n("cuff")?, radius, n("restEnd")?, ink);
        bound.shape.fore_shift = fore_shift;
        // (Its elbow's turn of its own: drawing the pose leaves hers where it was.)
        bound.elbow_twist = Arc::default();
        let point = |at: &Data| -> Option<V3> { numbers(at, 3)?.try_into().ok() };
        let joints = it.get("joints")?;
        let hand = joints.get("hand")?.list().filter(|h| h.len() == g.bound.shape.hand.len())?;
        let pose = Pose { s: point(joints.get("s")?)?, e: point(joints.get("e")?)?, w: point(joints.get("w")?)?, hand: hand.iter().map(point).collect::<Option<_>>()? };
        let foot = it.get("foot")?.list().filter(|f| f.len() <= 16)?.iter().map(|at| numbers(at, 2)?.try_into().ok()).collect::<Option<Vec<[f64; 2]>>>()?;
        // (No side of the picture cuts her there: infinitely far.)
        let sides = match it.get("sides")?.list()? {
            [Data::Number(l), Data::Number(r)] if !l.is_nan() && !r.is_nan() => [*l, *r],
            _ => return None,
        };
        let held = match it.get("held")? {
            Data::Null => None,
            held => {
                let rest = &rest[g.layer];
                Some(Held {
                    pos: floats(held.get("pos")?, rest.len() * 2)?.to_vec(),
                    uv: held_uv(rest, g.src),
                    idx: indices[g.layer].clone(),
                    near: number(held.get("near"))?,
                    exact: number(held.get("exact"))?,
                    to_drawn: match held.get("toDrawn")? {
                        Data::Null => None,
                        to => Some(numbers(to, 6)?.try_into().ok()?),
                    },
                })
            }
        };
        let laid = match it.get("rest")? {
            Data::Null => None,
            rest => Some((numbers(rest.get("corners")?, 8)?, number(rest.get("alpha"))?)),
        };
        let also = match it.get("also")? {
            Data::Null => None,
            also => {
                let others = also.list()?.iter().map(|other| Some((of(other.get("gesture"))?.bound.clone(), number(other.get("weight"))?))).collect::<Option<Vec<_>>>()?;
                Some(others.try_into().ok()?)
            }
        };
        let switching = match it.get("switching") {
            // (Not said in a pose written before it was: there.)
            None => 0.0,
            left => number(left)?,
        };
        let frame = Frame {
            pose,
            presence: n("presence")?,
            hand_rest: n("handRest")?,
            hanging: n("hanging")?,
            rest_near: n("restNear")?,
            unlined: n("unlined")?,
            view: self.canvas,
            foot,
            sides,
            held,
            rest: laid,
            also,
            switching,
        };
        Some((Arc::new(bound), frame, twist))
    }
}

/// `heldPicture`: the gesture layer's vertices in its picture, as they rest (`rest`) in its box (`src`).
pub(super) fn held_uv(rest: &[[f32; 2]], src: [f64; 4]) -> Vec<f32> {
    rest.iter().flat_map(|p| [((p[0] as f64 - src[0]) / src[2]) as f32, ((p[1] as f64 - src[1]) / src[3]) as f32]).collect()
}

/// `captureArm`.
fn taken(draw: &Draw) -> Data {
    let (bound, frame) = (&draw.bound, &draw.frame);
    let point = |p: &V3| Data::numbers(*p);
    let n = Data::Number;
    let mut taken = Data::record([
        ("gesture", Data::Text(bound.gesture.clone())),
        ("twist", Data::or_null(draw.twist.map(n))),
        ("cuff", n(bound.shape.cuff)),
        ("radius", Data::numbers(bound.shape.radius.iter().copied())),
        ("restEnd", n(bound.shape.rest_end)),
        ("ink", Data::or_null(bound.ink.map(n))),
        (
            "joints",
            Data::record([("s", point(&frame.pose.s)), ("e", point(&frame.pose.e)), ("w", point(&frame.pose.w)), ("hand", Data::List(frame.pose.hand.iter().map(point).collect()))]),
        ),
        ("presence", n(frame.presence)),
        ("handRest", n(frame.hand_rest)),
        ("hanging", n(frame.hanging)),
        ("restNear", n(frame.rest_near)),
        ("unlined", n(frame.unlined)),
        ("foot", Data::List(frame.foot.iter().map(|p| Data::numbers(*p)).collect())),
        ("sides", Data::numbers(frame.sides)),
        (
            "held",
            Data::or_null(frame.held.as_ref().map(|held| {
                Data::record([("pos", Data::F32(held.pos.clone())), ("near", n(held.near)), ("exact", n(held.exact)), ("toDrawn", Data::or_null(held.to_drawn.map(Data::numbers)))])
            })),
        ),
        ("rest", Data::or_null(frame.rest.as_ref().map(|(corners, alpha)| Data::record([("corners", Data::numbers(corners.iter().copied())), ("alpha", n(*alpha))])))),
        (
            "also",
            Data::or_null(frame.also.as_ref().map(|also| Data::List(also.iter().map(|(bound, weight)| Data::record([("gesture", Data::Text(bound.gesture.clone())), ("weight", n(*weight))])).collect()))),
        ),
        ("switching", n(frame.switching)),
    ]);
    // (Only of a sleeve off its bone: any other's pose reads as it did.)
    if let (Data::Record(taken), Some(shift)) = (&mut taken, &bound.shape.fore_shift) {
        taken.insert("foreShift".to_owned(), Data::numbers(shift.iter().copied()));
    }
    taken
}
