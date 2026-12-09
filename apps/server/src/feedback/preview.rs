//! The GitHub issue a report becomes, built from what an admin has not removed.

use heem_modules::feedback::ReportKind;

use super::store::{AttachmentContent, StoredReport};

/// The issue exactly as it will be created.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IssuePreview {
    /// The repository, as `owner/name`.
    pub repository: String,
    /// The issue title.
    pub title: String,
    /// The issue text, in Markdown.
    pub body: String,
}

/// The preview of a report. A section with nothing left in it is left out.
pub fn build_preview(report: &StoredReport, repository: &str) -> IssuePreview {
    let kind = match report.kind {
        ReportKind::BugReport => "Bug report",
        ReportKind::Suggestion => "Suggestion",
    };
    let mut body = format!(
        "{kind} | {} | {}\n\n{}\n",
        report.filed_from_device_key, report.filed_by_name, report.words
    );

    let facts: Vec<String> = report
        .attachments
        .iter()
        .filter(|attachment| !attachment.removed)
        .filter_map(|attachment| match &attachment.content {
            AttachmentContent::Fact { label, value } => Some(format!("- {label}: {value}")),
            AttachmentContent::LogLine(_) => None,
        })
        .collect();
    if !facts.is_empty() {
        body.push_str("\n## Attached automatically\n\n");
        body.push_str(&facts.join("\n"));
        body.push('\n');
    }

    let logs: Vec<&str> = report
        .attachments
        .iter()
        .filter(|attachment| !attachment.removed)
        .filter_map(|attachment| match &attachment.content {
            AttachmentContent::LogLine(line) => Some(line.as_str()),
            AttachmentContent::Fact { .. } => None,
        })
        .collect();
    if !logs.is_empty() {
        body.push_str(&format!("\n## Recent logs ({} lines)\n\n", logs.len()));
        body.push_str("```\n");
        body.push_str(&logs.join("\n"));
        body.push_str("\n```\n");
    }

    IssuePreview {
        repository: repository.to_string(),
        title: report.title.clone(),
        body,
    }
}

#[cfg(test)]
mod tests {
    use super::super::store::{ReportStatus, StoredAttachment};
    use super::*;

    #[test]
    fn preview_leaves_out_what_was_removed() {
        let fact = |position, label: &str, value: &str, removed| StoredAttachment {
            position,
            content: AttachmentContent::Fact {
                label: label.to_string(),
                value: value.to_string(),
            },
            removed,
        };
        let log = |position, line: &str, removed| StoredAttachment {
            position,
            content: AttachmentContent::LogLine(line.to_string()),
            removed,
        };
        let mut report = StoredReport {
            report_key: "r".to_string(),
            kind: ReportKind::BugReport,
            title: "Lights stay on".to_string(),
            words: "The lights do not turn off.".to_string(),
            filed_by_person_key: Some("sam".to_string()),
            filed_by_name: "Sam".to_string(),
            filed_from_device_key: "kitchen-tablet".to_string(),
            filed_at: 0,
            status: ReportStatus::WaitingForReview,
            attachments: vec![
                fact(0, "App version", "1.2.3", false),
                fact(1, "Platform", "linux", true),
                log(2, "first", false),
                log(3, "second", true),
            ],
        };
        let preview = build_preview(&report, "owner/repo");
        assert_eq!(preview.repository, "owner/repo");
        assert_eq!(preview.title, "Lights stay on");
        assert_eq!(
            preview.body,
            "Bug report | kitchen-tablet | Sam\n\nThe lights do not turn off.\n\n\
             ## Attached automatically\n\n- App version: 1.2.3\n\n\
             ## Recent logs (1 lines)\n\n```\nfirst\n```\n"
        );

        for attachment in &mut report.attachments {
            attachment.removed = true;
        }
        let bare = build_preview(&report, "owner/repo");
        assert_eq!(
            bare.body,
            "Bug report | kitchen-tablet | Sam\n\nThe lights do not turn off.\n"
        );
    }
}
