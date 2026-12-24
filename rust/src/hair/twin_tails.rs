//! Long twin tails trailing a turning head (upstream `twinTails.ts`). Their strands swing with where her head is carried,
//! and a turn hardly carries their ties: the tails stayed all but still in a quick turn. So a turn also bends them, the
//! further down the more, away from the way her head turns, and spreads their ends a little. Nothing is kept of it once
//! she is still.

use std::f64::consts::PI;

use crate::hair::rear_strand_characters;
use crate::package::{Span, Strand};
use crate::shell::{clamp, smooth};

#[derive(Debug, Clone)]
pub(crate) struct TwinTails {
    tails: [Tail; 2],
    /// Where the swing has followed her head's turn to: how far it is behind it, and how fast it goes (turn per second).
    turn: f64,
    lag: f64,
    speed: f64,
    placed: bool,
}

#[derive(Debug, Clone)]
struct Tail {
    /// −1: on the picture's left. 1: on its right.
    side: f64,
    tie: [f64; 2],
    hair: Vec<Hair>,
    /// The vertices about its tie, by which its turn with her head is read, and their mean at rest.
    about: Vec<usize>,
    middle: [f64; 2],
}

/// A vertex of a tail (of its layer's), how much of the bend it takes, how far down the tail it lies (0 at the tie, 1 at
/// the end) and how far across.
#[derive(Debug, Clone)]
struct Hair {
    at: usize,
    share: f64,
    down: f64,
    across: f64,
}

/// Shorter than this share of the face's height, a pair is the ends of short hair beside the face, not tails.
const MIN_LENGTH: f64 = 0.45;
/// The tie: beyond the face's edge by this share of its width, and below the strand's root by this share of its height.
const TIE_OUT: f64 = 0.17;
const TIE_DROP: f64 = 0.03;
/// A tail spreads outward as it hangs: its hair reaches this much further from the tie than its strand is long.
const REACH: f64 = 1.25;
/// How far about the tie its turn with her head is read, in face heights.
const ABOUT: f64 = 0.44;
/// The swing follows the turn as a spring of this frequency (rad/s) and damping ratio: past its rest once, slightly.
const FOLLOW: f64 = 14.0;
const FOLLOW_DAMPING: f64 = 0.75;
/// The turn's speed at which the swing nears its most, and how much further than asked it goes before it is held there.
const FULL_SPEED: f64 = 4.0;
const DRIVE: f64 = 1.5;
/// The most a tail's end bends, and the most the hair at its edge spreads from its middle, radians.
const BEND: f64 = 0.44;
const SPREAD: f64 = 0.11;
/// The tail's middle and half its width, as seen from its tie, degrees outward from straight down.
const MIDDLE: f64 = 28.0;
const HALF_WIDTH: f64 = 48.0;
/// Pieces the bend down a tail is summed in.
const PIECES: usize = 32;
const STILL: f64 = 1e-5;

impl TwinTails {
    /// The tails among `strands` of rear hair, none without one a side. `between` marks what lies between the cells the
    /// hair swings by, which is carried with them (`Between`).
    pub(crate) fn bind(rest: &[[f32; 2]], strands: &[Strand], face: &Span, between: Option<&[bool]>) -> Option<TwinTails> {
        let height = face.y1 as f64 - face.y0 as f64;
        let long: Vec<Strand> = strands.iter().filter(|s| s.tip_y - s.root_y >= height * MIN_LENGTH).cloned().collect();
        let paired = rear_strand_characters(&long, face);
        let tail = |side: f64| {
            // One tail a side, whatever strands it was given: its longest.
            let mut strand: Option<&Strand> = None;
            for (s, _) in long.iter().zip(&paired).filter(|(s, tied)| tied.is_some() && (if s.x < face.x0 as f64 { -1.0 } else { 1.0 }) == side) {
                if strand.is_none_or(|longest| s.tip_y - s.root_y > longest.tip_y - longest.root_y) {
                    strand = Some(s);
                }
            }
            Tail::bind(rest, side, strand?, face, between)
        };
        Some(TwinTails { tails: [tail(-1.0)?, tail(1.0)?], turn: 0.0, lag: 0.0, speed: 0.0, placed: false })
    }

    /// Follows her head's turn over `elapsed` seconds. What is followed is where her head is, not how fast it went since
    /// the last frame, and each step is exact: the same turn swings them alike at any frame rate, and over a dropped one.
    pub(crate) fn step(&mut self, turn: f64, elapsed: f64, swinging: bool) {
        if !turn.is_finite() || !(elapsed.is_finite() && elapsed > 0.0) {
            return;
        }
        if !swinging || !self.placed {
            (self.turn, self.lag, self.speed, self.placed) = (turn, 0.0, 0.0, swinging);
            return;
        }
        let pace = (turn - self.turn) / elapsed;
        self.turn = turn;
        // Behind a head turning evenly by `behind`, and swinging about there.
        let behind = -2.0 * FOLLOW_DAMPING * pace / FOLLOW;
        let decay = FOLLOW_DAMPING * FOLLOW;
        let beat = FOLLOW * (1.0 - FOLLOW_DAMPING * FOLLOW_DAMPING).sqrt();
        let left = (-decay * elapsed).exp();
        let cosine = (beat * elapsed).cos();
        let sine = (beat * elapsed).sin() / beat;
        let (lag, speed) = (self.lag - behind, self.speed - pace);
        self.lag = behind + left * (lag * (cosine + decay * sine) + speed * sine);
        self.speed = pace + left * (speed * (cosine - decay * sine) - lag * FOLLOW * FOLLOW * sine);
        if pace == 0.0 && self.lag.abs() < STILL && self.speed.abs() < STILL {
            (self.lag, self.speed) = (0.0, 0.0);
        }
    }

    /// How far the tails swing now, −1 (toward the picture's left) … 1.
    pub(crate) fn swing(&self, amplitude: f64) -> f64 {
        if self.speed == 0.0 { 0.0 } else { clamp(-DRIVE * (self.speed / FULL_SPEED).tanh() * amplitude, -1.0, 1.0) }
    }

    /// Bends the tails of a rear layer's swung vertices (`candidate`), turned as her head has turned its hair (`base`).
    pub(crate) fn bend(&self, rest: &[[f32; 2]], base: &[[f32; 2]], candidate: &mut [[f32; 2]], amplitude: f64) {
        let swing = self.swing(amplitude);
        if swing == 0.0 {
            return;
        }
        for tail in &self.tails {
            tail.bend(rest, base, candidate, swing * tail.side);
        }
    }
}

impl Tail {
    fn bind(rest: &[[f32; 2]], side: f64, strand: &Strand, face: &Span, between: Option<&[bool]>) -> Option<Tail> {
        let (x0, x1, height) = (face.x0 as f64, face.x1 as f64, face.y1 as f64 - face.y0 as f64);
        let tie = [(if side < 0.0 { x0 } else { x1 }) + side * TIE_OUT * (x1 - x0), strand.root_y + TIE_DROP * height];
        let length = REACH * (strand.tip_y - strand.root_y);
        let (mut hair, mut about, mut middle) = (Vec::new(), Vec::new(), [0.0; 2]);
        for (at, p) in rest.iter().enumerate() {
            if between.is_some_and(|between| between[at]) {
                continue;
            }
            let (x, y) = ((p[0] as f64 - tie[0]) * side, p[1] as f64 - tie[1]);
            let distance = (x * x + y * y).sqrt();
            if distance < height * ABOUT {
                about.push(at);
                middle = [middle[0] + p[0] as f64, middle[1] + p[1] as f64];
            }
            let outward = x.atan2(y) * 180.0 / PI;
            // Hair by the tie, over it, and in behind her head stays as it is.
            let share = smooth((distance / length - 0.12) / 0.38) * smooth((outward + 50.0) / 54.0) * smooth((150.0 - outward) / 50.0);
            if share > 0.0 {
                let across = clamp((outward - MIDDLE) / HALF_WIDTH, -1.0, 1.0) * smooth((distance / length - 0.1) / 0.5);
                hair.push(Hair { at, share, down: distance / length, across });
            }
        }
        if hair.is_empty() || about.len() < 2 {
            return None;
        }
        let middle = middle.map(|sum| sum / about.len() as f64);
        Some(Tail { side, tie, hair, about, middle })
    }

    /// Bends it by `outward` of its most, away from her where that is above nothing.
    fn bend(&self, rest: &[[f32; 2]], base: &[[f32; 2]], candidate: &mut [[f32; 2]], outward: f64) {
        // How her head has turned the hair about the tie.
        let (mut along, mut aside) = (0.0, 0.0);
        for &v in &self.about {
            let (x, y) = (rest[v][0] as f64 - self.middle[0], rest[v][1] as f64 - self.middle[1]);
            let (to_x, to_y) = (base[v][0] as f64, base[v][1] as f64);
            along += x * to_x + y * to_y;
            aside += x * to_y - y * to_x;
        }
        let size = (along * along + aside * aside).sqrt();
        if size.is_nan() || size <= 0.0 {
            return;
        }
        let (cosine, sine) = (along / size, aside / size);
        // Where the tail's middle line, bent, comes to at each piece's end, by the way each piece points: 1 along it at the
        // tie.
        let bend = BEND * outward;
        let pieces = PIECES as f64;
        let mut line = [[0.0; 2]; PIECES + 1];
        for piece in 0..PIECES {
            let turned = bend * smooth((piece as f64 + 0.5) / pieces);
            line[piece + 1] = [line[piece][0] + turned.sin() / pieces, line[piece][1] + turned.cos() / pieces];
        }
        let end = [bend.sin(), bend.cos()];
        // It spreads whichever way it swings.
        let spread = SPREAD * outward.abs() * (3.0 * outward.abs()).tanh();
        for &Hair { at: v, share, down, across } in &self.hair {
            let (x, y) = ((rest[v][0] as f64 - self.tie[0]) * self.side, rest[v][1] as f64 - self.tie[1]);
            let piece = ((down * pieces).floor() as usize).min(PIECES - 1);
            let over = down * pieces - piece as f64;
            let [line_x, line_y]: [f64; 2] =
                std::array::from_fn(|k| if down >= 1.0 { line[PIECES][k] + (down - 1.0) * end[k] } else { line[piece][k] + (line[piece + 1][k] - line[piece][k]) * over });
            // Turned from the tie by the line, then by its own place across the tail.
            let (s, c) = (spread * across).sin_cos();
            let (turn_x, turn_y) = ((line_x * c + line_y * s) / down, (line_y * c - line_x * s) / down);
            let moved_x = (x * turn_y + y * turn_x - x) * share * self.side;
            let moved_y = (y * turn_y - x * turn_x - y) * share;
            let p = &mut candidate[v];
            *p = [(p[0] as f64 + (moved_x * cosine - moved_y * sine)) as f32, (p[1] as f64 + (moved_x * sine + moved_y * cosine)) as f32];
        }
    }
}
