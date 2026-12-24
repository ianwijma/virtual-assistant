//! The feedback messages of the admin panel. Admins only; the rules live in
//! the feedback service.

use heem_core::ports::PortError;
use heem_core::ports::permission::Actor;
use heem_modules::feedback::ReportKind;
use heem_protocol::admin::{
    AdminRefusedReason, FeedbackStatus, GithubTokenSaved, ListReports, ListedReport, PreviewReport,
    RemoveReportAttachment, RemoveReportLogs, ReportAttachment, ReportAttachmentKind, ReportEdited,
    ReportLogUndo, ReportPreviewed, ReportSent, ReportsListed, RestoreReportAttachment,
    RestoreReportLogs, SendReport, SetGithubToken,
};
use heem_protocol::feedback::FeedbackKind;
use heem_protocol::ids::Timestamp;
use heem_protocol::{Envelope, MessageId};

use super::Admin;
use super::permit::admin_only;
use crate::feedback::{
    AttachmentContent, DEVICE_TYPE_FACT_LABEL, FeedbackError, LogRemoval, ReportReview,
    ReportStatus, StoredAttachment,
};

fn kind_of(kind: ReportKind) -> FeedbackKind {
    match kind {
        ReportKind::BugReport => FeedbackKind::BugReport,
        ReportKind::Suggestion => FeedbackKind::Suggestion,
    }
}

fn status_of(status: ReportStatus) -> FeedbackStatus {
    match status {
        ReportStatus::WaitingForReview => FeedbackStatus::WaitingForReview,
        ReportStatus::Sending => FeedbackStatus::Sending,
        ReportStatus::Sent => FeedbackStatus::Sent,
    }
}

fn attachment_of(stored: StoredAttachment) -> ReportAttachment {
    let (attachment_kind, label, attachment_text) = match stored.content {
        AttachmentContent::Fact { label, value } => {
            (ReportAttachmentKind::Fact, Some(label), value)
        }
        AttachmentContent::LogLine(line) => (ReportAttachmentKind::LogLine, None, line),
    };
    ReportAttachment {
        position: stored.position,
        attachment_kind,
        label,
        attachment_text,
        is_removed: stored.removed,
    }
}

fn previewed(review: ReportReview) -> ReportPreviewed {
    let ReportReview {
        preview,
        report,
        issue_url,
        has_github_token,
        is_send_uncertain,
        log_undo,
    } = review;
    let report_attachments: Vec<_> = report.attachments.into_iter().map(attachment_of).collect();
    let device_type = report_attachments
        .iter()
        .find(|attachment| {
            !attachment.is_removed && attachment.label.as_deref() == Some(DEVICE_TYPE_FACT_LABEL)
        })
        .map(|attachment| attachment.attachment_text.clone());
    ReportPreviewed {
        repository: preview.repository,
        title: preview.title,
        body: preview.body,
        review_revision: preview.review_revision,
        report_kind: kind_of(report.kind),
        filed_by_name: report.filed_by_name,
        filed_at: Timestamp(report.filed_at),
        device_type,
        words: report.words,
        report_attachments,
        report_status: status_of(report.status),
        issue_url,
        has_github_token,
        is_send_uncertain,
        log_undo: log_undo.map(|step| match step {
            LogRemoval::AllLogs => ReportLogUndo::AllLogs,
            LogRemoval::OneLine(position) => ReportLogUndo::OneLine { position },
        }),
    }
}

impl Admin {
    pub(super) async fn handle_feedback(
        &self,
        actor: &Actor,
        envelope: &Envelope,
    ) -> Result<bool, PortError> {
        if !admin_only(actor) {
            self.deny(actor, envelope.id, "only an admin may use feedback");
            return Ok(true);
        }
        let re = envelope.id;
        let service = &self.feedback;
        match envelope.kind.as_str() {
            "feedback.list" => {
                if self.decode::<ListReports>(envelope).is_some() {
                    match service.reports(actor) {
                        Ok(reports) => {
                            let reports = reports
                                .into_iter()
                                .map(|report| ListedReport {
                                    report_key: report.report_key,
                                    kind: kind_of(report.kind),
                                    title: report.title,
                                    filed_by_name: report.filed_by_name,
                                    filed_at: Timestamp(report.filed_at),
                                    status: status_of(report.status),
                                })
                                .collect();
                            self.reply(actor, re, &ReportsListed { reports });
                        }
                        Err(error) => self.feedback_failed(actor, re, error),
                    }
                }
            }
            "feedback.preview" => {
                if let Some(message) = self.decode::<PreviewReport>(envelope) {
                    match service.review(&message.report_key, actor) {
                        Ok(review) => self.reply(actor, re, &previewed(review)),
                        Err(error) => self.feedback_failed(actor, re, error),
                    }
                }
            }
            "feedback.send" => {
                if let Some(message) = self.decode::<SendReport>(envelope) {
                    let sent = service
                        .send(
                            &message.report_key,
                            message.review_revision,
                            &message.previewed_repository,
                            actor,
                        )
                        .await;
                    match sent {
                        Ok(issue) => self.reply(
                            actor,
                            re,
                            &ReportSent {
                                issue_url: issue.url,
                            },
                        ),
                        Err(error) => self.feedback_failed(actor, re, error),
                    }
                }
            }
            "feedback.set_token" => {
                if let Some(message) = self.decode::<SetGithubToken>(envelope) {
                    match service.set_github_token(actor, &message.github_token) {
                        Ok(()) => self.reply(actor, re, &GithubTokenSaved {}),
                        Err(error) => self.feedback_failed(actor, re, error),
                    }
                }
            }
            "feedback.remove_attachment" => {
                if let Some(message) = self.decode::<RemoveReportAttachment>(envelope) {
                    let done = service.remove_attachment(
                        &message.report_key,
                        message.review_revision,
                        message.position,
                        actor,
                    );
                    self.edited(actor, re, done);
                }
            }
            "feedback.restore_attachment" => {
                if let Some(message) = self.decode::<RestoreReportAttachment>(envelope) {
                    let done = service.undo_removal(
                        &message.report_key,
                        message.review_revision,
                        message.position,
                        actor,
                    );
                    self.edited(actor, re, done);
                }
            }
            "feedback.remove_logs" => {
                if let Some(message) = self.decode::<RemoveReportLogs>(envelope) {
                    self.edited(
                        actor,
                        re,
                        service.remove_all_logs(
                            &message.report_key,
                            message.review_revision,
                            actor,
                        ),
                    );
                }
            }
            "feedback.restore_logs" => {
                if let Some(message) = self.decode::<RestoreReportLogs>(envelope) {
                    self.edited(
                        actor,
                        re,
                        service.undo_remove_all_logs(
                            &message.report_key,
                            message.review_revision,
                            actor,
                        ),
                    );
                }
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    fn edited(&self, actor: &Actor, re: MessageId, done: Result<(), FeedbackError>) {
        match done {
            Ok(()) => self.reply(actor, re, &ReportEdited {}),
            Err(error) => self.feedback_failed(actor, re, error),
        }
    }

    fn feedback_failed(&self, actor: &Actor, re: MessageId, error: FeedbackError) {
        let (reason, detail) = match &error {
            FeedbackError::NotAnAdmin => {
                return self.deny(actor, re, "only an admin may use feedback");
            }
            FeedbackError::NotFound => (AdminRefusedReason::NotFound, None),
            FeedbackError::AlreadySent => (AdminRefusedReason::AlreadySent, None),
            FeedbackError::ReportChanged => (AdminRefusedReason::ReportChanged, None),
            FeedbackError::NoGitHubToken => (AdminRefusedReason::NoGitHubToken, None),
            FeedbackError::NoWords
            | FeedbackError::BadDeviceReportKey
            | FeedbackError::Tracker(_)
            | FeedbackError::SendUncertain(_)
            | FeedbackError::Store(_) => {
                (AdminRefusedReason::ServiceFailed, Some(error.to_string()))
            }
        };
        self.refuse(actor, re, reason, detail);
    }
}

#[cfg(test)]
mod tests {
    use heem_modules::feedback::ReportKind;
    use heem_protocol::admin::{
        ListReports, PreviewReport, RemoveReportAttachment, ReportPreviewed,
    };

    use super::super::testing::Harness;
    use crate::feedback::AppReport;

    #[tokio::test]
    async fn a_preview_lists_every_attachment_and_marks_the_removed_ones() {
        let harness = Harness::new();
        let report_key = harness
            .admin
            .feedback
            .file_from_app(
                &harness.as_member,
                AppReport {
                    device_report_key: "timer-report".to_string(),
                    kind: ReportKind::BugReport,
                    words: "The timer is silent.".to_string(),
                    app_version: "1.0".to_string(),
                    platform: "linux".to_string(),
                    device_type: "Desktop".to_string(),
                    app_log_lines: vec!["timer 1 ringing".to_string()],
                },
            )
            .unwrap()
            .0;
        let ask = || PreviewReport {
            report_key: report_key.clone(),
        };

        harness.send(&harness.as_member, ask()).await;
        assert_eq!(harness.next().kind, "permission.denied");

        let remove = RemoveReportAttachment {
            report_key: report_key.clone(),
            review_revision: 0,
            position: 2,
        };
        harness.send(&harness.as_admin, remove).await;
        assert_eq!(harness.next().kind, "feedback.edited");
        harness.send(&harness.as_admin, ask()).await;
        let preview: ReportPreviewed = harness.next().decode().unwrap().unwrap();
        assert_eq!(preview.words, "The timer is silent.");
        assert_eq!(preview.device_type, None);
        assert!(!preview.has_github_token);
        let removed: Vec<_> = preview
            .report_attachments
            .iter()
            .filter(|attachment| attachment.is_removed)
            .map(|attachment| attachment.attachment_text.as_str())
            .collect();
        assert_eq!(removed, ["Desktop"]);
        assert!(!preview.body.contains("Desktop"));
        assert_eq!(preview.report_attachments.len(), 4);
    }

    #[tokio::test]
    async fn only_an_admin_lists_reports() {
        let harness = Harness::new();
        harness.send(&harness.as_member, ListReports {}).await;
        assert_eq!(harness.next().kind, "permission.denied");
        harness.send(&harness.as_admin, ListReports {}).await;
        assert_eq!(harness.next().kind, "feedback.reports");
    }
}
