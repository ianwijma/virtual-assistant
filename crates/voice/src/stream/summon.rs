/// Whether heard speech is meant for the assistant.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SummonVerdict {
    /// The speech is a request to the assistant.
    ForAssistant {
        /// What to ask the assistant: the heard text, without the wake phrase.
        request_text: String,
    },
    /// Overheard speech. The loop shows nothing and does not answer.
    NotForAssistant,
}

/// Asked before the loop shows any state for heard speech.
#[async_trait::async_trait]
pub trait SummonCheck: Send + Sync {
    /// Is this finished turn of speech for the assistant?
    async fn check(&self, heard_text: &str) -> SummonVerdict;

    /// The person said a stop word while the device spoke, and the loop cut
    /// the answer. Called before the assistant hears how the answer ended.
    async fn on_stop_word(&self) {}
}
