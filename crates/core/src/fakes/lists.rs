use std::sync::{Arc, Mutex};

use heem_protocol::ids::ListId;

use crate::ports::PortError;
use crate::ports::clock::Clock;
use crate::ports::event_log::{EventLog, NewEvent};
use crate::ports::lists::{ListItem, ListKind, ListSummary, Lists};
use crate::ports::permission::{Actor, Owner};
use heem_protocol::ids::LogId;

/// A [`Lists`] with one household checklist, `list-shopping`.
///
/// Every added item also goes into the household log as a `list.item_added` event.
pub struct FakeLists {
    log: Arc<dyn EventLog>,
    clock: Arc<dyn Clock>,
    lists: Mutex<Vec<(ListSummary, Vec<ListItem>)>>,
}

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
            lists: Mutex::new(vec![(shopping, Vec::new())]),
        }
    }
}

#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
impl Lists for FakeLists {
    async fn lists(&self, _actor: &Actor) -> Result<Vec<ListSummary>, PortError> {
        Ok(self
            .lists
            .lock()
            .unwrap()
            .iter()
            .map(|(summary, _)| summary.clone())
            .collect())
    }

    async fn add_item(
        &self,
        actor: &Actor,
        list: &ListId,
        text: &str,
    ) -> Result<ListItem, PortError> {
        let item = {
            let mut lists = self.lists.lock().unwrap();
            let (_, items) = lists
                .iter_mut()
                .find(|(summary, _)| &summary.id == list)
                .ok_or_else(|| PortError::not_found("no such list"))?;
            let item = ListItem {
                id: format!("item-{}", items.len() + 1),
                text: text.to_string(),
                done: false,
                added_by: actor.person.clone(),
                added_at: self.clock.now(),
            };
            items.push(item.clone());
            item
        };
        let event = NewEvent {
            change: None,
            kind: "list.item_added".to_string(),
            thing: Some(format!("list:{}/item:{}", list.0, item.id)),
            based_on: None,
            by: item.added_by.clone(),
            data: serde_json::json!({ "list": list.0, "item": item.id, "text": item.text }),
        };
        self.log.append(&LogId::Household, event).await?;
        Ok(item)
    }

    async fn items(&self, _actor: &Actor, list: &ListId) -> Result<Vec<ListItem>, PortError> {
        self.lists
            .lock()
            .unwrap()
            .iter()
            .find(|(summary, _)| &summary.id == list)
            .map(|(_, items)| items.clone())
            .ok_or_else(|| PortError::not_found("no such list"))
    }
}
