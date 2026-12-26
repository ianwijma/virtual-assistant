//! The admin access log, kept in the `admin_access_entries` table: each time
//! an admin read or changed another person's things.

use std::sync::Arc;

use heem_core::ports::PortError;
use heem_core::ports::clock::Clock;
use heem_core::ports::permission::{Actor, Role};
use heem_protocol::admin_logs::{AdminAccessEntry, AdminAccessKind, LogFilter, LogPagePosition};
use heem_protocol::ids::{DeviceId, PersonId, Timestamp};
use rusqlite::params;

use crate::admin_logs::{page_params, split_page};
use crate::db::Database;

/// The admin access log. Cloning gives another handle to the same table.
#[derive(Clone)]
pub struct AccessLog {
    db: Database,
    clock: Arc<dyn Clock>,
}

impl AccessLog {
    /// A log over the database. The clock gives the time of an entry.
    pub fn new(db: Database, clock: Arc<dyn Clock>) -> Self {
        Self { db, clock }
    }

    /// Note that the actor read or changed a person's things. Only an admin
    /// acting on another person is noted. A write that fails is logged and
    /// never fails the request.
    pub fn note(
        &self,
        actor: &Actor,
        accessed_person: &PersonId,
        kind: AdminAccessKind,
        request_type: &str,
    ) {
        if actor.role != Some(Role::Admin) {
            return;
        }
        let Some(admin_person) = &actor.person else {
            return;
        };
        if admin_person == accessed_person {
            return;
        }
        if let Err(error) = self.insert(actor, admin_person, accessed_person, kind, request_type) {
            tracing::warn!(%error, "an admin access entry was not kept");
        }
    }

    /// Note that the actor read or changed the things of every person in
    /// `accessed_people`, all in one transaction: all entries are kept or none.
    /// The same skip rules as `note` hold. Unlike `note`, a failed write is
    /// returned, so the caller can refuse to send the private reply.
    pub fn note_all<'a>(
        &self,
        actor: &Actor,
        accessed_people: impl IntoIterator<Item = &'a PersonId>,
        kind: AdminAccessKind,
        request_type: &str,
    ) -> Result<(), PortError> {
        if actor.role != Some(Role::Admin) {
            return Ok(());
        }
        let Some(admin_person) = &actor.person else {
            return Ok(());
        };
        let accessed: Vec<&PersonId> = accessed_people
            .into_iter()
            .filter(|person| *person != admin_person)
            .collect();
        if accessed.is_empty() {
            return Ok(());
        }
        let accessed_at = self.clock.now().0;
        self.db.with(|connection| {
            let transaction = connection.transaction()?;
            for person in accessed {
                insert_entry(
                    &transaction,
                    accessed_at,
                    actor,
                    admin_person,
                    person,
                    kind,
                    request_type,
                )?;
            }
            transaction.commit()
        })
    }

    fn insert(
        &self,
        actor: &Actor,
        admin_person: &PersonId,
        accessed_person: &PersonId,
        kind: AdminAccessKind,
        request_type: &str,
    ) -> Result<(), PortError> {
        let accessed_at = self.clock.now().0;
        self.db.with(|connection| {
            insert_entry(
                connection,
                accessed_at,
                actor,
                admin_person,
                accessed_person,
                kind,
                request_type,
            )
        })
    }

    /// One page of the entries that match the filter, newest first, and
    /// whether older entries exist. The person filter matches the admin who
    /// acted and the person whose things were read. `before` is the last
    /// entry of the previous page.
    pub fn list(
        &self,
        filter: &LogFilter,
        before: Option<&LogPagePosition>,
        page_size: usize,
    ) -> Result<(Vec<AdminAccessEntry>, bool), PortError> {
        self.db.with(|connection| {
            let mut statement = connection.prepare(
                "SELECT admin_access_entry_id, accessed_at, admin_person_id, admin_device_id, \
                        accessed_person_id, access_kind, request_type \
                 FROM admin_access_entries \
                 WHERE (?1 IS NULL OR accessed_at >= ?1) \
                 AND (?2 IS NULL OR accessed_at <= ?2) \
                 AND (?3 IS NULL OR admin_person_id = ?3 OR accessed_person_id = ?3) \
                 AND (?4 IS NULL OR admin_device_id = ?4) \
                 AND (?5 IS NULL OR accessed_at < ?5 \
                      OR (accessed_at = ?5 AND admin_access_entry_id < ?6)) \
                 ORDER BY accessed_at DESC, admin_access_entry_id DESC \
                 LIMIT ?7",
            )?;
            let entries = statement
                .query_map(page_params(filter, before, page_size), |row| {
                    let kind: String = row.get(5)?;
                    Ok(AdminAccessEntry {
                        admin_access_entry_id: row.get(0)?,
                        accessed_at: Timestamp(row.get(1)?),
                        admin_person: PersonId(row.get(2)?),
                        admin_device: DeviceId(row.get(3)?),
                        accessed_person: PersonId(row.get(4)?),
                        access_kind: if kind == "change" {
                            AdminAccessKind::Change
                        } else {
                            AdminAccessKind::Read
                        },
                        request_type: row.get(6)?,
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(split_page(entries, page_size))
        })
    }

    /// Remove at most `most_rows` entries from before `limit`. Returns how many went.
    pub fn remove_older_than(
        &self,
        limit: Timestamp,
        most_rows: usize,
    ) -> Result<usize, PortError> {
        self.db.with(|connection| {
            connection.execute(
                "DELETE FROM admin_access_entries WHERE admin_access_entry_id IN \
                 (SELECT admin_access_entry_id FROM admin_access_entries \
                  WHERE accessed_at < ?1 LIMIT ?2)",
                params![limit.0, most_rows as i64],
            )
        })
    }
}

/// Insert one entry on a connection or a transaction.
fn insert_entry(
    connection: &rusqlite::Connection,
    accessed_at: i64,
    actor: &Actor,
    admin_person: &PersonId,
    accessed_person: &PersonId,
    kind: AdminAccessKind,
    request_type: &str,
) -> rusqlite::Result<()> {
    let kind = match kind {
        AdminAccessKind::Read => "read",
        AdminAccessKind::Change => "change",
    };
    connection.execute(
        "INSERT INTO admin_access_entries \
         (accessed_at, admin_person_id, admin_device_id, accessed_person_id, \
          access_kind, request_type) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            accessed_at,
            admin_person.0,
            actor.device.0,
            accessed_person.0,
            kind,
            request_type
        ],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use heem_core::fakes::FakeClock;

    use super::*;

    fn actor(person: &str, role: Role) -> Actor {
        Actor {
            device: DeviceId(format!("{person}-device")),
            person: Some(PersonId(person.into())),
            role: Some(role),
        }
    }

    #[test]
    fn only_an_admin_acting_on_someone_else_is_noted() {
        let log = AccessLog::new(
            Database::open_in_memory().unwrap(),
            Arc::new(FakeClock::new(Timestamp(5))),
        );
        let member = PersonId("m".into());
        log.note(
            &actor("a", Role::Admin),
            &member,
            AdminAccessKind::Read,
            "people.get",
        );
        log.note(
            &actor("a", Role::Admin),
            &PersonId("a".into()),
            AdminAccessKind::Read,
            "people.get",
        );
        log.note(
            &actor("m", Role::Member),
            &PersonId("x".into()),
            AdminAccessKind::Read,
            "people.get",
        );
        let page = |filter: &LogFilter| log.list(filter, None, 200).unwrap().0;
        let all = page(&LogFilter::default());
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].accessed_person, member);
        assert_eq!(all[0].admin_device, DeviceId("a-device".into()));
        let by_person = LogFilter {
            person: Some(member),
            ..LogFilter::default()
        };
        assert_eq!(page(&by_person).len(), 1);
        let too_late = LogFilter {
            since: Some(Timestamp(6)),
            ..LogFilter::default()
        };
        assert!(page(&too_late).is_empty());
    }
}
