//! What can go wrong while loading or running a figure.

use std::fmt;

/// An error of the figure framework. The messages are meant to be read by a person.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FigureError {
    /// `figure.toml` is not valid TOML or lacks a field we need.
    Manifest(String),
    /// The manifest is written for a newer format than this build knows.
    NewerFormat {
        /// The format the manifest declares.
        found: u32,
        /// The newest format this build reads.
        known: u32,
    },
    /// The zip cannot be read or written.
    Zip(String),
    /// A file the manifest names is not in the package.
    MissingFile(String),
    /// A glb file (a model or a clip) is damaged or lacks what we need.
    Glb {
        /// The file in the package.
        file: String,
        /// What is wrong.
        problem: String,
    },
    /// A state the figure does not have.
    UnknownState(String),
    /// A file on disk cannot be read or written.
    Io(String),
    /// The package is longer than the size limit.
    PackageTooLarge,
}

impl fmt::Display for FigureError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Manifest(problem) => write!(formatter, "figure.toml is not valid: {problem}"),
            Self::NewerFormat { found, known } => write!(
                formatter,
                "figure.toml is format {found}, but this build reads up to format {known}"
            ),
            Self::Zip(problem) => write!(
                formatter,
                "the figure package is not a valid zip: {problem}"
            ),
            Self::MissingFile(path) => write!(formatter, "the figure package has no file {path}"),
            Self::Glb { file, problem } => write!(formatter, "{file} cannot be read: {problem}"),
            Self::UnknownState(name) => write!(formatter, "the figure has no state {name}"),
            Self::Io(problem) => write!(formatter, "file error: {problem}"),
            Self::PackageTooLarge => write!(formatter, "the package is over the 50 MB size limit"),
        }
    }
}

impl std::error::Error for FigureError {}
