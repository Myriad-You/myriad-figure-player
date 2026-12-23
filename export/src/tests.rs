use super::*;
use serde_json::json;

fn png(width: u32, height: u32) -> Vec<u8> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(&vec![0u8; (width * height * 4) as usize]).unwrap();
    writer.finish().unwrap();
    out
}

fn manifest() -> Vec<u8> {
    serde_json::to_vec(&json!({
        "schemaVersion": 1,
        "textures": [{ "id": "atlas", "width": 16, "height": 8 }],
        "anime25dPlayback": { "version": 7, "layers": [] }
    }))
    .unwrap()
}

fn frames() -> Frames {
    let index = json!({
        "framesVersion": 1, "fps": 30, "width": 4, "height": 6,
        "clips": [
            { "name": "idle", "loop": true, "frames": ["idle/0000.png", "idle/0001.png"] },
            { "name": "blink", "loop": false, "frames": ["blink/0000.png", "idle/0000.png"] }
        ]
    });
    Frames {
        index: serde_json::to_vec(&index).unwrap(),
        files: ["idle/0000.png", "idle/0001.png", "blink/0000.png"].iter().map(|p| (p.to_string(), png(4, 6))).collect(),
    }
}

fn file<'a, 'b>(files: &'a [File<'b>], path: &str) -> &'a File<'b> {
    files.iter().find(|f| f.path == path).unwrap_or_else(|| panic!("no {path}"))
}

#[test]
fn a_bundle_holds_the_package_as_given_its_parameters_and_the_players_license() {
    let (manifest, atlas) = (manifest(), png(16, 8));
    let files = bundle(Package { manifest: &manifest, atlas: &atlas }, &Options { name: "Mira", package_id: Some("abc"), frames: None }).unwrap();
    let paths: Vec<&str> = files.iter().map(|f| f.path.as_str()).collect();
    assert_eq!(paths, ["bundle.json", "LICENSE.txt", "NOTICE.txt", "README.md", "figure/atlas.png", "figure/manifest.json", "parameters.json"]);
    assert_eq!(*file(&files, "figure/manifest.json").bytes, *manifest);
    assert_eq!(*file(&files, "figure/atlas.png").bytes, *atlas);
    // The package's bytes are borrowed, not copied.
    assert!(matches!(file(&files, "figure/atlas.png").bytes, Cow::Borrowed(_)));
    // docs/driver.json as it is, and what the native core does not carry as its `engineCore`.
    let given: Value = serde_json::from_slice(&file(&files, "parameters.json").bytes).unwrap();
    let mut driver: Value = serde_json::from_str(DRIVER_MANIFEST).unwrap();
    driver["engineCore"] = serde_json::from_str(ENGINE_SUPPORT).unwrap();
    assert_eq!(given, driver);
    let text = std::str::from_utf8(&file(&files, "parameters.json").bytes).unwrap();
    assert!(text.starts_with(DRIVER_MANIFEST.replace("\r\n", "\n").trim_end().strip_suffix('}').unwrap().trim_end()));
    assert!(!text.contains('\r') && text.ends_with("\n  }\n}\n"));
    assert!(String::from_utf8_lossy(&file(&files, "LICENSE.txt").bytes).starts_with("MIT License"));

    let index: Value = serde_json::from_slice(&files[0].bytes).unwrap();
    assert_eq!(index["format"], BUNDLE_FORMAT);
    assert_eq!(index["bundleVersion"], 1);
    assert_eq!(index["name"], "Mira");
    assert_eq!(index["packageId"], "abc");
    assert_eq!(index["figure"], json!({ "manifest": "figure/manifest.json", "atlas": "figure/atlas.png", "playbackVersion": 7, "atlasWidth": 16, "atlasHeight": 8 }));
    assert_eq!(index["frames"], Value::Null);
    assert_eq!(index["license"]["player"], "MIT");
    // Every other file is listed with its size and digest; the index is not listed in itself.
    let listed = index["files"].as_array().unwrap();
    assert_eq!(listed.len(), files.len() - 1);
    for (entry, f) in listed.iter().zip(&files[1..]) {
        assert_eq!(entry["path"], f.path.as_str());
        assert_eq!(entry["bytes"], f.bytes.len());
        assert_eq!(entry["sha256"], hex(&Sha256::digest(&f.bytes)));
    }
}

#[test]
fn the_parameters_are_the_drivers_every_number_with_a_rest_inside_its_range() {
    let parameters: Value = serde_json::from_str(DRIVER_MANIFEST).unwrap();
    assert_eq!(parameters["version"], 1);
    let numbers = parameters["numbers"].as_array().unwrap();
    assert!(numbers.len() >= 70);
    let mut names = std::collections::HashSet::new();
    for n in numbers {
        let name = n["name"].as_str().unwrap();
        assert!(names.insert(name), "{name} twice");
        let (rest, min, max) = (n["rest"].as_f64().unwrap(), n["min"].as_f64().unwrap(), n["max"].as_f64().unwrap());
        assert!(min < max && (min..=max).contains(&rest), "{name}");
    }
    for s in parameters["switches"].as_array().unwrap() {
        assert!(names.insert(s["name"].as_str().unwrap()) && s["rest"].is_boolean());
    }
    // What the native core does not carry names only numbers the list has.
    let support: Value = serde_json::from_str(ENGINE_SUPPORT).unwrap();
    assert_eq!(support["version"], 1);
    for part in support["unsupported"].as_array().unwrap() {
        assert!(part["name"].is_string() && part["about"].is_string());
        for n in part["numbers"].as_array().unwrap().iter().chain(part["switches"].as_array().unwrap()) {
            assert!(names.contains(n.as_str().unwrap()), "{n}");
        }
    }
}

#[test]
fn frames_go_under_frames_once_each_and_the_index_names_the_clips() {
    let (manifest, atlas, frames) = (manifest(), png(16, 8), frames());
    let files = bundle(Package { manifest: &manifest, atlas: &atlas }, &Options { name: "", package_id: None, frames: Some(&frames) }).unwrap();
    let under: Vec<&str> = files.iter().filter(|f| f.path.starts_with("frames/")).map(|f| f.path.as_str()).collect();
    assert_eq!(under, ["frames/blink/0000.png", "frames/idle/0000.png", "frames/idle/0001.png", "frames/index.json"]);
    let index: Value = serde_json::from_slice(&files[0].bytes).unwrap();
    assert_eq!(index["name"], "figure");
    assert_eq!(index["frames"], json!({ "index": "frames/index.json", "clips": ["idle", "blink"] }));
}

#[test]
fn frames_that_do_not_agree_with_their_index_are_refused() {
    let (manifest, atlas) = (manifest(), png(16, 8));
    let refused = |frames: Frames| {
        let made = bundle(Package { manifest: &manifest, atlas: &atlas }, &Options { frames: Some(&frames), ..Default::default() });
        match made {
            Err(ExportError::Frames(message)) => message,
            other => panic!("{other:?}"),
        }
    };
    let mut missing = frames();
    missing.files.pop();
    assert!(refused(missing).contains("blink/0000.png is named but not given"));
    let mut extra = frames();
    extra.files.push(("idle/0009.png".into(), png(4, 6)));
    assert!(refused(extra).contains("does not name it"));
    let mut sized = frames();
    sized.files[0].1 = png(5, 6);
    assert!(refused(sized).contains("5×6"));
    let mut twice = frames();
    twice.files.push(twice.files[0].clone());
    assert!(refused(twice).contains("given twice"));
    for path in ["../x.png", "/x.png", "a//b.png", "a/../b.png", "x.PNG", "Idle/0000.png", "a\\b.png", "a b.png", "./x.png", "a./x.png", ".a/x.png", "con.png", "aux/0.png", "lpt1/x.png", "Com3.png"] {
        let mut odd = frames();
        let mut index: Value = serde_json::from_slice(&odd.index).unwrap();
        index["clips"][0]["frames"][0] = json!(path);
        odd.index = serde_json::to_vec(&index).unwrap();
        assert!(refused(odd).contains("not a plain .png path"), "{path}");
    }
    let with_index = |index: Value| {
        let mut odd = frames();
        odd.index = serde_json::to_vec(&index).unwrap();
        refused(odd)
    };
    let base: Value = serde_json::from_slice(&frames().index).unwrap();
    // A frame that is a folder of another, or under index.json, could not be written beside it.
    let mut folder = base.clone();
    folder["clips"][1]["frames"] = json!(["idle/0000.png/a.png"]);
    assert!(with_index(folder).contains("both a frame and a folder"));
    let mut under = base.clone();
    under["clips"][1]["frames"] = json!(["index.json/a.png"]);
    assert!(with_index(under).contains("under index.json"));
    let mut same = base.clone();
    same["clips"][1]["name"] = json!("idle");
    assert!(with_index(same).contains("two clips are named idle"));
    let mut unsaid = base.clone();
    unsaid["clips"][0].as_object_mut().unwrap().remove("loop");
    assert!(with_index(unsaid).contains("whether it loops"));
    let mut fps = base.clone();
    fps["fps"] = json!(0);
    assert!(with_index(fps).contains("fps"));
    let mut versioned = frames();
    versioned.index = serde_json::to_vec(&json!({ "framesVersion": 2, "clips": [] })).unwrap();
    assert!(refused(versioned).contains("framesVersion 1"));
}

#[test]
fn a_package_that_is_not_one_is_refused() {
    let atlas = png(16, 8);
    let made = |manifest: Value, atlas: &[u8]| bundle(Package { manifest: &serde_json::to_vec(&manifest).unwrap(), atlas }, &Options::default()).err();
    assert!(matches!(made(json!({}), &atlas), Some(ExportError::Manifest(_))));
    assert!(matches!(made(json!({ "anime25dPlayback": { "version": "7", "layers": [] } }), &atlas), Some(ExportError::Manifest(_))));
    assert!(matches!(made(json!({ "anime25dPlayback": { "version": 7.5, "layers": [] } }), &atlas), Some(ExportError::Manifest(_))));
    assert!(matches!(made(json!({ "anime25dPlayback": { "version": 7 } }), &atlas), Some(ExportError::Manifest(_))));
    // A version is read by its value however written (docs/format.md §3.1); one the player does not read is refused.
    assert_eq!(made(json!({ "anime25dPlayback": { "version": 8.0, "layers": [] } }), &atlas), None);
    for version in [9, 10] {
        let manifest = serde_json::to_vec(&json!({ "anime25dPlayback": { "version": version, "layers": [], "drawing": { "version": 1, "ownFace": { "version": 1 } } } })).unwrap();
        let files = bundle(Package { manifest: &manifest, atlas: &atlas }, &Options::default()).unwrap();
        let index: Value = serde_json::from_slice(&files[0].bytes).unwrap();
        assert_eq!(index["figure"]["playbackVersion"], version);
        assert_eq!(file(&files, "figure/manifest.json").bytes, manifest, "the package goes in as it is, whatever it says of its drawing");
    }
    assert!(matches!(made(json!({ "anime25dPlayback": { "version": 11, "layers": [] } }), &atlas), Some(ExportError::Manifest(m)) if m.contains("not one the player reads")));
    assert!(matches!(made(json!({ "anime25dPlayback": { "version": 6, "layers": [] } }), &atlas), Some(ExportError::Manifest(_))));
    let playback = json!({ "anime25dPlayback": { "version": 7, "layers": [] } });
    assert!(matches!(made(playback.clone(), b"GIF89a"), Some(ExportError::Atlas(_))));
    let mut grey = Vec::new();
    let mut encoder = png::Encoder::new(&mut grey, 2, 2);
    encoder.set_color(png::ColorType::Grayscale);
    encoder.write_header().unwrap().write_image_data(&[0; 4]).unwrap();
    assert!(matches!(made(playback, &grey), Some(ExportError::Atlas(_))));
    assert!(matches!(bundle(Package { manifest: &manifest(), atlas: &png(8, 8) }, &Options::default()), Err(ExportError::Atlas(m)) if m.contains("the manifest says 16×8")));
}

/// The entries of a zip, read back from its central directory, each checked against its local header and CRC.
fn unzip(bytes: &[u8]) -> Vec<(String, Vec<u8>)> {
    let u16_at = |at: usize| u16::from_le_bytes([bytes[at], bytes[at + 1]]) as usize;
    let u32_at = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()) as usize;
    let end = bytes.len() - 22;
    assert_eq!(u32_at(end), 0x0605_4b50);
    let (count, mut at) = (u16_at(end + 10), u32_at(end + 16));
    let mut out = Vec::new();
    for _ in 0..count {
        assert_eq!(u32_at(at), 0x0201_4b50);
        let (crc, size, name_len, offset) = (u32_at(at + 16), u32_at(at + 20), u16_at(at + 28), u32_at(at + 42));
        let name = String::from_utf8(bytes[at + 46..at + 46 + name_len].to_vec()).unwrap();
        assert_eq!(u32_at(offset), 0x0403_4b50);
        assert_eq!((u32_at(offset + 14), u32_at(offset + 18), u16_at(offset + 26)), (crc, size, name_len));
        let data = bytes[offset + 30 + name_len..offset + 30 + name_len + size].to_vec();
        assert_eq!(zip::crc32(&data) as usize, crc);
        out.push((name, data));
        at += 46 + name_len;
    }
    out
}

#[test]
fn a_zip_holds_each_file_under_its_root_and_the_same_files_make_the_same_bytes() {
    assert_eq!(zip::crc32(b"123456789"), 0xcbf4_3926);
    let (manifest, atlas, frames) = (manifest(), png(16, 8), frames());
    let files = bundle(Package { manifest: &manifest, atlas: &atlas }, &Options { name: "Mira / 2", package_id: None, frames: Some(&frames) }).unwrap();
    let root = safe_name("Mira / 2");
    assert_eq!(root, "Mira _ 2");
    let zip = |root: &str| {
        let mut out = Vec::new();
        write_zip(&files, root, &mut out).map(|()| out)
    };
    let zipped = zip(&root).unwrap();
    let entries = unzip(&zipped);
    assert_eq!(entries.len(), files.len());
    for ((name, data), f) in entries.iter().zip(&files) {
        assert_eq!((name.as_str(), data.as_slice()), (format!("{root}/{}", f.path).as_str(), &*f.bytes));
    }
    assert_eq!(zip(&root).unwrap(), zipped);
    // A root that is not a plain folder name could put files outside where the zip is opened.
    for root in ["", "../x", "a/b", "/abs", "CON", " x", "x."] {
        assert_eq!(zip(root), Err(ExportError::Root(root.into())), "{root:?}");
    }
}

#[test]
fn a_folder_is_written_whole_and_never_over_one_that_is_there() {
    let base = std::env::temp_dir().join(format!("myriad-export-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    let (manifest, atlas, frames) = (manifest(), png(16, 8), frames());
    let files = bundle(Package { manifest: &manifest, atlas: &atlas }, &Options { frames: Some(&frames), ..Default::default() }).unwrap();
    let dir = base.join("Mira");
    assert_eq!(write_dir(&files, &dir).unwrap(), dir);
    for f in &files {
        assert_eq!(std::fs::read(dir.join(&f.path)).unwrap(), *f.bytes, "{}", f.path);
    }
    // The frames read back from the folder are the frames given.
    assert_eq!(Frames::read_dir(&dir.join("frames")).unwrap(), frames);
    assert_eq!(write_dir(&files, &dir), Err(ExportError::Exists(dir.clone())));
    // A zip file, likewise.
    let zip = base.join("Mira.zip");
    assert_eq!(write_zip_file(&files, "Mira", &zip).unwrap(), zip);
    assert_eq!(unzip(&std::fs::read(&zip).unwrap()).len(), files.len());
    assert_eq!(write_zip_file(&files, "Mira", &zip), Err(ExportError::Exists(zip.clone())));
    // A folder whose parent is not there is not made, and nothing is left of it.
    assert!(matches!(write_dir(&files, &base.join("no/such")), Err(ExportError::Io(_, std::io::ErrorKind::NotFound, _))));
    // Nothing is left beside them.
    let mut left: Vec<_> = std::fs::read_dir(&base).unwrap().map(|e| e.unwrap().file_name()).collect();
    left.sort();
    assert_eq!(left, ["Mira", "Mira.zip"]);
    std::fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_safe_name_is_a_plain_short_folder_name_on_every_system() {
    assert_eq!(safe_name("Mira / edited"), "Mira _ edited");
    assert_eq!(safe_name("  "), "figure");
    assert_eq!(safe_name("con"), "con_");
    assert_eq!(safe_name("COM1"), "COM1_");
    assert_eq!(safe_name("com0"), "com0_");
    assert_eq!(safe_name("LPT²"), "LPT²_");
    assert_eq!(safe_name("com10"), "com10");
    assert!(safe_name(&"𠀀".repeat(64)).len() <= 128);
    assert_eq!(safe_name("..."), "___");
    assert_eq!(safe_name(&"長".repeat(100)).chars().count(), 42);
    assert_eq!(safe_name(&"a".repeat(100)).chars().count(), 64);
    for name in ["Mira / edited", "con", "...", "  x  "] {
        assert_eq!(safe_name(&safe_name(name)), safe_name(name));
    }
}
