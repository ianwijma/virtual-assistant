//! The clipboard through the real database: something copied on one device is found by
//! search, pinned and sent to another device, and another person does not find it.

use std::sync::Arc;

use futures::executor::block_on;
use heem_core::clipboard::device::fold_event;
use heem_core::clipboard::memory::MemoryClipboardHistory;
use heem_core::clipboard::{clipboard_record_key, copied_event};
use heem_core::fakes::{FakeClock, memory_sync_stores};
use heem_core::ports::event_log::{Appended, EventLog, NewEvent};
use heem_core::sync::{SyncClient, SyncSession};
use heem_protocol::clipboard::{
    CLIPBOARD_COPIED, CLIPBOARD_DELETED, CLIPBOARD_PINNED, CLIPBOARD_SENT, ClipboardCopied,
    ClipboardHistoryLimit, ClipboardItemId, ClipboardPinned, ClipboardRetentionWrite,
    ClipboardSearch, ClipboardSent,
};
use heem_protocol::ids::{ChangeId, DeviceId, LogId, PersonId, Seq, Timestamp};
use heem_protocol::sync::{Change, Events};

use super::{ClipboardEventLog, ClipboardService, SqliteClipboardStore};
use crate::db::Database;
use crate::db::devices::{DeviceAccess, MemoryDevices};
use crate::db::event_log::SqliteEventLog;

fn device(id: &str) -> DeviceId {
    DeviceId(id.to_string())
}

fn person(id: &str) -> PersonId {
    PersonId(id.to_string())
}

fn search(query: &str) -> ClipboardSearch {
    ClipboardSearch {
        query: query.to_string(),
        limit: 10,
    }
}

async fn receive(client: &SyncClient, session: &mut SyncSession, pages: Vec<Events>) {
    for events in pages {
        if let Some(read_to) = client.on_events(events).await.unwrap() {
            session.on_read_to(read_to).await.unwrap();
        }
    }
}

/// A device connects with a new session: follow, push its outbox, read what is new.
async fn connect(client: &SyncClient, session: &mut SyncSession) {
    let (follow, push) = client.on_connected().await.unwrap();
    let backlog = session.on_follow(follow).await.unwrap();
    receive(client, session, backlog).await;
    if let Some(push) = push {
        let result = session.on_push(push).await.unwrap();
        assert!(result.refused.is_empty(), "{:?}", result.refused);
        client.on_push_result(result).await.unwrap();
        let new = session.new_events().await.unwrap();
        receive(client, session, new).await;
    }
}

fn change(
    id: &str,
    log: &LogId,
    item: &ClipboardItemId,
    kind: &str,
    data: serde_json::Value,
) -> Change {
    Change {
        change: ChangeId(id.to_string()),
        log: log.clone(),
        record_key: Some(clipboard_record_key(item)),
        based_on: None,
        creates_record: false,
        kind: kind.to_string(),
        data,
    }
}

#[test]
fn something_copied_on_one_device_is_found_pinned_and_sent_to_another() {
    block_on(async {
        let db = Database::open_in_memory().unwrap();
        let devices = Arc::new(MemoryDevices::new());
        devices.set(device("a"), Some(DeviceAccess::Personal(person("p"))));
        devices.set(device("b"), Some(DeviceAccess::Personal(person("p"))));
        let clock = Arc::new(FakeClock::new(Timestamp(1000)));
        let inner = Arc::new(SqliteEventLog::new(
            db.clone(),
            devices.clone(),
            clock.clone(),
        ));
        let store = Arc::new(SqliteClipboardStore::new(db, devices, clock));
        let service = ClipboardService::new(store.clone());
        let log = Arc::new(ClipboardEventLog::new(inner, store));
        let mut session_a =
            SyncSession::new(log.clone(), log.clone(), device("a"), Some(person("p")));
        let mut session_b =
            SyncSession::new(log.clone(), log.clone(), device("b"), Some(person("p")));
        let a = SyncClient::new(memory_sync_stores());
        let b = SyncClient::new(memory_sync_stores());
        let p_log = LogId::Person(person("p"));

        // Device b follows first, so it sees everything live.
        connect(&b, &mut session_b).await;

        // Device a copies html with a script; the copy is cleaned before it is pushed.
        let item = ClipboardItemId("item-1".to_string());
        let copied = copied_event(
            item.clone(),
            None,
            Some(
                "<p onclick=\"x()\">the quarterly <b>invoice</b> number 4471</p><script>evil()</script>",
            ),
            Some("Browser".to_string()),
            device("a"),
            Timestamp(500),
            false,
        );
        assert!(!copied.cleaned_html.as_deref().unwrap().contains("script"));
        a.change(change(
            "a-1",
            &p_log,
            &item,
            CLIPBOARD_COPIED,
            serde_json::to_value(&copied).unwrap(),
        ))
        .await
        .unwrap();
        connect(&a, &mut session_a).await;

        // The server's search finds it for person p, not for person q.
        let found = service.search(&person("p"), search("invoice")).unwrap();
        assert_eq!(found.clipboard_items.len(), 1);
        assert_eq!(found.clipboard_items[0].clipboard_item_id, item);
        assert!(!found.clipboard_items[0].pinned);
        assert!(
            service
                .search(&person("q"), search("invoice"))
                .unwrap()
                .clipboard_items
                .is_empty()
        );

        // Device a pins it and sends it to device b.
        a.change(change(
            "a-2",
            &p_log,
            &item,
            CLIPBOARD_PINNED,
            serde_json::to_value(ClipboardPinned {
                clipboard_item_id: item.clone(),
                pinned: true,
            })
            .unwrap(),
        ))
        .await
        .unwrap();
        a.change(change(
            "a-3",
            &p_log,
            &item,
            CLIPBOARD_SENT,
            serde_json::to_value(ClipboardSent {
                clipboard_item_id: item.clone(),
                to_device_id: device("b"),
                sending_device_id: None,
                sent_at: Timestamp(600),
            })
            .unwrap(),
        ))
        .await
        .unwrap();
        connect(&a, &mut session_a).await;
        let found = service.search(&person("p"), search("4471")).unwrap();
        assert!(found.clipboard_items[0].pinned);

        // Device b, following the person's log, received the three events.
        let new = session_b.new_events().await.unwrap();
        receive(&b, &mut session_b, new).await;
        let received = b.events(&p_log, Seq(0)).await.unwrap();
        let kinds: Vec<&str> = received.iter().map(|event| event.kind.as_str()).collect();
        assert_eq!(kinds, [CLIPBOARD_COPIED, CLIPBOARD_PINNED, CLIPBOARD_SENT]);
        // The server filled in who sent it: the sender left it out.
        assert_eq!(received[2].data["sending_device_id"], "a");

        // Folded on device b, the sent item is marked as arrived there.
        let history = MemoryClipboardHistory::default();
        let device_b = device("b");
        for event in &received {
            fold_event(&history, Some(&device_b), event).unwrap();
        }
        assert_eq!(history.arrived_at(&item), Some(Timestamp(600)));

        // The retention counts what is kept; a pinned item stays whatever the limit.
        let kept = service.retention_read().unwrap();
        assert_eq!(kept.kept_item_count, 1);
        let kept = service
            .retention_write(ClipboardRetentionWrite {
                history_limit: ClipboardHistoryLimit::OneMonth,
            })
            .unwrap();
        assert_eq!(kept.history_limit, ClipboardHistoryLimit::OneMonth);
        assert_eq!(kept.kept_item_count, 1);
    });
}

fn event(item: &ClipboardItemId, kind: &str, data: serde_json::Value) -> NewEvent {
    NewEvent {
        change: None,
        kind: kind.to_string(),
        record_key: Some(clipboard_record_key(item)),
        based_on: None,
        creates_record: false,
        by: None,
        data,
    }
}

fn copied_by_hand(item: &ClipboardItemId, html: &str, copied_at: i64) -> NewEvent {
    let copied = ClipboardCopied {
        clipboard_item_id: item.clone(),
        content_kind: "html".to_string(),
        plain_text: "invoice 4471".to_string(),
        content: None,
        cleaned_html: Some(html.to_string()),
        source_app_name: None,
        source_device_id: device("a"),
        copied_at: Timestamp(copied_at),
        from_password_manager: false,
    };
    event(
        item,
        CLIPBOARD_COPIED,
        serde_json::to_value(copied).unwrap(),
    )
}

#[test]
fn the_server_cleans_html_expires_with_a_deleted_event_and_refuses_a_send_to_an_unknown_device() {
    block_on(async {
        let db = Database::open_in_memory().unwrap();
        let devices = Arc::new(MemoryDevices::new());
        devices.set(device("a"), Some(DeviceAccess::Personal(person("p"))));
        devices.set(device("b"), Some(DeviceAccess::Personal(person("p"))));
        devices.set(device("c"), Some(DeviceAccess::Personal(person("q"))));
        let clock = Arc::new(FakeClock::new(Timestamp(1000)));
        let inner = Arc::new(SqliteEventLog::new(
            db.clone(),
            devices.clone(),
            clock.clone(),
        ));
        let store = Arc::new(SqliteClipboardStore::new(db, devices, clock.clone()));
        let service = ClipboardService::new(store.clone());
        let log = ClipboardEventLog::new(inner, store);
        let p_log = LogId::Person(person("p"));

        // (1) A script a device did not clean is cleaned by the server.
        let item = ClipboardItemId("item-1".to_string());
        let appended = log
            .append_from(
                &device("a"),
                &p_log,
                copied_by_hand(&item, "<p>invoice 4471</p><script>evil()</script>", 500),
            )
            .await
            .unwrap();
        assert!(matches!(appended, Appended::Stored(_)));
        let found = service.search(&person("p"), search("invoice")).unwrap();
        let html = found.clipboard_items[0].cleaned_html.clone().unwrap();
        assert!(!html.contains("script"), "{html}");
        let seen = log.read(&device("b"), &p_log, Seq(0), 10).await.unwrap();
        assert!(!seen[0].data.to_string().contains("script"));

        // (3) A send goes only to another live device of the same person.
        let send_to = |to: &str| {
            event(
                &item,
                CLIPBOARD_SENT,
                serde_json::to_value(ClipboardSent {
                    clipboard_item_id: item.clone(),
                    to_device_id: device(to),
                    sending_device_id: None,
                    sent_at: Timestamp(600),
                })
                .unwrap(),
            )
        };
        for to in ["unknown", "c", "a"] {
            let appended = log
                .append_from(&device("a"), &p_log, send_to(to))
                .await
                .unwrap();
            assert!(matches!(appended, Appended::Refused { .. }), "{to}");
        }
        let appended = log
            .append_from(&device("a"), &p_log, send_to("b"))
            .await
            .unwrap();
        assert!(matches!(appended, Appended::Stored(_)));

        // (2) Expiry also puts a deleted event in the log.
        clock.set(Timestamp(40 * 24 * 60 * 60 * 1000));
        service
            .retention_write(ClipboardRetentionWrite {
                history_limit: ClipboardHistoryLimit::OneMonth,
            })
            .unwrap();
        assert!(
            service
                .search(&person("p"), search(""))
                .unwrap()
                .clipboard_items
                .is_empty()
        );
        let kinds: Vec<String> = log
            .read(&device("b"), &p_log, Seq(0), 10)
            .await
            .unwrap()
            .into_iter()
            .map(|event| event.kind)
            .collect();
        assert_eq!(kinds, [CLIPBOARD_COPIED, CLIPBOARD_SENT, CLIPBOARD_DELETED]);

        // (4) The timer's pruning deletes an old unpinned item once.
        let old = ClipboardItemId("item-2".to_string());
        clock.set(Timestamp(1000));
        let appended = log
            .append_from(
                &device("a"),
                &p_log,
                copied_by_hand(&old, "<p>old</p>", 500),
            )
            .await
            .unwrap();
        assert!(matches!(appended, Appended::Stored(_)));
        clock.set(Timestamp(40 * 24 * 60 * 60 * 1000));
        assert!(service.prune_expired().unwrap());
        assert!(!service.prune_expired().unwrap());
    });
}
