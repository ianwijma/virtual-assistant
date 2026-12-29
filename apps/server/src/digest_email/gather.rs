//! What happened for one person in a stretch of time: only what they may see now, what
//! others did, and what they have not seen yet.

use std::collections::HashMap;

use heem_core::lists::{
    LIST_CREATED, LIST_DELETED, LIST_ITEM_ADDED, LIST_ITEM_CHANGED, LIST_ITEM_REMOVED,
    LIST_MOVED_IN, LIST_RENAMED, ListItemAdded, ListItemChanged,
};
use heem_core::ports::PortError;
use heem_protocol::ids::{ListId, LogId, PersonId, Timestamp};
use heem_protocol::notifications::{
    Notification, NotificationId, NotificationKind, NotificationOwner, Section,
};
use heem_protocol::sync::{SHARE_ENDED, SHARE_STARTED};
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::Value;

use super::DIGEST_ID_START;
use super::words::{ItemAction, Moment, What};
use crate::db::{Database, log_key};
use crate::email::{CodeCheck, may_leave_the_house, may_show};
use crate::notifications::{EMAIL_SOURCE, NotificationService};

/// Changes of a list by one person go in one line while they are no further apart.
const TOGETHER_MS: i64 = 60 * 60 * 1000;

/// Who a digest is for, and what time it is about: after `from`, up to and including
/// `until`.
pub(super) struct Stretch<'a> {
    pub person: &'a PersonId,
    pub is_admin: bool,
    pub from: Timestamp,
    pub until: Timestamp,
}

impl Stretch<'_> {
    fn holds(&self, at: Timestamp) -> bool {
        self.from < at && at <= self.until
    }
}

/// Everything for the digest, in the order it happened.
pub(super) fn gather(
    db: &Database,
    notifications: &NotificationService,
    stretch: &Stretch<'_>,
) -> Result<Vec<Moment>, PortError> {
    let mut moments = from_notifications(notifications, stretch);
    let (lists, emails) = db.with(|connection| {
        Ok((
            from_lists(connection, stretch)?,
            emails(connection, stretch)?,
        ))
    })?;
    for (list, moment) in lists {
        // A share has a notification: seen there is seen.
        let was_seen = matches!(moment.what, What::ListShared { .. })
            && notifications
                .list_for(&own(stretch), Some(stretch.person))
                .iter()
                .any(|notice| {
                    notice
                        .list_ref
                        .as_ref()
                        .is_some_and(|of| of.list_id == list)
                        && stretch.holds(notice.arrived_at)
                        && notice.seen_by.contains(stretch.person)
                });
        if !was_seen {
            moments.push(moment);
        }
    }
    let mut bare: Option<Moment> = None;
    for email in emails {
        // Deleted is dealt with, as is seen.
        let Some(notice) = notifications
            .notification(&email.notification_id)
            .filter(|notice| is_open_for(notice, stretch.person))
        else {
            continue;
        };
        let at = email.at;
        match email.told(&notice) {
            Some(what) => moments.push(Moment { at, what }),
            None => {
                let email_count = match &bare {
                    Some(Moment {
                        what: What::BareEmails { email_count },
                        ..
                    }) => email_count + 1,
                    _ => 1,
                };
                bare = Some(Moment {
                    at,
                    what: What::BareEmails { email_count },
                });
            }
        }
    }
    moments.extend(bare);
    moments.sort_by_key(|moment| moment.at);
    Ok(moments)
}

fn own(stretch: &Stretch<'_>) -> NotificationOwner {
    NotificationOwner::Person {
        person: stretch.person.clone(),
    }
}

/// Whether a notification still waits for this person.
fn is_open_for(notice: &Notification, person: &PersonId) -> bool {
    notice.section == Section::NeedsAttention && !notice.seen_by.contains(person)
}

/// The notifications the person has not seen, but for emails and lists, which are read
/// from where they are kept, and what rings.
fn from_notifications(notifications: &NotificationService, stretch: &Stretch<'_>) -> Vec<Moment> {
    let mut moments = Vec::new();
    // By application: how many, and when the last came.
    let mut forwarded: HashMap<String, (usize, Timestamp)> = HashMap::new();
    for owner in [own(stretch), NotificationOwner::Household] {
        for notice in notifications.list_for(&owner, Some(stretch.person)) {
            let for_admins = notice.feedback_report_key.is_some()
                || notice.kind == NotificationKind::VoiceMatchReport;
            if !stretch.holds(notice.arrived_at)
                || !is_open_for(&notice, stretch.person)
                || notice.source_name == EMAIL_SOURCE
                || notice.list_ref.is_some()
                || notice.kind == NotificationKind::Timer
                || (for_admins && !stretch.is_admin)
            {
                continue;
            }
            if let Some(origin) = notice.forwarded_from {
                // Such as a chat message: its words stay in the house.
                let (count, last) = forwarded
                    .entry(origin.application)
                    .or_insert((0, notice.arrived_at));
                *count += 1;
                *last = (*last).max(notice.arrived_at);
                continue;
            }
            // Its words stay out when they may hold a login code.
            let is_safe = may_leave_the_house(&notice.title, true);
            let what = match notice.kind {
                NotificationKind::Approval => What::Approval,
                // Its title is what the person wants to be reminded of.
                NotificationKind::Reminder => What::Notification {
                    title: "Reminder".to_owned(),
                    text: Some(notice.title).filter(|title| is_safe && title != "Reminder"),
                },
                _ => What::Notification {
                    title: if is_safe {
                        notice.title
                    } else {
                        "A notification".to_owned()
                    },
                    text: None,
                },
            };
            moments.push(Moment {
                at: notice.arrived_at,
                what,
            });
        }
    }
    moments.extend(
        forwarded
            .into_iter()
            .map(|(application, (notification_count, at))| Moment {
                at,
                what: What::FromApplication {
                    application,
                    notification_count,
                },
            }),
    );
    moments
}

struct NewEmail {
    at: Timestamp,
    notification_id: NotificationId,
    from: String,
    subject: String,
    /// It came in the household's mailbox.
    is_of_household: bool,
    /// Its owner wants no more told than that there is one.
    is_bare: bool,
    /// The login code that was found in it.
    login_code: Option<String>,
    /// The check for a login code left doubt.
    is_in_doubt: bool,
}

impl NewEmail {
    /// What the digest tells of it. None: no more than that there is one. A login code
    /// never leaves the house.
    fn told(self, notice: &Notification) -> Option<What> {
        // The watch looks for a code only where the notification can offer it: in a
        // person's own mailbox, when the notification names the sender.
        let was_checked = !self.is_of_household && notice.title == self.from;
        let check = self.login_code.map_or(CodeCheck::NoCode, CodeCheck::Found);
        let is_safe = |text: &str| may_show(text, &check) && may_leave_the_house(text, was_checked);
        if self.is_bare || !is_safe(&self.from) {
            return None;
        }
        // Read together: the sender can be the one that names a code.
        let is_subject_safe =
            !self.is_in_doubt && is_safe(&format!("{} {}", self.from, self.subject));
        Some(What::Email {
            subject: is_subject_safe.then_some(self.subject),
            from: self.from,
        })
    }
}

/// The new emails of the person's own mailboxes and of the household's.
fn emails(connection: &Connection, stretch: &Stretch<'_>) -> rusqlite::Result<Vec<NewEmail>> {
    let mut statement = connection.prepare(
        "SELECT emails.notified_at, emails.notification_id, emails.from_display, emails.subject,
                email_mailboxes.owner_person_id IS NULL,
                email_mailboxes.owner_person_id IS NOT NULL
                    AND email_mailboxes.notification_level = 'least',
                (SELECT login_code FROM email_login_codes
                 WHERE email_login_codes.email_id = emails.email_id),
                EXISTS (SELECT 1 FROM notification_possible_code_marks AS mark
                        WHERE mark.notification_id = emails.notification_id)
         FROM emails JOIN email_mailboxes USING (mailbox_id)
         WHERE (email_mailboxes.owner_person_id = ?1 OR email_mailboxes.owner_person_id IS NULL)
           AND emails.notification_id IS NOT NULL
           AND emails.notified_at > ?2 AND emails.notified_at <= ?3
           -- A digest that came in is no news.
           AND COALESCE(emails.message_id_header, '') NOT LIKE '%' || ?4 || '%'
         ORDER BY emails.notified_at",
    )?;
    let rows = statement.query_map(
        params![
            stretch.person.0,
            stretch.from.0,
            stretch.until.0,
            DIGEST_ID_START
        ],
        |row| {
            Ok(NewEmail {
                at: Timestamp(row.get(0)?),
                notification_id: NotificationId(row.get(1)?),
                from: row.get(2)?,
                subject: row.get(3)?,
                is_of_household: row.get(4)?,
                is_bare: row.get(5)?,
                login_code: row.get(6)?,
                is_in_doubt: row.get(7)?,
            })
        },
    )?;
    rows.collect()
}

/// A list the person sees now.
struct SeenList {
    id: ListId,
    name: String,
    log: LogId,
    /// What happened before is not theirs to know: the list was shared with them then.
    since: Timestamp,
}

/// One event of a list.
struct ListEvent {
    kind: String,
    record_key: String,
    by: Option<String>,
    at: Timestamp,
    body: Value,
}

/// What others did with the lists, with the list of each.
fn from_lists(
    connection: &Connection,
    stretch: &Stretch<'_>,
) -> rusqlite::Result<Vec<(ListId, Moment)>> {
    let names = names(connection)?;
    let name_of = |by: &Option<String>| {
        by.as_ref()
            .and_then(|person| names.get(person))
            .cloned()
            .unwrap_or_else(|| "Someone".to_owned())
    };
    let mut moments = Vec::new();
    let mut lists = Vec::new();
    let mut statement = connection.prepare(
        "SELECT list_id, list_name, owner_person_id FROM lists
         WHERE owner_person_id IS NULL OR owner_person_id = ?1",
    )?;
    let rows = statement.query_map([&stretch.person.0], |row| {
        let owner: Option<String> = row.get(2)?;
        Ok(SeenList {
            id: ListId(row.get(0)?),
            name: row.get(1)?,
            log: owner.map_or(LogId::Household, |owner| LogId::Person(PersonId(owner))),
            since: stretch.from,
        })
    })?;
    for list in rows {
        lists.push(list?);
    }
    for (list, owner, started_at) in shared_with(connection, stretch.person)? {
        if stretch.holds(started_at) {
            moments.push((
                list.id.clone(),
                Moment {
                    at: started_at,
                    what: What::ListShared {
                        by: name_of(&Some(owner)),
                        list_name: list.name.clone(),
                    },
                },
            ));
        }
        lists.push(SeenList {
            since: stretch.from.max(started_at),
            ..list
        });
    }
    for list in lists {
        let events = events_of(connection, &list, stretch.until)?;
        // Who changes a list has seen it: what came before their own change is no news.
        let first_new = events
            .iter()
            .rposition(|event| event.by.as_deref() == Some(stretch.person.0.as_str()))
            .map_or(0, |own| own + 1);
        for moment in moments_of(connection, &list, &events[first_new..], &name_of)? {
            moments.push((list.id.clone(), moment));
        }
    }
    moments.extend(removed_lists(connection, stretch, &name_of)?);
    Ok(moments)
}

/// The people of the household, by id: the name, or the start of the email address.
fn names(connection: &Connection) -> rusqlite::Result<HashMap<String, String>> {
    let mut statement = connection.prepare("SELECT person_id, person_name, email FROM people")?;
    let rows = statement.query_map([], |row| {
        let (name, email): (Option<String>, String) = (row.get(1)?, row.get(2)?);
        let stand_in = email.split('@').next().unwrap_or_default().to_owned();
        Ok((
            row.get::<_, String>(0)?,
            name.filter(|name| !name.trim().is_empty())
                .unwrap_or(stand_in),
        ))
    })?;
    rows.collect()
}

/// The lists others share with the person now: each with its owner, and since when.
fn shared_with(
    connection: &Connection,
    person: &PersonId,
) -> rusqlite::Result<Vec<(SeenList, String, Timestamp)>> {
    let mut statement = connection.prepare(
        "SELECT lists.list_id, lists.list_name, lists.owner_person_id
         FROM shares JOIN lists ON lists.owner_person_id = shares.owner
             AND shares.record_key = 'list:' || lists.list_id
         WHERE shares.shared_with = ?1",
    )?;
    let lists = statement
        .query_map([&person.0], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    // The person's own log tells when each started. One that only changed what they may do
    // is told as a start too, so the first after an end counts.
    let mut statement = connection.prepare(
        "SELECT kind, at, event_json FROM events
         WHERE log = ?1 AND kind IN (?2, ?3) ORDER BY seq",
    )?;
    let mut started: HashMap<(String, String), Timestamp> = HashMap::new();
    let rows = statement.query_map(
        params![
            log_key(&LogId::Person(person.clone())),
            SHARE_STARTED,
            SHARE_ENDED
        ],
        |row| {
            Ok((
                row.get::<_, String>(0)?,
                Timestamp(row.get(1)?),
                body_of(row.get(2)?),
            ))
        },
    )?;
    for row in rows {
        let (kind, at, body) = row?;
        let text = |field: &str| body[field].as_str().unwrap_or_default().to_owned();
        if text("shared_with") != person.0 {
            continue;
        }
        let share = (text("owner"), text("record_key"));
        if kind == SHARE_STARTED {
            started.entry(share).or_insert(at);
        } else {
            started.remove(&share);
        }
    }
    Ok(lists
        .into_iter()
        .filter_map(|(list_id, name, owner)| {
            // Without a known start nothing of it is told.
            let since = *started.get(&(owner.clone(), format!("list:{list_id}")))?;
            Some((
                SeenList {
                    id: ListId(list_id),
                    name,
                    log: LogId::Person(PersonId(owner.clone())),
                    since,
                },
                owner,
                since,
            ))
        })
        .collect())
}

fn body_of(event_json: String) -> Value {
    serde_json::from_str(&event_json).unwrap_or_default()
}

/// The events of a list and of its lines, after `list.since` and up to `until`.
fn events_of(
    connection: &Connection,
    list: &SeenList,
    until: Timestamp,
) -> rusqlite::Result<Vec<ListEvent>> {
    // The keys of the lines are `list:<id>/item:<id>`: they sort between `/` and `0`.
    let mut statement = connection.prepare(
        "SELECT kind, record_key, by_person, at, event_json FROM events
         WHERE log = ?1 AND (record_key = ?2 OR (record_key > ?2 || '/' AND record_key < ?2 || '0'))
           AND at > ?3 AND at <= ?4
         ORDER BY seq",
    )?;
    let rows = statement.query_map(
        params![
            log_key(&list.log),
            format!("list:{}", list.id.0),
            list.since.0,
            until.0
        ],
        |row| {
            Ok(ListEvent {
                kind: row.get(0)?,
                record_key: row.get(1)?,
                by: row.get(2)?,
                at: Timestamp(row.get(3)?),
                body: body_of(row.get(4)?),
            })
        },
    )?;
    rows.collect()
}

/// What became of one line of a list.
#[derive(Default)]
struct LineStory {
    is_new: bool,
    is_removed: bool,
    text_changed: bool,
    ticked: Option<bool>,
    /// Who changed it last, and when.
    by: Option<String>,
    at: Option<Timestamp>,
}

/// The moments of one list. What was done and undone again is left out.
fn moments_of(
    connection: &Connection,
    list: &SeenList,
    events: &[ListEvent],
    name_of: &dyn Fn(&Option<String>) -> String,
) -> rusqlite::Result<Vec<Moment>> {
    let mut moments = Vec::new();
    let mut lines: Vec<(&str, LineStory)> = Vec::new();
    let mut renamed: Option<&ListEvent> = None;
    for event in events {
        let list_name = list.name.clone();
        match event.kind.as_str() {
            // The first "Shopping" list is made by nobody.
            LIST_CREATED if event.by.is_some() => moments.push(Moment {
                at: event.at,
                what: What::ListMade {
                    by: name_of(&event.by),
                    list_name,
                },
            }),
            LIST_MOVED_IN => {
                // Its lines came with it.
                lines.clear();
                if list.log == LogId::Household {
                    moments.push(Moment {
                        at: event.at,
                        what: What::ListSharedWithHousehold {
                            by: name_of(&event.by),
                            list_name,
                        },
                    });
                }
            }
            LIST_RENAMED => renamed = Some(event),
            LIST_ITEM_ADDED | LIST_ITEM_CHANGED | LIST_ITEM_REMOVED => {
                let index = lines
                    .iter()
                    .position(|(key, _)| *key == event.record_key)
                    .unwrap_or_else(|| {
                        lines.push((&event.record_key, LineStory::default()));
                        lines.len() - 1
                    });
                let story = &mut lines[index].1;
                match event.kind.as_str() {
                    LIST_ITEM_ADDED => (story.is_new, story.is_removed) = (true, false),
                    LIST_ITEM_REMOVED => story.is_removed = true,
                    _ => {
                        let changed: Option<ListItemChanged> =
                            serde_json::from_value(event.body.clone()).ok();
                        if let Some(changed) = changed {
                            story.text_changed |= changed.item_text.is_some();
                            story.ticked = changed.ticked.or(story.ticked);
                        }
                    }
                }
                story.by.clone_from(&event.by);
                story.at = Some(event.at);
            }
            _ => {}
        }
    }
    if let Some(event) = renamed {
        moments.push(Moment {
            at: event.at,
            what: What::ListRenamed {
                by: name_of(&event.by),
                list_name: list.name.clone(),
            },
        });
    }
    // Lines changed by one person in the same way stand together.
    let mut groups: Vec<(Option<String>, ItemAction, Timestamp, Vec<String>)> = Vec::new();
    lines.sort_by_key(|(_, story)| story.at);
    for (record_key, story) in lines {
        let action = match story {
            LineStory {
                is_new: true,
                is_removed: true,
                ..
            } => continue,
            LineStory {
                is_removed: true, ..
            } => ItemAction::Removed,
            LineStory { is_new: true, .. } => ItemAction::Added,
            LineStory {
                ticked: Some(true), ..
            } => ItemAction::TickedOff,
            LineStory {
                text_changed: true, ..
            } => ItemAction::Changed,
            LineStory {
                ticked: Some(false),
                ..
            } => ItemAction::Unticked,
            _ => continue,
        };
        let (Some(at), Some(text)) = (story.at, line_text(connection, &list.log, record_key)?)
        else {
            continue;
        };
        match groups.iter_mut().find(|(by, done, last, _)| {
            *by == story.by && *done == action && at.0 - last.0 <= TOGETHER_MS
        }) {
            Some((_, _, last, texts)) => {
                *last = at;
                texts.push(text);
            }
            None => groups.push((story.by, action, at, vec![text])),
        }
    }
    moments.extend(
        groups
            .into_iter()
            .map(|(by, action, at, item_texts)| Moment {
                at,
                what: What::ItemsChanged {
                    by: name_of(&by),
                    list_name: list.name.clone(),
                    action,
                    item_texts,
                },
            }),
    );
    Ok(moments)
}

/// The last text of a line, also of one that was removed.
fn line_text(
    connection: &Connection,
    log: &LogId,
    record_key: &str,
) -> rusqlite::Result<Option<String>> {
    let mut statement = connection.prepare(
        "SELECT event_json FROM events WHERE log = ?1 AND record_key = ?2 ORDER BY seq DESC",
    )?;
    let mut rows = statement.query(params![log_key(log), record_key])?;
    while let Some(row) = rows.next()? {
        let body = body_of(row.get(0)?);
        let added: Option<ListItemAdded> = serde_json::from_value(body.clone()).ok();
        let changed: Option<ListItemChanged> = serde_json::from_value(body).ok();
        let text = added
            .map(|added| added.item_text)
            .or_else(|| changed.and_then(|changed| changed.item_text));
        if text.is_some() {
            return Ok(text);
        }
    }
    // It came with a list that moved: the table has it, as long as it is there.
    let Some((list_id, item_id)) = record_key
        .strip_prefix("list:")
        .and_then(|rest| rest.split_once("/item:"))
    else {
        return Ok(None);
    };
    connection
        .query_row(
            "SELECT item_text FROM list_items WHERE list_id = ?1 AND item_id = ?2",
            [list_id, item_id],
            |row| row.get(0),
        )
        .optional()
}

/// The lists of the household that others removed.
fn removed_lists(
    connection: &Connection,
    stretch: &Stretch<'_>,
    name_of: &dyn Fn(&Option<String>) -> String,
) -> rusqlite::Result<Vec<(ListId, Moment)>> {
    let log = log_key(&LogId::Household);
    let mut statement = connection.prepare(
        "SELECT record_key, by_person, at FROM events
         WHERE log = ?1 AND kind = ?2 AND at > ?3 AND at <= ?4 ORDER BY seq",
    )?;
    let removed = statement
        .query_map(
            params![log, LIST_DELETED, stretch.from.0, stretch.until.0],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, Option<String>>(1)?,
                    Timestamp(row.get(2)?),
                ))
            },
        )?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut moments = Vec::new();
    for (record_key, by, at) in removed {
        if by.as_deref() == Some(stretch.person.0.as_str()) {
            continue;
        }
        // The name it had last, and when the household got it.
        let named: Vec<(Timestamp, Value)> = connection
            .prepare(
                "SELECT at, event_json FROM events
                 WHERE log = ?1 AND record_key = ?2 AND kind IN (?3, ?4, ?5) ORDER BY seq",
            )?
            .query_map(
                params![log, record_key, LIST_CREATED, LIST_MOVED_IN, LIST_RENAMED],
                |row| Ok((Timestamp(row.get(0)?), body_of(row.get(1)?))),
            )?
            .collect::<rusqlite::Result<_>>()?;
        let (Some((came_at, _)), Some((_, last))) = (named.first(), named.last()) else {
            continue;
        };
        let Some(list_name) = last["list_name"].as_str() else {
            continue;
        };
        // One that came and went in between is no news.
        if *came_at > stretch.from {
            continue;
        }
        moments.push((
            ListId(record_key.trim_start_matches("list:").to_owned()),
            Moment {
                at,
                what: What::ListRemoved {
                    by: name_of(&by),
                    list_name: list_name.to_owned(),
                },
            },
        ));
    }
    Ok(moments)
}
