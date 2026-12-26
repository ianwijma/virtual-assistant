//! Speaking the reply to a card's button. The reply is shown as it is written, and said once it
//! is complete, over the path that speaks notifications.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use heem_protocol::Envelope;
use heem_protocol::ids::{AssistantId, DeviceId, PersonId};
use heem_protocol::voice::{Speaker, VoiceText};
use heem_voice::stream::AnnouncementEnd;
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};
use tokio::time::Instant;

use super::ConnectionId;
use crate::bootstrap::AppState;
use crate::conversation::ReplySink;
use crate::notifications::SpokenNotice;

/// How long a reply waits while the device is busy, such as with the reply before it. Later
/// than this it would come out of the blue; it is on the screen.
const WAITS_AT_MOST: Duration = Duration::from_secs(60);

/// How often a waiting reply is tried again.
const TRY_EVERY: Duration = Duration::from_millis(250);

/// A reply to say.
pub(super) struct CardReply {
    /// The words.
    pub text: String,
    /// The assistant that gave it, whose voice says it.
    pub assistant: AssistantId,
    /// The device the button was pressed on.
    pub device: DeviceId,
    /// Set on a household device: the person who was recognised there. The reply is theirs, and
    /// is said only while they still are.
    pub recognised: Option<(ConnectionId, PersonId)>,
}

/// The replies of one connection, said one after another in the order they came. In memory:
/// a reply that is not said is still in the conversation.
pub(super) fn say_in_order(state: AppState) -> UnboundedSender<CardReply> {
    let (replies, mut waiting) = unbounded_channel::<CardReply>();
    tokio::spawn(async move {
        while let Some(reply) = waiting.recv().await {
            say(&state, reply).await;
        }
    });
    replies
}

async fn say(state: &AppState, reply: CardReply) {
    if reply.text.trim().is_empty() {
        return;
    }
    let too_late = Instant::now() + WAITS_AT_MOST;
    loop {
        let is_theirs = reply
            .recognised
            .as_ref()
            .is_none_or(|(connection, person)| {
                state
                    .voice
                    .recognised_person(&reply.device, *connection)
                    .as_ref()
                    == Some(person)
            });
        if !is_theirs {
            return;
        }
        let (notice, ended) = SpokenNotice::card_reply(
            reply.text.clone(),
            reply.assistant.clone(),
            reply.recognised.is_some(),
        );
        state.connections.speak_notification(&reply.device, notice);
        match ended.await {
            Ok(AnnouncementEnd::Busy) if Instant::now() < too_late => {
                tokio::time::sleep(TRY_EVERY).await;
            }
            _ => return,
        }
    }
}

/// Passes a turn on to the device, and keeps the assistant's words to say them.
pub(super) struct WordsKept {
    device: Arc<dyn ReplySink>,
    /// The line the last words were on, and all the words.
    said: Mutex<(u32, String)>,
}

impl WordsKept {
    pub(super) fn new(device: Arc<dyn ReplySink>) -> Self {
        Self {
            device,
            said: Mutex::default(),
        }
    }

    /// The assistant's words so far.
    pub(super) fn text(&self) -> String {
        self.said.lock().unwrap().1.clone()
    }
}

impl ReplySink for WordsKept {
    fn send(&self, envelope: Envelope) {
        if let Some(Ok(words)) = envelope.decode::<VoiceText>()
            && words.from == Speaker::Assistant
        {
            let mut said = self.said.lock().unwrap();
            if said.0 != words.line && !said.1.is_empty() {
                said.1.push(' ');
            }
            said.0 = words.line;
            said.1.push_str(&words.append);
        }
        self.device.send(envelope);
    }
}

#[cfg(test)]
mod tests {
    use heem_protocol::MessageId;

    use super::*;

    #[derive(Default)]
    struct Device(Mutex<usize>);

    impl ReplySink for Device {
        fn send(&self, _envelope: Envelope) {
            *self.0.lock().unwrap() += 1;
        }
    }

    #[test]
    fn only_the_assistants_words_are_kept_and_all_is_passed_on() {
        let device = Arc::new(Device::default());
        let kept = WordsKept::new(device.clone());
        for (line, from, append) in [
            (1, Speaker::Typed, "Yes"),
            (2, Speaker::Assistant, "One "),
            (2, Speaker::Assistant, "moment."),
            (4, Speaker::Assistant, "It is done."),
        ] {
            let words = VoiceText {
                line,
                from,
                append: append.to_string(),
                done: false,
                assistant: None,
            };
            kept.send(Envelope::new(MessageId(0), &words).unwrap());
        }
        assert_eq!(kept.text(), "One moment. It is done.");
        assert_eq!(*device.0.lock().unwrap(), 4);
    }
}
