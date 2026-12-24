//! Filing a bug report or a suggestion from the settings
//! (`device_copy.feedback_file`).
//!
//! - The stored row is the truth. The core writes it with the app's version and
//!   its last log lines, and then waits for the home's answer on the page's
//!   behalf. It never sends from here.
//! - One sender per signed-in session sends every stored row, the oldest first
//!   and each once, over that session only.
//! - The page's answer is `Waiting` without such a session, when it ends, or
//!   after the one deadline that starts before the write.

use std::collections::HashSet;
use std::future::Future;
use std::sync::{Arc, Mutex};

use futures::StreamExt;
use futures::channel::{mpsc, oneshot};
use futures::future::{Either, select};
use futures_timer::Delay;
use heem_bridge::APP_VERSION;
use heem_bridge::relay::SessionId;
use heem_core::ports::PortError;
use heem_protocol::Envelope;
use heem_protocol::device_copy::DeviceWaitingChange;
use heem_protocol::feedback::{
    DeviceFeedbackFile, DeviceFeedbackOutcome, FeedbackFiled, FeedbackKind, FeedbackOutcome,
    FeedbackRefused, FileFeedback,
};
use heem_protocol::ids::ChangeId;
use heem_protocol::signin::DeviceForm;

use super::{DeviceCopy, lock};
use crate::app_log_lines;
use crate::storage::DeviceStore;
use crate::storage::waiting_feedback_reports::WaitingFeedbackReport;

/// The sender of the signed-in session, and the page's attempts that wait.
#[derive(Default)]
pub(super) struct Feedback {
    running: Option<Running>,
    waiters: Vec<Waiter>,
}

struct Running {
    session: SessionId,
    /// The keys this session has sent.
    sent: HashSet<String>,
    /// Wakes the sender for a new row. Dropping it ends an idle sender.
    wake: mpsc::UnboundedSender<()>,
}

/// One Send of the page that waits for the home's answer.
struct Waiter {
    device_report_key: String,
    answer: oneshot::Sender<FeedbackOutcome>,
}

impl Feedback {
    /// Stop the sender and give up every wait, if `session` is still its own.
    fn end(&mut self, session: SessionId) {
        if self.running.as_ref().is_some_and(|r| r.session == session) {
            self.stop();
        }
    }

    fn stop(&mut self) {
        self.running = None;
        self.waiters.clear();
    }

    /// Whether the page still waits for the answer about this report.
    fn page_waits(&self, device_report_key: &str) -> bool {
        self.waiters.iter().any(|waiter| {
            waiter.device_report_key == device_report_key && !waiter.answer.is_canceled()
        })
    }

    fn answer(&mut self, device_report_key: &str, outcome: &FeedbackOutcome) {
        while let Some(at) = self
            .waiters
            .iter()
            .position(|waiter| waiter.device_report_key == device_report_key)
        {
            let _ = self.waiters.remove(at).answer.send(outcome.clone());
        }
    }
}

fn device_type(form: DeviceForm) -> &'static str {
    match form {
        DeviceForm::Phone => "Phone",
        DeviceForm::Tablet => "Tablet",
        DeviceForm::Desktop => "Desktop",
    }
}

/// The person's words as the server keeps them (decision 1963): trimmed, then
/// cut to this many characters. Longer ones could be too big for a message.
const WORDS_CHARS_MAX: usize = 4_000;

fn cut_words(words: &str) -> String {
    words.trim().chars().take(WORDS_CHARS_MAX).collect()
}

/// The message a kept report is sent as. The platform is not kept: it cannot
/// change on a device.
fn message_of(report: WaitingFeedbackReport) -> FileFeedback {
    FileFeedback {
        device_report_key: report.device_report_key,
        kind: report.kind,
        words: report.words,
        app_version: report.app_version,
        platform: std::env::consts::OS.to_owned(),
        device_type: device_type(report.device_form).to_owned(),
        app_log_lines: report.app_log_lines,
    }
}

/// Send the stored rows of one session until it ends, or until the person
/// signs out, resets or pairs with another server.
async fn send_rows<F, Fut>(
    store: Arc<DeviceStore>,
    feedback: Arc<Mutex<Feedback>>,
    session: SessionId,
    reset_generation: u64,
    mut woken: mpsc::UnboundedReceiver<()>,
    send: F,
) where
    F: Fn(FileFeedback) -> Fut,
    Fut: Future<Output = bool>,
{
    loop {
        // A row is read and marked as sent under the one lock the answers are
        // handled under, so no answer deletes it in between. The lock is free
        // again before the send.
        let next = {
            let mut feedback = lock(&feedback);
            let Some(running) = feedback.running.as_mut().filter(|r| r.session == session) else {
                return;
            };
            let reports = store.waiting_feedback_reports().unwrap_or_else(|error| {
                eprintln!("heem: the waiting reports were not read: {error}");
                Vec::new()
            });
            // Looked at after the read: rows read after a reset are not this
            // session's to send.
            if store.reset_generation() != reset_generation {
                return;
            }
            reports
                .into_iter()
                .find(|report| running.sent.insert(report.device_report_key.clone()))
        };
        match next {
            Some(report) => {
                if !send(message_of(report)).await {
                    lock(&feedback).end(session);
                    return;
                }
            }
            None => {
                if woken.next().await.is_none() {
                    return;
                }
            }
        }
    }
}

impl DeviceCopy {
    pub(super) async fn file_feedback(&self, file: DeviceFeedbackFile) -> DeviceFeedbackOutcome {
        DeviceFeedbackOutcome {
            outcome: self.keep_and_wait(file).await,
        }
    }

    async fn keep_and_wait(&self, file: DeviceFeedbackFile) -> FeedbackOutcome {
        let deadline = Delay::new(self.save_wait);
        let report = WaitingFeedbackReport {
            device_report_key: file.device_report_key,
            kind: file.kind,
            words: cut_words(&file.words),
            app_version: APP_VERSION.to_owned(),
            device_form: file.device_form,
            written_at: crate::timers::now(),
            app_log_lines: app_log_lines::recent(),
        };
        let (answer, mut answered) = oneshot::channel();
        {
            // Held over the write, so no answer comes before the page waits.
            let mut feedback = lock(&self.feedback);
            match self.store.keep_waiting_feedback_report(&report) {
                Ok(true) => {}
                Ok(false) => return FeedbackOutcome::NotSent,
                Err(error) => {
                    eprintln!("heem: could not keep the report: {error}");
                    return FeedbackOutcome::NotSent;
                }
            }
            match feedback
                .running
                .as_ref()
                .map(|running| running.wake.clone())
            {
                Some(wake) => {
                    feedback.waiters.push(Waiter {
                        device_report_key: report.device_report_key,
                        answer,
                    });
                    let _ = wake.unbounded_send(());
                }
                // No signed-in session: nothing to wait for.
                None => drop(answer),
            }
        }
        let outcome = match select(&mut answered, deadline).await {
            Either::Left((outcome, _)) => outcome.unwrap_or(FeedbackOutcome::Waiting),
            Either::Right(_) => {
                // Closed under the lock: an answer either came already, or
                // finds that the page no longer waits.
                let mut feedback = lock(&self.feedback);
                answered.close();
                let late = answered.try_recv().ok().flatten();
                feedback
                    .waiters
                    .retain(|waiter| !waiter.answer.is_canceled());
                late.unwrap_or(FeedbackOutcome::Waiting)
            }
        };
        if outcome == FeedbackOutcome::Waiting {
            // Only now is it in the sync state.
            self.sync_state_notice.fire(());
        }
        outcome
    }

    /// The page no longer listens for this report: its wait ends as `Waiting`,
    /// and a refusal that comes now keeps the row.
    pub(super) fn give_up_feedback(&self, device_report_key: &str) {
        lock(&self.feedback)
            .waiters
            .retain(|waiter| waiter.device_report_key != device_report_key);
    }

    /// The server's answer to a report the running sender sent.
    pub(super) fn feedback_answered(&self, envelope: &Envelope) {
        let (key, refused) = if let Some(Ok(filed)) = envelope.decode::<FeedbackFiled>() {
            (filed.device_report_key, None)
        } else if let Some(Ok(refused)) = envelope.decode::<FeedbackRefused>() {
            (refused.device_report_key, Some(refused.reason))
        } else {
            return;
        };
        let mut feedback = lock(&self.feedback);
        if !feedback
            .running
            .as_ref()
            .is_some_and(|running| running.sent.contains(&key))
        {
            return;
        }
        // A refused report the page no longer waits for stays for the next
        // session.
        if refused.is_some() && !feedback.page_waits(&key) {
            return;
        }
        let deleted = self.store.delete_waiting_feedback_report(&key);
        if let Err(error) = &deleted {
            eprintln!("heem: could not drop the report: {error}");
        } else if let Some(running) = feedback.running.as_mut() {
            // A new row under this key is sent again.
            running.sent.remove(&key);
        }
        let outcome = match refused {
            None => FeedbackOutcome::Sent,
            Some(reason) if deleted.is_ok() => FeedbackOutcome::Refused { reason },
            Some(_) => FeedbackOutcome::Waiting,
        };
        feedback.answer(&key, &outcome);
        drop(feedback);
        self.sync_state_notice.fire(());
    }

    /// A connection that signed in: its sender starts.
    pub(super) fn start_feedback_sender(&self) {
        let Some(sender) = lock(&self.session).clone() else {
            return;
        };
        self.run_feedback_sender(sender.session(), move |report| {
            let sender = sender.clone();
            async move { sender.send_signed_in(&report, |_| {}).await }
        });
    }

    fn run_feedback_sender<F, Fut>(&self, session: SessionId, send: F)
    where
        F: Fn(FileFeedback) -> Fut + Send + 'static,
        Fut: Future<Output = bool> + Send + 'static,
    {
        let (wake, woken) = mpsc::unbounded();
        lock(&self.feedback).running = Some(Running {
            session,
            sent: HashSet::new(),
            wake,
        });
        tauri::async_runtime::spawn(send_rows(
            self.store.clone(),
            self.feedback.clone(),
            session,
            self.store.reset_generation(),
            woken,
            send,
        ));
    }

    /// A connection ended: its sender stops and nobody waits on it.
    pub(super) fn feedback_connection_ended(&self, session: SessionId) {
        lock(&self.feedback).end(session);
    }

    /// The sign-in was forgotten.
    pub(super) fn stop_feedback_sender(&self) {
        lock(&self.feedback).stop();
    }

    /// The waiting reports, as the sync state counts them: those the page no
    /// longer waits for.
    pub(super) fn waiting_feedback_changes(&self) -> Result<Vec<DeviceWaitingChange>, PortError> {
        let reports = self.store.waiting_feedback_reports()?;
        let feedback = lock(&self.feedback);
        Ok(reports
            .into_iter()
            .filter(|report| !feedback.page_waits(&report.device_report_key))
            .map(|report| DeviceWaitingChange {
                change_id: ChangeId(report.device_report_key),
                event_kind: match report.kind {
                    FeedbackKind::BugReport => "feedback.bug_report",
                    FeedbackKind::Suggestion => "feedback.suggestion",
                }
                .to_owned(),
                record_key: None,
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use heem_core::ports::storage::{KeptSignIn, SignInStore};
    use heem_protocol::MessageId;
    use heem_protocol::ids::{Credential, Timestamp};
    use tokio::sync::{Semaphore, mpsc::UnboundedReceiver, mpsc::unbounded_channel};

    use super::*;

    /// A signed-in device with one waiting report per key.
    async fn copy_with(keys: &[&str]) -> (Arc<DeviceCopy>, Arc<DeviceStore>, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        let store = Arc::new(DeviceStore::open(dir.path().join("device.sqlite")).unwrap());
        SignInStore::keep(
            &*store,
            KeptSignIn {
                address: "wss://home.local/connection".to_owned(),
                server_key_fingerprint: None,
                credential: Credential("c".to_owned()),
            },
        )
        .await
        .unwrap();
        for (written_at, key) in (1..).zip(keys) {
            add_report(&store, key, written_at);
        }
        let copy = DeviceCopy::new(store.clone(), Arc::new(|| None));
        (Arc::new(copy), store, dir)
    }

    fn add_report(store: &DeviceStore, key: &str, written_at: i64) {
        let report = WaitingFeedbackReport {
            device_report_key: key.to_owned(),
            kind: FeedbackKind::BugReport,
            words: "It stops.".to_owned(),
            app_version: "0.0.1".to_owned(),
            device_form: DeviceForm::Desktop,
            written_at: Timestamp(written_at),
            app_log_lines: Vec::new(),
        };
        assert!(store.keep_waiting_feedback_report(&report).unwrap());
    }

    /// A sender for `session`: the keys it sends, each held until `gate` opens.
    fn sender(copy: &DeviceCopy, session: u64, gate: Arc<Semaphore>) -> UnboundedReceiver<String> {
        let (sent, received) = unbounded_channel();
        copy.run_feedback_sender(SessionId(session), move |report| {
            let _ = sent.send(report.device_report_key);
            let gate = gate.clone();
            async move {
                gate.acquire().await.unwrap().forget();
                true
            }
        });
        received
    }

    fn open_gate() -> Arc<Semaphore> {
        Arc::new(Semaphore::new(100))
    }

    #[tokio::test]
    async fn a_refusal_without_a_waiter_keeps_the_row() {
        let (copy, store, _dir) = copy_with(&["one"]).await;
        let mut sent = sender(&copy, 1, open_gate());
        assert_eq!(sent.recv().await.as_deref(), Some("one"));
        let refused = FeedbackRefused {
            device_report_key: "one".to_owned(),
            reason: "no".to_owned(),
        };
        copy.feedback_answered(&Envelope::reply(MessageId(9), MessageId(1), &refused).unwrap());
        assert_eq!(store.waiting_feedback_reports().unwrap().len(), 1);
    }

    #[tokio::test]
    async fn each_session_sends_a_row_once_and_filed_deletes_it() {
        let (copy, store, _dir) = copy_with(&["one"]).await;
        let mut first = sender(&copy, 1, open_gate());
        assert_eq!(first.recv().await.as_deref(), Some("one"));
        copy.feedback_connection_ended(SessionId(1));
        assert_eq!(first.recv().await, None);
        let mut second = sender(&copy, 2, open_gate());
        assert_eq!(second.recv().await.as_deref(), Some("one"));
        let filed = FeedbackFiled {
            report_key: "kept".to_owned(),
            device_report_key: "one".to_owned(),
        };
        copy.feedback_answered(&Envelope::reply(MessageId(9), MessageId(1), &filed).unwrap());
        assert!(store.waiting_feedback_reports().unwrap().is_empty());
    }

    #[tokio::test]
    async fn a_row_deleted_under_the_lock_is_not_sent() {
        let (copy, store, _dir) = copy_with(&[]).await;
        let mut sent = sender(&copy, 1, open_gate());
        {
            let feedback = lock(&copy.feedback);
            add_report(&store, "one", 1);
            let running = feedback.running.as_ref().unwrap();
            running.wake.unbounded_send(()).unwrap();
            // Time for the sender to read, if it did so without the lock.
            std::thread::sleep(std::time::Duration::from_millis(200));
            store.delete_waiting_feedback_report("one").unwrap();
        }
        copy.stop_feedback_sender();
        assert_eq!(sent.recv().await, None);
    }

    #[tokio::test]
    async fn a_refusal_after_the_page_gave_up_keeps_the_row() {
        let (copy, store, _dir) = copy_with(&["one"]).await;
        let mut sent = sender(&copy, 1, open_gate());
        assert_eq!(sent.recv().await.as_deref(), Some("one"));
        let (answer, _answered) = oneshot::channel();
        lock(&copy.feedback).waiters.push(Waiter {
            device_report_key: "one".to_owned(),
            answer,
        });
        copy.give_up_feedback("one");
        let refused = FeedbackRefused {
            device_report_key: "one".to_owned(),
            reason: "no".to_owned(),
        };
        copy.feedback_answered(&Envelope::reply(MessageId(9), MessageId(1), &refused).unwrap());
        assert_eq!(store.waiting_feedback_reports().unwrap().len(), 1);
    }

    #[test]
    fn words_are_cut_by_characters() {
        let long = format!("  {}", "é".repeat(WORDS_CHARS_MAX + 1));
        assert_eq!(cut_words(&long), "é".repeat(WORDS_CHARS_MAX));
    }

    #[tokio::test]
    async fn a_sign_out_while_sending_sends_nothing_afterwards() {
        let (copy, store, _dir) = copy_with(&["one", "two"]).await;
        let gate = Arc::new(Semaphore::new(0));
        let mut sent = sender(&copy, 1, gate.clone());
        assert_eq!(sent.recv().await.as_deref(), Some("one"));
        // The store is emptied while the first one is still going out.
        SignInStore::forget(&*store).await.unwrap();
        gate.add_permits(10);
        assert_eq!(sent.recv().await, None);
    }
}
