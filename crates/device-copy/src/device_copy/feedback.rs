//! Filing a bug report or a suggestion from the settings
//! (`device_copy.feedback_file`).
//!
//! - The stored row is the truth. The core writes it with the app's version and
//!   its last log lines, and then waits for the home's answer on the page's
//!   behalf. It never sends from here.
//! - One sender per signed-in session sends every stored row, the oldest first
//!   and each once for each Send, over that session only.
//! - The page's answer is `Waiting` without such a session, when it ends, or
//!   after the one deadline that starts before the write.

use std::collections::HashSet;
use std::future::{Future, poll_fn};
use std::sync::{Arc, Mutex, OnceLock};
use std::task::Poll;
use std::time::Duration;

use futures::StreamExt;
use futures::channel::{mpsc, oneshot};
use futures::future::{Either, select};
use futures_timer::Delay;
use heem_bridge::APP_VERSION;
use heem_bridge::relay::SessionId;
use heem_core::ports::{PortError, SendOutsideWasm};
use heem_protocol::device_copy::DeviceWaitingChange;
use heem_protocol::feedback::{
    DescribeReportDevice, DeviceFeedbackFile, DeviceFeedbackOutcome, FeedbackFiled, FeedbackKind,
    FeedbackOutcome, FeedbackRefused, FileFeedback, ReportDeviceDescribed,
};
use heem_protocol::ids::ChangeId;
use heem_protocol::signin::DeviceForm;
use heem_protocol::{Envelope, MessageId};

use super::{DeviceCopy, lock};
use crate::storage::waiting_feedback_reports::WaitingFeedbackReport;
use crate::storage::{DeviceStore, now};

/// How long the sender waits after the stored rows could not be read.
const STORE_RETRY_WAIT: Duration = if cfg!(test) {
    Duration::from_millis(50)
} else {
    Duration::from_secs(5)
};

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
    /// The id of the first message that went out for this Send. Only a refusal
    /// of that message answers it.
    sent_as: Option<MessageId>,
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

    /// The message with this id went out for the report.
    fn went_out(&mut self, device_report_key: &str, id: MessageId) {
        for waiter in &mut self.waiters {
            if waiter.device_report_key == device_report_key {
                waiter.sent_as.get_or_insert(id);
            }
        }
    }

    /// Answer the Sends of this report: all of them, or with `re` only the one
    /// that went out as that message.
    fn answer(
        &mut self,
        device_report_key: &str,
        re: Option<MessageId>,
        outcome: &FeedbackOutcome,
    ) {
        while let Some(at) = self.waiters.iter().position(|waiter| {
            waiter.device_report_key == device_report_key && (re.is_none() || waiter.sent_as == re)
        }) {
            let _ = self.waiters.remove(at).answer.send(outcome.clone());
        }
    }
}

fn device_type(form: DeviceForm) -> &'static str {
    match form {
        DeviceForm::Phone => "Phone",
        DeviceForm::Tablet => "Tablet",
        DeviceForm::Desktop => "Desktop",
        DeviceForm::WebApp => "Web app",
        DeviceForm::AdminPanel => "Admin panel",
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
fn message_of(
    report: WaitingFeedbackReport,
    platform: String,
    pictures_base64: Vec<String>,
) -> FileFeedback {
    FileFeedback {
        device_report_key: report.device_report_key,
        kind: report.kind,
        words: report.words,
        app_version: report.app_version,
        platform,
        device_type: device_type(report.device_form).to_owned(),
        app_log_lines: report.app_log_lines,
        pictures_base64,
    }
}

/// Send the stored rows of one session until it ends, or until the person
/// signs out, resets or pairs with another server.
async fn send_rows<F, Fut>(
    store: Arc<DeviceStore>,
    platform: String,
    feedback: Arc<Mutex<Feedback>>,
    session: SessionId,
    reset_generation: u64,
    mut woken: mpsc::UnboundedReceiver<()>,
    send: F,
) where
    F: Fn(FileFeedback, Arc<OnceLock<MessageId>>) -> Fut,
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
            let next = store.waiting_feedback_reports().and_then(|reports| {
                let next = reports
                    .into_iter()
                    .find(|report| running.sent.insert(report.device_report_key.clone()));
                let Some(report) = next else {
                    return Ok(None);
                };
                store
                    .waiting_feedback_report_pictures(&report.device_report_key)
                    .inspect_err(|_| {
                        running.sent.remove(&report.device_report_key);
                    })
                    .map(|pictures| Some(message_of(report, platform.clone(), pictures)))
            });
            // Looked at after the read: rows read after a reset are not this
            // session's to send.
            if store.reset_generation() != reset_generation {
                eprintln!("DIAGNOSE sender {session:?}: other generation at the read");
                return;
            }
            eprintln!(
                "DIAGNOSE sender {session:?}: read {:?}",
                next.as_ref()
                    .map(|next| next.as_ref().map(|message| message.app_log_lines.len()))
            );
            next
        };
        match next {
            Ok(Some(message)) => {
                let key = message.device_report_key.clone();
                // Nothing is sent that is not stored yet: it could still be undone.
                if let Err(error) = store.saved().await {
                    if let Some(running) = &mut lock(&feedback).running
                        && running.session == session
                    {
                        running.sent.remove(&key);
                    }
                    if !wait_to_read_again(&error, &mut woken).await {
                        return;
                    }
                    continue;
                }
                eprintln!("DIAGNOSE sender {session:?}: it is saved");
                let sent_as = Arc::new(OnceLock::new());
                let mut sending = std::pin::pin!(send(message, sent_as.clone()));
                let mut enqueued = false;
                let mut noted = false;
                let sent = poll_fn(|context| {
                    // Only the end of the session or the sign-in matters here:
                    // the rows are read again after this send anyway.
                    while let Poll::Ready(wake) = woken.poll_next_unpin(context) {
                        if wake.is_none() {
                            return Poll::Ready(RowSend::Over);
                        }
                    }
                    // Held over the poll that puts the message in the queue: a
                    // sign-out and a Send take this lock too, so none has
                    // finished before.
                    let mut feedback = lock(&feedback);
                    let running = feedback.running.as_mut().filter(|r| r.session == session);
                    let Some(running) = running else {
                        return Poll::Ready(RowSend::Over);
                    };
                    if store.reset_generation() != reset_generation {
                        return Poll::Ready(RowSend::Over);
                    }
                    if !enqueued {
                        // A Send may have replaced the row since it was read.
                        match store.has_waiting_feedback_report(&key) {
                            Ok(true) => enqueued = true,
                            Ok(false) => return Poll::Ready(RowSend::Next),
                            Err(error) => {
                                running.sent.remove(&key);
                                return Poll::Ready(RowSend::Unread(error));
                            }
                        }
                    }
                    let polled = sending.as_mut().poll(context);
                    // Noted once, under the same lock, so before its answer is
                    // read. A later Send waits for the next message's id.
                    if !noted && let Some(id) = sent_as.get() {
                        feedback.went_out(&key, *id);
                        noted = true;
                    }
                    polled.map(|went| if went { RowSend::Next } else { RowSend::Failed })
                })
                .await;
                eprintln!(
                    "DIAGNOSE sender {session:?}: sent as {:?}, went {}",
                    sent_as.get(),
                    matches!(sent, RowSend::Next)
                );
                match sent {
                    RowSend::Next => {}
                    RowSend::Unread(error) => {
                        if !wait_to_read_again(&error, &mut woken).await {
                            return;
                        }
                    }
                    RowSend::Failed => {
                        lock(&feedback).end(session);
                        return;
                    }
                    RowSend::Over => return,
                }
            }
            Ok(None) => {
                if woken.next().await.is_none() {
                    return;
                }
            }
            Err(error) => {
                if !wait_to_read_again(&error, &mut woken).await {
                    return;
                }
            }
        }
    }
}

/// What came of sending one row.
enum RowSend {
    /// It went out, or it is no longer in the store: on to the next one.
    Next,
    /// The store could not be read.
    Unread(PortError),
    /// The connection did not take it.
    Failed,
    /// The session or the sign-in ended.
    Over,
}

/// The wait after a failed read. The end of the session or the sign-in cuts it
/// short, and then this is false; a new report tries at once.
async fn wait_to_read_again(error: &PortError, woken: &mut mpsc::UnboundedReceiver<()>) -> bool {
    eprintln!("heem: the waiting reports were not read: {error}");
    let waited = select(woken.next(), Delay::new(STORE_RETRY_WAIT)).await;
    !matches!(waited, Either::Left((None, _)))
}

impl DeviceCopy {
    pub(super) async fn file_feedback(&self, file: DeviceFeedbackFile) -> DeviceFeedbackOutcome {
        DeviceFeedbackOutcome {
            outcome: self.keep_and_wait(file).await,
        }
    }

    async fn keep_and_wait(&self, file: DeviceFeedbackFile) -> FeedbackOutcome {
        let deadline = Delay::new(self.save_wait);
        let words = cut_words(&file.words);
        // The server takes no report without words, so one would wait for ever.
        if words.is_empty() {
            return FeedbackOutcome::NotSent;
        }
        let report = WaitingFeedbackReport {
            device_report_key: file.device_report_key,
            kind: file.kind,
            words,
            app_version: APP_VERSION.to_owned(),
            device_form: file.device_form,
            written_at: now(),
            app_log_lines: self.host.recent_log_lines(),
        };
        let replaces = file.replaces_device_report_key.as_deref();
        let (answer, mut answered) = oneshot::channel();
        let wake = {
            // Held over the write, so no answer comes before the page waits.
            let mut feedback = lock(&self.feedback);
            let kept =
                self.store
                    .keep_waiting_feedback_report(&report, &file.pictures_base64, replaces);
            match kept {
                Ok(true) => {}
                Ok(false) => return FeedbackOutcome::NotSent,
                Err(error) => {
                    eprintln!("heem: could not keep the report: {error}");
                    return FeedbackOutcome::NotSent;
                }
            }
            let wake = feedback.running.as_mut().map(|running| {
                // The same report again, such as after a refusal: it goes out
                // again now. Home keeps a key once, however often it comes.
                running.sent.remove(&report.device_report_key);
                running.wake.clone()
            });
            match &wake {
                Some(_) => feedback.waiters.push(Waiter {
                    device_report_key: report.device_report_key,
                    sent_as: None,
                    answer,
                }),
                // No signed-in session: nothing to wait for.
                None => drop(answer),
            }
            wake
        };
        if let Err(error) = self.store.saved().await {
            eprintln!("heem: could not keep the report: {error}");
            answered.close();
            lock(&self.feedback)
                .waiters
                .retain(|waiter| !waiter.answer.is_canceled());
            return FeedbackOutcome::NotSent;
        }
        if let Some(wake) = wake {
            let _ = wake.unbounded_send(());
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

    /// The server's answer to a report the running sender sent. A refused one
    /// stays, marked as sent, so it goes again on the next session only, unless
    /// the person sends it again first.
    pub(super) fn feedback_answered(&self, envelope: &Envelope) {
        eprintln!("DIAGNOSE answer {} {:?}", envelope.kind, envelope.re);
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
        // A refusal may be of an automatic retry from before the person's Send,
        // so one that names no message answers nobody. Filed is true for every
        // Send of the report.
        if refused.is_some() && envelope.re.is_none() {
            return;
        }
        let re = refused.as_ref().and(envelope.re);
        let outcome = match refused {
            Some(reason) => FeedbackOutcome::Refused { reason },
            None => {
                if let Err(error) = self.store.delete_waiting_feedback_report(&key) {
                    eprintln!("heem: could not drop the report: {error}");
                } else if let Some(running) = feedback.running.as_mut() {
                    // A new row under this key is sent again.
                    running.sent.remove(&key);
                }
                FeedbackOutcome::Sent
            }
        };
        // True whatever comes of the row here: home has the report.
        feedback.answer(&key, re, &outcome);
        drop(feedback);
        self.tell_once_saved(&self.sync_state_notice, ());
    }

    /// The server asks what goes with a report a person made by talking to an
    /// assistant on this device. The answer goes back on the same connection.
    pub(super) fn describe_for_report(&self, envelope: &Envelope) {
        let Some(Ok(asked)) = envelope.decode::<DescribeReportDevice>() else {
            return;
        };
        let Some(sender) = lock(&self.session).clone() else {
            return;
        };
        let described = ReportDeviceDescribed {
            description_key: asked.description_key,
            app_version: APP_VERSION.to_owned(),
            platform: self.host.platform(),
            app_log_lines: self.host.recent_log_lines(),
        };
        self.host.start_task(Box::pin(async move {
            if !sender.send_signed_in(&described, |_| {}).await {
                eprintln!("heem: could not add this device's log lines to a report");
            }
        }));
    }

    /// A connection that signed in: its sender starts.
    pub(super) fn start_feedback_sender(&self) {
        let Some(sender) = lock(&self.session).clone() else {
            return;
        };
        self.run_feedback_sender(sender.session(), move |report, sent_as| {
            let sender = sender.clone();
            async move {
                sender
                    .send_signed_in(&report, |id| {
                        let _ = sent_as.set(id);
                    })
                    .await
            }
        });
    }

    fn run_feedback_sender<F, Fut>(&self, session: SessionId, send: F)
    where
        F: Fn(FileFeedback, Arc<OnceLock<MessageId>>) -> Fut + SendOutsideWasm + 'static,
        Fut: Future<Output = bool> + SendOutsideWasm + 'static,
    {
        let (wake, woken) = mpsc::unbounded();
        eprintln!("DIAGNOSE sender {session:?}: starts");
        lock(&self.feedback).running = Some(Running {
            session,
            sent: HashSet::new(),
            wake,
        });
        self.host.start_task(Box::pin(send_rows(
            self.store.clone(),
            self.host.platform(),
            self.feedback.clone(),
            session,
            self.store.reset_generation(),
            woken,
            send,
        )));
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
    use heem_protocol::ids::{Credential, Timestamp};
    use tokio::sync::{Semaphore, mpsc::UnboundedReceiver, mpsc::unbounded_channel};

    use super::*;
    use crate::device_copy::tests::OfflineHost;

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
        let copy = DeviceCopy::new(store.clone(), Arc::new(OfflineHost));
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
        let kept = store.keep_waiting_feedback_report(&report, &[], None);
        assert!(kept.unwrap());
    }

    /// A sender for `session`: the keys it sends, each held until `gate` opens.
    /// Its messages have the ids 1, 2 and so on.
    fn sender(copy: &DeviceCopy, session: u64, gate: Arc<Semaphore>) -> UnboundedReceiver<String> {
        let (sent, received) = unbounded_channel();
        let ids = std::sync::atomic::AtomicU32::new(1);
        copy.run_feedback_sender(SessionId(session), move |report, sent_as| {
            let id = ids.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let sent = sent.clone();
            let gate = gate.clone();
            async move {
                // Both in the first poll, which holds the lock.
                let _ = sent_as.set(MessageId(id));
                let _ = sent.send(report.device_report_key);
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
    async fn a_refusal_keeps_the_row_until_the_next_send_replaces_it() {
        let (copy, store, _dir) = copy_with(&["one"]).await;
        let mut sent = sender(&copy, 1, open_gate());
        assert_eq!(sent.recv().await.as_deref(), Some("one"));
        let (answer, mut answered) = oneshot::channel();
        lock(&copy.feedback).waiters.push(Waiter {
            device_report_key: "one".to_owned(),
            sent_as: Some(MessageId(1)),
            answer,
        });
        let refused = FeedbackRefused {
            device_report_key: "one".to_owned(),
            reason: "no".to_owned(),
        };
        copy.feedback_answered(&Envelope::reply(MessageId(9), MessageId(1), &refused).unwrap());
        assert!(matches!(
            answered.try_recv(),
            Ok(Some(FeedbackOutcome::Refused { .. }))
        ));
        let kept_keys = || -> Vec<String> {
            let reports = store.waiting_feedback_reports().unwrap();
            reports.into_iter().map(|r| r.device_report_key).collect()
        };
        assert_eq!(kept_keys(), ["one"]);
        copy.stop_feedback_sender();

        let again = DeviceFeedbackFile {
            device_report_key: "two".to_owned(),
            kind: FeedbackKind::BugReport,
            words: "It stops often.".to_owned(),
            device_form: DeviceForm::Desktop,
            replaces_device_report_key: Some("one".to_owned()),
            pictures_base64: Vec::new(),
        };
        let run = |sql: &str| store.lock().unwrap().execute_batch(sql).unwrap();
        // The new one cannot be written: the old one stays.
        run(
            "CREATE TEMP TRIGGER no_insert BEFORE INSERT ON main.waiting_feedback_reports \
             BEGIN SELECT RAISE(ABORT, 'no'); END",
        );
        let filed = copy.file_feedback(again.clone()).await;
        assert_eq!(filed.outcome, FeedbackOutcome::NotSent);
        assert_eq!(kept_keys(), ["one"]);
        run("DROP TRIGGER no_insert");
        let filed = copy.file_feedback(again).await;
        assert_eq!(filed.outcome, FeedbackOutcome::Waiting);
        assert_eq!(kept_keys(), ["two"]);
    }

    #[tokio::test]
    async fn a_refusal_of_an_earlier_retry_does_not_answer_a_new_send() {
        let (copy, _store, _dir) = copy_with(&["one"]).await;
        // The first message is still being written when the person sends.
        let gate = Arc::new(Semaphore::new(0));
        let mut sent = sender(&copy, 1, gate.clone());
        assert_eq!(sent.recv().await.as_deref(), Some("one"));
        let page = copy.clone();
        let send = tokio::spawn(async move {
            let again = DeviceFeedbackFile {
                device_report_key: "one".to_owned(),
                kind: FeedbackKind::BugReport,
                words: "It stops.".to_owned(),
                device_form: DeviceForm::Desktop,
                replaces_device_report_key: None,
                pictures_base64: Vec::new(),
            };
            page.file_feedback(again).await.outcome
        });
        // Time for the Send to wake the sender, which polls the write again.
        tokio::time::sleep(Duration::from_millis(200)).await;
        gate.add_permits(10);
        assert_eq!(sent.recv().await.as_deref(), Some("one"));
        for (re, reason) in [(1, "the retry"), (2, "the send")] {
            let refused = FeedbackRefused {
                device_report_key: "one".to_owned(),
                reason: reason.to_owned(),
            };
            let answer = Envelope::reply(MessageId(9), MessageId(re), &refused).unwrap();
            copy.feedback_answered(&answer);
        }
        let reason = "the send".to_owned();
        assert_eq!(send.await.unwrap(), FeedbackOutcome::Refused { reason });
    }

    #[tokio::test]
    async fn a_refusal_without_re_answers_nobody() {
        let (copy, store, _dir) = copy_with(&["one"]).await;
        let mut sent = sender(&copy, 1, open_gate());
        assert_eq!(sent.recv().await.as_deref(), Some("one"));
        let (answer, mut answered) = oneshot::channel();
        lock(&copy.feedback).waiters.push(Waiter {
            device_report_key: "one".to_owned(),
            sent_as: Some(MessageId(1)),
            answer,
        });
        let refused = FeedbackRefused {
            device_report_key: "one".to_owned(),
            reason: "no".to_owned(),
        };
        copy.feedback_answered(&Envelope::new(MessageId(9), &refused).unwrap());
        assert!(matches!(answered.try_recv(), Ok(None)));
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
    async fn a_row_replaced_after_it_was_read_is_not_sent() {
        let (copy, store, _dir) = copy_with(&["one"]).await;
        let (sent, mut received) = unbounded_channel();
        copy.run_feedback_sender(SessionId(1), move |report, _| {
            // Here the row is read, and nothing went to the connection yet.
            if report.device_report_key == "one" {
                let edited = WaitingFeedbackReport {
                    device_report_key: "two".to_owned(),
                    kind: FeedbackKind::BugReport,
                    words: "It stops often.".to_owned(),
                    app_version: "0.0.1".to_owned(),
                    device_form: DeviceForm::Desktop,
                    written_at: Timestamp(2),
                    app_log_lines: Vec::new(),
                };
                let kept = store.keep_waiting_feedback_report(&edited, &[], Some("one"));
                assert!(kept.unwrap());
            }
            let sent = sent.clone();
            async move { sent.send(report.device_report_key).is_ok() }
        });
        assert_eq!(received.recv().await.as_deref(), Some("two"));
        copy.stop_feedback_sender();
        assert_eq!(received.recv().await, None);
    }

    #[tokio::test]
    async fn a_sign_out_gives_up_a_send_that_waits() {
        let (copy, _store, _dir) = copy_with(&["one"]).await;
        // The gate never opens: the send waits for ever.
        let mut sent = sender(&copy, 1, Arc::new(Semaphore::new(0)));
        assert_eq!(sent.recv().await.as_deref(), Some("one"));
        copy.stop_feedback_sender();
        let ended = tokio::time::timeout(Duration::from_secs(5), sent.recv()).await;
        assert_eq!(ended.expect("the sender ended"), None);
    }

    #[tokio::test]
    async fn a_failed_read_is_tried_again_until_the_session_ends() {
        let (copy, store, _dir) = copy_with(&["one"]).await;
        let rename = |from: &str, to: &str| {
            store
                .lock()
                .unwrap()
                .execute_batch(&format!("ALTER TABLE {from} RENAME TO {to}"))
                .unwrap();
        };
        rename("waiting_feedback_reports", "unreadable_reports");
        let mut first = sender(&copy, 1, open_gate());
        tokio::time::sleep(STORE_RETRY_WAIT * 3).await;
        assert!(first.try_recv().is_err());
        copy.feedback_connection_ended(SessionId(1));
        assert_eq!(first.recv().await, None);

        let mut second = sender(&copy, 2, open_gate());
        tokio::time::sleep(STORE_RETRY_WAIT * 3).await;
        rename("unreadable_reports", "waiting_feedback_reports");
        // Nothing wakes the sender: it reads again by itself.
        let sent = tokio::time::timeout(Duration::from_secs(5), second.recv()).await;
        assert_eq!(sent.unwrap().as_deref(), Some("one"));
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
