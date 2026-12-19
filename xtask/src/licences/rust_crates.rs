//! The Rust crates of the list: every crate of every manifest, found with
//! `cargo metadata`. Nothing is left out: the crates of the repository
//! itself (xtask too), and every normal, build and development dependency,
//! on every platform and with every feature.

use super::texts::{CUSTOM_LICENCE, PackageInfo, TextRegistry, package_texts};
use super::{Entry, EntryGroup, OWN_LINK, OWN_PUBLISHER};
use cargo_metadata::{CargoOpt, MetadataCommand, Package};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// The version of the workspace, and every Rust crate of the given manifests.
/// The first manifest is the workspace; the others (the Tauri `src-tauri`
/// folders) are not members of it and have a graph of their own.
pub fn entries(
    manifests: &[PathBuf],
    offline: bool,
    registry: &mut TextRegistry,
) -> Result<(String, Vec<Entry>), String> {
    let mut version: Option<String> = None;
    // One package once, by name and version, however many graphs hold it.
    let mut packages: BTreeMap<(String, String), Package> = BTreeMap::new();
    for manifest in manifests {
        let mut command = MetadataCommand::new();
        command
            .manifest_path(manifest)
            .features(CargoOpt::AllFeatures);
        // `--locked`: the list is made from the lockfile as it is. Without it
        // cargo rewrites a `Cargo.lock` that is behind its manifest, and the
        // list would hold what is not committed.
        let mut options = vec!["--locked".to_string()];
        if offline {
            options.push("--offline".to_string());
        }
        command.other_options(options);
        let metadata = command.exec().map_err(|e| {
            format!(
                "cargo metadata failed for {}: {e}. A lockfile that is behind its \
                 manifest is refreshed by `cargo metadata --manifest-path <manifest>` \
                 without --locked, and committed.",
                manifest.display()
            )
        })?;
        let resolve = metadata
            .resolve
            .as_ref()
            .ok_or("cargo metadata gave no dependency graph")?;
        if version.is_none() {
            version = metadata
                .workspace_packages()
                .first()
                .map(|p| p.version.to_string());
        }
        let in_graph: BTreeSet<_> = resolve.nodes.iter().map(|node| &node.id).collect();
        for package in &metadata.packages {
            if in_graph.contains(&package.id) {
                packages
                    .entry((package.name.to_string(), package.version.to_string()))
                    .or_insert_with(|| package.clone());
            }
        }
    }
    let version = version.ok_or("the workspace has no member to take the version from")?;

    // In name order, so the key of a shared text does not depend on the walk.
    // Every crate that fails is reported, not only the first.
    let mut result = Vec::new();
    let mut problems = Vec::new();
    for package in packages.values() {
        match entry_of(package, registry) {
            Ok(entry) => result.push(entry),
            Err(problem) => problems.push(problem),
        }
    }
    if !problems.is_empty() {
        return Err(problems.join("\n"));
    }
    Ok((version, result))
}

fn entry_of(package: &Package, registry: &mut TextRegistry) -> Result<Entry, String> {
    let name = package.name.to_string();
    let folder = package
        .manifest_path
        .parent()
        .ok_or_else(|| format!("crate {name} has no folder"))?;
    // A crate of the repository (no registry source) names no author.
    let own = package.source.is_none();
    let folder = Some(folder.as_std_path());
    // A crate names its licence (`license`), a file with it (`license-file`),
    // or both. With only a file there is no licence id: the file is the text.
    let declared_file = package.license_file();
    let info = match (package.license.as_deref(), declared_file.as_ref()) {
        (Some(expression), _) => PackageInfo {
            declared_file: declared_file.as_ref().map(|file| file.as_std_path()),
            ..PackageInfo::from_expression(&name, expression, folder)
        },
        (None, Some(file)) => PackageInfo::custom(&name, folder, file.as_std_path()),
        (None, None) => {
            return Err(format!(
                "crate {name} {} has no licence field and no licence file",
                package.version
            ));
        }
    };
    let expression = package.license.as_deref().unwrap_or(CUSTOM_LICENCE);
    let (licence_text_keys, copyright_lines) = package_texts(registry, &info)?;
    let publisher_name = publisher_name(&package.authors).unwrap_or_else(|| {
        if own {
            OWN_PUBLISHER.to_string()
        } else {
            name.clone()
        }
    });
    let source_link = package
        .repository
        .as_deref()
        .or(package.homepage.as_deref())
        .map(|link| {
            link.trim_end_matches('/')
                .trim_end_matches(".git")
                .to_string()
        })
        .unwrap_or_else(|| {
            if own {
                OWN_LINK.to_string()
            } else {
                format!("https://crates.io/crates/{name}")
            }
        });
    Ok(Entry {
        entry_group: EntryGroup::Libraries,
        entry_name: name,
        entry_version: Some(package.version.to_string()),
        publisher_name,
        source_link,
        licence_name: expression.replace('/', " OR "),
        copyright_lines,
        licence_text_keys,
        model_kind: None,
    })
}

/// The author names of a crate, without their e-mail addresses.
fn publisher_name(authors: &[String]) -> Option<String> {
    let names: Vec<String> = authors
        .iter()
        .map(|author| author.split('<').next().unwrap_or("").trim().to_string())
        .filter(|name| !name.is_empty())
        .collect();
    if names.is_empty() {
        None
    } else {
        Some(names.join(", "))
    }
}

/// The manifests to read: the workspace, and every `src-tauri` folder under
/// `apps` and `packages` (they are not workspace members).
pub fn manifests(root: &Path) -> Vec<PathBuf> {
    let mut found = vec![root.join("Cargo.toml")];
    let mut stack: Vec<PathBuf> = ["apps", "packages"]
        .iter()
        .map(|folder| root.join(folder))
        .collect();
    let mut tauri: Vec<PathBuf> = Vec::new();
    while let Some(dir) = stack.pop() {
        let Ok(children) = std::fs::read_dir(&dir) else {
            continue;
        };
        for child in children.flatten() {
            let path = child.path();
            let name = child.file_name();
            if name == "node_modules" || name == "target" || !path.is_dir() {
                continue;
            }
            if name == "src-tauri" {
                if path.join("Cargo.toml").is_file() {
                    tauri.push(path.join("Cargo.toml"));
                }
            } else {
                stack.push(path);
            }
        }
    }
    tauri.sort();
    found.extend(tauri);
    found
}
