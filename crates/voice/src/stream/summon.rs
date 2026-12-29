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

/// Where speech came from, noted when it began. Speech of a held push-to-talk key is not
/// among it: what was said before the press ends at the press and is kept apart.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SpeechOrigin {
    /// The number of the call it was said in.
    pub call: Option<u64>,
    /// How many voices the device had refused before it.
    pub refusals_before: u64,
    /// It was said after "Can you say that again?": its voice is always matched.
    pub second_try: bool,
}

/// Speech that was kept: its own frames, for the voice match, and where it came from.
#[derive(Clone, Copy, Debug)]
pub struct KeptSpeech<'a> {
    /// The frames.
    pub frames: &'a [AudioFrame],
    /// Where it came from.
    pub origin: SpeechOrigin,
}

/// Asked before the loop shows any state for heard speech.
#[async_trait::async_trait]
pub trait SummonCheck: Send + Sync {
    /// Is this finished turn of speech for the assistant? `utterance` is the
    /// audio of the turn, for the check to tell who spoke.
    async fn check(&self, heard_text: &str, utterance: &[AudioFrame]) -> SummonVerdict;

    /// Speech that begins now is said to an assistant, without the wake word: a request is
    /// awaited, or a conversation goes on. Only then may its sound go to a cloud company
    /// before `check` has judged it.
    fn is_spoken_to(&self) -> bool {
        false
    }

    /// After `check` said that speech is for the assistant: whether it is answered, and not
    /// refused. The sound of a refused voice goes to no cloud company.
    fn is_answered(&self) -> bool {
        true
    }

    /// The request in another text of the same speech: without the wake phrase, when the
    /// speech was called with it.
    fn request_in(&self, heard_text: &str) -> String {
        heard_text.to_owned()
    }

    /// The person said a stop word while the device spoke, and the loop cut
    /// the answer. Called before the assistant hears how the answer ended.
    async fn on_stop_word(&self) {}

    /// The recogniser heard speech start in a turn that the loop listens to.
    async fn on_speech_started(&self) {}

    /// A turn ended with no words, so no `check` follows.
    async fn on_turn_without_words(&self) {}

    /// Where speech that begins now comes from. The loop keeps it with the speech.
    fn speech_origin(&self) -> SpeechOrigin {
        SpeechOrigin::default()
    }

    /// The same as `check` for speech that was just said, with where it came from: a call can
    /// have begun since.
    async fn check_said(&self, heard_text: &str, speech: KeptSpeech<'_>) -> SummonVerdict {
        self.check(heard_text, speech.frames).await
    }

    /// The same as `check` for speech that was kept. Its rights follow from its own origin
    /// and its own frames, never from the request before it or from what happened since.
    async fn check_kept(&self, heard_text: &str, speech: KeptSpeech<'_>) -> SummonVerdict {
        self.check(heard_text, speech.frames).await
    }

    /// Which of these kept turns stay after this "stop": those of known people other than the
    /// one who said it. With a voice nobody recognises, those of all known people.
    async fn kept_after_stop(&self, _stop: KeptSpeech<'_>, turns: &[KeptSpeech<'_>]) -> Vec<bool> {
        vec![false; turns.len()]
    }

    /// How many of the first of these kept turns were said by one known speaker, and so are
    /// one request. At least 1.
    async fn kept_turns_together(&self, turns: &[KeptSpeech<'_>]) -> usize {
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
