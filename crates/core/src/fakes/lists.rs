use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use heem_protocol::ids::{ListId, Seq};

use crate::ports::PortError;
use crate::ports::clock::Clock;
use crate::ports::event_log::{EventLog, NewEvent};
use crate::ports::lists::{ListItem, ListKind, ListSummary, Lists};
use crate::ports::permission::{Actor, Owner};
use heem_protocol::ids::LogId;

/// A [`Lists`] with one household checklist, `list-shopping`.
///
/// Every added item goes into the household log as a `list.item_added` event, and the
/// items of a list are read back from those events. So an item that a device pushed
/// shows up too.
pub struct FakeLists {
    log: Arc<dyn EventLog>,
    clock: Arc<dyn Clock>,
    lists: Vec<ListSummary>,
    /// How many items this fake added itself. Their ids start with `fake-item-`.
    added: AtomicU64,
}

/// How many events are read from the log at once.
const PAGE: u32 = 100;

impl FakeLists {
    /// Lists that write their events to `log` and take the time from `clock`.
    pub fn new(log: Arc<dyn EventLog>, clock: Arc<dyn Clock>) -> Self {
        let shopping = ListSummary {
            id: ListId("list-shopping".to_string()),
            name: "Shopping".to_string(),
            kind: ListKind::Checklist,
            owner: Owner::Household,
        };
        Self {
            log,
            clock,
            lists: vec![shopping],
            added: AtomicU64::new(0),
        }
    }
}

#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
impl Lists for FakeLists {
    async fn lists(&self, _actor: &Actor) -> Result<Vec<ListSummary>, PortError> {
        Ok(self.lists.clone())
    }

    async fn add_item(
        &self,
        actor: &Actor,
        list: &ListId,
        text: &str,
    ) -> Result<ListItem, PortError> {
        // Reading the list checks that it exists, and shows which ids are taken.
        let existing = self.items(actor, list).await?;
        let id = loop {
            let number = self.added.fetch_add(1, Ordering::Relaxed) + 1;
            let id = format!("fake-item-{number}");
            if !existing.iter().any(|item| item.id == id) {
                break id;
            }
        };
        let item = ListItem {
            id,
            text: text.to_string(),
            done: false,
            added_by: actor.person.clone(),
            added_at: self.clock.now(),
        };
        let event = NewEvent {
            change: None,
            kind: "list.item_added".to_string(),
            record_key: Some(format!("list:{}/item:{}", list.0, item.id)),
            based_on: None,
            creates_record: false,
            by: item.added_by.clone(),
            data: serde_json::json!({ "list": list.0, "item": item.id, "text": item.text }),
        };
        self.log.append(&LogId::Household, event).await?;
        Ok(item)
    }

    /// The items are the `list.item_added` events of the household log, in order.
    async fn items(&self, actor: &Actor, list: &ListId) -> Result<Vec<ListItem>, PortError> {
        if !self.lists.iter().any(|summary| &summary.id == list) {
            return Err(PortError::not_found("no such list"));
        }
        let mut items = Vec::new();
        let mut after = Seq(0);
        loop {
            let page = self
                .log
                .read(&actor.device, &LogId::Household, after, PAGE)
                .await?;
            let Some(last) = page.last() else { break };
            after = last.seq;
            let full = page.len() == PAGE as usize;
            for event in page {
                let text = event.data["text"].as_str().unwrap_or_default();
                if event.kind == "list.item_added" && event.data["list"] == list.0.as_str() {
                    items.push(ListItem {
                        id: event.data["item"].as_str().unwrap_or_default().to_string(),
                        text: text.to_string(),
                        done: false,
                        added_by: event.by,
                        added_at: event.at,
                    });
                }
            }
            if !full {
                break;
            }
        }
        Ok(items)
    }
}
