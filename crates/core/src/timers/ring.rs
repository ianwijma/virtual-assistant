//! Where a ring goes.

use std::collections::HashSet;

use heem_protocol::ids::{DeviceId, PersonId, Timestamp};

use crate::notifications::directory::Directory;

use super::model::{Timer, TimerKind};

/// Who a ring is sent to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RingPlan {
    /// These devices, one notification each.
    Devices(Vec<DeviceId>),
    /// A person, routed by their rules.
    Person(PersonId),
    /// The ring device is connected and holds its own copy: it rings from it, the
    /// server sends nothing and waits for the device's report.
    OwnCopy,
}

/// Which devices keep their own copy of the timers, and ring them without the server.
///
/// The server does not queue a ring for such a device: it rings the timer
/// itself when it is back, and reports it.
pub trait TimerCopyHolders: Send + Sync {
    /// Whether this device holds its own copy.
    fn holds_own_copy(&self, device: &DeviceId) -> bool;

    /// Whether the server delivers the ring after all when this device does not
    /// report soon that it rang: a phone or tablet may not have the timer yet,
    /// run an older app, or be kept from ringing by its system.
    fn must_report(&self, _device: &DeviceId) -> bool {
        false
    }
}

/// How long the server waits for the report of a device that must report.
/// After that it delivers the ring: one that rings twice is better than one
/// that nobody hears.
pub const REPORT_WAIT_MS: i64 = 10_000;

/// No device holds its own copy.
pub struct NoOwnCopies;

impl TimerCopyHolders for NoOwnCopies {
    fn holds_own_copy(&self, _device: &DeviceId) -> bool {
        false
    }
}

/// The connected household devices, sorted, leaving out `except`.
fn household_devices(
    connected: &HashSet<DeviceId>,
    directory: &dyn Directory,
    except: Option<&DeviceId>,
) -> Vec<DeviceId> {
    let mut devices: Vec<DeviceId> = connected
        .iter()
        .filter(|device| directory.is_household_device(device) && Some(*device) != except)
        .cloned()
        .collect();
    devices.sort();
    devices
}

/// Decide where a timer that is due rings.
///
/// Household devices are the connected ones: the directory cannot list the rest.
/// When there is none, the ring goes to the device it was set for, where it queues,
/// unless that device holds its own copy: then nothing is sent, and the device rings it.
/// A reminder is not rung from a copy, so it queues on its device regardless.
/// A connected ring device that holds its own copy is [`RingPlan::OwnCopy`]: it
/// rings from its copy, and the server falls back only when it is not connected.
pub fn plan_ring(
    timer: &Timer,
    connected: &HashSet<DeviceId>,
    directory: &dyn Directory,
    copies: &dyn TimerCopyHolders,
    now: Timestamp,
) -> RingPlan {
    let queue_on = |device: DeviceId| {
        if copies.holds_own_copy(&device) && !copies.must_report(&device) {
            Vec::new()
        } else {
            vec![device]
        }
    };
    if timer.kind == TimerKind::Reminder {
        if let Some(person) = &timer.set_by {
            return RingPlan::Person(person.clone());
        }
        let devices = household_devices(connected, directory, None);
        // A device's own copy does not ring reminders, so one queues there too.
        return RingPlan::Devices(if devices.is_empty() {
            vec![timer.set_on.clone()]
        } else {
            devices
        });
    }
    let ring_on = timer
        .ring_on
        .clone()
        .unwrap_or_else(|| timer.set_on.clone());
    if connected.contains(&ring_on) {
        let report_overdue = copies.must_report(&ring_on)
            && timer
                .next_due_at
                .is_some_and(|due| now.0 >= due.0.saturating_add(REPORT_WAIT_MS));
        if copies.holds_own_copy(&ring_on) && !report_overdue {
            return RingPlan::OwnCopy;
        }
        return RingPlan::Devices(vec![ring_on]);
    }
    if let Some(phone) = timer
        .set_by
        .as_ref()
        .and_then(|person| directory.phone_of(person))
    {
        // Also when it is the phone itself that is away. It may have rung from
        // its own copy, which nobody knows until it is back: the ring waits
        // for it, and the phone does not ring twice for one it knows.
        return RingPlan::Devices(vec![phone]);
    }
    let devices = household_devices(connected, directory, Some(&ring_on));
    RingPlan::Devices(if devices.is_empty() {
        queue_on(ring_on)
    } else {
        devices
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::notifications::directory::MemoryDirectory;
    use heem_protocol::ids::Timestamp;

    use super::super::model::TimerState;

    fn device(name: &str) -> DeviceId {
        DeviceId(name.to_owned())
    }

    fn directory() -> MemoryDirectory {
        MemoryDirectory::new()
            .add_person(PersonId("ann".into()), "Ann", true)
            .add_device(device("kitchen"), "Kitchen", None, false)
            .add_device(device("hall"), "Hall", None, false)
            .add_device(
                device("ann-phone"),
                "Ann's phone",
                Some(PersonId("ann".into())),
                true,
            )
    }

    fn timer(set_by: Option<&str>) -> Timer {
        Timer {
            id: super::super::model::TimerId("t1".into()),
            kind: TimerKind::Timer,
            label: String::new(),
            set_by: set_by.map(|p| PersonId(p.into())),
            set_on: device("kitchen"),
            ring_on: Some(device("kitchen")),
            duration_ms: Some(60_000),
            minute_of_day: None,
            due_date: None,
            repeat_days: Vec::new(),
            state: TimerState::Running,
            next_due_at: Some(Timestamp(60_000)),
            remaining_ms: None,
            finished_by_device_ring: false,
            switched_on: true,
            created_at: Timestamp(0),
            finished_at: None,
            last_rang_date: None,
        }
    }

    fn connected(names: &[&str]) -> HashSet<DeviceId> {
        names.iter().map(|n| device(n)).collect()
    }

    struct Holds(&'static str);

    impl TimerCopyHolders for Holds {
        fn holds_own_copy(&self, device: &DeviceId) -> bool {
            device.0 == self.0
        }
    }

    /// A phone with its own copy.
    struct Phone(&'static str);

    impl TimerCopyHolders for Phone {
        fn holds_own_copy(&self, device: &DeviceId) -> bool {
            device.0 == self.0
        }
        fn must_report(&self, device: &DeviceId) -> bool {
            device.0 == self.0
        }
    }

    /// The plan at the moment the timer is due.
    fn plan_ring(
        timer: &Timer,
        connected: &HashSet<DeviceId>,
        directory: &dyn Directory,
        copies: &dyn TimerCopyHolders,
    ) -> RingPlan {
        super::plan_ring(timer, connected, directory, copies, Timestamp(60_000))
    }

    #[test]
    fn rings_where_it_was_set_when_connected() {
        let plan = plan_ring(
            &timer(Some("ann")),
            &connected(&["kitchen"]),
            &directory(),
            &NoOwnCopies,
        );
        assert_eq!(plan, RingPlan::Devices(vec![device("kitchen")]));
    }

    #[test]
    fn away_goes_to_the_phone_of_the_person() {
        let plan = plan_ring(
            &timer(Some("ann")),
            &connected(&["hall"]),
            &directory(),
            &NoOwnCopies,
        );
        assert_eq!(plan, RingPlan::Devices(vec![device("ann-phone")]));
    }

    #[test]
    fn away_with_nobody_goes_to_the_other_household_devices() {
        let plan = plan_ring(
            &timer(None),
            &connected(&["hall"]),
            &directory(),
            &NoOwnCopies,
        );
        assert_eq!(plan, RingPlan::Devices(vec![device("hall")]));
        let plan = plan_ring(&timer(None), &connected(&[]), &directory(), &NoOwnCopies);
        assert_eq!(plan, RingPlan::Devices(vec![device("kitchen")]));
    }

    #[test]
    fn a_device_with_its_own_copy_gets_no_queued_ring() {
        let copies = Holds("kitchen");
        let plan = plan_ring(&timer(None), &connected(&[]), &directory(), &copies);
        assert_eq!(plan, RingPlan::Devices(Vec::new()));
        // The fallbacks still work.
        let plan = plan_ring(&timer(Some("ann")), &connected(&[]), &directory(), &copies);
        assert_eq!(plan, RingPlan::Devices(vec![device("ann-phone")]));
        let plan = plan_ring(&timer(None), &connected(&["hall"]), &directory(), &copies);
        assert_eq!(plan, RingPlan::Devices(vec![device("hall")]));
    }

    #[test]
    fn an_anonymous_reminder_queues_on_a_device_with_its_own_copy() {
        let mut reminder = timer(None);
        reminder.kind = TimerKind::Reminder;
        let plan = plan_ring(&reminder, &connected(&[]), &directory(), &Holds("kitchen"));
        assert_eq!(plan, RingPlan::Devices(vec![device("kitchen")]));
    }

    #[test]
    fn a_phone_rings_itself_until_its_report_is_overdue() {
        let mut on_the_phone = timer(Some("ann"));
        on_the_phone.ring_on = Some(device("ann-phone"));
        let delivered = RingPlan::Devices(vec![device("ann-phone")]);
        let plan = |here: &[&str], now: i64, copies: &dyn TimerCopyHolders| {
            super::plan_ring(
                &on_the_phone,
                &connected(here),
                &directory(),
                copies,
                Timestamp(now),
            )
        };
        let phone = Phone("ann-phone");
        assert_eq!(plan(&["ann-phone"], 60_000, &phone), RingPlan::OwnCopy);
        assert_eq!(
            plan(&["ann-phone"], 60_000 + REPORT_WAIT_MS - 1, &phone),
            RingPlan::OwnCopy
        );
        assert_eq!(
            plan(&["ann-phone"], 60_000 + REPORT_WAIT_MS, &phone),
            delivered
        );
        // Away: the ring waits for the phone, and nothing else rings.
        assert_eq!(plan(&["hall"], 60_000, &phone), delivered);
        // A desktop is never delivered its own ring.
        assert_eq!(
            plan(&["ann-phone"], 900_000, &Holds("ann-phone")),
            RingPlan::OwnCopy
        );
    }

    #[test]
    fn a_connected_device_with_its_own_copy_rings_itself() {
        let copies = Holds("kitchen");
        let plan = plan_ring(
            &timer(Some("ann")),
            &connected(&["kitchen", "hall"]),
            &directory(),
            &copies,
        );
        assert_eq!(plan, RingPlan::OwnCopy);
    }
}
