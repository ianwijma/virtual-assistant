use std::sync::Arc;

use heem_core::fakes::FakeClock;
use heem_core::ports::clock::Clock;
use heem_core::ports::permission::{Actor, Role};
use heem_protocol::admin_logs::{
    AdminAccessKind, ListAdminAccess, ListRequestTimelines, LogFilter, LogPagePosition,
    RequestTimelinesListed, RequestToolOutcome,
};
use heem_protocol::ids::{DeviceId, PersonId, Timestamp};
use heem_protocol::{Envelope, Message, MessageId};
use heem_voice::stream::{RequestTimeline, TimelineStep};
use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};

use super::AdminLogs;
use crate::access_log::AccessLog;
use crate::connection::{Command, Registry};
use crate::db::Database;
use crate::db::event_log::SqliteEventLog;
use crate::identity::Identity;
use crate::settings::{DeviceAccessOwners, SettingsService};
use crate::summoning::{
    DecisionScore, HEARD_WORDS_KEPT_MS, SqliteSummoningLog, SummoningLog, SummoningLogEntry,
    SummoningReason, SummoningState,
};
use crate::voice::{
    RequestDetails, RequestDetailsSource, RequestToolCall, VoiceTimelines, WordsPlace,
};

fn actor(person: &str, role: Role) -> Actor {
    Actor {
        device: DeviceId("d1".into()),
        person: Some(PersonId(person.into())),
        role: Some(role),
    }
}

fn logs() -> (AdminLogs, AccessLog, UnboundedReceiver<Command>) {
    logs_on(Database::open_in_memory().unwrap())
}

fn logs_on(database: Database) -> (AdminLogs, AccessLog, UnboundedReceiver<Command>) {
    let clock: Arc<dyn Clock> = Arc::new(FakeClock::new(Timestamp(1000)));
    let identity = Identity::new(database.clone(), clock.clone());
    let event_log = Arc::new(SqliteEventLog::new(
        database.clone(),
        Arc::new(identity.clone()),
        clock.clone(),
    ));
    let settings = Arc::new(SettingsService::new(
        database.clone(),
        event_log,
        clock.clone(),
        Arc::new(DeviceAccessOwners::new(Arc::new(identity))),
    ));
    let registry = Arc::new(Registry::new());
    let (commands, replies) = unbounded_channel();
    let connection = registry.register(commands);
    registry.set_device(connection, DeviceId("d1".into()));
    let access_log = AccessLog::new(database.clone(), clock.clone());
    let logs = AdminLogs::new(database, settings, access_log.clone(), registry, clock);
    (logs, access_log, replies)
}

fn next_reply(replies: &mut UnboundedReceiver<Command>) -> Envelope {
    match replies.try_recv().unwrap() {
        Command::Send(envelope) => envelope,
        other => panic!("not a reply: {other:?}"),
    }
}

fn list_admin_access() -> Envelope {
    Envelope::new(
        MessageId(1),
        &ListAdminAccess {
            filter: LogFilter::default(),
            before: None,
        },
    )
    .unwrap()
}

/// What the turn of one spoken request on a household tablet left.
struct LeftByTurn(RequestDetails);

impl RequestDetailsSource for LeftByTurn {
    fn take(&self, _: &str) -> Option<RequestDetails> {
        Some(self.0.clone())
    }
}

#[tokio::test]
async fn the_words_of_another_person_are_noted_and_go_with_their_conversation() {
    let database = Database::open_in_memory().unwrap();
    let (logs, access_log, mut replies) = logs_on(database.clone());
    database
        .with(|connection| {
            connection.execute_batch(
                "INSERT INTO conversations
                    (conversation_id, assistant_id, person_id, started_at, last_active_at)
                 VALUES ('c1', 'a1', 'bob', 1, 1);
                 INSERT INTO conversation_entries
                    (conversation_id, entry_number, role, entry_text, device_id, was_typed,
                     created_at)
                 VALUES ('c1', 1, 'user', 'Earlier', 'd2', 0, 1),
                        ('c1', 2, 'assistant', 'Yes?', 'd2', 0, 1),
                        ('c1', 3, 'user', 'About the email 1: Set a timer', 'd2', 0, 1),
                        ('c1', 4, 'tool', '{\"secret\":1}', 'd2', 0, 1),
                        ('c1', 5, 'assistant', 'It is set. [[smile]]', 'd2', 0, 1),
                        ('c1', 6, 'user', 'Later', 'd2', 0, 1);
                 -- What they saw, not what the model got.
                 UPDATE conversation_entries SET shown_text = 'Set a timer'
                 WHERE entry_number = 3;",
            )
        })
        .unwrap();
    let details = RequestDetails {
        person: Some(PersonId("bob".into())),
        words: Some(WordsPlace {
            conversation_id: "c1".into(),
            entry_number: 3,
        }),
        tool_calls: vec![RequestToolCall {
            tool_name: "timer_set".into(),
            started_monotonic_ms: 150,
            ended_monotonic_ms: 190,
            outcome: "done",
        }],
    };
    let mut timeline = RequestTimeline::new();
    timeline.push(TimelineStep::SpeechStopped, 100);
    timeline.push(TimelineStep::AssistantAsked, 110);
    timeline.request_id = Some("r1".into());
    // The tablet is nobody's: the person is the one whose voice was known.
    VoiceTimelines::new(
        database.clone(),
        Arc::new(FakeClock::new(Timestamp(5))) as Arc<dyn Clock>,
    )
    .with_origin(DeviceId("d2".into()), None)
    .with_details(Arc::new(LeftByTurn(details)))
    .record(&timeline)
    .unwrap();

    let ask = Envelope::new(
        MessageId(1),
        &ListRequestTimelines {
            filter: LogFilter {
                person: Some(PersonId("bob".into())),
                ..LogFilter::default()
            },
            request_timeline_id: None,
            before: None,
        },
    )
    .unwrap();
    let admin = actor("ann", Role::Admin);
    logs.handle(&admin, &ask).await.unwrap();
    let listed: RequestTimelinesListed = next_reply(&mut replies).decode().unwrap().unwrap();
    let [entry] = &listed.timelines[..] else {
        panic!("one request: {listed:?}");
    };
    let words = entry.words.as_ref().unwrap();
    assert_eq!(words.asked_text, "Set a timer");
    assert_eq!(words.answer_text, "It is set.");
    assert!(!entry.was_typed);
    assert_eq!(entry.tool_calls[0].tool_name, "timer_set");
    assert_eq!(entry.tool_calls[0].started_at_ms, 50);
    assert_eq!(entry.tool_calls[0].outcome, RequestToolOutcome::Done);
    let noted = || {
        let (entries, _) = access_log.list(&LogFilter::default(), None, 10).unwrap();
        entries
            .into_iter()
            .map(|one| one.accessed_person.0)
            .collect::<Vec<_>>()
    };
    assert_eq!(noted(), ["bob"]);

    // While the person is removed their words are not shown, also not on the page of the
    // request. A restore brings them back.
    let page = Envelope::new(
        MessageId(2),
        &ListRequestTimelines {
            filter: LogFilter::default(),
            request_timeline_id: Some(entry.request_timeline_id),
            before: None,
        },
    )
    .unwrap();
    for (removed_at, words_show) in [("9", false), ("NULL", true)] {
        database
            .with(|connection| {
                connection.execute_batch(&format!(
                    "INSERT INTO people (person_id, email, role, invited_at)
                     VALUES ('bob', 'bob@example.com', 'member', 1)
                     ON CONFLICT DO NOTHING;
                     UPDATE people SET removed_at = {removed_at} WHERE person_id = 'bob';"
                ))
            })
            .unwrap();
        logs.handle(&admin, &page).await.unwrap();
        let listed: RequestTimelinesListed = next_reply(&mut replies).decode().unwrap().unwrap();
        assert_eq!(listed.timelines.len(), 1);
        assert_eq!(listed.timelines[0].words.is_some(), words_show);
    }
    assert_eq!(noted(), ["bob", "bob"]);

    // The conversation goes, and with it the words. The request itself stays.
    database
        .with(|connection| connection.execute("DELETE FROM conversation_entries", []))
        .unwrap();
    logs.handle(&admin, &ask).await.unwrap();
    let listed: RequestTimelinesListed = next_reply(&mut replies).decode().unwrap().unwrap();
    assert_eq!(listed.timelines[0].words, None);
    // Nobody's words were read this time.
    assert_eq!(noted(), ["bob", "bob"]);
}

#[tokio::test]
async fn the_second_page_has_the_older_entries_and_nothing_twice() {
    let (mut logs, access_log, mut replies) = logs();
    logs.page_size = 2;
    // All three entries have the same time, so the entry id breaks the tie.
    for person in ["bob", "cat", "dan"] {
        access_log.note(
            &actor("ann", Role::Admin),
            &PersonId(person.into()),
            AdminAccessKind::Read,
            "people.get",
        );
    }
    let ann = actor("ann", Role::Admin);

    assert!(logs.handle(&ann, &list_admin_access()).await.unwrap());
    let first = next_reply(&mut replies);
    let first_ids: Vec<i64> = first.body["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["admin_access_entry_id"].as_i64().unwrap())
        .collect();
    assert_eq!(first_ids, vec![3, 2]);
    assert_eq!(first.body["older_entries_exist"], true);

    let before = LogPagePosition {
        at: Timestamp(first.body["entries"][1]["accessed_at"].as_i64().unwrap()),
        entry_id: first_ids[1],
    };
    let next_page = Envelope::new(
        MessageId(3),
        &ListAdminAccess {
            filter: LogFilter::default(),
            before: Some(before),
        },
    )
    .unwrap();
    assert!(logs.handle(&ann, &next_page).await.unwrap());
    let second = next_reply(&mut replies);
    assert_eq!(second.body["entries"].as_array().unwrap().len(), 1);
    assert_eq!(second.body["entries"][0]["admin_access_entry_id"], 1);
    assert_eq!(second.body["older_entries_exist"], false);
}

#[test]
fn heard_words_are_not_shown_after_30_days_also_without_a_clean_up() {
    let (logs, _, _) = logs();
    let summoning = SqliteSummoningLog::new(logs.database.clone());
    let now = logs.clock.now().0;
    for decided_at in [now, now - HEARD_WORDS_KEPT_MS - 1] {
        summoning.record(SummoningLogEntry {
            at: Timestamp(decided_at),
            device: DeviceId("d1".into()),
            assistant: None,
            person: None,
            from_state: SummoningState::Idle,
            to_state: SummoningState::Idle,
            reason: SummoningReason::WakeWordNearlyHeard,
            score: Some(DecisionScore {
                score: 0.7,
                needed: 0.8,
                heard_words: Some("hey ham".into()),
            }),
        });
    }
    let (decisions, _) = logs
        .summoning_decisions(&LogFilter::default(), None)
        .unwrap();
    let words: Vec<Option<String>> = decisions
        .into_iter()
        .map(|decision| decision.score.unwrap().heard_words)
        .collect();
    assert_eq!(words, [Some("hey ham".to_string()), None]);
}

#[tokio::test]
async fn an_admin_reads_the_log_and_a_member_is_refused() {
    let (logs, access_log, mut replies) = logs();
    access_log.note(
        &actor("ann", Role::Admin),
        &PersonId("bob".into()),
        AdminAccessKind::Read,
        "people.get",
    );

    let envelope = list_admin_access();
    assert!(
        logs.handle(&actor("ann", Role::Admin), &envelope)
            .await
            .unwrap()
    );
    let reply = next_reply(&mut replies);
    assert_eq!(reply.kind, "logs.admin_access");
    assert_eq!(reply.body["entries"][0]["request_type"], "people.get");

    assert!(
        logs.handle(&actor("bob", Role::Member), &envelope)
            .await
            .unwrap()
    );
    assert_eq!(next_reply(&mut replies).kind, "permission.denied");

    let other = Envelope::new(MessageId(2), &heem_protocol::rooms::ListRooms {}).unwrap();
    assert!(
        !logs
            .handle(&actor("ann", Role::Admin), &other)
            .await
            .unwrap()
    );
    assert_eq!(ListAdminAccess::TYPE, "logs.list_admin_access");
}
