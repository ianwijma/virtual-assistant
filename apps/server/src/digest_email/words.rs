//! The words of a digest: the subject, a plain text and a page. It is a timeline: a line
//! for each thing that happened, with its time, in the order it happened.
//!
//! Everything that comes from outside or from a person is escaped in the page. The subject
//! holds only counts, so nothing anyone wrote is in it.

use heem_protocol::ids::Timestamp;
use jiff::Zoned;
use jiff::tz::TimeZone;

/// The most lines of one digest. What is over is counted.
const MOST_LINES: usize = 60;

/// Something that happened.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Moment {
    pub at: Timestamp,
    pub what: What,
}

/// What was done with the lines of a list.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum ItemAction {
    Added,
    TickedOff,
    Unticked,
    Changed,
    Removed,
}

/// What happened. `by` is the name of who did it.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum What {
    ListShared {
        by: String,
        list_name: String,
    },
    ListSharedWithHousehold {
        by: String,
        list_name: String,
    },
    ListMade {
        by: String,
        list_name: String,
    },
    ListRenamed {
        by: String,
        list_name: String,
    },
    ListRemoved {
        by: String,
        list_name: String,
    },
    ItemsChanged {
        by: String,
        list_name: String,
        action: ItemAction,
        item_texts: Vec<String>,
    },
    Email {
        from: String,
        /// None: it may hold a login code, which never leaves the house in a digest.
        subject: Option<String>,
    },
    /// Emails of a mailbox that shows no more than that there is one.
    BareEmails {
        email_count: usize,
    },
    Notification {
        title: String,
        /// Only for a reminder, whose text is what it is about.
        text: Option<String>,
    },
    Approval,
    /// Notifications of an application on the person's computer, without their words.
    FromApplication {
        application: String,
        notification_count: usize,
    },
}

/// A digest, ready to send.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Digest {
    pub subject: String,
    pub plain_text: String,
    pub html: String,
}

/// A piece of a line: a name stands out.
enum Piece {
    Plain(String),
    Strong(String),
}
use Piece::{Plain, Strong};

/// "milk", "milk and eggs" or "milk, eggs and coffee".
fn listed(words: &[String]) -> String {
    match words {
        [] => String::new(),
        [one] => one.clone(),
        [first @ .., last] => format!("{} and {last}", first.join(", ")),
    }
}

fn counted(count: usize, one: &str, more: &str) -> String {
    if count == 1 {
        format!("1 {one}")
    } else {
        format!("{count} {more}")
    }
}

/// The line, and a quieter one under it.
fn line_of(what: &What) -> (Vec<Piece>, Option<String>) {
    let about_list = |by: &String, words: &str, list_name: &String| {
        (
            vec![
                Strong(by.clone()),
                Plain(format!(" {words} ")),
                Strong(list_name.clone()),
            ],
            None,
        )
    };
    match what {
        What::ListShared { by, list_name } => about_list(by, "shared the list", list_name),
        What::ListSharedWithHousehold { by, list_name } => {
            let (mut pieces, detail) = about_list(by, "shared the list", list_name);
            pieces.push(Plain(" with the household".to_owned()));
            (pieces, detail)
        }
        What::ListMade { by, list_name } => about_list(by, "made the list", list_name),
        What::ListRenamed { by, list_name } => about_list(by, "gave a list a new name:", list_name),
        What::ListRemoved { by, list_name } => about_list(by, "removed the list", list_name),
        What::ItemsChanged {
            by,
            list_name,
            action,
            item_texts,
        } => {
            let (verb, joint) = match action {
                ItemAction::Added => ("added", "to"),
                ItemAction::TickedOff => ("ticked off", "on"),
                ItemAction::Unticked => ("unticked", "on"),
                ItemAction::Changed => ("changed", "on"),
                ItemAction::Removed => ("removed", "from"),
            };
            (
                vec![
                    Strong(by.clone()),
                    Plain(format!(" {verb} {} {joint} ", listed(item_texts))),
                    Strong(list_name.clone()),
                ],
                None,
            )
        }
        What::Email { from, subject } => (
            vec![Plain("Email from ".to_owned()), Strong(from.clone())],
            subject.clone().filter(|subject| !subject.trim().is_empty()),
        ),
        What::BareEmails { email_count } => (
            vec![Plain(counted(*email_count, "new email", "new emails"))],
            None,
        ),
        What::Notification { title, text } => (vec![Plain(title.clone())], text.clone()),
        What::Approval => (vec![Plain("Something waits for your yes".to_owned())], None),
        What::FromApplication {
            application,
            notification_count,
        } => (
            vec![
                Plain(format!(
                    "{} from ",
                    counted(*notification_count, "notification", "notifications")
                )),
                Strong(application.clone()),
            ],
            None,
        ),
    }
}

/// "2 lists changed, 2 new emails, 1 notification".
fn subject_of(moments: &[Moment]) -> String {
    let mut lists: Vec<&str> = Vec::new();
    let (mut emails, mut others) = (0, 0);
    for moment in moments {
        match &moment.what {
            What::ListShared { list_name, .. }
            | What::ListSharedWithHousehold { list_name, .. }
            | What::ListMade { list_name, .. }
            | What::ListRenamed { list_name, .. }
            | What::ListRemoved { list_name, .. }
            | What::ItemsChanged { list_name, .. } => {
                if !lists.contains(&list_name.as_str()) {
                    lists.push(list_name);
                }
            }
            What::Email { .. } => emails += 1,
            What::BareEmails { email_count } => emails += email_count,
            What::Notification { .. } | What::Approval => others += 1,
            What::FromApplication {
                notification_count, ..
            } => others += notification_count,
        }
    }
    [
        (lists.len(), "list changed", "lists changed"),
        (emails, "new email", "new emails"),
        (others, "notification", "notifications"),
    ]
    .into_iter()
    .filter(|(count, ..)| *count > 0)
    .map(|(count, one, more)| counted(count, one, more))
    .collect::<Vec<_>>()
    .join(", ")
}

fn escaped(text: &str) -> String {
    let mut safe = String::with_capacity(text.len());
    for letter in text.chars() {
        match letter {
            '&' => safe.push_str("&amp;"),
            '<' => safe.push_str("&lt;"),
            '>' => safe.push_str("&gt;"),
            '"' => safe.push_str("&quot;"),
            '\'' => safe.push_str("&#39;"),
            other => safe.push(other),
        }
    }
    safe
}

/// A text on one line, without what cannot be seen, and not too long.
fn tidy(text: &str) -> String {
    const MOST_LETTERS: usize = 200;
    let words = text
        .split(|letter: char| letter.is_whitespace() || letter.is_control())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    if words.chars().count() <= MOST_LETTERS {
        return words;
    }
    let mut short: String = words.chars().take(MOST_LETTERS).collect();
    short.push('…');
    short
}

/// Write the digest of what happened from `from` until `until`. `moments` are in order, and
/// there is at least one. `rhythm` says how often it comes, such as "every hour".
pub(super) fn write(
    moments: &[Moment],
    from: Timestamp,
    until: Timestamp,
    rhythm: &str,
    zone: &TimeZone,
) -> Digest {
    let local = |at: Timestamp| {
        jiff::Timestamp::from_millisecond(at.0)
            .unwrap_or_default()
            .to_zoned(zone.clone())
    };
    let (from, until) = (local(from), local(until));
    let one_day = from.date() == until.date();
    let time_of = |at: &Zoned| {
        // On another day than the end, the day stands with it.
        if at.date() == until.date() {
            at.strftime("%H:%M").to_string()
        } else {
            at.strftime("%a %H:%M").to_string()
        }
    };
    let heading = if one_day {
        format!("{} to {}", from.strftime("%H:%M"), until.strftime("%H:%M"))
    } else {
        format!(
            "{} to {}",
            from.strftime("%A %H:%M"),
            until.strftime("%A %H:%M")
        )
    };
    let mut plain_text = format!("{heading}\n\n");
    let mut rows = String::new();
    for moment in moments.iter().take(MOST_LINES) {
        let time = time_of(&local(moment.at));
        let (pieces, detail) = line_of(&moment.what);
        let detail = detail.map(|text| tidy(&text));
        plain_text.push_str(&time);
        plain_text.push_str("  ");
        let mut words = String::new();
        for piece in &pieces {
            // A joining piece keeps the spaces around it.
            match piece {
                Plain(text) if pieces.len() > 1 => {
                    let text = with_edges(text);
                    plain_text.push_str(&text);
                    words.push_str(&escaped(&text));
                }
                Plain(text) => {
                    let text = tidy(text);
                    plain_text.push_str(&text);
                    words.push_str(&escaped(&text));
                }
                Strong(text) => {
                    let text = tidy(text);
                    plain_text.push_str(&text);
                    words.push_str(&format!("<strong>{}</strong>", escaped(&text)));
                }
            }
        }
        plain_text.push('\n');
        if let Some(detail) = &detail {
            plain_text.push_str(&format!("       {detail}\n"));
            words.push_str(&format!(
                "<br><span style=\"color:#4a4f57;font-size:13px\">{}</span>",
                escaped(detail)
            ));
        }
        rows.push_str(&format!(
            "<tr><td style=\"{CELL}white-space:nowrap;color:#4a4f57;font-size:13px;\
             padding-right:14px\">{time}</td><td style=\"{CELL}width:100%\">{words}</td></tr>"
        ));
    }
    if moments.len() > MOST_LINES {
        let rest = format!("And {} more, in Heem.", moments.len() - MOST_LINES);
        plain_text.push_str(&format!("{rest}\n"));
        rows.push_str(&format!(
            "<tr><td style=\"{CELL}\"></td><td style=\"{CELL}\">{rest}</td></tr>"
        ));
    }
    let foot = format!(
        "You get this {rhythm} when something happened that you have not seen. You can change \
         it in Heem's admin panel."
    );
    plain_text.push_str(&format!("\n{foot}\n"));
    let html = format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"></head>\
         <body style=\"margin:0;padding:16px;background:#ffffff;color:#14161a;\
         font:400 15px/22px system-ui,-apple-system,'Segoe UI',sans-serif\">\
         <div style=\"max-width:560px;margin:0 auto\">\
         <h1 style=\"margin:0 0 12px;font-size:22px;line-height:28px\">{heading}</h1>\
         <table role=\"presentation\" cellpadding=\"0\" cellspacing=\"0\" \
         style=\"width:100%;border-collapse:collapse\">{rows}</table>\
         <p style=\"margin:18px 0 0;color:#4a4f57;font-size:13px;line-height:18px\">{foot}</p>\
         </div></body></html>"
    );
    Digest {
        subject: subject_of(moments),
        plain_text,
        html,
    }
}

/// The style of a cell of the timeline. Mail programs read styles only in the tag itself.
const CELL: &str = "vertical-align:top;padding:10px 0;border-bottom:1px solid #e6e9ec;";

/// [`tidy`], with one space at each side that had one.
fn with_edges(text: &str) -> String {
    let edge = |has: bool| if has { " " } else { "" };
    format!(
        "{}{}{}",
        edge(text.starts_with(' ')),
        tidy(text),
        edge(text.ends_with(' '))
    )
}
