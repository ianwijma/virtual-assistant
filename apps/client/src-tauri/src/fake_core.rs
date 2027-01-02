//! A fake core that answers like the real server, by rules.
//!
//! It takes only the credential and the assistant's first reply from the
//! reference conversation. Everything else follows the rules of the real
//! server's session (`apps/server/src/connection/session.rs`): the right
//! code is `123456`, the fifth wrong try is `too_many_tries`, a household
//! device waits for an admin that does not exist.

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard};

use heem_bridge::{Core, Ui};
use heem_core::ports::PortError;
use heem_protocol::assistants::{AssignedAssistant, AssistantsAssigned};
use heem_protocol::ids::AssistantId;
use heem_protocol::reference::Step;
use heem_protocol::signin::{
    AskToJoin, CodeSent, DeviceKind, Granted, Refused, RefusedReason, SignInAccepted, SignInCode,
    SignInEmail, WaitingForApproval,
};
use heem_protocol::voice::{DeviceState, Speaker, Typed, VoiceState, VoiceText};
use heem_protocol::{Envelope, Message};

/// The one code the reference conversation recorded.
const REFERENCE_CODE: &str = "123456";
/// The wrong try that is answered with `too_many_tries`, and every one after.
const MOST_WRONG_TRIES: u32 = 5;

/// One step of the recorded assistant reply.
enum ReplyStep {
    State(VoiceState),
    Text(VoiceText),
}

#[derive(Default)]
struct Attempt {
    wrong_tries: u32,
    confirmed: bool,
}

#[derive(Default)]
struct Conversation {
    /// Sign-in attempts, by email address.
    attempts: HashMap<String, Attempt>,
    /// The last line number given out.
    last_line: u32,
    /// The recorded reply has been played.
    replied: bool,
}

/// Answers the UI by rules.
pub struct FakeCore {
    granted: Granted,
    /// The recorded reply, with its recorded line numbers.
    reply: Vec<ReplyStep>,
    state: Mutex<Conversation>,
}

impl FakeCore {
    /// A core that takes its credential and first reply from `steps`.
    pub fn new(steps: Vec<Step>) -> Self {
        let mut granted = None;
        let mut reply = Vec::new();
        let mut after_typed = false;
        for step in steps {
            match step {
                Step::Device { envelope } if envelope.is::<Typed>() => after_typed = true,
                Step::Server { envelope } => {
                    if let Some(Ok(message)) = envelope.decode::<Granted>() {
                        granted.get_or_insert(message);
                    } else if after_typed {
                        if let Some(Ok(state)) = envelope.decode::<VoiceState>() {
                            reply.push(ReplyStep::State(state));
                        } else if let Some(Ok(text)) = envelope.decode::<VoiceText>()
                            && text.from == Speaker::Assistant
                        {
                            reply.push(ReplyStep::Text(text));
                        }
                    }
                }
                _ => {}
            }
        }
        Self {
            granted: granted.expect("the reference conversation has a granted message"),
            reply,
            state: Mutex::default(),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Conversation> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn email(&self, envelope: &Envelope, email: &SignInEmail, ui: &Ui) {
        let mut conversation = self.lock();
        // A new email attempt clears any earlier confirmation, as the real server does.
        conversation.attempts.clear();
        conversation
            .attempts
            .insert(email.email.clone(), Attempt::default());
        drop(conversation);
        answer(ui, envelope, &CodeSent {});
    }

    fn code(&self, envelope: &Envelope, code: &SignInCode, ui: &Ui) {
        let mut conversation = self.lock();
        let attempt = conversation.attempts.entry(code.email.clone()).or_default();
        let locked = attempt.wrong_tries >= MOST_WRONG_TRIES;
        if code.code == REFERENCE_CODE && !locked {
            attempt.confirmed = true;
            drop(conversation);
            answer(ui, envelope, &SignInAccepted {});
            return;
        }
        attempt.wrong_tries += 1;
        let reason = if attempt.wrong_tries >= MOST_WRONG_TRIES {
            RefusedReason::TooManyTries
        } else {
            RefusedReason::Wrong
        };
        drop(conversation);
        answer(ui, envelope, &Refused { reason });
    }

    fn register(&self, envelope: &Envelope, kind: DeviceKind, ui: &Ui) {
        let confirmed = self.lock().attempts.values().any(|a| a.confirmed);
        if kind == DeviceKind::Household {
            // The fake has no admin, so no request is ever approved.
            let reason = RefusedReason::NotApproved;
            answer(ui, envelope, &Refused { reason });
        } else if !confirmed {
            let reason = RefusedReason::Wrong;
            answer(ui, envelope, &Refused { reason });
        } else {
            answer(ui, envelope, &self.granted);
            // The real server names the device's assistants right after the grant.
            send(
                ui,
                &AssistantsAssigned {
                    assistants: vec![AssignedAssistant {
                        assistant: AssistantId("assistant-1".to_owned()),
                        name: "Heem".to_owned(),
                        wake_phrases: Vec::new(),
                    }],
                },
            );
        }
    }

    /// The stand-in room list, for development builds only.
    #[cfg(debug_assertions)]
    fn rooms(&self, envelope: &Envelope, ui: &Ui) {
        use heem_protocol::rooms::{ListedRoom, RoomId, RoomsListed};

        let rooms = [
            ("living-room", "Living room"),
            ("kitchen", "Kitchen"),
            ("study", "Study"),
        ]
        .into_iter()
        .map(|(room, room_name)| ListedRoom {
            room: RoomId(room.to_owned()),
            room_name: room_name.to_owned(),
        })
        .collect();
        answer(ui, envelope, &RoomsListed { rooms });
    }

    fn typed(&self, typed: &Typed, ui: &Ui) {
        let mut conversation = self.lock();
        conversation.last_line += 1;
        let typed_line = conversation.last_line;
        let first_turn = !conversation.replied;
        conversation.replied = true;
        // Recorded assistant line number to the live one, in order of first use.
        let mut lines: HashMap<u32, u32> = HashMap::new();
        let mut steps: Vec<ReplyStep> = Vec::new();
        if first_turn {
            for step in &self.reply {
                steps.push(match step {
                    ReplyStep::State(state) => ReplyStep::State(state.clone()),
                    ReplyStep::Text(text) => {
                        let next = conversation.last_line + 1;
                        let line = *lines.entry(text.line).or_insert(next);
                        conversation.last_line = conversation.last_line.max(line);
                        ReplyStep::Text(VoiceText {
                            line,
                            ..text.clone()
                        })
                    }
                });
            }
        } else {
            for state in [DeviceState::Thinking, DeviceState::Idle] {
                steps.push(ReplyStep::State(VoiceState {
                    state,
                    muted: false,
                    notification_arrived: false,
                }));
            }
        }
        drop(conversation);

        send(
            ui,
            &VoiceText {
                line: typed_line,
                from: Speaker::Typed,
                append: typed.text.clone(),
                done: true,
                assistant: None,
            },
        );
        for step in steps {
            match step {
                ReplyStep::State(state) => send(ui, &state),
                ReplyStep::Text(text) => send(ui, &text),
            }
        }
    }
}

#[async_trait::async_trait]
impl Core for FakeCore {
    async fn handle(&self, envelope: Envelope, ui: &Ui) -> Result<(), PortError> {
        #[cfg(debug_assertions)]
        if envelope.is::<heem_protocol::rooms::ListRooms>() {
            self.rooms(&envelope, ui);
            return Ok(());
        }
        if let Some(Ok(email)) = envelope.decode::<SignInEmail>() {
            self.email(&envelope, &email, ui);
        } else if let Some(Ok(code)) = envelope.decode::<SignInCode>() {
            self.code(&envelope, &code, ui);
        } else if envelope.is::<AskToJoin>() {
            // The fake has no admin, so the device stays waiting.
            answer(
                ui,
                &envelope,
                &WaitingForApproval {
                    waiting_token: "token".into(),
                    match_number: 42,
                },
            );
        } else if envelope.kind == "signin.register" {
            // Only the kind of a registration matters to the fake.
            if let Ok(kind) = serde_json::from_value(envelope.body["kind"].clone()) {
                self.register(&envelope, kind, ui);
            }
        } else if let Some(Ok(typed)) = envelope.decode::<Typed>() {
            self.typed(&typed, ui);
        }
        Ok(())
    }
}

/// Send `message` to the UI as the answer to `envelope`.
fn answer<M: Message>(ui: &Ui, envelope: &Envelope, message: &M) {
    if let Err(error) = ui.reply(envelope.id, message) {
        eprintln!("fake core: could not send {}: {error}", M::TYPE);
    }
}

/// Send `message` to the UI, answering nothing.
fn send<M: Message>(ui: &Ui, message: &M) {
    if let Err(error) = ui.send(message) {
        eprintln!("fake core: could not send {}: {error}", M::TYPE);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use heem_bridge::Bridge;
    use heem_core::fakes::reference_conversation;
    use heem_protocol::MessageId;

    use super::*;

    fn bridge() -> (Bridge, Arc<Mutex<Vec<Envelope>>>) {
        let run = futures::executor::block_on(reference_conversation()).unwrap();
        let bridge = Bridge::new(Arc::new(FakeCore::new(run.steps)));
        let got = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&got);
        bridge.subscribe(move |text| {
            sink.lock()
                .unwrap()
                .push(Envelope::from_json(text).unwrap())
        });
        (bridge, got)
    }

    /// Send one message and give back what the core answered.
    fn say(
        bridge: &Bridge,
        got: &Mutex<Vec<Envelope>>,
        id: u32,
        kind: &str,
        body: &str,
    ) -> Vec<Envelope> {
        let text = format!(r#"{{"type":"{kind}","id":{id},"body":{body}}}"#);
        futures::executor::block_on(bridge.send(&text)).unwrap();
        std::mem::take(&mut *got.lock().unwrap())
    }

    const EMAIL: &str = r#"{"email":"alex@example.com"}"#;
    const REGISTER_PERSONAL: &str = r#"{"kind":"personal","name":"Desk"}"#;
    const REGISTER_HOUSEHOLD: &str = r#"{"kind":"household","name":"Hall"}"#;

    #[test]
    fn a_wrong_code_is_refused() {
        let (bridge, got) = bridge();
        say(&bridge, &got, 1, "signin.email", EMAIL);
        let sent = say(
            &bridge,
            &got,
            2,
            "signin.code",
            r#"{"email":"alex@example.com","code":"111111"}"#,
        );
        assert_eq!(sent.len(), 1);
        assert!(sent[0].is::<Refused>());
        assert_eq!(sent[0].re, Some(MessageId(2)));
        assert_eq!(sent[0].body["reason"], "wrong");
    }

    #[test]
    fn a_household_device_waits_and_is_never_granted() {
        let (bridge, got) = bridge();
        let asks = r#"{"form":"desktop","capabilities":{}}"#;
        let sent = say(&bridge, &got, 1, "signin.ask_to_join", asks);
        assert_eq!(sent.len(), 1);
        assert!(sent[0].is::<WaitingForApproval>());
        let sent = say(&bridge, &got, 2, "signin.register", REGISTER_HOUSEHOLD);
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0].body["reason"], "not_approved");
    }

    #[test]
    fn a_second_email_gets_a_code_sent_again() {
        let (bridge, got) = bridge();
        for id in [1, 2] {
            let sent = say(&bridge, &got, id, "signin.email", EMAIL);
            assert!(sent[0].is::<CodeSent>());
            assert_eq!(sent[0].re, Some(MessageId(id)));
        }
    }

    #[test]
    fn a_new_email_clears_the_earlier_confirmation() {
        let (bridge, got) = bridge();
        say(&bridge, &got, 1, "signin.email", EMAIL);
        say(
            &bridge,
            &got,
            2,
            "signin.code",
            r#"{"email":"alex@example.com","code":"123456"}"#,
        );
        say(
            &bridge,
            &got,
            3,
            "signin.email",
            r#"{"email":"sam@example.com"}"#,
        );
        let sent = say(&bridge, &got, 4, "signin.register", REGISTER_PERSONAL);
        assert_eq!(sent.len(), 1);
        assert!(sent[0].is::<Refused>());
    }

    #[test]
    fn typed_text_is_echoed_as_typed() {
        let (bridge, got) = bridge();
        let sent = say(
            &bridge,
            &got,
            1,
            "voice.typed",
            r#"{"assistant":"assistant-1","text":"Hello"}"#,
        );
        assert!(sent[0].is::<VoiceText>());
        assert_eq!(sent[0].body["append"], "Hello");
        assert_eq!(sent[0].body["from"], "typed");
    }

    #[test]
    fn a_second_typed_text_gets_the_echo_and_idle() {
        let (bridge, got) = bridge();
        say(
            &bridge,
            &got,
            1,
            "voice.typed",
            r#"{"assistant":"assistant-1","text":"Hello"}"#,
        );
        let sent = say(
            &bridge,
            &got,
            2,
            "voice.typed",
            r#"{"assistant":"assistant-1","text":"Again"}"#,
        );
        assert_eq!(sent[0].body["append"], "Again");
        assert_eq!(sent.last().unwrap().body["state"], "idle");
    }
}
