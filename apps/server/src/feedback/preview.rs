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

/// `content` as plain characters in the issue: a fence longer than any run of
/// backticks in it, so nothing inside can end it or mean anything.
fn fenced(content: &str) -> String {
    let longest = content
        .split(|character| character != '`')
        .map(str::len)
        .max()
        .unwrap_or(0);
    let fence = "`".repeat((longest + 1).max(3));
    format!("{fence}\n{content}\n{fence}\n")
}

/// The title with nothing GitHub acts on. A title cannot be fenced, so an
/// invisible break splits what would be a mention or a reference (`@name`,
/// `#12`, `GH-12`), which also leaves a closing word nothing to close. Cut to
/// what GitHub takes.
fn plain_title(title: &str) -> String {
    let plain = unbound_title(title);
    if length_for_github(&plain) <= TITLE_LENGTH_MAX {
        return plain;
    }
    let mut cut = String::new();
    for character in plain.chars() {
        if length_for_github(&cut) + character.len_utf16() >= TITLE_LENGTH_MAX {
            break;
        }
        cut.push(character);
    }
    cut + "…"
}

/// The longest title of an issue.
const TITLE_LENGTH_MAX: usize = 256;

/// The length with the most that a character can count for.
fn length_for_github(text: &str) -> usize {
    text.encode_utf16().count()
}

/// Whether the title goes into the issue whole, its invisible breaks counted.
pub fn title_fits(title: &str) -> bool {
    length_for_github(&unbound_title(title)) <= TITLE_LENGTH_MAX
}

/// The title on one line, as it goes into the issue.
pub fn one_line_title(title: &str) -> String {
    title.replace(char::is_control, " ")
}

fn unbound_title(title: &str) -> String {
    let mut plain = String::with_capacity(title.len());
    for character in one_line_title(title).chars() {
        match character {
            '@' | '#' => {
                plain.push(character);
                plain.push('\u{200B}');
            }
            // A backtick would make code of what follows.
            '`' => plain.push('\u{02CB}'),
            '-' if plain.to_ascii_lowercase().ends_with("gh") => plain.push_str("\u{200B}-"),
            other => plain.push(other),
        }
    }
    plain
}

/// What an issue says of its pictures until they are in it. It has to stay true
/// when the server stops before they are.
pub const PICTURES_COMING: &str =
    "They are added after the issue. If they are not here yet, the Heem server still has them.";

/// What an issue says when its pictures could not be added.
pub const PICTURES_FAILED: &str = "They could not be added. The Heem server still has them.";

/// The text of the issue with its pictures, or with what to say of them.
pub fn with_pictures(body: &str, pictures: &str) -> String {
    format!("{body}\n## Pictures\n\n{pictures}\n")
}

/// The text of an issue as it is on GitHub now, with `pictures` in the place of
/// the line that says they are not there. `None` when there is no such line.
pub fn in_place_of_the_line(text: &str, pictures: &str) -> Option<String> {
    // The last one: the words of the person come before it.
    [PICTURES_COMING, PICTURES_FAILED]
        .iter()
        .filter_map(|line| Some((text.rfind(line)?, line.len())))
        .max()
        .map(|(at, length)| format!("{}{pictures}{}", &text[..at], &text[at + length..]))
}

/// The preview of a report. A section with nothing left in it is left out.
pub fn build_preview(report: &StoredReport, repository: &str) -> IssuePreview {
    IssuePreview {
        repository: repository.to_string(),
        title: plain_title(&report.title),
        body: build_body(report, &report.words, &kept_log_lines(report)),
        review_revision: report.review_revision,
    }
}

/// The most characters of a link to a filled in issue. Someone who is not signed
/// in signs in first, and GitHub then loses an address of about 6,000; one of
/// about 5,000 survives.
const LINK_CHARS_MAX: usize = 4_500;

/// GitHub's page for a new issue with the report filled in, for an admin
/// without a token. When it does not fit in an address the oldest log lines
/// are left out first, then the end of the person's words.
pub fn new_issue_link(report: &StoredReport, repository: &str) -> String {
    let title = plain_title(&report.title);
    let link = |body: &str| {
        let mut address =
            reqwest::Url::parse("https://github.com").expect("a fixed address is valid");
        if let Ok(mut path) = address.path_segments_mut() {
            path.extend(repository.split('/')).extend(["issues", "new"]);
        }
        address
            .query_pairs_mut()
            .append_pair("title", &title)
            .append_pair("body", body);
        address.to_string()
    };
    let logs = kept_log_lines(report);
    let whole = link(&build_body(report, &report.words, &logs));
    if whole.len() <= LINK_CHARS_MAX {
        return whole;
    }
    let cut_link = |words: &str, logs: &[&str]| {
        let mut body = build_body(report, words, logs);
        body.push_str("\nShortened to fit in a link.\n");
        link(&body)
    };
    let fits = |link: &str| link.len() <= LINK_CHARS_MAX;
    let last_logs = |count: usize| &logs[logs.len() - count..];
    if fits(&cut_link(&report.words, &[])) {
        let count = most_that_fits(logs.len(), |count| {
            fits(&cut_link(&report.words, last_logs(count)))
        });
        return cut_link(&report.words, last_logs(count));
    }
    // Facts in a script that takes many characters in an address can fill it.
    if !fits(&cut_link("", &[])) {
        return link("Shortened to fit in a link.\n");
    }
    let first_words = |count: usize| report.words.chars().take(count).collect::<String>();
    let count = most_that_fits(report.words.chars().count(), |count| {
        fits(&cut_link(&first_words(count), &[]))
    });
    cut_link(&first_words(count), &[])
}

/// The largest number up to `most` that fits, where every smaller one fits too.
fn most_that_fits(most: usize, fits: impl Fn(usize) -> bool) -> usize {
    let (mut fitting, mut too_many) = (0, most + 1);
    while too_many - fitting > 1 {
        let middle = fitting + (too_many - fitting) / 2;
        if fits(middle) {
            fitting = middle;
        } else {
            too_many = middle;
        }
    }
    fitting
}

fn kept_log_lines(report: &StoredReport) -> Vec<&str> {
    report
        .attachments
        .iter()
        .filter(|attachment| !attachment.removed)
        .filter_map(|attachment| match &attachment.content {
            AttachmentContent::LogLine(line) => Some(line.as_str()),
            AttachmentContent::Fact { .. } => None,
        })
        .collect()
}

/// The text of the issue, with these words and log lines.
fn build_body(report: &StoredReport, words: &str, logs: &[&str]) -> String {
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
    // The device type comes from the app, so the chips are fenced too.
    let mut body = format!("{}\n{}", fenced(&chips.join(" | ")), fenced(words));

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
        body.push_str(&fenced(&facts.join("\n")));
    }

    if !logs.is_empty() {
        body.push_str(&format!("\n## Recent logs ({} lines)\n\n", logs.len()));
        body.push_str(&fenced(&logs.join("\n")));
    }
    body
}

#[cfg(test)]
mod tests {
    use super::super::store::{ReportStatus, StoredAttachment};
    use super::*;

    #[test]
    fn the_link_holds_the_report_and_is_cut_to_fit() {
        let log = |position: i64, line: String, removed| StoredAttachment {
            position,
            content: AttachmentContent::LogLine(line),
            removed,
        };
        let mut report = StoredReport {
            report_key: "r".to_string(),
            kind: ReportKind::BugReport,
            title: "Lights & more".to_string(),
            words: "They stay on.".to_string(),
            filed_by_person_key: None,
            filed_by_name: "a guest".to_string(),
            filed_from_device_key: "tablet".to_string(),
            filed_at: 0,
            status: ReportStatus::WaitingForReview,
            review_revision: 0,
            attachments: vec![
                log(0, "shown".to_string(), false),
                log(1, "secret".to_string(), true),
            ],
            pictures: Vec::new(),
        };
        let filled_in = |report: &StoredReport| {
            let link = new_issue_link(report, "owner/repo");
            assert!(link.len() <= LINK_CHARS_MAX);
            let address = reqwest::Url::parse(&link).unwrap();
            assert_eq!(address.host_str(), Some("github.com"));
            assert_eq!(address.path(), "/owner/repo/issues/new");
            let fields: Vec<_> = address.query_pairs().into_owned().collect();
            assert_eq!(fields[0].1, "Lights & more");
            fields[1].1.clone()
        };
        // The same text as the issue, so nothing that was removed.
        let body = filled_in(&report);
        assert_eq!(body, build_preview(&report, "owner/repo").body);
        assert!(!body.contains("secret"));

        // The newest log lines are kept.
        report.attachments = (0..300)
            .map(|position| {
                log(
                    position,
                    format!("line {position}: {}", "x".repeat(90)),
                    false,
                )
            })
            .collect();
        let body = filled_in(&report);
        assert!(body.contains("They stay on.") && body.contains("line 299:"));
        assert!(!body.contains("line 0:"));
        assert!(body.contains("Shortened to fit"));

        // Words that do not fit on their own are cut too.
        report.words = "é".repeat(4_000);
        let body = filled_in(&report);
        assert!(body.contains("ééé") && !body.contains("line 299:"));

        // And facts that fill the address on their own.
        report.attachments = (0..3)
            .map(|position| StoredAttachment {
                position,
                content: AttachmentContent::Fact {
                    label: "Platform".to_string(),
                    value: "\u{1F41D}".repeat(100),
                },
                removed: false,
            })
            .collect();
        report.title = "\u{1F41D}".repeat(80);
        assert!(new_issue_link(&report, "owner/repo").len() <= LINK_CHARS_MAX);
    }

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
            pictures: Vec::new(),
        };
        let preview = build_preview(&report, "owner/repo");
        assert_eq!(preview.repository, "owner/repo");
        assert_eq!(preview.title, "Lights stay on");
        assert_eq!(
            preview.body,
            "```\nBug | Tablet | From Sam\n```\n\n```\nThe lights do not turn off.\n```\n\n\
             ## Attached automatically\n\n```\n- App version: 1.2.3\n- Device: Tablet\n```\n\n\
             ## Recent logs (1 lines)\n\n```\nfirst\n```\n"
        );
        assert!(!preview.body.contains("kitchen-tablet"));

        // Removing the device fact drops the device chip.
        report.attachments[2].removed = true;
        let no_device = build_preview(&report, "owner/repo");
        assert!(no_device.body.starts_with("```\nBug | From Sam\n```\n"));
        assert!(!no_device.body.contains("kitchen-tablet"));

        for attachment in &mut report.attachments {
            attachment.removed = true;
        }
        let bare = build_preview(&report, "owner/repo");
        assert_eq!(
            bare.body,
            "```\nBug | From Sam\n```\n\n```\nThe lights do not turn off.\n```\n"
        );

        // Nothing in the words or the title means anything to GitHub.
        report.words = "@sam <!-- hidden -->\n````\n# after".to_string();
        report.title = "Fixes #12 for @sam, GH-3 `now`".to_string();
        let hostile = build_preview(&report, "owner/repo");
        assert!(
            hostile
                .body
                .ends_with("`````\n@sam <!-- hidden -->\n````\n# after\n`````\n")
        );
        assert_eq!(
            hostile.title,
            "Fixes #\u{200B}12 for @\u{200B}sam, GH\u{200B}-3 \u{02CB}now\u{02CB}"
        );
        // What an admin edits is what goes out, also of a title of two lines.
        report.title = "A\nB".to_string();
        assert_eq!(build_preview(&report, "owner/repo").title, "A B");
        assert_eq!(one_line_title(&report.title), "A B");
        // The breaks count for GitHub's limit.
        assert!(title_fits(&"@".repeat(128)) && !title_fits(&"@".repeat(129)));
        report.title = "#".repeat(300);
        let long = build_preview(&report, "owner/repo").title;
        assert_eq!(length_for_github(&long), TITLE_LENGTH_MAX);
    }
}
