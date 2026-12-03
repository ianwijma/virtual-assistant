//! A core that replays the recorded reference conversation.
//!
//! The page plays the device. Same rule as `createMockBridge` in
//! `packages/bridge/src/mock.ts`: when the page sends a message, find the next
//! recorded device step of that type, deliver the server steps before it and
//! after it (up to the next device step), and answer with the live id.

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard};

use heem_bridge::{Core, Ui};
use heem_protocol::health::Pong;
use heem_protocol::reference::Step;
use heem_protocol::session::Welcome;
use heem_protocol::signin::{CodeSent, Granted};
use heem_protocol::sync::{Events, PushResult};
use heem_protocol::voice::{VoiceState, VoiceText};
use heem_protocol::{Envelope, Message, MessageId};

/// The device messages the UI sends. Every other device step is done by the
/// core itself, so it is not replayed.
const UI_TYPES: [&str; 4] = [
    "signin.email",
    "signin.code",
    "signin.register",
    "voice.typed",
];

#[derive(Default)]
struct Position {
    /// Index of the next step to go over.
    cursor: usize,
    /// Recorded device id to the id the page really used.
    live_ids: HashMap<u32, MessageId>,
}

/// Replays the recorded conversation to the UI.
pub struct ReplayCore {
    steps: Vec<Step>,
    position: Mutex<Position>,
}

impl ReplayCore {
    /// A core that replays `steps`, without the device steps the UI never sends.
    pub fn new(steps: Vec<Step>) -> Self {
        let steps = steps
            .into_iter()
            .filter(|step| match step {
                Step::Device { envelope } => UI_TYPES.contains(&envelope.kind.as_str()),
                _ => true,
            })
            .collect();
        Self {
            steps,
            position: Mutex::default(),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Position> {
        self.position.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Go over one step that is not a device step.
    fn pass(&self, position: &mut Position, step: &Step, ui: &Ui) {
        match step {
            Step::Server { envelope } => {
                let re = envelope
                    .re
                    .and_then(|recorded| position.live_ids.get(&recorded.0).copied());
                deliver(ui, envelope, re);
            }
            Step::Reconnected => position.live_ids.clear(),
            Step::Device { .. } | Step::Disconnected => {}
        }
    }
}

#[async_trait::async_trait]
impl Core for ReplayCore {
    async fn handle(&self, envelope: Envelope, ui: &Ui) {
        let mut position = self.lock();
        let cursor = position.cursor;
        let Some(matched) = (cursor..self.steps.len()).find(|&i| {
            matches!(&self.steps[i], Step::Device { envelope: recorded } if recorded.kind == envelope.kind)
        }) else {
            return;
        };
        // Servers before the match go out as recorded.
        for step in &self.steps[cursor..matched] {
            self.pass(&mut position, step, ui);
        }
        if let Step::Device { envelope: recorded } = &self.steps[matched] {
            position.live_ids.insert(recorded.id.0, envelope.id);
        }
        // Servers after it, up to the next device step.
        let mut next = matched + 1;
        while next < self.steps.len() && !matches!(self.steps[next], Step::Device { .. }) {
            self.pass(&mut position, &self.steps[next], ui);
            next += 1;
        }
        position.cursor = next;
    }
}

/// Send the body of a recorded envelope as the typed message `M`.
fn deliver_as<M: Message>(ui: &Ui, envelope: &Envelope, re: Option<MessageId>) {
    let message: M = match serde_json::from_value(envelope.body.clone()) {
        Ok(message) => message,
        Err(error) => {
            eprintln!("replay: bad {} body: {error}", envelope.kind);
            return;
        }
    };
    let sent = match re {
        Some(re) => ui.reply(re, &message),
        None => ui.send(&message),
    };
    if let Err(error) = sent {
        eprintln!("replay: could not send {}: {error}", envelope.kind);
    }
}

/// Send a recorded server envelope, whatever its type.
fn deliver(ui: &Ui, envelope: &Envelope, re: Option<MessageId>) {
    match envelope.kind.as_str() {
        Welcome::TYPE => deliver_as::<Welcome>(ui, envelope, re),
        CodeSent::TYPE => deliver_as::<CodeSent>(ui, envelope, re),
        Granted::TYPE => deliver_as::<Granted>(ui, envelope, re),
        Events::TYPE => deliver_as::<Events>(ui, envelope, re),
        PushResult::TYPE => deliver_as::<PushResult>(ui, envelope, re),
        VoiceText::TYPE => deliver_as::<VoiceText>(ui, envelope, re),
        VoiceState::TYPE => deliver_as::<VoiceState>(ui, envelope, re),
        Pong::TYPE => deliver_as::<Pong>(ui, envelope, re),
        other => eprintln!("replay: skipped unknown message type {other}"),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use heem_bridge::Bridge;
    use heem_core::fakes::reference_conversation;

    use super::*;

    #[test]
    fn typed_messages_get_the_recorded_answers() {
        let run = futures::executor::block_on(reference_conversation()).unwrap();
        let bridge = Bridge::new(Arc::new(ReplayCore::new(run.steps)));
        let got = Arc::new(Mutex::new(Vec::<String>::new()));
        let sink = Arc::clone(&got);
        bridge.subscribe(move |text| sink.lock().unwrap().push(text.to_owned()));

        let email = r#"{"type":"signin.email","id":41,"body":{"email":"alex@example.com"}}"#;
        futures::executor::block_on(bridge.send(email)).unwrap();
        let sent: Vec<Envelope> = got
            .lock()
            .unwrap()
            .iter()
            .map(|text| Envelope::from_json(text).unwrap())
            .collect();
        let code_sent = sent.iter().find(|e| e.is::<CodeSent>()).expect("code_sent");
        assert_eq!(code_sent.re, Some(MessageId(41)));

        let typed = r#"{"type":"voice.typed","id":42,"body":{"assistant":"assistant-1","text":"Add eggs to the shopping list"}}"#;
        futures::executor::block_on(bridge.send(typed)).unwrap();
        let texts = got.lock().unwrap();
        assert!(
            texts.iter().any(
                |text| text.contains("voice.text") && text.contains(r#""append":" Shopping.""#)
            )
        );
    }
}
