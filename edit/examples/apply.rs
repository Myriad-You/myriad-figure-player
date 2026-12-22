//! Applies a record to a package on disk:
//! `apply <manifest.json> <atlas.png> <record.json> <base id> <out dir> [image.png …]`. The images are those the record
//! names (`add`'s and `replace`'s `image`, `assign`'s and `region`'s `mask`), each found by the SHA-256 of its bytes. Writes the
//! new manifest.json (and atlas.png, when a step touched pixels) into the out dir and prints each step's outcome.

use std::collections::BTreeMap;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [manifest, atlas, record, base, out, images @ ..] = args.as_slice() else {
        return Err("usage: apply <manifest.json> <atlas.png> <record.json> <base id> <out dir> [image.png …]".into());
    };
    let record: myriad_figure_edit::EditRecord = serde_json::from_slice(&std::fs::read(record)?)?;
    let mut store = BTreeMap::new();
    for path in images {
        let bytes = std::fs::read(path)?;
        store.insert(myriad_figure_edit::image_id(&bytes), bytes);
    }
    let atlas_bytes = std::fs::read(atlas)?;
    let edited = myriad_figure_edit::apply_with_images(&std::fs::read(manifest)?, &atlas_bytes, &record, base, &store)?;
    std::fs::create_dir_all(out)?;
    std::fs::write(format!("{out}/manifest.json"), &edited.manifest)?;
    std::fs::write(format!("{out}/atlas.png"), edited.atlas.as_deref().unwrap_or(&atlas_bytes))?;
    println!("{}", serde_json::to_string(&edited.outcomes)?);
    Ok(())
}
