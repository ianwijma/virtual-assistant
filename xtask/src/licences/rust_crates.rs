//! The Rust crates of the list: every normal and build dependency of the
//! workspace members, found with `cargo metadata`.

use super::texts::{PackageInfo, TextRegistry, package_texts};
use super::{Entry, EntryGroup};
use cargo_metadata::{CargoOpt, DependencyKind, MetadataCommand, Package, PackageId};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// The workspace members that are build tools, not part of what is shipped.
const NOT_SHIPPED: &[&str] = &["heem-xtask"];

/// The version of the workspace, and its Rust dependencies.
pub fn entries(
    manifest: &Path,
    offline: bool,
    registry: &mut TextRegistry,
) -> Result<(String, Vec<Entry>), String> {
    let mut command = MetadataCommand::new();
    command
        .manifest_path(manifest)
        .features(CargoOpt::AllFeatures);
    if offline {
        command.other_options(vec!["--offline".to_string()]);
    }
    let metadata = command
        .exec()
        .map_err(|e| format!("cargo metadata failed for {}: {e}", manifest.display()))?;
    let resolve = metadata
        .resolve
        .as_ref()
        .ok_or("cargo metadata gave no dependency graph")?;

    let members: BTreeSet<&PackageId> = metadata.workspace_members.iter().collect();
    let by_id: BTreeMap<&PackageId, &Package> =
        metadata.packages.iter().map(|p| (&p.id, p)).collect();
    let nodes: BTreeMap<&PackageId, &cargo_metadata::Node> =
        resolve.nodes.iter().map(|n| (&n.id, n)).collect();

    let shipped_members: Vec<&Package> = metadata
        .workspace_packages()
        .into_iter()
        .filter(|p| !NOT_SHIPPED.contains(&p.name.as_str()))
        .collect();
    let version = shipped_members
        .first()
        .map(|p| p.version.to_string())
        .ok_or("the workspace has no member to take the version from")?;

    // Walk the graph along the normal and build edges.
    let mut seen: BTreeSet<&PackageId> = BTreeSet::new();
    let mut queue: Vec<&PackageId> = shipped_members.iter().map(|p| &p.id).collect();
    while let Some(id) = queue.pop() {
        let Some(node) = nodes.get(id) else { continue };
        for dep in &node.deps {
            let shipped = dep
                .dep_kinds
                .iter()
                .any(|kind| kind.kind != DependencyKind::Development);
            if shipped && seen.insert(&dep.pkg) {
                queue.push(&dep.pkg);
            }
        }
    }

    // In name order, so the key of a shared text does not depend on the walk.
    let mut packages: Vec<&Package> = Vec::new();
    for id in seen.into_iter().filter(|id| !members.contains(id)) {
        packages.push(
            by_id
                .get(id)
                .ok_or_else(|| format!("cargo metadata does not describe {id}"))?,
        );
    }
    packages.sort_by(|a, b| (&a.name, &a.version).cmp(&(&b.name, &b.version)));
    // Every crate that fails is reported, not only the first.
    let mut result = Vec::new();
    let mut problems = Vec::new();
    for package in packages {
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
    let expression = package
        .license
        .as_deref()
        .ok_or_else(|| format!("crate {name} {} has no licence field", package.version))?;
    let folder = package
        .manifest_path
        .parent()
        .ok_or_else(|| format!("crate {name} has no folder"))?;
    let (licence_text_keys, copyright_lines) = package_texts(
        registry,
        &PackageInfo {
            name: &name,
            licence_expression: expression,
            folder: folder.as_std_path(),
        },
    )?;
    let publisher_name = publisher_name(&package.authors).unwrap_or_else(|| name.clone());
    let source_link = package
        .repository
        .as_deref()
        .or(package.homepage.as_deref())
        .map(|link| {
            link.trim_end_matches('/')
                .trim_end_matches(".git")
                .to_string()
        })
        .unwrap_or_else(|| format!("https://crates.io/crates/{name}"));
    Ok(Entry {
        entry_group: EntryGroup::Libraries,
        entry_name: name,
        entry_version: Some(package.version.to_string()),
        publisher_name,
        source_link,
        licence_name: expression.replace('/', " OR "),
        copyright_lines,
        licence_text_keys,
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
