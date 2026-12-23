//! The figure's own eyes and mouth (`package/ownFace.ts`, docs/format.md §5.15.3): the lines a closed, a smiling and a
//! speaking face are drawn along, taken from drawings of this one figure, and which layers are drawn along them.

use std::collections::HashSet;

use serde_json::{Map, Value};

use crate::drawing::{Clip, says_only};
use crate::package::{Layer, Side};

type Record = Map<String, Value>;

/// A line across the canvas (`OwnCurve`): `y` at even steps from `x0` to `x1`.
#[derive(Debug, Clone, PartialEq)]
pub struct OwnCurve {
    pub x0: f64,
    pub x1: f64,
    pub y: Vec<f64>,
}

/// One eye, closed by carrying its own lash down to its own closed line (`OwnEye`).
#[derive(Debug, Clone, PartialEq)]
pub struct OwnEye {
    pub lash: Vec<String>,
    pub white: Vec<String>,
    /// The closed eye's line at rest, when it has a drawing of its own; without, the smiling one is laid along both.
    pub shut: Option<Vec<String>>,
    pub smile: Vec<String>,
    /// The under edge of the upper lash, open as drawn; of the closed line; of the smiling one.
    pub open: OwnCurve,
    pub shut_line: OwnCurve,
    pub smile_line: OwnCurve,
    /// The lower lid: the white's under edge.
    pub lower: OwnCurve,
    /// How thick the lash and the two lines are drawn.
    pub lash_width: f64,
    pub line_width: f64,
}

/// The mouth opened on one vowel, as drawn (`OwnVowel`): its outline's outer edges between its corners.
#[derive(Debug, Clone, PartialEq)]
pub struct OwnVowel {
    pub x0: f64,
    pub x1: f64,
    pub upper: Vec<f64>,
    pub lower: Vec<f64>,
    /// How far the teeth come down from the upper lip and the tongue up from the lower one, of the opening's height.
    pub teeth: f64,
    pub tongue: f64,
}

/// How large the mouth speaks: each shape fully open, its width and height.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OwnTalk {
    pub open: [f64; 2],
    pub wide: [f64; 2],
    pub round: [f64; 2],
    pub narrow: [f64; 2],
}

/// The mouth, one drawing in four flats, opened along the lines of two vowels (`OwnMouth`).
#[derive(Debug, Clone, PartialEq)]
pub struct OwnMouth {
    /// The closed mouth's line, its layers and where it runs.
    pub closed: Vec<String>,
    pub rest: OwnCurve,
    /// What is inside, its outline, the tongue and the upper teeth, all drawn on the "ah".
    pub fill: String,
    pub line: String,
    pub tongue: String,
    pub teeth: String,
    pub line_width: f64,
    pub ah: OwnVowel,
    pub ee: OwnVowel,
    pub talk: OwnTalk,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OwnFace {
    /// Left, then right.
    pub eyes: [Option<OwnEye>; 2],
    pub mouth: Option<OwnMouth>,
}

const MAX_SAMPLES: usize = 65;
const MAX_LAYERS: usize = 8;
const VOWEL_SAMPLES: usize = 3;
/// A stroke thinner than this is none.
const LEAST_WIDTH: f64 = 0.1;
const MAX_WIDTH: f64 = 8192.0;
/// The farthest off the canvas's corner a coordinate lies (`MAX_COORDINATE`).
const MAX_COORDINATE: f64 = 16384.0;

const EYE_FIELDS: [&str; 10] = ["lash", "white", "shut", "smile", "open", "shutLine", "smileLine", "lower", "lashWidth", "lineWidth"];
const MOUTH_FIELDS: [&str; 10] = ["closed", "rest", "fill", "line", "tongue", "teeth", "lineWidth", "ah", "ee", "talk"];
/// What draws a mouth speaking or shut: all of it is the own mouth's, once there is one.
const MOUTH_FADES: [&str; 5] = ["mouthClose", "mouthOpen", "mouthWide", "mouthRound", "mouthNarrow"];

/// Which layers the own face has named, each once.
struct Taken<'a> {
    layers: &'a [Layer],
    names: HashSet<&'a str>,
}

impl<'a> Taken<'a> {
    /// `name` as a layer that fades by `fade` on `side`, not named before. (A name stands for every layer that has it.)
    fn take(&mut self, name: Option<&'a Value>, fade: &str, side: Option<&str>) -> Option<String> {
        let name = name?.as_str()?;
        let mut named = self.layers.iter().filter(|l| l.name == name).peekable();
        named.peek()?;
        let fits = named.all(|l| l.fade.as_deref() == Some(fade) && (side.is_none() || l.side.as_deref() == side));
        (fits && self.names.insert(name)).then(|| name.to_owned())
    }

    fn list(&mut self, names: Option<&'a Value>, fade: &str, side: Option<&str>) -> Option<Vec<String>> {
        names?.as_array().filter(|l| !l.is_empty() && l.len() <= MAX_LAYERS)?.iter().map(|name| self.take(Some(name), fade, side)).collect()
    }

    /// Whether every layer that is one of `others` has been named.
    fn alone(&self, others: impl Fn(&Layer) -> bool) -> bool {
        self.layers.iter().all(|l| self.names.contains(l.name.as_str()) || !others(l))
    }
}

impl OwnFace {
    /// `said` as the own face of a package's drawing (`isOwnFace`); none if it is not one. Every layer it names is in the
    /// package and named once, and every line can be run along; its tongue and its teeth are cut to the mouth's inside by
    /// `clips`; and no other drawing is left of what it draws: a second shut eye or open mouth would lie over its own.
    pub(crate) fn of(said: &Value, layers: &[Layer], clips: &[Clip<String>]) -> Option<OwnFace> {
        let said = said.as_object()?;
        if said.get("version")?.as_f64()? != 1.0 || !says_only(said, &["version", "eyes", "mouth"]) {
            return None;
        }
        let mut taken = Taken { layers, names: HashSet::new() };
        let mut eyes = [None, None];
        if let Some(both) = said.get("eyes") {
            let both = only(both, &["L", "R"])?;
            for (eye, side) in eyes.iter_mut().zip(["L", "R"]) {
                if let Some(own) = both.get(side) {
                    *eye = Some(OwnEye::of(only(own, &EYE_FIELDS)?, side, &mut taken)?);
                }
            }
        }
        let mouth = match said.get("mouth") {
            None => None,
            Some(own) => Some(OwnMouth::of(only(own, &MOUTH_FIELDS)?, &mut taken, clips)?),
        };
        Some(OwnFace { eyes, mouth })
    }

    /// Cells the mesh of the layer `name` has at least (`ownFaceCells`), across and down: its lines bend between its
    /// cells' corners.
    pub(crate) fn cells(&self, name: &str) -> Option<[usize; 2]> {
        let part = self.part(name)?;
        Some(match part {
            OwnPart::Eye(_, OwnEyePart::Lash | OwnEyePart::White) => [32, 12],
            OwnPart::Eye(_, OwnEyePart::Shut | OwnEyePart::Smile) => [32, 8],
            // The inside and the outline, whose rows go with the lips; the tongue and the teeth bend across alone.
            OwnPart::Mouth(OwnMouthPart::Fill | OwnMouthPart::Line) => [32, 12],
            OwnPart::Mouth(OwnMouthPart::Tongue | OwnMouthPart::Teeth) => [32, 6],
            OwnPart::Mouth(OwnMouthPart::Closed) => [24, 4],
        })
    }

    /// The part of her own face the layer `name` draws, if it is one.
    pub(crate) fn part(&self, name: &str) -> Option<OwnPart> {
        let holds = |names: &[String]| names.iter().any(|n| n == name);
        for (eye, side) in self.eyes.iter().zip([Side::Left, Side::Right]) {
            let Some(eye) = eye else { continue };
            for (names, part) in [(&eye.lash[..], OwnEyePart::Lash), (&eye.white, OwnEyePart::White), (eye.shut.as_deref().unwrap_or_default(), OwnEyePart::Shut), (&eye.smile, OwnEyePart::Smile)] {
                if holds(names) {
                    return Some(OwnPart::Eye(side, part));
                }
            }
        }
        let mouth = self.mouth.as_ref()?;
        if holds(&mouth.closed) {
            return Some(OwnPart::Mouth(OwnMouthPart::Closed));
        }
        [(&mouth.fill, OwnMouthPart::Fill), (&mouth.line, OwnMouthPart::Line), (&mouth.tongue, OwnMouthPart::Tongue), (&mouth.teeth, OwnMouthPart::Teeth)]
            .into_iter()
            .find(|(own, _)| *own == name)
            .map(|(_, part)| OwnPart::Mouth(part))
    }

    pub(crate) fn eye(&self, side: Side) -> Option<&OwnEye> {
        self.eyes[side as usize].as_ref()
    }
}

/// Which part of the figure's own face a layer draws (`OwnFacePart`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OwnPart {
    Eye(Side, OwnEyePart),
    Mouth(OwnMouthPart),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OwnEyePart {
    Lash,
    White,
    Shut,
    Smile,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OwnMouthPart {
    Closed,
    Fill,
    Line,
    Tongue,
    Teeth,
}

impl OwnEye {
    fn of<'a>(own: &'a Record, side: &str, taken: &mut Taken<'a>) -> Option<OwnEye> {
        let eye = OwnEye {
            lash: taken.list(own.get("lash"), "eyeOpen", Some(side))?,
            white: taken.list(own.get("white"), "eyeOpen", Some(side))?,
            shut: match own.get("shut") {
                None => None,
                names => Some(taken.list(names, "eyeClose", Some(side))?),
            },
            smile: taken.list(own.get("smile"), "eyeClose", Some(side))?,
            open: curve(own.get("open"))?,
            shut_line: curve(own.get("shutLine"))?,
            smile_line: curve(own.get("smileLine"))?,
            lower: curve(own.get("lower"))?,
            lash_width: width(own.get("lashWidth"))?,
            line_width: width(own.get("lineWidth"))?,
        };
        let other = if side == "L" { "R" } else { "L" };
        taken.alone(|l| l.fade.as_deref() == Some("eyeClose") && l.side.as_deref() != Some(other)).then_some(eye)
    }
}

impl OwnMouth {
    fn of<'a>(own: &'a Record, taken: &mut Taken<'a>, clips: &[Clip<String>]) -> Option<OwnMouth> {
        let mut open = |key: &str| taken.take(own.get(key), "mouthOpen", None);
        let (fill, line, tongue, teeth) = (open("fill")?, open("line")?, open("tongue")?, open("teeth")?);
        let mouth = OwnMouth {
            closed: taken.list(own.get("closed"), "mouthClose", None)?,
            rest: curve(own.get("rest"))?,
            line_width: width(own.get("lineWidth"))?,
            ah: vowel(own.get("ah"))?,
            ee: vowel(own.get("ee"))?,
            talk: talk(own.get("talk"))?,
            fill,
            line,
            tongue,
            teeth,
        };
        let cut = |name: &String| clips.iter().any(|c| c.layers.contains(name) && c.inside.as_deref() == Some(std::slice::from_ref(&mouth.fill)));
        let alone = taken.alone(|l| l.fade.as_deref().is_some_and(|f| MOUTH_FADES.contains(&f)));
        (alone && cut(&mouth.tongue) && cut(&mouth.teeth)).then_some(mouth)
    }
}

/// `value` as a record with no field but `fields`.
fn only<'a>(value: &'a Value, fields: &[&str]) -> Option<&'a Record> {
    value.as_object().filter(|own| says_only(own, fields))
}

fn coordinate(value: &Value) -> Option<f64> {
    value.as_f64().filter(|v| (-MAX_COORDINATE..=MAX_COORDINATE).contains(v))
}

fn share(value: Option<&Value>) -> Option<f64> {
    value?.as_f64().filter(|v| (0.0..=1.0).contains(v))
}

fn width(value: Option<&Value>) -> Option<f64> {
    value?.as_f64().filter(|v| (LEAST_WIDTH..=MAX_WIDTH).contains(v))
}

/// The ends of a line, a pixel apart at least.
fn span(own: &Record) -> Option<(f64, f64)> {
    let (x0, x1) = (coordinate(own.get("x0")?)?, coordinate(own.get("x1")?)?);
    (x1 - x0 >= 1.0).then_some((x0, x1))
}

fn line(value: Option<&Value>, least: usize) -> Option<Vec<f64>> {
    value?.as_array().filter(|y| (least..=MAX_SAMPLES).contains(&y.len()))?.iter().map(coordinate).collect()
}

fn curve(value: Option<&Value>) -> Option<OwnCurve> {
    let own = only(value?, &["x0", "x1", "y"])?;
    let (x0, x1) = span(own)?;
    Some(OwnCurve { x0, x1, y: line(own.get("y"), 2)? })
}

fn vowel(value: Option<&Value>) -> Option<OwnVowel> {
    let own = only(value?, &["x0", "x1", "upper", "lower", "teeth", "tongue"])?;
    let (x0, x1) = span(own)?;
    let (upper, lower) = (line(own.get("upper"), VOWEL_SAMPLES)?, line(own.get("lower"), VOWEL_SAMPLES)?);
    let sound = upper.len() == lower.len() && upper.iter().zip(&lower).all(|(upper, lower)| upper <= lower);
    let own = OwnVowel { x0, x1, upper, lower, teeth: share(own.get("teeth"))?, tongue: share(own.get("tongue"))? };
    sound.then_some(own)
}

fn talk(value: Option<&Value>) -> Option<OwnTalk> {
    let own = only(value?, &["open", "wide", "round", "narrow"])?;
    let size = |shape: &str| -> Option<[f64; 2]> {
        let size = own.get(shape)?.as_array().filter(|s| s.len() == 2)?;
        let side = |i: usize| width(size.get(i)).filter(|s| *s >= 1.0);
        Some([side(0)?, side(1)?])
    };
    Some(OwnTalk { open: size("open")?, wide: size("wide")?, round: size("round")?, narrow: size("narrow")? })
}
