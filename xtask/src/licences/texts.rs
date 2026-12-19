//! The licence texts of the list: which text belongs to which key, and how
//! the texts of a package are matched to the licences it declares.

use super::LicenceText;
use std::collections::BTreeMap;
use std::path::Path;

/// The standard texts, by SPDX id. The GPL text is the licence file of the
/// repository itself (the same words serve `-only` and `-or-later`).
const STANDARD_TEXTS: &[(&str, &str)] = &[
    ("MIT", include_str!("texts/MIT.txt")),
    ("Apache-2.0", include_str!("texts/Apache-2.0.txt")),
    ("BSD-3-Clause", include_str!("texts/BSD-3-Clause.txt")),
    ("BSL-1.0", include_str!("texts/BSL-1.0.txt")),
    ("ISC", include_str!("texts/ISC.txt")),
    ("MPL-2.0", include_str!("texts/MPL-2.0.txt")),
    ("OFL-1.1", include_str!("texts/OFL-1.1.txt")),
    ("GPL-3.0-only", include_str!("../../../LICENSE")),
    ("GPL-3.0-or-later", include_str!("../../../LICENSE")),
];

/// The standard texts of the exceptions that follow `WITH`, by SPDX id. The
/// text of `A WITH B` is the text of `A` followed by the text of `B`.
const EXCEPTION_TEXTS: &[(&str, &str)] =
    &[("LLVM-exception", include_str!("texts/LLVM-exception.txt"))];

/// One licence of an SPDX expression: an id and, for `A WITH B`, its
/// exception.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Term {
    pub id: String,
    pub exception: Option<String>,
}

impl Term {
    pub fn plain(id: &str) -> Self {
        Self {
            id: id.to_string(),
            exception: None,
        }
    }

    /// The name of the licence, as shown: `Apache-2.0 WITH LLVM-exception`.
    pub fn name(&self) -> String {
        match &self.exception {
            Some(exception) => format!("{} WITH {exception}", self.id),
            None => self.id.clone(),
        }
    }
}

/// The licences of an SPDX expression (`MIT OR Apache-2.0`, `MIT/Apache-2.0`,
/// `Apache-2.0 WITH LLVM-exception`), without the operators. Each licence
/// is listed once, an exception stays with its licence.
pub fn licence_terms(expression: &str) -> Vec<Term> {
    let cleaned = expression.replace(['(', ')', '/'], " ");
    let mut terms: Vec<Term> = Vec::new();
    let mut after_with = false;
    for token in cleaned.split_whitespace() {
        match token {
            "OR" | "AND" => after_with = false,
            "WITH" => after_with = true,
            _ if after_with => {
                after_with = false;
                if let Some(last) = terms.last_mut() {
                    last.exception = Some(token.to_string());
                }
            }
            _ => terms.push(Term::plain(token)),
        }
    }
    let mut unique: Vec<Term> = Vec::new();
    for term in terms {
        if !unique.contains(&term) {
            unique.push(term);
        }
    }
    unique
}

/// The texts a list uses. A package whose own licence file says the same as
/// the standard text shares the standard key (`MIT`); one that says something
/// else gets `<licence>:<package>`, shared again by every package with the
/// same licence and the same words. Two different texts never share a key.
pub struct TextRegistry {
    standard: BTreeMap<&'static str, StandardText>,
    exceptions: BTreeMap<&'static str, StandardText>,
    used: BTreeMap<String, LicenceText>,
    /// The key of every own text, by licence name and its words.
    own_keys: BTreeMap<(String, String), String>,
}

/// A standard text and its words.
struct StandardText {
    text: String,
    words: String,
}

impl TextRegistry {
    pub fn new() -> Self {
        let table = |texts: &[(&'static str, &str)]| {
            texts
                .iter()
                .map(|(id, text)| {
                    let standard = StandardText {
                        text: (*text).to_string(),
                        words: words_of(text),
                    };
                    (*id, standard)
                })
                .collect()
        };
        Self {
            standard: table(STANDARD_TEXTS),
            exceptions: table(EXCEPTION_TEXTS),
            used: BTreeMap::new(),
            own_keys: BTreeMap::new(),
        }
    }

    /// The standard text of a licence, followed by the text of its
    /// exception. `None` when either has no standard text.
    fn standard_text(&self, term: &Term) -> Option<String> {
        let licence = self.standard.get(term.id.as_str())?;
        match &term.exception {
            None => Some(licence.text.clone()),
            Some(exception) => {
                let exception = self.exceptions.get(exception.as_str())?;
                Some(format!(
                    "{}\n\n{}",
                    licence.text.trim_end(),
                    exception.text.trim()
                ))
            }
        }
    }

    /// The key of the text of one licence. `found` is the text of the
    /// package's own licence file for it, when it has one (with the words of
    /// the exception, if the licence has one); `owner` names the package, for
    /// the key and for errors.
    pub fn key_for(
        &mut self,
        term: &Term,
        found: Option<&str>,
        owner: &str,
    ) -> Result<String, String> {
        let name = term.name();
        let standard = self.standard_text(term);
        let Some(found) = found else {
            let Some(standard) = standard else {
                return Err(self.missing_text(term, owner));
            };
            return Ok(self.use_standard(&name, standard));
        };
        let words = words_of(found);
        if let Some(standard) = standard
            && says_the_standard_words(&words, &words_of(&standard))
        {
            return Ok(self.use_standard(&name, standard));
        }
        Ok(self.add_own(&name, owner, found, words))
    }

    fn missing_text(&self, term: &Term, owner: &str) -> String {
        let name = term.name();
        if let Some(exception) = &term.exception
            && !self.exceptions.contains_key(exception.as_str())
        {
            return format!(
                "{owner}: no licence text for {name}: xtask/src/licences/texts has no \
                 {exception}.txt for the exception"
            );
        }
        format!(
            "{owner}: no licence text for {name}: the package has no licence file \
             and xtask/src/licences/texts has no {}.txt",
            term.id
        )
    }

    /// A text that belongs to one entry alone (a public domain note, a
    /// pointer to a licence). The same words under the same name share a key.
    pub fn statement(&mut self, licence_name: &str, owner: &str, text: &str) -> String {
        let identity = text.split_whitespace().collect::<Vec<_>>().join(" ");
        self.add_own(licence_name, owner, text, identity)
    }

    /// Add a text of its own under `<licence>:<owner>`, or the same key with
    /// a number when that key holds other words.
    fn add_own(&mut self, name: &str, owner: &str, text: &str, identity: String) -> String {
        if let Some(key) = self.own_keys.get(&(name.to_string(), identity.clone())) {
            return key.clone();
        }
        let base = format!("{name}:{owner}");
        let mut key = base.clone();
        let mut number = 2;
        while self.used.contains_key(&key) {
            key = format!("{base}#{number}");
            number += 1;
        }
        self.own_keys
            .insert((name.to_string(), identity), key.clone());
        self.used.insert(
            key.clone(),
            LicenceText {
                licence_text_key: key.clone(),
                licence_name: name.to_string(),
                full_text: text.trim().to_string(),
            },
        );
        key
    }

    fn use_standard(&mut self, name: &str, text: String) -> String {
        self.used
            .entry(name.to_string())
            .or_insert_with(|| LicenceText {
                licence_text_key: name.to_string(),
                licence_name: name.to_string(),
                full_text: text.trim().to_string(),
            });
        name.to_string()
    }

    /// The texts that were used, in key order.
    pub fn finish(self) -> Vec<LicenceText> {
        self.used.into_values().collect()
    }

    /// The file of a package that holds the text of one licence: a file that
    /// says the standard words of it, or a file named for it
    /// (`LICENSE-APACHE` for `Apache-2.0`) unless its words are those of
    /// another standard licence. For a licence with an exception, a file that
    /// holds the exception goes first; otherwise the shortest file does, so
    /// the plain licence is not taken from a file that adds an exception.
    fn pick_file<'a>(&self, files: &'a [LicenceFile], term: &Term) -> Option<&'a LicenceFile> {
        let licence_words = self
            .standard
            .get(term.id.as_str())
            .map(|standard| standard.words.as_str());
        let exception_words = term
            .exception
            .as_deref()
            .and_then(|exception| self.exceptions.get(exception))
            .map(|standard| standard.words.as_str());
        let first_word = term.id.split('-').next().unwrap_or("").to_lowercase();
        let mut candidates: Vec<&LicenceFile> = files
            .iter()
            .filter(|file| {
                if licence_words.is_some_and(|words| file.words.contains(words)) {
                    return true;
                }
                !first_word.is_empty()
                    && name_words(&file.name).contains(&first_word)
                    && !self.says_another_licence(&file.words, &term.id)
            })
            .collect();
        candidates.sort_by_key(|file| {
            (
                exception_words.is_some_and(|words| !file.words.contains(words)),
                file.words.len(),
                file.name.clone(),
            )
        });
        candidates.first().copied()
    }

    /// Whether the words say the standard words of a licence other than `id`.
    fn says_another_licence(&self, words: &str, id: &str) -> bool {
        self.standard
            .iter()
            .any(|(other, standard)| *other != id && words.contains(standard.words.as_str()))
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

/// A copyright line of a template that names nobody, such as the one of the
/// appendix of the Apache licence.
fn is_template_line(line: &str) -> bool {
    let lower = line.to_lowercase();
    [
        "yyyy",
        "[year]",
        "[name of",
        "<year>",
        "<name of",
        "<copyright holder",
    ]
    .iter()
    .any(|placeholder| lower.contains(placeholder))
}

/// The copyright lines of a licence text.
pub fn copyright_lines(text: &str) -> Vec<String> {
    text.lines()
        .filter(|line| is_copyright_line(line) && !is_template_line(line))
        .map(|line| line.trim().to_string())
        .collect()
}

/// The words of a text without its copyright lines and without marks that
/// are no words (`----`), to compare two texts that differ only in wrapping,
/// spacing and holder.
fn words_of(text: &str) -> String {
    text.lines()
        .filter(|line| !is_copyright_line(line))
        .flat_map(str::split_whitespace)
        .filter(|word| word.chars().any(char::is_alphanumeric))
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

/// Whether the words name a licence id (`MIT-0`, `CC0-1.0`) as words of their
/// own: `SPDX-License-Identifier: Apache-2.0 OR MIT-0`, `CC0 1.0 Universal`.
/// Marks between the words do not count, so `(MIT-0)` and `MIT 0` are the same.
fn mentions(words: &str, id: &str) -> bool {
    let plain = |text: &str| -> String {
        let spaced: String = text
            .to_lowercase()
            .chars()
            .map(|c| {
                if c.is_alphanumeric() || c == '.' {
                    c
                } else {
                    ' '
                }
            })
            .collect();
        spaced.split_whitespace().collect::<Vec<_>>().join(" ")
    };
    format!(" {} ", plain(words)).contains(&format!(" {} ", plain(id)))
}

/// A licence file of a package: its name, its text and the words of it.
pub struct LicenceFile {
    name: String,
    text: String,
    words: String,
}

impl LicenceFile {
    fn new(name: String, text: String) -> Self {
        let words = words_of(&text);
        Self { name, text, words }
    }
}

/// The words of a file name, in lower case: `LICENSE-Apache-2.0.txt` gives
/// `license`, `apache`, `2`, `0`, `txt`.
fn name_words(name: &str) -> Vec<String> {
    name.split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect()
}

fn read_text(path: &Path) -> Option<String> {
    let bytes = std::fs::read(path).ok()?;
    Some(String::from_utf8_lossy(&bytes).to_string())
}

/// The licence files of a package folder: `LICENSE`, `LICENCE`, `COPYING`,
/// `UNLICENSE`, with any suffix, by name; and the file the package declares
/// (`license-file`), when it has one.
fn licence_files(folder: Option<&Path>, declared: Option<&Path>) -> Vec<LicenceFile> {
    let mut files: Vec<LicenceFile> = Vec::new();
    let entries = folder
        .and_then(|folder| std::fs::read_dir(folder).ok())
        .into_iter()
        .flatten()
        .flatten();
    for entry in entries {
        let name = entry.file_name().to_string_lossy().to_string();
        let lower = name.to_lowercase();
        let is_licence = ["license", "licence", "copying", "unlicense"]
            .iter()
            .any(|start| lower.starts_with(start));
        if !is_licence || !entry.path().is_file() {
            continue;
        }
        if let Some(text) = read_text(&entry.path()) {
            files.push(LicenceFile::new(name, text));
        }
    }
    if let Some(path) = declared {
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_default();
        if !files.iter().any(|file| file.name == name)
            && let Some(text) = read_text(path)
        {
            files.push(LicenceFile::new(name, text));
        }
    }
    files.sort_by(|a, b| a.name.cmp(&b.name));
    files
}

/// What a package says about itself.
pub struct PackageInfo<'a> {
    pub name: &'a str,
    /// The licences it declares.
    pub terms: Vec<Term>,
    /// Whether the text of every one of them is needed (`AND`), or one is
    /// enough (`OR`).
    pub needs_all: bool,
    /// Its folder, when it is installed.
    pub folder: Option<&'a Path>,
    /// The file it names as its licence (`license-file`), when it does.
    pub declared_file: Option<&'a Path>,
}

impl<'a> PackageInfo<'a> {
    pub fn from_expression(name: &'a str, expression: &str, folder: Option<&'a Path>) -> Self {
        Self {
            name,
            terms: licence_terms(expression),
            needs_all: expression.contains(" AND "),
            folder,
            declared_file: None,
        }
    }

    /// A package that names a licence file and no licence.
    pub fn custom(name: &'a str, folder: Option<&'a Path>, declared_file: &'a Path) -> Self {
        Self {
            name,
            terms: vec![Term::plain(CUSTOM_LICENCE)],
            needs_all: true,
            folder,
            declared_file: Some(declared_file),
        }
    }
}

/// The name of the licence of a crate that names a licence file and no
/// licence id.
pub const CUSTOM_LICENCE: &str = "Custom licence";

/// The texts of a package: their keys, and the copyright lines found in its
/// licence files. Each licence of the package gets its own file, found by
/// the words of the file and by its name; a licence with no file gets its
/// standard text; the exception of a licence keeps its text.
pub fn package_texts(
    registry: &mut TextRegistry,
    package: &PackageInfo,
) -> Result<(Vec<String>, Vec<String>), String> {
    let files = licence_files(package.folder, package.declared_file);
    let terms = &package.terms;
    let has_standard: Vec<bool> = terms
        .iter()
        .map(|term| registry.standard_text(term).is_some())
        .collect();
    let mut chosen: Vec<Option<&LicenceFile>> = terms
        .iter()
        .map(|term| registry.pick_file(&files, term))
        .collect();
    // The files that no licence has taken.
    let unclaimed = |chosen: &[Option<&LicenceFile>]| -> Vec<&LicenceFile> {
        files
            .iter()
            .filter(|file| {
                !chosen
                    .iter()
                    .flatten()
                    .any(|taken| std::ptr::eq(*taken, *file))
            })
            .collect()
    };
    // The only licence of a package takes the one file nobody took, whatever
    // it says: it is the text the package ships for it.
    if terms.len() == 1
        && chosen[0].is_none()
        && let [file] = unclaimed(&chosen).as_slice()
    {
        chosen[0] = Some(file);
    }
    // A licence with no standard text takes a file that names it (the
    // `LICENSE` of a crate with many licences holds them all).
    for (index, term) in terms.iter().enumerate() {
        if chosen[index].is_none() && !has_standard[index] {
            chosen[index] = files.iter().find(|file| mentions(&file.words, &term.id));
        }
    }
    // Of the licences that still have nothing, and have no standard text,
    // exactly one, and exactly one file nobody took: they belong together.
    let open: Vec<usize> = (0..terms.len())
        .filter(|index| chosen[*index].is_none() && !has_standard[*index])
        .collect();
    if let [only] = open.as_slice()
        && let [file] = unclaimed(&chosen).as_slice()
    {
        chosen[*only] = Some(file);
    }

    let mut keys: Vec<String> = Vec::new();
    let mut problem: Option<String> = None;
    for (term, file) in terms.iter().zip(&chosen) {
        let text = file.map(|file| with_exception(registry, term, &file.text));
        match registry.key_for(term, text.as_deref(), package.name) {
            Ok(key) if !keys.contains(&key) => keys.push(key),
            Ok(_) => {}
            Err(message) => {
                problem.get_or_insert(message);
            }
        }
    }
    // The copyright lines of every licence file of the package are notices
    // of it, whichever licence the file is for.
    let mut copyright: Vec<String> = Vec::new();
    for file in &files {
        for line in copyright_lines(&file.text) {
            if !copyright.contains(&line) {
                copyright.push(line);
            }
        }
    }
    // Of `A OR B` the user takes one, so a text that cannot be found for one
    // of them is no failure as long as another is found. `AND` needs all.
    match problem {
        Some(message) if package.needs_all || keys.is_empty() => Err(message),
        _ => Ok((keys, copyright)),
    }
}

/// The text of a file for a licence with an exception: the file as it is
/// when it holds the words of the exception, otherwise the file followed by
/// the standard text of the exception.
fn with_exception(registry: &TextRegistry, term: &Term, file_text: &str) -> String {
    let exception = term
        .exception
        .as_deref()
        .and_then(|exception| registry.exceptions.get(exception));
    match exception {
        Some(exception) if !words_of(file_text).contains(exception.words.as_str()) => {
            format!("{}\n\n{}", file_text.trim_end(), exception.text.trim())
        }
        _ => file_text.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn different_texts_of_one_name_get_different_keys() {
        let mut registry = TextRegistry::new();
        let zlib = Term::plain("Zlib");
        let first = registry
            .key_for(&zlib, Some("The zlib words, first version"), "pkg")
            .unwrap();
        let second = registry
            .key_for(&zlib, Some("The zlib words, second version"), "pkg")
            .unwrap();
        let first_again = registry
            .key_for(&zlib, Some("The  zlib words,\nfirst version"), "pkg")
            .unwrap();
        assert_ne!(first, second);
        assert_eq!(first, first_again);

        // The same holds for the statement of an entry.
        let statement_one = registry.statement("Public domain", "model", "Note one");
        let statement_two = registry.statement("Public domain", "model", "Note two");
        assert_ne!(statement_one, statement_two);

        let texts = registry.finish();
        let text_of = |key: &str| {
            texts
                .iter()
                .find(|text| text.licence_text_key == key)
                .map(|text| text.full_text.as_str())
        };
        assert_eq!(text_of(&first), Some("The zlib words, first version"));
        assert_eq!(text_of(&second), Some("The zlib words, second version"));
        assert_eq!(text_of(&statement_one), Some("Note one"));
        assert_eq!(text_of(&statement_two), Some("Note two"));
    }

    /// What a package of one folder gets: keys, copyright lines and texts.
    struct Found {
        keys: Vec<String>,
        copyright: Vec<String>,
        texts: Vec<LicenceText>,
    }

    fn package_in(folder: &Path, expression: &str, files: &[(&str, &str)]) -> Found {
        for (name, text) in files {
            std::fs::write(folder.join(name), text).unwrap();
        }
        let mut registry = TextRegistry::new();
        let package = PackageInfo::from_expression("pkg", expression, Some(folder));
        let (keys, copyright) = package_texts(&mut registry, &package).unwrap();
        Found {
            keys,
            copyright,
            texts: registry.finish(),
        }
    }

    #[test]
    fn each_licence_gets_its_own_text_and_exceptions_keep_theirs() {
        // A lone `LICENSE-MIT` is no text for the Apache part.
        let folder = tempfile::tempdir().unwrap();
        let mit = format!("Copyright (c) 2020 A\n\n{}", include_str!("texts/MIT.txt"));
        let found = package_in(folder.path(), "MIT OR Apache-2.0", &[("LICENSE-MIT", &mit)]);
        assert_eq!(found.keys, ["MIT", "Apache-2.0"]);
        assert_eq!(found.copyright, ["Copyright (c) 2020 A"]);
        let apache = found
            .texts
            .iter()
            .find(|t| t.licence_text_key == "Apache-2.0");
        assert!(apache.unwrap().full_text.contains("Apache License"));

        // Two files, one for each licence.
        let folder = tempfile::tempdir().unwrap();
        let apache_file = include_str!("texts/Apache-2.0.txt");
        let found = package_in(
            folder.path(),
            "MIT OR Apache-2.0",
            &[("LICENSE-MIT", &mit), ("LICENSE-APACHE", apache_file)],
        );
        assert_eq!(found.keys, ["MIT", "Apache-2.0"]);
        assert_eq!(found.texts.len(), 2);

        // The text of an exception is kept: whether the file holds it, or
        // the file is the plain licence and the standard text is added.
        let llvm = include_str!("texts/LLVM-exception.txt");
        // The crates of the real list write the title with three dashes.
        let with_exception = format!(
            "{}\n\n{}",
            apache_file.trim_end(),
            llvm.trim().replacen("---- LLVM", "--- LLVM", 1)
        );
        let expression = "Apache-2.0 WITH LLVM-exception OR Apache-2.0";
        for file in [apache_file, with_exception.as_str()] {
            let folder = tempfile::tempdir().unwrap();
            let found = package_in(folder.path(), expression, &[("LICENSE", file)]);
            assert_eq!(found.keys, ["Apache-2.0 WITH LLVM-exception", "Apache-2.0"]);
            let text_of = |key: &str| {
                let text = found.texts.iter().find(|t| t.licence_text_key == key);
                text.unwrap().full_text.clone()
            };
            let combined = text_of("Apache-2.0 WITH LLVM-exception");
            assert!(combined.contains("Apache License"));
            assert!(combined.contains("LLVM Exceptions"));
            assert!(!text_of("Apache-2.0").contains("LLVM Exceptions"));
        }
    }
}
