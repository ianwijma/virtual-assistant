//! How long a model may be quiet, so that one that stalls never holds its
//! conversation for good. The vendors' tools have limits of their own.

use std::time::Duration;

use heem_core::ports::PortError;
use heem_core::ports::ai::AiEvent;
use tokio::time::Instant;

/// How long a model may take, for each way it can be quiet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModelLimits {
    /// From the request to the first byte of the answer. A model on the
    /// household's own computer is loaded in this time.
    pub first_sign: Duration,
    /// Without a sign of life, once there was one.
    pub silence: Duration,
    /// With signs of life, such as thinking, and nothing of an answer: no word
    /// and no piece of a tool call.
    pub without_words: Duration,
}

impl ModelLimits {
    /// A model on the internet (decisions 2437 and 2438).
    pub const ONLINE: Self = Self {
        first_sign: Duration::from_secs(30),
        silence: Duration::from_secs(30),
        without_words: Duration::from_secs(60),
    };

    /// A model on the household's own computer, which may have to load first
    /// (decision 2439).
    pub const OWN_COMPUTER: Self = Self {
        first_sign: Duration::from_secs(60),
        ..Self::ONLINE
    };
}

/// What the log says of a model that took too long.
pub(crate) fn took_too_long() -> PortError {
    PortError::timed_out("the model did not answer in time")
}

/// Keeps the time of one answer.
pub(crate) struct AnswerClock {
    limits: ModelLimits,
    /// When the first byte must be there.
    first_sign_by: Instant,
    /// When the next word must be there. None until the first sign of life,
    /// and after each piece of the answer until the next is waited for.
    words_by: Option<Instant>,
    heard: bool,
}

impl AnswerClock {
    /// The request goes out now.
    pub(crate) fn start(limits: ModelLimits) -> Self {
        Self {
            limits,
            first_sign_by: Instant::now() + limits.first_sign,
            words_by: None,
            heard: false,
        }
    }

    /// Until when the first sign of life is waited for.
    pub(crate) fn first_sign_by(&self) -> Instant {
        self.first_sign_by
    }

    /// Until when the next bytes are waited for, asked as the wait begins.
    pub(crate) fn wait_until(&mut self) -> Instant {
        if !self.heard {
            return self.first_sign_by;
        }
        let now = Instant::now();
        let words_by = *self
            .words_by
            .get_or_insert_with(|| now + self.limits.without_words);
        words_by.min(now + self.limits.silence)
    }

    /// Bytes came: a sign of life.
    pub(crate) fn heard(&mut self) {
        self.heard = true;
    }

    /// A piece of the answer is passed on. White space alone is no progress: a model can
    /// go on with empty lines for ever.
    pub(crate) fn passed_on(&mut self, event: &AiEvent) {
        let is_blank = match event {
            AiEvent::Text(piece) => piece.trim().is_empty(),
            AiEvent::ToolCallPiece {
                arguments_piece, ..
            } => arguments_piece.trim().is_empty(),
            AiEvent::ToolCall(_) | AiEvent::Done { .. } => false,
        };
        if !is_blank {
            self.words_by = None;
        }
    }
}
