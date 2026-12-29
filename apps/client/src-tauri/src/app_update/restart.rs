//! Starting the updated app. It starts only once this process is gone: before
//! that it would hand over to this one (single instance), and find the data
//! folder and the desktop's services still taken.

use std::io;
use std::os::unix::process::CommandExt;
use std::path::Path;

use tauri::AppHandle;

use crate::child_environment;

/// Wait for the process `$1`, then become `$2`. One that is still there after
/// half a minute is told to end, and killed five seconds later: the new app is
/// never started beside it.
const WAIT_THEN_START: &str = r#"
lives() { kill -0 "$1" 2>/dev/null; }
wait_for() { n=0; while lives "$1" && [ "$n" -lt "$2" ]; do sleep 0.1; n=$((n+1)); done; }
wait_for "$1" 300
if lives "$1"; then
  kill -TERM "$1" 2>/dev/null
  wait_for "$1" 50
  if lives "$1"; then
    kill -KILL "$1" 2>/dev/null
    wait_for "$1" 50
  fi
fi
exec "$2"
"#;

/// Quit, and start `program` with no arguments, as a normal start: the flags of
/// this run, such as a start in the tray, do not carry over.
pub fn restart(app: &AppHandle, program: &Path) -> io::Result<()> {
    // An AppImage's own variables are taken out, so the new one sets its own.
    child_environment::command("/bin/sh")
        .args(["-c", WAIT_THEN_START, "sh"])
        .arg(std::process::id().to_string())
        .arg(program)
        // Not inside the mount of the AppImage that goes.
        .current_dir("/")
        .process_group(0)
        .spawn()?;
    app.exit(0);
    Ok(())
}
