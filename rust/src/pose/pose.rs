//! One drawn frame of her as plain data (`pose.ts`, docs/format.md §9): everything its drawing reads that changes from
//! frame to frame. Written as JSON and read back it is the same to the bit, and any of the three players draws a pose
//! another wrote of the same package. Taken with `FigurePlayer::get_pose`, drawn with `FigurePlayer::pose_frame`
//! (stage_pose.rs); between two, `FigurePose::blend`.
//!
//! Held as the TypeScript player holds one, whatever it says: a pose read from a file may be of anything, which
//! `pose_frame` tells.

use std::collections::BTreeMap;
use std::fmt;

use serde::de::{Deserializer, IgnoredAny, MapAccess, Visitor};
use serde_json::Value;

/// The version of a pose and of its JSON (docs/format.md); version 1 is read too.
pub const POSE_VERSION: u32 = 2;

/// An opacity below this is not drawn (`HIDDEN_OPACITY`).
const HIDDEN: f64 = 0.004;

/// A value of a pose: JSON's, and its exact numbers (`Float32Array`, `Uint16Array`).
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Data {
    Null,
    Bool(bool),
    Number(f64),
    Text(String),
    F32(Vec<f32>),
    U16(Vec<u16>),
    List(Vec<Data>),
    Record(BTreeMap<String, Data>),
}

impl Data {
    pub(crate) fn record<const N: usize>(entries: [(&str, Data); N]) -> Data {
        Data::Record(entries.into_iter().map(|(k, v)| (k.to_owned(), v)).collect())
    }

    pub(crate) fn numbers(values: impl IntoIterator<Item = f64>) -> Data {
        Data::List(values.into_iter().map(Data::Number).collect())
    }

    /// `some`'s value, or null.
    pub(crate) fn or_null(some: Option<Data>) -> Data {
        some.unwrap_or(Data::Null)
    }

    /// The field `key` of a record (none of anything else, as of one without it).
    pub(crate) fn get(&self, key: &str) -> Option<&Data> {
        match self {
            Data::Record(fields) => fields.get(key),
            _ => None,
        }
    }

    pub(crate) fn number(&self) -> Option<f64> {
        match self {
            Data::Number(v) => Some(*v),
            _ => None,
        }
    }

    pub(crate) fn text(&self) -> Option<&str> {
        match self {
            Data::Text(v) => Some(v),
            _ => None,
        }
    }

    pub(crate) fn list(&self) -> Option<&[Data]> {
        match self {
            Data::List(v) => Some(v),
            _ => None,
        }
    }
}

/// A finite number.
pub(crate) fn number(value: Option<&Data>) -> Option<f64> {
    value?.number().filter(|v| v.is_finite())
}

/// A list of `length` finite numbers.
pub(crate) fn numbers(value: &Data, length: usize) -> Option<Vec<f64>> {
    value.list().filter(|v| v.len() == length)?.iter().map(|v| number(Some(v))).collect()
}

/// `length` finite singles, kept as such.
pub(crate) fn floats(value: &Data, length: usize) -> Option<&[f32]> {
    match value {
        Data::F32(v) if v.len() == length && v.iter().all(|v| v.is_finite()) => Some(v),
        _ => None,
    }
}

/// What reading a pose's JSON fails with (`poseFromJSON`).
#[derive(Debug, Clone, PartialEq)]
pub enum PoseError {
    /// Nothing a player writes: no JSON, or numbers that are not base64.
    Unreadable(String),
    /// A version this player does not read (`anime25dPoseVersion`), as the JSON has it.
    Version(String),
}

impl fmt::Display for PoseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PoseError::Unreadable(why) => write!(f, "This is not a pose's JSON: {why}"),
            PoseError::Version(version) => write!(f, "This pose is of version {version}; this player reads versions 1, {POSE_VERSION}."),
        }
    }
}

impl std::error::Error for PoseError {}

/// The key a pose's JSON of version 1 keeps each of these driver fields under (`DRIVER_V1_KEYS`); every other field is
/// kept under its own name.
const DRIVER_V1_KEYS: [(&str, &str); 22] = [
    ("headYaw", "angleX"),
    ("headPitch", "angleY"),
    ("headRoll", "angleZ"),
    ("lidL", "eyeOpenL"),
    ("lidR", "eyeOpenR"),
    ("gazeX", "eyeX"),
    ("gazeY", "eyeY"),
    ("jaw", "mouthOpen"),
    ("lipCurve", "mouthForm"),
    ("browLift", "brow"),
    ("browTiltL", "browAngL"),
    ("browTiltR", "browAngR"),
    ("browTilt", "browAngSym"),
    ("bodyLean", "body"),
    ("torsoFollow", "bodyYaw"),
    ("rearHairSway", "physAmp"),
    ("torsoBreath", "idle"),
    ("physics", "phys"),
    ("idleSway", "rand"),
    ("autoBlink", "blink"),
    ("followPointer", "mouse"),
    ("talking", "talk"),
];

/// One drawn frame of her as plain data (`Anime25DPose`). Of one package: `pose_frame` draws it on no other.
#[derive(Debug, Clone, PartialEq)]
pub struct FigurePose(pub(crate) Data);

impl FigurePose {
    /// The package it was taken of (`figure`): the same text whichever player took it. Empty if it says none.
    pub fn figure(&self) -> &str {
        self.0.get("figure").and_then(Data::text).unwrap_or_default()
    }

    /// The seconds she had moved through (`time`); 0 if it says none.
    pub fn time(&self) -> f64 {
        self.0.get("time").and_then(Data::number).unwrap_or_default()
    }

    /// A number of her driver as it stood, by its `docs/driver.json` name: the pose's meaning, not read to draw it.
    pub fn driver(&self, name: &str) -> Option<f64> {
        self.0.get("driver")?.get(name)?.number()
    }

    /// A switch of her driver as it stood, by its `docs/driver.json` name.
    pub fn switch(&self, name: &str) -> Option<bool> {
        match self.0.get("driver")?.get(name)? {
            Data::Bool(on) => Some(*on),
            _ => None,
        }
    }

    /// The pose as JSON of `POSE_VERSION`: exact to the bit, its vertices as base64, its driver under the driver's own
    /// names (`poseToJSON`).
    pub fn to_json(&self) -> String {
        let mut out = String::new();
        match &self.0 {
            Data::Record(fields) => {
                let mut fields = fields.clone();
                fields.insert("version".into(), Data::Number(f64::from(POSE_VERSION)));
                write(&Data::Record(fields), &mut out);
            }
            other => write(other, &mut out),
        }
        out
    }

    /// What any of the players' `to_json` wrote, of this version or version 1, back as a pose (`poseFromJSON`). Whether
    /// it is of her, `pose_frame` says.
    pub fn from_json(text: &str) -> Result<FigurePose, PoseError> {
        let value: Value = serde_json::from_str(text).map_err(|e| PoseError::Unreadable(e.to_string()))?;
        let mut pose = read(value)?;
        let version = pose.get("version").cloned();
        match version {
            Some(Data::Number(2.0)) => {}
            Some(Data::Number(1.0)) => {
                if let Data::Record(fields) = &mut pose {
                    if let Some(driver) = fields.get_mut("driver") {
                        from_v1(driver, keys_in_order(text));
                    }
                    fields.insert("version".into(), Data::Number(f64::from(POSE_VERSION)));
                }
            }
            other => return Err(PoseError::Version(other.map_or("undefined".into(), |v| said(&v)))),
        }
        Ok(FigurePose(pose))
    }

    /// Between two poses of one package, `share` of the way from `a` to `b`: for frames between two neighbouring ones
    /// (slow motion, another frame rate). What cannot be between (the order, whether an arm is there, a layer hidden in
    /// one of them) is the nearer one's; so are two poses of different packages (`blendPoses`).
    pub fn blend(a: &FigurePose, b: &FigurePose, share: f64) -> FigurePose {
        if share <= 0.0 || a.0.get("figure") != b.0.get("figure") {
            return if share < 0.5 { a.clone() } else { b.clone() };
        }
        if share >= 1.0 {
            return b.clone();
        }
        FigurePose(blend(&a.0, &b.0, share))
    }
}

/// A driver of version 1 under the driver's own names, with what version 1 had no switch for: `hairWind` (its `idle`
/// switched the wind as well) and `breathing` (she always breathed) (`renameKeys`, `completeDriver`). `order`: its keys
/// as the text has them; of a field under both its names the later is kept.
fn from_v1(driver: &mut Data, order: Vec<String>) {
    let Data::Record(fields) = driver else { return };
    let mut named: BTreeMap<String, Data> = BTreeMap::new();
    for key in order {
        let Some(value) = fields.remove(&key) else { continue };
        match DRIVER_V1_KEYS.iter().find(|(_, old)| *old == key) {
            Some((name, _)) => named.insert((*name).to_owned(), value),
            None => named.insert(key, value),
        };
    }
    debug_assert!(fields.is_empty(), "its order has every key");
    if !named.contains_key("hairWind")
        && let Some(Data::Bool(on)) = named.get("torsoBreath")
    {
        let on = *on;
        named.insert("hairWind".into(), Data::Bool(on));
    }
    named.entry("breathing".into()).or_insert(Data::Bool(true));
    *fields = named;
}

/// The keys of a pose's `driver` in the order its JSON has them, each where it first is: serde_json's own map sorts them.
fn keys_in_order(text: &str) -> Vec<String> {
    struct Keys;
    impl<'de> Visitor<'de> for Keys {
        type Value = Vec<String>;

        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("an object")
        }

        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Vec<String>, A::Error> {
            let mut keys: Vec<String> = Vec::new();
            while let Some((key, _)) = map.next_entry::<String, IgnoredAny>()? {
                if !keys.contains(&key) {
                    keys.push(key);
                }
            }
            Ok(keys)
        }
    }
    #[derive(serde::Deserialize)]
    #[serde(untagged)]
    enum Field {
        Object(#[serde(deserialize_with = "keys")] Vec<String>),
        Other(IgnoredAny),
    }
    fn keys<'de, D: Deserializer<'de>>(of: D) -> Result<Vec<String>, D::Error> {
        of.deserialize_map(Keys)
    }
    // (Said twice, the last `driver` is the pose's: a map keeps that one too.)
    match serde_json::from_str::<BTreeMap<String, Field>>(text).ok().and_then(|mut fields| fields.remove("driver")) {
        Some(Field::Object(keys)) => keys,
        _ => Vec::new(),
    }
}

/// JSON's value as a pose's: an object of one key `f32`, `u16` or `number` holding a text is the exact numbers it
/// codes, wherever it is.
fn read(value: Value) -> Result<Data, PoseError> {
    Ok(match value {
        Value::Null => Data::Null,
        Value::Bool(v) => Data::Bool(v),
        Value::Number(v) => Data::Number(v.as_f64().unwrap_or(f64::NAN)),
        Value::String(v) => Data::Text(v),
        Value::Array(v) => Data::List(v.into_iter().map(read).collect::<Result<_, _>>()?),
        Value::Object(v) => {
            if v.len() == 1
                && let Some((key, Value::String(coded))) = v.iter().next()
            {
                match key.as_str() {
                    "f32" => return Ok(Data::F32(bytes(coded, 4)?.as_chunks().0.iter().map(|b| f32::from_le_bytes(*b)).collect())),
                    "u16" => return Ok(Data::U16(bytes(coded, 2)?.as_chunks().0.iter().map(|b| u16::from_le_bytes(*b)).collect())),
                    "number" => return Ok(Data::Number(js_number(coded))),
                    _ => {}
                }
            }
            Data::Record(v.into_iter().map(|(k, v)| Ok((k, read(v)?))).collect::<Result<_, PoseError>>()?)
        }
    })
}

/// The bytes a base64 text codes, as `atob` reads it, a whole number of `size`s.
fn bytes(text: &str, size: usize) -> Result<Vec<u8>, PoseError> {
    let wrong = || PoseError::Unreadable("its numbers are not base64".into());
    let mut digits: Vec<u8> = text.bytes().filter(|b| !matches!(b, b' ' | b'\t' | b'\n' | b'\x0C' | b'\r')).collect();
    if digits.len().is_multiple_of(4) {
        for _ in 0..2 {
            if digits.last() == Some(&b'=') {
                digits.pop();
            }
        }
    }
    if digits.len() % 4 == 1 {
        return Err(wrong());
    }
    let mut out = Vec::with_capacity(digits.len() * 3 / 4);
    for chunk in digits.chunks(4) {
        let mut n = 0u32;
        for &c in chunk {
            let digit = match c {
                b'A'..=b'Z' => c - b'A',
                b'a'..=b'z' => c - b'a' + 26,
                b'0'..=b'9' => c - b'0' + 52,
                b'+' => 62,
                b'/' => 63,
                _ => return Err(wrong()),
            };
            n = n << 6 | u32::from(digit);
        }
        n <<= 6 * (4 - chunk.len());
        out.extend_from_slice(&n.to_be_bytes()[1..chunk.len()]);
    }
    if out.len() % size == 0 { Ok(out) } else { Err(wrong()) }
}

/// Bytes as base64 (`btoa`).
fn base64(bytes: impl ExactSizeIterator<Item = u8>, out: &mut String) {
    const DIGITS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    out.reserve(bytes.len().div_ceil(3) * 4);
    let mut group = |b: [u8; 3], n: usize| {
        let v = u32::from(b[0]) << 16 | u32::from(b[1]) << 8 | u32::from(b[2]);
        for k in 0..4 {
            out.push(if k <= n { DIGITS[(v >> (18 - 6 * k) & 63) as usize] as char } else { '=' });
        }
    };
    let (mut held, mut n) = ([0u8; 3], 0);
    for b in bytes {
        held[n] = b;
        n += 1;
        if n == 3 {
            group(held, 3);
            (held, n) = ([0; 3], 0);
        }
    }
    if n > 0 {
        group(held, n);
    }
}

/// `Number(text)`: what a text is as a number, NaN for one that is none.
fn js_number(text: &str) -> f64 {
    let t = text.trim();
    match t {
        "" => return 0.0,
        "Infinity" | "+Infinity" => return f64::INFINITY,
        "-Infinity" => return f64::NEG_INFINITY,
        _ => {}
    }
    for (prefix, radix) in [("0x", 16), ("0X", 16), ("0o", 8), ("0O", 8), ("0b", 2), ("0B", 2)] {
        if let Some(digits) = t.strip_prefix(prefix) {
            if digits.is_empty() || !digits.chars().all(|c| c.is_digit(radix)) {
                return f64::NAN;
            }
            return digits.chars().fold(0.0, |n, c| n * f64::from(radix) + f64::from(c.to_digit(radix).unwrap_or(0)));
        }
    }
    // (Rust reads "inf", "nan" and "infinity" as numbers too.)
    if t.bytes().all(|b| matches!(b, b'0'..=b'9' | b'+' | b'-' | b'.' | b'e' | b'E')) { t.parse().unwrap_or(f64::NAN) } else { f64::NAN }
}

/// `String(value)` of a number, as JSON.stringify writes a finite one.
pub(crate) fn js_string(v: f64) -> String {
    if v.is_nan() {
        return "NaN".into();
    }
    if v.is_infinite() {
        return if v > 0.0 { "Infinity" } else { "-Infinity" }.into();
    }
    if v == 0.0 {
        return "0".into();
    }
    // The shortest digits that read back as it, the even ones of two as near, and its power of ten.
    let shortest = format!("{:e}", v.abs());
    let digits = shortest.bytes().take_while(|b| *b != b'e').filter(|b| *b != b'.').count();
    let even = format!("{:.*e}", digits - 1, v.abs());
    let text = if even.parse() == Ok(v.abs()) { even } else { shortest };
    let (mantissa, exponent) = text.split_once('e').expect("{:e} writes an exponent");
    let digits: String = mantissa.chars().filter(|c| *c != '.').collect();
    let (k, n) = (digits.len() as i32, exponent.parse::<i32>().expect("a whole exponent") + 1);
    let body = if k <= n && n <= 21 {
        digits + &"0".repeat((n - k) as usize)
    } else if 0 < n && n <= 21 {
        format!("{}.{}", &digits[..n as usize], &digits[n as usize..])
    } else if -6 < n && n <= 0 {
        format!("0.{}{digits}", "0".repeat(-n as usize))
    } else {
        let sign = if n > 0 { '+' } else { '-' };
        let (first, rest) = digits.split_at(1);
        format!("{first}{}{rest}e{sign}{}", if rest.is_empty() { "" } else { "." }, (n - 1).abs())
    };
    if v < 0.0 { format!("-{body}") } else { body }
}

/// `String(value)` of a pose's version, as its error names it.
fn said(v: &Data) -> String {
    match v {
        Data::Null => "null".into(),
        Data::Bool(v) => v.to_string(),
        Data::Number(v) => js_string(*v),
        Data::Text(v) => v.clone(),
        Data::List(v) => v.iter().map(|v| if *v == Data::Null { String::new() } else { said(v) }).collect::<Vec<_>>().join(","),
        Data::F32(v) => v.iter().map(|v| js_string(f64::from(*v))).collect::<Vec<_>>().join(","),
        Data::U16(v) => v.iter().map(u16::to_string).collect::<Vec<_>>().join(","),
        Data::Record(_) => "[object Object]".into(),
    }
}

fn write(v: &Data, out: &mut String) {
    let quoted = |text: &str, out: &mut String| out.push_str(&Value::from(text).to_string());
    match v {
        Data::Null => out.push_str("null"),
        Data::Bool(v) => out.push_str(if *v { "true" } else { "false" }),
        // (What JSON has no word for.)
        Data::Number(v) if *v == 0.0 && v.is_sign_negative() => out.push_str("{\"number\":\"-0\"}"),
        Data::Number(v) if !v.is_finite() => {
            out.push_str("{\"number\":\"");
            out.push_str(&js_string(*v));
            out.push_str("\"}");
        }
        Data::Number(v) => out.push_str(&js_string(*v)),
        Data::Text(v) => quoted(v, out),
        Data::F32(v) => {
            out.push_str("{\"f32\":\"");
            base64(bytemuck::cast_slice::<f32, u8>(v).iter().copied(), out);
            out.push_str("\"}");
        }
        Data::U16(v) => {
            out.push_str("{\"u16\":\"");
            base64(bytemuck::cast_slice::<u16, u8>(v).iter().copied(), out);
            out.push_str("\"}");
        }
        Data::List(v) => {
            out.push('[');
            for (i, v) in v.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write(v, out);
            }
            out.push(']');
        }
        Data::Record(v) => {
            out.push('{');
            for (i, (key, v)) in v.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                quoted(key, out);
                out.push(':');
                write(v, out);
            }
            out.push('}');
        }
    }
}

fn blend(a: &Data, b: &Data, share: f64) -> Data {
    let nearer = if share < 0.5 { a } else { b };
    match (a, b) {
        (Data::Number(a), Data::Number(b)) if a == b => Data::Number(*a),
        (Data::Number(a), Data::Number(b)) => Data::Number(between(*a, *b, share).unwrap_or(if share < 0.5 { *a } else { *b })),
        (Data::F32(from), Data::F32(to)) if from.len() == to.len() => Data::F32(
            from.iter()
                .zip(to)
                .map(|(a, b)| between(f64::from(*a), f64::from(*b), share).map_or(if share < 0.5 { *a } else { *b }, |v| v as f32))
                .collect(),
        ),
        (Data::List(from), Data::List(to)) if from.len() == to.len() => Data::List(from.iter().zip(to).map(|(a, b)| blend(a, b, share)).collect()),
        (Data::Record(from), Data::Record(to)) => {
            // A hidden layer is wherever it was when last seen.
            if from.contains_key("opacity") && from.contains_key("vertices") && hidden(from.get("opacity")) != hidden(to.get("opacity")) {
                return nearer.clone();
            }
            // An arm on its way between two gestures is in one picture or the other.
            if from.contains_key("gesture") && from.get("gesture") != to.get("gesture") {
                return nearer.clone();
            }
            let Data::Record(keys) = nearer else { return nearer.clone() };
            Data::Record(
                keys.iter()
                    .map(|(key, value)| {
                        let value = match (from.get(key), to.get(key)) {
                            (Some(a), Some(b)) => blend(a, b, share),
                            _ => value.clone(),
                        };
                        (key.clone(), value)
                    })
                    .collect(),
            )
        }
        _ => nearer.clone(),
    }
}

/// `share` of the way between two finite numbers.
fn between(a: f64, b: f64, share: f64) -> Option<f64> {
    (a.is_finite() && b.is_finite()).then_some(a + (b - a) * share)
}

fn hidden(opacity: Option<&Data>) -> bool {
    match opacity {
        Some(Data::Number(v)) => *v < HIDDEN,
        Some(Data::Null | Data::Bool(false)) => true,
        _ => false,
    }
}
