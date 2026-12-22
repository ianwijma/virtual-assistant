//! The order of one person's enrolment submits: one at a time, in the order the
//! server received them, on every connection of the person.

use std::collections::{BTreeSet, HashMap};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use heem_core::ports::PortError;
use heem_protocol::ids::{PersonId, Timestamp};
use tokio::sync::watch;

use super::VoiceStore;

/// The attempts of one person that are not over. Never empty.
struct Line {
    live: BTreeSet<u64>,
    /// The smallest live number: the attempt whose turn it is. Changed only
    /// under the lock of [`Lines`], together with `live`.
    turn: watch::Sender<u64>,
}

type Lines = HashMap<PersonId, Line>;

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The line of enrolment submits of each person. People do not wait for each
/// other. A person with no live attempt has no entry.
#[derive(Default)]
pub struct EnrolmentQueue {
    /// Held while a submit is received: its time, number and place are taken
    /// in one step, so they agree. Taken before `lines`, never after it.
    receiving: Mutex<()>,
    /// Never held during database work, so dropping an attempt does not wait
    /// for the database.
    lines: Arc<Mutex<Lines>>,
}

impl EnrolmentQueue {
    /// Number a submit, read the time it was received from `now`, and put it
    /// last in its person's line.
    pub(super) fn begin(
        &self,
        store: &Arc<dyn VoiceStore>,
        person: &PersonId,
        now: impl FnOnce() -> Timestamp,
    ) -> Result<Attempt, PortError> {
        let _receiving = locked(&self.receiving);
        let received_at = now();
        let number = store.begin_enrolment(person)?;
        let mut lines = locked(&self.lines);
        // Numbers only grow, so a new one never takes the turn of a live one.
        let line = lines.entry(person.clone()).or_insert_with(|| Line {
            live: BTreeSet::new(),
            turn: watch::Sender::new(number),
        });
        line.live.insert(number);
        Ok(Attempt {
            number,
            received_at,
            person: person.clone(),
            store: store.clone(),
            lines: self.lines.clone(),
            turn: line.turn.subscribe(),
        })
    }
}

/// One submit's place in the line. Dropping it, whatever the outcome (done,
/// refused, failed, panicked or never run), gives up only its own place, and
/// removes the attempt's row.
pub struct Attempt {
    number: u64,
    received_at: Timestamp,
    person: PersonId,
    store: Arc<dyn VoiceStore>,
    lines: Arc<Mutex<Lines>>,
    turn: watch::Receiver<u64>,
}

impl Attempt {
    /// Wait until every submit received earlier from the same person is over.
    pub(super) async fn wait_for_turn(&mut self) {
        let number = self.number;
        // The sender lives as long as this attempt is in the line, so this
        // cannot end with an error.
        let _ = self.turn.wait_for(|turn| *turn == number).await;
    }

    /// The attempt number, in the order received.
    pub(super) fn number(&self) -> u64 {
        self.number
    }

    /// When the submit was received, in the same order as the numbers.
    pub(super) fn received_at(&self) -> Timestamp {
        self.received_at
    }
}

impl Drop for Attempt {
    fn drop(&mut self) {
        {
            let mut lines = locked(&self.lines);
            if let Some(line) = lines.get_mut(&self.person) {
                line.live.remove(&self.number);
                match line.live.first() {
                    Some(first) => {
                        line.turn.send_replace(*first);
                    }
                    None => {
                        lines.remove(&self.person);
                    }
                }
            }
        }
        // The row goes off the async workers. It may go late or not at all: only
        // this attempt ever looks at it, its number is never reused, and the
        // next start-up clears what is left.
        let store = self.store.clone();
        let person = self.person.clone();
        let number = self.number;
        let remove_row = move || {
            if let Err(error) = store.finish_enrolment(&person, number) {
                tracing::warn!("an enrolment attempt could not be cleared: {error}");
            }
        };
        match tokio::runtime::Handle::try_current() {
            Ok(runtime) => {
                runtime.spawn_blocking(remove_row);
            }
            // Without a runtime there is no async worker to hold up.
            Err(_) => remove_row(),
        }
    }
}
