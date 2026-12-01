//! Reading the token source: the resolver document and the token files it
//! points at (Design Tokens format, version 2025.10).

use super::color::Color;
use super::node::Node;
use std::path::{Path, PathBuf};

/// One token, with its type worked out and its `heem` extension.
#[derive(Debug, Clone)]
pub struct Token {
    pub path: String,
    pub ty: String,
    pub value: Node,
    pub description: Option<String>,
    /// The `$extensions.heem` object, or `Node::Null`.
    pub ext: Node,
    /// Index into `Flat::sections`.
    pub section: usize,
}

impl Token {
    /// The name of the CSS custom property, without `--`.
    pub fn css(&self) -> Option<&str> {
        self.ext.get("css").and_then(Node::str)
    }

    /// The name of the Tailwind theme variable, without `--`.
    pub fn tw(&self) -> Option<&str> {
        self.ext.get("tw").and_then(Node::str)
    }

    /// A token worked out from the accent in CSS (`mix` or `gradient`).
    pub fn is_derived(&self) -> bool {
        self.ext.get("mix").is_some() || self.ext.get("gradient").is_some()
    }
}

/// All tokens of one resolved input, in the order of the source.
#[derive(Debug, Default)]
pub struct Flat {
    pub tokens: Vec<Token>,
    /// The top-level groups: name and description.
    pub sections: Vec<(String, Option<String>)>,
}

/// The path inside `{a.b.c}`, when the value is a whole-token alias.
pub fn alias_path(value: &Node) -> Option<&str> {
    value.str()?.strip_prefix('{')?.strip_suffix('}')
}

impl Flat {
    pub fn get(&self, path: &str) -> Option<&Token> {
        self.tokens.iter().find(|t| t.path == path)
    }

    pub fn by_css(&self, name: &str) -> Result<&Token, String> {
        self.tokens
            .iter()
            .find(|t| t.css() == Some(name))
            .ok_or_else(|| format!("no token with the CSS name --{name}"))
    }

    /// Follow whole-token aliases to the real value.
    pub fn value(&self, value: &Node) -> Result<Node, String> {
        let mut value = value.clone();
        for _ in 0..16 {
            let Some(path) = alias_path(&value) else {
                return Ok(value);
            };
            let token = self.get(path).ok_or_else(|| format!("no token {path}"))?;
            value = token.value.clone();
        }
        Err("alias loop".to_string())
    }

    pub fn color(&self, value: &Node) -> Result<Color, String> {
        Color::parse(&self.value(value)?)
    }

    /// The colour of a token as it shows: mixed with the accent where the
    /// source says so.
    pub fn final_color(&self, token: &Token) -> Result<Color, String> {
        let base = self.color(&token.value)?;
        let Some(mix) = token.ext.get("mix") else {
            return Ok(base);
        };
        let path = mix.get("with").and_then(alias_path).ok_or("bad mix")?;
        let with = self.get(path).ok_or_else(|| format!("no token {path}"))?;
        let percent = mix.get("percent").and_then(Node::num).ok_or("bad mix")?;
        Ok(self.final_color(with)?.mix(percent / 100.0, &base))
    }
}

pub struct Source {
    dir: PathBuf,
    resolver: Node,
}

impl Source {
    pub fn load(dir: &Path) -> Result<Source, String> {
        let resolver = read(&dir.join("heem.resolver.json"))?;
        if resolver.get("version").and_then(Node::str) != Some("2025.10") {
            return Err("the resolver must be version 2025.10".to_string());
        }
        Ok(Source {
            dir: dir.to_path_buf(),
            resolver,
        })
    }

    fn modifier(&self, name: &str) -> Result<&Node, String> {
        let modifiers = self.resolver.get("modifiers");
        modifiers
            .and_then(|m| m.get(name))
            .ok_or_else(|| format!("no modifier {name}"))
    }

    /// The names of the contexts of a modifier, in order.
    pub fn contexts(&self, name: &str) -> Result<Vec<String>, String> {
        let contexts = self.modifier(name)?.get("contexts").ok_or("no contexts")?;
        Ok(contexts.items().iter().map(|(k, _)| k.clone()).collect())
    }

    /// Resolve the source for one input, such as `[("theme", "light")]`. A
    /// modifier left out of the input takes its default.
    pub fn resolve(&self, input: &[(&str, &str)]) -> Result<Flat, String> {
        let mut root: Vec<(String, Node)> = Vec::new();
        let order = self
            .resolver
            .get("resolutionOrder")
            .map(Node::arr)
            .unwrap_or_default();
        for entry in order {
            let reference = entry.get("$ref").and_then(Node::str).unwrap_or_default();
            let sources = if let Some(name) = reference.strip_prefix("#/sets/") {
                let set = self.resolver.get("sets").and_then(|s| s.get(name));
                set.and_then(|s| s.get("sources"))
                    .ok_or_else(|| format!("no set {name}"))?
            } else if let Some(name) = reference.strip_prefix("#/modifiers/") {
                let modifier = self.modifier(name)?;
                let chosen = input.iter().find(|(m, _)| *m == name).map(|(_, c)| *c);
                let default = modifier.get("default").and_then(Node::str);
                let context = chosen
                    .or(default)
                    .ok_or_else(|| format!("no input for modifier {name}"))?;
                let contexts = modifier.get("contexts").and_then(|c| c.get(context));
                contexts.ok_or_else(|| format!("modifier {name} has no context {context}"))?
            } else {
                return Err(format!("unsupported reference {reference}"));
            };
            for source in sources.arr() {
                let file = source
                    .get("$ref")
                    .and_then(Node::str)
                    .ok_or("only file references are supported")?;
                merge(&mut root, read(&self.dir.join(file))?.items());
            }
        }
        flatten(&root)
    }
}

fn read(path: &Path) -> Result<Node, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    Node::parse(&text).map_err(|e| format!("{}: {e}", path.display()))
}

fn is_group(node: &Node) -> bool {
    matches!(node, Node::Obj(_)) && node.get("$value").is_none()
}

/// Lay the entries of `src` over `dst`. Groups are merged; a token or a
/// property of a group is replaced.
fn merge(dst: &mut Vec<(String, Node)>, src: &[(String, Node)]) {
    for (key, value) in src {
        match dst.iter().position(|(k, _)| k == key) {
            Some(i) if is_group(&dst[i].1) && is_group(value) => {
                if let Node::Obj(inner) = &mut dst[i].1 {
                    merge(inner, value.items());
                }
            }
            Some(i) => dst[i].1 = value.clone(),
            None => dst.push((key.clone(), value.clone())),
        }
    }
}

fn flatten(root: &[(String, Node)]) -> Result<Flat, String> {
    let mut flat = Flat::default();
    for (name, group) in root {
        if name.starts_with('$') {
            continue;
        }
        if !is_group(group) {
            return Err(format!("{name}: tokens must sit in a group"));
        }
        let description = group
            .get("$description")
            .and_then(Node::str)
            .map(str::to_string);
        flat.sections.push((name.clone(), description));
        let section = flat.sections.len() - 1;
        let ty = group.get("$type").and_then(Node::str);
        walk(group.items(), name, ty, section, &mut flat)?;
    }
    Ok(flat)
}

fn walk(
    items: &[(String, Node)],
    path: &str,
    ty: Option<&str>,
    section: usize,
    flat: &mut Flat,
) -> Result<(), String> {
    for (name, node) in items {
        if name.starts_with('$') {
            continue;
        }
        let path = format!("{path}.{name}");
        let own = node.get("$type").and_then(Node::str).or(ty);
        if is_group(node) {
            walk(node.items(), &path, own, section, flat)?;
            continue;
        }
        let ty = own.ok_or_else(|| format!("{path}: no $type"))?;
        flat.tokens.push(Token {
            path,
            ty: ty.to_string(),
            value: node.get("$value").cloned().unwrap_or(Node::Null),
            description: node
                .get("$description")
                .and_then(Node::str)
                .map(str::to_string),
            ext: node
                .get("$extensions")
                .and_then(|e| e.get("heem"))
                .cloned()
                .unwrap_or(Node::Null),
            section,
        });
    }
    Ok(())
}
