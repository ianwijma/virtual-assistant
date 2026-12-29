//! What can go wrong.

use std::fmt;

/// Why the browser's database could not be opened, read or saved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DatabaseError {
    /// The browser offers no storage here, for example in a private window.
    NoStorage,
    /// The browser has no room left for this site.
    Full,
    /// A newer opener has the database. This one is of no use any more.
    PlaceTaken,
    /// The browser gave no answer to an open or a delete: a paused tab may stand
    /// in the way. The place is not lost, so another try may work.
    NoAnswer,
    /// What the browser stored is no database any more, in words.
    Damaged(String),
    /// Anything else, in words.
    Other(String),
}

impl fmt::Display for DatabaseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoStorage => f.write_str("this browser does not let the site store anything"),
            Self::Full => f.write_str("the browser has no room left to store this"),
            Self::PlaceTaken => f.write_str("the database was opened somewhere else"),
            Self::NoAnswer => f.write_str("the browser gave no answer about its storage in time"),
            Self::Damaged(text) | Self::Other(text) => f.write_str(text),
        }
    }
}

impl std::error::Error for DatabaseError {}
