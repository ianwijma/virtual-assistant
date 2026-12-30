//! Version numbers of Heem's programs: `X.Y.Z`, or `X.Y.Z-rc.N` for a release
//! candidate. A release candidate comes before its release.

use std::cmp::Ordering;
use std::fmt;

/// A version of the server or of an app.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Version {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
    /// The number of the release candidate, or `None` for a release.
    pub candidate: Option<u64>,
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
}

fn parse_number(text: &str) -> Option<u64> {
    if text.is_empty() || !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> Ordering {
        (self.major, self.minor, self.patch)
            .cmp(&(other.major, other.minor, other.patch))
            .then_with(|| match (self.candidate, other.candidate) {
                (None, None) => Ordering::Equal,
                (None, Some(_)) => Ordering::Greater,
                (Some(_), None) => Ordering::Less,
                (Some(a), Some(b)) => a.cmp(&b),
            })
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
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
    fn versions_are_read_and_ordered() {
        let rc1 = Version::parse("0.0.1-rc.1").unwrap();
        let rc2 = Version::parse("v0.0.1-rc.2").unwrap();
        let release = Version::parse("0.0.1").unwrap();
        assert!(rc1 < rc2 && rc2 < release);
        assert!(Version::parse("0.0.10").unwrap() > Version::parse("0.0.9").unwrap());
        assert_eq!(rc2.to_string(), "0.0.1-rc.2");
        assert!(Version::parse("1.2").is_none());
        assert!(Version::parse("1.2.3-beta.1").is_none());
    }
}
