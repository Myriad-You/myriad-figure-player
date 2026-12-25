//! A rig package: its manifest and its atlas. What the player draws is the manifest's
//! `anime25dPlayback` (Anime2.5DRig v7, v8 and v9, docs/format.md), as the Mac's `RigPreviewAsset`
//! reads it.

use std::collections::HashMap;
use std::fmt;

use serde::Deserialize;
use serde_json::value::RawValue;

/// The largest manifest the player reads.
pub const MANIFEST_MAX_BYTES: usize = 32 * 1024 * 1024;
/// The largest atlas PNG the player reads.
pub const ATLAS_MAX_BYTES: usize = 128 * 1024 * 1024;
/// Upstream's atlas compiler never writes a side over this (`anime25dAtlasCompiler.ts`).
pub const ATLAS_MAX_SIDE: u32 = 8192;
/// How wide or tall a canvas may be (`MAX_PLAYBACK_EDGE`); it is at least 1 either way.
const CANVAS_MAX_SIDE: f64 = 8192.0;
const LAYERS_MAX: usize = 512;
/// Mipmap levels below the full atlas: the atlas keeps an 8 px gutter, so two levels stay inside it.
const MIP_LEVELS: u32 = 3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RigError(pub &'static str);

impl fmt::Display for RigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

impl std::error::Error for RigError {}

/// `json` as a `T`, or none of another type (or of a number too large for one): as if it were not written.
pub(crate) fn loose<'a, T: Deserialize<'a>>(json: &'a RawValue) -> Option<T> {
    serde_json::from_str(json.get()).ok()
}

/// An object's fields by name, the last of two with one name, as the web has them; none of anything else.
pub(crate) fn loose_fields(json: &RawValue) -> Option<HashMap<String, &RawValue>> {
    loose(json)
}

/// A manifest's fields, each still to be read: one that is of no use to its reader, or cannot be read, keeps none of the
/// others from being.
pub(crate) fn manifest_fields(manifest: &[u8]) -> Option<HashMap<String, &RawValue>> {
    serde_json::from_slice(manifest).ok()
}

#[derive(Debug, Clone, Copy, Deserialize, PartialEq)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

#[derive(Debug, Clone, Copy, Deserialize, PartialEq)]
pub struct Size {
    pub width: f32,
    pub height: f32,
}

#[derive(Debug, Clone, Copy, Deserialize, PartialEq)]
pub struct Span {
    pub x0: f32,
    pub x1: f32,
    pub y0: f32,
    pub y1: f32,
    #[serde(default)]
    pub cx: Option<f32>,
    #[serde(default)]
    pub cy: Option<f32>,
}

impl Span {
    pub fn center(&self) -> (f32, f32) {
        (self.cx.unwrap_or((self.x0 + self.x1) / 2.0), self.cy.unwrap_or((self.y0 + self.y1) / 2.0))
    }

    pub fn height(&self) -> f32 {
        (self.y1 - self.y0).max(0.0)
    }
}

/// An eye: its box, its iris centre and the line the lids close on.
#[derive(Debug, Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct EyeAnchor {
    pub x0: f32,
    pub x1: f32,
    pub y0: f32,
    pub y1: f32,
    pub icx: f32,
    pub icy: f32,
    pub close_y: f32,
}

#[derive(Debug, Clone, Copy, Deserialize, PartialEq)]
pub struct Region {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// The anchors the idle motion pivots on (`RigPlaybackDocument.Anchors`).
#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Anchors {
    pub body_pivot: Point,
    pub neck_pivot: Point,
    pub neck_bottom: f32,
    #[serde(default)]
    pub neck_top: Option<f32>,
    pub face: Span,
    #[serde(default)]
    pub mouth: Option<Span>,
    #[serde(default, rename = "eyeL")]
    pub eye_l: Option<EyeAnchor>,
    #[serde(default, rename = "eyeR")]
    pub eye_r: Option<EyeAnchor>,
    /// Pixels per unit of the face's own motion.
    #[serde(default = "one")]
    pub face_scale: f32,
    /// Only a full figure stands on the ground.
    #[serde(default)]
    pub ground_y: Option<f32>,
    /// Her joints as the import's pose estimate found them (`skeleton.joints`).
    #[serde(default, deserialize_with = "lenient_skeleton")]
    pub skeleton: Option<Skeleton>,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct Skeleton {
    pub joints: HashMap<String, Point>,
}

fn lenient_skeleton<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Option<Skeleton>, D::Error> {
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(serde_json::from_value::<Skeleton>(value).ok().filter(|s| s.joints.values().all(|p| p.x.is_finite() && p.y.is_finite())))
}

fn one() -> f32 {
    1.0
}

/// A layer's `z` where none is given, until `Playback::read` has numbered it: no number JSON has.
fn unplaced() -> f32 {
    f32::NAN
}

impl Anchors {
    /// A joint the import found, by its name (`hipL`, `kneeR`, …), in canvas pixels.
    pub fn joint(&self, name: &str) -> Option<[f32; 2]> {
        self.skeleton.as_ref()?.joints.get(name).map(|p| [p.x, p.y])
    }

    pub fn eye(&self, side: Side) -> Option<&EyeAnchor> {
        match side {
            Side::Left => self.eye_l.as_ref(),
            Side::Right => self.eye_r.as_ref(),
        }
    }
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct Layer {
    pub name: String,
    pub role: String,
    /// `head` moves with her head; anything else with her body.
    #[serde(default)]
    pub group: Option<String>,
    /// How far in front of the face plane, 1 on it: what is nearer sways more as she turns.
    #[serde(default = "one")]
    pub depth: f32,
    #[serde(default)]
    pub side: Option<String>,
    /// The variant this layer belongs to (`eyeOpen`, `mouthClose`, …); none for a layer always shown.
    #[serde(default)]
    pub fade: Option<String>,
    #[serde(default)]
    pub phys: Option<String>,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    /// Where it lies, and its width and height, as the package gives them (in doubles), before they were kept in `x`,
    /// `y`, `w` and `h`.
    #[serde(skip)]
    pub(crate) exact: [f64; 4],
    /// Where in the atlas likewise, before it was kept in `atlas`: shares of the atlas as the package gives it. A piece
    /// cut out at load (`split`): where it was drawn in its host.
    #[serde(skip)]
    pub(crate) exact_atlas: [f64; 4],
    /// One of a pair split out of a head accessory drawn either side (`splitPairedHeadAccessory`):
    /// the layer it came from, and the share of its width it starts and ends at.
    #[serde(skip)]
    pub(crate) halved: Option<(String, f64, f64)>,
    /// Drawing order; the hair's sway takes its phase from it. One the package gives none is its place among its layers
    /// (`source.z ?? index`).
    #[serde(default = "unplaced")]
    pub z: f32,
    /// Where in the atlas, normalized.
    pub atlas: Region,
    /// Her hair's locks, each hanging from its root.
    #[serde(default)]
    pub strands: Vec<Strand>,
    /// The tails a layer of rear hair is tied in, which a turn of her head bends besides (`hair_tails`).
    #[serde(default, deserialize_with = "given_records")]
    pub tails: Option<Vec<Tail>>,
    /// A hanging piece cut out at load from the layer it was drawn into; never read from a package.
    #[serde(skip)]
    pub cut: Option<Cut>,
    /// Which layer it is while her layers are cut, sorted and split at load, by which it reads its own pixels
    /// (`readBindingPixels` keeps them by the layer itself; a name need not be unique, format §5.3): its place as the
    /// package lists her layers, and the next ones on for each piece cut out and each half split off.
    #[serde(skip)]
    pub(crate) id: usize,
    /// Made up at import, not drawn (a speaking mouth made from the shut one).
    #[serde(default)]
    pub synthetic: Option<bool>,
    /// A gesture arm drawn by the image model (`armVariant`, role `arm-variant`): hidden until she
    /// raises it. One that does not read is none, and the layer stays hidden.
    #[serde(default, rename = "armVariant", deserialize_with = "lenient_variant")]
    pub arm_variant: Option<ArmVariant>,
    /// What a piece worn or held is worn on (`mount`, docs/format.md §5.3.7): a part of her body
    /// (`front-hair`, `ears@l`, `torso`, …) or a piece, which it follows instead of taking its
    /// role's turn keys. Anything but a string is none.
    #[serde(default, deserialize_with = "lenient_string")]
    pub mount: Option<String>,
    /// Version 9: the piece the layer is of (`piece`, docs/format.md §5.14.2); none, its role's
    /// class. Anything but a string is none; not read in versions 7 and 8, which carry it apart.
    #[serde(default, deserialize_with = "lenient_string")]
    pub piece: Option<String>,
    /// The piece whose own turn key it takes, where its piece follows its own key (`ownPieceKey`,
    /// §5.14.5); set at load (`pieces::play`), never read from a package.
    #[serde(skip)]
    pub own_key: Option<String>,
    /// What the package says of it, every field, while she is read: what a pose's `figure` is told by (`pose_key`).
    #[serde(skip)]
    pub(crate) said: Option<std::sync::Arc<serde_json::Map<String, serde_json::Value>>>,
}

fn lenient_string<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Option<String>, D::Error> {
    Ok(serde_json::Value::deserialize(deserializer)?.as_str().map(str::to_owned))
}

/// A gesture arm (`Anime25DArmVariant`): the gesture it draws, how it rises in (`whole`, or
/// `shoulder`: staying on its shoulder, lifting most at the hand), and its arm as a 3D model,
/// measured at import (`Anime25DArmModel`), kept as it came until it is bound.
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct ArmVariant {
    pub gesture: String,
    #[serde(default)]
    pub lift: Option<String>,
    #[serde(default)]
    pub model: Option<serde_json::Value>,
    /// Where the gesture holds the hand off where it is drawn (`Anime25DArmHeld`), kept as it came.
    #[serde(default)]
    pub held: Option<serde_json::Value>,
}

fn lenient_variant<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Option<ArmVariant>, D::Error> {
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(serde_json::from_value(value).ok())
}

/// Where a cut-out piece hangs from (`cutFrom`): its host's name and, in canvas pixels, its cut.
#[derive(Debug, Clone, PartialEq)]
pub struct Cut {
    pub from: String,
    pub anchor: [f32; 2],
}

/// One lock of a hair layer (`RigHairPhysics.Strand`).
#[derive(Debug, Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Strand {
    pub x: f64,
    pub root_y: f64,
    pub tip_y: f64,
}

/// Hair tied in a tail, in canvas pixels: where it is tied, where the middle of its end hangs, and how wide it is at its
/// widest (docs/format.md §5.3.8).
#[derive(Debug, Clone, Copy, Deserialize, PartialEq)]
pub struct Tail {
    pub tie: [f64; 2],
    pub tip: [f64; 2],
    pub width: f64,
}

impl Tail {
    /// The most tails a layer has.
    const MOST: usize = 8;
    /// The shortest and the narrowest a tail is, canvas pixels.
    const LEAST: f64 = 1.0;

    fn valid(&self) -> bool {
        self.tie.iter().chain(&self.tip).chain([&self.width]).all(|v| v.abs() <= 16384.0) && self.has_size()
    }

    /// From its tie to its tip.
    pub(crate) fn long(&self) -> f64 {
        let (x, y) = (self.tip[0] - self.tie[0], self.tip[1] - self.tie[1]);
        (x * x + y * y).sqrt()
    }

    pub(crate) fn has_size(&self) -> bool {
        self.long() >= Self::LEAST && self.width >= Self::LEAST
    }
}

/// What a layer is to the eye mask: an eye white or an iris (`renderKind`) with a side (`eyeMaskChannel`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Eye {
    None,
    White(Side),
    Iris(Side),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

impl Layer {
    /// Its width and height to cut its grid by, as the Mac reads them (in doubles: a width a hair
    /// under 14 is not 14), unless it has been resized since it was read.
    pub(crate) fn size(&self) -> [f64; 2] {
        let [_, _, w, h] = self.exact;
        if w as f32 == self.w && h as f32 == self.h { [w, h] } else { [self.w as f64, self.h as f64] }
    }

    /// Where it lies and its size, `[x, y, w, h]`, as the web reads them (in doubles), unless it has been moved or
    /// resized since it was read.
    pub(crate) fn rect(&self) -> [f64; 4] {
        let kept = [self.x, self.y, self.w, self.h];
        if self.exact.map(|v| v as f32) == kept { self.exact } else { kept.map(f64::from) }
    }

    /// Where its drawing ends, down the canvas.
    pub(crate) fn bottom(&self) -> f64 {
        let [_, y, _, h] = self.rect();
        y + h
    }

    /// The middle of its rectangle.
    pub(crate) fn middle(&self) -> [f64; 2] {
        let [x, y, w, h] = self.rect();
        [x + w / 2.0, y + h / 2.0]
    }

    /// Whether its rectangle and `other`'s overlap.
    pub(crate) fn overlaps(&self, other: &Layer) -> bool {
        let ([ax, ay, aw, ah], [bx, by, bw, bh]) = (self.rect(), other.rect());
        ax < bx + bw && ax + aw > bx && ay < by + bh && ay + ah > by
    }

    /// Its region as read, in shares of the atlas `height` rows high it is in now, if it is still where it was read;
    /// `read` is how high the atlas was read (rows have been laid below it since, `split`, `mouth::reserve`, and every
    /// region moved up to make room, in singles: what was read and what is kept may part by an ulp or so of a single,
    /// a region moved elsewhere much further).
    fn region_as_read(&self, height: usize, read: Option<usize>) -> Option<[f64; 4]> {
        let s = read.map_or(1.0, |read| read as f64 / height as f64);
        let e = self.exact_atlas;
        let now = [e[0], e[1] * s, e[2], e[3] * s];
        let a = &self.atlas;
        let kept = [a.x, a.y, a.w, a.h];
        (0..4).all(|k| (now[k] - kept[k] as f64).abs() <= 1e-6).then_some(now)
    }

    /// Where in the atlas it is now (`height` rows high, `read` as read), `[x, y, w, h]` in shares of it: as the web
    /// reads it (in doubles), unless it has been moved since it was read.
    pub(crate) fn atlas_rect(&self, height: usize, read: Option<usize>) -> [f64; 4] {
        let a = &self.atlas;
        self.region_as_read(height, read).unwrap_or([a.x, a.y, a.w, a.h].map(f64::from))
    }

    /// Where it is in the atlas on the GPU (`height` rows high, `read` as read, `rows` of them on the GPU), `[x, y, w, h]`
    /// in shares of the rows there, in doubles: as the package gives it (the web's), in shares of the rows read, if it is
    /// still where it was read; else where it is kept, in shares of all of them; either taken to the GPU's rows, which
    /// leaves it as it is when they are the same rows.
    pub(crate) fn uv_rect(&self, height: usize, read: Option<usize>, rows: usize) -> [f64; 4] {
        let a = &self.atlas;
        let (rect, of) = match self.region_as_read(height, read) {
            Some(_) => (self.exact_atlas, read.unwrap_or(height).min(height)),
            None => ([a.x, a.y, a.w, a.h].map(f64::from), height),
        };
        let s = of as f64 / rows.max(1) as f64;
        [rect[0], rect[1] * s, rect[2], rect[3] * s]
    }

    /// How many rows the picture the web draws it from has: the atlas as read (its top rows), if it is still where it
    /// was read; otherwise the atlas as it is now, `height`.
    pub(crate) fn atlas_rows(&self, height: usize, read: Option<usize>) -> usize {
        match self.region_as_read(height, read) {
            Some(_) => read.unwrap_or(height).min(height),
            None => height,
        }
    }

    /// The same in the atlas's pixels (`width` × `height`): a region as read is its shares of the atlas as read, as the
    /// web's are of the picture it has.
    pub(crate) fn atlas_pixels(&self, width: usize, height: usize, read: Option<usize>) -> [f64; 4] {
        let (w, h) = (width as f64, read.unwrap_or(height) as f64);
        match self.region_as_read(height, read) {
            Some(_) => {
                let e = self.exact_atlas;
                [e[0] * w, e[1] * h, e[2] * w, e[3] * h]
            }
            None => {
                let (a, h) = (&self.atlas, height as f64);
                [a.x as f64 * w, a.y as f64 * h, a.w as f64 * w, a.h as f64 * h]
            }
        }
    }

    pub fn side(&self) -> Option<Side> {
        match self.side.as_deref() {
            Some("L") => Some(Side::Left),
            Some("R") => Some(Side::Right),
            _ => None,
        }
    }

    pub fn eye(&self) -> Eye {
        let (white, iris) = (self.white(), self.iris());
        match (self.side(), white, iris) {
            (Some(side), true, _) => Eye::White(side),
            (Some(side), _, true) => Eye::Iris(side),
            _ => Eye::None,
        }
    }

    /// `renderKind` `eyewhite`.
    pub(crate) fn white(&self) -> bool {
        self.name.starts_with("eyewhite") || self.role == "eye-silly-white"
    }

    /// `renderKind` `iris`.
    pub(crate) fn iris(&self) -> bool {
        self.name.starts_with("irides") || self.role == "iris-silly" || self.role == "lovestruck-heart"
    }

    /// Drawn as an ordinary picture (`anime25DRenderKind` is `ordinary`): not her neck, nor an eye white or an iris,
    /// with a side or without.
    pub(crate) fn ordinary(&self) -> bool {
        self.role != "neck" && !self.white() && !self.iris()
    }

    pub fn head(&self) -> bool {
        self.group.as_deref() == Some("head")
    }

    /// An iris without a side has no mask to be clipped by, so it is not drawn.
    pub fn drawable(&self) -> bool {
        !self.iris() || self.side().is_some()
    }
}

/// `anime25dPlayback`, the part of the manifest the player draws. Of version 7 (`kind`
/// `anime-2.5d-rig`, the reference project credited by `engine`) or of version 8 or 9 (`kind`
/// `myriad-figure`, credited by `credits`), as the figure package format has them
/// (myriad-figure-player `docs/format.md` §3, §4): the rest is the same in all but for the axes
/// of pose corrections, renamed in 8 (§6.3), which are read here by their names of 7, and the
/// pieces version 9 adds (§5.14), played as §5.14.5 says (`crate::pieces`).
#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Playback {
    pub kind: String,
    /// A whole number, however it is written (`8`, `8.0`); anything else is no version (§3.1).
    #[serde(deserialize_with = "whole_version")]
    pub version: u32,
    /// Version 7's credit of the reference project; not part of version 8.
    #[serde(default)]
    pub engine: String,
    /// Version 8's credits: one to sixteen works the package is made with.
    #[serde(default)]
    credits: Option<Vec<Credit>>,
    #[serde(deserialize_with = "record")]
    pub pixel_canvas: Size,
    pub anchors: Anchors,
    pub layers: Vec<Layer>,
    /// `figureStance`: a full figure stands on its soles (the default) or, `"float"`, floats with
    /// its legs hanging.
    #[serde(default)]
    figure_stance: Option<serde_json::Value>,
    /// The ball her head and hair turn on (`RigShellProfile`). Every package of versions 7 to 9 has one
    /// (types.ts, `isPlaybackContent`): one that has none, or null, reads as version 0, which `check` refuses once
    /// it has found the package of a version it plays (one of an older version is refused as that).
    #[serde(default, deserialize_with = "null_as_default")]
    pub shell_profile: ShellProfile,
    /// Her head's turn as drawn at the full turn either way, by part family (`RigTurnKeyforms`).
    #[serde(default)]
    pub turn_keyforms: Option<HashMap<String, TurnKey>>,
    /// A standing figure's body turn as drawn, by part family (`RigBodyTurnKeyforms`); ones that do
    /// not read are left out.
    #[serde(default, deserialize_with = "lenient_keys")]
    pub body_turn_keyforms: Option<HashMap<String, TurnKey>>,
    /// How her drawn mouths are measured, and bridged as one hands over to another (`RigMouthProfile`). Every package
    /// has one: one that has none, or null, is refused by `check`, which says first that a package is of an older version.
    #[serde(default, deserialize_with = "optional_record")]
    pub mouth_profile: Option<MouthProfile>,
    /// The parts that move on their own, as the import's vision inventory named them
    /// (`PartProfile`); one that does not read is left out rather than failing her.
    #[serde(default, deserialize_with = "lenient")]
    pub part_profile: Option<PartProfile>,
    /// Her chest under her top (`RigChestProfile`). Every package has one; one that has none is read without, but one
    /// that does not read is no package (types.ts, `isAnime25DChestProfile`).
    #[serde(default)]
    pub chest_profile: Option<ChestProfile>,
    /// Version 9: the table of her pieces (§5.14.3), as far as the player reads it; one that does not
    /// read is none. Not read in versions 7 and 8.
    #[serde(default, deserialize_with = "lenient_pieces")]
    pub pieces: Option<crate::pieces::Table>,
    /// Her speaking mouth painted as it moves, when her rig's were made up (`RigContinuousMouth`);
    /// read at load, never from a package.
    #[serde(skip)]
    pub continuous_mouth: Option<crate::mouth::MouthSetup>,
    /// Her scalp redrawn over her face where her hair is proven to cover it (`RigCrownOcclusion`);
    /// read at load, never from a package.
    #[serde(skip)]
    pub crown: Option<crate::crown::Crown>,
    /// Her neck drawn over her open top, fading into its skin (`RigNeckSurface`); read at load.
    #[serde(skip)]
    pub neck: Option<crate::neck::Neck>,
    /// Each front collar's contact with her neck, by layer (`RigCollarContact`); read at load.
    #[serde(skip)]
    pub collar_contacts: Vec<(usize, crate::collar::Contact)>,
    /// Her bare arms lying on her top's shoulders (`RigShoulder.contactWeights`); read at load.
    #[serde(skip)]
    pub shoulders: Option<crate::shoulder::Shoulders>,
    /// Her accessories held rigid on what they are on (`RigAttachmentBindings`); read at load.
    #[serde(skip)]
    pub attachments: Vec<(usize, crate::attach::Held)>,
    /// Her hair and arms cut off by the canvas's bottom with her top (`RigCropBoundary`); read at
    /// load.
    #[serde(skip)]
    pub crops: Vec<usize>,
    /// How high her atlas is as the package gives it, before rows were laid below it; read with it.
    #[serde(skip)]
    pub(crate) atlas_read_height: Option<usize>,
    /// How opaque her atlas is as the package gives it, by which she is touched (`touchAtlas`).
    #[serde(skip)]
    pub(crate) atlas_alpha: Option<AtlasAlpha>,
    /// How high her atlas is once rows have been laid below it, and how many of its rows are put on the GPU
    /// (`render::upload_rows`): what her mesh's places in the atlas are shares of (`uv_rect`). Set with her atlas.
    #[serde(skip)]
    pub(crate) atlas_rows: Option<(usize, usize)>,
    /// Her atlas as the package gives it, nothing patched into it or laid below it, for her modelled arms to be taken
    /// from (`Arm3DSide.bindSteps` reads the image); kept only if she has one.
    #[serde(skip)]
    pub(crate) atlas_as_read: Option<AtlasAsRead>,
    /// Her layers as a pose's `figure` tells them, once she is read (`pose_key::tell`).
    #[serde(skip)]
    pub(crate) told: Option<crate::pose_key::Told>,
    /// How much each point of her top goes with her chest, as her rig skins it (`buildChestWeightField`): read at
    /// load from the manifest's rig, for a chest not measured by vision.
    #[serde(skip)]
    pub(crate) chest_weights: Option<crate::chest::WeightField>,
    /// Her face's outline, which her head turns about (`headSilhouette`): read at load, from her face as the package
    /// draws it.
    #[serde(skip)]
    pub(crate) face_outline: Option<crate::turn::Silhouette>,
    /// Each row of her neck's drawing, where it is opaque across the canvas; read at load.
    #[serde(skip)]
    pub neck_spans: Vec<Option<(f64, f64)>>,
    /// A standing figure's limbs as her drawing has them, by layer (`figureColumns`); read at load.
    #[serde(skip)]
    pub(crate) limbs: Vec<(usize, crate::columns::Limb)>,
    /// How much of her twist and arm swing her clothes allow: the manifest's `outfitProfile`,
    /// beside the playback.
    #[serde(skip)]
    pub outfit: Option<crate::envelope::Outfit>,
    /// Version 10: how her layers are drawn beyond their array order (docs/format.md §5.15), by their names as the
    /// package says it, and by which of `layers` they are.
    #[serde(skip)]
    pub(crate) drawing_said: Option<std::sync::Arc<crate::drawing::Drawing<String>>>,
    #[serde(skip)]
    pub drawing: Option<std::sync::Arc<crate::drawing::Drawing<usize>>>,
    /// The package's parts beside the playback (`parts`), for what her rig can show.
    #[serde(skip)]
    pub parts: Vec<crate::capability::Part>,
    /// The highlights painted on her jewellery, by layer, that glint now and then
    /// (`crate::glint`); read at load.
    #[serde(skip)]
    pub glints: Vec<(usize, Vec<crate::glint::Spot>)>,
    /// Her garments meshed along their drawings, by layer (`crate::garment_mesh`); read at load, from their pixels.
    #[serde(skip)]
    pub garments: Vec<(usize, crate::garment_mesh::GarmentMesh)>,
    /// Her face's left and right edges (`anchors.face.x0`, `x1`) and her canvas's width as the package gives them (in
    /// doubles), before they were kept in `anchors` and `pixel_canvas`.
    #[serde(skip)]
    pub(crate) exact_widths: [f64; 3],
    /// Her canvas's height as the package gives it, likewise.
    #[serde(skip)]
    pub(crate) exact_height: f64,
    /// Her eyes' outer corners, left and right, `[x, y]` (`anchors.eyeL.x0`, `y0`, `eyeR.x1`, `y0`), likewise.
    #[serde(skip)]
    pub(crate) exact_eyes: [[f64; 2]; 2],
    /// Her face's middle across the canvas (`anchors.face.cx`), likewise.
    #[serde(skip)]
    pub(crate) exact_face_cx: f64,
    /// Her neck's pivot across the canvas (`anchors.neckPivot.x`), likewise.
    #[serde(skip)]
    pub(crate) exact_neck_x: f64,
}

fn lenient_keys<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Option<HashMap<String, TurnKey>>, D::Error> {
    let value = serde_json::Value::deserialize(deserializer)?;
    let Ok(keys) = serde_json::from_value::<HashMap<String, TurnKey>>(value) else { return Ok(None) };
    let keys: HashMap<String, TurnKey> = keys.into_iter().filter(|(_, k)| k.check()).collect();
    Ok((!keys.is_empty()).then_some(keys))
}

fn lenient_pieces<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Option<crate::pieces::Table>, D::Error> {
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(serde_json::from_value(value).ok())
}

/// Her chest as the import measured it (`RigChestProfile`), canvas pixels.
#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ChestProfile {
    #[serde(default = "chest_version", deserialize_with = "whole_version")]
    pub version: u32,
    #[serde(default = "yes")]
    pub enabled: bool,
    #[serde(default = "chest_source")]
    pub source: String,
    pub center_x: f64,
    pub center_y: f64,
    pub radius_x: f64,
    pub radius_y: f64,
    #[serde(default = "chest_visible")]
    pub visible_scale: f64,
    #[serde(default = "unit")]
    pub motion_scale: f64,
    #[serde(default = "unit")]
    pub frequency_scale: f64,
    #[serde(default = "chest_support")]
    pub support_scale: f64,
    #[serde(default = "chest_garment")]
    pub garment_motion_scale: f64,
    #[serde(default)]
    pub confidence: f64,
}

fn chest_version() -> u32 {
    2
}
fn yes() -> bool {
    true
}
fn chest_source() -> String {
    "geometry-fallback".into()
}
fn chest_visible() -> f64 {
    0.5
}
fn unit() -> f64 {
    1.0
}
fn chest_support() -> f64 {
    0.45
}
fn chest_garment() -> f64 {
    0.65
}

impl ChestProfile {
    /// `RigChestProfile.validate`.
    pub(crate) fn valid(&self, width: f64, height: f64) -> bool {
        let within = |v: f64, low: f64, high: f64| v.is_finite() && v >= low && v <= high;
        self.version == 2
            && matches!(self.source.as_str(), "ai-vision" | "geometry-fallback" | "gender-policy")
            && within(self.center_x, 0.0, width)
            && within(self.center_y, 0.0, height)
            && within(self.radius_x, 1.0, width / 2.0)
            && within(self.radius_y, 1.0, height / 2.0)
            && within(self.visible_scale, 0.0, 1.0)
            && within(self.motion_scale, 0.0, 1.25)
            && within(self.frequency_scale, 0.75, 1.25)
            && within(self.support_scale, 0.0, 1.0)
            && within(self.garment_motion_scale, 0.0, 1.0)
            && within(self.confidence, 0.0, 1.0)
    }
}

fn lenient<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Option<PartProfile>, D::Error> {
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(serde_json::from_value::<PartProfile>(value).ok().filter(|p| p.parts.iter().all(Part::valid)))
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct PartProfile {
    pub parts: Vec<Part>,
}

#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum PartMotion {
    Rigid,
    Sway,
    Dangle,
    Flutter,
}

/// One part: the layer it is drawn in (`separate` when that layer is the part alone), its box and
/// anchor in canvas pixels, how it moves, and how stiff (0 limp … 1 stiff) and heavy it is.
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct Part {
    pub name: String,
    #[serde(default)]
    pub layer: Option<String>,
    pub separate: bool,
    #[serde(rename = "box")]
    pub bounds: Vec<f32>,
    pub anchor: Vec<f32>,
    pub motion: PartMotion,
    /// What it is made of, as the inventory named it (`chiffon`, `satin`, `metal`, …): how a garment's piece of it
    /// swings (`piece_swing`). None given, none named.
    #[serde(default)]
    pub material: String,
    /// The bone its anchor rides on a figure (`hips`, `waist`, `thighL`, …; the chest otherwise).
    #[serde(default)]
    pub bone: Option<String>,
    pub stiffness: f32,
    pub weight: f32,
    /// The chains of joints it swings by, in place of those the player works out (`given_chains`).
    #[serde(default, deserialize_with = "given")]
    pub chains: Option<Vec<PartChain>>,
}

/// A chain of joints, from its root to its tip, in canvas pixels.
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct PartChain {
    pub joints: Vec<[f64; 2]>,
}

impl Part {
    pub(crate) fn valid(&self) -> bool {
        use crate::given_chains::{FARTHEST_JOINT, MAX_CHAIN_JOINTS, MAX_PART_CHAINS};
        let chained = self.chains.as_ref().is_none_or(|chains| {
            (1..=MAX_PART_CHAINS).contains(&chains.len()) && chains.iter().all(|c| (2..=MAX_CHAIN_JOINTS).contains(&c.joints.len()) && c.joints.iter().flatten().all(|v| v.abs() <= FARTHEST_JOINT))
        });
        if !chained {
            return false;
        }
        self.bounds.len() == 4 && self.anchor.len() == 2 && self.bounds.iter().chain(&self.anchor).chain([&self.stiffness, &self.weight]).all(|v| v.is_finite())
    }
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct MouthProfile {
    #[serde(deserialize_with = "whole_version")]
    pub version: u32,
    /// `alpha-contour` or `bounds-fallback`.
    pub source: String,
    /// Between each two of the six drawn mouths.
    #[serde(deserialize_with = "records")]
    pub bridges: Vec<MouthBridge>,
    /// Each drawn mouth's outline as its alpha measured it, by its material.
    #[serde(deserialize_with = "records")]
    pub silhouettes: Vec<MouthSilhouette>,
}

/// A drawn mouth's outline (`RigMouthProfile.Silhouette`), in canvas pixels; her jaw reads its height.
#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MouthSilhouette {
    pub material: String,
    pub center_x: f64,
    pub center_y: f64,
    pub width: f64,
    pub height: f64,
    pub left_corner_y: f64,
    pub right_corner_y: f64,
    pub fill_ratio: f64,
    pub aperture: f64,
}

/// Between two drawn mouths at an even balance: how much narrower, lower and shifted the mouth is
/// drawn, and how much of the open shapes is neutralized.
#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MouthBridge {
    pub first: String,
    pub second: String,
    pub width_scale: f64,
    pub height_scale: f64,
    pub neutralization: f64,
    pub center_offset_x: f64,
    pub center_offset_y: f64,
}

/// The six drawn mouths in the order her mouth's weights take them.
pub const MOUTHS: [&str; 6] = ["mouthClose", "mouthOpen", "mouthWide", "mouthRound", "mouthNarrow", "mouthManiac"];

/// Which of `MOUTHS` `material` is.
fn mouth_index(material: &str) -> Option<usize> {
    MOUTHS.iter().position(|m| *m == material)
}

impl MouthProfile {
    /// types.ts, `isAnime25DMouthProfile`: each of the six mouths once, and a bridge between each two of them once.
    pub(crate) fn valid(&self, width: f64, height: f64) -> bool {
        let within = |v: f64, low: f64, high: f64| v.is_finite() && v >= low && v <= high;
        let mut mouths = std::collections::HashSet::new();
        let mut pairs = std::collections::HashSet::new();
        self.version == 1
            && matches!(self.source.as_str(), "alpha-contour" | "bounds-fallback")
            && self.silhouettes.len() == 6
            && self.bridges.len() == 15
            && self.silhouettes.iter().all(|s| {
                mouth_index(&s.material).is_some_and(|m| mouths.insert(m))
                    && within(s.center_x, -width, width * 2.0)
                    && within(s.center_y, -height, height * 2.0)
                    && within(s.width, 0.25, width)
                    && within(s.height, 0.25, height)
                    && within(s.left_corner_y, -height, height * 2.0)
                    && within(s.right_corner_y, -height, height * 2.0)
                    && within(s.fill_ratio, 0.0, 1.0)
                    && within(s.aperture, 0.0, 4.0)
            })
            && self.bridges.iter().all(|b| {
                let pair = mouth_index(&b.first).zip(mouth_index(&b.second));
                pair.is_some_and(|(a, c)| a != c && pairs.insert((a.min(c), a.max(c))))
                    && within(b.width_scale, 0.75, 1.0)
                    && within(b.height_scale, 0.65, 1.0)
                    && within(b.neutralization, 0.0, 1.0)
                    && within(b.center_offset_x, -width / 4.0, width / 4.0)
                    && within(b.center_offset_y, -height / 4.0, height / 4.0)
            })
    }
}

/// The versions of a playback this player reads (`ANIME25D_PLAYBACK_VERSIONS_READ`).
pub const PLAYBACK_VERSIONS_READ: [u32; 4] = [7, 8, 9, 10];

impl Playback {
    /// Where `layer` is in her atlas on the GPU, in shares of its rows there, in doubles (`Layer::uv_rect`): what her
    /// mesh's places in it are (rounded once to singles, as the web's and the Mac's are) and the rectangles the shader
    /// reads them by. Before her atlas is set (`atlas_rows`): in shares of the atlas as it is (`atlas_rect` of it).
    pub(crate) fn uv_rect(&self, layer: usize) -> [f64; 4] {
        let l = &self.layers[layer];
        match self.atlas_rows {
            Some((height, rows)) => l.uv_rect(height, self.atlas_read_height, rows),
            None => l.uv_rect(1, None, 1),
        }
    }

    /// Finds the layers her `drawing` names among `layers` as they are now.
    fn bind_drawing(&mut self) {
        self.drawing = self.drawing_said.as_ref().map(|said| std::sync::Arc::new(said.bound(self)));
    }

    /// Whether her figure floats, its legs hanging, rather than standing (`figureStance`).
    pub(crate) fn floats(&self) -> bool {
        self.figure_stance.as_ref().and_then(|s| s.as_str()) == Some("float")
    }

    /// Whether any of her gesture arms carries a model (`crate::arm3d`).
    pub(crate) fn modelled_arms(&self) -> bool {
        self.layers.iter().any(|l| l.role == "arm-variant" && l.arm_variant.as_ref().is_some_and(|v| v.model.is_some()))
    }

    /// The bridges between each pair of drawn mouths, `[width, height, neutral, x, y]` by their
    /// `MOUTHS` indices. None once her profile has been taken from her or made unsound since she was read: her mouth is
    /// drawn without them.
    pub fn mouth_bridges(&self) -> Option<[[[f32; 5]; 6]; 6]> {
        let p = self.mouth_profile.as_ref().filter(|p| p.valid(self.canvas_width(), self.canvas_height()))?;
        let mut table = [[[0.0; 5]; 6]; 6];
        for (i, row) in table.iter_mut().enumerate() {
            row[i] = [1.0, 1.0, 0.0, 0.0, 0.0];
        }
        for b in &p.bridges {
            let (a, c) = (mouth_index(&b.first)?, mouth_index(&b.second)?);
            let value = [b.width_scale, b.height_scale, b.neutralization, b.center_offset_x, b.center_offset_y].map(|v| v as f32);
            table[a][c] = value;
            table[c][a] = value;
        }
        Some(table)
    }
}

#[derive(Debug, Clone, Copy, Default, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Ellipsoid {
    pub center_x: f64,
    pub center_y: f64,
    pub radius_x: f64,
    pub radius_y: f64,
    pub radius_z: f64,
}

#[derive(Debug, Clone, Copy, Deserialize, PartialEq)]
pub struct CurvePoint {
    pub v: f64,
    pub z: f64,
}

/// How far forward the face stands, down its middle.
#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FaceProfile {
    pub enabled: bool,
    pub start_y: f64,
    pub end_y: f64,
    pub points: Vec<CurvePoint>,
}

/// Where the front hair is held at the hairline.
#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct HairlinePin {
    pub enabled: bool,
    /// `rectangle` or `strand-roots` (types.ts, `isAnime25DShellProfile`). None, or null, reads as neither, which
    /// `check` refuses; anything but a string is no package.
    #[serde(default, deserialize_with = "null_as_default")]
    pub mode: String,
    pub center_x: f64,
    pub center_y: f64,
    pub half_width: f64,
    pub half_height: f64,
    pub feather: f64,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct HairShell {
    #[serde(flatten)]
    pub ellipsoid: Ellipsoid,
    pub front_gap: f64,
    pub front_bulge: f64,
    pub back_depth: f64,
    pub crown_round: f64,
    pub hairline_pin: HairlinePin,
}

/// `shellProfile` (`RigShellProfile`). Its `Default` is only what a package that gives none reads as, a shell
/// `check` refuses; not an empty shell to play.
#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ShellProfile {
    #[serde(deserialize_with = "whole_version")]
    pub version: u32,
    pub source: String,
    pub enabled: bool,
    pub blend: f64,
    pub head: Ellipsoid,
    pub hair: HairShell,
    pub face_profile: FaceProfile,
    /// The cylinder her torso turns on. types.ts (`isAnime25DShellProfile`) wants it, each field in range: a
    /// shell without it, or with one that does not read, is no package (its range, `ShellProfile::check`).
    pub torso: TorsoProfile,
    /// What a pose puts right of her head's shell, as the Mac's workbench authors it
    /// (`RigPoseCorrection`).
    #[serde(default)]
    pub pose_corrections: Option<Vec<PoseCorrection>>,
}

/// One corner of her pose (`at`: up to three of `angleX`, `angleY`, `eyeCloseL`, `eyeCloseR`,
/// `mouthOpen`, a head axis among them) and the brushes that correct her shell there, on one
/// of its surfaces (`RigPoseCorrection`).
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct PoseCorrection {
    pub surface: Surface,
    pub at: HashMap<String, f64>,
    pub patches: Vec<CorrectionPatch>,
}

/// What of her head's shell a correction lies on (`RigShellMode`).
#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Surface {
    Head,
    FrontHair,
    BackHair,
}

/// A round brush on her head's ellipsoid (centre and radii in its radii, from its centre) and
/// how far it moves what it covers, in its radii too (`RigPoseCorrection.Patch`).
#[derive(Debug, Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CorrectionPatch {
    pub x: f64,
    pub y: f64,
    pub radius_x: f64,
    pub radius_y: f64,
    pub dx: f64,
    pub dy: f64,
}

/// One work a package of version 8 is made with (format §4.2).
#[derive(Debug, Clone, Deserialize, PartialEq)]
struct Credit {
    name: String,
    #[serde(default, deserialize_with = "present")]
    url: Option<String>,
    #[serde(default, deserialize_with = "present")]
    license: Option<String>,
    #[serde(default, deserialize_with = "present")]
    copyright: Option<String>,
}

/// A field that may be left out but, written, is a string: `null` is refused (format §4.2).
fn present<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    String::deserialize(d).map(Some)
}

impl Credit {
    /// At most 512 UTF-16 code units each; a name with something in it besides white space and U+FEFF.
    fn valid(&self) -> bool {
        let short = |s: &str| s.encode_utf16().count() <= 512;
        short(&self.name)
            && self.name.chars().any(|c| !c.is_whitespace() && c != '\u{feff}')
            && [&self.url, &self.license, &self.copyright].into_iter().flatten().all(|s| short(s))
    }
}

/// A `T` read from a JSON object, and nothing else: serde reads an array of a struct's values in their order as it too,
/// which the web refuses.
struct Record<T>(T);

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Record<T> {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Fields<T>(std::marker::PhantomData<T>);
        impl<'de, T: Deserialize<'de>> serde::de::Visitor<'de> for Fields<T> {
            type Value = T;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("an object")
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(self, map: A) -> Result<T, A::Error> {
                T::deserialize(serde::de::value::MapAccessDeserializer::new(map))
            }
        }
        d.deserialize_map(Fields(std::marker::PhantomData)).map(Record)
    }
}

fn record<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(d: D) -> Result<T, D::Error> {
    Record::deserialize(d).map(|r| r.0)
}

/// A `Record`, none or null.
fn optional_record<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(d: D) -> Result<Option<T>, D::Error> {
    Ok(Option::<Record<T>>::deserialize(d)?.map(|r| r.0))
}

/// An array of `Record`s.
fn records<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(d: D) -> Result<Vec<T>, D::Error> {
    Ok(Vec::<Record<T>>::deserialize(d)?.into_iter().map(|r| r.0).collect())
}

/// `records` that may be left out, but not be null (`given`).
fn given_records<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(d: D) -> Result<Option<Vec<T>>, D::Error> {
    records(d).map(Some)
}

/// A version, of a package or a block in it: a JSON number that is a whole, non-negative number (format §3.1).
fn whole_version<'de, D: serde::Deserializer<'de>>(d: D) -> Result<u32, D::Error> {
    whole(f64::deserialize(d)?).ok_or_else(|| serde::de::Error::custom("no version"))
}

/// How many points a lattice has across, a whole number however it is written (`isLattice`).
fn whole_grid<'de, D: serde::Deserializer<'de>>(d: D) -> Result<usize, D::Error> {
    whole(f64::deserialize(d)?).map(|v| v as usize).ok_or_else(|| serde::de::Error::custom("no grid"))
}

pub(crate) fn whole(v: f64) -> Option<u32> {
    (v.is_finite() && v >= 0.0 && v.fract() == 0.0 && v <= u32::MAX as f64).then_some(v as u32)
}

/// The axes of a pose correction by their names in version 8, and in version 7 (format §6.3).
const CORRECTION_AXES_8: [(&str, &str); 5] =
    [("headYaw", "angleX"), ("headPitch", "angleY"), ("lidCloseL", "eyeCloseL"), ("lidCloseR", "eyeCloseR"), ("jaw", "mouthOpen")];

/// `RigPoseCorrection.Axis`, in binding order.
pub(crate) const CORRECTION_AXES: [&str; 5] = ["angleX", "angleY", "eyeCloseL", "eyeCloseR", "mouthOpen"];

/// `RigPoseCorrection.validate`: at most 16 corners, each told apart by its surface and the signs
/// of its axes, with every value in range.
fn corrections_valid(corrections: &[PoseCorrection]) -> bool {
    let within = |v: f64, low: f64, high: f64| v.is_finite() && v >= low && v <= high;
    let mut seen = std::collections::HashSet::new();
    corrections.len() <= 16
        && corrections.iter().all(|c| {
            let corner: Vec<(usize, i8)> = CORRECTION_AXES.iter().enumerate().filter_map(|(i, a)| c.at.get(*a).map(|v| (i, if *v > 0.0 { 1 } else if *v < 0.0 { -1 } else { 0 }))).collect();
            (2..=3).contains(&c.at.len())
                && (c.at.contains_key("angleX") || c.at.contains_key("angleY"))
                && (1..=8).contains(&c.patches.len())
                && c.at.iter().all(|(key, &v)| {
                    CORRECTION_AXES.contains(&key.as_str()) && within(v, -1.0, 1.0) && if key.starts_with("angle") { v.abs() >= 0.05 } else { v >= 0.05 }
                })
                && seen.insert((c.surface as u8, corner))
                && c.patches.iter().all(|p| {
                    within(p.x, -2.0, 2.0) && within(p.y, -2.0, 2.0) && within(p.radius_x, 0.1, 2.0) && within(p.radius_y, 0.1, 2.0) && within(p.dx, -0.25, 0.25) && within(p.dy, -0.25, 0.25)
                })
        })
}

/// Her torso as a cylinder (`RigTorsoProfile`), canvas pixels.
#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TorsoProfile {
    pub enabled: bool,
    pub blend: f64,
    pub center_x: f64,
    pub radius_x: f64,
    pub radius_z: f64,
    /// How much of her head's turn her torso follows (`yawFollowScale`): where given, a number (null is no package).
    #[serde(default, deserialize_with = "given_number")]
    pub yaw_follow_scale: Option<f64>,
    /// How far out toward the front her neck stands, as a share of the depth there (`neckDepth`): a
    /// bust's as her package gives it, a standing figure's always `FIGURE_NECK_DEPTH`. Where given, a number (its
    /// range, `TorsoProfile::valid`).
    #[serde(default, deserialize_with = "given_number")]
    pub neck_depth: Option<f64>,
}

/// An optional number that, where the key is given, is a number: an explicit null is not "absent" (types.ts's
/// `!== undefined && !numberInRange(…)` refuses it).
fn given_number<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Option<f64>, D::Error> {
    given(deserializer)
}

/// A field that may be left out, but where the key is given is what it is: null is refused (format §2.6).
fn given<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(deserializer: D) -> Result<Option<T>, D::Error> {
    T::deserialize(deserializer).map(Some)
}

/// A field that is null read as one left out: what `check` makes of it then (`shellProfile`, its pin's `mode`).
fn null_as_default<'de, D: serde::Deserializer<'de>, T: Deserialize<'de> + Default>(deserializer: D) -> Result<T, D::Error> {
    Option::<T>::deserialize(deserializer).map(Option::unwrap_or_default)
}

impl TorsoProfile {
    /// `RigTorsoProfile.validate`.
    pub(crate) fn valid(&self, width: f64) -> bool {
        let within = |v: f64, low: f64, high: f64| v.is_finite() && v >= low && v <= high;
        within(self.blend, 0.0, 1.0)
            && within(self.center_x, 0.0, width)
            && within(self.radius_x, 1.0, width)
            && within(self.radius_z, 1.0, width)
            && self.yaw_follow_scale.is_none_or(|s| within(s, 0.0, 1.0))
            && self.neck_depth.is_none_or(|d| within(d, 0.0, 1.0))
    }
}

impl ShellProfile {
    /// `RigShellProfile.validate`.
    fn check(&self, width: f64, height: f64) -> bool {
        let within = |v: f64, low: f64, high: f64| v.is_finite() && v >= low && v <= high;
        let ball = |e: &Ellipsoid| {
            within(e.center_x, 0.0, width) && within(e.center_y, 0.0, height) && within(e.radius_x, 1.0, width) && within(e.radius_y, 1.0, height) && within(e.radius_z, 1.0, width)
        };
        let (h, p, f) = (&self.hair, &self.hair.hairline_pin, &self.face_profile);
        let ordered = f.points.windows(2).all(|w| w[1].v > w[0].v) && f.points.iter().all(|c| within(c.v, 0.0, 1.0) && within(c.z, -0.4, 0.8));
        self.version == 1
            && self.pose_corrections.as_deref().is_none_or(corrections_valid)
            && (self.source == "anchor-derived" || self.source == "authored")
            && within(self.blend, 0.0, 1.0)
            && ball(&self.head)
            && ball(&h.ellipsoid)
            && within(f.start_y, 0.0, height)
            && within(f.end_y, 0.0, height * 1.2)
            && f.end_y > f.start_y
            && f.points.len() == 5
            && ordered
            && within(h.front_gap, 0.0, 0.6)
            && within(h.front_bulge, 0.0, 1.5)
            && within(h.back_depth, 0.0, 1.0)
            && within(h.crown_round, 0.0, 1.0)
            && matches!(p.mode.as_str(), "rectangle" | "strand-roots")
            && within(p.center_x, -1.5, 1.5)
            && within(p.center_y, -1.5, 1.5)
            && within(p.half_width, 0.01, 2.0)
            && within(p.half_height, 0.01, 2.0)
            && within(p.feather, 0.0, 0.5)
            // (types.ts: each of her torso's numbers in range, its neck no further out than the front nor behind the
            // axis.)
            && self.torso.valid(width)
    }
}

/// One part's drawing at a full turn (`RigTurnKeyforms.Lattice`): for each point of a
/// `grid` × `grid` lattice over `box`, how far back to where it was at rest.
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct Lattice {
    #[serde(rename = "box")]
    pub bounds: [f64; 4],
    #[serde(deserialize_with = "whole_grid")]
    pub grid: usize,
    pub back: Vec<f64>,
    /// Her colour at the full turn as a multiple of rest's, read loosely as the source does.
    #[serde(default)]
    pub multiply: Option<serde_json::Value>,
}

/// A part's keys: the full turn toward +x and −x, and the full nod when drawn.
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct TurnKey {
    pub plus: Lattice,
    pub minus: Lattice,
    #[serde(default)]
    pub up: Option<Lattice>,
    #[serde(default)]
    pub down: Option<Lattice>,
}

impl TurnKey {
    fn check(&self) -> bool {
        [Some(&self.plus), Some(&self.minus), self.up.as_ref(), self.down.as_ref()].into_iter().flatten().all(Lattice::check)
    }
}

impl Lattice {
    fn check(&self) -> bool {
        (2..=64).contains(&self.grid)
            && self.back.len() == self.grid * self.grid * 2
            && self.bounds.iter().chain(&self.back).all(|v| v.is_finite())
    }
}

impl Playback {
    /// Her face's sides (`anchors.face.x0`, `x1`) as the web reads them (in doubles), unless they have been moved since
    /// they were read.
    fn face_sides(&self) -> [f64; 2] {
        let [x0, x1, _] = self.exact_widths;
        let face = &self.anchors.face;
        if x0 as f32 == face.x0 && x1 as f32 == face.x1 { [x0, x1] } else { [face.x0 as f64, face.x1 as f64] }
    }

    /// Her face's width, as the web reads it.
    pub(crate) fn face_width(&self) -> f64 {
        let [x0, x1] = self.face_sides();
        x1 - x0
    }

    /// Where her face's middle is across the canvas (`anchors.face.cx`, measured on its own, not halfway between its
    /// sides) as the web reads it (in doubles), unless it has been moved since it was read.
    pub(crate) fn face_center_x(&self) -> f64 {
        match self.anchors.face.cx {
            Some(cx) if self.exact_face_cx as f32 == cx => self.exact_face_cx,
            _ => self.anchors.face.center().0 as f64,
        }
    }

    /// Her neck's pivot across the canvas as the web reads it (in doubles), unless it has been moved since it was read.
    pub(crate) fn neck_x(&self) -> f64 {
        let x = self.anchors.neck_pivot.x;
        if self.exact_neck_x as f32 == x { self.exact_neck_x } else { x as f64 }
    }

    /// Her canvas's width as the web reads it (in doubles), unless it has been resized since it was read.
    pub(crate) fn canvas_width(&self) -> f64 {
        let [_, _, width] = self.exact_widths;
        if width as f32 == self.pixel_canvas.width { width } else { self.pixel_canvas.width as f64 }
    }

    /// Her canvas's height as the web reads it (in doubles), likewise.
    pub(crate) fn canvas_height(&self) -> f64 {
        if self.exact_height as f32 == self.pixel_canvas.height { self.exact_height } else { self.pixel_canvas.height as f64 }
    }

    /// Her eyes' outer corners, left and right, `[x, y]`, as the web reads them (in doubles), unless they have been moved
    /// since they were read; none for an eye she has not.
    pub(crate) fn eye_corners(&self) -> [Option<[f64; 2]>; 2] {
        let kept = [self.anchors.eye_l.map(|e| [e.x0, e.y0]), self.anchors.eye_r.map(|e| [e.x1, e.y0])];
        [0, 1].map(|i| kept[i].map(|p| if self.exact_eyes[i].map(|v| v as f32) == p { self.exact_eyes[i] } else { p.map(f64::from) }))
    }

    /// The playback in `manifest`, checked the way the Mac's preview checks it.
    pub fn read(manifest: &[u8]) -> Result<Playback, RigError> {
        #[derive(Deserialize)]
        struct Outer<'a> {
            #[serde(rename = "anime25dPlayback")]
            playback: Option<Playback>,
            // The web's player checks the playback alone: these are read as it reads them (`loose`), never a reason to refuse her.
            #[serde(borrow, default, rename = "outfitProfile")]
            outfit: Option<&'a RawValue>,
            #[serde(borrow, default)]
            parts: Option<&'a RawValue>,
        }
        if manifest.len() > MANIFEST_MAX_BYTES {
            return Err(RigError("rig manifest too large"));
        }
        let outer: Outer = serde_json::from_slice(manifest).map_err(|_| RigError("unreadable rig playback"))?;
        let mut playback = outer.playback.ok_or(RigError("rig has no 2.5D playback"))?;
        // Versions 8 to 10 name the axes of a pose correction otherwise: read by their names of 7.
        // Any other key, one of 7's names among them, is not an axis of 8, and is refused with it.
        if matches!(playback.version, 8..=10) {
            for correction in playback.shell_profile.pose_corrections.iter_mut().flatten() {
                correction.at = std::mem::take(&mut correction.at)
                    .into_iter()
                    .map(|(key, v)| {
                        let named = match CORRECTION_AXES_8.iter().find(|(eight, _)| *eight == key) {
                            Some((_, seven)) => (*seven).to_string(),
                            // Not an axis of 8, so not to be taken for the axis of 7 it is named as.
                            None => format!("{key}@8"),
                        };
                        (named, v)
                    })
                    .collect();
            }
        }
        // Each layer's place, size and region of the atlas again, unrounded.
        #[derive(Deserialize)]
        struct Sizes {
            #[serde(rename = "anime25dPlayback")]
            playback: SizesPlayback,
        }
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct SizesPlayback {
            layers: Vec<Size64>,
            pixel_canvas: Canvas64,
            anchors: Anchors64,
        }
        #[derive(Deserialize)]
        struct Canvas64 {
            width: f64,
            height: f64,
        }
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Anchors64 {
            face: Face64,
            #[serde(default)]
            eye_l: Option<Eye64>,
            #[serde(default)]
            eye_r: Option<Eye64>,
            neck_pivot: X64,
        }
        #[derive(Deserialize)]
        struct X64 {
            x: f64,
        }
        #[derive(Deserialize)]
        struct Eye64 {
            x0: f64,
            x1: f64,
            y0: f64,
        }
        #[derive(Deserialize)]
        struct Face64 {
            x0: f64,
            x1: f64,
            #[serde(default)]
            cx: Option<f64>,
        }
        #[derive(Deserialize)]
        struct Size64 {
            x: f64,
            y: f64,
            w: f64,
            h: f64,
            atlas: Region64,
        }
        #[derive(Deserialize)]
        struct Region64 {
            x: f64,
            y: f64,
            w: f64,
            h: f64,
        }
        // Version 10: how her layers are drawn beyond their order, of the layers as the package has them.
        if playback.version == 10 {
            playback.drawing_said = crate::drawing::Drawing::read(manifest, &playback.layers)?.map(std::sync::Arc::new);
        }
        // What each layer is, as the Mac reads it (`RigPlaybackDocument`'s `resolve`).
        for (index, layer) in playback.layers.iter_mut().enumerate() {
            if layer.z.is_nan() {
                layer.z = index as f32;
            }
            (layer.role, layer.group) = crate::semantics::resolved(&layer.name, &layer.role, layer.group.as_deref());
        }
        // Pieces are of version 9 on (§5.14): 7 and 8 carry such fields under other names, unread.
        if playback.version < 9 {
            playback.pieces = None;
            for layer in &mut playback.layers {
                layer.piece = None;
            }
        }
        // Then her pieces as the player plays them (§5.14.5).
        crate::pieces::play(&mut playback);
        if let Ok(sizes) = serde_json::from_slice::<Sizes>(manifest) {
            playback.exact_widths = [sizes.playback.anchors.face.x0, sizes.playback.anchors.face.x1, sizes.playback.pixel_canvas.width];
            playback.exact_height = sizes.playback.pixel_canvas.height;
            let Anchors64 { face, eye_l, eye_r, neck_pivot } = sizes.playback.anchors;
            playback.exact_face_cx = face.cx.unwrap_or_default();
            playback.exact_eyes = [eye_l.map_or([0.0; 2], |e| [e.x0, e.y0]), eye_r.map_or([0.0; 2], |e| [e.x1, e.y0])];
            playback.exact_neck_x = neck_pivot.x;
            for (layer, size) in playback.layers.iter_mut().zip(sizes.playback.layers) {
                layer.exact = [size.x, size.y, size.w, size.h];
                layer.exact_atlas = [size.atlas.x, size.atlas.y, size.atlas.w, size.atlas.h];
            }
        }
        for (id, layer) in playback.layers.iter_mut().enumerate() {
            layer.id = id;
        }
        playback.bind_drawing();
        playback.check()?;
        playback.outfit = outer.outfit.and_then(crate::envelope::Outfit::loose);
        playback.parts = crate::capability::Part::loose(outer.parts);
        Ok(playback)
    }

    fn check(&self) -> Result<(), RigError> {
        let seven = self.kind == "anime-2.5d-rig" && self.version == 7 && self.engine == "Anime2.5DRig";
        let eight = self.kind == "myriad-figure"
            && self.version != 7
            && PLAYBACK_VERSIONS_READ.contains(&self.version)
            && self.credits.as_ref().is_some_and(|c| (1..=16).contains(&c.len()) && c.iter().all(Credit::valid));
        if !seven && !eight {
            return Err(RigError("unsupported rig playback version"));
        }
        // Her canvas as the web reads it, in doubles.
        let (wide, high) = (self.canvas_width(), self.canvas_height());
        if ![wide, high].iter().all(|side| (1.0..=CANVAS_MAX_SIDE).contains(side)) {
            return Err(RigError("rig canvas invalid"));
        }
        if self.layers.is_empty() || self.layers.len() > LAYERS_MAX {
            return Err(RigError("rig layer count invalid"));
        }
        let reach = 16.0 * self.pixel_canvas.width.max(self.pixel_canvas.height);
        let a = &self.anchors;
        let mut anchors = vec![a.body_pivot.x, a.body_pivot.y, a.neck_pivot.x, a.neck_pivot.y, a.neck_bottom, a.face.x0, a.face.x1, a.face.y0, a.face.y1];
        anchors.extend(a.neck_top);
        for span in std::iter::once(&a.face).chain(&a.mouth) {
            anchors.extend([span.x0, span.x1, span.y0, span.y1].into_iter().chain(span.cx).chain(span.cy));
        }
        for eye in a.eye_l.iter().chain(&a.eye_r) {
            anchors.extend([eye.x0, eye.x1, eye.y0, eye.y1, eye.icx, eye.icy, eye.close_y]);
        }
        let sound_scale = a.face_scale.is_finite() && a.face_scale > 0.0 && a.face_scale <= 64.0;
        if !anchors.iter().all(|v| v.is_finite() && v.abs() <= reach) || !sound_scale {
            return Err(RigError("rig anchors invalid"));
        }
        for layer in &self.layers {
            let geometry = [layer.x, layer.y, layer.w, layer.h];
            let r = layer.atlas;
            let inside = [r.x, r.y, r.w, r.h].iter().all(|v| v.is_finite() && *v >= 0.0)
                && r.x + r.w <= 1.0 + 1e-4
                && r.y + r.h <= 1.0 + 1e-4;
            let depth = layer.depth.is_finite() && (0.0..=8.0).contains(&layer.depth);
            if !geometry.iter().all(|v| v.is_finite() && v.abs() <= reach) || layer.w <= 0.0 || layer.h <= 0.0 || !inside || !depth || !layer.z.is_finite() {
                return Err(RigError("rig layer geometry invalid"));
            }
            let strands = layer.strands.iter().all(|s| [s.x, s.root_y, s.tip_y].iter().all(|v| v.is_finite() && v.abs() <= reach as f64));
            if layer.strands.len() > 256 || !strands {
                return Err(RigError("rig hair strands invalid"));
            }
            if layer.tails.as_ref().is_some_and(|tails| !(1..=Tail::MOST).contains(&tails.len()) || !tails.iter().all(Tail::valid)) {
                return Err(RigError("rig hair tails invalid"));
            }
        }
        // Her profiles are within her canvas.
        if !self.mouth_profile.as_ref().is_some_and(|m| m.valid(wide, high)) {
            return Err(RigError("rig mouth invalid"));
        }
        if !self.shell_profile.check(wide, high) {
            return Err(RigError("rig head shell invalid"));
        }
        if self.chest_profile.as_ref().is_some_and(|c| !c.valid(wide, high)) {
            return Err(RigError("rig chest invalid"));
        }
        let keys = self.turn_keyforms.iter().flat_map(|k| k.values());
        let lattices = keys.flat_map(|k| [Some(&k.plus), Some(&k.minus), k.up.as_ref(), k.down.as_ref()].into_iter().flatten());
        if lattices.into_iter().any(|l| !l.check()) {
            return Err(RigError("rig turn keyforms invalid"));
        }
        Ok(())
    }
}

/// The highlights on each piece of her jewellery (`findAccessoryGlintSpots` over `readBindingPixels`):
/// read off each layer's `pixels`, a necklace drawn into her headwear taken out of it and the pieces
/// cut out of a layer gone from it; a piece cut out draws pixels of its own and does not glint, and
/// each half of a pair drawn in one layer is read off the atlas as it came (`drawn`).
fn glint_spots(playback: &Playback, pixels: &crate::split::Pixels, drawn: &[(String, Region, crate::split::Art)], drawn_width: usize) -> Vec<(usize, Vec<crate::glint::Spot>)> {
    playback
        .layers
        .iter()
        .enumerate()
        .filter(|(_, l)| crate::glint::GLINT_ROLES.contains(&l.role.as_str()) && l.cut.is_none())
        .filter_map(|(i, l)| {
            let art = match &l.halved {
                Some((from, start, end)) => {
                    let (_, region, art) = drawn.iter().find(|(name, ..)| name == from)?;
                    // `layerCropRect` of the half's place in the atlas as it came, within its pair's.
                    let px = |x: f64| (x * drawn_width as f64).round().max(0.0) as usize;
                    let (x0, x) = (px(region.x as f64), px(region.x as f64 + region.w as f64 * start));
                    let columns = (region.w as f64 * (end - start) * drawn_width as f64).round().max(1.0) as usize;
                    let left = x.saturating_sub(x0).min(art.width);
                    let columns = columns.min(art.width - left);
                    let pixels = (0..art.height).flat_map(|y| art.pixels[(y * art.width + left) * 4..(y * art.width + left + columns) * 4].iter().copied()).collect();
                    crate::split::Art { width: columns, height: art.height, pixels }
                }
                None => pixels.layer(l)?,
            };
            let spots = crate::glint::find_spots(&l.role, l.rect(), &art.pixels, art.width, art.height);
            (!spots.is_empty()).then_some((i, spots))
        })
        .collect()
}

/// The atlas as the GPU takes it: RGBA8, premultiplied, with its mipmaps.
#[derive(Debug, Clone, PartialEq)]
pub struct Atlas {
    pub width: u32,
    pub height: u32,
    /// Level 0, premultiplied, alone: the levels under it are made on the GPU (`level_count` of them
    /// in all).
    pub levels: Vec<Vec<u8>>,
}

impl Atlas {
    pub fn decode(png_bytes: &[u8]) -> Result<Atlas, RigError> {
        let (width, height, mut rgba) = Atlas::straight(png_bytes)?;
        premultiply(&mut rgba);
        Ok(Atlas::with_mips(width, height, rgba))
    }

    /// The atlas's pixels as drawn, straight RGBA.
    pub(crate) fn straight(png_bytes: &[u8]) -> Result<(u32, u32, Vec<u8>), RigError> {
        let unreadable = RigError("unreadable rig atlas");
        if png_bytes.len() > ATLAS_MAX_BYTES {
            return Err(RigError("rig atlas too large"));
        }
        let mut decoder = png::Decoder::new(std::io::Cursor::new(png_bytes));
        decoder.set_transformations(png::Transformations::normalize_to_color8());
        let mut reader = decoder.read_info().map_err(|_| unreadable.clone())?;
        let (width, height) = (reader.info().width, reader.info().height);
        if width == 0 || height == 0 || width > ATLAS_MAX_SIDE || height > ATLAS_MAX_SIDE {
            return Err(RigError("rig atlas size invalid"));
        }
        let mut raw = vec![0; reader.output_buffer_size().ok_or(unreadable.clone())?];
        let frame = reader.next_frame(&mut raw).map_err(|_| unreadable.clone())?;
        let raw = &raw[..frame.buffer_size()];
        let pixels = (width * height) as usize;
        let mut rgba = Vec::with_capacity(pixels * 4);
        match frame.color_type {
            png::ColorType::Rgba => rgba.extend_from_slice(raw),
            png::ColorType::Rgb => raw.as_chunks::<3>().0.iter().for_each(|p| rgba.extend_from_slice(&[p[0], p[1], p[2], 255])),
            png::ColorType::GrayscaleAlpha => raw.as_chunks::<2>().0.iter().for_each(|p| rgba.extend_from_slice(&[p[0], p[0], p[0], p[1]])),
            png::ColorType::Grayscale => raw.iter().for_each(|&g| rgba.extend_from_slice(&[g, g, g, 255])),
            png::ColorType::Indexed => return Err(unreadable),
        }
        if rgba.len() != pixels * 4 {
            return Err(unreadable);
        }
        Ok((width, height, rgba))
    }

    /// Level 0 only: the levels under it are made on the GPU (`levels`), as the reference
    /// player's `generateMipmap` makes them.
    pub(crate) fn with_mips(width: u32, height: u32, base: Vec<u8>) -> Atlas {
        Atlas { width, height, levels: vec![base] }
    }

    /// How many mip levels it is drawn with: three, fewer for an atlas under 4 pixels.
    pub fn level_count(&self) -> u32 {
        level_count(self.width, self.height)
    }
}

/// How many mip levels an atlas `width` × `height` is drawn with (`Atlas::level_count`).
pub(crate) fn level_count(width: u32, height: u32) -> u32 {
    MIP_LEVELS.min(width.max(height).max(1).ilog2() + 1)
}

/// Straight alpha to premultiplied, rounded as the Mac's `RigAtlasPixels` does.
pub fn premultiply(rgba: &mut [u8]) {
    for p in rgba.as_chunks_mut::<4>().0 {
        let a = p[3] as u32;
        for c in &mut p[..3] {
            *c = ((*c as u32 * a + 127) / 255) as u8;
        }
    }
}


/// The `id` the next layer made at load takes: one past the highest of `layers`'.
pub(crate) fn next_id(layers: &[Layer]) -> usize {
    layers.iter().map(|l| l.id + 1).max().unwrap_or(0)
}

/// Her hair and arms whose drawings run off the canvas's bottom where her top's does
/// (`RigSurfaceBindings`, `RigCropBoundary.bind`): only with her one top, and an arm.
pub(crate) fn crops(playback: &Playback, pixels: &crate::split::Pixels) -> Vec<usize> {
    let Some(shoulders) = &playback.shoulders else { return Vec::new() };
    let layers = &playback.layers;
    let torso = &layers[shoulders.torso];
    let bottom = Layer::bottom;
    let content = layers.iter().filter(|l| l.drawable()).map(bottom).fold(f64::NEG_INFINITY, f64::max);
    let cut = |l: &Layer| pixels.layer(l).is_some_and(|art| crate::contact::cut_edge(&art));
    // A split figure's top is read as the one surface it draws (format §5.14.5).
    let surface = crate::pieces::split_top(layers);
    let torso_cut = match &surface {
        Some(surface) => crate::pieces::surface_pixels(surface, |i| pixels.layer(&layers[i])).is_some_and(|art| crate::contact::cut_edge(&art)),
        None => cut(torso),
    };
    if !torso_cut {
        return Vec::new();
    }
    (0..layers.len())
        .filter(|&i| i != shoulders.torso && layers[i].drawable() && matches!(layers[i].role.as_str(), "back-hair" | "front-hair" | "handwear"))
        .filter(|&i| (bottom(&layers[i]) - content).abs() <= 0.5 && (bottom(torso) - bottom(&layers[i])).abs() <= 0.5 && cut(&layers[i]))
        .collect()
}

/// An atlas as the package gives it: premultiplied as `Atlas` keeps its level 0, `width` × `height`.
#[derive(Clone, PartialEq)]
pub(crate) struct AtlasAsRead {
    pub(crate) width: usize,
    pub(crate) height: usize,
    pub(crate) pixels: std::sync::Arc<Vec<u8>>,
}

/// (Its size, not its pixels.)
impl fmt::Debug for AtlasAsRead {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "AtlasAsRead({} × {})", self.width, self.height)
    }
}

/// An atlas's alpha as the package gives it, `width` × `height`.
#[derive(Clone, PartialEq)]
pub(crate) struct AtlasAlpha {
    pub(crate) width: usize,
    pub(crate) height: usize,
    pub(crate) alpha: std::sync::Arc<Vec<u8>>,
}

/// (Its size, not its pixels.)
impl fmt::Debug for AtlasAlpha {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "AtlasAlpha({} × {})", self.width, self.height)
    }
}

/// A rig ready to play: what to draw and the atlas to draw it from.
#[derive(Debug, Clone)]
pub struct Rig {
    pub playback: Playback,
    pub atlas: Atlas,
}

impl Rig {
    /// Her rig as the package has it, with a necklace drawn into her headwear taken out of it, the
    /// face under her hair plain skin (`fillSkin`), the hanging pieces drawn into other layers cut
    /// out to swing on their own (`RigPartSplit`), repeated accessory layers left out and a pair
    /// drawn in one layer split each side (`RigAccessoryArtwork`), her
    /// bare shoulders' seams one skin (`RigShoulderSurface`), where her scalp is redrawn over her
    /// face (`RigCrownOcclusion`), and room kept for her painted mouth (`RigContinuousMouth`).
    pub fn read(manifest: &[u8], atlas_png: &[u8]) -> Result<Rig, RigError> {
        let mut playback = Playback::read(manifest)?;
        crate::pose_key::keep(&mut playback, manifest);
        let (width, height, rgba) = Atlas::straight(atlas_png)?;
        playback.atlas_read_height = Some(height as usize);
        playback.atlas_alpha = Some(AtlasAlpha { width: width as usize, height: height as usize, alpha: std::sync::Arc::new(rgba.iter().skip(3).step_by(4).copied().collect()) });
        // Her modelled arms are taken from the atlas as it came, as the web reads its image: a copy kept of it.
        playback.atlas_as_read = playback.modelled_arms().then(|| {
            let mut pixels = rgba.clone();
            premultiply(&mut pixels);
            AtlasAsRead { width: width as usize, height: height as usize, pixels: std::sync::Arc::new(pixels) }
        });
        // Her top goes with her chest as her rig skins it to its chest bone, a chest not measured by vision
        // (`chestProfileUsesGeometryWeights`, `buildChestWeightField`).
        if playback.chest_profile.as_ref().is_some_and(|c| c.enabled && c.source != "ai-vision") {
            playback.chest_weights = crate::chest::WeightField::of(manifest);
        }
        // Her face's outline is read from her face as it came, before the skin under her hair is filled
        // (`headSilhouetteFromFace` before `fillHiddenSkinSteps`, layerGpuBinding.ts).
        playback.face_outline = crate::turn::Silhouette::of(&playback, width as usize, height as usize, &rgba);
        // A front collar's contact is read from the atlas as it came (`RigSceneGeometry`).
        let contacts: Vec<(String, crate::collar::Contact)> = playback
            .layers
            .iter()
            .filter(|l| l.role == "collar-front")
            .filter_map(|l| {
                let art = crate::split::crop(l, width as usize, height as usize, &rgba)?;
                Some((l.name.clone(), crate::collar::contact(l, &art, playback.neck_x())?))
            })
            .collect();
        // A head accessory as it was drawn, before anything is cleared or cut from it: the halves of
        // a pair are bound by it (`RigPreparedArtwork` crops them from the atlas as it came).
        let drawn: Vec<(String, Region, crate::split::Art)> = playback
            .layers
            .iter()
            .filter(|l| l.head() && (l.role == "headwear" || l.role == "earwear"))
            .filter_map(|l| Some((l.name.clone(), l.atlas, crate::split::crop(l, width as usize, height as usize, &rgba)?)))
            .collect();
        let atlas_width = width as usize;
        // Each layer reads its own pixels from here on, a repaint its layer's alone (`readBindingPixels`).
        let mut pixels = crate::split::Pixels::new(width as usize, height as usize, rgba);
        crate::accessory::clear_necklaces(&playback, &mut pixels);
        crate::skin::fill(&playback, &mut pixels);
        crate::split::split(&mut playback, &mut pixels);
        crate::accessory::sort(&mut playback, &pixels);
        playback.shoulders = crate::shoulder::find(&playback, &pixels);
        // Her shoulders' seams are painted on her top as it is before her collar is plained (`torsoPixels`),
        // and drawn over it after, read by no layer (`fuseShoulderPatch`).
        let body = crate::shoulder::body(&playback, playback.shoulders.as_ref(), &pixels);
        playback.crops = crops(&playback, &pixels);
        playback.collar_contacts = contacts.into_iter().filter_map(|(name, c)| Some((playback.layers.iter().position(|l| l.name == name)?, c))).collect();
        let plained = crate::collar::plain(&playback, &mut pixels);
        for (layer, art) in crate::shoulder::fill(&playback, playback.shoulders.as_ref(), body.as_ref(), &pixels) {
            pixels.patch(&playback.layers[layer], &art);
        }
        playback.crown = crate::crown::find(&playback, &pixels);
        playback.neck = crate::neck::resolve(&playback, &pixels);
        playback.neck_spans = playback
            .layers
            .iter()
            .find(|l| l.role == "neck")
            .and_then(|l| pixels.layer(l).map(|art| crate::collar::neck_spans(l, &art)))
            .unwrap_or_default();
        let halves: HashMap<usize, crate::split::Art> = playback
            .layers
            .iter()
            .enumerate()
            .filter_map(|(i, l)| {
                let (from, start, end) = l.halved.as_ref()?;
                let (_, region, art) = drawn.iter().find(|(name, ..)| name == from)?;
                // Its columns of the drawing, as the Mac crops its rect from the atlas.
                let px = |x: f64| (x * atlas_width as f64 + 0.5).floor() as usize;
                let left = px(region.x as f64 + region.w as f64 * start).saturating_sub(px(region.x as f64)).min(art.width);
                let columns = px(region.w as f64 * (end - start)).max(1).min(art.width - left);
                let pixels = (0..art.height).flat_map(|y| art.pixels[(y * art.width + left) * 4..(y * art.width + left + columns) * 4].iter().copied()).collect();
                Some((i, crate::split::Art { width: columns, height: art.height, pixels }))
            })
            .collect();
        playback.limbs = crate::columns::read(&playback, &pixels);
        playback.attachments = crate::attach::bind_all(&playback, &pixels, &halves);
        crate::attach::cut_anchors(&mut playback, &pixels, &halves);
        crate::pose_key::tell(&mut playback);
        playback.bind_drawing();
        playback.glints = glint_spots(&playback, &pixels, &drawn, atlas_width);
        playback.garments = crate::garment_mesh::bind_all(&playback, &pixels, &plained);
        crate::mouth::reserve(&mut playback, &mut pixels);
        let height = pixels.height as u32;
        let read = playback.atlas_read_height.map_or(height, |h| (h as u32).min(height)).max(1);
        playback.atlas_rows = Some((height as usize, crate::render::upload_rows(&playback, height, read) as usize));
        let mut rgba = pixels.into_drawn();
        premultiply(&mut rgba);
        Ok(Rig { playback, atlas: Atlas::with_mips(width, height, rgba) })
    }
}
