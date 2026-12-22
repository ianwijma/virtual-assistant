//! The feedback messages of the admin panel. Admins only; the rules live in
//! the feedback service.

use heem_core::ports::PortError;
use heem_core::ports::permission::Actor;
use heem_modules::feedback::ReportKind;
use heem_protocol::admin::{
    AdminRefusedReason, FeedbackStatus, GithubTokenSaved, ListReports, ListedReport, PreviewReport,
    RemoveReportAttachment, RemoveReportLogs, ReportEdited, ReportPreviewed, ReportSent,
    ReportsListed, RestoreReportAttachment, RestoreReportLogs, SendReport, SetGithubToken,
};
use heem_protocol::feedback::FeedbackKind;
use heem_protocol::ids::Timestamp;
use heem_protocol::{Envelope, MessageId};

use super::Admin;
use super::permit::admin_only;
use crate::feedback::{FeedbackError, ReportStatus};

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
                                    kind: match report.kind {
                                        ReportKind::BugReport => FeedbackKind::BugReport,
                                        ReportKind::Suggestion => FeedbackKind::Suggestion,
                                    },
                                    title: report.title,
                                    filed_by_name: report.filed_by_name,
                                    filed_at: Timestamp(report.filed_at),
                                    status: match report.status {
                                        ReportStatus::WaitingForReview => {
                                            FeedbackStatus::WaitingForReview
                                        }
                                        ReportStatus::Sending => FeedbackStatus::Sending,
                                        ReportStatus::Sent => FeedbackStatus::Sent,
                                    },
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
                    match service.preview(&message.report_key, actor) {
                        Ok(preview) => self.reply(
                            actor,
                            re,
                            &ReportPreviewed {
                                repository: preview.repository,
                                title: preview.title,
                                body: preview.body,
                                review_revision: preview.review_revision,
                            },
                        ),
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
                    let done =
                        service.remove_attachment(&message.report_key, message.position, actor);
                    self.edited(actor, re, done);
                }
            }
            "feedback.restore_attachment" => {
                if let Some(message) = self.decode::<RestoreReportAttachment>(envelope) {
                    let done = service.undo_removal(&message.report_key, message.position, actor);
                    self.edited(actor, re, done);
                }
            }
            "feedback.remove_logs" => {
                if let Some(message) = self.decode::<RemoveReportLogs>(envelope) {
                    self.edited(
                        actor,
                        re,
                        service.remove_all_logs(&message.report_key, actor),
                    );
                }
            }
            "feedback.restore_logs" => {
                if let Some(message) = self.decode::<RestoreReportLogs>(envelope) {
                    self.edited(
                        actor,
                        re,
                        service.undo_remove_all_logs(&message.report_key, actor),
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
            FeedbackError::NoWords | FeedbackError::Tracker(_) | FeedbackError::Store(_) => {
                (AdminRefusedReason::ServiceFailed, Some(error.to_string()))
            }
        };
        self.refuse(actor, re, reason, detail);
    }
}

#[cfg(test)]
mod tests {
    use heem_protocol::admin::ListReports;

    use super::super::testing::Harness;

    #[tokio::test]
    async fn only_an_admin_lists_reports() {
        let harness = Harness::new();
        harness.send(&harness.as_member, ListReports {}).await;
        assert_eq!(harness.next().kind, "permission.denied");
        harness.send(&harness.as_admin, ListReports {}).await;
        assert_eq!(harness.next().kind, "feedback.reports");
    }
}
