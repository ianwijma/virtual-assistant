//! The TypeScript packages of the list: the root package and every workspace
//! package, and every package of every lockfile of the repository: the
//! `bun.lock` of the workspace and the `package-lock.json` of an npm project
//! of its own (`figures/tools/external`). The lockfile says which packages
//! and versions there are, on every platform, optional and peer packages
//! included, each version once. What a package says about itself (licence,
//! author, licence files) is read from where it is installed.

use super::texts::{PackageInfo, TextRegistry, package_texts};
use super::{Entry, EntryGroup, OWN_LINK, OWN_PUBLISHER};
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

/// Every package of a `package-lock.json`: name, version and, when the
/// lockfile says so, its licence.
fn npm_locked(folder: &Path) -> Result<Vec<(String, String, Option<String>)>, String> {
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
        let licence = value["license"].as_str().map(str::to_string);
        locked.push((name.to_string(), version.to_string(), licence));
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
    /// The fields of its `package.json`, for a package that is not installed
    /// on this machine: from the lockfile (the licence) or the npm registry.
    Manifest(Value),
}

/// The manifest of one version of a package, from the npm registry. A
/// lockfile of `bun` holds no licences, and some packages it locks can be
/// installed nowhere (`"cpu": "none"`, a wasm package that is bundled into
/// another), so the licence a package declares is read from where it is
/// published. Needs the network and `curl`.
fn registry_manifest(name: &str, version: &str) -> Result<Value, String> {
    let url = format!(
        "https://registry.npmjs.org/{}/{version}",
        name.replace('/', "%2F")
    );
    let output = std::process::Command::new("curl")
        .args([
            "--silent",
            "--show-error",
            "--fail",
            "--location",
            "--max-time",
            "30",
            "--retry",
            "2",
        ])
        .arg(&url)
        .output()
        .map_err(|e| format!("{name} {version}: cannot run curl: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "{name} {version}: the npm registry gave no answer: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    let manifest: Value = serde_json::from_slice(&output.stdout)
        .map_err(|e| format!("{name} {version}: the npm registry sent no manifest: {e}"))?;
    if manifest["name"].as_str() != Some(name) || manifest["version"].as_str() != Some(version) {
        return Err(format!(
            "{name} {version}: the npm registry sent the manifest of another package"
        ));
    }
    Ok(manifest)
}

struct Package {
    name: String,
    version: String,
    source: Source,
    /// A package of the repository itself.
    own: bool,
}

/// The packages that are listed by hand (`bundled.toml`, `npm_package`) are
/// left out here, so they appear once.
pub fn entries(
    root: &Path,
    listed_by_hand: &BTreeSet<String>,
    offline: bool,
    registry: &mut TextRegistry,
) -> Result<Vec<Entry>, String> {
    let workspace = workspace_folders(root)?;
    let projects = npm_projects(root, &workspace);
    let mut package_folders = vec![root.to_path_buf()];
    package_folders.extend(workspace.iter().cloned());
    package_folders.extend(projects.iter().cloned());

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

    // Everything the lockfiles hold, each version once, with the licence the
    // lockfile names for it, if it does.
    let mut locked: BTreeMap<(String, String), Option<String>> = BTreeMap::new();
    for (name, version) in bun_locked(root)? {
        locked.entry((name, version)).or_insert(None);
    }
    for project in &projects {
        for (name, version, licence) in npm_locked(project)? {
            let declared = locked.entry((name, version)).or_insert(None);
            if declared.is_none() {
                *declared = licence;
            }
        }
    }

    // A package that is installed is read from its folder, with its licence
    // files. One that is not (another platform, or one that no machine
    // installs) is listed with the licence it declares: the lockfile's, or
    // the registry's.
    let installed = installed_packages(&package_folders);
    let mut problems: Vec<String> = Vec::new();
    for ((name, version), declared) in locked {
        if listed_by_hand.contains(&name) || own_names.contains(&name) {
            continue;
        }
        let key = (name.clone(), version.clone());
        let source = if let Some(folder) = installed.get(&key) {
            Source::Folder(folder.clone())
        } else if let Some(licence) = declared {
            Source::Manifest(serde_json::json!({ "license": licence }))
        } else if offline {
            problems.push(format!("{name} {version}: not installed"));
            continue;
        } else {
            match registry_manifest(&name, &version) {
                Ok(manifest) => Source::Manifest(manifest),
                Err(problem) => {
                    problems.push(problem);
                    continue;
                }
            }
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
            "{} packages are in a lockfile and not installed on this machine, and their licence \
             could not be had: the lockfile names none, and the npm registry (it needs the \
             network and curl) did not give it. `just install` installs the packages of every \
             platform.\n{}",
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
        Source::Manifest(manifest) => (manifest.clone(), None),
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
