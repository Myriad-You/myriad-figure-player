//! A garment's piece swinging on its own as what it is (`piecePhysics.ts`, docs/format.md §5.10.1): a piece split out of
//! a garment (§5.14) with a moving part drawn alone in its layer is rigged by its kind, not given one sway for
//! everything.
//!
//! - A **bow** is a knot that stays where it is tied, and loops and tails that swing from it, each its own chain.
//! - A **panel** (an open cardigan's front, a hanging sleeve, a coat's tail) hangs from its top edge and turns about it,
//!   stiff across, bending a little down its length.
//! - A **rope** (a tassel, a cord, a ribbon's end) is a soft chain that bends all along.
//! - A **pendant** (a charm, a gem on a chain) is a rigid pendulum on its anchor.
//! - A **collar** is sewn on at the neck: what lies on the shoulders and the front's points only lag a little behind.
//! - A **skirt** hangs from the waist in several chains side by side, so its hem sways across, not as one board.
//!
//! Each chain is simulated in the picture as drawn: its root rides where the garment's own deformation carries it, its
//! other joints are pulled toward where the garment would carry them and toward hanging as drawn, and held to their
//! lengths; each vertex follows its chain. What the reference player keeps in a `Float32Array` is kept here as `f32`
//! and read back as it was stored; the rest is worked out in `f64` as it does. A part's box, anchor, stiffness and weight
//! and her face's height come as singles, as every part and anchor is read here (the reference player reads doubles):
//! a part of no whole numbers swings a hundred-thousandth of a pixel or so apart. `sin`, `cos`, `tanh` and `powf` are
//! the platform's, which may differ from the reference runtime's in their last bit.

use crate::given_chains::{self, Joint, Weights};
use crate::rest_brake::RestBrake;
use crate::package::{Layer, Part, PartMotion, PartProfile, Playback};

/// What a piece is (`PieceKind`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PieceKind {
    Bow,
    Panel,
    Rope,
    Pendant,
    Collar,
    Skirt,
}

/// How a material moves (`PieceMaterial`): its spring (Hz, damping ratio), how much it hangs as drawn, how stiff it
/// bends, how far it turns (radians), how much of idle air it takes and of the body's push it feels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PieceMaterial {
    pub frequency: f64,
    pub damping: f64,
    pub gravity: f64,
    pub bend: f64,
    pub max_angle: f64,
    pub air: f64,
    pub inertia: f64,
}

const fn material(frequency: f64, damping: f64, gravity: f64, bend: f64, max_angle: f64, air: f64, inertia: f64) -> PieceMaterial {
    PieceMaterial { frequency, damping, gravity, bend, max_angle, air, inertia }
}

/// Whether `name` holds any of `words` (ASCII letters in any case, as `/…/i` reads them; other characters as they are).
fn says(name: &str, words: &[&str]) -> bool {
    let name = name.to_ascii_lowercase();
    words.iter().any(|w| name.contains(w))
}

/// `KIND_WORDS`, in order: the first kind any name tells.
fn kind_by_name(name: &str) -> Option<PieceKind> {
    let collar = says(name, &["collar", "衿", "襟"]) || name.match_indices('领').any(|(i, _)| !name[i + '领'.len_utf8()..].starts_with('结'));
    [
        (PieceKind::Rope, says(name, &["tassel", "fringe", "cord", "string", "strap", "lanyard", "chain", "流苏", "穗", "绳", "链"])),
        (PieceKind::Pendant, says(name, &["pendant", "charm", "earring", "gem", "jewel", "bead", "bell", "坠", "吊", "铃", "宝石"])),
        (PieceKind::Bow, says(name, &["bow", "ribbon", "knot", "蝴蝶", "结", "リボン"])),
        (PieceKind::Skirt, says(name, &["skirt", "hakama", "裙", "袴", "スカート"])),
        (PieceKind::Collar, collar),
        (PieceKind::Panel, says(name, &["front", "panel", "hem", "tail", "cape", "coat", "cardigan", "sleeve", "flap", "apron", "lapel", "片", "袖", "摆", "襟", "斗篷"])),
    ]
    .into_iter()
    .find_map(|(kind, told)| told.then_some(kind))
}

/// What kind of piece a part is (`pieceKindOf`): by what it is called (its piece id first), else by how it moves and
/// the shape (`w` × `h`) of what is drawn of it.
pub fn kind_of(part: &Part, names: &[&str], w: f64, h: f64) -> PieceKind {
    if let Some(kind) = names.iter().find_map(|name| kind_by_name(name)) {
        return kind;
    }
    match part.motion {
        PartMotion::Dangle if h > 2.5 * w => PieceKind::Rope,
        PartMotion::Dangle => PieceKind::Pendant,
        PartMotion::Flutter if w > 0.6 * h => PieceKind::Bow,
        PartMotion::Flutter => PieceKind::Rope,
        _ => PieceKind::Panel,
    }
}

/// `MATERIALS`: a material by the word the inventory gave it.
fn material_by_word(word: &str) -> Option<PieceMaterial> {
    [
        (says(word, &["chiffon", "lace", "tulle", "organza", "gauze", "纱", "蕾丝"]), material(0.75, 0.14, 0.3, 0.3, 0.55, 1.4, 1.0)),
        (says(word, &["satin", "silk", "ribbon", "绸", "缎"]), material(0.85, 0.14, 0.35, 0.5, 0.45, 1.0, 0.9)),
        (says(word, &["knit", "wool", "cotton", "cloth", "fabric", "linen", "针织", "毛", "棉"]), material(1.1, 0.4, 0.5, 0.85, 0.12, 0.7, 0.8)),
        (says(word, &["leather", "denim", "felt", "皮", "牛仔"]), material(1.6, 0.5, 0.55, 0.95, 0.08, 0.35, 0.6)),
        (says(word, &["chain", "bead", "链", "珠"]), material(0.0, 0.12, 1.0, 0.1, 0.6, 0.6, 1.0)),
        (says(word, &["metal", "gem", "gold", "silver", "crystal", "stone", "glass", "金", "银", "石", "玉"]), material(0.0, 0.1, 1.0, 1.0, 0.5, 0.5, 1.0)),
    ]
    .into_iter()
    .find_map(|(told, m)| told.then_some(m))
}

impl PieceKind {
    /// `KIND_MATERIAL`: a kind's material where its part's word names none.
    fn material(self) -> PieceMaterial {
        match self {
            PieceKind::Bow => material(0.85, 0.14, 0.35, 0.5, 0.45, 1.0, 0.9),
            PieceKind::Panel => material(1.1, 0.4, 0.5, 0.85, 0.12, 1.0, 0.8),
            PieceKind::Rope => material(0.0, 0.12, 0.9, 0.15, 0.6, 1.0, 1.0),
            PieceKind::Pendant => material(0.0, 0.1, 1.0, 1.0, 0.5, 1.0, 1.0),
            PieceKind::Collar => material(1.1, 0.4, 0.3, 0.9, 0.18, 1.0, 0.85),
            PieceKind::Skirt => material(0.8, 0.3, 0.5, 0.8, 0.2, 1.0, 0.9),
        }
    }

    /// `HANG`: how much of the way to hanging as drawn it goes at most.
    fn hang(self) -> f64 {
        match self {
            PieceKind::Panel | PieceKind::Collar | PieceKind::Skirt => 0.3,
            _ => 1.0,
        }
    }

    /// `MAX_TURN`: how far it turns at most.
    fn max_turn(self) -> f64 {
        match self {
            PieceKind::Panel => 0.14,
            PieceKind::Collar => 0.18,
            PieceKind::Skirt => 0.2,
            _ => 1.0,
        }
    }

    /// `DRIVE`: how many times harder than the body's own push it is swung.
    fn drive(self) -> f64 {
        match self {
            PieceKind::Bow => 3.5,
            PieceKind::Rope => 2.1,
            PieceKind::Pendant => 1.4,
            PieceKind::Collar => 3.2,
            PieceKind::Skirt => 4.9,
            PieceKind::Panel => 3.9,
        }
    }

    /// `STOP`: how far it is thrown on past the body as a hard push stops.
    fn stop(self) -> f64 {
        match self {
            PieceKind::Bow | PieceKind::Collar => 2.0,
            PieceKind::Rope => 1.8,
            PieceKind::Pendant => 1.4,
            PieceKind::Skirt => 2.2,
            PieceKind::Panel => 1.7,
        }
    }

    /// `WIND_SWAY`: how far idle air holds its tip aside, in face heights for each unit of wind.
    fn wind_sway(self) -> f64 {
        match self {
            PieceKind::Bow => 0.016,
            PieceKind::Rope => 0.012,
            PieceKind::Pendant => 0.0032,
            PieceKind::Collar => 0.002,
            PieceKind::Skirt => 0.0175,
            PieceKind::Panel => 0.0065,
        }
    }

    /// `LEVER`: how a push grows down it, as a power of how far along it is.
    fn lever(self) -> f64 {
        match self {
            PieceKind::Bow | PieceKind::Collar => 1.0,
            PieceKind::Rope => 0.5,
            PieceKind::Pendant => 0.0,
            PieceKind::Skirt => 1.7,
            PieceKind::Panel => 1.5,
        }
    }
}

/// `GENTLE`, `START`: a push of this many face heights/s² is half a sway's and half a jump's; a jump leaves cloth
/// about where it was as the body starts.
const GENTLE: f64 = 3.0;
const START: f64 = 0.85;
/// `TAPER`, `TAPER_PIVOT`: how much softer freely bending cloth is at its free end, and where along it its spring is
/// its material's.
const TAPER: f64 = 1.0;
const TAPER_PIVOT: f64 = 0.85;
/// `THROW`: how fast a body's move counts for, as the share of its limit it throws a chain's tip to.
const THROW: f64 = 1.0;
/// `FINEST`: how far round its swing (rad) a joint is stepped at once, at most. A joint is sprung to the one before it too,
/// up to 5.5 times its own spring, and a step diverges from about 0.45; none unbraked is stepped finer for it.
const FINEST: f64 = 0.2;
/// `KNEE`: where a turn starts to stiffen, as a share of its limit.
const KNEE: f64 = 0.6;

/// `Math.min`, `Math.max`: not a number if either is not.
fn js_min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() { f64::NAN } else { a.min(b) }
}
fn js_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() { f64::NAN } else { a.max(b) }
}
/// `value || 1`.
fn or_one(value: f64) -> f64 {
    if value == 0.0 || value.is_nan() { 1.0 } else { value }
}
fn hypot(a: f64, b: f64) -> f64 {
    crate::glint::js_hypot(a, b)
}
fn atan2(y: f64, x: f64) -> f64 {
    crate::garment_outline::js_atan2(y, x)
}
/// `Math.sign`.
fn sign(v: f64) -> f64 {
    if v > 0.0 {
        1.0
    } else if v < 0.0 {
        -1.0
    } else {
        v
    }
}

/// A part's material (`pieceMaterialOf`): by its word (else its kind's), tuned by its stiffness and weight. A frequency
/// of 0 is a pendulum's, set by its length.
pub fn material_of(part: &Part, kind: PieceKind) -> PieceMaterial {
    let base = material_by_word(&part.material).unwrap_or_else(|| kind.material());
    let stiffness = clamp01(part.stiffness as f64);
    let weight = clamp01(part.weight as f64);
    let stiff_across = matches!(kind, PieceKind::Panel | PieceKind::Collar | PieceKind::Skirt);
    let bend = if stiff_across { js_max(base.bend, 0.75) } else if kind == PieceKind::Pendant { 1.0 } else { base.bend };
    let hangs = matches!(kind, PieceKind::Rope | PieceKind::Pendant);
    PieceMaterial {
        frequency: if hangs { 0.0 } else { base.frequency * (0.75 + 0.5 * stiffness) },
        damping: base.damping + 0.15 * weight,
        gravity: js_min(kind.hang(), js_max(if hangs { 0.85 } else { 0.0 }, base.gravity + 0.2 * (weight - 0.5))),
        bend: if kind == PieceKind::Pendant { 1.0 } else { js_min(1.0, bend + 0.2 * (stiffness - 0.5)) },
        max_angle: (if matches!(kind, PieceKind::Collar | PieceKind::Skirt) { kind.max_turn() } else { js_min(base.max_angle, kind.max_turn()) }) * (1.2 - 0.4 * stiffness),
        air: base.air * (1.3 - 0.6 * weight),
        inertia: if hangs { js_max(base.inertia, 0.9) } else { base.inertia },
    }
}

/// A turn as far as cloth lets it go (`softLimit`): unchanged up to the knee, then easing into the limit, never past it.
pub fn soft_limit(turn: f64, limit: f64) -> f64 {
    let size = turn.abs();
    let knee = KNEE * limit;
    if size <= knee {
        return turn;
    }
    let room = limit - knee;
    sign(turn) * (knee + room * ((size - knee) / room).tanh())
}

/// The swing of a pendulum of `length` canvas px at a figure's scale, Hz (`pendulumFrequency`).
fn pendulum_frequency(length: f64, face_height: f64) -> f64 {
    let metres = js_max(0.02, (length / js_max(1.0, face_height)) * 0.22);
    (9.81 / metres).sqrt() / (2.0 * std::f64::consts::PI)
}

/// The air through a figure: the hair's wind (`windAt`).
fn wind_at(time: f64, phase: f64) -> f64 {
    1.8 * (time * 0.8 + phase).sin() + (time * 1.9 + phase * 2.3).sin()
}

/// `CHEST_DROP`, `BELOW_CHEST`: how far below the chin a bow is tied to hang on the chest, in face heights, and what a bow
/// on the hips or a limb is carried by.
const CHEST_DROP: f64 = 0.45;
const BELOW_CHEST: [&str; 13] = ["pelvis", "hip", "waist", "thigh", "knee", "leg", "shin", "ankle", "foot", "arm", "elbow", "wrist", "hand"];

/// Whether a piece is brought to rest once its body is still (`pieceSettles`, `rest_brake`): all but a bow at the throat or
/// on the waist, told by where it is tied (`y`), which rings out as its spring does. `face`: her face's top and bottom.
pub fn settles(kind: PieceKind, y: f64, bone: &str, face: [f64; 2]) -> bool {
    kind != PieceKind::Bow || (!says(bone, &BELOW_CHEST) && y - face[1] >= CHEST_DROP * (face[1] - face[0]))
}

fn clamp01(value: f64) -> f64 {
    js_max(0.0, js_min(1.0, if value.is_finite() { value } else { 0.5 }))
}

fn smoothstep(value: f64) -> f64 {
    let t = js_max(0.0, js_min(1.0, value));
    t * t * (3.0 - 2.0 * t)
}

/// `Chain`: its joints at rest (the layer's px), each joint's three nearest drawn vertices and their weights, and its
/// joints as simulated on screen.
#[derive(Debug, Clone)]
struct Chain {
    rest: Vec<f32>,
    count: usize,
    near: Vec<usize>,
    near_weight: Vec<f32>,
    at: Vec<f32>,
    offset: Vec<f32>,
    velocity: Vec<f32>,
    carried: Vec<f32>,
    last_carried: Vec<f32>,
    carried_velocity: Vec<f32>,
    carried_acceleration: Vec<f32>,
    frequency: Vec<f32>,
    /// The highest of them.
    quickest: f64,
    reach: f64,
    along: Vec<f32>,
    brake: RestBrake,
}

/// A second chain a vertex rides too, and how much (a skirt's vertex between two of its chains).
#[derive(Debug, Clone, Copy)]
struct Blend {
    chain: usize,
    segment: usize,
    t: f64,
    weight: f64,
}

/// `Skin`: the chain a vertex follows, where along it, and how much (0, held where the garment holds it).
#[derive(Debug, Clone, Copy, Default)]
struct Skin {
    chain: usize,
    segment: usize,
    t: f64,
    share: f64,
    blend: Option<Blend>,
}

/// A piece's chains and how its vertices follow them (`PiecePhysics`).
#[derive(Debug, Clone)]
pub struct PiecePhysics {
    pub kind: PieceKind,
    pub material: PieceMaterial,
    chains: Vec<Chain>,
    skins: Vec<Skin>,
    /// For chains the package gives: how each vertex follows their joints, in place of its skin.
    weights: Option<Weights>,
    /// Whether its chains are the package's, not worked out here.
    pub(crate) given: bool,
    time: f64,
    /// Frames left that hang it as it is carried (`hanging`).
    hanging: u8,
    phase: f64,
    /// The screen's linear map at rest (the first frame): which way is down as drawn.
    rest_map: Option<[f64; 4]>,
    face_height: f64,
    /// Whether it is brought to rest once its body is still (`rest_brake`), or rings out as its spring does.
    settles: bool,
}

impl PiecePhysics {
    /// A piece of `kind` and `material` whose vertices at rest are `rest` (the layer's px), `drawn` of them its own,
    /// tied at `anchor`, on a figure whose face is `face_height` px high; `settles`, brought to rest once its body is
    /// still; `given`, the chains the package gives it.
    #[allow(clippy::too_many_arguments)]
    pub fn new(kind: PieceKind, material: PieceMaterial, rest: &[[f32; 2]], drawn: &[usize], anchor: [f64; 2], face_height: f64, settles: bool, given: Option<&[Vec<Joint>]>) -> PiecePhysics {
        let phase = (anchor[0] * 0.013 + anchor[1] * 0.007) % (2.0 * std::f64::consts::PI);
        let points: Vec<Joint> = drawn.iter().map(|&v| [rest[v][0] as f64, rest[v][1] as f64]).collect();
        // (A charm on one straight link turns whole about it, as the player's own does; by any other chains it is given
        // it bends.)
        let bent = given.filter(|_| kind != PieceKind::Pendant);
        let (chains, skins, reaches) = match bent {
            Some(given) => (given.to_vec(), Vec::new(), (kind == PieceKind::Bow).then(|| given.iter().map(|joints| loop_reach(joints)).collect())),
            None => build_chains(kind, &points, rest, drawn, anchor, given.map(|given| [given[0][0], given[0][1]])),
        };
        let chains = chains
            .iter()
            .enumerate()
            .map(|(index, joints)| {
                let mut chain = make_chain(joints, rest, drawn);
                chain.reach = reaches.as_ref().map_or(1.0, |r| r[index]);
                let (first, tip) = (joints[0], joints[joints.len() - 1]);
                // (A chain given may wind: it is as long as its line is, and its joints as far along it.)
                let wound = given.map(|_| given_chains::along(joints));
                let reach = wound.as_ref().map_or_else(|| hypot(tip[0] - first[0], tip[1] - first[1]), |(_, length)| *length);
                let arm = js_min(1.2, js_max(0.75, ((0.5 * face_height) / js_max(1.0, reach)).sqrt()));
                for (i, joint) in joints.iter().enumerate().skip(1) {
                    let length = wound.as_ref().map_or_else(|| hypot(joint[0] - first[0], joint[1] - first[1]), |(along, length)| along[i] * length);
                    chain.along[i] = (match &wound {
                        Some((along, _)) => along[i],
                        None if reach > 0.0 => js_min(1.0, length / reach),
                        None => 1.0,
                    }) as f32;
                    chain.frequency[i] = (if material.frequency > 0.0 {
                        material.frequency * arm * (1.0 + TAPER * (1.0 - material.bend) * (TAPER_PIVOT - chain.along[i] as f64))
                    } else {
                        pendulum_frequency(length, face_height)
                    }) as f32;
                    chain.quickest = js_max(chain.quickest, chain.frequency[i] as f64);
                }
                chain
            })
            .collect();
        // Chains given are given as the package is drawn: down is down there, whatever pose they are first met in.
        let rest_map = given.map(|_| [1.0, 0.0, 0.0, 1.0]);
        PiecePhysics { kind, material, chains, skins, weights: bent.map(|given| given_chains::weights(given, rest)), given: given.is_some(), time: f64::NAN, hanging: 0, phase, rest_map, face_height, settles }
    }

    /// For a package taken in place of another: its next two frames hang it as it is carried (`hangStill`).
    pub(crate) fn hang_still(&mut self) {
        self.hanging = 2;
    }

    /// Moves the garment's vertices (`deformed`, the layer's px, as `transform` puts them on screen: a 3 × 3 matrix by
    /// columns) by the chains, after stepping them to `time` (s). With `physics` off it holds them where the garment
    /// carries them; with `wind`, idle air stirs them as it does the hair. Whether a vertex moved (`apply`).
    pub fn apply(&mut self, time: f64, physics: bool, wind: bool, rest: &[[f32; 2]], deformed: &mut [[f32; 2]], transform: &[f32; 9]) -> bool {
        let dt = if self.time.is_finite() { js_min(1.0 / 15.0, js_max(0.0, time - self.time)) } else { 0.0 };
        let settle = !self.time.is_finite() || !physics || self.hanging > 0;
        if dt > 0.0 || !self.time.is_finite() {
            self.hanging = self.hanging.saturating_sub(1);
        }
        self.time = time;
        let [a, b, _, c, d, _, tx, ty, _] = transform.map(f64::from);
        let [ra, rb, rc, rd] = *self.rest_map.get_or_insert([a, b, c, d]);
        for chain in &mut self.chains {
            carry(chain, rest, deformed, [a, b, c, d, tx, ty]);
        }
        if settle {
            for chain in &mut self.chains {
                chain.at.clone_from(&chain.carried);
                chain.offset.fill(0.0);
                chain.velocity.fill(0.0);
                chain.last_carried.clone_from(&chain.carried);
                chain.carried_velocity.fill(0.0);
                chain.carried_acceleration.fill(0.0);
                chain.brake.reset();
            }
            return false;
        }
        let kind = self.kind;
        if dt > 0.0 {
            // How hard the body pushes each joint: its carry's change of speed, no more than a body moves.
            let face = self.face_height * (a * d - b * c).abs().sqrt();
            let cap = 30.0 * face;
            for chain in &mut self.chains {
                let tip = chain.count * 2 - 2;
                let (carried, last) = (&chain.carried, &chain.last_carried);
                let long = if self.weights.is_some() { line_length(carried) } else { hypot(carried[tip] as f64 - carried[0] as f64, carried[tip + 1] as f64 - carried[1] as f64) };
                let swiftest = THROW * self.material.max_angle * chain.reach * long
                    * 2.0
                    * std::f64::consts::PI
                    * chain.frequency[chain.count - 1] as f64
                    / kind.stop();
                // The joint carried fastest says how its body moves: a tilt carries a front's top and leaves its hem.
                let (mut led, mut pushed) = ([0.0, 0.0], 0.0);
                for k in (0..chain.count * 2).step_by(2) {
                    let mut vx = (carried[k] as f64 - last[k] as f64) / dt;
                    let mut vy = (carried[k + 1] as f64 - last[k + 1] as f64) / dt;
                    let speed = hypot(vx, vy);
                    if speed > KNEE * swiftest {
                        let eased = soft_limit(speed, swiftest) / speed;
                        vx *= eased;
                        vy *= eased;
                    }
                    let (cvx, cvy) = (chain.carried_velocity[k] as f64, chain.carried_velocity[k + 1] as f64);
                    let mut ax = (vx - cvx) / dt;
                    let mut ay = (vy - cvy) / dt;
                    let size = hypot(ax, ay);
                    if size > cap {
                        ax *= cap / size;
                        ay *= cap / size;
                    }
                    // How many times over it is swung: as a sway while the push is gentle; a hard one by whether the
                    // body is gathering speed or losing it.
                    let (mx, my) = ((vx + cvx) / 2.0, (vy + cvy) / 2.0);
                    let hard = js_min(size, cap) / face;
                    let gentle = 1.0 / (1.0 + (hard / GENTLE).powi(2));
                    let gathering = (ax * mx + ay * my) / or_one(hypot(ax, ay) * (hypot(mx, my) + 0.05 * face));
                    let swung = gentle * kind.drive() + (1.0 - gentle) * (kind.stop() + (START - kind.stop()) * (0.5 + 0.5 * gathering));
                    chain.carried_acceleration[k] = (ax * swung) as f32;
                    chain.carried_acceleration[k + 1] = (ay * swung) as f32;
                    chain.carried_velocity[k] = vx as f32;
                    chain.carried_velocity[k + 1] = vy as f32;
                    if hypot(vx, vy) > hypot(led[0], led[1]) {
                        led = [vx, vy];
                    }
                    pushed = js_max(pushed, size);
                }
                if self.settles {
                    chain.brake.carry(dt, led[0], led[1], pushed / (2.0 * std::f64::consts::PI * chain.frequency[chain.count - 1] as f64));
                }
                chain.last_carried.clone_from(&chain.carried);
            }
            let steps = js_max(1.0, (dt / (1.0 / 120.0)).ceil()) as usize;
            for s in 0..steps {
                let at = if wind { time - dt + (s + 1) as f64 * dt / steps as f64 } else { f64::NAN };
                for c in 0..self.chains.len() {
                    // A braked spring is a quicker one: a short chain's is stepped finer, or it would run away.
                    let chain = &self.chains[c];
                    let cuts = js_max(1.0, (chain.brake.rate(2.0 * std::f64::consts::PI * chain.quickest) * (dt / steps as f64) / FINEST).ceil());
                    for _ in 0..cuts as usize {
                        self.step(c, dt / steps as f64 / cuts, at, [ra, rb, rc, rd]);
                    }
                }
            }
        }
        let limit = self.material.max_angle;
        for chain in &mut self.chains {
            pose(chain, limit);
        }
        // Skin: each vertex moves as its chain has moved at its height; a pendant turns with it.
        let det = a * d - b * c;
        if det.abs() <= 1e-9 || det.is_nan() {
            return false;
        }
        if let Some(weights) = &self.weights {
            return follow(&self.chains, weights, deformed, [a, b, c, d], det);
        }
        let mut moved = false;
        for (v, skin) in self.skins.iter().enumerate() {
            if skin.share <= 0.0 || skin.share.is_nan() {
                continue;
            }
            let (lx, ly) = (deformed[v][0] as f64, deformed[v][1] as f64);
            let wx = a * lx + c * ly + tx;
            let wy = b * lx + d * ly + ty;
            let chain = &self.chains[skin.chain];
            let [mut mx, mut my] = if kind == PieceKind::Pendant { ride(chain, skin.segment, skin.t, wx, wy) } else { shift(chain, skin.segment, skin.t) };
            if let Some(blend) = skin.blend {
                let [bx, by] = shift(&self.chains[blend.chain], blend.segment, blend.t);
                mx += blend.weight * (bx - mx);
                my += blend.weight * (by - my);
            }
            let nx = wx + skin.share * mx;
            let ny = wy + skin.share * my;
            // Back to the layer's own px.
            let (dx, dy) = (nx - tx, ny - ty);
            let x = ((d * dx - c * dy) / det) as f32;
            let y = ((-b * dx + a * dy) / det) as f32;
            if x != deformed[v][0] || y != deformed[v][1] {
                moved = true;
            }
            deformed[v] = [x, y];
        }
        moved
    }

    /// One step of a chain (`step`): a damped spring back toward hanging as drawn, pushed the other way by the body's
    /// acceleration and aside by the air (at `time`; none when it is not a number), each joint sprung again toward the
    /// line of the joint before it.
    fn step(&mut self, index: usize, h: f64, time: f64, [ra, rb, rc, rd]: [f64; 4]) {
        let (kind, m, phase, face_height, settles) = (self.kind, self.material, self.phase, self.face_height, self.settles);
        let chain = &mut self.chains[index];
        let (root_x, root_y) = (chain.carried[0] as f64, chain.carried[1] as f64);
        let face = face_height * (ra * rd - rb * rc).abs().sqrt();
        let sway = if !time.is_nan() && m.air > 0.0 { kind.wind_sway() * m.air * chain.reach * face } else { 0.0 };
        let across = phase + root_x / js_max(1.0, face);
        let drive = m.inertia;
        let straighten = 0.5 + 4.0 * m.bend;
        let damping = chain.brake.damping(m.damping);
        let lever = kind.lever();
        let (mut hung_x, mut hung_y) = (0.0, 0.0);
        for i in 1..chain.count {
            let (kx, ky) = (chain.carried[i * 2] as f64, chain.carried[i * 2 + 1] as f64);
            // Hanging as drawn: the way the joint hung at rest, from the root, at the length the garment carries it to.
            let lx = chain.rest[i * 2] as f64 - chain.rest[0] as f64;
            let ly = chain.rest[i * 2 + 1] as f64 - chain.rest[1] as f64;
            let rest_x = ra * lx + rc * ly;
            let rest_y = rb * lx + rd * ly;
            let reach = hypot(kx - root_x, ky - root_y);
            let rest_reach = or_one(hypot(rest_x, rest_y));
            let target_x = m.gravity * (root_x + (rest_x / rest_reach) * reach - kx);
            let target_y = m.gravity * (root_y + (rest_y / rest_reach) * reach - ky);
            let omega = chain.brake.rate(2.0 * std::f64::consts::PI * chain.frequency[i] as f64);
            let s = chain.along[i] as f64;
            let pushed = s.powf(lever);
            let blown = if sway != 0.0 && !sway.is_nan() { sway * s * wind_at(time, across - 0.9 * s) * omega * omega } else { 0.0 };
            let (ux, uy) = (chain.offset[i * 2] as f64, chain.offset[i * 2 + 1] as f64);
            let (vx, vy) = (chain.velocity[i * 2] as f64, chain.velocity[i * 2 + 1] as f64);
            let mut ax = omega * omega * (target_x - ux) - 2.0 * damping * omega * vx - drive * pushed * chain.carried_acceleration[i * 2] as f64 + blown;
            let mut ay = omega * omega * (target_y - uy) - 2.0 * damping * omega * vy - drive * pushed * chain.carried_acceleration[i * 2 + 1] as f64;
            if i > 1 {
                let out = (s / js_max(1e-6, chain.along[i - 1] as f64)).powf(lever);
                let pull = straighten * omega * omega;
                let drag = 2.0 * 0.35 * straighten.sqrt() * omega;
                ax += pull * (out * (chain.offset[i * 2 - 2] as f64 - hung_x) - (ux - target_x)) + drag * (out * chain.velocity[i * 2 - 2] as f64 - vx);
                ay += pull * (out * (chain.offset[i * 2 - 1] as f64 - hung_y) - (uy - target_y)) + drag * (out * chain.velocity[i * 2 - 1] as f64 - vy);
            }
            hung_x = target_x;
            hung_y = target_y;
            chain.velocity[i * 2] = (vx + ax * h) as f32;
            chain.velocity[i * 2 + 1] = (vy + ay * h) as f32;
            chain.offset[i * 2] = (ux + chain.velocity[i * 2] as f64 * h) as f32;
            chain.offset[i * 2 + 1] = (uy + chain.velocity[i * 2 + 1] as f64 * h) as f32;
        }
        if settles {
            let tip = chain.count * 2 - 2;
            let off = [chain.offset[tip] as f64 - hung_x, chain.offset[tip + 1] as f64 - hung_y];
            chain.brake.step(h, off, [chain.velocity[tip] as f64, chain.velocity[tip + 1] as f64]);
        }
    }
}

/// Where a chain's joints are drawn (`pose`): held to their lengths from the root down, each segment turned no further
/// than the cloth goes, softly.
fn pose(chain: &mut Chain, max_angle: f64) {
    chain.at[0] = chain.carried[0];
    chain.at[1] = chain.carried[1];
    let limit = max_angle * chain.reach;
    for i in 1..chain.count {
        let (px, py) = (chain.at[i * 2 - 2] as f64, chain.at[i * 2 - 1] as f64);
        let kx = chain.carried[i * 2] as f64 - chain.carried[i * 2 - 2] as f64;
        let ky = chain.carried[i * 2 + 1] as f64 - chain.carried[i * 2 - 1] as f64;
        let length = hypot(kx, ky);
        let carried_angle = atan2(ky, kx);
        let want_x = chain.carried[i * 2] as f64 + chain.offset[i * 2] as f64 - px;
        let want_y = chain.carried[i * 2 + 1] as f64 + chain.offset[i * 2 + 1] as f64 - py;
        let turn = soft_limit(wrap(atan2(want_y, want_x) - carried_angle), limit);
        chain.at[i * 2] = (px + (carried_angle + turn).cos() * length) as f32;
        chain.at[i * 2 + 1] = (py + (carried_angle + turn).sin() * length) as f32;
    }
}

/// How far a point on screen moves riding a chain's segment rigidly: along with it, turned as it turns (`ride`).
fn ride(chain: &Chain, j: usize, t: f64, wx: f64, wy: f64) -> [f64; 2] {
    let g = |v: &[f32], i: usize| v[i] as f64;
    let (k0x, k0y, k1x, k1y) = (g(&chain.carried, j * 2), g(&chain.carried, j * 2 + 1), g(&chain.carried, j * 2 + 2), g(&chain.carried, j * 2 + 3));
    let (p0x, p0y, p1x, p1y) = (g(&chain.at, j * 2), g(&chain.at, j * 2 + 1), g(&chain.at, j * 2 + 2), g(&chain.at, j * 2 + 3));
    let angle = atan2(p1y - p0y, p1x - p0x) - atan2(k1y - k0y, k1x - k0x);
    let (cos, sin) = (angle.cos(), angle.sin());
    let (bx, by) = (k0x + t * (k1x - k0x), k0y + t * (k1y - k0y));
    let (qx, qy) = (p0x + t * (p1x - p0x), p0y + t * (p1y - p0y));
    let (ox, oy) = (wx - bx, wy - by);
    [qx + cos * ox - sin * oy - wx, qy + sin * ox + cos * oy - wy]
}

/// How far a chain has moved off where the garment carries it at segment `j`, `t` of the way along, clamped (`shift`).
fn shift(chain: &Chain, j: usize, t: f64) -> [f64; 2] {
    let u = js_max(0.0, js_min(1.0, t));
    let k = j * 2;
    let off = |i: usize| chain.at[i] as f64 - chain.carried[i] as f64;
    let (x0, y0, x1, y1) = (off(k), off(k + 1), off(k + 2), off(k + 3));
    [x0 + u * (x1 - x0), y0 + u * (y1 - y0)]
}

/// Moves each vertex as the joints it follows have moved off where the garment carries them (`follow`).
fn follow(chains: &[Chain], weights: &Weights, deformed: &mut [[f32; 2]], [a, b, c, d]: [f64; 4], det: f64) -> bool {
    let off: Vec<[f64; 2]> = chains
        .iter()
        .flat_map(|chain| (0..chain.count).map(|i| [chain.at[i * 2] as f64 - chain.carried[i * 2] as f64, chain.at[i * 2 + 1] as f64 - chain.carried[i * 2 + 1] as f64]))
        .collect();
    let mut moved = false;
    for (v, span) in deformed.iter_mut().zip(weights.start.windows(2)) {
        let (mut mx, mut my) = (0.0, 0.0);
        for &(joint, share) in &weights.joints[span[0]..span[1]] {
            mx += share as f64 * off[joint][0];
            my += share as f64 * off[joint][1];
        }
        if mx == 0.0 && my == 0.0 {
            continue;
        }
        let to = [(v[0] as f64 + (d * mx - c * my) / det) as f32, (v[1] as f64 + (-b * mx + a * my) / det) as f32];
        moved |= to != *v;
        *v = to;
    }
    moved
}

/// How far a chain given to a bow turns, of its material's: a loop, out to a side of the knot, half as far as a tail
/// (`loopReach`).
fn loop_reach(joints: &[Joint]) -> f64 {
    let ([x0, y0], [x1, y1]) = (joints[0], joints[joints.len() - 1]);
    if is_tail(x1 - x0, y1 - y0) { 1.0 } else { 0.5 }
}

/// Whether what lies this way from a bow's knot is a tail, not a loop (`isTail`).
fn is_tail(dx: f64, dy: f64) -> bool {
    dy > 0.55 * dx.abs()
}

/// A chain's length along its line, joints at x, y, x, y, … (`lineLength`).
fn line_length(at: &[f32]) -> f64 {
    let mut length = 0.0;
    for k in (2..at.len()).step_by(2) {
        length += ((at[k] as f64 - at[k - 2] as f64).powi(2) + (at[k + 1] as f64 - at[k - 1] as f64).powi(2)).sqrt();
    }
    length
}

fn wrap(angle: f64) -> f64 {
    atan2(angle.sin(), angle.cos())
}

/// Where the garment's deformation carries each joint: its nearest vertices' move, on screen (`carry`).
fn carry(chain: &mut Chain, rest: &[[f32; 2]], deformed: &[[f32; 2]], [a, b, c, d, tx, ty]: [f64; 6]) {
    for i in 0..chain.count {
        let mut x = chain.rest[i * 2] as f64;
        let mut y = chain.rest[i * 2 + 1] as f64;
        for k in 0..3 {
            let v = chain.near[i * 3 + k];
            let w = chain.near_weight[i * 3 + k] as f64;
            x += w * (deformed[v][0] as f64 - rest[v][0] as f64);
            y += w * (deformed[v][1] as f64 - rest[v][1] as f64);
        }
        chain.carried[i * 2] = (a * x + c * y + tx) as f32;
        chain.carried[i * 2 + 1] = (b * x + d * y + ty) as f32;
    }
}

fn make_chain(joints: &[Joint], rest: &[[f32; 2]], drawn: &[usize]) -> Chain {
    let count = joints.len();
    let zeros = |n: usize| vec![0.0f32; n];
    let mut chain = Chain {
        rest: joints.iter().flat_map(|j| [j[0] as f32, j[1] as f32]).collect(),
        count,
        near: vec![0; count * 3],
        near_weight: zeros(count * 3),
        at: zeros(count * 2),
        offset: zeros(count * 2),
        velocity: zeros(count * 2),
        carried: zeros(count * 2),
        last_carried: zeros(count * 2),
        carried_velocity: zeros(count * 2),
        carried_acceleration: zeros(count * 2),
        frequency: zeros(count),
        quickest: 0.0,
        reach: 1.0,
        along: zeros(count),
        brake: RestBrake::default(),
    };
    for (i, &[x, y]) in joints.iter().enumerate() {
        let mut best: Vec<(usize, f64)> = Vec::with_capacity(4);
        for &v in drawn {
            let dist = hypot(rest[v][0] as f64 - x, rest[v][1] as f64 - y);
            if best.len() < 3 || dist < best[2].1 {
                best.push((v, dist));
                // (A stable sort, as `Array.prototype.sort` is.)
                best.sort_by(|p, q| p.1.partial_cmp(&q.1).unwrap_or(std::cmp::Ordering::Equal));
                if best.len() > 3 {
                    best.pop();
                }
            }
        }
        let weights: Vec<f64> = best.iter().map(|&(_, dist)| 1.0 / js_max(1.0, dist)).collect();
        let sum = or_one(weights.iter().fold(0.0, |s, w| s + w));
        for (k, &(v, _)) in best.iter().enumerate() {
            chain.near[i * 3 + k] = v;
            chain.near_weight[i * 3 + k] = (weights[k] / sum) as f32;
        }
    }
    chain
}

/// Joints along a line from the root to the tip, `segments` of them.
fn line(x0: f64, y0: f64, x1: f64, y1: f64, segments: usize) -> Vec<Joint> {
    (0..=segments).map(|i| [x0 + (x1 - x0) * i as f64 / segments as f64, y0 + (y1 - y0) * i as f64 / segments as f64]).collect()
}

/// Where a point is along a chain: its segment, how far along it (clamped to the chain, extended past its tip), and
/// how far before its root (`along`).
fn along(joints: &[Joint], x: f64, y: f64) -> (usize, f64, f64) {
    let (mut segment, mut best_t, mut before, mut best) = (0, 0.0, 0.0, f64::INFINITY);
    for j in 0..joints.len() - 1 {
        let [x0, y0] = joints[j];
        let [x1, y1] = joints[j + 1];
        let (ex, ey) = (x1 - x0, y1 - y0);
        let len2 = or_one(ex * ex + ey * ey);
        let raw = ((x - x0) * ex + (y - y0) * ey) / len2;
        let t = js_max(if j == 0 { f64::NEG_INFINITY } else { 0.0 }, js_min(if j == joints.len() - 2 { f64::INFINITY } else { 1.0 }, raw));
        let u = js_max(0.0, js_min(1.0, t));
        let (cx, cy) = (x0 + u * ex, y0 + u * ey);
        let dist = hypot(x - cx, y - cy);
        if dist < best {
            (segment, best_t, before, best) = (j, t, if j == 0 { -raw * len2.sqrt() } else { 0.0 }, dist);
        }
    }
    (segment, js_max(0.0, best_t), before)
}

/// The farthest of `of` from (ax, ay), the first of the farthest: (vertex, distance).
fn farthest(of: &[usize], rest: &[[f32; 2]], ax: f64, ay: f64) -> (usize, f64) {
    let (mut tip, mut far) = (of[0], -1.0);
    for &v in of {
        let dist = hypot(rest[v][0] as f64 - ax, rest[v][1] as f64 - ay);
        if dist > far {
            (far, tip) = (dist, v);
        }
    }
    (tip, far)
}

type Chains = (Vec<Vec<Joint>>, Vec<Skin>, Option<Vec<f64>>);

/// The chains a piece is rigged with, by its kind, and each vertex's place on them (`buildChains`).
/// `link`, for a pendant: the one it is given.
fn build_chains(kind: PieceKind, points: &[Joint], rest: &[[f32; 2]], drawn: &[usize], anchor: Joint, link: Option<[Joint; 2]>) -> Chains {
    let [ax, ay] = link.map_or(anchor, |link| link[0]);
    let count = rest.len();
    let mut skins = vec![Skin::default(); count];
    let mut chains: Vec<Vec<Joint>> = Vec::new();
    let (mut x0, mut y0, mut x1, mut y1) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    for &[x, y] in points {
        (x0, x1, y0, y1) = (js_min(x0, x), js_max(x1, x), js_min(y0, y), js_max(y1, y));
    }
    let size = js_max(1.0, js_min(x1 - x0, y1 - y0));
    let at = |v: usize| (rest[v][0] as f64, rest[v][1] as f64);
    let assign = |skins: &mut Vec<Skin>, chain: usize, joints: &[Joint], v: usize, share: f64| {
        let (x, y) = at(v);
        let (segment, t, _) = along(joints, x, y);
        skins[v] = Skin { chain, segment, t, share, blend: None };
    };
    let is_drawn: std::collections::HashSet<usize> = drawn.iter().copied().collect();
    match kind {
        PieceKind::Bow => {
            // The knot is where it is tied; around it, four arms: a loop each side, a tail each side below.
            let knot = js_max(4.0, 0.16 * size);
            let mut groups: [Vec<usize>; 4] = Default::default();
            for v in 0..count {
                let (x, y) = at(v);
                if hypot(x - ax, y - ay) > knot {
                    let (dx, dy) = (x - ax, y - ay);
                    let tail = is_tail(dx, dy);
                    groups[usize::from(dx >= 0.0 || dx.is_nan()) + if tail { 2 } else { 0 }].push(v);
                }
            }
            let mut reaches = Vec::new();
            for (group, members) in groups.iter().enumerate() {
                let own: Vec<usize> = members.iter().copied().filter(|v| is_drawn.contains(v)).collect();
                if own.len() < 3 {
                    continue;
                }
                let (tip, _) = farthest(&own, rest, ax, ay);
                let joints = line(ax, ay, at(tip).0, at(tip).1, 4);
                chains.push(joints.clone());
                reaches.push(if group < 2 { 0.5 } else { 1.0 });
                for &v in members {
                    let (x, y) = at(v);
                    assign(&mut skins, chains.len() - 1, &joints, v, smoothstep((hypot(x - ax, y - ay) - knot) / knot));
                }
            }
            (chains, skins, Some(reaches))
        }
        PieceKind::Collar => {
            // Sewn on at the neck: each side's shoulder flap and front point lag, the more the further out.
            let mut groups: [Vec<usize>; 4] = Default::default();
            for v in 0..count {
                let (x, y) = at(v);
                let (dx, dy) = (x - ax, y - ay);
                groups[usize::from(dx >= 0.0 || dx.is_nan()) + if dx.abs() > 1.2 * js_max(0.0, dy) { 0 } else { 2 }].push(v);
            }
            for members in &groups {
                let own: Vec<usize> = members.iter().copied().filter(|v| is_drawn.contains(v)).collect();
                if own.len() < 3 {
                    continue;
                }
                let (tip, far) = farthest(&own, rest, ax, ay);
                let joints = line(ax, ay, at(tip).0, at(tip).1, 3);
                chains.push(joints.clone());
                let inner = 0.4 * far;
                for &v in members {
                    let (x, y) = at(v);
                    assign(&mut skins, chains.len() - 1, &joints, v, smoothstep((hypot(x - ax, y - ay) - inner) / (far - inner)));
                }
            }
            (chains, skins, None)
        }
        PieceKind::Skirt => {
            // From the waist to the hem, LANES chains side by side; each vertex rides the two it is between.
            const LANES: usize = 5;
            let top = js_max(y0, js_min(ay, y1));
            let span = js_max(1.0, y1 - top);
            let extent = |from: f64, to: f64| -> (f64, f64) {
                let xs: Vec<f64> = points.iter().filter(|p| p[1] >= from && p[1] <= to).map(|p| p[0]).collect();
                if xs.is_empty() { (x0, x1) } else { (xs.iter().copied().fold(f64::INFINITY, js_min), xs.iter().copied().fold(f64::NEG_INFINITY, js_max)) }
            };
            let (wl, wr) = extent(top, top + 0.15 * span);
            let (hl, hr) = extent(y1 - 0.15 * span, y1);
            for k in 0..LANES {
                let f = k as f64 / (LANES - 1) as f64;
                chains.push(line(wl + f * (wr - wl), top, hl + f * (hr - hl), y1, 4));
            }
            let fade = js_max(1.0, 0.15 * span);
            for (v, skin) in skins.iter_mut().enumerate() {
                let (x, y) = at(v);
                let g = js_max(0.0, js_min(1.0, (y - top) / span));
                let (left, right) = (wl + g * (hl - wl), wr + g * (hr - wr));
                let across = js_max(0.0, js_min(1.0, (x - left) / js_max(1.0, right - left))) * (LANES - 1) as f64;
                let lane = js_min((LANES - 2) as f64, across.floor()) as usize;
                let share = smoothstep((y - top) / fade);
                let main = along(&chains[lane], x, y);
                let next = along(&chains[lane + 1], x, y);
                *skin = Skin { chain: lane, segment: main.0, t: main.1, share, blend: Some(Blend { chain: lane + 1, segment: next.0, t: next.1, weight: across - lane as f64 }) };
            }
            (chains, skins, None)
        }
        PieceKind::Panel => {
            // Down its middle from its top edge, by the middle of what is drawn at each height.
            let top = js_max(y0, js_min(ay, y1));
            const LEVELS: usize = 5;
            let mut joints: Vec<Joint> = vec![[ax, top]];
            for k in 1..=LEVELS {
                let yk = top + (y1 - top) * k as f64 / LEVELS as f64;
                let band = (y1 - top) / LEVELS as f64 / 2.0;
                let xs: Vec<f64> = points.iter().filter(|p| (p[1] - yk).abs() <= band).map(|p| p[0]).collect();
                let x = if xs.is_empty() { joints[k - 1][0] } else { (xs.iter().copied().fold(f64::INFINITY, js_min) + xs.iter().copied().fold(f64::NEG_INFINITY, js_max)) / 2.0 };
                joints.push([x, yk]);
            }
            let fade = js_max(1.0, 0.12 * (y1 - top));
            for v in 0..count {
                assign(&mut skins, 0, &joints, v, smoothstep((at(v).1 - top) / fade));
            }
            chains.push(joints);
            (chains, skins, None)
        }
        PieceKind::Rope | PieceKind::Pendant => {
            // From its anchor to its far end.
            let (mut tx, mut ty, mut far) = (ax, ay, -1.0);
            for &[x, y] in points {
                let dist = hypot(x - ax, y - ay);
                if dist > far {
                    (far, tx, ty) = (dist, x, y);
                }
            }
            if let Some([_, to]) = link {
                [tx, ty] = to;
                far = hypot(tx - ax, ty - ay);
            }
            let joints = line(ax, ay, tx, ty, if kind == PieceKind::Pendant { 1 } else { 5 });
            let hold = js_max(2.0, 0.06 * far);
            for v in 0..count {
                let (x, y) = at(v);
                let (_, _, before) = along(&joints, x, y);
                let share = if before > 0.0 { 0.0 } else { smoothstep(hypot(x - ax, y - ay) / hold) };
                assign(&mut skins, 0, &joints, v, share);
            }
            chains.push(joints);
            (chains, skins, None)
        }
    }
}

/// Whether the reference player deforms a garment's layer vertex by vertex (`localDynamic`,
/// `resolveAnime25DLayerDeformationPolicy`), which is where its piece swings (`deformLayers`): a top always; a skirt
/// standing, on her head's or her torso's shell where it is on, turning by a body key, swaying as hair, or fading in
/// and out as no maniac shadow does. One it does not deform so it carries whole by its transform, and never swings.
/// For a top or a skirt only, the layers a piece swings on (`for_layer`): `localDynamic`'s other branches are never
/// theirs. (Nor is either ever of a group but her body's, `semantics::resolved`, or given a key of its own,
/// `pieces::play`: those branches are kept as the reference player reads them, not as a package has them.)
pub(crate) fn deformed_by_vertex(playback: &Playback, layer: &Layer) -> bool {
    layer.role == "topwear"
        || playback.anchors.ground_y.is_some()
        || shelled(playback, layer)
        || layer.phys.as_deref() == Some("hair")
        || layer.fade.as_deref().is_some_and(|fade| !fade.is_empty() && fade != "maniacEyeShadow" && fade != "maniacMouthShadow")
}

/// Whether a layer goes on her head's or her torso's shell, where that is on, or turns by a body key
/// (`shellDeformation`, `torsoShellDeformation`).
pub(crate) fn shelled(playback: &Playback, layer: &Layer) -> bool {
    let shell = &playback.shell_profile;
    let on = shell.enabled && shell.blend > 0.0;
    let group = layer.group.as_deref();
    let torso = matches!(layer.role.as_str(), "neck" | "collar-front" | "collar-back" | "topwear" | "bottomwear" | "handwear");
    let keyed = crate::figure::turns_by_key(playback, layer);
    (group == Some("head") && on) || (group == Some("body") && torso && on && shell.torso.enabled && shell.torso.blend > 0.0) || keyed
}

/// Whether a layer is carried whole, its middle's motion all of it (`shaderGlobalTransform`,
/// `resolveAnime25DLayerDeformationPolicy`), not bent point by point.
pub(crate) fn carried_whole(playback: &Playback, layer: &Layer) -> bool {
    let a = &playback.anchors;
    let standing = a.ground_y.is_some_and(|ground| crate::attach::stands(layer, f64::from(a.body_pivot.y), f64::from(ground)));
    if !standing && crate::attach::rigid(layer) {
        return true;
    }
    !(standing
        || ["neck", "collar-back", "collar-front", "topwear", "handwear"].contains(&layer.role.replace('_', "-").as_str())
        || (layer.role == "front-hair" && !layer.strands.is_empty())
        || layer.phys.as_deref() == Some("hair")
        || shelled(playback, layer))
}

/// The physics of a layer that is a piece of a split garment with a moving part drawn alone in it
/// or of one whose part the package gives chains, a worn one's too (`piecePhysicsFor`); none for any other layer. `rest`: its vertices at rest in canvas px; `indices`: its triangles
/// as drawn (by its own vertices); `label`: its piece's in the table; `face`: her face's top and bottom.
pub fn for_layer(layer: &Layer, profile: Option<&PartProfile>, label: Option<&str>, rest: &[[f32; 2]], indices: &[u32], face: [f64; 2]) -> Option<PiecePhysics> {
    let given = given_chains::of(layer, profile);
    // A garment's piece only: what is worn on the ear, in the hair or in the hand swings its own way.
    let part = match &given {
        Some((part, _)) => *part,
        None => profile.filter(|_| given_chains::garment_piece(layer))?.parts.iter().find(|p| p.layer.as_deref() == Some(layer.name.as_str()) && p.separate && p.motion != PartMotion::Rigid)?,
    };
    // Its own vertices: those drawn, within the part's box. Chains given say themselves where it is.
    let [bx0, by0, bx1, by1] = [0, 1, 2, 3].map(|i| part.bounds[i] as f64);
    let margin = 0.05 * js_max(bx1 - bx0, by1 - by0);
    let mut drawn: Vec<usize> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for &v in indices {
        let v = v as usize;
        if !seen.insert(v) {
            continue;
        }
        let (x, y) = (rest[v][0] as f64, rest[v][1] as f64);
        if given.is_some() || x >= bx0 - margin && x <= bx1 + margin && y >= by0 - margin && y <= by1 + margin {
            drawn.push(v);
        }
    }
    if drawn.len() < 3 {
        return None;
    }
    let (mut x0, mut y0, mut x1, mut y1) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    for &v in &drawn {
        let (x, y) = (rest[v][0] as f64, rest[v][1] as f64);
        (x0, x1, y0, y1) = (js_min(x0, x), js_max(x1, x), js_min(y0, y), js_max(y1, y));
    }
    let slug = layer.piece.as_deref().unwrap_or(given_chains::package_name(layer)).split(':').nth(1).unwrap_or("");
    let named = kind_of(part, &[slug, label.unwrap_or(""), &part.name], x1 - x0, y1 - y0);
    // A charm given more than one straight link is to bend, as a cord does.
    let chains = given.as_ref().map(|(_, chains)| &chains[..]);
    let kind = if named == PieceKind::Pendant && chains.is_some_and(|c| c.len() > 1 || c[0].len() > 2) { PieceKind::Rope } else { named };
    let settles = settles(kind, part.anchor[1] as f64, part.bone.as_deref().unwrap_or(""), face);
    Some(PiecePhysics::new(kind, material_of(part, kind), rest, &drawn, [part.anchor[0] as f64, part.anchor[1] as f64], face[1] - face[0], settles, chains))
}
