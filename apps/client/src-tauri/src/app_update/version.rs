//! Version numbers of the app: `X.Y.Z`, or `X.Y.Z-rc.N` for a release
//! candidate, which comes before its release. The same rules as the server's.

use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Version {
    major: u64,
    minor: u64,
    patch: u64,
    /// The number of the release candidate, or `None` for a release.
    candidate: Option<u64>,
}

impl Version {
    /// Read a version. A leading `v`, as in a release's tag, is allowed.
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.strip_prefix('v').unwrap_or(text);
        let (numbers, candidate) = match text.split_once("-rc.") {
            Some((numbers, candidate)) => (numbers, Some(parse_number(candidate)?)),
            None => (text, None),
        };
        let mut parts = numbers.split('.');
        let major = parse_number(parts.next()?)?;
        let minor = parse_number(parts.next()?)?;
        let patch = parse_number(parts.next()?)?;
        if parts.next().is_some() {
            return None;
        }
        Some(Self {
            major,
            minor,
            patch,
            candidate,
        })
    }

    pub fn is_candidate(self) -> bool {
        self.candidate.is_some()
    }

    /// A release sorts after every candidate of it.
    fn order(self) -> (u64, u64, u64, bool, Option<u64>) {
        (
            self.major,
            self.minor,
            self.patch,
            self.candidate.is_none(),
            self.candidate,
        )
    }
}

fn parse_number(text: &str) -> Option<u64> {
    if text.is_empty() || !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.order().cmp(&other.order())
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)?;
        if let Some(candidate) = self.candidate {
            write!(f, "-rc.{candidate}")?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_candidate_comes_before_its_release_and_numbers_count() {
        let order = [
            "0.0.1-rc.9",
            "0.0.1-rc.10",
            "v0.0.1",
            "0.0.2-rc.1",
            "0.0.9",
            "0.0.10",
        ]
        .map(|text| Version::parse(text).unwrap());
        assert!(order.windows(2).all(|pair| pair[0] < pair[1]));
        assert_eq!(order[1].to_string(), "0.0.1-rc.10");
        assert!(Version::parse("0.0.1-pr").is_none());
    }
}
