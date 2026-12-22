//! The order of one person's enrolment submits: one at a time, in the order the
//! server received them, on every connection of the person.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use heem_core::ports::PortError;
use heem_protocol::ids::PersonId;
use tokio::sync::watch;

use super::VoiceStore;

/// Who is last in line for each person, and the attempt that holds that place.
type Tails = HashMap<PersonId, (u64, watch::Receiver<()>)>;

fn locked(tails: &Mutex<Tails>) -> MutexGuard<'_, Tails> {
    tails.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The line of enrolment submits of each person. People do not wait for each
/// other. A person with nothing waiting has no entry.
#[derive(Default)]
pub struct EnrolmentQueue {
    tails: Arc<Mutex<Tails>>,
}

impl EnrolmentQueue {
    /// Number a submit and put it last in its person's line. The number and the
    /// place are taken in one step, so they agree.
    pub(super) fn begin(
        &self,
        store: &Arc<dyn VoiceStore>,
        person: &PersonId,
    ) -> Result<Attempt, PortError> {
        let mut tails = locked(&self.tails);
        let number = store.begin_enrolment(person)?;
        let (done, tail) = watch::channel(());
        let previous = tails
            .insert(person.clone(), (number, tail))
            .map(|(_, previous)| previous);
        Ok(Attempt {
            number,
            person: person.clone(),
            store: store.clone(),
            tails: self.tails.clone(),
            previous,
            _done: done,
        })
    }
}

/// One submit's place in the line. Dropping it, whatever the outcome (done,
/// refused, failed, panicked or never run), lets the next one go and removes
/// the attempt's row.
pub struct Attempt {
    number: u64,
    person: PersonId,
    store: Arc<dyn VoiceStore>,
    tails: Arc<Mutex<Tails>>,
    previous: Option<watch::Receiver<()>>,
    /// Dropped last: the submit behind this one waits for it to drop.
    _done: watch::Sender<()>,
}

impl Attempt {
    /// Wait until every submit received earlier from the same person is over.
    pub(super) async fn wait_for_turn(&mut self) {
        if let Some(mut previous) = self.previous.take() {
            // Nothing is ever sent: this ends when the earlier attempt drops.
            let _ = previous.changed().await;
        }
    }

    /// The attempt number, in the order received.
    pub(super) fn number(&self) -> u64 {
        self.number
    }
}

impl Drop for Attempt {
    fn drop(&mut self) {
        if let Err(error) = self.store.finish_enrolment(&self.person, self.number) {
            tracing::warn!("an enrolment attempt could not be cleared: {error}");
        }
        let mut tails = locked(&self.tails);
        if tails
            .get(&self.person)
            .is_some_and(|(number, _)| *number == self.number)
        {
            tails.remove(&self.person);
        }
    }
}
