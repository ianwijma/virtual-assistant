//! A person's kept conversations, at the conversations' own interface.

use std::sync::Arc;

use heem_core::ports::ai::ChatRole;
use heem_protocol::conversations::{ChosenConversation, ConversationEntered, ConversationPlace};
use heem_protocol::ids::{ConversationId, PersonId};
use heem_protocol::voice::{Closed, Speaker, Typed, VoiceText};

use super::store::NewEntry;
use super::tests::{Collect, MemorySetup, guest_origin, memory_setup, person_origin};
use super::turn;

fn person() -> PersonId {
    PersonId("person-1".to_string())
}

fn kept(conversation: &str) -> ChosenConversation {
    ChosenConversation::Kept {
        conversation_id: ConversationId(conversation.to_string()),
    }
}

/// Type into a chosen conversation. Gives the one that was entered, and what was sent.
async fn type_into(setup: &MemorySetup, chosen: ChosenConversation) -> (String, Arc<Collect>) {
    let sink = Arc::new(Collect::default());
    let typed = Typed {
        assistant: setup.assistant.id.clone(),
        text: "And now?".to_string(),
        about_email: None,
        conversation: Some(chosen),
    };
    setup
        .conversations
        .typed(person_origin(), typed, sink.clone())
        .await;
    let entered = sink
        .0
        .lock()
        .unwrap()
        .iter()
        .find_map(|envelope| envelope.decode::<ConversationEntered>()?.ok())
        .expect("the device is told the conversation");
    (entered.conversation_id.0, sink)
}

#[tokio::test]
async fn words_go_on_in_an_old_conversation_or_start_a_new_one() {
    let setup = memory_setup();
    let first = setup.type_a_message(person_origin()).await;
    // A new one, though the first still goes on.
    let (second, sink) = type_into(&setup, ChosenConversation::New).await;
    assert_ne!(first, second);
    // Its lines start at 1: the device lets go of the ones it shows.
    let closed = |sink: &Collect| {
        let sent = sink.0.lock().unwrap();
        sent.iter().any(|one| one.decode::<Closed>().is_some())
    };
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
    let page = conversations.kept_page(&person(), None).unwrap();
    let listed: Vec<&str> = page
        .conversations
        .iter()
        .map(|one| one.conversation_id.0.as_str())
        .collect();
    assert_eq!(listed, [own.as_str()]);
    assert_eq!(page.conversations[0].first_words.as_deref(), Some("Hi"));

    let other = PersonId("person-2".to_string());
    assert!(
        conversations
            .kept_page(&other, None)
            .unwrap()
            .conversations
            .is_empty()
    );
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
    let may = |who: Option<&PersonId>, which: &str| {
        conversations
            .may_go_into(who, assistant, &kept(which))
            .unwrap()
    };
    assert!(may(Some(&person()), &own));
    assert!(!may(Some(&other), &own));
    // The guests' conversation is nobody's to go on in, a guest's neither.
    assert!(!may(None, &guests));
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
    let page = setup.conversations.kept_page(&person(), None).unwrap();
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
        let speaker = (setup.assistant.id.clone(), Some(person()));
        let id = setup
            .conversations
            .enter_chosen(&speaker, &ChosenConversation::New)
            .unwrap();
        let words = turn::entry(&person_origin(), ChatRole::User, format!("Words {number}"));
        store.append(&id, words).unwrap();
        made.push(id);
    }
    let first = setup.conversations.kept_page(&person(), None).unwrap();
    assert_eq!((first.conversations.len(), first.has_more), (30, true));
    let last = first.conversations.last().unwrap();
    let after = ConversationPlace {
        last_active_at: last.last_active_at,
        conversation_id: last.conversation_id.clone(),
    };
    let second = setup
        .conversations
        .kept_page(&person(), Some(&after))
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
