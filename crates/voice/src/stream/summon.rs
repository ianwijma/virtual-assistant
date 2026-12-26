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

    /// The same for speech that was kept while the assistant thought. It can be anybody's,
    /// so it does not speak for the person of the request before it.
    async fn check_kept(&self, heard_text: &str, utterance: &[AudioFrame]) -> SummonVerdict {
        self.check(heard_text, utterance).await
    }

    /// How many of the first of these kept turns were said by one known speaker, and so are
    /// one request. At least 1.
    async fn kept_turns_together(&self, turns: &[&[AudioFrame]]) -> usize {
        turns.len()
    }

    /// The answer is about to end, and the person said more while it was thought about:
    /// that is the next request, as when they talk over the answer. Called before the
    /// assistant hears how the answer ended.
    async fn on_next_words_waiting(&self) {}

    /// The push-to-talk key went down. An answer in progress goes on. False: the press is
    /// not taken (a call is on, or the session is closed). Here and in the two below the
    /// check does not tell the device: the loop does, in order with the speech.
    async fn on_push_to_talk_pressed(&self) -> bool {
        true
    }

    /// The device now listens for the held key: words were heard over an answer, an answer
    /// ended by itself during the hold, or the held request is about to be checked. It may
    /// be called more than once. `cut_answer_ends_later`: a cut answer's `finish` is still
    /// to come.
    async fn on_push_to_talk_listening(&self, _cut_answer_ends_later: bool) {}

    /// The hold is over: no request came of it, or its request was checked.
    async fn on_push_to_talk_ended(&self, _cancelled: bool) {}
}
