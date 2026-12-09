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
    /// The review revision the preview was built from. Sending needs the same one.
    pub review_revision: i64,
}

/// The label of the attached fact that holds the device type, for example `Tablet`.
pub const DEVICE_TYPE_FACT_LABEL: &str = "Device";

/// The preview of a report. A section with nothing left in it is left out.
pub fn build_preview(report: &StoredReport, repository: &str) -> IssuePreview {
    let kind = match report.kind {
        ReportKind::BugReport => "Bug",
        ReportKind::Suggestion => "Suggestion",
    };
    // The device chip is the device type fact, and is dropped when that fact is removed.
    // The device key is never shown.
    let device_chip = report
        .attachments
        .iter()
        .filter(|attachment| !attachment.removed)
        .find_map(|attachment| match &attachment.content {
            AttachmentContent::Fact { label, value } if label == DEVICE_TYPE_FACT_LABEL => {
                Some(value.as_str())
            }
            _ => None,
        });
    let mut chips = vec![kind.to_string()];
    chips.extend(device_chip.map(str::to_string));
    chips.push(format!("From {}", report.filed_by_name));
    let mut body = format!("{}\n\n{}\n", chips.join(" | "), report.words);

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
        review_revision: report.review_revision,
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
            review_revision: 0,
            attachments: vec![
                fact(0, "App version", "1.2.3", false),
                fact(1, "Platform", "linux", true),
                fact(2, DEVICE_TYPE_FACT_LABEL, "Tablet", false),
                log(3, "first", false),
                log(4, "second", true),
            ],
        };
        let preview = build_preview(&report, "owner/repo");
        assert_eq!(preview.repository, "owner/repo");
        assert_eq!(preview.title, "Lights stay on");
        assert_eq!(
            preview.body,
            "Bug | Tablet | From Sam\n\nThe lights do not turn off.\n\n\
             ## Attached automatically\n\n- App version: 1.2.3\n- Device: Tablet\n\n\
             ## Recent logs (1 lines)\n\n```\nfirst\n```\n"
        );
        assert!(!preview.body.contains("kitchen-tablet"));

        // Removing the device fact drops the device chip.
        report.attachments[2].removed = true;
        let no_device = build_preview(&report, "owner/repo");
        assert!(no_device.body.starts_with("Bug | From Sam\n"));
        assert!(!no_device.body.contains("kitchen-tablet"));

        for attachment in &mut report.attachments {
            attachment.removed = true;
        }
        let bare = build_preview(&report, "owner/repo");
        assert_eq!(bare.body, "Bug | From Sam\n\nThe lights do not turn off.\n");
    }
}
