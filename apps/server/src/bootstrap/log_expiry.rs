//! Removing the old rows of the logs: the request timelines, the summoning log,
//! the admin access log and the audit log of the settings. The rejected requests to
//! join that nobody came back for go in the same passes.

use std::sync::Arc;
use std::time::Duration;

use heem_core::ports::PortError;
use heem_core::ports::clock::Clock;
use heem_protocol::ids::Timestamp;
use rusqlite::OptionalExtension;
use tokio::task::JoinHandle;
use tokio::time::MissedTickBehavior;

use super::AppState;
use crate::access_log::AccessLog;
use crate::audit::SqliteAuditLog;
use crate::db::Database;
use crate::pairing::WaitingDevices;
use crate::summoning::{HEARD_WORDS_KEPT_MS, SqliteSummoningLog};
use crate::voice::VoiceTimelines;

const DAY_MS: i64 = 24 * 60 * 60 * 1000;
/// How long a row of a log is kept: one year.
const LOGS_KEPT_MS: i64 = 365 * DAY_MS;
/// How long a rejected request to join is kept for its device to come back.
const REJECTED_REQUEST_KEPT_MS: i64 = 90 * DAY_MS;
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

impl PassTime {
    /// Whether the clock is much further than at an earlier pass of this run, and the time
    /// that passed since then.
    fn is_far_ahead_of(self, earlier: PassTime) -> bool {
        let passed = self.monotonic_ms.saturating_sub(earlier.monotonic_ms);
        let expected = earlier.now.0.saturating_add(passed as i64);
        self.now.0.saturating_sub(expected) > FAR_AHEAD_MS
    }
}

/// Removes the old rows, a pass at a time.
///
/// What is removed cannot come back, so a wrong clock must not remove it:
/// - A row goes only when it was too old in the pass before as well. The first pass
///   removes nothing.
/// - While the clock is far ahead of the last pass that believed it, nothing goes for a
///   day. That gives the clock time to be put right. The time of that pass is stored, so
///   it also counts after a restart, and a pass that waits never moves it: a fault that
///   comes back is as far ahead as the first time.
/// - A clock that jumps far ahead during that day starts the day again. One that is put
///   right goes back, and does not.
struct LogExpiry {
    database: Database,
    clock: Arc<dyn Clock>,
    logs: ExpiringLogs,
    /// The last pass of this run that believed the clock.
    believed_pass: Option<PassTime>,
    /// The last pass of this run, also when it did not believe the clock.
    last_pass: Option<PassTime>,
    /// Since when the clock is far ahead, or jumped further, on the monotonic clock.
    far_ahead_since_ms: Option<u64>,
}

impl LogExpiry {
    fn new(database: Database, clock: Arc<dyn Clock>) -> Self {
        Self {
            logs: ExpiringLogs::new(database.clone(), clock.clone()),
            database,
            clock,
            believed_pass: None,
            last_pass: None,
            far_ahead_since_ms: None,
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
        let last_pass = self.last_pass.replace(this_pass);
        if last_pass.is_some_and(|last| this_pass.is_far_ahead_of(last)) {
            self.far_ahead_since_ms = None;
        }
        if self.is_far_ahead(this_pass) {
            let since = *self.far_ahead_since_ms.get_or_insert_with(|| {
                tracing::warn!("the clock is far ahead: no old log rows are removed for a day");
                this_pass.monotonic_ms
            });
            if this_pass.monotonic_ms.saturating_sub(since) < WAIT_AFTER_FAR_AHEAD_MS {
                return None;
            }
        }
        self.far_ahead_since_ms = None;
        if let Err(error) = store_last_pass(&self.database, this_pass.now) {
            // The older time stays: at worst the next start waits a day.
            tracing::error!("cannot store when the logs were cleaned up: {error}");
        }
        let previous = self.believed_pass.replace(this_pass)?;
        let earlier = previous.now.0.min(this_pass.now.0);
        Some(Timestamp(earlier.saturating_sub(LOGS_KEPT_MS)))
    }

    /// Whether the clock is much further than the last pass that believed it, and the
    /// time that passed since then. After a start only the stored time of that pass is
    /// known. Without one there is nothing to compare with, so the clock is not believed.
    fn is_far_ahead(&self, this_pass: PassTime) -> bool {
        if let Some(believed) = self.believed_pass {
            return this_pass.is_far_ahead_of(believed);
        }
        match stored_last_pass(&self.database) {
            Ok(Some(passed_at)) => this_pass.now.0.saturating_sub(passed_at.0) > FAR_AHEAD_MS,
            Ok(None) => true,
            Err(error) => {
                tracing::error!("cannot read when the logs were cleaned up: {error}");
                true
            }
        }
    }
}

/// When the last pass ran that believed the clock.
fn stored_last_pass(database: &Database) -> Result<Option<Timestamp>, PortError> {
    database.with(|connection| {
        connection
            .query_row(
                "SELECT passed_at FROM log_clean_up_last_pass WHERE last_pass_id = 1",
                [],
                |row| row.get(0).map(Timestamp),
            )
            .optional()
    })
}

fn store_last_pass(database: &Database, passed_at: Timestamp) -> Result<(), PortError> {
    database.with(|connection| {
        connection
            .execute(
                "INSERT OR REPLACE INTO log_clean_up_last_pass (last_pass_id, passed_at) \
                 VALUES (1, ?1)",
                [passed_at.0],
            )
            .map(|_| ())
    })
}

/// The logs whose rows are kept for a year, and the rejected requests to join.
struct ExpiringLogs {
    waiting: WaitingDevices,
    timelines: VoiceTimelines,
    summoning: SqliteSummoningLog,
    access: AccessLog,
    audit: SqliteAuditLog,
}

impl ExpiringLogs {
    fn new(database: Database, clock: Arc<dyn Clock>) -> Self {
        Self {
            waiting: WaitingDevices::new(database.clone(), clock.clone()),
            timelines: VoiceTimelines::new(database.clone(), clock.clone()),
            summoning: SqliteSummoningLog::new(database.clone()),
            access: AccessLog::new(database.clone(), clock),
            audit: SqliteAuditLog::new(database),
        }
    }

    /// Remove the rows from before `limit`, the oldest time a log goes back to, and the heard
    /// words that are older than their shorter time. A log that fails does not stop the others.
    async fn remove_older_than(&self, limit: Timestamp) {
        remove_in_steps("request timelines", || {
            self.timelines.remove_older_than(limit, ROWS_PER_STEP)
        })
        .await;
        remove_in_steps("summoning decisions", || {
            self.summoning.remove_older_than(limit, ROWS_PER_STEP)
        })
        .await;
        let words_limit = Timestamp(limit.0.saturating_add(LOGS_KEPT_MS - HEARD_WORDS_KEPT_MS));
        remove_in_steps("words that were nearly a wake word", || {
            self.summoning
                .forget_heard_words_before(words_limit, ROWS_PER_STEP)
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
        let rejected_limit = Timestamp(
            limit
                .0
                .saturating_add(LOGS_KEPT_MS - REJECTED_REQUEST_KEPT_MS),
        );
        remove_in_steps("rejected requests to join", || {
            self.waiting
                .remove_rejected_before(rejected_limit, ROWS_PER_STEP)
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

    fn add_timeline(database: &Database, finished_at: i64) {
        database
            .with(|c| {
                c.execute(
                    "INSERT INTO request_timelines (finished_at) VALUES (?1)",
                    [finished_at],
                )
            })
            .unwrap();
    }

    /// An expiry over request timelines that finished at these times, on a server that
    /// believed its clock last at `last_pass`.
    fn expiry_with(
        finished_at: &[i64],
        last_pass: Option<i64>,
    ) -> (LogExpiry, Arc<FakeClock>, Database) {
        let database = Database::open_in_memory().unwrap();
        for at in finished_at {
            add_timeline(&database, *at);
        }
        if let Some(at) = last_pass {
            store_last_pass(&database, Timestamp(at)).unwrap();
        }
        let clock = Arc::new(FakeClock::new(Timestamp(START)));
        let expiry = LogExpiry::new(database.clone(), clock.clone());
        (expiry, clock, database)
    }

    /// Passes an hour apart, each after its hour.
    async fn hourly_passes(expiry: &mut LogExpiry, clock: &FakeClock, count: usize) {
        for _ in 0..count {
            clock.advance(HOUR_MS as u64);
            expiry.pass().await;
        }
    }

    #[tokio::test]
    async fn a_row_goes_only_when_it_was_too_old_an_hour_earlier_as_well() {
        let year_ago = START - LOGS_KEPT_MS;
        let (mut expiry, clock, database) = expiry_with(
            &[year_ago - 1, year_ago + HOUR_MS / 2, START - 2 * DAY_MS],
            Some(START - HOUR_MS),
        );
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
    async fn a_rejected_request_goes_after_90_days_and_no_other() {
        let (mut expiry, clock, database) = expiry_with(&[], Some(START - HOUR_MS));
        for (device, rejected_at) in [
            ("old", Some(START - 91 * DAY_MS)),
            ("new", Some(START - 89 * DAY_MS)),
            ("waits", None),
        ] {
            database
                .with(|c| {
                    c.execute(
                        "INSERT INTO waiting_devices (device_id, device_name, capabilities_json,
                             device_form, waiting_token_hash, requested_at, rejected_at)
                         VALUES (?1, ?1, '{}', 'tablet', ?1, 1, ?2)",
                        rusqlite::params![device, rejected_at],
                    )
                })
                .unwrap();
        }
        expiry.pass().await;
        hourly_passes(&mut expiry, &clock, 1).await;
        assert_eq!(count(&database, "waiting_devices"), 2);
    }

    #[tokio::test]
    async fn a_clock_that_jumps_far_ahead_removes_nothing_for_a_day() {
        let (mut expiry, clock, database) =
            expiry_with(&[START - 2 * DAY_MS], Some(START - HOUR_MS));
        expiry.pass().await;
        clock.set(Timestamp(START + 2 * LOGS_KEPT_MS));
        hourly_passes(&mut expiry, &clock, 24).await;
        assert_eq!(count(&database, "request_timelines"), 1);
        assert_eq!(stored_last_pass(&database).unwrap(), Some(Timestamp(START)));

        // It stays there: this is the time then. The pass that believes it again is the
        // first, and the one after it removes.
        hourly_passes(&mut expiry, &clock, 1).await;
        assert_eq!(count(&database, "request_timelines"), 1);
        hourly_passes(&mut expiry, &clock, 1).await;
        assert_eq!(count(&database, "request_timelines"), 0);
    }

    #[tokio::test]
    async fn a_clock_fault_that_comes_back_after_a_restart_removes_nothing() {
        let fault = 366 * DAY_MS;
        let (mut expiry, clock, database) = expiry_with(
            &[START - 300 * DAY_MS, START - 5 * DAY_MS],
            Some(START - HOUR_MS),
        );
        expiry.pass().await;

        // The clock is wrong for two hours, and a row is stored with that time.
        clock.set(Timestamp(START + fault));
        hourly_passes(&mut expiry, &clock, 2).await;
        add_timeline(&database, clock.now().0);
        clock.set(Timestamp(START + 2 * HOUR_MS));
        hourly_passes(&mut expiry, &clock, 70).await;

        // Three days later the server starts again with the same fault.
        clock.set(Timestamp(clock.now().0 + fault));
        let mut restarted = LogExpiry::new(database.clone(), clock.clone());
        restarted.pass().await;
        hourly_passes(&mut restarted, &clock, 5).await;
        assert_eq!(count(&database, "request_timelines"), 3);
        assert_eq!(
            stored_last_pass(&database).unwrap(),
            Some(Timestamp(START + 72 * HOUR_MS))
        );
    }

    #[tokio::test]
    async fn a_clock_fault_at_the_end_of_the_wait_starts_the_wait_again_once() {
        let (mut expiry, clock, database) =
            expiry_with(&[START - 2 * LOGS_KEPT_MS, START - 300 * DAY_MS], None);
        // 23 passes with a right clock, the last one at hour 22.
        expiry.pass().await;
        hourly_passes(&mut expiry, &clock, 22).await;

        // Wrong from hour 23 to hour 26, over the end of the first wait.
        clock.set(Timestamp(START + 22 * HOUR_MS + 366 * DAY_MS));
        hourly_passes(&mut expiry, &clock, 4).await;
        assert_eq!(count(&database, "request_timelines"), 2);
        assert_eq!(stored_last_pass(&database).unwrap(), None);

        // Put right. The wait counts from hour 23, not from here: hour 47 believes the
        // clock, and hour 48 removes the row that is really too old.
        clock.set(Timestamp(START + 26 * HOUR_MS));
        hourly_passes(&mut expiry, &clock, 21).await;
        assert_eq!(count(&database, "request_timelines"), 2);
        assert_eq!(
            stored_last_pass(&database).unwrap(),
            Some(Timestamp(START + 47 * HOUR_MS))
        );
        hourly_passes(&mut expiry, &clock, 1).await;
        assert_eq!(count(&database, "request_timelines"), 1);
    }

    #[tokio::test]
    async fn a_server_that_was_off_for_long_or_has_no_stored_time_cleans_up_after_a_day() {
        for last_pass in [Some(START - 200 * DAY_MS), None] {
            let (mut expiry, clock, database) =
                expiry_with(&[START - 2 * LOGS_KEPT_MS, START - 201 * DAY_MS], last_pass);
            expiry.pass().await;
            hourly_passes(&mut expiry, &clock, 24).await;
            assert_eq!(count(&database, "request_timelines"), 2);
            hourly_passes(&mut expiry, &clock, 1).await;
            assert_eq!(count(&database, "request_timelines"), 1);
        }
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
