//! Takes what looks like a password, a token or a key out of a log line, before
//! the line is kept with a report. It is a net, not a proof: the admin still
//! reads every line.

use std::sync::LazyLock;

use regex::{Captures, Regex};

const REMOVED: &str = "[removed]";

/// A part this long, with both letters and digits, is no word.
const KEY_PART_CHARS: usize = 16;

static PATTERNS: LazyLock<[(Regex, &str); 5]> = LazyLock::new(|| {
    [
        // The end of an address, from the `?` or the `#`. A slash before it makes
        // it an address, whole (`https://...`) or relative (`/api/x?...`).
        (r#"(/[^\s?#"'<>]*)[?#][^\s"'<>)]*"#, "$1"),
        // The name and password in an address.
        (r"(//)[^\s/@]+@", "$1"),
        (r"(?i)\b(bearer|basic)\s+[\w.~+/=-]+", "$1 [removed]"),
        // The value after a name such as `api_key`.
        (
            r#"(?i)((?:token|secret|password|passwd|passphrase|credential|api[_-]?key|authorization)["']?\s*[:=]\s*(?:Some\()?["']?)[^\s"',;&)}\[]+"#,
            "$1[removed]",
        ),
        // The beginnings that GitHub, AI providers and others give their keys.
        (
            r"\b(?:gh[a-z]_|github_pat_|sk-|xox[a-z]-|AIza|eyJ)[\w.-]+",
            REMOVED,
        ),
    ]
    .map(|(pattern, kept)| (Regex::new(pattern).expect("a fixed pattern is valid"), kept))
});

/// A run that could be a key without a known beginning.
static LONG_RUN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[A-Za-z0-9_+=-]{24,}").expect("a fixed pattern is valid"));

/// The line with `[removed]` in the place of each part that looks like a secret.
pub fn without_secrets(line: &str) -> String {
    let mut line = line.to_string();
    for (pattern, kept) in PATTERNS.iter() {
        line = pattern.replace_all(&line, *kept).into_owned();
    }
    LONG_RUN
        .replace_all(&line, |run: &Captures<'_>| {
            let looks_random = run[0].split(['-', '_']).any(|part| {
                part.len() >= KEY_PART_CHARS
                    && part.contains(|character: char| character.is_ascii_digit())
                    && part.contains(|character: char| character.is_ascii_alphabetic())
            });
            if looks_random { REMOVED } else { &run[0] }.to_string()
        })
        .into_owned()
}

#[cfg(test)]
mod tests {
    use super::without_secrets;

    #[test]
    fn secrets_go_and_the_rest_of_a_line_stays() {
        let hex = "0123456789abcdef".repeat(4);
        for (line, kept) in [
            (
                "GET https://heem.local/people?code=123#top failed",
                "GET https://heem.local/people failed",
            ),
            ("cannot read /api/x?code=12&to=sam", "cannot read /api/x"),
            ("cannot read 'api/x#sam'", "cannot read 'api/x'"),
            (
                "at wss://sam:pw@heem.local/connection",
                "at wss://heem.local/connection",
            ),
            ("sent Bearer abc.def", "sent Bearer [removed]"),
            (r#"{"token":"short"}"#, r#"{"token":"[removed]"}"#),
            (r#"password=Some("pw")"#, r#"password=Some("[removed]")"#),
            ("key ghp_abc123 refused", "key [removed] refused"),
            (
                &format!("credential {hex} is unknown"),
                "credential [removed] is unknown",
            ),
        ] {
            assert_eq!(without_secrets(line), kept);
        }
        for harmless in [
            "INFO heem_server::bootstrap: HTTPS on [::]:443, HTTP on [::]:80",
            "the model 3dspeaker-campplus-zh-en was not installed",
            "report 0b9c6a52-1f0e-4d2a-9a57-3c1d2e4f5a6b was kept",
            "heem: could not read the token, no such file",
        ] {
            assert_eq!(without_secrets(harmless), harmless);
        }
    }
}
