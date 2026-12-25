//! The admin's read of every list with its lines. Admins only. Private lists
//! are included (decision 1393). And the read of the names of the household's
//! own lists, which leaves the private ones alone.

use std::collections::{BTreeSet, HashSet};

use heem_core::lists::kind_name;
use heem_core::ports::PortError;
use heem_core::ports::permission::{Actor, Owner};
use heem_protocol::admin::AdminRefusedReason;
use heem_protocol::admin_logs::AdminAccessKind;
use heem_protocol::lists::{
    HouseholdList, HouseholdListLine, HouseholdListName, HouseholdListNames,
    HouseholdListNamesRead, HouseholdLists, HouseholdListsRead,
};
use heem_protocol::{Envelope, Message, ids::PersonId};

use super::Admin;
use super::permit::admin_only;

impl Admin {
    pub(super) fn handle_lists(
        &self,
        actor: &Actor,
        envelope: &Envelope,
    ) -> Result<bool, PortError> {
        if !admin_only(actor) {
            self.deny(actor, envelope.id, "only an admin may read every list");
            return Ok(true);
        }
        if envelope.kind == HouseholdListNamesRead::TYPE {
            if self.decode::<HouseholdListNamesRead>(envelope).is_some() {
                self.reply_list_names(actor, envelope);
            }
            return Ok(true);
        }
        if self.decode::<HouseholdListsRead>(envelope).is_none() {
            return Ok(true);
        }
        match self.household_lists() {
            Ok(lists) => {
                // One access entry for each person whose private lists are shown.
                let owners: BTreeSet<&PersonId> = lists
                    .iter()
                    .filter_map(|list| list.owner.as_ref())
                    .collect();
                // No entry, no private reply.
                if let Err(error) =
                    self.access_log
                        .note_all(actor, owners, AdminAccessKind::Read, &envelope.kind)
                {
                    tracing::warn!("cannot write the access entries: {error}");
                    self.refuse(
                        actor,
                        envelope.id,
                        AdminRefusedReason::ServiceFailed,
                        Some("the lists cannot be read".to_string()),
                    );
                    return Ok(true);
                }
                self.reply(actor, envelope.id, &HouseholdLists { lists });
            }
            Err(error) => {
                tracing::warn!("cannot read the lists: {error}");
                self.refuse(
                    actor,
                    envelope.id,
                    AdminRefusedReason::ServiceFailed,
                    Some("the lists cannot be read".to_string()),
                );
            }
        }
        Ok(true)
    }

    /// The names of the household's own lists. Nobody's private list is read,
    /// so no access entry is written.
    fn reply_list_names(&self, actor: &Actor, envelope: &Envelope) {
        match self.list_store.visible_lists(None) {
            Ok(lists) => {
                let lists = lists
                    .into_iter()
                    .map(|list| HouseholdListName {
                        list_id: list.id,
                        list_name: list.name,
                    })
                    .collect();
                self.reply(actor, envelope.id, &HouseholdListNames { lists });
            }
            Err(error) => {
                tracing::warn!("cannot read the names of the lists: {error}");
                self.refuse(
                    actor,
                    envelope.id,
                    AdminRefusedReason::ServiceFailed,
                    Some("the lists cannot be read".to_string()),
                );
            }
        }
    }

    /// Every list with its lines.
    ///
    /// The list store has no read of all lists, and its folder is not this
    /// thread's. So read the household's lists (`visible_lists(None)`) and the
    /// private lists of every person (`visible_lists(Some(person))`), and drop
    /// the lists seen twice by id.
    fn household_lists(&self) -> Result<Vec<HouseholdList>, PortError> {
        let mut summaries = self.list_store.visible_lists(None)?;
        for person in self.identity.list_people()? {
            summaries.extend(self.list_store.visible_lists(Some(&person.id))?);
        }
        let mut seen = HashSet::new();
        summaries.retain(|summary| seen.insert(summary.id.clone()));
        summaries
            .into_iter()
            .map(|summary| {
                let lines = self
                    .list_store
                    .items(&summary.id)?
                    .into_iter()
                    .map(|line| HouseholdListLine {
                        item_id: line.id,
                        item_text: line.text,
                        ticked: line.done,
                        added_by: line.added_by,
                        added_at: line.added_at,
                    })
                    .collect();
                Ok(HouseholdList {
                    list_id: summary.id,
                    list_name: summary.name,
                    list_kind: kind_name(summary.kind).to_string(),
                    owner: match summary.owner {
                        Owner::Person(person) => Some(PersonId(person.0)),
                        Owner::Household => None,
                    },
                    may_make_private: false,
                    lines,
                })
            })
            .collect()
    }
}
