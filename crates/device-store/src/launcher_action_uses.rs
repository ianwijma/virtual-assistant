//! How often the launcher's actions were run (`launcher_action_use_days`).
//! A use in the last 30 days counts 3, a use 31 to 90 days ago counts 1, and
//! older uses are deleted.

use chrono::{Days, NaiveDate};
use heem_core::ports::PortError;
use rusqlite::{Connection, params};

use super::port_error;

/// A use in the last 30 days counts this much.
const RECENT_WEIGHT: i64 = 3;
/// A use 31 to 90 days ago counts this much.
const OLDER_WEIGHT: i64 = 1;

fn day_text(day: NaiveDate) -> String {
    day.format("%Y-%m-%d").to_string()
}

/// One more use of the action on the day (`YYYY-MM-DD`).
pub fn record_launcher_action_use(
    connection: &Connection,
    action_name: &str,
    today: &str,
) -> Result<(), PortError> {
    connection
        .execute(
            "INSERT INTO launcher_action_use_days (action_name, use_day, use_count) \
             VALUES (?1, ?2, 1) \
             ON CONFLICT(action_name, use_day) DO UPDATE SET use_count = use_count + 1",
            params![action_name, today],
        )
        .map_err(port_error)?;
    Ok(())
}

/// The score of every action with uses in the last 90 days, ordered by name.
/// Rows older than 90 days are deleted first.
pub fn launcher_action_scores(
    connection: &Connection,
    today: &str,
) -> Result<Vec<(String, i64)>, PortError> {
    let today_day = NaiveDate::parse_from_str(today, "%Y-%m-%d")
        .map_err(|error| PortError::other(format!("device store: bad day {today:?}: {error}")))?;
    let bound = |days: u64| {
        today_day
            .checked_sub_days(Days::new(days))
            .map(day_text)
            .ok_or_else(|| PortError::other("device store: day out of range"))
    };
    let recent_from = bound(30)?;
    let older_from = bound(90)?;
    connection
        .execute(
            "DELETE FROM launcher_action_use_days WHERE use_day < ?1",
            params![older_from],
        )
        .map_err(port_error)?;
    let mut statement = connection
        .prepare(
            "SELECT action_name, \
             SUM(use_count * CASE WHEN use_day >= ?1 THEN ?3 ELSE ?4 END) \
             FROM launcher_action_use_days WHERE use_day >= ?2 \
             GROUP BY action_name ORDER BY action_name",
        )
        .map_err(port_error)?;
    statement
        .query_map(
            params![recent_from, older_from, RECENT_WEIGHT, OLDER_WEIGHT],
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?)),
        )
        .map_err(port_error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(port_error)
}
