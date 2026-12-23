//! An eye closed as a drawn one is (`ownEye.ts`): her own lash is carried down to her own closed line, or to her smiling
//! one, the white and the iris cut by it all the way, and only once the lash lies on the line is it changed for the
//! line's own drawing. A blink and a smile are the one motion to two lines.

use crate::driver::{Driver, Key};
use crate::face::{eye_takeover, eye_takeover_open_limit};
use crate::own_curve::{Line, STEPS, clamp, line_at, mix, slope_at, stroke_scale};
use crate::own_face::{OwnEye, OwnEyePart};
use crate::package::{EyeAnchor, Side};
use crate::shell::smooth;

/// The lids are closed to this share of the eye's height with the lid at 0, before they shut.
const SQUINT: f64 = 0.85;
/// Down to here the lids close as a squint does; below it they shut.
const SQUINT_LID: f64 = 0.35;
/// Opening under which the line comes in over the lash, and the one under which the lash then goes: each over `SWAP`.
const LINE_FROM: f64 = 0.3;
const LASH_FROM: f64 = 0.16;
const SWAP: f64 = 0.14;
/// The lash is drawn together into the line's own thickness between these openings, so nothing of it is left beside it.
const GATHER_FROM: f64 = 0.27;
const GATHER_BY: f64 = 0.14;
/// The white is closed by the lash over the last of it.
const WHITE_SHUT: f64 = 0.22;
/// Closing, the lower lid comes up to meet the upper one, by this much of what lies between it and the closed line.
const LOWER_MEETS: f64 = 0.7;
/// At a full smile the open eye's lower lid lies this far down the eye, of its height, at its middle.
const SMILE_LOWER: f64 = 0.64;
const SMILE_UPPER_DROP: f64 = 0.08;
/// Not smiling, the smile's arch waits this far under the lower lid, of the eye's height.
const SMILE_WAITS: f64 = 0.8;
/// The two lids run into each other over this much of the eye's height.
const LID_ROUNDING: f64 = 0.06;
const WIDE_UPPER_LIFT: f64 = 0.2;
const WIDE_LOWER_DROP: f64 = 0.06;
/// Where the lids are nearer than this share of the eye's height is its corner: what the lash has under it there closes
/// with them.
const CORNER_GAP: f64 = 0.5;

/// Her own eye as its package has it (`OwnEyeBinding`).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Eye {
    side: Side,
    /// The eye's middle.
    centre: [f64; 2],
    top: f64,
    height: f64,
    open: Line,
    /// The lower lid under the open lash, and the two closed lines, each between the open lash's or its own ends.
    lower: Line,
    shut: Line,
    smile: Line,
    lash_width: f64,
    line_width: f64,
    /// Whether the closed eye has a drawing for each of its lines, or the smiling one for both.
    two: bool,
}

/// The eye this frame (`OwnEyeNow`).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct EyeNow {
    /// How open it is: 1 as drawn, 0 shut.
    pub(crate) open: f64,
    /// The open eye lies as it is drawn, no lid moved.
    as_drawn: bool,
    upper: Line,
    lower: Line,
    /// How little of the lash is gathered into the line: 1 none.
    loose: f64,
    /// What the closed eye's own drivers do, by how shut it is.
    scale: f64,
    drop_y: f64,
    turn: f64,
    /// Of the lash, the white, the closed line and the smiling one.
    opacity: [f64; 4],
}

impl EyeNow {
    pub(crate) fn opacity(&self, part: OwnEyePart) -> f64 {
        self.opacity[part as usize]
    }

    /// Whether anything of a layer moves this frame (`ownFaceMoves`): a speaking face's eyes mostly lie as drawn.
    pub(crate) fn moves(&self, part: OwnEyePart) -> bool {
        !self.as_drawn || matches!(part, OwnEyePart::Shut | OwnEyePart::Smile)
    }

    /// How far the turned-away eye's lids have come to where its shut line is carried (`ownEyeShutting`): all the way
    /// once the line comes in.
    pub(crate) fn shutting(&self) -> f64 {
        1.0 - smooth((self.open - LINE_FROM) / (1.0 - LINE_FROM))
    }
}

/// How open the eye is at a lid (`ownEyeOpening`): narrowing as a squint does, then shut where the closed drawing takes
/// over.
pub(crate) fn opening(lid: f64, ease: f64) -> f64 {
    let shut_at = 0.05 + ease * 0.45;
    let squint = 1.0 - SQUINT * (1.0 - lid);
    squint * smooth((lid - shut_at) / (SQUINT_LID - shut_at).max(0.08))
}

impl Eye {
    pub(crate) fn bind(own: &OwnEye, side: Side, eye: &EyeAnchor) -> Eye {
        let [x0, x1, y0, y1] = [eye.x0, eye.x1, eye.y0, eye.y1].map(f64::from);
        Eye {
            side,
            centre: [(x0 + x1) / 2.0, (y0 + y1) / 2.0],
            top: y0,
            height: (y1 - y0).max(1.0),
            open: Line::of(&own.open),
            lower: Line::between(&own.lower, own.open.x0, own.open.x1),
            shut: Line::of(&own.shut_line),
            smile: Line::of(&own.smile_line),
            lash_width: own.lash_width,
            line_width: own.line_width,
            two: own.shut.is_some(),
        }
    }

    /// The eye as `d` has it (`poseOwnEye`).
    pub(crate) fn pose(&self, d: &Driver, face_scale: f64) -> EyeNow {
        let Eye { open, lower, shut, smile, height, .. } = self;
        let height = *height;
        let left = self.side == Side::Left;
        let lid = clamp(d[if left { Key::eyeOpenL } else { Key::eyeOpenR }].min(f64::from(eye_takeover_open_limit(eye_takeover(d)))), 0.0, 1.0);
        let g = opening(lid, d[Key::eyeEase]);
        let (s, wide) = (share(d[Key::eyeSmile]), share(d[Key::eyeWide]));
        // The corners are drawn in to the line's ends late, when there is little left between the lids for them to pull
        // along.
        let spread = 1.0 - (1.0 - g).powi(2);
        let x0 = mix(mix(shut.x0, smile.x0, s), open.x0, spread);
        let x1 = mix(mix(shut.x1, smile.x1, s), open.x1, spread);
        // The smile comes up from under the eye as an arch, her smiling line's own, and meets the lash as it comes down.
        let middle = STEPS / 2;
        let lowered = self.top + height * SMILE_LOWER - smile.y[middle];
        let waits = g * mix(height * SMILE_WAITS + lowered, lowered, s) + (1.0 - g) * (1.0 - s) * height * SMILE_WAITS;
        let rounding = height * LID_ROUNDING;
        let meets = (1.0 - g) * (1.0 - s) * LOWER_MEETS * (lower.y[middle] - shut.y[middle]).max(0.0);
        let white = smooth(g / WHITE_SHUT);
        let (mut over, mut under) = (Line { x0, x1, ..Line::NONE }, Line { x0, x1, ..Line::NONE });
        for i in 0..=STEPS {
            let across = (2.0 * i as f64 / STEPS as f64 - 1.0) / 1.25;
            let arch = 1.0 - 0.55 * across * across;
            let drop = height * arch * (s * SMILE_UPPER_DROP - wide * WIDE_UPPER_LIFT);
            let upper = mix(mix(shut.y[i], smile.y[i], s), open.y[i] + drop, g);
            let mut low = lower.y[i] + wide * height * WIDE_LOWER_DROP * arch - meets * arch;
            if s > 0.0 {
                low = higher(low, smile.y[i] + waits, rounding);
            }
            over.y[i] = upper;
            // At the corners the two lids are one line as drawn; nowhere does the lower one come over the upper.
            let drawn = lower.y[i] - open.y[i];
            under.y[i] = upper + drawn.min(0.0).max(low - upper) * if drawn > 0.0 { white } else { 1.0 };
        }
        let closed = 1.0 - g;
        let line = 1.0 - smooth((g - (LINE_FROM - SWAP)) / SWAP);
        EyeNow {
            open: g,
            as_drawn: g == 1.0 && s == 0.0 && wide == 0.0,
            upper: over,
            lower: under,
            loose: smooth((g - GATHER_BY) / (GATHER_FROM - GATHER_BY)),
            scale: mix(1.0, d[if left { Key::eyeScaleL } else { Key::eyeScaleR }], closed),
            drop_y: d[Key::eyeCY] * 14.0 * face_scale * closed,
            turn: d[Key::eyeCAng] * 0.3 * if left { 1.0 } else { -1.0 } * closed,
            // One closed drawing comes over the other while both lie on the same line, then the one under it goes.
            opacity: [
                smooth((g - (LASH_FROM - SWAP)) / SWAP),
                smooth(g / 0.06),
                if self.two { line * (1.0 - smooth((s - 0.5) / 0.15)) } else { 0.0 },
                line * if self.two { smooth((s - 0.35) / 0.15) } else { 1.0 },
            ],
        }
    }

    /// Where a point of one of the eye's layers, at rest at `p`, is as `now` has the eye (`deformOwnEyePoint`).
    pub(crate) fn place(&self, now: &EyeNow, part: OwnEyePart, p: [f64; 2]) -> [f64; 2] {
        let upper = &now.upper;
        let rest = match part {
            OwnEyePart::Shut => &self.shut,
            OwnEyePart::Smile => &self.smile,
            OwnEyePart::Lash | OwnEyePart::White => &self.open,
        };
        let width = rest.x1 - rest.x0;
        let at = (p[0] - rest.x0) / width;
        // Gathered into the line, the lash's ends come in to the line's.
        let t = if part == OwnEyePart::Lash { mix(clamp(at, 0.0, 1.0), at, now.loose) } else { at };
        let over = line_at(&rest.y, at);
        let upper_y = line_at(&upper.y, t);
        let x = upper.x0 + (upper.x1 - upper.x0) * t;
        let y = if part == OwnEyePart::White {
            self.white_y(now, at, p[1], over, upper_y)
        } else {
            let offset = p[1] - over;
            let drawn = offset * stroke_scale(slope_at(&rest.y, width, at), slope_at(&upper.y, upper.x1 - upper.x0, t));
            upper_y
                + match part {
                    OwnEyePart::Lash if offset > 0.0 => self.under_lash(now, at, t, offset),
                    OwnEyePart::Lash => mix((-self.line_width * 0.6).max(drawn), drawn, now.loose),
                    _ => drawn,
                }
        };
        if now.scale == 1.0 && now.turn == 0.0 && now.drop_y == 0.0 {
            return [x, y];
        }
        let [cx, cy] = self.centre;
        let (dx, dy) = ((x - cx) * now.scale, (y - cy) * now.scale);
        let (sine, cosine) = now.turn.sin_cos();
        [cx + dx * cosine - dy * sine, cy + dx * sine + dy * cosine + now.drop_y]
    }

    /// How far under the upper lid what the lash drawing has `offset` under it now is (`underLash`). It keeps its share
    /// of the way between the lids, as the white beside it does, so the outer corner's ink folds up as one piece; the
    /// lower lashes go with the lower lid, and keep their length but in the corners.
    fn under_lash(&self, now: &EyeNow, at: f64, t: f64, offset: f64) -> f64 {
        let gap = (line_at(&self.lower.y, at) - line_at(&self.open.y, at)).max(0.0);
        let gap_now = (line_at(&now.lower.y, t) - line_at(&now.upper.y, t)).max(0.0);
        let corner = 1.0 - smooth(gap / (self.height * CORNER_GAP));
        // (Eyes opened wider than drawn part the lids, not the corner's ink: there is no way between them to keep a share
        // of.)
        let between = if gap > 0.0 { offset.min(gap) / gap * (gap_now.min(gap) + (gap_now - gap).max(0.0) * (1.0 - corner)) } else { 0.0 };
        between * mix(1.0, now.loose, corner) + (offset - gap).max(0.0) * mix(smooth(now.open / GATHER_BY), now.open * now.loose, corner)
    }

    /// The white fills what is between the lids (`whiteY`): its upper edge goes with the lash's under edge and its lower
    /// one with the lower lid. What is drawn of it above the lash's under edge lies under the lash, and is kept there from
    /// the first of the closing: the iris is cut to the white, and would be seen through anything of it left above.
    fn white_y(&self, now: &EyeNow, at: f64, y: f64, over: f64, upper_y: f64) -> f64 {
        let lower_rest = line_at(&self.lower.y, at);
        let lower_y = line_at(&now.lower.y, at);
        let offset = y - over;
        if offset <= 0.0 {
            let kept = offset.max(-self.lash_width * 0.5);
            let thin = offset.max(-self.line_width * 0.3);
            return upper_y + mix(mix(offset, kept, smooth((1.0 - now.open) / 0.1)), thin, 1.0 - now.loose);
        }
        let gap = lower_rest - over;
        if gap < 1.0 {
            return upper_y + offset * now.loose;
        }
        if offset >= gap {
            return lower_y + (offset - gap) * now.loose;
        }
        upper_y + (lower_y - upper_y) * offset / gap
    }
}

/// The higher of two lines on the canvas (the lesser y), rounded where they meet.
fn higher(a: f64, b: f64, rounding: f64) -> f64 {
    (a + b - ((a - b).powi(2) + rounding * rounding).sqrt()) / 2.0
}

fn share(value: f64) -> f64 {
    if value.is_finite() { clamp(value, 0.0, 1.0) } else { 0.0 }
}
