//! The logic around the device's saved copy of the household's data: it answers
//! the page (`device_copy.*`) from the device store, puts what the person
//! changes in the outbox, and folds what the server sends.
//!
//! It runs in the installed app and in a browser. What differs between the two
//! is the [`Host`]. In a browser a write counts only once
//! `DeviceStore::saved` says so, so nothing here says before that that
//! something is done.

// The `eprintln!` of the device store shadows the standard one in the whole
// crate: its observer hears the lines of this crate too.
#[macro_use(eprintln)]
extern crate heem_device_store;

mod clipboard;
mod device_copy;
mod device_list_writes;
mod device_lists;
mod device_refused_changes;
mod device_timer_writes;
mod figure_updates;
mod home_file_routes;
mod host;
mod page_notices;
mod ring_due_timers;
mod timer_fold;
mod timers;

use heem_core::ports::PortError;
use heem_device_store::{self as storage, DeviceStore, refused_values, system_calendar};

pub use clipboard::{fetch_clipboard_content, sha256_hex};
pub use device_copy::{DeviceCopy, Notice, Tell, TellTimers, TimersNotice};
pub use figure_updates::{FigureQueue, figure_updates};
pub use home_file_routes::{
    HomeFileRoute, clipboard_content_route, figure_package_route, person_photo_route,
    wallpaper_picture_route,
};
pub use host::{HomeFiles, Host, Task};
pub use page_notices::tell_page_of_changes;
pub use ring_due_timers::{RingSink, Ringing, ring_due_timers};
pub use timer_fold::{OnTimerEvent, fold_timer_events};
pub use timers::{snooze_timer, stop_timer};

/// What a write to the store came to, once it is really stored.
async fn once_stored<T>(
    store: &DeviceStore,
    written: Result<T, PortError>,
) -> Result<T, PortError> {
    let written = written?;
    store.saved().await?;
    Ok(written)
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    #[test]
    fn a_line_of_this_crate_reaches_the_observer_of_the_store() {
        static LINES: Mutex<Vec<String>> = Mutex::new(Vec::new());
        heem_device_store::observe_log_lines(|line| LINES.lock().unwrap().push(line.to_owned()));
        eprintln!("heem: line {}", 7);
        assert!(LINES.lock().unwrap().contains(&"heem: line 7".to_owned()));
    }
}
