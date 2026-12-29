//! What this crate logs, also told to the app: it keeps its last lines for a
//! bug report.
//!
//! The `eprintln!` below shadows the standard one in every module declared
//! after this one.

use std::sync::OnceLock;

static OBSERVER: OnceLock<fn(&str)> = OnceLock::new();

/// Tell `observer` each line this crate logs. Only the first one is kept.
pub fn observe_log_lines(observer: fn(&str)) {
    let _ = OBSERVER.set(observer);
}

pub(crate) fn tell(line: &str) {
    if let Some(observer) = OBSERVER.get() {
        observer(line);
    }
}

/// `eprintln!`, and the line is told to the app.
macro_rules! eprintln {
    ($($argument:tt)*) => {{
        let line = ::std::format!($($argument)*);
        ::std::eprintln!("{line}");
        $crate::log_lines::tell(&line);
    }};
}
