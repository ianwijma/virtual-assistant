//! The timers and lists messages of the admin panel. An admin reads every timer
//! and list, the household's and each person's private ones. Each read of
//! another person's things is noted in the access log, once per person shown.

use std::collections::BTreeSet;

use heem_core::ports::PortError;
use heem_core::ports::permission::Actor;
use heem_protocol::Envelope;
use heem_protocol::admin_logs::AdminAccessKind;
use heem_protocol::ids::PersonId;
use heem_protocol::lists::{ListsList, ListsListed};
use heem_protocol::timers::{TimersList, TimersListed};

use super::Admin;
use super::permit::admin_only;
use crate::lists::SqliteListStore;
use crate::timers::SqliteTimerStore;

impl Admin {
    pub(super) fn handle_timers_lists(
        &self,
        actor: &Actor,
        envelope: &Envelope,
    ) -> Result<bool, PortError> {
        let re = envelope.id;
        match envelope.kind.as_str() {
            "timers.list" => {
                if !admin_only(actor) {
                    self.deny(actor, re, "only an admin may list the timers");
                    return Ok(true);
                }
                if self.decode::<TimersList>(envelope).is_some() {
                    let timers = SqliteTimerStore::new(self.database.clone()).entries()?;
                    let owners = timers.iter().filter_map(|t| t.owner_person_id.as_ref());
                    self.note_reads(actor, owners, "timers.list");
                    self.reply(actor, re, &TimersListed { timers });
                }
            }
            "lists.list" => {
                if !admin_only(actor) {
                    self.deny(actor, re, "only an admin may list the lists");
                    return Ok(true);
                }
                if self.decode::<ListsList>(envelope).is_some() {
                    let store = SqliteListStore::new(self.database.clone(), self.clock.clone());
                    let lists = store.entries()?;
                    let owners = lists.iter().filter_map(|l| l.owner_person_id.as_ref());
                    self.note_reads(actor, owners, "lists.list");
                    self.reply(actor, re, &ListsListed { lists });
                }
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// One access-log entry for each distinct person whose things were shown.
    fn note_reads<'a>(
        &self,
        actor: &Actor,
        owners: impl Iterator<Item = &'a PersonId>,
        request_type: &str,
    ) {
        for owner in owners.collect::<BTreeSet<_>>() {
            self.access_log
                .note(actor, owner, AdminAccessKind::Read, request_type);
        }
    }
}
