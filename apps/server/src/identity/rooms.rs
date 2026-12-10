//! The household's rooms, and the room each device is in.

use heem_core::ports::PortError;
use heem_protocol::ids::DeviceId;
use rusqlite::{Connection, OptionalExtension, params};

use super::Identity;
use super::secrets::new_id;

/// What renaming a room did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoomChange {
    /// The room has its new name.
    Done,
    /// There is no such room.
    NotFound,
    /// Another room has that name.
    NameTaken,
}

/// What removing a room did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoomRemoval {
    /// The room is gone.
    Done,
    /// There is no such room.
    NotFound,
    /// A device is still in the room.
    InUse,
}

/// The id of the room with this name, made when there is none yet.
fn find_or_make_room(c: &Connection, name: &str, now: i64) -> rusqlite::Result<String> {
    let found: Option<String> = c
        .query_row(
            "SELECT room_id FROM rooms WHERE room_name = ?1",
            [name],
            |row| row.get(0),
        )
        .optional()?;
    if let Some(id) = found {
        return Ok(id);
    }
    let id = new_id();
    c.execute(
        "INSERT INTO rooms (room_id, room_name, created_at) VALUES (?1, ?2, ?3)",
        params![id, name, now],
    )?;
    Ok(id)
}

/// Put a device in the room of this name (found or made), or in none.
pub(super) fn put_device_in_room(
    c: &Connection,
    device: &str,
    room_name: Option<&str>,
    now: i64,
) -> rusqlite::Result<()> {
    match room_name {
        Some(name) => {
            let room = find_or_make_room(c, name, now)?;
            c.execute(
                "INSERT INTO device_rooms (device_id, room_id) VALUES (?1, ?2)
                 ON CONFLICT (device_id) DO UPDATE SET room_id = excluded.room_id",
                params![device, room],
            )?;
        }
        None => {
            c.execute("DELETE FROM device_rooms WHERE device_id = ?1", [device])?;
        }
    }
    Ok(())
}

impl Identity {
    /// The rooms as `(room id, room name)`, by name.
    pub fn list_rooms(&self) -> Result<Vec<(String, String)>, PortError> {
        self.db.with(|c| {
            let mut statement =
                c.prepare("SELECT room_id, room_name FROM rooms ORDER BY room_name, room_id")?;
            statement
                .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
                .collect::<rusqlite::Result<Vec<_>>>()
        })
    }

    /// Rename a room. `NotFound` when there is no such room, `NameTaken` when
    /// another room has the name.
    pub fn rename_room(&self, room: &str, room_name: &str) -> Result<RoomChange, PortError> {
        self.db.with(|c| {
            let tx = c.transaction()?;
            let outcome = match tx
                .query_row(
                    "SELECT room_id FROM rooms WHERE room_name = ?1",
                    [room_name],
                    |row| row.get::<_, String>(0),
                )
                .optional()?
            {
                Some(other) if other != room => RoomChange::NameTaken,
                _ => {
                    let changed = tx.execute(
                        "UPDATE rooms SET room_name = ?2 WHERE room_id = ?1",
                        params![room, room_name],
                    )?;
                    if changed == 0 {
                        RoomChange::NotFound
                    } else {
                        RoomChange::Done
                    }
                }
            };
            tx.commit()?;
            Ok(outcome)
        })
    }

    /// Remove a room. `NotFound` when there is no such room, `InUse` when a
    /// device is still in it.
    pub fn remove_room(&self, room: &str) -> Result<RoomRemoval, PortError> {
        self.db.with(|c| {
            let tx = c.transaction()?;
            let in_use: bool = tx.query_row(
                "SELECT EXISTS (SELECT 1 FROM device_rooms WHERE room_id = ?1)",
                [room],
                |row| row.get(0),
            )?;
            let outcome = if in_use {
                RoomRemoval::InUse
            } else if tx.execute("DELETE FROM rooms WHERE room_id = ?1", [room])? > 0 {
                RoomRemoval::Done
            } else {
                RoomRemoval::NotFound
            };
            tx.commit()?;
            Ok(outcome)
        })
    }

    /// Put a device in a room, found by its name or made; `None` takes it out of
    /// its room. `false` when there is no such device.
    pub fn set_device_room(
        &self,
        device: &DeviceId,
        room_name: Option<&str>,
    ) -> Result<bool, PortError> {
        let now = self.clock.now().0;
        self.db.with(|c| {
            let tx = c.transaction()?;
            let exists: bool = tx.query_row(
                "SELECT EXISTS (SELECT 1 FROM devices WHERE device_id = ?1)",
                [&device.0],
                |row| row.get(0),
            )?;
            if exists {
                put_device_in_room(&tx, &device.0, room_name, now)?;
            }
            tx.commit()?;
            Ok(exists)
        })
    }
}
