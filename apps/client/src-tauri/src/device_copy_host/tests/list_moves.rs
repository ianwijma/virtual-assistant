//! Proof, on the real server: an edit the device queued while cut off, on a list that
//! moved between the household's log and its owner's, is kept when the record has not
//! changed since the device saw it and refused when someone else changed it.

use heem_core::ports::lists::Lists;
use heem_protocol::device_copy::DeviceListSaved;
use heem_protocol::ids::{ListId, Version};

use super::*;

/// What happens to the list while the device is cut off, and what the server does with
/// the tick the device made then.
struct Case {
    name: &'static str,
    /// The list is private from the start (else it starts in the household).
    starts_private: bool,
    /// The tick is kept.
    kept: bool,
}

const CASES: [Case; 3] = [
    // A tick after the first make private: the one move must not count against the tick.
    Case {
        name: "tick after the first make private",
        starts_private: false,
        kept: true,
    },
    // Private, then shared and made private again with the last move offline.
    Case {
        name: "tick after private, household, private offline",
        starts_private: false,
        kept: true,
    },
    // Someone else edits the item while the list is in the household, in between.
    Case {
        name: "stale private edit after a round trip with another edit",
        starts_private: true,
        kept: false,
    },
];

async fn saved(device: &mut Device, kind: &str, body: serde_json::Value) -> DeviceListSaved {
    let answer: DeviceListSaved = device.ui.ask(kind, body).await;
    assert!(answer.saved, "{kind} was not saved");
    answer
}

/// The version of the item in the device's copy, once it is not `not`.
async fn version_after(device: &Device, list: &ListId, item: &str, not: Version) -> Version {
    for _ in 0..100 {
        let found = device
            .store
            .stored_list_items(list)
            .unwrap()
            .into_iter()
            .find(|stored| stored.item_id == item)
            .map(|stored| stored.item_version);
        if let Some(version) = found
            && version != Version(0)
            && version != not
        {
            return version;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("the device's copy of the item stayed at {not:?}");
}

/// The version of the item in the device's copy now.
fn version_of(device: &Device, list: &ListId, item: &str) -> Version {
    device
        .store
        .stored_list_items(list)
        .unwrap()
        .into_iter()
        .find(|stored| stored.item_id == item)
        .map_or(Version(0), |stored| stored.item_version)
}

/// Time for the server's `list.moved_in` to be folded into the device's copy. The
/// numbers of the household's log and a person's log can meet, so the copy cannot be
/// watched for a change.
async fn folded() {
    tokio::time::sleep(Duration::from_millis(1500)).await;
}

async fn settled(device: &Device) {
    for _ in 0..100 {
        if OutboxStore::waiting(&*device.store)
            .await
            .unwrap()
            .is_empty()
        {
            return;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn an_edit_queued_across_list_moves_is_kept_or_refused_by_what_changed() {
    for case in CASES {
        let (server, data, sink, mut one) = one_device("desktop").await;
        let (https_port, http_port) = (server.https_addr.port(), server.http_addr.port());
        let key = server.server_key_fingerprint.clone();

        let created = saved(
            &mut one,
            "device_copy.list_create",
            json!({ "list_name": "Gifts", "list_kind": "checklist", "private": case.starts_private }),
        )
        .await;
        let list = created.list_id.clone();
        let added = saved(
            &mut one,
            "device_copy.list_item_add",
            json!({ "list_id": list, "item_text": "book" }),
        )
        .await;
        let item = added.item_id.clone().expect("the new item has an id");
        version_after(&one, &list, &item, Version(0)).await;
        let round_trip = case.name.contains("round trip");
        let offline_moves = case.name.contains("household, private");
        if offline_moves {
            // The list is private on the server, and the device has seen that.
            saved(
                &mut one,
                "device_copy.list_make_private",
                json!({ "list_id": list }),
            )
            .await;
            settled(&one).await;
            folded().await;
        }
        server.shutdown().await;

        // Cut off.
        if offline_moves {
            saved(
                &mut one,
                "device_copy.list_share",
                json!({ "list_id": list }),
            )
            .await;
            saved(
                &mut one,
                "device_copy.list_make_private",
                json!({ "list_id": list }),
            )
            .await;
        } else if !round_trip {
            saved(
                &mut one,
                "device_copy.list_make_private",
                json!({ "list_id": list }),
            )
            .await;
        }
        saved(
            &mut one,
            "device_copy.list_item_change",
            json!({ "list_id": list, "item_id": item, "ticked": true }),
        )
        .await;

        // A round trip needs the server up while this device is still away: it comes up on
        // new ports, which the device does not know, so it does not reconnect by itself.
        let (https_port, http_port) = if round_trip {
            (0, 0)
        } else {
            (https_port, http_port)
        };
        let server = restarted(data.path(), https_port, http_port).await;
        let address = format!("127.0.0.1:{}", server.https_addr.port());
        if round_trip {
            // Another device of the person shares the list, edits the item and makes the
            // list private again, before this device is back.
            let mut two = pair(&address, &key, &sink).await;
            version_after(&two, &list, &item, Version(0)).await;
            saved(
                &mut two,
                "device_copy.list_share",
                json!({ "list_id": list }),
            )
            .await;
            settled(&two).await;
            folded().await;
            let at = version_of(&two, &list, &item);
            saved(
                &mut two,
                "device_copy.list_item_change",
                json!({ "list_id": list, "item_id": item, "item_text": "gift" }),
            )
            .await;
            version_after(&two, &list, &item, at).await;
            settled(&two).await;
            saved(
                &mut two,
                "device_copy.list_make_private",
                json!({ "list_id": list }),
            )
            .await;
            settled(&two).await;
            folded().await;
        }
        one.ui.connect(&address, Some(&key)).await;
        settled(&one).await;

        let actor = server
            .state
            .identity
            .actor(&one.id, Some(&one.person))
            .unwrap();
        let items = server.state.lists.items(&actor, &list).await.unwrap();
        assert_eq!(items.len(), 1, "{}", case.name);
        if round_trip {
            assert_eq!(items[0].text, "gift", "{}", case.name);
        }
        assert_eq!(items[0].done, case.kept, "{}", case.name);
        server.shutdown().await;
    }
}
