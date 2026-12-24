//! Filing a bug report or a suggestion from the settings
//! (`device_copy.feedback_file`). The core adds the app's version, the platform
//! and its last log lines, sends `feedback.file` and hands the page the
//! server's answer. Nothing is kept: with no answer the report is `NotSent`.

use futures::channel::oneshot;
use futures::future::{Either, select};
use futures_timer::Delay;
use heem_bridge::APP_VERSION;
use heem_protocol::Envelope;
use heem_protocol::feedback::{
    DeviceFeedbackFile, DeviceFeedbackOutcome, FeedbackFiled, FeedbackOutcome, FeedbackRefused,
    FileFeedback,
};
use heem_protocol::signin::DeviceForm;

use super::{DeviceCopy, lock};
use crate::app_log_lines;

/// The reports that wait for the server's answer, by the key the page gave
/// each. A second Send of one report waits beside the first.
pub(super) type FeedbackWaiting = Vec<(String, oneshot::Sender<FeedbackOutcome>)>;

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
        // Noted before the send, so no answer is missed.
        let (answer, answered) = oneshot::channel();
        lock(&self.feedback_waiting).push((report.device_report_key.clone(), answer));
        let outcome = if sender.send_message(&report).await {
            match select(answered, Delay::new(self.save_wait)).await {
                Either::Left((Ok(outcome), _)) => outcome,
                _ => FeedbackOutcome::NotSent,
            }
        } else {
            FeedbackOutcome::NotSent
        };
        // Those no longer waited for.
        lock(&self.feedback_waiting).retain(|(_, answer)| !answer.is_canceled());
        outcome
    }

    /// The server's answer to a filed report: tell whoever waits for it.
    pub(super) fn feedback_answered(&self, envelope: &Envelope) {
        let (key, outcome) = if let Some(Ok(filed)) = envelope.decode::<FeedbackFiled>() {
            (filed.device_report_key, FeedbackOutcome::Sent)
        } else if let Some(Ok(refused)) = envelope.decode::<FeedbackRefused>() {
            let reason = refused.reason;
            (
                refused.device_report_key,
                FeedbackOutcome::Refused { reason },
            )
        } else {
            return;
        };
        let mut waiting = lock(&self.feedback_waiting);
        while let Some(at) = waiting.iter().position(|(waited, _)| *waited == key) {
            let (_, answer) = waiting.remove(at);
            let _ = answer.send(outcome.clone());
        }
    }
}
