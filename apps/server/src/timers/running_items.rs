//! The "being worked on" notification of a running timer.

use heem_core::timers::Timer;
use heem_protocol::notifications::{NotificationId, NotificationKind, NotificationOwner};

use crate::notifications::NotificationService;

/// Posts and removes the notification that shows a running timer.
pub trait RunningTimerItems: Send + Sync {
    /// Post the item of a running timer. Returns its notification.
    fn post(&self, timer: &Timer) -> NotificationId;

    /// Remove the item of a timer that is no longer running.
    fn remove(&self, notification: &NotificationId);
}

impl RunningTimerItems for NotificationService {
    fn post(&self, timer: &Timer) -> NotificationId {
        let owner = match &timer.set_by {
            Some(person) => NotificationOwner::Person {
                person: person.clone(),
            },
            None => NotificationOwner::Household,
        };
        let title = if timer.label.is_empty() {
            "Timer"
        } else {
            &timer.label
        };
        self.post_being_worked_on(owner, NotificationKind::Timer, "timers", title, "Running")
    }

    fn remove(&self, notification: &NotificationId) {
        self.settle_item(notification, "", true);
    }
}
