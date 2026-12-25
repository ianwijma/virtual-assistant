use heem_protocol::ids::{DeviceId, PersonId};

use super::*;

fn answerer(person: Option<&str>, is_admin: bool, on_household_device: bool) -> Answerer {
    Answerer {
        person: person.map(|id| PersonId(id.to_string())),
        is_admin,
        on_household_device,
    }
}

#[test]
fn server_only_makes_the_kind_stricter() {
    assert_eq!(
        server_kind(ApprovalKind::Personal, true),
        ApprovalKind::Admin
    );
    assert_eq!(
        server_kind(ApprovalKind::Household, false),
        ApprovalKind::Household
    );
}

#[test]
fn who_may_answer_follows_the_kind() {
    let owner = PersonId("anna".to_string());
    let may = |kind, person, is_admin, on_household_device| {
        may_answer(
            kind,
            &owner,
            &answerer(person, is_admin, on_household_device),
        )
    };
    let personal = ApprovalKind::Personal;
    // On their own device, and never on a household device.
    assert!(may(personal, Some("anna"), false, false));
    assert!(!may(personal, Some("anna"), false, true));
    // Another person, or nobody known.
    assert!(!may(personal, Some("bo"), true, false));
    assert!(!may(personal, Some("bo"), false, true));
    assert!(!may(personal, None, false, false));

    let household = ApprovalKind::Household;
    assert!(may(household, Some("bo"), false, true));
    assert!(!may(household, None, false, true));

    let admin = ApprovalKind::Admin;
    assert!(may(admin, Some("bo"), true, false));
    assert!(!may(admin, Some("bo"), false, false));
    assert!(!may(admin, Some("bo"), true, true));
}

#[test]
fn reminders_come_every_third_answer_and_after_silence() {
    let mut tracker = ReminderTracker::new(ReminderOptions::default(), 0);
    assert!(!tracker.answer_ended(1_000));
    assert!(!tracker.answer_ended(2_000));
    assert!(tracker.answer_ended(3_000));
    // Both counters started again.
    assert!(!tracker.answer_ended(4_000));
    assert!(!tracker.answer_ended(5_000));

    let mut tracker = ReminderTracker::new(ReminderOptions::default(), 0);
    assert!(!tracker.tick(29_999));
    tracker.person_spoke(29_999);
    assert!(!tracker.tick(59_000));
    assert!(tracker.tick(59_999));
    assert!(!tracker.tick(60_000));
}

#[test]
fn a_tracker_goes_on_from_stored_counts() {
    let mut tracker = ReminderTracker::new(ReminderOptions::default(), 0);
    assert!(!tracker.answer_ended(1_000));
    assert!(!tracker.answer_ended(2_000));
    let mut restored = ReminderTracker::from_counts(
        ReminderOptions::default(),
        tracker.answers_since_reminder(),
        tracker.last_activity_ms(),
    );
    assert_eq!(restored.answers_since_reminder(), 2);
    assert_eq!(restored.last_activity_ms(), 2_000);
    assert!(restored.answer_ended(3_000));
}

#[test]
fn one_reminder_restarts_both_counters() {
    let mut tracker = ReminderTracker::new(ReminderOptions::default(), 0);
    assert!(!tracker.answer_ended(1_000));
    assert!(!tracker.answer_ended(2_000));
    // Silence fires first: the answer count starts again too.
    assert!(tracker.tick(32_000));
    assert!(!tracker.answer_ended(33_000));
    assert!(!tracker.answer_ended(34_000));
    assert!(tracker.answer_ended(35_000));
}
