//! `cargo run -p heem-xtask -- tokens [--check]`: turn the token source in
//! `packages/tokens/src` into the generated CSS in `packages/tokens/generated`.

mod color;
mod contrast;
mod css;
mod motion;
mod node;
mod source;
mod tailwind;

use source::Source;
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn generated_dir() -> PathBuf {
    root().join("packages/tokens/generated")
}

fn load() -> Result<Source, String> {
    Source::load(&root().join("packages/tokens/src"))
}

/// The generated files, as name and text.
fn generate(src: &Source) -> Result<Vec<(&'static str, String)>, String> {
    let flat = src.resolve(&[("theme", "light")])?;
    Ok(vec![
        ("tokens.css", css::generate(src)?),
        ("tailwind.css", tailwind::generate(&flat)),
        ("motion.ts", motion::generate(src)?),
    ])
}

/// The names of the generated files that differ from what the source gives.
fn stale() -> Result<Vec<&'static str>, String> {
    let dir = generated_dir();
    let files = generate(&load()?)?;
    let differ = |name: &str, text: &String| {
        std::fs::read_to_string(dir.join(name)).ok().as_ref() != Some(text)
    };
    Ok(files
        .iter()
        .filter(|(name, text)| differ(name, text))
        .map(|(name, _)| *name)
        .collect())
}

/// Write the files, or with `--check` only compare them. The files are
/// written before the contrast is judged, so a failing pair can be seen in
/// the output; the command still fails.
pub fn run(args: &[String]) -> Result<(), String> {
    let check = args.iter().any(|a| a == "--check");
    if args.iter().any(|a| a != "--check") {
        return Err("usage: cargo run -p heem-xtask -- tokens [--check]".to_string());
    }
    let src = load()?;
    let mut problems = Vec::new();
    if check {
        let names = stale()?;
        if !names.is_empty() {
            problems.push(format!(
                "out of date: {}. Run `cargo run -p heem-xtask -- tokens`.",
                names.join(", ")
            ));
        }
    } else {
        let dir = generated_dir();
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        for (name, text) in generate(&src)? {
            std::fs::write(dir.join(name), text).map_err(|e| format!("{name}: {e}"))?;
        }
    }
    let report = contrast::check(&contrast::rows(&src)?);
    if !report.warnings.is_empty() {
        eprintln!(
            "warning: known contrast shortfalls, waiting for the owner (docs/open-questions.md):\n  {}",
            report.warnings.join("\n  ")
        );
    }
    if !report.errors.is_empty() {
        problems.push(format!(
            "contrast too low:\n  {}",
            report.errors.join("\n  ")
        ));
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(problems.join("\n"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_files_are_current() {
        assert_eq!(
            stale().unwrap(),
            Vec::<&str>::new(),
            "run `cargo run -p heem-xtask -- tokens`"
        );
    }

    #[test]
    fn every_contrast_pair_passes_except_known_shortfalls() {
        let rows = contrast::rows(&load().unwrap()).unwrap();
        assert!(!rows.is_empty());
        let report = contrast::check(&rows);
        assert!(report.errors.is_empty(), "{}", report.errors.join("\n"));
    }
}
