//! Removing the old rows of the logs: the request timelines, the summoning log,
//! the admin access log and the audit log of the settings.

use std::sync::Arc;
use std::time::Duration;

use heem_core::ports::PortError;
use heem_core::ports::clock::Clock;
use heem_protocol::ids::Timestamp;
use tokio::task::JoinHandle;

use super::AppState;
use crate::access_log::AccessLog;
use crate::audit::SqliteAuditLog;
use crate::db::Database;
use crate::summoning::SqliteSummoningLog;
use crate::voice::VoiceTimelines;

/// How long a row of a log is kept: one year.
const LOGS_KEPT_MS: i64 = 365 * 24 * 60 * 60 * 1000;
/// How often the old rows are removed.
const LOG_EXPIRY_INTERVAL: Duration = Duration::from_secs(60 * 60);
/// How many rows go in one step. The database is free for others between two steps.
const ROWS_PER_STEP: usize = 200;
/// The pause between two steps.
const PAUSE_BETWEEN_STEPS: Duration = Duration::from_millis(20);

/// Every hour: remove the rows of the logs that are more than a year old.
///
/// A row goes only when it was too old in the pass before as well. So a clock that is
/// wrong for less than an hour removes nothing, and nothing is removed during start-up.
pub(super) fn spawn_log_expiry(state: AppState) -> JoinHandle<()> {
    tokio::spawn(async move {
        let logs = ExpiringLogs::new(state.database.clone(), state.clock.clone());
        let mut interval = tokio::time::interval(LOG_EXPIRY_INTERVAL);
        let mut previous_pass = None;
        loop {
            interval.tick().await;
            let now = state.clock.now();
            if let Some(previous) = previous_pass.replace(now) {
                logs.remove_older_than(expiry_limit(previous, now)).await;
            }
        }
    })
}

/// Rows from before this time are removed, by the earlier of the two passes.
fn expiry_limit(previous_pass: Timestamp, now: Timestamp) -> Timestamp {
    Timestamp(previous_pass.0.min(now.0).saturating_sub(LOGS_KEPT_MS))
}

/// The logs whose rows are kept for a year.
struct ExpiringLogs {
    timelines: VoiceTimelines,
    summoning: SqliteSummoningLog,
    access: AccessLog,
    audit: SqliteAuditLog,
}

impl ExpiringLogs {
    fn new(database: Database, clock: Arc<dyn Clock>) -> Self {
        Self {
            timelines: VoiceTimelines::new(database.clone(), clock.clone()),
            summoning: SqliteSummoningLog::new(database.clone()),
            access: AccessLog::new(database.clone(), clock),
            audit: SqliteAuditLog::new(database),
        }
    }

    /// Remove the rows from before `limit`. A log that fails does not stop the others.
    async fn remove_older_than(&self, limit: Timestamp) {
        remove_in_steps("request timelines", || {
            self.timelines.remove_older_than(limit, ROWS_PER_STEP)
        })
        .await;
        remove_in_steps("summoning decisions", || {
            self.summoning.remove_older_than(limit, ROWS_PER_STEP)
        })
        .await;
        remove_in_steps("admin access entries", || {
            self.access.remove_older_than(limit, ROWS_PER_STEP)
        })
        .await;
        remove_in_steps("setting changes", || {
            self.audit.remove_older_than(limit, ROWS_PER_STEP)
        })
        .await;
    }
}

/// Run `remove_step` until it removes nothing more.
async fn remove_in_steps(log_name: &str, remove_step: impl Fn() -> Result<usize, PortError>) {
    let mut removed = 0;
    loop {
        match remove_step() {
            Ok(0) => break,
            Ok(count) => removed += count,
            Err(error) => {
                tracing::error!("cannot remove old {log_name}: {error}");
                break;
            }
        }
        tokio::time::sleep(PAUSE_BETWEEN_STEPS).await;
    }
    if removed > 0 {
        tracing::info!("removed {removed} old {log_name}");
    }
}

#[cfg(test)]
mod tests {
    use heem_core::fakes::FakeClock;

    use super::*;

    fn count(database: &Database, table: &str) -> i64 {
        database
            .with(|c| c.query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0)))
            .unwrap()
    }

    #[test]
    fn a_clock_that_jumps_ahead_for_one_pass_moves_no_limit() {
        let year = LOGS_KEPT_MS;
        let real = Timestamp(3 * year);
        let wrong = Timestamp(9 * year);
        assert_eq!(expiry_limit(real, wrong), Timestamp(2 * year));
        assert_eq!(expiry_limit(wrong, real), Timestamp(2 * year));
    }

    #[tokio::test]
    async fn only_rows_from_before_the_limit_go_from_every_log() {
        let database = Database::open_in_memory().unwrap();
        // More old summoning decisions than one step removes.
        database
            .with(|c| {
                c.execute_batch(
                    "INSERT INTO request_timelines (request_timeline_id, finished_at)
                         VALUES (1, 99), (2, 100);
                     INSERT INTO request_timeline_steps
                         (request_timeline_id, step_position, step_kind, at_ms)
                         VALUES (1, 0, 'finished', 0), (2, 0, 'finished', 0);
                     INSERT INTO request_timeline_screens
                         (request_timeline_id, screen_number, rounds_needed, shown_at_ms)
                         VALUES (1, 1, 1, 0), (2, 1, 1, 0);
                     WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 450)
                     INSERT INTO summoning_decisions
                         (decided_at, device_id, from_state, to_state, reason_code, reason_text)
                         SELECT 99, 'd', 'idle', 'idle', 'typed', 'typed' FROM n;
                     INSERT INTO summoning_decisions
                         (decided_at, device_id, from_state, to_state, reason_code, reason_text)
                         VALUES (100, 'd', 'idle', 'idle', 'typed', 'typed');
                     INSERT INTO admin_access_entries
                         (accessed_at, admin_person_id, admin_device_id, accessed_person_id,
                          access_kind, request_type)
                         VALUES (99, 'a', 'd', 'b', 'read', 'people.get'),
                                (100, 'a', 'd', 'b', 'read', 'people.get');",
                )
            })
            .unwrap();
        let logs = ExpiringLogs::new(database.clone(), Arc::new(FakeClock::new(Timestamp(0))));
        logs.remove_older_than(Timestamp(100)).await;
        for table in [
            "request_timelines",
            "request_timeline_steps",
            "request_timeline_screens",
            "summoning_decisions",
            "admin_access_entries",
        ] {
            assert_eq!(count(&database, table), 1, "{table}");
        }
    }

    #[tokio::test]
    async fn an_old_setting_change_stays_as_long_as_its_undo() {
        let database = Database::open_in_memory().unwrap();
        // 2 undid 1 and is recent. 4 undid 3, and both are old. 5 stands alone.
        database
            .with(|c| {
                c.execute_batch(
                    "INSERT INTO setting_changes
                         (setting_change_id, change_id, changed_at, setting_scope, owner_key,
                          setting_key, new_value_json, undoable, undoes_setting_change_id)
                         VALUES (1, 'a', 10, 'household', '', 'k', '1', 1, NULL),
                                (2, 'b', 200, 'household', '', 'k', '1', 1, 1),
                                (3, 'c', 11, 'household', '', 'k', '1', 1, NULL),
                                (4, 'd', 12, 'household', '', 'k', '1', 1, 3),
                                (5, 'e', 13, 'household', '', 'k', '1', 1, NULL);",
                )
            })
            .unwrap();
        let logs = ExpiringLogs::new(database.clone(), Arc::new(FakeClock::new(Timestamp(0))));
        logs.remove_older_than(Timestamp(100)).await;
        let kept: i64 = database
            .with(|c| {
                c.query_row(
                    "SELECT count(*) FROM setting_changes WHERE setting_change_id IN (1, 2)",
                    [],
                    |r| r.get(0),
                )
            })
            .unwrap();
        assert_eq!(kept, 2);
        assert_eq!(count(&database, "setting_changes"), 2);

        logs.remove_older_than(Timestamp(201)).await;
        assert_eq!(count(&database, "setting_changes"), 0);
    }
}
