//! The assistant's character record, as the server sends it: which figure the assistant has and
//! the person's choices (voice/character.md, figure/figure-data.md).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// The character of one assistant. An assistant may have no figure.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CharacterRecord {
    /// The figure the assistant has, if any.
    pub figure: Option<FigureReference>,
}

/// Which figure an assistant has, and the person's option choices.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FigureReference {
    /// The figure's id, such as `butterfly`.
    pub id: String,
    /// The version of the figure package.
    pub version: String,
    /// The hash of the figure package.
    pub hash: String,
    /// Option name to choice name, such as `colour` to `gold`.
    #[serde(default)]
    pub options: BTreeMap<String, String>,
}
