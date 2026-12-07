//! Her face and head as the Mac's player drives them (`RigDriver`): one number per channel,
//! with the same names, rests and ranges, so a directive reads the same on both.

use std::ops::{Index, IndexMut};

macro_rules! keys {
    ($($key:ident = $rest:expr, $min:expr, $max:expr;)*) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        #[allow(non_camel_case_types)]
        pub enum Key { $($key),* }

        impl Key {
            pub const ALL: &'static [Key] = &[$(Key::$key),*];
            pub fn rest(self) -> f32 { match self { $(Key::$key => $rest),* } }
            pub fn range(self) -> (f32, f32) { match self { $(Key::$key => ($min, $max)),* } }
        }
    };
}

keys! {
    eyeOpenL = 1.0, 0.0, 1.0;
    eyeOpenR = 1.0, 0.0, 1.0;
    eyeSmile = 0.0, 0.0, 1.0;
    eyeWide = 0.0, 0.0, 1.0;
    irisScale = 1.0, 0.5, 1.3;
    eyeX = 0.0, -1.0, 1.0;
    eyeY = 0.0, -1.0, 1.0;
    brow = 0.0, -1.0, 1.0;
    browAngL = 0.0, -1.0, 1.0;
    browAngR = 0.0, -1.0, 1.0;
    browAngSym = 0.0, -1.0, 1.0;
    mouthOpen = 0.0, 0.0, 1.0;
    mouthWide = 0.0, 0.0, 1.0;
    mouthRound = 0.0, 0.0, 1.0;
    mouthNarrow = 0.0, 0.0, 1.0;
    mouthSeal = 0.0, 0.0, 1.0;
    mouthForm = 0.0, -1.0, 1.0;
    mouthCY = 0.0, -1.0, 1.0;
    mouthCAng = 0.0, -1.0, 1.0;
    mouthScale = 1.0, 0.5, 1.5;
    eyeDizzy = 0.0, 0.0, 1.0;
    eyeSqueeze = 0.0, 0.0, 1.0;
    eyeCry = 0.0, 0.0, 1.0;
    anger = 0.0, 0.0, 1.0;
    speechless = 0.0, 0.0, 1.0;
    maniac = 0.0, 0.0, 1.0;
    silly = 0.0, 0.0, 1.0;
    lovestruck = 0.0, 0.0, 1.0;
    accentNotes = 0.0, 0.0, 1.0;
    accentQuestion = 0.0, 0.0, 1.0;
    accentSleep = 0.0, 0.0, 1.0;
    accentSparkle = 0.0, 0.0, 1.0;
    accentBlush = 0.0, 0.0, 1.0;
    angleX = 0.0, -1.0, 1.0;
    angleY = 0.0, -1.0, 1.0;
    angleZ = 0.0, -1.0, 1.0;
    bodyLift = 0.0, -1.0, 1.0;
    body = 0.0, -1.0, 1.0;
    armY = 0.0, -1.0, 1.0;
    // The rest of the Mac's channels (`RigDriver`): her torso's own turn and pitch, how much her
    // body follows her head's turn, her arms' place and each arm's raise and swing, her hair's
    // and chest's secondary motion, how her mouth and eyes ease, and her eyes' and mouth's
    // shape as drawn.
    bodyPitch = 0.0, -1.0, 1.0;
    bodyYaw = 1.0, 0.0, 1.0;
    torsoTurn = 0.0, -1.0, 1.0;
    armPos = 0.0, -1.0, 1.0;
    armRaiseL = 0.0, -1.0, 1.0;
    armRaiseR = 0.0, -1.0, 1.0;
    armSwingL = 0.0, -1.0, 1.0;
    armSwingR = 0.0, -1.0, 1.0;
    physAmp = 0.5, 0.0, 3.0;
    soft = 2.0, 0.0, 3.0;
    fhAmp = 1.0, 0.0, 3.0;
    fhSoft = 0.4, 0.0, 2.0;
    bangL = 0.0, -1.0, 1.0;
    bangC = 0.0, -1.0, 1.0;
    bangR = 0.0, -1.0, 1.0;
    bust = 2.5, 0.0, 4.0;
    bustY = 1.0, -3.0, 3.0;
    mouthEase = 0.45, 0.0, 1.0;
    eyeEase = 0.3, 0.0, 1.0;
    eyeCY = 0.0, -1.0, 1.0;
    eyeCAng = 0.0, -1.0, 1.0;
    eyeScaleL = 1.0, 0.5, 1.5;
    eyeScaleR = 1.0, 0.5, 1.5;
    // Her drawn gesture arms, one per side of the picture (`armVariants`): above 0.5 raises it.
    handWaveL = 0.0, 0.0, 1.0;
    handPointL = 0.0, 0.0, 1.0;
    handChestL = 0.0, 0.0, 1.0;
    handChinL = 0.0, 0.0, 1.0;
    handWaveR = 0.0, 0.0, 1.0;
    handPointR = 0.0, 0.0, 1.0;
    handChestR = 0.0, 0.0, 1.0;
    handChinR = 0.0, 0.0, 1.0;
}

#[derive(Debug, Clone, PartialEq)]
pub struct Driver([f32; Key::ALL.len()]);

impl Default for Driver {
    fn default() -> Self {
        let mut values = [0.0; Key::ALL.len()];
        for key in Key::ALL {
            values[*key as usize] = key.rest();
        }
        Driver(values)
    }
}

impl Index<Key> for Driver {
    type Output = f32;
    fn index(&self, key: Key) -> &f32 {
        &self.0[key as usize]
    }
}

impl IndexMut<Key> for Driver {
    fn index_mut(&mut self, key: Key) -> &mut f32 {
        &mut self.0[key as usize]
    }
}

/// Where an offset on her pose comes from, in the order they go into it
/// (`RigDriverComposition.composedPose`): her looks, her clips, her thinking, her breath, her
/// cues, her sticker faces and her voice's beats, then her cues' and beats' extra head and brow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Ambient,
    Random,
    Thinking,
    Breath,
    Performance,
    Stylized,
    CoSpeech,
    PerformanceLift,
    CoSpeechLift,
}

/// What moves her head, body, arms, gaze and brow this frame, gathered from every source before
/// it goes onto her once (`RigDriverComposition.composedPose`'s scratch, `RigPoseKey`): what one
/// source brings adds up, and each source's goes on after the last's eased toward the end of
/// its range (`accumulate`).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct PoseSum([[f32; 9]; 9]);

impl PoseSum {
    const KEYS: [Key; 9] = [Key::angleX, Key::angleY, Key::angleZ, Key::body, Key::armY, Key::armPos, Key::eyeX, Key::eyeY, Key::brow];

    /// Adds `value` from `source` on `key` if it is one of her pose's; false for any other.
    pub fn add(&mut self, source: Source, key: Key, value: f32) -> bool {
        let Some(i) = Self::KEYS.iter().position(|k| *k == key) else { return false };
        if value.is_finite() {
            self.0[source as usize][i] += value;
        }
        true
    }

    /// Every source's offset on `key`, one after another; none off her pose.
    pub fn get(&self, key: Key) -> f32 {
        Self::KEYS.iter().position(|k| *k == key).map_or(0.0, |i| self.0.iter().fold(0.0, |sum, layer| mix(sum, layer[i], -1.0, 1.0, 0.0)))
    }

    /// The whole offset onto `target`, once.
    pub fn onto(&self, target: &mut Driver) {
        for key in Self::KEYS {
            target.mix(key, self.get(key));
        }
    }
}

impl Driver {
    /// Adds `offset` to `key` the way the Mac mixes (`RigDriverMath.mix`): back toward neutral
    /// freely, then linearly to 80% of the way to the bound, then ever more softly.
    pub fn mix(&mut self, key: Key, offset: f32) {
        let (min, max) = key.range();
        let neutral = match key {
            Key::irisScale | Key::mouthScale => 1.0,
            Key::bust => 2.5,
            _ => 0.0,
        };
        self[key] = mix(self[key], offset, min, max, neutral);
    }

    /// An eye opening further only does so once it is a little open (`RigDriverMath.eyeOpen`).
    pub fn open_eyes(&mut self, offset: f32) {
        for key in [Key::eyeOpenL, Key::eyeOpenR] {
            let base = self[key].clamp(0.0, 1.0);
            let t = (base / 0.12).clamp(0.0, 1.0);
            let influence = if offset > 0.0 { t * t * t * (t * (t * 6.0 - 15.0) + 10.0) } else { 1.0 };
            self[key] = (base + offset * influence).clamp(0.0, 1.0);
        }
    }
}

pub fn mix(base: f32, offset: f32, min: f32, max: f32, neutral: f32) -> f32 {
    let base = if base.is_finite() { base.clamp(min, max) } else { neutral };
    if offset == 0.0 || !offset.is_finite() {
        return base;
    }
    let direction = offset.signum();
    let boundary = if direction > 0.0 { max } else { min };
    let span = (boundary - neutral).abs();
    if span <= 0.0 {
        return base;
    }
    let (mut result, mut remaining) = (base, offset.abs());
    let inward = direction * (neutral - result);
    if inward > 0.0 {
        let step = remaining.min(inward);
        result += direction * step;
        remaining -= step;
    }
    let soft_start = neutral + direction * span * 0.8;
    let linear = direction * (soft_start - result);
    if remaining > 0.0 && linear > 0.0 {
        let step = remaining.min(linear);
        result += direction * step;
        remaining -= step;
    }
    let headroom = (direction * (boundary - result)).max(0.0);
    if remaining > 0.0 && headroom > 0.0 {
        result += direction * remaining * headroom / (remaining + headroom);
    }
    result.clamp(min, max)
}
