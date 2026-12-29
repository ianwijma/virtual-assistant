//! What the saved copy logs in a browser: it goes to the console, and the last
//! lines are kept in memory for a bug report, as the installed app does.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::sync::Once;

/// How many lines are kept: the last ones.
const LINES_KEPT: usize = 200;

/// The most characters kept of one line: the server's own limit.
const LINE_CHARS_MAX: usize = 180;

thread_local! {
    static LINES: RefCell<VecDeque<String>> = const { RefCell::new(VecDeque::new()) };
}

fn keep(text: &str) {
    LINES.with_borrow_mut(|lines| {
        for line in text.lines() {
            if lines.len() == LINES_KEPT {
                lines.pop_front();
            }
            lines.push_back(line.chars().take(LINE_CHARS_MAX).collect());
        }
    });
}

/// The kept lines, the oldest first.
pub fn recent() -> Vec<String> {
    LINES.with_borrow(|lines| lines.iter().cloned().collect())
}

/// Keep the lines of the saved copy from now on, and the message and place of a
/// panic. Without this a browser shows neither. Asked again, it does nothing.
pub fn start() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        heem_device_store::observe_log_lines(|line| {
            keep(line);
            web_sys::console::log_1(&line.into());
        });
        std::panic::set_hook(Box::new(|panic| {
            let text = panic.to_string();
            keep(&text);
            web_sys::console::error_1(&text.into());
        }));
    });
}
