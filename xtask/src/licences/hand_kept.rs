//! The entries that are kept by hand: the models and voices of
//! `crates/voice/models.toml`, and `bundled.toml` (fonts, icons, sounds and
//! native libraries).
//!
//! The structs are small copies of the fields this list needs. This crate
//! must not depend on `heem-voice`, which builds sherpa-onnx and espeak-ng.

use super::texts::{TextRegistry, licence_ids};
use super::{Entry, EntryGroup};
use serde::Deserialize;
use std::collections::BTreeSet;
use std::path::Path;

const BUNDLED: &str = include_str!("bundled.toml");

#[derive(Deserialize)]
struct ModelsFile {
    catalogue_models: Vec<CatalogueModel>,
}

#[derive(Deserialize)]
struct CatalogueModel {
    model_key: String,
    model_kind: String,
    display_name: String,
    publisher_name: String,
    publisher_link: String,
    licence_name: String,
    licence_statement: Option<String>,
    copyright_lines: Vec<String>,
}

#[derive(Deserialize)]
struct BundledFile {
    bundled_entries: Vec<BundledEntry>,
}

#[derive(Deserialize)]
struct BundledEntry {
    entry_group: EntryGroup,
    entry_name: String,
    entry_version: Option<String>,
    publisher_name: String,
    publisher_link: String,
    licence_name: String,
    licence_statement: Option<String>,
    copyright_lines: Vec<String>,
    /// The npm package this entry stands for: it is not listed a second time.
    npm_package: Option<String>,
}

/// One entry of the list, from the fields both files share.
#[allow(clippy::too_many_arguments)]
fn entry(
    registry: &mut TextRegistry,
    owner_key: &str,
    group: EntryGroup,
    name: String,
    version: Option<String>,
    publisher_name: String,
    source_link: String,
    licence_name: String,
    licence_statement: Option<String>,
    copyright_lines: Vec<String>,
    model_kind: Option<String>,
) -> Result<Entry, String> {
    let licence_text_keys = match licence_statement {
        Some(statement) => vec![registry.statement(&licence_name, owner_key, &statement)],
        None => licence_ids(&licence_name)
            .iter()
            .map(|id| registry.key_for(id, None, &name))
            .collect::<Result<Vec<_>, _>>()?,
    };
    Ok(Entry {
        entry_group: group,
        entry_name: name,
        entry_version: version,
        publisher_name,
        source_link,
        licence_name,
        copyright_lines,
        licence_text_keys,
        model_kind,
    })
}

/// The models and voices of the catalogue.
pub fn model_entries(catalogue: &Path, registry: &mut TextRegistry) -> Result<Vec<Entry>, String> {
    let text = std::fs::read_to_string(catalogue).map_err(|e| {
        format!(
            "cannot read the model catalogue {}: {e}. It is part of the pull request \
             \"Models and notices 2: catalogue\"; without it the list has no models.",
            catalogue.display()
        )
    })?;
    let file: ModelsFile =
        toml::from_str(&text).map_err(|e| format!("{}: {e}", catalogue.display()))?;
    file.catalogue_models
        .into_iter()
        .map(|model| {
            entry(
                registry,
                &model.model_key,
                EntryGroup::ModelsAndVoices,
                model.display_name,
                None,
                model.publisher_name,
                model.publisher_link,
                model.licence_name,
                model.licence_statement,
                model.copyright_lines,
                Some(model.model_kind),
            )
        })
        .collect()
}

/// The fonts, icons, sounds and native libraries, and the npm packages they
/// stand for.
pub fn bundled_entries(
    registry: &mut TextRegistry,
) -> Result<(Vec<Entry>, BTreeSet<String>), String> {
    let file: BundledFile =
        toml::from_str(BUNDLED).map_err(|e| format!("xtask/src/licences/bundled.toml: {e}"))?;
    let mut listed_packages = BTreeSet::new();
    let mut entries = Vec::new();
    for bundled in file.bundled_entries {
        listed_packages.extend(bundled.npm_package);
        let owner_key = bundled.entry_name.to_lowercase().replace(' ', "-");
        entries.push(entry(
            registry,
            &owner_key,
            bundled.entry_group,
            bundled.entry_name,
            bundled.entry_version,
            bundled.publisher_name,
            bundled.publisher_link,
            bundled.licence_name,
            bundled.licence_statement,
            bundled.copyright_lines,
            None,
        )?);
    }
    Ok((entries, listed_packages))
}
