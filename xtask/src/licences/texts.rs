//! The licence texts of the list: which text belongs to which key, and how
//! the texts of a package are matched to the licences it declares.

use super::LicenceText;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The standard texts: SPDX id, the key of the text, and the text. The GPL
/// text is the licence file of the repository itself: `-only` and
/// `-or-later` have the same words, so they share one key.
const STANDARD_TEXTS: &[(&str, &str, &str)] = &[
    ("MIT", "MIT", include_str!("texts/MIT.txt")),
    (
        "Apache-2.0",
        "Apache-2.0",
        include_str!("texts/Apache-2.0.txt"),
    ),
    (
        "BSD-3-Clause",
        "BSD-3-Clause",
        include_str!("texts/BSD-3-Clause.txt"),
    ),
    ("BSL-1.0", "BSL-1.0", include_str!("texts/BSL-1.0.txt")),
    ("ISC", "ISC", include_str!("texts/ISC.txt")),
    ("MPL-2.0", "MPL-2.0", include_str!("texts/MPL-2.0.txt")),
    ("OFL-1.1", "OFL-1.1", include_str!("texts/OFL-1.1.txt")),
    ("GPL-3.0-only", "GPL-3.0", include_str!("../../../LICENSE")),
    (
        "GPL-3.0-or-later",
        "GPL-3.0",
        include_str!("../../../LICENSE"),
    ),
];

/// The standard texts of the exceptions that follow `WITH`, by SPDX id. The
/// text of `A WITH B` is the text of `A` followed by the text of `B`.
const EXCEPTION_TEXTS: &[(&str, &str, &str)] = &[(
    "LLVM-exception",
    "LLVM-exception",
    include_str!("texts/LLVM-exception.txt"),
)];

/// The appendix of the Apache licence ("How to apply"). Many files of the
/// licence end with it and the standard text does not; it adds no terms.
const APACHE_APPENDIX: &str = include_str!("texts/Apache-2.0-appendix.txt");

/// The words a title above a standard text may have (`The MIT License
/// (MIT)`, `BSD 3-Clause License`). A file with any other word around the
/// standard words has a text of its own: nothing it adds is dropped.
const TITLE_WORDS: &[&str] = &[
    "the",
    "mit",
    "expat",
    "license",
    "licence",
    "apache",
    "version",
    "2.0",
    "january",
    "2004",
    "http",
    "https",
    "www.apache.org",
    "licenses",
    "bsd",
    "3",
    "clause",
    "new",
    "revised",
    "modified",
    "isc",
    "boost",
    "software",
    "1.0",
    "mozilla",
    "public",
    "sil",
    "open",
    "font",
    "1.1",
    "ofl",
    "spdx",
    "identifier",
];

/// A text with its whitespace and line endings made the same: two texts
/// with the same words in the same order, wrapped differently, are one.
fn normalised(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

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

/// The texts a list uses. A package whose own licence file says the standard
/// words, with at most a title and its copyright lines, shares the standard
/// key (`MIT`); one that says anything more gets `<licence>:<package>`. A
/// text is listed once: every text with the same words, whitespace and line
/// endings aside, has one key, and two different texts never share a key.
pub struct TextRegistry {
    standard: BTreeMap<&'static str, StandardText>,
    exceptions: BTreeMap<&'static str, StandardText>,
    appendix_words: String,
    used: BTreeMap<String, LicenceText>,
    /// The key of every text, by its normalised full text.
    keys_by_text: BTreeMap<String, String>,
}

/// A standard text, its key and its words.
struct StandardText {
    key: &'static str,
    text: String,
    words: String,
}

impl TextRegistry {
    pub fn new() -> Self {
        let table = |texts: &[(&'static str, &'static str, &str)]| {
            texts
                .iter()
                .map(|(id, key, text)| {
                    let standard = StandardText {
                        key,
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
            appendix_words: words_of(APACHE_APPENDIX),
            used: BTreeMap::new(),
            keys_by_text: BTreeMap::new(),
        }
    }

    /// The key and the standard text of a licence, followed by the text of
    /// its exception. `None` when either has no standard text.
    fn standard_text(&self, term: &Term) -> Option<(String, String)> {
        let licence = self.standard.get(term.id.as_str())?;
        match &term.exception {
            None => Some((licence.key.to_string(), licence.text.clone())),
            Some(exception) => {
                let exception = self.exceptions.get(exception.as_str())?;
                Some((
                    format!("{} WITH {}", licence.key, exception.key),
                    format!("{}\n\n{}", licence.text.trim_end(), exception.text.trim()),
                ))
            }
        }
    }

    /// Whether the words of a file are the standard words of a licence and
    /// nothing more: at most a title before them; after them, for the
    /// Apache licence, its appendix; then the exception of the licence, when
    /// it has one, or else an exception that another licence of the same
    /// package has (`Apache-2.0 WITH LLVM-exception OR Apache-2.0` ships one
    /// file for both). Copyright lines are not in the words: they are kept
    /// apart.
    fn says_the_standard_words(
        &self,
        words: &str,
        term: &Term,
        sibling_exceptions: &[String],
    ) -> bool {
        let Some(licence) = self.standard.get(term.id.as_str()) else {
            return false;
        };
        let standard_words = licence.words.as_str();
        let Some(start) = words.find(standard_words) else {
            return false;
        };
        let end = start + standard_words.len();
        let at_word_start = start == 0 || words[..start].ends_with(' ');
        let at_word_end = end == words.len() || words[end..].starts_with(' ');
        if !at_word_start || !at_word_end {
            return false;
        }
        let title_only = words[..start]
            .split(|c: char| !(c.is_alphanumeric() || c == '.'))
            .map(|word| word.trim_matches('.'))
            .filter(|word| !word.is_empty())
            .all(|word| TITLE_WORDS.contains(&word));
        if !title_only {
            return false;
        }
        let mut tail = words[end..].trim();
        if term.id == "Apache-2.0"
            && let Some(rest) = tail.strip_prefix(self.appendix_words.as_str())
        {
            tail = rest.trim();
        }
        let exception_words = |id: &str| {
            self.exceptions
                .get(id)
                .map(|exception| exception.words.as_str())
        };
        match &term.exception {
            Some(exception) => exception_words(exception) == Some(tail),
            None => {
                tail.is_empty()
                    || sibling_exceptions
                        .iter()
                        .any(|exception| exception_words(exception) == Some(tail))
            }
        }
    }

    /// The key of the text of one licence. `found` is the text of the
    /// package's own licence file for it, when it has one (with the words of
    /// the exception, if the licence has one); `owner` names the package, for
    /// the key and for errors; `sibling_exceptions` are the exceptions of the
    /// other licences of the package.
    pub fn key_for(
        &mut self,
        term: &Term,
        found: Option<&str>,
        owner: &str,
        sibling_exceptions: &[String],
    ) -> Result<String, String> {
        let name = term.name();
        let standard = self.standard_text(term);
        let Some(found) = found else {
            let Some((key, standard)) = standard else {
                return Err(self.missing_text(term, owner));
            };
            return Ok(self.add(&key, &key, &standard));
        };
        if let Some((key, standard)) = standard
            && self.says_the_standard_words(&words_of(found), term, sibling_exceptions)
        {
            return Ok(self.add(&key, &key, &standard));
        }
        Ok(self.add_own(&name, owner, found))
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
    /// pointer to a licence, a notice file).
    pub fn statement(&mut self, licence_name: &str, owner: &str, text: &str) -> String {
        self.add_own(licence_name, owner, text)
    }

    /// Add a text of its own under `<licence>:<owner>`, or the same key with
    /// a number when that key holds other words.
    fn add_own(&mut self, name: &str, owner: &str, text: &str) -> String {
        if let Some(key) = self.keys_by_text.get(&normalised(text)) {
            return key.clone();
        }
        let base = format!("{name}:{owner}");
        let mut key = base.clone();
        let mut number = 2;
        while self.used.contains_key(&key) {
            key = format!("{base}#{number}");
            number += 1;
        }
        self.add(&key, name, text)
    }

    /// The key of a text: the key that already holds the same text, or
    /// `key`, which then holds it.
    fn add(&mut self, key: &str, name: &str, text: &str) -> String {
        let full_text = text.trim().to_string();
        let identity = normalised(&full_text);
        if let Some(existing) = self.keys_by_text.get(&identity) {
            return existing.clone();
        }
        self.keys_by_text.insert(identity, key.to_string());
        self.used.insert(
            key.to_string(),
            LicenceText {
                licence_text_key: key.to_string(),
                licence_name: name.to_string(),
                full_text,
            },
        );
        key.to_string()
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
    path: PathBuf,
    text: String,
    words: String,
}

impl LicenceFile {
    fn read(path: &Path) -> Option<Self> {
        let name = path.file_name()?.to_string_lossy().to_string();
        Self::read_named(path, name)
    }

    /// A file shown under a name of its own: its path in the package, for a
    /// file in a folder (`LICENSES/MIT.txt`).
    fn read_named(path: &Path, name: String) -> Option<Self> {
        let text = read_text(path)?;
        let words = words_of(&text);
        Some(Self {
            name,
            path: path.to_path_buf(),
            text,
            words,
        })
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

/// What a file of a package folder is to the list, by its name.
#[derive(Clone, Copy, PartialEq, Eq)]
enum FileKind {
    /// `LICENSE`, `LICENCE`, `COPYING`, `UNLICENSE`, with any suffix: the
    /// files the licences of the package are matched to.
    Licence,
    /// `NOTICE`, `NOTICES`, `NOTICE.txt`. The Apache licence asks for them to
    /// be passed on with the work.
    Notice,
    /// Any other file that names a licence, a notice, a copyright, third
    /// parties or patents (`THIRD-PARTY-LICENSE`, `ThirdPartyNotices.txt`,
    /// `COPYRIGHT`, `PATENTS`, `ROME-LICENSE-MIT`), and an `AUTHORS` file
    /// with copyright lines: listed as it is, after the licences.
    Extra,
    /// `AUTHORS`, an extra only when it holds copyright lines.
    Authors,
    Other,
}

/// The words in a file name that make it an extra file of the package.
const EXTRA_NAME_WORDS: &[&str] = &[
    "license",
    "licence",
    "copying",
    "copyright",
    "notice",
    "third-party",
    "third_party",
    "thirdparty",
    "patents",
];

/// Files of code or settings, whatever their name (`license.js`,
/// `.licenserc.yaml`): they are no texts to pass on.
const CODE_SUFFIXES: &[&str] = &[
    ".rs", ".js", ".mjs", ".cjs", ".ts", ".json", ".yaml", ".yml", ".toml", ".py", ".sh",
];

fn file_kind(name: &str) -> FileKind {
    let lower = name.to_lowercase();
    if lower.starts_with('.') || CODE_SUFFIXES.iter().any(|suffix| lower.ends_with(suffix)) {
        return FileKind::Other;
    }
    if ["license", "licence", "copying", "unlicense"]
        .iter()
        .any(|start| lower.starts_with(start))
    {
        FileKind::Licence
    } else if lower.starts_with("notice") {
        FileKind::Notice
    } else if EXTRA_NAME_WORDS.iter().any(|word| lower.contains(word)) {
        FileKind::Extra
    } else if lower.starts_with("authors") {
        FileKind::Authors
    } else {
        FileKind::Other
    }
}

/// The entries of a folder, in name order.
fn entries(folder: &Path) -> Vec<PathBuf> {
    let mut paths: Vec<PathBuf> = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .collect();
    paths.sort();
    paths
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_default()
}

/// The licence, notice and extra files of a package.
struct PackageFiles {
    licences: Vec<LicenceFile>,
    notices: Vec<LicenceFile>,
    extras: Vec<LicenceFile>,
}

/// The files of a package folder that the list reads. At the top of the
/// folder each file by its kind; the files of a `LICENSES` folder (REUSE) as
/// licence files; the licence, notice and extra files of a `third_party`
/// folder and of each folder in it as extras. And the file the package
/// declares (`license-file`), when it has one, read from exactly the path it
/// names.
fn package_files(folder: Option<&Path>, declared: Option<&Path>) -> PackageFiles {
    let mut found = PackageFiles {
        licences: Vec::new(),
        notices: Vec::new(),
        extras: Vec::new(),
    };
    let add = |found: &mut PackageFiles, path: &Path, name: String, kind: FileKind| {
        if kind == FileKind::Other {
            return;
        }
        let Some(file) = LicenceFile::read_named(path, name) else {
            return;
        };
        match kind {
            FileKind::Licence => found.licences.push(file),
            FileKind::Notice => found.notices.push(file),
            FileKind::Extra => found.extras.push(file),
            FileKind::Authors if !copyright_lines(&file.text).is_empty() => {
                found.extras.push(file);
            }
            FileKind::Authors | FileKind::Other => {}
        }
    };
    for path in folder.map(entries).unwrap_or_default() {
        let name = file_name(&path);
        let lower = name.to_lowercase();
        if path.is_file() {
            add(&mut found, &path, name.clone(), file_kind(&name));
        } else if path.is_dir() && (lower == "licenses" || lower == "licences") {
            for inner in entries(&path).iter().filter(|inner| inner.is_file()) {
                let inner_name = format!("{name}/{}", file_name(inner));
                add(&mut found, inner, inner_name, FileKind::Licence);
            }
        } else if path.is_dir()
            && ["third_party", "third-party", "thirdparty"].contains(&lower.as_str())
        {
            let mut files: Vec<PathBuf> = Vec::new();
            for inner in entries(&path) {
                if inner.is_dir() {
                    files.extend(entries(&inner));
                } else {
                    files.push(inner);
                }
            }
            for file in files.iter().filter(|file| file.is_file()) {
                let kind = match file_kind(&file_name(file)) {
                    kind @ (FileKind::Other | FileKind::Authors) => kind,
                    _ => FileKind::Extra,
                };
                let shown = file.strip_prefix(folder.unwrap_or(Path::new("")));
                let shown = shown.unwrap_or(file).to_string_lossy().to_string();
                add(&mut found, file, shown, kind);
            }
        }
    }
    if let Some(path) = declared {
        let real = |path: &Path| std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        let declared_real = real(path);
        if !found
            .licences
            .iter()
            .any(|file| real(&file.path) == declared_real)
            && let Some(file) = LicenceFile::read(path)
        {
            found.licences.push(file);
        }
    }
    found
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
/// licence and notice files. Each licence of the package gets its own file,
/// found by the words of the file and by its name; a licence with no file
/// gets its standard text; the exception of a licence keeps its text. A
/// package that names a licence file and no licence (`license-file`) gets
/// exactly that file. After the licences come the texts of the package that
/// no licence took (a `LICENSE-THIRD-PARTY`, a `COPYING` note), its extra
/// files (`THIRD-PARTY-LICENSE`, `COPYRIGHT`) and its notice files, so no
/// notice it ships is left out.
pub fn package_texts(
    registry: &mut TextRegistry,
    package: &PackageInfo,
) -> Result<(Vec<String>, Vec<String>), String> {
    let PackageFiles {
        licences: files,
        notices,
        extras,
    } = package_files(package.folder, package.declared_file);
    let terms = &package.terms;
    let has_standard: Vec<bool> = terms
        .iter()
        .map(|term| registry.standard_text(term).is_some())
        .collect();
    let declared = package.declared_file.and_then(|path| {
        let real = |path: &Path| std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        files.iter().find(|file| real(&file.path) == real(path))
    });
    let mut chosen: Vec<Option<&LicenceFile>> = terms
        .iter()
        .map(|term| {
            if term.id == CUSTOM_LICENCE {
                declared
            } else {
                registry.pick_file(&files, term)
            }
        })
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

    let exceptions: Vec<String> = terms
        .iter()
        .filter_map(|term| term.exception.clone())
        .collect();
    let mut keys: Vec<String> = Vec::new();
    let mut problem: Option<String> = None;
    for (term, file) in terms.iter().zip(&chosen) {
        let text = file.map(|file| with_exception(registry, term, &file.text));
        match registry.key_for(term, text.as_deref(), package.name, &exceptions) {
            Ok(key) if !keys.contains(&key) => keys.push(key),
            Ok(_) => {}
            Err(message) => {
                problem.get_or_insert(message);
            }
        }
    }
    // A licence file no licence took, and each extra file, is a notice of
    // the package too, unless it says what a file that was taken says, or the
    // standard words of a licence of the package.
    for file in unclaimed(&chosen).into_iter().chain(&extras) {
        let repeats_a_taken_file = chosen
            .iter()
            .flatten()
            .any(|taken| taken.words == file.words);
        let says_a_standard_text = terms
            .iter()
            .any(|term| registry.says_the_standard_words(&file.words, term, &exceptions));
        if !repeats_a_taken_file && !says_a_standard_text {
            let key = registry.statement(&file.name, package.name, &file.text);
            if !keys.contains(&key) {
                keys.push(key);
            }
        }
    }
    for file in &notices {
        if file.text.trim().is_empty() {
            continue;
        }
        let key = registry.statement("NOTICE", package.name, &file.text);
        if !keys.contains(&key) {
            keys.push(key);
        }
    }
    // The copyright lines of every licence and notice file of the package
    // are notices of it, whichever licence the file is for.
    let mut copyright: Vec<String> = Vec::new();
    for file in files.iter().chain(&notices).chain(&extras) {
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
            .key_for(&zlib, Some("The zlib words, first version"), "pkg", &[])
            .unwrap();
        let second = registry
            .key_for(&zlib, Some("The zlib words, second version"), "pkg", &[])
            .unwrap();
        let first_again = registry
            .key_for(&zlib, Some("The  zlib words,\nfirst version"), "pkg", &[])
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
    fn a_text_with_more_than_a_title_is_kept_and_notices_are_listed() {
        let mit = include_str!("texts/MIT.txt");
        let apache = include_str!("texts/Apache-2.0.txt");
        let appendix = include_str!("texts/Apache-2.0-appendix.txt");

        // A title and the Apache appendix add nothing: the standard key.
        let folder = tempfile::tempdir().unwrap();
        let titled = format!("The MIT License (MIT)\n\nCopyright (c) 2020 A\n\n{mit}");
        let found = package_in(folder.path(), "MIT", &[("LICENSE", &titled)]);
        assert_eq!(found.keys, ["MIT"]);
        let folder = tempfile::tempdir().unwrap();
        let with_appendix = format!("{apache}\n{appendix}");
        let found = package_in(folder.path(), "Apache-2.0", &[("LICENSE", &with_appendix)]);
        assert_eq!(found.keys, ["Apache-2.0"]);

        // A term after the standard words is kept, in a text of its own.
        let folder = tempfile::tempdir().unwrap();
        let extra = format!("{mit}\nThe Software shall not be used for evil.\n");
        let found = package_in(folder.path(), "MIT", &[("LICENSE", &extra)]);
        assert_eq!(found.keys, ["MIT:pkg"]);
        assert!(found.texts[0].full_text.contains("not be used for evil"));

        // A notice file and a licence file that no licence took are listed
        // after the licence.
        let folder = tempfile::tempdir().unwrap();
        let found = package_in(
            folder.path(),
            "Apache-2.0",
            &[
                ("LICENSE", apache),
                (
                    "NOTICE.txt",
                    "Pkg\nCopyright 2021 Pkg Makers\nIncludes code of X.",
                ),
                ("LICENSE-THIRD-PARTY", "X is under these words of its own."),
            ],
        );
        assert_eq!(
            found.keys,
            ["Apache-2.0", "LICENSE-THIRD-PARTY:pkg", "NOTICE:pkg"]
        );
        assert_eq!(found.copyright, ["Copyright 2021 Pkg Makers"]);
    }

    #[test]
    fn every_licence_or_notice_file_of_a_package_is_read() {
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path();
        let mit = include_str!("texts/MIT.txt");
        std::fs::create_dir_all(root.join("LICENSES")).unwrap();
        std::fs::write(root.join("LICENSES/MIT.txt"), mit).unwrap();
        std::fs::create_dir_all(root.join("third_party/x")).unwrap();
        std::fs::write(
            root.join("third_party/x/LICENSE"),
            "Copyright 2019 X Makers\nX words.",
        )
        .unwrap();
        std::fs::write(root.join("third_party/x/lib.c"), "int x;").unwrap();
        let found = package_in(
            root,
            "MIT",
            &[
                ("THIRD-PARTY-LICENSE", "Bundled Y, under words of its own."),
                ("COPYRIGHT", "Copyright 2020 Pkg Makers"),
                ("AUTHORS", "Copyright 2021 An Author"),
                ("AUTHORS.md", "A list of names"),
                (".licenserc.yaml", "header: settings"),
            ],
        );
        assert_eq!(
            found.keys,
            [
                "MIT",
                "AUTHORS:pkg",
                "COPYRIGHT:pkg",
                "THIRD-PARTY-LICENSE:pkg",
                "third_party/x/LICENSE:pkg"
            ]
        );
        assert_eq!(
            found.copyright,
            [
                "Copyright 2021 An Author",
                "Copyright 2020 Pkg Makers",
                "Copyright 2019 X Makers"
            ]
        );
    }

    #[test]
    fn a_declared_licence_file_is_read_from_its_own_path() {
        let folder = tempfile::tempdir().unwrap();
        std::fs::create_dir(folder.path().join("legal")).unwrap();
        std::fs::write(folder.path().join("legal/LICENSE"), "The declared words").unwrap();
        std::fs::write(folder.path().join("LICENSE"), "Other words at the root").unwrap();
        let declared = folder.path().join("legal/LICENSE");
        let mut registry = TextRegistry::new();
        let package = PackageInfo::custom("pkg", Some(folder.path()), &declared);
        let (keys, _) = package_texts(&mut registry, &package).unwrap();
        let texts = registry.finish();
        let text_of = |key: &str| {
            let text = texts.iter().find(|t| t.licence_text_key == key);
            text.unwrap().full_text.clone()
        };
        assert_eq!(text_of(&keys[0]), "The declared words");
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
