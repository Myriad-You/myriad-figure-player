//! A part of the package as the app's capabilities read it (the package's `parts`).

use serde::Deserialize;
use serde_json::value::RawValue;

use crate::package::{loose, loose_fields};

/// A part of the package (`parts`): which slot it fills, and as which variant.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Part {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub slot: Option<String>,
    #[serde(default)]
    pub variant: Option<String>,
}

impl Part {
    /// The manifest's `parts`: none if it is no list. Whichever of a part's fields is of another type is as if not
    /// written, and a part that is no object has none of them.
    pub(crate) fn loose(parts: Option<&RawValue>) -> Vec<Part> {
        let parts: Vec<&RawValue> = parts.and_then(loose).unwrap_or_default();
        let part = |json: &&RawValue| {
            let fields = loose_fields(json)?;
            let text = |key: &str| fields.get(key).and_then(|json| loose::<String>(json));
            Some(Part { id: text("id").unwrap_or_default(), slot: text("slot"), variant: text("variant") })
        };
        parts.iter().map(|json| part(json).unwrap_or_default()).collect()
    }
}
