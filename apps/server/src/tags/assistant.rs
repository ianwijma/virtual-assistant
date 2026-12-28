//! The assistant's answer, with the tags cut out.

use std::sync::{Arc, Mutex};

use futures::StreamExt;
use heem_core::character::{StrippedPiece, TagLogContext, TagOffer, TagStripper};
use heem_core::ports::{PortError, Stream, boxed};
use heem_protocol::character::TagMoment;
use heem_voice::stream::{AnnouncementEnd, AnswerOutcome, AnswerStart, VoiceAssistant};

use super::ledger::AnswerTags;
use super::sink::TagSink;

/// How many bytes of `text` the heard text covers, ignoring whitespace: the voice loop joins
/// the heard clauses with spaces, while the answer may have newlines between them.
/// Clauses without sound (`silent`, byte ranges) were never heard, so they are skipped.
fn heard_length(text: &str, heard: &str, silent: &[std::ops::Range<usize>]) -> Option<usize> {
    let mut wanted = heard.chars().filter(|c| !c.is_whitespace()).peekable();
    let mut length = 0;
    for (index, c) in text.char_indices() {
        if wanted.peek().is_none() {
            break;
        }
        if c.is_whitespace() || silent.iter().any(|range| range.contains(&index)) {
            continue;
        }
        if wanted.next() != Some(c) {
            return None;
        }
        length = index + c.len_utf8();
    }
    if wanted.peek().is_some() {
        return None;
    }
    // Everything was heard: the whole text counts, with the tags at its end. What is left
    // may be white space or clauses without sound.
    if text[length..].char_indices().all(|(index, c)| {
        c.is_whitespace() || silent.iter().any(|range| range.contains(&(length + index)))
    }) {
        return Some(text.len());
    }
    Some(length)
}

/// What the stream of pieces carries along.
struct Cutting {
    /// The assistant's own pieces.
    pieces: Stream<'static, String>,
    /// Cuts the tags out.
    stripper: TagStripper,
    /// The tags of this answer.
    ledger: Arc<Mutex<AnswerTags>>,
    /// What is on offer.
    offer: Arc<TagOffer>,
    /// The device.
    sink: Arc<TagSink>,
    /// Who answers, for the log.
    context: TagLogContext,
    /// The end of the pieces has been handled.
    ended: bool,
}

impl Cutting {
    /// Check the tags of a step and keep the good ones. Gives the text to forward.
    fn take(&mut self, step: StrippedPiece) -> String {
        let mut ledger = self.ledger.lock().unwrap();
        for placed in step.tags {
            match self.offer.check(&placed.tag) {
                Ok(offered) => ledger.keep(placed, offered),
                Err(refusal) => tracing::warn!(
                    tag = %placed.tag.name,
                    value = ?placed.tag.value,
                    reason = ?refusal,
                    assistant = %self.context.assistant,
                    figure = ?self.context.figure,
                    model = %self.context.model,
                    "a tag in the reply was removed"
                ),
            }
        }
        ledger.push_text(&step.text);
        step.text
    }

    /// The pieces are over: the held text is settled, and `listen` and `end` go to the device.
    fn end(&mut self) -> String {
        let last = self.stripper.finish();
        let text = self.take(last);
        let tags = self.ledger.lock().unwrap().take_listen_and_end();
        for tag in tags {
            self.sink.send_tag(&tag.placed.tag, TagMoment::AfterAnswer);
        }
        text
    }
}

/// Wraps the voice assistant: its answer goes on without tags, and the tags go to the ledger.
pub struct TaggedAssistant {
    /// The assistant that answers.
    inner: Arc<dyn VoiceAssistant>,
    /// The tags of the answer being given.
    ledger: Arc<Mutex<AnswerTags>>,
    /// What is on offer.
    offer: Arc<TagOffer>,
    /// The device.
    sink: Arc<TagSink>,
    /// Who answers, for the log.
    context: TagLogContext,
}

impl TaggedAssistant {
    /// Wrap an assistant.
    pub fn new(
        inner: Arc<dyn VoiceAssistant>,
        ledger: Arc<Mutex<AnswerTags>>,
        offer: Arc<TagOffer>,
        sink: Arc<TagSink>,
        context: TagLogContext,
    ) -> Self {
        Self {
            inner,
            ledger,
            offer,
            sink,
            context,
        }
    }
}

#[async_trait::async_trait]
impl VoiceAssistant for TaggedAssistant {
    fn take_unanswered_request(&self) -> Option<String> {
        self.inner.take_unanswered_request()
    }

    async fn answer(&self, request_text: String) -> Result<AnswerStart, PortError> {
        let start = self.inner.answer(request_text).await?;
        self.ledger.lock().unwrap().reset();
        // The answer's own offer and assistant, or the session's when it brings none.
        let (offer, context) = match start.tag_offer {
            Some((offer, context)) => (Arc::new(offer), context),
            None => (self.offer.clone(), self.context.clone()),
        };
        let cutting = Cutting {
            pieces: start.pieces,
            stripper: TagStripper::new(),
            ledger: self.ledger.clone(),
            offer,
            sink: self.sink.clone(),
            context,
            ended: false,
        };
        Ok(AnswerStart {
            pieces: boxed(futures::stream::unfold(cutting, |mut cutting| async move {
                loop {
                    if cutting.ended {
                        return None;
                    }
                    let text = match cutting.pieces.next().await {
                        Some(piece) => {
                            let step = cutting.stripper.push(&piece);
                            cutting.take(step)
                        }
                        None => {
                            cutting.ended = true;
                            cutting.end()
                        }
                    };
                    if !text.is_empty() {
                        return Some((text, cutting));
                    }
                }
            })),
            voice: start.voice,
            tag_offer: None,
            request_id: start.request_id,
        })
    }

    fn may_be_said(&self, request_id: &str) -> bool {
        self.inner.may_be_said(request_id)
    }

    async fn finish(&self, outcome: AnswerOutcome) {
        // The model's history keeps the tags of the clauses that were heard, and drops
        // those of clauses that were not played.
        let outcome = match outcome {
            AnswerOutcome::NotSpoken => AnswerOutcome::NotSpoken,
            AnswerOutcome::Completed { answer_text } => {
                let ledger = self.ledger.lock().unwrap();
                // Clauses without sound are missing from `answer_text`, so match as the
                // interrupted case does.
                if let Some(length) =
                    heard_length(ledger.text(), &answer_text, &ledger.silent_ranges())
                {
                    AnswerOutcome::Completed {
                        answer_text: ledger.text_with_tags_up_to(length, true),
                    }
                } else {
                    AnswerOutcome::Completed { answer_text }
                }
            }
            AnswerOutcome::Interrupted { heard_text } => {
                let ledger = self.ledger.lock().unwrap();
                if let Some(length) =
                    heard_length(ledger.text(), &heard_text, &ledger.silent_ranges())
                {
                    AnswerOutcome::Interrupted {
                        heard_text: ledger.text_with_tags_up_to(length, false),
                    }
                } else {
                    AnswerOutcome::Interrupted { heard_text }
                }
            }
        };
        self.inner.finish(outcome).await;
    }

    async fn start_announcement(&self) -> Option<AnswerStart> {
        let start = self.inner.start_announcement().await?;
        // Its text has no tags: a tag in it would come from what somebody sent.
        self.ledger.lock().unwrap().reset();
        let ledger = self.ledger.clone();
        Some(AnswerStart {
            pieces: boxed(start.pieces.inspect(move |piece| {
                ledger.lock().unwrap().push_text(piece);
            })),
            ..start
        })
    }

    async fn finish_announcement(&self, end: AnnouncementEnd) {
        self.inner.finish_announcement(end).await;
    }
}

#[cfg(test)]
mod heard_length_tests {
    use super::heard_length;

    #[test]
    fn heard_text_matches_without_regard_to_whitespace() {
        assert_eq!(heard_length("One.\nTwo. Three.", "One. Two.", &[]), Some(9));
        assert_eq!(heard_length("One. Two. ", "One. Two.", &[]), Some(10));
        assert_eq!(heard_length("One.", "Other.", &[]), None);
        // The first "Ready." had no sound: the heard one is the second.
        let silent_first = 0..6;
        assert_eq!(
            heard_length("Ready. Ready.", "Ready.", &[silent_first]),
            Some(13)
        );
    }
}
