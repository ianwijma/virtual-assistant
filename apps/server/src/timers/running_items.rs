//! The "being worked on" notification of a running timer.

use heem_core::notifications::hub::{RUNNING_TIMER_ITEM_SOURCE, is_running_timer_item};
use heem_core::timers::Timer;
use heem_protocol::notifications::{
    NotificationAction, NotificationId, NotificationKind, NotificationOwner,
};

use super::copies::act_as_owner;
use crate::notifications::NotificationService;

/// Posts and removes the notification that shows a running timer.
pub trait RunningTimerItems: Send + Sync {
    /// Post the item of a running timer. Returns its notification.
    fn post(&self, timer: &Timer) -> NotificationId;

    /// Remove the item of a timer that is no longer running, whatever section
    /// its owner moved it to.
    fn remove(&self, notification: &NotificationId);

    /// Every running-timer item in Notifications, tracked or not, in any
    /// section: the owner may have moved one by hand.
    fn posted(&self) -> Vec<NotificationId>;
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
        self.post_being_worked_on(
            owner,
            NotificationKind::Timer,
            RUNNING_TIMER_ITEM_SOURCE,
            title,
            "Running",
        )
    }

    fn remove(&self, notification: &NotificationId) {
        act_as_owner(self, notification, NotificationAction::Delete, None);
    }

    fn posted(&self) -> Vec<NotificationId> {
        self.ids_where(is_running_timer_item)
    }
}
