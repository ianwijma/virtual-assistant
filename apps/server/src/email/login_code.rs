//! Finding the login code in the text of an email.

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
            let code = after
                .split(|c: char| !c.is_ascii_alphanumeric())
                .filter(|word| !word.is_empty())
                .take(REACH)
                .take_while(|word| looks_like_code(word) || is_joining_word(word))
                .find(|word| looks_like_code(word));
            if let Some(code) = code {
                found.push((at, code.to_owned()));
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
        self.code_in(&email.subject, &email.body_text).await
    }

    /// The login code in an email's subject and text: the pattern first, then
    /// the AI when the pattern finds nothing clear.
    pub(super) async fn code_in(&self, subject: &str, body_text: &str) -> Option<String> {
        if let Some(code) = find_login_code(subject, body_text) {
            return Some(code);
        }
        let text = format!("{subject}\n{body_text}");
        self.ai
            .find_login_code(&text)
            .await
            .map(|code| code.trim().to_owned())
            .filter(|code| !code.is_empty())
    }
}
