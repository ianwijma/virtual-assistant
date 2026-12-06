use heem_core::ports::{PortError, Stream};

/// How an answer ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AnswerOutcome {
    /// The whole answer was spoken.
    Completed {
        /// The whole answer.
        answer_text: String,
    },
    /// The person spoke over it. Only the part that was heard.
    Interrupted {
        /// The whole clauses that were played before the stop.
        heard_text: String,
    },
}

/// What answers the person. The server joins it to the conversation.
#[async_trait::async_trait]
pub trait VoiceAssistant: Send + Sync {
    /// Start an answer. The result is the answer's text pieces. Dropping it
    /// cancels the answer.
    async fn answer(&self, request_text: String) -> Result<Stream<'static, String>, PortError>;

    /// The answer is over.
    async fn finish(&self, outcome: AnswerOutcome);
}
