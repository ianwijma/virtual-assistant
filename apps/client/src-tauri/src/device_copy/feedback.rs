//! Filing a bug report or a suggestion from the settings
//! (`device_copy.feedback_file`). The core adds the app's version, the platform
//! and its last log lines, keeps the report in the device store, sends
//! `feedback.file` and hands the page the server's answer. With no answer the
//! report is `Waiting`: it goes again on every connection that signs in, until
//! home says it has it.

use futures::channel::oneshot;
use futures::future::{Either, select};
use futures_timer::Delay;
use heem_bridge::APP_VERSION;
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
use crate::storage::waiting_feedback_reports::WaitingFeedbackReport;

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

impl DeviceCopy {
    pub(super) async fn file_feedback(&self, file: DeviceFeedbackFile) -> DeviceFeedbackOutcome {
        DeviceFeedbackOutcome {
            outcome: self.send_feedback(file).await,
        }
    }

    async fn send_feedback(&self, file: DeviceFeedbackFile) -> FeedbackOutcome {
        let report = WaitingFeedbackReport {
            device_report_key: file.device_report_key,
            kind: file.kind,
            words: file.words,
            app_version: APP_VERSION.to_owned(),
            device_form: file.device_form,
            written_at: crate::timers::now(),
            app_log_lines: app_log_lines::recent(),
        };
        // Written first, so the report outlives the app.
        match self.store.keep_waiting_feedback_report(&report) {
            Ok(true) => self.sync_state_notice.fire(()),
            Ok(false) => return FeedbackOutcome::NotSent,
            Err(error) => {
                eprintln!("heem: could not keep the report: {error}");
                return FeedbackOutcome::NotSent;
            }
        }
        let Some(sender) = lock(&self.session).clone() else {
            return FeedbackOutcome::Waiting;
        };
        let report = message_of(report);
        // Noted before the send, so no answer is missed.
        let (answer, mut answered) = oneshot::channel();
        lock(&self.feedback_waiting).push((report.device_report_key.clone(), answer));
        let outcome = if sender.send_message(&report).await {
            match select(&mut answered, Delay::new(self.save_wait)).await {
                Either::Left((Ok(outcome), _)) => outcome,
                _ => {
                    // Closed under the lock: an answer either came already, or
                    // finds that the page no longer waits.
                    let _waiting = lock(&self.feedback_waiting);
                    answered.close();
                    let late = answered.try_recv().ok().flatten();
                    late.unwrap_or(FeedbackOutcome::Waiting)
                }
            }
        } else {
            FeedbackOutcome::Waiting
        };
        drop(answered);
        // Those no longer waited for.
        lock(&self.feedback_waiting).retain(|(_, answer)| !answer.is_canceled());
        outcome
    }

    /// The server's answer to a filed report. A filed one is dropped from the
    /// store, whoever waits for it. A refused one is dropped only while the
    /// page waits, which still has the words; else it is tried again later.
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
        let page_waits = waiting
            .iter()
            .any(|(waited, answer)| *waited == key && !answer.is_canceled());
        if outcome == FeedbackOutcome::Sent || page_waits {
            // Before the page is answered.
            match self.store.delete_waiting_feedback_report(&key) {
                Ok(true) => self.sync_state_notice.fire(()),
                Ok(false) => {}
                Err(error) => eprintln!("heem: could not drop the report: {error}"),
            }
        }
        while let Some(at) = waiting.iter().position(|(waited, _)| *waited == key) {
            let (_, answer) = waiting.remove(at);
            let _ = answer.send(outcome.clone());
        }
    }

    /// A connection that signed in: every report that waits goes, oldest first.
    pub(super) fn send_waiting_feedback(&self) {
        let reports = match self.store.waiting_feedback_reports() {
            Ok(reports) if !reports.is_empty() => reports,
            Ok(_) => return,
            Err(error) => {
                eprintln!("heem: the waiting reports were not read: {error}");
                return;
            }
        };
        let Some(sender) = lock(&self.session).clone() else {
            return;
        };
        tauri::async_runtime::spawn(async move {
            for report in reports {
                sender.send_message(&message_of(report)).await;
            }
        });
    }

    /// The waiting reports, as the sync state counts them.
    pub(super) fn waiting_feedback_changes(&self) -> Result<Vec<DeviceWaitingChange>, PortError> {
        Ok(self
            .store
            .waiting_feedback_reports()?
            .into_iter()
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
