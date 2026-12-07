//! A part of the package as the app's capabilities read it (the package's `parts`).

use serde::Deserialize;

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
