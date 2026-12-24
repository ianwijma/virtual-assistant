//! Starting an application from its desktop entry.

use std::path::Path;
use std::process::Stdio;

use super::desktop_entry::{DesktopEntry, Environment, display_name, is_listed, read_entry};
use crate::storage::installed_applications::InstalledApplication;

/// Field codes for files and URLs, and the deprecated ones. The launcher
/// passes no files, so they are dropped.
const DROPPED_CODES: &str = "fFuUdDnNvm";

/// What the field codes `%i`, `%c` and `%k` stand for.
pub struct ExecContext<'a> {
    pub name: &'a str,
    pub icon: Option<&'a str>,
    pub desktop_file_path: &'a str,
    /// The address `%u` or `%U` stands for. Without one of the codes it is
    /// the last argument.
    pub link: Option<&'a str>,
}

/// Split an Exec value (already unescaped as a string) into the program and
/// its arguments, as the desktop entry specification says: double quotes
/// group, a backslash inside quotes escapes `"`, `` ` ``, `$` and `\`, `%%` is
/// a `%`, `%i` becomes `--icon <Icon>`, `%c` the name, `%k` the file path, the
/// file and URL codes are dropped (an argument that was only a code goes with
/// it) and any other code is an error. No shell is involved.
pub fn exec_arguments(exec: &str, context: &ExecContext) -> Result<Vec<String>, String> {
    let mut arguments = Vec::new();
    let mut current = String::new();
    // An argument is kept when it has a literal character or was quoted.
    let mut has_content = false;
    let mut in_quotes = false;
    let mut link = context.link;
    let mut characters = exec.chars();
    while let Some(character) = characters.next() {
        match character {
            '"' => {
                in_quotes = !in_quotes;
                has_content = true;
            }
            '\\' if in_quotes => match characters.next() {
                Some(escaped @ ('"' | '`' | '$' | '\\')) => {
                    current.push(escaped);
                    has_content = true;
                }
                Some(other) => {
                    current.push('\\');
                    current.push(other);
                    has_content = true;
                }
                None => {
                    current.push('\\');
                    has_content = true;
                }
            },
            '%' => match characters.next() {
                Some('%') => {
                    current.push('%');
                    has_content = true;
                }
                Some('c') => {
                    current.push_str(context.name);
                    has_content = true;
                }
                Some('k') => {
                    current.push_str(context.desktop_file_path);
                    has_content = true;
                }
                Some('i') => {
                    if has_content {
                        arguments.push(std::mem::take(&mut current));
                        has_content = false;
                    }
                    if let Some(icon) = context.icon {
                        arguments.push("--icon".to_owned());
                        arguments.push(icon.to_owned());
                    }
                }
                // Never in the name of the program to start.
                Some('u' | 'U') if link.is_some() && !arguments.is_empty() => {
                    current.push_str(link.take().unwrap_or_default());
                    has_content = true;
                }
                Some(code) if DROPPED_CODES.contains(code) => {}
                Some(other) => return Err(format!("unknown field code %{other} in Exec: {exec}")),
                None => return Err(format!("Exec ends with a lone %: {exec}")),
            },
            space if space.is_whitespace() && !in_quotes => {
                if has_content {
                    arguments.push(std::mem::take(&mut current));
                }
                current.clear();
                has_content = false;
            }
            other => {
                current.push(other);
                has_content = true;
            }
        }
    }
    if in_quotes {
        return Err(format!("unclosed quote in Exec: {exec}"));
    }
    if has_content {
        arguments.push(current);
    }
    if arguments.is_empty() {
        return Err(format!("empty Exec: {exec}"));
    }
    arguments.extend(link.map(str::to_owned));
    Ok(arguments)
}

/// The program and arguments of an entry, and the folder to run it in.
pub fn command_of(
    entry: &DesktopEntry,
    desktop_file_path: &str,
    environment: &Environment,
    link: Option<&str>,
) -> Result<(Vec<String>, Option<std::path::PathBuf>), String> {
    let name = display_name(entry, environment.locale.as_deref()).unwrap_or_default();
    let arguments = exec_arguments(
        entry.exec.as_deref().unwrap_or_default(),
        &ExecContext {
            name: &name,
            icon: entry.icon.as_deref().filter(|icon| !icon.is_empty()),
            desktop_file_path,
            link,
        },
    )?;
    // A `Path` that is not a folder is a start error, not a reason to run
    // somewhere else; without one the program starts in the home folder.
    let folder = match entry.path.as_deref().filter(|path| !path.is_empty()) {
        Some(path) if Path::new(path).is_dir() => Some(Path::new(path).to_path_buf()),
        Some(path) => return Err(format!("the working folder {path} does not exist")),
        None => std::env::var_os("HOME").map(Into::into),
    };
    Ok((arguments, folder))
}

/// Start the application and return at once. The desktop file is read again:
/// an application removed or changed since the index was made is refused. A
/// thread waits for the program to end, so it leaves no zombie process behind.
pub fn launch(application: &InstalledApplication) -> Result<(), String> {
    let environment = Environment::from_process();
    let entry = read_entry(Path::new(&application.desktop_file_path))
        .filter(|entry| is_listed(entry, &environment))
        .ok_or_else(|| {
            format!(
                "{} is no longer installed or cannot be started",
                application.application_name
            )
        })?;
    let (arguments, folder) =
        command_of(&entry, &application.desktop_file_path, &environment, None)?;
    start(&arguments, folder, &application.application_name)
}

/// Run a program with its arguments, never through a shell.
pub fn start(
    arguments: &[String],
    folder: Option<std::path::PathBuf>,
    application_name: &str,
) -> Result<(), String> {
    let mut command = crate::child_environment::command(&arguments[0]);
    command
        .args(&arguments[1..])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    if let Some(folder) = folder {
        command.current_dir(folder);
    }
    let mut child = command
        .spawn()
        .map_err(|error| format!("could not start {application_name}: {error}"))?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}
