//! `cargo run -p heem-xtask -- licences --out <dir>`: the list of everything
//! third party that ships with Heem, as `<dir>/licences.json` (read by the
//! Licences screens) and `<dir>/THIRD-PARTY.txt` (the same list as plain
//! text, for the release).
//!
//! One list with everything, the same in every app. Nothing is left out. It
//! holds:
//!
//! - the models and voices of `crates/voice/models.toml`;
//! - `bundled.toml`: fonts, icons, sounds and native libraries, by hand;
//! - every Rust crate of the repository (`xtask` and the Tauri `src-tauri`
//!   crates too) and every normal, build and development dependency of
//!   them, from `cargo metadata --locked`;
//! - every TypeScript package of the repository and every package of its
//!   lockfiles (`bun.lock`, and the `package-lock.json` of an npm project of
//!   its own such as `figures/tools/external`): development, optional and
//!   peer packages, of every platform, each version once. A package is read
//!   from where it is installed (`just install` installs the packages of
//!   every platform bun can; an npm project needs its own `npm ci`), with its
//!   licence and notice files. One that no machine installs is listed with
//!   the licence `not_installed.toml` names for it, and the licence and
//!   notice files of it that are vendored in `vendored/`.
//!   Any other package that is not installed fails the list, so the list
//!   does not depend on the machine. No network.
//!
//! The list is made at build time and not kept in git (`just licences`).

mod hand_kept;
mod npm_packages;
mod rust_crates;
mod texts;

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use texts::TextRegistry;

const USAGE: &str = "usage: cargo run -p heem-xtask -- licences --out <dir>";

/// Who is named for a crate or package of the repository, which has no author.
const OWN_PUBLISHER: &str = "The Heem authors";
const OWN_LINK: &str = "https://github.com/ianwijma/virtual-assistant";

/// The groups of the list, in display order.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum EntryGroup {
    ModelsAndVoices,
    Fonts,
    IconsAndSounds,
    Libraries,
}

impl EntryGroup {
    fn title(self) -> &'static str {
        match self {
            Self::ModelsAndVoices => "Models and voices",
            Self::Fonts => "Fonts",
            Self::IconsAndSounds => "Icons and sounds",
            Self::Libraries => "Libraries",
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct LicenceText {
    pub licence_text_key: String,
    pub licence_name: String,
    pub full_text: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct Entry {
    pub entry_group: EntryGroup,
    pub entry_name: String,
    pub entry_version: Option<String>,
    pub publisher_name: String,
    pub source_link: String,
    pub licence_name: String,
    pub copyright_lines: Vec<String>,
    pub licence_text_keys: Vec<String>,
    /// The `model_kind` of the catalogue, only for entries from the catalogue.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model_kind: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct LicenceList {
    pub heem_version: String,
    pub licence_texts: Vec<LicenceText>,
    pub licence_entries: Vec<Entry>,
}

fn repository_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

/// A folder of `xtask/src/licences/vendored/`: licence and notice files
/// copied unchanged from upstream, for what is not installed here. It must
/// exist, so a typo in a table fails the list instead of dropping notices.
fn vendored_path(relative: &str) -> Result<PathBuf, String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src/licences/vendored")
        .join(relative);
    if path.exists() {
        Ok(path)
    } else {
        Err(format!(
            "xtask/src/licences/vendored/{relative} does not exist"
        ))
    }
}

pub fn run(args: &[String]) -> Result<(), String> {
    let out = match args {
        [flag, dir] if flag == "--out" => PathBuf::from(dir),
        _ => return Err(USAGE.to_string()),
    };
    let list = build(&repository_root(), false)?;
    std::fs::create_dir_all(&out).map_err(|e| format!("{}: {e}", out.display()))?;
    let json = serde_json::to_string_pretty(&list).map_err(|e| e.to_string())?;
    std::fs::write(out.join("licences.json"), format!("{json}\n"))
        .map_err(|e| format!("licences.json: {e}"))?;
    std::fs::write(out.join("THIRD-PARTY.txt"), plain_text(&list))
        .map_err(|e| format!("THIRD-PARTY.txt: {e}"))?;
    println!(
        "wrote {} entries and {} licence texts to {}",
        list.licence_entries.len(),
        list.licence_texts.len(),
        out.display()
    );
    Ok(())
}

/// Make the list for the workspace at `root`. `offline` keeps `cargo
/// metadata` from using the network (the test fixture has no registry).
fn build(root: &Path, offline: bool) -> Result<LicenceList, String> {
    let mut registry = TextRegistry::new();
    // The catalogue comes first: it is the file that may be missing, and the
    // cheapest to check.
    let mut entries =
        hand_kept::model_entries(&root.join("crates/voice/models.toml"), &mut registry)?;
    let (bundled, listed_by_hand) = hand_kept::bundled_entries(&mut registry)?;
    entries.extend(bundled);
    let (heem_version, crates) =
        rust_crates::entries(&rust_crates::manifests(root), offline, &mut registry)?;
    entries.extend(crates);
    entries.extend(npm_packages::entries(
        root,
        &listed_by_hand,
        &npm_packages::not_installed_table()?,
        &mut registry,
    )?);

    entries.sort_by_cached_key(|entry| {
        (
            entry.entry_group,
            entry.entry_name.to_lowercase(),
            entry.entry_version.clone(),
        )
    });
    entries.dedup_by(|a, b| {
        a.entry_group == b.entry_group
            && a.entry_name == b.entry_name
            && a.entry_version == b.entry_version
    });
    Ok(LicenceList {
        heem_version,
        licence_texts: registry.finish(),
        licence_entries: entries,
    })
}

/// The width the list part of `THIRD-PARTY.txt` is wrapped to. The licence
/// texts are kept as they are: their line breaks are part of them.
const TEXT_WIDTH: usize = 78;

/// `text` wrapped to `TEXT_WIDTH`, the first line after `first`, the others
/// after `next`. A word longer than the line (a link) stays whole.
fn wrapped(text: &str, first: &str, next: &str) -> String {
    let mut out = String::new();
    let mut line = first.to_string();
    let mut line_has_word = false;
    for word in text.split_whitespace() {
        if line_has_word && line.chars().count() + 1 + word.chars().count() > TEXT_WIDTH {
            out.push_str(&line);
            out.push('\n');
            line = next.to_string();
            line_has_word = false;
        }
        if line_has_word {
            line.push(' ');
        }
        line.push_str(word);
        line_has_word = true;
    }
    out.push_str(&line);
    out.push('\n');
    out
}

/// How an entry is named in the text: its name and version.
fn entry_label(entry: &Entry) -> String {
    match &entry.entry_version {
        Some(version) => format!("{} {version}", entry.entry_name),
        None => entry.entry_name.clone(),
    }
}

/// The same list as plain text, UTF-8, for the release: first the entries
/// grouped as the Licences screen groups them, then every licence text once,
/// under its key, with the entries that use it. The same order every run.
fn plain_text(list: &LicenceList) -> String {
    let mut text = format!(
        "Third-party notices for Heem {}\n\nThe models, fonts, icons, sounds and libraries below are part of Heem.\nTheir licence texts follow the list, each once, with the entries that use it.\n",
        list.heem_version
    );
    let mut users: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    let mut group: Option<EntryGroup> = None;
    for entry in &list.licence_entries {
        if group != Some(entry.entry_group) {
            group = Some(entry.entry_group);
            let _ = write!(text, "\n\n==== {} ====\n", entry.entry_group.title());
        }
        let label = entry_label(entry);
        text.push('\n');
        text.push_str(&wrapped(&label, "", "  "));
        text.push_str(&wrapped(
            &format!("Licence: {}", entry.licence_name),
            "  ",
            "    ",
        ));
        if !entry.publisher_name.is_empty() {
            text.push_str(&wrapped(
                &format!("By: {}", entry.publisher_name),
                "  ",
                "    ",
            ));
        }
        if !entry.source_link.is_empty() {
            text.push_str(&wrapped(
                &format!("Source: {}", entry.source_link),
                "  ",
                "    ",
            ));
        }
        for line in &entry.copyright_lines {
            text.push_str(&wrapped(line, "  ", "    "));
        }
        text.push_str(&wrapped(
            &format!("Licence text: {}", entry.licence_text_keys.join(", ")),
            "  ",
            "    ",
        ));
        for key in &entry.licence_text_keys {
            users.entry(key).or_default().push(label.clone());
        }
    }
    let _ = write!(text, "\n\n==== Licence texts ====\n");
    for licence in &list.licence_texts {
        let _ = write!(
            text,
            "\n---- {} ({}) ----\n\n",
            licence.licence_text_key, licence.licence_name
        );
        if let Some(names) = users.get(licence.licence_text_key.as_str()) {
            text.push_str(&wrapped(
                &format!("Used by: {}", names.join(", ")),
                "",
                "  ",
            ));
            text.push('\n');
        }
        let _ = writeln!(text, "{}", licence.full_text.trim_end());
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn write(path: &Path, text: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    /// A crate outside the workspace folder, as a path dependency.
    fn make_crate(base: &Path, name: &str, licence: &str, files: &[(&str, &str)]) {
        let dir = base.join(name);
        write(
            &dir.join("Cargo.toml"),
            &format!(
                "[package]\nname = \"{name}\"\nversion = \"1.0.0\"\nedition = \"2021\"\nlicense = \"{licence}\"\nauthors = [\"{name} Authors <a@example.org>\"]\nrepository = \"https://example.org/{name}.git\"\n"
            ),
        );
        write(&dir.join("src/lib.rs"), "");
        for (file, text) in files {
            write(&dir.join(file), text);
        }
    }

    const MIT_BODY: &str = include_str!("texts/MIT.txt");

    /// A workspace with one member, crates that differ in licence files, a
    /// dev dependency, a TypeScript package and a catalogue.
    fn make_fixture(base: &Path) -> PathBuf {
        let deps = base.join("deps");
        let mit_one = format!("Copyright (c) 2020 One Author\n\n{MIT_BODY}");
        let mit_two = format!("Copyright (c) 2021 Two Author\n\n{MIT_BODY}");
        make_crate(&deps, "libone", "MIT", &[("LICENSE", &mit_one)]);
        make_crate(
            &deps,
            "libtwo",
            "MIT OR Apache-2.0",
            &[
                ("LICENSE-MIT", &mit_two),
                ("LICENSE-APACHE", "Apache with its own words"),
            ],
        );
        make_crate(
            &deps,
            "libthree",
            "Zlib",
            &[("LICENSE", "Copyright 2019 Z\nThe zlib words")],
        );
        make_crate(
            &deps,
            "libfour",
            "Zlib",
            &[("LICENSE", "Copyright 2019 Z\r\nThe  zlib\r\nwords\r\n")],
        );
        make_crate(&deps, "buildlib", "MIT", &[("LICENSE", &mit_one)]);
        make_crate(&deps, "devlib", "MIT", &[("LICENSE", &mit_one)]);
        make_crate(&deps, "tauridep", "MIT", &[("LICENSE", &mit_one)]);

        let root = base.join("ws");
        write(
            &root.join("Cargo.toml"),
            "[workspace]\nresolver = \"2\"\nmembers = [\"app\"]\n",
        );
        write(
            &root.join("app/Cargo.toml"),
            "[package]\nname = \"app\"\nversion = \"0.1.0\"\nedition = \"2021\"\nlicense = \"GPL-3.0-or-later\"\n\n[dependencies]\nlibone = { path = \"../../deps/libone\" }\nlibtwo = { path = \"../../deps/libtwo\" }\nlibthree = { path = \"../../deps/libthree\" }\nlibfour = { path = \"../../deps/libfour\" }\n\n[build-dependencies]\nbuildlib = { path = \"../../deps/buildlib\" }\n\n[dev-dependencies]\ndevlib = { path = \"../../deps/devlib\" }\n",
        );
        write(&root.join("app/src/lib.rs"), "");
        // A Tauri crate: not a member of the workspace, a workspace of its own.
        write(
            &root.join("apps/shell/src-tauri/Cargo.toml"),
            "[package]\nname = \"shell\"\nversion = \"0.1.0\"\nedition = \"2021\"\nlicense = \"GPL-3.0-or-later\"\n\n[workspace]\n\n[dependencies]\ntauridep = { path = \"../../../../deps/tauridep\" }\n",
        );
        write(&root.join("apps/shell/src-tauri/src/lib.rs"), "");
        // The list is made with `cargo metadata --locked`, so the lockfiles
        // exist, as they do in the repository.
        for manifest in ["Cargo.toml", "apps/shell/src-tauri/Cargo.toml"] {
            let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_string());
            let status = std::process::Command::new(cargo)
                .args(["generate-lockfile", "--offline", "--manifest-path"])
                .arg(root.join(manifest))
                .status()
                .unwrap();
            assert!(status.success(), "cannot lock {manifest}");
        }

        write(
            &root.join("crates/voice/models.toml"),
            "[[catalogue_models]]\nmodel_key = \"model-one\"\nmodel_kind = \"speech_to_text\"\ndisplay_name = \"Model one\"\npublisher_name = \"Model Maker\"\npublisher_link = \"https://example.org/model\"\nlicence_name = \"MIT\"\ncopyright_lines = [\"Copyright (c) 2024 Model Maker\"]\ninstalled_path = \"model-one\"\n",
        );

        write(
            &root.join("package.json"),
            "{\"name\":\"fixture\",\"license\":\"GPL-3.0-or-later\",\"workspaces\":{\"packages\":[\"pkg/*\"]}}",
        );
        write(
            &root.join("pkg/web/package.json"),
            "{\"name\":\"web\",\"license\":\"GPL-3.0-or-later\",\"dependencies\":{\"tsone\":\"1\"},\"devDependencies\":{\"tsdev\":\"1\"}}",
        );
        // The lockfile holds a package that only another platform installs
        // (`tsplat`, an optional dependency of `tsone`); here it is installed
        // in the layout of the isolated linker. Trailing commas, as in the
        // real file.
        write(
            &root.join("bun.lock"),
            "{\n  \"lockfileVersion\": 1,\n  \"workspaces\": {\n    \"\": { \"name\": \"fixture\", },\n  },\n  \"packages\": {\n    \"web\": [\"web@workspace:pkg/web\"],\n\n    \"tsdev\": [\"tsdev@1.0.0\", \"\", {}, \"sha512-a\"],\n\n    \"tsone\": [\"tsone@1.2.3\", \"\", { \"dependencies\": { \"tstwo\": \"1\", }, \"optionalDependencies\": { \"tsplat\": \"3.0.0\", }, }, \"sha512-b\"],\n\n    \"tsplat\": [\"tsplat@3.0.0\", \"\", { \"os\": \"freebsd\", \"cpu\": \"arm64\" }, \"sha512-c\"],\n\n    \"tstwo\": [\"tstwo@2.0.0\", \"\", {}, \"sha512-d\"],\n  },\n}\n",
        );
        write(
            &root.join("node_modules/.bun/tsplat@3.0.0/node_modules/tsplat/package.json"),
            "{\"name\":\"tsplat\",\"version\":\"3.0.0\",\"license\":\"MIT\"}",
        );
        write(
            &root.join("node_modules/.bun/tsplat@3.0.0/node_modules/tsplat/LICENSE"),
            &mit_one,
        );
        // An npm project of its own, with its own lockfile and `node_modules`.
        write(
            &root.join("tools/external/package.json"),
            "{\"name\":\"extproj\",\"private\":true,\"license\":\"GPL-3.0-only\",\"dependencies\":{\"extdep\":\"1\"}}",
        );
        write(
            &root.join("tools/external/package-lock.json"),
            "{\"name\":\"extproj\",\"lockfileVersion\":3,\"packages\":{\"\":{\"name\":\"extproj\",\"license\":\"GPL-3.0-only\"},\"node_modules/extdep\":{\"version\":\"1.0.0\",\"license\":\"MIT\"}}}",
        );
        write(
            &root.join("tools/external/node_modules/extdep/package.json"),
            "{\"name\":\"extdep\",\"version\":\"1.0.0\",\"license\":\"MIT\"}",
        );
        write(
            &root.join("node_modules/tsone/package.json"),
            "{\"name\":\"tsone\",\"version\":\"1.2.3\",\"license\":\"ISC\",\"author\":\"T One <t@example.org>\",\"repository\":\"github:one/tsone\",\"dependencies\":{\"tstwo\":\"1\"}}",
        );
        write(
            &root.join("node_modules/tsone/LICENSE"),
            "Copyright (c) T One\nISC words",
        );
        write(
            &root.join("node_modules/tstwo/package.json"),
            "{\"name\":\"tstwo\",\"version\":\"2.0.0\",\"license\":\"MIT\"}",
        );
        write(&root.join("node_modules/tstwo/LICENSE"), &mit_two);
        write(
            &root.join("node_modules/tsdev/package.json"),
            "{\"name\":\"tsdev\",\"version\":\"1.0.0\",\"license\":\"MIT\"}",
        );
        root
    }

    fn entry<'a>(list: &'a LicenceList, name: &str) -> &'a Entry {
        list.licence_entries
            .iter()
            .find(|entry| entry.entry_name == name)
            .unwrap_or_else(|| panic!("no entry {name}"))
    }

    #[test]
    fn fixture_workspace_gives_expected_entries_and_shared_texts() {
        let base = tempfile::tempdir().unwrap();
        let root = make_fixture(base.path());
        let list = build(&root, true).unwrap();

        let names: Vec<&str> = list
            .licence_entries
            .iter()
            .filter(|e| e.entry_group == EntryGroup::Libraries)
            .map(|e| e.entry_name.as_str())
            .collect();
        // Everything is listed: own crates and packages, the crate outside
        // the workspace, build and development dependencies.
        for listed in [
            "app", "buildlib", "devlib", "extdep", "extproj", "fixture", "libfour", "libone",
            "libthree", "libtwo", "shell", "tauridep", "tsdev", "tsone", "tsplat", "tstwo", "web",
        ] {
            assert!(
                names.contains(&listed),
                "{listed} is missing from {names:?}"
            );
        }
        assert_eq!(entry(&list, "app").publisher_name, OWN_PUBLISHER);
        // `-only` and `-or-later` have the same text, listed once.
        assert_eq!(entry(&list, "app").licence_text_keys, ["GPL-3.0"]);
        assert_eq!(entry(&list, "web").source_link, OWN_LINK);

        // Only an entry of the catalogue has a model kind in the JSON.
        assert_eq!(
            entry(&list, "Model one").model_kind.as_deref(),
            Some("speech_to_text")
        );
        let json = serde_json::to_value(entry(&list, "Model one")).unwrap();
        assert_eq!(json["model_kind"], "speech_to_text");
        for other in ["libone", "Inter", "tsone"] {
            assert!(entry(&list, other).model_kind.is_none());
            let json = serde_json::to_value(entry(&list, other)).unwrap();
            assert!(json.get("model_kind").is_none(), "{other} has a model_kind");
        }
        assert_eq!(
            entry(&list, "Model one").entry_group,
            EntryGroup::ModelsAndVoices
        );
        assert_eq!(entry(&list, "Inter").entry_group, EntryGroup::Fonts);
        assert_eq!(list.heem_version, "0.1.0");

        // Texts that say the standard words share the standard key.
        assert_eq!(entry(&list, "libone").licence_text_keys, ["MIT"]);
        assert_eq!(entry(&list, "buildlib").licence_text_keys, ["MIT"]);
        assert_eq!(entry(&list, "tstwo").licence_text_keys, ["MIT"]);
        assert_eq!(
            entry(&list, "libone").copyright_lines,
            ["Copyright (c) 2020 One Author"]
        );
        // A text of its own words gets a key of its own, shared by the same
        // text with other whitespace and line endings.
        assert_eq!(
            entry(&list, "libtwo").licence_text_keys,
            ["MIT", "Apache-2.0:libtwo"]
        );
        assert_eq!(
            entry(&list, "libthree").licence_text_keys,
            entry(&list, "libfour").licence_text_keys
        );
        assert_eq!(entry(&list, "tsone").licence_text_keys, ["ISC:tsone"]);
        assert_eq!(
            entry(&list, "tsone").source_link,
            "https://github.com/one/tsone"
        );

        // Every key of an entry has a text, and no text is listed twice.
        let keys: Vec<&str> = list
            .licence_texts
            .iter()
            .map(|t| t.licence_text_key.as_str())
            .collect();
        let mut unique = keys.clone();
        unique.dedup();
        assert_eq!(keys, unique);
        for entry in &list.licence_entries {
            for key in &entry.licence_text_keys {
                assert!(
                    keys.contains(&key.as_str()),
                    "no text {key} for {}",
                    entry.entry_name
                );
            }
        }
    }

    #[test]
    fn lockfile_packages_are_listed_also_when_optional_or_not_installed() {
        let base = tempfile::tempdir().unwrap();
        let root = make_fixture(base.path());
        let list = build(&root, true).unwrap();

        // An optional package of another platform that nothing requires in
        // `dependencies`, found by the lockfile and read from its folder.
        let platform = entry(&list, "tsplat");
        assert_eq!(platform.entry_version.as_deref(), Some("3.0.0"));
        assert_eq!(platform.licence_text_keys, ["MIT"]);
        assert_eq!(platform.copyright_lines, ["Copyright (c) 2020 One Author"]);

        // A package of an npm project of its own, from its `node_modules`.
        let external = entry(&list, "extdep");
        assert_eq!(external.licence_name, "MIT");
        assert_eq!(external.licence_text_keys, ["MIT"]);
        assert_eq!(entry(&list, "extproj").publisher_name, OWN_PUBLISHER);
        assert_eq!(entry(&list, "extproj").licence_text_keys, ["GPL-3.0"]);

        // A locked package that is not installed, and not in
        // `not_installed.toml`, is no guess: the list fails and says what to
        // install.
        fs::remove_dir_all(root.join("tools/external/node_modules")).unwrap();
        let message = build(&root, true).unwrap_err();
        assert!(message.contains("extdep 1.0.0"), "{message}");
        assert!(message.contains("npm ci"), "{message}");
        let lock = fs::read_to_string(root.join("bun.lock")).unwrap();
        fs::write(
            root.join("bun.lock"),
            lock.replace(
                "\"tstwo\": [",
                "\"tsgone\": [\"tsgone@4.0.0\", \"\", {}, \"sha512-e\"],\n    \"tstwo\": [",
            ),
        )
        .unwrap();
        let message = build(&root, true).unwrap_err();
        assert!(message.contains("tsgone 4.0.0"), "{message}");
        assert!(message.contains("just install"), "{message}");
    }

    #[test]
    fn plain_text_has_each_entry_and_each_licence_text_once() {
        let make = |name: &str, group, keys: &[&str]| Entry {
            entry_group: group,
            entry_name: name.to_string(),
            entry_version: Some("1.0.0".to_string()),
            publisher_name: "A Publisher".to_string(),
            source_link: "https://example.org/a-link".to_string(),
            licence_name: "MIT".to_string(),
            copyright_lines: vec!["Copyright (c) 2024 A Publisher".to_string()],
            licence_text_keys: keys.iter().map(|key| key.to_string()).collect(),
            model_kind: None,
        };
        let list = LicenceList {
            heem_version: "0.1.0".to_string(),
            licence_texts: vec![LicenceText {
                licence_text_key: "MIT".to_string(),
                licence_name: "MIT".to_string(),
                full_text: "The MIT words\nin two lines\n".to_string(),
            }],
            licence_entries: vec![
                make("Model one", EntryGroup::ModelsAndVoices, &["MIT"]),
                make("libone", EntryGroup::Libraries, &["MIT"]),
            ],
        };
        let text = plain_text(&list);
        assert_eq!(text, plain_text(&list), "the same text every time");
        // One heading per group, in order, and each entry once.
        assert!(text.find("==== Models and voices ====") < text.find("==== Libraries ===="));
        assert_eq!(text.matches("\nModel one 1.0.0\n").count(), 1);
        assert_eq!(text.matches("\nlibone 1.0.0\n").count(), 1);
        assert!(text.contains("  Source: https://example.org/a-link\n"));
        // The text is there once, with both entries that use it.
        assert_eq!(text.matches("The MIT words\nin two lines\n").count(), 1);
        assert_eq!(text.matches("\n---- MIT (MIT) ----\n").count(), 1);
        assert!(text.contains("Used by: Model one 1.0.0, libone 1.0.0\n"));
        assert!(text.lines().all(|line| line.chars().count() <= TEXT_WIDTH));
    }

    #[test]
    fn missing_catalogue_fails_with_a_clear_message() {
        let base = tempfile::tempdir().unwrap();
        let root = make_fixture(base.path());
        fs::remove_file(root.join("crates/voice/models.toml")).unwrap();
        let message = build(&root, true).unwrap_err();
        assert!(message.contains("model catalogue"), "{message}");
        assert!(message.contains("models.toml"), "{message}");
    }
}
