//! Starting an application from its Exec line.

use std::process::{Command, Stdio};

use crate::storage::installed_applications::InstalledApplication;

/// Field codes that stand for files, URLs and the like. The launcher passes
/// none, so they are dropped.
const FIELD_CODES: &str = "fFuUicdDnNvmk";

/// Split an Exec line into the program and its arguments, as the desktop entry
/// specification says: double quotes group, a backslash inside quotes escapes
/// the next character, `%%` is a `%`, and field codes are removed (an argument
/// that was only a field code goes with it).
pub fn exec_arguments(exec_line: &str) -> Result<Vec<String>, String> {
    let mut arguments = Vec::new();
    let mut current = String::new();
    // An argument is kept when it has a literal character or was quoted.
    let mut has_content = false;
    let mut in_quotes = false;
    let mut characters = exec_line.chars();
    while let Some(character) = characters.next() {
        match character {
            '"' => {
                in_quotes = !in_quotes;
                has_content = true;
            }
            '\\' if in_quotes => {
                if let Some(escaped) = characters.next() {
                    current.push(escaped);
                    has_content = true;
                }
            }
            '%' => match characters.next() {
                Some('%') => {
                    current.push('%');
                    has_content = true;
                }
                Some(code) if FIELD_CODES.contains(code) => {}
                Some(other) => {
                    current.push('%');
                    current.push(other);
                    has_content = true;
                }
                None => {
                    current.push('%');
                    has_content = true;
                }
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
        return Err(format!("unclosed quote in Exec line: {exec_line}"));
    }
    if has_content {
        arguments.push(current);
    }
    if arguments.is_empty() {
        return Err(format!("empty Exec line: {exec_line}"));
    }
    Ok(arguments)
}

/// Start the application and return at once. A thread waits for the program to
/// end, so it leaves no zombie process behind.
pub fn launch(application: &InstalledApplication) -> Result<(), String> {
    let arguments = exec_arguments(&application.exec_line)?;
    let mut command = Command::new(&arguments[0]);
    command
        .args(&arguments[1..])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    if let Some(home) = std::env::var_os("HOME") {
        command.current_dir(home);
    }
    let mut child = command
        .spawn()
        .map_err(|error| format!("could not start {}: {error}", application.application_name))?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}
