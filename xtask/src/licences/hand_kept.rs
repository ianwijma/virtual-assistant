//! The entries that are kept by hand: the models and voices of
//! `crates/voice/models.toml`, and `bundled.toml` (fonts, icons, sounds and
//! native libraries).
//!
//! The structs are small copies of the fields this list needs. This crate
//! must not depend on `heem-voice`, which builds sherpa-onnx and espeak-ng.

use super::texts::{TextRegistry, licence_terms};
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
    /// More notices that come with the entry, each with a text of its own:
    /// the licence of a part that is under another licence than the rest.
    /// They are listed after the licence of the entry.
    #[serde(default)]
    licence_notices: Vec<LicenceNotice>,
}

/// The text is given in `licence_statement`, or for a long upstream file in
/// `licence_statement_file`: a path in `xtask/src/licences/vendored/`.
#[derive(Deserialize)]
struct LicenceNotice {
    licence_name: String,
    licence_statement: Option<String>,
    licence_statement_file: Option<String>,
}

impl LicenceNotice {
    fn text(&self) -> Result<String, String> {
        match (&self.licence_statement, &self.licence_statement_file) {
            (Some(text), None) => Ok(text.clone()),
            (None, Some(file)) => {
                let path = super::vendored_path(file)?;
                std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))
            }
            _ => Err(format!(
                "bundled.toml: the notice {} needs either licence_statement or \
                 licence_statement_file",
                self.licence_name
            )),
        }
    }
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
    licence_notices: &[LicenceNotice],
    copyright_lines: Vec<String>,
    model_kind: Option<String>,
) -> Result<Entry, String> {
    let mut licence_text_keys = match licence_statement {
        Some(statement) => vec![registry.statement(&licence_name, owner_key, &statement)],
        None => licence_terms(&licence_name)
            .iter()
            .map(|term| registry.key_for(term, None, &name, &[]))
            .collect::<Result<Vec<_>, _>>()?,
    };
    let mut licence_name = licence_name;
    for notice in licence_notices {
        let key = registry.statement(&notice.licence_name, owner_key, &notice.text()?);
        if !licence_text_keys.contains(&key) {
            licence_text_keys.push(key);
        }
        licence_name = format!("{licence_name} and {}", notice.licence_name);
    }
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
                &[],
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
        // The name of the entry as a key: `libucd (ucd-tools)` is `libucd-ucd-tools`.
        let owner_key = bundled
            .entry_name
            .to_lowercase()
            .split(|c: char| !c.is_alphanumeric() && c != '.')
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join("-");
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
            &bundled.licence_notices,
            bundled.copyright_lines,
            None,
        )?);
    }
    Ok((entries, listed_packages))
}
