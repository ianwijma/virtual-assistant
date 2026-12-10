use heem_protocol::layouts::ScreenLayoutVersion;
use serde_json::json;

use super::{LayoutService, ScreenLayout};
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

#[test]
fn held_answers_only_a_newer_layout_the_catalog_can_show() {
    let service = LayoutService::new(Database::open_in_memory().unwrap()).unwrap();
    service.publish(layout("timers", 2, 2)).unwrap();

    let older = service.held(Some(2), vec![version("timers", 1)]);
    assert_eq!(older.len(), 1);
    assert_eq!(older[0].layout_version, 2);
    assert_eq!(older[0].a2ui_layout, json!({ "version": 2 }));

    assert!(service.held(Some(2), vec![version("timers", 2)]).is_empty());
    assert!(service.held(Some(2), vec![version("lists", 1)]).is_empty());
    assert!(service.held(None, vec![version("timers", 1)]).is_empty());
    assert!(service.held(Some(1), vec![version("timers", 1)]).is_empty());
}

#[test]
fn held_with_a_screen_twice_sends_one_update() {
    let service = LayoutService::new(Database::open_in_memory().unwrap()).unwrap();
    service.publish(layout("timers", 3, 2)).unwrap();

    let updates = service.held(Some(2), vec![version("timers", 1), version("timers", 2)]);
    assert_eq!(updates.len(), 1);
    // The highest reported version counts.
    assert!(
        service
            .held(Some(2), vec![version("timers", 3), version("timers", 1)])
            .is_empty()
    );
}

#[test]
fn publish_keeps_only_a_higher_version_and_survives_a_reload() {
    let db = Database::open_in_memory().unwrap();
    let service = LayoutService::new(db.clone()).unwrap();

    assert!(service.publish(layout("timers", 2, 2)).unwrap());
    assert!(!service.publish(layout("timers", 2, 2)).unwrap());
    assert!(!service.publish(layout("timers", 1, 1)).unwrap());

    let reloaded = LayoutService::new(db).unwrap();
    let updates = reloaded.held(Some(2), vec![version("timers", 1)]);
    assert_eq!(updates.len(), 1);
    assert_eq!(updates[0].layout_version, 2);
}

#[test]
fn publish_built_in_stores_only_the_newer_layouts() {
    let service = LayoutService::new(Database::open_in_memory().unwrap()).unwrap();
    service.publish(layout("timers", 3, 1)).unwrap();

    service
        .publish_built_in(vec![layout("timers", 2, 1), layout("lists", 1, 1)])
        .unwrap();

    // The older built-in layout of timers did not replace the stored v3.
    let timers = service.held(Some(1), vec![version("timers", 2)]);
    assert_eq!(timers[0].layout_version, 3);
    assert_eq!(service.held(Some(1), vec![version("lists", 0)]).len(), 1);
}
