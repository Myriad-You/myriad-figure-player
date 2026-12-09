//! Applies a record to a package on disk: `apply <manifest.json> <atlas.png> <record.json> <base id> <out dir>`. Writes the new
//! manifest.json (and atlas.png, when a step touched pixels) into the out dir and prints each step's outcome.

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [manifest, atlas, record, base, out] = args.as_slice() else {
        return Err("usage: apply <manifest.json> <atlas.png> <record.json> <base id> <out dir>".into());
    };
    let record: myriad_figure_edit::EditRecord = serde_json::from_slice(&std::fs::read(record)?)?;
    let atlas_bytes = std::fs::read(atlas)?;
    let edited = myriad_figure_edit::apply(&std::fs::read(manifest)?, &atlas_bytes, &record, base)?;
    std::fs::create_dir_all(out)?;
    std::fs::write(format!("{out}/manifest.json"), &edited.manifest)?;
    std::fs::write(format!("{out}/atlas.png"), edited.atlas.as_deref().unwrap_or(&atlas_bytes))?;
    println!("{}", serde_json::to_string(&edited.outcomes)?);
    Ok(())
}
