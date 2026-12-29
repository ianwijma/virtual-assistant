//! The room light the tablet read, as the lowest and highest of each hour
//! (`room_light_hourly_readings`). Rows older than seven days are deleted on
//! each save.

use heem_core::ports::PortError;
use heem_protocol::device_copy::DeviceRoomLightHourlyReading;
use rusqlite::{Connection, params};

use super::port_error;

const HOUR_MS: i64 = 3_600_000;
const KEPT_MS: i64 = 7 * 24 * HOUR_MS;

/// Keep one reading, read at `now_ms` (milliseconds since the epoch): the
/// lowest and highest of its hour are updated, and older rows are deleted.
pub fn save_room_light_reading(
    connection: &Connection,
    lux: f64,
    now_ms: i64,
) -> Result<(), PortError> {
    let hour_start = now_ms - now_ms.rem_euclid(HOUR_MS);
    connection
        .execute(
            "INSERT INTO room_light_hourly_readings \
             (reading_hour_start_ms, lowest_lux, highest_lux) VALUES (?1, ?2, ?2) \
             ON CONFLICT(reading_hour_start_ms) DO UPDATE SET \
             lowest_lux = MIN(lowest_lux, excluded.lowest_lux), \
             highest_lux = MAX(highest_lux, excluded.highest_lux)",
            params![hour_start, lux],
        )
        .map_err(port_error)?;
    connection
        .execute(
            "DELETE FROM room_light_hourly_readings WHERE reading_hour_start_ms < ?1",
            params![now_ms - KEPT_MS],
        )
        .map_err(port_error)?;
    Ok(())
}

/// The kept hourly readings at `now_ms`, oldest first. Rows older than seven
/// days are left out, as the save deletes them.
pub fn room_light_readings(
    connection: &Connection,
    now_ms: i64,
) -> Result<Vec<DeviceRoomLightHourlyReading>, PortError> {
    let mut statement = connection
        .prepare(
            "SELECT reading_hour_start_ms, lowest_lux, highest_lux \
             FROM room_light_hourly_readings WHERE reading_hour_start_ms >= ?1 \
             ORDER BY reading_hour_start_ms",
        )
        .map_err(port_error)?;
    statement
        .query_map(params![now_ms - KEPT_MS], |row| {
            Ok(DeviceRoomLightHourlyReading {
                reading_hour_start_ms: row.get(0)?,
                lowest_lux: row.get(1)?,
                highest_lux: row.get(2)?,
            })
        })
        .map_err(port_error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(port_error)
}
