//! The licence texts of the list: which text belongs to which key, and how
//! the texts of a package are matched to the standard ones.

use super::LicenceText;
use std::collections::BTreeMap;
use std::path::Path;

/// The standard texts, by SPDX id. The GPL text is the licence file of the
/// repository itself.
const STANDARD_TEXTS: &[(&str, &str)] = &[
    ("MIT", include_str!("texts/MIT.txt")),
    ("Apache-2.0", include_str!("texts/Apache-2.0.txt")),
    ("BSD-3-Clause", include_str!("texts/BSD-3-Clause.txt")),
    ("BSL-1.0", include_str!("texts/BSL-1.0.txt")),
    ("ISC", include_str!("texts/ISC.txt")),
    ("MPL-2.0", include_str!("texts/MPL-2.0.txt")),
    ("OFL-1.1", include_str!("texts/OFL-1.1.txt")),
    ("GPL-3.0-or-later", include_str!("../../../LICENSE")),
];

/// The texts a list uses. A package whose own licence file says the same as
/// the standard text shares the standard key (`MIT`); one that says something
/// else gets `<SPDX>:<package>`, shared again by every package with the same
/// words.
pub struct TextRegistry {
    standard: BTreeMap<&'static str, String>,
    used: BTreeMap<String, LicenceText>,
    /// The words of every own text, with the key that holds it.
    own_words: Vec<(String, String)>,
}

impl TextRegistry {
    pub fn new() -> Self {
        Self {
            standard: STANDARD_TEXTS
                .iter()
                .map(|(id, text)| (*id, (*text).to_string()))
                .collect(),
            used: BTreeMap::new(),
            own_words: Vec::new(),
        }
    }

    /// The key of the text of one licence id. `found` is the text of the
    /// package's own licence file for that id, when it has one; `owner` names
    /// the package, for the key and for errors.
    pub fn key_for(
        &mut self,
        licence_id: &str,
        found: Option<&str>,
        owner: &str,
    ) -> Result<String, String> {
        let standard = self.standard.get(licence_id).cloned();
        let Some(found) = found else {
            let Some(standard) = standard else {
                return Err(format!(
                    "{owner}: no licence text for {licence_id}: the package has no licence file \
                     and xtask/src/licences/texts has no {licence_id}.txt"
                ));
            };
            return Ok(self.use_standard(licence_id, standard));
        };
        let words = words_of(found);
        if let Some(standard) = standard
            && says_the_standard_words(&words, &words_of(&standard))
        {
            return Ok(self.use_standard(licence_id, standard));
        }
        if let Some((key, _)) = self.own_words.iter().find(|(_, own)| *own == words) {
            return Ok(key.clone());
        }
        let key = format!("{licence_id}:{owner}");
        self.own_words.push((key.clone(), words));
        self.used.insert(
            key.clone(),
            LicenceText {
                licence_text_key: key.clone(),
                licence_name: licence_id.to_string(),
                full_text: found.trim().to_string(),
            },
        );
        Ok(key)
    }

    /// A text that belongs to one entry alone (a public domain note, a
    /// pointer to a licence). Returns its key.
    pub fn statement(&mut self, licence_name: &str, owner: &str, text: &str) -> String {
        let key = format!("{licence_name}:{owner}");
        self.used.insert(
            key.clone(),
            LicenceText {
                licence_text_key: key.clone(),
                licence_name: licence_name.to_string(),
                full_text: text.trim().to_string(),
            },
        );
        key
    }

    fn use_standard(&mut self, licence_id: &str, text: String) -> String {
        self.used
            .entry(licence_id.to_string())
            .or_insert_with(|| LicenceText {
                licence_text_key: licence_id.to_string(),
                licence_name: licence_id.to_string(),
                full_text: text.trim().to_string(),
            });
        licence_id.to_string()
    }

    /// The texts that were used, in key order.
    pub fn finish(self) -> Vec<LicenceText> {
        self.used.into_values().collect()
    }
}

/// A line that names a copyright holder, such as `Copyright (c) 2020 A`.
/// Template lines such as `Copyright [yyyy] [name]` count too, so a filled
/// in text and the standard text have the same words.
fn is_copyright_line(line: &str) -> bool {
    let line = line.trim();
    let lower = line.to_lowercase();
    lower.starts_with("copyright")
        && line.len() < 240
        && (line.chars().any(|c| c.is_ascii_digit())
            || lower.contains("(c)")
            || line.contains('©')
            || line.contains('['))
}

/// The copyright lines of a licence text.
pub fn copyright_lines(text: &str) -> Vec<String> {
    text.lines()
        .filter(|line| is_copyright_line(line))
        .map(|line| line.trim().to_string())
        .collect()
}

/// The words of a text without its copyright lines, to compare two texts
/// that differ only in wrapping, spacing and holder.
fn words_of(text: &str) -> String {
    text.lines()
        .filter(|line| !is_copyright_line(line))
        .flat_map(str::split_whitespace)
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// Whether a text says the standard words, with at most a title, a short
/// header or the appendix of the Apache licence around them.
fn says_the_standard_words(words: &str, standard_words: &str) -> bool {
    const EXTRA_CHARS: usize = 1500;
    words.contains(standard_words) && words.len() <= standard_words.len() + EXTRA_CHARS
}

/// The licence ids of an SPDX expression (`MIT OR Apache-2.0`, `MIT/Apache-2.0`,
/// `Apache-2.0 WITH LLVM-exception`), without the operators and exceptions.
pub fn licence_ids(expression: &str) -> Vec<String> {
    let cleaned = expression.replace(['(', ')', '/'], " ");
    let mut ids: Vec<String> = Vec::new();
    let mut after_with = false;
    for token in cleaned.split_whitespace() {
        match token {
            "OR" | "AND" => after_with = false,
            "WITH" => after_with = true,
            _ if after_with => after_with = false,
            _ if !ids.iter().any(|id| id == token) => ids.push(token.to_string()),
            _ => {}
        }
    }
    ids
}

/// The licence files of a package folder: `LICENSE`, `LICENCE`, `COPYING`,
/// `UNLICENSE`, with any suffix, by name.
fn licence_files(dir: &Path) -> Vec<(String, String)> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut files: Vec<(String, String)> = entries
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().to_string();
            let lower = name.to_lowercase();
            let is_licence = ["license", "licence", "copying", "unlicense"]
                .iter()
                .any(|start| lower.starts_with(start));
            if !is_licence || !entry.path().is_file() {
                return None;
            }
            let bytes = std::fs::read(entry.path()).ok()?;
            Some((name, String::from_utf8_lossy(&bytes).to_string()))
        })
        .collect();
    files.sort();
    files
}

/// The file that holds the text of one licence id: the one whose name holds
/// the id's first word (`LICENSE-APACHE` for `Apache-2.0`), or the only
/// licence file there is.
fn pick_file<'a>(files: &'a [(String, String)], licence_id: &str) -> Option<&'a str> {
    let first_word = licence_id.split('-').next().unwrap_or("").to_lowercase();
    let named = files
        .iter()
        .find(|(name, _)| !first_word.is_empty() && name.to_lowercase().contains(&first_word));
    match (named, files) {
        (Some((_, text)), _) => Some(text),
        (None, [(_, text)]) => Some(text),
        _ => None,
    }
}

/// What a package says about itself.
pub struct PackageInfo<'a> {
    pub name: &'a str,
    pub licence_expression: &'a str,
    pub folder: &'a Path,
}

/// The texts of a package: their keys, and the copyright lines found in its
/// licence files.
pub fn package_texts(
    registry: &mut TextRegistry,
    package: &PackageInfo,
) -> Result<(Vec<String>, Vec<String>), String> {
    let files = licence_files(package.folder);
    // Of `A OR B` the user takes one, so a text that cannot be found for one
    // of them is no failure as long as another is found. `AND` needs all.
    let needs_all = package.licence_expression.contains(" AND ");
    let mut keys: Vec<String> = Vec::new();
    let mut copyright: Vec<String> = Vec::new();
    let mut problem: Option<String> = None;
    for id in licence_ids(package.licence_expression) {
        let file = pick_file(&files, &id);
        let key = match registry.key_for(&id, file, package.name) {
            Ok(key) => key,
            Err(message) => {
                problem.get_or_insert(message);
                continue;
            }
        };
        for line in file.map(copyright_lines).unwrap_or_default() {
            if !copyright.contains(&line) {
                copyright.push(line);
            }
        }
        if !keys.contains(&key) {
            keys.push(key);
        }
    }
    match problem {
        Some(message) if needs_all || keys.is_empty() => Err(message),
        _ => Ok((keys, copyright)),
    }
}
