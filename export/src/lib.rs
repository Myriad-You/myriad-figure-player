//! Writes a figure package out for a game engine (docs/engine-export.md): the package as it is, the driver's
//! parameters (docs/driver.json), sequence frames when there are any, the player's license, and an index of it all,
//! as a folder or a zip. Every host (the studio, a script, CI) writes a bundle through this one program, so the same
//! package and frames make the same bundle wherever it runs.
//!
//! It neither reads nor changes the figure: the package's bytes go in as given. What it checks is only what an
//! engine's plugin would otherwise trip over later: a manifest that is a playback package, an atlas that is the PNG
//! the format stores, and frames whose index names exactly the files there are.

mod zip;

use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};

/// What `bundle.json` says it is.
pub const BUNDLE_FORMAT: &str = "myriad-figure-bundle";
/// The bundle layout's version: raised when a file moves or changes meaning; a new file keeps it.
pub const BUNDLE_VERSION: u32 = 1;
/// The frames index's version (`frames/index.json`, docs/engine-export.md §4).
pub const FRAMES_VERSION: u32 = 1;
/// The driver's parameters as the TypeScript player writes them out (`driverManifest()`): names, rests, ranges.
pub const DRIVER_MANIFEST: &str = include_str!("../../docs/driver.json");

const LICENSE: &str = include_str!("../../LICENSE");
const NOTICE: &str = include_str!("../../NOTICE");
const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1a, b'\n'];
/// The most frames a bundle carries: 60 s at 60 fps in each of 64 clips is far past any set the recorder makes.
const MAX_FRAMES: usize = 65_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExportError {
    /// The manifest is not a playback package's.
    Manifest(String),
    /// The atlas is not the PNG the format stores.
    Atlas(String),
    /// The frames' index or files do not agree.
    Frames(String),
    /// Reading or writing on disk failed.
    Io(String),
}

impl std::fmt::Display for ExportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ExportError::Manifest(message) => write!(f, "manifest: {message}"),
            ExportError::Atlas(message) => write!(f, "atlas: {message}"),
            ExportError::Frames(message) => write!(f, "frames: {message}"),
            ExportError::Io(message) => write!(f, "{message}"),
        }
    }
}

impl std::error::Error for ExportError {}

fn io(error: std::io::Error, what: &Path) -> ExportError {
    ExportError::Io(format!("{}: {error}", what.display()))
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

/// One file of a bundle, by its path under the bundle's root.
#[derive(Debug, Clone, PartialEq)]
pub struct File {
    pub path: String,
    pub bytes: Vec<u8>,
}

/// The files of a bundle, `bundle.json` first and the rest in path order. Nothing is written.
pub fn bundle(package: Package<'_>, options: &Options<'_>) -> Result<Vec<File>, ExportError> {
    let figure = check_package(package)?;
    let mut files = vec![
        File { path: "figure/manifest.json".into(), bytes: package.manifest.to_vec() },
        File { path: "figure/atlas.png".into(), bytes: package.atlas.to_vec() },
        File { path: "parameters.json".into(), bytes: DRIVER_MANIFEST.as_bytes().to_vec() },
        File { path: "LICENSE.txt".into(), bytes: LICENSE.as_bytes().to_vec() },
        File { path: "NOTICE.txt".into(), bytes: NOTICE.as_bytes().to_vec() },
        File { path: "README.md".into(), bytes: readme(options.frames.is_some()).into_bytes() },
    ];
    let mut clips = Vec::new();
    if let Some(frames) = options.frames {
        clips = check_frames(frames)?;
        files.push(File { path: "frames/index.json".into(), bytes: frames.index.clone() });
        files.extend(frames.files.iter().map(|(path, bytes)| File { path: format!("frames/{path}"), bytes: bytes.clone() }));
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
    files.insert(0, File { path: "bundle.json".into(), bytes: json });
    Ok(files)
}

/// Writes the files into a new folder `dir` (it must not exist yet): into a folder beside it first, then renamed,
/// so a bundle is either there whole or not at all.
pub fn write_dir(files: &[File], dir: &Path) -> Result<PathBuf, ExportError> {
    if dir.exists() {
        return Err(ExportError::Io(format!("{} already exists", dir.display())));
    }
    let name = dir.file_name().ok_or_else(|| ExportError::Io(format!("{} names no folder", dir.display())))?;
    let partial = dir.with_file_name(format!(".{}.partial-{}", name.to_string_lossy(), std::process::id()));
    let written = (|| {
        for file in files {
            let path = partial.join(&file.path);
            std::fs::create_dir_all(path.parent().expect("a file is under the root")).map_err(|error| io(error, &path))?;
            std::fs::write(&path, &file.bytes).map_err(|error| io(error, &path))?;
        }
        std::fs::rename(&partial, dir).map_err(|error| io(error, dir))
    })();
    if written.is_err() {
        let _ = std::fs::remove_dir_all(&partial);
    }
    written.map(|()| dir.to_path_buf())
}

/// The files as one zip, each under `root/` (a folder name: `safe_name` makes one), stored uncompressed: the atlas
/// and frames are PNGs already. The same files make the same bytes.
pub fn write_zip(files: &[File], root: &str) -> Result<Vec<u8>, ExportError> {
    let entries: Vec<(String, &[u8])> = files.iter().map(|f| (format!("{root}/{}", f.path), f.bytes.as_slice())).collect();
    zip::stored(&entries).map_err(ExportError::Io)
}

/// A name for the bundle's folder from what the figure is called: letters, digits, `-`, `_` and spaces kept,
/// anything else `_`; "figure" when nothing is left.
pub fn safe_name(name: &str) -> String {
    let safe: String = name.chars().map(|c| if c.is_alphanumeric() || c == '-' || c == '_' || c == ' ' { c } else { '_' }).collect();
    match safe.trim() {
        "" => "figure".to_owned(),
        trimmed => trimmed.to_owned(),
    }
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
    if bytes.len() < 33 || bytes[..8] != PNG_SIGNATURE || &bytes[12..16] != b"IHDR" {
        return None;
    }
    let be = |at: usize| u32::from_be_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]);
    Some((be(16), be(20), bytes[24], bytes[25], bytes[28]))
}

fn check_package(package: Package<'_>) -> Result<IndexFigure<'static>, ExportError> {
    let manifest: Value = serde_json::from_slice(package.manifest).map_err(|error| ExportError::Manifest(error.to_string()))?;
    let playback = manifest
        .get("anime25dPlayback")
        .filter(|p| p.is_object())
        .ok_or_else(|| ExportError::Manifest("no anime25dPlayback".into()))?;
    // A version is a non-negative integer, however written (docs/format.md §3.1).
    let playback_version = playback
        .get("version")
        .and_then(Value::as_f64)
        .filter(|v| *v >= 0.0 && v.fract() == 0.0 && *v <= u32::MAX as f64)
        .ok_or_else(|| ExportError::Manifest("the playback has no version".into()))? as u64;
    if !playback.get("layers").is_some_and(Value::is_array) {
        return Err(ExportError::Manifest("the playback has no layers".into()));
    }
    let (width, height, depth, colour, interlace) = png_header(package.atlas).ok_or_else(|| ExportError::Atlas("not a PNG".into()))?;
    if depth != 8 || colour != 6 || interlace != 0 {
        return Err(ExportError::Atlas("not 8-bit RGBA without interlace (docs/format.md §7)".into()));
    }
    if width == 0 || height == 0 {
        return Err(ExportError::Atlas("empty".into()));
    }
    // Where the manifest gives the atlas's size, it is this one's.
    if let Some(texture) = manifest.get("textures").and_then(Value::as_array).and_then(|t| t.first()) {
        let said = |key: &str| texture.get(key).and_then(Value::as_u64);
        if let (Some(w), Some(h)) = (said("width"), said("height"))
            && (w, h) != (u64::from(width), u64::from(height))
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

/// A frame's path: relative, `/`-separated, of letters, digits, `-`, `_` and `.`, ending `.png`, with no part that is
/// empty or only dots. Anything else could land outside `frames/` or mean different files on different systems.
fn safe_frame_path(path: &str) -> bool {
    path.ends_with(".png")
        && path.len() <= 200
        && path.split('/').all(|part| !part.is_empty() && !part.chars().all(|c| c == '.') && part.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.')))
}

/// Every frame the index names, in its order; each once.
fn frame_paths(index: &Value) -> Result<Vec<String>, ExportError> {
    let clips = index.get("clips").and_then(Value::as_array).ok_or_else(|| ExportError::Frames("index.json has no clips".into()))?;
    let mut paths = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for clip in clips {
        let name = clip.get("name").and_then(Value::as_str).filter(|n| !n.is_empty()).ok_or_else(|| ExportError::Frames("a clip has no name".into()))?;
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
    Ok(paths)
}

/// The clips' names, once the index and the files agree: every file named is there once, each a PNG of the size the
/// index gives, and no file is there that the index does not name.
fn check_frames(frames: &Frames) -> Result<Vec<String>, ExportError> {
    let index = parse_index(&frames.index)?;
    let size = |key: &str| index.get(key).and_then(Value::as_u64).filter(|v| (1..=16384).contains(v)).map(|v| v as u32);
    let (Some(width), Some(height)) = (size("width"), size("height")) else {
        return Err(ExportError::Frames("index.json has no width and height".into()));
    };
    if !index.get("fps").and_then(Value::as_f64).is_some_and(|fps| fps > 0.0 && fps <= 240.0) {
        return Err(ExportError::Frames("index.json has no fps".into()));
    }
    let named = frame_paths(&index)?;
    let mut given = std::collections::HashMap::new();
    for (path, bytes) in &frames.files {
        if given.insert(path.as_str(), bytes).is_some() {
            return Err(ExportError::Frames(format!("{path} is given twice")));
        }
    }
    for path in &named {
        let bytes = given.remove(path.as_str()).ok_or_else(|| ExportError::Frames(format!("{path} is named but not given")))?;
        match png_header(bytes) {
            Some((w, h, 8, 6, _)) if (w, h) == (width, height) => {}
            Some((w, h, ..)) => return Err(ExportError::Frames(format!("{path} is {w}×{h} (or not 8-bit RGBA), the index says {width}×{height}"))),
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
