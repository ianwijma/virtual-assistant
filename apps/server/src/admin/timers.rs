//! The admin's read of every timer, alarm and reminder. Admins only. Private
//! reminders are included (decision 1393).

use std::collections::BTreeSet;

use heem_core::ports::PortError;
use heem_core::ports::permission::Actor;
use heem_core::timers::{TimerKind, TimerState, timer_set_payload};
use heem_protocol::admin::AdminRefusedReason;
use heem_protocol::admin_logs::AdminAccessKind;
use heem_protocol::ids::PersonId;
use heem_protocol::timers::{HouseholdTimer, HouseholdTimers, HouseholdTimersRead};
use heem_protocol::{Envelope, timers::TimerState as WireState};

use super::Admin;
use super::permit::admin_only;

impl Admin {
    pub(super) fn handle_timers(
        &self,
        actor: &Actor,
        envelope: &Envelope,
    ) -> Result<bool, PortError> {
        if !admin_only(actor) {
            self.deny(actor, envelope.id, "only an admin may read every timer");
            return Ok(true);
        }
        if self.decode::<HouseholdTimersRead>(envelope).is_none() {
            return Ok(true);
        }
        let Some(service) = self.timers.get() else {
            self.refuse(
                actor,
                envelope.id,
                AdminRefusedReason::ServiceFailed,
                Some("timers are not running".to_string()),
            );
            return Ok(true);
        };
        let household = service.household_timers();
        // A reminder is private to the person who set it. One access entry for
        // each person whose private reminders are in the reply.
        let owners: BTreeSet<PersonId> = household
            .iter()
            .filter(|timer| timer.kind == TimerKind::Reminder)
            .filter_map(|timer| timer.set_by.clone())
            .collect();
        // No entry, no private reply.
        if let Err(error) =
            self.access_log
                .note_all(actor, &owners, AdminAccessKind::Read, &envelope.kind)
        {
            tracing::warn!("cannot write the access entries: {error}");
            self.refuse(
                actor,
                envelope.id,
                AdminRefusedReason::ServiceFailed,
                Some("the timers cannot be read".to_string()),
            );
            return Ok(true);
        }
        let timers = household
            .into_iter()
            .map(|timer| HouseholdTimer {
                timer: timer_set_payload(&timer),
                state: match timer.state {
                    TimerState::Running => WireState::Running,
                    TimerState::Paused => WireState::Paused,
                    TimerState::Ringing => WireState::Ringing,
                    TimerState::Done => WireState::Done,
                },
                remaining_ms: timer.remaining_ms,
                rang_due_at: None,
                snoozed_until: None,
                switched_on: timer.switched_on,
            })
            .collect();
        self.reply(actor, envelope.id, &HouseholdTimers { timers });
        Ok(true)
    }
}
