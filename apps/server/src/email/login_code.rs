//! Finding the login code in the text of an email.

use heem_core::ports::permission::Actor;
use heem_protocol::email::{EmailNotificationLevel, EmailReference};

use super::store::EmailForDevice;
use super::{CodeCheck, EmailService};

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
const CODE_QUALIFIERS: [&str; 18] = [
    "sort",
    "date",
    "phone",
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
            // A code in groups counts only after explicit code wording, such
            // as "verification code": after a bare "code:" it may be a date or
            // a sort code, and is left to the AI.
            let explicit = !GENERIC_PHRASES.contains(&phrase);
            let counts = |(word, grouped): &(String, bool)| {
                looks_like_code(word) && has_code_shape(word) && (explicit || !grouped)
            };
            // The digits count only when the phrase labels them directly:
            // any word between that is not a joining word ("order", "date",
            // "number", ...) says they are something else.
            let code = code_words(after, REACH * 4)
                .into_iter()
                .take(REACH)
                .take_while(|word| counts(word) || is_joining_word(&word.0))
                .find(counts)
                .map(|(word, _)| word);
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
/// person types it, and is marked as grouped. Groups that make no code
/// together stay one word, so half a code is never taken. At most `most_runs`
/// runs are read.
fn code_words(text: &str, most_runs: usize) -> Vec<(String, bool)> {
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
        if runs.len() > most_runs {
            break;
        }
    }
    let mut words = Vec::new();
    let mut index = 0;
    while index < runs.len() {
        let mut word = runs[index].0.to_owned();
        let mut grouped = false;
        while index + 1 < runs.len() {
            let (between, left, right) = (runs[index].1, runs[index].0, runs[index + 1].0);
            if joins(between, left, right) {
                word.push_str(right);
                grouped = true;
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
        words.push((word, grouped));
        index += 1;
    }
    words
}

/// Whether a notification may show a text: the summary, or the subject in its
/// place. It may not when it could hold a login code: a code-like word, in
/// groups or not, while the email has a code or its check did not finish;
/// for an email without a code, such a word after code wording.
pub(crate) fn may_show(text: &str, check: &CodeCheck) -> bool {
    // The groups joined, and each group on its own.
    let code_like = code_words(text, usize::MAX)
        .iter()
        .any(|(word, _)| looks_like_code(word))
        || text
            .split(|c: char| !c.is_ascii_alphanumeric())
            .any(looks_like_code);
    // The email's own code, also in lower case or in another grouping.
    let squeezed: String = text.chars().filter(char::is_ascii_alphanumeric).collect();
    if let CodeCheck::Found(code) = check
        && squeezed
            .to_ascii_uppercase()
            .contains(&code.to_ascii_uppercase())
    {
        return false;
    }
    let doubt = match check {
        CodeCheck::Found(_) | CodeCheck::Unknown => true,
        CodeCheck::NoCode => {
            let lower = text.to_ascii_lowercase();
            CODE_PHRASES.iter().any(|phrase| lower.contains(phrase))
        }
    };
    !(doubt && code_like)
}

/// Whether a text that somebody else wrote may go out by email: not when it could hold a
/// login code. Stricter than [`may_show`], as what is sent cannot be taken back: a digit of
/// any script next to one of the words for a code is enough to hold it back. Of a text from
/// an email nobody looked at for a code (`was_checked` false), a digit or such a word alone
/// is enough.
pub(crate) fn may_leave_the_house(text: &str, was_checked: bool) -> bool {
    let lower = text.to_lowercase();
    let names_a_code = CODE_PHRASES.iter().any(|phrase| {
        // "code is" and "code:" are about the word "code".
        let word = phrase.trim_end_matches(':').trim_end_matches(" is");
        lower.contains(word)
    });
    let has_digit = text.chars().any(char::is_numeric);
    if was_checked {
        !(names_a_code && has_digit)
    } else {
        !names_a_code && !has_digit
    }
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

/// Whether a code, as a person types it, stands in a text as a whole word,
/// in its groups or not: never as part of a longer word, half of its groups
/// or a phrase.
pub(super) fn stands_in(code: &str, text: &str) -> bool {
    code_words(text, usize::MAX)
        .iter()
        .any(|(word, _)| as_typed(word) == code)
}

/// Whether a code, as a person types it, has the shape of a login code that
/// may be copied: 4 to 10 letters and digits, and either all digits or at
/// least as many digits as letters. So `482913`, `G482913` and `7KX2P9` are
/// codes, and a marketing word such as `SAVE20` is not. The summary is hidden
/// apart from this, by `may_show`.
pub(super) fn has_code_shape(code: &str) -> bool {
    let digits = code.chars().filter(char::is_ascii_digit).count();
    let letters = code.chars().filter(char::is_ascii_alphabetic).count();
    (4..=10).contains(&code.len())
        && digits + letters == code.len()
        && digits > 0
        && digits >= letters
}

/// A word that only joins a phrase to its code: "code is 123456", "code - 123456".
fn is_joining_word(word: &str) -> bool {
    ["is", "are", "your", "the", "here", "this", "code"]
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
    /// The email a device named, when the device and its person may open it.
    /// The person is the owner of its mailbox, or anyone of the household for
    /// a household's. A device that keeps to the least level opens none, the
    /// row of a person's own mailbox at that level opens none, and an email
    /// past its kept period is gone.
    pub(super) fn email_for_actor(
        &self,
        actor: &Actor,
        reference: &EmailReference,
    ) -> Option<EmailForDevice> {
        let person = actor.person.as_ref()?;
        if self.notifications.keeps_to_least(&actor.device) {
            return None;
        }
        match self.store.email_for_device(reference, self.clock.now()) {
            Ok(found) => found.filter(|email| {
                // By its id, as an assistant shows it, the mailbox's access
                // rule alone decides. A household mailbox's row opens on
                // every person's own device (decisions 1702 and 1707).
                email.is_for(person)
                    && (matches!(reference, EmailReference::Email { .. })
                        || email.owner.is_none()
                        || email.notification_level != EmailNotificationLevel::Least)
            }),
            Err(error) => {
                tracing::warn!("cannot read an email: {error:?}");
                None
            }
        }
    }

    /// The login code in an email, as found when the email arrived. Only who
    /// may open the email gets it. A lookup only: no AI is asked.
    pub fn login_code(&self, actor: &Actor, reference: &EmailReference) -> Option<String> {
        self.email_for_actor(actor, reference)?.login_code
    }

    /// The login code in an email's subject and text: the pattern first, then
    /// the AI when the pattern finds nothing clear.
    pub(super) async fn code_in(&self, subject: &str, body_text: &str) -> CodeCheck {
        if let Some(code) = find_login_code(subject, body_text) {
            return CodeCheck::Found(code);
        }
        let text = format!("{subject}\n{body_text}");
        self.ai.find_login_code(&text).await
    }
}

#[cfg(test)]
mod tests {
    use super::{CodeCheck, find_login_code, may_show};

    #[test]
    fn a_code_in_groups_is_found_whole() {
        let code = |body: &str| find_login_code("", body);
        assert_eq!(
            code("Your verification code is 4927-8163."),
            Some("49278163".into())
        );
        assert_eq!(
            code("Your login code is 492 781, valid 10 minutes."),
            Some("492781".into())
        );
        assert_eq!(code("Security code: ABC-123"), Some("ABC123".into()));
        // A marketing word has fewer digits than letters: no code to copy.
        assert_eq!(code("Your verification code: SAVE-20"), None);
        assert_eq!(
            code("Your verification code: 7KX2P9"),
            Some("7KX2P9".into())
        );
        // Groups that make no code are never half taken.
        assert_eq!(code("Your code is 12345-6789."), None);
        // After a bare "code", groups may be a date, a sort code or a phone
        // number: no code from the pattern, the AI decides.
        assert_eq!(code("Your code is 492 781."), None);
        assert_eq!(code("Sort code: 12-34-56"), None);
        assert_eq!(code("Order 5521, date code: 26-12-16"), None);

        // The summary, or the subject in its place, is hidden all the same.
        assert!(!may_show("Your code is 492 781", &CodeCheck::NoCode));
        assert!(!may_show("Anmeldung 482 913", &CodeCheck::Unknown));
        assert!(may_show("Lunch at noon on Friday", &CodeCheck::Unknown));
        assert!(may_show("Order 55210 shipped", &CodeCheck::NoCode));
    }
}
