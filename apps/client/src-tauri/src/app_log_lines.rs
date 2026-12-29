//! The app's last log lines, kept in memory for a bug report: one ring for the
//! whole process, never written to disk.
//!
//! The crate-local `eprintln!` below shadows the standard one, so every line the
//! app logs is also kept, with no change to the call. That works only because
//! `lib.rs` declares this module with `#[macro_use]` before every other `mod`.
//! Of the other crates only the lines of the saved copy (the device store and
//! the logic around it) come here. The page sends its errors with
//! [`app_log_lines_keep`] (`apps/client/src/appLogLines.ts`).

use std::collections::VecDeque;
use std::sync::{Mutex, Once};

/// How many lines are kept: the last ones.
const LINES_KEPT: usize = 200;

/// The most characters kept of one line: the server's own limit.
const LINE_CHARS_MAX: usize = 180;

static LINES: Mutex<VecDeque<String>> = Mutex::new(VecDeque::new());

/// `cargo test` runs its tests side by side in one process, so they share the ring. A
/// test that keeps a line and looks for it later, or for its absence, holds this.
#[cfg(test)]
pub static RING_OF_ONE_TEST: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// `eprintln!`, and the line is kept.
macro_rules! eprintln {
    ($($argument:tt)*) => {{
        let line = ::std::format!($($argument)*);
        ::std::eprintln!("{line}");
        $crate::app_log_lines::keep(&line);
    }};
}

fn push(lines: &mut VecDeque<String>, text: &str) {
    for line in text.lines() {
        if lines.len() == LINES_KEPT {
            lines.pop_front();
        }
        lines.push_back(line.chars().take(LINE_CHARS_MAX).collect());
    }
}

/// Keep `text`, one entry per line of it.
pub fn keep(text: &str) {
    push(&mut LINES.lock().unwrap_or_else(|e| e.into_inner()), text);
}

/// The kept lines, the oldest first.
pub fn recent() -> Vec<String> {
    let lines = LINES.lock().unwrap_or_else(|e| e.into_inner());
    lines.iter().cloned().collect()
}

/// Note that the app started, and keep the saved copy's lines and the message
/// and place of every panic, before doing what was done before. Asked again, it does nothing.
pub fn keep_panics() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        heem_device_store::observe_log_lines(keep);
        eprintln!("heem: version {} started", heem_bridge::APP_VERSION);
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |panic| {
            keep(&panic.to_string());
            previous(panic);
        }));
    });
}

/// Lines from the page, the oldest first.
#[tauri::command]
pub fn app_log_lines_keep(lines: Vec<String>) {
    for line in lines {
        keep(&line);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_oldest_line_goes_and_a_long_line_is_cut() {
        let mut lines = VecDeque::new();
        for number in 1..=LINES_KEPT + 1 {
            push(&mut lines, &format!("line {number}"));
        }
        assert_eq!(lines.len(), LINES_KEPT);
        assert_eq!(lines.front().map(String::as_str), Some("line 2"));

        push(&mut lines, &"é".repeat(LINE_CHARS_MAX + 1));
        assert_eq!(lines.back(), Some(&"é".repeat(LINE_CHARS_MAX)));
    }

    #[test]
    fn eprintln_in_the_crate_reaches_the_ring() {
        let number = 7;
        eprintln!("heem: ring test {number}");
        assert!(recent().contains(&"heem: ring test 7".to_owned()));
    }
}
