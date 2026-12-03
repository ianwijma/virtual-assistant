//! `figure-pack <built-dir> <manifest> <out.zip>`: packs a built figure into a stored zip.

use std::path::PathBuf;
use std::process::ExitCode;

use heem_figure::pack_folder;

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [built_dir, manifest, out] = arguments.as_slice() else {
        eprintln!("usage: figure-pack <built-dir> <manifest> <out.zip>");
        return ExitCode::from(2);
    };
    let out = PathBuf::from(out);
    let bytes = match pack_folder(&PathBuf::from(built_dir), &PathBuf::from(manifest)) {
        Ok(bytes) => bytes,
        Err(error) => {
            eprintln!("figure-pack: {error}");
            return ExitCode::FAILURE;
        }
    };
    if let Some(folder) = out.parent()
        && let Err(error) = std::fs::create_dir_all(folder)
    {
        eprintln!("figure-pack: {}: {error}", folder.display());
        return ExitCode::FAILURE;
    }
    if let Err(error) = std::fs::write(&out, &bytes) {
        eprintln!("figure-pack: {}: {error}", out.display());
        return ExitCode::FAILURE;
    }
    println!("{} ({} bytes)", out.display(), bytes.len());
    ExitCode::SUCCESS
}
