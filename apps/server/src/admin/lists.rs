//! The admin's read of which lists there are, in names and counts: the
//! household's lists by name, and of a person's own lists only how many there
//! are (decision 1673). Admins only. And the read of the names of the
//! household's own lists alone.

use std::collections::BTreeSet;

use heem_core::ports::PortError;
use heem_core::ports::lists::ListSummary;
use heem_core::ports::permission::{Actor, Owner};
use heem_protocol::admin::AdminRefusedReason;
use heem_protocol::admin_logs::AdminAccessKind;
use heem_protocol::ids::PersonId;
use heem_protocol::lists::{
    HouseholdListCount, HouseholdListName, HouseholdListNames, HouseholdListNamesRead,
    HouseholdLists, HouseholdListsRead, PersonListCount,
};
use heem_protocol::{Envelope, Message};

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
        match self.names_and_counts_of_lists() {
            Ok(reply) => {
                // One access entry for each person whose private lists are counted.
                let owners: BTreeSet<&PersonId> =
                    reply.person_counts.iter().map(|one| &one.person).collect();
                // No entry, no private reply.
                if let Err(error) =
                    self.access_log
                        .note_all(actor, owners, AdminAccessKind::Read, &envelope.kind)
                {
                    tracing::warn!("cannot write the access entries: {error}");
                    self.refuse_lists(actor, envelope);
                    return Ok(true);
                }
                self.reply(actor, envelope.id, &reply);
            }
            Err(error) => {
                tracing::warn!("cannot read the lists: {error}");
                self.refuse_lists(actor, envelope);
            }
        }
        Ok(true)
    }

    fn refuse_lists(&self, actor: &Actor, envelope: &Envelope) {
        self.refuse(
            actor,
            envelope.id,
            AdminRefusedReason::ServiceFailed,
            Some("the lists cannot be read".to_string()),
        );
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
                self.refuse_lists(actor, envelope);
            }
        }
    }

    /// What the Lists page may show. The lists of a removed person are not counted.
    fn names_and_counts_of_lists(&self) -> Result<HouseholdLists, PortError> {
        let entry_count = |list: &ListSummary| -> Result<u32, PortError> {
            let entries = self.list_store.items(&list.id)?.len();
            Ok(u32::try_from(entries).unwrap_or(u32::MAX))
        };
        let lists = self
            .list_store
            .visible_lists(None)?
            .into_iter()
            .map(|list| {
                Ok(HouseholdListCount {
                    entry_count: entry_count(&list)?,
                    list_id: list.id,
                    list_name: list.name,
                })
            })
            .collect::<Result<_, PortError>>()?;
        let mut person_counts = Vec::new();
        for person in self.identity.list_people()? {
            let mut counts = PersonListCount {
                person: person.id.clone(),
                list_count: 0,
                entry_count: 0,
            };
            // A person sees the household's lists too: only their own are counted.
            for list in self.list_store.visible_lists(Some(&person.id))? {
                if matches!(&list.owner, Owner::Person(owner) if *owner == person.id) {
                    counts.list_count += 1;
                    counts.entry_count = counts.entry_count.saturating_add(entry_count(&list)?);
                }
            }
            if counts.list_count > 0 {
                person_counts.push(counts);
            }
        }
        Ok(HouseholdLists {
            lists,
            person_counts,
        })
    }
}
