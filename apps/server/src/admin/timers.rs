//! The admin's read of what is set: timers and alarms by name, and how many
//! reminders each person has. Admins only.

use std::collections::{BTreeMap, BTreeSet};

use heem_core::ports::PortError;
use heem_core::ports::permission::Actor;
use heem_core::timers::{Timer, TimerKind, TimerState};
use heem_protocol::Envelope;
use heem_protocol::admin::AdminRefusedReason;
use heem_protocol::admin_logs::AdminAccessKind;
use heem_protocol::ids::{PersonId, TimerId};
use heem_protocol::timers::{
    HouseholdTimerName, HouseholdTimers, HouseholdTimersRead, PersonReminderCount,
    TimerKind as WireKind,
};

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
        let reply = names_and_counts(service.household_timers());
        // A reminder is private to the person who set it. One access entry for
        // each person whose private reminders are counted in the reply.
        let owners: BTreeSet<PersonId> = reply
            .reminder_counts
            .iter()
            .map(|count| count.person.clone())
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
        self.reply(actor, envelope.id, &reply);
        Ok(true)
    }
}

/// What the Timers page may show: every timer and alarm by name, and of a
/// person's reminders only how many there are. A finished timer or reminder is
/// left out. An alarm that rang once stays, as one that is off.
fn names_and_counts(household: Vec<Timer>) -> HouseholdTimers {
    let mut timers = Vec::new();
    let mut counts: BTreeMap<PersonId, u32> = BTreeMap::new();
    for timer in household {
        let done = timer.state == TimerState::Done;
        let kind = match timer.kind {
            TimerKind::Timer => WireKind::Timer,
            TimerKind::Alarm => WireKind::Alarm,
            TimerKind::Reminder => WireKind::Reminder,
        };
        if done && kind != WireKind::Alarm {
            continue;
        }
        match timer.set_by {
            Some(person) if kind == WireKind::Reminder => {
                *counts.entry(person).or_default() += 1;
            }
            set_by => timers.push(HouseholdTimerName {
                timer_id: TimerId(timer.id.0),
                kind,
                label: timer.label,
                set_by,
                switched_on: timer.switched_on && !done,
            }),
        }
    }
    HouseholdTimers {
        timers,
        reminder_counts: counts
            .into_iter()
            .map(|(person, reminder_count)| PersonReminderCount {
                person,
                reminder_count,
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use heem_protocol::ids::{DeviceId, Timestamp};

    use super::*;

    fn timer(id: &str, kind: TimerKind, state: TimerState, set_by: Option<&str>) -> Timer {
        Timer {
            id: heem_core::timers::TimerId(id.into()),
            kind,
            label: format!("label of {id}"),
            set_by: set_by.map(|person| PersonId(person.into())),
            set_on: DeviceId("d1".into()),
            ring_on: None,
            duration_ms: None,
            minute_of_day: None,
            due_date: None,
            repeat_days: Vec::new(),
            state,
            next_due_at: None,
            remaining_ms: None,
            finished_by_device_ring: false,
            switched_on: true,
            created_at: Timestamp(1),
            finished_at: None,
        }
    }

    #[test]
    fn a_persons_reminders_are_counted_and_the_rest_is_named() {
        use TimerKind::{Alarm, Reminder, Timer as Countdown};
        use TimerState::{Done, Paused, Ringing, Running};
        let reply = names_and_counts(vec![
            timer("paused", Countdown, Paused, Some("p1")),
            timer("finished", Countdown, Done, Some("p1")),
            timer("alarm", Alarm, Running, Some("p2")),
            timer("rang-once", Alarm, Done, Some("p2")),
            Timer {
                switched_on: false,
                ..timer("off", Alarm, Running, None)
            },
            timer("bins", Reminder, Running, None),
            timer("private-1", Reminder, Running, Some("p1")),
            timer("private-2", Reminder, Ringing, Some("p1")),
            timer("private-done", Reminder, Done, Some("p2")),
        ]);
        let named: Vec<_> = reply
            .timers
            .iter()
            .map(|timer| (timer.timer_id.0.as_str(), timer.switched_on))
            .collect();
        assert_eq!(
            named,
            [
                ("paused", true),
                ("alarm", true),
                ("rang-once", false),
                ("off", false),
                ("bins", true),
            ]
        );
        assert_eq!(
            reply.reminder_counts,
            [PersonReminderCount {
                person: PersonId("p1".into()),
                reminder_count: 2,
            }]
        );
    }
}
