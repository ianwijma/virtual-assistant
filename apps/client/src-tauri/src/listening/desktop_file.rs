//! The desktop file of the app (Linux). The GlobalShortcuts portal knows the
//! app by it, and the person can bind a command in the desktop's own settings
//! to it. It is written once and never overwritten.

use std::path::Path;

/// The name of the desktop file: the app's identifier from `tauri.conf.json`.
const FILE_NAME: &str = "app.heem.client.desktop";

/// Write the desktop file into `applications_dir` when it is missing. Returns
/// whether it was written.
pub fn write_when_missing(applications_dir: &Path, exe: &Path) -> std::io::Result<bool> {
    let path = applications_dir.join(FILE_NAME);
    if path.exists() {
        return Ok(false);
    }
    std::fs::create_dir_all(applications_dir)?;
    let content = format!(
        "[Desktop Entry]\nType=Application\nName=Heem\nExec={}\nTerminal=false\nNoDisplay=true\n",
        quoted_exec(exe)
    );
    std::fs::write(path, content)?;
    Ok(true)
}

/// The executable as one argument of `Exec=`: in double quotes, with `"`, `` ` ``,
/// `$` and `\` escaped by a backslash, and `%` doubled. The value is also a
/// string of the file, where every backslash is written twice.
fn quoted_exec(exe: &Path) -> String {
    let mut quoted = String::from("\"");
    for c in exe.display().to_string().chars() {
        match c {
            '"' | '`' | '$' => {
                quoted.push_str("\\\\");
                quoted.push(c);
            }
            '\\' => quoted.push_str("\\\\\\\\"),
            '%' => quoted.push_str("%%"),
            _ => quoted.push(c),
        }
    }
    quoted.push('"');
    quoted
}

/// Write the desktop file of this app into the user's applications folder
/// when it is missing. A failure is logged and ignored.
#[cfg(target_os = "linux")]
pub fn write_in_app() {
    use std::path::PathBuf;

    let data_home = std::env::var_os("XDG_DATA_HOME")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share")));
    let Some(data_home) = data_home else {
        eprintln!("heem: no data folder for the desktop file");
        return;
    };
    let exe = match std::env::current_exe() {
        Ok(exe) => exe,
        Err(error) => {
            eprintln!("heem: could not write the desktop file: {error}");
            return;
        }
    };
    if let Err(error) = write_when_missing(&data_home.join("applications"), &exe) {
        eprintln!("heem: could not write the desktop file: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_with_a_space_is_one_quoted_argument() {
        assert_eq!(
            quoted_exec(Path::new("/opt/Heem Client/heem-client")),
            "\"/opt/Heem Client/heem-client\""
        );
        assert_eq!(
            quoted_exec(Path::new("/a\"b$c\\d")),
            "\"/a\\\\\"b\\\\$c\\\\\\\\d\""
        );
    }

    #[test]
    fn written_when_missing_and_never_overwritten() {
        let directory = tempfile::tempdir().unwrap();
        let applications = directory.path().join("applications");
        let exe = Path::new("/opt/heem/heem");

        assert!(write_when_missing(&applications, exe).unwrap());
        let content = std::fs::read_to_string(applications.join(FILE_NAME)).unwrap();
        assert!(content.contains("Exec=\"/opt/heem/heem\"\n"));
        assert!(content.contains("NoDisplay=true"));

        std::fs::write(applications.join(FILE_NAME), "mine").unwrap();
        assert!(!write_when_missing(&applications, exe).unwrap());
        assert_eq!(
            std::fs::read_to_string(applications.join(FILE_NAME)).unwrap(),
            "mine"
        );
    }
}
