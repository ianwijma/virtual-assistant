//! Which devices a notification goes to.

use std::collections::BTreeSet;

use heem_protocol::ids::{DeviceId, PersonId};
use heem_protocol::notifications::{Arrival, Notification, NotificationKind, NotificationOwner};
use serde::{Deserialize, Serialize};

use super::directory::Directory;
use super::schedule::{LocalTime, WeeklySchedule};

/// What a rule applies to.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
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
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RuleWhen {
    /// Always.
    Always,
    /// Only inside the schedule.
    Schedule(WeeklySchedule),
}

/// One routing rule: this kind of notification, at this time, goes to these devices.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoutingRule {
    /// The id of the rule.
    pub rule_id: String,
    /// Whose notifications the rule is for.
    pub owner: NotificationOwner,
    /// What it applies to.
    pub what: RuleWhat,
    /// When it applies.
    pub when: RuleWhen,
    /// The devices and people to send to.
    pub targets: Vec<RuleTarget>,
    /// How the notification reaches them.
    pub arrival: Arrival,
}

/// Where a rule sends a notification.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RuleTarget {
    /// One device.
    Device(DeviceId),
    /// Another person: their own rules decide which of their devices it reaches.
    Person(PersonId),
}

impl RoutingRule {
    fn applies(&self, notification: &Notification, at: LocalTime) -> bool {
        self.owner == notification.owner && self.matches(notification, at)
    }

    /// Whether what and when match, whoever the owner is.
    fn matches(&self, notification: &Notification, at: LocalTime) -> bool {
        let when = match &self.when {
            RuleWhen::Always => true,
            RuleWhen::Schedule(schedule) => schedule.contains(at),
        };
        self.is_about(notification) && when
    }

    /// Whether what matches, at whatever time.
    fn is_about(&self, notification: &Notification) -> bool {
        match &self.what {
            RuleWhat::Everything => true,
            RuleWhat::Source { source_name } => {
                source_name.eq_ignore_ascii_case(&notification.source_name)
            }
        }
    }

    /// Whether a target of the rule is still there. A rule whose devices and people were
    /// all removed does not count, so the fallback still reaches someone.
    fn has_target(&self, directory: &dyn Directory) -> bool {
        self.targets
            .iter()
            .any(|target| !target.is_removed(directory))
    }

    /// Whether the rule, one with a target, keeps the fallback out. For a feedback report
    /// it does so only with a target that may have the report: a device known to be a
    /// person's, or a person, where one counts (`counts_people`). A household device never
    /// gets it, and one that cannot be looked up may be one.
    fn keeps_fallback_out(
        &self,
        notification: &Notification,
        directory: &dyn Directory,
        counts_people: bool,
    ) -> bool {
        notification.feedback_report_key.is_none()
            || self.targets.iter().any(|target| {
                !target.is_removed(directory)
                    && match target {
                        RuleTarget::Device(device) => directory.person_of_device(device).is_some(),
                        RuleTarget::Person(_) => counts_people,
                    }
            })
    }
}

impl RuleTarget {
    fn is_removed(&self, directory: &dyn Directory) -> bool {
        match self {
            RuleTarget::Device(device) => directory.device_is_removed(device),
            RuleTarget::Person(person) => directory.person_is_removed(person),
        }
    }
}

/// Whether a rule for this notification names this device or its person, at whatever time:
/// what waited may be sent when the rule's own time is over. The rules of a person it
/// names count too, as in [`route_to_person`].
pub(super) fn a_rule_names(
    notification: &Notification,
    rules: &[RoutingRule],
    device: &DeviceId,
    person: Option<&PersonId>,
) -> bool {
    let targets_of = |owner: &NotificationOwner| {
        rules
            .iter()
            .filter(|rule| &rule.owner == owner && rule.is_about(notification))
            .flat_map(|rule| &rule.targets)
            .collect::<Vec<_>>()
    };
    let is_device =
        |target: &RuleTarget| matches!(target, RuleTarget::Device(named) if named == device);
    targets_of(&notification.owner)
        .into_iter()
        .any(|target| match target {
            RuleTarget::Device(_) => is_device(target),
            RuleTarget::Person(named) => {
                let own = NotificationOwner::Person {
                    person: named.clone(),
                };
                Some(named) == person || targets_of(&own).into_iter().any(is_device)
            }
        })
}

/// The person who alone may get a notification, when it is a personal
/// approval, question or voice match report, or names a list: it never reaches
/// another person, whatever the rules say. An approval's or question's values never
/// reach someone who may not answer it, a voice match report is for admins only, and
/// a list may be shared with this person alone.
pub fn only_for_owner(notification: &Notification) -> Option<&PersonId> {
    let owner_only = notification.list_ref.is_some()
        || matches!(
            notification.kind,
            NotificationKind::Approval
                | NotificationKind::Question
                | NotificationKind::VoiceMatchReport
        );
    match &notification.owner {
        NotificationOwner::Person { person } if owner_only => Some(person),
        _ => None,
    }
}

fn add(routes: &mut Vec<(DeviceId, Arrival)>, device: &DeviceId, arrival: Arrival) {
    if !routes.iter().any(|(known, _)| known == device) {
        routes.push((device.clone(), arrival));
    }
}

/// The devices a notification reaches when a rule hands it to a person.
///
/// The person's own rules decide, and only their device targets count: a
/// person target inside them is ignored, so it is never passed on a second
/// time. Without a matching rule it goes to the person's phone and open web
/// apps with a sound.
fn route_to_person(
    person: &PersonId,
    notification: &Notification,
    rules: &[RoutingRule],
    directory: &dyn Directory,
    at: LocalTime,
    connected: &BTreeSet<DeviceId>,
) -> Vec<(DeviceId, Arrival)> {
    let own = NotificationOwner::Person {
        person: person.clone(),
    };
    let mut routes = Vec::new();
    let mut matched = false;
    for rule in rules.iter().filter(|rule| {
        rule.owner == own && rule.matches(notification, at) && rule.has_target(directory)
    }) {
        matched |= rule.keeps_fallback_out(notification, directory, false);
        for target in &rule.targets {
            if let RuleTarget::Device(device) = target
                && !directory.device_is_removed(device)
            {
                add(&mut routes, device, rule.arrival);
            }
        }
    }
    if matched {
        return routes;
    }
    let mut fallback = Vec::new();
    add_own_devices(&mut fallback, person, directory, false, connected);
    add_after(fallback, routes)
}

/// The fallback, then what rules that did not keep it out added: a device in both
/// arrives as the fallback says.
fn add_after(
    mut fallback: Vec<(DeviceId, Arrival)>,
    by_rules: Vec<(DeviceId, Arrival)>,
) -> Vec<(DeviceId, Arrival)> {
    for (device, arrival) in by_rules {
        add(&mut fallback, &device, arrival);
    }
    fallback
}

/// The people, other than the owner, that the matching rules hand a
/// notification to. A personal approval or question is handed to nobody.
pub fn people_handed_to(
    notification: &Notification,
    rules: &[RoutingRule],
    at: LocalTime,
) -> Vec<PersonId> {
    if only_for_owner(notification).is_some() {
        return Vec::new();
    }
    let owner = match &notification.owner {
        NotificationOwner::Person { person } => Some(person),
        NotificationOwner::Household => None,
    };
    let mut people: Vec<PersonId> = Vec::new();
    for rule in rules.iter().filter(|rule| rule.applies(notification, at)) {
        for target in &rule.targets {
            if let RuleTarget::Person(person) = target
                && Some(person) != owner
                && !people.contains(person)
            {
                people.push(person.clone());
            }
        }
    }
    people
}

/// The devices a notification goes to, each with how it arrives.
///
/// Every matching rule adds its targets. A device named twice keeps the first
/// arrival. When no rule matches, a personal notification goes with a sound to
/// the owner's phone and to each personal web app of theirs that is `connected`,
/// or nowhere (history only) when there is neither, and a household notification
/// goes to the same devices of every admin. With `also_to_desktops`, that
/// fallback reaches the own desktops of the owner, or of the admins, too; a
/// matching rule still decides alone. A removed device gets nothing, and a rule
/// with only removed targets counts as no match. For a feedback report, so does a
/// rule with only household devices.
///
/// A personal approval or question never goes to a device of another person.
/// When the rules leave none of its owner's own devices, it goes to the same
/// devices of the owner as the fallback. An owner without a phone gets it on
/// every device of their own, such as a tablet.
///
/// `admins` are the admins of the household, as the caller read them.
pub fn route(
    notification: &Notification,
    rules: &[RoutingRule],
    directory: &dyn Directory,
    at: LocalTime,
    also_to_desktops: bool,
    connected: &BTreeSet<DeviceId>,
    admins: &[PersonId],
) -> Vec<(DeviceId, Arrival)> {
    let routes = route_by_rules(
        notification,
        rules,
        directory,
        at,
        also_to_desktops,
        connected,
        admins,
    );
    let Some(owner) = only_for_owner(notification) else {
        return routes;
    };
    let by_a_rule = rules
        .iter()
        .any(|rule| rule.applies(notification, at) && rule.has_target(directory));
    let mut routes: Vec<(DeviceId, Arrival)> = routes
        .into_iter()
        .filter(|(device, _)| {
            directory
                .person_of_device(device)
                .is_none_or(|person| &person == owner)
        })
        .collect();
    let reaches_owner = routes
        .iter()
        .any(|(device, _)| directory.person_of_device(device).as_ref() == Some(owner));
    if !reaches_owner {
        add_own_devices(&mut routes, owner, directory, also_to_desktops, connected);
    }
    // Without a phone, and without a rule that names a device of theirs, any device they
    // have may be the one at hand: a tablet, for example, while their desktop is off.
    let chosen = by_a_rule && reaches_owner;
    if !chosen && notification.needs_answer && directory.phone_of(owner).is_none() {
        for device in directory.devices_of(owner) {
            add(&mut routes, &device, Arrival::Sound);
        }
    }
    routes
}

fn route_by_rules(
    notification: &Notification,
    rules: &[RoutingRule],
    directory: &dyn Directory,
    at: LocalTime,
    also_to_desktops: bool,
    connected: &BTreeSet<DeviceId>,
    admins: &[PersonId],
) -> Vec<(DeviceId, Arrival)> {
    let mut routes: Vec<(DeviceId, Arrival)> = Vec::new();
    let mut matched = false;
    for rule in rules
        .iter()
        .filter(|rule| rule.applies(notification, at) && rule.has_target(directory))
    {
        matched |= rule.keeps_fallback_out(notification, directory, true);
        for target in &rule.targets {
            match target {
                gone if gone.is_removed(directory) => {}
                RuleTarget::Device(device) => add(&mut routes, device, rule.arrival),
                RuleTarget::Person(person) => {
                    for (device, arrival) in
                        route_to_person(person, notification, rules, directory, at, connected)
                    {
                        add(&mut routes, &device, arrival);
                    }
                }
            }
        }
    }
    if matched {
        return routes;
    }
    let people = match &notification.owner {
        NotificationOwner::Person { person } => vec![person.clone()],
        NotificationOwner::Household => admins.to_vec(),
    };
    let mut fallback = Vec::new();
    for person in people {
        add_own_devices(
            &mut fallback,
            &person,
            directory,
            also_to_desktops,
            connected,
        );
    }
    add_after(fallback, routes)
}

/// Add a person's phone, their open web apps, and their own desktops when those
/// count too.
fn add_own_devices(
    routes: &mut Vec<(DeviceId, Arrival)>,
    person: &PersonId,
    directory: &dyn Directory,
    also_to_desktops: bool,
    connected: &BTreeSet<DeviceId>,
) {
    let desktops = if also_to_desktops {
        directory.desktops_of(person)
    } else {
        Vec::new()
    };
    let open_web_apps = directory
        .web_apps_of(person)
        .into_iter()
        .filter(|device| connected.contains(device));
    let phone = directory.phone_of(person).into_iter();
    for device in phone.chain(open_web_apps).chain(desktops) {
        add(routes, &device, Arrival::Sound);
    }
}
