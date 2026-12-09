use std::collections::HashMap;

use heem_protocol::layouts::{LayoutUpdate, ScreenLayoutVersion};
use serde_json::json;
use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};

use super::{LayoutService, ScreenLayout, newer_for};
use crate::connection::Command;
use crate::db::Database;

fn layout(screen: &str, layout_version: u32, min_a2ui_catalog: u32) -> ScreenLayout {
    ScreenLayout {
        screen: screen.into(),
        layout_version,
        min_a2ui_catalog,
        a2ui_layout: json!({ "version": layout_version }),
    }
}

fn version(screen: &str, layout_version: u32) -> ScreenLayoutVersion {
    ScreenLayoutVersion {
        screen: screen.into(),
        layout_version,
    }
}

fn newest_timers_v2() -> HashMap<String, ScreenLayout> {
    HashMap::from([("timers".to_string(), layout("timers", 2, 2))])
}

#[test]
fn newer_for_sends_only_a_newer_layout_the_catalog_can_show() {
    let newest = newest_timers_v2();
    let older = newer_for(&newest, &[version("timers", 1)], Some(2));
    assert_eq!(older.len(), 1);
    assert_eq!(older[0].layout_version, 2);

    assert!(newer_for(&newest, &[version("timers", 2)], Some(2)).is_empty());
    assert!(newer_for(&newest, &[version("lists", 1)], Some(2)).is_empty());
    assert!(newer_for(&newest, &[version("timers", 1)], None).is_empty());
    assert!(newer_for(&newest, &[version("timers", 1)], Some(1)).is_empty());
}

/// The updates waiting on a connection's channel.
fn received(commands: &mut UnboundedReceiver<Command>) -> Vec<LayoutUpdate> {
    let mut updates = Vec::new();
    while let Ok(command) = commands.try_recv() {
        let Command::Send(envelope) = command else {
            panic!("expected Command::Send");
        };
        updates.push(envelope.decode::<LayoutUpdate>().unwrap().unwrap());
    }
    updates
}

#[test]
fn held_with_a_screen_twice_sends_one_update_and_a_catalog_change_is_used() {
    let service = LayoutService::new(Database::open_in_memory().unwrap()).unwrap();
    assert!(service.publish(layout("timers", 3, 2)).unwrap());

    let (commands, mut received_updates) = unbounded_channel();
    let updates = service.held(
        1,
        commands,
        Some(2),
        vec![version("timers", 1), version("timers", 2)],
    );
    assert_eq!(updates.len(), 1);

    // The device's catalog drops below the next layout's floor: no push.
    service.catalog_changed(1, Some(1));
    assert!(service.publish(layout("timers", 4, 2)).unwrap());
    assert!(received(&mut received_updates).is_empty());

    // It rises again: the next publish reaches it.
    service.catalog_changed(1, Some(2));
    assert!(service.publish(layout("timers", 5, 2)).unwrap());
    let pushed = received(&mut received_updates);
    assert_eq!(pushed.len(), 1);
    assert_eq!(pushed[0].layout_version, 5);
}

#[test]
fn publish_keeps_only_a_higher_version_and_pushes_to_older_holders() {
    let db = Database::open_in_memory().unwrap();
    let service = LayoutService::new(db.clone()).unwrap();

    assert!(service.publish(layout("timers", 2, 2)).unwrap());
    assert!(!service.publish(layout("timers", 2, 2)).unwrap());
    assert!(!service.publish(layout("timers", 1, 1)).unwrap());
    // A new service on the same database sees the saved row.
    let reloaded = LayoutService::new(db).unwrap();
    let (commands, _keep) = unbounded_channel();
    let updates = reloaded.held(1, commands, Some(2), vec![version("timers", 1)]);
    assert_eq!(updates.len(), 1);
    assert_eq!(updates[0].layout_version, 2);

    // Two connections on v2: one meets the next catalog floor of 3, one does not.
    let (old_commands, mut old_received) = unbounded_channel();
    let (low_commands, mut low_received) = unbounded_channel();
    assert!(
        service
            .held(1, old_commands, Some(3), vec![version("timers", 2)])
            .is_empty()
    );
    assert!(
        service
            .held(3, low_commands, Some(2), vec![version("timers", 2)])
            .is_empty()
    );

    assert!(service.publish(layout("timers", 4, 3)).unwrap());
    let pushed = received(&mut old_received);
    assert_eq!(pushed.len(), 1);
    assert_eq!(pushed[0].layout_version, 4);
    assert_eq!(pushed[0].a2ui_layout, json!({ "version": 4 }));
    assert!(received(&mut low_received).is_empty());

    // A connection that holds the newest gets nothing, now or at a repeat publish.
    let (new_commands, mut new_received) = unbounded_channel();
    assert!(
        service
            .held(2, new_commands, Some(3), vec![version("timers", 4)])
            .is_empty()
    );
    assert!(!service.publish(layout("timers", 4, 3)).unwrap());
    assert!(received(&mut new_received).is_empty());

    // The old connection now holds v4: a later publish of v4 does nothing.
    assert!(!service.publish(layout("timers", 4, 3)).unwrap());
    assert!(received(&mut old_received).is_empty());
}
