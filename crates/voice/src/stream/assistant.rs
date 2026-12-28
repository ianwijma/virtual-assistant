use heem_core::character::{TagLogContext, TagOffer};
use heem_core::ports::text_to_speech::Voice;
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
    /// No voice could speak it, not even the server's own: nothing was heard, and nobody
    /// spoke over it.
    NotSpoken,
}

/// The start of one answer: its text and who speaks it. Each answer carries
/// its own voice and tag offer, as each answer is given by one assistant.
pub struct AnswerStart {
    /// The answer's text pieces. Dropping it cancels the answer.
    pub pieces: Stream<'static, String>,
    /// The voice that speaks this answer.
    pub voice: Voice,
    /// The reply tags this answer's assistant may use, and who answers, for the
    /// log of a removed tag. `None` leaves both to whatever wraps the assistant.
    pub tag_offer: Option<(TagOffer, TagLogContext)>,
    /// The request's own id, when the answer can leave something that belongs
    /// to the request's timeline. It is put on that timeline.
    pub request_id: Option<String>,
}

/// How an announcement ended: something said without a request, such as a notification.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnnouncementEnd {
    /// It was spoken to the end.
    Spoken,
    /// A part was heard, then it was cut: "stop" was said, or the device stopped it.
    Cut,
    /// Nothing of it was heard: there was no sound, or the device played none.
    NotSpoken,
    /// The loop does something else. It may be asked again later.
    Busy,
}

/// What answers the person. The server joins it to the conversation.
#[async_trait::async_trait]
pub trait VoiceAssistant: Send + Sync {
    /// Start an answer.
    async fn answer(&self, request_text: String) -> Result<AnswerStart, PortError>;

    /// The id of the request whose `answer` just failed, when it had one by then. Its
    /// timeline gets it.
    fn take_unanswered_request(&self) -> Option<String> {
        None
    }

    /// The answer is over.
    async fn finish(&self, outcome: AnswerOutcome);

    /// Whether the answer or announcement of this request may still be said. Asked right
    /// before its sound goes out: a withdrawal can still be on its way to the loop then.
    fn may_be_said(&self, _request_id: &str) -> bool {
        true
    }

    /// The loop is free for the announcement it was asked for (`LoopInput::Announce`).
    /// `None` when it is no longer to be said.
    async fn start_announcement(&self) -> Option<AnswerStart> {
        None
    }

    /// The announcement is over, or could not start.
    async fn finish_announcement(&self, _end: AnnouncementEnd) {}
}
