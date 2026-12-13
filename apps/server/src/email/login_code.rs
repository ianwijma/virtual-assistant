//! Finding the login code in the text of an email.

use heem_protocol::ids::PersonId;
use heem_protocol::notifications::NotificationId;

use super::EmailService;

/// Words that say a number nearby is a login code.
const CODE_WORDS: [&str; 8] = [
    "code",
    "codes",
    "verification",
    "login",
    "otp",
    "token",
    "passcode",
    "pin",
];

/// How many words from a code word a code may stand.
const REACH: usize = 5;

/// A usual login code in the text: 4 to 8 digits, or 6 to 8 capital letters and
/// digits with at least one of each, standing near a word such as "code". None
/// when the text has no clear one.
pub fn find_login_code(text: &str) -> Option<String> {
    let words: Vec<&str> = text
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect();
    for (at, word) in words.iter().enumerate() {
        if !CODE_WORDS.contains(&word.to_ascii_lowercase().as_str()) {
            continue;
        }
        let after = words.iter().skip(at + 1).take(REACH);
        let before = words[..at].iter().rev().take(REACH);
        if let Some(code) = after.chain(before).find(|word| looks_like_code(word)) {
            return Some((*code).to_owned());
        }
    }
    None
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
    /// The login code in the email a notification was posted for. Only the
    /// person whose mailbox it came to gets it. The pattern goes first; the AI
    /// is asked when the pattern finds nothing clear.
    pub async fn login_code(
        &self,
        person: &PersonId,
        notification_id: &NotificationId,
    ) -> Option<String> {
        let (owner, text) = match self.store.email_of_notification(&notification_id.0) {
            Ok(found) => found?,
            Err(error) => {
                tracing::warn!("cannot read the email of a notification: {error:?}");
                return None;
            }
        };
        if &owner != person {
            return None;
        }
        if let Some(code) = find_login_code(&text) {
            return Some(code);
        }
        self.ai
            .find_login_code(&text)
            .await
            .map(|code| code.trim().to_owned())
            .filter(|code| !code.is_empty())
    }
}
