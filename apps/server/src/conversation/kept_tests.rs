//! A person's kept conversations, at the conversations' own interface.

use std::sync::Arc;

use heem_core::ports::ai::ChatRole;
use heem_core::ports::permission::Actor;
use heem_protocol::conversations::{ChosenConversation, ConversationEntered, ConversationPlace};
use heem_protocol::ids::{ConversationId, DeviceId, PersonId};
use heem_protocol::permission::PermissionDenied;
use heem_protocol::voice::{Closed, Speaker, Typed, VoiceText};

use super::store::NewEntry;
use super::tests::{Collect, MemorySetup, guest_origin, memory_setup, person_origin};
use super::{NO_SUCH_CONVERSATION, TurnOrigin, turn};
use crate::assistants::NewAssistant;

fn person() -> PersonId {
    PersonId("person-1".to_string())
}

/// The person at a device of their own.
fn own_device() -> Actor {
    person_origin().actor
}

fn kept(conversation: &str) -> ChosenConversation {
    ChosenConversation::Kept {
        conversation_id: ConversationId(conversation.to_string()),
    }
}

/// Type into a chosen conversation. Gives the one that was entered, and what was sent.
async fn type_into(setup: &MemorySetup, chosen: ChosenConversation) -> (String, Arc<Collect>) {
    let (entered, sink) = type_from(setup, person_origin(), Some(chosen)).await;
    (entered.expect("the device is told the conversation"), sink)
}

/// Type at a device. Gives the conversation it was told, and what was sent.
async fn type_from(
    setup: &MemorySetup,
    origin: TurnOrigin,
    conversation: Option<ChosenConversation>,
) -> (Option<String>, Arc<Collect>) {
    let sink = Arc::new(Collect::default());
    let typed = Typed {
        assistant: setup.assistant.id.clone(),
        text: "And now?".to_string(),
        about_email: None,
        conversation,
    };
    setup.conversations.typed(origin, typed, sink.clone()).await;
    let entered = sink
        .0
        .lock()
        .unwrap()
        .iter()
        .find_map(|envelope| envelope.decode::<ConversationEntered>()?.ok());
    (entered.map(|entered| entered.conversation_id.0), sink)
}

/// Whether the device was told that the conversation it shows is over.
fn closed(sink: &Collect) -> bool {
    let sent = sink.0.lock().unwrap();
    sent.iter().any(|one| one.decode::<Closed>().is_some())
}

#[tokio::test]
async fn words_go_on_in_an_old_conversation_or_start_a_new_one() {
    let setup = memory_setup();
    let first = setup.type_a_message(person_origin()).await;
    // A new one, though the first still goes on.
    let (second, sink) = type_into(&setup, ChosenConversation::New).await;
    assert_ne!(first, second);
    // Its lines start at 1: the device lets go of the ones it shows.
    assert!(closed(&sink));

    // Long after the first stopped and was ended.
    setup.conversations.store.end(&first).unwrap();
    setup.clock.advance(1_000_000);
    let (entered, sink) = type_into(&setup, kept(&first)).await;
    assert_eq!(entered, first);
    assert!(closed(&sink));
    let first_line = sink
        .0
        .lock()
        .unwrap()
        .iter()
        .find_map(|envelope| envelope.decode::<VoiceText>()?.ok())
        .unwrap();
    assert_eq!((first_line.line, first_line.from), (3, Speaker::Typed));
    // It goes on: the next words need no choice, and it is not closed again.
    assert_eq!(setup.type_a_message(person_origin()).await, first);
    let (_, sink) = type_into(&setup, kept(&first)).await;
    assert!(!closed(&sink));
}

#[tokio::test]
async fn a_person_gets_their_own_conversations_and_nobody_elses() {
    let setup = memory_setup();
    let own = setup.type_a_message(person_origin()).await;
    let guests = setup.type_a_message(guest_origin()).await;
    let conversations = &setup.conversations;
    let page = conversations.kept_page(&own_device(), None).unwrap();
    let listed: Vec<&str> = page
        .conversations
        .iter()
        .map(|one| one.conversation_id.0.as_str())
        .collect();
    assert_eq!(listed, [own.as_str()]);
    assert_eq!(page.conversations[0].first_words.as_deref(), Some("Hi"));

    let other = PersonId("person-2".to_string());
    let as_other = Actor {
        person: Some(other.clone()),
        ..own_device()
    };
    for nobody in [&as_other, &guest_origin().actor] {
        let page = conversations.kept_page(nobody, None).unwrap();
        assert!(page.conversations.is_empty());
    }
    let lines = |who: &PersonId, which: &str| {
        conversations
            .kept_lines(who, &ConversationId(which.to_string()), None)
            .unwrap()
    };
    assert!(lines(&person(), &own).is_some());
    assert!(lines(&other, &own).is_none());
    assert!(lines(&person(), &guests).is_none());
    assert!(lines(&person(), "no-such-conversation").is_none());

    let assistant = &setup.assistant.id;
    let why_not = |who: &Actor, which: &str| {
        conversations
            .why_not_into(who, assistant, &kept(which))
            .unwrap()
    };
    assert_eq!(why_not(&own_device(), &own), None);
    let missing = Some(NO_SUCH_CONVERSATION);
    assert_eq!(why_not(&as_other, &own), missing);
    // The guests' conversation is nobody's to go on in, a guest's neither.
    assert_eq!(why_not(&guest_origin().actor, &guests), missing);

    // Its assistant is gone: it can be read, and that is said. The last assistant
    // cannot be removed, so there is another one.
    assert!(page.conversations[0].can_go_on);
    let another = NewAssistant::default_household("Another", "scripted", "test-model");
    conversations.assistants.create(another).unwrap();
    conversations.assistants.remove(assistant).unwrap();
    let page = conversations.kept_page(&own_device(), None).unwrap();
    assert!(!page.conversations[0].can_go_on);
    assert!(lines(&person(), &own).is_some());
    let reason = why_not(&own_device(), &own).unwrap();
    assert!(reason.contains("only be read"), "{reason}");
}

#[tokio::test]
async fn words_for_an_assistant_that_went_away_meanwhile_are_denied() {
    let setup = memory_setup();
    let own = setup.type_a_message(person_origin()).await;
    let assistants = &setup.conversations.assistants;
    let another = NewAssistant::default_household("Another", "scripted", "test-model");
    assistants.create(another).unwrap();
    assistants.remove(&setup.assistant.id).unwrap();
    // A new conversation is chosen long before its first words, and a queued turn is
    // checked only when it runs.
    for chosen in [ChosenConversation::New, kept(&own)] {
        let why_not = setup
            .conversations
            .why_not_into(&own_device(), &setup.assistant.id, &chosen);
        assert!(why_not.unwrap().is_some());
        let (entered, sink) = type_from(&setup, person_origin(), Some(chosen)).await;
        assert_eq!(entered, None);
        let sent = sink.0.lock().unwrap();
        assert!(sent.iter().any(|one| one.is::<PermissionDenied>()));
        // No line: the words go back into the bar of the person.
        assert!(!sent.iter().any(|one| one.is::<VoiceText>()));
    }
}

#[tokio::test]
async fn words_without_a_choice_stay_in_the_conversation_the_device_shows() {
    let setup = memory_setup();
    let shown = setup.type_a_message(person_origin()).await;
    // The same person starts a newer one at their other device.
    let mut elsewhere = person_origin();
    elsewhere.actor.device = DeviceId("device-2".to_string());
    setup.clock.advance(1_000);
    let (newer, _) = type_from(&setup, elsewhere, Some(ChosenConversation::New)).await;
    let newer = newer.expect("the device is told");
    assert_ne!(shown, newer);

    setup.clock.advance(1_000);
    let (told, sink) = type_from(&setup, person_origin(), None).await;
    assert_eq!(told, None);
    assert!(!closed(&sink));
    let latest = setup.latest(Some(person()));
    assert_eq!(latest, shown);

    // The one it shows is over: the words go into the newest, and it is told.
    setup.conversations.store.end(&shown).unwrap();
    let (told, sink) = type_from(&setup, person_origin(), None).await;
    assert_eq!(told, Some(newer));
    assert!(closed(&sink));
}

#[tokio::test]
async fn spoken_words_come_back_as_heard_and_a_cut_answer_keeps_its_words() {
    let setup = memory_setup();
    let conversation = setup.say(person_origin()).await;
    let store = &setup.conversations.store;
    let entry = |role, words: &str| turn::entry(&person_origin(), role, words.to_string());
    let step = |words: &str| NewEntry {
        tool_calls: vec![heem_core::ports::ai::ToolCall {
            id: "call-1".to_string(),
            name: "lists_read".to_string(),
            args: serde_json::json!({}),
        }],
        ..entry(ChatRole::Assistant, words)
    };
    let entries = vec![
        entry(ChatRole::User, "What is on it?"),
        step("Let me see."),
        entry(ChatRole::User, "Never mind"),
        step("All right, one"),
    ];
    store.append_all(&conversation, entries).unwrap();
    let kept = setup
        .conversations
        .kept_lines(&person(), &ConversationId(conversation), None);
    let lines: Vec<_> = kept
        .unwrap()
        .unwrap()
        .lines
        .into_iter()
        .map(|line| (line.line, line.from, line.line_text))
        .collect();
    let line = |number, from, words: &str| (number, from, words.to_string());
    assert_eq!(
        lines,
        [
            line(1, Speaker::Heard, "Hi"),
            line(2, Speaker::Assistant, "Hello."),
            line(3, Speaker::Typed, "What is on it?"),
            line(4, Speaker::Assistant, "Let me see."),
            line(4, Speaker::Typed, "Never mind"),
            line(5, Speaker::Assistant, "All right, one"),
        ]
    );
}

#[tokio::test]
async fn kept_lines_are_what_the_person_saw() {
    let setup = memory_setup();
    let store = &setup.conversations.store;
    let conversation = store
        .continue_or_start(&setup.assistant.id, Some(&person()), None)
        .unwrap();
    let entry = |role, words: &str| turn::entry(&person_origin(), role, words.to_string());
    let call = heem_core::ports::ai::ToolCall {
        id: "call-1".to_string(),
        name: "email_read".to_string(),
        args: serde_json::json!({}),
    };
    let entries = vec![
        // A press on a card: no line, though its number is used.
        NewEntry {
            shown_text: Some(String::new()),
            ..entry(ChatRole::User, "The person pressed Yes.")
        },
        entry(ChatRole::Assistant, "Done. [[smile]]"),
        NewEntry {
            shown_text: Some("When is it?".to_string()),
            ..entry(ChatRole::User, "About the email 12: When is it?")
        },
        NewEntry {
            tool_calls: vec![call],
            ..entry(ChatRole::Assistant, "Let me look.")
        },
        NewEntry {
            tool_call_id: Some("call-1".to_string()),
            ..entry(ChatRole::Tool, "{}")
        },
        entry(ChatRole::Assistant, "At noon."),
    ];
    store.append_all(&conversation, entries).unwrap();
    let id = ConversationId(conversation);
    let read = |before| {
        let found = setup.conversations.kept_lines(&person(), &id, before);
        let lines = found.unwrap().unwrap().lines;
        lines
            .into_iter()
            .map(|line| (line.line, line.from, line.line_text))
            .collect::<Vec<_>>()
    };
    let line = |number, from, words: &str| (number, from, words.to_string());
    let all = [
        line(2, Speaker::Assistant, "Done."),
        line(3, Speaker::Typed, "When is it?"),
        line(4, Speaker::Assistant, "Let me look. At noon."),
    ];
    assert_eq!(read(None), all);
    assert_eq!(read(Some(3)), all[..1]);
    let page = setup.conversations.kept_page(&own_device(), None).unwrap();
    let first_words = page.conversations[0].first_words.as_deref();
    assert_eq!(first_words, Some("When is it?"));
}

#[tokio::test]
async fn the_list_comes_in_pages_newest_first() {
    let setup = memory_setup();
    let store = &setup.conversations.store;
    let mut made = Vec::new();
    for number in 0..35 {
        // Two at the same moment: the page break may fall between them.
        if number % 2 == 0 {
            setup.clock.advance(200_000);
        }
        let id = setup
            .conversations
            .enter_chosen(&own_device(), &setup.assistant.id, &ChosenConversation::New)
            .unwrap();
        let words = turn::entry(&person_origin(), ChatRole::User, format!("Words {number}"));
        store.append(&id, words).unwrap();
        made.push(id);
    }
    let first = setup.conversations.kept_page(&own_device(), None).unwrap();
    assert_eq!((first.conversations.len(), first.has_more), (30, true));
    let last = first.conversations.last().unwrap();
    let after = ConversationPlace {
        last_active_at: last.last_active_at,
        conversation_id: last.conversation_id.clone(),
    };
    let second = setup
        .conversations
        .kept_page(&own_device(), Some(&after))
        .unwrap();
    assert_eq!((second.conversations.len(), second.has_more), (5, false));
    let mut listed: Vec<String> = first
        .conversations
        .into_iter()
        .chain(second.conversations)
        .map(|one| one.conversation_id.0)
        .collect();
    listed.sort();
    made.sort();
    assert_eq!(listed, made);
}
