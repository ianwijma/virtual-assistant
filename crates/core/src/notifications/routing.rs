//! Which devices a notification goes to.

use heem_protocol::ids::DeviceId;
use heem_protocol::notifications::{Arrival, Notification, NotificationOwner};

use super::directory::Directory;
use super::schedule::{LocalTime, WeeklySchedule};

/// What a rule applies to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RuleWhat {
    /// Every notification of the owner.
    Everything,
    /// Notifications from one source, matched ignoring case.
    Source {
        /// The source name.
        source_name: String,
    },
}

/// When a rule applies.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RuleWhen {
    /// Always.
    Always,
    /// Only inside the schedule.
    Schedule(WeeklySchedule),
}

/// One routing rule: this kind of notification, at this time, goes to these devices.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoutingRule {
    /// The id of the rule.
    pub rule_id: String,
    /// Whose notifications the rule is for.
    pub owner: NotificationOwner,
    /// What it applies to.
    pub what: RuleWhat,
    /// When it applies.
    pub when: RuleWhen,
    /// The devices to send to.
    pub targets: Vec<DeviceId>,
    /// How the notification reaches them.
    pub arrival: Arrival,
}

impl RoutingRule {
    fn applies(&self, notification: &Notification, at: LocalTime) -> bool {
        let what = match &self.what {
            RuleWhat::Everything => true,
            RuleWhat::Source { source_name } => {
                source_name.eq_ignore_ascii_case(&notification.source_name)
            }
        };
        let when = match &self.when {
            RuleWhen::Always => true,
            RuleWhen::Schedule(schedule) => schedule.contains(at),
        };
        self.owner == notification.owner && what && when
    }
}

/// The devices a notification goes to, each with how it arrives.
///
/// Every matching rule adds its targets. A device named twice keeps the first
/// arrival. When no rule matches, a personal notification goes to the owner's
/// phone with a sound, or nowhere (history only) when there is no phone, and a
/// household notification goes to the phone of every admin.
pub fn route(
    notification: &Notification,
    rules: &[RoutingRule],
    directory: &dyn Directory,
    at: LocalTime,
) -> Vec<(DeviceId, Arrival)> {
    let mut routes: Vec<(DeviceId, Arrival)> = Vec::new();
    let mut matched = false;
    for rule in rules.iter().filter(|rule| rule.applies(notification, at)) {
        matched = true;
        for target in &rule.targets {
            if !routes.iter().any(|(device, _)| device == target) {
                routes.push((target.clone(), rule.arrival));
            }
        }
    }
    if matched {
        return routes;
    }
    match &notification.owner {
        NotificationOwner::Person { person } => directory
            .phone_of(person)
            .map(|phone| (phone, Arrival::Sound))
            .into_iter()
            .collect(),
        NotificationOwner::Household => directory
            .admins()
            .iter()
            .filter_map(|admin| directory.phone_of(admin))
            .map(|phone| (phone, Arrival::Sound))
            .collect(),
    }
}
