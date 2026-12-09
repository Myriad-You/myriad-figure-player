//! `myriad-figure-export [--zip] [--frames <dir>] [--name <name>] [--package-id <id>] <package dir> <out>`
//!
//! Writes the package in `<package dir>` (its `manifest.json` and `atlas.png`) out as a bundle for game engines
//! (docs/engine-export.md): into the new folder `<out>`, or with `--zip` into the zip file `<out>`. `--frames` adds
//! the sequence frames in `<dir>` (its `index.json` and the files it names). Prints where the bundle went.

use std::path::PathBuf;

use myriad_figure_export::{Frames, Options, Package, bundle, safe_name, write_dir, write_zip_file};

const USAGE: &str = "usage: myriad-figure-export [--zip] [--frames <dir>] [--name <name>] [--package-id <id>] <package dir> <out>";

fn main() -> std::process::ExitCode {
    match run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("myriad-figure-export: {error}");
            std::process::ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let (mut zip, mut frames, mut name, mut package_id, mut paths) = (false, None, None, None, Vec::new());
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--zip" => zip = true,
            "--frames" => frames = Some(PathBuf::from(args.next().ok_or(USAGE)?)),
            "--name" => name = Some(args.next().ok_or(USAGE)?),
            "--package-id" => package_id = Some(args.next().ok_or(USAGE)?),
            "-h" | "--help" => {
                println!("{USAGE}");
                return Ok(());
            }
            _ if arg.starts_with("--") => return Err(format!("unknown option {arg}\n{USAGE}").into()),
            _ => paths.push(PathBuf::from(arg)),
        }
    }
    let [package, out] = paths.as_slice() else {
        return Err(USAGE.into());
    };
    let manifest = std::fs::read(package.join("manifest.json"))?;
    let atlas = std::fs::read(package.join("atlas.png"))?;
    let frames = frames.map(|dir| Frames::read_dir(&dir)).transpose()?;
    // Unnamed, the bundle is called after the package's folder.
    let name = name.unwrap_or_else(|| package.canonicalize().ok().and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned())).unwrap_or_default());
    let options = Options { name: &name, package_id: package_id.as_deref(), frames: frames.as_ref() };
    let files = bundle(Package { manifest: &manifest, atlas: &atlas }, &options)?;
    if zip {
        write_zip_file(&files, &safe_name(&name), out)?;
    } else {
        write_dir(&files, out)?;
    }
    println!("{}", out.display());
    Ok(())
}
