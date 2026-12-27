//! Lists through the real database: the tool's changes reach a second device, and a
//! change made while a device was cut off is kept.

use std::sync::Arc;

use futures::executor::block_on;
use heem_core::fakes::{FakeClock, memory_sync_stores};
use heem_core::lists::{ListView, add_item_change, change_item_change};
use heem_core::ports::PortError;
use heem_core::ports::event_log::{Appended, EventLog, NewEvent};
use heem_core::ports::lists::Lists;
use heem_core::ports::permission::Actor;
use heem_core::ports::tool::{Tool, ToolContext};
use heem_core::sync::{SyncClient, SyncSession};
use heem_modules::AddListItem;
use heem_protocol::ids::{
    AssistantId, ChangeId, DeviceId, ListId, LogId, PersonId, Seq, Timestamp, Version,
};
use heem_protocol::sync::Events;
use serde_json::{Value, json};

use super::{ListService, ListsEventLog, SqliteListStore};
use crate::db::Database;
use crate::db::devices::{DeviceAccess, MemoryDevices};
use crate::db::event_log::SqliteEventLog;

struct World {
    db: Database,
    log: Arc<ListsEventLog>,
    shares: Arc<SqliteEventLog>,
    service: Arc<ListService>,
    tools: Vec<Arc<dyn Tool>>,
    context: ToolContext,
}

fn world() -> World {
    world_with_people(&[])
}

fn world_with_people(people: &[&str]) -> World {
    let db = Database::open_in_memory().unwrap();
    add_people(&db, people);
    let devices = Arc::new(MemoryDevices::new());
    devices.set(device("b"), Some(DeviceAccess::Household));
    for id in people {
        let access = DeviceAccess::Personal(PersonId(id.to_string()));
        devices.set(device(&format!("{id}-phone")), Some(access));
    }
    let clock = Arc::new(FakeClock::new(Timestamp(1000)));
    let inner = Arc::new(SqliteEventLog::new(db.clone(), devices, clock.clone()));
    let store = Arc::new(SqliteListStore::new(db.clone(), clock));
    let service = Arc::new(ListService::new(store));
    let log = Arc::new(ListsEventLog::new(inner.clone(), service.clone()));
    let mut tools = heem_modules::lists::tools(service.clone());
    tools.push(Arc::new(AddListItem::new(service.clone())));
    let context = ToolContext {
        actor: Actor {
            device: device("tool-device"),
            person: None,
            role: None,
        },
        assistant: AssistantId("assistant-1".to_string()),
        capabilities: Default::default(),
    };
    World {
        db,
        log,
        shares: inner,
        service,
        tools,
        context,
    }
}

fn device(id: &str) -> DeviceId {
    DeviceId(id.to_string())
}

impl World {
    async fn tool(&self, name: &str, args: Value) -> Value {
        self.tool_as(None, name, args).await.unwrap()
    }

    /// Call a tool as this person, or as a guest.
    async fn tool_as(
        &self,
        person: Option<&str>,
        name: &str,
        args: Value,
    ) -> Result<Value, PortError> {
        let tool = self
            .tools
            .iter()
            .find(|tool| tool.spec().name == name)
            .unwrap();
        let mut context = self.context.clone();
        context.actor.person = person.map(|id| PersonId(id.to_string()));
        // As the gateway does for a tool that asks for an approval, given at once.
        let args = match tool.spec().approval {
            Some(_) => tool.settle_arguments(&context, args).await?,
            None => args,
        };
        tool.call(&context, args).await
    }

    fn session(&self) -> SyncSession {
        SyncSession::new(self.log.clone(), self.log.clone(), device("b"), None)
    }

    /// A session of a person's own phone.
    fn phone_session(&self, person: &str) -> SyncSession {
        let phone = device(&format!("{person}-phone"));
        let person = Some(PersonId(person.to_string()));
        SyncSession::new(self.log.clone(), self.log.clone(), phone, person)
            .with_shared_history(self.shares.clone())
    }

    async fn list_id(&self) -> ListId {
        let lists = self.service.lists(&self.context.actor).await.unwrap();
        lists[0].id.clone()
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
        client.on_push_result(result).await.unwrap();
        let new = session.new_events().await.unwrap();
        receive(client, session, new).await;
    }
}

async fn view_of(client: &SyncClient) -> ListView {
    ListView::from_events(client.events(&LogId::Household, Seq(0)).await.unwrap())
}

fn texts(items: &[heem_core::ports::lists::ListItem]) -> Vec<(String, bool)> {
    items
        .iter()
        .map(|item| (item.text.clone(), item.done))
        .collect()
}

#[test]
fn an_item_added_by_the_tool_shows_on_a_second_device_and_an_offline_change_is_kept() {
    block_on(async {
        let w = world();
        w.tool("lists.create_list", json!({ "name": "Shopping" }))
            .await;
        let list = w.list_id().await;

        // Device b connects and keeps its session; the tool then adds milk, which is
        // delivered live.
        let b = SyncClient::new(memory_sync_stores());
        let mut session = w.session();
        connect(&b, &mut session).await;
        let milk = w
            .tool(
                "lists.add_item",
                json!({ "list": "shopping", "text": "milk" }),
            )
            .await["item"]
            .as_str()
            .unwrap()
            .to_string();
        let new = session.new_events().await.unwrap();
        receive(&b, &mut session, new).await;
        let view = view_of(&b).await;
        assert_eq!(view.list_named("Shopping").unwrap().items.len(), 1);
        let seen = view.item(&list, &milk).unwrap();
        assert_eq!(seen.text, "milk");
        assert!(!seen.ticked);
        drop(session);

        // Device b is cut off (its session is dropped): it ticks milk and adds eggs. Meanwhile the tool adds bread.
        b.change(change_item_change(
            ChangeId("b-tick".to_string()),
            LogId::Household,
            &list,
            &milk,
            None,
            Some(true),
            seen.version,
            None,
        ))
        .await
        .unwrap();
        b.change(add_item_change(
            ChangeId("b-eggs".to_string()),
            LogId::Household,
            &list,
            "item-b-eggs",
            "eggs",
        ))
        .await
        .unwrap();
        w.tool(
            "lists.add_item",
            json!({ "list": "Shopping", "text": "bread" }),
        )
        .await;

        // Device b reconnects.
        connect(&b, &mut w.session()).await;

        let on_server = w.service.items(&w.context.actor, &list).await.unwrap();
        let expected = vec![
            ("milk".to_string(), true),
            ("bread".to_string(), false),
            ("eggs".to_string(), false),
        ];
        assert_eq!(texts(&on_server), expected);
        let view = view_of(&b).await;
        let shown: Vec<(String, bool)> = view
            .list_named("Shopping")
            .unwrap()
            .items
            .iter()
            .map(|item| (item.text.clone(), item.ticked))
            .collect();
        assert_eq!(shown, expected);
        assert!(b.waiting().await.unwrap().is_empty());
    });
}

#[test]
fn the_shopping_list_is_made_once() {
    block_on(async {
        let w = world();
        w.service.create_household_shopping().unwrap();
        w.service.create_household_shopping().unwrap();
        let lists = w.service.lists(&w.context.actor).await.unwrap();
        assert_eq!(lists.len(), 1);
        assert_eq!(lists[0].name, "Shopping");
        let events = w
            .log
            .read(&device("b"), &LogId::Household, Seq(0), 100)
            .await
            .unwrap();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].kind, "list.created");
    });
}

#[test]
fn a_device_edit_that_does_not_say_what_it_saw_is_refused() {
    block_on(async {
        let w = world();
        w.tool("lists.create_list", json!({ "name": "Shopping" }))
            .await;
        let milk = w
            .tool(
                "lists.add_item",
                json!({ "list": "Shopping", "text": "milk" }),
            )
            .await["item"]
            .as_str()
            .unwrap()
            .to_string();
        let list = w.list_id().await;
        let b = SyncClient::new(memory_sync_stores());
        connect(&b, &mut w.session()).await;

        let mut blind = change_item_change(
            ChangeId("b-blind".to_string()),
            LogId::Household,
            &list,
            &milk,
            None,
            Some(true),
            Version(0),
            None,
        );
        blind.based_on = None;
        b.change(blind).await.unwrap();
        connect(&b, &mut w.session()).await;

        let on_server = w.service.items(&w.context.actor, &list).await.unwrap();
        assert_eq!(texts(&on_server), vec![("milk".to_string(), false)]);
    });
}

#[test]
fn a_list_record_key_on_another_kind_of_event_is_refused() {
    block_on(async {
        let w = world();
        let event = NewEvent {
            change: None,
            kind: "note.something".to_string(),
            record_key: Some("list:list-1".to_string()),
            based_on: None,
            creates_record: false,
            by: None,
            data: json!({}),
        };
        let appended = w.log.append(&LogId::Household, event).await.unwrap();
        assert!(matches!(appended, Appended::Refused { .. }));
    });
}

#[test]
fn the_first_change_to_an_item_stands() {
    block_on(async {
        let w = world();
        w.tool("lists.create_list", json!({ "name": "Shopping" }))
            .await;
        let milk = w
            .tool(
                "lists.add_item",
                json!({ "list": "Shopping", "text": "milk" }),
            )
            .await["item"]
            .as_str()
            .unwrap()
            .to_string();
        let list = w.list_id().await;
        let b = SyncClient::new(memory_sync_stores());
        connect(&b, &mut w.session()).await;
        let seen: Version = view_of(&b).await.item(&list, &milk).unwrap().version;

        // Device b ticks milk while cut off; the tool rewords it first.
        b.change(change_item_change(
            ChangeId("b-tick".to_string()),
            LogId::Household,
            &list,
            &milk,
            None,
            Some(true),
            seen,
            None,
        ))
        .await
        .unwrap();
        w.tool(
            "lists.change_item",
            json!({ "list_name": "Shopping", "item_text": "milk", "new_text": "oat milk" }),
        )
        .await;
        connect(&b, &mut w.session()).await;

        let on_server = w.service.items(&w.context.actor, &list).await.unwrap();
        assert_eq!(texts(&on_server), vec![("oat milk".to_string(), false)]);
        let view = view_of(&b).await;
        assert_eq!(view.item(&list, &milk).unwrap().text, "oat milk");
        assert!(!view.item(&list, &milk).unwrap().ticked);

        // A refusal carries the item as it is now.
        let stale = NewEvent {
            change: Some(ChangeId("b-late".to_string())),
            kind: "list.item_changed".to_string(),
            record_key: Some(format!("list:{}/item:{milk}", list.0)),
            based_on: Some(seen),
            creates_record: false,
            by: None,
            data: json!({ "list_id": list.0, "item_id": milk, "ticked": true }),
        };
        let Appended::Refused { current, .. } =
            w.log.append(&LogId::Household, stale).await.unwrap()
        else {
            panic!("a stale edit must be refused");
        };
        assert_eq!(
            current,
            Some(json!({
                "list_id": list.0, "item_id": milk, "item_text": "oat milk", "ticked": false
            }))
        );
    });
}

#[test]
fn a_zero_base_edit_stands_only_with_the_add_that_was_accepted() {
    block_on(async {
        let w = world();
        w.tool("lists.create_list", json!({ "name": "Shopping" }))
            .await;
        let list = w.list_id().await;
        let b = SyncClient::new(memory_sync_stores());
        let c = SyncClient::new(memory_sync_stores());
        connect(&b, &mut w.session()).await;
        connect(&c, &mut w.session()).await;

        // Both are offline and add the same item id with different texts. c also ticks
        // its own add.
        b.change(add_item_change(
            ChangeId("b-add".to_string()),
            LogId::Household,
            &list,
            "item-same",
            "milk",
        ))
        .await
        .unwrap();
        c.change(add_item_change(
            ChangeId("c-add".to_string()),
            LogId::Household,
            &list,
            "item-same",
            "oat milk",
        ))
        .await
        .unwrap();
        c.change(change_item_change(
            ChangeId("c-tick".to_string()),
            LogId::Household,
            &list,
            "item-same",
            None,
            Some(true),
            Version(0),
            Some(ChangeId("c-add".to_string())),
        ))
        .await
        .unwrap();

        // b reconnects first, so its add is accepted; then c.
        connect(&b, &mut w.session()).await;
        connect(&c, &mut w.session()).await;

        let on_server = w.service.items(&w.context.actor, &list).await.unwrap();
        assert_eq!(texts(&on_server), vec![("milk".to_string(), false)]);
    });
}

#[test]
fn an_edit_based_on_a_future_version_is_refused() {
    block_on(async {
        let w = world();
        w.tool("lists.create_list", json!({ "name": "Shopping" }))
            .await;
        let milk = w
            .tool(
                "lists.add_item",
                json!({ "list": "Shopping", "text": "milk" }),
            )
            .await["item"]
            .as_str()
            .unwrap()
            .to_string();
        let list = w.list_id().await;
        let b = SyncClient::new(memory_sync_stores());
        connect(&b, &mut w.session()).await;
        let seen = view_of(&b).await.item(&list, &milk).unwrap().version;
        b.change(change_item_change(
            ChangeId("b-future".to_string()),
            LogId::Household,
            &list,
            &milk,
            None,
            Some(true),
            Version(seen.0 + 50),
            None,
        ))
        .await
        .unwrap();
        connect(&b, &mut w.session()).await;
        let on_server = w.service.items(&w.context.actor, &list).await.unwrap();
        assert_eq!(texts(&on_server), vec![("milk".to_string(), false)]);
    });
}

#[test]
fn a_second_create_of_a_list_shows_what_stands() {
    block_on(async {
        let w = world();
        w.service.create_household_shopping().unwrap();
        let again = NewEvent {
            change: Some(ChangeId("b-create".to_string())),
            kind: "list.created".to_string(),
            record_key: Some("list:list-shopping".to_string()),
            based_on: None,
            creates_record: false,
            by: None,
            data: json!({
                "list_id": "list-shopping", "list_name": "Other", "list_kind": "note"
            }),
        };
        let Appended::Refused { current, version } =
            w.log.append(&LogId::Household, again).await.unwrap()
        else {
            panic!("a second create must be refused");
        };
        assert_eq!(version, Version(1));
        assert_eq!(
            current,
            Some(json!({
                "list_id": "list-shopping", "list_name": "Shopping", "list_kind": "checklist"
            }))
        );
    });
}

#[test]
fn an_item_added_and_ticked_offline_keeps_both() {
    block_on(async {
        let w = world();
        w.tool("lists.create_list", json!({ "name": "Shopping" }))
            .await;
        let list = w.list_id().await;
        let b = SyncClient::new(memory_sync_stores());
        connect(&b, &mut w.session()).await;

        // Offline, b adds eggs and ticks them. It never saw eggs from the server.
        let view = view_of(&b).await;
        b.change(add_item_change(
            ChangeId("b-eggs".to_string()),
            LogId::Household,
            &list,
            "item-b-eggs",
            "eggs",
        ))
        .await
        .unwrap();
        b.change(change_item_change(
            ChangeId("b-eggs-tick".to_string()),
            LogId::Household,
            &list,
            "item-b-eggs",
            None,
            Some(true),
            view.base_for(&list, "item-b-eggs"),
            Some(ChangeId("b-eggs".to_string())),
        ))
        .await
        .unwrap();
        connect(&b, &mut w.session()).await;

        let on_server = w.service.items(&w.context.actor, &list).await.unwrap();
        assert_eq!(texts(&on_server), vec![("eggs".to_string(), true)]);
        let shown = view_of(&b).await;
        assert!(shown.item(&list, "item-b-eggs").unwrap().ticked);
        assert!(b.waiting().await.unwrap().is_empty());

        // A `Version(0)` edit after someone else changed the item is refused.
        let edit = |change: &str, based_on: Option<Version>, text: Option<&str>, ticked| NewEvent {
            change: Some(ChangeId(change.to_string())),
            kind: "list.item_changed".to_string(),
            record_key: Some(format!("list:{}/item:item-x", list.0)),
            based_on,
            creates_record: false,
            by: None,
            data: json!({ "list_id": list.0, "item_id": "item-x", "item_text": text, "ticked": ticked }),
        };
        let added = NewEvent {
            change: Some(ChangeId("x-add".to_string())),
            kind: "list.item_added".to_string(),
            record_key: Some(format!("list:{}/item:item-x", list.0)),
            based_on: None,
            creates_record: false,
            by: None,
            data: json!({ "list_id": list.0, "item_id": "item-x", "item_text": "jam" }),
        };
        let Appended::Stored(added_at) = w.log.append(&LogId::Household, added).await.unwrap()
        else {
            panic!("the add must be stored");
        };
        let reworded = edit("x-reword", Some(Version(added_at.0)), Some("jelly"), None);
        assert!(matches!(
            w.log.append(&LogId::Household, reworded).await.unwrap(),
            Appended::Stored(_)
        ));
        let late = edit("x-tick", Some(Version(0)), None, Some(true));
        assert!(matches!(
            w.log.append(&LogId::Household, late).await.unwrap(),
            Appended::Refused { .. }
        ));
    });
}

#[test]
fn the_tool_removes_only_the_item_named_and_puts_it_back_with_its_tick() {
    block_on(async {
        let w = world();
        w.tool("lists.create_list", json!({ "name": "Shopping" }))
            .await;
        for text in ["oat milk", "eggs"] {
            w.tool(
                "lists.add_item",
                json!({ "list": "Shopping", "text": text }),
            )
            .await;
        }
        w.tool(
            "lists.change_item",
            json!({ "list_name": "Shopping", "item_text": "oat milk", "ticked": true }),
        )
        .await;
        let list = w.list_id().await;
        let b = SyncClient::new(memory_sync_stores());
        connect(&b, &mut w.session()).await;

        // A close name removes nothing, and the error names what is there.
        let remove = |text: &str| json!({ "list_name": "shopping", "item_text": text });
        let close = w
            .tool_as(None, "lists.remove_item", remove("milk"))
            .await
            .unwrap_err();
        assert!(close.to_string().contains("oat milk"), "{close}");
        assert_eq!(
            w.service
                .items(&w.context.actor, &list)
                .await
                .unwrap()
                .len(),
            2
        );

        // A guest may remove from a household list, and the devices see it.
        let mut removed = w.tool("lists.remove_item", remove("Oat milk")).await;
        assert_eq!(removed["removed_text"], "oat milk");
        connect(&b, &mut w.session()).await;
        let view = view_of(&b).await;
        assert_eq!(view.list_named("Shopping").unwrap().items.len(), 1);

        // The result of the removal is all that putting it back needs.
        removed.as_object_mut().unwrap().remove("list");
        w.tool("lists.put_back_item", removed.clone()).await;
        // Asked twice, it comes back once.
        let again = w.tool("lists.put_back_item", removed).await;
        assert!(again["notice"].is_string());
        let on_server = w.service.items(&w.context.actor, &list).await.unwrap();
        assert_eq!(
            texts(&on_server),
            vec![("eggs".to_string(), false), ("oat milk".to_string(), true)]
        );
    });
}

#[test]
fn the_tool_asks_when_no_item_or_more_than_one_fits_and_finds_an_untidy_text() {
    block_on(async {
        let w = world();
        w.tool("lists.create_list", json!({ "name": "Shopping" }))
            .await;
        for text in [" Éclairs ", "berry", "milk", "Milk"] {
            w.tool(
                "lists.add_item",
                json!({ "list": "Shopping", "text": text }),
            )
            .await;
        }
        let list = w.list_id().await;
        let remove = |text: &str| json!({ "list_name": "Shopping", "item_text": text });

        // "berries" is no part of "berry", nor the other way round.
        for (text, candidate) in [("berries", "berry"), ("milk", "item-")] {
            let error = w
                .tool_as(None, "lists.remove_item", remove(text))
                .await
                .unwrap_err()
                .message;
            assert!(error.starts_with("nothing is removed"), "{error}");
            assert!(error.contains(candidate), "{error}");
            assert!(error.contains("Ask the person"), "{error}");
        }
        w.tool("lists.remove_item", remove("éclairs")).await;

        // One of the two is removed and comes back, though the other is still there.
        let items = w.service.items(&w.context.actor, &list).await.unwrap();
        assert_eq!(items.len(), 3);
        let second = &items[2].id;
        let removed = w
            .tool(
                "lists.remove_item",
                json!({ "list_name": "Shopping", "item_id": second }),
            )
            .await;
        w.tool("lists.put_back_item", removed.clone()).await;
        w.tool("lists.put_back_item", removed).await;
        let items = w.service.items(&w.context.actor, &list).await.unwrap();
        let names: Vec<&str> = items.iter().map(|item| item.text.as_str()).collect();
        assert_eq!(names, ["berry", "milk", "Milk"]);
    });
}

#[test]
fn only_a_known_person_renames_a_list_and_not_to_a_name_they_already_see() {
    block_on(async {
        let w = world_with_people(&["ada", "sam"]);
        for name in ["Shopping", "Garden"] {
            w.tool("lists.create_list", json!({ "name": name })).await;
        }
        w.tool_as(
            Some("sam"),
            "lists.create_list",
            json!({ "name": "Presents", "private": true }),
        )
        .await
        .unwrap();
        let rename = |from: &str, to: &str| json!({ "list_name": from, "new_name": to });

        let as_guest = w
            .tool_as(None, "lists.rename_list", rename("Garden", "Yard"))
            .await;
        assert!(as_guest.is_err());
        let taken = w
            .tool_as(
                Some("ada"),
                "lists.rename_list",
                rename("Garden", "shopping"),
            )
            .await;
        assert!(taken.is_err());
        // Another person's private list is not there for Ada: she hears the same as for a
        // list that does not exist.
        for tool in ["lists.rename_list", "lists.remove_item"] {
            let mut heard = Vec::new();
            for name in ["Presents", "Nowhere"] {
                let args = json!({ "list_name": name, "new_name": "Mine", "item_text": "book" });
                let error = w.tool_as(Some("ada"), tool, args).await.unwrap_err();
                heard.push((error.kind, error.message.replace(name, "?")));
            }
            assert_eq!(heard[0], heard[1]);
        }
        w.tool_as(
            Some("ada"),
            "lists.rename_list",
            rename("garden", " Presents "),
        )
        .await
        .unwrap();

        let b = SyncClient::new(memory_sync_stores());
        connect(&b, &mut w.session()).await;
        let view = view_of(&b).await;
        assert!(view.list_named("Presents").is_some());
        assert!(view.list_named("Garden").is_none());
    });
}

#[test]
fn a_list_is_shared_to_look_at_then_to_change_and_goes_when_the_share_ends() {
    block_on(async {
        let w = world_with_people(&["ada", "sam", "jo"]);
        let ada = Some("ada");
        let made = json!({ "name": "Gifts", "private": true });
        w.tool_as(ada, "lists.create_list", made).await.unwrap();
        let book = json!({ "list": "Gifts", "text": "book" });
        w.tool_as(ada, "lists.add_item", book).await.unwrap();
        let share = |may_change: bool| json!({ "list_name": "gifts", "person_name": "Sam", "may_change": may_change });
        w.tool_as(ada, "lists.share_list", share(false))
            .await
            .unwrap();

        // Sam's phone gets the list with its item, and Jo's does not.
        let theirs = LogId::Person(PersonId("ada".to_string()));
        let view = async |client: &SyncClient| {
            ListView::from_events(client.events(&theirs, Seq(0)).await.unwrap())
        };
        let (phone, other) = (
            SyncClient::new(memory_sync_stores()),
            SyncClient::new(memory_sync_stores()),
        );
        let mut session = w.phone_session("sam");
        connect(&phone, &mut session).await;
        connect(&other, &mut w.phone_session("jo")).await;
        assert!(view(&other).await.lists().is_empty());
        let list = view(&phone).await.list_named("Gifts").unwrap().clone();
        assert_eq!(list.items.len(), 1);

        // To look at: neither the phone nor the assistant changes it for Sam.
        let tick = |id: &str, version: Version| {
            let change = change_item_change(
                ChangeId(id.to_string()),
                theirs.clone(),
                &list.id,
                &list.items[0].id,
                None,
                Some(true),
                version,
                None,
            );
            heem_core::lists::view::with_based_on_log(change, Some(theirs.clone()))
        };
        let version = list.items[0].version;
        let push = |change| heem_protocol::sync::Push {
            changes: vec![change],
        };
        let result = session.on_push(push(tick("t1", version))).await.unwrap();
        assert_eq!(result.refused.len(), 1);
        let pen = || json!({ "list": "Gifts", "text": "pen" });
        let sam = Some("sam");
        assert!(w.tool_as(sam, "lists.add_item", pen()).await.is_err());

        // To change: both do. The name stays the owner's.
        w.tool_as(ada, "lists.share_list", share(true))
            .await
            .unwrap();
        let result = session.on_push(push(tick("t2", version))).await.unwrap();
        assert_eq!(result.accepted.len(), 1, "{result:?}");
        w.tool_as(sam, "lists.add_item", pen()).await.unwrap();
        let rename = json!({ "list_name": "Gifts", "new_name": "Mine" });
        assert!(w.tool_as(sam, "lists.rename_list", rename).await.is_err());
        let again = json!({ "list_name": "Gifts", "person_name": "Jo" });
        assert!(w.tool_as(sam, "lists.share_list", again).await.is_err());
        let new = session.new_events().await.unwrap();
        receive(&phone, &mut session, new).await;
        let list_now = view(&phone).await.list_named("Gifts").unwrap().clone();
        assert!(list_now.items[0].ticked);
        assert_eq!(list_now.items.len(), 2);

        // The share ends while a change of Sam's waits on the phone: the change is
        // refused, and the list goes.
        let stop = json!({ "list_name": "Gifts", "person_name": "Sam" });
        w.tool_as(ada, "lists.stop_sharing_list", stop)
            .await
            .unwrap();
        phone
            .change(tick("t3", list_now.items[0].version))
            .await
            .unwrap();
        connect(&phone, &mut w.phone_session("sam")).await;
        assert!(view(&phone).await.lists().is_empty());
        assert!(phone.waiting().await.unwrap().is_empty());
        let read = json!({ "list_name": "Gifts" });
        assert!(w.tool_as(sam, "lists.read_list", read).await.is_err());
        let left = json!({ "list_name": "Gifts" });
        let left = w.tool_as(ada, "lists.read_list", left).await.unwrap();
        assert_eq!(left["items"].as_array().unwrap().len(), 2);
    });
}

#[test]
fn an_approved_share_goes_to_the_person_it_was_asked_for_whoever_has_the_name_now() {
    block_on(async {
        let w = world_with_people(&["ada", "sam", "jo"]);
        let made = json!({ "name": "Gifts", "private": true });
        let made = w
            .tool_as(Some("ada"), "lists.create_list", made)
            .await
            .unwrap();
        let list = ListId(made["list_id"].as_str().unwrap().to_string());
        let mut tools = w.tools.iter();
        let tool = tools
            .find(|tool| tool.spec().name == "lists.share_list")
            .unwrap();
        let mut context = w.context.clone();
        context.actor.person = Some(PersonId("ada".to_string()));
        let asked = json!({ "list_name": "gifts", "person_name": "SAM" });
        let settled = tool.settle_arguments(&context, asked).await.unwrap();
        let read_back = tool.approval_read_back(&context, &settled).unwrap();
        assert_eq!(
            read_back,
            "Share the list “Gifts” with sam. sam can change what is on it."
        );

        // Before the answer the names change hands.
        w.db.with(|c| {
            c.execute_batch(
                "UPDATE people SET person_name = 'samuel' WHERE person_id = 'sam';
                 UPDATE people SET person_name = 'sam' WHERE person_id = 'jo';",
            )
        })
        .unwrap();
        tool.call(&context, settled.clone()).await.unwrap();
        let sees = |id: &str| {
            let person = PersonId(id.to_string());
            w.service.store.is_visible_to(&list, &person).unwrap()
        };
        assert!(sees("sam"));
        assert!(!sees("jo"));

        // Somebody who left meanwhile gets nothing.
        w.db.with(|c| {
            c.execute(
                "UPDATE people SET removed_at = 1 WHERE person_id = 'sam'",
                [],
            )
        })
        .unwrap();
        assert!(tool.call(&context, settled).await.is_err());
    });
}

#[test]
fn a_share_ends_when_the_list_goes_to_the_household_and_a_household_list_has_none() {
    block_on(async {
        let w = world_with_people(&["ada", "sam"]);
        let ada = PersonId("ada".to_string());
        let sam = PersonId("sam".to_string());
        let made = json!({ "name": "Trip", "private": true });
        let made = w
            .tool_as(Some("ada"), "lists.create_list", made)
            .await
            .unwrap();
        let list = ListId(made["list_id"].as_str().unwrap().to_string());
        let share = || json!({ "list_name": "Trip", "person_name": "Sam" });
        w.tool_as(Some("ada"), "lists.share_list", share())
            .await
            .unwrap();
        let may_change = || {
            w.service
                .store
                .may_change_shared(&list, &ada, &sam)
                .unwrap()
        };
        assert_eq!(may_change(), Some(true));

        let own = LogId::Person(ada.clone());
        let moved = heem_core::lists::move_out_list_change(
            ChangeId("move".to_string()),
            own,
            &list,
            LogId::Household,
        );
        let push = heem_protocol::sync::Push {
            changes: vec![moved],
        };
        let mut session = w.phone_session("ada");
        assert_eq!(session.on_push(push).await.unwrap().accepted.len(), 1);
        assert_eq!(may_change(), None);
        // Everybody has it now, and a guest shares nothing.
        for who in [Some("ada"), None] {
            assert!(w.tool_as(who, "lists.share_list", share()).await.is_err());
        }
    });
}

fn add_people(db: &Database, people: &[&str]) {
    db.with(|connection| {
        for person in people {
            connection.execute(
                "INSERT INTO people (person_id, person_name, email, role, invited_at) \
                 VALUES (?1, ?1, ?1 || '@example.org', 'member', 0)",
                [person],
            )?;
        }
        Ok(())
    })
    .unwrap();
}

#[test]
fn a_refusal_in_the_household_log_does_not_show_a_private_item() {
    let db = Database::open_in_memory().unwrap();
    add_people(&db, &["p1"]);
    let store = SqliteListStore::new(db, Arc::new(FakeClock::new(Timestamp(1000))));
    let private = LogId::Person(heem_protocol::ids::PersonId("p1".to_string()));
    let server_event = |kind: &str, key: &str, data: Value| NewEvent {
        change: None,
        kind: kind.to_string(),
        record_key: Some(key.to_string()),
        based_on: None,
        creates_record: false,
        by: None,
        data,
    };
    store
        .record(
            &private,
            server_event(
                "list.created",
                "list:list-p",
                json!({ "list_id": "list-p", "list_name": "Mine", "list_kind": "checklist" }),
            ),
        )
        .unwrap();
    store
        .record(
            &private,
            server_event(
                "list.item_added",
                "list:list-p/item:item-s",
                json!({ "list_id": "list-p", "item_id": "item-s", "item_text": "secret" }),
            ),
        )
        .unwrap();
    let edit = NewEvent {
        change: Some(ChangeId("h-edit".to_string())),
        kind: "list.item_changed".to_string(),
        record_key: Some("list:list-p/item:item-s".to_string()),
        based_on: Some(Version(5)),
        creates_record: false,
        by: None,
        data: json!({ "list_id": "list-p", "item_id": "item-s", "item_text": "x", "ticked": null }),
    };
    let Appended::Refused { current, .. } = store.record(&LogId::Household, edit).unwrap() else {
        panic!("the edit must be refused");
    };
    assert_eq!(current, None);
}
