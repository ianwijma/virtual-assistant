//! Repeats the alarm sound for as long as a timer that rang here still rings.
//! It needs no window: a timer is heard as long as the app runs.
//!
//! Which timers ring is kept in memory, forgotten on restart: a timer that
//! still rings after a restart shows its card again, without the sound.

use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

/// From the start of one alarm sound to the start of the next. The sound
/// itself takes 750 ms.
const REPEAT_EVERY: Duration = Duration::from_millis(1500);

/// One occurrence that rings: the timer's id and the moment it was due.
type Occurrence = (String, i64);

/// Whether an occurrence (the timer's id, and when it was due) still rings on
/// this device.
type StillRings = Box<dyn Fn(&str, i64) -> bool + Send + Sync>;

#[derive(Default)]
struct Rings {
    occurrences: Vec<Occurrence>,
    /// Whether the repeating thread runs.
    repeating: bool,
}

struct Inner {
    rings: Mutex<Rings>,
    still_rings: StillRings,
    /// Plays the alarm sound once.
    play: Box<dyn Fn() + Send + Sync>,
    repeat_every: Duration,
}

/// The alarm sound of the timers that ring.
pub struct Alarm {
    inner: Arc<Inner>,
}

impl Alarm {
    pub fn new(
        still_rings: impl Fn(&str, i64) -> bool + Send + Sync + 'static,
        play: impl Fn() + Send + Sync + 'static,
    ) -> Self {
        Self::repeating(still_rings, play, REPEAT_EVERY)
    }

    fn repeating(
        still_rings: impl Fn(&str, i64) -> bool + Send + Sync + 'static,
        play: impl Fn() + Send + Sync + 'static,
        repeat_every: Duration,
    ) -> Self {
        Self {
            inner: Arc::new(Inner {
                rings: Mutex::default(),
                still_rings: Box::new(still_rings),
                play: Box::new(play),
                repeat_every,
            }),
        }
    }

    /// A timer rings: the sound starts, or goes on, until every timer that
    /// rang is stopped, snoozed or gone. Several timers make one sound.
    pub fn ring(&self, timer_id: String, due_at: i64) {
        let mut rings = self.inner.rings();
        rings.occurrences.push((timer_id, due_at));
        if rings.repeating {
            return;
        }
        let inner = self.inner.clone();
        let spawned = std::thread::Builder::new()
            .name("heem-alarm".into())
            .spawn(move || inner.repeat());
        match spawned {
            Ok(_) => rings.repeating = true,
            Err(error) => eprintln!("heem: could not sound the alarm: {error}"),
        }
    }
}

impl Inner {
    fn rings(&self) -> MutexGuard<'_, Rings> {
        self.rings.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn repeat(&self) {
        loop {
            {
                let mut rings = self.rings();
                rings
                    .occurrences
                    .retain(|(timer_id, due_at)| (self.still_rings)(timer_id, *due_at));
                if rings.occurrences.is_empty() {
                    // Under the same lock as `ring`, so no ring is missed.
                    rings.repeating = false;
                    return;
                }
            }
            (self.play)();
            std::thread::sleep(self.repeat_every);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    /// Wait until `reached` holds, for five seconds at most.
    fn wait_until(reached: impl Fn() -> bool) {
        for _ in 0..500 {
            if reached() {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("it did not come");
    }

    #[test]
    fn the_alarm_repeats_until_the_last_timer_stops_and_starts_again() {
        let ringing: Arc<Mutex<Vec<String>>> = Arc::default();
        let played = Arc::new(AtomicUsize::new(0));
        let (asked, counted) = (ringing.clone(), played.clone());
        let alarm = Alarm::repeating(
            move |timer_id, _| asked.lock().unwrap().iter().any(|id| id == timer_id),
            move || {
                counted.fetch_add(1, Ordering::SeqCst);
            },
            Duration::from_millis(5),
        );
        let repeats = || alarm.inner.rings().repeating;

        ringing.lock().unwrap().extend(["a".into(), "b".into()]);
        alarm.ring("a".into(), 1);
        alarm.ring("b".into(), 2);
        wait_until(|| played.load(Ordering::SeqCst) >= 3);

        // One is stopped: the other goes on.
        ringing.lock().unwrap().retain(|id| id != "a");
        let before = played.load(Ordering::SeqCst);
        wait_until(|| played.load(Ordering::SeqCst) >= before + 3);
        assert!(repeats());

        ringing.lock().unwrap().clear();
        wait_until(|| !repeats());
        let stopped_at = played.load(Ordering::SeqCst);
        std::thread::sleep(Duration::from_millis(50));
        assert_eq!(played.load(Ordering::SeqCst), stopped_at);

        // A snoozed timer that rings again is heard again.
        ringing.lock().unwrap().push("a".into());
        alarm.ring("a".into(), 1);
        wait_until(|| played.load(Ordering::SeqCst) > stopped_at);
    }
}
