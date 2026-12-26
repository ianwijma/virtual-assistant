//! Which push-to-talk keys are down now, for the other global keys of the app.
//!
//! A held key repeats, and each repeat is matched with the modifiers held at
//! that moment. With talk key Ctrl+Shift+Space, letting go of Shift first makes
//! the next repeat Ctrl+Space, which opens the launcher (feedback 18). So a
//! command key does nothing while a talk key is down.
//!
//! On X11 a talk key is up only when its main key is up, and then no repeat
//! comes any more. A Wayland desktop may report it as up as soon as a modifier
//! is, while the main key still repeats: there a command key is also ignored for
//! a short time after, and every ignored one starts that time again.

use std::collections::HashSet;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// Longer than the wait before a held key starts to repeat (up to 660 ms).
pub const QUIET_AFTER_RELEASE: Duration = Duration::from_millis(700);

/// Called at each press of a talk key, before the press counts.
pub type PressWatcher = Arc<dyn Fn() + Send + Sync>;

#[derive(Default)]
struct Down {
    keys: HashSet<String>,
    /// How long command keys are ignored after the last talk key is up.
    quiet_after_release: Duration,
    quiet_until: Option<Instant>,
    press_watcher: Option<PressWatcher>,
}

/// The talk keys that are down. It follows the keys themselves: a press counts
/// also while the computer is locked or the microphone is muted.
#[derive(Default)]
pub struct TalkKeys(Mutex<Down>);

impl TalkKeys {
    fn down(&self) -> MutexGuard<'_, Down> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Ignore command keys for this long after a talk key is up too.
    pub fn set_quiet_after_release(&self, quiet: Duration) {
        self.down().quiet_after_release = quiet;
    }

    pub fn set_press_watcher(&self, watcher: PressWatcher) {
        self.down().press_watcher = Some(watcher);
    }

    /// The talk `key` went down or up.
    pub(super) fn set(&self, key: &str, held: bool, now: Instant) {
        let mut down = self.down();
        if held {
            let watcher = down
                .keys
                .insert(key.to_owned())
                .then(|| down.press_watcher.clone())
                .flatten();
            drop(down);
            if let Some(watcher) = watcher {
                watcher();
            }
        } else if down.keys.remove(key) && down.keys.is_empty() {
            down.quiet_until = Some(now + down.quiet_after_release);
        }
    }

    /// No release will come for the keys that are down.
    pub(super) fn clear(&self) {
        self.down().keys.clear();
    }

    /// Whether a command key pressed `now` was meant.
    pub fn allow_command(&self, now: Instant) -> bool {
        let mut down = self.down();
        if !down.keys.is_empty() {
            return false;
        }
        if down.quiet_until.is_some_and(|until| now < until) {
            down.quiet_until = Some(now + down.quiet_after_release);
            return false;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: &str = "Control+Shift+Space";

    #[test]
    fn a_command_key_does_nothing_while_a_talk_key_is_down() {
        let keys = TalkKeys::default();
        let now = Instant::now();
        assert!(keys.allow_command(now));
        keys.set(KEY, true, now);
        assert!(!keys.allow_command(now));
        keys.set("F9", true, now);
        keys.set(KEY, false, now);
        assert!(!keys.allow_command(now), "the other one is still down");
        keys.set("F9", false, now);
        assert!(keys.allow_command(now));

        // A release that never comes does not block the launcher for good.
        keys.set(KEY, true, now);
        keys.clear();
        assert!(keys.allow_command(now));
    }

    #[test]
    fn repeats_after_an_early_release_are_ignored_until_they_stop() {
        let keys = TalkKeys::default();
        keys.set_quiet_after_release(QUIET_AFTER_RELEASE);
        let start = Instant::now();
        keys.set(KEY, true, start);
        keys.set(KEY, false, start);
        // The main key repeats on for two seconds.
        let mut now = start;
        for _ in 0..20 {
            now += Duration::from_millis(100);
            assert!(!keys.allow_command(now));
        }
        assert!(keys.allow_command(now + QUIET_AFTER_RELEASE));
    }
}
