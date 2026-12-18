use heem_protocol::audio::AudioFrame;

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
    /// Is this finished turn of speech for the assistant? `utterance` is the
    /// audio of the turn, for the check to tell who spoke.
    async fn check(&self, heard_text: &str, utterance: &[AudioFrame]) -> SummonVerdict;

    /// The person said a stop word while the device spoke, and the loop cut
    /// the answer. Called before the assistant hears how the answer ended.
    async fn on_stop_word(&self) {}

    /// The recogniser heard speech start in a turn that the loop listens to.
    async fn on_speech_started(&self) {}

    /// A turn ended with no words, so no `check` follows.
    async fn on_turn_without_words(&self) {}
}
