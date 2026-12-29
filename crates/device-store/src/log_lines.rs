//! What this crate logs, also told to the app: it keeps its last lines for a
//! bug report.
//!
//! The `eprintln!` below shadows the standard one in every module declared
//! after this one, and in the crates that take it with `#[macro_use]`
//! (`heem-device-copy`).

use std::sync::OnceLock;

static OBSERVER: OnceLock<fn(&str)> = OnceLock::new();

/// Tell `observer` each line logged with the `eprintln!` of this crate. Only
/// the first one is kept.
pub fn observe_log_lines(observer: fn(&str)) {
    let _ = OBSERVER.set(observer);
}

/// For the macro below only.
#[doc(hidden)]
pub fn tell_log_line(line: &str) {
    if let Some(observer) = OBSERVER.get() {
        observer(line);
    }
}

/// `eprintln!`, and the line is told to the app.
#[macro_export]
macro_rules! eprintln {
    ($($argument:tt)*) => {{
        let line = ::std::format!($($argument)*);
        ::std::eprintln!("{line}");
        $crate::tell_log_line(&line);
    }};
}
