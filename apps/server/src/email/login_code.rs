//! Finding the login code in the text of an email.

use std::time::Duration;

use heem_protocol::ids::PersonId;
use heem_protocol::notifications::NotificationId;

use super::EmailService;
use super::store::EmailOfNotification;

/// Phrases that say the number after them is a login code.
const CODE_PHRASES: [&str; 10] = [
    "code is",
    "code:",
    "verification code",
    "security code",
    "one-time",
    "one time",
    "otp",
    "passcode",
    "login code",
    "sign-in code",
];

/// The phrases that only say "code", whatever kind it is.
const GENERIC_PHRASES: [&str; 2] = ["code is", "code:"];

/// A word before "code" that says it is not a login code.
const CODE_QUALIFIERS: [&str; 15] = [
    "order",
    "invoice",
    "booking",
    "reference",
    "discount",
    "promo",
    "coupon",
    "gift",
    "tracking",
    "postal",
    "zip",
    "product",
    "voucher",
    "customer",
    "account",
];

/// Whether the word right before the end of `before` is a qualifier.
fn has_qualifier_before(before: &str) -> bool {
    before
        .split(|c: char| !c.is_ascii_alphanumeric())
        .rfind(|word| !word.is_empty())
        .is_some_and(|word| CODE_QUALIFIERS.contains(&word))
}

/// How long the AI may take to find a code. Past it there is no code, so a
/// slow model never holds a notification or a touch of Copy code for long.
const AI_CHECK_TIMEOUT: Duration = Duration::from_secs(10);

/// How many words after a phrase a code may stand.
const REACH: usize = 5;

/// A usual login code in an email: 4 to 8 digits, or 6 to 8 capital letters and
/// digits with at least one of each, after a phrase such as "code is". The text
/// comes before the subject. When a part has more than one different candidate,
/// there is no clear code: None, and the AI is asked.
pub fn find_login_code(subject: &str, body: &str) -> Option<String> {
    for part in [body, subject] {
        let mut found = candidates(part);
        found.dedup();
        match found.len() {
            0 => {}
            1 => return found.pop(),
            _ => return None,
        }
    }
    None
}

/// The codes after a phrase, in the order they stand, without repeats.
fn candidates(text: &str) -> Vec<String> {
    // ASCII lowercase keeps every position, so the code keeps its capitals.
    let lower = text.to_ascii_lowercase();
    let mut found: Vec<(usize, String)> = Vec::new();
    for phrase in CODE_PHRASES {
        for (at, _) in lower.match_indices(phrase) {
            // A bare "code" is a login code only without a qualifier before it:
            // "order code is 123456" is something else, and is left to the AI.
            if GENERIC_PHRASES.contains(&phrase) && has_qualifier_before(&lower[..at]) {
                continue;
            }
            let after = &text[at + phrase.len()..];
            // The digits count only when the phrase labels them directly:
            // any word between that is not a joining word ("order", "date",
            // "number", ...) says they are something else.
            let code = code_words(after)
                .into_iter()
                .take(REACH)
                .take_while(|word| looks_like_code(word) || is_joining_word(word))
                .find(|word| looks_like_code(word));
            if let Some(code) = code {
                found.push((at, code));
            }
        }
    }
    found.sort_by_key(|(at, _)| *at);
    let mut codes: Vec<String> = Vec::new();
    for (_, code) in found {
        if !codes.contains(&code) {
            codes.push(code);
        }
    }
    codes
}

/// The words of a text, as runs of letters and digits. A code written in groups,
/// "4927-8163" or "492 781", is one word without its hyphen or space, as a
/// person types it. Groups that make no code together stay one word, so half a
/// code is never taken.
fn code_words(text: &str) -> Vec<String> {
    // Each run, with the text between it and the next run.
    let mut runs: Vec<(&str, &str)> = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find(|c: char| c.is_ascii_alphanumeric()) {
        if let Some(last) = runs.last_mut() {
            last.1 = &rest[..start];
        }
        rest = &rest[start..];
        let end = rest
            .find(|c: char| !c.is_ascii_alphanumeric())
            .unwrap_or(rest.len());
        runs.push((&rest[..end], ""));
        rest = &rest[end..];
        if runs.len() > REACH * 4 {
            break;
        }
    }
    let mut words = Vec::new();
    let mut index = 0;
    while index < runs.len() {
        let mut word = runs[index].0.to_owned();
        while index + 1 < runs.len() {
            let (between, left, right) = (runs[index].1, runs[index].0, runs[index + 1].0);
            if joins(between, left, right) {
                word.push_str(right);
            } else if between == "-" {
                // Hyphenated, but not in code groups: kept with its hyphen, so
                // it is no code at all rather than half of one.
                word.push('-');
                word.push_str(right);
            } else {
                break;
            }
            index += 1;
        }
        words.push(word);
        index += 1;
    }
    words
}

/// Whether two runs are groups of one code: 2 to 4 digits or capitals on both
/// sides of one hyphen, or 2 to 4 digits on both sides of one space.
fn joins(between: &str, left: &str, right: &str) -> bool {
    let group = |word: &str, capitals: bool| {
        (2..=4).contains(&word.len())
            && word
                .chars()
                .all(|c| c.is_ascii_digit() || (capitals && c.is_ascii_uppercase()))
    };
    match between {
        "-" => group(left, true) && group(right, true),
        " " => group(left, false) && group(right, false),
        _ => false,
    }
}

/// A code as a person types it: without the hyphens and spaces of its groups.
pub(super) fn as_typed(code: &str) -> String {
    code.chars().filter(|c| *c != '-' && *c != ' ').collect()
}

/// A word that only joins a phrase to its code: "code is 123456", "code - 123456".
fn is_joining_word(word: &str) -> bool {
    ["is", "are", "your", "the", "here", "this"]
        .iter()
        .any(|joining| word.eq_ignore_ascii_case(joining))
}

fn looks_like_code(word: &str) -> bool {
    let digits = word.chars().all(|c| c.is_ascii_digit());
    if digits {
        return (4..=8).contains(&word.len());
    }
    let has_digit = word.chars().any(|c| c.is_ascii_digit());
    let has_letter = word.chars().any(|c| c.is_ascii_alphabetic());
    let capitals = word
        .chars()
        .all(|c| c.is_ascii_digit() || c.is_ascii_uppercase());
    (6..=8).contains(&word.len()) && has_digit && has_letter && capitals
}

impl EmailService {
    /// The email a notification was posted for, when this person may open it:
    /// the owner of its mailbox, or anyone of the household for a household's.
    pub(super) fn email_of_notification(
        &self,
        person: &PersonId,
        notification_id: &NotificationId,
    ) -> Option<EmailOfNotification> {
        match self.store.email_of_notification(&notification_id.0) {
            Ok(found) => found.filter(|email| email.is_for(person)),
            Err(error) => {
                tracing::warn!("cannot read the email of a notification: {error:?}");
                None
            }
        }
    }

    /// The login code in the email a notification was posted for. Only the
    /// person who may open the email gets it. The pattern goes first; the AI
    /// is asked when the pattern finds nothing clear.
    pub async fn login_code(
        &self,
        person: &PersonId,
        notification_id: &NotificationId,
    ) -> Option<String> {
        let email = self.email_of_notification(person, notification_id)?;
        let code = self.code_in(&email.subject, &email.body_text).await?;
        // The AI may take a while: the email, or the person's access to it,
        // may be gone by then, and then no code is given.
        let still_there = self
            .email_of_notification(person, notification_id)
            .is_some_and(|now| now.email_id == email.email_id);
        still_there.then_some(code)
    }

    /// The login code in an email's subject and text: the pattern first, then
    /// the AI when the pattern finds nothing clear.
    pub(super) async fn code_in(&self, subject: &str, body_text: &str) -> Option<String> {
        if let Some(code) = find_login_code(subject, body_text) {
            return Some(code);
        }
        let text = format!("{subject}\n{body_text}");
        tokio::time::timeout(AI_CHECK_TIMEOUT, self.ai.find_login_code(&text))
            .await
            .ok()
            .flatten()
            .map(|code| as_typed(code.trim()))
            .filter(|code| !code.is_empty())
    }
}

#[cfg(test)]
mod tests {
    use super::find_login_code;

    #[test]
    fn a_code_in_groups_is_found_whole() {
        let code = |body: &str| find_login_code("", body);
        assert_eq!(
            code("Your verification code is 4927-8163."),
            Some("49278163".into())
        );
        assert_eq!(
            code("Your code is 492 781, valid 10 minutes."),
            Some("492781".into())
        );
        assert_eq!(code("Security code: ABC-123"), Some("ABC123".into()));
        // Groups that make no code are never half taken.
        assert_eq!(code("Your code is 12345-6789."), None);
    }
}
