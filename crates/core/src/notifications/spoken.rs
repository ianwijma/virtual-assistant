//! The words a device says aloud for a notification that arrives spoken.

use heem_protocol::notifications::{Notification, NotificationKind, NotificationOwner};

use crate::character::strip_tags;

/// How long after it arrived a notification may still be spoken: ten minutes. Later it
/// alerts with a sound, so nothing old is read out.
pub const SPOKEN_WITHIN_MS: i64 = 10 * 60_000;

/// How many notifications are read one after another. Of the rest only the number is said.
pub const READ_IN_A_ROW: usize = 3;

/// What is said for the notifications that are not read, such as "And 7 more notifications."
pub fn and_more(count: usize) -> String {
    match count {
        1 => "And 1 more notification.".to_owned(),
        _ => format!("And {count} more notifications."),
    }
}

/// The most characters of a notification's text that are read out.
const LONGEST_SPOKEN_BODY: usize = 400;

/// The source name of a new email's notification.
const EMAIL_SOURCE: &str = "email";

/// Who hears it, and how much the device may say.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpokenDetail<'a> {
    /// On a device of the person themselves, or a household notification: what it says.
    Content,
    /// On a household device: only who it is for, by their name.
    OnlyWhoItIsFor(&'a str),
    /// On a household device the person allowed to say more: who it is for, and what it says.
    WhoItIsForAndContent(&'a str),
}

/// What the notification is, as "a new email". Takes the copy the device got: one that was
/// forwarded has no source name there, so the application is never named.
fn what_it_is(notification: &Notification) -> &'static str {
    match notification.kind {
        NotificationKind::Notification if notification.source_name == EMAIL_SOURCE => "a new email",
        NotificationKind::Reminder => "a reminder",
        NotificationKind::Question => "a question",
        _ => "a notification",
    }
}

/// The sentence that says only who a notification is for, such as "Ian, you have a new email."
pub fn who_it_is_for(notification: &Notification, name: &str) -> String {
    format!("{name}, you have {}.", what_it_is(notification))
}

/// The text without tags. Of an email only the brackets go: `[[Urgent]]` is a word of the
/// person who wrote it. So it is where nothing else would be left.
fn without_tags(text: &str, is_email: bool) -> String {
    let (stripped, _) = strip_tags(text);
    if is_email || stripped.trim().is_empty() {
        return text.replace("[[", "").replace("]]", "");
    }
    stripped
}

/// A text as a sentence: without tags and double spaces, with an end.
fn sentence(text: &str, is_email: bool) -> String {
    let text = without_tags(text, is_email);
    let mut text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.ends_with(|last: char| last.is_alphanumeric() || matches!(last, ')' | '"' | '”')) {
        text.push('.');
    }
    text
}

/// The start of a long text, cut at the end of a word.
fn shortened(text: &str) -> &str {
    let Some((limit, _)) = text.char_indices().nth(LONGEST_SPOKEN_BODY) else {
        return text;
    };
    let start = &text[..limit];
    start
        .rfind(char::is_whitespace)
        .map_or(start, |end| &start[..end])
}

/// The title and the text of a notification, as sentences.
fn content(notification: &Notification) -> String {
    [&notification.title[..], shortened(&notification.body)]
        .into_iter()
        .map(|text| sentence(text, notification.source_name == EMAIL_SOURCE))
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// What a device says for its copy of a notification. `None` when there is nothing to say.
pub fn spoken_text(notification: &Notification, detail: SpokenDetail<'_>) -> Option<String> {
    let text = match detail {
        SpokenDetail::Content => content(notification),
        SpokenDetail::OnlyWhoItIsFor(name) => who_it_is_for(notification, name),
        SpokenDetail::WhoItIsForAndContent(name) => {
            let content = content(notification);
            if content.is_empty() {
                who_it_is_for(notification, name)
            } else {
                format!("{name}, {}. {content}", what_it_is(notification))
            }
        }
    };
    (!text.is_empty()).then_some(text)
}

/// Whether a notification is spoken at all. A timer or an alarm rings instead, and one that
/// its own person has seen already is not read to them.
pub fn is_worth_speaking(notification: &Notification) -> bool {
    let seen_by_owner = match &notification.owner {
        NotificationOwner::Person { person } => notification.seen_by.contains(person),
        NotificationOwner::Household => false,
    };
    notification.kind != NotificationKind::Timer && !seen_by_owner
}

#[cfg(test)]
mod tests {
    use heem_protocol::ids::{PersonId, Timestamp};
    use heem_protocol::notifications::{NotificationId, Section};

    use super::*;

    fn notification(source_name: &str, title: &str, body: &str) -> Notification {
        Notification {
            notification_id: NotificationId("n1".to_owned()),
            owner: NotificationOwner::Person {
                person: PersonId("ian".to_owned()),
            },
            kind: NotificationKind::Notification,
            source_name: source_name.to_owned(),
            title: title.to_owned(),
            body: body.to_owned(),
            arrived_at: Timestamp(0),
            section: Section::NeedsAttention,
            needs_answer: false,
            seen_by: Vec::new(),
            snoozed_until: None,
            answer_text: None,
            forwarded_from: None,
            waiting_for_source: false,
            timer_ring: None,
            has_login_code: false,
            approval_view: None,
            list_ref: None,
            feedback_report_key: None,
            reply_may_have_gone_out: false,
        }
    }

    #[test]
    fn a_shared_device_says_only_who_it_is_for_unless_allowed_more() {
        let email = notification("email", "Dentist", "Your appointment is moved to Friday");
        let say = |detail| spoken_text(&email, detail).unwrap();
        assert_eq!(
            say(SpokenDetail::OnlyWhoItIsFor("Ian")),
            "Ian, you have a new email."
        );
        assert_eq!(
            say(SpokenDetail::WhoItIsForAndContent("Ian")),
            "Ian, a new email. Dentist. Your appointment is moved to Friday."
        );
        assert_eq!(
            say(SpokenDetail::Content),
            "Dentist. Your appointment is moved to Friday."
        );
    }

    #[test]
    fn tags_and_long_texts_are_not_read_out_whole() {
        let tagged = notification("assistant", "Dinner is ready! [[laugh]]", "");
        assert_eq!(
            spoken_text(&tagged, SpokenDetail::Content).unwrap(),
            "Dinner is ready!"
        );
        // Words of the person who wrote the email, not a tag of the assistant.
        let email = notification("email", "[[Urgent]]", "Call [[me]] back");
        assert_eq!(
            spoken_text(&email, SpokenDetail::Content).unwrap(),
            "Urgent. Call me back."
        );
        let long = notification("assistant", "News", &"word ".repeat(200));
        let spoken = spoken_text(&long, SpokenDetail::Content).unwrap();
        assert!(spoken.len() < 420 && spoken.ends_with("word."));
        assert_eq!(
            spoken_text(&notification("assistant", "", " "), SpokenDetail::Content),
            None
        );
    }
}
