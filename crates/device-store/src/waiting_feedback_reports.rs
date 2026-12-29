//! The bug reports and suggestions this device has not been told are filed
//! (`waiting_feedback_reports`), each with the log lines of when it was written
//! (`waiting_feedback_report_log_lines`) and the pictures the person added
//! (`waiting_feedback_report_pictures`). They are sent again on each new
//! connection.

use heem_core::ports::PortError;
use heem_protocol::feedback::FeedbackKind;
use heem_protocol::ids::Timestamp;
use heem_protocol::signin::DeviceForm;
use rusqlite::params;

use super::{DeviceStore, port_error};

/// One report that waits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WaitingFeedbackReport {
    /// The key the page gave the report, the same on every resend.
    pub device_report_key: String,
    pub kind: FeedbackKind,
    pub words: String,
    /// The version of the app when the report was written.
    pub app_version: String,
    pub device_form: DeviceForm,
    pub written_at: Timestamp,
    /// The app's log lines of when it was written, the oldest first.
    pub app_log_lines: Vec<String>,
}

fn kind_text(kind: FeedbackKind) -> &'static str {
    match kind {
        FeedbackKind::BugReport => "bug_report",
        FeedbackKind::Suggestion => "suggestion",
    }
}

fn kind_of(text: &str) -> Result<FeedbackKind, PortError> {
    match text {
        "bug_report" => Ok(FeedbackKind::BugReport),
        "suggestion" => Ok(FeedbackKind::Suggestion),
        _ => Err(PortError::other(format!(
            "device store: bad report kind {text:?}"
        ))),
    }
}

fn form_text(form: DeviceForm) -> &'static str {
    match form {
        DeviceForm::Phone => "phone",
        DeviceForm::Tablet => "tablet",
        DeviceForm::Desktop => "desktop",
        DeviceForm::WebApp => "web_app",
        DeviceForm::AdminPanel => "admin_panel",
    }
}

fn form_of(text: &str) -> Result<DeviceForm, PortError> {
    match text {
        "phone" => Ok(DeviceForm::Phone),
        "tablet" => Ok(DeviceForm::Tablet),
        "desktop" => Ok(DeviceForm::Desktop),
        "web_app" => Ok(DeviceForm::WebApp),
        "admin_panel" => Ok(DeviceForm::AdminPanel),
        _ => Err(PortError::other(format!(
            "device store: bad device form {text:?}"
        ))),
    }
}

impl DeviceStore {
    /// Keep a report until home has it, with its lines and pictures. A report that
    /// is already kept stays as it is. The one under the key `replaces` goes in the
    /// same transaction, if it is still there. False without a kept sign-in:
    /// nothing is written then.
    pub fn keep_waiting_feedback_report(
        &self,
        report: &WaitingFeedbackReport,
        pictures_base64: &[String],
        replaces: Option<&str>,
    ) -> Result<bool, PortError> {
        let mut connection = self.lock()?;
        let transaction = connection.transaction().map_err(port_error)?;
        let signed_in: bool = transaction
            .query_row("SELECT EXISTS (SELECT 1 FROM kept_sign_in)", [], |row| {
                row.get(0)
            })
            .map_err(port_error)?;
        if !signed_in {
            return Ok(false);
        }
        if let Some(replaced) = replaces {
            // Its lines go with it.
            transaction
                .execute(
                    "DELETE FROM waiting_feedback_reports WHERE device_report_key = ?1",
                    params![replaced],
                )
                .map_err(port_error)?;
        }
        // Only a key that is there already is passed over. `OR IGNORE` would do so
        // with every value that the table refuses, and the report would be lost.
        let added = transaction
            .execute(
                "INSERT INTO waiting_feedback_reports \
                 (device_report_key, report_kind, words, app_version, device_form, written_at_ms) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6) \
                 ON CONFLICT (device_report_key) DO NOTHING",
                params![
                    report.device_report_key,
                    kind_text(report.kind),
                    report.words,
                    report.app_version,
                    form_text(report.device_form),
                    report.written_at.0
                ],
            )
            .map_err(port_error)?;
        if added > 0 {
            for (position, line) in (0_i64..).zip(&report.app_log_lines) {
                transaction
                    .execute(
                        "INSERT INTO waiting_feedback_report_log_lines \
                         (device_report_key, line_position, log_line) VALUES (?1, ?2, ?3)",
                        params![report.device_report_key, position, line],
                    )
                    .map_err(port_error)?;
            }
            for (position, picture) in (0_i64..).zip(pictures_base64) {
                transaction
                    .execute(
                        "INSERT INTO waiting_feedback_report_pictures \
                         (device_report_key, picture_position, picture_base64) VALUES (?1, ?2, ?3)",
                        params![report.device_report_key, position, picture],
                    )
                    .map_err(port_error)?;
            }
        }
        transaction.commit().map_err(port_error)?;
        Ok(true)
    }

    /// The pictures of a report that waits, as base64. They are large, so they
    /// are read only to send them.
    pub fn waiting_feedback_report_pictures(
        &self,
        device_report_key: &str,
    ) -> Result<Vec<String>, PortError> {
        let connection = self.lock()?;
        let mut statement = connection
            .prepare(
                "SELECT picture_base64 FROM waiting_feedback_report_pictures \
                 WHERE device_report_key = ?1 ORDER BY picture_position",
            )
            .map_err(port_error)?;
        statement
            .query_map(params![device_report_key], |row| row.get(0))
            .map_err(port_error)?
            .collect::<Result<_, _>>()
            .map_err(port_error)
    }

    /// Drop a report, its lines and its pictures. True when it was kept.
    pub fn delete_waiting_feedback_report(
        &self,
        device_report_key: &str,
    ) -> Result<bool, PortError> {
        let deleted = self
            .lock()?
            .execute(
                "DELETE FROM waiting_feedback_reports WHERE device_report_key = ?1",
                params![device_report_key],
            )
            .map_err(port_error)?;
        Ok(deleted > 0)
    }

    /// Whether the report under this key still waits.
    pub fn has_waiting_feedback_report(&self, device_report_key: &str) -> Result<bool, PortError> {
        self.lock()?
            .query_row(
                "SELECT EXISTS (SELECT 1 FROM waiting_feedback_reports \
                 WHERE device_report_key = ?1)",
                params![device_report_key],
                |row| row.get(0),
            )
            .map_err(port_error)
    }

    /// Every report that waits, the oldest first.
    pub fn waiting_feedback_reports(&self) -> Result<Vec<WaitingFeedbackReport>, PortError> {
        let connection = self.lock()?;
        let mut statement = connection
            .prepare(
                "SELECT device_report_key, report_kind, words, app_version, device_form, \
                 written_at_ms FROM waiting_feedback_reports ORDER BY written_at_ms, rowid",
            )
            .map_err(port_error)?;
        let rows = statement
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, i64>(5)?,
                ))
            })
            .map_err(port_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(port_error)?;
        let mut lines = connection
            .prepare(
                "SELECT log_line FROM waiting_feedback_report_log_lines \
                 WHERE device_report_key = ?1 ORDER BY line_position",
            )
            .map_err(port_error)?;
        rows.into_iter()
            .map(|(key, kind, words, app_version, form, written_at)| {
                let app_log_lines = lines
                    .query_map(params![key], |row| row.get(0))
                    .map_err(port_error)?
                    .collect::<Result<Vec<String>, _>>()
                    .map_err(port_error)?;
                Ok(WaitingFeedbackReport {
                    device_report_key: key,
                    kind: kind_of(&kind)?,
                    words,
                    app_version,
                    device_form: form_of(&form)?,
                    written_at: Timestamp(written_at),
                    app_log_lines,
                })
            })
            .collect()
    }
}
