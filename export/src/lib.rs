//! Writes a figure package out for a game engine (docs/engine-export.md): the package as it is, the driver's
//! parameters (docs/driver.json), sequence frames when there are any, the player's license, and an index of it all,
//! as a folder or a zip. Every host (the studio, a script, CI) writes a bundle through this one program, so the same
//! package and frames make the same bundle wherever it runs.
//!
//! It neither reads nor changes the figure: the package's bytes go in as given. What it checks is only what an
//! engine's plugin would otherwise trip over later: a manifest that is a playback package of a version the player
//! reads, an atlas that is the PNG the format stores, and frames whose index names exactly the files there are, by
//! paths that mean the same files on every system.
//!
//! Every call blocks on the disk or on hashing; a host with an event loop runs them off it (Tauri: `spawn_blocking`).

mod zip;

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};

/// What `bundle.json` says it is.
pub const BUNDLE_FORMAT: &str = "myriad-figure-bundle";
/// The bundle layout's version: raised when a file moves or changes meaning; a new file keeps it.
pub const BUNDLE_VERSION: u32 = 1;
/// The frames index's version (`frames/index.json`, docs/engine-export.md §4).
pub const FRAMES_VERSION: u32 = 1;
/// The playback versions the player reads (docs/format.md §3.1); a bundle of another would load nowhere.
pub const PLAYBACK_VERSIONS: [u64; 4] = [7, 8, 9, 10];
/// The driver's parameters as the TypeScript player writes them out (`driverManifest()`): names, rests, ranges.
pub const DRIVER_MANIFEST: &str = include_str!("../../docs/driver.json");
/// What the native core (`rust/`, `FigureCore`) does not carry yet (docs/engine-export.md §3): the bundle's
/// `parameters.json` gives it as its `engineCore`.
pub const ENGINE_SUPPORT: &str = include_str!("../../docs/engine-support.json");

const LICENSE: &str = include_str!("../../LICENSE");
const NOTICE: &str = include_str!("../../NOTICE");
const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1a, b'\n'];
/// The most frames a bundle carries (a zip without ZIP64 holds fewer than 65 535 entries, and the bundle's own files
/// are among them): 30 clips of 60 s at 30 fps, 54 000 frames, fit; no set the recorder makes comes near it.
pub const MAX_FRAMES: usize = 60_000;
/// The most pixels a side of a frame has.
pub const MAX_FRAME_SIDE: u64 = 16_384;
/// The longest name `safe_name` makes, in characters and in UTF-8 bytes: a zip's root and a folder must fit any file
/// system's 255 bytes.
const MAX_NAME_CHARS: usize = 64;
const MAX_NAME_BYTES: usize = 128;

#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ExportError {
    /// The manifest is not a playback package's.
    Manifest(String),
    /// The atlas is not the PNG the format stores.
    Atlas(String),
    /// The frames' index or files do not agree.
    Frames(String),
    /// Where the bundle was to go is taken: a folder or file is there already.
    Exists(PathBuf),
    /// Reading or writing on disk failed: the path, the error's kind and what it said.
    Io(PathBuf, std::io::ErrorKind, String),
    /// The zip's root folder is not a name `safe_name` makes.
    Root(String),
    /// The bundle is too large for a zip without ZIP64 (4 GiB, 65 535 files); nothing was written.
    TooLarge(String),
}

impl std::fmt::Display for ExportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ExportError::Manifest(message) => write!(f, "manifest: {message}"),
            ExportError::Atlas(message) => write!(f, "atlas: {message}"),
            ExportError::Frames(message) => write!(f, "frames: {message}"),
            ExportError::Exists(path) => write!(f, "{} already exists", path.display()),
            ExportError::Io(path, _, message) => write!(f, "{}: {message}", path.display()),
            ExportError::Root(root) => write!(f, "{root:?} is not a folder name for a bundle (safe_name makes one)"),
            ExportError::TooLarge(message) => write!(f, "{message}"),
        }
    }
}

impl std::error::Error for ExportError {}

fn io(error: std::io::Error, what: &Path) -> ExportError {
    if error.kind() == std::io::ErrorKind::AlreadyExists {
        return ExportError::Exists(what.to_path_buf());
    }
    ExportError::Io(what.to_path_buf(), error.kind(), error.to_string())
}

/// A figure package: its `manifest.json` and `atlas.png`, as stored.
#[derive(Debug, Clone, Copy)]
pub struct Package<'a> {
    pub manifest: &'a [u8],
    pub atlas: &'a [u8],
}

/// Sequence frames (docs/engine-export.md §4): the index and each file it names, by its path under `frames/`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Frames {
    pub index: Vec<u8>,
    pub files: Vec<(String, Vec<u8>)>,
}

impl Frames {
    /// Reads `index.json` in `dir` and every file it names. Files it does not name are left out.
    pub fn read_dir(dir: &Path) -> Result<Frames, ExportError> {
        let index_path = dir.join("index.json");
        let index = std::fs::read(&index_path).map_err(|error| io(error, &index_path))?;
        let mut files = Vec::new();
        for path in frame_paths(&parse_index(&index)?)? {
            let file = dir.join(&path);
            files.push((path, std::fs::read(&file).map_err(|error| io(error, &file))?));
        }
        Ok(Frames { index, files })
    }
}

/// How a bundle is made, besides its package.
#[derive(Debug, Clone, Copy, Default)]
pub struct Options<'a> {
    /// What the figure is called, for people (`bundle.json` `name`); empty, "figure".
    pub name: &'a str,
    /// The package's id where the host keeps one (docs/format.md §1.3); recorded, not checked.
    pub package_id: Option<&'a str>,
    pub frames: Option<&'a Frames>,
}

/// One file of a bundle, by its path under the bundle's root. The package's and the frames' bytes are borrowed.
#[derive(Debug, Clone, PartialEq)]
pub struct File<'a> {
    pub path: String,
    pub bytes: Cow<'a, [u8]>,
}

/// The files of a bundle, `bundle.json` first and the rest in byte order of their paths. Nothing is written.
pub fn bundle<'a>(package: Package<'a>, options: &Options<'a>) -> Result<Vec<File<'a>>, ExportError> {
    let figure = check_package(package)?;
    // The text this crate carries is written with LF line ends, however the checkout it was built from has them.
    let text = |s: &str| Cow::Owned(s.replace("\r\n", "\n").into_bytes());
    let mut files = vec![
        File { path: "figure/manifest.json".into(), bytes: Cow::Borrowed(package.manifest) },
        File { path: "figure/atlas.png".into(), bytes: Cow::Borrowed(package.atlas) },
        File { path: "parameters.json".into(), bytes: Cow::Owned(parameters().into_bytes()) },
        File { path: "LICENSE.txt".into(), bytes: text(LICENSE) },
        File { path: "NOTICE.txt".into(), bytes: text(NOTICE) },
        File { path: "README.md".into(), bytes: Cow::Owned(readme(options.frames.is_some()).into_bytes()) },
    ];
    let mut clips = Vec::new();
    if let Some(frames) = options.frames {
        clips = check_frames(frames)?;
        files.push(File { path: "frames/index.json".into(), bytes: Cow::Borrowed(&frames.index) });
        files.extend(frames.files.iter().map(|(path, bytes)| File { path: format!("frames/{path}"), bytes: Cow::Borrowed(bytes.as_slice()) }));
    }
    files.sort_by(|a, b| a.path.cmp(&b.path));
    let name = options.name.trim();
    let index = Index {
        format: BUNDLE_FORMAT,
        bundle_version: BUNDLE_VERSION,
        name: if name.is_empty() { "figure" } else { name },
        package_id: options.package_id,
        figure: IndexFigure { manifest: "figure/manifest.json", atlas: "figure/atlas.png", ..figure },
        parameters: "parameters.json",
        frames: options.frames.map(|_| IndexFrames { index: "frames/index.json", clips }),
        license: IndexLicense { player: "MIT", text: "LICENSE.txt", notice: "NOTICE.txt" },
        files: files.iter().map(|f| IndexFile { path: &f.path, bytes: f.bytes.len() as u64, sha256: hex(&Sha256::digest(&f.bytes)) }).collect(),
    };
    let mut json = serde_json::to_vec_pretty(&index).expect("the index is JSON");
    json.push(b'\n');
    files.insert(0, File { path: "bundle.json".into(), bytes: Cow::Owned(json) });
    Ok(files)
}

/// `parameters.json`: `docs/driver.json` as it is, with `docs/engine-support.json` added as its last field,
/// `engineCore`, indented in its place. LF line ends.
fn parameters() -> String {
    let driver = DRIVER_MANIFEST.replace("\r\n", "\n");
    let support = ENGINE_SUPPORT.replace("\r\n", "\n");
    let open = driver.trim_end().strip_suffix('}').expect("docs/driver.json is an object").trim_end();
    let nested = support.trim_end().lines().collect::<Vec<_>>().join("\n  ");
    format!("{open},\n  \"engineCore\": {nested}\n}}\n")
}

/// A name for a scratch file or folder beside a target, used by nothing else: this process, a count, the time.
fn scratch_beside(target: &Path, what: &str) -> PathBuf {
    static COUNT: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let name = target.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    target.with_file_name(format!(".{name}.{what}-{}-{}-{nanos}", std::process::id(), COUNT.fetch_add(1, Ordering::Relaxed)))
}

/// Writes the files into the new folder `dir`, whose parent must exist. The folder is claimed first (it must not be
/// there yet, and no other writer can take it after), the files are written into a scratch folder beside it, and that
/// is moved into its place: a bundle is either there whole or not at all, and on failure nothing is left. Only a crash
/// or a kill midway can leave the empty claimed folder and a hidden `.<name>.partial-…` folder beside it; a host may
/// remove both.
pub fn write_dir(files: &[File<'_>], dir: &Path) -> Result<PathBuf, ExportError> {
    if dir.file_name().is_none() {
        return Err(ExportError::Io(dir.to_path_buf(), std::io::ErrorKind::InvalidInput, "names no folder".into()));
    }
    std::fs::create_dir(dir).map_err(|error| io(error, dir))?;
    let partial = scratch_beside(dir, "partial");
    let written = (|| {
        std::fs::create_dir(&partial).map_err(|error| io(error, &partial))?;
        for file in files {
            let path = partial.join(&file.path);
            std::fs::create_dir_all(path.parent().expect("a file is under the root")).map_err(|error| io(error, &path))?;
            std::fs::write(&path, &file.bytes).map_err(|error| io(error, &path))?;
        }
        // The claim is an empty folder: renaming over it replaces it on Unix; elsewhere it goes first.
        if cfg!(not(unix)) {
            std::fs::remove_dir(dir).map_err(|error| io(error, dir))?;
        }
        std::fs::rename(&partial, dir).map_err(|error| io(error, dir))
    })();
    if written.is_err() {
        let _ = std::fs::remove_dir_all(&partial);
        let _ = std::fs::remove_dir(dir);
    }
    written.map(|()| dir.to_path_buf())
}

/// Writes the files as one zip into `out`, each under `root/` (a name `safe_name` makes), stored uncompressed: the
/// atlas and frames are PNGs already. The same files make the same bytes. A file's bytes go out as they are; nothing
/// is gathered in memory but the central directory.
pub fn write_zip(files: &[File<'_>], root: &str, out: &mut impl std::io::Write) -> Result<(), ExportError> {
    if safe_name(root) != root {
        return Err(ExportError::Root(root.to_owned()));
    }
    let entries: Vec<(String, &[u8])> = files.iter().map(|f| (format!("{root}/{}", f.path), &*f.bytes)).collect();
    zip::stored(&entries, out).map_err(|error| match error {
        zip::ZipError::TooLarge(message) => ExportError::TooLarge(message),
        zip::ZipError::Write(error) => ExportError::Io(PathBuf::from(root), error.kind(), error.to_string()),
    })
}

/// `write_zip` into the new file `path`, whose parent must exist: written beside it, then moved into its place only
/// if nothing is there; on failure nothing is left.
pub fn write_zip_file(files: &[File<'_>], root: &str, path: &Path) -> Result<PathBuf, ExportError> {
    if path.exists() {
        return Err(ExportError::Exists(path.to_path_buf()));
    }
    let partial = scratch_beside(path, "partial");
    let written = (|| {
        let file = std::fs::File::create_new(&partial).map_err(|error| io(error, &partial))?;
        let mut out = std::io::BufWriter::new(file);
        write_zip(files, root, &mut out).map_err(|error| match error {
            ExportError::Io(_, kind, message) => ExportError::Io(partial.clone(), kind, message),
            other => other,
        })?;
        let file = out.into_inner().map_err(|error| io(error.into_error(), &partial))?;
        file.sync_all().map_err(|error| io(error, &partial))?;
        // A hard link fails if anything took the name meanwhile, where a rename would replace it. Where the file
        // system has no hard links (FAT on a stick), a rename after one more look.
        match std::fs::hard_link(&partial, path) {
            Err(error) if error.kind() != std::io::ErrorKind::AlreadyExists => {
                if path.exists() {
                    return Err(ExportError::Exists(path.to_path_buf()));
                }
                std::fs::rename(&partial, path).map_err(|error| io(error, path))
            }
            linked => linked.map_err(|error| io(error, path)),
        }
    })();
    let _ = std::fs::remove_file(&partial);
    written.map(|()| path.to_path_buf())
}

/// A name for the bundle's folder or zip root from what the figure is called: letters, digits, `-`, `_` and inner
/// spaces kept, anything else `_`, at most 64 characters and 128 bytes of UTF-8; a name Windows keeps for a device
/// (`CON`, `COM1`, …) gets a `_` after it; "figure" when nothing is left.
pub fn safe_name(name: &str) -> String {
    let mut safe = String::new();
    for c in name.chars().map(|c| if c.is_alphanumeric() || c == '-' || c == '_' || c == ' ' { c } else { '_' }).take(MAX_NAME_CHARS) {
        if safe.len() + c.len_utf8() > MAX_NAME_BYTES {
            break;
        }
        safe.push(c);
    }
    match safe.trim() {
        "" => "figure".to_owned(),
        trimmed if reserved_on_windows(trimmed) => format!("{trimmed}_"),
        trimmed => trimmed.to_owned(),
    }
}

/// Whether Windows keeps a name for a device: CON, PRN, AUX, NUL, and COM or LPT followed by a digit 0–9 or a
/// superscript ¹, ² or ³ (with or without what follows a dot), in any case.
fn reserved_on_windows(part: &str) -> bool {
    let stem = part.split('.').next().unwrap_or(part).trim_end().to_ascii_lowercase();
    if matches!(stem.as_str(), "con" | "prn" | "aux" | "nul") {
        return true;
    }
    let mut chars = stem.chars();
    let head: String = chars.by_ref().take(3).collect();
    let rest: Vec<char> = chars.collect();
    (head == "com" || head == "lpt") && matches!(rest.as_slice(), [c] if c.is_ascii_digit() || matches!(c, '¹' | '²' | '³'))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Index<'a> {
    format: &'a str,
    bundle_version: u32,
    name: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    package_id: Option<&'a str>,
    figure: IndexFigure<'a>,
    parameters: &'a str,
    frames: Option<IndexFrames>,
    license: IndexLicense<'a>,
    files: Vec<IndexFile<'a>>,
}

#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
struct IndexFigure<'a> {
    manifest: &'a str,
    atlas: &'a str,
    playback_version: u64,
    /// The atlas's size in pixels.
    atlas_width: u32,
    atlas_height: u32,
}

#[derive(Serialize)]
struct IndexFrames {
    index: &'static str,
    /// The clips' names, in the index's order.
    clips: Vec<String>,
}

#[derive(Serialize)]
struct IndexLicense<'a> {
    player: &'a str,
    text: &'a str,
    notice: &'a str,
}

#[derive(Serialize)]
struct IndexFile<'a> {
    path: &'a str,
    bytes: u64,
    sha256: String,
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// The width, height, bit depth, colour type and interlace of a PNG, from its header.
fn png_header(bytes: &[u8]) -> Option<(u32, u32, u8, u8, u8)> {
    if bytes.len() < 33 || bytes[..8] != PNG_SIGNATURE || bytes[8..12] != [0, 0, 0, 13] || &bytes[12..16] != b"IHDR" {
        return None;
    }
    let be = |at: usize| u32::from_be_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]);
    Some((be(16), be(20), bytes[24], bytes[25], bytes[28]))
}

/// Whether a PNG header is the one docs/format.md §7 gives an atlas, and the recorder its frames: 8-bit RGBA, not
/// interlaced, not empty.
fn rgba8(header: (u32, u32, u8, u8, u8)) -> bool {
    let (width, height, depth, colour, interlace) = header;
    width > 0 && height > 0 && depth == 8 && colour == 6 && interlace == 0
}

fn check_package(package: Package<'_>) -> Result<IndexFigure<'static>, ExportError> {
    let manifest: Value = serde_json::from_slice(package.manifest).map_err(|error| ExportError::Manifest(error.to_string()))?;
    let playback = manifest
        .get("anime25dPlayback")
        .filter(|p| p.is_object())
        .ok_or_else(|| ExportError::Manifest("no anime25dPlayback".into()))?;
    // A version is read by its value, however written (docs/format.md §3.1), and one the player does not read is
    // refused (§3.2).
    let playback_version = playback
        .get("version")
        .and_then(Value::as_f64)
        .filter(|v| *v >= 0.0 && v.fract() == 0.0)
        .ok_or_else(|| ExportError::Manifest("the playback has no version".into()))?;
    let playback_version = PLAYBACK_VERSIONS
        .into_iter()
        .find(|v| *v as f64 == playback_version)
        .ok_or_else(|| ExportError::Manifest(format!("playback version {playback_version} is not one the player reads ({PLAYBACK_VERSIONS:?})")))?;
    if !playback.get("layers").is_some_and(Value::is_array) {
        return Err(ExportError::Manifest("the playback has no layers".into()));
    }
    let header = png_header(package.atlas).ok_or_else(|| ExportError::Atlas("not a PNG".into()))?;
    if !rgba8(header) {
        return Err(ExportError::Atlas("not 8-bit RGBA without interlace (docs/format.md §7)".into()));
    }
    let (width, height, ..) = header;
    // Where the manifest gives the atlas's size, it is this one's.
    if let Some(texture) = manifest.get("textures").and_then(Value::as_array).and_then(|t| t.first()) {
        let said = |key: &str| texture.get(key).and_then(Value::as_f64);
        if let (Some(w), Some(h)) = (said("width"), said("height"))
            && (w, h) != (f64::from(width), f64::from(height))
        {
            return Err(ExportError::Atlas(format!("{width}×{height}, the manifest says {w}×{h}")));
        }
    }
    Ok(IndexFigure { playback_version, atlas_width: width, atlas_height: height, ..Default::default() })
}

fn parse_index(index: &[u8]) -> Result<Value, ExportError> {
    let value: Value = serde_json::from_slice(index).map_err(|error| ExportError::Frames(format!("index.json: {error}")))?;
    if value.get("framesVersion").and_then(Value::as_u64) != Some(u64::from(FRAMES_VERSION)) {
        return Err(ExportError::Frames(format!("index.json is not framesVersion {FRAMES_VERSION}")));
    }
    Ok(value)
}

/// A frame's path: relative and `/`-separated, each part of lower-case ASCII letters, digits, `-`, `_` and `.`, not
/// starting or ending with a dot and not a name Windows keeps for a device, ending `.png`. Anything else could land
/// outside `frames/`, or name one file on a system that ignores case and two on one that does not.
fn safe_frame_path(path: &str) -> bool {
    path.ends_with(".png")
        && path.len() <= 200
        && path.split('/').all(|part| {
            !part.is_empty()
                && !part.starts_with('.')
                && !part.ends_with('.')
                && part.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, b'-' | b'_' | b'.'))
                && !reserved_on_windows(part)
        })
}

/// Every frame the index names, in its order; each once. No frame is a folder of another, nor under `index.json`.
fn frame_paths(index: &Value) -> Result<Vec<String>, ExportError> {
    let clips = index.get("clips").and_then(Value::as_array).ok_or_else(|| ExportError::Frames("index.json has no clips".into()))?;
    let mut paths = Vec::new();
    let mut seen = HashSet::new();
    let mut names = HashSet::new();
    for clip in clips {
        let name = clip.get("name").and_then(Value::as_str).filter(|n| !n.is_empty()).ok_or_else(|| ExportError::Frames("a clip has no name".into()))?;
        if !names.insert(name) {
            return Err(ExportError::Frames(format!("two clips are named {name}")));
        }
        if !clip.get("loop").is_some_and(Value::is_boolean) {
            return Err(ExportError::Frames(format!("clip {name} does not say whether it loops")));
        }
        let frames = clip.get("frames").and_then(Value::as_array).filter(|f| !f.is_empty()).ok_or_else(|| ExportError::Frames(format!("clip {name} has no frames")))?;
        for frame in frames {
            let path = frame.as_str().filter(|p| safe_frame_path(p)).ok_or_else(|| ExportError::Frames(format!("clip {name} names a frame that is not a plain .png path: {frame}")))?;
            // A clip may show a frame again (a hold): it is one file.
            if seen.insert(path.to_owned()) {
                paths.push(path.to_owned());
            }
        }
    }
    if paths.len() > MAX_FRAMES {
        return Err(ExportError::Frames(format!("{} frames, more than {MAX_FRAMES}", paths.len())));
    }
    let folders: HashSet<&str> = paths.iter().flat_map(|p| p.match_indices('/').map(move |(at, _)| &p[..at])).collect();
    if let Some(path) = paths.iter().find(|p| folders.contains(p.as_str())) {
        return Err(ExportError::Frames(format!("{path} is both a frame and a folder of frames")));
    }
    if folders.contains("index.json") {
        return Err(ExportError::Frames("a frame is under index.json".into()));
    }
    Ok(paths)
}

/// The clips' names, once the index and the files agree: every file named is there once, each a PNG of the size the
/// index gives, and no file is there that the index does not name.
fn check_frames(frames: &Frames) -> Result<Vec<String>, ExportError> {
    let index = parse_index(&frames.index)?;
    let size = |key: &str| index.get(key).and_then(Value::as_u64).filter(|v| (1..=MAX_FRAME_SIDE).contains(v)).map(|v| v as u32);
    let (Some(width), Some(height)) = (size("width"), size("height")) else {
        return Err(ExportError::Frames(format!("index.json has no width and height of 1 to {MAX_FRAME_SIDE}")));
    };
    if !index.get("fps").and_then(Value::as_f64).is_some_and(|fps| fps > 0.0 && fps <= 240.0) {
        return Err(ExportError::Frames("index.json has no fps over 0 and up to 240".into()));
    }
    let named = frame_paths(&index)?;
    let mut given = HashMap::new();
    for (path, bytes) in &frames.files {
        if given.insert(path.as_str(), bytes).is_some() {
            return Err(ExportError::Frames(format!("{path} is given twice")));
        }
    }
    for path in &named {
        let bytes = given.remove(path.as_str()).ok_or_else(|| ExportError::Frames(format!("{path} is named but not given")))?;
        match png_header(bytes) {
            Some(header) if rgba8(header) && (header.0, header.1) == (width, height) => {}
            Some((w, h, ..)) => return Err(ExportError::Frames(format!("{path} is {w}×{h} (or not 8-bit RGBA without interlace), the index says {width}×{height}"))),
            None => return Err(ExportError::Frames(format!("{path} is not a PNG"))),
        }
    }
    if let Some(path) = given.keys().min() {
        return Err(ExportError::Frames(format!("{path} is given but the index does not name it")));
    }
    let clips = index["clips"].as_array().expect("checked by frame_paths");
    Ok(clips.iter().map(|clip| clip["name"].as_str().expect("checked by frame_paths").to_owned()).collect())
}

fn readme(frames: bool) -> String {
    let frames_line = if frames {
        "- `frames/`: the figure drawn by the player as transparent PNG sequences, with `frames/index.json` naming each clip's frames. Any engine plays these as sprite animations."
    } else {
        "- No `frames/` in this bundle: it was written without sequence frames."
    };
    format!(
        "# Myriad figure bundle\n\n\
         A figure for a game engine, written by myriad-figure-export (bundle version {BUNDLE_VERSION}).\n\n\
         - `bundle.json`: what is here, with each file's size and SHA-256.\n\
         - `figure/`: the figure package (`manifest.json`, `atlas.png`), as the player reads it.\n\
         - `parameters.json`: the parameters that move her, with their rests and ranges.\n\
         {frames_line}\n\
         - `LICENSE.txt`, `NOTICE.txt`: the license of the player and its engine plugins (MIT) and the work they follow.\n  \
         They cover the player's code, not the figure's artwork, which stays its owner's.\n\n\
         How to set the bundle up in Godot, Unity, Unreal or on the web:\n\
         https://github.com/Myriad-You/myriad-figure-player/blob/main/docs/engine-export.md\n"
    )
}

#[cfg(test)]
mod tests;
