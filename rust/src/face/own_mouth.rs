//! A mouth opened as a drawn one is (`ownMouth.ts`): one drawing (the figure's own "ah": the inside, the tongue, the
//! upper teeth, the outline), its lips run along lines between the closed mouth's own line and the lines of her "ah" and
//! her "ee". Every shape is those lines at some size, so nothing is ever changed for another drawing while she speaks.
//!
//! All of it is worked out upright, along the drawn face's own axes, and tilted with the face at the end. The two vowels
//! come from drawings that hold the mouth at some other tilt; that is taken off them first.

use crate::driver::{Driver, Key};
use crate::face::open_mix;
use crate::own_curve::{Line, STEPS, clamp, line_at, mix, slope_at};
use crate::own_face::{OwnCurve, OwnMouth, OwnMouthPart, OwnTalk, OwnVowel};
use crate::shell::smooth;

const MIDDLE: usize = STEPS / 2;

/// What a shape is (`SHAPES`): how much of the "ee" there is in it, how far it is rounded to an oval, and whether its
/// teeth show. The drawn vowels smile, their corners up at the upper lip. With a still face the corners lie `corner` of
/// the height down from the top of the upper lip instead, and the lower lip is lifted by `lift` of it at its middle.
struct Shape {
    ee: f64,
    oval: f64,
    teeth: f64,
    corner: f64,
    lift: f64,
}

/// Open, wide, round, narrow, a maniac's and a crying one, in the order they are summed in.
const SHAPES: [Shape; 6] = [
    Shape { ee: 0.0, oval: 0.0, teeth: 1.0, corner: 0.33, lift: 0.0 },
    Shape { ee: 1.0, oval: 0.0, teeth: 1.0, corner: 0.42, lift: 0.0 },
    Shape { ee: 0.0, oval: 0.85, teeth: 0.0, corner: 0.5, lift: 0.0 },
    Shape { ee: 0.7, oval: 0.2, teeth: 0.0, corner: 0.45, lift: 0.0 },
    Shape { ee: 0.45, oval: 0.0, teeth: 1.0, corner: 0.0, lift: 0.0 },
    Shape { ee: 0.35, oval: 0.0, teeth: 0.0, corner: 0.92, lift: 0.2 },
];
const WIDE: usize = 1;
const NARROW: usize = 3;
const MANIAC: usize = 4;
const CRY: usize = 5;
/// How square a still mouth is: its lips fall to the corners by this power of the way out from the middle.
const STILL_SQUARE: f64 = 2.5;
/// The corners are up as drawn from this much of a smile.
const SMILE_BY: f64 = 0.5;
/// The teeth come in while the opening grows between these many widths of the outline: in less room they are a smear.
const TEETH_FROM: f64 = 7.0;
const TEETH_BY: f64 = 14.0;
/// A still mouth's teeth: this share of a smile's, and at the corners this much less again.
const STILL_TEETH: f64 = 0.55;
const STILL_TEETH_CORNER: f64 = 0.6;
/// Open enough to show any, they show no less than this many widths of the outline.
const TEETH_LEAST: f64 = 2.6;
/// Parted this far, the lips have left the closed line's own wobbles for its plain curve.
const PLAIN_BY: f64 = 0.12;
/// The two the package gives no size for, of the wide mouth's width and the open one's height.
const MANIAC_SIZE: [f64; 2] = [1.25, 1.8];
const CRY_SIZE: [f64; 2] = [0.95, 1.05];
/// A round mouth at its largest, of the "ah" as drawn.
const ROUND_OF_DRAWN: [f64; 2] = [0.62, 0.95];
/// A plain open mouth's corners reach their width by this much of the opening, a shape's by `PLAIN_BY`; the lips go on parting.
const CORNERS_BY: f64 = 1.0 / 1.6;
/// The closed line goes and the open mouth comes, over these openings.
const CLOSED_BY: f64 = 0.35;
const OPEN_FROM: f64 = 0.02;
const SWAP: f64 = 0.16;
/// How much of their depth the teeth have with the lips just parted; the tongue has none.
const TEETH_PARTED: f64 = 0.15;
/// The outline is laid out to this many of its widths from the edge, and what is inside stretched between.
pub(crate) const RIM: f64 = 1.3;

/// The drawn face's axes, and the point they are turned about (`Tilt`).
#[derive(Debug, Clone, Copy, PartialEq)]
struct Tilt {
    cos: f64,
    sin: f64,
    at: [f64; 2],
}

impl Tilt {
    /// A point turned about the tilt's own (`turned`): down with the face (`way` 1), or back to upright (−1).
    fn turned(&self, p: [f64; 2], way: f64) -> [f64; 2] {
        if self.sin == 0.0 {
            return p;
        }
        let [dx, dy] = [p[0] - self.at[0], p[1] - self.at[1]];
        let sin = self.sin * way;
        [self.at[0] + dx * self.cos - dy * sin, self.at[1] + dx * sin + dy * self.cos]
    }
}

/// Where the drawing of the four flats lies (`Drawn`): a point of it on the canvas, the same one upright, and its slope.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Drawn {
    at: [f64; 2],
    upright: [f64; 2],
    slope: f64,
}

impl Drawn {
    /// Where a vowel's drawing stands upright, and how it slopes (`drawnAt`): the line nearest the middle between its
    /// lips.
    fn of(own: &OwnVowel, tilt: &Tilt) -> Drawn {
        let last = (own.upper.len() - 1) as f64;
        let (mut along, mut spread) = (0.0, 0.0);
        for (i, (upper, lower)) in own.upper.iter().zip(&own.lower).enumerate() {
            let u = i as f64 / last - 0.5;
            along += u * (upper + lower) / 2.0;
            spread += u * u;
        }
        let at = [(own.x0 + own.x1) / 2.0, line_at(&own.upper, 0.5)];
        Drawn { at, upright: tilt.turned(at, -1.0), slope: along / spread / (own.x1 - own.x0) }
    }
}

#[derive(Debug, Clone, PartialEq)]
struct Vowel {
    upper: Line,
    lower: Line,
    width: f64,
    height: f64,
    centre: f64,
    teeth: f64,
    tongue: f64,
}

impl Vowel {
    /// (Its slope is taken off as a slant: its own strokes stay as they are, and its columns columns.)
    fn of(own: &OwnVowel, drawn: &Drawn) -> Vowel {
        let (x0, x1) = (drawn.upright[0] + own.x0 - drawn.at[0], drawn.upright[0] + own.x1 - drawn.at[0]);
        let lip = |y: &[f64]| {
            let mut line = Line::of_samples(y, x0, x1, x0, x1);
            for (i, y) in line.y.iter_mut().enumerate() {
                *y += drawn.upright[1] - drawn.at[1] - drawn.slope * (own.x1 - own.x0) * (i as f64 / STEPS as f64 - 0.5);
            }
            line
        };
        let (upper, lower) = (lip(&own.upper), lip(&own.lower));
        let height = upper.y.iter().zip(&lower.y).fold(1.0, |most: f64, (upper, lower)| most.max(lower - upper));
        Vowel { upper, lower, width: x1 - x0, height, centre: (x0 + x1) / 2.0, teeth: own.teeth, tongue: own.tongue }
    }
}

/// Her own mouth as its package has it (`OwnMouthBinding`). The lines are upright; `tilt` and `drawn` lead from the
/// canvas and back.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Mouth {
    tilt: Tilt,
    drawn: Drawn,
    rest: Line,
    /// The same line without its wobbles: what the parted lips leave from.
    plain: Line,
    ah: Vowel,
    ee: Vowel,
    line_width: f64,
    talk: OwnTalk,
    /// How large a maniac's mouth is without a drawing of its own.
    maniac: [f64; 2],
    /// The drawing's own teeth and tongue, px at its middle.
    teeth: f64,
    tongue: f64,
}

/// The mouth this frame (`OwnMouthNow`).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct MouthNow {
    /// 0 shut … 1 the shape fully open.
    open: f64,
    /// How far the lips have left the closed line's own wobbles for its plain curve.
    parted: f64,
    upper: Line,
    lower: Line,
    teeth: f64,
    /// How much less of the teeth there is at the corners.
    teeth_taper: f64,
    tongue: f64,
    pub(crate) closed_shown: f64,
    pub(crate) open_shown: f64,
    lip_curve: f64,
    scale: f64,
    drop_y: f64,
    turn: f64,
    sob: f64,
    jaw_drop: f64,
}

/// What a frame's mouth is worked out from, beside the driver (`OwnMouthInput`).
pub(crate) struct MouthInput {
    /// How open the mouth is, and how wide, round and narrow (`MouthMorphState`).
    pub(crate) open: f64,
    pub(crate) shape: [f64; 3],
    /// How far a maniac's and a crying face have taken the mouth.
    pub(crate) maniac: f64,
    pub(crate) cry: f64,
    pub(crate) jaw_drop: f64,
    pub(crate) time: f64,
    pub(crate) face_scale: f64,
}

/// How far past speaking size the mouth opens, 0 … 1 (`ownMouthFull`): only wide open in a laugh (her eyes smile) or a
/// start (they are wide). However loud she speaks with a still face, it keeps the size a speaking mouth has.
pub(crate) fn full(d: &Driver) -> f64 {
    smooth((d[Key::mouthOpen] - 0.6) / 0.35) * smooth((d[Key::eyeSmile] - 0.55) / 0.35).max(smooth((d[Key::eyeWide] - 0.2) / 0.25))
}

impl Mouth {
    /// `axes`: the cosine and sine of the drawn face's tilt.
    pub(crate) fn bind(own: &OwnMouth, (cos, sin): (f64, f64)) -> Mouth {
        let tilt = Tilt { cos, sin, at: [(own.rest.x0 + own.rest.x1) / 2.0, line_at(&own.rest.y, 0.5)] };
        let drawn = Drawn::of(&own.ah, &tilt);
        let (ah, ee) = (Vowel::of(&own.ah, &drawn), Vowel::of(&own.ee, &Drawn::of(&own.ee, &tilt)));
        let rest = upright_line(&own.rest, &tilt);
        let talk = own.talk;
        Mouth {
            tilt,
            drawn,
            plain: plain(&rest),
            rest,
            line_width: own.line_width,
            talk,
            maniac: [(talk.wide[0] * MANIAC_SIZE[0]).min(ah.width.max(ee.width) * 1.1), (talk.open[1] * MANIAC_SIZE[1]).min(ah.height)],
            teeth: (ah.teeth * ah.height).max(1.0),
            tongue: (ah.tongue * ah.height).max(1.0),
            ah,
            ee,
        }
    }

    /// The mouth as `d` has it (`poseOwnMouth`).
    pub(crate) fn pose(&self, d: &Driver, input: &MouthInput) -> MouthNow {
        let Mouth { rest, plain, talk, ah, ee, .. } = self;
        let maniac = clamp(input.maniac, 0.0, 1.0);
        let cry = clamp(input.cry, 0.0, 1.0) * (1.0 - maniac);
        // (What a maniac's and a crying mouth leave: the shapes are places, and have to come to one whole.)
        let speaking = 1.0 - maniac - cry;
        let full = full(d);
        // How far her face smiles: how far her speaking mouth's corners are up.
        let smile = full.max(smooth(d[Key::mouthForm].max(d[Key::eyeSmile]) / SMILE_BY));
        // (`openMix` already takes a maniac's in.)
        let open = (input.open * (1.0 - cry)).max(maniac).max(cry * 0.9);
        let [wide, round, narrow] = input.shape;
        let weights = [(1.0 - wide - round - narrow).max(0.0) * speaking, wide * speaking, round * speaking, narrow * speaking, maniac, cry];
        let size = |talk: [f64; 2], width: f64, height: f64| [mix(talk[0], talk[0].max(width), full), mix(talk[1], talk[1].max(height), full)];
        let sizes = [
            size(talk.open, ah.width, ah.height),
            size(talk.wide, ee.width, ee.height),
            size(talk.round, ah.width * ROUND_OF_DRAWN[0], ah.height * ROUND_OF_DRAWN[1]),
            talk.narrow,
            self.maniac,
            [talk.wide[0] * CRY_SIZE[0], talk.open[1] * CRY_SIZE[1]],
        ];
        // The lips' lines, the shapes mixed by how much of each there is.
        let (mut x0, mut x1, mut teeth, mut toothed, mut tongue) = (0.0, 0.0, 0.0, 0.0, 0.0);
        let (mut upper, mut lower) = (Line::NONE, Line::NONE);
        let middle = rest.y[MIDDLE];
        let corners = (open / CORNERS_BY).min(1.0);
        let parted = smooth(open / PLAIN_BY);
        // (By her speech's own parting: a face coming over shut lips does not purse them.)
        let shaped = corners.max(smooth(f64::from(open_mix(d)) / PLAIN_BY));
        for (k, (shape, (&weight, &[width, height]))) in SHAPES.iter().zip(weights.iter().zip(&sizes)).enumerate() {
            if weight <= 0.0 {
                continue;
            }
            let centre = mix(ah.centre, ee.centre, shape.ee);
            let reach = if (WIDE..=NARROW).contains(&k) { shaped } else { corners };
            x0 += weight * mix(rest.x0, centre - width / 2.0, reach);
            x1 += weight * mix(rest.x1, centre + width / 2.0, reach);
            teeth += weight * mix(ah.teeth, ee.teeth, shape.ee) * height * shape.teeth;
            toothed += weight * shape.teeth;
            tongue += weight * mix(ah.tongue, ee.tongue, shape.ee) * height;
            let (by_ah, by_ee) = (height / ah.height, height / ee.height);
            let at = |ah: &Line, ee: &Line, i: usize| middle + mix((ah.y[i] - middle) * by_ah, (ee.y[i] - middle) * by_ee, shape.ee);
            let (top, bottom) = (at(&ah.upper, &ee.upper, MIDDLE), at(&ah.lower, &ee.lower, MIDDLE));
            let up = match k {
                MANIAC => 1.0,
                CRY => 0.0,
                _ => smile,
            };
            for i in 0..=STEPS {
                let u = 2.0 * i as f64 / STEPS as f64 - 1.0;
                let oval = (1.0 - u * u).max(0.0).sqrt() * (bottom - top) / 2.0;
                let out = u.abs().powf(STILL_SQUARE);
                let still_upper = top + (bottom - top) * shape.corner * out;
                let still_lower = bottom - (bottom - top) * ((1.0 - shape.corner) * out + shape.lift * (1.0 - u * u));
                upper.y[i] += weight * mix(mix(still_upper, at(&ah.upper, &ee.upper, i), up), (top + bottom) / 2.0 - oval, shape.oval);
                lower.y[i] += weight * mix(mix(still_lower, at(&ah.lower, &ee.lower, i), up), (top + bottom) / 2.0 + oval, shape.oval);
            }
        }
        (upper.x0, upper.x1) = (x0, x1);
        (lower.x0, lower.x1) = (upper.x0, upper.x1);
        let mut room: f64 = 0.0;
        for i in 0..=STEPS {
            let from = mix(rest.y[i], plain.y[i], parted);
            upper.y[i] = mix(from - self.line_width / 2.0, upper.y[i], open);
            lower.y[i] = mix(from + self.line_width / 2.0, lower.y[i], open);
            room = room.max(lower.y[i] - upper.y[i]);
        }
        let up = smile.max(maniac);
        let shown = (teeth * mix(STILL_TEETH, 1.0, up) * mix(TEETH_PARTED, 1.0, open)).max(toothed * TEETH_LEAST * self.line_width);
        let articulation = 1.0 - open * (0.2 + 0.4 * full + round * 0.45 + narrow * 0.1);
        let held = (1.0 - open).max(maniac).max(cry);
        MouthNow {
            open,
            parted,
            teeth: shown * smooth((room / self.line_width - TEETH_FROM) / (TEETH_BY - TEETH_FROM)),
            teeth_taper: STILL_TEETH_CORNER * (1.0 - up),
            tongue: tongue * open,
            closed_shown: smooth((CLOSED_BY - open) / SWAP),
            open_shown: smooth((open - OPEN_FROM) / SWAP),
            lip_curve: d[Key::mouthForm] * (upper.x1 - upper.x0) * 0.28 * articulation * (1.0 - cry),
            scale: d[Key::mouthScale],
            drop_y: d[Key::mouthCY] * 14.0 * input.face_scale * held,
            turn: d[Key::mouthCAng] * 0.35 * held,
            sob: cry * (input.time * 2.55 + 0.35).sin() * 0.42 * input.face_scale,
            jaw_drop: input.jaw_drop,
            upper,
            lower,
        }
    }

    /// The boxes the speaking mouths would be drawn in (`ownMouthBoxes`), open, wide, round, narrow and a maniac's, each
    /// `[x, y, w, h]`: what other drawings of the mouth are placed and sized by. Its own four layers are cut at a laugh's
    /// size, and are no measure of it.
    pub(crate) fn boxes(&self) -> [[f64; 4]; 5] {
        let Mouth { ah, ee, talk, .. } = self;
        let middle = self.rest.y[MIDDLE];
        let of = |vowel: &Vowel, [w, h]: [f64; 2]| self.upright_box(vowel.centre, middle + (vowel.upper.y[MIDDLE] - middle) * h / vowel.height + h / 2.0, w, h);
        [of(ah, talk.open), of(ee, talk.wide), of(ah, talk.round), of(ee, talk.narrow), of(ee, self.maniac)]
    }

    /// The box on the canvas of a mouth so wide and high upright, about `x`, `y` there (`boxOf`): that of an oval, as a
    /// trimmed drawing of one has.
    fn upright_box(&self, x: f64, y: f64, width: f64, height: f64) -> [f64; 4] {
        let Tilt { cos, sin, .. } = self.tilt;
        let at = self.tilt.turned([x, y], 1.0);
        let (w, h) = ((width * cos).hypot(height * sin), (width * sin).hypot(height * cos));
        [at[0] - w / 2.0, at[1] - h / 2.0, w, h]
    }

    /// The box of the lips as they are this frame, `[x, y, w, h]` (`readOwnMouth`).
    pub(crate) fn lips(&self, now: &MouthNow) -> [f64; 4] {
        let MouthNow { upper, lower, .. } = now;
        let top = upper.y.iter().copied().fold(f64::INFINITY, f64::min);
        let bottom = lower.y.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        self.upright_box((upper.x0 + upper.x1) / 2.0, (top + bottom) / 2.0, (upper.x1 - upper.x0).max(1.0), (bottom - top).max(1.0))
    }

    /// Where a point of one of the mouth's layers, at rest at `p`, is as `now` has the mouth (`deformOwnMouthPoint`),
    /// sized and turned about `mouth`.
    pub(crate) fn place(&self, now: &MouthNow, part: OwnMouthPart, p: [f64; 2], mouth: [f64; 2]) -> [f64; 2] {
        let (upper, lower) = (&now.upper, &now.lower);
        let width = upper.x1 - upper.x0;
        let (t, x, mut y);
        if part == OwnMouthPart::Closed {
            let p = self.tilt.turned(p, -1.0);
            t = (p[0] - self.rest.x0) / (self.rest.x1 - self.rest.x0);
            x = upper.x0 + width * t;
            // Its wobbles are the drawing's: it keeps them as it goes. Laid straight along the lips, what the line under it
            // has that the ink has not (a hook at its end) would be bent into the ink the other way.
            y = (line_at(&upper.y, t) + line_at(&lower.y, t)) / 2.0 + p[1] - mix(line_at(&self.rest.y, t), line_at(&self.plain.y, t), now.parted);
        } else {
            let at = &self.drawn;
            let dx = p[0] - at.at[0];
            let p = [at.upright[0] + dx, p[1] + (at.upright[1] - at.at[1] - at.slope * dx)];
            // Across, the outline keeps its width at the corners and what is between them is stretched.
            let (own_upper, own_lower) = (&self.ah.upper, &self.ah.lower);
            let span = own_upper.x1 - own_upper.x0;
            let rim = self.line_width * RIM;
            let from = (p[0] - own_upper.x0) / span;
            let end = [rim.min(span / 4.0).min(width / 4.0), rim.min(span / 4.0)];
            x = upper.x0 + stretched(p[0] - own_upper.x0, span, width, end, end);
            t = (x - upper.x0) / width;
            let (upper_rest, lower_rest) = (line_at(&own_upper.y, from), line_at(&own_lower.y, from));
            let (upper_y, lower_y) = (line_at(&upper.y, t), line_at(&lower.y, t));
            y = match part {
                OwnMouthPart::Teeth => upper_y + (p[1] - upper_rest) * now.teeth * (1.0 - now.teeth_taper * (2.0 * t - 1.0).abs().min(1.0).powf(STILL_SQUARE)) / self.teeth,
                OwnMouthPart::Tongue => lower_y + (p[1] - lower_rest) * (now.tongue / self.tongue),
                _ => {
                    let height = (lower_y - upper_y).max(0.01);
                    let drawn = (lower_rest - upper_rest).max(0.01);
                    // Down the canvas a stroke is as much taller as its lip is steep, there where it was drawn and here
                    // where it lies.
                    let (top_rest, bottom_rest) = (upright(slope_at(&own_upper.y, span, from)), upright(slope_at(&own_lower.y, span, from)));
                    let (top, bottom) = (upright(slope_at(&upper.y, width, t)), upright(slope_at(&lower.y, width, t)));
                    let down = p[1] - upper_rest;
                    if down <= 0.0 {
                        upper_y + down * top / top_rest
                    } else if down >= drawn {
                        lower_y + (down - drawn) * bottom / bottom_rest
                    } else {
                        let start = [(rim * top).min(height / 2.0), (rim * top_rest).min(drawn / 2.0)];
                        upper_y + stretched(down, drawn, height, start, [(rim * bottom).min(height / 2.0), (rim * bottom_rest).min(drawn / 2.0)])
                    }
                }
            };
        }
        let u = 2.0 * t - 1.0;
        y -= now.lip_curve * (mix(u.abs().min(1.0).powf(1.5), (u * u).min(1.0), now.open) - 0.4);
        if now.sob != 0.0 {
            y += now.sob * (0.45 + 0.55 * (1.0 - u.abs().min(1.0)));
        }
        let mut dropped = 0.0;
        if now.jaw_drop != 0.0 {
            let across = clamp(t, 0.0, 1.0);
            let top = line_at(&upper.y, across);
            let down = clamp((y - top) / (line_at(&lower.y, across) - top).max(1.0), 0.0, 1.0);
            dropped = now.jaw_drop * (0.08 + 0.72 * if part == OwnMouthPart::Closed { 0.5 } else { smooth((down - 0.18) / 0.82) });
        }
        // (The jaw goes straight down, as the face under the mouth does.)
        let [x, y] = self.tilt.turned([x, y], 1.0);
        let y = y + dropped;
        if now.scale == 1.0 && now.turn == 0.0 && now.drop_y == 0.0 {
            return [x, y];
        }
        let (dx, dy) = ((x - mouth[0]) * now.scale, (y - mouth[1]) * now.scale);
        let (sine, cosine) = now.turn.sin_cos();
        [mouth[0] + dx * cosine - dy * sine, mouth[1] + dx * sine + dy * cosine + now.drop_y]
    }
}

/// The parabola nearest a line (`plainOf`).
fn plain(line: &Line) -> Line {
    let across = |i: usize| 2.0 * i as f64 / STEPS as f64 - 1.0;
    let (mut uu, mut uuuu, mut y, mut uy, mut uuy) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for (i, at) in line.y.iter().enumerate() {
        let u = across(i);
        uu += u * u;
        uuuu += u.powi(4);
        y += at;
        uy += u * at;
        uuy += u * u * at;
    }
    let n = line.y.len() as f64;
    let bend = (n * uuy - uu * y) / (n * uuuu - uu * uu);
    Line {
        x0: line.x0,
        x1: line.x1,
        y: std::array::from_fn(|i| {
            let u = across(i);
            (y - bend * uu) / n + uy / uu * u + bend * u * u
        }),
    }
}

/// A line stood upright, read again at even steps (`uprightLine`).
fn upright_line(own: &OwnCurve, tilt: &Tilt) -> Line {
    let mut line = Line::of(own);
    if tilt.sin == 0.0 {
        return line;
    }
    let across = |line: &Line, i: usize| line.x0 + (line.x1 - line.x0) * i as f64 / STEPS as f64;
    let at: [[f64; 2]; STEPS + 1] = std::array::from_fn(|i| tilt.turned([across(&line, i), line.y[i]], -1.0));
    line.x0 = at[0][0];
    line.x1 = at[STEPS][0].max(line.x0 + 1.0);
    let mut from = 0;
    for i in 0..=STEPS {
        let x = across(&line, i);
        while from < STEPS - 1 && at[from + 1][0] < x {
            from += 1;
        }
        let (a, b) = (at[from], at[from + 1]);
        line.y[i] = a[1] + (b[1] - a[1]) * clamp((x - a[0]) / (b[0] - a[0]).max(1e-6), 0.0, 1.0);
    }
    line
}

/// How much taller than thick a stroke along `slope` is, down the canvas.
pub(crate) fn upright(slope: f64) -> f64 {
    (1.0 + slope * slope).sqrt().min(6.0)
}

/// A place `at` along a length `from` laid on a length `to` (`stretched`): at the start what lies within `start[1]` is
/// laid out over `start[0]`, at the end within `end[1]` over `end[0]`, and between them evenly. Past the ends it goes on
/// unstretched.
fn stretched(at: f64, from: f64, to: f64, start: [f64; 2], end: [f64; 2]) -> f64 {
    let ([kept, edge], [end_kept, end_edge]) = (start, end);
    if at <= 0.0 {
        at
    } else if at >= from {
        to + at - from
    } else if at < edge {
        at * kept / edge
    } else if at > from - end_edge {
        to - (from - at) * end_kept / end_edge
    } else {
        kept + (at - edge) * (to - kept - end_kept) / (from - edge - end_edge).max(0.01)
    }
}
