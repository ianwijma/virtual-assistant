//! Installing a `.deb`: the package's own root-owned helper, run with `pkexec`
//! (`packaging/desktop/heem-install-update`).

use std::io::{BufRead, BufReader};
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::process::Stdio;

use super::download::CheckedPackage;
use crate::child_environment;

const PKEXEC: &str = "/usr/bin/pkexec";
const HELPER: &str = "/usr/lib/heem/heem-install-update";
/// The line the helper prints once it runs as root, so the password was given.
const INSTALLING_LINE: &str = "heem-install-update: installing";
/// What `pkexec` answers when the person closed the password question.
const DISMISSED: i32 = 126;

#[derive(Debug, PartialEq, Eq)]
pub enum DebOutcome {
    Installed,
    Dismissed,
}

/// Run the helper, and call `on_installing` once the password was given. Waits
/// as long as the question and `apt-get` take.
pub fn install(
    version: &str,
    package: &CheckedPackage,
    on_installing: impl Fn(),
) -> Result<DebOutcome, String> {
    check_helper(Path::new(HELPER))?;
    // The helper asks GitHub for the checksum of this version itself.
    let mut child = child_environment::command(PKEXEC)
        .arg(HELPER)
        .arg(version)
        .arg(&package.path)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|error| format!("could not start pkexec: {error}"))?;
    if let Some(output) = child.stdout.take() {
        // Read to the end, so that `apt-get` never waits for a reader.
        for line in BufReader::new(output).split(b'\n').map_while(Result::ok) {
            if line == INSTALLING_LINE.as_bytes() {
                on_installing();
            }
        }
    }
    let status = child.wait().map_err(|error| error.to_string())?;
    match status.code() {
        Some(0) => Ok(DebOutcome::Installed),
        Some(DISMISSED) => Ok(DebOutcome::Dismissed),
        _ => Err(format!("the install helper ended with {status}")),
    }
}

/// The helper runs as root: it and every folder above it must belong to root
/// and be writable by nobody else.
fn check_helper(helper: &Path) -> Result<(), String> {
    for (depth, path) in helper.ancestors().enumerate() {
        let found = std::fs::symlink_metadata(path)
            .map_err(|error| format!("{}: {error}", path.display()))?;
        let right_kind = if depth == 0 {
            found.is_file() && found.mode() & 0o100 != 0
        } else {
            found.is_dir()
        };
        if !right_kind || found.uid() != 0 || found.mode() & 0o022 != 0 {
            return Err(format!("{} is not safe to run as root", path.display()));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::process::Command;

    use super::*;

    #[test]
    fn a_helper_that_this_person_could_change_is_not_run() {
        let folder = tempfile::tempdir().unwrap();
        let helper = folder.path().join("heem-install-update");
        std::fs::write(&helper, "#!/bin/sh\n").unwrap();
        assert!(check_helper(&helper).is_err());
    }

    /// The helper's refusals, which need no root and change nothing.
    #[test]
    fn the_helper_refuses_a_bad_version_and_a_bad_path() {
        let helper = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../packaging/desktop/heem-install-update");
        let code = |arguments: &[&str]| {
            Command::new("/bin/sh")
                .arg(&helper)
                .args(arguments)
                .env_remove("PKEXEC_UID")
                .output()
                .unwrap()
                .status
                .code()
        };
        assert_eq!(code(&[]), Some(64));
        for version in [
            "",
            "v1.0.0",
            "1.0",
            "01.0.0",
            "1.0.0-rc.01",
            "1.0.0-rc.1000",
            "1.0.0-beta.1",
            "1.0.0/../x",
            "1.0.0\n2.0.0",
        ] {
            assert_eq!(code(&[version, "/tmp/a.deb"]), Some(64), "{version:?}");
        }
        for path in ["a.deb", "/tmp/a.txt", "/tmp/a b.deb", "/tmp/../etc/a.deb"] {
            assert_eq!(code(&["1.0.0", path]), Some(64), "{path}");
        }

        // Nothing but a file is read: each of these ends before GitHub is asked.
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("file");
        std::fs::write(&file, "x").unwrap();
        let link = folder.path().join("link.deb");
        std::os::unix::fs::symlink(&file, &link).unwrap();
        let pipe = folder.path().join("pipe.deb");
        let made = Command::new("mkfifo").arg(&pipe).status().unwrap();
        assert!(made.success());
        for path in [link, pipe, folder.path().join("missing.deb")] {
            let path = path.to_str().unwrap();
            assert_eq!(code(&["0.0.1-rc.999", path]), Some(67), "{path}");
        }
    }
}
