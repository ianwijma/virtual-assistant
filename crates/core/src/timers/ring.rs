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

    /// What the server does when this device, which holds its own copy, does not
    /// report within [`REPORT_WAIT_MS`] that it rang.
    fn on_silence(&self, _device: &DeviceId) -> OnSilence {
        OnSilence::Nothing
    }

    /// Whether this device can sound a ring at this moment, so that it is of use
    /// when the ring device cannot. It may ask the live connections, so the
    /// server asks it before it locks its timers, and gives [`plan_ring`] the
    /// answers.
    fn can_ring_now(&self, _device: &DeviceId) -> bool {
        true
    }
}

/// What the server does about a device that holds its own copy and stays silent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnSilence {
    /// Nothing: a desktop is never delivered its own ring.
    Nothing,
    /// Deliver the ring to that device: a phone or tablet may not have the timer
    /// yet, run an older app, or be kept from ringing by its system.
    DeliverToIt,
    /// Treat it as a device that is off: a web app may be connected while the
    /// browser pauses its page or blocks its sound.
    TreatAsOff,
}

/// How long the server waits for the report of a device before it acts on its
/// silence: a ring that sounds twice is better than one that nobody hears.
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
/// rings from its copy, and the server falls back when it is not connected. When
/// its report is overdue, [`OnSilence`] says what happens. A household device
/// in `cannot_ring` (see [`TimerCopyHolders::can_ring_now`]) is not fallen back to.
pub fn plan_ring(
    timer: &Timer,
    connected: &HashSet<DeviceId>,
    cannot_ring: &HashSet<DeviceId>,
    directory: &dyn Directory,
    copies: &dyn TimerCopyHolders,
    now: Timestamp,
) -> RingPlan {
    let queue_on = |device: DeviceId| {
        if copies.holds_own_copy(&device) && copies.on_silence(&device) != OnSilence::DeliverToIt {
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
    let ring_on = timer.rings_on().clone();
    if connected.contains(&ring_on) {
        if !copies.holds_own_copy(&ring_on) {
            return RingPlan::Devices(vec![ring_on]);
        }
        let report_overdue = timer
            .next_due_at
            .is_some_and(|due| now.0 >= due.0.saturating_add(REPORT_WAIT_MS));
        match copies.on_silence(&ring_on) {
            OnSilence::DeliverToIt if report_overdue => return RingPlan::Devices(vec![ring_on]),
            // Goes on as for a device that is not connected.
            OnSilence::TreatAsOff if report_overdue => {}
            _ => return RingPlan::OwnCopy,
        }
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
    let mut devices = household_devices(connected, directory, Some(&ring_on));
    devices.retain(|device| !cannot_ring.contains(device));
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
        fn on_silence(&self, device: &DeviceId) -> OnSilence {
            if device.0 == self.0 {
                OnSilence::DeliverToIt
            } else {
                OnSilence::Nothing
            }
        }
    }

    /// A web app with its own copy.
    struct WebApp(&'static str);

    impl TimerCopyHolders for WebApp {
        fn holds_own_copy(&self, device: &DeviceId) -> bool {
            device.0 == self.0
        }
        fn on_silence(&self, device: &DeviceId) -> OnSilence {
            if device.0 == self.0 {
                OnSilence::TreatAsOff
            } else {
                OnSilence::Nothing
            }
        }
    }

    #[test]
    fn a_silent_web_app_counts_as_off_once_its_report_is_overdue() {
        let all = ["kitchen", "hall", "ann-phone"];
        let plan = |set_by, here: &[&str], cannot_ring: &[&str], now| {
            super::plan_ring(
                &timer(set_by),
                &connected(here),
                &connected(cannot_ring),
                &directory(),
                &WebApp("kitchen"),
                Timestamp(now),
            )
        };
        let due = 60_000;
        let overdue = due + REPORT_WAIT_MS;
        assert_eq!(plan(Some("ann"), &all, &[], overdue - 1), RingPlan::OwnCopy);
        assert_eq!(
            plan(Some("ann"), &all, &[], overdue),
            RingPlan::Devices(vec![device("ann-phone")])
        );
        assert_eq!(
            plan(None, &all, &[], overdue),
            RingPlan::Devices(vec![device("hall")])
        );
        // Nobody to ring, connected or not: nothing is sent or queued.
        let nobody = RingPlan::Devices(Vec::new());
        assert_eq!(plan(None, &["kitchen"], &[], overdue), nobody);
        assert_eq!(plan(None, &[], &[], due), nobody);
        assert_eq!(plan(None, &all, &["hall"], overdue), nobody);
    }

    /// The plan at the moment the timer is due.
    fn plan_ring(
        timer: &Timer,
        connected: &HashSet<DeviceId>,
        directory: &dyn Directory,
        copies: &dyn TimerCopyHolders,
    ) -> RingPlan {
        let now = Timestamp(60_000);
        super::plan_ring(timer, connected, &HashSet::new(), directory, copies, now)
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
                &HashSet::new(),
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
