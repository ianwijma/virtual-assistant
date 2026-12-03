//! Builds espeak-ng (GPL-3.0-or-later) from its pinned source release, with its
//! language data, and links it in. The phonemes for the voices come from it.
//!
//! The source is downloaded once with `curl` and checked against a fixed
//! SHA-256. Set `HEEM_ESPEAK_NG_ARCHIVE` to a copy of the archive to build
//! offline. Needs `cmake`, a C and C++ compiler, `curl` and `tar`.
//!
//! espeak-ng's data compiler cuts file names that pass about 230 bytes, which
//! long build paths do. So the build runs in a short directory under the
//! temporary directory, and only the results are copied into `OUT_DIR`.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::{env, fs};

use sha2::{Digest, Sha256};

const VERSION: &str = "1.52.0";
const ARCHIVE_URL: &str = "https://github.com/espeak-ng/espeak-ng/archive/refs/tags/1.52.0.tar.gz";
const ARCHIVE_SHA256: &str = "bb4338102ff3b49a81423da8a1a158b420124b055b60fa76cfb4b18677130a23";
const PATH_FLAG: &str = "-DN_PATH_HOME=1024";

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=HEEM_ESPEAK_NG_ARCHIVE");

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let result_dir = out_dir.join("espeak-ng");
    let stamp = result_dir.join(".built");
    // The stamp names the version and the build flags, so a change of either
    // rebuilds espeak-ng.
    let stamp_text = format!("{VERSION} {PATH_FLAG}");
    if fs::read_to_string(&stamp).ok().as_deref() != Some(stamp_text.as_str()) {
        let _ = fs::remove_dir_all(&result_dir);
        build_in_short_directory(&out_dir, &result_dir);
        fs::write(&stamp, stamp_text).expect("write the build stamp");
    }

    println!(
        "cargo:rustc-link-search=native={}",
        result_dir.join("lib").display()
    );
    println!("cargo:rustc-link-lib=static=espeak-ng");
    println!("cargo:rustc-link-lib=static=ucd");
    println!("cargo:rustc-link-lib=static=speechPlayer");
    println!("cargo:rustc-link-lib=dylib=stdc++");
    // The directory that holds `espeak-ng-data`.
    println!(
        "cargo:rustc-env=HEEM_ESPEAK_DATA={}",
        result_dir.join("share").display()
    );
}

/// Build espeak-ng and copy its three static libraries and its data into
/// `result_dir`.
fn build_in_short_directory(out_dir: &Path, result_dir: &Path) {
    let work_dir = env::temp_dir().join(format!("heem-espeak-{}", std::process::id()));
    let _ = fs::remove_dir_all(&work_dir);
    fs::create_dir_all(&work_dir).expect("create the build directory");

    run(Command::new("tar")
        .arg("xzf")
        .arg(fetch_archive(out_dir))
        .arg("-C")
        .arg(&work_dir));
    // The build and the install go into the source directory itself: the data
    // compiler looks for `phsource` next to the build directory.
    let source_dir = work_dir.join(format!("espeak-ng-{VERSION}"));
    cmake::Config::new(&source_dir)
        .out_dir(&source_dir)
        .profile("Release")
        .define("BUILD_SHARED_LIBS", "OFF")
        .define("ENABLE_TESTS", "OFF")
        .define("USE_ASYNC", "OFF")
        .define("USE_LIBPCAUDIO", "OFF")
        .define("USE_LIBSONIC", "OFF")
        .define("USE_MBROLA", "OFF")
        // espeak-ng 1.52 asks for an older CMake than CMake 4 accepts.
        .define("CMAKE_POLICY_VERSION_MINIMUM", "3.5")
        // espeak-ng keeps its data path in a 160 byte buffer (`N_PATH_HOME`,
        // `#ifndef`-guarded in speech.h) and silently cuts longer paths.
        .cflag(PATH_FLAG)
        .cxxflag(PATH_FLAG)
        .build();

    let library_dir = result_dir.join("lib");
    let data_dir = result_dir.join("share");
    fs::create_dir_all(&library_dir).expect("create the library directory");
    fs::create_dir_all(&data_dir).expect("create the data directory");
    for library in [
        source_dir.join("lib/libespeak-ng.a"),
        source_dir.join("build/src/ucd-tools/libucd.a"),
        source_dir.join("build/src/speechPlayer/libspeechPlayer.a"),
    ] {
        let name = library.file_name().expect("a library file name");
        fs::copy(&library, library_dir.join(name)).expect("copy a library");
    }
    run(Command::new("cp")
        .arg("-r")
        .arg(source_dir.join("share/espeak-ng-data"))
        .arg(&data_dir));
    let _ = fs::remove_dir_all(&work_dir);
}

/// The path of the checked espeak-ng source archive.
fn fetch_archive(out_dir: &Path) -> PathBuf {
    let archive = match env::var_os("HEEM_ESPEAK_NG_ARCHIVE") {
        Some(path) => PathBuf::from(path),
        None => {
            let archive = out_dir.join(format!("espeak-ng-{VERSION}.tar.gz"));
            if !archive.exists() {
                run(Command::new("curl")
                    .args([
                        "--fail",
                        "--silent",
                        "--show-error",
                        "--location",
                        "--output",
                    ])
                    .arg(&archive)
                    .arg(ARCHIVE_URL));
            }
            archive
        }
    };

    let bytes = fs::read(&archive).expect("read the espeak-ng archive");
    let digest = Sha256::digest(&bytes);
    let hex: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
    assert_eq!(
        hex,
        ARCHIVE_SHA256,
        "{} is not the espeak-ng {VERSION} source archive",
        archive.display()
    );
    archive
}

fn run(command: &mut Command) {
    let status = command.status().expect("start a build tool");
    assert!(status.success(), "{command:?} failed");
}
