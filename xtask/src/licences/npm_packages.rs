//! The TypeScript packages of the list: the root package and every workspace
//! package, and every package of every lockfile of the repository: the
//! `bun.lock` of the workspace and the `package-lock.json` of an npm project
//! of its own (`figures/tools/external`). The lockfile says which packages
//! and versions there are, on every platform, optional and peer packages
//! included, each version once. What a package says about itself (licence,
//! author, licence files) is read from where it is installed.

use super::texts::{PackageInfo, TextRegistry, package_texts};
use super::{Entry, EntryGroup, OWN_LINK, OWN_PUBLISHER};
use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

fn read_package_json(folder: &Path) -> Option<Value> {
    let text = std::fs::read_to_string(folder.join("package.json")).ok()?;
    serde_json::from_str(&text).ok()
}

/// The folders of the workspace packages named by the `workspaces` of the
/// root `package.json`. A pattern is a folder, or a folder and `/*`.
fn workspace_folders(root: &Path) -> Result<Vec<PathBuf>, String> {
    let root_json = read_package_json(root)
        .ok_or_else(|| format!("cannot read {}", root.join("package.json").display()))?;
    let patterns = match &root_json["workspaces"] {
        Value::Array(list) => list.clone(),
        Value::Object(map) => map
            .get("packages")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default(),
        _ => Vec::new(),
    };
    let mut folders = Vec::new();
    for pattern in patterns.iter().filter_map(Value::as_str) {
        if let Some(parent) = pattern.strip_suffix("/*") {
            let Ok(children) = std::fs::read_dir(root.join(parent)) else {
                continue;
            };
            let mut children: Vec<PathBuf> = children.flatten().map(|c| c.path()).collect();
            children.sort();
            folders.extend(
                children
                    .into_iter()
                    .filter(|c| c.join("package.json").is_file()),
            );
        } else if root.join(pattern).join("package.json").is_file() {
            folders.push(root.join(pattern));
        }
    }
    Ok(folders)
}

/// The npm projects of the repository that are not workspace packages: a
/// folder with a `package-lock.json` of its own. Folders of tools and of
/// builds are not looked into.
fn npm_projects(root: &Path, workspace: &[PathBuf]) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        if dir != root
            && !workspace.contains(&dir)
            && dir.join("package.json").is_file()
            && dir.join("package-lock.json").is_file()
        {
            found.push(dir.clone());
        }
        let Ok(children) = std::fs::read_dir(&dir) else {
            continue;
        };
        for child in children.flatten() {
            let name = child.file_name().to_string_lossy().to_string();
            let is_folder = child.file_type().is_ok_and(|kind| kind.is_dir());
            if is_folder
                && !name.starts_with('.')
                && !["node_modules", "target", "dist"].contains(&name.as_str())
            {
                stack.push(child.path());
            }
        }
    }
    found.sort();
    found
}

/// The text of a `bun.lock` as JSON: the lockfile is JSON with commas after
/// the last item of a list or an object.
fn strip_trailing_commas(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut in_string = false;
    let mut escaped = false;
    for (index, &c) in chars.iter().enumerate() {
        if in_string {
            out.push(c);
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                in_string = false;
            }
            continue;
        }
        if c == '"' {
            in_string = true;
        } else if c == ',' {
            let next = chars[index + 1..].iter().find(|c| !c.is_whitespace());
            if matches!(next, Some('}' | ']')) {
                continue;
            }
        }
        out.push(c);
    }
    out
}

/// Split `name@version` of a package id of `bun.lock`. The name of a scoped
/// package starts with `@`.
fn split_package_id(id: &str) -> Option<(&str, &str)> {
    let at = id.get(1..)?.find('@')? + 1;
    Some((&id[..at], &id[at + 1..]))
}

/// Every package and version of `bun.lock`, except the workspace packages.
/// A lockfile holds the packages of every platform, so those that are only
/// installed on another platform are in it too.
fn bun_locked(root: &Path) -> Result<Vec<(String, String)>, String> {
    let path = root.join("bun.lock");
    let text = std::fs::read_to_string(&path)
        .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    let json: Value = serde_json::from_str(&strip_trailing_commas(&text))
        .map_err(|e| format!("{}: {e}", path.display()))?;
    let packages = json["packages"]
        .as_object()
        .ok_or_else(|| format!("{} has no packages", path.display()))?;
    let mut locked = Vec::new();
    for (key, value) in packages {
        let id = value
            .get(0)
            .and_then(Value::as_str)
            .and_then(split_package_id)
            .ok_or_else(|| format!("bun.lock: cannot read the package id of {key}"))?;
        let (name, version) = id;
        if version.starts_with("workspace:") {
            continue;
        }
        if !version.starts_with(|c: char| c.is_ascii_digit()) {
            return Err(format!(
                "bun.lock: {name} comes from `{version}`, not from the registry; \
                 the licence list reads registry packages only"
            ));
        }
        locked.push((name.to_string(), version.to_string()));
    }
    Ok(locked)
}

/// Every package of a `package-lock.json`: name and version.
fn npm_locked(folder: &Path) -> Result<Vec<(String, String)>, String> {
    let path = folder.join("package-lock.json");
    let text = std::fs::read_to_string(&path)
        .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    let json: Value =
        serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    let packages = json["packages"].as_object().ok_or_else(|| {
        format!(
            "{} has no `packages`: make it with npm 7 or later",
            path.display()
        )
    })?;
    let mut locked = Vec::new();
    for (key, value) in packages {
        let Some((_, last)) = key.rsplit_once("node_modules/") else {
            continue;
        };
        if value["link"].as_bool() == Some(true) {
            continue;
        }
        let Some(version) = value["version"].as_str() else {
            continue;
        };
        let name = value["name"].as_str().unwrap_or(last);
        locked.push((name.to_string(), version.to_string()));
    }
    Ok(locked)
}

/// Every package installed in the `node_modules` of the given folders, by
/// name and version, with the folder it is in. The folders of any layout
/// are found: hoisted, nested, and the `.bun` folder of the isolated linker.
fn installed_packages(folders: &[PathBuf]) -> BTreeMap<(String, String), PathBuf> {
    fn scan(
        dir: &Path,
        found: &mut BTreeMap<(String, String), PathBuf>,
        seen: &mut BTreeSet<PathBuf>,
    ) {
        let Ok(children) = std::fs::read_dir(dir) else {
            return;
        };
        let mut children: Vec<PathBuf> = children.flatten().map(|c| c.path()).collect();
        children.sort();
        for path in children {
            let name = path
                .file_name()
                .map(|name| name.to_string_lossy().to_string())
                .unwrap_or_default();
            if name == ".bun" {
                if let Ok(stores) = std::fs::read_dir(&path) {
                    let mut stores: Vec<PathBuf> = stores.flatten().map(|s| s.path()).collect();
                    stores.sort();
                    for store in stores {
                        scan(&store.join("node_modules"), found, seen);
                    }
                }
            } else if name.starts_with('@') {
                if let Ok(scoped) = std::fs::read_dir(&path) {
                    let mut scoped: Vec<PathBuf> = scoped.flatten().map(|s| s.path()).collect();
                    scoped.sort();
                    for package in scoped {
                        register(&package, found, seen);
                    }
                }
            } else if !name.starts_with('.') {
                register(&path, found, seen);
            }
        }
    }
    fn register(
        path: &Path,
        found: &mut BTreeMap<(String, String), PathBuf>,
        seen: &mut BTreeSet<PathBuf>,
    ) {
        let real = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        if !seen.insert(real.clone()) {
            return;
        }
        if let Some(json) = read_package_json(&real)
            && let (Some(name), Some(version)) = (json["name"].as_str(), json["version"].as_str())
        {
            found
                .entry((name.to_string(), version.to_string()))
                .or_insert_with(|| real.clone());
        }
        scan(&real.join("node_modules"), found, seen);
    }

    let mut found = BTreeMap::new();
    let mut seen = BTreeSet::new();
    for folder in folders {
        scan(&folder.join("node_modules"), &mut found, &mut seen);
    }
    found
}

/// Where what a package says about itself comes from.
enum Source {
    /// The folder the package is installed in.
    Folder(PathBuf),
    /// For a package that no machine installs: the licence
    /// `not_installed.toml` names, and the vendored folder of its licence and
    /// notice files, when it ships any.
    NotInstalled(NotInstalled),
}

const NOT_INSTALLED: &str = include_str!("not_installed.toml");

#[derive(Deserialize)]
struct NotInstalledFile {
    not_installed_packages: Vec<NotInstalledPackage>,
}

#[derive(Deserialize)]
struct NotInstalledPackage {
    package_name: String,
    package_version: String,
    licence_name: String,
    vendored_folder: Option<String>,
}

/// A row of `not_installed.toml`: the licence, and the folder of the vendored
/// licence and notice files.
#[derive(Clone)]
pub struct NotInstalled {
    licence_name: String,
    vendored_folder: Option<PathBuf>,
}

/// The locked packages that no machine installs, by name and version, from
/// `not_installed.toml`.
pub fn not_installed_table() -> Result<BTreeMap<(String, String), NotInstalled>, String> {
    let file: NotInstalledFile = toml::from_str(NOT_INSTALLED)
        .map_err(|e| format!("xtask/src/licences/not_installed.toml: {e}"))?;
    let mut table = BTreeMap::new();
    for package in file.not_installed_packages {
        let key = (package.package_name, package.package_version);
        let row = NotInstalled {
            licence_name: package.licence_name,
            vendored_folder: package
                .vendored_folder
                .as_deref()
                .map(super::vendored_path)
                .transpose()?,
        };
        if table.insert(key.clone(), row).is_some() {
            return Err(format!(
                "xtask/src/licences/not_installed.toml lists {} {} twice",
                key.0, key.1
            ));
        }
    }
    Ok(table)
}

struct Package {
    name: String,
    version: String,
    source: Source,
    /// A package of the repository itself.
    own: bool,
}

/// The folders whose `node_modules` hold the packages: the root, every
/// workspace package and every npm project of its own.
fn package_folders(root: &Path) -> Result<(Vec<PathBuf>, Vec<PathBuf>), String> {
    let workspace = workspace_folders(root)?;
    let projects = npm_projects(root, &workspace);
    let mut folders = vec![root.to_path_buf()];
    folders.extend(workspace);
    folders.extend(projects.iter().cloned());
    Ok((folders, projects))
}

/// The packages that are listed by hand (`bundled.toml`, `npm_package`) are
/// left out here, so they appear once. `not_installed` is the table of
/// `not_installed.toml`.
pub fn entries(
    root: &Path,
    listed_by_hand: &BTreeSet<String>,
    not_installed: &BTreeMap<(String, String), NotInstalled>,
    registry: &mut TextRegistry,
) -> Result<Vec<Entry>, String> {
    let (package_folders, projects) = package_folders(root)?;

    // The packages of the repository: the root, every workspace package and
    // the root of every npm project of its own.
    let mut packages: BTreeMap<(String, String), Package> = BTreeMap::new();
    let mut own_names: BTreeSet<String> = BTreeSet::new();
    for folder in &package_folders {
        let Some(json) = read_package_json(folder) else {
            continue;
        };
        let Some(name) = json["name"].as_str() else {
            continue;
        };
        let version = json["version"].as_str().unwrap_or("").to_string();
        own_names.insert(name.to_string());
        packages.insert(
            (name.to_string(), version.clone()),
            Package {
                name: name.to_string(),
                version,
                source: Source::Folder(folder.clone()),
                own: true,
            },
        );
    }

    // Everything the lockfiles hold, each version once, with the command
    // that installs it.
    let mut locked: BTreeMap<(String, String), String> = BTreeMap::new();
    for (name, version) in bun_locked(root)? {
        locked
            .entry((name, version))
            .or_insert_with(|| "just install".to_string());
    }
    for project in &projects {
        let relative = project.strip_prefix(root).unwrap_or(project);
        for key in npm_locked(project)? {
            locked
                .entry(key)
                .or_insert_with(|| format!("(cd {} && npm ci)", relative.display()));
        }
    }

    // A package of `not_installed.toml` is listed with the licence it names
    // there and its vendored files, wherever it is installed. Any other
    // package is read from its folder, with its licence and notice files,
    // and the list fails when it is not installed: so the list does not
    // depend on the machine.
    let installed = installed_packages(&package_folders);
    let mut problems: Vec<String> = Vec::new();
    for ((name, version), install) in locked {
        if listed_by_hand.contains(&name) || own_names.contains(&name) {
            continue;
        }
        let key = (name.clone(), version.clone());
        let source = if let Some(row) = not_installed.get(&key) {
            Source::NotInstalled(row.clone())
        } else if let Some(folder) = installed.get(&key) {
            Source::Folder(folder.clone())
        } else {
            problems.push(format!("{name} {version}: not installed; run `{install}`"));
            continue;
        };
        packages.insert(
            key,
            Package {
                name,
                version,
                source,
                own: false,
            },
        );
    }
    if !problems.is_empty() {
        return Err(format!(
            "{} packages are in a lockfile and not installed on this machine, so their licence \
             and notice files cannot be read. Install them with the command named. A package \
             that no machine installs goes in xtask/src/licences/not_installed.toml.\n{}",
            problems.len(),
            problems.join("\n")
        ));
    }

    // In name and version order, so the key of a shared text does not depend
    // on the walk.
    packages
        .values()
        .map(|package| entry_of(package, registry))
        .collect()
}

fn entry_of(package: &Package, registry: &mut TextRegistry) -> Result<Entry, String> {
    let name = &package.name;
    let version = &package.version;
    let (json, folder) = match &package.source {
        Source::Folder(folder) => {
            let json = read_package_json(folder)
                .ok_or_else(|| format!("cannot read {}/package.json", folder.display()))?;
            // A package of the repository has the standard text of its
            // licence: the files in its folder are not notices of it.
            (json, (!package.own).then_some(folder.as_path()))
        }
        Source::NotInstalled(row) => (
            serde_json::json!({ "license": row.licence_name }),
            row.vendored_folder.as_deref(),
        ),
    };
    let expression = licence_expression(&json)
        .ok_or_else(|| format!("package {name} {version} has no licence field"))?;
    let (licence_text_keys, copyright_lines) = package_texts(
        registry,
        &PackageInfo::from_expression(name, &expression, folder),
    )?;
    let own = package.own;
    Ok(Entry {
        entry_group: EntryGroup::Libraries,
        entry_name: name.clone(),
        entry_version: (!version.is_empty()).then(|| version.clone()),
        publisher_name: publisher_name(&json).unwrap_or_else(|| {
            if own {
                OWN_PUBLISHER.to_string()
            } else {
                name.clone()
            }
        }),
        source_link: if own && json["repository"].is_null() && json["homepage"].is_null() {
            OWN_LINK.to_string()
        } else {
            source_link(&json, name)
        },
        licence_name: expression,
        copyright_lines,
        licence_text_keys,
        model_kind: None,
    })
}

fn licence_expression(json: &Value) -> Option<String> {
    match &json["license"] {
        Value::String(text) => Some(text.clone()),
        Value::Object(map) => map.get("type")?.as_str().map(str::to_string),
        _ => {
            let old: Vec<&str> = json["licenses"]
                .as_array()?
                .iter()
                .filter_map(|l| l["type"].as_str())
                .collect();
            (!old.is_empty()).then(|| old.join(" OR "))
        }
    }
}

/// The author's name, from `author` (a string or an object) or the first
/// maintainer.
fn publisher_name(json: &Value) -> Option<String> {
    let person = |value: &Value| -> Option<String> {
        let text = match value {
            Value::String(text) => text.clone(),
            Value::Object(map) => map.get("name")?.as_str()?.to_string(),
            _ => return None,
        };
        let name = text
            .split(['<', '('])
            .next()
            .unwrap_or("")
            .trim()
            .to_string();
        (!name.is_empty()).then_some(name)
    };
    person(&json["author"]).or_else(|| json["maintainers"].as_array()?.first().and_then(person))
}

/// The address of the source, made into an https address.
fn source_link(json: &Value, name: &str) -> String {
    let repository = match &json["repository"] {
        Value::String(text) => Some(text.clone()),
        Value::Object(map) => map.get("url").and_then(Value::as_str).map(str::to_string),
        _ => None,
    };
    let from_repository = repository.map(|raw| {
        let text = raw.trim().trim_start_matches("git+");
        let text = text
            .replace("git://", "https://")
            .replace("ssh://git@", "https://");
        let text = match text.strip_prefix("github:") {
            Some(path) => format!("https://github.com/{path}"),
            None if !text.contains(':') && text.matches('/').count() == 1 => {
                format!("https://github.com/{text}")
            }
            None => text,
        };
        text.trim_end_matches(".git")
            .trim_end_matches('/')
            .to_string()
    });
    from_repository
        .or_else(|| json["homepage"].as_str().map(str::to_string))
        .unwrap_or_else(|| format!("https://www.npmjs.com/package/{name}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every package of the repository's `bun.lock` that `just install` did
    /// not install is in `not_installed.toml`, and every package there is
    /// still locked. CI installs before the tests.
    #[test]
    fn not_installed_table_matches_the_lockfile() {
        let root = super::super::repository_root();
        assert!(
            root.join("node_modules").is_dir(),
            "run `just install` before this test: it compares bun.lock with what is installed"
        );
        let table = not_installed_table().unwrap();
        let (folders, _) = package_folders(&root).unwrap();
        let installed = installed_packages(&folders);
        let locked: BTreeSet<(String, String)> = bun_locked(&root).unwrap().into_iter().collect();
        let missing: Vec<String> = locked
            .iter()
            .filter(|key| !installed.contains_key(*key) && !table.contains_key(*key))
            .map(|(name, version)| format!("{name} {version}"))
            .collect();
        assert!(
            missing.is_empty(),
            "locked and not installed, missing from not_installed.toml: {missing:?}"
        );
        let stale: Vec<String> = table
            .keys()
            .filter(|key| !locked.contains(*key))
            .map(|(name, version)| format!("{name} {version}"))
            .collect();
        assert!(
            stale.is_empty(),
            "in not_installed.toml and no longer in bun.lock: {stale:?}"
        );
    }
}
