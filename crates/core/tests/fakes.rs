//! One short test per fake: the behaviour other threads rely on.

use std::sync::Arc;

use futures::StreamExt;
use futures::executor::block_on;
use heem_core::fakes::*;
use heem_core::ports::ai::{AiEvent, AiProvider, AiRequest, StopReason};
use heem_core::ports::clock::Clock;
use heem_core::ports::event_log::{Appended, EventLog, NewEvent};
use heem_core::ports::lists::Lists;
use heem_core::ports::network::{Frame, Network};
use heem_core::ports::permission::{Action, Actor, Decision, Owner, PermissionCheck, Risk, Role};
use heem_core::ports::sound::{SoundIn, SoundOut};
use heem_core::ports::speaker_match::{SpeakerMatch, SpeakerMatcher};
use heem_core::ports::speech_to_text::{SpeechToText, SttEvent, SttSettings};
use heem_core::ports::storage::{OutboxStore, ReadPositionStore, SavedEventStore, Storage};
use heem_core::ports::text_to_speech::{Clause, TextToSpeech, Voice};
use heem_core::ports::tool::{Tool, ToolContext, ToolSpec};
use heem_core::ports::wake_word::{WakePhrase, WakeWord};
use heem_core::ports::{Stream, boxed};
use heem_protocol::audio::AudioFrame;
use heem_protocol::ids::*;
use heem_protocol::session::Capabilities;
use serde_json::json;

fn clock() -> Arc<FakeClock> {
    Arc::new(FakeClock::new(Timestamp(1_000)))
}

fn actor(person: Option<&str>, role: Option<Role>) -> Actor {
    Actor {
        device: DeviceId("device-1".into()),
        person: person.map(|p| PersonId(p.into())),
        role,
    }
}

fn frames(n: usize) -> Stream<'static, AudioFrame> {
    boxed(futures::stream::iter(vec![AudioFrame::silence(); n]))
}

fn new_event(change: &str, record_key: &str, based_on: Option<u64>) -> NewEvent {
    NewEvent {
        change: Some(ChangeId(change.into())),
        kind: "setting.changed".into(),
        record_key: Some(record_key.into()),
        based_on: based_on.map(Version),
        by: None,
        data: json!({ "value": change }),
    }
}

#[test]
fn storage_put_get_scan() {
    block_on(async {
        let store = MemoryStorage::new();
        let writes = vec![
            ("a/1".to_string(), Some(vec![1])),
            ("a/2".to_string(), Some(vec![2])),
            ("b/1".to_string(), Some(vec![3])),
        ];
        store.put(writes).await.unwrap();
        assert_eq!(store.get("a/1").await.unwrap(), Some(vec![1]));
        assert_eq!(store.scan("a/").await.unwrap().len(), 2);
        store.put(vec![("a/1".to_string(), None)]).await.unwrap();
        assert_eq!(store.get("a/1").await.unwrap(), None);
    });
}

fn change(id: &str) -> heem_protocol::sync::Change {
    heem_protocol::sync::Change {
        change: ChangeId(id.into()),
        log: LogId::Household,
        record_key: None,
        based_on: None,
        kind: "list.item_added".into(),
        data: json!({}),
    }
}

fn log_event(seq: u64, kind: &str) -> heem_protocol::sync::LogEvent {
    heem_protocol::sync::LogEvent {
        seq: Seq(seq),
        kind: kind.into(),
        record_key: None,
        by: None,
        at: Timestamp(1),
        data: json!({}),
    }
}

#[test]
fn outbox_add_waiting_remove() {
    block_on(async {
        let outbox = MemoryOutbox::new();
        outbox.add(change("a")).await.unwrap();
        outbox.add(change("b")).await.unwrap();
        outbox.add(change("c")).await.unwrap();
        outbox
            .remove(vec![ChangeId("b".into()), ChangeId("zzz".into())])
            .await
            .unwrap();
        let ids: Vec<_> = outbox
            .waiting()
            .await
            .unwrap()
            .into_iter()
            .map(|change| change.change.0)
            .collect();
        assert_eq!(ids, ["a", "c"]);
    });
}

#[test]
fn read_positions_set_position_all() {
    block_on(async {
        let positions = MemoryReadPositions::new();
        assert_eq!(positions.position(&LogId::Household).await.unwrap(), None);
        positions.set(&LogId::Household, Seq(2)).await.unwrap();
        positions.set(&LogId::Household, Seq(5)).await.unwrap();
        assert_eq!(
            positions.position(&LogId::Household).await.unwrap(),
            Some(Seq(5))
        );
        assert_eq!(positions.all().await.unwrap().len(), 1);
    });
}

#[test]
fn saved_events_save_after_replaces() {
    block_on(async {
        let events = MemorySavedEvents::new();
        let log = LogId::Household;
        events
            .save(&log, vec![log_event(2, "x"), log_event(1, "x")])
            .await
            .unwrap();
        events.save(&log, vec![log_event(2, "y")]).await.unwrap();
        let after = events.after(&log, Seq(0)).await.unwrap();
        let kinds: Vec<_> = after.iter().map(|event| event.kind.as_str()).collect();
        assert_eq!(kinds, ["x", "y"]);
        assert_eq!(events.after(&log, Seq(1)).await.unwrap().len(), 1);
    });
}

#[test]
fn sign_in_and_last_page_keep_kept_forget() {
    use heem_core::ports::storage::{KeptSignIn, LastPageStore, SignInStore};
    block_on(async {
        let sign_in = MemorySignIn::new();
        assert_eq!(sign_in.kept().await.unwrap(), None);
        let kept = KeptSignIn {
            address: "wss://home".into(),
            server_key_fingerprint: None,
            credential: Credential("secret".into()),
        };
        sign_in.keep(kept.clone()).await.unwrap();
        assert_eq!(sign_in.kept().await.unwrap(), Some(kept));
        sign_in.forget().await.unwrap();
        assert_eq!(sign_in.kept().await.unwrap(), None);

        let page = MemoryLastPage::new();
        page.keep("/lists".into()).await.unwrap();
        assert_eq!(page.kept().await.unwrap().as_deref(), Some("/lists"));
        page.forget().await.unwrap();
        assert_eq!(page.kept().await.unwrap(), None);
    });
}

#[test]
fn network_round_trip_cut_and_reconnect() {
    block_on(async {
        let network = FakeNetwork::new();
        let device = network.connect("fake").await.unwrap();
        let mut server = network.take_server_end().unwrap();
        device.send(Frame::Text("hello".into())).await.unwrap();
        assert_eq!(server.try_recv(), Some(Frame::Text("hello".into())));
        server.send(Frame::Text("welcome".into())).unwrap();
        let mut incoming = device.incoming();
        assert_eq!(incoming.next().await, Some(Frame::Text("welcome".into())));

        network.cut();
        assert!(incoming.next().await.is_none());
        assert!(device.send(Frame::Text("lost".into())).await.is_err());
        assert!(server.send(Frame::Text("lost".into())).is_err());

        let device = network.connect("fake").await.unwrap();
        let mut server = network.take_server_end().unwrap();
        device.send(Frame::Binary(vec![9])).await.unwrap();
        assert_eq!(server.recv().await, Some(Frame::Binary(vec![9])));
    });
}

#[test]
fn clock_advances() {
    let clock = clock();
    clock.advance(500);
    assert_eq!(clock.now(), Timestamp(1_500));
    assert_eq!(clock.monotonic_ms(), 500);
    clock.set(Timestamp(9_000));
    assert_eq!(clock.now(), Timestamp(9_000));
}

#[test]
fn sound_in_replays_and_sound_out_position_follows_clock() {
    block_on(async {
        let mic = FakeSoundIn::new(vec![AudioFrame::silence(); 3]);
        assert_eq!(mic.open().await.unwrap().count().await, 3);

        let clock = clock();
        let out = FakeSoundOut::new(clock.clone());
        out.play(vec![AudioFrame::silence(); 2]).await.unwrap();
        clock.advance(20);
        assert_eq!(out.position().samples_played, 320);
        clock.advance(1_000);
        assert_eq!(out.position().samples_played, 640);
        // Frames queued after the queue ran empty are not yet played.
        out.play(vec![AudioFrame::silence()]).await.unwrap();
        assert_eq!(out.position().samples_played, 640);
        clock.advance(10);
        assert_eq!(out.position().samples_played, 640 + 160);
        out.stop().await;
        assert_eq!(out.position().samples_played, 0);
        assert!(out.frames().is_empty());
    });
}

#[test]
fn event_log_append_read_stale_and_duplicate() {
    block_on(async {
        let log = MemoryEventLog::new(clock());
        let id = LogId::Household;
        let first = log.append(&id, new_event("c1", "s:volume", None)).await;
        assert_eq!(first.unwrap(), Appended::Stored(Seq(1)));
        let second = log.append(&id, new_event("c2", "s:volume", Some(1))).await;
        assert_eq!(second.unwrap(), Appended::Stored(Seq(2)));
        // Based on version 1, but the record is at version 2 now.
        let stale = log.append(&id, new_event("c3", "s:volume", Some(1))).await;
        let expected = Appended::Refused {
            current: Some(json!({ "value": "c2" })),
            version: Version(2),
        };
        assert_eq!(stale.unwrap(), expected);
        let again = log.append(&id, new_event("c1", "s:volume", None)).await;
        assert_eq!(again.unwrap(), Appended::Duplicate(Seq(1)));
        let device = DeviceId("device-1".into());
        assert_eq!(log.read(&device, &id, Seq(1), 10).await.unwrap().len(), 1);
        // A device may not read another person's log.
        let other = LogId::Person(PersonId("person-2".into()));
        assert!(log.read(&device, &other, Seq(0), 10).await.is_err());
    });
}

#[test]
fn permission_allows_and_denies() {
    block_on(async {
        let action = Action {
            area: "lists".into(),
            verb: Risk::Change,
            owner: Owner::Household,
        };
        let open = FakePermissionCheck::allow_all();
        assert_eq!(
            open.check(&actor(None, None), &action).await,
            Decision::Allow
        );
        let rules = FakePermissionCheck::by_role();
        let member = actor(Some("person-1"), Some(Role::Member));
        assert_eq!(rules.check(&member, &action).await, Decision::Allow);
        let denied = rules.check(&actor(None, None), &action).await;
        assert!(matches!(denied, Decision::Deny { .. }));
        assert_eq!(rules.checks().len(), 2);
    });
}

#[test]
fn tool_records_calls() {
    let spec = ToolSpec {
        name: "lists.add_item".into(),
        module: "lists".into(),
        description: "Add an item".into(),
        parameters: json!({}),
        risk: Risk::Change,
        approval: None,
        touches_admin_matters: false,
    };
    let tool = FakeTool::new(spec, Ok(json!({ "ok": true })));
    let ctx = ToolContext {
        actor: actor(None, None),
        assistant: AssistantId("assistant-1".into()),
        capabilities: Capabilities::default(),
    };
    let result = block_on(tool.call(&ctx, json!({ "text": "eggs" }))).unwrap();
    assert_eq!(result, json!({ "ok": true }));
    assert_eq!(tool.calls()[0].1, json!({ "text": "eggs" }));
}

#[test]
fn lists_add_item_shows_in_items_and_event_log() {
    block_on(async {
        let clock = clock();
        let log = Arc::new(MemoryEventLog::new(clock.clone()));
        let lists = FakeLists::new(log.clone(), clock);
        let who = actor(Some("person-1"), Some(Role::Member));
        let list = ListId("list-shopping".into());
        lists.add_item(&who, &list, "eggs").await.unwrap();
        let items = lists.items(&who, &list).await.unwrap();
        assert_eq!(items[0].text, "eggs");
        let events = log
            .read(&who.device, &LogId::Household, Seq(0), 10)
            .await
            .unwrap();
        assert_eq!(events[0].kind, "list.item_added");
    });
}

#[test]
fn scripted_provider_streams_turns_in_order() {
    block_on(async {
        let done = AiEvent::Done {
            stop: StopReason::Finished,
        };
        let ai = ScriptedAiProvider::new(vec![
            vec![AiEvent::Text("one".into()), done.clone()],
            vec![AiEvent::Text("two".into()), done],
        ]);
        let request = AiRequest {
            model: "fake".into(),
            messages: vec![],
            tools: vec![],
        };
        let first: Vec<_> = ai.stream(request.clone()).await.unwrap().collect().await;
        let second: Vec<_> = ai.stream(request).await.unwrap().collect().await;
        assert_eq!(first[0], AiEvent::Text("one".into()));
        assert_eq!(second[0], AiEvent::Text("two".into()));
        assert_eq!(ai.requests().len(), 2);
    });
}

#[test]
fn speech_to_text_ends_with_end_of_turn_text() {
    block_on(async {
        let stt = FakeSpeechToText::new("add eggs", 3);
        let settings = SttSettings {
            language: "en".into(),
            early_end_ms: 250,
            end_ms: 600,
        };
        let events: Vec<_> = stt
            .transcribe(settings, frames(5))
            .await
            .unwrap()
            .collect()
            .await;
        let last = events.last().unwrap();
        assert_eq!(
            last,
            &SttEvent::EndOfTurn {
                text: "add eggs".into()
            }
        );
    });
}

#[test]
fn text_to_speech_chunks_carry_clause_id() {
    block_on(async {
        let voice = Voice {
            id: "v".into(),
            language: "en".into(),
        };
        let clause = Clause {
            id: 7,
            text: "hello there".into(),
        };
        let clauses = boxed(futures::stream::iter(vec![clause]));
        let chunks: Vec<_> = FakeTextToSpeech::new()
            .speak(voice, clauses)
            .await
            .unwrap()
            .collect()
            .await;
        assert_eq!(chunks[0].clause, 7);
        assert_eq!(chunks[0].frames.len(), 2);
        let second = &chunks[0].timings.as_ref().unwrap().words[1];
        assert_eq!(
            (second.text_start, second.text_end, second.start_ms),
            (6, 11, 20)
        );
    });
}

#[test]
fn wake_word_fires_at_scripted_frame() {
    block_on(async {
        let phrase = WakePhrase {
            assistant: AssistantId("assistant-1".into()),
            spellings: vec!["hey heem".into()],
        };
        let wake = FakeWakeWord::new(3, 0.9);
        let found: Vec<_> = wake
            .watch(vec![phrase], 0.5, frames(10))
            .await
            .unwrap()
            .collect()
            .await;
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].at_sample, 3 * 320);
    });
}

#[test]
fn speaker_match_returns_set_answer() {
    block_on(async {
        let who = PersonId("person-1".into());
        let matcher = FakeSpeakerMatcher::new(SpeakerMatch::Person(who.clone()));
        let print = matcher.enrol(&who, vec![]).await.unwrap();
        let heard = matcher.identify(&[], &[print], 0.9).await.unwrap();
        assert_eq!(heard, SpeakerMatch::Person(who));
        matcher.set(SpeakerMatch::Unrecognised);
        let heard = matcher.identify(&[], &[], 0.9).await.unwrap();
        assert_eq!(heard, SpeakerMatch::Unrecognised);
    });
}

#[test]
fn idle_pose_blinks() {
    let blink = |t| idle_pose(t).expressions[0].weight;
    assert_eq!(blink(100), 1.0);
    assert_eq!(blink(2_000), 0.0);
    assert_eq!(blink(4_100), 1.0);
}
