//! The interfaces (ports) the core uses to reach the outside world.
//!
//! The platform or a named part of the server fills each one in. The core
//! does no input or output of its own. Every port builds for the browser.

pub mod ai;
pub mod clock;
pub mod conversation_backend;
pub mod event_log;
pub mod lists;
pub mod live_information;
pub mod media;
pub mod network;
pub mod permission;
pub mod sound;
pub mod speaker_match;
pub mod speech_to_text;
pub mod storage;
pub mod text_to_speech;
pub mod tool;
pub mod wake_word;

/// `Send` natively, nothing on wasm32, where there are no threads.
#[cfg(not(target_arch = "wasm32"))]
pub trait SendOutsideWasm: Send {}
#[cfg(not(target_arch = "wasm32"))]
impl<T: Send + ?Sized> SendOutsideWasm for T {}

/// `Send` natively, nothing on wasm32, where there are no threads.
#[cfg(target_arch = "wasm32")]
pub trait SendOutsideWasm {}
#[cfg(target_arch = "wasm32")]
impl<T: ?Sized> SendOutsideWasm for T {}

/// `Sync` natively, nothing on wasm32, where there are no threads.
#[cfg(not(target_arch = "wasm32"))]
pub trait SyncOutsideWasm: Sync {}
#[cfg(not(target_arch = "wasm32"))]
impl<T: Sync + ?Sized> SyncOutsideWasm for T {}

/// `Sync` natively, nothing on wasm32, where there are no threads.
#[cfg(target_arch = "wasm32")]
pub trait SyncOutsideWasm {}
#[cfg(target_arch = "wasm32")]
impl<T: ?Sized> SyncOutsideWasm for T {}

/// A boxed stream of items. It is `Send` natively and not on wasm32.
#[cfg(not(target_arch = "wasm32"))]
pub type Stream<'a, T> = futures::stream::BoxStream<'a, T>;

/// A boxed stream of items. It is `Send` natively and not on wasm32.
#[cfg(target_arch = "wasm32")]
pub type Stream<'a, T> = futures::stream::LocalBoxStream<'a, T>;

/// Box a stream as a [`Stream`], whatever the target.
#[cfg(not(target_arch = "wasm32"))]
pub fn boxed<'a, T>(stream: impl futures::Stream<Item = T> + Send + 'a) -> Stream<'a, T> {
    Box::pin(stream)
}

/// Box a stream as a [`Stream`], whatever the target.
#[cfg(target_arch = "wasm32")]
pub fn boxed<'a, T>(stream: impl futures::Stream<Item = T> + 'a) -> Stream<'a, T> {
    Box::pin(stream)
}

/// What kind of failure a port reports.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PortErrorKind {
    /// The thing asked for does not exist.
    NotFound,
    /// The request was refused.
    Refused,
    /// The other side cannot be reached.
    Unavailable,
    /// The other side took too long, and is no longer waited for.
    TimedOut,
    /// The other side runs an older version than this program.
    Older,
    /// Any other failure.
    Other,
}

/// The one error type every port returns.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PortError {
    /// What kind of failure it is.
    pub kind: PortErrorKind,
    /// A short message a person can read.
    pub message: String,
}

impl PortError {
    /// A new error of the given kind.
    pub fn new(kind: PortErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
        }
    }

    /// The thing asked for does not exist.
    pub fn not_found(message: impl Into<String>) -> Self {
        Self::new(PortErrorKind::NotFound, message)
    }

    /// The request was refused.
    pub fn refused(message: impl Into<String>) -> Self {
        Self::new(PortErrorKind::Refused, message)
    }

    /// The other side cannot be reached.
    pub fn unavailable(message: impl Into<String>) -> Self {
        Self::new(PortErrorKind::Unavailable, message)
    }

    /// The other side took too long, and is no longer waited for.
    pub fn timed_out(message: impl Into<String>) -> Self {
        Self::new(PortErrorKind::TimedOut, message)
    }

    /// The other side runs an older version than this program.
    pub fn older(message: impl Into<String>) -> Self {
        Self::new(PortErrorKind::Older, message)
    }

    /// Any other failure.
    pub fn other(message: impl Into<String>) -> Self {
        Self::new(PortErrorKind::Other, message)
    }
}

impl std::fmt::Display for PortError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?}: {}", self.kind, self.message)
    }
}

impl std::error::Error for PortError {}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;

    /// Compile-time check: every port can be used as a trait object.
    #[allow(dead_code, clippy::too_many_arguments)]
    fn ports_are_dyn_compatible(
        _: Arc<dyn storage::OutboxStore>,
        _: Arc<dyn storage::ReadPositionStore>,
        _: Arc<dyn storage::SavedEventStore>,
        _: Arc<dyn storage::SignInStore>,
        _: Arc<dyn storage::LastPageStore>,
        _: Arc<dyn network::Network>,
        _: Box<dyn network::Connection>,
        _: Arc<dyn clock::Clock>,
        _: Arc<dyn sound::SoundIn>,
        _: Arc<dyn sound::SoundOut>,
        _: Arc<dyn event_log::EventLog>,
        _: Arc<dyn permission::PermissionCheck>,
        _: Arc<dyn tool::Tool>,
        _: Arc<dyn lists::Lists>,
        _: Arc<dyn ai::AiProvider>,
        _: Arc<dyn speech_to_text::SpeechToText>,
        _: Arc<dyn text_to_speech::TextToSpeech>,
        _: Arc<dyn wake_word::WakeWord>,
        _: Arc<dyn speaker_match::SpeakerMatcher>,
    ) {
    }
}
