//! Removing the old rows of the logs: the request timelines, the summoning log,
//! the admin access log and the audit log of the settings.

use std::sync::Arc;
use std::time::Duration;

use heem_core::ports::PortError;
use heem_core::ports::clock::Clock;
use heem_protocol::ids::Timestamp;
use tokio::task::JoinHandle;
use tokio::time::MissedTickBehavior;

use super::AppState;
use crate::access_log::AccessLog;
use crate::audit::SqliteAuditLog;
use crate::db::Database;
use crate::summoning::SqliteSummoningLog;
use crate::voice::VoiceTimelines;

const DAY_MS: i64 = 24 * 60 * 60 * 1000;
/// How long a row of a log is kept: one year.
const LOGS_KEPT_MS: i64 = 365 * DAY_MS;
/// How often the old rows are removed.
const LOG_EXPIRY_INTERVAL: Duration = Duration::from_secs(60 * 60);
/// A clock that is this much further than it should be is not believed at once.
const FAR_AHEAD_MS: i64 = 30 * DAY_MS;
/// How long nothing is removed after the clock was far ahead.
const WAIT_AFTER_FAR_AHEAD_MS: u64 = DAY_MS as u64;
/// How many rows go in one step. The database is free for others between two steps.
const ROWS_PER_STEP: usize = 200;
/// The pause between two steps.
const PAUSE_BETWEEN_STEPS: Duration = Duration::from_millis(20);

/// Every hour: remove the rows of the logs that are more than a year old.
pub(super) fn spawn_log_expiry(state: AppState) -> JoinHandle<()> {
    tokio::spawn(async move {
        let mut expiry = LogExpiry::new(state.database.clone(), state.clock.clone());
        let mut interval = tokio::time::interval(LOG_EXPIRY_INTERVAL);
        // After a stall the next pass is an hour later too, never two at once.
        interval.set_missed_tick_behavior(MissedTickBehavior::Delay);
        loop {
            interval.tick().await;
            expiry.pass().await;
        }
    })
}

/// When a pass ran, on both clocks.
#[derive(Clone, Copy)]
struct PassTime {
    now: Timestamp,
    monotonic_ms: u64,
}

/// Removes the old rows, a pass at a time.
///
/// What is removed cannot come back, so a wrong clock must not remove it:
/// - A row goes only when it was too old in the pass before as well. The first pass
///   removes nothing.
/// - While the clock is far ahead of what was stored, or jumped far ahead since the last
///   pass, nothing goes for a day. That gives the clock time to be put right.
struct LogExpiry {
    database: Database,
    clock: Arc<dyn Clock>,
    logs: ExpiringLogs,
    previous_pass: Option<PassTime>,
    /// Nothing is removed before this moment of the monotonic clock.
    waits_until_ms: u64,
}

impl LogExpiry {
    fn new(database: Database, clock: Arc<dyn Clock>) -> Self {
        Self {
            logs: ExpiringLogs::new(database.clone(), clock.clone()),
            database,
            clock,
            previous_pass: None,
            waits_until_ms: 0,
        }
    }

    async fn pass(&mut self) {
        if let Some(limit) = self.next_limit() {
            self.logs.remove_older_than(limit).await;
        }
    }

    /// Rows from before this time go in this pass. `None` when nothing may go.
    fn next_limit(&mut self) -> Option<Timestamp> {
        let this_pass = PassTime {
            now: self.clock.now(),
            monotonic_ms: self.clock.monotonic_ms(),
        };
        let previous = self.previous_pass.replace(this_pass);
        if self.is_far_ahead(previous, this_pass) {
            tracing::warn!("the clock is far ahead: no old log rows are removed for a day");
            self.waits_until_ms = this_pass.monotonic_ms + WAIT_AFTER_FAR_AHEAD_MS;
        }
        let previous = previous?;
        (this_pass.monotonic_ms >= self.waits_until_ms).then(|| {
            Timestamp(
                previous
                    .now
                    .0
                    .min(this_pass.now.0)
                    .saturating_sub(LOGS_KEPT_MS),
            )
        })
    }

    /// Whether the clock is much further than it should be: than the time that passed
    /// since the last pass, or in the first pass, than what was stored last.
    fn is_far_ahead(&self, previous: Option<PassTime>, this_pass: PassTime) -> bool {
        let expected = match previous {
            Some(previous) => {
                let passed = this_pass.monotonic_ms.saturating_sub(previous.monotonic_ms);
                previous.now.0.saturating_add(passed as i64)
            }
            // The rows of the last day do not count: a server that started again with a
            // wrong clock has stored some with the wrong time.
            None => match self.newest_row_before(Timestamp(this_pass.now.0 - DAY_MS)) {
                Ok(Some(newest)) => newest.0,
                // Nothing that could be removed is stored.
                Ok(None) => return false,
                Err(error) => {
                    tracing::error!("cannot read when the logs were last written: {error}");
                    return true;
                }
            },
        };
        this_pass.now.0.saturating_sub(expected) > FAR_AHEAD_MS
    }

    /// The time of the newest row from before `limit`, over all four logs.
    fn newest_row_before(&self, limit: Timestamp) -> Result<Option<Timestamp>, PortError> {
        self.database.with(|connection| {
            let newest: Option<i64> = connection.query_row(
                "SELECT MAX(stored_at) FROM ( \
                     SELECT MAX(finished_at) AS stored_at FROM request_timelines \
                         WHERE finished_at < ?1 \
                     UNION ALL SELECT MAX(decided_at) FROM summoning_decisions \
                         WHERE decided_at < ?1 \
                     UNION ALL SELECT MAX(accessed_at) FROM admin_access_entries \
                         WHERE accessed_at < ?1 \
                     UNION ALL SELECT MAX(changed_at) FROM setting_changes \
                         WHERE changed_at < ?1)",
                [limit.0],
                |row| row.get(0),
            )?;
            Ok(newest.map(Timestamp))
        })
    }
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

    const HOUR_MS: i64 = 60 * 60 * 1000;
    /// The time the tests start at.
    const START: i64 = 10 * LOGS_KEPT_MS;

    fn count(database: &Database, table: &str) -> i64 {
        database
            .with(|c| c.query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0)))
            .unwrap()
    }

    /// An expiry over request timelines that finished at these times.
    fn expiry_with(finished_at: &[i64]) -> (LogExpiry, Arc<FakeClock>, Database) {
        let database = Database::open_in_memory().unwrap();
        database
            .with(|c| {
                for at in finished_at {
                    c.execute(
                        "INSERT INTO request_timelines (finished_at) VALUES (?1)",
                        [at],
                    )?;
                }
                Ok(())
            })
            .unwrap();
        let clock = Arc::new(FakeClock::new(Timestamp(START)));
        let expiry = LogExpiry::new(database.clone(), clock.clone());
        (expiry, clock, database)
    }

    #[tokio::test]
    async fn a_row_goes_only_when_it_was_too_old_an_hour_earlier_as_well() {
        let year_ago = START - LOGS_KEPT_MS;
        let (mut expiry, clock, database) =
            expiry_with(&[year_ago - 1, year_ago + HOUR_MS / 2, START - 2 * DAY_MS]);
        expiry.pass().await;
        assert_eq!(count(&database, "request_timelines"), 3);

        clock.advance(HOUR_MS as u64);
        expiry.pass().await;
        assert_eq!(count(&database, "request_timelines"), 2);

        clock.advance(HOUR_MS as u64);
        expiry.pass().await;
        assert_eq!(count(&database, "request_timelines"), 1);
    }

    #[tokio::test]
    async fn a_clock_that_jumps_far_ahead_removes_nothing_for_a_day() {
        let (mut expiry, clock, database) = expiry_with(&[START - 2 * DAY_MS]);
        expiry.pass().await;
        clock.set(Timestamp(START + 2 * LOGS_KEPT_MS));
        for _ in 0..24 {
            clock.advance(HOUR_MS as u64);
            expiry.pass().await;
        }
        assert_eq!(count(&database, "request_timelines"), 1);

        // It stays there: this is the time then.
        clock.advance(HOUR_MS as u64);
        expiry.pass().await;
        assert_eq!(count(&database, "request_timelines"), 0);
    }

    #[tokio::test]
    async fn a_start_far_after_the_last_rows_removes_nothing_for_a_day() {
        // The second row was stored with the wrong clock, before the server started again.
        let (mut expiry, clock, database) =
            expiry_with(&[START - 2 * LOGS_KEPT_MS, START - HOUR_MS]);
        for _ in 0..24 {
            expiry.pass().await;
            clock.advance(HOUR_MS as u64);
        }
        assert_eq!(count(&database, "request_timelines"), 2);

        expiry.pass().await;
        assert_eq!(count(&database, "request_timelines"), 1);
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

    #[test]
    fn a_setting_change_and_its_undo_go_together() {
        let database = Database::open_in_memory().unwrap();
        // 2 undid 1 and is recent. 4 undid 3, and 5 undid 4: all old. 6 stands alone.
        // 8 undid 7, with a clock that was set back in between.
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
                                (5, 'e', 13, 'household', '', 'k', '1', 1, 4),
                                (6, 'f', 14, 'household', '', 'k', '1', 1, NULL),
                                (7, 'g', 120, 'household', '', 'k', '1', 1, NULL),
                                (8, 'h', 90, 'household', '', 'k', '1', 1, 7);",
                )
            })
            .unwrap();
        let kept = || -> Vec<i64> {
            database
                .with(|c| {
                    c.prepare("SELECT setting_change_id FROM setting_changes ORDER BY 1")?
                        .query_map([], |row| row.get(0))?
                        .collect()
                })
                .unwrap()
        };
        let audit = SqliteAuditLog::new(database.clone());
        // One step takes a change with every undo after it, whatever its size.
        assert_eq!(audit.remove_older_than(Timestamp(100), 1).unwrap(), 3);
        assert_eq!(kept(), [1, 2, 6, 7, 8]);
        assert_eq!(audit.remove_older_than(Timestamp(100), 1).unwrap(), 1);
        assert_eq!(audit.remove_older_than(Timestamp(100), 1).unwrap(), 0);
        assert_eq!(kept(), [1, 2, 7, 8]);

        assert_eq!(audit.remove_older_than(Timestamp(201), 200).unwrap(), 4);
        assert!(kept().is_empty());
    }
}
