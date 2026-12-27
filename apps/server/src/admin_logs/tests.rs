use std::sync::Arc;

use heem_core::fakes::FakeClock;
use heem_core::ports::clock::Clock;
use heem_core::ports::permission::{Actor, Role};
use heem_protocol::admin_logs::{AdminAccessKind, ListAdminAccess, LogFilter, LogPagePosition};
use heem_protocol::ids::{DeviceId, PersonId, Timestamp};
use heem_protocol::{Envelope, Message, MessageId};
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

fn actor(person: &str, role: Role) -> Actor {
    Actor {
        device: DeviceId("d1".into()),
        person: Some(PersonId(person.into())),
        role: Some(role),
    }
}

fn logs() -> (AdminLogs, AccessLog, UnboundedReceiver<Command>) {
    let database = Database::open_in_memory().unwrap();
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
