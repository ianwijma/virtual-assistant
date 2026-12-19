//! The TypeScript packages of the list: the root package and every workspace
//! package, all their dependencies (development ones too), and what those
//! need in turn, read from `node_modules`.

use super::texts::{PackageInfo, TextRegistry, package_texts};
use super::{Entry, EntryGroup, OWN_LINK, OWN_PUBLISHER};
use serde_json::Value;
use std::collections::BTreeSet;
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

/// The folder of a dependency: the closest `node_modules/<name>` upwards.
fn find_package(name: &str, from: &Path) -> Option<PathBuf> {
    from.ancestors()
        .map(|dir| dir.join("node_modules").join(name))
        .find(|candidate| candidate.join("package.json").is_file())
}

/// The packages a package needs. Of a package of the repository that is its
/// `dependencies` and `devDependencies`; of one from `node_modules` only its
/// `dependencies`, because its development packages are not installed.
fn dependency_names(package_json: &Value, with_development: bool) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    let kinds: &[&str] = if with_development {
        &["dependencies", "devDependencies"]
    } else {
        &["dependencies"]
    };
    for kind in kinds {
        if let Some(map) = package_json[*kind].as_object() {
            names.extend(map.keys().cloned());
        }
    }
    names
}

/// The packages that are listed by hand (`bundled.toml`, `npm_package`) are
/// left out here, so they appear once.
pub fn entries(
    root: &Path,
    listed_by_hand: &BTreeSet<String>,
    registry: &mut TextRegistry,
) -> Result<Vec<Entry>, String> {
    let workspace = workspace_folders(root)?;
    let workspace_names: BTreeSet<String> = workspace
        .iter()
        .filter_map(|folder| {
            read_package_json(folder)?["name"]
                .as_str()
                .map(str::to_string)
        })
        .collect();
    let root_name = read_package_json(root)
        .and_then(|json| json["name"].as_str().map(str::to_string))
        .unwrap_or_default();
    if !root.join("node_modules").is_dir() {
        return Err("node_modules is missing: run `bun install` first".to_string());
    }

    let mut visited: BTreeSet<PathBuf> = BTreeSet::new();
    let mut found: Vec<(String, PathBuf, Value)> = Vec::new();
    // Direct dependencies must be installed; what they need in turn may be
    // an optional or platform package that is not.
    let mut queue: Vec<(String, PathBuf, bool)> = Vec::new();
    // The root package and every workspace package are listed too, with all
    // their dependencies, development ones included.
    for folder in std::iter::once(&root.to_path_buf()).chain(&workspace) {
        let Some(json) = read_package_json(folder) else {
            continue;
        };
        for name in dependency_names(&json, true) {
            queue.push((name, folder.clone(), true));
        }
        if let Some(name) = json["name"].as_str() {
            found.push((name.to_string(), folder.clone(), json.clone()));
        }
    }
    while let Some((name, from, required)) = queue.pop() {
        if workspace_names.contains(&name) {
            continue;
        }
        let Some(folder) = find_package(&name, &from) else {
            if required {
                return Err(format!(
                    "{name} is not in node_modules (needed by {}): run `bun install` first",
                    from.display()
                ));
            }
            continue;
        };
        let real = std::fs::canonicalize(&folder).unwrap_or(folder);
        if !visited.insert(real.clone()) {
            continue;
        }
        let Some(json) = read_package_json(&real) else {
            continue;
        };
        for dependency in dependency_names(&json, false) {
            queue.push((dependency, real.clone(), false));
        }
        found.push((name, real, json));
    }

    // In name order, so the key of a shared text does not depend on the walk.
    found.sort_by(|a, b| a.0.cmp(&b.0));
    let mut result: Vec<Entry> = Vec::new();
    let mut listed: BTreeSet<(String, String)> = BTreeSet::new();
    for (name, folder, json) in found {
        if listed_by_hand.contains(&name) {
            continue;
        }
        let own = workspace_names.contains(&name) || name == root_name;
        let version = json["version"].as_str().unwrap_or("").to_string();
        if !listed.insert((name.clone(), version.clone())) {
            continue;
        }
        let expression = licence_expression(&json)
            .ok_or_else(|| format!("package {name} {version} has no licence field"))?;
        let (licence_text_keys, copyright_lines) = package_texts(
            registry,
            &PackageInfo {
                name: &name,
                licence_expression: &expression,
                folder: &folder,
            },
        )?;
        result.push(Entry {
            entry_group: EntryGroup::Libraries,
            entry_name: name.clone(),
            entry_version: (!version.is_empty()).then_some(version),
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
                source_link(&json, &name)
            },
            licence_name: expression,
            copyright_lines,
            licence_text_keys,
            model_kind: None,
        });
    }
    Ok(result)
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
