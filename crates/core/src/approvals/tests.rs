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
    let kitchen = DeviceId("kitchen".to_string());
    let hall = DeviceId("hall".to_string());
    let phone = DeviceId("phone".to_string());
    let asked_in_kitchen = ApprovalOrigin::Conversation {
        conversation_id: "talk-1".to_string(),
        device: kitchen.clone(),
    };
    let personal = ApprovalKind::Personal;
    // Their own device.
    assert!(may_answer(
        personal,
        &owner,
        &asked_in_kitchen,
        &answerer(Some("anna"), false, false),
        &phone
    ));
    assert!(!may_answer(
        personal,
        &owner,
        &asked_in_kitchen,
        &answerer(Some("bo"), true, false),
        &phone
    ));
    // At the household device it was asked on, in a conversation with them.
    assert!(may_answer(
        personal,
        &owner,
        &asked_in_kitchen,
        &answerer(Some("anna"), false, true),
        &kitchen
    ));
    // At another household device.
    assert!(!may_answer(
        personal,
        &owner,
        &asked_in_kitchen,
        &answerer(Some("anna"), false, true),
        &hall
    ));
    // A background approval has no device it was asked on.
    assert!(!may_answer(
        personal,
        &owner,
        &ApprovalOrigin::Background,
        &answerer(Some("anna"), false, true),
        &kitchen
    ));
    // Another person at the asking household device.
    assert!(!may_answer(
        personal,
        &owner,
        &asked_in_kitchen,
        &answerer(Some("bo"), false, true),
        &kitchen
    ));
    assert!(!may_answer(
        personal,
        &owner,
        &asked_in_kitchen,
        &answerer(None, false, false),
        &phone
    ));

    let household = ApprovalKind::Household;
    assert!(may_answer(
        household,
        &owner,
        &asked_in_kitchen,
        &answerer(Some("bo"), false, true),
        &hall
    ));
    assert!(!may_answer(
        household,
        &owner,
        &asked_in_kitchen,
        &answerer(None, false, true),
        &hall
    ));

    let admin = ApprovalKind::Admin;
    assert!(may_answer(
        admin,
        &owner,
        &asked_in_kitchen,
        &answerer(Some("bo"), true, false),
        &phone
    ));
    assert!(!may_answer(
        admin,
        &owner,
        &asked_in_kitchen,
        &answerer(Some("bo"), false, false),
        &phone
    ));
    assert!(!may_answer(
        admin,
        &owner,
        &asked_in_kitchen,
        &answerer(Some("bo"), true, true),
        &hall
    ));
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
