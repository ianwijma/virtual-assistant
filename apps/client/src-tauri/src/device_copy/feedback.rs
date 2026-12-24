//! Filing a bug report or a suggestion from the settings
//! (`device_copy.feedback_file`). The core adds the app's version, the platform
//! and its last log lines, sends `feedback.file` and hands the page the
//! server's answer. Nothing is kept: with no answer the report is `NotSent`.

use futures::channel::oneshot;
use futures::future::{Either, select};
use futures_timer::Delay;
use heem_bridge::APP_VERSION;
use heem_bridge::relay::SessionId;
use heem_protocol::feedback::{
    DeviceFeedbackFile, DeviceFeedbackOutcome, FeedbackFiled, FeedbackOutcome, FeedbackRefused,
    FileFeedback,
};
use heem_protocol::signin::DeviceForm;
use heem_protocol::{Envelope, MessageId};

use super::{DeviceCopy, lock};
use crate::app_log_lines;

/// One attempt of the page that waits for the server's answer. A second Send of
/// one report waits beside the first.
pub(super) struct Attempt {
    device_report_key: String,
    /// The connection it went out on: its end ends the wait.
    session: SessionId,
    /// The wire id it went out with: a refusal answers it in `re`.
    message_id: MessageId,
    answer: oneshot::Sender<FeedbackOutcome>,
}

pub(super) type FeedbackWaiting = Vec<Attempt>;

fn device_type(form: DeviceForm) -> &'static str {
    match form {
        DeviceForm::Phone => "Phone",
        DeviceForm::Tablet => "Tablet",
        DeviceForm::Desktop => "Desktop",
    }
}

impl DeviceCopy {
    pub(super) async fn file_feedback(&self, file: DeviceFeedbackFile) -> DeviceFeedbackOutcome {
        DeviceFeedbackOutcome {
            outcome: self.send_feedback(file).await,
        }
    }

    async fn send_feedback(&self, file: DeviceFeedbackFile) -> FeedbackOutcome {
        let Some(sender) = lock(&self.session).clone() else {
            return FeedbackOutcome::NotSent;
        };
        let report = FileFeedback {
            device_report_key: file.device_report_key,
            kind: file.kind,
            words: file.words,
            app_version: APP_VERSION.to_owned(),
            platform: std::env::consts::OS.to_owned(),
            device_type: device_type(file.device_form).to_owned(),
            app_log_lines: app_log_lines::recent(),
        };
        let (answer, answered) = oneshot::channel();
        // Noted before the send, so no answer is missed. Home gets the words
        // and the log lines only over a connection that is signed in.
        let session = sender.session();
        let device_report_key = report.device_report_key.clone();
        let note = |message_id| {
            lock(&self.feedback_waiting).push(Attempt {
                device_report_key,
                session,
                message_id,
                answer,
            });
        };
        let outcome = if sender.send_signed_in(&report, note).await {
            match select(answered, Delay::new(self.save_wait)).await {
                Either::Left((Ok(outcome), _)) => outcome,
                _ => FeedbackOutcome::NotSent,
            }
        } else {
            FeedbackOutcome::NotSent
        };
        // Those no longer waited for.
        lock(&self.feedback_waiting).retain(|attempt| !attempt.answer.is_canceled());
        outcome
    }

    /// A connection ended: whoever waits for an answer on it gets none.
    pub(super) fn feedback_connection_ended(&self, session: SessionId) {
        lock(&self.feedback_waiting).retain(|attempt| attempt.session != session);
    }

    /// The server's answer to a filed report: tell whoever waits for it. A
    /// filed one settles every attempt with its key, a refusal only the attempt
    /// it answers.
    pub(super) fn feedback_answered(&self, envelope: &Envelope) {
        let (key, outcome, refused_message) =
            if let Some(Ok(filed)) = envelope.decode::<FeedbackFiled>() {
                (filed.device_report_key, FeedbackOutcome::Sent, None)
            } else if let Some(Ok(refused)) = envelope.decode::<FeedbackRefused>() {
                let reason = refused.reason;
                (
                    refused.device_report_key,
                    FeedbackOutcome::Refused { reason },
                    Some(envelope.re),
                )
            } else {
                return;
            };
        let mut waiting = lock(&self.feedback_waiting);
        while let Some(at) = waiting.iter().position(|attempt| {
            attempt.device_report_key == key
                && refused_message.is_none_or(|re| re == Some(attempt.message_id))
        }) {
            let _ = waiting.remove(at).answer.send(outcome.clone());
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use heem_protocol::feedback::{FeedbackFiled, FeedbackRefused};

    use super::*;
    use crate::storage::DeviceStore;

    #[test]
    fn a_late_refusal_does_not_settle_the_next_attempt() {
        let dir = tempfile::tempdir().unwrap();
        let store = Arc::new(DeviceStore::open(dir.path().join("device.sqlite")).unwrap());
        let copy = DeviceCopy::new(store, Arc::new(|| None));
        // The first attempt timed out and is gone; the second one waits.
        let (answer, mut answered) = oneshot::channel();
        lock(&copy.feedback_waiting).push(Attempt {
            device_report_key: "report-1".to_owned(),
            session: SessionId(1),
            message_id: MessageId(2),
            answer,
        });
        let refused = FeedbackRefused {
            device_report_key: "report-1".to_owned(),
            reason: "no".to_owned(),
        };
        copy.feedback_answered(&Envelope::reply(MessageId(9), MessageId(1), &refused).unwrap());
        assert_eq!(answered.try_recv(), Ok(None));
        let filed = FeedbackFiled {
            report_key: "kept".to_owned(),
            device_report_key: "report-1".to_owned(),
        };
        copy.feedback_answered(&Envelope::reply(MessageId(10), MessageId(2), &filed).unwrap());
        assert_eq!(answered.try_recv(), Ok(Some(FeedbackOutcome::Sent)));
    }
}
