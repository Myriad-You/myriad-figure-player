//! Hair tied in tails trailing a turning head, where the package says which hair is (`tails` of a layer of rear hair,
//! docs/format.md §5.3.8; upstream `hairTails.ts`). Its strands swing with where her head is carried, and a turn hardly
//! carries the ties: the tails stayed all but still in a quick turn. So a turn also bends them, the further down the
//! more, away from the way her head turns, and spreads their ends a little. Nothing is kept of it once she is still.

use crate::package::Tail as Given;
use crate::shell::{clamp, smooth};

#[derive(Debug, Clone)]
pub(crate) struct HairTails {
    tails: Vec<Tail>,
    /// Where the swing has followed her head's turn to: how far it is behind it, and how fast it goes (turn per second).
    turn: f64,
    lag: f64,
    speed: f64,
    placed: bool,
}

#[derive(Debug, Clone)]
struct Tail {
    /// Which way it hangs, a unit long, how long its bend is, and how wide it is.
    along: [f64; 2],
    length: f64,
    width: f64,
    /// The most its end bends, radians: toward the picture's right for one hanging down, back for one that stands up.
    bend: f64,
    hair: Vec<Hair>,
    /// The vertices about its tie, by which its turn with her head is read, and their mean at rest.
    about: Vec<usize>,
    middle: [f64; 2],
}

/// A vertex of a tail (of its layer's), how much of the bend it takes, how far down the tail it lies (0 at the tie, 1 at
/// the end), how far beside its middle line (canvas pixels, to the right of one hanging down), and how much it spreads.
#[derive(Debug, Clone)]
struct Hair {
    at: usize,
    share: f64,
    down: f64,
    beside: f64,
    spread: f64,
}

/// Its bend runs on past the tip it is given by this much of its length: hair spreads as it hangs, past its middle's end.
const REACH: f64 = 1.25;
/// How far about the tie its turn with her head is read, as a share of its length.
const ABOUT: f64 = 0.55;
/// The swing follows the turn as a spring of this frequency (rad/s) and damping ratio: past its rest once, slightly.
const FOLLOW: f64 = 14.0;
const FOLLOW_DAMPING: f64 = 0.75;
/// The turn's speed at which the swing nears its most, and how much further than asked it goes before it is held there.
const FULL_SPEED: f64 = 4.0;
const DRIVE: f64 = 1.5;
/// The most the end of a tail hanging straight down bends, radians, and the most its edge spreads, as a share of its
/// width or its length, the less.
const BEND: f64 = 0.46;
const SPREAD: f64 = 0.09;
/// Hair beside the tail goes with it less and less, none of it this many widths past its edge: loose hair beside it does
/// not tear off or fold.
const FADE: f64 = 1.5;
/// So that it does not, the end of a long thin tail swings no further than about this share of its width.
const ROOM: f64 = 0.5;
/// Nor does a tail wide for its length bend more than this, radians, for each time its bend is as long as it is wide: its
/// edges would cross.
const WIDE: f64 = 0.44;
/// How often what is looked at about a tie is doubled.
const DOUBLINGS: i32 = 32;
/// Pieces the bend down a tail is summed in.
const PIECES: usize = 32;
const STILL: f64 = 1e-5;

impl HairTails {
    /// The tails a layer of rear hair is `given`, as its vertices follow them; one with no hair of the layer in its reach
    /// is left out. `between` marks what lies between the cells the hair swings by, which is carried with them
    /// (`Between`).
    pub(crate) fn bind(rest: &[[f32; 2]], given: &[Given], between: Option<&[bool]>) -> Option<HairTails> {
        let mut tails: Vec<Tail> = given.iter().filter_map(|tail| Tail::bind(rest, tail, between)).collect();
        // Hair in the reach of several goes partly with each, together as far as with the one it goes with most.
        let (mut sum, mut most) = (vec![0.0; rest.len()], vec![0.0f64; rest.len()]);
        for one in tails.iter().flat_map(|tail| &tail.hair) {
            sum[one.at] += one.share;
            most[one.at] = most[one.at].max(one.share);
        }
        for one in tails.iter_mut().flat_map(|tail| &mut tail.hair) {
            one.share *= most[one.at] / sum[one.at];
        }
        (!tails.is_empty()).then_some(HairTails { tails, turn: 0.0, lag: 0.0, speed: 0.0, placed: false })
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

    /// Bends the tails of a layer of rear hair's swung vertices (`candidate`), turned as her head has turned its hair
    /// (`base`).
    pub(crate) fn bend(&self, rest: &[[f32; 2]], base: &[[f32; 2]], candidate: &mut [[f32; 2]], amplitude: f64) {
        let swing = self.swing(amplitude);
        if swing == 0.0 {
            return;
        }
        for tail in &self.tails {
            tail.bend(rest, base, candidate, swing);
        }
    }
}

impl Tail {
    fn bind(rest: &[[f32; 2]], given: &Given, between: Option<&[bool]>) -> Option<Tail> {
        let Given { tie, tip, width } = *given;
        if !given.has_size() {
            return None;
        }
        let long = given.long();
        let along = [(tip[0] - tie[0]) / long, (tip[1] - tie[1]) / long];
        let length = REACH * long;
        let (mut hair, mut swung) = (Vec::new(), Vec::new());
        for (at, p) in rest.iter().enumerate() {
            if between.is_some_and(|between| between[at]) {
                continue;
            }
            let (x, y) = (p[0] as f64 - tie[0], p[1] as f64 - tie[1]);
            swung.push((at, (x * x + y * y).sqrt()));
            let far = (x * along[0] + y * along[1]) / length;
            let beside = x * along[1] - y * along[0];
            // Hair by the tie, over it, and well beside the tail or below its end stays as it is.
            let share = smooth((far - 0.12) / 0.38)
                * ramp((width * (0.5 + FADE) - beside.abs()) / (width * FADE))
                * ramp(1.0 - (far - 1.0) * length / (width * FADE));
            if share > 0.0 {
                let down = far.min(1.0);
                // (Past its edge, hair goes the way the edge goes.)
                let across = clamp(beside / (width / 2.0), -1.0, 1.0);
                hair.push(Hair { at, share, down, beside: across * width / 2.0, spread: across * smooth((far - 0.1) / 0.5) * down });
            }
        }
        if hair.is_empty() || swung.len() < 2 {
            return None;
        }
        // As far about the tie as takes in four vertices, however coarse the mesh.
        let within = |reach: f64| swung.iter().filter(|(_, distance)| *distance < reach).map(|(at, _)| *at).collect::<Vec<_>>();
        let about = (0..DOUBLINGS).map(|n| within(ABOUT * long * 2f64.powi(n))).find(|about| about.len() >= swung.len().min(4))?;
        let middle = std::array::from_fn(|k| about.iter().fold(0.0, |sum, &v| sum + rest[v][k] as f64) / about.len() as f64);
        let bend = BEND.min(ROOM * width / (length / 2.0)).min(WIDE * length / width) * along[1];
        Some(Tail { along, length, width, bend, hair, about, middle })
    }

    /// Bends it by `swing` of its most.
    fn bend(&self, rest: &[[f32; 2]], base: &[[f32; 2]], candidate: &mut [[f32; 2]], swing: f64) {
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
        let bend = self.bend * swing;
        let pieces = PIECES as f64;
        let mut line = [[0.0; 2]; PIECES + 1];
        for piece in 0..PIECES {
            let turned = bend * smooth((piece as f64 + 0.5) / pieces);
            line[piece + 1] = [line[piece][0] + turned.sin() / pieces, line[piece][1] + turned.cos() / pieces];
        }
        // It spreads whichever way it swings.
        let spreads = SPREAD * self.width.min(self.length) * swing.abs() * (3.0 * swing.abs()).tanh();
        for &Hair { at: v, share, down, beside, spread } in &self.hair {
            let piece = ((down * pieces).floor() as usize).min(PIECES - 1);
            let over = down * pieces - piece as f64;
            let [line_x, line_y]: [f64; 2] = std::array::from_fn(|k| line[piece][k] + (line[piece + 1][k] - line[piece][k]) * over);
            // Carried with the line, and turned as it is there, as far beside it as the spread has it.
            let angle = bend * smooth(down);
            let out = beside + spreads * spread;
            let across = (line_x * self.length + out * angle.cos() - beside) * share;
            let onward = ((line_y - down) * self.length - out * angle.sin()) * share;
            let moved_x = across * self.along[1] + onward * self.along[0];
            let moved_y = onward * self.along[1] - across * self.along[0];
            let p = &mut candidate[v];
            *p = [(p[0] as f64 + (moved_x * cosine - moved_y * sine)) as f32, (p[1] as f64 + (moved_x * sine + moved_y * cosine)) as f32];
        }
    }
}

/// From 0 to 1 as evenly as it goes with soft ends: no steeper than 4/3, where `smooth` is 3/2.
fn ramp(value: f64) -> f64 {
    let t = clamp(value, 0.0, 1.0);
    if t < 0.25 {
        t * t * 8.0 / 3.0
    } else if t < 0.75 {
        (t - 0.125) * 4.0 / 3.0
    } else {
        1.0 - (1.0 - t) * (1.0 - t) * 8.0 / 3.0
    }
}
